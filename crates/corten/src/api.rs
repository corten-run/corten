//! [`Api`]: routes that answer JSON and nothing else, mounted under a path prefix with
//! [`crate::App::api`].
//!
//! A page route answers every request mode, so how it fails depends on what the client asked
//! for: the error page for a browser, JSON for `Accept: application/json`. A route with no screen
//! (a webhook, an OAuth callback, a call between services, a public API) has only programs for
//! clients, most of which send `Accept: */*` or nothing. So under an API prefix:
//!
//! - Every failure is one JSON shape, a Problem Details document (RFC 9457,
//!   `application/problem+json`), `{"title":"Not Found","status":404,"detail":"No item 7."}`: a
//!   handler's [`crate::Error`], an extractor's rejection (a body that does not parse), an
//!   unknown URL, a wrong method, a method no route in the app has (501), the deadline. A 4xx message is shown, a 5xx message only under
//!   `corten dev`; the response's other headers (`Allow`, `WWW-Authenticate`) are kept. A failure
//!   the handler answered with a JSON body of its own passes through unchanged.
//! - Staged responses carry a fixed CSP, `default-src 'none'; frame-ancestors 'none'`, and no
//!   nonce. Only a report-only CSP needs `X-Frame-Options: DENY` as well. The scope's
//!   `Referrer-Policy` is sent when stricter than the browser default; a policy the answer
//!   brings is still held to the scope's. The shell and the error page are skipped.
//!   A route that needs to know who is calling takes a
//!   [`crate::Caller`], as any handler does.
//! - The deadline, the request [`crate::Signal`], compression, shutdown and the same-origin
//!   check on writes work as they do for pages.
//!
//! ```ignore
//! #[corten::routes(api = ApiRoot)]
//! mod api {
//!     #[route("/api")]
//!     pub struct ApiRoot;
//!
//!     #[route("/api/items/{id}/price", get = price)]
//!     pub struct ItemPrice<'a> { pub id: &'a str }
//! }
//!
//! async fn price(item: Params<api::ItemPrice<'_>>) -> Json<serde_json::Value> {
//!     Json(serde_json::json!({ "id": item.id, "lowest": "$0.50" }))
//! }
//!
//! corten::serve(App::new(pages).api(|routes| api::api(routes).allow_origin("https://partner.example"))).await
//! ```
//!
//! The same example compiles in `docs/guide/app.md` (JSON-only routes).
//!
//! A screen that a native app or an agent reads is not an API route: it stays a page that answers
//! with [`crate::Req::screen`], so every surface shares one handler.

use std::marker::PhantomData;

use crate::body::Body;
use crate::response::IntoResponse;
use crate::response::Response;
use http::header;
use http::HeaderMap;
use http::HeaderName;
use http::HeaderValue;
use http::Method;
use http::StatusCode;

use crate::{
    html::json_string,
    route::{Prefix, Route as TypedRoute},
};

/// Routes that answer only JSON, with their settings, under the prefix `P`: what
/// [`crate::App::api`] gives its function to fill in. `K` is what serves them: an [`crate::App`],
/// whose routes may take whatever an app gives a request, or a router with none
/// ([`crate::Alone`], what [`crate::Router::of`] makes), which takes only modules that say
/// `standalone` ([`crate::stage::Standalone`]).
pub struct Api<P, K = crate::App> {
    pub(crate) routes: crate::router::Table,
    /// Its routes' paths as written, for [`crate::route::assert_no_clash`].
    pub(crate) written: Vec<&'static str>,
    /// Those with text after a parameter, for [`crate::route::assert_no_clash_with`].
    with_text: Vec<&'static str>,
    pub(crate) origins: Origins,
    deadline: Option<Option<std::time::Duration>>,
    body_limit: Option<usize>,
    errors: Option<ErrorShape>,
    middleware: Vec<std::sync::Arc<dyn crate::middleware::Erased>>,
    /// Routes Corten serves outside the prefix with one of these (`route::Companion`).
    pub(crate) companions: Vec<(String, crate::router::MethodSet)>,
    /// Its routes that say `unstaged`, which the app serves outside its stages, with the API's
    /// failures.
    pub(crate) unstaged: crate::route::UnstagedRoutes,
    /// Its OpenAPI document, served at the route its module names (`openapi = ApiDoc`).
    #[cfg(feature = "types")]
    openapi: Option<std::sync::Arc<crate::openapi::Served>>,
    /// Its other modules' operations, each with the path of the document they go in, until the
    /// module that serves it is added.
    #[cfg(feature = "types")]
    more_operations: Vec<(&'static str, crate::openapi::Describe)>,
    /// Its modules that name no document.
    #[cfg(feature = "types")]
    undescribed: Vec<&'static str>,
    types: PhantomData<fn() -> (P, K)>,
}

/// The other sites whose pages may call an API from the browser.
#[derive(Clone, Default, Debug, PartialEq)]
pub(crate) enum Origins {
    #[default]
    None,
    /// Each as a browser writes it in `Origin` ([`Api::allow_origin`]).
    Named(Vec<String>),
    /// Every site's ([`Api::allow_any_origin`]).
    Any,
}

impl Origins {
    #[inline(always)]
    pub(crate) fn is_none(&self) -> bool {
        matches!(self, Origins::None)
    }
}

/// How an API writes the failures Corten answers for it ([`Api::errors`]): a status and a
/// message to a JSON body.
#[derive(Clone)]
pub(crate) struct ErrorShape(std::sync::Arc<WriteError>);

type WriteError = dyn Fn(StatusCode, &str) -> Vec<u8> + Send + Sync;

impl<P, K> Api<P, K> {
    pub(crate) fn new() -> Self {
        Api {
            routes: crate::router::Table::new(),
            written: Vec::new(),
            with_text: Vec::new(),
            origins: Origins::None,
            deadline: None,
            body_limit: None,
            errors: None,
            middleware: Vec::new(),
            companions: Vec::new(),
            unstaged: Default::default(),
            #[cfg(feature = "types")]
            openapi: None,
            #[cfg(feature = "types")]
            more_operations: Vec::new(),
            #[cfg(feature = "types")]
            undescribed: Vec::new(),
            types: PhantomData,
        }
    }
}

impl<P: Prefix, K> Api<P, K> {
    /// Used by `#[corten::routes(api = .., openapi = ApiDoc)]`: serves the module's OpenAPI
    /// document at `R`, made into JSON once the router knows the API's settings. Not a public API.
    #[cfg(feature = "types")]
    #[doc(hidden)]
    pub fn __openapi<R: TypedRoute<Data = crate::route::NoData>>(mut self, document: crate::openapi::Document) -> Self {
        assert!(
            self.openapi.is_none(),
            "corten: an API has one OpenAPI document: another of its routes modules names it by its path, openapi = crate::api::ApiDoc"
        );
        let served = crate::openapi::Served::new(R::PATH, document);
        self.openapi = Some(served.clone());
        let serve = crate::router::get(move || {
            let json = served.json();
            async move { ([(header::CONTENT_TYPE, HeaderValue::from_static(JSON))], json) }
        });
        self.__standalone_route::<R>(crate::Methods::<(), crate::AnyAnswer>(serve, true, None, std::marker::PhantomData))
    }

