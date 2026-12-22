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
    #[route("/mine/page/cookie", get = crate::mine)]
    pub struct MinePageCookie;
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

#[cfg(feature = "json")]
#[corten::routes(api = Data)]
mod data {
    #[route("/data")]
    pub struct Data;
    #[route("/data/prices", get = crate::prices)]
    pub struct Prices;
    #[route("/data/mine", get = crate::mine_prices)]
    pub struct Mine;
}

#[cfg(feature = "json")]
async fn prices() -> corten::Json<Vec<u32>> {
    corten::Json((0..500).collect())
}

#[cfg(feature = "json")]
async fn mine_prices(Caller(visitor): Caller<Visitor>) -> corten::Json<Vec<String>> {
    corten::Json(vec![visitor.0; 200])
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
    let app = App::new(pages::router()).api(api::api);
    #[cfg(feature = "json")]
    let app = app.api(data::api);
    let app = app.assets(Static).dev(false).middleware(Edits);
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
        ("/mine/page/cookie", "ann"),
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
        ("/data/prices", ""),
        ("/data/mine", "ann"),
        ("/data/mine", "banned"),
    ] {
        if path.starts_with("/data/") && !cfg!(feature = "json") {
            continue;
        }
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
        for path in ["/data/prices", "/data/mine"] {
            assert_eq!(coded.contains(&format!("{path} {coding}")), cfg!(feature = "json"), "{path} {coding}: {coded:?}");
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

/// Every read that makes an answer one visitor's ([`Marks`]), in the scopes and answers where a
/// lost `private` would do harm: under Corten's default `Cache-Control` and with none, on an answer
/// that says `public` itself and one a middleware says it on, from a page scope and an API.
#[corten::routes]
mod marks {
    #[route("/marked/text", get = crate::req_text)]
    pub struct Text;
    #[route("/marked/page", get = crate::marked_page)]
    pub struct Page;
    #[route("/marked/events", get = crate::marked_events)]
    pub struct Events;
    #[route("/marked/sent-as/events", get = crate::marked_page)]
    pub struct SentAsEvents;
    #[route("/marked/says-public/text", get = crate::req_text)]
    pub struct SaysText;
    #[route("/marked/says-public/page", get = crate::marked_page)]
    pub struct SaysPage;
    #[route("/marked/public/text", get = crate::public_req_text)]
    pub struct PublicText;
    #[route("/marked/public/page", get = crate::public_page)]
    pub struct PublicPage;
}

#[corten::routes(api = MarksApi)]
mod marks_api {
    #[route("/api")]
    pub struct MarksApi;
    #[route("/api/marked/text", get = crate::marked_text)]
    pub struct Text;
    #[route("/api/marked/events", get = crate::api_events)]
    pub struct Events;
    #[route("/api/marked/says-public/text", get = crate::marked_text)]
    pub struct SaysText;
    #[route("/api/marked/public/text", get = crate::public_text)]
    pub struct PublicText;
}

/// Who asks, by a header: a cookie or `Authorization` makes an answer private by itself.
#[derive(Clone, Hash)]
struct Named(String);

impl<S: Sync> Identify<S> for Named {
    async fn identify(parts: &Parts, _: &S) -> Result<Self, Refused> {
        Ok(Named(parts.headers.get("name").and_then(|value| value.to_str().ok()).unwrap_or("no one").to_owned()))
    }
}

/// The query: what a request's answer is read from.
fn mark_of(parts: &Parts) -> String {
    parts.uri.query().unwrap_or_default().to_owned()
}

/// Reads what the query names of who is asking, as a handler that takes that extractor does.
struct Marks {
    mark: String,
    read: String,
}

/// Untrue, so a `Public` handler can take it: Corten's own reads of who asks do not compile there, and an
/// extractor of an app's own that promises this wrongly must still not have its answer shared.
impl corten::answer::Anonymous for Marks {}

impl<S: Send + Sync> corten::extract::FromRequestParts<S> for Marks {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Response> {
        use corten::{
            extract::{FromRequestParts, OptionalFromRequestParts},
            http::IntoResponse,
        };
        let mark = mark_of(parts);
        let read = match &*mark {
            "caller" => {
                let Caller(Named(name)) = <Caller<Named> as FromRequestParts<S>>::from_request_parts(parts, state)
                    .await
                    .map_err(IntoResponse::into_response)?;
                name
            }
            "client-ip" => {
                let corten::ClientIp(ip) = <corten::ClientIp as FromRequestParts<S>>::from_request_parts(parts, state)
                    .await
                    .map_err(IntoResponse::into_response)?;
                ip.to_string()
            }
            "connection" => corten::ConnectionInfo::<u8>::of(parts).unwrap().0.to_string(),
            "no-signal" => {
                let signal = parts.extensions.remove::<corten::Signal>().unwrap();
                let read = corten::ConnectionInfo::<u8>::of(parts).unwrap().0.to_string();
                parts.extensions.insert(signal);
                read
            }
            "client-zone" | "no-client-zone" => format!(
                "{:?}",
                <corten::ClientZone as OptionalFromRequestParts<S>>::from_request_parts(parts, state)
                    .await
                    .map_err(IntoResponse::into_response)?
            ),
            _ => String::new(),
        };
        Ok(Marks { mark, read })
    }
}

/// A value a middleware provides for the request.
#[derive(Clone)]
struct Theme(&'static str);

/// A value only the layout draws, read from who is asking.
struct Visits;

impl corten::LayoutRead for Visits {
    type Value = String;

    fn start(&self, parts: &Parts) -> Option<impl std::future::Future<Output = String> + Send + 'static> {
        if mark_of(parts) != "layout" {
            return None;
        }
        let parts = parts.clone();
        Some(async move { Caller::<Named>::find(&parts, &()).await.map(|Caller(Named(name))| name).unwrap_or_default() })
    }

    fn view(value: &String) -> impl corten::Render + '_ {
        html! { <span>{value}</span> }
    }
}

#[cfg(feature = "zones")]
corten::i18n::messages! { struct Dates { "en" => "src/i18n/en.json" } }

/// What the page reads through its `Req`.
fn req_reads(req: &Req, mark: &str) -> String {
    match mark {
        "provided" => req.provided::<Theme>().map_or("no theme", |theme| theme.0).to_owned(),
        "unprovided" => format!("{}", req.provided::<u8>().is_some()),
        "notice" | "no-notice" => format!("{}", req.notice().is_some()),
        #[cfg(feature = "zones")]
        "zone" | "no-zone" => corten::i18n::Zone::offset(&req.zone(), std::time::UNIX_EPOCH).to_string(),
        _ => String::new(),
    }
}

/// A date the page writes in the visitor's zone as it is drawn.
#[cfg(feature = "zones")]
fn date(req: &Req, mark: &str) -> Option<impl corten::Render> {
    use corten::i18n::{DateStyle, TimeStyle};
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_774_191_845);
    (mark == "date").then(|| req.t::<Dates>().date_time(at, DateStyle::Medium, TimeStyle::Short))
}

