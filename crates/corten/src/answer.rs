//! What a route answers, named by its handler's return type: [`HtmlResult`] for a page, a patch or
//! a redirect, [`JsonResult<T>`] for JSON, and [`Public`] around either for an answer that is the
//! same for everyone. The type decides how the route's failures are answered (the error page, or
//! JSON) and what the handler may read, so `#[corten::routes]` checks both when the crate
//! compiles:
//!
#![cfg_attr(feature = "json", doc = "```")]
#![cfg_attr(not(feature = "json"), doc = "```ignore")]
//! use corten::prelude::*;
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/", get = home)]
//!     pub struct Home;
//!
//!     #[route("/api/price/{id}", get = price)]
//!     pub struct Price { pub id: u32 }
//! }
//!
//! async fn home(req: Req) -> HtmlResult {
//!     req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main>"Home"</main></body></html> })
//! }
//!
//! #[derive(ToJson)]
//! struct Quote { id: u32, cents: u32 }
//!
//! // A path that does not parse is a JSON 400, whatever the client accepts.
//! async fn price(price: Params<url::Price>) -> JsonResult<Quote> {
//!     Ok(Json(Quote { id: price.id, cents: 900 }))
//! }
//! # let _ = App::new(url::router()).router();
//! ```
//!
//! A handler that hides what it answers does not compile:
//!
//! ```compile_fail,E0277
//! use corten::{http::Response, prelude::*};
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/", get = home)]
//!     pub struct Home;
//! }
//!
//! async fn home() -> Response {
//!     Response::default()
//! }
//! # fn main() { let _ = url::router(); }
//! ```

use std::{
    future::Future,
    marker::PhantomData,
    ops::{Deref, DerefMut},
    time::Duration,
};

use crate::{
    body::Body,
    extract::State,
    handler::{Handler, Request},
};
use http::{Method, StatusCode, Uri};

use crate::response::{IntoResponse, Response};

use crate::{cache::Cache, Error, Req, Signal};

/// How a route's failures are answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// By the request's mode: the app's error page for a browser, JSON for a data client
    /// (`Accept: application/json`), the status line for anything else.
    Html,
    /// JSON, a Problem Details document (`application/problem+json`), whatever the client accepts.
    Json,
}

/// What a handler named in `#[corten::routes]` returns: the type says how the route's failures are
/// answered ([`Answer::FORMAT`]) and what the handler may read ([`Answer::Inputs`]). Implemented
/// for [`HtmlResult`], [`JsonResult<T>`], `Result<JsonResponse, JsonError>`, [`Public`], [`NoStore`], text, a bare `StatusCode`,
/// [`LiveResponse`], feeds, [`Media`], a [`Relay`], [`PageOr`] and [`crate::seo::File`]; a crate may add
/// its own.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not an answer a route can name",
    label = "the handler returns this",
    note = "return `HtmlResult` (a page, a patch, a redirect), `JsonResult<T>`, or `Public<..>` of one; `Response` and `impl IntoResponse` hide what the route answers"
)]
pub trait Answer: IntoResponse + Sized {
    /// An unwrapped, buffered answer with a fixed type and no response fields of its own.
    ///
    /// ```compile_fail,E0603
    /// use corten::{Answer, answer::{AnyAnswer, AnyInputs, Format, NotAFeed}, http::{IntoResponse, Response}};
    /// struct Mine;
    /// impl IntoResponse for Mine {
    ///     fn into_response(self) -> Response { "ordinary".into_response() }
    /// }
    /// impl Answer for Mine {
    ///     const READ: corten::answer::sealed::Read = <String as Answer>::READ;
    ///     const FORMAT: Format = Format::Html;
    ///     type Inputs = AnyInputs;
    ///     type Rows = NotAFeed;
    ///     type Kind = AnyAnswer;
    /// }
    /// ```
    #[doc(hidden)]
    const READ: sealed::Read = sealed::Read::Ordinary;
    /// How the route's failures are answered.
    const FORMAT: Format;
    /// What the handler may read: [`AnyInputs`], or [`AnonymousInputs`] for an answer that is
    /// the same for everyone.
    type Inputs;
    /// The rows of a feed's answer (`FeedResponse<Level>`: `Level`), [`NotAFeed`] for any other.
    /// The route a feed is at names them, `#[route("/feed/levels", get = levels, rows = Level)]`, so
    /// a script handed its URL knows what rows it sends.
    type Rows;
    /// The answer can be a whole page in the app's layout ([`HtmlResponse`]), so a request for a
    /// document starts the app's layout reads ([`crate::LayoutRead`]) as the route is called. False
    /// for anything else: a file, text, JSON, a stream. An answer type of the app's own that wraps
    /// a page says `const PAGE: bool = true;` (or forwards its page's), or its route starts no read
    /// and its layout's places draw nothing.
    const PAGE: bool = false;
    /// The answer keeps every stage a route's `without(..)` could take from it ([`crate::stage`]):
    /// a document (its deadline and its error page), a live stream or a feed (which end with the
    /// deadline stage's signal), a relay, or a protocol switch. A route that names `deadline` or
    /// `error_pages` does not compile with such an answer, and nor does one in a module that says
    /// `standalone` ([`crate::Router::of`]), but for a protocol switch, which needs none of what only
    /// an app makes. True unless an answer says otherwise:
    /// Corten's plain answers (text, a status, JSON, a file) say false, and an answer type of the
    /// app's own keeps the stages unless it says false or forwards the answer it wraps, as it
    /// forwards `PAGE`. A `standalone` module takes one that says false alone, so there one that wraps
    /// a [`Switch`](crate::upgrade::Switch) says false and does not forward the switch's:
    ///
    /// ```
    /// use corten::{answer::Format, http::{IntoResponse, Response}, Answer, AnyAnswer};
    ///
    /// struct Logged<A>(A);
    ///
    /// impl<A: IntoResponse> IntoResponse for Logged<A> {
    ///     fn into_response(self) -> Response {
    ///         self.0.into_response()
    ///     }
    /// }
    ///
    /// impl<A: Answer> Answer for Logged<A> {
    ///     const FORMAT: Format = A::FORMAT;
    ///     const PAGE: bool = A::PAGE;
    ///     const KEEPS_STAGES: bool = A::KEEPS_STAGES;
    ///     type Inputs = A::Inputs;
    ///     type Rows = A::Rows;
    ///     type Kind = AnyAnswer;
    /// }
    /// ```
    ///
    /// A page is not the answer of a route without the deadline or the error pages:
    ///
    /// ```compile_fail,E0080
    /// use corten::prelude::*;
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/figure", get = figure, without(error_pages))]
    ///     pub struct Figure;
    /// }
    ///
    /// async fn figure() -> HtmlResult {
    ///     Err(corten::Error::not_found())
    /// }
    /// # fn main() { let _ = App::new(url::router()).router(); }
    /// ```
    const KEEPS_STAGES: bool = true;
    /// A handler of a `standalone` module may answer it: an answer that keeps no stage, and Corten's
    /// own protocol switch. Not a public API: its type is one an app cannot name, so an answer type of
    /// the app's own is one such a handler may answer where it says `KEEPS_STAGES = false` and nowhere
    /// else.
    ///
    /// ```compile_fail,E0603
    /// use corten::{answer::{AnyInputs, Format, NotAFeed}, http::{IntoResponse, Response}, Answer, AnyAnswer};
    ///
    /// struct Mine;
    ///
    /// impl IntoResponse for Mine {
    ///     fn into_response(self) -> Response {
    ///         "mine".into_response()
    ///     }
    /// }
    ///
    /// impl Answer for Mine {
    ///     const FORMAT: Format = Format::Html;
    ///     const STANDALONE: corten::answer::sealed::Standalone = <corten::upgrade::Switch as Answer>::STANDALONE;
    ///     type Inputs = AnyInputs;
    ///     type Rows = NotAFeed;
    ///     type Kind = AnyAnswer;
    /// }
    /// ```
    #[doc(hidden)]
    const STANDALONE: sealed::Standalone = sealed::Standalone(!Self::KEEPS_STAGES);
    /// The answer is one whole body that only the handler's inputs decide (JSON, text, a file): what the
    /// app keeps for a [`Public`] route from 1,024 bytes, as it keeps a page
    /// ([`crate::kept`]). Not a public API:
    /// its type is one an app cannot name, so an answer type of the app's own is never kept this way
    /// (`Json` of a type of the app's is `Json`'s answer, kept under the checks every kept answer
    /// passes).
    ///
    /// ```compile_fail,E0326
    /// use corten::{answer::{AnyInputs, Format, NotAFeed}, http::{IntoResponse, Response}, Answer, AnyAnswer};
    ///
    /// struct Mine;
    ///
    /// impl IntoResponse for Mine {
    ///     fn into_response(self) -> Response {
    ///         "mine".into_response()
    ///     }
    /// }
    ///
    /// impl Answer for Mine {
    ///     const FORMAT: Format = Format::Html;
    ///     const WHOLE: bool = true;
    ///     type Inputs = AnyInputs;
    ///     type Rows = NotAFeed;
    ///     type Kind = AnyAnswer;
    /// }
    /// ```
    ///
    /// ```compile_fail,E0603
    /// use corten::{answer::{AnyInputs, Format, NotAFeed}, http::{IntoResponse, Response}, Answer, AnyAnswer};
    ///
    /// struct Mine;
    ///
    /// impl IntoResponse for Mine {
    ///     fn into_response(self) -> Response {
    ///         "mine".into_response()
    ///     }
    /// }
    ///
    /// impl Answer for Mine {
    ///     const FORMAT: Format = Format::Html;
    ///     const WHOLE: corten::answer::sealed::Whole = corten::answer::sealed::Whole(true);
    ///     type Inputs = AnyInputs;
    ///     type Rows = NotAFeed;
    ///     type Kind = AnyAnswer;
    /// }
    /// ```
    #[doc(hidden)]
    const WHOLE: sealed::Whole = sealed::Whole(false);
    /// What a request from the runtime ([`crate::Mode::Action`]) or a script's read can get:
    /// [`Patches`] for `HtmlResult<Patches>` (and `Public<..>` or `NoStore<..>` of it), a patch
    /// whenever the runtime asked; [`Screen<T>`] for `HtmlResult<Screen<T>>` (and `Public<..>` or
    /// `NoStore<..>` of it), the page or its data `T`, which only `Req::screen` makes; and
    /// [`AnyAnswer`] for any other answer. A [`crate::Methods`] carries its `get` handler's, so
    /// a route that says `patches` mounted by hand ([`crate::Area::route`],
    /// [`crate::Api::route`]) takes only a `get` that answers one, and one that says `data = T`
    /// only a `get` that answers a screen of `T`. Only those answers of Corten's can be
    /// `Patches` or `Screen<T>` ([`KindOf`]): an answer type of the app's own says
    /// `type Kind = AnyAnswer;`, even one that holds a patch or a screen, since nothing holds it to
    /// answering one.
    ///
    /// ```compile_fail,E0277
    /// use corten::{answer::{AnyInputs, Format, NotAFeed}, http::{IntoResponse, Response}, Answer, HtmlResult, Patches};
    ///
    /// struct Mine(HtmlResult<Patches>);
    ///
    /// impl IntoResponse for Mine {
    ///     fn into_response(self) -> Response {
    ///         self.0.into_response()
    ///     }
    /// }
    ///
    /// impl Answer for Mine {
    ///     const FORMAT: Format = Format::Html;
    ///     type Inputs = AnyInputs;
    ///     type Rows = NotAFeed;
    ///     type Kind = Patches;
    /// }
    /// ```
    ///
    /// Nor `Screen<T>`, which only `req.screen`, given a `T`, makes:
    ///
    /// ```compile_fail,E0277
    /// use corten::{answer::{AnyInputs, Format, NotAFeed}, http::{IntoResponse, Response}, Answer, HtmlResult, Screen};
    ///
    /// struct SetListing;
    ///
    /// struct Mine(HtmlResult<Screen<SetListing>>);
    ///
    /// impl IntoResponse for Mine {
    ///     fn into_response(self) -> Response {
    ///         self.0.into_response()
    ///     }
    /// }
    ///
    /// impl Answer for Mine {
    ///     const FORMAT: Format = Format::Html;
    ///     type Inputs = AnyInputs;
    ///     type Rows = NotAFeed;
    ///     type Kind = Screen<SetListing>;
    /// }
    /// ```
    ///
    /// Nor can one forward the kind of the answer it holds:
    ///
    /// ```compile_fail,E0277
    /// use corten::{answer::Format, http::{IntoResponse, Response}, Answer};
    ///
    /// struct Logged<A>(A);
    ///
    /// impl<A: IntoResponse> IntoResponse for Logged<A> {
    ///     fn into_response(self) -> Response {
    ///         self.0.into_response()
    ///     }
    /// }
    ///
    /// impl<A: Answer> Answer for Logged<A> {
    ///     const FORMAT: Format = A::FORMAT;
    ///     const PAGE: bool = A::PAGE;
    ///     const KEEPS_STAGES: bool = A::KEEPS_STAGES;
    ///     type Inputs = A::Inputs;
    ///     type Rows = A::Rows;
    ///     type Kind = A::Kind;
    /// }
    /// ```
    ///
    /// It says `AnyAnswer`, which a route that says `patches` does not take:
    ///
    /// ```
    /// use corten::{answer::Format, http::{IntoResponse, Response}, Answer, AnyAnswer};
    ///
    /// struct Logged<A>(A);
    ///
    /// impl<A: IntoResponse> IntoResponse for Logged<A> {
    ///     fn into_response(self) -> Response {
    ///         self.0.into_response()
    ///     }
    /// }
    ///
    /// impl<A: Answer> Answer for Logged<A> {
    ///     const FORMAT: Format = A::FORMAT;
    ///     const PAGE: bool = A::PAGE;
    ///     const KEEPS_STAGES: bool = A::KEEPS_STAGES;
    ///     type Inputs = A::Inputs;
    ///     type Rows = A::Rows;
    ///     type Kind = AnyAnswer;
    /// }
    /// ```
    type Kind: KindOf<Self>;
}

/// The kinds of answer ([`Answer::Kind`]): [`AnyAnswer`], [`Patches`] and [`Screen<T>`].
pub trait AnswerKind: sealed::Kind {
    /// Whether the answer is a patch whenever the runtime asked.
    #[doc(hidden)]
    const PATCHES: bool;
}

impl AnswerKind for AnyAnswer {
    const PATCHES: bool = false;
}

impl AnswerKind for Patches {
    const PATCHES: bool = true;
}

/// An MCP endpoint's, which only `Tools::route` makes.
#[cfg(feature = "agent")]
impl AnswerKind for crate::agent::Endpoint {
    const PATCHES: bool = false;
}

impl<T: ?Sized + 'static> AnswerKind for Screen<T> {
    const PATCHES: bool = false;
}

#[cfg(feature = "json")]
impl<T: ?Sized + 'static> AnswerKind for Mixed<T> {
    const PATCHES: bool = true;
}

/// The kinds an answer `A` can say it is ([`Answer::Kind`]): [`AnyAnswer`] for any answer,
/// [`Patches`] only for `HtmlResult<Patches>` and `Public<..>` or `NoStore<..>` of it, the
/// answers only the `Req` methods that answer a patch make, and [`Screen<T>`] only for
/// `HtmlResult<Screen<T>>` and `Public<..>` or `NoStore<..>` of it, which only `Req::screen`
/// makes, given a `T`. Sealed, so a route that says `patches` or `data = T` can trust its
/// `get` handler's kind.
pub trait KindOf<A>: AnswerKind + sealed::KindOf<A> {
    /// The kind of `corten::Result<A>`.
    #[doc(hidden)]
    type InResult: KindOf<Result<A, Error>>;
    /// The kind of `Public<A>`.
    #[doc(hidden)]
    type InPublic: KindOf<Public<A>>
    where
        A: Shareable;
    /// The kind of `NoStore<A>`.
    #[doc(hidden)]
    type InNoStore: KindOf<NoStore<A>>;
}

impl<A> KindOf<A> for AnyAnswer {
    type InResult = AnyAnswer;
    type InPublic
        = AnyAnswer
    where
        A: Shareable;
    type InNoStore = AnyAnswer;
}

impl<A: sealed::ScreenAnswer<T>, T: ?Sized + 'static> KindOf<A> for Screen<T> {
    type InResult = Screen<T>;
    type InPublic
        = Screen<T>
    where
        A: Shareable;
    type InNoStore = Screen<T>;
}

#[cfg(feature = "json")]
impl<A: sealed::MixedAnswer<T>, T: ?Sized + 'static> KindOf<A> for Mixed<T> {
    type InResult = Mixed<T>;
    type InPublic
        = Mixed<T>
    where
        A: Shareable;
    type InNoStore = Mixed<T>;
}

impl<A: sealed::PatchAnswer> KindOf<A> for Patches {
    type InResult = Patches;
    type InPublic
        = Patches
    where
        A: Shareable;
    type InNoStore = Patches;
}

/// The rows ([`Answer::Rows`]) of an answer that is not a feed.
pub enum NotAFeed {}

/// A page, a patch or a redirect, as a whole response (status and headers too): what
/// [`Req::page`], [`Action::patch`](crate::Action::patch) and [`Req::redirect`] give. A cookie is
/// [`HtmlResponse::with_cookie`]; it derefs to the response for any other header of the
/// handler's own (`res.headers_mut().insert(..)`).
///
/// `For` is who the answer is for, read from where it goes: [`ForOne`], the visitor who asked
/// (an [`HtmlResult`]), or [`ForAll`], inside a [`Public`]. The methods that make one
/// take it from there, so a handler never names it.
///
/// `Kind` is what a request from the runtime ([`crate::Mode::Action`]) can get: [`AnyAnswer`], a
/// page, a patch or a redirect, or [`Patches`], a patch and nothing else, which only the
/// methods that answer one make. A handler names it in its return type, `HtmlResult<Patches>`,
/// for a route that says `patches` ([`crate::routes`]).
///
/// An app cannot make one but through those methods, so a patch answer is always built behind a
/// mode check: [`Req::action`]'s, or the one `invalid` and `invalid_with` make themselves
/// (docs/design.md#choice-plain-request-patch). It cannot construct one from a response:
///
/// ```compile_fail,E0624
/// use corten::{prelude::*, ForOne, HtmlResponse};
/// fn forged() -> HtmlResult<Patches> {
///     Ok(HtmlResponse::<ForOne, Patches>::new(todo!()))
/// }
/// ```
///
/// nor say a page it drew is a patch:
///
/// ```compile_fail,E0624
/// use corten::prelude::*;
/// fn retyped(req: &Req) -> HtmlResult<Patches> {
///     Ok(req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main></main></body></html> })?.of())
/// }
/// ```
pub struct HtmlResponse<For = ForOne, Kind = AnyAnswer>(pub(crate) Response, PhantomData<(For, Kind)>);

