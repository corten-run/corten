//! How a request finds its route, as the wire shows it: raw HTTP/1.1 sent to `corten::serve_on`
//! and the answer read back as bytes. No type of the router under Corten is named here, so the
//! same cases hold whichever router dispatches (docs/design.md#choice-axum-router): matching,
//! `HEAD`, `405` with `Allow`, `501` for a method no route has, percent-decoding, catch-alls, a
//! suffix after a parameter, areas, an API's failures and an unstaged route. Every wire answer
//! must carry the router's complete answer with the native connection's framing and close fields.

use std::net::SocketAddr;

use corten::{http, http::Body, App, Params, Route as _};
use http_body_util::BodyExt;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::OnceCell,
};
use tower::ServiceExt;

#[corten::routes]
mod url {
    #[route("/", get = crate::home)]
    pub struct Home;

    #[route("/items/{id}", get = crate::item, post = crate::item)]
    pub struct Item {
        pub id: u32,
    }

    #[route("/items/new", get = crate::new_item)]
    pub struct NewItem;

    #[route("/names/{name}", get = crate::name)]
    pub struct Name<'a> {
        pub name: std::borrow::Cow<'a, str>,
    }

    #[route("/notes/{title}/edit", get = crate::edit_note)]
    pub struct EditNote<'a> {
        pub title: &'a str,
    }

    #[route("/shelves/{id}/", get = crate::shelf)]
    pub struct Shelf<'a> {
        pub id: &'a str,
    }

    #[route("/files/{*rest}", get = crate::file)]
    pub struct File<'a> {
        pub rest: std::borrow::Cow<'a, str>,
    }

    #[route("/feeds/{name}.xml", get = crate::feed)]
    pub struct Feed<'a> {
        pub name: &'a str,
    }

    #[route("/ping", get = crate::ping, unstaged)]
    pub struct Ping;

    #[route("/pay/{step}", get = crate::pay_step)]
    pub struct PayStep<'a> {
        pub step: &'a str,
    }

    // The app's only `PUT`, `DELETE` and `PATCH`, so another route's are a 405, not a 501.
    #[route("/drafts/{id}", put = crate::draft, delete = crate::draft, patch = crate::draft)]
    pub struct Draft {
        pub id: u32,
    }
}

#[corten::routes(api = PayApi)]
mod pay {
    #[route("/pay/api")]
    pub struct PayApi;

    #[route("/pay/api/go", get = crate::go)]
    pub struct Go;
}

#[corten::routes(area = Shop)]
mod shop {
    #[route("/shop")]
    pub struct Shop;

    #[route("/shop/cart", get = crate::cart)]
    pub struct Cart;
}

#[corten::routes(api = V1)]
mod v1 {
    #[route("/v1")]
    pub struct V1;

    #[route("/v1/things/{id}", get = crate::thing)]
    pub struct Thing {
        pub id: u32,
    }

    #[route("/v1/count/{n}", get = crate::count, unstaged)]
    pub struct Count {
        pub n: u32,
    }

    #[route("/v1/export/{name}.csv", get = crate::export, unstaged)]
    pub struct Export<'a> {
        pub name: &'a str,
    }
}

async fn home() -> &'static str {
    "home"
}

async fn item(at: Params<url::Item>) -> String {
    format!("item {}", at.id)
}

async fn new_item() -> &'static str {
    "new"
}

async fn name(at: Params<url::Name<'_>>) -> String {
    at.name.to_string()
}

async fn edit_note(at: Params<url::EditNote<'_>>) -> String {
    format!("edit {}", at.title)
}

async fn shelf(at: Params<url::Shelf<'_>>) -> String {
    format!("shelf {:?}", at.id)
}

async fn file(at: Params<url::File<'_>>) -> String {
    at.rest.to_string()
}

async fn feed(at: Params<url::Feed<'_>>) -> String {
    at.name.to_string()
}

async fn ping() -> &'static str {
    "pong"
}

async fn cart() -> &'static str {
    "cart"
}

