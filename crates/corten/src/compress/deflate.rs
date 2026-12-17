//! gzip at one fast level, in safe Rust: the coder for a body compressed per request
//! ([`super::fast_gzip`]).
//!
//! It began as a port of libdeflate's level 1 (`deflate_compress_fastest` in libdeflate 1.27, MIT
//! licence, whose notice is below) and keeps its block format choices, but finds matches more
//! cheaply, so its bytes are its own; what holds them to deflate is that every answer the tests
//! make is decoded again by flate2:
//!
//! 1. Matches come from a hash table that keeps, in each bucket, the last two positions whose next
//!    four bytes hash there. A body uses its length in buckets, rounded up to a power of two from
//!    2^9 to 2^15, so a short one touches a part of the table its size. The longest of the two is
//!    taken, and a match
//!    of 32 bytes without looking at the second; a match of 12 bytes or fewer is given up for a
//!    longer one at the next byte (one step of lazy matching). The positions a match covers are
//!    not put in the table, but for the next one and the one two bytes before its end. Matches are
//!    at least four bytes long and at most 32,767 back.
//! 2. A block ends after 65,535 bytes (or at the end, when less than 70,535 remain) or 8,192
//!    matches; there is no other block splitting.
//! 3. Each block is written as whichever of dynamic Huffman, the fixed code or stored costs the
//!    fewest bits, counted exactly before it is written; dynamic codes are built from the block's
//!    counts and held to 14 bits (litlen), 15 (offsets) and 7 (the precode).
//! 4. Bodies of 51 bytes or fewer are stored.
//!
//! For one body the bytes are always the same, whatever the coder wrote before.
//!
//! Where libdeflate keeps 16-bit positions and clears its table for every call, this table
//! holds 32-bit positions that keep counting across calls (each call starts a window past the
//! last one's end), so a call starts without clearing it; a position from an earlier call is
//! always out of the window and never read. The table is cleared only when the next call's
//! positions would pass `u32::MAX`: each call takes its length and 32 KiB more of them, so for
//! bodies of 1 to 16 KiB that is every 87,000 to 127,000 answers on one thread. Every match is
//! checked against this call's bytes, so nothing of an earlier body can reach a later one.
//!
//! libdeflate's notice, for the parts that follow it:
//!
//! Copyright 2016 Eric Biggers. Copyright 2024 Google LLC.
//!
//! Permission is hereby granted, free of charge, to any person
//! obtaining a copy of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights to use, copy,
//! modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to
//! permit persons to whom the Software is furnished to do so, subject to the following conditions:
//! The above copyright notice and this permission notice shall be included in all copies or
//! substantial portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
//! KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
//! COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
//! CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE
//! OR OTHER DEALINGS IN THE SOFTWARE.

const WINDOW: u32 = 1 << 15;
const HASH_BITS: u32 = 15;
const BUCKETS: usize = 1 << HASH_BITS;
const REQUIRED_BYTES: usize = 5;
const MAX_MATCH: usize = 258;
const NICE_MATCH: usize = 32;
/// A match this long or shorter is given up for a longer one at the next byte.
const LAZY_MAX: usize = 12;
const SOFT_MAX_BLOCK: usize = 65_535;
const MIN_BLOCK: usize = 5_000;
const SEQ_STORE: usize = 8_192;
const MAX_STORED_ONLY: usize = 51;
/// Larger bodies are left to another coder: positions are 32-bit and keep counting across calls.
pub(crate) const MAX_INPUT: usize = 1 << 30;

const LITLEN_SYMS: usize = 288;
const OFFSET_SYMS: usize = 32;
const PRECODE_SYMS: usize = 19;
const END_OF_BLOCK: usize = 256;
const FIRST_LEN_SYM: usize = 257;
const MAX_LITLEN_LEN: usize = 14;
const MAX_OFFSET_LEN: usize = 15;
const MAX_PRECODE_LEN: usize = 7;

const LENGTH_BASE: [u16; 29] =
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LENGTH_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const OFFSET_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193,
    12289, 16385, 24577,
];
const OFFSET_EXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
const PRECODE_ORDER: [u8; PRECODE_SYMS] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
const PRECODE_EXTRA: [u8; PRECODE_SYMS] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7];

/// Match length (3 to 258) to its slot.
const LENGTH_SLOT: [u8; MAX_MATCH + 1] = {
    let mut table = [0; MAX_MATCH + 1];
    let (mut len, mut slot) = (3, 0);
    while len <= MAX_MATCH {
        while slot + 1 < LENGTH_BASE.len() && LENGTH_BASE[slot + 1] as usize <= len {
            slot += 1;
        }
        table[len] = slot as u8;
        len += 1;
    }
    table
};

/// `offset - 1` to the offset's slot, for offsets up to 256; [`offset_slot`] reads it for the rest.
const OFFSET_SLOT: [u8; 256] = {
    let mut table = [0; 256];
    let (mut offset, mut slot) = (1, 0);
    while offset <= 256 {
        while slot + 1 < OFFSET_BASE.len() && OFFSET_BASE[slot + 1] as usize <= offset {
            slot += 1;
        }
        table[offset - 1] = slot as u8;
        offset += 1;
    }
    table
};

