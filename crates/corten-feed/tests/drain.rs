//! `drain` is process-wide, so it gets its own test binary.
use corten_feed::{drain, Cursor, Feed, FeedBody, Row, Since};
use http_body_util::BodyExt;
use serde::Serialize;

#[derive(Clone, Serialize)]
struct Item {
    id: String,
}

impl Row for Item {
    fn id(&self) -> &str {
        &self.id
    }
}

async fn next_frame(body: &mut FeedBody) -> Option<String> {
    let frame = tokio::time::timeout(std::time::Duration::from_secs(2), body.frame()).await.expect("stream answered in time")?;
    Some(String::from_utf8(frame.unwrap().into_data().unwrap().to_vec()).unwrap())
}

/// Polls the stream once, so it waits for its next frame with this task as the one to wake.
async fn wait_for_frame(body: &mut FeedBody) {
    assert!(tokio::time::timeout(std::time::Duration::ZERO, body.frame()).await.is_err(), "nothing to send yet");
}

/// The clock is paused, so a stream that a drain does not wake fails [`next_frame`]'s wait at once.
#[tokio::test(start_paused = true)]
async fn drain_ends_open_streams_and_new_ones() {
    let feed = Feed::new([Item { id: "a".into() }]);
    let cursor = Cursor::parse(&format!("{}-0", feed.generation())).unwrap();
    let mut open = feed.live(Since(Some(cursor.clone()))).into_body();
    assert_eq!(next_frame(&mut open).await.as_deref(), Some("retry: 1000\n\n"));
    // One stream waits in the task that opened it, one was handed to another task after it had
    // waited in this one, and one has not waited yet.
    wait_for_frame(&mut open).await;
    let mut moved = feed.live(Since(Some(cursor.clone()))).into_body();
    assert_eq!(next_frame(&mut moved).await.as_deref(), Some("retry: 1000\n\n"));
    wait_for_frame(&mut moved).await;
    let moved = tokio::spawn(async move { next_frame(&mut moved).await });
    let mut unread = feed.live(Since(Some(cursor.clone()))).into_body();
    let (ended, ()) = tokio::join!(next_frame(&mut open), async {
        tokio::task::yield_now().await;
        drain();
    });
    assert_eq!(ended, None, "the open stream ends without a sync, so the client resumes elsewhere");
    assert_eq!(moved.await.unwrap(), None, "so does one another task reads now");
    assert_eq!(next_frame(&mut unread).await.as_deref(), Some("retry: 1000\n\n"));
    assert_eq!(next_frame(&mut unread).await, None);
    let mut late = feed.live(Since(Some(cursor))).into_body();
    assert_eq!(next_frame(&mut late).await.as_deref(), Some("retry: 1000\n\n"), "replay (if any) is still sent");
    assert_eq!(next_frame(&mut late).await, None);
}