async fn thing(at: Params<v1::Thing>) -> String {
    format!("thing {}", at.id)
}

async fn pay_step(at: Params<url::PayStep<'_>>) -> String {
    format!("step {}", at.step)
}

async fn go() -> &'static str {
    "go"
}

async fn count(at: Params<v1::Count>) -> Result<String, corten::http::StatusCode> {
    match at.n {
        0 => Err(corten::http::StatusCode::NOT_FOUND),
        n => Ok(format!("count {n}")),
    }
}

async fn export(at: Params<v1::Export<'_>>) -> String {
    format!("export {}", at.name)
}

async fn draft(at: Params<url::Draft>) -> String {
    format!("draft {}", at.id)
}

fn app() -> App {
    App::new(url::router()).area(shop::area).api(v1::api).api(pay::api)
}

/// The app, shared by the tests in this file.
async fn server() -> SocketAddr {
    static SERVERS: OnceCell<SocketAddr> = OnceCell::const_new();
    // `HOSTS` adds to the hosts the app answers to, which the 421 cases fix.
    assert!(std::env::var_os("HOSTS").is_none(), "unset HOSTS to run the dispatch suite");
    *SERVERS
        .get_or_init(|| async {
            {
                // Bound here, served on a runtime of its own, which outlives each test's.
                let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                listener.set_nonblocking(true).unwrap();
                let addr = listener.local_addr().unwrap();
                std::thread::spawn(move || {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
                    runtime.block_on(async {
                        corten::serve_on(vec![TcpListener::from_std(listener).unwrap()], app()).await.unwrap();
                    });
                });
                addr
            }
        })
        .await
}

/// An answer as the wire carried it.
#[derive(Clone, Debug, PartialEq)]
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

/// Sends `method target` with `headers` on a connection of its own and reads the whole answer.
async fn send(method: &str, target: &str, headers: &[(&str, &str)]) -> Answer {
    send_to("localhost", method, target, headers).await
}

/// [`send`] naming `host`: sent over the app connection.
async fn send_to(host: &str, method: &str, target: &str, headers: &[(&str, &str)]) -> Answer {
    let mut request = format!("{method} {target} HTTP/1.1\r\nhost: {host}\r\nconnection: close\r\n");
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    let answer = read_answer(server().await, &request).await;
    let expected = expected_answer(host, method, target, headers).await;
    assert_eq!(answer.status, expected.status, "{method} {target} to {host}");
    assert_eq!(answer.body, expected.body, "{method} {target} to {host}");
    assert!(answer.headers.iter().filter(|(name, _)| name == "date").count() <= 1, "{method} {target} to {host}");
    assert!(
        answer.headers.iter().filter(|(name, _)| name != "date").eq(expected.headers.iter()),
        "{method} {target} to {host}: got {:?}, expected {:?}",
        answer.headers,
        expected.headers
    );
    answer
}

/// Keep the app's own headers and body independent of the HTTP encoder, including dynamic ETags
/// and repeated fields. The native connection adds only close and, when absent, the body length.
async fn expected_answer(host: &str, method: &str, target: &str, headers: &[(&str, &str)]) -> Answer {
    let mut builder = http::Request::builder().method(method).uri(target).header("host", host).header("connection", "close");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let response = app().router().oneshot(builder.body(Body::empty()).unwrap()).await.unwrap();
    let (parts, body) = response.into_parts();
    let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
    let mut headers =
        parts.headers.iter().map(|(name, value)| (name.to_string(), value.to_str().unwrap().to_string())).collect::<Vec<_>>();
    headers.push(("connection".into(), "close".into()));
    if !parts.headers.contains_key("content-length") {
        headers.push(("content-length".into(), body.len().to_string()));
    }
    Answer { status: parts.status.as_u16(), headers, body }
}

