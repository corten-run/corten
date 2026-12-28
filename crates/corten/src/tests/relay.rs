//! The request a relay passes on: [`crate::RelayRequest`].

use super::*;
use crate::{http::Method, security::Policy, ClientIp, Relay, RelayRequest};
use http_body::Body as _;
use std::{
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
};

/// What a relay's handler was given, its body unread.
type Given = Arc<Mutex<Option<RelayRequest>>>;

/// An app of one relay at every path, in each method, whose upstream answers `200` with `answers`,
/// and what its handler was given.
fn relays(policy: Policy, answers: &'static [(&'static str, &'static str)]) -> (Router, Given) {
    let given = Given::default();
    let kept = given.clone();
    let relay = move |request: RelayRequest| {
        *kept.lock().unwrap() = Some(request);
        async move {
            let mut headers = http::HeaderMap::new();
            for (name, value) in answers {
                headers.insert(*name, HeaderValue::from_static(value));
            }
            Relay::new(StatusCode::OK, headers, Body::from("the upstream's"))
        }
    };
    let routes = Table::new().route("/{*rest}", crate::router::any(relay));
    (App::new(Routes::from(routes)).policy(policy.any_host()).body_limit(8).router(), given)
}

async fn send(router: &Router, request: Request) -> (StatusCode, http::HeaderMap, String) {
    let (parts, body) = router.clone().oneshot(request).await.unwrap().into_parts();
    (parts.status, parts.headers, String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned())
}

/// What a relay's handler is given of `request`.
async fn given(policy: Policy, request: Request) -> RelayRequest {
    let (router, given) = relays(policy, &[]);
    let (status, _, body) = send(&router, request).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "the upstream's"));
    let request = given.lock().unwrap().take();
    request.expect("the handler ran")
}

fn names(headers: &http::HeaderMap) -> Vec<&str> {
    let mut names: Vec<&str> = headers.keys().map(|name| name.as_str()).collect();
    names.sort_unstable();
    names
}

/// Each line said to this connection, or that a client can write about itself, is left out, in
/// either spelling and however often it is there; the visitor's cookies, in one line, and
/// credentials and every other line go on.
#[tokio::test]
async fn a_relay_s_request_leaves_out_what_is_not_to_pass_on() {
    let out = [
        "connection",
        "x-named",
        "x-named-too",
        "keep-alive",
        "proxy-connection",
        "proxy-authenticate",
        "proxy-authorization",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
        "expect",
        "x-forwarded-for",
        "x-forwarded-host",
        "x-forwarded-proto",
        "x-forwarded-anything-else",
        "x_forwarded_for",
        "x-forwarded_proto",
        "forwarded",
        "x-real-ip",
        "x_real_ip",
        "host",
        "content-length",
    ];
    let on = [
        "accept",
        "authorization",
        "content-type",
        "cookie",
        "forwarded-by-hand",
        "origin",
        "range",
        "sec-fetch-site",
        "x-api-key",
        "x-forwarder",
        "x-real-ip-of",
    ];
    let mut request = Request::post("/old").body(Body::from("body")).unwrap();
    for name in out.into_iter().chain(on) {
        let value = match name {
            "connection" => "keep-alive, X-Named",
            "host" => "shop.example",
            "origin" => "http://shop.example",
            "sec-fetch-site" => "same-origin",
            "content-length" => "4",
            _ => "1",
        };
        request.headers_mut().append(http::HeaderName::from_static(name), HeaderValue::from_static(value));
    }
    for (name, value) in [("connection", ", x-named-too ,"), ("x-forwarded-for", "2"), ("cookie", "b=2")] {
        request.headers_mut().append(name, HeaderValue::from_static(value));
    }
    let given = given(Policy::new(), request).await;
    assert_eq!(names(&given.headers), on);
    assert_eq!(given.headers.get_all("cookie").iter().collect::<Vec<_>>(), ["1; b=2"]);
    assert_eq!(given.method, Method::POST);
}

/// The host is the one the host check read, the request line's before the `Host` line's, and the
/// target is the path and query as sent. That is text to put after an address and not a URL to
/// resolve against one: a path may begin with two slashes, which a URL library reads as a host.
#[tokio::test]
async fn a_relay_s_request_has_its_host_apart_from_its_target() {
    let ask = |target: &str, host: Option<&str>| {
        let mut request = Request::get(target);
        if let Some(host) = host {
            request = request.header("host", host);
        }
        given(Policy::new(), request.body(Body::empty()).unwrap())
    };
    const PATH: &str = "/a%2Fb/./%61?q=%20&r";
    for (target, host, want, path) in [
        (PATH, Some("shop.example:8443"), Some("shop.example:8443"), PATH),
        ("http://shop.example:81/a%2Fb/./%61?q=%20&r", Some("other.example"), Some("shop.example:81"), PATH),
        (PATH, None, None, PATH),
        ("//evil.example/x", Some("shop.example"), Some("shop.example"), "//evil.example/x"),
        ("http://shop.example//evil.example/x", None, Some("shop.example"), "//evil.example/x"),
    ] {
        let given = ask(target, host).await;
        assert_eq!(given.host.as_ref().map(|host| host.to_str().unwrap()), want, "{target} {host:?}");
        assert_eq!(given.uri.to_string(), path, "{target} {host:?}");
        assert_eq!(given.uri.authority(), None, "{target} {host:?}");
    }
}

/// The visitor's address is what `ClientIp` finds, and reading it leaves the upstream's
/// `Cache-Control` as it is, where `ClientIp` makes the same answer private.
#[tokio::test]
async fn a_relay_s_request_has_the_visitor_s_address_and_its_answer_stays_the_upstream_s() {
    const SHARED: &[(&str, &str)] = &[("cache-control", "public, max-age=600")];
    let ask = |lines: &[&'static str]| {
        let mut request = Request::get("/old").header("cookie", "session=1").header("authorization", "Bearer 1");
        for line in lines {
            request = request.header("x-forwarded-for", *line);
        }
        let mut request = request.body(Body::empty()).unwrap();
        request.extensions_mut().insert(crate::PeerAddr("10.0.0.9:4000".parse().unwrap()));
        request
    };
    for (policy, lines, want) in [
        (Policy::new(), &["198.51.100.7"][..], "10.0.0.9"),
        (Policy::new().proxy("10.0.0.0/8"), &["1.1.1.1", "198.51.100.7, 10.0.0.2"], "198.51.100.7"),
        (Policy::new().proxy("10.0.0.0/8"), &[], "10.0.0.9"),
    ] {
        let (router, given) = relays(policy, SHARED);
        let (status, headers, _) = send(&router, ask(lines)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers["cache-control"], "public, max-age=600", "{want}");
        let given = given.lock().unwrap().take().expect("the handler ran");
        assert_eq!(given.client.map(|ip| ip.to_string()).as_deref(), Some(want));
    }

    let marked = |_: ClientIp, _: crate::http::Request| async {
        let headers = SHARED.iter().map(|(name, value)| (name.parse().unwrap(), HeaderValue::from_static(value)));
        Relay::new(StatusCode::OK, headers.collect(), Body::empty())
    };
    let router = App::new(Routes::from(Table::new().route("/old", get(marked)))).router();
    let (_, headers, _) = send(&router, ask(&[])).await;
    assert!(headers["cache-control"].to_str().unwrap().contains("private"), "{headers:?}");
}

/// A body whose pieces are `pieces`, its length not said.
fn pieces(pieces: &'static [&'static str]) -> Body {
    Body::from_stream(futures_util::stream::iter(pieces.iter().map(|piece| Ok::<_, std::io::Error>(*piece))))
}

/// The 413 for a body over the limit is the same answer whether the body said its length, and was
/// refused before the handler, or not, and made the handler fail. It is Corten's own, so it is
/// private also in an app without the default `Cache-Control`.
#[tokio::test]
async fn a_relay_s_413_is_one_answer_before_the_handler_and_after() {
    let relay = |request: RelayRequest| async move {
        request.body.collect().await.map_err(crate::Error::new)?;
        Ok::<_, crate::Error>(Relay::new(StatusCode::OK, http::HeaderMap::new(), Body::empty()))
    };
    for policy in [Policy::new(), Policy::new().without_default_cache_control()] {
        let routes = Routes::from(Table::new().route("/{*rest}", crate::router::any(relay)));
        let router = App::new(routes).policy(policy.any_host()).body_limit(8).router();
        for body in [Body::from("123456789"), pieces(&["1234", "56789"])] {
            let said = body.size_hint().exact();
            let request = Request::post("/old").body(body).unwrap();
            let (status, headers, text) = send(&router, request).await;
            assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{said:?}");
            assert_eq!(text, "the request body is over the route's limit", "{said:?}");
            assert_eq!(headers["cache-control"], "private, no-cache", "{said:?}");
        }
    }
}

/// The body is held to the route's limit, eight bytes here. One that says it is longer is a 413
/// before the handler, and one that does not say ends in an error where it passes the limit, and
/// again if it is read on, never in the end a whole body has.
#[tokio::test]
async fn a_relay_s_request_holds_its_body_to_the_limit() {
    let (router, given) = relays(Policy::new(), &[]);
    let post = |body: Body| Request::post("/old").body(body).unwrap();
    let (status, headers, _) = send(&router, post(Body::from("123456789"))).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(headers["cache-control"], "private, no-cache");
    assert!(given.lock().unwrap().is_none(), "the handler never ran");

    let read = |body: Body| {
        let given = given.clone();
        let router = router.clone();
        async move {
            let (status, _, _) = send(&router, post(body)).await;
            assert_eq!(status, StatusCode::OK);
            let given = given.lock().unwrap().take().expect("the handler ran");
            (given.body.size_hint(), given.body)
        }
    };
    let (size, body) = read(Body::from("12345678")).await;
    assert_eq!(size.exact(), Some(8), "the length it said");
    assert_eq!(body.collect().await.unwrap().to_bytes(), "12345678");

    let (size, body) = read(pieces(&["1234", "5678"])).await;
    assert_eq!(size.exact(), None, "no length was said");
    assert_eq!(body.collect().await.unwrap().to_bytes(), "12345678");

    let (_, mut body) = read(pieces(&["1234", "56789", "0"])).await;
    assert_eq!(body.frame().await.unwrap().unwrap().into_data().unwrap(), "1234");
    for _ in 0..2 {
        assert!(!body.is_end_stream());
        let error = body.frame().await.expect("not the body's end").expect_err("not a piece");
        assert!(error.to_string().contains("limit"), "{error}");
    }
}

/// A body that says its length and has trailers after it, as a request over HTTP/2 can.
struct WithTrailers {
    data: Option<&'static str>,
    trailers: bool,
}

impl http_body::Body for WithTrailers {
    type Data = http::Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<std::result::Result<http_body::Frame<Self::Data>, Self::Error>>> {
        if let Some(data) = self.data.take() {
            return Poll::Ready(Some(Ok(http_body::Frame::data(data.into()))));
        }
        let trailers = std::mem::take(&mut self.trailers);
        Poll::Ready(trailers.then(|| {
            let line = (header::COOKIE, HeaderValue::from_static("session=another"));
            Ok(http_body::Frame::trailers([line].into_iter().collect()))
        }))
    }

    fn is_end_stream(&self) -> bool {
        self.data.is_none() && !self.trailers
    }

    fn size_hint(&self) -> http_body::SizeHint {
        http_body::SizeHint::with_exact(self.data.map_or(0, |data| data.len() as u64))
    }
}

/// Trailers are not passed on where the body says its length either, none of it a reason to lose
/// the length.
#[tokio::test]
async fn a_relay_s_request_drops_the_trailers_of_a_body_that_says_its_length() {
    for data in [Some("body"), None] {
        let request = Request::post("/old").body(Body::new(WithTrailers { data, trailers: true })).unwrap();
        let mut body = given(Policy::new(), request).await.body;
        assert_eq!(body.size_hint().exact(), Some(data.map_or(0, |data| data.len() as u64)));
        let mut read = Vec::new();
        while let Some(frame) = body.frame().await {
            read.push(frame.unwrap().into_data().expect("no trailers"));
        }
        assert_eq!(read, Vec::from_iter(data));
    }
}