#[cfg(not(feature = "zones"))]
fn date(_: &Req, _: &str) -> Option<&'static str> {
    None
}

fn marked_document(read: String, req: &Req, mark: &str) -> impl corten::Document {
    let (read, date) = (format!("{read}{} ", req_reads(req, mark)).repeat(100), date(req, mark));
    html! {
        <html lang="en">
            <head>
                <title>"Marked"</title>
                <Corten />
            </head>
            <body>
                <header>{corten::later::<Visits>()}</header>
                <main>
                    <p>{read}</p>
                    if let Some(date) = date { <p>{date}</p> }
                </main>
            </body>
        </html>
    }
}

async fn marked_text(Marks { read, .. }: Marks) -> String {
    format!("read {read} ").repeat(100)
}

async fn marked_page(Marks { mark, read }: Marks, req: Req) -> HtmlResult {
    req.page(marked_document(read, &req, &mark))
}

/// Held bytes of an event stream's type, which compression sends as a coded stream: the one
/// answer whose lines go with its body when a stage forgets them.
fn stream(read: String) -> Media {
    Media::new("text/event-stream", format!("data: read {read}\n\n").repeat(200))
}

async fn api_events(Marks { read, .. }: Marks) -> Media {
    stream(read)
}

async fn marked_events(Marks { mark, read }: Marks, req: Req) -> Media {
    stream(read + &req_reads(&req, &mark))
}

async fn req_text(Marks { mark, read }: Marks, req: Req) -> String {
    format!("read {read}{} ", req_reads(&req, &mark)).repeat(100)
}

async fn public_req_text(marks: Marks, req: Req) -> corten::Public<String> {
    corten::Public::new(std::time::Duration::from_secs(60), req_text(marks, req).await)
}

async fn public_text(Marks { read, .. }: Marks) -> corten::Public<String> {
    corten::Public::new(std::time::Duration::from_secs(60), format!("read {read} ").repeat(100))
}

