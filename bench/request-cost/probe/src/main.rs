// The probe bench/request-cost counts.
//
// Usage: <bin> <port> <api|short-head|pages|public-page|caller-page|new-pages|cost-patch|cost-layout|relay|error-pages|answers|prose|response-fields|rebuilt|screen|switch>
//   api, an app with an API and no pages:
//     GET, POST /baseline11  typed query parameters in (and a number in the body), a short String out
//     GET /unstaged11        the same answer from a route that says `unstaged`, which reads no body
//     GET /pipeline          a route that says `unstaged`, a short str out
//   pages, an app without an API: GET /page (about 12 KB) and /text (a short str).
//   prose: GET /prose renders four item descriptions as a page.
//          GET /json-prose returns the same descriptions as JSON.
//   public-page, with the answer store off: GET /page renders the same document as a Public page.
//   screen: GET /listing as a document or, with Accept: application/json, its title and data.
// PROBE_ALLOCATOR=jemalloc (or glibc) makes the probe refuse to start unless /proc/self/maps shows
// that allocator. PROBE_OWN_HTTP1=1 turns `App::own_http1` on (`own_http1`, below).
use corten::prelude::*;
mod idle_memory;

#[cfg_attr(corten_router_of, corten::routes(api = Root, standalone))]
#[cfg_attr(not(corten_router_of), corten::routes(api = Root))]
mod url {
    #[route("/")]
    pub struct Root;

    #[route("/baseline11", get = crate::baseline, post = crate::baseline)]
    pub struct Baseline {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }

    #[route("/unstaged11", get = crate::baseline_unstaged, unstaged)]
    pub struct BaselineUnstaged {
        pub a: Option<i64>,
        pub b: Option<i64>,
    }

    #[route("/pipeline", get = crate::pipeline, unstaged)]
    pub struct Pipeline;
}

#[corten::routes]
mod pages {
    #[route("/page", get = crate::page)]
    pub struct Page;

    #[route("/text", get = crate::text)]
    pub struct Text;
}

#[corten::routes]
mod public_pages {
    #[route("/page", get = crate::public_page)]
    pub struct Page;

    #[route("/text", get = crate::text)]
    pub struct Text;
}

/// The sum of the query values, plus the number in the body when there is one.
async fn baseline(Params(at): Params<url::Baseline>, body: String) -> String {
    let number = body.trim().parse::<i64>().unwrap_or(0);
    (at.a.unwrap_or(0) + at.b.unwrap_or(0) + number).to_string()
}

/// The sum of the query values. Not `baseline` on another route: a handler of a route that says
/// `unstaged` cannot take the body, so this one differs from it by the stages and by reading one.
async fn baseline_unstaged(Params(at): Params<url::BaselineUnstaged>) -> String {
    (at.a.unwrap_or(0) + at.b.unwrap_or(0)).to_string()
}

async fn pipeline() -> &'static str {
    "ok"
}

#[component]
fn Layout(req: &Req, title: &str, children: impl Render) -> impl Document {
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <title>{title}</title>
                <Corten />
            </head>
            <body><main>{children}</main></body>
        </html>
    }
}

async fn page(req: Req) -> HtmlResult {
    items(&req)
}

async fn public_page(req: Req) -> Public<HtmlResult> {
    Public::new(std::time::Duration::from_secs(60), items(&req))
}

fn items<For>(req: &Req) -> corten::Result<corten::HtmlResponse<For>> {
    req.page(html! {
        <Layout req={req} title="Items">
            <h1>"Items"</h1>
            <table>
                for n in 0..120u32 {
                    <tr>
                        <td>{n}</td>
                        <td>"A row of the page, about as long as a row of a listing is"</td>
                        <td>{n * 7}</td>
                    </tr>
                }
            </table>
        </Layout>
    })
}

async fn text() -> &'static str {
    "ok"
}

#[corten::routes]
mod screens {
    #[route("/listing", get = crate::listing, data = crate::ShownListing)]
    pub struct Listing;
}

#[derive(ToJson)]
pub struct ShownListing {
    name: &'static str,
}

async fn listing(req: Req) -> HtmlResult<corten::Screen<ShownListing>> {
    let shown = ShownListing { name: "Ashen" };
    req.screen(&shown, html! { <Layout req={&req} title="Listing">{shown.name}</Layout> })
}