/// An HTTP client's failure, with its cause as its source.
#[derive(Debug)]
struct Failed(Box<dyn std::error::Error + Send + Sync>);

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("error sending request")
    }
}

impl std::error::Error for Failed {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&*self.0)
    }
}

/// A body that did not say its length and passed the limit is the visitor's 413 where the handler
/// returns an error that has the body's among its sources, and not a failure of the app's: nothing
/// is logged. An error that has lost it, or that is about something else, stays what it is, and so
/// does an answer of the other server's.
#[tokio::test]
async fn a_relay_that_fails_over_the_limit_is_the_visitor_s_413() {
    /// Sends the body, eight bytes of it at most, to a server that takes all of it or stops.
    async fn sent(request: RelayRequest) -> crate::Result<Relay> {
        let path = request.uri.path().to_string();
        let read = request.body.collect().await;
        match (path.as_str(), read) {
            ("/early", read) => assert!(read.is_err(), "over the limit"),
            ("/down", _) => return Err(crate::Error::new("the old server is down")),
            ("/another", Err(_)) => return Err(crate::extract::BodyRejection::new(StatusCode::PAYLOAD_TOO_LARGE, "another"))?,
            ("/text", Err(error)) => return Err(crate::Error::new(error.to_string())),
            ("/bare", Err(error)) => return Err(crate::Error::new(error)),
            ("/io", Err(error)) => return Err(Failed(std::io::Error::other(error).into()))?,
            ("/status", Err(error)) => return Err(crate::Error::new(Failed(error)).with_status(StatusCode::BAD_GATEWAY)),
            (_, read) => drop(read.map_err(|error| Failed(Failed(Failed(error).into()).into()))?),
        }
        Ok(Relay::new(StatusCode::OK, http::HeaderMap::new(), Body::from("the upstream's")))
    }
    let routes = Table::new().route("/{*rest}", crate::router::any(sent));
    #[cfg(feature = "json")]
    let routes = routes.route(
        "/json",
        crate::router::any(|request: RelayRequest| async move { Ok::<_, crate::JsonError>(sent(request).await?) }),
    );
    let router = App::new(Routes::from(routes)).policy(Policy::new().any_host()).body_limit(8).router();
    const OVER: &[&str] = &["1234", "56789"];
    const UNDER: &[&str] = &["1234", "5678"];
    for (path, body, want) in [
        ("/old", OVER, StatusCode::PAYLOAD_TOO_LARGE),
        ("/bare", OVER, StatusCode::PAYLOAD_TOO_LARGE),
        ("/io", OVER, StatusCode::PAYLOAD_TOO_LARGE),
        ("/status", OVER, StatusCode::PAYLOAD_TOO_LARGE),
        #[cfg(feature = "json")]
        ("/json", OVER, StatusCode::PAYLOAD_TOO_LARGE),
        ("/early", OVER, StatusCode::OK),
        ("/text", OVER, StatusCode::INTERNAL_SERVER_ERROR),
        ("/down", OVER, StatusCode::INTERNAL_SERVER_ERROR),
        ("/another", OVER, StatusCode::INTERNAL_SERVER_ERROR),
        ("/old", UNDER, StatusCode::OK),
        ("/down", UNDER, StatusCode::INTERNAL_SERVER_ERROR),
    ] {
        #[cfg(feature = "log")]
        let lines = Lines(Default::default());
        #[cfg(feature = "log")]
        let _logging = log_to(&lines);
        let (status, headers, said) = send(&router, Request::post(path).body(pieces(body)).unwrap()).await;
        assert_eq!(status, want, "{path} {body:?}");
        assert_eq!(said == "the upstream's", want == StatusCode::OK, "{path} {body:?}: {said}");
        if want == StatusCode::PAYLOAD_TOO_LARGE {
            assert_eq!(headers["cache-control"], "private, no-cache", "{path}");
        }
        #[cfg(feature = "log")]
        {
            let logged = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
            assert_eq!(logged.contains("ERROR"), want.is_server_error(), "{path} {body:?}: {logged}");
        }
    }
}

/// An extractor of the app's own that refuses with a redirect, which no error page replaces, and
/// says that any cache may keep it.
struct Refuses;

impl<S: Send + Sync> crate::extract::FromRequestParts<S> for Refuses {
    type Rejection = Response;

    async fn from_request_parts(_: &mut http::request::Parts, _: &S) -> std::result::Result<Self, Response> {
        let lines = [(header::LOCATION, "/elsewhere"), (header::CACHE_CONTROL, "public, max-age=600")];
        Err((StatusCode::SEE_OTHER, lines).into_response())
    }
}

/// The refusal of an argument before the request to pass on is no handler's answer, so what it says
/// of caching does not stand, as before any other handler.
#[tokio::test]
async fn a_refusal_before_a_relay_s_request_is_kept_by_no_shared_cache() {
    let relay = |_: Refuses, _: RelayRequest| async { Relay::new(StatusCode::OK, http::HeaderMap::new(), Body::empty()) };
    let other = |_: Refuses, _: Request| async { Relay::new(StatusCode::OK, http::HeaderMap::new(), Body::empty()) };
    let routes = Table::new().route("/relay", crate::router::any(relay)).route("/other", crate::router::any(other));
    let router = App::new(Routes::from(routes)).router();
    let ask = |path: &'static str| send(&router, Request::get(path).body(Body::empty()).unwrap());
    let ((status, relay, _), (_, other, _)) = (ask("/relay").await, ask("/other").await);
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(relay["cache-control"], "private, no-cache");
    assert_eq!(other["cache-control"], "private, no-cache");
}

/// Over a connection: a chunked body arrives whole with no line of the old framing, its trailers
/// are not passed on (one could be a line the reader leaves out), and what a handler puts in its
/// place has its own length.
#[tokio::test]
async fn a_relay_s_request_over_a_connection() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let relay = |request: RelayRequest| async move {
        let said = format!("{:?} {:?}", names(&request.headers), request.body.size_hint().exact());
        let (mut data, mut trailers, mut body) = (Vec::new(), 0, request.body);
        while let Some(frame) = body.frame().await {
            match frame.map_err(|error| crate::Error::new(error.to_string()))?.into_data() {
                Ok(piece) => data.extend_from_slice(&piece),
                Err(_) => trailers += 1,
            }
        }
        let body = format!("{said} {:?} {trailers} {:?}", String::from_utf8_lossy(&data), request.client);
        Ok::<_, crate::Error>(Relay::new(StatusCode::OK, http::HeaderMap::new(), Body::from(body)))
    };
    let app = App::new(Routes::from(Table::new().route("/{*rest}", crate::router::any(relay))));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let ask = |rest: &'static str| async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let head = "PUT /old HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\naccept: */*\r\n";
        stream.write_all(format!("{head}{rest}").as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        answer.rsplit("\r\n").next().unwrap().to_string()
    };
    let chunked = "transfer-encoding: chunked\r\ntrailer: cookie\r\n\r\n4\r\nbody\r\n0\r\ncookie: a=1\r\n\r\n";
    assert_eq!(ask(chunked).await, r#"["accept"] None "body" 0 Some(127.0.0.1)"#);
    assert_eq!(ask("content-length: 4\r\n\r\nbody").await, r#"["accept"] Some(4) "body" 0 Some(127.0.0.1)"#);
    assert_eq!(ask("\r\n").await, r#"["accept"] Some(0) "" 0 Some(127.0.0.1)"#);
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
}

/// A write from another site is refused before a relay's handler, as before any other.
#[tokio::test]
async fn a_relay_that_takes_the_request_to_pass_on_keeps_the_same_origin_check() {
    let (router, given) = relays(Policy::new(), &[]);
    let request = Request::post("/old").header("host", "shop.example").header("origin", "https://elsewhere.example");
    let (status, _, _) = send(&router, request.body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(given.lock().unwrap().is_none(), "the handler never ran");
}

// Routes that say `unchecked_origin`: the server behind them makes the same-origin check.

/// What is left on another server: under everything, under an area, and beside them the same
/// without the word.
#[crate::routes]
mod left {
    #[route("/{*rest}", any = leave, unchecked_origin)]
    pub struct Elsewhere<'a> {
        pub rest: &'a str,
    }

    #[route("/checked/{*rest}", any = leave)]
    pub struct Checked<'a> {
        pub rest: &'a str,
    }

    #[route("/own", get = own)]
    pub struct Own;

    #[route("/files/{name}.zip", any = leave, unchecked_origin)]
    pub struct Archive<'a> {
        pub name: &'a str,
    }
}

#[crate::routes(area = Desk)]
mod left_desk {
    #[route("/n")]
    pub struct Desk;

    #[route("/n/{*rest}", any = leave, unchecked_origin)]
    pub struct OldDesk<'a> {
        pub rest: &'a str,
    }

    #[route("/n/own/{id}", get = own_at)]
    pub struct OwnDesk<'a> {
        pub id: &'a str,
    }
}

#[crate::routes(area = Dotted)]
mod left_dotted {
    #[route("/v1.")]
    pub struct Dotted;

    #[route("/v1./{*rest}", any = leave, unchecked_origin)]
    pub struct OldDotted<'a> {
        pub rest: &'a str,
    }
}

#[crate::routes(area = Inner)]
mod left_inner {
    #[route("/n/n")]
    pub struct Inner;

    #[route("/n/n/own", get = own)]
    pub struct OwnInner;
}

#[crate::routes(api = Partner)]
mod left_partner {
    #[route("/partner")]
    pub struct Partner;

    #[route("/partner/{*rest}", any = leave, unchecked_origin)]
    pub struct OldPartner<'a> {
        pub rest: &'a str,
    }

    #[route("/partner/checked/{*rest}", any = leave)]
    pub struct CheckedPartner<'a> {
        pub rest: &'a str,
    }
}

#[crate::routes(api = Moved)]
mod left_moved {
    #[route("/moved")]
    pub struct Moved;

    #[route("/moved/one", get = own)]
    pub struct One;
}

async fn own() -> &'static str {
    "the app's own"
}

async fn own_at<R: crate::route::FromUrl>(_: crate::Params<R>) -> &'static str {
    "the app's own"
}

/// Answers for a server that takes every request: its route's name and what it was sent, and the
/// lines the request's query asks for (`?cache-control=no-store`).
async fn leave<R: crate::route::FromUrl>(_: crate::Params<R>, request: RelayRequest) -> crate::Result<Relay> {
    let route = std::any::type_name::<R>().rsplit("::").next().unwrap().split('<').next().unwrap();
    let mut body = format!("{route} {} {}\n", request.method, request.uri);
    for (name, value) in &request.headers {
        body += &format!("{name}: {}\n", value.to_str().unwrap());
    }
    let mut headers = http::HeaderMap::new();
    headers.insert("x-asked", HeaderValue::from_str(route).unwrap());
    if let Some((name, value)) = request.uri.query().and_then(|query| query.split_once('=')) {
        headers.insert(http::HeaderName::try_from(name).unwrap(), HeaderValue::from_str(value).unwrap());
    }
    Ok(Relay::new(StatusCode::OK, headers, Body::from(body)))
}

/// An app before another server, with an area, one inside it, an API that allows an origin, and one
/// that allows none.
fn left_app() -> App {
    App::new(left::router())
        .dev(false)
        .policy(Policy::new().any_host())
        .area(left_desk::area)
        .area(left_inner::area)
        .api(|api| left_partner::api(api.allow_origin("https://partner.example")))
        .api(left_moved::api)
}