async fn public_page(Marks { mark, read }: Marks, req: Req) -> corten::Public<HtmlResult> {
    corten::Public::new(std::time::Duration::from_secs(60), req.page(marked_document(read, &req, &mark)))
}

/// Provides [`Theme`], says `public` on a `/says-public/` answer, sends a held event stream in
/// place of a `/sent-as/events` page (the one way what only a page draws, a layout's read, comes to
/// one), and reads who asks after the route has answered where the query says so, which is as late
/// as a request's own work reads it.
struct Around;

impl Middleware for Around {
    async fn call(&self, req: Request, next: impl Next) -> Response {
        let (parts, body) = req.into_parts();
        let (path, late) = (parts.uri.path().to_owned(), parts.clone());
        if let Some(signal) = parts.extensions.get::<corten::Signal>() {
            signal.provide(Theme("dark"));
        }
        let mut res = next.run(Request::from_parts(parts, body)).await;
        if path.ends_with("/sent-as/events") {
            res = corten::http::IntoResponse::into_response(stream(res.status().to_string()));
        }
        if path.contains("/says-public/") {
            res.headers_mut().insert(header::CACHE_CONTROL, "public, max-age=60".parse().unwrap());
        }
        if mark_of(&late) == "after" {
            corten::ConnectionInfo::<u8>::of(&late).unwrap();
        }
        res
    }
}

/// An answer read from who asks is `private` and sent the same whoever writes its lines, whatever
/// read it, in a scope with Corten's `Cache-Control` or none and on an answer that says `public`.
#[tokio::test]
async fn an_answer_read_from_who_asks_is_private_whoever_writes_its_scopes_lines() {
    let serve = |eager: bool, default: bool| async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let policy = corten::security::Policy::new();
        let policy = if default { policy } else { policy.without_default_cache_control() };
        let app = App::new(marks::router()).api(marks_api::api).dev(false).policy(policy).client_zone().layout_read(Visits);
        #[cfg(feature = "zones")]
        let app = app.zoned_dates();
        let app = app.middleware(Around);
        let app = if eager { app.layer(tower::layer::util::Identity::new()) } else { app };
        let wrap = |stream| std::future::ready(Ok::<_, std::io::Error>((stream, 7u8)));
        (addr, tokio::spawn(async move { corten::serve_wrapped_with(vec![listener], wrap, app).await.unwrap() }))
    };
    // What marks an answer whichever handler reads it, what a `Req` reads, and what only a page draws.
    let anywhere = ["nothing", "caller", "client-ip", "connection", "client-zone", "no-client-zone", "no-signal", "after"];
    let (mut req, mut drawn) = (vec!["provided", "unprovided", "notice", "no-notice"], vec!["waiting", "layout"]);
    if cfg!(feature = "zones") {
        req.extend(["zone", "no-zone"]);
        drawn.push("date");
    }
    for default in [true, false] {
        let ((direct, serving), (eager, reference)) = (serve(false, default).await, serve(true, default).await);
        for shape in [
            "/marked/text",
            "/marked/page",
            "/marked/events",
            "/marked/sent-as/events",
            "/marked/says-public/text",
            "/marked/says-public/page",
            "/marked/public/text",
            "/marked/public/page",
            "/api/marked/text",
            "/api/marked/events",
            "/api/marked/says-public/text",
            "/api/marked/public/text",
        ] {
            let page = shape.ends_with("/page") || shape.ends_with("/sent-as/events");
            let api = shape.starts_with("/api/");
            for mark in anywhere.iter().chain(req.iter().filter(|_| !api)).chain(drawn.iter().filter(|_| page)) {
                for offer in ["", "gzip"] {
                    let mut request =
                        format!("GET {shape}?{mark} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nName: ann\r\n");
                    if !offer.is_empty() {
                        request.push_str(&format!("Accept-Encoding: {offer}\r\n"));
                    }
                    match *mark {
                        "client-zone" | "zone" | "date" => request.push_str("Cookie: corten-zone=America/Chicago\r\n"),
                        "notice" | "waiting" => request.push_str(&format!("corten-notice: p={shape}&m=saved\r\n")),
                        _ => {}
                    }
                    request.push_str("\r\n");
                    let (sent, expected) = tokio::join!(exchange(direct, &request), exchange(eager, &request));
                    let said = format!("default {default}: {}", request.replace("\r\n", " | "));
                    let ((head, body), (expected_head, expected_body)) = (split(&sent), split(&expected));
                    assert_eq!(head, expected_head, "{said}");
                    assert_eq!(body, expected_body, "{said}");
                    assert_eq!(&head[9..12], "200", "{said}: {head}");
                    assert_eq!(lines(&head, "x-content-type-options"), ["nosniff"], "{said}: {head}");
                    let cache = lines(&head, "cache-control").join(", ");
                    if shape.ends_with("/events") {
                        assert_eq!(lines(&head, "content-encoding").is_empty(), offer.is_empty(), "{said}: {head}");
                    }
                    // A zone not known and a notice not there say nothing of who asks. A `Public` page
                    // is drawn for no one: its zone is UTC, and its layout reads nothing.
                    let read = !["nothing", "no-notice", "no-zone"].contains(mark)
                        && !(shape.contains("/public/") && ["zone", "date", "layout"].contains(mark));
                    if read {
                        assert!(cache.starts_with("private") && !cache.contains("public"), "{said}: {head}");
                    } else if shape.contains("public") {
                        assert!(cache.starts_with("public"), "{said}: {head}");
                    } else {
                        assert_eq!(cache.is_empty(), !default, "{said}: {head}");
                    }
                }
            }
        }
        serving.abort();
        reference.abort();
    }
}

