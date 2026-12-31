//! The stages a route can go without, where it is declared:
//! `#[route("/api/figure", get = figure, without(compression))]` (docs/router-layers.md).
//!
//! A route keeps every stage of the fixed order (docs/design.md#choice-fixed-stages) unless it
//! names the ones it goes without, and only these have a word: four stages, each kept because a
//! route that names it alone measured fewer cycles a request than the same route keeping it, and
//! one check of the floor's, which some posts have to go without:
//!
//! 1. `deadline`: no deadline ends the handler. For a handler that answers at once, or one in
//!    an API whose clients keep their own timeout.
//! 2. `error_pages`: a failure goes out as the handler made it, not as the app's error page: a
//!    JSON route's as problem JSON, one with no body (a `501` for a method no route has) with
//!    its status in plain text, and a cross-site write's refusal in plain text. A request for
//!    data gets what it gets with the page: every failure as problem JSON, the `501` too, and a
//!    cross-site write's refusal in plain text. It is one whose `Accept` names `application/json`
//!    as its first media type, unless the runtime's `corten` header names a mode (`nav`,
//!    `action` or `page`), which comes first.
//!    Outside an API only: an API's JSON for a failure is the floor's, which no word removes.
//! 3. `compression`: the answer is never coded and sends no `Vary: accept-encoding`. In an API the
//!    request's `Accept-Encoding` is not read; outside one it is still read to decide whether to
//!    tag a page's answer, as it is for a route that keeps the stage.
//! 4. `allowed_origins`: the API's allowed origins are not read for this route, so Corten answers
//!    no preflight for it (the `OPTIONS` gets the route's `405`, or runs its `any` or `options`
//!    handler), adds no `Access-Control-Allow-Origin`, refuses a write from one of them as it
//!    refuses any other site's, and opens no WebSocket for a page of theirs. In an API's module
//!    only.
//! 5. `same_origin`: any site can have a visitor's browser post a form to this route, as a sign-in
//!    provider returns the visitor (OAuth 2.0's `form_post`, SAML's POST binding) from an address
//!    that is not known in advance. On a route whose one handler is `post = ..`, and the handler
//!    never learns whose browser it was ([`WithoutSameOrigin`]). Outside an API only, which says
//!    which sites may write to it ([`crate::Api::allow_origin`], [`crate::Api::allow_any_origin`]).
//!    It saves nothing and is no shortcut: the app has to check what it was sent, the provider's
//!    signature, that it answers a sign-in the app began, once, and that this browser began it
//!    ([the guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#a-form-post-from-a-site-not-known-in-advance)).
//!
//! The rest of the stages (the middleware, the security headers, the cache rule) have no word:
//! a route that went without them measured no saving, so every route that names words keeps
//! them, as it keeps the rest of the floor (the host check, a panic's `500`, `nosniff` and
//! `sandbox`, an API's JSON for a failure, `Strict-Transport-Security`).
//!
//! What a word takes away is held where it can be seen:
//!
//! 1. A reader that needs a stage keeps it: a route that names `deadline` takes only the readers
//!    that implement [`WithoutDeadline`], and one that names `error_pages` only those that
//!    implement [`WithoutErrorPages`]. Each is an allow list an app adds its own extractor to.
//!    A body is read under the deadline and the scope's body limit, so no route that names
//!    `deadline` reads one. One that names `same_origin` takes only those that implement
//!    [`WithoutSameOrigin`], which cannot tell who is asking.
//! 2. An answer that needs them keeps them: a document, a live stream, a feed, a relay or a
//!    protocol switch ([`crate::Answer::KEEPS_STAGES`]) is not the answer of a route that
//!    names `deadline` or `error_pages`.
//! 3. Outside an API a route that names `deadline` names `error_pages` too: the app's error page
//!    is a document drawn for who is asking, and it would answer a deadline with no deadline
//!    stage around it.
//! 4. The words are the route's, so each of its handlers is held to them, a write's and an
//!    action's as a read's. A write keeps the same-origin check unless its route is one post that
//!    names it; an `unstaged` route has no such check, so it answers reads only.
//! 5. When the app starts: a route that names `deadline` does not run in a scope with
//!    middleware (the app's, an area's or an API's around it), which may read what the deadline
//!    guards; a route that names `allowed_origins` is not in an API that allows no other origin,
//!    where it has none to go without (an app whose API takes its origins from configuration stops
//!    where that configuration names none); and a route that names a word is held to the limits an
//!    `unstaged` route has (docs/design.md#limit-fixed-stages).
//! 6. While it runs: a post to a route that names `same_origin` has its `Cookie` and
//!    `Authorization` lines taken off before any of the app's code sees it, whichever site sent it,
//!    so a middleware, what it provides ([`crate::Signal::provide`]), a layout's reads and the error
//!    page find no one either.
//!
//! A word of a module's, `standalone`, takes no stage away: it holds an API's handlers to what a
//! router with no [`crate::App`] can serve ([`Standalone`], [`crate::Router::of`]).
//!
//! The words are named once and checked when the crate compiles:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[corten::routes(api = ApiRoot)]
//! mod api {
//!     #[route("/api")]
//!     pub struct ApiRoot;
//!
//!     #[route("/api/figure", get = figure, without(compression, deadline))]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
//! ```
//!
//! A word the route's stack does not have is the macro's error: one that is not a word
//! (`middleware`, `security_headers` and `cache_rule` saved nothing measured, and the floor's
//! `host` has none), a word twice, or none at all:
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = figure, without(security_headers))]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = figure, without(cache_rule))]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = figure, without(middleware))]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = figure, without(host))]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = figure, without(compression, compression))]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = figure, without())]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() {}
//! ```
//!
//! Nor a word of a stage its scope does not have: `error_pages` in an API's module, whose failure
//! is the floor's JSON, and `allowed_origins` outside one, which only an API sets:
//!
//! ```compile_fail
//! #[corten::routes(api = ApiRoot)]
//! mod api {
//!     #[route("/api")]
//!     pub struct ApiRoot;
//!
//!     #[route("/api/figure", get = figure, without(error_pages))]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = figure, without(allowed_origins))]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() {}
//! ```
//!
//! Outside an API, `deadline` goes with `error_pages`:
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = figure, without(deadline))]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() {}
//! ```
//!
//! ```
//! use corten::prelude::*;
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = figure, without(deadline, error_pages))]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() { let _ = App::new(url::router()).router(); }
//! ```
//!
//! A write names them as a read does, and reads its body while the route keeps `deadline`, which
//! ends the read. The words are the whole route's, whatever its methods:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[corten::routes(api = ApiRoot)]
//! mod api {
//!     #[route("/api")]
//!     pub struct ApiRoot;
//!
//!     #[route("/api/figure", get = figure, post = add, put = add, patch = add, delete = figure, without(compression))]
//!     pub struct Figure;
//!
//!     #[route("/api/any", any = figure, without(compression, deadline))]
//!     pub struct AnyFigure;
//!
//!     #[route("/api/trace", trace = figure, without(deadline))]
//!     pub struct Traced;
//! }
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/note", get = figure, post = add, post(clear) = figure, without(error_pages))]
//!     pub struct Note;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//!
//! async fn add(body: String) -> String {
//!     body
//! }
//! # fn main() { let _ = App::new(url::router()).api(api::api).router(); }
//! ```
//!
//! A body reader on a route without the deadline is an error at its handler's name, in an API and
//! outside one, on a read as on a write:
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! #[corten::routes(api = ApiRoot)]
//! mod api {
//!     #[route("/api")]
//!     pub struct ApiRoot;
//!
//!     #[route("/api/figure", post = add, without(deadline))]
//!     pub struct Figure;
//! }
//!
//! async fn add(body: String) -> String {
//!     body
//! }
//! # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
//! ```
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = add, without(deadline, error_pages))]
//!     pub struct Figure;
//! }
//!
//! async fn add(body: corten::http::Bytes) -> &'static str {
//!     "42"
//! }
//! # fn main() { let _ = App::new(url::router()).router(); }
//! ```
//!
//! So is an extractor of the app's own that is given the whole request, though it says it needs
//! no deadline:
//!
//! ```compile_fail,E0277
//! use corten::extract::FromRequest;
//! use corten::prelude::*;
//!
//! struct Lines(usize);
//!
//! impl<S: Send + Sync> FromRequest<S> for Lines {
//!     type Rejection = corten::http::StatusCode;
//!
//!     async fn from_request(_: corten::http::Request, _: &S) -> std::result::Result<Self, Self::Rejection> {
//!         Ok(Lines(0))
//!     }
//! }
//!
//! impl corten::stage::WithoutDeadline for Lines {}
//!
//! #[corten::routes(api = ApiRoot)]
//! mod api {
//!     #[route("/api")]
//!     pub struct ApiRoot;
//!
//!     #[route("/api/figure", post = add, without(deadline))]
//!     pub struct Figure;
//! }
//!
//! async fn add(_: Lines) -> &'static str {
//!     "42"
//! }
//! # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
//! ```
//!
//! Every handler is held to the words, not the `get` alone: here the action reads a page's context,
//! which needs the error page.
//!
//! ```compile_fail,E0277
//! use corten::prelude::*;
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = figure, post(clear) = clear, without(error_pages))]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//!
//! async fn clear(_: corten::Req) -> &'static str {
//!     "0"
//! }
//! # fn main() { let _ = App::new(url::router()).router(); }
//! ```
//!
//! `same_origin` goes with one `post` and nothing else, outside an API:
//!
//! ```
//! use corten::prelude::*;
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/sign-in/return", post = returned, without(same_origin))]
//!     pub struct Return;
//! }
//!
//! async fn returned(_: Req, body: String) -> &'static str {
//!     "checked"
//! }
//! # fn main() { let _ = App::new(url::router()).router(); }
//! ```
//!
//! Not on a read, which never meets the check, nor beside one:
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/sign-in/return", get = returned, without(same_origin))]
//!     pub struct Return;
//! }
//!
//! async fn returned() -> &'static str {
//!     "checked"
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/sign-in/return", get = returned, post = returned, without(same_origin))]
//!     pub struct Return;
//! }
//!
//! async fn returned() -> &'static str {
//!     "checked"
//! }
//! # fn main() {}
//! ```
//!
//! Nor on a write no form sends, or on every method:
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/sign-in/return", put = returned, without(same_origin))]
//!     pub struct Return;
//! }
//!
//! async fn returned() -> &'static str {
//!     "checked"
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/sign-in/return", any = returned, without(same_origin))]
//!     pub struct Return;
//! }
//!
//! async fn returned() -> &'static str {
//!     "checked"
//! }
//! # fn main() {}
//! ```
//!
//! Nor in an API's module, which allows other sites by name or every one
//! ([`crate::Api::allow_any_origin`]):
//!
//! ```compile_fail
//! #[corten::routes(api = ApiRoot)]
//! mod api {
//!     #[route("/api")]
//!     pub struct ApiRoot;
//!
//!     #[route("/api/sign-in/return", post = returned, without(same_origin))]
//!     pub struct Return;
//! }
//!
//! async fn returned() -> &'static str {
//!     "checked"
//! }
//! # fn main() {}
//! ```
//!
//! Nor in a module that holds every route to its caller, nor on an agent's tool:
//!
//! ```compile_fail
//! # use corten::{http::request::Parts, prelude::*};
//! # #[derive(Clone, Hash)]
//! # struct Staff;
//! # impl<S: Sync> Identify<S> for Staff {
//! #     async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> { Err(Refused::forbidden()) }
//! # }
//! #[corten::routes(caller = Staff)]
//! mod url {
//!     #[route("/sign-in/return", post = returned, without(same_origin))]
//!     pub struct Return;
//! }
//!
//! async fn returned(_: Caller<Staff>) -> &'static str {
//!     "checked"
//! }
//! # fn main() {}
//! ```
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/sign-in/return", post = returned, tool = "return", without(same_origin))]
//!     pub struct Return;
//! }
//!
//! async fn returned() -> &'static str {
//!     "checked"
//! }
//! # fn main() {}
//! ```
//!
//! `unstaged` beside the words is the macro's error:
//!
//! ```compile_fail
//! #[corten::routes]
//! mod url {
//!     #[route("/figure", get = figure, without(compression), unstaged)]
//!     pub struct Figure;
//! }
//!
//! async fn figure() -> &'static str {
//!     "42"
//! }
//! # fn main() {}
//! ```