/// An answer for the visitor who asked: it may set a cookie. What [`HtmlResult`] holds.
pub struct ForOne;

/// An answer for everyone, inside a [`Public`]: a cache gives it to anyone, so it sets no
/// cookie, and [`HtmlResponse::with_cookie`] there does not compile.
pub struct ForAll;

/// An answer that may be a page, a patch or a redirect, whatever the request: what
/// [`HtmlResult`] is, and what [`Req::page`](crate::Req::page) and
/// [`Req::redirect`](crate::Req::redirect) make.
///
/// A handler's return type says which a patch-making method's answer is. One that hides it,
/// `Result<impl Answer<Inputs = AnyInputs>>`, does not (both kinds are such an answer), so a patch
/// made there names it after `For`:
///
/// ```
/// use corten::{answer::AnyInputs, prelude::*, Answer, AnyAnswer, ForOne};
///
/// #[derive(Route)]
/// #[route("/admin")]
/// struct Admin;
///
/// #[derive(Route)]
/// #[route("/admin/part")]
/// struct Part;
///
/// #[derive(Route)]
/// #[route("/admin/either")]
/// struct Either;
///
/// #[derive(Id)]
/// struct PartId;
///
/// async fn part(req: Req) -> corten::Result<impl Answer<Inputs = AnyInputs>> {
///     req.action().ok_or_else(corten::Error::not_found)?.patch::<ForOne, AnyAnswer>(html! { <p id={PartId}>"Saved"</p> })
/// }
///
/// async fn either(req: Req) -> corten::Result<impl Answer<Inputs = AnyInputs>> {
///     let part = html! { <p id={PartId}>"Saved"</p> };
///     req.patch_or::<ForOne, AnyAnswer, _, _>(part, || async {
///         req.page(html! { <html><head><title>"Saved"</title><Corten /></head><body><main>"Saved"</main></body></html> })
///     })
///     .await
/// }
///
/// let app = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<Part>(get(part)).route::<Either>(get(either)));
/// # let _ = app.router();
/// ```
///
/// Nor does its `Kind`, so a `get` of it named as [`crate::Methods`] (which is
/// `Methods<(), AnyAnswer>`) says the kind in the `impl`, `Kind = AnyAnswer`:
///
/// ```
/// use corten::{answer::AnyInputs, prelude::*, Answer, AnyAnswer, Methods};
///
/// #[derive(Route)]
/// #[route("/admin")]
/// struct Admin;
///
/// #[derive(Route)]
/// #[route("/admin/page")]
/// struct Page;
///
/// async fn page(req: Req) -> corten::Result<impl Answer<Inputs = AnyInputs, Kind = AnyAnswer>> {
///     req.page(html! { <html><head><title>"Admin"</title><Corten /></head><body><main>"Admin"</main></body></html> })
/// }
///
/// fn handlers() -> Methods {
///     get(page)
/// }
///
/// let app = App::new(Routes::new()).area::<Admin>(|admin| admin.route::<Page>(handlers()));
/// # let _ = app.router();
/// ```
pub struct AnyAnswer;

/// An answer that is a patch whenever the runtime asked ([`crate::Mode::Action`]), and the page
/// or a redirect only without JavaScript: `HtmlResult<Patches>`, which only
/// [`Action::patch`](crate::Action::patch), [`Action::patch_with_status`](crate::Action::patch_with_status),
/// [`Req::patch_or`](crate::Req::patch_or), [`Req::patch_or_with`](crate::Req::patch_or_with),
/// [`Req::invalid`](crate::Req::invalid) and [`Req::invalid_with`](crate::Req::invalid_with)
/// make. It is what the `get` handler of a
/// route that says `patches` returns, so the handler's answer to the runtime's read of a part of
/// a page ([`crate::ReadAgain::from`], [`crate::ReadAgain::now`]) is a patch. What answers before the handler (a stage, an
/// extractor such as a `Caller` that refuses someone signed out), a response the handler
/// replaces through `DerefMut`, and a handler that writes `req.mode` (to `Mode::Document`, say)
/// before `patch_or`, `invalid` or `invalid_with`, which then answer the mode it wrote, the page
/// or a redirect, as they do for any `HtmlResult` handler, are not checked:
///
/// ```
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/status", get = status, patches)]
///     pub struct Status;
/// }
///
/// #[derive(Id)]
/// struct StatusId;
///
/// async fn status(req: Req) -> HtmlResult<Patches> {
///     let part = html! { <p id={StatusId}>"Saved"</p> };
///     req.patch_or(part, || async {
///         req.page(html! { <html><head><title>"Status"</title><Corten /></head><body><main>"Saved"</main></body></html> })
///     })
///     .await
/// }
/// # let _ = App::new(url::router()).router();
/// ```
///
/// A page or a redirect would answer the runtime's read with something it cannot apply, so
/// either alone does not compile there: without JavaScript, it is `patch_or`'s other side.
///
/// ```compile_fail,E0308
/// use corten::prelude::*;
///
/// async fn status(req: Req) -> HtmlResult<Patches> {
///     req.page(html! { <html><head><title>"Status"</title><Corten /></head><body><main>"Saved"</main></body></html> })
/// }
/// ```
///
/// ```compile_fail,E0308
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/status", get = status, patches)]
///     pub struct Status;
/// }
///
/// async fn status(req: Req) -> HtmlResult<Patches> {
///     req.redirect(&url::Status)
/// }
/// # fn main() { let _ = url::router(); }
/// ```
pub struct Patches;

/// A screen whose data is `T`: what `Req::screen` (feature `json`) answers a data client
/// (`Accept: application/json`) with, `{"title", "data"}`, and the page otherwise. A handler names
/// it in its return type, `HtmlResult<Screen<SetListing>>`, for a route that says
/// `data = SetListing` ([`crate::routes`]), whose URL a script reads with `read()` from
/// `corten/read`, typed by the declaration `corten::types` writes for `SetListing`. Only
/// `req.screen` and `req.screen_with_status`, given a `T`, make one, so a route's data is what its
/// `get` handler answers (the examples are on `Req::screen`).
pub struct Screen<T: ?Sized>(PhantomData<fn(&T)>);

/// The kind of a handler's answer that is a patch for the runtime, a page for a browser without
/// JavaScript, and a screen of `T` for a data client (a route-derived MCP tool's call, whose
/// `tool_output` it can be): made by [`Req::patch_or_with_data`](crate::Req::patch_or_with_data),
/// which writes each side (its data side a [`Screen<T>`] from [`Req::screen`](crate::Req::screen)),
/// and by a refused submit ([`RefusingKind`]), which answers a data client its Problem Details.
/// A patch-making method answers no data, so it does not make one:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// struct Saved { ok: bool }
///
/// #[derive(Id)]
/// struct SavedId;
///
/// async fn save(req: Req) -> HtmlResult<Mixed<Saved>> {
///     let page = || async { req.page(html! { <html><head><title>"Saved"</title><Corten /></head><body><main>"Saved"</main></body></html> }) };
///     req.patch_or(html! { <p id={SavedId}>"Saved"</p> }, page).await
/// }
/// ```
///
/// (with the data side written, it compiles:)
///
/// ```
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// struct Saved { ok: bool }
///
/// #[derive(Id)]
/// struct SavedId;
///
/// async fn save(req: Req) -> HtmlResult<Mixed<Saved>> {
///     let doc = || html! { <html><head><title>"Saved"</title><Corten /></head><body><main>"Saved"</main></body></html> };
///     req.patch_or_with_data(
///         |action| async move { action.patch(html! { <p id={SavedId}>"Saved"</p> }) },
///         || async { req.page(doc()) },
///         || async { req.screen(&Saved { ok: true }, doc()) },
///     )
///     .await
/// }
/// ```
///
/// Nor does `req.screen` alone, which answers a whole page to the runtime's read while `Mixed`
/// says that read gets a patch:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// struct Saved { ok: bool }
///
/// async fn save(req: Req) -> HtmlResult<Mixed<Saved>> {
///     req.screen(&Saved { ok: true }, html! { <html><head><title>"Saved"</title><Corten /></head><body><main>"Saved"</main></body></html> })
/// }
/// ```
///
/// A route that says `data = T` takes a `get` that answers a [`Screen<T>`], not a `Mixed<T>`: such
/// a `get` answers a screen, never a patch the runtime applies (a route says `data` or `patches`,
/// not both).
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// pub struct Saved { ok: bool }
///
/// #[derive(Id)]
/// struct SavedId;
///
/// #[corten::routes]
/// pub mod url {
///     #[route("/saved", get = saved, data = Saved)]
///     pub struct Shown;
/// }
///
/// async fn saved(req: Req) -> HtmlResult<Mixed<Saved>> {
///     let doc = || html! { <html><head><title>"Saved"</title><Corten /></head><body><main>"Saved"</main></body></html> };
///     req.patch_or_with_data(
///         |action| async move { action.patch(html! { <p id={SavedId}>"Saved"</p> }) },
///         || async { req.page(doc()) },
///         || async { req.screen(&Saved { ok: true }, doc()) },
///     )
///     .await
/// }
///
/// fn main() {
///     let _ = url::router();
/// }
/// ```
#[cfg(feature = "json")]
pub struct Mixed<T: ?Sized>(PhantomData<fn(&T)>);

/// The kinds `Req::screen` answers as, given data of type `U`:
/// [`AnyAnswer`], for a handler that returns `HtmlResult`, and [`Screen<T>`], for one whose route
/// says `data = T`, given a `T` or a reference to one or a `Box`, `Rc` or `Arc` of one, whose
/// JSON is the `T`'s. Sealed.
pub trait ScreenKind<U: ?Sized>: sealed::Kind {}
impl<U: ?Sized> ScreenKind<U> for AnyAnswer {}
impl<T: ?Sized, U: ?Sized + sealed::DataOf<T>> ScreenKind<U> for Screen<T> {}

/// The kinds the methods that answer a patch make ([`Action::patch`](crate::Action::patch),
/// [`Action::patch_with_status`](crate::Action::patch_with_status), [`Req::patch_or`](crate::Req::patch_or),
/// [`Req::patch_or_with`](crate::Req::patch_or_with),
/// [`Req::invalid`](crate::Req::invalid), [`Req::invalid_with`](crate::Req::invalid_with)):
/// [`AnyAnswer`] and [`Patches`]. Not [`Screen<T>`], which only `Req::screen`, given a `T`,
/// makes: a patch, a redirect or another value's screen in `patch_or`'s other side would answer
/// a script's `read()` with something other than the route's data. Sealed.
///
/// Each answers a handler that returns `HtmlResult`:
///
#[cfg_attr(feature = "json", doc = "```")]
#[cfg_attr(not(feature = "json"), doc = "```ignore")]
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// pub struct Order { id: String }
/// #[derive(Id)]
/// struct PartId;
///
/// async fn patch(req: Req) -> HtmlResult {
///     req.action().ok_or_else(corten::Error::not_found)?.patch(html! { <p id={PartId}>"Saved"</p> })
/// }
/// async fn patch_with_status(req: Req) -> HtmlResult {
///     req.action().ok_or_else(corten::Error::not_found)?.patch_with_status(corten::http::StatusCode::ACCEPTED, html! { <p id={PartId}>"Saved"</p> })
/// }
/// async fn patch_or(req: Req) -> HtmlResult {
///     let order = Order { id: "7".into() };
///     req.patch_or(html! { <p id={PartId}>"Saved"</p> }, || async {
///         req.screen(&order, html! { <html><head><title>"Set"</title><Corten /></head><body><main>"Set"</main></body></html> })
///     })
///     .await
/// }
/// async fn patch_or_redirect(req: Req) -> HtmlResult {
///     req.patch_or(html! { <p id={PartId}>"Saved"</p> }, || async { req.redirect(&corten::Local::parse("/").unwrap()) }).await
/// }
/// async fn invalid(req: Req, errors: Errors) -> HtmlResult {
///     req.invalid(&errors, html! { <p id={PartId}>"Refused"</p> }, || async { req.page(html! { <html><head><title>"Set"</title><Corten /></head><body><main>"Set"</main></body></html> }) }).await
/// }
/// async fn invalid_with(req: Req, errors: Errors) -> HtmlResult {
///     req.invalid_with(
///         &errors,
///         |form| async move { form.draw(html! { <p id={PartId}>"Refused"</p> }) },
///         || async { req.page(html! { <html><head><title>"Set"</title><Corten /></head><body><main>"Set"</main></body></html> }) },
///     )
///     .await
/// }
/// ```
///
/// None of them compiles where the handler says its answer is a screen: not a patch,
#[cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#[cfg_attr(not(feature = "json"), doc = "```ignore")]
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// pub struct SetListing { name: String }
/// #[derive(ToJson)]
/// pub struct Order { id: String }
/// #[derive(Id)]
/// struct PartId;
///
/// async fn set(req: Req) -> HtmlResult<corten::Screen<SetListing>> {
///     req.action().ok_or_else(corten::Error::not_found)?.patch(html! { <p id={PartId}>"Saved"</p> })
/// }
/// ```
///
/// nor one with a status,
///
#[cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#[cfg_attr(not(feature = "json"), doc = "```ignore")]
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// pub struct SetListing { name: String }
/// #[derive(ToJson)]
/// pub struct Order { id: String }
/// #[derive(Id)]
/// struct PartId;
///
/// async fn set(req: Req) -> HtmlResult<corten::Screen<SetListing>> {
///     req.action().ok_or_else(corten::Error::not_found)?.patch_with_status(corten::http::StatusCode::ACCEPTED, html! { <p id={PartId}>"Saved"</p> })
/// }
/// ```
///
/// nor `patch_or` with another value's screen on its other side,
///
#[cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#[cfg_attr(not(feature = "json"), doc = "```ignore")]
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// pub struct SetListing { name: String }
/// #[derive(ToJson)]
/// pub struct Order { id: String }
/// #[derive(Id)]
/// struct PartId;
///
/// async fn set(req: Req) -> HtmlResult<corten::Screen<SetListing>> {
///     let order = Order { id: "7".into() };
///     req.patch_or(html! { <p id={PartId}>"Saved"</p> }, || async {
///         req.screen(&order, html! { <html><head><title>"Set"</title><Corten /></head><body><main>"Set"</main></body></html> })
///     })
///     .await
/// }
/// ```
///
/// or a redirect there,
///
#[cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#[cfg_attr(not(feature = "json"), doc = "```ignore")]
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// pub struct SetListing { name: String }
/// #[derive(ToJson)]
/// pub struct Order { id: String }
/// #[derive(Id)]
/// struct PartId;
///
/// async fn set(req: Req) -> HtmlResult<corten::Screen<SetListing>> {
///     req.patch_or(html! { <p id={PartId}>"Saved"</p> }, || async { req.redirect(&corten::Local::parse("/").unwrap()) }).await
/// }
/// ```
///
/// nor a refusal,
///
#[cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#[cfg_attr(not(feature = "json"), doc = "```ignore")]
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// pub struct SetListing { name: String }
/// #[derive(ToJson)]
/// pub struct Order { id: String }
/// #[derive(Id)]
/// struct PartId;
///
/// async fn set(req: Req, errors: Errors) -> HtmlResult<corten::Screen<SetListing>> {
///     req.invalid(&errors, html! { <p id={PartId}>"Refused"</p> }, || async { req.page(html! { <html><head><title>"Set"</title><Corten /></head><body><main>"Set"</main></body></html> }) }).await
/// }
/// ```
///
/// nor one whose form needs a read.
///
#[cfg_attr(feature = "json", doc = "```compile_fail,E0277")]
#[cfg_attr(not(feature = "json"), doc = "```ignore")]
/// use corten::prelude::*;
///
/// #[derive(ToJson)]
/// pub struct SetListing { name: String }
/// #[derive(ToJson)]
/// pub struct Order { id: String }
/// #[derive(Id)]
/// struct PartId;
///
/// async fn set(req: Req, errors: Errors) -> HtmlResult<corten::Screen<SetListing>> {
///     req.invalid_with(
///         &errors,
///         |form| async move { form.draw(html! { <p id={PartId}>"Refused"</p> }) },
///         || async { req.page(html! { <html><head><title>"Set"</title><Corten /></head><body><main>"Set"</main></body></html> }) },
///     )
///     .await
/// }
/// ```
///
/// Code of the app's own that is generic over the kind and calls one of them names this bound
/// (before `Screen<T>`, those methods took any kind):
///
/// ```
/// use corten::{answer::PatchingKind, prelude::*, Action, ForOne, HtmlResponse};
///
/// #[derive(Id)]
/// struct PartId;
///
/// fn saved<K: PatchingKind>(action: Action<'_>) -> corten::Result<HtmlResponse<ForOne, K>> {
///     action.patch(html! { <p id={PartId}>"Saved"</p> })
/// }
///
/// async fn save(req: Req) -> HtmlResult<Patches> {
///     saved(req.action().ok_or_else(corten::Error::not_found)?)
/// }
/// ```
///
/// and with any other bound does not compile:
///
/// ```compile_fail,E0277
/// use corten::{answer::AnswerKind, prelude::*, Action, ForOne, HtmlResponse};
///
/// #[derive(Id)]
/// struct PartId;
///
/// fn saved<K: AnswerKind>(action: Action<'_>) -> corten::Result<HtmlResponse<ForOne, K>> {
///     action.patch(html! { <p id={PartId}>"Saved"</p> })
/// }
/// ```
#[diagnostic::on_unimplemented(
    message = "a patch-making method cannot answer as `{Self}`: only req.screen, given the route's data, makes a `Screen<..>`",
    label = "this answer is said to be `{Self}`",
    note = "answer the data with req.screen(&data, page), or return `HtmlResult` (or `HtmlResult<Patches>`) from a handler whose route does not say `data`"
)]
pub trait PatchingKind: RefusingKind {}
impl PatchingKind for AnyAnswer {}
impl PatchingKind for Patches {}

