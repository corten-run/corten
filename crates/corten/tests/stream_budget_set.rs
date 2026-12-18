//! `App::compressed_streams` sets the stream budget: with room for two streams' shares, a third
//! goes out uncompressed, and closing one lets the next compress. The budget is the process's, so
//! this runs in a process of its own and is the only test here (`stream_budget.rs` checks the
//! default).
#![cfg(feature = "compress-rust")]

use bytes::Bytes;
use corten::{
    http::{header, Body, Request, Response, StatusCode},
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

async fn request(app: &Router) -> Response<Body> {
    let req = Request::get("/open").header(header::ACCEPT_ENCODING, CODING).body(Body::empty()).unwrap();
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
    drop(open);
    // The app built last sets the process's budget: less than one stream's share compresses none,
    // and an app that sets none has the default again.
    for bytes in [SHARE - 1, 0] {
        let app = App::new(url::router()).compressed_streams(bytes).router();
        assert!(!coded(&request(&app).await), "{bytes} bytes hold no stream");
    }
    assert!(coded(&request(&App::new(url::router()).router()).await), "the default holds one");
}
