//! An API's routes served with no `App` ([`Router::of`]), over a socket through [`crate::Server`]:
//! what the floor and the stages do for them, and what an app has that they have not
//! (docs/router-layers.md, guarantee 10). What the readers' and answers' lists hold is in `words`,
//! and what the environment changes is in `tests/alone.rs`, in processes of its own.

use super::*;
use crate::security::Policy;
use crate::upgrade::{Stream, Switch, SwitchOr, Upgrade};
use crate::{Alone, ClientIp, ConnectionInfo, Server};
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[crate::routes(api = Lone, standalone)]
mod lone {
    #[route("/v1")]
    pub struct Lone;

    #[route("/v1/text", get = lone_text, post = lone_echo)]
    pub struct Text;

    #[route("/v1/cookie", get = lone_cookie)]
    pub struct Cookie;

    #[route("/v1/boom", get = lone_boom)]
    pub struct Boom;

    #[route("/v1/gone", get = lone_gone)]
    pub struct Gone;

    #[route("/v1/slow", get = lone_slow)]
    pub struct Slow;

    #[route("/v1/address", get = lone_address)]
    pub struct Address;

    #[route("/v1/certificate", get = lone_certificate)]
    pub struct Certificate;

    #[route("/v1/fixed", get = lone_text, unstaged)]
    pub struct Fixed;

    #[route("/v1/public", get = lone_public, post = lone_text)]
    pub struct Public;
}

static PUBLIC_RAN: AtomicUsize = AtomicUsize::new(0);

async fn lone_public() -> crate::Public<String> {
    PUBLIC_RAN.fetch_add(1, Ordering::SeqCst);
    crate::Public::new(Duration::from_secs(60), "a price list ".repeat(100))
}

async fn lone_text() -> &'static str {
    "ok"
}

async fn lone_echo(body: String) -> String {
    body
}

/// An answer of the API's own that sets a cookie and says any cache may keep it, which none may.
struct SignedIn;

impl IntoResponse for SignedIn {
    fn into_response(self) -> Response {
        let head = [(http::header::SET_COOKIE, "session=1"), (http::header::CACHE_CONTROL, "public, max-age=60")];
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

async fn lone_cookie() -> SignedIn {
    SignedIn
}

async fn lone_boom() -> &'static str {
    if true {
        panic!("what went wrong inside")
    } else {
        "never"
    }
}

async fn lone_gone() -> crate::Result<&'static str> {
    Err(crate::Error::not_found())
}

async fn lone_slow() -> &'static str {
    std::future::pending().await
}

async fn lone_address(ClientIp(address): ClientIp) -> String {
    address.to_string()
}

async fn lone_certificate(ConnectionInfo(certificate): ConnectionInfo<u64>) -> String {
    certificate.to_string()
}

/// A served router: where, and how to stop it.
struct Serving {
    addr: std::net::SocketAddr,
    stop: tokio::sync::oneshot::Sender<()>,
    server: tokio::task::JoinHandle<std::io::Result<()>>,
}

async fn serving(alone: Alone) -> Serving {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    // A test that lets go of `stop` has not asked for one.
    let stopped = async move {
        if stopped.await.is_err() {
            std::future::pending().await
        }
    };
    let server = tokio::spawn(Server::default().serve_on(vec![listener], alone, stopped));
    Serving { addr, stop, server }
}

/// The whole answer to `head`, sent on a connection of its own that closes after it.
async fn answer(addr: std::net::SocketAddr, head: &str, body: &str) -> String {
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(format!("{head}\r\nconnection: close\r\n\r\n{body}").as_bytes()).await.unwrap();
    let mut all = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), stream.read_to_end(&mut all)).await.expect("it answers").unwrap();
    String::from_utf8(all).unwrap()
}

async fn get_of(addr: std::net::SocketAddr, path: &str, more: &str) -> String {
    answer(addr, &format!("GET {path} HTTP/1.1\r\nhost: localhost{more}"), "").await
}

/// The value of `name`'s one line.
fn line<'a>(answer: &'a str, name: &str) -> Option<&'a str> {
    let head = answer.split("\r\n\r\n").next().unwrap();
    head.lines().find_map(|line| line.split_once(": ").filter(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, value)| value))
}

fn is(answer: &str, status: u16) -> bool {
    answer.starts_with(&format!("HTTP/1.1 {status} "))
}

