#[cfg(feature = "log")]
use super::caller::docs_url;
#[cfg(feature = "log")]
use super::views::meters_app;
use super::*;

#[tokio::test]
async fn extractors_reject_a_router_missing_its_stages() {
    use crate::{security::Nonce, upgrade::Upgrade, ClientIp, ClientZone, Signal, Upload};
    use std::collections::BTreeMap;

    let ran = || crate::Relay::new(StatusCode::OK, http::HeaderMap::new(), Body::from("handler ran"));
    let routes = Table::new()
        .route("/signal", get(|_: Signal| async { "handler ran" }))
        .route("/page", get(|_: Req| async { "handler ran" }))
        .route("/nonce", get(|_: Nonce| async { "handler ran" }))
        .route("/bytes", get(|_: crate::http::Bytes| async { "handler ran" }))
        .route("/string", get(|_: String| async { "handler ran" }))
        .route("/body", get(|_: Body| async { "handler ran" }))
        .route("/form", crate::router::post(|_: Form<BTreeMap<String, String>>| async { "handler ran" }))
        .route("/upload", crate::router::post(|_: Upload<()>| async { "handler ran" }))
        .route("/ip", get(|_: ClientIp| async { "handler ran" }))
        .route("/optional-ip", get(|_: Option<ClientIp>| async { "handler ran" }))
        .route("/zone", get(|_: Option<ClientZone>| async { "handler ran" }))
        .route("/relay", get(move |_: crate::RelayRequest| async move { ran() }))
        .route("/upgrade", get(|_: Upgrade| async { "handler ran" }))
        .route("/optional-upgrade", get(|switch: Option<Upgrade>| async move { switch.is_none().to_string() }));
    #[cfg(feature = "json")]
    let routes = routes
        .route("/json", crate::router::post(|_: Json<i32>| async { "handler ran" }))
        .route("/violations", crate::router::post(|_: crate::security::Violations| async { "handler ran" }));
    #[cfg(feature = "agent")]
    let routes = routes.route("/mcp", crate::agent::Tools::<()>::new("test", "1.0").route().0);
    let router = Router::from(routes);

    let cases = [
        ("/signal", "GET", "", "", "deadline stage"),
        ("/page", "GET", "", "", "page context"),
        ("/nonce", "GET", "", "", "nonce slot"),
        ("/bytes", "GET", "", "", "body limit"),
        ("/string", "GET", "", "", "body limit"),
        ("/body", "GET", "", "", "deadline stage"),
        ("/form", "POST", "application/x-www-form-urlencoded", "name=test", "body limit"),
        ("/upload", "POST", "multipart/form-data; boundary=test", "--test--\r\n", "body limit"),
        ("/ip", "GET", "", "", "trusted proxies"),
        ("/optional-ip", "GET", "", "", "trusted proxies"),
        ("/zone", "GET", "", "", "client zone settings"),
        ("/relay", "GET", "", "", "body limit"),
        ("/upgrade", "GET", "", "", "allowed origins and HTTPS setting"),
        ("/optional-upgrade", "GET", "", "", "allowed origins and HTTPS setting"),
        #[cfg(feature = "json")]
        ("/json", "POST", "application/json", "42", "body limit"),
        #[cfg(feature = "json")]
        ("/violations", "POST", "application/reports+json", "[]", "deadline stage"),
        #[cfg(feature = "agent")]
        ("/mcp", "POST", "application/json", r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#, "body limit"),
    ];
    let mut wrong = Vec::new();
    for signal in [None, Some(Signal::default())] {
        for (path, method, kind, body, reason) in cases {
            #[cfg(feature = "log")]
            let lines = Lines(Arc::default());
            #[cfg(feature = "log")]
            let _logs = log_to(&lines);
            let mut request = Request::builder().uri(path).method(method);
            if !kind.is_empty() {
                request = request.header(header::CONTENT_TYPE, kind);
            }
            if path.ends_with("upgrade") {
                request = request.header(header::CONNECTION, "upgrade").header(header::UPGRADE, "websocket");
            }
            let mut request = request.body(Body::from(body)).unwrap();
            // Giving the router a real peer does not give it a policy for forwarded addresses.
            request.extensions_mut().insert(crate::PeerAddr(([192, 0, 2, 7], 4000).into()));
            if let Some(signal) = &signal {
                request.extensions_mut().insert(signal.clone());
            }
            let response = router.clone().oneshot(request).await.unwrap();
            if response.status() != StatusCode::INTERNAL_SERVER_ERROR {
                wrong.push(format!("{path}: {} instead of 500", response.status()));
            } else if response.extensions().get::<crate::cache::Unshared>().is_none() {
                wrong.push(format!("{path}: missing the unshared mark"));
            }
            #[cfg(feature = "log")]
            {
                let log = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
                if !log.contains(reason) {
                    wrong.push(format!("{path}: expected {reason:?} in {log:?}"));
                }
            }
            #[cfg(not(feature = "log"))]
            let _ = reason;
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    let (status, _, body) = call_with(router, "GET", "/optional-upgrade", None, None).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "true"), "no switch offer needs no policy");
}

#[tokio::test]
async fn an_api_has_no_nonce_slot_for_its_extractors() {
    let router = App::new(Routes::new())
        .api::<ApiRoot>(|api| {
            api.route::<ApiSlow>(crate::Methods::reads(get(|_: crate::security::Nonce| async { "handler ran" })))
        })
        .router();
    let request = Request::get(ApiSlow::PATH).body(Body::empty()).unwrap();
    let answer = router.oneshot(request).await.unwrap();
    assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(answer.headers()[header::CONTENT_TYPE], "application/problem+json");
}

#[tokio::test]
async fn missing_context_is_unshared_before_a_handler_turns_it_into_a_response() {
    use crate::extract::{FromRequest, FromRequestParts};
    use crate::response::IntoResponse;

    let signal = crate::Signal::default();
    let mut request = Request::new(Body::empty());
    request.extensions_mut().insert(signal.clone());
    let (mut parts, _) = request.into_parts();
    let rejected = crate::Signal::from_request_parts(&mut parts, &()).await.unwrap_err();
    assert_eq!(rejected.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(rejected.extensions().get::<crate::cache::Unshared>().is_some());

    let mut request = Request::new(Body::from("text"));
    request.extensions_mut().insert(signal);
    let rejected = String::from_request(request, &()).await.unwrap_err().into_response();
    assert_eq!(rejected.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(rejected.extensions().get::<crate::cache::Unshared>().is_some());
}

#[tokio::test]
async fn health_reports_liveness_and_readiness() {
    let router = App::new(Routes::new()).ready(|| async { false }).router();
    let get = |uri: &'static str| router.clone().oneshot(Request::get(uri).body(Body::empty()).unwrap());
    assert_eq!(get("/health/live").await.unwrap().status(), StatusCode::OK);
    let ready = get("/health/ready").await.unwrap();
    assert_eq!(ready.status(), StatusCode::SERVICE_UNAVAILABLE);
    // Corten's own failure: never shared, and still kept out of every cache.
    assert_eq!(ready.headers()["cache-control"], "private, no-store");
}

#[tokio::test(start_paused = true)]
async fn a_ready_check_past_its_limit_is_unavailable() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let ask = |router: Router| async move {
        let started = tokio::time::Instant::now();
        let res = router.oneshot(Request::get("/health/ready").body(Body::empty()).unwrap()).await.unwrap();
        (res.status(), started.elapsed())
    };
    // A check that never answers is dropped at the limit, 800 ms unless set.
    struct Counted(Arc<AtomicUsize>);
    impl Drop for Counted {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
    let dropped = Arc::new(AtomicUsize::new(0));
    let hung = App::new(Routes::new()).ready({
        let dropped = dropped.clone();
        move || {
            let counted = Counted(dropped.clone());
            async move {
                let _counted = counted;
                std::future::pending::<bool>().await
            }
        }
    });
    let router = hung.router();
    for _ in 0..3 {
        let (status, took) = ask(router.clone()).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(took, Duration::from_millis(800));
    }
    assert_eq!(dropped.load(Ordering::Relaxed), 3, "each check past its limit is dropped");
    let taking = |ms| {
        App::new(Routes::new()).ready(move || async move {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            true
        })
    };
    assert_eq!(ask(taking(700).router()).await.0, StatusCode::OK, "inside the default limit");
    assert_eq!(ask(taking(900).router()).await.0, StatusCode::SERVICE_UNAVAILABLE, "past the default limit");
    let set = taking(30).ready_within(Duration::from_millis(20));
    assert_eq!(ask(set.router()).await, (StatusCode::SERVICE_UNAVAILABLE, Duration::from_millis(20)));
}

/// A check that keeps hanging is logged once, and again only after it has answered in time.
#[cfg(feature = "log")]
#[test]
fn a_hung_ready_check_is_logged_once_until_it_answers() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let lines = Lines(Arc::default());
    let warnings = || String::from_utf8(lines.0.lock().unwrap().clone()).unwrap().matches("did not answer in time").count();
    let hung = Arc::new(AtomicBool::new(true));
    let router = App::new(Routes::new())
        .ready({
            let hung = hung.clone();
            move || {
                let hung = hung.load(Ordering::Relaxed);
                async move {
                    if hung {
                        std::future::pending::<()>().await;
                    }
                    true
                }
            }
        })
        .router();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().start_paused(true).build().unwrap();
    let mut counts = Vec::new();
    {
        let _logging = log_to(&lines);
        runtime.block_on(async {
            let ask = || async {
                router.clone().oneshot(Request::get("/health/ready").body(Body::empty()).unwrap()).await.unwrap().status()
            };
            for _ in 0..3 {
                assert_eq!(ask().await, StatusCode::SERVICE_UNAVAILABLE);
            }
            counts.push(warnings());
            hung.store(false, Ordering::Relaxed);
            assert_eq!(ask().await, StatusCode::OK);
            hung.store(true, Ordering::Relaxed);
            assert_eq!(ask().await, StatusCode::SERVICE_UNAVAILABLE);
            counts.push(warnings());
        });
    }
    assert_eq!(counts, [1, 2], "one warning per hang, not one per probe");
}

/// An app with a stylesheet (its components', an area's or a static file) and no error page is told
/// so once, while it is developed, and a release build says nothing; one with an error page, or
/// with no stylesheet, is not told.
#[cfg(feature = "log")]
#[test]
fn an_app_with_a_stylesheet_and_no_error_page_is_told_once() {
    let told = |app: fn() -> Router| {
        let lines = Lines(Arc::default());
        {
            let _logging = log_to(&lines);
            drop(app());
        }
        let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        text.matches("no App::error_page").count()
    };
    let once = usize::from(cfg!(debug_assertions));
    assert_eq!(
        told(|| App::new(Routes::from(meters())).components(&[TestMeter]).router()),
        once,
        "components' stylesheet, no error page"
    );
    assert_eq!(
        told(|| App::new(Routes::new()).area(|area| docs_url::area(area).components(&[TestMeter])).router()),
        once,
        "an area's"
    );
    assert_eq!(told(|| App::new(Routes::new()).assets(RefusedStatic).router()), once, "a static stylesheet");
    assert_eq!(told(meters_app), 0, "an error page of its own");
    assert_eq!(told(|| App::new(Routes::from(meters())).router()), 0, "no stylesheet: the plain document is the app's");
}

/// A layout's read started ahead by an extractor (`crate::Ahead`): under a path ending `/panics`
/// it panics, and `AHEAD_FINISHED` counts the reads that ran to their end.
struct StartedAhead(crate::Ahead<u32>);

static AHEAD_FINISHED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl<S: Sync> crate::extract::FromRequestParts<S> for StartedAhead {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> Result<Self, Self::Rejection> {
        let panics = parts.uri.path().ends_with("/panics");
        Ok(StartedAhead(crate::Ahead::start(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if panics {
                panic!("the cart store");
            }
            AHEAD_FINISHED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            3
        })))
    }
}

/// A read started ahead fails the request where it is awaited, as the handler's own panic does,
/// and is stopped with the handler when the deadline passes.
#[tokio::test]
async fn a_read_started_ahead_is_the_requests() {
    let awaited = || {
        crate::Methods::reads(get(|ahead: StartedAhead| async move {
            ahead.0.await;
            "drawn"
        }))
    };
    let app = |deadline: Duration| {
        App::new(Routes::from(Table::new().route("/ahead/panics", awaited().0).route("/ahead/slow", awaited().0)))
            .error_page(test_error_page, ())
            .deadline(deadline)
            .router()
    };
    let (status, _, body) = call_with(app(Duration::from_secs(5)), "GET", "/ahead/panics", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{body}");
    let before = AHEAD_FINISHED.load(std::sync::atomic::Ordering::SeqCst);
    let (status, _, _) = call_with(app(Duration::from_millis(50)), "GET", "/ahead/slow", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(AHEAD_FINISHED.load(std::sync::atomic::Ordering::SeqCst), before, "the deadline stopped the read");
}

/// An area's or an API's middleware runs for its own routes only (and a nested area's), after
/// the app's, outermost first and each in the order given; a refusal from one is answered in the
/// request's mode, as a caller's is.
#[tokio::test]
async fn an_area_or_an_api_has_middleware_of_its_own() {
    let steps = || {
        crate::Methods::reads(get(|headers: http::HeaderMap| async move {
            headers.get("x-steps").map_or(String::new(), |v| v.to_str().unwrap().to_string())
        }))
    };
    let router = App::new(Routes::from(Table::new().route("/slow", steps().0)))
        .error_page(test_error_page, ())
        .middleware(Step("app", false))
        .area::<AdminQuick>(|quick| quick.route::<AdminQuickSlow>(steps()).middleware(Step("quick", false)))
        .area::<Admin>(|admin| {
            admin
                .middleware((Step("admin", false), Step("limit", true)))
                .route::<AdminSlow>(steps())
                .middleware(Step("last", false))
        })
        .area::<AdminOther>(|other| other.route::<AdminOtherSlow>(steps()))
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(steps()).middleware(Step("api", true)))
        .api::<AdminHooks>(|hooks| hooks.route::<AdminHooksPing>(steps()).middleware(Step("hooks", false)))
        .router();
    let body = |uri| {
        let router = router.clone();
        async move { call_with(router, "GET", uri, None, Some("text/html")).await.2 }
    };
    assert_eq!(body("/slow").await, "app", "a route outside every area meets the app's only");
    assert_eq!(
        body("/admin/slow").await,
        "app admin limit last",
        "the area's, in the order given, given before or after its routes"
    );
    assert_eq!(body("/admin/quick/slow").await, "app admin limit last quick", "an outer area's, then the inner one's");
    assert_eq!(body("/admin/other/slow").await, "app admin limit last", "a nested area without any has its parent's");
    assert_eq!(body("/api/slow").await, "app api");
    assert_eq!(body("/admin/hooks/ping").await, "app admin limit last hooks", "an API under the area meets the area's first");
    assert!(body("/admin/nope").await.contains("Not found"), "an unknown URL under the area is the app's 404");

    let flood = |uri: &'static str, accept: &'static str| {
        let router = router.clone();
        async move {
            let req = Request::get(uri).header("accept", accept).header("x-flood", "1").body(Body::empty()).unwrap();
            let (parts, body) = router.oneshot(req).await.unwrap().into_parts();
            (parts.status, parts.headers, String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap())
        }
    };
    let (status, headers, body) = flood("/admin/slow", "text/html").await;
    assert_eq!((status, &headers["retry-after"]), (StatusCode::TOO_MANY_REQUESTS, &"8".parse::<http::HeaderValue>().unwrap()));
    assert!(headers["content-type"].to_str().unwrap().starts_with("text/html"), "a browser gets the error page: {headers:?}");
    let (status, headers, body2) = flood("/api/slow", "text/html").await;
    assert_eq!((status, &headers["retry-after"]), (StatusCode::TOO_MANY_REQUESTS, &"8".parse::<http::HeaderValue>().unwrap()));
    assert_eq!(body2, r#"{"title":"Too Many Requests","status":429}"#, "JSON under an API");
    let (status, _, _) = flood("/admin/nope", "text/html").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "an unknown URL under the area meets its middleware");
    let (status, _, body3) = flood("/admin/hooks/ping", "text/html").await;
    assert_eq!(
        (status, &body3[..]),
        (StatusCode::TOO_MANY_REQUESTS, r#"{"title":"Too Many Requests","status":429}"#),
        "and an API under it, in JSON"
    );
    let (status, _, _) = flood("/slow", "text/html").await;
    assert_eq!(status, StatusCode::OK, "the app's other routes never meet the limit");
    assert!(!body.is_empty());
}

/// The same with no middleware of the app's own, where an area's or API's first runs in the
/// stages' own future (`Steps::around`): the same ones run, in the same order, for the same
/// requests, and one that answers itself still answers.
#[tokio::test]
async fn an_area_or_an_api_has_middleware_where_the_app_has_none() {
    let steps = || {
        crate::Methods::reads(get(|headers: http::HeaderMap| async move {
            headers.get("x-steps").map_or(String::new(), |v| v.to_str().unwrap().to_string())
        }))
    };
    let router = App::new(Routes::from(Table::new().route("/slow", steps().0)))
        .error_page(test_error_page, ())
        .area::<AdminQuick>(|quick| quick.route::<AdminQuickSlow>(steps()).middleware(Step("quick", false)))
        .area::<Admin>(|admin| {
            admin
                .middleware((Step("admin", false), Step("limit", true)))
                .route::<AdminSlow>(steps())
                .middleware(Step("last", false))
        })
        .area::<AdminOther>(|other| other.route::<AdminOtherSlow>(steps()))
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(steps()).middleware(Step("api", true)))
        .api::<AdminHooks>(|hooks| hooks.route::<AdminHooksPing>(steps()).middleware(Step("hooks", false)))
        .router();
    for (uri, met) in [
        ("/slow", ""),
        ("/admin/slow", "admin limit last"),
        ("/admin/quick/slow", "admin limit last quick"),
        ("/admin/other/slow", "admin limit last"),
        ("/api/slow", "api"),
        ("/admin/hooks/ping", "admin limit last hooks"),
    ] {
        assert_eq!(call_with(router.clone(), "GET", uri, None, Some("text/html")).await.2, met, "{uri}");
    }
    for (uri, status) in [
        ("/slow", StatusCode::OK),
        ("/admin/slow", StatusCode::TOO_MANY_REQUESTS),
        ("/admin/quick/slow", StatusCode::TOO_MANY_REQUESTS),
        ("/admin/nope", StatusCode::TOO_MANY_REQUESTS),
        ("/api/slow", StatusCode::TOO_MANY_REQUESTS),
        ("/admin/hooks/ping", StatusCode::TOO_MANY_REQUESTS),
    ] {
        let req = Request::get(uri).header("accept", "text/html").header("x-flood", "1").body(Body::empty()).unwrap();
        assert_eq!(router.clone().oneshot(req).await.unwrap().status(), status, "{uri}");
    }
}

/// Adds its name to the answer's `x-met`, so a test reads the middleware a request met, the
/// innermost first, a `404`'s too.
struct Met(&'static str);

impl crate::Middleware for Met {
    async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
        let mut res = next.run(req).await;
        res.headers_mut().append("x-met", http::HeaderValue::from_static(self.0));
        res
    }
}

/// A parameter route of the area `/shop`, which can match the prefix of the area inside it.
#[derive(crate::Route)]
#[route("/shop/{id}")]
struct ShopAny<'a> {
    id: &'a str,
}

/// A parameter route of the area `/shop/desk`, which no other prefix holds a path of.
#[derive(crate::Route)]
#[route("/shop/desk/{id}")]
struct ShopDeskAny<'a> {
    id: &'a str,
}

