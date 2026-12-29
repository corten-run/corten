use super::*;

/// Declining the JSON plan can still leave policy fields for the ordinary native writer.
#[cfg(feature = "json")]
fn staged_head(router: &Router, res: &crate::http::Response, head: bool, http11: bool) -> Vec<u8> {
    use crate::h1::head::{write, Asked};
    let crate::body::Framing::Ordinary(known, policy) = res.body().framing() else { panic!("unexpected planned JSON") };
    let policy = policy.map(|index| router.wire_policy(index));
    let mut out = Vec::new();
    let asked = Asked { head, http11, keep_alive: true };
    write(&mut out, res.status(), res.version(), &mut res.headers().clone(), known, asked, policy).unwrap();
    super::h1::undated(&out)
}

#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_fields_reach_only_the_native_writer() {
    let app = || {
        App::new(Routes::new())
            .dev(false)
            .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|| async { crate::Json(42_i64) })))
    };
    let request = |method: &'static str| Request::builder().method(method).uri("/api/slow").header("host", "localhost");
    let public = app().router();
    let router = app().build_router(true);
    // Inspect the returned bodies themselves: a public router must never defer fields. The plan
    // answers a request with credentials with the same fields as one without: a buffered answer
    // with no `Cache` mark goes out alike to every caller and to none.
    let credentials: &[&[(&str, &str)]] =
        &[&[], &[("cookie", "a=b")], &[("authorization", "Bearer abc")], &[("cookie", "a=b"), ("authorization", "Bearer abc")]];
    let mut anonymous = None;
    for (method, credential) in ["GET", "HEAD"].into_iter().flat_map(|method| credentials.iter().map(move |sent| (method, *sent)))
    {
        let make = || {
            let mut req = request(method);
            for (name, value) in credential {
                req = req.header(*name, *value);
            }
            req.body(Body::empty()).unwrap()
        };
        let eager = public.clone().oneshot(make()).await.unwrap();
        assert!(eager.body().read_fields().is_none());
        let mut expected = Vec::new();
        for (name, value) in eager.headers().iter().filter(|(name, _)| *name != http::header::CONTENT_LENGTH) {
            expected.extend_from_slice(name.as_str().as_bytes());
            expected.extend_from_slice(b": ");
            expected.extend_from_slice(value.as_bytes());
            expected.extend_from_slice(b"\r\n");
        }
        if credential.is_empty() {
            anonymous = Some(expected.clone());
        }
        assert_eq!(Some(&expected), anonymous.as_ref(), "{credential:?}: the stages answer every caller alike");
        let native = router.clone().oneshot(make()).await.unwrap();
        assert_eq!(native.body().read_fields().expect("planned").bytes(), expected, "{method} {credential:?}");
        assert_eq!(native.headers().get(http::header::CONTENT_LENGTH), eager.headers().get(http::header::CONTENT_LENGTH));
        assert_eq!(native.into_body().collect().await.unwrap().to_bytes(), eager.into_body().collect().await.unwrap().to_bytes());
    }
    let eager_map = |res: &crate::http::Response| {
        assert!(res.body().read_fields().is_none());
        assert!(res.headers().contains_key(http::header::X_CONTENT_TYPE_OPTIONS));
        assert!(res.headers().contains_key(http::header::CACHE_CONTROL));
    };
    // The proxy's credentials, origin, conditions and range every plan declines. A request given
    // to the router itself has no note from a connection, so the plan reads its names and
    // declines each.
    let date = "Wed, 11 Dec 2024 00:00:00 GMT";
    let declined = [
        ("proxy-authorization", "Basic YTpi"),
        ("x-api-key", "probe"),
        ("origin", "http://localhost"),
        ("if-match", "*"),
        ("if-none-match", "*"),
        ("if-modified-since", date),
        ("if-unmodified-since", date),
        ("if-range", "\"x\""),
        ("range", "bytes=0-0"),
    ];
    for (name, value) in declined {
        let req = || request("GET").header(name, value).body(Body::empty()).unwrap();
        let got = router.clone().oneshot(req()).await.unwrap();
        let expected = public.clone().oneshot(req()).await.unwrap();
        eager_map(&expected);
        assert_eq!(staged_head(&router, &got, false, true), staged_head(&public, &expected, false, true));
    }
    // The plan answers a coding offer, so a declined read that offers one needs a field the plan
    // declines. With compression it takes the ordinary stages, which defer the policy of the same
    // read without the offer and must not defer it with one.
    #[cfg(feature = "compress-rust")]
    {
        let req = |offer: Option<&'static str>| {
            let mut req = request("GET").header("x-api-key", "probe");
            if let Some(offer) = offer {
                req = req.header("accept-encoding", offer);
            }
            req.body(Body::empty()).unwrap()
        };
        let plain = router.clone().oneshot(req(None)).await.unwrap();
        assert!(plain.body().policy().is_some(), "a declined read without an offer defers its policy");
        let got = router.clone().oneshot(req(Some("gzip"))).await.unwrap();
        assert!(got.body().read_fields().is_none(), "the key declines the plan");
        assert!(got.body().policy().is_some(), "a declined read that offers a coding defers its policy");
        let expected = public.clone().oneshot(req(Some("gzip"))).await.unwrap();
        eager_map(&expected);
        assert_eq!(staged_head(&router, &got, false, true), staged_head(&public, &expected, false, true));
    }
    for method in ["GET", "HEAD", "POST"] {
        let req = || request(method).version(http::Version::HTTP_10).body(Body::empty()).unwrap();
        let got = router.clone().oneshot(req()).await.unwrap();
        let expected = public.clone().oneshot(req()).await.unwrap();
        eager_map(&expected);
        if method == "GET" {
            assert!(got.body().policy().is_some(), "an HTTP/1.0 GET can defer policy without a JSON plan");
        }
        assert_eq!(staged_head(&router, &got, method == "HEAD", false), staged_head(&public, &expected, method == "HEAD", false));
    }
    let wrong_host = || request("GET").header("host", "other.example").body(Body::empty()).unwrap();
    let refused = router.clone().oneshot(wrong_host()).await.unwrap();
    let expected = public.clone().oneshot(wrong_host()).await.unwrap();
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    eager_map(&expected);
    assert_eq!(staged_head(&router, &refused, false, true), staged_head(&public, &expected, false, true));
    let layered = app()
        .layer(OuterFn(|req, inner: crate::Router| async move {
            let res = inner.oneshot(req).await.unwrap();
            assert!(res.headers().contains_key(http::header::CONTENT_SECURITY_POLICY));
            res
        }))
        .build_router(true);
    for router in [layered, app().access_log(true).build_router(true)] {
        eager_map(&router.oneshot(request("GET").body(Body::empty()).unwrap()).await.unwrap());
    }
    fn twins<M: crate::Middleware>(app: impl Fn() -> App<M>) -> (crate::Router, crate::Router) {
        (app().dev(false).build_router(true), app().dev(false).router())
    }
    for (case, (native, public)) in [
        ("app middleware", twins(|| app().middleware(Step("app", false)))),
        // Page routes may be tagged. A body reader needs the scope's body and deadline stages.
        (
            "page route",
            twins(|| {
                App::new(Routes::from(Table::new().route("/api/slow", crate::route::get(|| async { crate::Json(1_i64) }).0)))
            }),
        ),
        (
            "body reader",
            twins(|| {
                App::new(Routes::new()).api::<ApiRoot>(|api| {
                    api.route::<ApiSlow>(crate::route::get(|_: crate::http::Bytes| async { crate::Json(1_i64) }))
                })
            }),
        ),
        (
            "CORS",
            twins(|| {
                App::new(Routes::new()).api::<ApiRoot>(|api| {
                    api.allow_origin("https://example.test").route::<ApiSlow>(crate::route::get(|| async { crate::Json(1_i64) }))
                })
            }),
        ),
        (
            "signal",
            twins(|| {
                App::new(Routes::new())
                    .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|_: Signal| async { crate::Json(1_i64) })))
            }),
        ),
    ] {
        let req = || request("GET").body(Body::empty()).unwrap();
        let got = native.clone().oneshot(req()).await.unwrap();
        let expected = public.clone().oneshot(req()).await.unwrap();
        eager_map(&expected);
        assert_eq!(staged_head(&native, &got, false, true), staged_head(&public, &expected, false, true), "{case}");
    }
}

/// The connection decodes its next request in the answer's map, so a planned answer gives back
/// the request's map only up to a staged answer's starting room.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_gives_back_at_most_a_staged_answer_s_header_room() {
    let router = App::new(Routes::new())
        .dev(false)
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|| async { crate::Json(42_i64) })))
        .build_router(true);
    let wide = [
        "user-agent",
        "accept-language",
        "cache-control",
        "pragma",
        "referer",
        "priority",
        "sec-fetch-dest",
        "sec-fetch-mode",
        "sec-fetch-site",
        "sec-fetch-user",
        "sec-ch-ua",
        "sec-ch-ua-mobile",
        "sec-ch-ua-platform",
        "x-forwarded-for",
    ];
    // With `Host`, eleven names fill the twelve slots exactly and twelve need a larger map.
    for (names, kept) in [(&wide[..2], true), (&wide[..11], true), (&wide[..12], false), (&wide[..], false)] {
        let mut req = Request::builder().uri("/api/slow").header(header::HOST, "localhost");
        for name in names {
            req = req.header(*name, "1");
        }
        let req = req.body(Body::empty()).unwrap();
        let room = req.headers().capacity();
        assert_eq!(room <= crate::response::APP_HEADERS, kept, "{room} slots");
        let got = router.clone().oneshot(req).await.unwrap();
        assert!(got.body().read_fields().is_some(), "{} fields", names.len() + 1);
        assert!(got.headers().is_empty());
        if kept {
            assert_eq!(got.headers().capacity(), room, "the request's map is reused");
        } else {
            assert_eq!(got.headers().capacity(), 0, "a map with {room} slots went with the request");
        }
    }
}

/// The stages negotiate a repeated offer once, across every line, and the plan answers with
/// the coding the ordinary stages would have chosen.
#[cfg(all(feature = "json", feature = "compress-rust"))]
#[tokio::test]
async fn planned_json_answers_repeated_coding_offers_with_the_negotiated_coding() {
    let app = || {
        App::new(Routes::new())
            .dev(false)
            .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|| async { crate::Json("data".repeat(1024)) })))
    };
    let native = app().build_router(true);
    let staged = app().router();
    for (first, second) in [("gzip", "identity"), ("identity", "gzip"), ("br;q=0.5", "gzip")] {
        let req = || {
            Request::builder()
                .uri("/api/slow")
                .header(header::HOST, "localhost")
                .header(header::ACCEPT_ENCODING, first)
                .header(header::ACCEPT_ENCODING, second)
                .body(Body::empty())
                .unwrap()
        };
        let got = native.clone().oneshot(req()).await.unwrap();
        let expected = staged.clone().oneshot(req()).await.unwrap();
        assert_eq!(got.status(), expected.status());
        assert_eq!(got.headers()[header::CONTENT_ENCODING], "gzip", "{first}, {second}");
        assert_eq!(expected.headers()[header::CONTENT_ENCODING], "gzip", "{first}, {second}");
        let mut fields = Vec::new();
        for (name, value) in expected.headers() {
            if name != header::CONTENT_LENGTH && name != header::CONTENT_ENCODING {
                fields.extend_from_slice(name.as_str().as_bytes());
                fields.extend_from_slice(b": ");
                fields.extend_from_slice(value.as_bytes());
                fields.extend_from_slice(b"\r\n");
            }
        }
        assert_eq!(got.body().read_fields().expect("the plan admits the offer").bytes(), fields, "{first}, {second}");
        assert_eq!(got.into_body().collect().await.unwrap().to_bytes(), expected.into_body().collect().await.unwrap().to_bytes());
    }
}

#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_leaves_scoped_middleware_on_the_native_path() {
    struct Mark(&'static str);
    impl crate::Middleware for Mark {
        async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            res.headers_mut().insert("x-ran", ::http::HeaderValue::from_static(self.0));
            res
        }
    }
    let get = || crate::route::get(|| async { crate::Json(42_i64) });
    for (app, marker) in [
        (App::new(Routes::new()).api::<ZoneApi>(|api| api.route::<ZoneApiPing>(get()).middleware(Mark("api"))), "api"),
        (
            App::new(Routes::new())
                .area::<Zone>(|area| area.middleware(Mark("area")))
                .api::<ZoneApi>(|api| api.route::<ZoneApiPing>(get())),
            "area",
        ),
    ] {
        let req = Request::builder().uri("/zone/api/ping").header("host", "localhost").body(Body::empty()).unwrap();
        let res = app.dev(false).build_router(true).oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert!(res.body().read_fields().is_none());
        assert_eq!(res.headers()["x-ran"], marker);
        assert_eq!(&res.into_body().collect().await.unwrap().to_bytes()[..], b"42");
    }
}

#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_declines_dev_stored_and_fallible_answers() {
    async fn fallible() -> crate::JsonResult<i64> {
        Ok(crate::Json(42))
    }
    let base = || App::new(Routes::new()).dev(false);
    for app in [
        base().dev(true).api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|| async { crate::Json(42_i64) }))),
        base().api::<ApiRoot>(|api| {
            api.route::<ApiSlow>(crate::route::get(|| async { crate::Json(crate::json::Raw::new("42").unwrap()) }))
        }),
        base().api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(fallible))),
    ] {
        let req = Request::builder().uri("/api/slow").header("host", "localhost").body(Body::empty()).unwrap();
        let res = app.build_router(true).oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert!(res.body().read_fields().is_none());
        assert_eq!(res.headers()[header::CONTENT_TYPE], crate::api::JSON);
        assert_eq!(&res.into_body().collect().await.unwrap().to_bytes()[..], b"42");
    }
}

#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_declines_other_slots_hosts_and_ambiguous_scopes() {
    #[derive(crate::Route)]
    #[route("/api/{section}/quote")]
    struct Quote<'a> {
        section: &'a str,
    }
    let app = || {
        App::new(Routes::new())
            .dev(false)
            .policy(crate::security::Policy::new().host("localhost"))
            .api::<ApiRoot>(|api| {
                api.route::<ApiSlow>(
                    crate::route::get(|| async { crate::Json(7_i64) })
                        .__merge(crate::route::post(|| async { crate::Json(8_i64) })),
                )
                .route::<Quote>(crate::route::get(|| async { crate::Json(9_i64) }))
            })
            .api::<ApiInner>(|api| api)
    };
    let (native, eager) = (app().build_router(true), app().router());
    let get = Request::builder().uri("/api/slow").header("host", "localhost").body(Body::empty()).unwrap();
    assert!(native.clone().oneshot(get).await.unwrap().body().read_fields().is_some());
    for (method, path, host) in [
        ("POST", "/api/slow", "localhost"),
        ("GET", "/api/slow", "elsewhere.test"),
        ("GET", "/api/outer/quote", "localhost"),
        ("GET", "/api/inner/quote", "localhost"),
    ] {
        let request = || Request::builder().method(method).uri(path).header("host", host).body(Body::empty()).unwrap();
        let got = native.clone().oneshot(request()).await.unwrap();
        let expected = eager.clone().oneshot(request()).await.unwrap();
        assert!(got.body().read_fields().is_none(), "{method} {path} {host}");
        assert_eq!(got.status(), expected.status());
        if method == "POST" {
            assert!(got.body().policy().is_some(), "POST can defer policy without a JSON plan");
        }
        if host == "elsewhere.test" {
            assert_eq!(got.status(), StatusCode::MISDIRECTED_REQUEST);
        }
        assert_eq!(
            staged_head(&native, &got, false, true),
            staged_head(&eager, &expected, false, true),
            "{method} {path} {host}"
        );
        assert_eq!(got.into_body().collect().await.unwrap().to_bytes(), expected.into_body().collect().await.unwrap().to_bytes());
    }
}

#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_classifies_an_explicit_head_separately() {
    for (head, planned) in [
        (crate::route::head(|| async { crate::Json(1234_i64) }), true),
        (crate::route::head(|_: Signal| async { crate::Json(1234_i64) }), false),
    ] {
        let router = App::new(Routes::new())
            .dev(false)
            .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|| async { crate::Json(42_i64) }).__merge(head)))
            .build_router(true);
        let req =
            |method| Request::builder().method(method).uri("/api/slow").header("host", "localhost").body(Body::empty()).unwrap();
        assert!(router.clone().oneshot(req("GET")).await.unwrap().body().read_fields().is_some());
        let res = router.oneshot(req("HEAD")).await.unwrap();
        assert_eq!(res.body().read_fields().is_some(), planned);
        assert_eq!(res.headers()[http::header::CONTENT_LENGTH], "4");
        assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
    }
}

#[cfg(feature = "json")]
#[tokio::test]
async fn planned_readers_share_the_match_and_the_ordinary_refusals() {
    #[derive(crate::Route)]
    #[route("/api/show/{name}/{id}.txt")]
    struct Show<'a> {
        name: &'a str,
        id: i32,
        page: u16,
    }
    #[derive(crate::Route)]
    #[route("/api/files/{a}/{b}/{c}/{d}/{*rest}")]
    struct Files<'a> {
        a: u8,
        b: u8,
        c: u8,
        d: u8,
        rest: &'a str,
    }
    async fn show(a: Params<Show<'_>>, b: Params<Show<'_>>) -> String {
        format!("{}:{}:{}", a.name, b.id, b.page)
    }
    async fn head(Params(at): Params<Show<'_>>) -> String {
        at.name
    }
    async fn files(at: Params<Files<'_>>) -> String {
        format!("{}:{}:{}:{}:{}", at.a, at.b, at.c, at.d, at.rest)
    }
    let app = || {
        App::new(Routes::new()).dev(false).api::<ApiRoot>(|api| {
            api.route::<Show>(crate::route::get(show).__merge(crate::route::head(head))).route::<Files>(crate::route::get(files))
        })
    };
    let (native, ordinary) = (app().build_router(true), app().router());
    for (method, uri, status, body) in [
        ("GET", "/api/show/a%2Fb/%2D7.txt?page=%32", 200, "a/b:-7:2"),
        ("HEAD", "/api/show/a%2Fb/%2D7.txt?page=2", 200, ""),
        ("GET", "/api/files/1/2/3/4/a//b%2Fc", 200, "1:2:3:4:a//b/c"),
        ("GET", "/api/files/1/2/3/4/", 404, ""),
        ("GET", "/api/show/a/7.xml?page=2", 404, ""),
        ("GET", "/api/show/a/.txt?page=2", 404, ""),
        ("GET", "/api/show/a/no.txt?page=2", 400, ""),
        ("GET", "/api/show/%FF/7.txt?page=2", 400, ""),
        ("GET", "/api/show/x/7.txt?page=bad", 400, ""),
        ("GET", "/api/show/x/7.txt", 400, ""),
    ] {
        let req = || Request::builder().method(method).uri(uri).header("host", "localhost").body(Body::empty()).unwrap();
        let got = native.clone().oneshot(req()).await.unwrap();
        let expected = ordinary.clone().oneshot(req()).await.unwrap();
        assert_eq!(got.status(), status, "{uri}");
        assert_eq!(got.status(), expected.status());
        assert_eq!(got.body().read_fields().is_some(), status == 200, "{uri}");
        if method == "HEAD" {
            assert_eq!(got.headers()[http::header::CONTENT_LENGTH], "3");
        }
        let bytes = got.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(bytes, expected.into_body().collect().await.unwrap().to_bytes(), "{uri}");
        if status == 200 {
            assert_eq!(bytes, body, "{uri}");
        } else {
            assert!(!bytes.is_empty(), "{uri}");
        }
    }
}