/// The API's JSON for a failure, with nothing beside it.
fn is_problem(answer: &str, status: u16) -> bool {
    let reason = StatusCode::from_u16(status).unwrap();
    let want = format!(r#"{{"title":"{}","status":{status}"#, reason.canonical_reason().unwrap());
    is(answer, status)
        && line(answer, "content-type") == Some("application/problem+json")
        && answer.split("\r\n\r\n").nth(1).unwrap().starts_with(&want)
}

#[tokio::test]
async fn a_router_alone_answers_to_the_hosts_its_policy_names_and_no_other() {
    let Serving { addr, .. } = serving(Router::of(Policy::new().host("prices.example")).api(lone::api)).await;
    for host in ["prices.example", "PRICES.example:8080", "localhost", "127.0.0.1"] {
        let answered = answer(addr, &format!("GET /v1/text HTTP/1.1\r\nhost: {host}"), "").await;
        assert!(is(&answered, 200) && answered.ends_with("\r\n\r\nok"), "{host}: {answered}");
    }
    // The staged route, the one outside the stages and a path no route has.
    for path in ["/v1/text", "/v1/fixed", "/v1/none", "/none"] {
        let other = answer(addr, &format!("GET {path} HTTP/1.1\r\nhost: rebound.example"), "").await;
        assert!(is(&other, 421), "{path}: {other}");
        let none = answer(addr, &format!("GET {path} HTTP/1.1\r\nx: y"), "").await;
        assert!(is(&none, 400), "{path}: {none}");
        let two = answer(addr, &format!("GET {path} HTTP/1.1\r\nhost: localhost\r\nhost: prices.example"), "").await;
        assert!(is(&two, 400), "{path}: {two}");
    }
}

/// A policy that names no host answers to this machine's names alone.
#[tokio::test]
async fn a_router_alone_with_a_policy_that_names_no_host_fails_closed() {
    let Serving { addr, .. } = serving(Router::of(Policy::new()).api(lone::api)).await;
    assert!(is(&get_of(addr, "/v1/text", "").await, 200));
    let named = answer(addr, "GET /v1/text HTTP/1.1\r\nhost: prices.example", "").await;
    assert!(is(&named, 421), "{named}");
}

#[tokio::test]
async fn a_router_alone_refuses_another_sites_write_and_takes_its_own() {
    static RAN: AtomicUsize = AtomicUsize::new(0);

    #[crate::routes(api = Written, standalone)]
    mod written {
        #[route("/v1")]
        pub struct Written;

        #[route("/v1/write", any = lone_written)]
        pub struct Write;
    }

    async fn lone_written() -> &'static str {
        RAN.fetch_add(1, Ordering::SeqCst);
        "written"
    }

    let api = |api| written::api(api).allow_origin("https://partner.example");
    let Serving { addr, .. } = serving(Router::of(Policy::new()).api(api)).await;
    let write =
        |method: &str, more: &str| format!("{method} /v1/write HTTP/1.1\r\nhost: localhost\r\ncontent-length: 0\r\n{more}");
    for method in ["POST", "PUT", "PATCH", "DELETE", "TRACE", "PURGE"] {
        for more in [
            "origin: https://evil.example",
            "origin: null",
            "sec-fetch-site: cross-site",
            "origin: https://partner.example\r\ncookie: session=1",
        ] {
            let refused = answer(addr, &write(method, more), "").await;
            // A method no route names is refused as such where the router answers it first.
            assert!(is_problem(&refused, 403), "{method} {more}: {refused}");
        }
    }
    assert_eq!(RAN.load(Ordering::SeqCst), 0, "no handler ran for another site's write");
    for (more, allowed) in [
        ("origin: http://localhost", None),
        ("sec-fetch-site: same-origin", None),
        ("x-client: a program's", None),
        ("origin: https://partner.example", Some("https://partner.example")),
    ] {
        let taken = answer(addr, &write("POST", more), "").await;
        assert!(is(&taken, 200) && taken.ends_with("written"), "{more}: {taken}");
        assert_eq!(line(&taken, "access-control-allow-origin"), allowed, "{more}");
    }
    assert_eq!(RAN.load(Ordering::SeqCst), 4);
}

#[tokio::test]
async fn a_router_alone_holds_a_body_to_its_limit() {
    let post = |length: usize| format!("POST /v1/text HTTP/1.1\r\nhost: localhost\r\ncontent-length: {length}");
    // Its own, over the default; the API's own, over that.
    let small = Router::of(Policy::new()).body_limit(4);
    let own = Router::of(Policy::new()).body_limit(4).api(|api| lone::api(api).body_limit(5));
    for (alone, limit) in [(small.api(lone::api), 4), (own, 5), (Router::of(Policy::new()).api(lone::api), 2 << 20)] {
        let Serving { addr, .. } = serving(alone).await;
        let whole = "x".repeat(limit);
        let taken = answer(addr, &post(limit), &whole).await;
        assert!(is(&taken, 200) && taken.ends_with(&format!("\r\n\r\n{whole}")), "{limit}");
        let over = answer(addr, &post(limit + 1), &format!("{whole}x")).await;
        assert!(is_problem(&over, 413), "{limit}: {over}");
        // And one that does not say how long it is, by what arrives.
        let head = "POST /v1/text HTTP/1.1\r\nhost: localhost\r\ntransfer-encoding: chunked";
        let over = answer(addr, head, &format!("{:x}\r\n{whole}x\r\n0\r\n\r\n", limit + 1)).await;
        assert!(is_problem(&over, 413), "{limit}: {over}");
    }
}

#[tokio::test]
async fn a_router_alone_ends_a_handler_at_its_deadline() {
    let short = Duration::from_millis(50);
    let its_own = Router::of(Policy::new()).deadline(short).api(lone::api);
    let the_apis = Router::of(Policy::new()).api(|api| lone::api(api).deadline(short));
    for alone in [its_own, the_apis] {
        let Serving { addr, .. } = serving(alone).await;
        let late = get_of(addr, "/v1/slow", "").await;
        assert!(is_problem(&late, 503), "{late}");
    }
}

