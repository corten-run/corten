//! Every answer has its scope's security lines, `nosniff` and `private` caching, byte for byte the
//! same whether Corten's own connection writes them from bytes compiled at startup or the stages
//! insert each one (docs/design.md#choice-fixed-stages). The library is built here as an app builds
//! it, without `cfg(test)`, so in release nothing checks an answer but these tests, which read
//! the bytes sent.
//!
//! The reference is the same app behind a `tower` layer that does nothing: an outer layer may read
//! and edit an answer, so there every line is in its map.
#![cfg(feature = "compress-rust")]

use corten::{
    http::{header, request::Parts, Request, Response},
    prelude::*,
    Media,
};
use http_body_util::BodyExt;
use std::net::SocketAddr;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

/// Who asks, by the session cookie's text.
#[derive(Clone, Hash)]
struct Visitor(String);

impl<S: Sync> Identify<S> for Visitor {
    async fn identify(parts: &Parts, _: &S) -> Result<Self, Refused> {
        let cookie = parts.headers.get(header::COOKIE).and_then(|value| value.to_str().ok()).unwrap_or("");
        match cookie.strip_prefix("session=") {
            Some("banned") => Err(Refused::forbidden()),
            None | Some("expired") => Err(Refused::sign_in(&pages::SignIn)),
            Some(name) => Ok(Visitor(name.to_owned())),
        }
    }
}

#[corten::routes]
mod pages {
    #[route("/", get = crate::home)]
    pub struct Home;
    #[route("/sign-in", get = crate::home)]
    pub struct SignIn;
    #[route("/text", get = crate::text)]
    pub struct Text;
    #[route("/short", get = crate::short)]
    pub struct Short;
    #[route("/emptied", get = crate::text)]
    pub struct Emptied;
    #[route("/events", get = crate::events)]
    pub struct Events;
    #[route("/mine", get = crate::mine)]
    pub struct Mine;
    #[route("/mine/text", get = crate::mine_text)]
    pub struct MineText;
    #[route("/mine/events", get = crate::mine_events)]
    pub struct MineEvents;
    #[route("/mine/cookie", get = crate::mine_cookie)]
    pub struct MineCookie;
    #[route("/greeting", get = crate::greeting)]
    pub struct Greeting;
    #[route("/failing", get = crate::failing)]
    pub struct Failing;
}

#[corten::routes(api = Api)]
mod api {
    #[route("/api")]
    pub struct Api;
    #[route("/api/text", get = crate::text, post = crate::text)]
    pub struct Text;
    #[route("/api/short", get = crate::short)]
    pub struct Short;
    #[route("/api/emptied", get = crate::text)]
    pub struct Emptied;
    #[route("/api/events", get = crate::events)]
    pub struct Events;
    #[route("/api/failing", get = crate::failing)]
    pub struct Failing;
    #[route("/api/mine/text", get = crate::mine_text)]
    pub struct MineText;
    #[route("/api/mine/events", get = crate::mine_events)]
    pub struct MineEvents;
    #[route("/api/mine/cookie", get = crate::mine_cookie)]
    pub struct MineCookie;
}

fn document(text: String) -> impl corten::Document {
    html! {
        <html lang="en">
            <head>
                <title>"Lines"</title>
                <Corten />
            </head>
            <body>
                <main><p>{text}</p></main>
            </body>
        </html>
    }
}

async fn home(req: Req) -> HtmlResult {
    req.page(document("home ".repeat(400)))
}

async fn text() -> String {
    "text ".repeat(400)
}

async fn short() -> &'static str {
    "ok"
}

async fn failing() -> corten::Result<&'static str> {
    Err(corten::Error::status(corten::http::StatusCode::CONFLICT))
}

/// Held bytes of an event stream's type: compression sends them as a coded stream, another body.
async fn events() -> Media {
    Media::new("text/event-stream", "data: price\n\n".repeat(200))
}

async fn mine(Caller(visitor): Caller<Visitor>, req: Req) -> HtmlResult {
    req.page(document(format!("for {} ", visitor.0).repeat(200)))
}

async fn mine_text(Caller(visitor): Caller<Visitor>) -> String {
    format!("for {} on {:?}", visitor.0, std::thread::current().id())
}

async fn mine_events(Caller(visitor): Caller<Visitor>) -> Media {
    Media::new("text/event-stream", format!("data: for {}\n\n", visitor.0).repeat(200))
}

/// [`Edits`] sends the caller's cookie with it.
async fn mine_cookie(Caller(visitor): Caller<Visitor>) -> String {
    format!("for {}", visitor.0)
}