/// Offsets 257 to 32,768 fall in slots 16 to 29, each 128 times as wide as slots 2 to 15.
fn offset_slot(offset: usize) -> usize {
    let n = if offset <= 256 { 0 } else { 7 };
    OFFSET_SLOT[(offset - 1) >> n] as usize + 2 * n
}

/// A run of literals and the match after it (`len` 0: the block's last run).
#[derive(Clone, Copy)]
struct Seq {
    literals: u32,
    len: u16,
    offset: u16,
}

#[derive(Clone)]
struct Codes {
    litlen: [u32; LITLEN_SYMS],
    litlen_lens: [u8; LITLEN_SYMS],
    offset: [u32; OFFSET_SYMS],
    offset_lens: [u8; OFFSET_SYMS],
}

impl Codes {
    const EMPTY: Codes = Codes {
        litlen: [0; LITLEN_SYMS],
        litlen_lens: [0; LITLEN_SYMS],
        offset: [0; OFFSET_SYMS],
        offset_lens: [0; OFFSET_SYMS],
    };

    fn make(&mut self, litlen: &[u32; LITLEN_SYMS], offset: &[u32; OFFSET_SYMS]) {
        make_code(litlen, MAX_LITLEN_LEN, &mut self.litlen_lens, &mut self.litlen);
        make_code(offset, MAX_OFFSET_LEN, &mut self.offset_lens, &mut self.offset);
    }

    /// The code the format fixes (block type 1), built as libdeflate builds it.
    fn fixed() -> Codes {
        let mut litlen = [0; LITLEN_SYMS];
        for (sym, freq) in litlen.iter_mut().enumerate() {
            *freq = match sym {
                0..=143 => 2,
                144..=255 => 1,
                256..=279 => 4,
                _ => 2,
            };
        }
        let mut codes = Codes::EMPTY;
        codes.make(&litlen, &[1; OFFSET_SYMS]);
        codes
    }
}

/// The precode, and the run-length items that write the two codes' lengths with it.
struct Header {
    lens: [u8; LITLEN_SYMS + OFFSET_SYMS],
    items: [u16; LITLEN_SYMS + OFFSET_SYMS],
    items_len: usize,
    freqs: [u32; PRECODE_SYMS],
    codewords: [u32; PRECODE_SYMS],
    code_lens: [u8; PRECODE_SYMS],
    litlen_syms: usize,
    offset_syms: usize,
    explicit_lens: usize,
}

/// One thread's gzip coder: the match table, a block's matches and counts, and the output, all
/// kept from one body to the next (about 332 KiB, most of it the table).
pub(crate) struct Gzip {
    table: Box<[[u32; 2]; BUCKETS]>,
    /// The position of this call's first byte; earlier calls' positions are all below it by at
    /// least the window.
    base: u32,
    seqs: Vec<Seq>,
    litlen_freqs: [u32; LITLEN_SYMS],
    offset_freqs: [u32; OFFSET_SYMS],
    codes: Codes,
    fixed: Codes,
    header: Header,
    len_codewords: [u32; MAX_MATCH + 1],
    len_lens: [u8; MAX_MATCH + 1],
    literal_codes: [u32; 256],
    out: Vec<u8>,
}

impl Gzip {
    pub(crate) fn new() -> Box<Gzip> {
        let table = vec![[0; 2]; BUCKETS].into_boxed_slice().try_into().expect("the table's length");
        Box::new(Gzip {
            table,
            base: WINDOW,
            seqs: Vec::with_capacity(SEQ_STORE + 1),
            litlen_freqs: [0; LITLEN_SYMS],
            offset_freqs: [0; OFFSET_SYMS],
            codes: Codes::EMPTY,
            fixed: Codes::fixed(),
            header: Header {
                lens: [0; LITLEN_SYMS + OFFSET_SYMS],
                items: [0; LITLEN_SYMS + OFFSET_SYMS],
                items_len: 0,
                freqs: [0; PRECODE_SYMS],
                codewords: [0; PRECODE_SYMS],
                code_lens: [0; PRECODE_SYMS],
                litlen_syms: 0,
                offset_syms: 0,
                explicit_lens: 0,
            },
            len_codewords: [0; MAX_MATCH + 1],
            len_lens: [0; MAX_MATCH + 1],
            literal_codes: [0; 256],
            out: Vec::new(),
        })
    }