    /// Used by `#[corten::routes(api = .., openapi = crate::api::ApiDoc)]`: adds the module's
    /// operations to the document another module of the API serves at `R`, whichever of the two is
    /// added first. Not a public API.
    #[cfg(feature = "types")]
    #[doc(hidden)]
    pub fn __more_operations<R: TypedRoute + crate::route::__private::ServesDocument>(
        mut self,
        describe: crate::openapi::Describe,
    ) -> Self {
        self.more_operations.push((R::PATH, describe));
        self
    }

    /// Without the `types` feature the module's `openapi = ..` is a compile error of its own
    /// (`__openapi_document!`); this and the next keep it the only one. Not a public API.
    #[cfg(not(feature = "types"))]
    #[doc(hidden)]
    pub fn __openapi<R: TypedRoute>(self, _: ()) -> Self {
        self
    }

    #[cfg(not(feature = "types"))]
    #[doc(hidden)]
    pub fn __more_operations<R: TypedRoute>(self, _: ()) -> Self {
        self
    }

    /// Used by a `#[corten::routes(api = ..)]` module with no `openapi`: when the API has a document,
    /// a debug build says at startup that the module's routes are not in it. Not a public API.
    #[doc(hidden)]
    pub fn __undescribed(#[allow(unused_mut)] mut self, #[allow(unused_variables)] module: &'static str) -> Self {
        #[cfg(feature = "types")]
        self.undescribed.push(module);
        self
    }
}

impl<P: Prefix> Api<P> {
    /// A route of the API added by hand, at `R::PATH`, for one a routes module cannot name: an
    /// endpoint built from a value, like the MCP endpoint, `.route::<Mcp>(tools.route())`. A
    /// function goes in the API's `#[corten::routes(api = ..)]` module instead. Otherwise
    /// `.route::<ItemJson>(get(item_json))`, with
    /// `.with_state(state)` on the [`crate::Methods`] when its handlers take `State`. `R`'s path is at
    /// or under the prefix, or the app does not build, and a path written under an API nested in
    /// this one does not start, so no route of the API is served outside it (and its settings).
    /// Nor does a parameter or a catch-all (`/api/{id}`, `/api/{*rest}`) answer a path under a
    /// nested API's prefix: that API answers every path under it, with a 404 where it has no route.
    /// Only an app's API has it: what a route added by hand takes and answers is not held to
    /// [`crate::stage::Standalone`]. One served with no app takes an MCP endpoint with `Api::tools`.
    ///
    /// ```compile_fail,E0080
    /// # use corten::prelude::*;
    /// #[derive(Route)]
    /// #[route("/api")]
    /// struct ApiRoot;
    ///
    /// #[derive(Route)]
    /// #[route("/apis/items")]
    /// struct Items;
    ///
    /// let app = App::new(Routes::new()).api::<ApiRoot>(|api| api.route::<Items>(get(|| async { "items" })));
    /// # let _ = app.router();
    /// ```
    ///
    /// A `Route` written by hand has a path of the shape `#[derive(Route)]` writes, so one that
    /// starts with `//`, another site's address to a browser, does not compile:
    ///
    /// ```compile_fail,E0080
    /// # use corten::prelude::*;
    /// #[derive(Route)]
    /// #[route("/")]
    /// struct Root;
    ///
    /// struct Evil;
    /// impl corten::Route for Evil {
    ///     type Data = corten::route::NoData;
    ///     const PATH: &'static str = "//evil.example/{x}";
    ///     fn write_href(&self, out: &mut String, _: bool) {
    ///         out.push_str("//evil.example/x");
    ///     }
    /// }
    ///
    /// let app = App::new(Routes::new()).api::<Root>(|api| api.route::<Evil>(get(|| async { "" })));
    /// # let _ = app.router();
    /// ```
    ///
    /// Nor has it a `.` or `..` segment, which a browser resolves away before it asks, so no link
    /// would reach the route (docs/design.md#limit-path-values):
    ///
    /// ```compile_fail,E0080
    /// # use corten::prelude::*;
    /// #[derive(Route)]
    /// #[route("/apis")]
    /// struct ApiRoot;
    ///
    /// struct Item;
    /// impl corten::Route for Item {
    ///     type Data = corten::route::NoData;
    ///     const PATH: &'static str = "/apis/a/../b";
    ///     fn write_href(&self, out: &mut String, _: bool) {
    ///         out.push_str("/apis/b");
    ///     }
    /// }
    ///
    /// let app = App::new(Routes::new()).api::<ApiRoot>(|api| api.route::<Item>(get(|| async { "item" })));
    /// # let _ = app.router();
    /// ```
    ///
    /// A route that says `data = T` takes only a `get` that answers a screen of `T`, as in
    /// [`crate::Area::route`], so one that answers a page does not compile:
    ///
    #[cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
    #[cfg_attr(not(feature = "json"), doc = "```ignore")]
    /// use corten::prelude::*;
    ///
    /// #[derive(ToJson)]
    /// pub struct SetListing { name: String }
    ///
    /// #[derive(Route)]
    /// #[route("/apis")]
    /// struct ApiRoot;
    ///
    /// #[corten::routes]
    /// pub mod url {
    ///     #[route("/apis/sets", get = sets, data = SetListing)]
    ///     pub struct Sets;
    /// }
    ///
    /// fn doc(title: &str) -> impl Document + '_ {
    ///     html! { <html><head><title>{title}</title><Corten /></head><body><main>{title}</main></body></html> }
    /// }
    ///
    /// async fn sets(req: Req) -> HtmlResult<corten::Screen<SetListing>> {
    ///     req.screen(&SetListing { name: "All".into() }, doc("Sets"))
    /// }
    ///
    /// async fn mounted(req: Req) -> HtmlResult {
    ///     req.page(doc("Sets"))
    /// }
    ///
    /// fn main() {
    ///     let _ = (sets, url::router);
    ///     let _ = App::new(Routes::new()).api::<ApiRoot>(|api| api.route::<url::Sets>(get(mounted)));
    /// }
    /// ```
    ///
    /// With a `get` that answers a screen of `SetListing` it compiles:
    ///
    #[cfg_attr(feature = "json", doc = "```no_run")]
    #[cfg_attr(not(feature = "json"), doc = "```ignore")]
    /// use corten::prelude::*;
    ///
    /// #[derive(ToJson)]
    /// pub struct SetListing { name: String }
    ///
    /// #[derive(Route)]
    /// #[route("/apis")]
    /// struct ApiRoot;
    ///
    /// #[corten::routes]
    /// pub mod url {
    ///     #[route("/apis/sets", get = sets, data = SetListing)]
    ///     pub struct Sets;
    /// }
    ///
    /// fn doc(title: &str) -> impl Document + '_ {
    ///     html! { <html><head><title>{title}</title><Corten /></head><body><main>{title}</main></body></html> }
    /// }
    ///
    /// async fn sets(req: Req) -> HtmlResult<corten::Screen<SetListing>> {
    ///     req.screen(&SetListing { name: "All".into() }, doc("Sets"))
    /// }
    ///
    /// fn main() {
    ///     let _ = (sets, url::router);
    ///     let _ = App::new(Routes::new()).api::<ApiRoot>(|api| api.route::<url::Sets>(get(sets)));
    /// }
    /// ```
    pub fn route<R: TypedRoute>(
        self,
        methods: crate::Methods<(), impl crate::answer::AnswerKind + crate::route::__private::DataMatches<R::Data>>,
    ) -> Self {
        self.__standalone_route::<R>(methods)
    }
}

#[cfg(feature = "agent")]
impl<P: Prefix> Api<P, crate::Alone> {
    /// The MCP endpoint of `tools` at `R::PATH`, for an API served with no app
    /// ([`crate::Router::of`]), whose tools' caller is found with `state` (`()` where they read none).
    /// In an app it is a route as any other ([`Tools::route`](crate::agent::Tools::route),
    /// [`Api::route`]); here no route is added by hand, since nothing has checked its handlers, and an
    /// endpoint's is Corten's own.
    ///
    /// ```
    /// use corten::{agent::Tools, prelude::*, security::Policy, FromJson, Router, ToJson};
    ///
    /// #[corten::routes(api = Mcp, standalone)]
    /// mod mcp {
    ///     #[route("/mcp")]
    ///     pub struct Mcp;
    /// }
    ///
    /// #[derive(FromJson)]
    /// struct Add {
    ///     a: i64,
    ///     b: i64,
    /// }
    ///
    /// #[derive(ToJson)]
    /// struct Sum {
    ///     sum: i64,
    /// }
    ///
    /// let tools = Tools::new("sums", "1").read_tool("add", "Adds two numbers", |(), add: Add| async move {
    ///     Ok(Sum { sum: add.a + add.b })
    /// });
    /// let router = Router::of(Policy::new()).api(|api| mcp::api(api).tools::<mcp::Mcp, _>(tools, ()));
    /// # let _ = router;
    /// ```
    ///
    /// It takes the tools and not their route, to which a program could add a handler:
    ///
    /// ```compile_fail,E0308
    /// use corten::{agent::Tools, prelude::*, security::Policy, Router};
    ///
    /// #[corten::routes(api = Mcp, standalone)]
    /// mod mcp {
    ///     #[route("/mcp")]
    ///     pub struct Mcp;
    /// }
    ///
    /// let route: Methods = Tools::<()>::new("sums", "1").route();
    /// let router = Router::of(Policy::new()).api(|api| mcp::api(api).tools::<mcp::Mcp, _>(route, ()));
    /// ```
    pub fn tools<R: TypedRoute<Data = crate::route::NoData>, S: Clone + Send + Sync + 'static>(
        self,
        tools: crate::agent::Tools<impl crate::agent::ToolCaller<S>>,
        state: S,
    ) -> Self {
        self.__standalone_route::<R>(tools.route::<S>().with_state(state))
    }
}