/// Refuses to start unless the allocator PROBE_ALLOCATOR names is the one in use.
fn check_allocator() -> Result<(), Box<dyn std::error::Error>> {
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    let found = if maps.contains("libjemalloc") { "jemalloc" } else { "glibc" };
    eprintln!("ALLOCATOR {found}");
    match std::env::var("PROBE_ALLOCATOR") {
        Ok(asked) if asked != found => Err(format!("PROBE_ALLOCATOR={asked}, but the allocator is {found}").into()),
        _ => Ok(()),
    }
}

// The switch's code is below the markup and the header above it keeps its two lines on the
// allocator, so the markup stays on the lines it had: a page's id is made from where its markup
// is in the source, and moving it changes `page-browser`'s count (README.md, What a count is not).

/// Whether PROBE_OWN_HTTP1 asks for Corten's own HTTP/1.1 connection: `1`, or not set. Without it
/// the probe explicitly selects hyper. A probe built without the `own-http1` feature, as
/// build.sh builds it against a Corten that has no `App::own_http1`, refuses PROBE_OWN_HTTP1=1 with
/// a line that begins `NO own_http1:`, which the kit reads as a case this build cannot run.
fn own_http1() -> Result<bool, Box<dyn std::error::Error>> {
    match std::env::var("PROBE_OWN_HTTP1") {
        Err(std::env::VarError::NotPresent) => Ok(false),
        Ok(asked) if asked == "1" => Ok(true),
        _ => Err("PROBE_OWN_HTTP1 is 1 or not set".into()),
    }
}

// build-output.mjs matches the guard, signature and call as written; update it if any changes.
#[cfg(feature = "own-http1")]
fn switched(app: App, own: bool) -> Result<(App, bool), Box<dyn std::error::Error>> {
    Ok((app.own_http1(own), own))
}

#[cfg(feature = "native-http1")]
fn switched(app: App, _: bool) -> Result<(App, bool), Box<dyn std::error::Error>> {
    Ok((app, true))
}

#[cfg(not(any(feature = "own-http1", feature = "native-http1")))]
fn switched(app: App, own: bool) -> Result<(App, bool), Box<dyn std::error::Error>> {
    if !own {
        return Ok((app, false));
    }
    let word = "NO own_http1: this probe was built without the own-http1 feature, as against a Corten that has no App::own_http1";
    eprintln!("{word}");
    Err(word.into())
}

/// Count producing the access event, not formatting it or writing it to a terminal.
struct AccessSink;

impl tracing::Subscriber for AccessSink {
    fn enabled(&self, meta: &tracing::Metadata<'_>) -> bool {
        meta.is_event() && meta.target() == "corten::access" && *meta.level() == tracing::Level::INFO
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, _: &tracing::Event<'_>) {}
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// With no request to log, leave `serve_on`'s normal subscriber and the app default alone.
fn access_log(app: App) -> Result<App, Box<dyn std::error::Error>> {
    match std::env::var("PROBE_ACCESS_LOG") {
        Err(std::env::VarError::NotPresent) => Ok(app),
        Ok(asked) if asked == "1" => {
            tracing::subscriber::set_global_default(AccessSink)?;
            Ok(app.access_log(true))
        }
        _ => Err("PROBE_ACCESS_LOG is 1 or not set".into()),
    }
}

#[corten::routes]
mod mode_check {
    #[route("/", get = crate::trailed, unstaged)]
    pub struct Root;
}

async fn trailed() -> ([(&'static str, &'static str); 2], &'static str) {
    ([("transfer-encoding", "chunked"), ("trailer", "x-probe-mode")], "ok")
}

const MODE_HEAD_LIMIT: usize = 300;

/// At the head limit, an unfinished method gets Corten's 501 or hyper's 431. Require
/// the complete empty, closing response; an absence of bytes or fields proves neither mode.
fn wire_mode(answer: &str) -> std::io::Result<&'static str> {
    let invalid = || std::io::Error::other(format!("connection check did not get the expected wire answer: {answer:?}"));
    let head = answer.strip_suffix("\r\n\r\n").ok_or_else(invalid)?;
    let mut lines = head.split("\r\n");
    let mode = match lines.next() {
        Some("HTTP/1.1 501 Not Implemented") => "native",
        Some("HTTP/1.1 431 Request Header Fields Too Large") => "without",
        _ => return Err(invalid()),
    };
    let (mut length, mut close, mut date) = (false, false, false);
    for line in lines {
        let (name, value) = line.split_once(": ").ok_or_else(invalid)?;
        match name.to_ascii_lowercase().as_str() {
            "content-length" if !length && value == "0" => length = true,
            "connection" if !close && value == "close" => close = true,
            "date" if !date && value.len() == 29 && value.ends_with(" GMT") => date = true,
            _ => return Err(invalid()),
        }
    }
    if length && close && date { Ok(mode) } else { Err(invalid()) }
}

async fn check_mode(address: std::net::SocketAddr) -> std::io::Result<&'static str> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut client = tokio::net::TcpStream::connect(address).await?;
    client.write_all(&[b'A'; MODE_HEAD_LIMIT]).await?;
    let mut answer = String::new();
    client.read_to_string(&mut answer).await?;
    wire_mode(&answer)
}

