//! In-process request work for callgrind, per CONTRIBUTING.md, Pull requests item 2.
//! Build with `cargo test --release -p corten-run --test router_cost --no-run`, then run that
//! binary under `valgrind --tool=callgrind --callgrind-out-file=<file>` with
//! `--ignored --exact request_cost`, `ROUTER_REQUESTS=1200` and again `ROUTER_REQUESTS=200`.
//! Subtract totals and divide by 1,000. `ROUTER_TARGET=missing` counts a 404; otherwise it
//! counts the matched parameter route. No sockets, fixture or global allocator is needed.
//! `ROUTER_TARGET=unstaged` counts a text answer from a route outside the app's stages.
//! (`ROUTER_PUBLIC` and `ROUTER_ASKED` change nothing it counts: that route keeps no answer).
//! `ROUTER_TARGET=api` counts a text answer from a route under an API.
//!
//! What a write pays for the answers the app keeps: `ROUTER_TARGET=write` counts a `POST` to
//! the same path (a route with no parameter, so the three apps share its handlers), in an app
//! with no `Public` route, or with `ROUTER_PUBLIC=words` one whose
//! `Public` text is too small to keep, or with `ROUTER_PUBLIC=page` a `Public` page.
//! `ROUTER_ASKED=1` asks for that route three times first, so a page is kept by then.
//! `ROUTER_TARGET=kept` with `ROUTER_PUBLIC=page` counts the kept page given again.
//! `ROUTER_KEPT=0` turns the store off (`App::kept_answers(0)`), for what a write pays the store
//! in the same app; with it nothing is kept, so `ROUTER_ASKED=1` and `ROUTER_TARGET=kept` with a
//! page, which assert that one is, do not go with it.
//! `ROUTER_TARGET=unkept` with `ROUTER_PUBLIC=page` and `ROUTER_KEPT=2048` counts that page when
//! the app does not keep it: larger than its share of the bound, the last check before a page is
//! kept, so its handler runs and every check before is made for each request.
//! `ROUTER_TARGET=inserted` with `ROUTER_PUBLIC=page` counts that page kept: each request names a
//! URL of its own (`/home?n=<i>`), so each is a miss whose answer is put in the store, which has
//! room for them all.

use std::time::Duration;

use corten::{prelude::*, App, Params, Public};
use http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

#[corten::routes]
mod url {
    #[route("/items/{id}/edit", get = crate::item)]
    pub struct Item {
        pub id: u32,
    }
}

async fn item(at: Params<url::Item>) -> String {
    format!("item {}", at.id)
}

/// The route with a write, and no `Public` route.
#[corten::routes]
mod plain {
    #[route("/items/7/edit", get = crate::read, post = crate::save)]
    pub struct Item;
}

/// The route outside the app's stages.
#[corten::routes]
mod bare {
    #[route("/items/7/edit", get = crate::read, unstaged)]
    pub struct Item;
}

/// The route under an API.
#[corten::routes(api = Api)]
mod api {
    #[route("/api")]
    pub struct Api;

    #[route("/api/items/7/edit", get = crate::read)]
    pub struct Item;
}

/// With a `Public` text route whose answer is too small for the app to keep.
#[corten::routes]
mod words {
    #[route("/items/7/edit", get = crate::read, post = crate::save)]
    pub struct Item;

    #[route("/words", get = crate::few)]
    pub struct Words;
}

/// With a `Public` page.
#[corten::routes]
mod paged {
    #[route("/items/7/edit", get = crate::read, post = crate::save)]
    pub struct Item;

    #[route("/home", get = crate::home)]
    pub struct Home;
}

async fn read() -> &'static str {
    "item"
}

async fn save() -> &'static str {
    "saved"
}

async fn few() -> Public<&'static str> {
    Public::new(Duration::from_secs(60), "words")
}

#[cfg(feature = "json")]
#[corten::routes]
mod data {
    #[route("/items", get = crate::items)]
    pub struct Items;
}

#[cfg(feature = "json")]
async fn items() -> Public<Json<String>> {
    Public::new(Duration::from_secs(60), Json("record".repeat(256)))
}

/// An identity data-client request on a kept body route outside an API mount.
#[cfg(feature = "json")]
#[test]
#[ignore]
fn kept_data_cost() {
    let requests: usize = std::env::var("ROUTER_REQUESTS").unwrap().parse().unwrap();
    let router = App::new(data::router()).router();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let ask = || {
            let req =
                Request::get("/items").header(header::ACCEPT, "application/json").body(corten::http::Body::empty()).unwrap();
            router.clone().oneshot(req)
        };
        for hit in [false, true] {
            let answer = ask().await.unwrap();
            assert_eq!(answer.status(), StatusCode::OK);
            assert_eq!(answer.headers().contains_key(header::AGE), hit);
            assert!(!answer.headers().contains_key(header::ETAG));
            assert!(answer.into_body().collect().await.unwrap().to_bytes().len() >= 1024);
        }
        for _ in 0..requests {
            let answer = ask().await.unwrap();
            assert_eq!(answer.status(), StatusCode::OK);
            std::hint::black_box(answer.into_body().collect().await.unwrap());
        }
    });
}

