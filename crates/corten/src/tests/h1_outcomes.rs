//! Fixed response-side outcomes on each connection where the differential gate has no fixture.

use super::h1::{several, undated};
use super::h1_fuzz::{count_panics, serve_app, Piped, Sent, PANICS};
use super::*;
use bytes::Bytes;
use futures_util::{stream, StreamExt};
use std::future::{pending, poll_fn, ready};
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

fn framed<'a>(wire: &'a [u8], tag: &str, framing: (&str, &[u8])) -> &'a [u8] {
    framed_in(wire, 1, tag, framing)
}

/// Checks a complete head and consumes exactly that head, not whatever bytes follow it.
fn framed_in<'a>(wire: &'a [u8], minor: u8, tag: &str, framing: (&str, &[u8])) -> &'a [u8] {
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut head = httparse::Response::new(&mut headers);
    let httparse::Status::Complete(at) = head.parse(wire).unwrap() else { panic!("incomplete {tag} head") };
    assert_eq!((head.version, head.code, head.reason), (Some(minor), Some(200), Some("OK")), "{tag}");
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

#[cfg(feature = "log")]
#[tokio::test(start_paused = true)]
async fn only_unsendable_response_heads_warn_once_and_close_without_bytes() {
    let lines = Lines(Arc::default());
    let _logging = log_to(&lines);
    for (method, headers, streaming, reason) in [
        ("GET", &[("content-length", "4")][..], false, Some("Content-Length does not match the response body size")),
        ("GET", &[("content-length", "not-a-length")][..], false, Some("invalid Content-Length")),
        ("GET", &[("content-length", "not-a-length")][..], true, Some("invalid Content-Length")),
        ("GET", &[("content-length", "5"), ("content-length", "4")][..], true, Some("conflicting Content-Length values")),
        ("HEAD", &[("content-length", "five")][..], false, Some("invalid Content-Length")),
        (
            "GET",
            &[("content-length", "5"), ("transfer-encoding", "chunked")][..],
            false,
            Some("conflicting response framing fields"),
        ),
        (
            "GET",
            &[("transfer-encoding", "chunked"), ("content-length", "5")][..],
            false,
            Some("conflicting response framing fields"),
        ),
        ("GET", &[("content-length", "5")][..], false, None),
    ] {
        for minor in [0, 1] {
            let scenario = format!("{method} HTTP/1.{minor} {headers:?}, streaming: {streaming}");
            let ran = Ledger::default();
            let case = move || {
                let body = if method == "HEAD" {
                    Body::empty()
                } else if streaming {
                    unknown(stream::iter([Ok(Bytes::from_static(b"five!"))]))
                } else {
                    Body::from("five!")
                };
                let mut response = reply("case", body);
                for (name, value) in headers {
                    response.headers_mut().append(*name, http::HeaderValue::from_static(value));
                }
                response
            };
            let mut client = connect(app(&ran, case), true, PIPE);
            let requests = format!(
                "{method} /case HTTP/1.{minor}\r\nhost: localhost\r\nconnection: keep-alive\r\n\r\n\
                 GET /after HTTP/1.{minor}\r\nhost: localhost\r\nconnection: close\r\n\r\n"
            );
            client.write_all(requests.as_bytes()).await.unwrap();
            let wire = eof(&mut client).await;
            if reason.is_some() {
                assert!(wire.is_empty(), "{scenario}: no bytes from the refused reply");
                assert_eq!(*ran.lock().unwrap(), ["case"], "{scenario}");
            } else {
                let rest = framed_in(&wire, minor, "case", ("content-length", b"5"));
                let rest = rest.strip_prefix(b"five!").expect("whole case body");
                assert_eq!(framed_in(rest, minor, "after", ("content-length", b"5")), b"after", "{scenario}");
                assert_eq!(*ran.lock().unwrap(), ["case", "after"], "{scenario}");
            }
            let bytes = std::mem::take(&mut *lines.0.lock().unwrap());
            let text = std::str::from_utf8(&bytes).unwrap();
            let warnings: Vec<_> = text.lines().map(str::trim_start).filter(|line| line.starts_with("WARN ")).collect();
            let expected =
                reason.map(|reason| format!("WARN corten::h1: cannot send response head; closing connection: {reason}"));
            assert_eq!(warnings, expected.as_slice(), "{scenario}");
        }
    }
}

