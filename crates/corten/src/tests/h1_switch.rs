//! Switching ends HTTP at exactly one frame boundary, not at a socket read boundary.

use super::{h1_fuzz::Piped, *};
use crate::response::IntoResponse;
use crate::upgrade::{Connect, Stream, Upgrade};
use ::http::{HeaderMap, HeaderName, HeaderValue};
use bytes::Bytes;
use std::{
    io,
    pin::Pin,
    sync::{
        atomic::{AtomicU8, Ordering::SeqCst},
        Arc, Mutex,
    },
    task::{ready, Context, Poll},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, DuplexStream, ReadBuf},
    sync::{mpsc, oneshot, Notify},
};

const WAIT: Duration = Duration::from_secs(5);
const SENTINEL: &str = "GET /sentinel HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
const KEY: &str = "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n";

fn ask(path: &str, protocol: &str, fields: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: upgrade\r\nUpgrade: {protocol}\r\n{fields}\r\n")
}

async fn head(from: &mut (impl AsyncRead + Unpin)) -> String {
    tokio::time::timeout(WAIT, async {
        let mut got = Vec::new();
        while !got.ends_with(b"\r\n\r\n") {
            let byte = from.read_u8().await.unwrap_or_else(|error| panic!("{error} after {:?}", String::from_utf8_lossy(&got)));
            got.push(byte);
        }
        String::from_utf8(got).unwrap()
    })
    .await
    .expect("the head is sent")
}

async fn tail(from: &mut DuplexStream) -> Vec<u8> {
    let mut got = Vec::new();
    tokio::time::timeout(WAIT, from.read_to_end(&mut got)).await.expect("the connection closes").unwrap();
    got
}

#[derive(Default)]
struct Flush {
    mode: AtomicU8,
    tried: Notify,
    waker: futures_util::task::AtomicWaker,
}

impl Flush {
    fn set(&self, mode: u8) {
        self.mode.store(mode, SeqCst);
        self.waker.wake();
    }
}

/// A buffered transport taking at most seven bytes a write. Only a successful flush releases
/// them, and a gated flush can wait (mode 1) or fail (2) even when the transport's own write is
/// ready; in mode 3 every write waits.
struct Buffered {
    io: DuplexStream,
    output: Vec<u8>,
    sent: usize,
    flush: Arc<Flush>,
}

impl AsyncRead for Buffered {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_read(cx, buf)
    }
}

impl AsyncWrite for Buffered {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        if self.flush.mode.load(SeqCst) == 3 {
            self.flush.waker.register(cx.waker());
            self.flush.tried.notify_one();
            return Poll::Pending;
        }
        let take = buf.len().min(7);
        self.output.extend_from_slice(&buf[..take]);
        Poll::Ready(Ok(take))
    }

    fn poll_write_vectored(self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        self.poll_write(cx, bufs.iter().find(|buf| !buf.is_empty()).map_or(&[], |buf| &**buf))
    }

    fn is_write_vectored(&self) -> bool {
        true
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        this.flush.waker.register(cx.waker());
        match this.flush.mode.load(SeqCst) {
            1 => {
                this.flush.tried.notify_one();
                return Poll::Pending;
            }
            2 => return Poll::Ready(Err(io::Error::other("the flush failed"))),
            _ => {}
        }
        while this.sent != this.output.len() {
            this.sent += ready!(Pin::new(&mut this.io).poll_write(cx, &this.output[this.sent..]))?;
        }
        this.output.clear();
        this.sent = 0;
        Pin::new(&mut this.io).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        ready!(self.as_mut().poll_flush(cx))?;
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}

struct Server {
    connect: mpsc::UnboundedSender<DuplexStream>,
    stop: oneshot::Sender<()>,
    task: tokio::task::JoinHandle<io::Result<()>>,
}

std::thread_local! {
    /// [`Server::start`] gives Corten's own connection the app's router as a tower service on a
    /// [`crate::Server`], and not the app ([`behind_a_service`]).
    static BEHIND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl Server {
    fn start<M: crate::Middleware>(app: App<M>, own: bool, flush: Option<Arc<Flush>>) -> Server {
        let (connect, accepted) = mpsc::unbounded_channel();
        let (stop, stopped) = oneshot::channel();
        let stopped = async {
            let _ = stopped.await;
        };
        let app = app.test_connection(own);
        let task = if own && BEHIND.get() {
            let server = app.server();
            let service = tower::ServiceExt::map_err(app.router(), std::convert::Infallible::from);
            if let Some(flush) = flush {
                let wrap = move |io| {
                    std::future::ready(Ok::<_, std::convert::Infallible>(Buffered {
                        io,
                        output: Vec::new(),
                        sent: 0,
                        flush: flush.clone(),
                    }))
                };
                tokio::spawn(server.serve_wrapped(vec![Piped(accepted)], wrap, service, stopped))
            } else {
                tokio::spawn(server.serve_on(vec![Piped(accepted)], service, stopped))
            }
        } else if let Some(flush) = flush {
            let wrap = move |io| {
                std::future::ready(Ok::<_, std::convert::Infallible>((
                    Buffered { io, output: Vec::new(), sent: 0, flush: flush.clone() },
                    (),
                )))
            };
            tokio::spawn(crate::app::run(vec![Piped(accepted)], wrap, app, stopped))
        } else {
            tokio::spawn(crate::app::run(vec![Piped(accepted)], crate::app::plain, app, stopped))
        };
        Server { connect, stop, task }
    }

    fn client(&self) -> DuplexStream {
        let (client, server) = tokio::io::duplex(8192);
        self.connect.send(server).unwrap();
        client
    }

    async fn stop(self) {
        self.stop.send(()).unwrap();
        tokio::time::timeout(WAIT, self.task).await.expect("the server is not waiting for switched work").unwrap().unwrap();
    }
}

fn sentinel() -> crate::router::MethodSet {
    get(|| async { "sentinel answer" })
}

fn routes(table: Table) -> App {
    App::new(Routes::from(table.route("/sentinel", sentinel())))
}

/// The tests of a switch again, with the app's router a tower service on a [`crate::Server`]: that
/// connection makes the same offer and commits by the same rule
/// ([#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
mod behind_a_service {
    macro_rules! again {
        ($($test:ident,)*) => {
            $(#[test]
            fn $test() {
                /// Tests may share a thread.
                struct Reset;
                impl Drop for Reset {
                    fn drop(&mut self) {
                        super::BEHIND.set(false);
                    }
                }
                let _reset = Reset;
                super::BEHIND.set(true);
                super::$test();
            })*
        };
    }
    again! {
        a_switch_flushes_previous_answers_and_relays_opaque_bytes_in_both_directions,
        a_declined_or_replaced_switch_and_a_stale_marker_cannot_start_work,
        a_101_with_another_requests_marker_of_either_kind_is_refused_on_both_connections,
        a_rebuilt_101_commits_only_with_the_helpers_lines,
        a_middleware_replaced_switch_stays_http_without_starting_work,
        only_a_valid_selection_is_written_and_it_has_no_http_body_or_framing,
        a_request_close_option_does_not_stop_the_switch,
        an_invalid_upgrade_offer_is_a_client_error_on_both_connections,
        a_websocket_selection_cannot_be_replaced_by_middleware,
        a_generic_switch_cannot_be_replaced_by_middleware,
        both_connections_check_the_wire_key_even_if_a_layer_changes_the_helpers_key,
        both_connections_reject_a_wrong_websocket_accept,
        both_connections_reject_a_missing_websocket_accept,
        both_connections_reject_a_duplicate_websocket_accept,
        a_websocket_101_selects_no_subprotocol_or_one_the_wire_request_offered,
        a_websocket_101_keeps_the_subprotocol_its_route_selected,
        a_bodiless_switch_needs_no_continue_on_either_connection,
        switching_needs_a_complete_body_and_a_continue_if_expected,
        a_switch_whose_client_closes_its_side_behind_it_is_switched_by_corten,
        an_error_or_panic_after_registering_a_switch_stays_http_on_both_connections,
        head_and_incomplete_upgrade_offers_leave_both_connections_in_http,
        a_switch_needs_upgrade_among_the_wire_connection_options_on_both_connections,
        a_switch_starts_only_after_a_successful_flush,
        a_stalled_switch_flush_times_out_without_starting_work,
        a_switch_over_a_stalled_transport_starts_after_its_101_on_the_own_connection,
        a_switch_behind_sixteen_unread_answers_starts_after_them_and_its_101,
        the_stream_keeps_its_permit_and_send_timeout_but_not_http_timeouts,
        every_split_or_truncation_delivers_only_bytes_past_a_whole_request,
        a_switch_replaced_with_its_marker_dropped_or_cancelled_leaves_the_connection_open,
        a_second_extraction_of_the_helper_is_refused_alike,
        the_final_101s_connection_options_in_each_spelling_and_list,
        an_invalid_101_after_kept_http_1_0_is_a_500_that_closes,
        a_committed_101_goes_without_a_body_or_framing_alike_on_both_connections,
        a_switch_as_request_seventeen_waits_for_the_blocked_flush_of_sixteen_answers,
        a_switch_as_request_seventeen_waits_for_mixed_version_answers,
        a_switch_behind_a_body_still_being_read_starts_after_that_body_and_its_answer,
        a_switch_behind_answers_past_the_write_threshold_is_not_read_until_they_go,
    }
}

#[tokio::test]
async fn a_switch_flushes_previous_answers_and_relays_opaque_bytes_in_both_directions() {
    for own in [false, true] {
        for buffered in [false, true] {
            let switch = get(move |upgrade: Upgrade| async move {
                async fn echo(mut stream: crate::upgrade::Stream, _: crate::Signal) {
                    let mut first = [0; 5];
                    stream.read_exact(&mut first).await.unwrap();
                    stream.write_all(&first).await.unwrap();
                    stream.flush().await.unwrap();
                    let mut next = vec![0; SENTINEL.len()];
                    stream.read_exact(&mut next).await.unwrap();
                    let mut sent = 0;
                    while sent < next.len() {
                        let rest = &next[sent..];
                        let (a, b) = rest.split_at(rest.len().min(7));
                        sent += stream.write_vectored(&[io::IoSlice::new(a), io::IoSlice::new(b)]).await.unwrap();
                    }
                    stream.shutdown().await.unwrap();
                }
                let switch = if upgrade.protocol() == "websocket" {
                    upgrade.websocket(echo)
                } else {
                    Ok(upgrade.switch(HeaderMap::new(), echo))
                }?;
                Ok::<_, crate::Error>(crate::upgrade::SwitchOr::<&'static str>::from(switch))
            });
            let table = Table::new()
                .route("/switch", switch)
                .route("/first", get(|| async { "one" }))
                .route("/second", get(|| async { "two" }));
            let server = Server::start(routes(table), own, buffered.then(|| Arc::new(Flush::default())));
            for (protocol, fields) in [("websocket", KEY), ("Echo/1", "")] {
                let mut client = server.client();
                let request = format!(
                    "GET /first HTTP/1.1\r\nHost: localhost\r\n\r\nGET /second HTTP/1.1\r\nHost: localhost\r\n\r\n{}\0tail",
                    ask("/switch", protocol, fields)
                );
                client.write_all(request.as_bytes()).await.unwrap();
                for body in [b"one", b"two"] {
                    assert!(head(&mut client).await.starts_with("HTTP/1.1 200 "));
                    let mut got = [0; 3];
                    client.read_exact(&mut got).await.unwrap();
                    assert_eq!(&got, body);
                }
                let switched = head(&mut client).await;
                assert!(switched.starts_with("HTTP/1.1 101 "), "{switched}");
                assert!(!switched.contains("content-length:") && !switched.contains("transfer-encoding:"));
                if protocol == "websocket" {
                    assert!(switched.contains("sec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo="));
                }
                let mut first = [0; 5];
                tokio::time::timeout(WAIT, client.read_exact(&mut first)).await.unwrap().unwrap();
                assert_eq!(&first, b"\0tail");
                client.write_all(SENTINEL.as_bytes()).await.unwrap();
                assert_eq!(tail(&mut client).await, SENTINEL.as_bytes());
            }
            server.stop().await;
        }
    }
}

#[tokio::test]
async fn a_declined_or_replaced_switch_and_a_stale_marker_cannot_start_work() {
    for (own, buffered) in [(true, false), (true, true), (false, false)] {
        let starts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let saved = Arc::new(Mutex::new(None));
        let switch = get({
            let starts = starts.clone();
            move |upgrade: Upgrade| {
                let starts = starts.clone();
                async move {
                    upgrade.switch(HeaderMap::new(), move |_, _| async move {
                        starts.fetch_add(1, SeqCst);
                    })
                }
            }
        });
        let app = routes(Table::new().route("/switch", switch).route("/decline", get(|| async { "declined" }))).layer(
            tower::util::MapResponseLayer::new(move |mut res: Response| {
                if res.status() != StatusCode::SWITCHING_PROTOCOLS {
                    return res;
                }
                let mut saved = saved.lock().unwrap();
                if let Some(stale) = saved.take() {
                    *res.extensions_mut() = stale;
                    res
                } else {
                    *saved = Some(res.extensions().clone());
                    (StatusCode::FORBIDDEN, "replaced").into_response()
                }
            }),
        );
        let server = Server::start(app, own, buffered.then(|| Arc::new(Flush::default())));
        for (path, status, body) in [("/decline", 200, "declined"), ("/switch", 403, "replaced")] {
            let mut client = server.client();
            client.write_all((ask(path, "echo", "") + SENTINEL).as_bytes()).await.unwrap();
            assert!(head(&mut client).await.starts_with(&format!("HTTP/1.1 {status} ")));
            let mut got = vec![0; body.len()];
            client.read_exact(&mut got).await.unwrap();
            assert_eq!(got, body.as_bytes());
            assert!(head(&mut client).await.starts_with("HTTP/1.1 200 "));
            assert_eq!(tail(&mut client).await, b"sentinel answer");
        }
        let mut client = server.client();
        client.write_all(ask("/switch", "echo", "").as_bytes()).await.unwrap();
        let refused = head(&mut client).await;
        assert!(refused.starts_with("HTTP/1.1 500 ") && refused.contains("connection: close\r\n"), "{refused}");
        assert_eq!(tail(&mut client).await, b"");
        server.stop().await;
        assert_eq!(starts.load(SeqCst), 0);
    }
}

/// Extensions kept from a helper's 101 on each connection (`false`: hyper's), whose work was
/// never started: a layer answered 403 in its place.
async fn kept_markers() -> Vec<(bool, ::http::Extensions)> {
    let mut markers = Vec::new();
    for own in [false, true] {
        let saved = Arc::new(Mutex::new(None));
        let route = get(|upgrade: Upgrade| async move { upgrade.switch(HeaderMap::new(), |_, _| async {}) });
        let keep = {
            let saved = saved.clone();
            move |res: Response| {
                if res.status() != StatusCode::SWITCHING_PROTOCOLS {
                    return res;
                }
                *saved.lock().unwrap() = Some(res.extensions().clone());
                (StatusCode::FORBIDDEN, "kept").into_response()
            }
        };
        let server = Server::start(
            routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(keep)),
            own,
            None,
        );
        let mut client = server.client();
        client.write_all(ask("/switch", "echo", "").as_bytes()).await.unwrap();
        assert!(head(&mut client).await.starts_with("HTTP/1.1 403 "));
        drop(client);
        server.stop().await;
        let kept = saved.lock().unwrap().take().expect("the helper's 101 was seen");
        markers.push((own, kept));
    }
    markers
}

/// A 101 carrying another request's helper marker, of either connection's kind, is the invalid
/// 101 (an empty 500 that closes) on both connections, whether the request it answers offered a
/// switch or not. A 101 with no marker at all is the same on the own connection, whatever the
/// request asked for or its method: the only 101 it sends is a committed switch. hyper's
/// connection sends that one as it is (a raw hyper upgrade).
#[tokio::test]
async fn a_101_with_another_requests_marker_of_either_kind_is_refused_on_both_connections() {
    let markers = kept_markers().await;
    for own in [false, true] {
        for (from_own, marker) in
            markers.iter().map(|(from_own, marker)| (Some(*from_own), Some(marker.clone()))).chain([(None, None)])
        {
            let route = crate::router::any(|| async {
                (StatusCode::SWITCHING_PROTOCOLS, [("connection", "upgrade"), ("upgrade", "echo")], "")
            });
            let app =
                routes(Table::new().route("/bare", route)).layer(tower::util::MapResponseLayer::new(move |mut res: Response| {
                    if let Some(marker) = &marker {
                        *res.extensions_mut() = marker.clone();
                    }
                    res
                }));
            let server = Server::start(app, own, None);
            // One that asks for no switch, one that offers one, and one whose method cannot.
            let offer = ask("/bare", "echo", "");
            for request in ["GET /bare HTTP/1.1\r\nHost: localhost\r\n\r\n".to_owned(), offer.replacen("GET", "POST", 1), offer] {
                let mut client = server.client();
                client.write_all(request.as_bytes()).await.unwrap();
                let answer = head(&mut client).await;
                let refused = from_own.is_some() || own;
                let case = format!("own={own}, marker from own={from_own:?}, {request:?}: {answer}");
                if refused {
                    assert!(answer.starts_with("HTTP/1.1 500 ") && answer.contains("connection: close\r\n"), "{case}");
                } else {
                    assert!(answer.starts_with("HTTP/1.1 101 ") && answer.contains("upgrade: echo\r\n"), "{case}");
                }
                assert!(tail(&mut client).await.is_empty(), "{case}");
            }
            server.stop().await;
        }
    }
}

/// A marker says only which request's helper registered the work: a layer that builds a fresh
/// 101 with the same lines and moves the whole extension map onto it keeps the helper's answer,
/// and one that changes a line the rule names on the way does not.
#[tokio::test]
async fn a_rebuilt_101_commits_only_with_the_helpers_lines() {
    for own in [false, true] {
        for (protocol, changed) in [("echo", None), ("echo", Some((header::UPGRADE, "other"))), ("websocket", None)]
            .into_iter()
            .chain([("websocket", Some((header::SEC_WEBSOCKET_ACCEPT, "s3pPLMBiTxaQ9kYGzzhZRbK+xOk=")))])
        {
            let (started, mut runs) = mpsc::unbounded_channel();
            let route = get(move |upgrade: Upgrade| {
                let started = started.clone();
                async move {
                    let run = move |_: Stream, _: crate::Signal| async move { started.send(()).unwrap() };
                    if upgrade.protocol() == "websocket" {
                        upgrade.websocket(run)
                    } else {
                        Ok(upgrade.switch(HeaderMap::new(), run))
                    }
                }
            });
            let rebuild = {
                let changed = changed.clone();
                move |mut res: Response| {
                    if res.status() != StatusCode::SWITCHING_PROTOCOLS {
                        return res;
                    }
                    let mut fresh = Response::new(Body::empty());
                    *fresh.status_mut() = StatusCode::SWITCHING_PROTOCOLS;
                    *fresh.headers_mut() = res.headers().clone();
                    *fresh.extensions_mut() = std::mem::take(res.extensions_mut());
                    if let Some((name, value)) = &changed {
                        fresh.headers_mut().insert(name.clone(), HeaderValue::from_static(value));
                    }
                    fresh
                }
            };
            let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(rebuild));
            let server = Server::start(app, own, None);
            let mut client = server.client();
            let fields = if protocol == "websocket" { KEY } else { "" };
            client.write_all(ask("/switch", &format!("{protocol}, other"), fields).as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            let accepted = changed.is_none();
            if accepted {
                assert!(switching_to(&answer, protocol), "own={own}, {protocol}: {answer}");
            } else {
                assert!(answer.starts_with("HTTP/1.1 500 ") && answer.contains("connection: close\r\n"), "own={own}: {answer}");
            }
            assert!(tail(&mut client).await.is_empty());
            server.stop().await;
            assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), accepted.then_some(()), "own={own}, {protocol}");
            assert_eq!(runs.recv().await, None);
        }
    }
}

