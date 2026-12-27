//! The hyper side of the HTTP/1.1 differential tests, never linked into the server.
use super::*;
use crate::{body::Body, signal::ServerStop, watch::Answered};
use bytes::Bytes;
use http_body::Body as HttpBody;
use std::{pin::Pin, task::Poll};

/// hyper's read buffer unless set (`DEFAULT_MAX_BUFFER_SIZE`), which also ends a head: a larger
/// [`App::max_request_head`] raises it to match.
const HYPER_BUFFER: usize = 8192 + 4096 * 100;

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn<W, Raw, F, Io, E, D, S>(
    wrap: Arc<W>,
    io: Raw,
    connection: Connection<S>,
    OwnHttp1 { head, closes: emptied, .. }: OwnHttp1,
    tunnels: bool,
    watch: Option<Arc<crate::watch::Watch>>,
    bound: Option<Arc<Bound>>,
    permit: Option<tokio::sync::OwnedSemaphorePermit>,
    alive: tokio::sync::mpsc::Sender<()>,
    mut stop: tokio::sync::watch::Receiver<Option<Closing>>,
) where
    Raw: Send + 'static,
    W: Fn(Raw) -> F + Send + Sync + 'static,
    F: Future<Output = Result<(Io, D), E>> + Send + 'static,
    Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
    S: TransportService,
{
    let mut http = hyper::server::conn::http1::Builder::new();
    http.max_header_size(head);
    if head > HYPER_BUFFER {
        http.max_buf_size(head);
    }
    tokio::spawn(async move {
        // `permit` is held by the task until the step is done, then by the IO (`Watched`).
        // The step, until it is done, the clock expires the connection or shutdown begins.
        let (io, data) = {
            let mut step = std::pin::pin!(wrap(io));
            let mut stopping = std::pin::pin!(stop.wait_for(Option::is_some));
            let stepped = std::future::poll_fn(|cx| {
                if let std::task::Poll::Ready(done) = crate::watch::bounded(watch.as_deref(), step.as_mut(), cx) {
                    return std::task::Poll::Ready(done);
                }
                stopping.as_mut().poll(cx).map(|_| None)
            });
            match stepped.await {
                Some(Ok(io)) => io,
                _ => return,
            }
        };
        // Clone the service and connection state at dispatch; the answer takes this clone's
        // watch and deadline instead of cloning them again.
        // The server's stop for work a request hands the socket to, as the own connection's task
        // gives its own (`OwnConnection::serve`).
        let handoff = stop.clone();
        let service = hyper::service::service_fn(move |mut req: hyper::Request<hyper::body::Incoming>| {
            let connection = connection.clone();
            let stop = if emptied { ServerStop::Begun } else { ServerStop::Watched(handoff.clone()) };
            data.insert(req.extensions_mut());
            async move { connection.hyper_answer(req, tunnels, stop).await }
        });
        let io = hyper_util::rt::TokioIo::new(crate::watch::Watched { io, watch, _open: permit });
        // With the timer its requests' deadlines wait on, kept from one to the next.
        let mut conn = std::pin::pin!(crate::deadline::Keeps::new(http.serve_connection(io, service).with_upgrades()));
        #[cfg(test)]
        HYPER_CONNECTIONS.set(HYPER_CONNECTIONS.get() + 1);
        let stopped = {
            let stopping = std::pin::pin!(stop.wait_for(Option::is_some));
            until_stopped(conn.as_mut(), stopping).await
        };
        let Err(closing) = stopped else { return };
        conn.as_mut().conn().graceful_shutdown();
        // The server gone without a shutdown: close now.
        let Some(closing) = closing else {
            let _ = tokio::time::timeout_at(tokio::time::Instant::now(), conn.as_mut()).await;
            return;
        };
        let until = |settled| closing.until(bound.as_deref(), settled);
        let mut by = until(false);
        // A client that stops reading, or a long download, would otherwise hold shutdown up.
        while tokio::time::timeout_at(by, conn.as_mut()).await.is_err() {
            // A request that arrived since (its head was still coming when shutdown began), or
            // whose deadline is known now or still is not, may give it longer.
            match until(true) {
                later if later > by => by = later,
                _ => {
                    let _ = alive.send(()).await;
                    break;
                }
            }
        }
    });
}

