//! Fixed HTTP/1.1 boundary comparisons beside the generated gate. Check both what reaches the
//! client and which tagged requests the connection dispatches to the app.

use super::h1::{find, Dice};
use super::h1_fuzz::{app, exchange, mutate, serve_app, Outcome, Stream, WIDE};
use super::{header, http, Duration, OuterFn, Request, ServiceExt, StatusCode};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncWriteExt, DuplexStream};
use tokio::sync::{mpsc, Notify};

const HEAD_LIMIT: usize = 32 * 1024;
const TAG: &str = "x-compare-tag";
const END: &str = "\r\n\r\n";

#[derive(Default)]
struct Ledger {
    calls: Mutex<Vec<(String, usize)>>,
    turn: AtomicUsize,
    called: Notify,
}

struct Server {
    connect: mpsc::UnboundedSender<DuplexStream>,
    ledger: Arc<Ledger>,
}

impl Server {
    fn new(own: bool, limit: usize) -> Self {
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
        Self { connect: serve_app(app().layer(layer), own, limit), ledger }
    }

    fn pair(limit: usize) -> [Self; 2] {
        [Self::new(false, limit), Self::new(true, limit)]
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
    TooLarge,
}

use Reply::*;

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
            Seen => (200, Some(b"28".as_slice()), b"".as_slice()),
            TooLarge => (431, Some(b"0".as_slice()), b"".as_slice()),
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
        let size = if matches!(reply, Seen) { 28 } else { body.len() };
        let (got, rest) = wire[end..].split_at_checked(size).unwrap_or_else(|| panic!("{label}, {tag}: incomplete body"));
        if matches!(reply, Seen) {
            assert!(got.starts_with(b"seen ") && got.ends_with(b" body 0"), "{label}, {tag}: bad fingerprint");
            assert!(got[5..21].iter().all(u8::is_ascii_hexdigit), "{label}, {tag}: bad fingerprint");
        } else {
            assert_eq!(got, body, "{label}, {tag}: body");
        }
        wire = rest;
    }
    assert!(wire.is_empty(), "{label}: {} unexpected bytes after the answers", wire.len());
}

fn check_wire(label: &str, outcome: &Outcome, expected: &[(&str, Reply)]) {
    let refused = expected.last().is_some_and(|(_, reply)| matches!(reply, TooLarge));
    assert_eq!(outcome.closed, refused, "{label}: close before sending the sentinel");
    assert!(outcome.closed_after, "{label}: no close after the final answer");
    check_answers(label, &outcome.before.0, expected);
    check_answers(label, &outcome.after.0, if refused { &[] } else { &[("last", Seen)] });
}

fn check_calls(label: &str, calls: &[(String, usize)], expected: &[(&str, Reply)]) {
    let tags = calls.iter().map(|(tag, _)| tag.as_str()).collect::<Vec<_>>();
    let mut wanted = expected.iter().map(|(tag, _)| *tag).collect::<Vec<_>>();
    if wanted.last() == Some(&"") {
        wanted.pop(); // The connection refuses it without dispatching to the app.
    } else {
        wanted.push("last");
    }
    assert_eq!(tags, wanted, "{label}: dispatch order and count");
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

#[tokio::test(start_paused = true)]
async fn mixed_pipeline_ends_around_the_first_read_sizes() {
    // 2,560 is Corten's FIRST. hyper 1.12.0 starts at INIT_BUFFER_SIZE = 8,192.
    let servers = Server::pair(HEAD_LIMIT);
    let prefix = head("GET", "/json", "json", "") + &head("HEAD", "/", "head", "");
    let suffix = head("GET", "/none", "none", "");
    for at in [2_560usize, 8_192] {
        for offset in [-1, 0, 1] {
            let end = at.checked_add_signed(offset).unwrap();
            let padded = sized_head("GET", "/", "seam", end - prefix.len());
            assert_eq!(prefix.len() + find(padded.as_bytes(), END.as_bytes()).unwrap() + END.len(), end);
            let sent = format!("{prefix}{padded}{suffix}");
            let expected = [("json", Json), ("head", Head), ("seam", Text), ("none", NoContent)];
            for split_at in [None, Some(at)] {
                let label = format!("read {at}, request ends at {end}, split at {split_at:?}");
                let stream = split_at.map_or_else(|| stream(vec![sent.as_bytes().to_vec()]), |at| split(&sent, at));
                compare(&servers, &label, &stream, &expected).await;
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn mixed_pipeline_around_sixteen_requests_keeps_its_order() {
    let servers = Server::pair(HEAD_LIMIT);
    // Like the fixed fairness test, a notified task counts scheduler turns between dispatches.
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
async fn longest_target_and_header_name_in_separate_writes() {
    let servers = Server::pair(128 * 1024);
    let target = format!("/seen?p={}", "v".repeat(65_534 - "/seen?p=".len()));
    let name = "n".repeat(65_535);
    assert_eq!(target.len(), 65_534);
    assert_eq!(name.len(), 65_535);
    let target_head = head("GET", &target, "target", "");
    let name_head = head("GET", "/seen", "name", &format!("{name}: 1\r\n"));
    for (tag, sent, field) in [("target", target_head, target), ("name", name_head, name)] {
        let start = find(sent.as_bytes(), field.as_bytes()).unwrap();
        for offset in [1, field.len() / 2, field.len() - 1] {
            let label = format!("{tag} split {offset} bytes into its field");
            compare(&servers, &label, &split(&sent, start + offset), &[(tag, Seen)]).await;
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
    let stalled = tags.iter().map(|tag| head("GET", "/", tag, "")).collect::<String>();
    let progressing = head("GET", "/json", "progress-json", "") + &head("GET", "/", "progress-text", "");
    let expected = [("progress-json", Json), ("progress-text", Text)];
    assert!(stalled.len() < PIPE, "the whole stalled pipeline fits without waiting on writes");
    for (name, server) in ["hyper", "own"].into_iter().zip(Server::pair(HEAD_LIMIT)) {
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
        server.connect.send(peer).unwrap();
        tokio::time::sleep(Duration::from_millis(1)).await;
        let started = server.take_calls();
        // In docs/design.md#choice-own-http1, hyper starts at most one beyond what the socket
        // takes; Corten's connection also buffers up to 16 KiB before waiting. A smaller bound is valid.
        let bound = if name == "hyper" { PIPE / each + 1 } else { (PIPE + crate::h1::FLUSH_AT).div_ceil(each) };
        assert!(bound < tags.len(), "{name}: the client sent enough requests to reach backpressure");
        assert!((1..=bound).contains(&started.len()), "{name}: {} dispatches, bound {bound}", started.len());
        assert!(started.iter().map(|(tag, _)| tag).eq(&tags[..started.len()]), "{name}: stalled dispatch prefix");

        let wire = exchange(&server.connect, &stream(vec![progressing.as_bytes().to_vec()])).await;
        check_wire(name, &wire, &expected);
        check_calls(name, &server.take_calls(), &expected);
        wires.push(wire);
        drop(client); // Still open, with no reads, while the second client finished.
    }
    assert_eq!(wires[0], wires[1], "the progressing client's complete answers and close");
}