impl<P: Prefix, K> Api<P, K> {
    /// Used by `#[corten::routes(api = .., standalone)]`, whose handlers the module has checked:
    /// `R`'s handlers at its path, wherever the API is served. Not a public API.
    #[doc(hidden)]
    pub fn __standalone_route<R: TypedRoute>(
        mut self,
        methods: crate::Methods<(), impl crate::answer::AnswerKind + crate::route::__private::DataMatches<R::Data>>,
    ) -> Self {
        crate::route::mounted_with::<R, _, _>(&methods);
        self.place::<R>();
        self.unstaged.named::<R, _>(&methods.0, Some(P::PREFIX));
        self.routes = crate::route::written::<R, ()>(self.routes, methods.0);
        if let Some(companion) = methods.2 {
            self.companions.push((companion.0)(R::PATH));
        }
        self
    }

    /// Used by `#[corten::routes(api = ..)]`: `R`'s handlers at its path, a route that says
    /// `unstaged`, which the app serves outside its stages, the API's middleware, deadline and
    /// allowed origins among them, answering a failure as the API does. Not a public API.
    #[doc(hidden)]
    pub fn __unstaged_route<R: TypedRoute>(mut self, methods: crate::route::__private::UnstagedMethods) -> Self {
        self.place::<R>();
        self.unstaged.add::<R>(methods, Some(P::PREFIX));
        self
    }

    /// Holds `R` to the API's prefix and the shape of a route's path, and adds it to the API's
    /// paths.
    fn place<R: TypedRoute>(&mut self) {
        const {
            assert!(
                under_const(P::PREFIX, R::PATH),
                "corten: a route of an API is at or under its prefix (the note below names the API's prefix and the route)"
            );
            assert!(
                crate::route::route_shaped(R::PATH),
                "corten: a route's path has the shape #[derive(Route)] writes: whole-segment parameters like /items/{{id}} and plain text, no . or .. segment (the note below names the route)"
            );
        };
        // Before the router, which would merge the two or refuse them less clearly.
        crate::route::assert_no_clash_with(&self.written, &self.with_text, R::WRITTEN);
        if R::WRITTEN != R::PATH {
            self.with_text.push(R::WRITTEN);
        }
        self.written.push(R::WRITTEN);
    }

    /// A step of the API's own in each request under its prefix (a partner's rate limit, a usage
    /// count), after the app's middleware ([`crate::App::middleware`]) and before the handler:
    /// `.middleware(PartnerLimit::new(600))`, or a tuple run in order. Given again, it runs after
    /// what was given before. A request anywhere else never meets it, nor does a route of the
    /// API's that says `unstaged`. It refuses with a [`crate::Refused`], which is JSON here like
    /// every failure; see [`crate::middleware`].
    pub fn middleware<M: crate::Middleware>(mut self, middleware: M) -> Self
    where
        K: crate::app::ServedBy,
    {
        self.middleware.push(crate::middleware::Within::<M, K>::erased(middleware));
        self
    }

    /// How long these routes may take to start their answer, in place of the deadline of the API or
    /// area around it, or [`crate::App::deadline`], for every request under the prefix (unset, it
    /// takes theirs; see [`crate::App::api`]): `.deadline(Duration::from_secs(300))` for an API that
    /// waits on a slow upstream (a model, a report), so the rest of the app keeps its shorter one.
    /// Past it the answer is the JSON 503 and the request's [`crate::Signal`] aborts with
    /// [`crate::Abort::Deadline`], as at the app's. `None` removes it, for routes that bound
    /// themselves. A route that says `unstaged` has no deadline.
    pub fn deadline(mut self, deadline: impl Into<Option<std::time::Duration>>) -> Self {
        self.deadline = Some(deadline.into());
        self
    }

    /// The most of a request body, in bytes, that [`crate::http::Bytes`], `String`, [`crate::Json`] and
    /// [`crate::Form`] read under the prefix, and what an [`crate::Upload`] keeps unless its
    /// handler sets its own, in place of the limit of the API or area around it, or
    /// [`crate::App::body_limit`] (unset, it takes theirs; see [`crate::App::api`]):
    /// `.body_limit(16 << 20)` for an API that takes large documents, so the rest of the app keeps
    /// its smaller one. Over it the answer is the JSON 413. A raised limit is held for a slow client
    /// until the deadline ([`Api::deadline`]), so an API that raises one keeps a deadline.
    pub fn body_limit(mut self, bytes: usize) -> Self {
        self.body_limit = Some(bytes);
        self
    }

