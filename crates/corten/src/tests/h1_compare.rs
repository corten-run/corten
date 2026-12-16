//! Fixed HTTP/1.1 boundary comparisons beside the generated gate. Check both what reaches the
//! client and which tagged requests the connection dispatches to the app.

use super::h1::{find, undated, Dice};
use super::h1_fuzz::{
    app, class_by_bytes, exchange, judge, last_request, mix, mutate, serve_app, Outcome, Piped, Sent, Stream, Verdict,
    BOTH_FRAMINGS, CHUNK_LINE, EXTRA_CODING, WIDE,
};
use super::{header, http, Duration, OuterFn, Request, ServiceExt, StatusCode};
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, DuplexStream, ReadBuf};
use tokio::sync::{mpsc, Notify};

const HEAD_LIMIT: usize = 32 * 1024;
const TAG: &str = "x-compare-tag";
const END: &str = "\r\n\r\n";
const QUIET: Duration = Duration::from_millis(1);
const SOON: Duration = Duration::from_secs(5);

#[derive(Default)]
struct IoNotes {
    first_read: Mutex<Option<(usize, usize)>>,
    write_pending: AtomicBool,
}

/// The same pipe, recording the first read's offered and filled lengths and the most recent
/// write poll. The wrapper preserves the pipe's IO behavior and does not add any waits.
struct ObservedIo {
    pipe: DuplexStream,
    notes: Option<Arc<IoNotes>>,
}

impl AsyncRead for ObservedIo {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let offered = buf.remaining();
        let result = Pin::new(&mut self.pipe).poll_read(cx, buf);
        let took = offered - buf.remaining();
        if let Some(notes) = self.notes.as_ref().filter(|_| took != 0) {
            notes.first_read.lock().unwrap().get_or_insert((offered, took));
        }
        result
    }
}

impl AsyncWrite for ObservedIo {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bytes: &[u8]) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.pipe).poll_write(cx, bytes);
        self.record_write(&result);
        result
    }

    fn poll_write_vectored(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.pipe).poll_write_vectored(cx, bufs);
        self.record_write(&result);
        result
    }

    fn is_write_vectored(&self) -> bool {
        self.pipe.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.pipe).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.pipe).poll_shutdown(cx)
    }
}

impl ObservedIo {
    fn record_write(&self, result: &Poll<io::Result<usize>>) {
        if let Some(notes) = &self.notes {
            notes.write_pending.store(result.is_pending(), Relaxed);
        }
    }
}

#[derive(Default)]
struct Ledger {
    calls: Mutex<Vec<(String, usize)>>,
    turn: AtomicUsize,
    called: Notify,
}

struct Server {
    connect: mpsc::UnboundedSender<DuplexStream>,
    ledger: Arc<Ledger>,
    next_notes: Arc<Mutex<Option<Arc<IoNotes>>>>,
}

impl Server {
    fn new(own: bool, limit: usize, observe: bool) -> Self {
        let ledger = Arc::new(Ledger::default());
        let layer = OuterFn({
            let ledger = ledger.clone();
            move |req: Request, inner: crate::Router| {
                // The gate's final request has a tag in its target instead of a header.
                let tag = req.headers().get(TAG).cloned().unwrap_or_else(|| {
                    assert_eq!(req.uri().path_and_query().unwrap().as_str(), "/seen?last=0");
                    http::HeaderValue::from_static("last")
                });
                let not_modified = req.uri().path() == "/empty";
                ledger.calls.lock().unwrap().push((tag.to_str().unwrap().to_owned(), ledger.turn.load(Relaxed)));
                ledger.called.notify_one();
                async move {
                    let mut answer = inner.oneshot(req).await.unwrap();
                    if not_modified {
                        *answer.status_mut() = StatusCode::NOT_MODIFIED;
                        answer.headers_mut().insert(header::ETAG, http::HeaderValue::from_static("\"v1\""));
                    }
                    answer.headers_mut().insert(TAG, tag);
                    answer
                }
            }
        });
        let app = app().layer(layer);
        let next_notes = Arc::new(Mutex::new(None));
        let connect = if observe {
            let (connect, accepted) = mpsc::unbounded_channel();
            let next = next_notes.clone();
            let wrap = move |pipe| {
                let notes = next.lock().unwrap().take();
                std::future::ready(Ok::<_, std::convert::Infallible>((ObservedIo { pipe, notes }, ())))
            };
            let app = app.test_connection(own).max_request_head(limit);
            tokio::spawn(crate::app::run(vec![Piped(accepted)], wrap, app, std::future::pending()));
            connect
        } else {
            serve_app(app, own, limit)
        };
        Self { connect, ledger, next_notes }
    }

