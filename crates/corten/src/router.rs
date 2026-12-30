//! Corten's router: a request's path to its route ([matchit]), its method to one of the route's
//! handlers, and the request through the app's stages to it ([`crate::middleware`]), or, for a
//! route that says `unstaged`, through the few checks its lane keeps in their place
//! ([`crate::route::Lane`]). What [`crate::App::router`] gives, [`Router`], is a
//! tower `Service`, for a test or a server of the app's own.
//!
//! It answers as HTTP has a server answer, as axum's router did before it (and Corten's dispatch
//! suite, `tests/dispatch.rs`, holds it to): the path is matched as sent, before anything in it
//! is decoded, and a segment of text is chosen over a parameter; `HEAD` is the route's `GET`
//! without the body; a method the route has no handler for is a `405` whose `Allow` names those
//! it has, and one no route in the app has a handler for is a `501` (RFC 9110 9.1; axum's router
//! answered it `405`); a `HEAD` says the length its `GET` has (`Content-Length`, which the server
//! writes for any other answer from its body's size); and a `2xx` to `CONNECT` has no body,
//! `Content-Length` or `Transfer-Encoding`. A request's handler is boxed once, and so are the
//! stages around it.
//!
//! [matchit]: https://docs.rs/matchit

use std::{
    cell::Cell,
    convert::Infallible,
    future::Future,
    marker::PhantomData,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
};

use crate::body::Body;
use crate::handler::{Handler, Request};
use crate::response::IntoResponse;
use crate::response::Response;
use http::header;
use http::uri::PathAndQuery;
use http::HeaderValue;
use http::Method;
use http::StatusCode;
use http::Uri;
use serde::de::{self, DeserializeOwned, DeserializeSeed, Deserializer, SeqAccess, Visitor};

use crate::form::FormError;
use crate::kept::Verdict;

/// A request's answer on its way: what an [`Endpoint`] and the stages give.
pub(crate) type Answering = Pin<Box<dyn Future<Output = Response> + Send>>;
/// A plan's writer: the request, the route the router matched for it, which a planned answer
/// is given beside the request and not in its extension map (where `http` boxes each value),
/// and the coding the stages negotiated.
pub(crate) type ReadWriter = dyn Fn(Request, MatchedPath, crate::app::ReadOffer) -> Answering + Sync;

/// A route's handler for one or more methods, with its state: what the router calls.
pub(crate) trait Endpoint: Send + Sync + 'static {
    fn call(&self, req: Request) -> Answering;

    /// The stages can pass the already decoded Accept mode on a direct dispatch. A new or
    /// rewritten request starts with `call`, never with another request's decision.
    fn call_with_accept(&self, req: Request, _: Option<bool>) -> Answering {
        self.call(req)
    }

    /// Select the compiled writer, or name the original handler for the ordinary stages.
    /// The writer takes the coding the stages already negotiated. `names` is what the connection
    /// found of the field names as it read the head ([`crate::h1::names`]), so the plan does not
    /// read them again, or 0 for a request it did not read.
    fn planned(&self, _: &Request, _names: u8) -> Result<&ReadWriter, Option<&Route>> {
        Err(None)
    }

    /// Whether this route has a plan [`Endpoint::planned`] may select for `req`, so the router
    /// asks the stages for a planned answer ([`Stages::planned`]) only then. A plan that can tell
    /// from what the connection noted of the names that it declines says so here, and the
    /// request takes the stages with this route at no more cost than a route with no plan.
    fn plans(&self, _: &Request) -> bool {
        false
    }

    /// This endpoint for one of the app's per-core workers ([`Router::for_worker`]) where that
    /// copy is not this one: a planned read's, whose answers each write a count on its plan,
    /// bound to that worker's copy of the plan (`plans`).
    fn for_worker(&self, _plans: &mut crate::app::WorkerPlans) -> Option<Route> {
        None
    }

    /// Bind the concrete handler future to this scope's stages before type erasure.
    fn bind_read(self: Arc<Self>, _: &crate::app::ReadPlans) -> Option<Route> {
        None
    }

    /// The same for a `POST` whose last argument is one of Corten's whole-body readers.
    fn bind_write(self: Arc<Self>, _: &crate::app::ReadPlans) -> Option<Route> {
        None
    }

    fn action_patches(&self) -> bool {
        false
    }

    fn discards_bare_request(&self) -> bool {
        false
    }

    /// Under `corten dev`, this route with each [`Keeping`] in it the copy that says what a
    /// release build does with its answer ([`Telling`]); `None` for one with none.
    fn telling(&self) -> Option<Route> {
        None
    }

    /// An MCP endpoint with a route tool, with the routes its tools' calls go through
    /// ([`Dispatch::bind_route_tools`]); `None` for any other endpoint.
    #[cfg(feature = "agent")]
    fn bind_route_tools(&self, _: Arc<Reentry>) -> Option<Route> {
        None
    }
}

/// The handler the router chose for a request, which the stages call last.
pub(crate) type Route = Arc<dyn Endpoint>;

/// The authority-form endpoint: the one handler given what claims a tunnel
/// ([`crate::upgrade::Connect`]).
struct Tunnel<H, T, S> {
    handler: H,
    state: S,
    types: PhantomData<fn() -> T>,
}

impl<H: crate::upgrade::ConnectFn<T, S>, T: 'static, S: Clone + Send + Sync + 'static> Endpoint for Tunnel<H, T, S> {
    fn call(&self, req: Request) -> Answering {
        // A CONNECT has no content, so nothing reads the body dropped here.
        let (mut parts, _) = req.into_parts();
        match crate::upgrade::admit_tunnel(&mut parts) {
            Ok(connect) => Box::pin(self.handler.clone().answer(connect, parts, self.state.clone())),
            Err(refusal) => Box::pin(std::future::ready(refusal.response())),
        }
    }
}

pub(crate) fn tunnel_handler<H, T, S>(handler: H, state: S) -> Route
where
    H: crate::upgrade::ConnectFn<T, S>,
    T: 'static,
    S: Clone + Send + Sync + 'static,
{
    Arc::new(Tunnel { handler, state, types: PhantomData })
}

/// A handler with the state it takes.
struct Handled<H, T, S> {
    handler: H,
    state: S,
    types: PhantomData<fn() -> T>,
}

impl<H: Handler<T, S>, T: 'static, S: Clone + Send + Sync + 'static> Endpoint for Handled<H, T, S> {
    #[inline]
    fn call(&self, req: Request) -> Answering {
        Box::pin(self.handler.clone().call(req, self.state.clone()))
    }

    // On a constant alone, so a handler startup never binds compiles neither planned future.
    fn bind_read(self: Arc<Self>, plans: &crate::app::ReadPlans) -> Option<Route> {
        if H::BINDS_READ {
            self.bind_planned_read(plans)
        } else {
            None
        }
    }

    fn bind_write(self: Arc<Self>, plans: &crate::app::ReadPlans) -> Option<Route> {
        if H::BINDS_WRITE {
            self.bind_planned_write(plans)
        } else {
            None
        }
    }

    fn action_patches(&self) -> bool {
        H::ACTION_PATCHES
    }

    fn discards_bare_request(&self) -> bool {
        H::DISCARDS_BARE_REQUEST
    }
}

impl<H: Handler<T, S>, T: 'static, S: Clone + Send + Sync + 'static> Handled<H, T, S> {
    /// [`Endpoint::bind_read`] for a handler with a fixed answer and URL readers.
    fn bind_planned_read(self: Arc<Self>, plans: &crate::app::ReadPlans) -> Option<Route> {
        let plan = plans.for_answer(H::READ)?;
        Some(self.read_method(plan.clone()))
    }

    /// This handler's planned read of `plan`, which a per-core worker's copy binds again to its
    /// own copy of the plan ([`Endpoint::for_worker`]).
    fn read_method(self: Arc<Self>, plan: Arc<crate::app::PlannedRead>) -> Route {
        let bound = Arc::new((self.clone(), plan.clone()));
        let again = self.clone();
        Arc::new(ReadMethod {
            plan,
            ordinary: self,
            again: Box::new(move |plan| again.clone().read_method(plan)),
            planned: move |req, matched, offer| {
                let bound = bound.clone();
                // Held once, by this future: the plan's nested futures each keep their call, which
                // borrows it until the handler's call takes it, not a copy of it.
                let mut matched = Some(matched);
                // The request too, which the plan borrows: moved into its call, it would be held
                // again there, beside this future's slot.
                let mut held = Some(req);
                Box::pin(async move {
                    bound
                        .1
                        .run(crate::app::Inbound::new(&mut held), offer, |req, fields| {
                            let matched = matched.take().expect("a planned handler is called once");
                            bound.0.handler.clone().read(req, matched, bound.0.state.clone(), fields)
                        })
                        .await
                }) as Answering
            },
        })
    }

    /// [`Endpoint::bind_write`] for a handler whose arguments the write plan can read.
    fn bind_planned_write(self: Arc<Self>, plans: &crate::app::ReadPlans) -> Option<Route> {
        let plan = plans.for_write(H::WRITE)?;
        Some(self.write_method(plan.clone()))
    }

    /// This handler's planned write of `plan`, bound again as [`Self::read_method`] is.
    fn write_method(self: Arc<Self>, plan: Arc<crate::app::PlannedWrite>) -> Route {
        // `WriteMethod` forwards `call` alone to this handler and keeps the trait's other answers
        // (`Endpoint::call_with_accept`, `action_patches`, `discards_bare_request`): this
        // handler's own for every handler the write plan binds, which answers an API's buffered
        // JSON or text and neither patches nor discards a bare request.
        debug_assert!(!H::ACTION_PATCHES && !H::DISCARDS_BARE_REQUEST);
        let bound = Arc::new((self.clone(), plan.clone()));
        let refusing = plan.clone();
        let again = self.clone();
        Arc::new(WriteMethod {
            plan,
            ordinary: self,
            again: Box::new(move |plan| again.clone().write_method(plan)),
            refused: move |req, _, offer| refusing.refuse(req, offer),
            planned: move |mut req: Request, matched, offer| {
                // A head's lines outside its map (`crate::h1::fill`) stay there: of them, the
                // reader reads its `Content-Type` alone, if any. Read here, not in the future
                // below: the lines are the connection's only until this call returns.
                if H::PLANNED_TYPE {
                    crate::h1::fill_type(req.headers_mut());
                }
                let bound = bound.clone();
                // Held once, with the request, as a planned read's are.
                let mut matched = Some(matched);
                let mut held = Some(req);
                Box::pin(async move {
                    bound
                        .1
                        .run(crate::app::Inbound::new(&mut held), offer, |req, fields, limit| {
                            let matched = matched.take().expect("a planned handler is called once");
                            bound.0.handler.clone().write(req, matched, bound.0.state.clone(), fields, limit)
                        })
                        .await
                }) as Answering
            },
        })
    }
}

/// An answer that is a status alone: the router's `404`. No handler answered it, so it
/// is marked so as it is made ([`crate::cache::Unshared`]): the error page in its place, and the
/// answer in any form a middleware turns it into (another status, a redirect, a body of its own),
/// are never shared. A middleware that answers with a response of its own instead has answered
/// the request itself.
struct Status(StatusCode);

impl Endpoint for Status {
    fn call(&self, _: Request) -> Answering {
        Box::pin(std::future::ready(crate::cache::unshared(self.0.into_response())))
    }
}

/// The router's `404`, also for a stage that answers with it in a route's place.
pub(crate) fn not_found() -> Route {
    Arc::new(Status(StatusCode::NOT_FOUND))
}

/// The router's `405` when the method is implemented by the app but not by this route.
/// Only this endpoint adds the route's `Allow`, not a stage that answers in its place.
struct WrongMethod(HeaderValue);

impl Endpoint for WrongMethod {
    #[cold]
    fn call(&self, _: Request) -> Answering {
        let mut res = crate::cache::unshared(StatusCode::METHOD_NOT_ALLOWED.into_response());
        res.headers_mut().insert(header::ALLOW, self.0.clone());
        Box::pin(std::future::ready(res))
    }
}

/// The router's `204` to `OPTIONS *` ([`Dispatch::unrouted`]), with the methods some route has
/// as its `Allow`. The `Allow` is put on this answer and on no other, so a refusal made before
/// it (the host check's `421` or `400`, a middleware's `429`) carries none. Marked as no
/// handler's answer, as [`Status`] marks its own.
struct ServerWide(HeaderValue);

impl Endpoint for ServerWide {
    #[cold]
    fn call(&self, _: Request) -> Answering {
        let mut res = crate::cache::unshared(StatusCode::NO_CONTENT.into_response());
        res.headers_mut().insert(header::ALLOW, self.0.clone());
        Box::pin(std::future::ready(res))
    }
}

/// The router's `501` for a method no route in the app has, marked so the error page tells it
/// from a handler's or a middleware's own empty `501` ([`crate::Failure::UnknownMethod`]), and as
/// no handler's answer, as [`Status`] marks its own.
struct Unimplemented;

impl Endpoint for Unimplemented {
    #[cold]
    fn call(&self, _: Request) -> Answering {
        let mut res = crate::cache::unshared(StatusCode::NOT_IMPLEMENTED.into_response());
        res.extensions_mut().insert(crate::page::Cause::UnknownMethod);
        Box::pin(std::future::ready(res))
    }
}

/// A page route's handler that gives some of the layout's reads itself (`gives(CartCount)`): the
/// request is marked with them, for [`crate::layout`] to leave unstarted.
struct Giving {
    gives: &'static [fn() -> std::any::TypeId],
    inner: Route,
}

impl Endpoint for Giving {
    #[inline]
    fn call(&self, req: Request) -> Answering {
        self.call_with_accept(req, None)
    }

    #[inline]
    fn call_with_accept(&self, mut req: Request, data: Option<bool>) -> Answering {
        req.extensions_mut().insert(crate::layout::Gives(self.gives));
        self.inner.call_with_accept(req, data)
    }

    fn action_patches(&self) -> bool {
        self.inner.action_patches()
    }

    fn telling(&self) -> Option<Route> {
        let inner = self.inner.telling()?;
        Some(Arc::new(Giving { gives: self.gives, inner }))
    }
}

/// A handler whose answer is the same for everyone (`Public`), a page or a whole body: a kept
/// answer is given in its place, and the one it makes is kept ([`crate::kept`]). A page is filled
/// here, as [`crate::middleware`] would after it, so what is kept is the page as it leaves the
/// route. `TELL` is `corten dev`'s copy ([`Telling`]), which keeps nothing and records what a
/// release build does with the answer; a release build's, with `TELL` false, is the code it was.
struct Keeping<const TELL: bool> {
    shape: crate::kept::Shape,
    /// Of a route of whole bodies: whether any of the answers it made last was kept.
    unkept: Option<Arc<crate::kept::Unkept>>,
    inner: Route,
}

impl<const TELL: bool> Endpoint for Keeping<TELL> {
    #[inline]
    fn call(&self, req: Request) -> Answering {
        self.call_with_accept(req, None)
    }