/// The kinds a refused submit answers as ([`Req::invalid`](crate::Req::invalid),
/// [`Req::invalid_with`](crate::Req::invalid_with)): each kind a patch-making method makes
/// ([`PatchingKind`]), and [`Mixed<T>`] (feature `json`), since a data client is answered the
/// refusal's Problem Details, not data, so a handler whose success is
/// [`Req::patch_or_with_data`](crate::Req::patch_or_with_data) refuses with them too.
#[diagnostic::on_unimplemented(
    message = "a refused submit cannot answer as `{Self}`: only req.screen, given the route's data, makes a `Screen<..>`",
    label = "this answer is said to be `{Self}`",
    note = "answer the data with req.screen(&data, page), or return `HtmlResult` (or `HtmlResult<Patches>`, or `HtmlResult<Mixed<T>>`) from a handler whose route does not say `data`"
)]
pub trait RefusingKind: sealed::Kind {}
impl RefusingKind for AnyAnswer {}
impl RefusingKind for Patches {}
#[cfg(feature = "json")]
impl<T: ?Sized> RefusingKind for Mixed<T> {}

/// Who an answer that sets a cookie can be for: [`ForOne`] alone.
#[diagnostic::on_unimplemented(
    message = "a `Public` answer is the same for everyone, so it cannot set a cookie",
    label = "this answer is `Public`",
    note = "return a private answer (`HtmlResult`) to set a cookie; a cache would give the cookie to everyone"
)]
pub trait SetsCookies: sealed::Sealed {}

impl SetsCookies for ForOne {}

pub(crate) mod sealed {
    #[cfg(feature = "json")]
    use super::Mixed;
    use super::{AnyAnswer, Error, HtmlResponse, NoStore, Patches, Public, Screen, Shareable};

    pub trait Sealed {}
    impl Sealed for super::ForOne {}

    /// What [`super::Anonymous::KEYED`] says. Only Corten can name it, so only Corten's own
    /// inputs say yes.
    pub struct Keyed(pub(crate) bool);

    /// What [`super::Answer::WHOLE`] says. Only Corten can name it, so only Corten's own answers
    /// say yes.
    pub struct Whole(pub(crate) bool);

    /// What [`super::Answer::STANDALONE`] says. Only Corten can name it, so only Corten's own answers
    /// say other than what they keep.
    pub struct Standalone(pub(crate) bool);

    /// Fixed wire types for a native read. No app can promise this of its own answer.
    #[derive(Clone, Copy)]
    pub enum Read {
        Ordinary,
        #[cfg(feature = "json")]
        Json,
        Text,
    }

    /// What `IntoResponse::may_share` says. Only Corten can name it, so only Corten's own types
    /// say no.
    pub struct MayShare(pub(crate) bool);

    /// What `ToJson::__into_response` gives, the response `Json` sends. Only Corten can name it,
    /// so a `ToJson` of the app's own writes its value and no more: no whole response of its own
    /// (a `Public` one it converted) from a `Json<T>` route, whose handler is not watched.
    #[cfg(feature = "json")]
    pub struct JsonBody(pub(crate) crate::response::Response);

    impl MayShare {
        /// A type of Corten's that is never [`Public`].
        pub(crate) const NO: Self = MayShare(false);
        /// Either of two answers may be.
        pub(crate) const fn either(one: Self, other: Self) -> Self {
            MayShare(one.0 || other.0)
        }
    }

    pub trait Kind {}
    impl Kind for AnyAnswer {}
    impl Kind for Patches {}
    #[cfg(feature = "agent")]
    impl Kind for crate::agent::Endpoint {}
    impl<T: ?Sized> Kind for Screen<T> {}
    #[cfg(feature = "json")]
    impl<T: ?Sized> Kind for Mixed<T> {}

    pub trait KindOf<A> {}
    impl<A> KindOf<A> for AnyAnswer {}
    impl<A: PatchAnswer> KindOf<A> for Patches {}
    impl<A: ScreenAnswer<T>, T: ?Sized> KindOf<A> for Screen<T> {}
    #[cfg(feature = "json")]
    impl<A: MixedAnswer<T>, T: ?Sized> KindOf<A> for Mixed<T> {}

    /// An answer that is a screen of `T`: the answers whose [`super::Answer::Kind`] can be
    /// [`Screen<T>`] ([`super::KindOf`]). Only Corten's: `Req::screen` makes the first.
    #[diagnostic::on_unimplemented(
        message = "`{Self}` cannot say `Kind = Screen<{T}>`: only req.screen's answers can",
        label = "this answer says `Kind = Screen<..>`",
        note = "only `HtmlResult<Screen<T>>` (and `Public<..>` or `NoStore<..>` of it), which req.screen and req.screen_with_status make, is a screen of T; an answer type of the app's own says `type Kind = AnyAnswer;`"
    )]
    pub trait ScreenAnswer<T: ?Sized> {}
    impl<For, T: ?Sized> ScreenAnswer<T> for HtmlResponse<For, Screen<T>> {}
    impl<A: ScreenAnswer<T>, T: ?Sized> ScreenAnswer<T> for Result<A, Error> {}
    impl<A: ScreenAnswer<T> + Shareable, T: ?Sized> ScreenAnswer<T> for Public<A> {}
    impl<A: ScreenAnswer<T>, T: ?Sized> ScreenAnswer<T> for NoStore<A> {}

    #[cfg(feature = "json")]
    pub trait MixedAnswer<T: ?Sized> {}
    #[cfg(feature = "json")]
    impl<For, T: ?Sized> MixedAnswer<T> for HtmlResponse<For, Mixed<T>> {}
    #[cfg(feature = "json")]
    impl<A: MixedAnswer<T>, T: ?Sized> MixedAnswer<T> for Result<A, Error> {}
    #[cfg(feature = "json")]
    impl<A: MixedAnswer<T> + Shareable, T: ?Sized> MixedAnswer<T> for Public<A> {}
    #[cfg(feature = "json")]
    impl<A: MixedAnswer<T>, T: ?Sized> MixedAnswer<T> for NoStore<A> {}

    /// A value whose JSON is a `T`'s: the `T` itself, a reference to it, or a `Box`, `Rc` or
    /// `Arc` of it (`ToJson` writes each as the `T` it holds), which `req.screen` takes for a
    /// screen of `T` (`super::ScreenKind`). Only these: a type of the app's own could write other
    /// JSON.
    pub trait DataOf<T: ?Sized> {}
    impl<T: ?Sized> DataOf<T> for T {}
    impl<T: ?Sized> DataOf<T> for &T {}
    impl<T: ?Sized> DataOf<T> for &mut T {}
    impl<T: ?Sized> DataOf<T> for Box<T> {}
    impl<T: ?Sized> DataOf<T> for std::rc::Rc<T> {}
    impl<T: ?Sized> DataOf<T> for std::sync::Arc<T> {}

    /// An answer that is a patch whenever the runtime asked: the answers whose
    /// [`super::Answer::Kind`] can be [`Patches`] ([`super::KindOf`]). Only Corten's.
    #[diagnostic::on_unimplemented(
        message = "`{Self}` cannot say `Kind = Patches`: only Corten's patch answers can",
        label = "this answer says `Kind = Patches`",
        note = "only `HtmlResult<Patches>` (and `Public<..>` or `NoStore<..>` of it), which action.patch, action.patch_with_status, req.patch_or, req.patch_or_with, req.invalid and req.invalid_with make, is a patch whenever the runtime asked; an answer type of the app's own says `type Kind = AnyAnswer;`"
    )]
    pub trait PatchAnswer {}
    impl<For> PatchAnswer for HtmlResponse<For, Patches> {}
    impl<A: PatchAnswer> PatchAnswer for Result<A, Error> {}
    impl<A: PatchAnswer + Shareable> PatchAnswer for Public<A> {}
    impl<A: PatchAnswer> PatchAnswer for NoStore<A> {}

    /// The kind of an answer that is a patch whenever the runtime asked: [`Patches`], which
    /// only a [`PatchAnswer`] can say. What the `get` handler of a route that says `patches`
    /// returns, checked by its routes module on its [`super::Answer::Kind`], the same kind a
    /// mount reads, so the two checks agree (`docs/design.md#choice-patch-routes`).
    #[diagnostic::on_unimplemented(
        message = "the route says `patches`, and its get handler's answer may answer the runtime's read with a page or a redirect (its kind is `{Self}`, not `Patches`)",
        label = "this handler",
        note = "return `HtmlResult<Patches>`, which only action.patch, action.patch_with_status, req.patch_or, req.patch_or_with, req.invalid and req.invalid_with make, with the page (or a redirect) in patch_or's or patch_or_with's other side for a browser without JavaScript; or leave `patches` out of the route if nothing reads it as a patch (ReadAgain::from, ReadAgain::now)"
    )]
    pub trait PatchKind {}
    impl PatchKind for Patches {}

    pub trait Immutable {}
    impl Immutable for super::Media {}
    impl Immutable for Result<super::Media, super::Error> {}
}

impl<For, Kind> HtmlResponse<For, Kind> {
    pub(crate) fn new(res: Response) -> Self {
        HtmlResponse(res, PhantomData)
    }

    /// The same answer, said to be of another kind: for the `Req` methods whose answer is a patch
    /// in [`crate::Mode::Action`] and the page their caller drew otherwise.
    pub(crate) fn of<K>(self) -> HtmlResponse<For, K> {
        HtmlResponse(self.0, PhantomData)
    }

    /// The page's own value for a [`crate::LayoutRead`] its layout draws, drawn in place of the
    /// read's: a cart page that has read the cart gives the count, so a full load does not wait
    /// for the read (which its [`crate::LayoutRead::start`] can skip for that page).
    ///
    /// ```
    /// # use std::future::Future;
    /// # use corten::{http::request::Parts, prelude::*, LayoutRead};
    /// # struct CartCount;
    /// # impl LayoutRead for CartCount {
    /// #     type Value = Option<u32>;
    /// #     fn start(&self, _: &Parts) -> Option<impl Future<Output = Option<u32>> + Send + 'static> { Some(async { None }) }
    /// #     fn view(count: &Option<u32>) -> impl Render + '_ { html! { if let Some(count) = count { <span>{*count}</span> } } }
    /// # }
    /// fn cart_page(req: &Req, lines: &[u32]) -> HtmlResult {
    ///     # let page = html! { <html><head><title>"Cart"</title><Corten /></head><body>{later::<CartCount>()}<main></main></body></html> };
    ///     Ok(req.page(page)?.give::<CartCount>(Some(lines.len() as u32)))
    /// }
    /// # let _ = cart_page;
    /// ```
    pub fn give<T: crate::LayoutRead>(mut self, value: T::Value) -> Self {
        let given = self.0.extensions_mut().get_or_insert_default::<crate::layout::Given>();
        given.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((std::any::TypeId::of::<T>(), Box::new(value)));
        self
    }
}

impl<For: SetsCookies, Kind> HtmlResponse<For, Kind> {
    /// The answer with a `Set-Cookie` header, built by [`SetCookie`](crate::security::cookie::SetCookie)
    /// so its safe flags are the default: `Ok(req.redirect(&url::Home)?.with_cookie(SetCookie::new("session", &token)))`.
    /// Each call adds one; an answer that sets a cookie is never stored by a shared cache. This is
    /// the way to set one: never append a `Set-Cookie` header by hand.
    ///
    /// ```
    /// use corten::{prelude::*, security::cookie::SetCookie};
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/", get = home)]
    ///     pub struct Home;
    ///
    ///     #[route("/sign-out", post = sign_out)]
    ///     pub struct SignOut;
    /// }
    ///
    /// # async fn home(req: Req) -> HtmlResult {
    /// #     req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main>"Home"</main></body></html> })
    /// # }
    /// async fn sign_out(req: Req) -> HtmlResult {
    ///     Ok(req.redirect(&url::Home)?.with_cookie(SetCookie::remove("session")))
    /// }
    /// # let _ = App::new(url::router()).router();
    /// ```
    ///
    /// A [`Public`] answer is the same for everyone, so setting a cookie on one does not compile:
    ///
    /// ```compile_fail,E0277
    /// use std::time::Duration;
    /// use corten::{prelude::*, security::cookie::SetCookie};
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/", get = home)]
    ///     pub struct Home;
    /// }
    ///
    /// async fn home(req: Req) -> Public<HtmlResult> {
    ///     let page = req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main>"Home"</main></body></html> });
    ///     Public::new(Duration::from_secs(60), page.map(|page| page.with_cookie(SetCookie::new("seen", "1"))))
    /// }
    /// # fn main() { let _ = url::router(); }
    /// ```
    #[must_use]
    pub fn with_cookie(mut self, cookie: crate::security::cookie::SetCookie) -> Self {
        self.0.headers_mut().append(http::header::SET_COOKIE, cookie.header());
        self
    }
}

impl<For, Kind> IntoResponse for HtmlResponse<For, Kind> {
    // Its `DerefMut` lets a handler put any response in its place, a `Public` one it converted
    // among them (`*page = Public::new(..).into_response()`): watched as that one is.
    #[inline]
    fn may_share() -> sealed::MayShare {
        sealed::MayShare(true)
    }

    fn into_response(self) -> Response {
        self.0
    }
}

impl<For, Kind> Deref for HtmlResponse<For, Kind> {
    type Target = Response;

    fn deref(&self) -> &Response {
        &self.0
    }
}

impl<For, Kind> DerefMut for HtmlResponse<For, Kind> {
    fn deref_mut(&mut self) -> &mut Response {
        &mut self.0
    }
}

impl Answer for HtmlResponse<ForOne, AnyAnswer> {
    const FORMAT: Format = Format::Html;
    const PAGE: bool = true;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

/// Without JavaScript it is still the page (`patch_or`'s other side), so the route starts the
/// layout's reads as any page route does.
impl Answer for HtmlResponse<ForOne, Patches> {
    const FORMAT: Format = Format::Html;
    const PAGE: bool = true;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = Patches;
}

/// A screen: the page for a browser, its data for a data client ([`Screen`]).
impl<T: ?Sized + 'static> Answer for HtmlResponse<ForOne, Screen<T>> {
    const FORMAT: Format = Format::Html;
    const PAGE: bool = true;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = Screen<T>;
}

#[cfg(feature = "json")]
impl<T: ?Sized + 'static> Answer for HtmlResponse<ForOne, Mixed<T>> {
    const FORMAT: Format = Format::Html;
    const PAGE: bool = true;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = Mixed<T>;
}

/// An answer that can be [`Public`], and what it is there: the same answer, made for everyone.
/// An [`HtmlResult`] becomes a `Result<HtmlResponse<ForAll>>`, so the `Req` methods that make
/// it make it for everyone and it cannot set a cookie; an answer that cannot set one (text, JSON,
/// a [`Relay`]) stays itself. An answer type of the app's own implements it (with
/// [`ForEveryone`] for `ForAll`) only when it sets no cookie.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be `Public`",
    note = "a `Public` answer is a page, a patch or a redirect (`HtmlResult`), `JsonResult<T>`, text, a status, a `Relay`, `Media`, a `PageOr` of either, a live stream or a feed"
)]
pub trait Shareable {
    /// The answer as [`Public::new`] takes it.
    type ForAll: ForEveryone<Named = Self>;
}

/// An answer made for everyone, as [`Public::new`] takes it, and the answer type a handler
/// names for it (`Named`): `Result<HtmlResponse<ForAll>>` is named `HtmlResult`. Lets
/// `Public::new(age, answer)` find its type from `answer` where no return type says it (a
/// closure).
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not an answer made for everyone, so it cannot be `Public`",
    note = "a page made for one visitor (`HtmlResult`) cannot be: make it in the handler that returns `Public<HtmlResult>`, or have a helper return `corten::Result<HtmlResponse<For>>` for any `For`; a `Public` answer is a page, a patch or a redirect, `JsonResult<T>`, text, a status, a `Relay`, `Media`, a `PageOr` of either, a live stream or a feed"
)]
pub trait ForEveryone: IntoResponse {
    /// The answer type a handler names: `Public<Self::Named>`.
    type Named: Shareable;

    /// Itself, as the type `Public<Self::Named>` holds (the same type, named another way).
    #[doc(hidden)]
    fn for_all(self) -> <Self::Named as Shareable>::ForAll;
}

// One impl for every `Kind`, so `Public::new(age, action.patch(..))` finds its `For` and `Kind` from
// the handler's `Public<HtmlResult>` (or `Public<HtmlResult<Patches>>`): with one impl per kind,
// `For` stays open and the call needs a turbofish.
impl<Kind> ForEveryone for HtmlResponse<ForAll, Kind>
where
    HtmlResponse<ForOne, Kind>: Shareable<ForAll = Self>,
{
    type Named = HtmlResponse<ForOne, Kind>;

    fn for_all(self) -> Self {
        self
    }
}

impl<A: ForEveryone> ForEveryone for Result<A, Error> {
    type Named = Result<A::Named, Error>;

    fn for_all(self) -> Result<<A::Named as Shareable>::ForAll, Error> {
        self.map(A::for_all)
    }
}

#[cfg(feature = "json")]
impl<A: ForEveryone> ForEveryone for std::result::Result<A, JsonError> {
    type Named = std::result::Result<A::Named, JsonError>;

    fn for_all(self) -> std::result::Result<<A::Named as Shareable>::ForAll, JsonError> {
        self.map(A::for_all)
    }
}