    fn pair(limit: usize) -> [Self; 2] {
        [false, true].map(|own| Self::new(own, limit, false))
    }

    fn observed_pair(limit: usize) -> [Self; 2] {
        [false, true].map(|own| Self::new(own, limit, true))
    }

    fn observe_next(&self) -> Arc<IoNotes> {
        let notes = Arc::new(IoNotes::default());
        let prior = self.next_notes.lock().unwrap().replace(notes.clone());
        assert!(prior.is_none(), "the previous connection took its recorder");
        notes
    }

    fn take_calls(&self) -> Vec<(String, usize)> {
        std::mem::take(&mut *self.ledger.calls.lock().unwrap())
    }
}

fn head(method: &str, target: &str, tag: &str, fields: &str) -> String {
    format!("{method} {target} HTTP/1.1\r\nhost: localhost\r\n{TAG}: {tag}\r\n{fields}\r\n")
}

fn sized_head(method: &str, path: &str, tag: &str, bytes: usize) -> String {
    let overhead = head(method, path, tag, "x-pad: \r\n").len();
    head(method, path, tag, &format!("x-pad: {}\r\n", "v".repeat(bytes - overhead)))
}

fn stream(writes: Vec<Vec<u8>>) -> Stream {
    assert!(writes.iter().all(|write| !write.is_empty() && write.len() < WIDE));
    Stream { index: 0, writes, closes: false, pipe: WIDE }
}

fn split(sent: &str, at: usize) -> Stream {
    let (left, right) = sent.as_bytes().split_at(at);
    let stream = stream(vec![left.to_vec(), right.to_vec()]);
    assert_eq!(stream.writes[0].len(), at);
    assert_eq!(stream.writes.concat(), sent.as_bytes());
    stream
}

#[derive(Clone, Copy)]
enum Reply {
    Text,
    Head,
    Json,
    NoContent,
    NotModified,
    Seen,
    /// The route that says what it was given, for a body of five bytes it read: the fingerprint
    /// its answer must carry ([`fingerprint`]), which holds those bytes and the head's parts.
    ReadFive(u64),
    /// The same route, for a body that failed where it read it.
    Failed,
    /// The app's refusal of a head whose `Host` it does not take.
    BadHost,
    UriTooLong,
    TooLarge,
    /// The connection's own refusal of a malformed head.
    BadRequest,
    UnsupportedCoding,
}

use Reply::*;

impl Reply {
    /// The connection's own refusal: no handler runs, and the connection closes behind it.
    fn refused(self) -> bool {
        matches!(self, UriTooLong | TooLarge | BadRequest | UnsupportedCoding)
    }

    /// The connection closes behind this answer: a refusal, or a body that failed.
    fn closes(self) -> bool {
        self.refused() || matches!(self, Failed)
    }

    /// How an answer of the route that says what it was given ends.
    fn seen(self) -> Option<&'static [u8]> {
        match self {
            Seen => Some(b" body 0"),
            ReadFive(_) => Some(b" body 5"),
            Failed => Some(b" body failed"),
            _ => None,
        }
    }
}

/// What the route that says what it was given (`h1_fuzz::seen`) answers for an HTTP/1.1 request
/// with this method and target, these header lines in the order the request's map gives them
/// (each name's values together, the names in the order each first came), and this body.
fn fingerprint(method: &str, target: &str, fields: &[(&str, &str)], body: &[u8]) -> u64 {
    let mut state = 0xcbf2_9ce4_8422_2325;
    for part in [method, target, "HTTP/1.1"] {
        mix(&mut state, part.as_bytes());
    }
    for (name, value) in fields {
        mix(&mut state, name.as_bytes());
        mix(&mut state, value.as_bytes());
    }
    mix(&mut state, body);
    state
}