/// The answer to a request, and which relay's handler had it.
async fn asked(
    router: &Router,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
) -> (StatusCode, Option<String>, http::HeaderMap, String) {
    let mut request = Request::builder().method(method).uri(path).header("host", "shop.example");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let (status, headers, body) = send(router, request.body(Body::empty()).unwrap()).await;
    let by = headers.get("x-asked").map(|route| route.to_str().unwrap().to_owned());
    (status, by, headers, body)
}

const ANOTHER: &[(&str, &str)] = &[("origin", "https://another.example"), ("sec-fetch-site", "cross-site")];

/// Every request reaches the server behind the route as it was sent: another site's write with the
/// visitor's cookies and credentials, and the preflight before it, also under an API that allows
/// another origin. Without the word the check is Corten's, as it was.
#[tokio::test]
async fn a_relay_that_says_unchecked_origin_leaves_the_check_to_the_server_behind_it() {
    let router = left_app().router();
    let partner = ("origin", "https://partner.example");
    let another = ("origin", "https://another.example");
    let cross = ("sec-fetch-site", "cross-site");
    let cookie = ("cookie", "session=1");
    let bearer = ("authorization", "Bearer visitor");
    let asks = ("access-control-request-method", "PUT");
    // (method, headers, what `any` alone answers, and in the API that allows the partner)
    type Sent<'a> = &'a [(&'a str, &'a str)];
    let cases: [(&str, Sent, u16, u16); 9] = [
        ("POST", &[], 200, 200),
        ("POST", &[partner, cross], 403, 200),
        ("POST", &[partner, cross, cookie], 403, 403),
        ("POST", &[another, cross], 403, 403),
        ("DELETE", &[another, cross, cookie, bearer], 403, 403),
        ("PROPFIND", &[another, cross, cookie], 403, 403),
        ("GET", &[another, cross, cookie], 200, 200),
        ("OPTIONS", &[partner, cross, asks], 200, 204),
        ("OPTIONS", &[another, cross, asks], 200, 200),
    ];
    for (method, headers, alone, in_the_api) in cases {
        for (path, by) in [("/form", "Elsewhere"), ("/n/form", "OldDesk"), ("/partner/form", "OldPartner")] {
            let at = format!("{method} {path} {headers:?}");
            let (status, asked, answer, body) = asked(&router, method, path, headers).await;
            assert_eq!((status, asked.as_deref()), (StatusCode::OK, Some(by)), "{at}: {body}");
            for (name, value) in headers {
                assert!(body.contains(&format!("\n{name}: {value}\n")), "{at}: {name} in {body}");
            }
            let of_cors = answer.keys().find(|name| name.as_str().starts_with("access-control-"));
            assert_eq!(of_cors, None, "{at}: what the server behind says of other origins is all that is said");
            let varies = answer.get_all("vary").iter().any(|line| line.to_str().unwrap().contains("origin"));
            assert!(!varies, "{at}: nor does the answer vary by them: {answer:?}");
        }
        for (path, want) in [("/checked/form", alone), ("/partner/checked/form", in_the_api)] {
            let (status, by, _, body) = asked(&router, method, path, headers).await;
            assert_eq!((status.as_u16(), by.is_some()), (want, want == 200), "{method} {path} {headers:?}: {body}");
        }
    }
    let app_s = [("origin", "http://shop.example"), ("sec-fetch-site", "same-origin"), ("host", "evil.example")];
    let strict = App::new(left::router()).dev(false).policy(Policy::new().host("shop.example")).router();
    let request = Request::post("/form").header("host", "evil.example").header(app_s[0].0, app_s[0].1);
    let (status, _, _) = send(&strict, request.body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::MISDIRECTED_REQUEST, "the host check is kept");
}

/// It answers the paths of the scope it is declared in and no others: any other path is an unknown
/// URL of the scope it is in, for every method, as the server behind may read it too.
#[tokio::test]
async fn a_relay_that_says_unchecked_origin_answers_its_own_scope_s_paths_alone() {
    let router = left_app().error_page(test_error_page, ()).router();
    let elsewhere = [
        // As sent.
        "/n",
        "/n/n",
        "/n/n/x",
        "/moved",
        "/moved/none",
        "/corten/nothing-here",
        // As the server behind may read it.
        "/%6E/x",
        "/%6e/x",
        "//n/x",
        "/./n/x",
        "/%2e/n/x",
        "/N/x",
        "/%4E/x",
        "/n%2Fx",
        "/n%2fx",
        "/n%5Cx",
        "/n;v=1/x",
        "/n%3Bv/x",
        "/;a/n/x",
        "/n;",
        "/MOVED/one",
        "/%6Doved/one",
        "/Corten/x",
        "/c%6Frten/x",
        "/partner;/x",
        "/n//n/x",
        "/n/%6E/x",
        "/n/N",
        // Read in more ways than one.
        "/x/../n/y",
        "/x/..",
        "/x/%2e%2E/y",
        "/x/.%2e/y",
        "/a/..;/n/y",
        "/%6E/..;/x",
        "/x;a/../n/y",
        "/a%2F..%2Fn/y",
        "/a%2Fb/../n/x",
        "/shop//../n/y",
        "/n/../x",
        "/n/..%2Fx",
        "/;a%2Fb/n/y",
        "/;%2Fa/n/y",
        "/;a%5Cb/n/y",
        "/a\\b",
        "/\\n/x",
        "/n%00x/y",
        "/x%00",
        "/x%0a",
        "/x%7F",
        "/x%1fy",
        "/%u006E/x",
        "/x%U002e",
        // Escaped still once it is decoded, for a server that decodes again.
        "/%256E/x",
        "/%25256E/x",
        "/%2%35/x",
        "/%25%36%45/x",
        "/%%36E/x",
        "/n%252Fx",
        "/x/%252e%252e/n",
        "/x%253Bv",
        "/%25u006E/x",
        "/%u%30%30%36%45/x",
        "/100%2520",
        // A `%` that begins no escape, which some servers drop and some refuse.
        "/100%",
        "/own%",
        "/own%2",
        "/%zzown",
        "/100%25/%2",
        "/up/%use",
        "/100%252/%u00",
        // The relay's path without the text it ends in, for a server that cuts parameters.
        "/files/a;.zip",
        // And without the name before that text.
        "/files/.zip;x.zip",
        "/files/%2Ezip;a.zip",
        "/files/.zip",
        "/Files/.zip",
        "/files/%2F.zip",
        "/files/%5C.zip",
        // A segment that some servers leave out and others keep.
        "/a//b/",
        "/x//",
        "/a/./b",
        "/a/%2E/b",
        "/a/;v/b",
        "/a/%3Bv",
        "/a/b%5Cc",
        "/a%2F",
        "/a%2F%2Fb",
        "/img/https://cdn.example/a.png",
        "/files/a%3B.zip",
        // A last dot or space, which Windows leaves off, and names of nothing else.
        "/n./x",
        "/n%2E/x",
        "/n%20/x",
        "/n.%20./x",
        "/N.%20;v=1/x",
        "/n%20",
        "/n/n./x",
        "/moved%20/one",
        "/partner./x",
        "/corten./x",
        "/x/..%20/n/y",
        "/x/.%20./n/y",
        "/x/.%20/n/y",
        "/x/%20../n/y",
        "/x/.../n/y",
        "/x/%20",
        "/x/%20;v",
        "/x/...",
        // Corten's own, whatever the case and with nothing after its prefix.
        "/Health/live",
        "/health/%6Cive",
        "//health/ready",
        "/Corten/",
        "/corten//",
        "/%63orten/",
        // Another route's of the app's, whatever its methods.
        "/OWN",
        "/own;x",
        "/own/",
        "//own",
        "/%6Fwn",
        "/n/OWN/1",
        "/n/own//1",
        "/n/own/1/",
        "/files/a%2Fb.zip",
        "/Files/a.zip",
        "//checked/form",
        "/Checked/form",
        "/%63hecked/form",
        "/checked;a/form",
        "/checked%2Fform",
        "/./checked/form",
        "/checked./form",
        "/partner/Checked/form",
        "/partner//checked/form",
    ];
    for path in elsewhere {
        for method in ["GET", "POST", "PROPFIND", "OPTIONS"] {
            let (status, by, _, body) = asked(&router, method, path, &[("cookie", "session=1")]).await;
            assert_eq!((status, by), (StatusCode::NOT_FOUND, None), "{method} {path}: {body}");
        }
        // Another site's write there is refused as at any path of the app's.
        let (status, by, _, _) = asked(&router, "POST", path, ANOTHER).await;
        assert_eq!((status, by), (StatusCode::FORBIDDEN, None), "{path}");
    }
    let relayed = [
        ("/x", "Elsewhere"),
        ("/favicon-of-old.ico", "Elsewhere"),
        ("/nn/x", "Elsewhere"),
        ("/moved-on", "Elsewhere"),
        ("/partners", "Elsewhere"),
        ("/corten", "Elsewhere"),
        ("/a/n", "Elsewhere"),
        ("/a/n/x", "Elsewhere"),
        ("/a;v=1/b;w=2,3", "Elsewhere"),
        ("/a%2Fb", "Elsewhere"),
        ("/caf%C3%A9/%E2%98%83", "Elsewhere"),
        ("/100%25", "Elsewhere"),
        ("/100%252/x", "Elsewhere"),
        ("/100%25;/%25us", "Elsewhere"),
        ("/a/b..c/.d", "Elsewhere"),
        ("/a./b%20/.c.", "Elsewhere"),
        ("/%20n/x", "Elsewhere"),
        ("/a%20n./x", "Elsewhere"),
        ("/n/x./y%20", "OldDesk"),
        ("/n/x", "OldDesk"),
        ("/n/a/n", "OldDesk"),
        ("/n/a;b/c%2Fd", "OldDesk"),
        ("/partner/x", "OldPartner"),
        ("/files/a.zip", "Archive"),
        ("/checked", "Elsewhere"),
        ("/checked-in/form", "Elsewhere"),
        ("/a/checked/form", "Elsewhere"),
    ];
    for (path, want) in relayed {
        for path in [path.to_owned(), format!("{path}?at=/../n/x%00")] {
            let (status, by, _, body) = asked(&router, "POST", &path, ANOTHER).await;
            assert_eq!((status, by.as_deref()), (StatusCode::OK, Some(want)), "{path}");
            assert!(body.starts_with(&format!("{want} POST {path}\n")), "{path} goes on as sent: {body}");
        }
    }
    // The app's own routes beside it are answered by the app.
    for path in ["/own", "/n/own/1", "/n/n/own"] {
        let (status, by, _, body) = asked(&router, "GET", path, &[]).await;
        assert_eq!((status, by, body.as_str()), (StatusCode::OK, None, "the app's own"), "{path}");
    }
    // The answer is the scope's: its API's in problem JSON, the app's page elsewhere.
    let html = [("accept", "text/html")];
    for path in ["/%6Doved/one", "/moved/none", "/moved/../x"] {
        let (_, _, headers, _) = asked(&router, "GET", path, &html).await;
        assert_eq!(headers["content-type"], "application/problem+json", "{path}");
    }
    let (_, _, headers, body) = asked(&router, "GET", "/%6E/x", &html).await;
    assert!(headers["content-type"].to_str().unwrap().starts_with("text/html") && body.contains("Not found"), "{body}");
}