#[cfg(feature = "json")]
#[tokio::test]
async fn an_app_reader_still_sees_the_match_and_can_change_the_query() {
    #[derive(crate::Route)]
    #[route("/api/seen/{id}")]
    struct Seen {
        id: u32,
        page: u32,
    }
    struct Edit;
    impl crate::extract::FromRequestParts<()> for Edit {
        type Rejection = std::convert::Infallible;

        async fn from_request_parts(parts: &mut http::request::Parts, _: &()) -> Result<Self, Self::Rejection> {
            let matched = parts.extensions.get::<crate::middleware::MatchedPath>().unwrap();
            assert_eq!(matched.as_str(), "/api/seen/{id}");
            parts.uri = "/api/seen/99?page=2".parse().unwrap();
            Ok(Edit)
        }
    }
    let router = App::new(Routes::new())
        .dev(false)
        .api::<ApiRoot>(|api| {
            api.route::<Seen>(crate::route::get(|_: Edit, at: Params<Seen>| async move { crate::Json(at.id + at.page) }))
        })
        .build_router(true);
    let req = Request::builder().uri("/api/seen/7?page=1").header("host", "localhost").body(Body::empty()).unwrap();
    let got = router.oneshot(req).await.unwrap();
    assert!(got.body().read_fields().is_none());
    assert_eq!(got.into_body().collect().await.unwrap().to_bytes(), "9");
}

#[cfg(feature = "json")]
pub(super) fn planned_read_app() -> App {
    #[derive(crate::Route)]
    #[route("/api/read/{id}")]
    struct Read {
        id: u32,
    }
    App::new(Routes::new()).dev(false).api::<ApiRoot>(|api| {
        api.deadline(Duration::ZERO).route::<Read>(crate::route::get(|crate::Params(at): crate::Params<Read>| async move {
            match at.id {
                0 => std::future::pending().await,
                1 => panic!("read failed"),
                id => crate::Json(id),
            }
        }))
    })
}

/// A planned read, with an argument or none, and a planned write are given the route the router
/// matched beside their request, not in its extension map, which they give back as it came for
/// the next request read on the thread: kept where the thread keeps no map, and in the place of
/// none it keeps, as it would be with the route in it.
#[cfg(feature = "json")]
#[tokio::test(flavor = "current_thread")]
async fn a_planned_answer_finds_its_route_beside_its_request_and_gives_its_extension_map_back() {
    use crate::h1::head::{give_back_extensions, spare_extensions, KEPT_EXTENSIONS};
    use std::sync::{atomic::AtomicUsize, Arc};
    let kept = || KEPT_EXTENSIONS.with(std::cell::Cell::get);
    let runs = Arc::new(AtomicUsize::new(0));
    let routers = [
        planned_read_app().build_router(true),
        App::new(Routes::new())
            .dev(false)
            .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(|| async { crate::Json(42_i64) })))
            .build_router(true),
        planned_write_app(runs, crate::security::Policy::new().host("localhost")).build_router(true),
    ];
    let requests = || {
        [
            Request::builder().uri("/api/read/7").header("host", "localhost").body(Body::empty()).unwrap(),
            Request::builder().uri(ApiSlow::PATH).header(header::HOST, "localhost").body(Body::empty()).unwrap(),
            Request::builder()
                .method("POST")
                .uri("/api/write/7")
                .header(header::HOST, "localhost")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("20"))
                .unwrap(),
        ]
    };
    for spare in [false, true] {
        for ((router, req), answer) in routers.iter().zip(requests()).zip(["7", "42", "27"]) {
            // The thread keeps a map, or none, as the request's map is taken.
            drop(spare_extensions());
            if spare {
                let mut map = http::Extensions::new();
                map.insert(1_u8);
                give_back_extensions(map);
            }
            let (before, writes) = (kept(), crate::app::PLANNED_WRITE_RUNS.get());
            let got = router.clone().oneshot(req).await.unwrap();
            assert!(
                got.body().read_fields().is_some() || crate::app::PLANNED_WRITE_RUNS.get() - writes == 1,
                "{answer} was planned"
            );
            assert_eq!(got.into_body().collect().await.unwrap().to_bytes(), answer);
            // A map that held the route would be kept in the place of the thread's spare.
            assert_eq!(kept() - before, usize::from(!spare), "{answer}: given back empty, kept only where none is");
        }
    }
}

/// The plans take a request with its `Host` line only: one built in the process without the
/// line, which the host check answers as the app's, is the stages' to answer, with the same
/// answer.
#[cfg(feature = "json")]
#[tokio::test(flavor = "current_thread")]
async fn a_request_without_a_host_line_takes_the_stages() {
    use std::sync::{atomic::AtomicUsize, Arc};
    let read = |host: bool| {
        let read = Request::builder().uri("/api/read/7");
        (if host { read.header(header::HOST, "localhost") } else { read }).body(Body::empty()).unwrap()
    };
    let reads = planned_read_app().build_router(true);
    let mut answers = Vec::new();
    for host in [true, false] {
        let got = reads.clone().oneshot(read(host)).await.unwrap();
        assert_eq!(got.body().read_fields().is_some(), host, "host line: {host}");
        assert_eq!(got.status(), StatusCode::OK, "host line: {host}");
        answers.push(got.into_body().collect().await.unwrap().to_bytes());
    }
    assert_eq!(answers[0], answers[1]);
    let runs = Arc::new(AtomicUsize::new(0));
    let writes = planned_write_app(runs, crate::security::Policy::new().host("localhost")).build_router(true);
    let mut answers = Vec::new();
    for host in [true, false] {
        let write = Request::builder().method("POST").uri("/api/write/7").header(header::CONTENT_TYPE, "application/json");
        let write = if host { write.header(header::HOST, "localhost") } else { write };
        let plans = crate::app::PLANNED_WRITE_RUNS.get();
        let got = writes.clone().oneshot(write.body(Body::from("20")).unwrap()).await.unwrap();
        assert_eq!(crate::app::PLANNED_WRITE_RUNS.get() - plans, usize::from(host), "host line: {host}");
        assert_eq!(got.status(), StatusCode::OK, "host line: {host}");
        answers.push(got.into_body().collect().await.unwrap().to_bytes());
    }
    assert_eq!(answers, ["27", "27"]);
}

/// A per-core worker's copy of the router (`Router::for_worker`) still plans the reads and
/// writes the app's router plans, with the same answers.
#[cfg(feature = "json")]
#[tokio::test(flavor = "current_thread")]
async fn a_worker_s_copy_of_the_router_plans_the_same_reads_and_writes() {
    use std::sync::{atomic::AtomicUsize, Arc};
    let read = || Request::builder().uri("/api/read/7").header("host", "localhost").body(Body::empty()).unwrap();
    let app = planned_read_app().build_router(true);
    let worker = app.for_worker().for_worker();
    let (ours, theirs) = (app.oneshot(read()).await.unwrap(), worker.oneshot(read()).await.unwrap());
    assert_eq!(
        ours.body().read_fields().map(|fields| fields.bytes().to_vec()),
        theirs.body().read_fields().map(|f| f.bytes().to_vec())
    );
    assert!(theirs.body().read_fields().is_some(), "the worker's read was planned");
    assert_eq!(ours.into_body().collect().await.unwrap().to_bytes(), theirs.into_body().collect().await.unwrap().to_bytes());
    let runs = Arc::new(AtomicUsize::new(0));
    let worker = planned_write_app(runs, crate::security::Policy::new().host("localhost")).build_router(true).for_worker();
    let write = Request::builder()
        .method("POST")
        .uri("/api/write/7")
        .header(header::HOST, "localhost")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("20"))
        .unwrap();
    let plans = crate::app::PLANNED_WRITE_RUNS.get();
    let got = worker.oneshot(write).await.unwrap();
    assert_eq!(crate::app::PLANNED_WRITE_RUNS.get() - plans, 1, "the worker's write was planned");
    assert_eq!(got.into_body().collect().await.unwrap().to_bytes(), "27");
}

/// An API whose handler counts its requests in the app state it is given.
#[cfg(feature = "json")]
#[crate::routes(api = HitsRoot, state = std::sync::Arc<std::sync::atomic::AtomicUsize>)]
pub(super) mod hits_api {
    #[route("/hits")]
    pub struct HitsRoot;

    #[route("/hits/count", get = count_hit)]
    pub struct Count;
}

#[cfg(feature = "json")]
async fn count_hit(
    crate::extract::State(hits): crate::extract::State<std::sync::Arc<std::sync::atomic::AtomicUsize>>,
) -> crate::Json<usize> {
    crate::Json(hits.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1)
}

/// The per-core workers' copies of the routes (`Router::for_worker`) share the app's state: a
/// counter in it that each request adds to is one counter for every copy.
#[cfg(feature = "json")]
#[tokio::test(flavor = "current_thread")]
async fn the_workers_copies_of_the_routes_share_the_app_s_state() {
    use std::sync::{atomic::AtomicUsize, Arc};
    let hits = Arc::new(AtomicUsize::new(0));
    let router = App::new(Routes::new()).dev(false).api(|routes| hits_api::api(routes, hits.clone())).build_router(true);
    let copies = [router.for_worker(), router.for_worker()];
    for (at, copy) in copies.iter().enumerate() {
        let req = Request::builder().uri("/hits/count").header("host", "localhost").body(Body::empty()).unwrap();
        let answer = copy.clone().oneshot(req).await.unwrap();
        assert_eq!(answer.into_body().collect().await.unwrap().to_bytes(), (at + 1).to_string(), "copy {at}");
    }
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 2);
}

/// A planned read's failures carry the lines the stages give the same failure, under the default
/// policy and under each opt-out ([`crate::security::Policy::without_default_cache_control`],
/// [`crate::security::Policy::without_security_headers`]).
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_failures_match_the_stages() {
    use crate::security::Policy;
    for policy in [
        None,
        Some(Policy::new().without_default_cache_control()),
        Some(Policy::new().without_security_headers().without_default_cache_control()),
    ] {
        planned_json_failures_match_the_stages_under(policy).await;
    }
}

#[cfg(feature = "json")]
async fn planned_json_failures_match_the_stages_under(policy: Option<crate::security::Policy>) {
    let label = format!("{policy:?}");
    let app = || match policy.clone() {
        Some(policy) => planned_read_app().policy(policy),
        None => planned_read_app(),
    };
    let router = app().build_router(true);
    let public = app().router();
    let success = || Request::builder().uri("/api/read/7").header("host", "localhost").body(Body::empty()).unwrap();
    let native = router.clone().oneshot(success()).await.unwrap();
    assert!(native.body().read_fields().is_some(), "the successful Params route really was planned");
    let eager = public.clone().oneshot(success()).await.unwrap();
    assert!(eager.body().read_fields().is_none());
    assert_eq!(native.status(), eager.status());
    let bytes = native.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&bytes[..], b"7");
    assert_eq!(bytes, eager.into_body().collect().await.unwrap().to_bytes());
    for (path, expected) in [
        ("/api/read/0", StatusCode::SERVICE_UNAVAILABLE),
        ("/api/read/1", StatusCode::INTERNAL_SERVER_ERROR),
        ("/api/read/x", StatusCode::BAD_REQUEST),
    ] {
        let req = || Request::builder().uri(path).header("host", "localhost").body(Body::empty()).unwrap();
        let eager = public.clone().oneshot(req()).await.unwrap();
        let native = router.clone().oneshot(req()).await.unwrap();
        assert_eq!(native.status(), expected, "{label}");
        assert_eq!(eager.status(), expected, "{label}");
        // Corten's own failure, under every policy: never shared.
        assert!(native.extensions().get::<crate::cache::Unshared>().is_some(), "{label}: {path}");
        assert!(native.headers()[header::CACHE_CONTROL].to_str().unwrap().starts_with("private"), "{label}: {path}");
        assert_eq!(
            native.extensions().get::<crate::cache::Unshared>().is_some(),
            eager.extensions().get::<crate::cache::Unshared>().is_some(),
            "{label}: {path}"
        );
        assert!(native.body().read_fields().is_none());
        assert_eq!(native.headers(), eager.headers(), "{label}: {path}");
        assert_eq!(native.into_body().collect().await.unwrap().to_bytes(), eager.into_body().collect().await.unwrap().to_bytes());
    }
}

/// An area or an API with a deadline of its own: its routes get it, and every other page keeps
/// the app's. In nested areas the innermost that sets one decides; one that sets none takes its
/// parent's.
#[tokio::test]
async fn an_area_or_an_api_sets_its_own_deadline() {
    let slow = || {
        crate::Methods::reads(get(|| async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            "done"
        }))
    };
    let router = App::new(Routes::from(Table::new().route("/slow", slow().0)))
        .error_page(test_error_page, ())
        .deadline(Duration::from_millis(50))
        .area::<Admin>(|admin| admin.route::<AdminSlow>(slow()).deadline(Duration::from_secs(10)))
        .area::<AdminQuick>(|quick| quick.route::<AdminQuickSlow>(slow()).deadline(Duration::from_millis(20)))
        .area::<AdminOther>(|other| other.route::<AdminOtherSlow>(slow()))
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(slow()).deadline(None))
        .router();
    let status = |uri| {
        let router = router.clone();
        async move { call_with(router, "GET", uri, None, Some("text/html")).await.0 }
    };
    assert_eq!(status("/slow").await, StatusCode::SERVICE_UNAVAILABLE, "a page keeps the app's deadline");
    assert_eq!(status("/admin/slow").await, StatusCode::OK, "the area's own");
    assert_eq!(status("/admin/other/slow").await, StatusCode::OK, "a nested area without one takes its parent's");
    assert_eq!(status("/admin/quick/slow").await, StatusCode::SERVICE_UNAVAILABLE, "the innermost decides");
    assert_eq!(status("/api/slow").await, StatusCode::OK, "None removes it for the API");
}

paths! {
    AdminApi = "/admin/api",
    AdminApiTake = "/admin/api/take",
    AdminSmall = "/admin/small",
    AdminSmallTake = "/admin/small/take",
    ApiInner = "/api/inner",
    ApiInnerTake = "/api/inner/take",
}