    /// `data` as a gzip member, or `None` past [`MAX_INPUT`]. The bytes are this call's alone.
    pub(crate) fn encode(&mut self, data: &[u8]) -> Option<&[u8]> {
        if data.len() > MAX_INPUT {
            return None;
        }
        // ID1, ID2, CM (deflate), FLG, MTIME (none), XFL (fastest), OS (unknown), as libdeflate.
        const HEADER: [u8; 10] = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 4, 0xff];
        room(&mut self.out, HEADER.len());
        self.out[..HEADER.len()].copy_from_slice(&HEADER);
        let end = self.deflate(data, HEADER.len());
        let mut crc = flate2::Crc::new();
        crc.update(data);
        room(&mut self.out, end + 8);
        self.out[end..end + 4].copy_from_slice(&crc.sum().to_le_bytes());
        self.out[end + 4..end + 8].copy_from_slice(&(data.len() as u32).to_le_bytes());
        Some(&self.out[..end + 8])
    }

    /// Frees the output space past `keep` bytes, keeping the rest for the next call.
    pub(crate) fn trim(&mut self, keep: usize) {
        if self.out.capacity() > keep {
            self.out.truncate(keep);
            self.out.shrink_to(keep);
        }
    }

    /// The bytes the output space holds allocated.
    #[cfg(test)]
    pub(crate) fn output_capacity(&self) -> usize {
        self.out.capacity()
    }

    /// Starts the next call's positions at `base`, as if that many bytes had gone before.
    /// It may only move positions on, never back over ones the table holds.
    #[cfg(test)]
    fn skip_to(&mut self, base: u32) {
        assert!(base >= self.base);
        self.base = base;
    }

    /// Writes `data` as raw deflate from `out[start]`; returns where it ends.
    fn deflate(&mut self, data: &[u8], start: usize) -> usize {
        let len = data.len();
        if len <= MAX_STORED_ONLY {
            return stored_only(&mut self.out, data, start);
        }
        // Summed in u64, so the guard cannot wrap where `usize` is 32 bits.
        if u64::from(self.base) + len as u64 + 2 * u64::from(WINDOW) > u64::from(u32::MAX) {
            self.table.fill([0; 2]);
            self.base = WINDOW;
        }
        let base = self.base;
        // Moved on first, so the next call's window starts past this one's positions whatever
        // happens here.
        self.base += len as u32 + WINDOW;

        let mut bits = Bits { pos: start, buf: 0, count: 0 };
        let (mut max_len, mut nice_len) = (MAX_MATCH, NICE_MATCH);
        let shift = 32 - table_bits(len);
        let mut at = 0;
        loop {
            let block_start = at;
            let block_end = if len - at < SOFT_MAX_BLOCK + MIN_BLOCK { len } else { at + SOFT_MAX_BLOCK };
            self.litlen_freqs = [0; LITLEN_SYMS];
            self.offset_freqs = [0; OFFSET_SYMS];
            self.seqs.clear();
            let mut literals = 0;
            loop {
                let remaining = len - at;
                if remaining < MAX_MATCH {
                    max_len = remaining;
                    if max_len < REQUIRED_BYTES {
                        for &byte in &data[at..] {
                            self.litlen_freqs[byte as usize] += 1;
                        }
                        literals += remaining as u32;
                        at = len;
                        break;
                    }
                    nice_len = nice_len.min(max_len);
                }
                let (mut found, mut offset) = longest_match(&mut self.table, shift, base, data, at, max_len, nice_len);
                if found != 0 {
                    // One step of lazy matching: a short match is given up for a longer one that
                    // starts at the next byte, which is then a literal. A longer match has the
                    // next position put in the table, as the peek would have.
                    if found <= LAZY_MAX {
                        let rest = len - at - 1;
                        if rest >= REQUIRED_BYTES {
                            let next_max = rest.min(MAX_MATCH);
                            let (next, next_offset) =
                                longest_match(&mut self.table, shift, base, data, at + 1, next_max, nice_len.min(next_max));
                            if next > found {
                                self.litlen_freqs[data[at] as usize] += 1;
                                literals += 1;
                                at += 1;
                                (found, offset) = (next, next_offset);
                            }
                        }
                    } else {
                        insert(&mut self.table, shift, base, data, at + 1);
                    }
                    self.litlen_freqs[FIRST_LEN_SYM + LENGTH_SLOT[found] as usize] += 1;
                    self.offset_freqs[offset_slot(offset)] += 1;
                    self.seqs.push(Seq { literals, len: found as u16, offset: offset as u16 });
                    literals = 0;
                    // The positions inside a match are not put in the table but for the one two
                    // bytes before its end, so a repeat that overlaps the match's tail is found.
                    let tail = at + found - 2;
                    if tail + 4 <= len {
                        insert(&mut self.table, shift, base, data, tail);
                    }
                    at += found;
                } else {
                    self.litlen_freqs[data[at] as usize] += 1;
                    literals += 1;
                    at += 1;
                }
                if at >= block_end || self.seqs.len() >= SEQ_STORE {
                    break;
                }
            }
            self.seqs.push(Seq { literals, len: 0, offset: 0 });
            self.litlen_freqs[END_OF_BLOCK] += 1;
            self.codes.make(&self.litlen_freqs, &self.offset_freqs);
            self.flush_block(&mut bits, &data[block_start..at], at == len);
            if at == len {
                break;
            }
        }
        if bits.count > 0 {
            self.out[bits.pos] = bits.buf as u8;
            bits.pos += 1;
        }
        bits.pos
    }

    /// Writes the block as whichever of dynamic, fixed and stored costs the fewest bits.
    fn flush_block(&mut self, bits: &mut Bits, block: &[u8], last: bool) {
        let header = &mut self.header;
        header.prepare(&self.codes);
        let (litlen, offset) = (&self.litlen_freqs, &self.offset_freqs);

        let mut dynamic = 3 + 5 + 5 + 4 + 3 * header.explicit_lens as u32;
        for sym in 0..PRECODE_SYMS {
            dynamic += header.freqs[sym] * (PRECODE_EXTRA[sym] as u32 + header.code_lens[sym] as u32);
        }
        let mut fixed = 3;
        for sym in 0..256 {
            dynamic += litlen[sym] * self.codes.litlen_lens[sym] as u32;
            fixed += litlen[sym] * if sym < 144 { 8 } else { 9 };
        }
        dynamic += self.codes.litlen_lens[END_OF_BLOCK] as u32;
        fixed += 7;
        for (slot, &extra) in LENGTH_EXTRA.iter().enumerate() {
            let (sym, extra) = (FIRST_LEN_SYM + slot, extra as u32);
            dynamic += litlen[sym] * (extra + self.codes.litlen_lens[sym] as u32);
            fixed += litlen[sym] * (extra + self.fixed.litlen_lens[sym] as u32);
        }
        for slot in 0..OFFSET_EXTRA.len() {
            let extra = OFFSET_EXTRA[slot] as u32;
            dynamic += offset[slot] * (extra + self.codes.offset_lens[slot] as u32);
            fixed += offset[slot] * (extra + 5);
        }
        let stored = 3
            + (bits.count + 3).wrapping_neg() % 8
            + 32
            + 40 * (block.len().div_ceil(0xFFFF) as u32 - 1)
            + 8 * block.len() as u32;
        let best = dynamic.min(fixed).min(stored);
        // Room for the block, and for one more whole word written past its last byte.
        room(&mut self.out, bits.pos + (bits.count + best).div_ceil(8) as usize + 8);
        let out = &mut self.out[..];
        #[cfg(debug_assertions)]
        let started = bits.pos * 8 + bits.count as usize;

        if best == stored {
            #[cfg(test)]
            tests::STORED_AFTER_BITS.with(|seen| seen.set(seen.get() | 1 << bits.count));
            // Ties go to stored, then to the fixed code, as libdeflate breaks them.
            let mut rest = block;
            loop {
                let take = rest.len().min(0xFFFF);
                let is_last = last && take == rest.len();
                out[bits.pos] = ((is_last as u64) << bits.count | bits.buf) as u8;
                bits.pos += 1;
                if bits.count > 5 {
                    out[bits.pos] = 0;
                    bits.pos += 1;
                }
                (bits.buf, bits.count) = (0, 0);
                out[bits.pos..bits.pos + 2].copy_from_slice(&(take as u16).to_le_bytes());
                out[bits.pos + 2..bits.pos + 4].copy_from_slice(&(!(take as u16)).to_le_bytes());
                out[bits.pos + 4..bits.pos + 4 + take].copy_from_slice(&rest[..take]);
                bits.pos += 4 + take;
                rest = &rest[take..];
                if rest.is_empty() {
                    break;
                }
            }
        } else {
            let codes = if best == fixed {
                bits.add(last as u32, 1);
                bits.add(1, 2);
                bits.flush(out);
                &self.fixed
            } else {
                bits.add(last as u32, 1);
                bits.add(2, 2);
                bits.add((header.litlen_syms - 257) as u32, 5);
                bits.add((header.offset_syms - 1) as u32, 5);
                bits.add((header.explicit_lens - 4) as u32, 4);
                bits.add(header.code_lens[PRECODE_ORDER[0] as usize] as u32, 3);
                bits.flush(out);
                for &sym in &PRECODE_ORDER[1..header.explicit_lens] {
                    bits.add(header.code_lens[sym as usize] as u32, 3);
                }
                bits.flush(out);
                for &item in &header.items[..header.items_len] {
                    let sym = (item & 0x1F) as usize;
                    bits.add(header.codewords[sym], header.code_lens[sym] as u32);
                    bits.add((item >> 5) as u32, PRECODE_EXTRA[sym] as u32);
                    bits.flush(out);
                }
                &self.codes
            };
            // A match's length symbol and extra bits as one codeword.
            for len in 3..=MAX_MATCH {
                let slot = LENGTH_SLOT[len] as usize;
                let sym = FIRST_LEN_SYM + slot;
                let extra = (len - LENGTH_BASE[slot] as usize) as u32;
                self.len_codewords[len] = codes.litlen[sym] | extra << codes.litlen_lens[sym];
                self.len_lens[len] = codes.litlen_lens[sym] + LENGTH_EXTRA[slot];
            }
            // A literal's codeword with its length in the top byte, one load each.
            for (byte, packed) in self.literal_codes.iter_mut().enumerate() {
                *packed = codes.litlen[byte] | (codes.litlen_lens[byte] as u32) << 24;
            }
            let literal = |bits: &mut Bits, byte: u8| {
                let packed = self.literal_codes[byte as usize];
                bits.add(packed & 0xFF_FFFF, packed >> 24);
            };
            let mut at = 0;
            for seq in &self.seqs {
                let mut literals = &block[at..at + seq.literals as usize];
                at += literals.len();
                // Four literals of at most 14 bits fit beside the 7 a flush can leave.
                while let [a, b, c, d, rest @ ..] = literals {
                    for &byte in [a, b, c, d] {
                        literal(bits, byte);
                    }
                    bits.flush(out);
                    literals = rest;
                }
                if !literals.is_empty() {
                    for &byte in literals {
                        literal(bits, byte);
                    }
                    bits.flush(out);
                }
                if seq.len == 0 {
                    break;
                }
                // At most 19 + 15 + 13 bits, which fit beside the 7 a flush can leave.
                let (len, offset) = (seq.len as usize, seq.offset as usize);
                bits.add(self.len_codewords[len], self.len_lens[len] as u32);
                let slot = offset_slot(offset);
                bits.add(codes.offset[slot], codes.offset_lens[slot] as u32);
                bits.add((offset - OFFSET_BASE[slot] as usize) as u32, OFFSET_EXTRA[slot] as u32);
                bits.flush(out);
                at += len;
            }
            debug_assert_eq!(at, block.len());
            bits.add(codes.litlen[END_OF_BLOCK], codes.litlen_lens[END_OF_BLOCK] as u32);
            bits.flush(out);
        }
        #[cfg(debug_assertions)]
        debug_assert_eq!(bits.pos * 8 + bits.count as usize - started, best as usize, "the block's counted cost");
    }
}