#[tokio::test]
async fn a_middleware_replaced_switch_stays_http_without_starting_work() {
    for own in [false, true] {
        let (started, mut runs) = mpsc::unbounded_channel();
        let route = get(move |upgrade: Upgrade| {
            let started = started.clone();
            async move { upgrade.switch(HeaderMap::new(), move |_, _| async move { started.send(()).unwrap() }) }
        });
        let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(|res: Response| {
            if res.status() == StatusCode::SWITCHING_PROTOCOLS {
                (StatusCode::FORBIDDEN, "replaced").into_response()
            } else {
                res
            }
        }));
        let server = Server::start(app, own, None);
        let mut client = server.client();
        client.write_all(ask("/switch", "echo", "").as_bytes()).await.unwrap();
        assert!(head(&mut client).await.starts_with("HTTP/1.1 403 "), "own={own}");
        let mut body = [0; b"replaced".len()];
        tokio::time::timeout(WAIT, client.read_exact(&mut body)).await.unwrap().unwrap();
        assert_eq!(&body, b"replaced");
        client.write_all(SENTINEL.as_bytes()).await.unwrap();
        assert!(head(&mut client).await.starts_with("HTTP/1.1 200 "), "own={own}");
        assert_eq!(tail(&mut client).await, b"sentinel answer");
        server.stop().await;
        assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), None, "own={own}: no work started");
    }
}

#[tokio::test]
async fn a_switch_can_be_converted_on_a_thread_without_a_runtime() {
    for (own, kept_http10) in [(false, false), (true, false), (true, true)] {
        let route = get(|upgrade: Upgrade| async move {
            let answer = upgrade.switch(HeaderMap::new(), |mut stream, _| async move {
                stream.write_all(b"switched").await.unwrap();
            });
            std::thread::spawn(move || answer.into_response()).join().unwrap()
        });
        let server = Server::start(routes(Table::new().route("/switch", route)), own, None);
        let mut client = server.client();
        if kept_http10 {
            client.write_all(b"GET /sentinel HTTP/1.0\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n").await.unwrap();
            assert!(head(&mut client).await.starts_with("HTTP/1.0 200 "));
            let mut body = [0; b"sentinel answer".len()];
            tokio::time::timeout(WAIT, client.read_exact(&mut body)).await.unwrap().unwrap();
            assert_eq!(&body, b"sentinel answer");
        }
        client.write_all(ask("/switch", "echo", "").as_bytes()).await.unwrap();
        let answer = head(&mut client).await;
        assert!(switching_to(&answer, "echo"), "own={own}, kept_http10={kept_http10}: {answer}");
        assert_eq!(tail(&mut client).await, b"switched");
        server.stop().await;
    }
}

#[tokio::test]
async fn only_a_valid_selection_is_written_and_it_has_no_http_body_or_framing() {
    for buffered in [false, true] {
        let (started, mut runs) = mpsc::unbounded_channel();
        let select = get(move |upgrade: Upgrade| {
            let started = started.clone();
            async move {
                upgrade
                    .switch(HeaderMap::new(), move |_, _| async move {
                        started.send(()).unwrap();
                    })
                    .header(header::UPGRADE, HeaderValue::from_static("ECHO/one"))
            }
        });
        let app = routes(Table::new().route("/switch", select)).layer(tower::util::MapResponseLayer::new(|mut res: Response| {
            if res.status() == StatusCode::SWITCHING_PROTOCOLS {
                res.headers_mut().insert(header::CONTENT_LENGTH, HeaderValue::from_static("3"));
                res.headers_mut().insert(header::TRANSFER_ENCODING, HeaderValue::from_static("chunked"));
                res.headers_mut().insert(header::TRAILER, HeaderValue::from_static("x-tail"));
                *res.body_mut() = Body::from("bad");
            }
            res
        }));
        let server = Server::start(app, true, buffered.then(|| Arc::new(Flush::default())));
        for protocol in ["echo/two", "echo/ONE", "not-offered"] {
            let mut client = server.client();
            client.write_all(ask("/switch", protocol, "").as_bytes()).await.unwrap();
            assert!(head(&mut client).await.starts_with("HTTP/1.1 500 "), "{protocol}");
            assert!(tail(&mut client).await.is_empty());
        }
        let mut client = server.client();
        client.write_all(ask("/switch", "other", "Upgrade: echo/one\r\n").as_bytes()).await.unwrap();
        let switched = head(&mut client).await;
        assert!(switched.starts_with("HTTP/1.1 101 ") && switched.contains("upgrade: ECHO/one\r\n"), "{switched}");
        for forbidden in ["content-length:", "transfer-encoding:", "trailer:"] {
            assert!(!switched.contains(forbidden), "{switched}");
        }
        assert!(tail(&mut client).await.is_empty());
        server.stop().await;
        assert_eq!(runs.recv().await, Some(()));
        assert_eq!(runs.recv().await, None);
    }
}

#[tokio::test]
async fn a_request_close_option_does_not_stop_the_switch() {
    let table = || {
        Table::new().route(
            "/switch",
            get(|upgrade: Upgrade| async move {
                upgrade.switch(HeaderMap::new(), |mut stream, _| async move {
                    stream.write_all(b"switched").await.unwrap();
                    stream.shutdown().await.unwrap();
                })
            }),
        )
    };
    for own in [false, true] {
        let server = Server::start(routes(table()), own, None);
        let mut client = server.client();
        client
            .write_all(b"GET /switch HTTP/1.1\r\nHost: localhost\r\nConnection: upgrade, close\r\nUpgrade: echo\r\n\r\n")
            .await
            .unwrap();
        let switched = head(&mut client).await;
        assert!(switched.starts_with("HTTP/1.1 101 "), "own={own}: {switched}");
        // Neither echoes `close` into the 101 (RFC 9112, 9.6): `close` ends HTTP persistence, not the
        // upgraded stream. hyper 1.12 added it; hyper 1.13.1 leaves a 101's `Connection` alone.
        assert!(switched.contains("connection: upgrade\r\n") && !switched.contains("close"), "own={own}: {switched}");
        assert_eq!(tail(&mut client).await, b"switched");
        server.stop().await;
    }
}

#[tokio::test]
async fn an_invalid_upgrade_offer_is_a_client_error_on_both_connections() {
    for own in [false, true] {
        let route = get(|upgrade: Upgrade| async move { upgrade.switch(HeaderMap::new(), |_, _| async {}) });
        let server = Server::start(routes(Table::new().route("/switch", route)), own, None);
        for offer in ["", ", ,", "bad//version"] {
            let mut client = server.client();
            client.write_all(ask("/switch", offer, "").as_bytes()).await.unwrap();
            let response = head(&mut client).await;
            assert!(response.starts_with("HTTP/1.1 400 "), "own={own}, offer={offer:?}: {response}");
        }
        // Empty list members do not erase a valid protocol supplied on a later line.
        let mut client = server.client();
        client.write_all(ask("/switch", "", "Upgrade: echo\r\n").as_bytes()).await.unwrap();
        let switched = head(&mut client).await;
        assert!(switched.starts_with("HTTP/1.1 101 ") && switched.contains("upgrade: echo\r\n"), "own={own}: {switched}");
        assert!(tail(&mut client).await.is_empty());
        server.stop().await;
    }
}

async fn switch_offers(route: impl Fn() -> crate::router::MethodSet, protocol: &str, fields: &str) -> [(bool, String); 2] {
    let mut responses = [(false, String::new()), (true, String::new())];
    for (own, response) in &mut responses {
        let server = Server::start(routes(Table::new().route("/switch", route())), *own, None);
        let mut client = server.client();
        client.write_all(ask("/switch", protocol, fields).as_bytes()).await.unwrap();
        *response = head(&mut client).await;
        drop(client);
        server.stop().await;
    }
    responses
}

fn switching_to(response: &str, protocol: &str) -> bool {
    response.starts_with("HTTP/1.1 101 ") && response.lines().filter_map(|line| line.strip_prefix("upgrade: ")).eq([protocol])
}

async fn websocket_offer(protocol: &str, fields: &str) {
    let route = || get(|upgrade: Upgrade| async move { upgrade.websocket(|_, _| async {}) });
    let responses = switch_offers(route, protocol, &format!("{fields}{KEY}")).await;
    assert!(responses.iter().all(|(_, response)| switching_to(response, "websocket")), "{responses:#?}");
}

#[tokio::test]
async fn websocket_offer_ignores_a_trailing_empty_item() {
    websocket_offer("websocket, ", "").await;
}

#[tokio::test]
async fn websocket_offer_ignores_a_leading_empty_item() {
    websocket_offer(", websocket", "").await;
}

#[tokio::test]
async fn websocket_offer_can_be_the_second_item() {
    websocket_offer("echo/1, WebSocket", "").await;
}

#[tokio::test]
async fn websocket_offer_can_be_on_the_second_line() {
    websocket_offer("echo/1", "Upgrade: WebSocket\r\n").await;
}

/// The switching lines of a 101, in the order they are sent: as `main` has always written them,
/// so a byte-for-byte comparison of two builds' answers sees no change.
#[tokio::test]
async fn a_101_writes_its_switching_lines_in_the_same_order_on_both_connections() {
    let route = || {
        get(|upgrade: Upgrade| async move {
            if upgrade.protocol() == "websocket" {
                upgrade.websocket(|_, _| async {})
            } else {
                Ok(upgrade.switch(HeaderMap::new(), |_, _| async {}))
            }
        })
    };
    let lines = |response: &str| {
        let names = ["sec-websocket-accept:", "connection:", "upgrade:"];
        response.lines().filter(|line| names.iter().any(|name| line.starts_with(name))).map(str::to_owned).collect::<Vec<_>>()
    };
    for (own, response) in switch_offers(route, "websocket", KEY).await {
        let expected = ["sec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=", "connection: upgrade", "upgrade: websocket"];
        assert_eq!(lines(&response), expected, "own={own}: {response}");
    }
    for (own, response) in switch_offers(route, "echo", "").await {
        assert_eq!(lines(&response), ["connection: upgrade", "upgrade: echo"], "own={own}: {response}");
    }
}

#[tokio::test]
async fn a_generic_switch_defaults_to_the_first_offered_protocol() {
    let route = || {
        get(|upgrade: Upgrade| async move {
            let first = HeaderValue::from_str(upgrade.protocol()).unwrap();
            upgrade.switch(HeaderMap::new(), |_, _| async {}).header(HeaderName::from_static("x-first"), first)
        })
    };
    let responses = switch_offers(route, ", Echo/1, next", "Upgrade: last\r\n").await;
    assert!(
        responses
            .iter()
            .all(|(_, response)| switching_to(response, "Echo/1") && response.lines().any(|line| line == "x-first: Echo/1")),
        "{responses:#?}"
    );
}

#[tokio::test]
async fn a_websocket_selection_cannot_be_replaced_by_middleware() {
    for own in [true, false] {
        for (selection, append, accepted) in [
            ("echo", false, false),
            ("unoffered", false, false),
            ("echo", true, false),
            ("echo, websocket", false, false),
            ("websocket/13", false, false),
            ("websocket,", false, false),
            ("WebSocket", false, true),
        ] {
            let (started, mut runs) = mpsc::unbounded_channel();
            let route = get(move |upgrade: Upgrade| {
                let started = started.clone();
                async move { upgrade.websocket(move |_, _| async move { started.send(()).unwrap() }) }
            });
            let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(
                move |mut res: Response| {
                    if append {
                        res.headers_mut().append(header::UPGRADE, HeaderValue::from_static(selection));
                    } else {
                        res.headers_mut().insert(header::UPGRADE, HeaderValue::from_static(selection));
                    }
                    res
                },
            ));
            let server = Server::start(app, own, None);
            let mut client = server.client();
            client.write_all(ask("/switch", "echo, websocket, websocket/13", KEY).as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            if accepted {
                assert!(switching_to(&answer, selection), "own={own}, selection={selection}: {answer}");
            } else {
                assert!(
                    answer.starts_with("HTTP/1.1 500 ") && answer.contains("connection: close\r\n"),
                    "own={own}, selection={selection}: {answer}"
                );
            }
            assert!(tail(&mut client).await.is_empty());
            server.stop().await;
            assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), accepted.then_some(()));
            assert_eq!(runs.recv().await, None);
        }
    }
}

/// The work `websocket()` registers is a WebSocket's: an `Upgrade` the route sets on its answer
/// does not select another protocol for it, nor does it select a subprotocol the client did not
/// offer (RFC 6455 4.2.2), while its other headers are sent.
#[tokio::test]
async fn a_websocket_switch_selects_websocket_whatever_its_own_headers() {
    for own in [false, true] {
        for (name, value, accepted) in [
            (header::UPGRADE, "echo", false),
            (header::SEC_WEBSOCKET_PROTOCOL, "chat", false),
            (HeaderName::from_static("x-room"), "chat", true),
        ] {
            let (started, mut runs) = mpsc::unbounded_channel();
            let route = get(move |upgrade: Upgrade| {
                let (started, name) = (started.clone(), name.clone());
                async move {
                    Ok::<_, crate::Error>(
                        upgrade
                            .websocket(move |_, _| async move { started.send(()).unwrap() })?
                            .header(name, HeaderValue::from_static(value)),
                    )
                }
            });
            let server = Server::start(routes(Table::new().route("/switch", route)), own, None);
            let mut client = server.client();
            client.write_all(ask("/switch", "echo, websocket", KEY).as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            if accepted {
                assert!(switching_to(&answer, "websocket") && answer.contains(&format!("x-room: {value}\r\n")), "{answer}");
            } else {
                assert!(answer.starts_with("HTTP/1.1 500 ") && answer.contains("connection: close\r\n"), "own={own}: {answer}");
            }
            assert!(tail(&mut client).await.is_empty());
            server.stop().await;
            assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), accepted.then_some(()), "own={own}");
            assert_eq!(runs.recv().await, None);
        }
    }
}

#[tokio::test]
async fn a_generic_switch_cannot_be_replaced_by_middleware() {
    for (own, by_header) in [(false, false), (false, true), (true, false), (true, true)] {
        for selection in ["echo/1, other", "other, echo/1", "echo/1", "unoffered"] {
            let (started, mut runs) = mpsc::unbounded_channel();
            let route = get(move |upgrade: Upgrade| {
                let started = started.clone();
                async move {
                    let layers = HeaderValue::from_static("echo/1, other");
                    let run = move |_: Stream, _: crate::Signal| async move { started.send(()).unwrap() };
                    // The helper's selection is the switch's own `Upgrade`, however it was set.
                    if by_header {
                        upgrade.switch(HeaderMap::new(), run).header(header::UPGRADE, layers)
                    } else {
                        upgrade.switch(HeaderMap::from_iter([(header::UPGRADE, layers)]), run)
                    }
                }
            });
            let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(
                move |mut res: Response| {
                    res.headers_mut().insert(header::UPGRADE, HeaderValue::from_static(selection));
                    res
                },
            ));
            let server = Server::start(app, own, None);
            let mut client = server.client();
            client.write_all(ask("/switch", "echo/1, other", "").as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            let accepted = selection == "echo/1, other";
            if accepted {
                assert!(switching_to(&answer, selection), "own={own}: {answer}");
            } else {
                assert!(answer.starts_with("HTTP/1.1 500 ") && answer.contains("connection: close\r\n"), "own={own}: {answer}");
            }
            assert!(tail(&mut client).await.is_empty());
            server.stop().await;
            assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), accepted.then_some(()));
            assert_eq!(runs.recv().await, None);
        }
    }
}

#[tokio::test]
async fn both_connections_allow_other_protocol_layers() {
    let route = || {
        get(|upgrade: Upgrade| async move {
            upgrade.switch(HeaderMap::new(), |_, _| async {}).header(header::UPGRADE, HeaderValue::from_static("echo/1, other"))
        })
    };
    for (own, response) in switch_offers(route, "echo/1, other", "").await {
        assert!(switching_to(&response, "echo/1, other"), "own={own}: {response}");
    }
}

const BAD_HANDSHAKES: [(&str, u16, &str); 4] = [
    ("Sec-WebSocket-Key: !!!!!!!!!!!!!!!!!!!!!!==\r\nSec-WebSocket-Version: 13\r\n", 400, "TvMY1AZzKhEoJkfj0PvDAHYr9TM="),
    ("Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZR==\r\nSec-WebSocket-Version: 13\r\n", 400, "Zgw8jYXtqX5qJr7MJ1Q/MqzeSRI="),
    (
        concat!(
            "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n",
            "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n"
        ),
        400,
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=",
    ),
    (
        concat!("Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n", "Sec-WebSocket-Version: 13\r\n"),
        426,
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=",
    ),
];

#[tokio::test]
async fn the_websocket_helper_rejects_malformed_or_repeated_handshake_fields() {
    let route = || get(|upgrade: Upgrade| async move { upgrade.websocket(|_, _| async {}) });
    for (fields, status, _) in BAD_HANDSHAKES {
        for (own, answer) in switch_offers(route, "websocket", fields).await {
            assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "own={own}, {fields:?}: {answer}");
            assert_eq!(answer.contains("sec-websocket-version: 13\r\n"), status == 426, "{answer}");
        }
    }
}

#[tokio::test]
async fn both_connections_validate_handshake_fields_on_a_relayed_websocket() {
    for own in [false, true] {
        let route = get(|upgrade: Upgrade, req: Request<Body>| async move {
            let mut headers = HeaderMap::new();
            headers.insert(header::SEC_WEBSOCKET_ACCEPT, req.headers()["x-accept"].clone());
            upgrade.switch(headers, |_, _| async {})
        });
        let server = Server::start(routes(Table::new().route("/switch", route)), own, None);
        // Even an Accept computed for the first supplied key cannot validate these handshakes.
        for (fields, _, accept) in BAD_HANDSHAKES {
            let mut client = server.client();
            client.write_all(ask("/switch", "websocket", &format!("{fields}x-accept: {accept}\r\n")).as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            assert!(answer.starts_with("HTTP/1.1 500 "), "own={own}, {fields:?}: {answer}");
            assert!(tail(&mut client).await.is_empty());
        }
        server.stop().await;
    }
}

#[tokio::test]
async fn both_connections_reject_close_in_the_final_switch_response() {
    for own in [false, true] {
        let route = get(|upgrade: Upgrade| async move { upgrade.switch(HeaderMap::new(), |_, _| async {}) });
        let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(|mut res: Response| {
            res.headers_mut().append(header::CONNECTION, HeaderValue::from_static("close"));
            res
        }));
        let server = Server::start(app, own, None);
        let mut client = server.client();
        client.write_all(ask("/switch", "echo", "").as_bytes()).await.unwrap();
        let refused = head(&mut client).await;
        assert!(refused.starts_with("HTTP/1.1 500 "), "own={own}: {refused}");
        assert!(tail(&mut client).await.is_empty());
        server.stop().await;
    }
}

async fn refuse_websocket_accept(values: &'static [&'static str]) {
    for own in [false, true] {
        let route = get(|upgrade: Upgrade| async move { upgrade.websocket(|_, _| async {}) });
        let app =
            routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(move |mut res: Response| {
                res.headers_mut().remove(header::SEC_WEBSOCKET_ACCEPT);
                for value in values {
                    res.headers_mut().append(header::SEC_WEBSOCKET_ACCEPT, HeaderValue::from_static(value));
                }
                res
            }));
        let server = Server::start(app, own, None);
        let mut client = server.client();
        client.write_all(ask("/switch", "websocket", KEY).as_bytes()).await.unwrap();
        let refused = head(&mut client).await;
        assert!(refused.starts_with("HTTP/1.1 500 "), "own={own}: {refused}");
        assert!(tail(&mut client).await.is_empty());
        server.stop().await;
    }
}

#[tokio::test]
async fn a_single_websocket_offer_does_not_start_after_replacement_or_an_altered_accept() {
    for own in [false, true] {
        for replace in [false, true] {
            let (started, mut runs) = mpsc::unbounded_channel();
            let route = get(move |upgrade: Upgrade| {
                let started = started.clone();
                async move { upgrade.websocket(move |_, _| async move { started.send(()).unwrap() }) }
            });
            let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(
                move |mut res: Response| {
                    if replace {
                        StatusCode::NO_CONTENT.into_response()
                    } else {
                        res.headers_mut()
                            .insert(header::SEC_WEBSOCKET_ACCEPT, HeaderValue::from_static("not the wire key's accept"));
                        res
                    }
                },
            ));
            let server = Server::start(app, own, None);
            let mut client = server.client();
            client.write_all(ask("/switch", "websocket", KEY).as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            let expected = if replace { "HTTP/1.1 204 " } else { "HTTP/1.1 500 " };
            assert!(answer.starts_with(expected), "own={own}: {answer}");
            drop(client);
            server.stop().await;
            assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), None);
        }
    }
}