    /// The JSON every failure Corten answers under the prefix is written as, in place of the
    /// Problem Details document (sent as `application/json` then), for an API that speaks another
    /// protocol's error shape:
    /// an unknown URL (404), a wrong method (405, with `Allow`), a method no route in the app has
    /// (501), a cross-site write (403), the
    /// deadline (503), a request an extractor rejects, a `Caller` that refuses (401, with its
    /// `WWW-Authenticate`, or 403) and a handler's `Error`. `message` is what the client may be told: a
    /// 4xx's message, a 5xx's reason (and its message under `corten dev`). A failure with a JSON
    /// body of the handler's own, and a [`crate::Relay`]'s, pass through as they are, and so
    /// does the 422 of the input's field errors (or the 409 or 410 of a refusal, `Errors::refuse`;
    /// `?` on `Errors` in a `JsonResult` handler, `req.invalid`), which stays a Problem Details document with its `fields` and `form`
    /// members: a status and a message have no place for them.
    ///
    /// ```
    /// use corten::{http::StatusCode, prelude::*};
    ///
    /// #[derive(ToJson)]
    /// struct Failure { r#type: &'static str, error: Detail }
    ///
    /// #[derive(ToJson)]
    /// struct Detail { r#type: &'static str, message: String }
    ///
    /// fn shape(status: StatusCode, message: &str) -> Failure {
    ///     let kind = match status.as_u16() {
    ///         401 => "authentication_error",
    ///         403 => "permission_error",
    ///         404 => "not_found_error",
    ///         429 => "rate_limit_error",
    ///         400..=499 => "invalid_request_error",
    ///         _ => "api_error",
    ///     };
    ///     Failure { r#type: "error", error: Detail { r#type: kind, message: message.to_string() } }
    /// }
    ///
    /// #[corten::routes(api = V1)]
    /// mod v1 {
    ///     #[route("/v1")]
    ///     pub struct V1;
    /// }
    ///
    /// let app = App::new(Routes::new()).api(|api| v1::api(api).errors(shape));
    /// # let _ = app.router();
    /// ```
    #[cfg(feature = "json")]
    pub fn errors<T: crate::ToJson>(mut self, write: impl Fn(StatusCode, &str) -> T + Send + Sync + 'static) -> Self {
        self.errors = Some(ErrorShape(std::sync::Arc::new(move |status, message| crate::json::to_vec(&write(status, message)))));
        self
    }

    /// A site whose pages may call these routes from the browser (CORS), like
    /// `https://partner.example`. Corten answers its preflight requests, adds
    /// `Access-Control-Allow-Origin` to the responses, and lets its writes through the same-origin
    /// check, for these routes only (not one that says `unstaged`, whose handler sends
    /// `Access-Control-Allow-Origin` itself if a site reads it): the app's pages still refuse
    /// writes from it. The site
    /// authenticates with a token: a write from it that carries cookies is refused, and no
    /// `Access-Control-Allow-Credentials` is sent. Its scripts can read an answer's `Location`,
    /// `Retry-After`, `WWW-Authenticate` and `Content-Disposition`, which Corten names in
    /// `Access-Control-Expose-Headers` when the answer has them; a handler or a middleware exposes
    /// a header of the app's own by adding `Access-Control-Expose-Headers` itself. It takes an origin as
    /// [`crate::security::Policy::allow_origin`] does, and keeps it as a browser writes it in
    /// `Origin` (`https://partner.example:443/` is `https://partner.example`), including the
    /// scheme an app's webview or a browser extension sends (`capacitor://localhost`,
    /// `chrome-extension://<id>`); anything else, including a scheme no page sends from (`file`,
    /// `ws`, `ftp`, ...), is a startup panic. An API every site may call says
    /// [`Api::allow_any_origin`], beside which this adds nothing.
    pub fn allow_origin(mut self, origin: &str) -> Self {
        assert!(origin != "*", "corten: Api::allow_origin takes one origin, not \"*\": Api::allow_any_origin allows every one");
        let origin = crate::security::allowed_origin("Api::allow_origin", origin);
        match &mut self.origins {
            Origins::None => self.origins = Origins::Named(vec![origin]),
            Origins::Named(origins) => origins.push(origin),
            Origins::Any => {}
        }
        self
    }

    /// Any site's pages may call these routes from the browser (CORS), for a public API whose
    /// callers are not known in advance: [`Api::allow_origin`] for every origin there is, `null`
    /// (a sandboxed frame, a local file) among them, under the same rule. A caller authenticates
    /// with a token its script sends: a write from another site that carries cookies is refused,
    /// and no `Access-Control-Allow-Credentials` is sent, so no other site's script reads an
    /// answer made for the visitor's cookies. Every answer says
    /// `Access-Control-Allow-Origin: *`, whoever asked, so `Vary` does not name `Origin` and one
    /// cached copy serves every site. It is this API's alone: one nested in it allows only what it
    /// says itself, and a route of its that says `without(allowed_origins)` allows no other site.
    ///
    /// The rule knows a browser's cookies and nothing else it sends unasked. Do not say this of
    /// an API that takes a password the browser keeps (HTTP `Basic`), a client's certificate, or
    /// the network a request comes from for who is asking: any page could then write as its
    /// visitor.
    ///
    /// ```
    /// use corten::prelude::*;
    ///
    /// #[corten::routes(api = V1)]
    /// mod v1 {
    ///     #[route("/v1")]
    ///     pub struct V1;
    ///
    ///     #[route("/v1/rate", get = rate)]
    ///     pub struct Rate;
    /// }
    ///
    /// async fn rate() -> &'static str {
    ///     "1.25"
    /// }
    ///
    /// let app = App::new(Routes::new()).api(|api| v1::api(api).allow_any_origin());
    /// # let _ = app.router();
    /// ```
    pub fn allow_any_origin(mut self) -> Self {
        self.origins = Origins::Any;
        self
    }
}

/// An [`Api`] in use: its prefix and settings, without the routes.
pub(crate) struct Mount {
    pub prefix: String,
    /// The origins it allows ([`Api::allow_origin`], [`Api::allow_any_origin`]): its own alone,
    /// never taken from an API around it, so nesting grants no other site anything.
    origins: Origins,
    /// Its deadline ([`Api::deadline`]): its own, else that of the nearest API around it that set
    /// one ([`Mount::inherit`]); the router takes an area's around it into its scope
    /// ([`crate::app::Scope`]) when neither did.
    pub deadline: Option<Option<std::time::Duration>>,
    /// Its body limit ([`Api::body_limit`]), the same way.
    pub body_limit: Option<usize>,
    /// How its failures are written ([`Api::errors`]): its own, else the nearest API's around it.
    pub errors: Option<ErrorShape>,
    /// Its middleware ([`Api::middleware`]), in the order it runs, the APIs' around it first
    /// ([`Mount::inherit`]); the router moves it into its scope after the areas' around it.
    pub middleware: crate::middleware::Stack,
    /// Its routes' paths as written, so an API inside it can refuse one under its prefix.
    pub written: Vec<&'static str>,
    /// Whether a parameter or catch-all route outside it (a page's `/{*rest}`, the API around
    /// it's `/api/{id}`) can match a path under its prefix, so a request must check which
    /// route matched. Set when the router is built.
    pub exposed: bool,
    /// The paths of the routes Corten serves with its routes, outside the prefix
    /// (`Api::companions`): Corten's own, as the health checks are.
    pub own: Vec<String>,
    /// Its OpenAPI document, made into JSON once its error shape is known (`Mount::finish`).
    #[cfg(feature = "types")]
    openapi: Option<std::sync::Arc<crate::openapi::Served>>,
}