/// An app whose area `/shop`, and `/shop/desk` inside it, each set a CSP source and middleware,
/// the outer one a deadline and both a body limit, over the app's shorter deadline and smaller
/// limit; with `catch_all`, the app's `/{*rest}` answers every path no other route does, and with
/// `shop_any`, the outer area's `/shop/{id}` every segment under `/shop`, `/shop/desk` among them,
/// and the inner area's `/shop/desk/{id}` every segment under `/shop/desk`.
/// Each route waits 200 ms for a `GET` with `x-slow`, and answers a `POST` with the length of
/// its body.
fn shop_app(catch_all: bool, shop_any: bool) -> Router {
    let answer = || {
        get(|headers: http::HeaderMap| async move {
            if headers.contains_key("x-slow") {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            "done"
        })
        .post(|body: crate::http::Bytes| async move { body.len().to_string() })
    };
    let routes = if catch_all { Table::new().route("/{*rest}", answer()) } else { Table::new() };
    App::new(Routes::from(routes))
        .error_page(test_error_page, ())
        .deadline(Duration::from_millis(50))
        .body_limit(1 << 10)
        .middleware(Met("app"))
        .area::<Shop>(|shop| {
            let shop = if shop_any { shop.route::<ShopAny>(crate::Methods::reads(answer())) } else { shop };
            shop.route::<ShopItem>(crate::Methods::reads(answer()))
                .deadline(Duration::from_secs(10))
                .body_limit(4 << 10)
                .policy(|p| p.img_src("https://img.example"))
                .middleware(Met("shop"))
        })
        .area::<ShopDesk>(|desk| {
            let desk = if shop_any { desk.route::<ShopDeskAny>(crate::Methods::reads(answer())) } else { desk };
            desk.route::<ShopDeskItem>(crate::Methods::reads(answer()))
                .body_limit(8 << 10)
                .policy(|p| p.script_src("https://js.example"))
                .middleware(Met("desk"))
        })
        .router()
}

/// A request to `shop_app`, from the app's own page: its status, the middleware it met (the
/// innermost first, between spaces), its CSP and its body.
async fn shop_call(router: &Router, method: &str, path: &str, slow: bool, body: usize) -> (StatusCode, String, String, String) {
    let mut req = Request::builder().method(method).uri(path).header("sec-fetch-site", "same-origin");
    if slow {
        req = req.header("x-slow", "1");
    }
    let res = router.clone().oneshot(req.body(Body::from(vec![b'a'; body])).unwrap()).await.unwrap();
    let (parts, body) = res.into_parts();
    let met = parts.headers.get_all("x-met").iter().map(|v| v.to_str().unwrap()).collect::<Vec<_>>().join(" ");
    let csp = parts.headers.get(http::header::CONTENT_SECURITY_POLICY).map_or("", |v| v.to_str().unwrap()).to_string();
    (parts.status, met, csp, String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap())
}

/// A route in an area meets its area's deadline, body limit, CSP and middleware, and in an area
/// inside another those of both, the inner one's limit over the outer's and the outer's deadline
/// where the inner sets none; read from the route the router matched (#1213).
#[tokio::test]
async fn a_route_in_an_area_meets_its_areas_deadline_body_limit_csp_and_middleware() {
    let router = shop_app(false, false);
    let (status, met, csp, body) = shop_call(&router, "GET", "/shop/desk/item", true, 0).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, "done"), "the outer area's deadline, not the app's 50 ms");
    assert_eq!(met, "desk shop app", "the app's middleware, then the outer area's, then the inner one's");
    assert!(csp.contains("https://js.example") && csp.contains("https://img.example"), "both areas' sources: {csp}");
    assert_eq!(shop_call(&router, "POST", "/shop/desk/item", false, 6 << 10).await.3, "6144", "the inner area's limit");
    assert_eq!(shop_call(&router, "POST", "/shop/desk/item", false, 9 << 10).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    let (status, met, csp, body) = shop_call(&router, "GET", "/shop/item", true, 0).await;
    assert_eq!((status, &body[..], &met[..]), (StatusCode::OK, "done", "shop app"));
    assert!(csp.contains("https://img.example") && !csp.contains("https://js.example"), "the outer area's alone: {csp}");
    assert_eq!(shop_call(&router, "POST", "/shop/item", false, 3 << 10).await.3, "3072", "the outer area's limit");
    assert_eq!(shop_call(&router, "POST", "/shop/item", false, 5 << 10).await.0, StatusCode::PAYLOAD_TOO_LARGE);
}