/// An area or an API with a body limit of its own: its routes' readers take it, and every other
/// route keeps the app's. In nested areas the innermost that sets one decides; an area or an API
/// that sets none takes the one around it.
#[tokio::test]
async fn an_area_or_an_api_sets_its_own_body_limit() {
    let take = || crate::Methods::writes(crate::router::post(|body: crate::http::Bytes| async move { body.len().to_string() }));
    let router = App::new(Routes::from(Table::new().route("/take", take().0)))
        .body_limit(1 << 10)
        .area::<Admin>(|admin| admin.route::<AdminSlow>(take()).body_limit(4 << 10))
        .area::<AdminQuick>(|quick| quick.route::<AdminQuickSlow>(take()).body_limit(512))
        .area::<AdminOther>(|other| other.route::<AdminOtherSlow>(take()))
        .api::<AdminApi>(|api| api.route::<AdminApiTake>(take()))
        .api::<AdminSmall>(|api| api.route::<AdminSmallTake>(take()).body_limit(512))
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(take()).body_limit(8 << 10))
        .api::<ApiInner>(|api| api.route::<ApiInnerTake>(take()))
        .router();
    let post = |path: &'static str, len: usize| {
        let router = router.clone();
        async move {
            let req = Request::builder()
                .method("POST")
                .uri(path)
                .header("sec-fetch-site", "same-origin")
                .body(Body::from(vec![b'a'; len]))
                .unwrap();
            router.oneshot(req).await.unwrap().status()
        }
    };
    assert_eq!(post("/take", 1 << 10).await, StatusCode::OK, "the app's limit is the readers'");
    assert_eq!(post("/take", 2 << 10).await, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(post("/admin/slow", 3 << 10).await, StatusCode::OK, "the area's own");
    assert_eq!(post("/admin/slow", 5 << 10).await, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(post("/admin/other/slow", 3 << 10).await, StatusCode::OK, "a nested area without one takes its parent's");
    assert_eq!(post("/admin/quick/slow", 1 << 10).await, StatusCode::PAYLOAD_TOO_LARGE, "the innermost decides");
    assert_eq!(post("/admin/api/take", 3 << 10).await, StatusCode::OK, "an API in an area takes the area's");
    assert_eq!(post("/api/slow", 6 << 10).await, StatusCode::OK, "the API's own");
    assert_eq!(post("/api/slow", 9 << 10).await, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(post("/admin/small/take", 1 << 10).await, StatusCode::PAYLOAD_TOO_LARGE, "an API's own over its area's");
    assert_eq!(post("/api/inner/take", 6 << 10).await, StatusCode::OK, "an inner API takes the outer API's");
    assert_eq!(post("/api/inner/take", 9 << 10).await, StatusCode::PAYLOAD_TOO_LARGE);
    let default = App::new(Routes::from(Table::new().route("/take", take().0))).router();
    let req = |len: usize| {
        Request::builder()
            .method("POST")
            .uri("/take")
            .header("sec-fetch-site", "same-origin")
            .body(Body::from(vec![b'a'; len]))
            .unwrap()
    };
    assert_eq!(default.clone().oneshot(req(2 << 20)).await.unwrap().status(), StatusCode::OK, "2 MiB unless set");
    assert_eq!(default.oneshot(req((2 << 20) + 1)).await.unwrap().status(), StatusCode::PAYLOAD_TOO_LARGE);
    let none = App::new(Routes::from(Table::new().route("/take", take().0))).body_limit(0).router();
    assert_eq!(none.clone().oneshot(req(0)).await.unwrap().status(), StatusCode::OK, "an empty body fits");
    assert_eq!(none.oneshot(req(1)).await.unwrap().status(), StatusCode::PAYLOAD_TOO_LARGE, "0 is 0, not the default");
}

#[cfg(feature = "json")]
paths! {
    Zone = "/zone",
    ZoneApi = "/zone/api",
    ZoneApiPing = "/zone/api/ping",
    ZoneMid = "/zone/api/mid",
    ZoneMidPost = "/zone/api/mid/post",
    ZoneIn = "/zone/api/mid/in",
    ZoneInPing = "/zone/api/mid/in/ping",
    Everything = "/",
    EverythingPing = "/ping",
}

#[cfg(feature = "json")]
#[derive(crate::Route)]
#[route("/{*rest}")]
struct EverythingRest<'a> {
    rest: &'a str,
}

/// Three APIs nested in an area, each taking what it leaves unset from the nearest around it and
/// keeping what it sets; their middleware runs area, outer, middle, inner (#539).
#[cfg(feature = "json")]
#[tokio::test]
async fn nested_apis_take_what_they_leave_unset_from_the_nearest() {
    let steps = || {
        crate::Methods::reads(get(|headers: http::HeaderMap| async move {
            tokio::time::sleep(Duration::from_millis(if headers.contains_key("x-slow") { 200 } else { 0 })).await;
            headers.get("x-steps").map_or(String::new(), |v| v.to_str().unwrap().to_string())
        }))
    };
    let shape = |status: StatusCode, message: &str| ShapedError {
        r#type: "error",
        error: ShapedDetail { code: status.as_u16(), message: message.to_string() },
    };
    let shaped = |code: u16, message: &str| format!(r#"{{"type":"error","error":{{"code":{code},"message":{message:?}}}}}"#);
    let router = App::new(Routes::new())
        .middleware(Step("app", false))
        .api::<ZoneIn>(|inner| inner.route::<ZoneInPing>(steps()).middleware(Step("in", false)))
        .area::<Zone>(|zone| zone.middleware(Step("zone", false)).deadline(Duration::from_millis(50)))
        .api::<ZoneMid>(|mid| {
            mid.route::<ZoneMidPost>(crate::Methods::writes(crate::router::post(|| async { "posted" })))
                .middleware(Step("mid", false))
                .allow_origin("https://mid.example")
        })
        .api::<ZoneApi>(|api| {
            api.route::<ZoneApiPing>(steps()).middleware(Step("api", false)).errors(shape).allow_origin("https://outer.example")
        })
        .router();
    let send = |method: &'static str, path: &'static str, headers: &'static [(&'static str, &'static str)]| {
        let router = router.clone();
        async move {
            let mut req = Request::builder().method(method).uri(path);
            for (name, value) in headers {
                req = req.header(*name, *value);
            }
            let (parts, body) = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
            (parts.status, parts.headers, String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap())
        }
    };
    assert_eq!(send("GET", "/zone/api/mid/in/ping", &[]).await.2, "app zone api mid in", "area, then outermost API first");
    assert_eq!(send("GET", "/zone/api/ping", &[]).await.2, "app zone api");
    let (status, _, body) = send("GET", "/zone/api/mid/in/ping", &[("x-slow", "1")]).await;
    assert_eq!((status.as_u16(), body), (503, shaped(503, "Service Unavailable")), "the area's deadline, the outer API's shape");
    let (status, _, body) = send("GET", "/zone/api/mid/in/nope", &[]).await;
    assert_eq!((status.as_u16(), body), (404, shaped(404, "Not Found")), "an unknown URL under the inner prefix");
    let preflight = |origin: &'static str| -> &'static [(&'static str, &'static str)] {
        match origin {
            "mid" => &[("origin", "https://mid.example"), ("access-control-request-method", "GET")],
            _ => &[("origin", "https://outer.example"), ("access-control-request-method", "GET")],
        }
    };
    // Origins are each API's own: the inner API names none, so neither the middle's nor the outer's
    // partner may call it, and the middle's list is not the outer's.
    for (path, origin) in [("/zone/api/mid/in/ping", "mid"), ("/zone/api/mid/in/ping", "outer"), ("/zone/api/mid/post", "outer")]
    {
        let (_, headers, _) = send("OPTIONS", path, preflight(origin)).await;
        assert!(!headers.contains_key("access-control-allow-origin"), "{path} from {origin}");
    }
    let (status, headers, _) = send("OPTIONS", "/zone/api/mid/post", preflight("mid")).await;
    assert_eq!(
        (status, headers.get("access-control-allow-origin").map(|v| v.to_str().unwrap())),
        (StatusCode::NO_CONTENT, Some("https://mid.example")),
        "an API's own origin"
    );
    let inner_cross: &[(&str, &str)] = &[("origin", "https://mid.example"), ("sec-fetch-site", "cross-site")];
    assert_eq!(
        send("POST", "/zone/api/mid/in/ping", inner_cross).await.0,
        StatusCode::FORBIDDEN,
        "nor its writes under the inner prefix"
    );
    let cross: &[(&str, &str)] = &[("origin", "https://mid.example"), ("sec-fetch-site", "cross-site")];
    assert_eq!(send("POST", "/zone/api/mid/post", cross).await.2, "posted", "a write from its own origin");
    let evil: &[(&str, &str)] = &[("origin", "https://outer.example"), ("sec-fetch-site", "cross-site")];
    let (status, _, body) = send("POST", "/zone/api/mid/post", evil).await;
    assert_eq!(
        (status.as_u16(), body),
        (403, shaped(403, "Cross-site request refused.")),
        "the outer's origin is not the middle's"
    );

    // A "/" API around another: the inner one's routes meet the outer's middleware first.
    let router = App::new(Routes::new())
        .api::<Everything>(|all| all.route::<EverythingPing>(steps()).middleware(Step("all", false)))
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(steps()).middleware(Step("api", false)))
        .router();
    assert_eq!(call_with(router.clone(), "GET", "/api/slow", None, None).await.2, "all api");
    assert_eq!(call_with(router, "GET", "/ping", None, None).await.2, "all");
    // A "/" API's catch-all does not answer under another API's prefix.
    let router = App::new(Routes::new())
        .api::<Everything>(|all| all.route::<EverythingRest>(steps()))
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(steps()))
        .router();
    assert_eq!(call_with(router.clone(), "GET", "/elsewhere", None, None).await.0, StatusCode::OK);
    assert_eq!(call_with(router, "GET", "/api/elsewhere", None, None).await.0, StatusCode::NOT_FOUND);
}

#[cfg(feature = "json")]
paths! {
    Outer = "/outer",
    OuterIn = "/outer/in",
    OuterInSlow = "/outer/in/slow",
    OuterInNone = "/outer/none",
    OuterInNoneSlow = "/outer/none/slow",
    Walled = "/walled",
    WalledApi = "/walled/api",
    WalledApiIn = "/walled/api/in",
    WalledApiInSlow = "/walled/api/in/slow",
}

#[cfg(feature = "json")]
#[derive(crate::Route)]
#[route("/outer/{id}")]
struct OuterAny<'a> {
    id: &'a str,
}

/// What an inner API sets is its own over the outer's (its error shape, its deadline, `None`
/// included), an outer API's deadline over an area's around both, and an outer parameter route
/// never answers a path under the inner prefix (#539).
#[cfg(feature = "json")]
#[tokio::test]
async fn an_inner_apis_settings_are_its_own() {
    let slow = || {
        crate::Methods::reads(get(|| async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            "done"
        }))
    };
    let outer_shape = |status: StatusCode, message: &str| ShapedError {
        r#type: "outer",
        error: ShapedDetail { code: status.as_u16(), message: message.to_string() },
    };
    let inner_shape = |status: StatusCode, message: &str| ShapedError {
        r#type: "inner",
        error: ShapedDetail { code: status.as_u16(), message: message.to_string() },
    };
    let page = Table::new().route("/{*rest}", get(|| async { "page" }));
    let router = App::new(Routes::from(page))
        .deadline(Duration::from_millis(50))
        .api::<Outer>(|outer| outer.route::<OuterAny>(crate::Methods::reads(get(|| async { "outer" }))).errors(outer_shape))
        .api::<OuterIn>(|inner| inner.route::<OuterInSlow>(slow()).errors(inner_shape).deadline(Duration::from_secs(10)))
        .api::<OuterInNone>(|none| none.route::<OuterInNoneSlow>(slow()).deadline(None))
        .area::<Walled>(|walled| walled.deadline(Duration::from_millis(20)))
        .api::<WalledApi>(|api| api.deadline(Duration::from_secs(10)))
        .api::<WalledApiIn>(|inner| inner.route::<WalledApiInSlow>(slow()))
        .router();
    let call = |path: &'static str| {
        let router = router.clone();
        async move {
            let (status, _, body) = call_with(router, "GET", path, None, None).await;
            (status.as_u16(), body)
        }
    };
    assert_eq!(call("/outer/7").await, (200, "outer".to_string()), "the outer parameter route outside the inner prefixes");
    let inner_404 = (404, r#"{"type":"inner","error":{"code":404,"message":"Not Found"}}"#.to_string());
    assert_eq!(call("/outer/in").await, inner_404, "not the outer /outer/{{id}}: the inner API's 404, in its shape");
    assert_eq!(call("/outer/in/other").await, inner_404);
    assert_eq!(call("/elsewhere").await, (200, "page".to_string()), "the app's catch-all page outside the APIs");
    assert_eq!(call("/outer/in/a/b").await, inner_404, "not the app's catch-all page either");
    assert_eq!(call("/outer/in/slow").await, (200, "done".to_string()), "the inner API's longer deadline");
    assert_eq!(call("/outer/none/slow").await, (200, "done".to_string()), "an inner None removes the outer's");
    let (status, body) = call("/outer/none/x").await;
    assert_eq!(
        (status, &body[..]),
        (404, r#"{"type":"outer","error":{"code":404,"message":"Not Found"}}"#),
        "the shape it left unset"
    );
    assert_eq!(call("/walled/api/in/slow").await, (200, "done".to_string()), "the nearest API's deadline over the area's");
}

#[cfg(feature = "json")]
paths! {
    Apis = "/apis",
    ApisPing = "/apis/ping",
    WalledOwn = "/walled/own",
    WalledOwnSlow = "/walled/own/slow",
}

/// `/apis` is beside `/api`, not in it: it takes nothing from it and its routes are its own; and
/// an API in an area that sets a deadline, in no API, takes the area's (#539).
#[cfg(feature = "json")]
#[tokio::test]
async fn an_api_beside_another_takes_nothing_from_it() {
    let slow = || {
        crate::Methods::reads(get(|| async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            "done"
        }))
    };
    let shape = |status: StatusCode, message: &str| ShapedError {
        r#type: "error",
        error: ShapedDetail { code: status.as_u16(), message: message.to_string() },
    };
    let router = App::new(Routes::new())
        .api::<ApiRoot>(|api| api.route::<ApiRest>(crate::Methods::reads(get(|| async { "api" }))).errors(shape))
        .api::<Apis>(|apis| apis.route::<ApisPing>(crate::Methods::reads(get(|| async { "apis" }))))
        .area::<Walled>(|walled| walled.deadline(Duration::from_millis(20)))
        .api::<WalledOwn>(|own| own.route::<WalledOwnSlow>(slow()))
        .router();
    let call = |path: &'static str| {
        let router = router.clone();
        async move {
            let (status, _, body) = call_with(router, "GET", path, None, None).await;
            (status.as_u16(), body)
        }
    };
    assert_eq!(call("/apis/ping").await, (200, "apis".to_string()));
    let (status, body) = call("/apis/nope").await;
    assert_eq!(status, 404);
    assert!(body.contains(r#""title":"Not Found""#), "its own Problem Details, not /api's shape: {body}");
    assert_eq!(call("/api/x").await, (200, "api".to_string()));
    assert_eq!(call("/walled/own/slow").await.0, 503, "the area's deadline");
}

/// Under a nested API, a WebSocket handshake from another site is held to that API's origins,
/// not the outer one's.
#[cfg(feature = "json")]
#[tokio::test]
async fn an_upgrade_under_a_nested_api_takes_its_origins() {
    use crate::upgrade::Upgrade;
    async fn nothing(_: crate::upgrade::Stream, _: crate::Signal) {}
    let router = App::new(Routes::new())
        .api::<ApiRoot>(|api| api.allow_origin("https://outer.example"))
        .api::<ApiItems>(|items| {
            items
                .route::<ApiItem>(crate::Methods::reads(get(|upgrade: Upgrade| async move { upgrade.websocket(nothing) })))
                .allow_origin("https://inner.example")
        })
        .router();
    let status = |origin: &'static str| {
        let router = router.clone();
        async move {
            let req = Request::get("/api/items/7")
                .header("origin", origin)
                .header("sec-fetch-site", "cross-site")
                .header("connection", "upgrade")
                .header("upgrade", "websocket")
                .header("sec-websocket-version", "13")
                .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")
                .body(Body::empty())
                .unwrap();
            router.oneshot(req).await.unwrap().status()
        }
    };
    assert_eq!(status("https://inner.example").await, StatusCode::BAD_REQUEST, "allowed: a oneshot cannot switch");
    assert_eq!(status("https://outer.example").await, StatusCode::FORBIDDEN, "the outer API's origin is not the inner's");
    // An inner API that allows no site: the outer's partner may not switch under it either.
    let router = App::new(Routes::new())
        .api::<ApiRoot>(|api| api.allow_origin("https://outer.example"))
        .api::<ApiItems>(|items| {
            items.route::<ApiItem>(crate::Methods::reads(get(|upgrade: Upgrade| async move { upgrade.websocket(nothing) })))
        })
        .router();
    let req = Request::get("/api/items/7")
        .header("origin", "https://outer.example")
        .header("sec-fetch-site", "cross-site")
        .header("connection", "upgrade")
        .header("upgrade", "websocket")
        .header("sec-websocket-version", "13")
        .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")
        .body(Body::empty())
        .unwrap();
    assert_eq!(router.oneshot(req).await.unwrap().status(), StatusCode::FORBIDDEN);
}

/// Under an API that allows any origin, any site's page may switch as it may write: without cookies.
#[tokio::test]
async fn an_upgrade_under_an_api_that_allows_any_origin_carries_no_cookies() {
    use crate::upgrade::Upgrade;
    async fn nothing(_: crate::upgrade::Stream, _: crate::Signal) {}
    let router = App::new(Routes::new())
        .api::<ApiRoot>(|api| {
            let switch = crate::Methods::reads(get(|upgrade: Upgrade| async move { upgrade.websocket(nothing) }));
            api.allow_any_origin().route::<ApiSlow>(switch)
        })
        .router();
    for (cookie, status) in [(None, StatusCode::BAD_REQUEST), (Some("session=abc"), StatusCode::FORBIDDEN)] {
        let mut req = Request::get("/api/slow")
            .header("origin", "https://far.example")
            .header("sec-fetch-site", "cross-site")
            .header("connection", "upgrade")
            .header("upgrade", "websocket")
            .header("sec-websocket-version", "13")
            .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==");
        if let Some(cookie) = cookie {
            req = req.header("cookie", cookie);
        }
        let got = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap().status();
        // Allowed: a oneshot cannot switch.
        assert_eq!(got, status, "{cookie:?}");
    }
}

/// A route an outer API writes under an inner API's prefix would answer with the inner one's
/// settings: the app does not start.
#[test]
#[should_panic(expected = "move it to that API")]
fn an_outer_apis_route_under_an_inner_prefix_does_not_start() {
    let reads = || crate::Methods::reads(get(|| async { "x" }));
    let _ = App::new(Routes::new()).api::<ApiRoot>(|api| api.route::<ApiItem>(reads())).api::<ApiItems>(|items| items).router();
}

/// Three deep, the message names the innermost API that holds the route.
#[cfg(feature = "json")]
#[test]
#[should_panic(expected = r#"is under App::api("/zone/api/mid/in")"#)]
fn the_route_is_named_with_the_innermost_api_that_holds_it() {
    let reads = || crate::Methods::reads(get(|| async { "x" }));
    let _ = App::new(Routes::new())
        .api::<ZoneApi>(|api| api.route::<ZoneInPing>(reads()))
        .api::<ZoneMid>(|mid| mid)
        .api::<ZoneIn>(|inner| inner)
        .router();
}

#[cfg(feature = "json")]
#[derive(crate::Route)]
#[route("/api/{*rest}")]
struct ApiRest<'a> {
    rest: &'a str,
}

