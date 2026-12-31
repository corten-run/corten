//! [`Floor`]: what every route keeps, around a service that has no router.

use std::{
    future::Future,
    net::IpAddr,
    panic::{catch_unwind, AssertUnwindSafe},
    pin::Pin,
    sync::Arc,
    task::{ready, Context, Poll},
};

use http::{header, Method, StatusCode};

use crate::{
    form::KeyWatch,
    http::{IntoResponse, Request, Response},
    security::Policy,
};

/// What every route of Corten's keeps, for a service served with no router: a handler
/// ([`corten::service`](crate::service)) or any other tower service that takes Corten's
/// [`Request`]. A route of an [`App`](crate::App) or of
/// [`Router::of`](crate::Router::of) has it already.
///
/// ```no_run
/// use corten::{http::Request, security::Policy, stage::Floor, Server};
///
/// async fn hook(req: Request) -> String {
///     format!("took a {}", req.method())
/// }
///
/// # async fn example() -> std::io::Result<()> {
/// let floor = Floor::of(Policy::new().host("hooks.example"));
/// Server::default()
///     .serve_on(corten::listeners(3000).await?, floor.around(corten::service(hook)), corten::shutdown_signal())
///     .await
/// # }
/// ```
///
/// Before the service is asked:
///
/// 1. The host check ([`Policy::host`]): `421` for a name the policy does not list, `400` for a
///    request HTTP does not allow.
/// 2. The same-origin check on a write ([`Policy::same_origin`]): `403` for one another site's page
///    sent.
///
/// And of its answer:
///
/// 1. A panic is logged and answered `500`.
/// 2. Every answer has `X-Content-Type-Options: nosniff` and `Content-Security-Policy: sandbox`, and
///    `Strict-Transport-Security` under [`Policy::hsts`].
/// 3. One that sets a cookie, is a [`NoStore`](crate::NoStore) one, or had a form's new
///    [`SubmitKey`](crate::SubmitKey) drawn while the service made it, is `private`, with a CDN's own
///    caching headers taken off, and the last with no `ETag`. A key drawn in a task the service
///    spawned, or as the body is read, is not seen.
///
/// These are the answers of a route that says `unstaged`, line for line, with the check on a write
/// that such a route never needs. The rest of what an app's stages do is the service's: it bounds
/// neither a request's body nor its time, and an answer that names no `Cache-Control` goes out with
/// none. `sandbox` stops the scripts of a document it answers; a program that draws pages has an
/// [`App`](crate::App).
///
/// It reads nothing from the environment: [`Policy::from_env`] reads `HOSTS` and `PROXIES`.
#[derive(Clone)]
pub struct Floor(Arc<Policy>);

impl Floor {
    /// The floor `policy` gives: which hosts are answered to, which other sites may write, which
    /// proxies are trusted, and whether the program is served over HTTPS only. The rest of a policy
    /// is for pages, and is not read.
    pub fn of(policy: Policy) -> Self {
        Floor(Arc::new(policy))
    }

    /// `service` with the floor around it: a tower service, for a [`Server`](crate::Server) or a
    /// server of the program's own.
    pub fn around<S>(&self, service: S) -> Floored<S> {
        Floored { floor: self.clone(), service }
    }

    /// The answer of the two checks to a request that goes no further, or `None` for one that may:
    /// what [`Floor::around`] asks first, for a program that chooses for each request what else it
    /// does. It has none of the floor's headers.
    pub fn refusal(&self, req: &Request) -> Option<Response> {
        let mut refused = self.0.refusal(req)?;
        refused.headers_mut().insert(header::CACHE_CONTROL, crate::cache::PRIVATE);
        Some(refused)
    }

    /// The IP address of who sent `req`, as [`ClientIp`](crate::ClientIp) finds it: the
    /// connection's peer, or the client a proxy the policy names ([`Policy::proxy`]) speaks for.
    /// `None` when it cannot be known. An answer that depends on it is not marked `private` for it:
    /// that is the service's to say.
    ///
    /// Call it in the future the service answers with (an `async fn`'s body), before or after an await:
    /// the connection's peer is known there alone, not in the call that makes the future or in a task
    /// spawned from it, which find `None`.
    pub fn client_ip(&self, req: &Request) -> Option<IpAddr> {
        crate::client::address_of(req, self.0.proxies())
    }

    /// `res` with the lines the floor gives every answer. `whole` is false for the answer to a `HEAD`.
    fn lines(&self, res: Response, whole: bool) -> Response {
        if self.0.sends_hsts() {
            crate::route::unstaged_headers::<true>(res, whole)
        } else {
            crate::route::unstaged_headers::<false>(res, whole)
        }
    }
}

/// A service with the [`Floor`] around it ([`Floor::around`]).
#[derive(Clone)]
pub struct Floored<S> {
    floor: Floor,
    service: S,
}

impl<S> tower_service::Service<Request> for Floored<S>
where
    S: tower_service::Service<Request, Response: IntoResponse>,
{
    type Response = Response;
    type Error = S::Error;
    type Future = FlooredFuture<S::Future>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), S::Error>> {
        self.service.poll_ready(cx)
    }

    fn call(&mut self, req: Request) -> Self::Future {
        let (floor, whole) = (self.floor.clone(), *req.method() != Method::HEAD);
        let mut watch = KeyWatch::default();
        let answering = match floor.refusal(&req) {
            Some(refused) => Answering::Refused { answer: Some(refused) },
            // The call too: what a service does before its first await is its own.
            None => match catch_unwind(AssertUnwindSafe(|| watch.during(|| self.service.call(req)))) {
                Ok(service) => Answering::Service { service },
                Err(panic) => Answering::Refused { answer: Some(panicked(&*panic)) },
            },
        };
        FlooredFuture { floor, whole, watch, answering }
    }
}

pin_project_lite::pin_project! {
    /// A [`Floored`] service's answer to one request.
    pub struct FlooredFuture<F> {
        floor: Floor,
        whole: bool,
        // A service's answer has any type, so each is watched for a submit key, as an `unstaged`
        // route's is whose type may be shared (`crate::route::Watched`).
        watch: KeyWatch,
        #[pin]
        answering: Answering<F>,
    }
}

pin_project_lite::pin_project! {
    #[project = AnsweringNow]
    enum Answering<F> {
        Refused { answer: Option<Response> },
        Service { #[pin] service: F },
    }
}

impl<F, R, E> Future for FlooredFuture<F>
where
    F: Future<Output = Result<R, E>>,
    R: IntoResponse,
{
    type Output = Result<Response, E>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.project();
        let answer = match this.answering.project() {
            AnsweringNow::Refused { answer } => answer.take().expect("a future is not polled after its answer"),
            AnsweringNow::Service { service } => {
                let watch = &mut *this.watch;
                let polled =
                    catch_unwind(AssertUnwindSafe(|| watch.during(|| service.poll(cx).map_ok(IntoResponse::into_response))));
                match polled {
                    Ok(polled) => {
                        let mut answer = ready!(polled)?;
                        if this.watch.drew() {
                            crate::route::drew_key(&mut answer);
                        }
                        answer
                    }
                    Err(panic) => panicked(&*panic),
                }
            }
        };
        Poll::Ready(Ok(this.floor.lines(answer, *this.whole)))
    }
}

/// The answer in the place of a service's that panicked, logged.
#[cold]
fn panicked(panic: &(dyn std::any::Any + Send)) -> Response {
    tracing::error!("corten: a service on the floor panicked: {}", crate::task::panic_message(panic));
    crate::cache::unshared((StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response())
}