/// Bits on their way out, least significant first, as deflate packs them.
struct Bits {
    pos: usize,
    buf: u64,
    /// At most 63 between flushes, and at most 7 after one.
    count: u32,
}

impl Bits {
    #[inline(always)]
    fn add(&mut self, bits: u32, n: u32) {
        self.buf |= (bits as u64) << self.count;
        self.count += n;
    }

    /// Writes the whole bytes held. It writes a whole word, so the output has room for eight
    /// bytes past the block's end ([`Gzip::flush_block`]).
    #[inline(always)]
    fn flush(&mut self, out: &mut [u8]) {
        out[self.pos..self.pos + 8].copy_from_slice(&self.buf.to_le_bytes());
        self.pos += (self.count >> 3) as usize;
        self.buf >>= self.count & !7;
        self.count &= 7;
    }
}

/// Grows `out` to at least `len` bytes. What it held before is overwritten before it is read.
fn room(out: &mut Vec<u8>, len: usize) {
    if out.len() < len {
        out.resize(len, 0);
    }
}

/// A body too short to be worth coding, as one stored block (or none, for an empty body).
fn stored_only(out: &mut Vec<u8>, data: &[u8], start: usize) -> usize {
    let len = data.len();
    room(out, start + 5 + len);
    out[start] = 1;
    out[start + 1..start + 3].copy_from_slice(&(len as u16).to_le_bytes());
    out[start + 3..start + 5].copy_from_slice(&(!(len as u16)).to_le_bytes());
    out[start + 5..start + 5 + len].copy_from_slice(data);
    start + 5 + len
}