/// A reader a route that says `without(deadline)` may take: one that needs neither the
/// request's body nor what the deadline stage makes (the request's [`crate::Signal`], and with
/// it a page's nonce, the visitor's address and zone, a live stream). Corten implements it for
/// the readers of the request line and the head: [`crate::Params`], `State`, `Method`, `Uri`,
/// `Version`, `HeaderMap`, [`crate::Caller`], [`crate::ConnectionInfo`], and `Option` or
/// `Result` of one of them. An app implements it for an extractor of its own that reads no body
/// and nothing the stages put on the request; one it implements it for nothing keeps the stage.
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure, without(deadline))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::Signal) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure, without(deadline))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::ClientIp) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure, without(deadline))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: Option<corten::ClientZone>) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure, without(deadline))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::security::Nonce) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure, without(deadline))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::Req) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure, without(deadline))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::upgrade::Upgrade) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure, without(deadline))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::LiveSince) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
/// ```
///
/// `HeaderMap` and the request line are not the deadline's:
///
/// ```
/// use corten::prelude::*;
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure, without(deadline))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::http::Method, _: corten::http::HeaderMap) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
/// ```
#[diagnostic::on_unimplemented(
    message = "a route that says `without(deadline)` has no deadline stage, so its handler cannot take `{Self}`",
    label = "`{Self}` reads the body, or what the deadline stage gives the request (its signal, a nonce, the visitor's address or zone)",
    note = "take the request line and head (Params, Method, Uri, HeaderMap, Caller) or the module's State, or leave deadline out of without(..); an extractor of the app's own that reads neither implements `corten::stage::WithoutDeadline`"
)]
pub trait WithoutDeadline {}

