// Nanoseconds and counts of a page tag's hash: the tree's own code, what it replaced and the alternatives.
use std::hash::{BuildHasher, DefaultHasher, Hasher, RandomState};
use std::hint::black_box;
use std::sync::LazyLock;
use std::time::Instant;

include!("tree.rs");

/// The tree's code: `TagKey::read`, then the header line a page has.
#[inline(never)]
fn head_(body: &[u8]) -> u64 {
    let mut h = TAG_KEY.read(body);
    head(&mut h);
    h.finish()
}

static KEY: LazyLock<RandomState> = LazyLock::new(RandomState::new);
static FOLD: LazyLock<Box<[u64; 128]>> = LazyLock::new(|| {
    let s = RandomState::new();
    Box::new(std::array::from_fn(|i| s.hash_one(i)))
});

fn head(h: &mut DefaultHasher) {
    let (n, v) = ("content-type", b"text/html; charset=utf-8");
    h.write_usize(n.len());
    h.write(n.as_bytes());
    h.write_usize(v.len());
    h.write(v);
}
fn start(body: &[u8]) -> DefaultHasher {
    let mut h = KEY.build_hasher();
    h.write_usize(body.len());
    h
}

#[inline(never)]
fn sip(body: &[u8]) -> u64 {
    let mut h = start(body);
    h.write(body);
    head(&mut h);
    h.finish()
}

fn word(b: &[u8; 8]) -> u64 {
    u64::from_le_bytes(*b)
}

fn nh<const WORDS: usize>(body: &[u8], h: &mut DefaultHasher) {
    let key: &[u64; WORDS] = FOLD.first_chunk::<WORDS>().unwrap();
    for block in body.chunks(WORDS * 8) {
        let (pairs, tail) = block.as_chunks::<16>();
        let mut sum = 0u128;
        for (pair, key) in pairs.iter().zip(key.as_chunks::<2>().0) {
            let (w, _) = pair.as_chunks::<8>();
            sum = sum.wrapping_add(u128::from(word(&w[0]).wrapping_add(key[0])) * u128::from(word(&w[1]).wrapping_add(key[1])));
        }
        if !tail.is_empty() {
            let mut last = [0u8; 16];
            last[..tail.len()].copy_from_slice(tail);
            let (w, _) = last.as_chunks::<8>();
            let at = pairs.len() * 2;
            sum = sum.wrapping_add(u128::from(word(&w[0]).wrapping_add(key[at])) * u128::from(word(&w[1]).wrapping_add(key[at + 1])));
        }
        h.write_u64(sum as u64);
        h.write_u64((sum >> 64) as u64);
    }
}

/// Folded whatever its length, so the crossover can be read.
#[inline(never)]
fn fold1024(body: &[u8]) -> u64 {
    let mut h = start(body);
    nh::<128>(body, &mut h);
    head(&mut h);
    h.finish()
}
#[inline(never)]
fn fold256(body: &[u8]) -> u64 {
    let mut h = start(body);
    nh::<32>(body, &mut h);
    head(&mut h);
    h.finish()
}
#[inline(never)]
fn fold128(body: &[u8]) -> u64 {
    let mut h = start(body);
    nh::<16>(body, &mut h);
    head(&mut h);
    h.finish()
}

/// The standard library's hasher alone, in LANES lanes a word at a time: each lane a hasher of its
/// own beginning with its number, and one more over their results.
#[inline(never)]
fn lanes<const LANES: usize>(body: &[u8]) -> u64 {
    let mut lanes: [DefaultHasher; LANES] = std::array::from_fn(|i| {
        let mut h = KEY.build_hasher();
        h.write_u64(i as u64 + 1);
        h
    });
    let (words, tail) = body.as_chunks::<8>();
    let (rows, rest) = words.as_chunks::<LANES>();
    for row in rows {
        for (lane, w) in lanes.iter_mut().zip(row) {
            lane.write_u64(word(w));
        }
    }
    let mut h = start(body);
    for lane in lanes {
        h.write_u64(lane.finish());
    }
    for w in rest {
        h.write(w);
    }
    h.write(tail);
    head(&mut h);
    h.finish()
}

/// SipHash-1-3 written out, 4 lanes: what interleaving could give with a hash of our own.
#[inline(never)]
fn own4(body: &[u8]) -> u64 {
    let k = &FOLD[..8];
    let mut v0: [u64; 4] = std::array::from_fn(|i| k[2 * i] ^ 0x736f6d6570736575);
    let mut v1: [u64; 4] = std::array::from_fn(|i| k[2 * i + 1] ^ 0x646f72616e646f6d);
    let mut v2: [u64; 4] = std::array::from_fn(|i| k[2 * i] ^ 0x6c7967656e657261);
    let mut v3: [u64; 4] = std::array::from_fn(|i| k[2 * i + 1] ^ 0x7465646279746573);
    let (rows, tail) = body.as_chunks::<32>();
    for row in rows {
        let (w, _) = row.as_chunks::<8>();
        for i in 0..4 {
            let m = word(&w[i]);
            v3[i] ^= m;
            v0[i] = v0[i].wrapping_add(v1[i]);
            v2[i] = v2[i].wrapping_add(v3[i]);
            v1[i] = v1[i].rotate_left(13) ^ v0[i];
            v3[i] = v3[i].rotate_left(16) ^ v2[i];
            v0[i] = v0[i].rotate_left(32);
            v2[i] = v2[i].wrapping_add(v1[i]);
            v0[i] = v0[i].wrapping_add(v3[i]);
            v1[i] = v1[i].rotate_left(17) ^ v2[i];
            v3[i] = v3[i].rotate_left(21) ^ v0[i];
            v2[i] = v2[i].rotate_left(32);
            v0[i] ^= m;
        }
    }
    let mut h = start(body);
    for i in 0..4 {
        h.write_u64(v0[i] ^ v1[i] ^ v2[i] ^ v3[i]);
    }
    h.write(tail);
    head(&mut h);
    h.finish()
}

