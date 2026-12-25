//! The tag of an answer a shared cache may hold and the tag of the same bytes sent to one visitor,
//! and what an answer a cache joins to one it holds carries (RFC 9111 4.3.4, 4.3.5 and 3.4).

use super::*;
use crate::security::Policy;

const MINUTE: Duration = Duration::from_secs(60);
const SESSION: &str = "session=renewed; Path=/; HttpOnly";

/// Gives a signed-in visitor's session a new lifetime on every answer, and writes `cdn`, if any, as
/// the lifetime a CDN reads first on every answer.
#[derive(Clone, Copy, Default)]
struct Renews {
    cdn: Option<&'static str>,
}

impl crate::Middleware for Renews {
    async fn call(&self, req: Request, next: impl crate::Next) -> Response {
        let signed_in = [header::COOKIE, header::AUTHORIZATION]
            .iter()
            .any(|name| req.headers().get(name).is_some_and(|value| value.as_bytes().ends_with(b"ann")));
        let mut res = next.run(req).await;
        if signed_in {
            res.headers_mut().append(header::SET_COOKIE, HeaderValue::from_static(SESSION));
        }
        if let Some(cdn) = self.cdn {
            res.headers_mut().insert("cdn-cache-control", HeaderValue::from_static(cdn));
        }
        res
    }
}

/// Narrows the answer to a signed-in visitor by what it adds to its `Cache-Control`, at the end of
/// the line there is or as a line of its own (`apart`).
#[derive(Clone, Copy)]
struct Narrows {
    adds: &'static str,
    apart: bool,
}

impl crate::Middleware for Narrows {
    async fn call(&self, req: Request, next: impl crate::Next) -> Response {
        let signed_in = req.headers().contains_key(header::COOKIE);
        let mut res = next.run(req).await;
        if signed_in && self.apart {
            res.headers_mut().append(header::CACHE_CONTROL, HeaderValue::from_static(self.adds));
        } else if signed_in {
            let says = res.headers()[header::CACHE_CONTROL].to_str().unwrap();
            let says = HeaderValue::from_str(&format!("{says},{}", self.adds)).unwrap();
            res.headers_mut().insert(header::CACHE_CONTROL, says);
        }
        res
    }
}

/// An answer's head.
struct Got {
    status: StatusCode,
    headers: http::HeaderMap,
}

impl Got {
    fn tag(&self) -> &str {
        self.said("etag").expect("a tag")
    }

    fn said(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(|value| value.to_str().unwrap())
    }

    fn renews(&self) -> bool {
        self.said("set-cookie") == Some(SESSION)
    }
}

async fn ask(router: &Router, method: &str, uri: &str, lines: &[(&str, &str)]) -> Got {
    let mut req = Request::builder().method(method).uri(uri).header("accept", "text/html").header("accept-encoding", "gzip");
    for (name, value) in lines {
        req = req.header(*name, *value);
    }
    let (parts, _) = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap().into_parts();
    Got { status: parts.status, headers: parts.headers }
}

fn app(routes: Table) -> App {
    App::new(Routes::from(routes)).policy(Policy::new().any_host())
}

const BY_COOKIE: (&str, &str) = ("cookie", "session=ann");
const BY_HEADER: (&str, &str) = ("authorization", "Bearer ann");