/// A reader a route that says `without(error_pages)` may take: one whose refusal is not the
/// app's error page. Corten implements it for every reader but those of a page's context
/// ([`crate::Req`], the whole `Request`, a live stream's or a feed's place, a protocol
/// switch) and [`crate::Caller`], whose refusal outside an API is a sign-in or the error page.
/// An app implements it for an extractor of its own whose refusal is not drawn as a page; one it
/// implements it for nothing keeps the stage.
///
/// ```compile_fail,E0277
/// use corten::{http::request::Parts, prelude::*};
///
/// #[derive(Clone, Hash)]
/// struct Staff;
///
/// impl<S: Sync> Identify<S> for Staff {
///     async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> {
///         Err(Refused::forbidden())
///     }
/// }
///
/// #[corten::routes]
/// mod url {
///     #[route("/figure", get = figure, without(error_pages))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::Caller<Staff>) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/figure", get = figure, without(error_pages))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::Req) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/figure", get = figure, without(error_pages))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::upgrade::Upgrade) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/figure", get = figure, without(error_pages))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::LiveSince) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// A reader of the head is not the error page's:
///
/// ```
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/figure", get = figure, without(error_pages))]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::Signal, _: corten::http::HeaderMap) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
#[diagnostic::on_unimplemented(
    message = "a route that says `without(error_pages)` has no error page, so its handler cannot take `{Self}`",
    label = "`{Self}` is a page's context, or is refused with the app's error page",
    note = "take readers whose refusal is not a page (Params, HeaderMap, Signal, ..), or leave error_pages out of without(..); an extractor of the app's own whose refusal is not drawn as a page implements `corten::stage::WithoutErrorPages`"
)]
pub trait WithoutErrorPages {}