/// An API inside another (a feature's `/api/items` in the app's `/api`, which relays the rest)
/// keeps its own routes, takes the settings it leaves unset from the outer one, and meets the
/// outer one's middleware first; a request under its prefix is its own, whichever route answers
/// it (#539).
#[cfg(feature = "json")]
#[tokio::test]
async fn an_api_nests_in_another() {
    let steps = || {
        crate::Methods::reads(get(|headers: http::HeaderMap| async move {
            tokio::time::sleep(Duration::from_millis(if headers.contains_key("x-slow") { 200 } else { 0 })).await;
            headers.get("x-steps").map_or(String::new(), |v| v.to_str().unwrap().to_string())
        }))
    };
    let shape = |status: StatusCode, message: &str| ShapedError {
        r#type: "error",
        error: ShapedDetail { code: status.as_u16(), message: message.to_string() },
    };
    // Given inner first: the order they are given in does not matter.
    let router = App::new(Routes::new())
        .middleware(Step("app", false))
        .api::<ApiItems>(|items| items.route::<ApiItem>(steps()).middleware(Step("items", true)).middleware(Saw))
        .api::<ApiRoot>(|api| {
            api.route::<ApiRest>(steps())
                .route::<ApiSlow>(steps())
                .middleware(Step("api", false))
                .deadline(Duration::from_millis(50))
                .errors(shape)
                .allow_origin("https://partner.example")
        })
        .router();
    let get_with = |path: &'static str, header: Option<(&'static str, &'static str)>| {
        let router = router.clone();
        async move {
            let mut req = Request::get(path);
            if let Some((name, value)) = header {
                req = req.header(name, value);
            }
            let (parts, body) = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
            (parts.status, parts.headers, String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap())
        }
    };
    assert_eq!(get_with("/api/items/7", None).await.2, "app api items", "the outer API's middleware, then the inner's");
    assert_eq!(get_with("/api/slow", None).await.2, "app api", "the outer API's own routes meet its own alone");
    assert_eq!(get_with("/api/other/thing", None).await.2, "app api", "and its catch-all, outside the inner prefix");
    for path in ["/api/items/7/more", "/api/items"] {
        let (status, _, body) = get_with(path, None).await;
        assert_eq!(
            (status.as_u16(), &body[..]),
            (404, r#"{"type":"error","error":{"code":404,"message":"Not Found"}}"#),
            "{path}: a path under the inner prefix is the inner API's, never the outer catch-all's"
        );
        let (status, _, _) = get_with(path, Some(("x-flood", "1"))).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{path}: and meets the inner API's middleware first");
    }
    assert_eq!(get_with("/api/items/7", Some(("x-flood", "1"))).await.0, StatusCode::TOO_MANY_REQUESTS);
    // Every step runs for it, the app's first, and none is told a route matched it.
    let (_, headers, _) = get_with("/api/items/7/more", None).await;
    assert_eq!(
        (&headers["x-saw-steps"], headers.get("x-saw-route")),
        (&"app api items".parse::<http::HeaderValue>().unwrap(), None)
    );
    let (_, headers, _) = get_with("/api/items/7", None).await;
    assert_eq!(headers.get("x-saw-route").map(|v| v.to_str().unwrap()), Some("/api/items/{id}"), "a route of its own is named");
    // A method the outer catch-all lacks (a 405 of the outer route's, before) is a 404 too, and
    // whatever answers it says no method is allowed: the inner middleware's 429 as well.
    let (status, headers, _) = call_with_header(router.clone(), "POST", "/api/items/7/more", ("x-flood", "1")).await;
    assert_eq!((status, headers.get("allow").map(|v| v.to_str().unwrap())), (StatusCode::TOO_MANY_REQUESTS, Some("")));
    // A preflight there is the inner API's, which allows no other site: the outer's partner is
    // not let in under the inner prefix, nor on the inner API's routes.
    for path in ["/api/items/7/more", "/api/items/7"] {
        let (_, headers, _) = call_with_headers(
            router.clone(),
            "OPTIONS",
            path,
            &[("origin", "https://partner.example"), ("access-control-request-method", "GET")],
        )
        .await;
        assert!(!headers.contains_key("access-control-allow-origin"), "{path}");
    }
    let (_, headers, _) = call_with_headers(
        router.clone(),
        "OPTIONS",
        "/api/other",
        &[("origin", "https://partner.example"), ("access-control-request-method", "GET")],
    )
    .await;
    assert_eq!(
        headers.get("access-control-allow-origin").map(|v| v.to_str().unwrap()),
        Some("https://partner.example"),
        "the outer API's own"
    );
    // And a HEAD: the inner API's 404, with no method allowed.
    for method in ["POST", "HEAD"] {
        let (status, headers, _) = call_with(router.clone(), method, "/api/items/7/more", None, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method}");
        assert_eq!(headers.get("allow").map(|v| v.to_str().unwrap()), Some(""), "{method}: not the outer route's methods");
    }
    let (status, headers, body) = get_with("/api/items/7", Some(("x-slow", "1"))).await;
    assert_eq!(
        (status, &body[..]),
        (StatusCode::SERVICE_UNAVAILABLE, r#"{"type":"error","error":{"code":503,"message":"Service Unavailable"}}"#),
        "the outer API's deadline and error shape"
    );
    assert_eq!(headers["content-type"], "application/json");
    let (status, headers, _) = get_with("/api/items/7", Some(("origin", "https://partner.example"))).await;
    assert_eq!((status, headers.get("access-control-allow-origin")), (StatusCode::OK, None), "no partner of the outer's");
}

/// A top-level API owns its prefix too: a page's catch-all does not answer a path under it (#539).
#[cfg(feature = "json")]
#[tokio::test]
async fn a_page_catch_all_does_not_answer_under_an_api() {
    let everything = Routes::new().__route::<EverythingRest>(crate::Methods::reads(get(|| async { "page" })));
    let router = App::new(everything)
        .api::<ApiItems>(|items| items.route::<ApiItem>(crate::Methods::reads(get(|| async { "item" }))))
        .router();
    assert_eq!(call_with(router.clone(), "GET", "/elsewhere", None, None).await.2, "page");
    let (status, headers, body) = call_with(router.clone(), "GET", "/api/items/7/more", None, None).await;
    assert_eq!(
        (status, &headers["content-type"]),
        (StatusCode::NOT_FOUND, &"application/problem+json".parse::<http::HeaderValue>().unwrap()),
        "{body}"
    );
    assert_eq!(call_with(router, "GET", "/api/items/7", None, None).await.2, "item");
}

/// Served under another router's prefix by one that takes the prefix off the path (as axum's
/// `Router::nest_service` does), an API's routes are still its own, and a path outside them still
/// gets its 404.
#[cfg(feature = "json")]
#[tokio::test]
async fn an_api_answers_under_router_nest() {
    let nest = |prefix: &'static str, app: crate::Router| {
        app.layer(tower::util::MapRequestLayer::new(move |mut req: crate::http::Request| {
            let inner = req.uri().path().strip_prefix(prefix).expect("under the prefix").to_string();
            *req.uri_mut() = inner.parse().unwrap();
            req
        }))
    };
    let call = |router: crate::Router, uri: &'static str| async move {
        let res = router.oneshot(Request::get(uri).body(Body::empty()).unwrap()).await.unwrap();
        let status = res.status();
        (status, String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap())
    };
    let everything = Routes::new().__route::<EverythingRest>(crate::Methods::reads(get(|| async { "page" })));
    let app = App::new(everything)
        .api::<ApiRoot>(|api| api.route::<ApiRest>(crate::Methods::reads(get(|| async { "rest" }))))
        .api::<ApiItems>(|items| items.route::<ApiItem>(crate::Methods::reads(get(|| async { "item" }))))
        .router();
    let router = nest("/outer", app);
    assert_eq!(call(router.clone(), "/outer/api/items/7").await.1, "item");
    assert_eq!(call(router.clone(), "/outer/api/other").await.1, "rest");
    assert_eq!(call(router, "/outer/api/items/7/more").await.0, StatusCode::NOT_FOUND);
    // Nested at a path that is also an API's prefix: the router matches the path without the
    // nest's part, so a catch-all outside the API still does not answer under it.
    let app = App::new(Routes::new())
        .api::<Everything>(|root| root.route::<EverythingRest>(crate::Methods::reads(get(|| async { "root" }))))
        .api::<ApiRoot>(|api| api)
        .router();
    let router = nest("/api", app);
    assert_eq!(call(router.clone(), "/api/elsewhere").await.1, "root");
    assert_eq!(call(router, "/api/api/other").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn api_routes_answer_every_failure_as_json_whatever_the_client_accepts() {
    let router = api_app(|api| api);
    for accept in ACCEPTS {
        let get = |uri: &'static str| call_with(router.clone(), "GET", uri, None, accept);
        let (status, headers, body) = get("/api/nope").await;
        assert_eq!((status, &body[..]), (StatusCode::NOT_FOUND, r#"{"title":"Not Found","status":404}"#), "{accept:?}");
        assert_eq!(headers["content-type"], "application/problem+json");
        assert!(!headers.contains_key("corten-page") && !headers.contains_key("corten-shell"), "no shell: {headers:?}");
        let (_, _, body) = get("/api/missing").await;
        assert_eq!(body, r#"{"title":"Not Found","status":404,"detail":"no item 7"}"#, "a 4xx error's message is for the client");
        let (status, _, body) = get("/api/down").await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, r#"{"title":"Internal Server Error","status":500}"#, "a 5xx message stays in the log");
        let (status, _, body) = get("/api/items/abc").await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            body.starts_with(r#"{"title":"Bad Request","status":400,"detail":"Invalid URL"#),
            "an extractor's rejection: {body}"
        );
        let (status, headers, body) = call_with(router.clone(), "GET", "/api/post", None, accept).await;
        assert_eq!((status, &headers["allow"]), (StatusCode::METHOD_NOT_ALLOWED, &"POST".parse().unwrap()));
        assert_eq!(body, r#"{"title":"Method Not Allowed","status":405}"#);
        // No route has a `DELETE`: the server implements it for no resource.
        let (status, headers, body) = call_with(router.clone(), "DELETE", "/api/post", None, accept).await;
        assert_eq!((status, headers.get("allow")), (StatusCode::NOT_IMPLEMENTED, None));
        assert_eq!(body, r#"{"title":"Not Implemented","status":501}"#);
        let (status, _, body) = get("/api/slow").await;
        assert_eq!((status, &body[..]), (StatusCode::SERVICE_UNAVAILABLE, r#"{"title":"Service Unavailable","status":503}"#));
        let (status, _, body) = get("/api/teapot").await;
        assert_eq!((status, &body[..]), (StatusCode::IM_A_TEAPOT, r#"{"mine":1}"#), "the handler's own JSON passes through");
        let (status, _, body) = get("/api/items/7").await;
        assert_eq!((status, &body[..]), (StatusCode::OK, "item 7"), "a success is the handler's");
    }
    let (_, headers, body) = call_with(router, "GET", "/nope", None, Some("*/*")).await;
    assert!(
        headers["content-type"].to_str().unwrap().starts_with("text/html") && body.contains("Not found"),
        "pages keep the page"
    );
}

#[tokio::test]
async fn api_failure_media_type_uses_the_whole_type_without_case() {
    for (content_type, converted) in [("Text/Plain; charset=utf-8", true), ("text/plainx", false)] {
        let router = App::new(Routes::new())
            .api::<ApiRoot>(|api| {
                api.route::<ApiSlow>(crate::Methods::reads(get(move || async move {
                    Response::builder()
                        .status(StatusCode::BAD_REQUEST)
                        .header("content-type", content_type)
                        .body(Body::from("bad input"))
                        .unwrap()
                })))
            })
            .router();
        let (status, headers, body) = call_with(router, "GET", "/api/slow", None, Some("text/html")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        if converted {
            assert_eq!(headers["content-type"], "application/problem+json");
            assert_eq!(body, r#"{"title":"Bad Request","status":400,"detail":"bad input"}"#);
        } else {
            assert_eq!(headers["content-type"], content_type);
            assert_eq!(body, "bad input");
        }
    }
}

#[tokio::test]
async fn failure_media_type_only_shows_detail_it_can_decode() {
    let utf8 = "café".as_bytes();
    let legacy = b"caf\xe9";
    for (content_type, bytes, detail) in [
        ("Text/Plain; charset=iso-8859-1", legacy.as_slice(), None),
        ("text/plain; charset=iso-8859-1", utf8, None),
        ("text/plain; charset=us-ascii", utf8, None),
        ("text/plain; charset=us-ascii", b"bad input".as_slice(), Some("bad input")),
        ("text/plain", legacy.as_slice(), None),
        ("text/plain", utf8, Some("café")),
        ("text/plain; note=\"x;charset=iso-8859-1\"; CHARSET=\"UTF-8\"", utf8, Some("café")),
        ("text/plain; charset=\"UTF-\\8\"", utf8, Some("café")),
        ("text/plain; charset=utf-8; charset=iso-8859-1", utf8, None),
        ("text/plain; charset=utf-8; charset=utf-8", utf8, None),
        ("text/plain; charset", utf8, None),
        ("text/plain; charset=\"utf-8", utf8, None),
        ("text/plain; note=\"unterminated; charset=iso-8859-1", utf8, None),
        ("text/plain; charset=\" utf-8 \"", utf8, None),
    ] {
        for (status, dev) in [
            (StatusCode::BAD_REQUEST, true),
            (StatusCode::BAD_REQUEST, false),
            (StatusCode::INTERNAL_SERVER_ERROR, true),
            (StatusCode::INTERNAL_SERVER_ERROR, false),
        ] {
            let failure = move || async move {
                Response::builder().status(status).header("content-type", content_type).body(Body::from(bytes)).unwrap()
            };
            let routes = Table::new().route("/failure", get(failure));
            let router = App::new(Routes::from(routes))
                .dev(dev)
                .error_page(test_error_page, ())
                .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::Methods::reads(get(failure))))
                .router();
            let (actual, headers, body) = call_with(router.clone(), "GET", "/api/slow", None, Some("text/html")).await;
            assert_eq!(actual, status);
            assert_eq!(headers["content-type"], "application/problem+json");
            assert_eq!(
                body,
                crate::api::problem(status, detail.filter(|_| status.is_client_error() || dev).unwrap_or(""), ""),
                "API: {content_type} {status} dev={dev}"
            );
            let (actual, headers, body) = call_with(router, "GET", "/failure", None, Some("text/html")).await;
            assert_eq!(actual, status);
            assert_eq!(headers["content-type"], "text/html; charset=utf-8");
            match detail.filter(|_| dev) {
                Some(text) => assert!(body.contains(&format!("<pre>{text}</pre>")), "{content_type}: {body}"),
                None => assert!(!body.contains("<pre>"), "{content_type}: {body}"),
            }
        }
    }
}

async fn failure_with_repeated_content_type(uri: &str) -> (http::HeaderMap, String) {
    let failure = || async {
        Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .header("content-type", "text/plain; charset=utf-8")
            .header("content-type", "text/plain; charset=iso-8859-1")
            .body(Body::from("bad input"))
            .unwrap()
    };
    let routes = Table::new().route("/failure", get(failure));
    let router = App::new(Routes::from(routes))
        .dev(true)
        .error_page(test_error_page, ())
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::Methods::reads(get(failure))))
        .router();
    let (status, headers, body) = call_with(router, "GET", uri, None, Some("text/html")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(headers.get_all("content-type").iter().count(), 1);
    (headers, body)
}

#[tokio::test]
async fn api_failure_media_type_omits_detail_with_repeated_content_type() {
    let (headers, body) = failure_with_repeated_content_type("/api/slow").await;
    assert_eq!(headers["content-type"], "application/problem+json");
    assert_eq!(body, crate::api::problem(StatusCode::BAD_REQUEST, "", ""));
}

#[tokio::test]
async fn page_failure_media_type_omits_detail_with_repeated_content_type() {
    let (headers, body) = failure_with_repeated_content_type("/failure").await;
    assert_eq!(headers["content-type"], "text/html; charset=utf-8");
    assert!(body.contains("<h1>Something went wrong</h1>"));
    assert!(!body.contains("<pre>"), "{body}");
}

#[tokio::test]
async fn head_failure_media_type_advertises_the_replacement_get_length() {
    let failure = || async {
        Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .header("content-type", "Text/Plain")
            .header("content-length", "9")
            .body(Body::from("bad input"))
            .unwrap()
    };
    let routes = Table::new().route("/failure", get(failure));
    let router = App::new(Routes::from(routes))
        .dev(true)
        .error_page(test_error_page, ())
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::Methods::reads(get(failure))))
        .router();
    for (uri, content_type) in [("/api/slow", "application/problem+json"), ("/failure", "text/html; charset=utf-8")] {
        let (status, headers, get) = call_with(router.clone(), "GET", uri, None, Some("text/html")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(headers["content-type"], content_type, "{uri}");
        assert_ne!(get.len(), "bad input".len(), "{uri}");
        let (status, headers, head) = call_with(router.clone(), "HEAD", uri, None, Some("text/html")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(headers["content-type"], content_type, "{uri}");
        assert_eq!(headers["content-length"], get.len().to_string(), "{uri}");
        assert!(head.is_empty(), "{uri}");
    }
}

#[cfg(feature = "compress-rust")]
async fn digest_responses_keep_their_bytes(status: StatusCode, content_type: &'static str) {
    const ORIGINAL: &[u8] = &[b'x'; 2048];
    const DIGEST: &str = "sha-256=:HRgB91PM2fpXlmxG82BYXK+DM3o5Sl8jjU5OfWAFeI0=:";
    for digests in [&[][..], &["content-digest"], &["repr-digest"], &["content-digest", "repr-digest"]] {
        let reply = move || async move {
            let mut builder = Response::builder().status(status).header("content-type", content_type);
            for &name in digests {
                builder = builder.header(name, DIGEST);
            }
            builder.body(Body::from(ORIGINAL)).unwrap()
        };
        let routes = Table::new().route("/reply", get(reply));
        let router = App::new(Routes::from(routes))
            .error_page(test_error_page, ())
            .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::Methods::reads(get(reply))))
            .router();
        for uri in ["/api/slow", "/reply"] {
            let req =
                Request::get(uri).header("accept", "text/html").header("accept-encoding", "gzip").body(Body::empty()).unwrap();
            let res = router.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), status);
            assert_eq!(res.headers()["content-type"], content_type);
            for name in ["content-digest", "repr-digest"] {
                assert_eq!(res.headers().get(name).and_then(|v| v.to_str().ok()), digests.contains(&name).then_some(DIGEST));
            }
            let (parts, body) = res.into_parts();
            let bytes = body.collect().await.unwrap().to_bytes();
            if digests.is_empty() {
                assert_eq!(parts.headers["content-encoding"], "gzip", "{uri}: gzip control");
                let mut decoded = Vec::new();
                std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&bytes[..]), &mut decoded).unwrap();
                assert_eq!(decoded, ORIGINAL);
            } else {
                assert!(!parts.headers.contains_key("content-encoding"), "{uri}: {digests:?}");
                assert_eq!(bytes, ORIGINAL, "{uri}: {digests:?}");
            }
        }
    }
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn passed_through_failure_media_type_keeps_digest_bytes() {
    digest_responses_keep_their_bytes(StatusCode::BAD_REQUEST, "text/plainx").await;
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn successful_response_keeps_digest_bytes() {
    digest_responses_keep_their_bytes(StatusCode::OK, "text/plain").await;
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn event_stream_response_keeps_digest_bytes() {
    digest_responses_keep_their_bytes(StatusCode::OK, "text/event-stream").await;
}

// gzip("bad input").
const GZIP_BAD_INPUT: &[u8] =
    &[31, 139, 8, 0, 0, 0, 0, 0, 0, 10, 75, 74, 76, 81, 200, 204, 43, 40, 45, 1, 0, 163, 181, 130, 238, 9, 0, 0, 0];

#[tokio::test]
async fn encoded_plain_text_failure_media_type_keeps_the_encoded_bytes() {
    let failure = || async {
        Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .header("content-type", "text/plain")
            .header("content-encoding", "gzip")
            .body(Body::from(GZIP_BAD_INPUT))
            .unwrap()
    };
    let routes = Table::new().route("/failure", get(failure));
    let router = App::new(Routes::from(routes))
        .error_page(test_error_page, ())
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::Methods::reads(get(failure))))
        .router();
    for uri in ["/api/slow", "/failure"] {
        let req = Request::get(uri).header("accept", "text/html").header("accept-encoding", "gzip").body(Body::empty()).unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(res.headers()["content-type"], "text/plain", "{uri}");
        assert_eq!(res.headers()["content-encoding"], "gzip", "{uri}");
        assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), GZIP_BAD_INPUT, "{uri}");
    }
}

#[tokio::test]
async fn failure_media_type_respects_transfer_coding_on_http1() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    #[derive(crate::Route)]
    #[route("/api/empty")]
    struct EmptyApiFailure;

    let failure = |body| {
        Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .header("content-type", "text/plain")
            .header("transfer-encoding", "gzip, chunked")
            .header("trailer", "x-status")
            .body(body)
            .unwrap()
    };
    // Concatenated gzip members are valid, and this body is large enough to exercise
    // the app's compression stage rather than passing only because it is too small.
    let encoded = http::Bytes::from(GZIP_BAD_INPUT.repeat(80));
    #[cfg(feature = "compress-rust")]
    assert!(encoded.len() as u64 >= crate::compress::MIN_SIZE);
    let empty = move || async move { failure(Body::empty()) };
    let coded = {
        let encoded = encoded.clone();
        move || {
            let body = Body::from(encoded.clone());
            async move { failure(body) }
        }
    };
    let routes = Table::new().route("/failure", get(coded.clone())).route("/empty", get(empty));
    let app = App::new(Routes::from(routes)).error_page(test_error_page, ()).api::<ApiRoot>(|api| {
        api.route::<ApiSlow>(crate::Methods::reads(get(coded))).route::<EmptyApiFailure>(crate::Methods::reads(get(empty)))
    });
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    for (uri, expected_type, coded) in [
        ("/api/slow", "text/plain", true),
        ("/failure", "text/plain", true),
        ("/api/empty", "application/problem+json", false),
        ("/empty", "text/html", false),
    ] {
        let mut socket = TcpStream::connect(addr).await.unwrap();
        let req = format!(
            "GET {uri} HTTP/1.1\r\nHost: {addr}\r\nAccept: text/html\r\nAccept-Encoding: gzip\r\nTE: gzip, trailers\r\nConnection: close, TE\r\n\r\n"
        );
        socket.write_all(req.as_bytes()).await.unwrap();
        let mut wire = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), socket.read_to_end(&mut wire)).await.unwrap().unwrap();
        let end = wire.windows(4).position(|part| part == b"\r\n\r\n").expect("complete response head");
        let head = String::from_utf8_lossy(&wire[..end]).to_ascii_lowercase();
        assert!(head.starts_with("http/1.1 400 "), "{uri}: {head}");
        assert!(head.contains(&format!("content-type: {expected_type}")), "{uri}: {head}");
        if coded {
            assert!(head.contains("transfer-encoding: gzip, chunked"), "{uri}: {head}");
            assert!(!head.contains("content-encoding:"), "{uri}: {head}");
            assert!(wire[end + 4..].windows(encoded.len()).any(|part| part == encoded.as_ref()), "{uri}");
        } else {
            assert!(!head.contains("transfer-encoding:") && !head.contains("trailer:"), "{uri}: {head}");
        }
    }
    let _ = stop.send(());
    tokio::time::timeout(Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
}