/// A final informational answer is replaced with an empty `500` that ends the connection, while a
/// task the handler started holds the request's unfinished upload. The own connection's `101` to
/// HTTP/1.0 is a switch it refuses: as for a refused switch on HTTP/1.1, the connection closes
/// without waiting for the rest of the upload, and the task's read fails. Any other final status
/// is replaced by the encoder as hyper's replaces it, except that on HTTP/1.1 the own connection's
/// `500` says `connection: close` (RFC 9112 9.6), which hyper's leaves out. Both connections read
/// the rest of the upload for the task before they close (hyper ends a connection whose encoder
/// failed only once its reading is done).
#[tokio::test(start_paused = true)]
async fn a_replaced_informational_answer_waits_for_an_upload_unless_it_refuses_a_switch() {
    use http_body_util::BodyExt;

    for (own, minor, status, sent) in [
        (true, 0, 101, "HTTP/1.0 500"),
        (true, 0, 103, "HTTP/1.0 500"),
        (true, 1, 103, "HTTP/1.1 500"),
        (false, 0, 103, "HTTP/1.1 500"),
        (false, 1, 103, "HTTP/1.1 500"),
    ] {
        let scenario = (own, minor, status);
        let refused = status == 101;
        let (finished, read) = tokio::sync::oneshot::channel();
        let finished = Arc::new(Mutex::new(Some(finished)));
        let case = crate::router::any(move |req: Request<Body>| {
            let finished = finished.lock().unwrap().take().unwrap();
            tokio::spawn(async move {
                let mut body = req.into_body();
                finished.send(matches!(body.frame().await, Some(Err(_)))).unwrap();
            });
            ready(StatusCode::from_u16(status).unwrap())
        });
        let app = App::new(Routes::from(Table::new().route("/case", case)));
        let mut client = BufReader::new(connect(app, own, PIPE));
        let request =
            format!("POST /case HTTP/1.{minor}\r\nhost: localhost\r\nconnection: keep-alive\r\ncontent-length: 2\r\n\r\n");
        client.get_mut().write_all(request.as_bytes()).await.unwrap();
        let written = head(&mut client).await;
        let close = if own && minor == 1 { "connection: close\r\n" } else { "" };
        let expected = format!("{sent} Internal Server Error\r\n{close}content-length: 0\r\ndate: -\r\n\r\n");
        assert_eq!(Sent(undated(&written)), Sent(expected.into_bytes()), "{scenario:?}");
        // The upload stays unfinished and the client's side open while it waits for the end.
        let mut rest = Vec::new();
        let ended = tokio::time::timeout(SOON, client.read_to_end(&mut rest)).await;
        if refused {
            assert!(matches!(ended, Ok(Ok(0))), "{scenario:?}; closed without the upload: {ended:?}");
        } else {
            assert!(ended.is_err(), "{scenario:?}; open while the upload is unfinished: {ended:?}");
            client.get_mut().write_all(b"hi").await.unwrap();
            assert!(eof(&mut client).await.is_empty(), "{scenario:?}; closed behind the upload");
        }
        let failed = tokio::time::timeout(SOON, read).await.unwrap().unwrap();
        assert_eq!(failed, refused, "{scenario:?}; the task's read fails only where the upload was given up");
    }
}

/// The body an HTTP/1.0 answer's framing fields are tried with.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Content {
    /// `hi`, its size known.
    Exact,
    /// `hi`, its size unknown.
    Unknown,
    /// None: no length is written for it but `content-length: 0`.
    Empty,
}

/// What follows the answer to a pipelined HTTP/1.1 request when a kept HTTP/1.0 request behind it
/// is answered with `headers`, in that order, and then a last HTTP/1.0 request is sent.
async fn http10_reply_after_previous(own: bool, content: Content, headers: [(&'static str, &'static str); 2]) -> Vec<u8> {
    let ran = Ledger::default();
    let case = move || {
        let body = match content {
            Content::Exact => Body::from("hi"),
            Content::Unknown => unknown(stream::iter([Ok(Bytes::from_static(b"hi"))])),
            Content::Empty => Body::empty(),
        };
        let mut response = reply("case", body);
        for (name, value) in headers {
            response.headers_mut().append(name, http::HeaderValue::from_static(value));
        }
        response
    };
    let panics = PANICS.get();
    let mut client = connect(app(&ran, case), own, PIPE);
    let old = "GET /case HTTP/1.0\r\nhost: localhost\r\nconnection: keep-alive\r\n\r\n";
    let after = "GET /after HTTP/1.0\r\nhost: localhost\r\nconnection: close\r\n\r\n";
    client.write_all([BEFORE, old, after].concat().as_bytes()).await.unwrap();
    let wire = eof(&mut client).await;
    let scenario = (own, content, headers);
    assert_eq!(PANICS.get(), panics, "{scenario:?}; a refusal is not a panic");
    let rest = tagged(&wire, "before");
    let expected: &[_] = if rest.is_empty() { &["before", "case"] } else { &["before", "case", "after"] };
    assert_eq!(ran.lock().unwrap().as_slice(), expected, "{scenario:?}");
    undated(rest)
}

/// The kept answer `case` with `length` and `body`, then the answer `after`, each HTTP/1.0.
fn kept_http10_reply(wire: &[u8], length: &[u8], body: &[u8]) {
    let rest = framed_in(wire, 0, "case", ("content-length", length)).strip_prefix(body).expect("whole case body");
    assert_eq!(framed_in(rest, 0, "after", ("content-length", b"5")), b"after");
}

