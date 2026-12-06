//! The reference transport for the differential tests. Not built into the library.
use super::*;

pub(super) async fn serve<I, D>(io: I, connection: Connection<D>, task: OwnConnection)
where
    I: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    D: ConnectionData,
{
    let OwnConnection { head, watch, bound, permit, alive, mut stop, .. } = task;
    let mut http = hyper::server::conn::http1::Builder::new();
    http.max_header_size(head);
    if head > 8192 + 4096 * 100 {
        http.max_buf_size(head);
    }
    let service = hyper::service::service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
        let mut connection = connection.clone();
        async move {
            use http_body::Body as _;
            let mut req = req.map(|body| {
                if body.is_end_stream() {
                    crate::body::Body::new(http_body_util::Empty::<bytes::Bytes>::new())
                } else {
                    crate::body::Body::new(crate::extract::Arriving(body))
                }
            });
            let offer = crate::upgrade::oracle::HyperOffer::for_request(&mut req);
            let mut res = tower_service::Service::call(&mut connection, req).await?;
            if res.status() == http::StatusCode::SWITCHING_PROTOCOLS {
                crate::upgrade::oracle::finish_hyper(offer.as_ref(), &mut res, crate::watch::Answered::discard);
            }
            Ok::<_, Infallible>(res)
        }
    });
    let io = hyper_util::rt::TokioIo::new(crate::watch::Watched { io, watch, _open: permit });
    let mut conn = std::pin::pin!(http.serve_connection(io, service).with_upgrades());
    HYPER_CONNECTIONS.set(HYPER_CONNECTIONS.get() + 1);
    let Err(closing) = until_stopped(conn.as_mut(), &mut stop).await else { return };
    conn.as_mut().graceful_shutdown();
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
}