#[tokio::test(start_paused = true)]
async fn streamed_failure_media_type_does_not_wait_for_the_body() {
    let failure = || async {
        let stream = futures_util::stream::pending::<Result<http::Bytes, std::io::Error>>();
        Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .header("content-type", "text/plain")
            .body(Body::from_stream(stream))
            .unwrap()
    };
    let routes = Table::new().route("/failure", get(failure));
    let router = App::new(Routes::from(routes))
        .error_page(test_error_page, ())
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::Methods::reads(get(failure))))
        .router();
    for uri in ["/api/slow", "/failure"] {
        for method in ["GET", "HEAD"] {
            let req = Request::builder().method(method).uri(uri).header("accept", "text/html").body(Body::empty()).unwrap();
            let res = tokio::time::timeout(Duration::from_secs(1), router.clone().oneshot(req))
                .await
                .unwrap_or_else(|_| panic!("{method} {uri} waited for a streaming error body"))
                .unwrap();
            assert_eq!(res.status(), StatusCode::BAD_REQUEST, "{method} {uri}");
            assert_eq!(res.headers()["content-type"], "text/plain", "{method} {uri}");
        }
    }
}

#[tokio::test]
async fn failure_media_type_keeps_representation_headers_only_for_their_representation() {
    const DIGEST: &str = "sha-256=:uDAh9aX76lRsJpfXzJZlX5dhr0EDhy9loCftZhrSx/0=:";
    const MODIFIED: &str = "Tue, 01 Dec 2026 12:00:00 GMT";
    for (status, content_type, replaced) in [
        (StatusCode::BAD_REQUEST, "Text/Plain", true),
        (StatusCode::BAD_REQUEST, "text/plainx", false),
        (StatusCode::RANGE_NOT_SATISFIABLE, "Text/Plain", true),
    ] {
        let failure = move || async move {
            Response::builder()
                .status(status)
                .header("content-type", content_type)
                .header("content-digest", DIGEST)
                .header("content-disposition", "attachment")
                .header("content-language", "fr")
                .header("content-location", "/original")
                .header("content-range", "bytes */42")
                .header("repr-digest", DIGEST)
                .header("etag", "\"original\"")
                .header("last-modified", MODIFIED)
                .header("x-request-id", "original")
                .body(Body::from("bad input"))
                .unwrap()
        };
        let routes = Table::new().route("/failure", get(failure));
        let router = App::new(Routes::from(routes))
            .error_page(test_error_page, ())
            .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::Methods::reads(get(failure))))
            .router();
        for uri in ["/api/slow", "/failure"] {
            let (_, headers, body) = call_with(router.clone(), "GET", uri, None, Some("text/html")).await;
            let expected = (!replaced).then_some(DIGEST);
            for (name, value) in
                [("content-disposition", "attachment"), ("content-language", "fr"), ("content-location", "/original")]
            {
                assert_eq!(headers.get(name).and_then(|v| v.to_str().ok()), (!replaced).then_some(value), "{uri}: {name}");
            }
            assert_eq!(
                headers.get("content-range").and_then(|v| v.to_str().ok()),
                (!replaced || status == StatusCode::RANGE_NOT_SATISFIABLE).then_some("bytes */42"),
                "{uri}"
            );
            assert_eq!(headers.get("content-digest").and_then(|v| v.to_str().ok()), expected, "{uri}");
            assert_eq!(headers.get("repr-digest").and_then(|v| v.to_str().ok()), expected, "{uri}");
            assert_eq!(headers.get("etag").and_then(|v| v.to_str().ok()), (!replaced).then_some("\"original\""), "{uri}");
            assert_eq!(headers.get("last-modified").and_then(|v| v.to_str().ok()), (!replaced).then_some(MODIFIED), "{uri}");
            assert_eq!(headers["x-request-id"], "original", "{uri}");
            assert_eq!(body == "bad input", !replaced, "{uri}");
        }
    }
}

#[cfg(feature = "log")]
#[tokio::test]
async fn api_logs_undecodable_failure_detail_without_sending_the_log_note() {
    let lines = Lines(Default::default());
    let _guard = log_to(&lines);
    let res = Response::builder()
        .status(StatusCode::INTERNAL_SERVER_ERROR)
        .header("content-type", "text/plain")
        .body(Body::from(vec![0xff]))
        .unwrap();
    let res = crate::api::json_failure(res, true, None);
    assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), r#"{"title":"Internal Server Error","status":500}"#);
    assert!(std::str::from_utf8(&lines.0.lock().unwrap()).unwrap().contains("request failed: no usable detail"));
}

#[tokio::test]
async fn a_zero_data_failure_media_type_can_still_have_trailers() {
    use http_body::{Frame, SizeHint};
    use std::pin::Pin;
    use std::task::{Context, Poll};

    struct Trailers(Option<http::HeaderMap>);

    impl http_body::Body for Trailers {
        type Data = http::Bytes;
        type Error = std::convert::Infallible;

        fn poll_frame(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
            Poll::Ready(self.0.take().map(|trailers| Ok(Frame::trailers(trailers))))
        }

        fn is_end_stream(&self) -> bool {
            self.0.is_none()
        }

        fn size_hint(&self) -> SizeHint {
            SizeHint::with_exact(0)
        }
    }

    let failure = || async {
        let mut trailers = http::HeaderMap::new();
        trailers.insert("x-status", http::HeaderValue::from_static("original"));
        Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .header("content-type", "Text/Plain")
            .body(Body::new(Trailers(Some(trailers))))
            .unwrap()
    };
    let routes = Table::new().route("/failure", get(failure));
    let router = App::new(Routes::from(routes))
        .error_page(test_error_page, ())
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::Methods::reads(get(failure))))
        .router();
    for uri in ["/api/slow", "/failure"] {
        let req = Request::get(uri).header("accept", "text/html").body(Body::empty()).unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(res.headers()["content-type"], "Text/Plain", "{uri}");
        let body = res.into_body().collect().await.unwrap();
        assert_eq!(body.trailers().expect("the streamed response has trailers")["x-status"], "original", "{uri}");
        assert!(body.to_bytes().is_empty(), "{uri}");
    }
}

#[tokio::test]
async fn api_routes_have_their_own_csp_and_pages_get_a_nonce_only_when_they_use_one() {
    let router = api_app(|api| api);
    let (_, headers, _) = call_with(router.clone(), "GET", "/api/items/1", None, None).await;
    assert_eq!(headers["content-security-policy"], "default-src 'none'; frame-ancestors 'none'");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    let (_, headers, _) = call_with(router.clone(), "GET", "/", None, None).await;
    assert!(!headers["content-security-policy"].to_str().unwrap().contains("nonce"), "a document needs none");
    let (_, headers, _) = call_with(router.clone(), "GET", "/", Some("nav"), None).await;
    let csp = headers["content-security-policy"].to_str().unwrap();
    assert!(csp.starts_with("default-src 'self'; script-src 'self';") && !csp.contains("nonce"), "{csp}");
    let (_, headers, _) = call_with(router, "GET", runtime_path(), None, None).await;
    assert!(!headers["content-security-policy"].to_str().unwrap().contains("nonce"), "nor does a static file");
}

/// `Api::errors` writes every failure Corten answers under the prefix in the API's own shape.
#[cfg(feature = "json")]
#[tokio::test]
async fn an_api_writes_the_failures_corten_answers_in_its_own_shape() {
    let router = api_app(|api| {
        api.errors(|status, message| ShapedError {
            r#type: "error",
            error: ShapedDetail { code: status.as_u16(), message: message.to_string() },
        })
    });
    let shaped = |code: u16, message: &str| format!(r#"{{"type":"error","error":{{"code":{code},"message":{message:?}}}}}"#);
    for (method, path, status, message) in [
        ("GET", "/api/nope", 404, "Not Found"),
        ("GET", "/api/post", 405, "Method Not Allowed"),
        ("GET", "/api/missing", 404, "no item 7"),
        ("GET", "/api/down", 500, "Internal Server Error"),
        ("GET", "/api/items/x", 400, "Invalid URL: Cannot parse `x` to a `u32`"),
        ("GET", "/api/slow", 503, "Service Unavailable"),
    ] {
        let (got, headers, body) = call_with(router.clone(), method, path, None, None).await;
        assert_eq!((got.as_u16(), &body[..]), (status, &shaped(status, message)[..]), "{method} {path}");
        assert_eq!(headers["content-type"], "application/json");
    }
    let (_, headers, _) = call_with(router.clone(), "GET", "/api/post", None, None).await;
    assert_eq!(headers["allow"], "POST", "what the failure says besides its body stays");
    let cross = Request::post("/api/post").header("origin", "https://evil.example").header("sec-fetch-site", "cross-site");
    let res = router.clone().oneshot(cross.body(Body::empty()).unwrap()).await.unwrap();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body, shaped(403, "Cross-site request refused."));
    let (_, _, body) = call_with(router, "GET", "/api/teapot", None, None).await;
    assert_eq!(body, r#"{"mine":1}"#, "a handler's own JSON failure passes through");
}

/// The state of a stock line, a word in its address.
#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StockState {
    New,
    Used,
}

impl std::fmt::Display for StockState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            StockState::New => "new",
            StockState::Used => "used",
        })
    }
}

/// A type of the app's own, whose words for a value that does not fit repeat it.
#[derive(serde::Deserialize)]
#[serde(try_from = "String")]
pub struct Sku(String);

impl TryFrom<String> for Sku {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        match text.starts_with("SKU-") {
            true => Ok(Sku(text)),
            false => Err(format!("{text} is no SKU, expected SKU-{text}")),
        }
    }
}

impl std::fmt::Display for Sku {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A type of the app's own that says what it expects in serde's way, in words that hold serde's.
pub struct Grade(char);

impl<'de> serde::Deserialize<'de> for Grade {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        match text.as_str() {
            "A" | "B" => Ok(Grade(text.as_bytes()[0].into())),
            _ => Err(serde::de::Error::invalid_value(serde::de::Unexpected::Str(&text), &"a grade, expected A or B")),
        }
    }
}

impl std::fmt::Display for Grade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(crate::Route)]
#[route(query)]
pub struct StockPaging {
    pub page: Option<u32>,
}

/// A set that refuses a value itself, naming no parameter.
pub struct StockChoice(Option<u32>);

#[derive(crate::Route)]
#[route(query)]
pub struct StockChoiceRead {
    pub choice: Option<u32>,
}

impl crate::route::FromQuery for StockChoice {
    type Link<'a> = StockChoiceRead;
    type Read = StockChoiceRead;

    fn link(&self) -> StockChoiceRead {
        StockChoiceRead { choice: self.0 }
    }

    fn from_query(read: StockChoiceRead) -> Result<Self, crate::form::FormError> {
        match read.choice {
            Some(9) => Err(serde::de::Error::custom("no such choice")),
            choice => Ok(StockChoice(choice)),
        }
    }
}

#[crate::routes(api = StockApi)]
mod stock_api {
    use super::*;

    #[route("/stock")]
    pub struct StockApi;

    #[route("/stock/shelves/{shelf}/{name}", get = stock)]
    pub struct Shelf {
        pub shelf: u32,
        pub name: String,
        pub count: u32,
        #[serde(rename = "perPage")]
        pub per_page: Option<u32>,
        pub state: Vec<StockState>,
        pub sku: Option<Sku>,
        pub grade: Option<Grade>,
        #[route(prefix = "dim.")]
        pub dims: std::collections::BTreeMap<String, u32>,
        #[route(query)]
        pub paging: StockPaging,
        #[route(query)]
        pub choice: StockChoice,
    }

    #[route("/stock/files/{number}.xml", get = stock_file)]
    pub struct File {
        pub number: u32,
    }
}

async fn stock(crate::Params(at): crate::Params<stock_api::Shelf>) -> String {
    let words: Vec<_> = at.state.iter().map(ToString::to_string).collect();
    format!("{} {} {} {:?} {:?} {:?}", at.shelf, at.name, at.count, at.per_page, words, at.sku.map(|sku| sku.0))
}

async fn stock_file(crate::Params(at): crate::Params<stock_api::File>) -> String {
    at.number.to_string()
}

#[crate::routes]
mod stock_pages {
    #[route("/shelf/{shelf}", get = stock_page)]
    pub struct ShelfPage {
        pub shelf: u32,
    }
}

async fn stock_page(req: Req, crate::Params(at): crate::Params<stock_pages::ShelfPage>) -> HtmlResult {
    req.test_page("Shelf", html! { <p>{at.shelf}</p> })
}