/// An answer that is itself everywhere: it sets no cookie.
macro_rules! for_everyone {
    ($($ty:ty),* $(,)?) => {$(
        impl ForEveryone for $ty {
            type Named = Self;

            fn for_all(self) -> Self {
                self
            }
        }
        impl Shareable for $ty {
            type ForAll = Self;
        }
    )*};
}

for_everyone!(&'static str, String, StatusCode, Relay, Media, LiveResponse);

#[cfg(feature = "feed")]
impl<T> ForEveryone for corten_feed::FeedResponse<T> {
    type Named = Self;

    fn for_all(self) -> Self {
        self
    }
}

#[cfg(feature = "feed")]
impl<T> Shareable for corten_feed::FeedResponse<T> {
    type ForAll = Self;
}

impl Shareable for HtmlResponse<ForOne, AnyAnswer> {
    type ForAll = HtmlResponse<ForAll, AnyAnswer>;
}

impl Shareable for HtmlResponse<ForOne, Patches> {
    type ForAll = HtmlResponse<ForAll, Patches>;
}

impl<T: ?Sized> Shareable for HtmlResponse<ForOne, Screen<T>> {
    type ForAll = HtmlResponse<ForAll, Screen<T>>;
}

#[cfg(feature = "json")]
impl<T: ?Sized> Shareable for HtmlResponse<ForOne, Mixed<T>> {
    type ForAll = HtmlResponse<ForAll, Mixed<T>>;
}

impl<A: Shareable> Shareable for Result<A, Error> {
    type ForAll = Result<A::ForAll, Error>;
}

#[cfg(feature = "json")]
impl<A: Shareable> Shareable for std::result::Result<A, JsonError> {
    type ForAll = std::result::Result<A::ForAll, JsonError>;
}

#[cfg(feature = "json")]
impl<T: crate::json::ToJson> Shareable for crate::Json<T> {
    type ForAll = Self;
}

#[cfg(feature = "json")]
impl<T: crate::json::ToJson> ForEveryone for crate::Json<T> {
    type Named = Self;

    fn for_all(self) -> Self {
        self
    }
}

/// What a page handler returns: `async fn item(req: Req) -> HtmlResult`. A failure is the app's
/// error page for a browser. `HtmlResult<Patches>` is one made only by the `Req` methods that
/// answer a patch when the runtime asks ([`Patches`]), for the `get` of a route that says
/// `patches`.
pub type HtmlResult<Kind = AnyAnswer> = crate::Result<HtmlResponse<ForOne, Kind>>;

/// What a JSON handler returns: `async fn price(..) -> JsonResult<Quote>`. Every failure of the
/// route, a path or body that does not parse included, is JSON. Its error is a [`JsonError`], so
/// the handler `?`s its input's field errors (a 422 with the fields) next to any other error.
#[cfg(feature = "json")]
pub type JsonResult<T> = std::result::Result<crate::Json<T>, JsonError>;

/// A JSON answer with a status or a cookie of its own, made from [`crate::Json`]:
/// `Json(started).with_status(StatusCode::ACCEPTED)`, `Json(session).with_cookie(cookie)`. Its
/// handler returns `Result<JsonResponse, JsonError>` where one that answers `200` with no cookie
/// returns [`JsonResult<T>`]. The value is written when it is made, with the same headers as any
/// JSON answer; it derefs to the response for any other header of the handler's own. One made
/// from a [`Relay`] (`relay.into()`, below) stays the upstream's: its status, headers and body.
///
/// A status here is the app's own answer, body and all: `503 {"error":"No forecast yet"}` reaches
/// the client as written. A failure (`Err`) is answered as every failure of a JSON route is, a
/// Problem Details document (`application/problem+json`, `{"title","status","detail"}`), except
/// a refusal in the app's own shape, `Err(answer)?` ([`JsonError::Own`]), which is answered as
/// written, and a failure on a route that says `unstaged` outside an API's prefix, which has no
/// stage to shape it and sends the status's reason as plain text. A refusal (a 4xx or 5xx of the app's) is that `Err`; `Ok` is for the route's answers
/// and another server's passed on.
///
/// ```
/// use corten::{http::StatusCode, json::Raw, prelude::*, security::cookie::SetCookie, JsonError, JsonResponse};
///
/// #[derive(ToJson)]
/// struct Started { ok: bool }
///
/// #[derive(ToJson)]
/// struct Problem { error: &'static str }
///
/// async fn refresh() -> Result<JsonResponse, JsonError> {
///     Ok(Json(Started { ok: true }).with_status(StatusCode::ACCEPTED))
/// }
///
/// async fn capacity(State(forecast): State<Option<Raw>>) -> Result<JsonResponse, JsonError> {
///     match forecast {
///         Some(doc) => Ok(Json(doc).into()),
///         None => Err(Json(Problem { error: "No capacity forecast yet" }).with_status(StatusCode::SERVICE_UNAVAILABLE).into()),
///     }
/// }
///
/// async fn sign_in() -> Result<JsonResponse, JsonError> {
///     let token = "c2Vzc2lvbg";
///     Ok(Json(Started { ok: true }).with_cookie(SetCookie::try_new("session", token)?))
/// }
/// # let _ = (refresh, capacity, sign_in);
/// ```
///
/// A cookie is a [`SetCookie`](crate::security::cookie::SetCookie), so its safe flags are the
/// default; text does not compile:
///
/// ```compile_fail,E0308
/// use corten::prelude::*;
///
/// let _ = Json(1).with_cookie("session=abc");
/// ```
///
/// It answers the visitor who asked, so it is never a [`Public`] answer: a cache would give its
/// cookie to everyone. A public JSON answer is a [`JsonResult<T>`], held bytes included
/// (`Public<JsonResult<Raw>>`), whose refusal may be a `JsonResponse`: a refusal is never
/// shared, and one that sets a cookie is private.
///
/// ```compile_fail,E0277
/// use std::time::Duration;
/// use corten::{prelude::*, JsonError, JsonResponse};
///
/// async fn rates() -> Public<Result<JsonResponse, JsonError>> {
///     let answer: Result<JsonResponse, JsonError> = Ok(Json(1).into());
///     Public::new(Duration::from_secs(60), answer)
/// }
/// ```
#[cfg(feature = "json")]
pub struct JsonResponse(Response);

/// Its status and type, not its headers: a cookie it sets (a session) stays out of logs.
#[cfg(feature = "json")]
impl std::fmt::Debug for JsonResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JsonResponse")
            .field("status", &self.0.status())
            .field("content_type", &self.0.headers().get(http::header::CONTENT_TYPE))
            .finish_non_exhaustive()
    }
}

#[cfg(feature = "json")]
impl JsonResponse {
    /// The answer with `status`. A status that has no body (`204`, `304`, a `1xx`) is not one
    /// for a JSON answer: a debug build panics, where a bare `StatusCode` answer is the way.
    #[must_use]
    #[track_caller]
    pub fn with_status(mut self, status: StatusCode) -> Self {
        debug_assert!(
            !(status.is_informational()
                || matches!(status, StatusCode::NO_CONTENT | StatusCode::RESET_CONTENT | StatusCode::NOT_MODIFIED)),
            "corten: {status} has no body, so it is not a JSON answer's status; answer with the StatusCode itself"
        );
        *self.0.status_mut() = status;
        self
    }

    /// The answer with a `Set-Cookie` header, as [`HtmlResponse::with_cookie`]: each call adds
    /// one, and an answer that sets a cookie is never stored by a shared cache. Never append a
    /// `Set-Cookie` header by hand.
    #[must_use]
    pub fn with_cookie(mut self, cookie: crate::security::cookie::SetCookie) -> Self {
        self.0.headers_mut().append(http::header::SET_COOKIE, cookie.header());
        self
    }
}

#[cfg(feature = "json")]
impl<T: crate::json::ToJson> crate::Json<T> {
    /// This value answered with `status`: [`JsonResponse::with_status`].
    #[must_use]
    #[track_caller]
    pub fn with_status(self, status: StatusCode) -> JsonResponse {
        JsonResponse::from(self).with_status(status)
    }

    /// This value answered with a cookie: [`JsonResponse::with_cookie`].
    #[must_use]
    pub fn with_cookie(self, cookie: crate::security::cookie::SetCookie) -> JsonResponse {
        JsonResponse::from(self).with_cookie(cookie)
    }
}

#[cfg(feature = "json")]
impl<T: crate::json::ToJson> From<crate::Json<T>> for JsonResponse {
    fn from(json: crate::Json<T>) -> Self {
        JsonResponse(json.into_response())
    }
}

/// Another server's answer, in a JSON route that answers some requests itself and passes the rest
/// on (a route moved off another service a part at a time, a cache in front of an upstream):
/// `Ok(relay.into())`. It stays the upstream's answer, as a [`Relay`] is anywhere: never
/// compressed by the app, and its failure status passed on with its body rather than written as
/// the route's JSON error.
///
/// ```
/// use corten::{http::{Body, HeaderMap, StatusCode}, prelude::*, JsonError, JsonResponse, Relay};
///
/// #[derive(ToJson)]
/// struct Order { id: u32 }
///
/// async fn order(ported: bool) -> Result<JsonResponse, JsonError> {
///     if ported {
///         return Ok(Json(Order { id: 7 }).into());
///     }
///     // The old service's answer, from the app's HTTP client.
///     let (status, headers, body) = (StatusCode::OK, HeaderMap::new(), Body::from(r#"{"id":7}"#));
///     Ok(Relay::new(status, headers, body).into())
/// }
/// # let _ = order;
/// ```
#[cfg(feature = "json")]
impl From<Relay> for JsonResponse {
    fn from(relay: Relay) -> Self {
        JsonResponse(relay.0)
    }
}

#[cfg(feature = "json")]
impl IntoResponse for JsonResponse {
    // Its `DerefMut` lets a handler put any response in its place, a `Public` one it converted
    // among them (`*answer = Public::new(..).into_response()`): watched as that one is.
    #[inline]
    fn may_share() -> sealed::MayShare {
        sealed::MayShare(true)
    }

    fn into_response(self) -> Response {
        self.0
    }
}

#[cfg(feature = "json")]
impl Deref for JsonResponse {
    type Target = Response;

    fn deref(&self) -> &Response {
        &self.0
    }
}

#[cfg(feature = "json")]
impl DerefMut for JsonResponse {
    fn deref_mut(&mut self) -> &mut Response {
        &mut self.0
    }
}

#[cfg(feature = "json")]
impl Answer for JsonResponse {
    const KEEPS_STAGES: bool = false;
    const FORMAT: Format = Format::Json;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

/// A JSON handler's error: an [`Error`] (`?` on any error, as in a page handler), the
/// input's field errors, `?` on [`crate::Errors`], answered as the 422 with `fields` (409 or 410
/// for [`crate::Errors::refuse`]), or a refusal in the app's own shape, `?` on a
/// [`JsonResponse`] ([`JsonError::Own`]). Only a
/// JSON handler takes field errors this way: a page shows its form again with
/// [`crate::Req::invalid`], so `?` on `Errors` there does not compile:
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
///
/// fn check(email: &str) -> Result<(), Errors> {
///     let mut errors = Errors::new();
///     if !email.contains('@') {
///         errors.add_form("Enter an email address.");
///     }
///     errors.into_result(())
/// }
///
/// async fn sign_up(req: Req) -> HtmlResult {
///     check("ada")?;
///     req.page(html! { <html><head><title>"Hi"</title><Corten /></head><body><main>"Hi"</main></body></html> })
/// }
/// ```
#[cfg(feature = "json")]
#[derive(Debug)]
pub enum JsonError {
    /// Any failure, answered as every failure of a JSON route is.
    Error(Error),
    /// The input's field errors: 422 (or the refusal's status), `{"title","status","detail","fields":{..}}`.
    Fields(crate::Errors),
    /// A refusal in the app's own shape (another server's `{"error": ".."}` the route keeps),
    /// answered as written, status and body: `Err(refused(..))?`, where `refused` makes a
    /// [`JsonResponse`]. It is boxed, so the error stays small and a helper returning
    /// `Result<_, JsonError>` passes clippy's `result_large_err`.
    ///
    /// ```
    /// use corten::{http::StatusCode, prelude::*, JsonError, JsonResponse};
    ///
    /// #[derive(ToJson)]
    /// struct Problem<'a> { error: &'a str }
    ///
    /// #[derive(ToJson)]
    /// struct Batch<'a> { batch: &'a str }
    ///
    /// fn refused(status: StatusCode, error: &str) -> JsonResponse {
    ///     Json(Problem { error }).with_status(status)
    /// }
    ///
    /// fn created(request: Option<&str>) -> Result<JsonResponse, JsonError> {
    ///     let id = request
    ///         .filter(|id| !id.trim().is_empty())
    ///         .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "requestId is required"))?;
    ///     Ok(Json(Batch { batch: id }).with_status(StatusCode::CREATED))
    /// }
    /// # assert_eq!(created(None).unwrap_err().into_response().status(), StatusCode::BAD_REQUEST);
    /// # use corten::http::IntoResponse;
    /// ```
    ///
    /// A refusal is a client or server error. One with another status is a bug: a debug build
    /// panics, and in release it is logged and answered as a failure (500), never as written.
    Own(Box<JsonResponse>),
}

#[cfg(feature = "json")]
impl From<JsonResponse> for JsonError {
    #[track_caller]
    fn from(answer: JsonResponse) -> Self {
        JsonError::refusal(answer, cfg!(debug_assertions))
    }
}

#[cfg(feature = "json")]
impl JsonError {
    /// `answer` as a refusal; one with a status that is not a 4xx or 5xx panics when `strict` (a
    /// debug build) and is a failure (500) otherwise, never answered as written.
    #[track_caller]
    pub(crate) fn refusal(answer: JsonResponse, strict: bool) -> Self {
        let status = answer.status();
        if status.is_client_error() || status.is_server_error() {
            return JsonError::Own(Box::new(answer));
        }
        let message = format!(
            "a JSON route refuses with a 4xx or 5xx, not {status} (at {}); answer Ok(..) for any other status",
            std::panic::Location::caller()
        );
        assert!(!strict, "corten: {message}");
        JsonError::Error(Error::corten(message))
    }
}

#[cfg(feature = "json")]
impl<E: Into<Error>> From<E> for JsonError {
    fn from(error: E) -> Self {
        JsonError::Error(error.into())
    }
}

#[cfg(feature = "json")]
impl From<crate::Errors> for JsonError {
    fn from(errors: crate::Errors) -> Self {
        JsonError::Fields(errors)
    }
}

#[cfg(feature = "json")]
impl IntoResponse for JsonError {
    // A refusal of the app's own is a `JsonResponse` ([`JsonError::Own`]), which may hold anything.
    #[inline]
    fn may_share() -> sealed::MayShare {
        <JsonResponse as IntoResponse>::may_share()
    }

    fn into_response(self) -> Response {
        match self {
            JsonError::Error(error) => error.into_response(),
            JsonError::Fields(errors) => errors.into_response(),
            JsonError::Own(answer) => answer.into_response(),
        }
    }
}

#[cfg(feature = "json")]
impl<A: Answer> Answer for std::result::Result<A, JsonError> {
    const FORMAT: Format = A::FORMAT;
    const PAGE: bool = A::PAGE;
    const KEEPS_STAGES: bool = A::KEEPS_STAGES;
    const STANDALONE: sealed::Standalone = A::STANDALONE;
    const WHOLE: sealed::Whole = A::WHOLE;
    type Inputs = A::Inputs;
    type Rows = A::Rows;
    type Kind = AnyAnswer;
}

#[cfg(feature = "json")]
impl<T: crate::json::ToJson> Answer for crate::Json<T> {
    const KEEPS_STAGES: bool = false;
    const READ: sealed::Read = if T::__KEPT.0 { sealed::Read::Json } else { sealed::Read::Ordinary };
    const FORMAT: Format = Format::Json;
    const WHOLE: sealed::Whole = T::__KEPT;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

impl<A: Answer> Answer for Result<A, Error> {
    const FORMAT: Format = A::FORMAT;
    const PAGE: bool = A::PAGE;
    const KEEPS_STAGES: bool = A::KEEPS_STAGES;
    const STANDALONE: sealed::Standalone = A::STANDALONE;
    const WHOLE: sealed::Whole = A::WHOLE;
    type Inputs = A::Inputs;
    type Rows = A::Rows;
    type Kind = <A::Kind as KindOf<A>>::InResult;
}

impl Answer for &'static str {
    const KEEPS_STAGES: bool = false;
    const READ: sealed::Read = sealed::Read::Text;
    const FORMAT: Format = Format::Html;
    const WHOLE: sealed::Whole = sealed::Whole(true);
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

impl Answer for String {
    const KEEPS_STAGES: bool = false;
    const READ: sealed::Read = sealed::Read::Text;
    const FORMAT: Format = Format::Html;
    const WHOLE: sealed::Whole = sealed::Whole(true);
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

/// A status and no body: `StatusCode::NO_CONTENT` for a write that has nothing to say. An error
/// status is answered as any failure of the route is. The runtime takes a `NO_CONTENT` or
/// `RESET_CONTENT` answer to a `data-patch` form as done with nothing to draw: the page stays, with
/// no `corten:error`, and a `RESET_CONTENT` also resets the form, as RFC 9110 15.3.6 asks, unless
/// the user changed a field after it was sent, a control was added to the form since, or the user
/// pressed again with other values while it was out (a form-associated custom element's state or
/// an `<output>` is not seen as a change). A browser without JavaScript keeps the key it sent, so
/// its next submit is the same submission: a write with a `SubmitKey` that must also work without
/// JavaScript answers with a page or a redirect instead.
impl Answer for StatusCode {
    const KEEPS_STAGES: bool = false;
    const FORMAT: Format = Format::Html;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

/// Another server's answer, passed on as it came, for a route that relays an upstream (a gateway,
/// a backend for a frontend): its status, its headers less the hop-by-hop ones (`Connection` and
/// the headers it names, `Keep-Alive`, `Proxy-Authenticate`, `Proxy-Authorization`, `TE`,
/// `Trailer`, `Transfer-Encoding`, `Upgrade`), and its body as it arrives. A failure status is
/// passed on with the upstream's body, never replaced by the error page or the JSON error, and
/// the app's security and cache rules still apply to it, except that a `Content-Security-Policy`
/// the upstream sent is kept in place of the app's: a relayed page needs the policy its own HTML
/// was written for (its scripts' nonces and hosts). Without one, the app's applies. Corten does
/// not compress it: its encoding is the upstream's (forward the client's `Accept-Encoding` to
/// have the upstream compress, with an HTTP client that does not decode the body: for reqwest,
/// without its `gzip`, `brotli` and `zstd` features). When the client leaves, a body marked with
/// [`Body::ends_with_client`] is dropped once its output has flushed, and with it the upstream
/// request; an unmarked body keeps the ordinary half-close rule. Mark an open stream, such as an
/// event stream, and not a file or another answer that ends by itself, which a client may still be
/// reading after it closes its sending side. What else to drop (`Set-Cookie`, say) is the route's
/// to decide before it builds the answer. The request to pass on is a [`crate::RelayRequest`].
///
/// ```
/// use corten::{http::{Body, HeaderMap, StatusCode}, prelude::*, Relay};
///
/// async fn models() -> corten::Result<Relay> {
///     // The upstream's answer, from the app's HTTP client: for reqwest,
///     // `Relay::new(res.status(), res.headers().clone(), Body::from_stream(res.bytes_stream()))`.
///     let (status, headers, body) = (StatusCode::BAD_GATEWAY, HeaderMap::new(), Body::from("upstream down"));
///     Ok(Relay::new(status, headers, body))
/// }
/// # let _: Methods = get(models);
/// ```
pub struct Relay(Response);

impl Relay {
    /// The answer with `status`, `headers` (hop-by-hop ones removed) and `body`.
    pub fn new(status: StatusCode, mut headers: http::HeaderMap, body: Body) -> Self {
        crate::relay::leave_out_the_connections(&mut headers);
        let features = headers.contains_key("permissions-policy");
        let mut res = Response::new(body);
        *res.status_mut() = status;
        *res.headers_mut() = headers;
        res.extensions_mut().insert(Relayed { features });
        Relay(res)
    }
}

impl IntoResponse for Relay {
    #[inline]
    fn may_share() -> sealed::MayShare {
        sealed::MayShare::NO
    }

