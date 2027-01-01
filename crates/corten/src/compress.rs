//! Response compression (feature `compress`), tuned for what Corten serves.
//!
//! Feature `compress-rust` builds the same module without zstd, in Rust alone, for a build with no
//! C compiler: an offered `zstd` is a coding it does not know, so such a client gets gzip 1 or
//! brotli 1 for a page, as below, and gzip 3 for a stream (`docs/design/083-compress-rust.md`).
//!
//! Pages, patches and JSON are generated per request, so they are compressed per request at the
//! fastest level that still pays: zstd 1 for clients that accept it (current Chrome, Edge and
//! Firefox, and Safari over HTTPS from 26.3 as caniuse lists it; Playwright's WebKit does not
//! send it), otherwise gzip 1 for a body up to 16 KiB and brotli 1 past it where the client
//! takes both at one weight. On
//! card-market's item page (8.8 KB on average; instructions by callgrind in process, bytes the
//! average `render_cost` reports) zstd 1 adds about 230,000 user instructions to the request and
//! sends 2,178 bytes; brotli 1 adds about 690,000 for 2,358 bytes. Corten's own gzip 1
//! (`compress/deflate.rs`, libdeflate's level 1 in safe Rust) was smaller than brotli 1 on 99 of
//! 103 distinct bodies measured up to 16 KiB. On the bodies of 4 to 10 KB the codec alone took
//! less CPU than brotli's stock writer (2,310 bytes in 12.5 µs against 2,473 in 20.2 on a
//! 9,804-byte item page, one thread's CPU time); the kept scratch below, which those bodies took
//! before, was not timed there. Across placements on one host, JSON and text answers of 1.4 to
//! 16 KB took 19.9% to 23.8% fewer cycles a request as this gzip than through that scratch
//! (medians; measured at `9480ab38dd` against `438f3c461b`, as ordinary-path requests: a planned
//! read calls the same `encode_now`, so the saving is expected there but unread). brotli's
//! longer window wins on longer bodies that repeat (`docs/design/082-request-gzip-first.md`,
//! which gives both). brotli's other fast levels cost more: 2 adds 1.22 million for 2,142 bytes,
//! and 0 (with its window sized to the body) adds 745,000 for 2,492.
//! The runtime and [`crate::assets`] files never change, so they are compressed once, at brotli 11
//! and gzip 9, the first time a client asks for them (in a background thread, so startup is not
//! delayed; until then they go out as dynamic responses).
//! JSON the app holds as bytes and sends again ([`crate::json::Raw`]) is compressed once too, the
//! second time it is sent, at brotli 9 and gzip 9, by one background thread that takes them in
//! turn from a bounded queue: on a 79 KB JSON document that takes 17 ms once, where compressing
//! every read takes 162 µs (zstd 1) to 634 µs (brotli 1), and gives 5,655 bytes against 6,577
//! with zstd 1 (a Linux container on a busy desktop, five runs, medians). brotli 11 would take
//! about 194 ms (one run on Windows), too long for a value that changes while the app runs.
//!
//! A tagged answer that comes out the same as one the thread sent lately is not compressed again
//! (`compress/repeated.rs`).
//!
//! Event streams ([`crate::live`], feeds) are compressed as one stream per connection, flushed
//! after every event so it arrives at once, with the context kept between events: a redraw that
//! repeats the last one costs tens of bytes. A stream is zstd 1 (a 64 KiB window, about 470 KiB
//! held) or else gzip 3 (deflate's 32 KiB window, about 344 KiB held), never brotli:
//! Playwright's WebKit (on Windows) holds back the end of a flushed brotli event that decodes to
//! more than 16 KiB until more bytes arrive, so the last event of a quiet stream would wait for
//! the next one (#1131). Every stream's context shares a budget, 256 MiB unless the app sets it
//! ([`crate::App::compressed_streams`], about 546 zstd streams by default): past it a new stream
//! goes out uncompressed. An event repeats cheaply when the one
//! before it is within the window, so events up to about 64 KB with zstd and 32 KB with gzip.
//!
//! [`crate::App`] compresses every response itself. Images, fonts, bodies under 1 KiB,
//! another server's answer ([`crate::Relay`]) and responses that are already encoded or marked
//! `no-transform` pass through.

use std::{
    cell::RefCell,
    io::Write,
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
        Arc, Mutex, OnceLock,
    },
};

use bytes::Bytes;
use http::{header, HeaderMap, HeaderValue, StatusCode};

use crate::{assets::PendingMatch, body::Body, response::Response};

mod deflate;
pub(crate) mod repeated;

/// Bodies smaller than this are sent as they are: compression would not save a packet.
pub(crate) const MIN_SIZE: u64 = 1024;
/// A body compressed per request up to this length is gzip rather than brotli where the client
/// ranks the two the same; a longer one is brotli, whose larger window gains on a long body that
/// repeats (`docs/design/082-request-gzip-first.md`).
const GZIP_FIRST_MAX: usize = 16 << 10;
#[cfg(feature = "compress")]
const ZSTD_LEVEL: i32 = 1;
const BROTLI_LEVEL: u32 = 1;
const GZIP_LEVEL: u32 = 1;
/// A stream's gzip level: deflate (miniz_oxide) at 1 finds few of an earlier event's matches, so a
/// 2.7 KB redraw of one changed row costs 129 to 453 bytes a time; at 3 it costs 60 to 69
/// (`what_a_redraw_sends`). An event made and sent through `apply` then takes about 286,650
/// instructions, where brotli 4 took 213,720 and zstd 1 takes 100,470 (callgrind,
/// `what_an_event_stream_costs`, three runs each, release).
const GZIP_STREAM_LEVEL: u32 = 3;

/// Memory all compressed streams (event streams and streamed `Media`) may hold at once, in bytes,
/// unless the app sets it ([`crate::App::compressed_streams`]). Each open stream holds its coder's
/// context ([`StreamCoder`]); a stream that would pass the budget is sent uncompressed.
const STREAM_BUDGET: usize = 256 << 20;
/// What one stream's context holds, measured with the settings in [`StreamCoder::new`].
#[cfg(feature = "compress")]
const ZSTD_STREAM_BYTES: usize = 480 << 10;
/// flate2's deflate (miniz_oxide 0.9.1) at level 3 holds 352,232 bytes from when it is made,
/// whatever the events' size: `tests/stream_memory.rs` counts it, with this value and
/// `GZIP_STREAM_LEVEL` written out there. That is the bytes asked of the allocator; jemalloc,
/// which the template's image preloads, rounds them up to its size classes, which is not measured
/// and may take a stream a little past this.
const GZIP_STREAM_BYTES: usize = 360 << 10;
/// The room left in the budget: what it is less every open stream's share. A stream takes its
/// share with one compare-and-swap loop ([`reserve`]) and adds it back when it ends; below zero
/// only after the budget was lowered under what open streams hold ([`set_stream_budget`]).
static STREAM_ROOM: AtomicIsize = AtomicIsize::new(STREAM_BUDGET as isize);
/// The budget [`STREAM_ROOM`] counts from. Only setting the budget reads or writes it.
static STREAM_SET: Mutex<isize> = Mutex::new(STREAM_BUDGET as isize);

/// Sets the budget all compressed streams in the process share ([`crate::App::compressed_streams`]):
/// the room left moves by the change, so open streams keep their shares and give them back as they
/// end, and a budget lowered under what they hold leaves no room until enough of them have.
pub(crate) fn set_stream_budget(bytes: usize) {
    let bytes = isize::try_from(bytes).unwrap_or(isize::MAX);
    let mut set = STREAM_SET.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // Room is at most the budget (shares are never negative), so this cannot overflow.
    STREAM_ROOM.fetch_add(bytes - *set, Ordering::AcqRel);
    *set = bytes;
}

/// A content coding Corten writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Coding {
    /// Only in a build with zstd (feature `compress`); `compress-rust` alone has no zstd coder.
    #[cfg(feature = "compress")]
    Zstd,
    Brotli,
    Gzip,
}

impl Coding {
    /// Appended to a file's ETag, so each coding has its own.
    pub fn tag(self) -> &'static str {
        match self {
            #[cfg(feature = "compress")]
            Coding::Zstd => "zst",
            Coding::Brotli => "br",
            Coding::Gzip => "gz",
        }
    }

    pub(crate) fn header(self) -> HeaderValue {
        HeaderValue::from_static(match self {
            #[cfg(feature = "compress")]
            Coding::Zstd => "zstd",
            Coding::Brotli => "br",
            Coding::Gzip => "gzip",
        })
    }
}

/// The coding a body compressed as it is sent takes, chosen before its length is known
/// ([`Accepts::winner`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Winner {
    Only(Coding),
    /// gzip up to [`GZIP_FIRST_MAX`], brotli past it: the client ranks the two the same.
    GzipFirst,
}

impl Winner {
    /// The coding for a body of `len` bytes.
    pub(crate) fn coding(self, len: usize) -> Coding {
        match self {
            Winner::Only(coding) => coding,
            Winner::GzipFirst if len <= GZIP_FIRST_MAX => Coding::Gzip,
            Winner::GzipFirst => Coding::Brotli,
        }
    }
}

/// The codings `Accept-Encoding` allows, in the server's order of preference among those with
/// the highest q-value.
pub(crate) fn accepted(headers: &HeaderMap, offered: &[Coding]) -> Option<Coding> {
    let mut best: Option<(u16, usize, Coding)> = None;
    each_accepted(headers, |q, coding| {
        if let Some(rank) = offered.iter().position(|c| *c == coding) {
            if best.is_none_or(|(bq, brank, _)| q > bq || (q == bq && rank < brank)) {
                best = Some((q, rank, coding));
            }
        }
    });
    best.map(|(_, _, coding)| coding)
}

/// The `Accept-Encoding` lines browsers send, each with the codings of Corten's it names, none
/// with a weight. Playwright 1.65.1's browsers on Linux sent these three on 2026-11-23: Chromium
/// 159 and Firefox 159 the first, WebKit 27.2 the second over HTTPS and the third over plain
/// HTTP. A line that is one of these byte for byte is not parsed ([`each_accepted`]), and
/// `a_browsers_line_is_read_as_the_parser_reads_it` holds each to what the parser makes of it; a
/// browser that sends another line (Playwright's WebKit on Windows: `deflate, gzip, br`), or one
/// whose line a proxy rewrote, is parsed as any client's is. `docs/design/028-fixed-stages.md`
/// holds the list's premises and when to read them again.
const BROWSER_LINES: [(&[u8], &[Coding]); 3] = [
    #[cfg(feature = "compress")]
    (b"gzip, deflate, br, zstd", &[Coding::Gzip, Coding::Brotli, Coding::Zstd]),
    // Without zstd the line names two of Corten's codings.
    #[cfg(not(feature = "compress"))]
    (b"gzip, deflate, br, zstd", &[Coding::Gzip, Coding::Brotli]),
    (b"gzip, deflate, br", &[Coding::Gzip, Coding::Brotli]),
    (b"gzip, deflate", &[Coding::Gzip]),
];

/// Calls `f` with each coding `Accept-Encoding` allows and its q-value (in thousandths).
/// Read as bytes, and a q-value parsed only where an item has one: every request reads this header.
/// A browser's line is compared whole first ([`BROWSER_LINES`]), which costs less than parsing its
/// four items.
fn each_accepted(headers: &HeaderMap, f: impl FnMut(u16, Coding)) {
    each_offered(headers.get_all(header::ACCEPT_ENCODING).iter().map(HeaderValue::as_bytes), f);
}

/// [`each_accepted`] over the `Accept-Encoding` lines' values, wherever they are.
fn each_offered<'a>(lines: impl Iterator<Item = &'a [u8]>, mut f: impl FnMut(u16, Coding)) {
    for header in lines {
        if let Some((_, codings)) = BROWSER_LINES.iter().find(|(line, _)| *line == header) {
            codings.iter().for_each(|&coding| f(1000, coding));
            continue;
        }
        each_listed(header, &mut f);
    }
}

/// [`each_accepted`] for one line, parsed.
fn each_listed(header: &[u8], mut f: impl FnMut(u16, Coding)) {
    for range in crate::http::list_items(header) {
        let item = &header[range];
        let (name, params) = match item.iter().position(|&b| b == b';') {
            Some(at) => (&item[..at], Some(&item[at + 1..])),
            None => (item, None),
        };
        let is = |coding: &[u8]| name.trim_ascii().eq_ignore_ascii_case(coding);
        // Without zstd (feature `compress-rust` alone) the server has no zstd coder, so `zstd` is
        // read as a coding it does not know.
        let coding = if is(b"zstd") {
            #[cfg(feature = "compress")]
            {
                Coding::Zstd
            }
            #[cfg(not(feature = "compress"))]
            {
                continue;
            }
        } else if is(b"br") {
            Coding::Brotli
        } else if is(b"gzip") || is(b"x-gzip") {
            Coding::Gzip
        } else {
            continue;
        };
        // A malformed weight skips its coding, so it cannot make that coding preferable.
        if let Some(q @ 1..) = params.map_or(Some(1000), crate::http::weight) {
            f(q, coding);
        }
    }
}

/// Corten's own text and JSON types need neither an ASCII scan nor a search for parameters.
fn response_type(value: &HeaderValue) -> &str {
    if value.as_bytes() == crate::response::TEXT.as_bytes() {
        "text/plain"
    } else if value.as_bytes() == crate::api::JSON.as_bytes() {
        crate::api::JSON
    } else {
        value.to_str().map_or("", crate::api::media_type)
    }
}

/// Whether a media type (`essence`, without its parameters) is worth compressing.
fn compressible(essence: &str) -> bool {
    essence.starts_with("text/")
        || matches!(
            essence,
            "application/json"
                | "application/problem+json"
                | "application/javascript"
                | "application/manifest+json"
                | "application/xml"
                | "application/wasm"
                | "image/svg+xml"
        )
}

// Event streams use the flushing stream coder, never a precompressed whole-body variant.
fn precompressible(essence: &str) -> bool {
    essence != "text/event-stream" && compressible(essence)
}

#[cfg(feature = "compress")]
thread_local! {
    static ZSTD: RefCell<Option<zstd::bulk::Compressor<'static>>> = const { RefCell::new(None) };
}

/// gzip for a body compressed per request: Corten's own deflate at one fast level ([`deflate`],
/// libdeflate's level 1 in safe Rust, the same bytes), one coder per thread that gzips, kept for
/// the thread's life. Its match table keeps nothing a later answer can reach ([`deflate`]).
mod fast_gzip {
    use super::*;

    /// Output space up to this is kept by the thread; what a larger answer grows past it is freed
    /// after it.
    const KEEP: usize = 64 << 10;

    thread_local! { static CODER: RefCell<Option<Box<deflate::Gzip>>> = const { RefCell::new(None) }; }