/// Anyone may ask: a session that has expired is no one's.
async fn greeting(visitor: Option<Caller<Visitor>>) -> String {
    format!("for {}", visitor.map_or_else(|| "no one".to_owned(), |Caller(visitor)| visitor.0))
}

/// Reads the one piece of an `/emptied` answer's body and sends the body on, held and empty, and
/// renews the cookie of a session a `/cookie` route answers.
struct Edits;

impl Middleware for Edits {
    async fn call(&self, req: Request, next: impl Next) -> Response {
        let empties = req.uri().path().ends_with("/emptied") && matches!(req.method().as_str(), "GET" | "HEAD");
        let session = req.headers().get(header::COOKIE).filter(|_| req.uri().path().ends_with("/cookie")).cloned();
        let mut res = next.run(req).await;
        if empties {
            res.body_mut().frame().await.unwrap().unwrap();
        }
        if let Some(session) = session.filter(|_| res.status().is_success()) {
            res.headers_mut().insert(header::SET_COOKIE, session);
        }
        res
    }
}

struct Static;

impl corten::assets::Embed for Static {
    const DIR: &'static str = "";
    const OWNER: &'static str = "scope_lines::Static";
    const FILES: &'static [(&'static str, &'static [u8])] = &[("notes.txt", &[b'n'; 4000])];
}

/// The app served, whether each line is in the map of its answers (`eager`), and its address.
async fn serve(eager: bool, per_core: bool) -> (SocketAddr, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = App::new(pages::router()).api(api::api).assets(Static).dev(false).middleware(Edits);
    let app = if per_core { app.per_core() } else { app };
    let app = if eager { app.layer(tower::layer::util::Identity::new()) } else { app };
    (addr, tokio::spawn(async move { corten::serve_on(vec![listener], app).await.unwrap() }))
}

fn find(bytes: &[u8], part: &[u8]) -> Option<usize> {
    bytes.windows(part.len()).position(|window| window == part)
}

/// What the server sends for `request` until it closes the connection, with each `Date` blanked.
async fn exchange(addr: SocketAddr, request: &str) -> Vec<u8> {
    let mut client = TcpStream::connect(addr).await.unwrap();
    client.write_all(request.as_bytes()).await.unwrap();
    let mut bytes = Vec::new();
    tokio::time::timeout(std::time::Duration::from_secs(10), client.read_to_end(&mut bytes)).await.unwrap().unwrap();
    let mut from = 0;
    while let Some(at) = find(&bytes[from..], b"\r\ndate: ") {
        let start = from + at + b"\r\ndate: ".len();
        let end = start + find(&bytes[start..], b"\r\n").unwrap();
        bytes[start..end].fill(b'-');
        from = end;
    }
    bytes
}

/// An answer's head as text, its lines as sent, and its body's bytes.
fn split(bytes: &[u8]) -> (String, &[u8]) {
    let end = find(bytes, b"\r\n\r\n").unwrap_or_else(|| panic!("no head: {}", bytes.escape_ascii())) + 2;
    (String::from_utf8(bytes[..end].to_vec()).unwrap(), &bytes[end + 2..])
}

/// The lines of `head` with this name.
fn lines<'a>(head: &'a str, name: &str) -> Vec<&'a str> {
    head.lines().filter_map(|line| line.split_once(": ").filter(|(line, _)| *line == name).map(|(_, value)| value)).collect()
}

/// An answer that lost its scope's lines has none of these.
fn has_its_scopes_lines(said: &str, head: &str) {
    assert_eq!(lines(head, "x-content-type-options"), ["nosniff"], "{said}: {head}");
    assert_eq!(lines(head, "content-security-policy").len(), 1, "{said}: {head}");
    let cache = lines(head, "cache-control");
    assert!(cache.len() == 1 && cache[0].starts_with("private, no-"), "{said}: {head}");
}

const OFFERS: [&str; 9] =
    ["", "gzip", "br", "zstd", "gzip, deflate, br, zstd", "gzip;q=0", "identity", "deflate", "gzip;q=0.5, *;q=0"];