/// Prove each answer is complete, not just that the two connections send the same bytes. These
/// fixtures use only sized or bodiless answers, including HEAD with a nonzero advertised length.
fn check_answers(label: &str, mut wire: &[u8], expected: &[(&str, Reply)]) {
    for &(tag, reply) in expected {
        let (status, length, body) = match reply {
            Text => (200, Some(b"2".as_slice()), b"hi".as_slice()),
            Head => (200, Some(b"2".as_slice()), b"".as_slice()),
            Json => (200, Some(b"11".as_slice()), br#"{"ok":true}"#.as_slice()),
            NoContent => (204, None, b"".as_slice()),
            NotModified => (304, None, b"".as_slice()),
            Seen | ReadFive(_) => (200, Some(b"28".as_slice()), b"".as_slice()),
            Failed => (200, Some(b"33".as_slice()), b"".as_slice()),
            BadHost => (400, Some(b"12".as_slice()), b"Bad request.".as_slice()),
            UriTooLong => (414, Some(b"0".as_slice()), b"".as_slice()),
            TooLarge => (431, Some(b"0".as_slice()), b"".as_slice()),
            BadRequest => (400, Some(b"0".as_slice()), b"".as_slice()),
            UnsupportedCoding => (501, Some(b"0".as_slice()), b"".as_slice()),
        };
        let mut fields = [httparse::EMPTY_HEADER; 32];
        let mut parsed = httparse::Response::new(&mut fields);
        let httparse::Status::Complete(end) = parsed.parse(wire).unwrap() else {
            panic!("{label}, {tag}: incomplete answer head");
        };
        assert_eq!(parsed.code, Some(status), "{label}, {tag}: status");
        let field = |name| {
            let mut values = parsed.headers.iter().filter(|field| field.name == name);
            let first = values.next().map(|field| field.value);
            assert!(values.next().is_none(), "{label}, {tag}: repeated {name}");
            first
        };
        assert_eq!(field(TAG), (!tag.is_empty()).then_some(tag.as_bytes()), "{label}, {tag}: response tag");
        assert_eq!(field("content-length"), length, "{label}, {tag}: content-length");
        assert_eq!(field("transfer-encoding"), None, "{label}, {tag}: transfer-encoding");
        if matches!(reply, NotModified) {
            assert_eq!(field("etag"), Some(b"\"v1\"".as_slice()), "{label}, {tag}: etag");
        }
        let size =
            if reply.seen().is_some() { std::str::from_utf8(length.unwrap()).unwrap().parse().unwrap() } else { body.len() };
        let (got, rest) = wire[end..].split_at_checked(size).unwrap_or_else(|| panic!("{label}, {tag}: incomplete body"));
        if let ReadFive(expected) = reply {
            let got = String::from_utf8_lossy(got);
            assert_eq!(got, format!("seen {expected:016x} body 5"), "{label}, {tag}: the head and the five bytes the app read");
        } else if let Some(ending) = reply.seen() {
            assert!(got.starts_with(b"seen ") && got.ends_with(ending), "{label}, {tag}: bad fingerprint");
            assert!(got[5..21].iter().all(u8::is_ascii_hexdigit), "{label}, {tag}: bad fingerprint");
        } else {
            assert_eq!(got, body, "{label}, {tag}: body");
        }
        wire = rest;
    }
    assert!(wire.is_empty(), "{label}: {} unexpected bytes after the answers", wire.len());
}

fn closes_before_sentinel(expected: &[(&str, Reply)]) -> bool {
    expected.last().is_some_and(|(_, reply)| reply.closes())
}

fn check_wire(label: &str, outcome: &Outcome, expected: &[(&str, Reply)]) {
    check_closing(label, outcome, expected, closes_before_sentinel(expected));
}

/// [`check_wire`], with whether the connection closes before the sentinel given: an answer that
/// closes on one connection only does not say it.
fn check_closing(label: &str, outcome: &Outcome, expected: &[(&str, Reply)], closes: bool) {
    assert_eq!(outcome.closed, closes, "{label}: close before sending the sentinel");
    assert!(outcome.closed_after, "{label}: no close after the final answer");
    check_answers(label, &outcome.before.0, expected);
    check_answers(label, &outcome.after.0, if closes { &[] } else { &[("last", Seen)] });
}

fn check_tags<'a>(label: &str, calls: &[(String, usize)], wanted: impl IntoIterator<Item = &'a str>) {
    let tags = calls.iter().map(|(tag, _)| tag.as_str()).collect::<Vec<_>>();
    assert_eq!(tags, wanted.into_iter().collect::<Vec<_>>(), "{label}: dispatch order and count");
}

fn check_calls(label: &str, calls: &[(String, usize)], expected: &[(&str, Reply)]) {
    check_dispatch(label, calls, expected, closes_before_sentinel(expected));
}

fn check_dispatch(label: &str, calls: &[(String, usize)], expected: &[(&str, Reply)], closes: bool) {
    let tags = expected.iter().filter(|(_, reply)| !reply.refused()).map(|(tag, _)| *tag);
    check_tags(label, calls, tags.chain((!closes).then_some("last")));
}

async fn compare(servers: &[Server; 2], label: &str, stream: &Stream, expected: &[(&str, Reply)]) -> [Vec<(String, usize)>; 2] {
    let (hyper, own) = (exchange(&servers[0].connect, stream).await, exchange(&servers[1].connect, stream).await);
    assert_eq!(own, hyper, "{label}: wire bytes and close, with only Date normalized");
    let calls = servers.each_ref().map(Server::take_calls);
    for (name, wire, calls) in [("hyper", &hyper, &calls[0]), ("own", &own, &calls[1])] {
        let label = format!("{label}, {name}");
        check_wire(&label, wire, expected);
        check_calls(&label, calls, expected);
    }
    calls
}

