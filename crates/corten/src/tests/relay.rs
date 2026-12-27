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