/// A reader a route that says `without(same_origin)` may take: one that cannot tell who is asking.
/// Any site can make a visitor's browser post to such a route, so a handler that acted for the
/// visitor would act for that site. Corten implements it for the readers of the request line
/// ([`crate::Params`], `Method`, `Uri`, `Version`), of the app's `State`, of the body
/// ([`crate::Form`], [`crate::Json`], [`crate::Upload`], `Bytes`, `String`, `Body`,
/// `Violations`), for [`crate::Signal`], `Nonce` and [`crate::Req`], which the handler redirects
/// with, and for `Option` or `Result` of one of them. Not for [`crate::Caller`], `HeaderMap` or the
/// whole `Request` (the cookies, `Authorization`, and an identity a proxy adds),
/// [`crate::ConnectionInfo`] (a client's certificate), [`crate::ClientIp`],
/// [`crate::ClientZone`], a protocol switch, or a live stream's or a feed's place.
///
/// An app implements it for an extractor of its own that never reads who is asking, from the
/// request, the connection or a value a middleware provided. A handler that takes one it is not
/// implemented for does not compile on such a route. As a second hold, a request to such a route
/// has lost its `Cookie` and `Authorization` before any of the app's code runs, so an extractor
/// that reads them by mistake finds none; what a proxy in front of the app adds stays, since
/// Corten cannot tell it apart.
///
/// ```compile_fail,E0277
/// use corten::{http::request::Parts, prelude::*};
///
/// #[derive(Clone, Hash)]
/// struct Viewer;
///
/// impl<S: Sync> Identify<S> for Viewer {
///     async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> {
///         Err(Refused::forbidden())
///     }
/// }
///
/// #[corten::routes]
/// mod url {
///     #[route("/sign-in/return", post = returned, without(same_origin))]
///     pub struct Return;
/// }
///
/// async fn returned(_: Option<corten::Caller<Viewer>>) -> &'static str {
///     "checked"
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/sign-in/return", post = returned, without(same_origin))]
///     pub struct Return;
/// }
///
/// async fn returned(_: corten::http::HeaderMap, body: String) -> &'static str {
///     "checked"
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/sign-in/return", post = returned, without(same_origin))]
///     pub struct Return;
/// }
///
/// async fn returned(_: corten::http::Request) -> &'static str {
///     "checked"
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// An extractor of the app's own, which may find a caller itself, is on no list until the app puts
/// it there:
///
/// ```compile_fail,E0277
/// use corten::{extract::FromRequestParts, http::request::Parts, prelude::*};
///
/// struct Session(Option<String>);
///
/// impl<S: Send + Sync> FromRequestParts<S> for Session {
///     type Rejection = std::convert::Infallible;
///
///     async fn from_request_parts(parts: &mut Parts, _: &S) -> std::result::Result<Self, Self::Rejection> {
///         Ok(Session(corten::security::cookie::get(&parts.headers, "session").map(str::to_owned)))
///     }
/// }
///
/// #[corten::routes]
/// mod url {
///     #[route("/sign-in/return", post = returned, without(same_origin))]
///     pub struct Return;
/// }
///
/// async fn returned(_: Session) -> &'static str {
///     "checked"
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
#[diagnostic::on_unimplemented(
    message = "a route that says `without(same_origin)` takes a post from any site, so its handler cannot take `{Self}`",
    label = "`{Self}` may tell who is asking, whose browser another site can make post here",
    note = "check what was posted (its signature and `state`), then redirect to a `get` route that reads who is asking, or leave same_origin out of without(..); an extractor of the app's own that never reads who is asking implements `corten::stage::WithoutSameOrigin`"
)]
pub trait WithoutSameOrigin {}

