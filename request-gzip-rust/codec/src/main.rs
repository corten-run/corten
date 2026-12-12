//! Scratch: the pure-Rust gzip against libdeflate and the other encoders.
//! MODE=bench <files..>: bytes, then one thread's CPU time per call, 3,000 calls a codec a round,
//!   the codecs' order turned each round (as the h2h codec probe did).
//! MODE=sweep <files..>: each body cut to sizes from 1 KB up (#1971's prefixes), bytes by coder.
//! MODE=verify <files..>: byte-for-byte against libdeflate level 1 on every size 0..=4096 of
//!   random and repetitive data, the files and their prefixes, large inputs and a seeded fuzz.
use std::{cell::RefCell, hint::black_box, io::{Read, Write}};

#[cfg(not(feature = "prof"))]
#[path = "deflate.rs"]
mod deflate;
#[cfg(feature = "prof")]
#[path = "deflatep.rs"]
mod deflate;
#[path = "deflate16.rs"]
#[allow(dead_code)]
mod deflate16;

/// As flate2's `Crc` on its default backend: crc32fast.
pub(crate) struct Crc(crc32fast::Hasher);
impl Crc {
    pub(crate) fn new() -> Self { Crc(crc32fast::Hasher::new()) }
    pub(crate) fn update(&mut self, data: &[u8]) { self.0.update(data) }
    pub(crate) fn sum(&self) -> u32 { self.0.clone().finalize() }
}

fn cpu_ns() -> u64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

fn brotli_q(q: u32, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 3);
    {
        let mut w = brotli::CompressorWriter::new(&mut out, 4096, q, 22);
        w.write_all(data).unwrap();
    }
    out
}

thread_local! {
    static RUST: RefCell<Box<deflate::Gzip>> = RefCell::new(deflate::Gzip::new());
    static RUST16: RefCell<Box<deflate16::Gzip>> = RefCell::new(deflate16::Gzip::new());
    static LD: RefCell<Vec<Option<libdeflater::Compressor>>> = RefCell::new((0..13).map(|_| None).collect());
    static LDK: RefCell<(Option<libdeflater::Compressor>, Vec<u8>)> = RefCell::new((None, Vec::new()));
    static ZRS: RefCell<Vec<Option<flate2::Compress>>> = RefCell::new((0..10).map(|_| None).collect());
    static MZ: RefCell<Vec<Option<Box<miniz_oxide::deflate::core::CompressorOxide>>>> = RefCell::new((0..10).map(|_| None).collect());
}

fn rust(data: &[u8]) -> Vec<u8> {
    RUST.with_borrow_mut(|g| {
        let out = g.encode(data).unwrap().to_vec();
        g.trim(64 << 10);
        out
    })
}

fn rust16(data: &[u8]) -> Vec<u8> {
    RUST16.with_borrow_mut(|g| {
        let out = g.encode(data).unwrap().to_vec();
        g.trim(64 << 10);
        out
    })
}

/// As the h2h probe called it: a zeroed buffer of the bound each call.
fn ld(level: i32, data: &[u8]) -> Vec<u8> {
    LD.with_borrow_mut(|v| {
        let c = v[level as usize].get_or_insert_with(|| libdeflater::Compressor::new(libdeflater::CompressionLvl::new(level).unwrap()));
        let mut out = vec![0; c.gzip_compress_bound(data.len())];
        let n = c.gzip_compress(data, &mut out).unwrap();
        out.truncate(n);
        out
    })
}

/// As the libdeflate branch's `fast_gzip` called it: kept output space, the answer copied out.
fn ld_kept(data: &[u8]) -> Vec<u8> {
    LDK.with_borrow_mut(|(c, output)| {
        let c = c.get_or_insert_with(|| libdeflater::Compressor::new(libdeflater::CompressionLvl::new(1).unwrap()));
        let bound = c.gzip_compress_bound(data.len());
        if output.len() < bound {
            output.resize(bound.next_power_of_two().clamp(bound, 64 << 10).max(bound), 0);
        }
        let n = c.gzip_compress(data, &mut output[..bound]).unwrap();
        output[..n].to_vec()
    })
}

