//! A request's body, read from the bytes its client sent: where it ends ([`Decoder`]), and the
//! body the app is given ([`Coming`]) with the connection's end of it ([`Feed`]).
//!
//! **Where a body ends** is said by its head ([`super::head::Framing`]) and found here as hyper
//! 1.12 finds it (`proto/h1/decode.rs`), state for state: a `Content-Length` is that many bytes; a
//! chunked body is chunks, each a size in hexadecimal on a line of its own, that many bytes and a
//! CRLF, to a chunk of size zero, the trailers and an empty line. What is refused there is refused
//! here at the same byte: a size line that does not begin with a hexadecimal digit (a sign, a
//! space, `0x`), a size that does not fit 64 bits, any byte behind the size but a space, a tab, a
//! `;` or the line's CR, a line end that is not CR and then LF (after a size, after an extension,
//! after a chunk's bytes, after a trailer), an LF in an extension, extensions of 16 KiB together
//! in one body, trailers as long together as the app lets a head be
//! ([`crate::App::max_request_head`]) or more than 100 of them, and a trailer `httparse` does
//! not take for a header line.
//!
//! One thing is refused here that hyper takes: **an LF with no CR before it among the trailers**.
//! hyper reads a trailer to the next CR, so an LF in one is a byte of it, and hands what it
//! gathered to `httparse`, which takes a bare LF for a line end. So `0\r\na: b\n\r\n` is not a
//! whole body to hyper: it reads on, through whatever the client sends next, to the next empty
//! line that ends in CRLF, and gives the app the first trailer alone. A proxy in front that takes
//! a bare LF for a line end, as many parsers do, has the body end at that `\n\r\n` and sends the
//! next client's request behind it; hyper would read that request as trailers of this one and
//! answer the one after it in its place. Here the body fails at the LF, and its connection ends
//! with the answer.
//!
//! A size line is also held to RFC 9112 7.1.1, where hyper takes more: **a size line is the size
//! and the extensions the grammar has, and nothing else** (`chunk-size *( BWS ";" BWS
//! chunk-ext-name [ BWS "=" BWS chunk-ext-val ] ) CRLF`, a name a token and a value a token or a
//! quoted string). So spaces and tabs are taken before a `;` and around a `=`, and refused before
//! the line's CR with no extension behind them (`5 `), behind a name with no `=` behind them, and
//! behind a value with no `;`; a `;` with no name behind it (`5;`), a byte no token holds in a
//! name or a value (`5;bad[=x`), and a control byte (`5;` NUL `ext`) are refused too. hyper takes
//! each, reading any byte but CR and LF behind a `;` as an extension's. RFC 9112 7.1 has a
//! recipient parse the chunked coding by that grammar, and a proxy in front that reads such a line
//! otherwise could frame the body otherwise; the connection ends with the answer, as for any body
//! that is not framed as its head said.
//!
//! What hyper does not refuse and the grammar has is not refused here either: a size with any
//! number of zeros before it, and a trailer of any name (trailers are a frame of their own behind
//! the body's bytes and are never made headers of the request, so `Content-Length` there frames
//! nothing). Hyper's reference parser requires the size to fit in 64 bits and limits extensions,
//! but has no separate size-line limit. Here the zeros before a size's first other digit and the spaces and
//! tabs before a `;` are counted with the extensions' bytes, against the same 16 KiB a body, so
//! a client cannot send framing that brings no byte of the body without end. They are not kept as
//! bytes of their own, but they are read into the same allocation as the pieces the app is given
//! (a piece shares its read's buffer, [`super::Inbox::take`]), and skipping them does not free it:
//! an app that keeps the pieces it is given as they came, and does not copy them into one, keeps
//! alive the read each came in, padding and all, up to one read a piece (8 KiB, and 256 KiB once
//! reads have grown; more, up to the head limit, while the buffer keeps room it grew for a head
//! under [`crate::App::max_request_head`] raised past that). That is bounded by the bytes the
//! client sends and by the app's deadline ([`crate::App::deadline`]), where it has one, as with
//! hyper, whose pieces share its reads' buffers too.
//!
//! **Bodies are read on demand once dispatched.** The connection reads the socket for a body when
//! the app has asked for a piece and there is none ([`Coming`]'s `poll_frame`), and gives it one
//! piece: the bytes the read brought, up to where the body or its chunk ends, and for a piece the
//! app asked for, the small chunks behind that one that the read holds whole, gathered into it up
//! to [`GATHER`] bytes ([`Decoder::gather`]). What the server holds of a body its handler is not
//! reading is one read ([`super::Inbox`]) and one piece given and not taken, which is a part of
//! a read. hyper reads one piece further: it keeps a piece ready
//! beyond what the app has taken. Before standalone admission, a held head may do one read into
//! an empty inbox to notice FIN or a failed read. It may bring some of an unfinished body, but no
//! further read follows while those bytes are buffered.
//!
//! A body the app drops unfinished can also be read with nobody asking, to find whether it ends
//! within what its client has already sent (`super::Conn::pass`). Reuse requires finding the end within two
//! pieces and 24 KiB without waiting. The last read or decoder step can pass that threshold.
//! If reuse is refused, nothing more is parsed. While that request's answer waits, the
//! connection reads and drops at most 24 KiB more as it comes, to learn of its client's end or a reset
//! (`super::Conn::poll_left`). For a 4 MiB body sent at once that is 55,808 bytes read in all,
//! its head's reads included (a test holds the count).

use std::{
    pin::Pin,
    sync::{Arc, Mutex, MutexGuard},
    task::{Context, Poll, Waker},
};

use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue};
use http_body::{Frame, SizeHint};

use super::Inbox;

/// How many bytes of chunk extensions a body may have in all, as hyper's
/// (`CHUNKED_EXTENSIONS_LIMIT`): they are counted and not kept. The zeros before a size's first
/// other digit and the spaces and tabs before a `;` are counted with them (the module's comment).
pub(crate) const EXTENSIONS: u32 = 16 * 1024;
/// How many trailers a body may have, as hyper's (`DEFAULT_MAX_HEADERS`). How many bytes they may
/// be is the app's limit on a head ([`crate::App::max_request_head`]), as the test reference gives
/// hyper that limit for both: they are kept until the body's end, so that is what a body's
/// trailers can make the connection hold.
const TRAILER_LINES: u8 = 100;
/// How many bytes of a read a piece that gathers chunks may take in all, their framing counted
/// ([`Decoder::gather`]): a chunk is gathered only whole and only within this, counted from the
/// first byte of the piece's first chunk. So the work and the copying a piece costs are bounded
/// by bytes, whatever its chunks' sizes: 11 chunks of one byte at the most (each behind the
/// first is six bytes with its framing). It is small because a piece is a poll's work: under a
/// flood of one-byte chunks, 256 bytes made the slowest new client wait longer than on hyper's
/// connection, and 64 did not. `docs/design.md#choice-own-http1`.
pub(crate) const GATHER: usize = 64;

#[cfg(test)]
std::thread_local! {
    /// The most bytes of trailers a connection of this thread has held, for a test of the bound.
    pub(crate) static TRAILED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many bodies of this thread's connections were refused for an LF with no CR before it
    /// among their trailers, which hyper takes: the gate lists a stream that has one.
    pub(crate) static BARE_LFS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many bodies of this thread's connections were refused for a size line RFC 9112 does
    /// not have and hyper takes: the gate lists a stream that has one.
    pub(crate) static SIZE_LINES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Where a chunked body's reader is: hyper's `ChunkedState`, with its one state for an extension
/// made the places RFC 9112 7.1.1's grammar has in one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum State {
    /// A size line begins: its first byte is a hexadecimal digit.
    Start,
    Size,
    /// Spaces and tabs behind a size: a `;` must follow them.
    SizeLws,
    /// Behind a `;`: spaces and tabs, then a name.
    ExtStart,
    ExtName,
    /// Spaces and tabs behind a name: a `=` or a `;` must follow them.
    ExtNameWs,
    /// Behind a `=`: spaces and tabs, then a value.
    ExtValueStart,
    /// A value that is a token.
    ExtToken,
    /// A value that is a quoted string, and a `\` in one.
    ExtQuoted,
    ExtEscape,
    /// Behind a quoted string's closing quote.
    ExtValueEnd,
    /// Spaces and tabs behind a value: a `;` must follow them.
    ExtValueWs,
    /// The LF that ends a size line.
    SizeLf,
    /// The chunk's bytes.
    Data,
    DataCr,
    DataLf,
    /// Behind the last chunk's line, or a trailer's: the CR of the empty line, or a trailer.
    EndCr,
    Trailer,
    TrailerLf,
    EndLf,
}