/// Take only the answers ready while the client is holding the next write. Paused time advances
/// once the server and the reader are both waiting, so the timeout is not a wall-clock delay.
async fn read_quiet(client: &mut DuplexStream, label: &str) -> Sent {
    let mut wire = Vec::new();
    let read = async {
        let mut bytes = [0; 4096];
        loop {
            let count = client.read(&mut bytes).await.unwrap();
            if count == 0 {
                break;
            }
            wire.extend_from_slice(&bytes[..count]);
        }
    };
    assert!(tokio::time::timeout(QUIET, read).await.is_err(), "{label}: closed before the next write");
    Sent(undated(&wire))
}

async fn staged_pipeline(
    server: &Server,
    label: &str,
    sent: &str,
    at: usize,
    expected: &[(&str, Reply)],
    early: usize,
) -> [Sent; 3] {
    let (mut client, peer) = tokio::io::duplex(WIDE);
    server.connect.send(peer).unwrap();
    let (left, right) = sent.split_at(at);
    assert_eq!(left.matches(END).count(), early, "{label}: complete heads in the first write");
    let mut wires = [Sent::default(), Sent::default()];
    let writes = [("first write", left, &expected[..early]), ("second write", right, &expected[early..])];
    for (received, (phase, write, expected)) in wires.iter_mut().zip(writes) {
        let label = format!("{label}, {phase}");
        client.write_all(write.as_bytes()).await.unwrap();
        *received = read_quiet(&mut client, &label).await;
        check_answers(&label, &received.0, expected);
        check_tags(&label, &server.take_calls(), expected.iter().map(|(tag, _)| *tag));
    }
    client.write_all(last_request(0).as_bytes()).await.unwrap();
    let mut wire = Vec::new();
    tokio::time::timeout(SOON, client.read_to_end(&mut wire)).await.expect("the sentinel closes the connection").unwrap();
    wire = undated(&wire);
    check_answers(label, &wire, &[("last", Seen)]);
    check_tags(label, &server.take_calls(), ["last"]);
    let [first, second] = wires;
    [first, second, Sent(wire)]
}

