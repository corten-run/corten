//! Corten's own HTTP/1.1 connection ([`crate::h1`]) over a socket: what it
//! refuses, when it keeps a connection, how it pipelines requests and switches protocols,
//! that every limit an app sets holds on it, and where what it answers is
//! what hyper's connection answers, byte for byte but `Date`, and where it is not (trailers, a
//! body that fails, a head refused at the limit). `h1_fuzz` compares the two on streams made at
//! random.

use super::*;
use crate::response::IntoResponse;
use crate::{app::OwnHttp1, h1::AHEAD};
use bytes::Bytes;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

/// How long a client waits for a server that should answer, or close, at once.
pub(super) const SOON: Duration = Duration::from_secs(5);

const HTTP: OwnHttp1 = OwnHttp1 { head: 32 * 1024, clock: true, ahead: AHEAD, closes: false, server: crate::task::Serves::NONE };

/// hyper's connection, then Corten's own.
pub(super) const BOTH: [bool; 2] = [false, true];
/// `(own, strict)`: hyper, native batching, and native strict order.
const CONNECTION_MODES: [(bool, bool); 3] = [(false, false), (true, false), (true, true)];

/// A server for `app` on a free port, with hyper's connection or Corten's own (`own`).
pub(super) struct Served {
    pub(super) addr: std::net::SocketAddr,
    pub(super) stop: tokio::sync::oneshot::Sender<()>,
    pub(super) server: tokio::task::JoinHandle<std::io::Result<()>>,
}

impl Served {
    async fn start<M: crate::Middleware>(app: App<M>, own: bool) -> Served {
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app.test_connection(own), async {
            let _ = stopped.await;
        }));
        Served { addr, stop, server }
    }

    pub(super) async fn stop(self) {
        let _ = self.stop.send(());
        tokio::time::timeout(Duration::from_secs(10), self.server).await.expect("shutdown ends").unwrap().unwrap();
    }

    /// Sends `request` on a new connection and returns all the server sends until it closes the
    /// connection, which it must.
    async fn closed(&self, request: impl AsRef<[u8]>) -> String {
        let (got, closed) = self.within(request, SOON).await;
        assert!(closed, "the server closes the connection: {got}");
        got
    }

    /// As [`Self::closed`], the bytes as sent: an encoded body is not text.
    async fn closed_bytes(&self, request: impl AsRef<[u8]>) -> Vec<u8> {
        let mut client = TcpStream::connect(self.addr).await.unwrap();
        client.write_all(request.as_ref()).await.unwrap();
        let (got, closed) = read_bytes(&mut client, SOON).await;
        assert!(closed, "the server closes the connection: {}", String::from_utf8_lossy(&got));
        got
    }

    /// Sends `request` on a new connection and returns what the server sent within `wait`, and
    /// whether it closed the connection.
    async fn within(&self, request: impl AsRef<[u8]>, wait: Duration) -> (String, bool) {
        let mut client = TcpStream::connect(self.addr).await.unwrap();
        client.write_all(request.as_ref()).await.unwrap();
        read(&mut client, wait).await
    }
}

/// What `client` receives within `wait`, and whether the server closed the connection.
async fn read(client: &mut TcpStream, wait: Duration) -> (String, bool) {
    let (got, closed) = read_bytes(client, wait).await;
    (String::from_utf8_lossy(&got).into_owned(), closed)
}

async fn read_bytes(client: &mut TcpStream, wait: Duration) -> (Vec<u8>, bool) {
    let mut got = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    let closed = tokio::time::timeout(wait, async {
        loop {
            match client.read(&mut buf).await {
                // A reset too: the server closed with bytes of the client's unread.
                Ok(0) | Err(_) => return,
                Ok(read) => got.extend_from_slice(&buf[..read]),
            }
        }
    });
    let closed = closed.await.is_ok();
    (got, closed)
}

/// Freeze only Date, not the order or spelling of any other wire field, or the raw body.
#[tokio::test]
async fn planned_text_matches_staged_wire_answers() {
    use crate::h1::head::PLANNED_WRITES;
    use crate::security::{Policy, Referrer};
    paths! {
        PlannedArea = "/planned",
        PlannedApi = "/planned/api",
        ExplicitHead = "/planned/api/explicit-head",
        WithState = "/planned/api/with-state",
        Fallible = "/planned/api/fallible",
        Unstored = "/planned/api/no-store",
        PlannedEmpty = "/planned/api/empty",
        PlannedWithBody = "/planned/api/with-body",
    }
    #[derive(crate::Route)]
    #[route("/planned/api/text/{id}")]
    struct TypedText {
        id: u32,
    }
    async fn typed_text(crate::Params(at): crate::Params<TypedText>) -> String {
        match at.id {
            0 => std::future::pending().await,
            1 => panic!("planned text failed"),
            id => id.to_string(),
        }
    }
    let policy = || Policy::new().host("localhost");
    let reports = crate::http::Uri::from_static("https://example.test/csp");
    for (policy, inherit) in [
        (policy(), false),
        (policy().hsts(), false),
        (policy().report_only().report_to(&reports), false),
        (policy().allow_popups().referrer(Referrer::SameOrigin), false),
        (policy().hsts().report_only().allow_popups(), true),
    ] {
        let app = || {
            // POST is known to the app, but not to the planned GET route.
            let outside = crate::route::get(|| async { "outside" }).__merge(crate::route::post(|| async { "outside" }));
            let routes = Table::new().route("/outside", outside.0);
            let app = App::new(Routes::from(routes)).dev(false).policy(policy.clone());
            let app = if inherit {
                app.area::<PlannedArea>(|area| {
                    area.policy(|sources| sources.referrer(Referrer::NoReferrer).frame_ancestors("https://example.test"))
                })
            } else {
                app
            };
            app.api::<PlannedApi>(|api| {
                let api = api
                    .deadline(Duration::ZERO)
                    .body_limit(0)
                    .route::<TypedText>(crate::route::get(typed_text))
                    .route::<ExplicitHead>(
                        crate::route::get(|| async { "the GET" }).__merge(crate::route::head(|| async { "separate head" })),
                    )
                    .route::<PlannedEmpty>(crate::route::get(|| async { "" }))
                    .route::<PlannedWithBody>(crate::route::get(|_: String| async { "body reader" }))
                    .route::<WithState>(crate::route::get(|_: crate::extract::State<()>| async { "app state" }))
                    .route::<Fallible>(crate::route::get(|| async { Ok::<String, crate::Error>(String::from("fallible")) }))
                    .route::<Unstored>(crate::route::get(|| async { crate::NoStore::new(String::from("no store")) }));
                #[cfg(feature = "json")]
                let api = if inherit { api.errors(|status, _| status.as_u16().to_string()) } else { api };
                api
            })
        };
        let native = Served::start(app(), true).await;
        let eager = Served::start(
            app().layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
            true,
        )
        .await;
        for (method, suffix, host, extra, status, count, expected_body) in [
            ("GET", "text/7", "localhost", "", 200, 1, Some(&b"7"[..])),
            ("HEAD", "text/7", "localhost", "", 200, 1, Some(&b""[..])),
            ("POST", "text/7", "localhost", "", 405, 0, None),
            ("GET", "explicit-head", "localhost", "", 200, 1, Some(&b"the GET"[..])),
            ("HEAD", "explicit-head", "localhost", "", 200, 1, Some(&b""[..])),
            ("GET", "empty", "localhost", "", 200, 1, Some(&b""[..])),
            ("HEAD", "empty", "localhost", "", 200, 1, Some(&b""[..])),
            ("GET", "text/0", "localhost", "", 503, 0, None),
            ("GET", "text/1", "localhost", "", 500, 0, None),
            ("GET", "text/x", "localhost", "", 400, 0, None),
            ("HEAD", "text/x", "localhost", "", 400, 0, Some(&b""[..])),
            ("GET", "text/7", "elsewhere.test", "", 421, 0, None),
            // An offer is planned, with compression built in or not; this body is too short to encode.
            ("GET", "text/7", "localhost", "Accept-Encoding: gzip\r\n", 200, 1, Some(&b"7"[..])),
            // Credentials are planned: the plan's fields are the stages' for every caller.
            ("GET", "text/7", "localhost", "Cookie: a=b\r\n", 200, 1, Some(&b"7"[..])),
            ("HEAD", "text/7", "localhost", "Authorization: Bearer a\r\n", 200, 1, Some(&b""[..])),
            ("GET", "text/0", "localhost", "Cookie: a=b\r\n", 503, 0, None),
            ("GET", "text/1", "localhost", "Authorization: Bearer a\r\n", 500, 0, None),
            ("GET", "text/x", "localhost", "Cookie: a=b\r\nAuthorization: Basic YTpi\r\n", 400, 0, None),
            ("GET", "no-store", "localhost", "Cookie: a=b\r\n", 200, 0, Some(&b"no store"[..])),
            // A key in a header of the app's own naming is one only a caller reader reads.
            ("GET", "text/7", "localhost", "X-Api-Key: probe\r\n", 200, 0, Some(&b"7"[..])),
            // The JSON read's admitted client fields apply to fixed text as well.
            ("GET", "text/7", "localhost", "User-Agent: curl/8.23.0\r\nAccept: */*\r\n", 200, 1, Some(&b"7"[..])),
            ("HEAD", "text/7", "localhost", "Accept: application/json\r\nAccept-Encoding: identity\r\n", 200, 1, Some(&b""[..])),
            ("GET", "text/1", "localhost", "X-Forwarded-For: 192.0.2.7\r\n", 500, 0, None),
            ("GET", "text/7", "elsewhere.test", "User-Agent: curl/8.23.0\r\n", 421, 0, None),
            ("GET", "text/7", "localhost", "User-Agent: curl/8.23.0\r\nAccept-Encoding: gzip\r\n", 200, 1, Some(&b"7"[..])),
            ("GET", "text/7", "localhost", "Accept-Encoding: gzip\r\nCookie: a=b\r\n", 200, 1, Some(&b"7"[..])),
            ("GET", "text/7", "localhost", "Accept-Encoding: gzip\r\nX-Api-Key: probe\r\n", 200, 0, Some(&b"7"[..])),
            ("GET", "text/7", "localhost", "Accept: text/plain\r\n", 200, 0, Some(&b"7"[..])),
            ("GET", "with-body", "localhost", "", 200, 0, Some(&b"body reader"[..])),
            ("GET", "with-state", "localhost", "", 200, 0, Some(&b"app state"[..])),
            ("GET", "fallible", "localhost", "", 200, 0, Some(&b"fallible"[..])),
            ("GET", "no-store", "localhost", "", 200, 0, Some(&b"no store"[..])),
            ("GET", "/outside", "localhost", "", 200, 0, Some(&b"outside"[..])),
        ] {
            let path = if suffix.starts_with('/') { suffix.to_owned() } else { format!("/planned/api/{suffix}") };
            let request = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\n{extra}\r\n");
            let mut replies = Vec::new();
            for (server, expected_writes) in [(&native, count), (&eager, 0)] {
                let before = PLANNED_WRITES.get();
                let mut client = TcpStream::connect(server.addr).await.unwrap();
                client.write_all(request.as_bytes()).await.unwrap();
                // Wait for the reply before sending FIN, so the connection does not probe a waiting handler.
                assert_eq!(tokio::time::timeout(SOON, client.peek(&mut [0])).await.unwrap().unwrap(), 1, "{request:?}");
                client.shutdown().await.unwrap();
                let mut reply = Vec::new();
                tokio::time::timeout(SOON, client.read_to_end(&mut reply)).await.unwrap().unwrap();
                assert_eq!(PLANNED_WRITES.get() - before, expected_writes, "{request:?}");
                assert!(reply.starts_with(format!("HTTP/1.1 {status} ").as_bytes()), "{request:?}: {reply:?}");
                if let Some(expected_body) = expected_body {
                    let cut = find(&reply, b"\r\n\r\n").unwrap();
                    assert_eq!(&reply[cut + 4..], expected_body, "{request:?}");
                }
                replies.push(undated(&reply));
            }
            assert_eq!(replies[0], replies[1], "{request:?}");
        }
        native.stop().await;
        eager.stop().await;
    }
}

/// A planned HEAD carries the GET's length but no body, even in the middle of a pipeline.
/// The next GET must retain its own framing and no recycled request fields.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_pipeline_matches_the_ordinary_writer() {
    let app = || {
        App::new(Routes::new())
            .dev(false)
            .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|| async { crate::Json(42_i64) })))
    };
    let planned = Served::start(app(), true).await;
    let eager =
        Served::start(app().layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })), true)
            .await;
    let request = concat!(
        "GET /api/slow HTTP/1.1\r\nHost: localhost\r\n\r\n",
        "HEAD /api/slow HTTP/1.1\r\nHost: localhost\r\n\r\n",
        "GET /api/slow HTTP/1.1\r\nHost: localhost\r\n\r\n",
        "GET /api/slow HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
    );
    use crate::h1::head::PLANNED_WRITES;
    let before = PLANNED_WRITES.get();
    let got = planned.closed(request).await;
    assert_eq!(PLANNED_WRITES.get() - before, 4);
    let expected = eager.closed(request).await;
    assert_eq!(PLANNED_WRITES.get() - before, 4, "the layer saw ordinary headers on all four");
    assert_eq!(statuses(&got), [200; 4]);
    assert_eq!(got.matches("content-length: 2\r\n").count(), 4);
    assert_eq!(got.matches("\r\n\r\n42").count(), 3);
    assert_eq!(undated(got.as_bytes()), undated(expected.as_bytes()));
    planned.stop().await;
    eager.stop().await;
}

/// A planned answer that `Conn::put` would copy as its one piece is written with its head, read
/// where its handler made it; a longer one, a `HEAD`'s and a failure go as before. Either way
/// the wire is the layered service's, in a pipeline and alone.
#[tokio::test]
async fn a_short_planned_answer_is_written_with_its_head() {
    use crate::h1::{head::PLANNED_WRITES, PLANNED_COPIES};
    paths! {
        CopiedApi = "/copied",
    }
    #[derive(crate::Route)]
    #[route("/copied/text/{length}")]
    struct Text {
        length: usize,
    }
    let app = || {
        App::new(Routes::new()).dev(false).api::<CopiedApi>(|api| {
            api.route::<Text>(crate::route::get(|crate::Params(at): crate::Params<Text>| async move {
                match at.length {
                    1 => panic!("planned text failed"),
                    // Room to spare, as a `String` written as it grows has.
                    length => {
                        let mut text = String::with_capacity(length + 7);
                        text.extend(std::iter::repeat_n('x', length));
                        text
                    }
                }
            }))
        })
    };
    let planned = Served::start(app(), true).await;
    let eager =
        Served::start(app().layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })), true)
            .await;
    let get = |length: usize| format!("GET /copied/text/{length} HTTP/1.1\r\nHost: localhost\r\n\r\n");
    // Longer than a piece is copied whether or not the IO takes several buffers a write.
    let long = 2 * crate::h1::FLUSH_AT;
    // The edges of `Conn::copied`: a socket writes vectored, so a piece of up to `COPIED` bytes is
    // copied and one byte more is written from where it is.
    let copied = crate::h1::COPIED;
    let cases = vec![
        (get(3), 1, 1, 0),
        (get(copied), 1, 1, 0),
        (get(copied + 1), 0, 1, 0),
        (get(long), 0, 1, 0),
        ("HEAD /copied/text/3 HTTP/1.1\r\nHost: localhost\r\n\r\n".to_owned(), 0, 1, 0),
        (get(1), 0, 0, 0),
        (get(0), 0, 1, 0),
        ([get(3), get(long), get(5), get(1), get(4)].concat(), 3, 4, 0),
    ];
    // An answer the offer encodes is copied too, as the encoder's bytes; one a byte too short to
    // encode is copied from the handler's vector.
    #[cfg(feature = "compress-rust")]
    let cases = {
        let mut cases = cases;
        let min = crate::compress::MIN_SIZE as usize;
        let gzip =
            |length: usize| format!("GET /copied/text/{length} HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\n\r\n");
        cases.push((gzip(min), 1, 1, 1));
        cases.push((gzip(min - 1), 1, 1, 0));
        cases.push(([gzip(min), gzip(3), gzip(8 * min)].concat(), 3, 3, 2));
        cases
    };
    let encodings = |got: &[u8]| got.windows(24).filter(|line| *line == b"content-encoding: gzip\r\n").count();
    for (request, copies, writes, encoded) in cases {
        let request = format!("{request}GET /copied/text/2 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
        let (copied, written) = (PLANNED_COPIES.get(), PLANNED_WRITES.get());
        let got = planned.closed_bytes(&request).await;
        assert_eq!(PLANNED_COPIES.get() - copied, copies + 1, "{request:?}");
        assert_eq!(PLANNED_WRITES.get() - written, writes + 1, "{request:?}");
        assert_eq!(encodings(&got), encoded, "{request:?}");
        let expected = eager.closed_bytes(&request).await;
        assert_eq!(PLANNED_COPIES.get() - copied, copies + 1, "the layer's answers are no plan's: {request:?}");
        assert_eq!(undated(&got), undated(&expected), "{request:?}");
        assert!(got.ends_with(b"\r\n\r\nxx"), "{request:?}");
    }
    planned.stop().await;
    eager.stop().await;
}

/// A response that no longer fits the compiled writer still sends the same policy fields
/// and framing as an eager response. Exercise the fallback even in a release test build.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_writer_falls_back_on_changed_response_parts() {
    use crate::h1::head::{self, Asked, Known, Output, PLANNED_WRITES};
    use ::http::{HeaderValue, Version};
    use http_body::Body as _;
    let app = || {
        App::new(Routes::new())
            .dev(false)
            .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|| async { crate::Json("x".repeat(1024)) })))
    };
    let (native, eager) = (app().build_router(true), app().router());
    let offers = [None, Some("gzip")];
    for &offer in &offers[..1 + usize::from(cfg!(feature = "compress-rust"))] {
        for (status, version, asked11, is_head, extra) in [
            (StatusCode::CREATED, Version::HTTP_11, true, false, false),
            (StatusCode::OK, Version::HTTP_10, true, false, false),
            (StatusCode::OK, Version::HTTP_11, false, false, false),
            (StatusCode::OK, Version::HTTP_11, true, true, false),
            (StatusCode::OK, Version::HTTP_11, true, false, true),
        ] {
            let request = || {
                let mut req =
                    Request::builder().method(if is_head { "HEAD" } else { "GET" }).uri("/api/slow").header("host", "localhost");
                if let Some(offer) = offer {
                    req = req.header(header::ACCEPT_ENCODING, offer);
                }
                req.body(Body::empty()).unwrap()
            };
            let (mut actual, body) = native.clone().oneshot(request()).await.unwrap().into_parts();
            let (mut expected, eager_body) = eager.clone().oneshot(request()).await.unwrap().into_parts();
            let fields = body.read_fields().expect("fixture used the planned handler");
            assert_eq!(expected.headers.get(header::CONTENT_ENCODING).map(|value| value.to_str().unwrap()), offer);
            for parts in [&mut actual, &mut expected] {
                parts.status = status;
                parts.version = version;
                if is_head {
                    parts.headers.remove(header::CONTENT_LENGTH);
                }
                if extra {
                    parts.headers.insert("x-added", HeaderValue::from_static("kept"));
                }
            }
            let asked = Asked { head: is_head, http11: asked11, keep_alive: true };
            let (mut got, mut want) = (Vec::new(), Vec::new());
            let before = PLANNED_WRITES.get();
            let wrote =
                Output { out: &mut got, parts: &mut actual, asked }.planned(fields, body.size_hint().exact().unwrap()).unwrap();
            let known = if is_head { Known::Nothing } else { Known::Exactly(eager_body.size_hint().exact().unwrap()) };
            assert_eq!(wrote, head::write(&mut want, status, version, &mut expected.headers, known, asked, None).unwrap());
            assert_eq!(PLANNED_WRITES.get(), before);
            assert_eq!(undated(&got), undated(&want), "{offer:?} {status} {version:?} {is_head} {extra}");
        }
    }
}

#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_head_uses_only_an_isolated_numeric_length_and_never_sends_body_bytes() {
    use crate::h1::head::{self, Asked, Coding, Known, Output, PLANNED_WRITES};
    let app = || {
        App::new(Routes::new())
            .dev(false)
            .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|| async { crate::Json(42_i64) })))
    };
    let (native, eager) = (app().build_router(true), app().router());
    for (length, extra, planned) in [("2", false, true), ("invalid", false, false), ("2", true, false)] {
        let req = || Request::builder().method("HEAD").uri("/api/slow").header("host", "localhost").body(Body::empty()).unwrap();
        let (mut actual, body) = native.clone().oneshot(req()).await.unwrap().into_parts();
        let (mut expected, _) = eager.clone().oneshot(req()).await.unwrap().into_parts();
        for parts in [&mut actual, &mut expected] {
            parts.headers.insert(header::CONTENT_LENGTH, ::http::HeaderValue::from_static(length));
            if extra {
                parts.headers.insert("x-added", ::http::HeaderValue::from_static("present"));
            }
        }
        let asked = Asked { head: true, http11: true, keep_alive: true };
        let (mut got, mut want) = (Vec::new(), Vec::new());
        let before = PLANNED_WRITES.get();
        // Supply a positive body length deliberately: only the header can describe those bytes.
        let wrote = Output { out: &mut got, parts: &mut actual, asked }.planned(body.read_fields().unwrap(), 2).ok();
        let ordinary =
            head::write(&mut want, expected.status, expected.version, &mut expected.headers, Known::Exactly(2), asked, None).ok();
        assert_eq!(wrote, ordinary);
        if planned {
            assert_eq!(wrote, Some((Coding::Length(0), false)));
        }
        assert_eq!(PLANNED_WRITES.get() - before, usize::from(planned));
        assert_eq!(undated(&got), undated(&want));
    }
}

/// Compare complete replies through native connections on both sides. Half-close the client
/// instead of adding a Connection header: admission must see exactly the fields under test.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_wire_heads_match_the_layered_service() {
    use crate::h1::head::PLANNED_WRITES;
    let app = || {
        App::new(Routes::new())
            .dev(false)
            .policy(crate::security::Policy::new().host("localhost"))
            .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|| async { crate::Json(42_i64) })))
    };
    let native = Served::start(app(), true).await;
    let eager =
        Served::start(app().layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })), true)
            .await;
    let many = format!("Host: localhost\r\n{}", (0..64).map(|i| format!("X-Test-{i}: v\r\n")).collect::<String>());
    let host = "Host: localhost\r\n";
    let get = "GET /api/slow HTTP/1.1";
    let curl = "User-Agent: curl/8.23.0\r\nAccept: */*\r\n";
    let runtime_read = "User-Agent: Firefox\r\nAccept: application/json\r\nAccept-Language: en-US\r\nAccept-Encoding: identity\r\nReferer: http://localhost/\r\nConnection: keep-alive\r\nSec-Fetch-Dest: empty\r\nSec-Fetch-Mode: cors\r\nSec-Fetch-Site: same-origin\r\nPriority: u=4\r\n";
    let admitted = [
        "User-Agent: curl/8.23.0\r\n",
        "Accept: */*\r\n",
        "Accept: Application/JSON\r\n",
        "Accept: */*\r\nAccept: application/json\r\n",
        "Accept-Language: en-US,fr;q=0.5\r\n",
        "Accept-Encoding: Identity\r\n",
        "Connection: Keep-Alive\r\n",
        "Connection: close\r\n",
        "Connection: Close\r\n",
        "X-Forwarded-For: 192.0.2.7\r\nUser-Agent: curl/8.23.0\r\nAccept: */*\r\n",
        "Cache-Control: no-cache, no-transform\r\n",
        "Pragma: no-cache\r\n",
        "Referer: https://elsewhere.test/\r\n",
        "Priority: u=4\r\n",
        "Sec-Fetch-Dest: empty\r\n",
        "Sec-Fetch-Mode: cors\r\n",
        "Sec-Fetch-Site: cross-site\r\n",
        "Sec-Fetch-User: ?1\r\n",
        "Sec-CH-UA: \"Chromium\";v=\"159\"\r\n",
        "Sec-CH-UA-Mobile: ?0\r\n",
        "Sec-CH-UA-Platform: \"Windows\"\r\n",
        // Credentials: no stage answers this unmarked buffered JSON differently for them.
        "Cookie: session=test\r\n",
        "Cookie: session=test\r\nCookie: theme=dark\r\n",
        "Cookie: corten-zone=America/Chicago; session=test\r\n",
        "Authorization: Bearer test\r\n",
        "Authorization: Basic dGVzdA==\r\n",
        "Cookie: session=test\r\nAuthorization: Bearer test\r\n",
        curl,
        runtime_read,
    ];
    let staged = [
        "Proxy-Authorization: Basic dGVzdA==\r\n",
        "X-Api-Key: test\r\n",
        "Origin: https://elsewhere.test\r\n",
        "If-Match: *\r\n",
        "If-None-Match: *\r\n",
        "If-Modified-Since: Wed, 11 Dec 2024 00:00:00 GMT\r\n",
        "If-Unmodified-Since: Wed, 11 Dec 2024 00:00:00 GMT\r\n",
        "If-Range: \"test\"\r\n",
        "Range: bytes=0-0\r\n",
        "Accept: text/html\r\n",
        "Accept: */*\r\nAccept: application/json;q=0\r\n",
        "Connection: keep-alive, X-Marker\r\n",
        "Connection: keep-alive\r\nConnection: close\r\n",
        "Connection: close, keep-alive\r\n",
        "X-Forwarded-Proto: https\r\n",
        "X-Forwarded-Host: localhost\r\n",
        "Forwarded: for=192.0.2.7\r\n",
        "Trailer: X-Final\r\n",
        "Corten: patch\r\n",
        "X-Unknown: test\r\n",
        "Sec-Fetch-Other: test\r\n",
    ];
    let usual = [
        ("admitted GET", get, host, "", 1),
        ("admitted HEAD", "HEAD /api/slow HTTP/1.1", host, "", 1),
        ("older version", "GET /api/slow HTTP/1.0", host, "", 0),
        ("no Host", get, "", "", 0),
        ("duplicate Host", get, "Host: localhost\r\nHost: localhost\r\n", "", 0),
        ("malformed Host", get, "Host: localhost:wrong\r\n", "", 0),
        ("disallowed Host", get, "Host: elsewhere.test\r\n", "", 0),
        ("absolute target", "GET http://localhost/api/slow HTTP/1.1", host, "", 1),
        ("absolute target elsewhere", "GET http://elsewhere.test/api/slow HTTP/1.1", host, "", 0),
        ("authority target", "CONNECT localhost:443 HTTP/1.1", host, "", 0),
        ("different method", "POST /api/slow HTTP/1.1", host, "", 0),
        ("length", get, "Host: localhost\r\nContent-Length: 0\r\n", "", 0),
        ("equal lengths", get, "Host: localhost\r\nContent-Length: 0\r\nContent-Length: 0\r\n", "", 0),
        ("chunked", get, "Host: localhost\r\nTransfer-Encoding: chunked\r\n", "0\r\n\r\n", 0),
        ("expect", get, "Host: localhost\r\nExpect: 100-continue\r\n", "", 0),
        ("upgrade", get, "Host: localhost\r\nConnection: upgrade\r\nUpgrade: example\r\n", "", 0),
        ("many fields", get, many.as_str(), "", 0),
    ];
    // With compression the stages negotiate any offer and the plan answers with its winner,
    // here identity for a body under the minimum size. Without it every answer is identity.
    let offers = [
        "Accept-Encoding: gzip, deflate, br, zstd\r\n",
        "Accept-Encoding: identity\r\nAccept-Encoding: gzip\r\n",
        "Accept-Encoding: identity, gzip\r\n",
        "Accept-Encoding: gzip;q=0\r\n",
    ];
    let cases = usual.into_iter().map(|(label, line, fields, body, planned)| (label, line, fields.to_owned(), body, planned));
    let admitted = admitted.into_iter().map(|field| (field, get, format!("{host}{field}"), "", 1));
    // The same refusals behind a coding offer, read with the offer first: none is planned,
    // whether the connection told the stages of the field or the plan's scan found it.
    let coded = staged.into_iter().map(|field| (field, get, format!("{host}{curl}Accept-Encoding: gzip\r\n{field}"), "", 0));
    let staged = staged.into_iter().map(|field| (field, get, format!("{host}{curl}{field}"), "", 0));
    let offers = offers.into_iter().map(|field| (field, get, format!("{host}{curl}{field}"), "", 1));
    let head = ("HEAD with read fields", "HEAD /api/slow HTTP/1.1", format!("{runtime_read}{host}"), "", 1);
    let wrong_host = ("disallowed Host with admitted fields", get, format!("Host: elsewhere.test\r\n{curl}"), "", 0);
    // More admitted names than a staged answer's map has room for: the reply leaves that map with
    // the request, and the next request on the connection is decoded in a new one.
    let wide = concat!(
        "User-Agent: curl/8.23.0\r\nAccept: */*\r\nAccept-Language: en\r\nCache-Control: no-cache\r\n",
        "Pragma: no-cache\r\nReferer: http://localhost/\r\nPriority: u=4\r\nSec-Fetch-Dest: empty\r\n",
        "Sec-Fetch-Mode: cors\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-User: ?1\r\nSec-CH-UA: \"Chromium\"\r\n",
        "Sec-CH-UA-Mobile: ?0\r\nSec-CH-UA-Platform: \"Windows\"\r\nX-Forwarded-For: 192.0.2.7\r\n",
    );
    let next = "GET /api/slow HTTP/1.1\r\nHost: localhost\r\n\r\n";
    // A declined read does not decline the next one on its connection: one with an offer alone,
    // or `Host` alone.
    let after_key = "GET /api/slow HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\n\r\n";
    // Nor does a read with credentials leave them for the next one, which has none.
    let signed = "Cookie: session=test\r\nAuthorization: Bearer test\r\n";
    let wide = [
        ("wide GET, then another", get, format!("{host}{wide}"), next, 2),
        ("wide HEAD, then a GET", "HEAD /api/slow HTTP/1.1", format!("{wide}{host}"), next, 2),
        ("wide GET with credentials, then another", get, format!("{host}{wide}{signed}"), next, 2),
        ("a key, then an offer alone", get, format!("{host}Accept-Encoding: gzip\r\nX-Api-Key: probe\r\n"), after_key, 1),
        ("a key, then Host alone", get, format!("{host}{curl}Accept-Encoding: gzip\r\nX-Api-Key: probe\r\n"), next, 1),
    ];
    // Heads the native connection holds outside their map behind a read the plan answered
    // (`crate::h1::head::Fields`), and whether they go in the map: those the plan's host check
    // refuses, which the stages answer, and the heads it answers, `HEAD` among them.
    let held = |label: &str| match label {
        "admitted GET" | "admitted HEAD" | "absolute target" | "HEAD with read fields" => Some(false),
        "duplicate Host"
        | "malformed Host"
        | "disallowed Host"
        | "absolute target elsewhere"
        | "disallowed Host with admitted fields" => Some(true),
        _ => None,
    };
    let first = "GET /api/slow HTTP/1.1\r\nHost: localhost\r\n\r\n";
    for (label, line, fields, body, planned) in
        cases.chain(admitted).chain(staged).chain(coded).chain(offers).chain([head, wrong_host]).chain(wide)
    {
        let request = format!("{line}\r\n{fields}\r\n{body}");
        // Each alone, and behind a read the plan answers on the same connection.
        for behind in [false, true] {
            let sent = if behind { format!("{first}{request}") } else { request.clone() };
            let mut replies = Vec::new();
            for (server, count, own) in [(&native, planned + usize::from(behind), true), (&eager, 0, false)] {
                let before = PLANNED_WRITES.get();
                let (deferred, filled) = (crate::h1::DEFERRED_HEADS.get(), crate::h1::FILLED_HEADS.get());
                let mut client = TcpStream::connect(server.addr).await.unwrap();
                client.write_all(sent.as_bytes()).await.unwrap();
                client.shutdown().await.unwrap();
                let (reply, closed) = read(&mut client, SOON).await;
                assert!(closed && !statuses(&reply).is_empty(), "{label}: {reply:?}");
                assert_eq!(PLANNED_WRITES.get() - before, count, "{label}, behind: {behind}");
                let counted = (crate::h1::DEFERRED_HEADS.get() - deferred, crate::h1::FILLED_HEADS.get() - filled);
                // The layered service plans nothing its connection sees, so it holds no head.
                match (own, held(label)) {
                    (false, _) => assert_eq!(counted, (0, 0), "{label}, behind: {behind}"),
                    (true, Some(fills)) if behind => {
                        assert_eq!(counted, (1, usize::from(fills)), "{label}, behind: {behind}");
                    }
                    (true, Some(_)) => assert_eq!(counted, (0, 0), "{label}, behind: {behind}"),
                    (true, None) => {}
                }
                replies.push(undated(reply.as_bytes()));
            }
            assert_eq!(replies[0], replies[1], "{label}, behind: {behind}");
        }
    }
    native.stop().await;
    eager.stop().await;
}

#[cfg(all(feature = "json", feature = "compress-rust"))]
#[tokio::test]
async fn planned_text_and_json_compression_matches_the_layered_service() {
    use crate::compress::MIN_SIZE;
    use crate::h1::head::PLANNED_WRITES;
    use std::io::Read as _;

    #[derive(crate::Route)]
    #[route("/api/bytes/{size}")]
    struct Sample {
        size: usize,
    }
    // The planned text read shares the plan; it answers the same bytes as text.
    #[derive(crate::Route)]
    #[route("/api/text/{size}")]
    struct TextSample {
        size: usize,
    }
    let app = || {
        App::new(Routes::new()).dev(false).policy(crate::security::Policy::new().hsts()).api::<ApiRoot>(|api| {
            api.deadline(Duration::ZERO)
                .errors(|_, _| "x".repeat(MIN_SIZE as usize - 2))
                .route::<Sample>(crate::route::get(|crate::Params(sample): crate::Params<Sample>| async move {
                    match sample.size {
                        0 => std::future::pending().await,
                        1 => panic!("read failed"),
                        size => crate::Json("x".repeat(size - 2)),
                    }
                }))
                .route::<TextSample>(crate::route::get(|crate::Params(sample): crate::Params<TextSample>| async move {
                    format!("\"{}\"", "x".repeat(sample.size - 2))
                }))
        })
    };
    let native = Served::start(app(), true).await;
    let eager =
        Served::start(app().layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })), true)
            .await;
    // zstd where the build has it; without it (`compress-rust` alone) an offered zstd is not read.
    let with_zstd = |without| if cfg!(feature = "compress") { Some("zstd") } else { without };
    for (method, kind) in [("GET", "bytes"), ("HEAD", "bytes"), ("GET", "text"), ("HEAD", "text")] {
        for (size, offer, coding) in [
            (MIN_SIZE, "gzip", Some("gzip")),
            (MIN_SIZE, "GZIP", Some("gzip")),
            (MIN_SIZE, "x-gzip", Some("gzip")),
            (MIN_SIZE, "br", Some("br")),
            // gzip takes a tie with brotli up to 16 KiB, as on the layered service.
            (MIN_SIZE, "gzip, br", Some("gzip")),
            (MIN_SIZE, "br, gzip", Some("gzip")),
            (MIN_SIZE, "gzip;q=0.5, br;q=0.5, zstd;q=0.4", Some("gzip")),
            (MIN_SIZE, "gzip;q=0.5, br;q=0.5, zstd;q=0.5", with_zstd(Some("gzip"))),
            (MIN_SIZE, "br;q=0.7, gzip;q=0.8", Some("gzip")),
            (MIN_SIZE, "gzip;q=0.7, br;q=0.8", Some("br")),
            (MIN_SIZE, "br;q=bad, gzip;q=0.8", Some("gzip")),
            (MIN_SIZE, "br;q=1.001, gzip;q=0.8", Some("gzip")),
            (MIN_SIZE, "gzip, deflate, br, zstd", with_zstd(Some("gzip"))),
            (MIN_SIZE, "gzip, deflate, br", Some("gzip")),
            (MIN_SIZE, "gzip, deflate", Some("gzip")),
            (MIN_SIZE, "br;q=0, gzip;q=0", None),
            (MIN_SIZE, "zstd", with_zstd(None)),
            (MIN_SIZE, "identity", None),
            (MIN_SIZE, "*", None),
            (MIN_SIZE, "deflate", None),
            (MIN_SIZE, "", None),
            (MIN_SIZE - 1, "gzip, br", None),
            (16 * 1024, "gzip, br", Some("gzip")),
            (16 * 1024 + 1, "gzip, br", Some("br")),
            (16 * 1024 + 1, "gzip", Some("gzip")),
        ] {
            let request = format!("{method} /api/{kind}/{size} HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: {offer}\r\n\r\n");
            let before = PLANNED_WRITES.get();
            let got = half_close_bytes(&native, &request).await;
            assert_eq!(PLANNED_WRITES.get() - before, 1, "{request:?}");
            let want = half_close_bytes(&eager, &request).await;
            assert_eq!(PLANNED_WRITES.get() - before, 1, "the eager response is not planned");
            assert_eq!(undated(&got), undated(&want), "{request:?}");
            let end = find(&got, b"\r\n\r\n").unwrap();
            let head = std::str::from_utf8(&got[..end]).unwrap();
            let field = |name| head.split("\r\n").find_map(|line| line.strip_prefix(name));
            assert!(head.starts_with("HTTP/1.1 200 OK\r\n"));
            assert_eq!(field("vary: "), Some("accept-encoding"));
            assert_eq!(field("strict-transport-security: "), Some("max-age=31536000; includeSubDomains"));
            assert_eq!(field("content-encoding: "), coding);
            let length: usize = field("content-length: ").unwrap().parse().unwrap();
            let body = &got[end + 4..];
            if method == "HEAD" {
                assert!(body.is_empty());
                assert!(length > 0);
            } else {
                assert_eq!(length, body.len());
                let mut decoded = Vec::new();
                match coding {
                    Some("gzip") => flate2::read::GzDecoder::new(body).read_to_end(&mut decoded).unwrap(),
                    Some("br") => brotli::Decompressor::new(body, 4096).read_to_end(&mut decoded).unwrap(),
                    #[cfg(feature = "compress")]
                    Some("zstd") => zstd::stream::read::Decoder::new(body).unwrap().read_to_end(&mut decoded).unwrap(),
                    _ => {
                        decoded.extend_from_slice(body);
                        body.len()
                    }
                };
                assert_eq!(decoded, format!("\"{}\"", "x".repeat(size as usize - 2)).as_bytes());
            }
        }
    }
    for (request, status, coding) in [
        // The custom failures are large enough to encode. Their ordinary response stages need
        // the original offer despite the plan having already recycled the request's fields.
        ("GET /api/bytes/bad HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\n\r\n", "400", "gzip"),
        ("GET /api/text/bad HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\n\r\n", "400", "gzip"),
        ("GET /api/bytes/0 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: br\r\n\r\n", "503", "br"),
        // A tie of gzip and brotli stays one through the failure, settled by its body's length.
        ("GET /api/bytes/0 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip, br\r\n\r\n", "503", "gzip"),
        ("GET /api/bytes/1 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\n\r\n", "500", "gzip"),
        // The same failures for a caller with credentials.
        ("GET /api/bytes/1 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\nCookie: a=b\r\n\r\n", "500", "gzip"),
        ("GET /api/text/bad HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: br\r\nAuthorization: Bearer a\r\n\r\n", "400", "br"),
        ("GET /api/bytes/1024 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\nX-Api-Key: probe\r\n\r\n", "200", "gzip"),
    ] {
        let before = PLANNED_WRITES.get();
        let got = half_close_bytes(&native, request).await;
        let want = half_close_bytes(&eager, request).await;
        assert_eq!(PLANNED_WRITES.get() - before, 0, "{request:?}");
        assert!(got.starts_with(format!("HTTP/1.1 {status} ").as_bytes()), "{request:?}");
        assert!(find(&got, format!("\r\ncontent-encoding: {coding}\r\n").as_bytes()).is_some(), "{request:?}");
        assert_eq!(undated(&got), undated(&want), "{request:?}");
    }
    for (request, coding) in [
        // One negotiation over every line of a repeated offer, as the ordinary stages read it.
        ("GET /api/bytes/1024 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\nAccept-Encoding: br\r\n\r\n", "gzip"),
        ("GET /api/bytes/1024 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip;q=0.5\r\nAccept-Encoding: br\r\n\r\n", "br"),
        // A browser's read: the offer among other admitted fields.
        (
            "GET /api/bytes/1024 HTTP/1.1\r\nHost: localhost\r\nUser-Agent: Firefox\r\nAccept: */*\r\nAccept-Language: en-US\r\nAccept-Encoding: gzip, deflate, br, zstd\r\nConnection: keep-alive\r\nSec-Fetch-Mode: cors\r\nPriority: u=4\r\n\r\n",
            with_zstd(Some("gzip")).unwrap(),
        ),
        // The writer adds the coding and the close beside the compiled fields, at the threshold.
        ("GET /api/bytes/1024 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\nConnection: close\r\n\r\n", "gzip"),
        ("HEAD /api/bytes/1024 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\nConnection: close\r\n\r\n", "gzip"),
        // A caller's credentials, as a signed-in browser sends them with its offer.
        ("GET /api/bytes/1024 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\nCookie: a=b\r\n\r\n", "gzip"),
        (
            "GET /api/text/1024 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: br\r\nAuthorization: Bearer a\r\n\r\n",
            "br",
        ),
    ] {
        let before = PLANNED_WRITES.get();
        let got = half_close_bytes(&native, request).await;
        assert_eq!(PLANNED_WRITES.get() - before, 1, "{request:?}");
        let want = half_close_bytes(&eager, request).await;
        assert!(find(&got, format!("\r\ncontent-encoding: {coding}\r\n").as_bytes()).is_some(), "{request:?}");
        if request.contains("Connection: close") {
            assert!(find(&got, b"\r\nconnection: close\r\n").is_some(), "{request:?}");
        }
        if request.starts_with("HEAD ") {
            assert!(got.ends_with(b"\r\n\r\n"), "{request:?}");
        }
        assert_eq!(undated(&got), undated(&want), "{request:?}");
    }
    let pipeline = concat!(
        "GET /api/bytes/1024 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\n\r\n",
        "HEAD /api/bytes/16385 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip, br\r\n\r\n",
        "GET /api/bytes/1024 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: identity\r\n\r\n",
        "GET /api/bytes/1024 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: zstd\r\n\r\n",
    );
    let before = PLANNED_WRITES.get();
    let got = half_close_bytes(&native, pipeline).await;
    let want = half_close_bytes(&eager, pipeline).await;
    assert_eq!(PLANNED_WRITES.get() - before, 4);
    assert_eq!(undated(&got), undated(&want), "mixed offers in a pipeline");
    native.stop().await;
    eager.stop().await;
}

#[cfg(all(feature = "json", feature = "compress-rust"))]
async fn half_close_bytes(server: &Served, request: &str) -> Vec<u8> {
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client.write_all(request.as_bytes()).await.unwrap();
    // Wait for the reply before sending FIN, so the connection does not probe a waiting handler.
    assert_eq!(tokio::time::timeout(SOON, client.peek(&mut [0])).await.unwrap().unwrap(), 1, "{request:?}");
    client.shutdown().await.unwrap();
    let (reply, closed) = read_bytes(&mut client, SOON).await;
    assert!(closed, "{request:?}");
    reply
}

#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_failure_bytes_match_the_layered_service() {
    use super::api::planned_read_app;
    use crate::h1::head::PLANNED_WRITES;
    let native = Served::start(planned_read_app(), true).await;
    let eager = Served::start(
        planned_read_app().layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
        true,
    )
    .await;
    for fields in ["", "Accept: application/json\r\nAccept-Encoding: identity\r\nAccept-Language: fr\r\n"] {
        for (id, status) in [("7", 200), ("0", 503), ("1", 500), ("x", 400)] {
            // Close on the second request, leaving the first eligible even when the handler waits.
            let req = format!("GET /api/read/{id} HTTP/1.1\r\nHost: localhost\r\n{fields}\r\nGET /api/read/7 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
            let before = PLANNED_WRITES.get();
            let got = native.closed(&req).await;
            let expected = eager.closed(&req).await;
            assert_eq!(statuses(&got), [status, 200], "{id}: {fields:?}");
            assert_eq!(PLANNED_WRITES.get() - before, 1 + usize::from(status == 200), "{id}: {fields:?}");
            assert_eq!(undated(got.as_bytes()), undated(expected.as_bytes()), "{id}: {fields:?}");
        }
    }
    native.stop().await;
    eager.stop().await;
}

#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_writes_connection_close_when_draining() {
    use crate::h1::head::PLANNED_WRITES;
    let mut replies = Vec::new();
    for planned in [true, false] {
        let (entered, mut running) = tokio::sync::mpsc::channel(1);
        let release = Arc::new(tokio::sync::Notify::new());
        let wait = release.clone();
        let app = App::new(Routes::new()).dev(false).api::<ApiRoot>(|api| {
            api.route::<ApiSlow>(crate::route::get(move || {
                let (entered, wait) = (entered.clone(), wait.clone());
                async move {
                    entered.send(tokio::task::id()).await.unwrap();
                    wait.notified().await;
                    crate::Json(42_i64)
                }
            }))
        });
        let served = if planned {
            Served::start(app, true).await
        } else {
            Served::start(app.layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })), true)
                .await
        };
        let before = PLANNED_WRITES.get();
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(b"GET /api/slow HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        let task = tokio::time::timeout(SOON, running.recv()).await.unwrap().unwrap();
        let (began, draining) = tokio::sync::oneshot::channel();
        crate::app::DRAIN_WAITERS.lock().unwrap().push((task, began));
        served.stop.send(()).unwrap();
        tokio::time::timeout(SOON, draining).await.unwrap().unwrap();
        release.notify_one();
        let (reply, closed) = read(&mut client, SOON).await;
        assert!(closed && statuses(&reply) == [200] && reply.ends_with("42"));
        assert!(reply.contains("\r\nconnection: close\r\n"));
        assert_eq!(PLANNED_WRITES.get() - before, usize::from(planned));
        replies.push(undated(reply.as_bytes()));
        tokio::time::timeout(SOON, served.server).await.unwrap().unwrap().unwrap();
    }
    assert_eq!(replies[0], replies[1]);
}

/// A head a plan may answer reaches the router with its lines outside its map
/// (`crate::h1::head::Fields`). A planned read answers it without putting them there; a route off
/// the plan, and a read the plan declines on a value, are given every line in the map, in the
/// order a head whose lines went in as they were read gives them. A head with a line both plans
/// decline on goes in the map as it is read, as does a `POST` in an app that plans none. A
/// connection holds the lines only behind a head a plan answered: not its first head's, nor those
/// behind a head off the plan or one a plan declined.
#[cfg(feature = "json")]
#[tokio::test(flavor = "current_thread")]
async fn a_head_a_plan_may_answer_goes_in_its_map_only_off_the_plan() {
    use crate::h1::{DEFERRED_HEADS, FILLED_HEADS};
    #[derive(crate::Route)]
    #[route("/api/read/{id}")]
    struct Read {
        id: u32,
    }
    #[derive(crate::Route)]
    #[route("/api/lines")]
    struct Lines;
    #[derive(crate::Route)]
    #[route("/api/long")]
    struct Long;
    let app = App::new(Routes::new()).dev(false).api::<ApiRoot>(|api| {
        api.route::<Read>(crate::route::get(|crate::Params(at): crate::Params<Read>| async move { crate::Json(at.id) }))
            .route::<Lines>(crate::route::get(|headers: http::HeaderMap| async move {
                headers.iter().map(|(name, value)| format!("{name}={}\n", value.to_str().unwrap())).collect::<String>()
            }))
            .route::<Long>(crate::route::get(|| async move { crate::Json("long ".repeat(1000)) }))
    });
    let served = Served::start(app, true).await;
    let counts = || (DEFERRED_HEADS.get(), FILLED_HEADS.get());
    let body = |reply: &str| reply.split_once("\r\n\r\n").map(|(_, body)| body.to_owned()).unwrap_or_default();
    let lines = ["User-Agent: x", "Host: localhost", "Accept-Language: en", "X-Forwarded-For: 192.0.2.7", "Accept-Language: fr"];
    let head = |line: &str, more: &[&str]| {
        let mut head = format!("{line} HTTP/1.1\r\n");
        for line in lines.iter().chain(more).chain(&["Connection: close"]) {
            head.push_str(line);
            head.push_str("\r\n");
        }
        head + "\r\n"
    };
    let mut made = http::HeaderMap::new();
    for line in lines.iter().chain(&["Connection: close"]) {
        let (name, value) = line.split_once(": ").unwrap();
        made.append(http::HeaderName::from_bytes(name.as_bytes()).unwrap(), http::HeaderValue::from_str(value).unwrap());
    }
    let made: String = made.iter().map(|(name, value)| format!("{name}={}\n", value.to_str().unwrap())).collect();
    // A connection holds a head's lines outside its map only behind a head a plan answered.
    let behind = |before: &str, request: String| format!("GET {before} HTTP/1.1\r\nHost: localhost\r\n\r\n{request}");
    let planned = |request: String| behind("/api/read/1", request);
    let last = |reply: &str| reply.rfind("HTTP/1.1 ").map(|at| reply[at..].to_owned()).unwrap_or_default();
    for (label, request, deferred, filled, status, answer) in [
        ("a planned read", planned(head("GET /api/read/7", &[])), 1, 0, 200, "7".to_owned()),
        ("a route off the plan", planned(head("GET /api/lines", &[])), 1, 1, 200, made.clone()),
        (
            "a planned read offered a coding",
            planned(head("GET /api/read/7", &["Accept-Encoding: gzip, deflate, br, zstd"])),
            1,
            0,
            200,
            "7".to_owned(),
        ),
        (
            "a read the plan declines on a value",
            planned(head("GET /api/read/7", &["Accept: text/html"])),
            1,
            1,
            200,
            "7".to_owned(),
        ),
        ("a line both plans decline on", planned(head("GET /api/read/7", &["X-Api-Key: k"])), 0, 0, 200, "7".to_owned()),
        (
            "a write where no write is planned",
            planned(head("POST /api/read/7", &["Content-Length: 0"])),
            0,
            0,
            501,
            String::new(),
        ),
        ("a connection's first head", head("GET /api/read/7", &[]), 0, 0, 200, "7".to_owned()),
        ("a head behind one off the plan", behind("/api/lines", head("GET /api/read/7", &[])), 0, 0, 200, "7".to_owned()),
        (
            "a head behind a declined one",
            planned(format!(
                "GET /api/read/2 HTTP/1.1\r\nHost: localhost\r\nX-Api-Key: k\r\n\r\n{}",
                head("GET /api/read/7", &[])
            )),
            0,
            0,
            200,
            "7".to_owned(),
        ),
    ] {
        let before = counts();
        let reply = served.closed(request).await;
        assert_eq!(statuses(&reply).last(), Some(&status), "{label}: {reply}");
        if status == 200 {
            assert_eq!(body(&last(&reply)), answer, "{label}");
        }
        assert_eq!((counts().0 - before.0, counts().1 - before.1), (deferred, filled), "{label}");
    }
    // A planned answer long enough to code takes the coding the lines offer, as from the map.
    #[cfg(feature = "compress-rust")]
    for (offer, coding) in [("gzip", Some("gzip")), ("identity", None), ("gzip;q=0", None)] {
        let before = counts();
        let reply = served.closed(planned(head("GET /api/long", &[&format!("Accept-Encoding: {offer}")]))).await;
        let reply = last(&reply);
        assert_eq!(statuses(&reply), [200], "{offer}: {reply}");
        let said = reply.lines().find_map(|line| line.to_ascii_lowercase().strip_prefix("content-encoding: ").map(str::to_owned));
        assert_eq!(said.as_deref(), coding, "{offer}");
        assert_eq!((counts().0 - before.0, counts().1 - before.1), (1, 0), "{offer}");
    }
    served.stop().await;
}

/// A connection that fills a head it held behind a planned answer holds no head again: one that
/// alternates a planned read with a route off the plan holds and fills one head, where one that
/// held the head behind each planned read would fill every other. A connection whose requests a
/// plan answers keeps holding each head behind the first. Every reply is the layered service's,
/// byte for byte but `Date`.
#[cfg(feature = "json")]
#[tokio::test(flavor = "current_thread")]
async fn a_connection_that_fills_a_held_head_holds_none_after_it() {
    use crate::h1::head::PLANNED_WRITES;
    use crate::h1::{DEFERRED_HEADS, FILLED_HEADS};
    #[derive(crate::Route)]
    #[route("/api/read/{id}")]
    struct Read {
        id: u32,
    }
    #[derive(crate::Route)]
    #[route("/api/lines")]
    struct Lines;
    let app = || {
        App::new(Routes::new()).dev(false).api::<ApiRoot>(|api| {
            api.route::<Read>(crate::route::get(|crate::Params(at): crate::Params<Read>| async move { crate::Json(at.id) }))
                .route::<Lines>(crate::route::get(|headers: http::HeaderMap| async move {
                    headers.iter().map(|(name, value)| format!("{name}={}\n", value.to_str().unwrap())).collect::<String>()
                }))
        })
    };
    let native = Served::start(app(), true).await;
    let eager =
        Served::start(app().layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })), true)
            .await;
    let browser = "Host: localhost\r\nUser-Agent: Firefox\r\nAccept: application/json\r\nAccept-Language: en-US\r\nAccept-Encoding: identity\r\nReferer: http://localhost/\r\nSec-Fetch-Dest: empty\r\nSec-Fetch-Mode: cors\r\nSec-Fetch-Site: same-origin\r\nPriority: u=4\r\n";
    let read = |id: usize| format!("GET /api/read/{id} HTTP/1.1\r\n{browser}\r\n");
    let lines = format!("GET /api/lines HTTP/1.1\r\n{browser}\r\n");
    let close = "GET /api/read/9 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
    // Requests, then the heads the native connection holds and fills, and its planned answers.
    let alternating: String = (0..4).map(|id| format!("{}{lines}", read(id))).collect::<String>() + close;
    let planned: String = (0..8).map(read).collect::<String>() + close;
    let offs: String = (0..4).map(|_| lines.clone()).collect::<String>() + close;
    for (label, request, counted, answers) in [
        ("alternating with a route off the plan", alternating, (1, 1), 5),
        ("a planned read on every request", planned, (8, 0), 9),
        ("off the plan, then a planned read", offs, (0, 0), 1),
    ] {
        let mut replies = Vec::new();
        for (server, own) in [(&native, true), (&eager, false)] {
            let (deferred, filled, writes) = (DEFERRED_HEADS.get(), FILLED_HEADS.get(), PLANNED_WRITES.get());
            let reply = server.closed(&request).await;
            assert!(statuses(&reply).iter().all(|&status| status == 200), "{label}: {reply}");
            let got = (DEFERRED_HEADS.get() - deferred, FILLED_HEADS.get() - filled);
            // The layered service plans nothing its connection sees, so it holds no head.
            assert_eq!(got, if own { counted } else { (0, 0) }, "{label}, own: {own}");
            assert_eq!(PLANNED_WRITES.get() - writes, if own { answers } else { 0 }, "{label}, own: {own}");
            replies.push(undated(reply.as_bytes()));
        }
        assert_eq!(replies[0], replies[1], "{label}");
    }
    native.stop().await;
    eager.stop().await;
}

/// A planned `Json<T>` write behind a planned answer comes with its head's lines held outside its
/// map, and its reader still reads the request's `Content-Type`: the plan puts that line in the
/// map as it is called (`crate::h1::fill_type`), while the lines are the connection's, not as the
/// write's future runs, after the call that held them has returned and let them go.
#[cfg(feature = "json")]
#[tokio::test(flavor = "current_thread")]
async fn a_held_json_write_reads_its_content_type() {
    use crate::h1::head::PLANNED_WRITES;
    use crate::h1::{DEFERRED_HEADS, FILLED_HEADS};
    #[derive(crate::Route)]
    #[route("/api/sum/{id}")]
    struct Sum {
        id: u32,
    }
    let app = App::new(Routes::new()).dev(false).policy(crate::security::Policy::new().host("localhost")).api::<ApiRoot>(|api| {
        api.route::<Sum>(crate::route::post(|crate::Params(at): crate::Params<Sum>, crate::Json(n): crate::Json<i64>| async move {
            crate::Json(i64::from(at.id) + n)
        }))
    });
    let served = Served::start(app, true).await;
    let write = |id: u32, body: &str, close: &str| {
        format!(
            "POST /api/sum/{id} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{close}\r\n{body}",
            body.len()
        )
    };
    let (deferred, filled, writes) = (DEFERRED_HEADS.get(), FILLED_HEADS.get(), PLANNED_WRITES.get());
    let request = write(1, "20", "") + &write(7, "35", "Connection: close\r\n");
    let reply = served.closed(&request).await;
    assert_eq!(statuses(&reply), [200, 200], "{reply}");
    assert!(reply.ends_with("\r\n\r\n42"), "{reply}");
    let counted = (DEFERRED_HEADS.get() - deferred, FILLED_HEADS.get() - filled);
    assert_eq!(counted, (1, 0), "the second head is held, and the plan answers it");
    assert_eq!(PLANNED_WRITES.get() - writes, 2);
    served.stop().await;
}

/// A JSON write's reply and side effects through native connections on both sides, the planned
/// one and one behind an outer layer, which takes the stages: every reply equal but `Date`, the
/// handler run as often, and the plan's handler taken only past the host and same-origin checks. Each client
/// waits for the reply's first byte before it half-closes, so no case probes a waiting handler.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_write_wire_matches_the_layered_service() {
    use super::api::planned_write_app;
    use crate::app::{PLANNED_REFUSALS, PLANNED_WRITE_RUNS};
    use crate::h1::head::PLANNED_WRITES;
    let policy = || crate::security::Policy::new().host("localhost").allow_origin("https://partner.example");
    let (planned, staged) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let native = Served::start(planned_write_app(planned.clone(), policy()), true).await;
    let eager = Served::start(
        planned_write_app(staged.clone(), policy())
            .layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
        true,
    )
    .await;
    let json = "Content-Type: application/json\r\n";
    let fixed = |line: &str, fields: &str, body: &str| {
        format!("{line} HTTP/1.1\r\nHost: localhost\r\n{fields}Content-Length: {}\r\n\r\n{body}", body.len())
    };
    let chunked = |fields: &str, chunks: &str| {
        format!("POST /api/write/7 HTTP/1.1\r\nHost: localhost\r\n{fields}Transfer-Encoding: chunked\r\n\r\n{chunks}")
    };
    let post = "POST /api/write/7";
    let browser = "Origin: http://localhost\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nSec-Fetch-Dest: empty\r\nUser-Agent: Firefox\r\nAccept: */*\r\nAccept-Language: en-US\r\nAccept-Encoding: identity\r\nReferer: http://localhost/\r\n";
    // Label, request, status, whether the plan takes it, and whether the handler runs.
    let cases = [
        ("fixed body", fixed(post, json, "20"), 200, true, true),
        ("absolute target", fixed("POST http://localhost/api/write/7", json, "20"), 200, true, true),
        ("chunked body", chunked(json, "2\r\n20\r\n0\r\n\r\n"), 200, true, true),
        ("chunked in pieces", chunked(json, "1\r\n2\r\n1\r\n0\r\n0\r\n\r\n"), 200, true, true),
        ("chunked with extensions", chunked(json, "2;a=b\r\n20\r\n0\r\n\r\n"), 200, true, true),
        ("JSON type with a charset", fixed(post, "Content-Type: application/json; charset=utf-8\r\n", "20"), 200, true, true),
        ("same-origin page", fixed(post, &format!("{json}Origin: http://localhost\r\n"), "20"), 200, true, true),
        ("same-origin browser fetch", fixed(post, &format!("{json}{browser}"), "20"), 200, true, true),
        (
            "same-origin absolute",
            fixed("POST http://localhost/api/write/7", &format!("{json}Origin: http://localhost\r\n"), "20"),
            200,
            true,
            true,
        ),
        ("forwarded", fixed(post, &format!("{json}X-Forwarded-For: 192.0.2.7\r\n"), "20"), 200, true, true),
        ("allowed partner origin", fixed(post, &format!("{json}Origin: https://partner.example\r\n"), "20"), 200, true, true),
        (
            "allowed partner fetch",
            fixed(post, &format!("{json}Origin: https://partner.example\r\nSec-Fetch-Site: cross-site\r\n"), "20"),
            200,
            true,
            true,
        ),
        ("empty fixed body", fixed(post, json, ""), 400, true, false),
        ("empty chunked body", chunked(json, "0\r\n\r\n"), 400, true, false),
        ("not JSON", fixed(post, json, "xx"), 400, true, false),
        ("not the type", fixed(post, json, "\"a\""), 422, true, false),
        ("over the limit", fixed(post, json, "11111111111111111111"), 413, true, false),
        ("chunked over the limit", chunked(json, "14\r\n11111111111111111111\r\n0\r\n\r\n"), 413, true, false),
        ("text type", fixed(post, "Content-Type: text/plain\r\n", "20"), 415, true, false),
        ("no type", fixed(post, "", "20"), 415, true, false),
        ("unreadable parameter", fixed("POST /api/write/x", json, "20"), 400, true, false),
        ("handler past its deadline", fixed("POST /api/write/0", json, "20"), 503, true, true),
        ("handler panics", fixed("POST /api/write/1", json, "20"), 500, true, true),
        ("cross-site origin", fixed(post, &format!("{json}Origin: https://elsewhere.test\r\n"), "20"), 403, false, false),
        (
            "cross-site coding offer",
            fixed(post, &format!("{json}Origin: https://elsewhere.test\r\nAccept-Encoding: gzip\r\n"), "20"),
            403,
            false,
            false,
        ),
        (
            "cross-site absolute",
            fixed("POST http://localhost/api/write/7", &format!("{json}Origin: https://elsewhere.test\r\n"), "20"),
            403,
            false,
            false,
        ),
        (
            "cross-site chunked",
            chunked(&format!("{json}Origin: https://elsewhere.test\r\n"), "2\r\n20\r\n0\r\n\r\n"),
            403,
            false,
            false,
        ),
        ("cross-site empty", fixed(post, &format!("{json}Origin: https://elsewhere.test\r\n"), ""), 403, false, false),
        ("null origin", fixed(post, &format!("{json}Origin: null\r\n"), "20"), 403, false, false),
        ("cross-site fetch", fixed(post, &format!("{json}Sec-Fetch-Site: cross-site\r\n"), "20"), 403, false, false),
        // Spellings no arm of the head's matches, which `http` reads and still marks for the check.
        ("cross-site fetch in capitals", fixed(post, &format!("{json}SEC-FETCH-SITE: cross-site\r\n"), "20"), 403, false, false),
        (
            "cross-site origin in capitals",
            fixed(post, &format!("{json}ORIGIN: https://elsewhere.test\r\n"), "20"),
            403,
            false,
            false,
        ),
        (
            "cross-site with a cookie",
            fixed(post, &format!("{json}Origin: https://elsewhere.test\r\nCookie: a=b\r\n"), "20"),
            403,
            false,
            false,
        ),
        ("disallowed Host", fixed(post, json, "20").replace("Host: localhost", "Host: elsewhere.test"), 421, false, false),
        ("absolute target elsewhere", fixed("POST http://elsewhere.test/api/write/7", json, "20"), 421, false, false),
        (
            "two hosts",
            fixed(post, json, "20").replace("Host: localhost\r\n", "Host: localhost\r\nHost: localhost\r\n"),
            400,
            false,
            false,
        ),
        // The check reads the first `Origin` line, from the map or from the held lines.
        (
            "two origins, its own first",
            fixed(post, &format!("{json}Origin: http://localhost\r\nOrigin: https://elsewhere.test\r\n"), "20"),
            200,
            true,
            true,
        ),
        (
            "two origins, another's first",
            fixed(post, &format!("{json}Origin: https://elsewhere.test\r\nOrigin: http://localhost\r\n"), "20"),
            403,
            false,
            false,
        ),
        (
            "cross-site with authorization",
            fixed(post, &format!("{json}Origin: https://elsewhere.test\r\nAuthorization: Bearer test\r\n"), "20"),
            403,
            false,
            false,
        ),
        (
            "cross-site fetch with a cookie",
            fixed(post, &format!("{json}Sec-Fetch-Site: cross-site\r\nCookie: session=1\r\n"), "20"),
            403,
            false,
            false,
        ),
        ("cookie", fixed(post, &format!("{json}Cookie: a=b\r\n"), "20"), 200, true, true),
        ("authorization", fixed(post, &format!("{json}Authorization: Bearer test\r\n"), "20"), 200, true, true),
        (
            "both credentials",
            fixed(post, &format!("{json}Cookie: session=1; corten-zone=America/Chicago\r\nAuthorization: Bearer test\r\n"), "20"),
            200,
            true,
            true,
        ),
        ("credentialed browser fetch", fixed(post, &format!("{json}{browser}Cookie: session=1\r\n"), "20"), 200, true, true),
        (
            "partner with a cookie",
            fixed(post, &format!("{json}Origin: https://partner.example\r\nCookie: a=b\r\n"), "20"),
            200,
            true,
            true,
        ),
        ("cookie, not JSON", fixed(post, &format!("{json}Cookie: a=b\r\n"), "xx"), 400, true, false),
        ("cookie, not the type", fixed(post, &format!("{json}Cookie: a=b\r\n"), "\"a\""), 422, true, false),
        ("cookie, over the limit", fixed(post, &format!("{json}Cookie: a=b\r\n"), "11111111111111111111"), 413, true, false),
        ("cookie, text type", fixed(post, "Content-Type: text/plain\r\nCookie: a=b\r\n", "20"), 415, true, false),
        ("cookie, past its deadline", fixed("POST /api/write/0", &format!("{json}Cookie: a=b\r\n"), "20"), 503, true, true),
        (
            "authorization, panics",
            fixed("POST /api/write/1", &format!("{json}Authorization: Bearer t\r\n"), "20"),
            500,
            true,
            true,
        ),
        (
            "cookie, disallowed Host",
            fixed(post, &format!("{json}Cookie: a=b\r\n"), "20").replace("Host: localhost", "Host: elsewhere.test"),
            421,
            false,
            false,
        ),
        ("coding offer", fixed(post, &format!("{json}Accept-Encoding: gzip\r\n"), "20"), 200, true, true),
        (
            "coding offers repeated",
            fixed(post, &format!("{json}Accept-Encoding: identity\r\nAccept-Encoding: gzip\r\n"), "20"),
            200,
            true,
            true,
        ),
        ("coding offer empty", fixed(post, &format!("{json}Accept-Encoding:\r\n"), "20"), 200, true, true),
        ("expect", fixed(post, &format!("{json}Expect: 100-continue\r\n"), "20"), 200, false, true),
        ("unknown field", fixed(post, &format!("{json}X-Api-Key: probe\r\n"), "20"), 200, false, true),
        ("HTTP/1.0", fixed(post, json, "20").replace("HTTP/1.1", "HTTP/1.0"), 200, false, true),
    ];
    // Each case alone, and behind a write the plan answers on the same connection, which has the
    // native connection hold a head the plan may answer outside its map
    // (`crate::h1::head::Fields`): every HTTP/1.1 head here with `Host` and no name the write
    // declines on stays held, including coding offers whose winner the plan applies.
    let first = fixed(post, json, "20");
    for (label, request, status, plan, runs) in cases {
        let held = !matches!(label, "expect" | "unknown field" | "HTTP/1.0");
        for behind in [false, true] {
            let mut replies = Vec::new();
            for (server, count, ran) in [(&native, &planned, true), (&eager, &staged, false)] {
                let (writes, plans, before) = (PLANNED_WRITES.get(), PLANNED_WRITE_RUNS.get(), count.load(SeqCst));
                let refusals = PLANNED_REFUSALS.get();
                let (deferred, filled) = (crate::h1::DEFERRED_HEADS.get(), crate::h1::FILLED_HEADS.get());
                let mut client = TcpStream::connect(server.addr).await.unwrap();
                let sent = if behind { format!("{first}{request}") } else { request.clone() };
                client.write_all(sent.as_bytes()).await.unwrap();
                assert_eq!(tokio::time::timeout(SOON, client.peek(&mut [0])).await.unwrap().unwrap(), 1, "{label}");
                client.shutdown().await.unwrap();
                let (reply, closed) = read(&mut client, SOON).await;
                assert!(closed, "{label}: {reply:?}");
                assert_eq!(statuses(&reply).last(), Some(&status), "{label}: {reply:?}");
                let ahead = usize::from(behind);
                let planned_here = ran && plan;
                assert_eq!(PLANNED_WRITE_RUNS.get() - plans, usize::from(ran) * ahead + usize::from(planned_here), "{label}");
                let wrote = usize::from(planned_here && status == 200);
                assert_eq!(PLANNED_WRITES.get() - writes, usize::from(ran) * ahead + wrote, "{label}");
                // The plan answers the same-origin check's refusals itself, credentials or not,
                // with the stages' bytes; a refused host is the stages' to answer.
                let refused_here = ran && status == 403;
                assert_eq!(PLANNED_REFUSALS.get() - refusals, usize::from(refused_here), "{label}: planned refusals");
                assert_eq!(count.load(SeqCst) - before, ahead + usize::from(runs), "{label}: handler runs");
                let held_here = ran && behind && held;
                let filled_here = held_here && !plan && status != 403;
                let counted = (crate::h1::DEFERRED_HEADS.get() - deferred, crate::h1::FILLED_HEADS.get() - filled);
                assert_eq!(counted, (usize::from(held_here), usize::from(filled_here)), "{label}, behind: {behind}");
                if status == 200 {
                    assert!(reply.ends_with("\r\n\r\n27"), "{label}: {reply:?}");
                }
                replies.push(undated(reply.as_bytes()));
            }
            assert_eq!(replies[0], replies[1], "{label}, behind: {behind}");
        }
    }
    native.stop().await;
    eager.stop().await;
}

/// A planned JSON write applies the one negotiation to a long answer as well as a short one.
#[cfg(all(feature = "json", feature = "compress-rust"))]
#[tokio::test]
async fn planned_json_write_coding_offer_codes_a_long_answer() {
    use super::api::planned_write_app;
    use crate::app::PLANNED_WRITE_RUNS;
    let policy = || crate::security::Policy::new().host("localhost");
    let native = Served::start(planned_write_app(Arc::new(AtomicUsize::new(0)), policy()), true).await;
    let eager = Served::start(
        planned_write_app(Arc::new(AtomicUsize::new(0)), policy())
            .layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
        true,
    )
    .await;
    let request = b"POST /api/write/2 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nAccept-Encoding: identity\r\nAccept-Encoding: gzip, deflate\r\nContent-Length: 2\r\nConnection: close\r\n\r\n20";
    let before = PLANNED_WRITE_RUNS.get();
    let planned = native.closed_bytes(request).await;
    assert_eq!(PLANNED_WRITE_RUNS.get() - before, 1);
    let staged = eager.closed_bytes(request).await;
    assert_eq!(undated(&planned), undated(&staged));
    let head = String::from_utf8_lossy(&planned[..planned.windows(4).position(|part| part == b"\r\n\r\n").unwrap() + 4])
        .to_ascii_lowercase();
    assert!(head.contains("\r\ncontent-encoding: gzip\r\n"), "{head}");
    assert!(head.contains("\r\nvary: accept-encoding\r\n"), "{head}");
}

/// Planned text writers apply the same threshold-selected coding as the stages to long `String`
/// and `Bytes` answers. An identity-only offer remains byte-for-byte equal too, including the
/// stages' response when identity is explicitly forbidden without an acceptable coding.
#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn planned_text_write_coding_offers_code_long_string_and_bytes_answers() {
    use super::api::planned_text_write_app;
    let policy = || crate::security::Policy::new().host("localhost");
    let native = Served::start(planned_text_write_app(Arc::new(AtomicUsize::new(0)), policy()), true).await;
    let eager = Served::start(
        planned_text_write_app(Arc::new(AtomicUsize::new(0)), policy())
            .layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
        true,
    )
    .await;
    for route in ["text", "bytes"] {
        for (offer, coding) in [("gzip", Some("gzip")), ("br", Some("br")), ("identity;q=0", None)] {
            let request = format!(
                "POST /api/{route}/2 HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: {offer}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n20"
            );
            let before = crate::app::PLANNED_WRITE_RUNS.get();
            let planned = native.closed_bytes(request.as_bytes()).await;
            assert_eq!(crate::app::PLANNED_WRITE_RUNS.get() - before, 1, "{route}, {offer}: planned");
            let staged = eager.closed_bytes(request.as_bytes()).await;
            assert_eq!(undated(&planned), undated(&staged), "{route}, {offer}");
            assert!(planned.len() > 100, "{route}, {offer}: long answer");
            let head_end = planned.windows(4).position(|part| part == b"\r\n\r\n").unwrap() + 4;
            let head = String::from_utf8_lossy(&planned[..head_end]).to_ascii_lowercase();
            match coding {
                Some(coding) => {
                    assert!(head.contains(&format!("\r\ncontent-encoding: {coding}\r\n")), "{route}, {offer}: {head}")
                }
                None => assert!(!head.contains("\r\ncontent-encoding:"), "{route}, {offer}: {head}"),
            }
        }
    }
    native.stop().await;
    eager.stop().await;
}

/// A long answer, a long 400 and a long same-origin refusal take the stages' coding, whether the
/// offer is read from the map (a connection's first head) or from the lines kept outside it (one
/// behind a planned answer): each coding built in, and gzip tied with brotli on each side of 16 KiB.
#[cfg(all(feature = "json", feature = "compress-rust"))]
#[tokio::test]
async fn planned_write_codes_answers_failures_and_refusals_from_held_lines() {
    use crate::app::{PLANNED_REFUSALS, PLANNED_WRITE_RUNS};
    #[derive(crate::Route)]
    #[route("/api/long/{size}")]
    struct Long {
        size: u32,
    }
    let app = || {
        App::new(Routes::new()).dev(false).policy(crate::security::Policy::new().host("localhost")).api::<ApiRoot>(|api| {
            api.errors(|status, _| format!("{status}{}", " failed".repeat(300))).route::<Long>(crate::route::post(
                |crate::Params(at): crate::Params<Long>, _: String| async move { "x".repeat(at.size as usize) },
            ))
        })
    };
    let native = Served::start(app(), true).await;
    let eager =
        Served::start(app().layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })), true)
            .await;
    let zstd = cfg!(feature = "compress").then_some("zstd");
    // The offer, and its coding up to 16 KiB and past it.
    let offers = [
        ("gzip", Some("gzip"), Some("gzip")),
        ("br", Some("br"), Some("br")),
        ("zstd", zstd, zstd),
        ("gzip, br", Some("gzip"), Some("br")),
        ("gzip, deflate, br, zstd", zstd.or(Some("gzip")), zstd.or(Some("br"))),
        ("identity", None, None),
    ];
    let cases = [
        ("16384", "", 200, false),
        ("16385", "", 200, true),
        ("x", "", 400, false),
        ("16384", "Origin: https://elsewhere.test\r\n", 403, false),
    ];
    let first = "POST /api/long/1 HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\n\r\n";
    for (offer, short, long) in offers {
        for (size, origin, status, past) in cases {
            let request = format!(
                "POST /api/long/{size} HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: {offer}\r\n{origin}Content-Length: 0\r\nConnection: close\r\n\r\n"
            );
            for behind in [false, true] {
                let case = format!("{offer}, {size}, {status}, behind: {behind}");
                let sent = if behind { format!("{first}{request}") } else { request.clone() };
                let (runs, refusals) = (PLANNED_WRITE_RUNS.get(), PLANNED_REFUSALS.get());
                let (held, filled) = (crate::h1::DEFERRED_HEADS.get(), crate::h1::FILLED_HEADS.get());
                let planned = native.closed_bytes(&sent).await;
                let refused = usize::from(status == 403);
                assert_eq!(PLANNED_WRITE_RUNS.get() - runs, usize::from(behind) + 1 - refused, "{case}");
                assert_eq!(PLANNED_REFUSALS.get() - refusals, refused, "{case}");
                let heads = (crate::h1::DEFERRED_HEADS.get() - held, crate::h1::FILLED_HEADS.get() - filled);
                assert_eq!(heads, (usize::from(behind), 0), "{case}: held and filled");
                let staged = eager.closed_bytes(&sent).await;
                assert_eq!(undated(&planned), undated(&staged), "{case}");
                let reply = String::from_utf8_lossy(&planned).to_ascii_lowercase();
                assert!(reply.contains(&format!("http/1.1 {status} ")), "{case}: {reply}");
                match if past { long } else { short } {
                    Some(coding) => assert!(reply.contains(&format!("\r\ncontent-encoding: {coding}\r\n")), "{case}: {reply}"),
                    None => assert!(!reply.contains("content-encoding"), "{case}: {reply}"),
                }
            }
        }
    }
    native.stop().await;
    eager.stop().await;
}

/// The text write plan against the same app behind an outer layer, which takes the stages, for a
/// `String` and a `Bytes` reader: every reply equal but `Date`, the handler run as often, and the
/// plan taken only past the host and same-origin checks, with the body's limit, deadline, panic
/// and UTF-8 refusals the stages' own. A text reader takes any content type, or none. Each client
/// waits for the reply's first byte before it half-closes, so no case probes a waiting handler.
#[tokio::test]
async fn planned_text_write_wire_matches_the_layered_service() {
    use super::api::planned_text_write_app;
    use crate::app::{PLANNED_REFUSALS, PLANNED_WRITE_RUNS};
    use crate::h1::head::PLANNED_WRITES;
    let policy = || crate::security::Policy::new().host("localhost").allow_origin("https://partner.example");
    let (planned, staged) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let native = Served::start(planned_text_write_app(planned.clone(), policy()), true).await;
    let eager = Served::start(
        planned_text_write_app(staged.clone(), policy())
            .layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
        true,
    )
    .await;
    let browser = "Origin: http://localhost\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nSec-Fetch-Dest: empty\r\nUser-Agent: Firefox\r\nAccept: */*\r\nAccept-Language: en-US\r\nAccept-Encoding: identity\r\nReferer: http://localhost/\r\nConnection: keep-alive\r\n";
    // `String` answers `{id}:{body}` and `Bytes` `{id}:{length}`.
    fn as_text(body: &[u8]) -> String {
        String::from_utf8_lossy(body).into_owned()
    }
    fn as_length(body: &[u8]) -> String {
        body.len().to_string()
    }
    for (route, answer) in [("text", as_text as fn(&[u8]) -> String), ("bytes", as_length)] {
        let fixed = |line: &str, fields: &str, body: &[u8]| {
            let mut request =
                format!("{line} HTTP/1.1\r\nHost: localhost\r\n{fields}Content-Length: {}\r\n\r\n", body.len()).into_bytes();
            request.extend_from_slice(body);
            request
        };
        let post = format!("POST /api/{route}/7");
        let at = |id: &str| format!("POST /api/{route}/{id}");
        let chunked = |fields: &str, chunks: &str| {
            format!("POST /api/{route}/7 HTTP/1.1\r\nHost: localhost\r\n{fields}Transfer-Encoding: chunked\r\n\r\n{chunks}")
                .into_bytes()
        };
        let cross = "Origin: https://elsewhere.test\r\n";
        let ok = |body: &[u8]| format!("7:{}", answer(body));
        // The refusals' bodies, the same with the `json` feature or without it.
        let refused = |status: u16| {
            match status {
                413 => r#"{"title":"Payload Too Large","status":413,"detail":"Failed to buffer the request body: length limit exceeded"}"#,
                400 => r#"{"title":"Bad Request","status":400,"detail":"Invalid URL: Cannot parse `x` to a `u32`","fields":{"id":"invalid value, expected u32"}}"#,
                503 => r#"{"title":"Service Unavailable","status":503}"#,
                500 => r#"{"title":"Internal Server Error","status":500}"#,
                403 => r#"{"title":"Forbidden","status":403,"detail":"Cross-site request refused."}"#,
                421 => "Misdirected request.",
                _ => unreachable!(),
            }
            .to_owned()
        };
        // Label, request, status, the answer's body, whether the plan takes it, and whether the
        // handler runs.
        let mut cases = vec![
            ("fixed body", fixed(&post, "", b"20"), 200, ok(b"20"), true, true),
            ("text type", fixed(&post, "Content-Type: text/plain\r\n", b"20"), 200, ok(b"20"), true, true),
            ("JSON type", fixed(&post, "Content-Type: application/json\r\n", b"20"), 200, ok(b"20"), true, true),
            ("empty body", fixed(&post, "", b""), 200, ok(b""), true, true),
            ("empty chunked body", chunked("", "0\r\n\r\n"), 200, ok(b""), true, true),
            ("absolute target", fixed(&format!("POST http://localhost/api/{route}/7"), "", b"20"), 200, ok(b"20"), true, true),
            ("chunked body", chunked("", "2\r\n20\r\n0\r\n\r\n"), 200, ok(b"20"), true, true),
            ("chunked in pieces", chunked("", "1\r\n2\r\n1\r\n0\r\n0\r\n\r\n"), 200, ok(b"20"), true, true),
            ("chunked with extensions", chunked("", "2;a=b\r\n20\r\n0\r\n\r\n"), 200, ok(b"20"), true, true),
            ("same-origin page", fixed(&post, "Origin: http://localhost\r\n", b"20"), 200, ok(b"20"), true, true),
            ("same-origin browser fetch", fixed(&post, browser, b"20"), 200, ok(b"20"), true, true),
            ("forwarded", fixed(&post, "X-Forwarded-For: 192.0.2.7\r\n", b"20"), 200, ok(b"20"), true, true),
            ("kept connection", fixed(&post, "Connection: keep-alive\r\n", b"20"), 200, ok(b"20"), true, true),
            ("allowed partner origin", fixed(&post, "Origin: https://partner.example\r\n", b"20"), 200, ok(b"20"), true, true),
            ("cookie", fixed(&post, "Cookie: a=b\r\n", b"20"), 200, ok(b"20"), true, true),
            ("authorization", fixed(&post, "Authorization: Bearer test\r\n", b"20"), 200, ok(b"20"), true, true),
            (
                "credentialed browser fetch",
                fixed(&post, &format!("{browser}Cookie: session=1\r\n"), b"20"),
                200,
                ok(b"20"),
                true,
                true,
            ),
            ("over the limit", fixed(&post, "", b"11111111111111111111"), 413, refused(413), true, false),
            ("chunked over the limit", chunked("", "14\r\n11111111111111111111\r\n0\r\n\r\n"), 413, refused(413), true, false),
            ("unreadable parameter", fixed(&at("x"), "", b"20"), 400, refused(400), true, false),
            ("handler past its deadline", fixed(&at("0"), "", b"20"), 503, refused(503), true, true),
            ("handler panics", fixed(&at("1"), "", b"20"), 500, refused(500), true, true),
            ("cross-site origin", fixed(&post, cross, b"20"), 403, refused(403), false, false),
            (
                "cross-site coding offer",
                fixed(&post, &format!("{cross}Accept-Encoding: gzip\r\n"), b"20"),
                403,
                refused(403),
                false,
                false,
            ),
            ("cross-site chunked", chunked(cross, "2\r\n20\r\n0\r\n\r\n"), 403, refused(403), false, false),
            (
                "cross-site with a cookie",
                fixed(&post, &format!("{cross}Cookie: a=b\r\n"), b"20"),
                403,
                refused(403),
                false,
                false,
            ),
            ("null origin", fixed(&post, "Origin: null\r\n", b"20"), 403, refused(403), false, false),
            ("cross-site fetch", fixed(&post, "Sec-Fetch-Site: cross-site\r\n", b"20"), 403, refused(403), false, false),
            (
                "disallowed Host",
                String::from_utf8(fixed(&post, "", b"20"))
                    .unwrap()
                    .replace("Host: localhost", "Host: elsewhere.test")
                    .into_bytes(),
                421,
                refused(421),
                false,
                false,
            ),
            (
                "absolute target elsewhere",
                fixed(&format!("POST http://elsewhere.test/api/{route}/7"), "", b"20"),
                421,
                refused(421),
                false,
                false,
            ),
            ("coding offer", fixed(&post, "Accept-Encoding: gzip\r\n", b"20"), 200, ok(b"20"), true, true),
            (
                "coding offers repeated",
                fixed(&post, "Accept-Encoding: identity\r\nAccept-Encoding: gzip\r\n", b"20"),
                200,
                ok(b"20"),
                true,
                true,
            ),
            ("coding offer empty", fixed(&post, "Accept-Encoding:\r\n", b"20"), 200, ok(b"20"), true, true),
            ("expect", fixed(&post, "Expect: 100-continue\r\n", b"20"), 200, ok(b"20"), false, true),
            ("unknown field", fixed(&post, "X-Api-Key: probe\r\n", b"20"), 200, ok(b"20"), false, true),
            (
                "HTTP/1.0",
                String::from_utf8(fixed(&post, "", b"20")).unwrap().replace("HTTP/1.1", "HTTP/1.0").into_bytes(),
                200,
                ok(b"20"),
                false,
                true,
            ),
        ];
        if route == "text" {
            // `String` refuses a body that is not UTF-8 before the handler runs.
            cases.push(("not UTF-8", fixed(&post, "", b"2\xff"), 400,
                String::from(r#"{"title":"Bad Request","status":400,"detail":"Request body didn't contain valid UTF-8: invalid utf-8 sequence of 1 bytes from index 1"}"#),
                true,
                false,
            ));
        } else {
            // `Bytes` takes it as it is.
            cases.push(("not UTF-8", fixed(&post, "", b"2\xff"), 200, ok(b"2\xff"), true, true));
        }
        for (label, request, status, body, plan, runs) in cases {
            let label = format!("{route}, {label}");
            let mut replies = Vec::new();
            for (server, count, ran) in [(&native, &planned, true), (&eager, &staged, false)] {
                let (writes, plans, before) = (PLANNED_WRITES.get(), PLANNED_WRITE_RUNS.get(), count.load(SeqCst));
                let refusals = PLANNED_REFUSALS.get();
                let mut client = TcpStream::connect(server.addr).await.unwrap();
                client.write_all(&request).await.unwrap();
                assert_eq!(tokio::time::timeout(SOON, client.peek(&mut [0])).await.unwrap().unwrap(), 1, "{label}");
                client.shutdown().await.unwrap();
                let (reply, closed) = read(&mut client, SOON).await;
                assert!(closed, "{label}: {reply:?}");
                assert_eq!(statuses(&reply).last(), Some(&status), "{label}: {reply:?}");
                let planned_here = ran && plan;
                assert_eq!(PLANNED_WRITE_RUNS.get() - plans, usize::from(planned_here), "{label}");
                assert_eq!(PLANNED_WRITES.get() - writes, usize::from(planned_here && status == 200), "{label}");
                assert_eq!(PLANNED_REFUSALS.get() - refusals, usize::from(ran && status == 403), "{label}: planned refusals");
                assert_eq!(count.load(SeqCst) - before, usize::from(runs), "{label}: handler runs");
                // Every answer's body, past an interim 100 Continue's head.
                let last = &reply[reply.rfind("HTTP/1.").unwrap()..];
                assert_eq!(&last[last.find("\r\n\r\n").unwrap() + 4..], body, "{label}: {reply:?}");
                replies.push(undated(reply.as_bytes()));
            }
            assert_eq!(replies[0], replies[1], "{label}");
        }
    }
    native.stop().await;
    eager.stop().await;
}

/// The write plan's cross shapes, a `Json<T>` reader answering text and a `String` or `Bytes`
/// reader answering `Json<T>`, against the same app behind an outer layer, which takes the stages:
/// every reply equal but `Date`, its body the expected one, the handler run as often, and the plan
/// taken only where its fields, host and same-origin checks admit the write.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_cross_write_wire_matches_the_layered_service() {
    use super::api::planned_cross_write_app;
    use crate::app::{PLANNED_REFUSALS, PLANNED_WRITE_RUNS};
    use crate::h1::head::PLANNED_WRITES;
    let (planned, staged) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let native = Served::start(planned_cross_write_app(planned.clone()), true).await;
    let eager = Served::start(
        planned_cross_write_app(staged.clone())
            .layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
        true,
    )
    .await;
    let json = "Content-Type: application/json\r\n";
    let browser = "Origin: http://localhost\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nUser-Agent: Firefox\r\nAccept: */*\r\nAccept-Encoding: identity\r\n";
    let forbidden = r#"{"title":"Forbidden","status":403,"detail":"Cross-site request refused."}"#;
    for (route, answer, reads_json) in
        [("json-text", "sum 27", true), ("string-json", "\"7:20\"", false), ("bytes-json", "\"7:2\"", false)]
    {
        let fixed =
            |fields: &str| format!("POST /api/{route}/7 HTTP/1.1\r\nHost: localhost\r\n{fields}Content-Length: 2\r\n\r\n20");
        // Label, request, status, the answer's body (`None`: the stages' own, compared below),
        // whether the plan takes it, and whether the handler runs.
        let cases = [
            ("JSON type", fixed(json), 200, Some(answer), true, true),
            ("browser fetch", fixed(&format!("{json}{browser}")), 200, Some(answer), true, true),
            ("cookie", fixed(&format!("{json}Cookie: a=b\r\n")), 200, Some(answer), true, true),
            (
                "text type",
                fixed("Content-Type: text/plain\r\n"),
                if reads_json { 415 } else { 200 },
                (!reads_json).then_some(answer),
                true,
                !reads_json,
            ),
            (
                "cross-site origin",
                fixed(&format!("{json}Origin: https://elsewhere.test\r\n")),
                403,
                Some(forbidden),
                false,
                false,
            ),
            ("coding offer", fixed(&format!("{json}Accept-Encoding: gzip, deflate\r\n")), 200, Some(answer), true, true),
            (
                "coding offers repeated",
                fixed(&format!("{json}Accept-Encoding: identity\r\nAccept-Encoding: gzip, deflate\r\n")),
                200,
                Some(answer),
                true,
                true,
            ),
            ("coding offer empty", fixed(&format!("{json}Accept-Encoding:\r\n")), 200, Some(answer), true, true),
            ("unknown field", fixed(&format!("{json}X-Api-Key: probe\r\n")), 200, Some(answer), false, true),
            (
                "trace fields",
                fixed(&format!("X-Request-Id: 1\r\nTraceparent: 00-1-2-01\r\n{json}")),
                200,
                Some(answer),
                false,
                true,
            ),
        ];
        for (label, request, status, body, plan, runs) in cases {
            let label = format!("{route}, {label}");
            let mut replies = Vec::new();
            for (server, count, ran) in [(&native, &planned, true), (&eager, &staged, false)] {
                let (writes, plans, before) = (PLANNED_WRITES.get(), PLANNED_WRITE_RUNS.get(), count.load(SeqCst));
                let refusals = PLANNED_REFUSALS.get();
                let mut client = TcpStream::connect(server.addr).await.unwrap();
                client.write_all(request.as_bytes()).await.unwrap();
                assert_eq!(tokio::time::timeout(SOON, client.peek(&mut [0])).await.unwrap().unwrap(), 1, "{label}");
                client.shutdown().await.unwrap();
                let (reply, closed) = read(&mut client, SOON).await;
                assert!(closed, "{label}: {reply:?}");
                assert_eq!(statuses(&reply).last(), Some(&status), "{label}: {reply:?}");
                let planned_here = ran && plan;
                assert_eq!(PLANNED_WRITE_RUNS.get() - plans, usize::from(planned_here), "{label}");
                assert_eq!(PLANNED_WRITES.get() - writes, usize::from(planned_here && status == 200), "{label}");
                assert_eq!(PLANNED_REFUSALS.get() - refusals, usize::from(ran && status == 403), "{label}: planned refusals");
                assert_eq!(count.load(SeqCst) - before, usize::from(runs), "{label}: handler runs");
                if let Some(body) = body {
                    assert_eq!(&reply[reply.find("\r\n\r\n").unwrap() + 4..], body, "{label}: {reply:?}");
                }
                replies.push(undated(reply.as_bytes()));
            }
            assert_eq!(replies[0], replies[1], "{label}");
        }
    }
    native.stop().await;
    eager.stop().await;
}

/// Bodies the handler never reads or refuses (one over the limit, a refused parameter, a body that
/// is not UTF-8) leave the connection kept and the next request whole after a planned text write,
/// as after the stages.
#[tokio::test]
async fn planned_text_write_pipeline_matches_the_layered_service() {
    use super::api::planned_text_write_app;
    use crate::app::PLANNED_WRITE_RUNS;
    use crate::h1::head::PLANNED_WRITES;
    let app = |runs| planned_text_write_app(runs, crate::security::Policy::new().host("localhost"));
    let native = Served::start(app(Arc::new(AtomicUsize::new(0))), true).await;
    let eager = Served::start(
        app(Arc::new(AtomicUsize::new(0)))
            .layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
        true,
    )
    .await;
    let post = |target: &str, fields: &str, body: &[u8]| {
        let mut request =
            format!("POST {target} HTTP/1.1\r\nHost: localhost\r\n{fields}Content-Length: {}\r\n\r\n", body.len()).into_bytes();
        request.extend_from_slice(body);
        request
    };
    let request = [
        post("/api/text/7", "", b"20"),
        // Declined from the connection's note between planned writes: a name off the list.
        post("/api/text/7", "X-Api-Key: probe\r\n", b"20"),
        post("/api/text/7", "", b"11111111111111111111"),
        post("/api/bytes/7", "", b"20"),
        // And a coding offer.
        post("/api/bytes/7", "Accept-Encoding: gzip, deflate\r\n", b"20"),
        post("/api/text/x", "", b"20"),
        post("/api/text/7", "", b"21"),
        post("/api/text/7", "", b"2\xff"),
        post("/api/bytes/7", "", b"2\xff"),
        post("/api/text/7", "Origin: https://elsewhere.test\r\n", b"20"),
        b"GET /api/missing HTTP/1.1\r\nHost: localhost\r\n\r\n".to_vec(),
        post("/api/text/7", "Connection: close\r\n", b"22"),
    ]
    .concat();
    let (writes, plans, refusals) = (PLANNED_WRITES.get(), PLANNED_WRITE_RUNS.get(), crate::app::PLANNED_REFUSALS.get());
    let got = native.closed(&request).await;
    let taken =
        || (PLANNED_WRITES.get() - writes, PLANNED_WRITE_RUNS.get() - plans, crate::app::PLANNED_REFUSALS.get() - refusals);
    let expected = eager.closed(&request).await;
    assert_eq!(undated(got.as_bytes()), undated(expected.as_bytes()));
    assert_eq!(statuses(&got), [200, 200, 413, 200, 200, 400, 200, 400, 200, 403, 404, 200], "{got:?}");
    // Six answered by the plan with a 200, nine taken by it, one of them refused, and the two
    // the note declined answered by the stages; the layer took the stages.
    assert_eq!(taken(), (6, 9, 1));
    native.stop().await;
    eager.stop().await;
}

/// A write on a route that names stages it goes without, planned: byte for byte what the stages
/// answer with the same words, for an answer, a coding offer the route does not take, each refusal
/// and a body that stops arriving. The API names an origin, so its write that keeps them is the
/// stages' on both.
#[tokio::test]
async fn a_planned_named_write_matches_the_layered_service() {
    use super::words::words_write_app;
    use crate::app::{PLANNED_REFUSALS, PLANNED_WRITE_RUNS};
    let native = Served::start(words_write_app(), true).await;
    let eager = Served::start(
        words_write_app().layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
        true,
    )
    .await;
    for (path, named) in [("/api/own", true), ("/api/both", true), ("/api/kept", false)] {
        let post = |fields: &str, body: &[u8]| {
            let mut request =
                format!("POST {path} HTTP/1.1\r\nHost: localhost\r\n{fields}Content-Length: {}\r\n\r\n", body.len()).into_bytes();
            request.extend_from_slice(body);
            request
        };
        let near = if named { 403 } else { 200 };
        let request = [
            post("", b"20"),
            post("Accept-Encoding: gzip, deflate, br\r\n", b"20"),
            post("X-Api-Key: probe\r\n", b"20"),
            post("Origin: https://near.example\r\n", b"20"),
            post("Origin: https://elsewhere.test\r\n", b"20"),
            post("", b"11111111111111111"),
            post("", b"2\xff"),
            post("Connection: close\r\n", b"22"),
        ]
        .concat();
        let (runs, refusals) = (PLANNED_WRITE_RUNS.get(), PLANNED_REFUSALS.get());
        let got = native.closed(&request).await;
        let taken = (PLANNED_WRITE_RUNS.get() - runs, PLANNED_REFUSALS.get() - refusals);
        let expected = eager.closed(&request).await;
        assert_eq!(undated(got.as_bytes()), undated(expected.as_bytes()), "{path}");
        assert_eq!(statuses(&got), [200, 200, 200, near, 403, 413, 400, 200], "{path}: {got:?}");
        // The key is off the plan's list; the two sites' writes are the plan's own refusals.
        assert_eq!(taken, if named { (5, 2) } else { (0, 0) }, "{path}");
        let stalled = format!("POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n2");
        let (got, closed) = native.within(&stalled, Duration::from_secs(2)).await;
        let (expected, ended) = eager.within(&stalled, Duration::from_secs(2)).await;
        assert_eq!(statuses(&got), [408], "{path}: {got:?}");
        assert_eq!((undated(got.as_bytes()), closed), (undated(expected.as_bytes()), ended), "{path}");
    }
    native.stop().await;
    eager.stop().await;
}

/// A text body that stops arriving is the stages' 408 at the scope's deadline, and a handler that
/// waits past it their 503, on the plan as on the stages; the connection ends as it does there.
#[tokio::test]
async fn planned_text_write_deadline_matches_the_layered_service() {
    use super::api::planned_text_write_app;
    use crate::app::PLANNED_WRITE_RUNS;
    let app = |runs| planned_text_write_app(runs, crate::security::Policy::new().host("localhost"));
    let (planned, staged) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let native = Served::start(app(planned.clone()), true).await;
    let eager = Served::start(
        app(staged.clone()).layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
        true,
    )
    .await;
    for route in ["text", "bytes"] {
        let head = format!("POST /api/{route}/7 HTTP/1.1\r\nHost: localhost\r\n");
        for (label, request, status, runs) in [
            ("stalled fixed body", format!("{head}Content-Length: 2\r\n\r\n2"), 408, 0),
            ("stalled chunked body", format!("{head}Transfer-Encoding: chunked\r\n\r\n2\r\n2"), 408, 0),
            ("stalled same-origin body", format!("{head}Origin: http://localhost\r\nContent-Length: 2\r\n\r\n"), 408, 0),
            (
                "handler past its deadline",
                format!("POST /api/{route}/0 HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n20"),
                503,
                1,
            ),
        ] {
            let label = format!("{route}, {label}");
            let mut replies = Vec::new();
            for (server, count) in [(&native, &planned), (&eager, &staged)] {
                let (plans, before) = (PLANNED_WRITE_RUNS.get(), count.load(SeqCst));
                // No half-close: the client is still there, sending nothing more.
                let (reply, closed) = server.within(&request, Duration::from_secs(2)).await;
                assert_eq!(statuses(&reply), [status], "{label}: {reply:?}");
                assert_eq!(count.load(SeqCst) - before, runs, "{label}");
                if std::ptr::eq(server, &native) {
                    assert_eq!(PLANNED_WRITE_RUNS.get() - plans, 1, "{label}: the plan answered");
                }
                replies.push((undated(reply.as_bytes()), closed));
            }
            assert_eq!(replies[0], replies[1], "{label}");
        }
    }
    native.stop().await;
    eager.stop().await;
}

/// Credentials change nothing the stages send for a `Params` and `String` or `Bytes` write either:
/// with the visitor's zone learned and written, trusted proxies, and the app HTTPS only or not, each
/// kind of `Cookie` and `Authorization` gets the layered service's bytes on every status, with the
/// handler run as often, and none reaches the handler past the same-origin check's refusal.
#[cfg(feature = "zones")]
#[tokio::test]
async fn planned_text_write_with_credentials_matches_the_layered_service_with_zones_and_proxies() {
    use super::api::planned_text_write_app;
    use crate::app::{PLANNED_REFUSALS, PLANNED_WRITE_RUNS};
    let credentials = [
        "Cookie: session=1\r\n",
        "Cookie: corten-zone=America/Chicago\r\n",
        "Cookie: corten-zone=America/Chicago; session=1\r\n",
        "Cookie: __Host-corten-notice=p=/api/text/7&m=saved\r\n",
        "Cookie: corten-notice=p=/api/text/7&m=saved\r\nOrigin: http://localhost\r\n",
        "Cookie: session=1\r\nCookie: corten-zone=Europe/Paris\r\n",
        "Authorization: Bearer test\r\n",
        "Authorization: Basic dTpw\r\nCookie: session=1\r\nX-Forwarded-For: 192.0.2.7\r\n",
        "Cookie: session=1\r\nOrigin: http://localhost\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nAccept-Language: fr\r\n",
    ];
    // Route, id, body, status, whether the handler runs.
    let shapes: [(&str, &str, &[u8], u16, bool); 10] = [
        ("text", "7", b"20", 200, true),
        ("text", "7", b"", 200, true),
        ("text", "7", b"2\xff", 400, false),
        ("text", "7", b"11111111111111111111", 413, false),
        ("text", "x", b"20", 400, false),
        ("text", "0", b"20", 503, true),
        ("text", "1", b"20", 500, true),
        ("bytes", "7", b"2\xff", 200, true),
        ("bytes", "7", b"11111111111111111111", 413, false),
        ("bytes", "1", b"20", 500, true),
    ];
    for hsts in [false, true] {
        let policy = || {
            let policy = crate::security::Policy::new()
                .host("localhost")
                .allow_origin("https://partner.example")
                .proxy("127.0.0.0/8")
                .proxy("::1");
            if hsts {
                policy.hsts()
            } else {
                policy
            }
        };
        let app = |runs| planned_text_write_app(runs, policy()).zoned_dates();
        let (planned, staged) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let native = Served::start(app(planned.clone()), true).await;
        let eager = Served::start(
            app(staged.clone()).layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
            true,
        )
        .await;
        let mut cases = Vec::new();
        for credential in credentials {
            for (route, id, body, status, runs) in shapes {
                cases.push((credential, route, id, credential.to_owned(), body, status, true, runs));
            }
            // The same credentials from another site's page.
            let refused = credential.replace("Origin: http://localhost\r\n", "").replace("same-origin", "cross-site");
            cases.push((
                credential,
                "text",
                "7",
                format!("{refused}Origin: https://elsewhere.test\r\n"),
                b"20",
                403,
                false,
                false,
            ));
        }
        for (credential, route, id, fields, body, status, admitted, runs) in cases {
            let label = format!("hsts {hsts}: {route}/{id} {status} with {credential:?}");
            let mut request =
                format!("POST /api/{route}/{id} HTTP/1.1\r\nHost: localhost\r\n{fields}Content-Length: {}\r\n\r\n", body.len())
                    .into_bytes();
            request.extend_from_slice(body);
            let mut replies = Vec::new();
            for (server, count, ran) in [(&native, &planned, true), (&eager, &staged, false)] {
                let (plans, refusals, before) = (PLANNED_WRITE_RUNS.get(), PLANNED_REFUSALS.get(), count.load(SeqCst));
                let mut client = TcpStream::connect(server.addr).await.unwrap();
                client.write_all(&request).await.unwrap();
                assert_eq!(tokio::time::timeout(SOON, client.peek(&mut [0])).await.unwrap().unwrap(), 1, "{label}");
                client.shutdown().await.unwrap();
                let (reply, closed) = read(&mut client, SOON).await;
                assert!(closed, "{label}: {reply:?}");
                assert_eq!(statuses(&reply).last(), Some(&status), "{label}: {reply:?}");
                assert_eq!(PLANNED_WRITE_RUNS.get() - plans, usize::from(ran && admitted), "{label}: planned");
                assert_eq!(PLANNED_REFUSALS.get() - refusals, usize::from(ran && !admitted), "{label}: planned refusals");
                assert_eq!(count.load(SeqCst) - before, usize::from(runs), "{label}: handler runs");
                assert!(!reply.to_ascii_lowercase().contains("set-cookie"), "{label}: {reply:?}");
                replies.push(undated(reply.as_bytes()));
            }
            assert_eq!(replies[0], replies[1], "{label}");
        }
        native.stop().await;
        eager.stop().await;
    }
}

/// Credentials change nothing the stages send for a `Params` and `Json` write, so the plan admits
/// them: with the visitor's zone learned and written (`client_zone`, `zoned_dates`), trusted
/// proxies, and the app HTTPS only or not, each kind of `Cookie` (a session, the zone's alone or
/// beside one, a notice for this path, two lines) and `Authorization` gets the layered service's
/// bytes on every status, with the handler run as often. Past the same-origin check's refusal,
/// none of them reaches the handler on either path.
#[cfg(all(feature = "json", feature = "zones"))]
#[tokio::test]
async fn planned_json_write_with_credentials_matches_the_layered_service_with_zones_and_proxies() {
    use super::api::planned_write_app;
    use crate::app::{PLANNED_REFUSALS, PLANNED_WRITE_RUNS};
    let credentials = [
        "Cookie: session=1\r\n",
        "Cookie: corten-zone=America/Chicago\r\n",
        "Cookie: corten-zone=America/Chicago; session=1\r\n",
        "Cookie: __Host-corten-notice=p=/api/write/7&m=saved\r\n",
        "Cookie: corten-notice=p=/api/write/7&m=saved\r\nOrigin: http://localhost\r\n",
        "Cookie: session=1\r\nCookie: corten-zone=Europe/Paris\r\n",
        "Authorization: Bearer test\r\n",
        "Authorization: Basic dTpw\r\nCookie: session=1\r\nX-Forwarded-For: 192.0.2.7\r\n",
        "Cookie: session=1\r\nOrigin: http://localhost\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\nAccept-Language: fr\r\n",
    ];
    let json = "Content-Type: application/json\r\n";
    // Target, type, body, status, whether the handler runs.
    let shapes = [
        ("/api/write/7", json, "20", 200, true),
        ("/api/write/7", json, "xx", 400, false),
        ("/api/write/7", json, "", 400, false),
        ("/api/write/7", json, "\"a\"", 422, false),
        ("/api/write/7", json, "11111111111111111111", 413, false),
        ("/api/write/7", "Content-Type: text/plain\r\n", "20", 415, false),
        ("/api/write/x", json, "20", 400, false),
        ("/api/write/0", json, "20", 503, true),
        ("/api/write/1", json, "20", 500, true),
    ];
    for hsts in [false, true] {
        let policy = || {
            let policy = crate::security::Policy::new()
                .host("localhost")
                .allow_origin("https://partner.example")
                .proxy("127.0.0.0/8")
                .proxy("::1");
            if hsts {
                policy.hsts()
            } else {
                policy
            }
        };
        let app = |runs| planned_write_app(runs, policy()).zoned_dates();
        let (planned, staged) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let native = Served::start(app(planned.clone()), true).await;
        let eager = Served::start(
            app(staged.clone()).layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
            true,
        )
        .await;
        let mut cases = Vec::new();
        for credential in credentials {
            for (target, kind, body, status, runs) in shapes {
                cases.push((credential, target, format!("{kind}{credential}"), body, status, true, runs));
            }
            // The same credentials from another site's page.
            let refused = credential.replace("Origin: http://localhost\r\n", "").replace("same-origin", "cross-site");
            cases.push((
                credential,
                "/api/write/7",
                format!("{json}{refused}Origin: https://elsewhere.test\r\n"),
                "20",
                403,
                false,
                false,
            ));
        }
        for (credential, target, fields, body, status, admitted, runs) in cases {
            let label = format!("hsts {hsts}: {target} {status} with {credential:?}");
            let request =
                format!("POST {target} HTTP/1.1\r\nHost: localhost\r\n{fields}Content-Length: {}\r\n\r\n{body}", body.len());
            let mut replies = Vec::new();
            for (server, count, ran) in [(&native, &planned, true), (&eager, &staged, false)] {
                let (plans, refusals, before) = (PLANNED_WRITE_RUNS.get(), PLANNED_REFUSALS.get(), count.load(SeqCst));
                let mut client = TcpStream::connect(server.addr).await.unwrap();
                client.write_all(request.as_bytes()).await.unwrap();
                assert_eq!(tokio::time::timeout(SOON, client.peek(&mut [0])).await.unwrap().unwrap(), 1, "{label}");
                client.shutdown().await.unwrap();
                let (reply, closed) = read(&mut client, SOON).await;
                assert!(closed, "{label}: {reply:?}");
                assert_eq!(statuses(&reply).last(), Some(&status), "{label}: {reply:?}");
                assert_eq!(PLANNED_WRITE_RUNS.get() - plans, usize::from(ran && admitted), "{label}: planned");
                assert_eq!(PLANNED_REFUSALS.get() - refusals, usize::from(ran && !admitted), "{label}: planned refusals");
                assert_eq!(count.load(SeqCst) - before, usize::from(runs), "{label}: handler runs");
                assert!(!reply.to_ascii_lowercase().contains("set-cookie"), "{label}: {reply:?}");
                replies.push(undated(reply.as_bytes()));
            }
            assert_eq!(replies[0], replies[1], "{label}");
        }
        native.stop().await;
        eager.stop().await;
    }
}

/// A planned read with credentials gets the layered service's bytes, and the same bytes as a read
/// without them: anonymous traffic and two signed-in callers (by cookie and by bearer token), with
/// the visitor's zone learned and written, the app HTTPS only or not. The handler runs once for
/// each request on both paths, so a change to what may be seen reaches every caller at once and
/// nothing one caller was given is given to another. Its failures (the URL's parse, a panic, the
/// deadline) go out alike and private. A route that reads its caller, one kept out of every cache
/// and a `Public` one still take the stages, which give each caller its own `Cache-Control`.
#[cfg(all(feature = "json", feature = "zones"))]
#[tokio::test]
async fn planned_json_read_with_credentials_matches_the_layered_service_for_each_caller() {
    use crate::h1::head::PLANNED_WRITES;
    #[derive(crate::Route)]
    #[route("/api/grant/{id}")]
    struct Grant {
        id: u32,
    }
    paths! {
        Mine = "/api/mine",
        Unstored = "/api/unstored",
        Shared = "/api/shared",
    }
    let app = |runs: Arc<AtomicUsize>, level: Arc<AtomicUsize>, hsts: bool| {
        let policy = crate::security::Policy::new().host("localhost");
        let policy = if hsts { policy.hsts() } else { policy };
        App::new(Routes::new()).dev(false).policy(policy).zoned_dates().kept_answers(0).api::<ApiRoot>(move |api| {
            api.deadline(Duration::ZERO)
                .route::<Grant>(crate::route::get(move |crate::Params(at): crate::Params<Grant>| {
                    let (runs, level) = (runs.clone(), level.clone());
                    async move {
                        runs.fetch_add(1, SeqCst);
                        match at.id {
                            0 => std::future::pending().await,
                            1 => panic!("planned read failed"),
                            id => crate::Json(format!("{id}:{}", level.load(SeqCst))),
                        }
                    }
                }))
                .route::<Mine>(crate::route::get(|crate::Caller(viewer): crate::Caller<Viewer>| async move {
                    crate::Json(viewer.0.to_owned())
                }))
                .route::<Unstored>(crate::route::get(|| async { crate::NoStore::new(crate::Json(String::from("unstored"))) }))
                .route::<Shared>(crate::route::get(|| async {
                    crate::Public::new(Duration::from_secs(60), Ok::<_, crate::JsonError>(crate::Json(String::from("shared"))))
                }))
        })
    };
    const ADA: &str = "Cookie: viewer=ada\r\n";
    const BOB: &str = "Authorization: Bearer bob\r\n";
    let callers = [
        "",
        ADA,
        "Cookie: viewer=bob\r\n",
        "Authorization: Bearer ada\r\n",
        BOB,
        "Authorization: Basic YWRhOnB3\r\n",
        "Cookie: corten-zone=America/Chicago\r\n",
        "Cookie: corten-zone=Europe/Paris; viewer=ada\r\n",
        "Cookie: __Host-corten-notice=p=/api/grant/7&m=saved\r\nCookie: corten-notice=p=/api/grant/7&m=saved\r\n",
        "Cookie: viewer=bob\r\nCookie: viewer=ada\r\n",
        "Cookie: viewer=ada\r\nAuthorization: Bearer bob\r\nUser-Agent: Firefox\r\nAccept: application/json\r\nAccept-Language: fr\r\nSec-Fetch-Site: same-origin\r\nSec-Fetch-Mode: cors\r\n",
    ];
    // Method, target, status, whether the plan writes it, how often the handler runs.
    let shapes = [
        ("GET", "/api/grant/7", 200, true, 1),
        ("HEAD", "/api/grant/7", 200, true, 1),
        ("GET", "/api/grant/x", 400, false, 0),
        ("GET", "/api/grant/0", 503, false, 1),
        ("GET", "/api/grant/1", 500, false, 1),
    ];
    // The stages' routes, whose status depends on the caller.
    let staged = ["/api/mine", "/api/unstored", "/api/shared"];
    let field = |reply: &str, name: &str| {
        let head = &reply[..reply.find("\r\n\r\n").unwrap()];
        head.split("\r\n").find_map(|line| line.strip_prefix(name).map(str::to_owned))
    };
    for hsts in [false, true] {
        let (planned, eager_runs) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let level = Arc::new(AtomicUsize::new(0));
        let native = Served::start(app(planned.clone(), level.clone(), hsts), true).await;
        let eager = Served::start(
            app(eager_runs.clone(), level.clone(), hsts)
                .layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
            true,
        )
        .await;
        // A grant changed between requests: every caller sees it on the next one.
        for granted in [0, 3] {
            level.store(granted, SeqCst);
            let mut anonymous = std::collections::HashMap::new();
            for caller in callers {
                let cases =
                    shapes.iter().map(|&(method, target, status, writes, runs)| (method, target, Some(status), writes, runs));
                let cases = cases.chain(staged.iter().map(|&target| ("GET", target, None, false, 0)));
                for (method, target, status, writes, runs) in cases {
                    let label = format!("hsts {hsts}, grant {granted}: {method} {target} with {caller:?}");
                    let request = format!("{method} {target} HTTP/1.1\r\nHost: localhost\r\n{caller}\r\n");
                    let mut replies = Vec::new();
                    for (server, count, native) in [(&native, &planned, true), (&eager, &eager_runs, false)] {
                        let (writes_before, before) = (PLANNED_WRITES.get(), count.load(SeqCst));
                        let mut client = TcpStream::connect(server.addr).await.unwrap();
                        client.write_all(request.as_bytes()).await.unwrap();
                        assert_eq!(tokio::time::timeout(SOON, client.peek(&mut [0])).await.unwrap().unwrap(), 1, "{label}");
                        client.shutdown().await.unwrap();
                        let (reply, closed) = read(&mut client, SOON).await;
                        assert!(closed, "{label}: {reply:?}");
                        if let Some(status) = status {
                            assert_eq!(statuses(&reply), [status], "{label}: {reply:?}");
                        }
                        assert_eq!(PLANNED_WRITES.get() - writes_before, usize::from(native && writes), "{label}: planned");
                        assert_eq!(count.load(SeqCst) - before, runs, "{label}: handler runs");
                        assert!(!reply.to_ascii_lowercase().contains("set-cookie"), "{label}: {reply:?}");
                        replies.push(String::from_utf8(undated(reply.as_bytes())).unwrap());
                    }
                    assert_eq!(replies[0], replies[1], "{label}");
                    let reply = replies.swap_remove(0);
                    let cache = field(&reply, "cache-control: ");
                    if status.is_some() {
                        // The planned route: what a caller sends changes no byte of the answer.
                        let first = anonymous.entry((method, target)).or_insert_with(|| reply.clone());
                        assert_eq!(&reply, first, "{label}: the anonymous answer");
                        assert_eq!(cache.as_deref(), Some("private, no-cache"), "{label}");
                        if method == "GET" && status == Some(200) {
                            assert!(reply.ends_with(&format!("\"7:{granted}\"")), "{label}: {reply:?}");
                        }
                        continue;
                    }
                    let body = &reply[reply.find("\r\n\r\n").unwrap() + 4..];
                    match (target, caller) {
                        ("/api/mine", ADA) => assert_eq!(body, "\"ada\"", "{label}"),
                        ("/api/mine", "Cookie: viewer=bob\r\n") => assert_eq!(body, "\"bob\"", "{label}"),
                        ("/api/mine", "") => assert_eq!(statuses(&reply), [401], "{label}"),
                        ("/api/unstored", _) => assert_eq!(cache.as_deref(), Some("private, no-store"), "{label}"),
                        ("/api/shared", "") => assert_eq!(cache.as_deref(), Some("public, max-age=60"), "{label}"),
                        ("/api/shared", ADA | BOB) => assert_eq!(cache.as_deref(), Some("private, no-cache"), "{label}"),
                        _ => {}
                    }
                    if target == "/api/mine" && statuses(&reply) == [200] {
                        assert!(cache.is_some_and(|cache| cache.starts_with("private")), "{label}: {reply:?}");
                    }
                }
            }
        }
        native.stop().await;
        eager.stop().await;
    }
}

/// Bodies the handler never reads (a refused write's, a 415's) leave the next request on the
/// connection whole after a planned write, as after the stages.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_write_pipeline_matches_the_layered_service() {
    use super::api::planned_write_app;
    use crate::app::PLANNED_WRITE_RUNS;
    use crate::h1::head::PLANNED_WRITES;
    let app = |runs| planned_write_app(runs, crate::security::Policy::new().host("localhost"));
    let native = Served::start(app(Arc::new(AtomicUsize::new(0))), true).await;
    let eager = Served::start(
        app(Arc::new(AtomicUsize::new(0)))
            .layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
        true,
    )
    .await;
    let post = |fields: &str, body: &str| {
        format!(
            "POST /api/write/7 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n{fields}Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
    };
    let request = [
        post("", "20"),
        "POST /api/write/7 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n20\r\n0\r\n\r\n".to_owned(),
        post("Origin: https://elsewhere.test\r\n", "20"),
        post("", "20").replace("application/json", "text/plain"),
        "GET /api/missing HTTP/1.1\r\nHost: localhost\r\n\r\n".to_owned(),
        post("Connection: close\r\n", "21"),
    ]
    .concat();
    let (writes, plans, refusals) = (PLANNED_WRITES.get(), PLANNED_WRITE_RUNS.get(), crate::app::PLANNED_REFUSALS.get());
    let got = native.closed(&request).await;
    let taken =
        || (PLANNED_WRITES.get() - writes, PLANNED_WRITE_RUNS.get() - plans, crate::app::PLANNED_REFUSALS.get() - refusals);
    assert_eq!(taken(), (3, 4, 1));
    let expected = eager.closed(&request).await;
    assert_eq!(taken(), (3, 4, 1), "the layer took the stages");
    assert_eq!(statuses(&got), [200, 200, 403, 415, 404, 200]);
    assert_eq!(undated(got.as_bytes()), undated(expected.as_bytes()));
    native.stop().await;
    eager.stop().await;
}

/// A body that stops arriving is the stages' 408 at the scope's deadline, and a handler that
/// waits past it their 503, on the plan as on the stages; the connection ends as it does there.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_write_deadline_matches_the_layered_service() {
    use super::api::planned_write_app;
    use crate::app::PLANNED_WRITE_RUNS;
    let app = |runs| planned_write_app(runs, crate::security::Policy::new().host("localhost"));
    let (planned, staged) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let native = Served::start(app(planned.clone()), true).await;
    let eager = Served::start(
        app(staged.clone()).layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })),
        true,
    )
    .await;
    let head = "POST /api/write/7 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n";
    for (label, request, status, runs) in [
        ("stalled fixed body", format!("{head}Content-Length: 2\r\n\r\n2"), 408, 0),
        ("stalled chunked body", format!("{head}Transfer-Encoding: chunked\r\n\r\n2\r\n2"), 408, 0),
        ("stalled same-origin body", format!("{head}Origin: http://localhost\r\nContent-Length: 2\r\n\r\n"), 408, 0),
        (
            "handler past its deadline",
            "POST /api/write/0 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n20"
                .to_owned(),
            503,
            1,
        ),
    ] {
        let mut replies = Vec::new();
        for (server, count) in [(&native, &planned), (&eager, &staged)] {
            let (plans, before) = (PLANNED_WRITE_RUNS.get(), count.load(SeqCst));
            // No half-close: the client is still there, sending nothing more.
            let (reply, closed) = server.within(&request, Duration::from_secs(2)).await;
            assert_eq!(statuses(&reply), [status], "{label}: {reply:?}");
            assert_eq!(count.load(SeqCst) - before, runs, "{label}");
            if std::ptr::eq(server, &native) {
                assert_eq!(PLANNED_WRITE_RUNS.get() - plans, 1, "{label}: the plan answered");
            }
            replies.push((undated(reply.as_bytes()), closed));
        }
        assert_eq!(replies[0], replies[1], "{label}");
    }
    native.stop().await;
    eager.stop().await;
}

/// A client that leaves while the planned write's handler runs drops the handler, as the stages do.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_write_drops_its_handler_when_the_client_leaves() {
    use crate::app::PLANNED_WRITE_RUNS;
    #[derive(crate::Route)]
    #[route("/api/write/{id}")]
    struct Write {
        id: u32,
    }
    struct Dropped(tokio::sync::mpsc::UnboundedSender<()>);
    impl Drop for Dropped {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }
    for planned in [true, false] {
        let (entered, mut running) = tokio::sync::mpsc::unbounded_channel();
        let (dropped, mut gone) = tokio::sync::mpsc::unbounded_channel();
        let app =
            App::new(Routes::new()).dev(false).policy(crate::security::Policy::new().host("localhost")).api::<ApiRoot>(|api| {
                api.route::<Write>(crate::route::post(
                    move |crate::Params(at): crate::Params<Write>, crate::Json(n): crate::Json<i64>| {
                        let (entered, guard) = (entered.clone(), Dropped(dropped.clone()));
                        async move {
                            let _guard = guard;
                            entered.send(()).unwrap();
                            std::future::pending::<()>().await;
                            crate::Json(i64::from(at.id) + n)
                        }
                    },
                ))
            });
        let served = if planned {
            Served::start(app, true).await
        } else {
            Served::start(app.layer(OuterFn(|req, inner: crate::Router| async move { inner.oneshot(req).await.unwrap() })), true)
                .await
        };
        let plans = PLANNED_WRITE_RUNS.get();
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client
            .write_all(
                b"POST /api/write/7 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n20",
            )
            .await
            .unwrap();
        tokio::time::timeout(SOON, running.recv()).await.unwrap().unwrap();
        assert_eq!(PLANNED_WRITE_RUNS.get() - plans, usize::from(planned));
        drop(client);
        tokio::time::timeout(SOON, gone.recv()).await.expect("the handler is dropped").unwrap();
        served.stop().await;
    }
}

/// One answer that says its length, as `client` receives it.
async fn one(client: &mut TcpStream) -> String {
    several(client, 1).await
}

#[tokio::test]
async fn unstaged_recycled_map_keeps_layer_fields_and_their_repeated_values_on_the_wire() {
    use ::http::{HeaderName, HeaderValue};

    let layer = OuterFn(|req: crate::http::Request, inner: crate::Router| async move {
        assert!(!req.headers().contains_key("x-layer-repeat"));
        assert!(!req.headers().contains_key("x-layer-0"));
        let grow = req.uri().query() == Some("layer");
        let mut answer = inner.oneshot(req).await.unwrap();
        if grow {
            let headers = answer.headers_mut();
            let before = headers.capacity();
            headers.append("x-layer-repeat", HeaderValue::from_static("first"));
            for i in 0..13 {
                headers.append(
                    HeaderName::from_bytes(format!("x-layer-{i}").as_bytes()).unwrap(),
                    HeaderValue::from_static("added"),
                );
            }
            headers.append("x-layer-repeat", HeaderValue::from_static("second"));
            assert!(headers.capacity() > before);
        }
        answer
    });
    let server = Served::start(App::new(super::unstaged::unstaged_url::router()).layer(layer), true).await;
    let wide = concat!(
        "accept: text/plain\r\naccept-encoding: identity\r\naccept-language: en\r\ncache-control: no-cache\r\n",
        "x-request-only: not-a-response-field\r\nsec-fetch-mode: navigate\r\nsec-fetch-dest: document\r\n"
    );
    for middle in ["", wide] {
        let mut client = TcpStream::connect(server.addr).await.unwrap();
        for (query, fields) in [("", ""), ("?layer", middle), ("", "")] {
            let req = format!("GET /ping{query} HTTP/1.1\r\nHost: localhost\r\n{fields}\r\n");
            client.write_all(req.as_bytes()).await.unwrap();
            let wire = one(&mut client).await;
            assert_eq!(statuses(&wire), [200]);
            let (head, body) = wire.split_once("\r\n\r\n").unwrap();
            assert_eq!(body, "pong");
            assert!(!head.lines().any(|line| line.starts_with("x-request-only:")));
            let added: Vec<_> = head.lines().filter(|line| line.starts_with("x-layer-")).collect();
            let mut expected = Vec::new();
            if !query.is_empty() {
                expected.extend(["x-layer-repeat: first".to_owned(), "x-layer-repeat: second".to_owned()]);
                expected.extend((0..13).map(|i| format!("x-layer-{i}: added")));
            }
            assert_eq!(added, expected);
        }
    }
    server.stop().await;
}

/// `count` answers that say their lengths, as `client` receives them: in one read or in several,
/// which is the server's to choose.
pub(super) async fn several(client: &mut (impl AsyncRead + Unpin), count: usize) -> String {
    let mut got = Vec::new();
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        let (mut at, mut whole) = (0, 0);
        while let Some(end) = got[at..].windows(4).position(|window| window == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&got[at..at + end]);
            let length = head.lines().find_map(|line| line.strip_prefix("content-length: "));
            let length: usize = length.map_or(0, |length| length.parse().unwrap());
            if got.len() - (at + end + 4) < length {
                break;
            }
            at += end + 4 + length;
            whole += 1;
        }
        if whole >= count {
            return String::from_utf8_lossy(&got).into_owned();
        }
        let read = tokio::time::timeout(SOON, client.read(&mut buf)).await;
        let read = read.unwrap_or_else(|_| panic!("no answer after {:?}", String::from_utf8_lossy(&got))).unwrap();
        assert!(read > 0, "closed after {:?}", String::from_utf8_lossy(&got));
        got.extend_from_slice(&buf[..read]);
    }
}

/// What `client` receives until it ends with `end`.
async fn until(client: &mut TcpStream, end: &str) -> String {
    let mut got = Vec::new();
    let mut buf = [0u8; 4096];
    while !got.ends_with(end.as_bytes()) {
        let read = tokio::time::timeout(SOON, client.read(&mut buf)).await;
        let read = read.unwrap_or_else(|_| panic!("no {end:?} after {:?}", String::from_utf8_lossy(&got))).unwrap();
        assert!(read > 0, "closed after {:?}", String::from_utf8_lossy(&got));
        got.extend_from_slice(&buf[..read]);
    }
    String::from_utf8_lossy(&got).into_owned()
}

/// The status of each answer in `got`. No body in these tests has a status line in it.
pub(super) fn statuses(got: &str) -> Vec<u16> {
    got.match_indices("HTTP/1.").filter_map(|(at, _)| got.get(at + 9..at + 12)?.parse().ok()).collect()
}

/// Where `part` first is in `bytes`.
pub(super) fn find(bytes: &[u8], part: &[u8]) -> Option<usize> {
    bytes.windows(part.len()).position(|window| window == part)
}

/// `got` with the value of each answer's `Date` replaced: the one thing two servers may answer
/// differently. Only a `date` line of an answer's head whose value is a date as a server writes
/// one: the same bytes anywhere else (a body, another line's value) are left as they are, and so
/// is every other byte. No body in these tests has a status line in it.
pub(super) fn undated(got: &[u8]) -> Vec<u8> {
    undated_at(got, got.len()).0
}

/// Whether a complete or cut value has the shape of the Date the servers emit.
pub(super) fn date_value_matches(value: &[u8], complete: bool) -> bool {
    const SHAPE: &[u8; 29] = b"Aaa, 00 Aaa 0000 00:00:00 GMT";
    value.len() <= SHAPE.len()
        && (!complete || value.len() == SHAPE.len())
        && value.iter().zip(SHAPE).all(|(byte, shape)| match shape {
            b'0' => byte.is_ascii_digit(),
            b'A' => byte.is_ascii_uppercase(),
            b'a' => byte.is_ascii_lowercase(),
            _ => byte == shape,
        })
}

/// [`undated`], also mapping a snapshot's end at `cut` into the normalized capture. The
/// placeholder takes the place of the first value byte; the rest of the value takes no room.
pub(super) fn undated_at(got: &[u8], cut: usize) -> (Vec<u8>, usize) {
    let (mut out, mut rest) = (Vec::with_capacity(got.len()), got);
    let mut split = cut;
    while let Some(head) = find(rest, b"HTTP/1.") {
        out.extend_from_slice(&rest[..head]);
        rest = &rest[head..];
        // The head's lines, to the empty one or to the end of what was sent.
        while !rest.is_empty() {
            let line = find(rest, b"\r\n").map_or(rest.len(), |end| end + 2);
            let (this, behind) = rest.split_at(line);
            rest = behind;
            match this.strip_prefix(b"date: ").and_then(|value| value.strip_suffix(b"\r\n")) {
                Some(value) if date_value_matches(value, true) => {
                    let value_end = got.len() - rest.len() - b"\r\n".len();
                    let removed_from = value_end - value.len() + 1;
                    split -= cut.min(value_end).saturating_sub(removed_from);
                    out.extend_from_slice(b"date: -\r\n");
                }
                _ => out.extend_from_slice(this),
            }
            if this == b"\r\n" {
                break;
            }
        }
    }
    out.extend_from_slice(rest);
    (out, split)
}

/// [`undated`], for what a test holds as text.
pub(super) fn dateless(got: &str) -> String {
    String::from_utf8_lossy(&undated(got.as_bytes())).into_owned()
}

#[tokio::test]
#[should_panic(expected = "the answer lost its deferred security policy")]
async fn the_native_writer_rejects_a_missing_deferred_policy() {
    use crate::security::{Applied, Deferral, Lines, Policy, Wire};
    let (mut client, server) = tokio::io::duplex(4096);
    client.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
    let service = tower::service_fn(|_: Request<Body>| {
        let inner = Box::pin(async {
            let applied = Applied::new(Policy::new(), &[]);
            let lines = Lines::from(&applied.lines(&applied.csp, false));
            let wire = Deferral::Api(Wire::of(&lines, &mut Default::default()).unwrap());
            let mut res = "original".into_response();
            assert!(applied.ready(&mut res, &lines, None, &applied.csp, false, wire.ready(&lines, false)).is_some());
            assert!(res.body().policy().is_some());
            *res.body_mut() = Body::from("replacement");
            Ok::<_, std::convert::Infallible>(res)
        });
        crate::watch::Answer { inner, watch: None, connect: false }
    });
    let ending = AtomicBool::new(false);
    assert!(crate::h1::serve(server, service, HTTP, None, false, &ending).await.is_none());
}

/// A `Date` is taken out of an answer's head and from nowhere else.
#[test]
fn only_an_answers_own_date_is_taken_out() {
    let date = "Sun, 06 Nov 1994 08:49:37 GMT";
    let answer = |body: &str| format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\ndate: {date}\r\n\r\n{body}", body.len());
    let without = |body: &str| format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\ndate: -\r\n\r\n{body}", body.len());
    assert_eq!(dateless(&(answer("hi") + &answer(""))), without("hi") + &without(""));
    // Not in a body, not in another line's value, not a value that is no date, and not a head
    // that was cut before its date's end.
    let body = format!("date: {date}\r\n");
    assert_eq!(dateless(&answer(&body)), without(&body));
    for head in [format!("x-was: date: {date}"), "date: yesterday".to_owned(), format!("date: {date} "), format!("Date: {date}")]
    {
        let kept = format!("HTTP/1.1 200 OK\r\n{head}\r\n\r\n");
        assert_eq!(dateless(&kept), kept);
    }
    let cut = format!("HTTP/1.1 200 OK\r\ndate: {}", &date[..20]);
    assert_eq!(dateless(&cut), cut);
    assert_eq!(
        undated(b"\xff\xfeHTTP/1.1 200 OK\r\n\xff: \x80\r\n\r\n\xff"),
        b"\xff\xfeHTTP/1.1 200 OK\r\n\xff: \x80\r\n\r\n\xff"
    );
}

static X: [u8; 20 * 1024] = [b'x'; 20 * 1024];

/// Routes with an answer of each kind a connection writes differently.
fn routes() -> Routes {
    let stream = || async {
        let pieces: [&'static [u8]; 4] = [b"first", b"second", &X, b"last"];
        Body::from_stream(futures_util::stream::iter(pieces.map(|piece| Ok::<_, std::io::Error>(Bytes::from_static(piece)))))
    };
    let slow = || async {
        tokio::time::sleep(Duration::from_millis(700)).await;
        "slow"
    };
    Routes::from(
        Table::new()
            .route("/", get(|| async { "hi" }))
            .route("/json", get(|| async { ([(header::CONTENT_TYPE, "application/json")], r#"{"ok":true}"#) }))
            .route("/empty", get(|| async {}))
            .route("/stream", get(stream))
            .route("/slow", get(slow))
            .route("/none", get(|| async { StatusCode::NO_CONTENT }))
            .route("/not-modified", get(|| async { (StatusCode::NOT_MODIFIED, [(header::ETAG, "\"v1\"")]) }))
            .route("/fail", get(|| async { Err::<&str, _>(crate::Error::new("the handler failed")) }))
            .route("/interim", get(|| async { (StatusCode::PROCESSING, "not an answer") }))
            .route("/close", get(|| async { ([(header::CONNECTION, "close")], "bye") }))
            .route("/length", get(|| async { ([(header::CONTENT_LENGTH, "2")], "hi") }))
            .route("/length-of-a-stream", get(move || async move { ([(header::CONTENT_LENGTH, "20495")], stream().await) }))
            .route("/chunked", get(|| async { ([(header::TRANSFER_ENCODING, "chunked")], "hi") }))
            .route("/gzip-chunked", get(|| async { ([(header::TRANSFER_ENCODING, "gzip, chunked")], "hi") }))
            .route("/switch", get(|| async { (StatusCode::SWITCHING_PROTOCOLS, "not a switch") }))
            .route("/unread", crate::router::post(|| async { "unread" }))
            .route("/read", crate::router::post(|body: Bytes| async move { format!("read {}", body.len()) })),
    )
}

const HOST: &str = "host: localhost\r\n";

pub(super) const GET: &str = "GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";

/// A request that ends its connection: the last of a case, so the case ends when the server has
/// sent all it will.
fn last() -> String {
    format!("GET /empty HTTP/1.1\r\n{HOST}connection: close\r\n\r\n")
}

/// An answer of each kind, to a request of each kind, is the same bytes from Corten's connection
/// as from hyper's: the status line, each header's name, value and place, how the body is framed
/// and what closes the connection. Only `Date`, the fixed closing HTTP/1.0 token difference and
/// the `connection: close` Corten's connection puts on the `500` that replaces an interim answer
/// are left out. The cases include request bodies, kept HTTP/1.0 connections and an unused
/// upgrade offer.
#[tokio::test]
async fn an_answer_is_hypers_byte_for_byte() {
    let hyper = Served::start(App::new(routes()), false).await;
    let own = Served::start(App::new(routes()), true).await;
    let get = |path: &str| format!("GET {path} HTTP/1.1\r\n{HOST}\r\n");
    let head = |path: &str| format!("HEAD {path} HTTP/1.1\r\n{HOST}\r\n");
    let chunked =
        format!("POST /read HTTP/1.1\r\n{HOST}transfer-encoding: chunked\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n");
    let cases: Vec<(&str, String, bool)> = vec![
        ("text", get("/"), false),
        ("json", get("/json"), false),
        ("an empty body", get("/empty"), false),
        ("a streamed body", get("/stream"), false),
        ("HEAD of text", head("/"), false),
        ("HEAD of json", head("/json"), false),
        ("HEAD of a stream", head("/stream"), false),
        ("204", get("/none"), false),
        ("304", get("/not-modified"), false),
        ("an error page", get("/fail"), false),
        ("404", get("/nowhere"), false),
        ("405", format!("DELETE / HTTP/1.1\r\n{HOST}\r\n"), false),
        ("a body read", format!("POST /read HTTP/1.1\r\n{HOST}content-length: 5\r\n\r\nhello"), false),
        ("a body left", format!("POST /unread HTTP/1.1\r\n{HOST}content-length: 5\r\n\r\nhello"), false),
        (
            "a body behind answers",
            get("/") + &get("/json") + &format!("POST /read HTTP/1.1\r\n{HOST}content-length: 5\r\n\r\nhello"),
            false,
        ),
        ("a chunked body read", chunked, false),
        ("a length the handler wrote", get("/length"), false),
        ("HEAD of a length the handler wrote", head("/length"), false),
        ("a length the handler wrote for a stream", get("/length-of-a-stream"), false),
        ("HEAD of a length the handler wrote for a stream", head("/length-of-a-stream"), false),
        ("a transfer coding the handler wrote", get("/chunked"), false),
        ("HEAD of a transfer coding the handler wrote", head("/chunked"), false),
        ("two transfer codings the handler wrote", get("/gzip-chunked"), false),
        ("a transfer coding the handler wrote, to HTTP/1.0", "GET /chunked HTTP/1.0\r\n\r\n".into(), true),
        ("a length the handler wrote, to HTTP/1.0", "GET /length HTTP/1.0\r\n\r\n".into(), true),
        ("101 to a request that asked for no switch", get("/switch") + GET, true),
        ("an interim status for an answer", get("/interim"), true),
        ("the handler closes", get("/close"), true),
        ("the client closes", format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n"), true),
        ("HTTP/1.0", "GET / HTTP/1.0\r\n\r\n".into(), true),
        ("HTTP/1.0 kept alive", "GET / HTTP/1.0\r\nconnection: keep-alive\r\n\r\nGET /json HTTP/1.0\r\n\r\n".into(), true),
        ("HTTP/1.0, a streamed body", "GET /stream HTTP/1.0\r\nconnection: keep-alive\r\n\r\n".into(), true),
        ("HTTP/1.0, HEAD", "HEAD / HTTP/1.0\r\n\r\n".into(), true),
        ("HTTP/1.0, 204", "GET /none HTTP/1.0\r\n\r\n".into(), true),
        (
            "a head refused after HTTP/1.0",
            "GET / HTTP/1.0\r\nconnection: keep-alive\r\n\r\nGET / HTTP/1.1\r\nx : 1\r\n\r\n".into(),
            true,
        ),
        ("the asterisk form", format!("OPTIONS * HTTP/1.1\r\n{HOST}\r\n"), false),
        ("the absolute form", format!("GET http://localhost/json HTTP/1.1\r\n{HOST}\r\n"), false),
        ("empty lines before a request", format!("\r\n\r\n{GET}"), false),
        ("a bare LF for a line end", "GET / HTTP/1.1\nhost: localhost\n\n".into(), false),
        ("two requests in one write", get("/json") + &get("/stream"), false),
        (
            "an upgrade the route does not take",
            format!("GET / HTTP/1.1\r\n{HOST}connection: upgrade\r\nupgrade: websocket\r\n\r\n"),
            false,
        ),
        (
            "a body sent with Expect",
            format!("POST /read HTTP/1.1\r\n{HOST}content-length: 5\r\nexpect: 100-continue\r\n\r\nhello"),
            false,
        ),
        ("a head that is refused", "GET / HTTP/1.1\r\nhost : localhost\r\n\r\n".to_owned(), true),
        ("a head that is refused behind answers", get("/") + "GET / HTTP/1.1\r\nhost : localhost\r\n\r\n", true),
        ("a head over the limit", format!("GET / HTTP/1.1\r\n{HOST}cookie: c={}\r\n\r\n", "x".repeat(33 * 1024)), true),
    ];
    for (name, request, closes) in cases {
        let request = if closes { request } else { request + &last() };
        let (theirs, ours) = (hyper.closed(&request).await, own.closed(&request).await);
        assert!(theirs.starts_with("HTTP/1."), "{name}: hyper answered {theirs:?}");
        if name == "HTTP/1.0, a streamed body" {
            assert_closing_http10_connection_diff(&ours, &theirs, "keep-alive", None);
        } else if name == "an interim status for an answer" {
            // Corten's says that it closes after the 500 (RFC 9112 9.6); hyper's closes unsaid.
            let status = "HTTP/1.1 500 Internal Server Error\r\n";
            assert!(theirs.starts_with(status), "{name}: {theirs}");
            let theirs = theirs.replacen(status, &format!("{status}connection: close\r\n"), 1);
            assert_eq!(dateless(&ours), dateless(&theirs), "{name}");
        } else if name == "101 to a request that asked for no switch" {
            // hyper's sends the head as written. Corten's sends no 101 but a committed switch.
            assert_eq!(statuses(&theirs), [101], "{name}: {theirs}");
            assert_eq!(statuses(&ours), [500], "{name}: {ours}");
            let (head, body) = ours.split_once("\r\n\r\n").unwrap();
            assert!(head.contains("\r\ncache-control: private, no-store") && head.contains("\r\nconnection: close"), "{ours}");
            assert!(head.contains("\r\ncontent-length: 0") && body.is_empty(), "{ours}");
        } else {
            assert_eq!(dateless(&ours), dateless(&theirs), "{name}");
        }
        if name == "the asterisk form" {
            // Alike, and the server's answer, not the router's 404 (`tests::security` holds its `Allow`).
            assert_eq!(statuses(&ours).first(), Some(&204), "{name}: {ours}");
        }
        assert_eq!(
            ours.matches("date: ").count(),
            statuses(&ours).iter().filter(|status| **status != 100).count(),
            "{name}: a date an answer"
        );
    }
    hyper.stop().await;
    own.stop().await;
}

/// Both captures have reached EOF. Pin the one changed line in the first response head; check
/// every other byte, including the stream and anything sent behind it, as in the equal cases.
fn assert_closing_http10_connection_diff(ours: &str, theirs: &str, old: &str, new: Option<&str>) {
    assert!(ours.starts_with("HTTP/1.0 ") && theirs.starts_with("HTTP/1.0 "));
    let end = theirs.find("\r\n\r\n").unwrap() + 2;
    let line = format!("\r\nconnection: {old}\r\n");
    let at = theirs[..end].find(&line).expect("hyper writes the exact old Connection value");
    let mut expected = theirs.to_owned();
    expected.replace_range(at + 2..at + line.len(), &new.map_or_else(String::new, |value| format!("connection: {value}\r\n")));
    assert_eq!(dateless(ours), dateless(&expected));
}

/// What the grammar of a head does not have is refused as hyper refuses it (400, with the same
/// bytes, and the connection closed), and what hyper takes is taken: both read a head with the
/// same parser.
#[tokio::test]
async fn a_head_that_is_not_http_is_refused_as_hyper_refuses_it() {
    let hyper = Served::start(App::new(routes()), false).await;
    let own = Served::start(App::new(routes()), true).await;
    let header = |line: &str| format!("GET / HTTP/1.1\r\n{HOST}{line}\r\n\r\n");
    let line = |line: &str| format!("{line}\r\n{HOST}\r\n");
    let refused = [
        ("a folded line", header("x-a: 1\r\n folded")),
        ("a line folded with a tab", header("x-a: 1\r\n\tfolded")),
        ("a space before the colon", header("x-a : 1")),
        ("a tab before the colon", header("x-a\t: 1")),
        ("a bare CR in a value", header("x-a: a\rb")),
        ("a bare CR in a name", header("x\ra: 1")),
        ("a CR before a line's end", header("x-a: 1\r")),
        ("a bare CR for a line end", format!("GET / HTTP/1.1\r{HOST}\r\n")),
        ("a line that is a CR", header("\r")),
        ("NUL in a value", header("x-a: a\0b")),
        ("a control byte in a value", header("x-a: a\x01b")),
        ("DEL in a value", header("x-a: a\x7fb")),
        ("NUL in a name", header("x\0a: 1")),
        ("a space in a name", header("x a: 1")),
        ("a delimiter in a name", header("x(a): 1")),
        ("a line with no colon", header("x-a")),
        ("an empty name", header(": 1")),
        ("a space before a length's colon", header("content-length : 5")),
        ("a folded transfer coding", header("x-a: 1\r\n transfer-encoding: chunked")),
        ("a method that is not a token", line("G(ET / HTTP/1.1")),
        ("a space before the method", line(" GET / HTTP/1.1")),
        ("a tab after the method", line("GET\t/ HTTP/1.1")),
        ("HTTP/2.0", line("GET / HTTP/2.0")),
        ("HTTP/1.2", line("GET / HTTP/1.2")),
        ("HTTP/0.9", line("GET /")),
        ("a version in lower case", line("GET / http/1.1")),
        ("a space in the target", line("GET /a b HTTP/1.1")),
        ("a control byte in the target", line("GET /a\x01b HTTP/1.1")),
        ("no target", line("GET  HTTP/1.1")),
        ("bytes that are no request", "\x16\x03\x01\x02\x00\x01\x00\x01\x7c\x03\x03\r\n\r\n".to_owned()),
    ];
    for (name, request) in refused {
        let (theirs, ours) = (hyper.closed(&request).await, own.closed(&request).await);
        assert_eq!(statuses(&ours), [400], "{name}: {ours}");
        assert_eq!(dateless(&ours), dateless(&theirs), "{name}");
    }
    let taken = [
        ("a tab in a value", header("x-a: a\tb")),
        ("bytes over 127 in a value", "GET / HTTP/1.1\r\nhost: localhost\r\nx-a: caf\u{e9}\r\n\r\n".to_owned()),
        ("an empty value", header("x-a:")),
        ("spaces around a value", header("x-a:    1   ")),
        ("a method of the client's own", line("PURGE / HTTP/1.1")),
    ];
    for (name, request) in taken {
        let request = request + &last();
        let (theirs, ours) = (hyper.closed(&request).await, own.closed(&request).await);
        assert_eq!(statuses(&ours).len(), 2, "{name}: {ours}");
        assert_eq!(dateless(&ours), dateless(&theirs), "{name}");
    }
    hyper.stop().await;
    own.stop().await;
}

/// What a request's `Host` gets is the app's host check's to say, and it says the same on both
/// connections: Corten's own brings no rule for `Host`, and marks an HTTP/1.1 request that has
/// none as hyper's connection's service does, for that check to answer.
#[tokio::test]
async fn a_request_s_host_is_answered_as_on_hypers_connection() {
    let hyper = Served::start(App::new(routes()), false).await;
    let own = Served::start(App::new(routes()), true).await;
    let cases = [
        ("no Host line in HTTP/1.1", "GET / HTTP/1.1\r\n\r\n".to_owned(), 400),
        ("no Host line behind an answer", format!("{GET}GET /json HTTP/1.1\r\nx-a: 1\r\n\r\n"), 200),
        ("two Host lines", format!("GET / HTTP/1.1\r\n{HOST}{HOST}\r\n"), 400),
        ("a name the app does not answer to", "GET / HTTP/1.1\r\nhost: other.example\r\n\r\n".to_owned(), 421),
        ("no Host line in HTTP/1.0", "GET / HTTP/1.0\r\n\r\n".to_owned(), 200),
    ];
    for (name, request, first) in cases {
        let request = request + &last();
        let (theirs, ours) = (hyper.closed(&request).await, own.closed(&request).await);
        assert_eq!(statuses(&ours).first(), Some(&first), "{name}: {ours}");
        assert_eq!(dateless(&ours), dateless(&theirs), "{name}");
    }
    let behind = format!("{GET}GET /json HTTP/1.1\r\nx-a: 1\r\n\r\n{}", last());
    assert_eq!(statuses(&own.closed(&behind).await)[..2], [200, 400]);
    hyper.stop().await;
    own.stop().await;
}

/// `App::max_request_head` holds on both connections: a head over it and one with more than 100
/// headers are 431, a head the client never ends is refused when it reaches the limit, and with
/// the limit raised a target longer than a URL can be is 414, each as hyper's connection answers.
#[tokio::test]
async fn a_head_over_a_limit_is_refused_as_hyper_refuses_it() {
    let mut answers = Vec::new();
    for own in BOTH {
        let mut got = Vec::new();
        let served = Served::start(App::new(routes()), own).await;
        got.push(served.closed(format!("GET / HTTP/1.1\r\n{HOST}cookie: c={}\r\n\r\n", "x".repeat(33 * 1024))).await);
        assert_eq!(statuses(&got[0]), [431], "own: {own}, a head of 33 KiB: {}", got[0]);
        let headers: String = (0..101).map(|at| format!("x-{at}: 1\r\n")).collect();
        got.push(served.closed(format!("GET / HTTP/1.1\r\n{headers}\r\n")).await);
        assert_eq!(statuses(&got[1]), [431], "own: {own}, 101 headers: {}", got[1]);
        let headers: String = (0..98).map(|at| format!("x-{at}: 1\r\n")).collect();
        got.push(served.closed(format!("GET / HTTP/1.1\r\n{HOST}{headers}connection: close\r\n\r\n")).await);
        assert_eq!(statuses(&got[2]), [200], "own: {own}, 100 headers: {}", got[2]);
        // A request line the client never ends is refused at the limit, not held.
        got.push(served.closed(format!("GET /{}", "x".repeat(32 * 1024))).await);
        assert_eq!(statuses(&got[3]), [431], "own: {own}, a request line without end: {}", got[3]);
        // A head of the limit to the byte is answered, behind an answer too.
        let start = format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\ncookie: c=");
        let at_limit = format!("{start}{}\r\n\r\n", "x".repeat(32 * 1024 - start.len() - 4));
        assert_eq!(at_limit.len(), 32 * 1024);
        got.push(served.closed(format!("{GET}{at_limit}")).await);
        assert_eq!(statuses(&got[4]), [200, 200], "own: {own}, a head of the limit: {}", got[4]);
        served.stop().await;

        let served = Served::start(App::new(routes()).max_request_head(256 * 1024), own).await;
        got.push(served.closed(format!("GET /{} HTTP/1.1\r\n{HOST}\r\n", "x".repeat(70_000))).await);
        assert_eq!(statuses(&got[5]), [414], "own: {own}, a target of 70,000 bytes: {}", got[5]);
        got.push(
            served
                .closed(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\ncookie: c={}\r\n\r\n", "x".repeat(200_000)))
                .await,
        );
        assert_eq!(statuses(&got[6]), [200], "own: {own}, a head of 200,000 bytes under a raised limit");
        served.stop().await;

        let served = Served::start(App::new(routes()).max_request_head(300), own).await;
        got.push(
            served.closed(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\ncookie: c={}\r\n\r\n", "x".repeat(200))).await,
        );
        assert_eq!(statuses(&got[7]), [200], "own: {own}, a head under a lowered limit: {}", got[7]);
        got.push(served.closed(format!("GET / HTTP/1.1\r\n{HOST}cookie: c={}\r\n\r\n", "x".repeat(300))).await);
        assert_eq!(statuses(&got[8]), [431], "own: {own}, a head over a lowered limit: {}", got[8]);
        served.stop().await;
        answers.push(got.iter().map(|got| dateless(got)).collect::<Vec<_>>());
    }
    assert_eq!(answers[1], answers[0]);
}

/// Two places the connections differ before a request line (docs/design/078-own-http1.md).
/// A method that alone reaches the limit on a head, or what empty lines before it leave of the
/// limit, and is longer than any HTTP knows is one no server implements: Corten's own answers
/// `501` (RFC 9112 3), where hyper's answers `431`, as for any head too large; where what is left
/// is no longer than a known method, which could fill it, it is the `431`. And more
/// than 32 bytes of empty lines before a request line are refused there (`400`, and the
/// connection closed), where hyper's reads them up to its limit; to the cap they are dropped as
/// they come, so a client that sends them a byte at a time does not have them read again with
/// each byte, and they count against the limit on a head as they do in hyper's.
#[tokio::test]
async fn a_long_method_and_many_empty_lines_are_refused_by_corten_where_hyper_reads_on() {
    let hyper = Served::start(App::new(routes()).max_request_head(300), false).await;
    let own = Served::start(App::new(routes()).max_request_head(300), true).await;
    let long = format!("{} / HTTP/1.1\r\n{HOST}\r\n", "A".repeat(100_000));
    for (request, theirs, ours) in [
        (long, 431, 501),
        // Never ended, and behind empty lines, which leave it 297 bytes of the limit to fill.
        ("A".repeat(400), 431, 501),
        (format!("\r\n\n{}", "A".repeat(400)), 431, 501),
        // A method that ends before the limit is a head too large, as the rest of its line is.
        (format!("{} /{}", "A".repeat(100), "x".repeat(400)), 431, 431),
        (format!("{}{}", "A".repeat(299), " /"), 431, 431),
        // Empty lines to the cap, and past it.
        (format!("{}{}", "\r\n".repeat(16), last()), 200, 200),
        (format!("{}{}", "\n".repeat(32), last()), 200, 200),
        (format!("{}{}", "\r\n".repeat(17), last()), 200, 400),
        (format!("{GET}{}{}", "\n".repeat(33), last()), 200, 400),
    ] {
        let (got, closed) = hyper.within(&request, SOON).await;
        assert!(closed && statuses(&got).last() == Some(&theirs), "hyper's, {}: {got}", &request[..request.len().min(40)]);
        let (got, closed) = own.within(&request, SOON).await;
        assert!(closed && statuses(&got).last() == Some(&ours), "own, {}: {got}", &request[..request.len().min(40)]);
    }
    // Under a limit no longer than the longest method HTTP knows (`UPDATEREDIRECTREF`, 17 bytes),
    // a method the limit cuts could be one: a head too large, as on hyper's. Past it, the 501.
    for (limit, request, ours) in [
        (3, GET.to_owned(), 431),
        (17, format!("UPDATEREDIRECTREF / HTTP/1.1\r\n{HOST}\r\n"), 431),
        (17, "A".repeat(30), 431),
        (18, "A".repeat(30), 501),
    ] {
        for (own, status) in [(false, 431), (true, ours)] {
            let served = Served::start(App::new(routes()).max_request_head(limit), own).await;
            let (got, closed) = served.within(&request, SOON).await;
            assert!(closed && statuses(&got) == [status], "own {own}, limit {limit}, {}: {got}", request.escape_debug());
            served.stop().await;
        }
    }
    // Behind a request, the empty lines are counted from its end.
    let got = own.closed(format!("{GET}{}{}", "\n".repeat(33), last())).await;
    assert_eq!(statuses(&got), [200, 400], "{got}");
    // Empty lines count against the limit as in hyper's: a head of 296 bytes behind four is
    // answered, and one of 297 is too large, on both.
    let head = |len: usize| {
        let start = format!("GET /empty HTTP/1.1\r\n{HOST}connection: close\r\ncookie: c=");
        format!("\r\n\r\n{start}{}\r\n\r\n", "x".repeat(len - start.len() - 4))
    };
    for (len, status) in [(296, 200), (297, 431)] {
        for served in [&hyper, &own] {
            assert_eq!(statuses(&served.closed(head(len)).await), [status], "{len}");
        }
    }
    // The next head has the whole limit again, however many came before it behind empty lines.
    let got = own.closed(format!("{}{}", format!("\r\n\r\n{GET}").repeat(5), head(296))).await;
    assert_eq!(statuses(&got), [200; 6], "{got}");
    // Sent a byte at a time, the empty lines to the cap are dropped as they come, and the request
    // behind them is answered.
    let mut client = TcpStream::connect(own.addr).await.unwrap();
    for byte in "\r\n".repeat(16).bytes() {
        client.write_all(&[byte]).await.unwrap();
        client.flush().await.unwrap();
        tokio::task::yield_now().await;
    }
    client.write_all(last().as_bytes()).await.unwrap();
    let (got, closed) = read(&mut client, SOON).await;
    assert!(closed && statuses(&got) == [200], "{got}");
    hyper.stop().await;
    own.stop().await;

    // Empty lines that reach the limit on a head make a head too large at once, alone or before
    // a method, a short one included, on both: sent together and a byte at a time.
    // With a limit below the lines too (8, and five CRLFs). A method that fills what the lines
    // leave of the limit is Corten's 501 where that is longer than any method HTTP knows (30 and
    // 18 bytes), and the 431 where a known one could fill it (17), read either way.
    let hyper = Served::start(App::new(routes()).max_request_head(32), false).await;
    let own = Served::start(App::new(routes()).max_request_head(32), true).await;
    let low = [
        Served::start(App::new(routes()).max_request_head(8), false).await,
        Served::start(App::new(routes()).max_request_head(8), true).await,
    ];
    let cases = [
        (32, "\r\n".repeat(16), 431),
        (32, "\n".repeat(32), 431),
        (32, format!("{}GET", "\r\n".repeat(16)), 431),
        (32, format!("{}{GET}", "\r\n".repeat(16)), 431),
        (32, format!("{}GET / HTTP/1.1\r\n", "\n".repeat(30)), 431),
        (32, format!("\r\n{}", "A".repeat(40)), 501),
        (32, format!("{}{}", "\n".repeat(14), "A".repeat(40)), 501),
        (32, format!("{}{}", "\n".repeat(15), "A".repeat(40)), 431),
        (8, format!("{}GET / HTTP/1.1\r\n", "\r\n".repeat(5)), 431),
        (8, format!("{}{GET}", "\r\n".repeat(5)), 431),
    ];
    for (limit, request, ours) in cases {
        let shown = request.escape_debug().to_string();
        let both = if limit == 32 { [("hyper's", &hyper), ("own", &own)] } else { [("hyper's", &low[0]), ("own", &low[1])] };
        for (name, served) in both {
            let status = if name == "own" { ours } else { 431 };
            let (got, closed) = served.within(&request, SOON).await;
            assert!(closed && statuses(&got) == [status], "{name}, together, {shown}: {got}");
            let mut client = TcpStream::connect(served.addr).await.unwrap();
            for byte in request.bytes() {
                // The server may answer and close before the last byte is sent.
                if client.write_all(&[byte]).await.is_err() || client.flush().await.is_err() {
                    break;
                }
                tokio::task::yield_now().await;
            }
            let (got, closed) = read(&mut client, SOON).await;
            assert!(closed && statuses(&got) == [status], "{name}, a byte at a time, {shown}: {got}");
        }
    }
    hyper.stop().await;
    own.stop().await;
    for served in low {
        served.stop().await;
    }
}

/// A head refused at the limit gets the same answer however its bytes are read, behind a request
/// that was answered and kept: in one write, and with the read stopped where the refusal is
/// decided and the rest sent after it, behind a GET, whose head is read no further than the
/// limit, and behind a POST, whose body's read brings what follows with it. Empty lines that
/// reach the limit are its 431, and more lines than are taken its 400, with an HTTP/2 preface
/// behind them too, which is not looked for behind a refusal of the lines alone; and a method
/// that fills what one empty line leaves of the limit is the 501 with too many headers or a byte
/// no request line has behind it, which the parser sees only where they came with it; and behind
/// either first request, a head with a bad header byte past the limit is the 431 either way.
/// hyper's answers, recorded here and not changed, follow the read in some of these.
#[tokio::test]
async fn a_refusal_at_the_limit_is_the_same_however_the_bytes_are_read() {
    const PREFACE: &str = "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
    let kept = "GET / HTTP/1.1\r\nhost:localhost\r\n\r\n";
    assert_eq!(kept.len(), 34);
    let headers: String = (0..101).map(|at| format!("x-{at}: 1\r\n")).collect();
    // The first request a GET, whose head the connection reads no further than the limit, or a
    // POST, whose body is longer than the limit, so that its read brings the bytes behind it.
    let posted = format!("POST /read HTTP/1.1\r\n{HOST}content-length: 400\r\n\r\n{}", "h".repeat(400));
    let method = |kept: &str| format!("{kept}\r\n{}", "A".repeat(298));
    // The limit, the bytes up to where a read stops and the rest, Corten's answer to the second
    // request, then hyper's answers, sent whole and split.
    type Case = (usize, String, String, u16, [&'static [u16]; 2]);
    let long_head = format!("{GET}GET / HTTP/1.1\r\n{HOST}cookie: {}", "x".repeat(300));
    let cases: [Case; 8] = [
        // A byte no header has, past the limit, including in a body's read-ahead.
        (300, long_head, "\x01\r\n\r\n".to_owned(), 431, [&[200, 400], &[200, 431]]),
        (
            300,
            format!("{posted}GET / HTTP/1.1\r\nx: {}", "a".repeat(281)),
            "\x01\r\n\r\n".to_owned(),
            431,
            [&[200, 400], &[200, 431]],
        ),
        (34, format!("{kept}{}", "\r\n".repeat(17)), PREFACE.to_owned(), 431, [&[200], &[200, 431]]),
        (300, method(GET), format!(" / HTTP/1.1\r\n{HOST}{headers}\r\n"), 501, [&[200, 431], &[200, 431]]),
        (300, method(GET), "\x01 / HTTP/1.1\r\n\r\n".to_owned(), 501, [&[200, 400], &[200, 431]]),
        (300, format!("{posted}{}", "\r\n".repeat(17)), PREFACE.to_owned(), 400, [&[200], &[200]]),
        (300, method(&posted), format!(" / HTTP/1.1\r\n{HOST}{headers}\r\n"), 501, [&[200, 431], &[200, 431]]),
        (300, method(&posted), "\x01 / HTTP/1.1\r\n\r\n".to_owned(), 501, [&[200, 400], &[200, 431]]),
    ];
    let mut wrong = Vec::new();
    for (limit, first, then, ours, theirs) in cases {
        let shown = format!("limit {limit}, {:?}", &then[..then.len().min(20)]);
        for own in BOTH {
            let served = Served::start(App::new(routes()).max_request_head(limit), own).await;
            for (split, theirs) in [false, true].into_iter().zip(theirs) {
                let mut client = TcpStream::connect(served.addr).await.unwrap();
                if split {
                    client.write_all(first.as_bytes()).await.unwrap();
                    client.flush().await.unwrap();
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    // The connection may have answered and closed already.
                    let _ = client.write_all(then.as_bytes()).await;
                } else {
                    client.write_all(format!("{first}{then}").as_bytes()).await.unwrap();
                }
                let (got, closed) = read(&mut client, SOON).await;
                let expected = if own { vec![200, ours] } else { theirs.to_vec() };
                if !(closed && statuses(&got) == expected) {
                    wrong.push(format!("own {own}, split {split}, {shown}: wants {expected:?}, got {:?}", statuses(&got)));
                }
            }
            served.stop().await;
        }
    }
    assert!(wrong.is_empty(), "{} differ:\n{}", wrong.len(), wrong.join("\n"));
}

const H2_PREFACE: &str = "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

#[tokio::test(start_paused = true)]
async fn a_taken_head_with_invalid_lengths_closes_silently_only_before_a_buffered_preface() {
    for own in BOTH {
        let connect = super::h1_fuzz::serve_app(App::new(routes()), own, HTTP.head);
        for lengths in ["content-length: x", "content-length: 1\r\ncontent-length: 2"] {
            for suffix in ["", "PRI * HTTP/2.0\r\n\r\nSX", H2_PREFACE] {
                let (mut client, server) = tokio::io::duplex(4096);
                client.write_all(format!("GET / HTTP/1.1\r\n{HOST}{lengths}\r\n\r\n{suffix}").as_bytes()).await.unwrap();
                connect.send(server).unwrap();
                let mut reply = String::new();
                tokio::time::timeout(SOON, client.read_to_string(&mut reply)).await.unwrap().unwrap();
                if suffix == H2_PREFACE {
                    assert!(reply.is_empty(), "own: {own}, {lengths}: {reply}");
                } else {
                    assert_eq!(statuses(&reply), [400], "own: {own}, {lengths}: {reply}");
                }
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn only_cortens_connection_waits_for_the_rest_of_an_exact_preface() {
    for own in BOTH {
        let connect = super::h1_fuzz::serve_app(App::new(routes()), own, HTTP.head);
        for cut in [12, 18, 23] {
            let (mut client, server) = tokio::io::duplex(4096);
            connect.send(server).unwrap();
            client.write_all(&H2_PREFACE.as_bytes()[..cut]).await.unwrap();
            let mut reply = String::new();
            if own {
                assert!(tokio::time::timeout(Duration::from_millis(1), client.read_u8()).await.is_err());
                client.write_all(&H2_PREFACE.as_bytes()[cut..]).await.unwrap();
            }
            tokio::time::timeout(SOON, client.read_to_string(&mut reply)).await.unwrap().unwrap();
            if own {
                assert!(reply.is_empty(), "cut {cut}: {reply}");
            } else {
                assert_eq!(statuses(&reply), [400], "cut {cut}: {reply}");
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_split_unfinished_head_and_a_split_preface_keep_their_refusal() {
    let valid = "GET / HTTP/1.1\r\nx: ";
    let bad = format!("{valid}\x01{}", "x".repeat(300 - valid.len() - 1));
    let bad_at_limit = format!("{valid}{}\x01", "x".repeat(300 - valid.len() - 1));
    let mut wrong = Vec::new();
    for (wire, cuts, expected) in [
        (bad.as_str(), vec![0, valid.len()], vec![400]),
        (bad_at_limit.as_str(), vec![0, 299], vec![400]),
        (H2_PREFACE, (0..H2_PREFACE.len()).collect(), vec![]),
        ("PRI * HTTP/2.0\r\n\r\nSX", vec![0, 18, 19], vec![400]),
    ] {
        for cut in cuts {
            let (mut client, server) = tokio::io::duplex(4096);
            let ending = AtomicBool::new(false);
            let handled = Arc::new(AtomicUsize::new(0));
            let serving = crate::h1::serve(server, Hi(handled.clone()), OwnHttp1 { head: 300, ..HTTP }, None, false, &ending);
            let asking = async {
                client.write_all(&wire.as_bytes()[..cut]).await.unwrap();
                tokio::time::sleep(Duration::from_millis(1)).await;
                let _ = client.write_all(&wire.as_bytes()[cut..]).await;
                let mut reply = String::new();
                client.read_to_string(&mut reply).await.unwrap();
                if expected.is_empty() {
                    assert!(reply.is_empty(), "preface cut at {cut}: {reply}");
                }
                statuses(&reply)
            };
            let (_, got) = tokio::time::timeout(SOON, async { tokio::join!(serving, asking) }).await.unwrap();
            assert_eq!(handled.load(SeqCst), 0);
            if got != expected {
                wrong.push((wire.len(), cut, got, expected.clone()));
            }
        }
    }
    assert!(wrong.is_empty(), "(length, cut, got, expected): {wrong:?}");
}

/// An HTTP/1.0 client is answered as one (`HTTP/1.0`, never chunked) and its connection closed
/// after the answer unless it asked to keep it, which the answer then says; a streamed body ends
/// with the connection either way.
#[tokio::test]
async fn an_http_1_0_client_keeps_its_connection_only_if_it_asks() {
    let own = Served::start(App::new(routes()), true).await;
    let got = own.closed("GET / HTTP/1.0\r\n\r\nGET / HTTP/1.0\r\n\r\n").await;
    assert_eq!(statuses(&got), [200], "{got}");
    assert!(got.starts_with("HTTP/1.0 200 OK\r\n") && !got.contains("keep-alive") && got.ends_with("hi"), "{got}");

    let got = own.closed("GET / HTTP/1.0\r\nConnection: Keep-Alive\r\n\r\nGET /json HTTP/1.0\r\n\r\n").await;
    assert_eq!(statuses(&got), [200, 200], "{got}");
    assert_eq!(got.matches("connection: keep-alive\r\n").count(), 1, "{got}");

    let got = own.closed("GET /stream HTTP/1.0\r\nconnection: keep-alive\r\n\r\nGET / HTTP/1.0\r\n\r\n").await;
    assert_eq!(statuses(&got), [200], "the stream's end is the connection's: {got}");
    assert!(!got.contains("transfer-encoding") && !got.contains("content-length"), "{}", &got[..got.len().min(400)]);
    let (head, body) = got.split_once("\r\n\r\n").unwrap();
    assert_eq!(body.len(), "firstsecondlast".len() + X.len(), "the body as it is, not chunked");
    assert!(!head.contains("connection: keep-alive"), "a close-delimited body cannot keep the connection: {head}");
    own.stop().await;
}

const KEEP_10: &str = "GET / HTTP/1.0\r\nConnection: Keep-Alive\r\n\r\n";

#[tokio::test]
async fn http_1_0_does_not_advertise_keep_alive_after_it_observes_eof() {
    use std::future::{poll_fn, Future};
    use std::pin::Pin;
    use tokio::sync::oneshot::channel;

    for first in [false, true] {
        let (entered, waiting) = channel();
        let (seen, fin_read) = channel();
        let (release, released) = channel();
        let gate = Arc::new(std::sync::Mutex::new(Some((entered, seen, released))));
        let app = App::new(Routes::from(Table::new().route("/", get(|| async { "first" })).route(
            "/last",
            get(move || {
                let (entered, seen, mut released) = gate.lock().unwrap().take().unwrap();
                async move {
                    let before = crate::h1::ENDS_SEEN.get();
                    entered.send(()).unwrap();
                    let mut seen = Some(seen);
                    poll_fn(|cx| {
                        if crate::h1::ENDS_SEEN.get() > before {
                            if let Some(seen) = seen.take() {
                                seen.send(()).unwrap();
                            }
                        }
                        Pin::new(&mut released).poll(cx)
                    })
                    .await
                    .unwrap();
                    "last"
                }
            }),
        )));
        let own = Served::start(app, true).await;
        let mut client = TcpStream::connect(own.addr).await.unwrap();
        let prefix = if first { KEEP_10 } else { "" };
        let request = format!("{prefix}GET /last HTTP/1.0\r\nConnection: keep-alive\r\n\r\n");
        client.write_all(request.as_bytes()).await.unwrap();
        tokio::time::timeout(SOON, waiting).await.expect("the final handler is waiting").unwrap();
        client.shutdown().await.unwrap();
        tokio::time::timeout(SOON, fin_read).await.expect("the server saw FIN before the final answer").unwrap();
        release.send(()).unwrap();
        let mut wire = String::new();
        tokio::time::timeout(SOON, client.read_to_string(&mut wire)).await.expect("clean EOF").unwrap();
        own.stop().await;
        assert_eq!(statuses(&wire), vec![200; 1 + usize::from(first)], "{wire}");
        let (prefix, last) = wire.rsplit_once("HTTP/1.0 200 OK\r\n").unwrap();
        if first {
            assert!(prefix.contains("\r\nconnection: keep-alive\r\n") && prefix.ends_with("\r\n\r\nfirst"), "{prefix}");
        }
        let (head, body) = last.split_once("\r\n\r\n").unwrap();
        assert_eq!(body, "last", "{wire}");
        assert!(!head.lines().any(|line| line.eq_ignore_ascii_case("connection: keep-alive")), "{wire}");
    }
}

/// A deferred policy goes where the stages put a scope's lines: after every line the answer
/// brought, before the `Cache-Control` they add after them, and after the answer's lines where
/// it has none.
#[test]
fn a_deferred_policy_is_written_before_cache_control_or_after_the_answer_s_lines() {
    use crate::h1::head::{self, Asked, Known};
    use crate::security::DeferredPolicy;
    let policy = DeferredPolicy::new(b"x-policy: 1\r\n".to_vec(), false);
    let names = |lines: &[(&'static str, &'static str)], policy: Option<&DeferredPolicy>, keep_alive: bool| {
        let mut headers = HeaderMap::new();
        for (name, value) in lines {
            headers.append(*name, HeaderValue::from_static(value));
        }
        let mut bytes = Vec::new();
        let asked = Asked { head: false, http11: true, keep_alive };
        head::write(&mut bytes, StatusCode::OK, ::http::Version::HTTP_11, &mut headers, Known::Exactly(2), asked, policy)
            .unwrap();
        let head = String::from_utf8(bytes).unwrap();
        let names: Vec<String> = head
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(':'))
            .map(|(name, _)| name.to_owned())
            .filter(|name| !matches!(name.as_str(), "date" | "content-length"))
            .collect();
        assert_eq!(head.matches("x-policy: 1\r\n").count(), usize::from(policy.is_some()), "{head}");
        names
    };
    let kind = ("content-type", "text/html; charset=utf-8");
    let cache = ("cache-control", "private, no-cache");
    let shell = ("corten-shell", "0");
    let (vary, coding) = (("vary", "corten, accept"), ("vary", "accept-encoding"));
    for (lines, expected) in [
        (&[kind, cache][..], &["content-type", "x-policy", "cache-control"][..]),
        (
            &[kind, vary, coding, shell, cache, ("etag", "\"a\"")],
            &["content-type", "vary", "vary", "corten-shell", "x-policy", "cache-control", "etag"],
        ),
        (&[kind, vary, shell], &["content-type", "vary", "corten-shell", "x-policy"]),
        (&[cache], &["x-policy", "cache-control"]),
        (&[], &["x-policy"]),
        (&[kind, ("connection", "close")], &["content-type", "x-policy", "connection"]),
    ] {
        assert_eq!(names(lines, Some(&policy), true), expected, "{lines:?}");
        let without: Vec<&str> = expected.iter().copied().filter(|name| *name != "x-policy").collect();
        assert_eq!(names(lines, None, true), without, "{lines:?}");
    }
    // The Connection this writer adds to a closing answer comes after the policy too.
    assert_eq!(names(&[kind], Some(&policy), false), ["content-type", "x-policy", "connection"]);
    assert_eq!(names(&[kind], None, false), ["content-type", "connection"]);
    assert_eq!(names(&[kind, cache], Some(&policy), false), ["content-type", "x-policy", "cache-control", "connection"]);
    // A settled block has the `Cache-Control` in it, so no line of the map marks its place: it
    // goes straight after the type, before the `Vary` compression adds and any `Connection`.
    let settled = DeferredPolicy::new(b"x-policy: 1\r\ncache-control: private, no-cache\r\n".to_vec(), true);
    for (lines, keep_alive, expected) in [
        (&[kind][..], true, &["content-type", "x-policy", "cache-control"][..]),
        (&[], true, &["x-policy", "cache-control"]),
        (&[kind, coding], true, &["content-type", "x-policy", "cache-control", "vary"]),
        (&[kind, coding], false, &["content-type", "x-policy", "cache-control", "vary", "connection"]),
        (&[], false, &["x-policy", "cache-control", "connection"]),
    ] {
        assert_eq!(names(lines, Some(&settled), keep_alive), expected, "{lines:?}");
    }
    // One with compression's `Vary` in it as well: only a `Connection` is left to follow it.
    let varied = [settled.as_bytes(), b"vary: accept-encoding\r\n"].concat();
    let varied = DeferredPolicy::new(varied, true);
    assert_eq!(names(&[kind], Some(&varied), true), ["content-type", "x-policy", "cache-control", "vary"]);
    assert_eq!(names(&[kind], Some(&varied), false), ["content-type", "x-policy", "cache-control", "vary", "connection"]);
}

#[test]
fn http_1_0_removes_keep_alive_beside_an_opaque_connection_member() {
    use crate::h1::head::{self, Asked, Coding, Known};
    use ::http::Version;

    for (keeps, version, field, expected) in [
        (false, Version::HTTP_11, &b"x-\xe9, keep-alive"[..], &b"connection: x-\xe9\r\n"[..]),
        (true, Version::HTTP_11, &b"x-\xe9, close, keep-alive"[..], &b"connection: x-\xe9, close\r\n"[..]),
        (true, Version::HTTP_10, &b"x-\xe9, keep-alive"[..], &b"connection: x-\xe9\r\n"[..]),
        (true, Version::HTTP_2, &b"x-\xe9, keep-alive"[..], &b"connection: x-\xe9\r\n"[..]),
    ] {
        let mut headers = HeaderMap::new();
        headers.append(header::CONNECTION, HeaderValue::from_bytes(field).unwrap());
        let mut bytes = Vec::new();
        let framing = head::write(
            &mut bytes,
            StatusCode::OK,
            version,
            &mut headers,
            Known::Exactly(2),
            Asked { head: false, http11: false, keep_alive: keeps },
            None,
        )
        .unwrap();
        assert_eq!(framing, (Coding::Length(2), true));
        assert!(bytes.windows(expected.len()).any(|line| line == expected), "{bytes:?}");
        assert!(!bytes.windows(b"keep-alive".len()).any(|token| token == b"keep-alive"), "{bytes:?}");
    }
}

#[test]
fn http_1_0_advertises_persistence_only_when_the_reply_can_keep_the_socket() {
    use crate::h1::head::{self, Asked, Coding, Known};
    use ::http::Version;
    let write = |http11, head, keeps, status, known, length: Option<&'static str>, values: &[&'static str]| {
        let mut headers = HeaderMap::new();
        if let Some(length) = length {
            headers.insert(header::CONTENT_LENGTH, HeaderValue::from_static(length));
        }
        for value in values {
            headers.append(header::CONNECTION, HeaderValue::from_static(value));
        }
        let mut bytes = Vec::new();
        let framing = head::write(
            &mut bytes,
            status,
            Version::HTTP_11,
            &mut headers,
            known,
            Asked { head, http11, keep_alive: keeps },
            None,
        )
        .unwrap();
        (dateless(std::str::from_utf8(&bytes).unwrap()), framing)
    };
    let ok = StatusCode::OK;
    let (answer, result) = write(false, false, true, ok, Known::Unknown, None, &["X, KeEp-AlIvE", "x-keep-alive-y"]);
    assert_eq!(result, (Coding::Close, true));
    assert_eq!(answer, "HTTP/1.0 200 OK\r\nconnection: X, x-keep-alive-y\r\ndate: -\r\n\r\n");

    let (answer, result) = write(false, false, true, ok, Known::Exactly(2), None, &["keep-alive", "close, X"]);
    assert_eq!(result, (Coding::Length(2), true));
    assert!(answer.contains("connection: close, X\r\n") && !answer.contains("keep-alive"), "{answer}");

    let (answer, result) =
        write(false, false, true, ok, Known::Exactly(2), None, &[" Keep-Alive , close , KEEP-ALIVE", "X  , Y", "keep-alive"]);
    assert_eq!(result, (Coding::Length(2), true));
    assert!(answer.contains("connection: close, X  , Y\r\n"), "{answer}");
    let (answer, result) = write(false, false, false, ok, Known::Exactly(2), None, &["keep-alive"]);
    assert_eq!(result, (Coding::Length(2), true));
    assert!(!answer.contains("connection:"), "{answer}");

    for (head, status, length, size) in [(false, ok, Some("2"), 2), (true, ok, None, 0), (false, StatusCode::NO_CONTENT, None, 0)]
    {
        let (answer, result) = write(false, head, true, status, Known::Unknown, length, &[]);
        assert_eq!(result, (Coding::Length(size), false));
        assert!(answer.contains("connection: keep-alive\r\n"), "{answer}");
    }

    let (answer, result) = write(true, false, false, ok, Known::Unknown, None, &["keep-alive"]);
    assert_eq!(result, (Coding::Chunked, true));
    assert!(answer.contains("connection: keep-alive, close\r\n"), "{answer}");
}

/// An exact `keep-alive` token keeps an HTTP/1.0 connection unless `close` is present; a
/// look-alike does not. Check each head whole and split, counting handlers as well as replies.
#[tokio::test(start_paused = true)]
async fn http_1_0_tokens_keep_the_native_connection() {
    for (lines, kept) in [
        ("", false),
        ("connection: x-keep-alive-y\r\n", false),
        ("connection: , upgrade ,\r\nCONNECTION: , KeEp-AlIvE , keep-alive\r\n", true),
        ("connection: close, upgrade, Keep-Alive\r\nUpgrade: echo\r\n", false),
        ("connection: upgrade, x-keep-alive-y\r\nUpgrade: echo\r\n", false),
        ("connection: KEEP-ALIVE, cLoSe\r\n", false),
        ("connection: close\r\nconnection: keep-alive\r\n", false),
        ("connection: keep-alive\r\nconnection: close\r\n", false),
    ] {
        let head = format!("GET / HTTP/1.0\r\n{lines}\r\n");
        let sent = format!("{head}GET / HTTP/1.0\r\n\r\n");
        for cut in 0..head.len() {
            let (mut client, server) = tokio::io::duplex(4096);
            let (ending, handled) = (AtomicBool::new(false), Arc::new(AtomicUsize::new(0)));
            let serving = async {
                let handed = crate::h1::serve(server, Hi(handled.clone()), HTTP, None, false, &ending).await;
                assert!(handed.is_none(), "{lines:?} at {cut}: the connection is native");
            };
            let asking = async {
                client.write_all(&sent.as_bytes()[..cut]).await.unwrap();
                tokio::time::sleep(Duration::from_millis(1)).await;
                client.write_all(&sent.as_bytes()[cut..]).await.unwrap();
                let mut got = String::new();
                client.read_to_string(&mut got).await.unwrap();
                got
            };
            let ((), got) = tokio::time::timeout(SOON, async { tokio::join!(serving, asking) }).await.unwrap();
            let answers = 1 + usize::from(kept);
            assert_eq!(got.matches("HTTP/1.0 200 OK\r\n").count(), answers, "{lines:?} at {cut}: {got}");
            assert_eq!(got.matches("connection: keep-alive\r\n").count(), usize::from(kept), "{lines:?} at {cut}: {got}");
            assert_eq!(handled.load(SeqCst), answers, "{lines:?} at {cut}");
        }
    }
}

#[tokio::test]
async fn http_1_0_and_1_1_each_set_the_version_of_the_next_parser_refusal() {
    let own = Served::start(App::new(routes()), true).await;
    let hyper = Served::start(App::new(routes()), false).await;
    const BAD: &str = "GET / HTTP/1.1\r\nhost : localhost\r\n\r\n";
    const BAD_LENGTH: &str = "GET / HTTP/1.1\r\ncontent-length: x\r\n\r\n";
    let old_refusal = "HTTP/1.0 400 Bad Request\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    let new_refusal = "HTTP/1.1 400 Bad Request\r\nconnection: close\r\ncontent-length: 0\r\ndate: -\r\n\r\n";
    for (before, bad, versions, refusal) in [
        (String::new(), BAD, &[][..], new_refusal),
        (KEEP_10.to_owned(), BAD, &["HTTP/1.0"][..], old_refusal),
        (KEEP_10.to_owned(), BAD_LENGTH, &["HTTP/1.0"][..], old_refusal),
        (format!("{GET}{KEEP_10}"), BAD, &["HTTP/1.1", "HTTP/1.0"][..], old_refusal),
        (format!("{KEEP_10}{GET}"), BAD, &["HTTP/1.0", "HTTP/1.1"][..], new_refusal),
    ] {
        let request = before + bad;
        let got = dateless(&own.closed(&request).await);
        assert!(got.ends_with(refusal), "{got}");
        let seen: Vec<_> = got.match_indices(" 200 OK\r\n").map(|(at, _)| &got[at - 8..at]).collect();
        assert_eq!(seen, versions, "{got}");
        assert_eq!(got, dateless(&hyper.closed(&request).await), "{request:?}");
    }
    own.stop().await;
    hyper.stop().await;
}

#[tokio::test]
async fn http_1_0_framing_and_host_checks_match_hyper() {
    let own = Served::start(App::new(routes()), true).await;
    let hyper = Served::start(App::new(routes()), false).await;
    for (line, headers, body, statuses_expected, length) in [
        ("GET /", "", "", &[200, 200][..], Some("2")),
        ("GET /empty", "", "", &[200, 200][..], Some("0")),
        ("GET /stream", "", "", &[200][..], None),
        ("GET /length-of-a-stream", "", "", &[200, 200][..], Some("20495")),
        ("GET /chunked", "", "", &[200, 200][..], Some("2")),
        ("GET /none", "", "", &[204, 200][..], None),
        ("GET /not-modified", "", "", &[304, 200][..], None),
        ("HEAD /", "", "", &[200, 200][..], Some("2")),
        ("HEAD /stream", "", "", &[200, 200][..], None),
        ("GET /close", "", "", &[200][..], Some("3")),
        ("GET /", "host: example.invalid\r\n", "", &[421, 200][..], Some("20")),
        ("GET http://localhost/", "", "", &[200, 200][..], Some("2")),
        ("GET http://localhost/", "host: example.invalid\r\n", "", &[200, 200][..], Some("2")),
        ("GET http://example.invalid/", HOST, "", &[421, 200][..], Some("20")),
        ("POST /read", "content-length: 5\r\nexpect: 100-continue\r\n", "hello", &[200, 200][..], Some("6")),
    ] {
        let request = format!("{line} HTTP/1.0\r\nconnection: keep-alive\r\n{headers}\r\n{body}{}", last());
        let got = own.closed(&request).await;
        assert!(got.starts_with("HTTP/1.0 "), "{line}: {got:.400}");
        assert_eq!(statuses(&got), statuses_expected, "{request:?}: {got:.400}");
        let (first, behind) = got.split_once("\r\n\r\n").unwrap();
        assert!(!first.contains("transfer-encoding:") && !first.contains("trailer:"), "{first}");
        assert_eq!(first.lines().find_map(|line| line.strip_prefix("content-length: ")), length, "{first}");
        if line.starts_with("HEAD ") || matches!(statuses_expected[0], 204 | 304) {
            assert!(behind.starts_with("HTTP/1.1 200 OK\r\n"), "{request:?}: {behind:.300}");
        }
        if line == "POST /read" {
            assert!(behind.starts_with("read 5HTTP/1.1 200 OK\r\n"), "{behind}");
        }
        let theirs = hyper.closed(&request).await;
        match line {
            "GET /stream" => assert_closing_http10_connection_diff(&got, &theirs, "keep-alive", None),
            "GET /close" => assert_closing_http10_connection_diff(&got, &theirs, "close, keep-alive", Some("close")),
            _ => assert_eq!(dateless(&got), dateless(&theirs), "{request:?}"),
        }
    }
    let bad = format!("{KEEP_10}POST /read HTTP/1.0\r\ntransfer-encoding: chunked\r\n\r\n{}", last());
    let got = dateless(&own.closed(&bad).await);
    assert_eq!(statuses(&got), [200, 400], "{got}");
    assert!(got.ends_with("HTTP/1.0 400 Bad Request\r\ncontent-length: 0\r\ndate: -\r\n\r\n"), "{got}");
    assert_eq!(got, dateless(&hyper.closed(&bad).await));
    own.stop().await;
    hyper.stop().await;
}

#[tokio::test]
async fn http_1_0_normalizes_an_application_response() {
    use ::http::Version;
    let answer = |version, connections: &'static [&'static str]| async move {
        let mut answer = "hi".into_response();
        *answer.version_mut() = version;
        for connection in connections {
            answer.headers_mut().append(header::CONNECTION, ::http::HeaderValue::from_static(connection));
        }
        answer
    };
    let app = || {
        App::new(Routes::from(
            Table::new()
                .route("/old", get(move || answer(Version::HTTP_10, &[])))
                .route("/keep", get(move || answer(Version::HTTP_10, &["Keep-Alive"])))
                .route("/both", get(move || answer(Version::HTTP_10, &["Keep-Alive, Close"])))
                .route("/repeated", get(move || answer(Version::HTTP_10, &["Keep-Alive", "Close"])))
                .route("/http2", get(move || answer(Version::HTTP_2, &[])))
                .route("/http2-keep", get(move || answer(Version::HTTP_2, &["Keep-Alive"])))
                .route("/last", get(|| async { "last" })),
        ))
    };
    let (own, hyper) = (Served::start(app(), true).await, Served::start(app(), false).await);
    for (path, line, kept) in [
        ("/old", None, false),
        ("/keep", Some("Keep-Alive"), true),
        ("/both", Some("Close"), false),
        ("/repeated", Some("Close"), false),
        ("/http2", None, false),
        ("/http2-keep", Some("Keep-Alive"), true),
    ] {
        let request = format!("GET {path} HTTP/1.0\r\nconnection: keep-alive\r\n\r\nGET /last HTTP/1.0\r\n\r\n");
        let got = own.closed(&request).await;
        let (head, body) = got.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("HTTP/1.0 200 OK\r\n"), "{got}");
        assert_eq!(head.lines().find_map(|line| line.strip_prefix("connection: ")), line, "{got}");
        assert_eq!(body.contains("HTTP/1.0 200 OK\r\n") && body.ends_with("last"), kept, "{got}");
        let theirs = hyper.closed(&request).await;
        if path == "/http2" {
            let (first, rest) = theirs.split_once("\r\n\r\n").unwrap();
            assert_eq!(dateless(&format!("{first}\r\n\r\nhi")), dateless(&got), "{theirs}");
            assert!(rest.starts_with("hiHTTP/1.0 200 OK\r\n") && rest.ends_with("last"), "{theirs}");
            assert_eq!(body, "hi", "{got}");
        } else if matches!(path, "/both" | "/repeated") {
            assert_closing_http10_connection_diff(&got, &theirs, "Keep-Alive, Close", Some("Close"));
        } else {
            assert_eq!(dateless(&got), dateless(&theirs), "{path}");
        }
    }
    own.stop().await;
    hyper.stop().await;
}

#[tokio::test]
async fn a_refusal_after_kept_http_1_0_uses_the_last_accepted_version() {
    let own = Served::start(App::new(routes()), true).await;
    let refusal = format!("{KEEP_10}POST /read HTTP/1.1\r\n{HOST}upgrade: echo\r\ncontent-length: x\r\n\r\n");
    let got = dateless(&own.closed(refusal).await);
    assert_eq!(statuses(&got), [200, 400], "{got}");
    assert!(got.starts_with("HTTP/1.0 200 OK\r\n"), "{got}");
    assert!(got.ends_with("HTTP/1.0 400 Bad Request\r\ncontent-length: 0\r\ndate: -\r\n\r\n"), "{got}");
    own.stop().await;
}

#[cfg(feature = "log")]
#[tokio::test]
async fn http_1_final_informational_answer_logs_its_wire_status() {
    let lines = Lines(Arc::default());
    let _logging = log_to(&lines);
    for own in BOTH {
        let served = Served::start(App::new(routes()).access_log(true), own).await;
        for (path, version, extra, expected) in [
            ("/interim", "HTTP/1.1", "", 500),
            ("/interim", "HTTP/1.0", "", 500),
            ("/switch", "HTTP/1.1", "", if own { 500 } else { 101 }),
            ("/switch", "HTTP/1.0", "", if own { 500 } else { 101 }),
            ("/switch", "HTTP/1.0", "upgrade: echo\r\n", if own { 500 } else { 101 }),
        ] {
            let wire = served.closed(format!("GET {path} {version}\r\n{HOST}{extra}connection: close\r\n\r\n")).await;
            assert_eq!(statuses(&wire), [expected], "own: {own}, {path} {version}: {wire}");
            let logs = String::from_utf8(std::mem::take(&mut *lines.0.lock().unwrap())).unwrap();
            let events: Vec<_> = logs.lines().filter(|line| line.contains("corten::access:")).collect();
            let [line] = events[..] else { panic!("own: {own}, {path} {version}: {logs}") };
            assert!(
                line.contains(&format!("path=\"{path}\"")) && line.contains(&format!("status={expected} bytes=0")),
                "own: {own}, {path} {version}: {line}"
            );
        }
        served.stop().await;
    }
}

/// A planned read that panics or passes its deadline is logged with its method and path, as the
/// same read through hyper's connection is: the plan moves the request's URI into the log's
/// target rather than copying it.
#[cfg(all(feature = "json", feature = "log"))]
#[tokio::test]
async fn a_planned_read_s_panic_and_deadline_are_logged_with_its_path() {
    use crate::h1::head::PLANNED_WRITES;
    #[derive(crate::Route)]
    #[route("/api/logged/{id}")]
    struct Logged {
        id: u32,
    }
    let app = || {
        App::new(Routes::new()).dev(false).api::<ApiRoot>(|api| {
            api.deadline(Duration::from_millis(50)).route::<Logged>(crate::route::get(
                |crate::Params(at): crate::Params<Logged>| async move {
                    match at.id {
                        0 => std::future::pending().await,
                        1 => panic!("a logged read failed"),
                        id => crate::Json(id),
                    }
                },
            ))
        })
    };
    let lines = Lines(Arc::default());
    let _logging = log_to(&lines);
    for own in BOTH {
        let served = Served::start(app(), own).await;
        let before = PLANNED_WRITES.get();
        let ok = served.closed(format!("GET /api/logged/7?x=1 HTTP/1.1\r\n{HOST}connection: close\r\n\r\n")).await;
        assert_eq!(statuses(&ok), [200], "own: {own}: {ok}");
        assert_eq!(PLANNED_WRITES.get() - before, usize::from(own), "own: {own}: the read is planned on Corten's connection");
        for (id, status, says) in [(1, 500, "panicked: a logged read failed"), (0, 503, "passed its 50ms deadline")] {
            let got = served.closed(format!("GET /api/logged/{id}?x=1 HTTP/1.1\r\n{HOST}connection: close\r\n\r\n")).await;
            assert_eq!(statuses(&got), [status], "own: {own}, {id}: {got}");
            let logs = String::from_utf8(std::mem::take(&mut *lines.0.lock().unwrap())).unwrap();
            assert!(logs.contains(&format!("corten: GET /api/logged/{id} {says}")), "own: {own}, {id}: {logs}");
        }
        served.stop().await;
    }
}

#[tokio::test]
async fn http_1_0_does_not_send_a_switch_or_an_interim_answer() {
    let (own, hyper) = (Served::start(App::new(routes()), true).await, Served::start(App::new(routes()), false).await);
    for (path, their_status) in [("/switch", 101), ("/interim", 500)] {
        let request = format!("GET {path} HTTP/1.0\r\nconnection: keep-alive\r\n\r\n{}", last());
        let got = dateless(&own.closed(&request).await);
        assert_eq!(got, "HTTP/1.0 500 Internal Server Error\r\ncontent-length: 0\r\ndate: -\r\n\r\n");
        let theirs = hyper.closed(&request).await;
        assert_eq!(statuses(&theirs), [their_status], "{theirs}");
        let version = if path == "/switch" { "HTTP/1.0 " } else { "HTTP/1.1 " };
        assert!(theirs.starts_with(version), "{theirs}");
    }
    own.stop().await;
    hyper.stop().await;
}

#[cfg(feature = "log")]
#[tokio::test]
async fn http_1_0_discards_a_malformed_length_on_an_informational_answer() {
    let lines = Lines(Arc::default());
    let _logging = log_to(&lines);
    let table = Table::new()
        .route("/interim", get(|| async { (StatusCode::PROCESSING, [(header::CONTENT_LENGTH, "abc")]) }))
        .route("/switch", get(|| async { (StatusCode::SWITCHING_PROTOCOLS, [(header::CONTENT_LENGTH, "abc")]) }));
    let own = Served::start(App::new(Routes::from(table)).access_log(true), true).await;
    for path in ["/interim", "/switch"] {
        let request = format!("GET {path} HTTP/1.0\r\n{HOST}connection: keep-alive\r\n\r\n{}", last());
        let got = dateless(&own.closed(request).await);
        let log = String::from_utf8(std::mem::take(&mut *lines.0.lock().unwrap())).unwrap();
        let events: Vec<_> = log.lines().filter(|line| line.contains("corten::access:")).collect();
        assert_eq!(events.len(), 1, "{path}: {log}");
        assert!(events[0].contains(&format!("path=\"{path}\"")) && events[0].contains("status=500 bytes=0"), "{log}");
        assert_eq!(got, "HTTP/1.0 500 Internal Server Error\r\ncontent-length: 0\r\ndate: -\r\n\r\n", "{path}");
    }
    own.stop().await;
}

#[test]
fn http_1_0_does_not_advertise_a_length_it_cannot_send() {
    use crate::h1::head::{write, Asked, Coding, Known};
    let asked = Asked { head: false, http11: false, keep_alive: true };
    let encode = |status| {
        let mut wire = Vec::new();
        let mut headers = ::http::HeaderMap::new();
        headers.insert(header::CONTENT_LENGTH, ::http::HeaderValue::from_static("1"));
        let coded = write(&mut wire, status, ::http::Version::HTTP_11, &mut headers, Known::Exactly(2), asked, None);
        (coded, String::from_utf8(wire).unwrap())
    };
    let (coded, wire) = encode(StatusCode::OK);
    assert!(coded.is_err() && wire.is_empty(), "{wire}");
    let (coded, wire) = encode(StatusCode::NO_CONTENT);
    assert_eq!(coded.unwrap(), (Coding::Length(0), false));
    assert_eq!(dateless(&wire), "HTTP/1.0 204 No Content\r\nconnection: keep-alive\r\ndate: -\r\n\r\n");
}

/// A length where no content follows describes the representation: on either version it has to
/// be decimal, of any size, and is not held to the body the connection does not send.
#[test]
fn length_metadata_is_decimal_without_counting_absent_content() {
    use crate::h1::head::{write, Asked, Coding, Known};
    for (head, status) in [(true, StatusCode::OK), (false, StatusCode::NOT_MODIFIED)] {
        for http11 in BOTH {
            let asked = Asked { head, http11, keep_alive: true };
            for (value, decimal) in
                [("00057", true), ("123456789012345678901", true), ("+5", false), ("1, 2", false), ("", false)]
            {
                let mut headers = ::http::HeaderMap::new();
                headers.insert(header::CONTENT_LENGTH, ::http::HeaderValue::from_static(value));
                let mut wire = Vec::new();
                let result = write(&mut wire, status, ::http::Version::HTTP_11, &mut headers, Known::Exactly(2), asked, None);
                if decimal {
                    assert_eq!(result.unwrap(), (Coding::Length(0), false));
                    let wire = String::from_utf8(wire).unwrap();
                    assert!(wire.contains(&format!("\r\ncontent-length: {value}\r\n")), "{wire}");
                    assert!(wire.ends_with("\r\n\r\n"), "{wire}");
                } else {
                    assert!(result.is_err() && wire.is_empty(), "{status} {value:?}: {wire:?}");
                }
            }
        }
    }
}

/// Values appended out of order are written grouped by name, in the order each name first
/// appeared: framing and `connection` values on one line, any other field on a line per value.
#[test]
fn native_head_groups_interleaved_values_by_name() {
    use crate::h1::head::{write, Asked, Coding, Known};
    let asked = Asked { head: false, http11: true, keep_alive: true };
    let x = ::http::HeaderName::from_static("x-a");
    let cases = [
        (
            [
                (header::TRANSFER_ENCODING, "gzip"),
                (x.clone(), "1"),
                (header::CONNECTION, "keep-alive"),
                (x.clone(), "2"),
                (header::TRANSFER_ENCODING, "chunked"),
                (header::CONNECTION, "upgrade"),
            ],
            "transfer-encoding: gzip, chunked\r\nx-a: 1\r\nx-a: 2\r\nconnection: keep-alive, upgrade\r\n",
        ),
        (
            [
                (x.clone(), "1"),
                (header::TRANSFER_ENCODING, "gzip"),
                (x.clone(), "2"),
                (header::TRANSFER_ENCODING, "br"),
                (x.clone(), "3"),
                (x.clone(), "4"),
            ],
            "x-a: 1\r\nx-a: 2\r\nx-a: 3\r\nx-a: 4\r\ntransfer-encoding: gzip, br, chunked\r\n",
        ),
    ];
    for (fields, lines) in cases {
        let mut headers = ::http::HeaderMap::new();
        for (name, value) in fields {
            headers.append(name, ::http::HeaderValue::from_static(value));
        }
        let mut wire = Vec::new();
        let coded = write(&mut wire, StatusCode::OK, ::http::Version::HTTP_11, &mut headers, Known::Unknown, asked, None);
        assert_eq!(coded.unwrap(), (Coding::Chunked, false));
        assert!(headers.is_empty());
        let wire = dateless(&String::from_utf8(wire).unwrap());
        assert_eq!(wire, format!("HTTP/1.1 200 OK\r\n{lines}date: -\r\n\r\n"));
    }
}

#[test]
fn native_field_prefixes_preserve_arbitrary_values_and_repeated_lines() {
    use crate::h1::head::{write, Asked, Known};
    let mut headers = ::http::HeaderMap::new();
    for name in [
        header::CONTENT_TYPE,
        header::CONTENT_SECURITY_POLICY,
        header::REFERRER_POLICY,
        header::X_FRAME_OPTIONS,
        header::X_CONTENT_TYPE_OPTIONS,
        header::CACHE_CONTROL,
        header::VARY,
        ::http::HeaderName::from_static("x-other"),
    ] {
        headers.append(name.clone(), ::http::HeaderValue::from_bytes(b"left\t\x80").unwrap());
        headers.append(name, ::http::HeaderValue::from_static(""));
    }
    headers.insert(header::DATE, ::http::HeaderValue::from_static("fixed"));
    headers.insert(header::CONTENT_LENGTH, ::http::HeaderValue::from_static("002"));
    let mut expected = b"HTTP/1.1 200 OK\r\n".to_vec();
    for (name, value) in &headers {
        expected.extend_from_slice(name.as_str().as_bytes());
        expected.extend_from_slice(b": ");
        expected.extend_from_slice(value.as_bytes());
        expected.extend_from_slice(b"\r\n");
    }
    expected.extend_from_slice(b"\r\n");
    let mut wire = Vec::new();
    let asked = Asked { head: true, http11: true, keep_alive: true };
    write(&mut wire, StatusCode::OK, ::http::Version::HTTP_11, &mut headers, Known::Nothing, asked, None).unwrap();
    assert_eq!(wire, expected);
}

/// A head refused after some fields were written leaves the output as it was and the map empty,
/// with its capacity kept, as dropping a partly read `drain` did.
#[test]
fn refused_native_head_rolls_back_and_empties_the_map() {
    use crate::h1::head::{write, Asked, Known};
    let asked = Asked { head: false, http11: true, keep_alive: true };
    let x = ::http::HeaderName::from_static("x-a");
    let cases = [
        (Known::Unknown, vec![(header::CONTENT_LENGTH, "1"), (header::CONTENT_LENGTH, "2")]),
        (Known::Unknown, vec![(header::CONTENT_LENGTH, "abc")]),
        (Known::Exactly(2), vec![(header::CONTENT_LENGTH, "3")]),
        (Known::Exactly(2), vec![(header::CONTENT_LENGTH, "2"), (header::TRANSFER_ENCODING, "chunked")]),
        (Known::Unknown, vec![(header::TRANSFER_ENCODING, "chunked"), (header::CONTENT_LENGTH, "2")]),
    ];
    for (body, fields) in cases {
        let mut headers = ::http::HeaderMap::with_capacity(32);
        headers.append(x.clone(), ::http::HeaderValue::from_static("1"));
        for (name, value) in &fields {
            headers.append(name, ::http::HeaderValue::from_static(value));
        }
        headers.append(x.clone(), ::http::HeaderValue::from_static("2"));
        let capacity = headers.capacity();
        let mut wire = b"before".to_vec();
        let coded = write(&mut wire, StatusCode::OK, ::http::Version::HTTP_11, &mut headers, body, asked, None);
        assert!(coded.is_err(), "{fields:?}");
        assert_eq!(wire, b"before", "{fields:?}");
        assert!(headers.is_empty(), "{fields:?}");
        assert_eq!(headers.capacity(), capacity, "{fields:?}");
    }
}

/// Neither an app-authored success nor a 101 opens a tunnel for HTTP/1.0 on the own connection.
#[tokio::test]
async fn http_1_0_connect_is_refused_without_switching() {
    #[cfg(feature = "log")]
    let lines = Lines(Arc::default());
    #[cfg(feature = "log")]
    let _logging = log_to(&lines);
    for status in [StatusCode::OK, StatusCode::SWITCHING_PROTOCOLS] {
        let app = App::new(routes()).access_log(true).layer(tower::layer::layer_fn(move |_| {
            tower::service_fn(move |mut req: Request<Body>| async move {
                assert!(hyper::upgrade::on(&mut req).await.is_err());
                Ok::<_, std::convert::Infallible>(status.into_response())
            })
        }));
        let own = Served::start(app, true).await;
        let got = dateless(&own.closed(format!("CONNECT localhost:443 HTTP/1.0\r\n{HOST}\r\nthrough")).await);
        assert!(got.starts_with("HTTP/1.0 501 Not Implemented\r\n"), "{status}: {got}");
        assert!(got.contains("\r\ncache-control: private, no-store\r\n"), "{status}: {got}");
        let (head, rest) = got.split_once("\r\n\r\n").unwrap();
        assert!(head.lines().any(|line| line == "content-length: 0") && rest.is_empty(), "{status}: {got}");
        own.stop().await;
        #[cfg(feature = "log")]
        {
            let log = String::from_utf8(std::mem::take(&mut *lines.0.lock().unwrap())).unwrap();
            let events: Vec<_> = log.lines().filter(|line| line.contains("corten::access:")).collect();
            assert_eq!(events.len(), 1, "{status}: {log}");
            assert!(events[0].contains("path=\"\"") && events[0].contains("status=501 bytes=0"), "{status}: {log}");
        }
    }
}

#[tokio::test]
async fn http_1_0_upgrade_uses_the_native_answer_rules() {
    let table = Table::new()
        .route("/switch", get(|| async { StatusCode::SWITCHING_PROTOCOLS }))
        .route("/none", get(|| async { (StatusCode::NO_CONTENT, [(header::CONTENT_LENGTH, "5")]) }))
        .route("/empty", get(|| async {}));
    let own = Served::start(App::new(Routes::from(table)), true).await;
    let ask = |path| format!("GET {path} HTTP/1.0\r\n{HOST}connection: upgrade, keep-alive\r\nupgrade: echo\r\n\r\n");
    let got = dateless(&own.closed(ask("/switch") + last().as_str()).await);
    assert_eq!(got, "HTTP/1.0 500 Internal Server Error\r\ncontent-length: 0\r\ndate: -\r\n\r\n");
    let got = dateless(&own.closed(ask("/none") + &last()).await);
    let (head, rest) = got.split_once("\r\n\r\n").unwrap();
    assert!(head.starts_with("HTTP/1.0 204 No Content\r\n") && !head.contains("content-length:"), "{got}");
    assert_eq!(statuses(rest), [200], "{got}");
    own.stop().await;
}

/// `Connection: close` from the client, or from the handler, ends the connection after that
/// answer, which says so; a request sent behind it is not begun.
#[tokio::test]
async fn connection_close_ends_the_connection_after_its_answer() {
    for strict in [false, true] {
        let own = Served::start(App::new(routes()).strict_pipelining(strict), true).await;
        for closing in
            [format!("GET / HTTP/1.1\r\n{HOST}Connection: Close\r\n\r\n"), format!("GET /close HTTP/1.1\r\n{HOST}\r\n")]
        {
            for before in [0, 1] {
                let got = own.closed(format!("{}{closing}{GET}", GET.repeat(before))).await;
                assert_eq!(statuses(&got), vec![200; before + 1], "strict: {strict}: {got}");
                assert_eq!(got.matches("connection: close\r\n").count(), 1, "{got}");
            }
            if strict {
                for before in [0, 2] {
                    let (io, mut client) = PipelineIo::new(0, before).await;
                    let starts = std::sync::Mutex::new(Vec::new());
                    let writes = io.writes.clone();
                    let service = Does(|request: Request<Body>| {
                        mark_handler_start(&writes, &starts);
                        let mut response = Response::new(Body::from("hi"));
                        if request.uri().path() == "/close" {
                            response.headers_mut().insert(header::CONNECTION, "close".parse().unwrap());
                        }
                        response
                    });
                    let ending = AtomicBool::new(false);
                    client.write_all(format!("{}{closing}{GET}{GET}", GET.repeat(before)).as_bytes()).await.unwrap();
                    client.shutdown().await.unwrap();
                    let mut serving =
                        std::pin::pin!(crate::h1::serve(io, service, OwnHttp1 { ahead: 1, ..HTTP }, None, false, &ending));
                    let polled = poll_once(serving.as_mut()).await;
                    let got = several(&mut client, before + 1).await;
                    // The closing answer, framed by its head, is the last byte written.
                    let closing_answer = &got[got.rfind("HTTP/1.1 ").unwrap()..];
                    let mut fields = [httparse::EMPTY_HEADER; 32];
                    let mut head = httparse::Response::new(&mut fields);
                    let httparse::Status::Complete(at) = head.parse(closing_answer.as_bytes()).unwrap() else {
                        panic!("incomplete closing head: {got:?}")
                    };
                    let framing: Vec<_> = head
                        .headers
                        .iter()
                        .filter(|field| {
                            field.name.eq_ignore_ascii_case("content-length")
                                || field.name.eq_ignore_ascii_case("transfer-encoding")
                        })
                        .map(|field| (field.name.to_ascii_lowercase(), field.value))
                        .collect();
                    assert_eq!(framing, [("content-length".to_owned(), b"2".as_slice())], "{got:?}");
                    assert_eq!(&closing_answer[at..], "hi", "nothing follows the closing answer: {got:?}");
                    assert_eq!(statuses(&got), vec![200; before + 1], "{got}");
                    assert_eq!(got.matches("connection: close\r\n").count(), 1, "{got}");
                    assert_eq!(starts.lock().unwrap().len(), before + 1, "no handler started behind the closing answer");
                    assert_every_previous_answer_flushed(&starts.lock().unwrap(), &got);
                    assert!(polled.is_pending(), "the closing flush must wait");
                    {
                        let mut io = writes.lock().unwrap();
                        assert_eq!(io.flushed_bytes(), got.rfind("HTTP/1.1 ").unwrap(), "only earlier answers flushed");
                        io.resume();
                    }
                    let (handed, rest) = tokio::join!(serving, remaining_wire(&mut client));
                    assert!(handed.is_none(), "the connection ended natively");
                    assert!(rest.is_empty(), "nothing is written after the close: {rest}");
                    assert_eq!(starts.lock().unwrap().len(), before + 1, "no further handler started after the close");
                }
            }
        }
        // Without it an HTTP/1.1 connection is kept: both are answered, and it stays open.
        let (got, closed) = own.within(format!("{GET}{GET}"), Duration::from_millis(500)).await;
        assert_eq!((statuses(&got), closed), (vec![200, 200], false), "{got}");
        own.stop().await;
    }
}

/// A client speaking HTTP/2, and one that closes with half a head sent, get no answer: the
/// connection closes, as with hyper.
#[tokio::test]
async fn a_client_that_does_not_send_a_request_gets_no_answer() {
    for own in BOTH {
        let served = Served::start(App::new(routes()), own).await;
        let got = served.closed("PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n").await;
        assert_eq!(got, "", "own: {own}");
        let got = served.closed("\r\n\r\nPRI * HTTP/2.0\r\n\r\nSM\r\n\r\n").await;
        assert_eq!(got, "", "own: {own}, behind empty lines");
        let got = served.closed(format!("{}PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n", "\r\n".repeat(16))).await;
        assert_eq!(got, "", "own: {own}, behind as many empty lines as are taken");
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(b"GET / HTTP/1.1\r\nhost: loc").await.unwrap();
        client.shutdown().await.unwrap();
        let (got, closed) = read(&mut client, SOON).await;
        assert_eq!((got.as_str(), closed), ("", true), "own: {own}");
        served.stop().await;
    }
}

/// An HTTP/2 preface behind as many empty lines as Corten's connection takes (32 bytes) gets no
/// answer on either connection, sent at once or with the lines split over two reads; behind more,
/// Corten's answers the cap's `400` whatever follows the lines, counted across reads too, where
/// hyper's reads the lines on and closes without one.
#[tokio::test]
async fn an_http2_preface_behind_more_empty_lines_than_are_taken_gets_the_cap_s_400() {
    const PREFACE: &str = "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
    for own in BOTH {
        let served = Served::start(App::new(routes()), own).await;
        for (first, then, past_the_cap) in [
            ("\n".repeat(32), String::new(), false),
            ("\n".repeat(20), "\n".repeat(12), false),
            ("\r\n".repeat(10), "\r\n".repeat(6), false),
            ("\n".repeat(33), String::new(), true),
            ("\n".repeat(20), "\n".repeat(13), true),
            ("\r\n".repeat(10), "\r\n".repeat(7), true),
        ] {
            let mut client = TcpStream::connect(served.addr).await.unwrap();
            client.write_all(first.as_bytes()).await.unwrap();
            if !then.is_empty() {
                // Read by the connection before the rest is sent.
                client.flush().await.unwrap();
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            client.write_all(format!("{then}{PREFACE}").as_bytes()).await.unwrap();
            let (got, closed) = read(&mut client, SOON).await;
            let lines = (first.len(), then.len());
            assert!(closed, "own: {own}, {lines:?}: {got}");
            if own && past_the_cap {
                assert_eq!(statuses(&got), [400], "own, {lines:?}: {got}");
            } else {
                assert_eq!(got, "", "own: {own}, {lines:?}");
            }
        }
        served.stop().await;
    }
}

/// Requests sent in one write (pipelined) are each answered, whole and in the order they were
/// sent, with the bytes hyper's connection answers them with: short answers, a streamed one
/// between them, one whose handler waits, and a request for a page that is not there.
#[tokio::test]
async fn requests_sent_in_one_write_are_each_answered_in_order() {
    let get = |path: &str| format!("GET {path} HTTP/1.1\r\n{HOST}\r\n");
    let mut pipeline = String::new();
    for path in ["/", "/json", "/stream", "/slow", "/nowhere", "/none", "/", "/stream", "/json"] {
        pipeline.push_str(&get(path));
    }
    pipeline.push_str(&GET.repeat(40));
    pipeline.push_str(&last());
    let mut answers = Vec::new();
    for own in BOTH {
        let served = Served::start(App::new(routes()), own).await;
        let got = served.closed(&pipeline).await;
        let mut expected = vec![200, 200, 200, 200, 404, 204, 200, 200, 200];
        expected.extend([200; 41]);
        assert_eq!(statuses(&got), expected, "own: {own}");
        answers.push(dateless(&got));
        served.stop().await;
    }
    assert_eq!(answers[1], answers[0]);
}

/// A whole request is answered at once whatever is behind it: half of the next head, or a stray
/// line end. Nothing waits for the rest to arrive, and the rest is answered when it does.
#[tokio::test]
async fn a_whole_request_is_answered_before_what_is_behind_it_arrives() {
    for own in BOTH {
        let served = Served::start(App::new(routes()), own).await;
        for behind in ["GET /json HT", "\r\n", "\r\n\r\nGET /js"] {
            let mut client = TcpStream::connect(served.addr).await.unwrap();
            client.write_all(format!("{GET}{behind}").as_bytes()).await.unwrap();
            let first = one(&mut client).await;
            assert!(first.ends_with("hi"), "own: {own}, behind it {behind:?}: {first}");
            let rest = format!("GET /json HTTP/1.1\r\n{HOST}\r\n");
            let sent = behind.trim_start_matches(['\r', '\n']).len();
            client.write_all(&rest.as_bytes()[sent..]).await.unwrap();
            let second = one(&mut client).await;
            assert!(second.ends_with(r#"{"ok":true}"#), "own: {own}, behind it {behind:?}: {second}");
        }
        served.stop().await;
    }
}

fn held_stream(release: Arc<tokio::sync::Notify>, tail: Option<&'static [u8]>) -> Body {
    use futures_util::{stream, StreamExt};
    let early = stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(b"early"))]);
    let later = stream::once(async move {
        release.notified().await;
        tail.map(|bytes| Ok(Bytes::from_static(bytes)))
    });
    Body::from_stream(early.chain(later.filter_map(std::future::ready)))
}

#[tokio::test]
async fn http_1_0_short_sized_stream_does_not_answer_the_next_request() {
    for own in BOTH {
        let release = Arc::new(tokio::sync::Notify::new());
        let stream = {
            let release = release.clone();
            move || {
                let release = release.clone();
                async move { ([(header::CONTENT_LENGTH, "10")], held_stream(release, None)) }
            }
        };
        let table = Table::new().route("/stream", get(stream)).route("/empty", get(|| async {}));
        let served = Served::start(App::new(Routes::from(table)), own).await;
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(format!("GET /stream HTTP/1.0\r\nconnection: keep-alive\r\n\r\n{}", last()).as_bytes()).await.unwrap();
        let early = until(&mut client, "\r\n\r\nearly").await;
        assert!(early.starts_with("HTTP/1.0 200 OK\r\n") && early.contains("\r\ncontent-length: 10\r\n"), "{early}");
        release.notify_one();
        assert_eq!(read(&mut client, SOON).await, (String::new(), true), "own: {own}");
        served.stop().await;
    }
}

#[tokio::test]
async fn http_1_mixed_versions_keep_the_first_version_while_a_body_waits() {
    for own in BOTH {
        let release = Arc::new(tokio::sync::Notify::new());
        let stream = {
            let release = release.clone();
            move || {
                let release = release.clone();
                async move { ([(header::CONTENT_LENGTH, "10")], held_stream(release, Some(b"later"))) }
            }
        };
        let table = Table::new().route("/stream", get(stream)).route("/", get(|| async { "hi" }));
        let served = Served::start(App::new(Routes::from(table)), own).await;
        for (first, next) in [("HTTP/1.0", "HTTP/1.1"), ("HTTP/1.1", "HTTP/1.0")] {
            let mut client = TcpStream::connect(served.addr).await.unwrap();
            client.write_all(format!("GET /stream {first}\r\n{HOST}connection: keep-alive\r\n\r\n").as_bytes()).await.unwrap();
            let early = until(&mut client, "\r\n\r\nearly").await;
            assert!(early.starts_with(&format!("{first} 200 OK\r\n")), "{early}");
            client.write_all(format!("GET / {next}\r\n{HOST}connection: close\r\n\r\n").as_bytes()).await.unwrap();
            // The whole second head is sent while the first body is still waiting to end.
            assert_eq!(read(&mut client, Duration::from_millis(20)).await, (String::new(), false));
            release.notify_one();
            let (rest, closed) = read(&mut client, SOON).await;
            assert!(closed && rest.starts_with(&format!("later{next} 200 OK\r\n")) && rest.ends_with("hi"), "own: {own}: {rest}");
        }
        served.stop().await;
    }
}

/// A stream's first bytes reach the client when the stream gives them, with a request waiting
/// behind it; the answer to that request follows the stream's end.
#[tokio::test]
async fn a_streams_early_bytes_are_sent_when_written_with_a_request_behind_it() {
    for own in BOTH {
        let release = Arc::new(tokio::sync::Notify::new());
        let stream = {
            let release = release.clone();
            move || {
                let release = release.clone();
                async move {
                    let later = async move {
                        release.notified().await;
                        Ok::<_, std::io::Error>(Bytes::from_static(b"later"))
                    };
                    let early = futures_util::stream::iter([Ok(Bytes::from_static(b"early"))]);
                    Body::from_stream(futures_util::StreamExt::chain(early, futures_util::stream::once(later)))
                }
            }
        };
        let table = Table::new().route("/", get(|| async { "hi" })).route("/events", get(stream));
        let served = Served::start(App::new(Routes::from(table)), own).await;
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(format!("GET /events HTTP/1.1\r\n{HOST}\r\n{GET}").as_bytes()).await.unwrap();
        let early = until(&mut client, "5\r\nearly\r\n").await;
        assert_eq!(statuses(&early), [200], "own: {own}: {early}");
        release.notify_one();
        let rest = until(&mut client, "hi").await;
        assert!(rest.starts_with("5\r\nlater\r\n0\r\n\r\nHTTP/1.1 200 OK\r\n"), "own: {own}: {rest}");
        served.stop().await;
    }
}

/// A connection whose client keeps it busy does not keep the thread: with every request of a
/// long pipeline already in hand and each answered without waiting, it still lets other tasks
/// run after every sixteenth. Seen by a task on the same thread that each request wakes, and
/// that counts its turns: it is ahead of the connection's task in the queue whenever that task
/// stops, so the requests handled between two of its turns are those of one poll of the
/// connection, and are never more than sixteen.
#[tokio::test]
async fn a_connection_that_never_waits_lets_other_tasks_run() {
    const REQUESTS: usize = 200;
    let turns = Arc::new(AtomicUsize::new(0));
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let woken = Arc::new(tokio::sync::Notify::new());
    let handler = {
        let (turns, seen, woken) = (turns.clone(), seen.clone(), woken.clone());
        move || {
            seen.lock().unwrap().push(turns.load(SeqCst));
            woken.notify_one();
            async { "hi" }
        }
    };
    let own = Served::start(App::new(Routes::from(Table::new().route("/", get(handler)))), true).await;
    let other = {
        let turns = turns.clone();
        tokio::spawn(async move {
            loop {
                woken.notified().await;
                turns.fetch_add(1, SeqCst);
            }
        })
    };
    let mut requests = GET.repeat(REQUESTS - 1);
    requests.push_str(&format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n"));
    let got = own.closed(&requests).await;
    other.abort();
    assert_eq!(statuses(&got).len(), REQUESTS, "every request is answered");
    let seen = std::mem::take(&mut *seen.lock().unwrap());
    let longest = seen.chunk_by(|a, b| a == b).map(<[usize]>::len).max().unwrap();
    assert!(longest <= 16, "{longest} requests were handled before another task ran");
    own.stop().await;
}

/// Answers to requests nobody reads the answers of are not made without end: once what is
/// written and not sent reaches the connection's bound and the socket takes no more, no further
/// request of the pipeline is read or handled until the client reads. (Over a socket, which
/// takes megabytes first, on both connections. How many handlers the bound lets run beyond what
/// the IO takes: the test below.)
#[tokio::test]
async fn answers_to_a_pipeline_nobody_reads_are_not_made_without_bound() {
    const REQUESTS: usize = 20_000;
    static PAGE: [u8; 8 * 1024] = [b'p'; 8 * 1024];
    for own in BOTH {
        let handled = Arc::new(AtomicUsize::new(0));
        let handler = {
            let handled = handled.clone();
            move || {
                handled.fetch_add(1, SeqCst);
                async { &PAGE }
            }
        };
        let served = Served::start(App::new(Routes::from(Table::new().route("/", get(handler)))), own).await;
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        // 160 MiB of answers asked for, and none read.
        let sending = tokio::spawn(async move {
            let _ = client.write_all(GET.repeat(REQUESTS).as_bytes()).await;
            client
        });
        tokio::time::sleep(Duration::from_millis(700)).await;
        let handled = handled.load(SeqCst);
        assert!(handled < REQUESTS / 2, "own: {own}: {handled} requests handled with the client reading nothing");
        // The client closes, whether it had sent everything or not.
        sending.abort();
        drop(sending.await);
        served.stop().await;
    }
}

/// A client that sends a long pipeline and reads nothing is held to a batch of sixteen
/// answers, or a buffer's worth if that is reached first. A handler's wait, partial write,
/// or pending flush does not release the batch. A writable IO still takes a batch of small
/// answers in one write.
#[tokio::test(start_paused = true)]
async fn a_pipeline_is_bounded_by_answers_and_bytes() {
    use crate::h1::FLUSH_AT;
    use std::task::{Context, Poll};
    const REQUESTS: usize = 2_000;
    /// Gives a read all it has room for, waits at the end of what its client sent, and takes
    /// `takes` bytes of what is written and then no more.
    struct Stuck {
        sent: Vec<u8>,
        read: usize,
        takes: usize,
        flushes: bool,
        written: Arc<std::sync::Mutex<Vec<usize>>>,
    }
    impl tokio::io::AsyncRead for Stuck {
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _: &mut Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> Poll<std::io::Result<()>> {
            let this = self.get_mut();
            if this.read == this.sent.len() {
                return Poll::Pending;
            }
            let give = (this.sent.len() - this.read).min(buf.remaining());
            buf.put_slice(&this.sent[this.read..this.read + give]);
            this.read += give;
            Poll::Ready(Ok(()))
        }
    }
    impl tokio::io::AsyncWrite for Stuck {
        fn poll_write(self: std::pin::Pin<&mut Self>, _: &mut Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
            let this = self.get_mut();
            if this.takes == 0 {
                return Poll::Pending;
            }
            let wrote = this.takes.min(buf.len());
            this.takes -= wrote;
            this.written.lock().unwrap().push(wrote);
            Poll::Ready(Ok(wrote))
        }
        fn poll_flush(self: std::pin::Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            if self.flushes {
                Poll::Ready(Ok(()))
            } else {
                Poll::Pending
            }
        }
        fn poll_shutdown(self: std::pin::Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }
    /// Answers every request with a body of `long` bytes, at once or a millisecond later, and
    /// counts the requests.
    struct Slow {
        ran: Arc<AtomicUsize>,
        waits: bool,
        long: usize,
    }
    type Made = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Response, std::convert::Infallible>> + Send>>;
    impl tower_service::Service<Request<Body>> for Slow {
        type Response = ::http::Response<crate::watch::Answered>;
        type Error = std::convert::Infallible;
        type Future = crate::watch::Answer<Made>;

        fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, _: Request<Body>) -> Self::Future {
            self.ran.fetch_add(1, SeqCst);
            let (waits, long) = (self.waits, self.long);
            let inner: Made = Box::pin(async move {
                if waits {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
                Ok(Response::new(Body::from("h".repeat(long))))
            });
            crate::watch::Answer { inner, watch: None, connect: false }
        }
    }
    /// How many handlers ran and the size of each write, by the time nothing can wake the
    /// connection except the timeout.
    async fn count(requests: usize, takes: usize, flushes: bool, waits: bool, long: usize) -> (usize, Vec<usize>) {
        let ran = Arc::new(AtomicUsize::new(0));
        let written = Arc::new(std::sync::Mutex::new(Vec::new()));
        let io = Stuck { sent: GET.repeat(requests).into_bytes(), read: 0, takes, flushes, written: written.clone() };
        let ending = AtomicBool::new(false);
        let serving = crate::h1::serve(io, Slow { ran: ran.clone(), waits, long }, HTTP, None, false, &ending);
        assert!(tokio::time::timeout(Duration::from_secs(30), serving).await.is_err(), "the connection waits");
        let writes = std::mem::take(&mut *written.lock().unwrap());
        (ran.load(SeqCst), writes)
    }
    for (long, each) in [(0, 75), (2, 77), (600, 677), (1_200, 1_278)] {
        for waits in [false, true] {
            assert_eq!(count(1, usize::MAX, true, waits, long).await, (1, vec![each]), "body: {long}, waits: {waits}");
            for takes in [0, 64] {
                let (ran, writes) = count(REQUESTS, takes, true, waits, long).await;
                let name = format!("a body of {long} bytes, waits: {waits}, an IO that takes {takes} bytes");
                assert_eq!(writes.iter().sum::<usize>(), takes, "{name}");
                let bound = 16.min((FLUSH_AT + takes).div_ceil(each));
                assert_eq!(ran, bound, "{name}");
            }
        }
    }
    let (ran, writes) = count(REQUESTS, usize::MAX, false, true, 0).await;
    assert_eq!((ran, writes.iter().sum::<usize>()), (16, 16 * 75), "a flush that waits does not release the batch");
    assert_eq!(count(32, usize::MAX, true, false, 0).await, (32, vec![16 * 75; 2]), "one write per batch");
}

#[derive(Default)]
pub(super) struct PipelineWrites {
    writes: Vec<usize>,
    flush_calls: usize,
    flush_credit: usize,
    flushed_writes: usize,
    fail_flush: bool,
    write_budget: Option<usize>,
    blocked: Option<std::task::Waker>,
    block_write: bool,
    /// The next write waits once, and the writer takes bytes from then on.
    waits_once: bool,
    /// The next write fails once, and the writer takes bytes from then on.
    fails_once: bool,
    /// How many times a write was asked for, whether it took bytes or waited.
    write_calls: usize,
    write_waiting: bool,
    reset: bool,
    reset_on_progress: bool,
    read_error: Option<std::io::ErrorKind>,
    read_payload: Option<Arc<std::io::Error>>,
    dropped_before_offer: std::sync::Weak<std::io::Error>,
    shut: bool,
    shutdown_calls: usize,
    /// A shutdown never completes: over TLS, a `close_notify` its transport does not take.
    shutdown_waits: bool,
    drain_reads: usize,
    drained: usize,
}

/// A pipe whose writes are ready but whose flushes need the test's permission.
pub(super) struct PipelineIo {
    pipe: tokio::io::DuplexStream,
    writes: Arc<std::sync::Mutex<PipelineWrites>>,
}

impl PipelineIo {
    pub(super) fn wrap(pipe: tokio::io::DuplexStream, writes: Arc<std::sync::Mutex<PipelineWrites>>) -> Self {
        Self { pipe, writes }
    }

    async fn new(requests: usize, flush_credit: usize) -> (Self, tokio::io::DuplexStream) {
        let (io, mut client) = Self::with_capacity(8 * 1024, flush_credit);
        client.write_all(GET.repeat(requests).as_bytes()).await.unwrap();
        (io, client)
    }

    fn with_capacity(capacity: usize, flush_credit: usize) -> (Self, tokio::io::DuplexStream) {
        let (client, pipe) = tokio::io::duplex(capacity);
        let writes = Arc::new(std::sync::Mutex::new(PipelineWrites::with_flush_credit(flush_credit)));
        (Self::wrap(pipe, writes), client)
    }
}

impl AsyncRead for PipelineIo {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        {
            let mut writes = self.writes.lock().unwrap();
            if let Some(payload) = writes.read_payload.take() {
                return std::task::Poll::Ready(Err(std::io::Error::other(payload)));
            }
            if let Some(kind) = writes.read_error.or(writes.reset.then_some(std::io::ErrorKind::ConnectionReset)) {
                return std::task::Poll::Ready(Err(kind.into()));
            }
        }
        let before = buf.filled().len();
        let read = std::pin::Pin::new(&mut self.pipe).poll_read(cx, buf);
        let mut writes = self.writes.lock().unwrap();
        if writes.reset_on_progress && buf.filled().len() > before {
            writes.reset = true;
        }
        if writes.shut {
            writes.drain_reads += 1;
            writes.drained += buf.filled().len() - before;
        }
        read
    }
}

impl AsyncWrite for PipelineIo {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        let count = {
            let mut writes = self.writes.lock().unwrap();
            assert!(writes.dropped_before_offer.upgrade().is_none(), "the failed head read's error still lives at the offer");
            writes.write_calls += 1;
            if std::mem::take(&mut writes.fails_once) {
                return std::task::Poll::Ready(Err(std::io::ErrorKind::BrokenPipe.into()));
            }
            if writes.write_budget == Some(0) {
                writes.blocked = Some(cx.waker().clone());
            }
            if writes.block_write || std::mem::take(&mut writes.waits_once) || writes.write_budget == Some(0) {
                writes.write_waiting = true;
                return std::task::Poll::Pending;
            }
            buf.len().min(writes.write_budget.unwrap_or(usize::MAX))
        };
        let wrote = std::task::ready!(std::pin::Pin::new(&mut self.pipe).poll_write(cx, &buf[..count]))?;
        let mut writes = self.writes.lock().unwrap();
        if let Some(budget) = &mut writes.write_budget {
            *budget -= wrote;
        }
        writes.writes.push(wrote);
        std::task::Poll::Ready(Ok(wrote))
    }

    fn poll_flush(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        let mut writes = self.writes.lock().unwrap();
        writes.flush_calls += 1;
        if writes.fail_flush && !writes.writes.is_empty() {
            return std::task::Poll::Ready(Err(std::io::ErrorKind::BrokenPipe.into()));
        }
        if writes.flush_credit == 0 {
            writes.blocked = Some(cx.waker().clone());
            return std::task::Poll::Pending;
        }
        writes.flush_credit -= 1;
        writes.flushed_writes = writes.writes.len();
        std::task::Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: std::pin::Pin<&mut Self>, _: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        let mut writes = self.writes.lock().unwrap();
        writes.shut = true;
        writes.shutdown_calls += 1;
        if writes.shutdown_waits {
            return std::task::Poll::Pending;
        }
        std::task::Poll::Ready(Ok(()))
    }
}

impl PipelineWrites {
    pub(super) fn with_flush_credit(flush_credit: usize) -> Self {
        Self { flush_credit, ..Self::default() }
    }

    fn flushed_bytes(&self) -> usize {
        self.writes[..self.flushed_writes].iter().sum()
    }

    fn resume(&mut self) {
        self.write_budget = None;
        self.flush_credit = usize::MAX;
        self.blocked.take().expect("registered a wake").wake();
    }
}

fn piped_pipeline(
    app: App,
    writes: &Arc<std::sync::Mutex<PipelineWrites>>,
) -> (tokio::io::DuplexStream, tokio::sync::oneshot::Sender<()>, tokio::task::JoinHandle<std::io::Result<()>>) {
    let (client, pipe) = tokio::io::duplex(32 * 1024);
    let (connect, accept) = tokio::sync::mpsc::unbounded_channel();
    connect.send(pipe).unwrap();
    let writes = writes.clone();
    let wrap = move |pipe| std::future::ready(Ok::<_, std::convert::Infallible>((PipelineIo::wrap(pipe, writes.clone()), ())));
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(vec![super::h1_fuzz::Piped(accept)], wrap, app, async {
        let _ = stopped.await;
    }));
    (client, stop, server)
}

pub(super) fn mark_handler_start(writes: &std::sync::Mutex<PipelineWrites>, starts: &std::sync::Mutex<Vec<usize>>) {
    starts.lock().unwrap().push(writes.lock().unwrap().flushed_bytes());
}

pub(super) fn assert_every_previous_answer_flushed(starts: &[usize], wire: &str) {
    // The fixture bodies contain no status lines. Each next status line starts at the byte
    // count that includes every earlier head AND body, regardless of write sizes.
    let boundaries: Vec<_> = wire.match_indices("HTTP/1.1 ").map(|(at, _)| at).collect();
    assert_eq!(starts, boundaries, "bytes successfully flushed when each handler began");
}

async fn remaining_wire(client: &mut tokio::io::DuplexStream) -> String {
    let mut wire = String::new();
    tokio::time::timeout(SOON, client.read_to_string(&mut wire)).await.unwrap().unwrap();
    wire
}

#[tokio::test(start_paused = true)]
async fn pipelined_handlers_wait_for_each_flush_in_strict_mode() {
    #[derive(Debug, Clone, Copy)]
    enum Output {
        Ready,
        BlockedWrite,
        PartialWrite,
        FailedWrite,
        BlockedFlush,
        FailedFlush,
        LaterBlockedFlush,
        LaterFailedFlush,
    }
    use Output::*;
    const REQUESTS: usize = 17;
    for (own, strict) in [(false, false), (false, true), (true, false), (true, true)] {
        for output in
            [Ready, BlockedWrite, PartialWrite, FailedWrite, BlockedFlush, FailedFlush, LaterBlockedFlush, LaterFailedFlush]
        {
            let later = matches!(output, LaterBlockedFlush | LaterFailedFlush);
            if later && !(own && strict) {
                continue;
            }
            let writes = Arc::new(std::sync::Mutex::new(PipelineWrites {
                write_budget: match output {
                    BlockedWrite => Some(0),
                    PartialWrite => Some(7),
                    _ => None,
                },
                fails_once: matches!(output, FailedWrite),
                fail_flush: matches!(output, FailedFlush),
                flush_credit: match output {
                    BlockedFlush => 0,
                    LaterBlockedFlush | LaterFailedFlush => 1,
                    _ => usize::MAX,
                },
                ..PipelineWrites::default()
            }));
            let starts = Arc::new(std::sync::Mutex::new(Vec::new()));
            let answer = {
                let (writes, starts) = (writes.clone(), starts.clone());
                move || {
                    mark_handler_start(&writes, &starts);
                    async { "ok" }
                }
            };
            let app = App::new(Routes::from(Table::new().route("/", get(answer)))).test_connection(own).strict_pipelining(strict);
            let (mut client, stop, server) = piped_pipeline(app, &writes);
            let input = GET.repeat(REQUESTS - 1) + &format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n");
            client.write_all(input.as_bytes()).await.unwrap();
            // On the paused, single-thread runtime, the connection runs until it finishes or parks.
            tokio::time::sleep(Duration::from_millis(1)).await;
            let count = if own && !strict { 16 } else { 1 };
            let initial = starts.lock().unwrap().clone();
            assert_eq!(
                initial.iter().take_while(|&&bytes| bytes == 0).count(),
                count,
                "own: {own}, strict: {strict}, {output:?}"
            );
            {
                let mut io = writes.lock().unwrap();
                assert!(io.write_calls > 0, "own: {own}, {output:?}: reached the writer");
                match output {
                    Ready => assert!(io.flushed_writes > 0),
                    BlockedWrite | FailedWrite => assert!(io.writes.is_empty() && io.flush_calls == 0),
                    PartialWrite => assert_eq!((io.writes.as_slice(), io.flush_calls), (&[7][..], 0)),
                    BlockedFlush | FailedFlush => assert!(!io.writes.is_empty() && io.flush_calls > 0 && io.flushed_writes == 0),
                    LaterBlockedFlush | LaterFailedFlush => {
                        assert_eq!(initial, [0, io.flushed_bytes()], "the third handler waited for answer two's flush");
                        assert!(
                            io.flushed_bytes() > 0 && io.flushed_writes < io.writes.len(),
                            "answer two reached the transport"
                        );
                        io.fail_flush = matches!(output, LaterFailedFlush);
                    }
                }
                if matches!(output, BlockedWrite | PartialWrite | BlockedFlush) || later {
                    assert_eq!(initial.len(), if later { 2 } else { count }, "the next handler stays parked");
                    io.resume();
                }
            }
            if matches!(output, FailedWrite | FailedFlush | LaterFailedFlush) {
                let mut wire = String::new();
                tokio::time::timeout(SOON, client.read_to_string(&mut wire)).await.unwrap().unwrap();
                let starts = starts.lock().unwrap();
                assert_eq!(starts.len(), if later { 2 } else { count }, "a failed send never starts another handler");
                if later {
                    assert_eq!(statuses(&wire), [200, 200]);
                    assert_every_previous_answer_flushed(&starts, &wire);
                }
            } else {
                let wire = several(&mut client, REQUESTS).await;
                assert_eq!(statuses(&wire), vec![200; REQUESTS]);
                let starts = starts.lock().unwrap();
                assert_eq!(starts.len(), REQUESTS);
                assert_eq!(
                    starts.iter().take_while(|&&bytes| bytes == 0).count(),
                    count,
                    "resumed only after a successful flush"
                );
                if own && strict {
                    assert_every_previous_answer_flushed(&starts, &wire);
                }
            }
            drop(client);
            stop.send(()).unwrap();
            tokio::time::timeout(SOON, server).await.unwrap().unwrap().unwrap();
        }
    }
}

#[tokio::test(start_paused = true)]
async fn strict_pipelining_waits_for_a_pending_flush_after_an_upload_ends() {
    for own in BOTH {
        let writes = Arc::new(std::sync::Mutex::new(PipelineWrites { flush_credit: 1, ..PipelineWrites::default() }));
        let starts = Arc::new(std::sync::Mutex::new(Vec::new()));
        let (uploaded, upload_ended) = tokio::sync::oneshot::channel();
        let uploaded = Arc::new(std::sync::Mutex::new(Some(uploaded)));
        let answer = {
            let (writes, starts) = (writes.clone(), starts.clone());
            move || {
                mark_handler_start(&writes, &starts);
                async { "ok" }
            }
        };
        let upload = {
            let (writes, starts) = (writes.clone(), starts.clone());
            move |request: Request<Body>| {
                mark_handler_start(&writes, &starts);
                let uploaded = uploaded.lock().unwrap().take().unwrap();
                tokio::spawn(async move { uploaded.send(crate::body::to_bytes(request.into_body(), 1).await).unwrap() });
                async { "ok" }
            }
        };
        let table = Table::new().route("/", get(answer).post(upload));
        let app = App::new(Routes::from(table)).test_connection(own).strict_pipelining(true);
        let (mut client, stop, server) = piped_pipeline(app, &writes);
        client.write_all(format!("{GET}POST / HTTP/1.1\r\n{HOST}content-length: 1\r\n\r\n").as_bytes()).await.unwrap();
        let wire = several(&mut client, 2).await;
        assert_eq!(statuses(&wire), [200, 200], "both answers reached the transport with the upload unfinished");
        let first_end = wire.rfind("HTTP/1.1 ").unwrap();
        assert_eq!(*starts.lock().unwrap(), [0, first_end], "the first answer was flushed before the upload began");
        {
            let io = writes.lock().unwrap();
            assert_eq!(io.flushed_bytes(), first_end);
            assert!(io.blocked.is_some(), "answer two's flush is pending");
        }

        client.write_all(format!("x{GET}GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n").as_bytes()).await.unwrap();
        assert_eq!(tokio::time::timeout(SOON, upload_ended).await.unwrap().unwrap().unwrap(), "x");
        tokio::time::sleep(Duration::from_millis(1)).await;
        {
            let mut io = writes.lock().unwrap();
            assert_eq!(io.flushed_bytes(), first_end, "the same flush is still pending");
            let starts = starts.lock().unwrap();
            if own {
                assert_eq!(*starts, [0, first_end], "strict mode still waits after the upload ends");
            } else {
                assert_eq!(starts.get(2), Some(&first_end), "hyper can start the next handler on upload completion");
            }
            io.resume();
        }
        let mut rest = String::new();
        tokio::time::timeout(SOON, client.read_to_string(&mut rest)).await.unwrap().unwrap();
        assert_eq!(statuses(&rest), [200, 200]);
        if own {
            assert_every_previous_answer_flushed(&starts.lock().unwrap(), &(wire + &rest));
        }
        stop.send(()).unwrap();
        tokio::time::timeout(SOON, server).await.unwrap().unwrap().unwrap();
    }
}

async fn poll_once<F: std::future::Future>(mut future: std::pin::Pin<&mut F>) -> std::task::Poll<F::Output> {
    std::future::poll_fn(|cx| std::task::Poll::Ready(future.as_mut().poll(cx))).await
}

#[tokio::test(start_paused = true)]
async fn strict_pipelining_waits_for_the_final_flush_after_100_continue() {
    const CONTINUE: &str = "HTTP/1.1 100 Continue\r\n\r\n";
    let writes = Arc::new(std::sync::Mutex::new(PipelineWrites { flush_credit: 2, ..PipelineWrites::default() }));
    let starts = Arc::new(std::sync::Mutex::new(Vec::new()));
    let answer = {
        let (writes, starts) = (writes.clone(), starts.clone());
        move || {
            mark_handler_start(&writes, &starts);
            async { "ok" }
        }
    };
    let upload = {
        let (writes, starts) = (writes.clone(), starts.clone());
        move |request: Request<Body>| {
            mark_handler_start(&writes, &starts);
            async move {
                assert_eq!(crate::body::to_bytes(request.into_body(), 5).await.unwrap(), "hello");
                "hello"
            }
        }
    };
    let table = Table::new().route("/", get(answer).post(upload));
    let app = App::new(Routes::from(table)).strict_pipelining(true);
    let (mut client, stop, server) = piped_pipeline(app, &writes);
    client
        .write_all(format!("{GET}POST / HTTP/1.1\r\n{HOST}content-length: 5\r\nexpect: 100-continue\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let before_body = several(&mut client, 2).await;
    let first = before_body.strip_suffix(CONTINUE).expect("the client gets 100 Continue before sending the body");
    assert_eq!(statuses(first), [200]);
    assert_eq!(*starts.lock().unwrap(), [0, first.len()], "the upload began after the first final answer flushed");
    assert_eq!(writes.lock().unwrap().flushed_bytes(), before_body.len());

    client.write_all(format!("helloGET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n").as_bytes()).await.unwrap();
    let answer = several(&mut client, 1).await;
    assert_eq!(*starts.lock().unwrap(), [0, first.len()], "the next handler waited for the final flush, not the 100");
    assert_eq!(statuses(&answer), [200]);
    assert!(answer.ends_with("\r\n\r\nhello"), "{answer}");
    {
        let mut io = writes.lock().unwrap();
        assert_eq!(io.flushed_bytes(), before_body.len(), "only the first answer and the 100 have flushed");
        io.resume();
    }
    assert_eq!(statuses(&remaining_wire(&mut client).await), [200]);
    assert_eq!(*starts.lock().unwrap(), [0, first.len(), before_body.len() + answer.len()]);
    stop.send(()).unwrap();
    tokio::time::timeout(SOON, server).await.unwrap().unwrap().unwrap();
}

async fn assert_strict_order_around_body(
    body: Response,
    release: Option<tokio::sync::oneshot::Sender<()>>,
    framing: &str,
    expected: &str,
) {
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    let starts = std::sync::Mutex::new(Vec::new());
    let mut body = Some(body);
    let service = Does(|request: Request<Body>| {
        mark_handler_start(&writes, &starts);
        if request.uri().path() == "/body" {
            body.take().unwrap()
        } else {
            Response::new(Body::from("ok"))
        }
    });
    let ending = AtomicBool::new(false);
    // The large body already forces delivery. Small answers on both sides distinguish the
    // strict limit from batching, even if only the first answer respects the strict limit.
    client.write_all(format!("{GET}GET /body HTTP/1.1\r\n{HOST}\r\n{GET}{GET}").as_bytes()).await.unwrap();
    client.shutdown().await.unwrap();
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, OwnHttp1 { ahead: 1, ..HTTP }, None, false, &ending));
    if let Some(release) = release {
        assert!(poll_once(serving.as_mut()).await.is_pending());
        let begun = starts.lock().unwrap();
        assert_eq!(begun.len(), 2, "no handler starts while the stream waits");
        assert!(writes.lock().unwrap().flushed_bytes() > begun[1], "part of the streamed answer reached the transport");
        release.send(()).unwrap();
    }
    let (handed, wire) = tokio::join!(serving, remaining_wire(&mut client));
    assert!(handed.is_none());
    assert_eq!(statuses(&wire), [200; 4]);
    let body = wire.split("HTTP/1.1 ").nth(2).unwrap();
    let (head, data) = body.split_once("\r\n\r\n").unwrap();
    assert!(head.lines().any(|line| line == framing), "{head}");
    assert!(data == expected, "body bytes: got {}, expected {}", data.len(), expected.len());
    assert_every_previous_answer_flushed(&starts.lock().unwrap(), &wire);
}

#[tokio::test(start_paused = true)]
async fn strict_pipelining_orders_handlers_around_a_streamed_answer() {
    let (release, wait) = tokio::sync::oneshot::channel();
    let early = futures_util::stream::iter([Ok(Bytes::from_static(b"early"))]);
    let later = futures_util::stream::once(async {
        wait.await.unwrap();
        Ok::<_, std::io::Error>(Bytes::from_static(b"later"))
    });
    let mut response = Response::new(Body::from_stream(futures_util::StreamExt::chain(early, later)));
    response.headers_mut().insert(header::CONTENT_LENGTH, "10".parse().unwrap());
    assert_strict_order_around_body(response, Some(release), "content-length: 10", "earlylater").await;
}

#[tokio::test(start_paused = true)]
async fn strict_pipelining_orders_handlers_around_a_chunked_answer() {
    let pieces = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(b"ok"))]);
    let response = Response::new(Body::from_stream(pieces));
    assert_strict_order_around_body(response, None, "transfer-encoding: chunked", "2\r\nok\r\n0\r\n\r\n").await;
}

#[tokio::test(start_paused = true)]
async fn strict_pipelining_orders_handlers_around_a_large_answer() {
    let response = Response::new(Body::from(Bytes::from_static(&X)));
    assert_strict_order_around_body(response, None, "content-length: 20480", std::str::from_utf8(&X).unwrap()).await;
}

#[tokio::test(start_paused = true)]
async fn strict_pipelining_stops_on_reset_while_a_later_flush_waits() {
    use std::{
        cell::Cell,
        task::{Context, Poll},
    };
    use tower_service::Service;

    struct WatchReady<'a, S>(S, &'a Cell<usize>);
    impl<S: Service<Request<Body>>> Service<Request<Body>> for WatchReady<'_, S> {
        type Response = S::Response;
        type Error = S::Error;
        type Future = S::Future;

        fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
            self.1.set(self.1.get() + 1);
            self.0.poll_ready(cx)
        }

        fn call(&mut self, request: Request<Body>) -> Self::Future {
            self.0.call(request)
        }
    }

    let (io, mut client) = PipelineIo::new(2, 1).await;
    let writes = io.writes.clone();
    let starts = std::sync::Mutex::new(Vec::new());
    let ready = Cell::new(0);
    let service = WatchReady(
        Does(|_: Request<Body>| {
            mark_handler_start(&writes, &starts);
            Response::new(Body::from("ok"))
        }),
        &ready,
    );
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, OwnHttp1 { ahead: 1, ..HTTP }, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert_eq!(ready.get(), 2, "reached the strict flush wait, not the wait for the next head");
    let wire = several(&mut client, 2).await;
    assert_eq!(statuses(&wire), [200; 2]);
    assert_every_previous_answer_flushed(&starts.lock().unwrap(), &wire);
    let first_end = wire.rfind("HTTP/1.1 ").unwrap();
    {
        let mut io = writes.lock().unwrap();
        assert_eq!(io.flushed_bytes(), first_end, "answer two reached the transport but has not flushed");
        assert!(io.blocked.is_some(), "answer two's flush is pending");
        io.reset = true;
    }
    assert!(matches!(poll_once(serving.as_mut()).await, Poll::Ready(None)));
    assert_eq!(*starts.lock().unwrap(), [0, first_end], "the reset ended the connection from the flush wait");
    assert_eq!(writes.lock().unwrap().flushed_bytes(), first_end);
    assert_eq!(remaining_wire(&mut client).await, "");
}

#[tokio::test]
async fn a_reset_is_seen_before_resuming_a_handler_or_body() {
    use std::task::Poll;
    for streaming in [false, true] {
        let (io, _client) = PipelineIo::new(1, usize::MAX).await;
        let writes = io.writes.clone();
        let ending = AtomicBool::new(false);
        let polls = Arc::new(AtomicUsize::new(0));
        let service = tower::service_fn(|_: Request<Body>| {
            let polls = polls.clone();
            let inner = Box::pin(async move {
                let piece = move |_: &mut std::task::Context<'_>| match polls.fetch_add(1, SeqCst) {
                    0 => Poll::Pending,
                    1 => Poll::Ready(Some(Ok::<_, std::io::Error>(Bytes::from_static(b"resumed")))),
                    _ => Poll::Ready(None),
                };
                let body = if streaming {
                    Body::from_stream(futures_util::stream::poll_fn(piece))
                } else {
                    Body::from(std::future::poll_fn(piece).await.unwrap().unwrap())
                };
                Ok::<_, std::convert::Infallible>(Response::new(body))
            });
            crate::watch::Answer { inner, watch: None, connect: false }
        });
        let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, Some(Duration::from_secs(30)), false, &ending));
        assert!(poll_once(serving.as_mut()).await.is_pending());
        assert_eq!(polls.load(SeqCst), 1, "application work has started and waited");
        writes.lock().unwrap().reset = true;
        assert!(matches!(poll_once(serving.as_mut()).await, Poll::Ready(None)), "streaming: {streaming}");
        assert_eq!(polls.load(SeqCst), 1, "streaming: {streaming}: reset wins over ready work");
    }
}

#[tokio::test(start_paused = true)]
async fn a_waiting_handler_checks_for_eof_after_dropping_its_buffered_body() {
    use std::task::Poll;
    for framing in
        ["transfer-encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n", "content-length: 5\r\nexpect: 100-continue\r\n\r\nhello"]
    {
        for reset in [false, true] {
            let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
            let writes = io.writes.clone();
            client.write_all(format!("POST / HTTP/1.1\r\n{HOST}{framing}").as_bytes()).await.unwrap();
            if !reset {
                client.shutdown().await.unwrap();
            }
            let service = tower::service_fn(|request: Request<Body>| {
                drop(request);
                writes.lock().unwrap().reset = reset;
                let inner = std::future::pending::<Result<Response, std::convert::Infallible>>();
                crate::watch::Answer { inner, watch: None, connect: false }
            });
            let ending = AtomicBool::new(false);
            let quiet = Duration::from_millis(100);
            let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, Some(quiet), false, &ending));
            let first = poll_once(serving.as_mut()).await;
            if reset {
                assert!(matches!(first, Poll::Ready(None)), "a reset behind the dropped body cancels at once");
            } else {
                assert!(first.is_pending(), "a clean EOF does not end the handler at once");
                tokio::time::advance(quiet + Duration::from_millis(1)).await;
                assert!(matches!(poll_once(serving.as_mut()).await, Poll::Ready(None)), "the wait began with the first poll");
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_quiet_answer_checks_for_fin_or_reset_behind_discarded_bytes() {
    use std::task::Poll;
    for reset in [false, true] {
        let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
        let writes = io.writes.clone();
        client.write_all(format!("POST / HTTP/1.1\r\n{HOST}transfer-encoding: chunked\r\n\r\n").as_bytes()).await.unwrap();
        let service =
            Does(|_| Response::new(Body::from_stream(futures_util::stream::pending::<Result<Bytes, std::io::Error>>())));
        let ending = AtomicBool::new(false);
        let quiet = Duration::from_millis(100);
        let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, Some(quiet), false, &ending));
        assert!(poll_once(serving.as_mut()).await.is_pending());
        assert!(!writes.lock().unwrap().writes.is_empty(), "the answer started after abandoning the upload");
        client.write_all(b"5\r\nhello\r\n0\r\n\r\n").await.unwrap();
        if reset {
            writes.lock().unwrap().reset_on_progress = true;
            assert!(matches!(poll_once(serving.as_mut()).await, Poll::Ready(None)), "discarded input cannot hide a read error");
        } else {
            client.shutdown().await.unwrap();
            assert!(poll_once(serving.as_mut()).await.is_pending());
            tokio::time::advance(quiet + Duration::from_millis(1)).await;
            assert!(
                matches!(poll_once(serving.as_mut()).await, Poll::Ready(None)),
                "the same poll must find EOF and start the timer"
            );
        }
    }
}

#[tokio::test]
async fn an_upload_reset_reaches_the_body_reader_but_its_answer_is_not_started() {
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    client.write_all(format!("POST / HTTP/1.1\r\n{HOST}content-length: 4\r\n\r\nx").as_bytes()).await.unwrap();
    let observed = std::cell::Cell::new(false);
    let polled = Arc::new(AtomicBool::new(false));
    let service = tower::service_fn(|request: Request<Body>| {
        let observed = &observed;
        let polled = polled.clone();
        let inner = Box::pin(async move {
            observed.set(crate::body::to_bytes(request.into_body(), 4).await.is_err());
            Ok::<_, std::convert::Infallible>(Response::new(Body::from_stream(futures_util::stream::poll_fn(move |_| {
                polled.store(true, SeqCst);
                std::task::Poll::<Option<Result<Bytes, std::io::Error>>>::Pending
            }))))
        });
        crate::watch::Answer { inner, watch: None, connect: false }
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert!(!observed.get());
    {
        let mut writes = writes.lock().unwrap();
        writes.reset = true;
        writes.block_write = true;
    }
    let done = poll_once(serving.as_mut()).await;
    assert!(observed.get(), "the application observed the upload read error");
    assert!(matches!(done, std::task::Poll::Ready(None)), "the connection must not wait to send an answer");
    assert!(!polled.load(SeqCst), "the application could not start a reply on a failed connection");
    assert!(!writes.lock().unwrap().write_waiting);
}

/// A task that outlived its handler reads the upload behind a whole answer; when that read
/// fails, the task is given the error and the connection ends, without waiting on a flush that
/// cannot finish.
#[tokio::test]
async fn an_upload_reset_behind_a_made_answer_reaches_its_reader_and_ends_the_connection() {
    let (io, mut client) = PipelineIo::new(0, 0).await;
    let writes = io.writes.clone();
    client.write_all(format!("POST / HTTP/1.1\r\n{HOST}content-length: 4\r\n\r\nx").as_bytes()).await.unwrap();
    let (read, result) = tokio::sync::oneshot::channel();
    let read = std::sync::Mutex::new(Some(read));
    let service = Does(|request: Request<Body>| {
        let read = read.lock().unwrap().take().unwrap();
        tokio::spawn(async move { read.send(crate::body::to_bytes(request.into_body(), 4).await.is_err()).unwrap() });
        Response::new(Body::from("made"))
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    // The reader takes what came and asks for more.
    tokio::task::yield_now().await;
    assert!(poll_once(serving.as_mut()).await.is_pending(), "the flush of the made answer waits");
    writes.lock().unwrap().reset = true;
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)), "the failed read ends the connection");
    assert!(tokio::time::timeout(SOON, result).await.unwrap().unwrap(), "the reader was given the error");
}

#[tokio::test]
async fn a_partial_next_head_with_a_read_error_does_not_hold_a_blocked_writer() {
    let (io, mut client) = PipelineIo::new(1, usize::MAX).await;
    let writes = io.writes.clone();
    writes.lock().unwrap().block_write = true;
    client.write_all(b"GET /next HTTP/1.1\r\n").await.unwrap();
    let ending = AtomicBool::new(false);
    let mut serving =
        std::pin::pin!(crate::h1::serve(io, Does(|_| Response::new(Body::from("first"))), HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert!(writes.lock().unwrap().write_waiting);
    writes.lock().unwrap().read_error = Some(std::io::ErrorKind::ConnectionReset);
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)));
}

/// A read error behind part of the next head, where the send before it waited: the answers
/// made are offered to the writer once (`docs/design/078-own-http1.md#own-http1-half-close`). A writer that
/// answers that offer `Pending`, and would take the bytes if it were asked again in the same
/// poll, is not asked again. Before, the read for the head asked the writer once, and the
/// delivery behind it asked again and took the answer.
#[tokio::test]
async fn a_read_error_behind_part_of_a_head_offers_the_answers_once() {
    let (io, mut client) = PipelineIo::new(1, usize::MAX).await;
    let writes = io.writes.clone();
    writes.lock().unwrap().block_write = true;
    client.write_all(b"GET /next HTTP/1.1\r\n").await.unwrap();
    let ending = AtomicBool::new(false);
    let mut serving =
        std::pin::pin!(crate::h1::serve(io, Does(|_| Response::new(Body::from("first"))), HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    {
        let mut writes = writes.lock().unwrap();
        assert!(writes.write_waiting, "the first answer waits to go");
        writes.block_write = false;
        writes.waits_once = true;
        writes.write_calls = 0;
        let payload = Arc::new(std::io::Error::from(std::io::ErrorKind::ConnectionReset));
        writes.dropped_before_offer = Arc::downgrade(&payload);
        writes.read_payload = Some(payload);
    }
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)));
    let writes = writes.lock().unwrap();
    assert_eq!(writes.write_calls, 1, "the writer is asked once after the read error");
    assert!(writes.writes.is_empty(), "an offer the writer did not take is not made again");
}

/// The same read error, where the writer takes the bytes when the offer is made: the waiting
/// answer goes out whole in that poll, and the shutdown is tried once without being waited for.
#[tokio::test]
async fn a_read_error_behind_part_of_a_head_delivers_a_taken_offer_and_tries_the_shutdown_once() {
    let (io, mut client) = PipelineIo::new(1, usize::MAX).await;
    let writes = io.writes.clone();
    writes.lock().unwrap().block_write = true;
    client.write_all(b"GET /next HTTP/1.1\r\n").await.unwrap();
    let ending = AtomicBool::new(false);
    let mut serving =
        std::pin::pin!(crate::h1::serve(io, Does(|_| Response::new(Body::from("first"))), HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    {
        let mut writes = writes.lock().unwrap();
        assert!(writes.write_waiting, "the first answer waits to go");
        writes.block_write = false;
        writes.shutdown_waits = true;
        writes.read_error = Some(std::io::ErrorKind::ConnectionReset);
    }
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)), "nothing is waited for");
    {
        let writes = writes.lock().unwrap();
        assert!(!writes.writes.is_empty(), "the offer was taken");
        assert_eq!(writes.shutdown_calls, 1, "the shutdown is tried once");
    }
    let mut sent = Vec::new();
    tokio::time::timeout(SOON, client.read_to_end(&mut sent)).await.unwrap().unwrap();
    let sent = String::from_utf8(sent).unwrap();
    assert!(sent.starts_with("HTTP/1.1 200 OK\r\n") && sent.ends_with("\r\n\r\nfirst"), "the whole answer went: {sent:?}");
}

/// A send that fails while the connection waits for the next head, before the read or, where the
/// send before it waited (`stalled`), behind it, is not a failed read: as on `main`, the
/// connection delivers what is written and closes, and the close waits for its shutdown. The
/// delivery asks the writer again, so it is a transport that fails once and then takes the bytes
/// that shows the difference: taken for a failed read, the failure would end the connection with
/// one offer and one try at the shutdown, and no wait (`docs/design/078-own-http1.md#own-http1-half-close`). A
/// writer that keeps failing ends the connection the same way on both paths.
#[tokio::test]
async fn a_send_that_fails_while_a_head_is_read_ends_the_connection_by_its_delivery_and_close() {
    for stalled in [false, true] {
        let (io, _client) = PipelineIo::new(1, usize::MAX).await;
        let writes = io.writes.clone();
        writes.lock().unwrap().block_write = stalled;
        let ending = AtomicBool::new(false);
        let mut serving =
            std::pin::pin!(crate::h1::serve(io, Does(|_| Response::new(Body::from("made"))), HTTP, None, false, &ending));
        if stalled {
            assert!(poll_once(serving.as_mut()).await.is_pending());
            assert!(writes.lock().unwrap().write_waiting, "the answer waits to go");
        }
        {
            let mut writes = writes.lock().unwrap();
            writes.block_write = false;
            writes.fails_once = true;
            writes.shutdown_waits = true;
        }
        assert!(poll_once(serving.as_mut()).await.is_pending(), "stalled: {stalled}: the close waits for its shutdown");
        let writes = writes.lock().unwrap();
        assert!(!writes.fails_once, "stalled: {stalled}: the send failed");
        assert!(!writes.writes.is_empty(), "stalled: {stalled}: the answer was delivered");
        assert!(writes.shut, "stalled: {stalled}: the write side is being shut");
    }
}

#[tokio::test]
async fn an_unexpected_read_eof_before_a_handler_keeps_already_made_answers() {
    let (io, mut client) = PipelineIo::new(3, usize::MAX).await;
    let writes = io.writes.clone();
    let called = std::cell::Cell::new(0);
    let service = Does(|_| {
        let request = called.get() + 1;
        called.set(request);
        if request == 3 {
            writes.lock().unwrap().read_error = Some(std::io::ErrorKind::UnexpectedEof);
        }
        Response::new(Body::from(request.to_string()))
    });
    let ending = AtomicBool::new(false);
    assert!(crate::h1::serve(io, service, HTTP, None, false, &ending).await.is_none());
    let mut got = String::new();
    client.read_to_string(&mut got).await.unwrap();
    assert_eq!(statuses(&got), [200, 200], "{got}");
    assert!(got.contains("\r\n\r\n1HTTP/1.1 200 OK\r\n") && got.ends_with("\r\n\r\n2"), "{got}");
}

#[tokio::test]
async fn a_reset_releases_a_blocked_write_without_waiting_for_the_send_timeout() {
    use std::task::Poll;
    let (io, _client) = PipelineIo::new(1, usize::MAX).await;
    let writes = io.writes.clone();
    writes.lock().unwrap().block_write = true;
    let ending = AtomicBool::new(false);
    let service = Does(|_| Response::new(Body::from(Bytes::from_static(&[b'x'; 64 * 1024]))));
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, Some(Duration::from_secs(30)), false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    {
        let mut io = writes.lock().unwrap();
        assert!(io.write_waiting, "the transport write is blocked before the reset");
        io.reset = true;
    }
    assert!(matches!(poll_once(serving.as_mut()).await, Poll::Ready(None)), "the reset ends the connection in this poll");
    assert!(writes.lock().unwrap().writes.is_empty());
}

#[tokio::test(start_paused = true)]
async fn closing_drains_unread_input_after_shutdown_without_waiting_indefinitely() {
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    let ending = AtomicBool::new(false);
    let request = format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n{}", GET.repeat(180));
    assert!((crate::h1::FIRST + 1..=8 * 1024).contains(&request.len()));
    client.write_all(request.as_bytes()).await.unwrap();
    let calls = std::cell::Cell::new(0);
    let service = Does(|_| {
        calls.set(calls.get() + 1);
        Response::new(Body::from("closing"))
    });
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending(), "the client has not closed its sending side");
    {
        let io = writes.lock().unwrap();
        assert!(io.shut, "the write side was shut before draining");
        assert_eq!(io.drained, request.len() - crate::h1::FIRST);
    }
    assert_eq!(calls.get(), 1, "draining does not dispatch another request");
    tokio::time::advance(Duration::from_millis(51)).await;
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)), "an open peer cannot hold the drain");
    let mut got = String::new();
    client.read_to_string(&mut got).await.unwrap();
    assert_eq!(statuses(&got), [200], "{got}");
    assert!(got.ends_with("closing"), "{got}");
}

#[tokio::test(start_paused = true)]
async fn a_closing_drain_stops_at_its_byte_allowance_in_the_same_poll() {
    const ALLOWANCE: usize = 24_576;
    let request = format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n");
    // Leave more than the allowance outside the inbox and keep the client's write side open.
    let tail = vec![b'x'; ALLOWANCE + crate::h1::FIRST + 1];
    let (io, mut client) = PipelineIo::with_capacity(request.len() + tail.len(), usize::MAX);
    let writes = io.writes.clone();
    client.write_all(request.as_bytes()).await.unwrap();
    client.write_all(&tail).await.unwrap();
    let ending = AtomicBool::new(false);
    let service = Does(|_| Response::new(Body::from("closing")));
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    let now = tokio::time::Instant::now();
    let closed = poll_once(serving.as_mut()).await;
    {
        let io = writes.lock().unwrap();
        assert!(io.shut, "the write side was shut before draining");
        assert_eq!(io.drained, ALLOWANCE, "one probe byte plus the remaining discard allowance");
    }
    assert!(matches!(closed, std::task::Poll::Ready(None)), "the byte limit ends the drain in this poll");
    assert_eq!(tokio::time::Instant::now(), now);
}

#[tokio::test(start_paused = true)]
async fn a_closing_drain_ends_at_once_on_a_read_error() {
    use std::task::Poll;
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    let request = format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n{}", GET.repeat(180));
    client.write_all(request.as_bytes()).await.unwrap();
    let ending = AtomicBool::new(false);
    let service = Does(|_| Response::new(Body::from("closing")));
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    let now = tokio::time::Instant::now();
    assert!(poll_once(serving.as_mut()).await.is_pending(), "the drain waits for the client");
    {
        let mut io = writes.lock().unwrap();
        assert!(io.drained > 1, "the drain read past the probe");
        io.read_error = Some(std::io::ErrorKind::ConnectionReset);
    }
    assert!(matches!(poll_once(serving.as_mut()).await, Poll::Ready(None)), "the read error ends the drain in this poll");
    assert_eq!(tokio::time::Instant::now(), now);
}

#[tokio::test(start_paused = true)]
async fn a_detached_body_reader_is_closed_as_the_closing_drain_begins() {
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    let request = format!("POST / HTTP/1.1\r\n{HOST}content-length: 4096\r\n\r\n");
    client.write_all(request.as_bytes()).await.unwrap();
    client.write_all(&[b'x'; crate::h1::FIRST + 1]).await.unwrap();
    let held = std::cell::RefCell::new(None);
    let service = Does(|request: Request<Body>| {
        held.replace(Some(request.into_body()));
        let mut answer = Response::new(Body::from("closing"));
        answer.headers_mut().insert(header::CONTENT_LENGTH, ::http::HeaderValue::from_static("1"));
        answer
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending(), "the drain waits for the client");
    {
        let io = writes.lock().unwrap();
        assert!(io.drained > 1, "the drain read past the probe");
        assert!(io.writes.is_empty(), "the unsendable answer did not reach the transport");
    }
    let mut reader = std::pin::pin!(read_through(held.take().unwrap()));
    assert_eq!(
        poll_once(reader.as_mut()).await,
        std::task::Poll::Ready(Some(crate::h1::body::Broken::Closed.to_string())),
        "the detached reader gets the closed-body error while the drain is still waiting"
    );
}

/// The closing drain needs only the IO and its timer: the connection gives back its buffer of
/// answers to the thread's spare as the drain begins, not when the drain ends.
#[tokio::test(start_paused = true)]
async fn a_closing_drain_gives_back_the_connections_buffers_as_it_begins() {
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    let request = format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n{}", GET.repeat(180));
    client.write_all(request.as_bytes()).await.unwrap();
    let service = Does(|_| Response::new(Body::from("closing")));
    let ending = AtomicBool::new(false);
    drop(crate::h1::SPARE_OUT.take());
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending(), "the drain waits for the client");
    assert!(writes.lock().unwrap().drained > 0, "the drain has begun");
    let spare = crate::h1::SPARE_OUT.take();
    assert_eq!(spare.capacity(), crate::h1::OUT_FIRST, "the buffer of answers was given back");
    tokio::time::advance(Duration::from_millis(51)).await;
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)), "the drain's time ran out");
    let mut got = String::new();
    client.read_to_string(&mut got).await.unwrap();
    assert_eq!(statuses(&got), [200], "{got}");
}

#[tokio::test(start_paused = true)]
async fn a_closing_connection_waits_only_when_input_has_arrived() {
    use std::task::Poll;
    for pipeline in [false, true] {
        let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
        let writes = io.writes.clone();
        let request = format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n");
        client.write_all(request.as_bytes()).await.unwrap();
        let (answer, released) = tokio::sync::oneshot::channel();
        let released = std::cell::RefCell::new(Some(released));
        let service = tower::service_fn(|_: Request<Body>| {
            let released = released.take().unwrap();
            let inner = Box::pin(async move {
                released.await.unwrap();
                Ok::<_, std::convert::Infallible>(Response::new(Body::from("closing")))
            });
            crate::watch::Answer { inner, watch: None, connect: false }
        });
        let ending = AtomicBool::new(false);
        let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
        assert!(poll_once(serving.as_mut()).await.is_pending());
        if pipeline {
            // Arrives after the first request was parsed, and fits in the read-ahead buffer.
            // The first read after shutdown sees no bytes, but the inbox is evidence to wait.
            client.write_all(GET.as_bytes()).await.unwrap();
        }
        answer.send(()).unwrap();
        let closing = poll_once(serving.as_mut()).await;
        {
            let writes = writes.lock().unwrap();
            assert!(writes.shut);
            assert_eq!(writes.drained, 0);
            assert_eq!(writes.drain_reads, if pipeline { 2 } else { 1 });
        }
        if pipeline {
            assert!(closing.is_pending());
            client.shutdown().await.unwrap();
            assert!(matches!(poll_once(serving.as_mut()).await, Poll::Ready(None)));
        } else {
            assert!(matches!(closing, Poll::Ready(None)), "a read that found nothing did not start a timer");
        }
        let mut wire = String::new();
        client.read_to_string(&mut wire).await.unwrap();
        assert_eq!(statuses(&wire), [200]);
        assert!(wire.ends_with("closing"));
    }
}

/// On a runtime with no clock a close with input unread behind its answer has no drain: it shuts
/// its write side, makes its one read, which finds a byte, and ends in the same poll, without
/// making the drain's timer, which would panic there.
#[test]
fn a_close_with_unread_input_does_not_drain_where_the_runtime_has_no_clock() {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_io().build().unwrap();
    runtime.block_on(async {
        let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
        let writes = io.writes.clone();
        let request = format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n{}", GET.repeat(180));
        assert!((crate::h1::FIRST + 1..=8 * 1024).contains(&request.len()));
        client.write_all(request.as_bytes()).await.unwrap();
        let service = Does(|_| Response::new(Body::from("closing")));
        let ending = AtomicBool::new(false);
        let mut serving = std::pin::pin!(crate::h1::serve(io, service, OwnHttp1 { clock: false, ..HTTP }, None, false, &ending));
        assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)), "nothing holds the close");
        {
            let io = writes.lock().unwrap();
            assert!(io.shut, "the write side was shut");
            assert_eq!((io.drain_reads, io.drained), (1, 1), "the one read that looks, and no drain");
        }
        let mut got = String::new();
        client.read_to_string(&mut got).await.unwrap();
        assert_eq!(statuses(&got), [200], "{got}");
        assert!(got.ends_with("closing"), "{got}");
    });
}

#[tokio::test]
async fn a_pipeline_resumes_only_after_the_blocked_flush_completes() {
    use crate::h1::PARSED;
    let (io, _client) = PipelineIo::new(40, 0).await;
    let writes = io.writes.clone();
    let ending = AtomicBool::new(false);
    let ran = std::cell::Cell::new(0);
    let service = tower::service_fn(|_: Request<Body>| {
        let called = ran.get() + 1;
        ran.set(called);
        let inner = Box::pin(async move {
            // Break the fairness streak in both batches so only the count can stop parsing.
            if called % 16 == 0 {
                tokio::task::yield_now().await;
            }
            Ok::<_, std::convert::Infallible>(Response::new(Body::empty()))
        });
        crate::watch::Answer { inner, watch: None, connect: false }
    });
    PARSED.set(0);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    // First poll waits in the handler; the second finishes it and waits at the cap.
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert_eq!((PARSED.get(), ran.get()), (16, 16), "no next head or handler before the first flush");
    let wake = {
        let mut writes = writes.lock().unwrap();
        assert_eq!(writes.writes.iter().sum::<usize>(), 16 * 75, "the first batch reached the transport");
        writes.flush_credit = 1;
        writes.blocked.take().expect("the flush registered a wake")
    };
    wake.wake();
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert_eq!((PARSED.get(), ran.get()), (32, 32), "the same connection stops at the second flush");
    let writes = writes.lock().unwrap();
    assert_eq!(writes.writes.iter().sum::<usize>(), 32 * 75, "both batches reached the transport");
    assert_eq!(writes.flush_credit, 0, "only the first batch may flush");
    assert!(writes.blocked.is_some(), "the second batch is still waiting to flush");
}

/// The sixteenth answer goes out while its request's body is still held. Only a completed
/// flush clears its charge: an early flush leaves room for sixteen more answers, and a flush
/// still pending when the body ends leaves no room even to parse the next head.
#[tokio::test]
async fn a_flush_while_the_sixteenth_requests_body_waits_controls_the_next_batch() {
    use crate::h1::PARSED;
    for flush_before_body_ends in [true, false] {
        let (io, mut client) = PipelineIo::new(15, 0).await;
        client.write_all(b"POST / HTTP/1.1\r\nhost: localhost\r\ncontent-length: 1\r\n\r\n").await.unwrap();
        let writes = io.writes.clone();
        let allow_flush = || {
            let wake = {
                let mut writes = writes.lock().unwrap();
                writes.flush_credit = 1;
                writes.blocked.take().expect("the flush registered a wake")
            };
            wake.wake();
        };
        let written = || writes.lock().unwrap().writes.iter().sum::<usize>();
        let ending = AtomicBool::new(false);
        let ran = std::cell::Cell::new(0);
        let held = std::cell::RefCell::new(None);
        let service = tower::service_fn(|request: Request<Body>| {
            let called = ran.get() + 1;
            ran.set(called);
            let held = &held;
            let inner = Box::pin(async move {
                // Break the fairness streak without completing a flush before the handler answers.
                if called % 16 == 0 {
                    tokio::task::yield_now().await;
                }
                if request.method() == ::http::Method::POST {
                    held.replace(Some(request.into_body()));
                }
                Ok::<_, std::convert::Infallible>(Response::new(Body::empty()))
            });
            crate::watch::Answer { inner, watch: None, connect: false }
        });
        PARSED.set(0);
        let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
        assert!(poll_once(serving.as_mut()).await.is_pending());
        assert_eq!(written(), 15 * 75, "the first fifteen answers are written while handler sixteen yields");
        if flush_before_body_ends {
            allow_flush();
        }
        assert!(poll_once(serving.as_mut()).await.is_pending());
        assert_eq!((PARSED.get(), ran.get()), (16, 16));
        assert_eq!(written(), 16 * 75, "answer sixteen reaches the transport before its request body ends");
        let flush_calls = {
            let writes = writes.lock().unwrap();
            assert_eq!(writes.flush_credit, 0);
            assert_eq!(writes.blocked.is_none(), flush_before_body_ends);
            writes.flush_calls
        };

        let body = held.take().expect("handler sixteen gave the body to its reader");
        let mut reading = std::pin::pin!(crate::body::to_bytes(body, 1));
        assert!(poll_once(reading.as_mut()).await.is_pending());
        client.write_all(format!("x{}", GET.repeat(24)).as_bytes()).await.unwrap();
        assert!(poll_once(serving.as_mut()).await.is_pending());
        let std::task::Poll::Ready(Ok(body)) = poll_once(reading.as_mut()).await else { panic!("the body has ended") };
        assert_eq!(body, "x");
        if !flush_before_body_ends {
            assert_eq!((PARSED.get(), ran.get()), (16, 16), "head seventeen waits for the pending flush, not for the body");
            assert_eq!(written(), 16 * 75, "the first batch was already written");
            assert!(writes.lock().unwrap().flush_calls > flush_calls, "the connection is waiting on the flush again");
            allow_flush();
            assert!(poll_once(serving.as_mut()).await.is_pending());
        }
        assert_eq!((PARSED.get(), ran.get()), (32, 32), "a completed flush allows sixteen new handlers");
        assert!(poll_once(serving.as_mut()).await.is_pending());
        assert_eq!((PARSED.get(), ran.get()), (32, 32), "head thirty-three waits for the next flush");
        assert_eq!(written(), 32 * 75, "both batches reached the transport");
        assert!(writes.lock().unwrap().blocked.is_some(), "the second batch is still waiting to flush");
    }
}

#[tokio::test]
async fn a_ready_pipeline_shorter_than_the_cap_shares_one_write_and_flush() {
    let (io, _client) = PipelineIo::new(15, usize::MAX).await;
    let writes = io.writes.clone();
    let ending = AtomicBool::new(false);
    let service = Does(|_| Response::new(Body::empty()));
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending(), "the connection waits for more requests");
    let writes = writes.lock().unwrap();
    assert_eq!((writes.writes.as_slice(), writes.flush_calls), (&[15 * 75][..], 1), "one write and one flush for the batch");
}

/// An answer its client has not taken stays with the connection while it waits for the next
/// request. A client sends requests one at a time and reads nothing: when the socket takes no
/// more, the connection waits for the next request with an answer unsent, and every answer
/// reaches the client whole once it reads, with one more after.
#[tokio::test]
async fn an_answer_its_client_has_not_taken_stays_with_the_connection() {
    const REQUESTS: usize = 1_500;
    static PAGE: [u8; 8 * 1024] = [b'p'; 8 * 1024];
    let handled = Arc::new(AtomicUsize::new(0));
    let handler = {
        let handled = handled.clone();
        move || {
            handled.fetch_add(1, SeqCst);
            async { &PAGE }
        }
    };
    let own = Served::start(App::new(Routes::from(Table::new().route("/", get(handler)))), true).await;
    let mut probe = TcpStream::connect(own.addr).await.unwrap();
    probe.write_all(GET.as_bytes()).await.unwrap();
    let each = one(&mut probe).await.len();
    let mut client = TcpStream::connect(own.addr).await.unwrap();
    // Each request finds the connection waiting for it, the answers before it sent as far as
    // the socket took them: 12 MiB of answers, more than the socket holds.
    for _ in 0..REQUESTS {
        client.write_all(GET.as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let handled = handled.load(SeqCst) - 1;
    assert!(handled > 2 && handled < REQUESTS, "{handled} requests were answered with the client reading nothing");
    let mut got = vec![0u8; REQUESTS * each];
    tokio::time::timeout(Duration::from_secs(30), client.read_exact(&mut got)).await.expect("every answer").unwrap();
    assert!(got.chunks(each).all(|answer| answer.starts_with(b"HTTP/1.1 200") && answer.ends_with(&PAGE)));
    client.write_all(GET.as_bytes()).await.unwrap();
    let last = one(&mut client).await;
    assert!(last.len() == each && last.starts_with("HTTP/1.1 200"), "{last}");
    own.stop().await;
}

/// Answers made are sent before the connection closes: a pipeline that ends in a request the
/// server refuses, in one that closes, or with the client's side closed, has every answer before
/// that point reach the client, on both connections.
///
/// With the client's side closed behind five requests, Corten's connection answers all five,
/// over TCP and over a pipe that gives it the requests and the client's end together. hyper's
/// answers four over the pipe: when it looks past the last request, the end is already there.
/// Over TCP it can read the requests before it sees the half-close, whether the socket was just
/// accepted or already held, and four or five answers can then reach the client. Each time the
/// test checks that the connection closes and the answers are whole and in order.
#[tokio::test]
async fn answers_made_are_sent_before_the_connection_closes() {
    let app = || {
        App::new(Routes::from(
            Table::new()
                .route("/", get(|req: Request<Body>| async move { req.uri().query().unwrap_or("hi").to_owned() }))
                .route("/close", get(|| async { ([(header::CONNECTION, "close")], "bye") })),
        ))
    };
    let bodies = ["first", "second", "third", "fourth", "fifth"];
    let requests = bodies.map(|body| format!("GET /?{body} HTTP/1.1\r\n{HOST}\r\n"));
    let sent = requests.concat();
    let mut answers = Vec::new();
    for own in BOTH {
        let served = Served::start(app(), own).await;
        let refused = format!("{}GET / HTTP/1.1\r\nx : 1\r\n\r\n", GET.repeat(5));
        let refused = served.closed(refused).await;
        assert_eq!(statuses(&refused), [200, 200, 200, 200, 200, 400], "own: {own}");
        let closing = format!("{}GET /close HTTP/1.1\r\n{HOST}\r\n{GET}", GET.repeat(5));
        let closing = served.closed(closing).await;
        assert_eq!(statuses(&closing), [200; 6], "own: {own}");

        let mut held = TcpStream::connect(served.addr).await.unwrap();
        let mut expected = Vec::new();
        for (request, body) in requests.iter().zip(bodies) {
            held.write_all(request.as_bytes()).await.unwrap();
            let answer = one(&mut held).await;
            assert_eq!(statuses(&answer), [200], "own: {own}: {answer}");
            assert_eq!(answer.split_once("\r\n\r\n").unwrap().1, body, "own: {own}: {answer}");
            expected.push(dateless(&answer));
        }
        for (when, mut client) in [("held", held), ("just accepted", TcpStream::connect(served.addr).await.unwrap())] {
            client.write_all(sent.as_bytes()).await.unwrap();
            client.shutdown().await.unwrap();
            let (left, closed) = read(&mut client, SOON).await;
            let count = statuses(&left).len();
            assert!(closed && (if own { count == 5 } else { matches!(count, 4 | 5) }), "own: {own}, {when}: {left}");
            assert_eq!(dateless(&left), expected[..count].concat(), "own: {own}, {when}: {count} whole answers in order");
        }

        let (mut client, server) = tokio::io::duplex(64 * 1024);
        client.write_all(sent.as_bytes()).await.unwrap();
        client.shutdown().await.unwrap();
        let connect = super::h1_fuzz::serve_app(app(), own, 32 * 1024);
        connect.send(server).unwrap();
        let mut left = String::new();
        tokio::time::timeout(SOON, client.read_to_string(&mut left)).await.unwrap().unwrap();
        let count = if own { 5 } else { 4 };
        assert_eq!(statuses(&left), vec![200; count], "own: {own}, known end: {left}");
        assert_eq!(dateless(&left), expected[..count].concat(), "own: {own}: {count} whole answers in order");
        answers.push((dateless(&refused), dateless(&closing), expected));
        served.stop().await;
    }
    assert_eq!(answers[1], answers[0]);
}

/// What a handler puts in an answer cannot end a line of its head, or the head. A value or a
/// name with a CR, an LF or a NUL is refused where the handler makes it, by `http`'s own types,
/// which every byte of a head passes before it is written. What the client sent to be reflected
/// is in no line of the answer, and Corten's answer matches the reference.
#[tokio::test]
async fn a_handler_cannot_split_an_answer() {
    static REFUSED: AtomicUsize = AtomicUsize::new(0);
    fn unescaped(text: &str) -> Vec<u8> {
        let (mut out, mut bytes) = (Vec::new(), text.bytes());
        while let Some(byte) = bytes.next() {
            if byte == b'%' {
                let hex = [bytes.next().unwrap_or(b'0'), bytes.next().unwrap_or(b'0')];
                out.push(u8::from_str_radix(std::str::from_utf8(&hex).unwrap(), 16).unwrap_or(b'?'));
            } else {
                out.push(byte);
            }
        }
        out
    }
    // Reflects the query in a header's value, and in a header's name, by each safe way to make one.
    async fn reflect(req: Request<Body>) -> Response {
        let sent = unescaped(req.uri().query().unwrap_or(""));
        let mut res = Response::new(Body::from("hi"));
        let values = [
            ::http::HeaderValue::from_bytes(&sent).ok(),
            String::from_utf8(sent.clone()).ok().and_then(|text| ::http::HeaderValue::from_str(&text).ok()),
            ::http::HeaderValue::from_maybe_shared(Bytes::from(sent.clone())).ok(),
            String::from_utf8(sent.clone()).ok().and_then(|text| ::http::HeaderValue::try_from(text).ok()),
        ];
        let names = [::http::HeaderName::from_bytes(&sent).ok(), ::http::HeaderName::try_from(sent.clone()).ok()];
        REFUSED.fetch_add(values.iter().filter(|value| value.is_none()).count(), SeqCst);
        REFUSED.fetch_add(names.iter().filter(|name| name.is_none()).count(), SeqCst);
        for value in values.into_iter().flatten() {
            res.headers_mut().append("x-reflected", value);
        }
        for name in names.into_iter().flatten() {
            res.headers_mut().append(name, ::http::HeaderValue::from_static("named"));
        }
        res
    }
    let app = || App::new(Routes::from(Table::new().route("/reflect", get(reflect))));
    let hyper = Served::start(app(), false).await;
    let own = Served::start(app(), true).await;
    for (sent, refused) in [
        ("fine", 0),
        ("a%0d%0aset-cookie:%20evil=1", 6),
        ("a%0aset-cookie:%20evil=1", 6),
        ("a%0dset-cookie:%20evil=1", 6),
        ("a%0d%0a%0d%0aHTTP/1.1%20200%20OK%0d%0aset-cookie:%20evil=1%0d%0a%0d%0a", 6),
        ("a%00b", 6),
        ("%0d%0a", 6),
        ("x-evil%0d%0aset-cookie", 6),
    ] {
        let before = REFUSED.load(SeqCst);
        let request = format!("GET /reflect?{sent} HTTP/1.1\r\n{HOST}connection: close\r\n\r\n");
        let (theirs, ours) = (hyper.closed(&request).await, own.closed(&request).await);
        // Each server's handler refused what the other's did.
        assert_eq!(REFUSED.load(SeqCst) - before, 2 * refused, "{sent}");
        assert_eq!(dateless(&ours), dateless(&theirs), "{sent}");
        assert_eq!(statuses(&ours), [200], "one answer: {ours}");
        let (head, body) = ours.split_once("\r\n\r\n").expect("a head and a body");
        assert_eq!(body, "hi", "{sent}: {ours}");
        assert!(!head.contains("evil") && !head.contains("set-cookie") && !head.contains('\0'), "{sent}: {ours}");
        // Every line of the head is a name, a colon and a value.
        for line in head.split("\r\n").skip(1) {
            let (name, _) = line.split_once(": ").unwrap_or_else(|| panic!("{line:?} in {ours}"));
            assert!(::http::HeaderName::from_bytes(name.as_bytes()).is_ok(), "{line:?}");
        }
    }
    hyper.stop().await;
    own.stop().await;
}

/// A service for a test that drives a connection itself: every request is answered `hi`, and
/// counted.
#[derive(Clone)]
struct Hi(Arc<AtomicUsize>);

impl tower_service::Service<Request<Body>> for Hi {
    type Response = ::http::Response<crate::watch::Answered>;
    type Error = std::convert::Infallible;
    type Future = crate::watch::Answer<std::future::Ready<Result<Response, std::convert::Infallible>>>;

    fn poll_ready(&mut self, _: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn call(&mut self, _: Request<Body>) -> Self::Future {
        self.0.fetch_add(1, SeqCst);
        let inner = std::future::ready(Ok(Response::new(Body::from("hi"))));
        crate::watch::Answer { inner, watch: None, connect: false }
    }
}

/// A fixed-length POST that keeps its HTTP/1.0 connection.
const KEPT_POST_10: &str = "POST /read HTTP/1.0\r\nhost: localhost\r\nconnection: keep-alive\r\ncontent-length: 5\r\n\r\nhello";

/// All former handoff reasons go through the ordinary listener. The thread-local counter
/// stays unchanged there and increments for the test reference as a positive control.
#[tokio::test]
async fn own_http_1_never_constructs_a_hyper_connection() {
    use crate::app::HYPER_CONNECTIONS;
    let own = Served::start(App::new(routes()), true).await;
    let before = HYPER_CONNECTIONS.get();
    for (request, expected) in [
        (GET.to_owned() + &last(), vec![200, 200]),
        (KEPT_POST_10.to_owned() + &last(), vec![200, 200]),
        (format!("GET / HTTP/1.1\r\n{HOST}connection: upgrade\r\nUpgrade: echo\r\n\r\n{}", last()), vec![200, 200]),
        (format!("GET / HTTP/1.0\r\n{HOST}connection: upgrade, close\r\nUpgrade: echo\r\n\r\n"), vec![200]),
        (format!("CONNECT / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n"), vec![400]),
    ] {
        let got = own.closed(&request).await;
        assert_eq!(HYPER_CONNECTIONS.get(), before, "the own listener constructed a hyper connection for {request:?}");
        assert_eq!(statuses(&got), expected, "{got}");
    }
    own.stop().await;
    let hyper = Served::start(App::new(routes()), false).await;
    assert_eq!(statuses(&hyper.closed(last()).await), [200]);
    hyper.stop().await;
    assert_eq!(HYPER_CONNECTIONS.get(), before + 1);
}

/// Corten answers requests with either body framing, with `Expect`, or on HTTP/1.0, without
/// switching protocols.
#[tokio::test(start_paused = true)]
async fn a_request_with_a_body_is_not_hypers() {
    let with = |line: &str, body: &str| format!("POST /read HTTP/1.1\r\n{HOST}{line}\r\n\r\n{body}");
    let bodies = [
        with("content-length: 5", "hello"),
        with("Content-Length: 0", ""),
        with("transfer-encoding: chunked", "5\r\nhello\r\n0\r\n\r\n"),
        with("content-length: 5\r\nexpect: 100-continue", "hello"),
        with("Expect: nothing", ""),
        "POST /read HTTP/1.0\r\ncontent-length: 5\r\n\r\nhello".to_owned(),
    ];
    for max_ahead in [AHEAD, 1] {
        for request in &bodies {
            let (mut client, server) = tokio::io::duplex(1 << 20);
            let (ending, handled) = (AtomicBool::new(false), Arc::new(AtomicUsize::new(0)));
            let serving =
                crate::h1::serve(server, Hi(handled.clone()), OwnHttp1 { ahead: max_ahead, ..HTTP }, None, false, &ending);
            let asking = async {
                client.write_all(format!("{request}GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n").as_bytes()).await.unwrap();
                let mut got = Vec::new();
                client.read_to_end(&mut got).await.unwrap();
                String::from_utf8(got).unwrap()
            };
            let (handed, got) = tokio::join!(serving, asking);
            assert!(handed.is_none(), "{request:?}: the connection did not switch");
            let answered: Vec<u16> = statuses(&got).into_iter().filter(|status| *status != 100).collect();
            assert_eq!(answered.len(), handled.load(SeqCst), "{request:?}: {got}");
            assert!(!answered.is_empty() && answered.iter().all(|status| *status == 200), "{request:?}: {got}");
        }
    }
}

/// Relays what the client sends on the connection `req` switches back to it.
fn relay(req: &mut Request<Body>) {
    let on = hyper::upgrade::on(req);
    tokio::spawn(async move {
        let Ok(upgraded) = on.await else { return };
        let mut io = hyper_util::rt::TokioIo::new(upgraded);
        let mut buf = [0u8; 64];
        loop {
            match io.read(&mut buf).await {
                Ok(0) | Err(_) => return,
                Ok(read) if io.write_all(&buf[..read]).await.is_err() => return,
                Ok(_) => {}
            }
        }
    });
}

/// A relayed switch on either connection writes the preceding HTTP answers in order, then the
/// 101, then only switched bytes. A route that does not take `Upgrade` keeps speaking HTTP.
#[tokio::test]
async fn a_relayed_switch_takes_the_rest_of_its_connection() {
    let entered = Arc::new(AtomicUsize::new(0));
    let release = Arc::new(tokio::sync::Notify::new());
    let app = || {
        let upgrade = get(|upgrade: crate::upgrade::Upgrade| async move {
            upgrade.switch(http::HeaderMap::new(), |mut io, _| async move {
                let mut buf = [0; 64];
                while let Ok(n @ 1..) = io.read(&mut buf).await {
                    if io.write_all(&buf[..n]).await.is_err() {
                        return;
                    }
                }
            })
        });
        let tunnel = crate::router::any(|mut req: Request<Body>| async move {
            relay(&mut req);
            StatusCode::OK
        });
        let held = {
            let (entered, release) = (entered.clone(), release.clone());
            crate::router::post(move |body: Bytes| {
                let (entered, release) = (entered.clone(), release.clone());
                async move {
                    entered.fetch_add(1, SeqCst);
                    release.notified().await;
                    format!("held {}", body.len())
                }
            })
        };
        let table = Table::new()
            .route("/", get(|| async { "hi" }))
            .route("/upgrade", upgrade)
            .route("/tunnel", tunnel)
            .route("/held", held)
            .route("/read", crate::router::post(|body: Bytes| async move { format!("read {}", body.len()) }));
        App::new(Routes::from(table))
    };
    let ask = |path: &str| format!("GET {path} HTTP/1.1\r\n{HOST}connection: upgrade\r\nupgrade: echo\r\n\r\n");
    let post = |path: &str, body: &str| format!("POST {path} HTTP/1.1\r\n{HOST}content-length: {}\r\n\r\n{body}", body.len());
    let mut all = Vec::new();
    for (own, strict) in CONNECTION_MODES {
        let Served { addr, stop, server } = Served::start(app().strict_pipelining(strict), own).await;
        let mut got = Vec::new();

        // Two requests, one that switches and bytes of the new protocol, in one write.
        let mut client = TcpStream::connect(addr).await.unwrap();
        client.write_all(format!("{GET}{KEEP_10}{}behind the head", ask("/upgrade")).as_bytes()).await.unwrap();
        let answers = until(&mut client, "behind the head").await;
        assert_eq!(statuses(&answers), [200, 200, 101], "own: {own}: {answers}");
        assert!(answers.contains("hiHTTP/1.0 200 OK\r\n"), "{answers}");
        assert!(answers.contains("hiHTTP/1.1 101 Switching Protocols\r\n"), "{answers}");
        assert!(answers.contains("upgrade: echo\r\n") && answers.ends_with("\r\n\r\nbehind the head"), "own: {own}: {answers}");
        client.write_all(b"and more").await.unwrap();
        assert_eq!(until(&mut client, "and more").await, "and more", "own: {own}");
        got.push(answers);
        drop(client);

        // After a request the connection waited for, with the head that switches in two writes.
        let mut client = TcpStream::connect(addr).await.unwrap();
        client.write_all(GET.as_bytes()).await.unwrap();
        got.push(one(&mut client).await);
        let head = ask("/upgrade");
        let (start, rest) = head.split_at(40);
        client.write_all(start.as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        client.write_all(format!("{rest}tail").as_bytes()).await.unwrap();
        let answer = until(&mut client, "tail").await;
        assert_eq!(statuses(&answer), [101], "own: {own}: {answer}");
        got.push(answer);
        drop(client);

        // A CONNECT with a path is refused. Earlier answers still go out.
        let mut client = TcpStream::connect(addr).await.unwrap();
        client.write_all(format!("{GET}CONNECT /tunnel HTTP/1.1\r\n{HOST}\r\nthrough").as_bytes()).await.unwrap();
        let (answers, closed) = read(&mut client, SOON).await;
        assert!(closed && statuses(&answers) == [200, 400] && !answers.contains("through"), "own={own}: {answers}");
        drop(client);

        // An `Upgrade` the route does not take, and bodies: answered, and the connection goes on
        // through requests of every kind.
        let mut client = TcpStream::connect(addr).await.unwrap();
        let requests = [GET.to_owned(), ask("/"), GET.to_owned(), post("/read", "hello"), GET.to_owned(), post("/read", "")];
        for request in requests {
            client.write_all(request.as_bytes()).await.unwrap();
            let answer = one(&mut client).await;
            assert!(answer.starts_with("HTTP/1.1 200"), "own: {own}: {answer}");
            got.push(answer);
        }
        // A body in pieces, behind answers that arrived with its head.
        let mut client = TcpStream::connect(addr).await.unwrap();
        let body = "b".repeat(100_000);
        client.write_all(format!("{GET}{GET}{}", &post("/read", &body)[..5_000]).as_bytes()).await.unwrap();
        got.push(several(&mut client, 2).await);
        client.write_all(&post("/read", &body).as_bytes()[5_000..]).await.unwrap();
        let answer = one(&mut client).await;
        assert!(answer.ends_with("read 100000"), "own: {own}: {answer}");
        got.push(answer);
        // A length and chunks: hyper reads the chunks and closes behind the answer; Corten's own
        // connection refuses the head and closes (`h1/head.rs`, item 1), so this one is not
        // among what the two must answer alike.
        let both = format!("POST /read HTTP/1.1\r\n{HOST}content-length: 5\r\ntransfer-encoding: chunked\r\n\r\n0\r\n\r\n");
        client.write_all(both.as_bytes()).await.unwrap();
        let (answer, closed) = read(&mut client, SOON).await;
        let status = if own { 400 } else { 200 };
        assert!(closed && statuses(&answer) == [status], "own: {own}: {answer}");

        // Shutdown closes an idle connection, and a busy one sends its last answer and says
        // it closes.
        let mut idle = TcpStream::connect(addr).await.unwrap();
        idle.write_all(ask("/").as_bytes()).await.unwrap();
        got.push(one(&mut idle).await);
        let mut busy = TcpStream::connect(addr).await.unwrap();
        let reached = entered.load(SeqCst);
        let held = post("/held", "hello").replacen("content-length", "upgrade: echo\r\ncontent-length", 1);
        busy.write_all(format!("{GET}{held}").as_bytes()).await.unwrap();
        got.push(one(&mut busy).await);
        let wait = tokio::time::timeout(SOON, async {
            while entered.load(SeqCst) == reached {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        });
        wait.await.expect("the handler is reached");
        stop.send(()).unwrap();
        assert_eq!(read(&mut idle, SOON).await, (String::new(), true), "own: {own}");
        assert!(!server.is_finished(), "own: {own}: a request is still being answered");
        release.notify_one();
        let (answer, closed) = read(&mut busy, SOON).await;
        assert!(closed && answer.contains("connection: close\r\n") && answer.ends_with("held 5"), "own: {own}: {answer}");
        got.push(answer);
        tokio::time::timeout(SOON, server).await.expect("shutdown ends").unwrap().unwrap();
        all.push(got.iter().map(|got| dateless(got)).collect::<Vec<_>>());
    }
    assert_eq!(all[1], all[0]);
    assert_eq!(all[2], all[0]);
}

/// hyper keeps a connection whose handler left a request's body unread only if the rest of that
/// body had arrived when the answer was written, so where its reads ended decides whether the
/// requests behind are answered. Corten's own connection reads less at a time than hyper does (a
/// head no further than the app's limit, a first read of [`crate::h1::FIRST`] bytes), so a read
/// of its can end inside a body that came whole in one write. A piece that such a read cut is
/// one piece with what waits in the socket, as it would have been in hyper's read, and so the
/// connection is kept where hyper keeps it.
#[tokio::test]
async fn a_body_left_unread_behind_a_head_that_fills_a_read_keeps_its_connection() {
    // The app's limit on a head when it is lower than a first read, and a first read.
    for (limit, read) in [(700, 700), (crate::app::REQUEST_HEAD, crate::h1::FIRST)] {
        let mut all = Vec::new();
        for own in BOTH {
            let served = Served::start(App::new(routes()).max_request_head(limit), own).await;
            let mut got = Vec::new();
            // The head ends in the read's last bytes, so the body is cut by the read's end, at each
            // of its bytes in turn. (A chunk cut inside its data is the cut hyper closes at.)
            for ends in read - 15..=read {
                let head = |framing: &str| {
                    let padded =
                        |pad: usize| format!("POST /unread HTTP/1.1\r\n{HOST}{framing}\r\nx-pad: {}\r\n\r\n", "p".repeat(pad));
                    let head = padded(ends - padded(0).len());
                    assert_eq!(head.len(), ends);
                    head
                };
                let bodies = [("content-length: 5", "hello"), ("transfer-encoding: chunked", "5\r\nhello\r\n0\r\n\r\n")];
                for (framing, body) in bodies {
                    let answers = served.closed(format!("{}{body}{GET}{}", head(framing), last())).await;
                    assert_eq!(
                        statuses(&answers),
                        [200, 200, 200],
                        "own: {own}, limit {limit}, a head of {ends} bytes: {answers}"
                    );
                    got.push(dateless(&answers));
                }
            }
            served.stop().await;
            all.push(got);
        }
        assert_eq!(all[1], all[0], "limit {limit}");
    }
}

/// Where a client's own writes end decides the same thing on both connections: a chunk whose
/// data comes in two writes behind a handler that does not read it closes the connection after
/// its answer, and the request behind it is not answered. So what the test above holds is that
/// Corten's own connection adds no such cut, not that there is none.
#[tokio::test]
async fn a_body_left_unread_that_comes_in_two_writes_closes_its_connection_on_both() {
    let mut all = Vec::new();
    for own in BOTH {
        let served = Served::start(App::new(routes()), own).await;
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        let head = format!("{GET}POST /unread HTTP/1.1\r\n{HOST}transfer-encoding: chunked\r\n\r\n5\r\nhe");
        client.write_all(head.as_bytes()).await.unwrap();
        let first = several(&mut client, 2).await;
        client.write_all(format!("llo\r\n0\r\n\r\n{GET}").as_bytes()).await.unwrap();
        let (rest, closed) = read(&mut client, SOON).await;
        assert!(closed && statuses(&first) == [200, 200] && rest.is_empty(), "own: {own}: {first:?} then {rest:?}");
        all.push(dateless(&first));
        served.stop().await;
    }
    assert_eq!(all[1], all[0]);
}

/// `App::header_timeout` holds on both connections: an unfinished head and a connection
/// idle after its answers are closed when it has passed, counted from when the answers were
/// sent. A handler that takes longer is not cut. The rule also holds after a kept HTTP/1.0 POST.
#[tokio::test]
async fn a_connection_waits_for_a_head_only_as_long_as_the_app_allows() {
    for own in BOTH {
        let served = Served::start(App::new(routes()).header_timeout(Duration::from_millis(300)), own).await;
        let wait = Duration::from_secs(3);
        let (got, closed) = served.within(format!("GET / HTTP/1.1\r\n{HOST}"), wait).await;
        assert_eq!((got.as_str(), closed), ("", true), "own: {own}, an unfinished head");
        let (got, closed) = served.within(GET, wait).await;
        assert!(closed && statuses(&got) == [200], "own: {own}, idle after an answer: {got}");
        let (got, closed) = served.within(format!("{GET}GET / HTTP/1.1\r\nhost: lo"), wait).await;
        assert!(closed && statuses(&got) == [200], "own: {own}, half a head behind an answer: {got}");
        // A handler slower than the timeout, with a request behind it: both are answered, and the
        // connection is closed that long after them.
        let began = std::time::Instant::now();
        let (got, closed) = served.within(format!("GET /slow HTTP/1.1\r\n{HOST}\r\n{GET}"), wait).await;
        assert!(closed && statuses(&got) == [200, 200] && got.ends_with("hi"), "own: {own}, a slow handler: {got}");
        assert!(began.elapsed() >= Duration::from_millis(900), "own: {own}: closed after {:?}", began.elapsed());
        // Idle since a request with a body.
        let post = format!("{GET}POST /read HTTP/1.1\r\n{HOST}content-length: 5\r\n\r\nhello");
        let (got, closed) = served.within(post, wait).await;
        assert!(closed && statuses(&got) == [200, 200] && got.ends_with("read 5"), "own: {own}, after a body: {got}");
        // A body that stops coming is not a head: the timeout does not cut it, as with hyper.
        let half = format!("POST /read HTTP/1.1\r\n{HOST}content-length: 5\r\n\r\nhe");
        let (got, closed) = served.within(half, Duration::from_millis(900)).await;
        assert_eq!((got.as_str(), closed), ("", false), "own: {own}, half a body");
        // Idle after a kept HTTP/1.0 request with a body.
        let (got, closed) = served.within(format!("{GET}{KEPT_POST_10}"), wait).await;
        assert!(closed && statuses(&got) == [200, 200] && got.ends_with("read 5"), "own: {own}, kept HTTP/1.0: {got}");
        served.stop().await;

        // Without it, an idle connection stays.
        let served = Served::start(App::new(routes()).header_timeout(None), own).await;
        let (got, closed) = served.within(GET, Duration::from_millis(700)).await;
        assert!(!closed && statuses(&got) == [200], "own: {own}, no timeout: {got}");
        served.stop().await;
    }
}

/// `App::send_timeout` holds on both connections: a client that pipelines requests and reads no
/// answer has its connection closed once a write has waited that long, with most of its requests
/// never handled.
#[tokio::test]
async fn a_client_that_pipelines_and_reads_nothing_is_closed_at_the_send_timeout() {
    const REQUESTS: usize = 20_000;
    static PAGE: [u8; 8 * 1024] = [b'p'; 8 * 1024];
    for own in BOTH {
        let handled = Arc::new(AtomicUsize::new(0));
        let handler = {
            let handled = handled.clone();
            move || {
                handled.fetch_add(1, SeqCst);
                async { &PAGE }
            }
        };
        let app = App::new(Routes::from(Table::new().route("/", get(handler)))).send_timeout(Duration::from_millis(300));
        let served = Served::start(app, own).await;
        let (mut reading, mut writing) = TcpStream::connect(served.addr).await.unwrap().into_split();
        let sending = tokio::spawn(async move {
            let _ = writing.write_all(GET.repeat(REQUESTS).as_bytes()).await;
        });
        // Nothing is read until the timeout has passed, well past it.
        tokio::time::sleep(Duration::from_secs(2)).await;
        let stopped = handled.load(SeqCst);
        let mut got = Vec::new();
        let closed = tokio::time::timeout(SOON, async {
            let mut buf = vec![0u8; 64 * 1024];
            while let Ok(read @ 1..) = reading.read(&mut buf).await {
                got.extend_from_slice(&buf[..read]);
            }
        });
        assert!(closed.await.is_ok(), "own: {own}: the connection is closed");
        assert_eq!(handled.load(SeqCst), stopped, "own: {own}: no request is handled once it is");
        assert!(stopped < REQUESTS / 2, "own: {own}: {stopped} requests handled");
        sending.abort();
        served.stop().await;
    }
}

/// A request's deadline holds on both connections: a handler past it is answered 503 with the
/// same bytes, and its connection goes on to the next request.
#[tokio::test]
async fn a_request_is_held_to_its_deadline() {
    let mut answers = Vec::new();
    for own in BOTH {
        let served = Served::start(App::new(routes()).deadline(Duration::from_millis(100)), own).await;
        let got = served.closed(format!("GET /slow HTTP/1.1\r\n{HOST}\r\n{GET}{}", last())).await;
        assert_eq!(statuses(&got), [503, 200, 200], "own: {own}: {got}");
        answers.push(dateless(&got));
        served.stop().await;
    }
    assert_eq!(answers[1], answers[0]);
}

/// A connection keeps one timer for its requests' deadlines on Corten's connection as on hyper's
/// (`docs/design/077-deadline-timer.md`): none at its first request to wait, made at its
/// second, and taken by each that waits after it, a request with a body as one without. The
/// task owns the timer, including across a change of request version. It is dropped with
/// the connection.
#[tokio::test]
async fn a_connection_keeps_its_deadlines_timer_across_request_versions() {
    use crate::deadline::{LIVE, TAKEN};
    let app = || {
        let wait = || async {
            tokio::time::sleep(Duration::from_millis(2)).await;
            "waited"
        };
        let read = |body: Bytes| async move {
            tokio::time::sleep(Duration::from_millis(2)).await;
            format!("read {}", body.len())
        };
        let table =
            Table::new().route("/", get(|| async { "hi" })).route("/wait", get(wait)).route("/read", crate::router::post(read));
        App::new(Routes::from(table)).deadline(Duration::from_secs(5))
    };
    let waits = format!("GET /wait HTTP/1.1\r\n{HOST}\r\n");
    let posts = format!("POST /read HTTP/1.1\r\n{HOST}content-length: 5\r\n\r\nhello");
    for own in BOTH {
        let served = Served::start(app(), own).await;
        let (timers, taken) = (LIVE.get(), TAKEN.get());
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        let mut seen = Vec::new();
        // The kept HTTP/1.0 request and the ones behind it use the same timer.
        for request in [&waits[..], GET, &waits, &waits, &posts, &posts, GET, &waits, KEPT_POST_10, &waits, &posts] {
            client.write_all(request.as_bytes()).await.unwrap();
            assert_eq!(statuses(&one(&mut client).await), [200], "own: {own}: {request}");
            seen.push((LIVE.get() - timers, TAKEN.get() - taken));
        }
        // How many timers the connection has, and how many of its deadlines have taken one.
        let expected = [(0, 0), (0, 0), (1, 0), (1, 1), (1, 2), (1, 3), (1, 3), (1, 4), (1, 5), (1, 6), (1, 7)];
        assert_eq!(seen, expected, "own: {own}");
        drop(client);
        let dropped = tokio::time::timeout(Duration::from_secs(10), async {
            while LIVE.get() != timers {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        });
        assert!(dropped.await.is_ok(), "own: {own}: the connection's timer is dropped with it");
        served.stop().await;
    }
}

/// `App::max_connections` holds on both connections: a second connection is not served while the
/// first is open, and is once it closes, including after the first keeps an HTTP/1.0 request.
#[tokio::test]
async fn no_more_connections_are_open_than_the_app_allows() {
    for own in BOTH {
        for kept_http10 in [false, true] {
            let served = Served::start(App::new(routes()).header_timeout(None).max_connections(1), own).await;
            let mut held = TcpStream::connect(served.addr).await.unwrap();
            held.write_all(GET.as_bytes()).await.unwrap();
            assert_eq!(statuses(&one(&mut held).await), [200]);
            if kept_http10 {
                held.write_all(KEPT_POST_10.as_bytes()).await.unwrap();
                let answer = one(&mut held).await;
                assert!(answer.starts_with("HTTP/1.0 200 ") && answer.ends_with("read 5"), "{answer}");
            }
            let addr = served.addr;
            let second = tokio::spawn(async move {
                let mut client = TcpStream::connect(addr).await.unwrap();
                client.write_all(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n").as_bytes()).await.unwrap();
                read(&mut client, SOON).await
            });
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert!(
                !second.is_finished(),
                "own: {own}, kept HTTP/1.0: {kept_http10}: a second connection waits while the first is open"
            );
            drop(held);
            let (got, closed) = second.await.unwrap();
            assert!(closed && statuses(&got) == [200], "own: {own}, kept HTTP/1.0: {kept_http10}: {got}");
            served.stop().await;
        }
    }
}

/// Shutdown reaches a connection whose task has woken many times since it began to wait for it
/// (the own connection's task waits for it once): one that is idle after its requests closes, one
/// that never sent a byte closes, and one whose handler is still at work answers, says that it
/// closes, and closes, as with hyper. A server that is gone without a shutdown closes them too.
#[tokio::test]
async fn shutdown_reaches_a_connection_whose_task_waited_for_it_once() {
    let answers = check_shutdown_reaches_waiting_connections(false, &BOTH).await;
    assert_eq!(answers[1], answers[0]);
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_shutdown_reaches_waiting_hyper_connections() {
    check_shutdown_reaches_waiting_connections(true, &[false]).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn per_core_shutdown_reaches_waiting_own_connections() {
    check_shutdown_reaches_waiting_connections(true, &[true]).await;
}

async fn check_shutdown_reaches_waiting_connections(per_core: bool, connections: &[bool]) -> Vec<String> {
    let mut answers = Vec::new();
    for (&own, gone) in connections.iter().flat_map(|own| [(own, false), (own, true)]) {
        let (entered, mut running) = tokio::sync::mpsc::channel(1);
        let release = Arc::new(tokio::sync::Notify::new());
        let slow = {
            let release = release.clone();
            move || {
                let (entered, release) = (entered.clone(), release.clone());
                async move {
                    let _ = entered.send((super::server::on_per_core_worker(), tokio::task::id())).await;
                    release.notified().await;
                    "late"
                }
            }
        };
        let routes = Routes::from(Table::new().route("/", get(|| async { "hi" })).route("/slow", get(slow)));
        let app = App::new(routes).shutdown_grace(Duration::from_secs(60));
        let app = if per_core { app.per_core() } else { app };
        let Served { addr, stop, server } = Served::start(app, own).await;
        let mut idle = TcpStream::connect(addr).await.unwrap();
        let mut busy = TcpStream::connect(addr).await.unwrap();
        // A connection still in a worker's queue when shutdown begins is served apart, under the
        // grace, so this one is to be accepted, as the others are by being answered, before then.
        let socket = tokio::net::TcpSocket::new_v4().unwrap();
        socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
        let (accepted, taken) = tokio::sync::oneshot::channel();
        crate::app::ACCEPT_WAITERS.lock().unwrap().push((socket.local_addr().unwrap(), accepted));
        let mut silent = socket.connect(addr).await.unwrap();
        tokio::time::timeout(SOON, taken).await.expect("the silent connection is accepted").unwrap();
        for _ in 0..40 {
            for client in [&mut idle, &mut busy] {
                client.write_all(GET.as_bytes()).await.unwrap();
                assert_eq!(statuses(&one(client).await), [200]);
            }
        }
        // Once this connection sees shutdown, it finishes /slow but doesn't start the request behind it.
        busy.write_all(format!("GET /slow HTTP/1.1\r\n{HOST}\r\n{GET}").as_bytes()).await.unwrap();
        let (on_worker, busy_task) = tokio::time::timeout(SOON, running.recv()).await.expect("the handler is reached").unwrap();
        assert_eq!(on_worker, per_core, "the handler runs on the selected runtime");
        if gone {
            // The server's future is dropped where it waits, and the word of shutdown with it.
            server.abort();
            for (client, who) in [(&mut idle, "idle"), (&mut silent, "silent"), (&mut busy, "busy")] {
                assert_eq!(read(client, SOON).await, (String::new(), true), "{who}, own: {own}");
            }
            continue;
        }
        // Closing other connections does not tell us when this one has seen the notice.
        let (began, draining) = tokio::sync::oneshot::channel();
        crate::app::DRAIN_WAITERS.lock().unwrap().push((busy_task, began));
        stop.send(()).unwrap();
        for client in [&mut idle, &mut silent] {
            assert_eq!(read(client, SOON).await, (String::new(), true), "own: {own}");
        }
        tokio::time::timeout(SOON, draining).await.expect("the busy connection sees shutdown").unwrap();
        assert!(!server.is_finished(), "own: {own}: a request is still being answered");
        release.notify_one();
        let (got, closed) = read(&mut busy, SOON).await;
        assert!(closed && statuses(&got) == [200] && got.ends_with("late"), "own: {own}: {got}");
        assert!(got.contains("connection: close"), "{got}");
        answers.push(dateless(&got));
        tokio::time::timeout(SOON, server).await.expect("shutdown ends").unwrap().unwrap();
    }
    answers
}

/// A connection still answering when the grace and its request's deadline have passed is closed
/// and counted, on both connections: shutdown ends then, with the handler never finished.
#[tokio::test]
async fn shutdown_closes_a_connection_still_answering_once_its_time_has_passed() {
    for own in BOTH {
        let stuck = || async {
            std::future::pending::<()>().await;
            "never"
        };
        let table = Table::new().route("/", get(|| async { "hi" })).route("/stuck", get(stuck));
        let app = App::new(Routes::from(table)).deadline(None).shutdown_grace(Duration::from_millis(200));
        let Served { addr, stop, server } = Served::start(app, own).await;
        let mut client = TcpStream::connect(addr).await.unwrap();
        client.write_all(format!("{GET}GET /stuck HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
        assert_eq!(statuses(&one(&mut client).await), [200]);
        tokio::time::sleep(Duration::from_millis(50)).await;
        stop.send(()).unwrap();
        let (got, closed) = read(&mut client, SOON).await;
        assert_eq!((got.as_str(), closed), ("", true), "own: {own}");
        tokio::time::timeout(SOON, server).await.expect("shutdown ends").unwrap().unwrap();
    }
}

/// A small generator of numbers, the same on every run.
pub(super) struct Dice(pub u64);

impl Dice {
    pub(super) fn next(&mut self) -> u64 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// A number under `bound`, which is not 0.
    pub(super) fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

/// A connection that waits for a request with nothing unread and nothing unsent holds its two
/// buffers with the room its client made them take: what a connection begins with for short
/// requests and short answers, and no more than a bound whatever was read and written before,
/// since a buffer that grew past it is freed as the connection begins to wait. So with the third
/// thing it keeps from one request to the next, the places of a head's lines: room for the few a
/// short request has, and for no more than a bound after a request with a hundred.
#[tokio::test]
async fn a_connection_that_waits_for_a_request_holds_buffers_of_a_bounded_room() {
    use crate::h1::{FIRST, HELD, IDLE, KEPT_READ, LINES_KEPT, OUT_FIRST, OUT_KEPT};
    static LONG: [u8; 40_000] = [b'v'; 40_000];
    let table = Table::new()
        .route("/", get(|| async { "hi" }))
        .route("/wide", get(|| async { ([(header::ETAG, std::str::from_utf8(&LONG).unwrap())], "wide") }));
    let own = Served::start(App::new(Routes::from(table)).max_request_head(1 << 20), true).await;
    let settle = || tokio::time::sleep(Duration::from_millis(50));
    IDLE.set((0, 0, 0));
    let mut clients = Vec::new();
    for _ in 0..8 {
        clients.push(TcpStream::connect(own.addr).await.unwrap());
    }
    // Short requests one at a time, as many as fill the read buffer several times over.
    for _ in 0..60 {
        for client in &mut clients {
            client.write_all(GET.as_bytes()).await.unwrap();
            assert_eq!(statuses(&one(client).await), [200]);
        }
    }
    settle().await;
    let (waits, most, lines) = IDLE.get();
    assert!(waits >= 480, "{waits} waits");
    assert!(most <= FIRST + OUT_FIRST, "{most} bytes of room after short requests");
    assert!((1..=4).contains(&lines), "room for the places of {lines} lines after short requests");
    // Part of a head stays where it is until the rest has come.
    let rest = format!("TP/1.1\r\n{HOST}\r\n");
    for client in &mut clients {
        client.write_all(b"GET / HT").await.unwrap();
    }
    settle().await;
    for client in &mut clients {
        client.write_all(rest.as_bytes()).await.unwrap();
    }
    for client in &mut clients {
        assert_eq!(statuses(&one(client).await), [200]);
    }
    // A read buffer that grew for a long head, and a buffer of answers that grew for one, are
    // not kept at that size.
    HELD.set(0);
    IDLE.set((0, 0, 0));
    let mut dice = Dice(9);
    for round in 0..48 {
        let cookie = "c".repeat(100_000 + dice.below(600_000));
        let long = format!("GET / HTTP/1.1\r\n{HOST}cookie: c={cookie}\r\n\r\n");
        let client = &mut clients[round % 8];
        client.write_all(long.as_bytes()).await.unwrap();
        assert_eq!(statuses(&one(client).await), [200], "round {round}");
    }
    assert!(HELD.get() > 4 * KEPT_READ, "the read buffer grew to {}", HELD.get());
    clients[0].write_all(format!("GET /wide HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
    let got = one(&mut clients[0]).await;
    assert!(got.len() > 40_000 && got.ends_with("wide"));
    // Nor is the room a head of a hundred lines made the connection take for their places.
    let many = format!("GET / HTTP/1.1\r\n{HOST}{}\r\n", "x-a: 1\r\n".repeat(99));
    for client in &mut clients[..2] {
        client.write_all(many.as_bytes()).await.unwrap();
        assert_eq!(statuses(&one(client).await), [200]);
    }
    settle().await;
    let (waits, most, lines) = IDLE.get();
    assert!(waits >= 51, "{waits} waits");
    assert!(most <= KEPT_READ + OUT_KEPT, "{most} bytes of room after long heads");
    assert!(lines <= LINES_KEPT, "room for the places of {lines} lines after a head of a hundred");
    own.stop().await;
}

/// Connections on one thread that have waited for requests past the mark (`crate::watch::FREE_AFTER`,
/// shortened here) free their buffers (`crate::h1::FREED` counts them), make them again for their
/// next request, and answer as they did: a request that keeps its head's bytes past its answer
/// keeps them as they came after its connection frees the buffer they were read into; a pipeline,
/// a head that comes in two parts with a wait past the mark between them, and a switch after a
/// wait, all read into buffers made again, are answered whole, as are a body that comes in two
/// parts and a streamed answer, which free nothing while they wait past the mark: their
/// connections are busy with a request. The partial head's own buffers are followed one connection
/// at a time in `a_connection_with_part_of_a_head_frees_only_its_buffer_of_answers`.
#[tokio::test]
async fn connections_that_free_their_buffers_past_the_mark_answer_as_before() {
    use crate::h1::FREED;
    // Longer than the mark and two of the clock's ticks.
    const PAST: Duration = Duration::from_millis(150);
    // A tick of 20 ms (a tenth of the send timeout) and a mark of 60, so freed 60 to 80 ms idle.
    let mark = crate::watch::TestMark::new(Some(Duration::from_millis(60)));
    let kept = Arc::new(std::sync::Mutex::new(Vec::<(String, ::http::HeaderValue)>::new()));
    let app = {
        let kept = kept.clone();
        let keep = crate::router::any(move |req: Request<Body>| {
            let kept = kept.clone();
            async move {
                kept.lock().unwrap().push((req.uri().to_string(), req.headers()["x-keep"].clone()));
                "kept"
            }
        });
        let upgrade = get(|upgrade: crate::upgrade::Upgrade| async move {
            upgrade.switch(http::HeaderMap::new(), |mut io, _| async move {
                let mut buf = [0; 64];
                while let Ok(n @ 1..) = io.read(&mut buf).await {
                    if io.write_all(&buf[..n]).await.is_err() {
                        return;
                    }
                }
            })
        });
        // Its first piece, then a wait past the mark, then the rest.
        let stream = || async {
            let pieces: [&'static [u8]; 3] = [b"first", &X, b"last"];
            Body::from_stream(futures_util::StreamExt::then(futures_util::stream::iter(pieces), |piece| async move {
                if piece.len() == X.len() {
                    tokio::time::sleep(2 * PAST).await;
                }
                Ok::<_, std::io::Error>(Bytes::from_static(piece))
            }))
        };
        let table = Table::new()
            .route("/", get(|| async { "hi" }))
            .route("/keep", keep)
            .route("/upgrade", upgrade)
            .route("/stream", get(stream))
            .route("/read", crate::router::post(|body: Bytes| async move { format!("read {}", body.len()) }));
        App::new(Routes::from(table)).send_timeout(Duration::from_millis(200)).test_free_after(mark)
    };
    let own = Served::start(app, true).await;
    FREED.set((0, 0));
    // Past the mark: waiting connections have freed at least `read` read buffers and `out` buffers
    // of answers since `since`. A test that went on without them would cover less. Returns the
    // count to wait from next.
    let past_the_mark = |since: (usize, usize), read: usize, out: usize| async move {
        tokio::time::timeout(SOON, async {
            while FREED.get().0 < since.0 + read || FREED.get().1 < since.1 + out {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("freed {:?} since {since:?}, not at least {:?} more", FREED.get(), (read, out)));
        FREED.get()
    };
    // Once no connection has freed more over five of the clock's ticks, with the tasks those ticks
    // woke run, every wait so far has freed what it will: a connection waiting at the first of
    // them is idle by the clock's count for at least the mark and a tick by the fifth (each tick
    // comes at least 20 ms after the one before), a connection frees once a wait, and none is sent
    // anything meanwhile. Counted in ticks, not time, so a stall of the test's thread or of the
    // clock's only makes it take longer.
    let quiet = || async move {
        tokio::time::timeout(SOON, async {
            loop {
                let seen = FREED.get();
                let from = mark.ticks();
                while mark.ticks() < from + 5 {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                // The tasks the ticks woke run before this one runs again.
                for _ in 0..8 {
                    tokio::task::yield_now().await;
                }
                if FREED.get() == seen {
                    return seen;
                }
            }
        })
        .await
        .expect("the connections stop freeing")
    };
    let mut since = FREED.get();
    let mut clients = Vec::new();
    for _ in 0..8 {
        clients.push(TcpStream::connect(own.addr).await.unwrap());
    }
    let value = |round: usize, at: usize| {
        format!("{}-{round}-{at}", char::from(b'a' + (round * 8 + at) as u8 % 26).to_string().repeat(300))
    };
    // Each round, each connection's request keeps its head; the others read in between, once they
    // have freed their buffers.
    for round in 0..3 {
        for at in 0..8 {
            let keep = format!("GET /keep?{round}-{at} HTTP/1.1\r\n{HOST}x-keep: {}\r\n\r\n", value(round, at));
            clients[at].write_all(keep.as_bytes()).await.unwrap();
            assert!(one(&mut clients[at]).await.ends_with("kept"));
            // The waiting connections free their buffers, at least one of each since the last
            // look. (How many more depends on timing.)
            since = past_the_mark(since, 1, 1).await;
            for (other, client) in clients.iter_mut().enumerate().filter(|(other, _)| *other != at) {
                client.write_all(GET.as_bytes()).await.unwrap();
                assert_eq!(statuses(&one(client).await), [200], "round {round}, {at}, {other}");
            }
        }
    }
    // A pipeline in one write. Its answers, written together, can grow that connection's buffer
    // of answers past what it began with, which it keeps (up to `OUT_KEPT`) while it waits.
    clients[7].write_all(GET.repeat(5).as_bytes()).await.unwrap();
    assert_eq!(statuses(&several(&mut clients[7], 5).await), [200; 5]);
    // A head in two parts, with requests on the other connections while it waits for the rest.
    clients[1].write_all(b"GET / HT").await.unwrap();
    // The one with part of a head keeps its read buffer; the others free theirs.
    past_the_mark(since, 1, 1).await;
    for client in &mut clients[2..] {
        client.write_all(GET.as_bytes()).await.unwrap();
        assert_eq!(statuses(&one(client).await), [200]);
    }
    clients[1].write_all(format!("TP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
    assert!(one(&mut clients[1]).await.ends_with("\r\n\r\nhi"));
    // A body in two parts, and a streamed answer, on connections that have made their buffers
    // again, each waiting past the mark in the middle: neither waits for a head while its request
    // runs, so neither frees anything then, nor does any other connection, all of whose waits
    // have freed what they will.
    let still = quiet().await;
    clients[2]
        .write_all(format!("POST /read HTTP/1.1\r\n{HOST}transfer-encoding: chunked\r\n\r\n5\r\nhello\r\n").as_bytes())
        .await
        .unwrap();
    tokio::time::sleep(2 * PAST).await;
    assert_eq!(FREED.get(), still, "nothing freed while a body waits for its rest");
    clients[2].write_all(b"6\r\n world\r\n0\r\n\r\n").await.unwrap();
    assert!(one(&mut clients[2]).await.ends_with("read 11"));
    let still = quiet().await;
    clients[3].write_all(format!("GET /stream HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
    let first = until(&mut clients[3], "first\r\n").await;
    tokio::time::sleep(PAST).await;
    assert_eq!(FREED.get(), still, "nothing freed while an answer waits for its next piece");
    let streamed = first + &until(&mut clients[3], "0\r\n\r\n").await;
    assert_eq!(statuses(&streamed), [200]);
    let body = String::from_utf8(X.to_vec()).unwrap();
    assert!(streamed.contains("first") && streamed.contains(&body) && streamed.ends_with("last\r\n0\r\n\r\n"), "{streamed:.300}");
    // A switch after a wait, with bytes of the new protocol behind its head.
    clients[4]
        .write_all(format!("GET /upgrade HTTP/1.1\r\n{HOST}connection: upgrade\r\nupgrade: echo\r\n\r\nbehind").as_bytes())
        .await
        .unwrap();
    let switched = until(&mut clients[4], "behind").await;
    assert_eq!(statuses(&switched), [101], "{switched}");
    clients[4].write_all(b"and more").await.unwrap();
    assert_eq!(until(&mut clients[4], "and more").await, "and more");
    // What the requests kept is what came.
    let mut seen = kept.lock().unwrap().drain(..).collect::<Vec<_>>();
    seen.sort_by(|a, b| a.0.cmp(&b.0));
    let mut sent = (0..3).flat_map(|round| (0..8).map(move |at| (round, at))).collect::<Vec<_>>();
    sent.sort_by_key(|(round, at)| format!("/keep?{round}-{at}"));
    assert_eq!(seen.len(), sent.len());
    for ((uri, header), (round, at)) in seen.iter().zip(&sent) {
        assert_eq!(uri, &format!("/keep?{round}-{at}"));
        assert_eq!(header.as_bytes(), value(*round, *at).as_bytes(), "{uri}");
    }
    drop(seen);
    // With nothing held, each connection that waits for a request (all but the switched one)
    // frees both buffers after its last request, counted from when every earlier wait had freed
    // what it would: seven buffers of answers, and no more, and at least seven read buffers (a
    // wake that comes after the freeing, such as the clock's when it marked the connection
    // between the answer's flush and the read that found the mark, makes a read buffer for the
    // read it wakes and frees it again; a buffer of answers is made only for an answer).
    let since = quiet().await;
    for (at, client) in clients.iter_mut().enumerate().filter(|(at, _)| *at != 4) {
        client.write_all(GET.as_bytes()).await.unwrap();
        assert_eq!(statuses(&one(client).await), [200], "{at}");
    }
    past_the_mark(since, 7, 7).await;
    let freed = quiet().await;
    assert!(freed.0 >= since.0 + 7 && freed.1 == since.1 + 7, "freed {freed:?} since {since:?}");
    own.stop().await;
}

/// A connection frees its buffers only once its clock has marked it, and once a wait: with no
/// mark it keeps them however long it waits, and once a mark is set it frees both, once, and
/// makes them again for the next request, which is answered as before. The clock's own mark
/// (`crate::watch::FREE_AFTER` and a tick) is tested on a clock a test ticks
/// (`crate::watch::tests`), so nothing here depends on how long anything takes.
#[tokio::test]
async fn a_connection_frees_its_buffers_once_a_wait_and_only_once_marked() {
    use crate::h1::FREED;
    let mark = crate::watch::TestMark::new(None);
    // A tick of 10 ms (a tenth of the send timeout).
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "hi" }))))
        .send_timeout(Duration::from_millis(100))
        .test_free_after(mark);
    let own = Served::start(app, true).await;
    FREED.set((0, 0));
    // Waits on the buffers of answers, each made only for an answer, and freed once a wait: a
    // read buffer can be freed twice in a wait, where the clock marks the connection between the
    // answer's flush and the read that finds the mark, as its wake then makes one for the read it
    // wakes. At least as many read buffers are freed.
    let freed = |want: usize| async move {
        tokio::time::timeout(SOON, async {
            while FREED.get().1 != want {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("freed {:?}, not {want} buffers of answers", FREED.get()));
        assert!(FREED.get().0 >= want, "freed {:?}", FREED.get());
    };
    let mut client = TcpStream::connect(own.addr).await.unwrap();
    // With no mark, thirty ticks of waiting free nothing.
    client.write_all(GET.as_bytes()).await.unwrap();
    assert_eq!(statuses(&one(&mut client).await), [200]);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(FREED.get(), (0, 0));
    // A mark of nothing: freed at the next ticks, both buffers, once.
    mark.set(Some(Duration::ZERO));
    freed(1).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(FREED.get().1, 1, "once a wait: {:?}", FREED.get());
    // It comes back: answered, with both made again, and both freed again as it waits.
    client.write_all(GET.as_bytes()).await.unwrap();
    assert_eq!(statuses(&one(&mut client).await), [200]);
    freed(2).await;
    own.stop().await;
}

/// A server without a clock (neither the header timeout nor the send timeout set) never frees a
/// waiting connection's buffers, whatever the mark.
#[tokio::test]
async fn a_server_without_a_clock_never_frees_buffers() {
    use crate::h1::FREED;
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "hi" }))))
        .header_timeout(None)
        .send_timeout(None)
        .test_free_after(crate::watch::TestMark::new(Some(Duration::ZERO)));
    let own = Served::start(app, true).await;
    FREED.set((0, 0));
    let mut client = TcpStream::connect(own.addr).await.unwrap();
    for _ in 0..2 {
        client.write_all(GET.as_bytes()).await.unwrap();
        assert_eq!(statuses(&one(&mut client).await), [200]);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(FREED.get(), (0, 0));
    }
    own.stop().await;
}

/// A connection that has freed its buffers still waits for a request no longer than the header
/// timeout: the clock's wake to free them leaves its watch idle from the same time, and its next
/// read registers for the clock's wake again, which closes it at the timeout. The mark is set at
/// nothing, so the freeing comes a tick or two after the answer, and the timeout is long enough
/// that a stall of a second, of the test's thread or of the clock's, neither closes the connection
/// before it frees nor makes the close look early: times are counted from before the request, and
/// a clock thread that ran late before the answer's flush can bring the close sooner only by as
/// much as it was late.
#[tokio::test]
async fn a_connection_that_has_freed_its_buffers_closes_at_the_header_timeout() {
    use crate::h1::FREED;
    // A tick of 300 ms (a tenth of the header timeout): freed 300 to 600 ms after the answer,
    // closed 2.7 to 3.3 seconds after it.
    const HEADER: Duration = Duration::from_secs(3);
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "hi" }))))
        .header_timeout(HEADER)
        .test_free_after(crate::watch::TestMark::new(Some(Duration::ZERO)));
    let own = Served::start(app, true).await;
    FREED.set((0, 0));
    let mut client = TcpStream::connect(own.addr).await.unwrap();
    let sent = std::time::Instant::now();
    client.write_all(GET.as_bytes()).await.unwrap();
    assert_eq!(statuses(&one(&mut client).await), [200]);
    // On its buffer of answers, freed once a wait (a read buffer can be freed twice, as in
    // `a_connection_frees_its_buffers_once_a_wait_and_only_once_marked`).
    tokio::time::timeout(SOON, async {
        while FREED.get().1 != 1 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("freed by the waiting connection: {:?}", FREED.get()));
    assert!(FREED.get().0 >= 1, "freed {:?}", FREED.get());
    let freed = sent.elapsed();
    // Then the server closes it, at the timeout and not at the wake that freed its buffers.
    let mut buf = [0; 64];
    let read = tokio::time::timeout(2 * SOON, client.read(&mut buf)).await.expect("closed at the header timeout");
    assert!(matches!(read, Ok(0) | Err(_)), "{read:?}");
    let closed = sent.elapsed();
    assert!(closed >= HEADER / 2 && closed > freed, "freed {freed:?}, closed {closed:?} after the request");
    own.stop().await;
}

/// A connection that waits past the mark with part of a head frees its buffer of answers and keeps
/// its read buffer, which holds that part; the rest of the head is read behind it, and the answer
/// makes a buffer of answers again. The part comes with the request before it, so the connection
/// holds it from the start of its wait.
#[tokio::test]
async fn a_connection_with_part_of_a_head_frees_only_its_buffer_of_answers() {
    use crate::h1::FREED;
    // A tick of 20 ms (a tenth of the send timeout) and a mark of nothing, so freed 20 to 40 ms idle.
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "hi" }))))
        .send_timeout(Duration::from_millis(200))
        .test_free_after(crate::watch::TestMark::new(Some(Duration::ZERO)));
    let own = Served::start(app, true).await;
    FREED.set((0, 0));
    let mut client = TcpStream::connect(own.addr).await.unwrap();
    client.write_all(format!("{GET}GET / HT").as_bytes()).await.unwrap();
    assert_eq!(statuses(&one(&mut client).await), [200]);
    // On its buffer of answers; its read buffer, which holds the part, is never freed.
    tokio::time::timeout(SOON, async {
        while FREED.get().1 != 1 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("freed by the connection with part of a head: {:?}", FREED.get()));
    assert_eq!(FREED.get(), (0, 1));
    // Thirty ticks on, it still keeps the part, and its read buffer with it.
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(FREED.get(), (0, 1));
    client.write_all(format!("TP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
    assert!(one(&mut client).await.ends_with("\r\n\r\nhi"));
    own.stop().await;
}

/// A client sends heads that grow the first buffer past what a waiting connection keeps but fit
/// hyper's first read. Sent one at a time after the first, each is read and parsed once, in a read
/// buffer that is not moved for it, as hyper reads one. (From a first read's room each took three
/// reads, two moves and three parses from its first byte.)
#[tokio::test]
async fn repeated_cookie_heads_are_parsed_once_after_the_first_read_grows() {
    use crate::h1::{FIRST, HELD, KEPT_READ, MOVED, PARSED};
    let own = Served::start(App::new(Routes::from(Table::new().route("/", get(|| async { "hi" })))), true).await;
    let mut client = TcpStream::connect(own.addr).await.unwrap();
    let long = format!("GET / HTTP/1.1\r\n{HOST}cookie: {}\r\n\r\n", "a=1; ".repeat(1_300));
    assert!((FIRST..KEPT_READ).contains(&long.len()), "{}", long.len());
    HELD.set(0);
    client.write_all(long.as_bytes()).await.unwrap();
    assert_eq!(statuses(&one(&mut client).await), [200]);
    // The first grew the read buffer past what a waiting connection keeps.
    assert!(HELD.get() > KEPT_READ, "the read buffer grew to {}", HELD.get());
    PARSED.set(0);
    MOVED.set((0, 0));
    for _ in 0..8 {
        client.write_all(long.as_bytes()).await.unwrap();
        assert_eq!(statuses(&one(&mut client).await), [200]);
    }
    assert_eq!((PARSED.get(), MOVED.get()), (8, (0, 0)), "parses, and moves with the bytes moved");
    own.stop().await;
}

/// The same for heads longer than hyper's first read (8 KiB), as HttpArena's `redos-headers`
/// sends them: after the first, each is read whole in one read and parsed once, with no move,
/// as hyper's read buffer, grown by the first, reads it. (Restarting at 8 KiB, each took two
/// reads, a move and two parses.) A shorter head after them is still answered and gives the room
/// back to a first read's when the connection next waits. Over a pipe of 64 KiB, so each head is
/// all there, in one write, before the server reads any of it, as a socket need not deliver it.
#[tokio::test]
async fn heads_longer_than_hypers_first_read_are_parsed_once_after_the_first() {
    use crate::h1::{HELD, KEPT_READ, MOVED, PARSED};
    /// Writes `head` and reads its answer, whose body is `hi`.
    async fn one(client: &mut tokio::io::DuplexStream, head: &str) -> String {
        client.write_all(head.as_bytes()).await.unwrap();
        let mut got = Vec::new();
        tokio::time::timeout(SOON, async {
            while !got.ends_with(b"\r\n\r\nhi") {
                let mut piece = [0; 1024];
                let read = client.read(&mut piece).await.unwrap();
                assert!(read > 0, "closed after {:?}", String::from_utf8_lossy(&got));
                got.extend_from_slice(&piece[..read]);
            }
        })
        .await
        .expect("an answer");
        String::from_utf8(got).unwrap()
    }
    let (mut client, server) = tokio::io::duplex(64 * 1024);
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "hi" }))));
    super::h1_fuzz::serve_app(app, true, 32 * 1024).send(server).unwrap();
    let run = "a".repeat(4_000);
    let ranges = vec!["0-0"; 1_000].join(",");
    let long = format!(
        "GET / HTTP/1.1\r\n{HOST}accept: text/html,{run} ;q=0\r\ncontent-disposition: form-data; name=\"x\"; filename=\"{run}\r\nrange: bytes={ranges}\r\nconnection: keep-alive\r\n\r\n"
    );
    assert!((KEPT_READ + 1..16_384).contains(&long.len()), "{}", long.len());
    HELD.set(0);
    assert_eq!(statuses(&one(&mut client, &long).await), [200]);
    assert!(HELD.get() > KEPT_READ, "the read buffer grew to {}", HELD.get());
    PARSED.set(0);
    MOVED.set((0, 0));
    for _ in 0..8 {
        assert_eq!(statuses(&one(&mut client, &long).await), [200]);
    }
    assert_eq!((PARSED.get(), MOVED.get()), (8, (0, 0)), "parses, and moves with the bytes moved");
    assert_eq!(statuses(&one(&mut client, &format!("GET / HTTP/1.1\r\n{HOST}\r\n")).await), [200]);
}

/// A head can exceed the first read without growing past what an empty wait keeps. The next
/// head starts in the space left by the first, even when that means another read and move.
#[tokio::test]
async fn intermediate_heads_reuse_space_left_in_the_first_read_buffer() {
    use crate::h1::{Inbox, FIRST, MOVED};
    let mut inbox = Inbox::new();
    let head = [b'h'; 3_000];
    for (room, reads) in [(0, [FIRST, 440]), (5_888 - head.len(), [2_888, 112])] {
        assert_eq!(inbox.room(), room);
        let mut sent = &head[..];
        MOVED.set((0, 0));
        for expected in reads {
            let read = std::future::poll_fn(|cx| inbox.poll_fill(&mut sent, cx, usize::MAX)).await.unwrap();
            assert_eq!(read, expected);
        }
        assert_eq!(MOVED.get(), (1, reads[0]));
        assert_eq!(&inbox.take_head(head.len())[..], &head);
        inbox.settle();
    }
}

#[tokio::test]
async fn one_byte_after_a_long_head_keeps_the_larger_first_read_while_waiting() {
    use crate::h1::{Inbox, FIRST};
    async fn paused_room(mut inbox: Inbox) -> usize {
        let mut next = &b"G"[..];
        assert_eq!(std::future::poll_fn(|cx| inbox.poll_fill(&mut next, cx, usize::MAX)).await.unwrap(), 1);
        inbox.settle();
        inbox.room()
    }
    assert_eq!(paused_room(Inbox::new()).await, FIRST);
    let mut inbox = Inbox::new();
    let head = [b'h'; 6_500];
    let mut sent = &head[..];
    while !sent.is_empty() {
        std::future::poll_fn(|cx| inbox.poll_fill(&mut sent, cx, usize::MAX)).await.unwrap();
    }
    drop(inbox.take_head(head.len()));
    inbox.settle();
    assert_eq!(inbox.room(), 0);
    assert_eq!(paused_room(inbox).await, 8_192);
    // A head longer than 8 KiB is held in the power of two that holds it, up to `READ_MOST`.
    for (length, room) in [(8_192, 8_192), (8_193, 16_384), (12_050, 16_384), (16_384, 16_384), (300_000, 262_144)] {
        let mut inbox = Inbox::new();
        let head = vec![b'h'; length];
        let mut sent = &head[..];
        while !sent.is_empty() {
            std::future::poll_fn(|cx| inbox.poll_fill(&mut sent, cx, usize::MAX)).await.unwrap();
        }
        drop(inbox.take_head(length));
        inbox.settle();
        assert_eq!(inbox.room(), 0, "{length}");
        assert_eq!(paused_room(inbox).await, room, "{length}");
    }
    // And no larger than the head limit leaves.
    let mut inbox = Inbox::new();
    let head = [b'h'; 9_000];
    let mut sent = &head[..];
    while !sent.is_empty() {
        std::future::poll_fn(|cx| inbox.poll_fill(&mut sent, cx, 10_000)).await.unwrap();
    }
    drop(inbox.take_head(head.len()));
    inbox.settle();
    let mut next = &b"G"[..];
    assert_eq!(std::future::poll_fn(|cx| inbox.poll_fill(&mut next, cx, 10_000)).await.unwrap(), 1);
    assert_eq!(inbox.room(), 10_000);
}

/// Once a buffer grows past what an empty wait keeps, the larger first read lasts while the
/// heads stay long, through a pipeline of them and a body that grew the buffer. An empty wait
/// releases the allocation; a wait partway through the next head does not.
#[tokio::test]
async fn the_read_room_after_a_long_head_lasts_while_the_heads_stay_long() {
    use crate::h1::{Inbox, FIRST};
    /// Reads `sent` into `inbox` until it holds `length` bytes, the size of each read.
    async fn fill(inbox: &mut Inbox, sent: &mut &[u8], length: usize) -> Vec<usize> {
        let mut reads = Vec::new();
        while inbox.len() < length {
            reads.push(std::future::poll_fn(|cx| inbox.poll_fill(sent, cx, usize::MAX)).await.unwrap());
        }
        reads
    }
    /// Takes heads of these lengths, each dropped as a request's are when it is answered, and
    /// waits for the next request.
    fn answer(inbox: &mut Inbox, heads: &[usize]) {
        for &length in heads {
            drop(inbox.take_head(length));
        }
        inbox.settle();
    }
    /// Takes the body `sent` behind a head, in the pieces it is read in.
    async fn body(inbox: &mut Inbox, mut sent: &[u8]) {
        while !sent.is_empty() {
            fill(inbox, &mut sent, 1).await;
            drop(inbox.take(inbox.len()));
        }
    }
    let (long, short) = (6_500, 300);
    let (bytes, payload) = (vec![b'h'; 4 * long], vec![b'b'; 100_000]);
    // A connection's first long head grows the buffer past what a waiting connection keeps, which
    // is given up when it waits.
    let mut inbox = Inbox::new();
    assert_eq!(fill(&mut inbox, &mut &bytes[..long], long).await, [FIRST, 3_328, 612]);
    answer(&mut inbox, &[long]);
    assert_eq!(inbox.room(), 0, "given up");
    // The next long head is read whole, and its allocation is given up when the connection waits.
    for _ in 0..3 {
        assert_eq!(fill(&mut inbox, &mut &bytes[..long], long).await, [long]);
        answer(&mut inbox, &[long]);
        assert_eq!(inbox.room(), 0, "given up after a long head");
    }
    // A short head is offered that room too; the next read after it is a first read's.
    assert_eq!(fill(&mut inbox, &mut &bytes[..short], short).await, [short]);
    answer(&mut inbox, &[short]);
    assert_eq!(inbox.room(), 0, "given up after a short head");
    assert_eq!(fill(&mut inbox, &mut &bytes[..long], long).await[0], FIRST);
    answer(&mut inbox, &[long]);
    // A pipeline of long heads keeps the room while it ends with one, and gives it up when it ends
    // with a short one.
    for (heads, raised) in [(&[long, long][..], true), (&[long, long, short][..], false), (&[long, short, long][..], true)] {
        // From the room a long head leaves.
        fill(&mut inbox, &mut &bytes[..long], long).await;
        answer(&mut inbox, &[long]);
        let total = heads.iter().sum();
        fill(&mut inbox, &mut &bytes[..total], total).await;
        answer(&mut inbox, heads);
        let first = fill(&mut inbox, &mut &bytes[..long], long).await[0];
        assert_eq!(first, if raised { long } else { FIRST }, "{heads:?}");
        answer(&mut inbox, &[long]);
    }
    // A body that grows the buffer behind a head: the room follows the head it came behind.
    for (head, raised) in [(long, true), (short, false)] {
        fill(&mut inbox, &mut &bytes[..head], head).await;
        drop(inbox.take_head(head));
        body(&mut inbox, &payload).await;
        inbox.settle();
        assert_eq!(inbox.room(), 0, "a grown buffer is given up behind a {head}-byte head");
        let first = fill(&mut inbox, &mut &bytes[..long], long).await[0];
        assert_eq!(first, if raised { long } else { FIRST }, "behind a {head}-byte head");
        answer(&mut inbox, &[long]);
    }
}

/// A connection whose heads are longer than a first read answers as hyper's does whatever comes
/// after them: pipelines of long heads and short ones, a body that grows the read buffer behind a
/// long head and behind a short one, short heads again, and last a long head with a byte no value
/// may have past a first read's room and inside hyper's first read, which both refuse alike and
/// close on. Each write waits for the answers to the one before it.
#[tokio::test]
async fn a_connection_after_long_heads_answers_as_hypers() {
    use crate::h1::{FIRST, KEPT_READ};
    let cookie = format!("cookie: {}\r\n", "a=1; ".repeat(1_300));
    let long = |path: &str| format!("GET {path} HTTP/1.1\r\n{HOST}{cookie}\r\n");
    let short = |path: &str| format!("GET {path} HTTP/1.1\r\n{HOST}\r\n");
    let post = |extra: &str| format!("POST /read HTTP/1.1\r\n{HOST}{extra}content-length: 100000\r\n\r\n{}", "b".repeat(100_000));
    let steps = [
        (long("/"), 1),
        (long("/json") + &long("/") + &short("/json"), 3),
        (long("/"), 1),
        (long("/") + &long("/json"), 2),
        (short("/") + &long("/json"), 2),
        (post(&cookie), 1),
        (long("/"), 1),
        (post(""), 1),
        (long("/"), 1),
        (short("/json"), 1),
        (long("/"), 1),
    ];
    let mut refused = long("/").into_bytes();
    let at = 4_000;
    assert!(refused[at - 8..at + 8].iter().all(|byte| b"a=1; ".contains(byte)), "inside the cookie's value");
    assert!(FIRST < at && at < KEPT_READ);
    refused[at] = 0;
    let mut answers = Vec::new();
    for own in BOTH {
        let served = Served::start(App::new(routes()), own).await;
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        let mut got = Vec::new();
        for (step, count) in &steps {
            client.write_all(step.as_bytes()).await.unwrap();
            let answer = several(&mut client, *count).await;
            assert_eq!(statuses(&answer), vec![200; *count], "own: {own}: {step:.40}");
            got.push(dateless(&answer));
        }
        client.write_all(&refused).await.unwrap();
        let (answer, closed) = read(&mut client, SOON).await;
        assert!(closed && statuses(&answer) == [400], "own: {own}: {answer}");
        got.push(dateless(&answer));
        answers.push(got);
        served.stop().await;
    }
    assert_eq!(answers[0], answers[1]);
}

/// The same with heads longer than hyper's first read (8 KiB), which the connection reads in one
/// read after the first: pipelines of them with long and short heads, a body behind one, short
/// heads again, and last one with a byte no value may have past 8 KiB, inside the room the heads
/// before it left, which both refuse alike and close on.
#[tokio::test]
async fn a_connection_after_heads_longer_than_hypers_first_read_answers_as_hypers() {
    use crate::h1::KEPT_READ;
    let cookie = format!("cookie: {}\r\n", "a=1; ".repeat(1_300));
    let longer = format!("cookie: {}\r\n", "a=1; ".repeat(2_400));
    let long = |path: &str| format!("GET {path} HTTP/1.1\r\n{HOST}{cookie}\r\n");
    let longest = |path: &str| format!("GET {path} HTTP/1.1\r\n{HOST}{longer}\r\n");
    let short = |path: &str| format!("GET {path} HTTP/1.1\r\n{HOST}\r\n");
    let post = |extra: &str| format!("POST /read HTTP/1.1\r\n{HOST}{extra}content-length: 100000\r\n\r\n{}", "b".repeat(100_000));
    assert!(longest("/").len() > KEPT_READ && longest("/").len() < 16_384);
    let steps = [
        (longest("/"), 1),
        (longest("/"), 1),
        (longest("/json") + &longest("/") + &short("/json"), 3),
        (longest("/"), 1),
        (long("/") + &longest("/json"), 2),
        (longest("/") + &long("/json"), 2),
        (short("/") + &longest("/json"), 2),
        (post(&longer), 1),
        (longest("/"), 1),
        (post(""), 1),
        (short("/json"), 1),
        (longest("/"), 1),
    ];
    let mut refused = longest("/").into_bytes();
    let at = 10_000;
    assert!(refused[at - 8..at + 8].iter().all(|byte| b"a=1; ".contains(byte)), "inside the cookie's value");
    refused[at] = 0;
    let mut answers = Vec::new();
    for own in BOTH {
        let served = Served::start(App::new(routes()), own).await;
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        let mut got = Vec::new();
        for (step, count) in &steps {
            client.write_all(step.as_bytes()).await.unwrap();
            let answer = several(&mut client, *count).await;
            assert_eq!(statuses(&answer), vec![200; *count], "own: {own}: {step:.40}");
            got.push(dateless(&answer));
        }
        client.write_all(&refused).await.unwrap();
        let (answer, closed) = read(&mut client, SOON).await;
        assert!(closed && statuses(&answer) == [400], "own: {own}: {answer}");
        got.push(dateless(&answer));
        answers.push(got);
        served.stop().await;
    }
    assert_eq!(answers[0], answers[1]);
}

/// A read buffer that grew is freed when its connection waits for a request, however little of
/// its room is left behind what was taken of it: a waiting connection keeps none whose
/// allocation is larger than the bound. Input of every length up to 1.3 MB, read as fast as the
/// buffer offers room, with each piece dropped as it is taken or held until the next is.
#[tokio::test]
async fn a_read_buffer_that_grew_is_not_kept_while_its_connection_waits() {
    use crate::h1::{Inbox, FIRST, KEPT_READ};
    let sent = vec![b'b'; 1_300_000];
    let (mut kept, mut grew) = (0, 0);
    for holds in [false, true] {
        for length in (1..sent.len()).step_by(1_499).chain(1..3 * FIRST) {
            let (mut inbox, mut from, mut held) = (Inbox::new(), &sent[..length], None);
            loop {
                let read = std::future::poll_fn(|cx| inbox.poll_fill(&mut from, cx, usize::MAX)).await.unwrap();
                if read == 0 {
                    break;
                }
                grew += usize::from(read > KEPT_READ);
                let piece = inbox.take(inbox.len());
                held = holds.then_some(piece);
            }
            inbox.settle();
            // What was held of it is dropped: the allocation is the buffer's alone.
            drop(held);
            assert!(!inbox.larger_than(KEPT_READ), "{length} bytes read, held: {holds}: {}", inbox.room());
            kept += usize::from(inbox.room() > 0);
        }
    }
    assert!(kept > 2_000 && grew > 1_000, "{kept} buffers kept, {grew} reads past the bound");
}

/// A head that does not end is read in a buffer that grows to the app's limit for a head and
/// not past it, whatever the limit and however fast the bytes come: a megabyte of one header
/// line is held 32 KB at most before it is refused, as hyper holds it.
#[tokio::test]
async fn a_head_that_does_not_end_is_read_in_a_buffer_no_larger_than_the_limit() {
    use crate::h1::{Inbox, HELD};
    let sent = vec![b'h'; 2_000_000];
    for limit in [1usize, 300, 2_048, 5_000, 8_192, 32 * 1024, 40_000, 512 * 1024] {
        let (mut inbox, mut from, mut reads) = (Inbox::new(), &sent[..], 0);
        while inbox.len() < limit {
            let read = std::future::poll_fn(|cx| inbox.poll_fill(&mut from, cx, limit)).await.unwrap();
            assert!(read > 0 && inbox.len() <= limit && inbox.room() <= limit, "limit {limit}: {}", inbox.room());
            reads += 1;
        }
        // Each read is offered twice what the one before filled.
        assert!(reads <= 2 + limit.ilog2(), "limit {limit}: {reads} reads");
    }
    // Over a socket, with the limit an app has unless it sets one.
    let own = Served::start(App::new(Routes::from(Table::new().route("/", get(|| async { "hi" })))), true).await;
    HELD.set(0);
    let (mut reading, mut writing) = TcpStream::connect(own.addr).await.unwrap().into_split();
    let bomb = format!("GET / HTTP/1.1\r\n{HOST}x-long: {}", "v".repeat(1 << 20));
    let sending = tokio::spawn(async move {
        let _ = writing.write_all(bomb.as_bytes()).await;
    });
    // Until the server closes, or resets with the rest of the megabyte unread.
    let mut got = Vec::new();
    let closed = tokio::time::timeout(SOON, reading.read_to_end(&mut got)).await;
    sending.abort();
    let got = String::from_utf8_lossy(&got);
    assert!(closed.is_ok() && statuses(&got) == [431], "{closed:?}: {got}");
    assert!(HELD.get() <= 32 * 1024, "the read buffer grew to {}", HELD.get());
    own.stop().await;
}

/// A head exactly at the app's limit shares the whole read allocation. A look behind it gets
/// at most a read of its own; a head a byte shorter leaves room to look without allocating.
#[tokio::test(start_paused = true)]
async fn the_look_behind_a_head_as_long_as_the_limit_is_given_a_reads_room() {
    use crate::h1::{HELD, KEPT_READ, LOOKED};
    use std::task::Poll;
    /// Gives a read all it has room for, and waits at the end of what its client sent (the
    /// client stays, and sends no more). Takes every write whole.
    struct Full {
        sent: Vec<u8>,
        read: usize,
        answered: Arc<std::sync::Mutex<Vec<u8>>>,
    }
    impl tokio::io::AsyncRead for Full {
        fn poll_read(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            buf: &mut tokio::io::ReadBuf<'_>,
        ) -> Poll<std::io::Result<()>> {
            let this = self.get_mut();
            if this.read == this.sent.len() {
                return Poll::Pending;
            }
            let give = (this.sent.len() - this.read).min(buf.remaining());
            buf.put_slice(&this.sent[this.read..this.read + give]);
            this.read += give;
            Poll::Ready(Ok(()))
        }
    }
    impl tokio::io::AsyncWrite for Full {
        fn poll_write(
            self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
            buf: &[u8],
        ) -> Poll<std::io::Result<usize>> {
            self.answered.lock().unwrap().extend_from_slice(buf);
            Poll::Ready(Ok(buf.len()))
        }
        fn poll_flush(self: std::pin::Pin<&mut Self>, _: &mut std::task::Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }
        fn poll_shutdown(self: std::pin::Pin<&mut Self>, _: &mut std::task::Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }
    for limit in [700, crate::app::REQUEST_HEAD, 512 * 1024] {
        for shorter in [0, 1] {
            let rest = format!("GET / HTTP/1.1\r\n{HOST}x-long: \r\n\r\n").len();
            let head = format!("GET / HTTP/1.1\r\n{HOST}x-long: {}\r\n\r\n", "v".repeat(limit - shorter - rest));
            assert_eq!(head.len(), limit - shorter);
            let answered = Arc::new(std::sync::Mutex::new(Vec::new()));
            let io = Full { sent: head.into_bytes(), read: 0, answered: answered.clone() };
            let (ending, handled) = (AtomicBool::new(false), Arc::new(AtomicUsize::new(0)));
            HELD.set(0);
            LOOKED.set(0);
            let serving = crate::h1::serve(io, Hi(handled.clone()), OwnHttp1 { head: limit, ..HTTP }, None, false, &ending);
            // The connection waits for its client's next request, which does not come.
            assert!(tokio::time::timeout(Duration::from_secs(1), serving).await.is_err());
            let answered = String::from_utf8_lossy(&answered.lock().unwrap()).into_owned();
            let name = format!("a limit of {limit}, a head of {}", limit - shorter);
            assert!(handled.load(SeqCst) == 1 && statuses(&answered) == [200], "{name}: {answered}");
            assert!(HELD.get() <= limit.max(KEPT_READ), "{name}: the read buffer had room for {}", HELD.get());
            assert!(LOOKED.get() <= KEPT_READ, "{name}: a buffer of {} was made for the look", LOOKED.get());
            assert_eq!(LOOKED.get() > 0, shorter == 0, "{name}: whether a buffer was made for the look");
            if limit < KEPT_READ {
                assert_eq!((HELD.get(), LOOKED.get()), if shorter == 0 { (4_096, 4_096) } else { (limit, 0) }, "{name}");
            }
        }
    }
}

/// The future a connection is served in is held by every connection from when it is accepted, so
/// its size is a connection's idle memory. A bound, so that a local held across a wait by
/// mistake shows here.
#[tokio::test]
async fn the_future_a_connection_is_served_in_is_small() {
    crate::h1::SERVE.set(0);
    let own = Served::start(App::new(routes()), true).await;
    let got = own.closed(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n")).await;
    assert_eq!(statuses(&got), [200]);
    let size = crate::h1::SERVE.get();
    eprintln!("own HTTP/1.1 connection future: {size} bytes");
    // Leave 16 bytes above the measured 720-byte debug layout on Linux x86-64.
    let limit = if cfg!(all(target_os = "linux", target_arch = "x86_64")) { 736 } else { 1_024 };
    assert!((1..=limit).contains(&size), "{size} bytes");
    own.stop().await;
}

/// A stream as large as a TLS library's connection (tokio-rustls 0.26's server stream is 1,216
/// bytes on x86-64 Linux), for the size of a wrapped connection's task.
struct Wide {
    io: TcpStream,
    _state: [u64; 148],
}

impl AsyncRead for Wide {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.io).poll_read(cx, buf)
    }
}

impl AsyncWrite for Wide {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut self.io).poll_write(cx, buf)
    }

    fn poll_flush(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.io).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.io).poll_shutdown(cx)
    }
}

/// A step that holds its stream across a wait, as a TLS handshake holds its connection.
async fn widen(io: TcpStream) -> Result<Wide, std::convert::Infallible> {
    let wide = Wide { io, _state: [0; 148] };
    tokio::task::yield_now().await;
    Ok(wide)
}

/// [`widen`] for `serve_wrapped_with`, with a value learned in the step.
async fn widen_with(io: TcpStream) -> Result<(Wide, u8), std::convert::Infallible> {
    widen(io).await.map(|wide| (wide, 1))
}

/// The size of the task of a connection served by `serve`, given a listener, a service and the
/// future that stops it, after one request.
async fn task_size<S, F>(serve: S) -> usize
where
    S: FnOnce(tokio::net::TcpListener, Answers, tokio::sync::oneshot::Receiver<()>) -> F,
    F: std::future::Future<Output = std::io::Result<()>> + Send + 'static,
{
    crate::h1::TASK.set(0);
    crate::h1::SPAWNED.set(0);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(serve(listener, tower::service_fn(answer as fn(_) -> _), stopped));
    let mut client = TcpStream::connect(addr).await.unwrap();
    client.write_all(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n").as_bytes()).await.unwrap();
    let (got, closed) = read(&mut client, SOON).await;
    assert!(closed && statuses(&got) == [200], "{got}");
    let _ = stop.send(());
    tokio::time::timeout(SOON, server).await.expect("shutdown ends").unwrap().unwrap();
    crate::h1::TASK.get()
}

/// The service [`task_size`] serves: every request answered `ok`.
type Answers = tower::util::ServiceFn<
    fn(crate::handler::Request) -> std::future::Ready<Result<crate::response::Response, std::convert::Infallible>>,
>;

fn answer(_: crate::handler::Request) -> std::future::Ready<Result<crate::response::Response, std::convert::Infallible>> {
    std::future::ready(Ok(crate::response::Response::new("ok".into())))
}

/// A connection's task is held by every connection from when it is accepted, so its size is part
/// of a held connection's memory. A wrapping step's state (a handshake holds a whole TLS
/// connection) and the connection served on the IO it gives are never alive together, so the task
/// has room for the larger of them, not for both: a wider stream makes the task wider by as much
/// as the stream, once. Each of `Server::serve_wrapped` and `Server::serve_wrapped_with` is
/// measured as it adapts the app's step, with a step that gives the TCP stream and one that gives
/// a wider stream, and so is each of the free `serve_wrapped` and `serve_wrapped_with` through
/// what serves for it (`run_wrapped` and `run_wrapped_with`), with a stop of the test's: the free
/// functions stop only on the process's shutdown, which a test in this binary asks for and
/// nothing takes back.
#[tokio::test]
async fn a_wrapped_connection_task_has_room_for_its_stream_once() {
    let wider = std::mem::size_of::<Wide>() - std::mem::size_of::<TcpStream>();
    let stops = |stopped: tokio::sync::oneshot::Receiver<()>| async {
        let _ = stopped.await;
    };
    // A plain listener's connections take no turns at a step, and their task has no room for one.
    let plain =
        task_size(|listener, service, stopped| crate::Server::default().serve_on(vec![listener], service, stops(stopped))).await;
    let tcp = task_size(|listener, service, stopped| {
        crate::Server::default().serve_wrapped(
            vec![listener],
            |io| std::future::ready(Ok::<_, std::convert::Infallible>(io)),
            service,
            stops(stopped),
        )
    })
    .await;
    let wide = task_size(|listener, service, stopped| {
        crate::Server::default().serve_wrapped(vec![listener], widen, service, stops(stopped))
    })
    .await;
    let tcp_with = task_size(|listener, service, stopped| {
        crate::Server::default().serve_wrapped_with(
            vec![listener],
            |io| std::future::ready(Ok::<_, std::convert::Infallible>((io, 1u8))),
            service,
            stops(stopped),
        )
    })
    .await;
    let wide_with = task_size(|listener, service, stopped| {
        crate::Server::default().serve_wrapped_with(vec![listener], widen_with, service, stops(stopped))
    })
    .await;
    let app = || App::new(Routes::from(Table::new().route("/", get(|| async { "ok" }))));
    let free = task_size(|listener, _, stopped| {
        crate::app::run_wrapped(
            vec![listener],
            |io| std::future::ready(Ok::<_, std::convert::Infallible>(io)),
            app(),
            stops(stopped),
        )
    })
    .await;
    let free_wide = task_size(|listener, _, stopped| crate::app::run_wrapped(vec![listener], widen, app(), stops(stopped))).await;
    let free_with = task_size(|listener, _, stopped| {
        crate::app::run_wrapped_with(
            vec![listener],
            |io| std::future::ready(Ok::<_, std::convert::Infallible>((io, 1u8))),
            app(),
            stops(stopped),
        )
    })
    .await;
    let free_wide_with =
        task_size(|listener, _, stopped| crate::app::run_wrapped_with(vec![listener], widen_with, app(), stops(stopped))).await;
    eprintln!(
        "connection task: Server::serve_on {plain} bytes; Server::serve_wrapped {tcp} bytes over TCP, {wide} over a stream {wider} bytes wider; Server::serve_wrapped_with {tcp_with} and {wide_with}; serve_wrapped {free} and {free_wide}; serve_wrapped_with {free_with} and {free_wide_with}"
    );
    assert!(plain > 0 && plain <= tcp, "a plain connection's task is {plain} bytes, a wrapped one's {tcp}");
    for (name, tcp, wide) in [
        ("Server::serve_wrapped", tcp, wide),
        ("Server::serve_wrapped_with", tcp_with, wide_with),
        ("serve_wrapped", free, free_wide),
        ("serve_wrapped_with", free_with, free_wide_with),
    ] {
        assert!(tcp > 0 && wide > tcp && wide - tcp <= wider + 64, "{name}: {tcp} bytes over TCP, {wide} over the wider stream");
    }
}

/// A connection's task is boxed before it is spawned where the box takes less room, so the
/// runtime is handed a pointer to it. Handed the task itself, tokio moves it whole into the
/// task's cell and, as the task ends, writes a stage as large over it three times: a connection
/// opened for one request paid for those copies, over a thousand bytes each. A box is a second
/// block beside the runtime's cell, though, and the two take less room than the cell with the
/// task in it only for a task just under one of the allocator's size classes
/// (`less_room_boxed`). The sizes below lie each side of those edges, and three were measured
/// with jemalloc over 5,000 held connections: a task of 1,144 bytes held 128 more a connection
/// boxed, one of 992 holds 128 fewer, and the task of a tokio-rustls connection (about 2,200)
/// held 128 more. A task is handed over as a pointer or whole by its size alone, and so is a
/// served connection's, with a step that gives the TCP stream and with one that gives a wider
/// stream.
#[tokio::test]
async fn a_connection_task_is_boxed_where_the_box_takes_less_room() {
    use std::task::{Context, Poll};
    if !cfg!(any(target_arch = "x86_64", target_arch = "aarch64")) {
        return;
    }
    for (task, boxed) in [
        (896, false),
        (920, false),
        (921, true),
        (992, true),
        (1_024, true),
        (1_025, false),
        (1_144, false),
        (1_176, false),
        (1_177, true),
        (2_048, true),
        (2_049, false),
        (2_200, false),
        (2_456, false),
        (2_457, true),
    ] {
        assert_eq!(crate::app::less_room_boxed(task), boxed, "a task of {task} bytes");
    }
    /// A task of `N` bytes that ends at once.
    struct Of<const N: usize>([u8; N]);
    impl<const N: usize> std::future::Future for Of<N> {
        type Output = ();
        fn poll(self: std::pin::Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
            let _ = self.0;
            Poll::Ready(())
        }
    }
    let pointer = std::mem::size_of::<usize>();
    crate::h1::SPAWNED.set(0);
    crate::app::spawn_task(Of([0; 992]));
    assert_eq!(crate::h1::SPAWNED.get(), pointer, "a task of 992 bytes is handed over as a pointer");
    crate::h1::SPAWNED.set(0);
    crate::app::spawn_task(Of([0; 2_200]));
    assert_eq!(crate::h1::SPAWNED.get(), 2_200, "a task of 2,200 bytes is handed over whole");

    let task = task_size(|listener, service, stopped| {
        crate::Server::default().serve_wrapped(
            vec![listener],
            |io| std::future::ready(Ok::<_, std::convert::Infallible>(io)),
            service,
            async {
                let _ = stopped.await;
            },
        )
    })
    .await;
    let spawned = crate::h1::SPAWNED.get();
    let wide = task_size(|listener, service, stopped| {
        crate::Server::default().serve_wrapped(vec![listener], widen, service, async {
            let _ = stopped.await;
        })
    })
    .await;
    let spawned_wide = crate::h1::SPAWNED.get();
    eprintln!("connection task: {task} bytes, spawned as {spawned}; over a wider stream {wide}, spawned as {spawned_wide}");
    for (task, spawned) in [(task, spawned), (wide, spawned_wide)] {
        let handed = if crate::app::less_room_boxed(task) { pointer } else { task };
        assert_eq!(spawned, handed, "the runtime was handed {spawned} bytes for a task of {task}");
    }
}

/// The task of a connection served with no step (`serve`, `serve_on`) is at most 1,024 bytes
/// where it is optimized, on x86-64 Linux, and is boxed there. 1,024 is a size class of the
/// allocator (jemalloc's next is 1,280), and the cell the runtime keeps for a boxed task is 128
/// bytes whatever the task's size: at 1,024 bytes or under, the two blocks take 1,152 for a held
/// connection where the cell with the task in it took 1,280. A byte over, they would take 1,408,
/// 128 more a held connection, so `spawn_task` would hand the task over whole again and every
/// connection would pay for the copies of its task as it ends. The bound is met with nothing
/// to spare: this build has Tokio's multi-thread runtime compiled in, as an app that asks for
/// that feature has, and each handle to the runtime that a socket and a timer keep is then 16
/// bytes, not 8. The task read 1,024 bytes here and in such an app, and 992 in one with the
/// current-thread runtime alone (`bench/request-cost`'s probe), both with `-Zprint-type-sizes`.
/// Where it is not optimized the bound is that build's own, so that a local held across a wait
/// by mistake shows there too.
#[tokio::test]
async fn a_connection_task_fits_a_block_of_1024_bytes() {
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "ok" }))));
    let task = task_size(|listener, _, stopped| {
        crate::app::run(vec![listener], crate::app::plain, app, async {
            let _ = stopped.await;
        })
    })
    .await;
    let spawned = crate::h1::SPAWNED.get();
    eprintln!("connection task with no step: {task} bytes, spawned as {spawned}");
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return;
    }
    // Unoptimized, 16 bytes above the 1,040-byte layout measured on Linux x86-64.
    let limit = if cfg!(debug_assertions) { 1_056 } else { 1_024 };
    assert!(
        (1..=limit).contains(&task),
        "the task of a connection with no step is {task} bytes, over {limit}. Optimized, the limit is 1,024 because that is \
         a size class of the allocator (jemalloc's next is 1,280) and the runtime's cell for a boxed task is 128 bytes: at \
         1,024 or under, cell and box take 1,152 bytes for a held connection where the cell with the task in it took 1,280. \
         Over it they would take 1,408, 128 bytes more for every held connection, so the task is handed over whole again \
         and every connection pays for the copies of its task as it ends. Find what the task now keeps across a wait \
         (`docs/design/060-connection-info.md`), or what a dependency refresh changed: the task holds Tokio's handles \
         (a socket's and a timer's), so a Tokio release that makes one larger trips this too."
    );
    if !cfg!(debug_assertions) {
        assert!(
            crate::app::less_room_boxed(task) && spawned == std::mem::size_of::<usize>(),
            "the task of a connection with no step, {task} bytes, was handed over as {spawned}: not boxed. Under 921 bytes \
             its cell alone fits the allocator's 1,024 class, and the box takes no less room. That holds no more memory, \
             but each connection pays for the copies of its task again: decide that on purpose (`docs/design/060-connection-info.md`) and \
             change this test."
        );
    }
}

/// What a burst of connections in a slow step shares with the test that opens it.
#[derive(Default)]
struct Burst {
    /// The step polls so far.
    polls: AtomicUsize,
    /// The sending half of a connection that is past its step, while the burst sends on it.
    established: std::sync::Mutex<Option<tokio::net::tcp::OwnedWriteHalf>>,
    /// The step poll each request was sent in.
    sent: std::sync::Mutex<Vec<usize>>,
    /// How many step polls there had been when each request reached the service.
    answered: std::sync::Mutex<Vec<usize>>,
}

impl Burst {
    /// The step polls that send a request on the established connection.
    const SENDS_IN: [usize; 5] = [8, 24, 40, 56, 72];
    const REQUEST: &'static [u8] = b"GET / HTTP/1.1\r\nhost: localhost\r\n\r\n";

    /// A step of four polls, each a millisecond of its worker's time, as the one poll of a TLS
    /// handshake that signs is, and each ready again at once, as every handshake of a burst is.
    async fn step(self: Arc<Self>, io: TcpStream) -> Result<TcpStream, std::convert::Infallible> {
        for _ in 0..4 {
            let poll = self.polls.fetch_add(1, SeqCst) + 1;
            if let (true, Some(established)) = (Self::SENDS_IN.contains(&poll), &*self.established.lock().unwrap()) {
                assert_eq!(established.try_write(Self::REQUEST).unwrap(), Self::REQUEST.len());
                self.sent.lock().unwrap().push(poll);
            }
            let began = std::time::Instant::now();
            while began.elapsed() < Duration::from_millis(1) {
                std::hint::spin_loop();
            }
            let mut woken = false;
            std::future::poll_fn(|cx| {
                if std::mem::replace(&mut woken, true) {
                    return std::task::Poll::Ready(());
                }
                cx.waker().wake_by_ref();
                std::task::Poll::Pending
            })
            .await;
        }
        Ok(io)
    }
}

/// A request on a connection that is past its step is answered between two step polls of a burst
/// of new connections, not after every step that was ready before it: the connections of a
/// listener with a step take turns at it (`docs/design/092-handshake-turns.md`). Forty
/// connections arrive at once, each with a step of four polls, and five requests are sent on an
/// established connection while they step. Without turns each request waits for the forty tasks
/// ahead of it in the runtime's queue.
#[tokio::test]
async fn a_request_is_answered_between_the_steps_of_a_burst() {
    let burst = Arc::new(Burst::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let (steps, seen) = (burst.clone(), burst.clone());
    let service = tower::service_fn(move |request: crate::handler::Request| {
        seen.answered.lock().unwrap().push(seen.polls.load(SeqCst));
        answer(request)
    });
    let server =
        tokio::spawn(crate::Server::default().serve_wrapped(vec![listener], move |io| steps.clone().step(io), service, async {
            let _ = stopped.await;
        }));
    // Reads `client` until it has `answers` answers.
    async fn read_answers(client: &mut (impl AsyncRead + Unpin), answers: usize) {
        let mut got = Vec::new();
        let all = async {
            while String::from_utf8_lossy(&got).matches("\r\n\r\nok").count() < answers {
                let mut buf = [0; 4096];
                let read = client.read(&mut buf).await.unwrap();
                assert!(read > 0, "the server closed after {}", String::from_utf8_lossy(&got));
                got.extend_from_slice(&buf[..read]);
            }
        };
        tokio::time::timeout(SOON, all).await.expect("the answers arrive");
    }
    let mut client = TcpStream::connect(addr).await.unwrap();
    client.write_all(Burst::REQUEST).await.unwrap();
    read_answers(&mut client, 1).await;
    let (mut answers, requests) = client.into_split();
    // The burst: connected before the server next runs, so it accepts them together.
    burst.polls.store(0, SeqCst);
    burst.answered.lock().unwrap().clear();
    *burst.established.lock().unwrap() = Some(requests);
    let newcomers: Vec<_> = (0..40).map(|_| std::net::TcpStream::connect(addr).unwrap()).collect();
    read_answers(&mut answers, Burst::SENDS_IN.len()).await;
    let (sent, answered) = (burst.sent.lock().unwrap().clone(), burst.answered.lock().unwrap().clone());
    assert_eq!(sent, Burst::SENDS_IN);
    // Two of the five may be late: a step that the system left off its CPU while it yielded
    // lends the steps behind it turns for that time, which a loaded machine does more than
    // once. Without turns all five are late.
    let late = sent.iter().zip(&answered).filter(|(sent, answered)| **answered > **sent + 2).count();
    assert!(late <= 2, "requests sent in step polls {sent:?} were answered after {answered:?}");
    drop((newcomers, burst.established.lock().unwrap().take()));
    let _ = stop.send(());
    tokio::time::timeout(SOON, server).await.expect("shutdown ends").unwrap().unwrap();
}

/// A service for a test that drives a connection itself: each request is answered by a function.
struct Does<F>(F);

impl<F: FnMut(Request<Body>) -> Response> tower_service::Service<Request<Body>> for Does<F> {
    type Response = ::http::Response<crate::watch::Answered>;
    type Error = std::convert::Infallible;
    type Future = crate::watch::Answer<std::future::Ready<Result<Response, std::convert::Infallible>>>;

    fn poll_ready(&mut self, _: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: Request<Body>) -> Self::Future {
        let inner = std::future::ready(Ok((self.0)(req)));
        crate::watch::Answer { inner, watch: None, connect: false }
    }
}

/// Lets the other futures of the test's task run until they wait.
async fn turns() {
    for _ in 0..6 {
        tokio::task::yield_now().await;
    }
}

/// The buffer of answers holds what is unsent and no more, however long its client keeps some of
/// it unsent. A client leaves six kilobytes of answers unread, less than makes the connection
/// wait for it, and from then on takes one answer and sends one request, thousands of times: the
/// buffer stays partly unsent over successive writes within a batch, and it never holds more
/// than a write's worth that has gone in front of a write's worth that has not, with the answer
/// being written. Use answers long enough to exercise compaction before the count cap drains
/// the batch.
#[tokio::test]
async fn the_buffer_of_answers_holds_what_is_unsent_and_no_more() {
    use crate::h1::{FLUSH_AT, OUT};
    const ROUNDS: usize = 3_000;
    static PAGE: [u8; 3_000] = [b'p'; 3_000];
    let (mut client, server) = tokio::io::duplex(512);
    let (ending, handled) = (AtomicBool::new(false), Arc::new(AtomicUsize::new(0)));
    let service = {
        let handled = handled.clone();
        Does(move |_| {
            handled.fetch_add(1, SeqCst);
            Response::new(Body::from(Bytes::from_static(&PAGE)))
        })
    };
    let serving = crate::h1::serve(server, service, HTTP, None, false, &ending);
    let asking = async move {
        client.write_all(GET.as_bytes()).await.unwrap();
        let (mut first, mut buf) = (Vec::new(), [0u8; 256]);
        while !first.ends_with(&PAGE) {
            let read = client.read(&mut buf).await.unwrap();
            assert!(read > 0, "closed after {:?}", String::from_utf8_lossy(&first));
            first.extend_from_slice(&buf[..read]);
        }
        let each = first.len();
        turns().await;
        OUT.set((0, 0));
        // Answers nobody reads: what the pipe holds, and six kilobytes that stay in the buffer.
        let unread = (512 + 6_000) / each;
        for _ in 0..unread {
            client.write_all(GET.as_bytes()).await.unwrap();
            turns().await;
        }
        let mut answer = vec![0u8; each];
        for _ in 0..ROUNDS {
            client.read_exact(&mut answer).await.unwrap();
            assert!(answer.starts_with(b"HTTP/1.1 200 OK\r\n") && answer.ends_with(&PAGE), "an answer, whole and in its place");
            client.write_all(GET.as_bytes()).await.unwrap();
            turns().await;
        }
        (each, unread)
    };
    let both = async { tokio::join!(serving, asking) };
    let (handed, (each, unread)) = tokio::time::timeout(Duration::from_secs(60), both).await.expect("the client is done");
    assert!(handed.is_none(), "no request here switches");
    assert_eq!(handled.load(SeqCst), 1 + unread + ROUNDS, "every request was answered");
    let (most, room) = OUT.get();
    assert!(most >= 4_000, "answers waited in the buffer for their client: {most} bytes at the most");
    assert!(most < 2 * FLUSH_AT + each, "the buffer held {most} bytes, of answers of {each}");
    assert!(room < 2 * (2 * FLUSH_AT + each), "the buffer had room for {room} bytes");
}

/// Shutdown that begins while an answer streams ends the connection at that answer's end, on both
/// connections: a request that waits behind it is not begun, though it arrived before shutdown
/// did. (Shutdown is asked about once more when an answer is whole, not only before its head is
/// written.)
#[tokio::test]
async fn shutdown_begun_while_an_answer_streams_ends_the_connection_at_that_answer() {
    let mut answers = Vec::new();
    for (own, strict) in CONNECTION_MODES {
        let (release, begun) = (Arc::new(tokio::sync::Notify::new()), Arc::new(AtomicUsize::new(0)));
        let stream = {
            let release = release.clone();
            move || {
                let release = release.clone();
                async move {
                    let later = async move {
                        release.notified().await;
                        Ok::<_, std::io::Error>(Bytes::from_static(b"later"))
                    };
                    let early = futures_util::stream::iter([Ok(Bytes::from_static(b"early"))]);
                    Body::from_stream(futures_util::StreamExt::chain(early, futures_util::stream::once(later)))
                }
            }
        };
        let behind = {
            let begun = begun.clone();
            move || {
                begun.fetch_add(1, SeqCst);
                async { "hi" }
            }
        };
        let table = Table::new().route("/", get(behind)).route("/events", get(stream));
        let Served { addr, stop, server } = Served::start(App::new(Routes::from(table)).strict_pipelining(strict), own).await;
        let mut idle = TcpStream::connect(addr).await.unwrap();
        let mut client = TcpStream::connect(addr).await.unwrap();
        client.write_all(format!("GET /events HTTP/1.1\r\n{HOST}\r\n{GET}").as_bytes()).await.unwrap();
        let early = until(&mut client, "5\r\nearly\r\n").await;
        assert_eq!(statuses(&early), [200], "own: {own}: {early}");
        stop.send(()).unwrap();
        // Shutdown has reached the connections when the one that waits for a request is closed.
        assert_eq!(read(&mut idle, SOON).await, (String::new(), true), "own: {own}");
        tokio::time::sleep(Duration::from_millis(50)).await;
        release.notify_one();
        let (rest, closed) = read(&mut client, SOON).await;
        assert!(closed, "own: {own}: the connection is closed behind the answer: {rest}");
        assert_eq!(rest, "5\r\nlater\r\n0\r\n\r\n", "own: {own}: the answer is whole, and the last");
        assert_eq!(begun.load(SeqCst), 0, "own: {own}: the request behind it was begun after shutdown had");
        answers.push(dateless(&early) + &rest);
        tokio::time::timeout(SOON, server).await.expect("shutdown ends").unwrap().unwrap();
    }
    assert_eq!(answers[1], answers[0]);
    assert_eq!(answers[2], answers[0]);
}

/// A handler whose answer's body gives `pieces` and then fails, without waiting.
fn failing(pieces: &'static [&'static [u8]]) -> impl Fn() -> std::future::Ready<Body> + Clone {
    move || {
        let pieces = pieces.iter().map(|piece| Ok(Bytes::from_static(piece)));
        let failure = std::iter::once(Err(std::io::Error::other("the body failed")));
        std::future::ready(Body::from_stream(futures_util::stream::iter(pieces.chain(failure))))
    }
}

/// An answer whose body fails before any of it had to go is not begun, on both connections: the
/// client gets the answers before it, whole, and then the connection is closed, with no status
/// line for an answer it cannot have. So for a body that fails at once, and for one that fails
/// behind pieces that fit a write, the last of them one too large to copy: Corten's connection
/// takes the next piece from a body before it sends a piece that fills its buffer, as hyper does.
#[tokio::test]
async fn an_answer_whose_body_fails_before_any_of_it_went_is_not_begun() {
    static LARGE: [&[u8]; 1] = [&X];
    static BOTH_SIZES: [&[u8]; 2] = [b"first", &X];
    let app = || {
        let table = Table::new()
            .route("/", get(|| async { "hi" }))
            .route("/at-once", get(failing(&[])))
            .route("/behind-a-little", get(failing(&[b"first", b"second"])))
            .route("/behind-a-large-piece", get(failing(&LARGE)))
            .route("/behind-both", get(failing(&BOTH_SIZES)));
        App::new(Routes::from(table))
    };
    let hyper = Served::start(app(), false).await;
    for strict in [false, true] {
        let own = Served::start(app().strict_pipelining(strict), true).await;
        for path in ["/at-once", "/behind-a-little", "/behind-a-large-piece", "/behind-both"] {
            for before in [0, 1, 3] {
                let request = format!("{}GET {path} HTTP/1.1\r\n{HOST}\r\n{GET}", GET.repeat(before));
                let (theirs, ours) = (hyper.closed(&request).await, own.closed(&request).await);
                assert_eq!(statuses(&ours), vec![200; before], "{path} behind {before}, strict: {strict}: {ours:.300}");
                assert!(before == 0 || ours.ends_with("\r\n\r\nhi"), "{path} behind {before}: {ours:.300}");
                assert_eq!(dateless(&ours), dateless(&theirs), "{path} behind {before}, strict: {strict}");
            }
        }
        own.stop().await;
    }
    hyper.stop().await;
}

/// An answer whose body fails after some of it has gone is cut short, on both connections: the
/// client has its head and the pieces that came before the failure, no end of the body, and a
/// closed connection, and the request behind it is not begun.
#[tokio::test]
async fn an_answer_whose_body_fails_after_some_of_it_went_is_cut_short() {
    let mut answers = Vec::new();
    for (own, strict) in CONNECTION_MODES {
        let (release, begun) = (Arc::new(tokio::sync::Notify::new()), Arc::new(AtomicUsize::new(0)));
        let stream = {
            let release = release.clone();
            move || {
                let release = release.clone();
                async move {
                    let later = async move {
                        release.notified().await;
                        Err::<Bytes, _>(std::io::Error::other("the body failed"))
                    };
                    let early = futures_util::stream::iter([Ok(Bytes::from_static(b"early"))]);
                    Body::from_stream(futures_util::StreamExt::chain(early, futures_util::stream::once(later)))
                }
            }
        };
        let behind = {
            let begun = begun.clone();
            move || {
                begun.fetch_add(1, SeqCst);
                async { "hi" }
            }
        };
        let table = Table::new().route("/", get(behind)).route("/events", get(stream));
        let served = Served::start(App::new(Routes::from(table)).strict_pipelining(strict), own).await;
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(format!("GET /events HTTP/1.1\r\n{HOST}\r\n{GET}").as_bytes()).await.unwrap();
        let early = until(&mut client, "5\r\nearly\r\n").await;
        assert_eq!(statuses(&early), [200], "own: {own}: {early}");
        release.notify_one();
        assert_eq!(read(&mut client, SOON).await, (String::new(), true), "own: {own}");
        assert_eq!(begun.load(SeqCst), 0, "own: {own}");
        answers.push(dateless(&early));
        served.stop().await;
    }
    assert_eq!(answers[1], answers[0]);
    assert_eq!(answers[2], answers[0]);
}

/// A body that panics takes no answer before it with it, on both connections: the answers to the
/// requests that came with its request reach the client whole, and then the connection is closed.
/// (Corten's connection writes the answers to requests that arrived together into one buffer,
/// and that buffer is sent, not dropped, when a body's panic ends the connection.)
///
/// A panic where a body is asked for a piece (`poll_frame`), that is: where a stream runs, and
/// the only place this test has one. A body type of an app's own that panics where it is asked
/// its length or whether it has ended (`size_hint`, `is_end_stream`), or as it is dropped, ends
/// the connection's task on both connections, and on Corten's the answers before it that had not
/// been sent go with it: those calls are not guarded (`crate::h1`, and the guide's list of
/// differences).
#[tokio::test]
async fn a_body_that_panics_takes_no_answer_before_it() {
    let panics = || async {
        let poll = |_: &mut std::task::Context<'_>| -> std::task::Poll<Option<Result<Bytes, std::io::Error>>> {
            panic!("a body panicked, as this test has one do")
        };
        Body::from_stream(futures_util::stream::poll_fn(poll))
    };
    let mut answers = Vec::new();
    for own in BOTH {
        let table = Table::new().route("/", get(|| async { "hi" })).route("/panics", get(panics));
        let served = Served::start(App::new(Routes::from(table)), own).await;
        let got = served.closed(format!("{}GET /panics HTTP/1.1\r\n{HOST}\r\n{GET}", GET.repeat(3))).await;
        assert_eq!(statuses(&got), [200; 3], "own: {own}: {got}");
        assert!(got.ends_with("\r\n\r\nhi"), "own: {own}: {got}");
        // The server is as it was: the next connection is answered.
        let next = served.closed(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n")).await;
        assert_eq!(statuses(&next), [200], "own: {own}");
        answers.push(dateless(&got));
        served.stop().await;
    }
    assert_eq!(answers[1], answers[0]);
}

/// A head that is wrong is refused once the wrong bytes have come, whether or not its end ever
/// does, on both connections. The head here is longer than a first read of Corten's connection
/// and shorter than one of hyper's, so the wrong line comes to Corten's in a second read, behind
/// a part that held no end, where it looks only for an end: it reads what has come before it
/// waits for more, or gives the client up, as hyper reads a head after every read.
#[tokio::test]
async fn a_head_that_is_wrong_is_refused_before_its_end_comes() {
    let hyper = Served::start(App::new(routes()), false).await;
    let own = Served::start(App::new(routes()), true).await;
    let long = format!("GET / HTTP/1.1\r\n{HOST}x-long: {}\r\n", "v".repeat(3_000));
    assert!(long.len() > crate::h1::FIRST && long.len() < 8_192);
    let cases = [
        ("a space in a name", format!("{long}bad name: x\r\n"), 0),
        ("a space in a name, and half the next line", format!("{long}bad name: x\r\nx-a: "), 0),
        ("a control byte in a value", format!("{long}x-a: a\x01b"), 0),
        ("behind an answer", format!("{GET}{long}bad name: x\r\n"), 1),
    ];
    for (name, request, before) in cases {
        for half_closed in [false, true] {
            let mut got = Vec::new();
            for served in [&hyper, &own] {
                let mut client = TcpStream::connect(served.addr).await.unwrap();
                client.write_all(request.as_bytes()).await.unwrap();
                if half_closed {
                    client.shutdown().await.unwrap();
                }
                let (answers, closed) = read(&mut client, SOON).await;
                assert!(closed, "{name}, half closed: {half_closed}: the connection is closed: {answers}");
                got.push(answers);
            }
            let mut expected = vec![200; before];
            expected.push(400);
            assert_eq!(statuses(&got[1]), expected, "{name}, half closed: {half_closed}: {}", got[1]);
            assert_eq!(dateless(&got[1]), dateless(&got[0]), "{name}, half closed: {half_closed}");
        }
    }
    // A head that is right as far as it has come is waited for, and not answered when its client
    // closes its side, on both.
    for served in [&hyper, &own] {
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(format!("{long}x-a: 1\r\n").as_bytes()).await.unwrap();
        assert_eq!(read(&mut client, Duration::from_millis(300)).await, (String::new(), false));
        client.shutdown().await.unwrap();
        assert_eq!(read(&mut client, SOON).await, (String::new(), true));
    }
    // A wrong line that comes after a wait, behind a part that was right, is not looked at until
    // the head's end comes, on both: each looks through an unfinished head again only when its
    // end may have come, and what came later was not in hyper's first read either. (The part
    // before the wait fills a first read of Corten's connection, which alone does not make the
    // bytes behind it ones that came with it.)
    for served in [&hyper, &own] {
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(&long.as_bytes()[..crate::h1::FIRST]).await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        client.write_all(format!("{}bad name: x\r\n", &long[crate::h1::FIRST..]).as_bytes()).await.unwrap();
        assert_eq!(read(&mut client, Duration::from_millis(300)).await, (String::new(), false));
        client.write_all(b"\r\n").await.unwrap();
        let (answers, closed) = read(&mut client, SOON).await;
        assert_eq!((statuses(&answers), closed), (vec![400], true), "{answers}");
    }
    hyper.stop().await;
    own.stop().await;
}

/// A later GET can supply the blank line of a head the server refuses. Neither the GET nor the
/// client asks to close, so the refusal itself must close the connection, on both connections.
#[tokio::test(start_paused = true)]
async fn a_head_refused_when_a_later_get_ends_it_closes_by_itself() {
    use super::h1_fuzz::{serve_app, WIDE};

    let prefix = format!("GET / HTTP/1.1\r\n{HOST}x-long: {}\r\n", "v".repeat(3_000));
    let (start, rest) = prefix.split_at(crate::h1::FIRST);
    let wrong = format!("{rest}bad name: x\r\n");
    for own in [false, true] {
        let connect = serve_app(App::new(routes()), own, 32 * 1024);
        let (mut client, server) = tokio::io::duplex(WIDE);
        connect.send(server).expect("the server is listening");
        for part in [start, &wrong] {
            client.write_all(part.as_bytes()).await.unwrap();
            assert!(tokio::time::timeout(Duration::from_millis(1), client.read_u8()).await.is_err(), "own: {own}");
        }
        client.write_all(GET.as_bytes()).await.unwrap();
        let mut got = Vec::new();
        tokio::time::timeout(Duration::from_millis(1), client.read_to_end(&mut got))
            .await
            .unwrap_or_else(|_| panic!("own: {own}: the refusal did not close the connection"))
            .unwrap();
        let got = String::from_utf8(got).unwrap();
        assert_eq!(statuses(&got), [400], "own: {own}: {got}");
        assert!(got.ends_with("\r\n\r\n"), "own: {own}: {got}");
    }
}

/// An answer written after the connection waited for its client to take the one before it says
/// the time it is written at. The thread's `Date` text is brought up to date when a connection's
/// task has waited, and a write that waits for its client is a wait: here for over a second,
/// with the next request already read, behind an answer larger than the pipe.
#[tokio::test]
async fn an_answer_written_after_a_write_waited_says_the_time_it_is_written_at() {
    let (mut client, server) = tokio::io::duplex(512);
    let ending = AtomicBool::new(false);
    let service = Does(|req: Request<Body>| match req.uri().path() {
        "/large" => Response::new(Body::from(vec![b'l'; 100_000])),
        _ => Response::new(Body::from("hi")),
    });
    let serving = crate::h1::serve(server, service, HTTP, None, false, &ending);
    let asking = async move {
        client.write_all(format!("GET /large HTTP/1.1\r\n{HOST}\r\n{GET}").as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(1_100)).await;
        let (mut got, mut buf) = (Vec::new(), vec![0u8; 16 * 1024]);
        while !got.ends_with(b"\r\n\r\nhi") {
            let read = client.read(&mut buf).await.unwrap();
            assert!(read > 0, "closed after {} bytes", got.len());
            got.extend_from_slice(&buf[..read]);
        }
        String::from_utf8(got).unwrap()
    };
    let both = async { tokio::join!(serving, asking) };
    let (_, got) = tokio::time::timeout(Duration::from_secs(30), both).await.expect("both answers");
    let dates: Vec<&str> = got.match_indices("date: ").map(|(at, _)| &got[at + 6..at + 35]).collect();
    assert_eq!((statuses(&got), dates.len()), (vec![200, 200], 2), "{got:.300}");
    assert_ne!(dates[1], dates[0], "the second answer was written over a second after the first");
}

/// An IO that gives what the client sent a few bytes a read and takes what the server writes a
/// few bytes a write, waiting now and then, in one buffer or in several, and fails a write once
/// it has taken `fails_at` bytes. What it took is in `output`.
struct Chopped {
    input: Vec<u8>,
    at: usize,
    output: Arc<std::sync::Mutex<Vec<u8>>>,
    dice: Dice,
    /// The most a read gives and a write takes.
    most: usize,
    vectored: bool,
    fails_at: Option<usize>,
}

impl Chopped {
    fn amount(&mut self, of: usize) -> usize {
        of.min(1 + self.dice.below(self.most))
    }

    /// One time in four: not now, and the task is woken to ask again.
    fn waits(&mut self, cx: &mut std::task::Context<'_>) -> bool {
        let waits = self.dice.below(4) == 0;
        if waits {
            cx.waker().wake_by_ref();
        }
        waits
    }

    fn takes(&mut self, cx: &mut std::task::Context<'_>, bufs: &[&[u8]]) -> std::task::Poll<std::io::Result<usize>> {
        if self.waits(cx) {
            return std::task::Poll::Pending;
        }
        let mut left = self.amount(bufs.iter().map(|buf| buf.len()).sum());
        let mut output = self.output.lock().unwrap();
        if self.fails_at.is_some_and(|at| output.len() + left > at) {
            return std::task::Poll::Ready(Err(std::io::ErrorKind::BrokenPipe.into()));
        }
        let took = left;
        for buf in bufs {
            let part = left.min(buf.len());
            output.extend_from_slice(&buf[..part]);
            left -= part;
        }
        std::task::Poll::Ready(Ok(took))
    }
}

impl tokio::io::AsyncRead for Chopped {
    fn poll_read(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let this = self.get_mut();
        // At the end of what the client sent, its side is closed.
        if this.at < this.input.len() {
            if this.waits(cx) {
                return std::task::Poll::Pending;
            }
            let give = this.amount((this.input.len() - this.at).min(buf.remaining()));
            buf.put_slice(&this.input[this.at..this.at + give]);
            this.at += give;
        }
        std::task::Poll::Ready(Ok(()))
    }
}

impl tokio::io::AsyncWrite for Chopped {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        self.get_mut().takes(cx, &[buf])
    }

    fn poll_write_vectored(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        bufs: &[std::io::IoSlice<'_>],
    ) -> std::task::Poll<std::io::Result<usize>> {
        let bufs: Vec<&[u8]> = bufs.iter().map(|buf| &**buf).collect();
        self.get_mut().takes(cx, &bufs)
    }

    fn is_write_vectored(&self) -> bool {
        self.vectored
    }

    fn poll_flush(self: std::pin::Pin<&mut Self>, _: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: std::pin::Pin<&mut Self>, _: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}

/// A head that comes a byte a read is not copied whole for each read: the buffer it is read in
/// makes room in steps that grow with what it holds, so a head of 250,000 bytes under a limit an
/// app raised to 256 KiB is moved to a larger allocation a few times, and each of its bytes
/// copied a few times at the most. (Before, room for half a read more was made once the head was
/// longer than half a read, in a new allocation of just that size, at every read from there on:
/// about 249,000 allocations and 31 GB copied for this head, which a client could have a server
/// do for the price of sending it slowly.)
#[tokio::test]
async fn a_head_that_comes_a_byte_a_read_is_copied_a_bounded_number_of_times() {
    use crate::h1::MOVED;
    let head = format!("GET / HTTP/1.1\r\n{HOST}x-long: {}\r\n\r\n", "v".repeat(250_000));
    let output = Arc::new(std::sync::Mutex::new(Vec::new()));
    // With the start of another request behind it, which is not answered when the input ends.
    let (input, dice) = (format!("{head}GET ").into_bytes(), Dice(3));
    let io = Chopped { input, at: 0, output: output.clone(), dice, most: 1, vectored: true, fails_at: None };
    let (ending, handled) = (AtomicBool::new(false), Arc::new(AtomicUsize::new(0)));
    MOVED.set((0, 0));
    let serving = crate::h1::serve(io, Hi(handled.clone()), OwnHttp1 { head: 256 * 1024, ..HTTP }, None, false, &ending);
    let handed = tokio::time::timeout(Duration::from_secs(300), serving).await.expect("the head is read and answered");
    assert!(handed.is_none(), "no request here switches");
    let answers = String::from_utf8(output.lock().unwrap().clone()).unwrap();
    assert_eq!((handled.load(SeqCst), statuses(&answers)), (1, vec![200]), "{answers}");
    let (moves, copied) = MOVED.get();
    assert!(moves >= 4, "the head outgrew its buffer: {moves} moves");
    assert!(moves <= 32, "a head of {} bytes was moved {moves} times", head.len());
    assert!(copied <= 4 * head.len(), "{copied} bytes were copied for a head of {}", head.len());
}

/// An answer's trailers are not sent, and the `Trailer` line that would announce them is not
/// written: the two lines of the difference the guide lists, and nothing else of the answer.
/// hyper writes the line, and sends the trailers to a client that asked for them (`TE: trailers`).
#[tokio::test]
async fn an_answers_trailers_are_dropped_and_its_trailer_line_with_them() {
    struct Trailed(u8);
    impl http_body::Body for Trailed {
        type Data = Bytes;
        type Error = std::io::Error;

        fn poll_frame(
            mut self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
            self.0 += 1;
            std::task::Poll::Ready(match self.0 {
                1 => Some(Ok(http_body::Frame::data(Bytes::from_static(b"body")))),
                2 => {
                    let mut trailers = ::http::HeaderMap::new();
                    trailers.insert("x-t", ::http::HeaderValue::from_static("1"));
                    Some(Ok(http_body::Frame::trailers(trailers)))
                }
                _ => None,
            })
        }
    }
    let app = || {
        let trailed = || async { ([(header::TRAILER, "x-t")], Body::new(Trailed(0))) };
        App::new(Routes::from(Table::new().route("/", get(|| async { "hi" })).route("/trailed", get(trailed))))
    };
    let hyper = Served::start(app(), false).await;
    let own = Served::start(app(), true).await;
    for asks in ["", "te: trailers\r\n"] {
        let request = format!("GET /trailed HTTP/1.1\r\n{HOST}{asks}\r\n{GET}GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n");
        let (theirs, ours) = (hyper.closed(&request).await, own.closed(&request).await);
        assert_eq!(statuses(&ours), [200, 200, 200], "asks {asks:?}: the connection goes on: {ours}");
        assert!(!ours.contains("trailer") && !ours.contains("x-t"), "asks {asks:?}: {ours}");
        assert!(ours.contains("\r\n\r\n4\r\nbody\r\n0\r\n\r\nHTTP/1.1 200 OK\r\n"), "asks {asks:?}: {ours}");
        assert!(theirs.contains("trailer: x-t\r\n"), "asks {asks:?}: hyper announces them: {theirs}");
        assert_eq!(
            theirs.contains("0\r\nx-t: 1\r\n\r\n"),
            !asks.is_empty(),
            "asks {asks:?}: hyper sends them if asked: {theirs}"
        );
        let without = theirs.replace("trailer: x-t\r\n", "").replace("0\r\nx-t: 1\r\n\r\n", "0\r\n\r\n");
        assert_eq!(dateless(&ours), dateless(&without), "asks {asks:?}");
    }
    hyper.stop().await;
    own.stop().await;
}

/// Hyper's reference writes the response's custom reason phrase; Corten writes the status's own.
#[tokio::test]
async fn an_answer_uses_the_status_codes_standard_reason_phrase() {
    let answer = || async {
        let mut response = Response::new(Body::from("hi"));
        response.extensions_mut().insert(hyper::ext::ReasonPhrase::from_static(b"Custom Reason"));
        response
    };
    let request = format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n");
    for (own, expected) in [(false, "HTTP/1.1 200 Custom Reason"), (true, "HTTP/1.1 200 OK")] {
        let served = Served::start(App::new(Routes::from(Table::new().route("/", get(answer)))), own).await;
        let wire = served.closed(&request).await;
        served.stop().await;
        assert_eq!(wire.split_once("\r\n").unwrap().0, expected, "{wire}");
    }
}

/// How long the handlers and the streamed body of [`half_closing_app`] wait: long enough that a
/// client's end sent with its request has come before anything is answered.
const HALF_CLOSE_WAIT: Duration = Duration::from_millis(200);

/// An app whose every answer waits ([`HALF_CLOSE_WAIT`]) before it is made, or between its
/// pieces, and which counts the handlers asked.
fn half_closing_app(handled: Arc<AtomicUsize>) -> App {
    use futures_util::StreamExt;
    let counted = |handled: &Arc<AtomicUsize>| {
        handled.fetch_add(1, SeqCst);
    };
    let wait = {
        let handled = handled.clone();
        move || {
            counted(&handled);
            async {
                tokio::time::sleep(HALF_CLOSE_WAIT).await;
                "waited"
            }
        }
    };
    let quick = {
        let handled = handled.clone();
        move || {
            counted(&handled);
            async { "hi" }
        }
    };
    // Reads its body only once the wait is over, so the client's end has come by the body's end.
    let read = {
        let handled = handled.clone();
        move |req: Request<Body>| {
            counted(&handled);
            async move {
                tokio::time::sleep(HALF_CLOSE_WAIT).await;
                match crate::body::to_bytes(req.into_body(), 1 << 20).await {
                    Ok(body) => format!("read {}", body.len()),
                    Err(_) => "failed".to_owned(),
                }
            }
        }
    };
    // A body larger than `FLUSH_AT` is not copied into the buffer of answers on any transport: it
    // goes out from where it is, behind what is in the buffer.
    let large = {
        let handled = handled.clone();
        move || {
            static LARGE: [u8; 2 * crate::h1::FLUSH_AT] = [b'l'; 2 * crate::h1::FLUSH_AT];
            counted(&handled);
            async { Body::from(Bytes::from_static(&LARGE)) }
        }
    };
    let stream = move || {
        counted(&handled);
        async {
            let pieces = futures_util::stream::iter([(false, "first"), (true, "second")]).then(|(waits, piece)| async move {
                if waits {
                    tokio::time::sleep(HALF_CLOSE_WAIT).await;
                }
                Ok::<_, std::io::Error>(Bytes::from_static(piece.as_bytes()))
            });
            Body::from_stream(pieces)
        }
    };
    let table = Table::new()
        .route("/", get(quick))
        .route("/wait", get(wait))
        .route("/read", crate::router::post(read))
        .route("/stream", get(stream))
        .route("/large", get(large))
        .route("/empty", get(|| async {}));
    App::new(Routes::from(table))
}

/// A client that closes its side (a TCP half-close) behind a request it sent whole is answered
/// on Corten's connection, and the connection closes behind the answer: RFC 9112 section 9.6
/// says a half-close does not mean the client wants no answer
/// (`docs/design/078-own-http1.md`, A client that closes its side). Each answer here waits
/// until the client's end has come: a request without a body, with a body of a length, with a
/// chunked one, with one sent behind `Expect: 100-continue` without waiting to be told, three
/// pipelined behind one that waits, an answer that streams with a wait between its pieces, and
/// one that waits behind that or behind an answer too large to copy.
/// Each is answered whole and in order, with the bytes hyper's connection and this one send a
/// client that sends the same and stays. On Linux, where the handler waits behind the known end
/// with its whole request read and none of its answer written (the first two), a `100 Continue`
/// comes ahead of that answer: the probe a client that closed altogether resets
/// (`a_client_that_closes_while_its_handler_waits_drops_the_handler_at_once`); nowhere else is
/// one sent. Before the change each was left unanswered or cut
/// short where the connection looked for its client's end (hyper's rule, which this test does
/// not run on hyper's connection, which keeps it). Both unfinished-head cases also passed
/// on base `72b3003c35`: a partial head alone got nothing, and a whole request followed
/// by a partial head got the same complete 200 as a client that stays.
#[tokio::test]
async fn a_client_that_closes_its_side_behind_whole_requests_is_answered_each() {
    let post = |fields: &str, body: &str| format!("POST /read HTTP/1.1\r\n{HOST}{fields}\r\n{body}");
    let waits = format!("GET /wait HTTP/1.1\r\n{HOST}\r\n");
    let cases = [
        ("no body", waits.clone(), "", vec![200], "waited", true),
        ("a body of a length", post("content-length: 5\r\n", "hello"), "", vec![200], "read 5", true),
        ("a chunked body", post("transfer-encoding: chunked\r\n", "5\r\nhello\r\n0\r\n\r\n"), "", vec![200], "read 5", false),
        (
            "a body sent behind an Expect without waiting to be told",
            post("content-length: 5\r\nexpect: 100-continue\r\n", "hello"),
            "",
            vec![100, 200],
            "read 5",
            false,
        ),
        ("pipelined behind one that waits", format!("{waits}{GET}{GET}"), "", vec![200; 3], "hi", false),
        ("an answer that streams", format!("GET /stream HTTP/1.1\r\n{HOST}\r\n"), "", vec![200], "second\r\n0\r\n\r\n", false),
        // The probe goes behind the streamed answer, whole, ahead of the one that waits.
        (
            "one that waits behind an answer that streams",
            format!("GET /stream HTTP/1.1\r\n{HOST}\r\n{waits}"),
            "",
            vec![200; 2],
            "waited",
            true,
        ),
        // The large piece goes out whole before the next head is read, so the probe follows it.
        (
            "one that waits behind an answer too large to copy",
            format!("GET /large HTTP/1.1\r\n{HOST}\r\n{waits}"),
            "",
            vec![200; 2],
            "waited",
            true,
        ),
        ("a whole request and half of one", waits.clone(), "GET / HTTP/1.1\r\nhost: lo", vec![200], "waited", false),
        ("half of a request alone", String::new(), "GET / HTTP/1.1\r\nhost: lo", vec![], "", false),
    ];
    let handled = Arc::new(AtomicUsize::new(0));
    let hyper = Served::start(half_closing_app(Arc::new(AtomicUsize::new(0))), false).await;
    for strict in [false, true] {
        let own = Served::start(half_closing_app(handled.clone()).strict_pipelining(strict), true).await;
        for (name, whole, unfinished, expected, ends, probed) in &cases {
            handled.store(0, SeqCst);
            let mut client = TcpStream::connect(own.addr).await.unwrap();
            client.write_all(format!("{whole}{unfinished}").as_bytes()).await.unwrap();
            client.shutdown().await.unwrap();
            let (got, closed) = read(&mut client, SOON).await;
            assert!(closed, "{name}: the connection closes behind the answers: {got}");
            let probe = "HTTP/1.1 100 Continue\r\n\r\n";
            let probes = usize::from(*probed && cfg!(target_os = "linux"));
            let interims = expected.iter().filter(|status| **status == 100).count();
            assert_eq!(
                got.matches(probe).count(),
                interims + probes,
                "{name}: one probe on Linux where it waits, none elsewhere: {got}"
            );
            let got = if probes == 1 {
                // Right ahead of the last answer, behind the whole of every answer before it.
                let last = got.rfind("HTTP/1.1 200").unwrap();
                let ahead = last.checked_sub(probe.len()).expect("room for the probe ahead of the last answer");
                assert_eq!(got.get(ahead..last), Some(probe), "{name}: the probe comes right ahead of the last answer: {got}");
                format!("{}{}", &got[..ahead], &got[last..])
            } else {
                got
            };
            assert_eq!(&statuses(&got), expected, "{name}, strict: {strict}: {got}");
            let answered = expected.iter().filter(|status| **status != 100).count();
            assert_eq!(handled.load(SeqCst), answered, "{name}: the handlers asked");
            assert!(got.ends_with(*ends), "{name}: the last answer is whole: {got}");
            // A client that sends the whole requests and stays, then asks to close (`/empty`), is
            // sent the same bytes before that last answer, by both connections.
            let stays = format!("{whole}GET /empty HTTP/1.1\r\n{HOST}connection: close\r\n\r\n");
            let (theirs, ours) = (hyper.closed(&stays).await, own.closed(&stays).await);
            let before_last = |answers: &str| answers[..answers.rfind("HTTP/1.1 ").unwrap()].to_owned();
            assert_eq!(dateless(&before_last(&ours)), dateless(&before_last(&theirs)), "{name}: a client that stays");
            assert_eq!(dateless(&got), dateless(&before_last(&ours)), "{name}: what a client that stays is sent");
        }
        own.stop().await;
    }
    hyper.stop().await;
}

/// A client that closes its side and then goes altogether, or reads nothing, does not have
/// Corten's connection work for it without bound: a reset or a stalled transport releases the
/// single connection slot, and few of the pipelined requests are handled. Every request is
/// sent and the half-close made, both within a bound, before the reset or the wait is timed.
/// The separate blocked write test checks exactly when the read error wins over pending output.
#[tokio::test]
async fn a_client_that_closes_its_side_and_goes_or_reads_nothing_is_not_served_without_bound() {
    const REQUESTS: usize = 2_000;
    static PAGE: [u8; 64 * 1024] = [b'p'; 64 * 1024];
    for goes in [true, false] {
        let send_timeout = Duration::from_secs(if goes { 30 } else { 1 });
        let handled = Arc::new(AtomicUsize::new(0));
        let handler = {
            let handled = handled.clone();
            move || {
                handled.fetch_add(1, SeqCst);
                async { &PAGE }
            }
        };
        let app = App::new(Routes::from(Table::new().route("/", get(handler)))).max_connections(1).send_timeout(send_timeout);
        let served = Served::start(app, true).await;
        let first = TcpStream::connect(served.addr).await.unwrap();
        if goes {
            first.set_zero_linger().unwrap();
        }
        let (reading, mut writing) = first.into_split();
        let sending = async move {
            writing.write_all(GET.repeat(REQUESTS).as_bytes()).await?;
            writing.shutdown().await?;
            Ok::<_, std::io::Error>(writing)
        };
        let writing = tokio::time::timeout(SOON, sending).await.expect("the requests and the half-close are sent in time");
        let writing = writing.expect("every request is sent and the client's side closed");
        // The server answers until what it writes waits for its client.
        tokio::time::sleep(Duration::from_millis(300)).await;
        let kept = if goes {
            // With answers unread: the client's side sends a reset.
            drop(reading);
            drop(writing);
            None
        } else {
            Some((reading, writing))
        };
        let mut second = TcpStream::connect(served.addr).await.unwrap();
        second.write_all(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n").as_bytes()).await.unwrap();
        let (got, closed) = read(&mut second, SOON).await;
        assert!(closed && statuses(&got) == [200], "goes: {goes}: the first connection ended within {SOON:?}: {got}");
        let handled = handled.load(SeqCst);
        assert!(handled < REQUESTS / 4, "goes: {goes}: {handled} requests handled");
        drop(kept);
        served.stop().await;
    }
}

#[cfg(feature = "feed")]
fn subscription_feed() -> corten_feed::Feed<impl corten_feed::Row> {
    #[derive(Clone, serde::Serialize)]
    struct Row;

    impl corten_feed::Row for Row {
        fn id(&self) -> &str {
            "test"
        }
    }

    corten_feed::Feed::follow("test", 0, std::iter::empty::<Row>())
}

/// A browser closing an idle EventSource can send just a FIN. Release the real feed
/// subscription without waiting for its next event or keep-alive.
#[cfg(feature = "feed")]
#[tokio::test]
async fn an_idle_feed_releases_its_subscriber_on_fin() {
    let feed = subscription_feed();
    let handler = {
        let feed = feed.clone();
        move || {
            let feed = feed.clone();
            async move { feed.live(corten_feed::Since(Some(corten_feed::Cursor::new("test", 0)))) }
        }
    };
    let served = Served::start(App::new(Routes::from(Table::new().route("/", get(handler)))), true).await;
    assert_idle_feed_releases_on_fin(served, &feed, [false, cfg!(feature = "compress-rust")]).await;
}

#[cfg(feature = "feed")]
#[tokio::test]
async fn a_publicly_wrapped_idle_feed_releases_its_subscriber_on_fin() {
    let feed = subscription_feed();
    let handler = {
        let feed = feed.clone();
        move || {
            let feed = feed.clone();
            async move {
                let (parts, body) =
                    feed.live(corten_feed::Since(Some(corten_feed::Cursor::new("test", 0)))).into_http().into_parts();
                let body = Body::wrap_feed(body, |body| Body::from_stream(Body::new(body).into_data_stream()));
                crate::Relay::new(parts.status, parts.headers, body)
            }
        }
    };
    let served = Served::start(App::new(Routes::from(Table::new().route("/", get(handler)))), true).await;
    // Relay preserves the source's encoding; it does not compress the response.
    assert_idle_feed_releases_on_fin(served, &feed, [false]).await;
}

#[cfg(feature = "feed")]
async fn assert_idle_feed_releases_on_fin<T: corten_feed::Row>(
    served: Served,
    feed: &corten_feed::Feed<T>,
    encodings: impl IntoIterator<Item = bool>,
) {
    for gzip in encodings {
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        let request = if gzip { format!("GET / HTTP/1.1\r\n{HOST}Accept-Encoding: gzip\r\n\r\n") } else { GET.to_owned() };
        client.write_all(request.as_bytes()).await.unwrap();
        let mut head = Vec::new();
        // Read exactly the head, then one complete chunk without interpreting compressed bytes.
        while !head.ends_with(b"\r\n\r\n") {
            head.push(tokio::time::timeout(SOON, client.read_u8()).await.unwrap().unwrap());
        }
        let head = std::str::from_utf8(&head).unwrap();
        assert_eq!(statuses(head), [200]);
        assert_eq!(head.contains("content-encoding: gzip\r\n"), gzip);
        let mut chunk = Vec::new();
        while !chunk.ends_with(b"\r\n") {
            chunk.push(tokio::time::timeout(SOON, client.read_u8()).await.unwrap().unwrap());
        }
        let chunk = usize::from_str_radix(std::str::from_utf8(&chunk).unwrap().trim(), 16).unwrap();
        let mut first = vec![0; chunk + 2];
        tokio::time::timeout(SOON, client.read_exact(&mut first)).await.unwrap().unwrap();
        if !gzip {
            assert_eq!(first, b"retry: 1000\n\n\r\n");
        }
        assert_eq!(feed.subscribers(), 1);
        client.shutdown().await.unwrap();
        let result = tokio::time::timeout(SOON, client.read(&mut [0; 1])).await;
        assert_eq!(result.expect("idle feed closed before its keep-alive").unwrap(), 0);
        assert_eq!(feed.subscribers(), 0);
    }
    served.stop().await;
}

/// Dropping the upload exposes FIN on the second read-side look in the same poll.
/// No timer, next event, or extra wake is needed after the response has flushed.
#[cfg(feature = "feed")]
#[tokio::test(start_paused = true)]
async fn an_idle_feed_sees_fin_exposed_when_its_upload_ends() {
    use futures_util::{stream, Stream};

    for block_flush in [false, true] {
        let feed = subscription_feed();
        let (io, mut client) = PipelineIo::with_capacity(1024, usize::MAX);
        let writes = io.writes.clone();
        let queued = b"data: queued\n\n";
        client.write_all(format!("POST / HTTP/1.1\r\n{HOST}Content-Length: 1\r\n\r\n").as_bytes()).await.unwrap();
        let release = Arc::new(AtomicBool::new(false));
        let service = Does({
            let (feed, release) = (feed.clone(), release.clone());
            move |request: Request<Body>| {
                let release = release.clone();
                let mut upload = Some(request.into_body());
                let mut queued = Some(Bytes::from_static(queued));
                feed.live(corten_feed::Since(Some(corten_feed::Cursor::new("test", 0)))).into_http().map(|feed| {
                    Body::wrap_feed(feed, |feed| {
                        let mut data = Body::new(feed).into_data_stream();
                        Body::from_stream(stream::poll_fn(move |cx| {
                            if release.load(SeqCst) {
                                if let Some(bytes) = queued.take() {
                                    return std::task::Poll::Ready(Some(Ok(bytes)));
                                }
                                drop(upload.take());
                            }
                            std::pin::Pin::new(&mut data).poll_next(cx)
                        }))
                    })
                })
            }
        });
        let ending = AtomicBool::new(false);
        let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
        assert!(poll_once(serving.as_mut()).await.is_pending());
        let mut first = [0; 1024];
        let read = client.read(&mut first).await.unwrap();
        assert!(find(&first[..read], b"retry: 1000\n\n").is_some());
        assert_eq!(feed.subscribers(), 1);

        client.write_all(b"x").await.unwrap();
        client.shutdown().await.unwrap();
        if block_flush {
            writes.lock().unwrap().flush_credit = 0;
        }
        release.store(true, SeqCst);
        if block_flush {
            assert!(poll_once(serving.as_mut()).await.is_pending(), "pending flush keeps the idle feed");
            assert_eq!(feed.subscribers(), 1);
            let state = writes.lock().unwrap();
            assert!(state.flushed_bytes() < state.writes.iter().sum::<usize>());
            drop(state);
            writes.lock().unwrap().resume();
        }
        assert!(
            matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)),
            "FIN exposed by the upload ends the idle feed in this poll"
        );
        assert_eq!(feed.subscribers(), 0);
        assert_eq!(remaining_wire(&mut client).await, "E\r\ndata: queued\n\n\r\n");
    }
}

/// A generic stream keeps the ordinary half-close rule even when it uses SSE framing.
#[tokio::test(start_paused = true)]
async fn a_finite_event_stream_delivers_its_tail_after_fin() {
    use futures_util::{stream, StreamExt};
    use tokio::sync::oneshot;

    enum Source {
        Ordinary,
        Marked,
        #[cfg(feature = "feed")]
        ReplacesFeed,
        #[cfg(feature = "feed")]
        MarkedFeed,
    }
    for http11 in [true, false] {
        for (content_type, content_length, _kind) in [
            ("text/event-stream", None, Source::Ordinary),
            ("text/plain", None, Source::Ordinary),
            ("text/event-stream", Some("25"), Source::Ordinary),
            ("text/event-stream", Some("25"), Source::Marked),
            #[cfg(feature = "feed")]
            ("text/event-stream", None, Source::ReplacesFeed),
            #[cfg(feature = "feed")]
            ("text/event-stream", Some("25"), Source::MarkedFeed),
        ] {
            let (io, mut client) = PipelineIo::with_capacity(8 * 1024, usize::MAX);
            let request = format!("GET / HTTP/1.{}\r\n{HOST}\r\n", u8::from(http11));
            client.write_all(request.as_bytes()).await.unwrap();
            let (send, next) = oneshot::channel::<()>();
            let mut source = Some(next);
            let service = Does(move |_| {
                let next = source.take().unwrap();
                let body =
                    Body::from_stream(stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(b"data: first\n\n"))]).chain(
                        stream::once(async move {
                            next.await.unwrap();
                            Ok(Bytes::from_static(b"data: last\n\n"))
                        }),
                    ));
                let body = if matches!(_kind, Source::Marked) { body.ends_with_client() } else { body };
                let mut response = Response::new(body);
                #[cfg(feature = "feed")]
                if !matches!(_kind, Source::Ordinary | Source::Marked) {
                    let feed = subscription_feed().live(corten_feed::Since(Some(corten_feed::Cursor::new("test", 0))));
                    response = if matches!(_kind, Source::ReplacesFeed) {
                        let mut feed = feed.into_response();
                        *feed.body_mut() = response.into_body();
                        feed
                    } else {
                        feed.into_http().map(|feed| {
                            Body::wrap_feed(feed, |feed| {
                                Body::from_stream(response.into_body().into_data_stream().map(move |piece| {
                                    let _feed = &feed;
                                    piece
                                }))
                            })
                        })
                    };
                    assert_eq!(response.body().is_ends_with_client(), matches!(_kind, Source::MarkedFeed));
                }
                response.headers_mut().insert("content-type", content_type.parse().unwrap());
                if let Some(content_length) = content_length {
                    response.headers_mut().insert("content-length", content_length.parse().unwrap());
                }
                response
            });
            let ending = AtomicBool::new(false);
            let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
            assert!(poll_once(serving.as_mut()).await.is_pending());
            let mut first = [0; 1024];
            let read = client.read(&mut first).await.unwrap();
            assert!(find(&first[..read], b"data: first\n\n").is_some());

            client.shutdown().await.unwrap();
            assert!(poll_once(serving.as_mut()).await.is_pending(), "HTTP/1.{} {content_type}", u8::from(http11));
            send.send(()).unwrap();
            assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)));
            let mut tail = String::new();
            client.read_to_string(&mut tail).await.unwrap();
            assert_eq!(
                tail,
                if http11 && content_length.is_none() { "C\r\ndata: last\n\n\r\n0\r\n\r\n" } else { "data: last\n\n" }
            );
        }
    }
}

/// A marked stream does not discard bytes that were already produced before the client FIN.
#[tokio::test(start_paused = true)]
async fn a_marked_stream_delivers_produced_bytes_after_fin() {
    use futures_util::{stream, StreamExt};

    let (io, mut client) = PipelineIo::with_capacity(1024, usize::MAX);
    client.write_all(GET.as_bytes()).await.unwrap();
    let event = Bytes::from(vec![b'x'; 32 * 1024]);
    let service = Does({
        let event = event.clone();
        move |_| {
            Response::new(
                Body::from_stream(stream::iter([Ok::<_, std::io::Error>(event.clone())]).chain(stream::pending()))
                    .ends_with_client(),
            )
        }
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    client.shutdown().await.unwrap();
    let mut reply = Vec::new();
    let (ended, result) = tokio::join!(serving.as_mut(), tokio::time::timeout(SOON, client.read_to_end(&mut reply)));
    assert!(ended.is_none());
    result.unwrap().unwrap();
    assert!(reply.windows(event.len()).any(|window| window == event.as_ref()), "the produced body was cut");
}

/// Compression takes a declared length off the answer. A marked stream that had one still
/// delivers its tail to a client that closed its sending side, and one that had none still ends
/// with its client, as both do uncoded.
#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn a_marked_streams_declared_length_outlives_its_compression() {
    use futures_util::{stream, StreamExt};

    for (sized, coding) in [(true, "identity"), (true, "gzip"), (false, "identity"), (false, "gzip")] {
        let handler = move || async move {
            let first = stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(b"data: first\n\n"))]);
            let body = if sized {
                Body::from_stream(first.chain(stream::once(async {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    Ok(Bytes::from_static(b"data: last\n\n"))
                })))
            } else {
                Body::from_stream(first.chain(stream::pending()))
            };
            let mut response = Response::new(body.ends_with_client());
            response.headers_mut().insert("content-type", "text/event-stream".parse().unwrap());
            if sized {
                response.headers_mut().insert("content-length", "25".parse().unwrap());
            }
            response
        };
        let served = Served::start(App::new(Routes::from(Table::new().route("/", get(handler)))), true).await;
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(format!("GET / HTTP/1.1\r\n{HOST}Accept-Encoding: {coding}\r\n\r\n").as_bytes()).await.unwrap();
        client.shutdown().await.unwrap();
        let (got, closed) = read_bytes(&mut client, SOON).await;
        let coded = String::from_utf8_lossy(&got).to_ascii_lowercase().contains("content-encoding: gzip");
        assert!(closed && coded == (coding == "gzip"), "sized {sized}, {coding}: closed {closed}, coded {coded}");
        let whole = got.ends_with(if coded { b"0\r\n\r\n".as_slice() } else { b"data: last\n\n" });
        assert_eq!(whole, sized, "sized {sized}, {coding}: the whole answer is sent only when its length was declared");
        served.stop().await;
    }
}

#[tokio::test]
async fn a_marked_quiet_stream_ends_with_client_promptly() {
    struct Dropped(Arc<AtomicBool>);

    impl Drop for Dropped {
        fn drop(&mut self) {
            self.0.store(true, SeqCst);
        }
    }

    let dropped = Arc::new(AtomicBool::new(false));
    let stream = {
        let dropped = Arc::clone(&dropped);
        move || {
            let guard = Dropped(Arc::clone(&dropped));
            let stream = futures_util::stream::poll_fn(move |_| {
                let _guard = &guard;
                std::task::Poll::<Option<Result<Bytes, std::io::Error>>>::Pending
            });
            async move { crate::Relay::new(StatusCode::OK, HeaderMap::new(), Body::from_stream(stream).ends_with_client()) }
        }
    };
    let table = Table::new().route("/stream", get(stream));
    let app = App::new(Routes::from(table));
    let served = Served::start(app, true).await;
    let mut client = TcpStream::connect(served.addr).await.unwrap();
    client.write_all(format!("GET /stream HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
    let mut head = Vec::new();
    tokio::time::timeout(SOON, async {
        while !head.ends_with(b"\r\n\r\n") {
            head.push(client.read_u8().await.unwrap());
        }
    })
    .await
    .unwrap();
    client.shutdown().await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_secs(2), async {
            while !dropped.load(SeqCst) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .is_ok(),
        "the marked stream did not end with its client"
    );
    served.stop().await;
}

/// The streams Corten writes that never end by themselves end with their client, through every
/// stage of an app: a `live_watch` (its receiver and view with it), an app's own `live` stream it
/// marks, and the stream `corten dev` reloads pages by. None waits for its next event or comment.
#[tokio::test]
async fn an_open_stream_of_cortens_own_ends_with_its_client() {
    use futures_util::{stream, StreamExt};

    let (values, _) = tokio::sync::watch::channel(7u64);
    let watch = {
        let values = values.clone();
        move || {
            let values = values.subscribe();
            async move { crate::live_watch(values, crate::LiveSince(None), |n| *n, |n| format!(r#"<p id="n">{n}</p>"#)) }
        }
    };
    let own = || async {
        let part = stream::iter([String::from(r#"<p id="own">1</p>"#)]);
        crate::live(part.chain(stream::pending())).ends_with_client()
    };
    let table = Table::new().route("/watch", get(watch)).route("/own", get(own));
    let served = Served::start(App::new(Routes::from(table)).dev(true), true).await;
    let mut outlived = Vec::new();
    for (path, first) in [
        ("/watch", "id: 7\ndata: <p id=\"n\">7</p>\n\n"),
        ("/own", "data: <p id=\"own\">1</p>\n\n"),
        ("/corten/dev", "retry: 250\ndata: "),
    ] {
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(format!("GET {path} HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
        let mut got = Vec::new();
        tokio::time::timeout(SOON, async {
            while find(&got, first.as_bytes()).is_none() {
                assert_ne!(client.read_buf(&mut got).await.unwrap(), 0, "{path}: {}", String::from_utf8_lossy(&got));
            }
        })
        .await
        .unwrap();
        client.shutdown().await.unwrap();
        let (tail, closed) = read(&mut client, SOON).await;
        assert!(!tail.contains("event: end"), "{path} did not end by itself: {tail}");
        if !closed {
            outlived.push(path);
        } else if path == "/watch" {
            tokio::time::timeout(SOON, values.closed()).await.expect("the stream's receiver goes with it");
        }
    }
    assert_eq!(outlived, [""; 0], "streams still open {SOON:?} after their client closed");
    served.stop().await;
}

/// A change a `live_watch` stream has ready when its client's FIN comes is still sent, and the
/// stream ends behind it, in one poll.
#[tokio::test(start_paused = true)]
async fn a_live_watch_sends_the_change_that_was_ready_when_its_client_closed() {
    let (io, mut client) = PipelineIo::with_capacity(1024, usize::MAX);
    client.write_all(GET.as_bytes()).await.unwrap();
    let (values, receiver) = tokio::sync::watch::channel(7u64);
    let mut receiver = Some(receiver);
    let service = Does(move |_| {
        let since = crate::LiveSince(Some("7".into()));
        crate::live_watch(receiver.take().unwrap(), since, |n| *n, |n| format!(r#"<p id="n">{n}</p>"#)).into_response()
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    let mut head = [0; 1024];
    let read = client.read(&mut head).await.unwrap();
    assert!(head[..read].ends_with(b"\r\n\r\n"), "a page showing 7 is sent nothing yet");

    values.send_replace(8);
    client.shutdown().await.unwrap();
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)));
    assert_eq!(values.receiver_count(), 0);
    let event = "event: patch\nid: 8\ndata: <p id=\"n\">8</p>\n\n";
    assert_eq!(remaining_wire(&mut client).await, format!("{:X}\r\n{event}\r\n", event.len()));
}

/// A `live` stream that ends by itself is not marked: a client that closed only its sending side
/// still gets the fragment that was not ready and the `end` behind it.
#[tokio::test(start_paused = true)]
async fn a_finite_live_stream_sends_its_tail_after_fin() {
    use futures_util::{stream, StreamExt};

    let (io, mut client) = PipelineIo::with_capacity(1024, usize::MAX);
    client.write_all(GET.as_bytes()).await.unwrap();
    let (send, next) = tokio::sync::oneshot::channel::<()>();
    let mut next = Some(next);
    let service = Does(move |_| {
        let next = next.take().unwrap();
        let last = stream::once(async move {
            next.await.unwrap();
            String::from(r#"<p id="n">2</p>"#)
        });
        crate::live(stream::iter([String::from(r#"<p id="n">1</p>"#)]).chain(last)).into_response()
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    let mut first = [0; 1024];
    let read = client.read(&mut first).await.unwrap();
    assert!(find(&first[..read], b"data: <p id=\"n\">1</p>\n\n").is_some());

    client.shutdown().await.unwrap();
    assert!(poll_once(serving.as_mut()).await.is_pending(), "the stream outlives the FIN");
    send.send(()).unwrap();
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)));
    let tail = ["event: patch\ndata: <p id=\"n\">2</p>\n\n", "event: end\ndata: end\n\n"];
    let tail = tail.map(|event| format!("{:X}\r\n{event}\r\n", event.len())).concat();
    assert_eq!(remaining_wire(&mut client).await, format!("{tail}0\r\n\r\n"));
}

/// FIN must not discard output when the peer is still reading it. Exercise both ways the
/// writer can stall: with the producer's end already known, or while the producer also waits.
#[cfg(feature = "feed")]
#[tokio::test(start_paused = true)]
async fn a_slow_reader_gets_the_produced_feed_bytes_after_fin() {
    use futures_util::{stream, StreamExt};
    use std::task::Poll;
    use tokio::sync::oneshot;

    for ends in [true, false] {
        let feed = subscription_feed();
        let (io, mut client) = PipelineIo::with_capacity(1024, usize::MAX);
        client.write_all(GET.as_bytes()).await.unwrap();
        let (send, next) = oneshot::channel::<()>();
        let (held, mut released) = oneshot::channel::<()>();
        let mut start = Some((next, held));
        let event = format!("data: {}\n\n", "x".repeat(32 * 1024));
        let bytes = Bytes::copy_from_slice(event.as_bytes());
        let service = Does(move |_| {
            let (next, held) = start.take().unwrap();
            let bytes = bytes.clone();
            feed.live(corten_feed::Since(Some(corten_feed::Cursor::new("test", 0)))).into_http().map(|feed| {
                Body::wrap_feed(feed, |feed| {
                    let mut feed = Body::new(feed).into_data_stream();
                    Body::from_stream(
                        stream::once(async move {
                            let first = feed.next().await.expect("the feed's open frame");
                            stream::iter([first])
                                .chain(stream::once(async move {
                                    next.await.unwrap();
                                    Ok(bytes)
                                }))
                                .chain(stream::poll_fn(move |_| {
                                    let _feed = &feed;
                                    if ends {
                                        Poll::Ready(None)
                                    } else {
                                        Poll::Pending
                                    }
                                }))
                        })
                        .flatten()
                        .map(move |part| {
                            let _held = &held;
                            part
                        }),
                    )
                })
            })
        });
        let ending = AtomicBool::new(false);
        let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
        assert!(poll_once(serving.as_mut()).await.is_pending());
        let mut head = [0; 1024];
        let read = client.read(&mut head).await.unwrap();
        assert!(find(&head[..read], b"retry: 1000\n\n").is_some());

        client.shutdown().await.unwrap();
        send.send(()).unwrap();
        assert!(poll_once(serving.as_mut()).await.is_pending());
        assert_eq!(released.try_recv(), Err(oneshot::error::TryRecvError::Empty), "writer stalled, ends: {ends}");

        let mut tail = String::new();
        let (closed, got) =
            tokio::time::timeout(SOON, async { tokio::join!(serving.as_mut(), client.read_to_string(&mut tail)) })
                .await
                .expect("after the peer drains, the feed ends without waiting for the quiet timeout");
        assert!(closed.is_none());
        got.unwrap();
        let terminal = if ends { "0\r\n\r\n" } else { "" };
        assert!(tail == format!("{:X}\r\n{event}\r\n{terminal}", event.len()), "ends: {ends}, read {} bytes", tail.len());
        assert_eq!(released.try_recv(), Err(oneshot::error::TryRecvError::Closed));
    }
}

/// The quiet bound behind a half-close holds without a send timeout, at 60 s: an answer not
/// begun is replaced by the connection's 503, which says `connection: close` to an HTTP/1.1
/// request and nothing of the connection to an HTTP/1.0 one, whose close is its default; an
/// answer begun is cut.
#[tokio::test(start_paused = true)]
async fn a_half_close_keeps_a_quiet_bound_without_a_send_timeout() {
    for (started, version) in [(false, "1.1"), (true, "1.1"), (false, "1.0")] {
        let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
        client.write_all(format!("GET / HTTP/{version}\r\n{HOST}\r\n").as_bytes()).await.unwrap();
        client.shutdown().await.unwrap();
        let service = tower::service_fn(|_: Request<Body>| {
            let inner = Box::pin(async move {
                if !started {
                    std::future::pending::<()>().await;
                }
                let body = Body::from_stream(futures_util::stream::pending::<Result<Bytes, std::io::Error>>());
                Ok::<_, std::convert::Infallible>(Response::new(body))
            });
            crate::watch::Answer { inner, watch: None, connect: false }
        });
        let ending = AtomicBool::new(false);
        let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
        assert!(poll_once(serving.as_mut()).await.is_pending());
        tokio::time::advance(Duration::from_secs(59)).await;
        assert!(poll_once(serving.as_mut()).await.is_pending());
        tokio::time::advance(Duration::from_secs(2)).await;
        assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)), "started: {started}");
        let mut got = String::new();
        client.read_to_string(&mut got).await.unwrap();
        if started {
            assert_eq!(statuses(&got), [200], "{got}");
            assert!(!got.ends_with("0\r\n\r\n"), "the started stream was cut, not ended: {got}");
        } else {
            assert!(got.starts_with(&format!("HTTP/{version} 503 Service Unavailable\r\n")), "{got}");
            assert_eq!(got.contains("connection: close\r\n"), version == "1.1", "{got}");
            assert!(got.contains("cache-control: private, no-store\r\n"), "no cache keeps it: {got}");
        }
    }
}

/// A server for `app` on Corten's own connection, on a runtime with no clock (`enable_io()`
/// alone) in a thread of its own: its address, what stops it, and the thread, which gives how
/// many times its runtime was found to have no clock (`crate::h1::CLOCKLESS`).
fn served_without_a_clock(app: App) -> (std::net::SocketAddr, tokio::sync::oneshot::Sender<()>, std::thread::JoinHandle<usize>) {
    let (listening, address) = std::sync::mpsc::channel();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let thread = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_io().build().unwrap();
        runtime.block_on(async move {
            let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
            listening.send(listeners[0].local_addr().unwrap()).unwrap();
            let _server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, std::future::pending()));
            let _ = stopped.await;
        });
        crate::h1::CLOCKLESS.get()
    });
    (address.recv_timeout(SOON).unwrap(), stop, thread)
}

/// On a runtime with no clock, a server on Corten's own connection finds that out once, as it
/// starts, and no client can make it look again (`docs/design/078-own-http1.md#own-http1-half-close`): two
/// connections whose handlers wait behind their clients' half-close, where the quiet bound would
/// begin, are each answered when the handler answers, and the runtime was found clockless once.
/// Each client sends its FIN only once its handler is waiting, and the FIN is known to have been
/// read while the handler still waits: the handler, polled by the connection right behind the
/// look that read it, says so. Before, each connection made its first timer inside a catch, so
/// each such connection had the panic, and its report, again.
#[test]
fn a_runtime_with_no_clock_is_found_once_a_server_and_each_connection_is_answered() {
    use std::io::{Read, Write};
    /// What a request's handler is given: where it says it is waiting, where it says its
    /// client's end was read, and what releases it.
    type Gate = (std::sync::mpsc::Sender<()>, std::sync::mpsc::Sender<()>, tokio::sync::oneshot::Receiver<()>);
    let gates: Arc<std::sync::Mutex<std::collections::VecDeque<Gate>>> = Arc::default();
    let wait = {
        let gates = gates.clone();
        move || {
            let (entered, seen, mut released) = gates.lock().unwrap().pop_front().unwrap();
            async move {
                let (mut before, mut told) = (None, false);
                std::future::poll_fn(|cx| {
                    // The ends read so far, counted before the client is told to send its own.
                    let before = *before.get_or_insert_with(|| {
                        let ends = crate::h1::ENDS_SEEN.get();
                        entered.send(()).unwrap();
                        ends
                    });
                    if !told && crate::h1::ENDS_SEEN.get() > before {
                        told = true;
                        seen.send(()).unwrap();
                    }
                    std::future::Future::poll(std::pin::Pin::new(&mut released), cx).map(|_| ())
                })
                .await;
                "waited"
            }
        }
    };
    let table = Table::new().route("/wait", get(wait));
    let (addr, stop, thread) = served_without_a_clock(App::new(Routes::from(table)).deadline(None));
    for client in 0..2 {
        let (entered, waiting) = std::sync::mpsc::channel();
        let (seen, fin_read) = std::sync::mpsc::channel();
        let (release, released) = tokio::sync::oneshot::channel::<()>();
        gates.lock().unwrap().push_back((entered, seen, released));
        let mut stream = std::net::TcpStream::connect(addr).unwrap();
        stream.write_all(format!("GET /wait HTTP/1.1\r\n{HOST}\r\n").as_bytes()).unwrap();
        waiting.recv_timeout(SOON).expect("the handler waits");
        stream.shutdown(std::net::Shutdown::Write).unwrap();
        fin_read.recv_timeout(SOON).expect("the server read the FIN while the handler waited");
        release.send(()).unwrap();
        stream.set_read_timeout(Some(SOON)).unwrap();
        let mut got = Vec::new();
        let read = stream.read_to_end(&mut got);
        let got = String::from_utf8_lossy(&got);
        assert!(read.is_ok() && statuses(&got) == [200] && got.ends_with("waited"), "client {client}: {read:?}: {got}");
    }
    stop.send(()).unwrap();
    assert_eq!(thread.join().unwrap(), 1, "the runtime is found to have no clock once, not once a connection");
}

/// A read error is found where the send before it waited and the writer has since become ready:
/// the answer already made is offered to the transport once more, and goes, before the
/// connection ends. The first answer's write waits; its body then ends, with the writer ready,
/// in the same poll that reads the second head; and the read the look behind that head makes
/// fails (`UnexpectedEof`, a TLS stream's end without `close_notify`) before its handler is
/// polled. Before, the latched error was looked at before any write, and the client got nothing.
#[tokio::test]
async fn an_answer_made_before_a_read_error_goes_where_the_writer_has_become_ready() {
    use std::task::Poll;
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    writes.lock().unwrap().block_write = true;
    client.write_all(format!("GET /first HTTP/1.1\r\n{HOST}\r\nGET /second HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
    let go = Arc::new(AtomicBool::new(false));
    let calls = AtomicUsize::new(0);
    let service = Does(|_| {
        if calls.fetch_add(1, SeqCst) == 1 {
            writes.lock().unwrap().read_error = Some(std::io::ErrorKind::UnexpectedEof);
            return Response::new(Body::from("second"));
        }
        let (go, mut gave) = (go.clone(), false);
        Response::new(Body::from_stream(futures_util::stream::poll_fn(move |_| match go.load(SeqCst) {
            false => Poll::Pending,
            true if std::mem::replace(&mut gave, true) => Poll::Ready(None),
            true => Poll::Ready(Some(Ok::<_, std::io::Error>(Bytes::from_static(b"first")))),
        })))
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert!(writes.lock().unwrap().write_waiting, "the first answer's write waits");
    writes.lock().unwrap().block_write = false;
    go.store(true, SeqCst);
    assert!(matches!(poll_once(serving.as_mut()).await, Poll::Ready(None)));
    assert_eq!(calls.load(SeqCst), 2, "the second head was read");
    let mut got = String::new();
    tokio::time::timeout(SOON, client.read_to_string(&mut got)).await.unwrap().unwrap();
    assert_eq!(statuses(&got), [200], "{got}");
    assert!(got.ends_with("\r\n\r\n5\r\nfirst\r\n0\r\n\r\n"), "exactly the first answer: {got}");
}

/// What a reader of a request's body was given when it ended: the error's words, or `None` at
/// the body's end.
async fn read_through(mut body: Body) -> Option<String> {
    loop {
        match http_body_util::BodyExt::frame(&mut body).await {
            Some(Ok(_)) => {}
            Some(Err(error)) => break Some(error.to_string()),
            None => break None,
        }
    }
}

/// A task that outlived its handler reads the upload, and the answer streams from elsewhere.
/// When the upload's read fails, the reader is given why (`Broken::Reading`, not the `Closed` a
/// dropped connection gives), and the answer's stream, which has not ended, is asked once more
/// and no more: the connection does not tell a reader of the upload from another stream by the
/// waker it waits with, so it asks the body it has, once.
#[tokio::test]
async fn an_upload_read_error_reaches_its_reader_and_asks_an_unrelated_answer_once_more() {
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    client.write_all(format!("POST / HTTP/1.1\r\n{HOST}content-length: 4\r\n\r\nx").as_bytes()).await.unwrap();
    let (read, result) = tokio::sync::oneshot::channel();
    let read = std::sync::Mutex::new(Some(read));
    let polled = Arc::new(AtomicUsize::new(0));
    let service = Does(|request: Request<Body>| {
        let read = read.lock().unwrap().take().unwrap();
        tokio::spawn(async move { read.send(read_through(request.into_body()).await).unwrap() });
        let polled = polled.clone();
        Response::new(Body::from_stream(futures_util::stream::poll_fn(move |_| {
            polled.fetch_add(1, SeqCst);
            std::task::Poll::<Option<Result<Bytes, std::io::Error>>>::Pending
        })))
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    // The reader takes what came and asks for more.
    turns().await;
    let before = polled.load(SeqCst);
    assert!(before > 0, "the answer's stream was asked and waits");
    writes.lock().unwrap().reset = true;
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)));
    assert_eq!(polled.load(SeqCst), before + 1, "the stream is asked once more after the upload's read failed");
    let failed = tokio::time::timeout(SOON, result).await.unwrap().unwrap();
    assert_eq!(failed, Some(crate::h1::body::Broken::Reading.to_string()));
}

/// A stream that reads its request's upload through a `FuturesUnordered`, which polls the read
/// with a waker of its own (a child of the task's), and notes what the read ended with.
fn reading_through_a_set(body: Body, seen: Arc<std::sync::Mutex<Option<Option<String>>>>) -> Body {
    use futures_util::StreamExt;
    let mut reads = futures_util::stream::FuturesUnordered::new();
    reads.push(read_through(body));
    Body::from_stream(futures_util::stream::poll_fn(move |cx| match reads.poll_next_unpin(cx) {
        std::task::Poll::Ready(Some(ended)) => {
            *seen.lock().unwrap() = Some(ended);
            std::task::Poll::Ready(Some(Err::<Bytes, _>(std::io::Error::other("the upload failed"))))
        }
        std::task::Poll::Ready(None) => std::task::Poll::Ready(None),
        std::task::Poll::Pending => std::task::Poll::Pending,
    }))
}

/// An answer whose body reads the upload through a `FuturesUnordered` is that upload's reader on
/// the connection's own task, under a waker that is not the task's. When the upload's read fails,
/// the body is asked once more and its read is given the error (`Broken::Reading`). Before, a
/// waker other than the task's was taken to mean another reader, and the body was not asked:
/// the error its read waited for was lost with it.
#[tokio::test]
async fn an_answer_that_reads_its_upload_through_a_set_is_given_the_read_error() {
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    client.write_all(format!("POST / HTTP/1.1\r\n{HOST}content-length: 4\r\n\r\nx").as_bytes()).await.unwrap();
    let seen = Arc::new(std::sync::Mutex::new(None));
    let service = Does(|request: Request<Body>| Response::new(reading_through_a_set(request.into_body(), seen.clone())));
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert!(seen.lock().unwrap().is_none(), "the read waits for the rest of the upload");
    writes.lock().unwrap().reset = true;
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)));
    assert_eq!(*seen.lock().unwrap(), Some(Some(crate::h1::body::Broken::Reading.to_string())));
}

/// The same for a handler that reads its upload through a `FuturesUnordered` and has not
/// answered: it is polled once more, its read is given the error, and what it answers then is
/// not written. Before, it was dropped without that poll.
#[tokio::test]
async fn a_handler_that_reads_its_upload_through_a_set_is_given_the_read_error() {
    use futures_util::StreamExt;
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    client.write_all(format!("POST / HTTP/1.1\r\n{HOST}content-length: 4\r\n\r\nx").as_bytes()).await.unwrap();
    let seen = Arc::new(std::sync::Mutex::new(None));
    let service = tower::service_fn(|request: Request<Body>| {
        let seen = seen.clone();
        let inner = Box::pin(async move {
            let mut reads = futures_util::stream::FuturesUnordered::new();
            reads.push(read_through(request.into_body()));
            *seen.lock().unwrap() = reads.next().await;
            Ok::<_, std::convert::Infallible>(Response::new(Body::from("read")))
        });
        crate::watch::Answer { inner, watch: None, connect: false }
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert!(seen.lock().unwrap().is_none(), "the read waits for the rest of the upload");
    writes.lock().unwrap().reset = true;
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)));
    assert_eq!(*seen.lock().unwrap(), Some(Some(crate::h1::body::Broken::Reading.to_string())));
    assert!(writes.lock().unwrap().writes.is_empty(), "what it answered after the error is not written");
}

/// An answer's stream whose first piece is too large to copy, and which reads its upload on the
/// connection's own task: asked for what follows that piece while it waits to go, it reads the
/// upload until the read waits, then gives a heartbeat, which the connection holds (`ahead`)
/// behind a write that waits. When the upload's read then fails, the stream, which has not
/// ended, is asked once more and its read is given the error. Before, a piece held there was
/// taken to mean the body waited for nothing, and it was not asked.
#[tokio::test]
async fn a_stream_with_a_heartbeat_held_behind_a_stalled_write_is_given_the_read_error() {
    use std::task::Poll;
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    writes.lock().unwrap().block_write = true;
    client.write_all(format!("POST / HTTP/1.1\r\n{HOST}content-length: 4\r\n\r\nx").as_bytes()).await.unwrap();
    let seen = Arc::new(std::sync::Mutex::new(None::<String>));
    let service = Does(|request: Request<Body>| {
        let (seen, mut upload, mut step) = (seen.clone(), request.into_body(), 0);
        Response::new(Body::from_stream(futures_util::stream::poll_fn(move |cx| {
            use http_body::Body as _;
            step += 1;
            match step {
                1 => return Poll::Ready(Some(Ok(Bytes::from(vec![b'x'; 64 * 1024])))),
                2 => {
                    while let Poll::Ready(Some(Ok(_))) = std::pin::Pin::new(&mut upload).poll_frame(cx) {}
                    return Poll::Ready(Some(Ok(Bytes::from_static(b": heartbeat\n"))));
                }
                _ => {}
            }
            match std::pin::Pin::new(&mut upload).poll_frame(cx) {
                Poll::Ready(Some(Err(error))) => {
                    *seen.lock().unwrap() = Some(error.to_string());
                    Poll::Ready(Some(Err::<Bytes, _>(std::io::Error::other("the upload failed"))))
                }
                Poll::Ready(_) => Poll::Ready(None),
                Poll::Pending => Poll::Pending,
            }
        })))
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert!(writes.lock().unwrap().write_waiting, "the large piece waits to go");
    assert!(seen.lock().unwrap().is_none());
    writes.lock().unwrap().reset = true;
    assert!(matches!(poll_once(serving.as_mut()).await, Poll::Ready(None)));
    assert_eq!(*seen.lock().unwrap(), Some(crate::h1::body::Broken::Reading.to_string()));
}

/// A body that has ended, its end held (`ahead`) behind a write that waits, is not asked again
/// when the upload a task elsewhere reads fails: a body is not polled past its end.
#[tokio::test]
async fn an_ended_answer_is_not_asked_again_after_an_upload_read_error() {
    use std::task::Poll;
    let (io, mut client) = PipelineIo::new(0, usize::MAX).await;
    let writes = io.writes.clone();
    writes.lock().unwrap().block_write = true;
    client.write_all(format!("POST / HTTP/1.1\r\n{HOST}content-length: 4\r\n\r\nx").as_bytes()).await.unwrap();
    let (read, result) = tokio::sync::oneshot::channel();
    let read = std::sync::Mutex::new(Some(read));
    let polled = Arc::new(AtomicUsize::new(0));
    let service = Does(|request: Request<Body>| {
        let read = read.lock().unwrap().take().unwrap();
        tokio::spawn(async move { read.send(read_through(request.into_body()).await).unwrap() });
        let polled = polled.clone();
        Response::new(Body::from_stream(futures_util::stream::poll_fn(move |_| match polled.fetch_add(1, SeqCst) {
            0 => Poll::Ready(Some(Ok::<_, std::io::Error>(Bytes::from(vec![b'x'; 64 * 1024])))),
            1 => Poll::Ready(None),
            _ => panic!("a body is polled past its end"),
        })))
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    assert_eq!(polled.load(SeqCst), 2, "the body has ended behind the piece that waits");
    // The reader takes what came and asks for more, and the connection reads for it.
    turns().await;
    assert!(poll_once(serving.as_mut()).await.is_pending());
    writes.lock().unwrap().reset = true;
    assert!(matches!(poll_once(serving.as_mut()).await, Poll::Ready(None)));
    assert_eq!(polled.load(SeqCst), 2, "the ended body is not asked again");
    let failed = tokio::time::timeout(SOON, result).await.unwrap().unwrap();
    assert_eq!(failed, Some(crate::h1::body::Broken::Reading.to_string()));
}

/// A whole batch of answers waits behind a write that waits; the writer then takes bytes again
/// in the same poll that finds a read error (`UnexpectedEof`, a TLS stream's end without
/// `close_notify`). The batch is offered once and goes, and the connection ends. Before, the
/// look came before any write, and the batch was dropped with the connection.
#[tokio::test]
async fn a_batch_behind_a_stalled_write_goes_when_the_writer_is_ready_with_a_read_error() {
    let (io, mut client) = PipelineIo::new(16, usize::MAX).await;
    let writes = io.writes.clone();
    writes.lock().unwrap().block_write = true;
    let ending = AtomicBool::new(false);
    let mut answered = 0;
    let service = Does(|_| {
        answered += 1;
        Response::new(Body::from(format!("answer {answered}")))
    });
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    {
        let mut writes = writes.lock().unwrap();
        assert!(writes.write_waiting, "the batch waits to go");
        writes.block_write = false;
        writes.read_error = Some(std::io::ErrorKind::UnexpectedEof);
    }
    // The serving future has ended, and with it the connection's end of the socket.
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)));
    let mut got = String::new();
    tokio::time::timeout(SOON, client.read_to_string(&mut got)).await.unwrap().unwrap();
    // Each answer whole, in the order its request came, and nothing else.
    let expected: String = (1..=16)
        .map(|answer| {
            let body = format!("answer {answer}");
            format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\ndate: -\r\n\r\n{body}", body.len())
        })
        .collect();
    assert_eq!(dateless(&got), expected);
}

/// An IO whose reads give `input` and then wait for good, and whose shutdown waits `waits` times,
/// waking its task each time, before it is done: over TLS, a `close_notify` that takes a while to
/// go. With `waits` at `usize::MAX` the shutdown is never done and wakes nothing: a transport that
/// never takes the `close_notify`.
struct ShutsLate {
    input: &'static [u8],
    waits: usize,
    shutdowns: Arc<AtomicUsize>,
}

impl AsyncRead for ShutsLate {
    fn poll_read(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let this = self.get_mut();
        if this.input.is_empty() {
            return std::task::Poll::Pending;
        }
        let (given, rest) = this.input.split_at(this.input.len().min(buf.remaining()));
        buf.put_slice(given);
        this.input = rest;
        std::task::Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for ShutsLate {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::task::Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(self: std::pin::Pin<&mut Self>, _: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        let asked = self.shutdowns.fetch_add(1, SeqCst);
        if self.waits == usize::MAX {
            return std::task::Poll::Pending;
        }
        if asked < self.waits {
            cx.waker().wake_by_ref();
            return std::task::Poll::Pending;
        }
        std::task::Poll::Ready(Ok(()))
    }
}

/// A connection that waits for a request past the header timeout closes as one whose client is
/// done does, as on `main`: its shutdown (over TLS, the `close_notify`) is waited for, under the
/// send timeout. The header timeout is the server's own limit, not a read that failed, which ends
/// the connection without waiting. Before, the timeout's error was taken for a failed read, and
/// the shutdown was tried once and given up.
#[tokio::test]
async fn a_connection_idle_past_the_header_timeout_waits_for_its_shutdown() {
    let clock = crate::watch::Clock::start(Some(Duration::from_millis(50)), None).unwrap();
    let shutdowns = Arc::new(AtomicUsize::new(0));
    let io = ShutsLate { input: b"", waits: 2, shutdowns: shutdowns.clone() };
    let io = crate::watch::Watched { io, watch: Some(clock.watch()), _open: None };
    let ending = AtomicBool::new(false);
    let service = Does(|_: Request<Body>| -> Response { unreachable!("no request is sent") });
    let serving = crate::h1::serve(io, service, HTTP, None, false, &ending);
    assert!(tokio::time::timeout(SOON, serving).await.expect("the header timeout ends the connection").is_none());
    assert_eq!(shutdowns.load(SeqCst), 3, "the shutdown is asked until it is done");
}

/// A whole answer goes out while a task its handler started still reads the upload, and the
/// header timeout passes before the rest of the upload comes (the connection is idle from the
/// answer's flush). The task's read fails, by its next read (`dropped: false`) or, where it drops
/// the body instead, by the read past the rest (`dropped: true`); the header timeout is the
/// server's own limit, not a read the transport failed, so the connection closes as on `main`,
/// waiting for its shutdown, and under a send timeout (`send`) for no longer than that. Before,
/// the timeout's error was taken for a failed read there, and the shutdown was tried once, as
/// after a reset (`docs/design/078-own-http1.md#own-http1-half-close`).
async fn an_upload_read_past_the_header_timeout_closes_as_main_does(dropped: bool, send: Option<Duration>) {
    let name = format!("dropped: {dropped}, send timeout: {send:?}");
    let clock = crate::watch::Clock::start(Some(Duration::from_millis(50)), send).unwrap();
    let watch = clock.watch();
    let shutdowns = Arc::new(AtomicUsize::new(0));
    let input = b"POST / HTTP/1.1\r\nhost: localhost\r\ncontent-length: 4\r\n\r\nx";
    let waits = if send.is_some() { usize::MAX } else { 2 };
    let io = ShutsLate { input, waits, shutdowns: shutdowns.clone() };
    let io = crate::watch::Watched { io, watch: Some(watch.clone()), _open: None };
    let (read, result) = tokio::sync::oneshot::channel();
    let read = std::sync::Mutex::new(Some(read));
    let service = tower::service_fn(move |request: Request<Body>| {
        let (read, expiring) = (read.lock().unwrap().take().unwrap(), watch.clone());
        tokio::spawn(async move {
            let mut body = request.into_body();
            if !dropped {
                read.send(crate::body::to_bytes(body, 4).await.map(|_| ())).unwrap();
                return;
            }
            // The piece that came with the head, then nothing until the connection has expired.
            let piece = std::future::poll_fn(|cx| http_body::Body::poll_frame(std::pin::Pin::new(&mut body), cx)).await;
            assert!(piece.is_some_and(|piece| piece.is_ok()));
            while !expiring.expired() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            drop(body);
            read.send(Ok(())).unwrap();
        });
        let inner = std::future::ready(Ok::<_, std::convert::Infallible>(Response::new(Body::from("made"))));
        let head = watch.busy();
        crate::watch::Answer { inner, watch: Some((watch.clone(), head)), connect: false }
    });
    let ending = AtomicBool::new(false);
    let serving = crate::h1::serve(io, service, HTTP, send, false, &ending);
    assert!(tokio::time::timeout(SOON, serving).await.expect("the connection ends").is_none(), "{name}");
    let read = tokio::time::timeout(SOON, result).await.unwrap().unwrap();
    if dropped {
        read.unwrap();
    } else {
        use crate::h1::body::Broken;
        let error = read.expect_err("the task's read fails");
        assert_eq!(error.downcast_ref::<Broken>(), Some(&Broken::Reading), "{name}: {error:?}");
    }
    let asked = shutdowns.load(SeqCst);
    // Under a send timeout the IO is asked twice in a poll that waits (`Watched`), and once more
    // in the poll after the send timeout passed.
    if send.is_some() {
        assert!(asked > 2, "{name}: the shutdown is waited for until the send timeout: asked {asked} times");
    } else {
        assert_eq!(asked, 3, "{name}: the shutdown is asked until it is done");
    }
}

#[tokio::test]
async fn an_upload_read_past_the_header_timeout_waits_for_the_shutdown() {
    an_upload_read_past_the_header_timeout_closes_as_main_does(false, None).await;
}

#[tokio::test]
async fn an_upload_dropped_past_the_header_timeout_waits_for_the_shutdown() {
    an_upload_read_past_the_header_timeout_closes_as_main_does(true, None).await;
}

#[tokio::test]
async fn an_upload_read_past_the_header_timeout_waits_for_the_shutdown_under_the_send_timeout() {
    an_upload_read_past_the_header_timeout_closes_as_main_does(false, Some(Duration::from_millis(100))).await;
}

/// After a read error the answers already made are offered once, and the write side is shut
/// once without waiting: a shutdown that does not finish (over TLS, a `close_notify` its
/// transport does not take) does not hold the connection. Before, the offer that went was
/// followed by a wait for the shutdown, without bound under `send_timeout(None)`.
#[tokio::test]
async fn a_shutdown_that_waits_after_a_read_error_does_not_hold_the_connection() {
    let (io, mut client) = PipelineIo::new(2, usize::MAX).await;
    let writes = io.writes.clone();
    writes.lock().unwrap().shutdown_waits = true;
    let called = std::cell::Cell::new(0);
    let service = Does(|_| {
        called.set(called.get() + 1);
        if called.get() == 2 {
            writes.lock().unwrap().read_error = Some(std::io::ErrorKind::UnexpectedEof);
        }
        Response::new(Body::from("n"))
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)), "the connection ends at once");
    assert!(writes.lock().unwrap().shut, "the shutdown was tried");
    let mut got = String::new();
    tokio::time::timeout(SOON, client.read_to_string(&mut got)).await.unwrap().unwrap();
    assert_eq!(statuses(&got), [200], "{got}");
}

#[tokio::test]
async fn a_live_upload_gets_a_visible_failure_at_the_discard_cap_but_can_wait_just_below_it() {
    const CAP: usize = 24 * 1024;
    for bytes in [CAP, CAP - 1] {
        let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let (mut client, (io, _)) =
            tokio::try_join!(TcpStream::connect(listener.local_addr().unwrap()), listener.accept()).unwrap();
        let (dropped, observed) = tokio::sync::oneshot::channel();
        let (release, waiting) = tokio::sync::oneshot::channel();
        let start = std::sync::Mutex::new(Some((dropped, waiting)));
        let service = tower::service_fn(move |request: Request<Body>| {
            drop(request);
            let (dropped, waiting) = start.lock().unwrap().take().unwrap();
            let inner = Box::pin(async move {
                dropped.send(()).unwrap();
                waiting.await.unwrap();
                Ok::<_, std::convert::Infallible>(Response::new(Body::from("slow")))
            });
            crate::watch::Answer { inner, watch: None, connect: false }
        });
        let server = tokio::spawn(async move {
            assert!(crate::h1::serve(io, service, HTTP, Some(Duration::from_secs(1)), false, &AtomicBool::new(false))
                .await
                .is_none());
        });
        client.write_all(format!("POST / HTTP/1.1\r\n{HOST}content-length: 32768\r\n\r\n").as_bytes()).await.unwrap();
        tokio::time::timeout(SOON, observed).await.unwrap().unwrap();
        client.write_all(&vec![b'x'; bytes]).await.unwrap();
        if bytes < CAP {
            tokio::time::sleep(Duration::from_millis(1250)).await;
            release.send(()).unwrap();
        }
        let (got, closed) = read(&mut client, SOON).await;
        assert!(closed, "the abandoned upload's connection closes behind its reply: {got}");
        assert_eq!(statuses(&got), [if bytes == CAP { 503 } else { 200 }], "{bytes}: {got}");
        tokio::time::timeout(SOON, server).await.unwrap().unwrap();
    }
}

#[tokio::test]
async fn a_live_pipeline_keeps_its_slow_handler() {
    a_live_pipeline_keeps_its_slow_work(false).await;
}

#[tokio::test]
async fn a_live_pipeline_keeps_its_quiet_stream() {
    a_live_pipeline_keeps_its_slow_work(true).await;
}

async fn a_live_pipeline_keeps_its_slow_work(streaming: bool) {
    let (started, waiting) = tokio::sync::oneshot::channel();
    let started = Arc::new(std::sync::Mutex::new(Some(started)));
    let handler = move || {
        let started = started.lock().unwrap().take().unwrap();
        async move {
            let wait = async move {
                started.send(()).unwrap();
                tokio::time::sleep(Duration::from_secs(2)).await;
                Ok::<_, std::io::Error>(Bytes::from_static(b"slow"))
            };
            if streaming {
                Body::from_stream(futures_util::stream::once(wait))
            } else {
                Body::from(wait.await.unwrap())
            }
        }
    };
    let table = Table::new().route("/", get(|| async { "hi" })).route("/slow", get(handler));
    let app = App::new(Routes::from(table)).deadline(None).send_timeout(Duration::from_secs(1));
    let served = Served::start(app, true).await;
    let mut client = TcpStream::connect(served.addr).await.unwrap();
    client.write_all(format!("GET /slow HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
    tokio::time::timeout(SOON, waiting).await.unwrap().unwrap();
    client.write_all(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n").as_bytes()).await.unwrap();
    let (got, closed) = read(&mut client, SOON).await;
    assert!(
        closed && statuses(&got) == [200, 200] && got.contains("slow") && got.ends_with("hi"),
        "streaming: {streaming}: {got}"
    );
    served.stop().await;
}

#[tokio::test]
async fn a_waiting_request_does_not_split_the_malformed_head_behind_it() {
    let (io, mut client) = PipelineIo::new(1, usize::MAX).await;
    let (answer, released) = tokio::sync::oneshot::channel();
    let released = std::cell::RefCell::new(Some(released));
    let service = tower::service_fn(|_: Request<Body>| {
        let released = released.take().unwrap();
        let inner = Box::pin(async move {
            released.await.unwrap();
            Ok::<_, std::convert::Infallible>(Response::new(Body::from("first")))
        });
        crate::watch::Answer { inner, watch: None, connect: false }
    });
    let ending = AtomicBool::new(false);
    let mut serving = std::pin::pin!(crate::h1::serve(io, service, HTTP, None, false, &ending));
    assert!(poll_once(serving.as_mut()).await.is_pending());
    client.write_all(b"GET / HTTP/1.1\r\nnot a header\r\n").await.unwrap();
    client.shutdown().await.unwrap();
    // Let the server look at the bytes behind the first head while the handler is still held.
    assert!(poll_once(serving.as_mut()).await.is_pending());
    answer.send(()).unwrap();
    assert!(matches!(poll_once(serving.as_mut()).await, std::task::Poll::Ready(None)));
    let mut got = String::new();
    tokio::time::timeout(SOON, client.read_to_string(&mut got)).await.unwrap().unwrap();
    assert_eq!(statuses(&got), [200, 400], "{got}");
}

#[tokio::test]
async fn a_closing_answer_is_followed_by_eof_even_with_unread_input() {
    let (started, waiting) = tokio::sync::oneshot::channel();
    let (answer, released) = tokio::sync::oneshot::channel();
    let gates = Arc::new(std::sync::Mutex::new(Some((started, released))));
    let slow = move || {
        let (started, released) = gates.lock().unwrap().take().unwrap();
        async move {
            started.send(()).unwrap();
            released.await.unwrap();
            "closing"
        }
    };
    let served = Served::start(App::new(Routes::from(Table::new().route("/", get(slow)))), true).await;
    let mut client = TcpStream::connect(served.addr).await.unwrap();
    client.write_all(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n").as_bytes()).await.unwrap();
    tokio::time::timeout(SOON, waiting).await.unwrap().unwrap();
    client.write_all(GET.repeat(512).as_bytes()).await.unwrap();
    client.shutdown().await.unwrap();
    answer.send(()).unwrap();
    let mut wire = String::new();
    tokio::time::timeout(SOON, client.read_to_string(&mut wire)).await.unwrap().expect("clean EOF, not a reset");
    assert_eq!(statuses(&wire), [200], "{wire}");
    assert!(wire.ends_with("closing"), "{wire}");
    served.stop().await;
}

/// A closing answer is delivered whole when unread input is behind its request, even where most
/// of it is still in the server's send queue as the connection closes. Closing a socket with
/// unread input resets it, and the reset drops what the kernel had yet to send; a socket whose
/// input was read and dropped first ends with the FIN its shutdown sent, and the kernel goes on
/// delivering the answer after the server has let go of it. So the client here takes in only a
/// few KiB of a larger answer and reads nothing until the server has closed the socket, which
/// it knows when a second connection is served under a cap of one (`Watched` closes the socket
/// before giving its place back).
#[tokio::test]
async fn a_closing_answer_still_queued_to_send_is_not_reset_by_unread_input() {
    // The server must queue the whole answer and shut its side before it closes, without the
    // client reading: so the answer fits well inside the send buffer Linux gives a new TCP socket
    // by default (16 KiB, the middle value of `tcp_wmem`, which only grows from there unless an
    // app sets it), and is still three times what the client's 4 KiB receive buffer takes in.
    const SIZE: usize = 12 * 1024;
    let body = Bytes::from(vec![b'x'; SIZE]);
    let large = move || {
        let body = body.clone();
        async move { body }
    };
    let table = Table::new().route("/", get(|| async { "hi" })).route("/large", get(large));
    let served = Served::start(App::new(Routes::from(table)).max_connections(1), true).await;
    // Set before connecting, so the window the client offers is a few KiB from the start.
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.set_recv_buffer_size(4096).unwrap();
    let mut client = socket.connect(served.addr).await.unwrap();
    // Past the server's first read, so some is still unread in the kernel at the close, and well
    // under what a close reads past.
    let unread = GET.repeat(228);
    let request = format!("GET /large HTTP/1.1\r\n{HOST}connection: close\r\n\r\n{unread}");
    client.write_all(request.as_bytes()).await.unwrap();
    let got = served.closed(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n")).await;
    assert_eq!(statuses(&got), [200], "the first connection has closed: {got}");
    let mut wire = Vec::new();
    let read = tokio::time::timeout(SOON, client.read_to_end(&mut wire)).await.expect("the answer ends");
    assert!(read.is_ok(), "clean EOF, not a reset, after {} bytes: {read:?}", wire.len());
    let head = find(&wire, b"\r\n\r\n").expect("a whole head") + 4;
    assert!(wire.starts_with(b"HTTP/1.1 200 "), "{}", String::from_utf8_lossy(&wire[..head]));
    assert_eq!(wire.len() - head, SIZE, "the whole body");
    assert!(wire[head..].iter().all(|&byte| byte == b'x'));
    served.stop().await;
}

#[tokio::test]
async fn a_client_that_leaves_without_its_body_releases_its_handler_or_stream() {
    for framing in ["content-length: 5", "transfer-encoding: chunked"] {
        for reset in [false, true] {
            for streaming in [false, true] {
                let (entered, waiting) = tokio::sync::oneshot::channel();
                let entered = Arc::new(std::sync::Mutex::new(Some(entered)));
                let handler = move |signal: crate::Signal| {
                    let entered = entered.lock().unwrap().take().unwrap();
                    async move {
                        entered.send(signal.clone()).unwrap();
                        if streaming {
                            Body::from_stream(futures_util::stream::pending::<Result<Bytes, std::io::Error>>())
                        } else {
                            signal.aborted().await;
                            Body::from("unreachable")
                        }
                    }
                };
                let table = Table::new().route("/", get(|| async { "hi" })).route("/hold", crate::router::post(handler));
                let send_timeout = if reset { Duration::from_secs(30) } else { Duration::from_millis(250) };
                let app = App::new(Routes::from(table)).max_connections(1).deadline(None).send_timeout(send_timeout);
                let served = Served::start(app, true).await;
                let mut client = TcpStream::connect(served.addr).await.unwrap();
                client.write_all(format!("POST /hold HTTP/1.1\r\n{HOST}{framing}\r\n\r\n").as_bytes()).await.unwrap();
                let signal = tokio::time::timeout(SOON, waiting).await.unwrap().unwrap();
                if streaming {
                    assert!(until(&mut client, "\r\n\r\n").await.starts_with("HTTP/1.1 200 "));
                }
                if reset {
                    client.set_zero_linger().unwrap();
                }
                drop(client);
                let mode = format!("{framing}; reset: {reset}; streaming: {streaming}");
                if !streaming {
                    let reason = tokio::time::timeout(SOON, signal.aborted()).await.expect(&mode);
                    assert_eq!(reason, crate::Abort::Disconnected, "{mode}");
                }
                let got = served.closed(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n")).await;
                assert_eq!(statuses(&got), [200], "{mode}");
                served.stop().await;
            }
        }
    }
}

#[tokio::test]
async fn a_quiet_stream_releases_its_connection_after_a_clean_client_close() {
    let stream = || async { Body::from_stream(futures_util::stream::pending::<Result<Bytes, std::io::Error>>()) };
    let table = Table::new().route("/", get(|| async { "hi" })).route("/stream", get(stream));
    let app = App::new(Routes::from(table)).max_connections(1).send_timeout(Duration::from_millis(250));
    let served = Served::start(app, true).await;
    let mut client = TcpStream::connect(served.addr).await.unwrap();
    client.write_all(format!("GET /stream HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
    // Read the head before closing, so the socket has nothing unread that would cause a reset.
    let mut head = Vec::new();
    tokio::time::timeout(SOON, async {
        while !head.ends_with(b"\r\n\r\n") {
            head.push(client.read_u8().await.unwrap());
        }
    })
    .await
    .unwrap();
    assert!(head.starts_with(b"HTTP/1.1 200 "));
    let mut second = TcpStream::connect(served.addr).await.unwrap();
    second.write_all(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n").as_bytes()).await.unwrap();
    let (got, closed) = read(&mut second, Duration::from_millis(400)).await;
    assert!(!closed && got.is_empty(), "a quiet body with an open client keeps its connection");
    drop(client);
    let (got, closed) = read(&mut second, SOON).await;
    assert!(closed && statuses(&got) == [200], "the quiet body no longer holds the only connection: {got}");
    served.stop().await;
}

#[tokio::test]
async fn a_handler_without_a_deadline_releases_its_connection_after_its_client_closes() {
    use std::sync::Mutex;
    use tokio::sync::oneshot;
    for reset in [false, true] {
        let (started, waiting) = oneshot::channel();
        let started = Arc::new(Mutex::new(Some(started)));
        let wait = move |signal: crate::Signal| {
            started.lock().unwrap().take().unwrap().send(signal.clone()).unwrap();
            async move {
                signal.aborted().await;
                "never sent"
            }
        };
        let table = Table::new().route("/", get(|| async { "hi" })).route("/wait", get(wait));
        let send_timeout = if reset { Duration::from_secs(30) } else { Duration::from_millis(250) };
        let app =
            App::new(Routes::from(table)).max_connections(1).max_request_head(700).deadline(None).send_timeout(send_timeout);
        let served = Served::start(app, true).await;
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(format!("GET /wait HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
        let signal = tokio::time::timeout(SOON, waiting).await.unwrap().unwrap();
        if reset {
            client.set_zero_linger().unwrap();
        }
        drop(client);
        let reason = tokio::time::timeout(SOON, signal.aborted()).await.expect("the waiting handler is dropped");
        assert_eq!(reason, crate::Abort::Disconnected, "reset: {reset}");
        let got = served.closed(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n")).await;
        assert_eq!(statuses(&got), [200], "the handler no longer holds the only connection");
        served.stop().await;
    }
}

/// A browser that aborts a fetch, and a proxy whose own client left, close the connection with
/// a FIN, which reads as a half-close does (#3085 Corten keeps a cancelled request's upstream
/// call running after the client's FIN, where ASP.NET and Express cancel it). On Linux the
/// handler such a client left waiting is dropped a round trip after the close, not at the quiet
/// bound or the deadline: the `100 Continue` the connection writes ahead of its answer draws
/// the closed socket's reset (`docs/design/078-own-http1.md#own-http1-half-close`). Both orders: the close
/// sent once the handler waits, and sent right behind the request, before the connection has
/// polled the handler. The connection's place is given back with it. Before the change the
/// handler, with no deadline and a 30-second send timeout, held the only connection past the
/// 2-second bound here.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_client_that_closes_while_its_handler_waits_drops_the_handler_at_once() {
    use std::sync::Mutex;
    use tokio::sync::oneshot;
    for behind in [false, true] {
        let (started, waiting) = oneshot::channel();
        let started = Arc::new(Mutex::new(Some(started)));
        // Stands for a call to another service, which only dropping its future stops.
        let upstream = move |signal: crate::Signal| {
            started.lock().unwrap().take().unwrap().send(signal).unwrap();
            std::future::pending::<&'static str>()
        };
        let table = Table::new().route("/", get(|| async { "hi" })).route("/upstream", get(upstream));
        let app = App::new(Routes::from(table)).max_connections(1).deadline(None).send_timeout(Duration::from_secs(30));
        let served = Served::start(app, true).await;
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(format!("GET /upstream HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
        let signal = if behind {
            drop(client);
            tokio::time::timeout(SOON, waiting).await.unwrap().unwrap()
        } else {
            let signal = tokio::time::timeout(SOON, waiting).await.unwrap().unwrap();
            drop(client);
            signal
        };
        let reason = tokio::time::timeout(Duration::from_secs(2), signal.aborted())
            .await
            .unwrap_or_else(|_| panic!("behind: {behind}: the waiting handler is dropped within 2 s of the close"));
        assert_eq!(reason, crate::Abort::Disconnected, "behind: {behind}");
        let got = served.closed(format!("GET / HTTP/1.1\r\n{HOST}connection: close\r\n\r\n")).await;
        assert_eq!(statuses(&got), [200], "behind: {behind}: the handler no longer holds the only connection");
        served.stop().await;
    }
}

/// On a plain TCP socket, Corten's own connection looks for its client's end before each handler
/// without leaving its waker with the socket (`crate::h1::TRIED_LOOKS`), and a handler that waits
/// still has its client's going wake the connection: requests answered at once on a connection
/// kept alive, then one whose handler waits and whose client goes, with a reset or with a FIN
/// (which the probe's reset follows). The waiting handler is dropped a round trip after it.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_plain_connection_looks_before_each_handler_without_a_waker_and_still_hears_its_client_go() {
    use std::sync::Mutex;
    use tokio::sync::oneshot;
    for reset in [false, true] {
        let (started, waiting) = oneshot::channel();
        let started = Arc::new(Mutex::new(Some(started)));
        let upstream = move |signal: crate::Signal| {
            started.lock().unwrap().take().unwrap().send(signal).unwrap();
            std::future::pending::<&'static str>()
        };
        let table = Table::new().route("/", get(|| async { "hi" })).route("/upstream", get(upstream));
        let app = App::new(Routes::from(table)).deadline(None).send_timeout(Duration::from_secs(30));
        let served = Served::start(app, true).await;
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        crate::h1::TRIED_LOOKS.set(0);
        for _ in 0..3 {
            client.write_all(format!("GET / HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
            assert_eq!(statuses(&one(&mut client).await), [200], "reset: {reset}");
        }
        client.write_all(format!("GET /upstream HTTP/1.1\r\n{HOST}\r\n").as_bytes()).await.unwrap();
        let signal = tokio::time::timeout(SOON, waiting).await.unwrap().unwrap();
        assert_eq!(crate::h1::TRIED_LOOKS.get(), 4, "reset: {reset}: each look before a handler leaves no waker");
        if reset {
            client.set_zero_linger().unwrap();
        }
        drop(client);
        let reason = tokio::time::timeout(Duration::from_secs(2), signal.aborted())
            .await
            .unwrap_or_else(|_| panic!("reset: {reset}: the waiting handler is dropped within 2 s of its client's going"));
        assert_eq!(reason, crate::Abort::Disconnected, "reset: {reset}");
        served.stop().await;
    }
}

/// Before it yields after 16 answers in a row, Corten's own connection on a plain TCP socket makes
/// the look that leaves its waker with the socket (`crate::h1::WAKER_LOOKS`), where the look
/// before the last handler was the plain one, which leaves none (`crate::h1::TRIED_LOOKS`):
/// without it, 64 connections writing 16 requests at a time made about half again as many
/// `epoll_wait` calls. Of 16 requests written together, the first 15 have the next unread behind
/// them and make no look; the last makes the plain one, and the yield after its answer the one
/// that leaves the waker; twice.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_plain_connection_leaves_its_waker_with_the_socket_before_it_yields() {
    let app = App::new(Routes::from(Table::new().route("/", get(|| async { "hi" }))))
        .deadline(None)
        .send_timeout(Duration::from_secs(30));
    let served = Served::start(app, true).await;
    let mut client = TcpStream::connect(served.addr).await.unwrap();
    crate::h1::TRIED_LOOKS.set(0);
    crate::h1::WAKER_LOOKS.set(0);
    for round in 1..=2 {
        client.write_all(format!("GET / HTTP/1.1\r\n{HOST}\r\n").repeat(16).as_bytes()).await.unwrap();
        assert_eq!(statuses(&several(&mut client, 16).await), [200; 16], "round {round}");
        let looks = (crate::h1::TRIED_LOOKS.get(), crate::h1::WAKER_LOOKS.get());
        assert_eq!(looks, (round, round), "round {round}: (plain looks, looks that leave the waker)");
    }
    served.stop().await;
}

/// A client that closes only its sending side still reads its answer, behind the probe on
/// HTTP/1.1 and with none on HTTP/1.0, to which no `1xx` may go (RFC 9110, section 15.2). Its
/// handler waits through the connection's looks for a reset and is not dropped.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_half_closed_client_reads_its_answer_behind_the_probe() {
    let wait = || async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        "waited"
    };
    let app = App::new(Routes::from(Table::new().route("/wait", get(wait)))).send_timeout(Duration::from_secs(30));
    let served = Served::start(app, true).await;
    for version in ["1.1", "1.0"] {
        let mut client = TcpStream::connect(served.addr).await.unwrap();
        client.write_all(format!("GET /wait HTTP/{version}\r\n{HOST}\r\n").as_bytes()).await.unwrap();
        client.shutdown().await.unwrap();
        let (got, closed) = read(&mut client, SOON).await;
        assert!(closed, "HTTP/{version}: the connection closes behind the answer: {got}");
        let answer = match version {
            "1.1" => got.strip_prefix("HTTP/1.1 100 Continue\r\n\r\n").unwrap_or_else(|| panic!("the probe comes first: {got}")),
            _ => got.as_str(),
        };
        assert_eq!(statuses(answer), [200], "HTTP/{version}: one answer behind at most one probe: {got}");
        assert!(answer.ends_with("waited"), "HTTP/{version}: the whole answer: {got}");
    }
    served.stop().await;
}

/// The 500 a connection sends in place of an interim answer (a handler answered with a `1xx`,
/// which cannot be an answer) has none of that answer's headers, on both connections: hyper's
/// drops them all, and so does Corten's. So a caching header the handler or a middleware put on
/// it does not reach a failure the connection made, which nothing above the connection could
/// mark as never shared (`tests::cache::corten_makes_its_failures_through_the_constructors_that_mark_them`
/// lists it for that reason). Corten's says `connection: close`, its own and not the answer's:
/// the connection ends after it (RFC 9112 9.6).
#[tokio::test]
async fn the_500_in_place_of_an_interim_answer_has_none_of_the_answer_s_headers() {
    let shared = || async {
        let cached = |name: &'static str| (::http::HeaderName::from_static(name), "public, max-age=60");
        (
            StatusCode::PROCESSING,
            [cached("cache-control"), cached("cdn-cache-control"), cached("surrogate-control")],
            "not an answer",
        )
    };
    let mut answers = Vec::new();
    for own in BOTH {
        let served = Served::start(App::new(Routes::from(Table::new().route("/interim", get(shared)))), own).await;
        let got = served.closed(format!("GET /interim HTTP/1.1\r\n{HOST}\r\n")).await;
        assert_eq!(statuses(&got), [500], "own: {own}: {got}");
        let lines: Vec<&str> = got.lines().skip(1).take_while(|line| !line.is_empty()).collect();
        let names: Vec<&str> = lines.iter().filter_map(|line| line.split(':').next()).collect();
        let expected: &[&str] = if own { &["connection", "content-length", "date"] } else { &["content-length", "date"] };
        assert_eq!(names, expected, "own: {own}: {got}");
        answers.push(dateless(&got).replacen("connection: close\r\n", "", 1));
        served.stop().await;
    }
    assert_eq!(answers[1], answers[0]);
}

/// A header name longer than `http` takes one (65,535 bytes), which a head can hold only under a
/// limit an app raised past 64 KiB, is refused by both connections as hyper refuses it: with
/// 431, as a head too long, though the head is shorter than the app's limit (hyper's
/// `record_header_indices` refuses a name of 64 KiB before it makes a `HeaderName` of it). A
/// name of the longest length is taken by both. (Corten's connection answered 400 before: it
/// refused the name where `HeaderName` did.)
#[tokio::test]
async fn a_header_name_longer_than_http_takes_is_refused_as_hyper_refuses_it() {
    let app = || App::new(routes()).max_request_head(128 * 1024);
    let hyper = Served::start(app(), false).await;
    let own = Served::start(app(), true).await;
    let named = |length: usize| format!("GET / HTTP/1.1\r\n{HOST}{}: 1\r\n\r\n", "n".repeat(length));
    for before in [0, 2] {
        let longer = GET.repeat(before) + &named(65_536);
        let (theirs, ours) = (hyper.closed(&longer).await, own.closed(&longer).await);
        let mut expected = vec![200; before];
        expected.push(431);
        assert_eq!(statuses(&theirs), expected, "hyper's, behind {before}: {theirs}");
        assert_eq!(dateless(&ours), dateless(&theirs), "behind {before}");
    }
    let longest = named(65_535) + &last();
    let (theirs, ours) = (hyper.closed(&longest).await, own.closed(&longest).await);
    assert_eq!(statuses(&ours), [200, 200], "{ours}");
    assert_eq!(dateless(&ours), dateless(&theirs));
    hyper.stop().await;
    own.stop().await;
}

/// The names `h1::head` takes by their bytes, each in the two spellings it takes them in: all
/// lower case, and the usual capitalization on the wire.
const USUAL_NAMES: &[(&str, &str)] = &[
    ("host", "Host"),
    ("user-agent", "User-Agent"),
    ("accept", "Accept"),
    ("accept-language", "Accept-Language"),
    ("accept-encoding", "Accept-Encoding"),
    ("connection", "Connection"),
    ("content-length", "Content-Length"),
    ("content-type", "Content-Type"),
    ("transfer-encoding", "Transfer-Encoding"),
    ("cookie", "Cookie"),
    ("referer", "Referer"),
    ("origin", "Origin"),
    ("range", "Range"),
    ("if-match", "If-Match"),
    ("upgrade", "Upgrade"),
    ("sec-websocket-key", "Sec-WebSocket-Key"),
    ("sec-websocket-version", "Sec-WebSocket-Version"),
    ("upgrade-insecure-requests", "Upgrade-Insecure-Requests"),
    ("if-none-match", "If-None-Match"),
    ("sec-fetch-site", "Sec-Fetch-Site"),
    ("sec-fetch-mode", "Sec-Fetch-Mode"),
    ("sec-fetch-dest", "Sec-Fetch-Dest"),
    ("sec-fetch-user", "Sec-Fetch-User"),
    ("sec-ch-ua", "Sec-Ch-Ua"),
    ("sec-ch-ua-mobile", "Sec-Ch-Ua-Mobile"),
    ("sec-ch-ua-platform", "Sec-Ch-Ua-Platform"),
    ("priority", "Priority"),
    ("purpose", "Purpose"),
    ("corten", "Corten"),
    ("expect", "Expect"),
];

/// The request Corten's connection makes of `head`, a whole head, scanned as the connection
/// scans one.
fn built(head: &str) -> Result<crate::h1::head::Head, crate::h1::head::Refusal> {
    built_with_body(head, &mut None)
}

fn built_with_body(
    head: &str,
    body: &mut Option<crate::h1::head::Said>,
) -> Result<crate::h1::head::Head, crate::h1::head::Refusal> {
    let limit = 64 * 1024;
    let bytes = Bytes::copy_from_slice(head.as_bytes());
    let mut indices = Vec::new();
    let scanned = crate::h1::head::scan(&bytes, limit, &mut indices)?.expect("a whole head");
    assert_eq!(scanned.len, bytes.len(), "{head:?} is one head");
    crate::h1::head::build_mapped(bytes, scanned, &indices, &mut None, body)
}

/// A head's lines as a request's map holds them: each name's text and each value, in the map's
/// order.
fn lines(headers: &::http::HeaderMap) -> Vec<(String, String)> {
    headers
        .iter()
        .map(|(name, value)| (name.as_str().to_owned(), String::from_utf8_lossy(value.as_bytes()).into_owned()))
        .collect()
}

/// A value a head may give the name `name` in any spelling: the framing names need one they can
/// frame a request with.
fn usual_value(name: &str) -> &'static str {
    match name.to_ascii_lowercase().as_str() {
        "content-length" => "0",
        "transfer-encoding" => "chunked",
        "host" => "localhost",
        _ => "v",
    }
}

fn usual_name_spellings() -> impl Iterator<Item = String> {
    USUAL_NAMES.iter().flat_map(|(lower, capitals)| {
        let mixed = lower.chars().enumerate().map(|(at, c)| if at % 2 == 1 { c.to_ascii_uppercase() } else { c }).collect();
        [lower.to_string(), capitals.to_string(), lower.to_ascii_uppercase(), mixed]
    })
}

/// Every name the connection takes by its bytes, in both spellings it takes and in two it leaves
/// to `http` (upper case and mixed), and names it does not take, those close to one it does
/// included, is the `HeaderName` `http` makes of it: equal to it, with its text, and found in the
/// map by it, so a request reads as it did when `HeaderName::from_bytes` made every name.
#[test]
fn a_header_name_is_the_one_http_makes_of_it_however_it_is_spelled() {
    let others = [
        "x-a",
        "X-Trace-Number",
        "cache-control",
        "Cache-Control",
        "pragma",
        "if-modified-since",
        "Sec-Fetch-Sit",
        "sec-fetch-sites",
        "Sec-CH-UA",
        "Sec-CH-UA-Platform",
        "sec-ch-ua-model",
        "purposes",
        "hosts",
        "Hos",
        "corten-page",
    ];
    for name in usual_name_spellings().chain(others.map(str::to_owned)) {
        let sent = usual_value(&name);
        let head = built(&format!("GET / HTTP/1.1\r\n{name}: {sent}\r\n\r\n")).expect(&name);
        let made = ::http::HeaderName::from_bytes(name.as_bytes()).unwrap();
        let (got, value) = head.parts.headers.iter().next().expect(&name);
        assert_eq!(got, &made, "{name}");
        assert_eq!(got.as_str(), made.as_str(), "{name}");
        assert_eq!(value, sent, "{name}");
        assert_eq!(head.parts.headers.get(&made), Some(value), "{name}");
        assert_eq!(head.parts.headers.len(), 1, "{name}");
    }
}

/// A head's names are classed as the plan's own scan classes them, in any spelling, wherever
/// they come, the names the connection takes by their bytes included: the stages decline on a
/// name outside the plan's list, and admit the rest, without the plan reading a name.
#[test]
fn a_head_notes_its_names_as_a_planned_read_classes_them() {
    use crate::app::PlannedRead;
    let noted = |head: &str| {
        let made = built(head).expect(head);
        // What the connection notes for its service's call with the request.
        let names = made.names;
        assert_ne!(names & PlannedRead::READ, 0, "{head}");
        // An `Accept-Encoding` value's mark beside them (`PlannedRead::CODED`), and the mark of
        // an `Origin` or `Sec-Fetch-Site` line (`PlannedRead::SITED`).
        (
            names & !(PlannedRead::CODED | PlannedRead::SITED),
            made.parts.headers.keys().fold(PlannedRead::READ, |names, name| names | PlannedRead::names(name)),
        )
    };
    let declined = [
        "Proxy-Authorization",
        "Origin",
        "If-Match",
        "If-None-Match",
        "If-Modified-Since",
        "If-Unmodified-Since",
        "If-Range",
        "Range",
        "X-Api-Key",
        "Forwarded",
        "Expect",
    ];
    for name in declined {
        for spelling in [name.to_owned(), name.to_ascii_lowercase(), name.to_ascii_uppercase()] {
            let head =
                format!("GET / HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\n{spelling}: v\r\nAccept: */*\r\n\r\n");
            let (names, scanned) = noted(&head);
            assert_ne!(names & PlannedRead::DECLINES, 0, "{spelling}");
            assert_eq!(names, scanned, "{spelling}");
        }
    }
    let admitted = [
        "Sec-Fetch-Mode",
        "sec-ch-ua-platform",
        "PRIORITY",
        "X-Forwarded-For",
        "Referer",
        "Pragma",
        "Cookie",
        "COOKIE",
        "Authorization",
        "authorization",
    ];
    let others = ["If-Other", "Ranges", "Origins", "Proxy-Authenticate", "Set-Cookie", "Sec-Fetch-Other"];
    for name in usual_name_spellings().chain(admitted.into_iter().chain(others).map(str::to_owned)) {
        let value = usual_value(&name);
        let (names, scanned) = noted(&format!("GET / HTTP/1.1\r\nHost: localhost\r\n{name}: {value}\r\n\r\n"));
        assert_eq!(names, scanned, "{name}");
    }
    for name in admitted {
        assert_eq!(noted(&format!("GET / HTTP/1.1\r\nHost: localhost\r\n{name}: v\r\n\r\n")).0, PlannedRead::READ, "{name}");
    }
}

/// A head with an `Origin` or `Sec-Fetch-Site` line, in any spelling, is marked as one the write's
/// same-origin check reads, and only such a head: a write without the mark is admitted unread
/// (`PlannedWrite::admits`), so a line the mark missed would skip the check.
#[test]
fn a_head_marks_the_lines_the_same_origin_check_reads() {
    use crate::app::PlannedRead;
    let marked = |line: &str| {
        let head = format!("POST / HTTP/1.1\r\nHost: localhost\r\n{line}\r\nContent-Length: 0\r\n\r\n");
        built(&head).expect(&head).names & PlannedRead::SITED != 0
    };
    for name in ["Origin", "Sec-Fetch-Site"] {
        for spelling in [name.to_owned(), name.to_ascii_lowercase(), name.to_ascii_uppercase()] {
            assert!(marked(&format!("{spelling}: http://localhost")), "{spelling}");
        }
    }
    for line in ["Sec-Fetch-Mode: cors", "Origins: x", "Sec-Fetch-Sites: x", "Referer: http://localhost/", "X-Origin: x"] {
        assert!(!marked(line), "{line}");
    }
    let head = "POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\n\r\n";
    assert_eq!(built(head).expect(head).names & PlannedRead::SITED, 0);
}

/// What the connection notes of a write's names declines it exactly where the write plan's own
/// scan of its fields does (`PlannedWrite::accepts_fields`), so a write the router sends to the
/// stages from the note before asking the plan is one the plan would have sent there: a write's
/// type, framing, `Origin` and every coding offer are admitted.
#[test]
fn a_heads_note_declines_a_write_where_the_write_plans_scan_does() {
    use crate::app::PlannedWrite;
    let fields: [(&[&str], bool); 24] = [
        (&[], true),
        (&["Origin: http://localhost"], true),
        (&["User-Agent: curl/8.23.0", "Accept: */*"], true),
        (&["Accept: application/json"], true),
        (&["Accept: text/html"], false),
        (&["Accept-Encoding: identity"], true),
        (&["ACCEPT-ENCODING: IDENTITY"], true),
        (&["Accept-Encoding: gzip, deflate"], true),
        (&["Accept-Encoding: identity", "Accept-Encoding: br"], true),
        (&["Connection: keep-alive"], true),
        (&["Connection: upgrade"], false),
        (&["Cookie: a=b", "Authorization: Bearer x", "Referer: http://localhost/"], true),
        (&["Sec-Fetch-Mode: cors", "Priority: u=1", "X-Forwarded-For: x"], true),
        (&["X-Request-Id: 1", "Traceparent: 00-1-2-01"], false),
        (&["User-Agent: curl/8.23.0", "Accept: */*", "X-Api-Key: probe"], false),
        (&["x-api-key: probe"], false),
        (&["Expect: 100-continue"], false),
        (&["If-None-Match: \"a\""], false),
        (&["If-Match: \"a\""], false),
        (&["Range: bytes=0-1"], false),
        (&["Upgrade: h2c"], false),
        (&["Forwarded: for=x"], false),
        (&["Proxy-Authorization: x"], false),
        (&["Purpose: prefetch"], false),
    ];
    for (more, admitted) in fields {
        let head = format!(
            "POST / HTTP/1.1\r\nHost: localhost\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n{}\r\n",
            more.iter().map(|field| format!("{field}\r\n")).collect::<String>()
        );
        let made = built(&head).expect(&head);
        let headers = &made.parts.headers;
        assert_eq!(PlannedWrite::accepts_fields(headers), admitted, "{more:?}");
        assert_eq!(PlannedWrite::accepts_noted(headers, made.names), admitted, "{more:?}");
    }
}

/// A refused head leaves no note on its thread, nor does a request once its connection has
/// called its service with it, so neither can class the names of a read the thread serves next.
#[tokio::test]
async fn a_refused_or_answered_head_leaves_no_note_of_its_names() {
    let refused = "GET / HTTP/1.1\r\nHost: localhost\r\nCookie: a=b\r\nContent-Length: x\r\n\r\n";
    assert!(built(refused).is_err());
    assert_eq!(crate::h1::names(), 0);
    // The server's tasks run on this thread, which holds the note they would leave.
    let server = Served::start(App::new(routes()), true).await;
    let answer = server.closed(refused).await;
    assert_eq!(statuses(&answer), [400], "{answer}");
    assert_eq!(crate::h1::names(), 0);
    let answer = server.closed("GET / HTTP/1.1\r\nHost: localhost\r\nCookie: a=b\r\nConnection: close\r\n\r\n").await;
    assert_eq!(statuses(&answer), [200], "{answer}");
    assert_eq!(crate::h1::names(), 0);
    server.stop().await;
}

#[tokio::test]
async fn header_name_spellings_reach_the_app_in_order_on_both_connections() {
    for own in BOTH {
        let (seen, mut heads) = tokio::sync::mpsc::unbounded_channel();
        let app = App::new(Routes::from(Table::new().route(
            "/",
            get(move |request: Request<Body>| {
                seen.send(request.into_parts().0.headers).unwrap();
                async { "seen" }
            }),
        )));
        let server = Served::start(app, own).await;
        let near = ["Sec-CH-UA", "Sec-Fetch-Sit", "sec-fetch-sites"];
        // The framing names' values frame the request, not the app's lines: the test of the
        // names that frame a request reads them in each spelling skipped here.
        let framing =
            |spelling: &String| matches!(spelling.to_ascii_lowercase().as_str(), "content-length" | "transfer-encoding");
        for spelling in usual_name_spellings().filter(|spelling| !framing(spelling)).chain(near.map(str::to_owned)) {
            let name = ::http::HeaderName::from_bytes(spelling.as_bytes()).unwrap();
            // Host must occur exactly once. The other names can be repeated with distinct values.
            let (fields, expected): (String, &[&[u8]]) = if name == header::HOST {
                (format!("{spelling}: localhost\r\n"), &[b"localhost"])
            } else {
                (format!("{HOST}{spelling}: first\r\n{name}: second\r\n"), &[b"first", b"second"])
            };
            let mut client = TcpStream::connect(server.addr).await.unwrap();
            client.write_all(format!("GET / HTTP/1.1\r\n{fields}\r\n").as_bytes()).await.unwrap();
            let answer = one(&mut client).await;
            assert_eq!(statuses(&answer), [200], "own={own}, {spelling}: {answer}");
            let headers = heads.try_recv().expect("the request reached the app");
            let got = headers.keys().find(|got| **got == name).unwrap_or_else(|| panic!("own={own}, {spelling}: {headers:?}"));
            assert_eq!(got.as_str(), name.as_str(), "own={own}, {spelling}");
            let values: Vec<_> = headers.get_all(&name).iter().map(|value| value.as_bytes()).collect();
            assert_eq!(values, expected, "own={own}, {spelling}");
        }
        for space in [' ', '\t'] {
            let answer = server.closed(format!("GET / HTTP/1.1\r\n{HOST}Accept{space}: */*\r\n\r\n")).await;
            assert_eq!(statuses(&answer), [400], "own={own}, pre-colon {space:?}: {answer}");
            assert!(matches!(heads.try_recv(), Err(tokio::sync::mpsc::error::TryRecvError::Empty)));
        }
        server.stop().await;
    }
}

/// A name `http` has no `HeaderName` for is refused where the connection makes the request (400),
/// as before, those that differ from a name the connection takes by its bytes by one byte
/// included. On a socket `httparse` refuses each of these first; here the head's places are given
/// as `scan` gives them, so the refusal read is `build`'s own.
#[test]
fn a_header_name_http_refuses_is_refused() {
    use crate::h1::head::{build_mapped, Refusal, Scanned};
    let refused = [
        "",
        "x a",
        "x\0a",
        "x(a)",
        "caf\u{e9}",
        "Host ",
        " Host",
        "host\t",
        "Sec-Fetch-Site\0",
        "sec-ch-ua:",
        "Accept\r",
        "user agent",
        "Corten\u{7f}",
    ];
    for name in refused {
        assert!(::http::HeaderName::from_bytes(name.as_bytes()).is_err(), "{name:?}");
        let request = "GET / HTTP/1.1\r\n";
        let bytes = Bytes::from(format!("{request}{name}: v\r\n\r\n"));
        let (at, end) = (request.len(), request.len() + name.len());
        let scanned = Scanned { len: bytes.len(), method: ::http::Method::GET, target: (4, 5), http11: true };
        let made = build_mapped(bytes, scanned, &[(at, end, end + 2, end + 3)], &mut None, &mut None);
        assert!(matches!(made, Err(Refusal::Bad)), "{name:?}");
    }
}

/// The field lines come verbatim from four HTTP/1.1 heads printed by
/// `node scripts/request-heads.mjs --heads` (Playwright 1.65.1: Chromium 159.0.8154.6, Firefox
/// 159.0, WebKit 27.2): Chromium's navigation by a link and the fetch Corten's runtime makes for a
/// visit, Firefox's fetch for a visit and WebKit's navigation by a link. The test builds its own
/// heads with `GET / HTTP/1.1` and adds duplicates: each field with its name in upper case, and,
/// where the connection takes the name, also in the other spelling it takes. The request made
/// of each head is the one `http`'s own constructors make of its lines: the same names, values
/// and order, and the connection kept.
#[test]
fn a_browsers_head_is_made_into_the_request_it_was_before() {
    let chromium_navigation = [
        "Host: 127.0.0.1:44455",
        "Connection: keep-alive",
        "sec-ch-ua: \"HeadlessChrome\";v=\"159\", \"Not/A)Brand\";v=\"8\", \"Chromium\";v=\"159\"",
        "sec-ch-ua-mobile: ?0",
        "sec-ch-ua-platform: \"Linux\"",
        "Upgrade-Insecure-Requests: 1",
        "User-Agent: Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/159.0.8154.6 Safari/537.36",
        "Accept: text/html,application/xhtml+xml,application/xml;q=0.9,image/jxl,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7",
        "Sec-Fetch-Site: same-origin",
        "Sec-Fetch-Mode: navigate",
        "Sec-Fetch-User: ?1",
        "Sec-Fetch-Dest: document",
        "Referer: http://127.0.0.1:44455/",
        "Accept-Encoding: gzip, deflate, br, zstd",
        "Cookie: s=1",
    ];
    let chromium_visit = [
        "Host: 127.0.0.1:44455",
        "Connection: keep-alive",
        "sec-ch-ua-platform: \"Linux\"",
        "corten: nav",
        "User-Agent: Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/159.0.8154.6 Safari/537.36",
        "sec-ch-ua: \"HeadlessChrome\";v=\"159\", \"Not/A)Brand\";v=\"8\", \"Chromium\";v=\"159\"",
        "sec-ch-ua-mobile: ?0",
        "Accept: */*",
        "Sec-Fetch-Site: same-origin",
        "Sec-Fetch-Mode: cors",
        "Sec-Fetch-Dest: empty",
        "Referer: http://127.0.0.1:44455/next",
        "Accept-Encoding: gzip, deflate, br, zstd",
        "Cookie: s=1",
        "If-None-Match: \"v1\"",
        "If-Modified-Since: Thu, 26 Nov 2026 00:00:00 GMT",
    ];
    let firefox_visit = [
        "Host: 127.0.0.1:44455",
        "User-Agent: Mozilla/5.0 (X11; Linux x86_64; rv:159.0) Gecko/20100101 Firefox/159.0",
        "Accept: */*",
        "Accept-Language: en-US,en;q=0.9",
        "Accept-Encoding: gzip, deflate, br, zstd",
        "Referer: http://127.0.0.1:44455/next",
        "corten: nav",
        "Connection: keep-alive",
        "Cookie: s=1",
        "Sec-Fetch-Dest: empty",
        "Sec-Fetch-Mode: cors",
        "Sec-Fetch-Site: same-origin",
        "If-Modified-Since: Thu, 26 Nov 2026 00:00:00 GMT",
        "If-None-Match: \"v1\"",
        "Priority: u=4",
    ];
    let webkit_navigation = [
        "Referer: http://127.0.0.1:44455/",
        "Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        "Upgrade-Insecure-Requests: 1",
        "User-Agent: Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Safari/605.1.15",
        "Accept-Encoding: gzip, deflate",
        "Accept-Language: en-US",
        "Connection: Keep-Alive",
        "Host: 127.0.0.1:44455",
        "Cookie: s=1",
        "Sec-Fetch-Dest: document",
        "Sec-Fetch-Mode: navigate",
        "Sec-Fetch-Site: same-origin",
    ];
    // Each line again, last, in the other spelling the connection takes where it takes the name,
    // and once more as `http` alone reads it, in upper case.
    let twice = |sent: &[&str]| -> Vec<String> {
        let mut all: Vec<String> = sent.iter().map(|line| line.to_string()).collect();
        for line in sent {
            let (name, value) = line.split_once(':').unwrap();
            let other = USUAL_NAMES.iter().find_map(|(lower, capitals)| match name {
                _ if name == *lower => Some(*capitals),
                _ if name == *capitals => Some(*lower),
                _ => None,
            });
            if let Some(other) = other {
                all.push(format!("{other}:{value}"));
            }
            all.push(format!("{}:{value}", name.to_ascii_uppercase()));
        }
        all
    };
    let heads = [&chromium_navigation[..], &chromium_visit[..], &firefox_visit[..], &webkit_navigation[..]];
    for head in heads.map(twice) {
        let mut made = ::http::HeaderMap::new();
        for line in &head {
            let (name, value) = line.split_once(':').unwrap();
            let name = ::http::HeaderName::from_bytes(name.as_bytes()).unwrap();
            made.append(name, ::http::HeaderValue::from_str(value.trim_start()).unwrap());
        }
        let got = built(&format!("GET / HTTP/1.1\r\n{}\r\n\r\n", head.join("\r\n"))).expect("taken");
        assert_eq!(lines(&got.parts.headers), lines(&made), "{head:?}");
        assert!(got.keep_alive, "{head:?}");
    }
}

/// The names that decide what becomes of a request and its connection are read in any spelling:
/// `Content-Length`, `Transfer-Encoding` and `Expect` configure the body reader, `Upgrade` is
/// read as an offer to switch (and hands nothing off), and `Connection` is read for keep-alive.
#[test]
fn the_names_that_frame_a_request_or_its_connection_are_read_in_any_spelling() {
    use crate::h1::head::Framing;

    let capital = |word: &str| word[..1].to_ascii_uppercase() + &word[1..];
    // Those the test of the names' spellings sends (`usual_name_spellings`), and a first capital.
    let spell = |name: &str| {
        let capitals = name.split('-').map(capital).collect::<Vec<_>>().join("-");
        let mixed = name.chars().enumerate().map(|(at, c)| if at % 2 == 1 { c.to_ascii_uppercase() } else { c }).collect();
        [name.to_owned(), name.to_ascii_uppercase(), capital(name), capitals, mixed]
    };
    for name in spell("content-length") {
        let mut body = None;
        built_with_body(&format!("POST / HTTP/1.1\r\n{HOST}{name}: 5\r\n\r\n"), &mut body).expect(&name);
        assert_eq!(body.expect(&name).framing, Framing::Length(5), "{name}");
    }
    for name in spell("transfer-encoding") {
        let mut body = None;
        built_with_body(&format!("POST / HTTP/1.1\r\n{HOST}{name}: chunked\r\n\r\n"), &mut body).expect(&name);
        assert_eq!(body.expect(&name).framing, Framing::Chunked, "{name}");
    }
    for name in spell("expect") {
        let mut body = None;
        let head = format!("POST / HTTP/1.1\r\n{HOST}content-length: 5\r\n{name}: 100-continue\r\n\r\n");
        built_with_body(&head, &mut body).expect(&name);
        assert!(body.expect(&name).expects, "{name}");
    }
    for name in spell("upgrade") {
        let bytes = Bytes::from(format!("GET / HTTP/1.1\r\n{HOST}{name}: echo\r\nconnection: upgrade\r\n\r\n"));
        let mut indices = Vec::new();
        let scanned = crate::h1::head::scan(&bytes, 64 * 1024, &mut indices).ok().flatten().expect(&name);
        let mut offered = None;
        crate::h1::head::build_mapped(bytes, scanned, &indices, &mut None, &mut None).expect(&name).offer(&mut offered, true);
        assert!(offered.is_some(), "{name}");
    }
    for name in ["connection", "Connection", "CONNECTION", "cOnNeCtIoN"] {
        let closes = built(&format!("GET / HTTP/1.1\r\n{HOST}{name}: close\r\n\r\n")).expect(name);
        assert!(!closes.keep_alive, "{name}");
        let keeps = built(&format!("GET / HTTP/1.0\r\n{HOST}{name}: keep-alive\r\n\r\n")).expect(name);
        assert!(keeps.keep_alive, "{name}");
        let alone = built(&format!("GET / HTTP/1.0\r\n{HOST}\r\n")).expect(name);
        assert!(!alone.keep_alive, "{name}");
    }
}

/// An IO that buffers writes until flush preserves answer bytes and order, even across request
/// versions and fixed-length bodies. This is a stand-in for TLS, not a TLS implementation; `h1_tls`
/// runs a real one.
#[tokio::test]
async fn a_connection_over_a_wrapped_io_answers_as_a_plain_one_does() {
    let post = format!("POST /read HTTP/1.1\r\n{HOST}content-length: 5\r\n\r\nhello");
    let mut answers = Vec::new();
    for own in BOTH {
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let step = |tcp: TcpStream| std::future::ready(Ok::<_, std::convert::Infallible>((super::server::Held::unseen(tcp), ())));
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(crate::app::run(listeners, step, App::new(routes()).test_connection(own), async {
            let _ = stopped.await;
        }));
        let mut got = Vec::new();
        // In one write, including the kept HTTP/1.0 body in the middle.
        let mut client = TcpStream::connect(addr).await.unwrap();
        let sent = format!("{GET}GET /stream HTTP/1.1\r\n{HOST}\r\n{post}{GET}{KEPT_POST_10}{GET}{post}{}", last());
        client.write_all(sent.as_bytes()).await.unwrap();
        let (all, closed) = read(&mut client, SOON).await;
        assert!(closed, "own: {own}: the connection is closed: {all:.300}");
        assert_eq!(statuses(&all), [200; 8], "own: {own}: {all:.300}");
        assert_eq!(all.matches("\r\n\r\nread 5").count(), 3, "own: {own}: each body was read once");
        got.push(dateless(&all));
        // One request at a time: one without a body, one with, a kept HTTP/1.0 POST, then
        // another of each.
        let mut client = TcpStream::connect(addr).await.unwrap();
        for request in [GET, post.as_str(), KEPT_POST_10, GET, post.as_str()] {
            client.write_all(request.as_bytes()).await.unwrap();
            let answer = one(&mut client).await;
            assert_eq!(statuses(&answer), [200], "own: {own}: {answer}");
            got.push(dateless(&answer));
        }
        answers.push(got);
        let _ = stop.send(());
        tokio::time::timeout(Duration::from_secs(10), server).await.expect("shutdown ends").unwrap().unwrap();
    }
    assert_eq!(answers[1], answers[0]);
}

/// A reader that counts the bytes the connection takes from it.
struct CountedIo(tokio::io::DuplexStream, Arc<AtomicUsize>);

impl AsyncRead for CountedIo {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        let before = buf.filled().len();
        let read = std::pin::Pin::new(&mut self.0).poll_read(cx, buf);
        self.1.fetch_add(buf.filled().len() - before, SeqCst);
        read
    }
}

impl AsyncWrite for CountedIo {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut self.0).poll_write(cx, buf)
    }

    fn poll_flush(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

/// The most the connection reads behind an upload its handler gave up on while the answer
/// waits, the figure the guide gives: the head's reads and the pieces `pass` takes without
/// waiting (31,232 bytes here), then the discard cap (the connection's `PASSED`, 24,576 bytes).
#[tokio::test]
async fn the_most_read_behind_a_given_up_upload_is_its_first_reads_and_the_discard_cap() {
    const BODY: usize = 4 * 1024 * 1024;
    let (mut client, server) = tokio::io::duplex(BODY + 1024);
    client.write_all(format!("POST / HTTP/1.1\r\n{HOST}content-length: {BODY}\r\n\r\n").as_bytes()).await.unwrap();
    client.write_all(&vec![b'x'; BODY]).await.unwrap();
    let read = Arc::new(AtomicUsize::new(0));
    let service = tower::service_fn(|request: Request<Body>| {
        drop(request);
        let inner = Box::pin(std::future::pending::<Result<Response<Body>, std::convert::Infallible>>());
        crate::watch::Answer { inner, watch: None, connect: false }
    });
    let ending = AtomicBool::new(false);
    let serving =
        crate::h1::serve(CountedIo(server, read.clone()), service, HTTP, Some(Duration::from_secs(3600)), false, &ending);
    assert!(tokio::time::timeout(Duration::from_millis(200), serving).await.is_err(), "the answer still waits");
    assert_eq!(read.load(SeqCst), 31_232 + 24_576);
}

/// A route without compression in an API that allows no other origin: its read is planned.
#[cfg(feature = "json")]
#[crate::routes(api = UncodedApi)]
mod uncoded_api {
    #[route("/uncoded")]
    pub struct UncodedApi;

    #[route("/uncoded/{id}", get = uncoded_read, without(compression))]
    pub struct UncodedRead {
        pub id: u32,
    }
}

#[cfg(feature = "json")]
async fn uncoded_read(crate::Params(at): crate::Params<uncoded_api::UncodedRead>) -> crate::Json<u32> {
    crate::Json(at.id)
}

/// A route without the deadline beside one that keeps it, in an API that sets one: both reads are
/// planned on Corten's own connection.
#[cfg(feature = "json")]
#[crate::routes(api = UntimedApi)]
mod untimed_api {
    #[route("/untimed")]
    pub struct UntimedApi;

    #[route("/untimed/long", get = untimed_read, without(deadline))]
    pub struct UntimedLong;

    #[route("/untimed/kept", get = untimed_read)]
    pub struct UntimedKept;
}

/// A read that takes longer than its API's deadline.
#[cfg(feature = "json")]
async fn untimed_read() -> crate::Json<u32> {
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    crate::Json(7)
}

/// A planned read on a route without the deadline outlives its API's deadline on Corten's own
/// connection (`PlannedRead::UNTIMED`), where the route beside it is held to it.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_planned_read_without_the_deadline_outlives_its_api_s_deadline() {
    use crate::h1::head::PLANNED_WRITES;
    let app = App::new(Routes::new()).dev(false).api(|api| untimed_api::api(api.deadline(std::time::Duration::from_millis(30))));
    let native = Served::start(app, true).await;
    for (path, status) in [("/untimed/long", 200), ("/untimed/kept", 503)] {
        let before = PLANNED_WRITES.get();
        let got = native.closed(&format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")).await;
        assert_eq!(statuses(&got), [status], "{path}: {got}");
        // A planned write counts an answer, not a failure the plan answers.
        assert_eq!(PLANNED_WRITES.get() - before, usize::from(status == 200), "{path}: the read is planned: {got}");
    }
    native.stop().await;
}

/// The failure a planned read answers on Corten's own connection (a path that does not parse) names
/// no coding on a route without compression, as its answers do not.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_planned_failure_without_compression_names_no_coding() {
    use crate::h1::head::PLANNED_WRITES;
    let native = Served::start(App::new(Routes::new()).dev(false).api(uncoded_api::api), true).await;
    for (id, status) in [("7", 200), ("x", 400)] {
        let req =
            format!("GET /uncoded/{id} HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip, br\r\nConnection: close\r\n\r\n");
        let before = PLANNED_WRITES.get();
        let got = native.closed(&req).await;
        assert_eq!(statuses(&got), [status], "{got}");
        // A planned write counts an answer, not a failure the plan answers.
        assert_eq!(PLANNED_WRITES.get() - before, usize::from(status == 200), "the read is planned: {got}");
        let head = got.to_ascii_lowercase();
        assert!(!head.contains("accept-encoding") && !head.contains("content-encoding"), "{got}");
    }
    native.stop().await;
}

/// A long planned read in an API, on a route without compression beside one that keeps it.
#[cfg(feature = "json")]
#[crate::routes(api = LongUncodedApi)]
mod long_uncoded_api {
    #[route("/long")]
    pub struct LongUncodedApi;

    #[route("/long/plain", get = long_uncoded_read, without(compression))]
    pub struct LongPlain;

    #[route("/long/coded", get = long_uncoded_read)]
    pub struct LongCoded;
}

/// A body long enough that the compression stage codes it.
#[cfg(feature = "json")]
async fn long_uncoded_read() -> crate::Json<String> {
    crate::Json("x".repeat(4096))
}

/// The plan answers a read on a route without compression uncoded, whatever the request offers,
/// where it codes the same read on the route beside it. Its plan does not vary on the offer, and
/// `Stages::planned` reads none for it, so either alone keeps the answer uncoded.
#[cfg(all(feature = "json", feature = "compress-rust"))]
#[tokio::test]
async fn a_planned_read_without_compression_is_never_coded() {
    use crate::h1::head::PLANNED_WRITES;
    let native = Served::start(App::new(Routes::new()).dev(false).api(long_uncoded_api::api), true).await;
    for (path, coded) in [("/long/plain", false), ("/long/coded", true)] {
        let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip, br\r\nConnection: close\r\n\r\n");
        let before = PLANNED_WRITES.get();
        let got = native.closed(&req).await;
        assert_eq!(statuses(&got), [200], "{path}");
        assert_eq!(PLANNED_WRITES.get() - before, 1, "{path}: the read is planned");
        let head = got.split("\r\n\r\n").next().unwrap().to_ascii_lowercase();
        assert_eq!(head.contains("\r\ncontent-encoding: "), coded, "{path}: {head}");
        if !coded {
            assert!(!head.contains("accept-encoding"), "{path}: it does not vary on the offer: {head}");
        }
    }
    native.stop().await;
}

/// `Stages::planned` reads no coding offer for a route without compression, which its plan would
/// not use (the read test above passes either way, as the plan does not vary on the offer), where
/// it reads the offer for the route beside it.
#[cfg(all(feature = "json", feature = "compress-rust"))]
#[tokio::test]
async fn a_planned_read_without_compression_reads_no_offer() {
    use crate::app::OFFERS_READ;
    use crate::h1::head::PLANNED_WRITES;
    let native = Served::start(App::new(Routes::new()).dev(false).api(long_uncoded_api::api), true).await;
    for (path, read) in [("/long/plain", 0), ("/long/coded", 1)] {
        let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\nConnection: close\r\n\r\n");
        let (offers, planned) = (OFFERS_READ.get(), PLANNED_WRITES.get());
        let got = native.closed(&req).await;
        assert_eq!(statuses(&got), [200], "{path}");
        assert_eq!(PLANNED_WRITES.get() - planned, 1, "{path}: the read is planned");
        assert_eq!(OFFERS_READ.get() - offers, read, "{path}");
    }
    native.stop().await;
}

/// Nor does it read the offer of a request whose head the connection found no coding in, on a
/// route with compression: with no `Accept-Encoding` line, or only `identity`, the planned answer
/// is identity, as it is when the offer is read. A coding offered in any line is read.
#[cfg(all(feature = "json", feature = "compress-rust"))]
#[tokio::test]
async fn a_planned_read_reads_no_offer_the_head_has_no_coding_in() {
    use crate::app::OFFERS_READ;
    use crate::h1::head::PLANNED_WRITES;
    let native = Served::start(App::new(Routes::new()).dev(false).api(long_uncoded_api::api), true).await;
    let offers = [
        "",
        "Accept-Encoding: identity\r\n",
        "Accept-Encoding: IDENTITY\r\n",
        "Accept-Encoding: identity\r\nAccept-Encoding: gzip\r\n",
    ];
    for (offer, read) in offers.into_iter().zip([0, 0, 0, 1]) {
        let req = format!("GET /long/coded HTTP/1.1\r\nHost: localhost\r\nUser-Agent: probe\r\n{offer}Connection: close\r\n\r\n");
        let (before, planned) = (OFFERS_READ.get(), PLANNED_WRITES.get());
        let got = native.closed(&req).await;
        assert_eq!(statuses(&got), [200], "{offer:?}");
        assert_eq!(PLANNED_WRITES.get() - planned, 1, "{offer:?}: the read is planned");
        assert_eq!(OFFERS_READ.get() - before, read, "{offer:?}");
        let head = got.split("\r\n\r\n").next().unwrap().to_ascii_lowercase();
        assert_eq!(head.contains("\r\ncontent-encoding: "), read == 1, "{offer:?}: {head}");
    }
    native.stop().await;
}

/// A staged request whose head is its `Host` alone looks up no `Accept-Encoding`, `Cookie` or
/// `Authorization` line (`cache::host_alone`), and is answered as the same request with another
/// line beside `Host`, which is looked up; a head with any of those lines is answered by it (its
/// offer coded only with `compress-rust`), and a head of one such line without `Host` is still
/// read. An API's route and a page's, each staged by the body its handler takes.
#[tokio::test]
async fn a_staged_head_of_its_host_alone_is_answered_as_with_another_line() {
    let minute = Duration::from_secs(60);
    let long = move |_: String| async move { (Cache::public(minute), "x".repeat(4096)) };
    let app = || {
        App::new(Routes::from(Table::new().route("/text", get(long)))).dev(false).api::<ApiRoot>(|api| {
            api.route::<ApiRates>(crate::Methods::reads(get(long)))
                .route::<ApiItems>(crate::Methods::reads(get(|| async { "end" })))
        })
    };
    let router = app().router();
    for own in BOTH {
        let served = Served::start(app(), own).await;
        for path in ["/api/rates", "/text"] {
            // The asked head, then one that closes the connection: the first answer is the asked one's.
            let ask = |lines: &'static str| {
                let request = format!(
                    "GET {path} HTTP/1.1\r\nHost: localhost\r\n{lines}\r\nGET /api/items HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
                );
                let served = &served;
                async move {
                    let got = served.closed_bytes(&request).await;
                    let text = String::from_utf8_lossy(&got).into_owned();
                    assert_eq!(statuses(&text), [200, 200], "{own} {path} {lines:?}: {text}");
                    let head = text.split("\r\n\r\n").next().unwrap().to_ascii_lowercase();
                    (undated(&got), head)
                }
            };
            let (alone, head) = ask("").await;
            assert_eq!(alone, ask("X-Other: 1\r\n").await.0, "{own} {path}");
            assert!(!head.contains("\r\ncontent-encoding: "), "{own} {path}: {head}");
            assert!(head.contains("\r\ncache-control: public, max-age=60\r\n"), "{own} {path}: {head}");
            let (_, coded) = ask("Accept-Encoding: gzip\r\n").await;
            let gzip = cfg!(feature = "compress-rust");
            assert_eq!(coded.contains("\r\ncontent-encoding: gzip\r\n"), gzip, "{own} {path}: {coded}");
            for credential in ["Authorization: Bearer t\r\n", "Cookie: session=abc\r\n"] {
                let (_, personal) = ask(credential).await;
                assert!(personal.contains("\r\ncache-control: private, no-cache\r\n"), "{own} {path} {credential:?}: {personal}");
            }
        }
        served.stop().await;
    }
    // A head of one line that is not `Host` (HTTP/1.0 needs none) is looked up.
    for path in ["/api/rates", "/text"] {
        let one = |name: header::HeaderName, value: &'static str| {
            let router = router.clone();
            async move {
                let req = Request::get(path).header(name, value).body(Body::empty()).unwrap();
                router.oneshot(req).await.unwrap().into_parts().0.headers
            }
        };
        let coded = one(header::ACCEPT_ENCODING, "gzip").await;
        let gzip = cfg!(feature = "compress-rust").then_some(&b"gzip"[..]);
        assert_eq!(coded.get(header::CONTENT_ENCODING).map(|value| value.as_bytes()), gzip, "{path}");
        for (name, value) in [(header::AUTHORIZATION, "Bearer t"), (header::COOKIE, "session=abc")] {
            let personal = one(name.clone(), value).await;
            assert_eq!(personal[header::CACHE_CONTROL], "private, no-cache", "{path} {name}");
        }
    }
}