/// A reader a handler of a `standalone` module may take
/// (`#[corten::routes(api = ApiRoot, standalone)]`), whose routes a router with no [`crate::App`]
/// may serve ([`crate::Router::of`]): one that needs nothing an app makes. Corten implements it for
/// [`crate::Params`], `State`, `Method`, `Uri`, `Version`, `HeaderMap`, the whole `Request`,
/// [`crate::Signal`], [`crate::Caller`], [`crate::ClientIp`], [`crate::ConnectionInfo`],
/// [`crate::upgrade::Upgrade`], the readers of a body (`Bytes`, `String`, `Body`, [`crate::Json`],
/// [`crate::Form`], [`crate::Upload`]), and `Option` or `Result` of one of them. An app implements it
/// for an extractor of its own that needs nothing an app makes: no page's context, nonce or time zone.
///
/// An [`crate::App`] mounts such a module as it does any other:
///
/// ```
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// async fn figure(_: corten::ClientIp, body: String) -> String {
///     body
/// }
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", post = figure)]
///     pub struct Figure;
/// }
/// # fn main() { let _ = (Router::of(Policy::new()).api(api::api).router(), App::new(Routes::new()).api(api::api).router()); }
/// ```
///
/// Its routes may switch protocols, and answer a request that asks for no switch as well:
///
/// ```
/// use corten::{prelude::*, upgrade::{Switch, SwitchOr, Upgrade}};
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
///
///     #[route("/api/figures", get = figures)]
///     pub struct Figures;
/// }
///
/// async fn figure(upgrade: Upgrade) -> corten::Result<Switch> {
///     upgrade.websocket(|_stream, _signal| async {})
/// }
///
/// async fn figures(upgrade: Option<Upgrade>) -> corten::Result<SwitchOr<&'static str>> {
///     let Some(upgrade) = upgrade else { return Ok(SwitchOr::Answer("42")) };
///     Ok(upgrade.websocket(|_stream, _signal| async {})?.into())
/// }
/// # fn main() { let _ = (Router::of(Policy::new()).api(api::api).router(), App::new(Routes::new()).api(api::api).router()); }
/// ```
///
/// A handler that takes anything else does not compile: a page's context, its nonce, the visitor's
/// time zone, a live stream's or a feed's place, a page's policy reports, or an extractor of the app's
/// own that the app does not implement this for.
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::Req) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::security::Nonce) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure(_: Option<corten::ClientZone>) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::LiveSince) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
#[cfg_attr(feature = "feed", doc = "```compile_fail,E0277")]
#[cfg_attr(not(feature = "feed"), doc = "```ignore")]
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::feed::Since) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
#[cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#[cfg_attr(not(feature = "json"), doc = "```ignore")]
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", post = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::security::Violations) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::{extract::FromRequestParts, http::request::Parts, prelude::*};
/// use corten::{security::Policy, Router};
///
/// struct Tenant(String);
///
/// impl<S: Send + Sync> FromRequestParts<S> for Tenant {
///     type Rejection = std::convert::Infallible;
///
///     async fn from_request_parts(parts: &mut Parts, _: &S) -> std::result::Result<Self, Self::Rejection> {
///         Ok(Tenant(parts.uri.path().to_owned()))
///     }
/// }
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure(_: Tenant) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// With the trait implemented for it, it does:
///
/// ```
/// use corten::{extract::FromRequestParts, http::request::Parts, prelude::*};
/// use corten::{security::Policy, Router};
///
/// struct Tenant(String);
///
/// impl<S: Send + Sync> FromRequestParts<S> for Tenant {
///     type Rejection = std::convert::Infallible;
///
///     async fn from_request_parts(parts: &mut Parts, _: &S) -> std::result::Result<Self, Self::Rejection> {
///         Ok(Tenant(parts.uri.path().to_owned()))
///     }
/// }
///
/// impl corten::stage::Standalone for Tenant {}
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure(_: Tenant) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// Nor does one that answers what only an app serves ([`crate::Answer::KEEPS_STAGES`]), whatever it
/// takes: a document, a live stream, a feed or another server's answer, or a route's that answers a
/// protocol switch or one of these.
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure() -> corten::HtmlResult {
///     unimplemented!()
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure() -> corten::LiveResponse {
///     unimplemented!()
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
#[cfg_attr(feature = "feed", doc = "```compile_fail,E0080")]
#[cfg_attr(not(feature = "feed"), doc = "```ignore")]
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure, rows = u8)]
///     pub struct Figure;
/// }
///
/// async fn figure() -> corten::feed::FeedResponse<u8> {
///     unimplemented!()
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure() -> corten::Result<corten::Relay> {
///     unimplemented!()
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0080
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure() -> corten::upgrade::SwitchOr<corten::HtmlResponse> {
///     unimplemented!()
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// Nor does a relay's request, whatever its handler answers, nor an `unstaged` route's handler that
/// takes what this list has not:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure(_: corten::RelayRequest) -> corten::Result<corten::Relay> {
///     unimplemented!()
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::{extract::FromRequestParts, http::request::Parts, prelude::*};
/// use corten::{security::Policy, Router};
///
/// struct Tenant(String);
///
/// impl<S: Send + Sync> FromRequestParts<S> for Tenant {
///     type Rejection = std::convert::Infallible;
///
///     async fn from_request_parts(parts: &mut Parts, _: &S) -> std::result::Result<Self, Self::Rejection> {
///         Ok(Tenant(parts.uri.path().to_owned()))
///     }
/// }
///
/// impl corten::answer::Unstaged for Tenant {}
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure, unstaged)]
///     pub struct Figure;
/// }
///
/// async fn figure(_: Tenant) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// A router with no app takes no module that leaves the word out, though its handlers would pass, and
/// no route added by hand but an MCP endpoint, which is Corten's own ([`crate::Api::route`]): nothing has
/// checked another's handlers:
///
/// ```compile_fail,E0631
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure() -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(api::api).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use corten::{security::Policy, Router};
///
/// #[derive(Route)]
/// #[route("/api/other")]
/// struct Other;
///
/// #[corten::routes(api = ApiRoot, standalone)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure() -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = Router::of(Policy::new()).api(|api| api::api(api).route::<Other>(get(figure))).router(); }
/// ```
///
/// The word goes with `api = ..`, since a page needs an app:
///
/// ```compile_fail
/// #[corten::routes(standalone)]
/// mod url {
///     #[route("/figure", get = figure)]
///     pub struct Figure;
/// }
///
/// async fn figure() -> &'static str {
///     "42"
/// }
/// # fn main() {}
/// ```
#[diagnostic::on_unimplemented(
    message = "a module that says `standalone` may be served without an App, so its handlers cannot take `{Self}`",
    label = "`{Self}` is not known to work without an App",
    note = "leave `standalone` out of #[corten::routes(..)] and mount the module with App::api, or take what a request has without an app (Params, State, HeaderMap, Caller, ClientIp, Signal, Upgrade, a body); an extractor of the app's own that needs nothing an App makes implements `corten::stage::Standalone`"
)]
pub trait Standalone {}

/// Used by `#[corten::routes]`: every argument is [`Standalone`]. Not a public API.
#[doc(hidden)]
pub trait AllStandalone {}
impl AllStandalone for () {}

/// What a route added by hand answers, where a router with no [`crate::App`] takes it
/// ([`crate::Api::route`]): an MCP endpoint alone. Not a public API.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "a router served without an App takes no route added by hand but an MCP endpoint",
    label = "nothing has checked that these handlers work without an App",
    note = "declare the route and its handler in the API's module, `#[route(\"/api/items\", get = items)]` under `#[corten::routes(api = .., standalone)]`, which checks it; `Tools::route` is taken here"
)]
pub trait StandaloneByHand {}
#[cfg(feature = "agent")]
impl StandaloneByHand for crate::agent::Endpoint {}
/// Used by `#[corten::routes]`: an argument a route that goes without the deadline
/// (`DEADLINE`) or the error pages (`ERROR_PAGES`) may take. Not a public API.
#[doc(hidden)]
pub trait Reads<const DEADLINE: bool, const ERROR_PAGES: bool> {}
impl<T> Reads<false, false> for T {}
impl<T: WithoutDeadline> Reads<true, false> for T {}
impl<T: WithoutErrorPages> Reads<false, true> for T {}
impl<T: WithoutDeadline + WithoutErrorPages> Reads<true, true> for T {}

