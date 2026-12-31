//! One handler as the service a [`Server`](crate::Server) serves.

use std::{
    convert::Infallible,
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};

use crate::http::{IntoResponse, Request, Response};

/// A handler as a tower service, which a [`Server`](crate::Server) serves with no router and no
/// [`App`](crate::App). It takes the whole request and answers anything a response is made of.
///
/// ```no_run
/// use corten::{http::Request, Server};
///
/// async fn hello(req: Request) -> String {
///     format!("hello from {}", req.uri().path())
/// }
///
/// # async fn example() -> std::io::Result<()> {
/// Server::default().serve_on(corten::listeners(3000).await?, corten::service(hello), corten::shutdown_signal()).await
/// # }
/// ```
///
/// It is always ready, each connection has a clone of it, and nothing is added to its answer: no
/// host check, no check on a write another site's page sends, no security headers, no bound on the
/// request's body or on its time. A panic drops the connection.
/// [`Floor::around`](crate::stage::Floor::around) puts the first three and a panic's `500` around
/// it. Routes, readers and the rest of the defaults with no app are
/// [`Router::of`](crate::Router::of)'s.
pub fn service<H, F>(handler: H) -> ServiceFn<H>
where
    H: Fn(Request) -> F + Clone + Send + 'static,
    F: Future<Output: IntoResponse> + Send + 'static,
{
    ServiceFn(handler)
}

/// What [`service`] makes of a handler.
#[derive(Clone, Copy, Debug)]
pub struct ServiceFn<H>(H);

impl<H, F> tower_service::Service<Request> for ServiceFn<H>
where
    H: Fn(Request) -> F,
    F: Future<Output: IntoResponse>,
{
    type Response = Response;
    type Error = Infallible;
    type Future = ServiceFuture<F>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: Request) -> ServiceFuture<F> {
        ServiceFuture { answering: (self.0)(req) }
    }
}

pin_project_lite::pin_project! {
    /// A [`ServiceFn`]'s answer to one request.
    pub struct ServiceFuture<F> {
        #[pin]
        answering: F,
    }
}

impl<F: Future<Output: IntoResponse>> Future for ServiceFuture<F> {
    type Output = Result<Response, Infallible>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        self.project().answering.poll(cx).map(|answer| Ok(answer.into_response()))
    }
}