/// An unknown URL's `404` belongs to the area its path is under: it meets that area's middleware
/// and has its CSP, and one outside every area the app's alone (#1213).
#[tokio::test]
async fn an_unknown_url_under_an_areas_prefix_is_answered_with_the_areas_settings() {
    let router = shop_app(false, false);
    let (status, met, csp, _) = shop_call(&router, "GET", "/shop/desk/nope", false, 0).await;
    assert_eq!((status, &met[..]), (StatusCode::NOT_FOUND, "desk shop app"));
    assert!(csp.contains("https://js.example") && csp.contains("https://img.example"), "{csp}");
    let (status, met, csp, _) = shop_call(&router, "GET", "/shop/nope", false, 0).await;
    assert_eq!((status, &met[..]), (StatusCode::NOT_FOUND, "shop app"));
    assert!(csp.contains("https://img.example") && !csp.contains("https://js.example"), "{csp}");
    let (status, met, csp, _) = shop_call(&router, "GET", "/nope", false, 0).await;
    assert_eq!((status, &met[..]), (StatusCode::NOT_FOUND, "app"));
    assert!(!csp.contains("https://img.example") && !csp.contains("https://js.example"), "{csp}");
}

/// A catch-all of the app's that matches a path under an area answers it with that area's
/// settings, its deadline, body limit, CSP and middleware, and every other path with the app's:
/// a route that can reach under another prefix is read by the request's path (#1213).
#[tokio::test]
async fn a_catch_all_outside_an_area_answers_under_it_with_the_areas_settings() {
    let router = shop_app(true, false);
    let (status, met, csp, body) = shop_call(&router, "GET", "/shop/desk/other", true, 0).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, "done"), "the outer area's deadline");
    assert_eq!(met, "desk shop app");
    assert!(csp.contains("https://js.example") && csp.contains("https://img.example"), "{csp}");
    assert_eq!(shop_call(&router, "POST", "/shop/other", false, 3 << 10).await.3, "3072", "the area's limit");
    let (status, met, csp, body) = shop_call(&router, "GET", "/other", false, 0).await;
    assert_eq!((status, &body[..], &met[..]), (StatusCode::OK, "done", "app"), "the app's alone outside the areas");
    assert!(!csp.contains("https://img.example") && !csp.contains("https://js.example"), "{csp}");
    assert_eq!(shop_call(&router, "GET", "/other", true, 0).await.0, StatusCode::SERVICE_UNAVAILABLE, "the app's deadline");
    assert_eq!(shop_call(&router, "POST", "/other", false, 3 << 10).await.0, StatusCode::PAYLOAD_TOO_LARGE, "the app's limit");
}