#[test]
fn wire_mode_requires_the_complete_distinct_refusal() {
    let response = |status| format!("HTTP/1.1 {status}\r\nconnection: close\r\ncontent-length: 0\r\ndate: Wed, 09 Dec 2026 00:00:00 GMT\r\n\r\n");
    let native = response("501 Not Implemented");
    assert_eq!(wire_mode(&native).unwrap(), "native");
    assert_eq!(wire_mode(&response("431 Request Header Fields Too Large")).unwrap(), "without");
    for bad in [
        String::new(),
        "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n2\r\nok\r\n0\r\n\r\n".into(),
        response("501 Unexpected"),
        native.replace("connection: close\r\n", ""),
        native.replace("content-length: 0", "content-length: 1"),
        native.replace("content-length: 0", "content-length: 0\r\ncontent-length: 0"),
        format!("{native}extra"),
    ] {
        assert!(wire_mode(&bad).is_err(), "accepted {bad:?}");
    }
}

#[cfg(any(feature = "own-http1", feature = "native-http1"))]
mod fin_reply;
mod stalled_offer;
#[cfg(feature = "strict-pipelining")]
mod strict_check;

/// Long enough for App's conditional compression decision.
struct Static;
impl corten::assets::Embed for Static {
    const DIR: &'static str = "";
    const OWNER: &'static str = "probe::Static";
    const FILES: &'static [(&'static str, &'static [u8])] = &[("track.vtt", &{
        let mut bytes = [0; 3520];
        let mut i = 0;
        while i < bytes.len() {
            // Number each block, so no other 1,024-byte window can equal the range.
            bytes[i] = match i % 89 {
                0 => b'~',
                1 => 33 + (i / 89) as u8,
                at => 33 + at as u8,
            };
            i += 1;
        }
        bytes
    })];
}

struct Pass;
impl Middleware for Pass {
    async fn call(&self, req: corten::http::Request, next: impl corten::Next) -> corten::http::Response {
        next.run(req).await
    }
}

// caller-page: GET /page renders the pages' document for the caller its cookie names. It is down here so
// the markup above keeps its lines, which are in a page's id.
#[corten::routes]
mod caller_pages {
    #[route("/page", get = crate::caller_page)]
    pub struct Page;
    #[route("/page/cookie", get = crate::caller_cookie_page)]
    pub struct Cookie;
}

/// Who a page is for: what the request's cookie says.
#[derive(Clone, Hash)]
struct Visitor(String);

impl<S: Sync> corten::Identify<S> for Visitor {
    async fn identify(parts: &corten::http::request::Parts, _: &S) -> std::result::Result<Self, corten::Refused> {
        let cookie = parts.headers.get("cookie").and_then(|value| value.to_str().ok());
        Ok(Visitor(cookie.unwrap_or_default().to_owned()))
    }
}

async fn caller_page(corten::Caller(_visitor): corten::Caller<Visitor>, req: Req) -> HtmlResult {
    items(&req)
}