#[inline(always)]
fn load32(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().expect("four bytes"))
}

/// The bucket of four bytes in a table of `2^(32 - shift)` buckets.
#[inline(always)]
fn hash(seq: u32, shift: u32) -> usize {
    (seq.wrapping_mul(0x1E35_A7BD) >> shift) as usize & (BUCKETS - 1)
}

/// How many bits of hash a body of `len` bytes uses: the smallest table of at least as many
/// buckets as it has bytes, from 2^9 to [`BUCKETS`]. A short body then touches a part of the table
/// its size, not all of it.
fn table_bits(len: usize) -> u32 {
    let mut bits = 9;
    while bits < HASH_BITS && (1 << bits) < len {
        bits += 1;
    }
    bits
}

/// Puts position `at` first in the bucket of its four bytes.
#[inline(always)]
fn insert(table: &mut [[u32; 2]; BUCKETS], shift: u32, base: u32, data: &[u8], at: usize) {
    let entries = &mut table[hash(load32(data, at), shift)];
    entries[1] = entries[0];
    entries[0] = base + at as u32;
}
/// How many bytes from `at` repeat those from `from` (`from < at`), from `len` up to `max_len`.
#[inline(always)]
fn extend(data: &[u8], at: usize, from: usize, len: usize, max_len: usize) -> usize {
    // Both runs checked once here, so the loops below index without checks.
    let (ahead, behind) = (&data[at + len..at + max_len], &data[from + len..from + max_len]);
    let mut same = 0;
    for (a, b) in ahead.as_chunks::<8>().0.iter().zip(behind.as_chunks::<8>().0) {
        let diff = u64::from_le_bytes(*a) ^ u64::from_le_bytes(*b);
        if diff != 0 {
            return len + same + (diff.trailing_zeros() >> 3) as usize;
        }
        same += 8;
    }
    len + same + ahead[same..].iter().zip(&behind[same..]).take_while(|(a, b)| a == b).count()
}