/// An outer area's parameter route that matches the prefix of an area inside it (`/shop/{id}` at
/// `/shop/desk`) answers it with the inner area's settings, as every request under that prefix
/// meets: its middleware, CSP and body limit, and the outer area's deadline where it sets none.
/// Another segment keeps the outer area's alone (#1213).
#[tokio::test]
async fn an_outer_areas_parameter_route_at_an_inner_areas_prefix_meets_the_inner_areas_settings() {
    let router = shop_app(false, true);
    let (status, met, csp, body) = shop_call(&router, "GET", "/shop/desk", true, 0).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, "done"), "the outer area's deadline, not the app's 50 ms");
    assert_eq!(met, "desk shop app", "the inner area's middleware too");
    assert!(csp.contains("https://js.example") && csp.contains("https://img.example"), "both areas' sources: {csp}");
    assert_eq!(shop_call(&router, "POST", "/shop/desk", false, 6 << 10).await.3, "6144", "the inner area's limit");
    assert_eq!(shop_call(&router, "POST", "/shop/desk", false, 9 << 10).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    let (status, met, csp, body) = shop_call(&router, "GET", "/shop/other", true, 0).await;
    assert_eq!((status, &body[..], &met[..]), (StatusCode::OK, "done", "shop app"));
    assert!(csp.contains("https://img.example") && !csp.contains("https://js.example"), "the outer area's alone: {csp}");
    assert_eq!(shop_call(&router, "POST", "/shop/other", false, 6 << 10).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    // The inner area's own parameter route, which has its scope from when the router is built.
    let (status, met, csp, body) = shop_call(&router, "GET", "/shop/desk/other", true, 0).await;
    assert_eq!((status, &body[..], &met[..]), (StatusCode::OK, "done", "desk shop app"), "the outer area's deadline too");
    assert!(csp.contains("https://js.example") && csp.contains("https://img.example"), "both areas' sources: {csp}");
    assert_eq!(shop_call(&router, "POST", "/shop/desk/other", false, 6 << 10).await.3, "6144", "the inner area's limit");
    assert_eq!(shop_call(&router, "POST", "/shop/desk/other", false, 9 << 10).await.0, StatusCode::PAYLOAD_TOO_LARGE);
}

/// An app's catch-all that answers a path under Corten's own `/corten/` or the assets' prefix
/// answers it with the app's settings alone, beside an area: no area's middleware and no tag, as
/// Corten's own routes are answered; elsewhere a page is tagged, and under the area it meets the
/// area's middleware (#1213).
#[tokio::test]
async fn a_catch_all_at_cortens_own_prefixes_answers_with_the_apps_settings() {
    let router = App::new(Routes::from(Table::new().route("/{*rest}", get(|| async { "done" }))))
        .middleware(Met("app"))
        .assets(RefusedStatic)
        .area::<Shop>(|shop| shop.route::<ShopItem>(crate::Methods::reads(get(|| async { "item" }))).middleware(Met("shop")))
        .router();
    let call = |path: &'static str| {
        let req = Request::get(path).header("if-none-match", r#"W/"other""#).body(Body::empty()).unwrap();
        let router = router.clone();
        async move {
            let res = router.oneshot(req).await.unwrap();
            let met = res.headers().get_all("x-met").iter().map(|v| v.to_str().unwrap()).collect::<Vec<_>>().join(" ");
            (res.status(), met, res.headers().contains_key(http::header::ETAG))
        }
    };
    // (`/assets/{version}/{*path}` is the assets' own route, so the catch-all never sees a path
    // with two segments under it.)
    for path in ["/corten/nope", "/assets/nope"] {
        assert_eq!(call(path).await, (StatusCode::OK, "app".to_string(), false), "{path}: Corten's own, untagged");
    }
    assert_eq!(call("/other").await, (StatusCode::OK, "app".to_string(), true), "the app's page, tagged");
    assert_eq!(call("/shop/other").await, (StatusCode::OK, "shop app".to_string(), true), "the area's");
}

/// A middleware reads the client's address as a handler would, and the answer is then private.
#[tokio::test]
async fn a_middleware_reads_the_client_address() {
    struct Seen;
    impl crate::Middleware for Seen {
        async fn call(&self, mut req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            let ip = match crate::ClientIp::of(&mut req) {
                Ok(ip) => ip.map_or("none".to_string(), |crate::ClientIp(ip)| ip.to_string()),
                Err(error) => return crate::response::IntoResponse::into_response(error),
            };
            req.headers_mut().insert("x-ip", ip.parse().unwrap());
            next.run(req).await
        }
    }
    let routes = Table::new().route(
        "/",
        get(|headers: http::HeaderMap, ip: Option<crate::ClientIp>| async move {
            format!(
                "{} {}",
                headers["x-ip"].to_str().unwrap(),
                ip.map_or("none".to_string(), |crate::ClientIp(ip)| ip.to_string())
            )
        }),
    );
    let app = || App::new(Routes::from(routes.clone()));
    let router = app().middleware(Seen).router();
    let (status, _, body) = call_with(router.clone(), "GET", "/", None, Some("text/html")).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, "none none"), "valid settings with no peer");

    let address = std::net::SocketAddr::from(([203, 0, 113, 8], 1));
    let (status, headers, body) = call_with(router.layer(peer(address)), "GET", "/", None, Some("text/html")).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, "203.0.113.8 203.0.113.8"), "the same address both ways");
    assert_eq!(headers["cache-control"], "private, no-cache", "an answer for one address is private");

    struct DiscardContext;
    impl crate::Middleware for DiscardContext {
        async fn call(&self, mut req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            assert!(crate::ClientIp::of(&mut req).unwrap().is_some(), "cache the address before dropping the policy");
            req.extensions_mut().remove::<crate::Signal>();
            next.run(req).await
        }
    }
    let router = app().middleware((DiscardContext, Seen)).router().layer(peer(address));
    let (status, _, _) = call_with(router, "GET", "/", None, Some("text/html")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "even a cached address cannot stand in for missing policy");
}