#[tokio::test]
async fn both_connections_check_the_wire_key_even_if_a_layer_changes_the_helpers_key() {
    for own in [false, true] {
        let route = get(|upgrade: Upgrade| async move { upgrade.websocket(|_, _| async {}) });
        let app =
            routes(Table::new().route("/switch", route)).layer(tower::util::MapRequestLayer::new(|mut req: Request<Body>| {
                req.headers_mut().insert(header::SEC_WEBSOCKET_KEY, HeaderValue::from_static("AAAAAAAAAAAAAAAAAAAAAA=="));
                req
            }));
        let server = Server::start(app, own, None);
        let mut client = server.client();
        client.write_all(ask("/switch", "websocket", KEY).as_bytes()).await.unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with("HTTP/1.1 500 "), "own={own}: {answer}");
        assert!(tail(&mut client).await.is_empty());
        server.stop().await;
    }
}

#[tokio::test]
async fn both_connections_reject_a_wrong_websocket_accept() {
    refuse_websocket_accept(&["wrong"]).await;
}

#[tokio::test]
async fn both_connections_reject_a_missing_websocket_accept() {
    refuse_websocket_accept(&[]).await;
}

#[tokio::test]
async fn both_connections_reject_a_duplicate_websocket_accept() {
    const ACCEPT: &str = "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=";
    refuse_websocket_accept(&[ACCEPT, ACCEPT]).await;
}

/// A WebSocket 101 selects none of the client's subprotocols, or exactly one of the values the
/// request offered as it came over the wire, in one line and in its case (RFC 6455 4.2.2, and
/// 4.1, where the client ends the connection otherwise). Any other answer is an empty 500 that
/// closes, and starts nothing.
#[tokio::test]
async fn a_websocket_101_selects_no_subprotocol_or_one_the_wire_request_offered() {
    const OFFER: &str = "Sec-WebSocket-Protocol: chat, superchat\r\n";
    for (offered, selected, accepted) in [
        (OFFER, &["chat"][..], true),
        ("Sec-WebSocket-Protocol: chat\r\nSec-WebSocket-Protocol: superchat\r\n", &["superchat"], true),
        ("", &[], true),
        ("Sec-WebSocket-Protocol: chat\r\n", &["superchat"], false),
        ("", &["chat"], false),
        (OFFER, &["chat, superchat"], false),
        (OFFER, &["chat", "superchat"], false),
        (OFFER, &["Chat"], false),
        // A layer adds `Sec-WebSocket-Protocol: chat` to a request that came with none.
        ("x-add-offer: yes\r\n", &["chat"], false),
    ] {
        for own in [false, true] {
            let (started, mut runs) = mpsc::unbounded_channel();
            let route = get(move |upgrade: Upgrade| {
                let started = started.clone();
                async move {
                    let switch = upgrade.websocket(move |_, _| async move { started.send(()).unwrap() })?;
                    Ok::<_, crate::Error>(match selected.first() {
                        Some(first) => switch.header(header::SEC_WEBSOCKET_PROTOCOL, HeaderValue::from_static(first)),
                        None => switch,
                    })
                }
            });
            let app = routes(Table::new().route("/switch", route))
                .layer(tower::util::MapResponseLayer::new(move |mut res: Response| {
                    for more in selected.iter().skip(1) {
                        res.headers_mut().append(header::SEC_WEBSOCKET_PROTOCOL, HeaderValue::from_static(more));
                    }
                    res
                }))
                .layer(tower::util::MapRequestLayer::new(|mut req: Request<Body>| {
                    if req.headers().contains_key("x-add-offer") {
                        req.headers_mut().insert(header::SEC_WEBSOCKET_PROTOCOL, HeaderValue::from_static("chat"));
                    }
                    req
                }));
            let server = Server::start(app, own, None);
            let mut client = server.client();
            client.write_all(ask("/switch", "websocket", &format!("{offered}{KEY}")).as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            let lines: Vec<_> = answer.lines().filter_map(|line| line.strip_prefix("sec-websocket-protocol: ")).collect();
            if accepted {
                assert!(switching_to(&answer, "websocket") && lines == selected, "own={own}, {offered:?} {selected:?}: {answer}");
            } else {
                assert!(
                    answer.starts_with("HTTP/1.1 500 ") && answer.contains("connection: close\r\n") && lines.is_empty(),
                    "own={own}, {offered:?} {selected:?}: {answer}"
                );
            }
            assert!(tail(&mut client).await.is_empty());
            server.stop().await;
            assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), accepted.then_some(()), "own={own}");
            assert_eq!(runs.recv().await, None);
        }
    }
}

/// A WebSocket's work runs for the subprotocol its route chose: the final 101 carries the
/// `Sec-WebSocket-Protocol` the `Switch` had when it became a response, or none where it had
/// none. A layer that replaces the route's choice with the other value the client offered,
/// removes it, or adds one where the route chose none makes the 101 the empty 500 that closes,
/// and starts nothing, on both connections; so does a relayed `Switch` that had two lines when it
/// became a response, whatever a layer leaves of them.
#[tokio::test]
async fn a_websocket_101_keeps_the_subprotocol_its_route_selected() {
    const OFFER: &str = "Sec-WebSocket-Protocol: chat, superchat\r\n";
    const ACCEPT: &str = "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=";
    // The route's lines, the lines a layer leaves on the 101, and whether it commits.
    for (chosen, kept, accepted) in [
        (&["chat"][..], &["chat"][..], true),
        (&[], &[], true),
        (&["chat"], &["superchat"], false),
        (&["chat"], &[], false),
        (&[], &["chat"], false),
        (&["chat", "superchat"], &["chat"], false),
        (&["chat", "superchat"], &["chat", "superchat"], false),
    ] {
        // `websocket()` takes one line at the most, by `Switch::header`.
        for relayed in [true, false].into_iter().filter(|relayed| *relayed || chosen.len() < 2) {
            for own in [false, true] {
                let (started, mut runs) = mpsc::unbounded_channel();
                let route = get(move |upgrade: Upgrade| {
                    let started = started.clone();
                    async move {
                        let run = move |_: Stream, _: crate::Signal| async move { started.send(()).unwrap() };
                        if relayed {
                            let mut headers = HeaderMap::new();
                            headers.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
                            headers.insert(header::SEC_WEBSOCKET_ACCEPT, HeaderValue::from_static(ACCEPT));
                            for value in chosen {
                                headers.append(header::SEC_WEBSOCKET_PROTOCOL, HeaderValue::from_static(value));
                            }
                            return Ok(upgrade.switch(headers, run));
                        }
                        let switch = upgrade.websocket(run)?;
                        Ok::<_, crate::Error>(match chosen.first() {
                            Some(first) => switch.header(header::SEC_WEBSOCKET_PROTOCOL, HeaderValue::from_static(first)),
                            None => switch,
                        })
                    }
                });
                let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(
                    move |mut res: Response| {
                        if res.status() == StatusCode::SWITCHING_PROTOCOLS {
                            res.headers_mut().remove(header::SEC_WEBSOCKET_PROTOCOL);
                            for value in kept {
                                res.headers_mut().append(header::SEC_WEBSOCKET_PROTOCOL, HeaderValue::from_static(value));
                            }
                        }
                        res
                    },
                ));
                let server = Server::start(app, own, None);
                let mut client = server.client();
                client.write_all(ask("/switch", "websocket", &format!("{OFFER}{KEY}")).as_bytes()).await.unwrap();
                let answer = head(&mut client).await;
                let lines: Vec<_> = answer.lines().filter_map(|line| line.strip_prefix("sec-websocket-protocol: ")).collect();
                let case = format!("own={own}, relayed={relayed}, {chosen:?} then {kept:?}: {answer}");
                if accepted {
                    assert!(switching_to(&answer, "websocket") && lines == kept, "{case}");
                } else {
                    assert!(
                        answer.starts_with("HTTP/1.1 500 ") && answer.contains("connection: close\r\n") && lines.is_empty(),
                        "{case}"
                    );
                }
                assert!(tail(&mut client).await.is_empty(), "{case}");
                server.stop().await;
                assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), accepted.then_some(()), "{case}");
                assert_eq!(runs.recv().await, None, "{case}");
            }
        }
    }
}

/// A subprotocol is a token compared byte for byte with one the client offered: a value with
/// space before or after it is not the offered token, and is the empty 500 on both connections
/// (RFC 6455 4.2.2 has the server send one of the client's values). Empty members of the
/// client's list are not values: one of the others can be selected, and an empty value cannot.
#[tokio::test]
async fn a_subprotocol_is_one_offered_token_exactly_and_empty_members_offer_none() {
    for (offered, selected, accepted) in [
        ("chat, superchat", " chat", false),
        ("chat, superchat", "chat ", false),
        ("chat, superchat", " chat ", false),
        (", chat,, superchat ,", "superchat", true),
        (", chat,, superchat ,", "chat", true),
        (", chat,, superchat ,", "", false),
        (",", "", false),
    ] {
        for own in [false, true] {
            let (started, mut runs) = mpsc::unbounded_channel();
            let route = get(move |upgrade: Upgrade| {
                let started = started.clone();
                async move {
                    let switch = upgrade.websocket(move |_, _| async move { started.send(()).unwrap() })?;
                    Ok::<_, crate::Error>(switch.header(header::SEC_WEBSOCKET_PROTOCOL, HeaderValue::from_static(selected)))
                }
            });
            let server = Server::start(routes(Table::new().route("/switch", route)), own, None);
            let mut client = server.client();
            let fields = format!("Sec-WebSocket-Protocol: {offered}\r\n{KEY}");
            client.write_all(ask("/switch", "websocket", &fields).as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            let case = format!("own={own}, {offered:?} {selected:?}: {answer}");
            if accepted {
                assert!(switching_to(&answer, "websocket"), "{case}");
                assert!(answer.contains(&format!("\r\nsec-websocket-protocol: {selected}\r\n")), "{case}");
            } else {
                assert!(answer.starts_with("HTTP/1.1 500 ") && answer.contains("connection: close\r\n"), "{case}");
            }
            assert!(tail(&mut client).await.is_empty(), "{case}");
            server.stop().await;
            assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), accepted.then_some(()), "{case}");
        }
    }
}

#[tokio::test]
async fn a_bodiless_switch_needs_no_continue_on_either_connection() {
    for own in [false, true] {
        let route = get(|upgrade: Upgrade| async move {
            if upgrade.protocol() == "websocket" {
                upgrade.websocket(|_, _| async {})
            } else {
                Ok(upgrade.switch(HeaderMap::new(), |_, _| async {}))
            }
        });
        let server = Server::start(routes(Table::new().route("/switch", route)), own, None);
        for (protocol, fields) in [("echo", ""), ("websocket", KEY)] {
            for framing in ["", "Content-Length: 0\r\n"] {
                let mut client = server.client();
                let request = ask("/switch", protocol, &format!("{fields}{framing}Expect: 100-continue\r\n"));
                client.write_all(request.as_bytes()).await.unwrap();
                let switched = head(&mut client).await;
                assert!(switched.starts_with("HTTP/1.1 101 "), "own={own}, protocol={protocol}: {switched}");
                assert!(tail(&mut client).await.is_empty());
            }
        }
        server.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn switching_needs_a_complete_body_and_a_continue_if_expected() {
    async fn echo(mut stream: Stream, _: crate::Signal) {
        let mut got = [0; 4];
        stream.read_exact(&mut got).await.unwrap();
        stream.write_all(&got).await.unwrap();
        stream.shutdown().await.unwrap();
    }
    for buffered in [false, true] {
        let no_read = get(|upgrade: Upgrade| async move { upgrade.switch(HeaderMap::new(), echo) });
        let read = get(|upgrade: Upgrade, body: Bytes| async move {
            assert_eq!(body, "body");
            upgrade.switch(HeaderMap::new(), echo)
        });
        let server = Server::start(
            routes(Table::new().route("/read", read).route("/ignore", no_read)),
            true,
            buffered.then(|| Arc::new(Flush::default())),
        );
        for (fields, body) in [
            ("Content-Length: 4\r\n", "bo"),
            ("Transfer-Encoding: chunked\r\n", "4\r\nbody\r\n0\r\n"),
            ("Content-Length: 4\r\nExpect: 100-continue\r\n", "body"),
        ] {
            let mut client = server.client();
            client.write_all((ask("/ignore", "echo", fields) + body).as_bytes()).await.unwrap();
            let refused = head(&mut client).await;
            assert!(refused.starts_with("HTTP/1.1 400 ") && refused.contains("connection: close\r\n"), "{refused}");
            assert!(tail(&mut client).await.is_empty());
        }
        for (fields, body) in [("Content-Length: 4\r\n", "body"), ("Transfer-Encoding: chunked\r\n", "4\r\nbody\r\n0\r\n\r\n")] {
            let mut client = server.client();
            client.write_all((ask("/ignore", "echo", fields) + body + "tail").as_bytes()).await.unwrap();
            assert!(head(&mut client).await.starts_with("HTTP/1.1 101 "));
            assert_eq!(tail(&mut client).await, b"tail", "the discarded body was not handed over");

            let request = ask("/read", "echo", &(fields.to_owned() + "Expect: 100-continue\r\n"));
            for cut in [request.len(), request.len() - 1] {
                let mut client = server.client();
                let (first, rest) = request.as_bytes().split_at(cut);
                client.write_all(first).await.unwrap();
                if !rest.is_empty() {
                    // The next read must resume the head search across the final CR/LF.
                    assert!(tokio::time::timeout(Duration::from_millis(1), client.read_u8()).await.is_err());
                    client.write_all(rest).await.unwrap();
                }
                assert_eq!(head(&mut client).await, "HTTP/1.1 100 Continue\r\n\r\n");
                client.write_all((body.to_owned() + "tail").as_bytes()).await.unwrap();
                assert!(head(&mut client).await.starts_with("HTTP/1.1 101 "));
                assert_eq!(tail(&mut client).await, b"tail");
            }
        }
        server.stop().await;
    }
}

/// A switch whose client closes its side right behind the request: Corten's connection switches
/// every time, as the request came whole (RFC 9112, section 9.6), and hands the switched stream
/// the client's end. hyper answers nothing to a request whose client's end is right behind its
/// head or its body of a known length, and switches alike where a dropped chunked body ended, or
/// where opaque bytes came between the request and the end.
#[tokio::test(start_paused = true)]
async fn a_switch_whose_client_closes_its_side_behind_it_is_switched_by_corten() {
    async fn count(mut stream: Stream, _: crate::Signal) {
        let mut got = Vec::new();
        let _ = stream.read_to_end(&mut got).await;
        let _ = stream.write_all(format!("switched {}", got.len()).as_bytes()).await;
        let _ = stream.shutdown().await;
    }
    let ignore = || get(|upgrade: Upgrade| async move { upgrade.switch(HeaderMap::new(), count) });
    let read = || get(|upgrade: Upgrade, _: Bytes| async move { upgrade.switch(HeaderMap::new(), count) });
    // What the switched stream reads, from Corten's connection, and whether hyper's switches.
    for (path, fields, body, opaque, hypers) in [
        ("/ignore", "", "", "switched 0", false),
        ("/ignore", "Content-Length: 4\r\n", "body", "switched 0", false),
        ("/read", "Content-Length: 4\r\n", "body", "switched 0", false),
        ("/ignore", "Transfer-Encoding: chunked\r\n", "4\r\nbody\r\n0\r\n\r\n", "switched 0", true),
        ("/ignore", "Content-Length: 4\r\n", "bodytail", "switched 4", true),
    ] {
        let mut seen = Vec::new();
        for own in [false, true] {
            let server = Server::start(routes(Table::new().route("/ignore", ignore()).route("/read", read())), own, None);
            let mut client = server.client();
            client.write_all((ask(path, "echo", fields) + body).as_bytes()).await.unwrap();
            client.shutdown().await.unwrap();
            let got = super::h1::undated(&tail(&mut client).await);
            let text = String::from_utf8_lossy(&got).into_owned();
            if own || hypers {
                assert!(
                    text.starts_with("HTTP/1.1 101 ") && text.ends_with(&format!("\r\n\r\n{opaque}")),
                    "own={own}, {path} {fields:?} {body:?}: {text}"
                );
            } else {
                assert_eq!(text, "", "own={own}, {path} {fields:?} {body:?}");
            }
            seen.push(got);
            server.stop().await;
        }
        if hypers {
            assert_eq!(seen[0], seen[1], "{path} {fields:?} {body:?}");
        }
    }
}

#[tokio::test]
async fn an_error_or_panic_after_registering_a_switch_stays_http_on_both_connections() {
    let mut seen = Vec::new();
    for own in [false, true] {
        let (started, mut runs) = mpsc::unbounded_channel();
        let fail = get(move |upgrade: Upgrade, req: Request<Body>| {
            let started = started.clone();
            async move {
                let _switch = upgrade.switch(HeaderMap::new(), move |_, _| async move { started.send(()).unwrap() });
                assert!(!req.headers().contains_key("x-panic"), "handler panics after registering work");
                Err::<crate::upgrade::Switch, _>(crate::Error::corten("handler refusal").with_status(StatusCode::FORBIDDEN))
            }
        });
        let server = Server::start(routes(Table::new().route("/switch", fail)), own, None);
        for (fields, status) in [("", 403), ("x-panic: yes\r\n", 500)] {
            let mut client = server.client();
            client.write_all((ask("/switch", "echo", fields) + SENTINEL).as_bytes()).await.unwrap();
            let received = tail(&mut client).await;
            assert_eq!(super::h1_fuzz::answers(&received).iter().map(|answer| answer.status).collect::<Vec<_>>(), [status, 200]);
            assert!(received.ends_with(b"\r\n\r\nsentinel answer"), "own={own}: {received:?}");
            if own {
                assert_eq!(super::h1::undated(&received), seen.remove(0));
            } else {
                seen.push(super::h1::undated(&received));
            }
        }
        server.stop().await;
        assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), None, "own={own}: no work started");
    }
}

#[tokio::test]
async fn head_and_incomplete_upgrade_offers_leave_both_connections_in_http() {
    let requests = [
        ("HEAD /head HTTP/1.1\r\nHost: localhost\r\nConnection: upgrade\r\nUpgrade: echo\r\n\r\n", 200),
        ("GET /switch HTTP/1.1\r\nHost: localhost\r\nUpgrade: echo\r\n\r\n", 400),
        ("GET /switch HTTP/1.1\r\nHost: localhost\r\nConnection: upgrade\r\n\r\n", 400),
    ];
    let mut seen = Vec::new();
    for own in [false, true] {
        let table = Table::new()
            .route(
                "/head",
                get(|upgrade: Option<Upgrade>| async move {
                    assert!(upgrade.is_none());
                    "head has no body"
                }),
            )
            .route("/switch", get(|upgrade: Upgrade| async move { upgrade.switch(HeaderMap::new(), |_, _| async {}) }));
        let server = Server::start(routes(table), own, None);
        for (request, status) in requests {
            let mut client = server.client();
            client.write_all((request.to_owned() + SENTINEL).as_bytes()).await.unwrap();
            let first = head(&mut client).await;
            assert!(first.starts_with(&format!("HTTP/1.1 {status} ")), "own={own}, {request:?}: {first}");
            let rest = tail(&mut client).await;
            if request.starts_with("HEAD ") {
                assert!(rest.starts_with(b"HTTP/1.1 200 "), "a HEAD body cannot precede the next answer");
            } else {
                assert!(rest.windows(13).any(|bytes| bytes == b"HTTP/1.1 200 "), "own={own}, {request:?}: {rest:?}");
            }
            assert!(rest.ends_with(b"\r\n\r\nsentinel answer"));
            let received = super::h1::undated(&[first.as_bytes(), &rest].concat());
            if own {
                assert_eq!(received, seen.remove(0), "{request:?}");
            } else {
                seen.push(received);
            }
        }
        server.stop().await;
    }
}