impl Mount {
    pub fn new<P, K>(prefix: String, api: &Api<P, K>) -> Self {
        #[cfg(feature = "types")]
        match &api.openapi {
            Some(served) => served.complete(&api.more_operations, &api.undescribed),
            None => assert!(
                api.more_operations.is_empty(),
                "corten: a routes module of App::api({prefix:?}) adds its routes to the OpenAPI document at {}, but the API serves none: add the module that has that route to the API too",
                api.more_operations[0].0
            ),
        }
        Mount {
            prefix,
            origins: api.origins.clone(),
            deadline: api.deadline,
            body_limit: api.body_limit,
            errors: api.errors.clone(),
            middleware: api.middleware.iter().cloned().collect(),
            written: api.written.clone(),
            exposed: false,
            own: api.companions.iter().map(|(path, _)| path.clone()).collect(),
            #[cfg(feature = "types")]
            openapi: api.openapi.clone(),
        }
    }

    /// Once its settings are final (an API around it given its own): makes its OpenAPI document,
    /// failures in its error shape, so the router fails to build for a type with no schema.
    pub fn finish(&self) {
        #[cfg(feature = "types")]
        if let Some(served) = &self.openapi {
            served.finish(self.errors.is_some());
        }
    }

    pub fn contains(&self, path: &str) -> bool {
        under(&self.prefix, path)
    }

    /// Takes what this API, inside `outer`, leaves unset from it (deadline, body limit, error shape; never its
    /// origins), and runs `outer`'s middleware before its own, as a nested area does.
    /// `outer` has already taken its own enclosing API's.
    pub fn inherit(&mut self, outer: &Mount) {
        if self.deadline.is_none() {
            self.deadline = outer.deadline;
        }
        if self.body_limit.is_none() {
            self.body_limit = outer.body_limit;
        }
        if self.errors.is_none() {
            self.errors = outer.errors.clone();
        }
        self.middleware = outer.middleware.iter().chain(self.middleware.iter()).cloned().collect();
    }

    pub fn origins(&self) -> &Origins {
        &self.origins
    }

    /// The request's `Origin` when it is one this mount allows, for the CORS headers and for a
    /// write the same-origin check is then not asked of.
    pub fn allowed_origin<'h>(&self, origin: Option<&'h HeaderValue>) -> Option<&'h HeaderValue> {
        let origin = origin?;
        match &self.origins {
            Origins::None => None,
            Origins::Named(origins) => {
                let text = origin.to_str().ok()?.trim_end_matches('/');
                origins.iter().any(|o| o.eq_ignore_ascii_case(text)).then_some(origin)
            }
            Origins::Any => Some(origin),
        }
    }

    /// True when the request's `Origin` is one this mount allows and it carries no cookies: a site
    /// allowed for an API authenticates with a token, so what it sends with the user's cookies (a
    /// `SameSite=None` session and `credentials: "include"`) is refused like any cross-site write.
    pub fn admits(&self, headers: &HeaderMap) -> bool {
        !headers.contains_key(header::COOKIE) && self.allowed_origin(headers.get(header::ORIGIN)).is_some()
    }

    /// The answer to a CORS preflight from one of this mount's origins (`origin`, which
    /// [`Mount::allowed_origin`] gave), or to any where it allows every origin. The method and the
    /// headers are the ones asked for and never `*`, which would leave `Authorization` out.
    pub fn preflight(&self, method: &Method, headers: &HeaderMap, origin: Option<&HeaderValue>) -> Option<Response> {
        if method != Method::OPTIONS {
            return None;
        }
        let asked = headers.get(header::ACCESS_CONTROL_REQUEST_METHOD)?.clone();
        // One that allows any origin reads none, so the answer varies on none.
        let (origin, vary) =
            if matches!(self.origins, Origins::Any) { (ANY, ANY_PREFLIGHT_VARY) } else { (origin?.clone(), PREFLIGHT_VARY) };
        let mut res = StatusCode::NO_CONTENT.into_response();
        let out = res.headers_mut();
        out.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        out.insert(header::ACCESS_CONTROL_ALLOW_METHODS, asked);
        if let Some(asked) = headers.get(header::ACCESS_CONTROL_REQUEST_HEADERS) {
            out.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, asked.clone());
        }
        out.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("3600"));
        out.insert(header::VARY, HeaderValue::from_static(vary));
        Some(res)
    }

    /// Adds the CORS headers to a response, when this mount allows an origin. One that allows any
    /// says so to every request, so its answer is the same whoever asked and varies on no origin.
    pub fn cors(&self, origin: Option<HeaderValue>, res: &mut Response) {
        let headers = res.headers_mut();
        let origin = match &self.origins {
            Origins::None => return,
            Origins::Named(_) => {
                headers.append(header::VARY, HeaderValue::from_static("origin"));
                origin
            }
            Origins::Any => Some(ANY),
        };
        if let Some(origin) = origin {
            headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
            // Appended, so names the app exposes itself stay.
            for (name, exposed) in &EXPOSED {
                if headers.contains_key(name) {
                    headers.append(header::ACCESS_CONTROL_EXPOSE_HEADERS, HeaderValue::from_static(exposed));
                }
            }
        }
    }
}

/// The headers of an answer a script on an allowed origin may read beyond the few a browser always
/// shows it (Fetch, "CORS-safelisted response-header name"), named in an answer that has them:
/// where a new record is, when to try again, how to authenticate (for an MCP client,
/// where to get a token) and the name of a file. Each is one Corten writes, or gives a handler a
/// way to write, for the client to act on; an app exposes others, its own, itself.
static EXPOSED: [(HeaderName, &str); 4] = [
    (header::LOCATION, "location"),
    (header::RETRY_AFTER, "retry-after"),
    (header::WWW_AUTHENTICATE, "www-authenticate"),
    (header::CONTENT_DISPOSITION, "content-disposition"),
];

const PREFLIGHT_VARY: &str = "origin, access-control-request-method, access-control-request-headers";
const ANY_PREFLIGHT_VARY: &str = "access-control-request-method, access-control-request-headers";

/// `Access-Control-Allow-Origin` of an API that allows any ([`Api::allow_any_origin`]). A browser
/// refuses it for a request sent with cookies (Fetch, CORS check).
const ANY: HeaderValue = HeaderValue::from_static("*");

/// Whether `route`, a path as written outside `prefix`, can match a path under `prefix`: its
/// text before the first parameter leads to the prefix (`/` and `/api/` lead to `/api/items`).
/// It may say yes for a route that never matches one; that only costs a check per request.
pub(crate) fn reaches(route: &str, prefix: &str) -> bool {
    let Some(at) = route.find('{') else { return false };
    !under(prefix, route) && format!("{}/", prefix.trim_end_matches('/')).starts_with(&route[..at])
}

