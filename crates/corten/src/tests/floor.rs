//! One handler with no router ([`crate::service`]) on a [`crate::Server`], and the floor around it
//! ([`crate::stage::Floor`]), over a socket: the floor's answers are an `unstaged` route's.

use super::h1::dateless;
use super::server::read_answer;
use super::*;
use crate::http::Request;
use crate::security::Policy;
use crate::stage::Floor;
use crate::Server;
use std::convert::Infallible;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// `$service` on a server of its own: where. A macro, since a server's future is known to be `Send`
/// for a service it can name, and not for any [`crate::Serve`].
macro_rules! serving {
    ($service:expr) => {{
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(Server::default().serve_on(vec![listener], $service, std::future::pending()));
        addr
    }};
}

/// The whole answer to `head`, sent on a connection of its own that closes after it, without its
/// `Date`.
async fn answer(addr: std::net::SocketAddr, head: &str) -> String {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(format!("{head}\r\nconnection: close\r\n\r\n").as_bytes()).await.unwrap();
    let mut all = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), stream.read_to_end(&mut all)).await.expect("it answers").unwrap();
    dateless(std::str::from_utf8(&all).unwrap())
}

/// An answer's status line, its fields in no order (a router's own lane writes `Connection` before
/// `Content-Length`) and its body.
fn lines(answer: &str) -> (&str, Vec<&str>, &str) {
    let (head, body) = answer.split_once("\r\n\r\n").expect("a head");
    let mut fields: Vec<&str> = head.split("\r\n").collect();
    let status = fields.remove(0);
    fields.sort_unstable();
    (status, fields, body)
}

fn is(answer: &str, status: u16) -> bool {
    answer.starts_with(&format!("HTTP/1.1 {status} "))
}

#[tokio::test]
async fn a_handler_is_served_with_nothing_added() {
    async fn text(_: Request) -> &'static str {
        "text"
    }
    async fn path(req: Request) -> String {
        req.uri().path().to_owned()
    }
    async fn fails(_: Request) -> Result<&'static str, (StatusCode, &'static str)> {
        Err((StatusCode::IM_A_TEAPOT, "short and stout"))
    }
    let get = "GET /here HTTP/1.1\r\nhost: anyone.example";

    for (addr, body) in [(serving!(crate::service(text)), "text"), (serving!(crate::service(path)), "/here")] {
        let answered = answer(addr, get).await;
        let mut lines: Vec<&str> = answered.lines().collect();
        lines.sort_unstable();
        let length = format!("content-length: {}", body.len());
        let mut own =
            ["HTTP/1.1 200 OK", "connection: close", &length, "content-type: text/plain; charset=utf-8", "date: -", "", body];
        own.sort_unstable();
        assert_eq!(lines, own, "a line the handler did not write");
    }
    let teapot = answer(serving!(crate::service(fails)), get).await;
    assert!(is(&teapot, 418) && teapot.ends_with("\r\n\r\nshort and stout"), "{teapot}");
}

struct SignedIn;

impl IntoResponse for SignedIn {
    fn into_response(self) -> Response {
        let head = [
            (http::header::SET_COOKIE, "session=1"),
            (http::header::CACHE_CONTROL, "public, max-age=60"),
            (http::HeaderName::from_static("cdn-cache-control"), "max-age=60"),
        ];
        (head, "signed in").into_response()
    }
}

impl crate::Answer for SignedIn {
    const FORMAT: crate::answer::Format = crate::answer::Format::Html;
    const KEEPS_STAGES: bool = false;
    type Inputs = crate::answer::AnyInputs;
    type Rows = crate::answer::NotAFeed;
    type Kind = AnyAnswer;
}

async fn plain() -> &'static str {
    "plain"
}

async fn signed_in() -> SignedIn {
    SignedIn
}

async fn never_kept() -> crate::NoStore<&'static str> {
    crate::NoStore("once")
}

async fn boom() -> &'static str {
    if true {
        panic!("what went wrong inside")
    } else {
        "never"
    }
}

#[crate::routes]
mod fixed {
    #[route("/plain", get = plain, unstaged)]
    pub struct Plain;

    #[route("/signed-in", get = signed_in, unstaged)]
    pub struct SignedInRoute;

    #[route("/never-kept", get = never_kept, unstaged)]
    pub struct NeverKept;

    #[route("/boom", get = boom, unstaged)]
    pub struct Boom;
}