/// A request offers a switch only if the `Connection` it came with names `upgrade`, in any case
/// and anywhere in its lines: hyper keeps an upgrade for an `Upgrade` line alone, and an option a
/// layer adds to the request does not make one an offer on either connection.
#[tokio::test]
async fn a_switch_needs_upgrade_among_the_wire_connection_options_on_both_connections() {
    let add_option = |mut req: Request<Body>| {
        if req.headers().contains_key("x-add-option") {
            req.headers_mut().insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
        }
        req
    };
    for own in [false, true] {
        let (started, mut runs) = mpsc::unbounded_channel();
        let route = get(move |upgrade: Upgrade| {
            let started = started.clone();
            async move { upgrade.switch(HeaderMap::new(), move |_, _| async move { started.send(()).unwrap() }) }
        });
        let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapRequestLayer::new(add_option));
        let server = Server::start(app, own, None);
        let mut switched = 0;
        for (connection, status) in [
            ("", 400),
            ("x-add-option: yes\r\n", 400),
            ("Connection: Upgrade\r\n", 101),
            ("Connection: UPGRADE\r\n", 101),
            ("Connection: keep-alive, upgrade\r\n", 101),
            ("Connection: keep-alive\r\nConnection: upgrade\r\n", 101),
        ] {
            let mut client = server.client();
            let request = format!("GET /switch HTTP/1.1\r\nHost: localhost\r\n{connection}Upgrade: echo\r\n\r\n");
            client.write_all(request.as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "own={own}, {connection:?}: {answer}");
            drop(client);
            switched += usize::from(status == 101);
        }
        server.stop().await;
        for _ in 0..switched {
            assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), Some(()), "own={own}");
        }
        assert_eq!(runs.recv().await, None, "own={own}: work for a request that offered no switch");
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_serves_connect_tunnels_on_both_connections() {
    use tokio::net::{TcpListener, TcpStream};

    for own in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        // Which connection handed the tunnel off, as the stream itself says.
        let (seen, mut handed) = mpsc::unbounded_channel();
        let app = App::new(Routes::new()).per_core().test_connection(own).connect(
            move |connect: Connect| {
                let seen = seen.clone();
                async move {
                    assert!(super::server::on_per_core_worker());
                    connect.tunnel(move |mut stream, _| async move {
                        seen.send(stream.is_own()).unwrap();
                        let mut bytes = [0; 4];
                        stream.read_exact(&mut bytes).await.unwrap();
                        stream.write_all(&bytes).await.unwrap();
                    })
                }
            },
            (),
        );
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(crate::app::run(vec![listener], crate::app::plain, app, async {
            let _ = stopped.await;
        }));

        let mut client = TcpStream::connect(addr).await.unwrap();
        client.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with("HTTP/1.1 200 "), "own={own}: {answer}");
        client.write_all(b"ping").await.unwrap();
        let mut echoed = [0; 4];
        tokio::time::timeout(WAIT, client.read_exact(&mut echoed)).await.unwrap().unwrap();
        assert_eq!(&echoed, b"ping", "own={own}");
        assert_eq!(handed.recv().await, Some(own), "the selected connection handed the tunnel off");
        drop(client);
        stop.send(()).unwrap();
        tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
    }
}

#[tokio::test]
async fn a_tunnel_runs_after_host_and_app_policy_and_holds_its_connection_permit() {
    struct Authorize;
    impl crate::Middleware for Authorize {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> Response {
            if req.method() == http::Method::CONNECT {
                assert!(req.extensions().get::<hyper::upgrade::OnUpgrade>().is_none(), "unchecked handle before admission");
            }
            if req.method() == http::Method::CONNECT && !req.headers().contains_key(header::PROXY_AUTHORIZATION) {
                (StatusCode::PROXY_AUTHENTICATION_REQUIRED, "credentials needed").into_response()
            } else {
                next.run(req).await
            }
        }
    }
    /// Reads what a handler's reader is given of the request.
    struct NoHandle;
    impl<S: Sync> crate::extract::FromRequestParts<S> for NoHandle {
        type Rejection = std::convert::Infallible;
        async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> Result<Self, Self::Rejection> {
            assert!(parts.extensions.get::<hyper::upgrade::OnUpgrade>().is_none(), "unchecked handle after admission");
            Ok(NoHandle)
        }
    }
    for own in [false, true] {
        let (opened, mut streams) = mpsc::unbounded_channel();
        let app = routes(Table::new())
            .connect(
                move |connect: Connect, _: NoHandle| {
                    let opened = opened.clone();
                    async move {
                        assert_eq!(connect.authority(), "other.example:443");
                        let mut res =
                            connect.tunnel(move |stream, _| async move { opened.send(stream).unwrap() }).into_response();
                        *res.status_mut() = StatusCode::CREATED;
                        res
                    }
                },
                (),
            )
            .middleware(Authorize)
            .policy(crate::security::Policy::new().host("proxy.example"))
            .max_connections(1);
        let server = Server::start(app, own, None);
        for (target, host, status) in [
            ("other.example:443", "", 400),
            ("other.example:443", "Host: localhost\r\nHost: localhost\r\n", 400),
            ("other.example:443", "Host: not a host\r\n", 400),
            ("other.example:65536", "Host: other.example\r\n", 400),
            ("other.example:443", "Host: other.example\r\n", 407),
        ] {
            let mut client = server.client();
            client.write_all(format!("CONNECT {target} HTTP/1.1\r\n{host}\r\n").as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "own={own}: {answer}");
            assert!(answer.contains("connection: close\r\n"), "own={own}: {answer}");
            tail(&mut client).await;
        }
        let mut http = server.client();
        http.write_all(b"GET /sentinel HTTP/1.1\r\nHost: other.example\r\nConnection: close\r\n\r\n").await.unwrap();
        assert!(head(&mut http).await.starts_with("HTTP/1.1 421 "));
        tail(&mut http).await;
        let mut first = server.client();
        first
            .write_all(b"CONNECT other.example:443 HTTP/1.1\r\nHost: other.example\r\nProxy-Authorization: fixture\r\n\r\n")
            .await
            .unwrap();
        assert!(head(&mut first).await.starts_with("HTTP/1.1 201 "));
        let stream = tokio::time::timeout(WAIT, streams.recv()).await.unwrap().unwrap();
        let mut second = server.client();
        second.write_all(SENTINEL.as_bytes()).await.unwrap();
        assert!(tokio::time::timeout(Duration::from_millis(50), second.read_u8()).await.is_err());
        drop(stream);
        assert!(head(&mut second).await.starts_with("HTTP/1.1 200 "));
        assert_eq!(tail(&mut second).await, b"sentinel answer");
        server.stop().await;
    }
}

/// A refused `CONNECT` ends its connection and does not repeat a `keep-alive` its handler said: what
/// came behind it may be the tunnel's bytes, and is not read as a request.
#[tokio::test]
async fn a_refused_connect_says_no_keep_alive_and_reads_nothing_behind_it() {
    let app = routes(Table::new())
        .connect(|_: Connect| async { (StatusCode::FORBIDDEN, [(header::CONNECTION, "keep-alive")], "denied") }, ());
    let server = Server::start(app, true, None);
    let mut client = server.client();
    client.write_all(format!("CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n{SENTINEL}").as_bytes()).await.unwrap();
    let answer = head(&mut client).await;
    assert!(answer.starts_with("HTTP/1.1 403 ") && answer.contains("\r\nconnection: close\r\n"), "{answer}");
    assert!(!answer.contains("keep-alive"), "{answer}");
    assert_eq!(tail(&mut client).await, b"denied");
    server.stop().await;
}

#[tokio::test(start_paused = true)]
async fn a_tunnel_refusal_waits_for_a_stalled_writer() {
    for own in [true, false] {
        let flush = Arc::new(Flush::default());
        let app = App::new(Routes::new()).connect(|_: Connect| async { (StatusCode::FORBIDDEN, "denied") }, ());
        let server = Server::start(app, own, Some(flush.clone()));
        // Only the own connection promises to finish the refusal when content never arrives.
        let outstanding = own.then_some(("Content-Length: 1\r\n\r\n", 400));
        for (rest, status) in [("\r\n", 403), ("Content-Length: 1\r\n\r\nx", 400)].into_iter().chain(outstanding) {
            let mut client = server.client();
            flush.set(3);
            client.write_all(format!("CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n{rest}").as_bytes()).await.unwrap();
            tokio::time::timeout(WAIT, flush.tried.notified()).await.unwrap();
            flush.set(0);
            let answer = head(&mut client).await;
            assert!(
                answer.starts_with(&format!("HTTP/1.1 {status} ")) && answer.contains("connection: close\r\n"),
                "own={own}: {answer}"
            );
            let body = tail(&mut client).await;
            assert!(answer.contains(&format!("content-length: {}\r\n", body.len())), "own={own}: {answer}");
            if status == 403 {
                assert_eq!(body, b"denied");
            }
        }
        server.stop().await;
    }
}

#[cfg(feature = "json")]
#[tokio::test]
async fn an_authority_form_tunnel_is_not_under_a_root_api() {
    struct ApiOnly;
    impl crate::Middleware for ApiOnly {
        async fn call(&self, _: Request<Body>, _: impl crate::Next) -> Response {
            (StatusCode::IM_A_TEAPOT, "root API").into_response()
        }
    }
    for own in [false, true] {
        let app = App::new(Routes::new())
            .api::<Root>(|api| api.allow_origin("https://web.example").middleware(ApiOnly))
            .connect(|connect: Connect| async move { connect.tunnel(|_, _| async {}) }, ());
        let server = Server::start(app, own, None);
        for (origin, status) in [("", 200), ("Origin: https://web.example\r\n", 403)] {
            let mut client = server.client();
            client
                .write_all(format!("CONNECT relay.example:443 HTTP/1.1\r\nHost: relay.example\r\n{origin}\r\n").as_bytes())
                .await
                .unwrap();
            let answer = head(&mut client).await;
            assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "own={own}, {origin:?}: {answer}");
            tail(&mut client).await;
        }
        let mut client = server.client();
        client.write_all(b"GET localhost:443 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with("HTTP/1.1 418 "), "own={own}: {answer}");
        let problem: serde_json::Value = serde_json::from_slice(&tail(&mut client).await).unwrap();
        assert_eq!(problem["status"], 418);
        assert_eq!(problem["detail"], "root API");
        server.stop().await;
    }
}

