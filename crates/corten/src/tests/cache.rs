use super::api::api_module;
use super::security::{big_policy_page, inline_default_page, inline_page, relayed_page};
use super::url::serves_url;
use super::*;

#[test]
fn a_tuple_with_an_erased_refusal_needs_the_submit_key_watch() {
    use crate::response::{IntoResponse, IntoResponseParts, Response, ResponseParts};

    struct Part;
    impl IntoResponseParts for Part {
        type Error = Response;

        fn into_response_parts(self, parts: ResponseParts) -> Result<ResponseParts, Self::Error> {
            Ok(parts)
        }
    }

    assert!(<Response as IntoResponse>::may_share().0);
    assert!(<(Part, ()) as IntoResponse>::may_share().0);
    assert!(<(Option<Part>, ()) as IntoResponse>::may_share().0);
    type Headers = [(&'static str, &'static str); 1];
    assert!(<(Headers, ()) as IntoResponse>::may_share().0);
    assert!(!<Headers as IntoResponse>::may_share().0);
    assert!(!<(http::HeaderMap, ()) as IntoResponse>::may_share().0);
}

/// Pages marked for shared caches, one that sets a cookie, one that must never be stored, and one
/// that says nothing.
fn cached_routes() -> Table {
    let minute = std::time::Duration::from_secs(60);
    let home = || html! { <p>"home"</p> };
    Table::new()
        .route("/", get(move |req: Req| async move { Public::new(minute, req.test_page_for("Home", home())) }))
        .route(
            "/cookie",
            get(move |req: Req| async move {
                Ok::<_, Error>((Cache::public(minute), [(header::SET_COOKIE, "seen=1")], req.test_page("Home", home())?))
            }),
        )
        .route(
            "/catalog",
            get(move |req: Req| async move {
                Public::new(minute, req.test_page_for("Catalog", home())).shared(std::time::Duration::from_secs(86_400))
            }),
        )
        .route(
            "/archive",
            get(move |req: Req| async move {
                Public::new(minute, req.test_page_for("Archive", home())).stale_if_error(std::time::Duration::from_secs(86_400))
            }),
        )
        .route("/statement", get(move |req: Req| async move { NoStore(req.test_page("Statement", home())) }))
        // A one-time code that has expired, and a statement that is someone else's.
        .route(
            "/code",
            get(|| async { NoStore(Err::<StatusCode, Error>(Error::status(StatusCode::BAD_REQUEST))) })
                .post(|| async { NoStore(Err::<StatusCode, Error>(Error::status(StatusCode::BAD_REQUEST))) }),
        )
        // Two lines, as HTTP allows; the second says no-store.
        .route(
            "/lines",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "max-age=60"), (header::CACHE_CONTROL, "no-store")];
                (StatusCode::BAD_REQUEST, appended(lines), "")
            }),
        )
        .route("/statement/other", get(|| async { NoStore(Err::<StatusCode, Error>(Error::not_found())) }))
        // A no-store line with a byte that is not text.
        .route(
            "/odd",
            get(|| async {
                let line = HeaderValue::from_bytes(b"no-store, x=\"\xE9\"").unwrap();
                (StatusCode::BAD_REQUEST, [(header::CACHE_CONTROL, line)], "")
            }),
        )
        // Shared, with a limited private that still lets a shared cache keep the rest.
        .route(
            "/limited",
            get(|| async {
                let lines = [
                    (header::CACHE_CONTROL, "public, max-age=600"),
                    (header::CACHE_CONTROL, "private=\"set-cookie\""),
                    (header::SET_COOKIE, "seen=1"),
                ];
                (appended(lines), "limited")
            }),
        )
        .route(
            "/cookies",
            // `with_cookie` on a `Public` answer does not compile; a header written by hand still
            // makes it private when it is sent.
            get(move |req: Req| async move {
                let page = req.test_page_for("Home", home()).map(|mut page| {
                    page.headers_mut().append(header::SET_COOKIE, SetCookie::new("a", "1").header());
                    page
                });
                Public::new(minute, page)
            }),
        )
        .route("/plain", get(|req: Req| async move { req.test_page("Plain", html! { <p>"plain"</p> }) }))
        // A closure has no return type to read: `Public::new` finds its type from the answer.
        .route("/text", get(move || async move { Public::new(minute, "text") }))
        .route("/page", get(move |req: Req| async move { Public::new(minute, req.test_page_for("Page", home())) }))
}

#[tokio::test]
async fn what_the_app_renders_is_private_unless_it_says_otherwise() {
    let router = app(cached_routes(), None);
    assert_eq!(cache_control(&router, "/plain", &[]).await, "private, no-cache");
    assert_eq!(cache_control(&router, "/plain", &[("corten", "nav")]).await, "private, no-cache");
    assert_eq!(cache_control(&router, "/missing", &[]).await, "private, no-cache", "error pages too");
    assert_eq!(cache_control(&router, "/missing", &[("accept", "application/json")]).await, "private, no-cache");
    assert_eq!(cache_control(&router, runtime_path(), &[]).await, "public, max-age=31536000, immutable");
    assert_eq!(cache_control(&router, "/health/ready", &[]).await, "no-store", "Corten's own routes keep theirs");
    assert_eq!(cache_control(&router, "/statement", &[]).await, "private, no-store", "for a CDN that ignores a bare no-store");
    assert_eq!(
        cache_control(&router, "/statement", &[("cookie", "s=1")]).await,
        "private, no-store",
        "a request with credentials"
    );
}

/// `NoStore` holds for a failure too: the error page that replaces it is not kept either, and says
/// `private` too, as `NoStore` does, a data client's JSON included.
#[tokio::test]
async fn a_failure_under_no_store_is_not_stored() {
    let router = app(cached_routes(), None);
    for (path, status) in [("/code", StatusCode::BAD_REQUEST), ("/statement/other", StatusCode::NOT_FOUND)] {
        for extra in [&[][..], &[("accept", "text/html")], &[("corten", "nav")], &[("accept", "application/json")]] {
            let mut req = Request::get(path);
            for (name, value) in extra {
                req = req.header(*name, *value);
            }
            let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(res.status(), status, "{path} {extra:?}");
            assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store", "{path} {extra:?}");
        }
    }
    // A form sent to the expired code: the runtime's action, answered with the error page.
    let req = Request::post("/code").header("sec-fetch-site", "same-origin").header("corten", "action");
    let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store", "an action");
    // A header written by hand counts on any of its lines; the error page is `private, no-store`,
    // since the failure's other directives described its own answer.
    let res =
        router.clone().oneshot(Request::get("/lines").header("accept", "text/html").body(Body::empty()).unwrap()).await.unwrap();
    let lines: Vec<_> = res.headers().get_all(header::CACHE_CONTROL).iter().map(|v| v.to_str().unwrap().to_string()).collect();
    assert_eq!(lines, ["private, no-store"]);
    // Also when the error page read a caller.
    let res = app(cached_routes(), Some("ann"))
        .oneshot(Request::get("/lines").header("accept", "text/html").header("cookie", "s=1").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let lines: Vec<_> = res.headers().get_all(header::CACHE_CONTROL).iter().map(|v| v.to_str().unwrap().to_string()).collect();
    assert_eq!(lines, ["private, no-store"], "with a caller");
    // A line that is not text still counts.
    let res =
        router.clone().oneshot(Request::get("/odd").header("accept", "text/html").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store");
}

async fn slips(crate::Params(at): crate::Params<no_store_url::Slips<'_>>) -> HtmlResult {
    let kept = at.id.parse::<u32>().map_err(|_| Error::status(StatusCode::BAD_REQUEST))?;
    Ok(crate::answer::HtmlResponse::new(crate::response::IntoResponse::into_response(format!("slips {kept}"))))
}

async fn my_slips(Caller(viewer): Caller<Viewer>) -> HtmlResult {
    Ok(crate::answer::HtmlResponse::new(crate::response::IntoResponse::into_response(format!("slips of {}", viewer.0))))
}

async fn void_slip(Caller(_): Caller<Viewer>) -> HtmlResult {
    Err(Error::status(StatusCode::CONFLICT))
}

#[cfg(feature = "json")]
async fn slip_due(crate::Params(at): crate::Params<no_store_json_url::Due>) -> JsonResult<u32> {
    Ok(Json(at.id))
}

/// A JSON route that says `no_store`: its failures go through the API's `problem+json`.
#[cfg(feature = "json")]
#[crate::routes]
mod no_store_json_url {
    #[route("/slips/{id}/due", get = slip_due, no_store)]
    pub struct Due {
        pub id: u32,
    }
}

/// A JSON route that says `no_store` keeps its answer and a request a path refuses out of caches.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_json_route_that_says_no_store_keeps_its_refusals_out_of_caches() {
    let router = App::new(no_store_json_url::router()).router();
    for (path, status, kind) in [
        ("/slips/7/due", StatusCode::OK, "application/json"),
        ("/slips/x/due", StatusCode::BAD_REQUEST, "application/problem+json"),
    ] {
        let res = router.clone().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), status, "{path}");
        assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store", "{path}");
        assert!(res.headers()[header::CONTENT_TYPE].to_str().unwrap().starts_with(kind), "{path}: {:?}", res.headers());
    }
}

async fn slip_total(crate::Params(at): crate::Params<no_store_url::Total>) -> HtmlResult {
    Ok(crate::answer::HtmlResponse::new(crate::response::IntoResponse::into_response(format!("total {}", at.id))))
}

#[crate::routes]
mod no_store_url {
    #[route("/slips/{id}", get = slips, no_store)]
    pub struct Slips<'a> {
        pub id: &'a str,
    }

    #[route("/my/slips", get = my_slips, post = void_slip, no_store)]
    pub struct MySlips;

    #[route("/slips/{id}/total", get = slip_total, no_store)]
    pub struct Total {
        pub id: u32,
    }

    #[route("/my/key", get = my_slips, post = rotate_key, no_store(post))]
    pub struct MyKey;
}

async fn rotate_key(Caller(viewer): Caller<Viewer>) -> HtmlResult {
    Ok(crate::answer::HtmlResponse::new(crate::response::IntoResponse::into_response(format!("new key of {}", viewer.0))))
}

/// `no_store(post)`: only the write's answer, and a write its extractors refuse, are `no-store`
/// (`private` too, since they read a caller); the page is as any page that reads a caller (#844).
#[tokio::test]
async fn no_store_on_one_method_covers_only_that_handler() {
    let router = App::new(no_store_url::router()).router();
    // A refusal on the method not named keeps the default too: the store down, no one signed in.
    for (method, viewer, status, kept) in [
        ("GET", Some("ann"), StatusCode::OK, false),
        ("GET", Some("down"), StatusCode::SERVICE_UNAVAILABLE, false),
        ("GET", None, StatusCode::SEE_OTHER, false),
        ("HEAD", Some("ann"), StatusCode::OK, false),
        ("POST", Some("ann"), StatusCode::OK, true),
        ("POST", Some("down"), StatusCode::SERVICE_UNAVAILABLE, true),
    ] {
        let mut req = Request::builder().method(method).uri("/my/key").header("accept", "text/html");
        if method == "POST" {
            req = req.header("sec-fetch-site", "same-origin").header("corten", "action");
        }
        if let Some(viewer) = viewer {
            req = req.header("viewer", viewer);
        }
        let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), status, "{method} {viewer:?}");
        let cache = res.headers()[header::CACHE_CONTROL].to_str().unwrap().to_owned();
        if kept {
            assert_eq!(cache, "private, no-store", "{method} {viewer:?}");
        } else {
            assert_eq!(cache, "private, no-cache", "{method} {viewer:?}");
        }
    }
}

/// `no_store` on a route: the handler keeps its `?`, and its page, its failure and a request its
/// extractors refuse are `private, no-store`, in every mode.
#[tokio::test]
async fn a_route_that_says_no_store_keeps_its_answers_and_failures_out_of_caches() {
    let router = App::new(no_store_url::router()).router();
    for (path, status) in [("/slips/7", StatusCode::OK), ("/slips/x", StatusCode::BAD_REQUEST)] {
        for extra in [&[][..], &[("accept", "text/html")], &[("corten", "nav")]] {
            let mut req = Request::get(path);
            for (name, value) in extra {
                req = req.header(*name, *value);
            }
            let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(res.status(), status, "{path} {extra:?}");
            assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store", "{path} {extra:?}");
        }
    }
    // A request its extractors refuse is `no-store` too, which `NoStore<..>` cannot reach: a caller
    // who is not signed in, a session store that is down, a path that does not parse.
    let cases: [(&str, &str, Option<&str>); 7] = [
        ("GET", "/my/slips", Some("ann")),
        ("GET", "/my/slips", Some("down")),
        ("GET", "/my/slips", None),
        ("POST", "/my/slips", Some("ann")),
        ("POST", "/my/slips", Some("down")),
        ("GET", "/slips/7/total", None),
        ("GET", "/slips/x/total", None),
    ];
    for (method, path, viewer) in cases {
        for extra in [&[][..], &[("accept", "text/html")], &[("corten", "nav")], &[("accept", "application/json")]] {
            // A write is the runtime's action, not a navigation.
            if method == "POST" && extra.iter().any(|(name, _)| *name == "corten") {
                continue;
            }
            let mut req = Request::builder().method(method).uri(path);
            for (name, value) in extra {
                req = req.header(*name, *value);
            }
            if method == "POST" {
                req = req.header("sec-fetch-site", "same-origin").header("corten", "action");
            }
            if let Some(viewer) = viewer {
                req = req.header("viewer", viewer);
            }
            let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            let status = res.status();
            let expected = match (path, viewer) {
                ("/slips/x/total", _) => status == StatusCode::BAD_REQUEST,
                (_, Some("down")) => status == StatusCode::SERVICE_UNAVAILABLE,
                (_, None) if path == "/my/slips" => status.is_redirection() || status == StatusCode::UNAUTHORIZED,
                _ if method == "POST" => status == StatusCode::CONFLICT,
                _ => status == StatusCode::OK,
            };
            assert!(expected, "{method} {path} {viewer:?} {extra:?}: {status}");
            assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store", "{method} {path} {viewer:?} {extra:?}");
        }
    }
}

/// A `Cache-Control` whose `private` or `no-store` is not a plain directive (in a quoted value, a
/// line that is not text, `no-store=1`, with `must-understand`) is not trusted: an answer that sets
/// a cookie or read a caller (here, the error page) goes out `private, no-cache`, or
/// `private, no-store` when any reader could find a `no-store` in its header. A plain `no-store` or `private` is trusted as written only on one line of
/// plain text with no quoted value: otherwise a `no-store` goes out on one line (`no-store` alone,
/// but for a bare `no-transform`, beside a quoted value or a byte that is not text), so a cache
/// that reads only one line, or a value another way, is told the same. `must-understand, no-store` on an answer nothing makes
/// personal is left as written, and a `private` beside them is not trusted. Every line is read
/// for a `no-store`, not only the first.
#[tokio::test]
async fn a_cache_control_counts_only_for_what_it_plainly_says() {
    let router = Table::new()
        .route(
            "/valued",
            get(|| async {
                let line = [(header::CACHE_CONTROL, "public, max-age=600, no-store=1")];
                (StatusCode::BAD_REQUEST, line, "")
            }),
        )
        .route(
            "/second-line",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "public, max-age=600"), (header::CACHE_CONTROL, "no-store")];
                (appended(lines), "second")
            }),
        )
        .route(
            "/second-line-valued",
            get(|| async {
                let lines = [
                    (header::CACHE_CONTROL, "public, max-age=600"),
                    (header::CACHE_CONTROL, "no-store=1"),
                    (header::SET_COOKIE, "seen=1"),
                ];
                (appended(lines), "second")
            }),
        )
        .route(
            "/odd-line",
            get(|| async {
                let odd = HeaderValue::from_bytes(b"x=\"\xE9\"").unwrap();
                let lines = [
                    (header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=600")),
                    (header::CACHE_CONTROL, odd),
                    (header::SET_COOKIE, HeaderValue::from_static("seen=1")),
                ];
                (appended(lines), "odd")
            }),
        )
        .route(
            "/quoted",
            get(|| async {
                let lines =
                    [(header::CACHE_CONTROL, "public, max-age=600, no-cache=\"a, no-store, b\""), (header::SET_COOKIE, "seen=1")];
                (appended(lines), "quoted")
            }),
        )
        .route(
            "/quoted-failure",
            get(|| async {
                let line = [(header::CACHE_CONTROL, "public, max-age=600, no-cache=\"a, no-store, b\"")];
                (StatusCode::BAD_REQUEST, line, "")
            }),
        )
        .route(
            "/escaped",
            get(|| async {
                let lines = [
                    (header::CACHE_CONTROL, "public, max-age=600, no-cache=\"a\\\", no-store, b\""),
                    (header::SET_COOKIE, "seen=1"),
                ];
                (appended(lines), "escaped")
            }),
        )
        .route(
            "/private-then-no-store",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "private, max-age=600"), (header::CACHE_CONTROL, "no-store")];
                (appended(lines), "both")
            }),
        )
        .route(
            "/later-private",
            get(|| async {
                let lines = [
                    (header::CACHE_CONTROL, "public, max-age=600"),
                    (header::CACHE_CONTROL, "private"),
                    (header::SET_COOKIE, "seen=1"),
                ];
                (appended(lines), "later")
            }),
        )
        .route(
            "/private-then-public",
            get(|| async {
                let lines = [
                    (header::CACHE_CONTROL, "private, max-age=600"),
                    (header::CACHE_CONTROL, "public, s-maxage=600"),
                    (header::SET_COOKIE, "seen=1"),
                ];
                (appended(lines), "both")
            }),
        )
        .route(
            "/no-store-and-more",
            get(|| async {
                let line = [(header::CACHE_CONTROL, "public, s-maxage=600, x=\"\\\"\", no-store")];
                (appended(line), "more")
            }),
        )
        .route(
            "/private-and-quoted",
            get(|| async {
                let lines =
                    [(header::CACHE_CONTROL, "public, s-maxage=600, x=\"\\\"\", private"), (header::SET_COOKIE, "seen=1")];
                (appended(lines), "quoted")
            }),
        )
        .route(
            "/must-understand",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "must-understand, no-store"), (header::SET_COOKIE, "seen=1")];
                (appended(lines), "kept by a cache that knows a 200")
            }),
        )
        .route(
            "/must-understand-shared",
            get(|| async {
                let line = [(header::CACHE_CONTROL, "max-age=60, must-understand, no-store")];
                (appended(line), "kept only by a cache that knows a 200")
            }),
        )
        .route(
            "/must-understand-valued",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "no-store, must-understand=1, max-age=600"), (header::SET_COOKIE, "seen=1")];
                (appended(lines), "valued")
            }),
        )
        .route(
            "/private-must-understand",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "private, no-store, must-understand"), (header::SET_COOKIE, "seen=1")];
                (appended(lines), "private")
            }),
        )
        .route(
            "/private-must-understand-valued",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "private, no-store, must-understand=1"), (header::SET_COOKIE, "seen=1")];
                (appended(lines), "private")
            }),
        )
        .route(
            "/private-valued-must-understand",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "private, no-store=1, must-understand"), (header::SET_COOKIE, "seen=1")];
                (appended(lines), "private")
            }),
        )
        .route(
            "/upper-valued",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "public, max-age=600, No-Store=1"), (header::SET_COOKIE, "seen=1")];
                (appended(lines), "upper")
            }),
        )
        .route(
            "/must-understand-failure",
            get(|| async {
                let line = [(header::CACHE_CONTROL, "must-understand, no-store")];
                (StatusCode::BAD_REQUEST, line, "")
            }),
        )
        .route(
            "/not-text-no-store",
            get(|| async {
                let odd = HeaderValue::from_bytes(b"public, max-age=600, no-store, x=\xE9").unwrap();
                let lines = [(header::CACHE_CONTROL, odd), (header::SET_COOKIE, HeaderValue::from_static("seen=1"))];
                (appended(lines), "odd")
            }),
        )
        .route(
            "/not-text-private",
            get(|| async {
                let odd = HeaderValue::from_bytes(b"public, s-maxage=600, private, x=\xE9").unwrap();
                let lines = [(header::CACHE_CONTROL, odd), (header::SET_COOKIE, HeaderValue::from_static("seen=1"))];
                (appended(lines), "odd")
            }),
        )
        .route(
            "/unquoted-limited",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "public, max-age=600, private=set-cookie"), (header::SET_COOKIE, "seen=1")];
                (appended(lines), "limited")
            }),
        )
        .route(
            "/no-transform",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "no-transform"), (header::CACHE_CONTROL, "no-store")];
                (appended(lines), "both")
            }),
        )
        .route(
            "/limited-first",
            get(|| async {
                let lines = [(header::CACHE_CONTROL, "private=\"set-cookie\", max-age=600"), (header::SET_COOKIE, "seen=1")];
                (appended(lines), "limited")
            }),
        );
    let router = app(router, Some("ann"));
    for (path, want) in [
        ("/odd-line", "private, no-cache"),
        ("/quoted", "private, no-store"),
        ("/quoted-failure", "private, no-store"),
        ("/valued", "private, no-store"),
        ("/second-line", "public, max-age=600, no-store"),
        ("/second-line-valued", "private, no-store"),
        ("/escaped", "private, no-store"),
        ("/must-understand-shared", "max-age=60, must-understand, no-store"),
        ("/must-understand-valued", "private, no-store"),
        ("/private-must-understand", "private, no-store"),
        ("/private-must-understand-valued", "private, no-store"),
        ("/private-valued-must-understand", "private, no-store"),
        ("/upper-valued", "private, no-store"),
        ("/private-then-no-store", "private, max-age=600, no-store"),
        ("/must-understand", "private, no-store"),
        ("/must-understand-failure", "private, no-store"),
        ("/not-text-no-store", "private, no-store"),
        ("/not-text-private", "private, no-cache"),
        ("/unquoted-limited", "private, no-cache"),
        ("/no-transform", "no-transform, no-store"),
        ("/later-private", "private, no-cache"),
        ("/private-then-public", "private, no-cache"),
        ("/no-store-and-more", "no-store"),
        ("/private-and-quoted", "private, no-cache"),
        ("/limited-first", "private, no-cache"),
    ] {
        let req = Request::get(path).header("accept", "text/html").header("cookie", "s=1");
        let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        let lines: Vec<_> = res.headers().get_all(header::CACHE_CONTROL).iter().map(|v| v.as_bytes().to_vec()).collect();
        assert_eq!(lines, [want.as_bytes().to_vec()], "{path}");
    }
}

#[test]
fn no_store_keeps_plain_directives_in_order_only_when_every_line_is_unquoted_text() {
    use crate::cache::{settle, Seen};

    let cases: &[(&[&[u8]], &str)] = &[
        (&[b"no-transform, no-store"], "no-transform, no-store"),
        (&[b"no-transform", b"no-store"], "no-transform, no-store"),
        (&[b"no-store", b"no-transform"], "no-store, no-transform"),
        // Beside a quoted value or a byte that is not text, `no-store` goes out alone but for a
        // bare `no-transform`, which still keeps Corten from compressing the answer.
        (&[b"no-transform, no-store, x=\"a, b\""], "no-store, no-transform"),
        (&[b"no-transform, no-store, x=\xE9"], "no-store, no-transform"),
        (&[b"x=\"a, b\"", b"no-transform, no-store"], "no-store, no-transform"),
        (&[b"no-transform, no-store", b"x=\"a, b\""], "no-store, no-transform"),
        (&[b"x=\xE9", b"no-transform, no-store"], "no-store, no-transform"),
        (&[b"no-transform, no-store", b"x=\xE9"], "no-store, no-transform"),
        (&[b"no-store, x=\"a, b\""], "no-store"),
        (&[b"x=\xE9", b"no-store"], "no-store"),
    ];
    for &(lines, want) in cases {
        let mut res = "ok".into_response();
        for line in lines {
            res.headers_mut().append(header::CACHE_CONTROL, HeaderValue::from_bytes(line).unwrap());
        }
        let seen = Seen { credentials: false, caller: false, partial: false, nonce: false, dev: false };
        settle(&mut res, seen, "/", true);
        let sent: Vec<_> = res.headers().get_all(header::CACHE_CONTROL).iter().map(HeaderValue::as_bytes).collect();
        assert_eq!(sent, [want.as_bytes()], "{lines:?}");
    }
}

#[test]
fn a_cookie_overrides_preservation_of_plain_no_store_directives() {
    use crate::cache::{settle, Seen};

    for (lines, want) in [
        (&["no-transform, no-store"][..], "private, no-store, no-transform"),
        (&["no-transform", "no-store"][..], "private, no-store, no-transform"),
        (&["max-age=5", "no-store"][..], "private, no-store"),
    ] {
        let mut res = "ok".into_response();
        res.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_static("s=1"));
        for line in lines {
            res.headers_mut().append(header::CACHE_CONTROL, HeaderValue::from_static(line));
        }
        let seen = Seen { credentials: false, caller: false, partial: false, nonce: false, dev: false };
        settle(&mut res, seen, "/", true);
        let sent: Vec<_> = res.headers().get_all(header::CACHE_CONTROL).iter().map(HeaderValue::as_bytes).collect();
        assert_eq!(sent, [want.as_bytes()], "{lines:?}");
    }
}

/// `private="set-cookie"` limits only that header: a shared cache may still keep the rest, so it
/// does not stand for a plain `private` on an answer that sets a cookie.
#[tokio::test]
async fn a_limited_private_is_not_private() {
    let res = app(cached_routes(), None).oneshot(Request::get("/limited").body(Body::empty()).unwrap()).await.unwrap();
    let lines: Vec<_> = res.headers().get_all(header::CACHE_CONTROL).iter().map(|v| v.to_str().unwrap().to_string()).collect();
    assert_eq!(lines, ["private, no-cache"]);
}

#[tokio::test]
#[cfg(feature = "compress-rust")]
async fn a_partial_page_keeps_no_transform_without_keeping_another_lines_lifetime() {
    let later = "public, max-age=999, s-maxage=1, No-Transform";
    let private = r#"private, max-age=60, note="x, s-maxage=1", no-transform"#;
    for (first, second, expected, coded) in [
        (br#"public, max-age=60, note="x, s-maxage=1", no-transform"#.as_slice(), later, private, false),
        (br#"public, max-age=60, note="x, s-maxage=1""#, later, private, false),
        (b"no-store", later, "private, no-store, no-transform", false),
        (br#"public, note="a"#, "public, s-maxage=600", "private", true),
        (br#"public, NO-TRANSFORM, note="a"#, "public, s-maxage=600", "private, no-transform", false),
        (b"public, max-age=60, no-transform=off", later, "private, max-age=60, no-transform=off, no-transform", false),
        (br#"public, note="a"#, r#"b", max-age=999, NO-TRANSFORM"#, r#"private, note="a, b", no-transform"#, false),
        (br#"public, note="a"#, r#"NO-TRANSFORM, b", max-age=999"#, r#"private, note="a, NO-TRANSFORM, b""#, true),
        (b"no-store", r#"public, note="no-transform""#, "private, no-store", true),
        (b"public, max-age=60, note=\"\xe9\", no-transform", "max-age=999", "private, no-transform", false),
    ] {
        let routes = Table::new().route(
            "/",
            get(move |req: Req| async move {
                Ok::<_, Error>((
                    Cache::public(std::time::Duration::from_secs(60)),
                    appended([
                        (header::CACHE_CONTROL, HeaderValue::from_bytes(first).unwrap()),
                        (header::CACHE_CONTROL, HeaderValue::from_static(second)),
                    ]),
                    req.test_page("Partial", html! { <p>{ "unchanged ".repeat(512) }</p> })?,
                ))
            }),
        );
        let req = Request::builder()
            .uri("/")
            .header("corten", "nav")
            .header(header::ACCEPT_ENCODING, "gzip")
            .body(Body::empty())
            .unwrap();
        let res = app(routes, None).oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers()[header::CACHE_CONTROL], expected);
        assert_eq!(res.headers().contains_key(header::CONTENT_ENCODING), coded);
        if !coded {
            let bytes = crate::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
            assert!(bytes.len() > 4096 && bytes.windows(10).any(|part| part == b"unchanged "));
        }
    }
}

#[tokio::test]
async fn a_partial_page_preserves_redaction_on_joined_cache_control() {
    for (first_marked, next_marked) in [(false, false), (false, true), (true, false)] {
        let routes = Table::new().route(
            "/",
            get(move |req: Req| async move {
                let mut first = HeaderValue::from_static(r#"public, note="first"#);
                let mut next = HeaderValue::from_static(r#"continuation", s-maxage=60"#);
                first.set_sensitive(first_marked);
                next.set_sensitive(next_marked);
                Ok::<_, Error>((
                    Cache::public(std::time::Duration::from_secs(60)),
                    appended([(header::CACHE_CONTROL, first), (header::CACHE_CONTROL, next)]),
                    req.test_page("Partial", html! { <p>"partial"</p> })?,
                ))
            }),
        );
        let req = Request::get("/").header("corten", "nav").body(Body::empty()).unwrap();
        let res = app(routes, None).oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let policy = &res.headers()[header::CACHE_CONTROL];
        assert_eq!(policy, r#"private, note="first, continuation""#);
        assert_eq!(policy.is_sensitive(), first_marked || next_marked);
        assert_eq!(format!("{policy:?}").contains("continuation"), !(first_marked || next_marked));
    }
}

#[tokio::test]
#[cfg(feature = "compress-rust")]
async fn an_error_page_carries_no_store_but_uses_its_own_compression_policy() {
    for (failed, replacement, coded) in [
        (Some("no-store"), "NO-TRANSFORM", false),
        (Some("no-store, no-transform"), "no-cache", true),
        (None, "NO-TRANSFORM", false),
        (None, "no-cache", true),
    ] {
        let routes = match failed {
            Some(policy) => Table::new()
                .route("/", get(move || async move { (StatusCode::BAD_REQUEST, [(header::CACHE_CONTROL, policy)], "failed") })),
            None => Table::new()
                .route("/", get(|| async { NoStore(Err::<StatusCode, Error>(Error::status(StatusCode::BAD_REQUEST))) })),
        };
        let router = App::new(Routes::from(routes))
            .error_page(
                move |_: Failure, req: Req| async move {
                    req.test_page("Error", html! { <p>{ "replacement ".repeat(512) }</p> }).map(|mut page| {
                        page.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(replacement));
                        page
                    })
                },
                (),
            )
            .router();
        let req = Request::get("/")
            .header(header::ACCEPT, "text/html")
            .header(header::ACCEPT_ENCODING, "gzip")
            .body(Body::empty())
            .unwrap();
        let res = router.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        let policy = res.headers()[header::CACHE_CONTROL].to_str().unwrap();
        assert!(policy.split(',').any(|s| s.trim() == "no-store"), "{policy}");
        if failed.is_none() {
            assert!(policy.split(',').any(|s| s.trim() == "private"), "{policy}");
        }
        assert_eq!(policy.split(',').any(|s| s.trim().eq_ignore_ascii_case("no-transform")), !coded, "{policy}");
        assert_eq!(res.headers().get(header::CONTENT_ENCODING).and_then(|v| v.to_str().ok()), coded.then_some("gzip"));
    }
}

#[tokio::test]
#[cfg(feature = "compress-rust")]
async fn a_page_setting_a_cookie_keeps_no_transform_but_not_a_shared_lifetime() {
    let routes = Table::new().route(
        "/",
        get(|req: Req| async move {
            Ok::<_, Error>((
                Cache::public(std::time::Duration::from_secs(60)),
                appended([
                    (header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=600")),
                    (header::CACHE_CONTROL, HeaderValue::from_static("NO-TRANSFORM")),
                    (header::SET_COOKIE, HeaderValue::from_static("cart=123")),
                ]),
                req.test_page("Personal", html! { <p>{ "unchanged ".repeat(512) }</p> })?,
            ))
        }),
    );
    let req = Request::get("/").header(header::ACCEPT_ENCODING, "gzip").body(Body::empty()).unwrap();
    let res = app(routes, None).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers().get_all(header::CACHE_CONTROL).iter().count(), 1);
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-cache, no-transform");
    assert_eq!(res.headers()[header::SET_COOKIE], "cart=123");
    assert!(!res.headers().contains_key(header::CONTENT_ENCODING));
    let bytes = crate::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
    assert!(bytes.len() > 4096 && bytes.windows(10).any(|part| part == b"unchanged "));
}

#[cfg(feature = "compress-rust")]
mod no_store_coding {
    use super::*;

    fn answer(req: Req, opt_out: bool) -> HtmlResult {
        let mut page = req.test_page("Cart", html! { <p>{ "cart ".repeat(1024) }</p> })?;
        page.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=600"));
        let directive = if opt_out { "NO-TRANSFORM" } else { r#"note="no-transform""# };
        page.headers_mut().append(header::CACHE_CONTROL, HeaderValue::from_static(directive));
        Ok(page)
    }

    async fn wrapped(crate::Params(at): crate::Params<url::Wrapped<'_>>, req: Req) -> NoStore<HtmlResult> {
        NoStore(answer(req, at.coding == "identity"))
    }

    async fn attributed(crate::Params(at): crate::Params<url::Attribute<'_>>, req: Req) -> HtmlResult {
        answer(req, at.coding == "identity")
    }

    #[crate::routes]
    mod url {
        #[route("/wrapped/{coding}", get = wrapped)]
        pub struct Wrapped<'a> {
            pub coding: &'a str,
        }
        #[route("/attribute/{coding}", get = attributed, no_store)]
        pub struct Attribute<'a> {
            pub coding: &'a str,
        }
    }

    #[tokio::test]
    async fn no_store_on_a_handler_or_route_keeps_the_bodys_own_compression_opt_out() {
        let router = App::new(url::router()).router();
        for path in ["/wrapped", "/attribute"] {
            for opt_out in [false, true] {
                let coding = if opt_out { "identity" } else { "gzip" };
                let req = Request::get(format!("{path}/{coding}")).header(header::ACCEPT_ENCODING, "gzip");
                let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
                assert_eq!(res.status(), StatusCode::OK);
                let policy = if opt_out { "private, no-store, no-transform" } else { "private, no-store" };
                assert_eq!(res.headers()[header::CACHE_CONTROL], policy, "{path}");
                assert_eq!(
                    res.headers().get(header::CONTENT_ENCODING).and_then(|v| v.to_str().ok()),
                    (!opt_out).then_some("gzip"),
                    "{path}"
                );
            }
        }
    }
}

#[tokio::test]
async fn a_public_page_is_shared_only_when_nothing_makes_it_personal() {
    let router = app(cached_routes(), None);
    assert_eq!(cache_control(&router, "/", &[]).await, "public, max-age=60");
    assert_eq!(cache_control(&router, "/", &[("accept", "text/html,*/*")]).await, "public, max-age=60");
    for personal in [("cookie", "session=abc"), ("authorization", "Bearer t")] {
        assert_eq!(cache_control(&router, "/", &[personal]).await, "private, no-cache", "{personal:?}");
    }
    for partial in [("corten", "nav"), ("corten", "action"), ("accept", "application/json, text/html")] {
        assert_eq!(cache_control(&router, "/", &[partial]).await, "private, max-age=60", "only the document: {partial:?}");
    }
    // A data client that takes no HTML is refused the page (#3525), and the refusal is not shared.
    let refused = cache_control(&router, "/", &[("accept", "application/json")]).await;
    assert!(!refused.contains("public") && refused.starts_with("private"), "{refused}");
    assert_eq!(cache_control(&router, "/cookie", &[]).await, "private, no-cache", "it sets a cookie");
    assert_eq!(cache_control(&router, "/cookies", &[]).await, "private, no-cache", "it sets cookies");
    assert_eq!(cache_control(&router, "/text", &[]).await, "public, max-age=60", "a closure's Public");
    assert_eq!(cache_control(&router, "/page", &[]).await, "public, max-age=60", "a closure's Public page");
    assert_eq!(cache_control(&router, "/catalog", &[]).await, "public, max-age=60, s-maxage=86400");
    assert_eq!(cache_control(&router, "/catalog", &[("corten", "nav")]).await, "private, max-age=60", "the browser's lifetime");
    assert_eq!(cache_control(&router, "/catalog", &[("cookie", "session=abc")]).await, "private, no-cache");
    assert_eq!(cache_control(&router, "/archive", &[]).await, "public, max-age=60, stale-if-error=86400");
    assert_eq!(cache_control(&router, "/archive", &[("corten", "nav")]).await, "private, max-age=60, stale-if-error=86400");
    // App::client_zone's cookie says where the visitor is, not who: alone, it shares as before.
    assert_eq!(cache_control(&router, "/", &[("cookie", "corten-zone=America/Chicago")]).await, "public, max-age=60");
    assert_eq!(cache_control(&router, "/", &[("cookie", "corten-zone=America/Chicago; session=abc")]).await, "private, no-cache");
    assert_eq!(
        cache_control(&router, "/", &[("cookie", "corten-zone=America/Chicago"), ("cookie", "session=abc")]).await,
        "private, no-cache"
    );
    let inline = App::new(Routes::from(Table::new().route("/", get(inline_page)))).router();
    assert_eq!(cache_control(&inline, "/", &[]).await, "private, no-cache", "the layout took the nonce");

    let minute = std::time::Duration::from_secs(60);
    let api = App::new(Routes::new())
        .api::<ApiRoot>(|api| {
            api.route::<ApiRates>(crate::Methods::reads(get(move || async move { (Cache::public(minute), "rates") })))
        })
        .router();
    assert_eq!(cache_control(&api, "/api/rates", &[("accept", "application/json")]).await, "public, max-age=60");
    assert_eq!(cache_control(&api, "/api/rates", &[("authorization", "Bearer t")]).await, "private, no-cache");
    assert_eq!(cache_control(&api, "/api/rates", &[("cookie", "session=abc")]).await, "private, no-cache");
}

/// A form's submit key is drawn for each render, so a `Public` page that draws one
/// (`SubmitKey::field`) differs between visitors: a cache that gave the first visitor's page to
/// the next would have the second visitor's submit taken for a repeat of the first. It goes out
/// `private, no-cache` whoever set the header, as a page with the request's nonce does, and the
/// browser asks again before reusing it, so a reload is not sent a key it already used. A page
/// whose only key field is a template's draws nothing and stays shared.
#[tokio::test]
async fn a_public_page_that_draws_a_submit_key_is_not_shared() {
    let minute = std::time::Duration::from_secs(60);
    let form = || html! { <form method="post">{crate::SubmitKey::field(KeyedWrite::FIELDS.submit)}</form> };
    let routes = Table::new()
        .route("/keyed", get(move |req: Req| async move { Public::new(minute, req.test_page_for("Keyed", form())) }))
        .route(
            "/keyed-rendered",
            get(move |req: Req| async move {
                let form = req.rendered(form());
                let placed = &form;
                Public::new(minute, req.test_page_for("Keyed", html! { {placed} }))
            }),
        )
        .route(
            "/keyed-by-hand",
            get(move |req: Req| async move {
                Ok::<_, Error>((Cache::public(minute).shared(minute * 60), req.test_page("Keyed", form())?))
            }),
        )
        .route(
            "/template-keyed",
            get(move |req: Req| async move {
                let template = html! {
                    <template><form method="post">{crate::SubmitKey::template_field(KeyedWrite::FIELDS.submit)}</form></template>
                };
                Public::new(minute, req.test_page_for("Keyed", template))
            }),
        );
    let router = App::new(Routes::from(routes)).router();
    for uri in ["/keyed", "/keyed-rendered", "/keyed-by-hand"] {
        for asked in [&[][..], &[("corten", "nav")], &[("accept", "application/json, text/html")]] {
            assert_eq!(cache_control(&router, uri, asked).await, "private, no-cache", "{uri} {asked:?}");
        }
    }
    assert_eq!(cache_control(&router, "/template-keyed", &[]).await, "public, max-age=60", "a template's key draws nothing");
}

/// The caching headers a CDN or proxy reads before `Cache-Control`, as Corten names them. A name a
/// deployment configures for itself (RFC 9213 allows one) is the deployment's to keep off.
const CDN_OVERRIDES: [&str; 6] = [
    "cdn-cache-control",
    "cloudflare-cdn-cache-control",
    "vercel-cdn-cache-control",
    "surrogate-control",
    "edge-control",
    "x-accel-expires",
];

/// Headers a CDN reads that do not say how long to keep the answer.
const CDN_OTHERS: [&str; 3] = ["cache-status", "surrogate-key", "cache-tag"];

/// A CDN reads its own caching header before `Cache-Control`, so a page that draws a submit key
/// goes out with none of those Corten names, whoever wrote one (here staged middleware), and also
/// when its `Cache-Control` already keeps it private or out of every cache; a private lifetime
/// its handler gave it goes too, so the browser asks again. Other headers a CDN reads stay, and a
/// page with no key keeps what the middleware wrote.
#[tokio::test]
async fn a_page_that_draws_a_submit_key_keeps_no_cdn_caching_header() {
    assert_eq!(crate::cache::CDN_CACHING, CDN_OVERRIDES, "the list the guide names");
    struct CdnHeaders;

    impl crate::Middleware for CdnHeaders {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            let headers = res.headers_mut();
            for name in CDN_OVERRIDES {
                headers.insert(name, HeaderValue::from_static("max-age=60"));
            }
            for name in CDN_OTHERS {
                headers.insert(name, HeaderValue::from_static("x"));
            }
            res
        }
    }

    let minute = std::time::Duration::from_secs(60);
    let form = || html! { <form method="post">{crate::SubmitKey::field(KeyedWrite::FIELDS.submit)}</form> };
    let routes = Table::new()
        .route("/keyed", get(move |req: Req| async move { Public::new(minute, req.test_page_for("Keyed", form())) }))
        .route("/keyed-default", get(move |req: Req| async move { req.test_page("Keyed", form()) }))
        .route(
            "/keyed-private",
            get(move |req: Req| async move {
                Ok::<_, Error>(([(header::CACHE_CONTROL, "private, max-age=60")], req.test_page("Keyed", form())?))
            }),
        )
        .route("/keyed-no-store", get(move |req: Req| async move { NoStore(req.test_page("Keyed", form())) }))
        .route(
            "/plain",
            get(move |req: Req| async move { Public::new(minute, req.test_page_for("Plain", html! { <p>"plain"</p> })) }),
        );
    let router = App::new(Routes::from(routes)).middleware(CdnHeaders).router();
    let get = |uri: &'static str| {
        let router = router.clone();
        async move { router.oneshot(Request::get(uri).body(Body::empty()).unwrap()).await.unwrap().headers().clone() }
    };
    for (uri, cache) in [
        ("/keyed", "private, no-cache"),
        ("/keyed-default", "private, no-cache"),
        ("/keyed-private", "private, no-cache"),
        ("/keyed-no-store", "private, no-store"),
    ] {
        let headers = get(uri).await;
        assert_eq!(headers[header::CACHE_CONTROL], cache, "{uri}");
        for cdn in CDN_OVERRIDES {
            assert!(!headers.contains_key(cdn), "{uri}: {headers:?}");
        }
        for other in CDN_OTHERS {
            assert_eq!(headers[other], "x", "{uri}: {other}");
        }
    }
    let headers = get("/plain").await;
    assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60");
    for name in CDN_OVERRIDES {
        assert_eq!(headers[name], "max-age=60", "a page with no key keeps the middleware's {name}");
    }
    for other in CDN_OTHERS {
        assert_eq!(headers[other], "x", "{other}");
    }
}

/// A `Public` answer whose handler drew a form's new submit key is the browser's alone however
/// the handler rendered it: to a string in JSON or text, through `req.rendered` with a wait
/// after, or as markup placed in a page with `raw`, where the page's own render draws none. Each
/// goes out `private, no-cache` without the CDN caching headers a middleware wrote, as a page
/// whose render drew the key does, whatever the app's store does (the default, none kept, under
/// `corten dev`), so no shared cache gives one visitor's key to the next. A `Public` answer with
/// no key keeps its lifetime and the middleware's headers.
#[tokio::test]
async fn a_public_answer_whose_handler_drew_a_submit_key_is_the_browser_s_alone_however_rendered() {
    use crate::route::get as typed;
    struct CdnHeaders;

    impl crate::Middleware for CdnHeaders {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            for name in CDN_OVERRIDES {
                res.headers_mut().insert(name, HeaderValue::from_static("max-age=60"));
            }
            res
        }
    }

    let minute = Duration::from_secs(60);
    let field = || crate::SubmitKey::field(KeyedWrite::FIELDS.submit);
    // Each body of a size the app keeps, so the key is what keeps it out of the store too.
    let filler = || "keyed ".repeat(200);
    let routes = || {
        let routes = Table::new()
            .route("/text", typed(move || async move { Public::new(minute, format!("{}{}", field().to_html(), filler())) }).0)
            .route(
                "/placed",
                typed(move |req: Req| async move {
                    let form = html! { <form method="post">{field()}</form> }.to_html();
                    let main = html! {
                        <div>
                            {crate::view::raw(form)}
                            <p>{filler()}</p>
                        </div>
                    };
                    Public::new(minute, req.test_page_for("Placed", main))
                })
                .0,
            )
            // A file and a relay whose bytes the handler made before it returned.
            .route(
                "/media",
                typed(move || async move {
                    Public::new(minute, crate::Media::new("text/html", format!("{}{}", field().to_html(), filler())))
                })
                .0,
            )
            .route(
                "/relay",
                typed(move || async move {
                    let body = Body::from(format!("{}{}", field().to_html(), filler()));
                    Public::new(minute, crate::Relay::new(StatusCode::OK, HeaderMap::new(), body))
                })
                .0,
            )
            .route("/plain-text", typed(move || async move { Public::new(minute, filler()) }).0)
            .route(
                "/plain-page",
                typed(
                    move |req: Req| async move { Public::new(minute, req.test_page_for("Plain", html! { <p>{filler()}</p> })) },
                )
                .0,
            );
        #[cfg(feature = "json")]
        let routes = routes
            .route(
                "/json",
                typed(move || async move { Public::new(minute, Ok::<_, JsonError>(Json((field().to_html(), filler())))) }).0,
            )
            .route(
                "/waited",
                typed(move |req: Req| async move {
                    let field = req.rendered(field()).into_string();
                    tokio::task::yield_now().await;
                    Public::new(minute, Ok::<_, JsonError>(Json((field, filler()))))
                })
                .0,
            )
            .route("/plain-json", typed(move || async move { Public::new(minute, Ok::<_, JsonError>(Json(filler()))) }).0);
        Routes::from(routes)
    };
    let (keyed, plain): (&[&str], &[&str]) = if cfg!(feature = "json") {
        (&["/text", "/placed", "/media", "/relay", "/json", "/waited"], &["/plain-text", "/plain-page", "/plain-json"])
    } else {
        (&["/text", "/placed", "/media", "/relay"], &["/plain-text", "/plain-page"])
    };
    let apps = [
        ("the default store", App::new(routes()).middleware(CdnHeaders).router()),
        ("none kept", App::new(routes()).kept_answers(0).middleware(CdnHeaders).router()),
        ("corten dev", App::new(routes()).dev(true).middleware(CdnHeaders).router()),
    ];
    for (app, router) in &apps {
        for path in keyed {
            let (status, headers, body) = fetch(router, "GET", path, &[]).await;
            let (_, again, other) = fetch(router, "GET", path, &[]).await;
            assert_eq!(status, StatusCode::OK, "{app}: {path}");
            for headers in [&headers, &again] {
                assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache", "{app}: {path}: {headers:?}");
                for cdn in CDN_OVERRIDES {
                    assert!(!headers.contains_key(cdn), "{app}: {path}: {headers:?}");
                }
            }
            assert!(
                String::from_utf8_lossy(&body).contains("data-submit value=") && body != other,
                "{app}: {path}: a key for each"
            );
        }
        for path in plain {
            for _ in 0..2 {
                let (status, headers, _) = fetch(router, "GET", path, &[]).await;
                assert_eq!(status, StatusCode::OK, "{app}: {path}");
                assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60", "{app}: {path}");
                for cdn in CDN_OVERRIDES {
                    assert_eq!(headers[cdn], "max-age=60", "{app}: {path}: the middleware's {cdn}");
                }
            }
        }
    }
}

/// A `Public` JSON answer whose handler rendered a form's new submit key with `req.rendered` on
/// another thread (a blocking task) marks only the request's signal: the watch around the handler
/// polls nothing that drew it. The app's store reads that mark before it keeps the answer, so the
/// first answer is not kept to be given to the next visitor: both go out `private, no-cache`, as
/// the handler made them (no `Age`), each with its own key. Under `corten dev` the log says so
/// from the same mark (`Verdict::DrewKey`), not that a release build would keep it.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_public_answer_with_a_key_rendered_on_another_thread_is_not_kept() {
    use crate::route::get as typed;

    let minute = Duration::from_secs(60);
    let field = || crate::SubmitKey::field(KeyedWrite::FIELDS.submit);
    // Of a size the app keeps, so the key is what keeps it out of the store.
    let filler = || "keyed ".repeat(200);
    let routes = || {
        Routes::from(
            Table::new().route(
                "/blocking",
                typed(move |req: Req| async move {
                    let field = tokio::task::spawn_blocking(move || req.rendered(field()).into_string()).await.unwrap();
                    Public::new(minute, Ok::<_, JsonError>(Json((field, filler()))))
                })
                .0,
            ),
        )
    };
    let router = App::new(routes()).router();
    let (status, first, body) = fetch(&router, "GET", "/blocking", &[]).await;
    let (_, again, other) = fetch(&router, "GET", "/blocking", &[]).await;
    assert_eq!(status, StatusCode::OK);
    for headers in [&first, &again] {
        assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache", "{headers:?}");
        assert!(!headers.contains_key(header::AGE), "a kept answer: {headers:?}");
    }
    assert!(String::from_utf8_lossy(&body).contains("data-submit value=") && body != other, "a key for each");

    // Under `corten dev`, which keeps nothing, the verdict is what tells: the answer's head alone
    // is the same whether or not dev reads the signal.
    #[cfg(feature = "log")]
    {
        let lines = Lines(std::sync::Arc::default());
        let _logging = log_to(&lines);
        let dev = App::new(routes()).dev(true).router();
        let (status, headers, _) = fetch(&dev, "GET", "/blocking", &[]).await;
        let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache", "{headers:?}");
        assert!(
            text.contains("WARN")
                && text.contains(
                    "corten: /blocking is Public, but a release build does not keep its answer: it draws a form's new submit key"
                ),
            "{text}"
        );
        assert!(!text.contains("a release build would keep its answer"), "{text}");
    }
}

/// An answer type of the app's own that is `Public` on one branch and the visitor's on the other,
/// as an app may write one (`Answer` and `IntoResponse` are open), says nothing of which it is, so
/// its handler is watched as a `Public` one's is: a branch that drew a form's new submit key goes
/// out `private, no-cache` without the CDN caching headers a middleware wrote, whichever branch it
/// was, and a `Public` branch with no key keeps its lifetime and those headers.
#[tokio::test]
async fn an_answer_of_the_app_s_own_that_holds_a_public_one_is_watched_for_a_submit_key() {
    use crate::answer::{AnyInputs, Format, NotAFeed};
    use crate::route::get as typed;

    enum Mixed {
        Mine(String),
        Shared(Public<String>),
    }

    impl crate::response::IntoResponse for Mixed {
        fn into_response(self) -> crate::response::Response {
            match self {
                Mixed::Mine(mine) => mine.into_response(),
                Mixed::Shared(shared) => shared.into_response(),
            }
        }
    }

    impl crate::Answer for Mixed {
        const FORMAT: Format = Format::Html;
        type Inputs = AnyInputs;
        type Rows = NotAFeed;
        type Kind = AnyAnswer;
    }

    struct CdnHeaders;

    impl crate::Middleware for CdnHeaders {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            for name in CDN_OVERRIDES {
                res.headers_mut().insert(name, HeaderValue::from_static("max-age=60"));
            }
            res
        }
    }

    let minute = Duration::from_secs(60);
    let field = || crate::SubmitKey::field(KeyedWrite::FIELDS.submit).to_html();
    let routes = || {
        Routes::from(
            Table::new()
                .route("/shared-keyed", typed(move || async move { Mixed::Shared(Public::new(minute, field())) }).0)
                .route("/mine-keyed", typed(move || async move { Mixed::Mine(field()) }).0)
                .route("/shared-plain", typed(move || async move { Mixed::Shared(Public::new(minute, "plain".to_string())) }).0),
        )
    };
    for (app, router) in [
        ("the default store", App::new(routes()).middleware(CdnHeaders).router()),
        ("corten dev", App::new(routes()).dev(true).middleware(CdnHeaders).router()),
    ] {
        for path in ["/shared-keyed", "/mine-keyed"] {
            let (status, headers, body) = fetch(&router, "GET", path, &[]).await;
            let (_, _, other) = fetch(&router, "GET", path, &[]).await;
            assert_eq!(status, StatusCode::OK, "{app}: {path}");
            assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache", "{app}: {path}: {headers:?}");
            for cdn in CDN_OVERRIDES {
                assert!(!headers.contains_key(cdn), "{app}: {path}: {headers:?}");
            }
            assert!(String::from_utf8_lossy(&body).contains("data-submit value=") && body != other, "{app}: {path}");
        }
        let (status, headers, _) = fetch(&router, "GET", "/shared-plain", &[]).await;
        assert_eq!(status, StatusCode::OK, "{app}");
        assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60", "{app}");
        for cdn in CDN_OVERRIDES {
            assert_eq!(headers[cdn], "max-age=60", "{app}: the middleware's {cdn}");
        }
    }
}

/// An answer erased behind a box, as a trait of the app's own over `IntoResponse` (whose being
/// one a `dyn IntoResponse` needs too), is an answer type of the app's own: its handler is
/// watched, so a box that holds a `Public` answer whose handler drew a form's new submit key goes
/// out `private, no-cache`, and one that drew none keeps its lifetime.
#[tokio::test]
async fn a_boxed_answer_of_the_app_s_own_is_watched_for_a_submit_key() {
    use crate::answer::{AnyInputs, Format, NotAFeed};
    use crate::response::IntoResponse;
    use crate::route::get as typed;

    trait Boxed: IntoResponse + Send {
        fn respond(self: Box<Self>) -> crate::response::Response;
    }

    impl<T: IntoResponse + Send> Boxed for T {
        fn respond(self: Box<Self>) -> crate::response::Response {
            (*self).into_response()
        }
    }

    impl IntoResponse for Box<dyn Boxed> {
        fn into_response(self) -> crate::response::Response {
            self.respond()
        }
    }

    impl crate::Answer for Box<dyn Boxed> {
        const FORMAT: Format = Format::Html;
        type Inputs = AnyInputs;
        type Rows = NotAFeed;
        type Kind = AnyAnswer;
    }

    // `dyn IntoResponse` is a type, as it was before the watch.
    let erased: Box<dyn IntoResponse + Send> = Box::new("erased");
    drop(erased);
    assert!(<Box<dyn Boxed> as IntoResponse>::may_share().0, "a box of the app's own may be `Public`");

    let minute = Duration::from_secs(60);
    let field = || crate::SubmitKey::field(KeyedWrite::FIELDS.submit).to_html();
    let boxed = |answer: Public<String>| -> Box<dyn Boxed> { Box::new(answer) };
    let routes = || {
        Routes::from(
            Table::new()
                .route("/keyed", typed(move || async move { boxed(Public::new(minute, field())) }).0)
                .route("/plain", typed(move || async move { boxed(Public::new(minute, "plain".to_string())) }).0),
        )
    };
    for (app, router) in [
        ("the default store", App::new(routes()).router()),
        ("none kept", App::new(routes()).kept_answers(0).router()),
        ("corten dev", App::new(routes()).dev(true).router()),
    ] {
        let (status, headers, body) = fetch(&router, "GET", "/keyed", &[]).await;
        let (_, _, other) = fetch(&router, "GET", "/keyed", &[]).await;
        assert_eq!(status, StatusCode::OK, "{app}");
        assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache", "{app}: {headers:?}");
        assert!(String::from_utf8_lossy(&body).contains("data-submit value=") && body != other, "{app}");
        let (status, headers, _) = fetch(&router, "GET", "/plain", &[]).await;
        assert_eq!(status, StatusCode::OK, "{app}");
        assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60", "{app}");
    }
}

/// A `Public` answer converted to a response and put in the place of a page's or a JSON
/// answer's through its `DerefMut` (`*answer = Public::new(..).into_response()`), in an
/// `App::api` route, a page route and a page route's file slot (`PageOr`), and in a JSON
/// refusal of the app's own that holds one (`JsonError::Own`): those answer types say nothing of
/// what their handler put in them, so the handler is watched as a `Public` one's is. One whose
/// handler rendered a form's new submit key to a string goes out `private, no-cache` without the
/// CDN caching headers a middleware wrote, whatever the app keeps; one with no key keeps its
/// lifetime and those headers.
#[tokio::test]
async fn a_public_answer_put_in_another_answer_s_place_is_watched_for_a_submit_key() {
    use crate::response::IntoResponse;
    use crate::route::get as typed;

    struct CdnHeaders;

    impl crate::Middleware for CdnHeaders {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            for name in CDN_OVERRIDES {
                res.headers_mut().insert(name, HeaderValue::from_static("max-age=60"));
            }
            res
        }
    }

    fn shared(keyed: bool) -> crate::response::Response {
        let key = if keyed { crate::SubmitKey::field(KeyedWrite::FIELDS.submit).to_html() } else { String::new() };
        Public::new(Duration::from_secs(60), format!("{key}{}", "kept ".repeat(200))).into_response()
    }
    async fn replaced_page(req: Req, keyed: bool) -> HtmlResult {
        let mut page = req.test_page("Replaced", html! { <p>"mine"</p> })?;
        *page = shared(keyed);
        Ok(page)
    }
    async fn replaced_file(req: Req) -> crate::Result<crate::PageOr<crate::Media>> {
        let mut page = req.test_page("Replaced", html! { <p>"mine"</p> })?;
        *page = shared(true);
        Ok(crate::PageOr::Page(page))
    }

    let routes = || {
        let routes = Table::new()
            .route("/keyed-page", typed(|req: Req| replaced_page(req, true)).0)
            .route("/keyed-file", typed(replaced_file).0)
            .route("/plain-page", typed(|req: Req| replaced_page(req, false)).0);
        Routes::from(routes)
    };
    #[cfg(feature = "json")]
    let app = |app: App| app.api(replaced_api::api);
    #[cfg(not(feature = "json"))]
    let app = |app: App| app;
    let (keyed, plain): (&[&str], &[&str]) = if cfg!(feature = "json") {
        (&["/keyed-page", "/keyed-file", "/v2/keyed", "/v2/refused"], &["/plain-page", "/v2/plain"])
    } else {
        (&["/keyed-page", "/keyed-file"], &["/plain-page"])
    };
    let mut wrong = Vec::new();
    for (label, router) in [
        ("the default store", app(App::new(routes())).middleware(CdnHeaders).router()),
        ("none kept", app(App::new(routes())).kept_answers(0).middleware(CdnHeaders).router()),
        ("corten dev", app(App::new(routes())).dev(true).middleware(CdnHeaders).router()),
    ] {
        for path in keyed {
            let (status, headers, body) = fetch(&router, "GET", path, &[]).await;
            let (_, again, other) = fetch(&router, "GET", path, &[]).await;
            let expected = if *path == "/v2/refused" { StatusCode::CONFLICT } else { StatusCode::OK };
            assert_eq!(status, expected, "{label}: {path}");
            assert!(String::from_utf8_lossy(&body).contains("data-submit value=") && body != other, "{label}: {path}");
            for headers in [&headers, &again] {
                let cdn = CDN_OVERRIDES.iter().filter(|cdn| headers.contains_key(**cdn)).count();
                if headers[header::CACHE_CONTROL] != "private, no-cache" || cdn > 0 {
                    wrong.push(format!("{label}: {path}: {:?} with {cdn} CDN headers", headers[header::CACHE_CONTROL]));
                }
            }
        }
        for path in plain {
            for _ in 0..2 {
                let (status, headers, _) = fetch(&router, "GET", path, &[]).await;
                assert_eq!(status, StatusCode::OK, "{label}: {path}");
                assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60", "{label}: {path}");
                for cdn in CDN_OVERRIDES {
                    assert_eq!(headers[cdn], "max-age=60", "{label}: {path}: the middleware's {cdn}");
                }
            }
        }
    }
    assert!(wrong.is_empty(), "sent where a shared cache keeps it:\n{}", wrong.join("\n"));
}

/// An API whose handlers put a `Public` answer in the place of their own
/// (`a_public_answer_put_in_another_answer_s_place_is_watched_for_a_submit_key`).
#[cfg(feature = "json")]
#[crate::routes(api = ReplacedRoot)]
mod replaced_api {
    #[route("/v2")]
    pub struct ReplacedRoot;

    #[route("/v2/keyed", get = replaced_keyed)]
    pub struct Keyed;

    #[route("/v2/refused", get = replaced_refused)]
    pub struct Refused;

    #[route("/v2/plain", get = replaced_plain)]
    pub struct Plain;
}

/// A JSON answer whose response is a `Public` one the handler converted, with a form's new submit
/// key rendered into it when `keyed`.
#[cfg(feature = "json")]
fn replaced_json(keyed: bool) -> crate::JsonResponse {
    use crate::response::IntoResponse;
    let key = if keyed { crate::SubmitKey::field(KeyedWrite::FIELDS.submit).to_html() } else { String::new() };
    let mut answer: crate::JsonResponse = Json(0u32).into();
    *answer = Public::new(Duration::from_secs(60), Ok::<_, JsonError>(Json((key, "kept ".repeat(200))))).into_response();
    answer
}

#[cfg(feature = "json")]
async fn replaced_keyed() -> Result<crate::JsonResponse, JsonError> {
    Ok(replaced_json(true))
}

/// A refusal that holds such a response, `409`, on a route whose success (`Json<T>`) is never
/// `Public`: only the refusal's `JsonError` says its handler is watched.
#[cfg(feature = "json")]
async fn replaced_refused() -> crate::JsonResult<u32> {
    let mut refusal = replaced_json(true);
    *refusal.status_mut() = StatusCode::CONFLICT;
    Err(JsonError::from(refusal))
}

#[cfg(feature = "json")]
async fn replaced_plain() -> Result<crate::JsonResponse, JsonError> {
    Ok(replaced_json(false))
}

/// An answer that drew a form's new submit key is asked about again before the browser shows it,
/// whatever lifetime a middleware gave it: a `private, max-age=60` goes out `private, no-cache`
/// (a `private, no-store` stays), without the CDN caching headers the middleware wrote. So does
/// one whose key a render made with `req.rendered` drew, placed in an answer no watch is around
/// (text, `Json<T>`): that render marks the request's answer as a page's render does. An answer
/// with no key keeps the middleware's lifetime and headers.
#[tokio::test]
async fn an_answer_that_drew_a_submit_key_is_asked_about_again_whatever_lifetime_a_middleware_gave_it() {
    use crate::route::get as typed;
    struct Lifetime(&'static str);

    impl crate::Middleware for Lifetime {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(self.0));
            for name in CDN_OVERRIDES {
                res.headers_mut().insert(name, HeaderValue::from_static("max-age=60"));
            }
            res
        }
    }

    let field = || crate::SubmitKey::field(KeyedWrite::FIELDS.submit);
    let routes = || {
        let routes = Table::new()
            .route(
                "/page",
                typed(move |req: Req| async move { req.test_page("Keyed", html! { <form method="post">{field()}</form> }) }).0,
            )
            .route("/text", typed(move |req: Req| async move { req.rendered(field()).into_string() }).0)
            .route("/plain", typed(|req: Req| async move { req.test_page("Plain", html! { <p>"plain"</p> }) }).0);
        #[cfg(feature = "json")]
        let routes = routes.route("/json", typed(move |req: Req| async move { Json(req.rendered(field()).into_string()) }).0);
        Routes::from(routes)
    };
    let keyed: &[&str] = if cfg!(feature = "json") { &["/page", "/text", "/json"] } else { &["/page", "/text"] };
    let mut wrong = Vec::new();
    for (written, keyed_goes_out) in [("private, max-age=60", "private, no-cache"), ("private, no-store", "private, no-store")] {
        for (label, router) in [
            ("the default store", App::new(routes()).middleware(Lifetime(written)).router()),
            ("corten dev", App::new(routes()).dev(true).middleware(Lifetime(written)).router()),
        ] {
            for path in keyed {
                let (status, headers, body) = fetch(&router, "GET", path, &[]).await;
                assert_eq!(status, StatusCode::OK, "{label}: {path}");
                assert!(String::from_utf8_lossy(&body).contains("data-submit value="), "{label}: {path}");
                let cdn = CDN_OVERRIDES.iter().filter(|cdn| headers.contains_key(**cdn)).count();
                if headers[header::CACHE_CONTROL] != keyed_goes_out || cdn > 0 || headers.contains_key(header::ETAG) {
                    wrong.push(format!(
                        "{label}: {path} given {written:?}: {:?} with {cdn} CDN headers and tag {:?}",
                        headers[header::CACHE_CONTROL],
                        headers.get(header::ETAG)
                    ));
                }
            }
            let (status, headers, _) = fetch(&router, "GET", "/plain", &[]).await;
            assert_eq!(status, StatusCode::OK, "{label}");
            assert_eq!(headers[header::CACHE_CONTROL], written, "{label}: the middleware's own lifetime");
            for cdn in CDN_OVERRIDES {
                assert_eq!(headers[cdn], "max-age=60", "{label}: the middleware's {cdn}");
            }
        }
    }
    assert!(wrong.is_empty(), "reusable without asking:\n{}", wrong.join("\n"));
}

/// A middleware may rebuild both sides: give `next` a request made from the method, URI, version,
/// headers and body of the one it was given, with none of its extensions or with a signal of its
/// own ([`Rebuilds`]), and make a new response of the answer it gets back, without its extensions
/// either. The route then marks no signal the stages read, and the answer's own mark is gone, but
/// the stages hold their signal past the middleware, and the end of the chain carries the mark of
/// the signal the route's request had (the middleware's, or one made for it) as the answer comes
/// back: an answer whose handler or page drew a form's new submit key, or that holds one a
/// `req.rendered` render drew (text and `Json<T>`, which no watch is around), still goes out the
/// browser's alone, without the CDN caching headers the middleware wrote and without a tag,
/// whatever the app keeps. One with no key keeps its lifetime, those headers and its tag.
/// A rebuilt request that discards the page context altogether cannot take `Req`.
#[tokio::test]
async fn an_answer_a_middleware_rebuilt_from_a_rebuilt_request_keeps_its_submit_key_from_shared_caches() {
    let mut wrong = Vec::new();
    for how in [Rebuilds::Fresh, Rebuilds::Replaced] {
        wrong.extend(rebuilt_keyed_answers_open_to_a_cdn(&format!("{how:?}"), how, || (RebuiltAnswer, how)).await);
    }
    assert!(wrong.is_empty(), "a keyed answer behind a rebuilt request and response, open to a CDN: {wrong:#?}");
}

/// As [`an_answer_a_middleware_rebuilt_from_a_rebuilt_request_keeps_its_submit_key_from_shared_caches`],
/// with the rest of the chain run on a scoped thread of the middleware's own ([`OnAThread`]):
/// `next` called there, or called on the request's thread and its future only polled there. The
/// route's answer comes back on that thread and still marks the stages' signal, which they hold
/// past the middleware.
#[tokio::test]
async fn an_answer_a_middleware_rebuilt_on_a_thread_of_its_own_keeps_its_submit_key_from_shared_caches() {
    let mut wrong = Vec::new();
    for hop in [Hop::Called, Hop::Polled] {
        for how in [Rebuilds::Fresh, Rebuilds::Replaced] {
            let label = format!("{hop:?} {how:?}");
            wrong.extend(rebuilt_keyed_answers_open_to_a_cdn(&label, how, || (RebuiltAnswer, how, OnAThread(hop))).await);
        }
    }
    assert!(wrong.is_empty(), "a keyed answer that came back on a middleware's own thread, open to a CDN: {wrong:#?}");
}

/// A middleware that holds a keyed answer from `next`, then answers a request of its own in
/// process (with stages of its own) whose handler panics, then waits a turn and makes a new
/// response of the keyed answer, without its extensions: that answer still goes out the browser's
/// alone. The nested request's panic and the turn take no mark away, nor leave one behind: a
/// `Public` answer with no key, answered next on the same thread through the same middleware, keeps
/// its lifetime.
#[tokio::test]
async fn a_keyed_answer_held_across_a_nested_request_that_panics_and_a_wait_stays_private() {
    use crate::route::get as typed;

    /// Answers `/panics` from the same router, waits a turn, then rebuilds the answer `next` gave.
    struct Nests(Arc<std::sync::OnceLock<Router>>);

    impl crate::Middleware for Nests {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            if req.uri().path() == "/panics" {
                return next.run(req).await;
            }
            let answer = next.run(req).await;
            let router = self.0.get().expect("the router").clone();
            let nested = router.oneshot(Request::builder().uri("/panics").body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(nested.status(), StatusCode::INTERNAL_SERVER_ERROR, "the nested request's handler panicked");
            tokio::task::yield_now().await;
            let (parts, body) = answer.into_parts();
            let mut res = crate::response::Response::new(body);
            *res.status_mut() = parts.status;
            *res.headers_mut() = parts.headers;
            res
        }
    }

    let minute = Duration::from_secs(60);
    let field = || crate::SubmitKey::field(KeyedWrite::FIELDS.submit).to_html();
    let routes = || {
        Routes::from(
            Table::new()
                .route("/keyed", typed(move || async move { Public::new(minute, field()) }).0)
                .route("/plain", typed(move || async move { Public::new(minute, "plain".to_string()) }).0)
                .route(
                    "/panics",
                    typed(move || async move {
                        if minute > Duration::ZERO {
                            panic!("the nested request's handler");
                        }
                        Public::new(minute, "never".to_string())
                    })
                    .0,
                ),
        )
    };
    for (app, kept) in [("the default store", None), ("none kept", Some(0))] {
        let slot = Arc::new(std::sync::OnceLock::new());
        let mut built = App::new(routes()).middleware(Nests(slot.clone()));
        if let Some(kept) = kept {
            built = built.kept_answers(kept);
        }
        let router = built.router();
        assert!(slot.set(router.clone()).is_ok());
        let (status, headers, body) = fetch(&router, "GET", "/keyed", &[]).await;
        assert_eq!(status, StatusCode::OK, "{app}");
        assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache", "{app}: {headers:?}");
        assert!(String::from_utf8_lossy(&body).contains("data-submit value="), "{app}");
        let (status, headers, _) = fetch(&router, "GET", "/plain", &[]).await;
        assert_eq!(status, StatusCode::OK, "{app}");
        assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60", "{app}: {headers:?}");
    }
}

/// Staged middleware that makes a new response of the one `next` gave, with its status, headers
/// and body and none of its extensions, and writes every caching header a CDN reads first on it.
struct RebuiltAnswer;

impl crate::Middleware for RebuiltAnswer {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let (parts, body) = next.run(req).await.into_parts();
        let mut res = crate::response::Response::new(body);
        *res.status_mut() = parts.status;
        *res.headers_mut() = parts.headers;
        for name in CDN_OVERRIDES {
            res.headers_mut().insert(name, HeaderValue::from_static("max-age=60"));
        }
        res
    }
}

/// Where [`OnAThread`] makes the rest of the chain's future: on the request's thread, polled on
/// its own (`Polled`), or on its own thread too (`Called`).
#[derive(Clone, Copy, Debug)]
enum Hop {
    Called,
    Polled,
}

/// Staged middleware that runs the rest of the chain on a scoped thread of its own and waits for
/// it there: a `Next` and the future it gives are `Send`, and need not be `'static` for a scoped
/// thread.
struct OnAThread(Hop);

impl crate::Middleware for OnAThread {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let runtime = tokio::runtime::Handle::current();
        let thread = std::thread::current().id();
        let (res, ran) = match self.0 {
            Hop::Called => std::thread::scope(|scope| {
                scope.spawn(|| (runtime.block_on(next.run(req)), std::thread::current().id())).join().unwrap()
            }),
            Hop::Polled => {
                let answer = next.run(req);
                std::thread::scope(|scope| {
                    scope.spawn(|| (runtime.block_on(answer), std::thread::current().id())).join().unwrap()
                })
            }
        };
        assert_ne!(ran, thread, "the route's answer came back on the middleware's thread");
        res
    }
}

/// The same typed handler takes State<Value> in both tables. Only the implementation used
/// with the actual router state can authorize a store. No handler or settlement runs here.
#[test]
fn only_framework_state_extraction_can_enable_the_kept_store() {
    use crate::extract::{FromRequestParts, State};

    #[derive(Clone)]
    struct Value;
    #[derive(Clone)]
    struct AppState;
    impl FromRequestParts<AppState> for State<Value> {
        type Rejection = std::convert::Infallible;

        async fn from_request_parts(_: &mut http::request::Parts, _: &AppState) -> std::result::Result<Self, Self::Rejection> {
            Ok(State(Value))
        }
    }

    async fn same(_: State<Value>) -> Public<&'static str> {
        Public::new(Duration::from_secs(60), "constant")
    }
    let built_in = Table::<Value>::new().route("/", crate::route::get(same).0);
    let app_impl = Table::<AppState>::new().route("/", crate::route::get(same).0);
    assert!(built_in.keeps(), "Corten extracts State<Value> from Value");
    assert!(!app_impl.keeps(), "a downstream implementation for AppState is not a store key");
}

/// A distinct signal carrying the scope's context, to test marks that were not made on the
/// stages' own signal without relying on a guessed page context.
fn different_signal(extensions: &http::Extensions) -> crate::Signal {
    let staged = extensions.get::<crate::Signal>().unwrap();
    crate::Signal::for_app(staged.shared().unwrap().clone(), staged.body_limit())
}

/// An extractor of the app's own that gives the rest of the request a signal of its own, as one
/// that rebuilds the request's extensions may (#2205).
struct SwapsSignal;

impl<S: Send + Sync> crate::extract::FromRequestParts<S> for SwapsSignal {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> Result<Self, Self::Rejection> {
        let signal = different_signal(&parts.extensions);
        parts.extensions.insert(signal);
        Ok(SwapsSignal)
    }
}

/// An extractor of the app's own that takes the request's signal away. A reader of the scope's
/// context then fails.
pub(super) struct DropsSignal;

impl<S: Send + Sync> crate::extract::FromRequestParts<S> for DropsSignal {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts.extensions.remove::<crate::Signal>();
        Ok(DropsSignal)
    }
}

/// [`DropsSignal`], for a request that, as one an app's own connection loop serves, carries the
/// client's address and a connection's value: a read of either after it has no signal to mark.
struct DropsSignalAtPeer;

impl<S: Send + Sync> crate::extract::FromRequestParts<S> for DropsSignalAtPeer {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts.extensions.remove::<crate::Signal>();
        parts.extensions.insert(crate::PeerAddr(std::net::SocketAddr::from(([192, 0, 2, 7], 4000))));
        parts.extensions.insert(crate::ConnectionInfo("cert".to_string()));
        Ok(DropsSignalAtPeer)
    }
}

/// #2205: a key drawn through a `Req` whose signal an extractor of the app's own replaced, or
/// that a handler made itself from the whole request with another signal, into text or
/// `Json<T>`, which no watch is around, still keeps the answer from shared caches: the end of the
/// chain gives the stages what each poll of the route marked on its thread, of whatever signal
/// (`signal::Custody`). So does a key a field drew with no request at all (`to_html`), and a
/// fragment rendered elsewhere that holds one, placed in the answer. A caller or a connection's
/// value read with the signal taken away makes the answer private. `Req`, `ClientIp` and
/// `ClientZone` fail instead of using defaults when the scope's context is gone.
/// A `Req` taken in a poll with another signal is tied to the stages', so marks made on it after
/// the poll, by work it was moved to (a spawned task, a blocking thread), reach them too. A route
/// with an extractor of the app's own that draws nothing keeps the lifetime, CDN headers and tag
/// a middleware wrote, as before #2205's first fix made every such route private. A locale
/// negotiated through a replaced signal still puts `Accept-Language` in the answer's `Vary`.
/// On a runtime with workers, so a spawned task runs on another thread than the route's poll.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn marks_made_through_a_replaced_signal_reach_the_stages() {
    let mut wrong = Vec::new();
    wrong.extend(replaced_signal_answers("rebuilt answer", true, || (WritesShared, RebuiltAnswer)).await);
    let label = "rebuilt request with a signal of its own";
    wrong.extend(replaced_signal_answers(label, true, || (WritesShared, RebuiltAnswer, Rebuilds::Replaced)).await);
    for hop in [Hop::Called, Hop::Polled] {
        for how in [Rebuilds::Fresh, Rebuilds::Replaced] {
            let label = format!("{hop:?}, {how:?} rebuilt request");
            wrong.extend(
                replaced_signal_answers(&label, matches!(how, Rebuilds::Replaced), || {
                    (WritesShared, RebuiltAnswer, how, OnAThread(hop))
                })
                .await,
            );
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Staged middleware that writes a shared `Cache-Control` and a tag on whatever `next` gave.
struct WritesShared;

impl crate::Middleware for WritesShared {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> Response {
        let mut res = next.run(req).await;
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=60"));
        res.headers_mut().insert(header::ETAG, HeaderValue::from_static("\"given\""));
        res.headers_mut().insert(header::LAST_MODIFIED, HeaderValue::from_static("Tue, 01 Dec 2026 00:00:00 GMT"));
        res
    }
}

/// #3106: the app's error page runs after the route, and its extractors see the request again,
/// so one of the app's own can replace or take away its signal there too. The error page's work
/// is polled in custody of the request's signal as a route's is (`signal::InCustody`): a key
/// drawn through a `Req` with a replacement carrying stage context, or a caller read after the
/// signal was replaced or taken, still keeps the error page from shared caches, though the page
/// wrote `public` caching itself. Dropping the context before taking `Req` uses the unshared
/// fallback. A locale negotiated in a task through a signal made in the poll
/// names `Accept-Language` in its `Vary`, behind a route and a cross-site refusal. One that reads
/// nothing keeps them all: an error page in place of a handler's own failure (here a `429`) can
/// reach a shared cache.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn marks_an_error_page_made_through_a_replaced_signal_reach_the_answer() {
    use crate::extract::FromRequestParts;

    /// Replaces or takes the error page's signal and reads who is asking, as its path says.
    struct Reads {
        key: bool,
        /// The request again with another signal made here, for a `Req` the page moves to a task:
        /// not the signal the page is drawn with, whose own `Vary` would name the language.
        moved: Option<http::request::Parts>,
    }

    impl<S: Send + Sync> FromRequestParts<S> for Reads {
        type Rejection = std::convert::Infallible;

        async fn from_request_parts(parts: &mut http::request::Parts, state: &S) -> Result<Self, Self::Rejection> {
            let path = parts.uri.path().to_owned();
            if path.contains("-caller-") {
                let staged = parts.extensions.remove::<crate::Signal>().unwrap();
                if path.ends_with("-swapped") {
                    parts.extensions.insert(crate::Signal::default());
                }
                let _ = <Caller<Viewer> as FromRequestParts<S>>::from_request_parts(parts, state).await;
                // The caller read made no mark on this signal directly. Let `Req` draw the page.
                parts.extensions.insert(staged);
            } else if path == "/busy-key-swapped" {
                let signal = different_signal(&parts.extensions);
                parts.extensions.insert(signal);
            } else if path == "/busy-key-dropped" {
                parts.extensions.remove::<crate::Signal>();
            }
            let moved = path.contains("-moved-").then(|| {
                let mut moved = parts.clone();
                let signal = different_signal(&moved.extensions);
                crate::signal::taken(&signal);
                moved.extensions.insert(signal);
                moved
            });
            Ok(Reads { key: path.contains("-key-"), moved })
        }
    }

    async fn shared_error_page(_: Failure, reads: Reads, req: Req) -> HtmlResult {
        // A `Req` made in a task negotiates the locale there. The replacement was tied by hand
        // in the error page's poll to exercise the tie machinery, not automatic tying.
        if let Some(mut moved) = reads.moved {
            tokio::spawn(async move {
                let other = <Req as FromRequestParts<()>>::from_request_parts(&mut moved, &()).await.unwrap();
                let t: WordsMsg = other.t();
                let _ = t.item_listings().to_string();
            })
            .await
            .unwrap();
        }
        let drawn = if reads.key {
            req.rendered(crate::SubmitKey::field(KeyedWrite::FIELDS.submit)).into_string()
        } else {
            String::new()
        };
        let mut res = req.test_page("Busy", html! { <p>{drawn}</p> })?;
        let headers = res.headers_mut();
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=60"));
        headers.insert(header::ETAG, HeaderValue::from_static("\"given\""));
        headers.insert(header::LAST_MODIFIED, HeaderValue::from_static("Tue, 01 Dec 2026 00:00:00 GMT"));
        for name in CDN_OVERRIDES {
            headers.insert(name, HeaderValue::from_static("max-age=60"));
        }
        Ok(res)
    }

    let keyed = ["/busy-key-swapped", "/busy-key-dropped"];
    let callers = ["/busy-caller-swapped", "/busy-caller-dropped"];
    // Shared, as it reads nothing; the moved one varies on the language its task negotiated.
    let quiet = ["/busy-quiet", "/busy-moved-swapped"];
    let mut routes = Table::new();
    for path in keyed.into_iter().chain(callers).chain(quiet) {
        routes = routes.route(path, get(|| async { StatusCode::TOO_MANY_REQUESTS }));
    }
    let router = App::new(Routes::from(routes)).error_page(shared_error_page, ()).router();
    let asks = [("accept", "text/html"), ("cookie", "viewer=ann"), ("if-none-match", "\"other\"")];
    let mut wrong = Vec::new();
    for path in keyed.into_iter().chain(callers).chain(quiet) {
        let (status, headers, body) = fetch(&router, "GET", path, &asks).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{path}");
        let cdn: Vec<_> = CDN_OVERRIDES.into_iter().filter(|name| headers.contains_key(*name)).collect();
        let validators: Vec<_> =
            [header::ETAG, header::LAST_MODIFIED].into_iter().filter(|name| headers.contains_key(name)).collect();
        let control = headers[header::CACHE_CONTROL].to_str().unwrap_or_default().to_owned();
        if keyed.contains(&path) {
            let text = String::from_utf8_lossy(&body);
            if path == "/busy-key-dropped" {
                assert!(text.starts_with("The page could not be shown."), "{path}: {text}");
            } else {
                assert!(text.contains("data-submit value="), "{path}");
            }
            if control != "private, no-cache" || !cdn.is_empty() || !validators.is_empty() {
                wrong.push(format!("{path}: {control:?} with {cdn:?} and {validators:?}"));
            }
        } else if callers.contains(&path) {
            if !control.starts_with("private") || !cdn.is_empty() {
                wrong.push(format!("{path}: {control:?} with {cdn:?}"));
            }
        } else if control != "public, max-age=60" || cdn.len() != CDN_OVERRIDES.len() || validators.len() != 2 {
            wrong.push(format!("{path}: made private with nothing read: {headers:?}"));
        }
        let language = vary_names(&headers).iter().any(|name| name == "accept-language");
        if language != (path == "/busy-moved-swapped") {
            wrong.push(format!("{path}: Vary {:?}", vary_names(&headers)));
        }
    }
    // The same error page for a write refused as cross-site, before any route: the app reads its
    // marks as it settles the refusal, so the error page's custody gathers what is tied to it.
    let refused = Request::post("/cross-moved-swapped")
        .header("sec-fetch-site", "cross-site")
        .header(header::ACCEPT, "text/html")
        .body(Body::empty())
        .unwrap();
    let res = router.clone().oneshot(refused).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    if !vary_names(res.headers()).iter().any(|name| name == "accept-language") {
        wrong.push(format!("cross-site refusal: Vary {:?}", vary_names(res.headers())));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What [`marks_made_through_a_replaced_signal_reach_the_stages`] finds wrong behind `steps()`.
async fn replaced_signal_answers<M: crate::Middleware>(label: &str, has_context: bool, steps: impl Fn() -> M) -> Vec<String> {
    use crate::extract::{FromRequestParts, OptionalFromRequestParts};
    use crate::route::get as typed;

    struct MaybeInput;
    impl<S: Sync> OptionalFromRequestParts<S> for MaybeInput {
        type Rejection = std::convert::Infallible;

        async fn from_request_parts(_: &mut http::request::Parts, _: &S) -> Result<Option<Self>, Self::Rejection> {
            Ok(None)
        }
    }

    let minute = Duration::from_secs(60);
    let field = || crate::SubmitKey::field(KeyedWrite::FIELDS.submit);
    let words = |req: Req| {
        let t: WordsMsg = req.t();
        t.item_listings().to_string()
    };
    let routes = Table::new()
        // The request's own signal: keyed before #2205 too, which then kept its `Last-Modified`.
        .route("/rendered", typed(move |req: Req| async move { req.rendered(field()).into_string() }).0)
        .route("/swapped", typed(move |_: SwapsSignal, req: Req| async move { req.rendered(field()).into_string() }).0)
        .route("/dropped", typed(move |_: DropsSignal, req: Req| async move { req.rendered(field()).into_string() }).0)
        .route(
            "/handler-body",
            typed(move |req: Request| async move {
                let (mut parts, _) = req.into_parts();
                let signal = different_signal(&parts.extensions);
                parts.extensions.insert(signal);
                let req = <Req as FromRequestParts<()>>::from_request_parts(&mut parts, &()).await.unwrap();
                req.rendered(field()).into_string()
            })
            .0,
        )
        .route("/to-html", typed(move |_: Device| async move { field().to_html() }).0)
        // Rendered on a thread of its own, with no request, and placed in the answer here.
        .route(
            "/fragment",
            typed(move || async move {
                let rendered = std::thread::spawn(move || crate::Rendered::new(field())).join().unwrap();
                let mut out = String::new();
                crate::Render::render(&rendered, &mut out);
                out
            })
            .0,
        )
        // Work the handler moves its `Req` to, after an extractor replaced its signal.
        .route(
            "/spawn-swapped",
            typed(move |_: SwapsSignal, req: Req| async move {
                tokio::spawn(async move { req.rendered(field()).into_string() }).await.unwrap()
            })
            .0,
        )
        .route(
            "/blocking-swapped",
            typed(move |_: SwapsSignal, req: Req| async move {
                tokio::task::spawn_blocking(move || req.rendered(field()).into_string()).await.unwrap()
            })
            .0,
        )
        // #3106: a `Req` is made after the request's parts move to a task. Both rows tie the
        // context-bearing replacement by hand before moving the parts: they exercise the tie
        // machinery, not automatic tying.
        .route(
            "/spawn-request",
            typed(move |req: Request| async move {
                let (mut parts, _) = req.into_parts();
                let signal = different_signal(&parts.extensions);
                crate::signal::taken(&signal);
                parts.extensions.insert(signal);
                tokio::spawn(async move {
                    let req = <Req as FromRequestParts<()>>::from_request_parts(&mut parts, &()).await.unwrap();
                    req.rendered(field()).into_string()
                })
                .await
                .unwrap()
            })
            .0,
        )
        .route(
            "/blocking-request-swapped",
            typed(move |_: SwapsSignal, req: Request| async move {
                let (mut parts, _) = req.into_parts();
                crate::signal::taken(parts.extensions.get::<crate::Signal>().unwrap());
                let runtime = tokio::runtime::Handle::current();
                tokio::task::spawn_blocking(move || {
                    let req = runtime.block_on(<Req as FromRequestParts<()>>::from_request_parts(&mut parts, &())).unwrap();
                    req.rendered(field()).into_string()
                })
                .await
                .unwrap()
            })
            .0,
        )
        // #3106: a fragment rendered in a task with a `Req` moved there and placed in the answer
        // here, as the guide says to rather than place a field's `to_html()` text made there.
        .route(
            "/spawned-rendered",
            typed(move |req: Req| async move {
                let rendered = tokio::spawn(async move { req.rendered(field()) }).await.unwrap();
                let mut out = String::new();
                crate::Render::render(&rendered, &mut out);
                out
            })
            .0,
        )
        // #3106: the request as the handler was given it, moved to a task where who is asking is
        // read, or a `Req` is made and negotiates the locale. If middleware rebuilt the request
        // without a signal, the caller still marks it but extracting the `Req` fails.
        .route(
            "/moved-caller",
            typed(|req: Request| async move {
                let (mut parts, _) = req.into_parts();
                tokio::spawn(async move {
                    let found = <Caller<Viewer> as FromRequestParts<()>>::from_request_parts(&mut parts, &()).await;
                    found.map_or("nobody", |Caller(Viewer(name))| name)
                })
                .await
                .unwrap()
            })
            .0,
        )
        .route(
            "/moved-language",
            get(move |req: Request| async move {
                let (mut parts, _) = req.into_parts();
                tokio::spawn(async move {
                    let req = <Req as FromRequestParts<()>>::from_request_parts(&mut parts, &()).await?;
                    Ok::<_, Response>(words(req))
                })
                .await
                .unwrap()
            }),
        )
        // #3106: who is asking, read in a task. `Signal::default()` ties itself in the handler's
        // poll; the blocking row ties the extractor's replacement by hand to exercise the tie
        // machinery, not automatic tying.
        .route(
            "/caller-spawned",
            typed(|req: Request| async move {
                let (mut parts, _) = req.into_parts();
                parts.extensions.insert(crate::Signal::default());
                tokio::spawn(async move {
                    let found = <Caller<Viewer> as FromRequestParts<()>>::from_request_parts(&mut parts, &()).await;
                    found.map_or("nobody", |Caller(Viewer(name))| name)
                })
                .await
                .unwrap()
            })
            .0,
        )
        .route(
            "/caller-blocking-swapped",
            typed(|_: SwapsSignal, req: Request| async move {
                let (mut parts, _) = req.into_parts();
                crate::signal::taken(parts.extensions.get::<crate::Signal>().unwrap());
                let runtime = tokio::runtime::Handle::current();
                tokio::task::spawn_blocking(move || {
                    let found = runtime.block_on(<Caller<Viewer> as FromRequestParts<()>>::from_request_parts(&mut parts, &()));
                    found.map_or("nobody", |Caller(Viewer(name))| name)
                })
                .await
                .unwrap()
            })
            .0,
        )
        // Who is asking, read with no signal to mark.
        .route("/caller-dropped", typed(|_: DropsSignal, _: Caller<Viewer>| async { "caller" }).0)
        .route("/ip-dropped", typed(|_: DropsSignalAtPeer, _: crate::ClientIp| async { "address" }).0)
        .route("/connection-dropped", typed(|_: DropsSignalAtPeer, _: crate::ConnectionInfo<String>| async { "cert" }).0)
        .route("/zone-dropped", typed(|_: DropsSignal, _: Option<crate::ClientZone>| async { "zone" }).0)
        .route("/swapped-quiet", typed(|_: SwapsSignal, _: Req| async { "quiet" }).0)
        .route("/device", typed(move |_: Device| async move { Public::new(minute, "device") }).0)
        .route("/optional", typed(|_: Option<MaybeInput>| async { "optional" }).0)
        .route("/any", crate::router::any(|_: Device| async { "any method" }))
        .route(
            "/language",
            typed(|_: SwapsSignal, req: Req| async move {
                let t: WordsMsg = req.t();
                t.item_listings().to_string()
            })
            .0,
        )
        .route("/language-dropped", typed(move |_: DropsSignal, req: Req| async move { words(req) }).0)
        .route(
            "/language-spawned",
            typed(move |_: SwapsSignal, req: Req| async move { tokio::spawn(async move { words(req) }).await.unwrap() }).0,
        );
    #[cfg(feature = "json")]
    let routes = routes.route(
        "/swapped-json",
        typed(move |_: SwapsSignal, req: Req| async move { Json(req.rendered(field()).into_string()) }).0,
    );
    let mut keyed = vec![
        "/rendered",
        "/swapped",
        "/handler-body",
        "/to-html",
        "/fragment",
        "/spawn-swapped",
        "/blocking-swapped",
        "/spawn-request",
        "/blocking-request-swapped",
        "/spawned-rendered",
    ];
    if cfg!(feature = "json") {
        keyed.push("/swapped-json");
    }
    let router = App::new(Routes::from(routes)).middleware(steps()).router();
    let asks = [("if-none-match", "\"other\""), ("accept-language", "fr"), ("viewer", "ann")];
    let mut wrong = Vec::new();
    for path in &keyed {
        if !has_context && !matches!(*path, "/to-html" | "/fragment") {
            continue;
        }
        let (status, headers, body) = fetch(&router, "GET", path, &asks).await;
        assert_eq!(status, StatusCode::OK, "{label}: {path}");
        assert!(String::from_utf8_lossy(&body).contains("data-submit value="), "{label}: {path}");
        if headers[header::CACHE_CONTROL] != "private, no-cache" {
            wrong.push(format!("{label}: {path}: Cache-Control {:?}", headers[header::CACHE_CONTROL]));
        }
        for name in [header::ETAG, header::LAST_MODIFIED] {
            if headers.contains_key(&name) {
                wrong.push(format!("{label}: {path}: kept {name}"));
            }
        }
        let kept: Vec<_> = CDN_OVERRIDES.into_iter().filter(|name| headers.contains_key(*name)).collect();
        if !kept.is_empty() {
            wrong.push(format!("{label}: {path}: kept {kept:?}"));
        }
    }
    for path in ["/dropped", "/ip-dropped", "/language-dropped", "/zone-dropped"] {
        let (status, _, _) = fetch(&router, "GET", path, &asks).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{label}: {path}");
    }
    for path in ["/caller-dropped", "/connection-dropped", "/caller-spawned", "/caller-blocking-swapped", "/moved-caller"] {
        if !has_context && path == "/caller-blocking-swapped" {
            continue;
        }
        let (status, headers, _) = fetch(&router, "GET", path, &asks).await;
        assert_eq!(status, StatusCode::OK, "{label}: {path}");
        if !headers[header::CACHE_CONTROL].to_str().unwrap_or_default().starts_with("private") {
            wrong.push(format!("{label}: {path}: Cache-Control {:?}", headers[header::CACHE_CONTROL]));
        }
        let kept: Vec<_> = CDN_OVERRIDES.into_iter().filter(|name| headers.contains_key(*name)).collect();
        if !kept.is_empty() {
            wrong.push(format!("{label}: {path}: kept {kept:?}"));
        }
    }
    let languages = ["/language", "/language-spawned", "/moved-language"];
    for path in ["/swapped-quiet", "/device", "/optional", "/any", "/language", "/language-spawned", "/moved-language"] {
        if !has_context && path == "/moved-language" {
            let (status, _, _) = fetch(&router, "GET", path, &asks).await;
            assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{label}: {path}");
            continue;
        }
        if !has_context && (path == "/swapped-quiet" || languages.contains(&path)) {
            continue;
        }
        let (status, headers, _) = fetch(&router, "GET", path, &asks).await;
        assert_eq!(status, StatusCode::OK, "{label}: {path}");
        let validators = headers.contains_key(header::ETAG) && headers.contains_key(header::LAST_MODIFIED);
        if headers[header::CACHE_CONTROL] != "public, max-age=60" || !validators {
            wrong.push(format!("{label}: {path}: made private with nothing drawn: {headers:?}"));
        }
        if !CDN_OVERRIDES.iter().all(|name| headers.contains_key(*name)) {
            wrong.push(format!("{label}: {path}: lost the CDN headers with nothing drawn"));
        }
        let language = vary_names(&headers).iter().any(|name| name == "accept-language");
        if language != languages.contains(&path) {
            wrong.push(format!("{label}: {path}: Vary {:?}", vary_names(&headers)));
        }
    }
    wrong
}

/// The keyed answers `steps()`'s middleware sends open to a CDN (`private, no-cache` is the only
/// right `Cache-Control`; no CDN caching header the middleware wrote, no tag), for `/text`, a
/// `Public` text whose handler drew a form's new submit key, `/page`, a `Public` page with such
/// a form, and `/rendered-text` and `/rendered-json`, text and `Json<T>`, which no watch is
/// around, with a key made with `req.rendered`, which marks the signal of the request the route
/// was given, with the default store and with none kept. `/plain`, with no key, must keep its
/// lifetime, those headers and its tag.
async fn rebuilt_keyed_answers_open_to_a_cdn<M: crate::Middleware>(
    label: &str,
    how: Rebuilds,
    steps: impl Fn() -> M,
) -> Vec<String> {
    use crate::route::get as typed;

    let minute = Duration::from_secs(60);
    let field = || crate::SubmitKey::field(KeyedWrite::FIELDS.submit);
    let filler = || "keyed ".repeat(200);
    let routes = || {
        let routes = Table::new()
            .route("/text", typed(move || async move { Public::new(minute, format!("{}{}", field().to_html(), filler())) }).0)
            .route(
                "/page",
                typed(move |req: Req| async move {
                    let form = html! {
                        <form method="post">
                            {field()}
                            <p>{filler()}</p>
                        </form>
                    };
                    Public::new(minute, req.test_page_for("Keyed", form))
                })
                .0,
            )
            .route("/plain", typed(move || async move { Public::new(minute, filler()) }).0)
            .route(
                "/rendered-text",
                typed(move |req: Req| async move { format!("{}{}", req.rendered(field()).into_string(), filler()) }).0,
            );
        #[cfg(feature = "json")]
        let routes = routes.route(
            "/rendered-json",
            typed(move |req: Req| async move { Json(format!("{}{}", req.rendered(field()).into_string(), filler())) }).0,
        );
        Routes::from(routes)
    };
    let keyed: &[&str] = if cfg!(feature = "json") {
        &["/text", "/page", "/rendered-text", "/rendered-json"]
    } else {
        &["/text", "/page", "/rendered-text"]
    };
    // A tag is made for a request that names one.
    let asks = [("if-none-match", "\"other\"")];
    let mut wrong = Vec::new();
    for (app, router) in [
        ("the default store", App::new(routes()).middleware(steps()).router()),
        ("none kept", App::new(routes()).kept_answers(0).middleware(steps()).router()),
    ] {
        for path in keyed {
            let (status, headers, body) = fetch(&router, "GET", path, &asks).await;
            if matches!(how, Rebuilds::Fresh) && *path != "/text" {
                assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{label} {app}: {path} lost its page context");
                continue;
            }
            let (_, _, other) = fetch(&router, "GET", path, &asks).await;
            assert_eq!(status, StatusCode::OK, "{label} {app}: {path}");
            assert!(String::from_utf8_lossy(&body).contains("data-submit value=") && body != other, "{label} {app}: {path}");
            if headers[header::CACHE_CONTROL] != "private, no-cache" {
                wrong.push(format!("{label} {app}: {path}: Cache-Control {:?}", headers[header::CACHE_CONTROL]));
            }
            let kept: Vec<_> = CDN_OVERRIDES.into_iter().filter(|name| headers.contains_key(*name)).collect();
            if !kept.is_empty() {
                wrong.push(format!("{label} {app}: {path}: still sends {kept:?}"));
            }
            if headers.contains_key(header::ETAG) {
                wrong.push(format!("{label} {app}: {path}: still sends its tag"));
            }
        }
        let (status, headers, _) = fetch(&router, "GET", "/plain", &asks).await;
        assert_eq!(status, StatusCode::OK, "{label} {app}");
        assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60", "{label} {app}");
        assert!(headers.contains_key(header::ETAG), "{label} {app}: {headers:?}");
        for cdn in CDN_OVERRIDES {
            assert_eq!(headers[cdn], "max-age=60", "{label} {app}: the middleware's {cdn}");
        }
    }
    wrong
}

/// `NoStore` is watched as the answer it holds is: around an answer type of the app's own that
/// is `Public` on one branch, a relay that kept the upstream's `Surrogate-Control` drew a form's
/// new submit key, and goes out `private, no-store` without that header, which `no-store` does not
/// replace, rather than with the CDN still told to keep it, and without the upstream's tag. With no
/// key it goes out `private, no-store` without that header too, as every `NoStore` answer does, and
/// keeps its tag: only the watch takes the tag away.
#[tokio::test]
async fn a_no_store_answer_that_holds_a_public_one_whose_handler_drew_a_submit_key_keeps_no_cdn_header() {
    use crate::answer::{AnyInputs, Format, NotAFeed};
    use crate::route::get as typed;

    enum Mixed {
        Mine(String),
        Shared(Public<crate::Relay>),
    }

    impl crate::response::IntoResponse for Mixed {
        fn into_response(self) -> crate::response::Response {
            match self {
                Mixed::Mine(mine) => mine.into_response(),
                Mixed::Shared(shared) => shared.into_response(),
            }
        }
    }

    impl crate::Answer for Mixed {
        const FORMAT: Format = Format::Html;
        type Inputs = AnyInputs;
        type Rows = NotAFeed;
        type Kind = AnyAnswer;
    }

    let minute = Duration::from_secs(60);
    let relay = move |body: String| {
        let mut headers = HeaderMap::new();
        headers.insert("surrogate-control", HeaderValue::from_static("max-age=3600"));
        headers.insert(header::ETAG, HeaderValue::from_static("\"upstream\""));
        Public::new(minute, crate::Relay::new(StatusCode::OK, headers, Body::from(body)))
    };
    let field = || crate::SubmitKey::field(KeyedWrite::FIELDS.submit).to_html();
    let routes = || {
        Routes::from(
            Table::new()
                .route("/keyed", typed(move || async move { NoStore(Mixed::Shared(relay(field()))) }).0)
                .route("/plain", typed(move || async move { NoStore(Mixed::Shared(relay("plain".into()))) }).0)
                .route("/mine", typed(move || async move { NoStore(Mixed::Mine("mine".into())) }).0),
        )
    };
    for (app, router) in
        [("the default store", App::new(routes()).router()), ("corten dev", App::new(routes()).dev(true).router())]
    {
        let (status, headers, body) = fetch(&router, "GET", "/keyed", &[]).await;
        assert_eq!(status, StatusCode::OK, "{app}");
        assert_eq!(headers[header::CACHE_CONTROL], "private, no-store", "{app}: {headers:?}");
        for cdn in CDN_OVERRIDES {
            assert!(!headers.contains_key(cdn), "{app}: {headers:?}");
        }
        assert!(!headers.contains_key(header::ETAG), "{app}: {headers:?}");
        assert!(String::from_utf8_lossy(&body).contains("data-submit value="), "{app}");
        for path in ["/plain", "/mine"] {
            let (status, headers, _) = fetch(&router, "GET", path, &[]).await;
            assert_eq!(
                (status, &headers[header::CACHE_CONTROL]),
                (StatusCode::OK, &HeaderValue::from_static("private, no-store")),
                "{app}: {path}"
            );
            for cdn in CDN_OVERRIDES {
                assert!(!headers.contains_key(cdn), "{app}: {path}: {headers:?}");
            }
        }
        let (_, headers, _) = fetch(&router, "GET", "/plain", &[]).await;
        assert_eq!(headers[header::ETAG], "\"upstream\"", "{app}: {headers:?}");
    }
}

/// An answer whose handler drew a form's new submit key goes out without a tag, not only without
/// the one Corten would make: one the app gave it (`Public::header`) or one a relayed upstream
/// sent names a body whose key a browser may already have sent. A `Public` answer without a key
/// keeps the tag it was given.
#[tokio::test]
async fn an_answer_whose_handler_drew_a_submit_key_keeps_no_tag_it_was_given() {
    use crate::route::get as typed;

    struct ETag;
    impl crate::answer::Header for ETag {
        const NAME: &'static str = "etag";
    }

    let minute = Duration::from_secs(60);
    let tagged = || HeaderValue::from_static("\"given\"");
    let relay = move |body: String| {
        let mut headers = HeaderMap::new();
        headers.insert(header::ETAG, tagged());
        Public::new(minute, crate::Relay::new(StatusCode::OK, headers, Body::from(body)))
    };
    let field = || crate::SubmitKey::field(KeyedWrite::FIELDS.submit).to_html();
    let routes = || {
        Routes::from(
            Table::new()
                .route("/text", typed(move || async move { Public::new(minute, field()).header::<ETag>(tagged()) }).0)
                .route("/relay", typed(move || async move { relay(field()) }).0)
                .route(
                    "/plain-text",
                    typed(move || async move { Public::new(minute, "plain".to_string()).header::<ETag>(tagged()) }).0,
                )
                .route("/plain-relay", typed(move || async move { relay("plain".into()) }).0),
        )
    };
    for (app, router) in
        [("the default store", App::new(routes()).router()), ("corten dev", App::new(routes()).dev(true).router())]
    {
        for path in ["/text", "/relay"] {
            // A browser revalidating the copy it was given asks with that copy's tag.
            for asked in [&[][..], &[("if-none-match", "\"given\"")][..]] {
                let (status, headers, body) = fetch(&router, "GET", path, asked).await;
                assert_eq!(status, StatusCode::OK, "{app}: {path}: {asked:?}");
                assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache", "{app}: {path}: {headers:?}");
                assert!(!headers.contains_key(header::ETAG), "{app}: {path}: {headers:?}");
                assert!(String::from_utf8_lossy(&body).contains("data-submit value="), "{app}: {path}");
            }
        }
        for path in ["/plain-text", "/plain-relay"] {
            let (status, headers, _) = fetch(&router, "GET", path, &[]).await;
            assert_eq!(status, StatusCode::OK, "{app}: {path}");
            assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60", "{app}: {path}");
            assert_eq!(headers[header::ETAG], "\"given\"", "{app}: {path}");
        }
    }
}

/// A middleware may make a new response of the one its `next` gave, with that one's status,
/// headers and body and nothing else (its extensions gone). That takes no mark away: an answer
/// whose handler or page drew a form's new submit key is still the browser's alone, without the
/// CDN caching headers the middleware wrote and without a tag, whatever the app keeps; one with no
/// key keeps its lifetime, those headers and its tag.
#[tokio::test]
async fn an_answer_a_middleware_rebuilt_keeps_a_submit_key_its_handler_drew_from_shared_caches() {
    use crate::route::get as typed;

    struct Rebuilt;

    impl crate::Middleware for Rebuilt {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let (parts, body) = next.run(req).await.into_parts();
            let mut res = crate::response::Response::new(body);
            *res.status_mut() = parts.status;
            *res.headers_mut() = parts.headers;
            for name in CDN_OVERRIDES {
                res.headers_mut().insert(name, HeaderValue::from_static("max-age=60"));
            }
            res
        }
    }

    let minute = Duration::from_secs(60);
    let field = || crate::SubmitKey::field(KeyedWrite::FIELDS.submit);
    let filler = || "keyed ".repeat(200);
    let routes = || {
        Routes::from(
            Table::new()
                .route("/text", typed(move || async move { Public::new(minute, format!("{}{}", field().to_html(), filler())) }).0)
                .route(
                    "/page",
                    typed(move |req: Req| async move {
                        let form = html! {
                            <form method="post">
                                {field()}
                                <p>{filler()}</p>
                            </form>
                        };
                        Public::new(minute, req.test_page_for("Keyed", form))
                    })
                    .0,
                )
                .route(
                    "/default-page",
                    typed(move |req: Req| async move { req.test_page("Keyed", html! { <form method="post">{field()}</form> }) })
                        .0,
                )
                .route("/plain", typed(move || async move { Public::new(minute, filler()) }).0),
        )
    };
    // A tag is made for a request that names one.
    let asks = [("if-none-match", "\"other\"")];
    for (app, router) in [
        ("the default store", App::new(routes()).middleware(Rebuilt).router()),
        ("none kept", App::new(routes()).kept_answers(0).middleware(Rebuilt).router()),
    ] {
        for path in ["/text", "/page", "/default-page"] {
            let (status, headers, body) = fetch(&router, "GET", path, &asks).await;
            let (_, _, other) = fetch(&router, "GET", path, &asks).await;
            assert_eq!(status, StatusCode::OK, "{app}: {path}");
            assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache", "{app}: {path}: {headers:?}");
            for cdn in CDN_OVERRIDES {
                assert!(!headers.contains_key(cdn), "{app}: {path}: {headers:?}");
            }
            assert!(!headers.contains_key(header::ETAG), "{app}: {path}: {headers:?}");
            assert!(String::from_utf8_lossy(&body).contains("data-submit value=") && body != other, "{app}: {path}");
        }
        let (status, headers, _) = fetch(&router, "GET", "/plain", &asks).await;
        assert_eq!(status, StatusCode::OK, "{app}");
        assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60", "{app}");
        assert!(headers.contains_key(header::ETAG), "{app}: {headers:?}");
        for cdn in CDN_OVERRIDES {
            assert_eq!(headers[cdn], "max-age=60", "{app}: the middleware's {cdn}");
        }
    }
}

/// Staged middleware that marks every answer for a CDN: each caching header a CDN reads before
/// `Cache-Control` says `public, max-age=60`, and the others a CDN reads say `x`. It reads the
/// caller when the request names one (`viewer`).
struct CdnWrites;

impl crate::Middleware for CdnWrites {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let (parts, body) = req.into_parts();
        if parts.headers.contains_key("viewer") {
            let _ = Caller::<Viewer>::find(&parts, &()).await;
        }
        let mut res = next.run(Request::from_parts(parts, body)).await;
        let headers = res.headers_mut();
        for name in CDN_OVERRIDES {
            headers.insert(name, HeaderValue::from_static("public, max-age=60"));
        }
        for name in CDN_OTHERS {
            headers.insert(name, HeaderValue::from_static("x"));
        }
        res
    }
}

/// `uri`'s answer through `router`, asked with `asked`: its headers, after checking it is a `200`.
async fn answered(router: &Router, uri: &str, asked: &[(&'static str, &'static str)]) -> http::HeaderMap {
    let mut req = Request::get(uri);
    for (name, value) in asked {
        req = req.header(*name, *value);
    }
    let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK, "{uri} {asked:?}");
    res.headers().clone()
}

/// What is wrong with an answer Corten should have kept from every shared cache: a `Cache-Control`
/// other than `cache`, any caching header a CDN reads first, or a missing header a CDN reads for
/// something else.
pub(super) fn kept_from_cdns(headers: &http::HeaderMap, cache: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    if headers[header::CACHE_CONTROL] != cache {
        wrong.push(format!("Cache-Control {:?}, not {cache:?}", headers[header::CACHE_CONTROL]));
    }
    let kept: Vec<_> = CDN_OVERRIDES.into_iter().filter(|name| headers.contains_key(*name)).collect();
    if !kept.is_empty() {
        wrong.push(format!("still sends {kept:?}"));
    }
    for other in CDN_OTHERS {
        if headers.get(other).is_none_or(|value| value != "x") {
            wrong.push(format!("lost {other}"));
        }
    }
    wrong
}

/// An answer Corten makes private because it is personal (it sets a cookie, carries the request's
/// nonce, or answers a request whose middleware read a caller or that carried credentials) also
/// loses the caching headers a CDN reads before `Cache-Control`, which staged middleware wrote:
/// a CDN that obeys them would otherwise keep one visitor's answer and give it to the next. Other
/// headers a CDN reads stay, and an answer that stays shared keeps what the middleware wrote.
#[tokio::test]
async fn a_personal_answer_made_private_keeps_no_cdn_caching_header() {
    let minute = std::time::Duration::from_secs(60);
    let home = || html! { <p>"home"</p> };
    let routes = Table::new()
        .route("/", get(move |req: Req| async move { Public::new(minute, req.test_page_for("Home", home())) }))
        .route(
            "/cookie",
            get(move |req: Req| async move {
                Ok::<_, Error>((Cache::public(minute), [(header::SET_COOKIE, "seen=1")], req.test_page("Home", home())?))
            }),
        )
        .route("/nonce", get(inline_page));
    let router = App::new(Routes::from(routes)).middleware(CdnWrites).router();
    let get = |uri: &'static str, asked: &'static [(&'static str, &'static str)]| {
        let router = router.clone();
        async move {
            let mut req = Request::get(uri);
            for (name, value) in asked {
                req = req.header(*name, *value);
            }
            let res = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK, "{uri} {asked:?}");
            res.headers().clone()
        }
    };
    let mut left = Vec::new();
    for (uri, asked, why) in [
        ("/cookie", &[][..], "it sets a cookie"),
        ("/nonce", &[], "it carries the nonce"),
        ("/", &[("viewer", "ann")], "a middleware read a caller"),
        ("/", &[("cookie", "session=abc")], "a request with a cookie"),
        ("/", &[("authorization", "Bearer t")], "a request with credentials"),
    ] {
        let headers = get(uri, asked).await;
        assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache", "{why}");
        let kept: Vec<_> = CDN_OVERRIDES.into_iter().filter(|name| headers.contains_key(*name)).collect();
        if !kept.is_empty() {
            left.push(format!("{why}: {kept:?}"));
        }
        for other in CDN_OTHERS {
            assert_eq!(headers[other], "x", "{why}: {other}");
        }
    }
    assert!(left.is_empty(), "made private, and still sent to a CDN as shared: {left:#?}");
    let headers = get("/", &[]).await;
    assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60");
    for name in CDN_OVERRIDES {
        assert_eq!(headers[name], "public, max-age=60", "a shared answer keeps the middleware's {name}");
    }
}

/// An answer Corten knows is personal (it sets a cookie, carries the request's nonce, or answers a
/// request whose middleware read a caller), and one `NoStore` keeps out of every cache, loses the
/// caching headers a CDN reads before `Cache-Control` whatever its own `Cache-Control` says: none
/// (the default), a plain `private`, or `no-store`. A CDN that obeys `CDN-Cache-Control` over
/// `Cache-Control` (RFC 9213) would otherwise keep one visitor's answer for the next. The same
/// answers to an anonymous request, with no such mark, keep what the middleware wrote.
#[tokio::test]
async fn a_personal_answer_keeps_no_cdn_caching_header_whatever_its_cache_control() {
    const COOKIE: (header::HeaderName, &str) = (header::SET_COOKIE, "seen=1");
    const PRIVATE: (header::HeaderName, &str) = (header::CACHE_CONTROL, "private, max-age=60");
    let home = || html! { <p>"home"</p> };
    let routes = Table::new()
        .route("/default", get(move |req: Req| async move { req.test_page("Home", home()) }))
        .route("/private", get(move |req: Req| async move { Ok::<_, Error>(([PRIVATE], req.test_page("Home", home())?)) }))
        .route("/no-store", get(move |req: Req| async move { NoStore(req.test_page("Home", home())) }))
        .route("/cookie", get(move |req: Req| async move { Ok::<_, Error>(([COOKIE], req.test_page("Home", home())?)) }))
        .route(
            "/cookie-private",
            get(move |req: Req| async move { Ok::<_, Error>(([COOKIE, PRIVATE], req.test_page("Home", home())?)) }),
        )
        .route(
            "/cookie-no-store",
            get(move |req: Req| async move { NoStore(req.test_page("Home", home()).map(|page| ([COOKIE], page))) }),
        )
        .route("/nonce", get(inline_default_page))
        .route("/nonce-private", get(|req: Req| async move { Ok::<_, Error>(([PRIVATE], inline_default_page(req).await?)) }))
        .route("/nonce-no-store", get(|req: Req| async move { NoStore(inline_default_page(req).await) }));
    let router = App::new(Routes::from(routes)).middleware(CdnWrites).router();
    let viewer: &[(&str, &str)] = &[("viewer", "ann")];
    let mut wrong = Vec::new();
    for (uri, asked, cache, why) in [
        ("/default", viewer, "private, no-cache", "the default, and a caller read"),
        ("/private", viewer, "private, max-age=60", "a plain private, and a caller read"),
        ("/no-store", &[][..], "private, no-store", "NoStore"),
        ("/no-store", viewer, "private, no-store", "NoStore, and a caller read"),
        ("/cookie", &[], "private, no-cache", "the default, and a cookie set"),
        ("/cookie-private", &[], "private, max-age=60", "a plain private, and a cookie set"),
        ("/cookie-no-store", &[], "private, no-store", "NoStore, and a cookie set"),
        ("/nonce", &[], "private, no-cache", "the default, and the nonce"),
        ("/nonce-private", &[], "private, max-age=60", "a plain private, and the nonce"),
        ("/nonce-no-store", &[], "private, no-store", "NoStore, and the nonce"),
    ] {
        let headers = answered(&router, uri, asked).await;
        for what in kept_from_cdns(&headers, cache) {
            wrong.push(format!("{why} ({uri}): {what}"));
        }
    }
    assert!(wrong.is_empty(), "a personal answer, still open to a CDN: {wrong:#?}");
    for (uri, cache) in [("/default", "private, no-cache"), ("/private", "private, max-age=60")] {
        let headers = answered(&router, uri, &[]).await;
        assert_eq!(headers[header::CACHE_CONTROL], cache, "{uri}");
        for name in CDN_OVERRIDES {
            assert_eq!(headers[name], "public, max-age=60", "{uri}: nothing marks it personal, so it keeps {name}");
        }
    }
}

/// A personal answer that says `no-store` without setting a cookie (it carries the request's nonce
/// or read a caller) goes out `private, no-store` with none of the caching headers a CDN reads
/// first, as a page that draws a submit key does: some CDNs keep an answer that says only
/// `no-store`, and none keeps a `private` one. A `must-understand` beside it is no exception. The
/// same header on an anonymous answer is the app's own.
#[tokio::test]
async fn a_personal_no_store_answer_goes_out_private_no_store() {
    const NO_STORE: (header::HeaderName, &str) = (header::CACHE_CONTROL, "no-store");
    const MUST_UNDERSTAND: (header::HeaderName, &str) = (header::CACHE_CONTROL, "must-understand, no-store");
    let home = || html! { <p>"home"</p> };
    let routes = Table::new()
        .route("/no-store", get(move |req: Req| async move { Ok::<_, Error>(([NO_STORE], req.test_page("Home", home())?)) }))
        .route(
            "/must-understand",
            get(move |req: Req| async move { Ok::<_, Error>(([MUST_UNDERSTAND], req.test_page("Home", home())?)) }),
        )
        .route("/nonce-no-store", get(|req: Req| async move { Ok::<_, Error>(([NO_STORE], inline_default_page(req).await?)) }))
        .route(
            "/nonce-must-understand",
            get(|req: Req| async move { Ok::<_, Error>(([MUST_UNDERSTAND], inline_default_page(req).await?)) }),
        );
    let router = App::new(Routes::from(routes)).middleware(CdnWrites).router();
    let viewer: &[(&str, &str)] = &[("viewer", "ann")];
    let mut wrong = Vec::new();
    for (uri, asked) in
        [("/no-store", viewer), ("/must-understand", viewer), ("/nonce-no-store", &[]), ("/nonce-must-understand", &[])]
    {
        let headers = answered(&router, uri, asked).await;
        assert!(!headers.contains_key(header::SET_COOKIE), "{uri}");
        for what in kept_from_cdns(&headers, "private, no-store") {
            wrong.push(format!("{uri} {asked:?}: {what}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(answered(&router, "/no-store", &[]).await[header::CACHE_CONTROL], "no-store", "anonymous: as written");
}

/// A `Public` page asked for as anything but its full document (a client navigation, a form
/// answer, a data client's JSON, the runtime's fetch of the page) is the browser's alone, and goes
/// out with none of the caching headers a CDN reads first: a CDN that obeys them would keep the
/// form it was asked for at the page's URL. The full document keeps what the middleware wrote.
#[tokio::test]
async fn a_public_page_in_a_partial_mode_keeps_no_cdn_caching_header() {
    let minute = std::time::Duration::from_secs(60);
    let routes = Table::new()
        .route("/", get(move |req: Req| async move { Public::new(minute, req.test_page_for("Home", html! { <p>"home"</p> })) }));
    let router = App::new(Routes::from(routes)).middleware(CdnWrites).router();
    let mut wrong = Vec::new();
    for asked in [
        &[("corten", "nav")][..],
        &[("corten", "action")],
        &[("accept", "application/json, text/html")],
        &[("corten", "page"), ("accept", "text/html")],
    ] {
        let headers = answered(&router, "/", asked).await;
        for what in kept_from_cdns(&headers, "private, max-age=60") {
            wrong.push(format!("{asked:?}: {what}"));
        }
    }
    assert!(wrong.is_empty(), "the browser's alone, still open to a CDN: {wrong:#?}");
    // A data client that takes no HTML is refused the page (#3525): its refusal is no CDN's either.
    let (status, headers) = asked_for(&router, "/", &[("accept", "application/json")]).await;
    assert_eq!(status, StatusCode::NOT_ACCEPTABLE);
    for name in CDN_OVERRIDES {
        assert!(!headers.contains_key(name), "{name}: {headers:?}");
    }
    let headers = answered(&router, "/", &[]).await;
    assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60");
    for name in CDN_OVERRIDES {
        assert_eq!(headers[name], "public, max-age=60", "the full document keeps the middleware's {name}");
    }
}

/// Staged middleware that rewrites every answer's `Cache-Control` after the route made it (takes it
/// out for `None`) and marks the answer for a CDN, as [`CdnWrites`] does.
pub(super) struct CdnRecaches(pub(super) Option<&'static str>);

impl crate::Middleware for CdnRecaches {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let mut res = next.run(req).await;
        let headers = res.headers_mut();
        match self.0 {
            Some(cache) => {
                headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
            }
            None => {
                headers.remove(header::CACHE_CONTROL);
            }
        }
        for name in CDN_OVERRIDES {
            headers.insert(name, HeaderValue::from_static("public, max-age=60"));
        }
        for name in CDN_OTHERS {
            headers.insert(name, HeaderValue::from_static("x"));
        }
        res
    }
}

/// What is wrong with the error page in place of a handler's own failure that [`CdnRecaches`]`(cache)`
/// wrote on: the page's own default and the middleware's CDN headers, except where that middleware
/// said `no-store`. The page is then `private, no-store` with none of them, since a CDN that reads
/// its own header first would keep the page in place of a failure that nothing may keep.
fn not_an_own_failure_s_page(headers: &HeaderMap, cache: Option<&str>) -> Vec<String> {
    if cache == Some("no-store") {
        return kept_from_cdns(headers, "private, no-store");
    }
    let mut wrong = Vec::new();
    if headers[header::CACHE_CONTROL] != "private, no-cache" {
        wrong.push(format!("Cache-Control {:?}", headers[header::CACHE_CONTROL]));
    }
    for name in CDN_OVERRIDES {
        if headers.get(name).is_none_or(|value| value != "public, max-age=60") {
            wrong.push(format!("lost {name}"));
        }
    }
    wrong
}

/// `uri`'s answer through `router`, asked with `asked`: its status and headers.
async fn asked_for(router: &Router, uri: &str, asked: &[(&'static str, &'static str)]) -> (StatusCode, http::HeaderMap) {
    let mut req = Request::get(uri);
    for (name, value) in asked {
        req = req.header(*name, *value);
    }
    let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    (res.status(), res.headers().clone())
}

/// A failure a `NoStore` handler returns is answered by the error page, which keeps the handler's
/// word: it goes out `private, no-store` with none of the caching headers a CDN reads first that
/// staged middleware wrote, though neither the handler nor the error page read a caller, set a
/// cookie or drew the nonce, and also for a request with credentials. A CDN that obeys
/// `CDN-Cache-Control` over `Cache-Control` (RFC 9213) would otherwise keep the page.
#[tokio::test]
async fn a_no_store_failure_s_error_page_keeps_no_cdn_caching_header() {
    let routes =
        Table::new().route("/code", get(|| async { NoStore(Err::<StatusCode, Error>(Error::status(StatusCode::BAD_REQUEST))) }));
    // The default error page, which reads no caller.
    let router = App::new(Routes::from(routes)).middleware(CdnWrites).router();
    let mut wrong = Vec::new();
    for asked in [
        &[("accept", "text/html")][..],
        &[("accept", "text/html"), ("cookie", "session=abc")],
        &[("accept", "text/html"), ("authorization", "Bearer t")],
        &[("corten", "nav")],
        &[("accept", "application/json")],
    ] {
        let (status, headers) = asked_for(&router, "/code", asked).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{asked:?}");
        assert!(!headers.contains_key(header::SET_COOKIE), "{asked:?}");
        for what in kept_from_cdns(&headers, "private, no-store") {
            wrong.push(format!("{asked:?}: {what}"));
        }
    }
    assert!(wrong.is_empty(), "a NoStore failure, open to a CDN: {wrong:#?}");
}

/// A `NoStore` answer goes out `private, no-store` wherever the cache rules see it, whatever a staged
/// middleware made of its `Cache-Control` (left, taken out, replaced with a shared one, a bare
/// `no-store`, or one beside `must-understand`), and with none of the caching headers a CDN reads
/// first: `NoStore` may be the only sign an answer is someone's (a one-time code before sign-in),
/// and some CDNs keep one that says only `no-store`. A JSON route's and a data client's too.
#[tokio::test]
async fn a_no_store_answer_goes_out_private_no_store_whatever_a_middleware_made_of_it() {
    let home = || html! { <p>"home"</p> };
    let routes = || {
        Table::new()
            .route("/statement", get(move |req: Req| async move { NoStore(req.test_page("Statement", home())) }))
            .route("/code", get(|| async { NoStore(Err::<StatusCode, Error>(Error::status(StatusCode::BAD_REQUEST))) }))
    };
    let mut wrong = Vec::new();
    let check = |wrong: &mut Vec<String>, what: String, headers: &http::HeaderMap, cdn: bool| {
        if headers[header::CACHE_CONTROL] != "private, no-store" {
            wrong.push(format!("{what}: Cache-Control {:?}", headers[header::CACHE_CONTROL]));
        }
        if cdn {
            for name in kept_from_cdns(headers, "private, no-store") {
                if !name.starts_with("Cache-Control") {
                    wrong.push(format!("{what}: {name}"));
                }
            }
        }
    };
    let asks: [&[(&str, &str)]; 5] = [
        &[],
        &[("cookie", "session=abc")],
        &[("corten", "nav")],
        &[("accept", "application/json")],
        &[("accept", "application/json, text/html")],
    ];
    // No middleware: the handler's own word.
    let router = App::new(Routes::from(routes())).router();
    for uri in ["/statement", "/code"] {
        for asked in asks {
            let (_, headers) = asked_for(&router, uri, asked).await;
            check(&mut wrong, format!("{uri} {asked:?}"), &headers, false);
        }
    }
    for cache in
        [None, Some("public, max-age=60"), Some("no-store"), Some("must-understand, no-store"), Some("private, max-age=60")]
    {
        let router = App::new(Routes::from(routes())).middleware(CdnRecaches(cache)).router();
        for uri in ["/statement", "/code"] {
            for asked in asks {
                let (_, headers) = asked_for(&router, uri, asked).await;
                check(&mut wrong, format!("{cache:?} {uri} {asked:?}"), &headers, true);
            }
        }
    }
    // A route that says `no_store`, and its refusal.
    let router = App::new(no_store_url::router()).router();
    for uri in ["/slips/7", "/slips/x"] {
        for asked in asks {
            let (_, headers) = asked_for(&router, uri, asked).await;
            check(&mut wrong, format!("no_store {uri} {asked:?}"), &headers, false);
        }
    }
    assert!(wrong.is_empty(), "NoStore, but not private, no-store: {wrong:#?}");
}

/// The ordinary typed policy skips the reader without changing the marks an inline relay needs.
/// Other field shapes must still honor a bare compression opt-out, even on a later line.
#[tokio::test]
async fn typed_no_store_replaces_directives_without_changing_the_rest_of_the_answer() {
    use crate::cache::{Personal, Seen, Typed, Unrepeatable};

    for (credentials, caller, nonce, cookie, marked, keyed, signal, personal) in [
        (false, false, false, None, false, false, false, false),
        (true, false, false, None, false, false, false, true),
        (false, true, false, None, false, false, false, true),
        (false, false, true, None, false, false, false, true),
        (false, false, false, Some("viewer=ann"), false, false, false, true),
        (false, false, false, Some("corten-notice=; Max-Age=0"), false, false, false, false),
        (false, false, false, None, true, false, false, true),
        (false, false, false, None, false, true, false, false),
        (false, true, false, None, false, false, true, true),
    ] {
        let policies: &[(&[&str], &str)] = &[
            (&[], "private, no-store"),
            (&["private, no-store"], "private, no-store"),
            (&["private, no-store, no-transform"], "private, no-store, no-transform"),
            (&["public, max-age=60", "must-understand, private=\"set-cookie\""], "private, no-store"),
            (&["private, no-store", "public, NO-TRANSFORM"], "private, no-store, no-transform"),
            (&["private, no-store", "ext=\"start", "no-transform, end\""], "private, no-store"),
            (&["private, no-store", "ext=\"start", "end\", no-transform"], "private, no-store, no-transform"),
        ];
        for &(policy, settled) in policies {
            let mut res = Response::new(Body::from("statement"));
            *res.status_mut() = StatusCode::ACCEPTED;
            Cache::no_store().apply(&mut res);
            if marked {
                res.extensions_mut().insert(Personal);
            }
            if keyed {
                res.extensions_mut().insert(Unrepeatable);
            }
            let headers = res.headers_mut();
            headers.remove(header::CACHE_CONTROL);
            for name in CDN_OVERRIDES {
                headers.append(name, HeaderValue::from_static("max-age=60"));
                headers.append(name, HeaderValue::from_static("max-age=120"));
            }
            headers.insert(header::ETAG, HeaderValue::from_static("\"from-middleware\""));
            headers.insert(header::LAST_MODIFIED, HeaderValue::from_static("Mon, 30 Nov 2026 16:00:00 GMT"));
            headers.append(header::VARY, HeaderValue::from_static("corten"));
            headers.append(header::VARY, HeaderValue::from_static("accept"));
            if let Some(cookie) = cookie {
                headers.insert(header::SET_COOKIE, HeaderValue::from_static(cookie));
            }
            for &line in policy {
                headers.append(header::CACHE_CONTROL, HeaderValue::from_static(line));
            }

            // Pin the order as well as the values: HeaderMap removal can move the last field.
            // The original settlement reserves the policy's place before removing CDN overrides,
            // except that submit-key cleanup already runs before policy settlement.
            let mut expected = headers.clone();
            if !keyed && !signal {
                expected.insert(header::CACHE_CONTROL, HeaderValue::from_static(settled));
            }
            for name in CDN_OVERRIDES {
                expected.remove(name);
            }
            if keyed || signal {
                expected.remove(header::ETAG);
                expected.remove(header::LAST_MODIFIED);
                expected.insert(header::CACHE_CONTROL, HeaderValue::from_static(settled));
            }

            let seen = Seen { credentials, caller, nonce, partial: true, dev: false };
            crate::cache::settle_drawn(&mut res, seen, "/statement", signal, true);
            assert_eq!(res.headers().iter().collect::<Vec<_>>(), expected.iter().collect::<Vec<_>>());
            assert_eq!(res.extensions().get::<Personal>().is_some(), personal);
            assert_eq!(res.extensions().get::<Unrepeatable>().is_some(), keyed);
            assert!(Typed::is_no_store(&res));
            assert_eq!(res.status(), StatusCode::ACCEPTED);
            assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), "statement");
        }
    }
}

/// The answers #2141 lists, behind a middleware that wrote every CDN caching header twice, a tag
/// and a date: a page that sets a cookie, one asked for with credentials, one asked for as a
/// client navigation (with a compression opt-out on a later line, and without), one that drew a
/// submit key, the shared `public` page, a failure no handler answered, a refusal turned into a
/// `200`, and an MCP answer marked for its caller. Each settles to the fields, values and order of
/// the full settlement, as #1890 left it: only the shared page keeps a CDN header.
#[test]
fn each_answer_settles_to_the_headers_of_the_full_settlement() {
    use crate::cache::{Personal, Seen};

    let dressed = |cache: Option<&'static [&'static str]>| {
        let mut res = Response::new(Body::from("answer"));
        if cache.is_some() {
            Cache::public(Duration::from_secs(60)).apply(&mut res);
        }
        let headers = res.headers_mut();
        headers.remove(header::CACHE_CONTROL);
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
        for &line in cache.unwrap_or(&[]) {
            headers.append(header::CACHE_CONTROL, HeaderValue::from_static(line));
        }
        for name in CDN_OVERRIDES {
            headers.append(name, HeaderValue::from_static("max-age=60"));
            headers.append(name, HeaderValue::from_static("max-age=120"));
        }
        headers.insert(header::ETAG, HeaderValue::from_static("\"from-middleware\""));
        headers.insert(header::LAST_MODIFIED, HeaderValue::from_static("Mon, 30 Nov 2026 16:00:00 GMT"));
        headers.append(header::VARY, HeaderValue::from_static("accept"));
        res
    };
    let seen = |credentials, partial| Seen { credentials, caller: false, partial, nonce: false, dev: false };
    let public: &'static [&'static str] = &["public, max-age=60"];
    let opted_out: &'static [&'static str] = &["public, max-age=60", "no-transform"];

    // The page that sets a cookie: personal, so private and without the CDN's headers.
    let mut cookie = dressed(Some(public));
    cookie.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_static("seen=1"));
    // A failure no handler answered and a refusal turned into a `200`, with a middleware's policy.
    let missing = crate::cache::unshared({
        let mut res = dressed(None);
        *res.status_mut() = StatusCode::NOT_FOUND;
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=60"));
        res
    });
    let turned = crate::cache::unshared({
        let mut res = dressed(None);
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=60"));
        res
    });
    let mut mcp = dressed(None);
    mcp.extensions_mut().insert(Personal);

    type Expect = fn(&mut http::HeaderMap);
    let cases: [(&str, Response, Seen, bool, Expect, bool); 9] = [
        (
            "cookie",
            cookie,
            seen(false, false),
            false,
            |h| {
                h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
                for name in CDN_OVERRIDES {
                    h.remove(name);
                }
            },
            true,
        ),
        (
            "credentials",
            dressed(Some(public)),
            seen(true, false),
            false,
            |h| {
                h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
                for name in CDN_OVERRIDES {
                    h.remove(name);
                }
            },
            true,
        ),
        (
            "partial",
            dressed(Some(public)),
            seen(false, true),
            false,
            |h| {
                for name in CDN_OVERRIDES {
                    h.remove(name);
                }
                h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=60"));
                h.append(header::VARY, HeaderValue::from_static("cookie"));
            },
            false,
        ),
        (
            "partial, opted out",
            dressed(Some(opted_out)),
            seen(false, true),
            false,
            |h| {
                for name in CDN_OVERRIDES {
                    h.remove(name);
                }
                h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=60, no-transform"));
                h.append(header::VARY, HeaderValue::from_static("cookie"));
            },
            false,
        ),
        (
            "private",
            dressed(None),
            seen(false, false),
            true,
            |h| {
                for name in CDN_OVERRIDES {
                    h.remove(name);
                }
                h.remove(header::ETAG);
                h.remove(header::LAST_MODIFIED);
                h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
            },
            false,
        ),
        (
            "public",
            dressed(Some(public)),
            seen(false, false),
            false,
            |h| {
                h.append(header::VARY, HeaderValue::from_static("cookie"));
            },
            false,
        ),
        (
            "missing",
            missing,
            seen(true, false),
            false,
            |h| {
                for name in CDN_OVERRIDES {
                    h.remove(name);
                }
                h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
            },
            false,
        ),
        (
            "turned",
            turned,
            seen(false, false),
            false,
            |h| {
                for name in CDN_OVERRIDES {
                    h.remove(name);
                }
                h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
            },
            false,
        ),
        (
            "mcp",
            mcp,
            seen(true, false),
            false,
            |h| {
                h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
                for name in CDN_OVERRIDES {
                    h.remove(name);
                }
            },
            true,
        ),
    ];
    for (case, mut res, seen, drew_key, expect, personal) in cases {
        let mut expected = res.headers().clone();
        expect(&mut expected);
        crate::cache::settle_drawn(&mut res, seen, "/", drew_key, true);
        assert_eq!(res.headers().iter().collect::<Vec<_>>(), expected.iter().collect::<Vec<_>>(), "{case}");
        assert_eq!(res.extensions().get::<Personal>().is_some(), personal, "{case}");
        let kept = CDN_OVERRIDES.iter().any(|name| res.headers().contains_key(*name));
        assert_eq!(kept, case == "public", "{case}: only the shared page keeps a CDN header");
    }
}

/// A `Public` page asked for as anything but its full document is the browser's alone, and goes out
/// with none of the caching headers a CDN reads first also when a staged middleware already made
/// its `Cache-Control` `private` or `no-store`, or took it out. A `no-store` any reader could find
/// (beside `must-understand`, on a second line, `no-store=1`, also beside a plain `private`) goes
/// out `private, no-store`: some CDNs keep an answer that says only `no-store`, and a browser that
/// ignores `no-store=1` would keep a `private` one. The full document keeps what the middleware
/// wrote.
#[tokio::test]
async fn a_public_page_in_a_partial_mode_keeps_no_cdn_caching_header_whatever_a_middleware_says() {
    /// Staged middleware that writes these lines in place of the answer's `Cache-Control` (none
    /// takes it out) and marks the answer for a CDN, as [`CdnWrites`] does.
    struct Recached(&'static [&'static str]);

    impl crate::Middleware for Recached {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            let headers = res.headers_mut();
            headers.remove(header::CACHE_CONTROL);
            for line in self.0 {
                headers.append(header::CACHE_CONTROL, HeaderValue::from_static(line));
            }
            for name in CDN_OVERRIDES {
                headers.insert(name, HeaderValue::from_static("public, max-age=60"));
            }
            for name in CDN_OTHERS {
                headers.insert(name, HeaderValue::from_static("x"));
            }
            res
        }
    }

    let minute = std::time::Duration::from_secs(60);
    let routes = || {
        Table::new().route(
            "/",
            get(move |req: Req| async move { Public::new(minute, req.test_page_for("Home", html! { <p>"home"</p> })) }),
        )
    };
    let mut wrong = Vec::new();
    for (lines, partial, full) in [
        (&["private, max-age=60"][..], "private, max-age=60", "private, max-age=60"),
        (&["no-store"], "private, no-store", "no-store"),
        (&[], "private, no-cache", "private, no-cache"),
        (&["must-understand, no-store"], "private, no-store", "must-understand, no-store"),
        (&["public, max-age=60", "no-store"], "private, no-store", "public, max-age=60, no-store"),
        (&["public, max-age=60, no-store=1"], "private, no-store", "public, max-age=60, no-store=1"),
        // Already private, with a `no-store` a reader could find: a private cache that ignores the
        // malformed directive would keep the partial.
        (&["private, max-age=60, no-store=1"], "private, no-store", "private, max-age=60, no-store=1"),
    ] {
        let router = App::new(Routes::from(routes())).middleware(Recached(lines)).router();
        for asked in [
            &[("corten", "nav")][..],
            &[("corten", "action")],
            &[("accept", "application/json, text/html")],
            &[("corten", "page"), ("accept", "text/html")],
        ] {
            let (status, headers) = asked_for(&router, "/", asked).await;
            assert_eq!(status, StatusCode::OK, "{lines:?} {asked:?}");
            assert_eq!(headers.get_all(header::CACHE_CONTROL).iter().count(), 1, "{lines:?} {asked:?}: one line");
            for what in kept_from_cdns(&headers, partial) {
                wrong.push(format!("{lines:?} {asked:?}: {what}"));
            }
        }
        let (_, headers) = asked_for(&router, "/", &[]).await;
        assert_eq!(headers[header::CACHE_CONTROL], full, "{lines:?}: the full document");
        for name in CDN_OVERRIDES {
            assert_eq!(headers[name], "public, max-age=60", "{lines:?}: the full document keeps the middleware's {name}");
        }
    }
    assert!(wrong.is_empty(), "the browser's alone, still open to a CDN: {wrong:#?}");
}

/// The usual page, with no `Cache-Control` of its own, to which a staged middleware adds a cookie
/// and the caching headers a CDN reads first: the cookie makes it personal, so it loses them.
#[tokio::test]
async fn a_cookie_a_middleware_sets_on_the_usual_page_takes_its_cdn_caching_headers() {
    struct CookieAndCdn;

    impl crate::Middleware for CookieAndCdn {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            let headers = res.headers_mut();
            headers.append(header::SET_COOKIE, HeaderValue::from_static("seen=1"));
            for name in CDN_OVERRIDES {
                headers.insert(name, HeaderValue::from_static("public, max-age=60"));
            }
            for name in CDN_OTHERS {
                headers.insert(name, HeaderValue::from_static("x"));
            }
            res
        }
    }

    let routes = Table::new().route("/", get(|req: Req| async move { req.test_page("Home", html! { <p>"home"</p> }) }));
    let router = App::new(Routes::from(routes)).middleware(CookieAndCdn).router();
    let headers = answered(&router, "/", &[]).await;
    assert_eq!(headers[header::SET_COOKIE], "seen=1");
    assert_eq!(kept_from_cdns(&headers, "private, no-cache"), Vec::<String>::new());
}

/// A refused cross-site write gets the app's error page, which goes out before the cache rules
/// run, private whatever it said, and with none of the CDN caching headers it wrote: the page may
/// show who is asking, and a CDN that read its own header would keep it for the next visitor. A
/// `no-store` it says goes out `private, no-store`, whether or not it draws a submit key; anything
/// else is sent `private, no-cache`. One that draws a submit key loses the tag it was given too, as
/// any answer that draws one does; one that draws none keeps it.
#[tokio::test]
async fn a_refused_write_s_page_is_not_shared() {
    let refused = |keyed: bool, request_mark: bool, cache: &'static str| {
        let router = App::new(Routes::from(Table::new().route("/", get(|| async { "home" }).post(|| async { "saved" }))))
            .error_page(
                move |_: Failure, req: Req| async move {
                    let req = if request_mark {
                        // Only the request sees this draw. The refusal body stays the same.
                        tokio::task::spawn_blocking(move || {
                            drop(req.rendered(crate::SubmitKey::field(KeyedWrite::FIELDS.submit)).into_string());
                            req
                        })
                        .await
                        .unwrap()
                    } else {
                        req
                    };
                    let form = html! {
                        <form method="post">if keyed { {crate::SubmitKey::field(KeyedWrite::FIELDS.submit)} }</form>
                    };
                    req.test_page("Not allowed", form).map(|mut page| {
                        let headers = page.headers_mut();
                        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
                        headers.insert(header::ETAG, HeaderValue::from_static("\"given\""));
                        for name in CDN_OVERRIDES {
                            headers.insert(name, HeaderValue::from_static("max-age=60"));
                        }
                        page
                    })
                },
                (),
            )
            .router();
        async move {
            let req = Request::post("/")
                .header("origin", "https://evil.example")
                .header("sec-fetch-site", "cross-site")
                .header("accept", "text/html")
                .body(Body::empty())
                .unwrap();
            let res = router.oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::FORBIDDEN);
            res.headers().clone()
        }
    };
    for (keyed, request_mark, cache, sent) in [
        (true, false, "no-store", "private, no-store"),
        (true, false, "public, max-age=60", "private, no-cache"),
        (false, false, "no-store", "private, no-store"),
        (false, false, "public, max-age=60", "private, no-cache"),
        (false, true, "no-store", "private, no-store"),
        (false, true, "public, max-age=60", "private, no-cache"),
    ] {
        let headers = refused(keyed, request_mark, cache).await;
        assert_eq!(headers[header::CACHE_CONTROL], sent, "keyed {keyed}, {cache}");
        if keyed || request_mark {
            assert!(!headers.contains_key(header::ETAG), "a keyed refusal sends no tag ({cache}): {headers:?}");
        } else {
            assert_eq!(headers[header::ETAG], "\"given\"", "a refusal with no key keeps its tag ({cache})");
        }
        for name in CDN_OVERRIDES {
            assert!(!headers.contains_key(name), "a refusal sends no {name} (keyed {keyed}, {cache})");
        }
    }
}

#[crate::routes]
mod unanswered_url {
    #[route("/codes/{id}", get = code)]
    pub struct Code {
        pub id: u32,
    }
}

/// A one-time code's page, which nothing may keep.
async fn code(crate::Params(at): crate::Params<unanswered_url::Code>) -> NoStore<HtmlResult> {
    NoStore(Ok(crate::answer::HtmlResponse::new(crate::response::IntoResponse::into_response(format!("code {}", at.id)))))
}

async fn broken() -> &'static str {
    if true {
        panic!("broken")
    } else {
        "never"
    }
}

async fn late() -> &'static str {
    tokio::time::sleep(Duration::from_secs(5)).await;
    "late"
}

/// The app's error page in place of a failure no handler answered (a request an extractor refused
/// before the handler ran, a handler that panicked or passed its deadline) can read the request's
/// `Cookie` and `Authorization` without reading a caller, and the handler's `NoStore` never
/// reached it. It is never shared, as a refused write's page is not: `private` whatever a staged
/// middleware or the error page itself made of its `Cache-Control` (`private, no-store` where
/// either names `no-store`), and with none of the caching headers a CDN reads first, whoever wrote
/// them.
#[tokio::test]
async fn an_error_page_for_a_failure_no_handler_answered_is_not_shared() {
    let mut wrong = Vec::new();
    let asks: [&[(&str, &str)]; 3] =
        [&[("accept", "text/html")], &[("accept", "text/html"), ("cookie", "session=abc")], &[("corten", "nav")]];
    // A path that does not parse, under a middleware's shared lifetime.
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(unanswered_url::router()).middleware(CdnRecaches(cache)).router();
        for asked in asks {
            let (status, headers) = asked_for(&router, "/codes/x", asked).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{cache:?} {asked:?}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("refused, {cache:?} {asked:?}: {what}"));
            }
        }
        let (status, headers) = asked_for(&router, "/codes/7", &[("accept", "text/html")]).await;
        assert_eq!(status, StatusCode::OK, "{cache:?}");
        assert_eq!(headers[header::CACHE_CONTROL], "private, no-store", "{cache:?}");
    }
    // A handler that panics and one past its deadline, whose error page writes its own.
    let error_page = |cache: Option<&'static str>| {
        move |_: Failure, req: Req| async move {
            req.test_page("Failed", html! { <p>"failed"</p> }).map(|mut page| {
                let headers = page.headers_mut();
                if let Some(cache) = cache {
                    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
                }
                for name in CDN_OVERRIDES {
                    headers.insert(name, HeaderValue::from_static("max-age=60"));
                }
                for name in CDN_OTHERS {
                    headers.insert(name, HeaderValue::from_static("x"));
                }
                page
            })
        }
    };
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let routes = Table::new().route("/broken", get(broken)).route("/late", get(late));
        let router =
            App::new(Routes::from(routes)).deadline(Duration::from_millis(50)).error_page(error_page(cache), ()).router();
        for (uri, status) in [("/broken", StatusCode::INTERNAL_SERVER_ERROR), ("/late", StatusCode::SERVICE_UNAVAILABLE)] {
            for asked in asks {
                let (got, headers) = asked_for(&router, uri, asked).await;
                assert_eq!(got, status, "{uri} {cache:?} {asked:?}");
                for what in kept_from_cdns(&headers, sent) {
                    wrong.push(format!("{uri}, {cache:?} {asked:?}: {what}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "an error page no handler answered, open to a CDN: {wrong:#?}");
}

/// Who is asking, by the request's `Cookie` (`name=ann`), read by an extractor of the app's own
/// with no caller: how an error page can show the visitor without marking the answer personal.
pub(super) struct CookieName(String);

impl<S: Send + Sync> crate::extract::FromRequestParts<S> for CookieName {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> std::result::Result<Self, Response> {
        let cookie = parts.headers.get(header::COOKIE).and_then(|cookie| cookie.to_str().ok()).unwrap_or("");
        Ok(CookieName(cookie.strip_prefix("name=").unwrap_or("stranger").to_string()))
    }
}

/// An app's error page that greets the visitor its cookie names.
pub(super) async fn greeting_error_page(_: Failure, req: Req, name: CookieName) -> HtmlResult {
    req.test_page("Sorry", html! { <p>"Sorry, "{name.0}"."</p> })
}

/// `method` `uri` through `router` from Ann (`name=ann`), asked with `asked`: its status, headers
/// and body.
pub(super) async fn from_ann(
    router: &Router,
    method: &str,
    uri: &str,
    asked: &[(&'static str, &'static str)],
) -> (StatusCode, http::HeaderMap, String) {
    let mut req = Request::builder().method(method).uri(uri).header(header::COOKIE, "name=ann");
    for (name, value) in asked {
        req = req.header(*name, *value);
    }
    let (parts, body) = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
    let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
    (parts.status, parts.headers, body)
}

/// The router's own answer for a request no route's handler takes (the `404` of an unknown URL, the
/// `405` of a method the route lacks, the `501` of one no route has, and the PWA's offline page in
/// place of its `404`) becomes the app's error page, which can greet Ann by her cookie without
/// reading a caller (but on the offline page, drawn for no one, which is given no cookie). No
/// handler said what it is, so it is never shared, as for a failure no handler answered: `private`
/// whatever a staged middleware made of its `Cache-Control` (`private, no-store` where it names
/// `no-store`), and none of the caching headers a CDN reads first. A
/// handler's own `404` is the handler's answer, settled by the usual rules: it keeps them, unless
/// the middleware said `no-store` of it.
#[tokio::test]
async fn the_router_s_own_failure_page_is_not_shared() {
    let routes = || {
        Table::new()
            .route("/", get(|| async { "home" }))
            .route("/form", crate::router::post(|| async { "saved" }))
            .route("/gone", get(|| async { StatusCode::NOT_FOUND }))
    };
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let pwa = crate::pwa::Pwa::new(crate::pwa::Manifest::new("A", "A"));
        let router =
            App::new(Routes::from(routes())).middleware(CdnRecaches(cache)).error_page(greeting_error_page, ()).pwa(pwa).router();
        for (method, uri, status, name) in [
            ("GET", "/nowhere", StatusCode::NOT_FOUND, "ann"),
            ("GET", "/form", StatusCode::METHOD_NOT_ALLOWED, "ann"),
            ("PATCH", "/", StatusCode::NOT_IMPLEMENTED, "ann"),
            ("GET", "/offline", StatusCode::OK, "stranger"),
        ] {
            let (got, headers, body) = from_ann(&router, method, uri, &[("accept", "text/html")]).await;
            assert_eq!(got, status, "{method} {uri} {cache:?}");
            assert!(body.contains(&format!("Sorry, {name}.")), "{method} {uri} {cache:?}: {body}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("{method} {uri}, {cache:?}: {what}"));
            }
        }
        let (status, headers) = asked_for(&router, "/gone", &[("accept", "text/html")]).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{cache:?}");
        for what in not_an_own_failure_s_page(&headers, cache) {
            wrong.push(format!("a handler's own 404, {cache:?}: {what}"));
        }
    }
    assert!(wrong.is_empty(), "the router's own failure page, open to a CDN: {wrong:#?}");
}

/// A request for the app's static files that names no file (one the version being served lacks,
/// or a path that is not one, which Corten's route refuses as it reads it) is no handler's answer
/// either: the app's error page in its place can greet Ann by her cookie without reading a caller,
/// so it goes out `private` whatever a staged middleware made of its `Cache-Control` (`private,
/// no-store` where it names `no-store`), with none of the caching headers a CDN reads first. The
/// file itself is everyone's and keeps them.
#[tokio::test]
async fn a_static_file_miss_s_error_page_is_not_shared() {
    let routes = || Table::new().route("/style", get(|req: Req| async move { req.asset(RefusedStatic::STYLE_CSS).to_string() }));
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes()))
            .assets(RefusedStatic)
            .middleware(CdnRecaches(cache))
            .error_page(greeting_error_page, ())
            .router();
        // The stylesheet's URL at the version the app serves: `/assets/{version}/style.css`.
        let (_, _, href) = from_ann(&router, "GET", "/style", &[]).await;
        assert!(href.starts_with("/assets/") && href.ends_with("/style.css"), "{href}");
        let (status, headers, _) = from_ann(&router, "GET", &href, &[("accept", "text/html")]).await;
        assert_eq!(status, StatusCode::OK, "{cache:?}: the file");
        for name in CDN_OVERRIDES {
            assert_eq!(headers[name], "public, max-age=60", "{cache:?}: the file keeps {name}");
        }
        let old = href.replacen(&href["/assets/".len().."/assets/".len() + 12], "000000000000", 1);
        for (uri, status) in [
            (href.replace("style.css", "missing.css"), StatusCode::NOT_FOUND),
            (old.replace("style.css", "missing.css"), StatusCode::NOT_FOUND),
            (href.replace("style.css", "%FF.css"), StatusCode::BAD_REQUEST),
        ] {
            let (got, headers, body) = from_ann(&router, "GET", &uri, &[("accept", "text/html")]).await;
            assert_eq!(got, status, "{uri} {cache:?}");
            assert!(body.contains("Sorry, ann."), "{uri} {cache:?}: {body}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("{uri}, {cache:?}: {what}"));
            }
        }
    }
    assert!(wrong.is_empty(), "a static file miss's error page, open to a CDN: {wrong:#?}");
}

/// Staged middleware that passes the request on rebuilt from its method, URI, version, headers and
/// body, with extensions of its own: none (`Fresh`), or a signal of its own in place of the one
/// the request had (`Replaced`). `Next::run` takes any request.
#[derive(Clone, Copy, Debug)]
enum Rebuilds {
    Fresh,
    Replaced,
}

impl crate::Middleware for Rebuilds {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let (parts, body) = req.into_parts();
        let mut rebuilt = Request::new(body);
        *rebuilt.method_mut() = parts.method;
        *rebuilt.uri_mut() = parts.uri;
        *rebuilt.version_mut() = parts.version;
        *rebuilt.headers_mut() = parts.headers;
        if matches!(self, Rebuilds::Replaced) {
            rebuilt.extensions_mut().insert(different_signal(&parts.extensions));
        }
        next.run(rebuilt).await
    }
}

/// The staged chain still calls the selected handler after middleware rebuilds a request,
/// without inventing stage context for the custom extractor or the explicit HEAD.
#[tokio::test]
async fn rebuilt_requests_follow_the_selected_handler() {
    struct NoContext;

    impl crate::extract::FromRequestParts<()> for NoContext {
        type Rejection = StatusCode;

        async fn from_request_parts(parts: &mut http::request::Parts, _: &()) -> Result<Self, Self::Rejection> {
            // Require the private mark carrier and no stage context or other extension.
            let marks = parts.extensions.get::<crate::signal::Detached>().is_some();
            if !marks || parts.extensions.len() != 1 {
                return Err(StatusCode::INTERNAL_SERVER_ERROR);
            }
            Ok(Self)
        }
    }

    let routes = Table::new()
        .route("/plain", crate::route::get(|| async { "plain" }).0)
        .route("/extractor", crate::route::get(|_: NoContext| async { "extractor" }).0)
        .route(
            "/explicit",
            crate::route::get(|| async { "get" }).0.merge(crate::router::head(|_: NoContext| async { StatusCode::ACCEPTED })),
        );
    struct CheckBareRequest;

    impl crate::router::Stages for CheckBareRequest {
        fn run(self: std::sync::Arc<Self>, req: Request, route: &crate::router::Route) -> crate::router::Answering {
            match req.uri().path() {
                "/plain" => assert!(route.discards_bare_request(), "a typed zero-argument handler discards the request"),
                "/extractor" => assert!(!route.discards_bare_request(), "NoContext needs the mark carrier"),
                path => panic!("unexpected route: {path}"),
            }
            Box::pin(std::future::ready(StatusCode::NO_CONTENT.into_response()))
        }
    }

    let bare = std::sync::Arc::new(CheckBareRequest);
    let probe = crate::Router::new(routes.clone(), None, Some(bare), Default::default(), |_, _| None);
    for uri in ["/plain", "/extractor"] {
        assert_eq!(fetch(&probe, "GET", uri, &[]).await.0, StatusCode::NO_CONTENT);
    }

    let router = App::new(Routes::from(routes)).middleware(Rebuilds::Fresh).router();

    for (uri, text) in [("/plain", "plain"), ("/extractor", "extractor"), ("/explicit", "get")] {
        let (status, _, body) = fetch(&router, "GET", uri, &[]).await;
        assert_eq!(status, StatusCode::OK, "GET {uri}");
        assert_eq!(body, text, "GET {uri}");
    }
    for (uri, status) in [("/plain", StatusCode::OK), ("/extractor", StatusCode::OK), ("/explicit", StatusCode::ACCEPTED)] {
        let (got, _, body) = fetch(&router, "HEAD", uri, &[]).await;
        assert_eq!(got, status, "HEAD {uri}");
        assert!(body.is_empty(), "HEAD {uri}");
    }
}

/// Staged middleware that answers `/short` itself with an empty `404`, never running the route.
struct AnswersShort;

impl crate::Middleware for AnswersShort {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        if req.uri().path() == "/short" {
            return StatusCode::NOT_FOUND.into_response();
        }
        next.run(req).await
    }
}

/// The router's own answer stays the router's when a staged middleware passes on a request rebuilt
/// without the extensions it had, or with a signal of its own: the stages give the route the
/// request's signal themselves, past the middleware, so the error page in its place is never
/// shared, as [`the_router_s_own_failure_page_is_not_shared`] has it. A handler's own `404` is
/// still its answer, and so is a middleware's own that never ran the route: both keep what the
/// middleware wrote, unless it said `no-store`.
#[tokio::test]
async fn the_router_s_own_failure_page_is_not_shared_when_a_middleware_rebuilds_the_request() {
    let routes = || {
        Table::new()
            .route("/", get(|| async { "home" }))
            .route("/form", crate::router::post(|| async { "saved" }))
            .route("/gone", get(|| async { StatusCode::NOT_FOUND }))
    };
    let mut wrong = Vec::new();
    for how in [Rebuilds::Fresh, Rebuilds::Replaced] {
        for (cache, sent) in [
            (None, "private, no-cache"),
            (Some("public, max-age=60"), "private, no-cache"),
            (Some("no-store"), "private, no-store"),
        ] {
            let pwa = crate::pwa::Pwa::new(crate::pwa::Manifest::new("A", "A"));
            let steps = (CdnRecaches(cache), AnswersShort, how);
            let router = App::new(Routes::from(routes())).middleware(steps).error_page(greeting_error_page, ()).pwa(pwa).router();
            for (method, uri, status, name) in [
                ("GET", "/nowhere", StatusCode::NOT_FOUND, "ann"),
                ("GET", "/form", StatusCode::METHOD_NOT_ALLOWED, "ann"),
                ("PATCH", "/", StatusCode::NOT_IMPLEMENTED, "ann"),
                ("GET", "/offline", StatusCode::OK, "stranger"),
            ] {
                let (got, headers, body) = from_ann(&router, method, uri, &[("accept", "text/html")]).await;
                assert_eq!(got, status, "{how:?} {method} {uri} {cache:?}");
                assert!(body.contains(&format!("Sorry, {name}.")), "{how:?} {method} {uri} {cache:?}: {body}");
                for what in kept_from_cdns(&headers, sent) {
                    wrong.push(format!("{how:?} {method} {uri}, {cache:?}: {what}"));
                }
            }
            for uri in ["/gone", "/short"] {
                let (status, headers) = asked_for(&router, uri, &[("accept", "text/html")]).await;
                assert_eq!(status, StatusCode::NOT_FOUND, "{how:?} {uri} {cache:?}");
                for what in not_an_own_failure_s_page(&headers, cache) {
                    wrong.push(format!("{how:?} {uri}, not the router's 404, {cache:?}: {what}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "the router's own failure page behind a rebuilt request, open to a CDN: {wrong:#?}");
}

/// An extractor of the app's own that refuses Ann by her cookie, reading no caller: with no body at
/// `/refused`, with the reason as plain text at `/refused/text`.
struct RefusedByCookie;

impl<S: Send + Sync> crate::extract::FromRequestParts<S> for RefusedByCookie {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> std::result::Result<Self, Response> {
        let cookie = parts.headers.get(header::COOKIE).and_then(|cookie| cookie.to_str().ok()).unwrap_or("");
        let name = cookie.strip_prefix("name=").unwrap_or("stranger");
        Err(match parts.uri.path() {
            "/refused/text" => (StatusCode::FORBIDDEN, format!("Not for {name}.")).into_response(),
            _ => StatusCode::FORBIDDEN.into_response(),
        })
    }
}

/// A request an extractor refused before its handler ran is never shared in any form it goes out
/// in, whatever a staged middleware wrote on it: the app's error page (for a refusal with no body
/// as well as one in plain text), the refusal as it is to a client that does not ask for HTML, and
/// JSON. Each goes out `private` (`private, no-store` where the middleware named `no-store`), with
/// none of the caching headers a CDN reads first.
#[tokio::test]
async fn a_refusal_before_the_handler_is_not_shared_in_any_form() {
    let routes = || {
        Table::new()
            .route("/refused", get(|_: RefusedByCookie| async { "never" }))
            .route("/refused/text", get(|_: RefusedByCookie| async { "never" }))
    };
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes())).middleware(CdnRecaches(cache)).error_page(greeting_error_page, ()).router();
        for (uri, asked, shows) in [
            ("/refused", &[("accept", "text/html")][..], "Sorry, ann."),
            ("/refused/text", &[("accept", "text/html")], "Sorry, ann."),
            ("/refused/text", &[("accept", "text/plain")], "Not for ann."),
            ("/refused/text", &[("accept", "application/json")], "Not for ann."),
            ("/refused", &[("accept", "application/json")], "Forbidden"),
        ] {
            let (status, headers, body) = from_ann(&router, "GET", uri, asked).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{uri} {asked:?} {cache:?}");
            assert!(body.contains(shows), "{uri} {asked:?} {cache:?}: {body}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("{uri} {asked:?}, {cache:?}: {what}"));
            }
        }
    }
    assert!(wrong.is_empty(), "a refusal before the handler, open to a CDN: {wrong:#?}");
}

/// An extractor of the app's own that refuses Ann by her cookie in a form other than a failure the
/// error page replaces, reading no caller: a redirect at `/refused/redirect`, a relayed failure at
/// `/refused/relayed`, and a sign-in at `/refused/sign-in`.
struct RefusedOtherwise;

impl<S: Send + Sync> crate::extract::FromRequestParts<S> for RefusedOtherwise {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> std::result::Result<Self, Response> {
        let cookie = parts.headers.get(header::COOKIE).and_then(|cookie| cookie.to_str().ok()).unwrap_or("");
        let name = cookie.strip_prefix("name=").unwrap_or("stranger").to_string();
        Err(match parts.uri.path() {
            "/refused/redirect" => (StatusCode::SEE_OTHER, [(header::LOCATION, format!("/hello?for={name}"))]).into_response(),
            "/refused/relayed" => {
                let mut headers = http::HeaderMap::new();
                headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
                crate::Relay::new(StatusCode::FORBIDDEN, headers, Body::from(format!("Not for {name}."))).into_response()
            }
            _ => crate::Refused::sign_in(&super::caller::caller_url::SignIn).into_response(),
        })
    }
}

/// A request an extractor refused before its handler ran is never shared whatever the refusal is,
/// not only when the error page replaces it: a redirect, a relayed failure and a sign-in go out as
/// they were made (their status, `Location` and body), in every form a client asks for, but
/// `private` (`private, no-store` where a staged middleware named `no-store`), with none of the
/// caching headers a CDN reads first that the middleware wrote.
#[tokio::test]
async fn a_refusal_before_the_handler_is_not_shared_however_it_answers() {
    let routes = || {
        Table::new()
            .route("/refused/redirect", get(|_: RefusedOtherwise| async { "never" }))
            .route("/refused/relayed", get(|_: RefusedOtherwise| async { "never" }))
            .route("/refused/sign-in", get(|_: RefusedOtherwise| async { "never" }))
    };
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes())).middleware(CdnRecaches(cache)).error_page(greeting_error_page, ()).router();
        for asked in [[("accept", "text/html")], [("accept", "text/plain")], [("accept", "application/json")]] {
            let json = asked[0].1 == "application/json";
            let (status, headers, _) = from_ann(&router, "GET", "/refused/redirect", &asked).await;
            assert_eq!(status, StatusCode::SEE_OTHER, "redirect {asked:?} {cache:?}");
            assert_eq!(headers[header::LOCATION], "/hello?for=ann", "redirect {asked:?} {cache:?}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("redirect {asked:?}, {cache:?}: {what}"));
            }
            let (status, headers, body) = from_ann(&router, "GET", "/refused/relayed", &asked).await;
            assert!(status == StatusCode::FORBIDDEN && body == "Not for ann.", "relayed {asked:?} {cache:?}: {status} {body}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("relayed {asked:?}, {cache:?}: {what}"));
            }
            // A data client is told it is not signed in; any other is sent to sign in.
            let (status, headers, _) = from_ann(&router, "GET", "/refused/sign-in", &asked).await;
            if json {
                assert_eq!(status, StatusCode::UNAUTHORIZED, "sign-in {asked:?} {cache:?}");
            } else {
                assert!(status.is_redirection(), "sign-in {asked:?} {cache:?}: {status}");
                assert_eq!(headers[header::LOCATION], "/sign-in", "sign-in {asked:?} {cache:?}");
            }
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("sign-in {asked:?}, {cache:?}: {what}"));
            }
        }
    }
    assert!(wrong.is_empty(), "a refusal before the handler, open to a CDN: {wrong:#?}");
}

/// An extractor of the app's own whose rejection is a `200` greeting Ann by her cookie, reading no
/// caller: a rejection need only be an answer, whatever its status.
struct GreetsInstead;

impl<S: Send + Sync> crate::extract::FromRequestParts<S> for GreetsInstead {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> std::result::Result<Self, Response> {
        let cookie = parts.headers.get(header::COOKIE).and_then(|cookie| cookie.to_str().ok()).unwrap_or("");
        let name = cookie.strip_prefix("name=").unwrap_or("stranger");
        Err((StatusCode::OK, format!("Hello, {name}.")).into_response())
    }
}

/// A request an extractor refused with a `200` is still refused before its handler ran: the answer
/// goes out as it was made (its status and body) to a browser and to a data client, but never
/// shared, whatever a staged middleware wrote on it. A `200` no refusal made (the handler's) keeps
/// what the middleware wrote.
#[tokio::test]
async fn a_refusal_before_the_handler_that_answers_200_is_not_shared() {
    let routes = || Table::new().route("/greet", get(|_: GreetsInstead| async { "never" })).route("/", get(|| async { "home" }));
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes())).middleware(CdnRecaches(cache)).router();
        for asked in [[("accept", "text/html")], [("accept", "application/json")]] {
            let (status, headers, body) = from_ann(&router, "GET", "/greet", &asked).await;
            assert!(status == StatusCode::OK && body == "Hello, ann.", "{asked:?} {cache:?}: {status} {body}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("{asked:?}, {cache:?}: {what}"));
            }
            let (status, headers, body) = from_ann(&router, "GET", "/", &asked).await;
            assert!(status == StatusCode::OK && body == "home", "{asked:?} {cache:?}: {status} {body}");
            for name in CDN_OVERRIDES {
                assert_eq!(headers[name], "public, max-age=60", "{asked:?} {cache:?}: the handler's 200 keeps {name}");
            }
        }
    }
    assert!(wrong.is_empty(), "a refusal that answers 200, open to a CDN: {wrong:#?}");
}

/// Staged middleware that turns Ann away by her cookie with the typed refusal middleware is given
/// ([`crate::Refused`]), reading no caller: too many attempts, with what she is told.
struct RefusesByCookie;

impl crate::Middleware for RefusesByCookie {
    async fn call(&self, req: Request, _: impl crate::middleware::Next) -> crate::response::Response {
        let cookie = req.headers().get(header::COOKIE).and_then(|cookie| cookie.to_str().ok()).unwrap_or("");
        let name = cookie.strip_prefix("name=").unwrap_or("stranger");
        crate::Refused::too_many(Duration::from_secs(30)).message(format!("Not for {name}.")).into_response()
    }
}

/// A middleware's typed refusal is never shared in any form it goes out in: the app's error page
/// for a browser, and JSON (with what the refusal tells the client) for a data client. Each keeps
/// the refusal's `Retry-After` and goes out `private` (`private, no-store` where another staged
/// middleware named `no-store`), with none of the caching headers a CDN reads first that it wrote.
#[tokio::test]
async fn a_middleware_s_refusal_is_not_shared_in_any_form() {
    let routes = || Table::new().route("/", get(|| async { "never" }));
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes()))
            .middleware((CdnRecaches(cache), RefusesByCookie))
            .error_page(greeting_error_page, ())
            .router();
        for (asked, shows) in [([("accept", "text/html")], "Sorry, ann."), ([("accept", "application/json")], "Not for ann.")] {
            let (status, headers, body) = from_ann(&router, "GET", "/", &asked).await;
            assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{asked:?} {cache:?}");
            assert!(body.contains(shows), "{asked:?} {cache:?}: {body}");
            assert_eq!(headers[header::RETRY_AFTER], "30", "{asked:?} {cache:?}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("{asked:?}, {cache:?}: {what}"));
            }
        }
    }
    assert!(wrong.is_empty(), "a middleware's refusal, open to a CDN: {wrong:#?}");
}

/// Staged middleware that changes a failure from inside it: by default its status to a redirect to
/// a page that says why (`303`, `Location: /slow-down`), with `x-turn: ok` its status to `200`,
/// and with `x-turn: own` an answer of its own in its place (the same redirect, made anew).
struct TurnsFailures;

impl crate::Middleware for TurnsFailures {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let turn = req.headers().get("x-turn").cloned();
        let mut res = next.run(req).await;
        if !res.status().is_client_error() {
            return res;
        }
        match turn.as_ref().map(HeaderValue::as_bytes) {
            Some(b"ok") => *res.status_mut() = StatusCode::OK,
            Some(b"own") => return (StatusCode::SEE_OTHER, [(header::LOCATION, "/slow-down")]).into_response(),
            _ => {
                *res.status_mut() = StatusCode::SEE_OTHER;
                res.headers_mut().insert(header::LOCATION, HeaderValue::from_static("/slow-down"));
            }
        }
        res
    }
}

/// A middleware's typed refusal stays one whatever status another middleware gives it: turned into a
/// redirect or a `200`, it goes out with that status (and its `Location` and `Retry-After`), in
/// every form a client asks for, but never shared, whatever the outer middleware wrote. An answer
/// the middleware makes in its place is its own, and keeps what it wrote.
#[tokio::test]
async fn a_refusal_whose_status_a_middleware_changes_is_still_not_shared() {
    let routes = || Table::new().route("/", get(|| async { "never" }));
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes()))
            .middleware((CdnRecaches(cache), TurnsFailures, RefusesByCookie))
            .error_page(greeting_error_page, ())
            .router();
        for accept in ["text/html", "application/json"] {
            let (status, headers, _) = from_ann(&router, "GET", "/", &[("accept", accept)]).await;
            assert_eq!(status, StatusCode::SEE_OTHER, "redirect {accept} {cache:?}");
            assert_eq!(headers[header::LOCATION], "/slow-down", "redirect {accept} {cache:?}");
            assert_eq!(headers[header::RETRY_AFTER], "30", "redirect {accept} {cache:?}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("redirect {accept}, {cache:?}: {what}"));
            }
            let (status, headers, _) = from_ann(&router, "GET", "/", &[("accept", accept), ("x-turn", "ok")]).await;
            assert_eq!(status, StatusCode::OK, "200 {accept} {cache:?}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("200 {accept}, {cache:?}: {what}"));
            }
            let (status, headers, _) = from_ann(&router, "GET", "/", &[("accept", accept), ("x-turn", "own")]).await;
            assert_eq!(status, StatusCode::SEE_OTHER, "own {accept} {cache:?}");
            for name in CDN_OVERRIDES {
                assert_eq!(
                    headers[name], "public, max-age=60",
                    "own {accept} {cache:?}: the middleware's own answer keeps {name}"
                );
            }
        }
    }
    assert!(wrong.is_empty(), "a refusal another middleware turned, open to a CDN: {wrong:#?}");
}

/// Staged middleware that asks another Corten app for an answer inline, on the same poll, as one
/// that consults a second router of the app's own does. By default it makes a typed refusal first
/// and answers with it, turned into a `200`, once the other app has answered; with `x-relay` it
/// answers with the other app's refusal (an extractor's `200`, [`GreetsInstead`]); with `x-pass`
/// it passes the request on to the route.
struct AsksAnotherApp(Router);

impl crate::Middleware for AsksAnotherApp {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let (relay, pass) = (req.headers().contains_key("x-relay"), req.headers().contains_key("x-pass"));
        let refusal = (!relay && !pass).then(|| crate::Refused::too_many(Duration::from_secs(30)).into_response());
        let asked = Request::get(if relay { "/greet" } else { "/" }).header(header::COOKIE, "name=ann");
        let other = self.0.clone().oneshot(asked.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(other.status(), StatusCode::OK, "the other app's answer");
        if relay {
            return other;
        }
        let Some(mut res) = refusal else { return next.run(req).await };
        *res.status_mut() = StatusCode::OK;
        res
    }
}

/// A refusal made while the request's stages ran is looked at however they ran: a middleware that
/// runs another Corten app's stages inside its own poll (asking it for an answer inline) hides
/// neither its own refusal, turned into a `200` after the other app answered, nor the other app's
/// refusal that it relays, in either mode. The route's own `200`, given after the other app
/// answered, keeps what the middleware wrote.
#[tokio::test]
async fn a_refusal_made_around_another_app_s_answer_is_still_not_shared() {
    let other = App::new(Routes::from(
        Table::new().route("/", get(|| async { "other" })).route("/greet", get(|_: GreetsInstead| async { "never" })),
    ))
    .router();
    let routes = || Table::new().route("/", get(|| async { "home" }));
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes())).middleware((CdnRecaches(cache), AsksAnotherApp(other.clone()))).router();
        for accept in ["text/html", "application/json"] {
            let (status, headers, _) = from_ann(&router, "GET", "/", &[("accept", accept)]).await;
            assert_eq!(status, StatusCode::OK, "own {accept} {cache:?}");
            assert_eq!(headers[header::RETRY_AFTER], "30", "own {accept} {cache:?}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("own {accept}, {cache:?}: {what}"));
            }
            let (status, headers, body) = from_ann(&router, "GET", "/", &[("accept", accept), ("x-relay", "1")]).await;
            assert!(status == StatusCode::OK && body == "Hello, ann.", "relayed {accept} {cache:?}: {status} {body}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("relayed {accept}, {cache:?}: {what}"));
            }
            let (status, headers, body) = from_ann(&router, "GET", "/", &[("accept", accept), ("x-pass", "1")]).await;
            assert!(status == StatusCode::OK && body == "home", "passed {accept} {cache:?}: {status} {body}");
            for name in CDN_OVERRIDES {
                assert_eq!(headers[name], "public, max-age=60", "passed {accept} {cache:?}: the route's 200 keeps {name}");
            }
        }
    }
    assert!(wrong.is_empty(), "a refusal made around another app's answer, open to a CDN: {wrong:#?}");
}

/// Staged middleware that answers with another Corten app's answer to the same request (its
/// method, URI and headers), asked inline on the same poll, as one that consults a second router of
/// the app's own does: as it is, turned into a `200` with `x-ok`, or discarded for the route's own
/// answer with `x-discard`.
pub(super) struct RelaysAnotherApp(pub(super) Router);

impl crate::Middleware for RelaysAnotherApp {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let (ok, discard) = (req.headers().contains_key("x-ok"), req.headers().contains_key("x-discard"));
        let mut asked = Request::builder().method(req.method().clone()).uri(req.uri().clone());
        for (name, value) in req.headers() {
            asked = asked.header(name, value);
        }
        let mut res = self.0.clone().oneshot(asked.body(Body::empty()).unwrap()).await.unwrap();
        if discard {
            return next.run(req).await;
        }
        if ok {
            *res.status_mut() = StatusCode::OK;
        }
        res
    }
}

/// Another Corten app's refusal or failure, relayed inline by a staged middleware, is settled by the
/// marks Corten put on what that app sent, whatever the relaying app's middleware wrote on it: the
/// error page it drew for a refusal (greeting Ann by her cookie), its sign-in redirect, and its JSON
/// for a handler that panicked or passed its deadline go out `private` (`private, no-store` where
/// the middleware named `no-store`), with none of the caching headers a CDN reads first, as they
/// came or turned into a `200`. The route's own answer, given after the middleware discarded the
/// other app's refusal, keeps what the middleware wrote.
#[tokio::test]
async fn another_app_s_refusal_relayed_inline_is_still_not_shared() {
    let other = App::new(Routes::from(
        Table::new()
            .route("/refused", get(|_: RefusedByCookie| async { "never" }))
            .route("/refused/sign-in", get(|_: RefusedOtherwise| async { "never" }))
            .route("/broken", get(broken))
            .route("/late", get(late)),
    ))
    .deadline(Duration::from_millis(50))
    .error_page(greeting_error_page, ())
    .router();
    let home = || get(|| async { "home" });
    let routes = || {
        Table::new().route("/refused", home()).route("/refused/sign-in", home()).route("/broken", home()).route("/late", home())
    };
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes())).middleware((CdnRecaches(cache), RelaysAnotherApp(other.clone()))).router();
        for turned in [&[][..], &[("x-ok", "1")]] {
            let html = [&[("accept", "text/html")][..], turned].concat();
            let (status, headers, body) = from_ann(&router, "GET", "/refused", &html).await;
            assert!(body.contains("Sorry, ann."), "error page {turned:?} {cache:?}: {status} {body}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("error page {turned:?}, {cache:?}: {what}"));
            }
            let (status, headers, _) = from_ann(&router, "GET", "/refused/sign-in", &html).await;
            assert!(status.is_redirection() || status == StatusCode::OK, "sign-in {turned:?} {cache:?}: {status}");
            assert_eq!(headers[header::LOCATION], "/sign-in", "sign-in {turned:?} {cache:?}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("sign-in {turned:?}, {cache:?}: {what}"));
            }
            let json = [&[("accept", "application/json")][..], turned].concat();
            for uri in ["/broken", "/late"] {
                let (status, headers, body) = from_ann(&router, "GET", uri, &json).await;
                assert_eq!(
                    headers[header::CONTENT_TYPE],
                    "application/problem+json",
                    "{uri} {turned:?} {cache:?}: {status} {body}"
                );
                for what in kept_from_cdns(&headers, sent) {
                    wrong.push(format!("{uri} {turned:?}, {cache:?}: {what}"));
                }
            }
        }
        let (status, headers, body) = from_ann(&router, "GET", "/refused", &[("accept", "text/html"), ("x-discard", "1")]).await;
        assert!(status == StatusCode::OK && body == "home", "discarded {cache:?}: {status} {body}");
        for name in CDN_OVERRIDES {
            assert_eq!(headers[name], "public, max-age=60", "discarded {cache:?}: the route's 200 keeps {name}");
        }
    }
    assert!(wrong.is_empty(), "another app's refusal relayed inline, open to a CDN: {wrong:#?}");
}

/// Another Corten app's answer that is one visitor's for a reason its headers do not show (it read
/// a caller, or has the request's nonce, a `Public` page's included), relayed inline by a staged
/// middleware, is that visitor's in the relaying app too, though that app's own request read no
/// caller: `private` whatever the middleware made of its `Cache-Control` (`private, no-store` where
/// it named `no-store`), with none of the caching headers a CDN reads first, as it came or turned
/// into a `200`. The other app's answers nothing made personal (a `Public` page, a plain one),
/// relayed the same way, and the relaying app's own answer given in a personal one's place keep
/// what the middleware wrote (the controls).
#[tokio::test]
async fn another_app_s_personal_answer_relayed_inline_is_still_not_shared() {
    let minute = Duration::from_secs(60);
    let other = App::new(Routes::from(
        Table::new()
            .route("/me", get(my_slips))
            .route("/nonce", get(inline_default_page))
            .route("/nonce-public", get(inline_page))
            .route(
                "/public",
                get(move |req: Req| async move { Public::new(minute, req.test_page_for("Home", html! { <p>"home"</p> })) }),
            )
            .route("/plain", get(|| async { "plain" })),
    ))
    .router();
    let home = || get(|| async { "home" });
    let routes = || {
        Table::new()
            .route("/me", home())
            .route("/nonce", home())
            .route("/nonce-public", home())
            .route("/public", home())
            .route("/plain", home())
    };
    let viewer: &[(&'static str, &'static str)] = &[("viewer", "ann")];
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes())).middleware((CdnRecaches(cache), RelaysAnotherApp(other.clone()))).router();
        for turned in [&[][..], &[("x-ok", "1")]] {
            for (uri, asked) in [("/me", viewer), ("/nonce", &[]), ("/nonce-public", &[])] {
                let asked = [asked, turned].concat();
                let (status, headers) = asked_for(&router, uri, &asked).await;
                assert_eq!(status, StatusCode::OK, "{uri} {asked:?} {cache:?}");
                for what in kept_from_cdns(&headers, sent) {
                    wrong.push(format!("{uri} {turned:?}, {cache:?}: {what}"));
                }
            }
        }
        for (uri, asked) in [("/public", &[][..]), ("/plain", &[]), ("/me", &[("viewer", "ann"), ("x-discard", "1")])] {
            let (status, headers) = asked_for(&router, uri, asked).await;
            assert_eq!(status, StatusCode::OK, "{uri} {asked:?} {cache:?}");
            for name in CDN_OVERRIDES {
                if headers.get(name).is_none_or(|value| value != "public, max-age=60") {
                    wrong.push(format!("{uri} {asked:?}, {cache:?}: nothing made it personal, and it lost {name}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "another app's personal answer relayed inline, open to a CDN: {wrong:#?}");
}

/// Staged middleware that takes every `Set-Cookie` off the answer it is given, keeping the rest of
/// it in place, or with `x-fresh` sends a new answer in its place with the same status, headers
/// (but the cookie) and body.
struct TakesTheCookieOff;

impl crate::Middleware for TakesTheCookieOff {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let fresh = req.headers().contains_key("x-fresh");
        let mut res = next.run(req).await;
        res.headers_mut().remove(header::SET_COOKIE);
        if !fresh {
            return res;
        }
        let (parts, body) = res.into_parts();
        let body = body.collect().await.unwrap().to_bytes();
        let mut made = crate::response::Response::new(Body::from(body));
        *made.status_mut() = parts.status;
        *made.headers_mut() = parts.headers;
        made
    }
}

/// Another Corten app's answer that sets a cookie is that visitor's, and stays so when a staged
/// middleware of the app that relays it inline takes the cookie off and keeps the rest in place:
/// with no `Cache-Control` of its own, with one the handler wrote, and with a `Cache` mark, it goes
/// out `private` whatever the outer middleware made of its `Cache-Control` (`private, no-store`
/// where it named `no-store`), with none of the caching headers a CDN reads first, and with the
/// same body. The same body sent in a fresh answer in its place, and another app's answer that set
/// no cookie relayed the same way, keep what the middleware wrote (the controls).
#[tokio::test]
async fn another_app_s_answer_that_sets_a_cookie_stays_personal_without_it() {
    let minute = Duration::from_secs(60);
    let other = App::new(Routes::from(
        Table::new()
            .route("/cookie", get(|| async { ([(header::SET_COOKIE, "session=ann")], "ann's") }))
            .route(
                "/cookie-said",
                get(|| async { ([(header::CACHE_CONTROL, "public, max-age=60"), (header::SET_COOKIE, "session=ann")], "ann's") }),
            )
            .route(
                "/cookie-typed",
                get(move || async move { (Cache::public(minute), [(header::SET_COOKIE, "session=ann")], "ann's") }),
            )
            .route("/plain", get(|| async { "ann's" })),
    ))
    .router();
    let home = || get(|| async { "home" });
    let routes = || {
        Table::new().route("/cookie", home()).route("/cookie-said", home()).route("/cookie-typed", home()).route("/plain", home())
    };
    // Without a `Cookie`, so that nothing but the answer's own cookie makes it personal.
    let asked = |router: &Router, uri: &'static str, fresh: bool| {
        let mut req = Request::get(uri);
        if fresh {
            req = req.header("x-fresh", "1");
        }
        let router = router.clone();
        async move {
            let (parts, body) = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
            (parts.status, parts.headers, String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned())
        }
    };
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes()))
            .middleware((CdnRecaches(cache), TakesTheCookieOff, RelaysAnotherApp(other.clone())))
            .router();
        for (uri, fresh, personal) in [
            ("/cookie", false, true),
            ("/cookie-said", false, true),
            ("/cookie-typed", false, true),
            ("/cookie", true, false),
            ("/cookie-said", true, false),
            ("/cookie-typed", true, false),
            ("/plain", false, false),
        ] {
            let (status, headers, body) = asked(&router, uri, fresh).await;
            if status != StatusCode::OK || body != "ann's" || headers.contains_key(header::SET_COOKIE) {
                wrong.push(format!("{uri} fresh {fresh}, {cache:?}: {status} {body:?} {headers:?}"));
                continue;
            }
            if personal {
                wrong.extend(kept_from_cdns(&headers, sent).into_iter().map(|what| format!("{uri}, {cache:?}: {what}")));
            } else {
                for name in CDN_OVERRIDES {
                    if headers.get(name).is_none_or(|value| value != "public, max-age=60") {
                        wrong.push(format!("{uri} fresh {fresh}, {cache:?}: nothing made it personal, and it lost {name}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "another app's cookie-setting answer relayed inline without its cookie, open to a CDN: {wrong:#?}");
}

/// The same for another Corten app's unstaged route: its answer that sets a cookie (with nothing said
/// of caching, with a shared `Cache-Control` and a CDN's lifetime, with a private one) stays that
/// visitor's when a staged middleware of the app that relays it inline takes the cookie off and
/// rewrites its caching headers: `private` whatever that middleware made of its `Cache-Control`
/// (`private, no-store` where it named `no-store`), with none of the caching headers a CDN reads
/// first, and with the same body. The same body sent in a fresh answer in its place, and the
/// unstaged answer that set no cookie relayed the same way, keep what the middleware wrote (the
/// controls).
#[tokio::test]
async fn another_app_s_unstaged_answer_that_sets_a_cookie_stays_personal_without_it() {
    let other = App::new(super::unstaged::unstaged_url::router()).router();
    let home = || get(|| async { "home" });
    let routes = || {
        Table::new()
            .route("/cookie", home())
            .route("/shared-cookie", home())
            .route("/private-cookie", home())
            .route("/ping", home())
    };
    // Without a `Cookie`, so that nothing but the answer's own cookie makes it personal.
    let asked = |router: &Router, uri: &'static str, fresh: bool| {
        let mut req = Request::get(uri);
        if fresh {
            req = req.header("x-fresh", "1");
        }
        let router = router.clone();
        async move {
            let (parts, body) = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
            (parts.status, parts.headers, String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned())
        }
    };
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes()))
            .middleware((CdnRecaches(cache), TakesTheCookieOff, RelaysAnotherApp(other.clone())))
            .router();
        for (uri, said, fresh, personal) in [
            ("/cookie", "seen", false, true),
            ("/shared-cookie", "id", false, true),
            ("/private-cookie", "id", false, true),
            ("/cookie", "seen", true, false),
            ("/shared-cookie", "id", true, false),
            ("/private-cookie", "id", true, false),
            ("/ping", "pong", false, false),
        ] {
            let (status, headers, body) = asked(&router, uri, fresh).await;
            if status != StatusCode::OK || body != said || headers.contains_key(header::SET_COOKIE) {
                wrong.push(format!("{uri} fresh {fresh}, {cache:?}: {status} {body:?} {headers:?}"));
                continue;
            }
            if personal {
                wrong.extend(kept_from_cdns(&headers, sent).into_iter().map(|what| format!("{uri}, {cache:?}: {what}")));
            } else {
                for name in CDN_OVERRIDES {
                    if headers.get(name).is_none_or(|value| value != "public, max-age=60") {
                        wrong.push(format!("{uri} fresh {fresh}, {cache:?}: nothing made it personal, and it lost {name}"));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "another app's unstaged cookie-setting answer relayed inline without its cookie, open to a CDN: {wrong:#?}"
    );
}

/// Another Corten app's routes that fail as the query says ([`AnyFailure`]): each but the last is
/// one visitor's for a reason of its own (it read a caller, in middleware as [`CdnWrites`] does; it
/// sets a cookie; it is a `Public` answer to a request with credentials; it drew a form's new
/// submit key), and the last is no one's.
#[crate::routes]
mod failing_url {
    #[route("/caller", get = fails, without(error_pages))]
    pub struct ByCaller;
    #[route("/cookie", get = fails_with_a_cookie, without(error_pages))]
    pub struct ByCookie;
    #[route("/public", get = fails_marked_public, without(error_pages))]
    pub struct ByCredentials;
    #[route("/key", get = fails_with_a_key, without(error_pages))]
    pub struct ByKey;
    #[route("/nobody", get = fails, without(error_pages))]
    pub struct NoOnes;
}

/// The ways a failure can be made that the error page replaces, as [`failing_url`]'s queries.
const FAILURES: [&str; 4] = ["empty", "text", "error", "status"];

/// A `404` as `uri`'s query says: with no body, as plain text, or an [`Error`] with a message or
/// with its status alone.
struct AnyFailure(crate::response::Response);

impl AnyFailure {
    fn of(uri: &http::Uri) -> Self {
        let status = StatusCode::NOT_FOUND;
        let mut res = match uri.query() {
            Some("empty") => status.into_response(),
            Some("text") => (status, "for ann").into_response(),
            Some("error") => Error::new("for ann").with_status(status).into_response(),
            Some("status") => Error::status(status).into_response(),
            other => panic!("{other:?}"),
        };
        res.headers_mut().insert("x-request-id", HeaderValue::from_static("7"));
        AnyFailure(res)
    }
}

impl IntoResponse for AnyFailure {
    fn into_response(self) -> crate::response::Response {
        self.0
    }
}

impl crate::answer::Answer for AnyFailure {
    const FORMAT: crate::answer::Format = crate::answer::Format::Html;
    const KEEPS_STAGES: bool = false;
    type Inputs = crate::answer::AnyInputs;
    type Rows = crate::answer::NotAFeed;
    type Kind = crate::answer::AnyAnswer;
}

async fn fails(uri: http::Uri) -> AnyFailure {
    AnyFailure::of(&uri)
}

async fn fails_with_a_cookie(uri: http::Uri) -> AnyFailure {
    AnyFailure(([(header::SET_COOKIE, "session=ann")], AnyFailure::of(&uri)).into_response())
}

async fn fails_marked_public(uri: http::Uri) -> AnyFailure {
    AnyFailure((Cache::public(Duration::from_secs(60)), AnyFailure::of(&uri)).into_response())
}

async fn fails_with_a_key(uri: http::Uri) -> AnyFailure {
    let _ = crate::SubmitKey::field(KeyedWrite::FIELDS.submit).to_html();
    AnyFailure::of(&uri)
}

/// The app whose failures [`FailsAsAnother`] relays.
pub(super) fn failing_app() -> Router {
    App::new(failing_url::router()).middleware(CdnWrites).router()
}

/// `other`'s failure for `req`, whose `x-fails` names the route that makes it, without the cookie it
/// sets. The caller or the credentials that make it one visitor's are on the request to `other`
/// alone, so nothing but the answer's own mark says so here.
fn failure_of(other: &Router, req: &Request) -> impl std::future::Future<Output = Response> + Send + use<> {
    let uri = req.headers()["x-fails"].to_str().unwrap();
    let mut asked = Request::builder().method(req.method().clone()).uri(uri);
    if uri.starts_with("/caller") {
        asked = asked.header("viewer", "ann");
    } else if uri.starts_with("/public") {
        asked = asked.header(header::COOKIE, "session=ann");
    }
    let answer = other.clone().oneshot(asked.body(Body::empty()).unwrap());
    async move {
        let mut res = answer.await.unwrap();
        res.headers_mut().remove(header::SET_COOKIE);
        res
    }
}

/// Staged middleware that answers with another Corten app's failure ([`failure_of`]), but for a
/// request to `/handler`, whose route relays it itself.
pub(super) struct FailsAsAnother(pub(super) Router);

impl crate::Middleware for FailsAsAnother {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        if req.uri().path() == "/handler" {
            return next.run(req).await;
        }
        let answer = failure_of(&self.0, &req);
        drop(req);
        answer.await
    }
}

/// An error page whose own `Cache-Control` is the state's.
async fn error_page_that_says(
    _: Failure,
    req: Req,
    crate::extract::State(says): crate::extract::State<Option<&'static str>>,
) -> HtmlResult {
    req.test_page("Sorry", html! { <p>"sorry"</p> }).map(|mut page| {
        if let Some(says) = says {
            page.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(says));
        }
        page
    })
}

/// Another Corten app's failure that is one visitor's, relayed inline by a staged middleware or a
/// route's handler, is that visitor's too once the relaying app's error page takes its place: the
/// page (or the PWA's offline page, a `200`) goes out `private`, whatever it says of caching itself
/// and with no default `Cache-Control` too, with none of the caching headers a CDN reads first,
/// which a middleware wrote on the failure. In place of one that drew a form's new submit key it has
/// no lifetime of its own either, as when no app relays it. A third app that relays the page inline
/// settles it the same way. The page in place of a failure nothing made personal keeps what it says
/// and what the middleware wrote (the controls).
#[tokio::test]
async fn the_error_page_in_place_of_another_app_s_personal_failure_is_not_shared() {
    let other = failing_app();
    let mut wrong = Vec::new();
    for says in [None, Some("public, max-age=60"), Some("private, max-age=60"), Some("no-store")] {
        for opted_out in [false, true] {
            let policy = || match opted_out {
                true => crate::security::Policy::new().without_default_cache_control(),
                false => crate::security::Policy::new(),
            };
            let theirs = other.clone();
            let handler = get(move |req: Request| failure_of(&theirs, &req));
            let router = App::new(Routes::from(Table::new().route("/handler", handler)))
                .policy(policy())
                .pwa(crate::pwa::Pwa::new(crate::pwa::Manifest::new("A", "A")))
                .error_page(error_page_that_says, says)
                .middleware((CdnRecaches(None), FailsAsAnother(other.clone())))
                .router();
            let third = App::new(Routes::from(Table::new()))
                .policy(policy())
                .middleware((CdnRecaches(says), RelaysAnotherApp(router.clone())))
                .router();
            for (at, from) in ["/", "/handler", "/offline"]
                .into_iter()
                .flat_map(|at| ["/caller", "/cookie", "/public", "/key", "/nobody"].map(|from| (at, from)))
            {
                for asked in [("GET", "accept", "text/html"), ("HEAD", "accept", "text/html"), ("GET", "corten", "nav")] {
                    for got in error_pages_open_to_a_cache(&router, at, from, asked, (says, false), opted_out).await {
                        wrong.push(format!("{asked:?} {at}, saying {says:?}, opted out {opted_out}: {got}"));
                    }
                    // The page's own answer to a `HEAD` has no body, so the third app draws its page
                    // in place of it, which keeps that it is `no-store` or `private` and nothing else
                    // it said: a failure that says either itself is never replaced by a page that may
                    // be shared, no one's included, nor keeps the CDN headers written beside it.
                    let named = asked.0 == "HEAD" && matches!(says, Some("private, max-age=60" | "no-store"));
                    let says = match says {
                        Some("private, max-age=60") if asked.0 == "HEAD" => Some("private, no-cache"),
                        Some("public, max-age=60") if asked.0 == "HEAD" => None,
                        says => says,
                    };
                    for got in error_pages_open_to_a_cache(&third, at, from, asked, (says, named), opted_out).await {
                        wrong.push(format!("{asked:?} {at}, saying {says:?}, opted out {opted_out}, relayed again: {got}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "error pages in place of another app's failures, open to a cache: {wrong:#?}");
}

/// What is wrong with the error page `router` sends at `at` in place of each kind of failure
/// ([`FAILURES`]) that `from`, a route of [`failing_url`]'s, makes, when the page's own
/// `Cache-Control` is `says`: one visitor's kept from every shared cache, and so is no one's where
/// the failure `named` `private` or `no-store` itself, else sent as it was.
async fn error_pages_open_to_a_cache(
    router: &Router,
    at: &str,
    from: &str,
    (method, name, value): (&str, &str, &str),
    (says, named): (Option<&str>, bool),
    opted_out: bool,
) -> Vec<String> {
    let mut wrong = Vec::new();
    for kind in FAILURES {
        let fails = format!("{from}?{kind}");
        let req = Request::builder().method(method).uri(at).header("x-fails", &fails).header(name, value);
        let (parts, body) = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
        let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
        let status = if at == "/offline" && method == "GET" { StatusCode::OK } else { StatusCode::NOT_FOUND };
        assert_eq!(parts.status, status, "{method} {at} {fails}");
        assert!(method == "HEAD" || body.contains("sorry"), "{method} {at} {fails}: the error page: {body}");
        assert!(!body.contains("for ann"), "{method} {at} {fails}: none of the failure's text: {body}");
        assert_eq!(parts.headers["x-request-id"], "7", "{method} {at} {fails}: the failure's own header");
        let cache = parts.headers.get(header::CACHE_CONTROL).map(|cache| cache.to_str().unwrap());
        if from == "/nobody" && !named {
            let sent = says.or((!opted_out).then_some("private, no-cache"));
            let kept = |name: &&str| parts.headers.get(*name).is_some_and(|value| value == "public, max-age=60");
            if cache != sent || !CDN_OVERRIDES.iter().all(kept) {
                wrong.push(format!("{fails}: nothing made it personal, and it was sent {:?}", parts.headers));
            }
        } else if cache.is_none() {
            wrong.push(format!("{fails}: no Cache-Control"));
        } else {
            let sent = match says {
                Some("no-store") => "private, no-store",
                // The browser's own lifetime is no shared cache's.
                Some("private, max-age=60") if from != "/key" => "private, max-age=60",
                _ => "private, no-cache",
            };
            wrong.extend(kept_from_cdns(&parts.headers, sent).into_iter().map(|got| format!("{fails}: {got}")));
        }
    }
    wrong
}

/// One app's failure whose `Cache-Control` lines are the query's number of [`SAID`]'s: with the
/// error page in its place, and as made for an app that relays it.
#[crate::routes]
mod said_url {
    #[route("/said", get = fails_saying)]
    pub struct Said;
    #[route("/said/plain", get = fails_saying, without(error_pages))]
    pub struct SaidPlain;
    #[route("/said/sign-in", get = refuses_saying)]
    pub struct SaidSignIn;
}

/// The `Cache-Control` lines a failure may have, and what they say of it: `private` in any form a
/// reader could take as that, `no-store` the same way, or neither.
const SAID: &[(&[&[u8]], Says)] = &[
    (&[b"private"], Says::Private),
    (&[b"PRIVATE, max-age=600"], Says::Private),
    // A shared cache may keep an answer but for the field this names; one that reads no value
    // keeps none of it, so none may.
    (&[b"private=\"set-cookie\""], Says::Private),
    (&[b"public, max-age=60, private"], Says::Private),
    (&[b"private, public"], Says::Private),
    (&[b"public, max-age=60", b"Private"], Says::Private),
    (&[b"s-maxage=60, note=\"a, private\""], Says::Private),
    (&[b"max-age=60, note=\"open", b"private\""], Says::Private),
    (&[b"private, note=\"\xff\""], Says::Private),
    (&[b"private, no-store"], Says::PrivateNoStore),
    (&[b"no-store", b"private"], Says::PrivateNoStore),
    (&[b"must-understand, no-store, private=\"x\""], Says::PrivateNoStore),
    (&[b"no-store"], Says::NoStore),
    (&[], Says::Neither),
    (&[b"no-cache"], Says::Neither),
    (&[b"public, max-age=60"], Says::Neither),
    (&[b"max-age=0, s-maxage=0"], Says::Neither),
    // On an earlier line only.
    (&[b"private", b"max-age=60"], Says::Private),
    (&[b"no-store", b"max-age=60"], Says::NoStore),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Says {
    Private,
    PrivateNoStore,
    NoStore,
    Neither,
}

/// `res` with the `Cache-Control` lines `uri`'s query names.
fn saying(uri: &http::Uri, mut res: crate::response::Response) -> AnyFailure {
    let (lines, _) = SAID[uri.query().unwrap().parse::<usize>().unwrap()];
    for line in lines {
        res.headers_mut().append(header::CACHE_CONTROL, HeaderValue::from_bytes(line).unwrap());
    }
    res.headers_mut().insert("x-request-id", HeaderValue::from_static("7"));
    AnyFailure(res)
}

async fn fails_saying(uri: http::Uri) -> AnyFailure {
    saying(&uri, (StatusCode::NOT_FOUND, "for ann").into_response())
}

async fn refuses_saying(uri: http::Uri) -> AnyFailure {
    saying(&uri, crate::Refused::sign_in(&super::caller::caller_url::SignIn).into_response())
}

/// An error page with the state's `Cache-Control` and `CDN-Cache-Control`.
async fn error_page_with(
    _: Failure,
    req: Req,
    crate::extract::State((says, cdn)): crate::extract::State<(Option<&'static str>, Option<&'static str>)>,
) -> HtmlResult {
    req.test_page("Sorry", html! { <p>"sorry"</p> }).map(|mut page| {
        if let Some(says) = says {
            page.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(says));
        }
        if let Some(cdn) = cdn {
            page.headers_mut().insert("cdn-cache-control", HeaderValue::from_static(cdn));
        }
        page
    })
}

/// A failure that says `private` or `no-store` itself, on any line and in any form a reader could
/// take as that ([`SAID`]), is never replaced by an error page (or the PWA's offline page) a shared
/// cache may keep: the page goes out `private, no-cache`, or `private, no-store` where either names
/// that, whatever it says of caching itself (but for its own `no-transform`) and with no default
/// `Cache-Control` too, whether this app's handler failed or another app's that a middleware or a
/// handler here relays inline. No caching header a CDN reads first is sent, whether the page or the
/// app's middleware wrote it and whichever of them is the stricter: a lifetime in either would open
/// the page to that CDN, and one that keeps it out adds nothing to `private`. A failure that says
/// neither gets the page as the page says (the controls).
#[tokio::test]
async fn the_error_page_in_place_of_a_failure_that_says_private_is_private() {
    let other = App::new(said_url::router()).policy(crate::security::Policy::new().without_default_cache_control()).router();
    let mut wrong = Vec::new();
    for page in [None, Some("public, max-age=60"), Some("private, max-age=60"), Some("no-store"), Some("no-transform")] {
        for (opted_out, page_cdn, written) in [
            (false, None, false),
            (false, Some("max-age=7"), false),
            (false, Some("max-age=7"), true),
            (false, Some("no-store"), true),
            (true, None, false),
            (true, Some("max-age=7"), false),
            (true, None, true),
            (true, Some("max-age=7"), true),
            (true, Some("no-store"), true),
        ] {
            let app = |relays: bool| {
                let policy = crate::security::Policy::new();
                let theirs = other.clone();
                let handler = Table::new().route("/handler", get(move |req: Request| failure_of(&theirs, &req)));
                let app = App::new(if relays { Routes::from(handler) } else { said_url::router() })
                    .policy(if opted_out { policy.without_default_cache_control() } else { policy })
                    .pwa(crate::pwa::Pwa::new(crate::pwa::Manifest::new("A", "A")))
                    .error_page(error_page_with, (page, page_cdn));
                match (written, relays) {
                    (true, true) => app.middleware((CdnWrites, FailsAsAnother(other.clone()))).router(),
                    (true, false) => app.middleware(CdnWrites).router(),
                    (false, true) => app.middleware(FailsAsAnother(other.clone())).router(),
                    (false, false) => app.router(),
                }
            };
            let (own, relaying) = (app(false), app(true));
            for (at, (index, (_, said))) in ["/said", "/said/sign-in", "/", "/handler", "/offline"]
                .into_iter()
                .flat_map(|at| SAID.iter().enumerate().map(move |said| (at, said)))
            {
                for (method, name, value) in
                    [("GET", "accept", "text/html"), ("HEAD", "accept", "text/html"), ("GET", "corten", "nav")]
                {
                    let what = format!(
                        "{method} {name}: {value} {at}, failure {index} ({said:?}), page {page:?}, opted out {opted_out}, CDN header by the page {page_cdn:?}, by middleware {written}"
                    );
                    let (router, uri) =
                        if at.starts_with("/said") { (&own, format!("{at}?{index}")) } else { (&relaying, at.into()) };
                    let req = Request::builder()
                        .method(method)
                        .uri(uri)
                        .header("x-fails", format!("/said/plain?{index}"))
                        .header(name, value);
                    let (parts, body) = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
                    let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
                    assert!(!body.contains("for ann"), "{what}: {body}");
                    assert_eq!(parts.headers["x-request-id"], "7", "{what}");
                    let cache: Vec<_> =
                        parts.headers.get_all(header::CACHE_CONTROL).iter().map(|v| v.to_str().unwrap()).collect();
                    let cdn = parts.headers.get("cdn-cache-control").map(|v| v.to_str().unwrap());
                    let others = CDN_OVERRIDES.into_iter().filter(|name| parts.headers.contains_key(*name)).count();
                    let never = matches!(said, Says::PrivateNoStore | Says::NoStore);
                    let (sent, sent_cdn) = if at == "/said/sign-in" {
                        // A refusal's redirect is never shared, whatever anything wrote on it.
                        assert_ne!(parts.status, StatusCode::NOT_FOUND, "{what}");
                        (Some(if never { "private, no-store" } else { "private, no-cache" }), None)
                    } else {
                        let offline = at == "/offline" && method == "GET";
                        assert_eq!(parts.status, if offline { StatusCode::OK } else { StatusCode::NOT_FOUND }, "{what}");
                        assert!(method == "HEAD" || body.contains("sorry"), "{what}: {body}");
                        let of_failure = written.then_some("public, max-age=60");
                        match (said, page) {
                            (Says::Neither, _) => (page.or((!opted_out).then_some("private, no-cache")), page_cdn.or(of_failure)),
                            (Says::Private, Some("no-transform")) => (Some("private, no-cache, no-transform"), None),
                            (_, Some("no-transform")) => (Some("private, no-store, no-transform"), None),
                            (Says::Private, page) if page != Some("no-store") => (Some("private, no-cache"), None),
                            // `private` too for a bare `no-store`, which some CDNs ignore.
                            _ => (Some("private, no-store"), None),
                        }
                    };
                    let all_gone = sent_cdn.is_some() || others == 0;
                    if cache != Vec::from_iter(sent) || cdn != sent_cdn || !all_gone {
                        wrong.push(format!(
                            "{what}: Cache-Control {cache:?}, not {sent:?}; CDN-Cache-Control {cdn:?}, not {sent_cdn:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} error pages not as the failure said: {wrong:#?}", wrong.len());
}

/// A caching header a CDN reads first that names `private` or `no-store` on a failure keeps the
/// error page from every shared cache, whatever lifetime the page gives a CDN. It says nothing to
/// the browser, whose cache only a `no-store` in the failure's or the page's `Cache-Control` closes:
/// an app whose middleware writes `CDN-Cache-Control: no-store` on every answer keeps `no-cache` on
/// its error pages. One that names neither is sent as it was, or as the page set it (the controls).
#[tokio::test]
async fn a_failure_whose_cdn_header_keeps_it_out_keeps_the_error_page_out() {
    let mut wrong = Vec::new();
    for name in CDN_OVERRIDES {
        for (line, sent) in [
            ("private", Some("private, no-cache")),
            ("max-age=60, Private", Some("private, no-cache")),
            ("no-store", Some("private, no-cache")),
            ("max-age=60", None),
        ] {
            let fails = move || async move {
                AnyFailure((StatusCode::NOT_FOUND, [(name, line), ("cache-control", "max-age=60")], "for ann").into_response())
            };
            let router = App::new(Routes::from(Table::new().route("/", get(fails))))
                .policy(crate::security::Policy::new().without_default_cache_control())
                .error_page(error_page_with, (Some("public, max-age=60"), Some("max-age=7")))
                .router();
            let (status, headers, body) = from_ann(&router, "GET", "/", &[("accept", "text/html")]).await;
            assert!(status == StatusCode::NOT_FOUND && body.contains("sorry"), "{name}: {line}: {status} {body}");
            match sent {
                Some(sent) => {
                    let left: Vec<_> = CDN_OVERRIDES.into_iter().filter(|name| headers.contains_key(*name)).collect();
                    if headers[header::CACHE_CONTROL] != sent || !left.is_empty() {
                        wrong.push(format!("{name}: {line}: {:?}, still with {left:?}", headers[header::CACHE_CONTROL]));
                    }
                }
                None => {
                    assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60", "{name}: {line}");
                    assert_eq!(headers["cdn-cache-control"], "max-age=7", "{name}: {line}");
                    assert!(name == "cdn-cache-control" || headers[name] == line, "{name}: {line}: {headers:?}");
                }
            }
        }
    }
    // A middleware that keeps every answer from a CDN, and says nothing else.
    struct NoCdn;
    impl crate::Middleware for NoCdn {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            res.headers_mut().insert("cdn-cache-control", HeaderValue::from_static("no-store"));
            res
        }
    }
    for opted_out in [false, true] {
        for (failure, page, sent) in [
            (None, None, "private, no-cache"),
            (None, Some("public, max-age=60"), "private, no-cache"),
            (None, Some("private, max-age=60"), "private, no-cache"),
            (None, Some("no-store"), "private, no-store"),
            (Some("private"), None, "private, no-cache"),
            (Some("no-store"), None, "private, no-store"),
        ] {
            let fails = move || async move {
                let mut res = (StatusCode::NOT_FOUND, "for ann").into_response();
                if let Some(says) = failure {
                    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(says));
                }
                AnyFailure(res)
            };
            let policy = crate::security::Policy::new();
            let router = App::new(Routes::from(Table::new().route("/", get(fails))))
                .policy(if opted_out { policy.without_default_cache_control() } else { policy })
                .error_page(error_page_with, (page, None))
                .middleware(NoCdn)
                .router();
            let (_, headers, body) = from_ann(&router, "GET", "/", &[("accept", "text/html")]).await;
            assert!(body.contains("sorry"), "{body}");
            if headers[header::CACHE_CONTROL] != sent || headers.contains_key("cdn-cache-control") {
                wrong.push(format!("opted out {opted_out}, failure {failure:?}, page {page:?}: {headers:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// An error page that redirects, or fails and is sent as plain text, in place of a failure that is
/// one visitor's (another Corten app's, relayed inline) or says `private` itself is as private as
/// one that draws a page. The redirect in place of any other failure is sent as the page made it;
/// the plain text is never shared, whatever it is in place of.
#[tokio::test]
async fn an_error_page_that_redirects_or_fails_is_private_where_the_failure_was() {
    async fn goes_to_sign_in(_: Failure, req: Req) -> HtmlResult {
        req.redirect(&super::caller::caller_url::SignIn)
    }
    async fn breaks(_: Failure, _: Req) -> HtmlResult {
        Err(Error::new("the error page broke"))
    }
    let theirs = failing_app();
    let said = App::new(said_url::router()).policy(crate::security::Policy::new().without_default_cache_control()).router();
    let mut wrong = Vec::new();
    for redirects in [true, false] {
        let app = |other: &Router, says: Option<&'static str>| {
            let app = App::new(Routes::from(Table::new())).policy(crate::security::Policy::new().without_default_cache_control());
            let app = if redirects { app.error_page(goes_to_sign_in, ()) } else { app.error_page(breaks, ()) };
            // What the relaying app's own middleware writes on the failure.
            app.middleware((CdnRecaches(says), FailsAsAnother(other.clone()))).router()
        };
        for (other, from, says, personal) in [
            (&theirs, "/caller?text", None, true),
            (&theirs, "/cookie?text", None, true),
            (&theirs, "/public?text", None, true),
            (&theirs, "/key?text", None, true),
            (&said, "/said/plain?13", Some("private"), true),
            (&said, "/said/plain?13", None, false),
        ] {
            for (method, name, value) in
                [("GET", "accept", "text/html"), ("HEAD", "accept", "text/html"), ("GET", "corten", "nav")]
            {
                let what = format!("redirects {redirects}, {from} saying {says:?}, {method} {name}: {value}");
                let req = Request::builder().method(method).uri("/").header("x-fails", from).header(name, value);
                let (parts, body) = app(other, says).oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
                let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
                assert_eq!(parts.headers["x-request-id"], "7", "{what}");
                assert!(!body.contains("for ann"), "{what}: {body}");
                if redirects {
                    assert!(
                        parts.headers.contains_key("location") || parts.headers.contains_key("corten-location"),
                        "{what}: {parts:?}"
                    );
                } else {
                    assert_eq!(parts.status, StatusCode::NOT_FOUND, "{what}");
                    assert!(method == "HEAD" || body.starts_with("The page could not be shown."), "{what}: {body}");
                }
                let cache = parts.headers.get(header::CACHE_CONTROL).map(|cache| cache.to_str().unwrap());
                let cdn = CDN_OVERRIDES.into_iter().filter(|name| parts.headers.contains_key(*name)).count();
                let sent = if personal || !redirects { (Some("private, no-cache"), 0) } else { (None, CDN_OVERRIDES.len()) };
                if (cache, cdn) != sent {
                    wrong.push(format!("{what}: Cache-Control {cache:?} and {cdn} CDN headers, not {sent:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Staged middleware that answers with a typed refusal turned into a `200`, made before the request's
/// stages ran (when the app was built, held here) or, with `x-spawned`, on another thread.
struct AnswersAMadeRefusal(std::sync::Mutex<Vec<crate::response::Response>>);

impl crate::Middleware for AnswersAMadeRefusal {
    async fn call(&self, req: Request, _: impl crate::middleware::Next) -> crate::response::Response {
        let mut res = if req.headers().contains_key("x-spawned") {
            tokio::task::spawn_blocking(|| crate::Refused::too_many(Duration::from_secs(30)).into_response()).await.unwrap()
        } else {
            self.0.lock().unwrap().pop().expect("a refusal made before the stages")
        };
        *res.status_mut() = StatusCode::OK;
        res
    }
}

/// A typed refusal is never shared wherever and whenever it was made: one a middleware made before
/// the request's stages ran, or on another thread, and answers with as a `200` goes out `private`
/// (`private, no-store` where another middleware named `no-store`), with none of the caching
/// headers a CDN reads first, in every form a client asks for.
#[tokio::test]
async fn a_refusal_made_outside_the_stages_is_still_not_shared() {
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let made = (0..2).map(|_| crate::Refused::too_many(Duration::from_secs(30)).into_response()).collect();
        let router = App::new(Routes::from(Table::new().route("/", get(|| async { "never" }))))
            .middleware((CdnRecaches(cache), AnswersAMadeRefusal(std::sync::Mutex::new(made))))
            .router();
        for spawned in [false, true] {
            for accept in ["text/html", "application/json"] {
                let spawned_by: &[(&'static str, &'static str)] = if spawned { &[("x-spawned", "1")] } else { &[] };
                let asked = [&[("accept", accept)][..], spawned_by].concat();
                let (status, headers, _) = from_ann(&router, "GET", "/", &asked).await;
                assert_eq!(status, StatusCode::OK, "spawned {spawned} {accept} {cache:?}");
                assert_eq!(headers[header::RETRY_AFTER], "30", "spawned {spawned} {accept} {cache:?}");
                for what in kept_from_cdns(&headers, sent) {
                    wrong.push(format!("spawned {spawned} {accept}, {cache:?}: {what}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "a refusal made outside the stages, open to a CDN: {wrong:#?}");
}

/// Staged middleware that, with `x-drop`, makes the route's future and drops it unpolled, then answers
/// with an empty `404` of its own.
struct DropsTheRoute;

impl crate::Middleware for DropsTheRoute {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        if req.headers().contains_key("x-drop") {
            drop(next.run(req));
            return StatusCode::NOT_FOUND.into_response();
        }
        next.run(req).await
    }
}

/// A middleware that makes the route's future and drops it before it answers has not let the
/// router answer, even where the router's own failure would have: its own empty `404`, and the
/// error page in its place, keep what a staged middleware wrote (the page, unless that is
/// `no-store`), as a handler's own `404` does, for
/// an unknown URL, a method the route lacks or no route has, a named post the page has none of, and
/// a path under an API's prefix that a route outside it matched.
#[tokio::test]
async fn a_route_a_middleware_drops_unpolled_has_not_answered() {
    let routes = || {
        Table::new()
            .route("/", get(|| async { "home" }).post(|| async { "saved" }).named("save"))
            .route("/form", crate::router::post(|| async { "saved" }))
    };
    let mut wrong = Vec::new();
    for cache in [None, Some("public, max-age=60"), Some("no-store")] {
        let router = App::new(Routes::from(routes())).middleware((CdnRecaches(cache), DropsTheRoute)).router();
        for (method, uri) in [("GET", "/nowhere"), ("GET", "/form"), ("PATCH", "/"), ("POST", "/?do=sell")] {
            let asked = [("accept", "text/html"), ("sec-fetch-site", "same-origin"), ("x-drop", "1")];
            let (status, headers, _) = from_ann(&router, method, uri, &asked).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri} {cache:?}");
            for what in not_an_own_failure_s_page(&headers, cache) {
                wrong.push(format!("{method} {uri}, {cache:?}: {what}"));
            }
        }
    }
    // As JSON it is the failure itself, not a page in its place, and goes out as it was written.
    #[cfg(feature = "json")]
    for (cache, own) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "public, max-age=60"), (Some("no-store"), "no-store")]
    {
        let api = App::new(Routes::new().__route::<AnywhereRest>(crate::Methods::reads(get(|| async { "page" }))))
            .api::<ApiItems>(|items| items.route::<ApiItem>(crate::Methods::reads(get(|| async { "item" }))))
            .middleware((CdnRecaches(cache), DropsTheRoute))
            .router();
        let asked = [("accept", "application/json"), ("x-drop", "1")];
        let (status, headers, _) = from_ann(&api, "GET", "/api/items/7/more", &asked).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "api {cache:?}");
        if headers[header::CACHE_CONTROL] != own {
            wrong.push(format!("api, {cache:?}: Cache-Control {:?}", headers[header::CACHE_CONTROL]));
        }
        for name in CDN_OVERRIDES {
            if headers.get(name).is_none_or(|value| value != "public, max-age=60") {
                wrong.push(format!("api, {cache:?}: lost {name}"));
            }
        }
    }
    assert!(wrong.is_empty(), "a middleware's own 404 after it dropped the route unpolled: {wrong:#?}");
}

/// Staged middleware that runs the route and then changes its answer in place (`Greets`: a `200`
/// greeting the visitor its cookie names; `Redirects`: a `303` to a place the cookie names), or
/// drops it and answers with a `200` of its own that greets the visitor (`OwnAnswer`).
#[derive(Clone, Copy, Debug)]
enum TurnsTheAnswer {
    Greets,
    Redirects,
    OwnAnswer,
}

impl crate::Middleware for TurnsTheAnswer {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let cookie = req.headers().get(header::COOKIE).and_then(|cookie| cookie.to_str().ok()).unwrap_or("");
        let name = cookie.strip_prefix("name=").unwrap_or("stranger").to_owned();
        let mut res = next.run(req).await;
        match self {
            TurnsTheAnswer::Greets => {
                *res.status_mut() = StatusCode::OK;
                res.headers_mut().remove(header::CONTENT_TYPE);
                *res.body_mut() = Body::from(format!("Hello, {name}."));
            }
            TurnsTheAnswer::Redirects => {
                *res.status_mut() = StatusCode::SEE_OTHER;
                res.headers_mut().insert(header::LOCATION, HeaderValue::from_str(&format!("/welcome/{name}")).unwrap());
            }
            TurnsTheAnswer::OwnAnswer => {
                drop(res);
                return (StatusCode::OK, format!("Hello, {name}.")).into_response();
            }
        }
        res
    }
}

/// The router's own failure stays the router's when a staged middleware changes it in place: made
/// a `200` with the visitor's name in it, or a redirect to a place the cookie names, for an unknown
/// URL, a method the route lacks or no route has and a named post the page has none of, it goes
/// out `private` (`private, no-store` where a middleware named `no-store`) with none of the caching
/// headers a CDN reads first, to a browser and to a data client. A `200` the middleware made of
/// its own after running the route is its answer and keeps what it wrote, and so is a handler's
/// own `404` changed in place.
#[tokio::test]
async fn the_router_s_own_failure_a_middleware_changes_in_place_is_not_shared() {
    let routes = || {
        Table::new()
            .route("/", get(|| async { "home" }).post(|| async { "saved" }).named("save"))
            .route("/form", crate::router::post(|| async { "saved" }))
            .route("/gone", get(|| async { StatusCode::NOT_FOUND }))
    };
    let mut wrong = Vec::new();
    for (cache, sent, own) in [
        (None, "private, no-cache", "private, no-cache"),
        (Some("public, max-age=60"), "private, no-cache", "public, max-age=60"),
        (Some("no-store"), "private, no-store", "no-store"),
    ] {
        for how in [TurnsTheAnswer::Greets, TurnsTheAnswer::Redirects, TurnsTheAnswer::OwnAnswer] {
            let router = App::new(Routes::from(routes())).middleware((CdnRecaches(cache), how)).router();
            for (method, uri) in [("GET", "/nowhere"), ("GET", "/form"), ("PATCH", "/"), ("POST", "/?do=sell"), ("GET", "/gone")]
            {
                for accept in ["text/html", "application/json"] {
                    let asked = [("accept", accept), ("sec-fetch-site", "same-origin")];
                    let (status, headers, body) = from_ann(&router, method, uri, &asked).await;
                    let at = format!("{how:?} {method} {uri} {accept} {cache:?}");
                    if matches!(how, TurnsTheAnswer::Redirects) {
                        assert_eq!(status, StatusCode::SEE_OTHER, "{at}");
                        assert_eq!(headers[header::LOCATION], "/welcome/ann", "{at}");
                    } else {
                        assert!(status == StatusCode::OK && body == "Hello, ann.", "{at}: {status} {body}");
                    }
                    if matches!(how, TurnsTheAnswer::OwnAnswer) || uri == "/gone" {
                        if headers[header::CACHE_CONTROL] != own {
                            wrong.push(format!("{at}: its own answer, Cache-Control {:?}", headers[header::CACHE_CONTROL]));
                        }
                        for name in CDN_OVERRIDES {
                            if headers.get(name).is_none_or(|value| value != "public, max-age=60") {
                                wrong.push(format!("{at}: its own answer lost {name}"));
                            }
                        }
                    } else {
                        for what in kept_from_cdns(&headers, sent) {
                            wrong.push(format!("{at}: {what}"));
                        }
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "the router's own failure changed in place, open to a CDN, or a middleware's own answer kept from one: {wrong:#?}"
    );
}

/// An extractor of an app's error page that refuses by the request's cookie: at `/gone-denied`, a
/// `403` in plain text naming the visitor (the error page then fails, and plain text goes out in
/// its place); anywhere else, a `303` to a place the cookie names.
struct WelcomesInstead;

impl<S: Send + Sync> crate::extract::FromRequestParts<S> for WelcomesInstead {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> std::result::Result<Self, Response> {
        let cookie = parts.headers.get(header::COOKIE).and_then(|cookie| cookie.to_str().ok()).unwrap_or("");
        let name = cookie.strip_prefix("name=").unwrap_or("stranger");
        if parts.uri.path() == "/gone-denied" {
            return Err((StatusCode::FORBIDDEN, format!("Not for {name}.")).into_response());
        }
        let to = HeaderValue::from_str(&format!("/welcome/{name}")).unwrap();
        Err((StatusCode::SEE_OTHER, [(header::LOCATION, to)]).into_response())
    }
}

/// An app's error page whose extractor refuses ([`WelcomesInstead`]).
async fn welcoming_error_page(_: Failure, req: Req, _: WelcomesInstead) -> HtmlResult {
    req.test_page("Sorry", html! { <p>"Sorry."</p> })
}

/// An app's error page whose extractor refuses sends the refusal in the page's place, and it is
/// never shared, as a handler's extractor's refusal is not, also in place of a handler's own `404`,
/// whose error page otherwise keeps what a staged middleware wrote: a redirect to a place the
/// visitor's cookie names, and the plain text a failed error page is replaced with, go out
/// `private` (`private, no-store` where a middleware named `no-store`) with none of the caching
/// headers a CDN reads first. An error page that does not refuse keeps them, unless the middleware
/// said `no-store`.
#[tokio::test]
async fn an_error_page_s_own_refusal_is_not_shared() {
    let routes = || {
        Table::new()
            .route("/gone", get(|| async { StatusCode::NOT_FOUND }))
            .route("/gone-denied", get(|| async { StatusCode::NOT_FOUND }))
    };
    let html = [("accept", "text/html")];
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router =
            App::new(Routes::from(routes())).middleware(CdnRecaches(cache)).error_page(welcoming_error_page, ()).router();
        let (status, headers, _) = from_ann(&router, "GET", "/gone", &html).await;
        assert_eq!(status, StatusCode::SEE_OTHER, "{cache:?}");
        assert_eq!(headers[header::LOCATION], "/welcome/ann", "{cache:?}");
        for what in kept_from_cdns(&headers, sent) {
            wrong.push(format!("the error page's redirect, {cache:?}: {what}"));
        }
        let (status, headers, body) = from_ann(&router, "GET", "/gone-denied", &html).await;
        assert!(status == StatusCode::NOT_FOUND && body.contains("could not be shown"), "{cache:?}: {status} {body}");
        for what in kept_from_cdns(&headers, sent) {
            wrong.push(format!("the plain text for the failed error page, {cache:?}: {what}"));
        }
        let greeting =
            App::new(Routes::from(routes())).middleware(CdnRecaches(cache)).error_page(greeting_error_page, ()).router();
        let (status, headers, body) = from_ann(&greeting, "GET", "/gone", &html).await;
        assert!(status == StatusCode::NOT_FOUND && body.contains("Sorry, ann."), "{cache:?}: {status} {body}");
        for what in not_an_own_failure_s_page(&headers, cache) {
            wrong.push(format!("the error page for a handler's own 404, {cache:?}: {what}"));
        }
    }
    assert!(wrong.is_empty(), "an error page's own refusal, open to a CDN: {wrong:#?}");
}

/// A handler's [`crate::Refused`] sent at another status (`Error::with_status`, a `404` in place of
/// a `403`, with and without a message for the client) drops the refusal's own form, not its
/// privacy: to a browser and to a data client it goes out `private` (`private, no-store` where a
/// middleware named `no-store`) with none of the caching headers a CDN reads first. A plain
/// `Error::not_found()` is the handler's own failure and keeps them, except on the error page in its
/// place where the middleware said `no-store`.
#[tokio::test]
async fn a_refusal_sent_at_another_status_is_still_not_shared() {
    let hidden = |refused: crate::Refused| Err::<&'static str, Error>(Error::from(refused).with_status(StatusCode::NOT_FOUND));
    let routes = move || {
        Table::new()
            .route("/hidden", get(move || async move { hidden(crate::Refused::forbidden()) }))
            .route("/hidden-saying", get(move || async move { hidden(crate::Refused::forbidden().message("No such order")) }))
            .route("/missing", get(|| async { Err::<&'static str, Error>(Error::not_found()) }))
    };
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(Routes::from(routes())).middleware(CdnRecaches(cache)).router();
        for accept in ["text/html", "application/json"] {
            for uri in ["/hidden", "/hidden-saying"] {
                let (status, headers, body) = from_ann(&router, "GET", uri, &[("accept", accept)]).await;
                assert_eq!(status, StatusCode::NOT_FOUND, "{uri} {accept} {cache:?}");
                if accept == "application/json" {
                    let said = if uri == "/hidden" { "Not Found" } else { "No such order" };
                    assert!(body.contains(said) && !body.contains("Forbidden"), "{uri} {cache:?}: {body}");
                }
                for what in kept_from_cdns(&headers, sent) {
                    wrong.push(format!("{uri} {accept}, {cache:?}: {what}"));
                }
            }
            let (status, headers, _) = from_ann(&router, "GET", "/missing", &[("accept", accept)]).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{accept} {cache:?}");
            if accept == "text/html" {
                for what in not_an_own_failure_s_page(&headers, cache) {
                    wrong.push(format!("a handler's own 404, {cache:?}: {what}"));
                }
                continue;
            }
            for name in CDN_OVERRIDES {
                assert_eq!(headers[name], "public, max-age=60", "{accept} {cache:?}: a handler's own 404 keeps {name}");
            }
        }
    }
    assert!(wrong.is_empty(), "a refusal sent at another status, open to a CDN: {wrong:#?}");
}

/// A debug build's error in place of a `NoStore` answer a browser would have shown wrongly (a page
/// with a `Refresh` header, a write redirected outside the form's `form-action`, a patch answering
/// a plain request) is `NoStore` too, whatever a staged middleware made of the answer's
/// `Cache-Control` (rewrote or took out): `private, no-store`, with none of the caching headers a
/// CDN reads first. (The middleware's other headers are the replaced answer's, which an error in
/// place of a page or a patch does not keep, so only these two are read.)
#[cfg(debug_assertions)]
#[tokio::test]
async fn a_debug_build_s_error_in_place_of_a_no_store_answer_is_no_store() {
    #[derive(crate::view::Id)]
    struct SavedId;

    let routes = || {
        Table::new()
            .route(
                "/refresh",
                get(|req: Req| async move {
                    NoStore(req.test_page("Saving", html! { <p>"Saving"</p> }).map(|mut res| {
                        res.headers_mut().insert("refresh", HeaderValue::from_static("2"));
                        res
                    }))
                }),
            )
            .route(
                "/go",
                crate::router::post(|req: Req| async move {
                    NoStore(req.redirect::<()>(&"https://else.example/x".parse::<http::Uri>().unwrap()))
                }),
            )
            .route(
                "/patch",
                crate::router::post(|mut req: Req| async move {
                    req.mode = crate::Mode::Action; // Deliberate override: the debug guard checks the original request.
                    let patch: crate::answer::HtmlResult = req
                        .action()
                        .ok_or_else(crate::Error::not_found)
                        .and_then(|action| action.patch(html! { <p id={SavedId}>"saved"</p> }));
                    NoStore(patch)
                }),
            )
    };
    let mut wrong = Vec::new();
    for cache in [None, Some("public, max-age=60")] {
        let router = App::new(Routes::from(routes())).middleware(CdnRecaches(cache)).router();
        // No fetch metadata, as a router test sends: the write is taken for one of the app's
        // pages', so its redirect is held to that page's `form-action`.
        for (method, uri) in [("GET", "/refresh"), ("POST", "/go"), ("POST", "/patch")] {
            let (status, headers, body) = from_ann(&router, method, uri, &[("accept", "text/html")]).await;
            assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{method} {uri} {cache:?}: {body}");
            if headers[header::CACHE_CONTROL] != "private, no-store" {
                wrong.push(format!("{method} {uri}, {cache:?}: Cache-Control {:?}", headers[header::CACHE_CONTROL]));
            }
            let kept: Vec<_> = CDN_OVERRIDES.into_iter().filter(|name| headers.contains_key(*name)).collect();
            if !kept.is_empty() {
                wrong.push(format!("{method} {uri}, {cache:?}: still sends {kept:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "a debug build's error in place of a NoStore answer, kept: {wrong:#?}");
}

/// A handler's own failure in plain text is its answer, as its own empty `404` is: the error page a
/// browser gets in its place keeps what a staged middleware wrote, unless that is `no-store`, from a
/// route's handler and from a named post's.
#[tokio::test]
async fn a_handler_s_own_plain_text_failure_page_keeps_what_a_middleware_wrote() {
    let routes = || {
        Table::new()
            .route("/check", get(|| async { (StatusCode::BAD_REQUEST, "Not checked.") }))
            .route("/", get(|| async { "home" }).post(|| async { (StatusCode::BAD_REQUEST, "Not checked.") }).named("check"))
    };
    let mut wrong = Vec::new();
    for cache in [None, Some("public, max-age=60"), Some("no-store")] {
        let router = App::new(Routes::from(routes())).middleware(CdnRecaches(cache)).router();
        for (method, uri) in [("GET", "/check"), ("POST", "/?do=check")] {
            let asked = [("accept", "text/html"), ("sec-fetch-site", "same-origin")];
            let (status, headers, body) = from_ann(&router, method, uri, &asked).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{method} {uri} {cache:?}: {body}");
            assert!(headers[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/html"), "{method} {uri}: the error page");
            for what in not_an_own_failure_s_page(&headers, cache) {
                wrong.push(format!("{method} {uri}, {cache:?}: {what}"));
            }
        }
    }
    assert!(wrong.is_empty(), "a handler's own plain-text failure page: {wrong:#?}");
}

/// Staged middleware that writes who is asking, by the request's cookie, as plain text on a failure
/// that has no body, reading no caller.
#[cfg(feature = "json")]
struct NamesTheFailure;

#[cfg(feature = "json")]
impl crate::Middleware for NamesTheFailure {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let cookie = req.headers().get(header::COOKIE).and_then(|cookie| cookie.to_str().ok()).unwrap_or("");
        let name = cookie.strip_prefix("name=").unwrap_or("stranger").to_string();
        let mut res = next.run(req).await;
        let failed = res.status().is_client_error() || res.status().is_server_error();
        if failed && http_body::Body::size_hint(res.body()).exact() == Some(0) {
            res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
            *res.body_mut() = Body::from(format!("Nothing here for {name}."));
        }
        res
    }
}

#[cfg(feature = "json")]
#[derive(crate::Route)]
#[route("/{*rest}")]
struct AnywhereRest<'a> {
    rest: &'a str,
}

/// The router's own failure is never shared as JSON either, also when a staged middleware wrote who
/// is asking into it: a data client's `404`, `405` and `501` from the router, and an API's `404`
/// for a path under its prefix that a route outside it matched, go out with what the middleware
/// wrote as their detail (a `4xx`'s), but `private` (`private, no-store` where it named `no-store`), with
/// none of the caching headers a CDN reads first. A handler's own `404` is its answer, under the
/// usual rules, whatever a middleware wrote on it.
#[cfg(feature = "json")]
#[tokio::test]
async fn the_router_s_own_failure_as_json_is_not_shared_whatever_a_middleware_writes_on_it() {
    let routes = || {
        Table::new()
            .route("/", get(|| async { "home" }))
            .route("/form", crate::router::post(|| async { "saved" }))
            .route("/gone", get(|| async { StatusCode::NOT_FOUND }))
    };
    let mut wrong = Vec::new();
    for (cache, sent, own) in [
        (None, "private, no-cache", "private, no-cache"),
        (Some("public, max-age=60"), "private, no-cache", "public, max-age=60"),
        (Some("no-store"), "private, no-store", "no-store"),
    ] {
        let steps = || (CdnRecaches(cache), NamesTheFailure);
        let router = App::new(Routes::from(routes())).middleware(steps()).router();
        let api = App::new(Routes::new().__route::<AnywhereRest>(crate::Methods::reads(get(|| async { "page" }))))
            .api::<ApiItems>(|items| items.route::<ApiItem>(crate::Methods::reads(get(|| async { "item" }))))
            .middleware(steps())
            .router();
        for (router, method, uri, status) in [
            (&router, "GET", "/nowhere", StatusCode::NOT_FOUND),
            (&router, "GET", "/form", StatusCode::METHOD_NOT_ALLOWED),
            (&router, "PATCH", "/", StatusCode::NOT_IMPLEMENTED),
            (&api, "GET", "/api/items/7/more", StatusCode::NOT_FOUND),
        ] {
            let (got, headers, body) = from_ann(router, method, uri, &[("accept", "application/json")]).await;
            assert_eq!(got, status, "{method} {uri} {cache:?}: {body}");
            // A 5xx's detail stays in the log.
            assert_eq!(body.contains("Nothing here for ann."), status.is_client_error(), "{method} {uri} {cache:?}: {body}");
            assert_eq!(headers[header::CONTENT_TYPE], "application/problem+json", "{method} {uri} {cache:?}");
            for what in kept_from_cdns(&headers, sent) {
                wrong.push(format!("{method} {uri}, {cache:?}: {what}"));
            }
        }
        let (status, headers, body) = from_ann(&router, "GET", "/gone", &[("accept", "application/json")]).await;
        assert!(status == StatusCode::NOT_FOUND && body.contains("Nothing here for ann."), "{cache:?}: {status} {body}");
        assert_eq!(headers[header::CACHE_CONTROL], own, "{cache:?}: a handler's own 404");
        for name in CDN_OVERRIDES {
            assert_eq!(headers[name], "public, max-age=60", "{cache:?}: a handler's own 404 keeps {name}");
        }
    }
    assert!(wrong.is_empty(), "the router's own failure as JSON, open to a CDN: {wrong:#?}");
}

/// The router's `400` for a named post none of the page's handlers is for (a `do` the page has no
/// post for, or one named twice) is no handler's answer either: sent as it is to a client that does
/// not ask for HTML, or as JSON, it is never shared, whatever a staged middleware wrote on it. A
/// named post whose handler answers `400` itself is that handler's answer, under the usual rules.
#[cfg(feature = "json")]
#[tokio::test]
async fn the_router_s_refusal_of_a_named_post_is_not_shared() {
    let routes = || {
        Table::new().route(
            "/",
            get(|| async { "home" })
                .post(|| async { "saved" })
                .named("save")
                .post(|| async { (StatusCode::BAD_REQUEST, "Not checked.") })
                .named("check"),
        )
    };
    let mut wrong = Vec::new();
    for (cache, sent, own) in [
        (None, "private, no-cache", "private, no-cache"),
        (Some("public, max-age=60"), "private, no-cache", "public, max-age=60"),
        (Some("no-store"), "private, no-store", "no-store"),
    ] {
        let router = App::new(Routes::from(routes())).middleware(CdnRecaches(cache)).router();
        for asked in
            [&[("sec-fetch-site", "same-origin")][..], &[("sec-fetch-site", "same-origin"), ("accept", "application/json")]]
        {
            for uri in ["/?do=sell", "/?do=save&do=save"] {
                let (status, headers, body) = from_ann(&router, "POST", uri, asked).await;
                assert_eq!(status, StatusCode::BAD_REQUEST, "{uri} {asked:?} {cache:?}: {body}");
                for what in kept_from_cdns(&headers, sent) {
                    wrong.push(format!("{uri} {asked:?}, {cache:?}: {what}"));
                }
            }
            let (status, headers, body) = from_ann(&router, "POST", "/?do=check", asked).await;
            assert!(status == StatusCode::BAD_REQUEST && body.contains("Not checked."), "{asked:?} {cache:?}: {status} {body}");
            assert_eq!(headers[header::CACHE_CONTROL], own, "{asked:?} {cache:?}: a handler's own 400");
            for name in CDN_OVERRIDES {
                assert_eq!(headers[name], "public, max-age=60", "{asked:?} {cache:?}: a handler's own 400 keeps {name}");
            }
        }
    }
    assert!(wrong.is_empty(), "the router's refusal of a named post, open to a CDN: {wrong:#?}");
}

#[cfg(all(feature = "json", feature = "compress-rust"))]
#[crate::routes]
mod kept_refused_url {
    #[route("/kept/{id}", get = kept_item)]
    pub struct Item {
        pub id: u32,
    }

    #[route("/kept/{id}/text", get = kept_text)]
    pub struct Text {
        pub id: u32,
    }
}

/// A `Public` JSON answer the app keeps as a whole body, long enough to be one it compresses.
#[cfg(all(feature = "json", feature = "compress-rust"))]
async fn kept_item(crate::Params(at): crate::Params<kept_refused_url::Item>) -> Public<JsonResult<String>> {
    let item: JsonResult<String> = Ok(Json(format!("{} {}", at.id, "kept ".repeat(300))));
    Public::new(Duration::from_secs(60), item)
}

/// A `Public` text answer the app keeps as a whole body.
#[cfg(all(feature = "json", feature = "compress-rust"))]
async fn kept_text(crate::Params(at): crate::Params<kept_refused_url::Text>) -> Public<String> {
    Public::new(Duration::from_secs(60), format!("{} {}", at.id, "kept ".repeat(300)))
}

/// A route whose `Public` JSON or text the app keeps answers a request its extractor refused, and
/// the router a method the route lacks (501), as for any route: never kept, and never shared,
/// whatever a staged middleware wrote, in any form, the router's JSON failure included. Asked
/// without a cookie, as a request the kept answer could take the place of is.
#[cfg(all(feature = "json", feature = "compress-rust"))]
#[tokio::test]
async fn a_route_whose_body_is_kept_never_shares_a_refusal() {
    let mut wrong = Vec::new();
    for (cache, sent) in
        [(None, "private, no-cache"), (Some("public, max-age=60"), "private, no-cache"), (Some("no-store"), "private, no-store")]
    {
        let router = App::new(kept_refused_url::router()).middleware(CdnRecaches(cache)).router();
        // Each route's own answer is kept: the second is the kept one.
        for uri in ["/kept/7", "/kept/7/text"] {
            let (_, first) = asked_for(&router, uri, &[]).await;
            let (status, again) = asked_for(&router, uri, &[]).await;
            assert!(
                status == StatusCode::OK && !first.contains_key(header::AGE) && again.contains_key(header::AGE),
                "{uri}: {again:?}"
            );
        }
        for (method, uri, status) in [
            ("GET", "/kept/seven", StatusCode::BAD_REQUEST),
            ("GET", "/kept/seven/text", StatusCode::BAD_REQUEST),
            ("POST", "/kept/7", StatusCode::NOT_IMPLEMENTED),
        ] {
            for asked in [[("accept", "text/html")], [("accept", "text/plain")], [("accept", "application/json")]] {
                for _ in 0..2 {
                    let mut req = Request::builder().method(method).uri(uri);
                    if method == "POST" {
                        req = req.header("sec-fetch-site", "same-origin");
                    }
                    for (name, value) in asked {
                        req = req.header(name, value);
                    }
                    let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
                    assert_eq!(res.status(), status, "{method} {uri} {asked:?} {cache:?}");
                    if res.headers().contains_key(header::AGE) {
                        wrong.push(format!("{method} {uri} {asked:?}, {cache:?}: kept"));
                    }
                    for what in kept_from_cdns(res.headers(), sent) {
                        wrong.push(format!("{method} {uri} {asked:?}, {cache:?}: {what}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "a kept route's refusal, open to a CDN: {wrong:#?}");
}

/// A redirect's notice is removed by a `Set-Cookie` Corten writes on the page it was for, which
/// alone does not make the page personal; a real cookie after it still does, and the page loses the
/// caching headers a CDN reads first.
#[tokio::test]
async fn a_cookie_after_a_notice_s_removal_still_makes_the_page_personal() {
    const GONE: &str = "__Host-corten-notice=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Lax";
    let page = |cookies: &'static [&'static str]| {
        move |req: Req| async move {
            req.test_page("Home", html! { <p>"home"</p> }).map(|mut page| {
                for cookie in cookies {
                    page.headers_mut().append(header::SET_COOKIE, HeaderValue::from_static(cookie));
                }
                page
            })
        }
    };
    let routes = Table::new()
        .route("/gone", get(page(&[GONE])))
        .route("/gone-then-set", get(page(&[GONE, "session=abc; Path=/"])))
        .route("/set", get(page(&["session=abc; Path=/"])));
    let router = App::new(Routes::from(routes)).middleware(CdnWrites).router();
    for uri in ["/gone-then-set", "/set"] {
        assert_eq!(kept_from_cdns(&answered(&router, uri, &[]).await, "private, no-cache"), Vec::<String>::new(), "{uri}");
    }
    let headers = answered(&router, "/gone", &[]).await;
    for name in CDN_OVERRIDES {
        assert_eq!(headers[name], "public, max-age=60", "the notice's removal alone keeps {name}");
    }
}

#[tokio::test]
async fn cache_stages_keep_incoming_headers_while_the_handler_sees_middleware_edits() {
    struct Rewrite;

    impl crate::Middleware for Rewrite {
        async fn call(&self, mut req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let headers = req.headers_mut();
            headers.insert("corten", HeaderValue::from_static("nav"));
            headers.remove(header::COOKIE);
            headers.remove(header::IF_NONE_MATCH);
            let mut res = next.run(req).await;
            assert_eq!(res.status(), StatusCode::OK, "revalidation happens outside middleware");
            res.headers_mut().insert("x-saw-answer", HeaderValue::from_static("yes"));
            res
        }
    }

    let routes = Table::new().route(
        "/",
        get(|req: Req, headers: http::HeaderMap| async move {
            assert_eq!(req.mode, Mode::Navigation);
            assert!(!headers.contains_key(header::COOKIE));
            assert!(!headers.contains_key(header::IF_NONE_MATCH));
            (Cache::public(std::time::Duration::from_secs(60)), "answer")
        }),
    );
    let router = App::new(Routes::from(routes)).middleware(Rewrite).router();
    let send = |req: http::request::Builder| router.clone().oneshot(req.body(Body::empty()).unwrap());
    let first = send(Request::head("/")).await.unwrap();
    assert_eq!(first.headers()[header::CACHE_CONTROL], "public, max-age=60", "the incoming mode was a document");
    let everyone = first.headers()[header::ETAG].clone();
    let signed_in = || Request::get("/").header(header::COOKIE, "session=abc");
    let whole = send(signed_in().header(header::IF_NONE_MATCH, &everyone)).await.unwrap();
    assert_eq!(whole.status(), StatusCode::OK, "everyone's copy is not this visitor's");
    let tag = whole.headers()[header::ETAG].clone();
    assert_ne!(tag, everyone);
    let cached = send(signed_in().header(header::IF_NONE_MATCH, tag)).await.unwrap();
    assert_eq!(cached.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(cached.headers()[header::CACHE_CONTROL], "private, no-cache", "the incoming request carried a cookie");
    assert_eq!(cached.headers()["x-saw-answer"], "yes");
}

/// A `Public` answer with a header of the app's keeps it, and is compressed and shared as one
/// without it; a failure does not get it.
#[tokio::test]
async fn a_public_answer_takes_a_header_and_is_still_compressed() {
    use crate::answer::{Link, XRobotsTag};
    use crate::http::HeaderValue;
    let text = "# Example\n".repeat(400);
    let body = text.clone();
    let router = App::new(Routes::from(
        Table::new()
            .route(
                "/llms.txt",
                get(move || async move {
                    Public::new(Duration::from_secs(60), body)
                        .header::<XRobotsTag>(HeaderValue::from_static("noindex, nofollow"))
                        .header::<Link>(HeaderValue::from_static("</a>; rel=\"a\""))
                        .header::<Link>(HeaderValue::from_static("</b>; rel=\"b\""))
                }),
            )
            .route(
                "/gone",
                get(|| async {
                    Public::new(Duration::from_secs(60), crate::Result::<String>::Err(crate::Error::not_found()))
                        .header::<Link>(HeaderValue::from_static("</gone>; rel=\"gone\""))
                }),
            )
            .route(
                "/old",
                get(|req: Req| async move {
                    Public::new(Duration::from_secs(60), req.moved(&serves_url::Check))
                        .header::<Link>(HeaderValue::from_static("</check>; rel=\"canonical\""))
                }),
            ),
    ))
    .router();
    let req = Request::get("/llms.txt").header("accept-encoding", "zstd, br, gzip").body(Body::empty()).unwrap();
    let res = router.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let headers = res.headers();
    assert_eq!(headers["x-robots-tag"], "noindex, nofollow");
    assert_eq!(headers.get_all("link").iter().count(), 2, "{headers:?}");
    #[cfg(feature = "compress")]
    assert_eq!(headers["content-encoding"], "zstd", "{headers:?}");
    // Without zstd (`compress-rust` alone), gzip, which takes a tie with brotli for a short body.
    #[cfg(all(feature = "compress-rust", not(feature = "compress")))]
    assert_eq!(headers["content-encoding"], "gzip", "{headers:?}");
    assert_eq!(headers["cache-control"], "public, max-age=60", "{headers:?}");
    // An error is the error page, without the answer's headers.
    let res = router.clone().oneshot(Request::get("/gone").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert!(res.headers().get("link").is_none(), "{:?}", res.headers());
    // A redirect keeps them.
    let res = router.oneshot(Request::get("/old").body(Body::empty()).unwrap()).await.unwrap();
    assert!(res.status().is_redirection(), "{}", res.status());
    assert_eq!(res.headers()["link"], "</check>; rel=\"canonical\"");
}

#[tokio::test]
async fn a_page_get_needs_an_explicit_coding_for_an_unrequested_tag() {
    let router = App::new(Routes::from(self::routes())).router();
    for (encoding, tagged) in [
        (Some("identity"), false),
        (None, false),
        (Some("identity;q=1, gzip;q=0"), false),
        (Some("gzip, br"), true),
        (Some("gzip;Q=0"), false),
        (Some("br;q=0.000"), false),
        (Some("*"), !cfg!(feature = "compress-rust")),
        (Some("*;q=0"), false),
        (Some("*;q=0, gzip;q=0.001"), true),
        (Some("gzip;q=0, *;q=0.500"), !cfg!(feature = "compress-rust")),
        (Some(""), false),
        (Some("gzip;q=bogus"), false),
        (Some("invalid coding"), false),
        (Some("deflate"), !cfg!(feature = "compress-rust")),
    ] {
        let mut req = Request::builder().uri("/");
        if let Some(encoding) = encoding {
            req = req.header(header::ACCEPT_ENCODING, encoding);
        }
        let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!((res.status(), res.headers().contains_key(header::ETAG)), (StatusCode::OK, tagged), "{encoding:?}");
    }
}

#[tokio::test]
async fn a_page_head_has_a_validator_for_a_same_length_change() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let changed = Arc::new(AtomicBool::new(false));
    let price = changed.clone();
    let routes = Table::new().route(
        "/price",
        get(move || {
            let body = if price.load(Ordering::Relaxed) { "<p>$20</p>" } else { "<p>$10</p>" };
            async move { Public::new(Duration::from_secs(60), crate::Media::new("text/html", body)) }
        }),
    );
    let router = App::new(Routes::from(routes)).router();
    let ask = |method, tag: Option<&http::HeaderValue>| {
        let mut req = Request::builder().method(method).uri("/price").header(header::ACCEPT_ENCODING, "identity");
        if let Some(tag) = tag {
            req = req.header(header::IF_NONE_MATCH, tag);
        }
        router.clone().oneshot(req.body(Body::empty()).unwrap())
    };

    let (stored, body) = ask(http::Method::GET, None).await.unwrap().into_parts();
    assert_eq!(stored.status, StatusCode::OK);
    assert_eq!(stored.headers[header::CACHE_CONTROL], "public, max-age=60");
    assert_eq!(body.collect().await.unwrap().to_bytes(), "<p>$10</p>");
    assert!(!stored.headers.contains_key(header::ETAG));
    assert!(!stored.headers.contains_key(header::LAST_MODIFIED));
    let before = ask(http::Method::HEAD, None).await.unwrap();

    changed.store(true, Ordering::Relaxed);
    let (head, body) = ask(http::Method::HEAD, None).await.unwrap().into_parts();
    assert_eq!(head.status, StatusCode::OK);
    // The length the stored `GET` was sent with, which the server wrote from its body's size.
    assert_eq!(head.headers[header::CONTENT_LENGTH], "<p>$10</p>".len().to_string());
    assert!(body.collect().await.unwrap().to_bytes().is_empty());
    // RFC 9111 section 4.3.5: equal lengths cannot freshen the stored GET if HEAD has a tag it lacks.
    let tag = head.headers.get(header::ETAG).expect("an untagged HEAD could freshen the old body");
    assert!(tag.as_bytes().starts_with(b"W/"));
    assert_ne!(tag, &before.headers()[header::ETAG]);

    let (revalidated, body) = ask(http::Method::GET, Some(tag)).await.unwrap().into_parts();
    assert_eq!(revalidated.status, StatusCode::NOT_MODIFIED);
    assert_eq!(&revalidated.headers[header::ETAG], tag);
    assert!(body.collect().await.unwrap().to_bytes().is_empty());
}

/// A page's `GET` and `HEAD` carry a weak tag of the body it rendered and its `corten-*`
/// headers, and one the client names in `If-None-Match` is answered `304` with no body (and is
/// not compressed): the same tag whether the body is compressed or not, another for another mode
/// or another `corten-*` header; a `304` still sets the page's cookie and varies as its `200`.
/// A `GET` that does not explicitly accept a coding is tagged only when it sends
/// `If-None-Match`; `HEAD` does not need either. A file compression sends as it is is tagged too. Nothing else is
/// tagged: a body with this request's nonce or a submit key drawn for it, an answer nothing may
/// keep or that is immutable, one with a tag or an encoding of its own, a stream, a relayed page,
/// an error, a write, an API's answer, the runtime.
#[tokio::test]
async fn a_page_s_get_is_tagged_and_a_tag_the_client_has_is_answered_not_modified() {
    async fn send(router: Router, method: &str, uri: &str, headers: &[(&str, &str)]) -> (StatusCode, http::HeaderMap, Vec<u8>) {
        // As a browser asks, unless the case says otherwise.
        let mut req = Request::builder().method(method).uri(uri);
        if !headers.iter().any(|(name, _)| *name == "accept-encoding") {
            req = req.header("accept-encoding", "gzip");
        }
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let (parts, body) = router.oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
        (parts.status, parts.headers, body.collect().await.unwrap().to_bytes().to_vec())
    }
    async fn cookie_page(req: Req) -> crate::Result<HtmlResponse> {
        Ok(req.test_page("Cookie", html! { <p>"hi"</p> })?.with_cookie(SetCookie::new("seen", "1")))
    }
    async fn kept_page(req: Req) -> NoStore<HtmlResult> {
        NoStore(req.test_page("Kept", html! { <p>"hi"</p> }))
    }
    async fn keyed_page(req: Req) -> HtmlResult {
        req.test_page("Keyed", html! { <form method="post">{crate::SubmitKey::field(KeyedWrite::FIELDS.submit)}</form> })
    }
    async fn keyed_patch(req: Req) -> HtmlResult {
        req.action()
            .ok_or_else(crate::Error::not_found)?
            .patch(html! { <form id={MsgId} method="post">{crate::SubmitKey::field(KeyedWrite::FIELDS.submit)}</form> })
    }
    async fn keyed_rendered(req: Req) -> HtmlResult {
        let form = req.rendered(html! { <form method="post">{crate::SubmitKey::field(KeyedWrite::FIELDS.submit)}</form> });
        let placed = &form;
        req.test_page("Keyed", html! { {placed} })
    }
    async fn template_keyed_page(req: Req) -> HtmlResult {
        req.test_page(
            "Keyed",
            html! {
                <template><form method="post">{crate::SubmitKey::template_field(KeyedWrite::FIELDS.submit)}</form></template>
            },
        )
    }
    async fn plain_patch(req: Req) -> HtmlResult {
        req.action().ok_or_else(crate::Error::not_found)?.patch(html! { <p id={MsgId}>"read again"</p> })
    }
    fn html(extra: &[(&'static str, &'static str)]) -> crate::response::Response {
        use crate::response::IntoResponse;
        let mut res = ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], "<p>same</p>").into_response();
        for (name, value) in extra {
            res.headers_mut().insert(*name, http::HeaderValue::from_static(value));
        }
        res
    }
    let png: &'static [u8] = b"\x89PNG\r\n\x1a\n";
    let routes = Table::new()
        .route("/big", get(big_policy_page))
        .route("/inline", get(inline_page))
        .route("/cookie", get(cookie_page))
        .route("/kept", get(kept_page))
        .route("/keyed", get(keyed_page))
        .route("/keyed-patch", get(keyed_patch))
        .route("/keyed-rendered", get(keyed_rendered))
        .route("/template-keyed", get(template_keyed_page))
        .route("/plain-patch", get(plain_patch))
        .route("/same", get(|| async { html(&[]) }))
        .route("/noticed", get(|| async { html(&[("corten-notice", "m=Saved")]) }))
        .route("/measured", get(|| async { html(&[("content-length", "11")]) }))
        .route("/own-tag", get(|| async { html(&[("etag", "\"own\"")]) }))
        .route("/encoded", get(|| async { html(&[("content-encoding", "gzip")]) }))
        .route("/whole", get(|| async { html(&[("cache-control", "no-transform")]) }))
        .route("/immutable", get(move || async move { Public::immutable(crate::Media::new("image/png", png)) }))
        .route("/picture", get(move || async move { crate::Media::new("image/png", png) }))
        .route("/export", get(|| async { crate::Media::new("text/csv", "id\n7\n") }))
        .route("/relayed", get(relayed_page))
        .route(
            "/stream",
            get(|| async {
                let chunk = Ok::<_, std::convert::Infallible>(bytes::Bytes::from_static(b"<p>streamed</p>"));
                ([(header::CONTENT_TYPE, "text/html")], Body::from_stream(futures_util::stream::iter([chunk])))
            }),
        );
    let router = || {
        App::new(Routes::from(routes.clone().merge(self::routes())))
            .error_page(test_error_page, ())
            .middleware(AsViewer(None))
            .api(|routes| api_module::api(routes, 100))
            .router()
    };
    let tag_of = |headers: &http::HeaderMap| headers.get("etag").map(|v| v.to_str().unwrap().to_string());

    let (status, headers, body) = send(router(), "GET", "/", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let tag = tag_of(&headers).expect("a page is tagged");
    assert!(tag.len() == 20 && tag.starts_with("W/\"") && tag.ends_with('"'), "{tag}");
    let (_, again, same) = send(router(), "GET", "/", &[]).await;
    assert_eq!((tag_of(&again).as_deref(), same), (Some(tag.as_str()), body), "the same body, the same tag");

    for has in [tag.clone(), tag[2..].to_string(), format!("\"other\", {tag}"), format!("W/\"a\",{}", &tag[2..]), "*".to_string()]
    {
        let (status, headers, body) = send(router(), "GET", "/", &[("if-none-match", &has)]).await;
        assert_eq!((status, body.len()), (StatusCode::NOT_MODIFIED, 0), "{has}");
        assert_eq!(tag_of(&headers).as_deref(), Some(tag.as_str()), "{has}");
        assert!(!headers.contains_key("content-type") && !headers.contains_key("content-length"), "{headers:?}");
        assert_eq!(headers["cache-control"], "private, no-cache");
        assert!(headers.contains_key("content-security-policy") && headers.contains_key("corten-shell"), "{headers:?}");
    }
    // Each `If-None-Match` line counts, as one list.
    let (status, ..) = send(router(), "GET", "/", &[("if-none-match", "\"other\""), ("if-none-match", &tag)]).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    for has in ["\"other\"", "", "garbage", &format!("{tag}x"), &tag[..tag.len() - 1]] {
        let (status, headers, _) = send(router(), "GET", "/", &[("if-none-match", has)]).await;
        assert_eq!((status, tag_of(&headers).as_deref()), (StatusCode::OK, Some(tag.as_str())), "{has}");
    }

    // A client that accepts no compression and names no tag (a benchmark, `curl`) is not sent one;
    // one that names a tag is answered as a browser is.
    let identity = ("accept-encoding", "identity");
    let (_, headers, _) = send(router(), "GET", "/", &[identity]).await;
    assert!(!headers.contains_key("etag"), "{headers:?}");
    let (status, ..) = send(router(), "GET", "/", &[identity, ("if-none-match", &tag)]).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);

    let (_, first, _) = send(router(), "GET", "/cookie", &[]).await;
    let (status, headers, _) = send(router(), "GET", "/cookie", &[("if-none-match", &tag_of(&first).unwrap())]).await;
    assert_eq!((status, &headers["set-cookie"]), (StatusCode::NOT_MODIFIED, &first["set-cookie"]));

    // A length the handler wrote is not in the `304`: it could only be the `200`'s, which
    // compression has not decided there.
    let (_, first, _) = send(router(), "GET", "/measured", &[]).await;
    assert_eq!(first["content-length"], "11");
    let (status, headers, _) = send(router(), "GET", "/measured", &[("if-none-match", &tag_of(&first).unwrap())]).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);
    assert!(!headers.contains_key("content-length"), "{headers:?}");

    // A navigation is another body, so another tag; the document's does not match it.
    let (_, nav, _) = send(router(), "GET", "/", &[("corten", "nav")]).await;
    let nav_tag = tag_of(&nav).expect("a navigation is tagged");
    assert_ne!(nav_tag, tag);
    let (status, ..) = send(router(), "GET", "/", &[("corten", "nav"), ("if-none-match", &tag)]).await;
    assert_eq!(status, StatusCode::OK);
    let (status, ..) = send(router(), "GET", "/", &[("corten", "nav"), ("if-none-match", &nav_tag)]).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);

    // Compressed or not, one weak tag; a 304 skips compression and still varies on the coding.
    let (_, plain, _) = send(router(), "GET", "/big", &[]).await;
    let big = tag_of(&plain).unwrap();
    let (_, zipped, _) = send(router(), "GET", "/big", &[("accept-encoding", "br")]).await;
    assert_eq!(tag_of(&zipped).as_deref(), Some(big.as_str()));
    assert_eq!(zipped.get("content-encoding").is_some(), cfg!(feature = "compress-rust"));
    let (status, headers, body) = send(router(), "GET", "/big", &[("accept-encoding", "br"), ("if-none-match", &big)]).await;
    assert_eq!((status, body.len()), (StatusCode::NOT_MODIFIED, 0));
    assert!(!headers.contains_key("content-encoding"));
    let vary: Vec<_> = headers.get_all("vary").iter().map(|v| v.to_str().unwrap().to_string()).collect();
    let zipped_vary: Vec<_> = zipped.get_all("vary").iter().map(|v| v.to_str().unwrap().to_string()).collect();
    assert_eq!(vary, zipped_vary, "a 304 has the 200's Vary");

    // An answer compression sends as it is (an image, `no-transform`) is tagged too, its 304 saving
    // the body, and a 304 that does not vary on the coding is not made to.
    let vary = |h: &http::HeaderMap| h.get_all("vary").iter().map(|v| v.to_str().unwrap().to_string()).collect::<Vec<_>>();
    for uri in ["/picture", "/whole", "/export"] {
        let (_, first, _) = send(router(), "GET", uri, &[]).await;
        let (status, headers, body) = send(router(), "GET", uri, &[("if-none-match", &tag_of(&first).expect(uri))]).await;
        assert_eq!((status, body.len()), (StatusCode::NOT_MODIFIED, 0), "{uri}");
        assert_eq!(vary(&headers), vary(&first), "{uri}: a 304 has the 200's Vary");
    }
    let (_, picture, _) = send(router(), "GET", "/picture", &[]).await;
    assert!(!vary(&picture).iter().any(|v| v.contains("accept-encoding")), "an image does not vary on the coding");

    // A HEAD is the GET's answer without its body: the same tag, and a 304 for it.
    let (status, headers, body) = send(router(), "HEAD", "/", &[]).await;
    assert_eq!((status, tag_of(&headers).as_deref(), body.len()), (StatusCode::OK, Some(tag.as_str()), 0));
    let (status, ..) = send(router(), "HEAD", "/", &[("if-none-match", "*")]).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);

    // The same body with a notice is another answer: a copy without one is not reused for it, and a
    // copy with one is not reused for a page without (a cache would keep the stored notice).
    let (_, same, _) = send(router(), "GET", "/same", &[]).await;
    let (_, noticed, _) = send(router(), "GET", "/noticed", &[]).await;
    let (same, noticed) = (tag_of(&same).unwrap(), tag_of(&noticed).unwrap());
    assert_ne!(same, noticed);
    let (status, ..) = send(router(), "GET", "/same", &[("if-none-match", &noticed)]).await;
    assert_eq!(status, StatusCode::OK);

    // A tag of the answer's own is left as it is, and Corten does not answer it.
    let (status, headers, _) = send(router(), "GET", "/own-tag", &[("if-none-match", "\"own\"")]).await;
    assert_eq!((status, headers["etag"].to_str().unwrap()), (StatusCode::OK, "\"own\""));

    // A patch read again is tagged, and answered 304 for its tag.
    let action = ("corten", "action");
    let (status, headers, _) = send(router(), "GET", "/plain-patch", &[action]).await;
    let patch_tag = tag_of(&headers).expect("a patch read again is tagged");
    assert_eq!(status, StatusCode::OK);
    let (status, ..) = send(router(), "GET", "/plain-patch", &[action, ("if-none-match", &patch_tag)]).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);

    // A template's submit key field holds no key (the runtime gives a copy one when it is sent),
    // so nothing was drawn for this request and the page is tagged.
    let (status, headers, _) = send(router(), "GET", "/template-keyed", &[]).await;
    let template_tag = tag_of(&headers).expect("a page with only a template's key field is tagged");
    assert_eq!(status, StatusCode::OK);
    let (status, ..) = send(router(), "GET", "/template-keyed", &[("if-none-match", &template_tag)]).await;
    assert_eq!(status, StatusCode::NOT_MODIFIED);

    // Each answers as it would untagged (a 200, or the error), with no tag and no 304.
    for (method, uri, extra, answer, why) in [
        ("GET", "/inline", None, StatusCode::OK, "this request's nonce"),
        ("GET", "/keyed", None, StatusCode::OK, "a submit key drawn for this request"),
        ("GET", "/keyed-patch", Some(("corten", "action")), StatusCode::OK, "a patch with a submit key drawn for this request"),
        ("GET", "/keyed-rendered", None, StatusCode::OK, "a submit key drawn into a Rendered placed in the page"),
        ("GET", "/kept", None, StatusCode::OK, "no-store"),
        ("GET", "/immutable", None, StatusCode::OK, "immutable"),
        ("GET", "/encoded", None, StatusCode::OK, "an encoding of its own"),
        ("GET", "/stream", None, StatusCode::OK, "a stream"),
        ("GET", "/relayed", None, StatusCode::OK, "a relayed page"),
        ("GET", "/nothing", None, StatusCode::NOT_FOUND, "an error"),
        ("POST", "/", Some(("corten", "action")), StatusCode::OK, "a write (its patch)"),
        ("GET", "/v1/items/7", None, StatusCode::OK, "an API's answer"),
    ] {
        let mut asked = vec![("if-none-match", "*")];
        asked.extend(extra);
        if method == "POST" {
            asked.push(("sec-fetch-site", "same-origin"));
        }
        let (status, headers, _) = send(router(), method, uri, &asked).await;
        assert!(status == answer && !headers.contains_key("etag"), "{why}: {status} {headers:?}");
    }
    let (status, headers, _) = send(router(), "GET", runtime_path(), &[("if-none-match", "*")]).await;
    assert!(
        status == StatusCode::OK && headers.get("etag").is_none_or(|t| !t.to_str().unwrap().starts_with("W/")),
        "the runtime: {headers:?}"
    );
}

// ---- The pages the app keeps (`crate::kept`) ----

/// One request's answer, whole.
async fn fetch(
    router: &Router,
    method: &str,
    uri: &str,
    headers: &[(&'static str, &str)],
) -> (StatusCode, HeaderMap, bytes::Bytes) {
    let mut req = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    let (parts, body) = res.into_parts();
    (parts.status, parts.headers, body.collect().await.unwrap().to_bytes())
}

/// How many times a route's handler ran.
#[derive(Clone, Default)]
struct Runs(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl Runs {
    fn ran(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    fn count(&self) -> usize {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// A page for everyone for a minute at `/`, large enough to compress, whose handler counts its
/// runs; writes to it that go through (`POST`) and that fail (`PUT`), and one elsewhere that
/// redirects to it. The page's route is made as an app's are (`corten::get`), which is where an
/// answer is known to be `Public`.
fn kept_routes(runs: &Runs) -> Table {
    let minute = Duration::from_secs(60);
    let runs = runs.clone();
    let page = move |req: Req| {
        runs.ran();
        async move {
            let text = "kept ".repeat(400);
            Public::new(minute, req.test_page_for("Kept", html! { <p>{text}</p> }))
        }
    };
    Table::new()
        .route(
            "/",
            crate::route::get(page)
                .0
                .post(|| async { StatusCode::NO_CONTENT })
                .put(|| async { Err::<StatusCode, Error>(Error::status(StatusCode::BAD_REQUEST)) }),
        )
        .route("/saved", crate::router::post(|req: Req| async move { req.redirect::<ForOne>(&Root) }))
}

/// A kept answer is the same representation on the wire for GET and HEAD. In particular, the
/// length HEAD sends is the length after negotiation. HEAD includes a validator even when
/// a GET without a condition or coding would not ask for one.
#[tokio::test]
async fn a_kept_page_head_has_its_get_headers_and_no_content() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let runs = Runs::default();
    let app = App::new(Routes::from(kept_routes(&runs)));
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let ask = |method, offer, status| async move {
        let mut socket = tokio::net::TcpStream::connect(addr).await.unwrap();
        let extra = if method == "POST" { "Sec-Fetch-Site: same-origin\r\nContent-Length: 0\r\n" } else { "" };
        let request =
            format!("{method} / HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nAccept-Encoding: {offer}\r\n{extra}\r\n");
        socket.write_all(request.as_bytes()).await.unwrap();
        let mut wire = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), socket.read_to_end(&mut wire)).await.unwrap().unwrap();
        let mut fields = [httparse::EMPTY_HEADER; 64];
        let mut res = httparse::Response::new(&mut fields);
        let end = res.parse(&wire).unwrap().unwrap();
        assert_eq!(res.code, Some(status));
        let mut headers = HeaderMap::new();
        for field in res.headers {
            let name = header::HeaderName::from_bytes(field.name.as_bytes()).unwrap();
            headers.append(name, HeaderValue::from_bytes(field.value).unwrap());
        }
        (headers, wire.len() - end)
    };

    for invalidate in [false, true] {
        if invalidate {
            ask("POST", "identity", 204).await;
        }
        let before = runs.count();
        let (miss, length) = ask("HEAD", "identity", 200).await;
        assert!(!miss.contains_key(header::AGE) && length == 0);
        assert_eq!(runs.count(), before + 1, "a HEAD miss ran the handler");
        let (fill, _) = ask("GET", "identity", 200).await;
        assert!(!fill.contains_key(header::AGE), "a HEAD miss did not fill the store");
        assert!(!fill.contains_key(header::ETAG), "admission alone does not request a tag");
        let mut identity_tag = None;
        // zstd only where the build has it, or has no compression to read the offer for.
        let offers: &[&str] = if cfg!(feature = "compress") || !cfg!(feature = "compress-rust") {
            &["identity", "gzip", "br", "zstd"]
        } else {
            &["identity", "gzip", "br"]
        };
        for &offer in offers {
            let (mut get, length) = ask("GET", offer, 200).await;
            let (mut head, head_length) = ask("HEAD", offer, 200).await;
            assert_eq!(runs.count(), before + 2, "{offer}: a kept HEAD skipped the handler");
            assert_eq!(head_length, 0, "{offer}");
            assert_eq!(head[header::CONTENT_LENGTH], length.to_string(), "{offer}");
            if offer == "identity" {
                assert!(!get.contains_key(header::ETAG));
                identity_tag = Some(head.remove(header::ETAG).expect("HEAD must not freshen an old untagged copy"));
            } else {
                assert_eq!(get.get(header::ETAG), identity_tag.as_ref());
            }
            assert_eq!(
                head.get(header::CONTENT_ENCODING).map(|value| value.to_str().unwrap()),
                (cfg!(feature = "compress-rust") && offer != "identity").then_some(offer)
            );
            assert!(head.remove(header::AGE).is_some() && get.remove(header::AGE).is_some());
            head.remove(header::DATE);
            get.remove(header::DATE);
            assert_eq!(head, get, "{offer}");
        }
    }
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

#[tokio::test]
async fn kept_head_only_reuses_the_handler_dispatch_selected_for_get() {
    struct Rewrite;
    impl crate::Middleware for Rewrite {
        async fn call(&self, mut req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            match (req.uri().path(), req.method().as_str()) {
                ("/fallback", "OPTIONS") => *req.method_mut() = http::Method::HEAD,
                ("/explicit", "HEAD") => *req.method_mut() = http::Method::GET,
                _ => {}
            }
            next.run(req).await
        }
    }

    let page_with = |text: &'static str| {
        move |req: Req| async move { Public::new(Duration::from_secs(60), req.test_page_for("Option", html! { <p>{text}</p> })) }
    };
    let routes = Table::new()
        .route("/fallback", crate::route::get(page_with("get")).options(page_with("options")).0)
        .route("/explicit", crate::route::get(page_with("get")).head(page_with("head")).0)
        .route("/own", crate::route::get(page_with("get")).head(page_with("head")).0)
        .route("/private", get(|req: Req| async move { NoStore(req.test_page("Private", html! { <p>"Private"</p> })) }));
    let router = App::new(Routes::from(routes)).middleware(Rewrite).router();
    // A HEAD rewritten to GET must not populate the store with an explicit HEAD handler's body.
    let (_, cold, _) = fetch(&router, "HEAD", "/explicit", &[]).await;
    assert!(!cold.contains_key(header::AGE));
    for path in ["/explicit", "/fallback", "/own"] {
        let (_, made, body) = fetch(&router, "GET", path, &[]).await;
        assert!(!made.contains_key(header::AGE));
        assert!(String::from_utf8_lossy(&body).contains("<p>get</p>"));
    }
    let (_, headers, body) = fetch(&router, "OPTIONS", "/fallback", &[]).await;
    assert!(!headers.contains_key(header::AGE) && String::from_utf8_lossy(&body).contains("<p>options</p>"));
    assert!(fetch(&router, "HEAD", "/fallback", &[]).await.1.contains_key(header::AGE));
    for path in ["/explicit", "/own"] {
        let (_, head, body) = fetch(&router, "HEAD", path, &[]).await;
        assert!(!head.contains_key(header::AGE) && body.is_empty(), "{path}");
    }
    for method in ["GET", "HEAD", "HEAD"] {
        let (_, headers, _) = fetch(&router, method, "/private", &[]).await;
        assert!(!headers.contains_key(header::AGE) && !headers.contains_key(header::ETAG));
        assert_eq!(headers[header::CACHE_CONTROL], "private, no-store");
    }
}

#[tokio::test]
async fn a_kept_head_miss_does_not_train_the_store_or_body_route() {
    let full = || async {
        let router = App::new(Routes::from(kept_routes(&Runs::default()))).kept_answers(64 << 10).router();
        for n in 0..100 {
            let at = format!("/?fill={n}");
            fetch(&router, "GET", &at, &[]).await;
            if !fetch(&router, "GET", &at, &[]).await.1.contains_key(header::AGE) {
                return router;
            }
        }
        panic!("the store never filled");
    };
    let (headed, alone) = (full().await, full().await);
    let mut refused = 0;
    for n in 0..8 {
        let at = format!("/?fresh={n}");
        assert!(!fetch(&headed, "HEAD", &at, &[]).await.1.contains_key(header::AGE));
        let mut hits = [false; 2];
        for (router, hit) in [&headed, &alone].into_iter().zip(&mut hits) {
            fetch(router, "GET", &at, &[]).await;
            *hit = fetch(router, "GET", &at, &[]).await.1.contains_key(header::AGE);
        }
        assert_eq!(hits[0], hits[1], "{at}: HEAD left a mark");
        refused += usize::from(!hits[1]);
    }
    assert_ne!(refused, 0, "the control must refuse at least one first GET");

    let route = crate::route::get(|uri: http::Uri| async move {
        let size = if uri.query() == Some("large") { 2048 } else { 8 };
        Public::new(Duration::from_secs(60), "x".repeat(size))
    });
    let router = App::new(Routes::from(Table::new().route("/", route.0))).router();
    crate::kept::Unkept::leaves_next(255);
    for method in std::iter::repeat_n("GET", 63).chain(["HEAD"]) {
        assert!(!fetch(&router, method, "/", &[]).await.1.contains_key(header::AGE));
    }
    assert!(!fetch(&router, "GET", "/?large", &[]).await.1.contains_key(header::AGE));
    assert!(fetch(&router, "GET", "/?large", &[]).await.1.contains_key(header::AGE), "HEAD did not advance the miss run");
}

/// A `Public` page's whole document is made once for its lifetime: the next request that shows
/// nothing about who asks gets the same answer with its age, and the handler does not run. A
/// request the page could differ for is the handler's, and does not take the kept one's place.
#[tokio::test]
async fn a_public_page_is_kept_and_given_again_in_its_handler_s_place() {
    let runs = Runs::default();
    let router = App::new(Routes::from(kept_routes(&runs))).router();
    let named = [("if-none-match", "\"different\"")];
    let (status, first, body) = fetch(&router, "GET", "/", &named).await;
    assert_eq!((status, runs.count()), (StatusCode::OK, 1));
    assert!(!first.contains_key(header::AGE), "the handler's own answer: {first:?}");
    assert_eq!(first[header::CACHE_CONTROL], "public, max-age=60");

    let (status, mut again, same) = fetch(&router, "GET", "/", &named).await;
    assert_eq!((status, runs.count()), (StatusCode::OK, 1), "the kept page, not the handler");
    // Line for line, in the order the handler's answer was written in.
    let lines = |headers: &http::HeaderMap| {
        headers
            .iter()
            .filter(|(name, _)| *name != header::AGE)
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(&again), lines(&first));
    assert_eq!(again.remove(header::AGE).expect("a kept answer says how old it is"), "0");
    assert_eq!(again, first, "every other header as the handler's answer had it");
    assert_eq!(same, body);

    // What the page could differ for, or is not the whole document: the handler answers.
    let mut ran = 1;
    for asked in [
        ("cookie", "session=abc"),
        ("cookie", "corten-zone=America/Chicago; session=abc"),
        ("authorization", "Bearer t"),
        ("corten", "nav"),
        ("accept", "application/json"),
        ("corten-notice", "saved"),
        ("last-event-id", "4"),
        ("content-length", "0"),
        ("transfer-encoding", "chunked"),
    ] {
        for method in ["GET", "HEAD"] {
            let (_, headers, _) = fetch(&router, method, "/", &[asked]).await;
            ran += 1;
            assert_eq!(runs.count(), ran, "{method} {asked:?}");
            assert!(!headers.contains_key(header::AGE), "{method} {asked:?}");
            if matches!(asked.0, "cookie" | "authorization") {
                assert_eq!(headers[header::CACHE_CONTROL], "private, no-cache");
            }
        }
    }
    let (_, headers, _) = fetch(&router, "HEAD", "/", &[]).await;
    assert!(runs.count() == ran && headers.contains_key(header::AGE), "a HEAD is kept");
    for method in ["GET", "HEAD"] {
        let (status, headers, _) = fetch(&router, method, "http://localhost/", &[]).await;
        ran += 1;
        assert!(status == StatusCode::OK && runs.count() == ran, "a URL that names its host is a proxy's");
        assert!(!headers.contains_key(header::AGE), "{headers:?}");
    }
    // None of them took the kept page's place. A cookie that says only where the visitor is does
    // not make the request someone's (a `Public` page is written in UTC), and a request's own
    // `Cache-Control` does not make the app render again.
    for asked in [
        &[][..],
        &[("cookie", "corten-zone=America/Chicago")],
        &[("accept", "text/html,*/*;q=0.8")],
        &[("cache-control", "no-cache")],
    ] {
        let (_, headers, same) = fetch(&router, "GET", "/", asked).await;
        assert_eq!(runs.count(), ran, "{asked:?}");
        assert!(headers.contains_key(header::AGE) && same == body, "{asked:?}");
    }
    // Another query is another page.
    fetch(&router, "GET", "/?page=2", &[]).await;
    fetch(&router, "GET", "/?page=2", &[]).await;
    assert_eq!(runs.count(), ran + 1);
}

/// A `Public` body whose head has `names` names: `Public`'s own and as many of `x-0`, `x-1`, ..
/// as make up the rest. An app's handler cannot name that many (`Public::header` takes a name a
/// type gives), so the route is made by hand as a `Public` body's is.
#[derive(Clone)]
struct Named {
    names: usize,
    runs: Runs,
}

impl crate::handler::Handler<(), ()> for Named {
    type Output = crate::response::Response;

    const FILLED_BY_CORTEN: bool = true;

    fn keeps(&self) -> Option<crate::kept::Shape> {
        Some(crate::kept::Shape::Body)
    }

    fn call(self, _: Request, _: ()) -> impl std::future::Future<Output = crate::response::Response> + Send + 'static {
        self.runs.ran();
        async move {
            let mut res = Public::new(Duration::from_secs(60), "named ".repeat(300)).into_response();
            let headers = res.headers_mut();
            for n in 0.. {
                if headers.keys_len() >= self.names {
                    break;
                }
                headers.append(header::HeaderName::from_bytes(format!("x-{n}").as_bytes()).unwrap(), HeaderValue::from(n));
            }
            res
        }
    }
}

/// Asks for a `Named` route of `names` names three times, with a middleware that takes 64 of
/// them off after the handler when `thin` (as an app's may), checking each answer; returns
/// whether the answer was kept, which says how the second and third were checked.
async fn named_three_times(names: usize, thin: bool) -> bool {
    /// Takes 64 of the names off after the handler.
    struct Thin;

    impl crate::Middleware for Thin {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            for n in 0..64 {
                res.headers_mut().remove(format!("x-{n}").as_str());
            }
            res
        }
    }
    let runs = Runs::default();
    let routes = Table::new().route("/", crate::router::get(Named { names, runs: runs.clone() })).route(
        "/held",
        crate::router::get(|signal: crate::Signal| async move {
            signal.shared().and_then(|shared| shared.kept.as_ref()).map_or(0, |kept| kept.bytes()).to_string()
        }),
    );
    let app = App::new(Routes::from(routes)).kept_answers(1 << 30);
    let router = if thin { app.middleware(Thin).router() } else { app.router() };
    let held = || async { String::from_utf8(fetch(&router, "GET", "/held", &[]).await.2.to_vec()).unwrap() != "0" };
    let lines = |headers: &HeaderMap| {
        headers.iter().filter(|(name, _)| *name != header::AGE).map(|(n, v)| (n.clone(), v.clone())).collect::<Vec<_>>()
    };
    let (status, first, body) = fetch(&router, "GET", "/", &[]).await;
    assert!(status == StatusCode::OK && runs.count() == 1, "{names}: {status}");
    let kept = held().await;
    for again in 2..=3 {
        let (status, headers, same) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!((status, &same), (StatusCode::OK, &body), "{names}");
        // Every line but `Age` as the first answer had it, in its order.
        assert!(lines(&headers) == lines(&first), "{names}");
        if kept {
            assert!(headers.contains_key(header::AGE) && runs.count() == 1, "{names}: given again");
        } else {
            assert!(!headers.contains_key(header::AGE) && runs.count() == again, "{names}: the handler's");
        }
        assert_eq!(held().await, kept, "{names}: kept as it was");
    }
    kept
}

/// The most names a map holds: `http` grows one no further, and its `reserve` and `insert`
/// panic past them.
fn most_names() -> usize {
    let name = |n: usize| header::HeaderName::from_bytes(format!("x-{n}").as_bytes()).unwrap();
    let mut map = HeaderMap::new();
    while map.try_append(name(map.len()), HeaderValue::from(0)).is_ok() {}
    map.keys_len()
}

/// A head of the most names a kept answer has (`crate::kept::NAMES`) is kept and given again as
/// it was made; one of more is its handler's for every request.
#[tokio::test]
async fn a_kept_answers_head_has_at_most_its_names() {
    assert!(named_three_times(crate::kept::NAMES, false).await);
    assert!(!named_three_times(crate::kept::NAMES + 1, false).await);
}

/// A head of as many names as the security headers (seven, with no `Vary` and no HSTS) have room
/// beside on the handler's answer is the handler's for every request: given again, its `Age`
/// took the room they need, and the request panicked.
#[tokio::test]
async fn a_head_near_the_most_names_a_map_holds_is_not_given_again_without_room_for_the_stages() {
    assert!(!named_three_times(most_names() - 7, false).await);
}

/// A head of the most names a map holds, which no answer given again has room beside for its
/// `Age`, is not kept (a middleware of the app's makes room for the stages after it): it was
/// kept again by every request that could not be given it.
#[tokio::test]
async fn a_head_that_could_not_be_given_again_is_not_kept_again_by_every_request() {
    assert!(!named_three_times(most_names(), true).await);
}

/// While the store has room a page is kept the first time it is made. Once it is full, keeping
/// one drops another, so a page is kept from the second time its URL is asked for and a URL
/// asked for once takes no page's room.
#[tokio::test]
async fn a_full_store_keeps_a_page_from_the_second_time_its_url_is_asked_for() {
    let runs = Runs::default();
    let router = App::new(Routes::from(kept_routes(&runs))).kept_answers(64 << 10).router();
    let kept = |uri: String| {
        let router = router.clone();
        async move { fetch(&router, "GET", &uri, &[]).await.1.contains_key(header::AGE) }
    };
    // With room, the second request for each URL is given the page the first one made.
    let mut room = 0;
    while kept(format!("/?n={room}")).await || kept(format!("/?n={room}")).await {
        room += 1;
        assert!(room < 100, "the store never filled");
    }
    assert!(room > 5, "{room} pages were kept the first time");
    // The store is full: the URL just asked for twice was made twice, and is kept now.
    assert_eq!(runs.count(), room + 2);
    assert!(kept(format!("/?n={room}")).await && runs.count() == room + 2, "kept from its second ask");
    // URLs asked for once are made and not kept, but for one whose mark is another's: twice as
    // many as the store holds, which kept one by one would drop every page, drop next to none.
    for once in 0..room * 2 {
        kept(format!("/?once={once}")).await;
    }
    assert_eq!(runs.count(), room * 3 + 2);
    let mut still = 0;
    for n in 0..=room {
        still += usize::from(kept(format!("/?n={n}")).await);
    }
    assert!(still + 2 > room, "{still} of {} pages are kept after a walk over new URLs", room + 1);
    // And a new URL is kept by its second request: the third is given the page.
    let made = runs.count();
    for again in 0..8 {
        let uri = format!("/?again={again}");
        kept(uri.clone()).await;
        kept(uri.clone()).await;
        assert!(kept(uri).await, "kept by its second request at the latest");
    }
    let twice = runs.count() - made - 8;
    assert!(twice >= 6, "{twice} of 8 new URLs were made twice");
}

/// A kept page stands where the handler does: every middleware runs for the request it answers,
/// one that refuses still refuses, and each sees the `200` with the whole body, also when the
/// client gets the `304`.
#[tokio::test]
async fn a_kept_page_still_passes_every_middleware() {
    struct Numbered(Runs);

    impl crate::Middleware for Numbered {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            self.0.ran();
            let mut res = next.run(req).await;
            assert_eq!(res.status(), StatusCode::OK, "revalidation happens outside middleware");
            assert!(http_body::Body::size_hint(res.body()).exact().is_some_and(|size| size > 2000), "the whole body");
            res.headers_mut().insert("x-request", HeaderValue::from(self.0.count()));
            res
        }
    }

    let (runs, requests) = (Runs::default(), Runs::default());
    let router =
        App::new(Routes::from(kept_routes(&runs))).middleware((Step("limit", true), Numbered(requests.clone()))).router();
    // A coding asked for, so the page is tagged (`request_tags`).
    let coded = [("accept-encoding", "gzip")];
    let (_, first, body) = fetch(&router, "GET", "/", &coded).await;
    let (_, second, same) = fetch(&router, "GET", "/", &coded).await;
    assert_eq!((runs.count(), requests.count()), (1, 2), "one render, two requests through the middleware");
    assert_eq!((first["x-request"].to_str().unwrap(), second["x-request"].to_str().unwrap()), ("1", "2"));
    assert!(second.contains_key(header::AGE) && same == body);
    let (status, _, _) = fetch(&router, "GET", "/", &[("x-flood", "1")]).await;
    assert_eq!((status, runs.count()), (StatusCode::TOO_MANY_REQUESTS, 1), "a refusal is not passed by");
    let tag = first[header::ETAG].to_str().unwrap();
    assert_eq!(second[header::ETAG], tag, "the kept page has the handler's tag");
    let (status, headers, none) = fetch(&router, "GET", "/", &[("if-none-match", tag)]).await;
    assert_eq!((status, runs.count(), requests.count()), (StatusCode::NOT_MODIFIED, 1, 3));
    assert!(none.is_empty() && headers["x-request"] == "3", "{headers:?}");
}

/// Compare a hit to a render in an app with the store disabled.
/// The entry survives all these middleware edits; neither its cached tag nor its public
/// cache policy may overwrite the answer this particular request would have been given.
#[tokio::test]
async fn a_kept_validator_follows_the_response_out_of_middleware() {
    struct Edit;
    impl crate::Middleware for Edit {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let edit = req.headers().get("x-edit").cloned();
            let mut res = next.run(req).await;
            match edit.as_ref().map(HeaderValue::as_bytes) {
                Some(b"body") => *res.body_mut() = Body::from("different body"),
                Some(b"field") => {
                    res.headers_mut().append("corten-shell", HeaderValue::from_static("changed"));
                }
                Some(b"type") => {
                    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
                }
                Some(b"private") => {
                    res.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_static("test=1"));
                }
                Some(b"no-store") => {
                    res.headers_mut().append(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                }
                Some(b"no-transform") => {
                    res.headers_mut().append(header::CACHE_CONTROL, HeaderValue::from_static("no-transform"));
                }
                Some(b"mark") => crate::cache::unrepeatable(&mut res),
                _ => {}
            }
            res
        }
    }
    let runs = Runs::default();
    let router = App::new(Routes::from(kept_routes(&runs))).middleware(Edit).router();
    let none = App::new(Routes::from(kept_routes(&Runs::default()))).middleware(Edit).kept_answers(0).router();
    let coding = ("accept-encoding", "gzip");
    let (_, filled, _) = fetch(&router, "GET", "/", &[coding]).await;
    let original = &filled[header::ETAG];
    for edit in ["none", "body", "field", "type", "private", "no-store", "no-transform", "mark", "none"] {
        let (status, mut hit, body) = fetch(&router, "GET", "/", &[coding, ("x-edit", edit)]).await;
        let (other, ordinary, bytes) = fetch(&none, "GET", "/", &[coding, ("x-edit", edit)]).await;
        assert!(hit.remove(header::AGE).is_some() && !ordinary.contains_key(header::AGE));
        assert_eq!((status, &hit, body), (other, &ordinary, bytes), "{edit}");
        match edit {
            "none" => assert_eq!(&hit[header::ETAG], original),
            "body" | "field" | "type" => assert_ne!(&hit[header::ETAG], original),
            "private" => assert_eq!(hit[header::CACHE_CONTROL], "private, no-cache"),
            "no-store" | "mark" => assert!(!hit.contains_key(header::ETAG)),
            _ => {}
        }
    }
    assert_eq!(runs.count(), 1);
}

/// A kept page's tag and its bytes in every coding are those the handler's own answer has in an
/// app that keeps none: only who makes them, and how often, differs.
#[tokio::test]
async fn a_kept_page_has_the_tag_and_the_coded_bytes_of_the_handler_s_answer() {
    let (runs, each) = (Runs::default(), Runs::default());
    let kept = App::new(Routes::from(kept_routes(&runs))).router();
    let none = App::new(Routes::from(kept_routes(&each))).kept_answers(0).router();
    // zstd only where the build has it, or has no compression to read the offer for.
    let codings: &[&str] = if cfg!(feature = "compress") || !cfg!(feature = "compress-rust") {
        &["zstd", "br", "gzip", "identity", "br", "zstd", "gzip"]
    } else {
        &["br", "gzip", "identity", "br", "gzip"]
    };
    for &coding in codings {
        let asked = [("accept-encoding", coding)];
        let (_, made, body) = fetch(&none, "GET", "/", &asked).await;
        let (_, mut given, same) = fetch(&kept, "GET", "/", &asked).await;
        given.remove(header::AGE);
        assert!(same == body, "{coding}: the same bytes");
        // Not made again for the next request: the very bytes the first one was sent, which is
        // how the stages after the handler know the kept page's hash and coded forms are theirs.
        let (_, _, again) = fetch(&kept, "GET", "/", &asked).await;
        assert_eq!(again.as_ptr(), same.as_ptr(), "{coding}: the bytes made once");
        let (_, _, each) = fetch(&none, "GET", "/", &asked).await;
        assert_ne!(each.as_ptr(), body.as_ptr(), "{coding}: an app that keeps none makes them each time");
        #[cfg(feature = "compress-rust")]
        assert_eq!(given.get(header::CONTENT_ENCODING).map(|v| v.to_str().unwrap()), (coding != "identity").then_some(coding));
        assert_eq!(given, made, "{coding}");
        assert_eq!(given.contains_key(header::ETAG), coding != "identity", "{coding}");
        if let Some(tag) = given.get(header::ETAG) {
            let asked = [("accept-encoding", coding), ("if-none-match", tag.to_str().unwrap())];
            assert_eq!(fetch(&kept, "GET", "/", &asked).await.0, StatusCode::NOT_MODIFIED, "{coding}");
        }
    }
    assert_eq!((runs.count(), each.count()), (1, 2 * codings.len()), "one render for all of them");
}

/// A write drops what is kept at its path, whatever the query and whatever it is answered (the
/// router's own answer for a method the path has no handler for included), and one that goes
/// through drops the place it redirects to. No other path's page is dropped.
#[tokio::test]
async fn a_write_drops_the_pages_kept_at_its_path() {
    let (runs, read) = (Runs::default(), Runs::default());
    let counted = read.clone();
    // A page with no write of its own, in an app that has a `POST` elsewhere.
    let only_read = move |req: Req| {
        counted.ran();
        async move { Public::new(Duration::from_secs(60), req.test_page_for("Read", html! { <p>"read"</p> })) }
    };
    let routes = kept_routes(&runs).route("/read", crate::route::get(only_read).0);
    let router = App::new(Routes::from(routes)).router();
    let same_origin = [("sec-fetch-site", "same-origin")];
    let reads = |router: Router| async move {
        fetch(&router, "GET", "/", &[]).await;
        fetch(&router, "GET", "/", &[]).await;
    };
    reads(router.clone()).await;
    assert_eq!(runs.count(), 1);
    // A write another site sent is refused before the app's middleware and is not counted, or
    // any site could have the app's pages made again through its visitors' browsers.
    let cross = [("origin", "https://other.example"), ("sec-fetch-site", "cross-site")];
    let (status, _, _) = fetch(&router, "POST", "/", &cross).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    reads(router.clone()).await;
    assert_eq!(runs.count(), 1, "a write another site sent");
    // The router's own answers: the route has no `POST` (405), and no route has a `DELETE` (501).
    // A middleware may have met either, so each counts as any write does.
    assert!(!fetch(&router, "GET", "/read", &[]).await.1.contains_key(header::AGE));
    assert!(fetch(&router, "GET", "/read", &[]).await.1.contains_key(header::AGE));
    let (status, _, _) = fetch(&router, "POST", "/read", &same_origin).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(!fetch(&router, "GET", "/read", &[]).await.1.contains_key(header::AGE));
    assert!(fetch(&router, "GET", "/", &[]).await.1.contains_key(header::AGE), "and that path alone");
    assert_eq!((runs.count(), read.count()), (1, 2), "a write to a path with no handler for it");
    let (status, _, _) = fetch(&router, "DELETE", "/", &same_origin).await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    reads(router.clone()).await;
    assert_eq!(runs.count(), 2, "a write in a method no route has");
    let (status, _, _) = fetch(&router, "PUT", "/", &same_origin).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    reads(router.clone()).await;
    assert_eq!(runs.count(), 3, "a write its handler refused, which may have saved first");
    let (status, _, _) = fetch(&router, "POST", "/", &same_origin).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    reads(router.clone()).await;
    assert_eq!(runs.count(), 4, "a write to the page's URL");
    let (status, headers, _) = fetch(&router, "POST", "/saved", &same_origin).await;
    assert_eq!((status, headers[header::LOCATION].to_str().unwrap()), (StatusCode::SEE_OTHER, "/"));
    reads(router.clone()).await;
    assert_eq!(runs.count(), 5, "a write that redirects to it");
    // As the runtime's form submit is answered: the place is in `corten-location`.
    let (_, headers, _) = fetch(&router, "POST", "/saved", &[("sec-fetch-site", "same-origin"), ("corten", "action")]).await;
    assert_eq!(headers["corten-location"], "/", "{headers:?}");
    reads(router.clone()).await;
    assert_eq!(runs.count(), 6);
    // Every page at the path: a named post is `?do=name` there, and the page has other queries.
    fetch(&router, "GET", "/?page=2", &[]).await;
    assert_eq!(runs.count(), 7);
    let (status, _, _) = fetch(&router, "POST", "/?do=save", &same_origin).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    fetch(&router, "GET", "/?page=2", &[]).await;
    reads(router.clone()).await;
    assert_eq!(runs.count(), 9, "the page and its other query, both made again");
    assert!(fetch(&router, "GET", "/read", &[]).await.1.contains_key(header::AGE), "and no other path's page");
}

#[derive(crate::Route)]
#[route("/items")]
struct InvalidatedItems;

fn routes_with_kept_items() -> Table {
    let listing = |req: Req| async move {
        let text = "item ".repeat(400);
        Public::new(Duration::from_secs(60), req.test_page_for("Items", html! { <p>{text}</p> }))
    };
    Table::new().route("/items", crate::route::get(listing).0).route("/other", crate::route::get(listing).0)
}

fn edit_kept_items(kept: crate::KeptAnswers) -> crate::router::MethodSet<()> {
    crate::router::post(move || {
        kept.changed(&InvalidatedItems);
        async { StatusCode::NO_CONTENT }
    })
}

#[tokio::test]
async fn an_explicit_change_drops_a_different_path_and_all_its_queries() {
    let router = App::with_kept_invalidation(|kept| {
        let routes = routes_with_kept_items()
            .route("/note", crate::router::post(|| async { StatusCode::NO_CONTENT }))
            .route("/edit", edit_kept_items(kept));
        App::new(Routes::from(routes))
    })
    .router();
    let kept = |path| {
        let router = &router;
        async move { fetch(router, "GET", path, &[]).await.1.contains_key(header::AGE) }
    };
    for path in ["/items", "/items?page=2", "/other"] {
        assert!(!kept(path).await);
        assert!(kept(path).await);
    }
    let same_origin = [("sec-fetch-site", "same-origin")];
    assert_eq!(fetch(&router, "POST", "/note", &same_origin).await.0, StatusCode::NO_CONTENT);
    assert!(kept("/items").await, "an unnamed change leaves it alone");
    assert_eq!(fetch(&router, "POST", "/edit", &same_origin).await.0, StatusCode::NO_CONTENT);
    assert!(!kept("/items").await);
    assert!(!kept("/items?page=2").await);
    assert!(kept("/other").await, "another path is unchanged");
    assert!(kept("/items").await, "the fresh answer is kept");
}

#[tokio::test]
async fn an_app_task_names_the_path_in_the_store_the_server_uses() {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::sync::oneshot;

    let (change, changed) = oneshot::channel::<()>();
    let (record, recorded) = oneshot::channel();
    let (notice, noticed) = oneshot::channel();
    let app = App::with_kept_invalidation(|kept| {
        App::new(Routes::from(routes_with_kept_items())).task("change", |signal| async move {
            changed.await.unwrap();
            kept.changed(&InvalidatedItems);
            record.send(()).unwrap();
            notice.send(signal.aborted().await).unwrap();
        })
    });
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, app, async {
        let _ = stopped.await;
    }));
    let kept = |path| async move {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let request = format!("GET {path} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        answer.lines().any(|line| line.to_ascii_lowercase().starts_with("age:"))
    };
    assert!(!kept("/items").await);
    assert!(kept("/items").await);
    change.send(()).unwrap();
    recorded.await.unwrap();
    assert!(!kept("/items").await, "the task dropped the server's copy");
    assert!(kept("/items").await);
    stop.send(()).unwrap();
    assert_eq!(tokio::time::timeout(Duration::from_secs(10), noticed).await.unwrap().unwrap(), crate::Abort::Shutdown);
    server.await.unwrap().unwrap();
}

#[derive(Clone)]
struct RebuildWrite(Rebuilds);

impl crate::Middleware for RebuildWrite {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        if req.method() == http::Method::POST {
            self.0.call(req, next).await
        } else {
            next.run(req).await
        }
    }
}

#[tokio::test]
async fn an_explicit_change_uses_the_app_store_after_middleware_rebuilds_the_write() {
    for rebuild in [Rebuilds::Fresh, Rebuilds::Replaced] {
        let router = App::with_kept_invalidation(|kept| {
            App::new(Routes::from(routes_with_kept_items().route("/edit", edit_kept_items(kept))))
                .middleware(RebuildWrite(rebuild))
        })
        .router();
        assert!(!fetch(&router, "GET", "/items", &[]).await.1.contains_key(header::AGE));
        assert!(fetch(&router, "GET", "/items", &[]).await.1.contains_key(header::AGE));
        assert_eq!(fetch(&router, "POST", "/edit", &[("sec-fetch-site", "same-origin")]).await.0, StatusCode::NO_CONTENT);
        assert!(!fetch(&router, "GET", "/items", &[]).await.1.contains_key(header::AGE), "{rebuild:?}");
    }
}

#[tokio::test]
async fn an_earlier_extractor_taking_the_signal_does_not_lose_the_cache() {
    struct TakesSignal;

    impl crate::extract::FromRequestParts<()> for TakesSignal {
        type Rejection = std::convert::Infallible;

        async fn from_request_parts(parts: &mut http::request::Parts, _: &()) -> Result<Self, Self::Rejection> {
            assert!(parts.extensions.remove::<crate::Signal>().is_some());
            Ok(Self)
        }
    }

    let router = App::with_kept_invalidation(|kept| {
        let routes = routes_with_kept_items().route(
            "/edit",
            crate::router::post(move |_: TakesSignal| {
                kept.changed(&InvalidatedItems);
                async { StatusCode::NO_CONTENT }
            }),
        );
        App::new(Routes::from(routes)).middleware(RebuildWrite(Rebuilds::Replaced))
    })
    .router();
    assert!(!fetch(&router, "GET", "/items", &[]).await.1.contains_key(header::AGE));
    assert!(fetch(&router, "GET", "/items", &[]).await.1.contains_key(header::AGE));
    assert_eq!(fetch(&router, "POST", "/edit", &[("sec-fetch-site", "same-origin")]).await.0, StatusCode::NO_CONTENT);
    assert!(!fetch(&router, "GET", "/items", &[]).await.1.contains_key(header::AGE));
}

#[tokio::test]
async fn a_forwarded_rebuilt_write_changes_only_the_app_serving_it() {
    for rebuild in [Rebuilds::Fresh, Rebuilds::Replaced] {
        let inner = App::with_kept_invalidation(|kept| {
            App::new(Routes::from(routes_with_kept_items().route("/edit", edit_kept_items(kept))))
        })
        .router();
        let forwarded = inner.clone();
        let outer = App::new(Routes::from(routes_with_kept_items().route(
            "/edit",
            crate::router::post(move |req: Request| {
                let forwarded = forwarded.clone();
                async move { forwarded.oneshot(req).await.unwrap() }
            }),
        )))
        .middleware(RebuildWrite(rebuild))
        .router();
        for router in [&inner, &outer] {
            assert!(!fetch(router, "GET", "/items", &[]).await.1.contains_key(header::AGE));
            assert!(fetch(router, "GET", "/items", &[]).await.1.contains_key(header::AGE));
        }
        assert_eq!(fetch(&outer, "POST", "/edit", &[("sec-fetch-site", "same-origin")]).await.0, StatusCode::NO_CONTENT);
        assert!(!fetch(&inner, "GET", "/items", &[]).await.1.contains_key(header::AGE), "inner: {rebuild:?}");
        assert!(fetch(&outer, "GET", "/items", &[]).await.1.contains_key(header::AGE), "outer: {rebuild:?}");
    }
}

#[derive(crate::Route)]
#[route("/files/{name}")]
struct InvalidatedFile<'a> {
    name: &'a str,
}

#[derive(crate::view::Id)]
struct FileTop;

/// A parameterized link and the path a client asks for name one page's count, though they escape
/// it differently: the link escapes the brackets and the space, a browser sends the brackets as
/// they are. The place the link carries (`#..`) is not part of the path.
#[tokio::test]
async fn an_explicit_change_names_a_parameterized_link_as_the_client_asks_for_it() {
    use crate::Route as _;

    let place = InvalidatedFile { name: "a(b) c" }.at(FileTop);
    let link = crate::route::link(&place);
    assert!(link.starts_with("/files/a%28b%29%20c#"), "{link}");
    let router = App::with_kept_invalidation(|kept| {
        let listing = |req: Req| async move {
            let text = "file ".repeat(400);
            Public::new(Duration::from_secs(60), req.test_page_for("File", html! { <p>{text}</p> }))
        };
        let edit = crate::router::post(move || {
            kept.changed(&InvalidatedFile { name: "a(b) c" }.at(FileTop));
            async { StatusCode::NO_CONTENT }
        });
        App::new(Routes::from(Table::new().route("/files/{name}", crate::route::get(listing).0).route("/edit", edit)))
    })
    .router();
    let kept = |path| {
        let router = &router;
        async move {
            let (status, headers, _) = fetch(router, "GET", path, &[]).await;
            assert_eq!(status, StatusCode::OK, "{path}");
            headers.contains_key(header::AGE)
        }
    };
    let named = ["/files/a(b)%20c", "/files/a(b)%20c?page=2", "/files/a%28b%29%20c"];
    for path in named.into_iter().chain(["/files/a(b)"]) {
        assert!(!kept(path).await, "{path}");
        assert!(kept(path).await, "{path}");
    }
    assert_eq!(fetch(&router, "POST", "/edit", &[("sec-fetch-site", "same-origin")]).await.0, StatusCode::NO_CONTENT);
    for path in named {
        assert!(!kept(path).await, "{path} is the named page");
    }
    assert!(kept("/files/a(b)").await, "another file is unchanged");
}

/// Where the app keeps nothing (no bound, no `Public` route, `corten dev`) the router does not
/// give the handle a store, and naming a change is a no-op; the app that keeps answers is the
/// control.
#[tokio::test]
async fn an_explicit_change_is_a_no_op_where_the_app_keeps_nothing() {
    for case in ["keeps", "kept_answers(0)", "no Public route", "dev"] {
        let mut handle = None;
        let router = App::with_kept_invalidation(|kept| {
            handle = Some(kept.clone());
            let routes = if case == "no Public route" {
                Table::new().route("/items", get(|| async { "item ".repeat(400) }))
            } else {
                routes_with_kept_items()
            };
            let app = App::new(Routes::from(routes.route("/edit", edit_kept_items(kept))));
            match case {
                "kept_answers(0)" => app.kept_answers(0),
                "dev" => app.dev(true),
                _ => app,
            }
        })
        .router();
        let keeps = case == "keeps";
        assert_eq!(handle.expect("the setup ran").bound(), keeps, "{case}");
        let router = &router;
        let kept = || async move { fetch(router, "GET", "/items", &[]).await.1.contains_key(header::AGE) };
        assert!(!kept().await, "{case}");
        assert_eq!(kept().await, keeps, "{case}");
        assert_eq!(
            fetch(router, "POST", "/edit", &[("sec-fetch-site", "same-origin")]).await.0,
            StatusCode::NO_CONTENT,
            "{case}"
        );
        assert!(!kept().await, "{case}");
    }
}

#[test]
#[should_panic(expected = "kept invalidation is set twice")]
fn kept_invalidation_set_twice_for_one_app_panics() {
    let _ = App::with_kept_invalidation(|_| App::with_kept_invalidation(|_| App::new(Routes::from(routes_with_kept_items()))));
}

#[tokio::test]
async fn an_absolute_form_write_drops_the_page_named_by_a_matching_location() {
    let runs = Runs::default();
    let location =
        |url: &'static str| crate::router::post(move || async move { (StatusCode::SEE_OTHER, [(header::LOCATION, url)]) });
    let routes = kept_routes(&runs)
        .route("/update", location("https://catalog.example/"))
        .route("/elsewhere", location("https://proxy.example/"));
    let router = App::new(Routes::from(routes)).policy(crate::security::Policy::new().host("catalog.example")).router();
    let host = [("host", "catalog.example")];
    assert_eq!(fetch(&router, "GET", "/", &host).await.0, StatusCode::OK);
    assert!(fetch(&router, "GET", "/", &host).await.1.contains_key(header::AGE));
    let headers = [("host", "proxy.example"), ("content-type", "application/json")];
    let (status, _, _) = fetch(&router, "POST", "https://catalog.example/update", &headers).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(fetch(&router, "GET", "/", &host).await.0, StatusCode::OK);
    assert_eq!(runs.count(), 2, "the write's Location names the target authority, so the page is made again");
    assert_eq!(fetch(&router, "POST", "https://catalog.example/elsewhere", &headers).await.0, StatusCode::SEE_OTHER);
    assert!(fetch(&router, "GET", "/", &host).await.1.contains_key(header::AGE));
    assert_eq!(runs.count(), 2, "a Location on the Host line's authority alone does not drop this page");
}

/// What a write's handler finds: whether the app has a store of kept pages, and whether the
/// write is counted, for its path or with the writes from before the app counts by path.
async fn store_and_count(signal: crate::Signal) -> String {
    let store = signal.shared().is_some_and(|shared| shared.kept.is_some());
    format!("store={store} counted={}", signal.counts_a_write())
}

/// Whether an app keeps pages is known when its router is made: one with no `Public` page has no
/// store, so its writes are not counted, while one with a `Public` page in its own routes or in an
/// area counts every write and still drops the page a write goes to.
#[tokio::test]
async fn only_an_app_with_a_public_page_counts_its_writes() {
    let same_origin = [("sec-fetch-site", "same-origin")];
    let edit = || Table::new().route("/items/{id}/edit", crate::router::get(|| async { "edit" }).post(store_and_count));
    let write = |router: Router| async move {
        let (status, _, body) = fetch(&router, "POST", "/items/7/edit", &same_origin).await;
        assert_eq!(status, StatusCode::OK);
        String::from_utf8(body.to_vec()).unwrap()
    };
    let none = App::new(Routes::from(edit())).router();
    assert_eq!(write(none).await, "store=false counted=false", "no Public page");

    let runs = Runs::default();
    let router = App::new(Routes::from(edit().merge(kept_routes(&runs)))).router();
    assert_eq!(write(router.clone()).await, "store=true counted=true", "a Public page in the app's routes");
    fetch(&router, "GET", "/", &[]).await;
    assert!(fetch(&router, "GET", "/", &[]).await.1.contains_key(header::AGE));
    assert_eq!(fetch(&router, "POST", "/", &same_origin).await.0, StatusCode::NO_CONTENT);
    assert!(!fetch(&router, "GET", "/", &[]).await.1.contains_key(header::AGE), "the write dropped it");
    assert_eq!(runs.count(), 2);

    let area = App::new(Routes::from(edit())).area(shelf_url::area).router();
    assert_eq!(write(area).await, "store=true counted=true", "a Public page in an area");
    let off = App::new(Routes::from(edit().merge(kept_routes(&runs)))).kept_answers(0).router();
    assert_eq!(write(off).await, "store=false counted=false", "an app that keeps none");
    // Under `corten dev` the store stands, keeping nothing, so what decides a release build's
    // keeping runs as it does there (a page a write is made under says so).
    let dev = App::new(Routes::from(edit().merge(kept_routes(&runs)))).dev(true).router();
    assert_eq!(write(dev.clone()).await, "store=true counted=true", "under corten dev");
    fetch(&dev, "GET", "/", &[]).await;
    assert!(!fetch(&dev, "GET", "/", &[]).await.1.contains_key(header::AGE), "and nothing is kept under corten dev");

    // A `Public` whole body is kept from a size, in every build: an app whose only `Public`
    // route answers one has a store, whether or not the body turns out large enough.
    let words = || async { Public::new(Duration::from_secs(60), "words") };
    let body = App::new(Routes::from(edit().route("/words", crate::route::get(words).0))).router();
    assert_eq!(write(body).await, "store=true counted=true", "a Public body alone");
    // A file is a whole body too, kept or not: which is known only as each is made.
    let file = || async { Public::new(Duration::from_secs(60), crate::Media::new("image/png", &[0x89u8; 4][..])) };
    let filed = App::new(Routes::from(edit().route("/mark.png", crate::route::get(file).0))).router();
    assert_eq!(write(filed).await, "store=true counted=true", "a Public file alone");
}

static COUNTER_RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A layout read the counter's route says its page gives, so none is started for it.
struct CounterCount;

impl crate::LayoutRead for CounterCount {
    type Value = u32;

    fn start(&self, _: &http::request::Parts) -> Option<impl std::future::Future<Output = u32> + Send + 'static> {
        None::<std::future::Ready<u32>>
    }

    fn view(count: &u32) -> impl Render + '_ {
        html! { {*count} }
    }
}

#[crate::routes]
mod counter_url {
    #[route("/counter", any = counter_page, gives(CounterCount))]
    pub struct Counter;
}

async fn counter_page(req: Req) -> Public<HtmlResult> {
    COUNTER_RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Public::new(Duration::from_secs(60), req.test_page_for("Counter", html! { <p>"counter"</p> }))
}

/// The only page an app keeps can be one an `any = ..` route that gives a layout read answers,
/// at the path of a write that keeps none: the two are one route, which still keeps the page
/// (`GET` reaches the `any` handler) and counts the write, which drops it.
#[tokio::test]
async fn a_kept_page_from_any_with_gives_merged_beside_a_write_is_kept_and_dropped() {
    use std::sync::atomic::Ordering;
    let typed = counter_url::router();
    // The write on the left and the kept page's route on the right, as `Table::merge` places them.
    let table = Table::new().route("/counter", crate::router::post(store_and_count)).merge(typed.0);
    let router = App::new(Routes(table, typed.1, typed.2)).router();
    fetch(&router, "GET", "/counter", &[]).await;
    let (status, headers, _) = fetch(&router, "GET", "/counter", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers.contains_key(header::AGE), "kept: {headers:?}");
    assert_eq!(COUNTER_RUNS.load(Ordering::Relaxed), 1);
    let (status, headers, body) = fetch(&router, "HEAD", "/counter", &[]).await;
    assert!(status == StatusCode::OK && headers.contains_key(header::AGE) && body.is_empty());
    assert_eq!(COUNTER_RUNS.load(Ordering::Relaxed), 1, "the shared any handler is not called again");
    let (status, _, body) = fetch(&router, "POST", "/counter", &[("sec-fetch-site", "same-origin")]).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, &b"store=true counted=true"[..]));
    let (_, headers, _) = fetch(&router, "GET", "/counter", &[]).await;
    assert!(!headers.contains_key(header::AGE), "the write dropped it: {headers:?}");
    assert_eq!(COUNTER_RUNS.load(Ordering::Relaxed), 2, "made again");
}

/// A write counts for its path however it ends: one that
/// failed after it may have written, one whose client left, and work that outlived its request.
/// The path is the same page's however it is escaped.
#[tokio::test]
async fn a_write_that_does_not_end_with_its_answer_still_drops_its_page() {
    let (runs, writes, release) = (Runs::default(), Runs::default(), std::sync::Arc::new(tokio::sync::Notify::new()));
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        async move { Public::new(Duration::from_secs(60), req.test_page_for("Notes", html! { <p>"notes"</p> })) }
    };
    let (began, wait) = (writes.clone(), release.clone());
    // Writes, and is still at work when its client leaves.
    let slow = move |signal: crate::Signal| {
        let (began, wait) = (began.clone(), wait.clone());
        async move {
            let work = move |_| async move {
                began.ran();
                wait.notified().await;
            };
            signal.finish(work).await;
            StatusCode::NO_CONTENT
        }
    };
    let failed = || async { Err::<StatusCode, Error>(Error::status(StatusCode::INTERNAL_SERVER_ERROR)) };
    let routes = Table::new().route("/notes/{id}", crate::route::get(page).0.post(slow).put(failed));
    let router = App::new(Routes::from(routes)).router();
    let kept = |router: Router| async move { fetch(&router, "GET", "/notes/a%7Eb", &[]).await.1.contains_key(header::AGE) };
    assert!(!kept(router.clone()).await && kept(router.clone()).await);

    // The path as a form's action may write it: the same page's.
    let (status, _, _) = fetch(&router, "PUT", "/notes/a~b", &[("sec-fetch-site", "same-origin")]).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!kept(router.clone()).await, "a handler that failed may have written first");
    assert!(kept(router.clone()).await);

    let writing = tokio::spawn({
        let router = router.clone();
        async move { fetch(&router, "POST", "/notes/a~b", &[("sec-fetch-site", "same-origin")]).await }
    });
    while writes.count() == 0 {
        tokio::task::yield_now().await;
    }
    writing.abort();
    assert!(writing.await.is_err_and(|ended| ended.is_cancelled()));
    assert!(!kept(router.clone()).await, "the client left: what the handler wrote by then is written");
    assert!(kept(router.clone()).await);
    // Its work runs to its end, and what it wrote since then counts too.
    release.notify_one();
    let dropped = async {
        while kept(router.clone()).await {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), dropped).await.expect("the work's end drops the page");
    assert!(kept(router.clone()).await, "and the page made after it is kept");
    assert_eq!(runs.count(), 4);
}

/// Which inputs a kept page's handler may take is known when the app compiles: each of Corten's
/// own that reads only what the key covers, and not one that reads a body or where a stream
/// stopped, nor one of the app's own (which cannot say otherwise: `Anonymous::KEYED`).
#[test]
fn a_handler_s_inputs_say_whether_its_page_can_be_kept() {
    use crate::answer::{Accepts, AnonymousInputs};
    fn keyed<Args>() -> bool
    where
        AnonymousInputs: Accepts<Args>,
    {
        <AnonymousInputs as Accepts<Args>>::KEYED
    }
    assert!(keyed::<()>() && keyed::<(Req,)>());
    // Corten fills none of its keyed inputs as an `Option`, so an `Option` of one is the app's (#1803).
    assert!(!keyed::<(Option<Req>,)>() && !keyed::<(Option<crate::Params<caller_url::Catalog>>,)>());
    // Corten reads a `Form` only as the last argument: one before it is the app's own (#1803).
    assert!(keyed::<(Req, crate::Form<()>)>() && !keyed::<(crate::Form<()>, Req)>());
    assert!(keyed::<(
        crate::Params<caller_url::Catalog>,
        crate::extract::State<()>,
        crate::Signal,
        http::Method,
        http::Uri,
        Req,
        crate::Form<()>
    )>());
    assert!(!keyed::<(Req, Device)>() && !keyed::<(Option<Device>,)>(), "an input of the app's own");
    assert!(!keyed::<(crate::Upload<()>, Req)>() && !keyed::<(crate::LiveSince,)>() && !keyed::<(Req, crate::LiveSince)>());
    #[cfg(feature = "json")]
    assert!(!keyed::<(crate::Json<()>,)>());
    #[cfg(feature = "feed")]
    assert!(!keyed::<(corten_feed::Since,)>());
}

/// A page whose handler was reading while a write to its path went through may show what was
/// there before: it is sent, and not kept. The write here is counted by its path, another page
/// having been kept before it.
#[tokio::test]
async fn a_page_made_while_a_write_went_through_is_not_kept() {
    let (runs, written) = (Runs::default(), std::sync::Arc::new(tokio::sync::Notify::new()));
    let (counted, wait) = (runs.clone(), written.clone());
    let page = move |req: Req| {
        counted.ran();
        let (first, wait) = (counted.count() == 1, wait.clone());
        async move {
            if first {
                wait.notified().await;
            }
            Public::new(Duration::from_secs(60), req.test_page_for("Slow", html! { <p>"slow"</p> }))
        }
    };
    let other =
        |req: Req| async move { Public::new(Duration::from_secs(60), req.test_page_for("Other", html! { <p>"other"</p> })) };
    let how = |signal: crate::Signal| async move { signal.counted_as() };
    let routes = Table::new().route("/", crate::route::get(page).0.post(how)).route("/other", crate::route::get(other).0);
    let router = App::new(Routes::from(routes)).router();
    fetch(&router, "GET", "/other", &[]).await;
    let reading = tokio::spawn({
        let router = router.clone();
        async move { fetch(&router, "GET", "/", &[]).await }
    });
    while runs.count() == 0 {
        tokio::task::yield_now().await;
    }
    let (status, _, counted) = fetch(&router, "POST", "/", &[("sec-fetch-site", "same-origin")]).await;
    assert_eq!((status, &counted[..]), (StatusCode::OK, &b"path"[..]));
    written.notify_one();
    let (status, headers, _) = reading.await.unwrap();
    assert!(status == StatusCode::OK && !headers.contains_key(header::AGE));
    let (_, headers, _) = fetch(&router, "GET", "/", &[]).await;
    assert!(runs.count() == 2 && !headers.contains_key(header::AGE), "made again after the write: {headers:?}");
    let (_, headers, _) = fetch(&router, "GET", "/", &[]).await;
    assert!(runs.count() == 2 && headers.contains_key(header::AGE), "and that one is kept");
}

/// An app counts its writes by path once it has made an answer it may keep. Until then a write
/// reads nothing of its path and is counted with the others like it: an answer the app does not
/// keep makes no counts, however often it is asked for, and a page whose handler read while such
/// a write went through, at any path, is sent and not kept. Once the counts are there a write
/// drops only what is kept at its own path.
#[tokio::test]
async fn a_write_is_counted_by_path_once_an_answer_may_be_kept() {
    let same_origin = [("sec-fetch-site", "same-origin")];
    let (runs, written) = (Runs::default(), std::sync::Arc::new(tokio::sync::Notify::new()));
    let (counted, wait) = (runs.clone(), written.clone());
    let page = move |req: Req| {
        counted.ran();
        let (first, wait) = (counted.count() == 1, wait.clone());
        async move {
            if first {
                wait.notified().await;
            }
            Public::new(Duration::from_secs(60), req.test_page_for("Slow", html! { <p>"slow"</p> }))
        }
    };
    // A body too small for any build to keep.
    let words = || async { Public::new(Duration::from_secs(60), "words") };
    let how = |signal: crate::Signal| async move { signal.counted_as() };
    let routes = Table::new()
        .route("/", crate::route::get(page).0)
        .route("/words", crate::route::get(words).0)
        .route("/items/{id}/edit", crate::router::post(how));
    let router = App::new(Routes::from(routes)).router();
    let write = |router: Router| async move {
        let (status, _, body) = fetch(&router, "POST", "/items/7/edit", &same_origin).await;
        assert_eq!(status, StatusCode::OK);
        String::from_utf8(body.to_vec()).unwrap()
    };
    assert_eq!(write(router.clone()).await, "early", "nothing asked for yet");
    for _ in 0..3 {
        assert!(!fetch(&router, "GET", "/words", &[]).await.1.contains_key(header::AGE));
    }
    assert_eq!(write(router.clone()).await, "early", "an answer the app does not keep makes no counts");

    let reading = tokio::spawn({
        let router = router.clone();
        async move { fetch(&router, "GET", "/", &[]).await }
    });
    while runs.count() == 0 {
        tokio::task::yield_now().await;
    }
    assert_eq!(write(router.clone()).await, "early", "a page asked for and not yet made makes none either");
    written.notify_one();
    let (status, headers, _) = reading.await.unwrap();
    assert!(status == StatusCode::OK && !headers.contains_key(header::AGE));
    // The page was not kept, and it made the counts all the same: an app whose writes never
    // pause would otherwise never come to count them by path.
    assert_eq!(write(router.clone()).await, "path", "an answer that may be kept was made");
    let (_, headers, _) = fetch(&router, "GET", "/", &[]).await;
    assert!(runs.count() == 2 && !headers.contains_key(header::AGE), "its handler read across a write: {headers:?}");
    assert_eq!(write(router.clone()).await, "path");
    let (_, headers, _) = fetch(&router, "GET", "/", &[]).await;
    assert!(runs.count() == 2 && headers.contains_key(header::AGE), "a write at another path leaves it: {headers:?}");

    // An answer too large for the store makes no counts: none is made for what cannot be kept.
    let small = kept_routes(&Runs::default()).route("/items/{id}/edit", crate::router::post(how));
    let small = App::new(Routes::from(small)).kept_answers(4096).router();
    fetch(&small, "GET", "/", &[]).await;
    assert!(!fetch(&small, "GET", "/", &[]).await.1.contains_key(header::AGE), "larger than an eighth of the bound");
    assert_eq!(write(small).await, "early");
}

/// A write that began before the app counted writes by path read nothing of its path, so its
/// answer drops every page kept since it began, at whatever path. One that begins after is
/// counted by its path and drops no other's.
#[tokio::test]
async fn a_write_from_before_the_counts_drops_every_page_kept_since() {
    let (runs, writes, release) = (Runs::default(), Runs::default(), std::sync::Arc::new(tokio::sync::Notify::new()));
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        async move { Public::new(Duration::from_secs(60), req.test_page_for("Notes", html! { <p>"notes"</p> })) }
    };
    let (began, wait) = (writes.clone(), release.clone());
    let slow = move || {
        let (began, wait) = (began.clone(), wait.clone());
        async move {
            began.ran();
            wait.notified().await;
            StatusCode::NO_CONTENT
        }
    };
    let routes = Table::new()
        .route("/notes", crate::route::get(page.clone()).0)
        .route("/list", crate::route::get(page).0)
        .route("/save", crate::router::post(slow));
    let router = App::new(Routes::from(routes)).router();
    let kept = |path: &'static str| {
        let router = router.clone();
        async move { fetch(&router, "GET", path, &[]).await.1.contains_key(header::AGE) }
    };
    let save = || {
        let router = router.clone();
        async move { fetch(&router, "POST", "/save", &[("sec-fetch-site", "same-origin")]).await.0 }
    };
    let writing = tokio::spawn(save());
    while writes.count() == 0 {
        tokio::task::yield_now().await;
    }
    assert!(!kept("/notes").await && kept("/notes").await && !kept("/list").await && kept("/list").await);
    assert_eq!(runs.count(), 2);
    release.notify_one();
    assert_eq!(writing.await.unwrap(), StatusCode::NO_CONTENT);
    assert!(!kept("/notes").await && !kept("/list").await, "what its handler may have changed is not known by path");
    assert!(kept("/notes").await && kept("/list").await);
    assert_eq!(runs.count(), 4);
    // The next write to that path finds the counts.
    release.notify_one();
    assert_eq!(save().await, StatusCode::NO_CONTENT);
    assert!(kept("/notes").await && kept("/list").await, "a write at another path");
    assert_eq!(runs.count(), 4);
}

/// Work a write left behind (`signal.finish`) counts as the write was counted. One that began
/// before the app counted writes by path, whose client then left, drops what was kept by the
/// time its work ends, at whatever path.
#[tokio::test]
async fn work_left_by_a_write_from_before_the_counts_drops_what_was_kept_since() {
    let (runs, writes, release) = (Runs::default(), Runs::default(), std::sync::Arc::new(tokio::sync::Notify::new()));
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        async move { Public::new(Duration::from_secs(60), req.test_page_for("Notes", html! { <p>"notes"</p> })) }
    };
    let (began, wait) = (writes.clone(), release.clone());
    let slow = move |signal: crate::Signal| {
        let (began, wait) = (began.clone(), wait.clone());
        async move {
            let work = move |_| async move {
                began.ran();
                wait.notified().await;
            };
            signal.finish(work).await;
            StatusCode::NO_CONTENT
        }
    };
    let routes = Table::new().route("/notes", crate::route::get(page).0).route("/save", crate::router::post(slow));
    let router = App::new(Routes::from(routes)).router();
    let kept = |router: Router| async move { fetch(&router, "GET", "/notes", &[]).await.1.contains_key(header::AGE) };

    // The write begins before anything is asked for, and its client leaves.
    let writing = tokio::spawn({
        let router = router.clone();
        async move { fetch(&router, "POST", "/save", &[("sec-fetch-site", "same-origin")]).await }
    });
    while writes.count() == 0 {
        tokio::task::yield_now().await;
    }
    writing.abort();
    assert!(writing.await.is_err_and(|ended| ended.is_cancelled()));
    assert!(!kept(router.clone()).await && kept(router.clone()).await, "a page made after the client left is kept");
    assert_eq!(runs.count(), 1);
    // Its work runs to its end, and what it wrote since then counts.
    release.notify_one();
    let dropped = async {
        while kept(router.clone()).await {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), dropped).await.expect("the work's end drops the page");
    assert!(kept(router.clone()).await, "and the page made after it is kept");
    assert_eq!(runs.count(), 2);
}

static SHELF_RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[crate::routes(area = Shelf)]
mod shelf_url {
    #[route("/shelf")]
    pub struct Shelf;

    #[route("/shelf/books", get = shelf_books)]
    pub struct Books;
}

async fn shelf_books(req: Req) -> Public<HtmlResult> {
    SHELF_RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Public::new(Duration::from_secs(60), req.test_page_for("Books", html! { <p>"books"</p> }))
}

/// A page in an area is kept like any other, behind the area's own middleware and with the
/// area's own policy, which is written for every request.
#[tokio::test]
async fn a_kept_page_in_an_area_passes_the_area_s_middleware_and_has_its_policy() {
    let router = App::new(Routes::new())
        .area(|area| shelf_url::area(area).middleware(Step("limit", true)).policy(|p| p.form_action("https://pay.example")))
        .router();
    let (status, first, body) = fetch(&router, "GET", "/shelf/books", &[]).await;
    assert_eq!(status, StatusCode::OK);
    let (_, mut again, same) = fetch(&router, "GET", "/shelf/books", &[]).await;
    assert_eq!(SHELF_RUNS.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert!(again.remove(header::AGE).is_some() && again == first && same == body, "{again:?}");
    assert!(first[header::CONTENT_SECURITY_POLICY].to_str().unwrap().contains("https://pay.example"), "{first:?}");
    let (status, _, _) = fetch(&router, "GET", "/shelf/books", &[("x-flood", "1")]).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "the area's middleware still answers first");
}

static KEPT_COPY_RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[crate::routes]
mod kept_copy_url {
    #[route("/kept", get = kept_copy_page)]
    pub struct Kept;
}

async fn kept_copy_page(req: Req) -> Public<HtmlResult> {
    KEPT_COPY_RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Public::new(Duration::from_secs(60), req.test_page_for("Kept", html! { <p>"kept"</p> }))
}

/// The per-core workers' copies of the routes (`Router::for_worker`) share the app's kept answers:
/// a page kept through one worker's copy is served by another's without running its handler.
#[tokio::test]
async fn a_page_kept_through_one_worker_s_routes_is_served_by_another_s() {
    let router = App::new(kept_copy_url::router()).access_log(false).router();
    let (first, second) = (router.for_worker(), router.for_worker());
    let (status, headers, body) = fetch(&first, "GET", "/kept", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!headers.contains_key(header::AGE), "{headers:?}");
    let (status, mut again, same) = fetch(&second, "GET", "/kept", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(KEPT_COPY_RUNS.load(std::sync::atomic::Ordering::Relaxed), 1, "served kept");
    assert!(again.remove(header::AGE).is_some() && again == headers && same == body, "{again:?}");
}

static FIND_RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[crate::routes]
mod find_url {
    #[route("/find", get = find_terms)]
    pub struct Find {
        #[route(query)]
        pub terms: crate::tests::url::Terms,
    }
}

async fn find_terms(crate::Params(at): crate::Params<find_url::Find>, req: Req) -> Public<HtmlResult> {
    FIND_RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let words = at.terms.0.unwrap_or_default();
    Public::new(Duration::from_secs(60), req.test_page_for("Find", html! { <p>{words}</p> }))
}

/// A value the URL alone gives, read through `Params` by a `FromQuery` type of the app's own
/// (a rule over the whole query, here an older parameter name), keeps its page by the URL it was
/// asked with, where an extractor of the app's own would not (#1799).
#[tokio::test]
async fn a_page_whose_value_a_from_query_type_reads_is_kept_by_its_url() {
    use std::sync::atomic::Ordering::Relaxed;
    let router = App::new(find_url::router()).router();
    for (uri, words, runs, kept) in [
        ("/find?q=pika", "pika", 1, false),
        ("/find?q=pika", "pika", 1, true),
        ("/find?search=pika", "pika", 2, false),
        ("/find?search=pika", "pika", 2, true),
        ("/find?q=mew", "mew", 3, false),
    ] {
        let (status, headers, body) = fetch(&router, "GET", uri, &[]).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert_eq!(FIND_RUNS.load(Relaxed), runs, "{uri}");
        assert_eq!(headers.contains_key(header::AGE), kept, "{uri}: {headers:?}");
        assert!(String::from_utf8_lossy(&body).contains(&format!("<p>{words}</p>")), "{uri}");
    }
}

/// An extractor of the app's own that cannot tell who asks, and reads what no kept page's key
/// covers.
struct Device(bool);

impl<S: Send + Sync> crate::extract::FromRequestParts<S> for Device {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut http::request::Parts, _: &S) -> std::result::Result<Self, Response> {
        Ok(Device(parts.headers.get(header::USER_AGENT).is_some_and(|agent| agent.as_bytes().starts_with(b"Phone"))))
    }
}

impl crate::answer::Anonymous for Device {}

/// What is not kept: an answer that is not for everyone, sets a cookie, drew this request's
/// nonce, failed, is not a page or a whole body (a status alone), is a body the app does not
/// compress (a picture, a short text), has no lifetime or is
/// too large for the bound; one whose handler takes an input of the app's own, or one of Corten's
/// that reads what the key does not have (`LiveSince`); and nothing in an app that keeps none, or
/// under `corten dev`.
#[tokio::test]
async fn an_answer_is_kept_only_when_it_is_the_same_for_everyone_for_a_while() {
    use crate::route::get as typed;
    let (minute, day) = (Duration::from_secs(60), Duration::from_secs(86_400));
    let home = || html! { <p>"home"</p> };
    let routes = move || {
        Table::new()
            .route("/", typed(move |req: Req| async move { Public::new(minute, req.test_page_for("Home", home())) }).0)
            .route(
                "/catalog",
                typed(move |req: Req| async move { Public::new(minute, req.test_page_for("Catalog", home())).shared(day) }).0,
            )
            .route("/plain", typed(move |req: Req| async move { req.test_page("Plain", home()) }).0)
            .route("/statement", typed(move |req: Req| async move { NoStore(req.test_page("Statement", home())) }).0)
            .route(
                "/cookies",
                typed(move |req: Req| async move {
                    let page = req.test_page_for("Home", home()).map(|mut page| {
                        page.headers_mut().append(header::SET_COOKIE, SetCookie::new("a", "1").header());
                        page
                    });
                    Public::new(minute, page)
                })
                .0,
            )
            .route(
                "/tenant",
                typed(move |req: Req| async move {
                    let page = req.test_page_for("Home", home()).map(|mut page| {
                        page.headers_mut().append(header::VARY, HeaderValue::from_static("x-tenant"));
                        page
                    });
                    Public::new(minute, page)
                })
                .0,
            )
            .route(
                "/inputs",
                typed(move |_: http::Method, _: http::Uri, _: crate::Signal, req: Req| async move {
                    Public::new(minute, req.test_page_for("Inputs", home()))
                })
                .0,
            )
            .route("/inline", typed(inline_page).0)
            .route(
                "/gone",
                typed(move |req: Req| async move {
                    let page = req.test_page_for("Gone", home());
                    Public::new(minute, page.and_then(|page| Err::<(), Error>(Error::not_found()).map(|()| page)))
                })
                .0,
            )
            .route("/now", typed(move |req: Req| async move { Public::new(Duration::ZERO, req.test_page_for("Now", home())) }).0)
            .route("/moved", typed(move |req: Req| async move { Public::new(minute, req.redirect(&Root)) }).0)
            .route("/text", typed(move || async move { Public::new(minute, "text") }).0)
            .route("/long", typed(move || async move { Public::new(minute, "text ".repeat(300)) }).0)
            .route(
                "/file",
                typed(move || async move { Public::new(minute, Ok::<_, Error>(Media::new("image/png", &[0x89u8; 2048][..]))) }).0,
            )
            .route("/status", typed(move || async move { Public::new(minute, StatusCode::OK) }).0)
            .route(
                "/device",
                typed(move |device: Device, req: Req| async move {
                    let kind = if device.0 { "phone" } else { "desk" };
                    Public::new(minute, req.test_page_for("Device", html! { <p>{kind}</p> }))
                })
                .0,
            )
            .route(
                "/since",
                typed(
                    move |_: crate::LiveSince, req: Req| async move { Public::new(minute, req.test_page_for("Since", home())) },
                )
                .0,
            )
            .route(
                "/keyed",
                typed(move |req: Req| async move {
                    let form = html! { <form method="post">{crate::SubmitKey::field(KeyedWrite::FIELDS.submit)}</form> };
                    Public::new(minute, req.test_page_for("Keyed", form))
                })
                .0,
            )
            .route(
                "/placed",
                typed(move |req: Req| async move {
                    // Rendered to a string first, so the page's own render draws no key.
                    let form =
                        html! { <form method="post">{crate::SubmitKey::field(KeyedWrite::FIELDS.submit)}</form> }.to_html();
                    Public::new(minute, req.test_page_for("Placed", html! { <div>{crate::view::raw(form)}</div> }))
                })
                .0,
            )
            .route(
                "/recovered",
                typed(move |req: Req| async move {
                    // The same, with a page that fails rendered between the key and the page given.
                    let form =
                        html! { <form method="post">{crate::SubmitKey::field(KeyedWrite::FIELDS.submit)}</form> }.to_html();
                    let page = req
                        .page(Headless)
                        .or_else(|_| req.test_page_for("Recovered", html! { <div>{crate::view::raw(form)}</div> }));
                    Public::new(minute, page)
                })
                .0,
            )
    };
    let router = App::new(Routes::from(routes())).router();
    let kept = |router: Router, uri: &'static str| async move {
        fetch(&router, "GET", uri, &[]).await;
        fetch(&router, "GET", uri, &[]).await.1.contains_key(header::AGE)
    };
    for (uri, why) in [
        ("/plain", "not Public"),
        ("/statement", "no-store"),
        ("/cookies", "a Public page with a cookie written by hand"),
        ("/tenant", "a page that varies on a header of the app's"),
        ("/inline", "this request's nonce"),
        ("/gone", "an error page"),
        ("/now", "no lifetime"),
        ("/moved", "a redirect"),
        ("/text", "a whole body too small to keep"),
        ("/status", "a status alone has no body to keep"),
        ("/keyed", "a submit key drawn for this request"),
        ("/placed", "a submit key drawn before the page's render and placed in it as markup"),
        ("/recovered", "a submit key drawn before a page whose render failed, placed in the page given instead"),
        ("/device", "an input of the app's own, which may read a header no key covers"),
        ("/since", "an input of Corten's that reads a header no key covers"),
        ("/missing", "no route"),
    ] {
        assert!(!kept(router.clone(), uri).await, "{uri}: {why}");
    }
    for uri in ["/", "/catalog", "/inputs"] {
        assert!(kept(router.clone(), uri).await, "{uri}");
    }
    // A whole body of a size worth keeping, whatever its type: text the app compresses where
    // the build does, and a picture no build compresses.
    for uri in ["/long", "/file"] {
        assert!(kept(router.clone(), uri).await, "{uri}");
    }
    // The page that failed did fail, and each request's page has its own key.
    let recovered =
        |router: Router| async move { String::from_utf8(fetch(&router, "GET", "/recovered", &[]).await.2.to_vec()).unwrap() };
    let (first, second) = (recovered(router.clone()).await, recovered(router.clone()).await);
    assert!(first.contains("Recovered") && first.contains("<form") && first != second, "{first}\n{second}");

    /// A document whose head has no `<Corten />`, which `html!` does not build: a page of it fails.
    struct Headless;

    impl Render for Headless {
        fn render(&self, out: &mut String) {
            out.push_str("<!DOCTYPE html><html><head><title>None</title></head><body><main></main></body></html>");
        }
    }

    impl crate::view::Document for Headless {
        fn render_part(&self, out: &mut String, _: crate::view::Part) {
            self.render(out);
        }
    }
    assert!(!kept(App::new(Routes::from(routes())).kept_answers(0).router(), "/").await, "an app that keeps none");
    assert!(!kept(App::new(Routes::from(routes())).dev(true).router(), "/").await, "under corten dev");
    assert!(!kept(App::new(Routes::from(routes())).kept_answers(2048).router(), "/").await, "larger than its share of the bound");

    // What a middleware did before the handler counts: a caller it read makes the answer that
    // caller's, and a URI it changed is no longer the one the router matched the page by.
    struct Reads;

    impl crate::Middleware for Reads {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let (mut parts, body) = req.into_parts();
            if parts.headers.contains_key("viewer") {
                let _ = Caller::<Viewer>::find(&parts, &()).await;
            }
            if parts.headers.contains_key("x-rewrite") {
                parts.uri = "/?seen=1".parse().unwrap();
            }
            next.run(Request::from_parts(parts, body)).await
        }
    }

    let router = App::new(Routes::from(routes())).middleware(Reads).router();
    // With the page kept, so each is a request the kept page would have answered.
    assert!(kept(router.clone(), "/").await);
    for asked in [("viewer", "ada"), ("x-rewrite", "1")] {
        fetch(&router, "GET", "/", &[asked]).await;
        let (status, headers, _) = fetch(&router, "GET", "/", &[asked]).await;
        assert!(status == StatusCode::OK && !headers.contains_key(header::AGE), "{asked:?}: {headers:?}");
    }
    assert!(fetch(&router, "GET", "/", &[]).await.1.contains_key(header::AGE), "and neither took the kept page's place");
}

/// Under `corten dev` nothing is kept, and the log says instead, for a `GET` that shows nothing
/// about who asks, whether a release build would keep a `Public` route's answer while its store
/// has room, and if not the first reason, as the code that decides it found it: once for each
/// route and verdict. Without dev, nothing of it is logged.
#[cfg(feature = "log")]
#[tokio::test]
async fn corten_dev_says_whether_a_public_answer_is_kept_and_why_not() {
    use crate::route::get as typed;
    let minute = Duration::from_secs(60);
    let home = || html! { <p>"home"</p> };
    let routes = move || {
        Table::new()
            .route("/", typed(move |req: Req| async move { Public::new(minute, req.test_page_for("Home", home())) }).0)
            .route(
                "/stale",
                typed(move |req: Req| async move {
                    Public::new(minute, req.test_page_for("Stale", home()))
                        .stale_while_revalidate(minute)
                        .stale_if_error(minute * 2)
                })
                .0,
            )
            .route(
                "/flip",
                typed(move |req: Req, uri: http::Uri| async move {
                    let cookie = uri.query() == Some("cookie");
                    let page = req.test_page_for("Flip", home()).map(|mut page| {
                        if cookie {
                            page.headers_mut().append(header::SET_COOKIE, SetCookie::new("a", "1").header());
                        }
                        page
                    });
                    Public::new(minute, page)
                })
                .0,
            )
            // Two reasons: the first a release build's checks come to is the one said.
            .route(
                "/both",
                typed(move |req: Req| async move {
                    let page = req.test_page_for("Both", home()).map(|mut page| {
                        page.headers_mut().insert(header::ETAG, HeaderValue::from_static("\"own\""));
                        page.headers_mut().append(header::SET_COOKIE, SetCookie::new("a", "1").header());
                        page
                    });
                    Public::new(minute, page)
                })
                .0,
            )
            .route(
                "/device",
                typed(move |device: Device, req: Req| async move {
                    let kind = if device.0 { "phone" } else { "desk" };
                    Public::new(minute, req.test_page_for("Device", html! { <p>{kind}</p> }))
                })
                .0,
            )
            .route(
                "/keyed",
                typed(move |req: Req| async move {
                    let form = html! { <form method="post">{crate::SubmitKey::field(KeyedWrite::FIELDS.submit)}</form> };
                    Public::new(minute, req.test_page_for("Keyed", form))
                })
                .0,
            )
            .route("/inline", typed(inline_page).0)
            .route("/now", typed(move |req: Req| async move { Public::new(Duration::ZERO, req.test_page_for("Now", home())) }).0)
            .route("/text", typed(move || async move { Public::new(minute, "text") }).0)
            .route("/status", typed(move || async move { Public::new(minute, StatusCode::OK) }).0)
            .route("/plain", typed(move |req: Req| async move { req.test_page("Plain", home()) }).0)
    };
    let lines = Lines(std::sync::Arc::default());
    let _logging = log_to(&lines);
    // What one request logged.
    let logged = |router: Router, uri: &'static str, headers: &'static [(&'static str, &'static str)]| {
        let lines = lines.clone();
        async move {
            lines.0.lock().unwrap().clear();
            let (status, answer, _) = fetch(&router, "GET", uri, headers).await;
            assert!(!answer.contains_key(header::AGE), "{uri}: nothing is given from the store");
            let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
            (status, text)
        }
    };
    let dev = App::new(Routes::from(routes())).dev(true).router();
    let kept = "is Public, and a release build would keep its answer for 60 s while its store has room";
    let not = "is Public, but a release build does not keep its answer: ";
    let (_, text) = logged(dev.clone(), "/", &[]).await;
    assert!(text.contains("INFO") && text.contains(&format!("corten: / {kept}")), "{text}");
    // Said once for the route: the same verdict again says nothing.
    assert!(logged(dev.clone(), "/", &[]).await.1.is_empty());
    // How long past its lifetime it may be given too: the longer of its stale windows.
    let (_, text) = logged(dev.clone(), "/stale", &[]).await;
    let stale = "keep its answer for 60 s and up to 120 s past that, as its stale windows say, while its store has room";
    assert!(text.contains("INFO") && text.contains(stale), "{text}");
    // Nor does a request a kept page would not answer (a cookie, a navigation): each asked of an
    // app of its own, whose route has said nothing yet, and says what it says next.
    for headers in [&[("cookie", "session=1")][..], &[("corten", "page")]] {
        let fresh = App::new(Routes::from(routes())).dev(true).router();
        let (_, text) = logged(fresh.clone(), "/", headers).await;
        assert!(text.is_empty(), "{headers:?}: {text}");
        let (_, text) = logged(fresh, "/", &[]).await;
        assert!(text.contains(&format!("corten: / {kept}")), "{headers:?}, then none: {text}");
    }
    // An app that keeps no answers says so, whatever the route, of a request a kept answer could
    // stand for: not of one signed in or a navigation, each asked of a route that has said
    // nothing yet.
    let off = || App::new(Routes::from(routes())).kept_answers(0).dev(true).router();
    for headers in [&[("cookie", "session=1")][..], &[("corten", "page")]] {
        let fresh = off();
        let (_, text) = logged(fresh.clone(), "/", headers).await;
        assert!(text.is_empty(), "kept_answers(0), {headers:?}: {text}");
        let (_, text) = logged(fresh, "/", &[]).await;
        assert!(
            text.contains(&format!("corten: / {not}the app keeps no answers, since its bound is 0")),
            "{headers:?}, then none: {text}"
        );
    }
    for (uri, reason) in [
        ("/both", "it sets a cookie"),
        ("/device", "its handler takes an input the kept answer's key does not cover"),
        ("/keyed", "it draws a form's new submit key (SubmitKey::field)"),
        ("/inline", "its HTML has this request's CSP nonce"),
        ("/now", "it has no lifetime a shared cache keeps it for"),
        ("/text", "its body is 4 bytes, and a whole body is kept from 1024"),
        ("/status", "its answer is neither a page nor a whole body"),
    ] {
        let (status, text) = logged(dev.clone(), uri, &[]).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert!(text.contains("WARN") && text.contains(&format!("corten: {uri} {not}{reason}")), "{uri}: {text}");
        // The first reason alone. A page sent private for one also says so as it leaves (`settle`).
        assert_eq!(text.matches("is Public").count(), 1, "{uri}: {text}");
        let (_, text) = logged(dev.clone(), uri, &[]).await;
        assert!(!text.contains("is Public"), "{uri}: said once: {text}");
    }
    // An answer that is not `Public` says nothing.
    assert!(logged(dev.clone(), "/plain", &[]).await.1.is_empty());
    // What a middleware did before the handler, as the route reads it: a caller it read for the
    // request, a URL it changed. A request with a session's cookie is left to its handler anyway.
    struct Reads;

    impl crate::Middleware for Reads {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let (mut parts, body) = req.into_parts();
            if parts.headers.contains_key("viewer") {
                let _ = Caller::<Viewer>::find(&parts, &()).await;
            }
            if parts.headers.contains_key("x-rewrite") {
                parts.uri = "/?seen=1".parse().unwrap();
            }
            next.run(Request::from_parts(parts, body)).await
        }
    }
    let read = App::new(Routes::from(routes())).middleware(Reads).dev(true).router();
    let (_, text) = logged(read.clone(), "/", &[("viewer", "ada"), ("cookie", "session=1")]).await;
    assert!(!text.contains("is Public"), "{text}");
    let (_, text) = logged(read.clone(), "/", &[("viewer", "ada")]).await;
    assert!(text.contains(&format!("corten: / {not}something read a Caller for the request")), "{text}");
    let (_, text) = logged(read.clone(), "/", &[("x-rewrite", "1")]).await;
    assert!(text.contains(&format!("{not}a middleware changed its URL after the router matched it")), "{text}");
    let (_, text) = logged(read, "/", &[]).await;
    assert!(text.contains(&format!("corten: / {kept}")), "{text}");
    // Each verdict once for a route: a route that answers another way says the new one, and
    // nothing when it answers a way it has said before.
    let (_, text) = logged(dev.clone(), "/flip", &[]).await;
    assert!(text.contains(&format!("corten: /flip {kept}")), "{text}");
    let (_, text) = logged(dev.clone(), "/flip?cookie", &[]).await;
    assert!(text.contains(&format!("corten: /flip {not}it sets a cookie")), "{text}");
    for uri in ["/flip", "/flip?cookie"] {
        let (_, text) = logged(dev.clone(), uri, &[]).await;
        assert!(!text.contains("is Public"), "{uri}: {text}");
    }
    // Another app is another process's worth of routes, and says each again.
    let again = App::new(Routes::from(routes())).dev(true).router();
    assert!(logged(again, "/", &[]).await.1.contains(&format!("corten: / {kept}")));

    // Without dev, the same requests log nothing (and the page is kept).
    let release = App::new(Routes::from(routes())).dev(false).router();
    for uri in ["/both", "/device", "/keyed", "/inline", "/now", "/text", "/status", "/flip?cookie", "/"] {
        lines.0.lock().unwrap().clear();
        fetch(&release, "GET", uri, &[]).await;
        assert!(lines.0.lock().unwrap().is_empty(), "{uri}");
    }
    assert!(fetch(&release, "GET", "/", &[]).await.1.contains_key(header::AGE));
}

/// A body of a known size that fails when read.
#[cfg(feature = "log")]
struct Failing(u64);

#[cfg(feature = "log")]
impl http_body::Body for Failing {
    type Data = bytes::Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<bytes::Bytes>, Self::Error>>> {
        std::task::Poll::Ready(Some(Err(std::io::Error::other("the body broke"))))
    }

    fn size_hint(&self) -> http_body::SizeHint {
        http_body::SizeHint::with_exact(self.0)
    }
}

/// A `Public` page whose body, of a known size, fails when read is answered `500` by a release
/// build, which reads it to keep it, and kept by none. Under `corten dev` the log says the body
/// failed as it read it, and not that it is kept, nor what a release build answers, which reads it
/// before the answer leaves; the answer leaves as it does with no store (`kept_answers(0)`), its
/// body failing as it did.
#[cfg(feature = "log")]
#[tokio::test]
async fn corten_dev_says_a_body_that_cannot_be_read_is_not_kept() {
    use crate::route::get as typed;
    let routes = || {
        Table::new().route(
            "/",
            typed(|req: Req| async move {
                let page = req.test_page_for("Broken", html! { <p>"broken"</p> }).map(|mut page| {
                    *page.0.body_mut() = Body::new(Failing(64));
                    page
                });
                Public::new(Duration::from_secs(60), page)
            })
            .0,
        )
    };
    // Its status and headers, and whether its body could be read.
    let answer = |router: Router| async move {
        let res = router.oneshot(Request::get("/").body(Body::empty()).unwrap()).await.unwrap();
        let (mut parts, body) = res.into_parts();
        // Each app's shell has a hash of its own under `corten dev`.
        parts.headers.remove("corten-shell");
        (parts.status, parts.headers, body.collect().await.is_ok())
    };
    let lines = Lines(std::sync::Arc::default());
    let _logging = log_to(&lines);
    let dev = App::new(Routes::from(routes())).dev(true).router();
    let (status, headers, read) = answer(dev).await;
    let text = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    assert!(text.contains(&format!("corten: / {UNREAD}")), "{text}");
    assert!(!text.contains("would keep") && !text.contains("does not keep") && !text.contains("500"), "{text}");
    let unkept = App::new(Routes::from(routes())).kept_answers(0).dev(true).router();
    assert_eq!((status, headers, read), answer(unkept).await, "as with no store");
    let release = App::new(Routes::from(routes())).dev(false).router();
    for _ in 0..2 {
        let (status, headers, _) = answer(release.clone()).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(!headers.contains_key(header::AGE));
    }
}

/// A body of a known size whose frames come in turn: the last waits for `gate`, if it has one,
/// and the first draws a form's new submit key as it is read, if `draws`.
struct Frames {
    frames: std::collections::VecDeque<Result<http_body::Frame<bytes::Bytes>, std::io::Error>>,
    length: u64,
    gate: Option<tokio::sync::oneshot::Receiver<()>>,
    reading: Option<tokio::sync::oneshot::Sender<()>>,
    draws: bool,
}

impl Frames {
    /// `pieces` of data, then trailers (`Ok`) or a failure (`Err`), if any.
    fn new(pieces: &[&'static str], end: Option<Result<HeaderMap, ()>>) -> Self {
        let mut frames: std::collections::VecDeque<_> =
            pieces.iter().map(|piece| Ok(http_body::Frame::data(bytes::Bytes::from_static(piece.as_bytes())))).collect();
        match end {
            Some(Ok(trailers)) => frames.push_back(Ok(http_body::Frame::trailers(trailers))),
            Some(Err(())) => frames.push_back(Err(std::io::Error::other("the body broke"))),
            None => {}
        }
        let length = pieces.iter().map(|piece| piece.len() as u64).sum();
        Frames { frames, length, gate: None, reading: None, draws: false }
    }
}

impl http_body::Body for Frames {
    type Data = bytes::Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<bytes::Bytes>, Self::Error>>> {
        let this = self.get_mut();
        if std::mem::take(&mut this.draws) {
            crate::SubmitKey::field(KeyedWrite::FIELDS.submit).render(&mut String::new());
        }
        if this.frames.len() == 1 {
            if let Some(reading) = this.reading.take() {
                reading.send(()).unwrap();
            }
            if let Some(gate) = &mut this.gate {
                let _ = std::task::ready!(std::future::Future::poll(std::pin::Pin::new(gate), cx));
                this.gate = None;
            }
        }
        std::task::Poll::Ready(this.frames.pop_front())
    }

    fn size_hint(&self) -> http_body::SizeHint {
        http_body::SizeHint::with_exact(self.length)
    }
}

/// A write can finish while the router is reading a body it already admitted. If a fresh
/// answer is kept meanwhile, the original reader gets its own body without displacing it.
#[tokio::test]
async fn a_body_read_across_a_write_does_not_displace_the_fresh_answer() {
    body_read_across_a_write(false).await;
}

#[tokio::test]
async fn a_body_read_across_an_explicit_change_does_not_displace_the_fresh_answer() {
    body_read_across_a_write(true).await;
}

async fn body_read_across_a_write(explicit: bool) {
    use tokio::sync::oneshot;

    let (runs, writes) = (Runs::default(), Runs::default());
    let (reading, started) = oneshot::channel();
    let (release, gate) = oneshot::channel();
    let held = std::sync::Arc::new(std::sync::Mutex::new(Some((reading, gate))));
    let (counted, value) = (runs.clone(), writes.clone());
    let page = move |req: Req| {
        counted.ran();
        let saved = value.count() != 0;
        let held = held.lock().unwrap().take();
        async move {
            let page = req.test_page_for("Item", html! { <p>{if saved { "fresh" } else { "old" }}</p> });
            Public::new(
                Duration::from_secs(60),
                page.map(|mut page| {
                    if let Some((reading, gate)) = held {
                        let frames =
                            Frames { gate: Some(gate), reading: Some(reading), ..Frames::new(&["<p>", "old</p>"], None) };
                        *page.0.body_mut() = Body::new(frames);
                    }
                    page
                }),
            )
        }
    };
    let (router, write) = if explicit {
        let app = App::with_kept_invalidation(|kept| {
            let save = move |signal: crate::Signal| {
                writes.ran();
                kept.changed(&InvalidatedItems);
                async move { signal.counted_as() }
            };
            App::new(Routes::from(
                Table::new().route("/items", crate::route::get(page).0).route("/edit", crate::router::post(save)),
            ))
        });
        (app.router(), "/edit")
    } else {
        let save = move |signal: crate::Signal| {
            writes.ran();
            async move { signal.counted_as() }
        };
        (App::new(Routes::from(Table::new().route("/items", crate::route::get(page).0.post(save)))).router(), "/items")
    };
    let old = tokio::spawn({
        let router = router.clone();
        async move { fetch(&router, "GET", "/items", &[]).await }
    });
    tokio::time::timeout(Duration::from_secs(5), started).await.expect("the router reads the admitted body").unwrap();
    let (status, _, counted) = fetch(&router, "POST", write, &[("sec-fetch-site", "same-origin")]).await;
    assert_eq!((status, counted.as_ref()), (StatusCode::OK, &b"path"[..]));

    let (status, headers, fresh) = fetch(&router, "GET", "/items", &[]).await;
    assert_eq!((status, runs.count(), headers.contains_key(header::AGE)), (StatusCode::OK, 2, false));
    assert!(String::from_utf8_lossy(&fresh).contains("<p>fresh</p>"));
    let (_, headers, hit) = fetch(&router, "GET", "/items", &[]).await;
    assert_eq!((runs.count(), headers.contains_key(header::AGE), hit), (2, true, fresh.clone()));

    release.send(()).unwrap();
    let (status, headers, body) = old.await.unwrap();
    assert_eq!((status, headers.contains_key(header::AGE), body.as_ref()), (StatusCode::OK, false, &b"<p>old</p>"[..]));
    let (status, headers, body) = fetch(&router, "GET", "/items", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, fresh, "a stale fill is never served to a later reader");
    assert_eq!(
        (runs.count(), headers.contains_key(header::AGE)),
        (2, true),
        "the next GET should not run the handler and fill again"
    );
}

/// A body's data, its trailers and whether it failed, read frame by frame.
async fn frames_of(mut body: Body) -> (Vec<bytes::Bytes>, Option<HeaderMap>, bool) {
    let (mut data, mut trailers) = (Vec::new(), None);
    while let Some(frame) = body.frame().await {
        let Ok(frame) = frame else { return (data, trailers, true) };
        match frame.into_data() {
            Ok(piece) => data.push(piece),
            Err(frame) => trailers = frame.into_trailers().ok(),
        }
    }
    (data, trailers, false)
}

/// Under `corten dev` the body of a `Public` answer a release build would keep is not read to
/// tell: its frames, trailers and failure reach the app's middleware and the client as they do
/// with no store, as they come, and what a release build does with it is said as it ends. A key a
/// body draws as it is read is not one a release build's watch sees (it reads the body after its
/// handler), so neither is it said under `corten dev`.
#[cfg(feature = "log")]
#[tokio::test]
async fn corten_dev_says_what_it_would_keep_as_the_body_is_read() {
    use crate::route::get as typed;
    let piece: &'static str = Box::leak("p".repeat(600).into_boxed_str());
    // A page of `count` pieces of data, then `end`, drawing a key as it is read if `draws`.
    let body = move |count: usize, end: Option<Result<HeaderMap, ()>>, draws: bool| {
        move |req: Req| {
            let frames = Frames { draws, ..Frames::new(&vec![piece; count], end.clone()) };
            async move {
                let page = req.test_page_for("Frames", html! { <p>"frames"</p> }).map(|mut page| {
                    *page.0.body_mut() = Body::new(frames);
                    page
                });
                Public::new(Duration::from_secs(60), page)
            }
        }
    };
    let mut trailers = HeaderMap::new();
    trailers.insert("checksum", HeaderValue::from_static("abc"));
    let routes = move || {
        Table::new()
            .route("/fails", typed(body(3, Some(Err(())), false)).0)
            .route("/trailers", typed(body(2, Some(Ok(trailers.clone())), false)).0)
            .route("/draws", typed(body(2, None, true)).0)
    };
    let lines = Lines(std::sync::Arc::default());
    let _logging = log_to(&lines);
    let text = || String::from_utf8(std::mem::take(&mut *lines.0.lock().unwrap())).unwrap();
    // Its status and headers, said before its body is read, then its frames, and what was said
    // once they were read.
    let answer = |router: Router, uri: &'static str| async move {
        let res = router.oneshot(Request::get(uri).body(Body::empty()).unwrap()).await.unwrap();
        let before = text();
        let (mut parts, body) = res.into_parts();
        // Each app's shell has a hash of its own under `corten dev`.
        parts.headers.remove("corten-shell");
        let frames = frames_of(body).await;
        (parts.status, parts.headers, frames, before, text())
    };
    for (uri, said) in [("/fails", UNREAD), ("/trailers", KEPT_IF_READ), ("/draws", KEPT_IF_READ)] {
        let dev = App::new(Routes::from(routes())).dev(true).router();
        let (status, headers, frames, before, after) = answer(dev, uri).await;
        assert!(!before.contains("is Public"), "{uri}: nothing said before the body is read: {before}");
        assert!(after.contains(&format!("corten: {uri} {said}")), "{uri}: {after}");
        assert_eq!(after.matches("is Public").count(), 1, "{uri}: {after}");
        let unkept = App::new(Routes::from(routes())).kept_answers(0).dev(true).router();
        let (no_status, no_headers, no_frames, _, _) = answer(unkept, uri).await;
        assert_eq!((status, headers, &frames), (no_status, no_headers, &no_frames), "{uri}: as with no store");
        let pieces = if uri == "/fails" { 3 } else { 2 };
        assert_eq!(frames.0.len(), pieces, "{uri}: each frame as it came: {frames:?}");
        assert_eq!(frames.2, uri == "/fails", "{uri}: failing where it failed");
        assert_eq!(frames.1.is_some(), uri == "/trailers", "{uri}: its trailers kept: {frames:?}");
    }
    // A release build reads the body after its handler's watch: a key drawn as it is read is not
    // seen, and the answer is kept, as `corten dev` said.
    let release = App::new(Routes::from(routes())).dev(false).router();
    fetch(&release, "GET", "/draws", &[]).await;
    assert!(fetch(&release, "GET", "/draws", &[]).await.1.contains_key(header::AGE), "a release build keeps it");
    // A key the handler drew is seen by the same watch in both builds.
    let keyed = || {
        Table::new().route(
            "/keyed",
            typed(|req: Req| async move {
                let form = html! { <form method="post">{crate::SubmitKey::field(KeyedWrite::FIELDS.submit)}</form> };
                Public::new(Duration::from_secs(60), req.test_page_for("Keyed", form))
            })
            .0,
        )
    };
    // A refusal is said as the answer leaves the route, before its body is read.
    let (_, _, _, before, _) = answer(App::new(Routes::from(keyed())).dev(true).router(), "/keyed").await;
    assert!(
        before
            .contains("corten: /keyed is Public, but a release build does not keep its answer: it draws a form's new submit key"),
        "{before}"
    );
    let release = App::new(Routes::from(keyed())).dev(false).router();
    fetch(&release, "GET", "/keyed", &[]).await;
    assert!(!fetch(&release, "GET", "/keyed", &[]).await.1.contains_key(header::AGE), "nor does a release build keep it");
}

/// Under `corten dev` a slow body is not waited for: the answer and its first frame leave before
/// its last is made, and that a release build would keep it is said once the last is read.
#[cfg(feature = "log")]
#[tokio::test]
async fn corten_dev_does_not_hold_a_slow_body() {
    use crate::route::get as typed;
    let piece: &'static str = Box::leak("s".repeat(600).into_boxed_str());
    let (open, gate) = tokio::sync::oneshot::channel();
    let gate = std::sync::Arc::new(std::sync::Mutex::new(Some(gate)));
    let route = typed(move |req: Req| {
        let gate = gate.lock().unwrap().take();
        async move {
            let page = req.test_page_for("Slow", html! { <p>"slow"</p> }).map(|mut page| {
                *page.0.body_mut() = Body::new(Frames { gate, ..Frames::new(&[piece, piece], None) });
                page
            });
            Public::new(Duration::from_secs(60), page)
        }
    });
    let lines = Lines(std::sync::Arc::default());
    let _logging = log_to(&lines);
    let text = || String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    let dev = App::new(Routes::from(Table::new().route("/slow", route.0))).dev(true).router();
    let wait = Duration::from_secs(10);
    let request = Request::get("/slow").body(Body::empty()).unwrap();
    let res = tokio::time::timeout(wait, dev.oneshot(request)).await.expect("the answer leaves before its body ends").unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let mut body = res.into_body();
    let first = tokio::time::timeout(wait, body.frame()).await.expect("and its first frame");
    assert_eq!(first.unwrap().unwrap().into_data().unwrap().len(), 600);
    assert!(!text().contains("is Public"), "nothing said before the body ends: {}", text());
    open.send(()).unwrap();
    let (rest, _, failed) = frames_of(body).await;
    assert!(rest.len() == 1 && !failed, "{rest:?}");
    assert!(text().contains(&format!("corten: /slow {KEPT_IF_READ}")), "{}", text());
}

/// A route whose answer is held whole for one request and sent as it is read for another says
/// each once: a release build keeps the second only if it reads the body within the route's
/// deadline, so that caveat is not hidden by the first having been said, nor the first by the
/// second.
#[cfg(feature = "log")]
#[tokio::test]
async fn corten_dev_says_a_held_and_a_sent_body_each_once_for_a_route() {
    use crate::route::get as typed;
    let piece: &'static str = Box::leak("w".repeat(600).into_boxed_str());
    let routes = move || {
        let route = typed(move |req: Req, uri: http::Uri| async move {
            let sent = uri.query() == Some("sent");
            let page = req.test_page_for("Switch", html! { <p>"switch"</p> }).map(|mut page| {
                if sent {
                    *page.0.body_mut() = Body::new(Frames::new(&[piece, piece], None));
                }
                page
            });
            Public::new(Duration::from_secs(60), page)
        });
        Table::new().route("/switch", route.0)
    };
    let lines = Lines(std::sync::Arc::default());
    let _logging = log_to(&lines);
    let dev = App::new(Routes::from(routes())).dev(true).router();
    let held = "corten: /switch is Public, and a release build would keep its answer for 60 s while its store has room, given";
    let sent = format!("corten: /switch {KEPT_IF_READ}");
    // What one request logged, its body read to its end.
    let logged = |uri: &'static str| {
        let (dev, lines) = (dev.clone(), lines.clone());
        async move {
            lines.0.lock().unwrap().clear();
            fetch(&dev, "GET", uri, &[]).await;
            String::from_utf8(std::mem::take(&mut *lines.0.lock().unwrap())).unwrap()
        }
    };
    for (uri, said) in [("/switch", held), ("/switch?sent", sent.as_str())] {
        let text = logged(uri).await;
        assert!(text.contains(said) && text.matches("is Public").count() == 1, "{uri}: {text}");
    }
    // Each said once: neither again, in either order.
    for uri in ["/switch", "/switch?sent", "/switch?sent", "/switch"] {
        let text = logged(uri).await;
        assert!(!text.contains("is Public"), "{uri}: said once: {text}");
    }
    // The other order, in an app of its own: the held body is said after the sent one.
    let dev = App::new(Routes::from(routes())).dev(true).router();
    lines.0.lock().unwrap().clear();
    fetch(&dev, "GET", "/switch?sent", &[]).await;
    fetch(&dev, "GET", "/switch", &[]).await;
    let text = String::from_utf8(std::mem::take(&mut *lines.0.lock().unwrap())).unwrap();
    assert!(text.contains(&sent) && text.contains(held) && text.matches("is Public").count() == 2, "{text}");
}

/// What `corten dev` says of a body it read as it was sent and that read whole.
#[cfg(feature = "log")]
const KEPT_IF_READ: &str =
    "is Public, and a release build would keep its answer for 60 s while its store has room if it reads the body whole within the route's deadline and it still passes the write check under the store lock";

/// What `corten dev` says of a body that failed as it read it.
#[cfg(feature = "log")]
const UNREAD: &str = "is Public, and its body, of a known size, failed as corten dev read it, after the route answered: a release build reads it before the answer leaves, within the route's deadline, and keeps the answer only if the body reads whole there";

/// A body of a known size: `piece`, then `piece` again once `wait` ends, or, if `signal` is
/// given, `piece` while it has not ended and a failure once it has.
#[cfg(feature = "log")]
struct Late {
    piece: Option<bytes::Bytes>,
    rest: u8,
    wait: std::pin::Pin<Box<tokio::time::Sleep>>,
    signal: Option<crate::Signal>,
}

#[cfg(feature = "log")]
impl http_body::Body for Late {
    type Data = bytes::Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<bytes::Bytes>, Self::Error>>> {
        let this = self.get_mut();
        if this.signal.as_ref().is_some_and(crate::Signal::is_aborted) {
            return std::task::Poll::Ready(Some(Err(std::io::Error::other("the request's signal ended"))));
        }
        if this.rest == 0 {
            return std::task::Poll::Ready(None);
        }
        if this.rest == 1 {
            std::task::ready!(std::future::Future::poll(this.wait.as_mut(), cx));
        }
        this.rest -= 1;
        std::task::Poll::Ready(this.piece.clone().map(|piece| Ok(http_body::Frame::data(piece))))
    }

    fn size_hint(&self) -> http_body::SizeHint {
        let length = self.piece.as_ref().map_or(0, |piece| piece.len() as u64);
        http_body::SizeHint::with_exact(length * u64::from(self.rest))
    }
}

/// Under `corten dev` a body read as it is sent, after its route answered, is said as `corten dev`
/// saw it, not as a release build fares with it, which reads it before the answer leaves. A body
/// slower than the route's deadline is answered `503` by a release build and not kept, and
/// `corten dev`, which read it whole, says it is kept only if that build reads it within the
/// deadline. A body that fails once the request's signal has ended (it ends as an answer of a
/// known size leaves) reads whole in a release build, which keeps it, and `corten dev`, where it
/// failed, says so without saying what that build answers.
#[cfg(feature = "log")]
// The clock is paused, and moves only when every task waits on a timer: the deadline (50 ms)
// always ends before the slow body's wait (300 ms), however busy the machine.
#[tokio::test(start_paused = true)]
async fn corten_dev_says_of_a_body_it_reads_only_what_it_saw() {
    use crate::route::get as typed;
    let piece = bytes::Bytes::from("l".repeat(600));
    let routes = move || {
        let (slow, ended) = (piece.clone(), piece.clone());
        Table::new()
            .route(
                "/slow",
                typed(move |req: Req| {
                    let wait = Box::pin(tokio::time::sleep(Duration::from_millis(300)));
                    let body = Late { piece: Some(slow.clone()), rest: 2, wait, signal: None };
                    async move {
                        let page = req.test_page_for("Slow", html! { <p>"slow"</p> }).map(|mut page| {
                            *page.0.body_mut() = Body::new(body);
                            page
                        });
                        Public::new(Duration::from_secs(60), page)
                    }
                })
                .0,
            )
            .route(
                "/ended",
                typed(move |req: Req| {
                    let wait = Box::pin(tokio::time::sleep(Duration::ZERO));
                    let body = Late { piece: Some(ended.clone()), rest: 2, wait, signal: Some(req.signal().clone()) };
                    async move {
                        let page = req.test_page_for("Ended", html! { <p>"ended"</p> }).map(|mut page| {
                            *page.0.body_mut() = Body::new(body);
                            page
                        });
                        Public::new(Duration::from_secs(60), page)
                    }
                })
                .0,
            )
    };
    let deadline = Duration::from_millis(50);
    let lines = Lines(std::sync::Arc::default());
    let _logging = log_to(&lines);
    let text = || String::from_utf8(std::mem::take(&mut *lines.0.lock().unwrap())).unwrap();
    // Its status, whether its body read whole, and what was said once it was read.
    let answer = |router: Router, uri: &'static str| async move {
        let res = router.oneshot(Request::get(uri).body(Body::empty()).unwrap()).await.unwrap();
        let (status, (_, _, failed)) = (res.status(), frames_of(res.into_body()).await);
        (status, !failed, text())
    };
    let dev = App::new(Routes::from(routes())).deadline(deadline).dev(true).router();
    let (status, whole, said) = answer(dev.clone(), "/slow").await;
    assert!(status == StatusCode::OK && whole, "under corten dev the body is read after the deadline's wait");
    assert!(said.contains(&format!("corten: /slow {KEPT_IF_READ}")), "{said}");
    let (status, whole, said) = answer(dev, "/ended").await;
    assert!(status == StatusCode::OK && !whole, "under corten dev the signal ended before the body was read");
    assert!(said.contains(&format!("corten: /ended {UNREAD}")), "{said}");
    assert!(!said.contains("does not keep") && !said.contains("500"), "no status a release build answers: {said}");
    // A release build reads each before the answer leaves: the slow one past its deadline, the
    // other whole, while the signal stands.
    let release = App::new(Routes::from(routes())).deadline(deadline).dev(false).router();
    for _ in 0..2 {
        let (status, headers, _) = fetch(&release, "GET", "/slow", &[]).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert!(!headers.contains_key(header::AGE));
    }
    let (status, _, _) = fetch(&release, "GET", "/ended", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(fetch(&release, "GET", "/ended", &[]).await.1.contains_key(header::AGE), "a release build keeps it");
}

/// Under `corten dev` the answer the app's middleware sees after its handler is the one it saw
/// with no store: a `Public` page that read its messages after it was built is named as varying
/// on the language as it leaves the app, not before. A release build names it where it keeps the
/// page, before the middleware sees it, as before.
#[tokio::test]
async fn corten_dev_leaves_the_head_a_middleware_sees_as_it_was() {
    #[derive(Clone, Default)]
    struct Seen(std::sync::Arc<std::sync::Mutex<Option<HeaderMap>>>);

    impl crate::Middleware for Seen {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let res = next.run(req).await;
            *self.0.lock().unwrap() = Some(res.headers().clone());
            res
        }
    }
    let routes = || {
        let page = |req: Req| async move { Public::new(Duration::from_secs(60), late_words(&req)) };
        Table::new().route("/", crate::route::get(page).0)
    };
    // The head the middleware saw after the handler, and the one the app sent.
    let seen = |router: Router, seen: Seen| async move {
        let (status, sent, body) = fetch(&router, "GET", "/", &[("accept-language", "fr")]).await;
        assert!(status == StatusCode::OK && String::from_utf8_lossy(&body).contains("Annonces"), "{sent:?}");
        names_once(&sent, &["accept-language"], "as sent");
        let mut at = seen.0.lock().unwrap().take().expect("the middleware ran");
        // Each app's shell has a hash of its own under `corten dev`.
        at.remove("corten-shell");
        (vary_names(&at).contains(&"accept-language".to_string()), at)
    };
    let app = |seen: &Seen| App::new(Routes::from(routes())).middleware(seen.clone());
    let (dev, none) = (Seen::default(), Seen::default());
    let (named, head) = seen(app(&dev).dev(true).router(), dev).await;
    assert!(!named, "under corten dev the middleware sees no language named yet: {head:?}");
    assert_eq!((named, head), seen(app(&none).kept_answers(0).dev(true).router(), none).await, "as with no store");
    let release = Seen::default();
    assert!(seen(app(&release).dev(false).router(), release).await.0, "a release build names it where it keeps the page");
}

/// A kept page is given until its lifetime ends, which `.shared(..)` sets for a shared cache and
/// so for the app; then the handler runs again.
#[tokio::test]
async fn a_kept_page_lasts_its_lifetime() {
    let runs = Runs::default();
    let counted = runs.clone();
    let brief = move |req: Req| {
        counted.ran();
        async move {
            let page = req.test_page_for("Brief", html! { <p>"brief"</p> });
            Public::new(Duration::from_secs(600), page).shared(Duration::from_secs(1))
        }
    };
    let long = |req: Req| async move { Public::new(Duration::from_secs(60), req.test_page_for("Long", html! { <p>"long"</p> })) };
    let slow = |req: Req| async move {
        tokio::time::sleep(Duration::from_millis(1100)).await;
        Public::new(Duration::from_secs(60), req.test_page_for("Slow", html! { <p>"slow"</p> }))
    };
    let routes = Table::new()
        .route("/", crate::route::get(brief).0)
        .route("/long", crate::route::get(long).0)
        .route("/slow", crate::route::get(slow).0);
    let router = App::new(Routes::from(routes)).router();
    let making = tokio::spawn({
        let router = router.clone();
        async move { fetch(&router, "GET", "/slow", &[]).await }
    });
    let (_, headers, _) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=600, s-maxage=1");
    fetch(&router, "GET", "/long", &[]).await;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let (_, headers, _) = fetch(&router, "GET", "/", &[]).await;
    assert!(runs.count() == 2 && !headers.contains_key(header::AGE), "past the shared lifetime: {headers:?}");
    // One still within its lifetime says how long ago its handler was asked.
    let (_, headers, _) = fetch(&router, "GET", "/long", &[]).await;
    let age: u64 = headers[header::AGE].to_str().unwrap().parse().unwrap();
    assert!((1..60).contains(&age), "{age}");
    // And the time its handler took is part of its age: the page is as old as what was read.
    assert!(!making.await.unwrap().1.contains_key(header::AGE));
    let (_, headers, _) = fetch(&router, "GET", "/slow", &[]).await;
    let age: u64 = headers[header::AGE].to_str().unwrap().parse().unwrap();
    assert!((1..60).contains(&age), "counted from before its handler ran: {age}");
}

/// What one run of a kept page's handler does, for the tests of a page past its lifetime: answers,
/// fails (an `Error`, 500), fails with a status of its own, panics, waits past the app's deadline,
/// redirects, draws the request's nonce or a submit key or reads who asks (pages that may not be
/// kept), fails having read who asks, or answers with a status of its own after its one poll moved
/// the paused clock a second on or began shutdown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Does {
    #[default]
    Answers,
    Fails,
    Status(StatusCode),
    Panics,
    Waits,
    Redirects,
    DrawsNonce,
    DrawsKey,
    ReadsWho,
    ReadsWhoAndFails,
    LateStatus(StatusCode),
    ShutdownStatus(StatusCode),
}

/// A gate a run of a handler or the reading of a body waits at until it has a permit.
type Gate = std::sync::Arc<tokio::sync::Semaphore>;

/// What a run does, and the gate it waits at first, if any.
type Turn = (Does, Option<Gate>);

/// A page's handler for the tests of a page past its lifetime, run by run: each run counts itself
/// and takes the next step set for it (what it does, and a gate it waits at first), or answers
/// when none is set. A run with a gate adds a permit to `started` as it starts, so a test knows
/// the run is under way before it releases it, with no sleep. The page's text names the run that
/// made it, and each run's signal is kept in `signals`, in order.
#[derive(Clone)]
struct Steps {
    runs: Runs,
    next: std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<Turn>>>,
    started: Gate,
    signals: std::sync::Arc<std::sync::Mutex<Vec<crate::Signal>>>,
}

impl Steps {
    fn new() -> Self {
        Steps {
            runs: Runs::default(),
            next: Default::default(),
            started: Gate::new(tokio::sync::Semaphore::new(0)),
            signals: Default::default(),
        }
    }

    /// The next run to start does `does`.
    fn then(&self, does: Does) {
        self.next.lock().unwrap().push_back((does, None));
    }

    /// The next run to start waits at the gate this gives, then does `does`.
    fn held(&self, does: Does) -> Gate {
        let gate = Gate::new(tokio::sync::Semaphore::new(0));
        self.next.lock().unwrap().push_back((does, Some(gate.clone())));
        gate
    }

    /// Until a run with a gate has started.
    async fn started(&self) {
        self.started.acquire().await.unwrap().forget();
    }

    /// The signal the last run was given.
    fn last_signal(&self) -> crate::Signal {
        self.signals.lock().unwrap().last().cloned().expect("a run")
    }

    /// `/` (at any query), `/written`, which takes a `POST`, and `/both`, which answers a `POST` with
    /// the page too: a `Public` page for a second with the windows `windows` adds.
    fn routes(&self, windows: fn(Public<HtmlResult>) -> Public<HtmlResult>) -> Table {
        let steps = self.clone();
        let page = move |req: Req| {
            steps.runs.ran();
            let run = steps.runs.count();
            steps.signals.lock().unwrap().push(req.signal().clone());
            let (does, gate) = steps.next.lock().unwrap().pop_front().unwrap_or_default();
            if gate.is_some() {
                steps.started.add_permits(1);
            }
            async move {
                if let Some(gate) = gate {
                    gate.acquire().await.unwrap().forget();
                }
                let page = match does {
                    Does::Answers => {
                        req.test_page_for("Stale", html! { <p>{format!("made by run {run} ")}{"stale ".repeat(400)}</p> })
                    }
                    Does::Fails => Err(Error::new("the page's store is down")),
                    Does::Status(status) => Err(Error::status(status)),
                    Does::Panics => panic!("the page's store is down"),
                    Does::Waits => std::future::pending().await,
                    Does::Redirects => req.redirect(&Root),
                    Does::DrawsNonce => {
                        let nonce = req.nonce().len();
                        req.test_page_for("Stale", html! { <p>{format!("a nonce of {nonce}")}</p> })
                    }
                    Does::DrawsKey => {
                        req.signal().mark_key_drawn();
                        req.test_page_for("Stale", html! { <p>"a key"</p> })
                    }
                    Does::ReadsWho => {
                        req.signal().mark_personal();
                        req.test_page_for("Stale", html! { <p>"who asks"</p> })
                    }
                    Does::ReadsWhoAndFails => {
                        req.signal().mark_personal();
                        Err(Error::status(StatusCode::BAD_GATEWAY))
                    }
                    Does::LateStatus(status) => {
                        advance_in_place(Duration::from_secs(1));
                        Err(Error::status(status))
                    }
                    Does::ShutdownStatus(status) => {
                        req.signal().shared().expect("an app's signal").finishing.signal().abort(crate::Abort::Shutdown);
                        Err(Error::status(status))
                    }
                };
                windows(Public::new(Duration::from_secs(1), page))
            }
        };
        Table::new()
            .route("/", crate::route::get(page.clone()).0)
            .route("/both", crate::route::get(page.clone()).post(page.clone()).0)
            .route("/written", crate::route::get(page).0.post(|| async { StatusCode::NO_CONTENT }))
    }
}

/// The age a kept answer was given with, if it was one.
fn age_of(headers: &HeaderMap) -> Option<u64> {
    headers.get(header::AGE).map(|age| age.to_str().unwrap().parse().unwrap())
}

/// The run of its handler that made a page, as its text names it.
fn made_by(body: &[u8]) -> usize {
    let text = String::from_utf8_lossy(body);
    let from = text.find("made by run ").unwrap_or_else(|| panic!("a page a run made: {text}")) + "made by run ".len();
    text[from..].split(' ').next().unwrap().parse().unwrap()
}

/// Waits until no work shutdown waits for is running (a page past its lifetime being made again
/// among it), and says how many are: one left waiting on something is still counted, and the
/// paused clock then runs on to the end of this wait.
async fn settled(finishing: &crate::task::Finishing) -> usize {
    let hour = Duration::from_secs(3600);
    finishing.wait(tokio::time::Instant::now() + hour, hour).await;
    finishing.running()
}

/// Moves the paused clock on without yielding, so a task woken meanwhile has not run again.
fn advance_in_place(by: Duration) {
    let mut advance = std::pin::pin!(tokio::time::advance(by));
    let _ = std::future::Future::poll(advance.as_mut(), &mut std::task::Context::from_waker(std::task::Waker::noop()));
}

/// Past its lifetime, a page whose answer says `stale-if-error` is held for that long: a request
/// for it runs the handler, and when the handler answers 500, 502, 503 or 504, panics or passes its
/// deadline, the held page is sent in its place, with its age. Any other answer is the handler's
/// and ends the page: a `501` (which RFC 5861 does not name), a `404`, a redirect, a page that may
/// not be kept. Nothing is held after a write to its path or past the window, and a success there
/// is kept as a miss's would be. The clock is paused, so the page's age is what the test moves it
/// by.
#[tokio::test(start_paused = true)]
async fn a_kept_page_stands_in_for_a_failure_within_stale_if_error() {
    let steps = Steps::new();
    let routes = steps.routes(|page| page.stale_if_error(Duration::from_secs(2)));
    let router = App::new(Routes::from(routes)).deadline(Duration::from_millis(300)).router();
    let ends = [
        Does::Status(StatusCode::NOT_IMPLEMENTED),
        Does::Status(StatusCode::NOT_FOUND),
        Does::Redirects,
        Does::DrawsNonce,
        Does::DrawsKey,
        Does::ReadsWho,
    ];
    let urls = ["/", "/written", "/?late"].map(String::from).into_iter().chain((0..ends.len()).map(|n| format!("/?ends={n}")));
    let mut made = std::collections::HashMap::new();
    for at in urls {
        let (status, headers, body) = fetch(&router, "GET", &at, &[]).await;
        assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=1, stale-if-error=2");
        assert!(status == StatusCode::OK && age_of(&headers).is_none(), "{at}: {headers:?}");
        made.insert(at, body);
    }
    tokio::time::advance(Duration::from_secs(1)).await;

    // Past its lifetime and within the window: each failure the window covers gets the kept page.
    let failures = [
        Does::Fails,
        Does::Status(StatusCode::BAD_GATEWAY),
        Does::Status(StatusCode::SERVICE_UNAVAILABLE),
        Does::Status(StatusCode::GATEWAY_TIMEOUT),
        Does::Panics,
        Does::Waits,
    ];
    for failure in failures {
        let ran = steps.runs.count();
        steps.then(failure);
        let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!(steps.runs.count(), ran + 1, "{failure:?}: the handler ran");
        assert_eq!((status, age_of(&headers)), (StatusCode::OK, Some(1)), "{failure:?}: {headers:?}");
        assert_eq!(body, made["/"], "{failure:?}: the page held");
    }

    // Any other answer is the handler's, and the page is not held after it.
    for (n, end) in ends.into_iter().enumerate() {
        let at = format!("/?ends={n}");
        steps.then(end);
        let (status, headers, body) = fetch(&router, "GET", &at, &[]).await;
        assert!(age_of(&headers).is_none() && body != made[&at], "{end:?}: the handler's {status}: {headers:?}");
        steps.then(Does::Fails);
        let (status, headers, _) = fetch(&router, "GET", &at, &[]).await;
        assert_eq!((status, age_of(&headers)), (StatusCode::INTERNAL_SERVER_ERROR, None), "{end:?}: no longer held");
    }

    // A write to its path: the page it held may show what was there before.
    let (status, _, _) = fetch(&router, "POST", "/written", &[("sec-fetch-site", "same-origin")]).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    steps.then(Does::Fails);
    assert_eq!(fetch(&router, "GET", "/written", &[]).await.0, StatusCode::INTERNAL_SERVER_ERROR, "after a write");

    // Past the window, a failure is the handler's, and an answer is kept as a miss's would be.
    tokio::time::advance(Duration::from_secs(2)).await;
    steps.then(Does::Fails);
    let (status, headers, _) = fetch(&router, "GET", "/?late", &[]).await;
    assert_eq!((status, age_of(&headers)), (StatusCode::INTERNAL_SERVER_ERROR, None), "past the window");
    let (_, headers, body) = fetch(&router, "GET", "/?late", &[]).await;
    assert!(age_of(&headers).is_none() && body != made["/?late"], "{headers:?}");
    assert_eq!(age_of(&fetch(&router, "GET", "/?late", &[]).await.1), Some(0), "and kept");
}

/// The kept page given for a handler that panicked or passed its deadline is for that request alone,
/// whatever a middleware then makes of its caching headers; one given for a failure the handler
/// answered with keeps what the middleware wrote, as the handler's answer would.
#[tokio::test(start_paused = true)]
async fn a_kept_page_given_for_a_panic_is_never_shared_whatever_a_middleware_writes() {
    struct Shares;
    impl crate::Middleware for Shares {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=600"));
            res.headers_mut().insert("cdn-cache-control", HeaderValue::from_static("max-age=600"));
            res
        }
    }
    let steps = Steps::new();
    let routes = steps.routes(|page| page.stale_if_error(Duration::from_secs(60)));
    let router = App::new(Routes::from(routes)).deadline(Duration::from_millis(300)).middleware(Shares).router();
    let (_, _, made) = fetch(&router, "GET", "/", &[]).await;
    tokio::time::advance(Duration::from_secs(1)).await;
    let (own, cdn) = ("public, max-age=600", Some("max-age=600"));
    for (failure, says, cdn) in
        [(Does::Fails, own, cdn), (Does::Panics, "private, no-store", None), (Does::Waits, "private, no-store", None)]
    {
        steps.then(failure);
        let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
        assert!(status == StatusCode::OK && age_of(&headers).is_some() && body == made, "{failure:?}: {headers:?}");
        let said =
            (headers[header::CACHE_CONTROL].to_str().unwrap(), headers.get("cdn-cache-control").map(|v| v.to_str().unwrap()));
        assert_eq!(said, (says, cdn), "{failure:?}");
    }
}

/// A failure that drew a key for its request, as its answer's own mark says, or that read who asks
/// is that request's: the kept page does not take its place, and stays for the next plain failure.
#[tokio::test(start_paused = true)]
async fn a_marked_failure_is_not_replaced_by_a_kept_page_within_stale_if_error() {
    let runs = Runs::default();
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        let run = counted.count();
        async move {
            let mut page = req.test_page_for("Stale", html! { <p>{"kept ".repeat(400)}</p> });
            if run != 1 {
                let page = page.as_mut().unwrap();
                *page.status_mut() = StatusCode::BAD_GATEWAY;
                if run == 2 {
                    // An explicit response mark, without a draw on this request's signal.
                    crate::cache::unrepeatable(page);
                }
            }
            Public::new(Duration::from_secs(1), page).stale_if_error(Duration::from_secs(2))
        }
    };
    let router = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).router();
    let (status, _, original) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(0), "stored before expiry");
    tokio::time::advance(Duration::from_secs(1)).await;

    let (status, headers, _) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((status, age_of(&headers)), (StatusCode::BAD_GATEWAY, None), "the marked failure is its own answer");
    let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((status, age_of(&headers)), (StatusCode::OK, Some(1)), "a plain failure can still use the copy");
    assert_eq!(body, original);

    let steps = Steps::new();
    let router = App::new(Routes::from(steps.routes(|page| page.stale_if_error(Duration::from_secs(2))))).router();
    fetch(&router, "GET", "/", &[]).await;
    tokio::time::advance(Duration::from_secs(1)).await;
    for (does, given) in [
        (Does::ReadsWhoAndFails, (StatusCode::BAD_GATEWAY, None)),
        (Does::Status(StatusCode::BAD_GATEWAY), (StatusCode::OK, Some(1))),
    ] {
        steps.then(does);
        let (status, headers, _) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!((status, age_of(&headers)), given, "{does:?}");
    }
}

/// On a route whose kept page is past its lifetime and within `stale-if-error`, a failure that names
/// `private` or `no-store`, or was one visitor's in another Corten app it relays, gives that visitor
/// the kept page, which is everyone's, or the error page for the failure, which is theirs alone:
/// `private`, with no caching header a CDN reads first, though the error page and a middleware both
/// write one. The kept page stands in for the statuses `stale-if-error` covers, as for any failure
/// of the app's; the visitor's own is what a `404`, a navigation, or a failure that read who asks or
/// drew a submit key gets (the app relayed inline does either in this request's run). Never the
/// failure's text, nor a page made for it that a shared cache may keep.
#[tokio::test(start_paused = true)]
async fn a_private_failure_past_a_kept_page_s_lifetime_gives_that_page_or_a_private_one() {
    #[derive(Clone, Copy)]
    enum Fails {
        Saying(&'static str),
        /// As the route of [`failing_url`]'s it names.
        Relaying(&'static str),
    }
    use Fails::{Relaying, Saying};
    const KEPT: Option<&str> = None;
    let covered = StatusCode::BAD_GATEWAY;
    let other = failing_app();
    let mut wrong = Vec::new();
    // What the request gets: the kept page, or its own error page and the `Cache-Control` it has.
    for (case, fails, status, nav, gets) in [
        ("private", Saying("private"), covered, false, KEPT),
        ("private beside public", Saying("public, max-age=60, private"), covered, false, KEPT),
        ("no-store", Saying("no-store"), covered, false, KEPT),
        ("one visitor's by a caller", Relaying("/caller?text"), covered, false, Some("private, no-cache")),
        ("one visitor's by a cookie", Relaying("/cookie?text"), covered, false, KEPT),
        ("one visitor's by a key", Relaying("/key?text"), covered, false, Some("private, no-cache")),
        ("private, 404", Saying("private"), StatusCode::NOT_FOUND, false, Some("private, no-cache")),
        ("no-store, 404", Saying("no-store"), StatusCode::NOT_FOUND, false, Some("private, no-store")),
        ("one visitor's, 404", Relaying("/caller?text"), StatusCode::NOT_FOUND, false, Some("private, no-cache")),
        ("private, navigation", Saying("private"), covered, true, Some("private, no-cache")),
        ("one visitor's, navigation", Relaying("/caller?text"), covered, true, Some("private, no-cache")),
    ] {
        let runs = Runs::default();
        let (counted, other) = (runs.clone(), other.clone());
        let page = move |req: Req| {
            counted.ran();
            let (run, other) = (counted.count(), other.clone());
            async move {
                let mut page = req.test_page_for("Stale", html! { <p>{"kept ".repeat(400)}</p> });
                if run != 1 {
                    let mut failure = match fails {
                        Saying(line) => (StatusCode::NOT_FOUND, [(header::CACHE_CONTROL, line)], "for ann").into_response(),
                        Relaying(from) => {
                            let asked = Request::get("/").header("x-fails", from).body(Body::empty()).unwrap();
                            failure_of(&other, &asked).await
                        }
                    };
                    *failure.status_mut() = status;
                    **page.as_mut().unwrap() = failure;
                }
                Public::new(Duration::from_secs(1), page).stale_if_error(Duration::from_secs(2))
            }
        };
        let router = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0)))
            .policy(crate::security::Policy::new().without_default_cache_control())
            .error_page(error_page_with, (Some("public, max-age=60"), Some("max-age=7")))
            .middleware(CdnWrites)
            .router();
        let (made, _, original) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!(made, StatusCode::OK, "{case}");
        assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(0), "{case}: kept");
        tokio::time::advance(Duration::from_secs(1)).await;

        let asked: &[(&'static str, &str)] = if nav { &[("corten", "nav")] } else { &[("accept", "text/html")] };
        let (got, headers, body) = fetch(&router, "GET", "/", asked).await;
        assert_eq!(runs.count(), 2, "{case}: the handler ran");
        let text = String::from_utf8_lossy(&body);
        assert!(!text.contains("for ann"), "{case}: {text}");
        match gets {
            None => {
                let public = headers[header::CACHE_CONTROL] == "public, max-age=1, stale-if-error=2";
                if (got, age_of(&headers)) != (StatusCode::OK, Some(1)) || body != original || !public {
                    wrong.push(format!("{case}: not the kept page: {got} {headers:?}"));
                }
            }
            Some(sent) => {
                if (got, age_of(&headers)) != (status, None) || !text.contains("sorry") {
                    wrong.push(format!("{case}: not its own error page: {got} {headers:?}"));
                }
                wrong.extend(kept_from_cdns(&headers, sent).into_iter().map(|what| format!("{case}: {what}")));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A request whose handler fails within `stale-if-error` is not given the kept page once another
/// request ended it while the first one's handler ran: one whose handler answered `404`, or made a
/// page that may not be kept (it drew the request's nonce), or a write to the page's path. The first
/// gets its own failure, also while an earlier answer from the page, not sent yet, has it in memory.
#[tokio::test(start_paused = true)]
async fn a_kept_page_another_request_ended_is_not_given_for_a_failure() {
    let steps = Steps::new();
    let router = App::new(Routes::from(steps.routes(|page| page.stale_if_error(Duration::from_secs(2))))).router();
    let ends = [("/", Some(Does::Status(StatusCode::NOT_FOUND))), ("/?n", Some(Does::DrawsNonce)), ("/written", None)];
    let mut unsent = Vec::new();
    for (at, _) in ends {
        fetch(&router, "GET", at, &[]).await;
        let res = router.clone().oneshot(Request::get(at).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(age_of(res.headers()), Some(0), "{at}");
        unsent.push(res);
    }
    tokio::time::advance(Duration::from_secs(1)).await;
    for (at, end) in ends {
        let gate = steps.held(Does::Fails);
        let failing = tokio::spawn({
            let router = router.clone();
            async move { fetch(&router, "GET", at, &[]).await }
        });
        steps.started().await;
        if let Some(end) = end {
            steps.then(end);
            let (_, headers, _) = fetch(&router, "GET", at, &[]).await;
            assert!(age_of(&headers).is_none(), "{end:?}: the handler's answer: {headers:?}");
        } else {
            let (status, _, _) = fetch(&router, "POST", at, &[("sec-fetch-site", "same-origin")]).await;
            assert_eq!(status, StatusCode::NO_CONTENT);
        }
        gate.add_permits(1);
        let (status, headers, _) = failing.await.unwrap();
        assert_eq!((status, age_of(&headers)), (StatusCode::INTERNAL_SERVER_ERROR, None), "{end:?}: {headers:?}");
    }
}

/// A handler that fails after the `stale-if-error` window ended while it ran is the request's
/// answer: the page held for it is given only within the window.
#[tokio::test(start_paused = true)]
async fn a_failure_that_ends_past_stale_if_error_is_the_handler_s() {
    let steps = Steps::new();
    let router = App::new(Routes::from(steps.routes(|page| page.stale_if_error(Duration::from_secs(2))))).router();
    fetch(&router, "GET", "/", &[]).await;
    tokio::time::advance(Duration::from_secs(1)).await;
    let gate = steps.held(Does::Fails);
    let failing = tokio::spawn({
        let router = router.clone();
        async move { fetch(&router, "GET", "/", &[]).await }
    });
    steps.started().await;
    tokio::time::advance(Duration::from_secs(2)).await;
    gate.add_permits(1);
    let (status, headers, _) = failing.await.unwrap();
    assert_eq!((status, age_of(&headers)), (StatusCode::INTERNAL_SERVER_ERROR, None), "{headers:?}");
}

/// With `s-maxage` neither window is the app's, since RFC 9111 forbids a shared cache to give the
/// answer stale then: past its shared lifetime a request waits for its handler, whose failure is
/// its own.
#[tokio::test(start_paused = true)]
async fn s_maxage_leaves_a_kept_page_no_stale_window() {
    let steps = Steps::new();
    let both = |page: Public<HtmlResult>| {
        page.shared(Duration::from_secs(1)).stale_while_revalidate(Duration::from_secs(2)).stale_if_error(Duration::from_secs(2))
    };
    let router = App::new(Routes::from(steps.routes(both))).router();
    let (_, headers, _) = fetch(&router, "GET", "/", &[]).await;
    let cache = headers[header::CACHE_CONTROL].to_str().unwrap();
    assert!(["s-maxage=1", "stale-while-revalidate=2", "stale-if-error=2"].iter().all(|said| cache.contains(said)), "{cache}");
    assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(0), "kept for its lifetime");
    tokio::time::advance(Duration::from_secs(1)).await;
    let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert!(status == StatusCode::OK && age_of(&headers).is_none(), "made by its handler: {headers:?}");
    assert_eq!(made_by(&body), 2);
    tokio::time::advance(Duration::from_secs(1)).await;
    steps.then(Does::Fails);
    let (status, headers, _) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((status, age_of(&headers)), (StatusCode::INTERNAL_SERVER_ERROR, None), "its failure is its own");
}

/// Past its lifetime, a page whose answer says `stale-while-revalidate` is given at once for that
/// long, and the request that finds it has its handler make it again apart from its answer, one
/// such request at a time: the page made then takes the old one's place. A write while it is made
/// again keeps it from being kept, a failure leaves the old page given and a request a second later
/// has it made again, and past the window a request waits for its handler. Gates and the count of
/// work shutdown waits for order each step, with the clock paused.
#[tokio::test(start_paused = true)]
async fn a_kept_page_is_given_at_once_within_stale_while_revalidate_and_made_again_once() {
    let steps = Steps::new();
    let app = App::new(Routes::from(steps.routes(|page| page.stale_while_revalidate(Duration::from_secs(2)))));
    let finishing = app.finishing();
    let router = app.router();
    let mut made = std::collections::HashMap::new();
    for at in ["/", "/written", "/?late"] {
        let (_, headers, body) = fetch(&router, "GET", at, &[]).await;
        assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=1, stale-while-revalidate=2");
        made.insert(at, body);
    }
    tokio::time::advance(Duration::from_secs(1)).await;

    // Given at once while its handler waits at the gate; asked for again meanwhile, it is not
    // made a second time.
    let gate = steps.held(Does::Answers);
    for asked in 0..4 {
        let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!((status, age_of(&headers)), (StatusCode::OK, Some(1)), "{asked}: {headers:?}");
        assert_eq!(body, made["/"]);
        if asked == 0 {
            steps.started().await;
        }
    }
    assert_eq!((steps.runs.count(), finishing.running()), (4, 1), "made again once, on one task");
    gate.add_permits(1);
    assert_eq!(settled(&finishing).await, 0);
    // The page it made takes the old one's place.
    let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body), steps.runs.count()), (Some(0), 4, 4), "{headers:?}");

    // A write while it is made again: what it made is not kept.
    let gate = steps.held(Does::Answers);
    assert_eq!(age_of(&fetch(&router, "GET", "/written", &[]).await.1), Some(1));
    steps.started().await;
    let (status, _, _) = fetch(&router, "POST", "/written", &[("sec-fetch-site", "same-origin")]).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    gate.add_permits(1);
    assert_eq!(settled(&finishing).await, 0);
    let (_, headers, body) = fetch(&router, "GET", "/written", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (None, 6), "made by its handler: {headers:?}");
    assert_eq!(age_of(&fetch(&router, "GET", "/written", &[]).await.1), Some(0), "and that one kept");

    // Made again and failing: the old page is still given, and a request a second later has it made
    // again.
    for (age, ran) in [(1, 7), (2, 8)] {
        steps.then(Does::Fails);
        for _ in 0..2 {
            let (status, headers, body) = fetch(&router, "GET", "/?late", &[]).await;
            assert_eq!((status, age_of(&headers)), (StatusCode::OK, Some(age)), "{headers:?}");
            assert_eq!(body, made["/?late"]);
            assert_eq!(settled(&finishing).await, 0);
            assert_eq!(steps.runs.count(), ran);
        }
        a_second_on().await;
    }

    // Past the window a request waits for its handler.
    let (status, headers, body) = fetch(&router, "GET", "/?late", &[]).await;
    assert_eq!((status, age_of(&headers), made_by(&body), steps.runs.count()), (StatusCode::OK, None, 9, 9), "{headers:?}");
}

/// Moves the paused clock a second on, and lets what waited for that run: the pause after a page
/// could not be made again.
async fn a_second_on() {
    tokio::time::advance(Duration::from_secs(1)).await;
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
}

/// A page that could not be made again is not tried again for a second, however many requests are
/// given it meanwhile, so a handler that keeps failing is not run by each of them. The run itself is
/// over: its signal aborted, and nothing left that shutdown waits for. The second holds up neither a
/// write, nor a request the window ended for, nor shutdown, which ends it.
#[tokio::test(start_paused = true)]
async fn a_page_that_could_not_be_made_again_is_not_tried_again_for_a_second() {
    let steps = Steps::new();
    let app = App::new(Routes::from(steps.routes(|page| page.stale_while_revalidate(Duration::from_secs(4)))));
    let finishing = app.finishing();
    let router = app.router();
    for at in ["/", "/written", "/?window", "/?shutdown"] {
        fetch(&router, "GET", at, &[]).await;
    }
    tokio::time::advance(Duration::from_secs(1)).await;
    let fails = |at: &'static str, age: u64, ran: usize| {
        let (steps, router, finishing) = (&steps, &router, &finishing);
        async move {
            steps.then(Does::Fails);
            assert_eq!(age_of(&fetch(router, "GET", at, &[]).await.1), Some(age), "{at}");
            assert_eq!((settled(finishing).await, steps.runs.count()), (0, ran), "{at}: made again, and failed");
            assert_eq!(steps.last_signal().reason(), Some(crate::Abort::Responded), "{at}: what it started stops");
        }
    };

    fails("/", 1, 5).await;
    for _ in 0..3 {
        tokio::time::advance(Duration::from_millis(300)).await;
        assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(1));
        assert_eq!((settled(&finishing).await, steps.runs.count()), (0, 5), "not within a second of the failure");
    }
    a_second_on().await;
    assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(2));
    assert_eq!((settled(&finishing).await, steps.runs.count()), (0, 6), "but after it");
    let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (Some(0), 6), "{headers:?}");

    // A write within the second: the next request has its handler's answer, and that is kept.
    fails("/written", 2, 7).await;
    let (status, _, _) = fetch(&router, "POST", "/written", &[("sec-fetch-site", "same-origin")]).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    for age in [None, Some(0)] {
        let (_, headers, body) = fetch(&router, "GET", "/written", &[]).await;
        assert_eq!((age_of(&headers), made_by(&body)), (age, 8), "{headers:?}");
    }

    // The window ends within the second: a request waits for its handler, as past any window.
    tokio::time::advance(Duration::from_millis(1600)).await;
    fails("/?window", 4, 9).await;
    tokio::time::advance(Duration::from_millis(600)).await;
    let (_, headers, body) = fetch(&router, "GET", "/?window", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (None, 10), "{headers:?}");

    // Shutdown within the second: the task that waits it out ends at once.
    a_second_on().await;
    fetch(&router, "GET", "/?shutdown", &[]).await;
    a_second_on().await;
    fails("/?shutdown", 1, 12).await;
    let tasks = tokio::runtime::Handle::current().metrics();
    assert_eq!(tasks.num_alive_tasks(), 1, "the second runs");
    let began = tokio::time::Instant::now();
    finishing.signal().abort(crate::Abort::Shutdown);
    tokio::task::yield_now().await;
    assert_eq!((tasks.num_alive_tasks(), began.elapsed()), (0, Duration::ZERO), "and ends at shutdown");
}

/// A page that takes as long to make as its lifetime, or longer, is kept for the window past it: it
/// is given with the age it had when it was asked for, and made again by one run at a time, whether
/// the first run is the slow one or a later one is. One whose windows are none (or not the app's,
/// with `s-maxage`), or are over too by the time it is made, is not kept.
#[tokio::test(start_paused = true)]
async fn a_page_slower_to_make_than_its_lifetime_is_kept_for_its_stale_window() {
    let minute = Duration::from_secs(60);
    let slow = Duration::from_millis(1500);
    // The request's own answer, its handler taking `slow`.
    async fn slowly(steps: &Steps, router: &Router, slow: Duration) -> (Option<u64>, usize) {
        let gate = steps.held(Does::Answers);
        let asked = tokio::spawn({
            let router = router.clone();
            async move { fetch(&router, "GET", "/", &[]).await }
        });
        steps.started().await;
        tokio::time::advance(slow).await;
        gate.add_permits(1);
        let (_, headers, body) = asked.await.unwrap();
        (age_of(&headers), made_by(&body))
    }
    for first_is_slow in [true, false] {
        let steps = Steps::new();
        let app = App::new(Routes::from(steps.routes(|page| page.stale_while_revalidate(Duration::from_secs(60)))));
        let finishing = app.finishing();
        let router = app.router();
        if first_is_slow {
            assert_eq!(slowly(&steps, &router, slow).await, (None, 1), "its handler's");
        } else {
            fetch(&router, "GET", "/", &[]).await;
            tokio::time::advance(slow).await;
        }
        // Given past its lifetime, and made again slowly, by one run.
        let gate = steps.held(Does::Answers);
        for asked in 0..3 {
            let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
            assert_eq!((age_of(&headers), made_by(&body)), (Some(1), 1), "{first_is_slow} {asked}: {headers:?}");
            if asked == 0 {
                steps.started().await;
            }
        }
        assert_eq!((steps.runs.count(), finishing.running()), (2, 1), "{first_is_slow}: one run");
        tokio::time::advance(slow).await;
        gate.add_permits(1);
        assert_eq!(settled(&finishing).await, 0);
        // What that run made took the old page's place, past its own lifetime already: it is given,
        // and made again by one run.
        let gate = steps.held(Does::Answers);
        for asked in 0..3 {
            let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
            assert_eq!((age_of(&headers), made_by(&body)), (Some(1), 2), "{first_is_slow} {asked}: {headers:?}");
            if asked == 0 {
                steps.started().await;
            }
        }
        assert_eq!((steps.runs.count(), finishing.running()), (3, 1), "{first_is_slow}: one run");
        gate.add_permits(1);
        assert_eq!(settled(&finishing).await, 0);
        let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!((age_of(&headers), made_by(&body)), (Some(0), 3), "{first_is_slow}: {headers:?}");
    }

    // Held for a failure alone: kept for that.
    let steps = Steps::new();
    let router = App::new(Routes::from(steps.routes(|page| page.stale_if_error(Duration::from_secs(60))))).router();
    assert_eq!(slowly(&steps, &router, slow).await, (None, 1));
    steps.then(Does::Fails);
    let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((status, age_of(&headers), made_by(&body)), (StatusCode::OK, Some(1), 1), "{headers:?}");

    // Never given if it were kept.
    let shared = |page: Public<HtmlResult>| page.shared(Duration::from_secs(1)).stale_while_revalidate(Duration::from_secs(60));
    let window = |page: Public<HtmlResult>| page.stale_while_revalidate(Duration::from_secs(60));
    type Windows = fn(Public<HtmlResult>) -> Public<HtmlResult>;
    let cases: [(Windows, Duration); 3] = [(|page| page, slow), (shared, slow), (window, minute + Duration::from_secs(1))];
    for (n, (windows, slow)) in cases.into_iter().enumerate() {
        let steps = Steps::new();
        let router = App::new(Routes::from(steps.routes(windows))).deadline(minute * 2).router();
        assert_eq!(slowly(&steps, &router, slow).await, (None, 1), "case {n}");
        let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!((age_of(&headers), made_by(&body)), (None, 2), "case {n}: {headers:?}");
    }
}

/// A page made again is not kept once the copy it was made for has gone: a page another request
/// made and kept meanwhile, after the copy was turned out for room, is not replaced by it.
#[tokio::test(start_paused = true)]
async fn a_page_made_again_does_not_replace_one_kept_after_its_copy_went() {
    let steps = Steps::new();
    let app = App::new(Routes::from(steps.routes(|page| page.stale_while_revalidate(Duration::from_secs(60)))));
    let app = app.kept_answers(128 * 1024);
    let finishing = app.finishing();
    let router = app.router();
    fetch(&router, "GET", "/", &[]).await;
    assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(0), "kept");
    tokio::time::advance(Duration::from_secs(1)).await;
    let gate = steps.held(Does::Answers);
    assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(1));
    steps.started().await;
    // Other pages fill the store until the copy past its lifetime is turned out for room; then a
    // request for its URL has the page made and kept.
    let mut n = 0;
    let kept = loop {
        assert!(n < 64, "the copy past its lifetime goes when room is needed");
        for _ in 0..2 {
            fetch(&router, "GET", &format!("/?n={n}"), &[]).await;
        }
        n += 1;
        let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
        if age_of(&headers).is_none() {
            break made_by(&body);
        }
    };
    // In a full store a URL is kept when it was asked for before.
    let kept = match fetch(&router, "GET", "/", &[]).await {
        (_, headers, _) if age_of(&headers) == Some(0) => kept,
        (_, _, body) => made_by(&body),
    };
    assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(0), "kept");
    gate.add_permits(1);
    assert_eq!(settled(&finishing).await, 0);
    let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (Some(0), kept), "the page kept after the copy went stays");
}

/// A page made again is made in the locale the app's middleware chose for the request that found
/// it (`Req::set_locale`, from its URL), not the one its `Accept-Language` asks for.
#[tokio::test(start_paused = true)]
async fn a_page_made_again_keeps_the_locale_a_middleware_chose() {
    use crate::i18n::Messages as _;
    crate::i18n::messages! { struct StaleMsg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }
    struct French;

    impl crate::Middleware for French {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            use crate::extract::FromRequestParts;
            let (mut parts, body) = req.into_parts();
            let chosen = Req::from_request_parts(&mut parts, &()).await.unwrap();
            chosen.set_locale(crate::i18n::Locale::of(StaleMsg::for_locale("fr")));
            next.run(Request::from_parts(parts, body)).await
        }
    }

    let runs = Runs::default();
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        async move {
            let t: StaleMsg = req.t();
            let listings = t.item_listings().to_string();
            let page = req.test_page_for("Words", html! { <p>{listings}</p> });
            Public::new(Duration::from_secs(1), page).stale_while_revalidate(Duration::from_secs(2))
        }
    };
    let app =
        App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).messages::<StaleMsg>().middleware(French);
    let finishing = app.finishing();
    let router = app.router();
    let english = [("accept-language", "en")];
    let (_, headers, body) = fetch(&router, "GET", "/", &english).await;
    assert!(String::from_utf8_lossy(&body).contains("Annonces") && age_of(&headers).is_none(), "{headers:?}");
    assert_eq!(age_of(&fetch(&router, "GET", "/", &english).await.1), Some(0), "kept");
    tokio::time::advance(Duration::from_secs(1)).await;
    assert_eq!(age_of(&fetch(&router, "GET", "/", &english).await.1), Some(1), "given past its lifetime");
    assert_eq!((settled(&finishing).await, runs.count()), (0, 2), "and made again");
    let (_, headers, body) = fetch(&router, "GET", "/", &english).await;
    assert_eq!(age_of(&headers), Some(0), "{headers:?}");
    assert!(String::from_utf8_lossy(&body).contains("Annonces"), "in the locale the middleware chose");
}

/// A page made again for a visitor whose locale a middleware read from `Accept-Language` and then
/// set (`Req::set_locale`) is kept for that language alone, as the page the request itself would
/// have made is: a visitor who asks for another is not given it.
#[tokio::test(start_paused = true)]
async fn a_page_made_again_is_kept_for_the_language_a_middleware_read() {
    crate::i18n::messages! { struct AskedMsg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }
    struct Negotiates;

    impl crate::Middleware for Negotiates {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            use crate::extract::FromRequestParts;
            let (mut parts, body) = req.into_parts();
            let asked = Req::from_request_parts(&mut parts, &()).await.unwrap();
            let t: AskedMsg = asked.t();
            asked.set_locale(crate::i18n::Locale::of(t));
            next.run(Request::from_parts(parts, body)).await
        }
    }

    let runs = Runs::default();
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        async move {
            let t: AskedMsg = req.t();
            let words = format!("{} ", t.item_listings()).repeat(200);
            Public::new(Duration::from_secs(1), words).stale_while_revalidate(Duration::from_secs(60))
        }
    };
    let app =
        App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).messages::<AskedMsg>().middleware(Negotiates);
    let finishing = app.finishing();
    let router = app.router();
    let (french, english) = ([("accept-language", "fr")], [("accept-language", "en")]);
    let said = |body: &[u8]| String::from_utf8_lossy(body).split(' ').next().unwrap().to_owned();
    let (_, headers, body) = fetch(&router, "GET", "/", &french).await;
    assert_eq!((age_of(&headers), said(&body)), (None, "Annonces".to_owned()), "{headers:?}");
    tokio::time::advance(Duration::from_secs(1)).await;
    assert_eq!(age_of(&fetch(&router, "GET", "/", &french).await.1), Some(1), "given past its lifetime");
    assert_eq!((settled(&finishing).await, runs.count()), (0, 2), "and made again");
    let (_, headers, body) = fetch(&router, "GET", "/", &english).await;
    assert_eq!((age_of(&headers), runs.count()), (None, 3), "made for a visitor who asks for English: {headers:?}");
    assert_ne!(said(&body), "Annonces");
    let (_, headers, body) = fetch(&router, "GET", "/", &french).await;
    assert_eq!((age_of(&headers), said(&body)), (Some(0), "Annonces".to_owned()), "and kept in French: {headers:?}");
    assert!(headers[header::VARY].to_str().unwrap().to_ascii_lowercase().contains("accept-language"), "{headers:?}");
}

/// A page or a body made after a middleware chose a locale (`Req::set_locale`, here from the country a
/// proxy names) is kept for the visitors it chooses that locale for: each locale has a copy of its
/// own, which stands beside the others, is given to a `HEAD`, and is made again in its own locale.
#[tokio::test(start_paused = true)]
async fn a_locale_a_middleware_chose_has_a_kept_copy_of_its_own() {
    use crate::i18n::Messages as _;
    crate::i18n::messages! { struct CountryMsg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }
    struct ByCountry;

    impl crate::Middleware for ByCountry {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            use crate::extract::FromRequestParts;
            let (mut parts, body) = req.into_parts();
            // A visitor of no country is negotiated with, as in an app with no such middleware.
            let tag = parts.headers.get("x-country").map(|country| if country == "FR" { "fr" } else { "en" });
            if let Some(tag) = tag {
                let chosen = Req::from_request_parts(&mut parts, &()).await.unwrap();
                chosen.set_locale(crate::i18n::Locale::of(CountryMsg::for_locale(tag)));
            }
            let mut res = next.run(Request::from_parts(parts, body)).await;
            res.headers_mut().append(header::VARY, HeaderValue::from_static("x-country"));
            res
        }
    }

    let runs = Runs::default();
    let (page, text) = (runs.clone(), runs.clone());
    let page = move |req: Req| {
        page.ran();
        async move {
            let listings = req.t::<CountryMsg>().item_listings().to_string();
            let page = req.test_page_for("Words", html! { <p>{listings}</p> });
            Public::new(Duration::from_secs(10), page).stale_while_revalidate(Duration::from_secs(60))
        }
    };
    let text = move |req: Req| {
        text.ran();
        async move {
            let words = format!("{} ", req.t::<CountryMsg>().item_listings()).repeat(200);
            Public::new(Duration::from_secs(10), words).stale_while_revalidate(Duration::from_secs(60))
        }
    };
    let routes = Table::new().route("/", crate::route::get(page).0).route("/text", crate::route::get(text).0);
    let app = App::new(Routes::from(routes)).messages::<CountryMsg>().middleware(ByCountry);
    let finishing = app.finishing();
    let router = app.router();
    let french = |body: &[u8]| String::from_utf8_lossy(body).contains("Annonces");
    // Asked with one `Accept-Language`, so only the country tells the three apart.
    let from = |country: &'static str| [("accept-language", "en"), ("x-country", country)];
    let nowhere = [("accept-language", "en")];
    for path in ["/", "/text"] {
        let before = runs.count();
        for age in [None, Some(0)] {
            for (sent, expected) in [(&from("FR")[..], true), (&from("GB")[..], false), (&nowhere[..], false)] {
                let (status, headers, body) = fetch(&router, "GET", path, sent).await;
                assert_eq!((status, age_of(&headers), french(&body)), (StatusCode::OK, age, expected), "{path} {sent:?}");
            }
        }
        assert_eq!(runs.count() - before, 3, "{path}: one run for each");
        for (country, tag) in [("FR", "fr"), ("GB", "en")] {
            let (_, head, _) = fetch(&router, "HEAD", path, &from(country)).await;
            // A page says its language; a text answer says none.
            let said = head.get(header::CONTENT_LANGUAGE).map(|tag| tag.to_str().unwrap());
            assert_eq!((age_of(&head), said), (Some(0), (path == "/").then_some(tag)), "{path} {country}: a HEAD");
        }
        // Past its lifetime each is given to its own visitors, and made again for them.
        tokio::time::advance(Duration::from_secs(10)).await;
        for age in [Some(10), Some(0)] {
            for (country, expected) in [("FR", true), ("GB", false)] {
                let (_, headers, body) = fetch(&router, "GET", path, &from(country)).await;
                assert_eq!((age_of(&headers), french(&body)), (age, expected), "{path} {country}");
            }
            assert_eq!(settled(&finishing).await, 0);
        }
    }
}

/// A page made again draws a nonce of its own: the request given the old page meanwhile, whose
/// middleware still has it when the run draws one, says none in its policy.
#[tokio::test(start_paused = true)]
async fn a_page_made_again_draws_no_nonce_for_the_request_that_found_it() {
    struct Lingers;

    impl crate::Middleware for Lingers {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let res = next.run(req).await;
            for _ in 0..8 {
                tokio::task::yield_now().await;
            }
            res
        }
    }

    let steps = Steps::new();
    let routes = steps.routes(|page| page.stale_while_revalidate(Duration::from_secs(60)));
    let app = App::new(Routes::from(routes)).middleware(Lingers);
    let finishing = app.finishing();
    let router = app.router();
    fetch(&router, "GET", "/", &[]).await;
    let (_, fresh, _) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!(age_of(&fresh), Some(0), "kept");
    let policy = &fresh[header::CONTENT_SECURITY_POLICY];
    assert!(!policy.to_str().unwrap().contains("'nonce-"), "{policy:?}");
    tokio::time::advance(Duration::from_secs(1)).await;
    steps.then(Does::DrawsNonce);
    let (_, headers, _) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((steps.runs.count(), finishing.running()), (2, 0), "made again while the middleware had the page");
    assert_eq!((age_of(&headers), &headers[header::CONTENT_SECURITY_POLICY]), (Some(1), policy), "{headers:?}");
}

/// A middleware's own `Cache-Control` after `next` (`private, no-store`) is for what leaves the
/// app: the app's store stands where the handler does, inside the middleware, and keeps the
/// handler's windows, so a page past its lifetime is still given within them.
#[tokio::test(start_paused = true)]
async fn a_middleware_s_no_store_leaves_a_kept_page_s_windows_as_the_handler_set_them() {
    struct Unshared;

    impl crate::Middleware for Unshared {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
            res
        }
    }

    let steps = Steps::new();
    let windows =
        |page: Public<HtmlResult>| page.stale_while_revalidate(Duration::from_secs(2)).stale_if_error(Duration::from_secs(4));
    let app = App::new(Routes::from(steps.routes(windows))).middleware(Unshared);
    let finishing = app.finishing();
    let router = app.router();
    let (_, headers, made) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!(headers[header::CACHE_CONTROL], "private, no-store");
    tokio::time::advance(Duration::from_secs(1)).await;
    let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((age_of(&headers), &body), (Some(1), &made), "given past its lifetime: {headers:?}");
    assert_eq!(headers[header::CACHE_CONTROL], "private, no-store");
    assert_eq!(settled(&finishing).await, 0);
    let (_, headers, made) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((age_of(&headers), made_by(&made)), (Some(0), 2), "made again and kept");
    tokio::time::advance(Duration::from_secs(3)).await;
    steps.then(Does::Fails);
    let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((status, age_of(&headers), body), (StatusCode::OK, Some(3), made), "held for a failure: {headers:?}");
}

/// A page made again whose copy goes from the store meanwhile (turned out for room as other pages
/// are kept) stops at once, its signal aborted, though its handler is still at its gate and its
/// window has a day to run: what it makes could not be kept, so a store of a bound never holds
/// more pages being made again than copies, however many turns of new pages go through it.
#[tokio::test(start_paused = true)]
async fn a_page_made_again_stops_once_its_copy_goes_for_room() {
    let steps = Steps::new();
    let app = App::new(Routes::from(steps.routes(|page| page.stale_while_revalidate(Duration::from_secs(86_400)))));
    let app = app.kept_answers(128 * 1024);
    let finishing = app.finishing();
    let router = app.router();
    for turn in 0..3 {
        // In a full store, a URL is kept the second time it is asked for.
        let urls: Vec<String> = (0..8).map(|n| format!("/?turn={turn}&n={n}")).collect();
        for at in &urls {
            fetch(&router, "GET", at, &[]).await;
            fetch(&router, "GET", at, &[]).await;
            assert_eq!(age_of(&fetch(&router, "GET", at, &[]).await.1), Some(0), "{at}: kept");
        }
        tokio::time::advance(Duration::from_secs(1)).await;
        let mut made_again = Vec::new();
        for at in &urls {
            let gate = steps.held(Does::Answers);
            assert_eq!(age_of(&fetch(&router, "GET", at, &[]).await.1), Some(1), "{at}: given past its lifetime");
            steps.started().await;
            made_again.push((gate, steps.last_signal()));
        }
        tokio::task::yield_now().await;
        assert_eq!(finishing.running(), 8, "turn {turn}: each made again, still at its gate");
        assert!(made_again.iter().all(|(_, signal)| signal.reason().is_none()), "turn {turn}: none stopped yet");
        // Other pages are kept until every copy has been turned out for room; with the gates
        // never opened and a day of window left, only the copies going can end the refreshes.
        let mut n = 0;
        while finishing.running() > 0 {
            assert!(n < 1024, "turn {turn}: {} still made again after {n} other pages", finishing.running());
            let at = format!("/?turn={turn}&other={n}");
            fetch(&router, "GET", &at, &[]).await;
            fetch(&router, "GET", &at, &[]).await;
            tokio::task::yield_now().await;
            n += 1;
        }
        assert_eq!(settled(&finishing).await, 0, "turn {turn}: each stopped as its copy went");
        for (_, signal) in &made_again {
            assert_eq!(signal.reason(), Some(crate::Abort::Responded), "turn {turn}");
        }
    }
}

/// A page made again whose handler answers a `404` in the poll that runs past its deadline, or in
/// which shutdown begins, does not take the old page out: past its time or once shutdown has begun
/// a refresh changes nothing kept, as it would keep nothing it made. The old page is still given.
#[tokio::test(start_paused = true)]
async fn a_page_made_again_that_ends_past_its_deadline_or_at_shutdown_leaves_the_old_page() {
    for (at, does) in
        [("/?deadline", Does::LateStatus(StatusCode::NOT_FOUND)), ("/?shutdown", Does::ShutdownStatus(StatusCode::NOT_FOUND))]
    {
        let steps = Steps::new();
        let routes = steps.routes(|page| page.stale_while_revalidate(Duration::from_secs(60)));
        let app = App::new(Routes::from(routes)).deadline(Duration::from_millis(500));
        let finishing = app.finishing();
        let router = app.router();
        let (_, _, made) = fetch(&router, "GET", at, &[]).await;
        tokio::time::advance(Duration::from_secs(1)).await;
        steps.then(does);
        assert_eq!(age_of(&fetch(&router, "GET", at, &[]).await.1), Some(1), "{at}: given past its lifetime");
        assert_eq!((settled(&finishing).await, steps.runs.count()), (0, 2), "{at}: made again, and answered 404");
        let (status, headers, body) = fetch(&router, "GET", at, &[]).await;
        assert_eq!((status, &body), (StatusCode::OK, &made), "{at}: the old page stands: {headers:?}");
        assert!(age_of(&headers).is_some_and(|age| age >= 1), "{at}: given from the store: {headers:?}");
    }
}

/// How a page's body is read, for the tests of a page made again: whole at once, once its gate has
/// a permit (which may never come), not at all, with an error (of an answer that also sets a
/// cookie), or with a panic, its handler's signal kept in the slot first; or its handler panics
/// before it answers, or its answer sets a cookie.
#[derive(Clone)]
enum ReadAs {
    Whole,
    Gated(Gate),
    Fails,
    SetsCookieAndFails,
    Panics(Slot),
    HandlerPanics,
    SetsCookie,
}

/// Where a run of [`read_as_routes`]' handler whose body panics keeps its signal.
type Slot = std::sync::Arc<std::sync::Mutex<Option<crate::Signal>>>;

/// A page of an exact size whose body is read as its `ReadAs` says: an answer type of the app's own
/// that says it is a page, as a `Public` route may answer. It sets a caching header a CDN
/// reads before `Cache-Control`, which `Public::header` may not set but an answer type of the app's
/// may.
struct ReadAsPage {
    text: bytes::Bytes,
    read: ReadAs,
}

impl crate::response::IntoResponse for ReadAsPage {
    fn into_response(self) -> crate::response::Response {
        let wait: Option<std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>> = match self.read.clone() {
            ReadAs::Gated(gate) => Some(Box::pin(async move { gate.acquire().await.unwrap().forget() })),
            _ => None,
        };
        let length = self.text.len() as u64;
        let cookie = matches!(self.read, ReadAs::SetsCookie | ReadAs::SetsCookieAndFails);
        let fails = matches!(self.read, ReadAs::Fails | ReadAs::SetsCookieAndFails);
        let panics = matches!(self.read, ReadAs::Panics(_));
        let body = ReadAsBody { text: Some(self.text), length, wait, fails, panics };
        let mut res = crate::response::Response::new(Body::new(body));
        res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
        res.headers_mut().insert("cdn-cache-control", HeaderValue::from_static("public, max-age=60"));
        if cookie {
            res.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_static("seen=1"));
        }
        res
    }
}

impl crate::Answer for ReadAsPage {
    const FORMAT: crate::answer::Format = crate::answer::Format::Html;
    const PAGE: bool = true;
    type Inputs = crate::answer::AnyInputs;
    type Rows = crate::answer::NotAFeed;
    type Kind = crate::AnyAnswer;
}

impl crate::answer::Shareable for ReadAsPage {
    type ForAll = Self;
}

impl crate::answer::ForEveryone for ReadAsPage {
    type Named = Self;

    fn for_all(self) -> Self {
        self
    }
}

/// [`ReadAsPage`]'s body: its length known before it is read.
struct ReadAsBody {
    text: Option<bytes::Bytes>,
    length: u64,
    wait: Option<std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>>,
    fails: bool,
    panics: bool,
}

impl http_body::Body for ReadAsBody {
    type Data = bytes::Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<bytes::Bytes>, std::io::Error>>> {
        if let Some(wait) = &mut self.wait {
            std::task::ready!(wait.as_mut().poll(cx));
            self.wait = None;
        }
        if self.fails {
            return std::task::Poll::Ready(Some(Err(std::io::Error::other("the page's store went away"))));
        }
        if self.panics {
            panic!("the page's body panicked as it was read");
        }
        std::task::Poll::Ready(self.text.take().map(|text| Ok(http_body::Frame::data(text))))
    }

    fn size_hint(&self) -> http_body::SizeHint {
        http_body::SizeHint::with_exact(self.length)
    }
}

/// `/` (at any query): a [`ReadAsPage`] page for a second with the windows `windows` adds, whose
/// body is read as the next of `reads` says (whole once none is left), and whose handler counts
/// its runs; its text names the run that made it.
fn read_as_routes(
    runs: &Runs,
    reads: &std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<ReadAs>>>,
    windows: fn(Public<ReadAsPage>) -> Public<ReadAsPage>,
) -> Table {
    let (runs, reads) = (runs.clone(), reads.clone());
    let page = move |req: Req| {
        runs.ran();
        let run = runs.count();
        let read = reads.lock().unwrap().pop_front().unwrap_or(ReadAs::Whole);
        if let ReadAs::Panics(slot) = &read {
            *slot.lock().unwrap() = Some(req.signal().clone());
        }
        async move {
            if let ReadAs::HandlerPanics = read {
                panic!("the page's handler panicked");
            }
            let text = format!("<!DOCTYPE html><html><head><title>Exact</title></head><body><main><p>made by run {run} </p></main></body></html>");
            windows(Public::new(Duration::from_secs(1), ReadAsPage { text: text.into(), read }))
        }
    };
    Table::new().route("/", crate::route::get(page).0)
}

/// A page made again whose body cannot be read failed, as a handler that answered 500 did: within
/// `stale-while-revalidate` the old page is still given, and a request a second later has it made again;
/// within `stale-if-error` the request is given the old page in its place.
#[tokio::test(start_paused = true)]
async fn a_body_that_cannot_be_read_past_a_page_s_lifetime_is_a_failure() {
    let (runs, reads) = (Runs::default(), std::sync::Arc::default());
    let windows =
        |page: Public<ReadAsPage>| page.stale_while_revalidate(Duration::from_secs(2)).stale_if_error(Duration::from_secs(4));
    let app = App::new(Routes::from(read_as_routes(&runs, &reads, windows)));
    let finishing = app.finishing();
    let router = app.router();
    for at in ["/?revalidate", "/?if-error"] {
        fetch(&router, "GET", at, &[]).await;
        assert_eq!(age_of(&fetch(&router, "GET", at, &[]).await.1), Some(0), "{at}: kept");
    }
    let fails = || reads.lock().unwrap().push_back(ReadAs::Fails);

    // Within `stale-while-revalidate`.
    tokio::time::advance(Duration::from_secs(1)).await;
    fails();
    let (status, headers, body) = fetch(&router, "GET", "/?revalidate", &[]).await;
    assert_eq!((status, age_of(&headers), made_by(&body)), (StatusCode::OK, Some(1), 1), "{headers:?}");
    assert_eq!((settled(&finishing).await, runs.count()), (0, 3), "made again, and its body failed");
    a_second_on().await;
    let (status, headers, body) = fetch(&router, "GET", "/?revalidate", &[]).await;
    assert_eq!((status, age_of(&headers), made_by(&body)), (StatusCode::OK, Some(2), 1), "the old page stands: {headers:?}");
    assert_eq!((settled(&finishing).await, runs.count()), (0, 4), "and is made again");
    let (_, headers, body) = fetch(&router, "GET", "/?revalidate", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (Some(0), 4), "{headers:?}");

    // Within `stale-if-error`.
    tokio::time::advance(Duration::from_secs(1)).await;
    fails();
    let (status, headers, body) = fetch(&router, "GET", "/?if-error", &[]).await;
    assert_eq!((status, age_of(&headers), made_by(&body)), (StatusCode::OK, Some(3), 2), "the old page: {headers:?}");
    let (status, headers, body) = fetch(&router, "GET", "/?if-error", &[]).await;
    assert_eq!((status, age_of(&headers), made_by(&body)), (StatusCode::OK, None, 6), "the handler's: {headers:?}");
    assert_eq!(age_of(&fetch(&router, "GET", "/?if-error", &[]).await.1), Some(0), "kept");
}

/// Within `stale-if-error` the kept page stands in for a failure that comes while the handler's
/// answer's body is read, as for one that comes before: the request's deadline passing as it
/// waits for the body, or a panic as the body is read. Past the window each is the request's own.
#[tokio::test(start_paused = true)]
async fn a_kept_page_stands_in_for_a_failure_while_the_answer_s_body_is_read() {
    let (runs, reads) = (Runs::default(), std::sync::Arc::default());
    let windows = |page: Public<ReadAsPage>| page.stale_if_error(Duration::from_secs(2));
    let app = App::new(Routes::from(read_as_routes(&runs, &reads, windows))).deadline(Duration::from_millis(500));
    let router = app.router();
    for at in ["/?deadline", "/?panic", "/?late"] {
        fetch(&router, "GET", at, &[]).await;
    }
    let never = Gate::new(tokio::sync::Semaphore::new(0));
    let read = |read: ReadAs| reads.lock().unwrap().push_back(read);
    tokio::time::advance(Duration::from_secs(1)).await;
    for (at, read_as, made) in [("/?deadline", ReadAs::Gated(never.clone()), 1), ("/?panic", ReadAs::Panics(Slot::default()), 2)]
    {
        read(read_as);
        let (status, headers, body) = fetch(&router, "GET", at, &[]).await;
        assert_eq!((status, age_of(&headers), made_by(&body)), (StatusCode::OK, Some(1), made), "{at}: {headers:?}");
        assert_eq!(headers[header::CACHE_CONTROL], "private, no-store", "{at}");
    }

    // Past the window.
    tokio::time::advance(Duration::from_secs(2)).await;
    read(ReadAs::Gated(never.clone()));
    let (status, headers, _) = fetch(&router, "GET", "/?late", &[]).await;
    assert_eq!((status, age_of(&headers)), (StatusCode::SERVICE_UNAVAILABLE, None), "its deadline: {headers:?}");
    read(ReadAs::Panics(Slot::default()));
    let (status, headers, _) = fetch(&router, "GET", "/?late", &[]).await;
    assert_eq!((status, age_of(&headers)), (StatusCode::INTERNAL_SERVER_ERROR, None), "its panic: {headers:?}");
}

/// The kept page given for a handler that panicked or passed its deadline goes through the app's
/// middleware as any answer does, and out for its request alone: `private, no-store`, with none of
/// the caching headers a CDN reads first. A middleware that itself panics or passes the deadline,
/// with the kept page in its hands, has not finished with it: the failure is sent, not the page.
#[tokio::test(start_paused = true)]
async fn a_kept_page_given_for_a_panic_or_a_passed_deadline_is_not_shared() {
    struct Stamps;

    impl crate::Middleware for Stamps {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let breaks = req.headers().get("x-breaks").cloned();
            let mut res = next.run(req).await;
            match breaks.as_ref().map(|breaks| breaks.as_bytes()) {
                Some(b"panics") => panic!("the middleware broke"),
                Some(_) => std::future::pending().await,
                None => {}
            }
            res.headers_mut().insert("x-stamped", HeaderValue::from_static("1"));
            res
        }
    }

    let never = Gate::new(tokio::sync::Semaphore::new(0));
    for middleware in [true, false] {
        let (runs, reads) = (Runs::default(), std::sync::Arc::default());
        let windows = |page: Public<ReadAsPage>| page.stale_if_error(Duration::from_secs(2));
        let app = App::new(Routes::from(read_as_routes(&runs, &reads, windows))).deadline(Duration::from_millis(300));
        let router = if middleware { app.middleware(Stamps).router() } else { app.router() };
        fetch(&router, "GET", "/", &[]).await;
        let (_, headers, made) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!(age_of(&headers), Some(0), "kept");
        assert!(headers.contains_key("cdn-cache-control"), "with a CDN's own caching header: {headers:?}");
        tokio::time::advance(Duration::from_secs(1)).await;
        let unshared = "private, no-store";
        for (read, said) in [
            (ReadAs::Fails, "public, max-age=1, stale-if-error=2"),
            (ReadAs::HandlerPanics, unshared),
            (ReadAs::Gated(never.clone()), unshared),
        ] {
            reads.lock().unwrap().push_back(read);
            let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
            assert_eq!((status, age_of(&headers), &body), (StatusCode::OK, Some(1), &made), "{middleware} {said}: {headers:?}");
            assert_eq!(headers[header::CACHE_CONTROL], said, "{middleware}: {headers:?}");
            assert_eq!(headers.contains_key("cdn-cache-control"), said != unshared, "{middleware}: {headers:?}");
            assert_eq!(headers.contains_key("x-stamped"), middleware, "through the middleware: {headers:?}");
        }
        if !middleware {
            continue;
        }
        let breaks = [("panics", StatusCode::INTERNAL_SERVER_ERROR), ("waits", StatusCode::SERVICE_UNAVAILABLE)];
        for (breaks, failure) in breaks {
            reads.lock().unwrap().push_back(ReadAs::Fails);
            let (status, headers, body) = fetch(&router, "GET", "/", &[("x-breaks", breaks)]).await;
            assert_eq!((status, age_of(&headers)), (failure, None), "the middleware {breaks}: {headers:?}");
            assert!(!String::from_utf8_lossy(&body).contains("made by run"), "the middleware {breaks}");
        }
    }
}

/// The time a request may take counts from its first wait, a middleware's before the handler too:
/// when it is up while the handler waits, the kept page stands in for the handler then, not a full
/// deadline after the handler began to wait, which would be past the end of the request.
#[tokio::test(start_paused = true)]
async fn a_kept_page_stands_in_for_a_passed_deadline_that_began_in_a_middleware() {
    struct WaitsFirst(Duration);

    impl crate::Middleware for WaitsFirst {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            tokio::time::sleep(self.0).await;
            next.run(req).await
        }
    }

    let deadline = Duration::from_millis(300);
    for waits in [1, 100, 299].map(Duration::from_millis) {
        let steps = Steps::new();
        let app = App::new(Routes::from(steps.routes(|page| page.stale_if_error(Duration::from_secs(2)))));
        let router = app.deadline(deadline).middleware(WaitsFirst(waits)).router();
        let (_, _, made) = fetch(&router, "GET", "/", &[]).await;
        tokio::time::advance(Duration::from_secs(1)).await;
        steps.then(Does::Waits);
        let began = tokio::time::Instant::now();
        let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!((status, age_of(&headers), &body), (StatusCode::OK, Some(1), &made), "{waits:?}: {headers:?}");
        assert_eq!(headers[header::CACHE_CONTROL], "private, no-store", "{waits:?}");
        assert_eq!(began.elapsed(), deadline, "{waits:?}");
        assert_eq!(steps.last_signal().reason(), Some(crate::Abort::Deadline), "{waits:?}");
        assert_eq!(steps.runs.count(), 2, "{waits:?}");
        // With no page to give in its place, a passed deadline is what it is for any request.
        tokio::time::advance(Duration::from_secs(2)).await;
        steps.then(Does::Waits);
        let began = tokio::time::Instant::now();
        let (status, headers, _) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!((status, age_of(&headers)), (StatusCode::SERVICE_UNAVAILABLE, None), "{waits:?}: {headers:?}");
        assert_eq!(began.elapsed(), deadline, "{waits:?}");
    }
}

/// The deadline of a write whose page is filled late (a runtime's, in an app with layout reads) is
/// kept apart from every other request's, and gives the kept page too, where a middleware made a
/// `GET` of the write and the route answers both with the page.
#[tokio::test(start_paused = true)]
async fn a_kept_page_stands_in_for_a_passed_deadline_of_a_write_made_a_get() {
    struct Count;

    impl crate::LayoutRead for Count {
        type Value = u32;

        fn start(&self, _: &http::request::Parts) -> Option<impl std::future::Future<Output = u32> + Send + 'static> {
            Some(std::future::ready(3))
        }

        fn view(count: &u32) -> impl Render + '_ {
            html! { <span>{*count}</span> }
        }
    }

    struct MadeAGet;

    impl crate::Middleware for MadeAGet {
        async fn call(&self, mut req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            *req.method_mut() = http::Method::GET;
            req.headers_mut().remove("corten");
            next.run(req).await
        }
    }

    let deadline = Duration::from_millis(300);
    let steps = Steps::new();
    let app = App::new(Routes::from(steps.routes(|page| page.stale_if_error(Duration::from_secs(2)))));
    let router = app.deadline(deadline).layout_read(Count).middleware(MadeAGet).router();
    let (_, _, made) = fetch(&router, "GET", "/both", &[]).await;
    tokio::time::advance(Duration::from_secs(1)).await;
    steps.then(Does::Waits);
    let began = tokio::time::Instant::now();
    let (status, headers, body) = fetch(&router, "POST", "/both", &[("corten", "action")]).await;
    assert_eq!((status, age_of(&headers), &body), (StatusCode::OK, Some(1), &made), "{headers:?}");
    assert_eq!((began.elapsed(), steps.runs.count()), (deadline, 2));
}

/// The poll a passed deadline makes for a kept page is the late write's own: where its middleware then
/// uses up the task's budget and the write waits for another turn, a request that runs on the thread
/// meanwhile still waits for its handler, and is not given its old page as if its time were up.
#[tokio::test(start_paused = true)]
async fn a_late_write_that_waits_again_after_its_deadline_cuts_no_other_request_short() {
    struct NoRead;

    impl crate::LayoutRead for NoRead {
        type Value = u32;

        fn start(&self, _: &http::request::Parts) -> Option<impl std::future::Future<Output = u32> + Send + 'static> {
            Some(std::future::ready(3))
        }

        fn view(count: &u32) -> impl Render + '_ {
            html! { <span>{*count}</span> }
        }
    }

    /// Makes a `GET` of a `POST`, says when it has the answer, and then takes more turns than one
    /// poll of a task may.
    struct BusyAfter(Gate);

    impl crate::Middleware for BusyAfter {
        async fn call(&self, mut req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let write = req.method() == http::Method::POST;
            *req.method_mut() = http::Method::GET;
            req.headers_mut().remove("corten");
            let res = next.run(req).await;
            if write {
                self.0.add_permits(1);
                let ready = tokio::sync::Semaphore::new(1);
                for _ in 0..300 {
                    drop(ready.acquire().await.unwrap());
                }
            }
            res
        }
    }

    let answered = Gate::new(tokio::sync::Semaphore::new(0));
    let steps = Steps::new();
    let app = App::new(Routes::from(steps.routes(|page| page.stale_if_error(Duration::from_secs(2)))));
    let app = app.deadline(Duration::from_millis(300)).layout_read(NoRead);
    let router = app.middleware(BusyAfter(answered.clone())).router();
    let (_, _, both) = fetch(&router, "GET", "/both", &[]).await;
    fetch(&router, "GET", "/", &[]).await;
    tokio::time::advance(Duration::from_secs(1)).await;
    steps.then(Does::Waits);
    let write = {
        let router = router.clone();
        tokio::spawn(async move { fetch(&router, "POST", "/both", &[("corten", "action")]).await })
    };
    answered.acquire().await.unwrap().forget();
    assert!(!write.is_finished(), "the write waits for another turn");
    let gate = steps.held(Does::Answers);
    let ((status, headers, body), ()) = tokio::join!(fetch(&router, "GET", "/", &[]), async {
        steps.started().await;
        gate.add_permits(1);
    });
    assert_eq!((status, age_of(&headers), made_by(&body)), (StatusCode::OK, None, 4), "{headers:?}");
    assert_eq!(steps.last_signal().reason(), Some(crate::Abort::Responded), "its handler was not ended");
    let (status, headers, body) = write.await.unwrap();
    assert_eq!((status, age_of(&headers), &body), (StatusCode::OK, Some(1), &both), "{headers:?}");
}

/// The body a failure is stood in for as it is read is one the store reads to keep it. An answer
/// it would not keep (here one that sets a cookie) is passed on unread, as a miss's
/// is: the old page goes, and a failure as a later stage reads that body (the tag's, for a request
/// that names one) is the answer's own. A body read to be kept that fails is stood in for.
#[tokio::test(start_paused = true)]
async fn only_a_body_read_to_be_kept_is_stood_in_for_when_it_cannot_be_read() {
    let (runs, reads) = (Runs::default(), std::sync::Arc::default());
    let windows = |page: Public<ReadAsPage>| page.stale_if_error(Duration::from_secs(10));
    let app = App::new(Routes::from(read_as_routes(&runs, &reads, windows))).deadline(Duration::from_secs(5));
    let router = app.router();
    let tagged = [("if-none-match", "W/\"0\"")];
    fetch(&router, "GET", "/", &[]).await;
    tokio::time::advance(Duration::from_secs(1)).await;
    reads.lock().unwrap().push_back(ReadAs::Fails);
    let (status, headers, body) = fetch(&router, "GET", "/", &tagged).await;
    assert_eq!((status, age_of(&headers), made_by(&body)), (StatusCode::OK, Some(1), 1), "read to be kept: {headers:?}");
    reads.lock().unwrap().push_back(ReadAs::SetsCookieAndFails);
    let (status, headers, body) = fetch(&router, "GET", "/", &tagged).await;
    assert_eq!((status, age_of(&headers), body.len()), (StatusCode::OK, None, 0), "the answer's own: {headers:?}");
    assert_eq!(runs.count(), 3);
    let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (None, 4), "the old page went: {headers:?}");
}

/// A page made again whose body panics as it is read failed, as one whose handler panics did:
/// the signal its handler was given aborts, so work the handler started on it ends, and the old
/// page is still given, and made again by a request a second later.
#[tokio::test(start_paused = true)]
async fn a_page_made_again_whose_body_panics_aborts_its_signal_and_leaves_the_page() {
    let (runs, reads) = (Runs::default(), std::sync::Arc::default());
    let windows = |page: Public<ReadAsPage>| page.stale_while_revalidate(Duration::from_secs(2));
    let app = App::new(Routes::from(read_as_routes(&runs, &reads, windows)));
    let finishing = app.finishing();
    let router = app.router();
    fetch(&router, "GET", "/", &[]).await;
    tokio::time::advance(Duration::from_secs(1)).await;
    let slot = Slot::default();
    reads.lock().unwrap().push_back(ReadAs::Panics(slot.clone()));
    let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((status, age_of(&headers), made_by(&body)), (StatusCode::OK, Some(1), 1), "{headers:?}");
    assert_eq!((settled(&finishing).await, runs.count()), (0, 2), "made again, and its body panicked");
    let signal = slot.lock().unwrap().clone().expect("the run's signal");
    assert_eq!(signal.reason(), Some(crate::Abort::Responded), "its signal aborted");
    a_second_on().await;
    let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (Some(2), 1), "the old page stands: {headers:?}");
    assert_eq!((settled(&finishing).await, runs.count()), (0, 3), "and is made again");
    let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (Some(0), 3), "{headers:?}");
}

/// A page made again stops, its whole work with it, at its deadline, at the end of the window or at
/// shutdown, however long its body takes to read: shutdown is not kept waiting for it, the old page
/// is not replaced, and a request a second later may have the page made again. Once shutdown has
/// begun none is started.
#[tokio::test(start_paused = true)]
async fn a_page_made_again_ends_at_its_deadline_its_window_s_end_or_shutdown() {
    let (runs, reads) = (Runs::default(), std::sync::Arc::default());
    let windows = |page: Public<ReadAsPage>| page.stale_while_revalidate(Duration::from_secs(2));
    let app = App::new(Routes::from(read_as_routes(&runs, &reads, windows))).deadline(Duration::from_millis(500));
    let finishing = app.finishing();
    let router = app.router();
    for at in ["/?deadline", "/?shutdown", "/?after"] {
        fetch(&router, "GET", at, &[]).await;
    }
    tokio::time::advance(Duration::from_secs(1)).await;
    let never = Gate::new(tokio::sync::Semaphore::new(0));

    // Its deadline: the body it waits for never comes.
    reads.lock().unwrap().push_back(ReadAs::Gated(never.clone()));
    assert_eq!(age_of(&fetch(&router, "GET", "/?deadline", &[]).await.1), Some(1));
    assert_eq!(finishing.running(), 1, "made again on a task of its own");
    assert_eq!((settled(&finishing).await, runs.count()), (0, 4), "ended at its deadline");
    a_second_on().await;
    let (_, headers, body) = fetch(&router, "GET", "/?deadline", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (Some(2), 1), "the old page stands: {headers:?}");
    assert_eq!((settled(&finishing).await, runs.count()), (0, 5), "and is made again");
    let (_, headers, body) = fetch(&router, "GET", "/?deadline", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (Some(0), 5), "{headers:?}");

    // Shutdown: the body never comes either.
    reads.lock().unwrap().push_back(ReadAs::Gated(never.clone()));
    assert_eq!(age_of(&fetch(&router, "GET", "/?shutdown", &[]).await.1), Some(2));
    tokio::task::yield_now().await;
    assert_eq!((runs.count(), finishing.running()), (6, 1), "its body awaited");
    finishing.signal().abort(crate::Abort::Shutdown);
    assert_eq!(settled(&finishing).await, 0, "ended at shutdown");

    // Once shutdown has begun, the page is given and not made again.
    for _ in 0..2 {
        let (_, headers, body) = fetch(&router, "GET", "/?after", &[]).await;
        assert_eq!((age_of(&headers), made_by(&body)), (Some(2), 3), "{headers:?}");
        assert_eq!((settled(&finishing).await, runs.count()), (0, 6), "not made again");
    }

    // The window's end, before a deadline that is later: a second after it was asked for.
    let app = App::new(Routes::from(read_as_routes(&runs, &reads, windows))).deadline(Duration::from_secs(600));
    let finishing = app.finishing();
    let router = app.router();
    fetch(&router, "GET", "/", &[]).await;
    tokio::time::advance(Duration::from_secs(2)).await;
    reads.lock().unwrap().push_back(ReadAs::Gated(never.clone()));
    assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(2));
    let began = tokio::time::Instant::now();
    assert_eq!((settled(&finishing).await, runs.count()), (0, 8), "ended with its window");
    assert_eq!(began.elapsed().as_secs(), 1);
}

/// A whole-body route that keeps answering from the store has not stopped benefiting from it,
/// even if the handler fails more times in a row than an unkept route would tolerate.
#[tokio::test(start_paused = true)]
async fn repeated_stale_fallbacks_keep_a_whole_body_route_asking_the_store() {
    for waits in [false, true] {
        let runs = Runs::default();
        let ran = runs.clone();
        let text = move || {
            ran.ran();
            let first = ran.count() == 1;
            async move {
                let result = if first {
                    Ok("held ".repeat(400))
                } else {
                    if waits {
                        std::future::pending::<()>().await;
                    }
                    Err(Error::status(StatusCode::BAD_GATEWAY))
                };
                Public::new(Duration::from_secs(1), result).stale_if_error(Duration::from_secs(60))
            }
        };
        let router = App::new(Routes::from(Table::new().route("/", crate::route::get(text).0)))
            .deadline(Duration::from_millis(5))
            .router();
        let (status, _, kept) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(0), "warm hit");
        tokio::time::advance(Duration::from_secs(1)).await;
        crate::kept::Unkept::leaves_next(2);
        for n in 1..=68 {
            let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
            assert_eq!(status, StatusCode::OK, "failure {n}, deadline={waits}");
            assert_eq!(age_of(&headers), Some(1), "failure {n}, deadline={waits}");
            assert_eq!(body, kept, "failure {n}, deadline={waits}");
        }
        assert_eq!(runs.count(), 69, "each fallback still tries the handler");
    }
}

#[tokio::test(start_paused = true)]
async fn a_stale_page_is_sent_even_if_cloning_its_refresh_handler_panics() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    struct PanicsOnClone(Arc<AtomicBool>);
    impl Clone for PanicsOnClone {
        fn clone(&self) -> Self {
            assert!(!self.0.swap(false, Ordering::SeqCst), "clone the refresh handler");
            Self(self.0.clone())
        }
    }
    impl PanicsOnClone {
        fn observed(&self) {
            assert!(!self.0.load(Ordering::SeqCst), "the capture was cloned before the handler");
        }
    }

    let armed = Arc::new(AtomicBool::new(false));
    let can_panic = PanicsOnClone(armed.clone());
    let page = move |req: Req| {
        can_panic.observed();
        async move {
            Public::new(Duration::from_secs(1), req.test_page_for("Kept", html! { <p>"kept"</p> }))
                .stale_while_revalidate(Duration::from_secs(60))
        }
    };
    let router = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).router();
    let (status, _, original) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(0));
    tokio::time::advance(Duration::from_secs(1)).await;

    armed.store(true, Ordering::SeqCst);
    let (status, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(age_of(&headers), Some(1));
    assert_eq!(body, original);
    tokio::task::yield_now().await;
    assert!(!armed.load(Ordering::SeqCst), "the refresh actually tried to clone the handler");
}

/// A `HEAD` past the kept page's lifetime is given its head within `stale-while-revalidate`, and has
/// nothing made again; within `stale-if-error` alone it is its handler's, a failure too.
#[tokio::test(start_paused = true)]
async fn a_head_past_a_kept_page_s_lifetime_has_nothing_made_again() {
    let steps = Steps::new();
    let windows =
        |page: Public<HtmlResult>| page.stale_while_revalidate(Duration::from_secs(1)).stale_if_error(Duration::from_secs(2));
    let app = App::new(Routes::from(steps.routes(windows)));
    let finishing = app.finishing();
    let router = app.router();
    fetch(&router, "GET", "/", &[]).await;
    tokio::time::advance(Duration::from_secs(1)).await;
    let (status, headers, body) = fetch(&router, "HEAD", "/", &[]).await;
    assert_eq!((status, age_of(&headers), body.len()), (StatusCode::OK, Some(1), 0), "{headers:?}");
    assert_eq!((finishing.running(), steps.runs.count()), (0, 1), "nothing made again");
    tokio::time::advance(Duration::from_secs(1)).await;
    steps.then(Does::Fails);
    let (status, headers, _) = fetch(&router, "HEAD", "/", &[]).await;
    assert_eq!((status, age_of(&headers)), (StatusCode::INTERNAL_SERVER_ERROR, None), "{headers:?}");
    steps.then(Does::Fails);
    let (status, headers, _) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((status, age_of(&headers)), (StatusCode::OK, Some(2)), "and the page stays for a GET: {headers:?}");
}

/// What a page made again reads of who asks, or a key it draws, is not kept, and the page it was
/// made for is no longer given: the next request waits for its handler. So does a redirect or a
/// refusal; only a failure leaves the page.
#[tokio::test(start_paused = true)]
async fn a_page_made_again_that_may_not_be_kept_ends_the_old_one() {
    let ends = [Does::ReadsWho, Does::DrawsKey, Does::DrawsNonce, Does::Redirects, Does::Status(StatusCode::NOT_FOUND)];
    for end in ends {
        let steps = Steps::new();
        let app = App::new(Routes::from(steps.routes(|page| page.stale_while_revalidate(Duration::from_secs(60)))));
        let finishing = app.finishing();
        let router = app.router();
        fetch(&router, "GET", "/", &[]).await;
        tokio::time::advance(Duration::from_secs(1)).await;
        steps.then(end);
        assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(1), "{end:?}");
        assert_eq!((settled(&finishing).await, steps.runs.count()), (0, 2), "{end:?}");
        let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!((age_of(&headers), made_by(&body)), (None, 3), "{end:?}: {headers:?}");
    }
}

/// A page made again whose answer sets a cookie is not kept, and nobody is given the cookie: the page
/// it was made for ends, and the next request waits for its handler.
#[tokio::test(start_paused = true)]
async fn a_page_made_again_that_sets_a_cookie_ends_the_old_one_and_is_given_to_nobody() {
    let (runs, reads) = (Runs::default(), std::sync::Arc::default());
    let windows = |page: Public<ReadAsPage>| page.stale_while_revalidate(Duration::from_secs(60));
    let app = App::new(Routes::from(read_as_routes(&runs, &reads, windows)));
    let finishing = app.finishing();
    let router = app.router();
    fetch(&router, "GET", "/", &[]).await;
    tokio::time::advance(Duration::from_secs(1)).await;
    reads.lock().unwrap().push_back(ReadAs::SetsCookie);
    assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(1));
    assert_eq!((settled(&finishing).await, runs.count()), (0, 2));
    for (age, run) in [(None, 3), (Some(0), 3)] {
        let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
        assert_eq!((age_of(&headers), made_by(&body)), (age, run), "{headers:?}");
        assert!(!headers.contains_key(header::SET_COOKIE), "{headers:?}");
    }
}

/// A change the app names (`KeptAnswers::changed`) ends a page past its lifetime as it does a fresh
/// one: it is neither given while it would be made again nor for a failure, and what a run begun
/// before the change made is not kept.
#[tokio::test(start_paused = true)]
async fn a_named_change_ends_a_page_past_its_lifetime() {
    let steps = Steps::new();
    let mut change = None;
    let page = steps.clone();
    let app = App::with_kept_invalidation(|kept| {
        change = Some(kept);
        let both = |page: Public<HtmlResult>| {
            page.stale_while_revalidate(Duration::from_secs(5)).stale_if_error(Duration::from_secs(60))
        };
        App::new(Routes::from(page.routes(both)))
    });
    let (change, finishing) = (change.expect("the handle"), app.finishing());
    let router = app.router();
    fetch(&router, "GET", "/", &[]).await;
    tokio::time::advance(Duration::from_secs(1)).await;
    let gate = steps.held(Does::Answers);
    assert_eq!(age_of(&fetch(&router, "GET", "/", &[]).await.1), Some(1));
    steps.started().await;
    change.changed(&Root);
    gate.add_permits(1);
    assert_eq!(settled(&finishing).await, 0);
    let (_, headers, body) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (None, 3), "made by its handler: {headers:?}");
    tokio::time::advance(Duration::from_secs(7)).await;
    change.changed(&Root);
    steps.then(Does::Fails);
    let (status, headers, _) = fetch(&router, "GET", "/", &[]).await;
    assert_eq!((status, age_of(&headers)), (StatusCode::INTERNAL_SERVER_ERROR, None), "{headers:?}");
}

/// The gate and the runs of [`timeless_figure`].
static TIMELESS: (tokio::sync::Semaphore, std::sync::atomic::AtomicUsize) =
    (tokio::sync::Semaphore::const_new(1), std::sync::atomic::AtomicUsize::new(0));

#[crate::routes]
mod timeless_url {
    #[route("/figure", get = timeless_figure, without(deadline, error_pages))]
    pub struct Figure;
}

async fn timeless_figure() -> Public<String> {
    TIMELESS.0.acquire().await.unwrap().forget();
    let run = 1 + TIMELESS.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Public::new(Duration::from_secs(20), format!("made by run {run} {}", "figure ".repeat(400)))
        .stale_while_revalidate(Duration::from_secs(60))
        .stale_if_error(Duration::from_secs(3600))
}

/// A route that says `without(deadline)` has none past its answer's lifetime either: made again, or
/// waited for with the kept answer behind it, its handler takes the time it takes.
#[tokio::test(start_paused = true)]
async fn a_route_without_a_deadline_has_none_past_its_answer_s_lifetime() {
    let app = App::new(timeless_url::router()).deadline(Duration::from_millis(300));
    let finishing = app.finishing();
    let router = app.router();
    fetch(&router, "GET", "/figure", &[]).await;
    assert_eq!(age_of(&fetch(&router, "GET", "/figure", &[]).await.1), Some(0), "kept");
    tokio::time::advance(Duration::from_secs(20)).await;
    assert_eq!(age_of(&fetch(&router, "GET", "/figure", &[]).await.1), Some(20));
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(finishing.running(), 1, "past the app's deadline");
    TIMELESS.0.add_permits(1);
    assert_eq!(settled(&finishing).await, 0);
    let (_, headers, body) = fetch(&router, "GET", "/figure", &[]).await;
    assert_eq!((age_of(&headers), made_by(&body)), (Some(10), 2), "{headers:?}");

    tokio::time::advance(Duration::from_secs(100)).await;
    let waited = tokio::spawn({
        let router = router.clone();
        async move { fetch(&router, "GET", "/figure", &[]).await }
    });
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert!(!waited.is_finished(), "past the app's deadline");
    TIMELESS.0.add_permits(1);
    let (_, headers, body) = waited.await.unwrap();
    assert_eq!((age_of(&headers), made_by(&body)), (None, 3), "the handler's: {headers:?}");
}

/// A page is kept for the `Host` it was asked with, and for the `Accept-Language` when its
/// language follows the header (its `Vary` names the header then).
#[tokio::test]
async fn a_kept_page_is_for_the_host_and_the_language_it_was_asked_in() {
    crate::i18n::messages! { struct KeptMsg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }
    let runs = Runs::default();
    let one = App::new(Routes::from(kept_routes(&runs))).router();
    for (asked, ran) in [
        (("host", "localhost"), 1),
        (("host", "127.0.0.1"), 2),
        (("host", "localhost"), 2),
        (("accept-language", "fr"), 3),
        (("accept-language", "de"), 3),
    ] {
        fetch(&one, "GET", "/", &[asked]).await;
        assert_eq!(runs.count(), ran, "{asked:?}: one language, so the header is not read");
    }

    let runs = Runs::default();
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        async move {
            let lang = req.lang();
            Public::new(Duration::from_secs(60), req.test_page_for("Lang", html! { <p>"in "{lang}</p> }))
        }
    };
    let two = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).messages::<KeptMsg>().router();
    for (asked, lang, ran) in [("fr", "fr", 1), ("en", "en", 2), ("fr", "fr", 2), ("en", "en", 2), ("fr-CA, en;q=0.5", "fr", 3)] {
        let (_, headers, body) = fetch(&two, "GET", "/", &[("accept-language", asked)]).await;
        assert_eq!(headers[header::VARY], "corten, accept, accept-language");
        assert!(String::from_utf8_lossy(&body).contains(&format!("<p>in {lang}</p>")), "{asked}");
        assert_eq!(runs.count(), ran, "{asked}");
    }
    let (_, _, body) = fetch(&two, "GET", "/", &[]).await;
    assert!(String::from_utf8_lossy(&body).contains("<p>in en</p>") && runs.count() == 4, "none asked for is its own");
    // More ways of asking than a URL has copies for: each new one takes the oldest's place.
    let asked = |n: usize| format!("en, x-{n};q=0.1");
    for n in 0..=8 {
        fetch(&two, "GET", "/", &[("accept-language", &asked(n))]).await;
    }
    assert_eq!(runs.count(), 13);
    fetch(&two, "GET", "/", &[("accept-language", &asked(8))]).await;
    assert_eq!(runs.count(), 13, "the newest is kept");
    fetch(&two, "GET", "/", &[("accept-language", &asked(0))]).await;
    assert_eq!(runs.count(), 14, "the oldest went");

    // Messages read with no `App::messages`: the page is in the language asked for, and its
    // `Vary` says so, so it is kept for each.
    let runs = Runs::default();
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        async move {
            let t: KeptMsg = req.t();
            let listings = t.item_listings().to_string();
            Public::new(Duration::from_secs(60), req.test_page_for("Words", html! { <p>{listings}</p> }))
        }
    };
    let bare = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).router();
    for (asked, word, ran) in [("fr", "Annonces", 1), ("en", "Listings", 2), ("fr", "Annonces", 2), ("en", "Listings", 2)] {
        let (_, _, body) = fetch(&bare, "GET", "/", &[("accept-language", asked)]).await;
        assert!(String::from_utf8_lossy(&body).contains(word), "{asked}");
        assert_eq!(runs.count(), ran, "{asked}");
    }
}

/// An `Accept-Language` a page does not vary on is neither held with it nor counted against its
/// share of the bound, however long: with the least bound whose share holds the page asked for
/// with none, it is kept when asked for with a long one too. A page that varies on the header is
/// kept for it, and there the header counts: the long one takes it over that share.
#[tokio::test]
async fn an_accept_language_a_page_does_not_vary_on_does_not_count_against_it() {
    crate::i18n::messages! { struct LongMsg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }
    /// Whether the page at `/` is kept, asked for twice with `language` (none when empty).
    async fn kept(router: Router, language: &str) -> bool {
        let asked: &[(&'static str, &str)] = if language.is_empty() { &[] } else { &[("accept-language", language)] };
        fetch(&router, "GET", "/", asked).await;
        fetch(&router, "GET", "/", asked).await.1.contains_key(header::AGE)
    }
    /// The least bound whose share (an eighth) holds the page asked for with no `Accept-Language`.
    async fn least(app: impl Fn(usize) -> Router) -> usize {
        let (mut low, mut high) = (0, 1 << 16);
        assert!(kept(app(high * 8), "").await, "kept under a bound of {}", high * 8);
        while low + 1 < high {
            let mid = (low + high) / 2;
            if kept(app(mid * 8), "").await {
                high = mid;
            } else {
                low = mid;
            }
        }
        high * 8
    }
    // A browser's list is short; one this long is what a client can send.
    let long = format!("en, {}", (0..80).map(|n| format!("x-{n:02};q=0.1")).collect::<Vec<_>>().join(", "));
    let one = |bound| App::new(Routes::from(kept_routes(&Runs::default()))).kept_answers(bound).router();
    let bound = least(one).await;
    assert!(kept(one(bound), &long).await, "a page that does not vary on the header, under a bound of {bound}");

    let page = |req: Req| async move {
        let lang = req.lang();
        Public::new(Duration::from_secs(60), req.test_page_for("Lang", html! { <p>"in "{lang}</p> }))
    };
    let two = |bound| {
        App::new(Routes::from(Table::new().route("/", crate::route::get(page).0)))
            .messages::<LongMsg>()
            .kept_answers(bound)
            .router()
    };
    let bound = least(two).await;
    assert!(!kept(two(bound), &long).await, "a page that varies on the header is kept with it, and it counts");
    assert!(kept(two(bound + long.len() * 8), &long).await, "and kept with the room for it");
}

/// A kept copy's URL counts once against its share of the bound: for the same page asked for at
/// two URLs whose queries differ by `n` bytes, the least bound that keeps it differs by `n` bytes
/// of its share (an eighth), `8 * n`. A URL counted twice, by the entry and by the table, would
/// make it `16 * n`.
#[tokio::test]
async fn a_kept_url_counts_once_against_its_share_of_the_bound() {
    /// Whether the page at `at` is kept under `bound`, asked for twice.
    async fn kept(bound: usize, at: &str) -> bool {
        let router = App::new(Routes::from(kept_routes(&Runs::default()))).kept_answers(bound).router();
        fetch(&router, "GET", at, &[]).await;
        fetch(&router, "GET", at, &[]).await.1.contains_key(header::AGE)
    }
    /// The least bound, a multiple of its share's eight, that keeps the page at `at`.
    async fn least(at: &str) -> usize {
        let (mut low, mut high) = (0, 1 << 16);
        assert!(kept(high * 8, at).await, "kept at {at} under a bound of {}", high * 8);
        while low + 1 < high {
            let mid = (low + high) / 2;
            if kept(mid * 8, at).await {
                high = mid;
            } else {
                low = mid;
            }
        }
        high * 8
    }
    let short = least("/?q=a").await;
    for n in [1, 37, 300] {
        let at = format!("/?q=a{}", "b".repeat(n));
        assert_eq!(least(&at).await - short, 8 * n, "a query {n} bytes longer");
    }
}

/// Messages read with no `App::messages` are in the language `Accept-Language` asks for, so the
/// answer's `Vary` names the header, for a cache in front as for the app's own: in the document
/// and in a navigation's swap, and on the kept copy. A page of the same app that reads none does
/// not vary on it.
#[tokio::test]
async fn a_page_that_draws_messages_without_app_messages_varies_on_accept_language() {
    let minute = Duration::from_secs(60);
    let words = move |req: Req| async move {
        let t: WordsMsg = req.t();
        let listings = t.item_listings().to_string();
        Public::new(minute, req.test_page_for("Words", html! { <p>{listings}</p> }))
    };
    let plain = move |req: Req| async move { Public::new(minute, req.test_page_for("Plain", html! { <p>"plain"</p> })) };
    let routes = Table::new().route("/words", crate::route::get(words).0).route("/plain", crate::route::get(plain).0);
    let router = App::new(Routes::from(routes)).router();
    for mode in [None, Some("nav")] {
        for (asked, word) in [("fr", "Annonces"), ("en", "Listings"), ("fr", "Annonces")] {
            let mut sent = vec![("accept-language", asked)];
            sent.extend(mode.map(|mode| ("corten", mode)));
            let (status, headers, body) = fetch(&router, "GET", "/words", &sent).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(headers.contains_key("corten-page"), mode.is_some(), "{mode:?}: swapped in by the runtime");
            assert!(String::from_utf8_lossy(&body).contains(word), "{mode:?} {asked}");
            let vary = vary_names(&headers);
            assert!(vary.iter().any(|name| name == "accept-language"), "{mode:?} {asked}: {vary:?}");
        }
        let mut sent = vec![("accept-language", "fr")];
        sent.extend(mode.map(|mode| ("corten", mode)));
        let (_, headers, _) = fetch(&router, "GET", "/plain", &sent).await;
        let vary = vary_names(&headers);
        assert!(!vary.iter().any(|name| name == "accept-language"), "{mode:?}: {vary:?}");
    }
    let (_, kept, _) = fetch(&router, "GET", "/words", &[("accept-language", "fr")]).await;
    assert!(kept.contains_key(header::AGE), "the kept copy");
    assert!(vary_names(&kept).iter().any(|name| name == "accept-language"), "{kept:?}");
}

/// A handler that reads its messages after it built its page (here, to choose which of two to
/// give) still answers in the language asked for: the dependency is settled when its answer is
/// finished, so the kept copy is keyed on `Accept-Language` and its `Vary` names it on the wire.
#[tokio::test]
async fn a_late_message_read_is_kept_and_sent_for_its_language() {
    let runs = Runs::default();
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        async move {
            let english = req.test_page_for("Words", html! { <p>"Listings"</p> });
            let french = req.test_page_for("Words", html! { <p>"Annonces"</p> });
            // Negotiated only now, after both pages set their headers.
            let t: WordsMsg = req.t();
            let page = if t.item_listings() == "Annonces" { french } else { english };
            Public::new(Duration::from_secs(60), page)
        }
    };
    let router = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).router();
    let mut sent = Vec::new();
    for (asked, word, ran) in [("fr", "Annonces", 1), ("en", "Listings", 2), ("fr", "Annonces", 2), ("en", "Listings", 2)] {
        let (status, headers, body) = fetch(&router, "GET", "/", &[("accept-language", asked)]).await;
        assert_eq!(status, StatusCode::OK);
        assert!(String::from_utf8_lossy(&body).contains(word), "{asked}: {}", String::from_utf8_lossy(&body));
        assert_eq!(runs.count(), ran, "{asked}");
        sent.push(headers);
    }
    // And a cache in front is told, on the answer made and on the kept copy given, beside the
    // fields the page named itself.
    for headers in sent {
        let vary = vary_names(&headers);
        for name in ["corten", "accept", "accept-language"] {
            assert!(vary.iter().any(|named| named == name), "{name}: {vary:?}");
        }
    }
}

/// A middleware that puts its own `Vary` on the answer after `next`, without reading messages,
/// does not take the language away from a kept page: the kept copy says it was made for its
/// `Accept-Language`, so the last stage names the header again, on the hit as on the miss. A
/// language not kept yet is made for itself.
#[tokio::test]
async fn a_kept_page_names_its_language_after_a_middleware_replaced_vary() {
    struct Replaces;

    impl crate::Middleware for Replaces {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let mut res = next.run(req).await;
            res.headers_mut().insert(header::VARY, HeaderValue::from_static("corten, accept"));
            res
        }
    }

    let runs = Runs::default();
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        async move {
            let t: WordsMsg = req.t();
            let listings = t.item_listings().to_string();
            Public::new(Duration::from_secs(60), req.test_page_for("Words", html! { <p>{listings}</p> }))
        }
    };
    let router = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).middleware(Replaces).router();
    for (asked, word, ran, hit) in [("fr", "Annonces", 1, false), ("fr", "Annonces", 1, true), ("en", "Listings", 2, false)] {
        let (status, headers, body) = fetch(&router, "GET", "/", &[("accept-language", asked)]).await;
        assert_eq!(status, StatusCode::OK);
        assert!(String::from_utf8_lossy(&body).contains(word), "{asked}: {}", String::from_utf8_lossy(&body));
        assert_eq!((runs.count(), headers.contains_key(header::AGE)), (ran, hit), "{asked}: {headers:?}");
        names_once(&headers, &["corten", "accept", "accept-language"], &format!("{asked}, kept {hit}"));
    }
}

/// A middleware that reads messages after `next` makes the answer depend on the language, on the
/// kept page given in the handler's place as on the one made, though the page itself is one for
/// every language: its `Vary` names `Accept-Language` once, beside the page's own fields.
#[tokio::test]
async fn a_middleware_that_reads_messages_after_next_names_the_language_on_a_kept_page() {
    struct Labels;

    impl crate::Middleware for Labels {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            use crate::extract::FromRequestParts;
            let (mut parts, body) = req.into_parts();
            let words = Req::from_request_parts(&mut parts, &()).await.unwrap();
            let mut res = next.run(Request::from_parts(parts, body)).await;
            let t: WordsMsg = words.t();
            res.headers_mut().insert("x-listings", HeaderValue::from_str(t.item_listings()).unwrap());
            res
        }
    }

    let runs = Runs::default();
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        async move { Public::new(Duration::from_secs(60), req.test_page_for("Plain", html! { <p>"plain"</p> })) }
    };
    let router = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).middleware(Labels).router();
    for (asked, word, hit) in [("fr", "Annonces", false), ("fr", "Annonces", true), ("en", "Listings", true)] {
        let (status, headers, _) = fetch(&router, "GET", "/", &[("accept-language", asked)]).await;
        assert_eq!((status, runs.count(), headers.contains_key(header::AGE)), (StatusCode::OK, 1, hit), "{asked}: {headers:?}");
        assert_eq!(headers["x-listings"], word);
        names_once(&headers, &["corten", "accept", "accept-language"], &format!("{asked}, kept {hit}"));
    }
}

/// A page that read its messages after it was built, asked for with `HEAD` and revalidated with
/// the tag it was given (here from its kept copy), names `Accept-Language` on each: a `HEAD`
/// has its `GET`'s headers and a `304` varies as its `200`.
#[tokio::test]
async fn a_localized_head_and_its_304_name_accept_language() {
    let page = |req: Req| async move { Public::new(Duration::from_secs(60), late_words(&req)) };
    let router = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).router();
    let french = ("accept-language", "fr");
    // A tag the page does not have, so the answer is tagged without being compressed.
    let (status, got, body) = fetch(&router, "GET", "/", &[french, ("if-none-match", "\"other\"")]).await;
    assert!(status == StatusCode::OK && String::from_utf8_lossy(&body).contains("Annonces"), "{got:?}");
    let tag = got[header::ETAG].to_str().unwrap().to_string();
    let (status, head, body) = fetch(&router, "HEAD", "/", &[french]).await;
    assert_eq!((status, body.len()), (StatusCode::OK, 0), "{head:?}");
    let named = [french, ("if-none-match", &tag)];
    let (status, revalidated, body) = fetch(&router, "HEAD", "/", &named).await;
    assert_eq!((status, body.len()), (StatusCode::NOT_MODIFIED, 0), "{revalidated:?}");
    assert!(revalidated.contains_key(header::AGE), "revalidated against the kept copy: {revalidated:?}");
    assert_eq!(head[header::ETAG], tag);
    assert!(head.contains_key(header::AGE));
    let (status, mut same, body) = fetch(&router, "GET", "/", &named).await;
    assert_eq!((status, body.len()), (StatusCode::NOT_MODIFIED, 0));
    same.insert(header::AGE, revalidated[header::AGE].clone());
    assert_eq!(same, revalidated);
    for (case, headers) in [("GET", &got), ("HEAD", &head), ("304", &revalidated)] {
        names_once(headers, &["corten", "accept", "accept-language"], case);
    }
}

/// `accept-language` is added once, on a line of its own, beside the `Vary` lines the answer
/// already has, and not at all when one of them names it in another case or padded with spaces
/// and tabs among other names. A `Vary: *` is left as it is. A patch and a streamed answer that
/// negotiated their messages before answering name it too.
#[tokio::test]
async fn the_language_is_named_once_beside_the_answer_s_own_vary() {
    let with = |extra: &'static str| {
        move |req: Req| async move {
            let page: HtmlResult = late_words(&req).map(|mut page| {
                page.headers_mut().append(header::VARY, HeaderValue::from_static(extra));
                page
            });
            page
        }
    };
    let patch = |req: Req| async move {
        let t: WordsMsg = req.t();
        let listings = t.item_listings().to_string();
        let patched: HtmlResult = req.action().ok_or_else(crate::Error::not_found)?.patch(html! { <p id={MsgId}>{listings}</p> });
        patched
    };
    let stream = |req: Req| async move {
        let t: WordsMsg = req.t();
        let chunk = Ok::<_, std::convert::Infallible>(bytes::Bytes::from(format!("<p>{}</p>", t.item_listings())));
        ([(header::CONTENT_TYPE, "text/html")], Body::from_stream(futures_util::stream::iter([chunk])))
    };
    let star = |req: Req| async move {
        let page: HtmlResult = late_words(&req).map(|mut page| {
            page.headers_mut().insert(header::VARY, HeaderValue::from_static("*"));
            page
        });
        page
    };
    let routes = Table::new()
        .route("/tenant", crate::route::get(with("X-Tenant")).0)
        .route("/mixed", crate::route::get(with("Accept-Language")).0)
        .route("/padded", crate::route::get(with("X-Tenant , \tAccept-LANGUAGE\t ")).0)
        .route("/star", get(star))
        .route("/patch", get(patch))
        .route("/stream", get(stream));
    let router = App::new(Routes::from(routes)).router();
    for (uri, mode, lines) in [
        ("/tenant", None, &["corten, accept", "X-Tenant", "accept-language"][..]),
        ("/mixed", None, &["corten, accept", "Accept-Language"][..]),
        ("/padded", None, &["corten, accept", "X-Tenant , \tAccept-LANGUAGE\t "][..]),
        ("/patch", Some("action"), &[][..]),
        ("/stream", None, &[][..]),
    ] {
        let mut sent = vec![("accept-language", "fr")];
        sent.extend(mode.map(|mode| ("corten", mode)));
        let (status, headers, body) = fetch(&router, "GET", uri, &sent).await;
        assert!(status == StatusCode::OK && String::from_utf8_lossy(&body).contains("Annonces"), "{uri}: {headers:?}");
        let had: Vec<_> = headers.get_all(header::VARY).iter().map(|line| line.to_str().unwrap()).collect();
        assert_eq!(&had[..lines.len()], lines, "{uri}");
        names_once(&headers, &["accept-language"], uri);
    }
    // A negotiated answer that varies on everything says nothing more.
    let (status, headers, body) = fetch(&router, "GET", "/star", &[("accept-language", "fr")]).await;
    assert!(status == StatusCode::OK && String::from_utf8_lossy(&body).contains("Annonces"), "{headers:?}");
    let had: Vec<_> = headers.get_all(header::VARY).iter().map(|line| line.to_str().unwrap()).collect();
    assert_eq!(had, ["*"]);
}

/// A `Public` page that read its messages before it was built names the language on its own first
/// line, which is left as it is; a line the page added after it (`X-Tenant`) still reaches the
/// wire, and keeps the page from being kept, since its key does not cover the app's header.
#[tokio::test]
async fn a_later_vary_line_after_the_page_s_own_survives_and_is_not_kept() {
    let runs = Runs::default();
    let counted = runs.clone();
    let page = move |req: Req| {
        counted.ran();
        async move {
            let t: WordsMsg = req.t();
            let listings = t.item_listings().to_string();
            let page = req.test_page_for("Words", html! { <p>{listings}</p> }).map(|mut page| {
                page.headers_mut().append(header::VARY, HeaderValue::from_static("X-Tenant"));
                page
            });
            Public::new(Duration::from_secs(60), page)
        }
    };
    let router = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).router();
    for (ran, method) in [(1, "GET"), (2, "HEAD"), (3, "GET")] {
        let (status, headers, body) = fetch(&router, method, "/", &[("accept-language", "fr")]).await;
        assert_eq!(status, StatusCode::OK);
        if method == "GET" {
            assert!(String::from_utf8_lossy(&body).contains("Annonces"), "{headers:?}");
        } else {
            assert!(body.is_empty());
        }
        assert_eq!((runs.count(), headers.contains_key(header::AGE)), (ran, false), "{headers:?}");
        let had: Vec<_> = headers.get_all(header::VARY).iter().map(|line| line.to_str().unwrap()).collect();
        assert_eq!(&had[..2], ["corten, accept, accept-language", "X-Tenant"], "run {ran}");
        names_once(&headers, &["corten", "accept", "accept-language", "x-tenant"], &format!("run {ran}"));
    }
}

/// The same constant error page with and without a caller extractor. Neither puts visitor data
/// in the answer; only one reads who the page is for.
fn denied_page_app(read_caller: bool) -> Router {
    let routes = Table::new().route("/", get(|| async { "home" }).post(|| async { "saved" }));
    let app = App::new(Routes::from(routes)).api(|routes| api_module::api(routes, 100));
    let page = |req: Req| req.test_page("Denied", html! { <p>"Write declined."</p> });
    if read_caller {
        app.error_page(move |_: Failure, req: Req, _: Option<crate::Caller<Viewer>>| async move { page(req) }, ()).router()
    } else {
        app.error_page(move |_: Failure, req: Req| async move { page(req) }, ()).router()
    }
}

async fn denied_write(router: &Router, path: &str, accept: &'static str) -> Response {
    let req = Request::post(path).header("sec-fetch-site", "cross-site").header(header::ACCEPT, accept);
    router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap()
}

#[tokio::test]
async fn a_refused_write_marks_only_the_error_page_that_read_the_caller() {
    for read_caller in [false, true] {
        let router = denied_page_app(read_caller);
        for (path, accept, html) in
            [("/", "text/html", true), ("/", "application/json", false), ("/v1/items/7", "text/html", false)]
        {
            let (parts, body) = denied_write(&router, path, accept).await.into_parts();
            let body = body.collect().await.unwrap().to_bytes();
            assert_eq!(parts.status, StatusCode::FORBIDDEN);
            assert_eq!(String::from_utf8_lossy(&body).contains("Write declined."), html);
            assert_eq!(parts.headers[header::CACHE_CONTROL], "private, no-cache");
            assert!(CDN_OVERRIDES.iter().all(|name| !parts.headers.contains_key(*name)));
            assert!(parts.extensions.get::<crate::cache::Unshared>().is_some());
            assert_eq!(parts.extensions.get::<crate::cache::Personal>().is_some(), read_caller && html, "{path} {accept}");
        }
    }
}

#[derive(Clone, Hash)]
struct ThrottledCaller;

impl<S: Sync> crate::Identify<S> for ThrottledCaller {
    async fn identify(_: &http::request::Parts, _: &S) -> Result<Self, crate::Refused> {
        Err(throttled())
    }
}

fn throttled() -> crate::Refused {
    crate::Refused::too_many(std::time::Duration::from_secs(2))
}

fn throttled_app(read_caller: bool) -> Router {
    let routes = if read_caller {
        Table::new().route("/", get(async |_: Caller<ThrottledCaller>| -> StatusCode { unreachable!("the caller is refused") }))
    } else {
        Table::new().route("/", get(|| async { throttled() }))
    };
    App::new(Routes::from(routes)).kept_answers(0).router()
}

async fn throttled_answer(router: &Router) -> http::response::Parts {
    let req = Request::get("/").header(header::ACCEPT, "text/html").body(Body::empty()).unwrap();
    let (parts, body) = router.clone().oneshot(req).await.unwrap().into_parts();
    // The HTML error page has a Content-Type and keeps Retry-After, so it takes the full stages
    // rather than the one-pass shortcut (which accepts at most one header).
    assert_eq!(parts.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(parts.headers[header::RETRY_AFTER], "2");
    assert_eq!(parts.headers[header::CACHE_CONTROL], "private, no-cache");
    assert!(parts.headers[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/html"));
    let body = body.collect().await.unwrap().to_bytes();
    assert!(std::str::from_utf8(&body).unwrap().contains("Too many requests"));
    parts
}

#[tokio::test]
async fn a_staged_refusal_keeps_the_mark_only_if_the_request_read_a_caller() {
    for read_caller in [false, true] {
        let parts = throttled_answer(&throttled_app(read_caller)).await;
        assert!(CDN_OVERRIDES.iter().all(|name| !parts.headers.contains_key(*name)));
        assert!(parts.extensions.get::<crate::cache::Unshared>().is_some());
        assert_eq!(parts.extensions.get::<crate::cache::Personal>().is_some(), read_caller);
    }
}

/// A cross-site write refused with the app's error page, which reads its messages after it built
/// its page, names `Accept-Language` as any other answer does.
#[tokio::test]
async fn a_refused_write_s_error_page_names_the_language_it_read_late() {
    async fn late_error_page(_: Failure, req: Req) -> HtmlResult {
        late_words(&req)
    }
    let routes = Table::new().route(
        "/",
        get(|req: Req| async move { req.test_page("Home", html! { <p>"home"</p> }) }).post(|| async { StatusCode::OK }),
    );
    let router = App::new(Routes::from(routes)).error_page(late_error_page, ()).router();
    for (asked, word) in [("fr", "Annonces"), ("en", "Listings")] {
        let sent = [
            ("origin", "https://evil.example"),
            ("sec-fetch-site", "cross-site"),
            ("accept", "text/html"),
            ("accept-language", asked),
        ];
        let (status, headers, body) = fetch(&router, "POST", "/", &sent).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert!(String::from_utf8_lossy(&body).contains(word), "{asked}: {}", String::from_utf8_lossy(&body));
        names_once(&headers, &["corten", "accept", "accept-language"], asked);
    }
}

/// Both pages built before the messages are read, then the one in the language asked for.
fn late_words<For>(req: &Req) -> crate::Result<HtmlResponse<For>> {
    let english = req.test_page_for("Words", html! { <p>"Listings"</p> });
    let french = req.test_page_for("Words", html! { <p>"Annonces"</p> });
    let t: WordsMsg = req.t();
    if t.item_listings() == "Annonces" {
        french
    } else {
        english
    }
}

/// Each of `names` is on the answer's `Vary` exactly once, in any case, over all its lines.
fn names_once(headers: &HeaderMap, names: &[&str], case: &str) {
    let vary = vary_names(headers);
    for name in names {
        assert_eq!(vary.iter().filter(|named| named.as_str() == *name).count(), 1, "{case} {name}: {vary:?}");
    }
}

/// Answers other than a `Public` page that negotiate their messages from `Accept-Language` in an
/// app without `App::messages` say so too: the error page, a page drawn with a notice it was sent
/// back, and a redirect chosen by the language (which says so with `App::messages` as well).
#[tokio::test]
async fn other_answers_that_negotiate_messages_vary_on_accept_language() {
    let noticed = |req: Req| async move {
        let notice = req.notice();
        let t: WordsMsg = req.t();
        let listings = t.item_listings().to_string();
        req.test_page("Done", html! { <p>{notice}" "{listings}</p> })
    };
    let go = |req: Req| async move {
        let t: WordsMsg = req.t();
        let moved: HtmlResult = if t.item_listings() == "Annonces" { req.moved(&FrenchWords) } else { req.moved(&EnglishWords) };
        moved
    };
    let routes = Table::new().route("/done", get(noticed)).route("/go", get(go));
    let router = App::new(Routes::from(routes)).error_page(words_error_page, ()).router();

    let (status, headers, body) = fetch(&router, "GET", "/nope", &[("accept-language", "fr")]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(String::from_utf8_lossy(&body).contains("Annonces"), "the error page in French");
    assert!(vary_names(&headers).iter().any(|name| name == "accept-language"), "{headers:?}");

    let sent = [("accept-language", "fr"), ("corten-notice", "p=%2Fdone&m=Saved"), ("sec-fetch-site", "same-origin")];
    let (_, headers, body) = fetch(&router, "GET", "/done", &sent).await;
    assert!(String::from_utf8_lossy(&body).contains("<p>Saved Annonces</p>"), "{}", String::from_utf8_lossy(&body));
    let vary = vary_names(&headers);
    for name in ["corten", "accept", "accept-language", "corten-notice"] {
        assert!(vary.iter().any(|named| named == name), "{name}: {vary:?}");
    }

    // With `App::messages` as without: a redirect is not a page, so nothing else names it.
    let with = App::new(Routes::from(Table::new().route("/go", get(go)))).messages::<WordsMsg>().router();
    for router in [&router, &with] {
        for (asked, to) in [("fr", "/fr/words"), ("en", "/en/words")] {
            let (status, headers, _) = fetch(router, "GET", "/go", &[("accept-language", asked)]).await;
            assert_eq!((status, headers[header::LOCATION].to_str().unwrap()), (StatusCode::MOVED_PERMANENTLY, to));
            let vary = vary_names(&headers);
            assert!(vary.iter().any(|name| name == "corten") && vary.iter().any(|name| name == "accept-language"), "{vary:?}");
        }
    }
}

/// A screen's JSON for a data client, and a `Public` JSON answer of an `App::api` mount, name
/// `Accept-Language` when they read messages in its language, with `App::messages` or without.
#[cfg(feature = "json")]
#[tokio::test]
async fn json_that_negotiates_messages_varies_on_accept_language() {
    let routes = || Table::new().route("/screen", get(words_screen));
    let bare = App::new(Routes::from(routes())).api(words_api::api).router();
    let with = App::new(Routes::from(routes())).messages::<WordsMsg>().api(words_api::api).router();
    for router in [&bare, &with] {
        for (asked, word) in [("fr", "Annonces"), ("en", "Listings")] {
            let sent = [("accept-language", asked), ("accept", "application/json")];
            let (status, headers, body) = fetch(router, "GET", "/screen", &sent).await;
            assert_eq!((status, headers[header::CONTENT_TYPE].to_str().unwrap()), (StatusCode::OK, "application/json"));
            assert_eq!(body, format!(r#"{{"title":"Words","data":{{"listings":"{word}"}}}}"#));
            assert!(vary_names(&headers).iter().any(|name| name == "accept-language"), "{headers:?}");

            let (status, headers, body) = fetch(router, "GET", "/words-api/listings", &[("accept-language", asked)]).await;
            assert_eq!((status, body), (StatusCode::OK, bytes::Bytes::from(format!(r#""{word}""#))));
            assert!(headers[header::CACHE_CONTROL].to_str().unwrap().starts_with("public"), "{headers:?}");
            assert!(vary_names(&headers).iter().any(|name| name == "accept-language"), "{asked}: {headers:?}");
        }
    }
}

/// The names an answer's `Vary` lines list, lowercased.
fn vary_names(headers: &HeaderMap) -> Vec<String> {
    headers
        .get_all(header::VARY)
        .iter()
        .flat_map(|line| line.to_str().unwrap().split(',').map(|name| name.trim().to_ascii_lowercase()).collect::<Vec<_>>())
        .collect()
}

crate::i18n::messages! { struct WordsMsg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }

/// Where a redirect chosen by the language goes.
#[derive(crate::Route)]
#[route("/fr/words")]
struct FrenchWords;

#[derive(crate::Route)]
#[route("/en/words")]
struct EnglishWords;

/// An error page in the language asked for.
async fn words_error_page(_: Failure, req: Req) -> HtmlResult {
    let t: WordsMsg = req.t();
    let listings = t.item_listings().to_string();
    req.test_page("Missing", html! { <p>{listings}</p> })
}

#[cfg(feature = "json")]
#[derive(crate::json::ToJson)]
struct ShownWords {
    listings: String,
}

/// A screen whose data is in the language asked for.
#[cfg(feature = "json")]
async fn words_screen(req: Req) -> HtmlResult<crate::Screen<ShownWords>> {
    let t: WordsMsg = req.t();
    let shown = ShownWords { listings: t.item_listings().to_string() };
    let main = shown.listings.clone();
    let doc = html! {
        <html>
            <head>
                <title>"Words"</title>
                <Corten />
            </head>
            <body><main>{main}</main></body>
        </html>
    };
    req.screen(&shown, doc)
}

/// A `Public` JSON answer in the language asked for.
#[cfg(feature = "json")]
#[crate::routes(api = WordsApi)]
mod words_api {
    #[route("/words-api")]
    pub struct WordsApi;

    #[route("/words-api/listings", get = api_listings)]
    pub struct ApiListings;
}

#[cfg(feature = "json")]
async fn api_listings(req: Req) -> Public<crate::JsonResult<String>> {
    let t: WordsMsg = req.t();
    let listings: crate::JsonResult<String> = Ok(crate::Json(t.item_listings().to_string()));
    Public::new(Duration::from_secs(60), listings)
}
/// A page whose styles come from data has a style block its `Content-Security-Policy` allows by
/// hash: the kept page is sent with the same policy, so the block still applies.
#[tokio::test]
async fn a_kept_page_keeps_the_hash_its_policy_allows_its_style_block_by() {
    let page = |req: Req| async move {
        Public::new(Duration::from_secs(60), req.test_page_for("Meters", html! { <TestMeter used={42.5} /> }))
    };
    let router = App::new(Routes::from(Table::new().route("/", crate::route::get(page).0))).components(&[TestMeter]).router();
    let (_, first, body) = fetch(&router, "GET", "/", &[]).await;
    let (_, again, same) = fetch(&router, "GET", "/", &[]).await;
    let policy = first[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    let styles = policy.split(';').find(|part| part.trim_start().starts_with("style-src")).expect("style-src");
    assert!(styles.contains("'sha256-"), "the block's hash: {policy}");
    assert!(again.contains_key(header::AGE) && same == body, "the kept page");
    assert_eq!(again[header::CONTENT_SECURITY_POLICY], policy);
}

// ---- The whole bodies the app keeps: JSON, text and files ----

#[tokio::test]
async fn a_kept_body_reads_accept_as_the_handler_receives_it() {
    struct Rewrite;
    impl crate::Middleware for Rewrite {
        async fn call(&self, mut req: Request, next: impl crate::middleware::Next) -> Response {
            if let Some(accept) = req.headers_mut().remove("x-test-accept") {
                req.headers_mut().insert(header::ACCEPT, accept);
            }
            next.run(req).await
        }
    }
    for rewrite in [false, true] {
        let runs = Runs::default();
        let ran = runs.clone();
        let body = move |req: Req| {
            ran.ran();
            async move {
                let text = if req.mode == crate::Mode::Data { "data" } else { "page" };
                Public::new(Duration::from_secs(60), text.repeat(256))
            }
        };
        let app = App::new(Routes::from(Table::new().route("/", crate::route::get(body).0)));
        let router = if rewrite { app.middleware(Rewrite).router() } else { app.router() };
        for (accept, expected) in [("text/html", "page"), ("application/json", "data")] {
            let headers =
                if rewrite { vec![("accept", "text/html"), ("x-test-accept", accept)] } else { vec![("accept", accept)] };
            let (status, first, body) = fetch(&router, "GET", "/", &headers).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(body.as_ref(), expected.repeat(256).as_bytes());
            assert!(!first.contains_key(header::AGE));
            let (hit_status, mut hit, kept) = fetch(&router, "GET", "/", &headers).await;
            assert_eq!(hit.remove(header::AGE).unwrap(), "0");
            assert_eq!((hit_status, hit, kept), (status, first, body));
        }
        assert_eq!(runs.count(), 2);
        if !rewrite {
            // An endpoint mark carried on a forwarded request suppresses the stages' mode,
            // not the store's Accept key. This is still the already kept data representation.
            let mut req = Request::get("/").header(header::ACCEPT, "application/json").body(Body::empty()).unwrap();
            req.extensions_mut().insert(crate::upgrade::TunnelRoute::Selected);
            let hit = router.oneshot(req).await.unwrap();
            assert!(hit.headers().contains_key(header::AGE));
            assert_eq!(hit.into_body().collect().await.unwrap().to_bytes(), "data".repeat(256));
        }
    }
}

/// Which answers may be kept as a whole body is known when the app compiles: JSON, text and a
/// file, in a `Result` or not. A page is kept as a page, and a relay or a status is its
/// handler's for every request.
#[test]
fn an_answer_s_type_says_whether_its_body_is_kept() {
    use crate::answer::Answer;
    fn whole<A: Answer>() -> bool {
        A::WHOLE.0
    }
    assert!(whole::<String>() && whole::<&'static str>() && whole::<crate::Result<String>>());
    assert!(whole::<Public<String>>() && whole::<Public<crate::Result<&'static str>>>());
    #[cfg(feature = "json")]
    assert!(whole::<Json<u32>>() && whole::<JsonResult<u32>>() && whole::<Public<JsonResult<u32>>>());
    assert!(whole::<Media>() && whole::<crate::Result<Media>>() && whole::<Public<crate::Result<Media>>>());
    assert!(
        whole::<crate::seo::File>() && whole::<Public<crate::seo::File>>() && whole::<crate::Result<Public<crate::seo::File>>>()
    );
    assert!(!whole::<StatusCode>() && !whole::<NoStore<Media>>());
    assert!(!whole::<crate::Relay>() && !whole::<HtmlResult>() && !whole::<Public<HtmlResult>>());
    assert!(!whole::<NoStore<String>>(), "an answer no cache may store");
    // Bytes the app holds keep their own compressed forms where the build compresses, and are
    // left to their handler in every build.
    #[cfg(feature = "json")]
    assert!(!whole::<Json<crate::json::Raw>>());
}

#[cfg(all(feature = "json", feature = "compress-rust"))]
#[tokio::test]
async fn public_json_sends_one_cookie_and_encoding_vary_line_even_on_a_304() {
    for keep in [false, true] {
        let items = || async { Public::new(Duration::from_secs(60), Ok::<_, JsonError>(Json("item ".repeat(300)))) };
        let routes = Routes::from(Table::new().route("/items", crate::route::get(items).0));
        let app = App::new(routes);
        let router = if keep { app } else { app.kept_answers(0) }.router();
        // zstd where the build has it, gzip without it (`compress-rust` alone).
        let coding = if cfg!(feature = "compress") { "zstd" } else { "gzip" };
        let offer = ("accept-encoding", coding);
        let (status, plain, _) = fetch(&router, "GET", "/items", &[("accept-encoding", "identity")]).await;
        assert_eq!(status, StatusCode::OK);
        assert!(!plain.contains_key(header::CONTENT_ENCODING));
        assert!(!plain.contains_key(header::AGE));
        let (status, coded, _) = fetch(&router, "GET", "/items", &[offer]).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(coded[header::CONTENT_ENCODING], coding);
        assert_eq!(coded.contains_key(header::AGE), keep);
        let tag = coded[header::ETAG].to_str().unwrap();
        let (status, unchanged, body) = fetch(&router, "GET", "/items", &[offer, ("if-none-match", tag)]).await;
        assert_eq!(status, StatusCode::NOT_MODIFIED);
        assert!(body.is_empty());
        assert_eq!(unchanged.contains_key(header::AGE), keep);
        for headers in [&plain, &coded, &unchanged] {
            assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=60");
            let mut lines = headers.get_all(header::VARY).iter();
            assert_eq!(lines.next().unwrap(), "cookie, accept-encoding", "keep={keep}");
            assert!(lines.next().is_none(), "keep={keep}");
        }
    }
}

/// A `Public` JSON answer and a `Public` text answer are made once for their lifetime, as a
/// page is: the next request that shows nothing about who asks gets the same bytes with their
/// age, with the tag and the coded bytes made once, and a write to the path drops them. A
/// request that asks for JSON first is kept too, apart: its handler can read which client asked.
/// Each body here is 1,024 bytes or more, which is what is kept.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_public_json_or_text_answer_is_kept_and_given_again() {
    let minute = Duration::from_secs(60);
    let (runs, texts, modes) = (Runs::default(), Runs::default(), Runs::default());
    let (ran, text_ran, mode_ran) = (runs.clone(), texts.clone(), modes.clone());
    let items = move || {
        ran.ran();
        async move { Public::new(minute, Ok::<_, JsonError>(Json(vec!["kept".repeat(300)]))) }
    };
    let text = move || {
        text_ran.ran();
        async move { Public::new(minute, "kept ".repeat(400)) }
    };
    // Says which client asked, as a handler that takes `Req` can.
    let mode = move |req: Req| {
        mode_ran.ran();
        async move { Public::new(minute, Ok::<_, JsonError>(Json((req.mode == crate::Mode::Data, "mode ".repeat(300))))) }
    };
    let routes = Table::new()
        .route("/items", crate::route::get(items).0.post(|| async { StatusCode::NO_CONTENT }))
        .route("/text", crate::route::get(text).0)
        .route("/mode", crate::route::get(mode).0);
    let router = App::new(Routes::from(routes)).router();

    let (status, first, body) = fetch(&router, "GET", "/items", &[]).await;
    assert_eq!((status, runs.count()), (StatusCode::OK, 1));
    assert_eq!(first[header::CONTENT_TYPE], "application/json");
    assert_eq!(first[header::CACHE_CONTROL], "public, max-age=60");
    assert!(!first.contains_key(header::AGE), "the handler's own answer: {first:?}");
    let (status, mut again, same) = fetch(&router, "GET", "/items", &[]).await;
    assert_eq!((status, runs.count()), (StatusCode::OK, 1), "the kept answer, not the handler");
    assert_eq!(again.remove(header::AGE).expect("a kept answer says how old it is"), "0");
    assert_eq!(again, first, "every other header as the handler's answer had it");
    assert_eq!(same, body);

    // A data client's request is another way of asking: kept, and apart.
    let data = [("accept", "application/json")];
    let (_, asked, same) = fetch(&router, "GET", "/items", &data).await;
    assert!(runs.count() == 2 && !asked.contains_key(header::AGE) && same == body, "{asked:?}");
    assert!(!asked.contains_key(header::ETAG), "untagged identity data fill");
    let (_, asked, same) = fetch(&router, "GET", "/items", &data).await;
    assert!(runs.count() == 2 && asked.contains_key(header::AGE) && same == body, "{asked:?}");
    assert!(!asked.contains_key(header::ETAG), "untagged identity data hit");
    // Outside an API the stages take a request for JSON first for one form of a page's URL, which
    // they send for the browser alone. What is kept is the handler's answer, whose key knows the form.
    assert_eq!(asked[header::CACHE_CONTROL], "private, max-age=60");
    for _ in 0..2 {
        let (_, _, plain) = fetch(&router, "GET", "/mode", &[]).await;
        let (_, _, asked) = fetch(&router, "GET", "/mode", &data).await;
        assert!(plain.starts_with(b"[false,") && asked.starts_with(b"[true,"), "each as its handler answered that client");
    }
    assert_eq!(modes.count(), 2, "one run for each way of asking");

    // What the answer could differ for is the handler's, and takes no kept answer's place.
    let mut ran = runs.count();
    for asked in [
        ("cookie", "session=abc"),
        ("authorization", "Bearer t"),
        ("corten", "page"),
        ("corten-notice", "saved"),
        ("last-event-id", "4"),
        ("content-length", "0"),
    ] {
        let (_, headers, _) = fetch(&router, "GET", "/items", &[asked]).await;
        ran += 1;
        assert!(runs.count() == ran && !headers.contains_key(header::AGE), "{asked:?}");
    }
    let (_, headers, _) = fetch(&router, "HEAD", "/items", &[]).await;
    assert!(runs.count() == ran && headers.contains_key(header::AGE), "a HEAD is kept");
    assert!(fetch(&router, "GET", "/items", &[]).await.1.contains_key(header::AGE));
    // The time zone's cookie says where the visitor is, not who, and a `Public` answer is in UTC.
    let zone = [("cookie", "corten-zone=America/Chicago")];
    assert!(fetch(&router, "GET", "/items", &zone).await.1.contains_key(header::AGE) && runs.count() == ran);
    assert!(fetch(&router, "GET", "/items?page=2", &[]).await.1.get(header::AGE).is_none(), "another query is another answer");

    // A write to the path drops every copy kept there.
    let (status, _, _) = fetch(&router, "POST", "/items", &[("sec-fetch-site", "same-origin")]).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    for asked in [&[][..], &data[..]] {
        assert!(!fetch(&router, "GET", "/items", asked).await.1.contains_key(header::AGE), "{asked:?}");
        assert!(fetch(&router, "GET", "/items", asked).await.1.contains_key(header::AGE), "{asked:?}");
    }

    // Text, with the tag and the coded bytes made once (a coding asked for, so it is tagged).
    let coded = [("accept-encoding", "gzip")];
    let (_, first, body) = fetch(&router, "GET", "/text", &coded).await;
    assert!(first[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/plain"), "{first:?}");
    let (_, mut again, same) = fetch(&router, "GET", "/text", &coded).await;
    assert_eq!(texts.count(), 1);
    assert_eq!(again.remove(header::AGE).expect("kept"), "0");
    assert!(again == first && same == body, "{again:?}");
    let (_, _, third) = fetch(&router, "GET", "/text", &coded).await;
    assert_eq!(third.as_ptr(), same.as_ptr(), "the bytes sent made once");
    // Coded where the build compresses; as they are where it does not, and tagged either way.
    assert_eq!(
        first.get(header::CONTENT_ENCODING).map(HeaderValue::as_bytes),
        cfg!(feature = "compress-rust").then_some(&b"gzip"[..])
    );
    let tag = first[header::ETAG].to_str().unwrap();
    let (status, _, none) = fetch(&router, "GET", "/text", &[("accept-encoding", "gzip"), ("if-none-match", tag)]).await;
    assert!(status == StatusCode::NOT_MODIFIED && none.is_empty() && texts.count() == 1);
}

/// A whole body is kept from 1,024 bytes, in every build. One byte under, the route is its
/// handler's for every request. A kept body is given to a request that accepts no coding too.
#[tokio::test]
async fn a_whole_body_is_kept_from_1024_bytes() {
    let minute = Duration::from_secs(60);
    let runs = Runs::default();
    let (under, at) = (runs.clone(), runs.clone());
    let under = move || {
        under.ran();
        async move { Public::new(minute, "a".repeat(1023)) }
    };
    let at = move || {
        at.ran();
        async move { Public::new(minute, "a".repeat(1024)) }
    };
    let routes = Table::new().route("/under", crate::route::get(under).0).route("/at", crate::route::get(at).0);
    let router = App::new(Routes::from(routes)).router();
    for (path, kept) in [("/under", false), ("/at", true)] {
        for asked in [&[][..], &[("accept-encoding", "gzip")][..]] {
            let before = runs.count();
            let (_, first, body) = fetch(&router, "GET", path, asked).await;
            let (_, again, same) = fetch(&router, "GET", path, asked).await;
            // The first request of all is the handler's; where the body is kept, every one after.
            assert_eq!(first.contains_key(header::AGE), kept && !asked.is_empty(), "{path} {asked:?}: {first:?}");
            assert_eq!(again.contains_key(header::AGE), kept, "{path} {asked:?}: {again:?}");
            assert_eq!(body, same, "{path} {asked:?}");
            // One copy for both ways of asking: the second pair runs no handler where it is kept.
            let ran = if !kept { 2 } else { usize::from(asked.is_empty()) };
            assert_eq!(runs.count() - before, ran, "{path} {asked:?}");
            #[cfg(feature = "compress-rust")]
            assert_eq!(again.contains_key(header::CONTENT_ENCODING), path == "/at" && !asked.is_empty(), "{path}: {again:?}");
        }
    }
}

/// A file is a whole body too. A sitemap and a `Media` are kept from 1,024 bytes, whatever
/// the type (a CSV the app compresses, a picture no build does), and the kept one is sent with
/// what its handler said of it: its type, its file name, how long caches keep it. A file under
/// that size, one with a tag of its handler's own, one sent as a stream, which has no body to
/// hold, and one at a URL that names its content (`Public::immutable`), which has no lifetime
/// to keep it for, are their handlers' for every request.
#[tokio::test]
async fn a_file_is_kept_from_1024_bytes() {
    use crate::seo;
    let minute = Duration::from_secs(60);
    let runs = Runs::default();
    let csv = || "sku,qty\n".repeat(200);
    let (sitemap, robots, cards, mark, picture, export) =
        (runs.clone(), runs.clone(), runs.clone(), runs.clone(), runs.clone(), runs.clone());
    let (paged, chart, tagged, crawlers, flaky) = (runs.clone(), runs.clone(), runs.clone(), runs.clone(), runs.clone());
    let svg = || format!("<svg>{}</svg>", "<g/>".repeat(300));
    // A file with a tag of its handler's own, which the app leaves as it is and does not keep.
    struct ETag;
    impl crate::answer::Header for ETag {
        const NAME: &'static str = "etag";
    }
    let tagged = move || {
        tagged.ran();
        let file = crate::Media::new("text/csv", csv());
        async move { Public::new(minute, file).header::<ETag>(HeaderValue::from_static("\"v1\"")) }
    };
    // A `robots.txt` large enough to keep.
    let crawlers = move || {
        crawlers.ran();
        async move { seo::robots(&["/account/"; 120], None) }
    };
    // A file whose handler fails the first time it is asked.
    let asked = Runs::default();
    let flaky = move || {
        flaky.ran();
        asked.ran();
        let failed = asked.count() == 1;
        let file = if failed { Err(Error::not_found()) } else { Ok(crate::Media::new("text/csv", csv())) };
        async move { Public::new(minute, file) }
    };
    // A sitemap's page, which may not be there: the answer `seo`'s own example gives.
    let paged = move || {
        paged.ran();
        let urls = (0..40).map(|_| seo::SitemapUrl { loc: "https://example.com/cards/7", lastmod: None });
        async move { Ok::<_, Error>(seo::sitemap(urls)) }
    };
    let chart = move || {
        chart.ran();
        async move { Public::new(minute, crate::Media::new("image/svg+xml", svg())) }
    };
    let sitemap = move || {
        sitemap.ran();
        async move { seo::sitemap((0..40).map(|_| seo::SitemapUrl { loc: "https://example.com/cards/7", lastmod: None })) }
    };
    let robots = move || {
        robots.ran();
        async move { seo::robots(&["/account/"], None) }
    };
    let cards = move || {
        cards.ran();
        async move { Public::new(minute, crate::Media::new("text/csv", csv()).attachment("cards.csv")) }
    };
    let mark = move || {
        mark.ran();
        async move { Public::immutable(crate::Media::new("image/svg+xml", svg())) }
    };
    let picture = move || {
        picture.ran();
        async move { Public::new(minute, crate::Media::new("image/png", vec![0x89; 4096])) }
    };
    // A picture one byte under the size a body is kept from.
    let dot = runs.clone();
    let dot = move || {
        dot.ran();
        async move { Public::new(minute, crate::Media::new("image/png", vec![0x89; 1023])) }
    };
    let export = move || {
        export.ran();
        let chunks = futures_util::stream::iter([Ok::<_, std::io::Error>(bytes::Bytes::from(csv()))]);
        async move { Public::new(minute, crate::Media::stream_sized("text/csv", csv().len() as u64, chunks)) }
    };
    let routes = Table::new()
        .route("/sitemap.xml", crate::route::get(sitemap).0)
        .route("/robots.txt", crate::route::get(robots).0)
        .route("/sitemap/2.xml", crate::route::get(paged).0)
        .route("/cards.csv", crate::route::get(cards).0.post(|| async { StatusCode::NO_CONTENT }))
        .route("/chart.svg", crate::route::get(chart).0)
        .route("/tagged.csv", crate::route::get(tagged).0)
        .route("/crawlers/robots.txt", crate::route::get(crawlers).0)
        .route("/flaky.csv", crate::route::get(flaky).0)
        .route("/mark.svg", crate::route::get(mark).0)
        .route("/picture.png", crate::route::get(picture).0)
        .route("/dot.png", crate::route::get(dot).0)
        .route("/export.csv", crate::route::get(export).0);
    let router = App::new(Routes::from(routes)).router();
    for (path, kept) in [
        ("/sitemap.xml", true),
        ("/robots.txt", false),
        ("/sitemap/2.xml", true),
        ("/cards.csv", true),
        ("/chart.svg", true),
        ("/tagged.csv", false),
        ("/crawlers/robots.txt", true),
        ("/mark.svg", false),
        ("/picture.png", true),
        ("/dot.png", false),
        ("/export.csv", false),
    ] {
        let before = runs.count();
        let (status, first, body) = fetch(&router, "GET", path, &[]).await;
        let (_, again, same) = fetch(&router, "GET", path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(again.contains_key(header::AGE), kept, "{path}: {again:?}");
        assert_eq!(runs.count() - before, if kept { 1 } else { 2 }, "{path}");
        assert_eq!(body, same, "{path}");
        // Every header of the answer its handler made is on the kept one.
        for (name, value) in first.iter().filter(|(name, _)| *name != header::DATE) {
            assert!(again.get_all(name).iter().any(|sent| sent == value), "{path}: {name}: {value:?} in {again:?}");
        }
    }
    let (_, cards, _) = fetch(&router, "GET", "/cards.csv", &[("accept-encoding", "gzip")]).await;
    assert_eq!(cards[header::CONTENT_TYPE], "text/csv");
    assert_eq!(cards[header::CONTENT_DISPOSITION], "attachment; filename=\"cards.csv\"");
    assert_eq!(cards[header::CACHE_CONTROL], "public, max-age=60");
    assert!(cards.contains_key(header::AGE), "{cards:?}");
    #[cfg(feature = "compress-rust")]
    assert_eq!(cards[header::CONTENT_ENCODING], "gzip");
    // A kept picture is given to a request that names a coding as it is, with a tag, and the
    // tag answers `304` with no handler run: what keeping one is for, since its tag's hash is
    // made for the kept copy and not for each such request.
    let before = runs.count();
    let (_, picture, _) = fetch(&router, "GET", "/picture.png", &[("accept-encoding", "gzip")]).await;
    assert!(picture.contains_key(header::AGE) && !picture.contains_key(header::CONTENT_ENCODING), "{picture:?}");
    let named = [("accept-encoding", "gzip"), ("if-none-match", picture[header::ETAG].to_str().unwrap())];
    let (status, unchanged, none) = fetch(&router, "GET", "/picture.png", &named).await;
    assert_eq!((status, none.len(), runs.count() - before), (StatusCode::NOT_MODIFIED, 0, 0));
    // No coding makes a picture smaller, so neither answer varies on the codings asked for.
    for headers in [&picture, &unchanged] {
        let named =
            headers.get_all(header::VARY).iter().any(|value| value.as_bytes().windows(15).any(|w| w == b"accept-encoding"));
        assert!(!named, "{headers:?}");
    }
    // A file's key is its URL with its query, and a request with a cookie is its handler's.
    let before = runs.count();
    let (_, other, _) = fetch(&router, "GET", "/cards.csv?page=2", &[]).await;
    let (_, again, _) = fetch(&router, "GET", "/cards.csv?page=2", &[]).await;
    let (_, known, _) = fetch(&router, "GET", "/cards.csv", &[("cookie", "sid=1")]).await;
    assert_eq!((other.contains_key(header::AGE), known.contains_key(header::AGE)), (false, false));
    assert!(again.contains_key(header::AGE), "{again:?}");
    assert_eq!(runs.count() - before, 2);
    // A handler that failed is asked again, and what it then makes is kept.
    let before = runs.count();
    let (failed, first, _) = fetch(&router, "GET", "/flaky.csv", &[]).await;
    let (made, second, _) = fetch(&router, "GET", "/flaky.csv", &[]).await;
    let (_, third, _) = fetch(&router, "GET", "/flaky.csv", &[]).await;
    assert_eq!((failed, made), (StatusCode::NOT_FOUND, StatusCode::OK));
    assert_eq!((first.contains_key(header::AGE), second.contains_key(header::AGE)), (false, false));
    assert!(third.contains_key(header::AGE), "{third:?}");
    assert_eq!(runs.count() - before, 2);
    let (_, mark, _) = fetch(&router, "GET", "/mark.svg", &[]).await;
    assert_eq!(mark[header::CACHE_CONTROL], "public, max-age=31536000, immutable");
    assert_eq!(mark[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    // A file larger than an eighth of what the app keeps is its handler's, as a page that large
    // is: a picture of 8,192 bytes where the app keeps 64 KiB (its headers count toward its size
    // too, so it is over the eighth and under a quarter), beside one of 4,096 that is kept.
    let sized = |length: usize| move || async move { Public::new(minute, crate::Media::new("image/png", vec![0x89; length])) };
    let bounded =
        Table::new().route("/large.png", crate::route::get(sized(8192)).0).route("/small.png", crate::route::get(sized(4096)).0);
    let bounded = App::new(Routes::from(bounded)).kept_answers(64 * 1024).router();
    for (path, kept) in [("/large.png", false), ("/small.png", true)] {
        fetch(&bounded, "GET", path, &[]).await;
        assert_eq!(fetch(&bounded, "GET", path, &[]).await.1.contains_key(header::AGE), kept, "{path}");
    }
    // A kept file is a kept answer in every other way: its tag answers `304`, it answers a
    // `HEAD`, and a write to its path drops it.
    {
        let named = [("accept-encoding", "gzip"), ("if-none-match", cards[header::ETAG].to_str().unwrap())];
        let before = runs.count();
        let (status, unchanged, body) = fetch(&router, "GET", "/cards.csv", &named).await;
        assert_eq!((status, body.len(), runs.count() - before), (StatusCode::NOT_MODIFIED, 0, 0), "{unchanged:?}");
        let (status, head, _) = fetch(&router, "HEAD", "/cards.csv", &[]).await;
        assert_eq!((status, head.contains_key(header::AGE), runs.count() - before), (StatusCode::OK, true, 0));
        let (status, ..) = fetch(&router, "POST", "/cards.csv", &[("sec-fetch-site", "same-origin")]).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, made, _) = fetch(&router, "GET", "/cards.csv", &[]).await;
        assert_eq!((made.contains_key(header::AGE), runs.count() - before), (false, 1), "made again after the write");
        let (_, kept, _) = fetch(&router, "GET", "/cards.csv", &[]).await;
        assert_eq!((kept.contains_key(header::AGE), runs.count() - before), (true, 1), "and kept again");
    }
}

/// A route whose bodies are all too small to keep stops asking the store after 64 in a row, and
/// is its handler's as it was before the app kept bodies, but for about one request in 256,
/// which asks as before: so a route whose bodies grew is found out, and kept again. A
/// body large enough ends a run and so does one given from the store, so a route that answers
/// both sizes keeps asking while one of those comes within each 64, also once its large bodies
/// are all kept and only the small are made.
#[tokio::test]
async fn a_route_of_small_bodies_leaves_the_store_out_until_one_is_large_enough() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let minute = Duration::from_secs(60);
    let size = std::sync::Arc::new(AtomicUsize::new(8));
    let runs = Runs::default();
    let (ran, sized) = (runs.clone(), size.clone());
    let body = move || {
        ran.ran();
        let size = sized.load(Ordering::Relaxed);
        async move { Public::new(minute, "a".repeat(size)) }
    };
    let routes = Table::new().route("/body", crate::route::get(body).0);
    let router = App::new(Routes::from(routes)).router();
    let asked = |router: Router| async move { fetch(&router, "GET", "/body", &[]).await.1.contains_key(header::AGE) };
    let other = |router: Router, n: usize| async move {
        fetch(&router, "GET", &format!("/body?n={n}"), &[]).await.1.contains_key(header::AGE)
    };
    // This thread leaves 255 requests to their handlers before one asks, whatever it drew before.
    crate::kept::Unkept::leaves_next(255);

    // 63 small bodies and a large one: the run ended, and the large one is kept and given.
    for _ in 0..63 {
        assert!(!asked(router.clone()).await);
    }
    size.store(2048, Ordering::Relaxed);
    assert!(!asked(router.clone()).await && asked(router.clone()).await, "kept, after 63 small bodies");
    assert_eq!(runs.count(), 64);
    // The large one ended the run: 63 more small bodies, at other URLs of the route so the kept
    // body stands. The kept body given ends that run too, so after 63 more the route still
    // asks, and a large body is kept.
    size.store(8, Ordering::Relaxed);
    for n in 0..63 {
        assert!(!other(router.clone(), n).await);
    }
    assert!(asked(router.clone()).await, "the kept body, between two runs of small ones");
    for n in 100..163 {
        assert!(!other(router.clone(), n).await);
    }
    size.store(2048, Ordering::Relaxed);
    assert!(!other(router.clone(), 50).await && other(router.clone(), 50).await, "the route still asks");
    // 64 small bodies in a row follow.
    size.store(8, Ordering::Relaxed);
    for n in 200..264 {
        assert!(!other(router.clone(), n).await);
    }
    // From here the store is left out: a large body is made for each request and not kept, and
    // the one kept before is not given.
    size.store(2048, Ordering::Relaxed);
    let before = runs.count();
    assert!(!other(router.clone(), 99).await && !other(router.clone(), 99).await, "the store is not asked");
    assert!(!asked(router.clone()).await, "nor is the body kept before given");
    assert_eq!(runs.count() - before, 3);
    // Until the request this thread asks for: three were left above, so the 253rd from here
    // asks, finds nothing, and its body is kept, which ends the run.
    for left in 3..255 {
        assert!(!other(router.clone(), 99).await, "left to the handler: request {left}");
    }
    assert!(!other(router.clone(), 99).await, "the one that asks: made by its handler, and kept");
    assert!(other(router.clone(), 99).await, "given from here on");
    assert!(asked(router.clone()).await, "as is the body kept before");

    // The one that asks may find a body kept: that ends the run as well. 64 small bodies, 255
    // requests left to the handler, and the next is given the kept body, as are those after it.
    size.store(8, Ordering::Relaxed);
    crate::kept::Unkept::leaves_next(255);
    for n in 300..364 {
        assert!(!other(router.clone(), n).await);
    }
    for left in 0..255 {
        assert!(!asked(router.clone()).await, "left to the handler: request {left}");
    }
    assert!(asked(router.clone()).await, "the one that asks is given the kept body");
    assert!(other(router.clone(), 50).await && asked(router.clone()).await, "and the route asks again");
}

/// An answer left out for another reason counts toward a route's run as one too small does: a
/// route whose every body draws a form's submit key stops asking the store too, and one kept
/// between ends that run as well.
#[tokio::test]
async fn a_route_none_of_whose_answers_is_kept_leaves_the_store_out_whatever_the_reason() {
    use std::sync::atomic::{AtomicBool, Ordering};
    const SUBMIT: crate::form::FieldName<crate::form::SubmitKey> = crate::form::FieldName::__new("submit");
    let keyed = std::sync::Arc::new(AtomicBool::new(true));
    let draws = keyed.clone();
    let body = move || {
        let keyed = draws.load(Ordering::Relaxed);
        async move {
            let field = if keyed { crate::form::SubmitKey::field(SUBMIT).to_html() } else { String::new() };
            Public::new(Duration::from_secs(60), format!("{field}{}", "a".repeat(2048)))
        }
    };
    let router = App::new(Routes::from(Table::new().route("/body", crate::route::get(body).0))).router();
    let asked = |router: Router, n: usize| async move {
        fetch(&router, "GET", &format!("/body?n={n}"), &[]).await.1.contains_key(header::AGE)
    };
    crate::kept::Unkept::leaves_next(255);
    // 63 bodies with a key, each of a size the app keeps and none kept, and one without, which
    // is: the route still asked.
    for n in 0..63 {
        assert!(!asked(router.clone(), n).await);
    }
    keyed.store(false, Ordering::Relaxed);
    assert!(!asked(router.clone(), 100).await && asked(router.clone(), 100).await, "kept, after 63 with a key");
    // 64 with a key in a row: the route leaves the store out, so a body it could keep is not.
    keyed.store(true, Ordering::Relaxed);
    for n in 200..264 {
        assert!(!asked(router.clone(), n).await);
    }
    keyed.store(false, Ordering::Relaxed);
    assert!(!asked(router.clone(), 300).await && !asked(router.clone(), 300).await, "the store is not asked");
    assert!(!asked(router.clone(), 100).await, "nor is the body kept before given");
}

/// A kept answer in an API is the handler's part alone: what the API adds for the site that asks
/// (`Access-Control-Allow-Origin`) is written for each request, so no site is sent another's.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_kept_api_answer_is_sent_with_each_request_s_own_cors() {
    let runs = Runs::default();
    let ran = runs.clone();
    let rates = move || {
        ran.ran();
        // Of a size the app keeps.
        async move { Public::new(Duration::from_secs(60), Ok::<_, JsonError>(Json(vec![1.5_f64; 400]))) }
    };
    struct Counted(Runs);

    impl crate::Middleware for Counted {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            self.0.ran();
            next.run(req).await
        }
    }

    let requests = Runs::default();
    let router = App::new(Routes::new())
        .api::<ApiRoot>(|api| {
            api.route::<ApiRates>(crate::route::get(rates).post(|| async { StatusCode::NO_CONTENT }))
                .allow_origin("https://partner.example")
                .middleware(Counted(requests.clone()))
        })
        .router();
    let partner = [("origin", "https://partner.example")];
    let allowed = |headers: &HeaderMap| headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).map(|v| v.to_str().unwrap().to_string());
    let (status, first, body) = fetch(&router, "GET", "/api/rates", &partner).await;
    let rates = format!("[{}]", vec!["1.5"; 400].join(","));
    assert_eq!(
        (status, &body[..], allowed(&first).as_deref()),
        (StatusCode::OK, rates.as_bytes(), Some("https://partner.example"))
    );
    let (_, plain, same) = fetch(&router, "GET", "/api/rates", &[]).await;
    assert!(plain.contains_key(header::AGE) && same == body, "{plain:?}");
    assert_eq!(allowed(&plain), None, "not the first asker's");
    let (_, other, _) = fetch(&router, "GET", "/api/rates", &[("origin", "https://other.example")]).await;
    assert!(other.contains_key(header::AGE) && allowed(&other).is_none(), "{other:?}");
    let (_, again, _) = fetch(&router, "GET", "/api/rates", &partner).await;
    assert!(again.contains_key(header::AGE) && allowed(&again).as_deref() == Some("https://partner.example"), "{again:?}");
    assert_eq!((runs.count(), requests.count()), (1, 4), "one run for all four, and the API's middleware met each");

    // A data client, as an API's usually is: kept as its own way of asking, and for every cache.
    let data = [("accept", "application/json"), ("origin", "https://partner.example")];
    let (_, asked, same) = fetch(&router, "GET", "/api/rates", &data).await;
    assert!(runs.count() == 2 && !asked.contains_key(header::AGE) && same == body, "{asked:?}");
    let (_, asked, same) = fetch(&router, "GET", "/api/rates", &data).await;
    assert!(runs.count() == 2 && asked.contains_key(header::AGE) && same == body, "{asked:?}");
    assert_eq!(asked[header::CACHE_CONTROL], "public, max-age=60");
    assert_eq!(allowed(&asked).as_deref(), Some("https://partner.example"));

    // A write in the API drops what is kept at its path, both ways of asking.
    let (status, _, _) = fetch(&router, "POST", "/api/rates", &[("sec-fetch-site", "same-origin")]).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!fetch(&router, "GET", "/api/rates", &[]).await.1.contains_key(header::AGE));
    assert!(!fetch(&router, "GET", "/api/rates", &data).await.1.contains_key(header::AGE));
    assert_eq!(runs.count(), 4);
}

/// A page route may answer a file in its page's place (`PageOr`), and a file of a known size is
/// kept as the page would be. Markup in one that holds a form's new submit key was rendered with
/// no page to mark it, so the handler is watched for the key being drawn, and it is not kept.
#[tokio::test]
async fn a_file_in_a_page_s_place_is_kept_as_the_page_unless_it_drew_a_submit_key() {
    const SUBMIT: crate::form::FieldName<crate::form::SubmitKey> = crate::form::FieldName::__new("submit");
    type FileOrPage = crate::PageOr<Media, crate::answer::ForAll>;
    let minute = Duration::from_secs(60);
    let runs = Runs::default();
    let (file, keyed) = (runs.clone(), runs.clone());
    let file = move || {
        file.ran();
        async move { Public::new(minute, Ok::<FileOrPage, Error>(Media::new("text/csv", "sku,qty\n").into())) }
    };
    let keyed = move || {
        keyed.ran();
        let form = html! { <form method="post">{crate::form::SubmitKey::field(SUBMIT)}</form> }.to_html();
        async move { Public::new(minute, Ok::<FileOrPage, Error>(Media::new("text/html", form).into())) }
    };
    let routes = Table::new().route("/file", crate::route::get(file).0).route("/keyed", crate::route::get(keyed).0);
    let router = App::new(Routes::from(routes)).router();
    // A mark an earlier request left on the thread is no one's: the file is kept all the same.
    let _ = crate::form::SubmitKey::field(SUBMIT).to_html();
    for (path, kept) in [("/file", true), ("/keyed", false)] {
        let before = runs.count();
        let (status, _, body) = fetch(&router, "GET", path, &[]).await;
        let (_, headers, again) = fetch(&router, "GET", path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(headers.contains_key(header::AGE), kept, "{path}: {headers:?}");
        assert_eq!(runs.count() - before, if kept { 1 } else { 2 }, "{path}");
        assert_eq!(body == again, kept, "{path}: one key for each request");
    }
}

/// A handler that waits moves between the runtime's threads, and a key it drew is seen on
/// whichever thread ran that poll: no body with one is kept, and no two requests share a key.
#[cfg(feature = "json")]
#[test]
fn a_submit_key_is_seen_wherever_the_handler_s_poll_ran() {
    const SUBMIT: crate::form::FieldName<crate::form::SubmitKey> = crate::form::FieldName::__new("submit");
    let runs = Runs::default();
    let ran = runs.clone();
    let keyed = move || {
        ran.ran();
        async move {
            for _ in 0..8 {
                tokio::task::yield_now().await;
            }
            let field = crate::form::SubmitKey::field(SUBMIT).to_html();
            for _ in 0..8 {
                tokio::task::yield_now().await;
            }
            // Of a size the app keeps, so the key is what keeps it out.
            Public::new(Duration::from_secs(60), Ok::<_, JsonError>(Json((field, "keyed ".repeat(200)))))
        }
    };
    let plain = || async { Public::new(Duration::from_secs(60), Ok::<_, JsonError>(Json("plain".repeat(300)))) };
    // Four routes for the keyed bodies, 40 requests each: a route that made 64 answers in a row
    // with none kept would leave the store out, and its handler would no longer be watched.
    let routes = (0..4).fold(Table::new().route("/plain", crate::route::get(plain).0), |routes, n| {
        routes.route(["/keyed/0", "/keyed/1", "/keyed/2", "/keyed/3"][n], crate::route::get(keyed.clone()).0)
    });
    let router = App::new(Routes::from(routes)).router();
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().unwrap();
    runtime.block_on(async {
        let mut bodies = std::collections::HashSet::new();
        for _ in 0..40 {
            let asked: Vec<_> = (0..8)
                .map(|n| {
                    let router = router.clone();
                    let path = ["/keyed/0", "/plain", "/keyed/1", "/plain", "/keyed/2", "/plain", "/keyed/3", "/plain"][n];
                    tokio::spawn(async move { fetch(&router, "GET", path, &[]).await })
                })
                .collect();
            for (n, asked) in asked.into_iter().enumerate() {
                let (_, headers, body) = asked.await.unwrap();
                if n % 2 == 0 {
                    assert!(!headers.contains_key(header::AGE), "a body with a key is not kept: {headers:?}");
                    assert!(bodies.insert(body), "a key for each request");
                }
            }
        }
        assert_eq!(runs.count(), 160, "every request's own");
    });
}

/// A kept body is for the language its handler read: the header is part of its key once the
/// handler reads it (`req.t()`, `req.lang()`), in an app with messages, with a messages type
/// that is not the app's, and with none. A body whose handler does not read it is one copy for
/// every language.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_kept_body_is_for_the_language_its_handler_read() {
    crate::i18n::messages! { struct BodyMsg { "en" => "src/i18n/en.json", "fr" => "src/i18n/fr.json" } }
    crate::i18n::messages! { struct OtherMsg { "fr" => "src/i18n/fr.json", "en" => "src/i18n/en.json" } }
    /// Each body is its word this many times: of a size the app keeps.
    const REPEATED: usize = 600;
    let minute = Duration::from_secs(60);
    let runs = Runs::default();
    let routes = || {
        let (words, lang, other, same) = (runs.clone(), runs.clone(), runs.clone(), runs.clone());
        let words = move |req: Req| {
            words.ran();
            async move {
                let t: BodyMsg = req.t();
                Public::new(minute, t.item_listings().to_string().repeat(REPEATED))
            }
        };
        let lang = move |req: Req| {
            lang.ran();
            async move { Public::new(minute, Ok::<_, JsonError>(Json(req.lang().repeat(REPEATED)))) }
        };
        let other = move |req: Req| {
            other.ran();
            async move {
                let t: OtherMsg = req.t();
                Public::new(minute, t.item_listings().to_string().repeat(REPEATED))
            }
        };
        let same = move || {
            same.ran();
            async move { Public::new(minute, "same".repeat(REPEATED)) }
        };
        Table::new()
            .route("/words", crate::route::get(words).0)
            .route("/lang", crate::route::get(lang).0)
            .route("/other", crate::route::get(other).0)
            .route("/same", crate::route::get(same).0)
    };
    let with = App::new(Routes::from(routes())).messages::<BodyMsg>().router();
    let bare = App::new(Routes::from(routes())).router();
    // Without `App::messages` the request's locale is "en" and no header is read for it.
    for (app, paths) in [(&with, &["/words", "/lang", "/other"][..]), (&bare, &["/words", "/other"][..])] {
        for path in paths {
            let before = runs.count();
            for (asked, word, ran) in [("fr", "Annonces", 1), ("en", "Listings", 2), ("fr", "Annonces", 2), ("en", "Listings", 2)]
            {
                let (_, headers, body) = fetch(app, "GET", path, &[("accept-language", asked)]).await;
                let said = if *path == "/lang" { format!("\"{}\"", asked.repeat(REPEATED)) } else { word.repeat(REPEATED) };
                assert_eq!(String::from_utf8_lossy(&body), said, "{path} asked in {asked}");
                assert_eq!(runs.count() - before, ran, "{path} asked in {asked}");
                // Made or given again, the answer says which header chose it.
                let vary: Vec<_> = headers.get_all(header::VARY).iter().filter_map(|value| value.to_str().ok()).collect();
                assert!(vary.iter().any(|value| value.contains("accept-language")), "{path} asked in {asked}: {vary:?}");
            }
        }
        let before = runs.count();
        for asked in ["fr", "en", "de"] {
            let (_, headers, body) = fetch(app, "GET", "/same", &[("accept-language", asked)]).await;
            assert_eq!(body.len(), 4 * REPEATED);
            let named =
                headers.get_all(header::VARY).iter().any(|value| value.as_bytes().windows(15).any(|w| w == b"accept-language"));
            assert!(!named, "a body whose handler read no language names none");
        }
        assert_eq!(runs.count() - before, 1, "the header is not read, so one copy");
    }
}

/// What is not kept of a route that answers JSON for everyone, each of a size the app keeps: a
/// failure, JSON the app holds as bytes (it carries its own coded forms, a mark the store does
/// not replay), and a body with a form's new submit key in markup its handler rendered, also
/// where the handler waited after rendering it.
#[cfg(feature = "json")]
#[tokio::test]
async fn a_json_answer_that_failed_or_is_one_request_s_alone_is_not_kept() {
    const SUBMIT: crate::form::FieldName<crate::form::SubmitKey> = crate::form::FieldName::__new("submit");
    let minute = Duration::from_secs(60);
    let runs = Runs::default();
    let (missing, raw, keyed, waited) = (runs.clone(), runs.clone(), runs.clone(), runs.clone());
    let missing = move || {
        missing.ran();
        async move { Public::new(minute, Err::<Json<u32>, JsonError>(crate::Error::not_found().into())) }
    };
    let raw = move || {
        raw.ran();
        let held = crate::json::Raw::new(format!(r#"{{"ladders":"{}"}}"#, "rung ".repeat(300))).expect("JSON");
        async move { Public::new(minute, Ok::<_, JsonError>(Json(held))) }
    };
    let keyed = move || {
        keyed.ran();
        async move {
            Public::new(minute, Ok::<_, JsonError>(Json((crate::form::SubmitKey::field(SUBMIT).to_html(), "keyed ".repeat(200)))))
        }
    };
    let waited = move |req: Req| {
        waited.ran();
        async move {
            let field = req.rendered(crate::form::SubmitKey::field(SUBMIT)).into_string();
            tokio::task::yield_now().await;
            Public::new(minute, Ok::<_, JsonError>(Json((field, "keyed ".repeat(200)))))
        }
    };
    let routes = Table::new()
        .route("/missing", crate::route::get(missing).0)
        .route("/raw", crate::route::get(raw).0)
        .route("/keyed", crate::route::get(keyed).0)
        .route("/waited", crate::route::get(waited).0);
    let router = App::new(Routes::from(routes)).router();
    for (path, status, kept) in [
        ("/missing", StatusCode::NOT_FOUND, false),
        ("/raw", StatusCode::OK, false),
        ("/keyed", StatusCode::OK, false),
        ("/waited", StatusCode::OK, false),
    ] {
        let before = runs.count();
        let (first, _, body) = fetch(&router, "GET", path, &[]).await;
        let (_, headers, again) = fetch(&router, "GET", path, &[]).await;
        assert_eq!(first, status, "{path}");
        assert_eq!(headers.contains_key(header::AGE), kept, "{path}: {headers:?}");
        assert_eq!(runs.count() - before, if kept { 1 } else { 2 }, "{path}");
        if path == "/keyed" || path == "/waited" {
            assert!(body.len() > 60 && body != again, "{path}: a key for each request");
        }
    }
}

/// The unstaged routes of `what_settling_a_page_costs`: a `Public` answer, which is watched for
/// a submit key, and text, which is not.
#[crate::routes]
mod settle_unstaged_url {
    #[route("/", get = settle_unstaged_public, unstaged)]
    pub struct SharedText;
}

#[crate::routes]
mod settle_unstaged_private_url {
    #[route("/", get = settle_unstaged_private, unstaged)]
    pub struct PlainText;
}

async fn settle_unstaged_public() -> Public<String> {
    Public::new(Duration::from_secs(60), "<form method=\"post\">".repeat(80))
}

async fn settle_unstaged_private() -> String {
    "<form method=\"post\">".repeat(80)
}

/// What settling a page's caching costs a request: `SETTLE_REQUESTS` (200) `GET`s in process, one
/// at a time. `SETTLE_CASE` is the page: `keyed`, a `Public` page that draws a submit key (sent
/// `private, no-cache`); `public` (the default), the same page without the key, which the app
/// keeps; `partial`, that page asked for as a client navigation (sent `private, max-age=60`);
/// `credentials`, that page asked for with a session cookie (sent `private, no-cache`);
/// `private`, the page with the key and no `Public`; `plain`, the page with neither (the default
/// caching, the usual page); `caller`, the plain page to a request whose staged middleware read a
/// caller; `cookie`, the page with neither, marked `public, max-age=60` and setting a cookie (sent
/// `private, no-cache`); `data`, the plain page asked for as JSON; `missing`, an unknown URL in the
/// plain page's app (the router's `404` and the error page in its place); `custom`, the same in an
/// app with an error page of its own ([`settle_error_page`]); `refused`, a staged middleware's
/// typed refusal ([`crate::Refused`]) asked for as JSON; `rejected`, an extractor's refusal that
/// answers `200` ([`GreetsInstead`]); `unnamed`, a same-origin post naming a post the page has
/// none of (`do=sell`), the router's plain-text `400`, sent as it is; `turned`, the staged
/// middleware's typed refusal turned into a `200` it sends as it is (the refusal's mark on an answer
/// that is not a failure); `nostore`, the plain page as `NoStore`. `unstaged` is an unstaged
/// route's JSON (`Media`), and `control` the same JSON from a service of no framework (tower's
/// `service_fn`), the control `docs/design.md`'s Choice counts an unstaged route against. With
/// `asset`, a stylesheet no version of the app's static files has (`RefusedStatic`, an old
/// version's URL) asked for as HTML: the static files' `404` with the error page in its place;
/// `fill`, a page with a layout read's place ([`SettleCount`]) whose body fails as it is read to be
/// filled, asked for as HTML: Corten's `500` with the error page in its place. `cut` is a `Public`
/// page whose body fails when the app tries to keep it: a `500`, with keeping enabled.
/// `json` is a `Public`
/// JSON body with no key, and `json-private` the same body as a plain `JsonResult<T>`, whose handler
/// is watched since its `JsonError` may hold a `JsonResponse`; `unstaged-public` a `Public` text body from a route that says `unstaged`,
/// with no key, which is watched for one; `unstaged-private` text from such a route, which says no
/// caching. The pages are made as an app's routes are (`corten::get`), where an answer is known to
/// be `Public`. `SETTLE_KEPT=0` keeps none (`App::kept_answers(0)`), so a `Public` answer's handler
/// runs, and is watched for a key, on every request. With
/// `SETTLE_CDN` set, a staged middleware writes the six caching headers
/// a CDN reads first on every answer, and each answer is checked to keep them (`kept`) or not
/// (`dropped`), so the count includes their removal. `denied-html` and `denied-caller` count a
/// constant HTML error page for a refused write, without and with a caller read respectively.
/// Neither runs the staged middleware. `throttled` and `throttled-caller` count the same staged
/// HTML 429 with `Retry-After`, from the handler and from the `Caller` extractor respectively.
/// Counting under callgrind at two numbers of
/// requests gives the instructions per request. Run in release:
/// `cargo test --release -p corten-run --all-features --lib --no-run`, then
/// `SETTLE_REQUESTS=1200 LD_PRELOAD=/usr/lib/x86_64-linux-gnu/libjemalloc.so.2 valgrind --tool=callgrind <that binary> --ignored --exact tests::cache::what_settling_a_page_costs`
/// (Debian's `libjemalloc2`) and again at 200.
#[test]
#[ignore]
fn what_settling_a_page_costs() {
    struct Staged {
        caller: bool,
        cdn: bool,
        refuse: bool,
        turn: bool,
    }

    impl crate::Middleware for Staged {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            let (parts, body) = req.into_parts();
            if self.caller {
                let _ = Caller::<Viewer>::find(&parts, &()).await;
            }
            let mut res = if self.refuse {
                crate::Refused::forbidden().message("Not for you.").into_response()
            } else {
                next.run(Request::from_parts(parts, body)).await
            };
            if self.turn {
                *res.status_mut() = StatusCode::OK;
            }
            if self.cdn {
                for name in CDN_OVERRIDES {
                    res.headers_mut().insert(name, HeaderValue::from_static("public, max-age=60"));
                }
            }
            res
        }
    }

    let requests: usize = std::env::var("SETTLE_REQUESTS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
    let case = std::env::var("SETTLE_CASE").unwrap_or_else(|_| "public".to_string());
    let cdn = std::env::var("SETTLE_CDN").ok();
    let print_answer = std::env::var_os("SETTLE_PRINT_ANSWER").is_some();
    assert!(!print_answer || requests == 1, "print only a single answer");
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    if matches!(case.as_str(), "denied-html" | "denied-caller") {
        assert!(cdn.is_none(), "a refused write does not run the staged middleware");
        let router = denied_page_app(case == "denied-caller");
        runtime.block_on(async {
            for _ in 0..requests {
                let (parts, body) = denied_write(&router, "/", "text/html").await.into_parts();
                assert_eq!(parts.status, StatusCode::FORBIDDEN);
                assert_eq!(parts.headers[header::CACHE_CONTROL], "private, no-cache");
                let body = body.collect().await.unwrap().to_bytes();
                assert!(String::from_utf8_lossy(&body).contains("Write declined."));
                if print_answer {
                    println!("answer: {:?} {:?} {body:?}", parts.status, parts.headers);
                }
            }
        });
        return;
    }
    if matches!(case.as_str(), "throttled" | "throttled-caller") {
        assert!(cdn.is_none(), "these refusals use only the default stages");
        let router = throttled_app(case == "throttled-caller");
        runtime.block_on(async {
            for _ in 0..requests {
                let _ = throttled_answer(&router).await;
            }
        });
        return;
    }
    if case == "unstaged" || case == "control" {
        let router = App::new(settle_unstaged::router()).router();
        let control = tower::service_fn(|req: Request| async move {
            let id: u32 = req.uri().path().strip_prefix("/items/").and_then(|id| id.parse().ok()).unwrap_or(0);
            let res = crate::response::Response::builder()
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!("{{\"id\":{id}}}")))
                .unwrap();
            Ok::<_, std::convert::Infallible>(res)
        });
        runtime.block_on(async {
            for _ in 0..requests {
                let req = Request::get("/items/7").body(Body::empty()).unwrap();
                let res = if case == "control" {
                    control.oneshot(req).await.unwrap()
                } else {
                    router.clone().oneshot(req).await.unwrap()
                };
                let (parts, body) = res.into_parts();
                let body = body.collect().await.unwrap().to_bytes();
                assert!(parts.status == StatusCode::OK && body == "{\"id\":7}", "{}: {body:?}", parts.status);
                assert_eq!(parts.headers[header::CONTENT_TYPE], "application/json");
                if case == "unstaged" {
                    assert_eq!(parts.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
                    assert!(!parts.headers.contains_key(header::CACHE_CONTROL), "{:?}", parts.headers);
                }
            }
        });
        return;
    }
    let minute = Duration::from_secs(60);
    let keyed = case == "keyed" || case == "private";
    let form = move || html! { <form method="post">if keyed { {crate::SubmitKey::field(KeyedWrite::FIELDS.submit)} }</form> };
    // Made as an app's routes are (`corten::get`), where an answer is known to be `Public`.
    #[allow(unused_mut)]
    let mut routes =
        if ["private", "plain", "caller", "data", "missing", "custom", "refused", "turned", "asset"].contains(&case.as_str()) {
            Table::new().route("/", get(move |req: Req| async move { req.test_page("Form", form()) }))
        } else if case == "fill" {
            Table::new().route("/", get(settle_fill_fails))
        } else if case == "cut" {
            Table::new().route("/", crate::route::get(kept_cut).0)
        } else if case == "rejected" {
            Table::new().route("/", get(|_: GreetsInstead| async { "never" }))
        } else if case == "nostore" {
            Table::new().route("/", get(move |req: Req| async move { NoStore(req.test_page("Form", form())) }))
        } else if case == "unnamed" {
            Table::new().route(
                "/",
                get(move |req: Req| async move { req.test_page("Form", form()) }).post(|| async { "saved" }).named("save"),
            )
        } else if case == "cookie" {
            Table::new().route(
                "/",
                get(move |req: Req| async move {
                    Ok::<_, Error>((Cache::public(minute), [(header::SET_COOKIE, "seen=1")], req.test_page("Form", form())?))
                }),
            )
        } else {
            Table::new().route(
                "/",
                crate::route::get(move |req: Req| async move { Public::new(minute, req.test_page_for("Form", form())) }).0,
            )
        };
    #[cfg(feature = "json")]
    if case == "json" {
        let body = move || async move { Public::new(minute, Ok::<_, JsonError>(Json("<form method=\"post\">".repeat(80)))) };
        routes = Table::new().route("/", crate::route::get(body).0);
    }
    #[cfg(feature = "json")]
    if case == "json-private" {
        let body = || async { Ok::<_, JsonError>(Json("<form method=\"post\">".repeat(80))) };
        routes = Table::new().route("/", crate::route::get(body).0);
    }
    let app = match case.as_str() {
        "unstaged-public" => App::new(settle_unstaged_url::router()),
        "unstaged-private" => App::new(settle_unstaged_private_url::router()),
        _ => App::new(Routes::from(routes)),
    };
    let app = if case != "cut" && std::env::var("SETTLE_KEPT").is_ok_and(|kept| kept == "0") { app.kept_answers(0) } else { app };
    let app = if case == "custom" { app.error_page(settle_error_page, ()) } else { app };
    let app = if case == "asset" { app.assets(super::RefusedStatic) } else { app };
    let app = if case == "fill" { app.layout_read(SettleCount) } else { app };
    let router = if ["caller", "refused", "turned"].contains(&case.as_str()) || cdn.is_some() {
        let refuse = case == "refused" || case == "turned";
        app.middleware(Staged { caller: case == "caller", cdn: cdn.is_some(), refuse, turn: case == "turned" }).router()
    } else {
        app.router()
    };
    let expected = match case.as_str() {
        "public" | "json" | "unstaged-public" => "public, max-age=60",
        "partial" => "private, max-age=60",
        _ => "private, no-cache",
    };
    let kept = cdn.as_deref().map(|cdn| match cdn {
        "kept" => true,
        "dropped" => false,
        other => panic!("SETTLE_CDN is kept or dropped, not {other:?}"),
    });
    runtime.block_on(async {
        for _ in 0..requests {
            let mut req = Request::get(match case.as_str() {
                "missing" | "custom" => "/nowhere",
                "asset" => "/assets/000000000000/missing.css",
                _ => "/",
            });
            if case == "caller" {
                req = req.header("viewer", "ann");
            } else if case == "partial" {
                req = req.header("corten", "nav");
            } else if case == "credentials" {
                req = req.header("cookie", "session=1");
            } else if case == "data" || case == "refused" {
                req = req.header("accept", "application/json");
            } else if case == "unnamed" {
                req = req.method("POST").uri("/?do=sell").header("sec-fetch-site", "same-origin");
            } else if matches!(case.as_str(), "asset" | "fill" | "cut") {
                req = req.header("accept", "text/html");
            }
            let (parts, body) = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
            let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
            match case.as_str() {
                "missing" => assert_eq!(parts.status, StatusCode::NOT_FOUND, "{body}"),
                "asset" => assert!(parts.status == StatusCode::NOT_FOUND && body.contains("<html"), "{}: {body}", parts.status),
                "fill" | "cut" => {
                    assert!(
                        parts.status == StatusCode::INTERNAL_SERVER_ERROR && body.contains("<html"),
                        "{}: {body}",
                        parts.status
                    )
                }
                "custom" => {
                    assert!(parts.status == StatusCode::NOT_FOUND && body.contains("Nothing here."), "{}: {body}", parts.status)
                }
                "refused" => {
                    assert!(parts.status == StatusCode::FORBIDDEN && body.contains("Not for you."), "{}: {body}", parts.status)
                }
                "data" | "turned" => assert_eq!(parts.status, StatusCode::OK, "{body}"),
                "rejected" => assert!(parts.status == StatusCode::OK && body == "Hello, stranger.", "{}: {body}", parts.status),
                "unnamed" => {
                    assert!(parts.status == StatusCode::BAD_REQUEST && body.contains("no post named"), "{}: {body}", parts.status)
                }
                // JSON writes the markup's quotes escaped.
                "json" | "json-private" => {
                    assert!(parts.status == StatusCode::OK && body.contains("<form method="), "{}: {body}", parts.status)
                }
                _ => {
                    assert!(parts.status == StatusCode::OK && body.contains("<form method=\"post\">"), "{}: {body}", parts.status)
                }
            }
            // The router's `400`, the static files' `404` and the failed fill's `500` go out with
            // what the build settles such a failure with.
            if case == "nostore" {
                assert!(parts.headers.get_all(header::CACHE_CONTROL).iter().eq([&crate::cache::PRIVATE_NO_STORE]));
            } else if case == "unstaged-private" {
                assert!(!parts.headers.contains_key(header::CACHE_CONTROL), "{:?}", parts.headers);
            } else if !["unnamed", "asset", "fill"].contains(&case.as_str()) {
                assert_eq!(parts.headers[header::CACHE_CONTROL], expected);
            }
            assert_eq!(parts.headers.contains_key(header::SET_COOKIE), case == "cookie");
            if let Some(kept) = kept {
                for name in CDN_OVERRIDES {
                    assert_eq!(parts.headers.contains_key(name), kept, "{name}");
                }
            }
            if print_answer {
                println!("answer: {:?} {:?} {body:?}", parts.status, parts.headers);
            }
        }
    });
}

#[crate::routes]
mod settle_unstaged {
    #[route("/items/{id}", get = settle_unstaged_item, unstaged)]
    pub struct Item {
        pub id: u32,
    }
}

/// The unstaged route [`what_settling_a_page_costs`] counts: the JSON its control answers.
async fn settle_unstaged_item(at: crate::Params<settle_unstaged::Item>) -> crate::Media {
    crate::Media::new("application/json", format!("{{\"id\":{}}}", at.id))
}

/// Who asks the MCP endpoints of these tests: the text of the request's bearer token, found by
/// the endpoint as a route's [`Caller`] is. `banned` is refused with a 403, and no token with a 401.
#[cfg(feature = "agent")]
#[derive(Clone, Hash)]
struct McpBearer(String);

#[cfg(feature = "agent")]
impl<S: Sync> crate::Identify<S> for McpBearer {
    async fn identify(parts: &http::request::Parts, _: &S) -> Result<Self, crate::Refused> {
        let token = parts.headers.get(header::AUTHORIZATION).and_then(|value| value.to_str().ok());
        match token.and_then(|token| token.strip_prefix("Bearer ")) {
            Some("banned") => Err(crate::Refused::forbidden().message("suspended")),
            Some(token) => Ok(McpBearer(token.to_owned())),
            None => Err(crate::Refused::unauthorized(crate::Challenge::bearer("test"))),
        }
    }
}

/// The MCP endpoint's route in [`what_an_mcp_call_costs`].
#[cfg(feature = "agent")]
#[derive(crate::Route)]
#[route("/mcp")]
struct CostMcp;

/// The tool's input in [`what_an_mcp_call_costs`].
#[cfg(feature = "agent")]
#[derive(crate::json::FromJson)]
struct CostItem {
    id: String,
}

/// The tool's output in [`what_an_mcp_call_costs`].
#[cfg(feature = "agent")]
#[derive(crate::json::ToJson)]
struct CostFound {
    id: String,
}

#[cfg(feature = "agent")]
async fn cost_derived_get() -> crate::JsonResult<CostFound> {
    Ok(crate::Json(CostFound { id: "7".into() }))
}

#[cfg(feature = "agent")]
async fn cost_derived_json(crate::Json(item): crate::Json<CostItem>) -> crate::JsonResult<CostFound> {
    Ok(crate::Json(CostFound { id: item.id }))
}

#[cfg(feature = "agent")]
async fn cost_derived_form(crate::Form(item): crate::Form<CostItem>) -> crate::JsonResult<CostFound> {
    Ok(crate::Json(CostFound { id: item.id }))
}

#[cfg(feature = "agent")]
#[crate::routes]
mod cost_derived_routes {
    #[route("/derived-get", get = cost_derived_get, tool = "derived.get", tool_output = CostFound)]
    pub struct Get;

    #[route("/derived-json", post = cost_derived_json, tool(idempotent) = "derived.json", tool_output = CostFound)]
    pub struct Json;

    #[route("/derived-form", post = cost_derived_form, tool(idempotent) = "derived.form", tool_output = CostFound)]
    pub struct Form;
}

/// What an MCP tool call costs a request: `MCP_REQUESTS` (200) `POST`s to an app's MCP endpoint
/// (`App::api` with `Tools::route`, one read tool), in process, one at a time. `MCP_CASE` is the
/// message: `call` (the default), a call the tool answers (its result, the tool's own answer);
/// `unfit`, a call whose arguments do not fit the tool's input (the `isError` result Corten makes in
/// the tool's place); `unknown`, a call to a tool the endpoint does not have (Corten's JSON-RPC
/// error, `-32602`, at `200`); `checked`, the call `call` makes to an endpoint whose tools take a
/// `Caller<McpBearer>`, found in the request's bearer token by its `Identify` (the tool's answer is
/// that caller's, never shared). Two more cases are routes, not the endpoint, for a route's cost to
/// set the endpoint's against: `route`, a handler for the same `POST` that takes the request and
/// answers JSON, and `route-checked`, the same handler taking the same `Caller<McpBearer>` too, so
/// what `checked` adds to `call` compares with what reading a caller adds to a route. With
/// `derived-get`, `derived-json` and `derived-form`, the endpoint's one tool is a route the app
/// also serves (`Tools::from_route`), whose call is a request to it through the app's routes: a
/// `GET` with no parameters, a `POST` of a JSON body and a `POST` of a form. `list` and `derived-list`
/// are `tools/list` to the endpoints of `call` and `derived-get`: a message that is no call, for
/// which an endpoint with a route tool still has the router look for the client's headers a call
/// to one would forward, and drops what it kept. Each message sends only `Content-Type` and
/// `Accept`, which no call forwards; with `MCP_FORWARD` set it also sends `X-Request-Id`, one a
/// call forwards, as a client's `Host`, `Authorization` or `Cookie` would be. With `MCP_ACCESS`
/// set (and feature `log`), the app has its access log on, each event formatted into a sink
/// (`formatted`) or taken and dropped (`none`), as in `log::tests::what_an_access_request_costs`. With
/// `MCP_CDN` set, a staged middleware writes the six caching headers a CDN reads first on every
/// answer, and each answer is checked to keep them (`kept`) or
/// not (`dropped`); with `passed` it is as `dropped`, but the middleware passes a route tool's call on by
/// its `ToolCall`, as that type's documentation says it may. Counted under callgrind at two numbers of requests, as
/// [`what_settling_a_page_costs`] is: `MCP_REQUESTS=1200 LD_PRELOAD=.. valgrind --tool=callgrind
/// <the release test binary> --ignored --exact tests::cache::what_an_mcp_call_costs`, and again at 200.
#[cfg(feature = "agent")]
#[test]
#[ignore]
fn what_an_mcp_call_costs() {
    use crate::agent::Tools;

    /// Whether it passes a route tool's call on.
    struct Cdn(bool);

    impl crate::Middleware for Cdn {
        async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
            if self.0 && req.extensions().get::<crate::agent::ToolCall>().is_some() {
                return next.run(req).await;
            }
            let mut res = next.run(req).await;
            for name in CDN_OVERRIDES {
                res.headers_mut().insert(name, HeaderValue::from_static("public, max-age=60"));
            }
            res
        }
    }

    let requests: usize = std::env::var("MCP_REQUESTS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
    let case = std::env::var("MCP_CASE").unwrap_or_else(|_| "call".to_string());
    let kept = std::env::var("MCP_CDN").ok().map(|cdn| match cdn.as_str() {
        "kept" => true,
        "dropped" | "passed" => false,
        other => panic!("MCP_CDN is kept, passed or dropped, not {other:?}"),
    });
    let passes = std::env::var("MCP_CDN").is_ok_and(|cdn| cdn == "passed");
    let message = match case.as_str() {
        "call" | "checked" | "route" | "route-checked" => {
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"find","arguments":{"id":"7"}}}"#
        }
        "derived-get" => {
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"derived.get","arguments":{}}}"#
        }
        "derived-json" => {
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"derived.json","arguments":{"id":"7"}}}"#
        }
        "derived-form" => {
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"derived.form","arguments":{"id":"7"}}}"#
        }
        "list" | "derived-list" => r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
        "unfit" => r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"find","arguments":{}}}"#,
        "unknown" => r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"lost","arguments":{}}}"#,
        other => panic!("MCP_CASE is call, checked, unfit, unknown, list, route, route-checked, derived-get, derived-json, derived-form or derived-list, not {other:?}"),
    };
    let checked = case == "checked" || case == "route-checked";
    let forward = std::env::var_os("MCP_FORWARD").is_some();
    let route = match case.as_str() {
        "checked" => {
            Tools::new("cost", "1.0")
                .read_tool("find", "Finds an item", |Caller(McpBearer(caller)): Caller<McpBearer>, item: CostItem| async move {
                    Ok(CostFound { id: format!("{caller}:{}", item.id) })
                })
                .route::<()>()
                .0
        }
        // The request is taken whole and dropped, as the endpoint takes it, so the two routes differ
        // by the caller alone.
        "route" => crate::router::post(|request: Request| async move {
            drop(request);
            crate::Media::new("application/json", r#"{"id":"7"}"#.to_string())
        }),
        "route-checked" => crate::router::post(|Caller(McpBearer(caller)): Caller<McpBearer>, request: Request| async move {
            drop(request);
            crate::Media::new("application/json", format!(r#"{{"id":"{caller}:7"}}"#))
        }),
        "derived-get" | "derived-list" => {
            Tools::<()>::new("cost", "1.0").from_route::<cost_derived_routes::Get>().route::<()>().0
        }
        "derived-json" => Tools::<()>::new("cost", "1.0").from_route::<cost_derived_routes::Json>().route::<()>().0,
        "derived-form" => Tools::<()>::new("cost", "1.0").from_route::<cost_derived_routes::Form>().route::<()>().0,
        _ => {
            Tools::new("cost", "1.0")
                .read_tool("find", "Finds an item", |(), item: CostItem| async move { Ok(CostFound { id: item.id }) })
                .route::<()>()
                .0
        }
    };
    let route = crate::Methods::writes(route);
    // A route-derived tool's call reaches its route through the app's routes, so they are mounted.
    let routes = if case.starts_with("derived-") { cost_derived_routes::router() } else { Routes::new() };
    let access = std::env::var("MCP_ACCESS").ok();
    let app = App::new(routes).api::<CostMcp>(|api| api.route::<CostMcp>(route)).access_log(access.is_some());
    let router = if kept.is_some() { app.middleware(Cdn(passes)).router() } else { app.router() };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let run = || {
        runtime.block_on(async {
            for _ in 0..requests {
                let mut req = Request::post("/mcp")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::ACCEPT, "application/json, text/event-stream")
                    .body(Body::from(message))
                    .unwrap();
                if checked {
                    req.headers_mut().insert(header::AUTHORIZATION, HeaderValue::from_static("Bearer ann"));
                }
                if forward {
                    req.headers_mut().insert("x-request-id", HeaderValue::from_static("7"));
                }
                let (parts, body) = router.clone().oneshot(req).await.unwrap().into_parts();
                let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
                assert_eq!(parts.status, StatusCode::OK, "{body}");
                match case.as_str() {
                    "call" => assert!(body.contains(r#""isError":false"#) && body.contains(r#"\"id\":\"7\""#), "{body}"),
                    "checked" => assert!(body.contains(r#""isError":false"#) && body.contains(r#"\"id\":\"ann:7\""#), "{body}"),
                    "route" => assert_eq!(body, r#"{"id":"7"}"#),
                    "route-checked" => assert_eq!(body, r#"{"id":"ann:7"}"#),
                    "derived-get" | "derived-json" | "derived-form" => {
                        assert!(body.contains(r#""isError":false"#) && body.contains(r#"\"id\":\"7\""#), "{body}")
                    }
                    "unfit" => assert!(body.contains(r#""isError":true"#), "{body}"),
                    "list" => assert!(body.contains(r#""name":"find""#), "{body}"),
                    "derived-list" => assert!(body.contains(r#""name":"derived.get""#), "{body}"),
                    _ => assert!(body.contains(r#""code":-32602"#), "{body}"),
                }
                if let Some(kept) = kept {
                    for name in CDN_OVERRIDES {
                        assert_eq!(parts.headers.contains_key(name), kept, "{name}: {body}");
                    }
                }
            }
        })
    };
    match access.as_deref() {
        None => run(),
        #[cfg(feature = "log")]
        Some(sink @ ("formatted" | "none")) => crate::log::tests::counted(sink == "formatted", run),
        Some(other) => panic!("MCP_ACCESS is formatted or none, with feature log, not {other:?}"),
    }
}

/// What a plain route costs a request: `ROUTE_REQUESTS` (200) `GET`s in process, one at a time.
/// `ROUTE_CASE` is `plain` (the default), a route that reads no caller, or `caller`, a route that
/// reads one `Caller`. Counted like [`what_an_mcp_call_costs`].
#[test]
#[ignore]
fn what_a_route_call_costs() {
    #[derive(Clone, Hash)]
    struct CostCaller;

    impl<S: Sync> crate::Identify<S> for CostCaller {
        async fn identify(_: &http::request::Parts, _: &S) -> std::result::Result<Self, crate::Refused> {
            Ok(Self)
        }
    }

    let requests: usize = std::env::var("ROUTE_REQUESTS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
    let case = std::env::var("ROUTE_CASE").unwrap_or_else(|_| "plain".to_string());
    let routes = if case == "caller" {
        Table::new().route("/", get(|_: Caller<CostCaller>| async { "ok" }))
    } else {
        assert_eq!(case, "plain", "ROUTE_CASE is plain or caller");
        Table::new().route("/", get(|| async { "ok" }))
    };
    let router = App::new(Routes::from(routes)).kept_answers(0).router();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        for _ in 0..requests {
            let response = router
                .clone()
                .oneshot(Request::get("/").header(header::ACCEPT, "text/plain").body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(response.into_body().collect().await.unwrap().to_bytes(), "ok");
        }
    });
}

/// What an ordinary `Json<T>` route costs a request: `JSON_ROUTE_REQUESTS` (200) `GET`s in
/// process, one at a time, of a type with one field or, with `JSON_ROUTE_NESTED` set, one that
/// holds three others. Counted like [`what_a_route_call_costs`].
#[cfg(feature = "json")]
#[test]
#[ignore]
fn what_a_json_route_call_costs() {
    #[derive(crate::json::ToJson)]
    struct CostJson {
        id: &'static str,
    }
    #[derive(crate::json::ToJson)]
    struct Price {
        cents: u32,
    }
    #[derive(crate::json::ToJson)]
    struct Seller {
        name: &'static str,
        asks: Vec<Price>,
    }
    #[derive(crate::json::ToJson)]
    struct Nested {
        item: CostJson,
        best: Option<Price>,
        seller: Seller,
    }
    let nested = || async {
        let seller = Seller { name: "ada", asks: vec![Price { cents: 5 }] };
        crate::Json(Nested { item: CostJson { id: "7" }, best: Some(Price { cents: 5 }), seller })
    };

    let requests: usize = std::env::var("JSON_ROUTE_REQUESTS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
    let (path, body) = match std::env::var_os("JSON_ROUTE_NESTED") {
        Some(_) => ("/nested", r#"{"item":{"id":"7"},"best":{"cents":5},"seller":{"name":"ada","asks":[{"cents":5}]}}"#),
        None => ("/", r#"{"id":"7"}"#),
    };
    let table = Table::new().route("/", get(|| async { crate::Json(CostJson { id: "7" }) })).route("/nested", get(nested));
    let router = App::new(Routes::from(table)).kept_answers(0).router();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        for index in 0..requests {
            let response = router
                .clone()
                .oneshot(Request::get(path).header(header::ACCEPT, "application/json").body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            if index == 0 {
                eprintln!("JSON_BODY_BOX_SIZE={}", response.body().boxed_size());
            }
            assert_eq!(response.into_body().collect().await.unwrap().to_bytes(), body);
        }
    });
}

/// What a request costs on Corten's own connection after a step that gives a value
/// (`serve_wrapped_with`, whose every request carries a `ConnectionInfo`): `WRAPPED_REQUESTS` (200)
/// `GET`s of a route that answers text, one at a time on one kept-alive connection, its client in
/// the same thread. Counted like [`what_an_mcp_call_costs`], in a build with and without `agent`.
#[test]
#[ignore]
fn what_a_wrapped_request_costs() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let requests: usize = std::env::var("WRAPPED_REQUESTS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let app = App::new(Routes::from(Table::new().route("/", get(|| async { "ok" })))).kept_answers(0);
        let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
        let addr = listeners[0].local_addr().unwrap();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let step = |io| std::future::ready(Ok::<_, std::convert::Infallible>((io, "handshake")));
        let server = tokio::spawn(crate::app::run_wrapped_with(listeners, step, app, async {
            let _ = stopped.await;
        }));
        let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
        let (mut answer, mut chunk) = (Vec::new(), [0u8; 1024]);
        for _ in 0..requests {
            client.write_all(b"GET / HTTP/1.1\r\nhost: localhost\r\naccept: text/plain\r\n\r\n").await.unwrap();
            answer.clear();
            while !answer.ends_with(b"\r\n\r\nok") {
                let read = client.read(&mut chunk).await.unwrap();
                assert!(read > 0, "the connection closed: {}", String::from_utf8_lossy(&answer));
                answer.extend_from_slice(&chunk[..read]);
            }
            assert!(answer.starts_with(b"HTTP/1.1 200 "), "{}", String::from_utf8_lossy(&answer));
        }
        drop(client);
        stop.send(()).unwrap();
        server.await.unwrap().unwrap();
    });
}

/// The error page of its own an app has in [`what_settling_a_page_costs`]'s `custom` case.
async fn settle_error_page(_: Failure, req: Req) -> HtmlResult {
    req.test_page("Missing", html! { <p>"Nothing here."</p> })
}

/// The layout read of [`what_settling_a_page_costs`]'s `fill` case: a count, in at once.
struct SettleCount;

impl crate::LayoutRead for SettleCount {
    type Value = u32;

    fn start(&self, _: &http::request::Parts) -> Option<impl std::future::Future<Output = u32> + Send + 'static> {
        Some(async { 3 })
    }

    fn view(count: &u32) -> impl Render + '_ {
        html! { <span>{*count}</span> }
    }
}

/// The page of [`what_settling_a_page_costs`]'s `fill` case: an ordinary page with the count's
/// place, whose body fails as it is read to be filled.
async fn settle_fill_fails(req: Req) -> Response {
    let page = req.page::<crate::ForOne>(html! {
        <html>
            <head>
                <title>"Fill"</title>
                <Corten />
            </head>
            <body>
                <header>"Count "{crate::later::<SettleCount>()}</header>
                <main><p>"fill"</p></main>
            </body>
        </html>
    });
    let (head, _) = page.into_response().into_parts();
    let body = Body::from_stream(futures_util::stream::iter([Err::<bytes::Bytes, _>(std::io::Error::other("cut off"))]));
    Response::from_parts(head, body)
}

#[tokio::test]
async fn tag_canonicalizes_a_drained_whole_body() {
    use http_body::Body as _;

    let mut body = Body::from("already read");
    assert_eq!(body.frame().await.unwrap().unwrap().into_data().unwrap(), "already read");
    assert!(body.is_end_stream());
    assert!(body.held().unwrap().is_empty());
    assert_ne!(body.boxed_size(), 0);

    let tagged = crate::cache::tag(Response::new(body), &[], None, crate::stage::Words::NONE, false).await;
    let empty = crate::cache::tag(Response::new(Body::empty()), &[], None, crate::stage::Words::NONE, false).await;
    assert_eq!(tagged.headers()[header::ETAG], empty.headers()[header::ETAG]);
    assert_eq!(tagged.body().boxed_size(), 0);
}

#[tokio::test]
async fn tag_an_empty_body() {
    use http_body::Body as _;

    let fresh = || Response::new(Body::empty());
    assert!(fresh().body().held().unwrap().is_empty());
    let tagged = crate::cache::tag(fresh(), &[], None, crate::stage::Words::NONE, false).await;
    assert_eq!(tagged.status(), StatusCode::OK);
    assert!(tagged.body().is_end_stream());
    assert_eq!(tagged.body().size_hint().exact(), Some(0));
    assert_eq!(tagged.body().boxed_size(), 0);
    let tag = tagged.headers()[header::ETAG].clone();
    let again = crate::cache::tag(fresh(), std::slice::from_ref(&tag), None, crate::stage::Words::NONE, false).await;
    assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(again.headers()[header::ETAG], tag);
    assert_eq!(again.body().size_hint().exact(), None);
}

#[tokio::test]
async fn tag_agrees_for_held_bytes_and_several_frames_with_an_exact_size() {
    use bytes::Bytes;
    use http_body::{Body as _, Frame, SizeHint};
    use std::{
        convert::Infallible,
        pin::Pin,
        task::{Context, Poll},
    };

    struct Frames(std::array::IntoIter<Bytes, 2>);
    impl http_body::Body for Frames {
        type Data = Bytes;
        type Error = Infallible;

        fn poll_frame(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
            Poll::Ready(self.0.next().map(|bytes| Ok(Frame::data(bytes))))
        }

        fn size_hint(&self) -> SizeHint {
            SizeHint::with_exact(self.0.as_slice().iter().map(|bytes| bytes.len() as u64).sum())
        }
    }

    let answer =
        |body| Response::builder().header(header::CONTENT_TYPE, "text/plain").header("corten-test", "value").body(body).unwrap();
    let frames = || Body::new(Frames([Bytes::from_static(b"hello "), Bytes::from_static(b"world")].into_iter()));
    assert_eq!(frames().size_hint().exact(), Some(11));
    assert!(frames().held().is_none());
    // Only a request that names a tag has a body Corten does not hold read for one (#2560).
    let unread = crate::cache::tag(answer(frames()), &[], None, crate::stage::Words::NONE, false).await;
    assert!(!unread.headers().contains_key(header::ETAG));
    assert!(unread.body().held().is_none());
    let other = [HeaderValue::from_static("W/\"0000000000000000\"")];
    let multi = crate::cache::tag(answer(frames()), &other, None, crate::stage::Words::NONE, false).await;
    let whole = crate::cache::tag(answer(Body::from("hello world")), &other, None, crate::stage::Words::NONE, false).await;
    assert_eq!(multi.headers(), whole.headers());
    assert!(multi.body().held().is_none(), "what the tag read stays out of compression");
    assert_eq!(multi.headers()[header::ETAG], whole.headers()[header::ETAG]);

    let distinct = crate::cache::tag(answer(Body::from("hello there")), &[], None, crate::stage::Words::NONE, false).await;
    assert_ne!(whole.headers()[header::ETAG], distinct.headers()[header::ETAG]);
    for response in [whole, multi] {
        let mut body = response.into_body();
        assert_eq!(body.frame().await.unwrap().unwrap().into_data().unwrap(), "hello world");
        assert!(body.frame().await.is_none());
    }
}

/// An app's own body of exact size that Corten does not hold whole: its data in one frame, then
/// an `x-result: complete` trailer, or nothing ever when `pending`.
struct Exact {
    data: Option<bytes::Bytes>,
    trailers: bool,
    pending: bool,
}

impl Exact {
    fn body(length: usize, pending: bool) -> Body {
        Body::new(Exact { data: Some(bytes::Bytes::from(vec![b'x'; length])), trailers: true, pending })
    }
}

impl http_body::Body for Exact {
    type Data = bytes::Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<bytes::Bytes>, std::convert::Infallible>>> {
        if self.pending {
            return std::task::Poll::Pending;
        }
        let frame = if let Some(bytes) = self.data.take() {
            Some(http_body::Frame::data(bytes))
        } else if std::mem::take(&mut self.trailers) {
            let mut trailers = HeaderMap::new();
            trailers.insert("x-result", HeaderValue::from_static("complete"));
            Some(http_body::Frame::trailers(trailers))
        } else {
            None
        };
        std::task::Poll::Ready(frame.map(Ok))
    }

    fn size_hint(&self) -> http_body::SizeHint {
        http_body::SizeHint::with_exact(self.data.as_ref().map_or(0, |bytes| bytes.len() as u64))
    }
}

/// An app's body of exact size that Corten does not hold whole is not read for a tag when the
/// request only accepts a coding, is a `HEAD`, or has an `If-None-Match` that names no tag
/// (#2560): its head leaves before its body ends, with no tag and no coding, and its body keeps
/// the trailer frames, with the default `private` `Cache-Control` as with `no-store`. A request
/// that names a tag has it read (its documented wait), is sent it tagged and uncoded, as read,
/// without its trailers, and a `304` for its tag.
#[tokio::test(start_paused = true)]
async fn an_unheld_exact_body_is_read_for_a_tag_only_when_the_request_names_one() {
    use http_body::Body as _;

    const LENGTH: usize = 4096;
    let answer = |pending: bool, no_store: bool| {
        move || async move {
            let mut res =
                Response::builder().header(header::CONTENT_TYPE, "text/plain; charset=utf-8").header(header::TRAILER, "x-result");
            if no_store {
                res = res.header(header::CACHE_CONTROL, "no-store");
            }
            res.body(Exact::body(LENGTH, pending)).unwrap()
        }
    };
    let routes = Table::new()
        .route("/pending", get(answer(true, false)))
        .route("/pending/no-store", get(answer(true, true)))
        .route("/ready", get(answer(false, false)))
        .route("/ready/no-store", get(answer(false, true)));
    let router = App::new(Routes::from(routes)).router();
    let ask = |method: &'static str, uri: &'static str, coding: &'static str, tag: Option<&HeaderValue>| {
        let mut req = Request::builder().method(method).uri(uri).header(header::ACCEPT_ENCODING, coding);
        if let Some(tag) = tag {
            req = req.header(header::IF_NONE_MATCH, tag);
        }
        let res = router.clone().oneshot(req.body(Body::empty()).unwrap());
        async move { tokio::time::timeout(Duration::from_millis(500), res).await.ok().map(Result::unwrap) }
    };
    let whole = vec![b'x'; LENGTH];
    let mut wrong = Vec::new();
    for uri in ["/pending", "/pending/no-store", "/ready", "/ready/no-store"] {
        for coding in ["identity", "gzip"] {
            for method in ["GET", "HEAD"] {
                let case = format!("{method} {uri}, {coding}");
                let Some(res) = ask(method, uri, coding, None).await else {
                    wrong.push(format!("{case}: the head waited for the body"));
                    continue;
                };
                let headers = res.headers();
                if res.status() != StatusCode::OK {
                    wrong.push(format!("{case}: {}", res.status()));
                }
                for name in [header::CONTENT_ENCODING, header::ETAG] {
                    if let Some(value) = headers.get(&name) {
                        wrong.push(format!("{case}: {name} {value:?}"));
                    }
                }
                if method == "GET" && uri.starts_with("/ready") {
                    assert_eq!(headers[header::TRAILER], "x-result");
                    let (data, trailers, failed) = frames_of(res.into_body()).await;
                    if failed || data.concat() != whole {
                        wrong.push(format!("{case}: the body changed"));
                    }
                    if trailers.is_none_or(|trailers| trailers["x-result"] != "complete") {
                        wrong.push(format!("{case}: the trailers were lost"));
                    }
                }
            }
        }
    }
    // An `If-None-Match` that names no tag matches nothing, so the body is not read for one.
    for nothing in ["", ",", " , ,", "garbage", "garbage, W/\"0000000000000000\""] {
        let case = format!("If-None-Match {nothing:?}");
        let nothing = HeaderValue::from_static(nothing);
        let Some(res) = ask("GET", "/pending", "gzip", Some(&nothing)).await else {
            wrong.push(format!("{case}: the head waited for the body"));
            continue;
        };
        if res.status() != StatusCode::OK || res.headers().contains_key(header::ETAG) {
            wrong.push(format!("{case}: {}, {:?}", res.status(), res.headers().get(header::ETAG)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // A request that names a tag, even one that does not match, has the body read for its tag.
    let other = HeaderValue::from_static("W/\"0000000000000000\"");
    let res = ask("GET", "/ready", "gzip", Some(&other)).await.expect("a ready body is read at once");
    assert_eq!(res.status(), StatusCode::OK);
    assert!(!res.headers().contains_key(header::CONTENT_ENCODING), "{:?}", res.headers());
    assert!(!res.headers().contains_key(header::TRAILER), "{:?}", res.headers());
    let tag = res.headers()[header::ETAG].clone();
    assert_eq!(res.body().size_hint().exact(), Some(LENGTH as u64));
    let (data, trailers, failed) = frames_of(res.into_body()).await;
    assert!(!failed && trailers.is_none());
    assert_eq!(data.concat(), whole);
    let res = ask("GET", "/ready", "gzip", Some(&tag)).await.expect("a ready body is read at once");
    assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(res.headers()[header::ETAG], tag);
    assert!(!res.headers().contains_key(header::TRAILER), "{:?}", res.headers());
}

/// A body of exact size that Corten does not hold whole is read for a tag only up to
/// [`crate::cache::READ_FOR_A_TAG`] (#3120). One whose size is more is not read at all for a
/// request that names a tag or is `*`: its head leaves before its body ends, untagged and uncoded,
/// and its body keeps its trailers, as for the request without the condition. One of the bound
/// itself is still read and tagged, and `*` gets its `304` with the tag. One that says it is
/// smaller and goes on past the bound is read no further than the bound and a frame, and fails as
/// read: an empty `private, no-store` answer.
#[tokio::test(start_paused = true)]
async fn an_unheld_exact_body_past_the_bound_is_not_read_for_a_tag() {
    use http_body::Body as _;
    use std::sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Arc,
    };

    const BOUND: usize = crate::cache::READ_FOR_A_TAG;
    const PIECE: usize = 256 << 10;

    /// Says it has `said` bytes left, whatever it has given, and gives `left` frames of `PIECE`.
    struct Overlong {
        said: u64,
        left: usize,
        given: Arc<AtomicUsize>,
    }

    impl http_body::Body for Overlong {
        type Data = bytes::Bytes;
        type Error = std::convert::Infallible;

        fn poll_frame(
            mut self: std::pin::Pin<&mut Self>,
            _: &mut std::task::Context<'_>,
        ) -> std::task::Poll<Option<Result<http_body::Frame<bytes::Bytes>, std::convert::Infallible>>> {
            if self.left == 0 {
                return std::task::Poll::Ready(None);
            }
            self.left -= 1;
            self.given.fetch_add(PIECE, Relaxed);
            std::task::Poll::Ready(Some(Ok(http_body::Frame::data(bytes::Bytes::from(vec![b'y'; PIECE])))))
        }

        fn size_hint(&self) -> http_body::SizeHint {
            http_body::SizeHint::with_exact(self.said)
        }
    }

    let given = Arc::new(AtomicUsize::new(0));
    let overlong = Arc::clone(&given);
    let answer = |length: usize, pending: bool| {
        move || async move {
            Response::builder()
                .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
                .header(header::TRAILER, "x-result")
                .body(Exact::body(length, pending))
                .unwrap()
        }
    };
    let routes = Table::new()
        .route("/over/pending", get(answer(BOUND + 1, true)))
        .route("/over/ready", get(answer(BOUND + 1, false)))
        .route("/bound", get(answer(BOUND, false)))
        .route(
            "/overlong",
            get(move || {
                let given = Arc::clone(&overlong);
                async move {
                    let body = Body::new(Overlong { said: 16, left: 3 * BOUND / PIECE, given });
                    Response::builder().header(header::CONTENT_TYPE, "text/plain; charset=utf-8").body(body).unwrap()
                }
            }),
        );
    let router = App::new(Routes::from(routes)).router();
    let ask = |method: &'static str, uri: &'static str, condition: &'static str| {
        let req = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::ACCEPT_ENCODING, "gzip")
            .header(header::IF_NONE_MATCH, condition);
        let res = router.clone().oneshot(req.body(Body::empty()).unwrap());
        async move { tokio::time::timeout(Duration::from_millis(500), res).await.ok().map(Result::unwrap) }
    };
    const OTHER: &str = "W/\"0000000000000000\"";
    for condition in [OTHER, "*"] {
        for method in ["GET", "HEAD"] {
            let case = format!("{method}, If-None-Match {condition}");
            let res =
                ask(method, "/over/pending", condition).await.unwrap_or_else(|| panic!("{case}: the head waited for the body"));
            assert_eq!(res.status(), StatusCode::OK, "{case}");
            for name in [header::ETAG, header::CONTENT_ENCODING] {
                assert!(!res.headers().contains_key(&name), "{case}: {:?}", res.headers());
            }
            assert_eq!(res.headers()[header::TRAILER], "x-result", "{case}");
        }
        let res = ask("GET", "/over/ready", condition).await.expect("a ready body");
        assert_eq!(res.status(), StatusCode::OK, "{condition}");
        assert!(!res.headers().contains_key(header::ETAG), "{condition}: {:?}", res.headers());
        assert!(!res.headers().contains_key(header::CONTENT_ENCODING), "{condition}: {:?}", res.headers());
        assert_eq!(res.body().size_hint().exact(), Some(BOUND as u64 + 1));
        let (data, trailers, failed) = frames_of(res.into_body()).await;
        assert!(!failed);
        assert_eq!(data.concat(), vec![b'x'; BOUND + 1]);
        assert_eq!(trailers.expect("the body keeps its trailers")["x-result"], "complete");
    }

    let res = ask("GET", "/bound", OTHER).await.expect("a ready body is read at once");
    assert_eq!(res.status(), StatusCode::OK);
    let tag = res.headers().get(header::ETAG).cloned().expect("a body of the bound is read for its tag");
    assert!(!res.headers().contains_key(header::TRAILER), "{:?}", res.headers());
    let (data, trailers, failed) = frames_of(res.into_body()).await;
    assert!(!failed && trailers.is_none());
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].len(), BOUND);
    let res = ask("GET", "/bound", "*").await.expect("a ready body is read at once");
    assert_eq!(res.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(res.headers()[header::ETAG], tag, "the 304 to * says the tag the 200 would");

    let res = ask("GET", "/overlong", OTHER).await.expect("a ready body is read at once");
    assert!(given.load(Relaxed) <= BOUND + PIECE, "read {} bytes past a bound of {BOUND}", given.load(Relaxed));
    assert_eq!(res.status(), StatusCode::OK);
    assert!(!res.headers().contains_key(header::ETAG), "{:?}", res.headers());
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store");
    assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
}

/// An event stream of exact size that Corten does not hold whole (an app's own `Body::new`)
/// goes out as such a body of another type does: uncoded, with its length and its trailers,
/// whatever coding the request accepts, and uncoded as read after a tag that did not match. An
/// event stream of no stated size is still coded one event at a time.
#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn an_unheld_exact_event_stream_is_sent_uncoded() {
    use http_body::Body as _;

    const LENGTH: usize = 4096;
    let events = |exact: bool| {
        move || async move {
            let body = if exact {
                Exact::body(LENGTH, false)
            } else {
                let event = Ok::<_, std::io::Error>(bytes::Bytes::from(format!("data: {}\n\n", "x".repeat(LENGTH))));
                Body::from_stream(futures_util::stream::iter([event]))
            };
            crate::response::Response::builder().header(header::CONTENT_TYPE, "text/event-stream").body(body).unwrap()
        }
    };
    let routes = Table::new().route("/exact", get(events(true))).route("/stream", get(events(false)));
    let router = App::new(Routes::from(routes)).router();
    let ask = |uri: &'static str, tag: Option<&'static str>| {
        let mut req = Request::get(uri).header(header::ACCEPT_ENCODING, "gzip");
        if let Some(tag) = tag {
            req = req.header(header::IF_NONE_MATCH, tag);
        }
        router.clone().oneshot(req.body(Body::empty()).unwrap())
    };
    let whole = vec![b'x'; LENGTH];
    let res = ask("/exact", None).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(!res.headers().contains_key(header::CONTENT_ENCODING), "{:?}", res.headers());
    assert_eq!(res.body().size_hint().exact(), Some(LENGTH as u64));
    let (data, trailers, failed) = frames_of(res.into_body()).await;
    assert!(!failed);
    assert_eq!(data.concat(), whole);
    assert_eq!(trailers.expect("the body keeps its trailers")["x-result"], "complete");
    // The tag stage reads it for a tag the request names, which does not match.
    let res = ask("/exact", Some("W/\"0000000000000000\"")).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(res.headers().contains_key(header::ETAG), "{:?}", res.headers());
    assert!(!res.headers().contains_key(header::CONTENT_ENCODING), "{:?}", res.headers());
    assert_eq!(res.body().size_hint().exact(), Some(LENGTH as u64));
    let (data, _, failed) = frames_of(res.into_body()).await;
    assert!(!failed);
    assert_eq!(data.concat(), whole);
    let res = ask("/stream", None).await.unwrap();
    assert_eq!(res.headers()[header::CONTENT_ENCODING], "gzip");
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn relayed_head_of_an_exact_unheld_body_matches_get() {
    relayed_head_matches_get(true, true).await;
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn relayed_head_of_an_unsized_body_matches_get() {
    relayed_head_matches_get(false, true).await;
    // The outer router alone negotiates the event stream's coding.
    relayed_head_matches_get(false, false).await;
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn an_outer_coder_can_send_the_empty_member_when_a_get_borrows_an_inner_head() {
    use std::io::Read;

    let mut body = Body::from_stream(futures_util::stream::iter([Ok::<_, std::io::Error>("event")]));
    body.empty_for_head();
    let res = Response::builder().header(header::CONTENT_TYPE, "text/event-stream").body(body).unwrap();
    let mut offer = HeaderMap::new();
    offer.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("gzip"));
    let res = crate::compress::finish(res, crate::compress::negotiate(&offer), None, None, 0);
    assert_eq!(res.headers()[header::CONTENT_ENCODING], "gzip");
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    assert!(bytes.starts_with(&[0x1f, 0x8b]), "the empty gzip member is present");
    assert_eq!(flate2::read::GzDecoder::new(bytes.as_ref()).read_to_end(&mut Vec::new()).unwrap(), 0);
}

#[cfg(feature = "compress-rust")]
fn event_table(exact: bool) -> Table {
    let route = get(move || async move {
        let body = if exact {
            Exact::body(4096, false)
        } else {
            Body::from_stream(futures_util::stream::iter([Ok::<_, std::io::Error>("data: hello\n\n")]))
        };
        Response::builder().header(header::CONTENT_TYPE, "text/event-stream").body(body).unwrap()
    });
    Table::new().route("/", route)
}

#[cfg(feature = "compress-rust")]
fn relayed_events(exact: bool, inner_stages: bool) -> App<RelaysAnotherApp> {
    let inner = event_table(exact);
    let inner = if inner_stages { App::new(Routes::from(inner)).router() } else { Router::from(inner) };
    App::new(Routes::from(Table::new().route("/", get(|| async { "not relayed" })))).middleware(RelaysAnotherApp(inner))
}

/// Count 1,200 requests less 200 under Callgrind, as for the router_cost integration probe.
#[cfg(feature = "compress-rust")]
#[tokio::test]
#[ignore]
async fn relayed_head_cost() {
    let exact = std::env::var_os("EXACT_HEAD").is_some();
    let router = match std::env::var("HEAD_ROUTE").as_deref() {
        Err(_) => relayed_events(exact, true).router(),
        Ok("outer") => relayed_events(exact, false).router(),
        Ok("direct") => App::new(Routes::from(event_table(exact))).router(),
        Ok("held") => App::new(Routes::from(Table::new().route("/", get(|| async { "held" })))).router(),
        Ok(other) => panic!("unknown HEAD_ROUTE: {other}"),
    };
    let count: usize = std::env::var("ROUTER_REQUESTS").unwrap().parse().unwrap();
    for _ in 0..count {
        let req = Request::head("/").header(header::ACCEPT_ENCODING, "gzip").body(Body::empty()).unwrap();
        let res = router.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        std::hint::black_box(res);
    }
}

#[cfg(feature = "compress-rust")]
async fn relayed_head_matches_get(exact: bool, inner_stages: bool) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let outer = relayed_events(exact, inner_stages);
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, outer, async {
        let _ = stopped.await;
    }));

    for offer in ["gzip", "identity"] {
        for method in ["GET", "HEAD"] {
            let mut socket = tokio::net::TcpStream::connect(addr).await.unwrap();
            let request = format!("{method} / HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nAccept-Encoding: {offer}\r\n\r\n");
            socket.write_all(request.as_bytes()).await.unwrap();
            let mut wire = Vec::new();
            tokio::time::timeout(Duration::from_secs(5), socket.read_to_end(&mut wire)).await.unwrap().unwrap();
            let mut fields = [httparse::EMPTY_HEADER; 64];
            let mut res = httparse::Response::new(&mut fields);
            let end = res.parse(&wire).unwrap().unwrap();
            assert_eq!(res.code, Some(200));
            let field = |name| res.headers.iter().find(|h| h.name.eq_ignore_ascii_case(name)).map(|h| h.value);
            let framing = (field("content-length"), field("content-encoding"), field("transfer-encoding"));
            assert_eq!(wire.len() == end, method == "HEAD", "{method} {offer}: content");
            assert_eq!(
                framing,
                (
                    exact.then_some(b"4096".as_slice()),
                    (!exact && offer == "gzip").then_some(b"gzip".as_slice()),
                    (!exact).then_some(b"chunked".as_slice())
                ),
                "{method} {offer}"
            );
        }
    }
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn an_unheld_empty_event_stream_stays_uncoded_after_a_tag_miss() {
    use http_body::Body as _;

    let routes = Table::new().route(
        "/",
        get(|| async {
            Response::builder().header(header::CONTENT_TYPE, "text/event-stream").body(Exact::body(0, false)).unwrap()
        }),
    );
    let router = App::new(Routes::from(routes)).router();
    for conditional in [false, true] {
        let mut req = Request::get("/").header(header::ACCEPT_ENCODING, "gzip");
        if conditional {
            req = req.header(header::IF_NONE_MATCH, "\"not-this-tag\"");
        }
        let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers().contains_key(header::ETAG), conditional);
        assert!(!res.headers().contains_key(header::CONTENT_ENCODING), "conditional={conditional}: {:?}", res.headers());
        assert_eq!(res.body().size_hint().exact(), Some(0));
        assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
    }
}

/// The empty answer sent in place of an event stream whose body failed as it was read for a tag
/// is not coded either, whatever coding the request accepts: it was never the app's whole body.
#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn the_empty_answer_for_a_failed_event_stream_tag_read_is_not_coded() {
    let routes = Table::new().route(
        "/",
        get(|| async {
            crate::response::Response::builder()
                .header(header::CONTENT_TYPE, "text/event-stream")
                .body(Body::new(CutOff))
                .unwrap()
        }),
    );
    let router = App::new(Routes::from(routes)).router();
    let req = Request::get("/")
        .header(header::ACCEPT_ENCODING, "gzip")
        .header(header::IF_NONE_MATCH, "W/\"0000000000000000\"")
        .body(Body::empty())
        .unwrap();
    let res = router.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(!res.headers().contains_key(header::CONTENT_ENCODING), "{:?}", res.headers());
    assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store");
    assert!(res.into_body().collect().await.unwrap().to_bytes().is_empty());
}

/// The empty answer sent in place of one whose body failed as it was read for a tag is not sent
/// in that answer's transfer coding: over HTTP/1 it says no `Transfer-Encoding` and its empty body
/// is all there is on the wire.
#[tokio::test]
async fn the_empty_answer_for_a_failed_tag_read_drops_the_transfer_coding() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let routes = Table::new().route(
        "/",
        get(|| async {
            crate::response::Response::builder()
                .header(header::CONTENT_TYPE, "text/plain")
                .header(header::TRANSFER_ENCODING, "gzip, chunked")
                .body(Body::new(CutOff))
                .unwrap()
        }),
    );
    let listeners = crate::app::bind(Some("127.0.0.1"), 0).await.unwrap();
    let addr = listeners[0].local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(crate::app::run(listeners, crate::app::plain, App::new(Routes::from(routes)), async {
        let _ = stopped.await;
    }));
    let mut socket = tokio::net::TcpStream::connect(addr).await.unwrap();
    let ask = format!(
        "GET / HTTP/1.1\r\nHost: {addr}\r\nConnection: close, TE\r\nTE: gzip\r\nIf-None-Match: W/\"0000000000000000\"\r\n\r\n"
    );
    socket.write_all(ask.as_bytes()).await.unwrap();
    let mut wire = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), socket.read_to_end(&mut wire)).await.unwrap().unwrap();
    let end = wire.windows(4).position(|part| part == b"\r\n\r\n").expect("complete response head");
    let head = std::str::from_utf8(&wire[..end]).unwrap().to_ascii_lowercase();
    assert!(head.starts_with("http/1.1 200 "), "{head}");
    assert!(!head.contains("transfer-encoding:"), "{head}");
    assert!(head.contains("cache-control: private, no-store\r\n"), "{head}");
    assert_eq!(&wire[end + 4..], b"", "{head}");
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn compression_distinguishes_held_bytes_from_exact_frame_bodies() {
    use crate::compress::{encode, finish, negotiate, Coding, Level};
    use bytes::Bytes;
    use http_body::Body as _;

    let left = Bytes::from("first piece\n".repeat(100));
    let right = Bytes::from("second piece\n".repeat(100));
    let original = [left.as_ref(), right.as_ref()].concat();
    let length = original.len() as u64;
    let mut headers = HeaderMap::new();
    headers.insert(header::ACCEPT_ENCODING, http::HeaderValue::from_static("gzip"));
    let accepts = negotiate(&headers);
    let expected = encode(Coding::Gzip, &original, Level::Fast);
    let make = |body| {
        Response::builder()
            .header(header::CONTENT_TYPE, "text/plain")
            .header(header::CONTENT_LENGTH, length)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::ETAG, "\"example\"")
            .header(header::VARY, "accept-language")
            .body(body)
            .unwrap()
    };
    let mut frames = Frames::new(&[], None);
    frames.length = length;
    frames.frames.extend([left, right].map(|bytes| Ok(http_body::Frame::data(bytes))));
    let whole = finish(make(Body::from(original.clone())), accepts, None, None, 0);
    let split = finish(make(Body::new(frames)), accepts, None, None, 0);
    for res in [&whole, &split] {
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(res.headers()[header::CONTENT_TYPE], "text/plain");
        let vary: Vec<_> = res.headers().get_all(header::VARY).iter().map(|line| line.to_str().unwrap()).collect();
        assert_eq!(vary, ["accept-language", "accept-encoding"]);
    }
    let (parts, body) = whole.into_parts();
    assert_eq!(parts.headers[header::CONTENT_ENCODING], "gzip");
    assert_eq!(parts.headers[header::ETAG], "W/\"example\"");
    assert!(!parts.headers.contains_key(header::CONTENT_LENGTH));
    assert!(!parts.headers.contains_key(header::ACCEPT_RANGES));
    assert_eq!(body.size_hint().exact(), Some(expected.len() as u64), "the compressed body must advertise its exact length");
    assert_eq!(body.collect().await.unwrap().to_bytes().as_ref(), expected.as_slice(), "the compressed bytes changed");
    let (parts, mut body) = split.into_parts();
    assert!(!parts.headers.contains_key(header::CONTENT_ENCODING));
    assert_eq!(parts.headers[header::ETAG], "\"example\"");
    assert_eq!(parts.headers[header::CONTENT_LENGTH], length.to_string());
    assert_eq!(parts.headers[header::ACCEPT_RANGES], "bytes");
    assert_eq!(body.size_hint().exact(), Some(length));
    let first = body.frame().await.unwrap().unwrap().into_data().unwrap();
    let second = body.frame().await.unwrap().unwrap().into_data().unwrap();
    assert_eq!([first.as_ref(), second.as_ref()].concat(), original);
    assert!(body.frame().await.is_none());
}

#[cfg(feature = "compress-rust")]
#[tokio::test]
async fn compression_leaves_empty_and_drained_bodies_uncoded() {
    use crate::compress::{finish, negotiate};
    use http_body::Body as _;

    let mut headers = HeaderMap::new();
    headers.insert(header::ACCEPT_ENCODING, http::HeaderValue::from_static("gzip"));
    let accepts = negotiate(&headers);
    let mut drained = Body::from("held");
    assert_eq!(drained.frame().await.unwrap().unwrap().into_data().unwrap(), "held");
    for body in [Body::empty(), drained] {
        let res = Response::builder().header(header::CONTENT_TYPE, "text/plain").body(body).unwrap();
        let answer = finish(res, accepts, None, None, 0);
        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(answer.headers()[header::VARY], "accept-encoding");
        assert!(!answer.headers().contains_key(header::CONTENT_ENCODING));
        assert!(answer.body().is_end_stream());
        assert_eq!(answer.body().size_hint().exact(), Some(0));
    }
}

// zstd: the coding a held value is compressed in per request, beside its stored brotli.
#[cfg(all(feature = "compress", feature = "json"))]
#[tokio::test]
async fn tag_leaves_a_held_values_stored_form_available_to_compression() {
    use crate::compress::{finish, negotiate};
    use crate::json::Raw;

    let json = format!("[{}0]", "1,".repeat(2048));
    let raw = Raw::new(json).unwrap();
    let fresh = || crate::JsonResponse::from(crate::Json(raw.clone())).into_response();
    let mut request = http::HeaderMap::new();
    request.insert(header::ACCEPT_ENCODING, http::HeaderValue::from_static("br, zstd"));
    let accepts = negotiate(&request);
    assert_eq!(finish(fresh(), accepts, None, None, 0).headers()[header::CONTENT_ENCODING], "zstd");
    finish(fresh(), accepts, None, None, 0);
    raw.wait_stored();
    let stored = finish(fresh(), accepts, None, None, 0);
    assert_eq!(stored.headers()[header::CONTENT_ENCODING], "br");
    let stored = stored.into_body().collect().await.unwrap().to_bytes();

    let tagged = crate::cache::tag(fresh(), &[], None, crate::stage::Words::NONE, false).await;
    assert_eq!(tagged.body().held().unwrap().as_ptr(), raw.as_bytes().as_ptr());
    let tag = tagged.headers()[header::ETAG].clone();
    let sent = finish(tagged, accepts, None, None, 0);
    assert_eq!(sent.headers()[header::CONTENT_ENCODING], "br");
    assert_eq!(sent.headers()[header::ETAG], tag);
    assert_eq!(sent.into_body().collect().await.unwrap().to_bytes(), stored);

    // A slice of the same allocation has the same pointer, but is not the stored value.
    let mut changed = fresh();
    let original = changed.body().held().unwrap();
    let shortened = original.slice(..original.len() - 1);
    assert_eq!(shortened.as_ptr(), original.as_ptr());
    *changed.body_mut() = Body::from(shortened.clone());
    let sent = finish(changed, accepts, None, None, 0);
    assert_eq!(sent.headers()[header::CONTENT_ENCODING], "zstd");
    let coded = sent.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(zstd::bulk::decompress(&coded, shortened.len()).unwrap(), shortened.as_ref());
}

/// A body that says it is 4 KiB long and fails as it is read: a page Corten cannot send.
struct CutOff;

impl http_body::Body for CutOff {
    type Data = bytes::Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<std::result::Result<http_body::Frame<bytes::Bytes>, std::io::Error>>> {
        std::task::Poll::Ready(Some(Err(std::io::Error::other("cut off"))))
    }

    fn size_hint(&self) -> http_body::SizeHint {
        http_body::SizeHint::with_exact(4096)
    }
}

/// A body that fails while Corten reads it to make an ETag becomes an empty no-store answer,
/// directly and through an inline relay that rewrites Cache-Control. A custom body Corten does
/// not need to tag keeps its own headers and reports the error when the body is read, even if
/// the client accepts compression.
#[tokio::test]
async fn a_failed_tag_read_is_not_cached_but_compression_does_not_read_a_custom_body() {
    let cut = |kind: &'static str, tag: Option<&'static str>| {
        move || async move {
            let mut res = Response::builder().header(header::CONTENT_TYPE, kind).header(header::TRAILER, "x-result");
            if let Some(tag) = tag {
                res = res.header(header::ETAG, tag);
            }
            res.body(Body::new(CutOff)).unwrap()
        }
    };
    let router = App::new(Routes::from(Table::new().route("/page", get(cut("text/html; charset=utf-8", None)))))
        .api::<ApiItems>(|items| items.route::<ApiItem>(crate::Methods::reads(get(cut("application/json", Some("\"v1\""))))))
        .middleware(CdnRecaches(Some("public, max-age=60")))
        .router();
    // The same answers asked for inline by another app, whose middleware rewrites the empty
    // answer's `Cache-Control`: still `private, no-store`, by its mark.
    let other = App::new(Routes::from(Table::new().route("/page", get(cut("text/html; charset=utf-8", None)))))
        .api::<ApiItems>(|items| items.route::<ApiItem>(crate::Methods::reads(get(cut("application/json", Some("\"v1\""))))))
        .router();
    let relaying = App::new(Routes::from(Table::new().route("/page", get(|| async { "home" }))))
        .api::<ApiItems>(|items| items.route::<ApiItem>(crate::Methods::reads(get(|| async { "item" }))))
        .middleware((CdnRecaches(Some("public, max-age=60")), RelaysAnotherApp(other)))
        .router();
    let mut wrong = Vec::new();
    for (router, how) in [(&router, "direct"), (&relaying, "relayed inline")] {
        let asked = &[("if-none-match", "W/\"0000000000000000\"")];
        let (status, headers, body) = sent_by_ann(router, "GET", "/page", asked, b"").await;
        if status != StatusCode::OK || !body.is_empty() {
            wrong.push(format!("tagged, {how}: {status}, {body:?}"));
        }
        wrong.extend(kept_from_cdns(&headers, "private, no-store").into_iter().map(|what| format!("tagged, {how}: {what}")));
        for name in [header::ETAG, header::CONTENT_LENGTH, header::CONTENT_ENCODING, header::TRAILER] {
            if let Some(value) = headers.get(&name) {
                if !(name == header::CONTENT_LENGTH && value == "0") {
                    wrong.push(format!("tagged, {how}: {name} {value:?}"));
                }
            }
        }
        for coding in ["identity", "gzip"] {
            let req = Request::get("/api/items/7")
                .header(header::ACCEPT, "application/json")
                .header(header::ACCEPT_ENCODING, coding)
                .header(header::COOKIE, "name=ann")
                .body(Body::empty())
                .unwrap();
            let res = router.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK, "{how}, {coding}");
            assert_eq!(res.headers()[header::ETAG], "\"v1\"", "{how}, {coding}");
            assert_eq!(res.headers()[header::TRAILER], "x-result", "{how}, {coding}");
            assert!(!res.headers().contains_key(header::CONTENT_ENCODING), "{how}, {coding}");
            let error = res.into_body().collect().await.expect_err("the body's error must reach its reader");
            assert_eq!(error.to_string(), "cut off", "{how}, {coding}");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Staged middleware that takes the `Cookie` off the request before the route sees it (as one that
/// keeps a session of its own may), then marks the answer for a CDN as [`CdnRecaches`] does: the
/// route's answer may be kept, and the app's error page still reads the cookie the request came
/// with.
struct HidesTheCookie;

impl crate::Middleware for HidesTheCookie {
    async fn call(&self, mut req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        req.headers_mut().remove(header::COOKIE);
        crate::Middleware::call(&CdnRecaches(Some("public, max-age=60")), req, next).await
    }
}

/// A document whose head has no `<Corten />`, which `html!` does not build: a page of it fails.
struct NoCortenHead;

impl Render for NoCortenHead {
    fn render(&self, out: &mut String) {
        out.push_str("<!DOCTYPE html><html><head><title>None</title></head><body><main></main></body></html>");
    }
}

impl crate::view::Document for NoCortenHead {
    fn render_part(&self, out: &mut String, _: crate::view::Part) {
        self.render(out);
    }
}

/// `res`'s status, headers and body, and whether it carries the mark of an answer no shared cache
/// keeps.
async fn read_marked(res: Response) -> (StatusCode, http::HeaderMap, String, bool) {
    let marked = res.extensions().get::<crate::cache::Unshared>().is_some();
    let (parts, body) = res.into_parts();
    let body = String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned();
    (parts.status, parts.headers, body, marked)
}

/// A page eligible for keeping, but whose exact-size body cannot be read.
async fn kept_cut(req: Req) -> Public<HtmlResult> {
    Public::new(
        Duration::from_secs(60),
        req.test_page_for("Kept", html! { <p>"kept"</p> }).map(|mut page| {
            *page.body_mut() = Body::new(CutOff);
            page
        }),
    )
}

/// Every failure Corten makes itself, rather than one a handler chose to answer with, as the audit
/// of #1890 lists them: no shared cache keeps it, in any form it goes out in. Behind a staged
/// middleware that marks every answer for a CDN, the app's error page drawn in its place greets Ann
/// by her cookie without reading a caller, and still goes out `private` (`private, no-store` in a
/// `NoStore` answer's place) with none of the caching headers a CDN reads first. The ones the
/// stages never meet, or that go out as they are, carry the same mark for an app that relays them
/// inline. A handler's own failure is the handler's answer and keeps them (the control).
#[tokio::test]
async fn every_failure_corten_makes_is_never_shared() {
    let routes = Table::new()
        .route("/", get(|| async { "home" }).post(|| async { "saved" }).named("save"))
        .route("/form", crate::router::post(|| async { "saved" }))
        .route("/style", get(|req: Req| async move { req.asset(RefusedStatic::STYLE_CSS).to_string() }))
        .route("/own", get(|| async { Err::<&'static str, Error>(Error::new("the store is down")) }))
        .route("/refused", get(|| async { Err::<&'static str, Error>(Refused::forbidden().into()) }))
        .route(
            "/hidden",
            get(|| async { Err::<&'static str, Error>(Error::from(Refused::forbidden()).with_status(StatusCode::NOT_FOUND)) }),
        )
        .route("/unidentified", get(|| async { Err::<&'static str, Error>(Refused::unavailable("down").into()) }))
        .route(
            "/panics",
            get(|| async {
                if true {
                    panic!("broken")
                } else {
                    "never"
                }
            }),
        )
        .route(
            "/late",
            get(|| async {
                tokio::time::sleep(Duration::from_secs(5)).await;
                "late"
            }),
        )
        .route("/ip", get(|crate::ClientIp(ip): crate::ClientIp| async move { ip.to_string() }))
        .route("/ws", get(|upgrade: crate::upgrade::Upgrade| async move { upgrade.websocket(|_, _| async {}) }))
        .route("/upload", crate::router::post(|_: crate::Upload<()>| async { "uploaded" }))
        .route(
            "/sign-in",
            get(|| async {
                Err::<&'static str, Error>(Refused::sign_in(&"https://id.example/sign-in".parse::<http::Uri>().unwrap()).into())
            }),
        )
        .route(
            "/key",
            get(|| async { Err::<&'static str, Error>(Refused::unauthorized(crate::Challenge::bearer("keys")).into()) }),
        )
        .route("/slow-down", get(|| async { Err::<&'static str, Error>(Refused::too_many(Duration::from_secs(30)).into()) }))
        .route("/text", crate::router::post(|text: String| async move { text }))
        .route(
            "/fields",
            get(|crate::Form(_): crate::Form<std::collections::HashMap<String, u32>>| async { "read" })
                .post(|crate::Form(_): crate::Form<std::collections::HashMap<String, u32>>| async { "read" }),
        )
        .route("/connection", get(|_: crate::ConnectionInfo<&'static str>| async { "connection" }))
        .route("/zone", get(|_: Option<crate::ClientZone>| async { "zone" }))
        .route("/bad-header", get(|| async { (StatusCode::OK, [("bad name", "1")], "body") }))
        .route("/no-head", get(|req: Req| async move { req.page::<ForOne>(NoCortenHead) }))
        .route("/resend", get(|req: Req| async move { req.resend_to::<ForOne>(&crate::Local::parse("/").unwrap()) }))
        // Made as an app's routes are (`corten::get`), which is where an answer is known to be `Public`.
        .route("/kept-cut", crate::route::get(kept_cut).0)
        .route(
            "/hint",
            get(|req: Req| async move { req.test_page("Hint", html! { <p id={crate::form::HintId(&QtyId)}>"Pick one."</p> }) }),
        )
        .route(
            "/refresh",
            get(|req: Req| async move {
                req.test_page("Refresh", html! { <p>"again"</p> }).map(|mut page| {
                    page.headers_mut().insert("refresh", HeaderValue::from_static("5"));
                    page
                })
            }),
        )
        .route(
            "/refresh-secret",
            get(|req: Req| async move {
                NoStore(req.test_page("Refresh", html! { <p>"again"</p> }).map(|mut page| {
                    page.headers_mut().insert("refresh", HeaderValue::from_static("5"));
                    page
                }))
            }),
        )
        .route("/patch", get(|| async { ([("corten-patch", "1")], "<p>part</p>") }))
        .route(
            "/go",
            crate::router::post(
                |req: Req| async move { req.redirect::<()>(&"https://else.example/x".parse::<http::Uri>().unwrap()) },
            ),
        );
    #[cfg(feature = "json")]
    let routes = routes
        .route("/json", crate::router::post(|crate::Json(n): crate::Json<u32>| async move { n.to_string() }))
        .route("/reports", crate::router::post(|_: crate::security::Violations| async { "read" }));
    let app = || {
        App::new(Routes::from(routes.clone()))
            .assets(RefusedStatic)
            .deadline(Duration::from_millis(50))
            .body_limit(64)
            .ready(|| async { false })
            .error_page(greeting_error_page, ())
    };
    let router = app().middleware(CdnRecaches(Some("public, max-age=60"))).router();
    let hides = app().middleware(HidesTheCookie).router();
    // An error page whose own extractor refuses the request: its refusal is Corten's too.
    let page_refuses = App::new(Routes::from(routes.clone()))
        .middleware(CdnRecaches(Some("public, max-age=60")))
        .error_page(
            |_: Failure, crate::ClientIp(_): crate::ClientIp| async { Err::<HtmlResponse, Error>(Error::new("never drawn")) },
            (),
        )
        .router();
    // The stylesheet's URL at the version the app serves: `/assets/{version}/style.css`.
    let (_, _, href) = from_ann(&router, "GET", "/style", &[]).await;
    let missing = href.replace("style.css", "missing.css");
    let not_a_path = href.replace("style.css", "%FF.css");
    let html = &[("accept", "text/html")][..];
    let range = &[("accept", "text/html"), ("range", "bytes=100000-")][..];
    let same_site = &[("accept", "text/html"), ("sec-fetch-site", "same-origin")][..];
    let switch = &[("accept", "text/html"), ("connection", "upgrade"), ("upgrade", "websocket")][..];
    let cross_switch = &[
        ("connection", "upgrade"),
        ("upgrade", "websocket"),
        ("origin", "https://evil.example"),
        ("sec-fetch-site", "cross-site"),
    ][..];
    let no_boundary = &[("accept", "text/html"), ("sec-fetch-site", "same-origin"), ("content-type", "multipart/form-data")][..];
    #[cfg(feature = "json")]
    let plain_reports = &[("accept", "text/html"), ("sec-fetch-site", "same-origin"), ("content-type", "text/plain")][..];
    let empty: &[u8] = b"";
    let long = [b'a'; 100];
    // What each item is, its request (its headers and body), its status, whether the error page drew,
    // and what the answer's `Cache-Control` is.
    let debug = cfg!(debug_assertions);
    type Case<'a> =
        (&'a str, &'a Router, &'a str, &'a str, &'a [(&'static str, &'static str)], &'a [u8], StatusCode, bool, &'a str);
    let mut cases: Vec<Case> = vec![
        ("router 404", &router, "GET", "/nowhere", html, empty, StatusCode::NOT_FOUND, true, "private, no-cache"),
        ("router 405", &router, "GET", "/form", html, empty, StatusCode::METHOD_NOT_ALLOWED, true, "private, no-cache"),
        ("router 501", &router, "PATCH", "/", html, empty, StatusCode::NOT_IMPLEMENTED, true, "private, no-cache"),
        ("static file miss", &router, "GET", &missing, html, empty, StatusCode::NOT_FOUND, true, "private, no-cache"),
        ("static path refused", &router, "GET", &not_a_path, html, empty, StatusCode::BAD_REQUEST, true, "private, no-cache"),
        (
            "static range past the end",
            &router,
            "GET",
            &href,
            range,
            empty,
            StatusCode::RANGE_NOT_SATISFIABLE,
            false,
            "private, no-cache",
        ),
        ("handler's refusal", &router, "GET", "/refused", html, empty, StatusCode::FORBIDDEN, true, "private, no-cache"),
        ("refusal at another status", &router, "GET", "/hidden", html, empty, StatusCode::NOT_FOUND, true, "private, no-cache"),
        (
            "caller unavailable",
            &router,
            "GET",
            "/unidentified",
            html,
            empty,
            StatusCode::SERVICE_UNAVAILABLE,
            true,
            "private, no-cache",
        ),
        ("panic", &router, "GET", "/panics", html, empty, StatusCode::INTERNAL_SERVER_ERROR, true, "private, no-cache"),
        ("deadline", &router, "GET", "/late", html, empty, StatusCode::SERVICE_UNAVAILABLE, true, "private, no-cache"),
        (
            "extractor: no client address",
            &router,
            "GET",
            "/ip",
            html,
            empty,
            StatusCode::INTERNAL_SERVER_ERROR,
            true,
            "private, no-cache",
        ),
        ("extractor: no switch asked", &router, "GET", "/ws", html, empty, StatusCode::BAD_REQUEST, true, "private, no-cache"),
        (
            "extractor: not multipart",
            &router,
            "POST",
            "/upload",
            html,
            empty,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            true,
            "private, no-cache",
        ),
        (
            "header that is not one",
            &router,
            "GET",
            "/bad-header",
            html,
            empty,
            StatusCode::INTERNAL_SERVER_ERROR,
            true,
            "private, no-cache",
        ),
        (
            "document without <Corten />",
            &router,
            "GET",
            "/no-head",
            html,
            empty,
            StatusCode::INTERNAL_SERVER_ERROR,
            true,
            "private, no-cache",
        ),
        (
            "resend_to on a GET",
            &router,
            "GET",
            "/resend",
            html,
            empty,
            StatusCode::INTERNAL_SERVER_ERROR,
            true,
            "private, no-cache",
        ),
        ("not ready", &router, "GET", "/health/ready", html, empty, StatusCode::SERVICE_UNAVAILABLE, true, "private, no-store"),
        (
            "kept answer that cannot be read",
            &hides,
            "GET",
            "/kept-cut",
            html,
            empty,
            StatusCode::INTERNAL_SERVER_ERROR,
            true,
            "private, no-cache",
        ),
        (
            "chooser: a post the page has none of",
            &router,
            "POST",
            "/?do=sell",
            same_site,
            empty,
            StatusCode::BAD_REQUEST,
            true,
            "private, no-cache",
        ),
        ("refusal: sign in", &router, "GET", "/sign-in", html, empty, StatusCode::SEE_OTHER, false, "private, no-cache"),
        ("refusal: 401", &router, "GET", "/key", html, empty, StatusCode::UNAUTHORIZED, true, "private, no-cache"),
        ("refusal: 429", &router, "GET", "/slow-down", html, empty, StatusCode::TOO_MANY_REQUESTS, true, "private, no-cache"),
        (
            "extractor: body not UTF-8",
            &router,
            "POST",
            "/text",
            same_site,
            &b"\xff"[..],
            StatusCode::BAD_REQUEST,
            true,
            "private, no-cache",
        ),
        (
            "extractor: body over the limit",
            &router,
            "POST",
            "/text",
            same_site,
            &long[..],
            StatusCode::PAYLOAD_TOO_LARGE,
            true,
            "private, no-cache",
        ),
        (
            "extractor: form fields that do not fit",
            &router,
            "GET",
            "/fields?n=x",
            html,
            empty,
            StatusCode::BAD_REQUEST,
            true,
            "private, no-cache",
        ),
        (
            "extractor: form not urlencoded",
            &router,
            "POST",
            "/fields",
            same_site,
            empty,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            true,
            "private, no-cache",
        ),
        (
            "extractor: no connection value",
            &router,
            "GET",
            "/connection",
            html,
            empty,
            StatusCode::INTERNAL_SERVER_ERROR,
            true,
            "private, no-cache",
        ),
        (
            "extractor: a switch the connection cannot make",
            &router,
            "GET",
            "/ws",
            switch,
            empty,
            StatusCode::BAD_REQUEST,
            true,
            "private, no-cache",
        ),
        (
            "extractor: a switch from another site",
            &router,
            "GET",
            "/ws",
            cross_switch,
            empty,
            StatusCode::FORBIDDEN,
            true,
            "private, no-cache",
        ),
        (
            "extractor: multipart without a boundary",
            &router,
            "POST",
            "/upload",
            no_boundary,
            empty,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            true,
            "private, no-cache",
        ),
        (
            "error page's own extractor",
            &page_refuses,
            "GET",
            "/nowhere",
            html,
            empty,
            StatusCode::NOT_FOUND,
            false,
            "private, no-cache",
        ),
    ];
    #[cfg(feature = "json")]
    let api = App::new(Routes::new().__route::<AnywhereRest>(crate::Methods::reads(get(|| async { "page" }))))
        .api::<ApiItems>(|items| items.route::<ApiItem>(crate::Methods::reads(get(|| async { "item" }))))
        .middleware(CdnRecaches(Some("public, max-age=60")))
        .error_page(greeting_error_page, ())
        .router();
    #[cfg(feature = "json")]
    cases.extend([
        (
            "extractor: reports that are not JSON",
            &router,
            "POST",
            "/reports",
            plain_reports,
            empty,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            true,
            "private, no-cache",
        ),
        (
            "extractor: JSON without its type",
            &router,
            "POST",
            "/json",
            same_site,
            empty,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            true,
            "private, no-cache",
        ),
        (
            "API: a path a route outside it matched",
            &api,
            "GET",
            "/api/items/7/more",
            &[("accept", "application/json")][..],
            empty,
            StatusCode::NOT_FOUND,
            false,
            "private, no-cache",
        ),
    ]);
    if debug {
        cases.extend([
            (
                "debug: hint no control names",
                &router,
                "GET",
                "/hint",
                html,
                empty,
                StatusCode::INTERNAL_SERVER_ERROR,
                true,
                "private, no-cache",
            ),
            (
                "debug: Refresh header",
                &router,
                "GET",
                "/refresh",
                html,
                empty,
                StatusCode::INTERNAL_SERVER_ERROR,
                true,
                "private, no-cache",
            ),
            (
                "debug: Refresh, NoStore",
                &router,
                "GET",
                "/refresh-secret",
                html,
                empty,
                StatusCode::INTERNAL_SERVER_ERROR,
                true,
                "private, no-store",
            ),
            (
                "debug: patch to a plain GET",
                &router,
                "GET",
                "/patch",
                html,
                empty,
                StatusCode::INTERNAL_SERVER_ERROR,
                true,
                "private, no-cache",
            ),
            (
                "debug: redirect outside form-action",
                &router,
                "POST",
                "/go",
                html,
                empty,
                StatusCode::INTERNAL_SERVER_ERROR,
                true,
                "private, no-cache",
            ),
            (
                "debug: ClientZone without App::client_zone",
                &router,
                "GET",
                "/zone",
                html,
                empty,
                StatusCode::INTERNAL_SERVER_ERROR,
                true,
                "private, no-cache",
            ),
        ]);
    }
    let mut wrong = Vec::new();
    for (item, router, method, uri, asked, body, status, greets, sent) in cases {
        let mut req = Request::builder().method(method).uri(uri).header(header::COOKIE, "name=ann");
        for (name, value) in asked {
            req = req.header(*name, *value);
        }
        let res = router.clone().oneshot(req.body(Body::from(body.to_vec())).unwrap()).await.unwrap();
        let (got, headers, body, marked) = read_marked(res).await;
        if got != status {
            wrong.push(format!("{item}: {method} {uri} answered {got}, not {status}: {body}"));
            continue;
        }
        if greets != body.contains("Sorry, ann.") {
            wrong.push(format!("{item}: the error page {} drawn: {body}", if greets { "was not" } else { "was" }));
        }
        if !marked {
            wrong.push(format!("{item}: not marked as no handler's own"));
        }
        // What matters is the caching headers: the middleware's others are on the answer only
        // where it ran after the route (not past a panic or the deadline, nor on a debug build's
        // diagnostic, which keeps none of the answer's headers but its cookies).
        for what in kept_from_cdns(&headers, sent).into_iter().filter(|what| !what.starts_with("lost ")) {
            wrong.push(format!("{item}: {what}"));
        }
    }
    // The control: a handler's own failure is its answer, and the page in its place keeps what the
    // middleware wrote.
    let (status, headers, body) = from_ann(&router, "GET", "/own", html).await;
    assert!(status == StatusCode::INTERNAL_SERVER_ERROR && body.contains("Sorry, ann."), "{status}: {body}");
    for name in CDN_OVERRIDES {
        assert_eq!(headers[name], "public, max-age=60", "a handler's own failure keeps {name}");
    }
    // A failed error page: the plain text in its place is Corten's, whatever it replaced.
    let broken = App::new(Routes::from(routes.clone()))
        .middleware(CdnRecaches(Some("public, max-age=60")))
        .error_page(|_: Failure| async { Err::<HtmlResponse, Error>(Error::new("the error page broke")) }, ())
        .router();
    let (status, headers, body) = from_ann(&broken, "GET", "/own", html).await;
    assert!(status == StatusCode::INTERNAL_SERVER_ERROR && body.contains("could not be shown"), "{status}: {body}");
    for what in kept_from_cdns(&headers, "private, no-cache") {
        wrong.push(format!("failed error page: {what}"));
    }
    // Outside the stages, or past them: marked for an app that relays the answer inline.
    let outside = |req: http::request::Builder| async {
        let res = router.clone().oneshot(req.header(header::COOKIE, "name=ann").body(Body::empty()).unwrap()).await.unwrap();
        read_marked(res).await
    };
    for (item, req, status) in [
        ("another host", Request::get("/").header(header::HOST, "rebound.attacker.example"), StatusCode::MISDIRECTED_REQUEST),
        (
            "cross-site write",
            Request::post("/form").header("origin", "https://evil.example").header("sec-fetch-site", "cross-site"),
            StatusCode::FORBIDDEN,
        ),
    ] {
        let (got, _, body, marked) = outside(req).await;
        if got != status || !marked {
            wrong.push(format!("{item}: {got} (want {status}), marked {marked}: {body}"));
        }
    }
    let unstaged = App::new(super::unstaged::unstaged_url::router()).router();
    let (got, _, body, marked) =
        read_marked(unstaged.oneshot(Request::get("/boom").body(Body::empty()).unwrap()).await.unwrap()).await;
    if got != StatusCode::INTERNAL_SERVER_ERROR || !marked {
        wrong.push(format!("unstaged panic: {got}, marked {marked}: {body}"));
    }
    // The failures a handler meets as values and passes on with `?`: each is marked as it is made,
    // so the error page in its place is drawn as the router's own is (above).
    let unrouted = Request::get("/").body(()).unwrap().into_parts().0;
    #[allow(unused_mut)]
    let mut made = vec![
        ("body over its limit", Error::from(crate::extract::BodyError::TooLarge { limit: 1 }).into_response()),
        ("body stalled", Error::from(crate::extract::BodyError::Stalled).into_response()),
        ("body broken", Error::from(crate::extract::BodyError::Broken("reset".into())).into_response()),
        ("upload over its limit", Error::from(crate::UploadError::TooLarge { limit: 1 }).into_response()),
        ("upload malformed", Error::from(crate::UploadError::Malformed("no end".into())).into_response()),
        ("upload fields", Error::from(crate::UploadError::Fields("qty".into())).into_response()),
        ("upload stalled", Error::from(crate::UploadError::Stalled).into_response()),
        ("path parameters unread", crate::route::read_path::<(u32,)>(&unrouted).unwrap_err().into_response()),
    ];
    #[cfg(feature = "json")]
    made.push((
        "JSON route refusing with a 202",
        crate::JsonError::refusal(crate::Json(7u32).with_status(StatusCode::ACCEPTED), false).into_response(),
    ));
    for (item, res) in made {
        if res.extensions().get::<crate::cache::Unshared>().is_none() {
            wrong.push(format!("{item}: {} not marked as no handler's own", res.status()));
        }
    }
    assert!(wrong.is_empty(), "a failure Corten made, open to a CDN: {wrong:#?}");
}

/// `method` `uri` with `body` through `router` from Ann (`name=ann`), asked with `asked`: its
/// status, headers and body.
async fn sent_by_ann(
    router: &Router,
    method: &str,
    uri: &str,
    asked: &[(&'static str, &'static str)],
    body: &[u8],
) -> (StatusCode, http::HeaderMap, String) {
    let mut req = Request::builder().method(method).uri(uri).header(header::COOKIE, "name=ann");
    for (name, value) in asked {
        req = req.header(*name, *value);
    }
    let (parts, body) = router.clone().oneshot(req.body(Body::from(body.to_vec())).unwrap()).await.unwrap().into_parts();
    (parts.status, parts.headers, String::from_utf8_lossy(&body.collect().await.unwrap().to_bytes()).into_owned())
}

/// A typed rejection a handler meets as a value (it takes `Result<String, BodyRejection>` or
/// `Result<Form<T>, FormRejection>`, so it runs the extractor itself) and passes on with `?` stays
/// Corten's: the `500` it becomes, as any error passed on with `?` does, keeps the mark, so the
/// error page drawn in its place, which greets Ann by her cookie, is never shared. Wrapped by hand
/// (`Error::new`), it is the handler's own failure, as an error of the handler's own passed on with
/// `?` is, and the page in its place keeps what the middleware wrote (the controls). A refusal
/// wrapped with `Error::new` stays Corten's; inside an error of another type, it is the handler's.
#[tokio::test]
async fn a_rejection_passed_on_with_the_question_mark_stays_corten_s() {
    type Text = std::result::Result<String, crate::extract::BodyRejection>;
    type Fields = std::result::Result<crate::Form<std::collections::HashMap<String, u32>>, crate::form::FormRejection>;
    let routes = Table::new()
        .route(
            "/text",
            crate::router::post(|text: Text| async move {
                let text = text?;
                Ok::<_, Error>(text)
            }),
        )
        .route(
            "/fields",
            get(|fields: Fields| async move {
                let crate::Form(_) = fields?;
                Ok::<_, Error>("read")
            }),
        )
        .route(
            "/text-wrapped",
            crate::router::post(|text: Text| async move {
                let text = text.map_err(Error::new)?;
                Ok::<_, Error>(text)
            }),
        )
        .route(
            "/fields-wrapped",
            get(|fields: Fields| async move {
                let crate::Form(_) = fields.map_err(Error::new)?;
                Ok::<_, Error>("read")
            }),
        )
        .route(
            "/own",
            get(|| async {
                Err::<(), _>(std::io::Error::other("the store is down"))?;
                Ok::<_, Error>("never")
            }),
        )
        // A refusal wrapped with `Error::new` is still the refusal (`From<Error> for Box` hands
        // `Error::new` the refusal itself), sent as a plain 500; inside another error, it is not.
        .route("/refused-wrapped", get(|| async { Err::<&str, _>(Error::new(Error::from(crate::Refused::forbidden()))) }))
        .route(
            "/refused-in-another-error",
            get(|| async { Err::<&str, _>(Error::new(std::io::Error::other(Error::from(crate::Refused::forbidden())))) }),
        );
    let router = App::new(Routes::from(routes))
        .middleware(CdnRecaches(Some("public, max-age=60")))
        .error_page(greeting_error_page, ())
        .router();
    let html = &[("accept", "text/html")][..];
    let same_site = &[("accept", "text/html"), ("sec-fetch-site", "same-origin")][..];
    let mut wrong = Vec::new();
    // What each is, its request, and whether it is Corten's.
    for (item, method, uri, asked, body, corten) in [
        ("BodyRejection passed on with ?", "POST", "/text", same_site, &b"\xff"[..], true),
        ("FormRejection passed on with ?", "GET", "/fields?n=x", html, &b""[..], true),
        ("BodyRejection wrapped with Error::new", "POST", "/text-wrapped", same_site, &b"\xff"[..], false),
        ("FormRejection wrapped with Error::new", "GET", "/fields-wrapped?n=x", html, &b""[..], false),
        ("the handler's own error passed on with ?", "GET", "/own", html, &b""[..], false),
        ("a refusal wrapped with Error::new", "GET", "/refused-wrapped", html, &b""[..], true),
        ("a refusal inside another error", "GET", "/refused-in-another-error", html, &b""[..], false),
    ] {
        let (status, headers, body) = sent_by_ann(&router, method, uri, asked, body).await;
        // `?` makes a 500 of any error, Corten's or not, as it did.
        if status != StatusCode::INTERNAL_SERVER_ERROR || !body.contains("Sorry, ann.") {
            wrong.push(format!("{item}: {status}, not the error page's 500: {body}"));
            continue;
        }
        if corten {
            wrong.extend(kept_from_cdns(&headers, "private, no-cache").into_iter().map(|what| format!("{item}: {what}")));
        } else {
            for name in CDN_OVERRIDES {
                if headers.get(name).is_none_or(|value| value != "public, max-age=60") {
                    wrong.push(format!("{item}: the handler's own failure lost {name}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A `FormRejection` the app made itself (`FormRejection::new`, for a form it read and found
/// wanting) is the handler's answer, not Corten's refusal: passed on with `?` (the error page's
/// `500` in its place) or answered as it is (its `422`), it keeps what a middleware wrote, as a
/// handler's own error does. The extractor's own, answered as it is, stays Corten's: `private,
/// no-cache` with none of the CDN headers (passed on with `?`, it is checked by
/// `a_rejection_passed_on_with_the_question_mark_stays_corten_s`).
#[tokio::test]
async fn a_form_rejection_the_app_made_is_the_handler_s() {
    type Fields = std::result::Result<crate::Form<std::collections::HashMap<String, u32>>, crate::form::FormRejection>;
    let own = || crate::form::FormRejection::new(StatusCode::UNPROCESSABLE_ENTITY, "pick a size");
    assert!(own().into_response().extensions().get::<crate::cache::Unshared>().is_none(), "the app's own, as a response");
    assert!(Error::from(own()).into_response().extensions().get::<crate::cache::Unshared>().is_none(), "the app's own, with ?");
    let routes = Table::new()
        .route(
            "/own-passed",
            get(move || async move {
                Err::<(), _>(own())?;
                Ok::<_, Error>("never")
            }),
        )
        .route("/own-answered", get(move || async move { own() }))
        .route(
            "/extractor-answered",
            get(|fields: Fields| async move {
                match fields {
                    Ok(_) => "read".into_response(),
                    Err(rejection) => rejection.into_response(),
                }
            }),
        );
    let router = App::new(Routes::from(routes))
        .middleware(CdnRecaches(Some("public, max-age=60")))
        .error_page(greeting_error_page, ())
        .router();
    let html = &[("accept", "text/html")][..];
    let mut wrong = Vec::new();
    for (uri, status_sent, corten) in [
        ("/own-passed", StatusCode::INTERNAL_SERVER_ERROR, false),
        ("/own-answered", StatusCode::UNPROCESSABLE_ENTITY, false),
        ("/extractor-answered?n=x", StatusCode::BAD_REQUEST, true),
    ] {
        let (status, headers, body) = sent_by_ann(&router, "GET", uri, html, b"").await;
        if status != status_sent || !body.contains("Sorry, ann.") {
            wrong.push(format!("{uri}: {status}, not the error page's {status_sent}: {body}"));
            continue;
        }
        if corten {
            wrong.extend(kept_from_cdns(&headers, "private, no-cache").into_iter().map(|what| format!("{uri}: {what}")));
        } else {
            for name in CDN_OVERRIDES {
                if headers.get(name).is_none_or(|value| value != "public, max-age=60") {
                    wrong.push(format!("{uri}: the handler's own rejection lost {name}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Staged middleware that applies a header part that is not one (a name with a space) to the
/// answer it was given, as `([(name, value)], res)`: Corten's `500` replaces that answer.
struct BreaksTheHeader;

impl crate::Middleware for BreaksTheHeader {
    async fn call(&self, req: Request, next: impl crate::middleware::Next) -> crate::response::Response {
        let res = next.run(req).await;
        ([("bad name", "1")], res).into_response()
    }
}

/// The `500` Corten sends in place of an answer given a header that is not one (a name or a
/// value) is Corten's, and keeps that answer's `NoStore`: `private, no-store` and none of a CDN's
/// caching headers, whatever a middleware then writes, with the error page in its place too.
#[tokio::test]
async fn a_header_that_is_not_one_keeps_the_no_store_of_the_answer_it_replaces() {
    let answer = |no_store: bool| {
        let mut res = "secret".into_response();
        if no_store {
            Cache::no_store().apply(&mut res);
        }
        res
    };
    for (item, failed, no_store) in [
        ("a name that is not one, NoStore", ([("bad name", "1")], answer(true)).into_response(), true),
        ("a value that is not one, NoStore", ([("x-note", "one\nline")], answer(true)).into_response(), true),
        ("a name that is not one", ([("bad name", "1")], answer(false)).into_response(), false),
    ] {
        assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR, "{item}");
        assert!(failed.extensions().get::<crate::cache::Unshared>().is_some(), "{item}: not marked as Corten's");
        assert_eq!(crate::cache::Typed::is_no_store(&failed), no_store, "{item}: NoStore");
    }
    let routes = Table::new()
        .route("/statement", get(|req: Req| async move { NoStore(req.test_page("Statement", html! { <p>"yours"</p> })) }))
        .route("/plain", get(|req: Req| async move { req.test_page("Plain", html! { <p>"plain"</p> }) }));
    let router = App::new(Routes::from(routes))
        .middleware((CdnRecaches(Some("public, max-age=60")), BreaksTheHeader))
        .error_page(greeting_error_page, ())
        .router();
    let html = &[("accept", "text/html")][..];
    for (uri, sent) in [("/statement", "private, no-store"), ("/plain", "private, no-cache")] {
        let (status, headers, body) = from_ann(&router, "GET", uri, html).await;
        assert!(status == StatusCode::INTERNAL_SERVER_ERROR && body.contains("Sorry, ann."), "{uri}: {status}: {body}");
        let wrong = kept_from_cdns(&headers, sent);
        assert!(wrong.is_empty(), "{uri}: {wrong:#?}");
    }
}

/// A tuple with a header part that is not one and a `Cache::no_store()` part keeps its `500` out of
/// every cache whichever part comes first: the policy a part after the failed one would have set is
/// still read. With and without a status, made directly, and as a handler's answer through the
/// app, behind a middleware that writes the CDN headers, where the error page in its place goes
/// out `private, no-store` with none of them. A tuple without `NoStore` stays `private, no-cache`
/// (the control). Nothing else a later part marks the answer with is read: the refusal is Corten's,
/// not the visitor's answer that part was for.
#[tokio::test]
async fn a_failed_header_part_keeps_no_store_whatever_order_the_parts_are_in() {
    struct ForOneVisitor;
    impl crate::response::IntoResponseParts for ForOneVisitor {
        type Error = std::convert::Infallible;

        fn into_response_parts(
            self,
            mut parts: crate::response::ResponseParts,
        ) -> Result<crate::response::ResponseParts, Self::Error> {
            parts.extensions_mut().insert(crate::cache::Personal);
            parts.extensions_mut().insert(crate::cache::Unrepeatable);
            Ok(parts)
        }
    }
    let bad = || [("bad name", "1")];
    for failed in
        [(bad(), ForOneVisitor, "secret").into_response(), (StatusCode::OK, bad(), ForOneVisitor, "secret").into_response()]
    {
        assert!(failed.extensions().get::<crate::cache::Unshared>().is_some());
        assert!(failed.extensions().get::<crate::cache::Personal>().is_none());
        assert!(failed.extensions().get::<crate::cache::Unrepeatable>().is_none());
    }
    for (item, failed, no_store) in [
        ("NoStore first", (Cache::no_store(), bad(), "secret").into_response(), true),
        ("NoStore after", (bad(), Cache::no_store(), "secret").into_response(), true),
        ("status, NoStore first", (StatusCode::OK, Cache::no_store(), bad(), "secret").into_response(), true),
        ("status, NoStore after", (StatusCode::OK, bad(), Cache::no_store(), "secret").into_response(), true),
        (
            "status, NoStore last of three",
            (StatusCode::OK, bad(), [("x-note", "1")], Cache::no_store(), "secret").into_response(),
            true,
        ),
        ("no NoStore", (StatusCode::OK, bad(), [("x-note", "1")], "secret").into_response(), false),
    ] {
        assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR, "{item}");
        assert!(failed.extensions().get::<crate::cache::Unshared>().is_some(), "{item}: not marked as Corten's");
        assert_eq!(crate::cache::Typed::is_no_store(&failed), no_store, "{item}: NoStore");
    }
    let routes = Table::new()
        .route("/first", get(|| async { (StatusCode::OK, Cache::no_store(), [("bad name", "1")], "secret") }))
        .route("/after", get(|| async { (StatusCode::OK, [("bad name", "1")], Cache::no_store(), "secret") }))
        .route("/neither", get(|| async { (StatusCode::OK, [("bad name", "1")], "secret") }));
    let router = App::new(Routes::from(routes))
        .middleware(CdnRecaches(Some("public, max-age=60")))
        .error_page(greeting_error_page, ())
        .router();
    let html = &[("accept", "text/html")][..];
    let mut wrong = Vec::new();
    for (uri, sent) in [("/first", "private, no-store"), ("/after", "private, no-store"), ("/neither", "private, no-cache")] {
        let (status, headers, body) = from_ann(&router, "GET", uri, html).await;
        if status != StatusCode::INTERNAL_SERVER_ERROR || !body.contains("Sorry, ann.") {
            wrong.push(format!("{uri}: {status}: {body}"));
        }
        wrong.extend(kept_from_cdns(&headers, sent).into_iter().map(|what| format!("{uri}: {what}")));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The MCP endpoint's route, for [`the_mcp_endpoint_s_own_errors_are_never_shared`].
#[cfg(feature = "agent")]
#[derive(crate::Route)]
#[route("/mcp")]
struct McpAt;

/// A tool's input, for [`the_mcp_endpoint_s_own_errors_are_never_shared`].
#[cfg(feature = "agent")]
#[derive(crate::json::FromJson)]
struct McpItem {
    id: String,
}

/// A tool's output, for [`the_mcp_endpoint_s_own_errors_are_never_shared`].
#[cfg(feature = "agent")]
#[derive(crate::json::ToJson)]
struct McpFound {
    id: String,
}

/// The MCP endpoint's own answers to a message it cannot serve are Corten's, not a tool's, at the
/// status and in the envelope the protocol gives them: a JSON-RPC error at `200` for a message
/// that is not JSON or not one request, an invalid request, a method it does not have, or a tool
/// call without a tool, with an unknown one or arguments that are not an object, a read of a view
/// it does not serve, a result with `isError` for arguments that do not fit the tool's input, and
/// the `403` for a caller its
/// [`crate::Identify`] turned away before the body was read. Behind a staged middleware that marks
/// every answer for a CDN, each goes out `private, no-cache` with none of the caching headers a CDN
/// reads first, on the endpoint for anyone and, for a caller its `Identify` found, on the one
/// whose tools take a caller (a message that is not JSON, an unknown tool, arguments that do not
/// fit). What a tool of an endpoint for anyone answers, its own `isError` result included, and
/// what the endpoint answers to a message it serves (its tools, its views and a view) keep what
/// the middleware wrote (the controls).
#[cfg(feature = "agent")]
#[tokio::test]
async fn the_mcp_endpoint_s_own_errors_are_never_shared() {
    use crate::agent::{ToolError, Tools, Ui};
    let find = |(), item: McpItem| async move {
        if item.id == "locked" {
            return Err(ToolError::Forbidden("that item is locked".into()));
        }
        Ok(McpFound { id: item.id })
    };
    let checked =
        Tools::new("test", "1.0").read_tool("find", "Finds an item", move |_: Caller<McpBearer>, item: McpItem| find((), item));
    let checked = App::new(Routes::new())
        .api::<McpAt>(|api| api.route::<McpAt>(checked.route()))
        .middleware(CdnRecaches(Some("public, max-age=60")))
        .router();
    // For anyone, a tool's answer is for anyone (for a caller it found, the caller's: the next test).
    let open = App::new(Routes::new())
        .api::<McpAt>(|api| {
            let tools = Tools::new("test", "1.0").read_tool("find", "Finds an item", find).ui(Ui::new(
                "item",
                "<!doctype html><title>Item</title>",
            )
            .shows("find"));
            api.route::<McpAt>(tools.route())
        })
        .middleware(CdnRecaches(Some("public, max-age=60")))
        .router();
    let call = |arguments: &str| {
        format!(r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"find","arguments":{arguments}}}}}"#)
    };
    let json = &[("content-type", "application/json")][..];
    let banned = &[("content-type", "application/json"), ("authorization", "Bearer banned")][..];
    let found = &[("content-type", "application/json"), ("authorization", "Bearer ann")][..];
    // What each is, its message and headers, what the answer must say (a JSON-RPC error's code, or
    // `isError`), and whether it is Corten's. A message with a token is asked of the endpoint whose
    // tools take a caller, the rest of the endpoint for anyone.
    type Case<'a> = (&'a str, String, &'a [(&'static str, &'static str)], serde_json::Value, bool);
    let cases: Vec<Case> = vec![
        ("not JSON", "{".into(), json, serde_json::json!(-32700), true),
        ("not one message", "[]".into(), json, serde_json::json!(-32600), true),
        ("an invalid request", r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#.into(), json, serde_json::json!(-32600), true),
        (
            "a method it does not have",
            r#"{"jsonrpc":"2.0","id":1,"method":"nope"}"#.into(),
            json,
            serde_json::json!(-32601),
            true,
        ),
        (
            "a tool call without a tool",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{}}"#.into(),
            json,
            serde_json::json!(-32602),
            true,
        ),
        (
            "an unknown tool",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"lost"}}"#.into(),
            json,
            serde_json::json!(-32602),
            true,
        ),
        ("arguments that are not an object", call("[]"), json, serde_json::json!(-32602), true),
        (
            "a view it does not serve",
            r#"{"jsonrpc":"2.0","id":1,"method":"resources/read","params":{"uri":"ui://test/lost"}}"#.into(),
            json,
            serde_json::json!(-32002),
            true,
        ),
        ("arguments that do not fit", call("{}"), json, serde_json::json!(true), true),
        ("a caller its Identify turned away", call(r#"{"id":"7"}"#), banned, serde_json::json!(-32001), true),
        ("not JSON, from a caller it found", "{".into(), found, serde_json::json!(-32700), true),
        (
            "an unknown tool, from a caller it found",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"lost"}}"#.into(),
            found,
            serde_json::json!(-32602),
            true,
        ),
        ("arguments that do not fit, from a caller it found", call("{}"), found, serde_json::json!(true), true),
        ("the tool's own refusal", call(r#"{"id":"locked"}"#), json, serde_json::json!(true), false),
        ("the tool's answer", call(r#"{"id":"7"}"#), json, serde_json::json!(false), false),
        ("the tools' list", r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#.into(), json, serde_json::Value::Null, false),
        ("the views' list", r#"{"jsonrpc":"2.0","id":1,"method":"resources/list"}"#.into(), json, serde_json::Value::Null, false),
        (
            "a view",
            r#"{"jsonrpc":"2.0","id":1,"method":"resources/read","params":{"uri":"ui://test/item"}}"#.into(),
            json,
            serde_json::Value::Null,
            false,
        ),
    ];
    let mut wrong = Vec::new();
    for (item, message, asked, says, corten) in cases {
        let router = if asked == json { &open } else { &checked };
        let answered = if asked == banned { StatusCode::FORBIDDEN } else { StatusCode::OK };
        let (status, headers, body) = sent_by_ann(router, "POST", "/mcp", asked, message.as_bytes()).await;
        let body: serde_json::Value = serde_json::from_str(&body).unwrap_or(serde_json::Value::Null);
        // The protocol's status and envelope, as before.
        let said = match &says {
            serde_json::Value::Bool(_) => body["result"]["isError"].clone(),
            serde_json::Value::Number(_) => body["error"]["code"].clone(),
            _ => serde_json::Value::Null,
        };
        if status != answered || said != says || body["jsonrpc"] != "2.0" {
            wrong.push(format!("{item}: {status}, {body}"));
            continue;
        }
        if corten {
            wrong.extend(kept_from_cdns(&headers, "private, no-cache").into_iter().map(|what| format!("{item}: {what}")));
        } else {
            for name in CDN_OVERRIDES {
                if headers.get(name).is_none_or(|value| value != "public, max-age=60") {
                    wrong.push(format!("{item}: what the endpoint served lost {name}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Staged middleware that answers with another Corten app's answer to the whole request (its
/// method, URI, headers and body), asked inline on the same poll.
#[cfg(feature = "agent")]
struct RelaysTheWholeRequest(Router);

#[cfg(feature = "agent")]
impl crate::Middleware for RelaysTheWholeRequest {
    async fn call(&self, req: Request, _: impl crate::middleware::Next) -> crate::response::Response {
        let (parts, body) = req.into_parts();
        let mut asked = Request::builder().method(parts.method).uri(parts.uri);
        for (name, value) in &parts.headers {
            asked = asked.header(name, value);
        }
        self.0.clone().oneshot(asked.body(body).unwrap()).await.unwrap()
    }
}

/// Every answer of an endpoint whose tools take a [`Caller`] is that caller's, as an answer that
/// reads one is (a shared copy would also answer a request its `Identify` turns away): behind a
/// staged middleware that marks every answer for a CDN, the tool's result (naming its caller here),
/// its own `isError` refusal, the list of tools, the list of views and a view, `initialize` and
/// `ping` go out `private, no-cache`
/// with none of the caching headers a CDN reads first, and so they do when another Corten app's
/// staged middleware relays the endpoint's answer inline, with a [`Tools::authorization`] or
/// without. The same tool on an endpoint for anyone keeps what the middleware wrote (the control).
///
/// [`Tools::authorization`]: crate::agent::Tools::authorization
#[cfg(feature = "agent")]
#[tokio::test]
async fn an_mcp_tool_s_answer_for_the_caller_its_check_found_is_not_shared() {
    use crate::agent::{Authorization, ToolError, Tools, Ui};
    let view = || Ui::new("card", "<!doctype html><title>Card</title>").shows("whoami");
    let whoami = |Caller(McpBearer(caller)): Caller<McpBearer>, item: McpItem| async move {
        if item.id == "locked" {
            return Err(ToolError::Forbidden("that item is locked".into()));
        }
        Ok(McpFound { id: format!("{caller}:{}", item.id) })
    };
    let checked = Tools::new("test", "1.0").read_tool("whoami", "Says who asks", whoami).ui(view());
    let protected = Tools::new("test", "1.0")
        .authorization(Authorization::new::<McpAt>("https://cards.example", "https://auth.example"))
        .read_tool("whoami", "Says who asks", whoami)
        .ui(view());
    let open = Tools::new("test", "1.0")
        .read_tool("whoami", "Says who asks", |(), item: McpItem| async move {
            if item.id == "locked" {
                return Err(ToolError::Forbidden("that item is locked".into()));
            }
            Ok(McpFound { id: format!("anyone:{}", item.id) })
        })
        .ui(view());
    let cdn = || CdnRecaches(Some("public, max-age=60"));
    let checked_app =
        App::new(Routes::new()).api::<McpAt>(|api| api.route::<McpAt>(checked.clone().route())).middleware(cdn()).router();
    let protected_app =
        App::new(Routes::new()).api::<McpAt>(|api| api.route::<McpAt>(protected.clone().route())).middleware(cdn()).router();
    let open_app = App::new(Routes::new()).api::<McpAt>(|api| api.route::<McpAt>(open.route())).middleware(cdn()).router();
    // The endpoint with no middleware of its own, asked inline by another app's.
    let relaying = |inner: Router| {
        App::new(Routes::new())
            .api::<McpAt>(|api| api.route::<McpAt>(crate::Methods::writes(crate::router::post(|| async { "home" }))))
            .middleware((cdn(), RelaysTheWholeRequest(inner)))
            .router()
    };
    let relaying_checked = relaying(App::new(Routes::new()).api::<McpAt>(|api| api.route::<McpAt>(checked.route())).router());
    let relaying_protected = relaying(App::new(Routes::new()).api::<McpAt>(|api| api.route::<McpAt>(protected.route())).router());
    let call = |id: &str| {
        format!(r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"whoami","arguments":{{"id":"{id}"}}}}}}"#)
    };
    let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#.to_string();
    let initialize = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#.to_string();
    let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#.to_string();
    let views = r#"{"jsonrpc":"2.0","id":1,"method":"resources/list"}"#.to_string();
    let read = r#"{"jsonrpc":"2.0","id":1,"method":"resources/read","params":{"uri":"ui://test/card"}}"#.to_string();
    let asked = &[("content-type", "application/json"), ("authorization", "Bearer ann")][..];
    let mut wrong = Vec::new();
    // What each is, the app, the message, what its result must say, and whether it is the caller's.
    for (item, router, message, says, personal) in [
        ("the tool's answer", &checked_app, call("7"), Some("ann:7"), true),
        ("the tool's own refusal", &checked_app, call("locked"), None, true),
        ("the tool's answer relayed inline", &relaying_checked, call("7"), Some("ann:7"), true),
        ("the tool's own refusal relayed inline", &relaying_checked, call("locked"), None, true),
        ("a protected endpoint's tool's answer", &protected_app, call("7"), Some("ann:7"), true),
        ("a protected endpoint's list", &protected_app, list.clone(), None, true),
        ("a protected endpoint's initialize", &protected_app, initialize.clone(), None, true),
        ("a protected endpoint's ping", &protected_app, ping.clone(), None, true),
        ("a protected endpoint's list relayed inline", &relaying_protected, list.clone(), None, true),
        ("a protected endpoint's initialize relayed inline", &relaying_protected, initialize.clone(), None, true),
        ("the tools' list", &checked_app, list.clone(), None, true),
        ("initialize", &checked_app, initialize.clone(), None, true),
        ("ping", &checked_app, ping.clone(), None, true),
        ("the tools' list relayed inline", &relaying_checked, list.clone(), None, true),
        ("the views' list", &checked_app, views.clone(), None, true),
        ("a view", &checked_app, read.clone(), None, true),
        ("a view relayed inline", &relaying_checked, read.clone(), None, true),
        ("a protected endpoint's view", &protected_app, read.clone(), None, true),
        ("an open endpoint's view", &open_app, read.clone(), None, false),
        ("an open endpoint's answer", &open_app, call("7"), Some("anyone:7"), false),
        ("an open endpoint's tool's refusal", &open_app, call("locked"), None, false),
    ] {
        let (status, headers, body) = sent_by_ann(router, "POST", "/mcp", asked, message.as_bytes()).await;
        let body: serde_json::Value = serde_json::from_str(&body).unwrap_or(serde_json::Value::Null);
        let answered = match says {
            Some(id) => body["result"]["structuredContent"]["id"] == id,
            None if message == list => body["result"]["tools"].is_array(),
            None if message == initialize => body["result"]["protocolVersion"] == "2025-06-18",
            None if message == ping => body["result"] == serde_json::json!({}),
            None if message == views => body["result"]["resources"][0]["uri"] == "ui://test/card",
            None if message == read => body["result"]["contents"][0]["uri"] == "ui://test/card",
            None => body["result"]["isError"] == true,
        };
        if status != StatusCode::OK || !answered {
            wrong.push(format!("{item}: {status}, {body}"));
            continue;
        }
        if personal {
            wrong.extend(kept_from_cdns(&headers, "private, no-cache").into_iter().map(|what| format!("{item}: {what}")));
        } else {
            for name in CDN_OVERRIDES {
                if headers.get(name).is_none_or(|value| value != "public, max-age=60") {
                    wrong.push(format!("{item}: for anyone, and it lost {name}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A body that fails as the handler reads it ([`crate::extract::pieces_up_to`], here over its
/// limit), passed on with `?`, is the request's refusal: behind a staged middleware that marks every
/// answer for a CDN, the failure goes out `private, no-cache` with none of the caching headers a CDN
/// reads first. A `BodyError` or `UploadError` the handler builds itself is the same, by its type:
/// building one opts in to a refusal's caching, which can only keep an answer from a shared cache,
/// never give it to one. The handler's own failure (`Error::status`) keeps what the middleware
/// wrote (the control).
#[tokio::test]
async fn a_body_error_is_the_request_s_refusal_whoever_made_it() {
    let read = |request: Request| async move {
        match request.headers().get("x-made").and_then(|value| value.to_str().ok()) {
            Some("body") => Err(Error::from(crate::extract::BodyError::Broken("the app's own".into()))),
            Some("upload") => Err(Error::from(crate::UploadError::Fields("the app's own check".into()))),
            Some("own") => Err(Error::status(StatusCode::UNPROCESSABLE_ENTITY)),
            _ => {
                let mut pieces = crate::extract::pieces_up_to(request.into_body(), 4);
                while pieces.chunk().await?.is_some() {}
                Ok::<_, Error>("read")
            }
        }
    };
    let router = App::new(Routes::new())
        .api::<ApiItems>(|items| items.route::<ApiItem>(crate::Methods::writes(crate::router::post(read))))
        .middleware(CdnRecaches(Some("public, max-age=60")))
        .router();
    let mut wrong = Vec::new();
    for (item, made, status, corten) in [
        ("read over its limit", None, StatusCode::PAYLOAD_TOO_LARGE, true),
        ("a BodyError the handler made", Some("body"), StatusCode::BAD_REQUEST, true),
        ("an UploadError the handler made", Some("upload"), StatusCode::UNPROCESSABLE_ENTITY, true),
        ("the handler's own failure", Some("own"), StatusCode::UNPROCESSABLE_ENTITY, false),
    ] {
        let asked: Vec<(&'static str, &'static str)> = made.map(|made| ("x-made", made)).into_iter().collect();
        let (got, headers, body) = sent_by_ann(&router, "POST", "/api/items/7", &asked, b"more than four bytes").await;
        if got != status {
            wrong.push(format!("{item}: {got} (want {status}): {body}"));
            continue;
        }
        if corten {
            wrong.extend(kept_from_cdns(&headers, "private, no-cache").into_iter().map(|what| format!("{item}: {what}")));
        } else {
            for name in CDN_OVERRIDES {
                if headers.get(name).is_none_or(|value| value != "public, max-age=60") {
                    wrong.push(format!("{item}: the handler's own, and it lost {name}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The crate's source makes each failure of its own through the constructors that mark it
/// ([`crate::cache::Unshared`]): `Error::corten`, `cache::unshared`, `cache::unshared_in_place_of`,
/// `upgrade::refuse_switch`, or a value that marks itself as it becomes a response
/// (`BodyRejection`, `FormRejection`, a refusal). Each failure outside the tests is checked on its own: a 4xx or 5xx
/// status named to answer with, an `Error` made another way (`Error::new` called or passed as a
/// function), and a JSON-RPC error code. The statement (or match arm) that makes it must hold one
/// of the marks, or the failure must be marked where it goes next: a status set on a response
/// (`*res.status_mut() = ..`) where that response was made, a value bound to a name at every
/// statement of the rest of its block that uses the name (each use may be an exit of its own, so
/// one marked `return` does not vouch for an unmarked final expression; a binding nothing uses is
/// refused). A function of the file listed in
/// [`failure_check::HELPERS`], and a closure of the same function that holds a mark, counts as one.
/// Anything else is refused unless listed below with why it may (a stale entry fails too), so a new
/// exit is marked as it is written or named where review sees it.
///
/// It reads tokens, not Rust (`failure_check`), so it has limits, which the behavior tests cover
/// (`every_failure_corten_makes_is_never_shared` and the tests after it): a status or an `Error`
/// it cannot see made (a status number, `StatusCode::from_u16(500)`; an alias, `use
/// http::StatusCode as S` or a `const` holding a failing status; one passed in from another
/// function or made by a macro), a failure with no status in it (an MCP result with `isError`,
/// whose producers are checked by `the_mcp_endpoint_s_own_errors_are_never_shared`), a mark in the
/// statement that is not applied to the failure (`let _ = cache::unshared(other)` beside it, or a
/// use of a bound name inside a marked statement that hands the value elsewhere unmarked), a
/// value that leaves the rest of its block another way (stored, then answered elsewhere), a later
/// `let` of the same name, read as the same binding, a closure or helper that marks on some paths only, and a value in [`failure_check::MARKS`] taken
/// at its word that it is answered marked. Because every use of a binding must be marked, a
/// binding that is only compared or logged after it is made is refused too, and is marked where it
/// is made. Strings and comments are blanked first, so the name of
/// a mark in either does not count. (Skipped outside the repository.)
#[test]
fn corten_makes_its_failures_through_the_constructors_that_mark_them() {
    // The file, what the line holds, how many lines hold it, and why each may.
    const OWN: &[(&str, &str, usize, &str)] = &[
        (
            "agent.rs",
            "self.refused_caller(id, StatusCode::UNAUTHORIZED",
            1,
            "a route tool's route refused its caller: `refused_caller` answers through `rpc_error`, which marks it",
        ),
        ("assets.rs", "NO_FAVICON_CACHE)]).into_response()", 1, "no icon: one 404 for everyone, public for an hour"),
        (
            "assets.rs",
            "*res.status_mut() = if refused { StatusCode::PRECONDITION_FAILED } else { StatusCode::NOT_MODIFIED };",
            1,
            "finish_match marks and settles the refusal in place after middleware \
             (late_static_refusals_cannot_be_shared)",
        ),
        (
            "assets.rs",
            "*res.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;",
            1,
            "finish_range marks and settles the refusal in place after middleware \
             (late_static_refusals_cannot_be_shared)",
        ),
        (
            "h1/head.rs",
            "return StatusCode::INTERNAL_SERVER_ERROR;",
            1,
            "final_status gives the encoder and access event the same replacement for an interim answer: \
             the encoder clears every header first, so none is left to share it \
             (`the_500_in_place_of_an_interim_answer_has_none_of_the_answer_s_headers`)",
        ),
        (
            "h1.rs",
            "self.write_last(StatusCode::SERVICE_UNAVAILABLE",
            1,
            "the own connection's 503 where its quiet bound ended a dropped handler: a head it writes \
             itself with `cache-control: private, no-store` beside it, as no response is made \
             (`a_half_close_keeps_a_quiet_bound_without_a_send_timeout`)",
        ),
        ("lib.rs", "source: error.into(), corten: false }", 1, "Error::new: a handler's own failure"),
        ("lib.rs", "source: status.canonical_reason()", 1, "Error::status: a handler's own failure"),
        ("lib.rs", "Error::status(StatusCode::NOT_FOUND)", 1, "Error::not_found: a handler's own failure"),
        (
            "lib.rs",
            "Error { corten: corten_s(&error), ..Error::new(error) }",
            1,
            "an error passed on with `?`: the handler's own, but for a rejection Corten's extractor made (`corten_s`), which it marks",
        ),
        ("lib.rs", "source: Box::new(caller::AsError(refused))", 1, "a refusal, answered as the refusal, which marks itself"),
        (
            "page.rs",
            "let failure = Failure::Failed { status: StatusCode::INTERNAL_SERVER_ERROR, detail: Some(Arc::from(message)) };",
            2,
            "the sign-in's 500s, sent through `carried` with `marks`, which says `unshared: true` above them",
        ),
        ("router.rs", "Status(StatusCode::NOT_FOUND)", 1, "the router's 404, which `Status` marks as it answers"),
        (
            "security.rs", "return Some(StatusCode::BAD_REQUEST);", 1,
            "standalone head refusal: Conn::receive writes private, no-store without making a response",
        ),
        (
            "security.rs", "map_or(StatusCode::NOT_IMPLEMENTED", 1,
            "standalone CONNECT refusal: Conn::receive writes private, no-store without making a response",
        ),
        ("security/violations.rs", "StatusCode::UNSUPPORTED_MEDIA_TYPE,", 1, "a reason, which the extractor marks as it answers"),
        ("security/violations.rs", "let refused = |_| (StatusCode::BAD_REQUEST", 1, "a reason, which the extractor marks"),
        ("security/violations.rs", "_ => Err((StatusCode::BAD_REQUEST", 1, "a reason, which the extractor marks"),
    ];
    let Some(sources) = failure_check::sources() else { return };
    let mut unmarked = Vec::new();
    for (file, text) in &sources {
        for (line, holds) in failure_check::unmarked(file, text) {
            unmarked.push((file.clone(), line, holds));
        }
    }
    let mut wrong = Vec::new();
    for (file, line, text) in &unmarked {
        if !OWN.iter().any(|(own, holds, _, _)| own == file && text.contains(holds)) {
            wrong.push(format!("{file}:{line}: {text}"));
        }
    }
    for (file, holds, lines, why) in OWN {
        let mut found: Vec<usize> =
            unmarked.iter().filter(|(at, _, text)| at == file && text.contains(holds)).map(|(_, line, _)| *line).collect();
        found.dedup();
        if found.len() != *lines {
            wrong.push(format!("{file}: {} lines hold {holds:?}, not {lines} ({why}): change the list", found.len()));
        }
    }
    assert!(
        wrong.is_empty(),
        "a failure made without Error::corten, cache::unshared, cache::unshared_in_place_of or \
         upgrade::refuse_switch; mark it, add it to \
         every_failure_corten_makes_is_never_shared, or list it here with why it may: {wrong:#?}"
    );
}
/// The source check refuses each failure on its own, not the function it is in: a failure whose
/// mark was taken off is found though its function makes another failure marked, a mark's name in
/// a string or a comment does not count, and an `Error` made with `Error::new` passed as a function
/// counts as one, and a binding is checked at each use (review round 14 of #1890: a marked early
/// return beside an unmarked final expression of the same binding). Review round 13 found three
/// changes the check it replaced let through: they are the first three cases on the repository's
/// own source.
#[test]
fn the_source_check_finds_each_failure_on_its_own() {
    let found =
        |file: &str, text: &str| failure_check::unmarked(file, text).into_iter().map(|(_, holds)| holds).collect::<Vec<_>>();
    // Small sources of their own, so this half runs anywhere.
    let unmarked = [
        // A function that marks one failure and not the other.
        (
            "fn f(x: bool) -> Response {\n    if x {\n        return crate::cache::unshared(StatusCode::NOT_FOUND.into_response());\n    }\n    StatusCode::SERVICE_UNAVAILABLE.into_response()\n}\n",
            "StatusCode::SERVICE_UNAVAILABLE.into_response()",
        ),
        // A mark's name in a string or a comment.
        (
            "fn f() -> Response {\n    let res = StatusCode::BAD_REQUEST.into_response(); // crate::cache::unshared(res)\n    let _ = \"crate::cache::unshared(res)\";\n    res\n}\n",
            "let res = StatusCode::BAD_REQUEST.into_response();",
        ),
        // `Error::new` passed as a function.
        (
            "fn f(to: &str) -> Result<HeaderValue, Error> {\n    let value = HeaderValue::try_from(to).map_err(Error::new)?;\n    Ok(value)\n}\n",
            "map_err(Error::new)",
        ),
        // A status set on a response that was not marked where it was made.
        (
            "fn f() -> Response {\n    let mut res = \"no\".into_response();\n    *res.status_mut() = StatusCode::FORBIDDEN;\n    res\n}\n",
            "*res.status_mut() = StatusCode::FORBIDDEN;",
        ),
        // A JSON-RPC error made without a mark.
        ("fn f(id: Value) -> Response {\n    reply(id, Err((-32601, \"method not found\".into())))\n}\n", "reply(id, Err((-32601,"),
        // One binding, a marked early return and an unmarked final expression (review round 14).
        (
            "fn f(condition: bool) -> Response {\n    let status = StatusCode::FORBIDDEN;\n    if condition {\n        return crate::cache::unshared(status.into_response());\n    }\n    status.into_response()\n}\n",
            "let status = StatusCode::FORBIDDEN;",
        ),
        // The same with the unmarked use first.
        (
            "fn f(condition: bool) -> Response {\n    let status = StatusCode::FORBIDDEN;\n    if condition {\n        return status.into_response();\n    }\n    crate::cache::unshared(status.into_response())\n}\n",
            "let status = StatusCode::FORBIDDEN;",
        ),
    ];
    for (source, holds) in unmarked {
        let got = found("x.rs", source);
        assert!(got.iter().any(|line| line.contains(holds)), "not found: {holds}, in {got:?}\n{source}");
    }
    let marked = [
        "fn f() -> Response {\n    crate::cache::unshared(StatusCode::NOT_FOUND.into_response())\n}\n",
        "fn f(to: &str) -> Result<HeaderValue, Error> {\n    HeaderValue::try_from(to).map_err(Error::corten)\n}\n",
        "fn f() -> Response {\n    let mut res = crate::cache::unshared(\"no\".into_response());\n    *res.status_mut() = StatusCode::FORBIDDEN;\n    res\n}\n",
        "fn f(ok: bool) -> Response {\n    let status = if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST };\n    crate::cache::unshared(status.into_response())\n}\n",
        "fn f() -> Response {\n    let refused = |status: StatusCode| crate::cache::unshared(status.into_response());\n    refused(StatusCode::GONE)\n}\n",
        "fn f(status: StatusCode) -> bool {\n    status == StatusCode::NOT_FOUND || matches!(status, StatusCode::GONE)\n}\n",
        // One binding, every exit marked.
        "fn f(condition: bool) -> Response {\n    let status = StatusCode::FORBIDDEN;\n    if condition {\n        return crate::cache::unshared(status.into_response());\n    }\n    crate::cache::unshared(status.into_response())\n}\n",
    ];
    for source in marked {
        let got = found("x.rs", source);
        assert!(got.is_empty(), "{got:?}\n{source}");
    }
    // The three changes review round 13 found the previous check let through, and a fourth on the
    // MCP endpoint's own helper, each made to the repository's source.
    let Some(sources) = failure_check::sources() else { return };
    let source = |file: &str| sources.iter().find(|(name, _)| name == file).map(|(_, text)| text.clone()).unwrap();
    for (file, from, to, holds) in [
        // The deadline's 503 without its wrapper, in a function that makes other failures marked.
        (
            "page.rs",
            "crate::cache::unshared(StatusCode::SERVICE_UNAVAILABLE.into_response())",
            "StatusCode::SERVICE_UNAVAILABLE.into_response()",
            "let mut res = StatusCode::SERVICE_UNAVAILABLE.into_response();",
        ),
        // The MCP endpoint's mark replaced by an unused string that names it.
        (
            "agent.rs",
            "let mut res = crate::cache::unshared(json_response(",
            "let _ = \"crate::cache::unshared\";\n    let mut res = (json_response(",
            "*res.status_mut() = StatusCode::BAD_REQUEST;",
        ),
        // `map_err(Error::corten)` made `map_err(Error::new)`.
        ("page.rs", "map_err(Error::corten)", "map_err(Error::new)", "map_err(Error::new)"),
        // The helper every other JSON-RPC error goes through, without its mark.
        (
            "agent.rs",
            "let mut res = crate::cache::unshared(reply(id, Err((code, message))));",
            "let mut res = reply(id, Err((code, message)));\n    let _ = \"unshared\";",
            "helper rpc_error",
        ),
    ] {
        let text = source(file);
        assert!(text.contains(from), "{file} no longer holds {from:?}: change this case to what it holds now");
        let before = found(file, &text);
        let after = found(file, &text.replacen(from, to, 1));
        let new: Vec<_> = after.iter().filter(|line| !before.contains(line)).collect();
        assert!(new.iter().any(|line| line.contains(holds)), "{file}: {from:?} made {to:?} was not found: {new:?}");
    }
}

/// The source check's reading of Rust: tokens, not a parse (see
/// `corten_makes_its_failures_through_the_constructors_that_mark_them` for what that leaves out).
mod failure_check {
    /// The failing statuses, by `http::StatusCode`'s names.
    const FAILING: &[&str] = &[
        "BAD_REQUEST",
        "UNAUTHORIZED",
        "PAYMENT_REQUIRED",
        "FORBIDDEN",
        "NOT_FOUND",
        "METHOD_NOT_ALLOWED",
        "NOT_ACCEPTABLE",
        "PROXY_AUTHENTICATION_REQUIRED",
        "REQUEST_TIMEOUT",
        "CONFLICT",
        "GONE",
        "LENGTH_REQUIRED",
        "PRECONDITION_FAILED",
        "PAYLOAD_TOO_LARGE",
        "URI_TOO_LONG",
        "UNSUPPORTED_MEDIA_TYPE",
        "RANGE_NOT_SATISFIABLE",
        "EXPECTATION_FAILED",
        "IM_A_TEAPOT",
        "MISDIRECTED_REQUEST",
        "UNPROCESSABLE_ENTITY",
        "LOCKED",
        "FAILED_DEPENDENCY",
        "TOO_EARLY",
        "UPGRADE_REQUIRED",
        "PRECONDITION_REQUIRED",
        "TOO_MANY_REQUESTS",
        "REQUEST_HEADER_FIELDS_TOO_LARGE",
        "UNAVAILABLE_FOR_LEGAL_REASONS",
        "INTERNAL_SERVER_ERROR",
        "NOT_IMPLEMENTED",
        "BAD_GATEWAY",
        "SERVICE_UNAVAILABLE",
        "GATEWAY_TIMEOUT",
        "HTTP_VERSION_NOT_SUPPORTED",
        "VARIANT_ALSO_NEGOTIATES",
        "INSUFFICIENT_STORAGE",
        "LOOP_DETECTED",
        "NOT_EXTENDED",
        "NETWORK_AUTHENTICATION_REQUIRED",
    ];

    /// The marks, each read as a token (not after a letter, a digit or `_`): a constructor that
    /// marks the failure it makes, or a value answered only marked, taken at its word.
    pub(super) const MARKS: &[&str] = &[
        "Error::corten",
        "unshared(",
        "unshared_in_place_of(",
        // The wire-only switch refusal clears the old head and marks the replacement Unshared.
        "upgrade::refuse_switch(",
        // Either passed as a function: `.map(cache::unshared)`.
        "unshared)",
        "corten: true",
        "corten: self.corten",
        // Mark themselves as they become a response.
        "BodyRejection::new(",
        "FormRejection::invalid(",
        "Why::Refusal",
        // agent.rs: answered by `rpc_error` alone.
        "CallError::Rpc(",
    ];

    /// A file's functions that mark what they make, each checked to hold one of [`MARKS`].
    pub(super) const HELPERS: &[(&str, &str)] = &[("agent.rs", "rpc_error"), ("response.rs", "invalid_header")];

    /// The crate's source files outside the tests, by their path under `src/`, or `None` outside
    /// the repository.
    pub(super) fn sources() -> Option<Vec<(String, String)>> {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
                let path = entry.path();
                let name = entry.file_name().into_string().unwrap();
                if path.is_dir() {
                    if name != "tests" && name != "type_tests" {
                        files(&path, out);
                    }
                } else if name.ends_with(".rs") && name != "tests.rs" {
                    out.push(path);
                }
            }
        }
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        if !src.join("cache.rs").is_file() {
            return None;
        }
        let mut paths = Vec::new();
        files(&src, &mut paths);
        paths.sort();
        Some(
            paths
                .into_iter()
                .map(|path| {
                    let file = path.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
                    (file, std::fs::read_to_string(&path).unwrap())
                })
                .collect(),
        )
    }

    /// The source's failures with none of [`MARKS`] where they are made or go next, by line (`0`
    /// for a helper of [`HELPERS`] that holds none) and what that line holds.
    pub(super) fn unmarked(file: &str, text: &str) -> Vec<(usize, String)> {
        let cleaned = clean(text);
        let t = &cleaned[..];
        let helpers: Vec<&[u8]> = HELPERS.iter().filter(|(at, _)| *at == file).map(|(_, name)| name.as_bytes()).collect();
        let mut found = Vec::new();
        for name in &helpers {
            let body = fn_named(t, name).map(|start| {
                let open = find(t, start, b"{").map_or(t.len(), |i| i + 1);
                &t[start..block_end(t, open)]
            });
            if !body.is_some_and(|body| marked(body, &[])) {
                found.push((0, format!("helper {} marks nothing", String::from_utf8_lossy(name))));
            }
        }
        for p in producers(t) {
            let f = function(t, p);
            // The helpers, and the closures of the same function made before it that mark.
            let mut names = helpers.clone();
            let mut from = f;
            while let Some(i) = find(&t[..p], from, b"let") {
                from = i + 3;
                let Some((start, end)) = let_at(t, i, false) else { continue };
                let eq = skip_space(t, end);
                if at(t, eq) != b'=' {
                    continue;
                }
                let mut body = skip_space(t, eq + 1);
                if t[body..].starts_with(b"move") && at(t, body + 4).is_ascii_whitespace() {
                    body = skip_space(t, body + 4);
                }
                if at(t, body) == b'|' {
                    let (s, e) = scope(t, body + 1);
                    if marked(&t[s..e], &helpers) {
                        names.push(&t[start..end]);
                    }
                }
            }
            let (s, e) = scope(t, p);
            let mut ok = marked(&t[s..e], &names);
            let head = trim(&t[s..e]);
            // A status set on a response: marked where the response was bound.
            if !ok && head.starts_with(b"*") {
                let v = skip_space(head, 1);
                let v_end = ident(head, v);
                if v_end > v && head[v_end..].starts_with(b".status_mut()") && at(head, skip_space(head, v_end + 13)) == b'=' {
                    if let Some(made) = bound(t, f, s, &head[v..v_end]) {
                        let (bs, be) = scope(t, made);
                        ok = marked(&t[bs..be], &names);
                    }
                }
            }
            // A value bound to a name: marked where the name is used, in the rest of its block, at
            // every use, since each may be an exit of its own (a marked early return does not mark
            // the unmarked final expression after it). A binding no statement uses is unmarked.
            if !ok {
                if let Some((v, v_end)) = let_at(head, 0, true) {
                    let name = &head[v..v_end];
                    let end = block_end(t, e);
                    let mut from = e;
                    let mut uses = 0;
                    let mut every = true;
                    while let Some(i) = find(&t[..end], from, name) {
                        from = i + 1;
                        if word(before(t, i)) || word(at(t, i + name.len())) {
                            continue;
                        }
                        uses += 1;
                        let (us, ue) = scope(t, i);
                        if !marked(&t[us..ue], &names) {
                            every = false;
                            break;
                        }
                    }
                    ok = uses > 0 && every;
                }
            }
            if !ok {
                let line = t[..p].iter().filter(|&&c| c == b'\n').count() + 1;
                found.push((line, text.lines().nth(line - 1).unwrap_or("").trim().to_owned()));
            }
        }
        found
    }

    /// Where the last binding of `name` in `t[from..to]` (`let name =`, `let mut name =` or a
    /// statement `name = ..`) gives it its value.
    fn bound(t: &[u8], from: usize, to: usize, name: &[u8]) -> Option<usize> {
        let mut last = None;
        let mut k = from;
        while let Some(i) = find(&t[..to], k, name) {
            k = i + 1;
            if word(before(t, i)) || word(at(t, i + name.len())) {
                continue;
            }
            let eq = skip_space(t, i + name.len());
            if at(t, eq) != b'=' || at(t, eq + 1) == b'=' {
                continue;
            }
            let lead = trim_end(&t[from..i]);
            let declared = ends_with_word(lead, "let")
                || (ends_with_word(lead, "mut") && ends_with_word(trim_end(&lead[..lead.len() - 3]), "let"))
                || lead.last().is_some_and(|c| b";{}".contains(c));
            if declared {
                last = Some(eq + 1);
            }
        }
        last
    }

    /// Whether `x` holds one of [`MARKS`], or calls one of `names` (a helper or a closure that
    /// marks).
    fn marked(x: &[u8], names: &[&[u8]]) -> bool {
        MARKS.iter().any(|mark| holds(x, mark.as_bytes(), false)) || names.iter().any(|name| holds(x, name, true))
    }

    /// Where the source makes a failure: a failing status named to answer with (not one compared,
    /// matched or mapped from), an `Error` made with `Error::new`, `Error::status`,
    /// `Error::not_found` or `Error { status, .. }`, and a JSON-RPC error code.
    fn producers(t: &[u8]) -> Vec<usize> {
        let mut out = Vec::new();
        let mut from = 0;
        while let Some(i) = find(t, from, b"StatusCode::") {
            from = i + 1;
            let name = i + "StatusCode::".len();
            let mut end = name;
            while end < t.len() && (t[end].is_ascii_uppercase() || t[end] == b'_') {
                end += 1;
            }
            if !FAILING.iter().any(|failing| failing.as_bytes() == &t[name..end]) || word(at(t, end)) {
                continue;
            }
            let line = t[..i].iter().rposition(|&c| c == b'\n').map_or(0, |k| k + 1);
            let line_end = find(t, i, b"\n").unwrap_or(t.len());
            let mut lead = &t[line..i];
            for path in [&b"::http::"[..], b"http::", b"crate::"] {
                if let Some(rest) = lead.strip_suffix(path) {
                    lead = rest;
                    break;
                }
            }
            let lead = trim_end(lead);
            let rest = trim(&t[end..line_end]);
            let compared = lead.ends_with(b"==") || lead.ends_with(b"!=") || lead.ends_with(b"|");
            let pattern = rest.starts_with(b"|") || rest.starts_with(b"=>");
            let mapped = lead.ends_with(b"=>") && (rest.is_empty() || rest == b",");
            if !(compared || pattern || mapped || find(&t[line..line_end], 0, b"matches!(").is_some()) {
                out.push(i);
            }
        }
        let mut from = 0;
        while let Some(i) = find(t, from, b"Error") {
            from = i + 1;
            let rest = &t[i + "Error".len()..];
            let made =
                [&b"::new"[..], b"::status", b"::not_found"].iter().any(|k| rest.starts_with(k) && !word(at(rest, k.len())))
                    || rest.starts_with(b" { status");
            let p = if t[..i].ends_with(b"crate::") { i - "crate::".len() } else { i };
            if made && !(word(before(t, p)) || before(t, p) == b':') {
                out.push(p);
            }
        }
        let mut from = 0;
        while let Some(i) = find(t, from, b"-32") {
            from = i + 1;
            let digit = |k: usize| at(t, i + k).is_ascii_digit();
            let code = (at(t, i + 3) == b'0' && digit(4) && digit(5))
                || (matches!(at(t, i + 3), b'6' | b'7') && at(t, i + 4) == b'0' && digit(5));
            if code && !word(at(t, i + 6)) {
                out.push(i);
            }
        }
        out.sort_unstable();
        out
    }

    /// The statement, or the match arm, the offset `p` is in: through the struct literals, macro
    /// bodies and `if`/`else` blocks around it, which are part of one expression.
    fn scope(t: &[u8], p: usize) -> (usize, usize) {
        let (mut depth, mut start, mut arm, mut through) = (0i32, 0, false, 0usize);
        for i in (0..p).rev() {
            match t[i] {
                // A block with no `;` after it (an `if`, a `match`, a macro's body) ends its
                // statement where the next one starts with a word.
                b'}' if depth == 0 && starts_statement(t, i + 1) => {
                    start = i + 1;
                    break;
                }
                b')' | b']' | b'}' => depth += 1,
                b'(' | b'[' => depth -= 1,
                b'{' if depth > 0 => depth -= 1,
                b'{' if group(t, i) || valued(t, i) => through += 1,
                b'{' | b';' if t[i] == b'{' || depth <= 0 => {
                    start = i + 1;
                    break;
                }
                b'>' if before(t, i) == b'=' && depth <= 0 => {
                    start = i + 1;
                    arm = true;
                    break;
                }
                _ => {}
            }
        }
        let (mut depth, mut braces, mut end) = (0i32, 0usize, t.len());
        for (i, &c) in t.iter().enumerate().skip(p) {
            match c {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth -= 1,
                b'{' => braces += 1,
                b'}' if braces > 0 => braces -= 1,
                b'}' if through > 0 => through -= 1,
                b'}' => {
                    end = i;
                    break;
                }
                b';' | b',' if depth <= 0 && braces == 0 && (c == b';' || arm) => {
                    end = i;
                    break;
                }
                _ => {}
            }
        }
        (start, end)
    }

    /// Whether what follows a `}` at `i` is a statement of its own: a word that is not `else` or
    /// `as`.
    fn starts_statement(t: &[u8], i: usize) -> bool {
        let k = skip_space(t, i);
        let mut end = k;
        while word(at(t, end)) {
            end += 1;
        }
        end > k && !at(t, k).is_ascii_digit() && !matches!(&t[k..end], b"else" | b"as")
    }

    /// Whether the `{` at `i` opens a struct literal or a macro's body rather than a block.
    fn group(t: &[u8], i: usize) -> bool {
        let Some(k) = t[..i].iter().rposition(|c| !c.is_ascii_whitespace()) else { return false };
        if b"([,!".contains(&t[k]) {
            return true;
        }
        let mut start = k + 1;
        while start > 0 && word(t[start - 1]) {
            start -= 1;
        }
        let id = &t[start..=k];
        if !id.first().is_some_and(u8::is_ascii_uppercase) || !id.iter().any(u8::is_ascii_lowercase) {
            return false;
        }
        while start >= 2 && t[start - 1] == b':' && t[start - 2] == b':' {
            start -= 2;
            while start > 0 && word(t[start - 1]) {
                start -= 1;
            }
        }
        let lead = trim_end(&t[..start]);
        !(lead.ends_with(b"->")
            || lead.ends_with(b":")
            || lead.ends_with(b"<")
            || lead.ends_with(b"+")
            || ["impl", "for", "struct", "enum", "trait", "dyn"].iter().any(|w| ends_with_word(lead, w)))
    }

    /// Whether the `{` at `i` opens a block whose value is the expression's: an `if`'s or an
    /// `else`'s.
    fn valued(t: &[u8], i: usize) -> bool {
        let lead = trim_end(&t[..i]);
        if ends_with_word(lead, "else") {
            return true;
        }
        let mut depth = 0;
        let mut start = 0;
        for k in (0..lead.len()).rev() {
            match lead[k] {
                b')' | b']' | b'}' => depth += 1,
                b'(' | b'[' | b'{' if depth > 0 => depth -= 1,
                b'(' | b'[' | b'{' | b';' if lead[k] != b';' || depth == 0 => {
                    start = k + 1;
                    break;
                }
                _ => {}
            }
        }
        let head = &lead[start..];
        let has_if = (0..head.len()).any(|k| {
            head[k..].starts_with(b"if") && (k == 0 || !word(head[k - 1])) && head.get(k + 2).is_some_and(u8::is_ascii_whitespace)
        });
        has_if && !holds(head, b"fn", true)
    }

    /// The end of the block the offset `p` is in: its unmatched `}`.
    fn block_end(t: &[u8], p: usize) -> usize {
        let mut depth = 0;
        for (i, &c) in t.iter().enumerate().skip(p) {
            if c == b'{' {
                depth += 1;
            } else if c == b'}' {
                if depth == 0 {
                    return i;
                }
                depth -= 1;
            }
        }
        t.len()
    }

    /// Where the last `fn` before `p` starts: the function `p` is in, as far as tokens tell.
    fn function(t: &[u8], p: usize) -> usize {
        let mut last = 0;
        let mut from = 0;
        while let Some(i) = find(&t[..p], from, b"fn") {
            from = i + 2;
            let name = skip_space(t, i + 2);
            if !word(before(t, i)) && at(t, i + 2).is_ascii_whitespace() && ident(t, name) > name {
                last = i;
            }
        }
        last
    }

    /// Where `fn name` starts.
    fn fn_named(t: &[u8], name: &[u8]) -> Option<usize> {
        let mut from = 0;
        while let Some(i) = find(t, from, b"fn ") {
            from = i + 1;
            if !word(before(t, i)) && t[i + 3..].starts_with(name) && !word(at(t, i + 3 + name.len())) {
                return Some(i);
            }
        }
        None
    }

    /// `let` at `i`, then a name (after `mut` if `mutable`): where the name starts and ends.
    fn let_at(t: &[u8], i: usize, mutable: bool) -> Option<(usize, usize)> {
        if !t[i..].starts_with(b"let") || word(before(t, i)) || !at(t, i + 3).is_ascii_whitespace() {
            return None;
        }
        let mut name = skip_space(t, i + 3);
        if mutable && t[name..].starts_with(b"mut") && at(t, name + 3).is_ascii_whitespace() {
            name = skip_space(t, name + 3);
        }
        let end = ident(t, name);
        (end > name && !word(at(t, end))).then_some((name, end))
    }

    /// The end of a lowercase name starting at `i` (`i` if there is none).
    fn ident(t: &[u8], i: usize) -> usize {
        if !(at(t, i).is_ascii_lowercase() || at(t, i) == b'_') {
            return i;
        }
        let mut end = i;
        while at(t, end).is_ascii_lowercase() || at(t, end).is_ascii_digit() || at(t, end) == b'_' {
            end += 1;
        }
        end
    }

    /// The source without its test modules, with its comments and the insides of its string and
    /// character literals blanked: the same lines, so a line number is the source's.
    fn clean(text: &str) -> Vec<u8> {
        let kept = without_tests(text);
        let t = kept.as_bytes();
        let n = t.len();
        let mut out = t.to_vec();
        let blank = |out: &mut Vec<u8>, from: usize, to: usize| {
            for c in out.iter_mut().take(to.min(n)).skip(from) {
                if *c != b'\n' {
                    *c = b' ';
                }
            }
        };
        let mut i = 0;
        while i < n {
            let c = t[i];
            if c == b'/' && at(t, i + 1) == b'/' {
                let end = find(t, i, b"\n").unwrap_or(n);
                blank(&mut out, i, end);
                i = end;
                continue;
            }
            if c == b'/' && at(t, i + 1) == b'*' {
                let (mut depth, mut k) = (1, i + 2);
                while k < n && depth > 0 {
                    if t[k] == b'/' && at(t, k + 1) == b'*' {
                        depth += 1;
                        k += 2;
                    } else if t[k] == b'*' && at(t, k + 1) == b'/' {
                        depth -= 1;
                        k += 2;
                    } else {
                        k += 1;
                    }
                }
                blank(&mut out, i, k);
                i = k;
                continue;
            }
            if (c == b'r' || (c == b'b' && at(t, i + 1) == b'r')) && !word(before(t, i)) {
                let mut k = if c == b'b' { i + 2 } else { i + 1 };
                let mut hashes = 0;
                while at(t, k) == b'#' {
                    hashes += 1;
                    k += 1;
                }
                if at(t, k) == b'"' {
                    let close: Vec<u8> = std::iter::once(b'"').chain(std::iter::repeat_n(b'#', hashes)).collect();
                    let end = find(t, k + 1, &close).unwrap_or(n);
                    blank(&mut out, k + 1, end);
                    i = end + close.len();
                    continue;
                }
            }
            if c == b'"' {
                let mut k = i + 1;
                while k < n && t[k] != b'"' {
                    if t[k] == b'\\' {
                        k += 1;
                    }
                    k += 1;
                }
                blank(&mut out, i + 1, k);
                i = k + 1;
                continue;
            }
            if c == b'\'' {
                if at(t, i + 1) == b'\\' {
                    let end = find(t, i + 3, b"'").unwrap_or(n);
                    blank(&mut out, i + 1, end);
                    i = end + 1;
                    continue;
                }
                if at(t, i + 2) == b'\'' {
                    blank(&mut out, i + 1, i + 2);
                    i += 3;
                    continue;
                }
            }
            i += 1;
        }
        out
    }

    /// The source with each `#[cfg(test)]` module's lines emptied.
    fn without_tests(text: &str) -> String {
        let mut lines: Vec<&str> = text.split('\n').collect();
        let mut at = 0;
        while at < lines.len() {
            if lines[at].trim() == "#[cfg(test)]" {
                let mut item = at + 1;
                while item < lines.len() && lines[item].trim().starts_with("#[") {
                    item += 1;
                }
                if let Some(line) = lines.get(item).filter(|line| line.trim_end().ends_with('{') && line.contains("mod ")) {
                    let close = format!("{}}}", &line[..line.len() - line.trim_start().len()]);
                    let end = (item + 1..lines.len()).find(|&k| lines[k].trim_end() == close).unwrap_or(lines.len() - 1);
                    for line in &mut lines[at..=end] {
                        *line = "";
                    }
                    at = end;
                }
            }
            at += 1;
        }
        lines.join("\n")
    }

    fn word(c: u8) -> bool {
        c.is_ascii_alphanumeric() || c == b'_'
    }

    /// The byte at `i`, or `0` past the end.
    fn at(t: &[u8], i: usize) -> u8 {
        t.get(i).copied().unwrap_or(0)
    }

    /// The byte before `i`, or `0` at the start.
    fn before(t: &[u8], i: usize) -> u8 {
        i.checked_sub(1).map_or(0, |i| t[i])
    }

    fn skip_space(t: &[u8], mut i: usize) -> usize {
        while at(t, i).is_ascii_whitespace() {
            i += 1;
        }
        i
    }

    fn find(t: &[u8], from: usize, what: &[u8]) -> Option<usize> {
        t.get(from..)?.windows(what.len()).position(|window| window == what).map(|i| from + i)
    }

    fn trim_end(t: &[u8]) -> &[u8] {
        &t[..t.iter().rposition(|c| !c.is_ascii_whitespace()).map_or(0, |i| i + 1)]
    }

    fn trim(t: &[u8]) -> &[u8] {
        let t = trim_end(t);
        &t[t.iter().position(|c| !c.is_ascii_whitespace()).unwrap_or(t.len())..]
    }

    /// Whether `t` ends with the word `w`.
    fn ends_with_word(t: &[u8], w: &str) -> bool {
        t.ends_with(w.as_bytes()) && !word(before(t, t.len() - w.len()))
    }

    /// Whether `t` holds `what` with no letter, digit or `_` before it, nor after it if `whole`.
    fn holds(t: &[u8], what: &[u8], whole: bool) -> bool {
        let mut from = 0;
        while let Some(i) = find(t, from, what) {
            from = i + 1;
            if !word(before(t, i)) && !(whole && word(at(t, i + what.len()))) {
                return true;
            }
        }
        false
    }
}

/// The mark of a failure Corten made (`Error::corten`) is a flag in what was the padding of
/// `Error`: it takes no room in a handler's `Result`.
#[test]
fn the_mark_of_corten_s_failure_takes_no_room_in_an_error() {
    assert_eq!(std::mem::size_of::<Error>(), std::mem::size_of::<(StatusCode, Box<dyn std::error::Error + Send + Sync>)>());
}

/// `cache::settle_drawn` with no default `Cache-Control`
/// ([`crate::security::Policy::without_default_cache_control`]): an answer that says nothing of
/// caching and is no visitor's goes out with no line, credentials alone not making it one; one
/// that read a caller, carries the nonce or is marked [`crate::cache::Personal`] is still
/// `private, no-cache`; and one that says how it is cached ([`Public`], [`NoStore`], a header of
/// its own) goes out as it does with the default.
#[test]
fn without_the_default_cache_control_only_a_visitor_s_answer_is_made_private() {
    use crate::cache::{settle_drawn, Seen};
    let anyone = || Seen { credentials: false, caller: false, partial: false, nonce: false, dev: false };
    let sent = |mut res: Response, seen: Seen, cache_default: bool| {
        settle_drawn(&mut res, seen, "/", false, cache_default);
        res.headers().get_all(header::CACHE_CONTROL).iter().map(|line| line.to_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let plain = || "ok".into_response();
    assert_eq!(sent(plain(), anyone(), true), ["private, no-cache"], "the default");
    assert!(sent(plain(), anyone(), false).is_empty(), "no one's");
    assert!(sent(plain(), Seen { credentials: true, ..anyone() }, false).is_empty(), "credentials alone");
    assert_eq!(sent(plain(), Seen { caller: true, ..anyone() }, false), ["private, no-cache"], "a caller read");
    assert_eq!(sent(plain(), Seen { nonce: true, ..anyone() }, false), ["private, no-cache"], "the nonce");
    let personal = || {
        let mut res = plain();
        res.extensions_mut().insert(crate::cache::Personal);
        res
    };
    assert_eq!(sent(personal(), anyone(), false), ["private, no-cache"], "marked Personal");
    let minute = std::time::Duration::from_secs(60);
    let own = || {
        let mut res = plain();
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("max-age=30"));
        res
    };
    let said: [(&str, &dyn Fn() -> Response); 3] = [
        ("Public", &|| Public::new(minute, "ok").into_response()),
        ("NoStore", &|| NoStore("ok").into_response()),
        ("its own header", &own),
    ];
    for (what, answer) in said {
        for credentials in [false, true] {
            let seen = || Seen { credentials, ..anyone() };
            let with = sent(answer(), seen(), true);
            assert!(!with.is_empty(), "{what}");
            assert_eq!(sent(answer(), seen(), false), with, "{what}, credentials {credentials}");
        }
    }
}
