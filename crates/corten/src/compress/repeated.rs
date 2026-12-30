//! Answers sent again, with the bytes they were compressed to.
//!
//! A page that is not `Public` is made for each request, and often comes out the same: a visitor
//! who reloads it, or a page that is the same for everyone and does not say so. Compressing it is
//! most of what such a request costs, so each thread remembers the last answers it compressed and
//! sends the same bytes for the same body (`docs/design.md#choice-repeated-answers`).
//!
//! 1. Only an answer Corten gave a tag ([`crate::cache::tag`]) is looked for: its hash is the key,
//!    so no other is made. An answer that says `no-store` has none, and one with a tag of the
//!    app's own is looked at for `no-store` here, so neither is ever held.
//! 2. The first time an answer is seen only its tag is noted. The second time its body and its
//!    compressed form are held, so pages that never repeat are not copied.
//! 3. A held form is sent only where the whole body is the same, byte for byte. A tag that
//!    collides costs a compression and cannot send another visitor's page.
//! 4. Each thread holds its own, with no lock and nothing shared, up to the bound the app sets
//!    ([`crate::App::repeated_answers`]).

use std::cell::RefCell;

use bytes::Bytes;
use http::{header, HeaderMap};

use super::Coding;

/// How many bytes each thread holds unless the app says otherwise.
pub(crate) const BOUND: usize = 1 << 20;
/// How many answers a thread remembers.
const SLOTS: usize = 64;
/// An answer that would take more than this part of the bound is not held.
const SHARE: usize = 8;

type Tag = [u8; 16];

struct Slot {
    tag: Tag,
    coding: Coding,
    held: Option<Held>,
}

struct Held {
    body: Bytes,
    coded: Bytes,
}

impl Held {
    fn bytes(&self) -> usize {
        self.body.len() + self.coded.len()
    }
}

#[derive(Default)]
struct Table {
    slots: Vec<Option<Slot>>,
    bytes: usize,
    /// The slot whose answer goes next when room is needed.
    hand: usize,
}

enum Seen {
    /// Not lately, or another answer had its slot since.
    First,
    /// Before, and not held.
    Again,
    Held(Bytes),
}

thread_local! { static TABLE: RefCell<Table> = RefCell::default(); }

/// `body` in `coding`: the bytes held from when it was last sent, or what `encode` makes.
pub(super) fn coded(bound: usize, headers: &HeaderMap, body: &Bytes, coding: Coding, encode: impl FnOnce() -> Bytes) -> Bytes {
    if body.len() > bound / SHARE {
        return encode();
    }
    let Some(tag) = tag(headers) else { return encode() };
    match TABLE.with_borrow_mut(|table| table.look(tag, coding, body)) {
        Seen::Held(coded) => coded,
        Seen::First => encode(),
        Seen::Again => {
            // Copies of their own length: an encoder's buffer is sized for the worst case, and
            // a body may be a part of something larger.
            let coded = Bytes::copy_from_slice(&encode());
            let held = Held { body: Bytes::copy_from_slice(body), coded: coded.clone() };
            TABLE.with_borrow_mut(|table| table.hold(bound, tag, coding, held));
            coded
        }
    }
}

/// The hash in the tag of an answer that may be held: a weak tag of 16 digits, as
/// [`crate::cache::tag`] writes it. The app may have written one like it on an answer that says
/// `no-store`, which is looked for here as it is there.
fn tag(headers: &HeaderMap) -> Option<Tag> {
    let tag = headers.get(header::ETAG)?.as_bytes().strip_prefix(b"W/\"")?.strip_suffix(b"\"")?.try_into().ok()?;
    let stored = |line: &http::HeaderValue| !crate::cache::mentions_no_store(line.as_bytes());
    headers.get_all(header::CACHE_CONTROL).iter().all(stored).then_some(tag)
}

fn slot(tag: Tag) -> usize {
    // The last two hexadecimal digits of the hash.
    let digit = |byte: u8| (byte & 0xF) as usize + (byte >> 6) as usize * 9;
    (digit(tag[14]) << 4 | digit(tag[15])) % SLOTS
}

impl Table {
    fn look(&mut self, tag: Tag, coding: Coding, body: &Bytes) -> Seen {
        if self.slots.is_empty() {
            self.slots.resize_with(SLOTS, || None);
        }
        let at = slot(tag);
        match &self.slots[at] {
            Some(seen) if seen.tag == tag && seen.coding == coding => match &seen.held {
                Some(held) if held.body == body => Seen::Held(held.coded.clone()),
                _ => Seen::Again,
            },
            _ => {
                self.free(at);
                self.slots[at] = Some(Slot { tag, coding, held: None });
                Seen::First
            }
        }
    }