/// Sends `request` on a connection of its own to `addr` and reads the whole answer.
async fn read_answer(addr: SocketAddr, request: &str) -> Answer {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.unwrap();
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").expect("an answer's head") + 4;
    let head = String::from_utf8(raw[..end].to_vec()).unwrap();
    let mut lines = head.split("\r\n");
    let status = lines.next().unwrap().split(' ').nth(1).unwrap().parse().unwrap();
    let headers: Vec<(String, String)> = lines
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (name, value) = line.split_once(':').unwrap();
            (name.to_ascii_lowercase(), value.trim().to_string())
        })
        .collect();
    Answer { status, headers, body: String::from_utf8(raw[end..].to_vec()).unwrap() }
}

async fn get(target: &str) -> Answer {
    send("GET", target, &[]).await
}

fn methods(allow: Option<&str>) -> Vec<String> {
    let mut methods: Vec<String> = allow.unwrap_or("").split(',').map(|m| m.trim().to_string()).collect();
    methods.sort();
    methods
}

#[tokio::test]
async fn a_path_finds_its_route_and_nothing_else() {
    assert_eq!((get("/").await.status, get("/").await.body), (200, "home".to_string()));
    let item = get("/items/7").await;
    assert_eq!((item.status, item.body.as_str()), (200, "item 7"));
    // A segment of text is chosen over a parameter in the same place.
    assert_eq!(get("/items/new").await.body, "new");
    // The query is not part of the path.
    assert_eq!(get("/items/7?sort=price").await.body, "item 7");
    // A target in absolute form is matched by its path.
    assert_eq!(get("http://localhost/items/7").await.body, "item 7");
    // Paths are matched as sent: case, a trailing slash, an empty segment and dot segments count.
    for path in ["/Items/7", "/items/7/", "//items/7", "/items/../items/7", "/nowhere"] {
        assert_eq!(get(path).await.status, 404, "{path}");
    }
    // A parameter must be nonempty, including before another segment.
    assert_eq!(get("/notes/plan/edit").await.body, "edit plan");
    assert_eq!(get("/notes//edit").await.status, 404);
    assert_eq!(get("/names/").await.status, 404);
}

#[tokio::test]
async fn a_parameter_that_does_not_parse_is_a_400() {
    assert_eq!(get("/items/seven").await.status, 400);
    assert_eq!(get("/items/99999999999").await.status, 400);
}

#[tokio::test]
async fn a_parameter_is_percent_decoded_after_the_path_is_matched() {
    assert_eq!(get("/names/caf%C3%A9").await.body, "caf\u{e9}");
    // A value with no `%` reads as written, and one whose `%` is no escape keeps it.
    assert_eq!(get("/names/plain").await.body, "plain");
    assert_eq!(get("/names/a%zz").await.body, "a%zz");
    // An encoded slash stays inside its segment.
    assert_eq!(get("/names/a%2Fb").await.body, "a/b");
    assert_eq!(get("/names/a%20b").await.body, "a b");
    // Bytes that are not UTF-8 are refused.
    assert_eq!(get("/names/%FF").await.status, 400);
}

/// A value with characters outside ASCII and no `%` never reaches a route's reader, so a path
/// value read without the decoder is always ASCII: a target that is not ASCII is refused as
/// malformed before routing, whether the request was built in the app (the `http` crate's URI
/// holds it) or sent on the wire. The same characters percent-encoded are read decoded.
#[tokio::test]
async fn a_raw_value_outside_ascii_is_refused_and_its_encoded_form_is_read() {
    let built = expected_answer("localhost", "GET", "/names/caf\u{e9}", &[]).await;
    assert_eq!(built.status, 400);
    let wire = "GET /names/caf\u{e9} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n";
    assert_eq!(read_answer(server().await, wire).await.status, 400);
    assert_eq!(get("/names/caf%C3%A9").await.body, "caf\u{e9}");
}

#[tokio::test]
async fn a_catch_all_takes_the_rest_of_the_path_and_not_nothing() {
    assert_eq!(get("/files/a/b/c.txt").await.body, "a/b/c.txt");
    assert_eq!(get("/files/a").await.body, "a");
    assert_eq!(get("/files/").await.status, 404);
    assert_eq!(get("/files").await.status, 404);
}