impl State {
    /// Behind a size line's `;`, where hyper takes any byte but CR and LF.
    fn in_extension(self) -> bool {
        matches!(
            self,
            State::ExtStart
                | State::ExtName
                | State::ExtNameWs
                | State::ExtValueStart
                | State::ExtToken
                | State::ExtQuoted
                | State::ExtEscape
                | State::ExtValueEnd
                | State::ExtValueWs
        )
    }
}

/// Where a byte of an extension that is not CR or LF takes its reader, by RFC 9112 7.1.1
/// (`*( BWS ";" BWS chunk-ext-name [ BWS "=" BWS chunk-ext-val ] )`): `None` when the grammar has
/// no place for it. Read through [`AFTER`], which is made from it when the crate compiles.
const fn extension(state: State, byte: u8) -> Option<State> {
    let blank = matches!(byte, b' ' | b'\t');
    let token = is_tchar(byte);
    Some(match state {
        State::ExtStart if blank => State::ExtStart,
        State::ExtStart | State::ExtName if token => State::ExtName,
        State::ExtName | State::ExtNameWs if blank => State::ExtNameWs,
        State::ExtName | State::ExtNameWs if byte == b'=' => State::ExtValueStart,
        State::ExtValueStart if blank => State::ExtValueStart,
        State::ExtValueStart if byte == b'"' => State::ExtQuoted,
        State::ExtValueStart | State::ExtToken if token => State::ExtToken,
        State::ExtToken | State::ExtValueEnd | State::ExtValueWs if blank => State::ExtValueWs,
        State::ExtName | State::ExtNameWs | State::ExtToken | State::ExtValueEnd | State::ExtValueWs if byte == b';' => {
            State::ExtStart
        }
        State::ExtQuoted if byte == b'"' => State::ExtValueEnd,
        State::ExtQuoted if byte == b'\\' => State::ExtEscape,
        // qdtext and a quoted pair's second byte: HTAB, SP, VCHAR and obs-text, but DQUOTE and
        // `\` for qdtext (taken above), so no control byte and no DEL.
        State::ExtQuoted | State::ExtEscape if blank || (byte >= 0x21 && byte != 0x7f) => State::ExtQuoted,
        _ => return None,
    })
}

/// Counts the zeros before a size's first other digit with the extensions' bytes, for a run of
/// `digits` digits read while the size was zero, which made it `size`; a size's own first digit
/// is not counted, and neither is the line's first byte (`first`), so `0` and `5` count none.
/// `false` when the body's extensions and padding have come to the limit.
#[cold]
fn padded(extensions: &mut u32, size: u64, digits: usize, first: bool) -> bool {
    let digits = u32::try_from(digits).unwrap_or(u32::MAX);
    let significant = (67 - size.leading_zeros()) / 4;
    let read = digits.saturating_add(u32::from(size != 0)) - significant;
    *extensions = extensions.saturating_add(read - u32::from(first));
    *extensions < EXTENSIONS
}

/// [`extension`] for each state and byte, made when the crate compiles, so that a byte costs one
/// read of a table: `None` for CR and LF, which end an extension, for a byte the grammar has no
/// place for, and in a state that is not an extension's.
static AFTER: [[Option<State>; 256]; State::EndLf as usize + 1] = {
    let mut after = [[None; 256]; State::EndLf as usize + 1];
    let states = [
        State::ExtStart,
        State::ExtName,
        State::ExtNameWs,
        State::ExtValueStart,
        State::ExtToken,
        State::ExtQuoted,
        State::ExtEscape,
        State::ExtValueEnd,
        State::ExtValueWs,
    ];
    let mut index = 0;
    while index < states.len() {
        let mut byte = 0;
        while byte < 256 {
            if byte != b'\r' as usize && byte != b'\n' as usize {
                after[states[index] as usize][byte] = extension(states[index], byte as u8);
            }
            byte += 1;
        }
        index += 1;
    }
    after
};

/// Reads an extension from `bytes`, which begin with one of its bytes, to the CR or LF that ends
/// its line or to their end, counting each with the body's extensions: where the reader is then,
/// and how many bytes it read. `None` when the extensions come to their limit or the grammar has
/// no place for a byte. One call for a line's extensions, out of the loop that reads the rest of
/// a body, which an extension's bytes are read in no turn of.
#[cold]
#[inline(never)]
fn extensions_in(mut state: State, bytes: &[u8], extensions: &mut u32) -> Option<(State, usize)> {
    // The bytes the body's extensions have room for: the next is refused.
    let room = usize::try_from((EXTENSIONS - 1).saturating_sub(*extensions)).unwrap_or(usize::MAX);
    let mut read = 0;
    for &byte in &bytes[..bytes.len().min(room)] {
        let Some(next) = AFTER[state as usize][usize::from(byte)] else {
            break;
        };
        state = next;
        read += 1;
    }
    // At most `room`, which is less than the limit.
    *extensions += read as u32;
    match bytes.get(read) {
        None | Some(b'\r' | b'\n') => Some((state, read)),
        Some(_) if read == room => None,
        Some(_) => {
            #[cfg(test)]
            SIZE_LINES.set(SIZE_LINES.get() + 1);
            None
        }
    }
}

/// The bytes a token may hold (RFC 9110 5.6.2), a bit each: all are ASCII.
const TCHARS: u128 = {
    let mut tchars = 0;
    let mut byte = 0u8;
    while byte < 128 {
        if byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~'
            )
        {
            tchars |= 1 << byte;
        }
        byte += 1;
    }
    tchars
};

/// A byte a token may hold (RFC 9110 5.6.2).
#[inline]
pub(crate) const fn is_tchar(byte: u8) -> bool {
    byte < 128 && TCHARS >> byte & 1 != 0
}

/// Reads one body out of a connection's bytes.
pub(crate) enum Decoder {
    /// This many more bytes.
    Length(u64),
    Chunked {
        state: State,
        /// What is left of the chunk being read, or the size read so far of the next.
        size: u64,
        /// How many bytes of extensions the body has had.
        extensions: u32,
        /// How many trailers have ended.
        lines: u8,
        /// The trailers, as they came.
        trailers: Option<Vec<u8>>,
        /// How many bytes the trailers may be.
        limit: usize,
    },
}

/// What a [`Decoder`] found in the bytes read so far.
pub(crate) enum Step {
    /// A piece of the body.
    Piece(Bytes),
    /// The body's end, with its trailers. Nothing behind it has been taken.
    End(Option<HeaderMap>),
    /// The bytes read hold no more of the body: all of them have been taken.
    More,
    /// The body is not framed as its head said.
    Wrong,
}

impl Decoder {
    pub(crate) fn length(length: u64) -> Decoder {
        Decoder::Length(length)
    }

    /// `limit`: how many bytes its trailers may be.
    pub(crate) fn chunked(limit: usize) -> Decoder {
        Decoder::Chunked { state: State::Start, size: 0, extensions: 0, lines: 0, trailers: None, limit }
    }

    /// Whether a body of a known length has been given whole: its last piece is its end, as with
    /// hyper, where a chunked body ends at the line behind its last chunk.
    pub(crate) fn given(&self) -> bool {
        matches!(self, Decoder::Length(0))
    }

    /// Whether the piece just given ended inside its chunk, or inside a body of a known length:
    /// where what had been read ended, and not where the body said.
    pub(crate) fn partway(&self) -> bool {
        matches!(self, Decoder::Length(1..) | Decoder::Chunked { state: State::Data, .. })
    }

    /// Whether all that can come next from `data` is the body's end, so a connection that has
    /// given the app its pieces for a poll gives the end in that poll too (`PIECES`): where the
    /// last chunk's line has begun as clients send it, a size of `0` and a byte that is no digit
    /// behind it (that byte and the trailers are then `step`'s to find right or wrong, and no
    /// piece can follow). Looked for only where a chunk's data or the line end behind it has just
    /// been taken; anything else (a size of more zeros among them) is `false`, and costs a poll.
    #[inline]
    pub(crate) fn ends_next(&self, data: &[u8]) -> bool {
        let line = match self {
            Decoder::Length(left) => return *left == 0,
            Decoder::Chunked { state: State::DataCr, .. } => match data {
                [b'\r', b'\n', line @ ..] => line,
                _ => return false,
            },
            Decoder::Chunked { state: State::Start, .. } => data,
            Decoder::Chunked { .. } => return false,
        };
        matches!(line, [b'0', next, ..] if !next.is_ascii_hexdigit())
    }