/// No API served alone runs without a deadline it did not ask to remove: an app's 30 seconds.
#[tokio::test(start_paused = true)]
async fn a_router_alone_has_an_apps_deadline_unless_it_says_otherwise() {
    let get = || Request::builder().uri("/v1/slow").body(Body::empty()).unwrap();
    let begun = tokio::time::Instant::now();
    let late = Router::of(Policy::new()).api(lone::api).router().oneshot(get());
    let late = tokio::time::timeout(Duration::from_secs(3600), late).await.expect("it has a deadline").unwrap();
    assert_eq!(late.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(begun.elapsed().as_secs(), 30);
    let none = Router::of(Policy::new()).deadline(None).api(lone::api).router().oneshot(get());
    assert!(tokio::time::timeout(Duration::from_secs(3600), none).await.is_err(), "removed when it says so");
}

#[tokio::test]
async fn a_router_alone_answers_a_panic_and_serves_on() {
    let Serving { addr, .. } = serving(Router::of(Policy::new()).api(lone::api)).await;
    let failed = get_of(addr, "/v1/boom", "").await;
    assert!(is_problem(&failed, 500) && !failed.contains("went wrong"), "{failed}");
    assert!(is(&get_of(addr, "/v1/text", "").await, 200));
}

#[tokio::test]
async fn a_router_alone_keeps_an_answer_that_sets_a_cookie_out_of_shared_caches() {
    let Serving { addr, .. } = serving(Router::of(Policy::new()).api(lone::api)).await;
    let answered = get_of(addr, "/v1/cookie", "").await;
    assert_eq!(line(&answered, "set-cookie"), Some("session=1"), "{answered}");
    let caching = line(&answered, "cache-control").unwrap();
    assert!(caching.contains("private") && !caching.contains("public"), "{answered}");
}

#[tokio::test]
async fn a_router_alone_says_hsts_on_every_answer_when_its_policy_does() {
    let policy = [(Policy::new(), None), (Policy::new().hsts(), Some("max-age=31536000; includeSubDomains"))];
    for (policy, wanted) in policy {
        let Serving { addr, .. } = serving(Router::of(policy).deadline(Duration::from_millis(50)).api(lone::api)).await;
        for path in ["/v1/text", "/v1/fixed", "/v1/gone", "/v1/boom", "/v1/slow", "/v1/none", "/none"] {
            let answered = get_of(addr, path, "").await;
            assert_eq!(line(&answered, "strict-transport-security"), wanted, "{path}: {answered}");
            assert_eq!(line(&answered, "x-content-type-options"), Some("nosniff"), "{path}: {answered}");
        }
        let other = answer(addr, "GET /v1/text HTTP/1.1\r\nhost: rebound.example", "").await;
        assert_eq!(line(&other, "strict-transport-security"), wanted, "{other}");
        let cross =
            answer(addr, "POST /v1/text HTTP/1.1\r\nhost: localhost\r\norigin: https://evil.example\r\ncontent-length: 0", "");
        let cross = cross.await;
        assert_eq!((is(&cross, 403), line(&cross, "strict-transport-security")), (true, wanted), "{cross}");
    }
}

/// `ClientIp` is the peer the server lends each request, and what a proxy the policy names says of
/// it: from no other peer is the header read, and what the client wrote in it is not believed.
#[tokio::test]
async fn a_router_alone_finds_the_client_by_its_policys_proxies() {
    let addresses: [(Policy, &str, &str); 6] = [
        (Policy::new(), "", "127.0.0.1"),
        (Policy::new(), "\r\nx-forwarded-for: 203.0.113.9", "127.0.0.1"),
        (Policy::new().proxy("10.0.0.0/8"), "\r\nx-forwarded-for: 203.0.113.9", "127.0.0.1"),
        (Policy::new().proxy("127.0.0.1"), "\r\nx-forwarded-for: 203.0.113.9", "203.0.113.9"),
        (Policy::new().proxy("127.0.0.1"), "\r\nx-forwarded-for: 198.51.100.7, 203.0.113.9", "203.0.113.9"),
        (
            Policy::new().proxy("127.0.0.1").proxy("10.0.0.0/8"),
            "\r\nx-forwarded-for: 198.51.100.7, 203.0.113.9, 10.1.2.3",
            "203.0.113.9",
        ),
    ];
    for (policy, more, client) in addresses {
        let Serving { addr, .. } = serving(Router::of(policy).api(lone::api)).await;
        let answered = get_of(addr, "/v1/address", more).await;
        assert!(is(&answered, 200) && answered.ends_with(&format!("\r\n\r\n{client}")), "{more:?} {client}: {answered}");
    }
}

/// `ConnectionInfo` is the value the server's handshake gave the connection, each request's its
/// own connection's, and nothing a request says is one.
#[tokio::test]
async fn a_router_alone_reads_the_value_its_connection_was_given() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let given = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(7));
    let wrap = move |io: tokio::net::TcpStream| {
        let certificate = given.fetch_add(1, Ordering::SeqCst);
        async move { Ok::<_, std::io::Error>((io, certificate)) }
    };
    let alone = Router::of(Policy::new()).api(lone::api);
    tokio::spawn(Server::default().serve_wrapped_with(vec![listener], wrap, alone, std::future::pending()));
    for certificate in ["7", "8"] {
        let answered = get_of(addr, "/v1/certificate", "\r\nx-certificate: 99").await;
        assert!(is(&answered, 200) && answered.ends_with(&format!("\r\n\r\n{certificate}")), "{answered}");
    }
    // A server that gives none.
    let Serving { addr, .. } = serving(Router::of(Policy::new()).api(lone::api)).await;
    let none = get_of(addr, "/v1/certificate", "").await;
    assert!(is_problem(&none, 500), "{none}");
}