#[tokio::test]
async fn a_connect_handler_sees_document_mode_even_after_a_method_override() {
    use tokio::net::{TcpListener, TcpStream};

    struct Override;
    impl crate::Middleware for Override {
        async fn call(&self, mut req: Request<Body>, next: impl crate::Next) -> Response {
            if req.headers().contains_key("x-test-as-get") {
                *req.method_mut() = http::Method::GET;
            }
            next.run(req).await
        }
    }

    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (seen, mut modes) = mpsc::unbounded_channel();
    let redirect = |req: Req| async move { req.redirect::<()>(&Done) };
    let app = routes(Table::new().route("/redirect", get(redirect).post(redirect)))
        .connect(
            move |_: Connect, method: http::Method, req: Req| {
                seen.send((method, req.mode)).unwrap();
                async { StatusCode::FORBIDDEN }
            },
            (),
        )
        .middleware(Override);
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(vec![listener], crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    for (extra, method) in [("", http::Method::CONNECT), ("x-test-as-get: yes\r\n", http::Method::GET)] {
        for field in ["Accept: application/json", "corten: action", "corten: nav", "corten: page"] {
            let mut client = TcpStream::connect(addr).await.unwrap();
            client
                .write_all(format!("CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n{extra}{field}\r\n\r\n").as_bytes())
                .await
                .unwrap();
            assert!(head(&mut client).await.starts_with("HTTP/1.1 403 "), "{field}");
            assert_eq!(
                tokio::time::timeout(WAIT, modes.recv()).await.unwrap(),
                Some((method.clone(), Mode::Document)),
                "{field}"
            );
        }
    }
    for (method, extra) in [("GET", ""), ("POST", "x-test-as-get: yes\r\nContent-Length: 0\r\n")] {
        let mut client = TcpStream::connect(addr).await.unwrap();
        client
            .write_all(
                format!("{method} /redirect HTTP/1.1\r\nHost: localhost\r\n{extra}corten: action\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .await
            .unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with("HTTP/1.1 204 "), "{answer}");
        assert!(answer.lines().any(|line| line == "corten-location: /done"), "{answer}");
        assert!(!answer.lines().any(|line| line.starts_with("location:")), "{answer}");
        assert!(tokio::time::timeout(WAIT, client.read_u8()).await.unwrap().unwrap_err().kind() == io::ErrorKind::UnexpectedEof);
    }
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
}

/// Each redirect helper, called by a CONNECT handler that has already taken its tunnel future,
/// whatever `corten` header the request carries: the target's host names the helper and the
/// header its destination (on this site, on another site, a place on a page).
fn connect_redirect(req: &Req, helper: &str, mode: &str) -> Response {
    static ELSEWHERE: std::sync::LazyLock<::http::Uri> =
        std::sync::LazyLock::new(|| ::http::Uri::from_static("https://login.example/sign-in"));
    let place = Done.at(MsgId);
    let to: &dyn crate::route::Href = match mode {
        "action" => &Done,
        "nav" => &*ELSEWHERE,
        _ => &place,
    };
    match helper {
        "sign-in" => crate::Refused::sign_in(to).into_response(),
        "redirect" => req.redirect::<()>(to).into_response(),
        // It takes only a page of this app, so its navigation case stays on this site.
        "notice" if mode == "page" => req.redirect_with_notice(&place, "Saved.").into_response(),
        "notice" => req.redirect_with_notice(&Done, "Saved.").into_response(),
        "moved" => req.moved::<()>(to).into_response(),
        other => unreachable!("{other}"),
    }
}

/// A `2xx` to CONNECT commits the tunnel, so a redirect is never a runtime instruction there: over
/// a real socket, the callback the handler registered is dropped, no byte the client sent behind the
/// head reaches it, and the server closes.
#[tokio::test]
async fn a_redirecting_connect_handler_never_answers_2xx_or_opens_its_handed_off_tunnel() {
    use tokio::net::{TcpListener, TcpStream};

    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (ended, mut tunnels) = mpsc::unbounded_channel();
    let app = routes(Table::new().route("/redirect", get(|req: Req| async move { req.redirect::<()>(&Done) }))).connect(
        move |connect: Connect, headers: HeaderMap, req: Req| {
            let ended = ended.clone();
            async move {
                let (started, start) = oneshot::channel();
                ended.send(start).unwrap();
                let helper = connect.authority().host().trim_end_matches(".example").to_owned();
                let _discarded = connect
                    .tunnel(move |mut stream, _| async move {
                        let mut passed = Vec::new();
                        let _ = tokio::time::timeout(Duration::from_millis(200), stream.read_to_end(&mut passed)).await;
                        let _ = started.send(passed);
                    })
                    .unwrap();
                connect_redirect(&req, &helper, headers["corten"].to_str().unwrap())
            }
        },
        (),
    );
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(vec![listener], crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    for helper in ["sign-in", "redirect", "notice", "moved"] {
        for (mode, to) in [("action", "/done"), ("nav", "https://login.example/sign-in"), ("page", "/done#msg")] {
            let to = if helper == "notice" && mode == "nav" { "/done" } else { to };
            let status = if helper == "moved" { 301 } else { 303 };
            let case = format!("{helper}, corten: {mode}");
            let mut client = TcpStream::connect(addr).await.unwrap();
            let request = format!("CONNECT {helper}.example:443 HTTP/1.1\r\nHost: {helper}.example\r\ncorten: {mode}\r\n\r\n");
            client.write_all(format!("{request}tunnel bytes").as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            assert!(!answer.starts_with("HTTP/1.1 2"), "{case}: {answer}");
            assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "{case}: {answer}");
            assert!(answer.lines().any(|line| line == format!("location: {to}")), "{case}: {answer}");
            assert!(!answer.lines().any(|line| line.starts_with("corten-location:")), "{case}: {answer}");
            let start = tokio::time::timeout(WAIT, tunnels.recv()).await.unwrap().unwrap();
            assert!(tokio::time::timeout(WAIT, start).await.unwrap().is_err(), "{case}: the tunnel callback ran");
            let mut rest = Vec::new();
            tokio::time::timeout(WAIT, client.read_to_end(&mut rest)).await.expect("the server closes").unwrap();
        }
    }
    let mut client = TcpStream::connect(addr).await.unwrap();
    client.write_all(b"GET /redirect HTTP/1.1\r\nHost: localhost\r\ncorten: action\r\nConnection: close\r\n\r\n").await.unwrap();
    let answer = head(&mut client).await;
    assert!(answer.starts_with("HTTP/1.1 204 "), "{answer}");
    assert!(answer.lines().any(|line| line == "corten-location: /done"), "{answer}");
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
}

#[tokio::test]
async fn a_tunnel_callback_does_not_run_if_a_layer_replaces_the_success() {
    for (own, status) in [false, true].into_iter().flat_map(|own| {
        [StatusCode::FORBIDDEN, StatusCode::SEE_OTHER, StatusCode::MOVED_PERMANENTLY, StatusCode::OK].map(|status| (own, status))
    }) {
        let (closed, mut results) = mpsc::unbounded_channel();
        let app = routes(Table::new())
            .connect(
                move |connect: Connect| {
                    let closed = closed.clone();
                    async move {
                        let (started, start) = oneshot::channel();
                        closed.send(start).unwrap();
                        let mut res = connect.tunnel(|_, _| async move { started.send(()).unwrap() }).into_response();
                        *res.status_mut() = StatusCode::CREATED;
                        res
                    }
                },
                (),
            )
            .layer(tower::util::MapResponseLayer::new(move |res: Response| {
                if res.status() != StatusCode::CREATED {
                    res
                } else if status.is_redirection() {
                    (status, [(header::LOCATION, "/sign-in")]).into_response()
                } else if status.is_success() {
                    status.into_response()
                } else {
                    (StatusCode::FORBIDDEN, "declined").into_response()
                }
            }));
        let server = Server::start(app, own, None);
        let mut client = server.client();
        client
            .write_all(format!("CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n{SENTINEL}").as_bytes())
            .await
            .unwrap();
        let answer = head(&mut client).await;
        let wire_status = if status.is_success() { StatusCode::NOT_IMPLEMENTED } else { status };
        let body = if status.is_redirection() || status.is_success() { &b""[..] } else { &b"declined"[..] };
        assert!(
            answer.starts_with(&format!("HTTP/1.1 {} ", wire_status.as_u16())) && answer.contains("connection: close\r\n"),
            "{answer}"
        );
        let start = tokio::time::timeout(WAIT, results.recv()).await.unwrap().unwrap();
        assert!(tokio::time::timeout(WAIT, start).await.unwrap().is_err());
        assert_eq!(tail(&mut client).await, body);
        server.stop().await;
    }
}

#[tokio::test]
async fn a_connect_acceptance_cannot_be_reused_for_another_request() {
    for own in [false, true] {
        let (record, mut results) = mpsc::unbounded_channel();
        let saved = Arc::new(Mutex::new(None::<Body>));
        let app = routes(Table::new())
            .connect(
                move |connect: Connect| {
                    let record = record.clone();
                    async move {
                        let (started, start) = oneshot::channel();
                        record.send(start).unwrap();
                        connect.tunnel(|_, _| async move { started.send(()).unwrap() })
                    }
                },
                (),
            )
            .layer(tower::util::MapResponseLayer::new(move |mut res: Response| {
                if res.status() == StatusCode::OK {
                    let mut saved = saved.lock().unwrap();
                    if let Some(first) = saved.take() {
                        *res.body_mut() = first;
                    } else {
                        *saved = Some(res.into_body());
                        return StatusCode::FORBIDDEN.into_response();
                    }
                }
                res
            }));
        let server = Server::start(app, own, None);
        for status in [403, 501] {
            let mut client = server.client();
            client.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
            let answer = head(&mut client).await;
            assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")) && answer.contains("connection: close\r\n"), "{answer}");
            let start = tokio::time::timeout(WAIT, results.recv()).await.unwrap().unwrap();
            assert!(tokio::time::timeout(WAIT, start).await.unwrap().is_err());
            assert!(tail(&mut client).await.is_empty());
        }
        server.stop().await;
    }
}

#[tokio::test]
async fn a_connect_acceptance_follows_the_body_not_the_head() {
    for (own, keep) in [false, true].into_iter().flat_map(|own| [false, true].map(|keep| (own, keep))) {
        let app = routes(Table::new())
            .connect(
                |connect: Connect| async move {
                    connect.tunnel(|mut stream, _| async move { stream.write_all(b"accepted").await.unwrap() })
                },
                (),
            )
            .layer(tower::util::MapResponseLayer::new(move |res: Response| {
                let mut res = if keep { Response::new(res.into_body()) } else { res.map(|_| Body::from("replacement")) };
                *res.status_mut() = StatusCode::CREATED;
                res
            }));
        let server = Server::start(app, own, None);
        let mut client = server.client();
        client.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        let answer = head(&mut client).await;
        if keep {
            assert!(answer.starts_with("HTTP/1.1 201 "), "{answer}");
            assert!(!answer.contains("content-length:") && !answer.contains("transfer-encoding:"), "{answer}");
            assert_eq!(tail(&mut client).await, b"accepted");
        } else {
            assert!(answer.starts_with("HTTP/1.1 501 ") && answer.contains("connection: close\r\n"), "{answer}");
            assert_eq!(tail(&mut client).await, b"");
        }
        server.stop().await;
    }
}

/// A `2xx` to CONNECT tells the client the connection now tunnels (RFC 9110 9.3.6). After
/// admission, one that carries no acceptance (the handler never called `Connect::tunnel`) has
/// no tunnel behind it, so it becomes the closing `501`, whether the handler returned it or
/// middleware turned a refusal into it, and nothing after it is read as HTTP.
#[tokio::test]
async fn a_success_without_this_requests_acceptance_is_refused_even_after_admission() {
    struct ReplaceRefusal;
    impl crate::Middleware for ReplaceRefusal {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> Response {
            let mut res = next.run(req).await;
            if res.status() == StatusCode::FORBIDDEN {
                *res.status_mut() = StatusCode::CREATED;
            }
            res.headers_mut().append(http::header::SET_COOKIE, HeaderValue::from_static("discarded=1"));
            res
        }
    }
    for (own, replaced) in [true, false].into_iter().flat_map(|own| [true, false].map(|replaced| (own, replaced))) {
        let dispatches = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = dispatches.clone();
        let table = Table::new().route(
            "/sentinel",
            get(move || {
                count.fetch_add(1, SeqCst);
                async { "not a subsequent HTTP response" }
            }),
        );
        let app =
            App::new(Routes::from(table))
                .connect(
                    move |_: Connect| async move {
                        (if replaced { StatusCode::FORBIDDEN } else { StatusCode::OK }, "not tunnel bytes")
                    },
                    (),
                )
                .middleware(ReplaceRefusal);
        let server = Server::start(app, own, None);
        let mut client = server.client();
        client
            .write_all(format!("CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n{SENTINEL}").as_bytes())
            .await
            .unwrap();
        let answer = head(&mut client).await;
        let case = format!("own={own}, replaced={replaced}");
        assert!(answer.starts_with("HTTP/1.1 501 ") && answer.contains("connection: close\r\n"), "{case}: {answer}");
        assert!(
            answer.contains("cache-control: private, no-store\r\n") && answer.contains("content-length: 0\r\n"),
            "{case}: {answer}"
        );
        assert!(!answer.contains("set-cookie:") && !answer.contains("content-type:"), "{case}: {answer}");
        assert!(tail(&mut client).await.is_empty(), "{case}: no content and nothing read after it");
        assert_eq!(dispatches.load(SeqCst), 0, "{case}");
        server.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn closing_a_refused_tunnel_offer_releases_its_live_hyper_receiver() {
    // Give the offer a real, already upgraded transport. An OnUpgrade made on a request with
    // no upgrade cannot hold a socket and would make the EOF assertion pass without the fix.
    let (send, mut handles) = mpsc::unbounded_channel();
    let route = get(move |mut req: Request<Body>| {
        send.send(hyper::upgrade::on(&mut req)).unwrap();
        async { (StatusCode::SWITCHING_PROTOCOLS, [("connection", "upgrade"), ("upgrade", "echo")]) }
    });
    let server = Server::start(routes(Table::new().route("/raw", route)), false, None);
    let mut peer = server.client();
    peer.write_all(ask("/raw", "echo", "").as_bytes()).await.unwrap();
    assert!(head(&mut peer).await.starts_with("HTTP/1.1 101 "));
    let mut req = Request::connect("localhost:443").body(Body::empty()).unwrap();
    req.extensions_mut().insert(handles.try_recv().unwrap());
    let offer = crate::upgrade::oracle::HyperOffer::for_request(&mut req, true).unwrap();
    let retained = req.extensions().clone();
    drop(req);
    let mut refusal = StatusCode::FORBIDDEN.into_response();
    assert!(!crate::upgrade::oracle::finish_hyper_connect(
        Some(&offer),
        ::http::Version::HTTP_11,
        &mut refusal,
        crate::signal::ServerStop::Begun
    ));
    assert!(
        tokio::time::timeout(Duration::from_millis(10), peer.read_u8()).await.is_err(),
        "the receiver still owns the open transport"
    );
    drop(offer);
    assert!(tail(&mut peer).await.is_empty(), "the offer releases the socket before retained extensions are dropped");
    drop(retained);
    server.stop().await;
}

#[tokio::test]
async fn a_tunnel_endpoint_refuses_framing_before_the_handler_on_both_connections() {
    async fn not_called(_: Connect) -> StatusCode {
        panic!("framed CONNECT reached the handler")
    }
    for own in [false, true] {
        let app =
            routes(Table::new()).connect(not_called, ()).layer(tower::util::MapRequestLayer::new(|mut req: Request<Body>| {
                if req.headers().contains_key("x-strip-framing") {
                    req.headers_mut().remove(header::CONTENT_LENGTH);
                    req.headers_mut().remove(header::TRANSFER_ENCODING);
                    req.headers_mut().remove(header::EXPECT);
                }
                req
            }));
        let server = Server::start(app, own, None);
        for strip in ["", "X-Strip-Framing: yes\r\n"] {
            for (fields, content, status) in [
                ("Content-Length: 4\r\n", "body", 400),
                ("Content-Length: 4\r\n", "", 400),
                ("Transfer-Encoding: chunked\r\n", "0\r\n\r\n", 400),
                ("Expect: 100-continue\r\n", "", 417),
            ] {
                let mut client = server.client();
                let mut request =
                    format!("CONNECT relay.example:443 HTTP/1.1\r\nHost: relay.example\r\n{strip}{fields}\r\n{content}");
                if !content.is_empty() {
                    request.push_str(SENTINEL);
                }
                client.write_all(request.as_bytes()).await.unwrap();
                let answer = head(&mut client).await;
                assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "own={own}, {fields:?}: {answer}");
                assert!(answer.contains("connection: close\r\n"), "{answer}");
                assert!(!tail(&mut client).await.ends_with(b"sentinel answer"), "own={own}, {fields:?}");
            }
        }
        server.stop().await;
    }
}

/// A tunnel's handler has readers of the request after its `Connect`, with the state they read,
/// and runs with no connection too: each refusal is its own, a proxy's `407` with its challenge
/// among them, or a reader's, sent as a route's is, and a claim nothing offered is the `501`,
/// whose callback is dropped.
#[tokio::test]
async fn a_tunnel_handler_reads_its_caller_and_state_and_claims_only_an_offer() {
    use crate::upgrade::SwitchOr;
    #[derive(Clone)]
    struct Tokens(&'static str);
    #[derive(Clone, Hash)]
    struct Client(String);
    impl crate::Identify<Tokens> for Client {
        async fn identify(parts: &http::request::Parts, tokens: &Tokens) -> Result<Self, crate::Refused> {
            match parts.headers.get(header::PROXY_AUTHORIZATION) {
                Some(said) if said == tokens.0 => Ok(Client("relay-1".into())),
                _ => Err(crate::Refused::unauthorized(crate::Challenge::basic("relay"))),
            }
        }
    }
    let (claimed, mut claims) = mpsc::unbounded_channel();
    let relay = move |connect: Connect, caller: Option<crate::Caller<Client>>| {
        let claimed = claimed.clone();
        async move {
            let Some(caller) = caller else {
                let challenge = [(header::PROXY_AUTHENTICATE, "Basic realm=\"relay\"")];
                return Ok(SwitchOr::Answer((StatusCode::PROXY_AUTHENTICATION_REQUIRED, challenge)));
            };
            if connect.authority() != "peer.example:443" {
                return Err(crate::Error::status(StatusCode::FORBIDDEN));
            }
            let (started, start) = oneshot::channel();
            claimed.send(start).unwrap();
            let tunnel = connect.tunnel(|mut stream, _| async move {
                started.send(()).unwrap();
                stream.write_all(caller.0 .0.as_bytes()).await.unwrap();
            })?;
            Ok(tunnel.into())
        }
    };
    let app = || routes(Table::new()).connect(relay.clone(), Tokens("Basic good"));
    let cases =
        [("peer.example:443", "", 407), ("other.example:443", "Basic good", 403), ("peer.example:443", "Basic good", 200)];
    let router = app().router();
    for (target, token, status) in cases {
        let mut request = Request::connect(target).header(header::HOST, target);
        if !token.is_empty() {
            request = request.header(header::PROXY_AUTHORIZATION, token);
        }
        let answer = tower::ServiceExt::oneshot(router.clone(), request.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(answer.status(), if status == 200 { 501 } else { status }, "{target} {token:?}, with no connection");
        assert_eq!(answer.headers().contains_key(header::PROXY_AUTHENTICATE), status == 407, "{target} {token:?}");
    }
    let unoffered = claims.try_recv().unwrap();
    assert!(tokio::time::timeout(WAIT, unoffered).await.unwrap().is_err(), "a claim with no offer drops its callback");
    // A reader's own refusal: `Caller`'s is a server's, not a proxy's.
    async fn required(_: Connect, _: crate::Caller<Client>) -> StatusCode {
        panic!("a request with no caller reached the handler")
    }
    let required = routes(Table::new()).connect(required, Tokens("Basic good")).router();
    let request = Request::connect("peer.example:443").header(header::HOST, "peer.example:443").body(Body::empty()).unwrap();
    let answer = tower::ServiceExt::oneshot(required, request).await.unwrap();
    assert_eq!(answer.status(), StatusCode::UNAUTHORIZED);
    assert!(answer.headers().contains_key(header::WWW_AUTHENTICATE));
    let server = Server::start(app(), true, None);
    for (target, token, status) in cases {
        let mut client = server.client();
        let field = if token.is_empty() { String::new() } else { format!("Proxy-Authorization: {token}\r\n") };
        client.write_all(format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n{field}\r\n").as_bytes()).await.unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "{target} {token:?}: {answer}");
        assert_eq!(answer.contains("proxy-authenticate: Basic realm=\"relay\"\r\n"), status == 407, "{answer}");
        let rest = tail(&mut client).await;
        assert_eq!(status == 200, rest == b"relay-1", "{target} {token:?}");
    }
    let opened = claims.try_recv().unwrap();
    assert!(tokio::time::timeout(WAIT, opened).await.unwrap().is_ok());
    assert!(claims.try_recv().is_err(), "a refused request claims nothing");
    server.stop().await;
}

/// One offer is claimed once, however often a layer sends its request to the endpoint: a second
/// claim is the `501` and drops its callback, and an attempt that claimed nothing leaves the
/// offer to the next.
#[tokio::test]
async fn a_connect_sent_to_the_endpoint_twice_claims_its_offer_once() {
    // Which of the two attempts claim, which answer goes out, its status, and whose work runs.
    for (claims, sent, status, runs) in
        [([true, true], 0, 200, [true, false]), ([true, true], 1, 501, [false, false]), ([false, true], 1, 200, [false, true])]
    {
        for own in [false, true] {
            let (claimed, mut results) = mpsc::unbounded_channel();
            let app = routes(Table::new())
                .connect(
                    move |connect: Connect, headers: HeaderMap| {
                        let claimed = claimed.clone();
                        async move {
                            let (started, start) = oneshot::channel();
                            claimed.send(start).unwrap();
                            if !claims[usize::from(headers.contains_key("x-again"))] {
                                return Err(crate::Error::status(StatusCode::FORBIDDEN));
                            }
                            connect.tunnel(|_, _| async move { started.send(()).unwrap() })
                        }
                    },
                    (),
                )
                .layer(tower::layer::layer_fn(move |router: crate::Router| {
                    tower::service_fn(move |req: Request<Body>| {
                        let router = router.clone();
                        async move {
                            let (parts, _) = req.into_parts();
                            let first = Request::from_parts(parts.clone(), Body::empty());
                            let mut again = Request::from_parts(parts, Body::empty());
                            again.headers_mut().insert("x-again", HeaderValue::from_static("yes"));
                            let first = tower::ServiceExt::oneshot(router.clone(), first).await?;
                            let again = tower::ServiceExt::oneshot(router, again).await?;
                            Ok::<_, std::convert::Infallible>(if sent == 0 { first } else { again })
                        }
                    })
                }));
            let server = Server::start(app, own, None);
            let mut client = server.client();
            client.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
            let answer = head(&mut client).await;
            let case = format!("own={own}, claims={claims:?}, sent={sent}");
            assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "{case}: {answer}");
            tail(&mut client).await;
            for (at, ran) in runs.into_iter().enumerate() {
                let start = results.try_recv().unwrap();
                assert_eq!(tokio::time::timeout(WAIT, start).await.unwrap().is_ok(), ran, "{case}: attempt {at}");
            }
            server.stop().await;
        }
    }
}

/// A `Connect` that work of the handler's keeps past the refusal claims nothing: the connection
/// has closed the offer.
#[tokio::test]
async fn a_tunnel_claimed_after_its_refusal_was_sent_starts_nothing() {
    for own in [false, true] {
        let (keep, mut kept) = mpsc::unbounded_channel();
        let app = routes(Table::new()).connect(
            move |connect: Connect| {
                assert!(keep.send(connect).is_ok());
                async { StatusCode::FORBIDDEN }
            },
            (),
        );
        let server = Server::start(app, own, None);
        let mut client = server.client();
        client.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with("HTTP/1.1 403 "), "own={own}: {answer}");
        tail(&mut client).await;
        let connect = kept.recv().await.unwrap();
        let (started, start) = oneshot::channel();
        let Err(refused) = connect.tunnel(|_, _| async move { started.send(()).unwrap() }) else {
            panic!("own={own}: claimed after the refusal")
        };
        assert_eq!(refused.into_response().status(), StatusCode::NOT_IMPLEMENTED, "own={own}");
        assert!(tokio::time::timeout(WAIT, start).await.unwrap().is_err(), "own={own}: its callback is dropped");
        server.stop().await;
    }
}

/// A handler that claims its tunnel and then fails or panics opens nothing: its refusal closes
/// the connection, and what came behind the request is not read as HTTP.
#[tokio::test]
async fn an_error_or_panic_after_claiming_a_tunnel_opens_nothing_on_both_connections() {
    for own in [false, true] {
        let (started, mut runs) = mpsc::unbounded_channel();
        let fail = move |connect: Connect, headers: HeaderMap| {
            let started = started.clone();
            async move {
                let _tunnel = connect.tunnel(move |_, _| async move { started.send(()).unwrap() });
                assert!(!headers.contains_key("x-panic"), "handler panics after claiming its tunnel");
                Err::<crate::upgrade::Switch, _>(crate::Error::status(StatusCode::FORBIDDEN))
            }
        };
        let server = Server::start(routes(Table::new()).connect(fail, ()), own, None);
        for (fields, status) in [("", 403), ("X-Panic: yes\r\n", 500)] {
            let mut client = server.client();
            client
                .write_all(format!("CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n{fields}\r\n{SENTINEL}").as_bytes())
                .await
                .unwrap();
            let answer = head(&mut client).await;
            assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "own={own}: {answer}");
            assert!(answer.contains("connection: close\r\n"), "own={own}: {answer}");
            assert!(!tail(&mut client).await.ends_with(b"sentinel answer"), "own={own}: nothing after it is read as HTTP");
        }
        server.stop().await;
        assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), None, "own={own}: no work started");
    }
}

/// Middleware that takes the target off the request leaves nothing to admit: a closing `400`,
/// and the handler does not run.
#[tokio::test]
async fn a_connect_whose_target_middleware_took_is_refused_before_the_handler() {
    struct TakesTarget;
    impl crate::Middleware for TakesTarget {
        async fn call(&self, mut req: Request<Body>, next: impl crate::Next) -> Response {
            *req.uri_mut() = ::http::Uri::from_static("/");
            next.run(req).await
        }
    }
    async fn not_called(_: Connect) -> StatusCode {
        panic!("a request with no target reached the handler")
    }
    for own in [false, true] {
        let server = Server::start(routes(Table::new()).connect(not_called, ()).middleware(TakesTarget), own, None);
        let mut client = server.client();
        client.write_all(b"CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with("HTTP/1.1 400 ") && answer.contains("connection: close\r\n"), "own={own}: {answer}");
        tail(&mut client).await;
        server.stop().await;
    }
}

#[tokio::test]
async fn connect_cannot_switch_with_101_or_with_a_success_before_the_endpoint() {
    struct ShortCircuit;
    impl crate::Middleware for ShortCircuit {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> Response {
            if req.headers().contains_key("x-short-circuit") {
                StatusCode::OK.into_response()
            } else {
                next.run(req).await
            }
        }
    }
    for own in [false, true] {
        let app = routes(Table::new().route("/switch", crate::router::any(|| async { StatusCode::SWITCHING_PROTOCOLS })))
            .connect(|_: Connect| async { StatusCode::SWITCHING_PROTOCOLS }, ())
            .middleware(ShortCircuit);
        let server = Server::start(app, own, None);
        for (target, fields, status) in
            [("relay.example:443", "", 501), ("relay.example:443", "X-Short-Circuit: yes\r\n", 501), ("/switch", "", 400)]
        {
            let mut client = server.client();
            client.write_all(format!("CONNECT {target} HTTP/1.1\r\nHost: localhost\r\n{fields}\r\n").as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            assert!(
                answer.starts_with(&format!("HTTP/1.1 {status} ")) && answer.contains("connection: close\r\n"),
                "own={own}: {answer}"
            );
            let body = tail(&mut client).await;
            assert_eq!(body.as_slice(), if status == 400 { b"Bad request.".as_slice() } else { b"".as_slice() });
        }
        server.stop().await;
    }
}

#[tokio::test]
async fn only_http11_authority_form_reaches_a_registered_tunnel_endpoint() {
    for own in [false, true] {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = calls.clone();
        let app = routes(Table::new()).connect(
            move |_: Connect| {
                count.fetch_add(1, SeqCst);
                async { StatusCode::NO_CONTENT }
            },
            (),
        );
        let server = Server::start(app, own, None);
        for (target, version, status) in [("localhost:443", "1.0", 501), ("http://localhost/missing", "1.1", 400)] {
            let mut client = server.client();
            client.write_all(format!("CONNECT {target} HTTP/{version}\r\nHost: localhost\r\n\r\n").as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            assert!(answer.starts_with(&format!("HTTP/{version} {status} ")), "own={own}, target={target}: {answer}");
            tail(&mut client).await;
        }
        assert_eq!(calls.load(SeqCst), 0);
        server.stop().await;
    }
}

#[tokio::test]
async fn a_tower_layer_cannot_accept_a_tunnel_in_place_of_the_endpoint() {
    for own in [false, true] {
        let app =
            routes(Table::new()).connect(|_: Connect| async { StatusCode::NO_CONTENT }, ()).layer(tower::layer::layer_fn(|_| {
                tower::service_fn(|_: Request<Body>| async { Ok::<_, std::convert::Infallible>(StatusCode::OK) })
            }));
        let server = Server::start(app, own, None);
        for (target, version) in
            [("localhost:443", "1.1"), ("/tunnel", "1.1"), ("http://localhost/tunnel", "1.1"), ("*", "1.1"), ("/tunnel", "1.0")]
        {
            let mut client = server.client();
            client.write_all(format!("CONNECT {target} HTTP/{version}\r\nHost: localhost\r\n\r\n").as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            assert!(answer.starts_with(&format!("HTTP/{version} 501 ")), "own={own}, {target}: {answer}");
            assert!(answer.contains("connection: close\r\n") || version == "1.0", "own={own}, {target}: {answer}");
            assert!(tail(&mut client).await.is_empty(), "own={own}, {target}");
        }
        server.stop().await;
    }
}

#[tokio::test]
async fn connect_target_forms_with_and_without_a_body() {
    for own in [false, true] {
        let (read, mut bodies) = mpsc::unbounded_channel();
        let app = routes(Table::new().route(
            "/tunnel",
            crate::router::any(move |body: Bytes| {
                let read = read.clone();
                async move {
                    read.send(body).unwrap();
                    StatusCode::CREATED
                }
            }),
        ));
        let server = Server::start(app, own, None);
        // A valid authority without an endpoint is 501. Other target forms never reach a handler.
        for (target, refused) in [("localhost:443", "501"), ("/tunnel", "400"), ("http://localhost/tunnel", "400"), ("*", "400")]
        {
            for (fields, body) in [("", ""), ("Content-Length: 4\r\n", "body")] {
                let mut client = server.client();
                let request = format!("CONNECT {target} HTTP/1.1\r\nHost: localhost\r\n{fields}\r\n{body}{SENTINEL}");
                client.write_all(request.as_bytes()).await.unwrap();
                let answer = head(&mut client).await;
                let rest = tail(&mut client).await;
                assert!(answer.starts_with(&format!("HTTP/1.1 {refused} ")), "own={own}, {target}: {answer}");
                assert_eq!(
                    rest.as_slice(),
                    if refused == "400" { b"Bad request.".as_slice() } else { b"Not implemented.".as_slice() }
                );
                assert!(!answer.contains("\r\nallow:"), "own={own}, {target}: {answer}");
                assert!(bodies.try_recv().is_err());
                assert!(answer.contains("connection: close\r\n"), "{answer}");
            }
        }
        let mut client = server.client();
        client.write_all(b"CONNECT /tunnel HTTP/1.0\r\n\r\n").await.unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with("HTTP/1.0 400 "), "own={own}: {answer}");
        assert_eq!(tail(&mut client).await, b"Bad request.");
        assert!(bodies.try_recv().is_err());
        server.stop().await;
    }
}

/// A kept HTTP/1.0 request does not change which server handles a later CONNECT.
#[tokio::test]
async fn connect_after_http10_keep_alive_stays_on_the_selected_connection() {
    for own in [false, true] {
        let tunnel = crate::router::any(|req: Request<Body>| async move {
            assert!(req.extensions().get::<hyper::upgrade::OnUpgrade>().is_none());
            StatusCode::CREATED
        });
        let server = Server::start(routes(Table::new().route("/tunnel", tunnel)), own, None);
        let mut client = server.client();
        client.write_all(b"GET /sentinel HTTP/1.0\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n").await.unwrap();
        assert!(head(&mut client).await.starts_with("HTTP/1.0 200 "));
        let mut body = [0; b"sentinel answer".len()];
        tokio::time::timeout(WAIT, client.read_exact(&mut body)).await.unwrap().unwrap();
        assert_eq!(&body, b"sentinel answer");
        client.write_all(b"CONNECT /tunnel HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with("HTTP/1.1 400 "), "{answer}");
        assert!(answer.contains("connection: close\r\n"), "{answer}");
        assert_eq!(tail(&mut client).await, b"Bad request.");
        server.stop().await;
    }
}

#[tokio::test]
async fn unadmitted_connect_success_and_refusal_both_close() {
    #[cfg(feature = "log")]
    let lines = Lines(Arc::new(Mutex::new(Vec::new())));
    #[cfg(feature = "log")]
    let _logging = log_to(&lines);
    for buffered in [false, true] {
        // An app-wide layer may answer before the host check. Its success cannot
        // open a tunnel without admission, even for a valid authority form.
        let app = routes(Table::new()).layer(tower::layer::layer_fn(|_| {
            tower::service_fn(|mut req: Request<Body>| async move {
                assert!(hyper::upgrade::on(&mut req).await.is_err());
                let res = if req.uri().port_u16() == Some(443) {
                    (StatusCode::CREATED, [("x-success", "not sent")], "not sent").into_response()
                } else {
                    (StatusCode::FORBIDDEN, "declined").into_response()
                };
                Ok::<_, std::convert::Infallible>(res)
            })
        }));
        let server = Server::start(app, true, buffered.then(|| Arc::new(Flush::default())));
        let mut client = server.client();
        client
            .write_all(format!("CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n{SENTINEL}").as_bytes())
            .await
            .unwrap();
        let refused = head(&mut client).await;
        assert!(refused.starts_with("HTTP/1.1 501 ") && refused.contains("connection: close\r\n"), "{refused}");
        assert!(refused.contains("cache-control: private, no-store\r\n"));
        assert!(!refused.contains("x-success:"));
        assert!(tail(&mut client).await.is_empty());
        let mut client = server.client();
        client
            .write_all(format!("CONNECT localhost:444 HTTP/1.1\r\nHost: localhost\r\n\r\n{SENTINEL}").as_bytes())
            .await
            .unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with("HTTP/1.1 403 ") && answer.contains("connection: close\r\n"), "{answer}");
        assert_eq!(tail(&mut client).await, b"declined");
        server.stop().await;
    }
    #[cfg(feature = "log")]
    {
        let lines = lines.0.lock().unwrap();
        let log = String::from_utf8_lossy(&lines);
        assert_eq!(log.matches("app_status=201 wire_status=501").count(), 2, "{log}");
    }
}

#[cfg(feature = "log")]
#[tokio::test]
async fn access_logging_counts_the_final_status_once() {
    let lines = Lines(Arc::new(Mutex::new(Vec::new())));
    let _logging = log_to(&lines);
    let good = || get(|upgrade: Upgrade| async move { upgrade.switch(HeaderMap::new(), |_, _| async {}) });
    let bad = get(|upgrade: Upgrade| async move {
        upgrade.switch(HeaderMap::new(), |_, _| async {}).header(header::UPGRADE, HeaderValue::from_static("not-offered"))
    });
    let table = Table::new()
        .route("/unfinished", good())
        .route("/continued", good())
        .route("/committed", good())
        .route("/invalid", bad)
        .route("/tunnel", crate::router::any(|| async { StatusCode::CREATED }));
    let tunnel = |connect: Connect| async move {
        let mut res = connect.tunnel(|_, _| async {}).into_response();
        *res.status_mut() = StatusCode::CREATED;
        res
    };
    let server = Server::start(routes(table).connect(tunnel, ()).access_log(true), true, None);
    let requests = [
        ("", "CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n".to_owned(), 201),
        ("/unfinished", ask("/unfinished", "echo", "Content-Length: 4\r\n"), 400),
        ("/continued", ask("/continued", "echo", "Content-Length: 4\r\nExpect: 100-continue\r\n"), 400),
        ("/invalid", ask("/invalid", "echo", ""), 500),
        ("/tunnel", "CONNECT /tunnel HTTP/1.1\r\nHost: localhost\r\n\r\n".to_owned(), 400),
        ("/committed", ask("/committed", "echo", ""), 101),
    ];
    for (path, request, status) in &requests {
        let mut client = server.client();
        client.write_all(request.as_bytes()).await.unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "{answer}");
        let body = tail(&mut client).await;
        assert_eq!(body.as_slice(), if *path == "/tunnel" { b"Bad request.".as_slice() } else { b"".as_slice() });
    }
    server.stop().await;
    let lines = lines.0.lock().unwrap();
    let log = String::from_utf8_lossy(&lines);
    assert_eq!(log.lines().filter(|line| line.contains("corten::access:")).count(), requests.len(), "{log}");
    assert!(!log.contains("wire_status="), "the access event already recorded the replacement: {log}");
    for (path, _, status) in requests {
        let field = format!("path=\"{path}\"");
        let line = log.lines().find(|line| line.contains(&field)).unwrap_or_else(|| panic!("no {field} in {log}"));
        let bytes = if path == "/tunnel" { "Bad request.".len() } else { 0 };
        assert!(line.contains(&format!("status={status} bytes={bytes}")), "{line}");
    }
}

#[cfg(feature = "log")]
#[tokio::test]
async fn access_logging_counts_an_http_1_0_101_with_a_foreign_marker_as_a_500() {
    let markers = kept_markers().await;
    let lines = Lines(Arc::new(Mutex::new(Vec::new())));
    let _logging = log_to(&lines);
    for (from_own, marker) in markers {
        let route = get(move || {
            let marker = marker.clone();
            async move {
                let mut response = StatusCode::SWITCHING_PROTOCOLS.into_response();
                *response.extensions_mut() = marker;
                response
            }
        });
        let server = Server::start(routes(Table::new().route("/bare", route)).access_log(true), true, None);
        let mut client = server.client();
        let request = b"GET /bare HTTP/1.0\r\nHost: localhost\r\nConnection: upgrade, keep-alive\r\nUpgrade: echo\r\n\r\n";
        client.write_all(request).await.unwrap();
        let answer = head(&mut client).await;
        assert!(answer.starts_with("HTTP/1.0 500 ") && answer.contains("content-length: 0\r\n"), "{answer}");
        assert!(tail(&mut client).await.is_empty());
        server.stop().await;
        let log = String::from_utf8(std::mem::take(&mut *lines.0.lock().unwrap())).unwrap();
        let events: Vec<_> = log.lines().filter(|line| line.contains("corten::access:")).collect();
        assert_eq!(events.len(), 1, "marker from own={from_own}: {log}");
        assert!(events[0].contains("path=\"/bare\"") && events[0].contains("status=500 bytes=0"), "{log}");
    }
}

/// A `101` whose answer no connection of Corten's sends (another server's, a test's call) is
/// logged as the app gave it, once, when that answer is dropped, with the time to the answer and
/// not to its drop.
#[cfg(feature = "log")]
#[tokio::test]
async fn access_logging_counts_a_bare_101_no_connection_of_cortens_sends() {
    let lines = Lines(Arc::new(Mutex::new(Vec::new())));
    let _logging = log_to(&lines);
    let route = get(|| async { StatusCode::SWITCHING_PROTOCOLS });
    let router = routes(Table::new().route("/bare", route)).access_log(true).router();
    let request = Request::get("/bare").header(header::HOST, "localhost").body(Body::empty()).unwrap();
    let asked = std::time::Instant::now();
    let answer = tower::ServiceExt::oneshot(router, request).await.unwrap();
    let answered = asked.elapsed();
    assert_eq!(answer.status(), StatusCode::SWITCHING_PROTOCOLS);
    let copy = answer.extensions().clone();
    drop(answer);
    assert!(!String::from_utf8_lossy(&lines.0.lock().unwrap()).contains("corten::access:"), "a copy still holds the event");
    std::thread::sleep(Duration::from_millis(20));
    drop(copy);
    let log = String::from_utf8_lossy(&lines.0.lock().unwrap()).into_owned();
    let events: Vec<_> = log.lines().filter(|line| line.contains("corten::access:")).collect();
    assert_eq!(events.len(), 1, "{log}");
    assert!(events[0].contains("path=\"/bare\"") && events[0].contains("status=101 bytes=0"), "{log}");
    // As `Duration`'s `Debug` writes it.
    let duration = events[0].split("duration=").nth(1).unwrap().split(' ').next().unwrap();
    let unit = duration.find(|c: char| c != '.' && !c.is_ascii_digit()).unwrap();
    let nanos = duration[..unit].parse::<f64>().unwrap()
        * match &duration[unit..] {
            "ns" => 1.0,
            "\u{b5}s" => 1e3,
            "ms" => 1e6,
            "s" => 1e9,
            other => panic!("{other}: {log}"),
        };
    assert!(nanos <= answered.as_nanos() as f64 + 1.0, "the answer took {answered:?}: {log}");
}

/// One access event for each `101` of a router inside a tower service, whatever that service
/// does with the request or the answer: with the status sent in its place where the connection
/// still gets the router's answer, and with the router's own where the service replaced it. Each
/// is in the span the service called the router in, as any other line is.
#[cfg(feature = "log")]
#[tokio::test]
async fn access_logging_counts_a_101_once_whatever_a_service_around_the_router_does() {
    let lines = Lines(Arc::new(Mutex::new(Vec::new())));
    let _logging = log_to(&lines);
    let switch = || get(|upgrade: Upgrade| async move { upgrade.switch(HeaderMap::new(), |_, _| async {}) });
    let bare = || get(|| async { StatusCode::SWITCHING_PROTOCOLS });
    let table = Table::new()
        .route("/kept", switch())
        .route("/replaced", switch())
        .route("/edited", switch())
        .route("/copied", bare())
        .route("/spawned", bare())
        .route("/rebuilt", bare())
        .route("/bare-replaced", bare())
        .route("/plain", get(|| async { "plain" }));
    let router = routes(table).access_log(true).router();
    let copies = Arc::new(Mutex::new(Vec::new()));
    let service = tower::service_fn({
        let copies = copies.clone();
        move |mut req: Request<Body>| {
            let (router, copies) = (router.clone(), copies.clone());
            async move {
                let path = req.uri().path().to_owned();
                if path == "/rebuilt" {
                    // Without what the connection put in them.
                    *req.extensions_mut() = ::http::Extensions::new();
                }
                let span = tracing::info_span!("service", id = 7);
                let call = tracing::Instrument::instrument(tower::ServiceExt::oneshot(router, req), span);
                let mut res = if path == "/spawned" { tokio::spawn(call).await.unwrap() } else { call.await }.unwrap();
                match path.as_str() {
                    "/replaced" | "/bare-replaced" => res = StatusCode::FORBIDDEN.into_response(),
                    "/edited" => *res.status_mut() = StatusCode::FORBIDDEN,
                    "/copied" => copies.lock().unwrap().push(res.extensions().clone()),
                    _ => {}
                }
                Ok::<_, std::convert::Infallible>(res)
            }
        }
    });
    let (connect, accepted) = mpsc::unbounded_channel();
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(crate::Server::default().serve_on(vec![Piped(accepted)], service, async {
        let _ = stopped.await;
    }));
    let plain = |path: &str, version| format!("GET {path} HTTP/{version}\r\nHost: localhost\r\n\r\n");
    for (path, request, sent, logged, bytes) in [
        ("/plain", plain("/plain", "1.1"), 200, 200, 5),
        ("/kept", ask("/kept", "echo", ""), 101, 101, 0),
        ("/replaced", ask("/replaced", "echo", ""), 403, 101, 0),
        ("/edited", ask("/edited", "echo", ""), 403, 101, 0),
        ("/copied", plain("/copied", "1.1"), 500, 500, 0),
        ("/copied", ask("/copied", "echo", ""), 500, 500, 0),
        ("/spawned", plain("/spawned", "1.1"), 500, 500, 0),
        ("/spawned", ask("/spawned", "echo", ""), 500, 500, 0),
        ("/rebuilt", plain("/rebuilt", "1.0"), 500, 500, 0),
        ("/bare-replaced", plain("/bare-replaced", "1.1"), 403, 101, 0),
        ("/bare-replaced", plain("/bare-replaced", "1.0"), 403, 101, 0),
    ] {
        let (mut client, io) = tokio::io::duplex(8192);
        connect.send(io).unwrap();
        client.write_all(request.as_bytes()).await.unwrap();
        let answer = head(&mut client).await;
        assert!(answer.split(' ').nth(1) == Some(sent.to_string().as_str()), "{path}: {answer}");
        copies.lock().unwrap().clear();
        let log = String::from_utf8(std::mem::take(&mut *lines.0.lock().unwrap())).unwrap();
        let events: Vec<_> = log.lines().filter(|line| line.contains("corten::access:")).collect();
        assert_eq!(events.len(), 1, "{path}: {log}");
        let (field, status) = (format!("path=\"{path}\""), format!("status={logged} bytes={bytes}"));
        assert!(events[0].contains(&field) && events[0].contains(&status), "{path}: {log}");
        assert!(events[0].contains("service{id=7}: corten::access:"), "{path}: outside the service's span: {log}");
        assert!(!log.contains("wire_status="), "{path}: the access event already has the status sent: {log}");
    }
    stop.send(()).unwrap();
    tokio::time::timeout(WAIT, server).await.unwrap().unwrap().unwrap();
}

#[tokio::test]
async fn a_switch_starts_only_after_a_successful_flush() {
    for send in [false, true] {
        let flush = Arc::new(Flush::default());
        flush.set(1);
        let (started, mut runs) = mpsc::unbounded_channel();
        let route = get(move |upgrade: Upgrade| {
            let started = started.clone();
            async move {
                upgrade.switch(HeaderMap::new(), move |_, _| async move {
                    started.send(()).unwrap();
                })
            }
        });
        let app = routes(Table::new().route("/switch", route)).send_timeout(Duration::from_millis(150));
        let server = Server::start(app, true, Some(flush.clone()));
        let mut client = server.client();
        client.write_all(ask("/switch", "echo", "").as_bytes()).await.unwrap();
        tokio::time::timeout(WAIT, flush.tried.notified()).await.unwrap();
        assert!(runs.try_recv().is_err(), "work started while the first flush was pending");
        flush.set(if send { 0 } else { 2 });
        if send {
            assert!(head(&mut client).await.starts_with("HTTP/1.1 101 "));
            assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), Some(()));
        } else {
            assert!(tail(&mut client).await.is_empty());
        }
        server.stop().await;
        assert_eq!(runs.recv().await, None, "failed or already used work started");
    }
}

#[tokio::test]
async fn a_stalled_switch_flush_times_out_without_starting_work() {
    let flush = Arc::new(Flush::default());
    flush.set(1);
    let (started, mut runs) = mpsc::unbounded_channel();
    let route = get(move |upgrade: Upgrade| {
        let started = started.clone();
        async move {
            upgrade.switch(HeaderMap::new(), move |_, _| async move {
                started.send(()).unwrap();
            })
        }
    });
    let app = routes(Table::new().route("/switch", route)).send_timeout(Duration::from_millis(100));
    let server = Server::start(app, true, Some(flush.clone()));
    let mut client = server.client();
    client.write_all(ask("/switch", "echo", "").as_bytes()).await.unwrap();
    tokio::time::timeout(WAIT, flush.tried.notified()).await.unwrap();
    assert!(tail(&mut client).await.is_empty());
    server.stop().await;
    assert_eq!(runs.recv().await, None);
}

/// One switch over a transport that at first takes none of the 101 (`3`: its writes wait) or
/// holds it unsent (`1`: its flush waits): whether the switch's work had started while the
/// transport waited, and everything the client then received. `/read` reads the request's body
/// first; `/switch` drops it unread.
async fn stalled_switch(own: bool, mode: u8, path: &str, fields: &str, body: &str) -> (bool, Vec<u8>) {
    let flush = Arc::new(Flush::default());
    let (started, mut runs) = mpsc::unbounded_channel();
    let route = move |read: bool| {
        let started = started.clone();
        get(move |upgrade: Upgrade, req: Request<Body>| {
            let started = started.clone();
            async move {
                if read {
                    req.into_body().collect().await.unwrap();
                }
                upgrade.switch(HeaderMap::new(), move |mut stream, _| async move {
                    started.send(()).unwrap();
                    let _ = stream.write_all(b"switched").await;
                    let _ = stream.shutdown().await;
                })
            }
        })
    };
    let table = Table::new().route("/switch", route(false)).route("/read", route(true));
    let server = Server::start(routes(table), own, Some(flush.clone()));
    let mut client = server.client();
    flush.set(mode);
    client.write_all((ask(path, "echo", fields) + body).as_bytes()).await.unwrap();
    tokio::time::timeout(WAIT, flush.tried.notified()).await.unwrap();
    // On the paused clock this returns only once no task can run (time moves only then), so the
    // sample is taken when the connection, and any work it started, waits for the transport.
    tokio::time::sleep(Duration::from_millis(50)).await;
    let early = runs.try_recv().is_ok();
    flush.set(0);
    let got = tail(&mut client).await;
    server.stop().await;
    (early, got)
}

/// The own connection starts a switch's work only once the 101 has gone through the transport,
/// whatever the request's body and however the transport waits, and answers a switch whose
/// request's end it cannot prove (a body of a length not all come) with the empty 400. hyper's
/// connection waits too for a request with no body, with a length that has all come, or with a
/// chunked body the handler read. Where the handler dropped a body hyper could not drain in its
/// one attempt (a chunked one, or one of a length whose bytes have not all come), hyper ends its
/// HTTP connection, and hands over the socket, while the 101 still waits: the work starts early,
/// and over a transport whose writes waited, the 101 hyper still held is never sent. This
/// records hyper's connection as it is (`docs/design.md#choice-own-http1`, Revisit when).
#[tokio::test(start_paused = true)]
async fn a_switch_over_a_stalled_transport_starts_after_its_101_on_the_own_connection() {
    let switched = |got: &[u8]| got.starts_with(b"HTTP/1.1 101 ") && got.ends_with(b"\r\n\r\nswitched");
    const CHUNKED: &str = "Transfer-Encoding: chunked\r\n";
    const LENGTH: &str = "Content-Length: 4\r\n";
    for (path, fields, body) in [
        ("/switch", "", ""),
        ("/switch", LENGTH, "body"),
        ("/read", CHUNKED, "4\r\nbody\r\n0\r\n\r\n"),
        ("/switch", CHUNKED, "4\r\nbody\r\n0\r\n\r\n"),
        // The handler answers with two of the four bytes come.
        ("/switch", LENGTH, "bo"),
    ] {
        let unproved = fields == LENGTH && body.len() < 4;
        for mode in [1, 3] {
            for own in [true, false] {
                let (early, got) = stalled_switch(own, mode, path, fields, body).await;
                let seen = (early, switched(&got), got == b"switched");
                let case = format!("own={own}, mode={mode}, {path} {fields:?} {body:?}: {:?}", String::from_utf8_lossy(&got));
                let expected = match (own, path == "/switch" && (fields == CHUNKED || unproved), mode) {
                    // The own connection: the empty 400, and no work.
                    (true, ..) if unproved => {
                        assert!(got.starts_with(b"HTTP/1.1 400 "), "{case}");
                        (false, false, false)
                    }
                    (true, ..) | (false, false, _) => (false, true, false),
                    // hyper: the work started while the 101 waited in the transport, behind it.
                    (false, true, 1) => (true, true, false),
                    // hyper: the work started and the 101 was never sent.
                    (false, true, _) => (true, false, true),
                };
                assert_eq!(seen, expected, "{case}");
            }
        }
    }
}

/// A switch asked for behind more requests than the own connection answers between flushes, by
/// a client that reads nothing over a pipe that holds 64 bytes. Each handler waits, so the turn's
/// count begins again and only the answer count stops the connection: at 16 answers, before it
/// reads the switch's head. When the client reads, the answers ahead come in order, then the
/// 101, and the switch's work starts only once the 101 has gone through.
#[tokio::test(start_paused = true)]
async fn a_switch_behind_sixteen_unread_answers_starts_after_them_and_its_101() {
    const AHEAD: usize = 20;
    let handled = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (started, mut runs) = mpsc::unbounded_channel();
    let count = {
        let handled = handled.clone();
        get(move || {
            let index = handled.fetch_add(1, SeqCst);
            async move {
                tokio::time::sleep(Duration::from_millis(1)).await;
                format!("{index:02}")
            }
        })
    };
    let switch = get(move |upgrade: Upgrade| {
        let started = started.clone();
        async move {
            upgrade.switch(HeaderMap::new(), move |mut stream: Stream, _: crate::Signal| async move {
                started.send(()).unwrap();
                stream.write_all(b"switched").await.unwrap();
                stream.shutdown().await.unwrap();
            })
        }
    });
    let server = Server::start(routes(Table::new().route("/count", count).route("/switch", switch)), true, None);
    let (client, io) = tokio::io::duplex(64);
    server.connect.send(io).unwrap();
    let (mut reads, mut writes) = tokio::io::split(client);
    let sent = "GET /count HTTP/1.1\r\nHost: localhost\r\n\r\n".repeat(AHEAD) + &ask("/switch", "Echo/1", "");
    let writer = tokio::spawn(async move {
        writes.write_all(sent.as_bytes()).await.unwrap();
        writes
    });
    tokio::time::sleep(Duration::from_secs(8)).await;
    assert_eq!(handled.load(SeqCst), 16, "the connection stops at 16 answers");
    assert!(runs.try_recv().is_err(), "no switch while the answers ahead wait");
    for index in 0..AHEAD {
        let answer = head(&mut reads).await;
        assert!(answer.starts_with("HTTP/1.1 200 "), "answer {index}: {answer}");
        let mut body = [0; 2];
        tokio::time::timeout(WAIT, reads.read_exact(&mut body)).await.unwrap().unwrap();
        assert_eq!(body, format!("{index:02}").as_bytes(), "the answers ahead come in order");
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(runs.try_recv().is_err(), "the work waits until its 101 has gone through");
    let switched = head(&mut reads).await;
    assert!(switched.starts_with("HTTP/1.1 101 ") && switched.len() > 64, "{switched}");
    assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), Some(()), "the work starts after its 101");
    let mut rest = Vec::new();
    tokio::time::timeout(WAIT, reads.read_to_end(&mut rest)).await.unwrap().unwrap();
    assert_eq!(rest, b"switched");
    assert_eq!(handled.load(SeqCst), AHEAD);
    drop(writer.await.unwrap());
    server.stop().await;
}

#[tokio::test]
async fn the_stream_keeps_its_permit_and_send_timeout_but_not_http_timeouts() {
    for buffered in [false, true] {
        let (failed, mut errors) = mpsc::unbounded_channel();
        let release = Arc::new(Notify::new());
        let route = get({
            let release = release.clone();
            move |upgrade: Upgrade| {
                let (failed, release) = (failed.clone(), release.clone());
                async move {
                    upgrade.switch(HeaderMap::new(), move |mut stream, _| async move {
                        assert_eq!(stream.read_u8().await.unwrap(), b'x');
                        let result: io::Result<()> = async {
                            stream.write_all(&[b'y'; 16384]).await?;
                            stream.flush().await
                        }
                        .await;
                        failed.send(result.unwrap_err().kind()).unwrap();
                        release.notified().await;
                        drop(stream);
                    })
                }
            }
        });
        let app = routes(Table::new().route("/switch", route))
            .header_timeout(Duration::from_millis(300))
            .deadline(Duration::from_millis(300))
            .send_timeout(Duration::from_millis(300))
            .max_connections(1);
        let server = Server::start(app, true, buffered.then(|| Arc::new(Flush::default())));
        let mut client = server.client();
        client.write_all(ask("/switch", "echo", "").as_bytes()).await.unwrap();
        assert!(head(&mut client).await.starts_with("HTTP/1.1 101 "));
        // Neither of the old HTTP timers ends the stream's read.
        tokio::time::sleep(Duration::from_millis(650)).await;
        client.write_all(b"x").await.unwrap();
        assert_eq!(tokio::time::timeout(WAIT, errors.recv()).await.unwrap(), Some(io::ErrorKind::TimedOut));
        let mut second = server.client();
        second.write_all(SENTINEL.as_bytes()).await.unwrap();
        assert!(tokio::time::timeout(Duration::from_millis(100), second.read_u8()).await.is_err());
        release.notify_one();
        assert!(head(&mut second).await.starts_with("HTTP/1.1 200 "));
        assert_eq!(tail(&mut second).await, b"sentinel answer");
        server.stop().await;
    }
}

#[tokio::test(start_paused = true)]
async fn every_split_or_truncation_delivers_only_bytes_past_a_whole_request() {
    let request = ask("/switch", "echo", "Transfer-Encoding: chunked\r\n");
    let framed = request.clone() + "1\r\nb\r\n0\r\nx-tail: done\r\n\r\n";
    let whole = framed.clone() + SENTINEL;
    for buffered in [false, true] {
        let (started, mut runs) = mpsc::unbounded_channel();
        let route = get(move |upgrade: Upgrade, body: Bytes| {
            let started = started.clone();
            async move {
                assert_eq!(body, "b");
                upgrade.switch(HeaderMap::new(), move |mut stream, _| async move {
                    started.send(()).unwrap();
                    let mut opaque = Vec::new();
                    stream.read_to_end(&mut opaque).await.unwrap();
                    stream.write_all(&opaque).await.unwrap();
                    stream.shutdown().await.unwrap();
                })
            }
        });
        let server =
            Server::start(routes(Table::new().route("/switch", route)), true, buffered.then(|| Arc::new(Flush::default())));
        for cut in 0..=whole.len() {
            let mut client = server.client();
            client.write_all(&whole.as_bytes()[..cut]).await.unwrap();
            tokio::time::sleep(Duration::from_millis(1)).await;
            client.write_all(&whole.as_bytes()[cut..]).await.unwrap();
            assert!(head(&mut client).await.starts_with("HTTP/1.1 101 "), "split {cut}");
            client.shutdown().await.unwrap();
            assert_eq!(tail(&mut client).await, SENTINEL.as_bytes(), "split {cut}");
            assert_eq!(runs.try_recv(), Ok(()), "split {cut}: one switch");
            assert!(runs.try_recv().is_err(), "split {cut}: a second switch");
        }
        for cut in 0..=whole.len() {
            let mut client = server.client();
            client.write_all(&whole.as_bytes()[..cut]).await.unwrap();
            if cut < framed.len() {
                client.shutdown().await.unwrap();
                let got = tail(&mut client).await;
                assert!(!got.starts_with(b"HTTP/1.1 101"), "cut {cut}: {got:?}");
                assert!(runs.try_recv().is_err(), "cut {cut}: work on an incomplete request");
            } else {
                let switched = head(&mut client).await;
                assert!(switched.starts_with("HTTP/1.1 101 "), "cut {cut}: {switched}");
                client.shutdown().await.unwrap();
                assert_eq!(tail(&mut client).await, whole.as_bytes()[framed.len()..cut]);
                assert_eq!(runs.try_recv(), Ok(()), "cut {cut}: one switch");
                assert!(runs.try_recv().is_err(), "cut {cut}: a second switch");
            }
        }
        server.stop().await;
    }
}

/// A helper's answer replaced by an ordinary one that keeps its marker, dropped by its handler,
/// or lost with a future the deadline cancelled: each is answered as HTTP, starts nothing, and
/// leaves the connection open for the next request, on both connections.
#[tokio::test]
async fn a_switch_replaced_with_its_marker_dropped_or_cancelled_leaves_the_connection_open() {
    for own in [false, true] {
        let (started, mut runs) = mpsc::unbounded_channel();
        let work = move || {
            let started = started.clone();
            move |_: Stream, _: crate::Signal| async move { started.send(()).unwrap() }
        };
        let (replaced, dropped, cancelled) = (work.clone(), work.clone(), work);
        let table = Table::new()
            .route("/replaced", get(move |upgrade: Upgrade| std::future::ready(upgrade.switch(HeaderMap::new(), replaced()))))
            .route(
                "/dropped",
                get(move |upgrade: Upgrade| {
                    drop(upgrade.switch(HeaderMap::new(), dropped()));
                    std::future::ready("dropped")
                }),
            )
            .route(
                "/cancelled",
                get(move |upgrade: Upgrade| {
                    let switch = upgrade.switch(HeaderMap::new(), cancelled());
                    async move {
                        std::future::pending::<()>().await;
                        switch
                    }
                }),
            );
        let keep_marker = |mut res: Response| {
            if res.status() != StatusCode::SWITCHING_PROTOCOLS {
                return res;
            }
            let mut replaced = (StatusCode::OK, "replaced").into_response();
            *replaced.extensions_mut() = std::mem::take(res.extensions_mut());
            replaced
        };
        let app = routes(table).deadline(Duration::from_millis(100)).layer(tower::util::MapResponseLayer::new(keep_marker));
        let server = Server::start(app, own, None);
        for (path, status, body) in [("/replaced", 200, "replaced"), ("/dropped", 200, "dropped"), ("/cancelled", 503, "")] {
            let mut client = server.client();
            client.write_all((ask(path, "echo", "") + SENTINEL).as_bytes()).await.unwrap();
            let received = tail(&mut client).await;
            let statuses: Vec<_> = super::h1_fuzz::answers(&received).iter().map(|answer| answer.status).collect();
            assert_eq!(statuses, [status, 200], "own={own}, {path}: {:?}", String::from_utf8_lossy(&received));
            let text = String::from_utf8_lossy(&received);
            assert!(text.contains(&format!("\r\n\r\n{body}")) && text.ends_with("\r\n\r\nsentinel answer"), "own={own}: {text}");
        }
        server.stop().await;
        assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), None, "own={own}: no work started");
    }
}