    /// The next of the body in what `inbox` holds: at most one piece, of one chunk at the most.
    pub(crate) fn step(&mut self, inbox: &mut Inbox) -> Step {
        self.next(inbox, None)
    }

    /// As [`Decoder::step`], but a piece that ends where its chunk does takes in the chunks
    /// behind it that `inbox` already holds whole, within [`GATHER`] bytes ([`gathered`]), and
    /// `gathered` is raised by how many it took in. A body that has had a byte of a chunk
    /// extension, or a zero before a size, gathers nothing from then on, as such chunks are
    /// never gathered and looking behind each chunk of it would cost that chunk more than the
    /// check at its end that says not to. Their bytes are moved down over the framing between
    /// them in the read's own buffer, so the piece still shares that buffer and nothing is
    /// allocated. Behind the last chunk gathered the decoder is where it is behind any chunk, so
    /// whatever follows is found right or wrong by the next step, as it would have been.
    pub(crate) fn gather(&mut self, inbox: &mut Inbox, gathered: &mut u32) -> Step {
        self.next(inbox, Some(gathered))
    }

    #[inline(always)]
    fn next(&mut self, inbox: &mut Inbox, gathered: Option<&mut u32>) -> Step {
        match self {
            Decoder::Length(0) => Step::End(None),
            Decoder::Length(left) => {
                if inbox.is_empty() {
                    return Step::More;
                }
                let count = usize::try_from(*left).unwrap_or(usize::MAX).min(inbox.len());
                *left -= count as u64;
                Step::Piece(inbox.take(count))
            }
            Decoder::Chunked { state, size, extensions, lines, trailers, limit } => {
                // How many bytes of framing have been read from the front of what is held.
                let mut at = if *state == State::DataCr && inbox.data().starts_with(b"\r\n") {
                    *state = State::Start;
                    2
                } else {
                    0
                };
                loop {
                    // A size and its line end are usually in this read. Keep the number across
                    // reads, but don't dispatch a state for each digit and each byte of CRLF.
                    if matches!(*state, State::Start | State::Size) {
                        let start = at;
                        let zeros = *size == 0;
                        while let Some(digit) = inbox.data().get(at).and_then(|&b| (b as char).to_digit(16)) {
                            if *size > u64::MAX >> 4 {
                                return Step::Wrong;
                            }
                            *size = (*size << 4) | u64::from(digit);
                            at += 1;
                        }
                        if at != start {
                            // The zeros before the size's first other digit are counted with the
                            // extensions (the module's comment). A line that begins with another
                            // digit has none, so only a `0` first, or a size of zeros so far, is
                            // counted.
                            if zeros
                                && (*state != State::Start || inbox.data()[start] == b'0')
                                && !padded(extensions, *size, at - start, *state == State::Start)
                            {
                                return Step::Wrong;
                            }
                            *state = State::Size;
                        }
                        if *state == State::Size && inbox.data()[at..].starts_with(b"\r\n") {
                            at += 2;
                            *state = if *size == 0 { State::EndCr } else { State::Data };
                        }
                    }
                    if *state == State::Data {
                        inbox.skip(at);
                        if inbox.is_empty() {
                            return Step::More;
                        }
                        let count = usize::try_from(*size).unwrap_or(usize::MAX).min(inbox.len());
                        *size -= count as u64;
                        if *size == 0 {
                            *state = State::DataCr;
                            // A body that has had an extension (or a zero before a size) has
                            // them on its chunks, which are not gathered, and behind a chunk that
                            // leaves no room for one of a byte (six bytes with its framing) none
                            // fits: neither looks.
                            if let Some(gathered) = gathered.filter(|_| *extensions == 0 && count + 6 <= GATHER) {
                                let (kept, read) = self::gathered(inbox.data_mut(), count, gathered);
                                if read > count {
                                    let piece = inbox.take(kept);
                                    inbox.skip(read - kept);
                                    return Step::Piece(piece);
                                }
                            }
                        }
                        return Step::Piece(inbox.take(count));
                    }
                    let Some(&byte) = inbox.data().get(at) else {
                        inbox.skip(at);
                        return Step::More;
                    };
                    at += 1;
                    *state = match (*state, byte) {
                        (State::Size | State::SizeLws, b'\t' | b' ') => {
                            *extensions += 1;
                            if *extensions >= EXTENSIONS {
                                return Step::Wrong;
                            }
                            State::SizeLws
                        }
                        // The extensions behind the `;`, to the line's end or the end of what is
                        // read, in one call rather than a turn of this loop a byte.
                        (State::Size | State::SizeLws, b';') => {
                            let Some((inside, read)) = extensions_in(State::ExtStart, &inbox.data()[at..], extensions) else {
                                return Step::Wrong;
                            };
                            at += read;
                            inside
                        }
                        (State::Size | State::ExtName | State::ExtToken | State::ExtValueEnd, b'\r') => State::SizeLf,
                        // The rest of an extension a read ended in.
                        (inside, _) if inside.in_extension() && byte != b'\r' && byte != b'\n' => {
                            let Some((inside, read)) = extensions_in(inside, &inbox.data()[at - 1..], extensions) else {
                                return Step::Wrong;
                            };
                            at += read - 1;
                            inside
                        }
                        // A size line's end where the grammar has none: hyper takes it.
                        (State::SizeLws | State::ExtStart | State::ExtNameWs, b'\r')
                        | (State::ExtValueStart | State::ExtQuoted | State::ExtEscape, b'\r')
                        | (State::ExtValueWs, b'\r') => {
                            #[cfg(test)]
                            SIZE_LINES.set(SIZE_LINES.get() + 1);
                            return Step::Wrong;
                        }
                        (State::SizeLf, b'\n') if *size == 0 => State::EndCr,
                        (State::SizeLf, b'\n') => State::Data,
                        (State::DataCr, b'\r') => State::DataLf,
                        (State::DataLf, b'\n') => State::Start,
                        // An LF with no CR before it ends no line here, and is no byte of a
                        // trailer either (the module's comment): hyper takes it for one.
                        (State::EndCr | State::Trailer, b'\n') => {
                            #[cfg(test)]
                            BARE_LFS.set(BARE_LFS.get() + 1);
                            return Step::Wrong;
                        }
                        (State::EndCr, b'\r') => {
                            if !kept(trailers, byte, false, *limit) {
                                return Step::Wrong;
                            }
                            State::EndLf
                        }
                        (State::EndCr | State::Trailer, _) => {
                            if !kept(trailers, byte, true, *limit) {
                                return Step::Wrong;
                            }
                            if byte == b'\r' {
                                State::TrailerLf
                            } else {
                                State::Trailer
                            }
                        }
                        (State::TrailerLf, b'\n') => {
                            if *lines >= TRAILER_LINES || !kept(trailers, byte, true, *limit) {
                                return Step::Wrong;
                            }
                            *lines += 1;
                            State::EndCr
                        }
                        (State::EndLf, b'\n') => {
                            if !kept(trailers, byte, false, *limit) {
                                return Step::Wrong;
                            }
                            inbox.skip(at);
                            return match trailers.take() {
                                None => Step::End(None),
                                Some(lined) => {
                                    parsed(&lined, usize::from(*lines)).map_or(Step::Wrong, |map| Step::End(Some(map)))
                                }
                            };
                        }
                        _ => return Step::Wrong,
                    };
                }
            }
        }
    }
}

