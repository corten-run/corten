//! Corten's handler and extractor traits: how a request becomes a handler's arguments and its
//! answer a response. They keep the names, the `Rejection` and the
//! `from_request_parts(parts, state)` signature an extractor was written against when they were
//! axum's (`docs/design.md#choice-own-extractors`), so an app's own extractors compile as they
//! were; the app names them through [`crate::extract`].
//!
//! A handler is an async function whose arguments implement [`FromRequestParts`], the last one
//! [`FromRequest`] (it may take the body), and whose result is any
//! [`IntoResponse`](crate::http::IntoResponse). A second form, in `crate::relay`, has a
//! [`RelayRequest`](crate::RelayRequest) last, which is neither, and a [`Relay`](crate::Relay) or a
//! `Result` of one as its result. The router boxes its future once.

use std::{convert::Infallible, future::Future};

use http::{request::Parts, HeaderMap, Method, StatusCode, Uri, Version};

use crate::{
    extract::BodyRejection,
    response::{CompactHeaders, IntoResponse, Response},
};

/// A request as a handler or a middleware takes it whole.
pub type Request<T = crate::body::Body> = http::Request<T>;

/// Which implementation fills an extractor: Corten's own, which reads only what Corten knows it
/// reads, or the app's, which may read any header. The kept store answers in a handler's place
/// only when Corten fills every argument (`Handler::FILLED_BY_CORTEN`), so an extractor of the
/// app's own for one of Corten's types (`State<T>` of a state of the app's) does not let a page
/// that reads a header be kept for everyone (#2031). An app cannot name the type, so it cannot
/// claim Corten's.
///
/// The second says that filling it can read the visitor's address ([`crate::ClientIp`]), which an
/// error page's request is given only where one of its extractors can or the app has a layout read
/// ([`crate::page::Asked`]).
pub struct Filled(bool, pub(crate) bool);

impl Filled {
    pub(crate) const BY_CORTEN: Self = Self(true, false);
    /// Corten's, which reads the address or has the app's code read the request's head.
    pub(crate) const BY_CORTEN_WITH_ADDRESS: Self = Self(true, true);
    const BY_APP: Self = Self(false, true);
}

type ReadUrl<T> = fn(&crate::router::MatchedPath) -> Result<T, crate::route::ParamsRejection>;

/// The reader itself proves that the argument needs only the matched URL. An app cannot
/// name this type to opt its own extractor into the plan.
#[doc(hidden)]
pub struct UrlOnly<T>(pub(crate) Option<ReadUrl<T>>);

/// Private-module proof; an app cannot classify its body reader as one of Corten's whole-body
/// readers (`Json<T>`, `String`, `Bytes`), which a planned write reads with its scope's limit and no
/// request signal, and whether it reads the request's `Content-Type` there (`Json<T>`).
#[doc(hidden)]
pub struct PlannedBody(pub(crate) bool, pub(crate) bool);

/// A value read from a request's head (its method, URL and headers, and what the stages put in
/// its extensions), which a handler takes as an argument. A refusal is `Rejection`, answered as
/// it is. A custom reader can observe the caller and cannot opt into Corten's URL-only plan:
///
/// ```compile_fail,E0326
/// use corten::extract::FromRequestParts;
/// struct Reader;
/// impl FromRequestParts<()> for Reader {
///     type Rejection = std::convert::Infallible;
///     const URL_ONLY: bool = true;
///     async fn from_request_parts(_: &mut corten::http::request::Parts, _: &()) -> Result<Self, Self::Rejection> { Ok(Reader) }
/// }
/// ```
#[diagnostic::on_unimplemented(
    message = "a request cannot fill `{Self}`",
    note = "a handler's arguments are Corten's extractors (Req, Params, Form, Caller, ..), State<T> of the routes' state, or an extractor of the app's own that implements corten::extract::FromRequestParts; axum's extractors are not read by Corten's router"
)]
pub trait FromRequestParts<S>: Sized {
    /// Which implementation fills it ([`Filled`]): the app's, unless it is Corten's own. An app's
    /// extractor cannot say otherwise:
    ///
    /// ```compile_fail,E0326
    /// use corten::{extract::FromRequestParts, http::request::Parts};
    /// use std::convert::Infallible;
    ///
    /// struct AppInput;
    /// impl FromRequestParts<()> for AppInput {
    ///     const __FILLED: bool = true;
    ///     type Rejection = Infallible;
    ///     async fn from_request_parts(_: &mut Parts, _: &()) -> Result<Self, Infallible> {
    ///         Ok(Self)
    ///     }
    /// }
    /// ```
    ///
    /// ```compile_fail,E0603
    /// use corten::handler::Filled;
    /// ```
    #[doc(hidden)]
    const __FILLED: Filled = Filled::BY_APP;

