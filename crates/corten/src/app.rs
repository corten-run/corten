//! [`App`]: an app's routes with the production pieces around them, configured by defaults.

use std::{convert::Infallible, future::Future, marker::PhantomData, pin::Pin, sync::Arc, time::Duration};

use futures_util::{stream, StreamExt};
use http::header;

use crate::{
    api::{Api, Mount},
    assets::Assets,
    cache::{self, Seen},
    client::{Accepted, Peer},
    handler::Request,
    listener::Listener,
    middleware::Middleware,
    page::{self, default_error_page, error_page_fn, Asked, ErrorPageFn, Failure, RequestPage, Shared},
    pwa::Pwa,
    response::Response,
    route::{Methods, Prefix, Route as TypedRoute, Routes},
    router::{get, Route, Router, Table},
    security::{Applied, Csp, NonceSlot, Origin, Policy},
    signal::{self, Watch},
    sse::Event,
    task::{Finishing, Running, Serves, Serving, Task},
    Mode, Signal,
};

type ReadyFn = Arc<dyn Fn() -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync>;

/// A part of an app under the prefix `P` (a [`Prefix`]: a route's path, or a prefix with no page), filled in by the
/// function given to [`App::area`]: its routes and the components only its pages render. Who may
/// use its routes is in their handlers' types: a routes module with `caller = Staff` holds every
/// handler in it to taking `Caller<Staff>` ([`crate::routes`]).
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(Route)]
/// #[route("/admin")]
/// struct Admin;
///
/// #[derive(Route)]
/// #[route("/admin/users/{id}")]
/// struct AdminUser<'a> { id: &'a str }
///
/// async fn dashboard(req: Req) -> HtmlResult {
///     req.page(html! { <Layout req={&req} title="Admin"><h1>"Admin"</h1></Layout> })
/// }
/// # #[component]
/// # fn Layout(req: &Req, title: &str, children: impl Render) -> impl Document {
/// #     html! { <html lang={req.lang()}><head><title>{title}</title><Corten /></head><body><main>{children}</main></body></html> }
/// # }
///
/// fn app(pages: Routes) -> App {
///     App::new(pages).area::<Admin>(|admin| admin.route::<Admin>(get(dashboard)).route::<AdminUser>(get(dashboard)))
/// }
/// # let _ = app(Routes::new()).router();
/// ```
///
/// A library that ships an area is a function, `pub fn admin(area: Area<Admin>) -> Area<Admin>`,
/// that the app passes to [`App::area`].
pub struct Area<P> {
    routes: Table,
    pages: Vec<(&'static str, bool)>,
    /// Its routes with text after a parameter, for [`crate::route::assert_no_clash_with`].
    with_text: Vec<&'static str>,
    components: Vec<crate::Component>,
    deadline: Option<Option<Duration>>,
    body_limit: Option<usize>,
    sources: crate::security::Sources,
    middleware: Vec<Arc<dyn crate::middleware::Erased>>,
    /// Corten's own routes served with its routes (an MCP endpoint's metadata), outside its
    /// prefix, so neither its stylesheet nor its middleware applies to them.
    companions: Vec<(String, crate::router::MethodSet)>,
    /// Its routes that say `unstaged`, which the app serves outside its stages.
    unstaged: crate::route::UnstagedRoutes,
    types: PhantomData<fn() -> P>,
}

impl<P: Prefix> Area<P> {
    /// A route of the area, at `R::PATH`: `.route::<AdminUser>(get(user).post(save))`, with
    /// `.with_state(state)` on the [`Methods`] when its handlers take `State`. `R`'s path is at
    /// or under the area's prefix, or the app does not build, so no route of the area is served
    /// outside its stylesheet:
    ///
    /// ```compile_fail,E0080
    /// # use corten::prelude::*;
    /// #[derive(Route)]
    /// #[route("/admin")]
    /// struct Admin;
    ///
    /// #[derive(Route)]
    /// #[route("/admn/users")]
    /// struct Users;
    ///
    /// let app = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<Users>(get(|| async { "users" })));
    /// # let _ = app.router();
    /// ```
    ///
    /// A `Route` written by hand has a path of the shape `#[derive(Route)]` writes (each parameter
    /// a whole segment, the text characters a browser sends as they are, here not `|`), so
    /// [`crate::Req::serves`] knows which route the router picks. Text after a parameter in its
    /// segment (`/feeds/{name}.atom`) takes `#[derive(Route)]`:
    ///
    /// ```compile_fail,E0080
    /// # use corten::prelude::*;
    /// #[derive(Route)]
    /// #[route("/admin")]
    /// struct Admin;
    ///
    /// struct Item;
    /// impl corten::Route for Item {
    ///     type Data = corten::route::NoData;
    ///     const PATH: &'static str = "/admin/a|b";
    ///     fn write_href(&self, out: &mut String, _: bool) {
    ///         out.push_str("/admin/a|b");
    ///     }
    /// }
    ///
    /// let app = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<Item>(get(|| async { "item" })));
    /// # let _ = app.router();
    /// ```
    ///
    /// Nor has it a `.` or `..` segment, which a browser resolves away before it asks, so no link
    /// would reach the route (docs/design.md#limit-path-values):
    ///
    /// ```compile_fail,E0080
    /// # use corten::prelude::*;
    /// #[derive(Route)]
    /// #[route("/admin")]
    /// struct Admin;
    ///
    /// struct Item;
    /// impl corten::Route for Item {
    ///     type Data = corten::route::NoData;
    ///     const PATH: &'static str = "/admin/a/../b";
    ///     fn write_href(&self, out: &mut String, _: bool) {
    ///         out.push_str("/admin/b");
    ///     }
    /// }
    ///
    /// let app = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<Item>(get(|| async { "item" })));
    /// # let _ = app.router();
    /// ```
    ///
    /// A route that says `data = T` (its `Route::Data` is `HasData<T>`) takes only a `get` that
    /// answers a screen of `T`, here as in its routes module, so mounted again by hand with one that
    /// answers a page, whose read would get no data, it does not compile:
    ///
    #[cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
    #[cfg_attr(not(feature = "json"), doc = "```ignore")]
    /// use corten::prelude::*;
    ///
    /// #[derive(ToJson)]
    /// pub struct SetListing { name: String }
    ///
    /// #[derive(ToJson)]
    /// pub struct Order { id: u32 }
    ///
    /// #[derive(Route)]
    /// #[route("/admin")]
    /// struct Admin;
    ///
    /// #[corten::routes]
    /// pub mod url {
    ///     #[route("/admin/sets", get = sets, data = SetListing)]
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
    ///     let app = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<url::Sets>(get(mounted)));
    ///     let _ = app.router();
    /// }
    /// ```
    ///
    /// Nor with one that answers a screen of other data, which a script's `ScreenUrl<SetListing>`
    /// would take for the route's:
    ///
    #[cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
    #[cfg_attr(not(feature = "json"), doc = "```ignore")]
    /// use corten::prelude::*;
    ///
    /// #[derive(ToJson)]
    /// pub struct SetListing { name: String }
    ///
    /// #[derive(ToJson)]
    /// pub struct Order { id: u32 }
    ///
    /// #[derive(Route)]
    /// #[route("/admin")]
    /// struct Admin;
    ///
    /// #[corten::routes]
    /// pub mod url {
    ///     #[route("/admin/sets", get = sets, data = SetListing)]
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
    /// async fn mounted(req: Req) -> HtmlResult<corten::Screen<Order>> {
    ///     req.screen(&Order { id: 7 }, doc("Order"))
    /// }
    ///
    /// fn main() {
    ///     let _ = (sets, url::router);
    ///     let app = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<url::Sets>(get(mounted)));
    ///     let _ = app.router();
    /// }
    /// ```
    ///
    /// With a `get` that answers a screen of `SetListing` it compiles, as the same app with
    /// `get(sets)`:
    ///
    #[cfg_attr(feature = "json", doc = "```")]
    #[cfg_attr(not(feature = "json"), doc = "```ignore")]
    /// use corten::prelude::*;
    ///
    /// #[derive(ToJson)]
    /// pub struct SetListing { name: String }
    ///
    /// #[derive(Route)]
    /// #[route("/admin")]
    /// struct Admin;
    ///
    /// #[corten::routes]
    /// pub mod url {
    ///     #[route("/admin/sets", get = sets, data = SetListing)]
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
    ///     let _ = url::router;
    ///     let app = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<url::Sets>(get(sets)));
    ///     let _ = app.router();
    /// }
    /// ```
    pub fn route<R: TypedRoute>(
        mut self,
        methods: Methods<(), impl crate::answer::AnswerKind + crate::route::__private::DataMatches<R::Data>>,
    ) -> Self {
        crate::route::mounted_with::<R, _, _>(&methods);
        self.place::<R>(methods.1);
        if let Some(companion) = methods.2 {
            self.companions.push((companion.0)(R::PATH));
        }
        self.unstaged.named::<R, _>(&methods.0, Some(P::PREFIX));
        self.routes = crate::route::written::<R, ()>(self.routes, methods.0);
        self
    }

    /// Used by `#[corten::routes(area = ..)]`: `R`'s handlers at its path, a route that says
    /// `unstaged`, which the app serves outside its stages, the area's among them. Not a public
    /// API.
    #[doc(hidden)]
    pub fn __unstaged_route<R: TypedRoute>(mut self, methods: crate::route::__private::UnstagedMethods) -> Self {
        self.place::<R>(false);
        self.unstaged.add::<R>(methods, Some(P::PREFIX));
        self
    }

    /// Holds `R` to the area's prefix and the shape of a route's path, and adds it to the area's
    /// paths (`get`: whether it has a `GET` page).
    fn place<R: TypedRoute>(&mut self, get: bool) {
        const {
            assert!(
                crate::api::under_const(P::PREFIX, R::PATH),
                "corten: a route of an area is at or under its prefix (the note below names the area's prefix and the route)"
            );
            assert!(
                crate::route::route_shaped(R::PATH),
                "corten: a route's path has the shape #[derive(Route)] writes: whole-segment parameters like /items/{{id}} and plain text, no . or .. segment (the note below names the route)"
            );
        };
        // Before the router, which would merge the two or refuse them less clearly.
        if R::WRITTEN != R::PATH || !self.with_text.is_empty() {
            let earlier: Vec<&str> = self.pages.iter().map(|(p, _)| *p).collect();
            crate::route::assert_no_clash_with(&earlier, &self.with_text, R::WRITTEN);
        }
        if R::WRITTEN != R::PATH {
            self.with_text.push(R::WRITTEN);
        }
        self.pages.push((R::WRITTEN, get));
    }

    /// Components only this area's pages render: `.components(&[AdminTable, SalesChart])`. Their
    /// stylesheets are joined into a file of the area's own (`sections/admin.css` for `/admin`),
    /// linked after `components.css` from the pages at the prefix and under it, so other pages
    /// do not download them, and from the patches the area's handlers answer, so a page outside
    /// the area downloads it when such a patch lands there (whatever the patch renders); their
    /// scripts are served as with [`App::components`].
    ///
    /// A client navigation into the area loads its stylesheet before it swaps the page in, and
    /// the stylesheet stays (its rules only match its components' classes). A page under nested
    /// areas (`/admin` and `/admin/reports`) links each one's stylesheet.
    ///
    /// A component that pages in several areas render is listed in each of them: its rules are
    /// in one file those areas share (`sections/search+categories.css`), linked from their pages
    /// only, with any other component the same areas list. One that most pages render belongs in
    /// [`App::components`] instead (a component with a stylesheet is in one or the other), and so
    /// does a token file (`tokens!`), which styles every page. In a debug build (a router test,
    /// `corten dev`) a page outside an area that renders one of its components is an error that
    /// names both; a patch is checked against its own URL. Without areas there is one stylesheet,
    /// which is the right choice until a part of the app most visitors never open adds enough CSS
    /// to measure (see the styles guide).
    pub fn components(mut self, components: &[crate::Component]) -> Self {
        self.components.extend_from_slice(components);
        self
    }

    /// How long a request at the prefix or under it may take to start its answer, in place of
    /// [`App::deadline`]: `.deadline(Duration::from_secs(120))` for reports that take a while, so
    /// every other page keeps the app's. Past it the answer is the 503 error page and the
    /// request's [`crate::Signal`] aborts with [`crate::Abort::Deadline`], as at the app's. In
    /// nested areas the innermost that sets one decides. An [`App::api`] under the prefix with no
    /// deadline of its own, nor one from an API around it, takes it too, answered with the JSON
    /// 503. `None` removes it, for routes that bound themselves. A route that says `unstaged`
    /// has no deadline.
    pub fn deadline(mut self, deadline: impl Into<Option<Duration>>) -> Self {
        self.deadline = Some(deadline.into());
        self
    }

    /// The most of a request body, in bytes, that [`crate::http::Bytes`], `String`, [`crate::Json`] and
    /// [`crate::Form`] read at the prefix or under it, and what an [`crate::Upload`] keeps unless
    /// its handler sets its own, in place of [`App::body_limit`]: `.body_limit(64 << 10)` for an
    /// area of short forms, or `.body_limit(16 << 20)` for one that takes large documents, so
    /// every other page keeps the app's. Over it the answer is a 413. In nested areas the
    /// innermost that sets one decides, and an [`App::api`] under the prefix with no limit of its
    /// own, nor one from an API around it, takes it too. A raised limit is held for a slow client
    /// until the deadline ([`Area::deadline`]), so a prefix that raises one keeps a deadline.
    pub fn body_limit(mut self, bytes: usize) -> Self {
        self.body_limit = Some(bytes);
        self
    }

    /// A step of the area's own in each request at its prefix or under it (a write limit, an
    /// audit log): its routes but one that says `unstaged`, its nested areas' and an unknown URL
    /// there, as with its
    /// [`deadline`](Area::deadline) and [`policy`](Area::policy). It runs after the app's
    /// middleware ([`App::middleware`]) and before the handler: `.middleware(WriteLimit::new(20))`,
    /// or a tuple run in order. Given again, it runs after what was given before; an outer area's
    /// runs before an inner one's. A request anywhere else never meets it. It refuses with a
    /// [`crate::Refused`], answered as a [`crate::Caller`]'s refusal is; see
    /// [`crate::middleware`].
    pub fn middleware<M: Middleware>(mut self, middleware: M) -> Self {
        self.middleware.push(crate::middleware::Within::<_, App>::erased(middleware));
        self
    }

    /// What the area's pages add to the app's [`Policy`] (its Content-Security-Policy, a looser
    /// `Cross-Origin-Opener-Policy`, a powerful feature `Permissions-Policy` otherwise denies,
    /// [`crate::security::Feature`]): a payment provider's scripts and frames on the payment pages,
    /// style attributes on pages that show rich text written with them, and not on every other page
    /// (a size drawn from data needs none: it is a custom property, [`crate::style::Var`]). Only adding is possible, so a page in the
    /// area never allows less than the app; nested areas add up, outermost first. A stricter
    /// `Referrer-Policy` ([`crate::security::Sources::referrer`]) is the one way an area sends
    /// less, for every answer under it, an API's included, but a route's that says `unstaged`.
    ///
    /// ```
    /// use corten::prelude::*;
    ///
    /// #[corten::routes(area = Payments)]
    /// mod url {
    ///     #[route("/pay")]
    ///     pub struct Payments;
    ///
    ///     #[route("/pay/{id}", get = pay)]
    ///     pub struct Pay<'a> {
    ///         pub id: &'a str,
    ///     }
    /// }
    /// # async fn pay(_: Params<url::Pay<'_>>) -> &'static str { "pay" }
    ///
    /// fn app(routes: Routes) -> App {
    ///     App::new(routes).area(|area| {
    ///         url::area(area).policy(|p| {
    ///             p.script_src("https://js.stripe.com").frame_src("https://js.stripe.com").connect_src("https://api.stripe.com")
    ///         })
    ///     })
    /// }
    /// # let _ = app(Routes::new()).router();
    /// ```
    ///
    /// Each area's header is built once, at startup. A document keeps the policy it loaded with,
    /// so a client navigation into or out of such an area loads the page in full (its shell key
    /// differs); a patch from the area's routes is applied under the policy of the page it lands
    /// on, and a page that answers a form from a page under another policy reloads that page. A
    /// request finds its area's policy once, by path, and only when some area adds something the
    /// app's policy lacks (a source, a looser `Cross-Origin-Opener-Policy`, a feature or a stricter
    /// `Referrer-Policy`). A policy for one route is an area of one page.
    ///
    /// What is the whole app's (the names it answers to, HSTS, other sites' writes) is not an
    /// area's to change:
    ///
    /// ```compile_fail,E0599
    /// # use corten::prelude::*;
    /// # #[derive(Route)]
    /// # #[route("/pay")]
    /// # struct Pay;
    /// let app = App::new(Routes::new()).area::<Pay>(|area| area.policy(|p| p.allow_origin("https://other.example")));
    /// ```
    pub fn policy(mut self, add: impl FnOnce(crate::security::Sources) -> crate::security::Sources) -> Self {
        self.sources = add(std::mem::take(&mut self.sources));
        self
    }
}

/// An [`Area`] given to [`App::area`], without its type.
struct Placed {
    prefix: &'static str,
    routes: Table,
    pages: Vec<(&'static str, bool)>,
    /// The paths of Corten's own routes served with its routes ([`Area`]'s `companions`).
    companions: Vec<String>,
    components: Vec<crate::Component>,
    deadline: Option<Option<Duration>>,
    body_limit: Option<usize>,
    sources: crate::security::Sources,
    middleware: Vec<Arc<dyn crate::middleware::Erased>>,
}

/// An app: its routes, plus everything around them that every production app needs, on by
/// default. `M` is the app's own [`Middleware`] (`()` until [`App::middleware`]).
/// `corten::serve(App::new(routes)).await` gives, in a fixed order ([`crate::middleware`]):
///
/// - security headers, a CSP (Corten's inline tags allowed by hash, a nonce only when the page
///   asks for one), and a check that refuses cross-site writes ([`Policy::new`]; change it with
///   [`App::policy`]);
/// - `Cache-Control: private, no-cache` on what the app renders, unless a route answers
///   [`crate::Public`] (see [`crate::cache`]);
/// - error pages for failed requests, unknown URLs and handlers that panic, in the request's mode
///   ([`App::error_page`], the app's own in its layout), with the error shown under `corten dev`,
///   and JSON for a JSON route ([`crate::JsonResult`]);
/// - the scripts of the app's components and its components' stylesheets joined into one file
///   ([`App::components`]), at content-versioned, immutable URLs, each script preloaded on the
///   pages whose handlers use it, and the same for the static files the app compiles in
///   ([`App::assets`]);
/// - `/health/live` and `/health/ready`, the runtime at a versioned URL;
/// - compression of pages and static files (feature `compress`);
/// - under `corten dev` (`CORTEN_DEV=1`): open pages reload when the server restarts.
///
/// Who is asking is not the app's: a handler that needs it takes a [`crate::Caller`].
///
/// ```ignore
/// App::new(url::router())
///     .error_page(views::error_page, db.clone())     // failed requests, in the app's layout
///     .middleware((RequestId, RateLimit))            // the app's own steps, in this order
///     .area(|area| admin::area(area).components(&[SalesChart]))
///     .pwa(Pwa::new(Manifest::new("Shop", "Shop").icon(Static::ICONS_192_PNG, "192x192")))
/// ```
pub struct App<M = ()> {
    routes: Table,
    connect: Option<Route>,
    /// The app's route patterns and whether each has a `GET` handler ([`crate::Req::serves`]);
    /// the areas' are added in `router`.
    pages: Vec<(&'static str, bool)>,
    /// The routes that say `unstaged`, the areas' and APIs' too: served outside the stages.
    unstaged: crate::route::UnstagedRoutes,
    /// The app's, and whether it can read the visitor's address ([`ErrorPageFn::READS_ADDRESS`]).
    error_page: Option<(Box<page::ErrorPage>, bool)>,
    policy: Policy,
    /// The static directory `embed!` compiled in (`App::assets`): where it was read, and its files.
    static_files: Option<StaticFiles>,
    pwa: Option<Pwa>,
    ready: Option<ReadyFn>,
    /// How long `/health/ready` waits for the app's check (`App::ready_within`).
    ready_within: Duration,
    locales: Option<&'static [&'static str]>,
    client_zone: bool,
    #[cfg(feature = "zones")]
    zoned_dates: bool,
    dev: Option<bool>,
    components: Vec<crate::Component>,
    areas: Vec<Placed>,
    deadline: Option<Duration>,
    body_limit: usize,
    apis: Vec<(Mount, Table)>,
    /// The APIs' route paths as written, checked with the pages' when the router is built.
    api_paths: Vec<&'static str>,
    tasks: Vec<Task>,
    grace: Duration,
    /// Work its handlers finish whether or not they are dropped ([`Signal::finish`]), which
    /// `serve` waits for at shutdown.
    finishing: Arc<Finishing>,
    connections: Connections,
    /// Which connection settings the app was given by name ([`Set`]), for a [`Server`] of other
    /// settings to refuse it by ([`App::under`]). Written by the setters, read once as it starts.
    set: u8,
    /// It is served until the process is asked to stop ([`serve`], [`serve_on`] and the
    /// wrapped two), so its server's stop is the process's drain and nothing else
    /// ([`Started::drains`]).
    drains: bool,
    layers: Vec<Box<dyn FnOnce(Router) -> Router + Send>>,
    access_log: bool,
    /// The values only the layout shows ([`App::layout_read`]).
    layout_reads: Vec<Arc<dyn crate::layout::Erased>>,
    /// How many bytes of `Public` answers the app keeps ([`App::kept_answers`]).
    kept: usize,
    invalidation: Option<crate::KeptAnswers>,
    /// How many bytes compressed streams' coders may hold at once ([`App::compressed_streams`]);
    /// `None` leaves the process's budget as it is.
    #[cfg(feature = "compress-rust")]
    compressed_streams: Option<usize>,
    /// How many bytes of answers sent again a thread holds compressed ([`App::repeated_answers`]).
    #[cfg(feature = "compress-rust")]
    repeated: usize,
    middleware: M,
}

/// How [`serve`] holds connections: how long a request's head may take, how large it may be,
/// how long an answer may wait for the client to take it, how many may be open at once, and how
/// long they may go on once shutdown begins.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Connections {
    pub header_timeout: Option<Duration>,
    pub head: usize,
    pub send_timeout: Option<Duration>,
    pub max: Option<usize>,
    /// [`App::per_core`].
    pub per_core: bool,
    /// [`App::per_core_sockets`]: None chooses by the number of workers ([`OWN_SOCKETS_FROM`]).
    pub sockets: Option<bool>,
    /// How long a connection may go on once shutdown begins, set by `run` (`App::drain`).
    pub drain: Drain,
    #[cfg(test)]
    pub(crate) reference: bool,
    #[cfg(test)]
    pub(crate) eager_policy: bool,
    /// How long a connection waits for a request before it frees its buffers, where a test sets
    /// it other than [crate::watch::FREE_AFTER] and can move it while the server runs.
    #[cfg(test)]
    pub(crate) free_after: Option<&'static crate::watch::TestMark>,
    /// Only an app with an authority-form handler needs a transport offer for CONNECT.
    pub tunnels: bool,
    /// [`App::strict_pipelining`].
    pub strict_pipelining: bool,
    /// The number its connections carry once it serves (`serve_started`); none until then, and
    /// for a tower service's server.
    pub(crate) server: Serves,
}

/// How long a connection still answering may go on once shutdown begins: the longer of the grace
/// and the deadline of the request it is answering.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Drain {
    /// [`App::shutdown_grace`].
    pub grace: Duration,
    /// The longer of the grace and the longest deadline: every connection's bound when every
    /// route has the app's deadline, and the bound of one whose request's deadline is not known.
    pub most: Duration,
    /// Some area or API sets a deadline other than the app's, so each connection keeps the
    /// deadline of the request it is answering ([`Bound`]).
    pub each: bool,
}

/// The deadline of the request a connection is answering, when routes' deadlines differ
/// ([`Drain::each`]): none before its first request, not yet known once a request arrives, set by
/// the request's `Layer` (through [`crate::client::WithPeer`]), and read by the connection's task
/// once shutdown begins. A request whose `Layer` runs on a task of its own (a layer of the app's
/// that spawns the call), or that a layer of the app's holds or answers itself, leaves it not
/// known: its connection has the grace, and [`Drain::most`] if it is still not known then. The
/// bound keeps a request's deadline until the next request resets it to unknown.
#[derive(Debug)]
pub(crate) struct Bound(std::sync::atomic::AtomicU64);

impl Bound {
    /// No request yet: the grace.
    const NONE: u64 = u64::MAX;
    /// A request whose deadline is not known yet.
    const UNKNOWN: u64 = u64::MAX - 1;
    /// A request with no deadline (`None`): the longest, as when every route has the app's.
    const MOST: u64 = u64::MAX - 2;

    pub(crate) fn new() -> Self {
        Bound(std::sync::atomic::AtomicU64::new(Self::NONE))
    }

    fn arrived(&self) {
        self.0.store(Self::UNKNOWN, std::sync::atomic::Ordering::Relaxed);
    }

    pub(crate) fn set(&self, deadline: Option<Duration>) {
        let nanos = deadline.map_or(Self::MOST, |deadline| deadline.as_nanos().min(u128::from(Self::MOST - 1)) as u64);
        self.0.store(nanos, std::sync::atomic::Ordering::Relaxed);
    }

    /// How long its connection may go on once shutdown begins; `settled` once the connection has
    /// waited for the grace, after which a deadline still not known is taken as the longest.
    fn drain(&self, drain: Drain, settled: bool) -> Duration {
        match self.0.load(std::sync::atomic::Ordering::Relaxed) {
            Self::NONE => drain.grace,
            Self::UNKNOWN if settled => drain.most,
            Self::UNKNOWN => drain.grace,
            Self::MOST => drain.most,
            nanos => drain.grace.max(Duration::from_nanos(nanos)),
        }
    }
}

/// [`App::deadline`] unless set.
const DEADLINE: Duration = Duration::from_secs(30);

/// [`App::shutdown_grace`] unless set.
const GRACE: Duration = Duration::from_secs(5);

/// [`App::max_request_head`] unless set: 32 KiB (`docs/design.md`, Choices).
pub(crate) const REQUEST_HEAD: usize = 32 * 1024;

impl Default for Connections {
    fn default() -> Self {
        Connections {
            header_timeout: Some(Duration::from_secs(30)),
            head: REQUEST_HEAD,
            send_timeout: Some(Duration::from_secs(60)),
            max: None,
            per_core: false,
            sockets: None,
            drain: Drain { grace: GRACE, most: GRACE.max(DEADLINE), each: false },
            #[cfg(test)]
            reference: false,
            #[cfg(test)]
            eager_policy: false,
            #[cfg(test)]
            free_after: None,
            tunnels: false,
            strict_pipelining: false,
            server: Serves::NONE,
        }
    }
}

/// Corten's HTTP/1 server and connection limits. It serves what [`Serve`] names: an infallible
/// tower service, an [`App`], the [`Router`] taken out of one, or an API with no app ([`Alone`]).
/// An app is served as [`serve`] serves it ([`App::server`]), an API with no app the same way, and
/// a router as [`App::router`] says.
///
/// For a tower service it drives the service on each connection, without an [`App`]. No
/// application policy is added: the service owns origin checks, response security, cache
/// policy, error handling, and any request deadline. The server enforces HTTP framing and
/// checks the request target and authority without restricting which hosts are allowed. It
/// refuses CONNECT. A Corten router inside the service switches protocols as it does under
/// [`serve`] ([`crate::upgrade::Upgrade`]). The server sends no other `101`: it answers an empty
/// error and closes, `400` for a switch whose request had not all arrived and `500` for the rest.
/// It shares the head and send limits, connection accounting, and graceful drain of [`serve`], and
/// as it starts on Linux it too raises the process's soft limit on open files to its hard limit.
///
/// By default there is no connection cap, body-read limit, or request deadline. A slow client
/// can occupy a connection or a service permit. Set [`Server::max_connections`] and enforce
/// body limits and request deadlines in the service or a proxy. [`Server::header_timeout`]
/// and [`Server::send_timeout`] cover admission and write progress, not body reads.
///
/// ```no_run
/// use corten::{Server, http::{Request, Response}};
/// use std::convert::Infallible;
///
/// # async fn example() -> std::io::Result<()> {
/// let service = tower::service_fn(|_: Request| async {
///     Ok::<_, Infallible>(Response::new("ok".into()))
/// });
/// Server::default()
///     .serve_on(corten::listeners(3000).await?, service, corten::shutdown_signal())
///     .await
/// # }
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Server(pub(crate) Connections);

impl Default for Server {
    fn default() -> Self {
        // No app deadline to extend a plain service's drain.
        Self(Connections { drain: Drain { grace: GRACE, most: GRACE, each: false }, ..Connections::default() })
    }
}

impl Server {
    /// Bounds connection idle time from acceptance (including a handshake) or the previous
    /// reply's flush: 30 seconds by default. Waiting for readiness uses the time left on that
    /// same clock. At expiry a complete head that can dispatch is answered; a complete head
    /// still waiting for readiness gets a `503` and a close. With no complete head the server
    /// closes without a reply. `None` removes this bound. It is not a body-read timeout.
    /// With this and [`Server::send_timeout`] both `None` no idle connection frees its buffers
    /// (see [`App::header_timeout`]).
    pub fn header_timeout(mut self, timeout: impl Into<Option<Duration>>) -> Self {
        self.0.header_timeout = timeout.into();
        self
    }

    /// Bounds the wait for write progress: 60 seconds by default. See [`App::send_timeout`].
    /// With this and [`Server::header_timeout`] both `None` no idle connection frees its buffers.
    pub fn send_timeout(mut self, timeout: impl Into<Option<Duration>>) -> Self {
        self.0.send_timeout = timeout.into();
        self
    }

    /// Bounds each request's head and chunked trailers, in bytes: 32 KiB by default.
    /// See [`App::max_request_head`].
    pub fn max_request_head(mut self, bytes: usize) -> Self {
        assert!(bytes > 0, "corten: max_request_head is at least 1 byte");
        self.0.head = bytes;
        self
    }

    /// Caps open connections across listeners and workers, including handshakes.
    /// See [`App::max_connections`].
    pub fn max_connections(mut self, max: usize) -> Self {
        assert!(max > 0, "corten: max_connections is at least 1");
        self.0.max = Some(max);
        self
    }

    /// How long, once shutdown begins, a tower service's connections in progress may go on, and
    /// an app's tasks and the work its handlers left behind ([`crate::Signal::finish`]): five
    /// seconds by default. A connection answering a request of an app's or its router's has the
    /// longer of this and that request's deadline, as [`App::shutdown_grace`] says.
    pub fn shutdown_grace(mut self, grace: Duration) -> Self {
        self.0.drain = Drain { grace, most: grace, each: false };
        self
    }

    /// On Linux use shared single-threaded workers; elsewhere stay on the calling runtime.
    /// See [`App::per_core`] for connection affinity, fallbacks, and blocking work.
    pub fn per_core(mut self) -> Self {
        self.0.per_core = true;
        self
    }

    /// [`Server::per_core`], with each worker accepting from a TCP listening socket of its own
    /// (`true`) or every worker from the one socket (`false`), whatever the number of workers.
    /// See [`App::per_core_sockets`] for the trade.
    pub fn per_core_sockets(mut self, each: bool) -> Self {
        self.0.per_core = true;
        self.0.sockets = Some(each);
        self
    }

    /// Optionally flush each reply before starting the next pipelined request.
    /// See [`App::strict_pipelining`].
    pub fn strict_pipelining(mut self, enabled: bool) -> Self {
        self.0.strict_pipelining = enabled;
        self
    }

    /// Serve a service on supplied listeners until `stop` resolves, then drop the server's copies
    /// of the listeners and drain accepted connections. A service clone belongs to one connection;
    /// only a complete, valid request head waits for Tower readiness. Like `App`, it polls the
    /// connection before observing shutdown, so it may answer a head arriving on the same wake.
    /// A complete head dispatches if the service is ready on that poll; once shutdown is observed,
    /// a still-pending head gets `503` and a close without dispatching. A tower service's calls
    /// and writes in progress have [`Server::shutdown_grace`] to finish, and those of an app or
    /// its router the longer of that and their request's deadline; the server then drops their
    /// futures and sockets.
    ///
    /// A custom `stop` future stops this server without starting process-wide drain.
    /// [`crate::shutdown_signal`] starts that drain: live streams end and protocol switch and
    /// CONNECT callbacks are notified as described in [`crate::upgrade::Stream`]. The server's
    /// own stop tells the callbacks it handed a socket to as well, whatever it serves. Given
    /// an [`App`] or its router, it also ends the live streams it accepted ([`crate::live`]),
    /// and the work its handlers finish ([`crate::Signal::finish`]) is told and waited for.
    /// For a tower service, other work spawned apart from the call is not cancelled or waited
    /// for by `Server`; give it its own stop signal. Passing `app.router()` serves that router on the app's
    /// connection with its routes' deadlines at the drain, and uses neither the App's
    /// connection settings nor its tasks ([`App::router`]). Convert service errors to
    /// responses before serving.
    ///
    /// A socket a protocol switch handed to its callback is no request in progress: the server
    /// returns without it, and it closes when the callback drops its stream. Until then it
    /// counts against this server's [`Server::max_connections`], and not against that of a
    /// server started after this one has returned.
    ///
    /// A process may have 32,767 of these servers given an app or a router at once, one that
    /// has returned with a connection still open among them; one more returns an error as it
    /// starts.
    ///
    /// `Server::serve_tcp` keeps the backlog already chosen on each supplied TCP listener; it
    /// does not apply `serve`'s shared-listener sizing to an app-owned socket.
    ///
    /// ```compile_fail
    /// use corten::{Server, http::{Request, Response}};
    /// let service = tower::service_fn(|_: Request| async {
    ///     Err::<Response, _>(std::io::Error::other("failed"))
    /// });
    /// let listeners: Vec<tokio::net::TcpListener> = Vec::new();
    /// let _serve = Server::default().serve_on(listeners, service, std::future::pending());
    /// ```
    pub async fn serve_on<L, S>(self, listeners: Vec<L>, service: S, stop: impl Future<Output = ()>) -> std::io::Result<()>
    where
        L: Listener,
        L::Addr: std::fmt::Debug + 'static,
        S: Serve,
    {
        self.serve_wrapped_impl(listeners, plain, service, stop).await
    }

    /// Like [`Server::serve_on`], but takes sole ownership of the TCP sockets (for example,
    /// [`listeners`]' sockets). On Linux shutdown also stops listening if a blocked per-core
    /// worker still holds a copy. It keeps the backlog already chosen on each supplied listener;
    /// only [`serve`] may raise the shared backlog of sockets it opened itself. Do not use this
    /// with sockets another server or supervisor shares.
    pub async fn serve_tcp<S>(
        self,
        listeners: Vec<tokio::net::TcpListener>,
        service: S,
        stop: impl Future<Output = ()>,
    ) -> std::io::Result<()>
    where
        S: Serve,
    {
        if listeners.is_empty() {
            return Err(no_listeners("Server::serve_tcp"));
        }
        #[cfg(target_os = "linux")]
        if self.0.per_core {
            return self.run(listeners, plain, service, stop, prepare_owned_tcp).await;
        }
        self.serve_on(listeners, service, stop).await
    }

    /// Like [`Server::serve_on`] with a handshake before HTTP, held to the same timeout and cap.
    /// The IO must follow the flush and wakeup contract of [`serve_wrapped`].
    pub async fn serve_wrapped<L, W, F, Io, E, S>(
        self,
        listeners: Vec<L>,
        wrap: W,
        service: S,
        stop: impl Future<Output = ()>,
    ) -> std::io::Result<()>
    where
        L: Listener,
        L::Addr: std::fmt::Debug + 'static,
        W: Fn(L::Io) -> F + Send + Sync + 'static,
        F: Future<Output = Result<Io, E>> + Send + 'static,
        Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
        S: Serve,
    {
        self.serve_wrapped_impl(
            listeners,
            // A combinator, not an `async` block: a block awaiting the step it captured keeps room
            // for that step twice in each connection's task.
            move |io| futures_util::FutureExt::map(wrap(io), |stepped| stepped.map(|io| (io, ()))),
            service,
            stop,
        )
        .await
    }

    /// Like [`Server::serve_wrapped`], but supplies a value learned in the handshake to each
    /// request as a [`crate::ConnectionInfo<T>`] extension.
    pub async fn serve_wrapped_with<L, W, F, Io, E, T, S>(
        self,
        listeners: Vec<L>,
        wrap: W,
        service: S,
        stop: impl Future<Output = ()>,
    ) -> std::io::Result<()>
    where
        L: Listener,
        L::Addr: std::fmt::Debug + 'static,
        W: Fn(L::Io) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(Io, T), E>> + Send + 'static,
        Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
        T: Clone + Send + Sync + 'static,
        S: Serve,
    {
        self.serve_wrapped_impl(
            listeners,
            // A combinator, not an `async` block: a block awaiting the step it captured keeps room
            // for that step twice in each connection's task.
            move |io| {
                futures_util::FutureExt::map(wrap(io), |stepped| stepped.map(|(io, info)| (io, crate::ConnectionInfo(info))))
            },
            service,
            stop,
        )
        .await
    }

    async fn serve_wrapped_impl<L, W, F, Io, E, D, S>(
        self,
        listeners: Vec<L>,
        wrap: W,
        service: S,
        stop: impl Future<Output = ()>,
    ) -> std::io::Result<()>
    where
        L: Listener,
        L::Addr: std::fmt::Debug + 'static,
        W: Fn(L::Io) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(Io, D), E>> + Send + 'static,
        Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
        D: ConnectionData,
        S: Serve,
    {
        if listeners.is_empty() {
            return Err(no_listeners("Server"));
        }
        self.run(listeners, wrap, service, stop, prepare_supplied).await
    }

    async fn run<L, W, F, Io, E, D, S>(
        self,
        listeners: Vec<L>,
        wrap: W,
        service: S,
        stop: impl Future<Output = ()>,
        prepare: PrepareWorkers<L>,
    ) -> std::io::Result<()>
    where
        L: Listener,
        L::Addr: std::fmt::Debug + 'static,
        W: Fn(L::Io) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(Io, D), E>> + Send + 'static,
        Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
        D: ConnectionData,
        S: Serve,
    {
        serving::Sealed::serve(service, serving::On { server: self.0, listeners, wrap, prepare }, stop).await
    }
}

/// What a [`Server`] serves: an [`App`], with everything [`serve`] gives it, at a stop of the
/// caller's own; a [`Router`] taken out of its app ([`App::router`]), on the same connection,
/// with its routes' deadlines kept, the work its own requests' handlers finish told and waited
/// for, and its tasks not run; an API with no app ([`Alone`], what [`Router::of`] makes), as an
/// app is; or any infallible tower service
/// (`Service<Request, Response = Response, Error = Infallible>`, `Clone + Send`, its future
/// `Send`), a clone for each connection, with no application policy added.
///
/// Sealed: what a connection needs of what it serves is not an interface an app implements. A
/// service with another error type is not one, nor is a [`Router`] inside a tower layer of the
/// app's own, whose error is the router's: [`crate::RouterError`] gives the two ways on, the
/// layer on the app ([`App::layer`], [`Alone::layer`]) or the router's error mapped.
///
/// ```compile_fail
/// use corten::{App, Routes, Server};
/// let wrapped = tower::ServiceBuilder::new().map_request(|req: corten::http::Request| req).service(App::new(Routes::new()).router());
/// let listeners: Vec<tokio::net::TcpListener> = Vec::new();
/// let _serve = Server::default().serve_on(listeners, wrapped, std::future::pending());
/// ```
///
/// A closure is not a service; `tower::service_fn` makes one of it.
///
/// ```compile_fail
/// use corten::{http::{Request, Response}, Server};
/// let answer = |_: Request| async { Ok::<Response, std::convert::Infallible>(Response::new("ok".into())) };
/// let listeners: Vec<tokio::net::TcpListener> = Vec::new();
/// let _serve = Server::default().serve_on(listeners, answer, std::future::pending());
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not something a `corten::Server` serves",
    label = "not an `App`, a `Router`, an `Alone` or an infallible tower service",
    note = "a tower service is served when it is `Service<Request, Response = Response, Error = Infallible> + Clone + Send + 'static` with a `Send` future"
)]
pub trait Serve: serving::Sealed {}
impl<S: serving::Sealed> Serve for S {}

pub(crate) mod serving {
    use super::{ConnectionData, Connections, Future, Listener, PrepareWorkers};

    /// Where and how a server serves: its settings, its listeners, each connection's step before
    /// HTTP and how its workers take the listeners.
    pub struct On<L: Listener, W> {
        pub(super) server: Connections,
        pub(super) listeners: Vec<L>,
        pub(super) wrap: W,
        pub(super) prepare: PrepareWorkers<L>,
    }

    pub trait Sealed: Sized {
        /// Serves it until `stop` resolves and its drain is over; an error where it could not
        /// start. Each kind has its own body, so none is compiled with another's connection.
        fn serve<L, W, F, Io, E, D>(
            self,
            on: On<L, W>,
            stop: impl Future<Output = ()>,
        ) -> impl Future<Output = std::io::Result<()>>
        where
            L: Listener,
            L::Addr: std::fmt::Debug + 'static,
            W: Fn(L::Io) -> F + Send + Sync + 'static,
            F: Future<Output = Result<(Io, D), E>> + Send + 'static,
            Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
            D: ConnectionData;
    }
}

impl<S: HttpService> serving::Sealed for S {
    async fn serve<L, W, F, Io, E, D>(self, on: serving::On<L, W>, stop: impl Future<Output = ()>) -> std::io::Result<()>
    where
        L: Listener,
        L::Addr: std::fmt::Debug + 'static,
        W: Fn(L::Io) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(Io, D), E>> + Send + 'static,
        Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
        D: ConnectionData,
    {
        serve_service(on.listeners, on.wrap, Standalone(Some(self)), on.server, stop, on.prepare).await;
        Ok(())
    }
}

impl<M: Middleware> serving::Sealed for App<M> {
    async fn serve<L, W, F, Io, E, D>(self, on: serving::On<L, W>, stop: impl Future<Output = ()>) -> std::io::Result<()>
    where
        L: Listener,
        L::Addr: std::fmt::Debug + 'static,
        W: Fn(L::Io) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(Io, D), E>> + Send + 'static,
        Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
        D: ConnectionData,
    {
        self.serve_as::<App, _, _, _, _, _, _>(on, stop).await
    }
}

impl<M: Middleware> App<M> {
    /// Serves it as `K`, itself or the router alone it is in, on a [`Server`].
    async fn serve_as<K, L, W, F, Io, E, D>(
        mut self,
        on: serving::On<L, W>,
        stop: impl Future<Output = ()>,
    ) -> std::io::Result<()>
    where
        K: ServedBy,
        L: Listener,
        L::Addr: std::fmt::Debug + 'static,
        W: Fn(L::Io) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(Io, D), E>> + Send + 'static,
        Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
        D: ConnectionData,
    {
        #[cfg(feature = "log")]
        crate::log::init();
        self.under(on.server);
        serve_started(on.listeners, on.wrap, self.start_as::<K>(), stop, on.prepare, |_, _| {}).await
    }
}

impl serving::Sealed for Router {
    async fn serve<L, W, F, Io, E, D>(self, on: serving::On<L, W>, stop: impl Future<Output = ()>) -> std::io::Result<()>
    where
        L: Listener,
        L::Addr: std::fmt::Debug + 'static,
        W: Fn(L::Io) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(Io, D), E>> + Send + 'static,
        Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
        D: ConnectionData,
    {
        let started = Started::bare(self, on.server);
        serve_started(on.listeners, on.wrap, started, stop, on.prepare, |_, _| {}).await
    }
}

/// What is ready to serve on the connection `serve` uses: a router, how its connections are
/// held, and what runs beside it until shutdown.
pub(crate) struct Started {
    router: Router,
    connections: Connections,
    tasks: Vec<Task>,
    /// The work this server tells of its stop and waits for: the app's, or its own where it
    /// was given a router `alone`.
    finishing: Arc<Finishing>,
    grace: Duration,
    /// Given a router without its app, which is `Clone` and may be served by another server
    /// now or again later: the work its handlers finish is this server's own, told of this
    /// server's stop and no other ([`Finishing::of`]).
    alone: bool,
    /// Its stop is [`crate::shutdown_signal`], which resolves only once the process drains:
    /// every live stream and feed stream has been told to end by then, and hears the drain by
    /// itself. So this server takes no number, and a stream made under it finds no stop and
    /// waits for none: it takes no lock and registers with no stop (a live stream still has the
    /// room for that wait). The work its handlers finish is the app's with or without a number.
    drains: bool,
}

impl Started {
    /// A router taken out of its app, under `server`'s settings: the work its handlers finish is
    /// told of the stop and waited for, and a connection still answering has the longer of the
    /// server's grace and its request's deadline. The app's tasks are not here to run, and no
    /// connection offers a tunnel, which is an app's setting ([`App::connect`]): each refuses a
    /// `CONNECT` itself (`refuse_tunnel`).
    pub(crate) fn bare(router: Router, server: Connections) -> Started {
        let grace = server.drain.grace;
        let drain = match router.kept() {
            Some(kept) => {
                if kept.tasks {
                    warn_seen(TASKS_NOT_RUN, |line| {
                        // Advice, so a standard error that cannot be written stops nothing.
                        let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("{line}\n"));
                    });
                }
                Drain { grace, most: grace.max(kept.drain.most), each: kept.drain.each }
            }
            None => Drain { grace, most: grace, each: false },
        };
        let connections = Connections { drain, tunnels: false, ..server };
        Started { router, connections, tasks: Vec::new(), finishing: Arc::default(), grace, alone: true, drains: false }
    }
}

/// What a server given a router alone says once as it starts, where the router's app had tasks.
pub(crate) const TASKS_NOT_RUN: &str = "corten: this Server serves a Router whose App has tasks (App::task), which do not run here: tasks belong to whoever serves the App. Give this Server the App itself to run them (app.server().serve_on(listeners, app, stop)); for a second listener of an app served elsewhere, where they already run, nothing is missing";

/// A warning that has to be seen: logged where the program has set a subscriber, and written
/// with `stderr` where it has set none. A server given a router alone sets up no log of its
/// own, as the program that took the router out did not ask for one, and a line logged to no
/// subscriber goes nowhere.
pub(crate) fn warn_seen(line: &str, stderr: impl FnOnce(&str)) {
    if tracing::dispatcher::get_default(|log| log.is::<tracing::subscriber::NoSubscriber>()) {
        stderr(line);
    } else {
        tracing::warn!("{line}");
    }
}

/// The connection settings an [`App`] was given by name, a bit each ([`App::under`]).
struct Set;

impl Set {
    const GRACE: u8 = 1;
    const HEADER_TIMEOUT: u8 = 1 << 1;
    const SEND_TIMEOUT: u8 = 1 << 2;
    const HEAD: u8 = 1 << 3;
    const MAX: u8 = 1 << 4;
    const PER_CORE: u8 = 1 << 5;
    const SOCKETS: u8 = 1 << 6;
    const STRICT_PIPELINING: u8 = 1 << 7;
}

impl<M: Middleware> App<M> {
    /// The server [`serve`] gives this app: its connection settings ([`App::header_timeout`],
    /// [`App::send_timeout`], [`App::max_request_head`], [`App::max_connections`],
    /// [`App::per_core`], [`App::strict_pipelining`], [`App::shutdown_grace`]) as a [`Server`],
    /// to serve the app itself with a stop of its own choosing:
    /// `app.server().serve_on(listeners, app, stop)`. With [`crate::shutdown_signal`] as the
    /// stop that is [`serve_on`]. At a stop of its own the server does what [`serve`] does at
    /// the process's drain: tasks and finishing work are told and waited for, callbacks are
    /// told, and live streams ([`crate::live`]) end. A setting the app did not name may be set
    /// on the server; one it did name and the server has otherwise is refused as the server
    /// starts.
    ///
    /// ```no_run
    /// use corten::{App, Routes};
    ///
    /// # async fn example(stop: tokio::sync::oneshot::Receiver<()>) -> std::io::Result<()> {
    /// let app = App::new(Routes::new()).max_connections(10_000);
    /// let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;
    /// app.server().serve_on(vec![listener], app, async { let _ = stop.await; }).await
    /// # }
    /// ```
    pub fn server(&self) -> Server {
        Server(Connections {
            drain: Drain { grace: self.grace, most: self.grace, each: false },
            tunnels: false,
            ..self.connections
        })
    }

    /// Takes `server`'s connection settings as its own, for [`Server`] to serve it under. A
    /// setting the app was given by name that the server has otherwise is a startup panic: it
    /// would be dropped without a word.
    fn under(&mut self, server: Connections) {
        let own = self.connections;
        let differs = [
            (Set::GRACE, "shutdown_grace", self.grace != server.drain.grace),
            (Set::HEADER_TIMEOUT, "header_timeout", own.header_timeout != server.header_timeout),
            (Set::SEND_TIMEOUT, "send_timeout", own.send_timeout != server.send_timeout),
            (Set::HEAD, "max_request_head", own.head != server.head),
            (Set::MAX, "max_connections", own.max != server.max),
            (Set::PER_CORE, "per_core", own.per_core != server.per_core),
            (Set::SOCKETS, "per_core_sockets", own.sockets != server.sockets),
            (Set::STRICT_PIPELINING, "strict_pipelining", own.strict_pipelining != server.strict_pipelining),
        ];
        if let Some((_, name, _)) = differs.iter().find(|(bit, _, differs)| self.set & bit != 0 && *differs) {
            panic!(
                "corten: the App sets {name}, and the Server it was given to has it otherwise. A Server's settings are its connections', so set it on one of the two, or serve the app on its own server: app.server()"
            );
        }
        self.grace = server.drain.grace;
        // Whether a connection offers a tunnel is the app's to say (`App::connect`), and what
        // only a test sets stays the app's too.
        self.connections = Connections {
            tunnels: own.tunnels,
            #[cfg(test)]
            reference: own.reference,
            #[cfg(test)]
            eager_policy: own.eager_policy,
            #[cfg(test)]
            free_after: own.free_after,
            ..server
        };
    }

    /// The app ready to serve on the connection `serve` uses ([`Started`]). Its router is built
    /// here, so a startup panic (a misplaced area) starts no task.
    fn start(self) -> Started {
        self.start_as::<App>()
    }

    /// [`App::start`], of the app a router alone is too (`K`).
    fn start_as<K: ServedBy>(mut self) -> Started {
        let (tasks, grace, drains) = (std::mem::take(&mut self.tasks), self.grace, self.drains);
        let connections = Connections { drain: self.drain(), ..self.connections };
        let finishing = self.finishing.clone();
        #[cfg(not(test))]
        let direct = true;
        // `test_eager_policy(true)` also disables planned JSON reads: both shortcuts use the native gate.
        #[cfg(test)]
        let direct = !connections.reference && !connections.eager_policy;
        let router = self.build::<K>(direct);
        Started { router, connections, tasks, finishing, grace, alone: false, drains }
    }
}

/// The same listener and connection path, with the service chosen before accepting connections.
async fn serve_service<L, W, F, Io, E, D, S>(
    listeners: Vec<L>,
    wrap: W,
    service: S,
    connections: Connections,
    stop: impl Future<Output = ()>,
    prepare: PrepareWorkers<L>,
) where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    S: TransportService,
    Connection<S>: NativeService,
{
    serve_service_with_fallback(listeners, wrap, service, connections, stop, prepare, |_, _| {}).await;
}

async fn serve_service_with_fallback<L, W, F, Io, E, D, S, R>(
    listeners: Vec<L>,
    wrap: W,
    service: S,
    connections: Connections,
    stop: impl Future<Output = ()>,
    prepare: PrepareWorkers<L>,
    fallback: R,
) where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    S: TransportService,
    Connection<S>: NativeService,
    R: FnOnce(&[L], usize),
{
    #[cfg(target_os = "linux")]
    raise_open_files(rustix::process::getrlimit(rustix::process::Resource::Nofile));
    if connections.per_core && cfg!(target_os = "linux") && !listeners.is_empty() {
        // Keep the workers' join set and registration state out of the default serving future.
        Box::pin(serve_per_core_with_fallback(listeners, wrap, service, connections, stop, |_| workers(), prepare, fallback))
            .await;
    } else {
        serve_router(listeners, wrap, service, connections, stop).await;
    }
}

/// Raises the soft limit on open files to the hard one, given the process's `limits`: the low soft
/// limit is for programs that call `select`, and Corten does not. An [`App`] and a [`Server`] both
/// pass the one call above (`docs/design.md#choice-open-files`).
#[cfg(target_os = "linux")]
pub(crate) fn raise_open_files(limits: rustix::process::Rlimit) {
    use rustix::process::{setrlimit, Resource, Rlimit};
    let Rlimit { current, maximum } = limits;
    if current == maximum {
        return;
    }
    if let Err(error) = setrlimit(Resource::Nofile, Rlimit { current: maximum, maximum }) {
        tracing::warn!(%error, soft = current, hard = maximum, "corten: could not raise the soft limit on open files to the hard one; keeping it");
    }
}

/// Only standalone connections can hold Tower capacity while waiting to admit a request.
/// The socket can continue draining after it has dropped its service clone.
#[derive(Clone)]
struct Standalone<S>(Option<S>);

impl<S: HttpService> tower_service::Service<Request> for Standalone<S> {
    type Response = Response;
    type Error = Infallible;
    type Future = S::Future;

    fn poll_ready(&mut self, cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Infallible>> {
        self.0.as_mut().expect("a draining service is not polled").poll_ready(cx)
    }

    fn call(&mut self, req: Request) -> Self::Future {
        self.0.as_mut().expect("a draining service is not called").call(req)
    }
}

fn no_listeners(entry: &str) -> std::io::Error {
    std::io::Error::other(format!("corten::{entry}: no listeners to serve on"))
}

/// The transport makes one clone per accepted connection, with no boxed application future.
pub(crate) trait HttpService:
    tower_service::Service<Request, Response = Response, Error = Infallible, Future: Send + 'static> + Clone + Send + 'static
{
}
impl<S> HttpService for S where
    S: tower_service::Service<Request, Response = Response, Error = Infallible, Future: Send + 'static> + Clone + Send + 'static
{
}

/// Select the readiness policy for the concrete connection service.
/// A [`Router`] is one without being an [`HttpService`]: its connection asks it in place
/// ([`Router::answer`]), and as a tower service its error is its own ([`crate::RouterError`]).
pub(crate) trait TransportService: Clone + Send + 'static {
    const MAY_WAIT: bool;
    type Held: crate::h1::PendingHead;

    fn policy(&self, index: crate::security::PolicyIndex) -> &crate::security::DeferredPolicy;

    fn abandon(&mut self, _: Option<&crate::watch::Watch>) {}

    /// The methods for which its connection gives it a head a plan may answer with its field
    /// lines outside its header map (`crate::h1::Readiness::defers`).
    fn defers(&self) -> u8 {
        0
    }

    /// Whether it may have an MCP endpoint with a route tool, whose calls forward the connection's
    /// value (`crate::h1::Readiness::route_tools`): a service of the app's own may hold a
    /// [`Router`] that does.
    #[cfg(feature = "agent")]
    fn route_tools(&self) -> bool {
        true
    }

    /// The service one per-core worker serves its connections with.
    fn for_worker(&self) -> Self {
        self.clone()
    }

    /// Its answer to hyper's reference connection, which asks it as a tower service.
    #[cfg(test)]
    type Reference: Future<Output = Result<Response, Infallible>> + Send + 'static;

    #[cfg(test)]
    fn reference(&mut self, req: Request) -> Self::Reference;
}

impl TransportService for Router {
    const MAY_WAIT: bool = false;
    type Held = ();

    fn policy(&self, index: crate::security::PolicyIndex) -> &crate::security::DeferredPolicy {
        self.wire_policy(index)
    }

    fn defers(&self) -> u8 {
        self.plans()
    }

    #[cfg(feature = "agent")]
    fn route_tools(&self) -> bool {
        Router::route_tools(self)
    }

    fn for_worker(&self) -> Self {
        Router::for_worker(self)
    }

    #[cfg(test)]
    type Reference = crate::router::RouterFuture;

    #[cfg(test)]
    fn reference(&mut self, req: Request) -> Self::Reference {
        self.answer(req)
    }
}

impl<S: HttpService> TransportService for Standalone<S> {
    const MAY_WAIT: bool = true;
    type Held = crate::h1::HeldHead;

    fn policy(&self, _: crate::security::PolicyIndex) -> &crate::security::DeferredPolicy {
        unreachable!("standalone services never defer policy")
    }

    #[cold]
    fn abandon(&mut self, watch: Option<&crate::watch::Watch>) {
        // The refusal writes and drains under the send and close limits, not the idle watch.
        if let Some(watch) = watch {
            watch.busy();
        }
        drop(self.0.take());
    }

    #[cfg(test)]
    type Reference = <Self as tower_service::Service<Request>>::Future;

    #[cfg(test)]
    fn reference(&mut self, req: Request) -> Self::Reference {
        tower_service::Service::call(self, req)
    }
}

#[cfg(test)]
#[path = "app_oracle.rs"]
mod oracle;

#[path = "app_stack.rs"]
mod stack;
pub(crate) use stack::Floor;

#[path = "app_alone.rs"]
mod alone;
pub use alone::Alone;

impl App {
    /// The app with these routes (a `#[corten::routes]` module's `router()`) and every default.
    pub fn new(routes: Routes) -> Self {
        App {
            routes: routes.0,
            connect: None,
            pages: routes.1,
            unstaged: routes.2,
            error_page: None,
            policy: Policy::new(),
            static_files: None,
            pwa: None,
            ready: None,
            ready_within: READY_WITHIN,
            locales: None,
            client_zone: false,
            #[cfg(feature = "zones")]
            zoned_dates: false,
            dev: None,
            components: Vec::new(),
            areas: Vec::new(),
            deadline: Some(DEADLINE),
            body_limit: crate::extract::BODY_LIMIT,
            apis: Vec::new(),
            api_paths: Vec::new(),
            tasks: Vec::new(),
            grace: GRACE,
            finishing: Arc::default(),
            connections: Connections::default(),
            set: 0,
            drains: false,
            layers: Vec::new(),
            access_log: false,
            layout_reads: Vec::new(),
            kept: crate::kept::BOUND,
            invalidation: None,
            #[cfg(feature = "compress-rust")]
            compressed_streams: None,
            #[cfg(feature = "compress-rust")]
            repeated: crate::compress::repeated::BOUND,
            middleware: (),
        }
    }

    /// The app's own steps in every request, run in order after Corten's checks and before the
    /// handler: `.middleware((RequestId, RateLimit))`. What one answers still gets the error
    /// page, the security headers and `Cache-Control`. See [`crate::middleware`]. Given once:
    ///
    /// ```compile_fail,E0599
    /// # use corten::prelude::*;
    /// let app = App::new(Routes::new()).middleware(((),)).middleware(());
    /// ```
    pub fn middleware<M: Middleware>(self, middleware: M) -> App<M> {
        App {
            routes: self.routes,
            connect: self.connect,
            pages: self.pages,
            unstaged: self.unstaged,
            error_page: self.error_page,
            policy: self.policy,
            static_files: self.static_files,
            pwa: self.pwa,
            ready: self.ready,
            ready_within: self.ready_within,
            locales: self.locales,
            client_zone: self.client_zone,
            #[cfg(feature = "zones")]
            zoned_dates: self.zoned_dates,
            dev: self.dev,
            components: self.components,
            areas: self.areas,
            deadline: self.deadline,
            body_limit: self.body_limit,
            apis: self.apis,
            api_paths: self.api_paths,
            tasks: self.tasks,
            grace: self.grace,
            finishing: self.finishing,
            connections: self.connections,
            set: self.set,
            drains: self.drains,
            layers: self.layers,
            access_log: self.access_log,
            layout_reads: self.layout_reads,
            kept: self.kept,
            invalidation: self.invalidation,
            #[cfg(feature = "compress-rust")]
            compressed_streams: self.compressed_streams,
            #[cfg(feature = "compress-rust")]
            repeated: self.repeated,
            middleware,
        }
    }
}

impl<M: Middleware> App<M> {
    /// Make an app and give its setup a handle to the answers it will keep. Put the handle in
    /// the state of the routes that name a change, or capture it in a task. A route's whole state
    /// is cloned for each of its requests, so a handle in the app's shared state costs every
    /// request under it a shared count's increment and decrement ([`crate::KeptAnswers`]); here
    /// the writes are in an area whose own state holds it. It has no effect until the router is
    /// built. Call once for the app whose answers the handle will drop.
    ///
    /// ```
    /// use corten::{prelude::*, KeptAnswers};
    ///
    /// #[derive(Clone, Default)]
    /// struct Items(std::sync::Arc<std::sync::Mutex<Vec<String>>>);
    ///
    /// /// What the editing routes share: the items and the handle.
    /// #[derive(Clone, FromRef)]
    /// struct Editing {
    ///     items: Items,
    ///     kept: KeptAnswers,
    /// }
    ///
    /// #[derive(Route)]
    /// #[route("/admin")]
    /// struct Admin;
    ///
    /// #[corten::routes(state = Items)]
    /// mod url {
    ///     #[route("/items", get = crate::items)]
    ///     pub struct Items;
    /// }
    ///
    /// #[corten::routes(area = super::Admin, state = Editing)]
    /// mod admin {
    ///     #[route("/admin/items", post = crate::edit)]
    ///     pub struct EditItems;
    /// }
    ///
    /// async fn items(State(items): State<Items>) -> Public<String> {
    ///     let list = items.0.lock().unwrap().join("\n");
    ///     Public::new(std::time::Duration::from_secs(60), format!("{list}\n{}", "item\n".repeat(256)))
    /// }
    ///
    /// async fn edit(State(items): State<Items>, State(kept): State<KeptAnswers>) -> corten::http::StatusCode {
    ///     items.0.lock().unwrap().push("new".into());
    ///     // Once the change is visible to readers:
    ///     kept.changed(&url::Items);
    ///     corten::http::StatusCode::NO_CONTENT
    /// }
    ///
    /// # fn main() {
    /// let app = App::with_kept_invalidation(|kept| {
    ///     let items = Items::default();
    ///     App::new(url::router(items.clone())).area(|area| admin::area(area, Editing { items, kept }))
    /// });
    /// # let _ = app.router();
    /// # }
    /// ```
    pub fn with_kept_invalidation(make: impl FnOnce(crate::KeptAnswers) -> Self) -> Self {
        let kept = crate::KeptAnswers::new();
        let mut app = make(kept.clone());
        assert!(app.invalidation.is_none(), "corten: kept invalidation is set twice for one app");
        app.invalidation = Some(kept);
        app
    }

    /// Receives authority-form HTTP/1.1 CONNECT requests after the syntax and same-origin
    /// checks and app middleware. Without a handler a valid tunnel request gets 501.
    /// The handler is an async function of the [`crate::upgrade::Connect`] the endpoint admitted
    /// and then readers of the request's parts, as a route's handler has, with the state they
    /// read (`()` for none): `.connect(relay, peers)` for
    /// `async fn relay(connect: Connect, State(peers): State<Peers>) -> corten::Result<Switch>`
    /// ([`crate::upgrade::ConnectFn`]).
    /// A [`Caller`](crate::Caller) that finds nobody answers as a route's does, with a server's
    /// `401` or a redirect to sign in. A proxy asks for credentials with `407` and
    /// `Proxy-Authenticate` (RFC 9110 15.5.8), so its handler reads
    /// `Option<Caller<T>>` or the headers and answers that itself.
    /// The app's host list does not constrain CONNECT. Authenticate the client and restrict
    /// the target and port before returning success;
    /// [`crate::upgrade::Connect::tunnel`] accepts the tunnel and registers its work. Only a `2xx`
    /// carrying that acceptance opens a tunnel; any other becomes a closing `501`.
    /// A request whose target middleware took off is refused with `400` before the handler runs.
    ///
    /// The tunnel is the app's: [`serve`] and a [`Server`] given the app offer it. A [`Server`]
    /// given the app's router alone ([`App::router`]) does not: its connection refuses a
    /// `CONNECT` before the app's layers or this handler see it, since the handler may open its
    /// connection to the target before it asks for the tunnel.
    pub fn connect<H, T, S>(mut self, handler: H, state: S) -> Self
    where
        H: crate::upgrade::ConnectFn<T, S>,
        T: 'static,
        S: Clone + Send + Sync + 'static,
    {
        self.connections.tunnels = true;
        self.connect = Some(crate::router::tunnel_handler(handler, state));
        self
    }

    /// Writes one `INFO` event with target `corten::access` for each response, outside every
    /// stage and app layer. Off unless set, in the app `corten new` writes too.
    ///
    /// Fields are `method`, `path` (never the query), `route` when matched, `status`, `bytes`
    /// (the final body's known size, or `"stream"`), and `duration` (time to the finished
    /// response, not time to send its body). Uses the app's tracing subscriber, including
    /// Corten's default one under `serve`; no subscriber is installed by `router` or `test`.
    ///
    /// The request a route tool's call sends its route (`agent::Tools::from_route`) is no client
    /// request, so it writes an `INFO` event with target `corten::access::tool` instead, with
    /// fields `tool`, `method`, `path`, `route`, `status` and `duration`, before the line of the
    /// MCP request that asked for it. A call the endpoint's own deadline or a client that left ends
    /// before the route answers has no `status`: the route may have done its work.
    pub fn access_log(mut self, enabled: bool) -> Self {
        self.access_log = enabled;
        self
    }

    /// A part of the app under `P::PREFIX`, with its own routes and, if it needs them, its own
    /// stylesheet, given by `build`: `.area(admin::area)` for a `#[corten::routes(area = Admin)]`
    /// module (`P` is inferred from it), with `.area(|area| admin::area(area).components(&[..]))`
    /// for its stylesheet, or by hand, `.area::<Admin>(|admin| admin.route::<AdminUser>(get(user)))`.
    /// See [`Area`]. The routes keep their full paths (`/admin/users/{id}`), so a
    /// `#[derive(Route)]` struct names the same URL in the router and in links, and a route
    /// outside the prefix does not compile.
    ///
    /// `P` is a route whose path is the prefix, like `/admin` (letters, digits, `-`, `_`, `.` and
    /// `~` between slashes, no trailing slash, no parameters; anything else does not compile).
    /// Areas may nest (`/admin` and `/admin/billing`, each with routes of its own); one under an
    /// [`App::api`] prefix, or one given twice, is a startup error.
    ///
    /// `build` is called once, here.
    ///
    /// ```compile_fail,E0080
    /// # use corten::prelude::*;
    /// #[derive(Route)]
    /// #[route("/items/{id}")]
    /// struct Item<'a> { id: &'a str }
    ///
    /// let app = App::new(Routes::new()).area::<Item>(|items| items);
    /// # let _ = app.router();
    /// ```
    pub fn area<P: Prefix>(mut self, build: impl FnOnce(Area<P>) -> Area<P>) -> Self {
        const {
            assert!(
                crate::api::plain_prefix(P::PREFIX, false),
                "corten: an area's prefix is a path like \"/admin\": letters, digits, -, _, . and ~ between slashes, without a trailing slash or parameters (the note below names the prefix's route)"
            )
        };
        let prefix = P::PREFIX;
        assert!(!self.areas.iter().any(|placed| placed.prefix == prefix), "corten: the area {prefix:?} is given twice");
        let mut area = build(Area {
            routes: Table::new(),
            pages: Vec::new(),
            with_text: Vec::new(),
            components: Vec::new(),
            deadline: None,
            body_limit: None,
            sources: crate::security::Sources::default(),
            middleware: Vec::new(),
            companions: Vec::new(),
            unstaged: Default::default(),
            types: PhantomData,
        });
        self.unstaged.append(&mut area.unstaged);
        let mut companions = Vec::new();
        for (path, methods) in std::mem::take(&mut area.companions) {
            self.routes = self.routes.route(&path, methods);
            companions.push(path);
        }
        self.areas.push(Placed {
            prefix,
            routes: area.routes,
            pages: area.pages,
            companions,
            components: area.components,
            deadline: area.deadline,
            body_limit: area.body_limit,
            sources: area.sources,
            middleware: area.middleware,
        });
        self
    }

    /// Routes that answer only JSON (a webhook, an OAuth callback, a public API), under `P::PREFIX`,
    /// given by `build`: `.api(api::api)` for a `#[corten::routes(api = ApiRoot)]` module (`P` is
    /// inferred from it), with [`Api`]'s settings in the same chain,
    /// `.api(|routes| api::api(routes).allow_origin(..))`. The
    /// routes keep their full paths (`/api/items/{id}`), so a `#[derive(Route)]` struct names the
    /// same URL in the router and in links, and a route outside the prefix does not compile. A
    /// prefix is `"/"` or a path as [`App::area`] takes, given once.
    ///
    /// APIs nest, as areas do: one whose prefix is under another's (a feature's `/api/orders` in
    /// the app's `/api`) keeps its own routes and settings, takes those it leaves unset
    /// ([`Api::deadline`], [`Api::errors`]) from the API around it, and meets that API's
    /// middleware before its own. One it gives replaces the outer's; it cannot go back to Problem
    /// Details once the outer sets [`Api::errors`]. Its [`Api::allow_origin`] sites, or every site
    /// ([`Api::allow_any_origin`]), are its own alone: nesting grants the outer API's partners nothing under the inner prefix, so a site both
    /// serve is named in both. No parameter or catch-all route outside an API (the outer `/api/{*rest}`, a
    /// page's `/{*rest}`) answers a path under its prefix: the API's 404 does, and a route the
    /// outer API writes under the inner prefix does not start. An API that sets no deadline, in
    /// no API that does, takes that of the innermost area around it that sets one.
    ///
    /// Under the prefix every failure is an RFC 9457 Problem Details document
    /// (`application/problem+json`, `{"title","status","detail"}`), whatever the
    /// client accepts, and an unknown URL, a wrong method or a method no route in the app has
    /// there is a JSON 404, 405 or 501. There is no
    /// shell and no nonce; the deadline, the request signal,
    /// compression and the same-origin check on writes stay. See [`crate::api`]. `"/"` makes the
    /// whole app an API (Corten's own routes, like the health checks, keep their behavior).
    pub fn api<P: Prefix>(self, build: impl FnOnce(Api<P>) -> Api<P>) -> Self {
        self.mounting(build)
    }

    /// [`App::api`], wherever the API is served: `K` is what bounds the routes `build` can add.
    fn mounting<P: Prefix, K>(mut self, build: impl FnOnce(Api<P, K>) -> Api<P, K>) -> Self {
        const {
            assert!(
                crate::api::plain_prefix(P::PREFIX, true),
                "corten: an API's prefix is \"/\" or a path like \"/api\": letters, digits, -, _, . and ~ between slashes, without a trailing slash or parameters (the note below names the prefix's route)"
            )
        };
        let prefix = P::PREFIX;
        assert!(!self.apis.iter().any(|(mount, ..)| mount.prefix == prefix), "corten: the API {prefix:?} is given twice");
        let mut api = build(Api::new());
        self.api_paths.extend(&api.written);
        self.unstaged.append(&mut api.unstaged);
        let mount = Mount::new(prefix.to_string(), &api);
        // Corten's own routes for it (an MCP endpoint's metadata), outside its prefix.
        for (path, methods) in std::mem::take(&mut api.companions) {
            self.routes = self.routes.route(&path, methods);
        }
        self.apis.push((mount, api.routes));
        self
    }

    /// A value only the layout shows, read beside each whole document's own reads and drawn
    /// where the layout puts [`crate::later`]: `.layout_read(CartCount(carts.clone()))`. See
    /// [`crate::LayoutRead`]. A read given twice is a startup error.
    pub fn layout_read<T: crate::LayoutRead>(mut self, read: T) -> Self {
        let read = crate::layout::Read(read);
        let id = crate::layout::Erased::id(&read);
        assert!(
            !self.layout_reads.iter().any(|kept| kept.id() == id),
            "corten: App::layout_read was given {} twice",
            std::any::type_name::<T>()
        );
        self.layout_reads.push(Arc::new(read));
        self
    }

    /// The app's components with a script or a stylesheet
    /// (`#[component(js)]`, `#[component(css)]`, `script!`, `style::tokens!`), each listed by its constant: `.components(&[TOKENS, OfferList,
    /// ListingSort])`, or a library's list, `.components(ui::COMPONENTS)`. Call it once per list;
    /// the order is the stylesheets' order, so list tokens and libraries first.
    ///
    /// Scripts are served with the static files and preloaded on the pages whose handlers use them;
    /// the stylesheets are one file, `components.css`, linked from every document's `<head>`.
    /// A component listed twice counts once. The typed events (`#[event]`) a component's script
    /// imports are served with it; an event only a file in the static directory imports is listed.
    pub fn components(mut self, components: &[crate::Component]) -> Self {
        self.components.extend_from_slice(components);
        self
    }

    /// How long a handler may take to answer (30 seconds unless set). Past it the client gets
    /// the 503 error page (a 408 when the handler was waiting for the client to send the body, as
    /// for an upload that stopped: the request did not arrive in time; the 413 while a body over its
    /// limit is read past), the handler's future is dropped, and the request's [`crate::Signal`]
    /// aborts with [`crate::Abort::Deadline`] for work the handler spawned. It bounds the time to
    /// the response's start, so a stream (a feed, server-sent events) runs as long as it needs;
    /// reading the request body counts, so an app that takes large uploads raises it. `None`
    /// removes it, for an app whose handlers bound themselves. An area or an API whose routes
    /// need another sets its own ([`Area::deadline`], [`Api::deadline`]), so one slow route does
    /// not lift it for every page.
    pub fn deadline(mut self, deadline: impl Into<Option<Duration>>) -> Self {
        self.deadline = deadline.into();
        self
    }

    /// The most of a request body, in bytes, that [`crate::http::Bytes`], `String`, [`crate::Json`] and
    /// [`crate::Form`] read, and what an [`crate::Upload`] keeps unless its handler sets its own
    /// ([`crate::Upload::limit`]): 2 MiB unless set. Over it the answer is a 413 (before the
    /// handler runs for the readers, at the read that crosses it for an `Upload`), and the rest of
    /// the body is read past by up to the limit again (at most 64 MiB) so a browser still sending
    /// sees it (an `Upload` reads past by up to 64 MiB whatever its limit). The readers wait for a
    /// slow client until the deadline, not an idle time as an `Upload` does, so a raised limit
    /// keeps one ([`App::deadline`]); a proxy in front needs a body limit of at least twice the
    /// app's, or the limit and 64 MiB where uploads take it (see the deploy guide). An area or an API whose
    /// routes take more, or should take less, sets its own ([`Area::body_limit`],
    /// [`Api::body_limit`]), so one route that takes large documents does not raise it for every
    /// page. A handler that takes the whole request reads its body at a limit of its own
    /// ([`crate::extract::bytes_up_to`]); an unstaged route reads no body.
    pub fn body_limit(mut self, bytes: usize) -> Self {
        self.body_limit = bytes;
        self
    }

    /// The app's messages (a type from [`crate::i18n::messages!`]): `req.lang()`, for the layout's
    /// `<html lang>`, is the locale negotiated from `Accept-Language`, as `req.t()` picks it, or the
    /// one the page's URL names ([`crate::Req::set_locale`]), and each page says it in
    /// `Content-Language`.
    pub fn messages<T: crate::i18n::Messages>(mut self) -> Self {
        self.locales = Some(T::LOCALES);
        self
    }

    /// Learn each visitor's time zone, for [`ClientZone`](crate::ClientZone): the runtime keeps
    /// the browser's (`America/Chicago`) in a cookie, `corten-zone`, set on the first page that
    /// loads it, so the requests after that (a form's post, the next page) carry it. With the
    /// `zones` feature, `req.zone()` gives it with its rules, and `App::zoned_dates` writes dates
    /// in it. Off unless set: an app that writes every date in UTC or one zone of its own sets no
    /// cookie.
    pub fn client_zone(mut self) -> Self {
        self.client_zone = true;
        self
    }

    /// Write dates in the visitor's zone (`zones` feature): while Corten renders a request's
    /// answer (a page, a patch, a live part's fragments), `t.date`, `t.time` and `t.date_time`
    /// with no `.zone(..)` of their own are written in the zone the browser reported, and the
    /// answer is private. Learns the zone ([`App::client_zone`]) too. A `Public` answer, the same
    /// for everyone, is written in UTC (corten-ui's `LocalTime` writes it again in the browser).
    ///
    /// The app says so itself, not the feature: a crate that turns the feature on (a library, the
    /// workspace's `--all-features`) changes no app's dates.
    #[cfg(feature = "zones")]
    pub fn zoned_dates(mut self) -> Self {
        self.client_zone = true;
        self.zoned_dates = true;
        self
    }

    /// The page for a failed request from a browser: every [`Failure`] (an unknown URL, a wrong
    /// method, a cross-site write, a missing caller, input that does not parse, a handler's error
    /// or panic, the deadline, the PWA's offline page), in the app's layout, for who is asking.
    /// An async function of the failure and then extractors, as a handler's are, with the state
    /// they read (`()` for none): `.error_page(views::error_page, db)` for
    /// `async fn error_page(failure: Failure, req: Req, viewer: Option<Caller<Viewer>>) -> HtmlResult`
    /// ([`ErrorPageFn`]). Its caller is looked up only when it asks for one, so an unknown URL
    /// costs a session lookup only for an error page that shows who is asking. It is sent in the
    /// request's mode, like any page, with the failure's status; `failure.detail()` is the error,
    /// set only under `corten dev`. A JSON route's failures, and a data client's, are JSON instead.
    /// `corten new` writes one. Without it, Corten sends a plain document.
    ///
    /// In place of a handler's own failure the page keeps what a middleware wrote, a CDN's
    /// caching headers included (unless the failure's own caching headers name `private` or
    /// `no-store`: the page is then `private` with none of a CDN's, whatever it says of caching
    /// itself), so a middleware that tells a CDN to keep every answer must not
    /// do so for an error page that reads the raw `Cookie` or `Authorization` itself: find who is
    /// asking through a `Caller` (which makes the answer private) or leave failures uncached
    /// (the guide's Error pages).
    pub fn error_page<H, T, S>(mut self, page: H, state: S) -> Self
    where
        H: ErrorPageFn<T, S>,
        S: Clone + Send + Sync + 'static,
    {
        self.error_page = Some((error_page_fn(page, state), H::READS_ADDRESS));
        self
    }

    /// Dev mode (default: `CORTEN_DEV` is set, as `corten dev` does): error pages show the error,
    /// and open pages reload when the server restarts. Never on in production.
    pub fn dev(mut self, dev: bool) -> Self {
        self.dev = Some(dev);
        self
    }

    /// How many bytes of [`crate::Public`] answers the app keeps to give again (32 MiB unless
    /// set; `0` keeps none): pages, and whole bodies of JSON, text or a file of 1,024 bytes or
    /// more, whatever their type and the build's features. A route that says its
    /// answer is the same for everyone names one any shared cache may keep for the lifetime it
    /// gives, and the app is the first of them: the whole document, or such a body of a route
    /// that answers JSON, text or a file, made for a `GET` with no cookie or `Authorization` is given to the
    /// next such request in the handler's place until that lifetime ends (`s-maxage` where the
    /// answer has `.shared(..)`, else `max_age`), with an `Age`. Past it, an answer without
    /// `.shared(..)` is still given within its `stale_while_revalidate`, while the handler makes it
    /// again in the background, and within its `stale_if_error` where the handler fails. Every stage still runs for it,
    /// the app's middleware too; what it saves is the handler, the render or the writing of the
    /// JSON, the tag's hash and the compression. So a `Public` handler does not run for every
    /// request, and what it reads may be that old when it is seen, as it already may be behind a
    /// CDN. An answer whose handler takes an extractor of the app's own is not kept: it may read
    /// a header the key does not cover. Neither is a relay, a stream or a feed, a file sent as
    /// a stream or one at a URL
    /// that names its content (`Public::immutable`); a file of a known size that a page route
    /// answers in its page's place (`PageOr`) is kept as that page would be.
    ///
    /// Past the bound, a page not read since the last time room was made goes first, and one
    /// larger than an eighth of the bound is not kept. Once the kept pages are within an
    /// eighth of the bound, an answer is kept only when its URL was asked for before, so a
    /// URL asked for once seldom takes a page's room and a page's handler runs twice before
    /// its page is kept. A write to a page's path drops what is
    /// kept there, whatever it is answered, and so does one that redirects to it; a
    /// handler or app task can also name a changed path with [`crate::KeptAnswers::changed`].
    /// A change made in another instance shows here once the answer is made again. None is kept
    /// under `corten dev`, where the log says instead, once for each route and verdict, whether a
    /// release build would keep a `Public` route's answer to a `GET` that shows nothing about who
    /// asks while its store has room, and if not the first reason (a bound of 0 among them); an
    /// app with no `Public` route of a kind it keeps (a page, or JSON,
    /// text or a file) keeps none and counts no writes, whatever the bound. The bytes counted are each page's key, its headers, its body and each
    /// compressed form made of it.
    pub fn kept_answers(mut self, bytes: usize) -> Self {
        self.kept = bytes;
        self
    }

    /// How many bytes the coders of compressed streams (live streams, feeds, a streamed
    /// [`crate::Media`]) may hold at once: 256 MiB unless set; `0` compresses none. Each open
    /// stream reserves what its coder may allocate, 480 KiB for zstd and 360 KiB for gzip, from
    /// when its answer is wrapped for streaming, before its first byte is sent, until it ends,
    /// however it ends; a stream that would pass the bound is sent as it is, uncompressed, for as
    /// long as it is open. The default holds 546 zstd or 728 gzip streams. What a coder holds
    /// resident is less than it reserves, but an app in less memory than its streams can hold, such
    /// as a 128 MiB container, sets this below its memory with room for everything else it holds
    /// ([the guide's memory
    /// sizing](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#stream-coders),
    /// `docs/design.md#choice-stream-coding`). [`App::max_connections`] bounds every connection,
    /// streams among them; this bounds only what their compression holds.
    ///
    /// The bound is the process's, not the app's: building the app's router ([`serve`] and the
    /// rest, [`App::router`], [`App::test`]) sets it for every compressed stream in the
    /// process, and an app that does not set it leaves it as it is. With more than one `App` in
    /// a process, the last one built that sets it decides it, and the streams of all of them
    /// share it: set it on one of them, or the same on each. Streams already open keep their
    /// shares; a bound lowered below what they hold sends new streams as they are until enough
    /// of them end.
    #[cfg(feature = "compress-rust")]
    pub fn compressed_streams(mut self, bytes: usize) -> Self {
        self.compressed_streams = Some(bytes);
        self
    }

    /// How many bytes each thread that answers may hold of answers it sent more than once, to
    /// send again without compressing them: 1 MiB unless set; `0` holds none. A page that is not
    /// [`crate::Public`] is made for every request; when it comes out byte for byte as it did
    /// before, its compressed form is sent again. The bytes counted are the body and its
    /// compressed form.
    ///
    /// What is held stays in the server's memory after its answer is sent, one visitor's pages
    /// among them, until another takes its place or the thread ends. It is sent only for a body
    /// that is the same throughout, so nobody gets a page their own request did not make. An answer
    /// that says [`crate::NoStore`] is never held, nor is one with an `ETag` of the app's own, an
    /// API's ([`App::api`]), or one larger than an eighth of the bound.
    ///
    /// Apps answered on the same threads share what each thread holds: one makes room down to its
    /// own bound when it adds an answer, and one set to `0` adds none.
    #[cfg(feature = "compress-rust")]
    pub fn repeated_answers(mut self, bytes: usize) -> Self {
        self.repeated = bytes;
        self
    }

    /// The security policy (default [`Policy::new`]: same-origin everything).
    pub fn policy(mut self, policy: Policy) -> Self {
        self.policy = policy;
        self
    }

    /// The static directory, compiled into the program by [`crate::assets::embed!`]:
    /// `corten::assets::embed!(pub struct Static = "static");` and `.assets(Static)`. Pages name a
    /// file by its constant, `req.asset(Static::STYLE_CSS)`. Under `corten dev` the directory is
    /// read where the macro read it, so a file added since the build is served.
    pub fn assets<E: crate::assets::Embed>(mut self, _files: E) -> Self {
        self.static_files = Some(StaticFiles { dir: E::DIR, owner: E::OWNER, files: crate::assets::embedded::<E> });
        self
    }

    /// Makes the app installable: the manifest, a generated service worker and an offline page
    /// (Corten's own unless the app routes `/offline`). Relative icon and script paths are files
    /// in the static directory.
    pub fn pwa(mut self, pwa: Pwa) -> Self {
        self.pwa = Some(pwa);
        self
    }

    /// Work that lives as long as the app (a refresh loop, a queue consumer, a supervised child
    /// process), started by [`serve`] once it listens. Its [`Signal`] aborts with
    /// [`crate::Abort::Shutdown`] when shutdown begins, and `serve` waits for it to return, up to
    /// [`App::shutdown_grace`], before it returns itself, so a write in progress is finished
    /// rather than cut off at exit. A task still running at the bound is ended and logged by
    /// name, and so is one that panics; restarting a task is the app's choice. [`App::router`]
    /// starts none, so a test of the app does not run them.
    ///
    /// Work on a schedule is a task with `corten::time`'s intervals (Tokio's, as Tokio's work, and
    /// on a per-core worker the worker's own). Two jobs in one task's loop never overlap. With
    /// `MissedTickBehavior::Skip` a run that overran a mark is followed by one late run, and then the
    /// marks again (the default, `Burst`, runs once for each mark missed,
    /// back to back). `biased` puts the signal first, so no run starts once shutdown has begun; one
    /// in progress has until [`App::shutdown_grace`], and a run that can take longer is given the
    /// signal and stops its slow awaits there. A test aborts a task's signal as `serve` does with
    /// [`Signal::task`]. A mark on the clock (:15 past the hour, UTC) is where the interval starts,
    /// and the loop keeps what each job did for a status page:
    ///
    /// ```
    /// use corten::{prelude::*, Signal};
    /// use std::{
    ///     collections::BTreeMap,
    ///     sync::{Arc, Mutex},
    ///     time::{Duration, SystemTime, UNIX_EPOCH},
    /// };
    /// use corten::time::{interval, interval_at, Instant, MissedTickBehavior};
    /// # #[derive(Clone)]
    /// # struct Models { runs: Arc<Mutex<Vec<(Job, Duration)>>>, start: Instant }
    /// # impl Models {
    /// #     fn ran(&self, job: Job) { self.runs.lock().unwrap().push((job, self.start.elapsed())) }
    /// #     async fn refresh(&self, signal: &Signal) -> Result<(), String> {
    /// #         self.ran(Job::Refresh);
    /// #         tokio::select! {
    /// #             biased;
    /// #             _ = signal.aborted() => return Err("stopped for shutdown".into()),
    /// #             _ = corten::time::sleep(Duration::from_secs(11 * 60)) => {}
    /// #         }
    /// #         Err("the provider answered 503".into())
    /// #     }
    /// #     async fn recheck(&self) -> Result<(), String> { self.ran(Job::Recheck); Ok(()) }
    /// # }
    ///
    /// const HOUR: Duration = Duration::from_secs(3600);
    ///
    /// /// The next time the clock (UTC) is `past` a multiple of `period` (`past` under `period`).
    /// fn next_mark(past: Duration, period: Duration) -> Instant {
    ///     let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    ///     let into = (now + period - past).as_nanos() % period.as_nanos();
    ///     Instant::now() + period - Duration::from_nanos(into as u64)
    /// }
    ///
    /// #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    /// enum Job { Refresh, Recheck }
    ///
    /// /// A job's last run, for the app's status page.
    /// struct Ran { started: SystemTime, took: Duration, outcome: Result<(), String> }
    ///
    /// type Status = Arc<Mutex<BTreeMap<Job, Ran>>>;
    ///
    /// /// The models' refresh hourly at :15 and their recheck every five minutes, one at a time.
    /// async fn models(models: Models, status: Status, signal: Signal) {
    ///     let mut hourly = interval_at(next_mark(Duration::from_secs(15 * 60), HOUR), HOUR);
    ///     let mut recheck = interval(Duration::from_secs(5 * 60)); // the first tick is at once
    ///     hourly.set_missed_tick_behavior(MissedTickBehavior::Skip);
    ///     recheck.set_missed_tick_behavior(MissedTickBehavior::Skip);
    ///     loop {
    ///         let job = tokio::select! {
    ///             biased;
    ///             _ = signal.aborted() => return,
    ///             _ = hourly.tick() => Job::Refresh,
    ///             _ = recheck.tick() => Job::Recheck,
    ///         };
    ///         let (started, clock) = (SystemTime::now(), Instant::now());
    ///         let outcome = match job {
    ///             // Given the signal: its slow reads stop there, where its writes are whole.
    ///             Job::Refresh => models.refresh(&signal).await,
    ///             Job::Recheck => models.recheck().await,
    ///         };
    ///         let ran = Ran { started, took: clock.elapsed(), outcome };
    ///         status.lock().expect("never poisoned").insert(job, ran);
    ///     }
    /// }
    ///
    /// fn app(shared: Models, status: Status) -> App {
    ///     App::new(Routes::new()).task("models", move |signal| models(shared, status, signal))
    /// }
    /// # // Three hours on a paused clock, with a refresh that takes 11 minutes.
    /// # tokio::runtime::Builder::new_current_thread().enable_time().start_paused(true).build().unwrap().block_on(async {
    /// #     let _ = app; // the app's own is served; this runs the loop alone
    /// #     let shared = Models { runs: Default::default(), start: Instant::now() };
    /// #     let status = Status::default();
    /// #     let wall = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    /// #     let (signal, shutdown) = Signal::task();
    /// #     let task = tokio::spawn(models(shared.clone(), status.clone(), signal));
    /// #     corten::time::sleep(3 * HOUR).await;
    /// #     let runs = shared.runs.lock().unwrap().clone();
    /// #     let refreshes: Vec<_> = runs.iter().filter(|r| r.0 == Job::Refresh).map(|r| r.1).collect();
    /// #     assert_eq!(refreshes.len(), 3, "{runs:?}");
    /// #     assert!(refreshes.windows(2).all(|w| w[1] - w[0] == HOUR), "{refreshes:?}");
    /// #     let at = (wall + refreshes[0]).as_secs() % 3600;
    /// #     assert!((899..=901).contains(&at), "the first refresh ran {at} s past the hour");
    /// #     // One at a time, and an overrun runs the recheck once, not once per missed mark.
    /// #     assert!(runs.windows(2).all(|w| w[1].1 > w[0].1), "{runs:?}");
    /// #     for r in &refreshes {
    /// #         assert!(!runs.iter().any(|(_, at)| at > r && *at < *r + Duration::from_secs(11 * 60)), "{runs:?}");
    /// #     }
    /// #     let ran = status.lock().unwrap();
    /// #     let refresh = &ran[&Job::Refresh];
    /// #     assert!(refresh.took == Duration::from_secs(11 * 60) && refresh.outcome.is_err() && refresh.started <= SystemTime::now());
    /// #     assert_eq!(ran[&Job::Recheck].outcome, Ok(()));
    /// #     drop(ran);
    /// #     // Shutdown begins 2 minutes into the fourth refresh: the loop returns at once.
    /// #     corten::time::sleep(refreshes[2] + HOUR + Duration::from_secs(120) - shared.start.elapsed()).await;
    /// #     let at = Instant::now();
    /// #     shutdown.begin();
    /// #     task.await.unwrap();
    /// #     assert_eq!(at.elapsed(), Duration::ZERO);
    /// #     assert_eq!(status.lock().unwrap()[&Job::Refresh].outcome, Err("stopped for shutdown".into()));
    /// # });
    /// ```
    ///
    /// The interval keeps time on the monotonic clock, which a change of the wall clock does not
    /// move and which some systems stop while asleep: after such a jump its marks are off the
    /// clock's until the interval is made again from `next_mark` (when a tick comes a period
    /// late, say). The next run's time, for the status page, is the app's to work out the same way.
    /// Daily at 03:30 UTC is `next_mark(HOUR * 7 / 2, 24 * HOUR)`; at 03:30 in a zone with
    /// daylight saving time takes a time-zone library, which is the app's. Jobs in separate tasks
    /// that must not overlap share a `tokio::sync::Mutex`.
    ///
    /// The loop and the `Mutex` hold within one process. An app that runs as several (a blue/green
    /// release while the old and the new both run, an app scaled out) runs each task in each of
    /// them: a job that must not run twice across them claims each run in the store they share (a
    /// row for the job and its mark, added by one instance only) and skips a run another instance
    /// claimed (instances that all claim and whose intervals start on the clock's marks; a clock
    /// ahead of the others makes runs come early by as much, and shortens or lengthens the gap when
    /// the instance that runs changes); a lock alone would let the next instance's tick run it
    /// again (the app guide, On a schedule).
    pub fn task<F, Fut>(mut self, name: &'static str, task: F) -> Self
    where
        F: FnOnce(Signal) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        self.tasks.push(Task { name, start: Box::new(move |signal| Box::pin(task(signal))) });
        self
    }

    /// How long [`serve`] waits, once shutdown begins, for the app's [tasks](App::task) to
    /// return, and for work its handlers finish ([`crate::Signal::finish`]) whose handler is gone
    /// (5 seconds unless set). A connection still answering has the longer of this and the
    /// deadline of the request it is answering, then is closed; keep the platform's wait before
    /// it kills the process above the longer of this and the deadline of every route whose
    /// requests should finish (`docker stop`: 10 seconds unless Compose's `stop_grace_period`
    /// sets it; Kubernetes: 30, `terminationGracePeriodSeconds`).
    pub fn shutdown_grace(mut self, grace: Duration) -> Self {
        self.grace = grace;
        self.set |= Set::GRACE;
        self
    }

    /// The work shutdown waits for ([`crate::Signal::finish`], a kept answer made again), for a
    /// test that sees it end.
    #[cfg(test)]
    pub(crate) fn finishing(&self) -> Arc<Finishing> {
        self.finishing.clone()
    }

    /// How long a connection may go on once shutdown begins: the longer of the grace and the
    /// deadline of the request it is answering (the app's, or its area's or API's), so a request
    /// that started before shutdown has its deadline, an answer still being written is closed by
    /// the time the platform was told to wait, and one route with a long deadline holds shutdown
    /// only while a request of its own is in progress. A deadline removed (`None`) adds nothing to
    /// the longest: a request to such a route has the longest, and one still running then is
    /// closed with its connection, as a download is. Only an app with an area or API whose
    /// deadline is not the app's keeps each request's ([`Bound`]); in any other every route's is
    /// the app's.
    fn drain(&self) -> Drain {
        self.drain_with(self.grace)
    }

    /// [`App::drain`] under another grace: a [`Server`]'s, for the app's router served bare.
    fn drain_with(&self, grace: Duration) -> Drain {
        let set = || {
            let areas = self.areas.iter().filter_map(|area| area.deadline);
            areas.chain(self.apis.iter().filter_map(|(mount, _)| mount.deadline))
        };
        Drain {
            grace,
            most: self.deadline.into_iter().chain(set().flatten()).fold(grace, Duration::max),
            each: set().any(|deadline| deadline != self.deadline),
        }
    }

    /// How long a connection may take to send a request's head (the request line and headers)
    /// before [`serve`] closes it: 30 seconds unless set, from when the connection opens or its
    /// last answer was sent. A client that opens connections and never finishes a request
    /// cannot hold them, and an idle keep-alive connection is closed after it too. A request
    /// whose head has arrived is not bounded by it: a long upload and a live stream are the
    /// [deadline](App::deadline)'s and their own, with [`App::send_timeout`] for their writes.
    /// Once the last answer is flushed and no newer request has started, the connection is idle
    /// again. If a task the handler started still reads the upload, the next transport read for
    /// it after the timeout fails as when the client has finished, not as after a reset. Holding the body without reading can defer
    /// that read and keep the connection open past the timeout.
    /// A connection that switches (a WebSocket's `101`, or a tunnel's `2xx` to `CONNECT`) is the
    /// route's: neither this nor the deadline, which covers only the handler, bounds it, and
    /// [`App::send_timeout`] bounds only a write that waits, so how long one may sit idle is the
    /// route's to decide. `None` removes it, for a server that only a proxy which buffers heads
    /// reaches. The same clock has a connection of Corten's own HTTP/1.1 that has waited for a
    /// request for six to seven seconds free its two buffers (`docs/design.md#choice-own-http1`):
    /// with neither this nor [`App::send_timeout`] set there is no clock, and none frees them.
    pub fn header_timeout(mut self, timeout: impl Into<Option<Duration>>) -> Self {
        self.connections.header_timeout = timeout.into();
        self.set |= Set::HEADER_TIMEOUT;
        self
    }

    /// How long a write may wait for room in the connection's send buffer before [`serve`]
    /// closes the connection: 60 seconds unless set, as nginx's `send_timeout`. A client that
    /// sends requests and stops reading their answers cannot hold its connection, and a live
    /// stream, a feed or a WebSocket to one ends (the route sees its write fail). A blocked write
    /// counts from when the connection last reported room: a stream quiet between events is not
    /// cut for silence alone, and a download stalled on a write is cut when its reader goes that long without the
    /// system reporting room, which it does once a good part of the buffer is free, so a reader
    /// that takes a little each minute can be. Over TLS a write or a flush stays pending while the
    /// TLS library sends what it holds, and its wait starts over at each report of room too. What
    /// decides how far apart the reports come is how the client takes bytes from its socket: one
    /// that takes them in bursts (a TLS client reading whole records, `curl --limit-rate`) leaves
    /// longer gaps than one that takes the same rate evenly, over TLS and plain HTTP alike, so a
    /// short timeout can cut a slow reader that reads in bursts: with 16 KiB buffers and a
    /// 2-second timeout, a tokio-rustls client taking 2 KiB every 125 ms was cut within 9 seconds,
    /// and the same rate taken evenly from the socket was kept past 30, over TLS and plain HTTP.
    /// While the connection's task has spent tokio's cooperative budget (a route reading a flood
    /// of input), a report of room does not start the wait over. A TLS connection's last record,
    /// written as it closes, is held to it too. `None` removes it, for a server that only a proxy
    /// which reads answers as they come reaches; with [`App::header_timeout`] also `None`, the
    /// clock and its per-request work are gone. The send timeout also bounds
    /// a quiet wait for the handler or response body after a clean read-side EOF (a client
    /// that closed its sending side, or one that closed its socket where no reset to the
    /// interim `100` Corten sends on plain TCP on Linux showed it gone, as
    /// [`crate::Abort::Disconnected`] describes) or after the server reaches its discard limit on an
    /// abandoned upload. A started live feed subscription, a [`crate::live_watch`] stream, and
    /// one marked with [`Body::ends_with_client`](crate::http::Body::ends_with_client), is cut
    /// on EOF once its producer waits and its output has flushed. Unread bytes can hide EOF, but
    /// do not otherwise start the timer. When
    /// the bound ends a wait whose answer has not started, the client is sent a bodiless
    /// `503 Service Unavailable` and the connection closes; an answer already started is cut.
    /// `None` does not remove that bound: it stays at 60 seconds, because a proxy that signals
    /// a client's abort by cleanly closing its upstream connection looks the same as a
    /// half-close, and without it such work would run unbounded. On a runtime with no clock
    /// (tokio's `enable_io()` alone), which the server finds out once as it starts, there is no
    /// such bound, and the connection closes without draining unread input, which can turn the
    /// close into a reset. Built with `panic = "abort"`, such a server now exits as it starts,
    /// from that check, where it served before with [`App::deadline`] `None`: a compatibility
    /// change. With this and [`App::header_timeout`] both `None` no idle connection frees its
    /// buffers (see [`App::header_timeout`]).
    pub fn send_timeout(mut self, timeout: impl Into<Option<Duration>>) -> Self {
        self.connections.send_timeout = timeout.into();
        self.set |= Set::SEND_TIMEOUT;
        self
    }

    /// The most bytes a request's head (the request line and headers) may take: 32 KiB unless
    /// set. A larger head is answered `431 Request Header Fields Too Large` as soon as it passes
    /// the limit, and its connection is closed; that answer is the HTTP server's, with no body
    /// and none of Corten's headers, since no request was read to give it them, and a client
    /// still sending the rest may see the connection reset instead. A URL past it gets the same
    /// 431; with the limit raised above 64 KiB, a URL over 64 KiB gets 414. On Corten's own
    /// connection, a head whose method alone fills the limit, less any empty
    /// lines before it, and is longer than any registered method gets `501 Not Implemented`
    /// instead, as HTTP asks of a method longer than any the server implements ([the guide's
    /// rule](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#cortens-own-connection),
    /// item 18). It also bounds a chunked body's trailers. This limit is not a connection
    /// memory limit: body traffic can grow Corten's read buffer to 256 KiB, and the
    /// connection can retain it while waiting for the rest of the next head. Body reads
    /// can reuse a larger buffer already allocated for a head.
    /// [`App::header_timeout`] counts the idle wait after the previous answer flushes, not
    /// the full time the next head's buffer can be retained.
    /// [`App::max_connections`] bounds how many connections can wait. Raise the head limit for
    /// an app whose requests carry more (many or large cookies, long query strings); a request
    /// also has at most 100 headers.
    pub fn max_request_head(mut self, bytes: usize) -> Self {
        assert!(bytes > 0, "corten: max_request_head is at least 1 byte");
        self.connections.head = bytes;
        self.set |= Set::HEAD;
        self
    }

    /// The most connections [`serve`] holds open at once, across its listeners (no limit unless
    /// set). At the limit it accepts no more until one closes; the operating system queues the
    /// rest. Bounds what many idle or slow clients can hold of the process's sockets and memory.
    /// A switched connection (a WebSocket after its `101`, a tunnel after a `2xx` to `CONNECT`)
    /// counts until its route drops the socket, so size the cap for the sockets an app keeps open
    /// as well as for its requests, and end idle ones in the route, which no timeout of Corten's
    /// does (`docs/design.md#limit-protocol-switch`).
    pub fn max_connections(mut self, max: usize) -> Self {
        assert!(max > 0, "corten: max_connections is at least 1");
        self.connections.max = Some(max);
        self.set |= Set::MAX;
        self
    }

    /// On Linux, serves a connection on the single-threaded Tokio runtime that accepted it.
    /// There is one worker per available CPU (not pinned), shared by serves in the process.
    /// For servers with 16 or more CPUs whose handlers never block a thread, or with one CPU; the
    /// [guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#one-event-loop-per-core)
    /// says what it gains and costs. Without this setting, and off Linux, connections run on the
    /// runtime that called [`serve`].
    ///
    /// This applies to [`serve_on`] and [`serve_wrapped`] too, including a single HTTPS listener.
    /// With fewer than 32 workers they accept from the same sockets; with 32 or more, on Linux,
    /// each accepts from a TCP listening socket of its own on each address, since every worker
    /// waiting on one socket wakes for each connection and contends for its lock
    /// ([`App::per_core_sockets`] has the trade and sets either way). A worker yields after at most
    /// eight consecutive accepts without waiting (64 from a socket of its own), giving its
    /// connection tasks a chance to run. If workers cannot
    /// start, Corten warns and serves on the calling runtime. If only the listening socket cannot
    /// be duplicated or registered, workers take turns accepting instead. Router, kept answers, connection
    /// cap, timeouts and shutdown are still one server's. App tasks stay on the caller's
    /// runtime. `tokio::spawn` in a handler stays on its worker and can outlive `serve`.
    /// Shutdown or dropping the serving future stops the TCP sockets [`serve`] opened, even
    /// if workers take turns accepting or a blocked worker still holds a socket. For app-supplied
    /// listeners, a blocked worker can keep Corten's copy listening until it yields; Corten does
    /// not stop sockets a supervisor might still use.
    /// `block_in_place` panics. Move blocking work to `spawn_blocking`.
    /// A pool opened in `main` can wake another runtime for every operation; measure with
    /// production traffic before dividing a pool among workers, opening each on its worker.
    pub fn per_core(mut self) -> Self {
        self.connections.per_core = true;
        self.set |= Set::PER_CORE;
        self
    }

    /// [`App::per_core`], with each worker accepting from a TCP listening socket of its own on
    /// each address (`true`) or every worker from the one socket (`false`), whatever the number
    /// of workers. Without this, [`App::per_core`] gives workers sockets of their own when there
    /// are 32 or more. For its own sockets Corten sets `SO_REUSEPORT` on the listener (one it
    /// opened or one the app supplied) and opens a socket beside it for each other worker, and
    /// Linux divides new connections among them by a hash of each connection's addresses.
    ///
    /// On HttpArena's limited-conn load (a new connection every ten requests, on a 64-CPU
    /// machine), sockets of their own served 5-9% more requests than one socket with 32 workers,
    /// at a shorter p99 latency, and three to five times as many with 48 or 56, where every
    /// worker woke for each connection and one socket's workers spent 89-117 µs of CPU a request.
    /// Below 32 one socket did better: with 8 or 16 workers sockets of their own served 4-7% fewer
    /// requests. One socket's lower p99 there at 4,096 connections left out the clients its full
    /// queue turned away, so it is not counted until measured again
    /// (`docs/design.md#choice-per-core`).
    ///
    /// The trade of sockets of their own: the share is uneven, since connections go by hash and
    /// not to an idle worker. A worker that blocks holds the connections hashed to its socket,
    /// about one in N of the new ones for N workers, until it yields. When the server stops, each
    /// worker's socket (under `serve`, the first worker's is the one it bound) is emptied and
    /// closed at once; one that arrives between the two is reset unless the system migrates it
    /// (`net.ipv4.tcp_migrate_req=1`). Each connection taken has its step (a TLS handshake) and
    /// waits for its first request, which is answered with `Connection: close`; one that sends
    /// nothing is closed at the shutdown's grace, or once its worker runs again if it is blocked
    /// then. A supervisor or a replacement server keeping a listener it supplied gets only those
    /// waiting in that one.
    /// Another process of the same user can join the group by binding the address with
    /// `SO_REUSEPORT` and take a share. The sockets Corten opens take the listener's address, its
    /// IPv6-only setting and its bound device (`SO_BINDTODEVICE`), and Corten's backlog (1,024,
    /// capped by `net.core.somaxconn`); not the listener's backlog, `TCP_DEFER_ACCEPT` or
    /// `TCP_FASTOPEN`. A listener [`listeners`] opened keeps the depth it asked for by the number
    /// of CPUs alone (1,024 for each below 32, 1,024 from 32) when passed to [`serve_on`],
    /// [`serve_wrapped`] or [`Server::serve_tcp`]. [`listeners`] takes only a port. [`serve`]
    /// owns the sockets it opens:
    /// on Linux it raises a shared socket to 1,024 per worker, using the calling Tokio runtime's
    /// worker count for the default and connection-limited modes, the started worker count for
    /// `per_core`, and the calling runtime's count when `per_core` falls back. A raise never
    /// lowers the depth chosen at bind time; sockets of their own stay at 1,024 each.
    /// The accepted backlog trades were measured with four server CPUs and TLS, and with 32
    /// workers and plain HTTP (`docs/design.md#choice-listen-backlog`).
    ///
    /// With [`App::max_connections`] every worker accepts from the one socket, since a worker
    /// takes its permit before it accepts. Where Linux refuses the sockets (a listener another
    /// user opened, such as a systemd socket created as root for a service that runs as another
    /// user, or a port below 1024 without `CAP_NET_BIND_SERVICE`), Corten warns, restores the
    /// listener's `SO_REUSEPORT` setting, and every worker accepts from the one socket. Off Linux
    /// this is [`App::per_core`].
    pub fn per_core_sockets(mut self, each: bool) -> Self {
        self.connections.per_core = true;
        self.connections.sockets = Some(each);
        self.set |= Set::PER_CORE | Set::SOCKETS;
        self
    }

    // Only the differential tests can serve the reference connection.
    #[cfg(test)]
    pub(crate) fn test_connection(mut self, native: bool) -> Self {
        self.connections.reference = !native;
        self
    }

    #[cfg(test)]
    pub(crate) fn test_free_after(mut self, mark: &'static crate::watch::TestMark) -> Self {
        self.connections.free_after = Some(mark);
        self
    }

    #[cfg(test)]
    pub(crate) fn test_eager_policy(mut self, eager: bool) -> Self {
        self.connections.eager_policy = eager;
        self
    }

    /// Served as [`serve_on`] serves it, to a stop that is the process's drain, where a test
    /// gives `run` a stop of its own.
    #[cfg(test)]
    pub(crate) fn test_drains(mut self, drains: bool) -> Self {
        self.drains = drains;
        self
    }

    /// On Corten's own HTTP/1 connection, finish writing and successfully flush each final
    /// answer to the transport before beginning the next pipelined request. Off by default,
    /// so small answers can share one write. This does not change the read-ahead limits.
    ///
    /// Without strict ordering, handlers in a pipeline can run before earlier answers flush,
    /// even for a client that reads nothing. Strict ordering is not a limit on how much work a
    /// client can request. Even a single complete request can run after the client's clean TCP
    /// half-close (FIN), and a client that closed its socket is seen only by a reset (on Linux,
    /// the one an interim `100` draws). Bound costly or state-changing work per client or by
    /// concurrency.
    /// A successful flush does not mean the client read the answer. This is not a guarantee
    /// that a retried request runs only once.
    pub fn strict_pipelining(mut self, enabled: bool) -> Self {
        self.connections.strict_pipelining = enabled;
        self.set |= Set::STRICT_PIPELINING;
        self
    }

    /// A tower layer around the whole app, outside the router and every stage of
    /// [`crate::middleware`], for what must see the raw request first: a cap on body size or a
    /// trace span. Use [`App::middleware`] for a limit that reads [`crate::ClientIp`], which needs
    /// the app's trusted proxy settings. A layer sees the request before its route is matched (so with no
    /// [`crate::middleware::MatchedPath`]), and the route's answer with its body: the router
    /// empties a `HEAD`'s body after every layer, keeping its length, and the server writes any
    /// other answer's `Content-Length` from the body it is handed, so a layer may change the
    /// body. It is made once, around the whole app, so what it keeps (a concurrency
    /// limit's count) is the app's, not a route's. Layers added later go outside earlier ones. A step inside Corten's order
    /// (after its checks, with the error page around it) is a [`Middleware`] ([`App::middleware`]). In an app
    /// whose areas or APIs set deadlines of their own, a request a layer holds or answers itself,
    /// or runs on a task of its own, has not told its connection its deadline when shutdown
    /// begins: the connection has the grace, then the longest deadline
    /// ([`App::shutdown_grace`]).
    ///
    /// A layer sees each request a client sends once, and no request Corten makes inside the app:
    /// a call to an MCP tool that is a route (`agent::Tools::from_route`, feature `agent`) reaches
    /// its route through the router and its middleware, not through the layers, which saw only the
    /// MCP request, a `POST` to the endpoint's path. A check that decides by path or method (one
    /// that guards `DELETE`, or an admin prefix) belongs in [`App::middleware`], which sees the call
    /// as its route's request.
    pub fn layer<L>(mut self, layer: L) -> Self
    where
        L: tower_layer::Layer<Router> + Send + 'static,
        L::Service: tower_service::Service<Request> + Clone + Send + Sync + 'static,
        <L::Service as tower_service::Service<Request>>::Response: crate::response::IntoResponse + 'static,
        <L::Service as tower_service::Service<Request>>::Error: Into<Infallible> + 'static,
        <L::Service as tower_service::Service<Request>>::Future: Send + 'static,
    {
        self.layers.push(Box::new(move |router: Router| router.layer(layer)));
        self
    }

    /// What `/health/ready` checks (default: always ready): `.ready(move || db_reachable(pool.clone()))`.
    /// A check that has not answered within 800 ms is `unavailable` ([`App::ready_within`]), so the
    /// probe gets its answer inside its own timeout (Kubernetes': one second) even when the check
    /// waits on a database that is down (sqlx's pool waits 30 seconds for a connection).
    ///
    /// ```
    /// # tokio::runtime::Builder::new_current_thread().enable_time().start_paused(true).build().unwrap().block_on(async {
    /// use corten::{prelude::*, Local};
    ///
    /// // A database that does not answer.
    /// let app = App::new(Routes::new()).ready(|| std::future::pending::<bool>()).test();
    /// let ready = app.get(&Local::parse("/health/ready").unwrap()).await;
    /// assert_eq!(ready.status(), 503);
    /// # });
    /// ```
    pub fn ready<F, Fut>(mut self, ready: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        self.ready = Some(Arc::new(move || Box::pin(ready())));
        self
    }

    /// How long `/health/ready` waits for the app's [check](App::ready) before it answers
    /// `unavailable` (800 ms unless set). Keep it under the probe's own timeout: Kubernetes waits
    /// one second unless `timeoutSeconds` says, a `docker` healthcheck 30, most load balancers 5.
    /// Past the limit the check is dropped, and one warning is logged until it answers again.
    pub fn ready_within(mut self, limit: Duration) -> Self {
        self.ready_within = limit;
        self
    }

    /// A client that sends requests to the finished app in its tests, without a socket:
    /// `app.test().get(&url::Home).await` ([`crate::testing`]). It starts none of the app's
    /// [tasks](App::task).
    pub fn test(self) -> crate::testing::Client {
        crate::testing::Client::new(self.router())
    }

    /// The finished router: the app's routes with everything around them, its
    /// [layers](App::layer) included. For serving it another way, and for a test that sends what
    /// [`App::test`]'s client does not (a live stream it reads as it comes); it starts none of the
    /// app's [tasks](App::task). A connection loop of the app's own gives each request the client's
    /// address as a [`crate::PeerAddr`] in its extensions, which [`crate::ClientIp`] starts from,
    /// and supplies `Content-Length` from the body's exact size when the answer allows a length
    /// and the loop frames it by none other. The router can supply it for `HEAD`, whose body it
    /// drops.
    ///
    /// Tasks belong to whoever serves the `App`: [`serve`] and a [`Server`] given the app run
    /// them, and nothing given its router does. A [`Server`] given the router serves it on the
    /// connection `serve` uses, tells the work the handlers of its own requests finish
    /// ([`crate::Signal::finish`]) of its stop and waits for it, ends its live streams there,
    /// and lets a request in progress have its deadline; it offers no tunnel
    /// ([`App::connect`]), and when the app had tasks it says once, as it starts, that they do
    /// not run there: in the log where the program set a `tracing` subscriber, on standard
    /// error where it set none. The router is `Clone`; each server it is given to keeps to
    /// its own requests, and it may be served again after a stop.
    ///
    /// That is the way to a second listener of another kind. A server takes listeners of one
    /// type, so an app on a public port and on a Unix socket has two servers; given the app
    /// twice they would run its tasks twice, so one is given the app and the other its router:
    ///
    /// ```no_run
    /// # #[cfg(unix)]
    /// # async fn example() -> std::io::Result<()> {
    /// use corten::{App, Routes, Server, Signal};
    ///
    /// fn app() -> App {
    ///     App::new(Routes::new()).task("sweep", |stop: Signal| async move {
    ///         stop.aborted().await;
    ///     })
    /// }
    ///
    /// let public = app();
    /// let public = public.server().serve_on(corten::listeners(3000).await?, public, corten::shutdown_signal());
    /// // The same routes for the proxy beside it; the tasks run once, with the public server.
    /// let socket = tokio::net::UnixListener::bind("/run/app.sock")?;
    /// let local = Server::default().serve_on(vec![socket], app().router(), corten::shutdown_signal());
    /// tokio::try_join!(public, local)?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn router(self) -> Router {
        self.build_router(false)
    }

    pub(crate) fn build_router(self, native: bool) -> Router {
        self.build::<App>(native)
    }

    /// The router, compiled for what serves it: `K::PAGES` is false for a router with no app, which
    /// then holds nothing of what an app draws and serves for its pages.
    fn build<K: ServedBy>(mut self, native: bool) -> Router {
        std::sync::LazyLock::force(&crate::cache::TAG_KEY);
        // The process's stream budget, if the app sets it: set before any request of this app
        // can reserve from it.
        #[cfg(feature = "compress-rust")]
        if let Some(bytes) = self.compressed_streams {
            crate::compress::set_stream_budget(bytes);
        }
        let alone = !K::PAGES;
        let dev = !alone && self.dev.unwrap_or_else(|| std::env::var_os("CORTEN_DEV").is_some());
        let bounds = self.drain().each;
        // What a server given the router alone keeps of the app (`Server`, `Serve`).
        let kept = Arc::new(crate::router::Kept { drain: self.drain_with(Duration::ZERO), tasks: !self.tasks.is_empty() });
        if alone {
            // Every path is an API's, so one no route has is answered as an API answers it.
            if !self.apis.iter().any(|(mount, _)| mount.prefix == "/") {
                self.apis.push((Mount::new("/".to_owned(), &Api::<(), Alone>::new()), Table::new()));
            }
            alone::proxies_unread(&self.policy);
        }
        // An API inside another takes what it leaves unset from the nearest one around it, which
        // took its own first (outermost first); then the innermost comes first, so the first
        // whose prefix holds a path is the request's.
        self.apis.sort_by_key(|(mount, _)| mount.prefix.len());
        // A route an API writes under a longer API's prefix would be answered with that API's
        // settings, not its own: named with the innermost API that holds it.
        for (at, (outer, _)) in self.apis.iter().enumerate() {
            for path in &outer.written {
                let holder = self.apis[at + 1..].iter().rev().find(|(inner, _)| crate::api::under(&inner.prefix, path));
                if let Some((inner, _)) = holder {
                    panic!(
                        "corten: the route {path:?} of App::api({:?}) is under App::api({:?}), whose settings would answer it; move it to that API (its routes module, or its .route)",
                        outer.prefix, inner.prefix
                    );
                }
            }
        }
        for at in 1..self.apis.len() {
            let (outer, inner) = self.apis.split_at_mut(at);
            let mount = &mut inner[0].0;
            if let Some((around, _)) = outer.iter().rev().find(|(around, _)| crate::api::under(&around.prefix, &mount.prefix)) {
                mount.inherit(around);
            }
        }
        for (mount, _) in &self.apis {
            mount.finish();
        }
        self.apis.reverse();
        for area in &self.areas {
            if let Some((mount, ..)) = self.apis.iter().find(|(mount, ..)| mount.contains(area.prefix)) {
                panic!("corten: the area {:?} is under App::api({:?}), whose routes answer only JSON", area.prefix, mount.prefix);
            }
        }
        // An unstaged route meets none of an area's or API's settings, so it is declared in the
        // module of the innermost one whose prefix holds it, where a reader of that area or API
        // sees it, and its parameter or catch-all cannot reach another one's prefix (`/pay/{id}`
        // at `/pay/api`): a staged route that does is turned away per request, which an unstaged
        // one never meets.
        let prefixes: Vec<&str> =
            self.areas.iter().map(|area| area.prefix).chain(self.apis.iter().map(|(mount, ..)| mount.prefix.as_str())).collect();
        // Nor is its path routed again elsewhere (the app's routes and an area's share a path as
        // one route): a method the unstaged route lacks would get its 405 (or the router's 501)
        // there, with no stage.
        let all_written: Vec<&str> = (self.pages.iter().map(|(p, _)| *p))
            .chain(self.areas.iter().flat_map(|area| area.pages.iter().map(|(p, _)| *p)))
            .chain(self.api_paths.iter().copied())
            .collect();
        // As the router matches it: a parameter's name and the text after it (`{n}.xml`) do not
        // count, so `/x/{n}.xml` and `/x/{id}.json` are one route.
        fn routed(path: &str) -> String {
            let segments = path.split('/').map(|segment| match segment.strip_prefix('{') {
                Some(rest) if rest.starts_with('*') => "{*}",
                Some(_) => "{}",
                None => segment,
            });
            segments.collect::<Vec<_>>().join("/")
        }
        let all_routed: Vec<String> = all_written.iter().map(|path| routed(path)).collect();
        for route in &self.unstaged.0 {
            let written = route.written;
            let shape = routed(written);
            if all_routed.iter().filter(|p| **p == shape).count() > 1 {
                panic!("corten: the route {written:?} says unstaged and its path is routed again in another module, where its other methods would meet no stage; give the unstaged route a path of its own");
            }
            let holder = prefixes.iter().copied().filter(|prefix| crate::api::under(prefix, written)).max_by_key(|p| p.len());
            if holder != route.declared_in {
                let declared =
                    route.declared_in.map_or("the app's routes".to_string(), |prefix| format!("the module of {prefix:?}"));
                let holder = holder.map_or("the app's routes".to_string(), |prefix| format!("the module of {prefix:?}"));
                panic!("corten: the route {written:?} says unstaged and is declared in {declared}, but its path is under {holder}, whose settings it would skip unseen; declare it there");
            }
            if let Some(reached) = prefixes.iter().find(|prefix| crate::api::reaches(written, prefix)) {
                panic!("corten: the route {written:?} says unstaged and can answer under {reached:?}, whose settings it would skip; give it a segment of its own text before the parameter");
            }
        }
        // A route that says `without(..)` is held to the same limits (docs/router-layers.md,
        // guarantee 9): the stages it goes without are its path's, so no other module routes its
        // path with stages it would not see, and the scope whose stages it keeps is the one it is
        // declared in, and the only one it can answer in.
        for route in self.unstaged.named_routes() {
            let (written, declared_in, says) = (route.written, route.declared_in, route.says());
            let shape = routed(written);
            if all_routed.iter().filter(|p| **p == shape).count() > 1 {
                panic!("corten: the route {written:?} {says} and its path is routed again in another module, whose methods there would go without those stages unseen; give the route a path of its own");
            }
            let holder = prefixes.iter().copied().filter(|prefix| crate::api::under(prefix, written)).max_by_key(|p| p.len());
            if holder != declared_in {
                let declared = declared_in.map_or("the app's routes".to_string(), |prefix| format!("the module of {prefix:?}"));
                let holder = holder.map_or("the app's routes".to_string(), |prefix| format!("the module of {prefix:?}"));
                panic!("corten: the route {written:?} {says} and is declared in {declared}, but its path is under {holder}, whose stages it would go without unseen; declare it there");
            }
            if route.relays() {
                continue;
            }
            if let Some(reached) = prefixes.iter().find(|prefix| crate::api::reaches(written, prefix)) {
                panic!("corten: the route {written:?} {says} and can answer under {reached:?}, whose stages it would go without; give it a segment of its own text before the parameter");
            }
        }
        // An area's stylesheet is a section of the asset pipeline.
        let sections: Vec<(&str, &[crate::Component])> = self
            .areas
            .iter()
            .filter(|area| !area.components.is_empty())
            .map(|area| (area.prefix, area.components.as_slice()))
            .collect();
        let assets = if alone { None } else { load_assets(self.static_files, dev, &self.components, &sections).map(Arc::new) };
        let mut head = String::new();
        if let Some(href) = assets.as_ref().and_then(|a| a.stylesheet()) {
            head.push_str(&format!(r#"<link rel="stylesheet" href="{href}">"#));
        }
        let mut routes = self.routes;
        // Corten's own routes: an API prefix does not take them over. A router alone has none.
        let mut own = Own {
            exact: if alone { Vec::new() } else { vec!["/health/live", "/health/ready"] },
            prefixes: if alone { Vec::new() } else { vec!["/corten/".to_string()] },
            companions: (self.apis.iter().flat_map(|(mount, _)| mount.own.iter().cloned()))
                .chain(self.areas.iter().flat_map(|area| area.companions.iter().cloned()))
                .collect(),
        };
        if !alone {
            routes = routes.merge(crate::runtime_routes());
        }
        let mut offline = None;
        if let Some(pwa) = self.pwa.filter(|_| !alone) {
            let pwa = pwa.resolve(assets.as_deref());
            head.push_str(r#"<link rel="manifest" href="/manifest.webmanifest">"#);
            if let Some(color) = pwa.theme_color() {
                head.push_str(&format!(r#"<meta name="theme-color" content="{}">"#, crate::escape(color)));
            }
            if !dev {
                head.push_str(&format!(r#"<meta name="corten-sw" content="{}">"#, crate::pwa::WORKER_PATH));
            }
            offline = Some(pwa.offline_path().to_string());
            own.exact.extend([crate::pwa::MANIFEST_PATH, crate::pwa::WORKER_PATH]);
            routes = routes.merge(pwa.routes());
        }
        if self.client_zone {
            head.push_str(r#"<meta name="corten-zone">"#);
        }
        if dev {
            let boot = format!(
                "{:x}",
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()
            );
            head.push_str(&format!(r#"<meta name="corten-dev" content="{boot}">"#));
            routes = routes.route(
                "/corten/dev",
                get(move || {
                    let first = Event::new().retry(Duration::from_millis(250)).data(&boot);
                    let events = stream::once(async move { first }).chain(stream::pending());
                    async move { crate::sse::response(events).map(crate::body::Body::ends_with_client) }
                }),
            );
            // The runtime's checks that only a developer needs (js/dev.js), as the source: no
            // production page loads it. With the three runtime modules it imports, so it reads
            // `data-on`, finds a form field and knows the marks only the whole runtime acts on as the
            // runtime does. Its import of `corten` is the
            // runtime's URL, as a page has no import map, so it shares the page's runtime; the
            // handlers runtime loads the same checks linked to it.
            static DEV_JS: std::sync::OnceLock<[String; 2]> = std::sync::OnceLock::new();
            let [dev_js, handlers_dev_js] = DEV_JS.get_or_init(|| {
                let linked =
                    |runtime: &str| crate::script::link(crate::DEV_JS, |name| (name == "corten").then(|| runtime.to_string()));
                [linked(crate::runtime_url()), linked(crate::handlers_path())]
            });
            for (path, source) in [
                ("/corten/dev.js", dev_js.as_str()),
                ("/corten/handlers-dev.js", handlers_dev_js.as_str()),
                ("/corten/on.js", crate::DEV_ON_JS),
                ("/corten/field.js", crate::DEV_FIELD_JS),
                ("/corten/marks.js", crate::DEV_MARKS_JS),
            ] {
                routes = routes.route(
                    path,
                    get(move || async move {
                        let head =
                            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, "no-store")];
                        (head, source)
                    }),
                );
            }
        }
        if let Some(assets) = &assets {
            own.prefixes.push(assets.mount_prefix());
            routes = routes.merge(assets.app_routes(Plain::<M>::has_middleware(&())));
        }
        // The icon browsers ask for on their own, unless a route of the app's matches the path
        // (a catch-all or a parameter one too, whatever its methods), as the router would pick it.
        let favicon = crate::assets::FAVICON_PATH;
        let api_paths: Vec<(&'static str, bool)> = self.api_paths.iter().map(|path| (*path, true)).collect();
        let taken = std::iter::once(&self.pages[..])
            .chain(self.areas.iter().map(|area| &area.pages[..]))
            .chain(std::iter::once(&api_paths[..]))
            .any(|routes| crate::route::chosen(routes, favicon).is_some());
        if !taken && !alone {
            own.exact.push(favicon);
            routes = routes.merge(crate::assets::favicon(assets.as_ref(), true));
        }
        // An unstaged route is not where Corten's own paths are (`/corten/`, the assets, the health
        // checks, the PWA's files and offline page, an API's or area's companions): one that can
        // match one of them would answer there, or join Corten's route there, outside its stages
        // (the service worker would show an unstaged answer as the offline page). A prefix is
        // reached by any parameter before it; an exact path only by a route that can match that
        // path itself (`/.well-known/{file}` cannot match `/.well-known/oauth-protected-resource/mcp`).
        // The routes macro refuses what the path alone shows (a first segment that is a parameter,
        // `/corten/..`, `/health/live`, `/health/{..}`); this is the rest.
        for path in self.unstaged.paths() {
            let reached = (own.prefixes.iter().map(|prefix| prefix.trim_end_matches('/')))
                .find(|prefix| crate::api::under(prefix, path) || crate::api::reaches(path, prefix))
                .or_else(|| own.exact.iter().copied().find(|exact| crate::route::routes_path(path, exact)))
                .or_else(|| {
                    (own.companions.iter().map(String::as_str)).find(|companion| crate::route::routes_path(path, companion))
                })
                .or_else(|| offline.as_deref().filter(|offline| crate::route::routes_path(path, offline)));
            if let Some(corten_s) = reached {
                panic!("corten: the route {path:?} says unstaged and can answer at {corten_s:?}, which is Corten's own; give it a first segment of its own text");
            }
        }
        // Nor does a route that says `without(..)` reach them, whose stages it would take away.
        // A relay leaves them what its parameter or catch-all matches of them.
        for route in self.unstaged.named_routes() {
            let (path, says) = (route.written, route.says());
            let yields = route.relays() && path.contains('{');
            let reached = (own.prefixes.iter().map(|prefix| prefix.trim_end_matches('/')))
                .find(|prefix| crate::api::under(prefix, path) || !yields && crate::api::reaches(path, prefix));
            if yields && reached.is_none() {
                continue;
            }
            let reached = reached
                .or_else(|| own.exact.iter().copied().find(|exact| crate::route::routes_path(path, exact)))
                .or_else(|| {
                    (own.companions.iter().map(String::as_str)).find(|companion| crate::route::routes_path(path, companion))
                })
                .or_else(|| offline.as_deref().filter(|offline| crate::route::routes_path(path, offline)));
            if let Some(corten_s) = reached {
                panic!("corten: the route {path:?} {says} and can answer at {corten_s:?}, which is Corten's own; give it a first segment of its own text");
            }
        }
        routes = routes.merge(match self.ready {
            _ if alone => Table::new(),
            None => crate::health(|| async { true }),
            Some(ready) => {
                let limit = self.ready_within;
                // Set while the check keeps running past its limit, so a probe every few seconds
                // logs the hang once rather than each time.
                let late = Arc::new(std::sync::atomic::AtomicBool::new(false));
                crate::health(move || {
                    let check = ready();
                    let late = late.clone();
                    async move {
                        match tokio::time::timeout(limit, check).await {
                            Ok(ready) => {
                                late.store(false, std::sync::atomic::Ordering::Relaxed);
                                ready
                            }
                            Err(_) => {
                                if !late.swap(true, std::sync::atomic::Ordering::Relaxed) {
                                    not_ready_in_time(limit);
                                }
                                false
                            }
                        }
                    }
                })
            }
        });

        // An app with a design whose failures would leave it: said once, while it is developed.
        #[cfg(debug_assertions)]
        if self.error_page.is_none() && assets.as_ref().is_some_and(|assets| assets.styled()) {
            no_error_page();
        }
        let error_page_language = self.error_page.is_some() || self.locales.is_some() || !self.layout_reads.is_empty();
        let (error_page, reads_address) = match self.error_page {
            _ if alone => (page::no_error_page(), false),
            Some(page) => page,
            None => (error_page_fn(default_error_page, ()), false),
        };
        let mut shared = Shared::new(error_page, assets, head);
        shared.error_page_language = error_page_language;
        shared.error_page_address = reads_address || !self.layout_reads.is_empty();
        shared.finishing = self.finishing.clone();
        shared.offline = offline;
        shared.locales = self.locales;
        shared.client_zone = self.client_zone;
        #[cfg(feature = "zones")]
        {
            shared.zoned_dates = self.zoned_dates;
        }
        shared.dev = dev;
        shared.layout_reads = self.layout_reads.into();
        // The same path routed in two places (the app's routes and an area's) is one route to the router,
        // with the methods of both.
        let mut pages: Vec<(&'static str, bool)> = Vec::new();
        let written: Vec<&'static str> = self
            .pages
            .iter()
            .chain(self.areas.iter().flat_map(|area| &area.pages))
            .map(|(p, _)| *p)
            .chain(self.api_paths.iter().copied())
            .collect();
        crate::route::assert_no_clash(&written);
        shared.text_after = written.iter().copied().filter(|route| crate::route::has_text_after(route)).collect();
        for &(pattern, get) in self.pages.iter().chain(self.areas.iter().flat_map(|area| &area.pages)) {
            match pages.iter_mut().find(|(p, _)| *p == pattern) {
                Some((_, has)) => *has |= get,
                None => pages.push((pattern, get)),
            }
        }
        shared.pages = pages.into();
        // What is not a page however the app's routes match it: Corten's own paths and the APIs.
        shared.not_pages = NotPages { own: own.clone(), apis: self.apis.iter().map(|(mount, _)| mount.prefix.clone()).collect() };
        shared.components = self.components.iter().chain(sections.iter().flat_map(|(_, c)| c.iter())).map(|c| c.name).collect();
        if let Some(assets) = &shared.assets {
            for section in assets.section_stylesheets() {
                let index = shared.sections.len();
                shared.section_of.extend(section.components.iter().map(|name| (*name, index)));
                let link = format!(r#"<link rel="stylesheet" href="{}" data-corten-style>"#, crate::escape(&section.href));
                shared.sections.push((section.prefixes.clone(), link));
            }
        }
        let policy = if alone { self.policy } else { self.policy.and_env() };
        let hosts = policy.host_check();
        shared.proxies = policy.proxies().to_vec();
        shared.allowed_origins = policy.allowed_origins().to_vec();
        shared.https_only = policy.sends_hsts();
        let area_sources: Vec<_> =
            self.areas.iter().filter(|area| !area.sources.is_empty()).map(|area| (area.prefix, &area.sources)).collect();
        // Settings that only shape the security headers, on an app that sends none.
        #[cfg(debug_assertions)]
        for setting in policy.unsent_settings(!area_sources.is_empty()) {
            tracing::warn!("corten: the policy sets {setting} but says without_security_headers, so it has no effect");
        }
        let policy = Applied::new(policy, &area_sources);

        // The routes of the APIs and areas: each is under its prefix, which the compiler checked.
        let mut owned = Vec::with_capacity(self.apis.len() + self.areas.len());
        let mut mounts = Vec::with_capacity(self.apis.len());
        for (mut mount, api) in self.apis {
            // Only the startup checks above read it.
            mount.written = Vec::new();
            mount.exposed = written.iter().any(|route| crate::api::reaches(route, &mount.prefix));
            owned.push(api);
            mounts.push(mount);
        }
        // Only the private native service can finish response fields on the wire. The public
        // router and every outer layer must receive the ordinary, complete header map.
        let direct = native && !dev && !self.access_log && self.layers.is_empty();
        // The blocks the native writer adds for the stages and the lanes, one table for the router.
        let mut policies = crate::security::WirePolicies::default();
        // What every route's stack starts from: the policy's part of the floor, and how the router
        // is served.
        let mut base = stack::Base::new(hosts, shared.https_only, dev, direct);
        // The routes that say `unstaged`, each through a lane of its own in place of the stages:
        // the stack that keeps the floor and no layer, where under the innermost API whose prefix
        // holds it a failure is the API's JSON. An app with none has none. Under `hsts` they share
        // one block of the floor's lines.
        let mut lanes = Vec::new();
        let unstaged = (!self.unstaged.0.is_empty()).then(|| {
            let mut unstaged = Table::new();
            for crate::route::UnstagedRoute { written, path, methods, .. } in self.unstaged.0 {
                let mount = mounts.iter().find(|mount| mount.contains(path));
                let lane = stack::Stack::unstaged(&mut base, mount, &mut policies).lane(written);
                lanes.push(path);
                unstaged = unstaged.unstaged(path, written, methods, lane);
            }
            unstaged
        });
        // What each area's and API's requests meet, resolved once and given to each route's entry.
        let mut scopes = Scopes::new((self.deadline, self.body_limit), own, &self.areas, mounts, &policy);
        owned.extend(self.areas.into_iter().map(|area| area.routes));
        // One table: a path routed in two of them (the app's routes and an area's) is one route
        // with the methods of both. The unstaged routes are beside the others, each in its lane
        // (a wrong method at an unstaged route's path, or a segment without its suffix, is the
        // router's answer in that lane); an unknown URL is the app's 404 inside the stages.
        let mut table = Table::new();
        for routes in owned {
            table = table.merge(routes);
        }
        let mut table = table.merge(routes);
        if let Some(unstaged) = unstaged {
            table = table.merge(unstaged);
        }
        scopes.as_read = table.as_read(scopes.prefixes());
        let scopes = Arc::new(scopes);
        shared.scopes = Some(scopes.clone());
        // An app with no route eligible to keep a page has none for a write to drop, so its writes
        // are not counted. Under `corten dev` every load is the handler's, so a change shows on the
        // next one: the store stands so the code that decides what it keeps runs as it does in a
        // release build, but nothing is kept in it, and each `Public` route says in the log what
        // a release build does with its answer (`crate::router::Telling`).
        shared.kept = if !table.keeps() { None } else { crate::kept::Answers::new(self.kept) };
        #[cfg(feature = "compress-rust")]
        {
            shared.repeated = self.repeated;
        }
        let saying = |word| table.named().filter(move |(_, words)| words.has(word)).map(|(path, _)| path.to_owned()).collect();
        shared.untimed = saying(crate::stage::Words::DEADLINE);
        shared.own_origin = saying(crate::stage::Words::ALLOWED_ORIGINS);
        let relays = if self.access_log { table.relays() } else { Box::default() };
        let invalidation =
            self.invalidation.filter(|_| !dev).zip(shared.kept.as_ref()).map(|(handle, answers)| (handle, answers.clone()));
        if dev {
            table = table.telling();
        }
        #[cfg(feature = "agent")]
        if self.access_log {
            table = table.logging_calls(scopes.clone());
        }
        // An app whose areas and APIs have no middleware of their own runs the app's alone.
        let plain = scopes.prefixed.iter().all(|(_, scope)| scope.middleware.is_empty());
        let shared = Arc::new(shared);
        let access = self.access_log.then(|| scopes.clone());
        let router = if plain {
            let steps = K::steps(Plain(self.middleware));
            staged(table, self.connect, Layer { shared, bounds, policy, scopes, steps }, base, policies)
        } else {
            let steps = K::steps(Scoped(self.middleware));
            staged(table, self.connect, Layer { shared, bounds, policy, scopes, steps }, base, policies)
        };
        let mut router = router.keep(kept);
        // A lane makes no API's check; a route whose scope its path finds may be another API's.
        let names = access.map(|scopes| {
            router.access_names(scopes.clone(), |pattern| {
                if let Some((_, written)) = relays.iter().find(|(relay, _)| **relay == *pattern) {
                    crate::router::Leaves::ToOthers(*written)
                } else if !lanes.contains(&pattern) && scopes.of_route(pattern).is_none() {
                    crate::router::Leaves::ToApis
                } else {
                    crate::router::Leaves::None
                }
            })
        });
        // With app layers, the route is named inside them and carried out to the log.
        let (inside, outside) = if self.layers.is_empty() { (None, names) } else { (names, None) };
        if let Some(names) = inside {
            router = router.record_route(names);
        }
        for wrap in self.layers {
            router = wrap(router);
        }
        let router = if self.access_log { router.access_log(outside) } else { router };
        if let Some((handle, answers)) = invalidation {
            handle.bind(&answers);
        }
        router
    }
}

impl<M: Middleware> From<App<M>> for Router {
    fn from(app: App<M>) -> Router {
        app.router()
    }
}

/// Serves an app on `HOST`:`PORT` until Ctrl-C or `SIGTERM`, ending live streams first so
/// shutdown is quick: `corten::serve(App::new(routes)).await`. Without `HOST` it listens on the
/// loopback addresses, `127.0.0.1` and `[::1]`, so `http://localhost:PORT` answers at once
/// however the system resolves `localhost`; `PORT` defaults to 3000. With feature `log`, prints
/// logs to stdout (`RUST_LOG` style filtering is the app's choice: set its own subscriber first).
/// On Linux, raises the process's soft limit on open files to its hard limit, as every way to serve
/// an `App` or a [`Server`] does; a child process inherits it
/// ([the guide](https://github.com/corten-run/corten/blob/main/docs/guide/deploy.md#open-files)).
///
/// Shutdown, on the first Ctrl-C or `SIGTERM`: the app's [tasks](App::task) are told to stop,
/// live streams end, the listeners close, requests in progress finish (a connection still
/// answering once the longer of [`App::shutdown_grace`] and its request's deadline has passed is
/// closed), and `serve` returns once the tasks and work handlers finish
/// ([`crate::Signal::finish`]) have too (or the grace has passed).
///
/// A tower layer of the app's own goes around it with [`App::layer`]. To serve it on listeners of
/// the app's own (a Unix socket, a socket a supervisor hands over) with the same shutdown, see
/// [`serve_on`]; for HTTPS, [`serve_wrapped`].
pub async fn serve<M: Middleware>(app: App<M>) -> std::io::Result<()> {
    let app = App { drains: true, ..app };
    let listeners = listeners(3000).await?;
    let shown = match std::env::var("HOST").ok().as_deref() {
        None | Some("0.0.0.0" | "::") => "localhost".to_string(),
        Some(host) => host.to_string(),
    };
    println!("corten: listening on http://{shown}:{}", listeners[0].local_addr()?.port());
    #[cfg(target_os = "linux")]
    if app.connections.per_core {
        #[cfg(feature = "log")]
        crate::log::init();
        // These are the only listeners for which we own the sockets, not just their descriptors.
        return Box::pin(run_with_fallback(
            listeners,
            plain,
            app,
            crate::shutdown_signal(),
            prepare_owned_tcp_for_serve,
            |listeners, workers| raise_shared_backlog_after_per_core_fallback(listeners, workers, backlog(cores())),
        ))
        .await;
    }
    #[cfg(target_os = "linux")]
    return serve_after_bind(listeners, app, crate::shutdown_signal(), backlog(cores())).await;
    #[cfg(not(target_os = "linux"))]
    serve_on(listeners, app).await
}

#[cfg(target_os = "linux")]
pub(crate) async fn serve_after_bind<M: Middleware>(
    listeners: Vec<tokio::net::TcpListener>,
    app: App<M>,
    stop: impl Future<Output = ()>,
    bind_depth: u32,
) -> std::io::Result<()> {
    #[cfg(feature = "log")]
    crate::log::init();
    if let Err(error) = raise_shared_backlog(&listeners, runtime_workers(), bind_depth) {
        tracing::warn!(%error, "corten: could not raise the shared TCP listener backlog; keeping the bind-time depth");
    }
    run(listeners, plain, app, stop).await
}

/// The listeners [`serve`] uses: `HOST`:`PORT`, or without `HOST` both loopback addresses
/// (`127.0.0.1` and `[::1]`) on one port, so `localhost` answers at once however it resolves;
/// `port` when `PORT` is not set (`serve` passes 3000). For an app that serves HTTPS on them
/// ([`serve_wrapped`]), or whose own default port is not 3000
/// (`corten::serve_on(corten::listeners(8320).await?, app)`, with no `PORT` to set from the
/// program). Each asks the system to queue 1,024 connections that have finished their TCP
/// handshake but have not been accepted for each CPU the process may use below 32, where
/// `TcpListener::bind` asks for 128: there every connection comes through this one queue, on
/// the default runtime, on [`App::per_core`] and with [`App::max_connections`]. From 32 CPUs on
/// Linux it asks for 1,024, sized for `per_core`, which gives each worker a queue of its own
/// there ([`App::per_core_sockets`]); the default runtime, `max_connections` and
/// `per_core_sockets(false)` share that one queue of 1,024 among every worker, since this takes
/// only a port and not the app. `serve` then raises the shared socket on Linux after it has the
/// app, while a socket with one queue per worker stays at 1,024 per worker. `serve_on`,
/// `serve_wrapped` and `Server::serve_tcp` leave listeners supplied by the app at their chosen
/// depth. Off Linux it is
/// 1,024 for each CPU at any number. The system may hold fewer: Linux caps it at
/// `net.core.somaxconn` (4,096 by default), and macOS at `kern.ipc.somaxconn` (128 by default).
/// Windows 11 held 200 in an earlier loopback test that asked for 511.
pub async fn listeners(port: u16) -> std::io::Result<Vec<tokio::net::TcpListener>> {
    let host = std::env::var("HOST").ok();
    let port: u16 = match std::env::var("PORT") {
        Ok(port) => port.parse().map_err(|_| std::io::Error::other(format!("PORT is not a port number: {port}")))?,
        Err(_) => port,
    };
    bind(host.as_deref(), port).await
}

/// [`serve`] on listeners of the app's own: anything that implements
/// [`Listener`](crate::Listener), such as a Unix socket or a socket a supervisor hands
/// over. Shutdown is `serve`'s, across all of them: on Ctrl-C or `SIGTERM` the app's tasks are
/// told, live streams end, every listener closes and finishes its requests, and it returns once
/// the tasks and work handlers finish ([`crate::Signal::finish`]) have finished too. HTTPS is [`serve_wrapped`], which runs the handshake on each
/// connection under the app's connection limits; a listener that ran it before handing the
/// connection over would have it outside them.
pub async fn serve_on<L, M>(listeners: Vec<L>, app: App<M>) -> std::io::Result<()>
where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    M: Middleware,
{
    #[cfg(feature = "log")]
    crate::log::init();
    if listeners.is_empty() {
        return Err(std::io::Error::other("corten::serve_on: no listeners to serve on"));
    }
    run(listeners, plain, App { drains: true, ..app }, crate::shutdown_signal()).await
}

/// [`serve_on`] with a step of the app's own on each connection before HTTP, such as a TLS
/// handshake: `corten::serve_wrapped(corten::listeners(443).await?, move |tcp| acceptor.accept(tcp), app)`.
/// The step is held to what a connection is: it runs in the connection's own task, so a slow
/// client holds up no other; it counts against [`App::max_connections`] from before the
/// listener's accept; and [`App::header_timeout`] runs from the accept, so a client that stalls
/// before the step is done or after it, before its request head, is closed at the same time. A
/// step that fails closes the connection, and shutdown ends the steps in progress. The library
/// (rustls, native-tls) stays the app's, and so does its configuration: ALPN offers `http/1.1`,
/// what Corten speaks. A step whose future borrows from what it captures clones it first:
/// `move |tcp| { let acceptor = acceptor.clone(); async move { acceptor.accept(tcp).await } }`.
/// The step's error is not read: the connection closes. The IO's flush must complete only once
/// the bytes it holds have been written (tokio-rustls's does): the header timeout counts from the
/// first flush that completes after an answer's body has been taken. And while a write, a flush
/// or a close waits, the IO must wake the waker it was given only when it can take more (as
/// tokio's TCP stream and tokio-rustls do): [`App::send_timeout`] takes each such wake as the
/// client making room and starts its wait over, so an IO that also woke it to read, or woke
/// itself, could keep a client that has stopped reading open.
pub async fn serve_wrapped<L, W, F, Io, E, M>(listeners: Vec<L>, wrap: W, app: App<M>) -> std::io::Result<()>
where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<Io, E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    M: Middleware,
{
    #[cfg(feature = "log")]
    crate::log::init();
    if listeners.is_empty() {
        return Err(std::io::Error::other("corten::serve_wrapped: no listeners to serve on"));
    }
    run_wrapped(listeners, wrap, App { drains: true, ..app }, crate::shutdown_signal()).await
}

/// [`serve_wrapped`]'s serving, until `stop`: the app's step adapted to a connection's step.
pub(crate) fn run_wrapped<L, W, F, Io, E, M>(
    listeners: Vec<L>,
    wrap: W,
    app: App<M>,
    stop: impl Future<Output = ()>,
) -> impl Future<Output = std::io::Result<()>>
where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<Io, E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    M: Middleware,
{
    run(
        listeners,
        // A combinator, not an `async` block: a block awaiting the step it captured keeps room
        // for that step twice in each connection's task.
        move |io| futures_util::FutureExt::map(wrap(io), |stepped| stepped.map(|io| (io, ()))),
        app,
        stop,
    )
}

/// [`serve_wrapped`] with a value learned by the step, such as a verified client certificate,
/// the SNI name or negotiated ALPN protocol. The step returns `(io, value)`: every request on
/// that connection receives a clone as [`crate::ConnectionInfo<T>`] in its extensions. A
/// handler or [`crate::Identify`] reads it with that extractor, which makes the answer private.
/// Put several facts in one struct; use an `Arc` where cloning them would be expensive.
///
/// The handshake, HTTP and shutdown have the same connection limit, header and send timeouts,
/// and drain as [`serve_wrapped`]. Apps that need no value keep using `serve_wrapped` or
/// [`serve_on`], whose requests insert no connection-info extension.
pub async fn serve_wrapped_with<L, W, F, Io, E, T, M>(listeners: Vec<L>, wrap: W, app: App<M>) -> std::io::Result<()>
where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, T), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    T: Clone + Send + Sync + 'static,
    M: Middleware,
{
    #[cfg(feature = "log")]
    crate::log::init();
    if listeners.is_empty() {
        return Err(std::io::Error::other("corten::serve_wrapped_with: no listeners to serve on"));
    }
    run_wrapped_with(listeners, wrap, App { drains: true, ..app }, crate::shutdown_signal()).await
}

/// [`serve_wrapped_with`]'s serving, until `stop`: the app's step adapted to a connection's step.
pub(crate) fn run_wrapped_with<L, W, F, Io, E, T, M>(
    listeners: Vec<L>,
    wrap: W,
    app: App<M>,
    stop: impl Future<Output = ()>,
) -> impl Future<Output = std::io::Result<()>>
where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, T), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    T: Clone + Send + Sync + 'static,
    M: Middleware,
{
    run(
        listeners,
        // A combinator, not an `async` block: a block awaiting the step it captured keeps room
        // for that step twice in each connection's task.
        move |io| futures_util::FutureExt::map(wrap(io), |stepped| stepped.map(|(io, info)| (io, crate::ConnectionInfo(info)))),
        app,
        stop,
    )
}

/// The step on a connection that has none: the listener's IO itself.
pub(crate) fn plain<I>(io: I) -> std::future::Ready<Result<(I, ()), std::convert::Infallible>> {
    std::future::ready(Ok((io, ())))
}

/// Serves `app` on `listeners` with its tasks running until `stop` resolves; then tells the tasks
/// and work handlers finish to stop, lets each listener finish its requests and waits for the
/// tasks, then the work, up to the app's grace from when `stop` resolved. `wrap` is each connection's step before HTTP
/// ([`serve_wrapped`]), [`plain`] for none.
pub(crate) fn run<L, W, F, Io, E, D, M>(
    listeners: Vec<L>,
    wrap: W,
    app: App<M>,
    stop: impl Future<Output = ()>,
) -> impl Future<Output = std::io::Result<()>>
where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    M: Middleware,
{
    run_with(listeners, wrap, app, stop, prepare_supplied)
}

async fn run_with<L, W, F, Io, E, D, M>(
    listeners: Vec<L>,
    wrap: W,
    app: App<M>,
    stop: impl Future<Output = ()>,
    prepare: PrepareWorkers<L>,
) -> std::io::Result<()>
where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    M: Middleware,
{
    run_with_fallback(listeners, wrap, app, stop, prepare, |_, _| {}).await
}

async fn run_with_fallback<L, W, F, Io, E, D, M, R>(
    listeners: Vec<L>,
    wrap: W,
    app: App<M>,
    stop: impl Future<Output = ()>,
    prepare: PrepareWorkers<L>,
    fallback: R,
) -> std::io::Result<()>
where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    M: Middleware,
    R: FnOnce(&[L], usize),
{
    serve_started(listeners, wrap, app.start(), stop, prepare, fallback).await
}

/// Serves what was started: its tasks run until `stop` resolves; then they and the work handlers
/// finish are told to stop, each listener finishes its requests, and it waits for the tasks, then
/// the work, up to the grace from when `stop` resolved. An error, with nothing started, where
/// there is no number to give the server ([`Serving::begin`]).
async fn serve_started<L, W, F, Io, E, D, R>(
    listeners: Vec<L>,
    wrap: W,
    started: Started,
    stop: impl Future<Output = ()>,
    prepare: PrepareWorkers<L>,
    fallback: R,
) -> std::io::Result<()>
where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    R: FnOnce(&[L], usize),
{
    let Started { router, connections, tasks, finishing, grace, alone, drains } = started;
    // Its connections carry its number from here until it returns, so what asks for the
    // server of a request finds this one's work and stop. A server whose stop is the
    // process's drain has none to give ([`Started::drains`]).
    let serving = if drains { Serving::unnumbered() } else { Serving::begin(&finishing, alone)? };
    let connections = Connections { server: serving.number(), ..connections };
    let running = Running::start(tasks, finishing.signal().clone());
    let stopped = std::sync::OnceLock::new();
    let stop = async {
        stop.await;
        let _ = stopped.set(tokio::time::Instant::now());
        running.stop();
        finishing.tell_threads();
    };
    // App's router already validates the target alongside its policy, and is always ready.
    serve_service_with_fallback(listeners, wrap, router, connections, stop, prepare, fallback).await;
    let until = after(*stopped.get().expect("serving ends only after shutdown begins"), grace);
    running.finish(until, grace).await;
    finishing.wait(until, grace).await;
    drop(serving);
    Ok(())
}

/// `wait` after `began`. One too long to add is no bound: tokio's own far future, 30 years.
fn after(began: tokio::time::Instant, wait: Duration) -> tokio::time::Instant {
    began.checked_add(wait).unwrap_or_else(|| began + Duration::from_secs(86400 * 365 * 30))
}

/// The listeners for `host`:`port`; without a host, the IPv4 and IPv6 loopback addresses on one
/// port. Browsers resolve `localhost` to `::1` first on some systems (Windows does), and a server
/// only on `127.0.0.1` then answers each new connection a fallback later, about 200 ms (measured
/// on Windows with Chromium and curl). A system without IPv6 gets `127.0.0.1` alone, but a `[::1]`
/// port another process holds is an error: `localhost` would reach that process instead (port 0,
/// any free port, tries another pair).
pub(crate) async fn bind(host: Option<&str>, port: u16) -> std::io::Result<Vec<tokio::net::TcpListener>> {
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
    if let Some(host) = host {
        // Each address the host resolves to in turn, as `TcpListener::bind` tries them.
        let mut last = None;
        for addr in tokio::net::lookup_host((host, port)).await? {
            match listen(addr) {
                Ok(listener) => return Ok(vec![listener]),
                Err(error) => last = Some(error),
            }
        }
        return Err(last.unwrap_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("HOST {host} resolves to no address"))
        }));
    }
    let mut tries = 0;
    loop {
        let v4 = listen(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))?;
        match listen(SocketAddr::from((Ipv6Addr::LOCALHOST, v4.local_addr()?.port()))) {
            Ok(v6) => return Ok(vec![v4, v6]),
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
                tries += 1;
                if port != 0 || tries == 8 {
                    return Err(error);
                }
            }
            Err(_) => return Ok(vec![v4]),
        }
    }
}

/// Requested kernel queue depth for completed TCP handshakes waiting to be accepted, for each
/// worker that accepts from the queue: a socket a worker has to itself asks for this
/// ([`sibling`]), one every worker shares this times the workers ([`backlog`]).
/// 1,024 was the smallest tested depth that avoided retransmits in a 1,024-client burst on
/// Linux. A deeper queue can use more kernel memory when [`App::max_connections`] holds off
/// accepts (`docs/design.md#choice-listen-backlog`).
const BACKLOG: u32 = 1024;

/// The depth [`listen`] asks for when `workers` workers may serve what the socket queues:
/// [`BACKLOG`] for each below [`OWN_SOCKETS_FROM`], and off Linux at any number, where every
/// connection comes through this one queue. From [`OWN_SOCKETS_FROM`] on Linux, [`BACKLOG`]:
/// `per_core` gives each worker a socket of its own there, and this one is the first worker's.
/// [`listeners`] takes only a port, so from [`OWN_SOCKETS_FROM`] the default runtime,
/// [`App::max_connections`] and `per_core_sockets(false)`, which share this socket among every
/// worker, initially have [`BACKLOG`] in all. [`serve`] raises that shared socket using the
/// workers that actually drain it, without lowering the bind-time depth.
/// The system lowers it to its cap without an error (Linux to `net.core.somaxconn`).
pub(crate) fn backlog(workers: usize) -> u32 {
    if cfg!(target_os = "linux") && workers >= OWN_SOCKETS_FROM {
        return BACKLOG;
    }
    BACKLOG.saturating_mul(u32::try_from(workers.max(1)).unwrap_or(u32::MAX))
}

/// Requested depth for workers that share one listening queue, including on Linux from
/// [`OWN_SOCKETS_FROM`] where [`backlog`] describes a socket of a worker's own instead.
#[cfg(target_os = "linux")]
pub(crate) fn shared_backlog(workers: usize) -> u32 {
    BACKLOG.saturating_mul(u32::try_from(workers.max(1)).unwrap_or(u32::MAX))
}

/// The number of Tokio workers that drain the listener on the calling runtime. A current-thread
/// runtime reports one, including when an app calls [`serve`] from a custom runtime.
pub(crate) fn runtime_workers() -> usize {
    tokio::runtime::Handle::current().metrics().num_workers()
}

#[cfg(target_os = "linux")]
/// Raise a framework-owned shared listener for the workers that drain it. `bind_depth` is the
/// depth requested by the original bind; passing it prevents a custom runtime with fewer workers
/// from lowering a queue that was already larger.
pub(crate) fn raise_shared_backlog(
    listeners: &[tokio::net::TcpListener],
    workers: usize,
    bind_depth: u32,
) -> std::io::Result<()> {
    #[cfg(test)]
    {
        use std::os::fd::AsRawFd;
        let watched = TEST_BACKLOG_RAISE_FD.load(std::sync::atomic::Ordering::Acquire);
        if watched >= 0 && listeners.iter().any(|listener| listener.as_raw_fd() == watched) {
            TEST_BACKLOG_RAISE_ATTEMPTED.store(true, std::sync::atomic::Ordering::Release);
        }
    }
    // `listeners` already asked for the CPU-sized depth at bind time. Never replace a larger
    // request made there with a smaller runtime-worker count.
    let depth = shared_backlog(workers).max(bind_depth);
    if depth <= bind_depth {
        return Ok(());
    }
    let depth = i32::try_from(depth).unwrap_or(i32::MAX);
    for listener in listeners {
        socket2::SockRef::from(listener).listen(depth)?;
    }
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
static TEST_BACKLOG_RAISE_FD: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

#[cfg(all(test, target_os = "linux"))]
static TEST_BACKLOG_RAISE_ATTEMPTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(all(test, target_os = "linux"))]
pub(crate) fn test_watch_backlog_raise(listener: &tokio::net::TcpListener) {
    use std::os::fd::AsRawFd;
    TEST_BACKLOG_RAISE_ATTEMPTED.store(false, std::sync::atomic::Ordering::Release);
    TEST_BACKLOG_RAISE_FD.store(listener.as_raw_fd(), std::sync::atomic::Ordering::Release);
}

#[cfg(all(test, target_os = "linux"))]
pub(crate) fn test_backlog_raise_attempted() -> bool {
    TEST_BACKLOG_RAISE_ATTEMPTED.load(std::sync::atomic::Ordering::Acquire)
}

#[cfg(all(test, target_os = "linux"))]
pub(crate) fn test_clear_backlog_raise_watch() {
    TEST_BACKLOG_RAISE_FD.store(-1, std::sync::atomic::Ordering::Release);
}

#[cfg(target_os = "linux")]
pub(crate) fn raise_shared_backlog_after_per_core_fallback(
    listeners: &[tokio::net::TcpListener],
    workers: usize,
    bind_depth: u32,
) {
    if let Err(error) = raise_shared_backlog(listeners, workers, bind_depth) {
        tracing::warn!(%error, "corten: could not raise the shared TCP listener backlog after per-core workers failed; keeping the bind-time depth");
    }
}

/// The CPUs this process may use: how many per-core workers it starts ([`workers`]). The default
/// runtime's worker count comes from [`runtime_workers`] instead.
pub(crate) fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |count| count.get())
}

/// A listener on `addr` with [`backlog`] for this machine's [`cores`], otherwise as
/// `TcpListener::bind` makes it (`SO_REUSEADDR` on Unix, so a restarted server binds a port its
/// last connections still hold in `TIME_WAIT`).
fn listen(addr: std::net::SocketAddr) -> std::io::Result<tokio::net::TcpListener> {
    let socket = if addr.is_ipv4() { tokio::net::TcpSocket::new_v4()? } else { tokio::net::TcpSocket::new_v6()? };
    #[cfg(unix)]
    socket.set_reuseaddr(true)?;
    socket.bind(addr)?;
    socket.listen(backlog(cores()))
}

/// Serves `router` on every listener, each connection after its step `wrap`, until `stop`
/// resolves, then lets each finish its requests for as long as `connections.drain` gives it.
pub(crate) async fn serve_router<L, W, F, Io, E, D, S>(
    listeners: Vec<L>,
    wrap: W,
    service: S,
    connections: Connections,
    stop: impl Future<Output = ()>,
) where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    S: TransportService,
    Connection<S>: NativeService,
{
    let limits = connections.limits(crate::h1::has_clock);
    serve_on_caller(listeners, wrap, service, connections.drain, stop, limits).await;
}

async fn serve_on_caller<L, W, F, Io, E, D, S>(
    listeners: Vec<L>,
    wrap: W,
    service: S,
    drain: Drain,
    stop: impl Future<Output = ()>,
    held: Held,
) where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    S: TransportService,
    Connection<S>: NativeService,
{
    use futures_util::future::join_all;
    // When shutdown begins: when it began, and how long connections may go on from then.
    let (stopped, watch) = Stop::channel(held.http.server);
    let wrap = Arc::new(wrap);
    let servers = listeners.into_iter().map(|listener| {
        serve_listener::<false, _, _, _, _, _, _, _>(
            listener,
            wrap.clone(),
            service.clone(),
            held.clone(),
            watch.clone(),
            ACCEPTS_PER_TURN,
            ClosingWatch::clone,
        )
    });
    let stopping = async {
        stop.await;
        Stop::begin(&stopped, Closing { began: tokio::time::Instant::now(), drain });
    };
    let counts = beside(stopping, join_all(servers)).await;
    report_drain(drain, counts.into_iter().sum());
}

impl Connections {
    /// The clock for the header and send timeouts, which also wakes a connection that has waited
    /// for a request past [`crate::watch::FREE_AFTER`] to free its buffers.
    fn clock(&self) -> Option<Arc<crate::watch::Clock>> {
        let clock = crate::watch::Clock::start(self.header_timeout, self.send_timeout);
        #[cfg(test)]
        if let (Some(clock), Some(mark)) = (&clock, self.free_after) {
            clock.test_mark(mark);
        }
        clock
    }

    fn limits(self, has_clock: impl FnOnce() -> bool) -> Held {
        Held {
            clock: self.clock(),
            open: self.max.map(|max| Arc::new(tokio::sync::Semaphore::new(max))),
            bounds: self.drain.each,
            tunnels: self.tunnels,
            // Probe once per server, not once per client. A worker runtime always has a clock.
            http: OwnHttp1 {
                head: self.head,
                clock: has_clock(),
                ahead: if self.strict_pipelining { 1 } else { crate::h1::AHEAD },
                closes: false,
                server: self.server,
            },
            #[cfg(test)]
            reference: self.reference,
        }
    }
}

/// The alternate serving future: only a server opting in creates it or polls its join set.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) async fn serve_per_core<L, W, F, Io, E, D, S>(
    listeners: Vec<L>,
    wrap: W,
    service: S,
    connections: Connections,
    stop: impl Future<Output = ()>,
    workers: impl FnOnce(Option<&crate::watch::Clock>) -> std::io::Result<Arc<[tokio::runtime::Handle]>>,
    prepare: PrepareWorkers<L>,
) where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    S: TransportService,
    Connection<S>: NativeService,
{
    serve_per_core_with_fallback(listeners, wrap, service, connections, stop, workers, prepare, |_, _| {}).await;
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn serve_per_core_with_fallback<L, W, F, Io, E, D, S, R>(
    listeners: Vec<L>,
    wrap: W,
    service: S,
    connections: Connections,
    stop: impl Future<Output = ()>,
    workers: impl FnOnce(Option<&crate::watch::Clock>) -> std::io::Result<Arc<[tokio::runtime::Handle]>>,
    prepare: PrepareWorkers<L>,
    fallback: R,
) where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    S: TransportService,
    Connection<S>: NativeService,
    R: FnOnce(&[L], usize),
{
    // Reserve the header/send clock before optional workers can use the last thread slot.
    let mut limits = connections.limits(|| true);
    match workers(limits.clock.as_deref()) {
        Ok(workers) => {
            let queues = own_sockets(connections.sockets, workers.len(), limits.open.is_some());
            serve_workers(listeners, wrap, service, connections.drain, stop, (&workers, prepare, queues), limits).await
        }
        Err(error) => {
            tracing::warn!(%error, "corten: could not start per-core workers; serving on the calling runtime instead");
            fallback(&listeners, runtime_workers());
            limits.http.clock = crate::h1::has_clock();
            serve_on_caller(listeners, wrap, service, connections.drain, stop, limits).await;
        }
    }
}

/// The number of per-core workers from which each accepts from a socket of its own unless the app
/// chose ([`App::per_core_sockets`]): measured in `docs/design.md#choice-per-core`.
pub(crate) const OWN_SOCKETS_FROM: usize = 32;

/// Whether each of `workers` accepts from a socket of its own: as the app set, or by their
/// number. Never under a connection limit: a worker takes its permit before it accepts, and one
/// holding a permit for a queue of its own that stays empty would keep it from the connections
/// waiting in another's.
pub(crate) fn own_sockets(set: Option<bool>, workers: usize, limited: bool) -> bool {
    !limited && set.unwrap_or(workers >= OWN_SOCKETS_FROM)
}

async fn serve_workers<L, W, F, Io, E, D, S>(
    listeners: Vec<L>,
    wrap: W,
    service: S,
    drain: Drain,
    stop: impl Future<Output = ()>,
    (workers, prepare, queues): (&[tokio::runtime::Handle], PrepareWorkers<L>, bool),
    held: Held,
) where
    L: Listener,
    L::Addr: std::fmt::Debug + 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    S: TransportService,
    Connection<S>: NativeService,
{
    let (stopped, watch) = Stop::channel(held.http.server);
    let wrap = Arc::new(wrap);
    let WorkerPlan { listeners: ready, owned, siblings, watch, own } = prepare(listeners, workers, watch, queues);
    let mut loops = tokio::task::JoinSet::new();
    let mut shutdown = WorkerShutdown { stopped: Some(stopped), owned, siblings, own };
    let turn = if own { OWN_ACCEPTS_PER_TURN } else { ACCEPTS_PER_TURN };
    for (listener, worker) in ready.into_iter().zip(workers) {
        // Each worker answers with its own copy of what every answer writes a count on.
        let (wrap, service, held, watch) = (wrap.clone(), service.for_worker(), held.clone(), watch.clone());
        loops.spawn_on(
            async move {
                serve_listener::<true, _, _, _, _, _, _, _>(listener, wrap, service, held, watch, turn, ClosingWatch::clone).await
            },
            worker,
        );
    }
    let stopping = async {
        stop.await;
        let closing = Closing { began: std::time::Instant::now().into(), drain };
        let emptied = shutdown.begin(closing);
        (closing, emptied)
    };
    // The connections taken from the workers' own sockets as they closed, served apart.
    let mut emptied_loops = tokio::task::JoinSet::new();
    let cut = std::sync::atomic::AtomicUsize::new(0);
    {
        let ended = |ended: Result<usize, tokio::task::JoinError>| match ended {
            Ok(n) => _ = cut.fetch_add(n, std::sync::atomic::Ordering::Relaxed),
            Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
            Err(error) => panic!("corten: connection worker ended: {error}"),
        };
        let serving = async {
            while let Some(done) = loops.join_next().await {
                ended(done);
            }
        };
        tokio::pin!(serving);
        let (closing, emptied) = tokio::select! {
            stopped = stopping => stopped,
            () = &mut serving => unreachable!("workers drain only after shutdown begins"),
        };
        for (n, accepted) in emptied.into_iter().enumerate().filter(|(_, accepted)| !accepted.is_empty()) {
            let (wrap, service, held) = (wrap.clone(), service.clone(), held.clone());
            let worker = &workers[n % workers.len()];
            let serving =
                async move { serve_emptied::<L::Io, L::Addr, _, _, _, _, _, _>(accepted, wrap, service, held, closing).await };
            emptied_loops.spawn_on(serving, worker);
        }
        let serving = async {
            while let Some(done) = emptied_loops.join_next().await {
                ended(done);
            }
            serving.await;
        };
        // Give worker timers time to wake their connections and report cuts before dropping the
        // remaining loops. This margin is for collecting the result, not for serving requests.
        let deadline = closing.until(None, false).into_std();
        let collect_until = deadline.checked_add(Duration::from_millis(100)).unwrap_or(deadline);
        tokio::select! {
            biased;
            () = serving => {}
            () = worker_drain_timeout(collect_until, workers, std::thread::Builder::spawn) => {
                tracing::warn!("corten: stopped waiting for per-core workers to finish draining; the connection close count may be incomplete");
            }
        }
    }
    report_drain(drain, cut.into_inner());
}

type ThreadBody = Box<dyn FnOnce() + Send>;

/// Normally independent of both the workers and the caller, whose runtime may have no time driver.
pub(crate) async fn worker_drain_timeout(
    until: std::time::Instant,
    workers: &[tokio::runtime::Handle],
    spawn: impl FnOnce(std::thread::Builder, ThreadBody) -> std::io::Result<std::thread::JoinHandle<()>>,
) {
    let (cancel, cancelled) = std::sync::mpsc::channel::<()>();
    let (expire, expired) = tokio::sync::oneshot::channel();
    let timer = spawn(
        std::thread::Builder::new().name("corten-worker-drain".into()),
        Box::new(move || {
            if cancelled.recv_timeout(until.saturating_duration_since(std::time::Instant::now())).is_err() {
                let _ = expire.send(());
            }
        }),
    );
    if let Err(error) = timer {
        tracing::warn!(%error, "corten: could not start the per-core shutdown timer; using timers on the workers");
        // A blocked worker cannot run a timer. Give every worker the same absolute deadline,
        // so any one that can still run its timer can enforce it.
        let mut timers = tokio::task::JoinSet::new();
        for worker in workers {
            timers.spawn_on(async move { tokio::time::sleep_until(until.into()).await }, worker);
        }
        while let Some(timer) = timers.join_next().await {
            if timer.is_ok() {
                return;
            }
        }
        // If no timer can run, keep waiting for the drain itself.
        return std::future::pending().await;
    }
    let _ = expired.await;
    drop(cancel);
}

fn report_drain(drain: Drain, cut: usize) {
    if cut > 0 && drain.each {
        let (grace, most) = (drain.grace, drain.most);
        tracing::warn!("corten: closed {cut} connection(s) still answering after shutdown began, each once the longer of the grace ({grace:?}) and its request's deadline had passed (at most {most:?})");
    } else if cut > 0 {
        let most = drain.most;
        tracing::warn!("corten: closed {cut} connection(s) still answering {most:?} after shutdown began");
    }
}

/// Process-wide so work a handler spawns can outlive its server. The app's tasks and shutdown
/// stay on the caller's runtime. A failed start leaves the slot empty so a later server can retry.
fn workers() -> std::io::Result<Arc<[tokio::runtime::Handle]>> {
    static WORKERS: std::sync::Mutex<Option<WorkerPool>> = std::sync::Mutex::new(None);
    WorkerPool::get_or_start(&WORKERS, || WorkerPool::start(cores(), |_| WorkerPool::runtime()))
}

pub(crate) struct WorkerPool {
    pub(crate) handles: Arc<[tokio::runtime::Handle]>,
    stop: tokio::sync::watch::Sender<bool>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

impl WorkerPool {
    pub(crate) fn runtime() -> std::io::Result<tokio::runtime::Runtime> {
        // The hooks end the worker's own waits (`corten::time`) as it parks and wakes.
        crate::time::worker_hooks(tokio::runtime::Builder::new_current_thread().enable_all()).build()
    }

    pub(crate) fn get_or_start(
        slot: &std::sync::Mutex<Option<Self>>,
        start: impl FnOnce() -> std::io::Result<Self>,
    ) -> std::io::Result<Arc<[tokio::runtime::Handle]>> {
        let mut pool = slot.lock().unwrap();
        if pool.is_none() {
            *pool = Some(start()?);
        }
        Ok(pool.as_ref().unwrap().handles.clone())
    }

    pub(crate) fn start(
        count: usize,
        build: impl Fn(usize) -> std::io::Result<tokio::runtime::Runtime> + Clone + Send + 'static,
    ) -> std::io::Result<Self> {
        Self::start_with(count, build, std::thread::Builder::spawn)
    }

    pub(crate) fn start_with(
        count: usize,
        build: impl Fn(usize) -> std::io::Result<tokio::runtime::Runtime> + Clone + Send + 'static,
        mut spawn: impl FnMut(std::thread::Builder, ThreadBody) -> std::io::Result<std::thread::JoinHandle<()>>,
    ) -> std::io::Result<Self> {
        let (stop, _) = tokio::sync::watch::channel(false);
        let mut pool = Self { handles: Arc::from([]), stop, threads: Vec::with_capacity(count) };
        let mut handles = Vec::with_capacity(count);
        for n in 0..count {
            let (ready, startup) = std::sync::mpsc::channel();
            let build = build.clone();
            let mut stop = pool.stop.subscribe();
            // Keep creation and destruction of the runtime off the caller's async runtime.
            let thread = spawn(
                std::thread::Builder::new().name(format!("corten-core-{n}")),
                Box::new(move || {
                    match build(n) {
                        Ok(runtime) => {
                            // `corten::time::sleep` queues its waits made under this runtime on
                            // this worker's own timer, which starts at the worker's first wait.
                            crate::time::on_worker_thread(runtime.handle());
                            if ready.send(Ok(runtime.handle().clone())).is_ok() {
                                runtime.block_on(async {
                                    let _ = stop.wait_for(|&stop| stop).await;
                                });
                            }
                        }
                        Err(error) => {
                            let _ = ready.send(Err(error));
                        }
                    }
                }),
            )?;
            pool.threads.push(thread);
            let handle = startup.recv().map_err(|_| std::io::Error::other("corten: worker exited during startup"))??;
            handles.push(handle);
        }
        pool.handles = handles.into();
        Ok(pool)
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        self.stop.send_replace(true);
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

type Accepts<I, A> = stream::SelectAll<stream::BoxStream<'static, (I, A)>>;
pub(crate) type ClosingWatch = tokio::sync::watch::Receiver<Stop>;
/// The last argument: each worker may accept from a queue of its own ([`worker_tcp`]).
type PrepareWorkers<L> =
    fn(Vec<L>, &[tokio::runtime::Handle], ClosingWatch, bool) -> WorkerPlan<<L as Listener>::Io, <L as Listener>::Addr>;

pub(crate) struct WorkerPlan<I, A> {
    pub(crate) listeners: Vec<WorkerListener<I, A>>,
    /// The TCP sockets whose descriptors this server owns, including when workers share accepts.
    pub(crate) owned: Vec<Arc<tokio::net::TcpListener>>,
    /// The listening sockets Corten opened beside each TCP socket for the other workers
    /// ([`worker_tcp`]): Corten's own whoever supplied the socket, so shutdown stops them.
    pub(crate) siblings: Vec<std::net::TcpListener>,
    /// The connection loops watch the same notification as the owned TCP accepts.
    pub(crate) watch: ClosingWatch,
    /// Each worker accepts from a queue of its own: Corten opened `siblings` for the others.
    pub(crate) own: bool,
}

fn accepts<L: Listener>(listeners: Vec<L>) -> Accepts<L::Io, L::Addr>
where
    L::Addr: 'static,
{
    // Keep one pending accept per address; one address becoming ready does not cancel another.
    stream::select_all(listeners.into_iter().map(|listener| {
        stream::unfold(listener, |mut listener| async move { Some((listener.accept().await, listener)) }).boxed()
    }))
}

fn shared_accepts<L: Listener>(listeners: Vec<L>, count: usize) -> Vec<WorkerListener<L::Io, L::Addr>>
where
    L::Addr: 'static,
{
    let shared = Arc::new(tokio::sync::Mutex::new(accepts(listeners)));
    (0..count).map(|_| WorkerListener::Shared(shared.clone())).collect()
}

pub(crate) fn prepare_supplied<L: Listener>(
    listeners: Vec<L>,
    workers: &[tokio::runtime::Handle],
    watch: ClosingWatch,
    queues: bool,
) -> WorkerPlan<L::Io, L::Addr>
where
    L::Addr: 'static,
{
    #[cfg(target_os = "linux")]
    if let Some((local, siblings)) = supplied_tcp(&listeners, workers, &watch, queues) {
        let own = !siblings.is_empty();
        return WorkerPlan {
            listeners: local.into_iter().map(WorkerListener::Local).collect(),
            owned: Vec::new(),
            siblings,
            watch,
            own,
        };
    }
    #[cfg(not(target_os = "linux"))]
    let _ = queues;
    WorkerPlan { listeners: shared_accepts(listeners, workers.len()), owned: Vec::new(), siblings: Vec::new(), watch, own: false }
}

/// Each worker's accepts, and the listening sockets Corten opened for them.
#[cfg(target_os = "linux")]
type WorkerAccepts<I, A> = (Vec<Accepts<I, A>>, Vec<std::net::TcpListener>);

/// Each worker's accepts from supplied Tokio TCP listeners ([`worker_tcp`]), with the sockets
/// Corten opened for them. An accept that fails once shutdown has begun waits for the worker to
/// stop, as `serve`'s own sockets' do: those Corten opened are stopped then.
#[cfg(target_os = "linux")]
fn supplied_tcp<L: Listener>(
    listeners: &[L],
    workers: &[tokio::runtime::Handle],
    watch: &ClosingWatch,
    queues: bool,
) -> Option<WorkerAccepts<L::Io, L::Addr>>
where
    L::Addr: 'static,
{
    use std::any::Any;
    use tokio::net::TcpListener;
    let sockets = listeners.iter().map(|l| (l as &dyn Any).downcast_ref::<TcpListener>()).collect::<Option<Vec<_>>>()?;
    let (local, siblings) = worker_tcp(sockets.into_iter(), workers, queues)?;
    let local = local
        .into_iter()
        .map(|sockets| {
            let stopping = sockets.into_iter().map(|socket| OwnedTcp { socket, stop: watch.clone() }).collect();
            let accepts: Box<dyn Any> = Box::new(accepts(stopping));
            accepts.downcast::<Accepts<L::Io, L::Addr>>().ok().map(|accepts| *accepts)
        })
        .collect::<Option<_>>()?;
    Some((local, siblings))
}

/// `Server::serve_tcp` owns the original supplied sockets; this typed plan leaves their backlog
/// untouched. `serve` uses [`prepare_owned_tcp_for_serve`] when it owns the sockets it opened
/// itself and may raise a shared queue after binding.
#[cfg(target_os = "linux")]
pub(crate) fn prepare_owned_tcp(
    listeners: Vec<tokio::net::TcpListener>,
    workers: &[tokio::runtime::Handle],
    watch: ClosingWatch,
    queues: bool,
) -> WorkerPlan<tokio::net::TcpStream, std::net::SocketAddr> {
    prepare_owned_tcp_with(listeners, workers, watch, |sockets, workers| worker_tcp(sockets.iter(), workers, queues))
}

/// The Linux preparation used by [`serve`], whose listeners were opened by the framework and
/// therefore may have their shared backlog raised after the app's worker mode is known.
#[cfg(target_os = "linux")]
pub(crate) fn prepare_owned_tcp_for_serve(
    listeners: Vec<tokio::net::TcpListener>,
    workers: &[tokio::runtime::Handle],
    watch: ClosingWatch,
    queues: bool,
) -> WorkerPlan<tokio::net::TcpStream, std::net::SocketAddr> {
    prepare_owned_tcp_with_backlog(listeners, workers, watch, Some(backlog(cores())), |sockets, workers| {
        worker_tcp(sockets.iter(), workers, queues)
    })
}

#[cfg(target_os = "linux")]
pub(crate) fn prepare_owned_tcp_with(
    listeners: Vec<tokio::net::TcpListener>,
    workers: &[tokio::runtime::Handle],
    watch: ClosingWatch,
    duplicate: impl FnOnce(&[tokio::net::TcpListener], &[tokio::runtime::Handle]) -> Option<WorkerTcp<tokio::net::TcpListener>>,
) -> WorkerPlan<tokio::net::TcpStream, std::net::SocketAddr> {
    prepare_owned_tcp_with_backlog(listeners, workers, watch, None, duplicate)
}

/// Prepare owned TCP listeners, optionally raising a shared queue when the caller opened them.
#[cfg(target_os = "linux")]
fn prepare_owned_tcp_with_backlog(
    listeners: Vec<tokio::net::TcpListener>,
    workers: &[tokio::runtime::Handle],
    watch: ClosingWatch,
    bind_depth: Option<u32>,
    duplicate: impl FnOnce(&[tokio::net::TcpListener], &[tokio::runtime::Handle]) -> Option<WorkerTcp<tokio::net::TcpListener>>,
) -> WorkerPlan<tokio::net::TcpStream, std::net::SocketAddr> {
    let local = duplicate(&listeners, workers);
    let own = local.as_ref().is_some_and(|(_, siblings)| !siblings.is_empty());
    if !own {
        if let Some(bind_depth) = bind_depth {
            raise_shared_backlog_after_per_core_fallback(&listeners, workers.len(), bind_depth);
        }
    }
    let owned: Vec<_> = listeners.into_iter().map(Arc::new).collect();
    let (listeners, siblings) = match local {
        Some((local, siblings)) => (
            local
                .into_iter()
                .map(|sockets| {
                    WorkerListener::Local(accepts(
                        sockets.into_iter().map(|socket| OwnedTcp { socket, stop: watch.clone() }).collect(),
                    ))
                })
                .collect(),
            siblings,
        ),
        None => {
            let shared = owned.iter().map(|socket| OwnedTcp { socket: socket.clone(), stop: watch.clone() }).collect();
            (shared_accepts(shared, workers.len()), Vec::new())
        }
    };
    WorkerPlan { listeners, owned, siblings, watch, own }
}

/// A worker's TCP socket: an accept that fails once shutdown has begun, as one does on a socket
/// shutdown stopped, waits for the worker to stop instead of logging.
#[cfg(target_os = "linux")]
struct OwnedTcp<S> {
    socket: S,
    stop: ClosingWatch,
}

#[cfg(target_os = "linux")]
impl<S: std::borrow::Borrow<tokio::net::TcpListener> + Send + Sync + 'static> Listener for OwnedTcp<S> {
    type Io = tokio::net::TcpStream;
    type Addr = std::net::SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        crate::listener::accept_tcp(self.socket.borrow(), || self.stop.has_changed().is_err() || self.stop.borrow().is_begun())
            .await
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.socket.borrow().local_addr()
    }
}

/// Each worker's sockets, one per TCP listener, and the descriptors of the listening sockets
/// Corten opened for them ([`WorkerPlan::siblings`]).
#[cfg(target_os = "linux")]
pub(crate) type WorkerTcp<L> = (Vec<Vec<L>>, Vec<std::net::TcpListener>);

/// A queue of its own for each worker on each TCP listener. The first worker registers a copy of
/// the listener's descriptor on its reactor; each other worker a listening socket of its own on
/// the same address, which `SO_REUSEPORT` (set on the listener too) joins to the listener's, so
/// the system divides new connections among the queues and wakes one worker for each. A copy of
/// one descriptor on every reactor woke every worker for each connection, and all but one found
/// none to accept (#2835). A connection the system gave to a worker's queue waits for that
/// worker, as its connections do. Without `queues` ([`own_sockets`]), or where a listener cannot
/// be shared that way, every worker registers a
/// copy of its descriptor instead; all are discarded if one registration fails.
#[cfg(target_os = "linux")]
fn worker_tcp<'a>(
    sockets: impl Iterator<Item = &'a tokio::net::TcpListener> + Clone,
    workers: &[tokio::runtime::Handle],
    queues: bool,
) -> Option<WorkerTcp<tokio::net::TcpListener>> {
    worker_tcp_with(sockets, workers, queues, sibling)
}

/// [`worker_tcp`], opening each worker's own socket with `open` (a test fails it).
#[cfg(target_os = "linux")]
pub(crate) fn worker_tcp_with<'a>(
    sockets: impl Iterator<Item = &'a tokio::net::TcpListener> + Clone,
    workers: &[tokio::runtime::Handle],
    queues: bool,
    open: impl FnMut(&tokio::net::TcpListener) -> std::io::Result<std::net::TcpListener>,
) -> Option<WorkerTcp<tokio::net::TcpListener>> {
    if queues && workers.len() > 1 {
        let had: Vec<_> = sockets.clone().map(|socket| socket2::SockRef::from(socket).reuse_port().unwrap_or(false)).collect();
        // A socket opened before one failed is closed with the rest, resetting any connection
        // the system had already given it in that moment.
        match register_tcp(sockets.clone(), workers, Some(open)) {
            Ok(registered) => return Some(registered),
            Err(error) => {
                for (socket, had) in sockets.clone().zip(had) {
                    let _ = socket2::SockRef::from(socket).set_reuse_port(had);
                }
                tracing::warn!(%error, "corten: could not open a TCP listening socket for each worker; every worker accepts from one");
            }
        }
    }
    register_tcp(sockets, workers, None::<fn(&tokio::net::TcpListener) -> std::io::Result<std::net::TcpListener>>)
        .map_err(|error| {
            tracing::warn!(%error, "corten: could not register TCP listeners on every worker; sharing accepts instead");
        })
        .ok()
}

#[cfg(target_os = "linux")]
fn register_tcp<'a>(
    sockets: impl Iterator<Item = &'a tokio::net::TcpListener> + Clone,
    workers: &[tokio::runtime::Handle],
    mut own: Option<impl FnMut(&tokio::net::TcpListener) -> std::io::Result<std::net::TcpListener>>,
) -> std::io::Result<WorkerTcp<tokio::net::TcpListener>> {
    use std::os::fd::AsFd;
    use tokio::net::TcpListener;
    if own.is_some() {
        for socket in sockets.clone() {
            socket2::SockRef::from(socket).set_reuse_port(true)?;
        }
    }
    let mut siblings = Vec::new();
    let local = workers
        .iter()
        .enumerate()
        .map(|(n, worker)| {
            let _runtime = worker.enter();
            sockets
                .clone()
                .map(|socket| {
                    let Some(open) = own.as_mut().filter(|_| n > 0) else {
                        return TcpListener::from_std(socket.as_fd().try_clone_to_owned()?.into());
                    };
                    let sibling = open(socket)?;
                    siblings.push(sibling.try_clone()?);
                    TcpListener::from_std(sibling)
                })
                .collect::<std::io::Result<Vec<_>>>()
        })
        .collect::<std::io::Result<Vec<_>>>()?;
    Ok((local, siblings))
}

/// A listening socket on `socket`'s address that joins its `SO_REUSEPORT` group, with its
/// IPv6-only setting and bound device, and Corten's [`BACKLOG`] for the one worker it is for.
/// Without the device, a sibling of a listener bound to one interface (`SO_BINDTODEVICE`, a
/// VRF, systemd's `BindToDevice=`) would listen on every interface.
#[cfg(target_os = "linux")]
pub(crate) fn sibling(socket: &tokio::net::TcpListener) -> std::io::Result<std::net::TcpListener> {
    use socket2::{Domain, Protocol, SockRef, Socket, Type};
    let addr = socket.local_addr()?;
    let original = SockRef::from(socket);
    let own = Socket::new(Domain::for_address(addr), Type::STREAM, Some(Protocol::TCP))?;
    own.set_reuse_address(true)?;
    own.set_reuse_port(true)?;
    if addr.is_ipv6() {
        own.set_only_v6(original.only_v6()?)?;
    }
    // Binding to the device the listener's owner chose needs no privilege beyond theirs; a
    // failure stops the sibling, and the workers share the listener's queue instead.
    if let Some(device) = original.device()? {
        own.bind_device(Some(&device))?;
    }
    own.bind(&addr.into())?;
    own.listen(BACKLOG as i32)?;
    own.set_nonblocking(true)?;
    Ok(own.into())
}

struct WorkerShutdown {
    stopped: Option<tokio::sync::watch::Sender<Stop>>,
    owned: Vec<Arc<tokio::net::TcpListener>>,
    siblings: Vec<std::net::TcpListener>,
    /// Each worker has a queue of its own ([`WorkerPlan::own`]): the first's is an owned socket.
    own: bool,
}

impl WorkerShutdown {
    /// Tells the workers, then stops the sockets `serve` opened and those Corten opened for the
    /// workers. Closing a socket resets the connections waiting in it, so where each worker has a
    /// queue of its own, each socket is emptied just before it closes, and what each held is
    /// returned, to be served apart ([`serve_emptied`]); one that arrives between the two is reset
    /// unless the system migrates it. One socket shared by every worker is the supplied one, or
    /// `serve`'s, whose queue is reset as before.
    fn begin(&mut self, closing: Closing) -> Vec<Vec<(std::net::TcpStream, std::net::SocketAddr)>> {
        if let Some(stopped) = &self.stopped {
            Stop::begin(stopped, closing);
        }
        let (owned, siblings) = (std::mem::take(&mut self.owned), std::mem::take(&mut self.siblings));
        let mut emptied = Vec::with_capacity(siblings.len() + owned.len());
        for socket in &owned {
            if self.own {
                emptied.push(empty_queue(socket2::SockRef::from(socket.as_ref())));
            }
            stop_worker_sockets(std::slice::from_ref(socket));
        }
        for socket in &siblings {
            emptied.push(empty_queue(socket2::SockRef::from(socket)));
            stop_siblings(std::slice::from_ref(socket));
        }
        emptied
    }
}

/// The connections waiting in a worker's own socket, taken without waiting. One its client gave
/// up on, or reset, before it was taken is skipped; the queue ends at `WouldBlock`, and any other
/// error (out of file descriptors, say) ends the taking.
fn empty_queue(socket: socket2::SockRef<'_>) -> Vec<(std::net::TcpStream, std::net::SocketAddr)> {
    use std::io::ErrorKind::{ConnectionAborted, ConnectionRefused, ConnectionReset, Interrupted, WouldBlock};
    let mut accepted = Vec::new();
    loop {
        match socket.accept() {
            Ok((stream, addr)) => {
                if let Some(addr) = addr.as_socket() {
                    accepted.push((stream.into(), addr));
                }
            }
            Err(error) if matches!(error.kind(), Interrupted | ConnectionAborted | ConnectionRefused | ConnectionReset) => {}
            Err(error) if error.kind() == WouldBlock => return accepted,
            Err(error) => {
                tracing::warn!(%error, "corten: could not take the connections waiting in a per-core TCP listening socket at shutdown; closing it resets them");
                return accepted;
            }
        }
    }
}

/// Serves on a worker the connections taken from a worker's own socket as it closed, under the
/// server's shutdown. Each has its step (a TLS handshake) and answers its client's request with
/// `Connection: close` ([`OwnHttp1::closes`]), and is told of the shutdown at the drain's grace,
/// the time a connection with no request is given: then a step still running ends, one still
/// silent closes, and the rest have the drain's time. Returns once all have ended, with how many
/// it cut.
async fn serve_emptied<I, A, W, F, Io, E, D, S>(
    accepted: Vec<(std::net::TcpStream, std::net::SocketAddr)>,
    wrap: Arc<W>,
    service: S,
    held: Held,
    closing: Closing,
) -> usize
where
    I: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    A: Send + 'static,
    W: Fn(I) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    S: TransportService,
    Connection<S>: NativeService,
{
    use std::any::Any;
    let connections: std::collections::VecDeque<_> = accepted
        .into_iter()
        .filter_map(|(stream, addr)| {
            stream.set_nonblocking(true).ok()?;
            let stream = tokio::net::TcpStream::from_std(stream).ok()?;
            let _ = stream.set_nodelay(true);
            let (stream, addr): (Box<dyn Any>, Box<dyn Any>) = (Box::new(stream), Box::new(addr));
            Some((*stream.downcast::<I>().ok()?, *addr.downcast::<A>().ok()?))
        })
        .collect();
    let (taken, all_taken) = tokio::sync::oneshot::channel();
    let (stopped, stop) = Stop::channel(held.http.server);
    let listener = Emptied { connections, taken: Some(taken) };
    let held = Held { http: OwnHttp1 { closes: true, ..held.http }, ..held };
    // The same step and connection as any listener's, so the connection's code is not made
    // twice. Told of the shutdown before its request is read, a connection would close as an
    // idle one does; told after its answer, it would have answered without `Connection: close`.
    // So the connections are told at the grace (`told`), and the accepts stop once every
    // connection is taken (`stopped`; a stop ends the accepts).
    let (told, tell) = Stop::channel(held.http.server);
    let tell = move |_: &ClosingWatch| tell.clone();
    let serving = serve_listener::<true, _, _, _, _, _, _, _>(listener, wrap, service, held, stop, ACCEPTS_PER_TURN, tell);
    let close = async {
        let _ = all_taken.await;
        Stop::begin(&stopped, closing);
        if let Some(by) = closing.began.checked_add(closing.drain.grace) {
            tokio::time::sleep_until(by).await;
            Stop::begin(&told, closing);
        }
        std::future::pending::<()>().await
    };
    tokio::select! {
        cut = serving => cut,
        () = close => unreachable!(),
    }
}

/// [`serve_emptied`]'s connections, then none, saying so with `taken`.
struct Emptied<I, A> {
    connections: std::collections::VecDeque<(I, A)>,
    taken: Option<tokio::sync::oneshot::Sender<()>>,
}
impl<I, A> Listener for Emptied<I, A>
where
    I: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    A: Send + 'static,
{
    type Io = I;
    type Addr = A;

    async fn accept(&mut self) -> (I, A) {
        if let Some(connection) = self.connections.pop_front() {
            return connection;
        }
        if let Some(taken) = self.taken.take() {
            let _ = taken.send(());
        }
        std::future::pending().await
    }

    fn local_addr(&self) -> std::io::Result<A> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

impl Drop for WorkerShutdown {
    fn drop(&mut self) {
        // Preserve cancellation (not a graceful drain) and quiet any racing accept error.
        drop(self.stopped.take());
        stop_worker_sockets(&self.owned);
        stop_siblings(&self.siblings);
    }
}

/// Stop the sockets Corten opened for workers, so connections go to the listener's other
/// sockets (a supervisor's) even while a worker that holds one is blocked.
fn stop_siblings(siblings: &[std::net::TcpListener]) {
    for socket in siblings {
        if let Err(error) = socket2::SockRef::from(socket).shutdown(std::net::Shutdown::Both) {
            tracing::warn!(%error, "corten: could not stop a per-core TCP listening socket");
        }
    }
}

/// Stop listening even if a worker cannot drop its descriptor yet.
pub(crate) fn stop_worker_sockets(listeners: &[Arc<tokio::net::TcpListener>]) {
    for socket in listeners {
        if let Err(error) = socket2::SockRef::from(socket.as_ref()).shutdown(std::net::Shutdown::Both) {
            tracing::warn!(%error, "corten: could not stop the per-core TCP listening socket");
        }
    }
}

pub(crate) enum WorkerListener<I, A> {
    #[cfg(target_os = "linux")]
    Local(Accepts<I, A>),
    Shared(Arc<tokio::sync::Mutex<Accepts<I, A>>>),
}

impl<I, A> Listener for WorkerListener<I, A>
where
    I: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    A: Send + 'static,
{
    type Io = I;
    type Addr = A;

    async fn accept(&mut self) -> (I, A) {
        match self {
            #[cfg(target_os = "linux")]
            Self::Local(accepts) => accepts.next().await,
            Self::Shared(accepts) => accepts.lock().await.next().await,
        }
        .expect("a listener's accept stream never ends")
    }

    fn local_addr(&self) -> std::io::Result<A> {
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "this worker accepts from multiple addresses"))
    }
}

/// What each connection on a listener is held to.
#[derive(Clone)]
struct Held {
    /// For [`App::header_timeout`] and [`App::send_timeout`].
    clock: Option<Arc<crate::watch::Clock>>,
    /// For [`App::max_connections`].
    open: Option<Arc<tokio::sync::Semaphore>>,
    /// Each connection keeps its request's deadline for shutdown ([`Drain::each`]).
    bounds: bool,
    http: OwnHttp1,
    #[cfg(test)]
    reference: bool,
    tunnels: bool,
}

/// What each connection served by Corten's own HTTP/1.1 connection is given by its server.
#[derive(Clone, Copy)]
pub(crate) struct OwnHttp1 {
    /// [`App::max_request_head`].
    pub head: usize,
    /// The runtime has a clock ([`crate::h1::has_clock`]).
    pub clock: bool,
    /// Answers that can finish before a flush ([`App::strict_pipelining`]).
    pub ahead: u8,
    /// The connection ends after its first answer, which says so (`Connection: close`) except
    /// where a request body left unread is given up, as on any connection (`Conn::pass`): a
    /// connection taken at shutdown ([`serve_emptied`]), told of the shutdown only at the grace,
    /// so one whose client has not sent its request yet waits for it rather than closing as an
    /// idle one does.
    pub closes: bool,
    /// The server's number, which a connection lends beside its peer ([`Accepted`]). Here, in
    /// what was padding after the flags, and not beside the peer in the connection's task,
    /// where its two bytes took eight (an optimized task read 1,032 bytes for 1,024).
    pub server: Serves,
}

/// When shutdown began, and how long connections may go on from then.
#[derive(Clone, Copy)]
pub(crate) struct Closing {
    pub(crate) began: tokio::time::Instant,
    pub(crate) drain: Drain,
}

/// What a server's connections and accept loops hear its stop on: nothing until shutdown
/// begins, then its [`Closing`]. The channel also holds the server's number
/// ([`crate::task::Holds`]): every connection has a receiver for as long as it can be polled,
/// so while one is left that could lend the number, no other server is given it.
pub(crate) struct Stop {
    closing: Option<Closing>,
    _number: Option<crate::task::Holds>,
}

impl Stop {
    pub(crate) fn channel(server: Serves) -> (tokio::sync::watch::Sender<Stop>, ClosingWatch) {
        tokio::sync::watch::channel(Stop { closing: None, _number: crate::task::hold(server) })
    }

    pub(crate) fn begin(stop: &tokio::sync::watch::Sender<Stop>, closing: Closing) {
        stop.send_modify(|stop| stop.closing = Some(closing));
    }

    pub(crate) fn is_begun(&self) -> bool {
        self.closing.is_some()
    }
}

/// Tests can wait for a particular connection task to enter its graceful drain.
#[cfg(test)]
pub(crate) static DRAIN_WAITERS: std::sync::Mutex<Vec<(tokio::task::Id, tokio::sync::oneshot::Sender<()>)>> =
    std::sync::Mutex::new(Vec::new());

/// Tests can wait for a listener to accept the connection from a particular peer address: one
/// still queued when shutdown begins is served apart, under the drain grace ([`serve_emptied`]).
#[cfg(test)]
pub(crate) static ACCEPT_WAITERS: std::sync::Mutex<Vec<(std::net::SocketAddr, tokio::sync::oneshot::Sender<()>)>> =
    std::sync::Mutex::new(Vec::new());

impl Closing {
    /// When a connection, with its request's deadline where it keeps one, is to close
    /// ([`Bound::drain`]).
    fn until(&self, bound: Option<&Bound>, settled: bool) -> tokio::time::Instant {
        #[cfg(test)]
        if !settled {
            let mut waiting = DRAIN_WAITERS.lock().unwrap();
            if let Some(i) = waiting.iter().position(|(task, _)| Some(*task) == tokio::task::try_id()) {
                let _ = waiting.swap_remove(i).1.send(());
            }
        }
        let drain = bound.map_or(self.drain.most, |bound| bound.drain(self.drain, settled));
        after(self.began, drain)
    }
}

/// The waker a wait for shutdown is polled with, in a connection's task ([`until_stopped`]) or
/// an accept loop's ([`Hearing`]): it notes that the wait was woken and wakes the task, which
/// polls the wait again only then. Whatever a poll of the wait did to be polled again, it did
/// with this waker: left it with the channel, which wakes it when shutdown begins or the server
/// is gone, or woke it itself to be polled again soon (tokio does when the task's budget is
/// spent, and when a task dump polls the task). So the task does not rest on which of those a
/// poll did. It wakes the task it was made for, so a future that may move to another task
/// polls its wait through a [`Hearing`].
struct Heard {
    woken: std::sync::atomic::AtomicBool,
    task: std::task::Waker,
}

impl std::task::Wake for Heard {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.woken.store(true, std::sync::atomic::Ordering::Release);
        self.task.wake_by_ref();
    }
}

impl Heard {
    /// A waker of its own for a wait in the task that `task` wakes, noted as woken so that the
    /// wait is polled at first.
    fn new(task: std::task::Waker) -> Arc<Heard> {
        Arc::new(Heard { woken: std::sync::atomic::AtomicBool::new(true), task })
    }

    /// `wait` polled with this one's waker, where it has fired since the last poll (or at
    /// first); otherwise pending, as the wait was when it was last polled. The waker is made for
    /// the poll: a wait is polled at first and when it was woken, as shutdown begins, and a waker
    /// kept beside this between the two took two words of every connection's task.
    fn poll<F: Future + ?Sized>(self: &Arc<Self>, wait: std::pin::Pin<&mut F>) -> std::task::Poll<F::Output> {
        use std::sync::atomic::Ordering;
        if !self.woken.load(Ordering::Acquire) {
            return std::task::Poll::Pending;
        }
        // Cleared before the poll, so a wake during it or after it is kept.
        self.woken.store(false, Ordering::Release);
        wait.poll(&mut std::task::Context::from_waker(&std::task::Waker::from(self.clone())))
    }
}

#[cfg(test)]
std::thread_local! {
    /// How many times a [`Hearing`] on this thread has polled its wait.
    pub(crate) static HEARD_POLLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A wait for shutdown polled through a [`Heard`] of the task that polls it, for a future the
/// caller may poll in one task and then move to another ([`Server::serve_on`] is one): where
/// the task's waker is not the one the [`Heard`] wakes, the wait is heard anew, polled with a
/// waker that wakes the new task, so a wake left with the channel by the old one is not all it
/// has. Made at the first poll.
struct Hearing(Option<Arc<Heard>>);

impl Hearing {
    /// `wait` polled with a [`Heard`] of the task `cx` wakes ([`Heard::poll`]).
    fn poll<F: Future + ?Sized>(
        &mut self,
        cx: &std::task::Context<'_>,
        wait: std::pin::Pin<&mut F>,
    ) -> std::task::Poll<F::Output> {
        if self.0.as_ref().is_some_and(|heard| !cx.waker().will_wake(&heard.task)) {
            self.0 = None;
        }
        let heard = self.0.get_or_insert_with(|| Heard::new(cx.waker().clone()));
        #[cfg(test)]
        if heard.woken.load(std::sync::atomic::Ordering::Acquire) {
            HEARD_POLLS.with(|polls| polls.set(polls.get() + 1));
        }
        heard.poll(wait)
    }
}

/// `serving` until it ends, beside `stopping` until it ends, as `join` runs them, but with
/// `stopping` polled at first and then only when a waker of its own has fired ([`Hearing`]).
/// Where the listeners are served on the caller's task, every accept wakes that task, and
/// polling the app's wait for shutdown each time (a signal handler's, for
/// [`crate::shutdown_signal`]) cost each connection instructions the wait had no use for.
async fn beside<A: Future<Output = ()>, B: Future>(stopping: A, serving: B) -> B::Output {
    let mut hearing = Hearing(None);
    let (mut stopping, mut serving) = (std::pin::pin!(stopping), std::pin::pin!(serving));
    let (mut stopped, mut served) = (false, None);
    std::future::poll_fn(|cx| {
        if !stopped && hearing.poll(cx, stopping.as_mut()).is_ready() {
            stopped = true;
        }
        if served.is_none() {
            if let std::task::Poll::Ready(out) = serving.as_mut().poll(cx) {
                served = Some(out);
            }
        }
        match served.take() {
            Some(out) if stopped => std::task::Poll::Ready(out),
            out => {
                served = out;
                std::task::Poll::Pending
            }
        }
    })
    .await
}

/// How many connections a worker accepts in a row from a socket others accept from too, before
/// its connection tasks run.
const ACCEPTS_PER_TURN: usize = 8;

/// The same from a socket of its own, where a connection left waiting waits for this worker
/// alone: on limited-conn with 32 workers this halved the p99 latency of eight, at about 1% of
/// the requests (`docs/design.md#choice-per-core`).
const OWN_ACCEPTS_PER_TURN: usize = 64;

/// Accepts connections on `listener` and serves each until `stop` holds a [`Closing`]; then
/// stops accepting, lets each connection finish the request it is in (an idle one closes) until
/// the time it gives that connection, closes those still open then, and returns once all have
/// closed, with how many it closed. Each connection's step `wrap` runs in its own task before
/// HTTP, then `http` (its limits) serves it. With `held.clock`, a connection waits for a
/// request's head (the step included) only as long as it allows, and with `held.open`, a
/// connection is accepted only once one of its permits is free. A worker (`PER_CORE`) accepts at
/// most `turn` in a row before letting its connections run. Each connection hears of shutdown
/// from what `tell` makes of `stop`: `stop` itself, or for [`serve_emptied`] a later one.
async fn serve_listener<const PER_CORE: bool, L, W, F, Io, E, D, S>(
    mut listener: L,
    wrap: Arc<W>,
    service: S,
    held: Held,
    stop: ClosingWatch,
    turn: usize,
    tell: impl Fn(&ClosingWatch) -> ClosingWatch,
) -> usize
where
    L: Listener,
    L::Addr: 'static,
    W: Fn(L::Io) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    S: TransportService,
    Connection<S>: NativeService,
{
    // Each connection holds a sender; the listener is done when every one has dropped. One
    // closed because shutdown's drain ran out sends first, to be counted.
    let (alive, mut closed) = tokio::sync::mpsc::channel::<()>(1);
    // The step with the turns this listener's connections take at it. A plain listener's take
    // none: its connections never look at them (`OwnConnection::spawn`).
    let step = Arc::new(Step { wrap, turns: crate::turns::Turns::new() });
    // One wait for shutdown for the whole loop, on a receiver of its own (`stop` is lent to each
    // connection), polled only at first and when its own waker has fired ([`Hearing`]): a new
    // wait for each connection, as the loop made, registered with the channel and left it again
    // each time, and a poll of it at each accept wake took the channel's lock. It ends when
    // shutdown begins or the server is gone, and is not polled after it has ended: the loop stops
    // there. The channel stores the stop, then wakes its waits one after another, every open
    // connection's among them, so each poll first reads whether one is stored, without the lock: a
    // worker woken before its turn by a freed permit or a new connection accepts nothing more.
    let mut hearing = Hearing(None);
    let mut shutdown = stop.clone();
    let mut stopping = std::pin::pin!(async move {
        let _ = shutdown.wait_for(Stop::is_begun).await;
    });
    macro_rules! stopped {
        () => {
            std::future::poll_fn(|cx| match stop.has_changed() {
                Ok(false) => hearing.poll(cx, stopping.as_mut()),
                _ => std::task::Poll::Ready(()),
            })
        };
    }
    // Only a worker needs a future around both selects to observe every wait. Expand
    // the same admission rules directly in the caller's loop, without that extra poll.
    macro_rules! admit {
        () => {
            'admit: {
                let permit = match &held.open {
                    None => None,
                    Some(open) => tokio::select! {
                        permit = open.clone().acquire_owned() => Some(permit.expect("the semaphore is never closed")),
                        () = stopped!() => break 'admit None,
                    },
                };
                tokio::select! {
                    // `serve` can stop the listening socket as soon as it sends this notification.
                    biased;
                    () = stopped!() => None,
                    accepted = listener.accept() => Some((permit, accepted)),
                }
            }
        };
    }
    let mut accepts = 0;
    loop {
        let next = if PER_CORE {
            // Leave the worker to its connection tasks before taking more ready accepts.
            if accepts == turn {
                tokio::task::yield_now().await;
                accepts = 0;
            }
            let mut next = std::pin::pin!(async { admit!() });
            let accepted = std::future::poll_fn(|cx| {
                let ready = next.as_mut().poll(cx);
                // A wait for a connection permit, accept turn or socket already yields.
                if ready.is_pending() {
                    accepts = 0;
                }
                ready
            })
            .await;
            accepts += 1;
            accepted
        } else {
            admit!()
        };
        let Some((permit, (io, addr))) = next else { break };
        let addr: &dyn std::any::Any = &addr;
        #[cfg(test)]
        if let Some(addr) = addr.downcast_ref::<std::net::SocketAddr>() {
            let mut waiting = ACCEPT_WAITERS.lock().unwrap();
            if let Some(i) = waiting.iter().position(|(peer, _)| peer == addr) {
                let _ = waiting.swap_remove(i).1.send(());
            }
        }
        let peer = match addr.downcast_ref::<std::net::SocketAddr>() {
            Some(addr) => Peer::Ip(addr.ip()),
            #[cfg(unix)]
            None if addr.is::<tokio::net::unix::SocketAddr>() => Peer::Local,
            None => Peer::Unknown,
        };
        let watch = held.clock.as_ref().map(crate::watch::Clock::watch);
        let bound = held.bounds.then(|| Arc::new(Bound::new()));
        let (alive, stop, step) = (alive.clone(), tell(&stop), step.clone());
        #[cfg(test)]
        if held.reference {
            let peer = Accepted { peer, server: held.http.server };
            let connection = Connection { service: service.clone(), peer, watch: watch.clone(), bound: bound.clone() };
            oracle::spawn(step.wrap.clone(), io, connection, held.http, held.tunnels, watch, bound, permit, alive, stop);
            continue;
        }
        let task = OwnConnection { http: held.http, watch, permit, ends: Ends { stop, bound, alive }, tunnels: held.tunnels };
        task.spawn(step, io, service.clone(), peer);
    }
    drop(listener);
    drop(alive);
    let mut cut = 0;
    while closed.recv().await.is_some() {
        cut += 1;
    }
    cut
}

#[cfg(test)]
pub(crate) use oracle::HYPER_CONNECTIONS;

/// Spawns a connection's task, in a box where the box takes less room.
///
/// The runtime moves what it is handed into the task's cell and, as a task nobody joins ends,
/// writes a stage as large over it three times: handed the task, a connection pays for those
/// copies at its task's whole size. Handed a pointer, the cell holds the pointer and a box the
/// task, an allocation more a connection. Which takes less room is the task's size, known when
/// this is compiled for it ([`less_room_boxed`]): a task for which it is the box is boxed, and
/// any other is spawned as it is, so no connection holds more than its task alone took
/// (`docs/design.md#choice-connection-info`).
#[inline(always)] // The task is made where it is moved from, not copied across a call boundary.
pub(crate) fn spawn_task<T: Future<Output = ()> + Send + 'static>(task: T) {
    #[cfg(test)]
    crate::h1::TASK.set(crate::h1::TASK.get().max(size_of::<T>()));
    if const { less_room_boxed(size_of::<T>()) } {
        let task = Box::pin(task);
        #[cfg(test)]
        crate::h1::SPAWNED.set(crate::h1::SPAWNED.get().max(size_of_val(&task)));
        tokio::spawn(task);
    } else {
        #[cfg(test)]
        crate::h1::SPAWNED.set(crate::h1::SPAWNED.get().max(size_of::<T>()));
        tokio::spawn(task);
    }
}

/// Whether a task of `task` bytes takes less room in a box than in the runtime's cell.
///
/// Tokio's cell is aligned to 128 bytes and holds 104 around the future (the header, scheduler,
/// id, stage's tag and trailer of Tokio 1.54 on x86-64 and aarch64, the only targets this says
/// yes for). Boxed, a task has a cell of 128 bytes and a block of its own; not boxed, one cell of
/// its size and those 104, rounded up to 128. An allocator with size classes gives each block
/// its class, so the box saves room only for a task just under a class's edge: one of 992 bytes
/// takes 128 and 1,024 boxed where its cell took 1,280, and one of 2,200 (a TLS stream's) would
/// take 128 and 2,560 where its cell takes 2,560. An allocator that rounds less differs by less
/// either way. A build with `tokio_unstable` keeps where a task was spawned in its cell
/// (`spawned_at`), which can take a boxed task's cell to 256 bytes: a connection's task of 1,024
/// then takes boxed what its cell took, 1,280, never more.
pub(crate) const fn less_room_boxed(task: usize) -> bool {
    const CELL: usize = 128;
    const AROUND: usize = 104;
    cfg!(any(target_arch = "x86_64", target_arch = "aarch64"))
        && CELL + class(task) < class((task + AROUND).next_multiple_of(CELL))
}

/// The block that jemalloc, which the idle readings are taken with, gives a request of `bytes`:
/// a multiple of 16 up to 128 bytes, and from there four classes to each doubling.
const fn class(bytes: usize) -> usize {
    if bytes <= 128 {
        return bytes.next_multiple_of(16);
    }
    bytes.next_multiple_of(1 << ((bytes - 1).ilog2() - 2))
}

/// A listener's step before HTTP with the turns its connections take at it ([`crate::turns`]),
/// in one allocation, so a connection's task holds one pointer to both.
struct Step<W> {
    wrap: Arc<W>,
    turns: crate::turns::Turns,
}

/// The accepted connection's limits and shutdown state.
struct OwnConnection {
    http: OwnHttp1,
    tunnels: bool,
    watch: Option<Arc<crate::watch::Watch>>,
    permit: Option<tokio::sync::OwnedSemaphorePermit>,
    ends: Ends,
}

/// What ends a connection its client has not ended: the server's shutdown (`stop`), the deadline
/// of the request it is answering, which a drain may wait for (`bound`), and where a connection
/// cut at the drain's end is counted (`alive`). One value in the connection's task, which lends
/// it to [`until_done`] as one pointer: lent one by one, they took a pointer each in the task.
struct Ends {
    stop: ClosingWatch,
    bound: Option<Arc<Bound>>,
    alive: tokio::sync::mpsc::Sender<()>,
}

impl OwnConnection {
    // The task belongs to the accepted stream, not the listener. Both accept loops use the
    // same task and poll function; the wrapping step is constructed inside the task.
    //
    // A step that waits takes its turn among the listener's; a plain listener's is ready at once
    // and takes none. Which it is, is known when the step's type is, so each listener's task has
    // one of the two and the connection after the step is the same code for both: a second
    // `spawn` for the turns would make `serve`, and what it awaits, twice for every listener.
    #[inline(always)] // Move the step into the task without copying it across a call boundary.
    fn spawn<W, Raw, F, Io, E, D, S>(self, step: Arc<Step<W>>, io: Raw, service: S, peer: Peer)
    where
        Raw: Send + 'static,
        W: Fn(Raw) -> F + Send + Sync + 'static,
        F: Future<Output = Result<(Io, D), E>> + Send + 'static,
        Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
        D: ConnectionData,
        S: TransportService,
        Connection<S>: NativeService,
    {
        let step = move || async move {
            if crate::turns::taken::<Raw, F>() {
                // Pinned here, so the turns hold a pointer to the step and the task has room
                // for it once.
                let waiting = std::pin::pin!((step.wrap)(io));
                step.turns.stepped(waiting).await.ok()
            } else {
                (step.wrap)(io).await.ok()
            }
        };
        spawn_task(crate::deadline::Keeps::new(self.serve(step, service, peer)));
    }

    /// One connection, from its step (made by `step`: the IO it gives, or `None` when it fails)
    /// to its end, under the listener's clock, cap and shutdown.
    ///
    /// The step is made inside the task and lives in a scope of its own, so the task keeps room
    /// for the step's state (a TLS handshake holds a whole TLS connection) or for the connection
    /// served after it, not for both: a step the task captured would be kept for its whole life.
    fn serve<M, F, Io, D, S>(self, step: M, service: S, peer: Peer) -> impl Future<Output = ()>
    where
        M: FnOnce() -> F + Send + 'static,
        F: Future<Output = Option<(Io, D)>> + Send + 'static,
        Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
        D: ConnectionData,
        S: TransportService,
        Connection<S>: NativeService,
    {
        let OwnConnection { http, watch, permit, mut ends, tunnels } = self;
        // The connection is told that shutdown began by `ending`, and polled again. Made here and
        // captured, it lies with the task's other small values (the peer, `tunnels`); a local of
        // the task's body took eight bytes of its own.
        let ending = std::sync::atomic::AtomicBool::new(false);
        async move {
            use crate::signal::ServerStop;
            use std::task::Poll;
            // The step, until it is done, the clock expires the connection or shutdown begins.
            let (io, data) = {
                let mut step = std::pin::pin!(step());
                let mut stopping = std::pin::pin!(ends.stop.wait_for(Stop::is_begun));
                let stepped = std::future::poll_fn(|cx| {
                    if let Poll::Ready(done) = crate::watch::bounded(watch.as_deref(), step.as_mut(), cx) {
                        return Poll::Ready(done.flatten());
                    }
                    stopping.as_mut().poll(cx).map(|_| None)
                });
                match stepped.await {
                    Some(io) => io,
                    None => return,
                }
            };
            let peer = Accepted { peer, server: http.server };
            let connection = Connection { service, peer, watch: watch.clone(), bound: ends.bound.clone() };
            let send_timeout = watch.as_deref().and_then(crate::watch::Watch::send_timeout);
            let io = crate::watch::Watched { io, watch, _open: permit };
            let conn = std::pin::pin!(crate::h1::serve_with_readiness::<_, _, D::Service<Connection<S>>>(
                io,
                data.service(connection),
                http,
                send_timeout,
                tunnels,
                &ending,
            ));
            // Awaited once, as the step is, so the two share the task's room (`until_done`).
            if let Some((io, read, offer)) = until_done(conn, &mut ends, &ending).await {
                // The work is given this server's stop, which the task heard of on `ends.stop`.
                // A connection taken at shutdown hears of it only at the grace; its work at once.
                // The connection says whether it had heard the stop (`Offered::stopping`); where
                // it had not, the task's receiver has not seen it, which is what the signal
                // reads. The receiver is moved, not emptied through an `Option`, and the task
                // keeps no flag for this: `docs/router-layers.md`, step 1's record, has why.
                let stop = if offer.stopping { ServerStop::Begun } else { ServerStop::Watched(ends.stop) };
                offer.start(io, read, stop);
            }
        }
    }
}

/// `conn` polled until it ends, under the server's shutdown (`ends`): once shutdown begins the
/// connection is told by `ending` and polled again, and it has until the closing's bound to end
/// (a request may give it longer, as in `serve_listener`); then it is cut, and counted.
///
/// The connection's task awaits this once, so the connection, which it lends here, is kept at
/// one await: a future kept across several awaits has room of its own in the task, beside the
/// room of every await, where one kept across a single await shares its room with the step's.
/// An `async` block, not an `async fn`, so the arguments are not moved again into room of their
/// own; and the drain's deadline (`closing`, `by`) is in a scope that ends before the cut is
/// counted, so it is not kept across two awaits either. The wait for shutdown is pinned in a
/// scope that ends when shutdown begins, so the drain's waits share its room.
#[allow(clippy::manual_async_fn)]
fn until_done<'a, C, T>(
    mut conn: std::pin::Pin<&'a mut C>,
    ends: &'a mut Ends,
    ending: &'a std::sync::atomic::AtomicBool,
) -> impl Future<Output = Option<T>> + 'a
where
    C: Future<Output = Option<T>>,
{
    async move {
        let closing = {
            let stopping = std::pin::pin!(ends.stop.wait_for(Stop::is_begun));
            match until_stopped(conn.as_mut(), stopping).await {
                Ok(handed) => return handed,
                Err(closing) => closing,
            }
        };
        ending.store(true, std::sync::atomic::Ordering::Relaxed);
        {
            // The server gone without a shutdown: close now.
            let Some(closing) = closing else {
                return tokio::time::timeout_at(tokio::time::Instant::now(), conn.as_mut()).await.ok().flatten();
            };
            let mut by = closing.until(ends.bound.as_deref(), false);
            loop {
                match tokio::time::timeout_at(by, conn.as_mut()).await {
                    Ok(handed) => return handed,
                    Err(_) => match closing.until(ends.bound.as_deref(), true) {
                        later if later > by => by = later,
                        _ => break,
                    },
                }
            }
        }
        let _ = ends.alive.send(()).await;
        None
    }
}

/// `conn` polled until it ends (`Ok`) or shutdown begins (`Err`, with the closing, or `None` when
/// the server is gone without a shutdown), which `stopping` waits for (a receiver's
/// `wait_for(Stop::is_begun)`, pinned by the caller). The wait has a waker of its own ([`Heard`])
/// and is polled only when that waker has fired, and at first, so a wake of the task for the
/// connection asks only whether it has. The task's waker is taken once, at the first poll: the
/// caller is the task's own future, polled with the same waker for as long as it runs.
///
/// Not an `async fn`: what it is given is all it holds, the two pinned futures and the wait's
/// waker, where an `async fn` kept each argument as it was passed and again as it used it, and
/// its locals beside the closure that borrowed them.
fn until_stopped<'a, C, W, R>(
    mut conn: std::pin::Pin<&'a mut C>,
    mut stopping: std::pin::Pin<&'a mut W>,
) -> impl Future<Output = Result<C::Output, Option<Closing>>> + 'a
where
    C: Future,
    W: Future<Output = Result<R, tokio::sync::watch::error::RecvError>>,
    R: std::ops::Deref<Target = Stop>,
{
    use std::task::Poll;
    let mut heard = None;
    std::future::poll_fn(move |cx| {
        // Made at the first poll, before the connection is polled and whether or not it ends in
        // that poll: made only for a connection that waited, a connection would allocate or not
        // by when its client's bytes came.
        let heard = heard.get_or_insert_with(|| Heard::new(cx.waker().clone()));
        if let Poll::Ready(done) = conn.as_mut().poll(cx) {
            return Poll::Ready(Ok(done));
        }
        // A channel whose sender is gone is an error here, and ends the wait.
        heard.poll(stopping.as_mut()).map(|stop| Err(stop.ok().and_then(|stop| stop.closing)))
    })
}

/// The service with its connection's peer at hand for [`ClientIp`](crate::ClientIp), and its
/// server's number beside it ([`Accepted`]). Not a
/// request extension: `http`'s extensions box each value, and one more cost every request 497
/// instructions whether anything read it or not; this costs 44 (callgrind, keep-alive over TCP).
#[derive(Clone)]
pub(crate) struct Connection<S> {
    service: S,
    peer: Accepted,
    /// For [`App::header_timeout`] and [`App::send_timeout`].
    watch: Option<Arc<crate::watch::Watch>>,
    /// The deadline of the request it is answering, for shutdown ([`Drain::each`]).
    bound: Option<Arc<Bound>>,
}

/// A service of the native HTTP driver, with its readiness policy and on-wire answer.
/// `pub` in name only ([`ConnectionData`] says why).
#[allow(private_bounds, private_interfaces)]
pub trait NativeService:
    tower_service::Service<Request, Response = http::Response<crate::watch::Answered>, Error = Infallible, Future: Send>
    + crate::h1::Readiness<Self>
    + Sized
    + Send
    + 'static
{
}

impl<C> NativeService for C where
    C: tower_service::Service<Request, Response = http::Response<crate::watch::Answered>, Error = Infallible, Future: Send>
        + crate::h1::Readiness<C>
        + Send
        + 'static
{
}

/// Select the metadata wrapper once at connection setup. A step with no data needs none.
///
/// `pub` in name only, as the module is private: the sealed half of [`Serve`] names it in a
/// method whose future is the method's own type, which the compiler holds to the trait's
/// visibility. No app can name or implement it.
#[allow(private_bounds, private_interfaces)]
pub trait ConnectionData: Clone + Send + Sync + 'static {
    type Service<C: NativeService>: NativeService;

    fn service<C: NativeService>(self, connection: C) -> Self::Service<C>;

    #[cfg(test)]
    fn insert(&self, extensions: &mut http::Extensions);
}

impl ConnectionData for () {
    type Service<C: NativeService> = C;

    fn service<C: NativeService>(self, connection: C) -> C {
        connection
    }

    #[cfg(test)]
    fn insert(&self, _: &mut http::Extensions) {}
}

impl<T: Clone + Send + Sync + 'static> ConnectionData for crate::ConnectionInfo<T> {
    type Service<C: NativeService> = Informed<C, T>;

    fn service<C: NativeService>(self, connection: C) -> Self::Service<C> {
        Informed { connection, info: self }
    }

    #[cfg(test)]
    fn insert(&self, extensions: &mut http::Extensions) {
        extensions.insert(self.clone());
    }
}

/// `pub` in name only ([`ConnectionData`] says why).
pub struct Informed<C, T> {
    connection: C,
    info: crate::ConnectionInfo<T>,
}

impl<C: NativeService, T> crate::h1::Readiness<Self> for Informed<C, T> {
    const MAY_WAIT: bool = C::MAY_WAIT;
    type Held = C::Held;

    fn watch(service: &Self) -> Option<&crate::watch::Watch> {
        C::watch(&service.connection)
    }

    fn policy(service: &Self, index: crate::security::PolicyIndex) -> &crate::security::DeferredPolicy {
        C::policy(&service.connection, index)
    }

    fn abandon(service: &mut Self) {
        C::abandon(&mut service.connection);
    }

    fn defers(service: &Self) -> u8 {
        C::defers(&service.connection)
    }

    #[cfg(feature = "agent")]
    fn route_tools(service: &Self) -> bool {
        C::route_tools(&service.connection)
    }
}

impl<C: NativeService, T: Clone + Send + Sync + 'static> tower_service::Service<Request> for Informed<C, T> {
    type Response = C::Response;
    type Error = C::Error;
    type Future = C::Future;

    fn poll_ready(&mut self, cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
        self.connection.poll_ready(cx)
    }

    fn call(&mut self, mut req: Request) -> Self::Future {
        req.extensions_mut().insert(self.info.clone());
        // Read only for a message to an MCP endpoint, a `POST` (`crate::agent::sent`), so no
        // other request carries it, and none to an app that has no route tool and no layer of its own.
        #[cfg(feature = "agent")]
        if *req.method() == http::Method::POST && C::route_tools(&self.connection) {
            req.extensions_mut().insert(crate::client::ForwardInfo::of::<T>());
        }
        self.connection.call(req)
    }
}

impl<S: TransportService> crate::h1::Readiness<Self> for Connection<S> {
    const MAY_WAIT: bool = S::MAY_WAIT;
    type Held = S::Held;

    fn watch(service: &Self) -> Option<&crate::watch::Watch> {
        service.watch.as_deref()
    }

    fn policy(service: &Self, index: crate::security::PolicyIndex) -> &crate::security::DeferredPolicy {
        service.service.policy(index)
    }

    fn abandon(service: &mut Self) {
        service.service.abandon(service.watch.as_deref());
    }

    fn defers(service: &Self) -> u8 {
        service.service.defers()
    }

    #[cfg(feature = "agent")]
    fn route_tools(service: &Self) -> bool {
        service.service.route_tools()
    }
}

type OwnAnswer<F> = crate::watch::Answer<crate::client::WithPeer<F>>;
type AnswerWatch = Option<(Arc<crate::watch::Watch>, u64)>;

impl<S> Connection<S> {
    #[inline(always)]
    fn begin(&self, req: &mut Request) -> (AnswerWatch, bool) {
        // Only the wire reader knows when HTTP/1.1 arrived without a `Host` line.
        crate::security::mark_unnamed(req);
        let watch = self.watch.as_ref().map(|watch| (watch.clone(), watch.busy()));
        // A successful CONNECT ends HTTP; the connection checks the handoff before writing it.
        let connect = req.method() == http::Method::CONNECT;
        if let Some(bound) = &self.bound {
            bound.arrived();
        }
        (watch, connect)
    }

    #[inline(always)]
    fn answer<F>(&self, call: F, watch: AnswerWatch, connect: bool) -> OwnAnswer<F> {
        let inner = crate::client::WithPeer::new(self.peer, self.bound.clone(), call);
        crate::watch::Answer { inner, watch, connect }
    }
}

impl tower_service::Service<Request> for Connection<Router> {
    type Response = http::Response<crate::watch::Answered>;
    type Error = Infallible;
    type Future = OwnAnswer<crate::router::RouterFuture>;

    fn poll_ready(&mut self, _: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn call(&mut self, mut req: Request) -> Self::Future {
        let (watch, connect) = self.begin(&mut req);
        if connect && self.peer.server.alone() {
            return self.answer(refuse_tunnel(&req), watch, connect);
        }
        // A concrete call hands the request to the router in place.
        self.answer(self.service.answer(req), watch, connect)
    }
}

/// The answer of a server given a router alone to a `CONNECT`, which it offers no tunnel: a
/// tower service's ([`crate::security::transport_refusal`]). The connection makes it, before the
/// router or a layer around it has the request: the endpoint's handler ([`App::connect`]) may
/// open its connection to the target before it asks for the tunnel, and what says that none is
/// offered must not be something a layer can take off the request or leave behind on its task.
#[cold]
#[inline(never)]
fn refuse_tunnel(req: &Request) -> crate::router::RouterFuture {
    use crate::response::IntoResponse;
    let status = crate::security::transport_refusal(req).unwrap_or(http::StatusCode::NOT_IMPLEMENTED);
    crate::router::RouterFuture::ready(cache::unshared(status.into_response()))
}

impl<S: HttpService> tower_service::Service<Request> for Connection<Standalone<S>> {
    type Response = http::Response<crate::watch::Answered>;
    type Error = Infallible;
    type Future = OwnAnswer<<Standalone<S> as tower_service::Service<Request>>::Future>;

    fn poll_ready(&mut self, cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
        self.service.poll_ready(cx)
    }

    fn call(&mut self, mut req: Request) -> Self::Future {
        let (watch, connect) = self.begin(&mut req);
        let call = self.service.call(req);
        self.answer(call, watch, connect)
    }
}

/// The paths of Corten's own routes.
#[derive(Clone, Default)]
pub(crate) struct Own {
    exact: Vec<&'static str>,
    prefixes: Vec<String>,
    /// Routes Corten serves with an API's (`Api::companions`), at paths made when it starts.
    companions: Vec<String>,
}

impl Own {
    fn contains(&self, path: &str) -> bool {
        self.exact.contains(&path) || self.under_prefix(path) || self.companions.iter().any(|companion| companion == path)
    }

    /// Under one of Corten's own prefixes (`/corten/`, the assets').
    fn under_prefix(&self, path: &str) -> bool {
        self.prefixes.iter().any(|prefix| path.starts_with(prefix.as_str()))
    }

    /// [`Own::under_prefix`] whatever the case of either.
    fn under_prefix_in_any_case(&self, path: &str) -> bool {
        let starts = |prefix: &String| path.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix));
        self.prefixes.iter().any(starts)
    }
}

/// What a request meets from the area or API it is in, or from the app where it is in none:
/// resolved for each area and API when the router is built and given to each route's entry, so a
/// request reads it from the route it matched.
pub(crate) struct Scope {
    /// Corten's own routes (the assets, the runtime, the health checks): the app's settings, and
    /// no tag on their answers.
    own: bool,
    /// The API it is under.
    mount: Option<Mount>,
    /// The innermost API's or area's around it that sets a deadline, else the app's.
    deadline: Option<Duration>,
    /// Its body limit, the same way.
    body_limit: usize,
    /// The CSP of its pages and what it adds to their shell key: its innermost area's that adds to
    /// the policy, else the app's. An API's answers keep their own CSP and send its referrer policy.
    csp: Arc<Csp>,
    shell: u64,
    /// The lines the stages give its answers that bring none of them ([`Applied::lines`]).
    lines: crate::security::Lines,
    /// What those say of an answer's tag ([`cache::tag`]).
    beside_a_tag: cache::BesideATag,
    /// What those say of buffered coding ([`crate::compress::finish`]).
    #[cfg(feature = "compress-rust")]
    beside_coding: crate::compress::BesideCoding,
    /// Its middleware, after the app's: each area's around it, outermost first, then its API's
    /// (with the APIs' around it).
    middleware: crate::middleware::Stack,
}

impl Scope {
    /// The deadline of its routes, but for one that says `without(deadline)`.
    pub(crate) fn deadline(&self) -> Option<Duration> {
        self.deadline
    }
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
impl Scope {
    /// The offsets of `own` and `beside_a_tag`, for the router's test of a scope's layout.
    pub(crate) const OWN_AND_BESIDE_A_TAG: (usize, usize) =
        (std::mem::offset_of!(Scope, own), std::mem::offset_of!(Scope, beside_a_tag));
    #[cfg(feature = "compress-rust")]
    pub(crate) const BESIDE_CODING: usize = std::mem::offset_of!(Scope, beside_coding);
}

/// Every area's and API's scope and the app's, by path: for a request whose route cannot say
/// which it is in (an unknown URL, whose `404` belongs to the prefix it is under, and a route
/// whose parameter or catch-all can match under another prefix, [`Scopes::of_route`]), and for a
/// WebSocket handshake's API ([`crate::upgrade::Upgrade`]).
pub(crate) struct Scopes {
    own_paths: Own,
    own: Arc<Scope>,
    app: Arc<Scope>,
    /// Each area's and API's, innermost prefix first, so the first whose prefix holds a path is
    /// its own.
    prefixed: Vec<(String, Arc<Scope>)>,
    /// The app's routes as a server behind a relay may find them, where one says `unchecked_origin`.
    as_read: Option<crate::router::AsRead>,
}

impl Scopes {
    /// Each area's and API's settings with those of the areas around it, over `app`'s (the app's
    /// deadline and body limit): the innermost that sets one decides, an API's own (and the APIs'
    /// around it) before an area's.
    fn new(app: (Option<Duration>, usize), own_paths: Own, areas: &[Placed], mounts: Vec<Mount>, policy: &Applied) -> Self {
        let (deadline, body_limit) = app;
        // The areas whose prefix holds `prefix`, its own included, outermost first.
        let around = |prefix: &str| {
            let mut around: Vec<&Placed> = areas.iter().filter(|area| crate::api::under(area.prefix, prefix)).collect();
            around.sort_by_key(|area| area.prefix.len());
            around
        };
        // A scope's lines, with what they say of an answer's tag and of buffered coding: the one
        // place all three are made.
        let scope_lines = |csp: &Csp, page| {
            let lines = policy.lines(csp, page);
            let beside_a_tag = cache::BesideATag::of(&lines);
            #[cfg(feature = "compress-rust")]
            let beside_coding = crate::compress::BesideCoding::of(&lines);
            #[cfg(not(feature = "compress-rust"))]
            let beside_coding = ();
            (crate::security::Lines::from(&lines), beside_a_tag, beside_coding)
        };
        let mut prefixed: Vec<(String, Arc<Scope>)> = Vec::with_capacity(areas.len() + mounts.len());
        for area in areas {
            let around = around(area.prefix);
            let (csp, shell) = policy.csp_for(area.prefix);
            let (lines, beside_a_tag, _beside_coding) = scope_lines(&csp, true);
            let scope = Scope {
                own: false,
                mount: None,
                deadline: around.iter().rev().find_map(|area| area.deadline).unwrap_or(deadline),
                body_limit: around.iter().rev().find_map(|area| area.body_limit).unwrap_or(body_limit),
                lines,
                beside_a_tag,
                #[cfg(feature = "compress-rust")]
                beside_coding: _beside_coding,
                csp,
                shell,
                middleware: around.iter().flat_map(|area| area.middleware.iter().cloned()).collect(),
            };
            prefixed.push((area.prefix.to_string(), Arc::new(scope)));
        }
        // An API meets the middleware of the areas around it before its own, as a nested area would.
        for mut mount in mounts {
            let around = around(&mount.prefix);
            let (csp, shell) = policy.csp_for(&mount.prefix);
            let steps = std::mem::take(&mut mount.middleware);
            let deadline = mount.deadline.or_else(|| around.iter().rev().find_map(|area| area.deadline)).unwrap_or(deadline);
            let body_limit =
                mount.body_limit.or_else(|| around.iter().rev().find_map(|area| area.body_limit)).unwrap_or(body_limit);
            let middleware = around.iter().flat_map(|area| area.middleware.iter()).chain(steps.iter()).cloned().collect();
            let prefix = mount.prefix.clone();
            let (lines, beside_a_tag, _beside_coding) = scope_lines(&csp, false);
            let scope = Scope {
                own: false,
                mount: Some(mount),
                deadline,
                body_limit,
                csp,
                shell,
                lines,
                beside_a_tag,
                #[cfg(feature = "compress-rust")]
                beside_coding: _beside_coding,
                middleware,
            };
            prefixed.push((prefix, Arc::new(scope)));
        }
        prefixed.sort_by_key(|(prefix, _)| std::cmp::Reverse(prefix.len()));
        let app = |own| {
            let csp = policy.csp.clone();
            let (lines, beside_a_tag, _beside_coding) = scope_lines(&csp, true);
            Arc::new(Scope {
                own,
                mount: None,
                deadline,
                body_limit,
                csp,
                shell: 0,
                lines,
                beside_a_tag,
                #[cfg(feature = "compress-rust")]
                beside_coding: _beside_coding,
                middleware: Default::default(),
            })
        };
        Scopes { own_paths, own: app(true), app: app(false), prefixed, as_read: None }
    }

    /// The scope of the requests at `path`: Corten's own, else the innermost area's or API's whose
    /// prefix holds it, else the app's.
    pub(crate) fn at(&self, path: &str) -> &Arc<Scope> {
        if self.own_paths.contains(path) {
            return &self.own;
        }
        self.prefixed_at(path)
    }

    /// Corten's own, and each area's and API's.
    fn prefixes(&self) -> impl Iterator<Item = &str> {
        let own = self.own_paths.prefixes.iter().map(String::as_str);
        own.chain(self.prefixed.iter().map(|(prefix, _)| prefix.as_str()))
    }

    fn prefixed_at(&self, path: &str) -> &Arc<Scope> {
        self.prefixed.iter().find(|(prefix, _)| crate::api::under(prefix, path)).map_or(&self.app, |(_, scope)| scope)
    }

    /// The scope of every request the route at `pattern` (as the router holds it) answers, or none
    /// when its parameter or catch-all can match a path under another prefix, counted segment by
    /// segment (a page's `/{*rest}` beside an area, `/api/{id}` at an inner API's prefix,
    /// `/{a}/{b}` under `/corten/`), whose requests find theirs by path. `/{slug}` matches one
    /// segment, so beside `/corten/` and prefixes of two segments it has its scope.
    fn of_route(&self, pattern: &str) -> Option<&Arc<Scope>> {
        if !pattern.contains('{') {
            return Some(self.at(pattern));
        }
        if self.prefixes().any(|prefix| crate::api::can_match_under(pattern, prefix)) {
            return None;
        }
        // Corten's exact paths are compared as written, so no request a parameter matches is one.
        Some(if self.own_paths.under_prefix(pattern) { &self.own } else { self.prefixed_at(pattern) })
    }

    /// The scope whose stages a route that names `words` at `pattern` (as the router holds it) goes
    /// through: [`Scopes::of_route`]'s, and for a relay (`unchecked_origin`), which may be written to
    /// match paths of other scopes, the one it is declared in.
    fn of_named(&self, pattern: &str, words: crate::stage::Words) -> Option<&Arc<Scope>> {
        if words.has(crate::stage::Words::UNCHECKED_ORIGIN) {
            return Some(self.prefixed_at(pattern));
        }
        self.of_route(pattern)
    }

    /// Whether a relay (`unchecked_origin`) at `pattern` leaves a request at `path` to a `404`: the
    /// decision [`Relays`] makes, for the access log, which names no route for such a request.
    pub(crate) fn yields(&self, pattern: &str, path: &str) -> bool {
        self.instead_of(self.prefixed_at(pattern), pattern, path).is_some()
    }

    /// The scope whose `404` answers a request at `path` in place of the relay of `scope` at `pattern`,
    /// or none for a path the relay passes on: one that finds this relay in every way the server behind
    /// may read it ([`crate::relay::read_again`]). The scope is the one `path` is in as sent, or as read,
    /// where that is another, else `scope` itself.
    fn instead_of<'a>(&'a self, scope: &'a Arc<Scope>, pattern: &str, path: &str) -> Option<&'a Arc<Scope>> {
        let sent = self.at(path);
        if !Arc::ptr_eq(sent, scope) {
            return Some(sent);
        }
        let Some(read) = crate::relay::read_again(path, false) else { return Some(scope) };
        let routes = self.as_read.as_ref().expect("the app has a relay with the word");
        if matches!(read, std::borrow::Cow::Borrowed(_)) && routes.finds_as_the_router(path) {
            debug_assert!(self.looked_up(scope, pattern, path, &read, routes).is_none(), "{path}");
            return None;
        }
        self.looked_up(scope, pattern, path, &read, routes)
    }

    /// [`Scopes::instead_of`] for `path`, in `scope` as sent, whose reading is `read`.
    fn looked_up<'a>(
        &'a self,
        scope: &'a Arc<Scope>,
        pattern: &str,
        path: &str,
        read: &str,
        routes: &crate::router::AsRead,
    ) -> Option<&'a Arc<Scope>> {
        // An unknown URL under a prefix of Corten's own, an area's or an API's is no route's to find.
        let by = if self.own_paths.under_prefix_in_any_case(read) {
            &self.own
        } else {
            self.prefixed
                .iter()
                .find(|(prefix, _)| crate::relay::holds_the_reading(prefix, read))
                .map_or(&self.app, |(_, scope)| scope)
        };
        if !Arc::ptr_eq(by, scope) {
            return Some(by);
        }
        let is_its = routes.finds(pattern, read)
            && (!path.contains("%2F") && !path.contains("%2f")
                || crate::relay::read_again(path, true).is_some_and(|read| routes.finds(pattern, &read)));
        (!is_its).then_some(scope)
    }

    /// The API whose prefix holds `path`, if one does.
    pub(crate) fn mount(&self, path: &str) -> Option<&Mount> {
        self.at(path).mount.as_ref()
    }

    /// Whether the API whose prefix holds `path` answers it in place of the route at `pattern`
    /// (as the router holds it), outside that API: the check [`Layer::secure`] makes for a route
    /// whose scope its path finds. The access log names no route for such a request.
    pub(crate) fn foreign(&self, pattern: &str, path: &str) -> bool {
        self.mount(path).is_some_and(|mount| mount.exposed && !mount.contains(pattern))
    }
}

/// Paths no page is at, however the app's routes match them: Corten's own and the APIs'.
#[derive(Default)]
pub(crate) struct NotPages {
    own: Own,
    apis: Vec<String>,
}

impl NotPages {
    pub(crate) fn contains(&self, path: &str) -> bool {
        self.own.contains(path) || self.apis.iter().any(|prefix| crate::api::under(prefix, path))
    }
}

/// The app's stages for the routes of one scope, given to each of their entries; with none, for
/// a request that finds its scope by its path ([`Scopes::at`]).
struct At<S, const PLANNED: bool> {
    layer: Arc<Layer<S>>,
    scope: Option<Arc<Scope>>,
    wire: Option<crate::security::Deferral>,
    /// The stages its routes go without (`without(..)`): none for a stack that keeps them all,
    /// and for one whose request finds its scope by its path. One future reads them for every
    /// stack of the same steps ([`Steps`]: the app's, or a scope's first middleware, [`First`]),
    /// each where its stage is: a future of its own for stacks that name words was one
    /// more copy of the whole future for every app type, which took the release build of Corten's
    /// own tests past what a hosted runner holds. The byte takes the value from 64 bytes to 72 in
    /// a release build: in the scope's padding instead, it cost each staged request more to read
    /// (`a_stage_value_holds_its_layer_scope_block_and_words`).
    without: crate::stage::Words,
}

/// A scope and answer type with no response reader after the handler. Only the private native service
/// selects this plan. The public router (including any outer service) takes the ordinary path.
#[derive(Clone)]
#[doc(hidden)]
pub struct ReadFields(Arc<CompiledRead>);

struct CompiledRead {
    encoded: Box<[u8]>,
    headers: http::HeaderMap,
}

/// Private output of a matched read. The parsed map stays in an HTTP message throughout.
#[doc(hidden)]
pub struct ReadOutput(Response<ReadFields>);

impl ReadOutput {
    #[inline(never)]
    pub(crate) fn prepare(request: &mut http::HeaderMap, fields: ReadFields) -> Self {
        let mut output = Self(Response::new(fields));
        // The connection decodes its next request in this map. Keep no more room than a staged
        // answer's own map starts with: a larger decoded map goes with the request.
        let headers = output.0.headers_mut();
        std::mem::swap(request, headers);
        if headers.capacity() > crate::response::APP_HEADERS {
            Self::shed(headers);
        } else {
            headers.clear();
        }
        output
    }

    /// Free a decoded map with more room than a staged answer's.
    #[cold]
    fn shed(headers: &mut http::HeaderMap) {
        *headers = http::HeaderMap::new();
    }

    pub(crate) fn finish(self, content: impl Into<crate::body::Content>) -> Response {
        self.0.map(|fields| crate::http::Body::planned_read(content.into(), fields))
    }
}

impl ReadFields {
    /// `code`: the route keeps the compression stage, so an answer of this type may be coded and
    /// varies with `Accept-Encoding`.
    fn new(lines: &crate::security::Lines, content_type: &'static str, code: bool) -> Option<(Self, bool)> {
        let mut fields = http::HeaderMap::new();
        fields.insert(header::CONTENT_TYPE, http::HeaderValue::from_static(content_type));
        for (name, value) in lines.iter() {
            // No framing, preexisting coding, ranges, tags, or non-default cache policy.
            // That also rules out `no-transform` and a transfer coding.
            match name.as_str() {
                "vary"
                | "content-security-policy"
                | "content-security-policy-report-only"
                | "x-content-type-options"
                | "referrer-policy"
                | "x-frame-options"
                | "cross-origin-opener-policy"
                | "strict-transport-security" => (),
                "cache-control" if value == cache::PRIVATE => (),
                _ => return None,
            }
            fields.append(name.clone(), value.clone());
        }
        // The plan derives this from its media type and allowed scope fields once. An
        // eligible answer varies even if its particular offer or size leaves it as identity.
        #[cfg(feature = "compress-rust")]
        let varies = code && crate::compress::varies(content_type, &fields);
        #[cfg(not(feature = "compress-rust"))]
        let varies = {
            let _ = code;
            false
        };
        #[cfg(feature = "compress-rust")]
        if varies {
            crate::compress::vary(&mut fields);
        }
        let mut bytes = Vec::new();
        for (name, value) in &fields {
            bytes.extend_from_slice(name.as_str().as_bytes());
            bytes.extend_from_slice(b": ");
            bytes.extend_from_slice(value.as_bytes());
            bytes.extend_from_slice(b"\r\n");
        }
        Some((Self(Arc::new(CompiledRead { encoded: bytes.into(), headers: fields })), varies))
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.0.encoded
    }

    /// The same fields in a copy of their own ([`PlannedRead::for_worker`]).
    fn for_worker(&self) -> Self {
        Self(Arc::new(CompiledRead { encoded: self.0.encoded.clone(), headers: self.0.headers.clone() }))
    }

    /// Restore the same fields before the ordinary writer handles a changed response.
    #[cold]
    pub(crate) fn materialize(&self, headers: &mut http::HeaderMap) {
        let overrides = std::mem::replace(headers, self.0.headers.clone());
        headers.extend(overrides);
    }
}

/// The coding a planned read answers with: the winner of the stages' one negotiation, which the
/// body's length settles only for a client that ranks gzip and brotli the same.
#[cfg(feature = "compress-rust")]
pub(crate) type ReadOffer = Option<crate::compress::Winner>;
/// Without compression no coding can be chosen; still a value, so no unit is passed around.
#[cfg(not(feature = "compress-rust"))]
pub(crate) type ReadOffer = Option<std::convert::Infallible>;

/// The read plans offered to the methods in one scope, and the JSON and text write plans where
/// the app counts no writes, used only at startup: the planned shapes of the scope's stack
/// (`stack::Stack::staged`, which decides whether it has them).
#[derive(Clone)]
pub(crate) struct ReadPlans {
    #[cfg(feature = "json")]
    json: Arc<PlannedRead>,
    #[cfg(feature = "json")]
    write: Option<Arc<PlannedWrite>>,
    /// The write plan for a buffered text answer, beside `write`: built without the `json`
    /// feature too, since a `String` or `Bytes` reader needs none.
    write_text: Option<Arc<PlannedWrite>>,
    text: Arc<PlannedRead>,
    pub(crate) stages: Arc<dyn crate::router::Stages>,
}

impl ReadPlans {
    pub(crate) fn for_answer(&self, kind: crate::answer::sealed::Read) -> Option<&Arc<PlannedRead>> {
        use crate::answer::sealed::Read;
        match kind {
            Read::Ordinary => None,
            #[cfg(feature = "json")]
            Read::Json => Some(&self.json),
            Read::Text => Some(&self.text),
        }
    }

    /// The write plan for a handler whose answer is `kind`: buffered JSON or text.
    pub(crate) fn for_write(&self, kind: crate::answer::sealed::Read) -> Option<&Arc<PlannedWrite>> {
        match kind {
            #[cfg(feature = "json")]
            crate::answer::sealed::Read::Json => self.write.as_ref(),
            crate::answer::sealed::Read::Text => self.write_text.as_ref(),
            crate::answer::sealed::Read::Ordinary => None,
        }
    }
}

pub(crate) struct PlannedRead {
    fields: ReadFields,
    host: crate::security::HostCheck,
    // Compression eligibility, and a route without the deadline, use bits in the existing one-byte
    // bounds field: the plan and its compiled fields keep their sizes.
    flags: u8,
    scope: Arc<Scope>,
    failure: Arc<dyn Fn(Response, ReadOffer) -> crate::router::Answering + Send + Sync>,
}

impl PlannedRead {
    const BOUNDS: u8 = 1;
    const VARIES: u8 = 2;
    /// The route says `without(deadline)`: the scope's deadline is not its.
    const UNTIMED: u8 = 4;

    /// The scope's deadline, or none for a route that says `without(deadline)`.
    #[inline]
    fn deadline(&self) -> Option<Duration> {
        if self.flags & Self::UNTIMED != 0 {
            None
        } else {
            self.scope.deadline
        }
    }

    /// The plan for answers of `content_type` in `scope`, from what its stack resolved
    /// (`stack::Stack`): the security headers layer's `lines`, the floor's `host` check, the
    /// deadline layer's presence (`timed`) and `bounds` (false without it) and whether the
    /// compression layer may `code` the answer. None where the lines do not compile to the plan's
    /// fixed fields.
    fn new<S: Steps>(
        layer: &Arc<Layer<S>>,
        scope: &Arc<Scope>,
        lines: &crate::security::Lines,
        host: crate::security::HostCheck,
        (timed, bounds): (bool, bool),
        code: bool,
        content_type: &'static str,
    ) -> Option<Arc<Self>> {
        let (fields, varies) = ReadFields::new(lines, content_type, code)?;
        let failure = {
            let (layer, scope) = (layer.clone(), scope.clone());
            Arc::new(move |res, _offer: ReadOffer| {
                let (layer, scope) = (layer.clone(), scope.clone());
                Box::pin(async move {
                    let shape = scope.mount.as_ref().and_then(|mount| mount.errors.as_ref());
                    let mut res = crate::api::json_failure(res, false, shape);
                    layer.policy.headers(&mut res, None, &scope.csp, false);
                    cache::settle_refused(&mut res);
                    #[cfg(feature = "compress-rust")]
                    // A planned failure is Corten's own newly buffered answer, not a
                    // stored or streamed representation. Only the winning coding can be used, and
                    // none on a route without compression, whose failure names no coding either.
                    let res = if code {
                        crate::compress::finish(res, crate::compress::Accepts::only(_offer), None, None, 0)
                    } else {
                        res
                    };
                    res
                }) as crate::router::Answering
            })
        };
        Some(Arc::new(Self {
            fields,
            host,
            flags: (u8::from(bounds) * Self::BOUNDS) | (u8::from(varies) * Self::VARIES) | (u8::from(!timed) * Self::UNTIMED),
            scope: scope.clone(),
            failure,
        }))
    }

    /// The same plan with its own fields, for one per-core worker's copy of the routes
    /// (`Router::for_worker`, through [`WorkerPlans`]): each answer writes a count on the plan
    /// and on its fields.
    fn for_worker(&self) -> Arc<Self> {
        Arc::new(Self {
            fields: self.fields.for_worker(),
            host: self.host.clone(),
            flags: self.flags,
            scope: self.scope.clone(),
            failure: self.failure.clone(),
        })
    }

    /// What a plan makes of a field's name, as [`Self::names`] gives it: one it declines.
    pub(crate) const DECLINES: u8 = 1;
    /// One whose values it reads: `Accept` and `Connection`.
    const ACCEPT: u8 = 2;
    const CONNECTION: u8 = 4;
    /// Set beside the others by Corten's HTTP/1.1 connection, which classes each name of a head
    /// with [`Self::names`] as it reads it ([`crate::h1::names`]).
    pub(crate) const READ: u8 = 16;
    /// What the write plan makes of a name ([`PlannedWrite::accepts_noted`]), beside the read's
    /// classes, which it ignores: one the write declines too, outside both lists, and not a
    /// write's type, framing or `Origin`, which only the read declines.
    pub(crate) const WRITE_DECLINES: u8 = 32;
    /// Set by Corten's connection beside the names' classes for an `Accept-Encoding` line other
    /// than `identity`, as it reads the line: an offer the stages negotiate once before the plan.
    /// A value's mark, not a name's class, so [`Self::names`] never gives it.
    pub(crate) const CODED: u8 = 64;
    /// Set by Corten's connection beside the names' classes for an `Origin` or `Sec-Fetch-Site`
    /// line, as it reads the name: what the write's same-origin check reads. A mark, as
    /// [`Self::CODED`] is, that neither plan's list classes a name by, so [`Self::names`] never
    /// gives it. A write without it has nothing for the check to read, which then admits it.
    pub(crate) const SITED: u8 = 128;

    /// `names`: what the connection found of the request's field names as it read its head, or
    /// 0 for a request it did not read, whose names the plan reads itself.
    #[inline(always)]
    pub(crate) fn accepts(&self, req: &Request, names: u8) -> bool {
        let headers = req.headers();
        // The field names come first: a declined field is the common refusal.
        (if names == 0 {
            headers.len() == 1 || Self::accepts_fields(headers)
        } else {
            // The note is of this request's names: nothing between the head's read and here
            // changes its fields (docs/design.md#choice-fixed-stages, Revisit when).
            debug_assert_eq!(
                names & !(Self::CODED | Self::SITED),
                crate::h1::whole(headers, |headers| headers.keys().fold(Self::READ, |all, name| all | Self::names(name)))
            );
            names & Self::DECLINES == 0 && (names & Self::VALUED == 0 || Self::accepts_valued(headers, names))
        }) && matches!(*req.method(), http::Method::GET | http::Method::HEAD)
            && req.version() == http::Version::HTTP_11
            // The ordinary host check also rejects repeated Host lines.
            && self.host.here_with_line(req)
    }

    const VALUED: u8 = Self::ACCEPT | Self::CONNECTION;

    /// Inlined into the planned method, as is `names`: a call of its own saved more
    /// registers than a declined read's scan of a few names costs.
    #[inline(always)]
    fn accepts_fields(headers: &http::HeaderMap) -> bool {
        // Every name first, so a name outside the list declines before any value is looked up;
        // then the values of the names whose values matter, every line of a repeated name.
        let mut valued = 0;
        for name in headers.keys() {
            let class = Self::names(name);
            if class & Self::DECLINES != 0 {
                return false;
            }
            valued |= class;
        }
        valued & Self::VALUED == 0 || Self::accepts_valued(headers, valued)
    }

    /// The one list of the names a plan admits. An API does not negotiate a page mode or locale,
    /// revalidate a page, or apply the write's Fetch Metadata check here. Only ClientIp reads
    /// X-Forwarded-For, and a URL-only handler cannot take it. The native parser handles
    /// persistence and framing before dispatch; the planned writer honors its close decision.
    /// `Cookie` and `Authorization` are admitted as the write's plan admits them: a URL-only
    /// handler cannot read them, and no stage answers a buffered answer with no `Cache` mark
    /// differently for them, so the plan's fields, which hold no decision about who asks, are the
    /// stages' for every caller and for none.
    /// HeaderName classifies standard names already and lowercases the rest. Any coding offer is
    /// admitted unread: with compression the stages have already negotiated it and the writer
    /// applies its winner, and without it the stages answer every offer as identity too.
    #[inline(always)]
    pub(crate) fn names(name: &http::HeaderName) -> u8 {
        match *name {
            header::HOST
            | header::USER_AGENT
            | header::ACCEPT_LANGUAGE
            | header::CACHE_CONTROL
            | header::PRAGMA
            | header::REFERER
            | header::COOKIE
            | header::AUTHORIZATION
            | header::ACCEPT_ENCODING => 0,
            header::ACCEPT => Self::ACCEPT,
            header::CONNECTION => Self::CONNECTION,
            // A write's own fields, which only a read declines.
            header::CONTENT_TYPE | header::CONTENT_LENGTH | header::TRANSFER_ENCODING | header::ORIGIN => Self::DECLINES,
            // The usual refusals, by the standard name's tag without spelling the name.
            header::IF_NONE_MATCH | header::IF_MODIFIED_SINCE | header::RANGE => Self::DECLINES | Self::WRITE_DECLINES,
            _ if Self::accepts_other(name) => 0,
            _ => Self::DECLINES | Self::WRITE_DECLINES,
        }
    }

    /// The values of the names `valued` marks, in `headers`, or in the lines of a head Corten's
    /// connection left outside its request's map ([`crate::h1::fields`]).
    #[inline(never)]
    fn accepts_valued(headers: &http::HeaderMap, valued: u8) -> bool {
        if let Some(accepts) = crate::h1::fields(|fields| Self::accepts_lines(valued, |name| move || fields.values(name))) {
            return accepts;
        }
        Self::accepts_lines(valued, |name| {
            let lines = headers.get_all(name);
            move || lines.iter().map(http::HeaderValue::as_bytes)
        })
    }

    #[inline(always)]
    fn accepts_lines<'v, L: Fn() -> I, I: Iterator<Item = &'v [u8]>>(
        valued: u8,
        lines: impl Fn(&'static http::HeaderName) -> L,
    ) -> bool {
        (valued & Self::ACCEPT == 0 || Self::accepts_values(&header::ACCEPT, lines(&header::ACCEPT)))
            && (valued & Self::CONNECTION == 0 || Self::accepts_values(&header::CONNECTION, lines(&header::CONNECTION)))
    }

    /// Whether every one of `name`'s lines, whose values `lines` gives, is one the plan admits.
    #[inline(never)]
    fn accepts_values<'v, I: Iterator<Item = &'v [u8]>>(name: &http::HeaderName, lines: impl Fn() -> I) -> bool {
        match *name {
            header::ACCEPT => lines().all(|value| value == b"*/*" || value.eq_ignore_ascii_case(b"application/json")),
            // A lone close token, not a list spread over more than one line.
            _ => lines().all(|value| {
                value == b"keep-alive"
                    || value.eq_ignore_ascii_case(b"keep-alive")
                    || (value.eq_ignore_ascii_case(b"close") && lines().nth(1).is_none())
            }),
        }
    }

    #[inline(always)]
    fn accepts_other(name: &http::HeaderName) -> bool {
        matches!(
            name.as_str().as_bytes(),
            b"priority"
                | b"sec-fetch-dest"
                | b"sec-fetch-mode"
                | b"sec-fetch-site"
                | b"sec-fetch-user"
                | b"sec-ch-ua"
                | b"sec-ch-ua-mobile"
                | b"sec-ch-ua-platform"
                | b"x-forwarded-for"
        )
    }

    /// The planned answer to the request `req` holds. The router's future holds the request, once,
    /// and this one borrows it until the handler's call takes it: a request moved in here would
    /// be held again, beside the router's slot and the one the stages read it from.
    pub(crate) async fn run<F: Future<Output = Response>>(
        &self,
        mut req: Inbound<'_>,
        offer: ReadOffer,
        handler: impl FnOnce(Request, ReadOutput) -> F,
    ) -> Response {
        let deadline = self.deadline();
        if self.flags & Self::BOUNDS != 0 {
            crate::client::answering(deadline);
        }
        // No reader gets a signal and the answer cannot stream; nobody can observe one.
        // The same deadline still polls the handler, which is dropped on cancellation.
        // A URL-only reader needs none of the admitted fields. Give their storage, up to a staged
        // answer's room, back to the connection in the reply instead of allocating another map.
        let output = ReadOutput::prepare(req.get().headers_mut(), self.fields.clone());
        // Its URL readers read the route the router matched, never the request's URI.
        let target = page::RequestTarget::taken(req.get());
        let res =
            page::run(req, |req| page::within(move || handler(req.take(), output), deadline), deadline, None, &target).await;
        if res.status() != http::StatusCode::OK {
            return (self.failure)(res, offer).await;
        }
        #[cfg(feature = "compress-rust")]
        let res = match offer {
            Some(winner) if self.flags & Self::VARIES != 0 => encode_planned(res, winner),
            _ => res,
        };
        debug_assert!(matches!(res.body().framing(), crate::body::Framing::Planned(_)));
        res
    }
}

/// A `POST` whose arguments are URL readers and one of Corten's whole-body readers (`Json<T>`,
/// `String`, `Bytes`), answered with buffered JSON or text: the planned read's fixed fields,
/// deadline and failures for that answer, admitted only past
/// the host check and the same-origin check the stages make for every write. A request the host
/// check refuses, or with a field off the list, takes the stages, which answer it as before. One
/// the same-origin check refuses gets the stages' own refusal ([`PlannedWrite::refuse`]); the
/// handler never runs for either.
pub(crate) struct PlannedWrite {
    read: Arc<PlannedRead>,
    /// The other origins `Policy::allow_origin` lets write, as the stages compare them.
    allowed: Box<[String]>,
    /// The app is served over HTTPS only (`Policy::hsts`).
    hsts: bool,
}

#[cfg(test)]
std::thread_local! {
    /// Requests the write plan took, failures included: none for a write the stages refuse.
    pub(crate) static PLANNED_WRITE_RUNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Writes the plan answered with the same-origin check's refusal.
    pub(crate) static PLANNED_REFUSALS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// One per-core worker's copies of the plans its routes bind (`Router::for_worker`), each made
/// once: the routes of a scope share their scope's plans, and a worker's copies of them share
/// that worker's copy of each, so a copy of the routes holds one copy of each plan, not one for
/// each route. Keyed by the address of the plan copied, which the app's routes hold while the
/// copy is made.
#[derive(Default)]
pub(crate) struct WorkerPlans {
    reads: std::collections::HashMap<*const PlannedRead, Arc<PlannedRead>>,
    writes: std::collections::HashMap<*const PlannedWrite, Arc<PlannedWrite>>,
}

impl WorkerPlans {
    /// This worker's copy of `plan`.
    pub(crate) fn read(&mut self, plan: &Arc<PlannedRead>) -> Arc<PlannedRead> {
        self.reads.entry(Arc::as_ptr(plan)).or_insert_with(|| plan.for_worker()).clone()
    }

    /// This worker's copy of `plan`, whose read plan is this worker's copy of its own.
    pub(crate) fn write(&mut self, plan: &Arc<PlannedWrite>) -> Arc<PlannedWrite> {
        if let Some(copy) = self.writes.get(&Arc::as_ptr(plan)) {
            return copy.clone();
        }
        let copy = Arc::new(PlannedWrite { read: self.read(&plan.read), allowed: plan.allowed.clone(), hsts: plan.hsts });
        self.writes.insert(Arc::as_ptr(plan), copy.clone());
        copy
    }
}

impl PlannedWrite {
    /// Whether the plan answers `req`, and how: `None` for the stages, `Some(true)` to run the
    /// handler, `Some(false)` for the same-origin check's refusal.
    /// `names` is what Corten's connection noted of the request's field names as it read the head
    /// ([`crate::h1::names`]), whose fields the router has already checked with
    /// [`Self::accepts_noted`] before it took the plan (`Endpoint::plans`), or 0 for a request
    /// that connection did not read, whose fields are read here.
    #[inline(always)]
    pub(crate) fn admits(&self, req: &Request, names: u8) -> Option<bool> {
        let headers = req.headers();
        // The note is of this request's names: nothing between the head's read and here changes
        // its fields (docs/design.md#choice-fixed-stages, Revisit when).
        debug_assert!(
            names == 0
                || names & !(PlannedRead::CODED | PlannedRead::SITED)
                    == crate::h1::whole(headers, |headers| {
                        headers.keys().fold(PlannedRead::READ, |all, name| all | PlannedRead::names(name))
                    })
        );
        let planned = *req.method() == http::Method::POST
            && req.version() == http::Version::HTTP_11
            && (names != 0 || Self::accepts_fields(headers))
            // The ordinary host check also rejects repeated Host lines.
            && self.read.host.here_with_line(req);
        // The stages' same-origin check (`Applied::refuse`), with the same origins, after the
        // host check and before any of the app's code runs. A write whose head Corten's
        // connection read without an `Origin` or `Sec-Fetch-Site` line gives it nothing to read:
        // it admits the write, so neither is looked up.
        planned.then(|| {
            let unsited = names != 0 && names & PlannedRead::SITED == 0;
            debug_assert!(
                !unsited
                    || crate::h1::whole(headers, |headers| crate::security::write_allowed(
                        &self.allowed,
                        self.hsts,
                        req.uri(),
                        headers
                    ))
            );
            unsited || self.sited(req)
        })
    }

    /// The same-origin check of a write whose head has an `Origin` or `Sec-Fetch-Site` line: of
    /// the lines Corten's connection left outside its map (`crate::h1::fields`), or of its map.
    #[inline(never)]
    fn sited(&self, req: &Request) -> bool {
        static SITE: http::HeaderName = http::HeaderName::from_static("sec-fetch-site");
        let allowed = crate::h1::fields(|fields| {
            let lines = [fields.first(&header::ORIGIN), fields.first(&SITE), fields.first(&header::HOST)];
            crate::security::write_allowed_lines(&self.allowed, self.hsts, req.uri(), lines)
        })
        .unwrap_or_else(|| crate::security::write_allowed(&self.allowed, self.hsts, req.uri(), req.headers()));
        // The lines give the answer the map they would make gives.
        debug_assert_eq!(
            allowed,
            crate::h1::whole(req.headers(), |headers| crate::security::write_allowed(
                &self.allowed,
                self.hsts,
                req.uri(),
                headers
            ))
        );
        allowed
    }

    /// The answer to a write the same-origin check refused: the stages' for an API with no CORS
    /// origins, or a route that goes without them (`Layer::secure`), the 403 as the API shapes its
    /// failures, with the policy's headers and settled private. The request and its unread body
    /// are dropped there too.
    pub(crate) fn refuse(&self, req: Request, offer: ReadOffer) -> crate::router::Answering {
        drop(req);
        #[cfg(test)]
        PLANNED_REFUSALS.set(PLANNED_REFUSALS.get() + 1);
        let read = &*self.read;
        if read.flags & PlannedRead::BOUNDS != 0 {
            crate::client::answering(read.deadline());
        }
        (read.failure)(crate::security::cross_site_refusal(), offer)
    }

    /// The read's closed list, with the credentials a browser or a client sends, and the fields
    /// a write brings: its type and framing, which the native parser has already checked and the
    /// body reader reads (`Json<T>` the type, `String` and `Bytes` neither), and `Origin`, which
    /// the same-origin check reads.
    /// Neither `Params` nor the body readers (`Json<T>`, `String`, `Bytes`) can read `Cookie` or
    /// `Authorization`, and no stage before or after this handler shape answers differently for them:
    /// with no CORS origins, or on a route that goes without them, the same-origin check does not
    /// read them, a buffered `Json<T>` or text answer carries no `Cache` mark, so
    /// the credentials never reach its `Cache-Control` or `Vary`, and the notice, the visitor's
    /// zone and the caller are read only by readers this shape cannot take. `Expect`, `Upgrade`
    /// and every name off the list take the stages.
    #[inline(always)]
    pub(crate) fn accepts_fields(headers: &http::HeaderMap) -> bool {
        let mut valued = 0;
        for name in headers.keys() {
            match *name {
                header::HOST
                | header::CONTENT_TYPE
                | header::CONTENT_LENGTH
                | header::TRANSFER_ENCODING
                | header::ORIGIN
                | header::USER_AGENT
                | header::ACCEPT_LANGUAGE
                | header::CACHE_CONTROL
                | header::PRAGMA
                | header::REFERER
                | header::COOKIE
                | header::AUTHORIZATION => {}
                // The stages negotiate every coding offer once before the plan and pass its
                // winner to the planned writer.
                header::ACCEPT_ENCODING => {}
                header::ACCEPT => valued |= PlannedRead::ACCEPT,
                header::CONNECTION => valued |= PlannedRead::CONNECTION,
                _ if PlannedRead::accepts_other(name) => {}
                _ => return false,
            }
        }
        valued == 0 || PlannedRead::accepts_valued(headers, valued)
    }

    /// [`Self::accepts_fields`] from what Corten's connection noted as it read the head (`names`,
    /// not 0, [`PlannedRead::names`] and [`PlannedRead::CODED`]), so a declined write takes the
    /// stages before the plan is asked, without reading a name: only the values of `Accept` and
    /// `Connection` are read, when the request has them.
    #[inline(always)]
    pub(crate) fn accepts_noted(headers: &http::HeaderMap, names: u8) -> bool {
        names & PlannedRead::WRITE_DECLINES == 0
            && (names & PlannedRead::VALUED == 0 || PlannedRead::accepts_valued(headers, names & PlannedRead::VALUED))
    }

    /// The planned answer to the request `req` holds, borrowed as [`PlannedRead::run`] borrows it.
    pub(crate) async fn run<F: Future<Output = Response>>(
        &self,
        mut req: Inbound<'_>,
        offer: ReadOffer,
        handler: impl FnOnce(Request, ReadFields, usize) -> F,
    ) -> Response {
        #[cfg(test)]
        PLANNED_WRITE_RUNS.set(PLANNED_WRITE_RUNS.get() + 1);
        let read = &*self.read;
        let deadline = read.deadline();
        if read.flags & PlannedRead::BOUNDS != 0 {
            crate::client::answering(deadline);
        }
        // No reader gets a signal: the URL readers take none, and the body reader is given the
        // scope's limit, the one the stages put on the signal. The same deadline polls the
        // handler and its read of the body, so a body that stops arriving is the stages' 408 and
        // one read past its limit their 413; the handler is dropped on cancellation.
        let (fields, limit) = (read.fields.clone(), read.scope.body_limit);
        let target = page::RequestTarget::of(req.get());
        let res =
            page::run(req, |req| page::within(move || handler(req.take(), fields, limit), deadline), deadline, None, &target)
                .await;
        if res.status() != http::StatusCode::OK {
            return (read.failure)(res, offer).await;
        }
        #[cfg(feature = "compress-rust")]
        let res = match offer {
            Some(winner) if read.flags & PlannedRead::VARIES != 0 => encode_planned(res, winner),
            _ => res,
        };
        debug_assert!(matches!(res.body().framing(), crate::body::Framing::Planned(_)));
        res
    }
}

// After the deadline and panic catch, but before HEAD drops the body. The recycled
// request map already has room for its two fields: keep the coding there, not in the body box.
// The length is read before `held_mut`, which makes a handler's vector `Bytes`: an answer too
// short to encode keeps its vector for the connection to copy behind its head.
#[cfg(feature = "compress-rust")]
fn encode_planned(mut res: Response, winner: crate::compress::Winner) -> Response {
    let len = http_body::Body::size_hint(res.body()).exact();
    if !len.is_some_and(crate::compress::buffered_size) {
        return res;
    }
    if let Some(bytes) = res.body_mut().held_mut() {
        let coding = winner.coding(bytes.len());
        *bytes = crate::compress::encode_now(coding, bytes);
        res.headers_mut().insert(header::CONTENT_ENCODING, coding.header());
    }
    res
}

/// A handle to the request held once in the future that answers it: the stage future, or the
/// router's boxed future for a planned read or write, made with [`Inbound::new`]. Each stage, or
/// the plan, moves the handle on, and dispatch or the handler's call consumes it, so neither can
/// read the request after handing it off.
pub(crate) struct Inbound<'a>(&'a mut Option<Request>);

impl<'a> Inbound<'a> {
    /// The request `held` holds, in the router's boxed future for a planned answer, which holds
    /// it once while the plan borrows it ([`PlannedRead::run`], [`PlannedWrite::run`]).
    pub(crate) fn new(held: &'a mut Option<Request>) -> Self {
        Self(held)
    }

    pub(crate) fn get(&mut self) -> &mut Request {
        self.0.as_mut().expect("the stages have not dispatched the request yet")
    }

    pub(crate) fn take(self) -> Request {
        self.0.take().expect("the stages have not dispatched the request yet")
    }

    /// An early answer drops the undispatched request before compression finishes the response.
    fn discard(self) {
        *self.0 = None;
    }
}

// Check the private type in-crate. A second matching marker makes inference ambiguous if
// Inbound ever implements Copy or Clone, either of which would allow reads after hand-off.
#[cfg(test)]
const _: fn() = || {
    trait UniqueIfMoveOnly<Marker> {
        fn check() {}
    }
    impl<T> UniqueIfMoveOnly<()> for T {}
    impl<T: Copy> UniqueIfMoveOnly<u8> for T {}
    impl<T: Clone> UniqueIfMoveOnly<u16> for T {}
    <Inbound<'_> as UniqueIfMoveOnly<_>>::check();
};

/// The coding offer a stage future holds, by its stages' kind. The planned stages read a
/// multi-field request's offer once, before the plan: an admitted read is answered with its
/// winning coding, and a declined one hands the same reading to the stage future. The ordinary
/// stages hold nothing, so their future keeps its size, and negotiate inside it.
struct Offer<const PLANNED: bool>;

trait Offered {
    type Held: Copy + Send + 'static;
    /// The offer, read before the plan.
    fn read(req: &Request) -> Self::Held;
    /// No offer, for a route that says `without(compression)`, which reads none.
    fn none() -> Self::Held;
    /// The coding the planned writer applies, decided only once the plan admits the read.
    fn planned(held: Self::Held) -> ReadOffer;
    /// The offer the ordinary stages answer with.
    #[cfg(feature = "compress-rust")]
    fn coding(held: Self::Held, req: &Request) -> crate::compress::Accepts;
    /// The offer as a declined plan hands it on to the ordinary stages.
    fn negotiated(held: Self::Held) -> crate::router::Negotiated;
    /// The offer the ordinary stages were handed, `None` where none was read.
    #[cfg(feature = "compress-rust")]
    fn held(negotiated: crate::router::Negotiated) -> Self::Held;
}

impl Offered for Offer<false> {
    type Held = ();
    #[inline(always)]
    fn read(_: &Request) {}
    #[inline(always)]
    fn none() {}
    #[inline(always)]
    fn planned((): ()) -> ReadOffer {
        ReadOffer::default()
    }
    #[cfg(feature = "compress-rust")]
    #[inline(always)]
    fn coding((): (), req: &Request) -> crate::compress::Accepts {
        staged_offer(req)
    }
    #[inline(always)]
    fn negotiated((): ()) -> crate::router::Negotiated {
        Default::default()
    }
    #[cfg(feature = "compress-rust")]
    #[inline(always)]
    fn held(_: crate::router::Negotiated) {}
}

/// The coding offer the stages answer with, where no plan read it: none from a head of its `Host`
/// alone, which is not looked up ([`cache::host_alone`]).
#[cfg(feature = "compress-rust")]
#[inline(always)]
fn staged_offer(req: &Request) -> crate::compress::Accepts {
    if cache::host_alone(req.headers()) {
        crate::compress::Accepts::default()
    } else {
        crate::compress::negotiate(req.headers())
    }
}

#[cfg(all(test, feature = "compress-rust"))]
std::thread_local! {
    /// Coding offers the planned stages read before their plan (`Offer::<true>::read`).
    pub(crate) static OFFERS_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(feature = "compress-rust")]
impl Offered for Offer<true> {
    type Held = Option<crate::compress::Accepts>;
    #[inline(always)]
    fn read(req: &Request) -> Self::Held {
        #[cfg(test)]
        OFFERS_READ.set(OFFERS_READ.get() + 1);
        // The lines of a head the connection left outside the map, where it did.
        if let Some(held) = crate::h1::fields(|fields| {
            (fields.len() != 1).then(|| crate::compress::negotiate_lines(fields.values(&header::ACCEPT_ENCODING)))
        }) {
            return held;
        }
        (req.headers().len() != 1).then(|| crate::compress::negotiate(req.headers()))
    }
    #[inline(always)]
    fn none() -> Self::Held {
        None
    }
    #[inline(always)]
    fn planned(held: Self::Held) -> ReadOffer {
        held.and_then(crate::compress::Accepts::winner)
    }
    #[inline(always)]
    fn coding(held: Self::Held, req: &Request) -> crate::compress::Accepts {
        held.unwrap_or_else(|| staged_offer(req))
    }
    #[inline(always)]
    fn negotiated(held: Self::Held) -> crate::router::Negotiated {
        held
    }
    #[inline(always)]
    fn held(negotiated: crate::router::Negotiated) -> Self::Held {
        negotiated
    }
}

/// Without compression there is no offer to read.
#[cfg(not(feature = "compress-rust"))]
impl Offered for Offer<true> {
    type Held = ();
    #[inline(always)]
    fn read(_: &Request) {}
    #[inline(always)]
    fn none() {}
    #[inline(always)]
    fn planned((): ()) -> ReadOffer {
        None
    }
    #[inline(always)]
    fn negotiated((): ()) {}
}

/// The stages around each staged route, as the router runs them: one boxed future per request,
/// beside the handler's own. Not axum's `from_fn`, which boxes the rest of the stack again for
/// every request (`Next`) on top of the future.
impl<S: Steps, const PLANNED: bool> crate::router::Stages for At<S, PLANNED>
where
    Offer<PLANNED>: Offered,
{
    // Another field may offer a coding. Read it once for a route with a plan: an admitted read is
    // answered with the winning coding. A name outside the plan's list that the connection found
    // as it read the head declines the read before the plan reads a field, whatever coding it
    // offers. A declined read takes the stages with its route, whose ordinary handler answers.
    #[inline]
    fn planned<'r>(
        &self,
        req: &Request,
        route: &'r Route,
    ) -> Result<(&'r crate::router::ReadWriter, ReadOffer), (&'r Route, crate::router::Negotiated)> {
        if !PLANNED {
            return Err((route, crate::router::UNREAD));
        }
        // A route that says `without(compression)` reads no offer here and codes no answer (outside
        // an API `Layer::secure` still reads it for the page's tag). Nor is one read that Corten's
        // connection found no coding in as it read the head (`PlannedRead::CODED`, set for every
        // `Accept-Encoding` line but `identity`): its answer is identity whatever the stages
        // negotiate, and a declined plan leaves the offer to them unread.
        let names = crate::h1::names();
        let uncoded = self.without.has(crate::stage::Words::COMPRESSION) || (names != 0 && names & PlannedRead::CODED == 0);
        let offered = if uncoded { <Offer<PLANNED> as Offered>::none() } else { <Offer<PLANNED> as Offered>::read(req) };
        match route.planned(req, names) {
            Ok(answer) => Ok((answer, <Offer<PLANNED> as Offered>::planned(offered))),
            Err(ordinary) => Err((ordinary.unwrap_or(route), <Offer<PLANNED> as Offered>::negotiated(offered))),
        }
    }

    #[inline]
    fn run(self: Arc<Self>, req: Request, route: &Route) -> crate::router::Answering {
        // No offer read yet: the stages negotiate it as they answer.
        self.run_offered(req, route, crate::router::UNREAD)
    }

    fn run_offered(self: Arc<Self>, req: Request, route: &Route, offered: crate::router::Negotiated) -> crate::router::Answering {
        // A declined plan's offer, read once for the plan and the ordinary stages both.
        #[cfg(feature = "compress-rust")]
        let offered = <Offer<PLANNED> as Offered>::held(offered);
        #[cfg(not(feature = "compress-rust"))]
        let () = offered;
        let route = route.clone();
        // Capture the slot directly instead of moving a captured request into it. The future is
        // built here, not in a helper: passing the request to one copied it once more.
        let mut held = Some(req);
        Box::pin(async move {
            // `without(compression)` is read through `self`, which the future holds anyway, where it
            // is used: a copy in a local held across the await would be a field of its own.
            let mut pending = Inbound(&mut held);
            #[cfg(feature = "compress-rust")]
            let coding = if self.without.has(crate::stage::Words::COMPRESSION) {
                crate::compress::Accepts::only(None)
            } else {
                <Offer<PLANNED> as Offered>::coding(offered, pending.get())
            };
            #[cfg(feature = "compress-rust")]
            let accepts_coding = coding.any();
            #[cfg(not(feature = "compress-rust"))]
            let accepts_coding =
                !self.without.has(crate::stage::Words::COMPRESSION) && cache::accepts_a_coding(pending.get().headers());
            let Secured {
                answer,
                asset,
                #[cfg(feature = "compress-rust")]
                given,
                #[cfg(feature = "compress-rust")]
                tagged,
            } = self
                .layer
                .secure::<PLANNED>(pending, route, accepts_coding, self.scope.as_deref(), self.wire.as_ref(), self.without)
                .await;
            #[cfg(feature = "compress-rust")]
            let last = |res| {
                if self.without.has(crate::stage::Words::COMPRESSION) && asset.is_none() {
                    res
                } else {
                    // Only an answer Corten tagged is held to be sent again.
                    let repeats = if tagged { self.layer.shared.repeated } else { 0 };
                    crate::compress::finish(res, coding, asset, given, repeats)
                }
            };
            #[cfg(not(feature = "compress-rust"))]
            let last = |mut res| {
                if let Some(pending) = asset {
                    crate::assets::finish_match(&pending, &mut res, false);
                }
                res
            };
            answer.through(last)
        })
    }
}

/// The stages of a route that says `without(same_origin)`: any site can have the visitor's browser
/// post to it, so its post runs without what a browser sends to say whose it is, `Cookie` and
/// `Authorization`, whichever site it came from. They go before anything of the app's sees the
/// request, so a middleware and what it provides, a layout's reads, the error page and an
/// extractor of the app's own find no one, as the handler's arguments are held to
/// ([`crate::stage::WithoutSameOrigin`]). Apart from [`At`], which every other route runs as it
/// is: chosen when the router is built, for the routes that name the word alone.
struct FromAnySite<S>(Arc<At<S, false>>);

impl<S: Steps> crate::router::Stages for FromAnySite<S> {
    fn run(self: Arc<Self>, mut req: Request, route: &Route) -> crate::router::Answering {
        // Another method's request at the path (its `405`) meets the check, and is anyone's.
        if *req.method() == http::Method::POST {
            for name in [header::COOKIE, header::AUTHORIZATION] {
                req.headers_mut().remove(name);
            }
        }
        self.0.clone().run(req, route)
    }
}

/// A route that says `unchecked_origin`, its stages in front of its handler: the server behind it
/// makes the same-origin check, so the request goes on to the handler as it was sent, whichever site
/// sent it. It answers the paths that find it and no other route or scope, as sent and as that server
/// may read them, so what stands before the app's other routes is never gone around by way of it; any
/// other path is an unknown URL there, with the ordinary stages. What a write says of who is asking is
/// out of the app's sight until the handler has it ([`crate::relay::Held`]), as on [`FromAnySite`]'s
/// routes. An endpoint, not stages the router runs ([`crate::router::Staged`]).
struct Relays<S: Steps> {
    layer: Arc<Layer<S>>,
    scope: Arc<Scope>,
    pattern: Arc<str>,
    /// The route as written, where text follows a parameter: a path without the text is not its.
    written: Option<&'static str>,
    stages: Arc<dyn crate::router::Stages>,
    unknown: Unknown,
    not_found: Route,
    route: Route,
}

/// Each scope with its stages for a route that names no word: made once, so a path that a relay
/// leaves to a `404` counts one set of stages, as an unknown URL does.
type Unknown = Arc<[(Arc<Scope>, Arc<dyn crate::router::Stages>)]>;

impl<S: Steps> crate::router::Endpoint for Relays<S> {
    fn call(&self, mut req: Request) -> crate::router::Answering {
        let (scopes, path) = (&self.layer.scopes, req.uri().path());
        let part = self.written.is_some_and(|written| !crate::route::routes_path(written, path));
        let other = if part { Some(scopes.at(path)) } else { scopes.instead_of(&self.scope, &self.pattern, path) };
        if let Some(scope) = other {
            req.extensions_mut().remove::<crate::router::MatchedPath>();
            let (_, stages) = self.unknown.iter().find(|(each, _)| Arc::ptr_eq(each, scope)).expect("every scope has its stages");
            return stages.clone().run(req, &self.not_found);
        }
        crate::relay::Held::take(&mut req);
        self.stages.clone().run(req, &self.route)
    }
}

/// `table`'s routes, each through `layer` with the scope its route is in; an unknown URL and a
/// route whose requests may be in another scope, with the one the request's path is in. `base` is
/// what the lanes' stacks started from too, and `policies` holds the block the lanes in `table`
/// took already; the scopes' are added to it.
fn staged<S: Steps>(
    table: Table,
    connect: Option<Route>,
    layer: Layer<S>,
    base: stack::Base,
    mut policies: crate::security::WirePolicies,
) -> Router {
    let layer = Arc::new(layer);
    // One stack for each scope, which all its routes share: every layer, with what the scope
    // sets. A declined planned read and the ordinary stages share the same scope index. Then one
    // for each scope and set of words a route in it names (`without(..)`), which the routes that
    // name the same words there share.
    let scopes = &layer.scopes;
    use crate::{router::Staged, stage::Words};
    let mut stacks: Vec<(&Arc<Scope>, Words)> = [&scopes.own, &scopes.app]
        .into_iter()
        .chain(scopes.prefixed.iter().map(|(_, scope)| scope))
        .map(|scope| (scope, Words::NONE))
        .collect();
    for (path, words) in table.named() {
        // `App::router` refused a route that names words and may answer in another scope.
        let scope = scopes.of_named(path, words).expect("a route that says without(..) has its scope");
        if !stacks.iter().any(|(each, named)| Arc::ptr_eq(each, scope) && *named == words) {
            stacks.push((scope, words));
        }
    }
    let each: Vec<_> = stacks
        .into_iter()
        .map(|(scope, words)| {
            // Middleware may read what the deadline guards (the request's signal, a timer of its
            // own), and no word removes it: a route without the deadline is in a scope with none.
            let steps = S::names(&layer.steps.scope(scope));
            let routes = || -> String {
                let routes: Vec<&str> = table.named().filter(|(path, named)| *named == words && scopes.of_named(path, words).is_some_and(|of| Arc::ptr_eq(of, scope))).map(|(path, _)| path).collect();
                routes.join(", ")
            };
            // Without the API's allowed origins is a word only where the API names one: elsewhere it
            // takes nothing away, and the route would say what it does not do.
            if words.has(Words::ALLOWED_ORIGINS) && scope.mount.as_ref().is_some_and(|mount| mount.origins().is_none()) {
                panic!("corten: the route {:?} says without(allowed_origins) in an API that allows no other origin; it has none to go without, so remove the word", routes());
            }
            if words.has(Words::DEADLINE) && !steps.is_empty() {
                let routes = routes();
                panic!("corten: the route {:?} says without(deadline), and its requests go through middleware ({}), which runs under the deadline; keep the deadline, or say unstaged to go without the middleware too", routes, steps.join(", "));
            }
            let (stages, plan) = stack::Stack::of(&base, &layer, scope, &mut policies, words).staged();
            (scope, words, stages, plan)
        })
        .collect();
    // The tunnel endpoint has no path. Fix its scope at registration, not for every empty path:
    // the app's, whose stack it shares.
    let connect = connect.map(|route| {
        let (_, _, stages, _) = each
            .iter()
            .find(|(scope, words, _, _)| Arc::ptr_eq(scope, &scopes.app) && words.is_empty())
            .expect("the app's scope has its stack");
        (route, stages.clone() as Arc<dyn crate::router::Stages>)
    });
    // A request whose route does not say its scope finds it, and so its stack, by its path.
    let by_path = Arc::new(At::<S, false> { layer: layer.clone(), scope: None, wire: None, without: crate::stage::Words::NONE });
    // What answers a path that a relay leaves to a scope's `404`: that scope's own, with every stage.
    let ordinary = each.iter().filter(|(_, words, _, _)| words.is_empty());
    let unknown: Unknown = ordinary.map(|(scope, _, stages, _)| ((*scope).clone(), stages.clone())).collect();
    Router::new(table, connect, Some(by_path), policies, |path, words| {
        let scope = scopes.of_named(path, words)?;
        let (_, _, stages, plan) = each
            .iter()
            .find(|(each, named, _, _)| Arc::ptr_eq(each, scope) && *named == words)
            .expect("every scope has its stages");
        if words.has(Words::UNCHECKED_ORIGIN) {
            let (layer, scope, stages, unknown) = (layer.clone(), scope.clone(), stages.clone(), unknown.clone());
            let (pattern, not_found) = (path.into(), crate::router::not_found());
            return Some(Staged::Endpoint(Box::new(move |route, written| {
                Arc::new(Relays { layer, scope, pattern, written, stages, unknown, not_found, route })
            })));
        }
        let plan = plan.as_ref().filter(|_| scope.mount.as_ref().is_some_and(|mount| !mount.exposed || mount.contains(path)));
        Some(Staged::Stages(stages.clone(), plan.cloned()))
    })
}

/// The rest of the request under the deadline and the panic catch: the app's middleware, then the
/// area's or API's, then the route and its handler, with the stages' signal for its answer
/// ([`crate::middleware::Ends`]).
pub(crate) struct Next<'a, S: Steps> {
    steps: &'a S,
    scope: S::Scope<'a>,
    ends: &'a crate::middleware::Ends<'a>,
}

impl<'a, S: Steps> Next<'a, S> {
    pub(crate) fn has_middleware(&self) -> bool {
        S::has_middleware(&self.scope)
    }

    pub(crate) fn route_can_answer_action_page(&self) -> bool {
        !self.ends.route.as_ref().is_some_and(|route| route.action_patches())
    }

    // Not an `async fn`: a layer of its own would move the request once more.
    #[inline]
    pub(crate) fn run(self, req: Request) -> impl Future<Output = Response> + Send + 'a {
        self.steps.run(req, self.ends, self.scope)
    }
}

/// The middleware a request goes through: the app's, and an area's or API's where one has its
/// own. Chosen when the router is built, so in an app whose areas and APIs have none a request's
/// future is the app's middleware around the route, as if areas could have none.
pub(crate) trait Steps: Send + Sync + 'static {
    /// Whether its routes may be pages' ([`served::Kind::PAGES`]).
    const PAGES: bool = true;

    /// What a request carries to [`Steps::run`]: nothing, or the middleware of its area or API.
    type Scope<'a>: Send;

    fn scope<'a>(&'a self, scope: &'a Scope) -> Self::Scope<'a>;

    fn has_middleware(scope: &Self::Scope<'_>) -> bool;

    /// The type names of the steps a request in `scope` goes through, for a refusal at startup.
    fn names(scope: &Self::Scope<'_>) -> Vec<&'static str>;

    fn run<'a>(
        &'a self,
        req: Request,
        ends: &'a crate::middleware::Ends<'a>,
        scope: Self::Scope<'a>,
    ) -> impl Future<Output = Response> + Send + 'a;

    /// The stages of one area or API with its first middleware in their future, where it has
    /// one and that one runs first.
    fn around(_: Around<'_>) -> Option<Arc<dyn crate::router::Stages>> {
        None
    }
}

/// What serves a scope's routes, an [`App`] or a router with none ([`Alone`]), as its stages are
/// compiled for it. Sealed, and named by [`Api::middleware`] alone. Not a public API.
#[doc(hidden)]
pub trait ServedBy: served::Kind {}
impl<K: served::Kind> ServedBy for K {}

pub(crate) mod served {
    use super::{Alone, App, Lone, Steps};

    pub trait Kind: 'static {
        /// Whether it has pages: with none, what draws one (the error page, the layout's reads, the
        /// assets, the PWA, `corten dev`'s routes) is not compiled into its router.
        const PAGES: bool;
        /// Its stages' steps, which say so to each request's future ([`Steps::PAGES`]).
        type Of<S: Steps>: Steps;

        fn steps<S: Steps>(steps: S) -> Self::Of<S>;
    }

    impl Kind for App {
        const PAGES: bool = true;
        type Of<S: Steps> = S;

        fn steps<S: Steps>(steps: S) -> S {
            steps
        }
    }

    impl Kind for Alone {
        const PAGES: bool = false;
        type Of<S: Steps> = Lone<S>;

        fn steps<S: Steps>(steps: S) -> Lone<S> {
            Lone(steps)
        }
    }
}

/// The steps of a router with no app, which has no middleware but its APIs'.
struct Lone<S>(S);

impl<S: Steps> Steps for Lone<S> {
    const PAGES: bool = false;
    type Scope<'a> = S::Scope<'a>;

    #[inline]
    fn scope<'a>(&'a self, scope: &'a Scope) -> Self::Scope<'a> {
        self.0.scope(scope)
    }

    fn has_middleware(scope: &Self::Scope<'_>) -> bool {
        S::has_middleware(scope)
    }

    fn names(scope: &Self::Scope<'_>) -> Vec<&'static str> {
        S::names(scope)
    }

    #[inline]
    fn run<'a>(
        &'a self,
        req: Request,
        ends: &'a crate::middleware::Ends<'a>,
        scope: Self::Scope<'a>,
    ) -> impl Future<Output = Response> + Send + 'a {
        self.0.run(req, ends, scope)
    }

    fn around(around: Around<'_>) -> Option<Arc<dyn crate::router::Stages>> {
        S::around(around)
    }
}

/// The app's middleware alone: no area or API has any.
struct Plain<M>(M);

impl<M: Middleware> Steps for Plain<M> {
    type Scope<'a> = ();

    #[inline]
    fn scope<'a>(&'a self, _: &'a Scope) {}

    fn has_middleware(_: &()) -> bool {
        std::any::TypeId::of::<M>() != std::any::TypeId::of::<()>()
    }

    fn names(_: &()) -> Vec<&'static str> {
        if Self::has_middleware(&()) {
            vec![std::any::type_name::<M>()]
        } else {
            Vec::new()
        }
    }

    #[inline]
    fn run<'a>(
        &'a self,
        req: Request,
        ends: &'a crate::middleware::Ends<'a>,
        (): (),
    ) -> impl Future<Output = Response> + Send + 'a {
        self.0.call(req, crate::middleware::Handle(ends))
    }
}

/// The app's middleware, then the request's area's or API's ([`Scope`]).
struct Scoped<M>(M);

impl<M: Middleware> Steps for Scoped<M> {
    type Scope<'a> = &'a [Arc<dyn crate::middleware::Erased>];

    #[inline]
    fn scope<'a>(&'a self, scope: &'a Scope) -> Self::Scope<'a> {
        &scope.middleware
    }

    fn has_middleware(stack: &Self::Scope<'_>) -> bool {
        !stack.is_empty() || Plain::<M>::has_middleware(&())
    }

    fn names(stack: &Self::Scope<'_>) -> Vec<&'static str> {
        let mut names = Plain::<M>::names(&());
        names.extend(stack.iter().map(|step| step.name()));
        names
    }

    #[inline]
    fn run<'a>(
        &'a self,
        req: Request,
        ends: &'a crate::middleware::Ends<'a>,
        stack: Self::Scope<'a>,
    ) -> impl Future<Output = Response> + Send + 'a {
        use futures_util::future::Either;
        match stack {
            [] => Either::Left(self.0.call(req, crate::middleware::Handle(ends))),
            stack => Either::Right(self.0.call(req, crate::middleware::Rest { stack, ends })),
        }
    }

    /// Only for an app with no middleware of its own: the app's would run before the scope's,
    /// and the place that knows the scope's type ([`crate::middleware::Erased::around`]) does
    /// not know the app's.
    fn around(around: Around<'_>) -> Option<Arc<dyn crate::router::Stages>> {
        if Plain::<M>::has_middleware(&()) {
            return None;
        }
        Some(around.scope.middleware.first()?.clone().around(around))
    }
}

/// The first middleware of one area or API, typed, then the rest of the scope's.
struct First<N, K>(Arc<crate::middleware::Within<N, K>>);

impl<N: Middleware, K: ServedBy> Steps for First<N, K> {
    const PAGES: bool = K::PAGES;
    type Scope<'a> = &'a [Arc<dyn crate::middleware::Erased>];

    #[inline]
    fn scope<'a>(&'a self, scope: &'a Scope) -> Self::Scope<'a> {
        scope.middleware.get(1..).unwrap_or_default()
    }

    fn has_middleware(_: &Self::Scope<'_>) -> bool {
        true
    }

    fn names(stack: &Self::Scope<'_>) -> Vec<&'static str> {
        std::iter::once(std::any::type_name::<N>()).chain(stack.iter().map(|step| step.name())).collect()
    }

    #[inline]
    fn run<'a>(
        &'a self,
        req: Request,
        ends: &'a crate::middleware::Ends<'a>,
        stack: Self::Scope<'a>,
    ) -> impl Future<Output = Response> + Send + 'a {
        self.0.call(req, crate::middleware::Rest { stack, ends })
    }
}

/// What the stages of one scope are made of, but for their steps.
pub(crate) struct Around<'a> {
    shared: &'a Arc<Shared>,
    bounds: bool,
    policy: &'a Applied,
    scopes: &'a Arc<Scopes>,
    scope: &'a Arc<Scope>,
    wire: Option<crate::security::Deferral>,
    without: crate::stage::Words,
}

impl Around<'_> {
    pub(crate) fn first<N: Middleware, K: ServedBy>(
        self,
        first: Arc<crate::middleware::Within<N, K>>,
    ) -> Arc<dyn crate::router::Stages> {
        let layer = Arc::new(Layer {
            shared: self.shared.clone(),
            bounds: self.bounds,
            policy: self.policy.clone(),
            scopes: self.scopes.clone(),
            steps: First(first),
        });
        Arc::new(At::<First<N, K>, false> { layer, scope: Some(self.scope.clone()), wire: self.wire, without: self.without })
    }
}

/// Everything `App` puts around a request, as one middleware: one boxed future per request,
/// where separate security, compression and error layers cost one each.
struct Layer<S> {
    shared: Arc<Shared>,
    /// Each connection keeps its request's deadline for shutdown ([`Drain::each`]).
    bounds: bool,
    policy: Applied,
    /// The scope of a request whose route does not say it.
    scopes: Arc<Scopes>,
    /// The app's middleware, and the areas' and APIs' where some have their own.
    steps: S,
}

/// What [`Layer::secure`] hands compression: the answer, an asset's pending match, and what the
/// answer's lines say of buffered coding when they are its scope's alone.
struct Secured {
    /// Out of reach but through the last stage, which gives it the lines it is owed.
    answer: crate::security::Owing,
    asset: Option<Box<crate::assets::PendingMatch>>,
    #[cfg(feature = "compress-rust")]
    given: Option<crate::compress::BesideCoding>,
    /// The tag stage ran for an answer that had no tag of its own, so one it has is Corten's.
    #[cfg(feature = "compress-rust")]
    tagged: bool,
}

impl Secured {
    /// An answer refused before any stage: compression checks its headers. Only for one that has all
    /// its lines in its map: it says the answer is owed no block, so one that took a block would
    /// lose its scope's lines with its body, in a release build without a word.
    fn early(res: Response) -> Self {
        Self {
            answer: crate::security::Owed::NOTHING.hold(res),
            asset: None,
            #[cfg(feature = "compress-rust")]
            given: None,
            #[cfg(feature = "compress-rust")]
            tagged: false,
        }
    }
}

impl<S: Steps> Layer<S> {
    /// The security policy around the request: the host and same-origin checks first, the
    /// headers last.
    // Keep one security future per stage dispatcher so each can inline its only call.
    async fn secure<const PLANNED: bool>(
        &self,
        mut pending: Inbound<'_>,
        route: Route,
        accepts_coding: bool,
        scope: Option<&Scope>,
        wire: Option<&crate::security::Deferral>,
        said: crate::stage::Words,
    ) -> Secured {
        // `said`, the route's words, is a parameter, so this future holds it across the await below:
        // one byte, in padding the future had before the words (its size is the same). Each check
        // reads it where it is used, so nothing worked out from it is held as well.
        use crate::stage::Words;
        let req = pending.get();
        // An API's answer to a GET or a POST; a page's to a GET. No other method's takes a block.
        let wire = wire.filter(|wire| match *req.method() {
            http::Method::GET => true,
            http::Method::POST => wire.api().is_some(),
            _ => false,
        });
        let headers = req.headers();
        let mut origin = Origin::new(headers);
        // A request for another name (a DNS-rebound page), or one HTTP does not allow, runs
        // nothing of the app's: no error page, no caller lookup.
        if let Some(mut res) = self.policy.asked(req, &mut origin).refusal() {
            let vary = res.headers().contains_key(header::VARY);
            self.policy.headers(&mut res, None, &self.policy.csp, vary);
            res.headers_mut().insert(header::CACHE_CONTROL, cache::PRIVATE);
            pending.discard();
            return Secured::early(res);
        }
        // The area or API the request is in: its route's, or, for an unknown URL or a route that
        // can answer under another prefix, the one its path is under.
        let scope = scope.unwrap_or_else(|| self.scopes.at(req.uri().path()));
        let (own, mount) = (scope.own, scope.mount.as_ref());
        // The policy here, and the deadline: an area's when it sets one. An API in an area keeps
        // its own CSP but sends the area's referrer policy.
        let (csp, shell) = (&*scope.csp, scope.shell);
        // A route that says `without(deadline)` has none, and its connection keeps none.
        let deadline = if said.has(Words::DEADLINE) { None } else { scope.deadline };
        if self.bounds && !said.has(Words::DEADLINE) {
            crate::client::answering(deadline);
        }
        // The body limit, the same way, carried by the request's signal.
        let body_limit = scope.body_limit;
        // A route that says `without(allowed_origins)` reads none of the API's: it answers no
        // preflight and sends no `Access-Control-Allow-Origin`. Nor does a relay that leaves both to
        // the server behind it (`unchecked_origin`).
        let cors = {
            let crossing = mount.filter(|_| !said.has(Words::ALLOWED_ORIGINS | Words::UNCHECKED_ORIGIN));
            let cors = crossing.filter(|mount| !mount.origins().is_none()).and_then(|mount| mount.allowed_origin(origin.value()));
            if let Some(mount) = crossing {
                if let Some(mut res) = mount.preflight(req.method(), headers, cors) {
                    let vary = res.headers().contains_key(header::VARY);
                    self.policy.headers(&mut res, None, csp, vary);
                    res.headers_mut().insert(header::CACHE_CONTROL, cache::PRIVATE);
                    pending.discard();
                    return Secured::early(res);
                }
            }
            cors
        };
        // A page's nonce is made only if its HTML asks for one; an API route never has one.
        let mut page = RequestPage::read(req, mount.is_none().then(|| NonceSlot::new(shell, csp.script_loads)));
        let (mode, fetched) = page.mode;
        let credentials = cache::Credentials::read(headers);
        // A form's post to a route that says `without(same_origin)` is let through, from any site
        // ([`FromAnySite`]), and a write to one that says `unchecked_origin`, whatever its method
        // ([`Relays`]). Asked only of a write the check refused, so no other request reads the word.
        let refused = self.policy.refuse(req, &mut origin, cors.is_some() && !credentials.has_cookie());
        if let Some(refused) = refused.filter(|_| !said.let_by(req.method())) {
            let (mut refused, vary) = match mount {
                Some(mount) => {
                    let refused = crate::api::json_failure(refused, false, mount.errors.as_ref());
                    let vary = refused.headers().contains_key(header::VARY);
                    (refused, vary)
                }
                // A route without the error page is refused as it fails: with the refusal as made.
                None if S::PAGES && !said.has(Words::ERROR_PAGES) && page.refusal_wants_html(headers) => {
                    page.credentials = credentials.for_error_page(headers);
                    let watch = Watch(self.signal(&credentials, crate::extract::BODY_LIMIT));
                    let asked = Asked::new(req, &self.shared, &mut page, &watch.0);
                    let mut page = page::error_page(&self.shared, asked, Failure::CrossSite).await;
                    // This refusal leaves before the ordinary stages read the caller mark.
                    if watch.0.is_personal() {
                        page.extensions_mut().insert(cache::Personal);
                    }
                    // The error page's language, as on any other answer (below).
                    let asked = watch.0.asked_language();
                    // A render on the request can mark it outside the error page's own poll.
                    let drew_key = watch.0.key_drawn();
                    let mut page = signal::follow(page, watch, self.zoned());
                    if drew_key {
                        cache::unrepeatable(&mut page);
                    }
                    let vary = page::vary_on_language(asked, page.headers_mut());
                    (page, vary)
                }
                None => (refused, false),
            };
            self.policy.headers(&mut refused, page.nonce.as_ref(), csp, vary);
            if mount.is_none() {
                self.policy.document(&mut refused, csp, mode.swaps());
            }
            cache::settle_refused(&mut refused);
            pending.discard();
            return Secured::early(refused);
        }
        let personal = if mount.is_none() && mode != Mode::Data {
            page.credentials = credentials.for_error_page(headers);
            // A debug build holds a write's redirect to the page's `form-action`, as a browser does.
            #[cfg(debug_assertions)]
            {
                page.form_check = self.policy.form_check(req, &mut origin, mode == Mode::Action);
            }
            credentials.personal(|| page.credentials.authorization.is_some())
        } else {
            credentials.personal(|| headers.contains_key(header::AUTHORIZATION))
        };
        // A route without compression codes nothing, but a browser's offer still asks for the tag
        // it revalidates with: the tag follows the request, not the coding.
        let has = if !own && mount.is_none() {
            let offered = if !said.has(Words::COMPRESSION) {
                accepts_coding
            } else {
                #[cfg(feature = "compress-rust")]
                let offered = crate::compress::negotiate(headers).any();
                #[cfg(not(feature = "compress-rust"))]
                let offered = cache::accepts_a_coding(headers);
                offered
            };
            cache::request_tags(req.method(), headers, offered)
        } else {
            None
        };
        let watch = Watch(self.signal(&credentials, body_limit));
        let cors = cors.cloned();
        #[cfg(feature = "compress-rust")]
        if own && !accepts_coding && S::has_middleware(&self.steps.scope(scope)) {
            crate::assets::mark_identity_offer(req);
        }
        if let Some(nonce) = &page.nonce {
            req.extensions_mut().insert(nonce.clone());
        }
        req.extensions_mut().insert(watch.0.clone());
        // Every path under an API's prefix is its own: a parameter or a catch-all of a route
        // outside it (a page's `/{*rest}`, or the API around it's `/api/{id}` for `/api/items`)
        // does not answer it. The request meets everything a route of the API would, and the API's
        // 404 answers in its place.
        // Only an API such a route can reach pays for the check. `Scopes::foreign` repeats it
        // for the access log.
        let foreign = mount.is_some_and(|mount| {
            mount.exposed
                && req.extensions().get::<crate::router::MatchedPath>().is_some_and(|matched| !mount.contains(matched.as_str()))
        });
        let route = (!foreign).then_some(route);
        if foreign {
            // It is an unknown URL of the API's, for middleware that reads the route too.
            req.extensions_mut().remove::<crate::router::MatchedPath>();
        }
        // A write may change what a kept page shows: it is counted when it is answered, and
        // when it is dropped before that, for its path once the app counts writes by path. Only for a method that is not safe, in
        // an app that keeps answers.
        let wrote = self.shared.kept.as_ref().filter(|_| !req.method().is_safe()).map(|kept| kept.writing(req, &watch.0));
        // A debug build times the runtime's hover prefetch, so a page that grew slow is named
        // before someone has to measure every screen. It is timed until it is dropped, so a
        // prefetch the runtime gave up on (it aborts one it drops) is named too.
        #[cfg(debug_assertions)]
        let mut prefetched = (mount.is_none() && page::is_prefetch(req.headers())).then(|| page::Prefetched::new(req.uri()));
        let asset = std::sync::OnceLock::new();
        // The middleware of the area or API the request is in, where one has some. Taken after
        // the signal, so it is dropped before it: `Next` holds both for one lifetime.
        let steps = self.steps.scope(scope);
        // A mounted API did not read Accept; middleware may replace it; a tunnel endpoint can
        // override it. Only pass the stages' decision where it is the handler's as well.
        let accepted_data = (self.shared.kept.is_some()
            && mount.is_none()
            && !S::has_middleware(&steps)
            && (page.accepts_html || mode == Mode::Data || req.extensions().get::<crate::upgrade::TunnelRoute>().is_none()))
        .then_some(mode == Mode::Data);
        let ends = crate::middleware::Ends { route, signal: &watch.0, asset: own.then_some(&asset), accepted_data };
        let next = Next { steps: &self.steps, scope: steps, ends: &ends };
        // The signal ends when this future is dropped, then when the response is dropped.
        let res =
            page::render_errors::<S, PLANNED>(&self.shared, pending, next, deadline, &watch.0, mount, &mut page, said).await;
        drop(ends);
        // What a `Req` the route made with another signal was marked with, by work its handler
        // moved it to, reaches the stages' signal before it is read below.
        watch.0.gather();
        let asset = asset.into_inner();
        let caller = watch.0.is_personal();
        let asked = watch.0.asked_language();
        // Held by the stages' signal, which the route's answer marks as it comes back past the
        // middleware too (`crate::middleware::Ends`), so a middleware's new response in place of
        // the one it was given, to a request it may have rebuilt, on whatever thread it polled
        // `next`, still goes out as an answer that drew a form's new submit key.
        let drew_key = watch.0.key_drawn();
        let mut res = signal::follow(res, watch, self.zoned());
        // Whatever answered (a page, JSON, a redirect, the error page, a middleware after
        // `next`): a locale it negotiated from `Accept-Language` is in its `Vary`.
        let vary = page::vary_on_language(asked, res.headers_mut());
        if let Some(wrote) = wrote {
            wrote.answered(&res);
        }
        #[cfg(debug_assertions)]
        if let Some(prefetched) = &mut prefetched {
            prefetched.answered = true;
        }
        // A matched path outside this API has no methods in the API. Say so with an empty
        // `Allow`, regardless of which stage answered.
        if foreign {
            res.headers_mut().insert(header::ALLOW, http::HeaderValue::from_static(""));
        }
        // An answer that brings none of its scope's lines is given them all in one pass; any
        // other has each inserted.
        // The scope's lines were compiled at startup, so a block holds nothing of who asked. An
        // answer read from who asks (`caller`: whatever set `Signal::mark_personal` or
        // `mark_caller`) may take one where the scope's `Cache-Control` is the default,
        // `private, no-cache`, which is what `settle` gives such an answer too, and only there has
        // a scope one (`Wire::of`, `Wire::document`). The mark was read after the last of the
        // app's code that runs for the answer, a layout's reads included.
        let wire = wire.filter(|_| {
            !drew_key && (!caller || self.policy.cache_default()) && asset.is_none() && res.status() == http::StatusCode::OK
        });
        // A page scope's answer takes a block only where the request names no tag: a `304` in its
        // place is made from the whole map. One that offers a coding and names none is only
        // tagged, and its scope's lines are no part of the tag.
        let named = has.as_ref().is_some_and(|tags| !tags.is_empty());
        // Without a default `Cache-Control` the scope's lines have none, and an answer read from who
        // asks (`caller`) or that drew a submit key needs `private`: the stages settle it.
        let given = if !(caller || drew_key) || self.policy.cache_default() {
            let block = wire.and_then(|wire| wire.ready(&scope.lines, named));
            self.policy.ready(&mut res, &scope.lines, page.nonce.as_ref(), csp, caller, block)
        } else {
            None
        };
        let ready = given.is_some();
        // A page's document, to a request for one, can leave its scope's document lines to the
        // native writer, on the same terms.
        // An answer with a mark of any kind (a public or kept page's) is told apart here, without
        // a call.
        let given = match given {
            None if !named && mode == Mode::Document && res.extensions().is_empty() => wire
                .and_then(crate::security::Deferral::document)
                .and_then(|run| self.policy.defer_document(&mut res, page.nonce.as_ref(), run)),
            given => given,
        };
        let deferred = given.is_some();
        let owed = given.unwrap_or_else(|| {
            // First: the security headers reserve room for `Cache-Control` and `Vary` too.
            self.policy.headers(&mut res, page.nonce.as_ref(), csp, vary);
            if mount.is_none() {
                self.policy.document(&mut res, csp, mode.swaps());
            }
            crate::security::Owed::NOTHING
        });
        let nonced = page.nonce.as_ref().is_some_and(|slot| slot.taken().is_some());
        let seen = Seen {
            credentials: personal,
            caller,
            // A page route answers several forms at one URL; only the full document may be shared,
            // and not as the runtime fetched it (`corten: page`), whose redirect differs (#1034).
            partial: mount.is_none() && (mode != Mode::Document || fetched),
            nonce: nonced,
            dev: self.shared.dev,
        };
        if drew_key {
            cache::unrepeatable(&mut res);
        }
        // Whether a cache could join the answer to one everyone is given, by what it says before it
        // is settled, which makes every answer that sets a cookie private. One given its lines in
        // one pass sets none.
        let mut joined = false;
        // Corten's own routes (assets, the runtime) are settled the same way: they say what they
        // are, and anything that does not gets the default.
        if !ready {
            let whole = asset.is_none() && page.target.method != http::Method::HEAD;
            joined = cache::joins_shared(&res, whole, !self.policy.cache_default());
            // One the tag stage leaves as it is: only a `200` without a tag may get one there.
            if joined && (has.is_none() || res.status() != http::StatusCode::OK || res.headers().contains_key(header::ETAG)) {
                cache::drop_joined_cookies(&mut res);
                joined = false;
            }
            cache::settle_drawn(&mut res, seen, page.target.uri.path(), drew_key, self.policy.cache_default());
        }
        // A live stream's fragments carry no mark, so under `corten dev` it logs a key one draws
        // when its headers as sent let a shared cache keep it.
        #[cfg(debug_assertions)]
        if self.shared.dev {
            crate::LiveShared::note(&res, page.target.uri.path());
        }
        // An answer given its scope's lines in one pass brought no line but its type and a
        // `Vary`, neither of which blocks coding, so what its lines say of buffered coding is its
        // scope's. The tag stage may replace the answer.
        #[cfg(feature = "compress-rust")]
        let mut given = ready.then_some(scope.beside_coding);
        #[cfg(feature = "compress-rust")]
        let mut tagged = false;
        // A body with this request's nonce differs every time, so its tag would never match.
        if !nonced {
            if let Some(has) = has {
                #[cfg(feature = "compress-rust")]
                {
                    given = None;
                    // One given its lines in one pass brought no tag.
                    tagged = ready || !res.headers().contains_key(header::ETAG);
                }
                res = cache::tag(res, &has, ready.then_some(&scope.beside_a_tag), said, deferred).await;
                // Corten's tag for it names no answer everyone is given.
                joined = joined && !res.headers().contains_key(header::ETAG);
            }
        }
        if joined {
            cache::drop_joined_cookies(&mut res);
        }
        // CORS adds no line that blocks coding.
        if let Some(mount) = mount.filter(|_| !said.has(Words::ALLOWED_ORIGINS | Words::UNCHECKED_ORIGIN)) {
            mount.cors(cors, &mut res);
        }
        Secured {
            answer: owed.hold(res),
            asset,
            #[cfg(feature = "compress-rust")]
            given,
            #[cfg(feature = "compress-rust")]
            tagged,
        }
    }

    /// Whether a streamed answer's fragments are written in the visitor's zone
    /// (`App::zoned_dates`, `zones` feature), as its page was.
    fn zoned(&self) -> bool {
        #[cfg(feature = "zones")]
        return self.shared.zoned_dates;
        #[cfg(not(feature = "zones"))]
        false
    }

    /// A request's signal in this app: the app's state, and the zone the browser reported when
    /// the app learns its visitors' zones (`req.zone()`; with `zoned_dates` the page and a live
    /// part's fragments are written in it, none for a `Public` answer, `Signal::zone`).
    fn signal(&self, credentials: &cache::Credentials<'_>, body_limit: usize) -> Signal {
        #[cfg(feature = "zones")]
        if self.shared.client_zone {
            return Signal::for_app_in(self.shared.clone(), credentials.zone(), body_limit);
        }
        #[cfg(not(feature = "zones"))]
        let _ = credentials;
        Signal::for_app(self.shared.clone(), body_limit)
    }
}

/// The app has a stylesheet and no [`App::error_page`]: its failures would be Corten's plain
/// document, outside its layout. Said in a debug build only; the default stays right for an app
/// that has no layout of its own.
#[cfg(debug_assertions)]
fn no_error_page() {
    tracing::warn!("corten: the app has a stylesheet and no App::error_page, so a failed request is Corten's plain document, not the app's layout (see Error pages in the app guide)");
}

/// How long `/health/ready` waits for the app's check unless [`App::ready_within`] says.
const READY_WITHIN: Duration = Duration::from_millis(800);

/// The app's readiness check ran past its limit: `/health/ready` answers `unavailable` until it
/// answers in time again.
#[cold]
fn not_ready_in_time(limit: Duration) {
    tracing::warn!(limit_ms = limit.as_millis() as u64, "corten: the ready check did not answer in time");
}

fn load_assets(
    files: Option<StaticFiles>,
    dev: bool,
    components: &[crate::Component],
    sections: &[(&str, &[crate::Component])],
) -> Option<Assets> {
    if files.is_none() && components.is_empty() && sections.is_empty() {
        return None;
    }
    let owner = files.map(|f| f.owner);
    let files = match files {
        // Under `corten dev`, the directory as it is now (a debug build knows where `embed!` read
        // it), and `corten dev` is told where it is, so a change to it alone restarts the app.
        Some(StaticFiles { dir, .. }) if dev && !dir.is_empty() && std::path::Path::new(dir).is_dir() => {
            if let Some(list) = std::env::var_os("CORTEN_DEV_ASSETS") {
                use std::io::Write;
                // Appended: a program with two apps lists both directories.
                let _ =
                    std::fs::OpenOptions::new().create(true).append(true).open(list).and_then(|mut file| writeln!(file, "{dir}"));
            }
            crate::assets::read_dir(std::path::Path::new(dir))
                .unwrap_or_else(|error| panic!("corten: could not read the static files in {dir}: {error}"))
        }
        Some(StaticFiles { files, .. }) => files(),
        None => Vec::new(),
    };
    match Assets::build_with(files, components, sections, "/assets") {
        Ok(mut assets) => {
            assets.owner = owner;
            Some(assets)
        }
        Err(error) => panic!("corten: could not serve the static files and the components: {error}"),
    }
}

/// The static directory `App::assets` was given.
#[derive(Clone, Copy)]
struct StaticFiles {
    /// Where `embed!` read it, in a debug build (empty in a release build).
    dir: &'static str,
    /// The `embed!` struct, which its files name.
    owner: &'static str,
    /// Its files, as compiled in.
    files: fn() -> Vec<(String, bytes::Bytes)>,
}

#[cfg(test)]
mod tests {
    use super::{load_assets, Bound, Drain, StaticFiles};
    use std::time::Duration;

    /// A stack's stage value (`At`), which every staged request reads, ordinary or planned: its
    /// layer, its scope, its block and the words it goes without, a byte, which take it from 64
    /// bytes to 72 in a release build on x86-64. A field more, or the byte moved, changes these.
    #[test]
    fn a_stage_value_holds_its_layer_scope_block_and_words() {
        use std::mem::{align_of, size_of};
        type Ordinary = super::At<super::Plain<()>, false>;
        type Planned = super::At<super::Plain<()>, true>;
        let parts = 2 * size_of::<usize>() + size_of::<Option<crate::security::Deferral>>();
        let words = parts + size_of::<crate::stage::Words>();
        let expected = words.div_ceil(align_of::<Ordinary>()) * align_of::<Ordinary>();
        let (ordinary, planned) = (size_of::<Ordinary>(), size_of::<Planned>());
        eprintln!("stage value: {ordinary} bytes, planned {planned}");
        assert_eq!((ordinary, planned), (expected, expected), "a stage value is its layer, scope, block and words");
        #[cfg(all(target_arch = "x86_64", not(debug_assertions)))]
        assert_eq!(ordinary, 72, "a stage value is {ordinary} bytes in a release build");
    }
    #[cfg(all(feature = "json", target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn planned_read_future_sizes() {
        use super::{CompiledRead, Own, PlannedRead, ReadFields, ReadOutput, Scopes};
        use crate::handler::Handler;
        use std::mem::{size_of, size_of_val};

        let policy = crate::security::Applied::new(crate::security::Policy::new(), &[]);
        let own = Own { exact: Vec::new(), prefixes: Vec::new(), companions: Vec::new() };
        let scopes = Scopes::new((Some(Duration::from_secs(5)), 1 << 10), own, &[], Vec::new(), &policy);
        let (fields, varies) = ReadFields::new(&scopes.app.lines, crate::api::JSON, true).unwrap();
        let plan = PlannedRead {
            fields,
            host: policy.host_check(),
            flags: u8::from(varies) * PlannedRead::VARIES,
            scope: scopes.app,
            failure: std::sync::Arc::new(|res, _| Box::pin(std::future::ready(res))),
        };
        let request = || {
            crate::http::Request::builder()
                .uri("/api/item")
                .header("host", "localhost")
                .header("accept-encoding", "gzip, br")
                .body(crate::http::Body::empty())
                .unwrap()
        };
        let handler = || async { crate::Json(7_i64) };
        // The route matched goes beside the request: the router's future holds both once and the
        // plan's call borrows them until the handler's call takes them, as `router::read_method`'s.
        let matched = || crate::router::MatchedPath::without_params("/api/item", &"/api/item".parse().unwrap());
        let mut req = request();
        let output = ReadOutput::prepare(req.headers_mut(), plan.fields.clone());
        let handler_size = size_of_val(&handler.read(req, matched(), (), output));
        let (mut held, mut req) = (Some(matched()), Some(request()));
        let stage_size = size_of_val(&plan.run(super::Inbound::new(&mut req), Default::default(), |req, fields| {
            handler.read(req, held.take().expect("called once"), (), fields)
        }));
        let plan_size = size_of::<PlannedRead>();
        let compiled_size = size_of::<CompiledRead>();
        let fields_size = size_of::<ReadFields>();
        let body_size = size_of::<crate::body::Planned>();
        eprintln!("planned read: stage {stage_size}, handler {handler_size}, plan {plan_size}, compiled {compiled_size}, fields {fields_size}, body {body_size} bytes");
        // The body box and the plan hold their coding in room they already had: one pointer to
        // the compiled fields, and a bit of the plan's flag byte. The box holds the handler's
        // bytes as it made them, a `Vec<u8>` or `Bytes` in the same 32 bytes.
        assert_eq!(fields_size, 8);
        assert_eq!(body_size, 40);
        assert_eq!(plan_size, 56);
        // Measured on x86_64-unknown-linux-gnu with rustc 1.100.1 and http 1.6.0, all features:
        // 864 bytes for the stage future and 80 for the handler's, in debug and release builds,
        // with a request of 192 bytes (1,424 while it took the request by value and held it twice,
        // beside the router's own slot; it now borrows that slot, and
        // `router::tests::planned_answer_future_sizes` holds the router's box, request and all).
        // As in `router::tests::staged_page_future_sizes`, each is held within the size of one
        // request of that: a future that grew by a request or more holds something that size
        // again, and one that shrank that far, or another rustc that moved the layout, needs both
        // profiles measured again and the figures moved with them.
        const REQUEST: usize = size_of::<crate::http::Request<crate::http::Body>>();
        for (name, size, measured) in [("stage", stage_size, 864), ("handler", handler_size, 80)] {
            assert!(
                size < measured + REQUEST && size + REQUEST > measured,
                "planned read {name} future: {size} bytes, a request ({REQUEST} bytes) or more from the {measured} \
                 measured. See this test's comment before moving a measurement"
            );
        }
    }

    /// A planned answer the offer would encode, but too short to, keeps the handler's vector:
    /// reading its length must not make it `Bytes`, which allocates a count for a vector with
    /// room to spare. One long enough is encoded.
    #[cfg(all(feature = "json", feature = "compress-rust"))]
    #[test]
    fn a_planned_answer_too_short_to_encode_keeps_its_vector() {
        use crate::body::{Content, Framing};
        use crate::compress::{Coding, Winner, MIN_SIZE};

        let policy = crate::security::Applied::new(crate::security::Policy::new(), &[]);
        let own = super::Own { exact: Vec::new(), prefixes: Vec::new(), companions: Vec::new() };
        let scopes = super::Scopes::new((Some(Duration::from_secs(5)), 1 << 10), own, &[], Vec::new(), &policy);
        let (fields, _) = super::ReadFields::new(&scopes.app.lines, crate::api::JSON, true).unwrap();
        let answer = |len: usize| {
            let mut vec = Vec::with_capacity(len * 2);
            vec.resize(len, b'7');
            let res = crate::http::Response::new(crate::http::Body::planned_read(Content::Owned(vec), fields.clone()));
            super::encode_planned(res, Winner::Only(Coding::Gzip))
        };
        let kept = |res: &crate::http::Response| match res.body().framing() {
            Framing::Planned(planned) => planned.kept_vector(),
            _ => panic!("a planned answer keeps its planned body"),
        };

        let short = answer(MIN_SIZE as usize - 1);
        assert!(short.headers().get(http::header::CONTENT_ENCODING).is_none());
        assert!(kept(&short), "an answer too short to encode keeps its vector");

        let long = answer(MIN_SIZE as usize);
        assert_eq!(long.headers()[http::header::CONTENT_ENCODING], "gzip");
        assert!(!kept(&long), "an encoded answer holds the encoder's bytes");
    }

    /// A connection's bound at shutdown: the longer of the grace and its request's deadline; the
    /// longest for a request whose deadline was removed; the grace before a first request; and for
    /// a request that has not said, the grace, then the longest once the grace has passed (#887).
    #[test]
    fn a_connection_has_the_longer_of_the_grace_and_its_requests_deadline() {
        let drain = Drain { grace: Duration::from_secs(5), most: Duration::from_secs(3600), each: true };
        let bound = Bound::new();
        assert_eq!((bound.drain(drain, false), bound.drain(drain, true)), (drain.grace, drain.grace), "no request yet");
        bound.arrived();
        assert_eq!((bound.drain(drain, false), bound.drain(drain, true)), (drain.grace, drain.most), "not known yet");
        bound.set(Some(Duration::from_secs(30)));
        assert_eq!(bound.drain(drain, true), Duration::from_secs(30));
        bound.set(Some(Duration::from_secs(1)));
        assert_eq!(bound.drain(drain, true), drain.grace, "the grace, the longer");
        bound.set(None);
        assert_eq!(bound.drain(drain, false), drain.most, "a deadline removed has the longest, as before");
        bound.set(Some(Duration::MAX));
        assert!(bound.drain(drain, false) > drain.most, "however long, never read as another case");
        bound.arrived();
        assert_eq!(bound.drain(drain, false), drain.grace, "the next request, not known yet");
    }

    /// Each area's and API's scope is resolved once from what it and those around it set, and a
    /// route reads its own: one in an area its area's, one whose parameter can reach under another
    /// prefix none (its requests find theirs by path, as an unknown URL's do), and Corten's own
    /// routes the app's settings (#1213).
    #[test]
    fn a_route_reads_its_areas_scope_and_one_that_can_reach_another_prefix_its_paths() {
        use super::{Own, Placed, Scopes};
        use crate::security::Sources;
        use std::sync::Arc;
        let area = |prefix, deadline, body_limit, sources| Placed {
            prefix,
            routes: crate::router::Table::new(),
            pages: Vec::new(),
            companions: Vec::new(),
            components: Vec::new(),
            deadline,
            body_limit,
            sources,
            middleware: vec![crate::middleware::Within::<_, App>::erased(())],
        };
        let eight = Some(Duration::from_secs(8));
        let areas = [
            area("/shop", Some(eight), Some(64 << 10), Sources::default().img_src("https://img.example")),
            area("/shop/desk", None, None, Sources::default().script_src("https://js.example")),
        ];
        let sources: Vec<_> = areas.iter().map(|area| (area.prefix, &area.sources)).collect();
        let policy = crate::security::Applied::new(crate::security::Policy::new(), &sources);
        #[derive(crate::Route)]
        #[route("/shop/api")]
        struct ShopApi;
        let api = crate::Api::<ShopApi>::new().body_limit(16 << 10).middleware(());
        let mounts = vec![crate::api::Mount::new("/shop/api".to_string(), &api)];
        let own = Own { exact: vec!["/health/live"], prefixes: vec!["/corten/".to_string()], companions: Vec::new() };
        let scopes = Scopes::new((Some(Duration::from_secs(5)), 1 << 10), own, &areas, mounts, &policy);

        let shop = scopes.of_route("/shop/item").expect("a route in the area");
        assert_eq!((shop.deadline, shop.body_limit, shop.middleware.len()), (eight, 64 << 10, 1));
        assert!(shop.shell != 0 && !Arc::ptr_eq(&shop.csp, &policy.csp), "the area's CSP");
        let desk = scopes.of_route("/shop/desk/{id}").expect("a parameter that cannot leave the inner area");
        assert_eq!(
            (desk.deadline, desk.body_limit, desk.middleware.len()),
            (eight, 64 << 10, 2),
            "the outer area's where it sets none"
        );
        assert!(desk.shell != 0 && desk.shell != shop.shell, "both areas' sources");
        let api = scopes.of_route("/shop/api/quote").expect("a route of the API");
        assert_eq!(api.mount.as_ref().map(|mount| mount.prefix.as_str()), Some("/shop/api"));
        assert_eq!((api.deadline, api.body_limit, api.middleware.len(), api.shell), (eight, 16 << 10, 2, shop.shell));
        assert!(Arc::ptr_eq(scopes.of_route("/about/{id}").expect("outside every prefix"), &scopes.app));
        let reach = ["/{*rest}", "/{page}", "/shop/{id}", "/shop/{*rest}", "/{a}/{b}", "/cor{x}/{b}"];
        for pattern in reach {
            assert!(scopes.of_route(pattern).is_none(), "{pattern} can match under another prefix");
        }
        // A parameter must be nonempty: these cannot reach `/shop/desk` or `/corten/a`.
        for pattern in ["/shop{x}/desk", "/corten{x}/{b}"] {
            assert!(Arc::ptr_eq(scopes.of_route(pattern).expect("cannot match an empty value"), &scopes.app));
        }
        // One segment matches `/shop`, never a path under `/corten/`.
        assert!(Arc::ptr_eq(scopes.of_route("/cor{x}").expect("one segment, not /shop"), &scopes.app));
        assert!(Arc::ptr_eq(scopes.of_route("/item/{id}.json").expect("text after it; item is no prefix's"), &scopes.app));
        // Without the one-segment area, a first-segment parameter has the app's scope (#1213).
        let own = Own { exact: vec!["/health/live"], prefixes: vec!["/corten/".to_string()], companions: Vec::new() };
        let deep = Scopes::new((Some(Duration::from_secs(5)), 1 << 10), own, &areas[1..], Vec::new(), &policy);
        assert!(Arc::ptr_eq(deep.of_route("/{slug}").expect("one segment"), &deep.app));
        assert!(Arc::ptr_eq(deep.of_route("/item/{page}").expect("neither prefix's first segment"), &deep.app));
        let reach = ["/shop/{page}", "/{a}/{b}", "/{slug}/{page}", "/{slug}/item"];
        assert!(reach.iter().all(|pattern| deep.of_route(pattern).is_none()), "each can match /shop/desk or under /corten/");
        // An unknown URL, by its path.
        assert!(Arc::ptr_eq(scopes.at("/shop/desk/nope"), desk) && Arc::ptr_eq(scopes.at("/shop/nope"), shop));
        assert!(Arc::ptr_eq(scopes.at("/shop/api/nope"), api) && Arc::ptr_eq(scopes.at("/nope"), &scopes.app));
        let own = scopes.of_route("/corten/{file}").expect("under Corten's own prefix");
        assert!(own.own && !scopes.app.own && Arc::ptr_eq(own, scopes.at("/health/live")));
        assert_eq!(
            (own.deadline, own.body_limit, own.middleware.len(), own.shell),
            (Some(Duration::from_secs(5)), 1 << 10, 0, 0)
        );
    }

    fn none() -> Vec<(String, bytes::Bytes)> {
        Vec::new()
    }

    #[test]
    fn dev_reads_the_static_directory_from_disk_and_a_release_the_files_compiled_in() {
        let files =
            StaticFiles { dir: concat!(env!("CARGO_MANIFEST_DIR"), "/src/assets/fixture"), owner: "tests::Static", files: none };
        let dev = load_assets(Some(files), true, &[], &[]).expect("assets");
        assert!(dev.contains("style.css") && dev.contains("icons/192.png"));
        assert_eq!(dev.owner, Some("tests::Static"));
        let release = load_assets(Some(files), false, &[], &[]).expect("assets");
        assert!(!release.contains("style.css"), "compiled in: nothing here");
        for elsewhere in [concat!(env!("CARGO_MANIFEST_DIR"), "/src/assets/not-here"), ""] {
            let files = StaticFiles { dir: elsewhere, ..files };
            assert!(!load_assets(Some(files), true, &[], &[]).expect("assets").contains("style.css"), "{elsewhere}");
        }
    }
}