async fn home(req: Req) -> Public<HtmlResult> {
    let page = html! {
        <html lang="en">
            <head>
                <title>"Home"</title>
                <Corten />
            </head>
            <body>
                <main><p>"Request cost fixture"</p></main>
            </body>
        </html>
    };
    Public::new(Duration::from_secs(60), req.page(page))
}

/// A stable GET/HEAD pair after a GET primes the page store. Count at 200 and 1,200 as above.
/// `ROUTER_METHOD=HEAD` selects HEAD; `ROUTER_EXPECT_KEPT=0` checks the pre-fix HEAD baseline.
/// Set `ROUTER_ENCODING=gzip` for the negotiated path (build with `--features compress`).
#[test]
#[ignore]
fn kept_method_cost() {
    let requests: usize = std::env::var("ROUTER_REQUESTS").unwrap().parse().unwrap();
    let method = std::env::var("ROUTER_METHOD").ok().map(|method| method.parse().unwrap()).unwrap_or(Method::GET);
    let offer = std::env::var("ROUTER_ENCODING").unwrap_or_else(|_| "identity".into());
    let expect_kept = std::env::var("ROUTER_EXPECT_KEPT").as_deref() != Ok("0");
    let router = App::new(paged::router()).router();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let ask = |method: Method| {
            let req = Request::builder()
                .method(method)
                .uri("/home")
                .header(header::ACCEPT_ENCODING, &offer)
                .body(corten::http::Body::empty())
                .unwrap();
            router.clone().oneshot(req)
        };
        ask(Method::GET).await.unwrap().into_body().collect().await.unwrap();
        let answer = ask(method.clone()).await.unwrap();
        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(answer.headers().contains_key(header::AGE), expect_kept);
        assert_eq!(answer.into_body().collect().await.unwrap().to_bytes().is_empty(), method == Method::HEAD);
        for _ in 0..requests {
            let answer = ask(method.clone()).await.unwrap();
            assert_eq!(answer.status(), StatusCode::OK);
            std::hint::black_box(answer.into_body().collect().await.unwrap());
        }
    });
}

/// A static directory with script modules and a stylesheet, for [`asset_url_cost`]: `app.js`,
/// a module written again and again, and [`DISTINCT`], each written once.
struct Modules;

impl corten::assets::Embed for Modules {
    const DIR: &'static str = "";
    const OWNER: &'static str = "router_cost::Modules";
    const FILES: &'static [(&'static str, &'static [u8])] = &[
        ("app.js", b"import { subscribe } from \"corten\";\nexport const s = subscribe;\n"),
        ("style.css", b"p { margin: 0 }\n"),
        ("m00.js", b"export const n = 0;\n"),
        ("m01.js", b"export const n = 1;\n"),
        ("m02.js", b"export const n = 2;\n"),
        ("m03.js", b"export const n = 3;\n"),
        ("m04.js", b"export const n = 4;\n"),
        ("m05.js", b"export const n = 5;\n"),
        ("m06.js", b"export const n = 6;\n"),
        ("m07.js", b"export const n = 7;\n"),
        ("m08.js", b"export const n = 8;\n"),
        ("m09.js", b"export const n = 9;\n"),
        ("m10.js", b"export const n = 10;\n"),
        ("m11.js", b"export const n = 11;\n"),
        ("m12.js", b"export const n = 12;\n"),
        ("m13.js", b"export const n = 13;\n"),
        ("m14.js", b"export const n = 14;\n"),
        ("m15.js", b"export const n = 15;\n"),
    ];
}

const fn file(path: &'static str) -> corten::assets::Asset {
    corten::assets::Asset::__embedded(&<Modules as corten::assets::Embed>::OWNER, path)
}

const APP_JS: corten::assets::Asset = file("app.js");
const STYLE_CSS: corten::assets::Asset = file("style.css");
/// Sixteen script modules, each a page's first URL of it.
const DISTINCT: [corten::assets::Asset; 16] = [
    file("m00.js"),
    file("m01.js"),
    file("m02.js"),
    file("m03.js"),
    file("m04.js"),
    file("m05.js"),
    file("m06.js"),
    file("m07.js"),
    file("m08.js"),
    file("m09.js"),
    file("m10.js"),
    file("m11.js"),
    file("m12.js"),
    file("m13.js"),
    file("m14.js"),
    file("m15.js"),
];