    /// What answers the request when the value cannot be read.
    type Rejection: IntoResponse;

    /// Only Corten's URL readers set this. Other extractors may observe the signal or the caller.
    #[doc(hidden)]
    const URL_ONLY: UrlOnly<Self> = UrlOnly(None);

    /// Reads the value from the request's head.
    fn from_request_parts(parts: &mut Parts, state: &S) -> impl Future<Output = Result<Self, Self::Rejection>> + Send;
}

/// A value read from a request's head that a handler may go without, as `Option<T>`: `None`
/// where the request does not have it, a refusal (`Rejection`) where it has it and it is wrong.
pub trait OptionalFromRequestParts<S>: Sized {
    #[doc(hidden)]
    const __FILLED: Filled = Filled::BY_APP;

    /// What answers the request when what it has cannot be read.
    type Rejection: IntoResponse;

    /// Reads the value from the request's head, if it has one.
    fn from_request_parts(parts: &mut Parts, state: &S) -> impl Future<Output = Result<Option<Self>, Self::Rejection>> + Send;
}

pub(crate) mod private {
    /// A [`super::FromRequest`] that reads the whole request.
    #[derive(Debug, Clone, Copy)]
    pub enum ViaRequest {}

    /// A [`super::FromRequest`] that is a [`super::FromRequestParts`].
    #[derive(Debug, Clone, Copy)]
    pub enum ViaParts {}
}

/// A value read from the whole request, its body included, which only a handler's last argument
/// may be ([`crate::Form`], [`crate::Json`], [`crate::Upload`], the [`Request`] itself). Every
/// [`FromRequestParts`] is one too.
#[diagnostic::on_unimplemented(
    message = "a request cannot fill `{Self}`",
    note = "a handler's last argument may read the body (Form, Json, Upload, the whole Request); an extractor of the app's own implements corten::extract::FromRequest or FromRequestParts; axum's extractors are not read by Corten's router"
)]
pub trait FromRequest<S, M = private::ViaRequest>: Sized {
    #[doc(hidden)]
    const __FILLED: Filled = Filled::BY_APP;

    /// What answers the request when the value cannot be read.
    type Rejection: IntoResponse;

    #[doc(hidden)]
    const URL_ONLY: UrlOnly<Self> = UrlOnly(None);

    /// Only Corten's `Json<T>`, `String` and `Bytes` set this. Every other reader, an app's own
    /// included, may read the signal or a field the plan does not admit:
    ///
    /// ```compile_fail,E0326
    /// use corten::extract::FromRequest;
    /// struct Body;
    /// impl FromRequest<()> for Body {
    ///     type Rejection = std::convert::Infallible;
    ///     const PLANNED_BODY: bool = true;
    ///     async fn from_request(_: corten::http::Request, _: &()) -> Result<Self, Self::Rejection> { Ok(Body) }
    /// }
    /// ```
    #[doc(hidden)]
    const PLANNED_BODY: PlannedBody = PlannedBody(false, false);

    /// Reads the value from the request.
    fn from_request(req: Request, state: &S) -> impl Future<Output = Result<Self, Self::Rejection>> + Send;

    /// Called only for a reader that sets `PLANNED_BODY`, by a planned write, with the scope's body
    /// limit given directly instead of on the request's signal. Any other reader is read whole.
    #[doc(hidden)]
    fn __from_planned(
        headers: &HeaderMap,
        body: crate::body::Body,
        limit: usize,
        state: &S,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        let _ = limit;
        let mut req = Request::new(body);
        *req.headers_mut() = headers.clone();
        Self::from_request(req, state)
    }
}