    #[inline]
    fn call_with_accept(&self, req: Request, data: Option<bool>) -> Answering {
        // A route none of whose bodies is kept (each too small, most often) is its handler's, as
        // it was before the app kept bodies.
        if self.unkept.as_ref().is_some_and(|route| route.leaves()) {
            return self.inner.call(req);
        }
        // Any other request (a navigation, one with a cookie, a write) is the handler's as before.
        let Some(asked) = crate::kept::Asked::of(&req, self.shape, data) else { return self.inner.call(req) };
        match asked.find() {
            Ok(kept) => {
                if let Some(route) = &self.unkept {
                    route.found();
                }
                return Box::pin(std::future::ready(kept));
            }
            Err(None) => {}
            // A HEAD has nothing made again, and its handler's failure is its own.
            Err(Some(expired)) => {
                let get = *req.method() == Method::GET;
                if get || expired.revalidates() {
                    let missed = get.then(|| asked.missing(&req, self.unkept.clone()));
                    return past(&self.inner, self.unkept.as_deref(), req, missed, expired);
                }
            }
        }
        // The handler and layout can answer HEAD differently. A miss neither admits that
        // answer for a GET nor leaves a full-store mark or a body-route miss.
        if *req.method() == Method::HEAD {
            return self.inner.call(req);
        }
        // In a full store a URL not asked for before is the handler's as any other request.
        let Some(missed) = asked.missed(&req, self.unkept.clone()) else { return self.inner.call(req) };
        let here = req.extensions().get::<crate::layout::StartHere>().cloned();
        // Under `corten dev`, a future of its own with the same return before `Missed::keep`, so
        // what it says of a drawn key is what a release build does, and the release build's future
        // is left as it is (`tests/router_cost.rs`). The mark it reads is the one the release
        // build reads (below).
        if TELL {
            let answer = self.inner.call(req);
            return Box::pin(async move {
                let res = answer.await;
                let res = match here {
                    Some(here) => here.fill(res).await,
                    None => res,
                };
                if res.extensions().get::<crate::cache::Unrepeatable>().is_some() {
                    missed.drew_key();
                    return res;
                }
                missed.keep::<true>(res).await
            });
        }
        let answer = self.inner.call(req);
        Box::pin(async move {
            let res = answer.await;
            let res = match here {
                Some(here) => here.fill(res).await,
                None => res,
            };
            // An answer with a form's new submit key is this request's alone: marked by the
            // render that drew it (a page's, the layout's reads') or by the watch the handler of
            // every route whose answer may be `Public` runs under (`answer::Made`), which sees one
            // rendered any other way. A key `req.rendered` renders on a thread the watch does not
            // poll (a blocking task) marks only the request's signal, which `Missed::keep` reads
            // before it keeps anything; a bare `to_html()` there marks neither.
            if res.extensions().get::<crate::cache::Unrepeatable>().is_some() {
                return res;
            }
            missed.keep::<false>(res).await
        })
    }

    fn action_patches(&self) -> bool {
        self.inner.action_patches()
    }

    fn telling(&self) -> Option<Route> {
        let (shape, unkept, inner) = (self.shape, self.unkept.clone(), self.inner.clone());
        Some(Arc::new(Keeping::<true> { shape, unkept, inner }))
    }
}

/// The answer to `req` when the one kept for it is past its lifetime: that one at once, with a run
/// of the handler to make it again unless `req` is a `HEAD` (which has no `missed`), or the
/// handler's own with the kept one behind it ([`crate::kept::Again`]).
#[cold]
#[inline(never)]
fn past(
    inner: &Route,
    route: Option<&crate::kept::Unkept>,
    mut req: Request,
    missed: Option<crate::kept::Missed>,
    expired: crate::kept::Expired,
) -> Answering {
    match missed {
        Some(missed) if !expired.revalidates() => {
            let held = expired.held(&missed);
            return Box::pin(held.hold(missed, made(inner.clone(), req)));
        }
        Some(mut missed) => {
            if let Some(again) = expired.again(&mut req, &mut missed) {
                again.refresh(missed, made(inner.clone(), req));
            }
        }
        None => {}
    }
    if let Some(route) = route {
        route.found();
    }
    Box::pin(std::future::ready(expired.given()))
}

/// The answer the route's handler makes for `req`, filled as [`Keeping`] fills a miss's. The handler
/// is called as this is polled, so a panic in its call is its run's too.
async fn made(inner: Route, req: Request) -> Response {
    let here = req.extensions().get::<crate::layout::StartHere>().cloned();
    let res = inner.call(req).await;
    match here {
        Some(here) => here.fill(res).await,
        None => res,
    }
}

/// Under `corten dev`, a `Public` handler with what goes around it ([`Table::telling`]): says in the
/// log whether a release build would keep its answer to a `GET` while its store has room, and if
/// not the first reason, as the code that decides it found it ([`Verdict`]), once for each verdict
/// the route has. Nothing is kept under `corten dev`, so this is where an author learns it; a
/// release build has none. The route's [`Keeping`] is its `corten dev` copy, which finds the
/// verdict of the answer.
struct Telling {
    /// What the route's answer is kept as, or why it never is, known when the route was made.
    public: Result<crate::kept::Shape, Verdict>,
    /// The verdicts it has said, a bit each ([`Verdict::tell`]).
    told: Arc<std::sync::atomic::AtomicU32>,
    inner: Route,
}

impl Endpoint for Telling {
    fn call(&self, req: Request) -> Answering {
        // A `HEAD` or a write is not kept, whatever its route.
        if *req.method() != Method::GET {
            return self.inner.call(req);
        }
        let path = req.uri().path().to_owned();
        let signal = req.extensions().get::<crate::Signal>().cloned();
        // What the request decides, read as the route's `Keeping` reads it: a reason the author can
        // change (an app that keeps none, a caller read for it, its URL changed), or one for the
        // request alone, not said.
        let asked = match (self.public, &signal) {
            (Ok(shape), Some(_)) => crate::kept::Asked::checked::<true>(&req, shape, None).map(|_| ()),
            _ => Ok(()),
        };
        let (public, told) = (self.public, self.told.clone());
        let answer = self.inner.call(req);
        Box::pin(async move {
            // A drawn submit key, and each refusal of the answer, the route's `Keeping` found
            // where a release build's does.
            let res = answer.await;
            let verdict = match (public, &signal, asked) {
                (Err(unkept), _, _) => Some(unkept),
                // An unstaged route's request has no signal, and no answer kept for it.
                (_, None, _) => Some(Verdict::Unstaged),
                (_, Some(_), Err(said)) => said,
                (_, Some(signal), Ok(())) => Verdict::of(signal),
            };
            match (verdict, &signal) {
                (Some(verdict), _) => {
                    verdict.tell(&path, &told);
                    res
                }
                // One a release build would keep: what becomes of its body as it is read here is said.
                (None, Some(signal)) => crate::kept::tell_read(res, signal, move |verdict| verdict.tell(&path, &told)),
                (None, None) => res,
            }
        })
    }

    fn action_patches(&self) -> bool {
        self.inner.action_patches()
    }
}

/// A page's `POST` handler when it has named posts (`post(hold) = ..`): the one the `do` of the
/// post's address names, or its plain `post` for a post that names none. Only the query is read,
/// so the body, a multipart upload's too, is still the chosen handler's to read, under its limit.
/// A name the page has no post for, a post that names none where the page has no plain `post`,
/// and a post that names two are a `400`: the address is the app's own, so the request is at
/// fault, and no other handler is tried in its place. No handler answers that `400`, so it is
/// marked as the router's own `404` is ([`Status`]).
struct Chooser {
    plain: Option<Route>,
    actions: Box<[(&'static str, Route)]>,
    patches: bool,
}

impl Endpoint for Chooser {
    #[inline]
    fn call(&self, req: Request) -> Answering {
        let chosen = match named(req.uri().query()) {
            Named::None => self.plain.as_ref(),
            Named::One(name) => self.actions.iter().find(|(own, _)| *own == name.as_ref()).map(|(_, route)| route),
            Named::Twice => None,
        };
        match chosen {
            Some(route) => route.call(req),
            None => self.refuse(req.uri().query()),
        }
    }

    fn action_patches(&self) -> bool {
        self.patches
    }
}

impl Chooser {
    fn new(plain: Option<Route>, actions: Box<[(&'static str, Route)]>) -> Self {
        // A mixed chooser stays eligible without reading the query before dispatch.
        let patches = plain.iter().chain(actions.iter().map(|(_, route)| route)).all(|route| route.action_patches());
        Self { plain, actions, patches }
    }

    /// The `400` for a post no handler of the page's is for, its text written for a developer
    /// (the error page shows it under `corten dev`).
    #[cold]
    fn refuse(&self, query: Option<&str>) -> Answering {
        let names = self.actions.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ");
        let message = match named(query) {
            Named::None => format!("this post names none of the page's posts ({names}) in its address's do, and the page has no post = .. for one that names none"),
            Named::One(name) => format!("the page has no post named {name:?} (do={name}); its posts are {names}"),
            Named::Twice => format!("this post's address names do twice; it names one of the page's posts ({names})"),
        };
        Box::pin(std::future::ready(crate::cache::unshared((StatusCode::BAD_REQUEST, message).into_response())))
    }
}

/// A debug build's mark on a request to a route with named posts, which [`crate::page::Req`]
/// reads to check the page it draws at one of their addresses.
#[cfg(debug_assertions)]
#[derive(Clone, Copy)]
pub(crate) struct HasPosts;

/// A route's handler for a method, marking its request [`HasPosts`] (a debug build's).
#[cfg(debug_assertions)]
struct Posts {
    inner: Route,
}

#[cfg(debug_assertions)]
impl Endpoint for Posts {
    fn call(&self, req: Request) -> Answering {
        self.call_with_accept(req, None)
    }

    fn call_with_accept(&self, mut req: Request, data: Option<bool>) -> Answering {
        req.extensions_mut().insert(HasPosts);
        self.inner.call_with_accept(req, data)
    }

    fn action_patches(&self) -> bool {
        self.inner.action_patches()
    }
}

/// What a post's address names in its `do`.
pub(crate) enum Named<'q> {
    None,
    One(std::borrow::Cow<'q, str>),
    Twice,
}

/// The `do` of `query`, its key and value percent-decoded as `Params` reads the query's other
/// keys, so an address names the same post however it is spelled (`%64o=price` is `do=price`). A
/// browser sends a post's name, a Rust identifier, as it is written, so decoding is only for a
/// pair with a `%` in it.
#[inline]
pub(crate) fn named(query: Option<&str>) -> Named<'_> {
    use std::borrow::Cow;
    let decode = |text| percent_encoding::percent_decode_str(text).decode_utf8_lossy();
    let mut found = Named::None;
    for pair in query.unwrap_or("").split('&') {
        // A key that decodes to `do` starts with its `d` or an escape.
        if !matches!(pair.as_bytes().first(), Some(b'd' | b'%')) {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if key != crate::route::ACTION_KEY && !(key.contains('%') && decode(key) == crate::route::ACTION_KEY) {
            continue;
        }
        if !matches!(found, Named::None) {
            return Named::Twice;
        }
        found = Named::One(if value.contains('%') { decode(value) } else { Cow::Borrowed(value) });
    }
    found
}

/// A handler for some methods, waiting for its state (`S`) or with it, and, of a `Public` one,
/// what `corten dev` says of it ([`Telling`]).
struct Slot<S> {
    held: Held<S>,
    /// Of a `Public` handler: what its answer is kept as, or why a release build never keeps it,
    /// known when the route is made (`crate::handler::Handler::public`).
    public: Option<Result<crate::kept::Shape, Verdict>>,
}

enum Held<S> {
    Unbound(Arc<dyn Fn(S) -> Route + Send + Sync>),
    Bound(Route),
}

impl<S> Clone for Slot<S> {
    fn clone(&self) -> Self {
        let held = match &self.held {
            Held::Unbound(make) => Held::Unbound(make.clone()),
            Held::Bound(route) => Held::Bound(route.clone()),
        };
        Slot { held, public: self.public }
    }
}

impl<S: Clone + Send + Sync + 'static> Slot<S> {
    fn handler<H: Handler<T, S>, T: 'static>(handler: H) -> Self {
        // Known when the route is made, so no other route's requests ask.
        let keeps = handler.keeps();
        let public = handler.public();
        let held = Held::Unbound(Arc::new(move |state| {
            let handled: Route = Arc::new(Handled { handler: handler.clone(), state, types: PhantomData });
            match keeps {
                Some(shape) => {
                    let unkept = (shape == crate::kept::Shape::Body).then(Default::default);
                    Arc::new(Keeping::<false> { shape, unkept, inner: handled })
                }
                None => handled,
            }
        }));
        Slot { held, public }
    }

    fn bind<S2>(self, state: &S) -> Slot<S2> {
        let held = match self.held {
            Held::Unbound(make) => Held::Bound(make(state.clone())),
            Held::Bound(route) => Held::Bound(route),
        };
        Slot { held, public: self.public }
    }

    fn gives(self, gives: &'static [fn() -> std::any::TypeId]) -> Self {
        let held = match self.held {
            Held::Unbound(make) => Held::Unbound(Arc::new(move |state| Arc::new(Giving { gives, inner: make(state) }))),
            Held::Bound(inner) => Held::Bound(Arc::new(Giving { gives, inner })),
        };
        Slot { held, public: self.public }
    }

    /// The handler given what its route's stage held of the request ([`crate::relay::Unchecked`]).
    fn unchecked(self) -> Self {
        let held = match self.held {
            Held::Unbound(make) => Held::Unbound(Arc::new(move |state| Arc::new(crate::relay::Unchecked(make(state))) as Route)),
            Held::Bound(inner) => Held::Bound(Arc::new(crate::relay::Unchecked(inner))),
        };
        Slot { held, public: self.public }
    }

    /// Under `corten dev`: a `Public` handler's requests through [`Telling`], outside all else
    /// that goes around it.
    fn telling(self) -> Self {
        let Some(public) = self.public else { return self };
        let told = Arc::<std::sync::atomic::AtomicU32>::default();
        // Its `Keeping`, if any, the copy that finds what a release build does with its answer.
        let tell = |route: Route| route.telling().unwrap_or(route);
        let held = match self.held {
            Held::Unbound(make) => Held::Unbound(Arc::new(move |state| {
                Arc::new(Telling { public, told: told.clone(), inner: tell(make(state)) }) as Route
            })),
            Held::Bound(inner) => Held::Bound(Arc::new(Telling { public, told, inner: tell(inner) })),
        };
        // Told once: the slot is not wrapped again.
        Slot { held, public: None }
    }
}

impl Slot<()> {
    fn route(self) -> Route {
        match self.held {
            Held::Unbound(make) => make(()),
            Held::Bound(route) => route,
        }
    }
}

// The methods a route has a handler of its own for, where each one's handler is (`HEAD` is tried
// at `HEAD`, then at `GET`).
const GET: usize = 0;
const HEAD: usize = 1;
const POST: usize = 2;
const PUT: usize = 3;
const DELETE: usize = 4;
const PATCH: usize = 5;
const OPTIONS: usize = 6;
const TRACE: usize = 7;
const CONNECT: usize = 8;
const NAMES: [&str; 9] = ["GET", "HEAD", "POST", "PUT", "DELETE", "PATCH", "OPTIONS", "TRACE", "CONNECT"];

/// Where `method`'s handler is, for a method a route can name.
#[inline]
fn slot_of(method: &Method) -> Option<usize> {
    Some(match *method {
        Method::GET => GET,
        Method::HEAD => HEAD,
        Method::POST => POST,
        Method::PUT => PUT,
        Method::DELETE => DELETE,
        Method::PATCH => PATCH,
        Method::OPTIONS => OPTIONS,
        Method::TRACE => TRACE,
        Method::CONNECT => CONNECT,
        _ => return None,
    })
}

/// The methods some route in the app has a handler for, which a route without one answers with
/// its `405`; any other is a `501` (RFC 9110 9.1: the server implements it for no resource).
/// `GET` and `HEAD`, which every server implements (9.1), and `OPTIONS`, whose caller asks what a
/// resource allows and gets it from the `405`'s `Allow`, are always among them; a route that
/// takes every method (`any`) puts every method among them.
#[derive(Clone, Copy)]
struct Known {
    slots: u16,
    every: bool,
}

impl Known {
    fn of<'a>(routes: impl Iterator<Item = &'a Entry>) -> Self {
        let mut known = Known { slots: 1 << GET | 1 << HEAD | 1 << OPTIONS, every: false };
        for entry in routes {
            for (at, slot) in entry.slots.iter().enumerate() {
                if slot.is_some() {
                    known.slots |= 1 << at;
                }
            }
            known.every |= matches!(entry.other, OtherMethods::Any(_));
        }
        known
    }

    fn has(self, method: &Method) -> bool {
        self.every || slot_of(method).is_some_and(|at| self.slots & 1 << at != 0)
    }

    /// The methods as an `Allow` says them, for `OPTIONS *` ([`Dispatch::unrouted`]).
    fn allow(self) -> HeaderValue {
        let names: Vec<&str> =
            NAMES.iter().enumerate().filter(|&(at, _)| self.every || self.slots & 1 << at != 0).map(|(_, name)| *name).collect();
        HeaderValue::from_str(&names.join(",")).expect("method names are header text")
    }
}

/// What a route's `405` says it allows.
#[derive(Clone)]
enum Allow {
    /// The methods it has handlers for, in the order they were given (`GET` with `HEAD`).
    Methods(Vec<&'static str>),
    /// Nothing: its handler takes every method (`any`).
    Any,
}

/// A route's handlers, one for each method it has and one for any other (`any`, which
/// [`Known`] reads as taking every method), with the state they take (`S`) still to give or
/// given: what [`crate::Methods`] holds.
pub(crate) struct MethodSet<S = ()> {
    slots: [Option<Slot<S>>; 9],
    fallback: Option<Slot<S>>,
    allow: Allow,
    /// The page's named posts (`post(hold) = ..`), each chosen by the `do` of the post's
    /// address ([`Chooser`]).
    actions: Vec<(&'static str, Slot<S>)>,
    /// One of its handlers answers with a page or a body the app keeps (`Public`, [`Keeping`]).
    keeps: bool,
    /// The stages the route goes without (`without(..)`, [`crate::stage`]).
    pub(crate) words: crate::stage::Words,
    /// An MCP endpoint with a route-derived tool (`crate::agent::Tools::route`): the router keeps
    /// what the client sent of a `POST`'s head before the stages and middleware run
    /// (`crate::agent::sent`), and gives the endpoint the routes its calls go through
    /// ([`Dispatch::bind_route_tools`]).
    #[cfg(feature = "agent")]
    pub(crate) sent: bool,
}

impl<S> Clone for MethodSet<S> {
    fn clone(&self) -> Self {
        MethodSet {
            slots: self.slots.clone(),
            fallback: self.fallback.clone(),
            allow: self.allow.clone(),
            actions: self.actions.clone(),
            keeps: self.keeps,
            words: self.words,
            #[cfg(feature = "agent")]
            sent: self.sent,
        }
    }
}

impl<S> Default for MethodSet<S> {
    fn default() -> Self {
        MethodSet {
            slots: std::array::from_fn(|_| None),
            fallback: None,
            allow: Allow::Methods(Vec::new()),
            actions: Vec::new(),
            keeps: false,
            words: crate::stage::Words::NONE,
            #[cfg(feature = "agent")]
            sent: false,
        }
    }
}

impl<S: Clone + Send + Sync + 'static> MethodSet<S> {
    fn on<H: Handler<T, S>, T: 'static>(mut self, at: usize, handler: H) -> Self {
        assert!(self.slots[at].is_none(), "corten: a route has two handlers for {}", NAMES[at]);
        self.keeps |= handler.keeps().is_some();
        self.slots[at] = Some(Slot::handler(handler));
        let names: &[&'static str] = if at == GET { &["GET", "HEAD"] } else { &NAMES[at..=at] };
        if let Allow::Methods(allowed) = &mut self.allow {
            for name in names {
                if !allowed.contains(name) {
                    allowed.push(name);
                }
            }
        }
        self
    }