/// The longer of the two matches the bucket of the bytes at `at` holds (0 for none) and its
/// offset, with `at` put first in that bucket. `max_len` must leave five bytes from `at`.
#[inline(always)]
fn longest_match(
    table: &mut [[u32; 2]; BUCKETS],
    shift: u32,
    base: u32,
    data: &[u8],
    at: usize,
    max_len: usize,
    nice_len: usize,
) -> (usize, usize) {
    let cur = base + at as u32;
    // Positions at or below this are a whole window back, or an earlier call's.
    let cutoff = cur - WINDOW;
    let seq = load32(data, at);
    let entries = &mut table[hash(seq, shift)];
    let first = entries[0];
    entries[0] = cur;
    if first <= cutoff {
        return (0, 0);
    }
    let second = entries[1];
    entries[1] = first;
    let (mut best_len, mut best) = (0, at);
    let first = (first - base) as usize;
    if load32(data, first) == seq {
        best_len = extend(data, at, first, 4, max_len);
        best = first;
        if second <= cutoff || best_len >= nice_len {
            return (best_len, at - best);
        }
        let second = (second - base) as usize;
        // `best_len < nice_len <= max_len`, so the four bytes ending past the match are there.
        if load32(data, second) == seq && load32(data, second + best_len - 3) == load32(data, at + best_len - 3) {
            let len = extend(data, at, second, 4, max_len);
            if len > best_len {
                best_len = len;
                best = second;
            }
        }
    } else {
        if second <= cutoff {
            return (0, 0);
        }
        let second = (second - base) as usize;
        if load32(data, second) == seq {
            best_len = extend(data, at, second, 4, max_len);
            best = second;
        }
    }
    (best_len, at - best)
}
impl Header {
    /// The run-length items for the block's two codes and the precode that writes them.
    fn prepare(&mut self, codes: &Codes) {
        self.litlen_syms = LITLEN_SYMS;
        while self.litlen_syms > 257 && codes.litlen_lens[self.litlen_syms - 1] == 0 {
            self.litlen_syms -= 1;
        }
        self.offset_syms = OFFSET_SYMS;
        while self.offset_syms > 1 && codes.offset_lens[self.offset_syms - 1] == 0 {
            self.offset_syms -= 1;
        }
        let total = self.litlen_syms + self.offset_syms;
        self.lens[..self.litlen_syms].copy_from_slice(&codes.litlen_lens[..self.litlen_syms]);
        self.lens[self.litlen_syms..total].copy_from_slice(&codes.offset_lens[..self.offset_syms]);

        self.freqs = [0; PRECODE_SYMS];
        let (lens, freqs, items) = (&self.lens[..total], &mut self.freqs, &mut self.items);
        let mut count = 0;
        let mut item = |value: u16, freqs: &mut [u32; PRECODE_SYMS]| {
            freqs[(value & 0x1F) as usize] += 1;
            items[count] = value;
            count += 1;
        };
        let mut start = 0;
        while start != total {
            let len = lens[start];
            let mut end = start + 1;
            while end != total && lens[end] == len {
                end += 1;
            }
            if len == 0 {
                // 18: 11 to 138 zeroes; 17: 3 to 10.
                while end - start >= 11 {
                    let extra = (end - start - 11).min(0x7F);
                    item(18 | (extra as u16) << 5, freqs);
                    start += 11 + extra;
                }
                if end - start >= 3 {
                    let extra = (end - start - 3).min(7);
                    item(17 | (extra as u16) << 5, freqs);
                    start += 3 + extra;
                }
            } else if end - start >= 4 {
                // The length once, then 16: 3 to 6 more of it.
                item(len as u16, freqs);
                start += 1;
                loop {
                    let extra = (end - start - 3).min(3);
                    item(16 | (extra as u16) << 5, freqs);
                    start += 3 + extra;
                    if end - start < 3 {
                        break;
                    }
                }
            }
            while start != end {
                item(len as u16, freqs);
                start += 1;
            }
        }
        self.items_len = count;
        make_code(&self.freqs, MAX_PRECODE_LEN, &mut self.code_lens, &mut self.codewords);
        self.explicit_lens = PRECODE_SYMS;
        while self.explicit_lens > 4 && self.code_lens[PRECODE_ORDER[self.explicit_lens - 1] as usize] == 0 {
            self.explicit_lens -= 1;
        }
    }
}

const SYMBOL_BITS: u32 = 10;
const SYMBOL_MASK: u32 = (1 << SYMBOL_BITS) - 1;
const FREQ_MASK: u32 = !SYMBOL_MASK;