/// A path or query parameter that does not fit is named in the 400's `fields`, as the address
/// writes it, with what was expected of it and never the value sent: the first one that does not
/// fit, as for a body. The words are Corten's and serde's; what an app's type expects is its own.
#[tokio::test]
async fn a_parameter_that_does_not_fit_is_named_in_the_problem_s_fields() {
    let router = App::new(Routes::new()).api(stock_api::api).router();
    let (status, _, body) =
        call_with(router.clone(), "GET", "/stock/shelves/7/a?count=1&state=new&sku=SKU-1&grade=A&dim.size=9&page=2", None, None)
            .await;
    assert_eq!((status, &body[..]), (StatusCode::OK, r#"7 a 1 None ["new"] Some("SKU-1")"#));
    for (what, uri, fields) in [
        ("a path parameter", "/stock/shelves/hush/a?count=1", r#"{"shelf":"invalid value, expected u32"}"#),
        ("one that is not UTF-8", "/stock/shelves/7/%FF?count=1", r#"{"name":"invalid UTF-8"}"#),
        ("one followed by text", "/stock/files/hush.xml", r#"{"number":"invalid value, expected u32"}"#),
        ("a query parameter", "/stock/shelves/7/a?count=hush", r#"{"count":"invalid value, expected u32"}"#),
        ("a missing one", "/stock/shelves/7/a", r#"{"count":"missing field `count`"}"#),
        (
            "one sent twice",
            "/stock/shelves/7/a?count=1&count=2",
            r#"{"count":"sent 2 times; a field that takes several values is a Vec"}"#,
        ),
        ("a renamed one", "/stock/shelves/7/a?count=1&perPage=hush", r#"{"perPage":"invalid value, expected u32"}"#),
        ("a set's", "/stock/shelves/7/a?count=1&page=hush", r#"{"page":"invalid value, expected u32"}"#),
        ("a prefix's", "/stock/shelves/7/a?count=1&dim.size=hush", r#"{"dim.size":"invalid value, expected u32"}"#),
        ("a word in a list", "/stock/shelves/7/a?count=1&state=hush", r#"{"state":"unknown variant, expected `new` or `used`"}"#),
        // The app's own words repeat the value, so they stay in `detail`.
        ("the app's own type", "/stock/shelves/7/a?count=1&sku=hush", r#"{"sku":"invalid value"}"#),
        ("several, the path's first", "/stock/shelves/hush/a?count=hush&page=hush", r#"{"shelf":"invalid value, expected u32"}"#),
        ("several, the route's order", "/stock/shelves/7/a?page=hush&count=hush", r#"{"count":"invalid value, expected u32"}"#),
        // A value that looks like the end of serde's message.
        (
            "a value with the words in it",
            "/stock/shelves/7/a?count=1,%20expected%20hush",
            r#"{"count":"invalid value, expected u32"}"#,
        ),
        // What the app's type expects may hold them too.
        (
            "words with the words in them",
            "/stock/shelves/7/a?count=1&grade=x,%20expected%20hush",
            r#"{"grade":"invalid value, expected a grade, expected A or B"}"#,
        ),
    ] {
        let (status, headers, body) = call_with(router.clone(), "GET", uri, None, Some("text/html")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{what}: {body}");
        assert_eq!(headers["content-type"], "application/problem+json", "{what}");
        assert!(body.starts_with(r#"{"title":"Bad Request","status":400,"detail":""#), "{what}: {body}");
        assert!(body.ends_with(&format!(r#","fields":{fields}}}"#)), "{what}: {body}");
    }
    // A set that refuses names no parameter, so there is none to give.
    let (status, _, body) = call_with(router, "GET", "/stock/shelves/7/a?count=1&choice=9", None, None).await;
    assert_eq!(
        (status, &body[..]),
        (
            StatusCode::BAD_REQUEST,
            r#"{"title":"Bad Request","status":400,"detail":"Failed to deserialize query string: no such choice"}"#
        )
    );
}

/// Only Corten's own JSON failure has the `fields`: a page route's too, for a request for data.
#[tokio::test]
async fn a_page_s_parameter_is_named_to_a_request_for_data_alone() {
    let router = App::new(stock_pages::router()).error_page(test_error_page, ()).dev(false).router();
    let get = |mode, accept| call_with(router.clone(), "GET", "/shelf/hush", mode, accept);
    let (status, headers, body) = get(None, Some("application/json")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(headers["content-type"], "application/problem+json");
    assert_eq!(
        body,
        r#"{"title":"Bad Request","status":400,"detail":"Invalid URL: Cannot parse `hush` to a `u32`","fields":{"shelf":"invalid value, expected u32"}}"#
    );
    let (status, _, body) = get(None, Some("text/html")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body.contains("<html") && !body.contains("expected u32"), "{body}");
    let (status, _, body) = get(None, None).await;
    assert_eq!((status, &body[..]), (StatusCode::BAD_REQUEST, "Invalid URL: Cannot parse `hush` to a `u32`"));
}

/// Answers in the place of the response it is given.
struct Instead(fn(StatusCode, Body) -> (StatusCode, Body));

impl crate::Middleware for Instead {
    async fn call(&self, req: Request<Body>, next: impl crate::Next) -> crate::response::Response {
        let (mut parts, body) = next.run(req).await.into_parts();
        let (status, body) = self.0(parts.status, body);
        parts.status = status;
        crate::response::Response::from_parts(parts, body)
    }
}

/// The `fields` are the refusal's: an answer a middleware writes over it, by its text or its status,
/// has none, and a refusal a middleware passes on keeps them.
#[tokio::test]
async fn an_answer_written_over_a_refusal_names_no_field_of_it() {
    let parameter = |instead| async move {
        let router = App::new(Routes::new()).api(stock_api::api).middleware(Instead(instead)).router();
        let (_, _, body) = call_with(router, "GET", "/stock/files/hush.xml", None, None).await;
        body
    };
    let kept = parameter(|status, body| (status, body)).await;
    assert!(kept.ends_with(r#","fields":{"number":"invalid value, expected u32"}}"#), "{kept}");
    let gone = r#"{"title":"Not Found","status":404,"detail":"No such page."}"#;
    assert_eq!(parameter(|_, _| (StatusCode::NOT_FOUND, Body::from("No such page."))).await, gone);
    let text = r#"{"title":"Bad Request","status":400,"detail":"No such page."}"#;
    assert_eq!(parameter(|status, _| (status, Body::from("No such page."))).await, text);
    let status = parameter(|_, body| (StatusCode::NOT_FOUND, body)).await;
    assert!(status.starts_with(r#"{"title":"Not Found","status":404,"detail":"Invalid URL: "#), "{status}");
    assert!(!status.contains("fields"), "{status}");
}

#[cfg(feature = "json")]
#[derive(crate::FromJson)]
pub struct StockLine {
    qty: u32,
}

#[cfg(feature = "json")]
#[crate::routes(api = StockInApi)]
mod stock_in_api {
    #[route("/stock-in")]
    pub struct StockInApi;

    #[route("/stock-in/lines", post = stock_in)]
    pub struct Lines;
}

#[cfg(feature = "json")]
async fn stock_in(crate::Json(line): crate::Json<StockLine>) -> String {
    line.qty.to_string()
}

/// So are those of a JSON body.
#[cfg(feature = "json")]
#[tokio::test]
async fn an_answer_written_over_a_refused_body_names_no_field_of_it() {
    let sent = |instead| async move {
        let router = App::new(Routes::new()).api(stock_in_api::api).middleware(Instead(instead)).router();
        let req = Request::post("/stock-in/lines").header("content-type", "application/json");
        let res = router.oneshot(req.body(Body::from(r#"{"qty":"x"}"#)).unwrap()).await.unwrap();
        String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
    };
    let kept = sent(|status, body| (status, body)).await;
    assert!(
        kept.starts_with(r#"{"title":"Unprocessable Entity","status":422,"#) && kept.contains(r#","fields":{"qty":""#),
        "{kept}"
    );
    let gone = r#"{"title":"Not Found","status":404,"detail":"No such order."}"#;
    assert_eq!(sent(|_, _| (StatusCode::NOT_FOUND, Body::from("No such order."))).await, gone);
}
#[tokio::test]
async fn an_allowed_origin_may_call_the_api_from_the_browser_but_not_post_the_pages() {
    let router = api_app(|api| api.allow_origin("https://partner.example/"));
    let cross = |uri: &str, origin: &str| {
        Request::post(uri).header("origin", origin).header("sec-fetch-site", "cross-site").body(Body::empty()).unwrap()
    };
    let res = router.clone().oneshot(cross("/api/post", "https://partner.example")).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["access-control-allow-origin"], "https://partner.example");
    assert!(res.headers().get_all("vary").iter().any(|v| v == "origin"));
    assert!(!res.headers().contains_key("access-control-allow-credentials"), "no cookies cross over");

    let res = router.clone().oneshot(cross("/api/post", "https://evil.example")).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert!(!res.headers().contains_key("access-control-allow-origin"));
    let body = res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body, r#"{"title":"Forbidden","status":403,"detail":"Cross-site request refused."}"#);
    let res = router.clone().oneshot(cross("/", "https://partner.example")).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN, "the pages still refuse the partner's writes");
    let mut with_cookie = cross("/api/post", "https://partner.example");
    with_cookie.headers_mut().insert("cookie", "session=abc".parse().unwrap());
    let res = router.clone().oneshot(with_cookie).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN, "a partner's write never rides on the user's cookies");

    let preflight = |origin: &str| {
        Request::builder()
            .method("OPTIONS")
            .uri("/api/post")
            .header("origin", origin)
            .header("access-control-request-method", "POST")
            .header("access-control-request-headers", "authorization, content-type")
            .body(Body::empty())
            .unwrap()
    };
    let res = router.clone().oneshot(preflight("https://partner.example")).await.unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    assert_eq!(res.headers()["access-control-allow-origin"], "https://partner.example");
    assert_eq!(res.headers()["access-control-allow-methods"], "POST");
    assert_eq!(res.headers()["access-control-allow-headers"], "authorization, content-type");
    let res = router.oneshot(preflight("https://evil.example")).await.unwrap();
    assert!(!res.headers().contains_key("access-control-allow-origin"), "another origin's preflight fails");
    assert_eq!(res.headers()["content-type"], "application/problem+json");
}

/// A script on an allowed site reads where a new record is, when to try again, how to authenticate
/// and a file's name: an answer to it that has one of those headers says a script may read it. One
/// without them, and any answer to another site, says nothing; a header the app exposes stays so.
#[tokio::test]
async fn an_allowed_site_s_script_can_read_the_headers_an_answer_acts_through() {
    async fn answer(headers: http::HeaderMap) -> crate::Result<Response> {
        match headers.get("x-want").map_or("", |v| v.to_str().unwrap()) {
            "made" => Ok((StatusCode::CREATED, [(header::LOCATION, "/api/items/7")], "made").into_response()),
            "slow down" => Err(crate::Refused::too_many(Duration::from_secs(9)))?,
            "sign in" => Err(crate::Refused::unauthorized(crate::Challenge::bearer("items")))?,
            "own" => Ok((
                [
                    (header::LOCATION, "/api/items/7"),
                    (header::ACCESS_CONTROL_EXPOSE_HEADERS, "x-total"),
                    (http::HeaderName::from_static("x-total"), "12"),
                    (header::ETAG, "\"7\""),
                ],
                "own",
            )
                .into_response()),
            _ => Ok("plain".into_response()),
        }
    }
    let router = App::new(Routes::new())
        .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::Methods::reads(get(answer))).allow_origin("https://partner.example"))
        .router();
    for (want, origin, status, exposed) in [
        ("made", "https://partner.example", 201, &["location"][..]),
        ("slow down", "https://partner.example", 429, &["retry-after"]),
        ("sign in", "https://partner.example", 401, &["www-authenticate"]),
        ("own", "https://partner.example", 200, &["x-total", "location"]),
        ("plain", "https://partner.example", 200, &[]),
        ("made", "https://evil.example", 201, &[]),
    ] {
        let req = Request::get("/api/slow").header("origin", origin).header("x-want", want).body(Body::empty()).unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status().as_u16(), status, "{want}");
        let named: Vec<&str> =
            res.headers().get_all("access-control-expose-headers").iter().map(|v| v.to_str().unwrap()).collect();
        assert_eq!(named, exposed, "{want} for {origin}");
    }
}

/// An API that allows any origin, `null` among them, under the rule its named ones have: a write
/// that carries cookies is refused, and no answer lets a script read what cookies fetched. What it
/// answers is the same whoever asked, so no `Vary` names `Origin`.
#[tokio::test]
async fn an_api_that_allows_any_origin_takes_each_one_s_writes_without_cookies() {
    let router = api_app(|api| api.allow_any_origin());
    let varies = |headers: &http::HeaderMap| {
        headers
            .get_all("vary")
            .iter()
            .any(|v| v.to_str().unwrap().split(',').any(|name| name.trim().eq_ignore_ascii_case("origin")))
    };
    for origin in ["https://partner.example", "http://localhost:3000", "capacitor://localhost", "null"] {
        for site in [Some("cross-site"), None] {
            let write = |uri: &str| {
                let mut req = Request::post(uri).header("origin", origin);
                if let Some(site) = site {
                    req = req.header("sec-fetch-site", site);
                }
                req.body(Body::empty()).unwrap()
            };
            let at = format!("{origin}, {site:?}");
            let res = router.clone().oneshot(write("/api/post")).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK, "{at}");
            assert_eq!(res.headers()["access-control-allow-origin"], "*", "{at}");
            assert!(!res.headers().contains_key("access-control-allow-credentials"), "{at}");
            assert!(!varies(res.headers()), "{at}: {:?}", res.headers());
            let mut with_cookie = write("/api/post");
            with_cookie.headers_mut().insert("cookie", "session=abc".parse().unwrap());
            let res = router.clone().oneshot(with_cookie).await.unwrap();
            assert_eq!(res.status(), StatusCode::FORBIDDEN, "{at}: with the visitor's cookies");
            assert!(!res.headers().contains_key("access-control-allow-origin"), "{at}: {:?}", res.headers());
            let res = router.clone().oneshot(write("/")).await.unwrap();
            assert_eq!(res.status(), StatusCode::FORBIDDEN, "{at}: the pages still refuse it");
        }
    }
    // The app's own page keeps its cookies, and a read says the same to a client that names no
    // origin, its failure too.
    let own = Request::post("/api/post").header("sec-fetch-site", "same-origin").header("cookie", "session=abc");
    assert_eq!(router.clone().oneshot(own.body(Body::empty()).unwrap()).await.unwrap().status(), StatusCode::OK);
    for (path, status) in [("/api/items/7", 200), ("/api/missing", 404)] {
        let mut answers = Vec::new();
        for origin in [None, Some("https://partner.example")] {
            let mut req = Request::get(path);
            if let Some(origin) = origin {
                req = req.header("origin", origin).header("sec-fetch-site", "cross-site");
            }
            let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(res.status().as_u16(), status, "{path}");
            assert_eq!(res.headers()["access-control-allow-origin"], "*", "{path}");
            assert!(!varies(res.headers()), "{path}: {:?}", res.headers());
            answers.push(res.headers().clone());
        }
        assert_eq!(answers[0], answers[1], "{path}: the same lines whoever asked");
    }
}

/// The preflight of an API that allows any origin names the method and headers asked for, since `*`
/// leaves `Authorization` out, varies on those two alone, and is the same whichever site asked.
#[tokio::test]
async fn an_api_that_allows_any_origin_answers_every_preflight() {
    let router = api_app(|api| api.allow_any_origin());
    for origin in ["https://partner.example", "null"] {
        let preflight = Request::builder()
            .method("OPTIONS")
            .uri("/api/post")
            .header("origin", origin)
            .header("access-control-request-method", "POST")
            .header("access-control-request-headers", "authorization, content-type");
        let res = router.clone().oneshot(preflight.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::NO_CONTENT, "{origin}");
        let headers = res.headers();
        assert_eq!(headers["access-control-allow-origin"], "*");
        assert_eq!(headers["access-control-allow-methods"], "POST");
        assert_eq!(headers["access-control-allow-headers"], "authorization, content-type");
        assert!(!headers.contains_key("access-control-allow-credentials"), "{headers:?}");
        let vary: Vec<_> = headers.get_all("vary").iter().collect();
        assert_eq!(vary, ["access-control-request-method, access-control-request-headers"]);
    }
    // An `OPTIONS` that asks for no method is no preflight: the route's own answer.
    let plain = Request::builder().method("OPTIONS").uri("/api/post").header("origin", "https://partner.example");
    let res = router.oneshot(plain.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::METHOD_NOT_ALLOWED);
}

/// The setting is one API's: named origins beside it add nothing, whichever is said first; an API
/// nested in it, or around it, allows only what it says itself; and a script reads the headers an
/// answer acts through, as on a named site.
#[tokio::test]
async fn any_origin_is_allowed_to_the_api_that_says_so_alone() {
    let post = |uri: &str| {
        let req = Request::post(uri).header("origin", "https://far.example").header("sec-fetch-site", "cross-site");
        req.body(Body::empty()).unwrap()
    };
    for router in [
        api_app(|api| api.allow_origin("https://near.example").allow_any_origin()),
        api_app(|api| api.allow_any_origin().allow_origin("https://near.example")),
    ] {
        let res = router.oneshot(post("/api/post")).await.unwrap();
        assert_eq!((res.status(), &res.headers()["access-control-allow-origin"]), (StatusCode::OK, &"*".parse().unwrap()));
    }
    let writes = || crate::Methods::writes(crate::router::post(|| async { (StatusCode::CREATED, [(header::LOCATION, "/x")]) }));
    for (outer_any, inner_any) in [(true, false), (false, true)] {
        let any = |api: bool| if api { StatusCode::CREATED } else { StatusCode::FORBIDDEN };
        let router = App::new(Routes::new())
            .api::<ApiRoot>(|api| if outer_any { api.allow_any_origin() } else { api }.route::<ApiPost>(writes()))
            .api::<ApiItems>(|api| if inner_any { api.allow_any_origin() } else { api }.route::<ApiItem>(writes()))
            .router();
        for (path, allowed) in [("/api/post", outer_any), ("/api/items/7", inner_any)] {
            let res = router.clone().oneshot(post(path)).await.unwrap();
            assert_eq!(res.status(), any(allowed), "{path}, outer {outer_any}, inner {inner_any}");
            let exposed = res.headers().get("access-control-expose-headers").map(|v| v.to_str().unwrap());
            assert_eq!(exposed, allowed.then_some("location"), "{path}");
        }
    }
}

/// A route of such an API that says `without(allowed_origins)` starts, answers no preflight and
/// takes no other site's write.
#[tokio::test]
async fn a_route_without_allowed_origins_is_the_app_s_own_in_an_api_that_allows_any() {
    let router = App::new(Routes::new())
        .api::<ApiRoot>(|api| {
            let writes = crate::Methods::writes(crate::router::post(|| async { "posted" }));
            api.allow_any_origin().route::<ApiPost>(writes.__without(8))
        })
        .router();
    let far = Request::post("/api/post").header("origin", "https://far.example").header("sec-fetch-site", "cross-site");
    let res = router.clone().oneshot(far.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    let res = router.oneshot(Request::post("/api/post").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(!res.headers().contains_key("access-control-allow-origin"), "{:?}", res.headers());
}

/// `Api::allow_origin` keeps an origin as a browser writes it in `Origin`, so one written with
/// its default port still lets that site's writes and preflights through.
#[tokio::test]
async fn an_allowed_origin_written_with_its_default_port_matches_the_browsers_origin() {
    let router = api_app(|api| api.allow_origin("https://partner.example:443"));
    let res = router
        .clone()
        .oneshot(
            Request::post("/api/post")
                .header("origin", "https://partner.example")
                .header("sec-fetch-site", "cross-site")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["access-control-allow-origin"], "https://partner.example");
    let preflight = Request::builder()
        .method("OPTIONS")
        .uri("/api/post")
        .header("origin", "https://partner.example")
        .header("access-control-request-method", "POST")
        .body(Body::empty())
        .unwrap();
    let res = router.oneshot(preflight).await.unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    assert_eq!(res.headers()["access-control-allow-origin"], "https://partner.example");
}

/// An app's webview sends its own scheme in `Origin` (Capacitor on iOS: `capacitor://localhost`);
/// allowed, its token-authenticated writes and preflights go through like a site's, and another
/// app's scheme does not.
#[tokio::test]
async fn an_allowed_origin_may_be_an_apps_webview() {
    let router = api_app(|api| api.allow_origin("capacitor://localhost"));
    let write = |origin: &str, site: Option<&str>| {
        let mut req = Request::post("/api/post").header("origin", origin);
        if let Some(site) = site {
            req = req.header("sec-fetch-site", site);
        }
        req.body(Body::empty()).unwrap()
    };
    for site in [Some("cross-site"), None] {
        let res = router.clone().oneshot(write("capacitor://localhost", site)).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "{site:?}");
        assert_eq!(res.headers()["access-control-allow-origin"], "capacitor://localhost");
    }
    let res = router.clone().oneshot(write("tauri://localhost", Some("cross-site"))).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert!(!res.headers().contains_key("access-control-allow-origin"));

    let preflight = |origin: &str| {
        Request::builder()
            .method("OPTIONS")
            .uri("/api/post")
            .header("origin", origin)
            .header("access-control-request-method", "POST")
            .header("access-control-request-headers", "authorization")
            .body(Body::empty())
            .unwrap()
    };
    let res = router.clone().oneshot(preflight("capacitor://localhost")).await.unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    assert_eq!(res.headers()["access-control-allow-origin"], "capacitor://localhost");
    assert_eq!(res.headers()["access-control-allow-methods"], "POST");
    let res = router.oneshot(preflight("tauri://localhost")).await.unwrap();
    assert!(!res.headers().contains_key("access-control-allow-origin"), "another app's preflight fails");
}

#[tokio::test]
async fn an_api_at_the_root_makes_the_whole_app_json() {
    let router =
        App::new(Routes::new()).api::<Root>(|api| api.route::<Items>(crate::Methods::reads(get(|| async { "items" })))).router();
    let (status, headers, body) = call_with(router.clone(), "GET", "/nope", None, Some("text/html")).await;
    assert_eq!((status, headers["content-type"].to_str().unwrap()), (StatusCode::NOT_FOUND, "application/problem+json"));
    assert_eq!(body, r#"{"title":"Not Found","status":404}"#);
    let (status, _, body) = call_with(router, "GET", "/health/ready", None, None).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, "ok"), "Corten's own routes keep their behavior");
}

/// A request under an API is answered the same whatever mode its `corten` and `Accept` headers
/// name: the stages do not look the two up there (`RequestPage::read`), and the handler's `Req`
/// still reads them.
#[tokio::test]
async fn an_api_answers_the_same_whatever_mode_the_request_names() {
    let router = App::new(Routes::new())
        .api::<Root>(|api| api.route::<Items>(crate::Methods::reads(get(|req: Req| async move { format!("{:?}", req.mode) }))))
        .router();
    let said = |headers: &http::HeaderMap| {
        ["content-type", "cache-control", "vary"].map(|name| headers.get(name).map(|value| value.to_str().unwrap().to_owned()))
    };
    let asked = [
        (None, None, "Document"),
        (Some("nav"), Some("application/json"), "Navigation"),
        (Some("action"), Some("text/html"), "Action"),
        (Some("page"), None, "Document"),
        (None, Some("application/json"), "Data"),
        (None, Some("text/html,application/xhtml+xml,*/*;q=0.8"), "Document"),
    ];
    let mut answers = Vec::new();
    for (mode, accept, read) in asked {
        let (status, headers, body) = call_with(router.clone(), "GET", "/items", mode, accept).await;
        assert_eq!((status, &body[..]), (StatusCode::OK, read), "the handler's Req reads the two headers: {mode:?} {accept:?}");
        let (missing, missing_headers, problem) = call_with(router.clone(), "GET", "/nope", mode, accept).await;
        assert_eq!(
            (missing, &problem[..]),
            (StatusCode::NOT_FOUND, r#"{"title":"Not Found","status":404}"#),
            "{mode:?} {accept:?}"
        );
        let vary = missing_headers
            .get_all("vary")
            .iter()
            .flat_map(|line| line.to_str().unwrap().split(','))
            .map(str::trim)
            .collect::<Vec<_>>();
        assert!(
            !vary.iter().any(|name| name.eq_ignore_ascii_case("corten") || name.eq_ignore_ascii_case("accept")),
            "{mode:?} {accept:?}: {vary:?}"
        );
        answers.push((said(&headers), said(&missing_headers)));
    }
    assert_eq!(answers[0].1[0].as_deref(), Some("application/problem+json"));
    assert!(answers.iter().all(|answer| *answer == answers[0]), "one set of headers whatever the request names: {answers:?}");
}

/// An API's routes in a module of their own, sharing the module's state; its prefix route names
/// no handler.
#[crate::routes(api = ModRoot, state = u32)]
pub(super) mod api_module {
    #[route("/v1")]
    pub struct ModRoot;

    #[route("/v1/items/{id}", get = module_item)]
    pub struct ModItem {
        pub id: u32,
    }
}

async fn module_item(
    crate::extract::State(base): crate::extract::State<u32>,
    item: crate::Params<api_module::ModItem>,
) -> String {
    format!("item {}", base + item.id)
}

#[tokio::test]
async fn an_api_module_serves_its_routes_and_answers_its_failures_as_json() {
    let router = App::new(Routes::new()).api(|routes| api_module::api(routes, 100)).router();
    let (status, _, body) = call_with(router.clone(), "GET", "/v1/items/7", None, None).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, "item 107"), "the handler gets the module's state");
    for (uri, status) in
        [("/v1/items/seven", StatusCode::BAD_REQUEST), ("/v1", StatusCode::NOT_FOUND), ("/v1/nope", StatusCode::NOT_FOUND)]
    {
        let (got, headers, body) = call_with(router.clone(), "GET", uri, None, Some("text/html")).await;
        assert_eq!((got, headers["content-type"].to_str().unwrap()), (status, "application/problem+json"), "{uri}");
        assert!(body.starts_with('{') && body.contains(&format!(r#""status":{}"#, status.as_u16())), "{uri}: {body}");
    }
    assert_eq!(api_module::ModItem { id: 7 }.to_string(), "/v1/items/7", "the structs still build links");
}

#[cfg(feature = "json")]
#[tokio::test]
async fn validation_errors_are_the_json_error_with_fields() {
    let router = App::new(Routes::new())
        .api::<ApiRoot>(|api| {
            api.route::<ApiSignUp>(crate::Methods::writes(crate::router::post(|| async {
                let mut errors = Errors::new();
                errors.add(SignUp::FIELDS.email, "Enter an email address.");
                Err::<&str, _>(errors)
            })))
        })
        .router();
    let (status, _, body) = call_with(router, "POST", "/api/sign-up", None, None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body,
        r#"{"title":"Unprocessable Entity","status":422,"detail":"email: Enter an email address.","fields":{"email":"Enter an email address."}}"#
    );
}

/// A JSON route that checks its input and loads a record, each with `?`.
#[cfg(feature = "json")]
#[crate::routes(api = CheckedRoot)]
pub(super) mod checked_api {
    #[route("/checked")]
    pub struct CheckedRoot;

    #[route("/checked/{n}", post = checked)]
    pub struct Checked {
        pub n: u32,
    }
}

#[cfg(feature = "json")]
async fn checked(checked: crate::Params<checked_api::Checked>) -> crate::JsonResult<u32> {
    let n = checked.n;
    let mut errors = Errors::new();
    if n == 0 {
        errors.add(SignUp::FIELDS.email, "Enter a number above zero.");
    }
    let n = errors.into_result(n)?;
    // A load that fails, next to the check.
    let n = n.checked_mul(1000).ok_or_else(|| Error::new("too large to load"))?;
    Ok(crate::Json(n))
}

paths! { ApiAdmin = "/api/admin" }

#[test]
#[should_panic(expected = "the area \"/api/admin\" is under App::api(\"/api\")")]
fn an_area_under_an_api_prefix_fails_at_startup() {
    let _ = App::new(Routes::new()).api::<ApiRoot>(|api| api).area::<ApiAdmin>(|admin| admin).router();
}

/// A JSON write whose handler counts each run before anything else: the side effect a refused
/// write must never reach. `0` then waits past the deadline and `1` panics.
#[cfg(feature = "json")]
pub(super) fn planned_write_app(runs: std::sync::Arc<std::sync::atomic::AtomicUsize>, policy: crate::security::Policy) -> App {
    #[derive(crate::Route)]
    #[route("/api/write/{id}")]
    struct Write {
        id: u32,
    }
    App::new(Routes::new()).dev(false).policy(policy).api::<ApiRoot>(|api| {
        api.deadline(Duration::from_millis(300)).body_limit(16).route::<Write>(crate::route::post(
            move |crate::Params(at): crate::Params<Write>, crate::Json(n): crate::Json<i64>| async move {
                runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                match at.id {
                    0 => std::future::pending().await,
                    1 => panic!("write failed"),
                    2 => crate::Json(serde_json::Value::String("x".repeat(4096))),
                    id => crate::Json(serde_json::Value::from(i64::from(id) + n)),
                }
            },
        ))
    })
}

/// Text writes beside [`planned_write_app`]'s JSON one: `/api/text/{id}` reads the body as a
/// `String` and `/api/bytes/{id}` as `Bytes`, each answering text and counting each run before
/// anything else. `0` then waits past the deadline and `1` panics. Built without the `json`
/// feature too: neither reader needs it.
pub(super) fn planned_text_write_app(
    runs: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    policy: crate::security::Policy,
) -> App {
    #[derive(crate::Route)]
    #[route("/api/text/{id}")]
    struct Text {
        id: u32,
    }
    #[derive(crate::Route)]
    #[route("/api/bytes/{id}")]
    struct Raw {
        id: u32,
    }
    let more = runs.clone();
    App::new(Routes::new()).dev(false).policy(policy).api::<ApiRoot>(|api| {
        api.deadline(Duration::from_millis(300))
            .body_limit(16)
            .route::<Text>(crate::route::post(move |crate::Params(at): crate::Params<Text>, body: String| async move {
                runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                match at.id {
                    0 => std::future::pending().await,
                    1 => panic!("write failed"),
                    2 => "x".repeat(4096),
                    id => format!("{id}:{body}"),
                }
            }))
            .route::<Raw>(crate::route::post(move |crate::Params(at): crate::Params<Raw>, body: crate::http::Bytes| async move {
                more.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                match at.id {
                    0 => std::future::pending().await,
                    1 => panic!("write failed"),
                    2 => "x".repeat(4096),
                    id => format!("{id}:{}", body.len()),
                }
            }))
    })
}

/// A text write is planned as a JSON one is: a handler that reads `Params` and then the body as
/// `String` or `Bytes`, answering text, takes the write plan, in the app's router and a per-core
/// worker's copy, with the stages' answer.
#[tokio::test(flavor = "current_thread")]
async fn planned_text_write_takes_string_and_bytes_readers() {
    use std::sync::{atomic::AtomicUsize, Arc};
    let write = |path: &str| {
        Request::builder().method("POST").uri(path).header(header::HOST, "localhost").body(Body::from("20")).unwrap()
    };
    let app = || planned_text_write_app(Arc::new(AtomicUsize::new(0)), crate::security::Policy::new().host("localhost"));
    for (path, answer) in [("/api/text/7", "7:20"), ("/api/bytes/7", "7:2")] {
        for router in [app().build_router(true), app().build_router(true).for_worker()] {
            let plans = crate::app::PLANNED_WRITE_RUNS.get();
            let got = router.oneshot(write(path)).await.unwrap();
            assert_eq!(crate::app::PLANNED_WRITE_RUNS.get() - plans, 1, "{path}: the write was planned");
            assert!(got.body().read_fields().is_some(), "{path}: the plan's fields");
            assert_eq!(got.into_body().collect().await.unwrap().to_bytes(), answer);
        }
        let plans = crate::app::PLANNED_WRITE_RUNS.get();
        let staged = app().router().oneshot(write(path)).await.unwrap();
        assert_eq!(crate::app::PLANNED_WRITE_RUNS.get() - plans, 0, "{path}: App::router takes the stages");
        assert_eq!(staged.into_body().collect().await.unwrap().to_bytes(), answer);
    }
}

/// The write plan's cross shapes: `/api/json-text/{id}` reads a `Json<i64>` and answers text,
/// `/api/string-json/{id}` and `/api/bytes-json/{id}` read the body as `String` and `Bytes` and
/// answer `Json<String>`, each counting its runs.
#[cfg(feature = "json")]
pub(super) fn planned_cross_write_app(runs: std::sync::Arc<std::sync::atomic::AtomicUsize>) -> App {
    use std::sync::atomic::Ordering::SeqCst;
    #[derive(crate::Route)]
    #[route("/api/json-text/{id}")]
    struct JsonText {
        id: u32,
    }
    #[derive(crate::Route)]
    #[route("/api/string-json/{id}")]
    struct StringJson {
        id: u32,
    }
    #[derive(crate::Route)]
    #[route("/api/bytes-json/{id}")]
    struct BytesJson {
        id: u32,
    }
    let (second, third) = (runs.clone(), runs.clone());
    App::new(Routes::new()).dev(false).policy(crate::security::Policy::new().host("localhost")).api::<ApiRoot>(|api| {
        api.route::<JsonText>(crate::route::post(
            move |crate::Params(at): crate::Params<JsonText>, crate::Json(n): crate::Json<i64>| async move {
                runs.fetch_add(1, SeqCst);
                format!("sum {}", i64::from(at.id) + n)
            },
        ))
        .route::<StringJson>(crate::route::post(move |crate::Params(at): crate::Params<StringJson>, body: String| async move {
            second.fetch_add(1, SeqCst);
            crate::Json(format!("{}:{body}", at.id))
        }))
        .route::<BytesJson>(crate::route::post(
            move |crate::Params(at): crate::Params<BytesJson>, body: crate::http::Bytes| async move {
                third.fetch_add(1, SeqCst);
                crate::Json(format!("{}:{}", at.id, body.len()))
            },
        ))
    })
}

/// Each of Corten's whole-body readers takes the write plan with each buffered answer: a `Json<T>`
/// reader answering text, and a `String` or `Bytes` reader answering `Json<T>` (the other two shapes
/// have tests of their own), each with the plan for its answer's type, the stages' answer, and only
/// on the native router. `planned_cross_write_wire_matches_the_layered_service` compares them on
/// the wire.
#[cfg(feature = "json")]
#[tokio::test(flavor = "current_thread")]
async fn planned_write_takes_each_whole_body_reader_with_each_answer() {
    let app = || planned_cross_write_app(Default::default());
    let write = |path: &str| {
        Request::builder()
            .method("POST")
            .uri(path)
            .header(header::HOST, "localhost")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT_ENCODING, "gzip, deflate")
            .body(Body::from("20"))
            .unwrap()
    };
    for (path, answer, kind) in [
        ("/api/json-text/7", "sum 27", "text/plain; charset=utf-8"),
        ("/api/string-json/7", "\"7:20\"", "application/json"),
        ("/api/bytes-json/7", "\"7:2\"", "application/json"),
    ] {
        for router in [app().build_router(true), app().build_router(true).for_worker()] {
            let plans = crate::app::PLANNED_WRITE_RUNS.get();
            let got = router.oneshot(write(path)).await.unwrap();
            assert_eq!(crate::app::PLANNED_WRITE_RUNS.get() - plans, 1, "{path}: the write was planned");
            // The plan writes the answer's type from its compiled fields: the text plan's or the JSON one's.
            let fields = got.body().read_fields().expect("the plan's fields").bytes().to_ascii_lowercase();
            let typed = format!("content-type: {kind}\r\n");
            assert!(fields.windows(typed.len()).any(|line| line == typed.as_bytes()), "{path}: {fields:?}");
            assert_eq!(got.into_body().collect().await.unwrap().to_bytes(), answer, "{path}");
        }
        let plans = crate::app::PLANNED_WRITE_RUNS.get();
        let staged = app().router().oneshot(write(path)).await.unwrap();
        assert_eq!(crate::app::PLANNED_WRITE_RUNS.get() - plans, 0, "{path}: App::router takes the stages");
        assert_eq!(staged.headers()[header::CONTENT_TYPE], kind, "{path}");
        assert_eq!(staged.into_body().collect().await.unwrap().to_bytes(), answer, "{path}");
    }
}

/// The write plan admits a write only past the stages' host and same-origin checks. A write either
/// refuses never reaches the handler, on any target form or policy, and gets the stages' answer:
/// from the stages for a refused host, and from the plan, with the stages' bytes, for a refused
/// origin. An admitted one runs the handler once, as the stages do.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_write_never_runs_its_handler_for_a_refused_write() {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::sync::Arc;
    let policy = |hsts: bool| {
        let policy =
            crate::security::Policy::new().host("localhost").host("shop.example").allow_origin("https://partner.example");
        if hsts {
            policy.hsts()
        } else {
            policy
        }
    };
    let local = "/api/write/7";
    let absolute = "http://localhost/api/write/7";
    // Target, Host, fields, whether each policy admits it (without and with `hsts`).
    type Case<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)], [bool; 2]);
    let cases: &[Case] = &[
        (local, "localhost", &[], [true; 2]),
        (absolute, "localhost", &[], [true; 2]),
        (local, "localhost", &[("origin", "http://localhost")], [true; 2]),
        (absolute, "localhost", &[("origin", "http://localhost")], [true; 2]),
        (local, "localhost", &[("origin", "http://localhost"), ("sec-fetch-site", "same-origin")], [true; 2]),
        (local, "localhost", &[("sec-fetch-site", "none")], [true; 2]),
        (local, "localhost", &[("origin", "https://partner.example")], [true; 2]),
        (local, "localhost", &[("origin", "https://partner.example"), ("sec-fetch-site", "cross-site")], [true; 2]),
        // A plain-http page on the app's own name writes only when the app is not HTTPS only.
        ("/api/write/7", "shop.example", &[("origin", "http://shop.example")], [true, false]),
        ("/api/write/7", "shop.example", &[("origin", "https://shop.example")], [true; 2]),
        (local, "localhost", &[("origin", "https://elsewhere.test")], [false; 2]),
        (absolute, "localhost", &[("origin", "https://elsewhere.test")], [false; 2]),
        (local, "localhost", &[("origin", "null")], [false; 2]),
        (local, "localhost", &[("origin", "http://localhost:8080")], [false; 2]),
        (local, "localhost", &[("origin", "capacitor://localhost")], [false; 2]),
        (local, "localhost", &[("sec-fetch-site", "cross-site")], [false; 2]),
        (local, "localhost", &[("sec-fetch-site", "same-site"), ("origin", "http://localhost")], [false; 2]),
        (local, "localhost", &[("origin", "https://elsewhere.test"), ("cookie", "session=1")], [false; 2]),
        (local, "localhost", &[("origin", "https://elsewhere.test"), ("authorization", "Bearer t")], [false; 2]),
        (local, "localhost", &[("sec-fetch-site", "cross-site"), ("cookie", "session=1")], [false; 2]),
        (
            local,
            "localhost",
            &[("sec-fetch-site", "same-site"), ("origin", "http://localhost"), ("cookie", "session=1")],
            [false; 2],
        ),
        (local, "localhost", &[("origin", "null"), ("cookie", "session=1"), ("authorization", "Bearer t")], [false; 2]),
        (absolute, "localhost", &[("origin", "https://elsewhere.test"), ("cookie", "session=1")], [false; 2]),
        // Credentials change no check: a write that passes both carries them to the handler's plan.
        (local, "localhost", &[("cookie", "session=1")], [true; 2]),
        (local, "localhost", &[("authorization", "Bearer t")], [true; 2]),
        (
            local,
            "localhost",
            &[("origin", "http://localhost"), ("sec-fetch-site", "same-origin"), ("cookie", "session=1")],
            [true; 2],
        ),
        // An origin the app's policy allows writes with cookies on both paths, as before.
        (local, "localhost", &[("origin", "https://partner.example"), ("cookie", "session=1")], [true; 2]),
        (local, "elsewhere.test", &[("cookie", "session=1")], [false; 2]),
        // The target's authority is the one both checks read, not the Host line.
        ("http://elsewhere.test/api/write/7", "localhost", &[], [false; 2]),
        ("http://localhost/api/write/7", "elsewhere.test", &[("origin", "http://elsewhere.test")], [false; 2]),
        (local, "elsewhere.test", &[], [false; 2]),
    ];
    for hsts in [false, true] {
        let (planned, staged) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let native = planned_write_app(planned.clone(), policy(hsts)).build_router(true);
        let public = planned_write_app(staged.clone(), policy(hsts)).router();
        for (target, host, fields, admitted) in cases {
            let admitted = admitted[usize::from(hsts)];
            let label = format!("hsts {hsts}: {target} for {host} with {fields:?}");
            let request = || {
                let mut req = Request::builder()
                    .method("POST")
                    .uri(*target)
                    .header(header::HOST, *host)
                    .header(header::CONTENT_TYPE, "application/json");
                for (name, value) in *fields {
                    req = req.header(*name, *value);
                }
                req.body(Body::from("20")).unwrap()
            };
            let before = (planned.load(SeqCst), staged.load(SeqCst));
            let (plans, refusals) = (crate::app::PLANNED_WRITE_RUNS.get(), crate::app::PLANNED_REFUSALS.get());
            let got = native.clone().oneshot(request()).await.unwrap();
            let plans = crate::app::PLANNED_WRITE_RUNS.get() - plans;
            let refusals = crate::app::PLANNED_REFUSALS.get() - refusals;
            let expected = public.clone().oneshot(request()).await.unwrap();
            let ran = (planned.load(SeqCst) - before.0, staged.load(SeqCst) - before.1);
            assert_eq!(got.status(), expected.status(), "{label}");
            assert_eq!(got.body().read_fields().is_some(), admitted, "{label}");
            assert_eq!(plans, usize::from(admitted), "{label}: a refused write reached the plan's handler");
            // A host the app does not answer to is the stages' refusal; an origin the same-origin
            // check refuses, past that, is the plan's, with the stages' bytes (below).
            // The host check reads an absolute target's authority, and the Host line otherwise.
            let host_refused = if target.starts_with("http") { target.contains("elsewhere") } else { *host == "elsewhere.test" };
            assert_eq!(refusals, usize::from(!admitted && !host_refused), "{label}: planned refusals");
            if admitted {
                assert_eq!(got.status(), StatusCode::OK, "{label}");
                assert_eq!(ran, (1, 1), "{label}");
            } else {
                assert!(got.status().is_client_error(), "{label}: {}", got.status());
                assert_eq!(ran, (0, 0), "{label}: the handler ran for a refused write");
                assert_eq!(got.headers(), expected.headers(), "{label}");
            }
            if fields.iter().any(|(name, value)| *name == "origin" && value.contains("elsewhere")) && host == &"localhost" {
                assert_eq!(got.status(), StatusCode::FORBIDDEN, "{label}");
            }
            let (got, expected) =
                (got.into_body().collect().await.unwrap().to_bytes(), expected.into_body().collect().await.unwrap().to_bytes());
            assert_eq!(got, expected, "{label}");
            if admitted {
                assert_eq!(&got[..], b"27", "{label}");
            }
        }
    }
}

/// A bound write the plan admits is written with the plan's compiled fields; one it declines
/// takes the ordinary stages, which still defer the scope's fixed API policy on the native
/// router where their gate allows (docs/design.md#choice-fixed-stages), with the public
/// router's head and body.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_write_or_its_stages_write_the_scope_s_policy() {
    use std::sync::{atomic::AtomicUsize, Arc};
    let policy = || crate::security::Policy::new().host("localhost");
    let native = planned_write_app(Arc::new(AtomicUsize::new(0)), policy()).build_router(true);
    let public = planned_write_app(Arc::new(AtomicUsize::new(0)), policy()).router();
    // Fields, whether the write plan admits it, and whether the stages it declines to defer the
    // scope's fixed API policy (docs/design.md#choice-fixed-stages): a write the plan declines is
    // the stages' and keeps their deferral; a coding offer is admitted and negotiated once.
    type Case<'a> = (&'a [(&'a str, &'a str)], bool, bool);
    let cases: &[Case] = &[
        (&[], true, false),
        (&[("cookie", "session=1")], true, false),
        (&[("authorization", "Bearer t")], true, false),
        (&[("x-api-key", "probe")], false, true),
        (&[("cookie", "session=1"), ("x-api-key", "probe")], false, true),
        (&[("accept-encoding", "gzip")], true, false),
    ];
    for (fields, planned, deferred) in cases {
        let label = format!("{fields:?}");
        let request = || {
            let mut req = Request::builder()
                .method("POST")
                .uri("/api/write/7")
                .header(header::HOST, "localhost")
                .header(header::CONTENT_TYPE, "application/json");
            for (name, value) in *fields {
                req = req.header(*name, *value);
            }
            req.body(Body::from("20")).unwrap()
        };
        let got = native.clone().oneshot(request()).await.unwrap();
        let expected = public.clone().oneshot(request()).await.unwrap();
        assert_eq!(got.status(), StatusCode::OK, "{label}");
        assert_eq!(got.body().read_fields().is_some(), *planned, "{label}");
        assert!(expected.body().policy().is_none() && expected.body().read_fields().is_none(), "{label}");
        if !planned {
            assert_eq!(got.body().policy().is_some(), *deferred, "{label}");
            assert_eq!(staged_head(&native, &got, false, true), staged_head(&public, &expected, false, true), "{label}");
        }
        let (got, expected) =
            (got.into_body().collect().await.unwrap().to_bytes(), expected.into_body().collect().await.unwrap().to_bytes());
        assert_eq!(got, expected, "{label}");
    }
}

/// A planned write's failures (its deadline, a panic, a body it cannot read, one past its limit,
/// a refused origin) carry the lines the stages give the same failure, under the default policy
/// and under each opt-out ([`crate::security::Policy::without_default_cache_control`],
/// [`crate::security::Policy::without_security_headers`]).
#[cfg(feature = "json")]
#[tokio::test(flavor = "current_thread")]
async fn planned_json_write_failures_match_the_stages() {
    use crate::security::Policy;
    use std::sync::{atomic::AtomicUsize, Arc};
    let host = || Policy::new().host("localhost");
    for policy in
        [host(), host().without_default_cache_control(), host().without_security_headers().without_default_cache_control()]
    {
        let label = format!("{policy:?}");
        let native = planned_write_app(Arc::new(AtomicUsize::new(0)), policy.clone()).build_router(true);
        let public = planned_write_app(Arc::new(AtomicUsize::new(0)), policy).router();
        for (path, body, origin, expected) in [
            ("/api/write/0", "1", None, StatusCode::SERVICE_UNAVAILABLE),
            ("/api/write/1", "1", None, StatusCode::INTERNAL_SERVER_ERROR),
            ("/api/write/7", "x", None, StatusCode::BAD_REQUEST),
            ("/api/write/7", "11111111111111111111", None, StatusCode::PAYLOAD_TOO_LARGE),
            ("/api/write/7", "1", Some("https://elsewhere.example"), StatusCode::FORBIDDEN),
        ] {
            let req = || {
                let mut req = Request::builder()
                    .method("POST")
                    .uri(path)
                    .header(header::HOST, "localhost")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::ACCEPT_ENCODING, "gzip");
                if let Some(origin) = origin {
                    req = req.header(header::ORIGIN, origin);
                }
                req.body(Body::from(body)).unwrap()
            };
            let said = format!("{label}: {path} {body}");
            let eager = public.clone().oneshot(req()).await.unwrap();
            let refusals = crate::app::PLANNED_REFUSALS.get();
            let plans = crate::app::PLANNED_WRITE_RUNS.get();
            let native = native.clone().oneshot(req()).await.unwrap();
            let planned = crate::app::PLANNED_WRITE_RUNS.get() - plans + crate::app::PLANNED_REFUSALS.get() - refusals;
            assert_eq!(planned, 1, "{said}: the plan answered");
            assert_eq!(eager.status(), expected, "{said}");
            assert_eq!(native.status(), expected, "{said}");
            assert_eq!(native.headers(), eager.headers(), "{said}");
            assert!(native.headers()[header::CACHE_CONTROL].to_str().unwrap().starts_with("private"), "{said}");
        }
    }
}
/// The plan admits a write's credentials, so a cross-site write that carries them (a page on
/// another site posting with the visitor's session cookie, or a token) is the CSRF case the
/// same-origin check exists for: it is refused with the stages' 403 before any of the app's code,
/// and its handler never runs, with or without HTTPS only.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_write_refuses_a_cross_site_credentialed_write_before_its_handler() {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::sync::Arc;
    let credentials: &[&[(&str, &str)]] = &[
        &[("cookie", "session=1")],
        &[("authorization", "Bearer t")],
        &[("cookie", "session=1"), ("authorization", "Bearer t")],
        &[("cookie", "corten-zone=America/Chicago; session=1"), ("cookie", "b=2")],
    ];
    let sites: &[&[(&str, &str)]] = &[
        &[("origin", "https://elsewhere.test")],
        &[("origin", "https://elsewhere.test"), ("sec-fetch-site", "cross-site"), ("sec-fetch-mode", "cors")],
        &[("sec-fetch-site", "cross-site")],
        &[("sec-fetch-site", "same-site"), ("origin", "https://shop.localhost")],
        &[("origin", "null")],
    ];
    for hsts in [false, true] {
        let policy = crate::security::Policy::new().host("localhost");
        let policy = if hsts { policy.hsts() } else { policy };
        let runs = Arc::new(AtomicUsize::new(0));
        let native = planned_write_app(runs.clone(), policy).build_router(true);
        for credential in credentials {
            for site in sites {
                let label = format!("hsts {hsts}: {credential:?} from {site:?}");
                let mut req = Request::builder()
                    .method("POST")
                    .uri("/api/write/7")
                    .header(header::HOST, "localhost")
                    .header(header::CONTENT_TYPE, "application/json");
                for (name, value) in credential.iter().chain(site.iter()) {
                    req = req.header(*name, *value);
                }
                let (plans, refusals) = (crate::app::PLANNED_WRITE_RUNS.get(), crate::app::PLANNED_REFUSALS.get());
                let res = native.clone().oneshot(req.body(Body::from("20")).unwrap()).await.unwrap();
                assert_eq!(res.status(), StatusCode::FORBIDDEN, "{label}");
                assert_eq!(crate::app::PLANNED_REFUSALS.get() - refusals, 1, "{label}: the plan's refusal");
                assert_eq!(crate::app::PLANNED_WRITE_RUNS.get() - plans, 0, "{label}: the plan's handler");
                assert!(!res.headers().contains_key(header::SET_COOKIE), "{label}");
                let body = res.into_body().collect().await.unwrap().to_bytes();
                assert!(std::str::from_utf8(&body).unwrap().contains("Cross-site request refused."), "{label}");
            }
        }
        assert_eq!(runs.load(SeqCst), 0, "hsts {hsts}: the handler ran for a cross-site write");
    }
}

/// Only a `POST` whose last reader is one of Corten's own whole-body readers (`Json<T>`, `String`,
/// `Bytes`) and whose others read the URL alone takes the write plan (each with each answer:
/// `planned_write_takes_each_whole_body_reader_with_each_answer`), and only in a scope the read plan could serve, in an app that counts no
/// writes against kept answers.
#[cfg(feature = "json")]
#[tokio::test]
async fn planned_json_write_declines_other_readers_and_scopes() {
    #[derive(crate::Route)]
    #[route("/api/write/{id}")]
    struct Write {
        id: u32,
    }
    // A route that may keep its answer makes the app count writes against kept answers.
    async fn kept_answer() -> Public<&'static str> {
        Public::new(Duration::from_secs(60), "text")
    }
    let kept = || Table::new().route("/kept", crate::route::get(kept_answer).0);
    assert!(kept().keeps(), "the control keeps answers");
    let post = || {
        crate::route::post(|crate::Params(at): crate::Params<Write>, crate::Json(n): crate::Json<i64>| async move {
            crate::Json(i64::from(at.id) + n)
        })
    };
    let base = || App::new(Routes::new()).dev(false);
    let planned = base().api::<ApiRoot>(|api| api.route::<Write>(post())).build_router(true);
    let request = || {
        Request::builder()
            .method("POST")
            .uri("/api/write/7")
            .header(header::HOST, "localhost")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("20"))
            .unwrap()
    };
    assert!(planned.oneshot(request()).await.unwrap().body().read_fields().is_some(), "the positive control");
    let routers = [
        base()
            .api::<ApiRoot>(|api| {
                api.route::<Write>(crate::route::post(
                    |_: Signal, crate::Json(n): crate::Json<i64>| async move { crate::Json(n) },
                ))
            })
            .build_router(true),
        base()
            .api::<ApiRoot>(|api| {
                api.route::<Write>(crate::route::post(|_: crate::http::HeaderMap, crate::Json(n): crate::Json<i64>| async move {
                    crate::Json(n)
                }))
            })
            .build_router(true),
        base()
            .api::<ApiRoot>(|api| {
                api.route::<Write>(crate::route::post(|r: Result<crate::Json<i64>, crate::extract::BodyRejection>| async move {
                    crate::Json(r.map_or(0, |crate::Json(n)| n))
                }))
            })
            .build_router(true),
        base()
            .api::<ApiRoot>(|api| api.route::<Write>(crate::route::post(|_: crate::http::Body| async { crate::Json(27_i64) })))
            .build_router(true),
        base()
            .api::<ApiRoot>(|api| {
                api.route::<Write>(crate::route::post(|r: Result<String, crate::extract::BodyRejection>| async move {
                    r.unwrap_or_default()
                }))
            })
            .build_router(true),
        base()
            .api::<ApiRoot>(|api| {
                api.route::<Write>(crate::route::post(|crate::Json(n): crate::Json<i64>| async move {
                    Ok::<_, crate::Error>(crate::Json(n))
                }))
            })
            .build_router(true),
        base().api::<ApiRoot>(|api| api.route::<Write>(post()).middleware(Step("api", false))).build_router(true),
        base().api::<ApiRoot>(|api| api.allow_origin("https://partner.example").route::<Write>(post())).build_router(true),
        base().dev(true).api::<ApiRoot>(|api| api.route::<Write>(post())).build_router(true),
        base().access_log(true).api::<ApiRoot>(|api| api.route::<Write>(post())).build_router(true),
        // Only the stages count a write.
        App::new(Routes::from(kept())).dev(false).api::<ApiRoot>(|api| api.route::<Write>(post())).build_router(true),
        base().api::<ApiRoot>(|api| api.route::<Write>(post())).router(),
    ];
    for (at, router) in routers.into_iter().enumerate() {
        let res = router.oneshot(request()).await.unwrap();
        assert!(res.status().is_success(), "router {at}: {}", res.status());
        assert!(res.body().read_fields().is_none(), "router {at} took the write plan");
    }
}

/// A JSON body whose value is read through more than 128 types is a 400, and a parameter read
/// through more than 32 is one too, the same from a plan as from the stages. A type that ends is
/// checked before one that holds itself, so a missing bound fails there.
#[cfg(feature = "json")]
#[tokio::test(flavor = "current_thread")]
async fn a_planned_read_or_write_past_a_nesting_bound_is_refused_as_its_stages_refuse_it() {
    use crate::FromJson;
    use serde::Deserialize;

    /// Read by Corten's reader, two types to an array.
    #[derive(FromJson)]
    struct Derived(#[allow(dead_code)] Option<Vec<Derived>>);
    /// Read by serde_json.
    #[derive(Deserialize)]
    struct Hand(#[allow(dead_code)] Option<Vec<Hand>>);
    impl FromJson for Hand {}
    #[derive(Deserialize)]
    struct Linked(#[allow(dead_code)] Option<Box<Linked>>);
    impl FromJson for Linked {}

    #[derive(crate::Route)]
    #[route("/api/derived/{id}")]
    struct DerivedAt {
        id: u32,
    }
    #[derive(crate::Route)]
    #[route("/api/hand/{id}")]
    struct HandAt {
        id: u32,
    }
    #[derive(crate::Route)]
    #[route("/api/linked/{id}")]
    struct LinkedAt {
        id: u32,
    }
    #[derive(crate::Route)]
    #[route("/api/read/{id}/{named}.txt")]
    struct Reads {
        id: In32<u32>,
        named: In32<u32>,
        at: Option<In31<u32>>,
        past: Option<In32<u32>>,
        #[route(prefix = "p.")]
        prefixed: std::collections::BTreeMap<String, In<In32<u32>>>,
    }
    #[derive(crate::Route)]
    #[route("/api/deep/{id}/{named}")]
    struct Deep {
        id: In32<u32>,
        named: In<In32<u32>>,
    }

    let app = || {
        App::new(Routes::new()).dev(false).policy(crate::security::Policy::new().host("localhost")).api::<ApiRoot>(|api| {
            api.route::<DerivedAt>(crate::route::post(|_: Params<DerivedAt>, _: crate::Json<Derived>| async { "read" }))
                .route::<HandAt>(crate::route::post(|_: Params<HandAt>, _: crate::Json<Hand>| async { "read" }))
                .route::<LinkedAt>(crate::route::post(|_: Params<LinkedAt>, _: crate::Json<Linked>| async { "read" }))
                .route::<Reads>(crate::route::get(|at: Params<Reads>| async move { format!("{} {}", at.id, at.named) }))
                .route::<Deep>(crate::route::get(|_: Params<Deep>| async { "read" }))
        })
    };
    let (native, ordinary) = (app().build_router(true), app().router());
    let arrays = |n: usize| "[".repeat(n) + &"]".repeat(n);
    let body = "a value nests at most 128 types deep";
    let parameter = "a value nests at most 32 types deep";
    for (method, uri, sent, refused) in [
        ("POST", "/api/derived/1", arrays(64), None),
        ("POST", "/api/derived/1", arrays(65), Some(body)),
        ("POST", "/api/hand/1", arrays(64), None),
        ("POST", "/api/hand/1", arrays(65), Some(body)),
        ("POST", "/api/linked/1", "null".to_owned(), None),
        ("POST", "/api/linked/1", "1".to_owned(), Some(body)),
        ("GET", "/api/read/1/2.txt?at=3", String::new(), None),
        ("GET", "/api/read/1/2.txt?past=3", String::new(), Some(parameter)),
        ("GET", "/api/read/1/2.txt?p.a=3", String::new(), Some(parameter)),
        ("GET", "/api/deep/1/2", String::new(), Some(parameter)),
    ] {
        let req = || {
            let req = Request::builder().method(method).uri(uri).header(header::HOST, "localhost");
            let req = if method == "POST" { req.header(header::CONTENT_TYPE, "application/json") } else { req };
            req.body(Body::from(sent.clone())).unwrap()
        };
        let expected = ordinary.clone().oneshot(req()).await.unwrap();
        let ran = || crate::app::PLANNED_WRITE_RUNS.get() + crate::app::PLANNED_REFUSALS.get();
        let before = ran();
        let got = native.clone().oneshot(req()).await.unwrap();
        let said = format!("{method} {uri} {}", &sent[..sent.len().min(8)]);
        if method == "POST" {
            assert_eq!(ran() - before, 1, "{said}: the plan answered");
        }
        let status = if refused.is_some() { StatusCode::BAD_REQUEST } else { StatusCode::OK };
        assert_eq!((expected.status(), got.status()), (status, status), "{said}");
        let bytes = got.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(bytes, expected.into_body().collect().await.unwrap().to_bytes(), "{said}");
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(text.contains(refused.unwrap_or_default()), "{said}: {text}");
        // A parameter's refusal is under its name in `fields` too, in words that repeat no value.
        for (at, name) in [("?past", "past"), ("?p.a", "p.a"), ("/deep/", "named")] {
            if uri.contains(at) {
                assert!(text.contains(&format!(r#""fields":{{"{name}":"{parameter}"}}"#)), "{said}: {text}");
            }
        }
    }
}