/// Used by `#[corten::routes]`: every argument [`Reads`]. Not a public API.
#[doc(hidden)]
pub trait AllRead<const DEADLINE: bool, const ERROR_PAGES: bool> {}
impl<const DEADLINE: bool, const ERROR_PAGES: bool> AllRead<DEADLINE, ERROR_PAGES> for () {}

/// Used by `#[corten::routes]`: an argument a route that goes without the same-origin check
/// (`SAME_ORIGIN`) may take. Not a public API.
#[doc(hidden)]
pub trait Crosses<const SAME_ORIGIN: bool> {}
impl<T> Crosses<false> for T {}
impl<T: WithoutSameOrigin> Crosses<true> for T {}

/// Used by `#[corten::routes]`: every argument [`Crosses`]. Not a public API.
#[doc(hidden)]
pub trait AllCross<const SAME_ORIGIN: bool> {}
impl<const SAME_ORIGIN: bool> AllCross<SAME_ORIGIN> for () {}

/// Used by `#[corten::routes]`: a handler that may read a body only where its route keeps the
/// deadline that ends the read. Without it (`DEADLINE`) its last argument is read from the
/// request's head, an app's own extractor too, whatever that implements. It is asked of the routes'
/// state and the `T` of [`crate::answer::Signature`], whose first element says how the handler's
/// last argument is read, as a tuple: an app can implement a trait for no tuple unless one of the
/// trait's own parameters is a type of the app's, as its state would be. Not a public API.
#[doc(hidden)]
pub trait ReadsNoBody<const DEADLINE: bool> {}
impl<S, T> ReadsNoBody<false> for (S, T) {}
impl<S> ReadsNoBody<true> for (S, ((),)) {}

/// Used by `#[corten::routes]`: how a handler's last argument `T` is read, when it is read from the
/// request's head alone: as a [`FromRequestParts`](crate::extract::FromRequestParts), which is
/// never given the body. Not a public API, and sealed, so an app cannot say it of a marker of its
/// own:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use corten::{extract::FromRequest, http::StatusCode};
///
/// struct Lines(usize);
/// struct Mine;
///
/// impl corten::stage::WithoutDeadline for Lines {}
/// impl corten::stage::FromTheHead<(), Lines> for Mine {}
///
/// impl FromRequest<(), Mine> for Lines {
///     type Rejection = StatusCode;
///
///     async fn from_request(req: corten::http::Request, state: &()) -> std::result::Result<Self, StatusCode> {
///         let body = <String as FromRequest<()>>::from_request(req, state).await;
///         body.map(|body| Lines(body.lines().count())).map_err(|_| StatusCode::BAD_REQUEST)
///     }
/// }
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", post = add, without(deadline))]
///     pub struct Figure;
/// }
///
/// async fn add(_: Lines) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
/// ```
///
/// Nor does an extractor pass for one by taking Corten's marker from a reader that has it: `Lines`
/// is not a `FromRequestParts`, whatever its marker.
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use corten::{extract::FromRequest, http::{HeaderMap, StatusCode}};
///
/// struct Lines(usize);
///
/// impl corten::stage::WithoutDeadline for Lines {}
///
/// impl<M> FromRequest<(), M> for Lines
/// where
///     HeaderMap: FromRequest<(), M>,
/// {
///     type Rejection = StatusCode;
///
///     async fn from_request(req: corten::http::Request, state: &()) -> std::result::Result<Self, StatusCode> {
///         let body = <String as FromRequest<()>>::from_request(req, state).await;
///         body.map(|body| Lines(body.lines().count())).map_err(|_| StatusCode::BAD_REQUEST)
///     }
/// }
///
/// #[corten::routes(api = ApiRoot)]
/// mod api {
///     #[route("/api")]
///     pub struct ApiRoot;
///
///     #[route("/api/figure", post = add, without(deadline))]
///     pub struct Figure;
/// }
///
/// async fn add(_: Lines) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(Routes::new()).api(api::api).router(); }
/// ```
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "a route that says `without(deadline)` reads no body, since nothing would end the read, and this handler's last argument reads the whole request",
    label = "this handler",
    note = "take the request's head alone (Params, Method, Uri, HeaderMap, ..), or leave deadline out of without(..): a body is read under the route's deadline and body limit"
)]
pub trait FromTheHead<S, T>: head::Sealed {}
impl<S, T: crate::extract::FromRequestParts<S>> FromTheHead<S, T> for crate::handler::private::ViaParts {}

mod head {
    pub trait Sealed {}
    impl Sealed for crate::handler::private::ViaParts {}
}

// The table in docs/router-layers.md (Readers): what a route that takes each of Corten's readers
// keeps, of the stages a word can take away. `crate::tests::words` lists every reader against it.
impl<R: crate::route::FromUrl + ?Sized> WithoutDeadline for crate::route::Params<R> {}
impl<T> WithoutDeadline for crate::extract::State<T> {}
impl WithoutDeadline for http::Method {}
impl WithoutDeadline for http::Uri {}
impl WithoutDeadline for http::Version {}
impl WithoutDeadline for http::HeaderMap {}
impl<T> WithoutDeadline for crate::Caller<T> {}
impl<T> WithoutDeadline for crate::ConnectionInfo<T> {}
impl<T: WithoutDeadline> WithoutDeadline for Option<T> {}
impl<T: WithoutDeadline, E> WithoutDeadline for Result<T, E> {}