/// The handlers of [`fixed`] as one, with no router.
async fn by_hand(req: Request) -> Response {
    match req.uri().path() {
        "/plain" => plain().await.into_response(),
        "/signed-in" => signed_in().await.into_response(),
        "/never-kept" => never_kept().await.into_response(),
        "/boom" => boom().await.into_response(),
        path => panic!("no test asks for {path}"),
    }
}

/// The floor is one thing, whether a router runs it or not.
#[tokio::test]
async fn the_floors_answers_are_an_unstaged_routes() {
    let policies: [fn() -> Policy; 2] = [|| Policy::new().host("shop.example"), || Policy::new().host("shop.example").hsts()];
    for policy in policies {
        let routed = serving!(crate::App::new(fixed::router()).policy(policy()));
        let floored = serving!(Floor::of(policy()).around(crate::service(by_hand)));
        for path in ["/plain", "/signed-in", "/never-kept", "/boom"] {
            for method in ["GET", "HEAD"] {
                for host in ["localhost", "shop.example", "evil.example"] {
                    let head = format!("{method} {path} HTTP/1.1\r\nhost: {host}");
                    let (routed, floored) = (answer(routed, &head).await, answer(floored, &head).await);
                    assert_eq!(lines(&routed), lines(&floored), "{head}");
                    assert!(
                        floored.contains("\r\nx-content-type-options: nosniff\r\n") || is(&floored, 400),
                        "{head}: {floored}"
                    );
                    if host == "evil.example" {
                        assert!(is(&floored, 421), "{head}: {floored}");
                    }
                }
            }
        }
    }
}

/// An answer any cache may keep, with a new submit key in it where `drawn`.
fn shared(drawn: bool) -> Response {
    let key = if drawn { crate::SubmitKey::field(KeyedWrite::FIELDS.submit).to_html() } else { "none".into() };
    let head = [
        (http::header::CACHE_CONTROL, "public, max-age=60"),
        (http::header::ETAG, "\"form\""),
        (http::HeaderName::from_static("cdn-cache-control"), "max-age=60"),
    ];
    (head, key).into_response()
}

async fn keyed() -> Response {
    shared(true)
}

async fn unkeyed() -> Response {
    shared(false)
}

#[crate::routes]
mod forms {
    #[route("/keyed", get = keyed, unstaged)]
    pub struct Keyed;

    #[route("/unkeyed", get = unkeyed, unstaged)]
    pub struct Unkeyed;
}

/// An answer a submit key was drawn for is its request's alone, as an `unstaged` route's is, wherever
/// the service drew it: in the call, before an await or after one.
#[tokio::test]
async fn the_floor_keeps_an_answer_with_a_submit_key_out_of_shared_caches() {
    async fn asked(req: Request) -> Response {
        let drawn = req.uri().path() == "/keyed";
        if req.uri().query() == Some("late") {
            tokio::task::yield_now().await;
        }
        let answer = shared(drawn);
        tokio::task::yield_now().await;
        answer
    }
    let policy = || Policy::new().hsts();
    let routed = serving!(crate::App::new(forms::router()).policy(policy()));
    let in_future = serving!(Floor::of(policy()).around(crate::service(asked)));
    let in_call = serving!(Floor::of(policy()).around(tower::service_fn(|req: Request| {
        std::future::ready(Ok::<Response, Infallible>(shared(req.uri().path() == "/keyed")))
    })));
    for path in ["/keyed", "/keyed?late", "/unkeyed", "/unkeyed?late"] {
        let head = format!("GET {path} HTTP/1.1\r\nhost: localhost");
        let route = answer(routed, &head).await;
        for floored in [answer(in_future, &head).await, answer(in_call, &head).await] {
            // The keys differ, by their value alone.
            let ((status, fields, body), (own_status, own_fields, own_body)) = (lines(&route), lines(&floored));
            assert_eq!((status, &fields), (own_status, &own_fields), "{path}");
            let drawn = path.starts_with("/keyed");
            assert_eq!(body != own_body, drawn, "{path}: a key for each: {own_body}");
            let caching: Vec<_> =
                own_fields.iter().filter(|line| line.contains("cache-control") || line.starts_with("etag")).collect();
            if drawn {
                assert_eq!(caching, [&"cache-control: private, no-cache"], "{path}");
            } else {
                assert_eq!(caching.len(), 3, "{path}: {caching:?}");
            }
        }
    }
}