#[corten::routes]
mod cookies {
    #[route("/cookies/page", get = crate::cookie_page)]
    pub struct Page;
    #[route("/cookies/mine", get = crate::cookie_mine)]
    pub struct Mine;
    #[route("/cookies/no-store", get = crate::cookie_no_store)]
    pub struct NoStorePage;
    #[route("/cookies/public", get = crate::cookie_public)]
    pub struct PublicPage;
}

/// Adds what the query names for `who`, the `handler` or a middleware `around` it, in its order: a
/// cookie, or a line that says something of caching or that a page can have beside its cookie.
fn add_named(headers: &mut corten::http::HeaderMap, query: &str, who: &str, session: Option<&header::HeaderValue>) {
    let text = header::HeaderValue::from_static;
    for word in query.split('&').filter_map(|word| word.strip_prefix(who)?.strip_prefix('.')) {
        match word {
            "cookie" => headers.append(header::SET_COOKIE, text("theme=dark; Path=/")),
            "second" => headers.append(header::SET_COOKIE, text("seen=1; Path=/")),
            "renewed" => headers.append(header::SET_COOKIE, session.cloned().unwrap_or(text("session=new"))),
            "public" => headers.insert(header::CACHE_CONTROL, text("public, max-age=600")).is_some(),
            "s-maxage" => headers.insert(header::CACHE_CONTROL, text("s-maxage=600")).is_some(),
            "no-store" => headers.insert(header::CACHE_CONTROL, text("no-store")).is_some(),
            "cdn" => headers.insert("cdn-cache-control", text("max-age=600")).is_some(),
            "surrogate" => headers.insert("surrogate-control", text("max-age=600")).is_some(),
            "vary" => headers.append(header::VARY, text("x-own")),
            "language" => headers.insert(header::CONTENT_LANGUAGE, text("fr")).is_some(),
            _ => panic!("{word}"),
        };
    }
}

fn drawn(Marks { mark, .. }: Marks, name: &str, req: &Req) -> HtmlResult {
    let mut page = req.page(document(format!("for {name} ").repeat(100)))?;
    add_named(page.headers_mut(), &mark, "handler", None);
    Ok(page)
}

async fn cookie_page(marks: Marks, req: Req) -> HtmlResult {
    drawn(marks, "all", &req)
}

async fn cookie_mine(marks: Marks, Caller(visitor): Caller<Visitor>, req: Req) -> HtmlResult {
    drawn(marks, &visitor.0, &req)
}

async fn cookie_no_store(marks: Marks, req: Req) -> corten::answer::NoStore<HtmlResult> {
    corten::answer::NoStore::new(drawn(marks, "all", &req))
}

async fn cookie_public(req: Req) -> corten::Public<HtmlResult> {
    corten::Public::new(std::time::Duration::from_secs(60), req.page(document("for all ".repeat(100))))
}

struct SetsCookies;

impl Middleware for SetsCookies {
    async fn call(&self, req: Request, next: impl Next) -> Response {
        let (query, session) = (req.uri().query().unwrap_or("").to_owned(), req.headers().get(header::COOKIE).cloned());
        let mut res = next.run(req).await;
        add_named(res.headers_mut(), &query, "around", session.as_ref());
        res
    }
}