#[tokio::test(start_paused = true)]
async fn mixed_pipeline_ends_around_the_first_read_sizes() {
    // Corten's FIRST and locked hyper 1.13.1's INIT_BUFFER_SIZE, respectively.
    const CORTEN_READ: usize = 2_560;
    const HYPER_READ: usize = 8_192;
    let servers = Server::observed_pair(HEAD_LIMIT);
    let prefix = head("GET", "/json", "json", "") + &head("HEAD", "/", "head", "");
    let suffix = head("GET", "/none", "none", "");
    let expected = [("json", Json), ("head", Head), ("seam", Text), ("none", NoContent)];
    for at in [CORTEN_READ, HYPER_READ] {
        for offset in [-1, 0, 1] {
            let end = at.checked_add_signed(offset).unwrap();
            let padded = sized_head("GET", "/", "seam", end - prefix.len());
            assert_eq!(prefix.len() + find(padded.as_bytes(), END.as_bytes()).unwrap() + END.len(), end);
            let sent = format!("{prefix}{padded}{suffix}");
            assert!(sent.len() > at, "the first write can fill the read at the selected boundary");
            let label = format!("read {at}, request ends at {end}");
            let notes = servers.each_ref().map(Server::observe_next);
            compare(&servers, &label, &stream(vec![sent.as_bytes().to_vec()]), &expected).await;
            for (name, note, offered) in [("hyper", &notes[0], HYPER_READ), ("own", &notes[1], CORTEN_READ)] {
                assert_eq!(
                    *note.first_read.lock().unwrap(),
                    Some((offered, offered.min(sent.len()))),
                    "{label}, {name}: first read offered and taken in the single write"
                );
            }

            let early = if offset <= 0 { 3 } else { 2 };
            let hyper = staged_pipeline(&servers[0], &format!("{label}, hyper"), &sent, at, &expected, early).await;
            let own = staged_pipeline(&servers[1], &format!("{label}, own"), &sent, at, &expected, early).await;
            assert_eq!(own, hyper, "{label}: split replies, with only Date normalized");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn mixed_pipelines_dispatch_at_most_sixteen_before_another_task_runs() {
    let servers = Server::pair(HEAD_LIMIT);
    // This is a fairness ceiling, not a check of exactly where either connection yields.
    // The notified task's turn can also advance when a connection waits for another reason.
    let watchers = servers.each_ref().map(|server| {
        let ledger = server.ledger.clone();
        tokio::spawn(async move {
            loop {
                ledger.called.notified().await;
                ledger.turn.fetch_add(1, Relaxed);
            }
        })
    });
    for count in [15, 16, 17, 33] {
        let tags = (0..count).map(|i| format!("turn-{i:02}")).collect::<Vec<_>>();
        let mut sent = String::new();
        let expected = tags
            .iter()
            .enumerate()
            .map(|(i, tag)| {
                let (method, path, reply) = [("GET", "/", Text), ("GET", "/json", Json), ("HEAD", "/", Head)][i % 3];
                sent.push_str(&head(method, path, tag, ""));
                (tag.as_str(), reply)
            })
            .collect::<Vec<_>>();
        assert_eq!(sent.matches(END).count(), count);
        assert!(sent.len() < crate::h1::FIRST, "all heads fit in the first read");
        let label = format!("pipeline of {count}");
        let calls = compare(&servers, &label, &stream(vec![sent.into_bytes()]), &expected).await;
        for (name, calls) in [("hyper", &calls[0]), ("own", &calls[1])] {
            let longest = calls[..count].chunk_by(|a, b| a.1 == b.1).map(<[_]>::len).max().unwrap();
            assert!(longest <= 16, "{label}, {name}: {longest} dispatches without another task's turn");
        }
    }
    for watcher in watchers {
        watcher.abort();
    }
}

#[tokio::test(start_paused = true)]
async fn complete_heads_at_other_limits() {
    for limit in [512usize, 4_096, 16_384, 65_536] {
        let servers = Server::pair(limit);
        for offset in [-1, 0, 1] {
            let size = limit.checked_add_signed(offset).unwrap();
            let probe = sized_head("GET", "/", "limit", size);
            assert_eq!(find(probe.as_bytes(), END.as_bytes()).unwrap() + END.len(), size);
            for behind in [false, true] {
                let mut sent = String::new();
                let mut expected = Vec::new();
                if behind {
                    sent.push_str(&head("GET", "/json", "prior", ""));
                    expected.push(("prior", Json));
                }
                sent.push_str(&probe);
                expected.push(if offset > 0 { ("", TooLarge) } else { ("limit", Text) });
                let label = format!("head of {size}, cap {limit}, behind an answer: {behind}");
                compare(&servers, &label, &stream(vec![sent.into_bytes()]), &expected).await;
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn target_and_header_name_at_and_over_the_limit_in_separate_writes() {
    let servers = Server::pair(128 * 1024);
    let target = |len| format!("/seen?p={}", "v".repeat(len - "/seen?p=".len()));
    for extra in [0, 1] {
        let (target_len, name_len) = (65_534 + extra, 65_535 + extra);
        let (target, name) = (target(target_len), "n".repeat(name_len));
        let cases = [
            ("target", target_len, head("GET", &target, "target", ""), target, UriTooLong),
            ("name", name_len, head("GET", "/seen", "name", &format!("{name}: 1\r\n")), name, TooLarge),
        ];
        for (tag, len, sent, field, refusal) in cases {
            assert_eq!(field.len(), len);
            let start = find(sent.as_bytes(), field.as_bytes()).unwrap();
            let expected = [if extra == 0 { (tag, Seen) } else { ("", refusal) }];
            for offset in [1, len / 2, len - 1] {
                let label = format!("{tag} of {len} bytes split {offset} bytes into its field");
                compare(&servers, &label, &split(&sent, start + offset), &expected).await;
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn two_fixed_edits_of_ordinary_header_lines() {
    let servers = Server::pair(HEAD_LIMIT);
    let first = |fields| head("GET", "/seen", "one", fields);
    let second = |fields| head("GET", "/seen", "two", fields);
    let cases = [
        (
            "duplicate x-a then swap it with x-b",
            [4, 17],
            [first("x-a: 1\r\nx-b: 2\r\n"), first("x-a: 1\r\nx-a: 1\r\nx-b: 2\r\n"), first("x-b: 2\r\nx-a: 1\r\nx-a: 1\r\n")],
            &[("one", Seen)][..],
        ),
        (
            "drop x-b then swap x-c and x-d in the next request",
            [105, 713],
            [
                first("x-a: 1\r\nx-b: 2\r\n") + &second("x-c: 3\r\nx-d: 4\r\n"),
                first("x-a: 1\r\n") + &second("x-c: 3\r\nx-d: 4\r\n"),
                first("x-a: 1\r\n") + &second("x-d: 4\r\nx-c: 3\r\n"),
            ],
            &[("one", Seen), ("two", Seen)][..],
        ),
    ];
    for (label, [a, b], [base, first, second], expected) in cases {
        let once = mutate(&mut Dice(a), base.into_bytes());
        assert_eq!(once, first.as_bytes(), "{label}: first edit");
        let twice = mutate(&mut Dice(b), once);
        assert_eq!(twice, second.as_bytes(), "{label}: second edit");
        compare(&servers, label, &stream(vec![twice]), expected).await;
    }
}

/// Sends `sent` to both connections, which must differ by `class` of the gate's list and by
/// nothing else, as the gate judges a stream ([`judge`]), with Corten's own count of that class's
/// refusals moved by one; then checks each connection's answers, dispatches and close.
async fn compare_listed(
    servers: &[Server; 2],
    label: &str,
    sent: &str,
    class: &'static str,
    (hyper_expected, hyper_closes): (&[(&str, Reply)], bool),
    own_expected: &[(&str, Reply)],
) {
    let stream = stream(vec![sent.as_bytes().to_vec()]);
    let hyper = exchange(&servers[0].connect, &stream).await;
    let counts = || {
        (
            crate::h1::head::BOTH_FRAMINGS.get(),
            crate::h1::body::SIZE_LINES.get(),
            crate::h1::head::UNSUPPORTED_CODINGS.get(),
        )
    };
    let before = counts();
    let own = exchange(&servers[1].connect, &stream).await;
    let after = counts();
    let counted = match (after.0 - before.0, after.1 - before.1, after.2 - before.2) {
        (1, 0, 0) => Some(BOTH_FRAMINGS),
        (0, 1, 0) => Some(CHUNK_LINE),
        (0, 0, 1) => Some(EXTRA_CODING),
        _ => None,
    };
    assert_eq!(counted, Some(class), "{label}: own's count of the class's refusals");
    // What both were sent, the gate's last request included where either answered it.
    let mut bytes = sent.as_bytes().to_vec();
    if !(hyper.after.0.is_empty() && own.after.0.is_empty()) {
        bytes.extend_from_slice(last_request(stream.index).as_bytes());
    }
    let stricter = class_by_bytes(&bytes, &own, HEAD_LIMIT).filter(|(found, ..)| *found == class);
    assert_eq!(judge(&hyper, &own, false, stricter), Verdict::Listed(class), "{label}:\n  hyper {hyper:?}\n  own   {own:?}");
    let calls = servers.each_ref().map(Server::take_calls);
    let hyper_label = format!("{label}, hyper");
    check_closing(&hyper_label, &hyper, hyper_expected, hyper_closes);
    check_dispatch(&hyper_label, &calls[0], hyper_expected, hyper_closes);
    check_wire(&format!("{label}, own"), &own, own_expected);
    check_calls(&format!("{label}, own"), &calls[1], own_expected);
}

/// Two edits in one request that each change its framing or its refusal, which the gate's one
/// random change to a stream does not compose (`docs/design.md#choice-own-http1`, what the gate
/// does not send). Each request comes behind an answered one and before one more. Where the two
/// connections answer alike, both are held to the answers expected; where they differ, it is by
/// the class the gate's list records for that request, and by nothing else.
#[tokio::test(start_paused = true)]
async fn two_edits_that_each_change_framing_or_refusal() {
    let servers = Server::pair(HEAD_LIMIT);
    let prior = head("GET", "/json", "prior", "");
    let behind = head("GET", "/", "behind", "");
    let post = |tag: &str, fields: &str, body: &str| format!("{prior}{}{body}{behind}", head("POST", "/seen", tag, fields));
    let chunked = "5\r\nhello\r\n0\r\n\r\n";
    let te = "transfer-encoding: chunked\r\n";
    // A head of `size` bytes with a second `Host` line, the last of its lines.
    let two_hosts = |tag: &str, size: usize, host: &str| {
        let line = format!("host: {host}\r\n");
        let request = sized_head("GET", "/", tag, size - line.len()).replacen(END, &format!("\r\n{line}\r\n"), 1);
        assert_eq!(find(request.as_bytes(), END.as_bytes()).unwrap() + END.len(), size);
        format!("{prior}{request}{behind}")
    };
    let long_extension = format!("5;{}\r\nhello\r\n0\r\nx-t: 1\r\n\r\n", "e".repeat(16 * 1024));
    let refused = &[("prior", Json), ("", BadRequest)][..];
    let alike = [
        // Lengths that differ refuse the head before the coding is read.
        (
            "two lengths that differ, then chunked",
            post("a1", &format!("content-length: 5\r\ncontent-length: 7\r\n{te}"), chunked),
            refused,
        ),
        (
            "chunked folded onto another coding with a bare LF",
            post("b1", "transfer-encoding: gzip\n chunked\r\n", chunked),
            refused,
        ),
        ("an empty length folded with a bare LF", post("b2", "content-length:\n 5\r\n", "hello"), refused),
        ("a length folded, the fold ended by a bare LF", post("b3", "content-length: 5\r\n 5\n", "hello"), refused),
        ("a length ended by a bare LF, then folded", post("b4", "content-length: 5\n\t5\n", "hello"), refused),
        // The extension fails the body before its trailers are read.
        (
            "an extension with a bare LF, then a trailer",
            post("c1", te, "5;a\nhello\r\n0\r\nx-t: 1\r\n\r\n"),
            &[("prior", Json), ("c1", Failed)][..],
        ),
        ("extensions of 16 KiB, then a trailer", post("c2", te, &long_extension), &[("prior", Json), ("c2", Failed)][..]),
        (
            "an extension with a bare CR, then a trailer with a bare LF",
            post("c3", te, "5;a\rb\r\nhello\r\n0\r\nx-t: 1\n\r\n"),
            &[("prior", Json), ("c3", Failed)][..],
        ),
        // Over the limit the head is refused as too large before its lines are read.
        (
            "a head over the limit with a second Host",
            two_hosts("d1", HEAD_LIMIT + 1, "other"),
            &[("prior", Json), ("", TooLarge)][..],
        ),
        (
            "a head over the limit with Host twice",
            two_hosts("d2", HEAD_LIMIT + 1, "localhost"),
            &[("prior", Json), ("", TooLarge)][..],
        ),
        // At the limit the app refuses the second Host, and the connection goes on.
        (
            "a head at the limit with a second Host",
            two_hosts("d3", HEAD_LIMIT, "other"),
            &[("prior", Json), ("d3", BadHost), ("behind", Text)][..],
        ),
        (
            "a head at the limit with Host twice",
            two_hosts("d4", HEAD_LIMIT, "localhost"),
            &[("prior", Json), ("d4", BadHost), ("behind", Text)][..],
        ),
    ];
    for (label, sent, expected) in alike {
        compare(&servers, label, &stream(vec![sent.into_bytes()]), expected).await;
    }

    // A length and chunks: Corten's connection refuses the head, and hyper's reads the chunks and
    // closes behind its answer (the third class).
    // hyper's app is given the chunks' five bytes, `hello`, and the head's lines without a
    // length: hyper drops the lengths before `chunked` from its map and skips those after it.
    let read = |tag: &str| {
        let fields = [("host", "localhost"), (TAG, tag), ("transfer-encoding", "chunked")];
        ReadFive(fingerprint("POST", "/seen", &fields, b"hello"))
    };
    let both = [
        ("a length, chunked, then another length", format!("content-length: 5\r\n{te}content-length: 7\r\n"), "a2"),
        ("chunked, then two lengths that differ", format!("{te}content-length: 5\r\ncontent-length: 7\r\n"), "a3"),
        ("the same length twice, then chunked", format!("content-length: 5\r\ncontent-length: 5\r\n{te}"), "a4"),
    ];
    for (label, fields, tag) in both {
        let hyper = [("prior", Json), (tag, read(tag))];
        compare_listed(&servers, label, &post(tag, &fields, chunked), BOTH_FRAMINGS, (&hyper, true), refused).await;
    }
    // hyper passes the dechunked bytes unchanged and dispatches the request behind them.
    // Own must dispatch neither, even with the entire pipeline already buffered.
    let fields = [("host", "localhost"), (TAG, "a5"), ("transfer-encoding", "gzip, chunked")];
    let coded = ReadFive(fingerprint("POST", "/seen", &fields, b"hello"));
    compare_listed(
        &servers,
        "gzip before chunked",
        &post("a5", "transfer-encoding: gzip, chunked\r\n", chunked),
        EXTRA_CODING,
        (&[("prior", Json), ("a5", coded), ("behind", Text)], false),
        &[("prior", Json), ("", UnsupportedCoding)],
    )
    .await;
    // A bare LF among the trailers, behind an extension of a control byte: Corten's connection
    // fails the body at that size line, which RFC 9112 7.1.1's grammar does not have, and hyper's
    // takes the extension and fails the body at the bare LF (hyper 1.13.1 refuses one among the
    // trailers). Both answer the body's failure and close with the same bytes, and neither reads
    // the request behind as trailers.
    let size_lines = crate::h1::body::SIZE_LINES.get();
    compare(
        &servers,
        "an extension of a control byte, then a trailer with a bare LF",
        &stream(vec![post("c4", te, "5;\x01\r\nhello\r\n0\r\nx-t: 1\n\r\n").into_bytes()]),
        &[("prior", Json), ("c4", Failed)],
    )
    .await;
    assert_eq!(crate::h1::body::SIZE_LINES.get() - size_lines, 1, "own refuses the size line, before the trailer");
}

#[tokio::test(start_paused = true)]
async fn not_modified_head_and_get_in_every_order() {
    let servers = Server::pair(HEAD_LIMIT);
    let cases = [("GET", "/empty", "not-modified", NotModified), ("HEAD", "/", "head", Head), ("GET", "/", "get", Text)];
    for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let requests = order.map(|i| cases[i]);
        let sent = requests.iter().map(|&(method, path, tag, _)| head(method, path, tag, "")).collect::<String>();
        let expected = requests.map(|(_, _, tag, reply)| (tag, reply));
        let label = format!("304, HEAD, GET ordering {order:?}");
        compare(&servers, &label, &stream(vec![sent.into_bytes()]), &expected).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_stalled_client_does_not_hold_up_a_second_client() {
    const PIPE: usize = 4_096;
    let mut wires = Vec::new();
    let tags = (0..48).map(|i| format!("stalled-{i:02}")).collect::<Vec<_>>();
    let stalled = tags
        .iter()
        .enumerate()
        .map(|(i, tag)| {
            let fields = if i + 1 == tags.len() { "connection: close\r\n" } else { "" };
            head("GET", "/", tag, fields)
        })
        .collect::<String>();
    let stalled_answers = tags.iter().map(|tag| (tag.as_str(), Text)).collect::<Vec<_>>();
    let progressing = head("GET", "/json", "progress-json", "") + &head("GET", "/", "progress-text", "");
    let expected = [("progress-json", Json), ("progress-text", Text)];
    assert!(stalled.len() < PIPE, "the whole stalled pipeline fits without waiting on writes");
    for (name, server) in ["hyper", "own"].into_iter().zip(Server::observed_pair(HEAD_LIMIT)) {
        // A separate connection gives the length including this build's default app headers.
        // The gate replaces the 29-byte Date value with one byte.
        let sample = stream(vec![head("GET", "/", &tags[0], "").into_bytes()]);
        let sample = exchange(&server.connect, &sample).await;
        check_wire(name, &sample, &[(&tags[0], Text)]);
        check_calls(name, &server.take_calls(), &[(&tags[0], Text)]);
        assert!(find(&sample.before.0, b"\r\ndate: -\r\n").is_some());
        let each = sample.before.0.len() + 28;

        let (mut client, peer) = tokio::io::duplex(PIPE);
        client.write_all(stalled.as_bytes()).await.unwrap();
        let notes = server.observe_next();
        server.connect.send(peer).unwrap();
        tokio::time::sleep(QUIET).await;
        assert!(notes.write_pending.load(Relaxed), "{name}: the stalled client's server write is pending");
        let started = server.take_calls();
        // In docs/design.md#choice-own-http1, hyper starts at most one beyond what the socket
        // takes; Corten's connection also buffers up to 16 KiB before waiting. A smaller bound is valid.
        let bound = if name == "hyper" { PIPE / each + 1 } else { (PIPE + crate::h1::FLUSH_AT).div_ceil(each) };
        assert!(bound < tags.len(), "{name}: the client sent enough requests to reach backpressure");
        assert!((1..=bound).contains(&started.len()), "{name}: {} dispatches, bound {bound}", started.len());
        check_tags(name, &started, tags[..started.len()].iter().map(String::as_str));

        let wire = exchange(&server.connect, &stream(vec![progressing.as_bytes().to_vec()])).await;
        assert!(notes.write_pending.load(Relaxed), "{name}: the write is still pending after the second client finished");
        check_wire(name, &wire, &expected);
        check_calls(name, &server.take_calls(), &expected);

        // Only now does the stalled client read. Its last request asked to close, so the whole
        // pipeline must finish and the write must stop waiting, not just disappear.
        let mut drained = Vec::new();
        tokio::time::timeout(SOON, client.read_to_end(&mut drained)).await.expect("the stalled pipeline drains").unwrap();
        let drained = Sent(undated(&drained));
        check_answers(name, &drained.0, &stalled_answers);
        check_tags(name, &server.take_calls(), tags[started.len()..].iter().map(String::as_str));
        assert!(!notes.write_pending.load(Relaxed), "{name}: the stalled client's write resumed");
        wires.push((wire, drained));
    }
    assert_eq!(wires[0], wires[1], "both clients' complete answers and close");
}