/// A request whose handler takes the helper twice: the second finds the offer taken and is the
/// connection's refusal, a 400, on both connections, and nothing starts.
#[tokio::test]
async fn a_second_extraction_of_the_helper_is_refused_alike() {
    let mut seen = Vec::new();
    for own in [false, true] {
        let (started, mut runs) = mpsc::unbounded_channel();
        let route = get(move |first: Upgrade, second: Option<Upgrade>| {
            let started = started.clone();
            async move {
                drop(second);
                first.switch(HeaderMap::new(), move |_, _| async move { started.send(()).unwrap() })
            }
        });
        let server = Server::start(routes(Table::new().route("/switch", route)), own, None);
        let mut client = server.client();
        client.write_all((ask("/switch", "echo", "") + SENTINEL).as_bytes()).await.unwrap();
        let received = super::h1::undated(&tail(&mut client).await);
        let statuses: Vec<_> = super::h1_fuzz::answers(&received).iter().map(|answer| answer.status).collect();
        assert_eq!(statuses, [400, 200], "own={own}: {:?}", String::from_utf8_lossy(&received));
        seen.push(received);
        server.stop().await;
        assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), None, "own={own}");
    }
    assert_eq!(seen[0], seen[1]);
}

/// The helper answers the request's `Sec-WebSocket-Version` as a layer left it; the connection
/// checks the one that came over the wire. Rewritten to another version, the helper's 426 is
/// sent; rewritten to 13 from another, the helper's 101 is the invalid 101, on both connections.
#[tokio::test]
async fn a_websocket_version_rewritten_by_a_layer_is_checked_on_the_wire() {
    for own in [false, true] {
        for (wire, rewritten, status) in [("13", "8", 426), ("8", "13", 500)] {
            let (started, mut runs) = mpsc::unbounded_channel();
            let route = get(move |upgrade: Upgrade| {
                let started = started.clone();
                async move { upgrade.websocket(move |_, _| async move { started.send(()).unwrap() }) }
            });
            let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapRequestLayer::new(
                move |mut req: Request<Body>| {
                    req.headers_mut().insert(header::SEC_WEBSOCKET_VERSION, HeaderValue::from_static(rewritten));
                    req
                },
            ));
            let server = Server::start(app, own, None);
            let mut client = server.client();
            let fields = format!("Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: {wire}\r\n");
            client.write_all(ask("/switch", "websocket", &fields).as_bytes()).await.unwrap();
            let answer = head(&mut client).await;
            assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "own={own}, {wire} as {rewritten}: {answer}");
            drop(client);
            server.stop().await;
            assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), None, "own={own}");
        }
    }
}