/// What guards an area is not gone around: its middleware runs for its relay, and for a path that
/// another relay leaves to it. The routes Corten serves with an API's are its own, whatever the case.
#[tokio::test]
async fn a_path_left_to_another_scope_meets_what_that_scope_has() {
    #[derive(Clone)]
    struct Ran(Arc<Mutex<Vec<&'static str>>>, &'static str);
    impl crate::Middleware for Ran {
        async fn call(&self, req: Request, next: impl crate::Next) -> crate::response::Response {
            self.0.lock().unwrap().push(self.1);
            next.run(req).await
        }
    }
    #[derive(crate::Route)]
    #[route("/moved/guarded")]
    struct Guarded;

    let ran = Arc::<Mutex<Vec<&'static str>>>::default();
    let (app, area) = (Ran(ran.clone(), "app"), Ran(ran.clone(), "area"));
    let guarded = || {
        let companion = |path: &'static str| (format!("/kept{path}"), crate::router::get(own));
        let mut methods = crate::route::get(own);
        methods.2 = Some(crate::route::Companion(Arc::new(companion)));
        methods
    };
    let router = App::new(left::router())
        .dev(false)
        .policy(Policy::new().any_host())
        .middleware(app)
        .area(move |desk| left_desk::area(desk).middleware(area.clone()))
        .api(move |api| left_moved::api(api).route::<Guarded>(guarded()))
        .router();
    for (path, want) in [
        ("/n/x", &["app", "area"][..]),
        ("/x", &["app"]),
        ("/%6E/x", &["app", "area"]),
        // Refused before it is read as the area's: nothing answers there but the relay's own scope's 404.
        ("//n/x", &["app"]),
        ("/n/../x", &["app", "area"]),
        ("/checked/x", &["app"]),
        ("//checked/x", &["app"]),
    ] {
        asked(&router, "POST", path, &[]).await;
        assert_eq!(ran.lock().unwrap().split_off(0), want, "{path}");
    }
    assert_eq!(asked(&router, "GET", "/kept/moved/guarded", &[]).await.0, StatusCode::OK);
    for path in ["/Kept/moved/guarded", "/kept//moved/guarded", "/kept/moved/%67uarded"] {
        let (status, by, _, _) = asked(&router, "GET", path, &[]).await;
        assert_eq!((status, by), (StatusCode::NOT_FOUND, None), "{path}");
    }
    assert_eq!(asked(&router, "GET", "/kept/moved", &[]).await.1.as_deref(), Some("Elsewhere"));
}

/// Relays with the word beside the app's other routes, of every shape a pattern has.
#[crate::routes]
mod beside {
    #[route("/{*rest}", any = leave, unchecked_origin)]
    pub struct Rest<'a> {
        pub rest: &'a str,
    }

    /// A webhook, which Corten checks: no `any` route.
    #[route("/n/{*rest}", post = leave)]
    pub struct Hook<'a> {
        pub rest: &'a str,
    }

    #[route("/n/n/{*rest}", any = leave, unchecked_origin)]
    pub struct InN<'a> {
        pub rest: &'a str,
    }

    #[route("/a/{id}", any = leave)]
    pub struct Checked<'a> {
        pub id: &'a str,
    }

    #[route("/a/{id}/{*rest}", any = leave, unchecked_origin)]
    pub struct InA<'a> {
        pub id: &'a str,
        pub rest: &'a str,
    }

    #[route("/a/{id}/n", get = own_at)]
    pub struct OwnInA<'a> {
        pub id: &'a str,
    }

    #[route("/b/{id}", get = own_at)]
    pub struct OwnB<'a> {
        pub id: &'a str,
    }

    #[route("/an", get = own)]
    pub struct An;

    #[route("/Form.;v/{name}.ZIP", get = own_at)]
    pub struct Form<'a> {
        pub name: &'a str,
    }

    #[route("/up", any = leave_one, unchecked_origin)]
    pub struct Up;

    #[route("/up/", any = leave_one, unchecked_origin)]
    pub struct UpSlash;

    #[route("/up/{*rest}", any = leave, unchecked_origin)]
    pub struct UpRest<'a> {
        pub rest: &'a str,
    }
}

/// A relay whose first segment is a parameter, which what is left out or decoded before it moves.
#[crate::routes]
mod tenants {
    #[route("/{tenant}/a/{*rest}", any = leave, unchecked_origin)]
    pub struct Tenant<'a> {
        pub tenant: &'a str,
        pub rest: &'a str,
    }

    #[route("/{tenant}/n/{*rest}", post = leave)]
    pub struct TenantHook<'a> {
        pub tenant: &'a str,
        pub rest: &'a str,
    }

    #[route("/{tenant}/a", get = own_at)]
    pub struct OwnTenant<'a> {
        pub tenant: &'a str,
    }
}

/// A narrow relay with the word before a wide one without it, and the app's own routes under it.
#[crate::routes]
mod narrow {
    #[route("/{*rest}", any = leave)]
    pub struct Wide<'a> {
        pub rest: &'a str,
    }

    #[route("/", any = leave_one, unchecked_origin)]
    pub struct Root;

    #[route("/Auth/{*rest}", any = leave, unchecked_origin)]
    pub struct Auth<'a> {
        pub rest: &'a str,
    }

    #[route("/hooks/{id}/{*rest}", any = leave, unchecked_origin)]
    pub struct Hooks<'a> {
        pub id: &'a str,
        pub rest: &'a str,
    }

    #[route("/pair/{x}/{y}", any = leave, unchecked_origin)]
    pub struct Pair<'a> {
        pub x: &'a str,
        pub y: &'a str,
    }

    #[route("/auth/own/{id}", get = own_at)]
    pub struct OwnAuth<'a> {
        pub id: &'a str,
    }

    #[route("/auth/own/{id}/end/{n}", get = own_at)]
    pub struct EndAuth<'a> {
        pub id: &'a str,
        pub n: &'a str,
    }
}

/// A wide relay that Corten checks, and relays with the word under it: after one parameter, of two, and
/// with text after one.
#[crate::routes]
mod wider {
    #[route("/{*rest}", any = leave)]
    pub struct Wide<'a> {
        pub rest: &'a str,
    }

    #[route("/n/{id}/{*rest}", any = leave, unchecked_origin)]
    pub struct AfterOne<'a> {
        pub id: &'a str,
        pub rest: &'a str,
    }

    #[route("/a/{x}/{y}", any = leave, unchecked_origin)]
    pub struct OfTwo<'a> {
        pub x: &'a str,
        pub y: &'a str,
    }

    #[route("/an/{name}.a", any = leave, unchecked_origin)]
    pub struct Named<'a> {
        pub name: &'a str,
    }
}

/// Relays with the word above and below routes that Corten checks, for one method or for all, some of
/// both with a capital.
#[crate::routes]
mod between {
    #[route("/{*rest}", any = leave, unchecked_origin)]
    pub struct Top<'a> {
        pub rest: &'a str,
    }

    #[route("/a/{*rest}", post = leave)]
    pub struct Middle<'a> {
        pub rest: &'a str,
    }

    #[route("/a/n/{id}/{*rest}", any = leave, unchecked_origin)]
    pub struct Below<'a> {
        pub id: &'a str,
        pub rest: &'a str,
    }

    #[route("/n/{id}", any = leave)]
    pub struct OneOfN<'a> {
        pub id: &'a str,
    }

    #[route("/n/{id}/a/{*rest}", any = leave, unchecked_origin)]
    pub struct UnderN<'a> {
        pub id: &'a str,
        pub rest: &'a str,
    }

    #[route("/N/N", get = own)]
    pub struct Capitals;

    #[route("/N/a/{*rest}", any = leave, unchecked_origin)]
    pub struct UnderCapital<'a> {
        pub rest: &'a str,
    }
}

fn beside_app() -> App {
    App::new(beside::router()).dev(false).policy(Policy::new().any_host())
}

/// A relay with the word passes on a path that finds it, whatever way the server behind reads it, and
/// leaves every other to a 404: no other route of the app's is gone around by another spelling.
#[tokio::test]
async fn a_relay_with_the_word_leaves_the_paths_of_every_other_route() {
    let router = beside_app().router();
    for (path, want) in [
        ("/form", Some("Rest")),
        ("/An", None),
        ("/an/", None),
        ("/an;v", None),
        ("/an/x", Some("Rest")),
        ("//an/x", None),
        ("/@scope%2Fname", Some("Rest")),
        ("/@scope%5Cname", None),
        ("/x/a%5Cb", None),
        ("/x/a\\b", None),
        ("/b%2Fx/y", Some("Rest")),
        ("/b%2Fx;v%2Fy", None),
        ("/A/x", None),
        ("/a/x/", None),
        ("/A/x%20y", None),
        ("/A/x%2Fy", None),
        ("/%61/x%2Fy", None),
        ("/A/x/y", None),
        ("/B/x/y", Some("Rest")),
        ("/B/x%2Fy", None),
        ("/B/x%2fy", None),
        ("/a/x/y", Some("InA")),
        ("/a/x/%6E", None),
        ("/a/x/y%20z", Some("InA")),
        ("/N/x", None),
        ("/n/n/x", Some("InN")),
        ("/n/n/x%2Fy", Some("InN")),
        ("/n/n/.", None),
        ("//n/n./x", None),
        ("/N/n/x;v", None),
        ("/form/x.zip", None),
        ("/FORM/x%20y.zip", None),
        ("/form/x;y.zip", None),
        ("/Form.;v/x/y", Some("Rest")),
        ("/x%2Fy", Some("Rest")),
        ("/x//y", None),
        ("/x/y/z;v", Some("Rest")),
        ("/up", Some("One")),
        ("/up/", Some("One")),
        ("/up/x/", Some("UpRest")),
        ("/up//x", None),
        ("/Up/x", None),
    ] {
        let (status, by, _, _) = asked(&router, "PUT", path, ANOTHER).await;
        let want = (if want.is_some() { StatusCode::OK } else { StatusCode::FORBIDDEN }, want.map(str::to_owned));
        assert_eq!((status, by), want, "{path}");
        if want.1.is_none() {
            let (status, by, _, _) = asked(&router, "PUT", path, &[]).await;
            assert_eq!((status, by), (StatusCode::NOT_FOUND, None), "{path}");
        }
    }
}

#[tokio::test]
async fn a_relay_after_a_parameter_leaves_the_paths_of_every_other_route() {
    let router = App::new(tenants::router()).dev(false).policy(Policy::new().any_host()).router();
    for (path, want) in [
        ("/t/a/x", Some("Tenant")),
        ("/T/a/X/n/y", Some("Tenant")),
        ("/;v/a/n/x", None),
        ("/x%2Fn/a/y", None),
        ("/x%2Fy/a/z", None),
        ("/t/a/.", None),
        ("/t/a//", None),
        ("/t/a/x%2Fy", Some("Tenant")),
        ("/t/a/%2E/x", None),
        ("/t/A/x", None),
    ] {
        let (status, by, _, _) = asked(&router, "PUT", path, &[]).await;
        let want = (if want.is_some() { StatusCode::OK } else { StatusCode::NOT_FOUND }, want.map(str::to_owned));
        assert_eq!((status, by), want, "{path}");
    }
}

#[tokio::test]
async fn a_wide_route_that_corten_checks_holds_a_narrow_relay_s_paths_too() {
    let router = App::new(narrow::router()).dev(false).policy(Policy::new().any_host()).router();
    for (path, want) in [
        ("/", Some("One")),
        ("/Auth/x", Some("Auth")),
        ("/Auth//x", None),
        ("/Auth/x//y", None),
        ("/Auth/x/", Some("Auth")),
        ("/Auth/x%2Fy", Some("Auth")),
        ("/Auth/.", None),
        ("/Auth/%6Fwn/;v", None),
        ("/Auth/%6Fwn/x/end/;v", None),
        ("/Auth/%6Fwn/x/y", Some("Auth")),
        ("/Auth/%6Fwn/x/y/;v/z", None),
        ("/hooks/a/x", Some("Hooks")),
        ("/hooks/a/x%2Fy", Some("Hooks")),
        ("/hooks/;v/x/y", None),
        ("/hooks/;/x/y", None),
        ("/hooks/%2F/x/y", None),
        ("/hooks/%5C/x/y", None),
        ("/pair/a/b", Some("Pair")),
        ("/pair/%5Cb/c", None),
        ("/pair/%2Fb/c", None),
    ] {
        let (status, by, _, _) = asked(&router, "PUT", path, &[]).await;
        let want = (if want.is_some() { StatusCode::OK } else { StatusCode::NOT_FOUND }, want.map(str::to_owned));
        assert_eq!((status, by), want, "{path}");
    }
    // A name that is the text after the parameter alone, once its own parameters are cut.
    let router = App::new(wider::router()).dev(false).policy(Policy::new().any_host()).router();
    for (path, want) in [("/an/x.a", Some("Named")), ("/an/x;y.a", None), ("/an/.a;x.a", None), ("/an/%2Ea;..a", None)] {
        let (status, by, _, _) = asked(&router, "PUT", path, &[]).await;
        let want = (if want.is_some() { StatusCode::OK } else { StatusCode::NOT_FOUND }, want.map(str::to_owned));
        assert_eq!((status, by), want, "{path}");
    }
}