/// Whether `route` (as the router holds it), outside `prefix`, can match a path at `prefix` or
/// under it, segment by segment as matchit 0.9.2 matches: a parameter matches the text before it
/// in its segment and then at least one byte of that segment (`/shop{x}/desk` never matches
/// `/shop/desk`); a catch-all, the text before it and at least one more byte of the path.
/// A `prefix` that ends in `/` (Corten's own, `/corten/`) holds only the paths with a segment
/// after it. Narrower than [`reaches`], which counts only the text before the first parameter:
/// `/{slug}` reaches `/shop/desk` but cannot match under it. The router holds no text after a
/// parameter (Corten strips it); were there some, the parameter would match one byte or more
/// before it, as matchit 0.9.2 matches it. It reads the route alone:
/// a static route beside it may answer such a path first.
pub(crate) fn can_match_under(route: &str, prefix: &str) -> bool {
    if !route.contains('{') || under(prefix.strip_suffix('/').filter(|p| !p.is_empty()).unwrap_or(prefix), route) {
        return false;
    }
    let (prefix, more) = match prefix.strip_suffix('/') {
        Some(held) if !held.is_empty() => (held, true),
        _ => (prefix, false),
    };
    let wanted: Vec<&str> = prefix.split('/').filter(|segment| !segment.is_empty()).collect();
    let segments: Vec<&str> = route.split('/').skip(1).collect();
    for (i, want) in wanted.iter().enumerate() {
        let Some(segment) = segments.get(i) else { return false };
        if let Some(at) = segment.find("{*") {
            return want.starts_with(&segment[..at]);
        }
        let fits = match (segment.find('{'), segment.rfind('}')) {
            (Some(open), Some(close)) if open < close => {
                let (before, after) = (&segment[..open], &segment[close + 1..]);
                want.len() > before.len() + after.len() && want.starts_with(before) && want.ends_with(after)
            }
            _ => segment == want,
        };
        if !fits {
            return false;
        }
    }
    // Every segment of the prefix can match: the route's paths are at it, or under it with one more.
    segments.len() > wanted.len() || !more
}