/// Gathers behind a chunk's last byte the chunks that `data` holds whole ([`Decoder::gather`]):
/// `data` begins with that chunk's `kept` bytes. A chunk is gathered where it is the CRLF that
/// ends the chunk before it, a size line of one to fifteen hexadecimal digits, the first of them
/// not `0`, and its CRLF, and all its bytes, ending no more than [`GATHER`] bytes into `data`;
/// its bytes are moved down behind those kept, and `count` is raised by one. The first that is
/// not, or that the bytes do not hold whole, ends the gathering where it begins. So only the
/// framing the decoder reads the same way (no extension, no zero before a size, which counts
/// with the extensions, no size of 16 digits, which could be refused, and not the last chunk's
/// line) is passed over here: the rest is the decoder's. The piece's length and how many bytes
/// of `data` it took.
#[cold]
#[inline(never)]
fn gathered(data: &mut [u8], mut kept: usize, count: &mut u32) -> (usize, usize) {
    let mut read = kept;
    while let Some(&[b'\r', b'\n', first]) = data.get(read..read + 3) {
        if first == b'0' {
            break;
        }
        let (mut size, mut at) = (0_u64, 2);
        while let Some(digit) = data.get(read + at).and_then(|&byte| (byte as char).to_digit(16)) {
            if at == 2 + 15 {
                return (kept, read);
            }
            size = (size << 4) | u64::from(digit);
            at += 1;
        }
        if at == 2 || !data[read + at..].starts_with(b"\r\n") || size > GATHER as u64 {
            break;
        }
        let size = size as usize;
        let start = read + at + 2;
        let end = start + size;
        if end > GATHER.min(data.len()) {
            break;
        }
        data.copy_within(start..end, kept);
        kept += size;
        read = end;
        *count += 1;
    }
    (kept, read)
}

/// Keeps a byte of the trailers: `false` when they are at their limit with it, as hyper counts
/// (a byte is kept and then counted, so the limit is not reached). `begins`: the byte may be the
/// first of them, which hyper does not count; the CR and LF of a body's last line are kept only
/// behind trailers. The room for them grows by as much as they are long and never past `limit`,
/// so they hold no more than that.
fn kept(trailers: &mut Option<Vec<u8>>, byte: u8, begins: bool, limit: usize) -> bool {
    let Some(lined) = trailers else {
        if begins {
            let mut lined = Vec::with_capacity(64.min(limit.max(1)));
            lined.push(byte);
            *trailers = Some(lined);
        }
        return true;
    };
    if lined.len() == lined.capacity() {
        lined.reserve_exact(lined.len().min(limit.saturating_sub(lined.len())).max(1));
    }
    lined.push(byte);
    #[cfg(test)]
    TRAILED.set(TRAILED.get().max(lined.capacity()));
    lined.len() < limit
}

/// A body's trailers, `lines` of them, as hyper makes them (`decode_trailers`).
fn parsed(lined: &[u8], lines: usize) -> Option<HeaderMap> {
    let mut headers = vec![httparse::EMPTY_HEADER; lines];
    let Ok(httparse::Status::Complete((_, headers))) = httparse::parse_headers(lined, &mut headers) else { return None };
    let mut trailers = HeaderMap::new();
    for header in headers {
        let name = HeaderName::from_bytes(header.name.as_bytes()).ok()?;
        trailers.append(name, HeaderValue::from_bytes(header.value).ok()?);
    }
    Some(trailers)
}

/// Why a body could not be read to its end, in hyper's words for each (`hyper::Error`'s), since an
/// app that says why a body failed says it with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Broken {
    /// The body is not framed as its head said, its client closed its side before the end of it,
    /// or the connection failed.
    Reading,
    /// The connection was dropped with the body unfinished (shutdown's grace ran out, or its
    /// answer could not be sent).
    Closed,
}

impl std::fmt::Display for Broken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Broken::Reading => "error reading a body from connection",
            Broken::Closed => "connection closed before message completed",
        })
    }
}

impl std::error::Error for Broken {}

/// How far a body has come.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    /// More may come.
    Open,
    /// All of it has been read: what is in `piece` and `trailers` is the last of it.
    Whole,
    /// It failed: said once, behind the piece given before.
    Failed(Broken),
}

/// What the body the app holds and the connection that reads it share. Each end takes its lock
/// for a few lines and never across a call into anything else.
struct Shared {
    /// A piece read and not yet taken: one at the most.
    piece: Option<Bytes>,
    trailers: Option<Box<HeaderMap>>,
    end: End,
    /// The app asked for a piece and there was none: the connection reads.
    wanted: bool,
    /// The app took a piece since the connection last looked.
    took: bool,
    /// The app dropped the body.
    dropped: bool,
    /// The task that asked for a piece, woken when there is one, or an end.
    reader: Option<Waker>,
    /// The connection's task, woken when a piece is asked for from another task, or the body is
    /// dropped.
    conn: Option<Waker>,
}

/// Where the connection is in a body it reads. The connection's alone, and kept with what the two
/// ends share ([`Ends`]) so that it is in the allocation a body has anyway and not in the
/// connection, which every connection holds whether its requests have bodies or not.
pub(crate) struct Reading {
    pub(crate) decoder: Decoder,
    /// The client waits to be told to send the body (`Expect: 100-continue`) and has not been.
    pub(crate) expects: bool,
    /// The piece the app was last given ended inside a chunk, or inside a body of a known
    /// length, where a read that filled what it was offered did: more of that piece may wait
    /// unread, in the socket or in a transport that reads ahead (`super::Conn::pass`).
    pub(crate) cut: bool,
    /// The body has a known length, and its head and it are no longer than hyper's first read
    /// (`READ`): hyper, which reads that much at once, may have had all of it with the head.
    pub(crate) within: bool,
    /// How many chunks the app has been given behind the first of a piece ([`Decoder::gather`]),
    /// in all: hyper, which gives one a piece, would have given each as a piece of its own
    /// (`super::Conn::pass`).
    pub(crate) gathered: u32,
}

/// A body's two ends, in one allocation: what they share, and the connection's own. Two locks, so
/// the app's end never waits for the connection to read: only the connection takes `conn`.
struct Ends {
    app: Mutex<Shared>,
    conn: Mutex<Reading>,
}

fn locked<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing of an app's runs under either lock, so a panic never holds one.
    shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A request's body as the app is given it: what hyper's `Incoming` is on its connection, with
/// the same answers to the two questions a reader asks before it reads (`size_hint`: exactly what
/// is left of a `Content-Length`, nothing known of a chunked body; `is_end_stream`: a
/// `Content-Length` has been given whole, and never for a chunked body), the same frames (the
/// body's pieces, then its trailers) and an error in the same words.
pub(crate) struct Coming {
    shared: Arc<Ends>,
    /// What is left to give of a `Content-Length`; `None` for a chunked body.
    left: Option<u64>,
}

impl http_body::Body for Coming {
    type Data = Bytes;
    type Error = Broken;

    // In the request-cost probe this removes the boxed body's call to Coming::poll_frame;
    // post-chunked-own counted about 980 fewer instructions a request (callgrind).
    #[inline]
    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, Broken>>> {
        let mut shared = locked(&self.shared.app);
        if let Some(piece) = shared.piece.take() {
            shared.took = true;
            drop(shared);
            if let Some(left) = &mut self.left {
                *left = left.saturating_sub(piece.len() as u64);
            }
            return Poll::Ready(Some(Ok(Frame::data(piece))));
        }
        match shared.end {
            End::Whole => return Poll::Ready(shared.trailers.take().map(|trailers| Ok(Frame::trailers(*trailers)))),
            End::Failed(why) => {
                shared.end = End::Whole;
                return Poll::Ready(Some(Err(why)));
            }
            End::Open => {}
        }
        shared.wanted = true;
        if !shared.reader.as_ref().is_some_and(|reader| reader.will_wake(cx.waker())) {
            shared.reader = Some(cx.waker().clone());
        }
        // Asked from the connection's own task, as a handler asks, the connection looks when the
        // handler has been polled, and is not woken.
        if let Some(conn) = &shared.conn {
            if !conn.will_wake(cx.waker()) {
                conn.wake_by_ref();
            }
        }
        Poll::Pending
    }

    fn is_end_stream(&self) -> bool {
        self.left == Some(0)
    }

    fn size_hint(&self) -> SizeHint {
        self.left.map_or_else(SizeHint::default, SizeHint::with_exact)
    }
}

impl Drop for Coming {
    fn drop(&mut self) {
        let mut shared = locked(&self.shared.app);
        shared.dropped = true;
        // A piece given and not taken stays until the connection has seen that there was one.
        if shared.end == End::Open {
            if let Some(conn) = shared.conn.take() {
                drop(shared);
                conn.wake();
            }
        }
    }
}