/// A canonical Huffman code for `freqs` with no codeword over `max_len` bits, as libdeflate makes
/// it (`deflate_make_huffman_code`): `codewords` bit-reversed, as deflate writes them. Unused
/// symbols get length 0, except that a code always has two codewords. `codewords` is also the
/// working space. A block's counts sum to well under 2^22, the most the packing allows.
fn make_code(freqs: &[u32], max_len: usize, lens: &mut [u8], codewords: &mut [u32]) {
    let a = codewords;
    let used = sort_symbols(freqs, lens, a);
    if used < 2 {
        // Two codewords of length 1: '0' for symbol 0 and '1' for the used one (or symbol 1).
        let sym = if used == 1 { (a[0] & SYMBOL_MASK) as usize } else { 0 };
        let other = if sym != 0 { sym } else { 1 };
        a[0] = 0;
        lens[0] = 1;
        a[other] = 1;
        lens[other] = 1;
        return;
    }
    build_tree(a, used);
    let mut len_counts = [0; 16];
    length_counts(a, used - 2, &mut len_counts, max_len);
    // Lengths in decreasing order to the symbols sorted by increasing frequency, then symbol.
    let mut i = 0;
    for len in (1..=max_len).rev() {
        for _ in 0..len_counts[len] {
            lens[(a[i] & SYMBOL_MASK) as usize] = len as u8;
            i += 1;
        }
    }
    let mut next = [0u32; 16];
    for len in 2..=max_len {
        next[len] = (next[len - 1] + len_counts[len - 1]) << 1;
    }
    for (sym, &len) in lens.iter().enumerate().take(freqs.len()) {
        let codeword = next[len as usize];
        next[len as usize] += 1;
        a[sym] = if len == 0 { 0 } else { codeword.reverse_bits() >> (32 - len as u32) };
    }
}

/// The used symbols into `out`, sorted by frequency and then symbol, each as `freq << 10 | sym`;
/// unused symbols get length 0. Returns how many are used.
fn sort_symbols(freqs: &[u32], lens: &mut [u8], out: &mut [u32]) -> usize {
    let n = freqs.len();
    // A counting sort for the low frequencies, with every frequency from `n - 1` up in the last
    // counter, heap-sorted after.
    let mut counters = [0u32; LITLEN_SYMS];
    let counters = &mut counters[..n];
    for &freq in freqs {
        counters[(freq as usize).min(n - 1)] += 1;
    }
    let mut used = 0;
    for counter in &mut counters[1..] {
        let count = *counter;
        *counter = used;
        used += count;
    }
    for (sym, &freq) in freqs.iter().enumerate() {
        if freq != 0 {
            let counter = &mut counters[(freq as usize).min(n - 1)];
            out[*counter as usize] = sym as u32 | freq << SYMBOL_BITS;
            *counter += 1;
        } else {
            lens[sym] = 0;
        }
    }
    heap_sort(&mut out[counters[n - 2] as usize..counters[n - 1] as usize]);
    used as usize
}

fn heap_sort(a: &mut [u32]) {
    let mut len = a.len();
    for root in (1..=len / 2).rev() {
        sift_down(a, len, root);
    }
    while len >= 2 {
        a.swap(0, len - 1);
        len -= 1;
        sift_down(a, len, 1);
    }
}

/// Max-heap order below `parent`, counting from 1 as libdeflate does.
fn sift_down(a: &mut [u32], len: usize, mut parent: usize) {
    let v = a[parent - 1];
    loop {
        let mut child = parent * 2;
        if child > len {
            break;
        }
        if child < len && a[child] > a[child - 1] {
            child += 1;
        }
        if v >= a[child - 1] {
            break;
        }
        a[parent - 1] = a[child - 1];
        parent = child;
    }
    a[parent - 1] = v;
}

/// The Huffman tree's inner nodes, in place over the sorted leaves (`count` of them, at least 2):
/// each node keeps its parent's index above its low ten bits, the last is the root.
fn build_tree(a: &mut [u32], count: usize) {
    let last = count - 1;
    // The next leaf, the next parentless inner node, and the next inner node to make.
    let (mut i, mut b, mut e) = (0, 0, 0);
    loop {
        let freq;
        if i < last && (b == e || (a[i + 1] & FREQ_MASK) <= (a[b] & FREQ_MASK)) {
            freq = (a[i] & FREQ_MASK) + (a[i + 1] & FREQ_MASK);
            i += 2;
        } else if b + 2 <= e && (i > last || (a[b + 1] & FREQ_MASK) < (a[i] & FREQ_MASK)) {
            freq = (a[b] & FREQ_MASK) + (a[b + 1] & FREQ_MASK);
            a[b] = (e as u32) << SYMBOL_BITS | (a[b] & SYMBOL_MASK);
            a[b + 1] = (e as u32) << SYMBOL_BITS | (a[b + 1] & SYMBOL_MASK);
            b += 2;
        } else {
            freq = (a[i] & FREQ_MASK) + (a[b] & FREQ_MASK);
            a[b] = (e as u32) << SYMBOL_BITS | (a[b] & SYMBOL_MASK);
            i += 1;
            b += 1;
        }
        a[e] = freq | (a[e] & SYMBOL_MASK);
        e += 1;
        if e >= last {
            break;
        }
    }
}