/// At `uri` the answer to a visitor without a session is one a shared cache may hold, and the same
/// bytes go to one with a session (`member`) as theirs alone. Each is answered `304` for its own tag
/// only, the member's with the new session.
async fn held_apart(router: &Router, uri: &str, member: (&str, &str), case: &str) {
    for method in ["GET", "HEAD"] {
        let case = format!("{method} {uri}, {member:?}, {case}");
        let everyone = ask(router, method, uri, &[]).await;
        assert_eq!((everyone.status, everyone.said("set-cookie")), (StatusCode::OK, None), "{case}");
        let theirs = everyone.tag().to_owned();

        let own_answer = ask(router, method, uri, &[member, ("if-none-match", &theirs)]).await;
        assert_eq!(own_answer.status, StatusCode::OK, "{case}: asked with everyone's tag");
        assert!(own_answer.renews(), "{case}");
        let says = own_answer.said("cache-control").unwrap();
        assert!(crate::cache::says(says.as_bytes()).private, "{case}: {says}");
        assert_eq!(own_answer.said("cdn-cache-control"), None, "{case}");
        let own = own_answer.tag().to_owned();
        assert_ne!(own, theirs, "{case}");

        let again = ask(router, method, uri, &[member, ("if-none-match", &own)]).await;
        assert_eq!((again.status, again.tag()), (StatusCode::NOT_MODIFIED, &*own), "{case}: asked with its own tag");
        assert!(again.renews(), "{case}: a 304 for the member's own copy renews the session");
        assert_eq!(again.said("cache-control"), own_answer.said("cache-control"), "{case}");

        let back = ask(router, method, uri, &[("if-none-match", &own)]).await;
        assert_eq!((back.status, back.tag()), (StatusCode::OK, &*theirs), "{case}: everyone's, asked with the member's tag");
        let fresh = ask(router, method, uri, &[("if-none-match", &theirs)]).await;
        assert_eq!((fresh.status, fresh.tag()), (StatusCode::NOT_MODIFIED, &*theirs), "{case}");
        assert_eq!(fresh.said("cache-control"), everyone.said("cache-control"), "{case}");

        // A cache that names every tag it holds is told which one stands.
        let both = format!("{theirs}, {own}");
        for (lines, tag) in [(vec![member, ("if-none-match", &*both)], &own), (vec![("if-none-match", &*both)], &theirs)] {
            let got = ask(router, method, uri, &lines).await;
            assert_eq!((got.status, got.tag()), (StatusCode::NOT_MODIFIED, &**tag), "{case}: {both}");
        }
    }
}

#[tokio::test]
async fn a_public_page_has_a_tag_of_its_own_for_a_signed_in_visitor() {
    let routes = || {
        Table::new()
            .route(
                "/news",
                get(|req: Req| async move { Public::new(MINUTE, req.test_page_for("News", html! { <p>"news"</p> })) }),
            )
            .route("/text", get(|| async { Public::new(MINUTE, "text".repeat(600)) }))
            .route("/file", get(|| async { Public::new(MINUTE, crate::Media::new("image/png", vec![7; 2_000])) }))
    };
    for dev in [false, true] {
        for keeps in [true, false] {
            for cdn in [None, Some("max-age=600")] {
                let app = app(routes()).dev(dev);
                let app = if keeps { app } else { app.kept_answers(0) };
                let router = app.middleware(Renews { cdn }).router();
                for uri in ["/news", "/text", "/file"] {
                    for member in [BY_COOKIE, BY_HEADER] {
                        held_apart(&router, uri, member, &format!("dev {dev}, keeps {keeps}, {cdn:?}")).await;
                    }
                }
            }
        }
    }
}