    /// Its `POST` handler as the page's post `name`, which a post whose `do` is `name` reaches.
    /// The route still allows `POST`.
    pub(crate) fn named(mut self, name: &'static str) -> Self {
        let slot = self.slots[POST].take().expect("corten: a named post is a post handler");
        assert!(!self.actions.iter().any(|(own, _)| *own == name), "corten: a route has two handlers for the action {name}");
        self.actions.push((name, slot));
        self
    }

    /// Whether a `POST` handler is its only one, and no action beside it.
    pub(crate) fn posts_alone(&self) -> bool {
        self.actions.is_empty() && matches!(&self.allow, Allow::Methods(names) if *names == ["POST"])
    }

    /// Whether a handler for every method (`any`) is its only one.
    pub(crate) fn any_alone(&self) -> bool {
        self.fallback.is_some() && self.slots.iter().all(Option::is_none) && self.actions.is_empty()
    }

    /// A route that says `unchecked_origin`: its word, and its handler behind what gives the handler
    /// back what the route's stage held ([`crate::relay::Unchecked`]).
    pub(crate) fn unchecked(self) -> Self {
        let words = crate::stage::Words::of(crate::stage::Words::UNCHECKED_ORIGIN);
        MethodSet { fallback: self.fallback.map(Slot::unchecked), words, ..self }
    }

    /// The handlers of both, which have none for the same method.
    pub(crate) fn merge(mut self, other: MethodSet<S>) -> Self {
        // A route's stages are its path's, so a path's handlers go without the same ones
        // (`App::router` names a route that says `without(..)` and is routed again first).
        assert!(self.words == other.words, "corten: a route's handlers go without different stages at one path");
        self.keeps |= other.keeps;
        #[cfg(feature = "agent")]
        {
            self.sent |= other.sent;
        }
        for (at, (mine, theirs)) in self.slots.iter_mut().zip(other.slots).enumerate() {
            if theirs.is_some() {
                assert!(mine.is_none(), "corten: a route has two handlers for {}", NAMES[at]);
                *mine = theirs;
            }
        }
        if other.fallback.is_some() {
            assert!(self.fallback.is_none(), "corten: a route has two handlers for any method");
            self.fallback = other.fallback;
        }
        for (name, slot) in other.actions {
            assert!(!self.actions.iter().any(|(own, _)| *own == name), "corten: a route has two handlers for the action {name}");
            self.actions.push((name, slot));
        }
        self.allow = match (self.allow, other.allow) {
            (Allow::Any, _) | (_, Allow::Any) => Allow::Any,
            (Allow::Methods(mut mine), Allow::Methods(theirs)) => {
                for name in theirs {
                    if !mine.contains(&name) {
                        mine.push(name);
                    }
                }
                Allow::Methods(mine)
            }
        };
        self
    }

    /// The handlers with the state they take, for a router without it.
    pub(crate) fn with_state<S2>(self, state: S) -> MethodSet<S2> {
        MethodSet {
            slots: self.slots.map(|slot| slot.map(|slot| slot.bind(&state))),
            fallback: self.fallback.map(|slot| slot.bind(&state)),
            allow: self.allow,
            actions: self.actions.into_iter().map(|(name, slot)| (name, slot.bind(&state))).collect(),
            keeps: self.keeps,
            words: self.words,
            #[cfg(feature = "agent")]
            sent: self.sent,
        }
    }

    /// Under `corten dev`: each `Public` handler's requests through [`Telling`]. A page's named
    /// posts are writes, which are never kept.
    fn telling(self) -> Self {
        MethodSet { slots: self.slots.map(|slot| slot.map(Slot::telling)), fallback: self.fallback.map(Slot::telling), ..self }
    }

    /// Each handler marking its request with the layout reads it gives itself.
    pub(crate) fn gives(self, gives: &'static [fn() -> std::any::TypeId]) -> Self {
        MethodSet {
            slots: self.slots.map(|slot| slot.map(|slot| slot.gives(gives))),
            fallback: self.fallback.map(|slot| slot.gives(gives)),
            allow: self.allow,
            actions: self.actions.into_iter().map(|(name, slot)| (name, slot.gives(gives))).collect(),
            keeps: self.keeps,
            words: self.words,
            #[cfg(feature = "agent")]
            sent: self.sent,
        }
    }
}

macro_rules! methods {
    ($($method:ident => $at:ident),*) => {
        $(
            /// A route's handler for this method, checked for nothing but being a handler (Corten's
            /// own routes and the tests'; an app's go through [`crate::route::get`] and the others).
            #[inline]
            pub(crate) fn $method<H: Handler<T, S>, T: 'static, S: Clone + Send + Sync + 'static>(handler: H) -> MethodSet<S> {
                MethodSet::default().on($at, handler)
            }
        )*

        #[allow(dead_code)]
        impl<S: Clone + Send + Sync + 'static> MethodSet<S> {
            $(
                /// This route's handler for this method too.
                #[inline]
                pub(crate) fn $method<H: Handler<T, S>, T: 'static>(self, handler: H) -> Self {
                    self.on($at, handler)
                }
            )*
        }
    };
}
methods!(get => GET, head => HEAD, post => POST, put => PUT, delete => DELETE, patch => PATCH, options => OPTIONS, trace => TRACE);

/// The `POST` of an MCP endpoint with a route tool, made with its state by `make`: an endpoint of
/// its own, not a handler's, so the router can give it the routes its calls go through once they
/// are made ([`Dispatch::bind_route_tools`]).
#[cfg(feature = "agent")]
pub(crate) fn route_tools<S>(make: Arc<dyn Fn(S) -> Route + Send + Sync>) -> MethodSet<S>
where
    S: Clone + Send + Sync + 'static,
{
    let mut set = MethodSet::default();
    set.slots[POST] = Some(Slot { held: Held::Unbound(make), public: None });
    set.allow = Allow::Methods(vec!["POST"]);
    set.sent = true;
    set
}

/// A route's handler for every method, those a route never names included; its answers say no
/// `Allow`.
#[inline]
pub(crate) fn any<H: Handler<T, S>, T: 'static, S: Clone + Send + Sync + 'static>(handler: H) -> MethodSet<S> {
    let keeps = handler.keeps().is_some();
    MethodSet { fallback: Some(Slot::handler(handler)), allow: Allow::Any, keeps, ..MethodSet::default() }
}

/// Routes being gathered for an app (its own, its areas', its APIs', Corten's), each path with its
/// handlers: what [`Router::new`] serves once they are all in.
pub(crate) struct Table<S = ()> {
    routes: Vec<Placed<S>>,
    /// The app's scopes when a route tool's call writes its event ([`Table::logging_calls`]).
    #[cfg(feature = "agent")]
    logs_calls: Option<Arc<crate::app::Scopes>>,
}

impl<S> Clone for Table<S> {
    fn clone(&self) -> Self {
        Table {
            routes: self.routes.clone(),
            #[cfg(feature = "agent")]
            logs_calls: self.logs_calls.clone(),
        }
    }
}

/// The app's routes for a path as the server behind a relay may read it ([`Table::as_read`]), in lowercase.
pub(crate) struct AsRead {
    found: matchit::Router<Found>,
    /// Whether every route and prefix is read as it is written: what the router finds for a path that
    /// is too is what these find.
    as_written: bool,
}

/// A route of [`AsRead`]'s.
struct Found {
    route: Arc<str>,
    /// Whether it says `unchecked_origin`.
    says: bool,
    /// Its path with the text it writes after a parameter, where it does, read as `found`'s paths are.
    written: Option<String>,
}

impl AsRead {
    /// Whether `path`, its own reading, which the router found a relay for, needs no more looking up to be
    /// the relay's. One with a last `/` does: it may be a route's without it.
    pub(crate) fn finds_as_the_router(&self, path: &str) -> bool {
        self.as_written && !has_a_capital(path) && !path.ends_with('/')
    }

    /// Whether `read` ([`crate::relay::read_again`]) is a path of the relay at `pattern`, and of no route
    /// that Corten checks without its last `/`, which a server may take for none.
    pub(crate) fn finds(&self, pattern: &str, read: &str) -> bool {
        let path = match has_a_capital(read) {
            true => std::borrow::Cow::Owned(read.to_ascii_lowercase()),
            false => std::borrow::Cow::Borrowed(read),
        };
        let found = |path| self.found.at(path).ok().map(|found| found.value);
        // The matcher has no text after a parameter, and what is left out of a segment may take it away.
        // Or the name before it: `/files/.zip;x.zip` is `/files/{name}.zip`'s as sent, and `/files/.zip`
        // for a server that cuts parameters, so the text has to follow something here too.
        let has_its_text = |written: &String| {
            written.split('/').zip(path.split('/')).all(|(want, name)| {
                want.split_once('}').is_none_or(|(_, after)| name.len() > after.len() && name.ends_with(after))
            })
        };
        let is_its = |found: &Found| *found.route == *pattern && found.written.as_ref().is_none_or(has_its_text);
        found(&path).is_some_and(is_its) && path.strip_suffix('/').and_then(found).is_none_or(|found| found.says)
    }
}

fn has_a_capital(path: &str) -> bool {
    path.bytes().any(|byte| byte.is_ascii_uppercase())
}

struct Placed<S> {
    path: Arc<str>,
    methods: MethodSet<S>,
    /// The path as written when text follows a parameter (`/feeds/{name}.xml` at
    /// `/feeds/{name}`): a request whose segment does not end in it is a `404`.
    written: Option<&'static str>,
    through: Through,
}

impl<S> Clone for Placed<S> {
    fn clone(&self) -> Self {
        Placed { path: self.path.clone(), methods: self.methods.clone(), written: self.written, through: self.through.clone() }
    }
}

/// What a route's requests go through on the way to its handler, its `404`, its `405` and the
/// router's `501` at its path.
#[derive(Clone)]
enum Through {
    /// The app's stages, given to [`Router::new`].
    App,
    /// Its lane in their place: a route that says `unstaged`, which keeps the host check and
    /// the few headers every answer needs ([`crate::route::Lane`]).
    Lane(Arc<dyn Stages>),
}

impl<S> Default for Table<S> {
    fn default() -> Self {
        Table {
            routes: Vec::new(),
            #[cfg(feature = "agent")]
            logs_calls: None,
        }
    }
}