/// What a release build writes for a value no link carries (docs/design.md#limit-path-values),
/// `%FF` after it, is a 400 wherever the parameter sits: no browser resolves it away, and no
/// parameter reads a value that is not UTF-8. A value that only contains dots reads back.
#[tokio::test]
async fn a_value_no_link_carries_is_a_400() {
    for path in [
        "/names/..%FF",
        "/names/.%FF",
        "/names/%FF",
        "/notes/..%FF/edit",
        "/notes/%FF/edit",
        "/shelves/%FF/",
        "/files/public/..%FF/private/report.pdf",
        "/files/..%FF/..%FF/x",
        "/files/%FF",
        "/feeds/%FF.xml",
    ] {
        assert_eq!(get(path).await.status, 400, "{path}");
    }
    for (path, value) in [
        ("/names/a.b", "a.b"),
        ("/names/...", "..."),
        ("/names/.hidden", ".hidden"),
        ("/feeds/..xml", "."),
        ("/files/a/.../b", "a/.../b"),
        ("/files//a", "/a"),
    ] {
        let answer = get(path).await;
        assert_eq!((answer.status, answer.body.as_str()), (200, value), "{path}");
    }
}

/// An empty parameter is not a match, before another segment or a trailing `/` either.
#[tokio::test]
async fn a_value_between_two_segments_cannot_be_empty() {
    assert_eq!(get("/notes//edit").await.status, 404);
    assert_eq!(get("/shelves//").await.status, 404);
    let shelf = get(&url::Shelf { id: "a.b" }.href()).await;
    assert_eq!((shelf.status, shelf.body.as_str()), (200, "shelf \"a.b\""));
}

#[tokio::test]
async fn text_after_a_parameter_is_part_of_the_match() {
    assert_eq!(get("/feeds/news.xml").await.body, "news");
    assert_eq!(get("/feeds/news").await.status, 404);
    assert_eq!(get("/feeds/news.rss").await.status, 404);
}

#[tokio::test]
async fn head_is_get_without_the_body() {
    for path in ["/items/7", "/ping"] {
        let got = get(path).await;
        let head = send("HEAD", path, &[]).await;
        assert_eq!(head.status, 200, "{path}");
        assert_eq!(head.body, "", "{path}");
        assert!(got.header("content-length").is_some(), "{path}: {:?}", got.headers);
        assert_eq!(head.header("content-length"), got.header("content-length"), "{path}");
        assert_eq!(head.header("content-type"), got.header("content-type"), "{path}");
        said_once_and_not_chunked(&got, path);
        said_once_and_not_chunked(&head, path);
        assert_eq!(got.header("content-length"), Some(got.body.len().to_string().as_str()), "{path}");
    }
    let missing = send("HEAD", "/nowhere", &[("accept", "text/html")]).await;
    assert_eq!((missing.status, missing.body.as_str()), (404, ""));
    // The error page says its length the same way, to a `GET` and to a `HEAD`.
    let page = send("GET", "/nowhere", &[("accept", "text/html")]).await;
    said_once_and_not_chunked(&page, "/nowhere");
    assert_eq!(page.header("content-length"), Some(page.body.len().to_string().as_str()));
    assert_eq!(missing.header("content-length"), page.header("content-length"));
}

/// The answer has one `Content-Length` and no `Transfer-Encoding`.
fn said_once_and_not_chunked(answer: &Answer, path: &str) {
    assert_eq!(answer.headers.iter().filter(|(name, _)| name == "content-length").count(), 1, "{path}: {:?}", answer.headers);
    assert_eq!(answer.header("transfer-encoding"), None, "{path}");
}