/// The tag follows what the answer says as it leaves, whoever wrote it.
#[tokio::test]
async fn a_tag_follows_whether_a_shared_cache_may_hold_the_answer() {
    async fn by_hand(headers: http::HeaderMap) -> Response {
        let member = headers.contains_key("authorization");
        let says = if member { "private, max-age=5" } else { "public, max-age=60" };
        ([(header::CACHE_CONTROL, says)], "the same for both").into_response()
    }
    let routes = || {
        Table::new()
            .route("/by-hand", get(by_hand))
            .route("/default", get(|| async { "the default" }))
            .route("/no-cache", get(|| async { ([(header::CACHE_CONTROL, "no-cache")], "asked for again").into_response() }))
            .route(
                "/fields",
                get(|| async { ([(header::CACHE_CONTROL, "max-age=60, no-cache=\"x-a, x-b\"")], "but for two").into_response() }),
            )
            .route(
                "/status",
                get(|| async { ([(header::CACHE_CONTROL, "max-age=60, must-understand")], "its status").into_response() }),
            )
            .route(
                "/quoted",
                get(|| async { ([(header::CACHE_CONTROL, "private=\"x-a\", max-age=60")], "in part").into_response() }),
            )
    };
    let router = app(routes()).router();
    let (own_answer, everyone) =
        (ask(&router, "GET", "/by-hand", &[BY_HEADER]).await, ask(&router, "GET", "/by-hand", &[]).await);
    assert_eq!(
        (own_answer.said("cache-control"), everyone.said("cache-control")),
        (Some("private, max-age=5"), Some("public, max-age=60"))
    );
    assert_ne!(own_answer.tag(), everyone.tag());

    let renewing = app(routes()).middleware(Renews::default()).router();
    for uri in ["/no-cache", "/fields", "/status", "/quoted"] {
        held_apart(&renewing, uri, BY_COOKIE, "by hand").await;
    }
    // An answer that is private for everyone is one browser's under any tag: a new session does
    // not cost a visitor the `304`.
    let (first, signed_in) =
        (ask(&renewing, "GET", "/default", &[]).await, ask(&renewing, "GET", "/default", &[BY_COOKIE]).await);
    assert_eq!(first.tag(), signed_in.tag());
    let again = ask(&renewing, "GET", "/default", &[BY_COOKIE, ("if-none-match", signed_in.tag())]).await;
    assert!(again.status == StatusCode::NOT_MODIFIED && again.renews());

    // The default beside a header a CDN reads first is one the CDN holds.
    let cdn = app(routes()).middleware(Renews { cdn: Some("max-age=600") }).router();
    held_apart(&cdn, "/default", BY_COOKIE, "a CDN's own header").await;
    // Without a default, an answer that says nothing is one a cache may hold by its own rules.
    let policy = Policy::new().any_host().without_default_cache_control();
    let unsaid = App::new(Routes::from(routes())).policy(policy).middleware(Renews::default()).router();
    held_apart(&unsaid, "/default", BY_COOKIE, "no default").await;

    // A `private` added after a `public` leaves the answer to one visitor, however it is written.
    let routes = || {
        Table::new()
            .route("/by-hand", get(by_hand))
            .route("/bare", get(|| async { ([(header::CACHE_CONTROL, "public")], "no lifetime").into_response() }))
            .route("/typed", get(|| async { Public::new(MINUTE, "a page") }))
    };
    for adds in [
        "private",
        " private",
        " Private, no-cache",
        " no-cache",
        " private=\"x-a\"",
        " x=\"private\", private",
        " must-understand, private",
    ] {
        for apart in [false, true] {
            let narrowed = app(routes()).middleware((Renews::default(), Narrows { adds, apart })).router();
            for uri in ["/by-hand", "/bare", "/typed"] {
                held_apart(&narrowed, uri, BY_COOKIE, &format!("adds {adds:?}, apart {apart}")).await;
            }
        }
    }
    // With a `no-store` it has no tag, and is sent whole to one that names everyone's.
    for adds in [" no-store", " NO-STORE, private", " no-store, must-understand", " no-store=1"] {
        for apart in [false, true] {
            let narrowed = app(routes()).middleware((Renews::default(), Narrows { adds, apart })).router();
            for uri in ["/by-hand", "/bare", "/typed"] {
                let everyone = ask(&narrowed, "GET", uri, &[]).await;
                let own_answer = ask(&narrowed, "GET", uri, &[BY_COOKIE, ("if-none-match", everyone.tag())]).await;
                let case = format!("{uri} adds {adds:?}, apart {apart}: {:?}", own_answer.said("cache-control"));
                assert_eq!((own_answer.status, own_answer.said("etag")), (StatusCode::OK, None), "{case}");
                let says = crate::cache::says(own_answer.said("cache-control").unwrap().as_bytes());
                assert!(own_answer.renews() && says.private && says.no_store, "{case}");
            }
        }
    }
}