/// Paths in common for a server that takes no account of case, so what stands before the other route would
/// be gone around at the relay's own path, or one of two others would be missing from what a relay is
/// compared with: the app does not start, and says which routes they are.
#[test]
fn an_app_with_the_word_has_no_two_routes_that_are_one_in_lowercase() {
    #[crate::routes]
    mod twice {
        #[route("/Old/{*rest}", any = leave, unchecked_origin)]
        pub struct Old<'a> {
            pub rest: &'a str,
        }

        #[route("/old/{*other}", post = leave)]
        pub struct Hook<'a> {
            pub other: &'a str,
        }
    }
    #[crate::routes]
    mod others {
        #[route("/{*rest}", any = leave, unchecked_origin)]
        pub struct Rest<'a> {
            pub rest: &'a str,
        }

        #[route("/aside", get = own)]
        pub struct Aside;

        #[route("/a/{x}", get = own_at)]
        pub struct One<'a> {
            pub x: &'a str,
        }

        #[route("/A/{*y}", get = own_at)]
        pub struct All<'a> {
            pub y: &'a str,
        }
    }
    #[crate::routes]
    mod dots {
        #[route("/.../{*rest}", any = leave, unchecked_origin)]
        pub struct Dots<'a> {
            pub rest: &'a str,
        }
    }
    #[crate::routes]
    mod checked_dots {
        #[route("/{*rest}", any = leave, unchecked_origin)]
        pub struct Rest<'a> {
            pub rest: &'a str,
        }

        #[route("/a/.../b", get = own)]
        pub struct Dots;
    }
    for (routes, names) in [
        (twice::router(), &["/Old/{*rest}", "/old/{*other}"][..]),
        (others::router(), &["/a/{x}", "/A/{*y}"]),
        (dots::router(), &["/.../{*rest}"]),
        (checked_dots::router(), &["/a/.../b"]),
    ] {
        let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(App::new(routes).dev(false).router())));
        let refused = refused.expect_err(names[0]);
        let refused = refused.downcast_ref::<String>().unwrap();
        assert!(names.iter().all(|name| refused.contains(&format!("{name:?}"))), "{refused}");
    }
}

/// The short way through [`crate::relay::read_again`] is for printable ASCII that nothing reads twice.
#[test]
fn a_plain_path_is_its_own_reading() {
    for c in (0..0x250_u32).filter_map(char::from_u32) {
        let paths = [format!("/a{c}b/"), format!("/{c}/b"), format!("/a/b{c}")];
        for (at, path) in paths.iter().enumerate() {
            let plain = c.is_ascii_graphic() && !matches!(c, '%' | '\\' | ';') && !(c == '.' && at > 0) && !(c == '/' && at == 1);
            let read = crate::relay::read_again(path, false);
            assert_eq!(matches!(read, Some(std::borrow::Cow::Borrowed(_))), plain, "{path:?}");
        }
    }
    // And, name by name, for the paths the models read.
    let is_one = |name: &str| !name.is_empty() && !name.ends_with('.') && !name.contains(['%', '\\', ';', ' ']);
    for path in hard_paths(&["/", "/n/", "/a.b/"], 3).into_iter().chain(short_paths(5)) {
        let names = path[1..].strip_suffix('/').unwrap_or(&path[1..]);
        let plain = path == "/" || names.split('/').all(is_one);
        let read = crate::relay::read_again(&path, false);
        assert_eq!(matches!(read, Some(std::borrow::Cow::Borrowed(_))), plain, "{path:?}");
    }
}

/// Every path of up to `longest` pieces that are mostly plain, some with a capital, a dot or a last `/`.
fn short_paths(longest: usize) -> std::collections::BTreeSet<String> {
    let mut paths = std::collections::BTreeSet::from(["/".to_owned()]);
    let mut last = vec!["/".to_owned()];
    for _ in 0..longest {
        last = last.iter().flat_map(|path| ["/", "a", "n", "N", ".", "/n"].map(|piece| format!("{path}{piece}"))).collect();
        paths.extend(last.iter().cloned());
    }
    paths
}

/// One route or prefix beside the relay that is not read as it is written.
macro_rules! beside_one {
    ($name:ident, $path:tt) => {
        #[crate::routes]
        mod $name {
            #[route("/{*rest}", any = leave, unchecked_origin)]
            pub struct Rest<'a> {
                pub rest: &'a str,
            }

            #[route($path, get = own)]
            pub struct One;
        }
    };
}
beside_one!(one_plain, "/n/a");
beside_one!(one_capital, "/N/a");
beside_one!(one_dot, "/n./a");
beside_one!(one_parameter, "/n;v/a");

macro_rules! area_of_one {
    ($name:ident, $path:tt) => {
        #[crate::routes(area = Area)]
        mod $name {
            #[route($path)]
            pub struct Area;
        }
    };
}
area_of_one!(area_capital, "/N");
area_of_one!(area_dot, "/n.");

/// A relay after a parameter, and a route after one that is read as the relay's in lowercase.
#[crate::routes]
mod one_after {
    #[route("/{tenant}/n/{*rest}", any = leave, unchecked_origin)]
    pub struct Tenant<'a> {
        pub tenant: &'a str,
        pub rest: &'a str,
    }

    #[route("/{tenant}/n/A", get = own_at)]
    pub struct OneAfter<'a> {
        pub tenant: &'a str,
    }
}

/// A path that is its own reading is not looked up again where every route and prefix is its own too. One
/// that is not, a route's or an area's, has every path looked up; and so has a last `/`. What is
/// looked up and what is not agree for each path here, which the relay asserts itself in a debug build.
#[tokio::test]
async fn a_path_that_is_not_looked_up_again_is_answered_as_if_it_were() {
    let app = |routes| App::new(routes).dev(false).policy(Policy::new().any_host());
    let apps = [
        ("plain", app(one_plain::router()), "/n/a/", "/n/n"),
        ("capital", app(one_capital::router()), "/n/a", "/n/n"),
        ("dot", app(one_dot::router()), "/n/a", "/n/n"),
        ("parameter", app(one_parameter::router()), "/n/a", "/n/n"),
        ("area with a capital", app(left_only::router()).area(area_capital::area), "/n/a", "/a/n"),
        ("area with a dot", app(left_only::router()).area(area_dot::area), "/n/a", "/a/n"),
        ("after a parameter", app(one_after::router()), "/a/n/a", "/a/n/n"),
        ("many", beside_app(), "/an/", "/n/n/a"),
        ("areas", left_app(), "/own/", "/a/n"),
    ];
    for (name, app, another_s, its) in apps {
        let router = app.router();
        let (status, by, _, _) = asked(&router, "PUT", another_s, &[]).await;
        assert_eq!((status, by), (StatusCode::NOT_FOUND, None), "{name}: {another_s}");
        let (status, by, _, _) = asked(&router, "PUT", its, &[]).await;
        assert_eq!((status, by.is_some()), (StatusCode::OK, true), "{name}: {its}");
        for path in hard_paths(&["/"], 2).into_iter().chain(short_paths(4)) {
            let (status, _, _, _) = asked(&router, "PUT", &path, &[]).await;
            assert_ne!(status, StatusCode::INTERNAL_SERVER_ERROR, "{name}: {path}");
        }
    }
}

/// A prefix whose own name ends in a dot holds its paths, and those a server on Windows takes for them.
#[tokio::test]
async fn a_prefix_that_ends_in_a_dot_is_another_scope_too() {
    let router = App::new(left::router()).dev(false).policy(Policy::new().any_host()).area(left_dotted::area).router();
    let cases = [
        ("/v1./x", Some("OldDotted")),
        ("/v1./n/x", Some("OldDotted")),
        ("/v1%2E/x", None),
        ("/v1%20/x", None),
        ("/v1/x", None),
        ("/v1x/x", Some("Elsewhere")),
        ("/v1", None),
        ("/v", Some("Elsewhere")),
    ];
    for (path, want) in cases {
        let (_, by, _, _) = asked(&router, "GET", path, &[]).await;
        assert_eq!(by.as_deref(), want, "{path}");
    }
}

/// A path a relay's own pattern matches without the text it writes after its parameter is no route's:
/// an unknown URL, with every stage around its 404, the host check and the middleware among them.
#[tokio::test]
async fn a_path_a_relay_matches_in_part_is_an_unknown_url() {
    let finds = Finds::default();
    let app = || App::new(left::router()).dev(false).error_page(test_error_page, ());
    let router = app().policy(Policy::new().any_host()).middleware(finds.clone()).router();
    for path in ["/files/a.txt", "/files/a", "/files/.zip"] {
        let headers = [("cookie", "session=1"), ("accept", "text/html")];
        let (status, by, headers, body) = asked(&router, "GET", path, &headers).await;
        assert_eq!((status, by), (StatusCode::NOT_FOUND, None), "{path}");
        assert!(body.contains("Not found") && headers.contains_key("content-security-policy"), "{path}: {headers:?}");
        assert_eq!(finds.0.lock().unwrap().split_off(0), ["middleware of none: cookie"], "{path}");
        let (status, _, _, _) = asked(&router, "POST", path, ANOTHER).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
        finds.0.lock().unwrap().clear();
    }
    let router = app().policy(Policy::new().host("elsewhere.example")).router();
    for path in ["/files/a.txt", "/files/a.zip", "/x", "/n/../x"] {
        let (status, _, _, _) = asked(&router, "GET", path, &[]).await;
        assert_eq!(status, StatusCode::MISDIRECTED_REQUEST, "{path}");
    }
}

/// A path whose decoded bytes are not text has no `Params` to give, which a route with a catch-all
/// takes: a 400 with the word as without it.
#[tokio::test]
async fn a_path_that_is_not_text_is_no_relay_s_to_pass_on() {
    let router = left_app().router();
    for path in ["/caf%E9", "/checked/caf%E9"] {
        let (status, by, _, _) = asked(&router, "GET", path, &[]).await;
        assert_eq!((status, by), (StatusCode::BAD_REQUEST, None), "{path}");
    }
}

/// How a server may read a path: the choices that differ between those there are.
#[derive(Clone, Copy, Debug)]
struct Reader {
    /// `;` and what follows it in a segment is cut, before the path is decoded, and after.
    cuts_as_sent: bool,
    cuts_as_decoded: bool,
    /// A `\` as sent is a `/` (an HTTP client that writes the address as a URL does this), and a
    /// decoded one.
    backslash_as_sent: bool,
    backslash_as_decoded: bool,
    /// A decoded slash (and `\`, where that is one) ends a segment, and is not text of it.
    decoded_slashes: bool,
    drops_empty: bool,
    dots: Dots,
    ends: Ends,
    /// What it has read is read once more, by it or by the server it passes it on to.
    twice: bool,
    /// Its routes have no case.
    folds: bool,
    /// A `%` that begins no escape is left out, and is not text.
    drops_unfinished: bool,
}

/// Where `.` and `..` segments are resolved.
#[derive(Clone, Copy, Debug)]
enum Dots {
    Never,
    /// Before all else, `%2e` one too: an HTTP client.
    AsSent,
    /// Once decoded, before parameters are cut there, and after.
    BeforeCutting,
    AfterCutting,
}

/// What becomes of the dots and spaces a segment ends in, as Windows reads the name of a file.
#[derive(Clone, Copy, Debug)]
enum Ends {
    Kept,
    /// Left off, so that a name of nothing else is empty.
    Dropped,
    /// Left off, and a name of nothing else with two dots or more is `..`.
    DroppedToDots,
}