impl<S: Send + Sync, T: FromRequestParts<S>> FromRequest<S, private::ViaParts> for T {
    const __FILLED: Filled = <T as FromRequestParts<S>>::__FILLED;
    type Rejection = <T as FromRequestParts<S>>::Rejection;
    const URL_ONLY: UrlOnly<Self> = T::URL_ONLY;

    fn from_request(req: Request, state: &S) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        let (mut parts, _) = req.into_parts();
        async move {
            let value = T::from_request_parts(&mut parts, state).await;
            crate::h1::head::give_back(parts);
            value
        }
    }
}

impl<S: Send + Sync, T: OptionalFromRequestParts<S>> FromRequestParts<S> for Option<T> {
    const __FILLED: Filled = <T as OptionalFromRequestParts<S>>::__FILLED;
    type Rejection = <T as OptionalFromRequestParts<S>>::Rejection;

    #[inline]
    fn from_request_parts(parts: &mut Parts, state: &S) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        <T as OptionalFromRequestParts<S>>::from_request_parts(parts, state)
    }
}

/// The value, or the refusal that would have answered the request, for a handler that answers
/// it itself.
impl<S: Send + Sync, T: FromRequestParts<S>> FromRequestParts<S> for Result<T, T::Rejection> {
    const __FILLED: Filled = <T as FromRequestParts<S>>::__FILLED;
    type Rejection = Infallible;

    #[inline]
    fn from_request_parts(parts: &mut Parts, state: &S) -> impl Future<Output = Result<Self, Infallible>> + Send {
        let read = T::from_request_parts(parts, state);
        async move { Ok(read.await) }
    }
}

/// The value read from the whole request, or the refusal that would have answered it.
impl<S: Send + Sync, T: FromRequest<S>> FromRequest<S> for Result<T, T::Rejection> {
    const __FILLED: Filled = <T as FromRequest<S>>::__FILLED;
    type Rejection = Infallible;