/// Each caching header a CDN reads first makes the default one a shared cache may hold, and no
/// other header does.
#[tokio::test]
async fn a_cdn_s_own_caching_header_counts_and_no_other_header() {
    async fn tag_beside(name: &'static str) -> String {
        let answer = move || async move { ([(name, "max-age=600")], "the same bytes").into_response() };
        let router = app(Table::new().route("/page", get(answer))).router();
        ask(&router, "GET", "/page", &[]).await.tag().to_owned()
    }
    let private = tag_beside("x-none").await;
    // Of the lengths a CDN's have, and longer than all of them.
    for name in ["x-other-name", "x-another-names", "x-one-more-header", "x-a-longer-name-than-any-of-the-cdn-ones"] {
        assert_eq!(tag_beside(name).await, private, "{name}");
    }
    let shared = tag_beside("cdn-cache-control").await;
    assert_ne!(shared, private);
    for name in crate::cache::CDN_CACHING {
        assert_eq!(tag_beside(name).await, shared, "{name}");
    }
}
/// A cookie for a language or a theme makes the answer that sets it the visitor's, and the request
/// that sends it back gets an answer of its own.
#[tokio::test]
async fn a_theme_cookie_keeps_the_answer_apart_from_everyone_s() {
    struct SetsTheme;
    impl crate::Middleware for SetsTheme {
        async fn call(&self, req: Request, next: impl crate::Next) -> Response {
            let chosen = req.uri().query() == Some("theme=dark");
            let mut res = next.run(req).await;
            if chosen {
                res.headers_mut().append(header::SET_COOKIE, HeaderValue::from_static("theme=dark; Path=/"));
            }
            res
        }
    }
    let routes = Table::new().route("/page", get(|| async { Public::new(MINUTE, "a page") }));
    let router = app(routes).middleware(SetsTheme).router();
    let everyone = ask(&router, "GET", "/page", &[]).await;
    let chooses = ask(&router, "GET", "/page?theme=dark", &[("if-none-match", everyone.tag())]).await;
    assert_eq!((chooses.status, chooses.said("set-cookie")), (StatusCode::OK, Some("theme=dark; Path=/")));
    let chose = ask(&router, "GET", "/page", &[("cookie", "theme=dark"), ("if-none-match", everyone.tag())]).await;
    assert_eq!((chose.status, chose.said("cache-control")), (StatusCode::OK, Some("private, no-cache")));
    assert_eq!(chose.tag(), chooses.tag());
}

/// The page a notice is for, which takes the notice's cookie away, and the page as it is after.
#[tokio::test]
async fn the_page_that_removes_a_notice_is_kept_apart_from_everyone_s() {
    let routes = Table::new()
        .route("/news", get(|req: Req| async move { Public::new(MINUTE, req.test_page_for("News", html! { <p>"news"</p> })) }));
    let router = app(routes).router();
    let everyone = ask(&router, "GET", "/news", &[]).await;
    let notice = format!("__Host-corten-notice=p={}&m=Saved", crate::page::path_key("/news"));
    for cookie in [&*notice, &notice["__Host-".len()..]] {
        let told = ask(&router, "GET", "/news", &[("cookie", cookie), ("if-none-match", everyone.tag())]).await;
        assert_eq!((told.status, told.said("cache-control")), (StatusCode::OK, Some("private, no-cache")), "{cookie}");
        assert!(told.said("set-cookie").is_some(), "{cookie}: the notice is taken away");
        assert_ne!(told.tag(), everyone.tag(), "{cookie}");
        let asked = ask(&router, "GET", "/news", &[("if-none-match", told.tag())]).await;
        assert_eq!((asked.status, asked.said("set-cookie")), (StatusCode::OK, None), "{cookie}");
    }
}