/// `count` file URLs, as a page that lists many files writes them: one file's again and again, or
/// with `distinct` the first `count` of [`DISTINCT`], each once. Both URLs are made for every
/// page, so the two ways cost the same but for the URLs they write.
struct Urls<'a> {
    same: corten::assets::AssetUrl<'a>,
    distinct: [corten::assets::AssetUrl<'a>; 16],
    count: usize,
    spread: bool,
}

impl Render for Urls<'_> {
    fn render(&self, out: &mut String) {
        for i in 0..self.count {
            let url = if self.spread { &self.distinct[i] } else { &self.same };
            url.render(out);
            out.push(' ');
        }
    }
}

#[corten::routes]
mod listed {
    #[route("/files", get = crate::files)]
    pub struct Files;
}

/// `ROUTER_FILE`: `app.js` (the default), `style.css`, `distinct`, `markup-css` or `markup-js`.
fn written() -> (String, usize) {
    let file = std::env::var("ROUTER_FILE").unwrap_or_else(|_| "app.js".into());
    let count: usize = std::env::var("ROUTER_URLS").ok().map(|n| n.parse().unwrap()).unwrap_or(100);
    assert!(file != "distinct" || count <= DISTINCT.len(), "ROUTER_URLS is at most 16 with ROUTER_FILE=distinct");
    (file, count)
}

async fn files(req: Req) -> HtmlResult {
    let (file, count) = written();
    if let Some(kind) = file.strip_prefix("markup-") {
        let f = if kind == "css" { STYLE_CSS } else { APP_JS };
        let r = &req;
        let page = html! {
            <html lang="en">
                <head>
                    <title>"Files"</title>
                    <Corten />
                </head>
                <body>
                    <main>
                        <p>
                            {r.asset(f)}" "{r.asset(f)}" "{r.asset(f)}" "{r.asset(f)}" "{r.asset(f)}" "{r.asset(f)}" "
                            {r.asset(f)}" "{r.asset(f)}" "{r.asset(f)}" "{r.asset(f)}" "{r.asset(f)}" "{r.asset(f)}" "
                            {r.asset(f)}" "{r.asset(f)}" "{r.asset(f)}" "{r.asset(f)}" "
                        </p>
                    </main>
                </body>
            </html>
        };
        return req.page(page);
    }
    let same = req.asset(if file == "style.css" { STYLE_CSS } else { APP_JS });
    let urls = Urls { same, distinct: DISTINCT.map(|file| req.asset(file)), count, spread: file == "distinct" };
    let page = html! {
        <html lang="en">
            <head>
                <title>"Files"</title>
                <Corten />
            </head>
            <body>
                <main><p>{urls}</p></main>
            </body>
        </html>
    };
    req.page(page)
}

/// A page that says `<Corten />` and writes `ROUTER_URLS` file URLs of the app's own (100 unless
/// set; 0 for the same page without them), for what each URL costs a page that does not say
/// `<Corten handlers />`. `ROUTER_FILE` picks them: `app.js`, a script module's URL again and again
/// (the default); `style.css`, a stylesheet's; `distinct`, as many different modules' (at most 16),
/// each the first of its path the page writes. Those are written by a loop of the app's own; with
/// `markup-css` and `markup-js` the page's markup writes 16 of the stylesheet's or the module's,
/// each made where it is written (`ROUTER_URLS` is not read). Count at 200 and 1,200 as above.
#[test]
#[ignore]
fn asset_url_cost() {
    let requests: usize = std::env::var("ROUTER_REQUESTS").ok().map(|n| n.parse().unwrap()).unwrap_or(200);
    let router = App::new(listed::router()).assets(Modules).router();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let ask = || router.clone().oneshot(Request::get("/files").body(corten::http::Body::empty()).unwrap());
        let answer = ask().await.unwrap();
        assert_eq!(answer.status(), StatusCode::OK);
        let body = answer.into_body().collect().await.unwrap().to_bytes();
        let (file, count) = written();
        let ending = if file.ends_with("css") { ".css " } else { ".js " };
        let count = if file.starts_with("markup-") { 16 } else { count };
        assert_eq!(String::from_utf8_lossy(&body).matches(ending).count(), count);
        for _ in 0..requests {
            let answer = ask().await.unwrap();
            assert_eq!(answer.status(), StatusCode::OK);
            std::hint::black_box(answer.into_body().collect().await.unwrap());
        }
    });
}