/// A coding used, offered and not used, or refused; from a page scope and an API; over HTTP/1.1 and
/// 1.0; to a request that names no tag, a stale one or any; whoever asks; a failure, as a page or
/// Problem Details, an unknown URL and a method the route does not have; and on a body compression
/// replaces (an event stream's), one it changes in place and one with nothing left in it.
#[tokio::test]
async fn an_answer_is_sent_the_same_whoever_writes_its_scopes_lines() {
    let ((direct, serving), (eager, reference)) = (serve(false, false).await, serve(true, false).await);
    let mut coded = std::collections::BTreeSet::new();
    let mut statuses = std::collections::BTreeSet::new();
    for (path, session) in [
        ("/", ""),
        ("/text", ""),
        ("/short", ""),
        ("/emptied", ""),
        ("/events", ""),
        ("/api/text", ""),
        ("/api/short", ""),
        ("/api/emptied", ""),
        ("/api/events", ""),
        ("/mine", "ann"),
        ("/mine", "banned"),
        ("/mine", "expired"),
        ("/mine/events", "ann"),
        ("/mine/cookie", "ann"),
        ("/mine/cookie", "expired"),
        ("/greeting", "ann"),
        ("/greeting", "expired"),
        ("/api/mine/events", "ann"),
        ("/api/mine/events", "banned"),
        ("/api/mine/events", "expired"),
        ("/api/mine/cookie", "ann"),
        ("/failing", ""),
        ("/missing", ""),
        ("/api/failing", ""),
        ("/api/missing", ""),
    ] {
        for offer in OFFERS {
            for asked in ["GET 1.1", "GET 1.0", "HEAD 1.1", "HEAD 1.0", "POST 1.1"] {
                for tag in ["", "W/\"0000000000000000\"", "*"] {
                    let (method, version) = asked.split_once(' ').unwrap();
                    let mut request = format!("{method} {path} HTTP/{version}\r\nHost: localhost\r\nConnection: close\r\n");
                    for (name, value) in [("Accept-Encoding", offer), ("If-None-Match", tag)] {
                        if !value.is_empty() {
                            request.push_str(&format!("{name}: {value}\r\n"));
                        }
                    }
                    if method == "POST" {
                        request.push_str("Content-Length: 0\r\n");
                    }
                    if !session.is_empty() {
                        request.push_str(&format!("Cookie: session={session}\r\n"));
                    }
                    request.push_str("\r\n");
                    let (sent, expected) = tokio::join!(exchange(direct, &request), exchange(eager, &request));
                    let said = request.replace("\r\n", " | ");
                    let ((head, body), (expected_head, expected_body)) = (split(&sent), split(&expected));
                    assert_eq!(head, expected_head, "{said}");
                    assert_eq!(body, expected_body, "{said}");
                    has_its_scopes_lines(&said, &head);
                    if let [coding] = lines(&head, "content-encoding")[..] {
                        coded.insert(format!("{path} {coding}"));
                    }
                    statuses.insert(head[9..12].to_owned());
                }
            }
        }
    }
    let mut codings = vec!["gzip"];
    if cfg!(feature = "compress") {
        codings.push("zstd");
    }
    for coding in codings {
        for path in ["/", "/text", "/events", "/api/text", "/api/events", "/mine", "/mine/events", "/api/mine/events"] {
            assert!(coded.contains(&format!("{path} {coding}")), "{path} {coding}: {coded:?}");
        }
    }
    // An event stream is never sent as brotli, so an offer of that alone leaves its bytes held.
    assert!(coded.contains("/text br") && !coded.contains("/events br"), "{coded:?}");
    for status in ["200", "303", "304", "401", "403", "404", "405", "409"] {
        assert!(statuses.contains(status), "{status}: {statuses:?}");
    }
    serving.abort();
    reference.abort();
}