/// The same page, which renews the caller's session.
async fn caller_cookie_page(corten::Caller(_visitor): corten::Caller<Visitor>, req: Req) -> HtmlResult {
    Ok(items(&req)?.with_cookie(corten::security::cookie::SetCookie::new("session", "1")))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let usage = "usage: <port> <api|api-hsts|planned-json|planned-text|short-head|pages|public-page|caller-page|new-pages|cost-patch|cost-layout|relay|error-pages|answers|prose|json-read|json-value|response-fields|rebuilt|screen|static|static-pass|check-mode|switch|prefills|unsendable-head|quiet|fin-reply|idle-feed|discard|stalled-offer|words-api|words-cors|words-write|words-pages|server-tower|server-router|server-app|server-alone|server-floor|api-layer|api-middleware|tunnel>";
    let port: u16 = args.get(1).ok_or(usage)?.parse()?;
    let strict = match args.get(3).map(String::as_str) {
        None => false,
        Some("--strict-pipelining") if matches!(args[2].as_str(), "api" | "check-mode") => true,
        Some(_) => return Err("--strict-pipelining is supported only with the api and check-mode configurations".into()),
    };
    if args.get(2).is_some_and(|name| name == "static-pass") {
        let (app, own) = switched(App::new(Routes::new()).assets(Static), own_http1()?)?;
        let listener = listen(port, "static-pass", own, false)?;
        return Ok(corten::serve_on(vec![listener], app.middleware(Pass)).await?);
    }
    if args.get(2).is_some_and(|name| name == "rebuilt") {
        // Select the connection before the middleware changes the app's type.
        let (app, own) = switched(App::new(rebuilt::router()), own_http1()?)?;
        let listener = listen(port, "rebuilt", own, false)?;
        return Ok(corten::serve_on(vec![listener], app.middleware(Rebuild)).await?);
    }
    #[cfg(corten_server)]
    if let Some(name @ ("server-tower" | "server-router" | "server-app" | "server-alone" | "server-floor")) = args.get(2).map(String::as_str) {
        return server::serve(port, name).await;
    }
    #[cfg(corten_words)]
    if args.get(2).is_some_and(|name| name == "error-pages") {
        let (app, own) = switched(error_pages::app(), own_http1()?)?;
        let listener = listen(port, "error-pages", own, false)?;
        return Ok(corten::serve_on(vec![listener], app.middleware(error_pages::Relays)).await?);
    }
    let app = match args.get(2).map(String::as_str) {
        Some("api" | "stalled-offer") => App::new(Routes::new()).api(url::api),
        // The same app inside a tower layer that does nothing (`App::layer`).
        Some("api-layer") => App::new(Routes::new()).api(url::api).layer(tower_layer::Identity::new()),
        // The same app, whose API has one middleware that passes each request on (`Api::middleware`).
        Some("api-middleware") => App::new(Routes::new()).api(|routes| url::api(routes).middleware(Pass)),
        // The same app, whose policy says it is served only over HTTPS.
        Some("api-hsts") => App::new(Routes::new()).api(url::api).policy(corten::security::Policy::new().hsts()),
        Some("planned-json") => App::new(Routes::new()).api(planned_json::api),
        Some("planned-text") => App::new(Routes::new())
            .api::<url::Root>(|api| api.route::<PlannedBaseline>(corten::route::get(planned_baseline))),
        Some("short-head") => App::new(Routes::new()).api(url::api).max_request_head(300),
        Some("quiet") => App::new(quiet_routes::router()).send_timeout(std::time::Duration::from_millis(4)),
        Some("pages") => App::new(pages::router()),
        Some("public-page") => App::new(public_pages::router()).kept_answers(0),
        Some("caller-page") => App::new(caller_pages::router()),
        Some("new-pages") => App::new(new_pages::router()),
        Some("cost-patch") => App::new(cost_patch::router()),
        Some("cost-layout") => App::new(cost_layout::router()).layout_read(CostRead),
        Some("relay") => relay::app(),
        Some("answers") => App::new(answers::router()),
        Some("prose") => App::new(prose_routes::router()),
        Some("json-read") => App::new(Routes::new()).dev(false).api(json_reads::api),
        Some("json-value") => App::new(Routes::new()).dev(false).api(json_values::api),
        Some("response-fields") => App::new(response_fields::router()),
        Some("static") => App::new(Routes::new()).assets(Static),
        Some("screen") => App::new(screens::router()),
        Some("prefills") => App::new(prefills_routes::router()),
        Some("check-mode" | "detect-mode") => App::new(mode_check::router()).max_request_head(MODE_HEAD_LIMIT),
        Some("switch") => App::new(socket_switch::router()),
        #[cfg(corten_connect)]
        Some("tunnel") => App::new(Routes::new()).connect(open_tunnel, ()),
        #[cfg(not(corten_connect))]
        Some("tunnel") => App::new(Routes::new()).connect(open_tunnel),
        Some("unsendable-head") => App::new(unsendable::router()),
        #[cfg(any(feature = "own-http1", feature = "native-http1"))]
        Some("fin-reply") => App::new(fin_reply_routes::router()),
        Some("idle-feed") => App::new(feed_routes::router()),
        Some("discard") => App::new(discard_routes::router()).send_timeout(std::time::Duration::from_millis(4)),
        Some(name) if name.starts_with("words-") => words::app(name).ok_or(usage)?,
        _ => return Err(usage.into()),
    };
    let requested = own_http1()?;
    let (app, own) = switched(app, requested)?;
    if strict && !own {
        return Err("--strict-pipelining requires Corten's own HTTP/1.1 connection".into());
    }
    #[cfg(feature = "strict-pipelining")]
    let app = app.strict_pipelining(strict);
    #[cfg(not(feature = "strict-pipelining"))]
    if strict {
        return Err("the probe was not built with strict pipelining".into());
    }
    let app = access_log(app)?;
    #[cfg(feature = "strict-pipelining")]
    if strict && args[2] == "check-mode" {
        strict_check::check(app, switched(App::new(mode_check::router()), true)?.0).await?;
        eprintln!("connection check passed (strict_pipelining=on; batching rejected by the strict check)");
        return Ok(());
    }
    #[cfg(any(feature = "own-http1", feature = "native-http1"))]
    if args[2] == "fin-reply" {
        if !own {
            return Err("fin-reply requires Corten's own HTTP/1.1 connection".into());
        }
        let listener = listen(port, &args[2], own, strict)?;
        let wrap = |stream| std::future::ready(Ok::<_, std::io::Error>(fin_reply::AfterFin::new(stream)));
        return Ok(corten::serve_wrapped_with(vec![listener], wrap, app).await?);
    }
    if args[2] == "stalled-offer" {
        if !own {
            return Err("stalled-offer requires Corten's own HTTP/1.1 connection".into());
        }
        let listener = listen(port, &args[2], own, strict)?;
        let wrap = |stream| std::future::ready(Ok::<_, std::io::Error>(stalled_offer::StalledOffer::new(stream)));
        return Ok(corten::serve_wrapped(vec![listener], wrap, app).await?);
    }
    let listener = listen(port, &args[2], own, strict)?;
    let address = listener.local_addr()?;
    let serve = corten::serve_on(vec![listener], app);
    if matches!(args[2].as_str(), "check-mode" | "detect-mode") {
        let mode = tokio::select! {
            result = serve => { result?; return Err("probe stopped during the connection check".into()); }
            result = tokio::time::timeout(std::time::Duration::from_secs(5), check_mode(address)) => result??,
        };
        println!("{mode}");
    } else {
        serve.await?;
    }
    Ok(())
}