impl<S: Clone + Send + Sync + 'static> Table<S> {
    pub(crate) fn new() -> Self {
        Table::default()
    }

    /// `methods` at `path`, beside the handlers already there for other methods.
    pub(crate) fn route(self, path: &str, methods: MethodSet<S>) -> Self {
        self.place(path, methods, None, Through::App)
    }

    /// `methods` at `path`, written `written` (text after some parameters): a request whose
    /// segment lacks the text is a `404`, whatever its method, once the route is matched.
    pub(crate) fn written(self, path: &str, written: &'static str, methods: MethodSet<S>) -> Self {
        self.place(path, methods, (written != path).then_some(written), Through::App)
    }

    /// `methods` at `path`, written `written`, going through `lane` in place of the app's stages
    /// (a route that says `unstaged`): its handler's answer, its `404` for a segment without the
    /// text after a parameter, its `405` and the router's `501` at its path all meet it.
    pub(crate) fn unstaged(self, path: &str, written: &'static str, methods: MethodSet<S>, lane: Arc<dyn Stages>) -> Self {
        self.place(path, methods, (written != path).then_some(written), Through::Lane(lane))
    }

    fn place(mut self, path: &str, methods: MethodSet<S>, written: Option<&'static str>, through: Through) -> Self {
        match self.routes.iter_mut().find(|placed| *placed.path == *path) {
            Some(placed) => {
                // An unstaged path is routed once (`App::router` refuses one routed again), so
                // two lanes never meet at one path.
                match (&placed.through, &through) {
                    (Through::App, Through::App) => {}
                    (Through::Lane(mine), Through::Lane(theirs)) => {
                        assert!(Arc::ptr_eq(mine, theirs), "corten: the unstaged route {path:?} is routed twice")
                    }
                    _ => panic!("corten: the route {path:?} is routed both unstaged and through the stages"),
                }
                placed.methods = std::mem::take(&mut placed.methods).merge(methods);
                placed.written = placed.written.or(written);
            }
            None => self.routes.push(Placed { path: path.into(), methods, written, through }),
        }
        self
    }

    /// Both tables' routes, the handlers of a path in both together.
    pub(crate) fn merge(mut self, other: Table<S>) -> Self {
        for Placed { path, methods, written, through } in other.routes {
            self = self.place(&path, methods, written, through);
        }
        self
    }

    /// Each route that says `unchecked_origin`, with how it is written where text follows a parameter.
    pub(crate) fn relays(&self) -> Box<[(Arc<str>, Option<&'static str>)]> {
        let says = |placed: &&Placed<S>| placed.methods.words.has(crate::stage::Words::UNCHECKED_ORIGIN);
        self.routes.iter().filter(says).map(|placed| (placed.path.clone(), placed.written)).collect()
    }

    /// The paths of the routes that say `without(..)`, through the app's stages, with their words.
    pub(crate) fn named(&self) -> impl Iterator<Item = (&str, crate::stage::Words)> {
        self.routes
            .iter()
            .filter(|placed| matches!(placed.through, Through::App) && !placed.methods.words.is_empty())
            .map(|placed| (&*placed.path, placed.methods.words))
    }

    /// The app's routes as a server behind a relay may find them, where one says `unchecked_origin`.
    /// Each of them is there, or the app does not start: one left out would be a route whose paths a
    /// relay passes on. `prefixes` are those of the areas, the APIs and Corten's own.
    pub(crate) fn as_read<'a>(&'a self, prefixes: impl Iterator<Item = &'a str>) -> Option<AsRead> {
        let says = |placed: &Placed<S>| placed.methods.words.has(crate::stage::Words::UNCHECKED_ORIGIN);
        let reading = |path: &str| {
            let read = crate::relay::read_again(path, false).map(|read| read.to_ascii_lowercase());
            read.unwrap_or_else(|| panic!("corten: the app has a route that says unchecked_origin, and servers read the path of its route {path:?} in more ways than one; give it one without an empty segment, one of dots or parameters alone, a \\ or a %"))
        };
        self.routes.iter().any(says).then(|| {
            let mut found = matchit::Router::new();
            for (at, placed) in self.routes.iter().enumerate() {
                let read = reading(&placed.path);
                let entry = Found { route: placed.path.clone(), says: says(placed), written: placed.written.map(reading) };
                if let Err(error) = found.insert(&*read, entry) {
                    let is_one_with = |other: &&Placed<S>| {
                        let mut alone = matchit::Router::new();
                        alone.insert(reading(&other.path), ()).is_ok() && alone.insert(&*read, ()).is_err()
                    };
                    let other = self.routes[..at].iter().find(is_one_with).map_or("none", |other| &*other.path);
                    panic!(
                        "corten: the app has a route that says unchecked_origin, and its routes {:?} and {other:?} have paths in common for a server that takes no account of case or of what a segment ends in, so a request to one could be read as the other's; give one of them another path ({error})",
                        placed.path
                    );
                }
            }
            let routes = self.routes.iter().flat_map(|placed| [Some(&*placed.path), placed.written].into_iter().flatten());
            let mut texts = routes.chain(prefixes);
            let as_written = texts.all(|text| crate::relay::read_again(text, false).is_some_and(|read| matches!(read, std::borrow::Cow::Borrowed(_)) && !has_a_capital(text)));
            AsRead { found, as_written }
        })
    }

    /// Whether a route's answer is one the app keeps (`Public`: a page or a whole body): an app
    /// with none has nothing a write could drop, so it counts no writes ([`crate::kept`]).
    pub(crate) fn keeps(&self) -> bool {
        self.routes.iter().any(|placed| placed.methods.keeps)
    }

    /// Under `corten dev`: each `Public` handler's requests through [`Telling`], which says what a
    /// release build does with its answer.
    pub(crate) fn telling(mut self) -> Self {
        let routes = self.routes.into_iter().map(|placed| Placed { methods: placed.methods.telling(), ..placed });
        self.routes = routes.collect();
        self
    }

    /// Under the access log: the request a route tool's call sends its route writes an event of its
    /// own ([`crate::access::ToolLine`]), since it reaches the route inside the log. `scopes` says
    /// which API answers in a route's place ([`crate::app::Scopes::foreign`]).
    #[cfg(feature = "agent")]
    pub(crate) fn logging_calls(mut self, scopes: Arc<crate::app::Scopes>) -> Self {
        self.logs_calls = Some(scopes);
        self
    }

    /// The routes with the state their handlers take.
    #[allow(dead_code)]
    pub(crate) fn with_state<S2>(self, state: S) -> Table<S2> {
        let routes = self.routes.into_iter().map(|placed| Placed {
            path: placed.path,
            methods: placed.methods.with_state(state.clone()),
            written: placed.written,
            through: placed.through,
        });
        Table {
            routes: routes.collect(),
            #[cfg(feature = "agent")]
            logs_calls: self.logs_calls.clone(),
        }
    }
}

/// What goes around a request's route: the app's stages ([`crate::middleware`]'s order), made
/// by [`crate::App::router`] with what the area or API each route is in sets, or an unstaged
/// route's lane ([`crate::route::Lane`]) in their place.
pub(crate) trait Stages: Send + Sync + 'static {
    /// The request through the stages, `route` last.
    fn run(self: Arc<Self>, req: Request, route: &Route) -> Answering;

    /// [`Stages::run`] for a request whose coding offer [`Stages::planned`] already read, so the
    /// stages do not negotiate it again.
    #[inline]
    fn run_offered(self: Arc<Self>, req: Request, route: &Route, _: Negotiated) -> Answering {
        self.run(req, route)
    }

    /// The writer of `route`'s plan and the coding it answers with, where the stages have a plan
    /// that admits `req` (`crate::app`'s planned reads and writes), or the route to run `req`
    /// with through [`Stages::run_offered`] (a declined plan's ordinary handler) and the offer
    /// read on the way. A planned answer holds nothing of the stages, so it is made without a
    /// count on them: with one, every request on every core wrote the same count, which the
    /// cores then passed among them (`App::per_core`).
    #[inline]
    fn planned<'r>(
        &self,
        _: &Request,
        route: &'r Route,
    ) -> Result<(&'r ReadWriter, crate::app::ReadOffer), (&'r Route, Negotiated)> {
        Err((route, UNREAD))
    }
}

/// How a route's requests go through its stages, as [`Router::new`] is told of each.
pub(crate) enum Staged {
    /// The router runs them, with the route.
    Stages(Arc<dyn Stages>, Option<crate::app::ReadPlans>),
    /// A relay's (`unchecked_origin`): they are in the endpoint this makes of its handler, which
    /// decides whether the path is the relay's before they run, and is given how the route is written
    /// where text follows a parameter. The router calls it as it is, so a request counts one set of
    /// stages, as any other does.
    Endpoint(Box<dyn FnOnce(Route, Option<&'static str>) -> Route>),
}

/// The coding offer the stages read for a plan, handed on to the ordinary stages when the plan
/// declines ([`Stages::run_offered`]); `None` where nothing was read, which they read then.
#[cfg(feature = "compress-rust")]
pub(crate) type Negotiated = Option<crate::compress::Accepts>;
/// Without compression there is no offer to read.
#[cfg(not(feature = "compress-rust"))]
pub(crate) type Negotiated = ();

/// No offer read: the stages read it themselves.
#[cfg(feature = "compress-rust")]
pub(crate) const UNREAD: Negotiated = None;
/// No offer read: the stages read it themselves.
#[cfg(not(feature = "compress-rust"))]
pub(crate) const UNREAD: Negotiated = ();

/// The finished app: its routes, Corten's own, the stages around them and the app's
/// [layers](crate::App::layer), as [`crate::App::router`] makes it. A tower `Service`, cloned
/// cheaply, for a test that sends what [`crate::App::test`]'s client does not or a server of the
/// app's own; [`crate::serve`] serves it itself. Its answer says its length in its body's
/// `size_hint`, which the server writes as `Content-Length`; only a `HEAD`'s, whose body is
/// dropped, carries the header from here.
#[derive(Clone)]
pub struct Router {
    inner: Inner,
    /// Whether this is the router a server calls, outside every layer: it alone empties a `HEAD`'s
    /// body and says its length, after the layers have had the answer, as axum's did.
    edge: bool,
    /// Whether an MCP endpoint with a route tool is among its routes ([`Entry::sent`]), or may be
    /// in a router one of the app's own layers answers from ([`Router::layer`]): a connection with a value of its own then says how to copy it, for a call
    /// to forward (`crate::client::ForwardInfo`).
    #[cfg(feature = "agent")]
    route_tools: bool,
}

#[derive(Clone)]
enum Inner {
    Routes(Arc<Dispatch>),
    /// A tower layer of the app's around the routes ([`crate::App::layer`]).
    Layered(Arc<dyn Outer>),
}

impl std::fmt::Debug for Router {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Router").finish_non_exhaustive()
    }
}

#[cfg_attr(feature = "agent", derive(Clone))]
struct Dispatch {
    /// Held here, not behind a pointer, so the one router of an app without per-core workers reads
    /// its tree directly; each worker's copy ([`Router::for_worker`]) has its own.
    paths: matchit::Router<usize>,
    routes: Vec<Entry>,
    /// The app's stages for an unknown URL's `404`, and for a route given none of its own.
    stages: Option<Arc<dyn Stages>>,
    not_found: Route,
    connect: Option<(Route, Arc<dyn Stages>)>,
    /// A method no route in the app has a handler for (`PROPFIND` with no `any` route): `501`.
    not_implemented: Route,
    known: Known,
    /// Held here, as `paths` is.
    policies: crate::security::WirePolicies,
    /// The methods some route has a plan for ([`Entry::plans`], `crate::h1::head::READS_PLANNED`
    /// and `WRITES_PLANNED`): Corten's connection gives a head of one that a plan may answer with
    /// its field lines outside its map, which [`Dispatch::answer`] fills where the plan does not
    /// answer it (`crate::h1::fill`).
    plans: u8,
    /// [`Table::logging_calls`].
    #[cfg(feature = "agent")]
    logs_calls: Option<Arc<crate::app::Scopes>>,
    /// What a server needs of the app these routes were made from ([`Kept`]); read as a server
    /// starts and never by a request.
    kept: Option<Arc<Kept>>,
}

/// What a [`crate::Server`] given a bare [`Router`] keeps of the app it was made from
/// ([`crate::App::router`]): how long its requests may take, which bounds the drain past the
/// server's grace, and whether the app had tasks, which the server does not run. The work its
/// handlers finish is not here: a router is `Clone`, and each server that serves it tells and
/// waits for the work of its own connections' requests (`crate::task::Serving`).
pub(crate) struct Kept {
    /// The app's drain with no grace of its own: the longest deadline, and whether routes differ.
    pub(crate) drain: crate::app::Drain,
    pub(crate) tasks: bool,
}

/// A path's handlers, ready to answer.
#[cfg_attr(feature = "agent", derive(Clone))]
struct Entry {
    path: Arc<str>,
    slots: [Option<Route>; 9],
    other: OtherMethods,
    written: Option<&'static str>,
    /// The stages its requests go through: the app's, with what the area or API it is in sets,
    /// or its lane in their place. None for a relay, whose endpoint has them ([`Staged::Endpoint`]).
    stages: Option<Arc<dyn Stages>>,
    /// Whether a method of it has a plan ([`bind_reads`]), whose answer the router asks the
    /// stages for first ([`Stages::planned`]).
    plans: bool,
    /// An MCP endpoint with a route-derived tool ([`MethodSet::sent`]), whose `POST` is an
    /// endpoint [`Dispatch::bind_route_tools`] gives the routes its calls go through.
    #[cfg(feature = "agent")]
    sent: bool,
}

/// Only entries with a planned method select the stage slot that checks admission. The
/// normal method selection still decides between explicit HEAD, GET, another method, or a refusal.
/// Gives the methods it planned (`crate::h1::head::READS_PLANNED`, `WRITES_PLANNED`).
fn bind_reads(slots: &mut [Option<Route>; 9], plans: &crate::app::ReadPlans) -> u8 {
    let mut any = 0;
    for route in slots[..=HEAD].iter_mut().flatten() {
        if let Some(planned) = route.clone().bind_read(plans) {
            *route = planned;
            any |= crate::h1::head::READS_PLANNED;
        }
    }
    if let Some(route) = &mut slots[POST] {
        if let Some(planned) = route.clone().bind_write(plans) {
            *route = planned;
            any |= crate::h1::head::WRITES_PLANNED;
        }
    }
    any
}

struct ReadMethod<F> {
    plan: Arc<crate::app::PlannedRead>,
    planned: F,
    ordinary: Route,
    /// The same handler's planned read of another copy of the plan ([`Endpoint::for_worker`]).
    again: Box<dyn Fn(Arc<crate::app::PlannedRead>) -> Route + Send + Sync>,
}

impl<F: Fn(Request, MatchedPath, crate::app::ReadOffer) -> Answering + Send + Sync + 'static> Endpoint for ReadMethod<F> {
    fn call(&self, req: Request) -> Answering {
        self.ordinary.call(req)
    }

    fn planned(&self, req: &Request, names: u8) -> Result<&ReadWriter, Option<&Route>> {
        if self.plan.accepts(req, names) {
            Ok(&self.planned)
        } else {
            Err(Some(&self.ordinary))
        }
    }

