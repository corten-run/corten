//! Reading JSON into a [`FromJson`] type: a reader for the common case, and serde_json for the rest.
//!
//! The reader takes keys without escapes, the fields a type declares, and skips the others; on
//! anything else (an escaped key, a duplicate or missing field, a struct sent as an array, nesting
//! deeper than 100, a value past the bounds on nesting, a number it does not parse itself) it gives
//! up, and [`from_str`] runs serde_json on the same text. So the value, and every error, is
//! serde_json's, read within the same bounds ([`super::nest`]). A value it skips
//! is validated as serde_json validates one, so it never accepts text serde_json rejects. A
//! `serde_json::Value` is read by the same reader (`any`), escaped keys decoded.
//!
//! An escaped key is left to serde_json on purpose: decoding it here made reading the item API's
//! compact responses 2.4% dearer (callgrind, `read_cost` in `examples/card-market`) for keys a
//! program seldom escapes.

use std::{
    collections::{BTreeMap, HashMap},
    hash::BuildHasher,
};

use serde::de::DeserializeOwned;
use serde_json::{Number, Value};

use super::nest::{self, Inside};
use crate::stack;

/// A type read from JSON by the reader, with serde_json as the fallback: what
/// `#[derive(FromJson)]` implements, with the type's serde `Deserialize`. Read one with
/// [`from_str`] or [`from_slice`].
///
/// A type whose `Deserialize` is written by hand, or derived by serde for an attribute
/// `#[derive(FromJson)]` does not follow, says so with an empty impl, and serde_json reads it
/// through that `Deserialize`: the whole text, or the value's own text inside a derived type.
///
/// ```
/// #[derive(serde::Deserialize, Debug, PartialEq)]
/// struct Page {
///     id: u32,
///     #[serde(flatten)]
///     extra: std::collections::BTreeMap<String, u32>,
/// }
/// impl corten::FromJson for Page {}
///
/// let page: Page = corten::json::from_str(r#"{"id":1,"views":9}"#).unwrap();
/// assert_eq!(page.extra["views"], 9);
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not read from JSON: it is not a `FromJson`",
    note = "derive FromJson on it; a std map whose key is not String (BTreeMap<u32, _>) goes in a #[serde(transparent)] newtype that derives FromJson; a #[derive(Fields)] or #[derive(UrlValue)] type is one already (a generic one where its Deserialize applies) (deriving FromJson beside them is E0119); a type whose Deserialize is written by hand, or by serde for an attribute FromJson refuses, takes `impl corten::FromJson for T {{}}`; a type whose Deserialize borrows from the input cannot be one"
)]
pub trait FromJson: DeserializeOwned {
    /// Whether reading a value of it goes into no other type before an array or object is opened: a
    /// number, text, a list, a struct with named fields. An `Option` or a newtype holding one needs
    /// no count of its own ([`Reader::held`]). False says nothing, so it is always right; true for a
    /// type that can go into itself with no array or object between would leave that uncounted.
    /// Not a public API.
    #[doc(hidden)]
    const __OPENS: bool = false;

    /// Reads the value at the reader's position. Not a public API.
    #[doc(hidden)]
    #[inline]
    fn __read(r: &mut Reader<'_>) -> Result<Self, Fallback> {
        // Alone (or in an `Option` or `Box`), the whole text is this value: give up, and
        // serde_json reads it once. Inside an array or object, serde_json reads its own text.
        if r.depth == 0 {
            return Err(Fallback);
        }
        nest::from_str(r.span()?, r.inside()).map_err(|_| Fallback)
    }
}

/// `s` as a `T`: the same value, or the same error, as `serde_json::from_str`, except that a value
/// read through more than 128 types inside one another (an `Option` holding a value, a newtype), or
/// past 8 levels with more than 1 MiB of stack, is refused. A `Deserialize` that calls this for a
/// value inside its own begins a new read, with bounds of its own.
pub fn from_str<T: FromJson>(s: &str) -> serde_json::Result<T> {
    match fast(s) {
        Some(value) => Ok(value),
        None => nest::from_str(s, Inside::begin()),
    }
}

/// `bytes` as a `T`: the same value, or the same error, as `serde_json::from_slice`, with
/// [`from_str`]'s bounds.
pub fn from_slice<T: FromJson>(bytes: &[u8]) -> serde_json::Result<T> {
    match std::str::from_utf8(bytes) {
        Ok(s) => from_str(s),
        Err(_) => nest::from_slice(bytes),
    }
}

/// The reader alone: `None` where it gives up.
pub(crate) fn fast<T: FromJson>(s: &str) -> Option<T> {
    let mut r = Reader::new(s);
    let value = T::__read(&mut r).ok()?;
    r.end().ok()?;
    Some(value)
}

/// The reader gave up; serde_json reads the text instead. Not a public API.
#[doc(hidden)]
#[derive(Debug)]
pub struct Fallback;

type R<T> = Result<T, Fallback>;

const ONES: u64 = u64::from_ne_bytes([1; 8]);
const HIGH: u64 = ONES << 7;

/// Marks (high bit) the bytes of `x` that end a plain run of string bytes: a control
/// character, `"` or `\`. A borrow can only mark bytes above a real one, so the lowest mark is
/// exact.
#[inline(always)]
fn stops(x: u64) -> u64 {
    let below = |x: u64, n: u8| x.wrapping_sub(ONES * n as u64) & !x;
    (below(x, 0x20) | below(x ^ (ONES * b'"' as u64), 1) | below(x ^ (ONES * b'\\' as u64), 1)) & HIGH
}

/// The first byte at or after `i` that ends a plain run of string bytes (a control character,
/// `"` or `\`), or the end of `b`. Sixteen bytes a step while they last, so the two words'
/// tests overlap, then eight, then one.
#[inline(always)]
fn plain_end(b: &[u8], mut i: usize) -> usize {
    while let Some(chunk) = b.get(i..i + 16) {
        let lo = stops(u64::from_le_bytes(chunk[..8].try_into().expect("eight bytes")));
        let hi = stops(u64::from_le_bytes(chunk[8..].try_into().expect("eight bytes")));
        if lo | hi != 0 {
            return i + if lo != 0 { (lo.trailing_zeros() / 8) as usize } else { 8 + (hi.trailing_zeros() / 8) as usize };
        }
        i += 16;
    }
    if let Some(chunk) = b.get(i..i + 8) {
        let hit = stops(u64::from_le_bytes(chunk.try_into().expect("eight bytes")));
        if hit != 0 {
            return i + (hit.trailing_zeros() / 8) as usize;
        }
        i += 8;
    }
    while i < b.len() && !matches!(b[i], 0..0x20 | b'"' | b'\\') {
        i += 1;
    }
    i
}

/// Past `c` at `i`, or after the whitespace there: the byte is tested first, since JSON written by
/// a program mostly has no whitespace.
#[inline(always)]
fn past(b: &[u8], i: usize, c: u8) -> R<usize> {
    if b.get(i) == Some(&c) {
        return Ok(i + 1);
    }
    let i = ws(b, i);
    if b.get(i) == Some(&c) {
        Ok(i + 1)
    } else {
        Err(Fallback)
    }
}

/// Past the whitespace at `i`. JSON written by a program mostly has none, so the first test
/// is the one that ends the loop.
#[inline(always)]
fn ws(b: &[u8], mut i: usize) -> usize {
    while let Some(&c) = b.get(i) {
        if c > b' ' || !matches!(c, b' ' | b'\n' | b'\r' | b'\t') {
            break;
        }
        i += 1;
    }
    i
}

/// Past the string whose opening quote is before `i`, validated as serde_json validates a
/// string it ignores: it checks an escape's form (and a `\u`'s hex digits), not what it means.
#[inline(always)]
fn string_end(b: &[u8], mut i: usize) -> R<usize> {
    loop {
        i = plain_end(b, i);
        match b.get(i) {
            Some(b'"') => return Ok(i + 1),
            Some(b'\\') => match b.get(i + 1) {
                Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => i += 2,
                Some(b'u') if b.get(i + 2..i + 6).is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit)) => i += 6,
                _ => return Err(Fallback),
            },
            Some(0..0x20) | None => return Err(Fallback),
            Some(_) => i += 1,
        }
    }
}

/// The end of the number at `i`, its grammar checked.
#[inline(always)]
fn number_end(b: &[u8], mut i: usize) -> R<usize> {
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    if b.get(i) == Some(&b'-') {
        i += 1;
    }
    match b.get(i) {
        Some(b'0') => {
            i += 1;
            if digit(i) {
                return Err(Fallback);
            }
        }
        Some(b'1'..=b'9') => {
            i += 1;
            while digit(i) {
                i += 1;
            }
        }
        _ => return Err(Fallback),
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        if !digit(i) {
            return Err(Fallback);
        }
        while digit(i) {
            i += 1;
        }
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if !digit(i) {
            return Err(Fallback);
        }
        while digit(i) {
            i += 1;
        }
    }
    Ok(i)
}

/// The value of each hex digit, and 255 for every other byte.
const HEX: [u8; 256] = {
    let mut values = [255; 256];
    let mut i = 0;
    while i < 16 {
        values[b"0123456789abcdef"[i] as usize] = i as u8;
        values[b"0123456789ABCDEF"[i] as usize] = i as u8;
        i += 1;
    }
    values
};

/// Nesting the reader follows before it gives up (serde_json's limit is 128).
const MAX_DEPTH: u32 = 100;

/// A position in the text being read. Not a public API.
#[doc(hidden)]
pub struct Reader<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
    depth: u32,
    /// The `Option`s and newtypes the value at `i` is inside, but for one directly around each array
    /// or object, which `depth` stands for.
    types: u32,
    /// Where the stack was in use to when the read began ([`stack`]).
    start: stack::At,
}

impl<'a> Reader<'a> {
    fn new(s: &'a str) -> Self {
        Reader { s, b: s.as_bytes(), i: 0, depth: 0, types: 0, start: stack::here() }
    }

    #[inline(always)]
    fn peek(&self) -> u8 {
        self.b.get(self.i).copied().unwrap_or(0)
    }