/// A page kept past its lifetime and made again has the tag it had, for everyone and for a member.
#[tokio::test(start_paused = true)]
async fn a_page_made_again_past_its_lifetime_keeps_both_tags() {
    let routes = Table::new().route(
        "/page",
        get(|| async { Public::new(MINUTE, "a page".repeat(300)).stale_while_revalidate(Duration::from_secs(600)) }),
    );
    let router = app(routes).middleware(Renews::default()).router();
    let (everyone, own_answer) = (ask(&router, "GET", "/page", &[]).await, ask(&router, "GET", "/page", &[BY_COOKIE]).await);
    tokio::time::advance(Duration::from_secs(90)).await;
    for _ in 0..3 {
        let stale = ask(&router, "GET", "/page", &[("if-none-match", everyone.tag())]).await;
        assert_eq!((stale.status, stale.tag()), (StatusCode::NOT_MODIFIED, everyone.tag()));
        tokio::task::yield_now().await;
    }
    held_apart(&router, "/page", BY_COOKIE, "made again").await;
    let again = ask(&router, "GET", "/page", &[BY_COOKIE, ("if-none-match", own_answer.tag())]).await;
    assert!(again.status == StatusCode::NOT_MODIFIED && again.renews());
}

/// The app's own tag, which Corten does not change: the answers a cache joins to one it holds go
/// without the cookie where everyone's may be held, and with it where the answer is private for all.
#[tokio::test]
async fn an_answer_with_the_app_s_own_tag_sets_no_cookie_where_a_cache_joins_it() {
    async fn own(says: &'static str, headers: http::HeaderMap) -> Response {
        let lines = [(header::CACHE_CONTROL, says), (header::ETAG, "\"v7\"")];
        if headers.get(header::IF_NONE_MATCH).is_some_and(|tag| tag == "\"v7\"") {
            return (StatusCode::NOT_MODIFIED, lines).into_response();
        }
        if headers.contains_key(header::RANGE) {
            return (StatusCode::PARTIAL_CONTENT, lines, [(header::CONTENT_RANGE, "bytes 0-1/9")], "se").into_response();
        }
        (lines, "seven, v7").into_response()
    }
    let routes = || {
        Table::new()
            .route("/public", get(|headers: http::HeaderMap| own("public, max-age=60", headers)))
            .route("/private", get(|headers: http::HeaderMap| own("private, no-cache", headers)))
            .route("/never", get(|headers: http::HeaderMap| own("no-store", headers)))
            .route("/narrowed", get(|headers: http::HeaderMap| own("public, max-age=60, private", headers)))
            .route("/public-never", get(|headers: http::HeaderMap| own("public, no-store", headers)))
    };
    for default in [true, false] {
        let policy = Policy::new().any_host();
        let policy = if default { policy } else { policy.without_default_cache_control() };
        let router = App::new(Routes::from(routes())).policy(policy).middleware(Renews::default()).router();
        let (named, ranged) = (("if-none-match", "\"v7\""), ("range", "bytes=0-1"));
        for (uri, keeps) in
            [("/public", false), ("/private", true), ("/never", true), ("/narrowed", true), ("/public-never", true)]
        {
            let whole = ask(&router, "GET", uri, &[BY_COOKIE]).await;
            assert!(whole.status == StatusCode::OK && whole.renews() && whole.tag() == "\"v7\"", "{uri}");
            for (method, line, status) in [
                ("GET", named, StatusCode::NOT_MODIFIED),
                ("HEAD", named, StatusCode::NOT_MODIFIED),
                ("GET", ranged, StatusCode::PARTIAL_CONTENT),
                ("HEAD", ("x-none", "1"), StatusCode::OK),
            ] {
                let got = ask(&router, method, uri, &[BY_COOKIE, line]).await;
                assert_eq!((got.status, got.renews()), (status, keeps), "{method} {uri} {line:?}, default {default}");
                // Without the cookie it says what everyone's does, but for a part, which has bytes.
                let as_everyones = !keeps && status != StatusCode::PARTIAL_CONTENT;
                let says = got.said("cache-control").unwrap();
                assert_eq!(says == "public, max-age=60", as_everyones, "{method} {uri} {line:?}: {says}");
                assert!(as_everyones || crate::cache::says(says.as_bytes()).private, "{method} {uri} {line:?}: {says}");
            }
        }
    }
}