    #[inline]
    fn from_request(req: Request, state: &S) -> impl Future<Output = Result<Self, Infallible>> + Send {
        let read = T::from_request(req, state);
        async move { Ok(read.await) }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Method {
    const __FILLED: Filled = Filled::BY_CORTEN;
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(parts.method.clone())
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Uri {
    const __FILLED: Filled = Filled::BY_CORTEN;
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(parts.uri.clone())
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Version {
    const __FILLED: Filled = Filled::BY_CORTEN;
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(parts.version)
    }
}

/// The request's headers, copied.
impl<S: Send + Sync> FromRequestParts<S> for HeaderMap {
    const __FILLED: Filled = Filled::BY_CORTEN;
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(parts.headers.clone())
    }
}

/// The whole request, for a handler that reads it as it came (its body with
/// [`crate::extract::bytes_up_to`]).
impl<S: Send + Sync> FromRequest<S> for Request {
    const __FILLED: Filled = Filled::BY_CORTEN;
    type Rejection = Infallible;

    async fn from_request(req: Request, _: &S) -> Result<Self, Infallible> {
        Ok(req)
    }
}

/// The whole body as [`crate::http::Bytes`], refused with a `413` over the route's limit
/// ([`crate::App::body_limit`], 2 MiB unless set; [`BodyRejection`]).
impl<S: Send + Sync> FromRequest<S> for bytes::Bytes {
    const __FILLED: Filled = Filled::BY_CORTEN;
    type Rejection = BodyRejection;
    const PLANNED_BODY: PlannedBody = PlannedBody(true, false);

    async fn from_request(req: Request, _: &S) -> Result<Self, BodyRejection> {
        let limit = crate::extract::body_limit(req.extensions())?;
        crate::extract::whole(crate::extract::into_body(req), limit).await
    }

    /// The same read with the scope's limit given by the planned write.
    async fn __from_planned(_: &HeaderMap, body: crate::body::Body, limit: usize, _: &S) -> Result<Self, BodyRejection> {
        crate::extract::whole(body, limit).await
    }
}

/// The whole body as text, refused with a `400` when it is not UTF-8 and a `413` over the
/// route's limit ([`crate::App::body_limit`], 2 MiB unless set; [`BodyRejection`]).
impl<S: Send + Sync> FromRequest<S> for String {
    const __FILLED: Filled = Filled::BY_CORTEN;
    type Rejection = BodyRejection;

    const PLANNED_BODY: PlannedBody = PlannedBody(true, false);

    async fn from_request(req: Request, _: &S) -> Result<Self, BodyRejection> {
        let limit = crate::extract::body_limit(req.extensions())?;
        text(crate::extract::whole(crate::extract::into_body(req), limit).await?)
    }

    /// The same read with the scope's limit given by the planned write.
    async fn __from_planned(_: &HeaderMap, body: crate::body::Body, limit: usize, _: &S) -> Result<Self, BodyRejection> {
        text(crate::extract::whole(body, limit).await?)
    }
}

/// A whole body as `String`'s text, or its `400`.
fn text(bytes: bytes::Bytes) -> Result<String, BodyRejection> {
    String::from_utf8(bytes.into()).map_err(|error| {
        BodyRejection::new(StatusCode::BAD_REQUEST, format!("Request body didn't contain valid UTF-8: {}", error.utf8_error()))
    })
}

/// The body as it comes, unread, for a handler that reads it itself
/// ([`crate::extract::pieces_up_to`]).
impl<S: Send + Sync> FromRequest<S> for crate::http::Body {
    const __FILLED: Filled = Filled::BY_CORTEN;
    type Rejection = BodyRejection;

    async fn from_request(req: Request, _: &S) -> Result<Self, BodyRejection> {
        crate::extract::body_signal(req.extensions())?;
        Ok(req.into_body())
    }
}

/// A part of the routes' state `T` a handler takes (`State<Market>`), or that an extractor of the
/// app's own reads ([`crate::extract`]): `#[derive(FromRef)]` writes it for each field, and every
/// `Clone` state is a part of itself.
pub trait FromRef<T> {
    /// The part, out of the whole state.
    fn from_ref(input: &T) -> Self;
}

impl<T: Clone> FromRef<T> for T {
    #[inline]
    fn from_ref(input: &T) -> Self {
        input.clone()
    }
}

/// A part of the routes' state (`#[corten::routes(state = T)]`), or all of it, taken by a
/// handler as `State(lists): State<Lists>` where `Lists: FromRef<T>`.
#[derive(Debug, Default, Clone, Copy)]
pub struct State<S>(pub S);

impl<Outer: Send + Sync, Inner: FromRef<Outer>> FromRequestParts<Outer> for State<Inner> {
    const __FILLED: Filled = Filled::BY_CORTEN;
    type Rejection = Infallible;

    async fn from_request_parts(_: &mut Parts, state: &Outer) -> Result<Self, Infallible> {
        Ok(State(Inner::from_ref(state)))
    }
}

impl<S> std::ops::Deref for State<S> {
    type Target = S;

    fn deref(&self) -> &S {
        &self.0
    }
}

impl<S> std::ops::DerefMut for State<S> {
    fn deref_mut(&mut self) -> &mut S {
        &mut self.0
    }
}

/// What a route calls: an async function whose arguments a request fills and whose result is a
/// response, with the state `S` it is given. `T` is the arguments' types, which tell one arity's
/// impl from another's. Public in a private module: functions an app calls name it as a bound,
/// and an app cannot name or implement it.
pub trait Handler<T, S>: Clone + Send + Sync + Sized + 'static {
    /// The value before conversion; internal handlers wrapping an HTTP response use `Response`.
    type Output: IntoResponse;

    const URL_ONLY: bool = false;
    const READ: crate::answer::sealed::Read = crate::answer::sealed::Read::Ordinary;
    /// Every argument but the last is a URL reader and the last is one of Corten's whole-body
    /// readers, `Json<T>`, `String` or `Bytes` ([`FromRequest::PLANNED_BODY`]).
    const PLANNED_BODY: bool = false;
    /// The last reader of a planned write reads the request's `Content-Type` (`Json<T>`,
    /// [`FromRequest::PLANNED_BODY`]), which the planned write puts in the request's map for it.
    #[doc(hidden)]
    const PLANNED_TYPE: bool = false;
    const WRITE: crate::answer::sealed::Read = crate::answer::sealed::Read::Ordinary;
    /// Whether startup may bind [`Handler::read`] or [`Handler::write`]. Each is a constant on its
    /// own, so a handler that never binds one compiles neither its future nor its plan's.
    #[doc(hidden)]
    const BINDS_READ: bool = !matches!(Self::READ, crate::answer::sealed::Read::Ordinary);
    #[doc(hidden)]
    const BINDS_WRITE: bool = !matches!(Self::WRITE, crate::answer::sealed::Read::Ordinary);

    /// The typed route's answer is a patch in action mode.
    const ACTION_PATCHES: bool = false;

    /// Calling this handler with no request extensions cannot expose the request to app code.
    const DISCARDS_BARE_REQUEST: bool = false;

    /// Corten's own implementation fills every argument ([`Filled`]), so what the handler reads
    /// is what Corten knows its extractors read, and the kept store may answer in its place
    /// (`answer::Endpoint::public`). No default: each handler, wrapper and stand-in says.
    const FILLED_BY_CORTEN: bool;

    /// The typed route's answer is one that is the same for everyone (`Public`), a page or a
    /// whole body (JSON, text, a file), which the app keeps and gives again
    /// in the handler's place ([`crate::kept`]).
    fn keeps(&self) -> Option<crate::kept::Shape> {
        None
    }

    /// Of a typed route whose answer is `Public`: what it is kept as ([`Handler::keeps`]), or why
    /// a release build never keeps it, known when the route is made. What `corten dev` says of
    /// the route (`crate::kept::Verdict`); `None` for any other answer.
    fn public(&self) -> Option<Result<crate::kept::Shape, crate::kept::Verdict>> {
        None
    }

    /// Called only for a startup-proved fixed answer with URL-only arguments, with the route the
    /// router matched beside the request, not in its extensions.
    // The plan has moved the request's URI into what its failures log (`RequestTarget::taken`),
    // so the request forwarded here has `/` as its URI: an extractor reading `req.uri()` would
    // not see the address. Only the two handler impls that set `URL_ONLY` reach a plan, and both
    // override this with readers that take the matched route instead.
    fn read(
        self,
        mut req: Request,
        matched: crate::router::MatchedPath,
        state: S,
        _: crate::app::ReadOutput,
    ) -> impl Future<Output = Response> + Send + 'static {
        req.extensions_mut().insert(matched);
        self.call(req, state)
    }