/// Keeping the hash of a page rendered the same: the compare alone.
#[inline(never)]
fn compare(body: &[u8]) -> u64 {
    u64::from(black_box(kept())[..body.len()] == *body)
}
fn kept() -> &'static [u8] {
    static KEPT: LazyLock<Vec<u8>> = LazyLock::new(|| page(1 << 16));
    &KEPT
}

fn page(len: usize) -> Vec<u8> {
    b"<tr><td>12</td><td>A row of the page, about as long as a row of a listing is</td></tr>\n".iter().copied().cycle().take(len).collect()
}

type Case = (&'static str, fn(&[u8]) -> u64);
const CASES: &[Case] = &[
    ("sip", sip),
    ("tree", head_),
    ("onepass", fold1024),
    ("fold256", fold256),
    ("fold128", fold128),
    ("std2", lanes::<2>),
    ("std4", lanes::<4>),
    ("own4", own4),
    ("compare", compare),
];

fn at(sorted: &[f64], q: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * q).round() as usize]
}

/// Each call waits for the one before it: its answer picks a byte the next one reads.
fn chain(f: fn(&[u8]) -> u64, body: &mut [u8], n: usize, step: bool) {
    let mut last = 0u64;
    for _ in 0..n {
        if step {
            body[0] = b'<' ^ (last & 1) as u8;
        }
        last = f(black_box(body));
    }
    black_box(last);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    LazyLock::force(&KEY);
    LazyLock::force(&FOLD);
    kept();
    LazyLock::force(&TAG_KEY);
    match args[1].as_str() {
        // count <case> <len> <n>: that many calls, for perf stat or callgrind.
        "count" => {
            let len: usize = args[3].parse().unwrap();
            let mut body = page(len);
            let n = args[4].parse().unwrap();
            if let Some((name, f)) = CASES.iter().find(|c| c.0 == args[2]) {
                chain(*f, &mut body, n, *name != "compare");
            }
        }
        // hot <samples> <len>...: batches of about 20 us, the cases in turn.
        "hot" => {
            let samples: usize = args[2].parse().unwrap();
            for len in args[3..].iter().map(|l| l.parse::<usize>().unwrap()) {
                let mut body = page(len);
                let n = (100_000 / (len + 60)).clamp(4, 400);
                let mut got = vec![Vec::with_capacity(samples); CASES.len()];
                for s in 0..samples + samples / 10 {
                    for i in 0..CASES.len() {
                        let i = (i + s) % CASES.len();
                        let begun = Instant::now();
                        chain(CASES[i].1, &mut body, n, CASES[i].0 != "compare");
                        let ns = begun.elapsed().as_nanos() as f64 / n as f64;
                        if s >= samples / 10 {
                            got[i].push(ns);
                        }
                        body[0] = b'<';
                    }
                }
                print(len, &mut got, "hot");
            }
        }
        // cold: one call at a time, after 4 MiB of other memory was read and the body read again.
        "cold" => {
            let samples: usize = args[2].parse().unwrap();
            let other = vec![1u8; 4 << 20];
            let mut empty: Vec<f64> = (0..10_000)
                .map(|_| {
                    let b = Instant::now();
                    b.elapsed().as_nanos() as f64
                })
                .collect();
            empty.sort_by(f64::total_cmp);
            println!("clock itself: {} ns", at(&empty, 0.5));
            for len in args[3..].iter().map(|l| l.parse::<usize>().unwrap()) {
                let body = page(len);
                let mut got = vec![Vec::with_capacity(samples); CASES.len()];
                for s in 0..samples {
                    for i in 0..CASES.len() {
                        let i = (i + s) % CASES.len();
                        let sum: u64 = black_box(&other).iter().step_by(64).map(|&b| u64::from(b)).sum();
                        black_box(sum);
                        black_box(black_box(&body).iter().step_by(64).map(|&b| u64::from(b)).sum::<u64>());
                        let begun = Instant::now();
                        black_box(CASES[i].1(black_box(&body)));
                        got[i].push(begun.elapsed().as_nanos() as f64 - at(&empty, 0.5));
                    }
                }
                print(len, &mut got, "cold");
            }
        }
        _ => panic!(),
    }
}

fn print(len: usize, got: &mut [Vec<f64>], how: &str) {
    for ((name, _), got) in CASES.iter().zip(got) {
        got.sort_by(f64::total_cmp);
        println!("{how} {len:>6} {name:<9} p10 {:>9.1}  p25 {:>9.1}  p50 {:>9.1}  p75 {:>9.1}  p90 {:>9.1}", at(got, 0.1), at(got, 0.25), at(got, 0.5), at(got, 0.75), at(got, 0.9));
    }
}
