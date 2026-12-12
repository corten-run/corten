// libdeflate 1.27 level 1 on the 600 seeded bodies of compress.rs's test; prints CRC-32 and length
// of all gzip outputs together.
fn noise(seed: u64) -> impl FnMut() -> u64 {
    let mut state = seed;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    }
}

fn main() {
    let mut c = libdeflater::Compressor::new(libdeflater::CompressionLvl::new(1).unwrap());
    let mut crc = crc32fast::Hasher::new();
    let mut total: u64 = 0;
    let mut next = noise(0x5EED);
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
                    let back = (next() as usize) % body.len().min(40_000) + 1;
                    let from = body.len() - back;
                    for k in 0..piece {
                        body.push(body[from + k % back]);
                    }
                }
                _ => body.extend((0..piece).map(|_| b"{}\":,0123456789abcdef"[(next() % 21) as usize])),
            }
        }
        body.truncate(target);
        let mut out = vec![0; c.gzip_compress_bound(body.len())];
        let n = c.gzip_compress(&body, &mut out).unwrap();
        crc.update(&out[..n]);
        total += n as u64;
    }
    println!("libdeflate level 1, 600 seeded bodies: crc32 {:#010x}, {} bytes", crc.finalize(), total);
}