    fn hold(&mut self, bound: usize, tag: Tag, coding: Coding, held: Held) {
        let (at, more) = (slot(tag), held.bytes());
        if more > bound / SHARE {
            return;
        }
        self.free(at);
        while self.bytes + more > bound {
            self.free(self.hand);
            self.hand = (self.hand + 1) % SLOTS;
        }
        self.bytes += more;
        self.slots[at] = Some(Slot { tag, coding, held: Some(held) });
    }

    /// Drops what the slot holds. Its tag stays, so the answer is held again when it is next sent.
    fn free(&mut self, at: usize) {
        if let Some(held) = self.slots[at].as_mut().and_then(|slot| slot.held.take()) {
            self.bytes -= held.bytes();
        }
    }
}

/// The bytes this thread holds, for tests.
#[cfg(test)]
pub(crate) fn held() -> usize {
    TABLE.with_borrow(|table| {
        let sum = table.slots.iter().flatten().filter_map(|slot| slot.held.as_ref()).map(Held::bytes).sum();
        assert_eq!(table.bytes, sum);
        sum
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(tag: &str, cache: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::ETAG, tag.parse().unwrap());
        headers.insert(header::CACHE_CONTROL, http::HeaderValue::from_static(cache));
        headers
    }

    /// Whether `body` was compressed for this call, and what was sent.
    fn send(bound: usize, headers: &HeaderMap, body: &Bytes, coding: Coding) -> (bool, Bytes) {
        let mut made = false;
        let coded = coded(bound, headers, body, coding, || {
            made = true;
            [b"coded ", &body[..]].concat().into()
        });
        assert_eq!(coded, [b"coded ", &body[..]].concat());
        (made, coded)
    }

    const PRIVATE: &str = "private, no-cache";
    const TAG: &str = "W/\"0123456789abcdef\"";

    #[test]
    fn an_answer_is_held_the_second_time_and_not_compressed_the_third() {
        let (headers, body) = (headers(TAG, PRIVATE), Bytes::from("a page"));
        assert!(send(BOUND, &headers, &body, Coding::Gzip).0);
        assert_eq!(held(), 0, "a page sent once is not copied");
        assert!(send(BOUND, &headers, &body, Coding::Gzip).0);
        assert!(held() > 0);
        assert!(!send(BOUND, &headers, &Bytes::from("a page"), Coding::Gzip).0);
        assert!(send(BOUND, &headers, &body, Coding::Brotli).0, "each coding has bytes of its own");
    }

    #[test]
    fn another_body_under_the_same_tag_is_never_answered_with_the_held_one() {
        let headers = headers(TAG, PRIVATE);
        for _ in 0..3 {
            send(BOUND, &headers, &Bytes::from("one visitor"), Coding::Gzip);
        }
        for _ in 0..2 {
            // `send` checks the bytes are this body's.
            send(BOUND, &headers, &Bytes::from("another one"), Coding::Gzip);
            send(BOUND, &headers, &Bytes::from("one visitor"), Coding::Gzip);
        }
    }

    #[test]
    fn an_answer_that_says_no_store_or_has_another_tag_is_not_held() {
        let body = Bytes::from("a page");
        for headers in [
            headers(TAG, "no-store"),
            headers(TAG, "private, No-Store"),
            headers("\"0123456789abcdef\"", PRIVATE),
            headers("W/\"v1\"", PRIVATE),
            HeaderMap::new(),
        ] {
            for _ in 0..3 {
                assert!(send(BOUND, &headers, &body, Coding::Gzip).0, "{headers:?}");
            }
        }
        assert_eq!(held(), 0);
    }

    #[test]
    fn a_thread_holds_no_more_than_the_bound() {
        let bound = 4096;
        for n in 0..500u64 {
            let headers = headers(&format!("W/\"{:016x}\"", n.wrapping_mul(0x9E37_79B9_7F4A_7C15)), PRIVATE);
            let body = Bytes::from(vec![b'a'; 50 + n as usize % 200]);
            for _ in 0..2 {
                send(bound, &headers, &body, Coding::Gzip);
                assert!(held() <= bound);
            }
            assert!(!send(bound, &headers, &body, Coding::Gzip).0, "the last one sent is held");
        }
        let headers = headers(TAG, PRIVATE);
        for _ in 0..3 {
            assert!(send(bound, &headers, &Bytes::from(vec![b'a'; 600]), Coding::Gzip).0, "over its share");
            assert!(send(0, &headers, &Bytes::from("a page"), Coding::Gzip).0, "a bound of 0 holds none");
        }
    }
}