impl<R: crate::route::FromUrl + ?Sized> WithoutErrorPages for crate::route::Params<R> {}
impl<T> WithoutErrorPages for crate::extract::State<T> {}
impl WithoutErrorPages for http::Method {}
impl WithoutErrorPages for http::Uri {}
impl WithoutErrorPages for http::Version {}
impl WithoutErrorPages for http::HeaderMap {}
impl WithoutErrorPages for crate::Signal {}
impl WithoutErrorPages for bytes::Bytes {}
impl WithoutErrorPages for String {}
impl WithoutErrorPages for crate::http::Body {}
#[cfg(feature = "json")]
impl<T> WithoutErrorPages for crate::Json<T> {}
impl<T> WithoutErrorPages for crate::Form<T> {}
impl<T> WithoutErrorPages for crate::Upload<T> {}
#[cfg(feature = "json")]
impl WithoutErrorPages for crate::security::Violations {}
impl<T> WithoutErrorPages for crate::ConnectionInfo<T> {}
impl WithoutErrorPages for crate::ClientIp {}
impl WithoutErrorPages for crate::ClientZone {}
impl WithoutErrorPages for crate::security::Nonce {}
impl<T: WithoutErrorPages> WithoutErrorPages for Option<T> {}
impl<T: WithoutErrorPages, E> WithoutErrorPages for Result<T, E> {}

impl<R: crate::route::FromUrl + ?Sized> WithoutSameOrigin for crate::route::Params<R> {}
impl<T> WithoutSameOrigin for crate::extract::State<T> {}
impl WithoutSameOrigin for http::Method {}
impl WithoutSameOrigin for http::Uri {}
impl WithoutSameOrigin for http::Version {}
impl WithoutSameOrigin for crate::Signal {}
impl WithoutSameOrigin for bytes::Bytes {}
impl WithoutSameOrigin for String {}
impl WithoutSameOrigin for crate::http::Body {}
#[cfg(feature = "json")]
impl<T> WithoutSameOrigin for crate::Json<T> {}
impl<T> WithoutSameOrigin for crate::Form<T> {}
impl<T> WithoutSameOrigin for crate::Upload<T> {}
#[cfg(feature = "json")]
impl WithoutSameOrigin for crate::security::Violations {}
impl WithoutSameOrigin for crate::security::Nonce {}
impl WithoutSameOrigin for crate::Req {}
impl<T: WithoutSameOrigin> WithoutSameOrigin for Option<T> {}
impl<T: WithoutSameOrigin, E> WithoutSameOrigin for Result<T, E> {}

impl<R: crate::route::FromUrl + ?Sized> Standalone for crate::route::Params<R> {}
impl<T> Standalone for crate::extract::State<T> {}
impl Standalone for http::Method {}
impl Standalone for http::Uri {}
impl Standalone for http::Version {}
impl Standalone for http::HeaderMap {}
impl Standalone for crate::handler::Request {}
impl Standalone for crate::Signal {}
impl Standalone for bytes::Bytes {}
impl Standalone for String {}
impl Standalone for crate::http::Body {}
#[cfg(feature = "json")]
impl<T> Standalone for crate::Json<T> {}
impl<T> Standalone for crate::Form<T> {}
impl<T> Standalone for crate::Upload<T> {}
impl<T> Standalone for crate::Caller<T> {}
impl<T> Standalone for crate::ConnectionInfo<T> {}
impl Standalone for crate::ClientIp {}
impl Standalone for crate::upgrade::Upgrade {}
impl<T: Standalone> Standalone for Option<T> {}
impl<T: Standalone, E> Standalone for Result<T, E> {}

/// An argument the handler of a route that says `unchecked_origin` may take: one that says nothing of
/// who is asking, and the [`RelayRequest`](crate::RelayRequest) it passes on. Any site can have the
/// visitor's browser write to such a route, with the visitor's cookies, and the server behind it is
/// the one that checks: leave the word out where it does not
/// ([the guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#a-relay-that-leaves-the-same-origin-check-to-the-server-behind-it)).
/// A closed list: an app cannot add an extractor of its own.
///
/// ```
/// use corten::{http::{Body, HeaderMap, StatusCode}, prelude::*, Relay, RelayRequest};
///
/// #[corten::routes]
/// mod url {
///     #[route("/old", any = pass_on, unchecked_origin)]
///     pub struct Old;
/// }
///
/// async fn pass_on(_: RelayRequest) -> corten::Result<Relay> {
///     Ok(Relay::new(StatusCode::OK, HeaderMap::new(), Body::empty()))
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::{http::{Body, HeaderMap, StatusCode}, prelude::*, Relay, RelayRequest};
///
/// #[corten::routes]
/// mod url {
///     #[route("/old", any = pass_on, unchecked_origin)]
///     pub struct Old;
/// }
///
/// async fn pass_on(_: HeaderMap, _: RelayRequest) -> corten::Result<Relay> {
///     Ok(Relay::new(StatusCode::OK, HeaderMap::new(), Body::empty()))
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// Nor the visitor's address by itself, which would make the other server's answer private
/// ([`RelayRequest::client`](crate::RelayRequest::client) has it):
///
/// ```compile_fail,E0277
/// use corten::{http::{Body, HeaderMap, StatusCode}, prelude::*, ClientIp, Relay, RelayRequest};
///
/// #[corten::routes]
/// mod url {
///     #[route("/old", any = pass_on, unchecked_origin)]
///     pub struct Old;
/// }
///
/// async fn pass_on(_: ClientIp, _: RelayRequest) -> corten::Result<Relay> {
///     Ok(Relay::new(StatusCode::OK, HeaderMap::new(), Body::empty()))
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// An app cannot say it of an extractor of its own:
///
/// ```compile_fail,E0277
/// struct Session;
/// impl corten::stage::UncheckedOrigin for Session {}
/// ```
///
/// A handler that takes no `RelayRequest` passes nothing on, and answers for itself:
///
/// ```compile_fail,E0277
/// use corten::{http::Method, prelude::*};
///
/// #[corten::routes]
/// mod url {
///     #[route("/old", any = pass_on, unchecked_origin)]
///     pub struct Old;
/// }
///
/// async fn pass_on(_: Method) -> &'static str {
///     "done"
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::{http::{Body, HeaderMap, StatusCode}, prelude::*, Relay};
///
/// #[corten::routes]
/// mod url {
///     #[route("/old", any = pass_on, unchecked_origin)]
///     pub struct Old;
/// }
///
/// async fn pass_on() -> corten::Result<Relay> {
///     Ok(Relay::new(StatusCode::OK, HeaderMap::new(), Body::empty()))
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// The word goes with `any = ..`, the route's only handler, and with no other word: the route keeps
/// every stage but the check.
#[diagnostic::on_unimplemented(
    message = "a route that says `unchecked_origin` takes other sites' writes, so its handler cannot take `{Self}`",
    label = "`{Self}` is not one of the arguments such a handler takes",
    note = "it takes Params, State, Method, Uri, Version, Signal and, last, RelayRequest, which has the headers to pass on and the visitor's address (`client`)",
    note = "a handler that needs who is asking leaves unchecked_origin out, and Corten refuses other sites' writes"
)]
pub trait UncheckedOrigin: unchecked::Sealed {}