const GZIP_HEADER: [u8; 10] = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];

fn crc32(data: &[u8]) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(data);
    crc.sum()
}

fn trailer(out: &mut Vec<u8>, data: &[u8]) {
    out.extend_from_slice(&crc32(data).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
}

/// flate2 on zlib-rs, gzip, the state reset (not rebuilt) each call.
fn zrs(level: u32, data: &[u8]) -> Vec<u8> {
    ZRS.with_borrow_mut(|v| {
        let c = v[level as usize].get_or_insert_with(|| flate2::Compress::new_gzip(flate2::Compression::new(level), 15));
        c.reset();
        let mut out = Vec::with_capacity(data.len() + 64);
        c.compress_vec(data, &mut out, flate2::FlushCompress::Finish).unwrap();
        out
    })
}

/// miniz_oxide (flate2's default backend) as raw deflate in a gzip frame, the state reset each call.
fn mz(level: u8, data: &[u8]) -> Vec<u8> {
    use miniz_oxide::deflate::core::{compress, create_comp_flags_from_zip_params, CompressorOxide, TDEFLFlush, TDEFLStatus};
    MZ.with_borrow_mut(|v| {
        let c = v[level as usize].get_or_insert_with(|| Box::new(CompressorOxide::new(create_comp_flags_from_zip_params(level as i32, -15, 0))));
        c.reset();
        let mut out = Vec::with_capacity(data.len() / 2 + 64);
        out.extend_from_slice(&GZIP_HEADER);
        let mut input = data;
        loop {
            let at = out.len();
            out.resize(at + data.len() / 2 + 1024, 0);
            let (status, used_in, used_out) = compress(c, input, &mut out[at..], TDEFLFlush::Finish);
            out.truncate(at + used_out);
            input = &input[used_in..];
            if status == TDEFLStatus::Done {
                break;
            }
            assert_eq!(status, TDEFLStatus::Okay);
        }
        trailer(&mut out, data);
        out
    })
}

/// fdeflate (zlib framing; the 2-byte header and Adler-32 differ from gzip's 18 bytes).
fn fdeflate(data: &[u8]) -> Vec<u8> {
    fdeflate::compress_to_vec(data)
}

fn libflate(data: &[u8]) -> Vec<u8> {
    let mut e = libflate::gzip::Encoder::new(Vec::with_capacity(data.len() / 2)).unwrap();
    e.write_all(data).unwrap();
    e.finish().into_result().unwrap()
}

/// yazi's raw deflate in a gzip frame, as flate2's miniz_oxide path is timed (the frame's 18 bytes
/// added to its size).
fn yazi(level: yazi::CompressionLevel, data: &[u8]) -> Vec<u8> {
    let mut out = yazi::compress(data, yazi::Format::Raw, level).unwrap();
    out.extend_from_slice(&[0; 18]);
    out
}

fn deflate_crate(data: &[u8]) -> Vec<u8> {
    let mut out = ::deflate::deflate_bytes_conf(data, ::deflate::Compression::Fast);
    out.extend_from_slice(&[0; 18]);
    out
}

fn gunzip(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(bytes).read_to_end(&mut out).unwrap();
    out
}

fn main() {
    let mode = std::env::var("MODE").unwrap_or_else(|_| "bench".into());
    let files: Vec<String> = std::env::args().skip(1).collect();
    let inputs: Vec<Vec<u8>> = files.iter().map(|p| std::fs::read(p).unwrap()).collect();
    match mode.as_str() {
        "verify" => verify(&files, &inputs),
        "sweep" => sweep(&files, &inputs),
        "mem" => mem(),
        _ => bench(&inputs),
    }
}

fn mem() {
    let a = unsafe { libc::mallinfo2() };
    let g = deflate::Gzip::new();
    let b = unsafe { libc::mallinfo2() };
    println!("rust gzip coder new: {} bytes", (b.uordblks + b.hblkhd) - (a.uordblks + a.hblkhd));
    let mut g = g;
    let body: Vec<u8> = (0..8000u32).flat_map(|i| format!("{{\"id\":{i}}},").into_bytes()).take(8397).collect();
    g.encode(&body).unwrap();
    let c = unsafe { libc::mallinfo2() };
    println!("rust gzip coder after one 8,397-byte body: {} bytes", (c.uordblks + c.hblkhd) - (a.uordblks + a.hblkhd));
    std::mem::forget(g);
}

type F = Box<dyn Fn(&[u8]) -> Vec<u8>>;

fn codecs() -> Vec<(String, F)> {
    let only = std::env::var("ONLY").ok();
    let mut codecs: Vec<(String, F)> = vec![
        ("br-q1".into(), Box::new(|d| brotli_q(1, d))),
        ("ld-1".into(), Box::new(|d| ld(1, d))),
        ("ld-1-kept".into(), Box::new(ld_kept)),
        ("rust".into(), Box::new(rust)),
        ("rust16".into(), Box::new(rust16)),
        ("miniz-1".into(), Box::new(|d| mz(1, d))),
        ("miniz-2".into(), Box::new(|d| mz(2, d))),
        ("zrs-1".into(), Box::new(|d| zrs(1, d))),
        ("zrs-2".into(), Box::new(|d| zrs(2, d))),
        ("fdeflate".into(), Box::new(fdeflate)),
        ("libflate".into(), Box::new(libflate)),
        ("yazi-1".into(), Box::new(|d| yazi(yazi::CompressionLevel::BestSpeed, d))),
        ("deflate-fast".into(), Box::new(deflate_crate)),
    ];
    if let Some(only) = only {
        let keep: Vec<&str> = only.split(',').collect();
        codecs.retain(|(name, _)| keep.contains(&name.as_str()));
    }
    codecs
}

fn bench(inputs: &[Vec<u8>]) {
    let codecs = codecs();
    for (name, f) in &codecs {
        let sizes: Vec<usize> = inputs.iter().map(|d| f(d).len()).collect();
        println!("bytes {name} {:?} mean {:.1}", sizes, sizes.iter().sum::<usize>() as f64 / sizes.len() as f64);
    }
    let rounds: usize = std::env::var("ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(9);
    let per: usize = std::env::var("PER").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
    for r in 0..rounds {
        let mut order: Vec<usize> = (0..codecs.len()).collect();
        order.rotate_left(r % codecs.len());
        for &i in &order {
            let (name, f) = &codecs[i];
            for d in inputs {
                black_box(f(d));
            }
            let t0 = cpu_ns();
            for k in 0..per {
                black_box(f(black_box(&inputs[k % inputs.len()])));
            }
            let t1 = cpu_ns();
            println!("cpu {r} {name} {:.3}", (t1 - t0) as f64 / per as f64 / 1000.0);
        }
    }
}

fn sweep(files: &[String], inputs: &[Vec<u8>]) {
    println!("{:<20} {:>7} {:>8} {:>8} {:>8}  {:>7} {:>7}", "file", "bytes", "brotli1", "ld1", "rust", "rust/br1", "rust/ld1");
    for (file, data) in files.iter().zip(inputs) {
        let mut sizes: Vec<usize> = [1024, 1536, 2048, 3072, 4096, 6144, 8192, 10240, 12288, 16384, 20480, 24576, 32768, 49152, 65536, 98304, 131072]
            .into_iter()
            .filter(|n| *n < data.len())
            .collect();
        sizes.push(data.len());
        let name = file.rsplit('/').next().unwrap();
        for n in sizes {
            let part = &data[..n];
            let (br, l, r) = (brotli_q(1, part).len(), ld(1, part).len(), rust(part).len());
            println!(
                "{name:<20} {n:>7} {br:>8} {l:>8} {r:>8}  {:>+7.1}% {:>+6.1}%",
                (r as f64 / br as f64 - 1.0) * 100.0,
                (r as f64 / l as f64 - 1.0) * 100.0
            );
        }
    }
}

fn check(data: &[u8], what: &str, identical: &mut usize, differ: &mut usize) {
    let ours = rust(data);
    assert_eq!(gunzip(&ours), data, "{what}: decodes to its input");
    assert_eq!(rust16(data), ours, "{what}: the 16-bit table writes the same bytes");
    let theirs = ld(1, data);
    if ours == theirs {
        *identical += 1;
    } else {
        *differ += 1;
        if *differ <= 10 {
            println!("differs from libdeflate: {what} ({} bytes): ours {} theirs {}", data.len(), ours.len(), theirs.len());
        }
    }
}

fn verify(files: &[String], inputs: &[Vec<u8>]) {
    let (mut identical, mut differ) = (0, 0);
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let random: Vec<u8> = (0..(3 << 20)).map(|_| next() as u8).collect();
    let text: Vec<u8> = inputs.iter().flatten().copied().collect();
    let repetitive: Vec<u8> = (0..(3 << 20)).map(|i: usize| b"abcabcabd"[i % 9]).collect();
    let runs: Vec<u8> = (0..(3 << 20)).map(|i: usize| ((i / 300) % 3) as u8).collect();
    for len in 0..=4096 {
        for (name, source) in [("random", &random), ("repetitive", &repetitive), ("runs", &runs), ("text", &text)] {
            check(&source[..len.min(source.len())], &format!("{name} {len}"), &mut identical, &mut differ);
        }
        check(&vec![0u8; len], &format!("zeros {len}"), &mut identical, &mut differ);
    }
    for (file, data) in files.iter().zip(inputs) {
        check(data, file, &mut identical, &mut differ);
        for n in [1024, 4096, 16384, 65535, 65536, 70534, 70535, 70536, 131072] {
            if n < data.len() {
                check(&data[..n], &format!("{file} {n}"), &mut identical, &mut differ);
            }
        }
    }
    for len in [65_535, 70_534, 70_535, 70_536, 131_070, 1 << 20, (1 << 20) + 12_345, 3 << 20] {
        for (name, source) in [("random", &random), ("repetitive", &repetitive), ("runs", &runs)] {
            check(&source[..len], &format!("{name} {len}"), &mut identical, &mut differ);
        }
        check(&vec![7u8; len], &format!("sevens {len}"), &mut identical, &mut differ);
    }
    // Text repeated past the 1 MiB mark, and a mix that turns from text to noise and back.
    let big: Vec<u8> = text.iter().copied().cycle().take((1 << 20) + 777).collect();
    check(&big, "text cycled 1 MiB", &mut identical, &mut differ);
    // Fuzz: bodies built from random pieces (text, noise, runs, copies of earlier bytes), fixed seed.
    let cases: usize = std::env::var("CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(20_000);
    for case in 0..cases {
        let target = (next() % if case % 50 == 0 { 300_000 } else { 20_000 }) as usize;
        let mut body = Vec::with_capacity(target);
        while body.len() < target {
            let piece = (next() % 400) as usize + 1;
            match next() % 5 {
                0 => {
                    let at = (next() as usize) % (random.len() - piece);
                    body.extend_from_slice(&random[at..at + piece]);
                }
                1 if !text.is_empty() => {
                    let at = (next() as usize) % text.len().saturating_sub(piece).max(1);
                    body.extend_from_slice(&text[at..(at + piece).min(text.len())]);
                }
                2 => body.extend(std::iter::repeat_n(next() as u8, piece)),
                3 if !body.is_empty() => {
                    let back = (next() as usize) % body.len().min(40_000) + 1;
                    let from = body.len() - back;
                    for k in 0..piece {
                        let b = body[from + k % back];
                        body.push(b);
                    }
                }
                _ => body.extend((0..piece).map(|_| b"{}\":,0123456789abcdef"[(next() % 21) as usize])),
            }
        }
        body.truncate(target);
        check(&body, &format!("fuzz case {case}"), &mut identical, &mut differ);
    }
    println!("verify: {identical} identical to libdeflate level 1, {differ} differ; every one decoded to its input");
}