/// An app handed a request whose address another app already looked up keeps its own answer private
/// too: every read marks the request it is read from, not only the one that looked it up.
#[tokio::test]
async fn an_address_another_app_looked_up_still_makes_the_answer_private() {
    let shared =
        |crate::ClientIp(ip): crate::ClientIp| async move { ([("cache-control", "public, max-age=600")], ip.to_string()) };
    let inner = App::new(Routes::from(Table::new().route("/", get(shared)))).router();
    let outer = get(move |mut req: crate::http::Request| {
        let inner = inner.clone();
        async move {
            assert!(crate::ClientIp::of(&mut req).unwrap().is_some(), "looked up by the outer app");
            let res = inner.oneshot(req).await.unwrap();
            let kept = res.headers()["cache-control"].to_str().unwrap().to_string();
            ([("x-inner", kept)], res)
        }
    });
    let address = std::net::SocketAddr::from(([203, 0, 113, 8], 1));
    let router = App::new(Routes::from(Table::new().route("/", outer))).router().layer(peer(address));
    let (_, headers, body) = call_with(router, "GET", "/", None, Some("text/html")).await;
    assert_eq!(body, "203.0.113.8");
    assert!(headers["x-inner"].to_str().unwrap().contains("private"), "{headers:?}");
}

/// An app given a request whose address an app before it found through its own proxies uses that one,
/// in its handler and its error page, though it lists no proxy itself.
#[tokio::test]
async fn an_address_another_app_looked_up_is_the_error_page_s_too() {
    let page =
        |_: Failure, req: Req, ip: crate::ClientIp| async move { req.test_page("Failed", html! { <p>{ip.0.to_string()}</p> }) };
    let ip = |crate::ClientIp(ip): crate::ClientIp| async move { ip.to_string() };
    let inner = App::new(Routes::from(Table::new().route("/ip", get(ip)))).error_page(page, ()).router();
    let outer = get(move |mut req: crate::http::Request| {
        let inner = inner.clone();
        async move {
            crate::ClientIp::of(&mut req).unwrap();
            inner.oneshot(req).await.unwrap()
        }
    });
    let routes = Table::new().route("/ip", outer.clone()).route("/nowhere", outer);
    let router = App::new(Routes::from(routes)).policy(crate::security::Policy::new().proxy("10.0.0.0/8")).router();
    for (path, status, want) in
        [("/ip", StatusCode::OK, "198.51.100.7"), ("/nowhere", StatusCode::NOT_FOUND, "<p>198.51.100.7</p>")]
    {
        let mut req = Request::get(path).header("accept", "text/html").header("x-forwarded-for", "198.51.100.7");
        req.extensions_mut().unwrap().insert(crate::PeerAddr("10.0.0.9:1".parse().unwrap()));
        let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), status, "{path}");
        let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
        assert!(body.contains(want), "{path}: {body}");
    }
}