std::thread_local! {
    pub(crate) static HYPER_CONNECTIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pin_project_lite::pin_project! {
    /// Gives hyper its final response and starts a checked switch.
    pub(crate) struct ReferenceAnswer<F> {
        #[pin]
        inner: F,
        watch: Option<(Arc<crate::watch::Watch>, u64)>,
        connect: bool,
        offer: Option<crate::upgrade::oracle::HyperOffer>,
        version: http::Version,
        stop: Option<ServerStop>,
    }
}

impl<F> Future for ReferenceAnswer<F>
where
    F: Future<Output = Result<crate::response::Response, std::convert::Infallible>>,
{
    type Output = Result<http::Response<Answered>, std::convert::Infallible>;

    fn poll(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<Self::Output> {
        let this = self.project();
        let mut res = match std::task::ready!(this.inner.poll(cx)) {
            Ok(res) => res,
            Err(never) => match never {},
        };
        // hyper writes an answer marked HTTP/2 as HTTP/1.1 and panics at any version but these
        // three, so either connection is given one of them.
        let version = res.version();
        if !matches!(version, http::Version::HTTP_10 | http::Version::HTTP_11 | http::Version::HTTP_2) {
            *res.version_mut() = crate::watch::said_as_http11(version);
        }
        let status = res.status();
        let mut stop = || this.stop.take().expect("one final answer");
        let switched = if *this.connect {
            crate::upgrade::oracle::finish_hyper_connect(this.offer.as_ref(), *this.version, &mut res, stop())
        } else if status == http::StatusCode::SWITCHING_PROTOCOLS {
            crate::upgrade::oracle::finish_hyper(this.offer.as_ref(), &mut res, stop(), |body| {
                *body = crate::body::Body::empty()
            });
            res.status() == status
        } else {
            false
        };
        let watch = this.watch.take().filter(|_| !switched);
        std::task::Poll::Ready(Ok(res.map(|body| crate::watch::Answered { body, watch })))
    }
}

impl<S: TransportService> Connection<S> {
    pub(super) fn hyper_answer(
        mut self,
        req: hyper::Request<hyper::body::Incoming>,
        tunnels: bool,
        stop: ServerStop,
    ) -> ReferenceAnswer<crate::client::WithPeer<S::Reference>> {
        // Marks a read of the body that waits for the client, for the deadline (#1061).
        let mut req = req.map(arriving);
        // An HTTP/1.1 message with no `Host` line, which only its reader knows of a request.
        crate::security::mark_unnamed(&mut req);
        // After the request is mapped: taken before, it cost every request a copy of the request
        // (callgrind, about 30 instructions).
        let offer = crate::upgrade::oracle::HyperOffer::for_request(&mut req, tunnels);
        let version = req.version();
        let watch = self.watch.map(|watch| {
            let head = watch.busy();
            (watch, head)
        });
        let connect = req.method() == http::Method::CONNECT;
        if connect {
            req.extensions_mut().insert(crate::access::WireConnect);
        }
        if let Some(bound) = &self.bound {
            bound.arrived();
        }
        let call = self.service.reference(req);
        let inner = crate::client::WithPeer::new(self.peer, self.bound, call);
        ReferenceAnswer { inner, watch, connect, offer, version, stop: Some(stop) }
    }
}

/// A request body that had ended when its request came, which is the body of every request sent
/// without one: it says what hyper's own says of such a body (it is at its end, it is no bytes
/// long, and a read of it gives nothing), and no read of it waits for the client or fails. It holds
/// nothing, so the box a [`Body`] keeps it in allocates nothing.
struct Ended;

impl HttpBody for Ended {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        Poll::Ready(None)
    }

    fn is_end_stream(&self) -> bool {
        true
    }

    fn size_hint(&self) -> http_body::SizeHint {
        http_body::SizeHint::with_exact(0)
    }
}

/// The body of a request from the connection ([`crate::serve`]), as the router takes it: read as
/// it arrives ([`crate::extract::Arriving`]), unless hyper says it has ended already, as it does of a request with
/// no length or a length of zero. That body has nothing to read and nothing to wait for, so the
/// stream is not kept or boxed for it ([`Ended`]). A chunked body's end is in the body, so it has
/// not ended here, whatever it holds.
///
/// What hyper hands on as ended was read for HTTP/1 alone, the one protocol Corten serves: there
/// such a body has no channel to the connection behind it, so dropping it here releases nothing.
/// An HTTP/2 stream's body would come through here without a compile error, and what hyper holds
/// for one that ended with its headers is to be read before it does
/// (`docs/design.md#choice-deadline-body`).
// With two callers, the out-of-line call in the connection service cost 12 instructions per request.
#[inline]
fn arriving(body: hyper::body::Incoming) -> Body {
    if body.is_end_stream() {
        Body::new(Ended)
    } else {
        Body::new(crate::extract::Arriving(body))
    }
}