    /// Called only for a startup-proved fixed answer whose arguments are URL readers and one of
    /// Corten's whole-body readers, after the plan's host and same-origin checks admitted the
    /// request, with the route matched as [`Handler::read`] has it.
    fn write(
        self,
        mut req: Request,
        matched: crate::router::MatchedPath,
        state: S,
        _: crate::app::ReadFields,
        _: usize,
    ) -> impl Future<Output = Response> + Send + 'static {
        req.extensions_mut().insert(matched);
        self.call(req, state)
    }

    /// The answer to `req`.
    fn call(self, req: Request, state: S) -> impl Future<Output = Response> + Send + 'static;

    fn call_with_headers(self, req: Request, state: S, _: impl AnswerHeaders) -> impl Future<Output = Response> + Send + 'static {
        self.call(req, state)
    }
}

/// Choose the answer's header allocation without making staged futures hold a runtime flag.
pub trait AnswerHeaders: Send + 'static {
    fn convert(self, answer: impl IntoResponse) -> Response;
}

struct StandardHeaders;

impl AnswerHeaders for StandardHeaders {
    #[inline]
    fn convert(self, answer: impl IntoResponse) -> Response {
        answer.into_response()
    }
}

enum UnstagedHeaders {
    Compact,
    Ordinary,
}