impl Reader {
    /// Those that may read `path` in ways of their own: a choice that nothing in it is for is not made,
    /// since the reader without it reads `path` alike.
    fn every(path: &str) -> Vec<Reader> {
        // `%25` makes an escape of what follows it, once it is decoded.
        let decoded = path.replace("%25", "%");
        let has = |pieces: &[&str]| pieces.iter().any(|piece| path.contains(piece) || decoded.contains(piece));
        let made = [
            has(&[";", "%3B"]),
            has(&[";", "%3B"]),
            has(&["\\", "%5C"]),
            has(&["\\", "%5C"]),
            has(&["\\", "%5C", "%2F"]),
            true,
            has(&["\\", "%", ";", "."]),
            // The app's own routes may have a capital where the path has none.
            true,
            is_unfinished(path),
        ];
        let dots = [Dots::Never, Dots::AsSent, Dots::BeforeCutting, Dots::AfterCutting];
        let dots = if has(&[".", "%2E"]) { &dots[..] } else { &dots[..1] };
        let ends = [Ends::Kept, Ends::Dropped, Ends::DroppedToDots];
        let ends = if has(&[".", "%2E", "%20"]) { &ends[..] } else { &ends[..1] };
        let mut readers = Vec::new();
        for bits in 0..512_u16 {
            let is = |bit: usize| bits & 1 << bit != 0;
            if (0..made.len()).any(|bit| is(bit) && !made[bit]) {
                continue;
            }
            for &dots in dots {
                for &ends in ends {
                    readers.push(Reader {
                        cuts_as_sent: is(0),
                        cuts_as_decoded: is(1),
                        backslash_as_sent: is(2),
                        backslash_as_decoded: is(3),
                        decoded_slashes: is(4),
                        drops_empty: is(5),
                        twice: is(6),
                        folds: is(7),
                        drops_unfinished: is(8),
                        dots,
                        ends,
                    });
                }
            }
        }
        readers
    }

    fn reads(self, path: &str) -> Vec<String> {
        let mut read = match self.drops_unfinished {
            true => self.reads_once(&whole_escapes(path)),
            false => self.reads_once(path),
        };
        if self.twice {
            read = self.reads_once(&format!("/{}", read.join("/")));
        }
        if self.folds {
            read.iter_mut().for_each(|segment| segment.make_ascii_lowercase());
        }
        read
    }

    /// The segments of `path`, each decoded once.
    fn reads_once(self, path: &str) -> Vec<String> {
        let mut segments: Vec<String> =
            path[1..].split(|c| c == '/' || c == '\\' && self.backslash_as_sent).map(str::to_owned).collect();
        if let Dots::AsSent = self.dots {
            resolve(&mut segments, |segment| segment.replace("%2E", "."));
        }
        if self.cuts_as_sent {
            cut(&mut segments);
        }
        let ends = |c| self.decoded_slashes && (c == '/' || c == '\\' && self.backslash_as_decoded);
        let read = segments.iter().map(|segment| decoded(segment));
        segments = read.flat_map(|segment| segment.split(ends).map(str::to_owned).collect::<Vec<_>>()).collect();
        self.trim(&mut segments);
        if let Dots::BeforeCutting = self.dots {
            resolve(&mut segments, str::to_owned);
        }
        if self.cuts_as_decoded {
            cut(&mut segments);
            self.trim(&mut segments);
        }
        if let Dots::AfterCutting = self.dots {
            resolve(&mut segments, str::to_owned);
        }
        if let Ends::DroppedToDots = self.ends {
            resolve(&mut segments, str::to_owned);
        }
        if self.drops_empty {
            segments.retain(|segment| !segment.is_empty());
        }
        segments
    }

    fn trim(self, segments: &mut [String]) {
        for segment in segments {
            let kept = segment.trim_end_matches(['.', ' ']).len();
            match (self.ends, segment.matches('.').count()) {
                (Ends::Kept, _) => (),
                // The one name of dots that every server reads alike.
                (Ends::Dropped | Ends::DroppedToDots, _) if segment == "." => (),
                (Ends::DroppedToDots, 2..) if kept == 0 => *segment = "..".to_owned(),
                (Ends::Dropped | Ends::DroppedToDots, _) => segment.truncate(kept),
            }
        }
    }
}

/// `text` percent-decoded once.
fn decoded(text: &str) -> String {
    let mut pieces = text.split('%');
    let mut read = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        match piece.get(..2).filter(|digits| digits.bytes().all(|digit| digit.is_ascii_hexdigit())) {
            Some(digits) => {
                read.push(char::from(u8::from_str_radix(digits, 16).unwrap()));
                read.push_str(&piece[2..]);
            }
            None => read.extend(["%", piece]),
        }
    }
    read
}

/// `path` without each `%` that begins no escape.
fn whole_escapes(path: &str) -> String {
    let begins = |at: usize| path.as_bytes().get(at + 1..at + 3).is_some_and(|digits| digits.iter().all(u8::is_ascii_hexdigit));
    path.char_indices().filter(|&(at, c)| c != '%' || begins(at)).map(|(_, c)| c).collect()
}

fn is_unfinished(path: &str) -> bool {
    whole_escapes(path) != path
}

fn cut(segments: &mut [String]) {
    for segment in segments {
        segment.truncate(segment.find(';').unwrap_or(segment.len()));
    }
}

fn resolve(segments: &mut Vec<String>, read: impl Fn(&str) -> String) {
    let mut kept: Vec<String> = Vec::new();
    for segment in segments.drain(..) {
        match read(&segment).as_str() {
            "." => (),
            ".." => drop(kept.pop()),
            _ => kept.push(segment),
        }
    }
    *segments = kept;
}

/// Whether a catch-all matches `rest`: one byte or more after its slash.
fn is_some(rest: &[&str]) -> bool {
    !matches!(rest, [] | [""])
}

/// The route of [`left_app`] at the path of `segments`, among those a path of [`PIECES`] can be.
fn left_at(segments: &[&str], _: bool) -> Option<&'static str> {
    match segments {
        ["n", "n", ..] => None,
        ["n", rest @ ..] => is_some(rest).then_some("OldDesk"),
        rest => is_some(rest).then_some("Elsewhere"),
    }
}

/// The route of [`beside_app`] there, by hand and not by a matcher.
fn beside_at(segments: &[&str], _: bool) -> Option<&'static str> {
    match segments {
        ["n", "n", rest @ ..] if is_some(rest) => Some("InN"),
        ["n", rest @ ..] if is_some(rest) => Some("Hook"),
        ["a", id] if !id.is_empty() => Some("Checked"),
        ["a", id, "n"] if !id.is_empty() => Some("OwnInA"),
        ["a", id, rest @ ..] if !id.is_empty() && is_some(rest) => Some("InA"),
        ["an"] => Some("An"),
        rest => is_some(rest).then_some("Rest"),
    }
}

/// The route of [`tenants`] there.
fn tenants_at(segments: &[&str], _: bool) -> Option<&'static str> {
    match segments {
        ["", ..] => None,
        [_, "a", rest @ ..] if is_some(rest) => Some("Tenant"),
        [_, "n", rest @ ..] if is_some(rest) => Some("TenantHook"),
        [_, "a"] => Some("OwnTenant"),
        _ => None,
    }
}

/// The route of [`wider`] there.
fn wider_at(segments: &[&str], _: bool) -> Option<&'static str> {
    match segments {
        ["n", id, rest @ ..] if !id.is_empty() && is_some(rest) => Some("AfterOne"),
        ["a", x, y] if !x.is_empty() && !y.is_empty() => Some("OfTwo"),
        ["an", name] if !name.is_empty() => (name.len() > 2 && name.ends_with(".a")).then_some("Named"),
        rest => is_some(rest).then_some("Wide"),
    }
}

/// The route of [`between`] there, its routes' text in lowercase for a server that `folds` case.
fn between_at(segments: &[&str], folds: bool) -> Option<&'static str> {
    let capital = if folds { "n" } else { "N" };
    match segments {
        [first, second] if *first == capital && *second == capital => Some("Capitals"),
        [first, "a", rest @ ..] if *first == capital && is_some(rest) => Some("UnderCapital"),
        ["a", "n", id, rest @ ..] if !id.is_empty() && is_some(rest) => Some("Below"),
        ["a", rest @ ..] if is_some(rest) => Some("Middle"),
        ["n", id] if !id.is_empty() => Some("OneOfN"),
        ["n", id, "a", rest @ ..] if !id.is_empty() && is_some(rest) => Some("UnderN"),
        rest => is_some(rest).then_some("Top"),
    }
}

/// The spellings the guide says a relay with the word answers with a 404 wherever they are.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Named {
    Backslash,
    /// `..`, and every other name of dots and spaces alone but `.`.
    Dots,
    SlashAfterSemicolon,
    /// A `%` without two digits after it.
    Unfinished,
    /// A `%25` before two digits among them, which a server that decodes once reads as text.
    EscapedStill,
    /// An empty segment, a `.`, one of parameters alone or an encoded `\`.
    ForSome,
}

fn named(path: &str) -> Option<Named> {
    if path.contains('\\') {
        return Some(Named::Backslash);
    }
    if is_unfinished(path) {
        return Some(Named::Unfinished);
    }
    let segments: Vec<String> = path.split('/').map(decoded).collect();
    let of_nothing = |name: &str| {
        let name = name.split(';').next().unwrap();
        !matches!(name, "" | ".") && name.chars().all(|c| c == '.' || c == ' ')
    };
    if segments.iter().any(|segment| segment.split(['/', '\\']).any(of_nothing)) {
        return Some(Named::Dots);
    }
    if segments.iter().any(|segment| segment.split_once(';').is_some_and(|(_, rest)| rest.contains(['/', '\\']))) {
        return Some(Named::SlashAfterSemicolon);
    }
    if segments.iter().any(|segment| decoded(segment) != *segment) {
        return Some(Named::EscapedStill);
    }
    let inner = segments[1..segments.len() - usize::from(path.ends_with('/'))].join("/");
    let for_some = |name: &str| matches!(name.split(';').next().unwrap(), "" | ".");
    (inner.contains('\\') || inner.split('/').any(for_some)).then_some(Named::ForSome)
}

// `%25` makes an escape of the digits after it, so some are among the pieces. A slash after a `;`
// takes four to lead elsewhere, and the first eight are enough for it.
const PIECES: [&str; 19] =
    ["/", ";", "a", "%2F", "%5C", "%2E", "/n", "..", "\\", ".", "%3B", "n", "%25", "%20", "2E", "2F", "6E", "N", "%"];

/// Every path of one of `starts` and up to `longest` of [`PIECES`], or one more of the first eight.
fn hard_paths(starts: &[&str], longest: usize) -> std::collections::BTreeSet<String> {
    let starts: Vec<String> = starts.iter().map(|&start| start.to_owned()).collect();
    let mut paths: std::collections::BTreeSet<String> = starts.iter().cloned().collect();
    for (pieces, longest) in [(&PIECES[..], longest), (&PIECES[..8], longest + 1)] {
        paths.extend(paths_of(&starts, pieces, longest));
    }
    paths
}

/// Every path of one of `starts` and one to `longest` of `pieces`.
fn paths_of(starts: &[String], pieces: &[&str], longest: usize) -> Vec<String> {
    let (mut paths, mut last) = (Vec::new(), starts.to_vec());
    for _ in 0..longest {
        last = last.iter().flat_map(|path| pieces.iter().map(move |piece| format!("{path}{piece}"))).collect();
        paths.extend(last.iter().cloned());
    }
    paths
}

