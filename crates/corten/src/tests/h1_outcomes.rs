//! Fixed response-side outcomes on each connection where the differential gate has no fixture.

use super::h1::{several, undated};
use super::h1_fuzz::{count_panics, serve_app, Piped, PANICS};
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

#[tokio::test(start_paused = true)]
async fn a_response_version_http1_cannot_say_is_refused_without_a_panic() {
    count_panics();
    // An upgrade the route does not take: Corten's own connection hands the rest to hyper here.
    const HANDED: &str = "GET /case HTTP/1.1\r\nhost: localhost\r\nconnection: upgrade\r\nupgrade: test\r\n\r\n";
    // hyper writes an answer to HTTP/1.0 as HTTP/1.0 whatever version it is marked with.
    const OLD: &str = "GET /case HTTP/1.0\r\nhost: localhost\r\n\r\n";
    for version in [http::Version::HTTP_3, http::Version::HTTP_09] {
        for (name, request) in [("HTTP/1.1", CASE), ("handed to hyper", HANDED), ("HTTP/1.0", OLD)] {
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
                            Ok(Bytes::from_static(b"never sent"))
                        }));
                        let mut response = reply("case", body);
                        *response.version_mut() = version;
                        response
                    }
                };
                let panics = PANICS.get();
                let mut client = connect(app(&ran, case), own, PIPE);
                client.write_all([BEFORE, request, AFTER].concat().as_bytes()).await.unwrap();
                let wire = eof(&mut client).await;
                let scenario = (version, name, own);
                assert_eq!(PANICS.get(), panics, "{scenario:?}; a refusal is not a panic");
                assert!(tagged(&wire, "before").is_empty(), "{scenario:?}; no part of the refused answer");
                assert_eq!(polled.load(Relaxed), 0, "{scenario:?}; refused before the body");
                assert_eq!(*ran.lock().unwrap(), ["before", "case"], "{scenario:?}");
                replies.push(undated(&wire));
            }
            assert_eq!(replies[0], replies[1], "{version:?}, {name}");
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