fn listen(
    port: u16,
    configuration: &str,
    own: bool,
    strict: bool,
) -> Result<tokio::net::TcpListener, Box<dyn std::error::Error>> {
    check_allocator()?;
    if let Some(path) = std::env::var_os("PROBE_REQUESTED_BYTES") {
        requested_bytes::start(path);
    }
    if std::env::var_os("PROBE_IDLE_MEMORY").is_some() {
        idle_memory::start()?;
    }
    // A queue as long as Linux allows by default: idle.mjs opens connections faster than one
    // runtime accepts them, and a connection the queue has no room for waits a second to retry.
    let socket = tokio::net::TcpSocket::new_v4()?;
    socket.set_reuseaddr(true)?;
    socket.bind(([127, 0, 0, 1], port).into())?;
    let listener = socket.listen(4096)?;
    let mode = if own { "on" } else { "off" };
    let order = if strict { " strict_pipelining=on" } else { "" };
    eprintln!("READY {configuration} on {port} own_http1={mode}{order}");
    Ok(listener)
}

mod prose;
mod requested_bytes;
// words-api, words-cors, words-write, words-pages: routes that name the stages they go without.
mod words;
// error-pages: GET /failure, /private-failure and /relayed-failure fail, and the app draws its
// error page. The other app's route goes without the error page by a word, so a commit without the
// words has no such configuration.
#[cfg(corten_words)]
mod error_pages;
// relay: GET /old reads the visitor's address and answers with another server's answer.
mod relay;
// server-tower, server-router: a tower service and a bare router on `Server`, with no `App`.
// server-app: the `api` configuration's app on the server it gives (`App::server`).
// server-alone: its routes with no app (`Router::of`), or `server-app` on a commit without it.
// server-floor: one handler with the floor around it, or `server-tower` on a commit without it.
#[cfg(corten_server)]
mod server;

