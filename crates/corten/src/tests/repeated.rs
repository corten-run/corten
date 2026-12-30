//! Answers sent again with the bytes they were compressed to ([`App::repeated_answers`]).

use super::*;
use crate::compress::repeated::held;
use crate::security::Policy;
use crate::NoStore;

#[crate::routes(api = Prices, standalone)]
mod prices {
    #[route("/v1")]
    pub struct Prices;

    #[route("/v1/list", get = price_list)]
    pub struct List;
}

async fn price_list(headers: http::HeaderMap) -> String {
    format!("{:?} {}", headers.get("cookie"), "a price ".repeat(200))
}

/// A page that says who asked, and pages that do not.
fn routes() -> Table {
    let page = |who: String| crate::Media::new("text/html", format!("<p>{who}</p>{}", "a row of the page ".repeat(200)));
    Table::new()
        .route("/same", get(move || async move { page("everyone".into()) }))
        .route("/no-store", get(move || async move { NoStore(page("everyone".into())) }))
        .route("/own-tag", get(move || async move { ([("etag", "W/\"0123456789abcdef\"")], page("everyone".into())) }))
        .route(
            "/own-tag-no-store",
            get(move || async move {
                ([("etag", "W/\"0123456789abcdef\""), ("cache-control", "no-store")], page("everyone".into()))
            }),
        )
        .route("/cdn", get(move || async move { ([("cdn-cache-control", "no-store")], page("everyone".into())) }))
        .route("/mine", get(move |headers: http::HeaderMap| async move { page(format!("{:?}", headers.get("cookie"))) }))
}

fn app() -> App {
    App::new(Routes::from(routes())).policy(Policy::new().any_host())
}

async fn ask(router: &Router, uri: &str, coding: &str, cookie: &str) -> (http::HeaderMap, bytes::Bytes) {
    let req = Request::get(uri).header("accept-encoding", coding).header("cookie", cookie);
    let res = router.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let (parts, body) = res.into_parts();
    (parts.headers, body.collect().await.unwrap().to_bytes())
}

fn gunzip(bytes: &[u8]) -> String {
    let mut text = String::new();
    std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(bytes), &mut text).unwrap();
    text
}

#[tokio::test]
async fn a_page_sent_again_is_the_answer_it_was_with_its_own_headers() {
    let router = app().router();
    let first = ask(&router, "/same", "gzip", "session=ann").await;
    assert_eq!(held(), 0, "a page sent once is not copied");
    for _ in 0..3 {
        assert_eq!(ask(&router, "/same", "gzip", "session=bob").await, first);
        assert!(held() > 0);
    }
    assert_eq!(first.0["content-encoding"], "gzip");
    assert!(gunzip(&first.1).starts_with("<p>everyone</p>"));
    let br = ask(&router, "/same", "br", "").await;
    assert_eq!(br.0["content-encoding"], "br");
    assert!(!ask(&router, "/same", "identity", "").await.0.contains_key("content-encoding"));
}

#[tokio::test]
async fn each_visitor_is_sent_their_own_page() {
    let router = app().router();
    for _ in 0..4 {
        for who in ["session=ann", "session=bob"] {
            assert!(gunzip(&ask(&router, "/mine", "gzip", who).await.1).contains(who));
        }
    }
    // In turn, two pages whose tags have one place take it from each other and neither is held.
    // One asked for again and again is, wherever it goes.
    for who in ["session=ann", "session=bob"] {
        for _ in 0..3 {
            assert!(gunzip(&ask(&router, "/mine", "gzip", who).await.1).contains(who));
        }
        assert!(held() > 0);
    }
}

#[tokio::test]
async fn only_an_answer_corten_tagged_is_held_and_none_where_the_bound_is_0() {
    let (router, none) = (app().router(), app().repeated_answers(0).router());
    for _ in 0..3 {
        for uri in ["/no-store", "/own-tag", "/own-tag-no-store"] {
            assert_eq!(ask(&router, uri, "gzip", "").await.0["content-encoding"], "gzip", "{uri}");
        }
        assert_eq!(ask(&none, "/same", "gzip", "").await.0["content-encoding"], "gzip");
    }
    assert_eq!(held(), 0);
}

/// `no-store` a middleware adds is one the tag stage reads, so the page has no tag. What a CDN is
/// told (RFC 9213) says nothing of this server's memory, or of the browser's: the page has a tag.
#[tokio::test]
async fn no_store_counts_whoever_says_it_and_a_cdns_line_does_not() {
    struct Unstored;
    impl crate::Middleware for Unstored {
        async fn call(&self, req: crate::http::Request, next: impl crate::Next) -> crate::http::Response {
            let mut res = next.run(req).await;
            res.headers_mut().insert("cache-control", http::HeaderValue::from_static("private, No-Store"));
            res
        }
    }
    let router = app().middleware(Unstored).router();
    for _ in 0..3 {
        assert!(!ask(&router, "/same", "gzip", "").await.0.contains_key("etag"));
    }
    assert_eq!(held(), 0);
    let router = app().router();
    for _ in 0..3 {
        assert!(ask(&router, "/cdn", "gzip", "").await.0.contains_key("etag"));
    }
    assert!(held() > 0);
}

/// Two apps on one thread: each is sent its own answers, and one set to `0` adds nothing.
#[tokio::test]
async fn apps_on_one_thread_share_what_it_holds_and_not_their_bounds() {
    let (large, small, none) = (app().router(), app().repeated_answers(4096).router(), app().repeated_answers(0).router());
    for router in [&none, &small, &large] {
        for _ in 0..3 {
            assert!(gunzip(&ask(router, "/mine", "gzip", "session=ann").await.1).contains("ann"));
        }
        // The page is over the small app's share of one answer.
        assert_eq!(held() > 0, std::ptr::eq(router, &large));
    }
    let all = held();
    assert!(gunzip(&ask(&none, "/mine", "gzip", "session=ann").await.1).contains("ann"));
    assert_eq!(held(), all);
}

/// An API's answers have no tag of Corten's, so none is held, with an app or without one.
#[tokio::test]
async fn an_apis_answers_are_not_held() {
    let alone = Router::of(Policy::new().any_host()).api(prices::api).router();
    for router in [alone, app().api(prices::api).router()] {
        for _ in 0..3 {
            let (headers, body) = ask(&router, "/v1/list", "gzip", "session=ann").await;
            assert!(gunzip(&body).contains("session=ann"));
            assert!(!headers.contains_key("etag"));
        }
        assert_eq!(held(), 0);
    }
}