/// Asks for each of `paths` and has a server of every kind read it: one that a relay with the word passes
/// on is the path of that relay's route for each of them, by `route_at`, and of no route that Corten
/// checks without the `/` it ends in. What is refused though all of them agree has one of the spellings
/// the guide names, so what the rule costs is known.
async fn no_server_reads_a_path_passed_on_as_another_s(
    router: Router,
    paths: std::collections::BTreeSet<String>,
    route_at: fn(&[&str], bool) -> Option<&'static str>,
) {
    let says = [
        "Elsewhere",
        "OldDesk",
        "Rest",
        "InN",
        "InA",
        "Tenant",
        "AfterOne",
        "OfTwo",
        "Named",
        "Top",
        "Below",
        "UnderN",
        "UnderCapital",
    ];
    let is_its = |segments: &[&str], folds: bool, route: Option<&str>| {
        let before = segments.split_last().filter(|(last, _)| last.is_empty());
        let shorter = before.and_then(|(_, before)| route_at(before, folds));
        route_at(segments, folds) == route && shorter.is_none_or(|route| says.contains(&route))
    };
    let (mut passed, mut refused) = (0, 0);
    let mut agreed = std::collections::BTreeMap::<Option<Named>, usize>::new();
    for (path, method) in paths.iter().zip(["GET", "PUT", "PROPFIND"].into_iter().cycle()) {
        let sent = route_at(&path[1..].split('/').collect::<Vec<_>>(), false);
        if sent.is_some_and(|route| !says.contains(&route)) {
            continue;
        }
        let readers = Reader::every(path);
        let (status, by, _, _) = asked(&router, method, path, &[]).await;
        if by.is_some() {
            passed += 1;
            assert_eq!(named(path), None, "{path} is passed on");
            for reader in readers {
                let read = reader.reads(path);
                let segments: Vec<&str> = read.iter().map(String::as_str).collect();
                assert!(is_its(&segments, reader.folds, by.as_deref()), "{path}, by {by:?}, is read as {read:?} by {reader:?}");
            }
            continue;
        }
        // Bytes that are not text are a relay's 400, with the word or without.
        if status == StatusCode::BAD_REQUEST && !decoded(path).is_ascii() {
            continue;
        }
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        refused += 1;
        let agrees = |reader: &Reader| {
            let read = reader.reads(path);
            is_its(&read.iter().map(String::as_str).collect::<Vec<_>>(), reader.folds, sent)
        };
        if sent.is_some() && readers.iter().all(agrees) {
            *agreed.entry(named(path)).or_default() += 1;
            assert!(named(path).is_some(), "{path} is refused, and every server reads it as {sent:?}'s");
        }
    }
    let readers = Reader::every(&PIECES.concat()).len();
    eprintln!(
        "{} paths, {readers} readers: {passed} passed on, {refused} refused, of them read alike by all {agreed:?}",
        paths.len()
    );
    assert!(passed > 1000 && refused > 1000, "both kinds are among them");
}

#[tokio::test]
async fn no_server_reads_a_path_passed_on_in_another_scope() {
    no_server_reads_a_path_passed_on_as_another_s(left_app().router(), hard_paths(&["/", "/n/"], 3), left_at).await;
}

#[tokio::test]
async fn no_server_reads_a_path_passed_on_as_another_route_s() {
    let mut paths = hard_paths(&["/"], 3);
    paths.extend(hard_paths(&["/n/", "/a/", "/a%2F"], 2));
    no_server_reads_a_path_passed_on_as_another_s(beside_app().router(), paths, beside_at).await;
}

#[tokio::test]
async fn no_server_reads_a_path_passed_on_as_another_route_s_after_a_parameter() {
    let router = App::new(tenants::router()).dev(false).policy(Policy::new().any_host()).router();
    let mut paths = hard_paths(&["/a/a/"], 3);
    paths.extend(hard_paths(&["/n/a/", "/;/a/", "/a%2Fn/a/"], 2));
    no_server_reads_a_path_passed_on_as_another_s(router, paths, tenants_at).await;
}

#[tokio::test]
async fn no_server_reads_a_path_passed_on_as_a_wider_route_s() {
    let router = App::new(wider::router()).dev(false).policy(Policy::new().any_host()).router();
    let mut paths = hard_paths(&["/n/", "/a/", "/an/"], 3);
    paths.extend(hard_paths(&["/n/a/", "/n/a/a", "/a/a/a", "/a/n/n"], 2));
    // Four pieces around the text after a parameter: a name that is that text alone once it is read.
    paths.extend(paths_of(&["/an/".to_owned()], &[";", ".a", ".", "%2E", "a"], 4));
    no_server_reads_a_path_passed_on_as_another_s(router, paths, wider_at).await;
}

#[tokio::test]
async fn no_server_reads_a_path_passed_on_as_a_route_s_above_or_below() {
    let router = App::new(between::router()).dev(false).policy(Policy::new().any_host()).router();
    let mut paths = hard_paths(&["/"], 3);
    paths.extend(hard_paths(&["/a/n/", "/n/a/", "/N/", "/N/a/"], 2));
    no_server_reads_a_path_passed_on_as_another_s(router, paths, between_at).await;
}

/// Notes which of what says who is asking a request has, as the app's own code finds it.
#[derive(Clone, Default)]
struct Finds(Arc<Mutex<Vec<String>>>);

impl Finds {
    fn note(&self, at: &str, headers: &http::HeaderMap) {
        let names = names(headers).into_iter().filter(|name| *name != "host" && *name != "accept");
        self.0.lock().unwrap().push(format!("{at}: {}", names.collect::<Vec<_>>().join(" ")));
    }
}

impl crate::Middleware for Finds {
    async fn call(&self, req: Request, next: impl crate::Next) -> crate::response::Response {
        let route = req.extensions().get::<crate::router::MatchedPath>().map_or("none", |path| path.as_str());
        self.note(&format!("middleware of {route}"), req.headers());
        next.run(req).await
    }
}

/// The app's own code before the handler finds no one asking and no other path or method; the
/// handler has the visitor's cookies and credentials as they were sent.
#[tokio::test]
async fn nothing_but_the_handler_of_a_relay_with_the_word_finds_who_is_asking() {
    let finds = Finds::default();
    let router = left_app().middleware(finds.clone()).router();
    // Each in both spellings: a server that reads the headers as CGI variables takes one for the other.
    let another = [
        "x-original-url",
        "x-original-uri",
        "x-rewrite-url",
        "x-envoy-original-path",
        "x-http-method-override",
        "x-http-method",
        "x-method-override",
    ];
    let spelled = another.map(|name| name.replace('-', "_"));
    let mixed = another.map(|name| name.replacen('-', "_", 1));
    let mut headers = vec![
        ("cookie", "session=1"),
        ("cookie", "b=2"),
        ("authorization", "Bearer visitor"),
        ("proxy-authorization", "Basic x"),
        ("proxy_authorization", "Basic x"),
        ("x-original-url-of", "kept"),
    ];
    headers.extend(another.into_iter().chain(spelled.iter().chain(&mixed).map(String::as_str)).map(|name| (name, "/n/x")));
    let (status, by, _, body) = asked(&router, "POST", "/x", &headers).await;
    assert_eq!((status, by.as_deref()), (StatusCode::OK, Some("Elsewhere")));
    assert_eq!(finds.0.lock().unwrap().split_off(0), ["middleware of /{*rest}: x-original-url-of"]);
    let mut lines: Vec<&str> = body.lines().skip(1).collect();
    lines.sort_unstable();
    assert_eq!(lines, ["authorization: Bearer visitor", "cookie: session=1; b=2", "x-original-url-of: kept"]);
    // A path it leaves to a 404 is an unknown URL's, whose middleware finds what it always does.
    let (status, _, _, _) = asked(&router, "POST", "/%6E/x", &headers[..3]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(finds.0.lock().unwrap().split_off(0), ["middleware of none: authorization cookie"]);
    // Beside it, a relay without the word is as it was.
    let (_, by, _, _) = asked(&router, "POST", "/checked/x", &headers[..3]).await;
    assert_eq!(by.as_deref(), Some("Checked"));
    assert_eq!(finds.0.lock().unwrap().split_off(0), ["middleware of /checked/{*rest}: authorization cookie"]);
}

/// A read is the visitor's to the app's code, as on every route, since Corten checks the site of none;
/// what names another path or method is off it all the same.
#[tokio::test]
async fn the_app_finds_who_is_asking_on_a_read() {
    let finds = Finds::default();
    let router = left_app().middleware(finds.clone()).router();
    let mut headers = ANOTHER.to_vec();
    headers.extend([
        ("cookie", "session=1"),
        ("cookie", "b=2"),
        ("authorization", "Bearer visitor"),
        ("proxy_authorization", "Basic x"),
        ("x-http-method-override", "DELETE"),
    ]);
    for method in ["GET", "HEAD", "OPTIONS"] {
        let (status, by, _, body) = asked(&router, method, "/x", &headers).await;
        assert_eq!((status, by.as_deref()), (StatusCode::OK, Some("Elsewhere")), "{method}");
        let found = finds.0.lock().unwrap().split_off(0);
        assert_eq!(found, ["middleware of /{*rest}: authorization cookie origin sec-fetch-site"], "{method}");
        let passed = ["cookie: session=1; b=2\n", "authorization: Bearer visitor\n"].map(|line| body.contains(line));
        assert_eq!(passed, [method != "HEAD"; 2], "{method}: {body}");
    }
}

/// What is held is decided by the method the relay had the request with, and given back whatever a
/// middleware has made of the method since. A write it makes a read is still the visitor's to the server
/// behind, and no one's to the app; a read it makes a write goes on with the visitor, as it does on a relay
/// without the word, whose check has let the read by.
#[tokio::test]
async fn a_middleware_that_changes_the_method_loses_no_visitor() {
    let mut headers = vec![("cookie", "session=1"), ("authorization", "Bearer visitor")];
    for (sent, turned, finds_visitor) in
        [("POST", Method::GET, false), ("GET", Method::POST, true), ("DELETE", Method::PATCH, false)]
    {
        let finds = Finds::default();
        let router = left_app().middleware((Meddles::Turns(turned.clone()), finds.clone())).router();
        // The relay without the word refuses another site's write before the middleware, and no read.
        for (from, checked) in [(&[][..], 200), (ANOTHER, if finds_visitor { 200 } else { 403 })] {
            headers.truncate(2);
            headers.extend(from);
            for (path, name, want) in [("/x", "Elsewhere", 200), ("/checked/x", "Checked", checked)] {
                let at = format!("{sent} as {turned} {path} {from:?}");
                let (status, by, _, body) = asked(&router, sent, path, &headers).await;
                assert_eq!((status.as_u16(), by.as_deref()), (want, (want == 200).then_some(name)), "{at}");
                let found = finds.0.lock().unwrap().split_off(0);
                if want == 200 {
                    assert!(body.starts_with(&format!("{name} {turned} {path}\n")), "{at}: {body}");
                    assert!(
                        body.contains("cookie: session=1\n") && body.contains("authorization: Bearer visitor\n"),
                        "{at}: {body}"
                    );
                    assert_eq!(found[0].contains("authorization cookie"), finds_visitor || name == "Checked", "{at}: {found:?}");
                }
            }
        }
    }
}

#[crate::routes]
mod fails {
    #[route("/{*rest}", any = fail, unchecked_origin)]
    pub struct Fails<'a> {
        pub rest: &'a str,
    }
    #[route("/checked/{*rest}", any = fail)]
    pub struct FailsChecked<'a> {
        pub rest: &'a str,
    }
}

/// An error page drawn for a failed write to a relay with the word finds no one either; for a read, the
/// visitor, as on any route.
#[tokio::test]
async fn the_error_page_of_a_relay_with_the_word_finds_no_one() {
    let router = App::new(fails::router()).dev(false).policy(Policy::new().any_host()).error_page(test_error_page, ()).router();
    let headers = [("cookie", "viewer=Ada"), ("accept", "text/html")];
    let (status, _, _, body) = asked(&router, "GET", "/checked/x", &headers).await;
    assert_eq!((status, body.contains("Signed in as Ada")), (StatusCode::BAD_GATEWAY, true), "{body}");
    for (method, finds) in [("POST", false), ("PROPFIND", false), ("GET", true)] {
        let (status, _, _, body) = asked(&router, method, "/x", &headers).await;
        assert_eq!((status, body.contains("Signed in as Ada")), (StatusCode::BAD_GATEWAY, finds), "{method}: {body}");
        assert_eq!(body.contains("Signed in"), finds, "{method}: {body}");
    }
}