#[corten::routes]
mod answers {
    #[route("/media", get = crate::media)]
    pub struct Buffered;
    #[route("/media-stream", get = crate::media_stream)]
    pub struct Streamed;
    #[route("/json", get = crate::typed_json)]
    pub struct JsonValue;
}

async fn media() -> corten::Media {
    corten::Media::new("application/octet-stream", "ok")
}

async fn media_stream() -> corten::Media {
    let chunk = Ok::<_, std::convert::Infallible>(corten::http::Bytes::from_static(b"st"));
    corten::Media::stream_sized("application/octet-stream", 2, futures_util::stream::iter([chunk]))
}

async fn typed_json() -> Json<i64> {
    Json(42)
}

#[corten::routes(api = Root)]
mod json_reads {
    #[route("/read")]
    pub struct Root;

    #[route("/read/{id}", get = crate::json_read)]
    pub struct Read {
        pub id: u32,
    }

    #[route("/read/sum/{id}", post = crate::json_write)]
    pub struct Sum {
        pub id: u32,
    }
}

async fn json_read(Params(at): Params<json_reads::Read>) -> Json<u32> {
    Json(at.id)
}

/// The id plus the number in the JSON body.
async fn json_write(Params(at): Params<json_reads::Sum>, Json(n): Json<u32>) -> Json<u32> {
    Json(at.id + n)
}

#[corten::routes(api = Root)]
mod json_values {
    #[route("/value")]
    pub struct Root;

    #[route("/value/count", post = crate::json_value)]
    pub struct Count;
}

/// How many entries the top level of a JSON body read whole as a `Value` holds.
async fn json_value(Json(document): Json<serde_json::Value>) -> Json<usize> {
    Json(document.as_array().map_or(0, Vec::len))
}

#[corten::routes]
mod response_fields {
    #[route("/cookie-path", get = crate::cookie_path)]
    pub struct CookiePath;

    #[route("/redirect-target", get = crate::redirect_target)]
    pub struct RedirectTarget;
}

async fn cookie_path() -> corten::JsonResponse {
    Json(1u32).with_cookie(corten::security::cookie::SetCookie::new("a", "1").path("/caf\u{e9}"))
}

async fn redirect_target(req: Req) -> HtmlResult {
    let target: corten::http::Uri = "/caf\u{e9}?city=Z\u{fc}rich".parse().expect("valid fixture URI");
    req.moved(&target)
}

#[corten::routes]
mod rebuilt {
    #[route("/rebuilt-json", get = crate::typed_json)]
    pub struct JsonValue;
}

struct Rebuild;

impl Middleware for Rebuild {
    async fn call(&self, req: corten::http::Request, next: impl corten::Next) -> corten::http::Response {
        let (parts, body) = req.into_parts();
        let mut fresh = corten::http::Request::new(body);
        *fresh.method_mut() = parts.method;
        *fresh.uri_mut() = parts.uri;
        *fresh.version_mut() = parts.version;
        *fresh.headers_mut() = parts.headers;

        let (parts, body) = next.run(fresh).await.into_parts();
        let mut fresh = corten::http::Response::new(body);
        *fresh.status_mut() = parts.status;
        *fresh.version_mut() = parts.version;
        *fresh.headers_mut() = parts.headers;
        fresh
    }
}

#[corten::routes]
mod socket_switch {
    // Not `unstaged`: a handler that takes `Option<Upgrade>` needs the stages.
    #[route("/socket", get = crate::socket_or_text)]
    pub struct Socket;
}