    #[inline(always)]
    fn ws(&mut self) {
        self.i = ws(self.b, self.i);
    }

    #[inline(always)]
    fn eat(&mut self, c: u8) -> R<()> {
        self.i = past(self.b, self.i, c)?;
        Ok(())
    }

    fn end(&mut self) -> R<()> {
        self.ws();
        if self.i == self.b.len() {
            Ok(())
        } else {
            Err(Fallback)
        }
    }

    /// What the value at the reader's position is inside, for serde_json to go on from.
    #[inline(always)]
    fn inside(&self) -> Inside {
        Inside::of(self.start, self.types + self.depth, self.depth)
    }

    /// One array or object further in, giving up past the reader's bound on them and, more than
    /// [`stack::FREE_LEVELS`] deep, past the one on the stack the read has used.
    #[inline(always)]
    fn open(&mut self, open: u8, close: u8) -> R<bool> {
        self.eat(open)?;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Fallback);
        }
        self.ws();
        if self.peek() == close {
            self.i += 1;
            self.depth -= 1;
            return Ok(false);
        }
        Ok(true)
    }

    /// Before an array or object is read: giving up, for one more than [`stack::FREE_LEVELS`] deep, past
    /// the bounds on types and on the stack the read has used. Apart from `open`, and first in a
    /// type's read, since a call in the middle of one costs every key and item (measured).
    #[inline(always)]
    pub fn level(&self) -> R<()> {
        if self.depth >= stack::FREE_LEVELS as u32 && !self.further() {
            return Err(Fallback);
        }
        Ok(())
    }

    /// Whether an array or object more than [`stack::FREE_LEVELS`] deep may be read. Never inlined, so
    /// that the look is from below the whole frame of the level that asks.
    #[cold]
    #[inline(never)]
    fn further(&self) -> bool {
        self.types + self.depth + 1 < nest::MAX_TYPES as u32 && stack::looks(self.start)
    }

    #[inline(always)]
    fn next(&mut self, close: u8) -> R<bool> {
        self.ws();
        match self.peek() {
            b',' => {
                self.i += 1;
                Ok(true)
            }
            c if c == close => {
                self.i += 1;
                self.depth -= 1;
                Ok(false)
            }
            _ => Err(Fallback),
        }
    }

    /// `{`: false when the object is empty (and closed).
    #[inline]
    pub fn object(&mut self) -> R<bool> {
        self.open(b'{', b'}')
    }

    /// After a member: true at `,` (another follows), false at `}`.
    #[inline]
    pub fn more(&mut self) -> R<bool> {
        self.next(b'}')
    }

    /// `[`: false when the array is empty (and closed).
    #[inline]
    pub fn array(&mut self) -> R<bool> {
        self.open(b'[', b']')
    }

    /// After an item: true at `,`, false at `]`.
    #[inline]
    pub fn more_items(&mut self) -> R<bool> {
        self.next(b']')
    }

    /// A `T` read one type further in (an `Option` holding a value, a newtype), giving up past the
    /// bound on types ([`super::nest`]). One around a type that ends or opens an array or object
    /// ([`FromJson::__OPENS`]) is not counted: each level stands for one, and one is left for a number
    /// or text, so this never reads past the bound; serde_json's reader, which counts each, decides
    /// where this one gives up.
    #[inline(always)]
    pub fn held<T: FromJson>(&mut self) -> R<T> {
        if T::__OPENS {
            return T::__read(self);
        }
        self.enter()?;
        let value = T::__read(self)?;
        self.leave();
        Ok(value)
    }

    #[inline(always)]
    fn enter(&mut self) -> R<()> {
        self.types += 1;
        // The levels up to the eighth are opened without a look at the types.
        if self.types + self.depth.max(stack::FREE_LEVELS as u32) >= nest::MAX_TYPES as u32 {
            return Err(Fallback);
        }
        Ok(())
    }

    #[inline(always)]
    fn leave(&mut self) {
        self.types -= 1;
    }

    /// A key and its colon, as written. An escaped key gives up (serde_json decodes it first).
    #[inline(always)]
    pub fn key(&mut self) -> R<&'a [u8]> {
        self.eat(b'"')?;
        let start = self.i;
        let end = self.plain_run();
        if self.peek() != b'"' {
            return Err(Fallback);
        }
        self.i += 1;
        self.eat(b':')?;
        Ok(&self.b[start..end])
    }

    /// A string without escapes, as written: an enum's variant name. An escaped one gives up.
    #[inline]
    pub fn name(&mut self) -> R<&'a [u8]> {
        self.eat(b'"')?;
        let start = self.i;
        let end = self.plain_run();
        if self.peek() != b'"' {
            return Err(Fallback);
        }
        self.i += 1;
        Ok(&self.b[start..end])
    }

    /// Moves past the bytes of a string that need no attention; returns where it stopped.
    #[inline(always)]
    fn plain_run(&mut self) -> usize {
        self.i = plain_end(self.b, self.i);
        self.i
    }

    fn hex4(&mut self) -> R<u16> {
        let Some(&[a, b, c, d]) = self.b.get(self.i..self.i + 4) else { return Err(Fallback) };
        let [a, b, c, d] = [a, b, c, d].map(|digit| HEX[digit as usize]);
        if a | b | c | d > 15 {
            return Err(Fallback);
        }
        self.i += 4;
        Ok((a as u16) << 12 | (b as u16) << 8 | (c as u16) << 4 | d as u16)
    }

    /// A string after its opening quote, decoded into `out`. A lone surrogate gives up.
    fn string_body(&mut self, out: &mut String) -> R<()> {
        loop {
            // Text outside ASCII is often escape after escape.
            if self.peek() != b'\\' {
                let start = self.i;
                let end = self.plain_run();
                out.push_str(&self.s[start..end]);
            }
            match self.peek() {
                b'"' => {
                    self.i += 1;
                    return Ok(());
                }
                b'\\' => {
                    self.i += 1;
                    let c = self.peek();
                    self.i += 1;
                    out.push(match c {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => match self.hex4()? {
                            hi @ 0xD800..=0xDBFF => {
                                if self.b.get(self.i..self.i + 2) != Some(b"\\u") {
                                    return Err(Fallback);
                                }
                                self.i += 2;
                                let lo = self.hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&lo) {
                                    return Err(Fallback);
                                }
                                char::from_u32(0x10000 + ((hi as u32 - 0xD800) << 10) + (lo as u32 - 0xDC00)).ok_or(Fallback)?
                            }
                            0xDC00..=0xDFFF => return Err(Fallback),
                            c => char::from_u32(c as u32).ok_or(Fallback)?,
                        },
                        _ => return Err(Fallback),
                    });
                }
                _ => return Err(Fallback), // a control character, or the end of the text
            }
        }
    }

    #[inline]
    fn string(&mut self) -> R<String> {
        self.eat(b'"')?;
        let start = self.i;
        let end = self.plain_run();
        if self.peek() == b'"' {
            self.i += 1;
            return Ok(self.s[start..end].to_owned());
        }
        let mut out = String::with_capacity(end - start + 16);
        out.push_str(&self.s[start..end]);
        self.string_body(&mut out)?;
        Ok(out)
    }

    /// A number at the position (whitespace already skipped), its grammar checked; returns its
    /// text.
    #[inline]
    fn number(&mut self) -> R<&'a str> {
        let start = self.i;
        let end = number_end(self.b, start)?;
        self.i = end;
        Ok(&self.s[start..end])
    }

    /// An integer literal, the way serde_json reads one into an integer type: `-0` is a float to
    /// it, and so is anything with a fraction or exponent; those give up.
    #[inline]
    fn integer<T: std::str::FromStr>(&mut self) -> R<T> {
        self.ws();
        let text = self.number()?;
        if text == "-0" || text.bytes().any(|b| matches!(b, b'.' | b'e' | b'E')) {
            return Err(Fallback);
        }
        text.parse().map_err(|_| Fallback)
    }

    fn word(&mut self, w: &[u8]) -> R<()> {
        if self.b[self.i..].starts_with(w) {
            self.i += w.len();
            Ok(())
        } else {
            Err(Fallback)
        }
    }

    /// `null` is next: taken, true.
    #[inline]
    pub fn null(&mut self) -> bool {
        self.ws();
        self.word(b"null").is_ok()
    }

    /// Skips any value, validating it as serde_json does when it ignores one. Most skipped values
    /// are scalars, read here; an array or an object goes to [`Reader::skip_nested`].
    #[inline(always)]
    pub fn skip(&mut self) -> R<()> {
        let b = self.b;
        let i = ws(b, self.i);
        self.i = match b.get(i) {
            Some(b'"') => string_end(b, i + 1)?,
            Some(b'{' | b'[') => {
                self.i = i;
                return self.skip_nested();
            }
            Some(b't') if b.get(i..i + 4) == Some(b"true") => i + 4,
            Some(b'f') if b.get(i..i + 5) == Some(b"false") => i + 5,
            Some(b'n') if b.get(i..i + 4) == Some(b"null") => i + 4,
            _ => number_end(b, i)?,
        };
        Ok(())
    }

    /// Skips an array or an object: one loop over the text with the open containers as bits
    /// (1 = object), no recursion and nothing decoded.
    #[inline(never)]
    fn skip_nested(&mut self) -> R<()> {
        let b = self.b;
        let mut i = self.i;
        let mut stack: u128 = 0;
        let start_depth = self.depth;
        let mut depth = start_depth;
        macro_rules! ws {
            () => {
                i = ws(b, i);
            };
        }
        // After a string's opening quote.
        macro_rules! string {
            () => {
                i = string_end(b, i)?;
            };
        }
        macro_rules! key {
            () => {
                i = past(b, i, b'"')?;
                string!();
                i = past(b, i, b':')?;
            };
        }
        'value: loop {
            ws!();
            match b.get(i) {
                Some(b'"') => {
                    i += 1;
                    string!();
                }
                Some(&open @ (b'{' | b'[')) => {
                    i += 1;
                    depth += 1;
                    if depth > MAX_DEPTH {
                        return Err(Fallback);
                    }
                    let object = open == b'{';
                    stack = stack << 1 | object as u128;
                    ws!();
                    if b.get(i) == Some(if object { &b'}' } else { &b']' }) {
                        i += 1;
                        depth -= 1;
                        stack >>= 1;
                    } else {
                        if object {
                            key!();
                        }
                        continue 'value;
                    }
                }
                Some(b't') if b.get(i..i + 4) == Some(b"true") => i += 4,
                Some(b'f') if b.get(i..i + 5) == Some(b"false") => i += 5,
                Some(b'n') if b.get(i..i + 4) == Some(b"null") => i += 4,
                _ => i = number_end(b, i)?,
            }
            // After a value: close containers, or go on to the next member or item.
            loop {
                if depth == start_depth {
                    self.i = i;
                    return Ok(());
                }
                ws!();
                let object = stack & 1 == 1;
                match b.get(i) {
                    Some(b',') => {
                        i += 1;
                        if object {
                            key!();
                        }
                        continue 'value;
                    }
                    Some(b'}') if object => {}
                    Some(b']') if !object => {}
                    _ => return Err(Fallback),
                }
                i += 1;
                depth -= 1;
                stack >>= 1;
            }
        }
    }

    /// The next value's text, validated: for serde_json to read one field.
    #[inline]
    fn span(&mut self) -> R<&'a str> {
        self.ws();
        let start = self.i;
        self.skip()?;
        Ok(&self.s[start..self.i])
    }
}