/// What the app has done with its body since the connection last looked ([`Feed::looks`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Asks {
    /// It has a piece it has not taken.
    Ready,
    /// It has none. `wanted`: and asked for one.
    Empty { wanted: bool },
    /// It dropped the body. `ready`: with a piece given and not taken; `took`: having taken one
    /// since the connection last looked.
    Dropped { ready: bool, took: bool },
}

/// The connection's end of a body: it reads, and gives the app's end what it read.
pub(crate) struct Feed {
    shared: Arc<Ends>,
}

impl Feed {
    /// A body with this framing: the connection's end of it. `expects`: its client waits to be
    /// told to send it. `within`: [`Reading::within`].
    pub(crate) fn new(decoder: Decoder, expects: bool, within: bool) -> Feed {
        let app = Mutex::new(Shared {
            piece: None,
            trailers: None,
            end: End::Open,
            wanted: false,
            took: false,
            dropped: false,
            reader: None,
            conn: None,
        });
        Feed { shared: Arc::new(Ends { app, conn: Mutex::new(Reading { decoder, expects, cut: false, within, gathered: 0 }) }) }
    }

    /// The app's end of the body, and whether its client waits to be told to send it. Asked
    /// once, before anything of the body is read: what is left to give of a `Content-Length` is
    /// all of it.
    pub(crate) fn coming(&self) -> (Coming, bool) {
        let reading = self.reading();
        let left = match reading.decoder {
            Decoder::Length(length) => Some(length),
            Decoder::Chunked { .. } => None,
        };
        (Coming { shared: self.shared.clone(), left }, reading.expects)
    }

    /// Where the connection is in the body: the connection's own, which nothing else waits for.
    pub(crate) fn reading(&self) -> MutexGuard<'_, Reading> {
        locked(&self.shared.conn)
    }

    /// What the app has done with the body, for the connection's task, which is woken by `cx`
    /// from here on when the app asks from another task or drops the body.
    pub(crate) fn looks(&self, cx: &mut Context<'_>) -> Asks {
        let mut shared = locked(&self.shared.app);
        let took = std::mem::take(&mut shared.took);
        if shared.dropped {
            return Asks::Dropped { ready: shared.piece.take().is_some(), took };
        }
        if !shared.conn.as_ref().is_some_and(|conn| conn.will_wake(cx.waker())) {
            shared.conn = Some(cx.waker().clone());
        }
        if shared.piece.is_some() {
            Asks::Ready
        } else {
            Asks::Empty { wanted: shared.wanted }
        }
    }

    /// Gives the app a piece, and its body's end with it if `whole`. `true` (here and below) when
    /// the one that waited for it is the connection's own task (`cx`), which is not woken: the
    /// connection polls what it holds of the app's again.
    pub(crate) fn give(&self, piece: Bytes, whole: bool, cx: Option<&mut Context<'_>>) -> bool {
        self.put(cx, |shared| {
            shared.piece = Some(piece);
            if whole {
                shared.end = End::Whole;
            }
        })
    }

    /// The body's end, with its trailers.
    pub(crate) fn end(&self, trailers: Option<HeaderMap>, cx: Option<&mut Context<'_>>) -> bool {
        self.put(cx, |shared| {
            shared.trailers = trailers.map(Box::new);
            shared.end = End::Whole;
        })
    }

    /// The body cannot be read further.
    pub(crate) fn fail(&self, why: Broken, cx: Option<&mut Context<'_>>) -> bool {
        self.put(cx, |shared| shared.end = End::Failed(why))
    }

    /// Changes what the two ends share, and wakes the task that waits for it, unless it is this
    /// one (`cx`).
    fn put(&self, cx: Option<&mut Context<'_>>, change: impl FnOnce(&mut Shared)) -> bool {
        let mut shared = locked(&self.shared.app);
        if shared.end != End::Open {
            return false;
        }
        change(&mut shared);
        shared.wanted = false;
        let reader = shared.reader.take();
        drop(shared);
        let Some(reader) = reader else { return false };
        if cx.is_some_and(|cx| reader.will_wake(cx.waker())) {
            return true;
        }
        reader.wake();
        false
    }
}