/// The final 101's `Connection`, as a layer leaves it: `upgrade` in any case, alone or in a
/// list, on one line or two, commits; without it, or with a `close` option anywhere, it is the
/// invalid 101. Alike on both connections, for a WebSocket and for another protocol.
#[tokio::test]
async fn the_final_101s_connection_options_in_each_spelling_and_list() {
    for own in [false, true] {
        for protocol in ["websocket", "echo"] {
            for (lines, accepted) in [
                (&["Upgrade"][..], true),
                (&["UPGRADE"], true),
                (&["keep-alive, upgrade"], true),
                (&["keep-alive", "Upgrade"], true),
                (&["upgrade, close"], false),
                (&["close", "upgrade"], false),
                (&["keep-alive"], false),
                (&[], false),
            ] {
                let (started, mut runs) = mpsc::unbounded_channel();
                let route = get(move |upgrade: Upgrade| {
                    let started = started.clone();
                    async move {
                        let run = move |_: Stream, _: crate::Signal| async move { started.send(()).unwrap() };
                        if upgrade.protocol() == "websocket" {
                            upgrade.websocket(run)
                        } else {
                            Ok(upgrade.switch(HeaderMap::new(), run))
                        }
                    }
                });
                let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(
                    move |mut res: Response| {
                        res.headers_mut().remove(header::CONNECTION);
                        for line in lines {
                            res.headers_mut().append(header::CONNECTION, HeaderValue::from_static(line));
                        }
                        res
                    },
                ));
                let server = Server::start(app, own, None);
                let mut client = server.client();
                let fields = if protocol == "websocket" { KEY } else { "" };
                client.write_all(ask("/switch", protocol, fields).as_bytes()).await.unwrap();
                let answer = head(&mut client).await;
                let case = format!("own={own}, {protocol}, {lines:?}: {answer}");
                if accepted {
                    assert!(switching_to(&answer, protocol), "{case}");
                } else {
                    assert!(answer.starts_with("HTTP/1.1 500 ") && answer.contains("connection: close\r\n"), "{case}");
                }
                assert!(tail(&mut client).await.is_empty(), "{case}");
                server.stop().await;
                assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), accepted.then_some(()), "{case}");
            }
        }
    }
}

/// A later HTTP/1.1 request on the own connection still gets an empty 500 for a helper's
/// 101 a layer made invalid, after a kept HTTP/1.0 request. No switched work starts.
#[tokio::test]
async fn an_invalid_101_after_kept_http_1_0_is_a_500_that_closes() {
    let (started, mut runs) = mpsc::unbounded_channel();
    let route = get(move |upgrade: Upgrade| {
        let started = started.clone();
        async move { upgrade.switch(HeaderMap::new(), move |_, _| async move { started.send(()).unwrap() }) }
    });
    let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(|mut res: Response| {
        if res.status() == StatusCode::SWITCHING_PROTOCOLS {
            res.headers_mut().insert(header::UPGRADE, HeaderValue::from_static("not-offered"));
        }
        res
    }));
    let server = Server::start(app, true, None);
    let mut client = server.client();
    client.write_all(b"GET /sentinel HTTP/1.0\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n").await.unwrap();
    assert!(head(&mut client).await.starts_with("HTTP/1.0 200 "));
    let mut body = [0; b"sentinel answer".len()];
    tokio::time::timeout(WAIT, client.read_exact(&mut body)).await.unwrap().unwrap();
    client.write_all((ask("/switch", "echo", "") + SENTINEL).as_bytes()).await.unwrap();
    let refused = head(&mut client).await;
    assert!(refused.starts_with("HTTP/1.1 500 ") && refused.contains("connection: close\r\n"), "{refused}");
    assert!(tail(&mut client).await.is_empty(), "the connection closes behind the 500");
    server.stop().await;
    assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), None);
}