impl FromJson for String {
    const __OPENS: bool = true;

    #[inline]
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        r.string()
    }
}

impl FromJson for crate::i18n::Day {
    const __OPENS: bool = true;

    /// `"2026-09-02"`; anything else falls back to serde_json for its error.
    #[inline]
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        r.string()?.parse().map_err(|_| Fallback)
    }
}

impl FromJson for bool {
    const __OPENS: bool = true;

    #[inline]
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        r.ws();
        match r.peek() {
            b't' => r.word(b"true").map(|()| true),
            b'f' => r.word(b"false").map(|()| false),
            _ => Err(Fallback),
        }
    }
}

impl FromJson for char {
    const __OPENS: bool = true;

    fn __read(r: &mut Reader<'_>) -> R<Self> {
        let s = r.string()?;
        let mut chars = s.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Ok(c),
            _ => Err(Fallback),
        }
    }
}

impl FromJson for () {
    const __OPENS: bool = true;

    fn __read(r: &mut Reader<'_>) -> R<Self> {
        if r.null() {
            Ok(())
        } else {
            Err(Fallback)
        }
    }
}

macro_rules! integers {
    ($($t:ty),*) => {$(
        impl FromJson for $t {
            const __OPENS: bool = true;

            #[inline]
            fn __read(r: &mut Reader<'_>) -> R<Self> {
                r.integer()
            }
        }
    )*};
}
integers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

impl FromJson for f64 {
    const __OPENS: bool = true;

    /// A plain integer becomes the float serde_json makes of it (`n as f64`); any other number is
    /// parsed by serde_json, whose float parsing rounds its own way.
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        r.ws();
        let text = r.number()?;
        if text.len() <= 19 && text.bytes().all(|b| b.is_ascii_digit()) {
            return text.parse::<u64>().map(|n| n as f64).map_err(|_| Fallback);
        }
        serde_json::from_str(text).map_err(|_| Fallback)
    }
}

impl FromJson for f32 {
    const __OPENS: bool = true;

    fn __read(r: &mut Reader<'_>) -> R<Self> {
        r.ws();
        let text = r.number()?;
        serde_json::from_str(text).map_err(|_| Fallback)
    }
}

impl<T: FromJson> FromJson for Option<T> {
    #[inline]
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        if r.null() {
            Ok(None)
        } else {
            r.held::<T>().map(Some)
        }
    }
}

impl<T: FromJson> FromJson for Box<T> {
    const __OPENS: bool = T::__OPENS;

    #[inline]
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        T::__read(r).map(Box::new)
    }
}

/// Text, read as a `String` is and moved into place.
impl FromJson for Box<str> {
    const __OPENS: bool = true;

    #[inline]
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        String::__read(r).map(Box::from)
    }
}

/// A path, read as a `PathBuf` is and moved into place.
impl FromJson for Box<std::path::Path> {
    const __OPENS: bool = true;

    #[inline]
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        std::path::PathBuf::__read(r).map(std::path::PathBuf::into_boxed_path)
    }
}

/// A list, read as a `Vec` is and moved into place.
impl<T: FromJson> FromJson for Box<[T]> {
    const __OPENS: bool = true;

    #[inline]
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        Vec::<T>::__read(r).map(Box::from)
    }
}

/// Read as its item, as serde's `rc` feature reads it (an app turns that feature on to read one),
/// for an item that is a `FromJson`, `str`, `Path`, `[T]` of a `FromJson`, or (feature `types`)
/// `RawValue`.
impl<T: __private::Shared + ?Sized> FromJson for std::sync::Arc<T>
where
    std::sync::Arc<T>: DeserializeOwned,
{
    #[inline]
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        T::__read_arc(r)
    }
}

/// Read as its item, as serde's `rc` feature reads it (an app turns that feature on to read one),
/// for an item that is a `FromJson`, `str`, `Path`, `[T]` of a `FromJson`, or (feature `types`)
/// `RawValue`.
impl<T: __private::Shared + ?Sized> FromJson for std::rc::Rc<T>
where
    std::rc::Rc<T>: DeserializeOwned,
{
    #[inline]
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        T::__read_rc(r)
    }
}

/// Read as its owned form, as serde reads a `Cow`.
impl<T: ToOwned + ?Sized> FromJson for std::borrow::Cow<'_, T>
where
    T::Owned: FromJson,
{
    #[inline]
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        T::Owned::__read(r).map(std::borrow::Cow::Owned)
    }
}

impl<T: FromJson> FromJson for Vec<T> {
    const __OPENS: bool = true;

    fn __read(r: &mut Reader<'_>) -> R<Self> {
        r.level()?;
        let mut out = Vec::new();
        if r.array()? {
            loop {
                out.push(T::__read(r)?);
                if !r.more_items()? {
                    break;
                }
            }
        }
        Ok(out)
    }
}

/// An object's members into a map; a key written twice keeps its last value, as serde's maps do.
fn map<V: FromJson>(r: &mut Reader<'_>, mut insert: impl FnMut(String, V)) -> R<()> {
    r.level()?;
    if r.object()? {
        loop {
            let key = r.string()?;
            r.eat(b':')?;
            insert(key, V::__read(r)?);
            if !r.more()? {
                break;
            }
        }
    }
    Ok(())
}

impl<V: FromJson> FromJson for BTreeMap<String, V> {
    const __OPENS: bool = true;

    fn __read(r: &mut Reader<'_>) -> R<Self> {
        let mut out = BTreeMap::new();
        map(r, |k, v| {
            out.insert(k, v);
        })?;
        Ok(out)
    }
}

impl<V: FromJson, S: BuildHasher + Default> FromJson for HashMap<String, V, S> {
    const __OPENS: bool = true;

    fn __read(r: &mut Reader<'_>) -> R<Self> {
        let mut out = HashMap::with_hasher(S::default());
        map(r, |k, v| {
            out.insert(k, v);
        })?;
        Ok(out)
    }
}

/// An object read whole, as `Value`'s object: a map whose values are any JSON.
impl FromJson for serde_json::Map<String, Value> {
    const __OPENS: bool = true;

    fn __read(r: &mut Reader<'_>) -> R<Self> {
        let mut out = serde_json::Map::new();
        map(r, |k, v| {
            out.insert(k, v);
        })?;
        Ok(out)
    }
}

/// A `Value`'s object. One whose first key is a name serde_json keeps for itself gives up: with its
/// feature `raw_value` or `arbitrary_precision`, it reads such an object as something else.
fn any_object(r: &mut Reader<'_>, slot: &mut Value) -> R<()> {
    r.level()?;
    let mut out = serde_json::Map::new();
    if r.object()? {
        let mut key = r.string()?;
        if key.starts_with("$serde_json::private::") {
            return Err(Fallback);
        }
        loop {
            r.eat(b':')?;
            any(r, out.entry(key).or_insert(Value::Null))?;
            if !r.more()? {
                break;
            }
            key = r.string()?;
        }
    }
    *slot = Value::Object(out);
    Ok(())
}

/// A `Value`'s array.
fn any_array(r: &mut Reader<'_>, slot: &mut Value) -> R<()> {
    r.level()?;
    let mut out = Vec::new();
    if r.array()? {
        loop {
            out.push(Value::Null);
            any(r, out.last_mut().expect("just pushed"))?;
            if !r.more_items()? {
                break;
            }
        }
    }
    *slot = Value::Array(out);
    Ok(())
}

/// Ten to each power a fraction of 15 digits can have.
const TENS: [f64; 16] = [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15];

/// Whether serde_json keeps a `Number` as the text it was written as (its feature
/// `arbitrary_precision`), which makes it a `String` and nothing else.
const KEEPS_TEXT: bool = size_of::<Number>() == size_of::<String>();

/// A number as serde_json holds it. Read in one pass: an integer of at most 18 digits, which fits
/// either of its integers, and a fraction of at most 15 digits without an exponent, whose digits and
/// power of ten are both exact in an `f64`, so that one division rounds it correctly. Any other number
/// goes through serde_json's own parser.
#[inline(always)]
fn any_number(r: &mut Reader<'_>) -> R<Number> {
    let digits = |mut i: usize, mut n: u64| {
        while let Some(digit) = r.b.get(i).map(|b| b.wrapping_sub(b'0')).filter(|digit| *digit < 10) {
            n = n.wrapping_mul(10).wrapping_add(digit as u64);
            i += 1;
        }
        (i, n)
    };
    let negative = r.peek() == b'-';
    let first = r.i + negative as usize;
    let (whole, n) = digits(first, 0);
    let well_formed = whole - first == 1 || (whole > first && r.b[first] != b'0');
    match r.b.get(whole) {
        Some(b'.') if well_formed && !KEEPS_TEXT => {
            let (end, n) = digits(whole + 1, n);
            let places = end - whole - 1;
            if places > 0 && end - first <= 16 && !matches!(r.b.get(end), Some(b'e' | b'E')) {
                r.i = end;
                let n = n as f64 / TENS[places];
                return Number::from_f64(if negative { -n } else { n }).ok_or(Fallback);
            }
        }
        Some(b'.' | b'e' | b'E') => {}
        // `-0` is a float to serde_json.
        _ if well_formed && whole - first <= 18 && !(negative && n == 0) => {
            r.i = whole;
            return Ok(if negative { Number::from(-(n as i64)) } else { Number::from(n) });
        }
        _ => {}
    }
    r.number()?.parse().map_err(|_| Fallback)
}