    fn plans(&self, _: &Request) -> bool {
        true
    }

    fn for_worker(&self, plans: &mut crate::app::WorkerPlans) -> Option<Route> {
        Some((self.again)(plans.read(&self.plan)))
    }
}

/// A `POST` the write plan can answer: the stages' host and same-origin checks admit it, the
/// same-origin check refuses it with the stages' refusal, or it takes the stages with the
/// ordinary handler. Only `call` is forwarded to that handler; the trait's other answers are
/// the defaults, which equal its own for every handler a write plan binds (`write_method`).
struct WriteMethod<F, G> {
    plan: Arc<crate::app::PlannedWrite>,
    planned: F,
    refused: G,
    ordinary: Route,
    /// The same handler's planned write of another copy of the plan ([`Endpoint::for_worker`]).
    again: Box<dyn Fn(Arc<crate::app::PlannedWrite>) -> Route + Send + Sync>,
}

impl<F, G> Endpoint for WriteMethod<F, G>
where
    F: Fn(Request, MatchedPath, crate::app::ReadOffer) -> Answering + Send + Sync + 'static,
    G: Fn(Request, MatchedPath, crate::app::ReadOffer) -> Answering + Send + Sync + 'static,
{
    fn call(&self, req: Request) -> Answering {
        self.ordinary.call(req)
    }

    // The stages negotiate a coding offer once and pass its winner to the planned writer. Where
    // Corten's connection noted the head's names, one outside the write's list declines before
    // that negotiation (`plans`); a head it did not read declines here, after it.
    fn planned(&self, req: &Request, names: u8) -> Result<&ReadWriter, Option<&Route>> {
        match self.plan.admits(req, names) {
            Some(true) => Ok(&self.planned),
            Some(false) => Ok(&self.refused),
            None => Err(Some(&self.ordinary)),
        }
    }

    // A write the plan declines by its fields takes the stages with this route, which calls the
    // ordinary handler, before the stages read the coding offer for the plan.
    fn plans(&self, req: &Request) -> bool {
        let names = crate::h1::names();
        let admitted = names == 0 || crate::app::PlannedWrite::accepts_noted(req.headers(), names);
        // The note's classes (`PlannedRead::names`) and the write's own list
        // (`PlannedWrite::accepts_fields`) are kept by hand: every request a debug build serves
        // checks that they agree.
        debug_assert!(
            names == 0
                || crate::h1::whole(req.headers(), |headers| admitted == crate::app::PlannedWrite::accepts_fields(headers)),
            "{:?}",
            req.headers()
        );
        admitted
    }

    fn for_worker(&self, plans: &mut crate::app::WorkerPlans) -> Option<Route> {
        Some((self.again)(plans.write(&self.plan)))
    }
}

#[derive(Clone)]
enum OtherMethods {
    Any(Route),
    Refuse(Route),
}

impl Entry {
    /// The handler for `method`, or the endpoint that refuses it.
    #[inline]
    fn pick<'a>(&'a self, method: &Method, dispatch: &'a Dispatch) -> &'a Route {
        let own = match *method {
            Method::HEAD => self.slots[HEAD].as_ref().or(self.slots[GET].as_ref()),
            _ => slot_of(method).and_then(|at| self.slots[at].as_ref()),
        };
        match own {
            Some(route) => route,
            None => self.other.pick(method, dispatch),
        }
    }

    /// Its own path and planned reads, bound to the worker's copies of their plans (`plans`),
    /// the rest shared ([`Router::for_worker`]).
    fn for_worker(&self, plans: &mut crate::app::WorkerPlans) -> Entry {
        let slots =
            self.slots.each_ref().map(|slot| slot.as_ref().map(|route| route.for_worker(plans).unwrap_or_else(|| route.clone())));
        Entry {
            path: Arc::from(&*self.path),
            slots,
            other: self.other.clone(),
            written: self.written,
            stages: self.stages.clone(),
            plans: self.plans,
            #[cfg(feature = "agent")]
            sent: self.sent,
        }
    }
}

impl OtherMethods {
    /// An `any` handler, the route's `405` for an app-known method, or the app's `501`.
    #[cold]
    fn pick<'a>(&'a self, method: &Method, dispatch: &'a Dispatch) -> &'a Route {
        match self {
            Self::Any(route) => route,
            Self::Refuse(route) if dispatch.known.has(method) => route,
            Self::Refuse(_) => &dispatch.not_implemented,
        }
    }
}

impl Router {
    /// `table`'s routes, each through the stages `at` gives for its path and the stages it goes
    /// without, or `stages` where it gives none (and an unknown URL too, a `404`), unless it has a lane of its own. A path the
    /// router cannot hold beside another (`/a/{x}` beside `/a/{y}`) stops the app, naming it.
    pub(crate) fn new(
        table: Table,
        connect: Option<(Route, Arc<dyn Stages>)>,
        stages: Option<Arc<dyn Stages>>,
        policies: crate::security::WirePolicies,
        at: impl Fn(&str, crate::stage::Words) -> Option<Staged>,
    ) -> Self {
        let mut paths = matchit::Router::new();
        let mut routes = Vec::with_capacity(table.routes.len());
        let mut methods_planned = 0;
        for Placed { path, methods, mut written, through } in table.routes {
            #[cfg(feature = "agent")]
            let sent = methods.sent;
            if let Err(error) = paths.insert(&*path, routes.len()) {
                panic!("corten: the route {path:?} cannot be routed beside the app's others: {error}");
            }
            let mut other = match methods.allow {
                Allow::Any => OtherMethods::Any(methods.fallback.expect("any has a fallback handler").route()),
                Allow::Methods(names) => {
                    let allow = HeaderValue::from_str(&names.join(",")).expect("method names are header text");
                    OtherMethods::Refuse(Arc::new(WrongMethod(allow)))
                }
            };
            let (around, plan) = match through {
                Through::App => match at(&path, methods.words) {
                    Some(Staged::Stages(stages, plan)) => (Some(stages), plan),
                    Some(Staged::Endpoint(make)) => {
                        let OtherMethods::Any(route) = other else { panic!("corten: only `any` says unchecked_origin") };
                        other = OtherMethods::Any(make(route, written.take()));
                        (None, None)
                    }
                    None => (stages.clone(), None),
                },
                Through::Lane(lane) => (Some(lane), None),
            };
            let mut slots = methods.slots.map(|slot| slot.map(Slot::route));
            // A page's named posts: its `POST` handler chooses among them by the post's `do`, so
            // no other request, and no post to a route without them, reads its query.
            if !methods.actions.is_empty() {
                let actions = methods.actions.into_iter().map(|(name, slot)| (name, slot.route())).collect();
                slots[POST] = Some(Arc::new(Chooser::new(slots[POST].take(), actions)));
                // A debug build marks the route's requests, so only a page of a route with named
                // posts is checked for a post form that would send to one again (`Req`).
                #[cfg(debug_assertions)]
                {
                    slots = slots.map(|slot| slot.map(|inner| Arc::new(Posts { inner }) as Route));
                }
            }
            let (stages, planned) = match (around, plan) {
                (Some(around), Some(plan)) => match bind_reads(&mut slots, &plan) {
                    0 => (Some(around), 0),
                    planned => (Some(plan.stages), planned),
                },
                (stages, _) => (stages, 0),
            };
            methods_planned |= planned;
            routes.push(Entry {
                path,
                slots,
                other,
                written,
                stages,
                plans: planned != 0,
                #[cfg(feature = "agent")]
                sent,
            });
        }
        let not_found = not_found();
        let not_implemented: Route = Arc::new(Unimplemented);
        let mut known = Known::of(routes.iter());
        if connect.is_some() {
            known.slots |= 1 << CONNECT;
        }
        let plans = methods_planned;
        let dispatch = Dispatch {
            paths,
            routes,
            stages,
            not_found,
            not_implemented,
            known,
            connect,
            policies,
            plans,
            #[cfg(feature = "agent")]
            logs_calls: table.logs_calls,
            kept: None,
            #[cfg(feature = "compress-rust")]
            repeated: 0,
        };
        #[cfg(feature = "agent")]
        let (dispatch, route_tools) = dispatch.bind_route_tools();
        Router {
            inner: Inner::Routes(Arc::new(dispatch)),
            edge: true,
            #[cfg(feature = "agent")]
            route_tools,
        }
    }

    /// A copy of these routes for one of the app's per-core workers ([`crate::App::per_core`]).
    /// Each answer writes a count on its route's path (`MatchedPath`) and on a planned read's
    /// plan and fields; written from every core, those counts move between the cores' caches
    /// with each request. A worker's copy has its own of each, and shares the handlers, the
    /// stages and the rest; a route tool's call goes through it too, by the worker's own copy of
    /// the tool's endpoint ([`Dispatch::bind_route_tools`]). A router inside the app's layers is
    /// shared as it is.
    pub(crate) fn for_worker(&self) -> Router {
        match &self.inner {
            Inner::Routes(dispatch) => {
                let worker = dispatch.for_worker();
                #[cfg(feature = "agent")]
                let (worker, _) = worker.bind_route_tools();
                let mut router = self.clone();
                router.inner = Inner::Routes(Arc::new(worker));
                router
            }
            Inner::Layered(_) => self.clone(),
        }
    }

    /// Gives these routes, as they are made and before any layer goes around them, what a server
    /// keeps of their app ([`Kept`]).
    pub(crate) fn keep(mut self, kept: Arc<Kept>) -> Self {
        let Inner::Routes(dispatch) = &mut self.inner else { unreachable!("called before app layers") };
        Arc::get_mut(dispatch).expect("the routes were just made").kept = Some(kept);
        self
    }

    /// What a server keeps of the app these routes were made from, through every layer around
    /// them; none for routes made without an app.
    pub(crate) fn kept(&self) -> Option<&Arc<Kept>> {
        match &self.inner {
            Inner::Routes(dispatch) => dispatch.kept.as_ref(),
            Inner::Layered(outer) => outer.kept(),
        }
    }

    /// The methods some route has a plan for, outside every layer
    /// (`crate::h1::head::READS_PLANNED`, `WRITES_PLANNED`): such a router fills a request's
    /// header map where its plan does not answer it ([`Dispatch::answer`]).
    pub(crate) fn plans(&self) -> u8 {
        match &self.inner {
            Inner::Routes(dispatch) => dispatch.plans,
            Inner::Layered(_) => 0,
        }
    }

    pub(crate) fn wire_policy(&self, index: crate::security::PolicyIndex) -> &crate::security::DeferredPolicy {
        let Inner::Routes(dispatch) = &self.inner else { unreachable!("layered routers never defer policy") };
        dispatch.policies.get(index)
    }

    /// A logging app with tower layers carries its matched name out through those layers.
    pub(crate) fn record_route(self, names: Names) -> Self {
        self.around(true, |inner| Arc::new(Recording { inner, names }))
    }

    /// The names an access line gives the routes: what each is written as, sharing the router's
    /// copy. `leaves` says which routes may leave a request to another scope ([`Names::of`]);
    /// `scopes` decides it for each request.
    pub(crate) fn access_names(&self, scopes: Arc<crate::app::Scopes>, leaves: impl Fn(&str) -> Leaves) -> Names {
        let Inner::Routes(dispatch) = &self.inner else { unreachable!("called before app layers") };
        let mut paths = matchit::Router::new();
        for entry in &dispatch.routes {
            let leaves = leaves(entry.path.as_ref());
            // A relay's endpoint has how it is written ([`Staged::Endpoint`]).
            let written = if let Leaves::ToOthers(written) = leaves { written } else { entry.written };
            let named = AccessName {
                route: written.map_or_else(|| entry.path.clone(), Arc::from),
                pattern: entry.path.clone(),
                written,
                leaves,
            };
            paths.insert(entry.path.as_ref(), named).expect("router paths were already validated");
        }
        Names { paths, scopes }
    }

    /// Outside the final HTTP fix as well as every app layer. Reuses the optional outer-service
    /// path, leaving a disabled app's future and its response untouched. `names` is `None` when
    /// [`Router::record_route`] names the route inside the app's layers.
    pub(crate) fn access_log(self, names: Option<Names>) -> Self {
        self.around(false, |inner| Arc::new(AccessRouter { inner, names }))
    }

    /// This router inside `layer` ([`crate::App::layer`]).
    pub(crate) fn layer<L>(self, layer: L) -> Router
    where
        L: tower_layer::Layer<Router>,
        L::Service: tower_service::Service<Request> + Clone + Send + Sync + 'static,
        <L::Service as tower_service::Service<Request>>::Response: IntoResponse + 'static,
        <L::Service as tower_service::Service<Request>>::Error: Into<Infallible> + 'static,
        <L::Service as tower_service::Service<Request>>::Future: Send + 'static,
    {
        let kept = self.kept().cloned();
        #[cfg_attr(not(feature = "agent"), allow(unused_mut))]
        let mut layered = self.around(true, |inside| Arc::new(Around(layer.layer(inside), kept)));
        // The layer is the app's own code, which may answer from another router with such a tool.
        #[cfg(feature = "agent")]
        {
            layered.route_tools = true;
        }
        layered
    }

    /// This router inside `outer`, which takes over as the [edge](Router::edge) or leaves it to
    /// the router inside.
    fn around(mut self, edge: bool, outer: impl FnOnce(Router) -> Arc<dyn Outer>) -> Router {
        let mut around = self.clone();
        self.edge &= !edge;
        around.inner = Inner::Layered(outer(self));
        around.edge = edge;
        around
    }

    /// Whether a route tool's call may forward the value of a connection it serves
    /// (`crate::client::ForwardInfo`).
    #[cfg(feature = "agent")]
    pub(crate) fn route_tools(&self) -> bool {
        self.route_tools
    }

    #[inline]
    pub(crate) fn answer(&self, req: Request) -> RouterFuture {
        match &self.inner {
            Inner::Routes(dispatch) => dispatch.answer(req, self.edge),
            Inner::Layered(outer) => {
                let fix = self.edge.then(|| Fix::of(req.method(), true));
                RouterFuture { answering: outer.call(req), fix }
            }
        }
    }
}

/// The app's routes, for a request Corten makes while it answers another: a route-derived MCP
/// tool's call (`corten::agent::Tools::from_route`) reaches its route through the stages that
/// route's entry has (its areas' or API's, its `without(..)`, or its lane), the app's middleware and
/// its area's or API's among them, with the same failures, as a client's request for the same URL
/// would. Held by the endpoint whose tools' calls go through them, which each copy of the app's
/// routes gives its own as it is made ([`Dispatch::bind_route_tools`]) and a call borrows. They
/// share each route's path with the routes that answered the MCP request, which under
/// [`crate::App::per_core`] is the worker's own ([`Router::for_worker`]), so a call writes its
/// count there, as the worker's requests do, not on a path every worker shares; inside a layer or
/// the access log the workers share one set of routes, for a call as for any request.
#[cfg(feature = "agent")]
pub(crate) struct Reentry(Dispatch);