/// An error page that draws the kept address is that visitor's alone, whatever a middleware told
/// the caches; one that has none to draw is not marked for it.
#[tokio::test]
async fn an_error_page_that_reads_the_kept_address_is_private() {
    #[derive(Clone)]
    struct Cached;
    impl crate::Middleware for Cached {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> crate::http::Response {
            let mut res = next.run(req).await;
            res.headers_mut().insert("cdn-cache-control", HeaderValue::from_static("public, max-age=600"));
            res
        }
    }
    let page = |_: Failure, req: Req, ip: Option<crate::ClientIp>| async move {
        req.test_page("Failed", html! { <p>{ip.map_or("none".to_string(), |ip| ip.0.to_string())}</p> })
    };
    // A handler's own failure: the page for a refusal or an unknown URL is never shared anyway.
    let routes = Table::new().route("/fails", get(|| async { Err::<String, _>(Error::not_found()) }));
    let app = App::new(Routes::from(routes)).policy(crate::security::Policy::new().proxy("10.0.0.0/8"));
    let router = app.error_page(page, ()).middleware(Cached).router();
    for (peer, drawn, shared) in [(Some("10.0.0.9:1"), "198.51.100.7", false), (None, "none", true)] {
        let mut req = Request::get("/fails").header("accept", "text/html").header("x-forwarded-for", "198.51.100.7");
        if let Some(peer) = peer {
            req.extensions_mut().unwrap().insert(crate::PeerAddr(peer.parse().unwrap()));
        }
        let (parts, body) = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
        let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
        assert!(body.contains(&format!("<p>{drawn}</p>")), "{body}");
        assert!(parts.headers["cache-control"].to_str().unwrap().contains("private"), "{:?}", parts.headers);
        assert_eq!(parts.headers.contains_key("cdn-cache-control"), shared, "{drawn}: {:?}", parts.headers);
    }
}

/// The error page's `ClientIp` is the one a handler of the same request finds, through the app's
/// proxies and with an address the request was given, whether or not the handler read it (#3813).
#[tokio::test]
async fn the_error_page_finds_the_client_address_the_handler_does() {
    let page = |_: Failure, req: Req, ip: Option<crate::ClientIp>| async move {
        let ip = ip.map_or("none".to_string(), |crate::ClientIp(ip)| ip.to_string());
        req.test_page("Failed", html! { <p>"address "{ip}</p> })
    };
    let app = |policy| {
        let routes = Table::new()
            .route("/ip", get(|ip: Option<crate::ClientIp>| async move { ip.map_or("none".to_string(), |ip| ip.0.to_string()) }))
            .route("/unread", get(|| async { Err::<String, _>(Error::not_found()) }))
            .route("/read", get(|_: Option<crate::ClientIp>| async { Err::<String, _>(Error::not_found()) }))
            .route("/write", crate::router::post(|| async { "written" }));
        App::new(Routes::from(routes)).policy(policy).error_page(page, ()).router()
    };
    let proxied = || crate::security::Policy::new().proxy("10.0.0.0/8");
    let unreadable = HeaderValue::from_bytes(b"198.51.100.1, \xff").unwrap();
    let line = HeaderValue::from_static;
    let cases = [
        ("no proxy listed", crate::security::Policy::new(), Some("10.0.0.9:1"), vec![line("198.51.100.7")], "10.0.0.9"),
        ("no address", crate::security::Policy::new(), None, vec![], "none"),
        ("a proxy", proxied(), Some("10.0.0.9:1"), vec![line("1.1.1.1, 198.51.100.7")], "198.51.100.7"),
        ("lines", proxied(), Some("10.0.0.9:1"), vec![line("1.1.1.1"), line("198.51.100.7"), line("10.0.0.2")], "198.51.100.7"),
        ("nothing forwarded", proxied(), Some("10.0.0.9:1"), vec![], "10.0.0.9"),
        ("not from the proxy", proxied(), Some("203.0.113.8:1"), vec![line("198.51.100.7")], "203.0.113.8"),
        ("not text", proxied(), Some("10.0.0.9:1"), vec![line("1.1.1.1"), unreadable, line("10.0.0.2")], "10.0.0.2"),
    ];
    for (name, policy, peer, lines, want) in cases {
        let router = app(policy);
        let ask = async |method: &str, path: &str, site: &str| {
            let mut req =
                Request::builder().method(method).uri(path).header("accept", "text/html").header("sec-fetch-site", site);
            for line in &lines {
                req = req.header("x-forwarded-for", line);
            }
            let mut req = req.body(Body::empty()).unwrap();
            if let Some(peer) = peer {
                req.extensions_mut().insert(crate::PeerAddr(peer.parse().unwrap()));
            }
            let res = router.clone().oneshot(req).await.unwrap();
            let status = res.status();
            (status, String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap())
        };
        assert_eq!(ask("GET", "/ip", "same-origin").await, (StatusCode::OK, want.to_string()), "{name}: the handler");
        for (method, path, site, status) in [
            ("GET", "/unread", "same-origin", StatusCode::NOT_FOUND),
            ("GET", "/read", "same-origin", StatusCode::NOT_FOUND),
            ("GET", "/nowhere", "same-origin", StatusCode::NOT_FOUND),
            ("POST", "/write", "cross-site", StatusCode::FORBIDDEN),
        ] {
            let (answered, body) = ask(method, path, site).await;
            assert_eq!(answered, status, "{name} {path}");
            assert!(body.contains(&format!("<p>address {want}</p>")), "{name} {path}: {want}: {body}");
        }
    }
}