    fn into_response(self) -> Response {
        self.0
    }
}

impl Answer for Relay {
    const FORMAT: Format = Format::Html;
    // Another app's answer, whose marks the stages read.
    const KEEPS_STAGES: bool = true;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

/// Bytes the app holds, sent as their media type: a picture a user uploaded, a document the app
/// made, or bytes it makes as they are sent ([`Media::stream`]). The type is one the app names
/// (`"image/png"`), never the one a client sent with the bytes: read an upload's type from its
/// first bytes. What keeps a file that holds HTML from running as a page is the app's headers,
/// which every `Media` gets: browsers do not guess another type
/// (`X-Content-Type-Options: nosniff`), and the CSP allows no inline script. A route that says
/// `unstaged` has no stages, and its answer gets `nosniff` and `Content-Security-Policy:
/// sandbox` instead, whatever its type. A PDF sent [`Media::inline`] from an unstaged route still
/// shows in Chrome's, Edge's and Firefox's viewers (Safari's was not checked); a PDF that must
/// open in every browser is sent from a route with stages or as an attachment.
///
/// It is cached as anything the app answers is (`private, no-cache`), except on an unstaged route,
/// which sends no `Cache-Control` unless the handler says one. At a URL that names its
/// content, a hash of the bytes, the bytes never change, so [`Public::immutable`] lets every cache
/// keep it for a year, as Corten's own versioned files are; its handler cannot read who is asking,
/// as any `Public` handler cannot. A [`Public::new`] one of 1,024 bytes or more, whatever its
/// type (a CSV, an SVG, a PNG, a PDF), is kept by the app
/// as `Public` text is, with its headers, and given again in the handler's place to a request
/// that shows nothing about who asks, for its lifetime and past it as its `stale_while_revalidate`
/// and `stale_if_error` say
/// ([`App::kept_answers`](crate::App::kept_answers)): the app then holds a second copy of its
/// bytes while it is kept, and makes its `ETag` once and not for each such request. Any other from such
/// a route is the handler's for every request: a smaller one, a stream, an immutable one, one
/// larger than an eighth of what the app keeps, and any from an unstaged route. One a page
/// route answers in its page's place ([`PageOr`]) is kept as that page would be, also under
/// 1,024 bytes.
///
/// ```
/// use corten::{prelude::*, Media};
///
/// #[corten::routes]
/// mod url {
///     #[route("/pictures/{id}", get = picture)]
///     pub struct Picture<'a> {
///         pub id: &'a str,
///     }
/// }
///
/// // `id` is a hash of the picture's bytes, made when it was uploaded.
/// async fn picture(picture: Params<url::Picture<'_>>) -> Public<corten::Result<Media>> {
///     let png: &'static [u8] = b"\x89PNG\r\n\x1a\n";
///     Public::immutable(match picture.id.as_str() {
///         "5f2c" => Ok(Media::new("image/png", png)),
///         _ => Err(corten::Error::not_found()),
///     })
/// }
/// # let _ = App::new(url::router()).router();
/// ```
pub struct Media(Response);

impl Media {
    /// `bytes`, sent as `media_type` (`"image/webp"`), a valid header value.
    pub fn new(media_type: &'static str, bytes: impl Into<bytes::Bytes>) -> Self {
        use http::header;
        use http::HeaderValue;
        let mut res = Response::new(crate::body::Body::from(bytes.into()));
        // Room for the headers `App` adds too, so the map is allocated once.
        crate::response::room_for_app_headers(res.headers_mut());
        res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(media_type));
        Media(res)
    }

    /// Bytes the app makes as they are sent, as `media_type`: an export too large to hold (every
    /// order as CSV, an archive) goes out a chunk at a time, and the client has the first chunk
    /// before the last is made. The stream is pulled only as fast as the client reads, so memory
    /// stays at a few chunks however large the file, and when the client leaves it is dropped,
    /// which stops whatever makes it (a database cursor, a channel whose sender then fails).
    ///
    /// ```
    /// use corten::{http::Bytes, prelude::*, Media};
    /// use futures_util::StreamExt;
    ///
    /// async fn export() -> Media {
    ///     // A page of rows at a time, from the app's store.
    ///     let pages = futures_util::stream::iter(0..3).map(|page| {
    ///         let rows: String = (0..500).map(|i| format!("{},card {i}\n", page * 500 + i)).collect();
    ///         Ok::<_, std::io::Error>(Bytes::from(rows))
    ///     });
    ///     Media::stream("text/csv", pages).attachment("orders.csv")
    /// }
    /// # let _: Methods = get(export);
    /// ```
    ///
    /// Everything else is `Media`'s: its file name ([`Media::attachment`]), its headers, private
    /// unless [`Public`]. A text type is compressed a chunk at a time as it comes (zstd, else
    /// gzip, as an event stream is, each ended when the stream ends; never brotli, which
    /// Playwright's WebKit on Windows holds back), so a chunk of some kilobytes (a few hundred
    /// rows) compresses far better than a row each. It goes out uncompressed in two cases: to a
    /// client that takes neither zstd nor gzip, and while the server's compressed streams already
    /// hold their memory budget. No `ETag` is made for it, since that would need the whole body.
    ///
    /// What can fail before anything is sent (a query that does not run, a file that is not
    /// there) is the handler's to try first, returning its error as any handler does: once the
    /// stream begins, the status and headers are sent. A chunk that is an `Err` after that ends
    /// the connection without the body's end, so the client knows the file is incomplete (a
    /// browser reports the download failed), and the error is logged as the error itself, each
    /// cause under its message, as a handler's is; it cannot become an error page or a redirect.
    /// The request's deadline bounds the handler, not the stream, and
    /// [`App::send_timeout`](crate::App::send_timeout) closes a connection whose client stops
    /// reading; nothing bounds a source that stops making chunks while the client waits, so give
    /// each chunk's read a time limit of its own (a query timeout). The error a failed chunk
    /// logs names the media type, so say which export it was in the error itself. Without a
    /// known length the body is chunked (HTTP/1.1) and the client shows no progress;
    /// [`Media::stream_sized`] gives one. A chunk's error is anything
    /// [`Error::new`](crate::Error::new) takes: an error type (`std::io::Error`, a client's or a
    /// store's), a `String` or `&str` message, or a [`corten::Error`](crate::Error), so a stream
    /// made with the app's own `?` logs the error it holds.
    pub fn stream<S, E>(media_type: &'static str, chunks: S) -> Self
    where
        S: futures_util::Stream<Item = Result<bytes::Bytes, E>> + Send + 'static,
        E: Into<Box<dyn std::error::Error + Send + Sync>> + Send + 'static,
    {
        Media::streamed(media_type, None, chunks)
    }

    /// [`Media::stream`] of `length` bytes, sent as its `Content-Length`, so the client shows
    /// how much is left. The stream must make exactly that many: one that makes more, or ends
    /// with fewer, ends the connection there and is logged, as a failed chunk is. A compressed
    /// one is sent without the length, which is the uncompressed size (one under a kilobyte is
    /// not compressed, and keeps it); a `HEAD` gets the headers without the body, and the
    /// stream is never pulled.
    pub fn stream_sized<S, E>(media_type: &'static str, length: u64, chunks: S) -> Self
    where
        S: futures_util::Stream<Item = Result<bytes::Bytes, E>> + Send + 'static,
        E: Into<Box<dyn std::error::Error + Send + Sync>> + Send + 'static,
    {
        let mut media = Media::streamed(media_type, Some(length), chunks);
        media.0.headers_mut().insert(http::header::CONTENT_LENGTH, http::HeaderValue::from(length));
        media
    }

    fn streamed<S, E>(media_type: &'static str, length: Option<u64>, chunks: S) -> Self
    where
        S: futures_util::Stream<Item = Result<bytes::Bytes, E>> + Send + 'static,
        E: Into<Box<dyn std::error::Error + Send + Sync>> + Send + 'static,
    {
        use futures_util::StreamExt;
        use http::header;
        use http::HeaderValue;
        // Each chunk passed on as it comes; a failure, or a length the stream does not keep,
        // logged and ended as an error, which ends the connection without the body's end.
        let checked = futures_util::stream::unfold(Some((Box::pin(chunks), length)), move |state| async move {
            let (mut chunks, left) = state?;
            // As an error, not its `Display`, so the log names each cause under it (a reset
            // connection under a store's "error reading rows"), as `error.sources`.
            let failed = |why: Box<dyn std::error::Error + Send + Sync>| {
                let error: &(dyn std::error::Error + 'static) = &*why;
                tracing::error!(error, "corten: a streamed {media_type} answer stopped after its headers were sent");
                Some((Err(StreamFailed), None))
            };
            match chunks.next().await {
                Some(Ok(bytes)) => match left.map(|left| left.checked_sub(bytes.len() as u64)) {
                    Some(None) => failed(format!("it made more than the {} bytes it said", length.unwrap_or(0)).into()),
                    Some(Some(left)) => Some((Ok(bytes), Some((chunks, Some(left))))),
                    None => Some((Ok(bytes), Some((chunks, None)))),
                },
                Some(Err(error)) => failed(error.into()),
                None => match left {
                    Some(left) if left > 0 => failed(format!("it ended {left} bytes short of the length it said").into()),
                    _ => None,
                },
            }
        });
        let mut res = Response::new(crate::body::Body::from_stream(checked));
        // Room for the headers `App` adds too, as `Media::new` leaves.
        crate::response::room_for_app_headers(res.headers_mut());
        res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(media_type));
        res.extensions_mut().insert(Streamed);
        Media(res)
    }

    /// Saved as a file named `file_name` rather than shown (`Content-Disposition: attachment`):
    /// a user's export. It stays private like any answer that is not [`Public`].
    ///
    /// ```
    /// use corten::{prelude::*, Media};
    ///
    /// async fn export() -> Media {
    ///     Media::new("text/csv", "id,name\n7,Pikachu\n").attachment("shipments-2026-10-29.csv")
    /// }
    /// # let _: Methods = get(export);
    /// ```
    ///
    /// A plain ASCII name is written `filename="cards.csv"`, and any other with
    /// `filename*=UTF-8''..` (RFC 6266), which browsers read, after a `filename` with `_` for
    /// each other character, for a client that does not. A quote, a backslash, a `%`, a `?`
    /// (`=?..?=` is decoded as RFC 2047 by some browsers) or a control character never reaches
    /// the header unencoded, so a name from user data cannot end the header or add a parameter.
    /// The browser still cleans the name it saves (a `/`, a `:`, a control character) as it does
    /// any. An empty name sends no `filename`, and the browser names the file from the URL. The
    /// last of `attachment` and [`Media::inline`] given is the one sent.
    ///
    /// A link to it takes `download` (`<a href={export} download>`), or `data-reload` for an
    /// `inline` file the browser shows: either keeps the runtime from fetching it on hover and on
    /// click, which would run its handler twice.
    ///
    /// It is the one way to name a download, so a [`Public`] answer cannot set the header itself:
    ///
    /// ```compile_fail,E0080
    /// use std::time::Duration;
    /// use corten::{answer::Header, http::HeaderValue, prelude::*, Media};
    ///
    /// struct Disposition;
    /// impl Header for Disposition {
    ///     const NAME: &'static str = "content-disposition";
    /// }
    ///
    /// async fn catalog() -> Public<Media> {
    ///     let name = HeaderValue::from_static("attachment; filename=\"cards.csv\"");
    ///     Public::new(Duration::from_secs(60), Media::new("text/csv", "id\n")).header::<Disposition>(name)
    /// }
    /// # let _: Methods = get(catalog);
    /// ```
    pub fn attachment(self, file_name: &str) -> Self {
        self.disposition("attachment", file_name)
    }

    /// Shown in the browser when it can be (a PDF in its viewer), and saved as `file_name` when
    /// the user saves it (`Content-Disposition: inline`). Written as [`Media::attachment`]'s.
    pub fn inline(self, file_name: &str) -> Self {
        self.disposition("inline", file_name)
    }

    fn disposition(mut self, kind: &str, file_name: &str) -> Self {
        let value = disposition(kind, file_name);
        let value = http::HeaderValue::try_from(value).expect("a disposition is visible ASCII");
        self.0.headers_mut().insert(http::header::CONTENT_DISPOSITION, value);
        self
    }
}

/// `{kind}; filename="{name}"`, and `; filename*=UTF-8''{name}` when the name is not plain
/// ASCII: each character outside it is `_` in `filename`, and each byte outside RFC 8187's
/// `attr-char` is %-encoded in `filename*`. A `%` and a `?` are not plain either, since some
/// clients decode `%XX` and RFC 2047's `=?..?=` in `filename` (RFC 6266, appendix D). An empty
/// name is `{kind}` alone.
fn disposition(kind: &str, name: &str) -> String {
    if name.is_empty() {
        return kind.to_string();
    }
    let plain = |c: char| matches!(c, ' '..='~') && !matches!(c, '"' | '\\' | '%' | '?');
    let mut out = String::with_capacity(kind.len() + name.len() + 13);
    out.push_str(kind);
    out.push_str("; filename=\"");
    out.extend(name.chars().map(|c| if plain(c) { c } else { '_' }));
    out.push('"');
    if !name.chars().all(plain) {
        out.push_str("; filename*=UTF-8''");
        for b in name.bytes() {
            if b.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&b) {
                out.push(char::from(b));
            } else {
                out.push('%');
                out.push(char::from(b"0123456789ABCDEF"[usize::from(b >> 4)]));
                out.push(char::from(b"0123456789ABCDEF"[usize::from(b & 15)]));
            }
        }
    }
    out
}

/// A [`Media::stream`]'s answer, which compression takes a chunk at a time.
#[derive(Clone)]
pub(crate) struct Streamed;

/// What ends a streamed answer that failed after it began (logged where it happened).
#[derive(Debug)]
struct StreamFailed;

impl std::fmt::Display for StreamFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the streamed answer failed")
    }
}

impl std::error::Error for StreamFailed {}

impl IntoResponse for Media {
    #[inline]
    fn may_share() -> sealed::MayShare {
        sealed::MayShare::NO
    }