async fn fail<R: crate::route::FromUrl>(_: crate::Params<R>, request: RelayRequest) -> crate::Result<Relay> {
    assert_eq!(request.headers["cookie"], "viewer=Ada");
    Err(crate::Error::new("the old server is down").with_status(StatusCode::BAD_GATEWAY))
}

/// Writes a line of its own, gives the handler a request without the old one's extensions, or says
/// of every answer that a shared cache may keep it.
enum Meddles {
    Writes(&'static str, &'static str),
    Forgets,
    Shares,
    /// Gives the handler the request with another method.
    Turns(Method),
}

impl crate::Middleware for Meddles {
    async fn call(&self, mut req: Request, next: impl crate::Next) -> crate::response::Response {
        match self {
            Meddles::Shares => {
                let mut answer = next.run(req).await;
                answer.headers_mut().insert("cache-control", HeaderValue::from_static("public, max-age=60"));
                return answer;
            }
            Meddles::Turns(method) => *req.method_mut() = method.clone(),
            Meddles::Writes(name, value) => {
                req.headers_mut().insert(*name, HeaderValue::from_static(value));
            }
            Meddles::Forgets => {
                let signal = req.extensions().get::<crate::Signal>().cloned();
                req.extensions_mut().clear();
                req.extensions_mut().extend(
                    signal
                        .map(|signal| {
                            let mut kept = http::Extensions::new();
                            kept.insert(signal);
                            kept
                        })
                        .unwrap_or_default(),
                );
            }
        }
        next.run(req).await
    }
}

/// A line the app writes wins over the visitor's of that name, the whole of it, and the other's
/// stays the visitor's.
#[tokio::test]
async fn the_app_s_own_credentials_replace_the_visitor_s() {
    let sent = [("cookie", "session=1"), ("cookie", "b=2"), ("authorization", "Bearer visitor")];
    for (name, value, want) in [
        ("authorization", "Bearer app", ["authorization: Bearer app", "cookie: session=1; b=2"]),
        ("cookie", "app=1", ["authorization: Bearer visitor", "cookie: app=1"]),
    ] {
        let router = left_app().middleware(Meddles::Writes(name, value)).router();
        let (_, _, _, body) = asked(&router, "POST", "/x", &sent).await;
        let mut lines: Vec<&str> = body.lines().skip(1).collect();
        lines.sort_unstable();
        assert_eq!(lines, want);
    }
}

/// A request that lost what the stage held is the app's fault and says so: it never goes on as one
/// nobody is asking.
#[cfg(feature = "log")]
#[test]
fn a_request_that_lost_who_is_asking_is_not_passed_on() {
    let lines = Lines(Arc::default());
    let _logs = log_to(&lines);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let router = left_app().middleware(Meddles::Forgets).router();
    let (status, by, headers, _) = runtime.block_on(asked(&router, "POST", "/x", &[("cookie", "session=1")]));
    assert_eq!((status, by), (StatusCode::INTERNAL_SERVER_ERROR, None));
    assert!(headers["cache-control"].to_str().unwrap().starts_with("private"), "{headers:?}");
    let log = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("without what its stage put in the request's extensions"), "{log}");
}

/// What a relay with the word refuses is never shared, whatever a middleware says of its answers.
#[tokio::test]
async fn a_refusal_of_a_relay_with_the_word_is_never_shared() {
    let shares = left_app().middleware(Meddles::Shares).router();
    let forgets = left_app().middleware((Meddles::Shares, Meddles::Forgets)).router();
    for (router, method, path, want) in [
        (&shares, "PURGE", "/x", 405),
        (&shares, "GET", "/%6E/x", 404),
        (&shares, "GET", "/a/../b", 404),
        (&forgets, "GET", "/x", 500),
    ] {
        let request = Request::builder().method(method).uri(path).body(Body::empty()).unwrap();
        let answer = router.clone().oneshot(request).await.unwrap();
        assert_eq!(answer.status().as_u16(), want, "{method} {path}");
        let headers = answer.headers();
        assert!(headers["cache-control"].to_str().unwrap().starts_with("private"), "{method} {path}: {headers:?}");
        // The error page is drawn in its place, so its header alone does not show the mark, which an
        // app's own error page and another app that relays this answer are settled by.
        assert!(answer.extensions().get::<crate::cache::Unshared>().is_some(), "{method} {path}: not marked");
    }
    let (_, _, headers, _) = asked(&shares, "GET", "/x", &[]).await;
    assert_eq!(headers["cache-control"], "public, max-age=60", "what it passes on is the middleware's to say");
}

/// `Connection` cannot take away what the server behind tells another site's write by.
#[tokio::test]
async fn connection_does_not_name_the_same_origin_check_s_headers_away() {
    let router = left_app().router();
    let mut headers = ANOTHER.to_vec();
    headers.extend([
        ("connection", "origin, Sec-Fetch-Site, sec-fetch-mode, x-gone"),
        ("sec-fetch-mode", "cors"),
        ("x-gone", "1"),
    ]);
    for (path, method) in [("/x", "POST"), ("/checked/x", "GET")] {
        let (status, by, _, body) = asked(&router, method, path, &headers).await;
        assert_eq!((status, by.is_some()), (StatusCode::OK, true), "{path}");
        let mut lines: Vec<&str> = body.lines().skip(1).collect();
        lines.sort_unstable();
        assert_eq!(lines, ["origin: https://another.example", "sec-fetch-mode: cors", "sec-fetch-site: cross-site"], "{path}");
    }
}

/// The word serves a list of methods, and any other is a 405 that names them.
#[tokio::test]
async fn a_relay_with_the_word_serves_a_list_of_methods() {
    let router = left_app().router();
    let served = "GET,HEAD,POST,PUT,PATCH,DELETE,OPTIONS,QUERY,PROPFIND,PROPPATCH,MKCOL,COPY,MOVE,LOCK,UNLOCK,REPORT";
    for method in served.split(',') {
        let (status, by, _, _) = asked(&router, method, "/x", ANOTHER).await;
        assert_eq!((status, by.as_deref()), (StatusCode::OK, Some("Elsewhere")), "{method}");
    }
    let alone = || App::new(left_only::router()).dev(false).policy(Policy::new().any_host());
    for app in [left_app(), alone()] {
        let router = app.router();
        for method in ["TRACE", "CONNECT", "PURGE", "get", "SEARCH"] {
            let (status, by, headers, _) = asked(&router, method, "/x", &[("cookie", "session=1")]).await;
            assert_eq!((status, by), (StatusCode::METHOD_NOT_ALLOWED, None), "{method}");
            assert_eq!(headers["allow"], served, "{method}");
            assert!(headers["cache-control"].to_str().unwrap().starts_with("private"), "{headers:?}");
        }
    }
    // Such an app knows every method, as one with any other relay does: none is a 501.
    let router = alone().router();
    let (status, _, headers, _) = asked(&router, "OPTIONS", "*", &[]).await;
    assert_eq!(
        (status, &headers["allow"]),
        (StatusCode::NO_CONTENT, &"GET,HEAD,POST,PUT,DELETE,PATCH,OPTIONS,TRACE,CONNECT".parse().unwrap())
    );
    for method in ["PROPFIND", "DELETE", "TRACE", "PURGE"] {
        assert_eq!(asked(&router, method, "/own", &[]).await.0, StatusCode::METHOD_NOT_ALLOWED, "{method}");
    }
}

#[crate::routes]
mod left_only {
    #[route("/{*rest}", any = leave, unchecked_origin)]
    pub struct Alone<'a> {
        pub rest: &'a str,
    }

    #[route("/own", get = own)]
    pub struct AloneOwn;
}

/// What a server says of keeping its answer goes out as from a relay without the word, and never
/// widened: the visitor the stages did not see is the one it was made for.
#[tokio::test]
async fn a_relay_s_answer_is_cached_alike_with_the_word_and_without() {
    let router = left_app().router();
    let sent = [("cookie", "session=1"), ("authorization", "Bearer visitor")];
    for query in
        ["", "?cache-control=public,max-age=60", "?cache-control=no-store", "?cache-control=max-age=60", "?set-cookie=a=1"]
    {
        for headers in [&sent[..], &[]] {
            let (_, by, with, _) = asked(&router, "GET", &format!("/x{query}"), headers).await;
            let (_, also, without, _) = asked(&router, "GET", &format!("/checked/x{query}"), headers).await;
            assert_eq!((by.as_deref(), also.as_deref()), (Some("Elsewhere"), Some("Checked")));
            for name in ["cache-control", "vary", "etag", "set-cookie"] {
                let of = |headers: &http::HeaderMap| headers.get_all(name).iter().cloned().collect::<Vec<_>>();
                assert_eq!(of(&with), of(&without), "{name} of {query:?} for {headers:?}");
            }
        }
    }
}

/// The access log names the route of a request it passed on, and none for one it left to a `404`.
#[cfg(feature = "log")]
#[test]
fn the_access_log_names_no_relay_for_a_path_it_does_not_answer() {
    let lines = Lines(Arc::default());
    let _logs = log_to(&lines);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let router = left_app().access_log(true).router();
    let paths = [
        ("/x", Some("/{*rest}")),
        ("/%6E/x", None),
        ("/n/x", Some("/n/{*rest}")),
        ("/n/n/x", None),
        ("/x/../y", None),
        ("/corten/none", None),
        ("/checked/%6E", Some("/checked/{*rest}")),
        ("/%63hecked/x", None),
        ("/files/a.txt", None),
        ("/files/a.zip", Some("/files/{name}.zip")),
        ("//own", None),
    ];
    for (path, _) in paths {
        runtime.block_on(asked(&router, "GET", path, &[]));
    }
    let log = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    let named: Vec<Option<&str>> = (log.lines().filter(|line| line.contains("corten::access")))
        .map(|line| line.split_once(" route=\"").and_then(|(_, rest)| rest.split('"').next()))
        .collect();
    assert_eq!(named, paths.map(|(_, route)| route), "{log}");
}

#[crate::routes]
mod outside {
    #[route("/n/old/{*rest}", any = leave, unchecked_origin)]
    pub struct Outside<'a> {
        pub rest: &'a str,
    }
}

/// The route may match other scopes' paths, which it leaves to them, but it is written in its own.
#[test]
#[should_panic(
    expected = "says unchecked_origin and is declared in the app's routes, but its path is under the module of \"/n\""
)]
fn a_relay_with_the_word_declared_outside_its_area_is_refused_at_startup() {
    let _ = App::new(outside::router()).area(left_desk::area).router();
}

#[crate::routes]
mod health {
    #[route("/health/live", any = leave_one, unchecked_origin)]
    pub struct Health;
}

/// One path of Corten's own is not a relay's to answer.
#[test]
#[should_panic(expected = "says unchecked_origin and can answer at \"/health/live\"")]
fn a_relay_with_the_word_at_a_path_of_corten_s_own_is_refused_at_startup() {
    let _ = App::new(health::router()).router();
}

async fn leave_one(_: RelayRequest) -> Relay {
    let headers = http::HeaderMap::from_iter([(http::HeaderName::from_static("x-asked"), HeaderValue::from_static("One"))]);
    Relay::new(StatusCode::OK, headers, Body::empty())
}

#[test]
#[should_panic(expected = "unchecked_origin, which goes with any = .., the route's only handler")]
fn a_route_with_another_handler_does_not_say_unchecked_origin() {
    let _: crate::Methods = crate::Methods::reads(crate::router::get(own)).__unchecked_origin();
}