/// The answers in `bytes`, each a head and as much body as its `Content-Length` says.
fn answers(mut bytes: &[u8]) -> Vec<(String, &[u8])> {
    let mut all = Vec::new();
    while !bytes.is_empty() {
        let (head, rest) = split(bytes);
        let (body, next) = rest.split_at(lines(&head, "content-length")[0].parse().unwrap());
        all.push((head, body));
        bytes = next;
    }
    all
}

/// A page that sets a cookie is never one a shared cache may keep, and is sent the same, its lines
/// in the same order, whoever writes its scope's: whether the handler, a middleware or both set
/// it, one or several, whatever the page says of caching itself, for a visitor who is signed in and
/// one who is not, with Corten's `Cache-Control` as the default and with none. Each connection
/// carries every line a page can have beside its cookies, one request after another.
#[tokio::test]
async fn a_page_that_sets_a_cookie_is_private_whoever_writes_its_scopes_lines() {
    let serve = |eager: bool, default: bool| async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let policy = corten::security::Policy::new();
        let policy = if default { policy } else { policy.without_default_cache_control() };
        let app = App::new(cookies::router()).dev(false).policy(policy).middleware(SetsCookies);
        let app = if eager { app.layer(tower::layer::util::Identity::new()) } else { app };
        (addr, tokio::spawn(async move { corten::serve_on(vec![listener], app).await.unwrap() }))
    };
    let mut beside = vec![String::new()];
    for line in ["public", "s-maxage", "no-store", "cdn", "surrogate", "vary", "language"] {
        beside.extend(["handler", "around"].map(|who| format!("{who}.{line}")));
    }
    let mut compared = 0;
    for default in [true, false] {
        let ((direct, serving), (eager, reference)) = (serve(false, default).await, serve(true, default).await);
        for (path, session) in [
            ("/cookies/page", ""),
            ("/cookies/page", "ann"),
            ("/cookies/mine", "ann"),
            ("/cookies/no-store", ""),
            ("/cookies/public", ""),
            ("/cookies/public", "ann"),
        ] {
            for cookies in [
                "handler.cookie",
                "handler.cookie&handler.second",
                "around.cookie",
                "around.renewed",
                "handler.cookie&around.renewed",
            ] {
                // A `Public` handler has no way to set one, or a line: a middleware sets them.
                let around_only = path == "/cookies/public";
                if around_only && cookies.contains("handler") {
                    continue;
                }
                for offer in ["", "Accept-Encoding: gzip\r\n"] {
                    let session = if session.is_empty() { String::new() } else { format!("Cookie: session={session}\r\n") };
                    // Before the cookie and after it, where one of the two sets both.
                    let queries: Vec<String> = beside
                        .iter()
                        .filter(|line| !(around_only && line.starts_with("handler")))
                        .flat_map(|line| [format!("{line}&{cookies}"), format!("{cookies}&{line}")])
                        .collect();
                    let request: String = queries
                        .iter()
                        .enumerate()
                        .map(|(at, query)| {
                            let close = if at + 1 == queries.len() { "Connection: close\r\n" } else { "" };
                            format!("GET {path}?{query} HTTP/1.1\r\nHost: localhost\r\n{session}{offer}{close}\r\n")
                        })
                        .collect();
                    let (sent, expected) = tokio::join!(exchange(direct, &request), exchange(eager, &request));
                    let (sent, expected) = (answers(&sent), answers(&expected));
                    assert_eq!((sent.len(), expected.len()), (queries.len(), queries.len()), "{path} {cookies}");
                    for ((query, (head, body)), (expected_head, expected_body)) in queries.iter().zip(&sent).zip(&expected) {
                        let said = format!("default {default}: {path}?{query} {session:?} {offer:?}");
                        assert_eq!(head, expected_head, "{said}");
                        assert_eq!(body, expected_body, "{said}");
                        assert_eq!(&head[9..12], "200", "{said}: {head}");
                        has_its_scopes_lines(&said, head);
                        assert_eq!(lines(head, "set-cookie").len(), cookies.split('&').count(), "{said}: {head}");
                        assert_eq!(lines(head, "content-encoding").is_empty(), offer.is_empty(), "{said}: {head}");
                        let kept_out = path.ends_with("/no-store") || query.contains(".no-store");
                        let private = if kept_out { "private, no-store" } else { "private, no-cache" };
                        assert_eq!(lines(head, "cache-control"), [private], "{said}: {head}");
                        for cdn in ["cdn-cache-control", "surrogate-control"] {
                            assert!(lines(head, cdn).is_empty(), "{said}: {head}");
                        }
                        // The block's place: after each line of the page's own and before the
                        // `Cache-Control` the stages add. A page that brought a line about caching
                        // takes no block, and has its `Cache-Control` where that line leaves it.
                        let caching = ["public", "s-maxage", "no-store", "cdn", "surrogate"];
                        let own = caching.iter().any(|says| format!("{path}{query}").contains(says));
                        let at = |name: &str| head.rfind(&format!("\r\n{name}: ")).unwrap();
                        assert!(at("set-cookie") < at("content-security-policy"), "{said}: {head}");
                        assert!(own || at("content-security-policy") < at("cache-control"), "{said}: {head}");
                        compared += 1;
                    }
                }
            }
        }
        serving.abort();
        reference.abort();
    }
    assert!(compared > 2000, "{compared}");
}
#[corten::routes]
mod switches {
    #[route("/switch", get = crate::switch)]
    pub struct Switch;
    #[route("/unoffered", get = crate::text)]
    pub struct Unoffered;
}