/// The error page's address is the request's as it came in: a middleware that corrects
/// `X-Forwarded-For` changes the handler's alone, as the guide says, and a layer changes both.
#[tokio::test]
async fn the_error_page_s_client_address_is_the_one_before_middleware() {
    fn corrected(mut req: crate::http::Request) -> crate::http::Request {
        req.headers_mut().insert("x-forwarded-for", HeaderValue::from_static("198.51.100.7"));
        req
    }
    #[derive(Clone)]
    struct Corrects;
    impl crate::Middleware for Corrects {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> crate::http::Response {
            next.run(corrected(req)).await
        }
    }
    let page =
        |_: Failure, req: Req, ip: crate::ClientIp| async move { req.test_page("Failed", html! { <p>{ip.0.to_string()}</p> }) };
    let app = || {
        let routes = Table::new()
            .route("/ip", get(|ip: crate::ClientIp| async move { ip.0.to_string() }))
            .route("/fails", get(|_: crate::ClientIp| async { Err::<String, _>(Error::not_found()) }));
        App::new(Routes::from(routes)).policy(crate::security::Policy::new().proxy("10.0.0.0/8")).error_page(page, ())
    };
    let inside = app().middleware(Corrects).router();
    let outside = app().router().layer(tower::util::MapRequestLayer::new(corrected));
    for (router, failed) in [(inside, "203.0.113.8"), (outside, "198.51.100.7")] {
        let ask = async |path: &str| {
            let req = Request::get(path).header("accept", "text/html").header("x-forwarded-for", "203.0.113.8");
            let mut req = req.body(Body::empty()).unwrap();
            req.extensions_mut().insert(crate::PeerAddr("10.0.0.9:1".parse().unwrap()));
            let res = router.clone().oneshot(req).await.unwrap();
            String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
        };
        assert_eq!(ask("/ip").await, "198.51.100.7");
        let body = ask("/fails").await;
        assert!(body.contains(&format!("<p>{failed}</p>")), "{failed}: {body}");
    }
}

/// The address is kept for an error page whose `Caller` or own extractor can read it, and not for
/// one that takes only what cannot (`ErrorPageFn::READS_ADDRESS`).
#[tokio::test]
async fn an_error_page_s_caller_and_own_extractors_find_the_client_address() {
    #[derive(Clone, Hash)]
    struct From(String);
    impl<S: Sync> crate::Identify<S> for From {
        async fn identify(parts: &http::request::Parts, _: &S) -> std::result::Result<Self, crate::Refused> {
            let found = crate::ClientIp::unmarked(&parts.extensions, &parts.headers).unwrap();
            Ok(Self(found.map_or("none".to_string(), |ip| ip.0.to_string())))
        }
    }
    struct Own(crate::ClientIp);
    impl<S: Send + Sync> crate::extract::FromRequestParts<S> for Own {
        type Rejection = crate::http::Response;
        async fn from_request_parts(parts: &mut http::request::Parts, state: &S) -> std::result::Result<Self, Self::Rejection> {
            <crate::ClientIp as crate::extract::FromRequestParts<S>>::from_request_parts(parts, state).await.map(Self)
        }
    }
    fn reads<H: crate::page::ErrorPageFn<T, ()>, T>(_: &H) -> bool {
        H::READS_ADDRESS
    }
    let caller = |_: Failure, req: Req, at: Option<crate::Caller<From>>| async move {
        req.test_page("Failed", html! { <p>{at.unwrap().0.0}</p> })
    };
    let own = |_: Failure, req: Req, at: Own| async move { req.test_page("Failed", html! { <p>{at.0.0.to_string()}</p> }) };
    let tried = |_: Failure, req: Req, ip: std::result::Result<crate::ClientIp, crate::http::Response>| async move {
        req.test_page("Failed", html! { <p>{ip.unwrap().0.to_string()}</p> })
    };
    let neither = |_: Failure, req: Req, _: http::HeaderMap| async move { req.test_page("Failed", html! { <p>"none"</p> }) };
    assert!(reads(&caller) && reads(&own) && reads(&tried) && !reads(&neither));
    let app = || App::new(Routes::from(Table::new())).policy(crate::security::Policy::new().proxy("10.0.0.0/8"));
    let pages = [app().error_page(caller, ()), app().error_page(own, ()), app().error_page(tried, ())];
    for (i, app) in pages.into_iter().enumerate() {
        let mut req = Request::get("/nowhere").header("accept", "text/html").header("x-forwarded-for", "198.51.100.7");
        req.extensions_mut().unwrap().insert(crate::PeerAddr("10.0.0.9:1".parse().unwrap()));
        let res = app.router().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let body = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
        assert!(body.contains("<p>198.51.100.7</p>"), "{i}: {body}");
    }
}

/// A layout read started for Corten's own error page finds the visitor's address as well.
#[tokio::test]
async fn a_layout_read_at_the_error_page_finds_the_client_address() {
    use std::sync::{Arc, Mutex};
    #[derive(Clone, Default)]
    struct Seen(Arc<Mutex<Vec<Option<std::net::IpAddr>>>>);
    impl crate::LayoutRead for Seen {
        type Value = ();
        fn start(&self, parts: &http::request::Parts) -> Option<impl std::future::Future<Output = ()> + Send + 'static> {
            let found = crate::ClientIp::unmarked(&parts.extensions, &parts.headers).unwrap();
            self.0.lock().unwrap().push(found.map(|ip| ip.0));
            Some(async {})
        }
        fn view(_: &()) -> impl Render + '_ {
            ""
        }
    }
    let seen = Seen::default();
    let app = App::new(Routes::from(Table::new())).policy(crate::security::Policy::new().proxy("10.0.0.0/8"));
    let router = app.layout_read(seen.clone()).router();
    let mut req = Request::get("/nowhere").header("accept", "text/html").header("x-forwarded-for", "198.51.100.7");
    req.extensions_mut().unwrap().insert(crate::PeerAddr("10.0.0.9:1".parse().unwrap()));
    let res = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert_eq!(*seen.0.lock().unwrap(), [Some("198.51.100.7".parse().unwrap())]);
}

#[cfg(feature = "log")]
#[test]
fn client_ip_logs_missing_context_even_when_the_error_is_discarded() {
    let lines = Lines(Arc::default());
    let _logs = log_to(&lines);
    let mut request = Request::new(Body::empty());
    request.extensions_mut().insert(crate::Signal::with_body_limit(1024));
    assert!(matches!(crate::ClientIp::of(&mut request), Ok(None)), "valid settings with no peer");
    assert!(lines.0.lock().unwrap().is_empty(), "no peer is not an error");

    request.extensions_mut().remove::<crate::Signal>();
    assert!(crate::ClientIp::of(&mut request).ok().flatten().is_none());
    let log = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("corten::ClientIp: missing the deadline stage's trusted proxies"), "{log}");
}

/// `App::layer` is made once, around the whole app; it sees the request before its route is
/// matched, and may change the answer's body: after the layer the router empties a `HEAD`'s and
/// gives it that body's length, and leaves any other answer's length to the server, which writes
/// it from the body it is handed.
#[tokio::test]
async fn an_app_layer_is_made_once_outside_the_router() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    #[derive(Clone)]
    struct Count(Arc<AtomicUsize>);
    impl<S> tower_layer::Layer<S> for Count {
        type Service = S;
        fn layer(&self, inner: S) -> S {
            self.0.fetch_add(1, Ordering::Relaxed);
            inner
        }
    }
    let made = Arc::new(AtomicUsize::new(0));
    let matched = Arc::new(AtomicBool::new(false));
    let saw = matched.clone();
    let routes =
        Table::new().route("/", get(|| async { "hi" })).route("/other", get(|| async { "other" }).post(|| async { "posted" }));
    let router = App::new(Routes::from(routes))
        .layer(tower::util::MapResponseLayer::new(|res: crate::response::Response| {
            res.map(|_| Body::from("changed by the layer"))
        }))
        .layer(tower::util::MapRequestLayer::new(move |req: Request<Body>| {
            saw.fetch_or(req.extensions().get::<crate::middleware::MatchedPath>().is_some(), Ordering::Relaxed);
            req
        }))
        .layer(Count(made.clone()))
        .router();
    assert_eq!(made.load(Ordering::Relaxed), 1);
    let (status, headers, body) = call(router.clone(), "GET", None).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "changed by the layer"));
    assert!(!headers.contains_key("content-length"), "no length from inside the layer: {headers:?}");
    let (status, headers, body) = call(router, "HEAD", None).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, ""));
    assert_eq!(headers["content-length"], "20");
    assert!(!matched.load(Ordering::Relaxed), "a layer runs before the route is matched");
}