async fn socket_or_text(upgrade: Option<corten::upgrade::Upgrade>) -> corten::Result<corten::upgrade::SwitchOr<&'static str>> {
    use corten::upgrade::SwitchOr;
    use tokio::io::AsyncWriteExt;

    match upgrade {
        Some(upgrade) => Ok(upgrade
            .websocket(|mut stream, _signal| async move {
                // One unmasked close frame with no payload, then drop the stream.
                let _ = stream.write_all(b"\x88\x00").await;
            })?
            .into()),
        None => Ok(SwitchOr::Answer("ok")),
    }
}

/// A tunnel that writes four bytes and drops the stream, as the switch's work does.
#[cfg(corten_connect)]
async fn open_tunnel(connect: corten::upgrade::Connect) -> corten::Result<corten::upgrade::Switch> {
    use tokio::io::AsyncWriteExt;

    connect.tunnel(|mut stream, _signal| async move {
        let _ = stream.write_all(b"open").await;
    })
}

/// The same on a commit whose tunnel handler takes the whole request.
#[cfg(not(corten_connect))]
async fn open_tunnel(mut req: corten::http::Request) -> corten::Result<corten::http::Response> {
    use tokio::io::AsyncWriteExt;

    corten::upgrade::tunnel(&mut req, |mut stream, _signal| async move {
        let _ = stream.write_all(b"open").await;
    })
}

#[corten::routes]
mod prefills_routes {
    #[route("/prefill-f32", get = crate::prefills::binary32)]
    pub struct Binary32;

    #[route("/prefill-f32-exact", get = crate::prefills::binary32_exact)]
    pub struct Binary32Exact;

    #[route("/prefill-f64", get = crate::prefills::binary64)]
    pub struct Binary64;
}

mod prefills;

#[corten::routes]
mod unsendable {
    #[route("/unsendable-head", get = crate::wrong_length, unstaged)]
    pub struct WrongLength;
}

async fn wrong_length() -> ([(corten::http::header::HeaderName, &'static str); 1], &'static str) {
    ([(corten::http::header::CONTENT_LENGTH, "3")], "ok")
}

#[corten::routes]
mod quiet_routes {
    #[route("/wait", get = crate::wait_for_quiet_timeout)]
    pub struct Wait;
}

async fn wait_for_quiet_timeout() -> &'static str {
    std::future::pending().await
}

#[cfg(any(feature = "own-http1", feature = "native-http1"))]
#[corten::routes]
mod fin_reply_routes {
    #[route("/wait", get = crate::wait_then_reply)]
    pub struct Wait;
}

#[cfg(any(feature = "own-http1", feature = "native-http1"))]
async fn wait_then_reply(ended: corten::ConnectionInfo<std::sync::Arc<tokio::sync::Notify>>) -> &'static str {
    ended.0.notified().await;
    // Also stay pending for a poll if the transport already saw EOF before this handler starts.
    tokio::task::yield_now().await;
    "waited"
}

#[derive(Clone, serde::Serialize)]
pub struct FeedRow;

impl corten::feed::Row for FeedRow {
    fn id(&self) -> &str {
        "probe"
    }
}

#[corten::routes]
mod feed_routes {
    #[route("/feed", get = crate::idle_feed, rows = crate::FeedRow)]
    pub struct Live;
}

struct Subscription;

impl Drop for Subscription {
    fn drop(&mut self) {
        feed_released();
    }
}

// Count the guard's release even on the last socket, where no next request checks it.
static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[inline(never)]
fn feed_released() {
    HELD.store(false, std::sync::atomic::Ordering::Relaxed);
}

async fn idle_feed() -> corten::feed::FeedResponse<FeedRow> {
    use corten::feed::{Cursor, Feed, Since};
    static FEED: std::sync::LazyLock<Feed<FeedRow>> =
        std::sync::LazyLock::new(|| Feed::follow("probe", 0, []));
    assert_eq!(FEED.subscribers(), 0);
    assert!(!HELD.swap(true, std::sync::atomic::Ordering::Relaxed));
    FEED.live_with(Since(Some(Cursor::new("probe", 0))), Subscription)
}

