//! The limits of a feed's replay log at their exact values, and what its responses say about
//! caching.
use corten_feed::{Cursor, Feed, Row, Since, AHEAD, REPLAY, REPLAY_BYTES};
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
struct Note {
    id: String,
    text: String,
}

impl Row for Note {
    fn id(&self) -> &str {
        &self.id
    }
}

fn note(text: String) -> Note {
    Note { id: "a".into(), text }
}

/// A feed of one row at `seq`.
fn at(seq: u64) -> Feed<Note> {
    Feed::follow("g", seq, [note(String::new())])
}

fn patch(seq: u64, text: &str) -> String {
    format!(r#"{{"seq":{seq},"changes":[{{"op":"upsert","id":"a","value":{{"id":"a","text":"{text}"}}}}]}}"#)
}

fn since(seq: u64) -> Since {
    Since(Some(Cursor::parse(&format!("g-{seq}")).unwrap()))
}

/// Whether a client at `seq` resumes: its first frame opens the stream, where an expired cursor's
/// is a `sync`. Also how many patches that frame replays.
async fn resumes(feed: &Feed<Note>, seq: u64) -> Option<usize> {
    let mut body = feed.live(since(seq)).into_body();
    let frame = body.frame().await.unwrap().unwrap().into_data().unwrap();
    let text = std::str::from_utf8(&frame).unwrap();
    if text.starts_with("event: sync\n") {
        assert!(text.contains("cursor-expired"), "{text}");
        return None;
    }
    assert!(text.starts_with("retry: 1000\n\n"), "{}", &text[..text.len().min(80)]);
    Some(text.matches("event: patch\n").count())
}

#[tokio::test]
async fn the_replay_log_holds_exactly_its_limit_of_writes() {
    let feed = at(0);
    for n in 0..REPLAY {
        feed.write(|tx| tx.insert(note(n.to_string())));
    }
    assert_eq!(resumes(&feed, 0).await, Some(REPLAY), "the oldest write is still held");
    feed.write(|tx| tx.insert(note("one more".into())));
    assert_eq!(resumes(&feed, 0).await, None, "one write more drops the oldest");
    assert_eq!(resumes(&feed, 1).await, Some(REPLAY));
}

/// The byte limit drops older patches, never the newest one: a client that is one write behind
/// resumes however large that write was.
#[tokio::test]
async fn a_write_larger_than_the_replay_bytes_is_still_replayed() {
    let feed = at(0);
    feed.write(|tx| tx.insert(note("small".into())));
    feed.write(|tx| tx.insert(note("x".repeat(REPLAY_BYTES))));
    assert_eq!(resumes(&feed, 1).await, Some(1));
    assert_eq!(resumes(&feed, 0).await, None, "the older write made room for it");
}

#[tokio::test]
async fn a_backfill_keeps_the_newest_patches_up_to_the_count_limit() {
    let last = REPLAY as u64 + 1;
    let feed = at(last);
    assert_eq!(feed.backfill((1..=last).map(|seq| patch(seq, "x"))).unwrap(), REPLAY);
    assert_eq!(resumes(&feed, 1).await, Some(REPLAY));
    assert_eq!(resumes(&feed, 0).await, None);
}

#[tokio::test]
async fn a_backfill_keeps_the_newest_patches_up_to_the_byte_limit() {
    let feed = at(3);
    let third = "x".repeat(REPLAY_BYTES / 3);
    assert_eq!(feed.backfill((1..=3).map(|seq| patch(seq, &third))).unwrap(), 2, "three with their framing are over it");
    assert_eq!(resumes(&feed, 1).await, Some(2));
    assert_eq!(resumes(&feed, 0).await, None);
}

/// Sequence numbers start at 1 (0 is the feed before any write), so no log has a patch 0.
#[test]
fn a_backfill_that_starts_at_zero_is_refused() {
    let feed = at(1);
    let refused = feed.backfill([patch(0, "x"), patch(1, "y")]).unwrap_err();
    assert!(refused.to_string().contains("backfill 0..=1 does not end at 1"), "{refused}");
    assert_eq!(feed.backfill([patch(1, "y")]).unwrap(), 1, "and leaves the log as it was");
}

#[tokio::test]
async fn a_cursor_waits_for_the_feed_up_to_the_ahead_limit() {
    let feed = at(5);
    assert_eq!(resumes(&feed, 5 + AHEAD).await, Some(0));
    assert_eq!(resumes(&feed, 5 + AHEAD + 1).await, None);
}

/// A snapshot is current only when it is read, so no cache keeps one, and a stream is never
/// answered from a cache.
#[tokio::test]
async fn a_feed_s_answers_say_what_a_cache_may_do() {
    let feed = at(0);
    let cache = |headers: &http::HeaderMap| headers[http::header::CACHE_CONTROL].to_str().unwrap().to_owned();
    assert_eq!(cache(feed.snapshot().into_http().headers()), "no-store");
    assert_eq!(cache(feed.live(since(0)).into_http().headers()), "no-cache");
}