    fn into_response(self) -> Response {
        self.0
    }
}

impl Answer for Media {
    const KEEPS_STAGES: bool = false;
    const FORMAT: Format = Format::Html;
    const WHOLE: sealed::Whole = sealed::Whole(true);
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

/// A file or a page: what a route that sends a file ([`Media`], a [`Relay`] of another service's)
/// answers when it may instead send the page with why, or a redirect to it. A download posted
/// from a page (this run's CSV, at the revision the page showed) is refused when the run moved on,
/// and the user gets the page again saying so, not an error page. Each is `.into()` the answer.
///
/// ```
/// use corten::{prelude::*, Media, PageOr};
///
/// #[corten::routes]
/// mod url {
///     #[route("/runs/{id}", get = run)]
///     pub struct Run<'a> {
///         pub id: &'a str,
///         pub said: Option<&'a str>,
///     }
///
///     #[route("/runs/{id}/download", post = download)]
///     pub struct Download<'a> {
///         pub id: &'a str,
///     }
/// }
/// # async fn run(_: Params<url::Run<'_>>) -> &'static str { "run" }
///
/// async fn download(req: Req, at: Params<url::Download<'_>>) -> corten::Result<PageOr<Media>> {
///     let current = at.id.as_str() == "7";
///     if !current {
///         return Ok(req.redirect(&url::Run { id: &at.id, said: Some("stale") })?.into());
///     }
///     Ok(Media::new("text/csv", "sku,qty\n").into())
/// }
/// # let _ = App::new(url::router()).router();
/// ```
///
/// It is for the visitor who asked, as a page is; inside [`Public`] the page is one made for
/// everyone. `.into()` cannot infer the type through [`Public::new`], so name the variant:
///
/// ```
/// use std::time::Duration;
/// use corten::{prelude::*, Media, PageOr};
///
/// #[corten::routes]
/// mod url {
///     #[route("/reports", get = reports)]
///     pub struct Reports;
///
///     #[route("/reports/latest.csv", get = latest)]
///     pub struct Latest;
/// }
/// # async fn reports() -> &'static str { "reports" }
///
/// async fn latest(req: Req) -> Public<corten::Result<PageOr<Media>>> {
///     let ready = false;
///     let answer = if ready {
///         Ok(PageOr::Answer(Media::new("text/csv", "sku,qty\n")))
///     } else {
///         req.redirect(&url::Reports).map(PageOr::Page)
///     };
///     Public::new(Duration::from_secs(60), answer)
/// }
/// # let _ = App::new(url::router()).router();
/// ```
///
/// The other answer is a file, [`Media`] or [`Relay`]; text or a status is not one:
///
/// ```compile_fail,E0277
/// use corten::{Answer, PageOr};
///
/// fn route_answer<A: Answer>() {}
/// route_answer::<PageOr<&'static str>>();
/// ```
pub enum PageOr<A, For = ForOne> {
    /// A page, a patch or a redirect, from [`Req`].
    Page(HtmlResponse<For>),
    /// The file.
    Answer(A),
}

impl<For> From<HtmlResponse<For>> for PageOr<Media, For> {
    fn from(page: HtmlResponse<For>) -> Self {
        PageOr::Page(page)
    }
}

impl<For> From<HtmlResponse<For>> for PageOr<Relay, For> {
    fn from(page: HtmlResponse<For>) -> Self {
        PageOr::Page(page)
    }
}

impl<For> From<Media> for PageOr<Media, For> {
    fn from(media: Media) -> Self {
        PageOr::Answer(media)
    }
}

impl<For> From<Relay> for PageOr<Relay, For> {
    fn from(relay: Relay) -> Self {
        PageOr::Answer(relay)
    }
}

impl<A: FileAnswer, For> IntoResponse for PageOr<A, For> {
    // Its page is an `HtmlResponse`, which may hold anything.
    #[inline]
    fn may_share() -> sealed::MayShare {
        sealed::MayShare::either(<HtmlResponse<For> as IntoResponse>::may_share(), A::may_share())
    }

    fn into_response(self) -> Response {
        match self {
            PageOr::Page(page) => page.into_response(),
            PageOr::Answer(answer) => answer.into_response(),
        }
    }
}

/// What a [`PageOr`] answers besides a page: a [`Media`] or a [`Relay`]. Sealed, so a page
/// route's other answers (text, a status, a feed) are not the file slot.
pub trait FileAnswer: Answer + file_answer::Sealed {}

impl FileAnswer for Media {}
impl FileAnswer for Relay {}

mod file_answer {
    pub trait Sealed {}
    impl Sealed for super::Media {}
    impl Sealed for super::Relay {}
}

impl<A: FileAnswer> Answer for PageOr<A> {
    const FORMAT: Format = Format::Html;
    const PAGE: bool = true;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

impl<A: FileAnswer + ForEveryone<Named = A> + Shareable<ForAll = A>> Shareable for PageOr<A> {
    type ForAll = PageOr<A, ForAll>;
}

impl<A: FileAnswer + ForEveryone<Named = A> + Shareable<ForAll = A>> ForEveryone for PageOr<A, ForAll> {
    type Named = PageOr<A>;

    fn for_all(self) -> Self {
        self
    }
}

/// On a [`Relay`]'s response: its failure status and its encoding are the upstream's, passed on
/// as they are. `features`: the upstream sent a `Permissions-Policy`, which the page keeps.
#[derive(Clone, Copy)]
pub(crate) struct Relayed {
    pub(crate) features: bool,
}

/// Fragments streamed to `<corten-live>`: what [`crate::live`] gives.
pub struct LiveResponse(pub(crate) Response);

impl LiveResponse {
    /// Marks this stream as ending when its client closes, as [`Body::ends_with_client`] does a
    /// body: for a [`crate::live`] stream that never ends by itself, such as one of every later
    /// message in a room. [`crate::live_watch`] marks its own.
    ///
    /// Do not mark a stream that ends (a part sent when it is ready, a job's progress): a client
    /// that closed only its sending side would lose the fragments it still waits for.
    ///
    /// ```
    /// use corten::LiveResponse;
    /// use futures_util::{stream, StreamExt};
    ///
    /// async fn open() -> LiveResponse {
    ///     let first = stream::iter([String::from("<p id=\"n\">1</p>")]);
    ///     corten::live(first.chain(stream::pending())).ends_with_client()
    /// }
    /// ```
    pub fn ends_with_client(self) -> Self {
        LiveResponse(self.0.map(Body::ends_with_client))
    }
}

impl IntoResponse for LiveResponse {
    #[inline]
    fn may_share() -> sealed::MayShare {
        sealed::MayShare::NO
    }

    fn into_response(self) -> Response {
        self.0
    }
}

impl Answer for LiveResponse {
    const FORMAT: Format = Format::Html;
    // It ends with the deadline stage's signal, and its fragments are drawn into a page.
    const KEEPS_STAGES: bool = true;
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

/// A feed's snapshot or live stream, read by the runtime.
#[cfg(feature = "feed")]
impl<T> Answer for corten_feed::FeedResponse<T> {
    const FORMAT: Format = Format::Json;
    // A stream that ends with the deadline stage's signal.
    const KEEPS_STAGES: bool = true;
    type Inputs = AnyInputs;
    type Rows = T;
    type Kind = AnyAnswer;
}

#[cfg(feature = "feed")]
impl<T> IntoResponse for corten_feed::FeedResponse<T> {
    #[inline]
    fn may_share() -> sealed::MayShare {
        sealed::MayShare::NO
    }

    fn into_response(self) -> Response {
        self.into_http().map(|body| Body::wrap_feed(body, std::convert::identity))
    }
}

/// An answer that is the same for everyone, so any cache (a CDN, a proxy) may keep it:
/// `async fn home(req: Req) -> Public<HtmlResult>`. Its handler may only read inputs that cannot
/// tell who is asking ([`Anonymous`]), so a `Caller`, a `HeaderMap` or a cookie there does not
/// compile:
///
/// ```compile_fail,E0277
/// use std::time::Duration;
/// use corten::{http::HeaderMap, prelude::*};
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home)]
///     pub struct Home;
/// }
///
/// async fn home(headers: HeaderMap) -> Public<&'static str> {
///     let _ = headers.get("cookie");
///     Public::new(Duration::from_secs(60), "home")
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// Only a successful answer is shared; a failure keeps the default, `private, no-cache`. The rules
/// of [`crate::cache`] still apply when it is sent: a request with a cookie, or a page with the
/// request's nonce, is answered privately.
pub struct Public<A: Shareable> {
    cache: Cache,
    answer: A::ForAll,
    /// The app's headers ([`Public::header`]): `None` unless it adds one, so an answer without
    /// them is one word larger and its drop is a null check.
    // Boxed so an answer without them is one word larger, not three (a `Vec` in place measured
    // about 20 instructions a request more).
    #[allow(clippy::box_collection)]
    headers: Option<Box<Vec<(http::HeaderName, http::HeaderValue)>>>,
}

impl<A: Shareable> Public<A> {
    /// `answer`, which any cache may keep for `max_age` (whole seconds). Its type says the
    /// `Public`'s, so a closure needs no annotation: `Public::new(age, "home")` is a
    /// `Public<&str>`, and `Public::new(age, req.page(..))` a `Public<HtmlResult>` whose page is
    /// made for everyone.
    ///
    /// A page made for one visitor does not fit, so a helper that makes a page for a `Public`
    /// handler returns `corten::Result<HtmlResponse<For>>` for any `For`, not `HtmlResult`:
    ///
    /// ```
    /// use std::time::Duration;
    /// use corten::{prelude::*, HtmlResponse};
    ///
    /// fn home_page<For>(req: &Req) -> corten::Result<HtmlResponse<For>> {
    ///     req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main>"Home"</main></body></html> })
    /// }
    ///
    /// async fn home(req: Req) -> Public<HtmlResult> {
    ///     Public::new(Duration::from_secs(60), home_page(&req))
    /// }
    /// # let _: Methods = get(home);
    /// ```
    ///
    /// A public answer may be a patch, and `Public::new` finds its type around `action.patch` and
    /// `req.patch_or` as around `req.page`, with no turbofish, for a `Public<HtmlResult>` and for
    /// the `Public<HtmlResult<Patches>>` of a route that says `patches`
    /// ([`Patches`]):
    ///
    /// ```
    /// use std::time::Duration;
    /// use corten::prelude::*;
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/price", get = price)]
    ///     pub struct Price;
    ///
    ///     #[route("/quote", get = quote)]
    ///     pub struct Quote;
    ///
    ///     #[route("/status", get = status, patches)]
    ///     pub struct Status;
    /// }
    ///
    /// #[derive(Id)]
    /// struct PriceId;
    ///
    /// fn page(req: &Req) -> corten::Result<corten::HtmlResponse<corten::ForAll>> {
    ///     req.page(html! { <html><head><title>"Price"</title><Corten /></head><body><main>"$12"</main></body></html> })
    /// }
    ///
    /// async fn price(req: Req) -> Public<HtmlResult> {
    ///     let answer = match req.action() {
    ///         Some(action) => action.patch(html! { <p id={PriceId}>"$12"</p> }),
    ///         None => page(&req),
    ///     };
    ///     Public::new(Duration::from_secs(60), answer)
    /// }
    ///
    /// async fn quote(req: Req) -> Public<HtmlResult> {
    ///     let part = html! { <p id={PriceId}>"$12"</p> };
    ///     Public::new(Duration::from_secs(60), req.patch_or(part, || async { page(&req) }).await)
    /// }
    ///
    /// async fn status(req: Req) -> Public<HtmlResult<Patches>> {
    ///     let part = html! { <p id={PriceId}>"$12"</p> };
    ///     Public::new(Duration::from_secs(60), req.patch_or(part, || async { page(&req) }).await)
    /// }
    /// # let _ = App::new(url::router()).router();
    /// ```
    pub fn new<T: ForEveryone<Named = A>>(max_age: Duration, answer: T) -> Self {
        Public { cache: Cache::public(max_age), answer: answer.for_all(), headers: None }
    }

    /// `answer` at a URL that names its content (a hash of its bytes, as Corten's versioned files
    /// have), so it never changes there: any cache keeps it for a year and the browser does not ask
    /// again (`public, max-age=31536000, immutable`). Since the URL alone says what the answer
    /// is, a request's cookies do not make it private, and no `Vary: cookie` is added; a cookie it
    /// sets, or a caller something read, still does. A URL that does not name its content (a
    /// user's current picture at `/me/picture`) takes `Public::new` with a lifetime instead, and so
    /// does anything but bytes: a page, a redirect or JSON changes with the deploy, so only `Media`
    /// (or `corten::Result<Media>`) can be immutable. `shared`, `stale_while_revalidate` and
    /// `stale_if_error` do nothing to it; a year covers them all.
    ///
    /// ```compile_fail,E0277
    /// use corten::prelude::*;
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/", get = home)]
    ///     pub struct Home;
    /// }
    ///
    /// async fn home(req: Req) -> Public<HtmlResult> {
    ///     Public::immutable(req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main>"Home"</main></body></html> }))
    /// }
    /// # fn main() { let _ = url::router(); }
    /// ```
    ///
    /// Its handler is held to `Public`'s rule, so one that could tell who is asking does not
    /// compile:
    ///
    /// ```compile_fail,E0277
    /// use corten::{http::HeaderMap, prelude::*, Media};
    ///
    /// #[corten::routes]
    /// mod url {
    ///     #[route("/me/picture", get = picture)]
    ///     pub struct Picture;
    /// }
    ///
    /// async fn picture(headers: HeaderMap) -> Public<Media> {
    ///     let _ = headers.get("cookie");
    ///     Public::immutable(Media::new("image/png", &b"\x89PNG"[..]))
    /// }
    /// # fn main() { let _ = url::router(); }
    /// ```
    pub fn immutable<T: ForEveryone<Named = A> + Immutable>(answer: T) -> Self {
        Public { cache: Cache::immutable(), answer: answer.for_all(), headers: None }
    }

    /// After `max_age`, a cache may still serve it for up to `stale` while it fetches a fresh one.
    /// The app does so with an answer it keeps ([`crate::App::kept_answers`]), whose handler makes
    /// it again in the background; not with `shared`, as for `stale_if_error`.
    pub fn stale_while_revalidate(mut self, stale: Duration) -> Self {
        self.cache = self.cache.stale_while_revalidate(stale);
        self
    }

    /// After `max_age`, a cache that cannot get a fresh one (the app is down, restarting, or
    /// answers 500, 502, 503 or 504) may serve it for up to `if_error` instead of the error
    /// (`stale-if-error`, RFC 5861): a catalog page a CDN keeps showing through a bad deploy.
    /// `public, max-age=60, stale-if-error=86400`. Like `stale_while_revalidate`, it stays when
    /// the answer is sent privately, since RFC 5861 does not limit it to shared caches.
    /// `s-maxage` forbids a shared cache to serve the response stale (RFC 9111, 5.2.2.10), so a
    /// shared cache that follows RFC 9111 serves neither stale directive on an answer that also has
    /// `shared`. The app follows it too with an answer it keeps ([`crate::App::kept_answers`]),
    /// given when the handler answers one of those, panics or passes its deadline.
    pub fn stale_if_error(mut self, if_error: Duration) -> Self {
        self.cache = self.cache.stale_if_error(if_error);
        self
    }

    /// A shared cache (a CDN, a proxy) may keep it for `shared` (`s-maxage`, whole seconds), while
    /// the browser keeps `max_age`: a catalog page a CDN serves for a day that a browser checks
    /// again after a minute. `public, max-age=60, s-maxage=86400`. A lifetime known only when the
    /// request is answered (an API's own `s-maxage`) is passed the same way. When the answer is
    /// sent privately (a client navigation, a request with a cookie), `s-maxage` is dropped with
    /// `public`.
    pub fn shared(mut self, shared: Duration) -> Self {
        self.cache = self.cache.shared(shared);
        self
    }