/// How many codewords each length gets, from the tree [`build_tree`] made, no length over
/// `max_len`: a node deeper than that goes to the deepest length that still has a leaf to split.
fn length_counts(a: &mut [u32], root: usize, len_counts: &mut [u32; 16], max_len: usize) {
    len_counts[1] = 2;
    a[root] &= SYMBOL_MASK;
    for node in (0..root).rev() {
        let parent = (a[node] >> SYMBOL_BITS) as usize;
        let mut depth = (a[parent] >> SYMBOL_BITS) as usize + 1;
        a[node] = (a[node] & SYMBOL_MASK) | (depth as u32) << SYMBOL_BITS;
        if depth >= max_len {
            depth = max_len;
            loop {
                depth -= 1;
                if len_counts[depth] != 0 {
                    break;
                }
            }
        }
        len_counts[depth] -= 1;
        len_counts[depth + 1] += 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::io::Read;

    thread_local! {
        /// The bits a stored block found waiting in the last byte, one flag a count (0 to 7).
        pub(super) static STORED_AFTER_BITS: Cell<u8> = const { Cell::new(0) };
    }

    fn gunzip(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(bytes).read_to_end(&mut out).unwrap();
        out
    }

    fn noise(len: usize) -> Vec<u8> {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        (0..len)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state as u8
            })
            .collect()
    }

    fn text(len: usize) -> Vec<u8> {
        (0u32..).flat_map(|i| format!("<li id=\"r{i}\">row {}</li>", i % 1013).into_bytes()).take(len).collect()
    }

    /// Bodies of many kinds and lengths from a fixed seed, one after another on one coder, each
    /// decoded again by flate2: lengths around every table size (2^9 to 2^15 bytes), short and
    /// long ones, of noise, runs, a small alphabet and copies of earlier bytes at every distance
    /// in the window. Every tenth is also made on a new coder, which must write the same bytes.
    #[test]
    fn seeded_bodies_of_every_kind_round_trip() {
        let mut state = 0x0DEF_1A7E_5EED_0001u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut coder = Gzip::new();
        for case in 0..3_000 {
            let size = match case % 3 {
                0 => (next() % 600) as usize,
                1 => ((1usize << (9 + next() % 8)) + (next() % 64) as usize).saturating_sub(32),
                _ => (next() % 70_000) as usize,
            };
            let mut body = Vec::with_capacity(size);
            while body.len() < size {
                let piece = (next() % 300) as usize + 1;
                match next() % 4 {
                    0 => body.extend((0..piece).map(|_| next() as u8)),
                    1 => body.extend(std::iter::repeat_n(next() as u8, piece)),
                    2 if !body.is_empty() => {
                        let back = (next() % body.len().min(33_000) as u64) as usize + 1;
                        let from = body.len() - back;
                        for k in 0..piece {
                            body.push(body[from + k % back]);
                        }
                    }
                    _ => body.extend((0..piece).map(|_| b"abcd{}\":,01"[(next() % 11) as usize])),
                }
            }
            body.truncate(size);
            let answer = coder.encode(&body).unwrap().to_vec();
            assert_eq!(gunzip(&answer), body, "case {case}, {size} bytes");
            if case % 10 == 0 {
                assert_eq!(Gzip::new().encode(&body).unwrap(), &answer[..], "case {case}, {size} bytes, on a new coder");
            }
        }
    }

    /// Positions start again, with the table cleared, before a call's would pass `u32::MAX`:
    /// a call that starts just under, at and just past the last start that still fits, and the
    /// call after it, write the same bytes as a new coder does.
    #[test]
    fn positions_start_again_before_they_pass_u32_max() {
        let body = [text(12_000), noise(3_000), text(5_000)].concat();
        let fresh = Gzip::new().encode(&body).unwrap().to_vec();
        assert_eq!(gunzip(&fresh), body);
        // The last start from which this call's positions and the next window still fit.
        let limit = u32::MAX - body.len() as u32 - 2 * WINDOW;
        for start in [limit - 1, limit, limit + 1] {
            let mut coder = Gzip::new();
            coder.encode(&body).unwrap();
            coder.skip_to(start);
            assert_eq!(coder.encode(&body).unwrap(), &fresh[..], "from {start}");
            assert_eq!(coder.base < start, start > limit, "cleared from {start}");
            assert_eq!(coder.encode(&body).unwrap(), &fresh[..], "after {start}");
            assert!(coder.base < start, "cleared after {start}");
        }
    }

    /// A stored block after a coded one that left 6 or 7 bits in its last byte takes a byte more
    /// for its three header bits: text cut at each length over a range, then 70 KB of noise, so
    /// the first block is coded and ends at every bit, and the noise after it is stored.
    #[test]
    fn a_stored_block_follows_a_coded_one_at_every_bit() {
        let (text, noise) = (text(50_096), noise(70_000));
        let mut coder = Gzip::new();
        STORED_AFTER_BITS.set(0);
        for cut in 50_000..=50_096 {
            let body = [&text[..cut], &noise[..]].concat();
            assert_eq!(gunzip(coder.encode(&body).unwrap()), body, "{cut} bytes of text");
        }
        assert_eq!(STORED_AFTER_BITS.get(), 0xFF, "stored blocks found every count of bits waiting");
    }
}