/// A static file is everyone's and has one tag: its whole answer may set a cookie, and an answer to
/// a condition, for a range or to a `HEAD` sets none and says what everyone's says of caching.
#[tokio::test]
async fn a_static_file_sets_no_cookie_on_an_answer_a_cache_joins() {
    for dev in [false, true] {
        let routes = Table::new().route("/", get(|req: Req| async move { req.asset(RefusedStatic::STYLE_CSS).to_string() }));
        let app = app(routes).dev(dev).assets(RefusedStatic).middleware(Renews::default());
        let router = app.router();
        let res = router.clone().oneshot(Request::get("/").body(Body::empty()).unwrap()).await.unwrap();
        let current = String::from_utf8(res.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
        for uri in [&*current, "/assets/000000000000/style.css"] {
            for coding in [("accept-encoding", "gzip"), ("x-none", "1")] {
                let whole = ask(&router, "GET", uri, &[BY_COOKIE, coding]).await;
                assert!(whole.status == StatusCode::OK && whole.renews(), "{uri} {coding:?}");
                assert_eq!(whole.said("cache-control"), Some("private, no-cache"), "{uri} {coding:?}");
                let says = ask(&router, "GET", uri, &[coding]).await;
                let says = says.said("cache-control");
                assert!(says.is_some_and(|says| !says.contains("private")), "{uri} {coding:?}: {says:?}");
                let tag = whole.tag().to_owned();
                for (method, lines, status) in [
                    ("GET", vec![("if-none-match", &*tag)], StatusCode::NOT_MODIFIED),
                    ("GET", vec![("if-none-match", "*")], StatusCode::NOT_MODIFIED),
                    ("HEAD", vec![("if-none-match", &*tag)], StatusCode::NOT_MODIFIED),
                    ("HEAD", vec![], StatusCode::OK),
                ] {
                    let lines: Vec<_> = lines.into_iter().chain([BY_COOKIE, coding]).collect();
                    let got = ask(&router, method, uri, &lines).await;
                    assert_eq!((got.status, got.said("set-cookie")), (status, None), "{method} {uri} {lines:?}, dev {dev}");
                    assert_eq!(got.said("cache-control"), says, "{method} {uri} {lines:?}, dev {dev}");
                }
                let part = ask(&router, "GET", uri, &[BY_COOKIE, ("accept-encoding", "identity"), ("range", "bytes=0-1")]).await;
                assert_eq!(part.said("set-cookie").is_none(), part.status == StatusCode::PARTIAL_CONTENT, "{uri}");
            }
        }
    }
}

#[crate::routes]
mod tagged_url {
    #[route("/unsaid", get = tagged_unsaid, unstaged)]
    pub struct Unsaid;

    #[route("/public", get = tagged_public, unstaged)]
    pub struct ForAll;

    #[route("/private", get = tagged_private, unstaged)]
    pub struct ForOne;
}

/// An answer that sets a cookie, with a tag of its own: a `304` where the URL names the tag, which
/// is all an unstaged handler reads of a request.
fn tagged_answer(says: Option<&'static str>, uri: &http::Uri) -> crate::Relay {
    let mut headers = http::HeaderMap::new();
    headers.insert(header::ETAG, HeaderValue::from_static("\"v7\""));
    headers.insert(header::SET_COOKIE, HeaderValue::from_static(SESSION));
    if let Some(says) = says {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(says));
    }
    match uri.query() {
        Some("has=v7") => crate::Relay::new(StatusCode::NOT_MODIFIED, headers, Body::empty()),
        _ => crate::Relay::new(StatusCode::OK, headers, Body::from("seven")),
    }
}