impl AnswerHeaders for UnstagedHeaders {
    #[inline]
    fn convert(self, answer: impl IntoResponse) -> Response {
        match self {
            Self::Compact => answer.into_compact_response(CompactHeaders(())),
            Self::Ordinary => answer.into_response(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct Unstaged<H>(pub(crate) H);

impl<H: Handler<T, S>, T, S> Handler<T, S> for Unstaged<H> {
    type Output = Response;

    const DISCARDS_BARE_REQUEST: bool = H::DISCARDS_BARE_REQUEST;
    const FILLED_BY_CORTEN: bool = H::FILLED_BY_CORTEN;

    #[inline]
    fn call(self, mut req: Request, state: S) -> impl Future<Output = Response> + Send + 'static {
        // Keep narrow replies small. A URL-only handler cannot read the request headers:
        // reuse their reservation, compact or ordinary, for a plain reply, but not an oversized
        // map. The emptied map waits on the thread, not in the future, for the reply to take it
        // (`compact_headers` or `answer_headers`, or a new one with the same room); the
        // connection gets it next.
        let capacity = req.headers().capacity();
        if H::URL_ONLY && matches!(capacity, crate::response::COMPACT_HEADERS | crate::response::APP_HEADERS) {
            crate::h1::head::give_back_headers(std::mem::take(req.headers_mut()));
        }
        let headers =
            if capacity <= crate::response::COMPACT_HEADERS { UnstagedHeaders::Compact } else { UnstagedHeaders::Ordinary };
        self.0.call_with_headers(req, state, headers)
    }
}

impl<F, Fut, S, Res> Handler<((),), S> for F
where
    F: FnOnce() -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = Res> + Send + 'static,
    S: Send + Sync + 'static,
    Res: IntoResponse,
{
    type Output = Res;

    const DISCARDS_BARE_REQUEST: bool = true;
    const FILLED_BY_CORTEN: bool = true;
    const URL_ONLY: bool = true;

    #[allow(clippy::manual_async_fn)]
    fn read(
        self,
        mut req: Request,
        _: crate::router::MatchedPath,
        _: S,
        fields: crate::app::ReadOutput,
    ) -> impl Future<Output = Response> + Send + 'static {
        // Its extension map is the next request's on this thread.
        crate::h1::head::give_back_extensions(std::mem::take(req.extensions_mut()));
        drop(req);
        async move { self().await.__planned_read(fields) }
    }

    // Not an `async fn`: it would hold the request and the state in the future for nothing.
    #[allow(clippy::manual_async_fn)]
    #[inline]
    fn call(self, req: Request, state: S) -> impl Future<Output = Response> + Send + 'static {
        self.call_with_headers(req, state, StandardHeaders)
    }

    #[allow(clippy::manual_async_fn)]
    #[inline]
    fn call_with_headers(
        self,
        mut req: Request,
        _: S,
        headers: impl AnswerHeaders,
    ) -> impl Future<Output = Response> + Send + 'static {
        // Nothing reads the request: its extension map is the next request's on this thread, as
        // a planned read's is.
        crate::h1::head::give_back_extensions(std::mem::take(req.extensions_mut()));
        drop(req);
        async move { headers.convert(self().await) }
    }
}