#[tokio::test]
async fn a_method_the_route_has_no_handler_for_is_a_405_that_says_which_it_has() {
    for method in ["PUT", "DELETE", "PATCH"] {
        let refused = send(method, "/items/7", &[]).await;
        assert_eq!(refused.status, 405, "{method}");
        assert_eq!(methods(refused.header("allow")), ["GET", "HEAD", "POST"], "{method}");
    }
    let refused = send("POST", "/", &[]).await;
    assert_eq!((refused.status, methods(refused.header("allow"))), (405, vec!["GET".into(), "HEAD".into()]));
    let refused = send("PUT", "/ping", &[]).await;
    assert_eq!((refused.status, methods(refused.header("allow"))), (405, vec!["GET".into(), "HEAD".into()]));
    assert_eq!(refused.header("content-security-policy"), Some("sandbox"));
    // OPTIONS, which no route here names, is always one the server implements: its caller asks
    // what the resource allows, and the 405's `Allow` tells it.
    let refused = send("OPTIONS", "/items/7", &[]).await;
    assert_eq!((refused.status, methods(refused.header("allow"))), (405, vec!["GET".into(), "HEAD".into(), "POST".into()]));
    // The path is matched before the method: `/items/new` has no POST, and `/items/{id}`'s is
    // not tried in its place.
    let refused = send("POST", "/items/new", &[]).await;
    assert_eq!((refused.status, methods(refused.header("allow"))), (405, vec!["GET".into(), "HEAD".into()]));
}