/// Why a route tool's call reached no route ([`Reentry::answer`]).
#[cfg(feature = "agent")]
pub(crate) enum Unreached {
    /// The app serves no route written as the tool's: the app's fault, whatever the arguments.
    NotServed,
    /// Another of the app's routes answers the path the arguments give (`/items/new` beside
    /// `/items/{id}`, called with `id` "new"), or none does: the arguments', which the caller can
    /// correct. The path is given back for the caller's message.
    Elsewhere { path: String, other: bool },
}

#[cfg(feature = "agent")]
impl Reentry {
    /// The app's scopes when a call through these routes writes its event
    /// ([`Table::logging_calls`]).
    pub(crate) fn logs_calls(&self) -> Option<&crate::app::Scopes> {
        self.0.logs_calls.as_deref()
    }

    /// `req` through the route its path matches, which must be the one written `pattern`, as
    /// [`Dispatch::answer`] sends a client's: through every middleware of the app's and of the
    /// route's area or API, which the MCP request went through too, so each decides for the
    /// route's method, URL, body and [`MatchedPath`] (the request carries
    /// [`crate::agent::ToolCall`], by which one that counts requests can tell it). No plan answers
    /// it: a plan reads what Corten's connection noted of the head it read, which is not this
    /// request's, and a declined plan's answer is the stages' anyway. A path another route
    /// answers, or none does, is [`Unreached::Elsewhere`] when the app serves `pattern`, which
    /// the arguments then missed, and [`Unreached::NotServed`] when it does not.
    pub(crate) fn answer(&self, mut req: Request, pattern: &str) -> Result<Answering, Unreached> {
        let dispatch = &self.0;
        let reached = {
            let path = req.uri().path();
            match dispatch.paths.at(path) {
                Ok(found) => {
                    let entry = &dispatch.routes[*found.value];
                    let whole = match entry.written {
                        Some(written) => crate::route::routes_path(written, path),
                        None => true,
                    };
                    if &*entry.path == pattern && whole {
                        Ok((*found.value, MatchedPath::new(&entry.path, req.uri(), &found.params, HeadRoute::NotHead)))
                    } else {
                        // Whether another route answers the path, not this one in part.
                        Err(&*entry.path != pattern)
                    }
                }
                Err(_) => Err(false),
            }
        };
        let (at, matched) = match reached {
            Ok(reached) => reached,
            Err(_) if !dispatch.routes.iter().any(|entry| &*entry.path == pattern) => return Err(Unreached::NotServed),
            Err(other) => return Err(Unreached::Elsewhere { path: req.uri().path().to_owned(), other }),
        };
        let entry = &dispatch.routes[at];
        let route = entry.pick(req.method(), dispatch);
        req.extensions_mut().insert(matched);
        Ok(match &entry.stages {
            Some(stages) => stages.clone().run(req, route),
            None => route.call(req),
        })
    }
}

/// A test's routes served as they are, with no stage around them.
#[cfg(test)]
impl From<Table> for Router {
    fn from(table: Table) -> Router {
        Router::new(table, None, None, Default::default(), |_, _| None)
    }
}

impl Dispatch {
    /// Puts the field lines a head a plan may answer came with outside its map in it
    /// (`crate::h1::fill`), before anything but the plan's own checks reads the request: none came
    /// so to a router with no plan.
    #[inline(always)]
    fn fill(&self, req: &mut Request) {
        if self.plans != 0 {
            crate::h1::fill(req.headers_mut());
        }
    }

    /// [`Router::for_worker`]: the same table, with each entry's own copy, one copy of each plan
    /// for all of them, and its own paths' tree and policies, which no request writes a count on
    /// but which the router reads in place.
    fn for_worker(&self) -> Dispatch {
        let mut plans = crate::app::WorkerPlans::default();
        Dispatch {
            paths: self.paths.clone(),
            routes: self.routes.iter().map(|entry| entry.for_worker(&mut plans)).collect(),
            stages: self.stages.clone(),
            not_found: self.not_found.clone(),
            connect: self.connect.clone(),
            not_implemented: self.not_implemented.clone(),
            known: self.known,
            policies: self.policies.clone(),
            plans: self.plans,
            #[cfg(feature = "agent")]
            logs_calls: self.logs_calls.clone(),
            kept: self.kept.clone(),
        }
    }

    /// These routes, as they are made, with each MCP endpoint that has a route tool given the
    /// routes its tools' calls go through ([`Reentry`]): a copy of these, sharing each entry's path,
    /// handlers and stages. An endpoint holding the routes it is in would keep them for good, so
    /// the copy holds the endpoints as they were before this. And whether there is such an endpoint:
    /// routes without one are not copied.
    #[cfg(feature = "agent")]
    fn bind_route_tools(mut self) -> (Dispatch, bool) {
        let any = self.routes.iter().any(|entry| entry.sent);
        if any {
            let calls = Arc::new(Reentry(self.clone()));
            for entry in self.routes.iter_mut().filter(|entry| entry.sent) {
                let bound = entry.slots[POST].as_ref().and_then(|post| post.bind_route_tools(calls.clone()));
                entry.slots[POST] = Some(bound.expect("corten: an MCP endpoint with a route tool takes the app's routes"));
            }
        }
        (self, any)
    }

    #[inline]
    fn answer(&self, mut req: Request, edge: bool) -> RouterFuture {
        let fix = Fix::of(req.method(), edge);
        let path = req.uri().path();
        let routed = match self.paths.at(path) {
            Ok(found) => {
                let entry = &self.routes[*found.value];
                let head = match *req.method() {
                    Method::HEAD if entry.slots[HEAD].is_some() => HeadRoute::Explicit,
                    Method::HEAD => HeadRoute::OfGet,
                    _ => HeadRoute::NotHead,
                };
                let matched = MatchedPath::new(&entry.path, req.uri(), &found.params, head);
                // A segment without the text the route writes after its parameter is not the
                // route's, whatever the method; no other route answers it either.
                let route = match entry.written {
                    Some(written) if !crate::route::routes_path(written, path) => &self.not_found,
                    _ => entry.pick(req.method(), self),
                };
                #[cfg(feature = "agent")]
                let sent = entry.sent;
                #[cfg(not(feature = "agent"))]
                let sent = ();
                Some((route, entry.stages.as_ref(), matched, entry.plans, sent))
            }
            Err(_) => None,
        };
        let Some((route, stages, matched, plans, sent)) = routed else {
            self.fill(&mut req);
            return self.unrouted(req, fix);
        };
        // Asked of the entry and the route first: the request is moved into the stages' look only
        // for a route with a plan. Neither reads the route matched.
        let declined = match stages {
            Some(stages) if plans && route.plans(&req) => match stages.planned(&req, route) {
                // Only the plan's URL readers read the route, and nothing runs between here and
                // them: it goes to the writer beside the request, not boxed in its extensions.
                Ok((answer, offer)) => {
                    crate::h1::planned();
                    return RouterFuture { answering: answer(req, matched, offer), fix: Some(fix) };
                }
                Err(declined) => Some(declined),
            },
            _ => None,
        };
        // A head a plan may answer came with its field lines outside its map, which only the
        // plan's own checks read there: they go in the map before anything else reads it.
        self.fill(&mut req);
        // An MCP endpoint with a route tool keeps what the client sent, before any middleware can
        // add to it or change it, for a call to forward.
        #[cfg(feature = "agent")]
        if sent && *req.method() == Method::POST {
            crate::agent::sent(&mut req);
        }
        #[cfg(not(feature = "agent"))]
        let () = sent;
        req.extensions_mut().insert(matched);
        let answering = match (stages, declined) {
            (Some(stages), Some((route, offered))) => stages.clone().run_offered(req, route, offered),
            (Some(stages), None) => stages.clone().run(req, route),
            (None, _) => route.call(req),
        };
        RouterFuture { answering, fix: Some(fix) }
    }

    /// The answer to a target no route has: a `404`, but for `OPTIONS *`, which asks what the
    /// server itself supports (RFC 9110 9.3.7) and is answered `204` with the methods some route
    /// has a handler for as its `Allow` ([`Known`], [`ServerWide`]). Not a `405`: no method is
    /// allowed at `*`, so its `Allow` would be empty and say that `OPTIONS` is not allowed either.
    /// The host check has refused `*` with any other method (`crate::security`). The `204` is made
    /// here, for the request that asks, so the router holds nothing more for it.
    #[cold]
    #[inline(never)]
    fn unrouted(&self, mut req: Request, fix: Fix) -> RouterFuture {
        // One here is another app's, whose handler handed its request to these routes.
        req.extensions_mut().remove::<MatchedPath>();
        let star;
        let tunnel = match *req.method() {
            Method::CONNECT
                if req.version() == http::Version::HTTP_11 && req.uri().authority().is_some() && req.uri().scheme().is_none() =>
            {
                self.connect.as_ref()
            }
            _ => None,
        };
        if let Some((route, stages)) = tunnel {
            req.extensions_mut().insert(crate::upgrade::TunnelRoute::Selected);
            return RouterFuture { answering: stages.clone().run(req, route), fix: Some(fix) };
        }
        let route = if *req.method() == Method::OPTIONS && req.uri().path() == "*" {
            star = Arc::new(ServerWide(self.known.allow())) as Route;
            &star
        } else {
            &self.not_found
        };
        let answering = match &self.stages {
            Some(stages) => stages.clone().run(req, route),
            None => route.call(req),
        };
        RouterFuture { answering, fix: Some(fix) }
    }
}

/// Outside every layer, remove the body for a `HEAD`, which keeps the length its `GET` would say when
/// the body's is known, nor for a `2xx` to `CONNECT`, which loses its `Content-Length` and
/// `Transfer-Encoding` too.
///
/// The length of any other answer is left to the server, which writes it from the body's exact
/// size into the head it sends (Corten's HTTP/1 encoder, `content-length: 0` included where a
/// status may have one and nothing else frames the answer, as hyper 1.12's did). Setting the
/// header here as well made the value in two allocations and put it in the map for the encoder
/// to find again, 803 instructions a request on the lean catalog page
/// (docs/design.md#choice-axum-router). So an answer taken from the router without Corten's
/// server, by a test or an app's own loop, says its length in its body's `size_hint`,
/// not in a header, unless its handler set the header itself.
struct Fix {
    method: Asked,
}

#[derive(Clone, Copy, PartialEq)]
enum Asked {
    Head,
    Connect,
    /// Any other method, and every method inside a layer, which may still change the body.
    Other,
}

impl Fix {
    #[inline]
    fn of(method: &Method, edge: bool) -> Fix {
        let method = match *method {
            _ if !edge => Asked::Other,
            Method::HEAD => Asked::Head,
            Method::CONNECT => Asked::Connect,
            _ => Asked::Other,
        };
        Fix { method }
    }

    // Always, as `RouterFuture::poll`, its one caller in the source, which says why.
    #[inline(always)]
    fn apply(self, mut res: Response) -> Response {
        use http_body::Body as _;
        if self.method == Asked::Connect && res.status().is_success() {
            // RFC 9110 9.3.6: a `2xx` to `CONNECT` switches the connection to a tunnel, so it has no
            // content, and a server must not send `Content-Length` or `Transfer-Encoding` in it.
            // Keep the private empty acceptance: the connection binds the callback to this answer.
            let headers = res.headers_mut();
            headers.remove(header::CONTENT_LENGTH);
            headers.remove(header::TRANSFER_ENCODING);
            if res.body().tunnel_commit().is_none() {
                *res.body_mut() = Body::empty();
            }
            return res;
        }
        if self.method == Asked::Head {
            // The server cannot know the length of a body that is gone. An answer whose `GET` the
            // server gives no length gets none here either: RFC 9110 8.6 allows none in a `1xx`
            // or a `204`, and a `304`'s only as its `200`'s, which this body's is not; and one
            // that says `Transfer-Encoding` is sent in chunks, with no length (RFC 9112 6.2).
            let status = res.status();
            let unsaid = status.is_informational()
                || matches!(status, StatusCode::NO_CONTENT | StatusCode::NOT_MODIFIED)
                || res.headers().contains_key(header::TRANSFER_ENCODING);
            if !unsaid && !res.headers().contains_key(header::CONTENT_LENGTH) {
                if let Some(length) = res.body().size_hint().exact() {
                    res.headers_mut().insert(header::CONTENT_LENGTH, HeaderValue::from(length));
                }
            }
            res.body_mut().empty_for_head();
        }
        res
    }
}

/// [`Router`]'s answer to a request.
pub struct RouterFuture {
    answering: Answering,
    fix: Option<Fix>,
}

impl RouterFuture {
    /// An answer made without the router.
    pub(crate) fn ready(answer: Response) -> RouterFuture {
        RouterFuture { answering: Box::pin(std::future::ready(answer)), fix: None }
    }
}

impl Future for RouterFuture {
    type Output = Result<Response, Infallible>;

    // Always, not left to the compiler: when it had two callers, the future of hyper's connection
    // and the one of Corten's own (`crate::h1`), the compiler kept it a function of its own, which
    // cost a request on hyper's connection 34 instructions it did not cost inlined
    // (docs/design.md#choice-own-http1).
    // Test builds still have both callers, through hyper's reference connection.
    #[inline(always)]
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let res = std::task::ready!(this.answering.as_mut().poll(cx));
        Poll::Ready(Ok(match this.fix.take() {
            Some(fix) => fix.apply(res),
            None => res,
        }))
    }
}

/// The error of [`Router`] as a tower service. It has no value: a router always answers. It is a
/// type of its own, not [`Infallible`], so that a [`crate::Server`] can tell a router from any
/// other tower service and serve it as Corten's own ([`crate::Serve`]).
///
/// Code written for a router whose error was `Infallible` meets it in three places, each
/// with a change of one line (`map_err` is `tower::ServiceExt`'s and `tower::ServiceBuilder`'s):
///
/// 1. A consumer that asks for `Error = Infallible` (another server, a tower utility) takes
///    `router.map_err(std::convert::Infallible::from)`.
/// 2. A tower layer of the app's own given to [`crate::App::layer`], whose service asks the
///    service inside it for `Error = Infallible`, is given the router with its error mapped:
///    `app.layer(ServiceBuilder::new().layer(Own).map_err(Infallible::from))`. Or the layer
///    is written for any inner error that has no value (`S::Error: Into<Infallible>`).
/// 3. A service around a router given to a [`crate::Server`]
///    (`server.serve_on(listeners, around(app.router()), stop)`) is no longer taken, as its
///    error is the router's: `around(app.router().map_err(Infallible::from))` is a tower
///    service as before. Its routes switch protocols ([`crate::upgrade::Upgrade`]), and at the
///    stop it has the server's grace: no longer deadline of a route, and no wait for the work
///    its handlers finish. Or the layer goes on the app ([`crate::App::layer`]) and the server
///    is given the app, which has both.
///
/// ```
/// use corten::{http::Request, App, RouterError, Routes, Server};
/// use std::convert::Infallible;
/// use tower::{ServiceBuilder, ServiceExt};
/// # #[derive(Clone)]
/// # struct Own;
/// # #[derive(Clone)]
/// # struct Owned<S>(S);
/// # impl<S> tower::Layer<S> for Own {
/// #     type Service = Owned<S>;
/// #     fn layer(&self, inner: S) -> Owned<S> { Owned(inner) }
/// # }
/// # impl<S: tower::Service<Request, Error = Infallible>> tower::Service<Request> for Owned<S> {
/// #     type Response = S::Response;
/// #     type Error = Infallible;
/// #     type Future = S::Future;
/// #     fn poll_ready(&mut self, cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Infallible>> { self.0.poll_ready(cx) }
/// #     fn call(&mut self, req: Request) -> S::Future { self.0.call(req) }
/// # }
///
/// // 1. A consumer that asks for `Infallible`.
/// fn infallible<S: tower::Service<Request, Error = Infallible>>(_: S) {}
/// infallible(App::new(Routes::new()).router().map_err(Infallible::from));
/// let _: fn(RouterError) -> Infallible = Infallible::from;
///
/// // 2. `Own`'s service asks the service inside it for `Error = Infallible`.
/// let _app = App::new(Routes::new()).layer(ServiceBuilder::new().layer(Own).map_err(Infallible::from));
///
/// // 3. A service around a router, given to a `Server` as a tower service.
/// let around = ServiceBuilder::new().layer(Own).service(App::new(Routes::new()).router().map_err(Infallible::from));
/// let listeners: Vec<tokio::net::TcpListener> = Vec::new();
/// let _serve = Server::default().serve_on(listeners, around, std::future::pending());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouterError {}