/// A router taken out and driven by something that lends it no peer: the reader answers `500`,
/// and says what was missing in the log and not to the client (guarantee 3).
#[tokio::test]
async fn a_router_alone_driven_without_its_context_answers_500() {
    #[cfg(feature = "log")]
    let lines = Lines(Default::default());
    #[cfg(feature = "log")]
    let _log = log_to(&lines);
    let router = Router::of(Policy::new()).api(lone::api).router();
    for (path, missing) in [("/v1/address", "corten::ClientIp"), ("/v1/certificate", "corten::ConnectionInfo")] {
        let request = Request::builder().uri(path).body(Body::empty()).unwrap();
        let (parts, body) = router.clone().oneshot(request).await.unwrap().into_parts();
        let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
        assert_eq!((parts.status.as_u16(), body.as_str()), (500, r#"{"title":"Internal Server Error","status":500}"#), "{path}");
        #[cfg(feature = "log")]
        {
            let logged = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
            assert!(logged.contains(missing), "{path}: {logged}");
        }
        #[cfg(not(feature = "log"))]
        let _ = missing;
    }
}

/// None of an app's own paths, and an unknown URL answered as an API answers it wherever it is.
#[tokio::test]
async fn a_router_alone_has_none_of_an_apps_own_paths() {
    let Serving { addr, .. } = serving(Router::of(Policy::new()).api(lone::api)).await;
    let runtime = crate::runtime_url();
    for path in [
        "/",
        "/health",
        "/health/live",
        "/health/ready",
        "/corten",
        "/corten/",
        "/corten/dev",
        runtime,
        "/favicon.ico",
        "/v1/none",
    ] {
        for accept in ["", "\r\naccept: text/html", "\r\ncorten: nav"] {
            let none = get_of(addr, path, accept).await;
            assert!(is_problem(&none, 404), "{path}{accept}: {none}");
            // A refusal is an API's there too, whoever asks: a router alone has no page to draw.
            let write =
                format!("POST {path} HTTP/1.1\r\nhost: localhost\r\nsec-fetch-site: cross-site{accept}\r\ncontent-length: 0");
            let refused = answer(addr, &write, "").await;
            assert!(is_problem(&refused, 403), "{path}{accept}: {refused}");
        }
    }
    let unknown = answer(addr, "PURGE /none HTTP/1.1\r\nhost: localhost\r\ncontent-length: 0", "").await;
    assert!(is_problem(&unknown, 404), "{unknown}");
    // No page anywhere: `OPTIONS *` has no body, and a tunnel is refused.
    let star = answer(addr, "OPTIONS * HTTP/1.1\r\nhost: localhost", "").await;
    assert!(is(&star, 204), "{star}");
    let tunnel = answer(addr, "CONNECT localhost:80 HTTP/1.1\r\nhost: localhost:80", "").await;
    assert!(!is(&tunnel, 200) && !tunnel.contains("<html"), "{tunnel}");
    // One with no API answers nothing, and still answers.
    let Serving { addr, .. } = serving(Router::of(Policy::new())).await;
    assert!(is_problem(&get_of(addr, "/", "").await, 404));
}

/// Corten's paths are the API's to use: a health check is a route of its own.
#[tokio::test]
async fn a_router_alone_may_have_its_own_health_check() {
    #[crate::routes(api = Whole, standalone)]
    mod whole {
        #[route("/")]
        pub struct Whole;

        #[route("/health/live", get = lone_text)]
        pub struct Live;
    }
    let Serving { addr, .. } = serving(Router::of(Policy::new()).api(whole::api)).await;
    assert!(get_of(addr, "/health/live", "").await.ends_with("\r\n\r\nok"));
    assert!(is_problem(&get_of(addr, "/health/ready", "").await, 404));
}

/// Two APIs in one router, one inside the other, each with its settings.
#[tokio::test]
async fn a_router_alone_nests_its_apis_as_an_app_does() {
    #[crate::routes(api = Inner, standalone)]
    mod inner {
        #[route("/v1/inner")]
        pub struct Inner;

        #[route("/v1/inner/slow", get = lone_slow)]
        pub struct Slow;
    }
    let alone = Router::of(Policy::new()).api(inner::api).api(|api| lone::api(api).deadline(Duration::from_millis(50)));
    let Serving { addr, .. } = serving(alone).await;
    assert!(is_problem(&get_of(addr, "/v1/inner/slow", "").await, 503), "it takes the outer API's deadline");
    assert!(is_problem(&get_of(addr, "/v1/inner/none", "").await, 404));
    assert!(is(&get_of(addr, "/v1/text", "").await, 200));
}

/// A stop lets a request in progress have its answer, takes no more, and ends the server.
#[tokio::test]
async fn a_router_alone_stops_gracefully() {
    static HELD: tokio::sync::Notify = tokio::sync::Notify::const_new();
    static BEGUN: tokio::sync::Notify = tokio::sync::Notify::const_new();

    #[crate::routes(api = Held, standalone)]
    mod held {
        #[route("/v1")]
        pub struct Held;

        #[route("/v1/held", get = lone_held)]
        pub struct Wait;
    }

    async fn lone_held(signal: crate::Signal) -> String {
        BEGUN.notify_one();
        HELD.notified().await;
        format!("done, aborted: {}", signal.is_aborted())
    }

    let Serving { addr, stop, server } = serving(Router::of(Policy::new()).api(held::api)).await;
    let asked = tokio::spawn(async move { get_of(addr, "/v1/held", "").await });
    BEGUN.notified().await;
    stop.send(()).unwrap();
    // The listener closes first; the request is still in progress.
    tokio::time::timeout(Duration::from_secs(5), async {
        while tokio::net::TcpStream::connect(addr).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("it takes no more connections");
    assert!(!server.is_finished(), "it waits for the request in progress");
    HELD.notify_one();
    let answered = asked.await.unwrap();
    assert!(is(&answered, 200) && answered.ends_with("done, aborted: false"), "{answered}");
    tokio::time::timeout(Duration::from_secs(5), server).await.expect("the server ends").unwrap().unwrap();
}

/// An API whose first middleware runs in its stages' own future (`Steps::around`), with no app
/// around it: the deadline, the panic catch and the API's JSON hold what the middleware does.
#[tokio::test]
async fn a_router_alone_runs_its_apis_middleware_inside_its_stages() {
    #[derive(Clone, Copy)]
    struct Step;

    impl crate::Middleware for Step {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> Response {
            match req.headers().get("x-step").map(|step| step.as_bytes()) {
                Some(b"wait") => std::future::pending().await,
                Some(b"panic") => panic!("what went wrong inside"),
                Some(b"refuse") => StatusCode::TOO_MANY_REQUESTS.into_response(),
                _ => next.run(req).await,
            }
        }
    }

    let alone = Router::of(Policy::new()).deadline(Duration::from_millis(50)).api(|api| lone::api(api.middleware(Step)));
    let Serving { addr, .. } = serving(alone).await;
    assert!(get_of(addr, "/v1/text", "").await.ends_with("\r\n\r\nok"));
    for (step, status) in [("wait", 503), ("panic", 500), ("refuse", 429)] {
        let answered = get_of(addr, "/v1/text", &format!("\r\nx-step: {step}")).await;
        assert!(is_problem(&answered, status), "{step}: {answered}");
        // Refused before the middleware, which is the API's alone.
        let other = answer(addr, &format!("GET /v1/text HTTP/1.1\r\nhost: rebound.example\r\nx-step: {step}"), "").await;
        assert!(is(&other, 421), "{step}: {other}");
        assert!(is(&get_of(addr, "/v1/fixed", &format!("\r\nx-step: {step}")).await, 200), "an unstaged route meets none");
    }
    assert!(is_problem(&get_of(addr, "/none", "\r\nx-step: refuse").await, 404), "nor does a path outside the API");
}

/// A tower layer is around the checks, as an app's is, and the server still knows each request's
/// deadline: one in progress at the stop has it, and not the server's grace alone.
#[tokio::test]
async fn a_router_alone_in_a_tower_layer_keeps_its_checks_and_its_drain() {
    static BEGUN: tokio::sync::Notify = tokio::sync::Notify::const_new();
    static HELD: tokio::sync::Notify = tokio::sync::Notify::const_new();

    #[crate::routes(api = Layered, standalone)]
    mod layered {
        #[route("/v1")]
        pub struct Layered;

        #[route("/v1/held", get = lone_layered, post = lone_text)]
        pub struct Wait;
    }

    async fn lone_layered() -> &'static str {
        BEGUN.notify_one();
        HELD.notified().await;
        "done"
    }

    let marks = tower::util::MapResponseLayer::new(|mut answer: Response| {
        answer.headers_mut().insert("x-layer", HeaderValue::from_static("1"));
        answer
    });
    let alone = Router::of(Policy::new()).api(layered::api).layer(marks);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = Server::default().shutdown_grace(Duration::from_millis(50));
    let server = tokio::spawn(server.serve_on(vec![listener], alone, async move { stopped.await.unwrap() }));

    let host = answer(addr, "GET /v1/held HTTP/1.1\r\nhost: rebound.example", "").await;
    let post = "POST /v1/held HTTP/1.1\r\nhost: localhost\r\ncontent-length: 0\r\norigin:";
    let cross = answer(addr, &format!("{post} https://evil.example"), "").await;
    let own = answer(addr, &format!("{post} http://localhost"), "").await;
    assert!(is(&host, 421) && is_problem(&cross, 403) && is(&own, 200), "{host}\n{cross}\n{own}");
    for answered in [&host, &cross, &own] {
        assert_eq!(line(answered, "x-layer"), Some("1"), "{answered}");
    }

    let asked = tokio::spawn(async move { get_of(addr, "/v1/held", "").await });
    BEGUN.notified().await;
    stop.send(()).unwrap();
    // Well past the server's grace, and within the request's 30 seconds.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!server.is_finished(), "it waits for the request in progress");
    HELD.notify_one();
    let answered = asked.await.unwrap();
    assert!(is(&answered, 200) && answered.ends_with("\r\n\r\ndone"), "{answered}");
    tokio::time::timeout(Duration::from_secs(5), server).await.expect("the server ends").unwrap().unwrap();
}

/// A `Public` answer is kept and given again in the handler's place, as in an app, until a write to
/// its path.
#[tokio::test]
async fn a_router_alone_keeps_a_public_answer() {
    let Serving { addr, .. } = serving(Router::of(Policy::new()).api(lone::api)).await;
    let first = get_of(addr, "/v1/public", "").await;
    assert_eq!((is(&first, 200), line(&first, "age")), (true, None), "{first}");
    let again = get_of(addr, "/v1/public", "").await;
    assert!(is(&again, 200) && line(&again, "age").is_some(), "{again}");
    assert_eq!(first.split("\r\n\r\n").nth(1), again.split("\r\n\r\n").nth(1));
    assert_eq!(PUBLIC_RAN.load(Ordering::SeqCst), 1, "the handler ran once");
    let write = "POST /v1/public HTTP/1.1\r\nhost: localhost\r\ncontent-length: 0";
    assert!(is(&answer(addr, write, "").await, 200));
    get_of(addr, "/v1/public", "").await;
    assert_eq!(PUBLIC_RAN.load(Ordering::SeqCst), 2, "a write dropped what was kept");
}

/// A list kept from a route of one API, and a write of another that changes it and may name it.
#[derive(Clone, crate::FromRef)]
struct Listing {
    ran: Arc<AtomicUsize>,
    kept: crate::KeptAnswers,
}

#[crate::routes(api = Listed, standalone, state = Listing)]
mod listed {
    #[route("/v2")]
    pub struct Listed;

    #[route("/v2/list", get = lone_list)]
    pub struct List;

    #[route("/v2/elsewhere", post = lone_changed)]
    pub struct Elsewhere;
}

async fn lone_list(crate::extract::State(ran): crate::extract::State<Arc<AtomicUsize>>) -> crate::Public<String> {
    ran.fetch_add(1, Ordering::SeqCst);
    crate::Public::new(Duration::from_secs(60), "a price list ".repeat(100))
}

async fn lone_changed(crate::extract::State(kept): crate::extract::State<crate::KeptAnswers>) -> &'static str {
    kept.changed(&listed::List);
    "ok"
}

/// How many times the list's handler ran for two loads, and for a third after a write to another
/// path that names the list and a change named from outside any request.
async fn listed_ran(set: impl FnOnce(Alone) -> Alone) -> [usize; 3] {
    let ran = Arc::new(AtomicUsize::new(0));
    let mut handle = None;
    let alone = Alone::with_kept_invalidation(|kept| {
        handle = Some(kept.clone());
        set(Router::of(Policy::new())).api(|api| listed::api(api, Listing { ran: ran.clone(), kept }))
    });
    let Serving { addr, stop: _stop, .. } = serving(alone).await;
    let load = async || {
        let answer = get_of(addr, "/v2/list", "").await;
        assert!(is(&answer, 200), "{answer}");
        ran.load(Ordering::SeqCst)
    };
    load().await;
    let twice = load().await;
    let write = "POST /v2/elsewhere HTTP/1.1\r\nhost: localhost\r\ncontent-length: 0";
    assert!(is(&answer(addr, write, "").await, 200));
    let written = load().await;
    handle.unwrap().changed(&listed::List);
    [twice, written, load().await]
}

/// What it keeps can be named as changed from a write to another path and from outside any request,
/// as an app's can.
#[tokio::test]
async fn a_router_alone_drops_what_the_program_says_has_changed() {
    assert_eq!(listed_ran(|alone| alone).await, [1, 2, 3]);
}

/// A bound of 0 keeps nothing, and one an answer does not fit does not keep it, as in an app.
#[tokio::test]
async fn a_router_alone_keeps_as_much_as_it_is_told() {
    assert_eq!(listed_ran(|alone| alone.kept_answers(0)).await, [2, 3, 4]);
    assert_eq!(listed_ran(|alone| alone.kept_answers(4 << 10)).await, [2, 3, 4]);
    assert_eq!(listed_ran(|alone| alone.kept_answers(1 << 20)).await, [1, 2, 3]);
}

/// What a client asks to switch to a WebSocket with. Its `close` ends a connection that is refused and
/// does not stop a switch.
const WEBSOCKET: &str = "connection: upgrade, close\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n";

/// All a connection sends for a `GET` of `path` but its `Date`: a refusal, or the `101` and what the
/// switched work writes once the client has sent `hello` and closed its side.
async fn exchange(addr: std::net::SocketAddr, host: &str, path: &str, fields: &str) -> String {
    let all = tokio::time::timeout(Duration::from_secs(10), async {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(format!("GET {path} HTTP/1.1\r\nhost: {host}\r\n{fields}\r\n").as_bytes()).await.unwrap();
        let mut all = Vec::new();
        while !all.ends_with(b"\r\n\r\n") {
            all.push(stream.read_u8().await.unwrap());
        }
        if all.starts_with(b"HTTP/1.1 101 ") {
            stream.write_all(b"hello").await.unwrap();
            stream.shutdown().await.unwrap();
        }
        stream.read_to_end(&mut all).await.unwrap();
        all
    });
    let all = String::from_utf8(all.await.expect("it answers and closes")).unwrap();
    all.split_inclusive("\r\n").filter(|line| !line.to_ascii_lowercase().starts_with("date: ")).collect()
}

/// A `standalone` module's routes switch protocols alike served alone, by the router taken out of
/// that, by that router inside a tower service, and in an app: the same bytes for each switch and for
/// each refusal, another site's page's among them, whose work never starts.
#[tokio::test]
async fn a_router_alone_switches_protocols_as_an_app_does() {
    static STARTED: AtomicUsize = AtomicUsize::new(0);

    #[crate::routes(api = Switched, standalone)]
    mod switched {
        #[route("/v1")]
        pub struct Switched;

        #[route("/v1/socket", get = lone_socket)]
        pub struct Socket;

        #[route("/v1/either", get = lone_either)]
        pub struct Either;

        #[route("/v1/own", get = lone_own_protocol)]
        pub struct Own;

        #[route("/v1/strict", get = lone_socket, without(allowed_origins))]
        pub struct Strict;
    }

    async fn echo(mut stream: Stream, _: crate::Signal) {
        STARTED.fetch_add(1, Ordering::SeqCst);
        let mut sent = Vec::new();
        stream.read_to_end(&mut sent).await.unwrap();
        stream.write_all(&sent).await.unwrap();
        stream.shutdown().await.unwrap();
    }

    async fn lone_socket(upgrade: Upgrade) -> crate::Result<Switch> {
        upgrade.websocket(echo)
    }

    async fn lone_either(upgrade: Option<Upgrade>) -> crate::Result<SwitchOr<&'static str>> {
        match upgrade {
            Some(upgrade) => Ok(upgrade.websocket(echo)?.into()),
            None => Ok(SwitchOr::Answer("no socket")),
        }
    }

    async fn lone_own_protocol(upgrade: Upgrade) -> Switch {
        upgrade.switch(HeaderMap::new(), echo)
    }

    macro_rules! served {
        ($what:expr) => {{
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            tokio::spawn(Server::default().serve_on(vec![listener], $what, std::future::pending()));
            addr
        }};
    }
    let policy = || Policy::new().host("prices.example").allow_origin("https://sister.example");
    let alone = || Router::of(policy()).api(|api| switched::api(api).allow_origin("https://partner.example"));
    let app = App::new(Routes::new()).policy(policy()).api(|api| switched::api(api).allow_origin("https://partner.example"));
    let service = tower::ServiceExt::map_err(alone().router(), std::convert::Infallible::from);
    let (alone, router, service, app) = (served!(alone()), served!(alone().router()), served!(service), served!(app));

    let with = |more: &str| format!("{WEBSOCKET}{more}\r\n");
    let plain = "connection: close\r\n".to_string();
    let own = "connection: upgrade, close\r\nupgrade: prices/1\r\n".to_string();
    let mut switches = 0;
    for (path, host, fields, status) in [
        ("/v1/socket", "prices.example", WEBSOCKET.to_string(), 101),
        ("/v1/socket", "prices.example", with("origin: https://prices.example"), 101),
        ("/v1/socket", "prices.example", with("sec-fetch-site: same-origin"), 101),
        ("/v1/socket", "prices.example", with("origin: https://partner.example"), 101),
        // The policy's site is trusted with the visitor's cookies, the API's without them, and a route
        // may go without the API's.
        ("/v1/socket", "prices.example", with("origin: https://sister.example\r\ncookie: session=1"), 101),
        ("/v1/strict", "prices.example", with("origin: https://sister.example"), 101),
        ("/v1/strict", "prices.example", with("origin: https://partner.example"), 403),
        ("/v1/either", "prices.example", WEBSOCKET.to_string(), 101),
        ("/v1/own", "prices.example", own.clone(), 101),
        // Another site's page, and the partner's with the visitor's cookies.
        ("/v1/socket", "prices.example", with("origin: https://evil.example"), 403),
        ("/v1/socket", "prices.example", with("origin: null"), 403),
        ("/v1/socket", "prices.example", with("sec-fetch-site: cross-site"), 403),
        ("/v1/socket", "prices.example", with("origin: https://partner.example\r\ncookie: session=1"), 403),
        ("/v1/either", "prices.example", with("origin: https://evil.example"), 403),
        ("/v1/own", "prices.example", format!("{own}origin: https://evil.example\r\n"), 403),
        // A name the policy does not list.
        ("/v1/socket", "rebound.example", WEBSOCKET.to_string(), 421),
        // No offer, and offers a WebSocket cannot take.
        ("/v1/socket", "prices.example", plain.clone(), 400),
        ("/v1/either", "prices.example", plain, 200),
        ("/v1/socket", "prices.example", own, 400),
        ("/v1/socket", "prices.example", WEBSOCKET.replace("version: 13", "version: 12"), 426),
        ("/v1/socket", "prices.example", WEBSOCKET.replace("dGhlIHNhbXBsZSBub25jZQ==", "short"), 400),
    ] {
        let answered = exchange(alone, host, path, &fields).await;
        assert!(is(&answered, status), "{path} {host} {fields}: {answered}");
        match status {
            101 => {
                assert!(answered.ends_with("\r\n\r\nhello"), "{path} {fields}: {answered}");
                switches += 4;
            }
            200 => assert!(answered.ends_with("\r\n\r\nno socket"), "{answered}"),
            421 => {}
            _ => assert!(is_problem(&answered, status), "{path} {fields}: {answered}"),
        }
        for (who, addr) in [("its router", router), ("a tower service", service), ("an app", app)] {
            assert_eq!(exchange(addr, host, path, &fields).await, answered, "{who}: {path} {host} {fields}");
        }
    }
    assert_eq!(STARTED.load(Ordering::SeqCst), switches, "work starts for a switch and for no refusal");
}

/// Work a router alone handed a socket to outlives the API's deadline, is told of its server's stop,
/// and does not hold that stop up.
#[tokio::test]
async fn a_router_alone_tells_its_switched_work_of_its_servers_stop() {
    #[derive(Clone)]
    struct Work {
        told: tokio::sync::mpsc::UnboundedSender<crate::Abort>,
        release: std::sync::Arc<tokio::sync::Notify>,
    }

    #[crate::routes(api = Switched, standalone, state = Work)]
    mod switched {
        #[route("/v1")]
        pub struct Switched;

        #[route("/v1/socket", get = lone_waits)]
        pub struct Socket;
    }

    async fn lone_waits(crate::extract::State(work): crate::extract::State<Work>, upgrade: Upgrade) -> crate::Result<Switch> {
        upgrade.websocket(move |stream, signal| async move {
            work.told.send(signal.aborted().await).unwrap();
            work.release.notified().await;
            drop(stream);
        })
    }

    let (told, mut tells) = tokio::sync::mpsc::unbounded_channel();
    let release = std::sync::Arc::new(tokio::sync::Notify::new());
    let work = Work { told, release: release.clone() };
    let deadline = Duration::from_millis(50);
    let Serving { addr, stop, server } =
        serving(Router::of(Policy::new()).deadline(deadline).api(|api| switched::api(api, work))).await;
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(format!("GET /v1/socket HTTP/1.1\r\nhost: localhost\r\n{WEBSOCKET}\r\n").as_bytes()).await.unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(tokio::time::timeout(Duration::from_secs(5), stream.read_u8()).await.expect("it answers").unwrap());
    }
    assert!(head.starts_with(b"HTTP/1.1 101 "), "{}", String::from_utf8_lossy(&head));
    assert!(tokio::time::timeout(deadline * 4, tells.recv()).await.is_err(), "the deadline does not end switched work");
    stop.send(()).unwrap();
    let reason = tokio::time::timeout(Duration::from_secs(5), tells.recv()).await.expect("the work is told");
    assert_eq!(reason, Some(crate::Abort::Shutdown));
    tokio::time::timeout(Duration::from_secs(5), server).await.expect("the server ends without the work").unwrap().unwrap();
    release.notify_one();
    let closed = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut [0])).await.expect("the socket closes");
    assert_eq!(closed.unwrap(), 0);
}

