//! Fixed response-side outcomes on each connection where the differential gate has no fixture.

use super::h1::{several, undated};
use super::h1_fuzz::{count_panics, serve_app, Piped, Sent, PANICS};
use super::*;
use bytes::Bytes;
use futures_util::{stream, StreamExt};
use std::future::{pending, ready};
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader, DuplexStream, ReadBuf};
use tokio::sync::Notify;

const BOTH: [bool; 2] = [false, true];
const PIPE: usize = 64 * 1024;
const HEAD_LIMIT: usize = 32 * 1024;
// Less than the app's timeouts: closure must come from the case, not an idle server timeout.
const SOON: Duration = Duration::from_secs(1);
const BEFORE: &str = "GET /before HTTP/1.1\r\nhost: localhost\r\n\r\n";
const CASE: &str = "GET /case HTTP/1.1\r\nhost: localhost\r\n\r\n";
const AFTER: &str = "GET /after HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n";

type Ledger = Arc<Mutex<Vec<&'static str>>>;

fn reply(tag: &'static str, body: Body) -> Response {
    Response::builder().header("x-reply-tag", tag).body(body).unwrap()
}

fn app(ran: &Ledger, case: impl Fn() -> Response + Clone + Send + Sync + 'static) -> App {
    let record = |tag, answer: fn(&'static str) -> Response| {
        let ran = ran.clone();
        move || {
            ran.lock().unwrap().push(tag);
            ready(answer(tag))
        }
    };
    let tagged = |tag| reply(tag, Body::from(tag));
    let case = {
        let ran = ran.clone();
        move || {
            ran.lock().unwrap().push("case");
            ready(case())
        }
    };
    App::new(Routes::from(
        Table::new()
            .route("/before", get(record("before", tagged)))
            .route("/case", get(case))
            .route("/after", get(record("after", tagged))),
    ))
}

fn connect(app: App, own: bool, capacity: usize) -> DuplexStream {
    let (client, io) = tokio::io::duplex(capacity);
    serve_app(app, own, HEAD_LIMIT).send(io).unwrap();
    client
}

fn unknown(pieces: impl stream::Stream<Item = io::Result<Bytes>> + Send + 'static) -> Body {
    let body = Body::from_stream(pieces);
    assert_eq!(http_body::Body::size_hint(&body).exact(), None);
    body
}

fn sized(body: Body, length: &'static str) -> Response {
    let mut response = reply("case", body);
    response.headers_mut().insert(header::CONTENT_LENGTH, http::HeaderValue::from_static(length));
    response
}

/// Checks a complete head and consumes exactly that head, not whatever bytes follow it.
fn framed<'a>(wire: &'a [u8], tag: &str, framing: (&str, &[u8])) -> &'a [u8] {
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut head = httparse::Response::new(&mut headers);
    let httparse::Status::Complete(at) = head.parse(wire).unwrap() else { panic!("incomplete {tag} head") };
    assert_eq!((head.version, head.code, head.reason), (Some(1), Some(200), Some("OK")), "{tag}");
    let named = |name| head.headers.iter().filter(move |line| line.name.eq_ignore_ascii_case(name)).map(|line| line.value);
    assert!(named("x-reply-tag").eq([tag.as_bytes()]), "wrong reply tag: {head:?}");
    let mut frames = head
        .headers
        .iter()
        .filter(|line| line.name.eq_ignore_ascii_case("content-length") || line.name.eq_ignore_ascii_case("transfer-encoding"));
    let line = frames.next().expect("a framing header");
    assert!(
        line.name.eq_ignore_ascii_case(framing.0) && line.value == framing.1 && frames.next().is_none(),
        "wrong framing: {head:?}"
    );
    &wire[at..]
}

fn tagged<'a>(wire: &'a [u8], tag: &str) -> &'a [u8] {
    let length = tag.len().to_string();
    framed(wire, tag, ("content-length", length.as_bytes())).strip_prefix(tag.as_bytes()).expect("whole tagged reply")
}

async fn head(client: &mut BufReader<DuplexStream>) -> Vec<u8> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let n = tokio::time::timeout(SOON, client.read_until(b'\n', &mut head)).await.expect("response head").unwrap();
        assert!(n > 0, "closed inside the response head");
    }
    head
}

async fn eof(client: &mut (impl AsyncRead + Unpin)) -> Vec<u8> {
    let mut bytes = Vec::new();
    tokio::time::timeout(SOON, client.read_to_end(&mut bytes)).await.expect("connection closes").unwrap();
    bytes
}

