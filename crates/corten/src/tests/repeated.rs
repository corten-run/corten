//! Answers sent again with the bytes they were compressed to ([`App::repeated_answers`]).

use super::*;
use crate::compress::repeated::held;
use crate::security::Policy;
use crate::NoStore;

/// A page that says who asked, and pages that do not.
fn routes() -> Table {
    let page = |who: String| crate::Media::new("text/html", format!("<p>{who}</p>{}", "a row of the page ".repeat(200)));
    Table::new()
        .route("/same", get(move || async move { page("everyone".into()) }))
        .route("/no-store", get(move || async move { NoStore(page("everyone".into())) }))
        .route(
            "/mine",
            get(move |headers: http::HeaderMap| async move { page(format!("{:?}", headers.get("cookie"))) }),
        )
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
    assert!(held() > 0);
}

#[tokio::test]
async fn a_no_store_answer_is_never_held_nor_any_where_the_bound_is_0() {
    let (router, none) = (app().router(), app().repeated_answers(0).router());
    for _ in 0..3 {
        assert_eq!(ask(&router, "/no-store", "gzip", "").await.0["content-encoding"], "gzip");
        assert_eq!(ask(&none, "/same", "gzip", "").await.0["content-encoding"], "gzip");
    }
    assert_eq!(held(), 0);
}
