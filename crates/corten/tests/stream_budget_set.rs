//! `App::compressed_streams`, and `Alone::compressed_streams`, sets the stream budget: with room for two streams' shares, a third
//! goes out uncompressed, and closing one lets the next compress; lowered under what open streams
//! hold, new streams go out uncompressed until enough of them close. The budget is the process's,
//! so this runs in a process of its own and is the only test here (`stream_budget.rs` checks the
//! default).
#![cfg(feature = "compress-rust")]

use bytes::Bytes;
use corten::{
    http::{header, Body, Request, Response, StatusCode},
    security::Policy,
    App, Media, Router,
};
use futures_util::{stream, StreamExt};
use tower::ServiceExt;

/// The coding each stream asks for: zstd where the build has it, gzip without it (`compress-rust`
/// alone).
const CODING: &str = if cfg!(feature = "compress") { "zstd" } else { "gzip" };

/// What one of those streams reserves: `compress.rs`'s `ZSTD_STREAM_BYTES` (480 KiB) or
/// `GZIP_STREAM_BYTES` (360 KiB). A change to either changes this.
const SHARE: usize = if cfg!(feature = "compress") { 480 << 10 } else { 360 << 10 };

/// An event stream that stays open.
async fn open() -> Media {
    Media::stream(
        "text/event-stream",
        stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(b"data: 1\n\n"))]).chain(stream::pending()),
    )
}

#[corten::routes]
mod url {
    #[route("/open", get = open)]
    pub struct Open;
}

#[corten::routes(api = Lone, standalone)]
mod lone {
    #[route("/v1")]
    pub struct Lone;

    #[route("/v1/open", get = open)]
    pub struct Open;
}

async fn request(app: &Router) -> Response<Body> {
    ask(app, "/open").await
}

async fn ask(app: &Router, path: &str) -> Response<Body> {
    let req =
        Request::get(path).header(header::HOST, "localhost").header(header::ACCEPT_ENCODING, CODING).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    res
}

/// Whether the stream was given a coder, and so a share of the budget.
fn coded(res: &Response<Body>) -> bool {
    res.headers().get(header::CONTENT_ENCODING).is_some_and(|v| v == CODING)
}

#[tokio::test]
async fn an_app_sets_how_much_its_compressed_streams_may_hold() {
    let app = App::new(url::router()).compressed_streams(2 * SHARE).router();
    let mut open = vec![request(&app).await, request(&app).await];
    assert!(open.iter().all(coded), "the budget holds two streams' shares");
    assert!(!coded(&request(&app).await), "a third goes out uncompressed");
    // A client that goes away gives its stream's share back, and the next stream is compressed.
    open.pop();
    let res = request(&app).await;
    assert!(coded(&res), "a closed stream's share is free again");
    open.push(res);
    assert!(!coded(&request(&app).await), "and the budget is full again");
    // Lowered under what the two open streams hold: they keep their shares, and new streams go out
    // as they are until enough of them close.
    let app = App::new(url::router()).compressed_streams(SHARE).router();
    assert!(!coded(&request(&app).await), "two streams hold more than the lowered budget");
    open.pop();
    assert!(!coded(&request(&app).await), "the one left still holds all of it");
    open.pop();
    let res = request(&app).await;
    assert!(coded(&res), "with both closed, one stream's share is free");
    open.push(res);
    // An app that sets no budget leaves the process's as it is: still one stream's share.
    let other = App::new(url::router()).router();
    assert!(!coded(&request(&other).await), "an app that sets none does not reset it");
    drop(open);
    assert!(coded(&request(&other).await), "one stream's share, free again");
    // Less than one stream's share compresses none, and so does `0`.
    for bytes in [SHARE - 1, 0] {
        let app = App::new(url::router()).compressed_streams(bytes).router();
        assert!(!coded(&request(&app).await), "{bytes} bytes hold no stream");
    }
    // A router with no app sets the same budget, and leaves it as it is when it sets none.
    let unset = Router::of(Policy::new()).api(lone::api).router();
    assert!(!coded(&ask(&unset, "/v1/open").await), "a router alone that sets none does not reset it");
    let alone = Router::of(Policy::new()).api(lone::api).compressed_streams(SHARE).router();
    let first = ask(&alone, "/v1/open").await;
    assert!(coded(&first), "a router alone sets room for one stream");
    assert!(!coded(&ask(&alone, "/v1/open").await), "a second goes out uncompressed");
    assert!(!coded(&request(&other).await), "an app beside it shares the budget");
    drop(first);
    assert!(coded(&request(&other).await), "and has the room once it is free");
}