    #[cfg(test)]
    thread_local! {
        /// Coders this thread has made, for the tests.
        static MADE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    /// `None` if the thread's coder is already in use or the body is past [`deflate::MAX_INPUT`];
    /// the caller then uses flate2.
    pub(super) fn encode(data: &[u8]) -> Option<Vec<u8>> {
        CODER.with(|coder| {
            let mut coder = coder.try_borrow_mut().ok()?;
            let coder = coder.get_or_insert_with(|| {
                #[cfg(test)]
                MADE.with(|made| made.set(made.get() + 1));
                deflate::Gzip::new()
            });
            let out = coder.encode(data)?.to_vec();
            coder.trim(KEEP);
            Some(out)
        })
    }

    #[cfg(test)]
    mod tests {
        use std::io::Read;

        fn gunzip(bytes: &[u8]) -> Vec<u8> {
            let mut out = Vec::new();
            flate2::read::GzDecoder::new(bytes).read_to_end(&mut out).unwrap();
            out
        }

        /// A seeded generator, so a failure names a body that can be made again.
        fn noise(seed: u64) -> impl FnMut() -> u64 {
            let mut state = seed;
            move || {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state
            }
        }

        /// Every length from 0 to 4,096 of noise, repeating text, runs of one byte and JSON decodes
        /// to itself, one after another on the same coder.
        #[test]
        fn every_length_up_to_4096_decodes_to_itself() {
            let mut next = noise(0x9E37_79B9_7F4A_7C15);
            let random: Vec<u8> = (0..4096).map(|_| next() as u8).collect();
            let repeating: Vec<u8> = (0..4096).map(|i| b"abcabcabd"[i % 9]).collect();
            let json: Vec<u8> =
                (0..400u32).flat_map(|i| format!("{{\"id\":{i},\"name\":\"item {}\"}},", i % 97).into_bytes()).collect();
            for len in 0..=4096 {
                for source in [&random, &repeating, &json, &vec![0; 4096]] {
                    let body = &source[..len];
                    assert_eq!(gunzip(&super::encode(body).unwrap()), body, "{len} bytes");
                }
            }
        }

        /// Bodies of over a megabyte, past the 64 KiB a thread keeps, past the 65,535 bytes of one
        /// block and past the 32 KiB window: noise, a run, repeating text and data that turns from
        /// one to another; then a short one after them.
        #[test]
        fn large_bodies_decode_to_themselves() {
            let mut next = noise(7);
            let random: Vec<u8> = (0..(3 << 20)).map(|_| next() as u8).collect();
            let text: Vec<u8> =
                (0..120_000u32).flat_map(|i| format!("<li id=\"r{i}\">row {}</li>", i % 1013).into_bytes()).collect();
            let mixed: Vec<u8> = random[..200_000]
                .iter()
                .chain(&text[..300_000])
                .chain(&vec![9; 100_000])
                .chain(&random[..70_000])
                .copied()
                .collect();
            for body in [
                &random[..],
                &random[..(1 << 20) + 1],
                &vec![b'x'; 2 << 20][..],
                &text[..],
                &mixed[..],
                &text[..70_535],
                &text[..70_536],
                b"short",
            ] {
                assert_eq!(gunzip(&super::encode(body).unwrap()), body, "{} bytes", body.len());
            }
            super::CODER.with_borrow(|coder| assert!(coder.as_ref().unwrap().output_capacity() <= super::KEEP));
        }

        /// An answer that fits in the space a thread keeps leaves that space kept, even when it
        /// grew past it while the answer was written: 60,000 bytes of noise and 20,000 of one
        /// byte make two blocks, and the second block's room doubles the first's allocation. That
        /// doubling is std's `Vec` growth (`resize` reserves at least twice the old capacity), which
        /// std does not promise: were it to grow only to the length asked for, this test would still
        /// pass but would no longer grow the space past what is kept.
        #[test]
        fn an_answer_within_the_kept_space_keeps_it() {
            let mut next = noise(11);
            let body: Vec<u8> = (0..60_000).map(|_| next() as u8).chain(std::iter::repeat_n(0, 20_000)).collect();
            let answer = super::encode(&body).unwrap();
            assert_eq!(gunzip(&answer), body);
            assert!(answer.len() <= super::KEEP, "{} bytes", answer.len());
            let kept = super::CODER.with_borrow(|coder| coder.as_ref().unwrap().output_capacity());
            assert!((answer.len()..=super::KEEP).contains(&kept), "kept {kept} for {} bytes", answer.len());
        }

        /// Bodies built from random pieces (noise, text, runs and copies of earlier bytes at every
        /// distance up to 40,000), from a fixed seed, each decoding to itself: deflate that does not
        /// decode, or decodes to other bytes, would be a fault in what a client is sent. The CRC-32
        /// and length of all 600 answers together are pinned: they are those of libdeflate 1.27's
        /// level 1 on the same bodies, so a change to the bytes the coder writes shows here.
        #[test]
        fn seeded_random_bodies_decode_to_themselves() {
            let mut next = noise(0x5EED);
            let mut answers = flate2::Crc::new();
            let text = br#"{"id":12,"name":"Card Name 12","price":{"amount":"4.50","currency":"EUR"},"tags":["a","b"]}<div class="row">"#;
            for case in 0..600 {
                let target = (next() % if case % 40 == 0 { 300_000 } else { 20_000 }) as usize;
                let mut body = Vec::with_capacity(target);
                while body.len() < target {
                    let piece = (next() % 400) as usize + 1;
                    match next() % 5 {
                        0 => body.extend((0..piece).map(|_| next() as u8)),
                        1 => body.extend(text.iter().cycle().skip((next() % 97) as usize).take(piece)),
                        2 => body.extend(std::iter::repeat_n(next() as u8, piece)),
                        3 if !body.is_empty() => {
                            let back = (next() % body.len().min(40_000) as u64) as usize + 1;
                            let from = body.len() - back;
                            for k in 0..piece {
                                body.push(body[from + k % back]);
                            }
                        }
                        _ => body.extend((0..piece).map(|_| b"{}\":,0123456789abcdef"[(next() % 21) as usize])),
                    }
                }
                body.truncate(target);
                let answer = super::encode(&body).unwrap();
                assert_eq!(gunzip(&answer), body, "case {case}, {target} bytes");
                answers.update(&answer);
            }
            assert_eq!((answers.sum(), answers.amount()), (0x790E_0E22, 2_876_182), "the answers' CRC-32 and length");
        }

        /// One body's bytes never reach another's answer: the same body gives the same bytes
        /// whatever came before it, a body like an earlier one included.
        #[test]
        fn an_answer_is_the_same_whatever_came_before() {
            let body = br#"{"items":[{"id":1,"name":"alpha"},{"id":2,"name":"beta"}],"count":2}"#.repeat(40);
            let alone = std::thread::spawn({
                let body = body.clone();
                move || super::encode(&body).unwrap()
            })
            .join()
            .unwrap();
            let mut similar = body.clone();
            similar[100..200].fill(b'q');
            for before in [&similar[..], &body[..], &vec![0xAB; 300_000][..], b""] {
                super::encode(before).unwrap();
                assert_eq!(super::encode(&body).unwrap(), alone);
            }
        }

        /// A thread makes one coder, at its first answer, and every later answer of any size
        /// reuses it.
        #[test]
        fn a_thread_makes_one_coder_and_reuses_it() {
            std::thread::spawn(|| {
                assert_eq!(super::MADE.get(), 0);
                let body = b"{\"items\":[1,2,3],\"count\":3}".repeat(200);
                for len in [body.len(), 1024, 1, body.len()] {
                    assert_eq!(gunzip(&super::encode(&body[..len]).unwrap()), &body[..len]);
                }
                let long = vec![b'x'; 200_000];
                assert_eq!(gunzip(&super::encode(&long).unwrap()), long);
                assert_eq!(super::MADE.get(), 1);
            })
            .join()
            .unwrap();
        }

        #[test]
        fn a_busy_coder_leaves_the_answer_to_flate2() {
            super::CODER.with(|coder| {
                let _held = coder.borrow_mut();
                assert!(super::encode(b"body").is_none());
                let encoded = super::super::encode(super::super::Coding::Gzip, b"body", super::super::Level::Fast);
                assert_eq!(gunzip(&encoded), b"body");
            });
        }
    }
}

/// One cached allocation per quality-1 scratch type, not a dictionary or a stream. A new encoder
/// starts every response. Only threads that compress a small body retain the buffers.
mod small_brotli {
    use super::*;
    use brotli::enc::{
        encode::{BrotliEncoderDestroyInstance, BrotliEncoderOperation, BrotliEncoderParameter, BrotliEncoderStateStruct},
        Allocator, BrotliAlloc, CombiningAllocator, SliceWrapper, SliceWrapperMut, StandardAlloc,
    };

    pub(super) const LIMIT: usize = 16 << 10;
    #[derive(Default)]
    struct Buffer<T>(Vec<T>);

    impl<T> SliceWrapper<T> for Buffer<T> {
        fn slice(&self) -> &[T] {
            &self.0
        }
    }
    impl<T> SliceWrapperMut<T> for Buffer<T> {
        fn slice_mut(&mut self) -> &mut [T] {
            &mut self.0
        }
    }

    impl<T: Default + Copy> Allocator<T> for &mut Buffer<T> {
        type AllocatedMemory = Buffer<T>;
        fn alloc_cell(&mut self, len: usize) -> Buffer<T> {
            if len == 0 || len > LIMIT {
                return Buffer(vec![T::default(); len]);
            }
            let mut buf = std::mem::take(&mut self.0);
            buf.clear();
            buf.reserve_exact(len.next_power_of_two());
            buf.resize(len, T::default());
            Buffer(buf)
        }
        fn free_cell(&mut self, buf: Buffer<T>) {
            if buf.0.capacity() <= LIMIT && buf.0.capacity() > self.0.capacity() {
                **self = buf;
            }
        }
    }

    #[derive(Default)]
    struct Scratch {
        literals: Buffer<u8>,
        table: Buffer<i32>,
        commands: Buffer<u32>,
        output: Vec<u8>,
    }
    thread_local! { static SCRATCH: RefCell<Scratch> = RefCell::default(); }

    struct Encoder<A: BrotliAlloc>(BrotliEncoderStateStruct<A>);

    impl<A: BrotliAlloc> Drop for Encoder<A> {
        fn drop(&mut self) {
            // Brotli's state has no Drop of its own to return cells to the scratch allocator.
            BrotliEncoderDestroyInstance(&mut self.0);
        }
    }

    fn allocator<'a>(
        literals: &'a mut Buffer<u8>,
        table: &'a mut Buffer<i32>,
        commands: &'a mut Buffer<u32>,
    ) -> impl BrotliAlloc + 'a {
        let heap = StandardAlloc::default();
        CombiningAllocator::new(
            literals, heap, table, commands, heap, heap, heap, heap, heap, heap, heap, heap, heap, heap, heap, heap, heap, heap,
        )
    }

    impl<A: BrotliAlloc> Encoder<A> {
        fn finish(&mut self, data: &[u8], block: &mut [u8]) -> Option<usize> {
            self.0.set_parameter(BrotliEncoderParameter::BROTLI_PARAM_QUALITY, BROTLI_LEVEL);
            self.0.set_parameter(BrotliEncoderParameter::BROTLI_PARAM_LGWIN, 22);
            // The entire input and enough output for its worst case are present. Finish this
            // block directly instead of feeding a writer and asking it to close in a second call.
            let (mut remaining, mut room, mut written) = (data.len(), block.len(), 0);
            let ok = self.0.compress_stream(
                BrotliEncoderOperation::BROTLI_OPERATION_FINISH,
                &mut remaining,
                data,
                &mut 0,
                &mut room,
                block,
                &mut written,
                &mut None,
                &mut |_, _, _, _| (),
            );
            (ok && remaining == 0 && self.0.is_finished()).then_some(written)
        }
    }

    /// `None` if the thread's scratch is already in use or the encoder did not finish in the
    /// offered space. Either way the caller uses a fresh writer.
    pub(super) fn encode(data: &[u8]) -> Option<Vec<u8>> {
        SCRATCH.with(|scratch| {
            let mut scratch = scratch.try_borrow_mut().ok()?;
            let s = &mut *scratch;
            // The fast encoder writes a whole block in place when it is offered `2 * block + 503`
            // bytes (`max_out_size` in brotli's `encode.rs`), and allocates its own storage
            // otherwise. The kept buffer grows in powers of two so mixed sizes settle quickly.
            let len = 2 * data.len() + 503;
            let room = 2 * data.len().next_power_of_two() + 503;
            if s.output.len() < room {
                s.output.reserve_exact(room - s.output.len());
                s.output.resize(room, 0);
            }
            // Only the bytes offered to the encoder, each zeroed as the stock path's fresh block
            // is, so no byte of an earlier answer can reach this one whatever the encoder reads.
            let block = &mut s.output[..len];
            block.fill(0);
            let written = {
                let alloc = allocator(&mut s.literals, &mut s.table, &mut s.commands);
                let mut encoder = Encoder(BrotliEncoderStateStruct::new(alloc));
                encoder.finish(data, block)
            };
            written.map(|n| block[..n].to_vec())
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_cached_cell_is_reused_zeroed_and_never_handed_out_twice() {
            let mut cache = Buffer::<u32>::default();
            let mut alloc = &mut cache;
            let mut first = alloc.alloc_cell(100);
            first.slice_mut().fill(7);
            let reused = first.0.as_ptr();
            alloc.free_cell(first);
            let again = alloc.alloc_cell(50);
            assert_eq!(again.0.as_ptr(), reused, "the freed cell is the next one handed out");
            assert!(again.slice().iter().all(|&x| x == 0), "a reused cell is zeroed for its length");
            // While it is live the cache is empty, so a second cell is its own allocation.
            let other = alloc.alloc_cell(50);
            assert_ne!(other.0.as_ptr(), again.0.as_ptr());
            alloc.free_cell(other);
            alloc.free_cell(again);
            assert!(cache.0.capacity() >= 64 && cache.0.capacity() <= LIMIT);
        }

        #[test]
        fn a_cell_over_the_limit_is_not_kept() {
            let mut cache = Buffer::<u8>::default();
            let mut alloc = &mut cache;
            let small = alloc.alloc_cell(1024);
            alloc.free_cell(small);
            let kept = cache.0.capacity();
            let mut alloc = &mut cache;
            let large = alloc.alloc_cell(LIMIT + 1);
            assert_eq!(large.slice().len(), LIMIT + 1);
            alloc.free_cell(large);
            assert_eq!(cache.0.capacity(), kept, "an over-limit cell is freed, not cached");
        }

        #[test]
        fn a_busy_scratch_takes_the_stock_path_and_a_panic_frees_it() {
            let data = vec![42_u8; 3000];
            let stock = |data: &[u8]| {
                let mut writer = brotli::CompressorWriter::new(Vec::new(), 4096, BROTLI_LEVEL, 22);
                writer.write_all(data).unwrap();
                writer.into_inner()
            };
            SCRATCH.with(|scratch| {
                let _busy = scratch.borrow_mut();
                assert_eq!(encode(&data), None);
                assert_eq!(super::super::encode(Coding::Brotli, &data, Level::Fast), stock(&data));
            });
            let unwound = std::panic::catch_unwind(|| {
                SCRATCH.with(|scratch| {
                    let _held = scratch.borrow_mut();
                    panic!("while the scratch is held");
                })
            });
            assert!(unwound.is_err());
            assert_eq!(encode(&data), Some(stock(&data)), "the scratch is usable after an unwind");
        }

        #[test]
        fn unwinding_through_a_live_encoder_returns_its_table_to_scratch() {
            let mut s = Scratch::default();
            let data = [42; 4096];
            let mut block = [0; 2 * 4096 + 503];
            let mut checked_out = None;
            let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let alloc = allocator(&mut s.literals, &mut s.table, &mut s.commands);
                let mut encoder = Encoder(BrotliEncoderStateStruct::new(alloc));
                assert!(encoder.finish(&data, &mut block).is_some());
                let table = encoder.0.large_table_.slice();
                assert!(!table.is_empty());
                checked_out = Some(table.as_ptr());
                panic!("while the encoder holds the table");
            }));
            assert!(unwound.is_err());
            assert_eq!(checked_out, Some(s.table.0.as_ptr()));
        }

        #[test]
        fn the_scratch_a_thread_keeps_stays_bounded() {
            let mut seed = 3_u32;
            for len in [1, 4096, LIMIT] {
                let data: Vec<u8> = (0..len)
                    .map(|_| {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        (seed >> 24) as u8
                    })
                    .collect();
                encode(&data).unwrap();
            }
            SCRATCH.with_borrow(|s| {
                assert!(s.literals.0.capacity() <= LIMIT && s.table.0.capacity() <= LIMIT && s.commands.0.capacity() <= LIMIT);
                assert!(s.output.capacity() <= 2 * LIMIT + 503);
            });
        }

        #[test]
        fn the_offered_bytes_past_the_answer_are_zeroed_and_those_past_the_offer_left_alone() {
            let data = vec![b'a'; 3000];
            let (len, room) = (2 * data.len() + 503, 2 * data.len().next_power_of_two() + 503);
            // An earlier answer's bytes, as a kept buffer could hold them.
            SCRATCH.with_borrow_mut(|s| {
                s.output.clear();
                s.output.resize(room, 0xFF);
            });
            let encoded = encode(&data).unwrap();
            SCRATCH.with_borrow(|s| {
                assert!(s.output[encoded.len()..len].iter().all(|&b| b == 0), "every offered byte past the answer is zero");
                assert!(
                    s.output[len..room].iter().all(|&b| b == 0xFF),
                    "the bytes past the offered length are left as they were"
                );
            });
        }

        #[test]
        fn only_a_fast_brotli_body_within_the_limit_takes_the_scratch() {
            // Each case on a fresh thread, whose scratch starts empty.
            let uses_scratch = |coding: Coding, len: usize, level: Level| {
                std::thread::spawn(move || {
                    super::super::encode(coding, &vec![b'a'; len], level);
                    SCRATCH.with_borrow(|s| !s.output.is_empty())
                })
                .join()
                .unwrap()
            };
            assert!(uses_scratch(Coding::Brotli, 1, Level::Fast));
            assert!(uses_scratch(Coding::Brotli, LIMIT, Level::Fast));
            assert!(!uses_scratch(Coding::Brotli, 0, Level::Fast));
            assert!(!uses_scratch(Coding::Brotli, LIMIT + 1, Level::Fast));
            assert!(!uses_scratch(Coding::Brotli, 4096, Level::Best));
            assert!(!uses_scratch(Coding::Gzip, 4096, Level::Fast));
        }
    }
}

/// How hard a one-shot compression tries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level {
    /// Per request: the fastest level that still pays.
    Fast,
    /// Once per value the app holds and sends again ([`crate::json::Raw`]): brotli 9 and gzip 9.
    /// Measured on a 79 KB JSON document of two catalogue items. Times in a Linux container on a
    /// desktop with other builds running: five runs, the coders alternating within each, the
    /// median of the runs' medians and their range; instructions by callgrind, two runs that
    /// agree. brotli 9 takes 17 ms once (14 to 22; 15.0
    /// million instructions) and gives 5,655 bytes, where brotli 11 took 194 ms for 4,995 bytes in
    /// one run on Windows (nine samples of 2 calls, 166 to 408), too long for a value that changes
    /// while the app runs. Per read, zstd 1 takes 162 µs (116 to 197; 0.73 million) for 6,577 bytes
    /// and brotli 1 634 µs (444 to 746; 3.14 million) for 7,284, where brotli 2 takes 1,754 µs
    /// (1,516 to 2,153; 12.7 million) for 6,939.
    Held,
    /// Once per file that never changes: the highest levels.
    Best,
}

/// One-shot compression at `level`. zstd is only ever used per request.
pub(crate) fn encode(coding: Coding, data: &[u8], level: Level) -> Vec<u8> {
    match coding {
        #[cfg(feature = "compress")]
        Coding::Zstd => ZSTD.with_borrow_mut(|slot| {
            let compressor = slot.get_or_insert_with(|| zstd::bulk::Compressor::new(ZSTD_LEVEL).expect("zstd context"));
            compressor.compress(data).expect("zstd compresses in memory")
        }),
        Coding::Brotli => {
            if level == Level::Fast && (1..=small_brotli::LIMIT).contains(&data.len()) {
                if let Some(out) = small_brotli::encode(data) {
                    return out;
                }
            }
            let quality = match level {
                Level::Fast => BROTLI_LEVEL,
                Level::Held => 9,
                Level::Best => 11,
            };
            let mut out = Vec::with_capacity(data.len() / 3);
            {
                let mut writer = brotli::CompressorWriter::new(&mut out, 4096, quality, 22);
                writer.write_all(data).expect("brotli writes to memory");
            }
            out
        }
        Coding::Gzip => {
            if level == Level::Fast {
                if let Some(out) = fast_gzip::encode(data) {
                    return out;
                }
            }
            let level = if level == Level::Fast { GZIP_LEVEL } else { 9 };
            let mut writer = flate2::write::GzEncoder::new(Vec::with_capacity(data.len() / 3), flate2::Compression::new(level));
            writer.write_all(data).expect("gzip writes to memory");
            writer.finish().expect("gzip writes to memory")
        }
    }
}