/// Any value, made where it is kept: one returned and then moved there is written a field at a time and
/// read back at once as a whole, which the processor waits for.
fn any(r: &mut Reader<'_>, slot: &mut Value) -> R<()> {
    r.ws();
    match r.peek() {
        b'"' => *slot = Value::String(r.string()?),
        b'{' => return any_object(r, slot),
        b'[' => return any_array(r, slot),
        b'n' => {
            r.word(b"null")?;
            *slot = Value::Null;
        }
        b't' => {
            r.word(b"true")?;
            *slot = Value::Bool(true);
        }
        b'f' => {
            r.word(b"false")?;
            *slot = Value::Bool(false);
        }
        _ => *slot = Value::Number(any_number(r)?),
    }
    Ok(())
}

macro_rules! by_serde {
    ($($t:ty),*) => {$(
        /// Read by serde_json, as its `Deserialize` reads it.
        impl FromJson for $t {
            const __OPENS: bool = true;
        }
    )*};
}
by_serde!(
    std::path::PathBuf,
    std::net::IpAddr,
    std::net::Ipv4Addr,
    std::net::Ipv6Addr,
    std::net::SocketAddr,
    std::net::SocketAddrV4,
    std::net::SocketAddrV6,
    std::time::Duration,
    std::time::SystemTime,
    std::num::NonZeroU8,
    std::num::NonZeroU16,
    std::num::NonZeroU32,
    std::num::NonZeroU64,
    std::num::NonZeroU128,
    std::num::NonZeroUsize,
    std::num::NonZeroI8,
    std::num::NonZeroI16,
    std::num::NonZeroI32,
    std::num::NonZeroI64,
    std::num::NonZeroI128,
    std::num::NonZeroIsize,
    serde_json::Number
);

/// Read as `null`, as serde reads it.
impl<T: ?Sized> FromJson for std::marker::PhantomData<T> {}

/// Read by serde_json, as serde reads a 128-bit integer.
impl FromJson for u128 {}

/// Read by serde_json, as serde reads a 128-bit integer.
impl FromJson for i128 {}

/// Read by serde_json, as serde reads a set.
impl<T: FromJson> FromJson for std::collections::BTreeSet<T> where Self: DeserializeOwned {}

/// Read by serde_json, as serde reads a set.
impl<T: FromJson, S> FromJson for std::collections::HashSet<T, S> where Self: DeserializeOwned {}

/// Read by serde_json, as serde reads a list.
impl<T: FromJson> FromJson for std::collections::VecDeque<T> where Self: DeserializeOwned {}

/// Read by serde_json, as serde reads an array of exactly `N` items.
impl<T: FromJson, const N: usize> FromJson for [T; N] where Self: DeserializeOwned {}

macro_rules! tuples {
    ($(($($n:ident),*)),*) => {$(
        /// Read by serde_json, as serde reads a tuple: an array of exactly its items.
        impl<$($n: FromJson),*> FromJson for ($($n,)*) {}
    )*};
}
tuples!((A), (A, B), (A, B, C), (A, B, C, D), (A, B, C, D, E), (A, B, C, D, E, F));

/// The value's JSON text, kept as it is.
#[cfg(feature = "types")]
impl FromJson for Box<serde_json::value::RawValue> {}

impl FromJson for Value {
    const __OPENS: bool = true;

    /// As serde_json reads one, by the readers a derived type's fields use.
    fn __read(r: &mut Reader<'_>) -> R<Self> {
        let mut out = Value::Null;
        any(r, &mut out)?;
        Ok(out)
    }
}

/// Used by the code `#[derive(FromJson)]` generates. Not a public API.
#[doc(hidden)]
pub mod __private {
    use std::marker::PhantomData;

    use serde::de::DeserializeOwned;

    use serde::de::{Deserializer, Visitor};

    pub use super::{Fallback, Reader};
    use super::{FromJson, R};

    /// What an `Arc` or `Rc` of it is read through: a `FromJson`, text, a path, a list or (feature
    /// `types`) a `RawValue`. Not a public API.
    pub trait Shared {
        fn __read_arc(r: &mut Reader<'_>) -> R<std::sync::Arc<Self>>;
        fn __read_rc(r: &mut Reader<'_>) -> R<std::rc::Rc<Self>>;
    }

    impl<T: FromJson> Shared for T {
        #[inline]
        fn __read_arc(r: &mut Reader<'_>) -> R<std::sync::Arc<Self>> {
            T::__read(r).map(std::sync::Arc::new)
        }

        #[inline]
        fn __read_rc(r: &mut Reader<'_>) -> R<std::rc::Rc<Self>> {
            T::__read(r).map(std::rc::Rc::new)
        }
    }

    impl Shared for str {
        #[inline]
        fn __read_arc(r: &mut Reader<'_>) -> R<std::sync::Arc<Self>> {
            String::__read(r).map(std::sync::Arc::from)
        }

        #[inline]
        fn __read_rc(r: &mut Reader<'_>) -> R<std::rc::Rc<Self>> {
            String::__read(r).map(std::rc::Rc::from)
        }
    }

    impl Shared for std::path::Path {
        #[inline]
        fn __read_arc(r: &mut Reader<'_>) -> R<std::sync::Arc<Self>> {
            std::path::PathBuf::__read(r).map(std::sync::Arc::from)
        }

        #[inline]
        fn __read_rc(r: &mut Reader<'_>) -> R<std::rc::Rc<Self>> {
            std::path::PathBuf::__read(r).map(std::rc::Rc::from)
        }
    }

    /// Read as a `Box<RawValue>` and moved behind the pointer, as serde's `rc` reads one.
    #[cfg(feature = "types")]
    impl Shared for serde_json::value::RawValue {
        #[inline]
        fn __read_arc(r: &mut Reader<'_>) -> R<std::sync::Arc<Self>> {
            Box::<serde_json::value::RawValue>::__read(r).map(std::sync::Arc::from)
        }

        #[inline]
        fn __read_rc(r: &mut Reader<'_>) -> R<std::rc::Rc<Self>> {
            Box::<serde_json::value::RawValue>::__read(r).map(std::rc::Rc::from)
        }
    }

    impl<T: FromJson> Shared for [T] {
        #[inline]
        fn __read_arc(r: &mut Reader<'_>) -> R<std::sync::Arc<Self>> {
            Vec::<T>::__read(r).map(std::sync::Arc::from)
        }

        #[inline]
        fn __read_rc(r: &mut Reader<'_>) -> R<std::rc::Rc<Self>> {
            Vec::<T>::__read(r).map(std::rc::Rc::from)
        }
    }

    /// `s` read by the reader alone, `None` where it gives up: for tests that show the reader
    /// read a type itself rather than hand it to serde_json.
    pub fn alone<T: FromJson>(s: &str) -> Option<T> {
        super::fast(s)
    }

    /// A field that is not in the object and has no default: what serde makes of it, which is
    /// `None` for an `Option` and an error (so serde_json reads the text) for anything else.
    pub fn missing<T: DeserializeOwned>() -> R<T> {
        struct Missing;
        impl<'de> Deserializer<'de> for Missing {
            type Error = serde::de::value::Error;
            fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
                Err(serde::de::Error::custom("missing field"))
            }
            fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
                visitor.visit_none()
            }
            serde::forward_to_deserialize_any! {
                bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit
                unit_struct newtype_struct seq tuple tuple_struct map struct enum identifier ignored_any
            }
        }
        T::deserialize(Missing).map_err(|_| Fallback)
    }

    // A field's type picks `ViaFromJson` when it implements FromJson (it matches without an
    // extra reference) and falls back to `ViaDeserialize`, which hands serde_json the field's text.
    pub struct Read<T>(PhantomData<fn() -> T>);

    impl<T> Read<T> {
        #[inline(always)]
        pub fn new() -> Self {
            Read(PhantomData)
        }
    }

    impl<T> Default for Read<T> {
        fn default() -> Self {
            Self::new()
        }
    }