#[tokio::test]
async fn a_method_no_route_in_the_app_has_is_a_501_with_no_allow() {
    // RFC 9110 9.1: the server implements it for no resource, so this one's `Allow` is not the
    // answer. `TRACE` is HTTP's own, and no route here names it.
    // Methods are case-sensitive (9.1): `get` is not `GET` but an extension method no route has.
    for method in ["PROPFIND", "QUERY", "TRACE", "get"] {
        let refused = send(method, "/items/7", &[]).await;
        assert_eq!((refused.status, refused.header("allow")), (501, None), "{method}");
    }
    // A method some route has stays a 405 where this route lacks it.
    let refused = send("PUT", "/", &[]).await;
    assert_eq!((refused.status, methods(refused.header("allow"))), (405, vec!["GET".into(), "HEAD".into()]));
    assert_eq!(send("PUT", "/drafts/2", &[]).await.body, "draft 2");
    // A browser gets the error page, an unstaged route its lane's headers and an API its JSON.
    let page = send("PROPFIND", "/items/7", &[("accept", "text/html")]).await;
    assert_eq!(page.status, 501);
    assert!(page.header("content-type").unwrap().starts_with("text/html"), "{:?}", page.headers);
    let unstaged = send("PROPFIND", "/ping", &[]).await;
    assert_eq!((unstaged.status, unstaged.header("content-security-policy")), (501, Some("sandbox")));
    for target in ["/v1/things/3", "/v1/count/3"] {
        let api = send("QUERY", target, &[]).await;
        assert_eq!((api.status, api.header("content-type"), api.header("allow")), (501, Some("application/problem+json"), None));
    }
    // The path is matched before the method: an unknown URL is a 404, whatever the method.
    assert_eq!(send("PROPFIND", "/nowhere", &[]).await.status, 404);
    assert_eq!(send("PROPFIND", "/v1/nowhere", &[]).await.status, 404);
    // `CONNECT` as a client sends it, to a host and port (RFC 9110 9.3.6), asks for a tunnel,
    // which Corten does not make: the host check's 501, before any route is looked for.
    assert_eq!(send("CONNECT", "localhost:443", &[]).await.status, 501);
    // Only the wire checks the target form. A programmatic request still gets the router's 501.
    let synthetic = expected_answer("localhost", "CONNECT", "/items/7", &[]).await;
    assert_eq!((synthetic.status, synthetic.header("allow")), (501, None));
    let wire = read_answer(server().await, "CONNECT /items/7 HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await;
    assert_eq!((wire.status, wire.header("allow")), (400, None));
}

#[tokio::test]
async fn a_static_segment_is_matched_as_sent_and_not_decoded() {
    assert_eq!(get("/%69tems/7").await.status, 404);
    // `/items/new` encoded is not that route: it is `/items/{id}` with an id that is not a number.
    assert_eq!(get("/items/%6Eew").await.status, 400);
    // Nor is the text after a parameter: `.xml` encoded is not the route's suffix.
    assert_eq!(get("/feeds/news%2Exml").await.status, 404);
}

#[tokio::test]
async fn a_host_the_app_does_not_answer_to_is_a_421_on_every_route() {
    for path in ["/items/7", "/ping", "/v1/count/3", "/nowhere"] {
        assert_eq!(send_to("rebound.attacker.example", "GET", path, &[]).await.status, 421, "{path}");
    }
    assert_eq!(send_to("localhost:3000", "GET", "/ping", &[]).await.status, 200);
}

#[tokio::test]
async fn an_unknown_path_is_the_app_s_error_page_and_an_api_s_is_its_json() {
    let page = send("GET", "/nowhere", &[("accept", "text/html")]).await;
    assert_eq!(page.status, 404);
    assert!(page.header("content-type").unwrap().starts_with("text/html"), "{:?}", page.headers);
    let under_area = send("GET", "/shop/nowhere", &[("accept", "text/html")]).await;
    assert_eq!(under_area.status, 404);
    assert!(under_area.header("content-type").unwrap().starts_with("text/html"));
    let under_api = get("/v1/nowhere").await;
    assert_eq!((under_api.status, under_api.header("content-type")), (404, Some("application/problem+json")));
    let refused = send("PUT", "/v1/things/3", &[]).await;
    assert_eq!((refused.status, refused.header("content-type")), (405, Some("application/problem+json")));
    assert_eq!(methods(refused.header("allow")), ["GET", "HEAD"]);
}

#[tokio::test]
async fn an_area_s_and_an_api_s_routes_are_found_under_their_prefix() {
    assert_eq!(get("/shop/cart").await.body, "cart");
    assert_eq!(get("/v1/things/3").await.body, "thing 3");
    assert_eq!(get("/v1/things/three").await.status, 400);
    // A prefix with no route of its own.
    assert_eq!(send("GET", "/shop", &[("accept", "text/html")]).await.status, 404);
    let v1 = get("/v1").await;
    assert_eq!((v1.status, v1.header("content-type")), (404, Some("application/problem+json")));
}

#[tokio::test]
async fn every_path_under_an_api_s_prefix_is_the_api_s_own() {
    assert_eq!(get("/pay/one").await.body, "step one");
    assert_eq!(get("/pay/api/go").await.body, "go");
    // `/pay/{step}` would match it, and the API answers it instead.
    let prefix = get("/pay/api").await;
    assert_eq!((prefix.status, prefix.header("content-type")), (404, Some("application/problem+json")));
}

#[tokio::test]
async fn an_unstaged_route_is_found_as_any_other() {
    let ping = get("/ping").await;
    assert_eq!((ping.status, ping.body.as_str()), (200, "pong"));
    assert_eq!(ping.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(get("/ping/").await.status, 404);
    assert_eq!(get("/v1/export/sales.csv").await.body, "export sales");
}

#[tokio::test]
async fn an_unstaged_route_under_an_api_fails_as_the_api_does() {
    assert_eq!(get("/v1/count/3").await.body, "count 3");
    let problem = Some("application/problem+json");
    for (method, target, status) in [
        ("GET", "/v1/count/0", 404),
        ("GET", "/v1/count/three", 400),
        ("PUT", "/v1/count/3", 405),
        ("GET", "/v1/export/sales", 404),
    ] {
        let failed = send(method, target, &[]).await;
        assert_eq!((failed.status, failed.header("content-type")), (status, problem), "{method} {target}");
        assert_eq!(failed.header("content-security-policy"), Some("sandbox"), "{method} {target}");
    }
    assert_eq!(methods(send("PUT", "/v1/count/3", &[]).await.header("allow")), ["GET", "HEAD"]);
}