/// An MCP endpoint is an API's `tools` with no app, and answers each of a client's requests with
/// the bytes it answers in an app: its tools, one of them a route's, the caller they are called by,
/// a view, the metadata its `401` names, and what the router refuses before it.
#[cfg(feature = "agent")]
#[tokio::test]
async fn a_router_alone_has_an_mcp_endpoint_as_an_app_does() {
    use crate::agent::{Authorization, Tools, Ui};
    use crate::{Caller, Challenge, Identify, Json, Params, Refused};

    #[derive(Clone)]
    struct Tokens(&'static str);

    #[derive(Clone, Hash)]
    struct Agent(String);

    impl Identify<Tokens> for Agent {
        async fn identify(parts: &http::request::Parts, tokens: &Tokens) -> Result<Self, Refused> {
            match crate::caller::bearer(&parts.headers) {
                Some(token) if token == tokens.0 => Ok(Agent("ann".into())),
                _ => Err(Refused::unauthorized(Challenge::bearer("cards"))),
            }
        }
    }

    #[derive(crate::FromJson)]
    struct Nothing {}

    #[derive(crate::ToJson)]
    struct Who {
        name: String,
    }

    #[crate::routes(api = LoneMcp, standalone)]
    mod lone_mcp {
        #[route("/agents")]
        pub struct LoneMcp;

        /// A price.
        #[route("/agents/price/{id}", get = lone_price, tool = "price.get", tool_output = Who)]
        pub struct Price {
            pub id: u32,
        }
    }

    async fn lone_price(price: Params<lone_mcp::Price>) -> Json<Who> {
        Json(Who { name: format!("price {}", price.id) })
    }

    let tools =
        || {
            let authorization = Authorization::new::<lone_mcp::LoneMcp>("https://cards.example", "https://auth.example");
            Tools::new("cards", "1")
                .authorization(authorization)
                .read_tool("whoami", "Who is asking", |Caller(agent): Caller<Agent>, _: Nothing| async move {
                    Ok(Who { name: agent.0 })
                })
                .from_route::<lone_mcp::Price>()
                .ui(Ui::new("who", "<!doctype html><title>Who</title>").shows("whoami"))
        };
    let tokens = Tokens("dev");
    let policy = || Policy::new().host("cards.example").hsts();
    let alone = Router::of(policy()).api(|api| lone_mcp::api(api).tools::<lone_mcp::LoneMcp, _>(tools(), tokens.clone()));
    let route = tools().route::<Tokens>().with_state(tokens);
    let app = crate::App::new(Routes::new()).policy(policy()).api(|api| lone_mcp::api(api).route::<lone_mcp::LoneMcp>(route));
    let Serving { addr: alone, .. } = serving(alone).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let in_app = listener.local_addr().unwrap();
    tokio::spawn(Server::default().serve_on(vec![listener], app, std::future::pending()));

    let call = |method: &str, params: serde_json::Value| {
        serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string()
    };
    let tool = |name: &str, arguments: serde_json::Value| {
        call("tools/call", serde_json::json!({ "name": name, "arguments": arguments }))
    };
    let bodies = [
        (call("initialize", serde_json::json!({ "protocolVersion": "2025-11-25", "capabilities": {} })), "serverInfo"),
        (call("tools/list", serde_json::json!({})), "price.get"),
        (tool("whoami", serde_json::json!({})), "ann"),
        (tool("price.get", serde_json::json!({ "id": 7 })), "price 7"),
        (tool("price.get", serde_json::json!({ "id": "seven" })), "id"),
        (tool("none", serde_json::json!({})), "none"),
        (call("resources/read", serde_json::json!({ "uri": "ui://cards/who" })), "<title>Who"),
        ("{".to_string(), "parse error"),
    ];
    let same = |head: String, body: String| async move {
        let (alone, in_app) = (answer(alone, &head, &body).await, answer(in_app, &head, &body).await);
        assert_eq!(super::h1::dateless(&alone), super::h1::dateless(&in_app), "{head}\n{body}");
        alone
    };
    let post = |more: &str, body: &str| {
        format!(
            "POST /agents HTTP/1.1\r\nhost: cards.example\r\ncontent-type: application/json\r\ncontent-length: {}\r\n{more}",
            body.len()
        )
    };
    for (body, holds) in &bodies {
        let called = same(post("authorization: Bearer dev", body), body.clone()).await;
        assert!(is(&called, 200) && called.contains(holds), "{body}: {called}");
        let refused = same(post("authorization: Bearer other", body), body.clone()).await;
        let metadata = "resource_metadata=\"https://cards.example/.well-known/oauth-protected-resource/agents\"";
        assert!(is(&refused, 401) && refused.contains(metadata), "{body}: {refused}");
        let crossed = same(post("authorization: Bearer dev\r\norigin: https://evil.example", body), body.clone()).await;
        assert!(is(&crossed, 403), "{body}: {crossed}");
    }
    let get = |path: &str, host: &str| format!("GET {path} HTTP/1.1\r\nhost: {host}");
    let metadata = "/.well-known/oauth-protected-resource/agents";
    let said = same(get(metadata, "cards.example"), String::new()).await;
    assert!(is(&said, 200) && said.contains("https://auth.example"), "{said}");
    // No page there either, whoever asks: it fails as the API does, where an app draws its error page.
    for more in ["", "\r\naccept: text/html", "\r\ncorten: nav", "\r\naccept: application/json"] {
        for (site, status) in [("same-origin", 405), ("cross-site", 403)] {
            let write =
                format!("POST {metadata} HTTP/1.1\r\nhost: cards.example\r\nsec-fetch-site: {site}{more}\r\ncontent-length: 0");
            let failed = answer(alone, &write, "").await;
            assert!(is_problem(&failed, status), "{write}: {failed}");
            assert!(line(&failed, "vary").is_none_or(|vary| !vary.contains("corten")), "{write}: {failed}");
        }
    }
    for (path, host, status) in [
        (metadata, "rebound.example", 421),
        ("/agents", "rebound.example", 421),
        ("/agents", "cards.example", 405),
        ("/agents/price/7", "cards.example", 200),
        ("/agents/none", "cards.example", 404),
    ] {
        let answered = same(get(path, host), String::new()).await;
        assert!(is(&answered, status), "{path} {host}: {answered}");
    }
}