/// What a request accepts, read before it moves on: each coding's q-value (in thousandths, `0`:
/// not accepted), indexed by [`Coding`]: zstd, brotli, gzip with `compress`; without zstd
/// (`compress-rust` alone) brotli, gzip and an unused third slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Accepts([u16; 3]);

impl Accepts {
    /// The winning coding for a reply that can only be compressed as it is sent. A tie of gzip
    /// and brotli is kept as one, so [`Self::now`] still decides it by the body's length.
    pub(crate) fn only(winner: Option<Winner>) -> Self {
        let mut accepts = Self::default();
        match winner {
            Some(Winner::Only(coding)) => accepts.0[coding as usize] = 1000,
            Some(Winner::GzipFirst) => {
                accepts.0[Coding::Gzip as usize] = 1000;
                accepts.0[Coding::Brotli as usize] = 1000;
            }
            None => {}
        }
        accepts
    }

    /// Whether the request accepts a coding a page is compressed with.
    pub(crate) fn any(self) -> bool {
        self.0 != [0; 3]
    }

    /// The coding for a body of `len` bytes compressed as it is sent: the highest q-value, then
    /// the server's order, zstd, gzip, brotli up to [`GZIP_FIRST_MAX`] (gzip 1 was smaller than
    /// brotli 1 there on 99 of 103 distinct bodies measured; see the module's doc), and zstd,
    /// brotli, gzip past it. Without zstd (`compress-rust` alone) the same order less zstd.
    fn now(self, len: usize) -> Option<Coding> {
        if len <= GZIP_FIRST_MAX {
            self.best(&[
                #[cfg(feature = "compress")]
                Coding::Zstd,
                Coding::Gzip,
                Coding::Brotli,
            ])
        } else {
            self.best(&[
                #[cfg(feature = "compress")]
                Coding::Zstd,
                Coding::Brotli,
                Coding::Gzip,
            ])
        }
    }

    /// [`Self::now`] chosen before the body's length is known, as a planned read's offer is:
    /// one coding, or gzip up to [`GZIP_FIRST_MAX`] and brotli past it when the client ranks the
    /// two the same and zstd lower, the only offer whose winner the length changes.
    pub(crate) fn winner(self) -> Option<Winner> {
        let small = self.best(&[
            #[cfg(feature = "compress")]
            Coding::Zstd,
            Coding::Gzip,
            Coding::Brotli,
        ])?;
        let tied = small == Coding::Gzip && self.0[Coding::Brotli as usize] == self.0[Coding::Gzip as usize];
        Some(if tied { Winner::GzipFirst } else { Winner::Only(small) })
    }

    /// The coding for a body compressed as it is sent and flushed a chunk at a time (an event
    /// stream, a streamed `Media`): zstd, else gzip, never brotli ([`StreamCoder`]).
    fn streamed(self) -> Option<Coding> {
        self.best(&[
            #[cfg(feature = "compress")]
            Coding::Zstd,
            Coding::Gzip,
        ])
    }

    /// The coding for a body compressed before ([`Precompressed`]: brotli or gzip), when the
    /// client ranks it as high as any it accepts: one that prefers zstd gets zstd made now.
    fn stored(self) -> Option<Coding> {
        let top = self.0.iter().copied().max().unwrap_or(0);
        self.best(&[Coding::Brotli, Coding::Gzip]).filter(|c| self.0[*c as usize] == top)
    }

    fn best(self, offered: &[Coding]) -> Option<Coding> {
        let mut best: Option<(u16, Coding)> = None;
        for &coding in offered {
            let q = self.0[coding as usize];
            if q > best.map_or(0, |(bq, _)| bq) {
                best = Some((q, coding));
            }
        }
        best.map(|(_, coding)| coding)
    }
}

/// The codings a response to this request may use, in one pass over `Accept-Encoding`.
pub(crate) fn negotiate(headers: &HeaderMap) -> Accepts {
    negotiate_lines(headers.get_all(header::ACCEPT_ENCODING).iter().map(HeaderValue::as_bytes))
}

/// [`negotiate`] over the `Accept-Encoding` lines' values, wherever they are: those of a head
/// Corten's connection left outside its request's map (`crate::h1::fields`) as well.
pub(crate) fn negotiate_lines<'a>(lines: impl Iterator<Item = &'a [u8]>) -> Accepts {
    let mut q = [0u16; 3];
    each_offered(lines, |value, coding| {
        let slot = &mut q[coding as usize];
        *slot = (*slot).max(value);
    });
    Accepts(q)
}

/// Whether a scope's default lines leave buffered coding up to the response's own type.
#[derive(Clone, Copy)]
pub(crate) struct BesideCoding(Option<Blocker>);

impl BesideCoding {
    pub(crate) fn of(lines: &HeaderMap) -> Self {
        Self(coding_blocker(lines))
    }
}

/// `res` compressed for what the request accepts when it is worth it: a body compressed before
/// ([`Stored`]) is sent in the form made for it. Otherwise only held bytes and explicitly
/// supported streams can be encoded.
/// `given` is only supplied for an answer that brought no line but its type and a `Vary`,
/// neither of which blocks coding, received its scope's default lines, and did not go through
/// the page tag stage. CORS adds no coding blockers. `repeats` is how many bytes of answers sent
/// again this thread may hold with their compressed form ([`repeated`]); `0`, which an answer whose
/// tag is not Corten's is given too, holds none.
pub(crate) fn finish(
    mut res: Response,
    accepts: Accepts,
    pending: Option<Box<PendingMatch>>,
    given: Option<BesideCoding>,
    repeats: usize,
) -> Response {
    // Another server's answer goes on as it came: its encoding is the upstream's (#205).
    if res.extensions().get::<crate::answer::Relayed>().is_some() {
        return res;
    }
    let headers = res.headers();
    let essence = crate::response::content_type(headers).map_or("", response_type);
    if essence == "text/event-stream" {
        if let Some(blocker) = coding_blocker(headers) {
            return finish_blocked(res, blocker, pending.as_deref());
        }
        return stream(res, accepts.streamed(), pending.as_deref());
    }
    // A `Media::stream`: a chunk at a time as it comes, never collected, when its type is worth
    // it. Only a body of no stated size can be one, so a buffered answer pays one size check.
    if http_body::Body::size_hint(res.body()).exact().is_none() && res.extensions().get::<crate::answer::Streamed>().is_some() {
        if !compressible(essence) {
            return finish_unencoded(res, pending.as_deref());
        }
        if let Some(blocker) = coding_blocker(headers) {
            return finish_blocked(res, blocker, pending.as_deref());
        }
        // One whose length is too small to be worth it keeps it, as a buffered body does.
        let length = headers.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
        if length.is_some_and(|n| n < MIN_SIZE) {
            vary(res.headers_mut());
            return finish_unencoded(res, pending.as_deref());
        }
        return stream(res, accepts.streamed(), pending.as_deref());
    }
    if !compressible(essence) || matches!(res.status(), StatusCode::NO_CONTENT | StatusCode::NOT_MODIFIED) {
        return finish_unencoded(res, pending.as_deref());
    }
    if let Some(blocker) = given.map_or_else(|| coding_blocker(headers), |given| given.0) {
        return finish_blocked(res, blocker, pending.as_deref());
    }
    // An answer given its scope's lines whose map holds its type at most has them in a settled
    // block, or has none (a policy that gives an answer no line). The block takes the `Vary` too.
    if !(given.is_some() && headers.len() <= 1 && vary_deferred(&mut res)) {
        vary(res.headers_mut());
    }
    // A size hint promises neither held bytes nor the absence of trailers. Choose the actual
    // representation before settling the asset condition, not just what the client accepts.
    // An app's bare `chunked` is framing alone; any other transfer coding is kept outermost.
    let held = if accepts.any() { res.body_mut().held_mut().map(|bytes| bytes.len()) } else { None };
    let coding = match held {
        Some(len) if buffered_size(len as u64) && !crate::http::transfer_coded(res.headers()) && !has_digest(res.headers()) => {
            accepts.now(len)
        }
        _ => None,
    };
    if pending.is_some_and(|pending| crate::assets::finish_match(&pending, &mut res, coding.is_some())) {
        return res;
    }
    let Some(coding) = coding else { return res };
    let (mut parts, mut body) = res.into_parts();
    // The same call chose the coding above, and nothing has changed the body since.
    let Some(bytes) = body.held_mut() else { return Response::from_parts(parts, body) };
    let (encoded, coding) = encode_buffered(&parts, bytes, accepts, coding, repeats);
    *bytes = encoded;
    parts.headers.insert(header::CONTENT_ENCODING, coding.header());
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.remove(header::ACCEPT_RANGES);
    weaken_etag(&mut parts.headers);
    Response::from_parts(parts, body)
}

/// Names the coding in the `Vary` of the settled block `res` left its scope's lines to, in place
/// of [`vary`]. Whether it left them to one.
#[inline]
fn vary_deferred(res: &mut Response) -> bool {
    let Some(_block) = res.body_mut().vary_policy() else { return false };
    #[cfg(any(debug_assertions, test))]
    res.extensions_mut().insert(crate::security::PolicyOwed(_block));
    true
}

/// These fields describe the original content or representation data, not a new coding (RFC 9530).
fn has_digest(headers: &HeaderMap) -> bool {
    const CONTENT: header::HeaderName = header::HeaderName::from_static("content-digest");
    const REPR: header::HeaderName = header::HeaderName::from_static("repr-digest");
    // On an ordinary page (12 names measured), one pass over the distinct names costs less
    // than hashing both custom names. 16 is a conservative cap on that pass for an app with a
    // large response head, not a measured crossover.
    if headers.keys_len() <= 16 {
        return headers
            .keys()
            .any(|name| name == CONTENT || name == REPR || (name == header::TRAILER && trailer_has_digest(headers)));
    }
    headers.contains_key(CONTENT) || headers.contains_key(REPR) || trailer_has_digest(headers)
}

fn trailer_has_digest(headers: &HeaderMap) -> bool {
    headers.get_all(header::TRAILER).iter().any(|line| {
        line.as_bytes()
            .split(|&byte| byte == b',')
            .map(<[u8]>::trim_ascii)
            .any(|name| name.eq_ignore_ascii_case(b"content-digest") || name.eq_ignore_ascii_case(b"repr-digest"))
    })
}

/// [`finish_unencoded`] for an answer of a type worth coding that a line of its own keeps as it is.
fn finish_blocked(mut res: Response, blocker: Blocker, pending: Option<&PendingMatch>) -> Response {
    if blocker.owes_vary {
        vary(res.headers_mut());
    }
    finish_unencoded(res, pending)
}

fn finish_unencoded(mut res: Response, pending: Option<&PendingMatch>) -> Response {
    if let Some(pending) = pending {
        crate::assets::finish_match(pending, &mut res, false);
    }
    res
}

pub(crate) fn weaken_etag(headers: &mut HeaderMap) {
    if let Some(tag) = headers.get(header::ETAG).and_then(|v| v.to_str().ok()).filter(|t| !t.starts_with("W/")) {
        // The encoded bytes differ from the identity ones, so the tag can only be weak.
        if let Ok(weak) = HeaderValue::try_from(format!("W/{tag}")) {
            headers.insert(header::ETAG, weak);
        }
    }
}

pub(crate) fn buffered_size(size: u64) -> bool {
    size >= MIN_SIZE
}

/// The same one-shot encoder for a new buffered response, planned or staged.
pub(crate) fn encode_now(coding: Coding, bytes: &[u8]) -> Bytes {
    Bytes::from(encode(coding, bytes, Level::Fast))
}

fn encode_buffered(
    parts: &http::response::Parts,
    bytes: &Bytes,
    accepts: Accepts,
    coding: Coding,
    repeats: usize,
) -> (Bytes, Coding) {
    let extensions = &parts.extensions;
    // A held value's stored form, only while the body is still its bytes: a handler or a
    // middleware that replaced the body keeps the extension, not the bytes it stood for.
    let stored = extensions.get::<Stored>().and_then(|Stored(held)| {
        let identity = held.identity();
        let same = identity.as_ptr() == bytes.as_ptr() && identity.len() == bytes.len();
        Precompressed::stored_held(held, accepts.stored().filter(|_| same)?)
    });
    match stored {
        Some(made) => made,
        // A kept answer's bytes in this coding are made once ([`crate::kept`]).
        None => {
            let encode = || repeated::coded(repeats, &parts.headers, bytes, coding, || encode_now(coding, bytes));
            (crate::kept::Kept::coded(extensions, bytes, coding, encode), coding)
        }
    }
}