/// Where a length is written, lengths that disagree are refused before any of the head is
/// written, whichever comes first. hyper refuses them on a body of unknown size; on an exactly
/// sized body it asserts that each matches in debug builds and writes the first in release, so
/// it is not compared there. Where no length is written, both connections drop them.
#[tokio::test(start_paused = true)]
async fn http10_conflicting_response_lengths_are_refused_in_either_order() {
    count_panics();
    let mut sent = Vec::new();
    for (own, content) in [(false, Content::Unknown), (true, Content::Unknown), (true, Content::Exact)] {
        for (first, second) in [("2", "3"), ("3", "2")] {
            let wire = http10_reply_after_previous(own, content, [("content-length", first), ("content-length", second)]).await;
            if !wire.is_empty() {
                sent.push((own, content, first, second, Sent(wire)));
            }
        }
    }
    assert!(sent.is_empty(), "a refused head leaves only the preceding answer: {sent:?}");

    for own in BOTH {
        for content in [Content::Exact, Content::Unknown] {
            let wire = http10_reply_after_previous(own, content, [("content-length", "02"), ("content-length", "2")]).await;
            kept_http10_reply(&wire, b"02", b"hi");
        }
        for (first, second) in [("2", "3"), ("3", "2")] {
            let wire =
                http10_reply_after_previous(own, Content::Empty, [("content-length", first), ("content-length", second)]).await;
            kept_http10_reply(&wire, b"0", b"");
        }
    }
}

/// Where a length is written, one beside a `Transfer-Encoding` is refused before any of the head
/// is written, whichever comes first. hyper refuses a coding behind a length, but on HTTP/1.0
/// skips a coding ahead of one and writes the length. Where no length is written, both
/// connections drop the length and the coding.
#[tokio::test(start_paused = true)]
async fn http10_response_length_beside_transfer_coding_is_refused_in_either_order() {
    count_panics();
    let length = ("content-length", "2");
    let coding = ("transfer-encoding", "chunked");
    for content in [Content::Exact, Content::Unknown] {
        assert!(http10_reply_after_previous(false, content, [length, coding]).await.is_empty(), "{content:?}");
        let hyper = http10_reply_after_previous(false, content, [coding, length]).await;
        kept_http10_reply(&hyper, b"2", b"hi");

        let length_first = Sent(http10_reply_after_previous(true, content, [length, coding]).await);
        let coding_first = Sent(http10_reply_after_previous(true, content, [coding, length]).await);
        assert_eq!((length_first, coding_first), (Sent(vec![]), Sent(vec![])), "{content:?}");
    }
    for own in BOTH {
        for headers in [[length, coding], [coding, length]] {
            let wire = http10_reply_after_previous(own, Content::Empty, headers).await;
            kept_http10_reply(&wire, b"0", b"");
        }
    }
}

/// What follows the answer to `BEFORE` when `case` answers `CASE`, pipelined behind it with
/// `AFTER`, all HTTP/1.1.
async fn http11_reply_after_previous(own: bool, case: impl Fn() -> Response + Clone + Send + Sync + 'static) -> Vec<u8> {
    reply_after_previous(own, CASE, case).await
}

/// What follows the answer to `BEFORE` when `case` answers `request` to `/case`, pipelined
/// between `BEFORE` and `AFTER`.
async fn reply_after_previous(own: bool, request: &str, case: impl Fn() -> Response + Clone + Send + Sync + 'static) -> Vec<u8> {
    let ran = Ledger::default();
    let panics = PANICS.get();
    let mut client = connect(app(&ran, case), own, PIPE);
    client.write_all([BEFORE, request, AFTER].concat().as_bytes()).await.unwrap();
    let wire = eof(&mut client).await;
    assert_eq!(PANICS.get(), panics, "own: {own}; a refusal is not a panic");
    let rest = tagged(&wire, "before");
    let expected: &[_] = if rest.is_empty() { &["before", "case"] } else { &["before", "case", "after"] };
    assert_eq!(ran.lock().unwrap().as_slice(), expected, "own: {own}");
    undated(rest)
}

/// Where an HTTP/1.1 answer sends a body of exact size, each `Content-Length` it carries has to
/// be that size, or the bytes behind the body would be read as the next answer: the own
/// connection refuses the answer with none of its head sent, whatever the order of the lines.
/// hyper's release build writes the header and frames the body by its size; its debug build
/// asserts that they agree, so hyper is not asked here.
#[tokio::test(start_paused = true)]
async fn a_length_that_is_not_the_size_of_the_body_is_refused() {
    count_panics();
    let case = |lengths: &'static [&'static str]| {
        move || {
            let mut response = reply("case", Body::from("hello"));
            for length in lengths {
                response.headers_mut().append(header::CONTENT_LENGTH, http::HeaderValue::from_static(length));
            }
            response
        }
    };
    for lengths in [&["3"][..], &["10"], &["abc"], &["5", "7"], &["7", "5"]] {
        let wire = http11_reply_after_previous(true, case(lengths)).await;
        assert!(wire.is_empty(), "{lengths:?}: {:?}", Sent(wire));
    }
    for lengths in [&["5"][..], &["05", "5"]] {
        let wire = http11_reply_after_previous(true, case(lengths)).await;
        let rest = framed(&wire, "case", ("content-length", lengths[0].as_bytes())).strip_prefix(b"hello");
        assert!(tagged(rest.expect("the whole body"), "after").is_empty(), "{lengths:?}");
    }
}