#[tokio::test(start_paused = true)]
async fn a_short_response_ends_at_its_clean_eof_without_dispatching_behind_it() {
    let mut replies = Vec::new();
    for own in BOTH {
        let ran = Ledger::default();
        let (release, ended) = (Arc::new(Notify::new()), Arc::new(AtomicUsize::new(0)));
        let case = {
            let (release, ended) = (release.clone(), ended.clone());
            move || {
                let (release, ended) = (release.clone(), ended.clone());
                let end = stream::once(async move {
                    release.notified().await;
                    ended.fetch_add(1, Relaxed);
                    None
                })
                .filter_map(ready);
                let piece = stream::iter([Ok(Bytes::from_static(b"short"))]);
                sized(unknown(piece.chain(end)), "8")
            }
        };
        let mut client = BufReader::new(connect(app(&ran, case), own, PIPE));
        client.get_mut().write_all([BEFORE, CASE, AFTER].concat().as_bytes()).await.unwrap();
        let mut wire = head(&mut client).await;
        let mut before = [0; 6];
        tokio::time::timeout(SOON, client.read_exact(&mut before)).await.unwrap().unwrap();
        wire.extend_from_slice(&before);
        assert!(tagged(&wire, "before").is_empty());
        let mut partial = head(&mut client).await;
        let mut piece = [0; 5];
        tokio::time::timeout(SOON, client.read_exact(&mut piece)).await.unwrap().unwrap();
        partial.extend_from_slice(&piece);
        assert_eq!(framed(&partial, "case", ("content-length", b"8")), b"short");
        assert_eq!(ended.load(Relaxed), 0, "the prefix went before the producer ended");
        release.notify_one();
        assert!(eof(&mut client).await.is_empty(), "own: {own}; no padding or following reply");
        assert_eq!(ended.load(Relaxed), 1, "own: {own}; the producer ended cleanly");
        assert_eq!(*ran.lock().unwrap(), ["before", "case"], "own: {own}");
        wire.extend(partial);
        replies.push(undated(&wire));
    }
    assert_eq!(replies[0], replies[1]);
}

#[tokio::test(start_paused = true)]
async fn a_long_response_is_cut_at_its_declared_length_and_the_connection_is_reused() {
    let mut replies = Vec::new();
    for own in BOTH {
        let ran = Ledger::default();
        let polled = Arc::new(AtomicUsize::new(0));
        let case = {
            let polled = polled.clone();
            move || {
                let polled = polled.clone();
                let pieces = [b"ab".as_slice(), b"cdeEXCESS", b"never polled"];
                let pieces = stream::iter(pieces).map(move |piece| {
                    polled.fetch_add(1, Relaxed);
                    Ok(Bytes::from_static(piece))
                });
                sized(unknown(pieces), "5")
            }
        };
        let mut client = connect(app(&ran, case), own, PIPE);
        client.write_all([BEFORE, CASE, AFTER].concat().as_bytes()).await.unwrap();
        let wire = eof(&mut client).await;
        let rest = framed(tagged(&wire, "before"), "case", ("content-length", b"5"));
        assert!(tagged(rest.strip_prefix(b"abcde").expect("exactly the declared data"), "after").is_empty());
        assert_eq!(polled.load(Relaxed), 2, "own: {own}; reached the frame crossing the limit, but no further");
        assert_eq!(*ran.lock().unwrap(), ["before", "case", "after"], "own: {own}");
        replies.push(undated(&wire));
    }
    assert_eq!(replies[0], replies[1]);
}