/// A file's answers are made late, from the coding compression chose, and hold every line of
/// theirs: whole, a part, a part out of range, a stale condition and a `304`.
#[tokio::test]
async fn a_file_s_answers_are_sent_the_same_whoever_writes_the_scopes_lines() {
    let ((direct, serving), (eager, reference)) = (serve(false, false).await, serve(true, false).await);
    let file = "/assets/000000000000/notes.txt";
    // A thread codes a file the first time a coding is asked for, and its tag and the order of its
    // lines are other ones until then: compare only once both apps have both forms.
    for addr in [direct, eager] {
        for coding in ["gzip", "br"] {
            let request =
                format!("GET {file} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nAccept-Encoding: {coding}\r\n\r\n");
            let mut waits = 0;
            while lines(&split(&exchange(addr, &request).await).0, "etag")[0].starts_with("W/") {
                waits += 1;
                assert!(waits < 1000, "{coding}: the file's coded form is never ready");
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }
    }
    let mut statuses = std::collections::BTreeSet::new();
    for offer in OFFERS {
        for method in ["GET", "HEAD"] {
            for asked in ["", "Range: bytes=0-9", "Range: bytes=99999999-", "If-Match: \"stale\"", "If-None-Match: *"] {
                let mut request = format!("{method} {file} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
                if !offer.is_empty() {
                    request.push_str(&format!("Accept-Encoding: {offer}\r\n"));
                }
                if !asked.is_empty() {
                    request.push_str(&format!("{asked}\r\n"));
                }
                request.push_str("\r\n");
                let (sent, expected) = tokio::join!(exchange(direct, &request), exchange(eager, &request));
                assert_eq!(split(&sent), split(&expected), "{}", request.replace("\r\n", " | "));
                statuses.insert(split(&sent).0[9..12].to_owned());
            }
        }
    }
    for status in ["200", "206", "304", "412", "416"] {
        assert!(statuses.contains(status), "{status}: {statuses:?}");
    }
    serving.abort();
    reference.abort();
}

/// Requests from two callers, one behind the other on one connection, with a refused one between:
/// each answer is its own caller's, `private`, with that caller's cookie and no other's.
#[tokio::test]
async fn two_callers_on_one_connection_get_their_own_answers() {
    let (addr, serving) = serve(false, false).await;
    for path in ["/mine", "/mine/events", "/mine/cookie", "/greeting", "/api/mine/events", "/api/mine/cookie"] {
        // Uncoded, so each body is read as sent, and offered a coding none of these are sent in.
        for offer in ["", "Accept-Encoding: deflate\r\n"] {
            let get = |session: &str, close: &str| {
                format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nCookie: session={session}\r\n{offer}{close}\r\n")
            };
            let request = [get("ann", ""), get("banned", ""), get("bob", ""), get("ann", "Connection: close\r\n")].concat();
            let sent = exchange(addr, &request).await;
            let text = String::from_utf8(sent).unwrap();
            let answers: Vec<&str> = text.split("HTTP/1.1 ").skip(1).collect();
            assert_eq!(answers.len(), 4, "{path}: {text}");
            for (answer, session) in answers.iter().zip(["ann", "banned", "bob", "ann"]) {
                let (head, body) = answer.split_once("\r\n\r\n").unwrap();
                has_its_scopes_lines(path, head);
                assert!(lines(head, "cache-control")[0].starts_with("private"), "{path}: {head}");
                for name in ["ann", "bob"] {
                    let (theirs, cookie) = (body.contains(&format!("for {name}")), format!("session={name}"));
                    assert_eq!(theirs, name == session, "{path}, {session}: {answer}");
                    let set = path.ends_with("/cookie") && name == session;
                    assert_eq!(lines(head, "set-cookie").contains(&&*cookie), set, "{path}, {session}: {head}");
                }
            }
        }
    }
    serving.abort();
}

/// Each per-core worker answers from its own copy of the routes, whose blocks are the same bytes.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn two_callers_on_two_workers_get_their_own_answers() {
    if std::thread::available_parallelism().is_ok_and(|cpus| cpus.get() < 2) {
        return;
    }
    let (addr, serving) = serve(false, true).await;
    for path in ["/mine/text", "/api/mine/text"] {
        let mut workers = [const { Vec::new() }; 2];
        let mut heads = std::collections::BTreeSet::new();
        for turn in 0..400 {
            let (at, session) = (turn % 2, ["ann", "bob"][turn % 2]);
            let request = format!(
                "GET {path} HTTP/1.1\r\nHost: localhost\r\nCookie: session={session}\r\nAccept-Encoding: deflate\r\nConnection: close\r\n\r\n"
            );
            let sent = exchange(addr, &request).await;
            let (head, body) = split(&sent);
            has_its_scopes_lines(path, &head);
            let body = std::str::from_utf8(body).unwrap();
            let worker = body.strip_prefix(&format!("for {session} on ")).unwrap_or_else(|| panic!("{session}: {body}"));
            if !workers[at].contains(&worker.to_owned()) {
                workers[at].push(worker.to_owned());
            }
            // The tag and the length are the body's.
            let kept = head.lines().filter(|line| !line.starts_with("etag: ") && !line.starts_with("content-length: "));
            heads.insert(kept.collect::<Vec<_>>().join("\n"));
            if turn > 20 && workers.iter().all(|seen| seen.len() > 1) {
                break;
            }
        }
        assert!(workers.iter().all(|seen| seen.len() > 1), "{path}: each caller on two workers: {workers:?}");
        assert_eq!(heads.len(), 1, "{path}: one head whoever asks, whatever worker answers: {heads:?}");
    }
    serving.abort();
}