/// The router gives a `HEAD` no length where its `GET` has none, including a handler's `101`.
/// This checks the router's response before the connection can change it.
#[tokio::test]
async fn a_head_says_no_length_where_its_get_has_none() {
    let routes = Table::new()
        .route("/", get(|| async { "hi" }))
        .route("/switch", get(|| async { (StatusCode::SWITCHING_PROTOCOLS, "to") }))
        .route("/done", get(|| async { (StatusCode::NO_CONTENT, "said") }))
        .route("/same", get(|| async { StatusCode::NOT_MODIFIED }))
        .route("/chunked", get(|| async { ([(header::TRANSFER_ENCODING, "chunked")], "in chunks") }));
    let router = App::new(Routes::from(routes)).router();
    let (_, headers, body) = call_with(router.clone(), "HEAD", "/", None, None).await;
    assert_eq!((&headers["content-length"], body.as_str()), (&http::HeaderValue::from_static("2"), ""));
    for (path, status) in [
        ("/switch", StatusCode::SWITCHING_PROTOCOLS),
        ("/done", StatusCode::NO_CONTENT),
        ("/same", StatusCode::NOT_MODIFIED),
        ("/chunked", StatusCode::OK),
    ] {
        let (answered, headers, body) = call_with(router.clone(), "HEAD", path, None, None).await;
        assert_eq!(answered, status, "{path}");
        assert!(!headers.contains_key("content-length") && body.is_empty(), "{path}: {headers:?}");
    }
}

/// The server writes an answer's length from the body it is handed
/// (docs/design.md#choice-axum-router): the body an app layer left, `content-length: 0` for an
/// empty one, and none for a `204`, even one given a body. A `HEAD` carries the length its `GET`
/// does, from the router, so none for a `204` or a `304` either. An answer that says
/// `Transfer-Encoding` itself is sent chunked, with no length beside it or in its `HEAD`.
#[tokio::test]
async fn the_server_writes_an_answer_s_length_from_its_body() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let routes = Table::new()
        .route("/", get(|| async { "hi" }))
        .route("/empty", get(|| async { "" }))
        .route("/done", get(|| async { StatusCode::NO_CONTENT }))
        .route("/done/said", get(|| async { (StatusCode::NO_CONTENT, "said") }))
        .route("/same", get(|| async { StatusCode::NOT_MODIFIED }))
        .route("/chunked", get(|| async { ([(header::TRANSFER_ENCODING, "chunked")], "in chunks") }));
    let app = App::new(Routes::from(routes)).layer(tower::util::MapResponseLayer::new(|res: crate::response::Response| {
        use http_body::Body as _;
        match res.body().size_hint().exact() {
            Some(2) => res.map(|_| Body::from("changed by the layer")),
            _ => res,
        }
    }));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let send = |request: String| async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        answer.to_ascii_lowercase()
    };
    let ask = |method: &'static str, path: &'static str| {
        send(format!("{method} {path} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n"))
    };
    let lengths = |answer: &str| -> Vec<String> {
        answer.split("\r\n").filter_map(|line| line.strip_prefix("content-length: ")).map(str::to_owned).collect()
    };
    let (got, head) = (ask("GET", "/").await, ask("HEAD", "/").await);
    let (empty, empty_head) = (ask("GET", "/empty").await, ask("HEAD", "/empty").await);
    let (done, done_head) = (ask("GET", "/done").await, ask("HEAD", "/done").await);
    let (said, said_head) = (ask("GET", "/done/said").await, ask("HEAD", "/done/said").await);
    let (same, same_head) = (ask("GET", "/same").await, ask("HEAD", "/same").await);
    let (chunked, chunked_head) = (ask("GET", "/chunked").await, ask("HEAD", "/chunked").await);
    let older = send("GET / HTTP/1.0\r\nhost: localhost\r\n\r\n".to_owned()).await;
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();

    assert!(got.starts_with("http/1.1 200") && got.ends_with("\r\n\r\nchanged by the layer"), "{got}");
    assert_eq!(lengths(&got), ["20"], "{got}");
    assert!(head.starts_with("http/1.1 200") && head.ends_with("\r\n\r\n"), "{head}");
    assert_eq!(lengths(&head), ["20"], "{head}");
    assert!(empty.starts_with("http/1.1 200") && empty.ends_with("\r\n\r\n"), "{empty}");
    assert_eq!(lengths(&empty), ["0"], "{empty}");
    assert_eq!(lengths(&empty_head), ["0"], "{empty_head}");
    // RFC 9110 section 8.6: no `Content-Length` in a `204`, whatever body it was given, nor in
    // its `HEAD`.
    for answer in [&done, &done_head, &said, &said_head] {
        assert!(answer.starts_with("http/1.1 204") && answer.ends_with("\r\n\r\n"), "{answer}");
        assert!(lengths(answer).is_empty(), "{answer}");
    }
    // Nor a length of zero in a `304`, whose length may only be its `200`'s.
    for answer in [&same, &same_head] {
        assert!(answer.starts_with("http/1.1 304") && answer.ends_with("\r\n\r\n"), "{answer}");
        assert!(lengths(answer).is_empty(), "{answer}");
    }
    for answer in [&got, &head, &empty, &empty_head, &done, &done_head, &said, &said_head, &same, &same_head] {
        assert!(!answer.contains("transfer-encoding"), "{answer}");
    }
    // RFC 9112 section 6.2: no `Content-Length` beside a `Transfer-Encoding`.
    assert!(chunked.starts_with("http/1.1 200") && chunked.ends_with("\r\n\r\n9\r\nin chunks\r\n0\r\n\r\n"), "{chunked}");
    assert!(chunked.contains("\r\ntransfer-encoding: chunked\r\n") && lengths(&chunked).is_empty(), "{chunked}");
    assert!(chunked_head.starts_with("http/1.1 200") && chunked_head.ends_with("\r\n\r\n"), "{chunked_head}");
    assert!(lengths(&chunked_head).is_empty(), "{chunked_head}");
    // An HTTP/1.0 client, which reads no chunks, is told the length too.
    assert!(older.contains(" 200 ") && older.ends_with("\r\n\r\nchanged by the layer"), "{older}");
    assert_eq!(lengths(&older), ["20"], "{older}");
}