/// A `204` cannot carry a `Content-Length` (RFC 9110 8.6). The own connection drops a handler's,
/// as it does on HTTP/1.0; hyper writes it. Neither sends the body, and both go on to the next
/// request.
#[tokio::test(start_paused = true)]
async fn a_204_is_sent_without_its_length() {
    for own in BOTH {
        let case = || {
            let mut response = reply("case", Body::from("hello"));
            *response.status_mut() = StatusCode::NO_CONTENT;
            response.headers_mut().insert(header::CONTENT_LENGTH, http::HeaderValue::from_static("5"));
            response
        };
        let wire = http11_reply_after_previous(own, case).await;
        let mut headers = [httparse::EMPTY_HEADER; 32];
        let mut head = httparse::Response::new(&mut headers);
        let httparse::Status::Complete(at) = head.parse(&wire).unwrap() else { panic!("own: {own}: incomplete head") };
        assert_eq!(head.code, Some(204), "own: {own}");
        let lengths: Vec<_> = head.headers.iter().filter(|line| line.name.eq_ignore_ascii_case("content-length")).collect();
        let expected: &[_] = if own { &[] } else { &[b"5".as_slice()] };
        assert!(lengths.iter().map(|line| line.value).eq(expected.iter().copied()), "own: {own}: {head:?}");
        assert!(tagged(&wire[at..], "after").is_empty(), "own: {own}; no body, and the next answer whole");
    }
}

/// The requests whose answers carry no content: a `HEAD` on each version, kept, and a `GET`
/// answered with `304`.
const BODILESS: [(&str, StatusCode); 3] = [
    ("HEAD /case HTTP/1.1\r\nhost: localhost\r\n\r\n", StatusCode::OK),
    ("HEAD /case HTTP/1.0\r\nhost: localhost\r\nconnection: keep-alive\r\n\r\n", StatusCode::OK),
    ("GET /case HTTP/1.1\r\nhost: localhost\r\n\r\n", StatusCode::NOT_MODIFIED),
];

/// The answer `case` with `status`, a body the connection does not send, and `lengths`.
fn without_content(
    status: StatusCode,
    lengths: &'static [&'static str],
) -> impl Fn() -> Response + Clone + Send + Sync + 'static {
    move || {
        let mut response = reply("case", Body::from("hello"));
        *response.status_mut() = status;
        for length in lengths {
            response.headers_mut().append(header::CONTENT_LENGTH, http::HeaderValue::from_static(length));
        }
        response
    }
}

/// The `Content-Length` values of a complete head with `status`, and what follows the head.
fn lengths_of(wire: &[u8], status: StatusCode) -> (Vec<Vec<u8>>, &[u8]) {
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut head = httparse::Response::new(&mut headers);
    let httparse::Status::Complete(at) = head.parse(wire).unwrap() else { panic!("incomplete head: {:?}", Sent(wire.to_vec())) };
    assert_eq!(head.code, Some(status.as_u16()), "{head:?}");
    let named = head.headers.iter().filter(|line| line.name.eq_ignore_ascii_case("content-length"));
    (named.map(|line| line.value.to_vec()).collect(), &wire[at..])
}

/// A `Content-Length` written where no content follows (the answer to a `HEAD`, a `304`) says
/// the representation's size, so it has to be a decimal number there too: a strict client (curl,
/// for one) rejects the answer otherwise and drops the connection. The own connection refuses
/// such an answer with none of its head sent, on HTTP/1.1 as on HTTP/1.0, and serves nothing
/// behind it. The hyper reference writes the value as given on HTTP/1.1 and keeps the
/// connection.
#[tokio::test(start_paused = true)]
async fn a_length_where_no_content_follows_has_to_be_a_number() {
    count_panics();
    for (request, status) in BODILESS {
        for lengths in [&["five"][..], &["+5"], &["-1"], &["5", "five"]] {
            let wire = reply_after_previous(true, request, without_content(status, lengths)).await;
            assert!(wire.is_empty(), "{request:?} {lengths:?}: {:?}", Sent(wire.clone()));
        }
    }
    let wire = reply_after_previous(false, BODILESS[0].0, without_content(StatusCode::OK, &["five"])).await;
    let (lengths, rest) = lengths_of(&wire, StatusCode::OK);
    assert_eq!(lengths, [b"five".to_vec()], "hyper writes it as given");
    assert!(tagged(rest, "after").is_empty(), "hyper keeps the connection: {:?}", Sent(wire.clone()));
}