    /// A header of the app's on the answer, named by a type ([`Header`]): a file that stays out
    /// of search, a canonical link. A download's file name is the answer's own
    /// ([`Media::attachment`]). It is added to the answer's own headers when the answer
    /// succeeds (or redirects), and Corten compresses the answer as it would without it.
    ///
    /// ```
    /// use std::time::Duration;
    /// use corten::{answer::XRobotsTag, http::HeaderValue, prelude::*};
    ///
    /// async fn llms() -> Public<String> {
    ///     let noindex = HeaderValue::from_static("noindex, nofollow");
    ///     Public::new(Duration::from_secs(3600), "# Example".to_string()).header::<XRobotsTag>(noindex)
    /// }
    /// # let _: Methods = get(llms);
    /// ```
    ///
    /// The name is checked when the app builds (`cargo build`, `cargo test`; `cargo check` does
    /// not evaluate it). A header that would make the answer one visitor's (`set-cookie`), one
    /// Corten sets itself (`cache-control`, any `*-cache-control` and the other caching headers a
    /// CDN reads first, `surrogate-control`, `edge-control` and `x-accel-expires`, `vary`, the
    /// encoding and length, the security headers, CORS, `corten-*`), one the answer has (`content-type`,
    /// `location`, `content-disposition`) or one of the connection's does not compile, and neither does a name that is
    /// not a lowercase header name:
    ///
    /// ```compile_fail,E0080
    /// use std::time::Duration;
    /// use corten::{answer::Header, http::HeaderValue, prelude::*};
    ///
    /// struct SetCookie;
    /// impl Header for SetCookie {
    ///     const NAME: &'static str = "set-cookie";
    /// }
    ///
    /// async fn home() -> Public<&'static str> {
    ///     Public::new(Duration::from_secs(60), "home").header::<SetCookie>(HeaderValue::from_static("a=b"))
    /// }
    /// # let _: Methods = get(home);
    /// ```
    pub fn header<H: Header>(mut self, value: http::HeaderValue) -> Self {
        let name = const {
            assert!(
                shared_header(H::NAME),
                "corten: a Public answer cannot set this header: it would make the answer one visitor's, or Corten or the answer sets it (the type named in `header::<..>` below)"
            );
            http::HeaderName::from_static(H::NAME)
        };
        self.headers.get_or_insert_default().push((name, value));
        self
    }
}

/// A header a [`Public`] answer may carry ([`Public::header`]), named by a type, so its name is
/// checked when the app compiles. Corten names the common ones ([`XRobotsTag`], [`Link`],
/// [`ContentLanguage`]); an app names another the same way:
///
/// ```
/// struct ContentLocation;
/// impl corten::answer::Header for ContentLocation {
///     const NAME: &'static str = "content-location";
/// }
/// ```
pub trait Header {
    /// The header's name, in lowercase (`"x-robots-tag"`).
    const NAME: &'static str;
}

macro_rules! headers {
    ($($(#[$doc:meta])* $name:ident = $text:literal;)*) => {
        $(
            $(#[$doc])*
            pub struct $name;
            impl Header for $name {
                const NAME: &'static str = $text;
            }
        )*
    };
}

headers! {
    /// `X-Robots-Tag`: what search engines may do with the answer (`noindex, nofollow`), for a
    /// file, where a page would use a `<meta name="robots">`.
    XRobotsTag = "x-robots-tag";
    /// `Link`: a related resource (`<https://example.com/item/7>; rel="canonical"`). Added
    /// twice, it is sent twice.
    Link = "link";
    /// `Content-Language`: the language the answer is in (`en`).
    ContentLanguage = "content-language";
}

/// The headers a [`Public`] answer may not set: one that would make it one visitor's
/// (`set-cookie`, `clear-site-data`), those Corten sets itself (caching, compression, security),
/// those the answer itself has (its type, the place a redirect goes, a range, a download's file
/// name, which [`Media::attachment`] writes escaped), and those that are
/// the connection's, not the answer's. Names under `corten-` and `access-control-` (an API's
/// CORS) are Corten's too, and so are the caching headers a CDN obeys over `Cache-Control`, which
/// Corten makes `private` for an answer it must not share: those it removes from such an answer
/// (`crate::cache::CDN_CACHING`, the same list) and any other `*cache-control`.
const NOT_SHARED: [&str; 27] = [
    "set-cookie",
    "clear-site-data",
    "cache-control",
    "expires",
    "age",
    "date",
    "vary",
    "content-type",
    "content-encoding",
    "content-length",
    "content-range",
    "content-disposition",
    "location",
    "content-security-policy",
    "content-security-policy-report-only",
    "x-content-type-options",
    "x-frame-options",
    "referrer-policy",
    "cross-origin-opener-policy",
    "permissions-policy",
    "strict-transport-security",
    "connection",
    "keep-alive",
    "transfer-encoding",
    "upgrade",
    "te",
    "trailer",
];

/// Whether `name` starts (`at_end` false) or ends (`true`) with `part`, when the app compiles.
const fn has(name: &[u8], part: &[u8], at_end: bool) -> bool {
    if name.len() < part.len() {
        return false;
    }
    let from = if at_end { name.len() - part.len() } else { 0 };
    let mut i = 0;
    while i < part.len() {
        if name[from + i] != part[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether `name` is one of `names`, when the app compiles.
const fn listed(name: &[u8], names: &[&str]) -> bool {
    let mut n = 0;
    while n < names.len() {
        let listed = names[n].as_bytes();
        if listed.len() == name.len() && has(name, listed, false) {
            return true;
        }
        n += 1;
    }
    false
}

/// Whether a [`Public`] answer may set the header `name` (lowercase), when the app compiles.
const fn shared_header(name: &str) -> bool {
    let name = name.as_bytes();
    !(has(name, b"corten-", false)
        || has(name, b"access-control-", false)
        || has(name, b"cache-control", true)
        || listed(name, &NOT_SHARED)
        || listed(name, &crate::cache::CDN_CACHING))
}

impl<A: Shareable> IntoResponse for Public<A> {
    #[inline]
    fn may_share() -> sealed::MayShare {
        sealed::MayShare(true)
    }

    fn into_response(self) -> Response {
        let mut res = self.answer.into_response();
        // No layout read's value is drawn in it, however the reads were started.
        res.extensions_mut().insert(crate::layout::SameForAll);
        if res.status().is_success() || res.status().is_redirection() {
            self.cache.apply(&mut res);
            if let Some(added) = self.headers {
                let headers = res.headers_mut();
                for (name, value) in *added {
                    headers.append(name, value);
                }
            }
        }
        res
    }
}

impl<A: Answer + Shareable> Answer for Public<A> {
    const FORMAT: Format = A::FORMAT;
    const PAGE: bool = A::PAGE;
    const KEEPS_STAGES: bool = A::KEEPS_STAGES;
    const WHOLE: sealed::Whole = A::WHOLE;
    type Inputs = AnonymousInputs;
    type Rows = A::Rows;
    type Kind = <A::Kind as KindOf<A>>::InPublic;
}

/// An answer nothing may keep, not even the browser's own cache (`Cache-Control: private, no-store`,
/// `private` for a CDN that ignores a bare `no-store`): a statement, a one-time code.
/// `async fn statement(req: Req) -> NoStore<HtmlResult>`. Back asks the server again for a page that
/// holds one the runtime drew; for one the browser loaded in full, its back/forward cache decides
/// (Chromium may show it again until a cookie changes). It applies to a failure the handler returns too: the error page that
/// replaces it is `private, no-store`. A request refused before the handler runs
/// (a path that does not parse), a handler that panics and one past its deadline never reach it:
/// their error page is never shared either, but is `private, no-cache` unless a middleware's
/// header named `no-store`. In a routes module the route can say it instead,
/// `#[route("/statement", get = statement, no_store)]`: the handler keeps its own result and its
/// `?`, and a request its extractors refuse is `no-store` too; `no_store(post)` covers only the
/// methods it names (see [`crate::routes`]).
pub struct NoStore<A>(pub A);

impl<A> NoStore<A> {
    /// `answer`, which nothing may keep.
    pub fn new(answer: A) -> Self {
        NoStore(answer)
    }
}

impl<A: IntoResponse> IntoResponse for NoStore<A> {
    // What it holds may be `Public` (on an unstaged route, or on one branch of a type of the
    // app's own), with a CDN's caching header `no-store` does not replace: watched as that one is.
    #[inline]
    fn may_share() -> sealed::MayShare {
        A::may_share()
    }

    fn into_response(self) -> Response {
        let mut res = self.0.into_response();
        Cache::no_store().apply(&mut res);
        res
    }
}

/// Not around a [`Public`] answer, which is the same for everyone and kept by shared caches: an
/// answer cannot be both, so it does not compile.
///
/// ```compile_fail,E0277
/// use corten::prelude::*;
/// use std::time::Duration;
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home)]
///     pub struct Home;
/// }
///
/// async fn home(req: Req) -> NoStore<Public<HtmlResult>> {
///     let page = req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main>"Home"</main></body></html> });
///     NoStore(Public::new(Duration::from_secs(60), page))
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// Around any other answer it does:
///
/// ```
/// use corten::prelude::*;
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home)]
///     pub struct Home;
/// }
///
/// async fn home(req: Req) -> NoStore<HtmlResult> {
///     NoStore(req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main>"Home"</main></body></html> }))
/// }
/// # fn main() { let _ = url::router(); }
/// ```
impl<A: Answer> Answer for NoStore<A>
where
    A::Inputs: Unshared,
{
    const FORMAT: Format = A::FORMAT;
    const PAGE: bool = A::PAGE;
    const KEEPS_STAGES: bool = A::KEEPS_STAGES;
    const STANDALONE: sealed::Standalone = A::STANDALONE;
    type Inputs = A::Inputs;
    type Rows = A::Rows;
    type Kind = <A::Kind as KindOf<A>>::InNoStore;
}

/// Bytes a URL can name, which [`Public::immutable`] takes: [`Media`], or `corten::Result<Media>`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not bytes a URL can name, so it cannot be immutable",
    note = "`Public::immutable` takes `Media` or `corten::Result<Media>`; a page, a redirect or JSON changes with the deploy, so give it `Public::new` with a lifetime"
)]
pub trait Immutable: sealed::Immutable {}

impl Immutable for Media {}
impl Immutable for Result<Media, Error> {}

/// A handler may read anything.
pub struct AnyInputs;

/// A handler may read only [`Anonymous`] inputs.
pub struct AnonymousInputs;

/// The inputs of an answer that is not shared ([`AnyInputs`]): what [`NoStore`] wraps.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "a `Public` answer is kept by shared caches, so it cannot be `no-store` too",
    label = "this answer is `Public`",
    note = "a route that says `no_store` (or `no_store(..)` naming this method), or a `NoStore<..>`, answers one visitor; return the answer without `Public` there, or leave this method out of `no_store`"
)]
pub trait Unshared {}
impl Unshared for AnyInputs {}

/// An input that cannot tell who is asking: no cookie, no credential header, no `Caller`. A
/// [`Public`] answer's handler takes only these. Implement it for an extractor of the app's own
/// that reads nothing about the caller. A request's cookies make a `Public::new` answer private
/// when it is sent, but not a [`Public::immutable`] one, which this marker alone keeps from
/// depending on who is asking.
#[diagnostic::on_unimplemented(
    message = "a `Public` answer is the same for everyone, so its handler cannot take `{Self}`",
    label = "`{Self}` may tell who is asking",
    note = "return a private answer, or implement `corten::answer::Anonymous` for an extractor of the app's own that never reads who is asking"
)]
pub trait Anonymous {
    /// Whether all it reads of a page's request is what the app keeps a `Public` page by
    /// (`crate::kept`): the URL, the `Host` and the language asked for. Not so for an extractor
    /// of the app's own, which may read another header and still not tell who is asking, so a
    /// page whose handler takes one is made for every request. An app cannot say otherwise: the
    /// constant's type is one it cannot name.
    ///
    /// ```compile_fail,E0326
    /// struct Device;
    ///
    /// impl corten::answer::Anonymous for Device {
    ///     const KEYED: bool = true;
    /// }
    /// ```
    ///
    /// ```compile_fail,E0603
    /// struct Device;
    ///
    /// impl corten::answer::Anonymous for Device {
    ///     const KEYED: corten::answer::sealed::Keyed = corten::answer::sealed::Keyed(true);
    /// }
    /// ```
    ///
    /// Corten's own inputs are keyed only as Corten fills them: a `Form` of a type its extractor
    /// cannot read, which only an extractor of the app's own could fill, is not one at all.
    /// `State<T>` is keyed for any `T`, as this cannot see the router's state; a page whose
    /// `State<T>` an extractor of the app's own fills for that state is not kept all the same,
    /// since the router asks which implementation fills each argument when the route is built.
    ///
    /// ```
    /// fn input<T: corten::answer::Anonymous>() {}
    /// input::<corten::Form<String>>();
    /// ```
    ///
    /// ```compile_fail,E0277
    /// fn input<T: corten::answer::Anonymous>() {}
    /// struct Raw;
    /// input::<corten::Form<Raw>>();
    /// ```
    #[doc(hidden)]
    const KEYED: sealed::Keyed = sealed::Keyed(false);

    /// Whether it is keyed in a place before the handler's last, where Corten fills only what
    /// reads the request's head (`FromRequestParts`): a `Form` there is the app's own.
    #[doc(hidden)]
    const KEYED_BEFORE_LAST: sealed::Keyed = Self::KEYED;
}

// Each is keyed only with the bounds Corten's own extractor for it has, so a type that falls
// outside them, which the app could fill with an extractor of its own for Corten's type, is not.
impl<R: crate::route::FromUrl + ?Sized> Anonymous for crate::route::Params<R>
where
    R::Path: crate::route::__private::ReadPath,
    R::Params: Send,
{
    const KEYED: sealed::Keyed = sealed::Keyed(true);
}
impl<T: serde::de::DeserializeOwned> Anonymous for crate::Form<T> {
    const KEYED: sealed::Keyed = sealed::Keyed(true);
    // Corten reads a form only as the last argument, from the body.
    const KEYED_BEFORE_LAST: sealed::Keyed = sealed::Keyed(false);
}
impl<T> Anonymous for State<T> {
    const KEYED: sealed::Keyed = sealed::Keyed(true);
}
impl Anonymous for Req {
    const KEYED: sealed::Keyed = sealed::Keyed(true);
}
impl Anonymous for Signal {
    const KEYED: sealed::Keyed = sealed::Keyed(true);
}
impl Anonymous for Method {
    const KEYED: sealed::Keyed = sealed::Keyed(true);
}
impl Anonymous for Uri {
    const KEYED: sealed::Keyed = sealed::Keyed(true);
}
// Corten fills an `Option` only through `OptionalFromRequestParts`, which none of its keyed
// inputs implement, so an `Option` of one is filled by the app's own code: not keyed.
impl<T: Anonymous> Anonymous for Option<T> {}
// What these read is not in the key (a body, where a stream stopped): a page whose handler takes
// one is not kept.
impl<T> Anonymous for crate::form::Upload<T> {}
impl Anonymous for crate::LiveSince {}
#[cfg(feature = "json")]
impl<T> Anonymous for crate::Json<T> {}
#[cfg(feature = "feed")]
impl Anonymous for corten_feed::Since {}

/// Every argument is [`Anonymous`].
#[doc(hidden)]
pub trait AllAnonymous {
    /// Every argument is one the kept page's key covers ([`Anonymous::KEYED`]).
    const KEYED: bool;
}

/// An input a route that says `unstaged` may take: its URL. No stage runs there, so nothing gives
/// the request its signal, its nonce or who is asking, and an extractor that reads one of those
/// (`Req`, `Signal`, `Nonce`, `Caller`, `ClientIp`) does not compile. Nor does one that reads the
/// headers (`HeaderMap`, the whole `Request`), which carry the visitor's cookies and credentials,
/// since no stage keeps a shared cache from storing what an unstaged handler made of them; nor one
/// that reads the body (`Bytes`, `String`, `Form`, `Json`, `Upload`): no deadline ends a client
/// that sends it a byte at a time, and no same-origin check keeps another site from posting it.
/// Implement it for an extractor of the app's own that reads none of these.
#[diagnostic::on_unimplemented(
    message = "a route that says `unstaged` runs no stage, so its handler cannot take `{Self}`",
    label = "`{Self}` reads what a stage gives the request, its headers, or its body",
    note = "take the request's method and URL (Params, Method, Uri) or the module's State, or leave unstaged out so the route gets every stage; an extractor of the app's own that reads none of those implements `corten::answer::Unstaged`"
)]
pub trait Unstaged {}

impl<R: crate::route::FromUrl + ?Sized> Unstaged for crate::route::Params<R> {}
impl<T> Unstaged for State<T> {}
impl Unstaged for Method {}
impl Unstaged for Uri {}

/// Every argument is [`Unstaged`].
#[doc(hidden)]
pub trait AllUnstaged {}
impl AllUnstaged for () {}

/// Whether an answer's [`Answer::Inputs`] allows the handler's arguments.
#[doc(hidden)]
pub trait Accepts<Args> {
    /// The answer is the same for everyone ([`Public`], the only one with [`AnonymousInputs`]).
    const SHARED: bool = false;
    /// And all its handler reads of a page's request is what the app keeps the page by.
    const KEYED: bool = false;
}
impl<A> Accepts<A> for AnyInputs {}
impl<A: AllAnonymous> Accepts<A> for AnonymousInputs {
    const SHARED: bool = true;
    const KEYED: bool = A::KEYED;
}

/// A handler's arguments and result, by the shapes Corten's `Handler` uses.
#[doc(hidden)]
pub trait Signature<T> {
    type Args;
    type Out;
}

impl<F, Fut> Signature<((),)> for F
where
    F: FnOnce() -> Fut,
    Fut: Future,
{
    type Args = ();
    type Out = Fut::Output;
}

impl AllAnonymous for () {
    const KEYED: bool = true;
}

/// For one arity, `Holds<T, At<N>>` with `T` at each position `N` in turn: the arguments before it
/// keep their names, the one at it is `T`, the rest keep theirs.
/// The positions are literals, not `$at + 1`, so an error names `At<2>` rather than an anonymous
/// constant.
macro_rules! holds {
    ([$($before:ident)*] [] [$($at:tt)*]) => {};
    ([$($before:ident)*] [$here:ident $($after:ident)*] [$at:tt $($rest:tt)*]) => {
        impl<T, $($before,)* $($after,)*> Holds<T, At<$at>> for ($($before,)* T, $($after,)*) {}
        impl<T, $($before,)* $($after,)*> held::Sealed<T, At<$at>> for ($($before,)* T, $($after,)*) {}
        holds!([$($before)* $here] [$($after)*] [$($rest)*]);
    };
}

/// Each argument keyed in its place: the last as Corten fills it there, the others as it fills
/// one before the last.
macro_rules! keyed {
    ($last:ident) => { $last::KEYED.0 };
    ($first:ident, $($rest:ident),+) => { $first::KEYED_BEFORE_LAST.0 && keyed!($($rest),+) };
}

macro_rules! arities {
    ($($ty:ident),*) => {
        impl<F, Fut, M, $($ty,)*> Signature<(M, $($ty,)*)> for F
        where
            F: FnOnce($($ty,)*) -> Fut,
            Fut: Future,
        {
            type Args = ($($ty,)*);
            type Out = Fut::Output;
        }

        impl<$($ty: Anonymous,)*> AllAnonymous for ($($ty,)*) {
            const KEYED: bool = keyed!($($ty),*);
        }
        impl<$($ty: Unstaged,)*> AllUnstaged for ($($ty,)*) {}
        impl<const DEADLINE: bool, const ERROR_PAGES: bool, $($ty: crate::stage::Reads<DEADLINE, ERROR_PAGES>,)*>
            crate::stage::AllRead<DEADLINE, ERROR_PAGES> for ($($ty,)*) {}
        impl<const SAME_ORIGIN: bool, $($ty: crate::stage::Crosses<SAME_ORIGIN>,)*> crate::stage::AllCross<SAME_ORIGIN> for ($($ty,)*) {}
        impl<$($ty: crate::stage::UncheckedOrigin,)*> crate::stage::AllUnchecked for ($($ty,)*) {}
        impl<$($ty: crate::stage::Standalone,)*> crate::stage::AllStandalone for ($($ty,)*) {}

        holds!([] [$($ty)*] [0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15]);
    };
}

arities!(A1);
arities!(A1, A2);
arities!(A1, A2, A3);
arities!(A1, A2, A3, A4);
arities!(A1, A2, A3, A4, A5);
arities!(A1, A2, A3, A4, A5, A6);
arities!(A1, A2, A3, A4, A5, A6, A7);
arities!(A1, A2, A3, A4, A5, A6, A7, A8);
arities!(A1, A2, A3, A4, A5, A6, A7, A8, A9);
arities!(A1, A2, A3, A4, A5, A6, A7, A8, A9, A10);
arities!(A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, A11);
arities!(A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, A11, A12);
arities!(A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, A11, A12, A13);
arities!(A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, A11, A12, A13, A14);
arities!(A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, A11, A12, A13, A14, A15);
arities!(A1, A2, A3, A4, A5, A6, A7, A8, A9, A10, A11, A12, A13, A14, A15, A16);

/// The position of an argument, for [`Holds`].
#[doc(hidden)]
pub struct At<const N: usize>;