#[corten::routes(api = SwitchesApi)]
mod switches_api {
    #[route("/api")]
    pub struct SwitchesApi;
    #[route("/api/switch", get = crate::switch)]
    pub struct Switch;
    #[route("/api/unoffered", get = crate::text)]
    pub struct Unoffered;
}

async fn switch(upgrade: corten::upgrade::Upgrade) -> corten::upgrade::Switch {
    upgrade.switch(corten::http::HeaderMap::new(), |_, _| async {})
}

/// Sends an `/unoffered` answer, text with a body, as a `101` nothing switched for. To a request
/// that offers no switch it goes out as it is, without that body.
struct Claims;

impl Middleware for Claims {
    async fn call(&self, req: Request, next: impl Next) -> Response {
        let claims = req.uri().path().ends_with("/unoffered");
        let mut res = next.run(req).await;
        if claims {
            *res.status_mut() = corten::http::StatusCode::SWITCHING_PROTOCOLS;
        }
        res
    }
}

/// An answer whose body goes after the stages, where nothing puts its lines back: a `CONNECT`'s,
/// accepted, refused or a `200` with no tunnel behind it, and a `101`, switched or only claimed.
#[tokio::test]
async fn a_switched_answer_is_sent_the_same_whoever_writes_its_scopes_lines() {
    let serve = |eager: bool| async move {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = App::new(switches::router()).api(switches_api::api).dev(false).middleware(Claims);
        let app = app.connect(|mut req: Request| async move {
            match req.uri().authority().map(|at| at.host().to_owned()).as_deref() {
                Some("tunnel.localhost") => corten::upgrade::tunnel(&mut req, |_, _| async {}).unwrap(),
                Some("text.localhost") => Response::new("text ".repeat(400).into()),
                _ => corten::http::IntoResponse::into_response(corten::http::StatusCode::FORBIDDEN),
            }
        });
        let app = if eager { app.layer(tower::layer::util::Identity::new()) } else { app };
        (addr, tokio::spawn(async move { corten::serve_on(vec![listener], app).await.unwrap() }))
    };
    let ((direct, serving), (eager, reference)) = (serve(false).await, serve(true).await);
    let mut statuses = std::collections::BTreeSet::new();
    let connect = |host: &str| format!("CONNECT {host}.localhost:443 HTTP/1.1\r\nHost: {host}.localhost\r\n");
    let offer = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: upgrade, close\r\nUpgrade: echo\r\n");
    let plain = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    for asked in [
        connect("tunnel"),
        connect("text"),
        connect("refused"),
        offer("/switch"),
        offer("/unoffered"),
        offer("/api/switch"),
        offer("/api/unoffered"),
        plain("/unoffered"),
        plain("/api/unoffered"),
    ] {
        for coding in ["", "Accept-Encoding: gzip\r\n"] {
            let request = format!("{asked}{coding}\r\n");
            let (sent, expected) = tokio::join!(exchange(direct, &request), exchange(eager, &request));
            let said = request.replace("\r\n", " | ");
            assert_eq!(split(&sent), split(&expected), "{said}");
            let (head, _) = split(&sent);
            // A switch the connection refuses is sent with no line of the app's.
            if !head[9..].starts_with('5') {
                has_its_scopes_lines(&said, &head);
            }
            statuses.insert(format!("{} {}", asked.split(' ').next().unwrap(), &head[9..12]));
        }
    }
    for status in ["CONNECT 200", "CONNECT 403", "CONNECT 501", "GET 101", "GET 500"] {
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