#[tokio::test]
async fn the_floor_refuses_another_sites_write_before_the_service_is_called() {
    static RAN: AtomicUsize = AtomicUsize::new(0);
    async fn written(_: Request) -> &'static str {
        RAN.fetch_add(1, Ordering::SeqCst);
        "written"
    }
    let policy = || Policy::new().allow_origin("https://partner.example");
    let addr = serving!(Floor::of(policy()).around(crate::service(written)));
    let mut taken = 0;
    for method in ["POST", "PUT", "DELETE", "PURGE", "GET", "HEAD", "OPTIONS"] {
        for more in [
            ("origin", "https://evil.example"),
            ("origin", "null"),
            ("origin", "http://localhost"),
            ("origin", "https://partner.example"),
            ("sec-fetch-site", "cross-site"),
            ("sec-fetch-site", "same-origin"),
            ("x-client", "a program's"),
        ] {
            let answered = answer(addr, &format!("{method} / HTTP/1.1\r\nhost: localhost\r\n{}: {}", more.0, more.1)).await;
            let mut headers = HeaderMap::new();
            headers.insert(http::header::HOST, "localhost".parse().unwrap());
            headers.insert(more.0, more.1.parse().unwrap());
            let allowed = policy().same_origin(&method.parse().unwrap(), &"/".parse().unwrap(), &headers);
            taken += usize::from(allowed);
            assert!(is(&answered, if allowed { 200 } else { 403 }), "{method} {more:?}: {answered}");
            if !allowed {
                assert!(answered.contains("\r\ncache-control: private, no-cache\r\n"), "{answered}");
                assert!(answered.contains("\r\ncontent-security-policy: sandbox\r\n"), "{answered}");
                assert!(answered.ends_with("\r\n\r\nCross-site request refused."), "{answered}");
            }
        }
    }
    assert_eq!((taken, RAN.load(Ordering::SeqCst)), (4 * 4 + 3 * 7, 4 * 4 + 3 * 7));
}

/// A panic in the call itself, before the service has made its future, is the service's too.
#[tokio::test]
async fn the_floor_answers_a_panic_in_the_call_and_serves_on() {
    let addr = serving!(Floor::of(Policy::new()).around(tower::service_fn(|req: Request| {
        assert_ne!(req.uri().path(), "/boom", "what went wrong inside");
        std::future::ready(Ok::<Response, Infallible>(Response::new("ok".into())))
    })));
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    for (path, status) in [("/boom", "500"), ("/", "200")] {
        stream.write_all(format!("GET {path} HTTP/1.1\r\nhost: localhost\r\n\r\n").as_bytes()).await.unwrap();
        let (head, body) = tokio::time::timeout(Duration::from_secs(10), read_answer(&mut stream)).await.unwrap();
        assert!(head.starts_with(&format!("http/1.1 {status} ")) && !body.contains("inside"), "{head}{body}");
    }
}

#[tokio::test]
async fn the_floor_finds_the_client_by_its_policys_proxies() {
    for (policy, forwarded, client) in [
        (Policy::new(), "203.0.113.9", "127.0.0.1"),
        (Policy::new().proxy("10.0.0.0/8"), "203.0.113.9", "127.0.0.1"),
        (Policy::new().proxy("127.0.0.1"), "198.51.100.7, 203.0.113.9", "203.0.113.9"),
    ] {
        let floor = Floor::of(policy);
        let asked = floor.clone();
        let who = move |req: Request| {
            let floor = asked.clone();
            // Known in the future alone: lent during the call too, it cost each tower service 40 instructions.
            let early = floor.client_ip(&req);
            async move { format!("{early:?} {:?}", floor.client_ip(&req)) }
        };
        let addr = serving!(floor.around(crate::service(who)));
        let answered = answer(addr, &format!("GET / HTTP/1.1\r\nhost: localhost\r\nx-forwarded-for: {forwarded}")).await;
        assert!(answered.ends_with(&format!("\r\n\r\nNone Some({client})")), "{forwarded}: {answered}");
    }
    // Served by something that lends it no peer.
    assert_eq!(Floor::of(Policy::new()).client_ip(&Request::new(crate::http::Body::default())), None);
}

/// What a [`crate::Server`] refuses before any service, another library's server may not.
#[tokio::test]
async fn the_floor_refuses_what_http_does_not_allow_on_any_server() {
    use tower_service::Service;

    let mut service = Floor::of(Policy::new()).around(crate::service(|_: Request| async { "never" }));
    let two_hosts = Request::builder().uri("/").header("host", "localhost").header("host", "localhost");
    let refused = service.call(two_hosts.body(crate::http::Body::default()).unwrap()).await.unwrap();
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    assert_eq!(refused.headers()["cache-control"], "private, no-cache");
    assert_eq!(refused.headers()["x-content-type-options"], "nosniff");
}