impl std::fmt::Display for RouterError {
    fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {}
    }
}

impl std::error::Error for RouterError {}

impl From<RouterError> for Infallible {
    fn from(never: RouterError) -> Infallible {
        match never {}
    }
}

/// [`Router`]'s answer as a tower service: [`RouterFuture`] with the router's own error type.
pub struct Routed(RouterFuture);

impl Future for Routed {
    type Output = Result<Response, RouterError>;

    #[inline(always)]
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let Ok(res) = std::task::ready!(Pin::new(&mut self.get_mut().0).poll(cx));
        Poll::Ready(Ok(res))
    }
}

impl tower_service::Service<Request> for Router {
    type Response = Response;
    type Error = RouterError;
    type Future = Routed;

    #[inline]
    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), RouterError>> {
        Poll::Ready(Ok(()))
    }

    #[inline]
    fn call(&mut self, req: Request) -> Routed {
        Routed(self.answer(req))
    }
}

/// The route an access line names for a request: the one that answers it as its own. An
/// enabled-only index of its own keeps the normal matcher and dispatch's call sites as they are.
pub(crate) struct Names {
    paths: matchit::Router<AccessName>,
    scopes: Arc<crate::app::Scopes>,
}

struct AccessName {
    /// As its routes write it (`/feeds/{name}.xml`), shared with the router's copy where that is it.
    route: Arc<str>,
    /// As the router holds it (`/feeds/{name}`), which an API's prefix is compared with.
    pattern: Arc<str>,
    written: Option<&'static str>,
    leaves: Leaves,
}

/// Which of the requests a route matches it leaves to another scope, whose `404` answers them.
pub(crate) enum Leaves {
    None,
    /// Those an API's prefix may take ([`crate::app::Scopes::foreign`]).
    ToApis,
    /// Those that may be read as another route's: it says `unchecked_origin`
    /// ([`crate::app::Scopes::yields`]). With how it is written, where text follows a parameter.
    ToOthers(Option<&'static str>),
}

impl Names {
    /// Not the route a segment without its written suffix matched, which dispatch answers with
    /// the app's `404`, nor one outside an API whose prefix holds the path, which the API answers
    /// as an unknown URL of its own. Each is the decision [`Dispatch::answer`] and the stages make.
    fn of(&self, path: &str) -> Option<Arc<str>> {
        let named = self.paths.at(path).ok()?.value;
        if named.written.is_some_and(|written| !crate::route::routes_path(written, path)) {
            return None;
        }
        let left = match named.leaves {
            Leaves::None => false,
            Leaves::ToApis => self.scopes.foreign(&named.pattern, path),
            Leaves::ToOthers(_) => self.scopes.yields(&named.pattern, path),
        };
        if left {
            return None;
        }
        Some(named.route.clone())
    }
}

struct Recording {
    inner: Router,
    names: Names,
}

impl Outer for Recording {
    fn call(&self, mut req: Request) -> Answering {
        if let Some(shared) = req.extensions_mut().remove::<crate::access::Shared>() {
            shared.set(self.names.of(req.uri().path()));
        }
        let answering = self.inner.answer(req);
        Box::pin(async move {
            let Ok(res) = answering.await;
            res
        })
    }

    fn kept(&self) -> Option<&Arc<Kept>> {
        self.inner.kept()
    }
}

/// Logging alone, without cloning a service or retaining a URI for each request.
struct AccessRouter {
    inner: Router,
    names: Option<Names>,
}

impl Outer for AccessRouter {
    fn call(&self, req: Request) -> Answering {
        crate::access::answer(
            req,
            self.names.is_none(),
            |req| self.names.as_ref()?.of(req.uri().path()),
            |req| self.inner.answer(req),
        )
    }

    fn kept(&self) -> Option<&Arc<Kept>> {
        self.inner.kept()
    }
}

/// A layer's service, called as the router is: by reference, cloned for each request.
trait Outer: Send + Sync + 'static {
    fn call(&self, req: Request) -> Answering;

    /// [`Router::kept`] of the router inside.
    fn kept(&self) -> Option<&Arc<Kept>>;
}

/// The app's layer around its router, with what the router inside kept: the layer's service
/// took that router, so it cannot be asked. In this order by `repr(C)`: a request reads the
/// service, which stays where it was before the second field, and a server reads that field
/// once as it starts.
#[repr(C)]
struct Around<T>(T, Option<Arc<Kept>>);

impl<T> Outer for Around<T>
where
    T: tower_service::Service<Request> + Clone + Send + Sync + 'static,
    T::Response: IntoResponse + 'static,
    T::Error: Into<Infallible> + 'static,
    T::Future: Send + 'static,
{
    fn call(&self, req: Request) -> Answering {
        let mut service = self.0.clone();
        Box::pin(async move {
            let ready: Result<(), Infallible> = std::future::poll_fn(|cx| service.poll_ready(cx)).await.map_err(Into::into);
            let Ok(()) = ready;
            let answered: Result<T::Response, Infallible> = service.call(req).await.map_err(Into::into);
            let Ok(res) = answered;
            res.into_response()
        })
    }

    fn kept(&self) -> Option<&Arc<Kept>> {
        self.1.as_ref()
    }
}

/// The route a request matched, as its routes write its path (`/items/{id}`), which the router
/// puts in the request's extensions before the stages: a middleware reads it with
/// `req.extensions().get::<MatchedPath>()`. An unknown URL has none, nor does a path under an
/// API's prefix that a route outside the API matched (the API answers it with a `404`). A
/// route's parameters ([`crate::Params`]) are read through it from the request's path as it was
/// when it was matched, whatever a middleware does to the request's URI after.
#[derive(Clone, Debug)]
pub struct MatchedPath {
    route: Arc<str>,
    /// Where each parameter is in [`MatchedPath::path`], in the order the route names them.
    params: Ranges,
    /// The path matched, kept (a count on the request's own bytes, not a copy).
    path: PathAndQuery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeadRoute {
    NotHead,
    Explicit,
    OfGet,
}

#[derive(Clone, Debug)]
enum Ranges {
    Few(u8, HeadRoute, [(u32, u32); 4]),
    Many(HeadRoute, Box<[(u32, u32)]>),
}

impl MatchedPath {
    /// The route's path as its routes write it, with its parameters' names (`/items/{id}`).
    pub fn as_str(&self) -> &str {
        &self.route
    }

    /// The request's path and query as they were when the router matched them.
    pub(crate) fn matched(&self) -> &PathAndQuery {
        &self.path
    }

    /// Use the dispatch decision as well as the method after middleware. An explicit HEAD
    /// or a rewritten HEAD must not read or replace the GET handler's answer.
    pub(crate) fn keeps_method(&self, head: bool) -> bool {
        let (Ranges::Few(_, dispatched, _) | Ranges::Many(dispatched, _)) = &self.params;
        *dispatched == if head { HeadRoute::OfGet } else { HeadRoute::NotHead }
    }

    /// Borrow two matched parameters only when neither needs percent decoding.
    #[inline]
    pub(crate) fn unescaped_pair(&self) -> Option<(&str, &str)> {
        let &[(a, b), (c, d)] = self.ranges() else { return None };
        let path = self.path.path();
        let (first, second) = (&path[a as usize..b as usize], &path[c as usize..d as usize]);
        (!first.as_bytes().contains(&b'%') && !second.as_bytes().contains(&b'%')).then_some((first, second))
    }

    // Always: `Reentry::answer` calls it too, and the router's own call, on every request, keeps
    // it inlined.
    #[inline(always)]
    fn new(route: &Arc<str>, uri: &Uri, params: &matchit::Params<'_, '_>, head: HeadRoute) -> Self {
        let path = uri.path();
        let base = path.as_ptr() as usize;
        let at = |value: &str| {
            let start = value.as_ptr() as usize - base;
            (start as u32, (start + value.len()) as u32)
        };
        let params = if params.len() <= 4 {
            let mut few = [(0, 0); 4];
            for (slot, (_, value)) in few.iter_mut().zip(params.iter()) {
                *slot = at(value);
            }
            Ranges::Few(params.len() as u8, head, few)
        } else {
            Ranges::Many(head, params.iter().map(|(_, value)| at(value)).collect())
        };
        // A URI with no path (`*`, an authority) matches no route, so it never has parameters.
        let path = uri.path_and_query().cloned().unwrap_or_else(|| PathAndQuery::from_static("/"));
        MatchedPath { route: route.clone(), params, path }
    }

    /// A route with no parameters matched by `uri`, for a test that calls a planned handler
    /// without the router.
    #[cfg(all(test, feature = "json"))]
    pub(crate) fn without_params(route: &str, uri: &Uri) -> Self {
        let path = uri.path_and_query().cloned().unwrap_or_else(|| PathAndQuery::from_static("/"));
        MatchedPath { route: Arc::from(route), params: Ranges::Few(0, HeadRoute::NotHead, [(0, 0); 4]), path }
    }

    /// This match with only the parameters of `prefix`, for a route written `written` that is
    /// `prefix` or whole segments under it, their parameters by the same names; `None` for another
    /// route. The first parameters are then the prefix's, in its order.
    pub(crate) fn under(&self, prefix: &str, written: &str) -> Option<MatchedPath> {
        if !crate::api::under(prefix.trim_end_matches('/'), written) {
            return None;
        }
        let len = prefix.matches('{').count();
        let params = match &self.params {
            Ranges::Few(_, head, few) => Ranges::Few(len as u8, *head, *few),
            Ranges::Many(head, _) => Ranges::Many(*head, self.ranges().get(..len)?.into()),
        };
        Some(MatchedPath { route: self.route.clone(), params, path: self.path.clone() })
    }

    fn ranges(&self) -> &[(u32, u32)] {
        match &self.params {
            Ranges::Few(len, _, few) => &few[..*len as usize],
            Ranges::Many(_, many) => many,
        }
    }

    /// The name of the route's `n`th parameter.
    fn name(&self, n: usize) -> &str {
        let mut names = self.route.split('{').skip(1).map(|rest| {
            let name = &rest[..rest.find('}').unwrap_or(rest.len())];
            name.trim_start_matches('*')
        });
        names.nth(n).unwrap_or("")
    }
}

/// Why a route's parameters could not be read: a value that is not its field's type (a `400`),
/// or a request no route matched, or read as another route's (a `500`, the app's fault).
pub(crate) enum PathError {
    Invalid(FormError),
    Unreadable(String),
}

/// The route's parameters in the path it matched as `T`, a tuple in the order the route names them
/// (as `#[derive(Route)]` writes it), each percent-decoded and read as its field's type.
pub(crate) fn path_params<T: DeserializeOwned>(matched: Option<&MatchedPath>) -> Result<T, PathError> {
    let Some(matched) = matched else {
        return Err(PathError::Unreadable(
            "the request reached a route with path parameters without the router matching it".into(),
        ));
    };
    let path = matched.path.path();
    let fault = Cell::new(None);
    match T::deserialize(Params { path, matched, fault: &fault }) {
        Ok(value) => Ok(value),
        Err(error) => match fault.take() {
            Some(fault) => Err(PathError::Unreadable(fault)),
            None if error.is_in_path() => Err(PathError::Invalid(error)),
            None => Err(PathError::Invalid(FormError::in_path(error.to_string()))),
        },
    }
}

/// [`path_params`]'s deserializer: the parameters as a sequence.
struct Params<'a> {
    path: &'a str,
    matched: &'a MatchedPath,
    /// Set for an error that is the app's, not the request's.
    fault: &'a Cell<Option<String>>,
}

impl<'de> Deserializer<'de> for Params<'_> {
    type Error = FormError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, FormError> {
        let len = self.matched.ranges().len();
        self.deserialize_tuple(len, visitor)
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, FormError> {
        let has = self.matched.ranges().len();
        if len != has {
            self.fault.set(Some(format!("the route {:?} has {has} parameters and {len} were read", self.matched.as_str())));
            return Err(de::Error::custom("wrong number of path parameters"));
        }
        visitor.visit_seq(Values { path: self.path, matched: self.matched, at: 0 })
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(self, _: &'static str, len: usize, visitor: V) -> Result<V::Value, FormError> {
        self.deserialize_tuple(len, visitor)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option
        unit unit_struct newtype_struct seq map struct enum identifier ignored_any
    }
}

struct Values<'a> {
    path: &'a str,
    matched: &'a MatchedPath,
    at: usize,
}