#[corten::routes]
mod discard_routes {
    #[route("/discard", post = crate::read_one_then_leave)]
    pub struct Discard;
}

async fn read_one_then_leave(request: corten::http::Request) -> &'static str {
    use futures_util::StreamExt;

    let mut body = request.into_body().into_data_stream();
    match body.next().await {
        Some(Ok(first)) if first.as_ref() == b"x" => {}
        _ => return "wrong first piece",
    }
    drop(body);
    // Corten, not a racing handler timer, must finish this incomplete upload.
    std::future::pending().await
}

#[derive(corten::Route)]
#[route("/baseline11")]
struct PlannedBaseline {
    a: Option<i64>,
    b: Option<i64>,
}

/// The same query as the historical GET, but with no body reader.
async fn planned_baseline(Params(at): Params<PlannedBaseline>) -> String {
    (at.a.unwrap_or(0) + at.b.unwrap_or(0)).to_string()
}

#[corten::routes(api = Root)]
mod planned_json {
    #[route("/")]
    pub struct Root;

    #[route("/json/50", get = crate::json_rows)]
    pub struct Rows {
        pub m: Option<u32>,
    }
}

#[derive(ToJson)]
struct JsonRow {
    id: usize,
    name: &'static str,
    marker: u32,
}

async fn json_rows(Params(asked): Params<planned_json::Rows>) -> Json<[JsonRow; 50]> {
    Json(std::array::from_fn(|id| JsonRow { id, name: "A row of the JSON listing", marker: asked.m.unwrap_or_default() }))
}

#[corten::routes]
mod prose_routes {
    #[route("/prose", get = crate::prose::page)]
    pub struct Page;

    #[route("/json-prose", get = crate::prose::json)]
    pub struct JsonValue;
}

#[corten::routes]
mod cost_patch {
    #[route("/patch", post = crate::cost_patch)]
    pub struct Patch;
}

#[corten::routes]
mod cost_layout {
    #[route("/page", get = crate::cost_layout_page)]
    pub struct Page;
}

#[derive(Id)]
struct CostPatchId;

async fn cost_patch(req: Req) -> HtmlResult {
    let action = req.action().ok_or_else(corten::Error::not_found)?;
    Ok(action
        .patch(html! { <p id={CostPatchId}>"saved"</p> })?
        .with_cookie(corten::security::cookie::SetCookie::new("session", "1")))
}

/// A header's count for whoever is signed in, as the guide's cart count is read.
struct CostRead;

impl corten::LayoutRead for CostRead {
    type Value = Option<u32>;

    fn start(&self, parts: &corten::http::request::Parts) -> Option<impl std::future::Future<Output = Self::Value> + Send + 'static> {
        let parts = parts.clone();
        Some(async move { corten::Caller::<Visitor>::find(&parts, &()).await.is_ok().then_some(7) })
    }

    fn view(value: &Self::Value) -> impl Render + '_ {
        html! {
            if let Some(count) = value {
                {*count}
            }
        }
    }
}

#[component]
fn CostLayout(req: &Req, children: impl Render) -> impl Document {
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head>
                <meta charset="utf-8">
                <title>"Items"</title>
                <Corten />
            </head>
            <body>
                <header>"Count "{corten::later::<CostRead>()}</header>
                <main>{children}</main>
            </body>
        </html>
    }
}

async fn cost_layout_page(req: Req) -> HtmlResult {
    req.page(html! {
        <CostLayout req={&req}>
            <h1>"Items"</h1>
            for description in crate::prose::descriptions() {
                <p>{description}</p>
            }
        </CostLayout>
    })
}

// new-pages: GET /page renders about the pages' document, with a number in it that no earlier one had.
#[corten::routes]
mod new_pages {
    #[route("/page", get = crate::new_page)]
    pub struct Page;
}

async fn new_page(req: Req) -> HtmlResult {
    static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    // As many digits in each, so every page is as long.
    let number = 1_000_000 + MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    req.page(html! {
        <Layout req={&req} title="Items">
            <h1>"Items " {number}</h1>
            <table>
                for n in 0..120u32 {
                    <tr>
                        <td>{n}</td>
                        <td>"A row of the page, about as long as a row of a listing is"</td>
                        <td>{n * 7}</td>
                    </tr>
                }
            </table>
        </Layout>
    })
}