#[tokio::test(start_paused = true)]
async fn a_short_final_frame_does_not_dispatch_the_request_behind_it() {
    struct Final(Option<Bytes>);

    impl http_body::Body for Final {
        type Data = Bytes;
        type Error = io::Error;

        fn poll_frame(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<io::Result<http_body::Frame<Bytes>>>> {
            Poll::Ready(self.0.take().map(|bytes| Ok(http_body::Frame::data(bytes))))
        }

        fn is_end_stream(&self) -> bool {
            self.0.is_none()
        }
    }

    for own in BOTH {
        let ran = Ledger::default();
        let app = app(&ran, || sized(Body::new(Final(Some(Bytes::from_static(b"short")))), "8"));
        let mut client = connect(app, own, PIPE);
        client.write_all([CASE, AFTER].concat().as_bytes()).await.unwrap();
        let wire = eof(&mut client).await;
        if own {
            assert_eq!(framed(&wire, "case", ("content-length", b"8")), b"short");
        } else {
            assert!(wire.is_empty(), "hyper refuses before flushing the answer");
        }
        assert_eq!(*ran.lock().unwrap(), ["case"], "own: {own}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_101_without_a_switch_closes_even_if_hyper_omits_the_close_header() {
    for own in BOTH {
        let ran = Ledger::default();
        let app = app(&ran, || Response::builder().status(StatusCode::SWITCHING_PROTOCOLS).body(Body::empty()).unwrap());
        let mut client = connect(app, own, PIPE);
        client.write_all(b"GET /case HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
        client.write_all(AFTER.as_bytes()).await.unwrap();
        let wire = eof(&mut client).await;
        let mut headers = [httparse::EMPTY_HEADER; 16];
        let mut head = httparse::Response::new(&mut headers);
        assert_eq!(head.parse(&wire), Ok(httparse::Status::Complete(wire.len())));
        assert_eq!((head.version, head.code), (Some(1), Some(101)));
        let connection = head.headers.iter().filter(|field| field.name.eq_ignore_ascii_case("connection"));
        assert!(connection.map(|field| field.value).eq(own.then_some(b"close".as_slice())));
        assert_eq!(*ran.lock().unwrap(), ["case"], "own: {own}");
    }
}

#[tokio::test(start_paused = true)]
async fn an_unsendable_response_head_leaves_the_previous_reply_whole() {
    count_panics();
    for (name, headers) in [
        ("invalid length", &[("content-length", "five")][..]),
        ("length then coding", &[("content-length", "5"), ("transfer-encoding", "chunked")]),
        ("coding then length", &[("transfer-encoding", "chunked"), ("content-length", "5")]),
    ] {
        let mut replies = Vec::new();
        for own in BOTH {
            let ran = Ledger::default();
            let polled = Arc::new(AtomicUsize::new(0));
            let case = {
                let polled = polled.clone();
                move || {
                    let polled = polled.clone();
                    let body = unknown(stream::once(async move {
                        polled.fetch_add(1, Relaxed);
                        Ok(Bytes::from_static(b"five!"))
                    }));
                    let mut response = reply("case", body);
                    for (name, value) in headers {
                        response.headers_mut().append(*name, http::HeaderValue::from_static(value));
                    }
                    response
                }
            };
            let panics = PANICS.get();
            let mut client = connect(app(&ran, case), own, PIPE);
            client.write_all([BEFORE, CASE, AFTER].concat().as_bytes()).await.unwrap();
            let wire = eof(&mut client).await;
            assert!(tagged(&wire, "before").is_empty(), "{name}, own: {own}; no part of the refused head");
            assert_eq!(polled.load(Relaxed), 0, "{name}, own: {own}; refused before the body");
            assert_eq!(*ran.lock().unwrap(), ["before", "case"], "{name}, own: {own}");
            assert_eq!(PANICS.get(), panics, "{name}, own: {own}; a refusal is not a panic");
            replies.push(undated(&wire));
        }
        assert_eq!(replies[0], replies[1], "{name}");
    }
}

/// An IO that counts the times it is shut down, and passes everything on.
struct Shut {
    io: DuplexStream,
    shut: Arc<AtomicUsize>,
}

impl AsyncRead for Shut {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_read(cx, buf)
    }
}

impl AsyncWrite for Shut {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.io).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let shut = Pin::new(&mut self.io).poll_shutdown(cx);
        if shut.is_ready() {
            self.shut.fetch_add(1, Relaxed);
        }
        shut
    }
}

/// An event's level, target and message (for watch and access events, with their fields but `duration`).
type Line = (tracing::Level, String, String);

/// What this thread logs at `warn` and `error`, and at any level from `corten::watch` and
/// `corten::access`.
#[derive(Clone, Default)]
struct Logged(Arc<Mutex<Vec<Line>>>);

impl tracing::Subscriber for Logged {
    fn register_callsite(&self, _: &'static tracing::Metadata<'static>) -> tracing::subscriber::Interest {
        tracing::subscriber::Interest::sometimes()
    }

    fn enabled(&self, meta: &tracing::Metadata<'_>) -> bool {
        matches!(*meta.level(), tracing::Level::ERROR | tracing::Level::WARN)
            || matches!(meta.target(), "corten::watch" | "corten::access")
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        /// The message, and the other fields but `duration`, which differs between runs.
        #[derive(Default)]
        struct Message(String, String);
        impl tracing::field::Visit for Message {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                match field.name() {
                    "message" => self.0 = format!("{value:?}"),
                    "duration" => {}
                    name => self.1 += &format!(" {name}={value:?}"),
                }
            }
        }
        let mut message = Message::default();
        event.record(&mut message);
        let meta = event.metadata();
        let Message(mut line, fields) = message;
        if matches!(meta.target(), "corten::access" | "corten::watch") {
            line += &fields;
        }
        self.0.lock().unwrap().push((*meta.level(), meta.target().to_owned(), line));
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}

/// An answer marked with a version HTTP/1.1 cannot say (HTTP/3, HTTP/0.9) panicked hyper's
/// connection task, and Corten's own connection refused it. On both connections, compare ordinary
/// replies and a `101` from Corten's helper. On hyper alone, also compare a raw `101`. A successful
/// `CONNECT` opens a tunnel on hyper and becomes an empty, closing `501` on the own connection.
/// In each case the HTTP/3 and HTTP/0.9 markers give the same bytes, transport shutdowns and
/// access events as the HTTP/1.1 marker on that connection, with the preceding answers whole.
/// Only the coercion adds a `debug!`; none of the cases logs a warning or error.
#[tokio::test(start_paused = true)]
async fn a_response_version_http1_cannot_say_is_written_as_http11() {
    count_panics();
    const OLD: &str = "GET /case HTTP/1.0\r\nhost: localhost\r\n\r\n";
    const OLD_KEPT: &str = "GET /case HTTP/1.0\r\nhost: localhost\r\nconnection: keep-alive\r\n\r\n";
    const UPGRADE: &str = "GET /case HTTP/1.1\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: test\r\n\r\n";
    const TUNNEL: &str = "CONNECT /case HTTP/1.1\r\nhost: localhost\r\n\r\n";
    /// What the route writes on the connection it is switched to, then shuts it.
    const SWITCHED: &[u8] = b"switched";
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Then {
        Kept,
        Closed,
        HelperSwitch,
        RawSwitch,
        Tunnel,
        RefusedTunnel,
    }
    /// What a connection did with an answer: the bytes it sent, how often it shut its transport
    /// down, the access events and the warnings and errors logged.
    struct Seen {
        wire: Sent,
        shut: usize,
        access: Vec<Line>,
        others: Vec<Line>,
    }
    let cases = [
        ("HTTP/1.1, first", "", CASE, 1, 200, Then::Kept),
        ("HTTP/1.1, behind a pipelined answer", BEFORE, CASE, 1, 200, Then::Kept),
        ("HTTP/1.0", BEFORE, OLD, 0, 200, Then::Closed),
        ("HTTP/1.0 keep-alive", BEFORE, OLD_KEPT, 0, 200, Then::Kept),
        ("101 through Corten's Upgrade helper", BEFORE, UPGRADE, 1, 101, Then::HelperSwitch),
        ("101 through raw hyper upgrade", BEFORE, UPGRADE, 1, 101, Then::RawSwitch),
        ("2xx to CONNECT", BEFORE, TUNNEL, 1, 200, Then::Tunnel),
    ];
    let logged = Logged::default();
    // As `log_to` says: a second subscriber, so `tracing` asks this thread's for each event.
    let _beside = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _logging = tracing::subscriber::set_default(logged.clone());
    for (name, before, request, minor, status, then) in cases {
        // What each connection did with the answer marked HTTP/1.1, which the others are held to.
        let mut marked_http11: [Option<Seen>; 2] = [None, None];
        let connections: &[bool] = if then == Then::RawSwitch { &[false] } else { &BOTH };
        for version in [http::Version::HTTP_11, http::Version::HTTP_3, http::Version::HTTP_09] {
            for &own in connections {
                let scenario = (name, version, own);
                let ran = Ledger::default();
                let switched = Arc::new(AtomicUsize::new(0));
                let case = {
                    let (ran, switched) = (ran.clone(), switched.clone());
                    if then == Then::HelperSwitch {
                        crate::router::any(move |upgrade: crate::upgrade::Upgrade| {
                            ran.lock().unwrap().push("case");
                            let switched = switched.clone();
                            let mut response = upgrade
                                .switch(HeaderMap::new(), move |mut stream, _| async move {
                                    switched.fetch_add(1, Relaxed);
                                    stream.write_all(SWITCHED).await.unwrap();
                                    stream.shutdown().await.unwrap();
                                })
                                .header(http::HeaderName::from_static("x-reply-tag"), http::HeaderValue::from_static("case"))
                                .into_response();
                            *response.version_mut() = version;
                            ready(response)
                        })
                    } else {
                        crate::router::any(move |mut req: Request<Body>| {
                            ran.lock().unwrap().push("case");
                            let mut response = if matches!(then, Then::RawSwitch | Then::Tunnel) {
                                let on = hyper::upgrade::on(&mut req);
                                let switched = switched.clone();
                                tokio::spawn(async move {
                                    let Ok(upgraded) = on.await else { return };
                                    switched.fetch_add(1, Relaxed);
                                    let mut io = hyper_util::rt::TokioIo::new(upgraded);
                                    io.write_all(SWITCHED).await.unwrap();
                                    io.shutdown().await.unwrap();
                                });
                                reply("case", Body::empty())
                            } else {
                                reply("case", Body::from("case"))
                            };
                            *response.status_mut() = StatusCode::from_u16(status).unwrap();
                            if then == Then::RawSwitch {
                                response.headers_mut().insert(header::CONNECTION, http::HeaderValue::from_static("upgrade"));
                                response.headers_mut().insert(header::UPGRADE, http::HeaderValue::from_static("test"));
                            }
                            *response.version_mut() = version;
                            ready(response)
                        })
                    }
                };
                let tagged_route = |tag: &'static str| {
                    let ran = ran.clone();
                    get(move || {
                        ran.lock().unwrap().push(tag);
                        ready(reply(tag, Body::from(tag)))
                    })
                };
                let table = Table::new()
                    .route("/before", tagged_route("before"))
                    .route("/case", case)
                    .route("/after", tagged_route("after"));
                let app = App::new(Routes::from(table)).own_http1(own).max_request_head(HEAD_LIMIT).access_log(true);
                let shut = Arc::new(AtomicUsize::new(0));
                let wrap = {
                    let shut = shut.clone();
                    move |io| ready(Ok::<_, io::Error>((Shut { io, shut: shut.clone() }, ())))
                };
                let (connect, accepted) = tokio::sync::mpsc::unbounded_channel();
                tokio::spawn(crate::app::run(vec![Piped(accepted)], wrap, app, pending()));
                let (mut client, io) = tokio::io::duplex(PIPE);
                connect.send(io).unwrap();
                logged.0.lock().unwrap().clear();
                let panics = PANICS.get();
                let (status, then) = if own && then == Then::Tunnel { (501, Then::RefusedTunnel) } else { (status, then) };
                let after = if matches!(then, Then::HelperSwitch | Then::RawSwitch | Then::Tunnel) { "" } else { AFTER };
                client.write_all([before, request, after].concat().as_bytes()).await.unwrap();
                let wire = eof(&mut client).await;
                assert_eq!(PANICS.get(), panics, "{scenario:?}; not a panic");

                let rest = if before.is_empty() { &wire[..] } else { tagged(&wire, "before") };
                let mut headers = [httparse::EMPTY_HEADER; 16];
                let mut head = httparse::Response::new(&mut headers);
                let parsed = head
                    .parse(rest)
                    .unwrap_or_else(|error| panic!("{scenario:?}: {error}: {:?}", String::from_utf8_lossy(&wire)));
                let httparse::Status::Complete(at) = parsed else { panic!("{scenario:?}: {:?}", String::from_utf8_lossy(&wire)) };
                assert_eq!(
                    (head.version, head.code),
                    (Some(minor), Some(status)),
                    "{scenario:?}: {:?}",
                    String::from_utf8_lossy(&wire)
                );
                let named =
                    |name| head.headers.iter().filter(move |line| line.name.eq_ignore_ascii_case(name)).map(|line| line.value);
                if then == Then::RefusedTunnel {
                    assert!(named("x-reply-tag").next().is_none(), "{scenario:?}: {head:?}");
                    assert!(named("connection").eq([b"close".as_slice()]), "{scenario:?}: {head:?}");
                    assert!(named("content-length").eq([b"0".as_slice()]), "{scenario:?}: {head:?}");
                } else {
                    assert!(named("x-reply-tag").eq([b"case".as_slice()]), "{scenario:?}: {head:?}");
                }
                let rest = &rest[at..];
                match then {
                    Then::Kept => {
                        let rest = rest
                            .strip_prefix(b"case".as_slice())
                            .unwrap_or_else(|| panic!("{scenario:?}: the answer whole: {rest:?}"));
                        assert!(tagged(rest, "after").is_empty(), "{scenario:?}; the connection kept for the next request");
                    }
                    Then::Closed => assert_eq!(rest, b"case", "{scenario:?}; the answer whole, then closed"),
                    Then::HelperSwitch | Then::RawSwitch | Then::Tunnel => {
                        assert_eq!(rest, SWITCHED, "{scenario:?}; the route's bytes through the switched connection");
                        assert_eq!(switched.load(Relaxed), 1, "{scenario:?}; the route's upgrade future given the socket");
                    }
                    Then::RefusedTunnel => {
                        assert!(rest.is_empty(), "{scenario:?}; no body or further reply: {rest:?}");
                        assert_eq!(switched.load(Relaxed), 0, "{scenario:?}; the route did not get the socket");
                        assert_eq!(shut.load(Relaxed), 1, "{scenario:?}; the transport shut down");
                    }
                }
                let ran = ran.lock().unwrap().clone();
                let mut expected = if before.is_empty() { vec![] } else { vec!["before"] };
                expected.push("case");
                if then == Then::Kept {
                    expected.push("after");
                }
                assert_eq!(ran, expected, "{scenario:?}");

                let logs = logged.0.lock().unwrap().clone();
                let (coerced, others): (Vec<_>, Vec<_>) = logs.into_iter().partition(|(_, target, _)| target == "corten::watch");
                let (access, others): (Vec<_>, Vec<_>) =
                    others.into_iter().partition(|(_, target, _)| target == "corten::access");
                let coerced = coerced.iter().map(|(level, _, message)| (*level, message.as_str())).collect::<Vec<_>>();
                let shut = shut.load(Relaxed);
                let seen = Seen { wire: Sent(undated(&wire)), shut, access, others };
                if version == http::Version::HTTP_11 {
                    assert!(coerced.is_empty(), "{scenario:?}: {coerced:?}");
                    assert!(seen.others.is_empty(), "{scenario:?}; no warning or error: {:?}", seen.others);
                    let case = format!(" status={status}");
                    assert!(
                        seen.access.iter().any(|(level, _, line)| *level == tracing::Level::INFO
                            && line.contains("path=\"/case\"")
                            && line.contains(&case)),
                        "{scenario:?}; the answer's access event: {:?}",
                        seen.access
                    );
                    marked_http11[usize::from(own)] = Some(seen);
                    continue;
                }
                let expected = format!("corten: response version coerced to HTTP/1.1 version={version:?}");
                assert_eq!(coerced, [(tracing::Level::DEBUG, expected.as_str())], "{scenario:?}");
                let http11 = marked_http11[usize::from(own)].as_ref().unwrap();
                assert_eq!(seen.wire, http11.wire, "{scenario:?}; the bytes of the answer marked HTTP/1.1");
                assert_eq!(seen.shut, http11.shut, "{scenario:?}; the transport shut down as for the answer marked HTTP/1.1");
                assert_eq!(seen.access, http11.access, "{scenario:?}; the access events of the answer marked HTTP/1.1");
                assert_eq!(
                    seen.others, http11.others,
                    "{scenario:?}; no warning or error but those of the answer marked HTTP/1.1"
                );
            }
        }
        if !matches!(then, Then::RawSwitch | Then::Tunnel) {
            let [Some(hyper), Some(own)] = &marked_http11 else { unreachable!() };
            assert_eq!(hyper.wire, own.wire, "{name}; the same bytes on both connections");
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Fail {
    Write(usize),
    Flush(usize),
}

#[derive(Default)]
struct Written {
    bytes: usize,
    failed_at: Option<usize>,
    writes_after_error: usize,
    flushes_after_error: usize,
}

/// Accepts writes until the selected wire offset, or errors at the first flush at or past it.
/// Only one operation fails: the test will notice if the connection goes on anyway.
struct Scripted {
    io: DuplexStream,
    fail: Option<Fail>,
    written: Arc<Mutex<Written>>,
}

impl AsyncRead for Scripted {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_read(cx, buf)
    }
}

impl AsyncWrite for Scripted {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let mut written = this.written.lock().unwrap();
        if written.failed_at.is_some() {
            written.writes_after_error += 1;
        }
        let buf = if let (Some(Fail::Write(at)), None) = (this.fail, written.failed_at) {
            if written.bytes == at {
                written.failed_at = Some(at);
                return Poll::Ready(Err(io::ErrorKind::BrokenPipe.into()));
            }
            &buf[..buf.len().min(at - written.bytes)]
        } else {
            buf
        };
        let count = std::task::ready!(Pin::new(&mut this.io).poll_write(cx, buf))?;
        written.bytes += count;
        Poll::Ready(Ok(count))
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let mut written = this.written.lock().unwrap();
        if written.failed_at.is_some() {
            written.flushes_after_error += 1;
        }
        if let (Some(Fail::Flush(from)), None) = (this.fail, written.failed_at) {
            if written.bytes >= from {
                written.failed_at = Some(written.bytes);
                return Poll::Ready(Err(io::ErrorKind::BrokenPipe.into()));
            }
        }
        Pin::new(&mut this.io).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}

async fn written_exchange(own: bool, fail: Option<Fail>) -> (Vec<u8>, Ledger, Arc<Mutex<Written>>) {
    let ran = Ledger::default();
    let app = app(&ran, || reply("case", Body::from(Bytes::from_static(&WRITE_BODY)))).own_http1(own);
    let written = Arc::new(Mutex::new(Written::default()));
    let wrap = {
        let written = written.clone();
        move |io| ready(Ok::<_, io::Error>((Scripted { io, fail, written: written.clone() }, ())))
    };
    let (connect, accepted) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(crate::app::run(vec![Piped(accepted)], wrap, app, pending()));
    let (mut client, io) = tokio::io::duplex(PIPE);
    client.write_all([BEFORE, CASE, AFTER].concat().as_bytes()).await.unwrap();
    connect.send(io).unwrap();
    (eof(&mut client).await, ran, written)
}

static WRITE_BODY: [u8; 20 * 1024] = [b'w'; 20 * 1024];

#[tokio::test(start_paused = true)]
async fn write_and_flush_errors_end_the_connection_before_the_request_behind_them() {
    let mut results = Vec::new();
    for own in BOTH {
        let (complete, ran, written) = written_exchange(own, None).await;
        assert_eq!(written.lock().unwrap().failed_at, None);
        assert_eq!(*ran.lock().unwrap(), ["before", "case", "after"]);
        let data = framed(tagged(&complete, "before"), "case", ("content-length", b"20480"));
        assert!(tagged(data.strip_prefix(&WRITE_BODY).expect("whole case reply"), "after").is_empty());
        let body_at = complete.len() - data.len();
        let body_end = body_at + WRITE_BODY.len();
        assert!(WRITE_BODY.len() > crate::h1::FLUSH_AT);
        // This answer forces own to send before dispatching the sentinel. hyper flushes every
        // answer before dispatching the next one (docs/design.md#choice-own-http1). The write
        // fails at a fixed byte; the flush fails at the first flush after reaching the body.
        let from = body_at + 17;
        for fail in [Fail::Write(from), Fail::Flush(from)] {
            let (wire, ran, written) = written_exchange(own, Some(fail)).await;
            let written = written.lock().unwrap();
            let cut = written.failed_at.expect("the operation returned an error");
            match fail {
                Fail::Write(_) => assert_eq!(cut, from, "own: {own}; write failure offset"),
                Fail::Flush(_) => assert!((from..=body_end).contains(&cut), "own: {own}; flush failure offset: {cut}"),
            }
            assert_eq!(wire.len(), cut, "own: {own}, {fail:?}; no bytes after the error");
            assert_eq!(undated(&wire), undated(&complete[..cut]), "own: {own}, {fail:?}; valid prefix");
            assert_eq!(*ran.lock().unwrap(), ["before", "case"], "own: {own}, {fail:?}");
            assert_eq!(
                (written.writes_after_error, written.flushes_after_error),
                (0, 0),
                "own: {own}, {fail:?}; no write or flush after the error"
            );
        }
        results.push(undated(&complete));
    }
    assert_eq!(results[0], results[1]);
}

#[tokio::test(start_paused = true)]
async fn a_large_response_to_a_departing_reader_is_a_valid_prefix() {
    const SIZE: usize = 512;
    const PIECES: u32 = 8_192;
    const FULL: usize = SIZE * PIECES as usize;
    const FIRST: usize = 4_096;
    let piece = |index: u32| {
        let mut bytes = [b'p'; SIZE];
        bytes[..4].copy_from_slice(&index.to_le_bytes());
        bytes
    };
    let mut complete = Vec::new();
    for own in BOTH {
        let mut control = None;
        for (leaves, hold_last) in [(false, false), (true, false), (true, true)] {
            let ran = Ledger::default();
            let (at_last, release_last) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
            let case = {
                let (at_last, release_last) = (at_last.clone(), release_last.clone());
                move || {
                    let end = PIECES - u32::from(hold_last);
                    let pieces = stream::iter((0..end).map(move |index| Ok(Bytes::copy_from_slice(&piece(index)))));
                    let (at_last, release_last) = (at_last.clone(), release_last.clone());
                    let last = stream::once(async move {
                        if !hold_last {
                            return None;
                        }
                        at_last.notify_one();
                        release_last.notified().await;
                        Some(Ok(Bytes::copy_from_slice(&piece(end))))
                    })
                    .filter_map(ready);
                    sized(unknown(pieces.chain(last)), "4194304")
                }
            };
            let capacity = 8 * 1024 * 1024;
            let mut client = BufReader::new(connect(app(&ran, case), own, capacity));
            client.get_mut().write_all(BEFORE.as_bytes()).await.unwrap();
            let mut before = several(&mut client, 1).await.into_bytes();
            assert!(tagged(&before, "before").is_empty());
            client.get_mut().write_all(CASE.as_bytes()).await.unwrap();
            let large_head = head(&mut client).await;
            assert!(framed(&large_head, "case", ("content-length", b"4194304")).is_empty());
            before.extend(large_head);
            // The entire answer fits without the client making space. In the always-ready arm,
            // the cut depends on when the task yields, not pipe capacity (docs/design.md#choice-own-http1).
            assert!(before.len() + FULL < capacity);
            let mut data = vec![0; FIRST];
            tokio::time::timeout(SOON, client.read_exact(&mut data)).await.unwrap().unwrap();
            assert!(data.len() < FULL && data.starts_with(&piece(0)), "own: {own}; read part of the body before closing");
            if leaves {
                if hold_last {
                    tokio::time::timeout(SOON, at_last.notified()).await.expect("the last piece is held");
                }
                client.get_mut().shutdown().await.unwrap();
                if hold_last {
                    // Both EOF and the last piece are ready when the server is polled again.
                    release_last.notify_one();
                }
                data.extend(eof(&mut client).await);
                if hold_last {
                    assert!(data.len() < FULL, "own: {own}; finished the reply after the reader's end was observable");
                }
                let (heads, whole): &(Vec<u8>, Vec<u8>) = control.as_ref().unwrap();
                assert_eq!(&undated(&before), heads, "own: {own}");
                assert!(whole.starts_with(&data), "own: {own}; invalid prefix of {} bytes", data.len());
                assert_eq!(*ran.lock().unwrap(), ["before", "case"], "own: {own}");
            } else {
                data.resize(FULL, 0);
                tokio::time::timeout(SOON, client.read_exact(&mut data[FIRST..])).await.unwrap().unwrap();
                let (received, tail) = data.as_chunks::<SIZE>();
                assert!(tail.is_empty());
                for (index, bytes) in (0..PIECES).zip(received) {
                    assert!(*bytes == piece(index), "own: {own}; complete body, piece {index}");
                }
                client.get_mut().write_all(AFTER.as_bytes()).await.unwrap();
                let after = eof(&mut client).await;
                assert!(tagged(&after, "after").is_empty());
                assert_eq!(*ran.lock().unwrap(), ["before", "case", "after"], "own: {own}");
                complete.push((undated(&before), undated(&after)));
                control = Some((undated(&before), data));
            }
        }
    }
    assert_eq!(complete[0], complete[1]);
}

#[tokio::test(start_paused = true)]
async fn a_body_error_between_the_flush_thresholds_cuts_only_the_reply_that_began() {
    static PIECE: [u8; 2 * 1024] = [b't'; 2 * 1024];
    const PIECES: usize = 9;
    const HYPER_BUFFERS: usize = 16;
    const HYPER_BYTES: usize = 8192 + 4096 * 100;
    let chunk = [b"800\r\n", PIECE.as_slice(), b"\r\n"].concat();
    let mut preceding = Vec::new();
    for own in BOTH {
        let ran = Ledger::default();
        let polled = Arc::new(AtomicUsize::new(0));
        let case = {
            let polled = polled.clone();
            move || {
                let polled = polled.clone();
                let pieces = (0..PIECES).map(|_| Ok(Bytes::from_static(&PIECE)));
                let failure = std::iter::once(Err(io::Error::other("the producer failed")));
                let pieces = stream::iter(pieces.chain(failure)).inspect(move |_| {
                    polled.fetch_add(1, Relaxed);
                });
                reply("case", unknown(pieces))
            }
        };
        let mut client = connect(app(&ran, case), own, PIPE);
        client.write_all([BEFORE, CASE, AFTER].concat().as_bytes()).await.unwrap();
        let wire = eof(&mut client).await;
        let rest = tagged(&wire, "before");
        let prior = wire.len() - rest.len();
        assert_eq!(polled.load(Relaxed), PIECES + 1, "own: {own}; the producer reached the error unblocked");
        assert_eq!(*ran.lock().unwrap(), ["before", "case"], "own: {own}");
        // Own crosses its byte threshold and sends after one frame of lookahead. hyper can hold
        // all the ready frames until the error and sends none of this reply (docs/design.md#choice-own-http1).
        if own {
            let chunks = framed(rest, "case", ("transfer-encoding", b"chunked"));
            assert_eq!(chunks, chunk.repeat(PIECES - 1));
            assert!(wire.len() - chunk.len() < crate::h1::FLUSH_AT && wire.len() >= crate::h1::FLUSH_AT);
            assert!(wire.len() + chunk.len() < HYPER_BYTES && PIECES < HYPER_BUFFERS);
        } else {
            assert!(rest.is_empty(), "hyper had not started the failed reply");
        }
        preceding.push(undated(&wire[..prior]));
    }
    assert_eq!(preceding[0], preceding[1]);
}