/// An OPTIONS request to a matched, staged GET-only route, including the default HTML error page.
#[test]
#[ignore]
fn rendered_method_refusal_cost() {
    let requests: usize = std::env::var("ROUTER_REQUESTS").ok().map(|n| n.parse().unwrap()).unwrap_or(200);
    let router = App::new(url::router()).router();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let ask = || {
            let req = Request::builder().method(Method::OPTIONS).uri("/items/7/edit").body(corten::http::Body::empty()).unwrap();
            router.clone().oneshot(req)
        };
        // Verify the response bytes once. This fixed cost cancels in the two-size count.
        let response = ask().await.unwrap();
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        let mut allow = response.headers().get_all(header::ALLOW).iter();
        assert_eq!(allow.next().unwrap(), "GET,HEAD");
        assert!(allow.next().is_none());
        assert_eq!(response.headers()[header::CONTENT_TYPE], "text/html; charset=utf-8");
        let body = response.into_body().collect().await.unwrap().to_bytes();
        assert!(body.starts_with(b"<!DOCTYPE html>"));

        for _ in 0..requests {
            let response = ask().await.unwrap();
            assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
            response.into_body().collect().await.unwrap();
        }
    });
}

#[test]
#[ignore]
fn request_cost() {
    let requests: usize = std::env::var("ROUTER_REQUESTS").ok().map(|n| n.parse().unwrap()).unwrap_or(200);
    let target = std::env::var("ROUTER_TARGET").unwrap_or_default();
    let public = std::env::var("ROUTER_PUBLIC").unwrap_or_default();
    let asked = std::env::var("ROUTER_ASKED").is_ok_and(|asked| asked == "1");
    let (missing, write, kept, unstaged) = (target == "missing", target == "write", target == "kept", target == "unstaged");
    let (unkept, inserted) = (target == "unkept", target == "inserted");
    let mounted = target == "api";
    let path = match (missing, mounted) {
        (true, _) => "/items/7/unknown",
        (false, true) => "/api/items/7/edit",
        (false, false) => "/items/7/edit",
    };
    let status = if missing { 404 } else { 200 };
    let (routes, shared) = match (write || kept || unkept || inserted, public.as_str()) {
        (false, _) if unstaged => (bare::router(), None),
        (false, _) => (url::router(), None),
        (true, "") => (plain::router(), None),
        (true, "words") => (words::router(), Some("/words")),
        (true, "page") => (paged::router(), Some("/home")),
        (true, _) => panic!("unknown ROUTER_PUBLIC: {public}"),
    };
    let app = if mounted { App::new(routes).api(api::api) } else { App::new(routes) };
    let bound: Option<usize> = std::env::var("ROUTER_KEPT").ok().map(|bound| bound.parse().unwrap());
    let router = match bound {
        Some(bound) => app.kept_answers(bound).router(),
        None => app.router(),
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(async {
        let ask = |path: &str| {
            let req = http::Request::get(path).body(corten::http::Body::empty()).unwrap();
            let router = router.clone();
            async move {
                let response = router.oneshot(req).await.unwrap();
                assert_eq!(response.status().as_u16(), 200);
                let aged = response.headers().contains_key("age");
                response.into_body().collect().await.unwrap();
                aged
            }
        };
        if let Some(shared) = shared.filter(|_| asked || kept) {
            let aged = [ask(shared).await, ask(shared).await, ask(shared).await];
            // A page is kept from its first answer, and text this small never is.
            assert_eq!(aged, [false, public == "page", public == "page"]);
        }
        if unkept {
            let shared = shared.expect("ROUTER_TARGET=unkept needs ROUTER_PUBLIC=page");
            for _ in 0..requests {
                assert!(!ask(shared).await, "the page the app does not keep");
            }
            return;
        }
        if inserted {
            let shared = shared.expect("ROUTER_TARGET=inserted needs ROUTER_PUBLIC=page");
            // Made before the requests, so each request's own work is all that is counted.
            let paths: Vec<String> = (0..requests).map(|n| format!("{shared}?n={n}")).collect();
            for path in &paths {
                assert!(!ask(path).await, "a URL not asked for before");
            }
            assert!(ask(&paths[0]).await, "each answer was kept");
            return;
        }
        if kept {
            let shared = shared.expect("ROUTER_TARGET=kept needs ROUTER_PUBLIC=page");
            for _ in 0..requests {
                assert!(ask(shared).await, "the kept page");
            }
            return;
        }
        for _ in 0..requests {
            let req =
                if write { http::Request::post(path).header("sec-fetch-site", "same-origin") } else { http::Request::get(path) };
            let response = router.clone().oneshot(req.body(corten::http::Body::empty()).unwrap()).await.unwrap();
            assert_eq!(response.status().as_u16(), status);
            let body = response.into_body().collect().await.unwrap().to_bytes();
            if write {
                assert_eq!(body.as_ref(), b"saved");
            } else if unstaged || mounted {
                assert_eq!(body.as_ref(), b"item");
            } else if !missing {
                assert_eq!(body.as_ref(), b"item 7");
            }
        }
    });
}