/// Exactly one access event for a switch on either connection, with connection data and
/// without. On the own connection, a kept HTTP/1.0 request comes before the HTTP/1.1 switch.
#[cfg(feature = "log")]
#[tokio::test]
async fn access_logging_counts_a_switch_once_on_each_connection() {
    let lines = Lines(Arc::new(Mutex::new(Vec::new())));
    let _logging = log_to(&lines);
    let (mut expected, mut switches) = (0, 0);
    for (own, data) in [(false, false), (false, true), (true, false), (true, true)] {
        let route = get(|upgrade: Upgrade| async move { upgrade.switch(HeaderMap::new(), |_, _| async {}) });
        let app = routes(Table::new().route("/switch", route)).access_log(true).test_connection(own);
        let (connect, accepted) = mpsc::unbounded_channel();
        let (stop, stopped) = oneshot::channel::<()>();
        let stopped = async {
            let _ = stopped.await;
        };
        let task = if data {
            let wrap = |io| std::future::ready(Ok::<_, std::convert::Infallible>((io, crate::ConnectionInfo("data"))));
            tokio::spawn(crate::app::run(vec![Piped(accepted)], wrap, app, stopped))
        } else {
            tokio::spawn(crate::app::run(vec![Piped(accepted)], crate::app::plain, app, stopped))
        };
        let (mut client, server) = tokio::io::duplex(8192);
        connect.send(server).unwrap();
        if own {
            client.write_all(b"GET /sentinel HTTP/1.0\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n").await.unwrap();
            assert!(head(&mut client).await.starts_with("HTTP/1.0 200 "));
            let mut body = [0; b"sentinel answer".len()];
            tokio::time::timeout(WAIT, client.read_exact(&mut body)).await.unwrap().unwrap();
            expected += 1;
        }
        client.write_all(ask("/switch", "echo", "").as_bytes()).await.unwrap();
        assert!(head(&mut client).await.starts_with("HTTP/1.1 101 "), "own={own}, data={data}");
        assert!(tail(&mut client).await.is_empty());
        stop.send(()).unwrap();
        tokio::time::timeout(WAIT, task).await.unwrap().unwrap().unwrap();
        expected += 1;
        switches += 1;
        let log = String::from_utf8_lossy(&lines.0.lock().unwrap()).into_owned();
        let events: Vec<_> = log.lines().filter(|line| line.contains("corten::access:")).collect();
        assert_eq!(events.len(), expected, "own={own}, data={data}: {log}");
        let switched: Vec<_> = events.iter().filter(|line| line.contains("path=\"/switch\"")).collect();
        assert_eq!(switched.len(), switches, "own={own}, data={data}: {log}");
        assert!(switched.iter().all(|line| line.contains("status=101 bytes=0")), "{log}");
    }
}

/// Which refusal an answer that fails more than one check gets. A 101 that does not carry this
/// request's switch is the empty 500 even to a request whose client still waits for `100
/// Continue`, on both connections; only a valid switch there is the own connection's 400 (its
/// request's end cannot be proved), where hyper's connection sends the 101. A `CONNECT` is
/// refused by its method on the own connection whatever its answer carries: a 101 with a
/// helper's marker is the 501, where hyper's connection answers it as the invalid 101, the 500.
#[tokio::test]
async fn a_switch_is_checked_before_its_request_end_and_a_connect_before_both() {
    const WAITING: &str = "Content-Length: 4\r\nExpect: 100-continue\r\n";
    let markers = kept_markers().await;
    for own in [false, true] {
        for (from_own, marker) in &markers {
            let marker = marker.clone();
            let bare = crate::router::any(|| async {
                (StatusCode::SWITCHING_PROTOCOLS, [("connection", "upgrade"), ("upgrade", "echo")], "")
            });
            let app = routes(Table::new().route("/bare", bare))
                .connect(|_: Connect| async { StatusCode::SWITCHING_PROTOCOLS }, ())
                .layer(tower::util::MapResponseLayer::new(move |mut res: Response| {
                    *res.extensions_mut() = marker.clone();
                    res
                }));
            let server = Server::start(app, own, None);
            let connect = "CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n".to_owned();
            for (request, status) in [(ask("/bare", "echo", WAITING), 500), (connect, 501)] {
                let mut client = server.client();
                client.write_all(request.as_bytes()).await.unwrap();
                let answer = head(&mut client).await;
                let case = format!("own={own}, marker from own={from_own}, {request:?}: {answer}");
                assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")) && answer.contains("connection: close\r\n"), "{case}");
                assert!(tail(&mut client).await.is_empty(), "{case}");
            }
            server.stop().await;
        }
        let (started, mut runs) = mpsc::unbounded_channel();
        let route = get(move |upgrade: Upgrade| {
            let started = started.clone();
            async move { upgrade.switch(HeaderMap::new(), move |_, _| async move { started.send(()).unwrap() }) }
        });
        let server = Server::start(routes(Table::new().route("/switch", route)), own, None);
        let mut client = server.client();
        client.write_all(ask("/switch", "echo", WAITING).as_bytes()).await.unwrap();
        let answer = head(&mut client).await;
        let status = if own { 400 } else { 101 };
        assert!(answer.starts_with(&format!("HTTP/1.1 {status} ")), "own={own}: {answer}");
        assert!(tail(&mut client).await.is_empty(), "own={own}");
        server.stop().await;
        assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), (!own).then_some(()), "own={own}");
    }
}

/// A committed helper 101 to which a layer gave a body of a known size and a `Content-Length`,
/// or a `Transfer-Encoding`, goes without them (RFC 9110 15.2.2): its bytes on the wire are the
/// same on both connections, and the work runs behind it.
#[tokio::test]
async fn a_committed_101_goes_without_a_body_or_framing_alike_on_both_connections() {
    for (name, value) in [(header::CONTENT_LENGTH, "3"), (header::TRANSFER_ENCODING, "chunked")] {
        let mut seen = Vec::new();
        for own in [false, true] {
            let route = get(|upgrade: Upgrade| async move {
                upgrade.switch(HeaderMap::new(), |mut stream, _| async move {
                    stream.write_all(b"switched").await.unwrap();
                    stream.shutdown().await.unwrap();
                })
            });
            let framing = name.clone();
            let app = routes(Table::new().route("/switch", route)).layer(tower::util::MapResponseLayer::new(
                move |mut res: Response| {
                    if res.status() == StatusCode::SWITCHING_PROTOCOLS {
                        res.headers_mut().insert(framing.clone(), HeaderValue::from_static(value));
                        *res.body_mut() = Body::from("bad");
                    }
                    res
                },
            ));
            let server = Server::start(app, own, None);
            let mut client = server.client();
            client.write_all(ask("/switch", "echo", "").as_bytes()).await.unwrap();
            let received = super::h1::undated(&tail(&mut client).await);
            let text = String::from_utf8_lossy(&received).into_owned();
            let case = format!("own={own}, {name}: {text:?}");
            assert!(text.starts_with("HTTP/1.1 101 ") && text.ends_with("\r\n\r\nswitched"), "{case}");
            assert!(!text.contains("content-length:") && !text.contains("transfer-encoding:"), "{case}");
            seen.push(received);
            server.stop().await;
        }
        assert_eq!(seen[0], seen[1], "{name}");
    }
}

/// A request layer that removes the request's `Connection`, and the `upgrade` option with it,
/// before the helper is taken leaves no switch to take, on both connections: `Upgrade` refuses
/// the request with 400 and `Option<Upgrade>` is `None`; nothing starts, and the connection goes
/// on to the next request.
#[tokio::test]
async fn a_request_layer_that_removes_the_upgrade_option_leaves_no_switch_to_take() {
    let mut seen = Vec::new();
    for own in [false, true] {
        let (started, mut runs) = mpsc::unbounded_channel();
        let work = move || {
            let started = started.clone();
            move |_: Stream, _: crate::Signal| async move { started.send(()).unwrap() }
        };
        let (required, optional) = (work.clone(), work);
        let table = Table::new()
            .route("/required", get(move |upgrade: Upgrade| std::future::ready(upgrade.switch(HeaderMap::new(), required()))))
            .route(
                "/optional",
                get(move |upgrade: Option<Upgrade>| {
                    let answer = match upgrade {
                        Some(upgrade) => upgrade.switch(HeaderMap::new(), optional()).into(),
                        None => crate::upgrade::SwitchOr::Answer("not asked"),
                    };
                    std::future::ready(Ok::<_, crate::Error>(answer))
                }),
            );
        let app = routes(table).layer(tower::util::MapRequestLayer::new(|mut req: Request<Body>| {
            req.headers_mut().remove(header::CONNECTION);
            req
        }));
        let server = Server::start(app, own, None);
        for (path, status) in [("/required", 400), ("/optional", 200)] {
            let mut client = server.client();
            client.write_all((ask(path, "echo", "") + SENTINEL).as_bytes()).await.unwrap();
            let received = super::h1::undated(&tail(&mut client).await);
            let text = String::from_utf8_lossy(&received).into_owned();
            let statuses: Vec<_> = super::h1_fuzz::answers(&received).iter().map(|answer| answer.status).collect();
            assert_eq!(statuses, [status, 200], "own={own}, {path}: {text:?}");
            assert_eq!(text.contains("\r\n\r\nnot asked"), path == "/optional", "own={own}, {path}: {text:?}");
            assert!(text.ends_with("\r\n\r\nsentinel answer"), "own={own}, {path}: {text:?}");
            if own {
                assert_eq!(received, seen.remove(0), "{path}");
            } else {
                seen.push(received);
            }
        }
        server.stop().await;
        assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), None, "own={own}");
    }
}

/// A switch that is exactly request 17 behind sixteen answers whose flush is blocked, on the own
/// connection: its head is not parsed, nor its handler run, until the sixteen answers have gone.
/// Then they come in order, then its 101, and its work starts behind that.
#[tokio::test(start_paused = true)]
async fn a_switch_as_request_seventeen_waits_for_the_blocked_flush_of_sixteen_answers() {
    switch_after_sixteen_answers(false).await;
}

// Include kept HTTP/1.0 answers in the same count, with a 1.0 reply immediately before the 101.
#[tokio::test(start_paused = true)]
async fn a_switch_as_request_seventeen_waits_for_mixed_version_answers() {
    switch_after_sixteen_answers(true).await;
}

async fn switch_after_sixteen_answers(mixed: bool) {
    use crate::h1::PARSED;
    use std::sync::atomic::AtomicUsize;
    let flush = Arc::new(Flush::default());
    flush.set(1);
    let (handled, asked) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (started, mut runs) = mpsc::unbounded_channel();
    let count = {
        let handled = handled.clone();
        get(move || {
            let index = handled.fetch_add(1, SeqCst);
            async move {
                tokio::time::sleep(Duration::from_millis(1)).await;
                format!("{index:02}")
            }
        })
    };
    let switch = {
        let asked = asked.clone();
        get(move |upgrade: Upgrade| {
            asked.fetch_add(1, SeqCst);
            let started = started.clone();
            async move {
                upgrade.switch(HeaderMap::new(), move |mut stream: Stream, _: crate::Signal| async move {
                    started.send(()).unwrap();
                    stream.write_all(b"switched").await.unwrap();
                    stream.shutdown().await.unwrap();
                })
            }
        })
    };
    PARSED.set(0);
    let table = Table::new().route("/count", count).route("/switch", switch);
    let server = Server::start(routes(table), true, Some(flush.clone()));
    let mut client = server.client();
    let is_http10 = |index| mixed && index % 2 == 1;
    let mut sent = String::new();
    for index in 0..16 {
        sent.push_str(if is_http10(index) {
            "GET /count HTTP/1.0\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n"
        } else {
            "GET /count HTTP/1.1\r\nHost: localhost\r\n\r\n"
        });
    }
    sent.push_str(&ask("/switch", "echo", ""));
    client.write_all(sent.as_bytes()).await.unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let state = || (PARSED.get(), handled.load(SeqCst), asked.load(SeqCst));
    assert_eq!(state(), (16, 16, 0), "head seventeen waits for the flush of sixteen answers");
    assert!(tokio::time::timeout(Duration::from_millis(100), client.read_u8()).await.is_err(), "nothing has gone");
    assert!(runs.try_recv().is_err());
    flush.set(0);
    for index in 0..16 {
        let answer = head(&mut client).await;
        let status = if is_http10(index) { "HTTP/1.0 200 " } else { "HTTP/1.1 200 " };
        assert!(answer.starts_with(status), "answer {index}: {answer}");
        if is_http10(index) {
            assert!(answer.contains("\r\nconnection: keep-alive\r\n"), "answer {index}: {answer}");
        }
        let mut body = [0; 2];
        tokio::time::timeout(WAIT, client.read_exact(&mut body)).await.unwrap().unwrap();
        assert_eq!(body, format!("{index:02}").as_bytes(), "the answers come in order");
    }
    let switched = head(&mut client).await;
    assert!(switching_to(&switched, "echo"), "{switched}");
    assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), Some(()), "the work starts after its 101");
    assert_eq!(tail(&mut client).await, b"switched");
    assert_eq!(state(), (17, 16, 1));
    server.stop().await;
}

/// A switch behind a request whose body is still being read, by a task its handler left it to,
/// when that request's answer is finished (`poll_behind`), on the own connection: the answer
/// goes out while the body waits, the switch is read behind the body's end, its 101 follows,
/// and the work starts behind it with the bytes after the switch's request.
#[tokio::test(start_paused = true)]
async fn a_switch_behind_a_body_still_being_read_starts_after_that_body_and_its_answer() {
    use std::sync::atomic::AtomicUsize;
    let (read, mut bodies) = mpsc::unbounded_channel();
    let (started, mut runs) = mpsc::unbounded_channel();
    let asked = Arc::new(AtomicUsize::new(0));
    let hold = crate::router::any(move |req: Request<Body>| {
        let read = read.clone();
        tokio::spawn(async move { read.send(req.into_body().collect().await.unwrap().to_bytes()).unwrap() });
        std::future::ready("held")
    });
    let switch = {
        let asked = asked.clone();
        get(move |upgrade: Upgrade| {
            asked.fetch_add(1, SeqCst);
            let started = started.clone();
            async move {
                upgrade.switch(HeaderMap::new(), move |mut stream: Stream, _: crate::Signal| async move {
                    started.send(()).unwrap();
                    let mut first = [0; 5];
                    stream.read_exact(&mut first).await.unwrap();
                    stream.write_all(&first).await.unwrap();
                    stream.shutdown().await.unwrap();
                })
            }
        })
    };
    let server = Server::start(routes(Table::new().route("/hold", hold).route("/switch", switch)), true, None);
    let mut client = server.client();
    client.write_all(b"POST /hold HTTP/1.1\r\nHost: localhost\r\nContent-Length: 4\r\n\r\nbo").await.unwrap();
    let answer = head(&mut client).await;
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    let mut body = [0; 4];
    tokio::time::timeout(WAIT, client.read_exact(&mut body)).await.unwrap().unwrap();
    assert_eq!(&body, b"held", "the answer goes out while its request's body waits");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(bodies.try_recv().is_err(), "the body has not ended");
    client.write_all((String::from("dy") + &ask("/switch", "echo", "") + "\0tail").as_bytes()).await.unwrap();
    assert_eq!(tokio::time::timeout(WAIT, bodies.recv()).await.unwrap().unwrap(), "body");
    let switched = head(&mut client).await;
    assert!(switching_to(&switched, "echo"), "{switched}");
    assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), Some(()));
    assert_eq!(tail(&mut client).await, b"\0tail");
    assert_eq!(asked.load(SeqCst), 1);
    server.stop().await;
}

/// A refused switch (the empty 500) and a `CONNECT` (the 501) as the sixteenth answer behind a
/// blocked flush, on the own connection: its head is parsed and its handler run while the fifteen
/// answers before it wait, and it closes, so the request behind it is never read; once the flush
/// goes, the fifteen answers and the refusal come in order, and nothing more. The refusal takes
/// the ordinary path, which counts it as any answer, but no test can see that count: a refusal
/// closes the connection, so no head is parsed and no handler run behind it, counted or not.
#[tokio::test(start_paused = true)]
async fn a_refused_switch_or_a_connect_as_the_sixteenth_answer_goes_in_order_and_closes() {
    use crate::h1::PARSED;
    use std::sync::atomic::AtomicUsize;
    let connect = "CONNECT localhost:443 HTTP/1.1\r\nHost: localhost\r\n\r\n".to_owned();
    for (refused, status) in [(ask("/bad", "echo", ""), 500), (connect, 501)] {
        let flush = Arc::new(Flush::default());
        flush.set(1);
        let handled = Arc::new(AtomicUsize::new(0));
        let count = {
            let handled = handled.clone();
            get(move || {
                handled.fetch_add(1, SeqCst);
                async move {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                    "counted"
                }
            })
        };
        let bad = get(|upgrade: Upgrade| async move {
            upgrade.switch(HeaderMap::new(), |_, _| async {}).header(header::UPGRADE, HeaderValue::from_static("not-offered"))
        });
        let table = Table::new().route("/count", count).route("/bad", bad);
        PARSED.set(0);
        let app = routes(table).connect(|_: Connect| async { StatusCode::SWITCHING_PROTOCOLS }, ());
        let server = Server::start(app, true, Some(flush.clone()));
        let mut client = server.client();
        let sent = "GET /count HTTP/1.1\r\nHost: localhost\r\n\r\n".repeat(15) + &refused + SENTINEL;
        client.write_all(sent.as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!((PARSED.get(), handled.load(SeqCst)), (16, 15), "{status}");
        assert!(tokio::time::timeout(Duration::from_millis(100), client.read_u8()).await.is_err(), "nothing has gone");
        flush.set(0);
        let received = tail(&mut client).await;
        let statuses: Vec<_> = super::h1_fuzz::answers(&received).iter().map(|answer| answer.status).collect();
        let mut expected = vec![200; 15];
        expected.push(status);
        assert_eq!(statuses, expected, "{:?}", String::from_utf8_lossy(&received));
        assert!(received.ends_with(b"\r\n\r\n"), "the refusal is the last of it, and empty");
        assert_eq!(PARSED.get(), 16, "{status}: the request behind the refusal is never read");
        server.stop().await;
    }
}

/// A switch behind three answers of 6 KiB, the third of which crosses the 16 KiB the own
/// connection holds before it must write, over a transport whose writes all wait, with the whole
/// pipeline arrived: the connection waits for the three answers to go before it parses the
/// switch's head, so the switch's handler is not run while they wait (below the threshold, with
/// three answers counted of sixteen, it would be). Once the transport takes writes, the answers
/// and the 101 go in order, and the work starts behind them.
#[tokio::test(start_paused = true)]
async fn a_switch_behind_answers_past_the_write_threshold_is_not_read_until_they_go() {
    use crate::h1::{FLUSH_AT, PARSED};
    use std::sync::atomic::AtomicUsize;
    const PIECE: usize = 6 * 1024;
    const { assert!(2 * PIECE < FLUSH_AT && 3 * PIECE >= FLUSH_AT, "the third answer crosses the threshold") };
    let flush = Arc::new(Flush::default());
    flush.set(3);
    let (handled, asked) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (started, mut runs) = mpsc::unbounded_channel();
    let big = {
        let handled = handled.clone();
        get(move || {
            handled.fetch_add(1, SeqCst);
            async { "x".repeat(PIECE) }
        })
    };
    let switch = {
        let asked = asked.clone();
        get(move |upgrade: Upgrade| {
            asked.fetch_add(1, SeqCst);
            let started = started.clone();
            async move {
                upgrade.switch(HeaderMap::new(), move |mut stream: Stream, _: crate::Signal| async move {
                    started.send(()).unwrap();
                    stream.write_all(b"switched").await.unwrap();
                    stream.shutdown().await.unwrap();
                })
            }
        })
    };
    PARSED.set(0);
    let server = Server::start(routes(Table::new().route("/big", big).route("/switch", switch)), true, Some(flush.clone()));
    let mut client = server.client();
    // The pipe holds 8 KiB, so the whole pipeline is taken in this one write.
    let sent = "GET /big HTTP/1.1\r\nHost: localhost\r\n\r\n".repeat(3) + &ask("/switch", "echo", "");
    client.write_all(sent.as_bytes()).await.unwrap();
    tokio::time::timeout(WAIT, flush.tried.notified()).await.unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let state = || (PARSED.get(), handled.load(SeqCst), asked.load(SeqCst));
    assert_eq!(state(), (3, 3, 0), "the switch's head waits for the answers past the threshold");
    assert!(tokio::time::timeout(Duration::from_millis(100), client.read_u8()).await.is_err(), "nothing has gone");
    assert!(runs.try_recv().is_err(), "no work while the answers ahead wait");
    flush.set(0);
    for index in 0..3 {
        let answer = head(&mut client).await;
        assert!(answer.starts_with("HTTP/1.1 200 "), "answer {index}: {answer}");
        let mut body = vec![0; PIECE];
        tokio::time::timeout(WAIT, client.read_exact(&mut body)).await.unwrap().unwrap();
        assert!(body.iter().all(|byte| *byte == b'x'), "answer {index}");
    }
    let switched = head(&mut client).await;
    assert!(switching_to(&switched, "echo"), "{switched}");
    assert_eq!(tokio::time::timeout(WAIT, runs.recv()).await.unwrap(), Some(()), "the work starts after its 101");
    assert_eq!(tail(&mut client).await, b"switched");
    assert_eq!(state(), (4, 3, 1));
    server.stop().await;
}