/// Equal `Content-Length` values where no content follows (RFC 9110 8.6 lets a recipient reject
/// them or replace them with one) are written once, as the first, so the head says one length,
/// as where content follows; the connection goes on. Values that disagree are refused with none
/// of the head sent. The hyper reference refuses a second length on the answer to a `HEAD`,
/// equal or not.
#[tokio::test(start_paused = true)]
async fn equal_lengths_where_no_content_follows_are_written_once() {
    count_panics();
    for (request, status) in BODILESS {
        for lengths in [&["5", "5"][..], &["05", "5"], &["5", "005", "5"]] {
            let wire = reply_after_previous(true, request, without_content(status, lengths)).await;
            let (written, rest) = lengths_of(&wire, status);
            assert_eq!(written, [lengths[0].as_bytes().to_vec()], "{request:?} {lengths:?}");
            assert!(tagged(rest, "after").is_empty(), "{request:?} {lengths:?}; no content, and the next answer whole");
        }
        for lengths in [&["5", "7"][..], &["7", "5"], &["5", "5", "6"]] {
            let wire = reply_after_previous(true, request, without_content(status, lengths)).await;
            assert!(wire.is_empty(), "{request:?} {lengths:?}: {:?}", Sent(wire.clone()));
        }
    }
    let wire = reply_after_previous(false, BODILESS[0].0, without_content(StatusCode::OK, &["5", "5"])).await;
    assert!(wire.is_empty(), "hyper refuses a second length on a HEAD: {:?}", Sent(wire.clone()));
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
/// replies, a `101` from Corten's helper and a successful `CONNECT` to a tunnel the app registers
/// with `App::connect`, which both connections hand the socket. On hyper alone, also compare a raw
/// `101`.
/// A `103` to HTTP/1.0 becomes an empty `500`, written as HTTP/1.1 by hyper and as HTTP/1.0 by
/// the own connection. In each case the HTTP/3 and HTTP/0.9 markers give the same bytes,
/// transport shutdowns and access events as the HTTP/1.1 marker on that connection, with the
/// preceding answers whole. Only the coercion adds a `debug!`; none of the cases logs a warning
/// or error on the own connection, nor on hyper's but its replaced `103`, which is not held to it.
#[tokio::test(start_paused = true)]
async fn a_response_version_http1_cannot_say_is_written_as_http11() {
    count_panics();
    const OLD: &str = "GET /case HTTP/1.0\r\nhost: localhost\r\n\r\n";
    const OLD_KEPT: &str = "GET /case HTTP/1.0\r\nhost: localhost\r\nconnection: keep-alive\r\n\r\n";
    const UPGRADE: &str = "GET /case HTTP/1.1\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: test\r\n\r\n";
    const TUNNEL: &str = "CONNECT localhost:443 HTTP/1.1\r\nhost: localhost\r\n\r\n";
    /// What the route writes on the connection it is switched to, then shuts it.
    const SWITCHED: &[u8] = b"switched";
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Then {
        Kept,
        Closed,
        ReplacedInformational,
        HelperSwitch,
        RawSwitch,
        Tunnel,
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
        ("103 to HTTP/1.0", BEFORE, OLD, 1, 103, Then::ReplacedInformational),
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
                            let mut response = if then == Then::RawSwitch {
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
                let app = App::new(Routes::from(table)).test_connection(own).max_request_head(HEAD_LIMIT).access_log(true);
                let app = if then == Then::Tunnel {
                    let (ran, switched) = (ran.clone(), switched.clone());
                    let tunnel = move |connect: crate::upgrade::Connect| {
                        ran.lock().unwrap().push("case");
                        let switched = switched.clone();
                        let mut response = connect
                            .tunnel(move |mut io, _| async move {
                                switched.fetch_add(1, Relaxed);
                                io.write_all(SWITCHED).await.unwrap();
                                io.shutdown().await.unwrap();
                            })
                            .into_response();
                        response.headers_mut().insert("x-reply-tag", http::HeaderValue::from_static("case"));
                        *response.version_mut() = version;
                        ready(response)
                    };
                    app.connect(tunnel, ())
                } else {
                    app
                };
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
                let status = if then == Then::ReplacedInformational { 500 } else { status };
                // hyper writes its replacement as HTTP/1.1; Corten's own connection, in the request's version.
                let minor = if own && then == Then::ReplacedInformational { 0 } else { minor };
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
                if then == Then::ReplacedInformational {
                    assert!(named("x-reply-tag").next().is_none(), "{scenario:?}: {head:?}");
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
                    Then::ReplacedInformational => assert!(rest.is_empty(), "{scenario:?}; no body or further reply: {rest:?}"),
                    Then::HelperSwitch | Then::RawSwitch | Then::Tunnel => {
                        assert_eq!(rest, SWITCHED, "{scenario:?}; the route's bytes through the switched connection");
                        assert_eq!(switched.load(Relaxed), 1, "{scenario:?}; the route's upgrade future given the socket");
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
                    if own || then != Then::ReplacedInformational {
                        assert!(seen.others.is_empty(), "{scenario:?}; no warning or error: {:?}", seen.others);
                    }
                    let case = format!(" status={status}");
                    let path = if then == Then::Tunnel { "path=\"\"" } else { "path=\"/case\"" };
                    assert!(
                        seen.access.iter().any(|(level, _, line)| *level == tracing::Level::INFO
                            && line.contains(path)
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
        if !matches!(then, Then::RawSwitch | Then::Tunnel | Then::ReplacedInformational) {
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
    let app = app(&ran, || reply("case", Body::from(Bytes::from_static(&WRITE_BODY)))).test_connection(own);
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
                // hyper's gives up the answer where it finds the reader's end; Corten's finishes it
                // for a reader that has only closed its side (RFC 9112, section 9.6).
                if own {
                    assert_eq!(data.len(), FULL, "own: {own}; finished the reply for a reader that closed its side");
                } else if hold_last {
                    assert!(data.len() < FULL, "own: {own}; gave up the reply after the reader's end was observable");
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

/// Requests that have all arrived, such as one whose whole body of one-byte chunks has
/// ([`Arrived::chunks`]): the IO gives all of them to the first read, then the client's end, and
/// takes every write.
struct Arrived {
    request: Vec<u8>,
    at: usize,
    reply: Arc<Mutex<Vec<u8>>>,
}

impl Arrived {
    const CHUNKS: usize = 64;

    /// The request of [`Arrived::CHUNKS`] one-byte chunks.
    fn chunks() -> Vec<u8> {
        Self::chunked(b"1\r\na\r\n")
    }

    /// The request of [`Arrived::CHUNKS`] chunks, each `chunk` with its framing.
    fn chunked(chunk: &[u8]) -> Vec<u8> {
        Self::many(Self::CHUNKS, chunk)
    }

    /// The request of `count` chunks, each `chunk` with its framing.
    fn many(count: usize, chunk: &[u8]) -> Vec<u8> {
        let head = "POST /case HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n";
        [head.as_bytes(), &chunk.repeat(count), b"0\r\n\r\n"].concat()
    }

    /// How many bytes of a body of `count` one-byte chunks each piece the app takes holds: the
    /// one handed over with the request, then as many pieces of the most chunks one gathers (its
    /// own and six bytes a chunk behind it within the bound) as there are, then the rest.
    fn gathered_of(count: usize) -> Vec<usize> {
        let most = 1 + (crate::h1::body::GATHER - 1) / 6;
        let (full, rest) = ((count - 1) / most, (count - 1) % most);
        let sizes: Vec<usize> = [1].into_iter().chain(std::iter::repeat_n(most, full)).chain([rest]).collect();
        assert!(full >= 2 && rest > 0, "the body is several gathered pieces and a shorter last one: {sizes:?}");
        sizes
    }

    /// [`Arrived::gathered_of`] for a body of [`Arrived::CHUNKS`] chunks.
    fn gathered() -> Vec<usize> {
        Self::gathered_of(Self::CHUNKS)
    }

    /// The chunked answer an echo of that body writes: a chunk for each piece.
    fn echoed() -> Vec<u8> {
        let mut wire = Vec::new();
        for size in Self::gathered() {
            wire.extend_from_slice(format!("{size:X}\r\n").as_bytes());
            wire.extend_from_slice(&b"a".repeat(size));
            wire.extend_from_slice(b"\r\n");
        }
        [wire, b"0\r\n\r\n".to_vec()].concat()
    }

    fn new(request: Vec<u8>, reply: &Arc<Mutex<Vec<u8>>>) -> Arrived {
        Arrived { request, at: 0, reply: reply.clone() }
    }
}

impl AsyncRead for Arrived {
    fn poll_read(mut self: Pin<&mut Self>, _: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let at = self.at;
        let take = (self.request.len() - at).min(buf.remaining());
        buf.put_slice(&self.request[at..at + take]);
        self.at += take;
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for Arrived {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        self.reply.lock().unwrap().extend_from_slice(buf);
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

/// Counts how often the connection's task asked to be polled again.
struct Woken(AtomicUsize);

impl std::task::Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Relaxed);
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.fetch_add(1, Relaxed);
    }
}

type Answering = Pin<Box<dyn std::future::Future<Output = Response> + Send>>;

/// What [`poll_arrived`] saw: for each poll of the connection's task, to the one that finished
/// the exchange, how many pieces of the body the app took and how often the task asked to be
/// polled again; and what was written.
struct Polled {
    taken: Vec<usize>,
    woken: Vec<usize>,
    wire: Vec<u8>,
}

impl Polled {
    /// Two pieces given in each poll, the first poll's the one handed over with the request and
    /// one more, and the task woken after them: the app takes each poll's second at the start of
    /// the next, and so two a poll, but for the first poll's one and the last poll's three, as
    /// all that follows the last piece is the body's end, given with it in that poll. A poll
    /// for each two, and no poll for the end.
    fn assert_two_a_poll(&self) {
        assert_eq!(Arrived::CHUNKS % 2, 0);
        let polls = Arrived::CHUNKS / 2;
        let mut taken = vec![2; polls];
        (taken[0], taken[polls - 1]) = (1, 3);
        assert_eq!(self.taken, taken, "pieces taken in each poll");
        let mut wakes = vec![1; polls];
        wakes[polls - 1] = 0;
        assert_eq!(self.woken, wakes, "wakes in each poll");
    }

    /// The body's chunks gathered ([`Arrived::gathered`]): in the first poll, the piece handed
    /// over with the request, and then a piece of gathered chunks, which fills the count and
    /// wakes the task; in each next, that piece and one more gathered, which fills it again; in
    /// the last, the last poll's piece and the rest, which the body's end follows in the same
    /// poll. A poll for each gathered piece, against one for each two chunks.
    fn assert_gathered(&self) {
        let polls = Arrived::gathered().len() - 1;
        let mut taken = vec![1; polls];
        taken[polls - 1] = 2;
        assert_eq!(self.taken, taken, "pieces taken in each poll");
        let mut wakes = vec![1; polls];
        wakes[polls - 1] = 0;
        assert_eq!(self.woken, wakes, "wakes in each poll");
    }
}

/// Serves one [`Arrived`] request of one-byte chunks on Corten's connection with `answer`,
/// which is given a counter to add each piece of the body it takes to, a poll at a time.
fn poll_arrived(answer: impl Fn(Request<Body>, Arc<AtomicUsize>) -> Answering + 'static) -> Polled {
    poll_sent(Arrived::chunks(), answer)
}

/// As [`poll_arrived`], for the requests in `request`, all of them in the first read.
fn poll_sent(request: Vec<u8>, answer: impl Fn(Request<Body>, Arc<AtomicUsize>) -> Answering + 'static) -> Polled {
    let reply = Arc::new(Mutex::new(Vec::new()));
    let taken = Arc::new(AtomicUsize::new(0));
    let service = {
        let taken = taken.clone();
        tower::service_fn(move |request: Request<Body>| {
            let answering = answer(request, taken.clone());
            crate::watch::Answer {
                inner: Box::pin(async move { Ok::<_, std::convert::Infallible>(answering.await) }),
                watch: None,
                connect: false,
            }
        })
    };
    let config =
        crate::app::OwnHttp1 { head: HEAD_LIMIT, clock: false, ahead: 1, closes: false, server: crate::task::Serves::NONE };
    let closing = std::sync::atomic::AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(Arrived::new(request, &reply), service, config, None, false, &closing));
    let woken = Arc::new(Woken(AtomicUsize::new(0)));
    let waker = std::task::Waker::from(woken.clone());
    let mut cx = Context::from_waker(&waker);
    let (mut each, mut wakes) = (Vec::new(), Vec::new());
    for _ in 0..2 * Arrived::CHUNKS {
        let (before, woken_before) = (taken.load(Relaxed), woken.0.load(Relaxed));
        let done = std::future::Future::poll(serving.as_mut(), &mut cx).is_ready();
        each.push(taken.load(Relaxed) - before);
        wakes.push(woken.0.load(Relaxed) - woken_before);
        if done {
            let wire = reply.lock().unwrap().clone();
            return Polled { taken: each, woken: wakes, wire };
        }
    }
    panic!("the request did not finish");
}

/// A handler that reads all of its request's body, noting the size of each piece it takes, and
/// answers with the body.
fn reads_all(sizes: &Arc<Mutex<Vec<usize>>>) -> impl Fn(Request<Body>, Arc<AtomicUsize>) -> Answering + 'static {
    let sizes = sizes.clone();
    move |request, taken| {
        let sizes = sizes.clone();
        Box::pin(async move {
            let mut pieces = request.into_body().into_data_stream();
            let mut body = Vec::new();
            while let Some(piece) = pieces.next().await {
                taken.fetch_add(1, Relaxed);
                let piece = piece.unwrap();
                sizes.lock().unwrap().push(piece.len());
                body.extend_from_slice(&piece);
            }
            reply("case", Body::from(body))
        })
    }
}

// A body of one-byte chunks that has all arrived is given to its handler in pieces that gather
// the chunks a read holds, each bounded by bytes (`body::GATHER`), and a gathered piece fills
// the poll's count: under a flood of such bodies a new client waits for each flooding
// connection's one gathered piece a poll (#2644; hyper gives one chunk a poll), and a body that
// has arrived takes a poll for each gathered piece rather than for each two chunks (#3105). The
// piece handed over with the request is one chunk, and the body's end costs no poll of its own.
#[tokio::test]
async fn a_handler_is_given_a_ready_body_of_one_byte_chunks_gathered_a_poll_at_a_time() {
    let sizes = Arc::new(Mutex::new(Vec::new()));
    let polled = poll_arrived(reads_all(&sizes));
    polled.assert_gathered();
    assert_eq!(*sizes.lock().unwrap(), Arrived::gathered(), "the size of each piece");
    let length = Arrived::CHUNKS.to_string();
    assert_eq!(framed(&polled.wire, "case", ("content-length", length.as_bytes())), b"a".repeat(Arrived::CHUNKS));
}

// A body of more one-byte chunks than one piece gathers takes a poll for each gathered piece: a
// piece that gathered fills the count by itself, so behind the piece the app takes first a poll
// gives it one such piece, however many more the read holds. This is the bound that keeps a
// flood of small chunks to a poll for each `body::GATHER` bytes; counting a gathered piece as one
// would give the app two of them a poll.
#[tokio::test]
async fn a_handler_is_given_one_gathered_piece_a_poll() {
    const MANY: usize = 200;
    let expected = Arrived::gathered_of(MANY);
    let full = expected.len() - 2;
    let sizes = Arc::new(Mutex::new(Vec::new()));
    let polled = poll_sent(Arrived::many(MANY, b"1\r\na\r\n"), reads_all(&sizes));
    assert_eq!(*sizes.lock().unwrap(), expected, "the size of each piece");
    // The first poll: the piece handed over and the first gathered piece, which ends it. Each
    // next: the last poll's gathered piece and one more, which ends it; the last takes two, as
    // the body's end follows its second.
    let mut taken = vec![1; full + 1];
    taken[full] = 2;
    let mut wakes = vec![1; full + 1];
    wakes[full] = 0;
    assert_eq!(polled.taken, taken, "pieces taken in each poll");
    assert_eq!(polled.woken, wakes, "wakes in each poll");
    let length = MANY.to_string();
    assert_eq!(framed(&polled.wire, "case", ("content-length", length.as_bytes())), b"a".repeat(MANY));
}

// Chunks that are not gathered (here each has an extension, which only the decoder reads) are
// given two pieces a poll as before: the count still bounds a flood of them. The piece handed
// over with the request is one of the first poll's two.
#[tokio::test]
async fn a_handler_is_given_a_ready_body_of_chunks_it_cannot_gather_two_pieces_a_poll() {
    let sizes = Arc::new(Mutex::new(Vec::new()));
    let polled = poll_sent(Arrived::chunked(b"1;x\r\na\r\n"), reads_all(&sizes));
    polled.assert_two_a_poll();
    assert_eq!(*sizes.lock().unwrap(), [1; Arrived::CHUNKS], "the size of each piece");
    let length = Arrived::CHUNKS.to_string();
    assert_eq!(framed(&polled.wire, "case", ("content-length", length.as_bytes())), b"a".repeat(Arrived::CHUNKS));
}

// The same for an answer that streams from that body (an echo): each piece it is given comes
// straight back as one of its own, a chunk for each gathered piece, and the count is kept across
// those turns of one poll, the piece handed over with the request first.
#[tokio::test]
async fn an_echo_is_given_a_ready_body_of_one_byte_chunks_gathered_a_poll_at_a_time() {
    let polled = poll_arrived(|request, taken| {
        let pieces = request.into_body().into_data_stream().inspect(move |_| {
            taken.fetch_add(1, Relaxed);
        });
        Box::pin(ready(reply("case", Body::from_stream(pieces))))
    });
    polled.assert_gathered();
    assert_eq!(framed(&polled.wire, "case", ("transfer-encoding", b"chunked")), Arrived::echoed());
}

// A handler that takes the piece handed over with its request, asks for the next and answers
// in that poll with a stream of the rest leaves the piece that fills the count, here gathered
// chunks, to the look before its answer's first write. The answer takes that piece in the same
// poll, and its next ask, past the count, ends the poll with the task woken again
// (`Fed::Spent`): two pieces and two wakes in the first poll. In each next, the look gives the
// answer a gathered piece, which fills the count and wakes the task, the answer takes it in that
// poll, and its next ask ends the poll with a second wake: a piece and two wakes a poll, the last
// poll's piece the rest, which the body's end follows with no wake.
#[tokio::test]
async fn an_answer_that_takes_the_piece_filling_the_count_ends_the_poll_at_its_next_ask() {
    let polled = poll_arrived(|request, taken| {
        Box::pin(async move {
            let mut pieces = request.into_body().into_data_stream();
            let first = pieces.next().await.expect("the piece handed over").unwrap();
            taken.fetch_add(1, Relaxed);
            let asked = poll_fn(|cx| Poll::Ready(pieces.poll_next_unpin(cx).is_pending())).await;
            assert!(asked, "only the piece handed over is given before the handler answers");
            let rest = pieces.inspect(move |_| {
                taken.fetch_add(1, Relaxed);
            });
            reply("case", Body::from_stream(stream::iter([Ok(first)]).chain(rest)))
        })
    });
    // The gathered pieces behind the one handed over, and a poll for each.
    let polls = Arrived::gathered().len() - 1;
    let mut taken = vec![1; polls];
    taken[0] = 2;
    assert_eq!(polled.taken, taken, "pieces taken in each poll");
    let mut wakes = vec![2; polls];
    wakes[polls - 1] = 0;
    assert_eq!(polled.woken, wakes, "wakes in each poll");
    assert_eq!(framed(&polled.wire, "case", ("transfer-encoding", b"chunked")), Arrived::echoed());
}

// Each request answered in one poll begins its own count. The first of two that came in one
// read takes both its pieces and its end in that poll (the end past the count); the second,
// made in the same poll, is still handed its first piece, which its handler takes before it
// drops the body unfinished and answers.
#[tokio::test]
async fn a_request_behind_one_that_filled_the_count_is_handed_its_first_piece() {
    let first = "POST /first HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\n\r\n1\r\na\r\n1\r\nb\r\n0\r\n\r\n";
    let second =
        "POST /second HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n1\r\nc\r\n0\r\n\r\n";
    let polled = poll_sent([first, second].concat().into_bytes(), |request, taken| {
        Box::pin(async move {
            let tag = if request.uri().path() == "/first" { "first" } else { "second" };
            let mut pieces = request.into_body().into_data_stream();
            let mut body = Vec::new();
            if tag == "first" {
                while let Some(piece) = pieces.next().await {
                    taken.fetch_add(1, Relaxed);
                    body.extend_from_slice(&piece.unwrap());
                }
            } else if let Poll::Ready(Some(piece)) = poll_fn(|cx| Poll::Ready(pieces.poll_next_unpin(cx))).await {
                taken.fetch_add(1, Relaxed);
                body.extend_from_slice(&piece.unwrap());
            }
            drop(pieces);
            reply(tag, Body::from(body))
        })
    });
    assert_eq!(polled.taken, [3], "pieces taken: the first request's two and the second's handed over");
    assert_eq!(polled.woken, [0], "wakes");
    let rest = framed(&polled.wire, "first", ("content-length", b"2")).strip_prefix(b"ab").expect("the first body");
    assert_eq!(framed(rest, "second", ("content-length", b"1")), b"c");
}