impl<'de> SeqAccess<'de> for Values<'_> {
    type Error = FormError;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, FormError> {
        let Some(&(start, end)) = self.matched.ranges().get(self.at) else { return Ok(None) };
        let at = self.at;
        self.at += 1;
        let raw = &self.path[start as usize..end as usize];
        // A value with no `%` decodes to itself, and it is already UTF-8: skip the decoder's walk
        // and its second UTF-8 check, as the query's fields do (`crate::form::de`).
        let text = if raw.contains('%') {
            percent_encoding::percent_decode_str(raw).decode_utf8().map_err(|_| {
                let name = self.matched.name(at);
                FormError::in_path(format!("Invalid UTF-8 in `{name}`")).about(name, "invalid UTF-8")
            })?
        } else {
            std::borrow::Cow::Borrowed(raw)
        };
        let ty = std::any::type_name::<T::Value>();
        crate::form::de::path_value(seed, &text)
            .map(Some)
            .map_err(|error| crate::form::de::not_in_path(self.matched.name(at), &text, ty, error))
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.matched.ranges().len() - self.at)
    }
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod tests {
    use super::*;
    use crate::{App, Corten, HtmlResult, Params, Req};

    #[crate::routes]
    mod pages {
        #[route("/small/{id}", get = small_page)]
        pub struct SmallPage<'a> {
            pub id: &'a str,
        }
    }

    async fn small_page(req: Req, Params(at): Params<pages::SmallPage<'_>>) -> HtmlResult {
        req.page(crate::html! {
            <html>
                <head>
                    <title>"Small page"</title>
                    <Corten />
                </head>
                <body>
                    <main><p>{at.id}</p></main>
                </body>
            </html>
        })
    }

    #[cfg(feature = "json")]
    #[tokio::test]
    async fn planned_json_checks_the_method_even_after_the_get_slot_was_picked() {
        #[derive(crate::Route)]
        #[route("/api")]
        struct Api;
        #[derive(crate::Route)]
        #[route("/api/item")]
        struct Item;
        let router = App::new(crate::Routes::new())
            .dev(false)
            .api::<Api>(|api| api.route::<Item>(crate::route::get(|| async { crate::Json(7_i64) })))
            .build_router(true);
        let Inner::Routes(dispatch) = &router.inner else { panic!("expected the native router") };
        let entry = &dispatch.routes[*dispatch.paths.at("/api/item").unwrap().value];
        let get = entry.pick(&Method::GET, dispatch);
        let stages = entry.stages.as_ref().unwrap();
        assert!(entry.plans && get.plans(&http::Request::new(Body::empty())));
        for (method, planned) in [(Method::GET, true), (Method::POST, false)] {
            let req =
                http::Request::builder().method(method).uri("/api/item").header("host", "localhost").body(Body::empty()).unwrap();
            // As the router answers, with the `GET` slot whatever the method: the plan first, then
            // the stages.
            let answer = match stages.planned(&req, get) {
                Ok((answer, offer)) => {
                    answer(req, MatchedPath::without_params("/api/item", &"/api/item".parse().unwrap()), offer).await
                }
                Err((route, offered)) => stages.clone().run_offered(req, route, offered).await,
            };
            assert_eq!(answer.body().read_fields().is_some(), planned);
        }
        // The router's own answer, still pending: a planned one holds no count on the stages
        // (every core's requests would write one otherwise, `App::per_core`), where the stages'
        // future for the `POST` holds one.
        let counted = Arc::strong_count(stages);
        for (method, planned) in [(Method::GET, true), (Method::POST, false)] {
            let req =
                http::Request::builder().method(method).uri("/api/item").header("host", "localhost").body(Body::empty()).unwrap();
            let answering = router.answer(req);
            assert_eq!(Arc::strong_count(stages), counted + usize::from(!planned), "planned: {planned}");
            let Ok(answer) = answering.await;
            assert_eq!(Arc::strong_count(stages), counted);
            assert_eq!(answer.body().read_fields().is_some(), planned);
        }
    }

    /// The box a planned read and a planned write answer from, which the router allocates for
    /// every such request: the request is held in it once.
    #[cfg(all(feature = "json", target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn planned_answer_future_sizes() {
        #[derive(crate::Route)]
        #[route("/api")]
        struct Api;
        #[derive(crate::Route)]
        #[route("/api/item")]
        struct Item;
        let router = App::new(crate::Routes::new())
            .dev(false)
            .api::<Api>(|api| {
                api.route::<Item>(crate::route::get(|| async { crate::Json(7_i64) }).post(|body: String| async move { body }))
            })
            .build_router(true);
        let Inner::Routes(dispatch) = &router.inner else { panic!("expected the native router") };
        let entry = &dispatch.routes[*dispatch.paths.at("/api/item").unwrap().value];
        let stages = entry.stages.as_ref().unwrap();
        let mut sizes = [0; 2];
        for (size, method) in sizes.iter_mut().zip([Method::GET, Method::POST]) {
            let req = http::Request::builder().method(method.clone()).uri("/api/item").header("host", "localhost");
            let req = if method == Method::POST { req.header("content-length", "2") } else { req };
            let req = req.body(Body::from("20")).unwrap();
            let route = entry.pick(&method, dispatch);
            let Ok((answer, offer)) = stages.planned(&req, route) else { panic!("{method} was not planned") };
            let answering = answer(req, MatchedPath::without_params("/api/item", &"/api/item".parse().unwrap()), offer);
            *size = std::mem::size_of_val(answering.as_ref().get_ref());
        }
        const REQUEST: usize = std::mem::size_of::<http::Request<Body>>();
        eprintln!("planned answer futures: read {} bytes, write {} bytes; request: {REQUEST} bytes", sizes[0], sizes[1]);
        // Measured on x86_64-unknown-linux-gnu with rustc 1.100.1 and http 1.6.0, all features,
        // in debug and release builds: 1,176 bytes for the read and 1,784 for the write, with a
        // request of 192 bytes (1,736 and 2,344 while the plan's call took the request by value,
        // which held it again beside this box's slot and the one the stages read it from). Each
        // is held within a request's size, above and below, as `staged_page_future_sizes` holds
        // its own: one that grew by a request or more holds the request again, and one that shrank
        // that far, or another rustc that moved the layout, needs both profiles measured again and
        // the figures moved with them.
        const MEASURED: [usize; 2] = [1176, 1784];
        for ((name, size), measured) in ["read", "write"].into_iter().zip(sizes).zip(MEASURED) {
            assert!(
                size < measured + REQUEST && size + REQUEST > measured,
                "planned {name} answer future: {size} bytes, a request ({REQUEST} bytes) or more from the {measured} \
                 measured. See this test's comment before moving a measurement"
            );
        }
    }

    /// A per-core worker's copy answers a planned read as the app's router does, from its own
    /// copy of the plan's fields and the route's path, so no core writes a count another does.
    #[cfg(feature = "json")]
    #[tokio::test]
    async fn a_worker_s_copy_answers_a_planned_read_with_fields_of_its_own() {
        #[derive(crate::Route)]
        #[route("/api")]
        struct Api;
        #[derive(crate::Route)]
        #[route("/api/item")]
        struct Item;
        #[derive(crate::Route)]
        #[route("/api/other")]
        struct Other;
        let router = App::new(crate::Routes::new())
            .dev(false)
            .api::<Api>(|api| {
                api.route::<Item>(crate::route::get(|| async { crate::Json(7_i64) }))
                    .route::<Other>(crate::route::get(|| async { crate::Json(8_i64) }))
            })
            .build_router(true);
        let workers = [router.for_worker(), router.for_worker()];
        let get = |uri| http::Request::builder().uri(uri).header("host", "localhost").body(Body::empty()).unwrap();
        let Ok(app) = router.answer(get("/api/item")).await;
        let fields = app.body().read_fields().expect("planned");
        let mut seen = vec![fields.bytes().as_ptr()];
        for worker in &workers {
            let Ok(answer) = worker.answer(get("/api/item")).await;
            let own = answer.body().read_fields().expect("still planned");
            assert_eq!(own.bytes(), fields.bytes());
            assert!(!seen.contains(&own.bytes().as_ptr()), "each copy has fields of its own");
            seen.push(own.bytes().as_ptr());
            // The scope's other route reads the same plan: one copy of it for the worker.
            let Ok(other) = worker.answer(get("/api/other")).await;
            assert_eq!(other.body().read_fields().expect("planned").bytes().as_ptr(), own.bytes().as_ptr(), "one copy a scope");
            let (Inner::Routes(theirs), Inner::Routes(ours)) = (&router.inner, &worker.inner) else { panic!("native routers") };
            for (theirs, ours) in theirs.routes.iter().zip(&ours.routes) {
                assert!(!Arc::ptr_eq(&theirs.path, &ours.path));
                assert_eq!(theirs.path, ours.path);
            }
        }
    }

    #[test]
    fn staged_page_future_sizes() {
        // Heap payloads of the real stage and typed handler boxes, with no app middleware or
        // layout reads. What made the stage future large was the request held again in each
        // stage, so each future is held within the size of one request, above and below, of
        // what its build profile measured.
        //
        // Measured on x86_64-unknown-linux-gnu with rustc 1.100.1 and http 1.6.0, with all
        // features, default features and none: 2,656 bytes for the stage future in a debug
        // build and 1,992 in a release one, 664 for the handler's in each, with a request
        // of 192 bytes. The stage future holds the request's page snapshot
        // (`page::RequestPage`: its mode and credentials, and in a debug build room for an
        // `Option<FormCheck>`, which this GET leaves empty), read once before dispatch.
        //
        // The sizes are the compiler's layout, so the test can fail in three ways:
        // - a future grew by a request or more after a change to the stages or the handler:
        //   something that size is held again across the stages after it. Run this test in
        //   both profiles and remeasure the staged catalog request before moving a
        //   measurement: the fixture guards Corten's overhead, not every app's;
        // - a future shrank by a request or more. That leaves room for a second copy before
        //   the test fails, so measure both profiles and lower the measurements. (Nearer than
        //   that, one copy can still pass until the measurement is lowered.)
        // - another toolchain moved the layout that far with no such change. Measure both
        //   profiles again and move the measurements and the versions above with them.
        const REQUEST: usize = std::mem::size_of::<http::Request<Body>>();
        // The stage future and the handler future, in bytes.
        const MEASURED: (usize, usize) = if cfg!(debug_assertions) { (2656, 664) } else { (1992, 664) };
        let profile = if cfg!(debug_assertions) { "debug" } else { "release" };

        let router = App::new(pages::router()).router();
        let Inner::Routes(dispatch) = &router.inner else { panic!("expected a router with no outer layer") };
        let matched = dispatch.paths.at("/small/one").unwrap();
        let entry = &dispatch.routes[*matched.value];
        let route = entry.pick(&Method::GET, dispatch);
        let request = || http::Request::builder().uri("/small/one").body(Body::empty()).unwrap();
        let stage = entry.stages.as_ref().unwrap().clone().run(request(), route);
        let handler = route.call(request());

        let stage_size = std::mem::size_of_val(stage.as_ref().get_ref());
        let handler_size = std::mem::size_of_val(handler.as_ref().get_ref());
        eprintln!("stage future: {stage_size} bytes; handler future: {handler_size} bytes; request: {REQUEST} bytes");
        for (name, size, measured) in [("stage", stage_size, MEASURED.0), ("handler", handler_size, MEASURED.1)] {
            assert!(
                size < measured + REQUEST,
                "{name} future: {size} bytes in a {profile} build, a request ({REQUEST} bytes) or more over the \
                 {measured} measured: something that size is held again across the stages, or another rustc \
                 moved the layout. See this test's comment before moving a measurement"
            );
            assert!(
                size + REQUEST > measured,
                "{name} future: {size} bytes in a {profile} build, a request ({REQUEST} bytes) or more under the \
                 {measured} measured: measure both profiles and lower the measurements, as this test's comment says"
            );
        }
    }

    #[crate::routes(area = Room)]
    mod room {
        #[route("/room")]
        pub struct Room;

        #[route("/room/one", get = one)]
        pub struct One;
    }

    async fn one() -> &'static str {
        "one"
    }

    /// Holds `N` bytes while the rest of the request runs.
    struct Holds<const N: usize>;

    impl<const N: usize> crate::Middleware for Holds<N> {
        async fn call(&self, req: http::Request<Body>, next: impl crate::Next) -> crate::response::Response {
            let held = [1u8; N];
            let res = next.run(req).await;
            std::hint::black_box(&held);
            res
        }
    }

    /// The size of the stage future of a route in an area of `app`.
    fn stage_size<M: crate::Middleware>(app: App<M>) -> usize {
        let router = app.router();
        let Inner::Routes(dispatch) = &router.inner else { panic!("expected a router with no outer layer") };
        let entry = &dispatch.routes[*dispatch.paths.at("/room/one").unwrap().value];
        let request = http::Request::builder().uri("/room/one").body(Body::empty()).unwrap();
        let stage = entry.stages.as_ref().unwrap().clone().run(request, entry.pick(&Method::GET, dispatch));
        std::mem::size_of_val(stage.as_ref().get_ref())
    }

    /// An area's first middleware runs in the stages' own future where the app has none: what it
    /// holds across the rest makes that future larger, and no box is made for it. One after it,
    /// and an area's in an app with its own, are in a box, so the stages stay as they were.
    #[test]
    fn an_areas_first_middleware_is_in_the_stages_future() {
        const HELD: usize = 16 << 10;
        let app = || App::new(pages::router());
        let small = stage_size(app().area(|on| room::area(on).middleware(Holds::<1>)));
        let first = stage_size(app().area(|on| room::area(on).middleware(Holds::<HELD>)));
        let second = stage_size(app().area(|on| room::area(on).middleware(Holds::<1>).middleware(Holds::<HELD>)));
        let under = stage_size(app().area(|on| room::area(on).middleware(Holds::<HELD>)).middleware(Holds::<1>));
        assert!(first > small + HELD / 2, "the first: {first} bytes, and {small} for one that holds a byte");
        assert!(second < small + HELD / 2, "one after it: {second} bytes");
        assert!(under < small + HELD / 2, "an area's in an app with its own: {under} bytes");
    }

    #[test]
    fn a_scope_s_layout() {
        // A scope keeps what its lines say of an answer's tag (`beside_a_tag`, the Choice at
        // docs/design.md#choice-fixed-stages) in a byte of room it had, in the word that holds
        // `own`, which the last stage reads for every request before it reaches the tag. So a
        // scope is as large as it was before it kept that, and a request that reads the byte
        // reads no cache line it did not read. What they say of buffered coding (`beside_coding`,
        // read by compression for an answer given its scope's lines in one pass) is a byte in the
        // same word, for the same reason.
        //
        // Measured in release on x86_64-unknown-linux-gnu with rustc 1.100.1: with all features,
        // 256 bytes, `own` at 248, `beside_a_tag` at 249 and `beside_coding` at 250. With default
        // features, 248 bytes, `own` at 240 and `beside_a_tag` at 241; without `compress` there
        // is no `beside_coding`, and without `types` the API's `Mount` keeps no OpenAPI document.
        // The scope holds no `http::HeaderMap` now (its lines are a boxed slice), so http 1.6's
        // smaller map no longer changes its size.
        //
        // The layout is the compiler's, so the test can fail in two ways:
        // - a scope grew, or either byte left `own`'s word, after a change to `Scope`: that makes
        //   the Choice's Revisit when true. Count `text-browser`, `page-browser` and the staged
        //   cases with `bench/request-cost` again and decide there whether a scope still keeps
        //   the bytes; a scope that only shrank needs the measurement lowered and nothing else;
        // - another toolchain moved the layout with no such change. Measure both profiles again
        //   and move the measurement and the version above with it.
        const MEASURED: usize = if cfg!(feature = "types") { 256 } else { 248 };
        let size = std::mem::size_of::<crate::app::Scope>();
        let (own, beside_a_tag) = crate::app::Scope::OWN_AND_BESIDE_A_TAG;
        eprintln!("scope: {size} bytes; own at {own}; beside_a_tag at {beside_a_tag}");
        assert_eq!(
            size, MEASURED,
            "a scope is {size} bytes, not the {MEASURED} measured: see this test's comment before moving the measurement"
        );
        assert_eq!(
            own / 8,
            beside_a_tag / 8,
            "`beside_a_tag` at {beside_a_tag} is not in the word of `own` at {own}: see this test's comment"
        );
        #[cfg(feature = "compress-rust")]
        {
            let beside_coding = crate::app::Scope::BESIDE_CODING;
            eprintln!("beside_coding at {beside_coding}");
            assert_eq!(
                own / 8,
                beside_coding / 8,
                "`beside_coding` at {beside_coding} is not in the word of `own` at {own}: see this test's comment"
            );
        }
    }
}