/// Used by `#[corten::routes]`: every argument is one [`UncheckedOrigin`] allows. Not a public API.
#[doc(hidden)]
pub trait AllUnchecked {}
impl AllUnchecked for () {}

/// Used by `#[corten::routes]`: a handler that takes a [`RelayRequest`](crate::RelayRequest), by how
/// its arguments are written ([`crate::answer::Signature`]'s `T`). Not a public API.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "a route that says `unchecked_origin` passes the request on to another server, and this handler does not take one to pass on",
    label = "this handler",
    note = "take `RelayRequest` last and answer `corten::Result<Relay>`, or leave unchecked_origin out"
)]
pub trait PassesOn: unchecked::Relays {}
impl<Args> PassesOn for crate::relay::Relaying<Args> {}

mod unchecked {
    pub trait Sealed {}
    pub trait Relays {}
    impl<Args> Relays for crate::relay::Relaying<Args> {}
}

macro_rules! unchecked_origin {
    ($([$($of:tt)*] $ty:ty;)*) => {
        $(
            impl<$($of)*> unchecked::Sealed for $ty {}
            impl<$($of)*> UncheckedOrigin for $ty {}
        )*
    };
}
unchecked_origin! {
    [R: crate::route::FromUrl + ?Sized] crate::route::Params<R>;
    [T] crate::extract::State<T>;
    [] http::Method;
    [] http::Uri;
    [] http::Version;
    [] crate::Signal;
    [] crate::RelayRequest;
}

/// The stages a route goes without, a bit each: what `#[corten::routes]` gives
/// [`crate::Methods::__without`] and what the route's stack is resolved from
/// (`app::stack::Stack::of`).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Words(u8);

impl Words {
    pub(crate) const NONE: Words = Words(0);
    pub(crate) const DEADLINE: u8 = 1;
    pub(crate) const ERROR_PAGES: u8 = 2;
    pub(crate) const COMPRESSION: u8 = 4;
    pub(crate) const ALLOWED_ORIGINS: u8 = 8;
    /// The floor's same-origin check: the one word that names no layer, so it empties no slot of
    /// the route's stack.
    pub(crate) const SAME_ORIGIN: u8 = 16;
    /// Not a word of `without(..)`: the route says `unchecked_origin`, so the server behind it makes
    /// the same-origin check, and answers for what the API it is in allows. It empties no slot, as
    /// [`Words::SAME_ORIGIN`] empties none, and is said alone.
    pub(crate) const UNCHECKED_ORIGIN: u8 = 32;

    /// The words `bits` names: any other bit is refused, since no other word exists.
    pub(crate) fn of(bits: u8) -> Self {
        assert!(bits & !0b11_1111 == 0, "corten: {bits:#b} names a stage that has no word");
        Words(bits)
    }

    #[inline(always)]
    pub(crate) fn has(self, word: u8) -> bool {
        self.0 & word != 0
    }

    pub(crate) fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// How many layers it names, each of which empties its slot: every word but
    /// [`Words::SAME_ORIGIN`], the floor's, and [`Words::UNCHECKED_ORIGIN`].
    pub(crate) fn layers(self) -> usize {
        (self.0 & !(Self::SAME_ORIGIN | Self::UNCHECKED_ORIGIN)).count_ones() as usize
    }

    /// Whether the route takes a write with `method` that the same-origin check refused: a form's
    /// post where it says `without(same_origin)`, any where it says `unchecked_origin`.
    #[cold]
    #[inline(never)]
    pub(crate) fn let_by(self, method: &http::Method) -> bool {
        self.has(Self::SAME_ORIGIN) && *method == http::Method::POST || self.has(Self::UNCHECKED_ORIGIN)
    }

    /// As a route writes them, `without(deadline, compression)`.
    pub(crate) fn written(self) -> String {
        if self.has(Self::UNCHECKED_ORIGIN) {
            return "unchecked_origin".to_owned();
        }
        let names = [
            (Self::DEADLINE, "deadline"),
            (Self::ERROR_PAGES, "error_pages"),
            (Self::COMPRESSION, "compression"),
            (Self::ALLOWED_ORIGINS, "allowed_origins"),
            (Self::SAME_ORIGIN, "same_origin"),
        ];
        let named: Vec<&str> = names.iter().filter(|(bit, _)| self.has(*bit)).map(|(_, name)| *name).collect();
        format!("without({})", named.join(", "))
    }
}