async fn tagged_unsaid(uri: http::Uri) -> crate::Relay {
    tagged_answer(None, &uri)
}

async fn tagged_public(uri: http::Uri) -> crate::Relay {
    tagged_answer(Some("public, max-age=60"), &uri)
}

async fn tagged_private(uri: http::Uri) -> crate::Relay {
    tagged_answer(Some("private, max-age=60"), &uri)
}

/// The answers of `uri` a cache joins to one it holds have the session cookie where `keeps`, and
/// the whole one always has.
async fn joined_answers(router: &Router, uri: &str, keeps: bool, case: &str) {
    assert!(ask(router, "GET", uri, &[]).await.renews(), "{uri}, {case}");
    let named = format!("{uri}?has=v7");
    for (method, uri, status) in
        [("GET", &*named, StatusCode::NOT_MODIFIED), ("HEAD", &*named, StatusCode::NOT_MODIFIED), ("HEAD", uri, StatusCode::OK)]
    {
        let got = ask(router, method, uri, &[]).await;
        assert_eq!((got.status, got.renews()), (status, keeps), "{method} {uri}, {case}");
        let says = got.said("cache-control");
        assert_eq!(says.is_some_and(|says| says.starts_with("private")), keeps, "{method} {uri}, {case}: {says:?}");
    }
}

/// An API's answers and an unstaged route's get no tag of Corten's: the same rule holds for the
/// tag they bring, and for a `HEAD`.
#[tokio::test]
async fn an_unstaged_or_api_answer_sets_no_cookie_where_a_cache_joins_it() {
    for hsts in [false, true] {
        let policy = Policy::new().any_host();
        let router = App::new(tagged_url::router()).policy(if hsts { policy.hsts() } else { policy }).router();
        for (uri, keeps) in [("/unsaid", false), ("/public", false), ("/private", true)] {
            joined_answers(&router, uri, keeps, &format!("unstaged, hsts {hsts}")).await;
        }
    }
    let api = |says: Option<&'static str>| {
        let answer = move |uri: http::Uri| async move { tagged_answer(says, &uri) };
        App::new(Routes::new())
            .policy(Policy::new().any_host())
            .api::<ApiRoot>(|api| api.route::<ApiSlow>(crate::route::get(answer)))
            .router()
    };
    // With stages, an answer that says nothing is private.
    for (says, keeps) in [(None, true), (Some("public, max-age=60"), false), (Some("private, max-age=60"), true)] {
        joined_answers(&api(says), "/api/slow", keeps, &format!("an API's, {says:?}")).await;
    }
}
/// One Corten app's answers sent on by a middleware of another keep to the rule in both.
#[tokio::test]
async fn an_answer_relayed_inline_keeps_to_the_rule() {
    struct Relays(Router);
    impl crate::Middleware for Relays {
        async fn call(&self, req: Request, _: impl crate::Next) -> Response {
            self.0.clone().oneshot(req).await.unwrap()
        }
    }
    let routes = || Table::new().route("/page", get(|| async { Public::new(MINUTE, "a page") }));
    // The session is renewed in the inner app: its tag there is the member's, so its 304 keeps the cookie.
    let inner = app(routes()).middleware(Renews::default()).router();
    let router = app(routes()).middleware(Relays(inner)).router();
    held_apart(&router, "/page", BY_COOKIE, "renewed within").await;
    // Renewed in the outer app, whose answer brings the inner one's tag for everyone.
    let router = app(routes()).middleware((Renews::default(), Relays(app(routes()).router()))).router();
    let everyone = ask(&router, "GET", "/page", &[]).await;
    let own_answer = ask(&router, "GET", "/page", &[BY_HEADER, ("if-none-match", everyone.tag())]).await;
    assert_eq!((own_answer.status, own_answer.said("cache-control")), (StatusCode::OK, Some("private, no-cache")));
    assert!(own_answer.renews() && own_answer.tag() != everyone.tag());
}