impl Drop for Feed {
    /// A connection that ends with a body unfinished: whoever still holds the body is told.
    fn drop(&mut self) {
        self.put(None, |shared| shared.end = End::Failed(Broken::Closed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An extension read a byte at a time with [`extension`], as [`extensions_in`] reads it with
    /// the table made from it: the same result, count and refusals.
    fn extensions_by_byte(mut state: State, bytes: &[u8], extensions: &mut u32) -> Option<(State, usize)> {
        let mut read = 0;
        for &byte in bytes {
            if byte == b'\r' || byte == b'\n' {
                break;
            }
            *extensions += 1;
            if *extensions >= EXTENSIONS {
                return None;
            }
            let Some(next) = extension(state, byte) else {
                SIZE_LINES.set(SIZE_LINES.get() + 1);
                return None;
            };
            state = next;
            read += 1;
        }
        Some((state, read))
    }

    /// The table of token bytes is RFC 9110 5.6.2's list, and an extension read through the table
    /// made from the grammar is read as the grammar reads it a byte at a time: for every state an
    /// extension has and every byte, and lines that come to the limit.
    #[test]
    fn the_extension_table_reads_as_the_grammar() {
        for byte in 0..=u8::MAX {
            assert_eq!(is_tchar(byte), byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte), "{byte}");
        }
        let same = |state: State, bytes: &[u8], extensions: u32| {
            let (mut table, mut by_byte) = (extensions, extensions);
            let before = SIZE_LINES.get();
            let read = extensions_in(state, bytes, &mut table);
            let refused = SIZE_LINES.get() - before;
            assert_eq!(read, extensions_by_byte(state, bytes, &mut by_byte), "{state:?} {bytes:?} {extensions}");
            assert_eq!(SIZE_LINES.get() - before - refused, refused, "{state:?} {bytes:?} {extensions}");
            if read.is_some() {
                assert_eq!(table, by_byte, "{state:?} {bytes:?} {extensions}");
            }
        };
        let states = [
            State::ExtStart,
            State::ExtName,
            State::ExtNameWs,
            State::ExtValueStart,
            State::ExtToken,
            State::ExtQuoted,
            State::ExtEscape,
            State::ExtValueEnd,
            State::ExtValueWs,
        ];
        let lines: [&[u8]; 6] = [b"a=b", b"a=b;c", b" a = \"q\\\"d\" ; e\r\n", b"a=\"x", b"a b", b"a=b\n"];
        for state in states {
            assert!(state.in_extension());
            for byte in 0..=u8::MAX {
                let around: [&[u8]; 4] = [&[byte], &[byte, b'a'], &[b'a', byte], &[byte, b'\r', b'\n']];
                for bytes in around {
                    same(state, bytes, 0);
                }
            }
            for line in lines {
                for cut in 0..=line.len() {
                    same(state, &line[cut..], 0);
                    for room in 0..4 {
                        same(state, &line[cut..], EXTENSIONS - 1 - room);
                    }
                }
            }
        }
    }

    /// The limit on trailers these tests give a body.
    const LIMIT: usize = 16 * 1024;

    /// The pieces of a body sent whole, and whether it was read to its end: `None` where it is
    /// refused.
    fn read(mut decoder: Decoder, sent: &[u8]) -> Option<(Vec<u8>, Option<HeaderMap>, usize)> {
        let mut inbox = Inbox::holding(sent);
        let mut body = Vec::new();
        loop {
            match decoder.step(&mut inbox) {
                Step::Piece(piece) => body.extend_from_slice(&piece),
                Step::End(trailers) => return Some((body, trailers, inbox.len())),
                Step::More | Step::Wrong => return None,
            }
        }
    }

    fn chunks(sent: &str) -> Option<(String, usize)> {
        read(Decoder::chunked(LIMIT), sent.as_bytes()).map(|(body, _, left)| (String::from_utf8(body).unwrap(), left))
    }

    #[test]
    fn a_chunked_body_ends_at_its_empty_line_and_takes_nothing_behind_it() {
        assert_eq!(chunks("5\r\nhello\r\n0\r\n\r\nGET /"), Some(("hello".to_owned(), 5)));
        assert_eq!(chunks("5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n"), Some(("hello world".to_owned(), 0)));
        assert_eq!(chunks("0\r\n\r\n"), Some((String::new(), 0)));
        assert_eq!(chunks("A\r\n0123456789\r\na\r\n0123456789\r\n00\r\n\r\n"), Some(("01234567890123456789".to_owned(), 0)));
        // Extensions as RFC 9112 7.1.1 has them: spaces and tabs before a `;` and around a `=`, a
        // value a token or a quoted string with quoted pairs and bytes past ASCII in it; and zeros
        // before a size.
        assert_eq!(chunks("5 \t;a=\"b c\"\r\nhello\r\n0;x\r\n\r\n"), Some(("hello".to_owned(), 0)));
        assert_eq!(chunks("5;a = b ; c\t=\t\"\\\"d\\\\\u{e9}\" ;e;f\r\nhello\r\n0 ;x\r\n\r\n"), Some(("hello".to_owned(), 0)));
        assert_eq!(chunks("5;!#$%&'*+-.^_`|~09AZaz=!#$%&'*+-.^_`|~\r\nhello\r\n0\r\n\r\n"), Some(("hello".to_owned(), 0)));
        assert_eq!(chunks(&format!("{}5\r\nhello\r\n0\r\n\r\n", "0".repeat(40))), Some(("hello".to_owned(), 0)));
    }

    /// RFC 9112 7.1.1's size line, where hyper takes any byte but CR and LF behind a `;` and
    /// spaces and tabs behind a size to the line's end: a line it does not have is refused here,
    /// at the byte it has no place for.
    #[test]
    fn a_size_line_the_grammar_does_not_have_is_refused() {
        let wrong = [
            // A `;` with no name behind it, at the line's end and before another.
            "5;",
            "5; ",
            "5;;a",
            "5;a;",
            "5;=b",
            // A byte no token holds, in a name and in a value.
            "5;bad[=x",
            "5;a=b[",
            "5;a=b=c",
            "5;a/b",
            "5;a=\u{e9}",
            // A control byte, in a name, a value and a quoted string, and DEL.
            "5;\0ext",
            "5;a=\x01",
            "5;a=\"b\x01\"",
            "5;a=\"\x7f\"",
            "5;a=\"\\\x01\"",
            // Spaces and tabs before the line's end, where the grammar has them only before a
            // `;` and around a `=`.
            "5 ",
            "5\t",
            "5 \t",
            "5;a ",
            "5;a=b ",
            "5;a=\"b\" ",
            // A value that does not end, or is missing.
            "5;a=",
            "5;a= ",
            "5;a=\"b",
            "5;a=\"b\\",
            "5;a=\"b\"c",
        ];
        for line in wrong {
            let sent = format!("{line}\r\nhello\r\n0\r\n\r\n");
            SIZE_LINES.set(0);
            assert_eq!(chunks(&sent), None, "{line:?}");
            assert_eq!(SIZE_LINES.get(), 1, "{line:?} is not counted as a line hyper takes");
        }
    }

    /// The zeros before a size and the spaces and tabs before its `;` are counted with the
    /// extensions, against the same 16 KiB a body, as whole and a byte at a time; a size's own
    /// first digit is not, and neither is the `0` of the last chunk.
    #[test]
    fn padding_on_a_size_line_is_counted_with_the_extensions() {
        let zeros = |count: usize| format!("{}5\r\nhello\r\n0\r\n\r\n", "0".repeat(count));
        let spaces = |count: usize| format!("5{};a\r\nhello\r\n0\r\n\r\n", " ".repeat(count));
        let limit = EXTENSIONS as usize;
        let cases = [(zeros(limit - 1), true), (zeros(limit), false), (spaces(limit - 2), true), (spaces(limit - 1), false)];
        for (sent, taken) in &cases {
            assert_eq!(chunks(sent).is_some(), *taken, "{} bytes", sent.len());
            let mut decoder = Decoder::chunked(LIMIT);
            let ended = sent.bytes().try_fold((), |(), byte| {
                let mut inbox = Inbox::holding(&[byte]);
                loop {
                    match decoder.step(&mut inbox) {
                        Step::Piece(_) => {}
                        Step::End(_) => return Ok(()),
                        Step::More => return Ok(()),
                        Step::Wrong => return Err(()),
                    }
                }
            });
            assert_eq!(ended.is_ok(), *taken, "{} bytes a byte at a time", sent.len());
        }
        // Counted through the body: a zero before each of many sizes adds up, where the sizes
        // alone do not.
        let many = |zero: &str, count: usize| format!("{}0\r\n\r\n", format!("{zero}1\r\nx\r\n").repeat(count));
        assert!(chunks(&many("", limit + 10)).is_some());
        assert!(chunks(&many("0", limit - 1)).is_some());
        assert!(chunks(&many("0", limit)).is_none());
    }

    #[test]
    fn a_chunked_body_that_is_not_framed_as_the_grammar_has_it_is_refused() {
        let wrong = [
            // A size that does not begin with a digit, or is not one.
            "\r\nhello\r\n0\r\n\r\n",
            " 5\r\nhello\r\n0\r\n\r\n",
            "+5\r\nhello\r\n0\r\n\r\n",
            "-5\r\nhello\r\n0\r\n\r\n",
            "0x5\r\nhello\r\n0\r\n\r\n",
            "5g\r\nhello\r\n0\r\n\r\n",
            "5 5\r\nhello\r\n0\r\n\r\n",
            // One that does not fit 64 bits, where one that just does is a chunk that has not come.
            "10000000000000000\r\nhello\r\n0\r\n\r\n",
            // And one that, cut to 64 bits, is the size of the chunk behind it.
            "10000000000000005\r\nhello\r\n0\r\n\r\n",
            // A line end that is not CRLF: behind a size, an extension, a chunk and the last chunk.
            "5\nhello\r\n0\r\n\r\n",
            "5\rhello\r\n0\r\n\r\n",
            "5;a\nhello\r\n0\r\n\r\n",
            "5;a\rhello\r\n0\r\n\r\n",
            "5\r\nhello\n0\r\n\r\n",
            "5\r\nhello\r0\r\n\r\n",
            "5\r\nhelloXX0\r\n\r\n",
            "0\n\r\n",
            "0\r\n\r\r",
            // And among the trailers, where hyper reads on: an LF with no CR before it.
            "0\r\n\n",
            "0\r\na: b\n\r\n",
            "0\r\na: b\nc: d\r\n\r\n",
            "0\r\na: b\r\n\n",
            // A CR with no LF behind it.
            "0\r\na: b\rc: d\r\n\r\n",
            // A trailer that is no header line.
            "0\r\na : b\r\n\r\n",
            "0\r\n a: b\r\n\r\n",
            "0\r\nab\r\n\r\n",
            "0\r\na: b\r\n c\r\n\r\n",
        ];
        for sent in wrong {
            assert_eq!(chunks(sent), None, "{sent:?}");
        }
        assert!(matches!(Decoder::chunked(LIMIT).step(&mut Inbox::holding(b"FFFFFFFFFFFFFFFF\r\nhello")), Step::Piece(_)));
        // The size past 64 bits is refused at its seventeenth digit and not before, wherever a
        // read ends among its digits, and nothing is taken with the refusal.
        let digits = b"10000000000000000";
        for cut in 0..digits.len() {
            let mut decoder = Decoder::chunked(LIMIT);
            if cut > 0 {
                let mut inbox = Inbox::holding(&digits[..cut]);
                assert!(matches!(decoder.step(&mut inbox), Step::More), "cut at {cut}");
                assert_eq!(inbox.len(), 0, "cut at {cut}");
            }
            let mut inbox = Inbox::holding(&digits[cut..]);
            assert!(matches!(decoder.step(&mut inbox), Step::Wrong), "cut at {cut}");
            assert_eq!(inbox.len(), digits.len() - cut, "cut at {cut}");
        }
    }

    #[test]
    fn a_bare_lf_fails_the_trailer_without_waiting_for_more() {
        for prefix in [b"0\r\n".as_slice(), b"0\r\nx-first: value"] {
            let mut decoder = Decoder::chunked(LIMIT);
            assert!(matches!(decoder.step(&mut Inbox::holding(prefix)), Step::More), "{prefix:?}");
            assert!(matches!(decoder.step(&mut Inbox::holding(b"\n")), Step::Wrong), "{prefix:?}");
        }
    }

    /// Behind a chunk's data, the body's end is found to be all that can come next only where the
    /// last chunk's size line has begun, `0` and then a byte that is no digit; and where it is
    /// found, the next step gives no piece and waits for nothing.
    #[test]
    fn only_the_last_chunks_line_ends_a_body_next() {
        let behind: [(&[u8], bool); 9] = [
            (b"\r\n0\r\n\r\n", true),
            (b"\r\n0 \t;probe=sample\r\n\r\n", true),
            (b"\r\n0\r\nx-t: 1\r\n\r\n", true),
            (b"\r\n00\r\n\r\n", false),
            (b"\r\n0", false),
            (b"\r\n0a\r\n", false),
            (b"\r\n1\r\ny\r\n0\r\n\r\n", false),
            (b"\r", false),
            (b"", false),
        ];
        for (after, ends) in behind {
            let mut decoder = Decoder::chunked(LIMIT);
            let mut inbox = Inbox::holding(&[b"1\r\nx".as_slice(), after].concat());
            assert!(matches!(decoder.step(&mut inbox), Step::Piece(_)));
            assert_eq!(decoder.ends_next(inbox.data()), ends, "{after:?}");
            if ends {
                assert!(matches!(decoder.step(&mut inbox), Step::End(_)), "{after:?}");
            }
        }
        assert!(Decoder::chunked(LIMIT).ends_next(b"0\r\n\r\n"));
        assert!(!Decoder::chunked(LIMIT).ends_next(b"10\r\n"));
    }

    #[test]
    fn trailers_are_a_map_of_their_own_whatever_their_names() {
        let (body, trailers, left) =
            read(Decoder::chunked(LIMIT), b"1\r\nx\r\n0\r\nx-t: 1\r\nContent-Length: 9\r\nx-t: 2\r\n\r\nrest").unwrap();
        let trailers = trailers.unwrap();
        assert_eq!((body, left), (b"x".to_vec(), 4));
        assert_eq!(trailers.get_all("x-t").iter().collect::<Vec<_>>(), ["1", "2"]);
        assert_eq!(trailers["content-length"], "9");
    }

    /// The limits are hyper's, to the byte: 16,383 bytes of extensions in a body and no more;
    /// trailers of a byte less than their limit with their line ends and no more; 100 trailers
    /// and no more.
    #[test]
    fn extensions_and_trailers_are_held_to_hypers_limits() {
        let extended = |bytes: usize| format!("1;{}\r\nx\r\n0\r\n\r\n", "e".repeat(bytes));
        assert!(chunks(&extended(EXTENSIONS as usize - 1)).is_some());
        assert!(chunks(&extended(EXTENSIONS as usize)).is_none());
        // Counted through the body, not a chunk at a time.
        let spread = |chunks: usize| format!("{}0\r\n\r\n", "1;eeeeeee\r\nx\r\n".repeat(chunks));
        assert!(chunks(&spread(EXTENSIONS as usize / 7)).is_some());
        assert!(chunks(&spread(EXTENSIONS as usize / 7 + 1)).is_none());
        // `a: ` and the two line ends are 7 bytes.
        let trailed = |bytes: usize| format!("0\r\na: {}\r\n\r\n", "v".repeat(bytes));
        assert!(chunks(&trailed(LIMIT - 8)).is_some());
        assert!(chunks(&trailed(LIMIT - 7)).is_none());
        // The limit is the one the body was given, and what is held for them is no more.
        let short = |bytes: usize| read(Decoder::chunked(700), trailed(bytes).as_bytes());
        TRAILED.set(0);
        assert!(short(700 - 8).is_some() && short(700 - 7).is_none() && short(5000).is_none());
        assert!(TRAILED.get() <= 700, "{} bytes were held for trailers", TRAILED.get());
        let lined = |lines: usize| format!("0\r\n{}\r\n", "a: b\r\n".repeat(lines));
        assert!(chunks(&lined(100)).is_some());
        assert!(chunks(&lined(101)).is_none());
    }

    /// A body's bytes given to one decoder in the pieces `cuts` makes of them: its pieces, or
    /// whether it was refused or not read to its end.
    fn read_in(sent: &[u8], cuts: &[usize]) -> Result<Vec<u8>, &'static str> {
        let (mut decoder, mut body, mut from) = (Decoder::chunked(LIMIT), Vec::new(), 0);
        for &to in cuts.iter().chain([&sent.len()]) {
            let mut inbox = Inbox::holding(&sent[from..to]);
            from = to;
            loop {
                match decoder.step(&mut inbox) {
                    Step::Piece(piece) => body.extend_from_slice(&piece),
                    Step::End(_) => return Ok(body),
                    Step::More => break,
                    Step::Wrong => return Err("refused"),
                }
            }
        }
        Err("not ended")
    }

    /// The extensions and the padding are counted through the body across reads, whatever byte a
    /// read ends on: a space before an `=` and one between a value and the next `;` (a read that
    /// ends behind either ends in the white space the grammar allows there), a quoted value with a
    /// quoted pair in it, a second extension behind a `;`, and zeros before a later size that
    /// bring the body to 16,383 counted bytes are taken, and one zero more is refused, given
    /// whole, a byte at a time, and cut in two at every byte near where the count changes how it
    /// goes (each extension's `;`, spaces, `=`, quotes and quoted pair, the padding's start and its
    /// end, which is the 16,383/16,384 edge) and every 97th elsewhere.
    #[test]
    fn extensions_are_counted_the_same_wherever_a_read_ends() {
        // The space before the first `;` and the fourteen bytes behind it count 15.
        let tail = "1\r\ny\r\n0\r\n\r\n";
        let body = |zeros: usize| format!("1 ;a =\"b\\\"c\" ;d=e\r\nx\r\n{}{tail}", "0".repeat(zeros));
        let zeros = EXTENSIONS as usize - 1 - 15;
        for (zeros, taken) in [(zeros, true), (zeros + 1, false)] {
            let sent = body(zeros);
            let sent = sent.as_bytes();
            let expected = if taken { Ok(b"xy".to_vec()) } else { Err("refused") };
            assert_eq!(read_in(sent, &[]), expected, "{zeros} zeros, whole");
            // Where the padding begins, and where it ends with the edge's last counted byte.
            let end = sent.len() - tail.len();
            let start = end - zeros;
            let line = sent.iter().position(|&byte| byte == b'\n').unwrap();
            let marks: Vec<usize> =
                (0..=line).filter(|&at| matches!(sent[at], b' ' | b';' | b'=' | b'"' | b'\\' | b'\r')).collect();
            let cuts = (1..sent.len()).filter(|&cut| {
                cut.abs_diff(start) < 64
                    || cut.abs_diff(end) < 64
                    || marks.iter().any(|&mark| cut.abs_diff(mark) <= 8)
                    || cut % 97 == 0
            });
            for cut in cuts {
                assert_eq!(read_in(sent, &[cut]), expected, "{zeros} zeros, cut at {cut}");
            }
            let every: Vec<usize> = (1..sent.len()).collect();
            assert_eq!(read_in(sent, &every), expected, "{zeros} zeros, a byte at a time");
        }
    }

    /// A body is found the same however its bytes are cut: here every body above that is whole,
    /// given a byte at a time.
    #[test]
    fn a_body_is_read_the_same_a_byte_at_a_time() {
        let bodies = ["5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n", "5 ;a=b\r\nhello\r\n0\r\nx-t: 1\r\ny: 2\r\n\r\n", "0\r\n\r\n"];
        for sent in bodies {
            let (whole, trailers, _) = read(Decoder::chunked(LIMIT), sent.as_bytes()).unwrap();
            let (mut decoder, mut body, mut ended) = (Decoder::chunked(LIMIT), Vec::new(), None);
            for byte in sent.bytes() {
                assert!(ended.is_none(), "{sent:?} ended before its last byte");
                let mut inbox = Inbox::holding(&[byte]);
                loop {
                    match decoder.step(&mut inbox) {
                        Step::Piece(piece) => body.extend_from_slice(&piece),
                        Step::End(trailers) => break ended = Some(trailers),
                        Step::More => break,
                        Step::Wrong => panic!("{sent:?} refused"),
                    }
                }
                assert_eq!(inbox.len(), 0);
            }
            assert_eq!((body, ended), (whole, Some(trailers)), "{sent:?}");
        }
        // And cut in two at every byte, where the second read holds the rest together: sizes of
        // several digits, zeros before one, and the line ends behind sizes and chunks.
        let sent = b"1\r\nx\r\n00A\r\n0123456789\r\n1a ;e\r\nabcdefghijklmnopqrstuvwxyz\r\n0\r\nx-t: 1\r\n\r\nTAIL";
        let (whole, trailers, left) = read(Decoder::chunked(LIMIT), sent).unwrap();
        assert_eq!((whole.len(), left), (37, 4));
        for cut in 1..sent.len() - 4 {
            let (mut decoder, mut body) = (Decoder::chunked(LIMIT), Vec::new());
            let mut inbox = Inbox::holding(&sent[..cut]);
            loop {
                match decoder.step(&mut inbox) {
                    Step::Piece(piece) => body.extend_from_slice(&piece),
                    Step::More => break,
                    Step::End(_) | Step::Wrong => panic!("cut at {cut}: ended or refused before the rest came"),
                }
            }
            assert_eq!(inbox.len(), 0, "cut at {cut}");
            let mut inbox = Inbox::holding(&sent[cut..]);
            let ended = loop {
                match decoder.step(&mut inbox) {
                    Step::Piece(piece) => body.extend_from_slice(&piece),
                    Step::End(trailers) => break trailers,
                    Step::More | Step::Wrong => panic!("cut at {cut}: not read to its end"),
                }
            };
            assert_eq!((&body, &ended, inbox.len()), (&whole, &trailers, 4), "cut at {cut}");
        }
        let mut decoder = Decoder::length(3);
        let mut inbox = Inbox::holding(b"abcd");
        assert!(matches!(decoder.step(&mut inbox), Step::Piece(piece) if piece == "abc"));
        assert!(decoder.given() && inbox.len() == 1);
        assert!(matches!(decoder.step(&mut inbox), Step::End(None)));
    }

    /// What one decoder makes of `sent` in the reads `cuts` makes of it, by [`Decoder::step`] or
    /// by [`Decoder::gather`]: the body's bytes, how it ended, how many bytes were left behind
    /// where it did, the size of each piece and how many chunks were gathered.
    fn decoded(sent: &[u8], cuts: &[usize], gathering: bool) -> (Vec<u8>, String, usize, Vec<usize>, u32) {
        let (mut decoder, mut body, mut sizes, mut gathered, mut from) = (Decoder::chunked(LIMIT), Vec::new(), Vec::new(), 0, 0);
        let mut left = Vec::new();
        for &to in cuts.iter().chain([&sent.len()]) {
            // What a read left unread is still held when the next brings more, as in a connection.
            let mut inbox = Inbox::holding(&[std::mem::take(&mut left).as_slice(), &sent[from..to]].concat());
            from = to;
            loop {
                let step = if gathering { decoder.gather(&mut inbox, &mut gathered) } else { decoder.step(&mut inbox) };
                let ended = match step {
                    Step::Piece(piece) => {
                        sizes.push(piece.len());
                        body.extend_from_slice(&piece);
                        continue;
                    }
                    Step::More => {
                        left = inbox.data().to_vec();
                        break;
                    }
                    Step::End(trailers) => format!("ended {trailers:?}"),
                    Step::Wrong => "refused".to_owned(),
                };
                return (body, ended, inbox.len() + sent.len() - to, sizes, gathered);
            }
        }
        (body, "not ended".to_owned(), 0, sizes, gathered)
    }

    /// Gathering changes only where a body's pieces end: wherever a read ends, the body's bytes,
    /// its end, its refusal and what is left behind it are what a decoder that does not gather
    /// finds, each chunk gathered is one piece fewer, and a piece that gathered is no longer than
    /// [`GATHER`]. The bodies have chunks that are gathered and every kind that is not: an
    /// extension, zeros before a size, a size of sixteen digits, a chunk past the bound, the last
    /// chunk's line, and framing that is wrong behind chunks that were gathered.
    #[test]
    fn gathering_changes_only_where_pieces_end() {
        let ones = format!("{}0\r\n\r\n", "1\r\na\r\n".repeat(50));
        let large = format!("FA\r\n{}\r\n1\r\nc\r\n1\r\nd\r\n0\r\n\r\n", "b".repeat(250));
        let bodies = [
            ones.as_str(),
            large.as_str(),
            "1\r\na\r\n2\r\nbc\r\nA\r\n0123456789\r\n1;e\r\nx\r\n01\r\ny\r\n1\r\nz\r\n0\r\nx-t: 1\r\n\r\nTAIL",
            "1\r\na\r\nFFFFFFFFFFFFFFFF\r\nb",
            "1\r\na\r\nFFFFFFFFFFFFFFF\r\nb",
            "1\r\na\r\n10000000000000000\r\nb",
            "1\r\na\r\n1\r\nb\r\n1\r\nc\r\nzz\r\n",
            "1\r\na\r\n1\r\nbX\r\n0\r\n\r\n",
            "1\r\na\r\n1\nb\r\n0\r\n\r\n",
            "1\r\na\r\n1 \r\nb\r\n0\r\n\r\n",
            "1\r\na\r\n1\r\nb\r\n0\r\na: b\n\r\n",
        ];
        for sent in bodies {
            let sent = sent.as_bytes();
            let every: Vec<usize> = (1..sent.len()).collect();
            let cuts = (0..sent.len()).map(|cut| if cut == 0 { vec![] } else { vec![cut] }).chain([every]);
            for cuts in cuts {
                let (body, ended, left, sizes, none) = decoded(sent, &cuts, false);
                let (gathered_body, gathered_end, gathered_left, gathered_sizes, gathered) = decoded(sent, &cuts, true);
                let what = || format!("{:?} cut at {cuts:?}", String::from_utf8_lossy(sent));
                assert_eq!(none, 0);
                assert_eq!((&gathered_body, &gathered_end, gathered_left), (&body, &ended, left), "{}", what());
                assert_eq!(gathered_sizes.len() + gathered as usize, sizes.len(), "{}", what());
                assert!(gathered_sizes.iter().all(|&size| size <= GATHER || sizes.contains(&size)), "{}", what());
            }
        }
    }

    /// A piece gathers the one-byte chunks a read holds up to the bound in bytes, six bytes a
    /// chunk behind its own; a chunk is never split to fill it, and one past it is not gathered.
    #[test]
    fn a_gathered_piece_is_bounded_by_bytes() {
        let most = 1 + (GATHER - 1) / 6;
        let ones = format!("{}0\r\n\r\n", "1\r\na\r\n".repeat(100));
        let (body, _, _, sizes, gathered) = decoded(ones.as_bytes(), &[], true);
        let mut pieces = vec![most; 100 / most];
        pieces.extend((100 % most > 0).then_some(100 % most));
        assert!(pieces.len() >= 3, "the body is several pieces");
        let count = pieces.len() as u32;
        assert_eq!((body.len(), sizes, gathered), (100, pieces, 100 - count));
        // A chunk that leaves room for one more of a byte, with its framing, and no more.
        let sent = |first: usize| format!("{first:x}\r\n{}\r\n1\r\nc\r\n1\r\nd\r\n0\r\n\r\n", "b".repeat(first));
        assert_eq!(decoded(sent(GATHER - 6).as_bytes(), &[], true).3, [GATHER - 5, 1]);
        // One a byte longer takes in none; the two behind it are gathered into the next piece.
        assert_eq!(decoded(sent(GATHER - 5).as_bytes(), &[], true).3, [GATHER - 5, 2]);
        // A chunk behind that would cross the bound is left whole for the next piece.
        let crossing = format!("1\r\na\r\nFA\r\n{}\r\n0\r\n\r\n", "b".repeat(250));
        assert_eq!(decoded(crossing.as_bytes(), &[], true).3, [1, 250]);
        // A body that has had an extension, or a zero before a size, gathers no more chunks.
        for sent in ["1;x\r\na\r\n1\r\nb\r\n1\r\nc\r\n0\r\n\r\n", "01\r\na\r\n1\r\nb\r\n1\r\nc\r\n0\r\n\r\n"] {
            assert_eq!(decoded(sent.as_bytes(), &[], true).3, [1, 1, 1], "{sent:?}");
        }
        assert_eq!(decoded(b"1\r\na\r\n1\r\nb\r\n1;x\r\nc\r\n1\r\nd\r\n1\r\ne\r\n0\r\n\r\n", &[], true).3, [2, 1, 1, 1]);
    }
}