/// An event stream, compressed one event at a time with the context kept between them, or a
/// streamed `Media`, one chunk at a time. Each is flushed, so the client can use it at once, and
/// a body that ends ends its coding too (zstd's frame, gzip's trailer), so a decoder that checks
/// for the end takes it as whole; one that fails is cut where it failed, without that end.
/// The caller has asked [`coding_blocker`].
fn stream(mut res: Response, coding: Option<Coding>, pending: Option<&PendingMatch>) -> Response {
    vary(res.headers_mut());
    // A body of stated size Corten does not hold (an app's own `Body::new`, or what the tag stage
    // read from one) goes out as a buffered one does: uncoded, with its length and its trailer
    // frames. An event stream of no stated size, or held bytes, is coded.
    let state = res.body().stream_state();
    if crate::http::transfer_coded(res.headers()) || (state == crate::body::StreamState::Sized && res.body().held().is_none()) {
        return finish_unencoded(res, pending);
    }
    let Some(coder) = coding.filter(|_| !has_digest(res.headers())).and_then(StreamCoder::new) else {
        return finish_unencoded(res, pending);
    };
    // Budget refusal leaves the stream unencoded. Once a coder is available, settle the
    // condition with that selection before wrapping or pulling the body.
    if pending.is_some_and(|pending| crate::assets::finish_match(pending, &mut res, true)) {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    parts.headers.insert(header::CONTENT_ENCODING, coder.coding().header());
    // An answer with a declared length has a tail a half-closed client is owed. Coding it takes
    // the length off, so the mark goes too: the connection could no longer tell.
    let sized = parts.headers.remove(header::CONTENT_LENGTH).is_some();
    let ends_with_client = !sized && body.is_ends_with_client();
    parts.headers.remove(header::ACCEPT_RANGES);
    weaken_etag(&mut parts.headers);
    let chunks = futures_util::stream::unfold(Some((body.into_data_stream(), coder)), |state| async move {
        let (mut data, mut coder) = state?;
        loop {
            match futures_util::StreamExt::next(&mut data).await {
                Some(Ok(chunk)) => {
                    let out = coder.event(&chunk);
                    if !out.is_empty() {
                        return Some((Ok(out), Some((data, coder))));
                    }
                }
                Some(Err(error)) => return Some((Err(error), None)),
                None => {
                    let end = coder.end();
                    return (!end.is_empty()).then_some((Ok(end), None));
                }
            }
        }
    });
    if state == crate::body::StreamState::Discarded {
        // If the outer request is HEAD, stripping this stream keeps the inner HEAD's framing.
        // For a GET borrowing that same answer, polling still finishes the empty coded member.
        return Response::from_parts(parts, Body::encoded_head(chunks));
    }
    let body = Body::from_encoded_stream(chunks, ends_with_client);
    Response::from_parts(parts, body)
}

/// One stream's coder (an event stream's, or a streamed `Media`'s): everything written so far is
/// its context, so an event like an earlier one costs only what differs. Holds its share of the
/// stream budget until dropped. The gzip writer is taken out when the stream ends
/// ([`StreamCoder::end`]), since only finishing it writes its trailer.
///
/// No brotli: WebKit (Playwright's 27.2 build on Windows, measured) dispatches a flushed brotli
/// event that decodes to more than 16 KiB only once more of the body arrives, so a stream's last
/// event before a quiet spell waits for the next one or a keepalive, whatever the encoder (Node's
/// own brotli, quality 4 or 11, did the same in the replay, though the issue once saw its 17 KB
/// event on time) and whatever empty blocks follow it. Gzip, sync-flushed, arrived at once in all
/// three of Playwright's engines at every size tried (to 200 KB), and zstd in
/// Chromium and Firefox; that WebKit build does not accept zstd, so none that does was tried
/// (`docs/design/032-stream-coding.md`).
pub(crate) enum StreamCoder {
    #[cfg(feature = "compress")]
    Zstd(zstd::zstd_safe::CCtx<'static>),
    Gzip(Option<Box<flate2::write::GzEncoder<Vec<u8>>>>),
}

impl StreamCoder {
    /// A coder for `coding` (zstd or gzip), or `None` when the stream should go out as it is:
    /// brotli (see above), or the budget is spent.
    pub(crate) fn new(coding: Coding) -> Option<StreamCoder> {
        // Made only once its share of the budget is reserved: dropping a coder gives the same share
        // back (`share` is the one source of both).
        let make: fn() -> StreamCoder = match coding {
            #[cfg(feature = "compress")]
            Coding::Zstd => || {
                use zstd::zstd_safe::CParameter;
                let mut cx = zstd::zstd_safe::CCtx::create();
                for p in [CParameter::CompressionLevel(ZSTD_LEVEL), CParameter::WindowLog(16), CParameter::HashLog(12)] {
                    cx.set_parameter(p).expect("a valid zstd parameter");
                }
                StreamCoder::Zstd(cx)
            },
            Coding::Gzip => || {
                let level = flate2::Compression::new(GZIP_STREAM_LEVEL);
                StreamCoder::Gzip(Some(Box::new(flate2::write::GzEncoder::new(Vec::new(), level))))
            },
            Coding::Brotli => return None,
        };
        reserve(&STREAM_ROOM, Self::share(coding)).then(make)
    }

    /// What a stream of `coding` reserves from the budget while it is open.
    fn share(coding: Coding) -> usize {
        match coding {
            #[cfg(feature = "compress")]
            Coding::Zstd => ZSTD_STREAM_BYTES,
            Coding::Gzip => GZIP_STREAM_BYTES,
            Coding::Brotli => 0,
        }
    }

    fn coding(&self) -> Coding {
        match self {
            #[cfg(feature = "compress")]
            StreamCoder::Zstd(_) => Coding::Zstd,
            StreamCoder::Gzip(_) => Coding::Gzip,
        }
    }

    fn cost(&self) -> usize {
        Self::share(self.coding())
    }

    /// `data` compressed and flushed, so the client can decode everything sent so far.
    pub(crate) fn event(&mut self, data: &[u8]) -> Bytes {
        match self {
            #[cfg(feature = "compress")]
            StreamCoder::Zstd(cx) => zstd_stream(cx, data, zstd::zstd_safe::zstd_sys::ZSTD_EndDirective::ZSTD_e_flush),
            StreamCoder::Gzip(writer) => {
                let writer = writer.as_mut().expect("a gzip stream is not written after it ends");
                writer.write_all(data).expect("gzip writes to memory");
                // A sync flush: everything so far decodes, and the window is kept.
                writer.flush().expect("gzip writes to memory");
                std::mem::take(writer.get_mut()).into()
            }
        }
    }

    /// What ends the stream's coding (zstd's frame end, gzip's last block and trailer), after which
    /// nothing is written: without it a decoder that checks for the end takes the body as cut short.
    pub(crate) fn end(&mut self) -> Bytes {
        match self {
            #[cfg(feature = "compress")]
            StreamCoder::Zstd(cx) => zstd_stream(cx, &[], zstd::zstd_safe::zstd_sys::ZSTD_EndDirective::ZSTD_e_end),
            StreamCoder::Gzip(writer) => {
                writer.take().map_or_else(Bytes::new, |writer| writer.finish().expect("gzip writes to memory").into())
            }
        }
    }
}

/// `data` through a zstd stream's context, then everything `directive` asks for written out.
#[cfg(feature = "compress")]
fn zstd_stream(
    cx: &mut zstd::zstd_safe::CCtx<'static>,
    data: &[u8],
    directive: zstd::zstd_safe::zstd_sys::ZSTD_EndDirective,
) -> Bytes {
    use zstd::zstd_safe::{InBuffer, OutBuffer};
    let mut out = Vec::with_capacity(zstd::zstd_safe::compress_bound(data.len()) + 32);
    let mut input = InBuffer::around(data);
    loop {
        let at = out.len();
        let mut buf = OutBuffer::around_pos(&mut out, at);
        let left = cx.compress_stream2(&mut buf, &mut input, directive).expect("zstd compresses in memory");
        if left == 0 {
            break;
        }
        out.reserve(left);
    }
    out.into()
}

/// Takes `cost` from `room` unless less than that is left.
fn reserve(room: &AtomicIsize, cost: usize) -> bool {
    let cost = cost as isize; // a share is hundreds of KiB
    let mut now = room.load(Ordering::Acquire);
    loop {
        if now < cost {
            return false;
        }
        match room.compare_exchange_weak(now, now - cost, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return true,
            Err(actual) => now = actual,
        }
    }
}

impl Drop for StreamCoder {
    fn drop(&mut self) {
        STREAM_ROOM.fetch_add(self.cost() as isize, Ordering::AcqRel);
    }
}

/// Whether an answer of `content_type` with these headers is one this module compresses, and so varies on
/// `accept-encoding`, whatever its size: a type worth compressing that does not say
/// `no-transform`. A `304` in place of such an answer sends the same `Vary` (`cache::tag`).
pub(crate) fn varies(content_type: &str, headers: &HeaderMap) -> bool {
    supports(content_type) && !forbids_transform(headers)
}

pub(crate) fn supports(content_type: &str) -> bool {
    compressible(crate::api::media_type(content_type))
}

fn forbids_transform(headers: &HeaderMap) -> bool {
    crate::cache::no_transform(headers.get_all(header::CACHE_CONTROL).iter())
}

/// What keeps an answer of a type worth coding as it is ([`coding_blocker`]).
#[derive(Clone, Copy)]
struct Blocker {
    /// It is a range alone. Its whole is coded for a client that takes it, so the part names that
    /// in its `Vary` too (RFC 9110 §15.3.7), and may not yet: [`vary`] reads what it says. An
    /// answer coded already, or that forbids a transform, never varies so.
    owes_vary: bool,
}

/// The line of an answer that keeps it as it is, held or streamed: it is coded already, forbids a
/// transform, or is a range, whose positions count the bytes of the whole as it would be sent
/// (RFC 9110 §14.4), so coding a part of it alone would make them wrong.
fn coding_blocker(headers: &HeaderMap) -> Option<Blocker> {
    let range = || Blocker { owes_vary: !headers.contains_key(header::CONTENT_ENCODING) && !forbids_transform(headers) };
    // In a small response with one line per field there's no quoted directive
    // continuing on a later line. Find the three possible blockers in one pass.
    if headers.keys_len() <= crate::response::APP_HEADERS && headers.len() == headers.keys_len() {
        let mut lines = headers.iter();
        while let Some((name, line)) = lines.next() {
            match *name {
                header::CONTENT_ENCODING => return Some(Blocker { owes_vary: false }),
                header::CACHE_CONTROL if crate::cache::no_transform(std::iter::once(line)) => {
                    return Some(Blocker { owes_vary: false });
                }
                // A static file's range says what it varies by in the line after this one.
                header::CONTENT_RANGE => {
                    let named = |(name, line): (&header::HeaderName, &HeaderValue)| {
                        *name == header::VARY && line.as_bytes() == b"accept-encoding"
                    };
                    return Some(if lines.any(named) { Blocker { owes_vary: false } } else { range() });
                }
                _ => {}
            }
        }
        return None;
    }
    if forbids_transform(headers) || headers.contains_key(header::CONTENT_ENCODING) {
        return Some(Blocker { owes_vary: false });
    }
    headers.contains_key(header::CONTENT_RANGE).then_some(Blocker { owes_vary: true })
}

/// Adds `accept-encoding` to `Vary`, so a cache keeps one copy per coding. Extend a lone
/// ordinary line in place: a repeated field needs separate storage in the header map.
pub(crate) fn vary(headers: &mut HeaderMap) {
    fn combined(line: &HeaderValue) -> Option<HeaderValue> {
        use crate::page::{VARY, VARY_COOKIE, VARY_LANGUAGE};
        if line.is_sensitive() {
            return None;
        }
        Some(match line.as_bytes() {
            b"cookie" => const { HeaderValue::from_static("cookie, accept-encoding") },
            text if text == VARY.as_bytes() => const { HeaderValue::from_static("corten, accept, accept-encoding") },
            text if text == VARY_LANGUAGE.as_bytes() => {
                const { HeaderValue::from_static("corten, accept, accept-language, accept-encoding") }
            }
            text if text == VARY_COOKIE.as_bytes() => {
                const { HeaderValue::from_static("corten, accept, cookie, accept-encoding") }
            }
            _ => return None,
        })
    }
    fn covers(line: &HeaderValue) -> bool {
        match line.as_bytes() {
            // An asset's own line can pass through middleware to the final encoder unchanged.
            b"accept-encoding" => true,
            b"cookie" => false,
            text if text == crate::page::VARY.as_bytes() || text == crate::page::VARY_LANGUAGE.as_bytes() => false,
            _ => line
                .to_str()
                .is_ok_and(|v| v.split(',').map(str::trim_ascii).any(|f| f.eq_ignore_ascii_case("accept-encoding") || f == "*")),
        }
    }
    const ENCODING: HeaderValue = HeaderValue::from_static("accept-encoding");
    // An entry reserves even for an occupied key. Use it for an ordinary answer with a spare slot;
    // on a full or large map (whose growth may hit the size limit), read existing lines first.
    if headers.keys_len() == headers.capacity() || headers.keys_len() > crate::response::APP_HEADERS {
        let values = headers.get_all(header::VARY);
        let mut lines = values.iter();
        if let Some(joined) = lines.next().and_then(combined).filter(|_| lines.next().is_none()) {
            *headers.get_mut(header::VARY).expect("the Vary line was just read") = joined;
        } else if !values.iter().any(covers) {
            headers.append(header::VARY, ENCODING);
        }
        return;
    }
    match headers.entry(header::VARY) {
        header::Entry::Vacant(entry) => {
            entry.insert(ENCODING);
        }
        header::Entry::Occupied(mut entry) => {
            if entry.get().as_bytes() == b"accept-encoding" {
                return;
            }
            if let Some(joined) = combined(entry.get()).filter(|_| entry.iter().nth(1).is_none()) {
                *entry.get_mut() = joined;
            } else if !entry.iter().any(covers) {
                entry.append(ENCODING);
            }
        }
    }
}

/// A body compressed once with brotli and gzip and sent many times: a file that never changes, at
/// [`Level::Best`], made on its first request; or JSON the app holds ([`crate::json::Raw`]), at
/// [`Level::Held`], made on its second read, so a value made for one request is never compressed
/// twice. Until they are made, the body is compressed per request as any other.
pub(crate) struct Precompressed {
    identity: Bytes,
    content_type: &'static str,
    encoded: Arc<OnceLock<[Bytes; 2]>>,
    started: AtomicBool,
    level: Level,
    reads: AtomicU32,
}

/// On a response whose body is a [`Precompressed`]'s identity bytes: [`finish`] sends the form
/// made for it instead of compressing the body again.
#[derive(Clone)]
pub(crate) struct Stored(pub Arc<Precompressed>);

impl Precompressed {
    pub fn new(identity: Bytes, content_type: &'static str) -> Self {
        Self::at(identity, content_type, Level::Best)
    }

    /// JSON the app holds and sends again.
    #[cfg(feature = "json")]
    pub fn held(identity: Bytes) -> Self {
        Self::at(identity, crate::api::JSON, Level::Held)
    }

    fn at(identity: Bytes, content_type: &'static str, level: Level) -> Self {
        let (encoded, started, reads) = (Arc::default(), AtomicBool::new(false), AtomicU32::new(0));
        Precompressed { identity, content_type, encoded, started, level, reads }
    }

    /// The bytes as they are.
    pub fn identity(&self) -> &Bytes {
        &self.identity
    }

    /// The body for this request and its coding (`None`: identity). The first request that
    /// could use a compressed form starts making them; it and any request before they are done
    /// get the identity bytes (which `apply` compresses at the fast level).
    pub fn pick(&self, headers: &HeaderMap) -> (Bytes, Option<Coding>) {
        if !self.worth_coding() {
            return (self.identity.clone(), None);
        }
        let Some(coding) = accepted(headers, &[Coding::Brotli, Coding::Gzip]) else {
            return (self.identity.clone(), None);
        };
        match self.stored(coding) {
            Some((bytes, coding)) => (bytes, Some(coding)),
            None => (self.identity.clone(), None),
        }
    }

    pub(crate) fn worth_coding(&self) -> bool {
        precompressible(crate::api::media_type(self.content_type)) && (self.identity.len() as u64) >= MIN_SIZE
    }

    /// The form made for `coding` (brotli, or gzip for anything else), or `None` until it is
    /// made; asking starts making them (a file's first time).
    pub fn stored(&self, coding: Coding) -> Option<(Bytes, Coding)> {
        self.stored_or_start(coding, || {
            let (identity, slot, level) = (self.identity.clone(), self.encoded.clone(), self.level);
            Box::new(move || make(&identity, &slot, level))
        })
    }

    /// [`Precompressed::stored`] for a held value (a second read starts making them). The job
    /// waiting its turn holds the value weakly: one the app has replaced and dropped by then is
    /// skipped, and its bytes are freed when the app drops it, not when its turn comes.
    pub fn stored_held(this: &Arc<Self>, coding: Coding) -> Option<(Bytes, Coding)> {
        this.stored_or_start(coding, || {
            let held = Arc::downgrade(this);
            Box::new(move || {
                if let Some(held) = held.upgrade() {
                    make(&held.identity, &held.encoded, held.level)
                }
            })
        })
    }

    fn stored_or_start(&self, coding: Coding, job: impl FnOnce() -> Job) -> Option<(Bytes, Coding)> {
        if let Some([br, gzip]) = self.encoded.get() {
            return Some(match coding {
                Coding::Brotli => (br.clone(), coding),
                _ => (gzip.clone(), Coding::Gzip),
            });
        }
        let wait = if self.level == Level::Held { 1 } else { 0 };
        if self.reads.fetch_add(1, Ordering::Relaxed) >= wait && !self.started.swap(true, Ordering::AcqRel) {
            let queued = match self.level {
                // Files: as many as the app has, each once.
                Level::Best => std::thread::Builder::new().spawn(job()).is_ok(),
                // Held values: as many as the app's data, so one worker, a bounded queue.
                _ => held_worker().is_some_and(|tx| tx.try_send(job()).is_ok()),
            };
            if !queued {
                // Full, or no thread to be had: a later read asks again.
                self.started.store(false, Ordering::Release);
            }
        }
        None
    }

    /// Whether making the stored forms has started (the held-JSON test that reads zstd).
    #[cfg(all(test, feature = "json", feature = "compress"))]
    pub fn started(&self) -> bool {
        self.started.load(Ordering::Acquire)
    }

    /// Waits until the compressed forms exist (tests).
    #[cfg(test)]
    pub fn wait(&self) {
        while self.encoded.get().is_none() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

type Job = Box<dyn FnOnce() + Send>;

/// Makes the stored forms of `identity` at `level` into `slot`.
fn make(identity: &Bytes, slot: &OnceLock<[Bytes; 2]>, level: Level) {
    let br = Bytes::from(encode(Coding::Brotli, identity, level));
    let gzip = Bytes::from(encode(Coding::Gzip, identity, level));
    let _ = slot.set([br, gzip]);
}

/// Held values waiting to be compressed; past this, a read leaves its value to a later one.
const HELD_QUEUE: usize = 64;

/// The one thread that compresses held values ([`Level::Held`]), in the order they were asked
/// for: a burst of documents read twice at once is compressed one at a time, not on a thread
/// each. `None` when the thread could not be started.
fn held_worker() -> Option<&'static std::sync::mpsc::SyncSender<Job>> {
    static WORKER: OnceLock<Option<std::sync::mpsc::SyncSender<Job>>> = OnceLock::new();
    WORKER
        .get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::sync_channel::<Job>(HELD_QUEUE);
            let worker = std::thread::Builder::new().name("corten-compress".into()).spawn(move || {
                for job in rx {
                    // A job that panics loses its own forms (that value is compressed per
                    // request), not the worker every later value needs.
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                }
            });
            worker.ok().map(|_| tx)
        })
        .as_ref()
}

/// Sets the headers for a body [`Precompressed::pick`] chose.
pub(crate) fn encoded_headers(headers: &mut HeaderMap, content_type: &str, coding: Option<Coding>) {
    if precompressible(crate::api::media_type(content_type)) {
        vary(headers);
    }
    if let Some(coding) = coding {
        headers.insert(header::CONTENT_ENCODING, coding.header());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        http::Request,
        router::{get, Table},
    };
    use http_body_util::BodyExt;

    /// A router whose answers are compressed as [`crate::App`] compresses them.
    #[derive(Clone)]
    struct Compressed(crate::Router);

    impl Compressed {
        async fn oneshot(self, req: Request) -> Result<Response, std::convert::Infallible> {
            let coding = negotiate(req.headers());
            let res = tower::ServiceExt::oneshot(self.0, req).await?;
            Ok(finish(res, coding, None, None, 0))
        }
    }

    fn apply(table: Table) -> Compressed {
        Compressed(crate::Router::from(table))
    }

    const HTML: (header::HeaderName, &str) = (header::CONTENT_TYPE, "text/html; charset=utf-8");

    fn accept(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::ACCEPT_ENCODING, HeaderValue::from_str(value).unwrap());
        headers
    }

    async fn exact_custom_answer(pending: bool, accept: &str) -> Response {
        use http_body::{Frame, SizeHint};
        use std::{
            convert::Infallible,
            pin::Pin,
            task::{Context, Poll},
        };

        struct Exact {
            data: Option<Bytes>,
            trailers: bool,
            pending: bool,
        }

        impl http_body::Body for Exact {
            type Data = Bytes;
            type Error = Infallible;

            fn poll_frame(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
                if self.pending {
                    return Poll::Pending;
                }
                let frame = if let Some(bytes) = self.data.take() {
                    Some(Frame::data(bytes))
                } else if std::mem::take(&mut self.trailers) {
                    let mut headers = HeaderMap::new();
                    headers.insert("x-result", HeaderValue::from_static("complete"));
                    Some(Frame::trailers(headers))
                } else {
                    None
                };
                Poll::Ready(frame.map(Ok))
            }

            fn size_hint(&self) -> SizeHint {
                SizeHint::with_exact(self.data.as_ref().map_or(0, |bytes| bytes.len() as u64))
            }
        }

        let router = apply(Table::new().route(
            "/",
            get(move || async move {
                Response::builder()
                    .header(HTML.0, HTML.1)
                    .body(Body::new(Exact { data: Some(Bytes::from_static(&[b'x'; 2048])), trailers: true, pending }))
                    .unwrap()
            }),
        ));
        let req = Request::get("/").header(header::ACCEPT_ENCODING, accept).body(Body::empty()).unwrap();
        router.oneshot(req).await.unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn compression_ownership_does_not_collect_a_pending_body_of_known_size() {
        for accept in ["identity", "gzip"] {
            let res = tokio::time::timeout(std::time::Duration::from_millis(1), exact_custom_answer(true, accept))
                .await
                .expect("the response does not wait for body data");
            assert_eq!(res.status(), StatusCode::OK);
            assert!(!res.headers().contains_key(header::CONTENT_ENCODING));
        }
    }

    #[tokio::test]
    async fn compression_ownership_keeps_trailers_on_a_ready_body_of_known_size() {
        for accept in ["identity", "gzip"] {
            let res = exact_custom_answer(false, accept).await;
            assert_eq!(res.status(), StatusCode::OK);
            let coding = res.headers().get(header::CONTENT_ENCODING).cloned();
            let mut body = res.into_body();
            let data = body.frame().await.unwrap().unwrap().into_data().unwrap();
            let trailers = body.frame().await.expect("the body retains its trailers").unwrap().into_trailers().unwrap();
            assert_eq!(trailers["x-result"], "complete");
            assert_eq!(data, &b"x".repeat(2048)[..]);
            assert!(coding.is_none());
            assert!(body.frame().await.is_none());
        }
    }

    #[tokio::test]
    async fn compression_ownership_applies_to_stream_coders_too() {
        for (content_type, media) in [("text/event-stream", false), ("text/csv", true)] {
            for transfer in [None, Some("chunked"), Some("gzip, chunked")] {
                let mut res = Response::builder().header(header::CONTENT_TYPE, content_type);
                if media {
                    res = res.extension(crate::answer::Streamed);
                }
                if let Some(transfer) = transfer {
                    res = res.header(header::TRANSFER_ENCODING, transfer);
                }
                let coded = transfer.is_some_and(|transfer| transfer != "chunked");
                let bytes =
                    if coded { Bytes::from(encode(Coding::Gzip, b"sample", Level::Fast)) } else { Bytes::from_static(b"sample") };
                let chunk = bytes.clone();
                let body = Body::from_stream(futures_util::stream::once(async move { Ok::<_, std::io::Error>(chunk) }));
                let res = finish(res.body(body).unwrap(), negotiate(&accept("gzip")), None, None, 0);
                if let Some(transfer) = transfer {
                    assert_eq!(res.headers()[header::TRANSFER_ENCODING], transfer);
                }
                if coded {
                    assert!(!res.headers().contains_key(header::CONTENT_ENCODING));
                    assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), bytes);
                } else {
                    // Bare `chunked` only frames the stream: a content coding goes inside it.
                    assert_eq!(res.headers()[header::CONTENT_ENCODING], "gzip", "{content_type}, {transfer:?}");
                }
            }
        }
    }

    #[cfg(feature = "compress")] // negotiates zstd
    #[test]
    fn negotiation_follows_q_values_then_server_preference() {
        let all = [Coding::Zstd, Coding::Brotli, Coding::Gzip];
        assert_eq!(accepted(&accept("gzip, deflate, br, zstd"), &all), Some(Coding::Zstd));
        assert_eq!(accepted(&accept("gzip, deflate, br"), &all), Some(Coding::Brotli));
        assert_eq!(accepted(&accept("gzip;q=1, br;q=0.5"), &all), Some(Coding::Gzip));
        assert_eq!(accepted(&accept("zstd;q=0, gzip"), &all), Some(Coding::Gzip));
        assert_eq!(accepted(&accept("identity"), &all), None);
        assert_eq!(accepted(&accept("GZIP, Br;Q=0.5"), &all), Some(Coding::Gzip), "names are case-insensitive");
        assert_eq!(accepted(&HeaderMap::new(), &all), None);
        assert_eq!(accepted(&accept("zstd, gzip"), &[Coding::Brotli, Coding::Gzip]), Some(Coding::Gzip));
    }

    /// A browser's line is found in a list, not parsed ([`BROWSER_LINES`]): each is read as the
    /// parser reads it, weights included, alone and beside a second line that has weights. Each
    /// build has its own list, so this runs with and without zstd.
    #[test]
    fn a_browsers_line_is_read_as_the_parser_reads_it() {
        let read = |headers: &HeaderMap| {
            let mut read = Vec::new();
            each_accepted(headers, |q, coding| read.push((q, coding)));
            read
        };
        for (line, _) in BROWSER_LINES {
            let text = std::str::from_utf8(line).unwrap();
            let mut parsed = Vec::new();
            each_listed(line, |q, coding| parsed.push((q, coding)));
            assert!(!parsed.is_empty(), "{text}");
            assert_eq!(read(&accept(text)), parsed, "{text}");
            // In another case the line is not in the list, so it is parsed.
            let upper = text.to_uppercase();
            assert_eq!(read(&accept(&upper)), parsed, "{text}");
            let second = |mut headers: HeaderMap| {
                headers.append(header::ACCEPT_ENCODING, HeaderValue::from_static("zstd;q=0.5, br;q=0.25"));
                headers
            };
            assert_eq!(read(&second(accept(text))), read(&second(accept(&upper))), "{text}");
            assert_eq!(negotiate(&second(accept(text))), negotiate(&second(accept(&upper))), "{text}");
        }
    }

    #[test]
    fn cookie_and_encoding_share_a_line_only_for_the_plain_cookie_value() {
        let mut headers = HeaderMap::new();
        headers.insert(header::VARY, HeaderValue::from_static("cookie"));
        vary(&mut headers);
        vary(&mut headers);
        assert_eq!(headers.get_all(header::VARY).iter().count(), 1);
        assert_eq!(headers[header::VARY], "cookie, accept-encoding");

        for tail in ["X-Tenant", "*", "Accept-Encoding"] {
            headers.insert(header::VARY, HeaderValue::from_static("cookie"));
            headers.append(header::VARY, HeaderValue::from_static(tail));
            vary(&mut headers);
            let lines: Vec<_> = headers.get_all(header::VARY).iter().map(|v| v.as_bytes()).collect();
            let mut expected = vec![b"cookie".as_slice(), tail.as_bytes()];
            if tail == "X-Tenant" {
                expected.push(b"accept-encoding");
            }
            assert_eq!(lines, expected);
        }

        for full in [false, true] {
            let mut headers = HeaderMap::with_capacity(4);
            let mut sensitive = HeaderValue::from_static("cookie");
            sensitive.set_sensitive(true);
            headers.insert(header::VARY, sensitive);
            if full {
                let capacity = headers.capacity();
                for n in headers.keys_len()..capacity {
                    headers.insert(header::HeaderName::try_from(format!("x-{n}")).unwrap(), HeaderValue::from_static(""));
                }
                assert_eq!(headers.keys_len(), capacity);
            } else {
                assert!(headers.keys_len() < headers.capacity());
            }
            vary(&mut headers);
            let mut lines = headers.get_all(header::VARY).iter();
            let first = lines.next().unwrap();
            assert_eq!(first, "cookie", "full={full}");
            assert!(first.is_sensitive(), "full={full}");
            assert_eq!(lines.next().unwrap(), "accept-encoding", "full={full}");
            assert!(lines.next().is_none(), "full={full}");
        }
    }

    #[test]
    fn a_trailing_cookie_line_never_replaces_an_earlier_vary_field() {
        for prefix in [crate::page::VARY.as_bytes(), b"X-Tenant", b"cookie", b"opaque-\xff", b"X-Tenant, ACCEPT-Encoding", b"*"] {
            let mut headers = HeaderMap::new();
            headers.append(header::VARY, HeaderValue::from_bytes(prefix).unwrap());
            headers.append(header::VARY, HeaderValue::from_static("cookie"));
            vary(&mut headers);
            vary(&mut headers);
            let mut lines = headers.get_all(header::VARY).iter().map(|v| v.as_bytes());
            assert_eq!(lines.next(), Some(prefix));
            assert_eq!(lines.next(), Some(b"cookie".as_slice()));
            if prefix != b"X-Tenant, ACCEPT-Encoding" && prefix != b"*" {
                assert_eq!(lines.next(), Some(b"accept-encoding".as_slice()));
            }
            assert_eq!(lines.next(), None);
        }
    }

    /// The lines the stages compare whole say what the search finds in them, so comparing them
    /// changes no answer.
    #[test]
    fn the_lines_compared_whole_say_what_a_search_of_them_finds() {
        for kind in [crate::response::TEXT, crate::api::JSON, "application/json; charset=utf-8", "application/jsonx"] {
            let value = HeaderValue::from_static(kind);
            assert_eq!(response_type(&value), crate::api::media_type(kind));
        }
        let default = crate::cache::PRIVATE;
        assert!(!default.to_str().unwrap().contains("no-transform"));
        assert!(!crate::cache::no_transform(std::iter::once(&default)));
    }

    #[tokio::test]
    async fn scope_defaults_block_buffered_coding_as_the_final_headers_do() {
        const NO_TRANSFORM: (header::HeaderName, &str) = (header::CACHE_CONTROL, "no-transform");
        const CACHEABLE: (header::HeaderName, &str) = (header::CACHE_CONTROL, "public, max-age=60");
        let accepts = negotiate(&accept("gzip"));
        let original = Bytes::from_static(&[b'x'; 2048]);
        for (case, defaults, blocked) in [
            ("no blocker", &[][..], false),
            ("no-transform", &[NO_TRANSFORM], true),
            ("content-encoding", &[(header::CONTENT_ENCODING, "identity")], true),
            ("content-range", &[(header::CONTENT_RANGE, "bytes 0-2047/4096")], true),
            ("no-transform first", &[NO_TRANSFORM, CACHEABLE], true),
            ("no-transform second", &[CACHEABLE, NO_TRANSFORM], true),
        ] {
            let mut lines = HeaderMap::new();
            for (name, value) in defaults {
                lines.append(name.clone(), HeaderValue::from_static(value));
            }
            let finish_with = |given| {
                let mut res = Response::new(Body::from(original.clone()));
                res.headers_mut().insert(HTML.0, HeaderValue::from_static(HTML.1));
                for (name, value) in &lines {
                    res.headers_mut().append(name.clone(), value.clone());
                }
                finish(res, accepts, None, given, 0)
            };
            let ordered = |headers: &HeaderMap| {
                headers
                    .iter()
                    .map(|(name, value)| {
                        let value = if *name == header::DATE { HeaderValue::from_static("masked") } else { value.clone() };
                        (name.clone(), value)
                    })
                    .collect::<Vec<_>>()
            };
            let given = BesideCoding::of(&lines);
            let (fast, fast_body) = finish_with(Some(given)).into_parts();
            let (searched, searched_body) = finish_with(None).into_parts();
            assert_eq!(fast.status, searched.status, "{case}: status");
            assert_eq!(ordered(&fast.headers), ordered(&searched.headers), "{case}: headers");
            let body = fast_body.collect().await.unwrap().to_bytes();
            assert_eq!(body, searched_body.collect().await.unwrap().to_bytes(), "{case}: body");
            assert_eq!(given.0.is_some(), blocked, "{case}: scope proof");
            if blocked {
                assert_eq!(body, original, "{case}: unencoded body");
            } else {
                assert_eq!(fast.headers[header::CONTENT_ENCODING], "gzip", "{case}");
            }
        }
    }

    /// A scope's answer replaces the search of the final headers, so the two are never both
    /// consulted: where they disagree, the answer given decides.
    #[test]
    fn a_given_scope_answer_decides_buffered_coding_in_place_of_the_final_headers() {
        let accepts = negotiate(&accept("gzip"));
        let finish_with = |no_transform: bool, given| {
            let mut res = Response::new(Body::from(Bytes::from_static(&[b'x'; 2048])));
            res.headers_mut().insert(HTML.0, HeaderValue::from_static(HTML.1));
            if no_transform {
                res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-transform"));
            }
            finish(res, accepts, None, given, 0)
        };
        let blocked = finish_with(false, Some(BesideCoding(Some(Blocker { owes_vary: false }))));
        assert!(!blocked.headers().contains_key(header::CONTENT_ENCODING), "a blocked answer given is kept");
        let allowed = finish_with(true, Some(BesideCoding(None)));
        assert_eq!(allowed.headers()[header::CONTENT_ENCODING], "gzip", "an allowed answer given is not searched again");
        let searched = finish_with(true, None);
        assert!(!searched.headers().contains_key(header::CONTENT_ENCODING), "without one, the final headers decide");
        let mut transferred = Response::new(Body::from(Bytes::from_static(&[b'x'; 2048])));
        transferred.headers_mut().insert(HTML.0, HeaderValue::from_static(HTML.1));
        transferred.headers_mut().insert(header::TRANSFER_ENCODING, HeaderValue::from_static("gzip, chunked"));
        let transferred = finish(transferred, accepts, None, Some(BesideCoding(None)), 0);
        assert_eq!(transferred.headers()[header::TRANSFER_ENCODING], "gzip, chunked");
        assert!(!transferred.headers().contains_key(header::CONTENT_ENCODING));
        // Bare `chunked` is framing, not a transformation: the body is compressed inside it.
        let mut chunked = Response::new(Body::from(Bytes::from_static(&[b'x'; 2048])));
        chunked.headers_mut().insert(HTML.0, HeaderValue::from_static(HTML.1));
        chunked.headers_mut().insert(header::TRANSFER_ENCODING, HeaderValue::from_static("chunked"));
        let chunked = finish(chunked, accepts, None, Some(BesideCoding(None)), 0);
        assert_eq!(chunked.headers()[header::TRANSFER_ENCODING], "chunked");
        assert_eq!(chunked.headers()[header::CONTENT_ENCODING], "gzip");
    }

    #[test]
    fn only_a_transfer_coding_other_than_chunked_transforms_the_bytes() {
        for (lines, coded) in [
            (&[][..], false),
            (&["chunked"][..], false),
            (&["Chunked"][..], false),
            (&[" chunked ,"][..], false),
            (&["chunked", "chunked"][..], false),
            (&["gzip, chunked"][..], true),
            (&["gzip", "chunked"][..], true),
            (&["chunked, br"][..], true),
            (&["x-custom"][..], true),
            (&["CHUNKED", " , chunked"][..], false),
            (&["chunked;"][..], true),
            (&["\"chunked\""][..], true),
            // A quote that never closes hides what it holds: the line counts as coded.
            (&["gzip; note=\"unfinished, chunked"][..], true),
            (&["chunked", "gzip; note=\"unfinished, chunked"][..], true),
            (&["x; note=\"unfinished, chunked", "chunked"][..], true),
            // A comma inside a closed quote is not a separator.
            (&["x; note=\"a, chunked\", chunked"][..], true),
            (&["chunked", "Chunked, x; note=\"a, b\""][..], true),
        ] {
            let mut headers = HeaderMap::new();
            for line in lines {
                headers.append(header::TRANSFER_ENCODING, HeaderValue::from_static(line));
            }
            assert_eq!(crate::http::transfer_coded(&headers), coded, "{lines:?}");
        }
    }

    #[test]
    fn vary_preserves_order_and_reads_all_lines_on_both_paths() {
        use crate::page::{VARY, VARY_LANGUAGE};
        let upper_page = VARY.to_uppercase();
        let upper_language = VARY_LANGUAGE.to_uppercase();
        // The uppercase page lines bypass the whole-line comparison but still do not cover encoding.
        let cases: &[(&[&str], &[&str])] = &[
            (&[], &["accept-encoding"]),
            (&["accept"], &["accept", "accept-encoding"]),
            (&["cookie"], &["cookie, accept-encoding"]),
            (&["Cookie"], &["Cookie", "accept-encoding"]),
            (&["cookie", "origin"], &["cookie", "origin", "accept-encoding"]),
            (&["origin", "cookie"], &["origin", "cookie", "accept-encoding"]),
            // Uppercase bypasses the literal-cookie scan shortcut but does not cover encoding.
            (&["origin", "Cookie"], &["origin", "Cookie", "accept-encoding"]),
            (&["accept", "origin, ACCEPT-ENCODING"], &["accept", "origin, ACCEPT-ENCODING"]),
            (&["accept", "*"], &["accept", "*"]),
            (&[VARY], &["corten, accept, accept-encoding"]),
            (&[VARY_LANGUAGE], &["corten, accept, accept-language, accept-encoding"]),
            (&[crate::page::VARY_COOKIE], &["corten, accept, cookie, accept-encoding"]),
            (&[&upper_page], &[&upper_page, "accept-encoding"]),
            (&[&upper_language], &[&upper_language, "accept-encoding"]),
        ];
        for full in [true, false] {
            for &(before, expected) in cases {
                let mut headers = HeaderMap::with_capacity(4);
                for line in before {
                    headers.append(header::VARY, HeaderValue::from_str(line).unwrap());
                }
                let capacity = headers.capacity();
                if full {
                    for n in headers.keys_len()..capacity {
                        headers.insert(header::HeaderName::try_from(format!("x-{n}")).unwrap(), HeaderValue::from_static(""));
                    }
                    assert_eq!(headers.keys_len(), capacity);
                } else {
                    assert!(headers.keys_len() < capacity && headers.keys_len() <= crate::response::APP_HEADERS);
                }
                vary(&mut headers);
                let lines: Vec<_> = headers.get_all(header::VARY).iter().map(|v| v.to_str().unwrap()).collect();
                assert_eq!(lines, expected, "full={full}, before={before:?}");
                // A map-level append can grow the map; a replacement or no-op must not.
                if !full || before.len() == expected.len() {
                    assert_eq!(headers.capacity(), capacity, "full={full}, before={before:?}");
                }
            }
        }
    }

    #[test]
    fn vary_keeps_an_existing_encoding_field_or_wildcard() {
        for line in ["accept-encoding", "Accept-Encoding", "User-Agent, Accept-Encoding", " * "] {
            let mut headers = HeaderMap::new();
            headers.append(header::VARY, HeaderValue::from_static("origin"));
            headers.append(header::VARY, HeaderValue::from_static(line));
            let original = headers.clone();
            vary(&mut headers);
            assert_eq!(headers, original);
        }
    }

    #[test]
    fn negotiation_ignores_invalid_weights() {
        let all = [
            #[cfg(feature = "compress")]
            Coding::Zstd,
            Coding::Brotli,
            Coding::Gzip,
        ];
        for weight in ["nan", "NaN", "inf", "infinity", "1.5", "-0", "1.0001", "0.1234", "", ".5", "+0.5", "1e0", "00", "1.001"] {
            let header = format!("zstd;q={weight}, gzip;q=0.001");
            assert_eq!(accepted(&accept(&header), &all), Some(Coding::Gzip), "{header}");
            assert_eq!(negotiate(&accept(&header)).streamed(), Some(Coding::Gzip), "{header}");
        }
    }

    #[cfg(feature = "compress")] // negotiates zstd
    #[test]
    fn negotiation_skips_a_coding_with_a_malformed_or_duplicate_weight() {
        let all = [Coding::Zstd, Coding::Brotli, Coding::Gzip];
        for params in ["q =0", "Q\t=0", "q= 0", "q", "\u{00a0}q=0", "q=1;q =0", "q=1;Q=0"] {
            let header = format!("zstd;{params}, gzip;q=0.5");
            let mut headers = HeaderMap::new();
            headers.insert(header::ACCEPT_ENCODING, HeaderValue::from_bytes(header.as_bytes()).unwrap());
            assert_eq!(accepted(&headers, &all), Some(Coding::Gzip), "{header}");
            assert_eq!(negotiate(&headers).streamed(), Some(Coding::Gzip), "{header}");
        }
        let mut headers = HeaderMap::new();
        headers.insert(header::ACCEPT_ENCODING, HeaderValue::from_bytes(b"zstd;\xa0q=0, gzip;q=0.5").unwrap());
        assert_eq!(accepted(&headers, &all), Some(Coding::Gzip));
        assert_eq!(negotiate(&headers).streamed(), Some(Coding::Gzip));
        for header in ["zstd;Q=0.5, gzip;q=0.4", "zstd \t; \tQ=0.5 , gzip;q=0.4"] {
            assert_eq!(accepted(&accept(header), &all), Some(Coding::Zstd), "{header}");
            assert_eq!(negotiate(&accept(header)).streamed(), Some(Coding::Zstd), "{header}");
        }
    }

    #[cfg(feature = "compress")] // negotiates zstd
    #[test]
    fn negotiation_ignores_weight_like_text_in_quoted_coding_parameters() {
        let all = [Coding::Zstd, Coding::Brotli, Coding::Gzip];
        for header in [
            r#"zstd;q=0.8;note="a;q=0;b", gzip;q=0.5"#,
            r#"zstd;note="a\";q=0;b";q=0.8, gzip;q=0.5"#,
            r#"zstd;note="a\\";q=0.8, gzip;q=0.5"#,
        ] {
            let headers = accept(header);
            assert_eq!(accepted(&headers, &all), Some(Coding::Zstd), "{header}");
            assert_eq!(negotiate(&headers).streamed(), Some(Coding::Zstd), "{header}");
        }
    }

    #[cfg(feature = "compress")] // negotiates zstd
    #[test]
    fn negotiation_reads_weights_after_a_quoted_comma_in_coding_parameters() {
        let all = [Coding::Zstd, Coding::Brotli, Coding::Gzip];
        for (header, expected) in [
            (r#"zstd;note="a,b";q=0.8, gzip;q=0.9"#, Coding::Gzip),
            (r#"zstd;note="a,b";q=0.8, gzip;q=0.5"#, Coding::Zstd),
            (r#"zstd;q=0.8;note="a,b";q=0.9, gzip;q=0.5"#, Coding::Gzip),
            (r#"zstd;note="a\",b";q=0.4, gzip;q=0.5"#, Coding::Gzip),
            (r#"zstd;note="a,\\";q=0, gzip;q=0.5"#, Coding::Gzip),
        ] {
            let headers = accept(header);
            assert_eq!(accepted(&headers, &all), Some(expected), "{header}");
            assert_eq!(negotiate(&headers).streamed(), Some(expected), "{header}");
        }
    }

    #[test]
    fn negotiation_skips_a_coding_with_an_unterminated_quoted_parameter() {
        let all = [
            #[cfg(feature = "compress")]
            Coding::Zstd,
            Coding::Brotli,
            Coding::Gzip,
        ];
        for (header, expected) in [
            (r#"zstd;note="oops"#, None),
            (r#"zstd;note="oops\"#, None),
            (r#"zstd;q=0;note="oops, gzip"#, Some(Coding::Gzip)),
            (r#"zstd;note="oops, gzip;q=0.5"#, Some(Coding::Gzip)),
            (r#"zstd;note="a,br;q=1,b";other="oops, gzip;q=0.5"#, Some(Coding::Gzip)),
            (r#"gzip;q=0.5, zstd;note="oops\"#, Some(Coding::Gzip)),
        ] {
            let headers = accept(header);
            assert_eq!(accepted(&headers, &all), expected, "{header}");
            assert_eq!(negotiate(&headers).streamed(), expected, "{header}");
        }
    }

    fn app() -> Compressed {
        let page = "<p>corten</p>".repeat(200);
        apply(
            Table::new()
                .route("/page", get(move || async move { ([HTML], page) }))
                .route("/long", get(|| async { ([HTML], long_page()) }))
                .route("/small", get(|| async { ([HTML], "<p>small</p>") }))
                .route("/png", get(|| async { ([(header::CONTENT_TYPE, "image/png")], vec![0u8; 4096]) }))
                .route("/relay", get(|| async { relayed("text/html; charset=utf-8", Body::from("<p>corten</p>".repeat(200))) }))
                .route(
                    "/relay-live",
                    get(|| async {
                        let events = futures_util::stream::iter(
                            [redraw(1), redraw(2)].map(|e| Ok::<_, std::convert::Infallible>(Bytes::from(e))),
                        );
                        relayed("text/event-stream", Body::from_stream(events))
                    }),
                ),
        )
    }

    /// A held JSON document (`Raw`) read again is sent in the form made for it once, and only in a
    /// coding the request accepts; one read once is never compressed off the request.
    #[cfg(feature = "compress")] // negotiates zstd
    #[cfg(feature = "json")]
    #[tokio::test]
    async fn a_held_document_is_compressed_once_and_sent_as_made() {
        let text: String =
            format!("[{}]", (0..300).map(|i| format!(r#"{{"id":{i},"name":"row {i}"}}"#)).collect::<Vec<_>>().join(","));
        let raw = crate::json::Raw::new(text.clone()).unwrap();
        let held = raw.clone();
        let app = apply(Table::new().route("/doc", get(move || std::future::ready(crate::Json(held.clone())))));
        let read = |encoding: &'static str| {
            let app = app.clone();
            async move {
                let req = Request::get("/doc").header("accept-encoding", encoding).body(Body::empty()).unwrap();
                let (parts, body) = app.oneshot(req).await.unwrap().into_parts();
                (parts.headers, body.collect().await.unwrap().to_bytes().to_vec())
            }
        };
        let chrome = "gzip, deflate, br, zstd";
        // The first read is compressed now, as any answer, and starts nothing.
        let (headers, _) = read(chrome).await;
        assert_eq!(headers[header::CONTENT_ENCODING], "zstd");
        assert!(!raw.stored_started());
        // The second starts making the stored forms; until they exist, it is compressed now too.
        let (headers, _) = read(chrome).await;
        assert_eq!(headers[header::CONTENT_ENCODING], "zstd");
        raw.wait_stored();
        // Then a client that takes brotli gets the stored brotli, decoding to the document.
        let (headers, body) = read(chrome).await;
        assert_eq!(headers[header::CONTENT_ENCODING], "br");
        assert_eq!(headers[header::VARY], "accept-encoding");
        // The identity length is gone; a length the stack sets is the stored form's.
        if let Some(length) = headers.get(header::CONTENT_LENGTH) {
            assert_eq!(length.to_str().unwrap(), body.len().to_string());
        }
        let mut decoder = brotli::DecompressorWriter::new(Vec::new(), 4096);
        decoder.write_all(&body).unwrap();
        assert_eq!(decoder.into_inner().unwrap(), text.as_bytes());
        // gzip for one that takes only gzip; one that takes only zstd gets it made now.
        let (headers, body) = read("gzip").await;
        assert_eq!(headers[header::CONTENT_ENCODING], "gzip");
        let mut out = String::new();
        std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&body[..]), &mut out).unwrap();
        assert_eq!(out, text);
        let (headers, _) = read("zstd").await;
        assert_eq!(headers[header::CONTENT_ENCODING], "zstd");
        let (headers, body) = read("identity").await;
        assert!(!headers.contains_key(header::CONTENT_ENCODING));
        assert_eq!(body, text.as_bytes());
        // A client that ranks zstd above the stored codings gets zstd, made now.
        let (headers, _) = read("zstd, gzip;q=0.1").await;
        assert_eq!(headers[header::CONTENT_ENCODING], "zstd");
        assert_eq!(read("zstd;q=0.5, br;q=0.5").await.0[header::CONTENT_ENCODING], "br");
    }

    /// A job that panics costs its own value's forms, not the worker: the next held value read
    /// twice is still compressed.
    #[cfg(feature = "json")]
    #[test]
    fn a_job_that_panics_leaves_the_worker_for_the_next() {
        held_worker().unwrap().send(Box::new(|| panic!("corten test: a compression job that fails"))).unwrap();
        let held = Arc::new(Precompressed::held(Bytes::from(format!("[{}]", "1,".repeat(2000) + "1"))));
        assert!(Precompressed::stored_held(&held, Coding::Brotli).is_none());
        assert!(Precompressed::stored_held(&held, Coding::Brotli).is_none());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while Precompressed::stored_held(&held, Coding::Gzip).is_none() {
            assert!(std::time::Instant::now() < deadline, "the worker did not compress the value after a job panicked");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// A handler or a middleware that replaces a held value's body keeps the extension, not the
    /// bytes: what goes out is the new body, compressed now, never the stored form of the old one.
    #[cfg(feature = "json")]
    #[tokio::test]
    async fn a_replaced_body_is_never_sent_as_the_stored_form_of_the_one_it_replaced() {
        let row = |i: usize| format!(r#"{{"id":{i},"name":"row {i}"}}"#);
        let held = format!("[{}]", (0..300).map(row).collect::<Vec<_>>().join(","));
        let other = format!("[{}]", (300..600).map(row).collect::<Vec<_>>().join(","));
        let raw = crate::json::Raw::new(held).unwrap();
        let (doc, replaced, replacement) = (raw.clone(), raw.clone(), other.clone());
        let app = apply(Table::new().route("/doc", get(move || std::future::ready(crate::Json(doc.clone())))).route(
            "/replaced",
            get(move || {
                let mut res = crate::JsonResponse::from(crate::Json(replaced.clone()));
                *res.body_mut() = Body::from(replacement.clone());
                std::future::ready(res)
            }),
        ));
        let read = |uri: &'static str| {
            let app = app.clone();
            async move {
                let req = Request::get(uri).header("accept-encoding", "br").body(Body::empty()).unwrap();
                let (parts, body) = app.oneshot(req).await.unwrap().into_parts();
                (parts.headers, body.collect().await.unwrap().to_bytes().to_vec())
            }
        };
        // The held value's stored forms exist...
        read("/doc").await;
        read("/doc").await;
        raw.wait_stored();
        assert_eq!(read("/doc").await.0[header::CONTENT_ENCODING], "br");
        // ...and a response that carries it with another body sends that body.
        let (headers, body) = read("/replaced").await;
        assert_eq!(headers[header::CONTENT_ENCODING], "br");
        let mut decoder = brotli::DecompressorWriter::new(Vec::new(), 4096);
        decoder.write_all(&body).unwrap();
        assert_eq!(decoder.into_inner().unwrap(), other.as_bytes());
    }

    #[cfg(feature = "compress")] // negotiates zstd
    #[test]
    fn one_pass_finds_the_coding_for_now_and_for_a_stored_form() {
        let at = |value: &str| {
            let a = negotiate(&accept(value));
            (a.now(GZIP_FIRST_MAX), a.stored())
        };
        assert_eq!(at("gzip, deflate, br, zstd"), (Some(Coding::Zstd), Some(Coding::Brotli)));
        // Per request gzip 1 was smaller than brotli 1 on most bodies measured up to 16 KiB, so
        // there it takes a tie, wherever the client lists it; a stored form is brotli 11 or 9
        // (docs/design/082-request-gzip-first.md).
        assert_eq!(at("gzip, deflate, br"), (Some(Coding::Gzip), Some(Coding::Brotli)));
        assert_eq!(at("gzip, br"), (Some(Coding::Gzip), Some(Coding::Brotli)));
        assert_eq!(at("br,gzip"), (Some(Coding::Gzip), Some(Coding::Brotli)), "as CloudFront sends it");
        assert_eq!(at("br;q=0.5, gzip;q=0.5"), (Some(Coding::Gzip), Some(Coding::Brotli)));
        assert_eq!(at("gzip, br, zstd;q=0.5"), (Some(Coding::Gzip), Some(Coding::Brotli)));
        // The client's ranking comes first, and a client that takes one of the two gets that one.
        assert_eq!(at("br, gzip;q=0.9"), (Some(Coding::Brotli), Some(Coding::Brotli)));
        assert_eq!(at("gzip, br, zstd;q=1"), (Some(Coding::Zstd), Some(Coding::Brotli)));
        assert_eq!(at("br"), (Some(Coding::Brotli), Some(Coding::Brotli)));
        assert_eq!(at("gzip"), (Some(Coding::Gzip), Some(Coding::Gzip)));
        assert_eq!(at("zstd"), (Some(Coding::Zstd), None));
        assert_eq!(at("zstd, gzip"), (Some(Coding::Zstd), Some(Coding::Gzip)));
        assert_eq!(at("br;q=0.5, gzip"), (Some(Coding::Gzip), Some(Coding::Gzip)));
        assert_eq!(at("identity"), (None, None));
        assert_eq!(at("br;q=0, gzip;level=1;q=0.9 , zstd ; q=0.1"), (Some(Coding::Gzip), Some(Coding::Gzip)));
        assert_eq!(at("ZSTD;Q=0.2, Br;q=0.2"), (Some(Coding::Zstd), Some(Coding::Brotli)));
        assert_eq!(at("br;q=0.5, X-GZIP"), (Some(Coding::Gzip), Some(Coding::Gzip)), "gzip's old name, RFC 9110 8.4.1.3");
        assert_eq!(at("x-gzip;q=bad, br;q=0"), (None, None), "an invalid weight skips that coding");
        assert_eq!(negotiate(&HeaderMap::new()), Accepts::default());
    }

    /// The smallest body worth compressing is [`MIN_SIZE`] itself, held or streamed at a stated size.
    #[test]
    fn a_body_is_compressed_from_the_smallest_size_worth_it() {
        for (size, coded) in [(MIN_SIZE - 1, false), (MIN_SIZE, true)] {
            assert_eq!(buffered_size(size), coded, "{size}");
            let chunks = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from(vec![b'a'; size as usize]))]);
            let media = crate::response::IntoResponse::into_response(crate::Media::stream_sized("text/csv", size, chunks));
            let res = finish(media, negotiate(&accept("gzip")), None, None, 0);
            assert_eq!(res.headers().contains_key(header::CONTENT_ENCODING), coded, "a stream of {size}");
        }
    }

    /// A compressed answer offers no ranges: they would be of bytes made for this request.
    #[test]
    fn a_compressed_answer_offers_no_ranges() {
        let held = || Body::from(vec![b'a'; 2048]);
        let chunks = futures_util::stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(b"data: 1\n\n"))]);
        for (kind, body) in [("text/plain", held()), ("text/event-stream", Body::from_stream(chunks))] {
            let mut res = Response::new(body);
            res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
            res.headers_mut().insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
            let res = finish(res, negotiate(&accept("gzip")), None, None, 0);
            assert!(res.headers().contains_key(header::CONTENT_ENCODING), "{kind}");
            assert!(!res.headers().contains_key(header::ACCEPT_RANGES), "{kind}");
        }
    }

    /// What keeps a buffered answer as it is does so beside a repeated header too, which is read
    /// another way than a response with one line of each.
    #[test]
    fn an_answer_with_a_repeated_header_keeps_what_forbids_compressing_it() {
        for (name, value) in [
            (header::CONTENT_RANGE, "bytes 0-1/2"),
            (header::CONTENT_ENCODING, "br"),
            (header::CACHE_CONTROL, "public, no-transform"),
        ] {
            let mut headers = HeaderMap::new();
            for cookie in ["a=1", "b=2"] {
                headers.append(header::SET_COOKIE, HeaderValue::from_static(cookie));
            }
            assert!(coding_blocker(&headers).is_none());
            headers.insert(&name, HeaderValue::from_static(value));
            assert!(coding_blocker(&headers).is_some(), "{name}");
        }
    }

    /// A range names the coding its whole varies by once, whatever its `Vary` said before. One that
    /// is coded already or forbids a transform names nothing, since its whole would not either.
    #[test]
    fn a_range_varies_as_its_whole_does() {
        let range = (header::CONTENT_RANGE, "bytes 0-3/9");
        let sent = |lines: &[(header::HeaderName, &'static str)], repeated: bool| {
            let mut res = Response::new(Body::from("part"));
            res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
            for cookie in ["a=1", "b=2"].into_iter().filter(|_| repeated) {
                res.headers_mut().append(header::SET_COOKIE, HeaderValue::from_static(cookie));
            }
            for (name, line) in lines {
                res.headers_mut().insert(name, HeaderValue::from_static(line));
            }
            let res = finish(res, negotiate(&accept("gzip")), None, None, 0);
            res.headers().get_all(header::VARY).iter().map(|line| line.to_str().unwrap().to_owned()).collect::<Vec<_>>()
        };
        for repeated in [false, true] {
            for (had, varies) in [
                ("accept-encoding", &["accept-encoding"][..]),
                ("Accept-Encoding", &["Accept-Encoding"]),
                ("cookie", &["cookie, accept-encoding"]),
                ("origin", &["origin", "accept-encoding"]),
                ("*", &["*"]),
            ] {
                let had = (header::VARY, had);
                assert_eq!(sent(&[range.clone(), had.clone()], repeated), varies, "{had:?}, {repeated}");
                assert_eq!(sent(&[had.clone(), range.clone()], repeated), varies, "{had:?} first, {repeated}");
            }
            for other in [(header::CONTENT_ENCODING, "br"), (header::CACHE_CONTROL, "public, no-transform")] {
                assert!(sent(&[range.clone(), other.clone()], repeated).is_empty(), "{other:?}, {repeated}");
                assert!(sent(&[other.clone(), range.clone()], repeated).is_empty(), "{other:?} first, {repeated}");
            }
        }
    }

    /// Text and the structured types an app sends compress; a type that is already compressed, or
    /// that Corten does not know, is sent as it is.
    #[test]
    fn every_text_and_structured_type_is_compressed_and_no_other() {
        for essence in [
            "text/html",
            "text/css",
            "text/javascript",
            "text/vtt",
            "application/json",
            "application/problem+json",
            "application/javascript",
            "application/manifest+json",
            "application/xml",
            "application/wasm",
            "image/svg+xml",
        ] {
            assert!(compressible(essence) && precompressible(essence), "{essence}");
        }
        assert!(compressible("text/event-stream") && !precompressible("text/event-stream"), "a chunk at a time only");
        for essence in ["", "image/png", "image/avif", "font/woff2", "video/mp4", "application/zip", "application/octet-stream"] {
            assert!(!compressible(essence), "{essence}");
        }
    }

    /// Past 16 KiB a body compressed per request takes brotli on a tie, as before gzip went
    /// first; the client's ranking still comes first, and zstd still leads.
    #[test]
    fn past_16_kib_brotli_takes_the_tie_again() {
        let now = |value: &str, len: usize| negotiate(&accept(value)).now(len);
        for value in ["gzip, deflate, br", "br,gzip", "br;q=0.5, gzip;q=0.5"] {
            assert_eq!(now(value, 1024), Some(Coding::Gzip), "{value}");
            assert_eq!(now(value, 16 << 10), Some(Coding::Gzip), "{value}");
            assert_eq!(now(value, (16 << 10) + 1), Some(Coding::Brotli), "{value}");
            assert_eq!(now(value, 1 << 20), Some(Coding::Brotli), "{value}");
        }
        assert_eq!(now("gzip, br;q=0.5", 1 << 20), Some(Coding::Gzip));
        assert_eq!(now("gzip", 1 << 20), Some(Coding::Gzip));
        #[cfg(feature = "compress")]
        assert_eq!(now("gzip, deflate, br, zstd", 1 << 20), Some(Coding::Zstd));
        // Without zstd (`compress-rust` alone) a browser's line is a tie of the two.
        #[cfg(not(feature = "compress"))]
        assert_eq!(now("gzip, deflate, br, zstd", 1 << 20), Some(Coding::Brotli));
        assert_eq!(now("br;q=0.5, gzip", (16 << 10) + 1), Some(Coding::Gzip));
    }

    /// A planned read chooses before its body has a length: its one-byte winner, and the offer a
    /// planned failure rebuilds from it, give the coding `now` gives for every length.
    #[test]
    fn a_winner_chosen_before_the_length_agrees_with_now() {
        assert_eq!(std::mem::size_of::<Option<Winner>>(), std::mem::size_of::<Option<Coding>>());
        for value in [
            "gzip, deflate, br, zstd",
            "gzip, deflate, br",
            "br,gzip",
            "br;q=0.5, gzip;q=0.5",
            "gzip, br, zstd;q=0.5",
            "gzip;q=0.5, br;q=0.5, zstd;q=0.5",
            "br, gzip;q=0.9",
            "gzip, br;q=0.9",
            "br",
            "gzip",
            "zstd",
            "zstd, gzip",
            "identity",
            "",
        ] {
            let accepts = negotiate(&accept(value));
            let winner = accepts.winner();
            for len in [1024, 16 << 10, (16 << 10) + 1, 1 << 20] {
                assert_eq!(winner.map(|w| w.coding(len)), accepts.now(len), "{value} at {len}");
                assert_eq!(Accepts::only(winner).now(len), accepts.now(len), "{value} at {len}, rebuilt");
            }
        }
        assert_eq!(negotiate(&accept("gzip, br")).winner(), Some(Winner::GzipFirst));
        #[cfg(feature = "compress")]
        assert_eq!(negotiate(&accept("gzip, br, zstd")).winner(), Some(Winner::Only(Coding::Zstd)));
        #[cfg(not(feature = "compress"))]
        assert_eq!(negotiate(&accept("gzip, br, zstd")).winner(), Some(Winner::GzipFirst));
    }

    /// A stream takes zstd, else gzip, by the client's ranking as a page does, and never brotli,
    /// however the client ranks it (`StreamCoder`).
    #[cfg(feature = "compress")] // negotiates zstd
    #[test]
    fn a_stream_is_zstd_or_gzip_by_the_clients_ranking_never_brotli() {
        let streamed = |value: &str| negotiate(&accept(value)).streamed();
        assert_eq!(streamed("gzip, deflate, br, zstd"), Some(Coding::Zstd));
        assert_eq!(streamed("gzip, deflate, br"), Some(Coding::Gzip));
        assert_eq!(streamed("br;q=1, gzip;q=0.1"), Some(Coding::Gzip));
        assert_eq!(streamed("zstd;q=0.2, gzip;q=0.9"), Some(Coding::Gzip));
        assert_eq!(streamed("zstd;q=0.9, gzip;q=0.2"), Some(Coding::Zstd));
        assert_eq!(streamed("zstd;q=0, gzip"), Some(Coding::Gzip));
        assert_eq!(streamed("br"), None);
        assert_eq!(streamed("gzip;q=0, br"), None);
        assert_eq!(streamed("identity"), None);
    }

    /// Per request, each coding gives back a large body that does not repeat (brotli's levels 0
    /// and 1 take another path through the encoder than 2 and above, and a page can be well over
    /// the 64 KB a short test body reaches).
    #[cfg(feature = "compress")] // reads zstd answers
    #[test]
    fn a_large_varied_body_decodes_back_at_the_per_request_levels() {
        let mut seed = 0x2545_f491_u64;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            seed >> 33
        };
        let original: String = (0..6_000)
            .map(|i| {
                format!(
                    r#"<tr id="o{i}"><td>{:x}</td><td>{}.{:02}</td><td>{}</td></tr>"#,
                    next(),
                    next() % 9_999,
                    next() % 100,
                    next()
                )
            })
            .collect();
        assert!(original.len() > 300_000, "{}", original.len());
        let brotli = encode(Coding::Brotli, original.as_bytes(), Level::Fast);
        let mut out = Vec::new();
        brotli::BrotliDecompress(&mut &brotli[..], &mut out).unwrap();
        assert_eq!(out, original.as_bytes());
        let gzip = encode(Coding::Gzip, original.as_bytes(), Level::Fast);
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&gzip[..]), &mut out).unwrap();
        assert_eq!(out, original.as_bytes());
        let zstd = encode(Coding::Zstd, original.as_bytes(), Level::Fast);
        assert_eq!(zstd::bulk::decompress(&zstd, 1 << 20).unwrap(), original.as_bytes());
        assert!([&brotli, &gzip, &zstd].iter().all(|coded| coded.len() < original.len() / 2));
    }

    #[test]
    fn small_brotli_answers_match_fresh_streams_and_decode_independently() {
        let mut seed = 17_u32;
        for len in [16384, 4095, 1, 1024, 8191, 8192, 8193, 65536, 1025, 4096, 16383, 1023, 4097, 16385, 0] {
            let random: Vec<u8> = (0..len)
                .map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (seed >> 24) as u8
                })
                .collect();
            for input in [random, vec![37; len], (0..len).map(|i| (i % 251) as u8).collect()] {
                let encoded = encode(Coding::Brotli, &input, Level::Fast);
                let mut stock = brotli::CompressorWriter::new(Vec::new(), 4096, BROTLI_LEVEL, 22);
                stock.write_all(&input).unwrap();
                assert_eq!(encoded, stock.into_inner(), "{len} bytes");
                if (1..=small_brotli::LIMIT).contains(&len) {
                    assert_eq!(small_brotli::encode(&input).as_ref(), Some(&encoded), "the block finished without a fallback");
                }
                let mut decoded = Vec::new();
                brotli::BrotliDecompress(&mut &encoded[..], &mut decoded).unwrap();
                assert_eq!(decoded, input);
            }
        }
    }

    fn relayed(content_type: &'static str, body: Body) -> Response {
        let mut headers = HeaderMap::new();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
        crate::response::IntoResponse::into_response(crate::Relay::new(StatusCode::OK, headers, body))
    }

    async fn get_with(uri: &str, encoding: &str) -> (HeaderMap, Vec<u8>) {
        let req = Request::get(uri).header("accept-encoding", encoding).body(Body::empty()).unwrap();
        let res = app().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        (parts.headers, body.collect().await.unwrap().to_bytes().to_vec())
    }

    /// Built without zstd (`compress-rust` alone), an offered zstd is a coding Corten does not
    /// know: a browser's line gets what `gzip, deflate, br` gets, gzip for this 2.6 KB page (brotli
    /// past 16 KiB, `past_16_kib_brotli_takes_the_tie_again`) and gzip for a stream, and a
    /// zstd-only offer nothing.
    #[cfg(not(feature = "compress"))]
    #[tokio::test]
    async fn without_zstd_a_browser_gets_what_it_would_without_offering_zstd() {
        use std::io::Read;
        let original = "<p>corten</p>".repeat(200);
        let (headers, body) = get_with("/page", "gzip, deflate, br, zstd").await;
        assert_eq!(headers["content-encoding"], "gzip");
        let mut decoded = Vec::new();
        flate2::read::GzDecoder::new(&body[..]).read_to_end(&mut decoded).unwrap();
        assert_eq!(decoded, original.as_bytes());
        let (headers, body) = get_with("/page", "zstd").await;
        assert!(!headers.contains_key("content-encoding"), "{headers:?}");
        assert_eq!(body, original.as_bytes());
        let (headers, frames) = events("gzip, deflate, br, zstd").await;
        assert_eq!(headers["content-encoding"], "gzip");
        let mut whole = Vec::new();
        flate2::read::GzDecoder::new(&frames.concat()[..]).read_to_end(&mut whole).unwrap();
        assert_eq!(whole, [redraw(1), redraw(2), redraw(2)].concat().into_bytes());
        assert_eq!(negotiate(&accept("gzip, deflate, br, zstd")), negotiate(&accept("gzip, deflate, br")));
    }

    #[cfg(feature = "compress")] // reads zstd answers
    #[tokio::test]
    async fn pages_are_compressed_with_the_best_accepted_coding_and_decode_back() {
        let original = "<p>corten</p>".repeat(200);
        let (headers, body) = get_with("/page", "gzip, deflate, br, zstd").await;
        assert_eq!(headers["content-encoding"], "zstd");
        assert_eq!(headers["vary"], "accept-encoding");
        assert_eq!(zstd::bulk::decompress(&body, 1 << 20).unwrap(), original.as_bytes());
        // gzip 1 was smaller than brotli 1 on most bodies measured up to 16 KiB, so it wins a tie;
        // a client that ranks brotli higher still gets it.
        let (headers, body) = get_with("/page", "gzip, br").await;
        assert_eq!(headers["content-encoding"], "gzip");
        let mut out = String::new();
        std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&body[..]), &mut out).unwrap();
        assert_eq!(out, original);
        let (headers, body) = get_with("/page", "gzip;q=0.9, br").await;
        assert_eq!(headers["content-encoding"], "br");
        let mut out = Vec::new();
        brotli::BrotliDecompress(&mut &body[..], &mut out).unwrap();
        assert_eq!(out, original.as_bytes());
        let (headers, body) = get_with("/page", "gzip").await;
        assert_eq!(headers["content-encoding"], "gzip");
        let mut out = String::new();
        std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&body[..]), &mut out).unwrap();
        assert_eq!(out, original);
        let (headers, body) = get_with("/page", "identity").await;
        assert!(!headers.contains_key("content-encoding"));
        assert_eq!(headers["vary"], "accept-encoding", "caches must still key on the coding");
        assert_eq!(body, original.as_bytes());
        // Past 16 KiB brotli takes the tie, and gzip goes to a client that ranks it higher.
        let long = long_page();
        assert!(long.len() > 16 << 10);
        let (headers, body) = get_with("/long", "gzip, br").await;
        assert_eq!(headers["content-encoding"], "br");
        let mut out = Vec::new();
        brotli::BrotliDecompress(&mut &body[..], &mut out).unwrap();
        assert_eq!(out, long.as_bytes());
        let (headers, body) = get_with("/long", "gzip, br;q=0.9").await;
        assert_eq!(headers["content-encoding"], "gzip");
        let mut out = String::new();
        std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&body[..]), &mut out).unwrap();
        assert_eq!(out, long);
    }

    fn long_page() -> String {
        (0..600).map(|i| format!("<li id=\"row-{i}\">Item {i}</li>")).collect()
    }

    #[tokio::test]
    async fn compression_and_conditional_responses_follow_the_no_transform_directive() {
        for (lines, compress) in [
            (vec!["NO-TRANSFORM"], false),
            (vec!["no-transform=off"], true),
            (vec!["no-transform=off", "NO-TRANSFORM"], false),
            (vec!["private, no-cache", "No-Transform"], false),
            (vec![r#"note="one""#, "No-Transform"], false),
            (vec![r#"nO-tRANSFORM, note="a"#, r#"b", public"#], false),
            (vec![r#"note="a\"#, r#"", no-transform"#], false),
            (vec![r#"note="a\"#, "", r#"no-transform, b", public"#], true),
            (vec![r#"note="a"#, r#"b", no-transform=off"#], true),
            (vec![r#"note="a\"#, r#"NO-TRANSFORM, b""#, "No-Transform"], false),
            (vec![r#"note="a\"#, r#"NO-TRANSFORM, b""#, "public"], true),
            (vec![r#"note="a"#, r#"b", NO-TRANSFORM"#], false),
            (vec![r#"note="a, b", NO-TRANSFORM"#], false),
            (vec![r#"note="a"#, r#"NO-TRANSFORM, b""#], true),
            (vec![r#"note="a, NO-TRANSFORM, b""#], true),
            (vec![r#"note="a"#, "No-Transform", r#"b", public"#], true),
            (vec![r#"note="a"#, "No-Transform"], true),
            (vec![r#"note="escaped\", comma", nO-trAnsform"#], false),
            (vec![r#"note="mentions, no-transform", x-no-transform"#], true),
            (vec!["public, max-age=60"], true),
        ] {
            let policy = |mut res: Response| {
                for line in &lines {
                    res.headers_mut().append(header::CACHE_CONTROL, HeaderValue::from_static(line));
                }
                res
            };
            let answer = |kind, body| {
                let mut res = Response::new(body);
                res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
                policy(res)
            };
            let payload = bytes::Bytes::from("data: price\n\n".repeat(256));
            let buffered = || answer("text/plain", Body::from(payload.clone()));
            let chunks = || futures_util::stream::iter([Ok::<_, std::io::Error>(payload.clone())]);
            let media = crate::response::IntoResponse::into_response(crate::Media::stream("text/csv", chunks()));
            for res in [buffered(), answer("text/event-stream", Body::from_stream(chunks())), policy(media)] {
                let res = finish(res, negotiate(&accept("gzip")), None, None, 0);
                assert_eq!(
                    res.headers().get(header::CONTENT_ENCODING).map(|v| v.as_bytes()),
                    compress.then_some(&b"gzip"[..]),
                    "{lines:?}"
                );
                assert_eq!(res.headers().contains_key(header::VARY), compress, "{lines:?}");
                if !compress {
                    assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), payload);
                }
            }
            for kind in ["text/plain", "text/event-stream"] {
                let buffered = || answer(kind, Body::from(payload.clone()));
                let full = finish(buffered(), negotiate(&accept("gzip")), None, None, 0);
                let res =
                    crate::cache::tag(buffered(), &[HeaderValue::from_static("*")], None, crate::stage::Words::NONE, false).await;
                assert_eq!(res.status(), StatusCode::NOT_MODIFIED, "{kind}, {lines:?}");
                assert_eq!(res.headers().get(header::VARY), full.headers().get(header::VARY), "304: {kind}, {lines:?}");
                assert_eq!(res.headers().contains_key(header::VARY), compress, "304: {kind}, {lines:?}");
            }
        }
    }

    /// A range's positions count the bytes of the whole answer as it is sent, and a client joins the
    /// part to bytes it has, so a part goes out as it is, streamed or held (#3874).
    #[tokio::test]
    async fn a_range_is_not_compressed_streamed_or_held() {
        use crate::{response::IntoResponse, Media};
        let part = Bytes::from("sku,price\n".repeat(400));
        let offers = if cfg!(feature = "compress") { &["gzip", "zstd", "gzip, deflate, br, zstd"][..] } else { &["gzip"] };
        for (offer, kind) in offers.iter().flat_map(|offer| ["text/csv", "text/event-stream"].map(|kind| (*offer, kind))) {
            let chunks = || futures_util::stream::iter([part.slice(..1_500), part.slice(1_500..)].map(Ok::<_, std::io::Error>));
            for how in ["stream", "stream_sized", "held"] {
                for (status, range) in [
                    (StatusCode::PARTIAL_CONTENT, Some("bytes 0-3999/5600")),
                    (StatusCode::RANGE_NOT_SATISFIABLE, Some("bytes */5600")),
                    (StatusCode::OK, None),
                ] {
                    let case = format!("{how} {kind}, {status}, for {offer}");
                    let mut res = match how {
                        "stream" => Media::stream(kind, chunks()).into_response(),
                        "stream_sized" => Media::stream_sized(kind, part.len() as u64, chunks()).into_response(),
                        _ => Media::new(kind, part.clone()).into_response(),
                    };
                    *res.status_mut() = status;
                    if let Some(range) = range {
                        res.headers_mut().insert(header::CONTENT_RANGE, HeaderValue::from_static(range));
                    }
                    let res = finish(res, negotiate(&accept(offer)), None, None, 0);
                    assert_eq!(res.headers().contains_key(header::CONTENT_ENCODING), range.is_none(), "{case}");
                    assert_eq!(res.headers().get(header::CONTENT_RANGE).map(|line| line.to_str().unwrap()), range, "{case}");
                    // What the whole varies by, its part names too (RFC 9110 §15.3.7).
                    assert_eq!(res.headers()[header::VARY], "accept-encoding", "{case}");
                    if range.is_some() {
                        let length = res.headers().get(header::CONTENT_LENGTH).map(|line| line.to_str().unwrap());
                        assert_eq!(length, (how == "stream_sized").then_some("4000"), "{case}");
                        assert_eq!(res.into_body().collect().await.unwrap().to_bytes(), part, "{case}");
                    }
                }
            }
        }
    }

    #[tokio::test]
    async fn a_tag_cannot_validate_across_a_change_to_the_compression_policy() {
        async fn answer(opt_out: bool, known: bool, has: &[HeaderValue]) -> Response {
            let mut res = Response::new(Body::from("same body\n".repeat(256)));
            let h = res.headers_mut();
            h.insert(header::VARY, HeaderValue::from_static("accept-language"));
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
            if opt_out {
                h.append(header::CACHE_CONTROL, HeaderValue::from_static("NO-TRANSFORM"));
            }
            let scope = crate::cache::BesideATag::of(h);
            assert!(scope.holds());
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
            let res = crate::cache::tag(res, has, known.then_some(&scope), crate::stage::Words::NONE, false).await;
            finish(res, negotiate(&accept("gzip")), None, None, 0)
        }

        for known in [false, true] {
            for opt_out in [false, true] {
                let first = answer(opt_out, known, &[]).await;
                let tag = std::slice::from_ref(&first.headers()[header::ETAG]);
                let same = answer(opt_out, !known, tag).await;
                assert_eq!(same.status(), StatusCode::NOT_MODIFIED);
                assert!(same.headers().get_all(header::VARY).iter().eq(first.headers().get_all(header::VARY).iter()));

                let changed = answer(!opt_out, !known, tag).await;
                assert_eq!(changed.status(), StatusCode::OK, "old opt-out was {opt_out}");
                assert_ne!(changed.headers()[header::ETAG], tag[0]);
                assert_eq!(changed.headers().contains_key(header::CONTENT_ENCODING), opt_out);
                assert_eq!(changed.headers().get_all(header::VARY).iter().count(), 1 + usize::from(opt_out));
            }
        }
    }

    #[tokio::test]
    async fn small_bodies_and_images_pass_through() {
        let (headers, _) = get_with("/small", "zstd").await;
        assert!(!headers.contains_key("content-encoding"));
        let (headers, body) = get_with("/png", "zstd").await;
        assert!(!headers.contains_key("content-encoding") && !headers.contains_key("vary"));
        assert_eq!(body.len(), 4096);
    }

    #[tokio::test]
    async fn a_relayed_answer_goes_on_as_it_came() {
        let (headers, body) = get_with("/relay", "gzip, br, zstd").await;
        assert!(!headers.contains_key("content-encoding") && !headers.contains_key("vary"), "{headers:?}");
        assert_eq!(body, "<p>corten</p>".repeat(200).into_bytes());
        // An event stream is not encoded either, so it holds no coder from the stream budget.
        let (headers, body) = get_with("/relay-live", "zstd").await;
        assert!(!headers.contains_key("content-encoding") && !headers.contains_key("vary"), "{headers:?}");
        assert_eq!(body, [redraw(1), redraw(2)].concat().into_bytes());
    }

    /// A row list redrawn: the same markup with one price changed.
    fn redraw(changed: usize) -> String {
        list(40, changed)
    }

    /// A list of `rows` rows as a live stream's event, the one at `changed` with another value.
    fn list(rows: usize, changed: usize) -> String {
        let rows: String = (0..rows)
            .map(|i| {
                format!(
                    r#"<li id="row-{i}"><a href="/items/{i}">Item {i}</a><span>{}</span></li>"#,
                    if i == changed { 999 } else { i }
                )
            })
            .collect();
        format!("event: patch\ndata: <ul id=\"rows\">{rows}</ul>\n\n")
    }

    /// What compressing an event stream costs per event: `EVENTS` (20,000) redraws, each changing
    /// one row, sent through `apply` as zstd and as gzip and read to the end (`CODING`, `zstd` or
    /// `gzip`, picks one). Counted with callgrind in release, one `CODING` at a time at two `EVENTS`
    /// (2,000 and 12,000): the difference over the 10,000 redraws between them is the instructions
    /// an event, making each redraw included: `CODING=zstd EVENTS=2000 valgrind --tool=callgrind
    /// <release test binary> --ignored what_an_event_stream_costs --test-threads 1`, then the same
    /// with `EVENTS=12000`. It also prints the time from the first body pull to the last, too noisy
    /// on a shared machine for a small change:
    /// `cargo test --release -p corten-run --all-features --lib -- --ignored what_an_event_stream_costs --nocapture`.
    #[cfg(feature = "compress")] // compares zstd
    #[tokio::test]
    #[ignore]
    async fn what_an_event_stream_costs() {
        let events: usize = std::env::var("EVENTS").ok().and_then(|n| n.parse().ok()).unwrap_or(20_000);
        let only = std::env::var("CODING").ok();
        assert!(only.as_deref().is_none_or(|only| matches!(only, "zstd" | "gzip")), "CODING is zstd or gzip, not {only:?}");
        for coding in ["zstd", "gzip"].into_iter().filter(|coding| only.as_deref().is_none_or(|only| only == *coding)) {
            let made: Vec<Bytes> = (0..events).map(|i| Bytes::from(redraw(i % 40))).collect();
            let app = apply(Table::new().route(
                "/live",
                get(move || async move {
                    let chunks = futures_util::stream::iter(made.into_iter().map(Ok::<_, std::convert::Infallible>));
                    ([(header::CONTENT_TYPE, "text/event-stream")], Body::from_stream(chunks))
                }),
            ));
            let req = Request::get("/live").header("accept-encoding", coding).body(Body::empty()).unwrap();
            let res = app.oneshot(req).await.unwrap();
            assert_eq!(res.headers()[header::CONTENT_ENCODING], coding);
            let started = std::time::Instant::now();
            let (mut body, mut sent) = (res.into_body().into_data_stream(), 0usize);
            while let Some(frame) = futures_util::StreamExt::next(&mut body).await {
                sent += frame.unwrap().len();
            }
            let took = started.elapsed();
            println!("{coding}: {} ns per event, {sent} bytes for {events} events", took.as_nanos() / events as u128);
        }
    }

    async fn events(encoding: &str) -> (HeaderMap, Vec<Bytes>) {
        let chunks = futures_util::stream::iter(
            [redraw(1), redraw(2), redraw(2)].map(|e| Ok::<_, std::convert::Infallible>(Bytes::from(e))),
        );
        let app = apply(Table::new().route(
            "/live",
            get(move || async move { ([(header::CONTENT_TYPE, "text/event-stream")], Body::from_stream(chunks)) }),
        ));
        let req = Request::get("/live").header("accept-encoding", encoding).body(Body::empty()).unwrap();
        let (parts, body) = app.oneshot(req).await.unwrap().into_parts();
        let mut frames = Vec::new();
        let mut body = body.into_data_stream();
        while let Some(frame) = futures_util::StreamExt::next(&mut body).await {
            frames.push(frame.unwrap());
        }
        (parts.headers, frames)
    }

    #[test]
    fn either_digest_blocks_recoding_in_small_and_large_heads() {
        for extras in [0, 14, 15, 64] {
            let mut headers = HeaderMap::new();
            for i in 0..extras {
                headers.insert(header::HeaderName::try_from(format!("x-extra-{i}")).unwrap(), HeaderValue::from_static("x"));
            }
            headers.append(header::TRAILER, HeaderValue::from_static("x-content-digest, repr-digest-extra"));
            for (name, declaration) in [
                ("content-digest", "Other, CONTENT-DIGEST, After"),
                ("repr-digest", " RePr-Digest "),
                ("repr-digest", "A, repr-digest , B"),
            ] {
                headers.insert(name, HeaderValue::from_static(""));
                assert!(has_digest(&headers), "the field itself suffices, even after an unrelated Trailer");
                headers.remove(name);
                assert!(!has_digest(&headers));
                let mut declared = headers.clone();
                declared.append(header::TRAILER, HeaderValue::from_static(declaration));
                declared.append(header::TRAILER, HeaderValue::from_static("x-after"));
                assert!(has_digest(&declared), "read every Trailer field line and token");
            }
        }
    }

    #[tokio::test]
    async fn an_event_stream_announcing_a_digest_keeps_its_data_and_trailers() {
        for (digest, declared) in [("content-digest", "X-Other, Content-Digest"), ("repr-digest", " rEpR-DiGeSt ")] {
            let mut trailers = HeaderMap::new();
            trailers.insert(digest, HeaderValue::from_static("sha-256=:test:"));
            let frames =
                [http_body::Frame::data(Bytes::from_static(b"data: hello\n\n")), http_body::Frame::trailers(trailers.clone())];
            let body = http_body_util::StreamBody::new(futures_util::stream::iter(frames.map(Ok::<_, std::convert::Infallible>)));
            let res = Response::builder()
                .header(header::CONTENT_TYPE, "text/event-stream")
                .header(header::TRAILER, "x-first")
                .header(header::TRAILER, declared)
                .body(Body::new(body))
                .unwrap();
            let res = stream(res, Some(Coding::Gzip), None);
            assert!(!res.headers().contains_key(header::CONTENT_ENCODING));
            let body = res.into_body().collect().await.unwrap();
            assert_eq!(body.trailers(), Some(&trailers));
            assert_eq!(body.to_bytes(), "data: hello\n\n");
        }
    }

    #[cfg(feature = "compress")] // reads zstd answers
    #[tokio::test]
    async fn an_event_stream_is_compressed_per_event_with_the_context_kept() {
        let sent = [redraw(1), redraw(2), redraw(2)];
        let (headers, frames) = events("gzip, deflate, br, zstd").await;
        assert_eq!(headers["content-encoding"], "zstd");
        assert_eq!(headers["vary"], "accept-encoding");
        assert_eq!(frames.len(), 4, "one compressed chunk per event, then the frame's end");
        // Each chunk decodes as soon as it arrives: the stream is flushed after every event.
        let mut decoder = zstd::stream::write::Decoder::new(Vec::new()).unwrap();
        for (frame, event) in frames.iter().zip(&sent) {
            decoder.write_all(frame).unwrap();
            decoder.flush().unwrap();
            assert_eq!(String::from_utf8(std::mem::take(decoder.get_mut())).unwrap(), *event);
        }
        assert!(frames[0].len() < sent[0].len() / 4, "first event {} of {}", frames[0].len(), sent[0].len());
        assert!(frames[1].len() < sent[1].len() / 10, "a redraw costs about what changed: {}", frames[1].len());
        assert!(frames[2].len() < 40, "a repeated redraw costs next to nothing: {}", frames[2].len());
        // A stream that ends ends its frame, so a decoder that checks for the end takes it whole.
        assert_eq!(zstd::stream::decode_all(&frames.concat()[..]).unwrap(), sent.concat().into_bytes());

        // A client that takes brotli but not zstd (WebKit) gets gzip: never brotli (`StreamCoder`).
        let (headers, frames) = events("gzip, deflate, br").await;
        assert_eq!(headers["content-encoding"], "gzip");
        assert_eq!(frames.len(), 4, "one compressed chunk per event, then the trailer");
        let mut decoder = flate2::write::GzDecoder::new(Vec::new());
        for (frame, event) in frames.iter().zip(&sent) {
            decoder.write_all(frame).unwrap();
            decoder.flush().unwrap();
            assert_eq!(String::from_utf8(std::mem::take(decoder.get_mut())).unwrap(), *event);
        }
        assert!(frames[0].len() < sent[0].len() / 3, "first event {} of {}", frames[0].len(), sent[0].len());
        assert!(frames[1].len() < sent[1].len() / 5, "a redraw costs about what changed: {}", frames[1].len());
        assert!(frames[2].len() < 100, "a repeated redraw costs little: {}", frames[2].len());
        let mut whole = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&frames.concat()[..]), &mut whole).unwrap();
        assert_eq!(whole, sent.concat().into_bytes());

        // A client that takes only brotli gets the stream as it is.
        let (headers, frames) = events("br").await;
        assert!(!headers.contains_key("content-encoding"));
        assert_eq!(headers["vary"], "accept-encoding");
        assert_eq!(frames.concat(), sent.concat().into_bytes());
    }

    /// What each stream coding sends for a list drawn again with one row changed, against gzip 1
    /// and brotli 4 as streams were before #1131: the first event, then the least and most of ten
    /// redraws, at 40 rows (2.7 KB), 250 (17 KB) and 640 (45 KB, past deflate's 32 KiB window). It
    /// prints them:
    /// `cargo test --release -p corten-run --all-features --lib -- --ignored what_a_redraw_sends --nocapture`
    #[cfg(feature = "compress")] // compares zstd
    #[test]
    #[ignore]
    fn what_a_redraw_sends() {
        for rows in [40, 250, 640] {
            let events: Vec<String> = (0..11).map(|i| list(rows, if i == 0 { rows } else { i * 7 % rows })).collect();
            let sizes = |send: &mut dyn FnMut(&[u8]) -> usize| {
                let sent: Vec<usize> = events.iter().map(|event| send(event.as_bytes())).collect();
                (sent[0], sent[1..].iter().min().copied().unwrap(), sent[1..].iter().max().copied().unwrap())
            };
            let mut zstd = StreamCoder::new(Coding::Zstd).unwrap();
            let mut gzip = StreamCoder::new(Coding::Gzip).unwrap();
            let mut brotli = brotli::CompressorWriter::new(Vec::new(), 4096, 4, 16);
            let mut gzip_1 = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(1));
            let zstd = sizes(&mut |event| zstd.event(event).len());
            let gzip = sizes(&mut |event| gzip.event(event).len());
            let gzip_1 = sizes(&mut |event| {
                gzip_1.write_all(event).unwrap();
                gzip_1.flush().unwrap();
                std::mem::take(gzip_1.get_mut()).len()
            });
            let brotli = sizes(&mut |event| {
                brotli.write_all(event).unwrap();
                brotli.flush().unwrap();
                std::mem::take(brotli.get_mut()).len()
            });
            println!(
                "{rows} rows, {} bytes an event (first, least, most redraw): zstd {zstd:?}, gzip {gzip:?}, gzip 1 {gzip_1:?}, brotli 4 {brotli:?}",
                events[1].len()
            );
        }
    }

    #[cfg(feature = "compress")] // reads zstd answers
    #[test]
    fn stream_coders_reserve_their_share_of_a_budget() {
        // `tests/stream_budget.rs` checks the real budget: full, then given back however a stream ends.
        // `tests/stream_memory.rs` measures a gzip stream at these, written out there.
        assert_eq!((GZIP_STREAM_LEVEL, GZIP_STREAM_BYTES), (3, 360 << 10));
        let room = AtomicIsize::new(1000);
        assert!(reserve(&room, 600));
        assert!(!reserve(&room, 600), "past the budget the stream goes out uncompressed");
        assert!(reserve(&room, 400));
        assert_eq!(room.load(Ordering::Acquire), 0);
        // A budget lowered under what open streams hold: no room until enough of them end.
        room.store(-200, Ordering::Release);
        assert!(!reserve(&room, 1));
        assert_eq!(room.load(Ordering::Acquire), -200);
        assert!(StreamCoder::new(Coding::Brotli).is_none());
        // What a zstd stream reserves covers its context once it has seen large events.
        let mut coder = StreamCoder::new(Coding::Zstd).unwrap();
        for _ in 0..3 {
            coder.event(redraw(3).repeat(40).as_bytes());
        }
        let StreamCoder::Zstd(cx) = &coder else { unreachable!() };
        assert!(cx.sizeof() <= ZSTD_STREAM_BYTES, "{} bytes", cx.sizeof());
        assert_eq!((coder.coding(), coder.cost()), (Coding::Zstd, ZSTD_STREAM_BYTES));
        // A gzip stream reserves its own share, and its coder is built as `tests/stream_memory.rs`
        // builds the one it measures: the same bytes as flate2's at `GZIP_STREAM_LEVEL`,
        // sync-flushed (the same format and level; the memory is that test's).
        let mut coder = StreamCoder::new(Coding::Gzip).unwrap();
        assert_eq!((coder.coding(), coder.cost()), (Coding::Gzip, GZIP_STREAM_BYTES));
        let mut same = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(GZIP_STREAM_LEVEL));
        for n in [3, 40] {
            let event = redraw(n).repeat(n);
            same.write_all(event.as_bytes()).unwrap();
            same.flush().unwrap();
            assert_eq!(coder.event(event.as_bytes()), std::mem::take(same.get_mut()), "{n}");
        }
        assert_eq!(coder.end(), same.finish().unwrap());
    }

    #[test]
    fn precompressed_files_start_as_identity_then_serve_brotli_11() {
        let file = Precompressed::new(Bytes::from("export const x = 1;\n".repeat(200)), "text/javascript; charset=utf-8");
        let (body, coding) = file.pick(&accept("gzip, br, zstd"));
        assert_eq!((body.len(), coding), (4000, None), "the first request does not wait");
        file.wait();
        let (body, coding) = file.pick(&accept("gzip, br, zstd"));
        assert_eq!(coding, Some(Coding::Brotli));
        assert!(body.len() < 100);
        assert_eq!(file.pick(&accept("gzip")).1, Some(Coding::Gzip));
        assert_eq!(file.pick(&accept("identity")).1, None);
    }
}