/// The handler's arguments include `T` (`I` is where, found by the compiler). A routes module
/// with `caller = Viewer` holds every handler in it to taking `Caller<Viewer>`, and a route with a
/// parameter in its path its handlers to taking its `Params`. Sealed, so an app cannot say a handler
/// takes what it does not:
///
/// ```compile_fail,E0277
/// use corten::{http::Method, prelude::*, Params};
///
/// #[corten::routes]
/// mod url {
///     #[route("/figure/{id}", get = figure)]
///     pub struct Figure {
///         pub id: u64,
///     }
/// }
///
/// struct Mine;
/// impl corten::answer::Holds<Params<url::Figure>, Mine> for (Method,) {}
///
/// async fn figure(_: Method) -> &'static str {
///     "42"
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "this handler's route needs `{T}`, and the handler does not take it",
    label = "this handler",
    note = "add `{T}` to the handler's arguments: every route of a module with `caller = ..` takes its `Caller<..>`, and a route with a parameter in its path its own `Params<..>`"
)]
pub trait Holds<T, I>: held::Sealed<T, I> {}

/// No requirement: `()`.
#[doc(hidden)]
pub struct Free;
impl<A> Holds<(), Free> for A {}

mod held {
    pub trait Sealed<T, I> {}
    impl<A> Sealed<(), super::Free> for A {}
}

/// On a failed response from a JSON route, before or after its handler ran (a path that does not
/// parse too): the route answers JSON.
#[derive(Clone, Copy)]
pub(crate) struct Answered;

/// A handler with its answer in its type: what `get = handler` builds.
#[doc(hidden)]
pub struct Endpoint<H, O> {
    pub(crate) handler: H,
    pub(crate) answer: PhantomData<fn() -> O>,
    /// The answer is [`Public`] (its inputs are [`AnonymousInputs`]).
    pub(crate) shared: bool,
    /// And each input is one the kept answer's key covers ([`Anonymous::KEYED`]).
    pub(crate) keyed: bool,
}

impl<H: Clone, O> Clone for Endpoint<H, O> {
    fn clone(&self) -> Self {
        Endpoint { handler: self.handler.clone(), answer: PhantomData, shared: self.shared, keyed: self.keyed }
    }
}

/// A JSON route's failure marked as one, which the stages leave as it is.
#[inline]
fn mark<O: Answer>(res: &mut Response) {
    // A constant: an HTML route's check compiles away.
    if matches!(O::FORMAT, Format::Json) && (res.status().is_client_error() || res.status().is_server_error()) {
        res.extensions_mut().insert(Answered);
    }
    // A page with places from a route whose answer type says it is not one: a write's own page,
    // filled after its handler, starts no read for it, as such a route's `GET` does not
    // (`crate::layout::fill_made_early`). Also a constant for a page route.
    if !O::PAGE && res.extensions().get::<crate::layout::Pending>().is_some() {
        res.extensions_mut().insert(crate::layout::NotAPageAnswer);
    }
}

pin_project_lite::pin_project! {
    /// A route's answer as its handler makes it, [`mark`]ed. One that may be `Public`
    /// (`IntoResponse::may_share`: a `Public` answer, a page or a JSON answer, whose response the
    /// handler may replace with a `Public` one it converted, or a type of the app's own, which
    /// may hold one; known from the answer's type, so a route of text, `Json<T>` alone, a status,
    /// a file, a relay, a live stream or a feed does none of this) is
    /// watched for a form's new submit key drawn in the handler's polls however it was rendered
    /// (into JSON or text, into a file, or to a string placed in a page as markup)
    /// ([`crate::form::KeyWatch`]): an answer whose handler drew one is the request's alone
    /// ([`crate::cache::Unrepeatable`]), so no cache gives it to another visitor and the app does
    /// not keep it. A page's render marks a key it drew itself; this sees the rest. The answer is
    /// marked where it is polled to, and the watch is held beside the handler's work, so neither
    /// is moved again. The answer alone is marked: it comes back to the stages past the route's
    /// side of the chain (`middleware::Keyed`), which marks the signal they hold
    /// ([`crate::Signal::mark_key_drawn`]) before any middleware sees the answer, so a middleware
    /// that makes a new response of this one does not take the mark away.
    pub(crate) struct Made<F, O> {
        #[pin]
        made: F,
        watch: crate::form::KeyWatch,
        answer: PhantomData<fn() -> O>,
    }
}

impl<F: Future<Output = Response>, O: Answer> Made<F, O> {
    /// `made` as the route's answer.
    #[inline]
    fn new(made: F) -> Self {
        Made { made, watch: Default::default(), answer: PhantomData }
    }
}

impl<F: Future<Output = Response>, O: Answer> Future for Made<F, O> {
    type Output = Response;

    #[inline]
    fn poll(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<Response> {
        let this = self.project();
        let watched = <O as IntoResponse>::may_share().0;
        let mut polled = if watched { this.watch.poll(this.made, cx) } else { this.made.poll(cx) };
        if let std::task::Poll::Ready(res) = &mut polled {
            mark::<O>(res);
            if watched && this.watch.drew() {
                crate::cache::unrepeatable(res);
            }
        }
        polled
    }
}

impl<H, T, S, O> Handler<T, S> for Endpoint<H, O>
where
    H: Handler<T, S>,
    O: Answer + 'static,
    S: Send + 'static,
    T: 'static,
{
    type Output = Response;

    const ACTION_PATCHES: bool = <O::Kind as AnswerKind>::PATCHES;
    const READ: sealed::Read = if H::URL_ONLY { O::READ } else { sealed::Read::Ordinary };
    const WRITE: sealed::Read = if H::PLANNED_BODY { O::READ } else { sealed::Read::Ordinary };
    const PLANNED_TYPE: bool = H::PLANNED_TYPE;
    const DISCARDS_BARE_REQUEST: bool = H::DISCARDS_BARE_REQUEST;
    const FILLED_BY_CORTEN: bool = H::FILLED_BY_CORTEN;

    fn keeps(&self) -> Option<crate::kept::Shape> {
        self.public()?.ok()
    }

    fn public(&self) -> Option<Result<crate::kept::Shape, crate::kept::Verdict>> {
        use crate::kept::{Shape, Verdict};
        if !self.shared {
            return None;
        }
        Some(if !self.keyed || !H::FILLED_BY_CORTEN {
            Err(Verdict::Unkeyed)
        } else if O::PAGE {
            Ok(Shape::Page)
        } else if O::WHOLE.0 {
            Ok(Shape::Body)
        } else {
            Err(Verdict::NotWhole)
        })
    }

    #[inline]
    fn read(
        self,
        req: Request,
        matched: crate::router::MatchedPath,
        state: S,
        fields: crate::app::ReadOutput,
    ) -> impl Future<Output = Response> + Send + 'static {
        Made::<_, O>::new(self.handler.read(req, matched, state, fields))
    }

    #[inline]
    fn write(
        self,
        req: Request,
        matched: crate::router::MatchedPath,
        state: S,
        fields: crate::app::ReadFields,
        limit: usize,
    ) -> impl Future<Output = Response> + Send + 'static {
        Made::<_, O>::new(self.handler.write(req, matched, state, fields, limit))
    }

    #[inline]
    fn call(self, mut req: Request, state: S) -> impl Future<Output = Response> + Send + 'static {
        // A whole document's layout reads (`crate::LayoutRead`) start as its page route is called,
        // after the middleware, beside the handler's own reads.
        if let Some(here) = req.extensions().get::<crate::layout::StartHere>().cloned() {
            here.arrive(&mut req, O::PAGE, self.shared);
        }
        // A `Public` answer is the same for everyone: written as for a visitor whose zone is not
        // known, its live part's fragments too. A debug build marks it without `zones` as well,
        // to say so when it reads a value provided for the request (`Req::provided`).
        #[cfg(any(feature = "zones", debug_assertions))]
        if self.shared {
            if let Some(signal) = req.extensions().get::<crate::Signal>() {
                signal.mark_for_everyone();
            }
        }
        // For a write eligible for late fill (#1370), only a route whose answer type can be a
        // page keeps the request's head, and fills it if the handler renders a whole page.
        // Known here, as a constant: a route that answers patches alone
        // (`HtmlResult<Patches>`), JSON or text keeps none. A `GET` or `HEAD` looks no further.
        let page = O::PAGE && !Self::ACTION_PATCHES && !self.shared;
        let late = crate::layout::reaches_late_route(&mut req);
        // Each answer is made where it is returned: made first and then moved into its variant, the
        // handler's future (which holds the request) was copied twice more on every request
        // (callgrind, a whole `GET`).
        if late && page {
            // Boxed, so every other request's future stays the size it was.
            futures_util::future::Either::Right(Box::pin(crate::layout::fill_after(
                crate::layout::at_late_route(&req),
                Made::<_, O>::new(self.handler.call(req, state)),
            )) as std::pin::Pin<Box<dyn Future<Output = Response> + Send>>)
        } else {
            futures_util::future::Either::Left(Made::<_, O>::new(self.handler.call(req, state)))
        }
    }
}

#[cfg(test)]
mod tests {
    /// The handler argument lists a route can hold to a type, written out rather than taken from
    /// `holds!`: every position of every arity, 136 in all (#933). `Free` holds for any list.
    #[test]
    fn every_position_of_each_arity_holds_its_type() {
        fn holds<T, const N: usize, A: super::Holds<T, super::At<N>>>() {}
        fn free<A: super::Holds<(), super::Free>>() {}
        holds::<char, 0, (char,)>();
        holds::<char, 0, (char, u8)>();
        holds::<char, 1, (u8, char)>();
        holds::<char, 0, (char, u8, u8)>();
        holds::<char, 1, (u8, char, u8)>();
        holds::<char, 2, (u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8)>();
        holds::<char, 3, (u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char, u8)>();
        holds::<char, 5, (u8, u8, u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8, u8, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char, u8, u8)>();
        holds::<char, 5, (u8, u8, u8, u8, u8, char, u8)>();
        holds::<char, 6, (u8, u8, u8, u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8, u8, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8, u8, u8, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char, u8, u8, u8)>();
        holds::<char, 5, (u8, u8, u8, u8, u8, char, u8, u8)>();
        holds::<char, 6, (u8, u8, u8, u8, u8, u8, char, u8)>();
        holds::<char, 7, (u8, u8, u8, u8, u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8, u8, u8, u8, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char, u8, u8, u8, u8)>();
        holds::<char, 5, (u8, u8, u8, u8, u8, char, u8, u8, u8)>();
        holds::<char, 6, (u8, u8, u8, u8, u8, u8, char, u8, u8)>();
        holds::<char, 7, (u8, u8, u8, u8, u8, u8, u8, char, u8)>();
        holds::<char, 8, (u8, u8, u8, u8, u8, u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char, u8, u8, u8, u8, u8)>();
        holds::<char, 5, (u8, u8, u8, u8, u8, char, u8, u8, u8, u8)>();
        holds::<char, 6, (u8, u8, u8, u8, u8, u8, char, u8, u8, u8)>();
        holds::<char, 7, (u8, u8, u8, u8, u8, u8, u8, char, u8, u8)>();
        holds::<char, 8, (u8, u8, u8, u8, u8, u8, u8, u8, char, u8)>();
        holds::<char, 9, (u8, u8, u8, u8, u8, u8, u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 5, (u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8)>();
        holds::<char, 6, (u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8)>();
        holds::<char, 7, (u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8)>();
        holds::<char, 8, (u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8)>();
        holds::<char, 9, (u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8)>();
        holds::<char, 10, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 5, (u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 6, (u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8)>();
        holds::<char, 7, (u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8)>();
        holds::<char, 8, (u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8)>();
        holds::<char, 9, (u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8)>();
        holds::<char, 10, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8)>();
        holds::<char, 11, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 5, (u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 6, (u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 7, (u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8)>();
        holds::<char, 8, (u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8)>();
        holds::<char, 9, (u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8)>();
        holds::<char, 10, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8)>();
        holds::<char, 11, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8)>();
        holds::<char, 12, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 5, (u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 6, (u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 7, (u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 8, (u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8)>();
        holds::<char, 9, (u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8)>();
        holds::<char, 10, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8)>();
        holds::<char, 11, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8)>();
        holds::<char, 12, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8)>();
        holds::<char, 13, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 5, (u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 6, (u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 7, (u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 8, (u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 9, (u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8)>();
        holds::<char, 10, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8)>();
        holds::<char, 11, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8)>();
        holds::<char, 12, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8)>();
        holds::<char, 13, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8)>();
        holds::<char, 14, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char)>();
        holds::<char, 0, (char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 1, (u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 2, (u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 3, (u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 4, (u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 5, (u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 6, (u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 7, (u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 8, (u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 9, (u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8, u8)>();
        holds::<char, 10, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8, u8)>();
        holds::<char, 11, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8, u8)>();
        holds::<char, 12, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8, u8)>();
        holds::<char, 13, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8, u8)>();
        holds::<char, 14, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char, u8)>();
        holds::<char, 15, (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, char)>();
        free::<()>();
        free::<(u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8)>();
    }

    #[test]
    fn a_download_s_name_is_quoted_when_plain_and_encoded_when_not() {
        use super::disposition;
        assert_eq!(disposition("attachment", "shipments-2026-10-29.csv"), r#"attachment; filename="shipments-2026-10-29.csv""#);
        assert_eq!(disposition("inline", "packing slips.pdf"), r#"inline; filename="packing slips.pdf""#);
        assert_eq!(disposition("attachment", ""), "attachment", "the browser names it from the URL");
        // Not ASCII: a fallback, then the exact name, each byte of its UTF-8 encoded.
        assert_eq!(
            disposition("attachment", "Pokémon ✓.csv"),
            r#"attachment; filename="Pok_mon _.csv"; filename*=UTF-8''Pok%C3%A9mon%20%E2%9C%93.csv"#
        );
        // A quote, a backslash or a line break cannot end the parameter or the header.
        assert_eq!(
            disposition("attachment", "a\"b\\c\r\nSet-Cookie: x=1;.csv"),
            r#"attachment; filename="a_b_c__Set-Cookie: x=1;.csv"; filename*=UTF-8''a%22b%5Cc%0D%0ASet-Cookie%3A%20x%3D1%3B.csv"#
        );
        // Some clients decode % in `filename`, so a name with one has the exact form too.
        assert_eq!(disposition("attachment", "100%.txt"), r#"attachment; filename="100_.txt"; filename*=UTF-8''100%25.txt"#);
        // Some decode RFC 2047 in `filename`, which would swap the name for another.
        assert_eq!(
            disposition("attachment", "=?UTF-8?B?ZXZpbC5leGU=?=.csv"),
            r#"attachment; filename="=_UTF-8_B_ZXZpbC5leGU=_=.csv"; filename*=UTF-8''%3D%3FUTF-8%3FB%3FZXZpbC5leGU%3D%3F%3D.csv"#
        );
        for name in ["", "a\u{0}b", "\u{7f}", "日本語.pdf", "tab\there"] {
            let value = disposition("inline", name);
            assert!(value.bytes().all(|b| (0x20..0x7f).contains(&b)), "{value}");
            assert!(http::HeaderValue::try_from(value).is_ok());
        }
    }

    /// An apostrophe separates the parts of `filename*` (RFC 8187), so one in the name is encoded.
    #[test]
    fn an_apostrophe_in_an_encoded_name_does_not_end_its_language() {
        assert_eq!(
            super::disposition("attachment", "Ash's café.csv"),
            r#"attachment; filename="Ash's caf_.csv"; filename*=UTF-8''Ash%27s%20caf%C3%A9.csv"#
        );
    }

    /// A relayed answer keeps what the upstream says of the answer, and none of what it says of its
    /// connection: the hop-by-hop headers, and each one its `Connection` names, on any line.
    #[test]
    fn a_relayed_answer_leaves_every_hop_by_hop_header_behind() {
        let mut headers = http::HeaderMap::new();
        for (name, value) in [
            ("connection", "close, X-Hop"),
            ("connection", "x-other-hop"),
            ("x-hop", "1"),
            ("x-other-hop", "1"),
            ("keep-alive", "timeout=5"),
            ("proxy-authenticate", "Basic"),
            ("proxy-authorization", "Basic YTpi"),
            ("te", "trailers"),
            ("trailer", "expires"),
            ("transfer-encoding", "chunked"),
            ("upgrade", "h2c"),
            ("etag", "\"1\""),
            ("x-kept", "1"),
        ] {
            headers.append(http::HeaderName::from_static(name), http::HeaderValue::from_static(value));
        }
        let relay = super::Relay::new(http::StatusCode::OK, headers, crate::body::Body::from("x"));
        let mut kept: Vec<&str> = relay.0.headers().keys().map(http::HeaderName::as_str).collect();
        kept.sort_unstable();
        assert_eq!(kept, ["etag", "x-kept"]);
    }

    /// A stream that makes fewer or more bytes than it said ends as a failure, never as a whole body.
    #[tokio::test]
    async fn a_stream_that_does_not_keep_its_stated_size_fails() {
        for (said, whole) in [(6, true), (7, false), (5, false), (0, false)] {
            let chunks = futures_util::stream::iter(["abc", "def"].map(|part| Ok::<_, std::io::Error>(bytes::Bytes::from(part))));
            let res = super::IntoResponse::into_response(super::Media::stream_sized("text/csv", said, chunks));
            let read = http_body_util::BodyExt::collect(res.into_body()).await;
            assert_eq!(read.is_ok(), whole, "it said {said}");
        }
    }

    #[test]
    fn a_public_answer_takes_the_app_s_headers_and_not_corten_s_or_the_connection_s() {
        for name in
            ["x-robots-tag", "link", "content-language", "etag", "last-modified", "x-cache-tag", "surrogate-key", "cache-tag"]
        {
            assert!(super::shared_header(name), "{name}");
        }
        // The caching headers a CDN reads first, which Corten removes from a page that draws a
        // submit key: the same list.
        for name in crate::cache::CDN_CACHING {
            assert!(!super::shared_header(name), "{name}");
        }
        for name in [
            "set-cookie",
            "cache-control",
            "cdn-cache-control",
            "cloudflare-cdn-cache-control",
            "vercel-cdn-cache-control",
            "surrogate-control",
            "edge-control",
            "x-accel-expires",
            "access-control-allow-origin",
            "corten-mode",
            "content-type",
            "location",
            "content-range",
            "content-disposition",
            "transfer-encoding",
            "connection",
            "te",
            "age",
            "clear-site-data",
            "permissions-policy",
        ] {
            assert!(!super::shared_header(name), "{name}");
        }
    }
}