/// True when `path` is `prefix` or below it (`/api` holds `/api` and `/api/items`, not `/apis`).
pub(crate) fn under(prefix: &str, path: &str) -> bool {
    prefix == "/" || path.strip_prefix(prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// [`under`] when the app compiles: `path` is `prefix` or below it.
pub(crate) const fn under_const(prefix: &str, path: &str) -> bool {
    let (prefix, path) = (prefix.as_bytes(), path.as_bytes());
    if prefix.len() == 1 && prefix[0] == b'/' {
        return true;
    }
    if path.len() < prefix.len() {
        return false;
    }
    let mut i = 0;
    while i < prefix.len() {
        if prefix[i] != path[i] {
            return false;
        }
        i += 1;
    }
    path.len() == prefix.len() || path[prefix.len()] == b'/'
}

/// Whether `prefix` may be given to `App::api` or `App::area`, checked when the app compiles:
/// `"/"` when `root` allows it, or a path like `/admin`: letters, digits, `-`, `_`, `.` and `~`
/// between slashes, without a trailing slash, parameters or `.` and `..` segments. One rule for
/// both, since an area's prefix also names its stylesheet's file.
pub(crate) const fn plain_prefix(prefix: &str, root: bool) -> bool {
    let bytes = prefix.as_bytes();
    if bytes.len() == 1 && bytes[0] == b'/' {
        return root;
    }
    if bytes.len() < 2 || bytes[0] != b'/' {
        return false;
    }
    // Each segment: its start, and whether it is only dots.
    let (mut start, mut i) = (1, 1);
    while i <= bytes.len() {
        if i == bytes.len() || bytes[i] == b'/' {
            let len = i - start;
            let dots = len > 0 && len <= 2 && bytes[start] == b'.' && bytes[i - 1] == b'.';
            if len == 0 || dots {
                return false;
            }
            start = i + 1;
        } else {
            let b = bytes[i];
            if !(b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' || b == b'~') {
                return false;
            }
        }
        i += 1;
    }
    true
}

/// The body of every JSON failure, a Problem Details document (RFC 9457):
/// `{"title":"Not Found","status":404,"detail":"No item 7."}`. `type` is left out, which means
/// `about:blank` (the status says what went wrong), and `detail` is left out when the message is
/// only the status's reason. `members` adds extension members, each starting with a comma.
pub(crate) fn problem(status: StatusCode, message: &str, members: &str) -> String {
    let mut out = String::with_capacity(64 + message.len() + members.len());
    out.push('{');
    let reason = status.canonical_reason();
    if let Some(title) = reason {
        out.push_str(r#""title":"#);
        out.push_str(&json_string(title));
        out.push(',');
    }
    out.push_str(r#""status":"#);
    out.push_str(status.as_str());
    if reason != Some(message) && !message.is_empty() {
        out.push_str(r#","detail":"#);
        out.push_str(&json_string(message));
    }
    out.push_str(members);
    out.push('}');
    out
}

/// What a JSON client is told: the detail for a 4xx (and for anything under `corten dev`), the
/// status's reason for a 5xx.
pub(crate) fn shown(status: StatusCode, detail: Option<&str>, dev: bool) -> &str {
    match detail {
        Some(detail) if dev || !status.is_server_error() => detail,
        _ => status.canonical_reason().unwrap_or("Error"),
    }
}

/// `res` with its failure as the JSON error body (in `shape`, when the API gave one); a success,
/// or a failure with a streamed, encoded or non-plain-text body of the handler's own, is returned unchanged.
pub(crate) fn json_failure(res: Response, dev: bool, shape: Option<&ErrorShape>) -> Response {
    let status = res.status();
    if status.is_client_error() || status.is_server_error() {
        render_json_failure(res, dev, shape, false)
    } else {
        res
    }
}

/// The status is already 4xx or 5xx. A relayed or explicitly untouched answer still passes through.
/// `varied`: the request's mode header and `Accept` chose this JSON over what another client of
/// the route gets (a page route's request for data), so the JSON that replaces the failure names
/// them in `Vary` ([`crate::page::vary_as_the_page`]). An answer returned unchanged is every
/// client's, so it gains nothing.
#[cold]
pub(crate) fn render_json_failure(res: Response, dev: bool, shape: Option<&ErrorShape>, varied: bool) -> Response {
    if res.extensions().get::<crate::answer::Relayed>().is_some() || res.extensions().get::<crate::page::AsIs>().is_some() {
        return res;
    }
    let status = res.status();
    let failed = res.extensions().get::<crate::Failed>().map(|f| f.0.as_ref());
    let detail = failed.or_else(|| plain_failure_text(&res));
    if detail.is_none() && !res.body().is_known_empty() {
        return res;
    }
    let detail = if failed.is_none() {
        if let Some(text) = detail {
            let text = if text.is_empty() { "no usable detail" } else { text };
            if status.is_server_error() {
                tracing::error!(status = status.as_u16(), "corten: request failed: {text}");
            } else {
                tracing::debug!(status = status.as_u16(), "corten: request rejected: {text}");
            }
        }
        detail.filter(|text| !text.is_empty())
    } else {
        detail
    };
    let shown = shown(status, detail, dev);
    // Only what the client may see: a hidden 5xx's message is not replaced by a stand-in.
    let open = dev || !status.is_server_error();
    // Of the refusal alone: an answer a middleware wrote over it has none.
    let fields = crate::extract::RefusedField::of(&res).filter(|_| shape.is_none()).map_or_else(String::new, |field| {
        format!(r#","fields":{{{}:{}}}"#, json_string(&field.name), json_string(&field.message))
    });
    let body = match shape {
        Some(ErrorShape(write)) => write(status, shown),
        None => problem(status, detail.filter(|_| open).unwrap_or(""), &fields).into_bytes(),
    };
    let (mut parts, _) = res.into_parts();
    parts.headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(if shape.is_some() { JSON } else { PROBLEM }));
    // A header map with just one name at this point only has the Content-Type we wrote.
    if parts.headers.keys_len() > 1 {
        parts.headers.remove(header::CONTENT_ENCODING);
        parts.headers.remove(header::CONTENT_LENGTH);
        parts.headers.remove(header::CONTENT_DISPOSITION);
        parts.headers.remove(header::CONTENT_LANGUAGE);
        parts.headers.remove(header::CONTENT_LOCATION);
        if status != StatusCode::RANGE_NOT_SATISFIABLE {
            parts.headers.remove(header::CONTENT_RANGE);
        }
        parts.headers.remove(header::TRANSFER_ENCODING);
        parts.headers.remove(header::TRAILER);
        parts.headers.remove(header::ETAG);
        parts.headers.remove(header::LAST_MODIFIED);
        parts.headers.remove(HeaderName::from_static("content-digest"));
        parts.headers.remove(HeaderName::from_static("repr-digest"));
        parts.headers.remove(HeaderName::from_static("corten-page"));
    }
    if varied {
        crate::page::vary_as_the_page(&mut parts.headers);
    }
    Response::from_parts(parts, Body::from(body))
}

pub(crate) const JSON: &str = "application/json";

/// The media type of a Problem Details document (RFC 9457).
pub(crate) const PROBLEM: &str = "application/problem+json";

/// A `Content-Type` value's or an `Accept` item's media type without its parameters:
/// `text/html` of `text/html; charset=utf-8`, with ASCII whitespace (the space and tab a header
/// may have around it) trimmed. A header's text is ASCII, so no other whitespace can be there.
pub(crate) fn media_type(value: &str) -> &str {
    // Byte by byte: a media type is a few bytes long, and `split_once` starts a search made for
    // long text.
    let end = value.bytes().position(|b| b == b';').unwrap_or(value.len());
    value[..end].trim_ascii()
}

/// A held plain-text failure is ours to render. An empty detail still asks for the generic error;
/// an opaque (streamed, encoded, or another media type) body is not ours to read.
pub(crate) fn plain_failure_text(res: &Response) -> Option<&str> {
    let (bytes, params) = plain_failure(res)?;
    Some(params.and_then(|params| failure_detail(bytes, params)).unwrap_or(""))
}

/// Whether [`plain_failure_text`] reads `res` as a failure of ours, without reading its text: its
/// held body and its type's parameters, which are `None` when it carries more than one
/// `Content-Type`.
pub(crate) fn plain_failure(res: &Response) -> Option<(&[u8], Option<&[u8]>)> {
    let bytes = res.body().held()?;
    let headers = res.headers();
    let value = headers.get(header::CONTENT_TYPE)?.as_bytes();
    let end = value.iter().position(|&b| b == b';').unwrap_or(value.len());
    if !value[..end].trim_ascii().eq_ignore_ascii_case(b"text/plain")
        || (headers.keys_len() > 1
            && (headers.contains_key(header::CONTENT_ENCODING) || headers.contains_key(header::TRANSFER_ENCODING)))
    {
        return None;
    }
    // Content-Type is a singleton (RFC 9110 §8.3). Render the generic error instead of trusting
    // any of the parameters when the plain-text failure carries more than one field.
    if headers.len() > 1 && headers.get_all(header::CONTENT_TYPE).iter().nth(1).is_some() {
        return Some((bytes, None));
    }
    Some((bytes, Some(value.get(end + 1..).unwrap_or_default())))
}

/// Read only known encodings and never turn undecodable bytes into a detail. An absent charset
/// uses UTF-8 for Corten's text; an explicit US-ASCII declaration must contain only ASCII.
fn failure_detail<'a>(bytes: &'a [u8], params: &[u8]) -> Option<&'a str> {
    if bytes.len() > 16 * 1024 {
        return None;
    }
    let params = params.trim_ascii();
    if !params.is_empty() && !params.eq_ignore_ascii_case(b"charset=utf-8") {
        let mut ascii = None;
        for param in crate::cache::split_unquoted(params, b';') {
            let param = param.trim_ascii();
            if param.is_empty() {
                continue;
            }
            let mut pair = param.splitn(2, |&byte| byte == b'=');
            let name = pair.next().filter(|name| crate::http::is_token(name))?;
            let value = pair.next()?;
            if name.eq_ignore_ascii_case(b"charset") {
                if ascii.is_some() {
                    return None;
                }
                let mut charset = [0; 8];
                let mut len = 0;
                parameter_bytes(value, |byte| {
                    if let Some(slot) = charset.get_mut(len) {
                        *slot = byte;
                    }
                    len += 1;
                })?;
                let charset = charset.get(..len)?;
                ascii = if charset.eq_ignore_ascii_case(b"utf-8") {
                    Some(false)
                } else if charset.eq_ignore_ascii_case(b"us-ascii") {
                    Some(true)
                } else {
                    return None;
                };
            } else {
                parameter_bytes(value, |_| {})?;
            }
        }
        if ascii == Some(true) && !bytes.is_ascii() {
            return None;
        }
    }
    std::str::from_utf8(bytes).ok().map(str::trim)
}

/// The bytes of a token or quoted string. A backslash inside a quoted string quotes one byte.
fn parameter_bytes(value: &[u8], mut emit: impl FnMut(u8)) -> Option<()> {
    let Some(quoted) = value.strip_prefix(b"\"") else {
        if !crate::http::is_token(value) {
            return None;
        }
        value.iter().copied().for_each(emit);
        return Some(());
    };
    let mut bytes = quoted.iter().copied();
    while let Some(byte) = bytes.next() {
        match byte {
            b'"' => return bytes.next().is_none().then_some(()),
            b'\\' => emit(bytes.next()?),
            _ => emit(byte),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_media_type_matches_plain_text_without_its_parameters() {
        let mut res = Response::new(Body::from("detail"));
        assert!(plain_failure_text(&res).is_none());
        for (value, plain) in [
            ("text/plain", true),
            ("Text/Plain; charset=utf-8", true),
            (" TEXT/PLAIN ;charset=utf-8", true),
            ("text/plainx", false),
            ("text/plain-x", false),
            ("application/example; note=text/plain", false),
        ] {
            res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(value));
            assert_eq!(plain_failure_text(&res).is_some(), plain, "{value}");
        }
        res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_bytes(b"Text/Plain; note=\"\xe9\"").unwrap());
        assert_eq!(plain_failure_text(&res), Some("detail"), "opaque bytes in parameters do not change the type");
    }

    #[test]
    fn replacing_an_empty_failure_removes_its_content_encoding() {
        let res = Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .header(header::CONTENT_TYPE, "text/plain")
            .header(header::CONTENT_ENCODING, "gzip")
            .body(Body::empty())
            .unwrap();
        let res = json_failure(res, false, None);
        assert_eq!(res.headers()[header::CONTENT_TYPE], PROBLEM);
        assert!(!res.headers().contains_key(header::CONTENT_ENCODING));
    }

    #[derive(crate::Route)]
    #[route("/api")]
    struct ApiRoot;

    #[test]
    fn a_prefix_holds_its_own_path_and_those_below_it() {
        for (prefix, path, held) in [
            ("/api", "/api", true),
            ("/api", "/api/items/1", true),
            ("/api", "/api/items/{id}", true),
            ("/api", "/apis", false),
            ("/api", "/", false),
            ("/api", "/items", false),
            ("/", "/", true),
            ("/", "/anything", true),
        ] {
            assert_eq!(under(prefix, path), held, "{prefix} {path}");
            assert_eq!(under_const(prefix, path), held, "{prefix} {path}, when the app compiles");
        }
    }

    #[test]
    #[should_panic(expected = "given twice")]
    fn a_prefix_is_given_once() {
        let _ = crate::App::new(crate::Routes::new()).api::<ApiRoot>(|api| api).api::<ApiRoot>(|api| api);
    }

    #[test]
    fn a_prefix_is_a_plain_path() {
        for good in ["/api", "/admin/billing", "/a-b_c.d~e", "/v1.2"] {
            assert!(plain_prefix(good, false), "{good}");
        }
        for bad in ["/api/", "api", "", "//api", "/items/{id}", "/a b", "/.", "/a/..", "/a?b"] {
            assert!(!plain_prefix(bad, true), "{bad}");
        }
        assert!(plain_prefix("/", true) && !plain_prefix("/", false), "the root is an API prefix but not an area prefix");
    }

    #[test]
    #[should_panic(expected = "corten: Api::allow_origin takes one origin, not \"*\": Api::allow_any_origin allows every one")]
    fn an_allowed_origin_is_one_origin() {
        let _ = Api::<ApiRoot>::new().allow_origin("*");
    }

    #[test]
    #[should_panic(expected = "corten: Api::allow_origin takes one origin")]
    fn an_allowed_origin_has_no_user() {
        let _ = Api::<ApiRoot>::new().allow_origin("https://u@partner.example");
    }

    #[test]
    #[should_panic(expected = "corten: Api::allow_origin takes one origin")]
    fn an_allowed_origin_has_no_query() {
        let _ = Api::<ApiRoot>::new().allow_origin("https://partner.example?x");
    }

    #[test]
    #[should_panic(expected = "corten: Api::allow_origin takes one origin")]
    fn an_allowed_origin_is_not_null() {
        let _ = Api::<ApiRoot>::new().allow_origin("null");
    }

    #[test]
    #[should_panic(expected = "write the name in its xn-- (punycode) form")]
    fn an_allowed_origin_names_its_host_in_ascii() {
        let _ = Api::<ApiRoot>::new().allow_origin("https://b\u{fc}cher.example");
    }

    #[test]
    #[should_panic(expected = "corten: Api::allow_origin takes one origin a browser sends in Origin")]
    fn an_allowed_origin_is_not_a_websocket_url() {
        let _ = Api::<ApiRoot>::new().allow_origin("wss://partner.example");
    }

    #[test]
    fn an_allowed_origin_is_kept_as_a_browser_sends_it() {
        let api = Api::<ApiRoot>::new()
            .allow_origin("HTTPS://Partner.Example:443/")
            .allow_origin("https://a.example:8443")
            .allow_origin("http://[::1]:80")
            .allow_origin("https://my_app.partner.example")
            .allow_origin("Capacitor://LocalHost/")
            .allow_origin("tauri://localhost")
            .allow_origin("chrome-extension://abcdefghijklmnopabcdefghijklmnop")
            .allow_origin("moz-extension://0b7d2b6e-6d2f-4b8e-9f0a-1c2d3e4f5a6b")
            .allow_origin("capacitor://localhost:80");
        assert_eq!(
            api.origins,
            Origins::Named(
                [
                    "https://partner.example",
                    "https://a.example:8443",
                    "http://[::1]",
                    "https://my_app.partner.example",
                    "capacitor://localhost",
                    "tauri://localhost",
                    "chrome-extension://abcdefghijklmnopabcdefghijklmnop",
                    "moz-extension://0b7d2b6e-6d2f-4b8e-9f0a-1c2d3e4f5a6b",
                    "capacitor://localhost:80",
                ]
                .map(String::from)
                .to_vec()
            )
        );
    }

    /// Each of these is a startup panic: none is an `Origin` a browser could send. All but
    /// `null`, the empty host, the path and `file:` used to start, when the setting was any
    /// `scheme://host`.
    #[test]
    fn an_allowed_origin_that_no_browser_sends_does_not_start() {
        for bad in [
            "null",
            "https://u@partner.example",
            "https://partner.example?x",
            "https://partner.example:",
            "https://partner.1",
            "https://b\u{fc}cher.example",
            "capacitor://localhost?x",
            "capacitor://u@localhost",
            "capacitor://localhost/app",
            "capacitor://localhost#x",
            "capacitor://",
            "1app://localhost",
            "file:///",
            "wss://partner.example",
            "ftp://partner.example",
            "blob:https://partner.example",
        ] {
            let started = std::panic::catch_unwind(|| Api::<ApiRoot>::new().allow_origin(bad));
            assert!(started.is_err(), "{bad:?}");
        }
    }

    #[test]
    fn messages_hide_server_errors_outside_dev_and_escape() {
        assert_eq!(shown(StatusCode::NOT_FOUND, Some("no item 7"), false), "no item 7");
        assert_eq!(shown(StatusCode::INTERNAL_SERVER_ERROR, Some("db password"), false), "Internal Server Error");
        assert_eq!(shown(StatusCode::INTERNAL_SERVER_ERROR, Some("db down"), true), "db down");
        assert_eq!(
            problem(StatusCode::BAD_REQUEST, "a \"b\" <c>", ""),
            r#"{"title":"Bad Request","status":400,"detail":"a \"b\" \u003cc>"}"#
        );
        assert_eq!(
            problem(StatusCode::TOO_MANY_REQUESTS, "Too Many Requests", ""),
            r#"{"title":"Too Many Requests","status":429}"#,
            "a message that is only the reason is not repeated as the detail"
        );
        let unnamed = StatusCode::from_u16(499).unwrap();
        assert_eq!(
            problem(unnamed, "Gone fishing", r#","x":1"#),
            r#"{"status":499,"detail":"Gone fishing","x":1}"#,
            "no reason, no title"
        );
        assert_eq!(problem(StatusCode::from_u16(599).unwrap(), "", ""), r#"{"status":599}"#, "nothing to tell, no detail");
    }
}