    pub trait ViaFromJson {
        type Out;
        fn __read(&self, r: &mut Reader<'_>) -> R<Self::Out>;
        /// The same one type further in: a newtype's or a transparent struct's.
        fn __held(&self, r: &mut Reader<'_>) -> R<Self::Out>;
    }

    impl<T: FromJson> ViaFromJson for Read<T> {
        type Out = T;
        #[inline(always)]
        fn __read(&self, r: &mut Reader<'_>) -> R<T> {
            T::__read(r)
        }
        #[inline(always)]
        fn __held(&self, r: &mut Reader<'_>) -> R<T> {
            r.held::<T>()
        }
    }

    pub trait ViaDeserialize {
        type Out;
        fn __read(&self, r: &mut Reader<'_>) -> R<Self::Out>;
        fn __held(&self, r: &mut Reader<'_>) -> R<Self::Out>;
    }

    /// The field's text, validated and at most 100 deep, read alone by serde_json inside the types
    /// the reader is in: what serde_json makes of it inside the whole text (a raw value is the
    /// same slice).
    impl<T: DeserializeOwned> ViaDeserialize for &Read<T> {
        type Out = T;
        fn __read(&self, r: &mut Reader<'_>) -> R<T> {
            super::nest::from_str(r.span()?, r.inside()).map_err(|_| Fallback)
        }
        fn __held(&self, r: &mut Reader<'_>) -> R<T> {
            r.enter()?;
            let value = self.__read(r)?;
            r.leave();
            Ok(value)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use serde::Deserialize;
    use serde_json::Value;

    use super::{fast, from_slice, from_str};
    use crate::json::FromJson;

    /// `text` read by `from_str` is serde_json's answer: the same value, or an error with the
    /// same message. Returns whether the reader took it itself.
    fn same<T: FromJson + PartialEq + std::fmt::Debug>(text: &str) -> bool {
        let ours = from_str::<T>(text);
        let theirs = serde_json::from_str::<T>(text);
        match (&ours, &theirs) {
            (Ok(a), Ok(b)) => assert_eq!(a, b, "{text}"),
            (Err(a), Err(b)) => assert_eq!(a.to_string(), b.to_string(), "{text}"),
            _ => panic!("from_str {ours:?} but serde_json {theirs:?} on {text}"),
        }
        let rejected = theirs.is_err();
        let from_bytes = from_slice::<T>(text.as_bytes()).map_err(|e| e.to_string());
        assert_eq!(from_bytes, theirs.map_err(|e| e.to_string()), "{text}");
        let took = fast::<T>(text).is_some();
        assert!(!(took && rejected), "the reader accepted what serde_json rejects: {text}");
        took
    }

    #[derive(Debug, PartialEq, FromJson)]
    struct Line {
        id: String,
        #[serde(rename = "qty", alias = "quantity")]
        count: u32,
        price: f64,
        note: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        #[serde(default = "seven")]
        seven: i64,
        #[serde(skip_deserializing)]
        cache: u8,
        extra: Value,
        r#type: Kind,
    }

    fn seven() -> i64 {
        7
    }

    #[derive(Debug, PartialEq, FromJson)]
    #[serde(rename_all = "kebab-case")]
    enum Kind {
        Card,
        #[serde(alias = "box")]
        SealedBox,
        #[serde(rename = "other!")]
        Other,
    }

    #[derive(Debug, PartialEq, Default, FromJson)]
    #[serde(default, rename_all = "camelCase")]
    struct Page {
        item_count: i32,
        title: String,
        lines: Vec<Line>,
        by_id: BTreeMap<String, u8>,
        counts: HashMap<String, Option<bool>>,
        inner: Option<Box<Page>>,
        letter: char,
        pair: Pair,
        id: Id,
        nothing: Unit,
        any: Vec<Value>,
        date: Foreign,
    }

    /// A container default from a path, read over: a field's own default wins where the object
    /// leaves it out, and a skipped field keeps the container's value unless it has its own.
    #[derive(Debug, PartialEq, FromJson)]
    #[serde(default = "shelf")]
    struct Shelf {
        name: String,
        #[serde(default = "seven")]
        size: i64,
        #[serde(skip)]
        kept: u8,
        #[serde(skip_deserializing, default = "seven")]
        own: i64,
        #[serde(alias = "labels")]
        tags: Vec<String>,
    }

    fn shelf() -> Shelf {
        Shelf { name: "shelf".into(), size: 3, kept: 9, own: 4, tags: vec!["t".into()] }
    }

    #[derive(Debug, PartialEq, Default, FromJson)]
    struct Pair(i8, String);

    #[derive(Debug, PartialEq, Default, FromJson)]
    struct Id(u64);

    #[derive(Debug, PartialEq, Default, FromJson)]
    struct Unit;

    /// A type that only implements Deserialize: read by serde_json from its own text.
    #[derive(Debug, PartialEq, Default, Deserialize)]
    struct Foreign {
        y: u16,
        m: u8,
    }

    /// A `Deserialize` serde writes for an attribute the derive does not follow, made `FromJson`
    /// by an empty impl: read by serde_json, alone or as a field.
    #[derive(Debug, PartialEq, Deserialize)]
    struct Flat {
        id: u8,
        #[serde(flatten)]
        rest: BTreeMap<String, u8>,
    }

    impl FromJson for Flat {}

    #[derive(Debug, PartialEq, FromJson)]
    struct Holds {
        flat: Flat,
        list: Vec<Flat>,
    }

    /// A whole `Value` (or one in an `Option` or `Box`) is serde_json's own read of the text,
    /// taken at once; inside an array or a map the reader finds its end first. Either way the
    /// value or the error is serde_json's, at every depth around the reader's 100 levels and
    /// the 127 serde_json reads.
    #[test]
    fn a_value_is_serde_json_s_alone_and_inside() {
        let deep = |levels: usize| format!("{}{}", "[".repeat(levels), "]".repeat(levels));
        let mut texts = vec![
            r#"{"a":[1,{"b":"é"}],"c":-0.5e3}"#.to_string(),
            " [ 1 , [ ] , { } ] \n".into(),
            "[]".into(),
            "{}".into(),
            r#"{"a":1} x"#.into(),
            "[1,2]]".into(),
            r#"{"a":[1,}"#.into(),
            r#"{"a":"\x"}"#.into(),
            "[".into(),
            r#"{"a":1,"a":2}"#.into(),
            // Lone surrogates, leading and trailing, and a pair.
            r#"["\ud800"]"#.into(),
            r#"{"a":"\udc00"}"#.into(),
            r#"{"a":"\ud83d\ude00\u00e9\u004aB\\u00e9\ud83d\ude00"}"#.into(),
            r#"["\u12g4"]"#.into(),
            r#"["\ud83d\ud83d"]"#.into(),
            r#"["\ud83dx"]"#.into(),
            r#"["\u12"#.into(),
            // Keys with an escape, and an escape after plain text.
            r#"{"\u00e9\n":{"a\\b":"plain text and then \u00e9 and more\t"}}"#.into(),
            // Every kind of number, at and past the ends of the integers.
            "[0,-0,-1,7,18446744073709551615,18446744073709551616,-9223372036854775808,-9223372036854775809]".into(),
            "[0.0,-0.0,1.5,-2.5e3,1e16,1E-7,0.1,5e-324,1.7976931348623157e308,123456789012345678901234567890]".into(),
            // Fractions around the digits one division reads, and what is no number.
            "[0.5,-12.25,123456789012345.6,12345678901234.5,0.123456789012345,0.1234567890123456,9007199254740993.5]".into(),
            "[0.3,2.675,1.005,4.35,-0.000001,100.00,0.30000000000000004,1.5e3,1.5E-3,-0.0e0]".into(),
            "[1.]".into(),
            "[.5]".into(),
            "[-.5]".into(),
            "[00.5]".into(),
            "[-01]".into(),
            "[1.5e]".into(),
            "[1e400]".into(),
            "[01]".into(),
            "[-]".into(),
            "[nul]".into(),
        ];
        texts.extend([99, 100, 101, 127, 128, 129, 300].map(deep));
        for text in &texts {
            // Past the reader's own depth, serde_json reads what it accepts.
            let levels = text.bytes().take_while(|b| *b == b'[').count();
            let takes = serde_json::from_str::<Value>(text).is_ok() && levels <= 100;
            assert_eq!(same::<Value>(text), takes, "{text:.40}");
            assert_eq!(same::<Option<Value>>(text), takes, "{text:.40}");
            assert_eq!(same::<Box<Value>>(text), takes, "{text:.40}");
            same::<Vec<Value>>(&format!("[{text}]"));
            same::<BTreeMap<String, Value>>(&format!(r#"{{"v":{text}}}"#));
        }
        // Bytes that are not UTF-8, in a string and outside one: serde_json's error.
        for bytes in [&b"[\"\xff\"]"[..], b"{\"a\":\"\xc3\"}", b"[1,\xff]"] {
            let ours = from_slice::<Value>(bytes).map_err(|e| e.to_string());
            assert!(ours.is_err(), "{bytes:?}");
            assert_eq!(ours, serde_json::from_slice::<Value>(bytes).map_err(|e| e.to_string()), "{bytes:?}");
        }
    }

    #[test]
    fn an_empty_impl_is_read_by_serde_json() {
        // Alone the reader gives up at once, so serde_json reads the text a single time.
        assert!(!same::<Flat>(r#"{"id":1,"a":2}"#));
        assert!(!same::<Flat>(r#"{"id":"x"}"#));
        assert!(!same::<Option<Flat>>(r#"{"id":1}"#));
        // Inside an array or a derived type the reader goes on, and serde_json reads its text.
        assert!(same::<Vec<Flat>>(r#"[{"id":1,"a":2},{"id":3}]"#));
        assert!(same::<Holds>(r#"{"flat":{"id":1,"b":2},"list":[{"id":4}]}"#));
        assert!(!same::<Holds>(r#"{"flat":{"id":300},"list":[]}"#));
        assert!(!same::<Vec<Flat>>(r#"[{"a":2}]"#));
    }

    #[derive(Debug, PartialEq, FromJson)]
    #[serde(deny_unknown_fields)]
    struct Strict {
        a: u8,
        #[serde(skip)]
        b: u8,
    }

    #[derive(Debug, PartialEq, FromJson)]
    #[serde(transparent)]
    struct Wrapper {
        inner: Vec<i64>,
        #[serde(skip)]
        seen: bool,
    }

    #[derive(Debug, PartialEq, FromJson)]
    struct Generic<T> {
        value: T,
        list: Vec<T>,
    }

    const LINE: &str = r#"{"id":"l\u00e9 \ud83c\udfb4 \"1\"","qty":3,"price":2.5,"note":null,"extra":{"a":[1,2.50,-0,1e3,"x",true,null]},"type":"sealed-box","unknown":[{"x":"\u0041"}]}"#;

    /// Decimals of every length are the float serde_json reads, to the bit.
    #[test]
    fn a_fraction_is_the_float_serde_json_reads() {
        let mut state = 7u64;
        for _ in 0..20_000 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let digits = (state >> 8) % 10u64.pow((state % 18) as u32 + 1);
            let text = digits.to_string();
            let point = (state >> 40) as usize % (text.len() + 3);
            let text = match point {
                0 => format!("0.{text}"),
                _ if point < text.len() => format!("{}.{}", &text[..point], &text[point..]),
                _ => format!("-0.{}{text}", "0".repeat(point - text.len())),
            };
            let bits = |value: Option<Value>| value.and_then(|v| v.as_f64()).map(f64::to_bits);
            assert_eq!(bits(fast(&text)), bits(serde_json::from_str(&text).ok()), "{text}");
        }
    }

    /// Whether a `Number` is its text is known from its size.
    #[test]
    fn a_number_s_size_tells_whether_it_keeps_its_text() {
        assert_eq!(super::KEEPS_TEXT, "0.10".parse::<serde_json::Number>().unwrap().to_string() == "0.10");
    }

    /// An object whose first key serde_json keeps for its own features is serde_json's to read: with
    /// `raw_value` (feature `types`) it reads one as the JSON text its member holds.
    #[test]
    fn a_key_serde_json_keeps_for_itself_is_read_by_serde_json() {
        for name in ["RawValue", "Number", "other"] {
            for member in [r#""[1]""#, r#""1e5""#, "1", "{}"] {
                let text = format!(r#"{{"$serde_json::private::{name}":{member}}}"#);
                assert!(!same::<Value>(&text), "{text}");
                assert!(!same::<Value>(&format!("[{text}]")), "{text}");
                same::<Value>(&format!(r#"{{"a":1,"$serde_json::private::{name}":{member}}}"#));
            }
        }
    }

    /// Every byte of a document deleted, or replaced by one that matters to JSON: a `Value` of it is
    /// serde_json's, or the error is.
    #[test]
    fn a_broken_document_gets_serde_json_s_answer() {
        let text = r#"{"a":[1,-2.5e3,true,null],"b\n":{"c":"d\u00e9\"","e":{}},"f":[[],"g"]}"#;
        let (mut taken, mut cases) = (0, 0);
        for at in 0..text.len() {
            let (before, after) = (&text[..at], &text[at + 1..]);
            for c in ["", "\"", "\\", ",", ":", "{", "}", "[", "]", "0", "-", ".", "e", "+", " ", "x", "n", "\u{1}", "é"] {
                cases += 1;
                taken += same::<Value>(&format!("{before}{c}{after}")) as usize;
            }
        }
        assert!(cases > 1000 && taken > 100, "{cases} cases, {taken} read by the reader");
    }

    #[test]
    fn values_are_serde_json_s() {
        assert!(same::<Line>(LINE));
        assert!(same::<Line>(
            r#" { "type" : "card" , "price" : 1 , "quantity" : 0 , "id" : "" , "tags" : ["a"] , "seven" : -1 , "cache" : 9 , "extra" : 5 , "note" : "n" } "#
        ));
        assert!(same::<Line>(&LINE.replace("sealed-box", "box")));
        assert!(same::<Line>(&LINE.replace("sealed-box", "other!")));
        assert!(same::<Page>(&format!(
            r#"{{"itemCount":-4,"title":"T","lines":[{LINE},{LINE}],"byId":{{"a":1,"b":2,"a":3,"\u00e9":4}},"counts":{{"x":null,"y":true}},"inner":{{"title":"in","inner":null}},"letter":"é","pair":[-128,"p"],"id":18446744073709551615,"nothing":null,"any":[[],{{}},0,-1.5,"s"],"date":{{"y":2026,"m":10}}}}"#
        )));
        assert!(same::<Page>("{}"));
        for text in [
            "{}",
            r#"{"name":"a"}"#,
            r#"{"size":1,"name":"b","kept":5,"own":6,"labels":["x"]}"#,
            r#"{"tags":[],"other":{"deep":[1]}}"#,
        ] {
            assert!(same::<Shelf>(text), "{text}");
        }
        assert!(!same::<Shelf>(r#"{"name":"a","name":"b"}"#));
        assert!(!same::<Shelf>(r#"{"tags":["a"],"labels":["b"]}"#));
        assert!(same::<Strict>(r#"{"a":1}"#));
        assert!(same::<Wrapper>("[1,-2,3]"));
        assert!(same::<Generic<String>>(r#"{"value":"v","list":["a","b"]}"#));
        assert!(same::<Generic<Option<u8>>>(r#"{"value":null,"list":[1,null]}"#));
        assert!(same::<Vec<f64>>(
            "[0,1,-1,0.1,1e-7,123456789012345678901234567890,2.2250738585072014e-308,-0,1.7976931348623157e308]"
        ));
        assert!(same::<Vec<i64>>("[0,-1,9223372036854775807,-9223372036854775808]"));
        assert!(same::<Vec<u8>>("[0,255]"));
        assert!(same::<Vec<f32>>("[0.1,16777217,3.4028235e38]"));
    }

    /// The std types a schema is given for, and the pointers serde reads through, read as serde_json
    /// reads them, alone and inside a container.
    #[test]
    fn std_types_with_a_schema_are_serde_json_s() {
        use std::{
            borrow::Cow,
            marker::PhantomData,
            net::{IpAddr, Ipv4Addr, SocketAddr},
            num::{NonZeroI8, NonZeroU32},
            path::PathBuf,
            rc::Rc,
            sync::Arc,
            time::{Duration, SystemTime},
        };
        same::<Ipv4Addr>(r#""10.0.0.1""#);
        same::<Ipv4Addr>(r#""10.0.0""#);
        same::<IpAddr>(r#""::1""#);
        same::<SocketAddr>(r#""127.0.0.1:80""#);
        same::<PathBuf>(r#""a/b""#);
        same::<Duration>(r#"{"secs":1,"nanos":5}"#);
        same::<SystemTime>(r#"{"secs_since_epoch":1700000000,"nanos_since_epoch":7}"#);
        same::<NonZeroU32>("7");
        same::<NonZeroU32>("0");
        same::<NonZeroI8>("-8");
        same::<PhantomData<String>>("null");
        same::<serde_json::Number>("1.5");
        same::<BTreeMap<String, Duration>>(r#"{"a":{"secs":1,"nanos":0}}"#);
        assert!(same::<Arc<Line>>(LINE));
        assert!(same::<Rc<Vec<u8>>>("[1,2]"));
        assert!(same::<Cow<'static, str>>(r#""c""#));
        assert!(same::<Vec<Box<str>>>(r#"["a","\u00e9"]"#));
        assert!(same::<Arc<str>>(r#""a""#));
        assert!(same::<Rc<str>>(r#""a""#));
        assert!(same::<Box<[u8]>>("[1,2]"));
        same::<Box<std::path::Path>>(r#""a/b""#);
        same::<Arc<std::path::Path>>(r#""a/b""#);
        same::<Rc<std::path::Path>>(r#""a""#);
        same::<BTreeMap<String, Box<std::path::Path>>>(r#"{"x":"c"}"#);
        assert!(same::<Arc<[String]>>(r#"["a"]"#));
        assert!(same::<BTreeMap<String, Box<[u8]>>>(r#"{"x":[1]}"#));
        same::<u128>("340282366920938463463374607431768211455");
        same::<i128>("-170141183460469231731687303715884105728");
        same::<BTreeMap<String, u128>>(r#"{"a":1}"#);
        same::<std::collections::BTreeSet<String>>(r#"["b","a"]"#);
        same::<std::collections::VecDeque<u8>>("[1,2]");
        same::<[u8; 2]>("[1,2]");
        same::<[u8; 2]>("[1]");
        same::<(f64, String)>(r#"[1.5,"a"]"#);
        same::<BTreeMap<String, (f64, f64)>>(r#"{"p":[1,2]}"#);
        let sets: std::collections::HashSet<String> = from_str(r#"["a","b","a"]"#).unwrap();
        assert_eq!(sets, serde_json::from_str(r#"["a","b","a"]"#).unwrap());
        assert!(same::<Vec<Cow<'static, [u8]>>>("[[1],[2,3]]"));
        assert!(same::<BTreeMap<String, Arc<Line>>>(&format!(r#"{{"x":{LINE}}}"#)));
        #[cfg(feature = "types")]
        {
            let raw: BTreeMap<String, Box<serde_json::value::RawValue>> = from_str(r#"{"x": [1, {"a": 2}]}"#).unwrap();
            assert_eq!(raw["x"].get(), r#"[1, {"a": 2}]"#);
            let shared: Vec<Arc<serde_json::value::RawValue>> = from_str(r#"[ {"a": 1}, 2]"#).unwrap();
            let theirs: Vec<Arc<serde_json::value::RawValue>> = serde_json::from_str(r#"[ {"a": 1}, 2]"#).unwrap();
            assert_eq!(shared.iter().map(|v| v.get()).collect::<Vec<_>>(), theirs.iter().map(|v| v.get()).collect::<Vec<_>>());
            let one: Rc<serde_json::value::RawValue> = from_str("[1]").unwrap();
            assert_eq!(one.get(), "[1]");
        }
    }

    /// A string read or skipped stops where serde_json does at every place in the scan's 16 and 8
    /// byte steps: its closing quote, an escape, or a control character. One the reader can take
    /// (anything but a control character or a bad escape) it takes, so a scan that stopped early
    /// or ran past a quote fails here rather than handing the text to serde_json.
    #[test]
    fn strings_stop_at_every_place_in_a_step() {
        // Bytes with the high bit set next to the stops (`¢` is C2 A2, `ܢ` DC A2): the test for
        // `"` and `\` must not mark them.
        let fillers = ["a", "é", "€", "𝄞", "¢", "ܢ"];
        for filler in fillers {
            for len in 0..40 {
                let plain = filler.repeat(len);
                for (stop, taken) in
                    [("\"", true), ("\\n\"", true), ("\\u00e9\"", true), ("é\"", true), ("\u{1}\"", false), ("\\x\"", false)]
                {
                    let text = format!("\"{plain}{stop}");
                    assert_eq!(same::<String>(&text), taken, "{text:?}");
                    assert_eq!(same::<Value>(&text), taken, "{text:?}");
                    let line = LINE.replace(r#""unknown""#, &format!(r#""s":{text},"l":[{text}],"unknown""#));
                    assert_eq!(same::<Line>(&line), taken, "{line:?}");
                }
                // Unterminated: the text ends in the plain run, at every length.
                let open = format!("\"{plain}");
                assert!(!same::<String>(&open), "{open:?}");
                assert!(!same::<Line>(&LINE.replace(r#""unknown""#, &format!(r#""s":{open}"#))), "{open:?}");
            }
        }
    }

    /// An escape's digits in either case, and what only serde_json decides: `-0` in an integer, and
    /// nesting past what the reader follows, up to serde_json's own limit and past it.
    #[test]
    fn an_uppercase_escape_is_read_and_a_negative_zero_and_deep_nesting_are_serde_json_s() {
        assert!(same::<String>(r#""\u00E9\uD83C\uDFB4\u00aF""#));
        assert!(!same::<i64>("-0"));
        let nested = |n: usize| r#"{"inner":"#.repeat(n) + "null" + &"}".repeat(n);
        assert!(same::<Page>(&nested(50)));
        assert!(!same::<Page>(&nested(110)), "past the reader's limit");
        assert!(serde_json::from_str::<Page>(&nested(110)).is_ok(), "and within serde_json's");
        assert!(!same::<Page>(&nested(130)));
    }

    /// What serde_json decides (an error, or None for a missing Option) is handed to it.
    #[test]
    fn what_the_reader_does_not_take_serde_json_answers() {
        for (text, ok) in [
            (r#"{"id":"a","qty":1,"price":1,"extra":null,"type":"card"}"#, true), // a missing Option: None
            (r#"{"id":"a","price":1,"extra":null,"type":"card"}"#, false),        // a missing field
            (r#"{"id":"a","id":"b","qty":1,"price":1,"extra":null,"type":"card"}"#, false), // a duplicate
            (r#"{"id":"a","qty":1,"quantity":2,"price":1,"extra":null,"type":"card"}"#, false), // the alias too
            (r#"{"\u0069d":"a","qty":1,"price":1,"extra":null,"type":"card"}"#, true), // an escaped key
            (r#"["a",1,1.0,null,[],0,0,null,"card"]"#, false),                    // a struct as an array
            (r#"{"id":"a","qty":-0,"price":1,"extra":null,"type":"card"}"#, false), // -0 is a float to serde_json
            (r#"{"id":"a","qty":1.0,"price":1,"extra":null,"type":"card"}"#, false),
            (r#"{"id":"a","qty":4294967296,"price":1,"extra":null,"type":"card"}"#, false),
            (r#"{"id":"a","qty":1,"price":1e400,"extra":null,"type":"card"}"#, false),
            (r#"{"id":"a","qty":1,"price":1,"extra":1e400,"type":"card"}"#, false),
            (r#"{"id":"a","qty":1,"price":1,"extra":null,"type":"Card"}"#, false),
            (r#"{"id":"\ud800","qty":1,"price":1,"extra":null,"type":"card"}"#, false),
            (r#"{"id":"a","qty":1,"price":1,"extra":null,"type":"card"} x"#, false),
        ] {
            same::<Line>(text);
            assert_eq!(serde_json::from_str::<Line>(text).is_ok(), ok, "{text}");
        }
        same::<Strict>(r#"{"a":1,"b":2}"#);
        same::<Strict>(r#"{"a":1,"c":2}"#);
        same::<Pair>(r#"[1]"#);
        same::<Pair>(r#"[1,"a",2]"#);
        same::<Kind>(r#"{"card":null}"#);
        same::<Unit>("{}");
        same::<char>(r#""ab""#);
        same::<Value>(&("[".repeat(127) + &"]".repeat(127)));
        same::<Value>(&("[".repeat(129) + &"]".repeat(129)));
        // An object read whole, a key written twice keeping its last value.
        assert!(same::<serde_json::Map<String, Value>>(r#"{"a":1,"b":[true,null],"a":"x"}"#));
        same::<serde_json::Map<String, Value>>(r#"[1]"#);
        same::<serde_json::Map<String, Value>>(r#"{"a":}"#);
        same::<Line>(
            &LINE.replace(r#""unknown":[{"x":"\u0041"}]"#, &format!(r#""unknown":{}"#, "[".repeat(130) + &"]".repeat(130))),
        );
        assert!(from_slice::<String>(b"\"\xff\"").is_err());
    }

    /// Every byte of an item deleted, or replaced by one that matters to JSON: the same value or
    /// the same error as serde_json, and the reader never takes text serde_json rejects.
    #[test]
    fn broken_text_gets_serde_json_s_answer() {
        // Undeclared scalars too: they are skipped on their own path, not the nested one.
        let text =
            LINE.replace("\"unknown\"", "\"tags\":[\"t\"],\"s\":\"a\\\"b\",\"n\":-1.5e3,\"t\":true,\"z\":null,\"unknown\"");
        let bytes = text.as_bytes();
        let (mut taken, mut cases) = (0, 0);
        for at in 0..bytes.len() {
            let mut variants = vec![{
                let mut v = bytes.to_vec();
                v.remove(at);
                v
            }];
            for c in *b"\"\\,:{}[]0-.e+ xn\x01" {
                let mut v = bytes.to_vec();
                v[at] = c;
                variants.push(v);
            }
            for v in variants {
                if let Ok(s) = String::from_utf8(v) {
                    cases += 1;
                    taken += same::<Line>(&s) as usize;
                }
            }
        }
        assert!(cases > 1000 && taken > 0, "{cases} cases, {taken} read by the reader");
    }

    /// Whether `result` is the refusal of a value read through more than [`MAX_TYPES`](super::nest::MAX_TYPES) types.
    fn refused<T: std::fmt::Debug>(result: serde_json::Result<T>) -> bool {
        let error = result.expect_err("refused").to_string();
        assert!(error.contains(&format!("a value nests at most {} types deep", super::nest::MAX_TYPES)), "{error}");
        true
    }

    /// A value is read through at most [`MAX_TYPES`](super::nest::MAX_TYPES) types inside one another
    /// (an `Option` holding a value, a newtype), by the reader and by serde_json alike, so a
    /// body's cost and depth stay proportional to its length: a type that reads a value
    /// through itself is refused, alone, in a field and in a list.
    #[test]
    fn a_value_is_read_through_at_most_max_types() {
        #[derive(Deserialize, Debug)]
        struct L(#[allow(dead_code)] Option<Box<L>>);
        impl FromJson for L {}
        #[derive(Deserialize, Debug)]
        struct W(#[allow(dead_code)] Box<W>);
        impl FromJson for W {}
        #[derive(Debug, FromJson)]
        struct D(Option<Box<D>>);
        #[derive(Debug, FromJson)]
        #[allow(dead_code)]
        struct Holds {
            l: Option<L>,
            d: Vec<D>,
        }
        #[derive(Debug, FromJson)]
        struct Tree(#[allow(dead_code)] Option<Vec<Tree>>);
        // The type that ends first: without the bound it reads, and the test fails there.
        let past = "[".repeat(65) + &"]".repeat(65);
        assert!(refused(from_str::<Tree>(&past)));
        assert!(refused(from_slice::<Tree>(past.as_bytes())));
        let not_utf8 = [past.as_bytes(), b"\xff"].concat();
        assert!(refused(from_slice::<Tree>(&not_utf8)), "text that is not UTF-8, read by serde_json alone");
        for text in ["1", " 1 ", "true", "\"x\"", "[1]", "{\"a\":1}"] {
            assert!(refused(from_str::<L>(text)), "{text}");
            assert!(refused(from_str::<W>(text)), "{text}");
            assert!(refused(from_str::<D>(text)), "{text}");
            assert!(refused(from_slice::<D>(text.as_bytes())), "{text}");
            assert!(fast::<D>(text).is_none(), "{text}");
            assert!(refused(from_str::<Holds>(&format!(r#"{{"l":{text},"d":[]}}"#))), "{text}");
            assert!(refused(from_str::<Holds>(&format!(r#"{{"l":null,"d":[null,{text}]}}"#))), "{text}");
        }
        assert!(refused(from_str::<W>("null")));
        assert!(refused(from_slice::<L>(b"\"\xff\"")));
        assert!(from_str::<L>("null").expect("reads").0.is_none());
        assert!(fast::<D>("null").expect("the reader reads it").0.is_none());
        let read: Holds = from_str(r#"{"l":null,"d":[null,null]}"#).expect("reads");
        assert_eq!(read.d.len(), 2);
    }

    /// The number or text an `Option` holds is not counted by Corten's reader, which stops one short of
    /// the bound for it, at any level.
    #[test]
    fn a_number_an_option_holds_is_within_the_bound() {
        for depth in [0, 8, 9, 60, 100] {
            let read = |types: u32| {
                let mut r = super::Reader::new("1");
                (r.depth, r.types) = (depth, types);
                Option::<Option<u32>>::__read(&mut r).is_ok()
            };
            // The outer `Option` is counted, the inner one is the one left for the number.
            let most = super::nest::MAX_TYPES as u32 - depth.max(crate::stack::FREE_LEVELS as u32) - 2;
            assert!(read(most), "{depth}");
            assert!(!read(most + 1), "{depth}");
        }
    }

    /// The types a value is inside are counted across the readers: a field serde_json reads alone,
    /// by an empty `FromJson` or by `Deserialize` only, starts from the types Corten's reader is in.
    #[test]
    fn types_are_counted_from_corten_s_reader_into_serde_json_s() {
        #[derive(Debug, Deserialize)]
        struct Empty(#[allow(dead_code)] Option<Vec<Empty>>);
        impl FromJson for Empty {}
        #[derive(Debug, Deserialize)]
        struct Only(#[allow(dead_code)] Option<Vec<Only>>);
        #[derive(Debug, FromJson)]
        #[allow(dead_code)]
        struct Outer {
            empty: Option<Empty>,
            only: Option<Only>,
            next: Option<Vec<Outer>>,
        }
        // Ten `next`s and the field's own `Option` are 11 types, and each array is two more. Corten's
        // reader takes each of its 21 levels for a type, so it gives up sooner, and serde_json reads it.
        let at = |field: &str, arrays: usize| {
            let inner = format!(r#"{{"{field}":{}{}}}"#, "[".repeat(arrays), "]".repeat(arrays));
            r#"{"next":["#.repeat(10) + &inner + &"]}".repeat(10)
        };
        for field in ["empty", "only"] {
            assert!(fast::<Outer>(&at(field, 53)).is_some(), "{field}: read by the reader");
            assert!(fast::<Outer>(&at(field, 54)).is_none(), "{field}: more than it counts to");
            assert!(from_str::<Outer>(&at(field, 58)).is_ok(), "{field}: 127 types");
            assert!(refused(from_str::<Outer>(&at(field, 59))), "{field}");
        }
    }

    /// Up to the bound a value reads as serde_json reads it, by the reader where it can: two
    /// types a level (a newtype and its `Option`) read 64 levels, and a tree of optional fields
    /// one a level reads as deep as serde_json's own limit on objects.
    #[test]
    fn values_inside_types_up_to_the_bound_read_as_serde_json_reads_them() {
        #[derive(Debug, PartialEq, FromJson)]
        struct Tree(Option<Vec<Tree>>);
        #[derive(Debug, PartialEq, FromJson)]
        #[serde(transparent)]
        struct Clear(Option<Vec<Clear>>);
        #[derive(Debug, PartialEq, FromJson)]
        struct Chain {
            next: Option<Box<Chain>>,
        }
        #[derive(Debug, PartialEq, FromJson)]
        struct Id(u32);
        #[derive(Debug, PartialEq, FromJson)]
        struct Plain {
            a: Option<u32>,
            b: Box<u32>,
            c: Id,
            d: Option<Option<Box<Id>>>,
            e: Vec<Option<Id>>,
        }
        let nested = |n: usize| "[".repeat(n) + &"]".repeat(n);
        assert!(same::<Tree>(&nested(63)), "the reader reads it itself");
        assert!(!same::<Tree>(&nested(64)), "serde_json reads it");
        assert!(from_str::<Tree>(&nested(64)).is_ok(), "128 types");
        assert!(refused(from_str::<Tree>(&nested(65))));
        assert!(refused(from_slice::<Tree>(nested(65).as_bytes())));
        // serde_json reads a transparent type through nothing of its own; the reader counts it,
        // and past its count serde_json reads the value as before.
        assert!(same::<Clear>(&nested(63)));
        assert!(!same::<Clear>(&nested(64)), "serde_json reads it");
        assert!(!same::<Clear>(&nested(65)), "serde_json reads it");
        let chain = |n: usize| "{\"next\":".repeat(n) + "null" + &"}".repeat(n);
        same::<Chain>(&chain(127));
        assert!(from_str::<Chain>(&chain(127)).is_ok());
        assert!(from_str::<Chain>(&chain(128)).unwrap_err().to_string().contains("recursion limit"));
        same::<Chain>(&chain(128));
        for text in
            [r#"{"a":1,"b":2,"c":3,"d":4,"e":[5,null]}"#, r#"{"a":null,"b":2,"c":3,"d":null,"e":[]}"#, r#"{"b":2,"c":3,"e":[]}"#]
        {
            assert!(same::<Plain>(text), "{text}");
        }
    }

    /// The stack a read uses is counted from where it began in both readers and from the one into
    /// the other: a field read by an empty `FromJson` goes on from what the reader has used.
    #[test]
    fn the_stack_a_read_uses_is_counted_across_both_readers() {
        /// A value read with 32 KiB of the stack in use around it.
        #[derive(Debug)]
        struct Framed<T>(#[allow(dead_code)] T);
        #[inline(never)]
        fn framed<T>(read: impl FnOnce() -> T) -> T {
            let mut frame = [0u8; 32 * 1024];
            std::hint::black_box(&mut frame);
            let value = read();
            std::hint::black_box(&frame);
            value
        }
        impl<'de, T: Deserialize<'de>> Deserialize<'de> for Framed<T> {
            fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
                framed(|| T::deserialize(de).map(Framed))
            }
        }
        impl<T: FromJson> FromJson for Framed<T> {
            fn __read(r: &mut super::Reader<'_>) -> super::R<Self> {
                framed(|| T::__read(r).map(Framed))
            }
        }
        #[derive(Debug, FromJson)]
        #[allow(dead_code)]
        struct Ours {
            next: Option<Framed<Box<Ours>>>,
            theirs: Option<Framed<Box<Theirs>>>,
        }
        #[derive(Debug, Deserialize)]
        #[allow(dead_code)]
        struct Theirs {
            next: Option<Framed<Box<Theirs>>>,
        }
        impl FromJson for Theirs {}

        fn refused<T: FromJson + std::fmt::Debug>(text: &str) {
            assert!(fast::<T>(text).is_none(), "the reader gives up");
            for error in [from_str::<T>(text), from_slice::<T>(text.as_bytes())] {
                let error = error.expect_err("refused");
                assert!(error.to_string().starts_with("a value nested more than 8 levels deep"), "{error}");
            }
        }
        let test = || {
            let chain = |n: usize, end: &str| "{\"next\":".repeat(n) + end + &"}".repeat(n);
            let across = |ours: usize, theirs: usize| chain(ours, &format!("{{\"theirs\":{}}}", chain(theirs, "null")));
            assert!(fast::<Ours>(&chain(20, "null")).is_some(), "the reader reads it");
            assert!(from_str::<Theirs>(&chain(20, "null")).is_ok());
            refused::<Ours>(&chain(60, "null"));
            refused::<Theirs>(&chain(60, "null"));
            assert!(fast::<Ours>(&across(20, 3)).is_some(), "both read their part");
            refused::<Ours>(&across(20, 20));
            let beside = format!("[{}]", vec![chain(20, "null"); 20].join(","));
            assert_eq!(fast::<Vec<Ours>>(&beside).expect("the reader reads it").len(), 20);
        };
        std::thread::Builder::new().stack_size(16 << 20).spawn(test).unwrap().join().unwrap();
    }

    /// serde_json goes on from the levels Corten's reader is in: a value it is handed eight levels
    /// deep has none left that is free.
    #[test]
    fn the_levels_of_a_read_are_counted_across_both_readers() {
        /// Eight of these take more stack than the bound.
        #[derive(Debug)]
        struct Wide<T>(#[allow(dead_code)] T);
        impl<'de, T: Deserialize<'de>> Deserialize<'de> for Wide<T> {
            fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
                T::deserialize(de).map(Wide)
            }
        }
        impl<T: FromJson> FromJson for Wide<T> {
            #[inline(never)]
            fn __read(r: &mut super::Reader<'_>) -> super::R<Self> {
                let mut frame = [0u8; 256 * 1024];
                std::hint::black_box(&mut frame);
                let value = T::__read(r).map(Wide);
                std::hint::black_box(&frame);
                value
            }
        }
        #[derive(Debug, FromJson)]
        #[allow(dead_code)]
        struct Ours {
            next: Option<Wide<Box<Ours>>>,
            theirs: Option<Theirs>,
        }
        #[derive(Debug, Deserialize)]
        #[allow(dead_code)]
        struct Theirs {
            n: u8,
        }
        impl FromJson for Theirs {}

        let test = || {
            let across = |ours: usize| "{\"next\":".repeat(ours - 1) + "{\"theirs\":{\"n\":1}}" + &"}".repeat(ours - 1);
            assert!(fast::<Ours>(&across(7)).is_some(), "the eighth level is serde_json's");
            assert!(fast::<Ours>(&across(8)).is_none(), "the ninth level is serde_json's");
        };
        std::thread::Builder::new().stack_size(16 << 20).spawn(test).unwrap().join().unwrap();
    }

    /// What reading JSON costs, for callgrind: `JSON_READS` (200) reads of a listing with an
    /// `Option`, a newtype, a nested struct and a list of rows, by Corten's reader, or with
    /// `READ_WITH=serde` by serde_json (the same fields, read through an empty impl). Counted at
    /// two numbers of reads, the difference over 1,000 is the cost of 1,000.
    #[test]
    #[ignore]
    fn what_reading_json_costs() {
        mod listing {
            #[derive(Debug, serde::Deserialize)]
            #[allow(dead_code)]
            pub struct Sku(pub u64);
            #[derive(Debug, serde::Deserialize)]
            #[allow(dead_code)]
            pub struct Seller {
                pub id: u32,
                pub name: Option<String>,
            }
            #[derive(Debug, serde::Deserialize)]
            #[allow(dead_code)]
            pub struct Row {
                pub qty: u32,
                pub gift: Option<bool>,
            }
            #[derive(Debug, serde::Deserialize)]
            #[allow(dead_code)]
            #[serde(rename_all = "camelCase")]
            pub struct Listing {
                pub listing_id: String,
                pub sku: Sku,
                pub price: f64,
                pub note: Option<String>,
                pub seller: Seller,
                pub rows: Vec<Row>,
            }
            impl crate::json::FromJson for Listing {}
        }
        #[derive(Debug, FromJson)]
        #[allow(dead_code)]
        struct Sku(u64);
        #[derive(Debug, FromJson)]
        #[allow(dead_code)]
        struct Seller {
            id: u32,
            name: Option<String>,
        }
        #[derive(Debug, FromJson)]
        #[allow(dead_code)]
        struct Row {
            qty: u32,
            gift: Option<bool>,
        }
        #[derive(Debug, FromJson)]
        #[allow(dead_code)]
        #[serde(rename_all = "camelCase")]
        struct Listing {
            listing_id: String,
            sku: Sku,
            price: f64,
            note: Option<String>,
            seller: Seller,
            rows: Vec<Row>,
        }
        let reads: usize = std::env::var("JSON_READS").ok().and_then(|n| n.parse().ok()).unwrap_or(200);
        let serde = std::env::var("READ_WITH").is_ok_and(|with| with == "serde");
        let text = r#"{"listingId":"l1","sku":4021,"price":2.5,"note":"near mint","seller":{"id":7,"name":"Ada"},"rows":[{"qty":2,"gift":true},{"qty":1,"gift":null},{"qty":5}]}"#;
        for _ in 0..reads {
            if serde {
                std::hint::black_box(from_str::<listing::Listing>(std::hint::black_box(text)).unwrap());
            } else {
                std::hint::black_box(from_str::<Listing>(std::hint::black_box(text)).unwrap());
            }
        }
    }
}