macro_rules! handlers {
    (@url $ty:ident, $matched:ident) => {
        match $ty::URL_ONLY.0.expect("a planned argument reads only the URL")(&$matched) {
            Ok(value) => value,
            Err(rejection) => return crate::cache::unshared(rejection.into_response()),
        }
    };
    (@read $handler:ident, $req:ident, $state:ident, [$($ty:ident),*], $last:ident, $answer:ident => $finish:expr) => {{
        let (mut parts, body) = $req.into_parts();
        async move {
            $(
                let $ty = match $ty::from_request_parts(&mut parts, &$state).await {
                    Ok(value) => value,
                    Err(rejection) => return crate::cache::unshared(rejection.into_response()),
                };
            )*
            let req = Request::from_parts(parts, body);
            let $last = match $last::from_request(req, &$state).await {
                Ok(value) => value,
                Err(rejection) => return crate::cache::unshared(rejection.into_response()),
            };
            let $answer = $handler($($ty,)* $last,).await;
            $finish
        }
    }};
    ([$($ty:ident),*], $last:ident) => {
        #[allow(non_snake_case, unused_mut)]
        impl<F, Fut, S, Res, M, $($ty,)* $last> Handler<(M, $($ty,)* $last,), S> for F
        where
            F: FnOnce($($ty,)* $last,) -> Fut + Clone + Send + Sync + 'static,
            Fut: Future<Output = Res> + Send + 'static,
            S: Send + Sync + 'static,
            Res: IntoResponse,
            M: 'static,
            $( $ty: FromRequestParts<S> + Send + 'static, )*
            $last: FromRequest<S, M> + Send + 'static,
        {
            type Output = Res;

            const FILLED_BY_CORTEN: bool =
                <$last as FromRequest<S, M>>::__FILLED.0
                    $(&& <$ty as FromRequestParts<S>>::__FILLED.0)*;

            const URL_ONLY: bool = $($ty::URL_ONLY.0.is_some() &&)* $last::URL_ONLY.0.is_some();
            const PLANNED_BODY: bool = $($ty::URL_ONLY.0.is_some() &&)* <$last as FromRequest<S, M>>::PLANNED_BODY.0;
            const PLANNED_TYPE: bool = <$last as FromRequest<S, M>>::PLANNED_BODY.1;

            fn call(self, req: Request, state: S) -> impl Future<Output = Response> + Send + 'static {
                self.call_with_headers(req, state, StandardHeaders)
            }

            fn call_with_headers(
                self, req: Request, state: S, headers: impl AnswerHeaders,
            ) -> impl Future<Output = Response> + Send + 'static {
                handlers!(@read self, req, state, [$($ty),*], $last, answer => headers.convert(answer))
            }

            fn read(
                self, mut req: Request, matched: crate::router::MatchedPath, state: S, fields: crate::app::ReadOutput,
            ) -> impl Future<Output = Response> + Send + 'static {
                // The plan admits only URL readers, with no middleware between matching and
                // reading: they read the match alone, so the request is not held for them. Its
                // extension map is the next request's on this thread, as a last argument that
                // reads only the parts gives it back.
                crate::h1::head::give_back_extensions(std::mem::take(req.extensions_mut()));
                drop(req);
                async move {
                    let _state = state;
                    $(let $ty = handlers!(@url $ty, matched);)*
                    let $last = handlers!(@url $last, matched);
                    drop(matched);
                    self($($ty,)* $last,).await.__planned_read(fields)
                }
            }

            fn write(
                self,
                req: Request,
                matched: crate::router::MatchedPath,
                state: S,
                fields: crate::app::ReadFields,
                limit: usize,
            ) -> impl Future<Output = Response> + Send + 'static {
                // The URL readers read the match, as a planned read's do, and the body reader the
                // fields alone: the rest of the head is not held for them, and the extension map
                // is the next request's on this thread.
                let (parts, body) = req.into_parts();
                let http::request::Parts { mut headers, extensions, .. } = parts;
                crate::h1::head::give_back_extensions(extensions);
                async move {
                    $(let $ty = handlers!(@url $ty, matched);)*
                    drop(matched);
                    let $last = match $last::__from_planned(&headers, body, limit, &state).await {
                        Ok(value) => value,
                        Err(rejection) => return crate::cache::unshared(rejection.into_response()),
                    };
                    // The body is read: no reader needs the request's fields again. Their storage
                    // becomes the answer's, as a planned read's does.
                    let output = crate::app::ReadOutput::prepare(&mut headers, fields);
                    drop(headers);
                    self($($ty,)* $last,).await.__planned_read(output)
                }
            }
        }
    };
}
handlers!([], T1);
handlers!([T1], T2);
handlers!([T1, T2], T3);
handlers!([T1, T2, T3], T4);
handlers!([T1, T2, T3, T4], T5);
handlers!([T1, T2, T3, T4, T5], T6);
handlers!([T1, T2, T3, T4, T5, T6], T7);
handlers!([T1, T2, T3, T4, T5, T6, T7], T8);
handlers!([T1, T2, T3, T4, T5, T6, T7, T8], T9);
handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9], T10);
handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10], T11);
handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11], T12);
handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12], T13);
handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13], T14);
handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14], T15);
handlers!([T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15], T16);
