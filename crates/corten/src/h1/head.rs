//! A request's head read from the bytes a client sent, and an answer's head written.
//!
//! The head is read by `httparse`, the parser hyper reads requests with, with the settings hyper's
//! server gives it (its defaults, at most 100 headers), and what it found is made into the same
//! `http` types by the same constructors (`proto/h1/role.rs`, `Server::parse`, in hyper 1.13.1), or,
//! for the names listed in [`field_name`], the same `HeaderName` taken by its bytes.
//! So what is refused is what hyper refuses, at the same byte: a folded header
//! line, whitespace before a header's colon, a bare CR, NUL and other control bytes, a method that
//! is not a token, a version that is not `HTTP/1.0` or `HTTP/1.1`, more than 100 headers, a target
//! or a header name longer than `http` has a type for; and what is accepted is what it accepts
//! (empty lines before the request line, a bare LF for a line end).
//!
//! **What a head says about its body** ([`Framing`]) is read as hyper reads it, line for line in
//! the head's order (`Server::parse` again), except for conflicting framing and transfer
//! codings Corten cannot decode (RFC 9112 sections 6.1 and 6.3):
//! 1. A head with both a `Content-Length` and a `Transfer-Encoding` line is a 400, in either
//!    order and whatever either says, and the connection is closed with nothing behind the head
//!    read. hyper reads such a body by its chunks and closes behind the answer, which the RFC
//!    also allows; but a proxy in front that took the length for the frame, with a length
//!    shorter than the chunks, sends the next client's request behind it, and hyper reads that
//!    request into this one's body, for this request's handler. Refused at the head, no byte of
//!    it is read.
//! 2. A `Transfer-Encoding` whose last coding is not `chunked`, read as hyper reads it (the last
//!    item of the line's list, in any case, with spaces around it and nothing else: not
//!    `chunked;q=1`, not an empty item behind a comma, not a value with a byte outside visible
//!    ASCII), is a 400; and so is
//!    any `Transfer-Encoding` on an HTTP/1.0 request. When the last line ends in `chunked`,
//!    any preceding item or line gets 501. hyper removes only the final layer and gives
//!    the app the still-coded bytes.
//! 3. A `Content-Length` is decimal digits and nothing else: a sign, a space inside it, a comma
//!    (a list, even of equal numbers), `0x`, a fraction, an empty value and a number that does
//!    not fit 64 bits are each a 400. Two lines that say the same number are one, and the app is
//!    given the first; two that differ are a 400. The two largest numbers 64 bits hold are a 431,
//!    as with hyper, which keeps them for meanings of its own.
//! 4. With neither, there is no body: the message ends where its head does.
//!
//! No method changes any of this: a `GET`, a `HEAD` or a `DELETE` with a body has the body its
//! head frames, read as any other, so the bytes behind it are never taken for a request.
//!
//! `Expect: 100-continue`, the whole value in any case, on the last such line, says the client
//! waits to be told to send its body ([`Said::expects`]).
//!
//! An HTTP/1.0 request opts in to keeping the connection with an exact `keep-alive` token.
//! A `close` token in any `Connection` line takes precedence. Only HTTP/1.1 can offer a
//! protocol switch or open a tunnel for a registered [`crate::App::connect`] endpoint.
//!
//! The answer's head is written as hyper 1.13.1 writes it (`proto/h1/role.rs`, `Server::encode`,
//! and `proto/h1/conn.rs`, `enforce_version`): names in lower case in the order the map gives
//! them, `connection`, `content-length`, `transfer-encoding` and `date` chosen the same way.
//! What hyper writes and this does not: a `Trailer` line, since the trailers it announces are
//! not sent; a reason phrase other than the status's own (`hyper::ext::ReasonPhrase`); where no
//! content follows, a `Content-Length` that is not a decimal number, or a second length
//! ([`Unsendable`]); and an HTTP/1.1 `500` in place of an interim answer without
//! `connection: close` ([`final_status`]).

use std::{
    cell::RefCell,
    mem::MaybeUninit,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bytes::Bytes;
use http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Version};

use crate::app::PlannedRead;

/// The most headers a request may have, as hyper's (`DEFAULT_MAX_HEADERS`).
const MAX_HEADERS: usize = 100;
/// The longest request target, as hyper's (`MAX_URI_LEN`): what `http::Uri` can hold.
const MAX_URI: usize = (u16::MAX - 1) as usize;
/// The longest header name, as hyper's (`record_header_indices` refuses one of 64 KiB): what
/// `http::HeaderName` can hold.
const MAX_NAME: usize = u16::MAX as usize;
/// What a client opens an HTTP/2 connection with: refused without an answer, as hyper does.
pub(super) const H2_PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

/// Why a head is refused, and so its connection closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// 400.
    Bad,
    /// 431: the head, or its number of headers, is over the limit.
    TooLarge,
    /// 414.
    UriTooLong,
    /// 501: a method as long as the head limit or an unsupported transfer coding (RFC 9112 3, 6.1).
    NotImplemented,
    /// The complete HTTP/2 client preface: close without an HTTP/1 answer.
    Http2,
}

impl Refusal {
    /// After a complete head was taken, hyper skips unread line endings and checks for a
    /// buffered HTTP/2 preface before writing a refusal. It does not wait for any more bytes.
    pub(super) fn after_taken_head(self, unread: &[u8]) -> Self {
        // Bytes after an unsupported transfer coding cannot change the head's 501.
        if self == Self::NotImplemented {
            return self;
        }
        let lines = unread.iter().take_while(|byte| matches!(byte, b'\r' | b'\n')).count();
        if unread[lines..].starts_with(H2_PREFACE) {
            Self::Http2
        } else {
            self
        }
    }

    pub fn status(self) -> Option<StatusCode> {
        Some(match self {
            Refusal::Bad => StatusCode::BAD_REQUEST,
            Refusal::TooLarge => StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE,
            Refusal::UriTooLong => StatusCode::URI_TOO_LONG,
            Refusal::NotImplemented => StatusCode::NOT_IMPLEMENTED,
            Refusal::Http2 => return None,
        })
    }
}

/// The longest method in IANA's registry of HTTP methods, `UPDATEREDIRECTREF` (RFC 5323's
/// `BASELINE-CONTROL` and the rest are shorter).
const LONGEST_METHOD: usize = "UPDATEREDIRECTREF".len();

/// Why a head that reaches `limit` is refused: a method that has not ended within it, and is
/// longer than any method HTTP knows, is one no server implements, which RFC 9112 3 answers with
/// a 501 ("a method longer than any that it implements"); anything else is a head too large
/// (431). `bytes` and `limit` are what is left behind the empty lines dropped before the head,
/// which count against the limit, so the method is measured against what they leave it: the
/// same bytes and the same rest of the limit however the lines and the method were read. Where
/// that rest is [`LONGEST_METHOD`] bytes or fewer, a method that fills it could be one HTTP
/// knows (`GET` fills 3, and behind 30 bytes of lines in a limit of 32 fills the rest), so the
/// head is shown too large and not its method too long: the 431. Looked at only once the head
/// is refused.
#[cold]
pub(crate) fn too_large(bytes: &[u8], limit: usize) -> Refusal {
    refused(bytes, limit, Refusal::TooLarge)
}

/// What a head is refused with when its bytes, or the limit, refuse it for `why`: the 501 of
/// [`too_large`] where a method fills what is left of the limit, whatever else is wrong in the
/// bytes behind it. Those are bytes past the limit, which a read that stops at the limit does not
/// bring, and the parser can see them only where they came together with the method (too many
/// headers behind it, a byte no line has), so the method decides for both reads. Looked at only
/// once the head is refused.
#[cold]
pub(crate) fn refused(bytes: &[u8], limit: usize, why: Refusal) -> Refusal {
    let method = bytes.iter().take(limit).take_while(|&&byte| super::body::is_tchar(byte)).count();
    if method >= limit && limit > LONGEST_METHOD {
        #[cfg(test)]
        LONG_METHODS.set(LONG_METHODS.get() + 1);
        Refusal::NotImplemented
    } else {
        why
    }
}

/// How a request's body is framed, as its head says (the module's comment).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Framing {
    /// No body: the message ends where its head does.
    None,
    /// This many bytes, and more than none.
    Length(u64),
    Chunked,
}

/// The largest `Content-Length` hyper takes (`DecodedLength::MAX_LEN`): the two numbers above it
/// stand for a chunked body and for one that ends with its connection there.
const MAX_LENGTH: u64 = u64::MAX - 2;

/// A request's head, of a request this connection answers. What it says of a body is not here
/// ([`Said`]): a head is what every request has, and is moved as it was before bodies were read.
pub(crate) struct Head {
    pub parts: http::request::Parts,
    /// The connection may go on to another request after this one.
    pub keep_alive: bool,
    /// A possible protocol switch, and whether the client still expects 100 Continue.
    offer: Option<bool>,
    /// What a planned read makes of the field names, as `build` classed them while it read them
    /// (`PlannedRead::names`, with `PlannedRead::READ` set, and `PlannedRead::CODED` and
    /// `PlannedRead::SITED` for an offered coding and a line the same-origin check reads): the
    /// connection notes it for its service's call with the request (`super::Forget::note`), and
    /// only there.
    pub(crate) names: u8,
    /// Its field lines are not in its map but in the `Fields` [`build`] was given, until something
    /// reads them.
    pub(crate) held: bool,
}

impl Head {
    #[inline]
    pub(crate) fn offer(&mut self, switch: &mut Option<super::SwitchRequest>, tunnels: bool) {
        if let Some(expects) = self.offer {
            switch_request(switch, &mut self.parts, expects, tunnels);
        }
    }
}

/// What a head says of its request's body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Said {
    pub framing: Framing,
    /// The last `Expect` line says `100-continue`. Only an HTTP/1.1 client is told to send.
    pub expects: bool,
    /// A `CONNECT` or a request with an `Upgrade` line stays on the normal body reader.
    pub switches: bool,
}

/// Where a header's name and value are in the head's bytes.
pub(crate) type Indices = (usize, usize, usize, usize);

/// What `httparse` found in a head.
pub(crate) struct Scanned {
    /// How long the head is.
    pub len: usize,
    pub method: Method,
    /// Where the target is in the head's bytes.
    pub target: (usize, usize),
    pub http11: bool,
}

/// A fast look for the end of a head in bytes that did not hold one when only `had` of them had
/// arrived, so a head sent a few bytes at a time is not parsed again for each piece (hyper's
/// `is_complete_fast`).
pub(crate) fn may_be_whole(bytes: &[u8], had: usize) -> bool {
    let bytes = &bytes[had.saturating_sub(3)..];
    // Select at compile time: neither the SSE2 search nor the portable word search needs a shared dispatch pointer.
    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    let lf = memchr::arch::x86_64::sse2::memchr::One::new(b'\n').expect("SSE2 is enabled for this target");
    #[cfg(not(all(target_arch = "x86_64", target_feature = "sse2")))]
    let lf = memchr::arch::all::memchr::One::new(b'\n');
    lf.iter(bytes).any(|at| {
        let rest = &bytes[at + 1..];
        rest.starts_with(b"\n") || rest.starts_with(b"\r\n")
    })
}

/// Whether hyper, looking again for the end of a head that was unfinished when it held `had`
/// bytes (`is_complete_fast`, from three bytes before them), finds one among the empty lines
/// before the request line: an LF followed by an LF or a CRLF, which is any LF but the last of
/// them. The lines are the last three bytes of the `before` dropped earlier (`tail`), then
/// `new`. What follows them begins with no empty line, so no end found there begins among them.
#[cold]
pub(crate) fn lines_end(tail: [u8; 3], before: usize, new: &[u8], had: usize) -> bool {
    let end = before + new.len();
    let byte = |at: usize| if at < before { tail[at + 3 - before] } else { new[at - before] };
    (had.saturating_sub(3).max(before.saturating_sub(3))..end.saturating_sub(1)).any(|at| byte(at) == b'\n')
}

/// What `httparse` found in `bytes`, with each header's place in `indices`. `None` when the head
/// has not all arrived. In hyper's order: the head's length against `limit`, the target's against
/// what a `Uri` holds, then the method.
pub(crate) fn scan(bytes: &[u8], limit: usize, indices: &mut Vec<Indices>) -> Result<Option<Scanned>, Refusal> {
    // A body read may have brought the next head with it. Bytes outside its budget cannot
    // establish a syntax error, even if they arrived in the same read.
    let bytes = &bytes[..bytes.len().min(limit)];
    // Not written before `httparse` fills them, as hyper's are not: clearing 100 headers for each
    // head costs more than reading a short one.
    let mut headers = [MaybeUninit::<httparse::Header<'_>>::uninit(); MAX_HEADERS];
    let mut req = httparse::Request::new(&mut []);
    let len = match httparse::ParserConfig::default().parse_request_with_uninit_headers(&mut req, bytes, &mut headers) {
        Ok(httparse::Status::Complete(len)) => len,
        Ok(httparse::Status::Partial) => return Ok(None),
        Err(httparse::Error::TooManyHeaders) => return Err(Refusal::TooLarge),
        Err(_) => return Err(Refusal::Bad),
    };
    let (Some(method), Some(target), Some(version)) = (req.method, req.path, req.version) else {
        return Err(Refusal::Bad);
    };
    if target.len() > MAX_URI {
        return Err(Refusal::UriTooLong);
    }
    let method = match method {
        "GET" => Method::GET,
        "POST" => Method::POST,
        other => Method::from_bytes(other.as_bytes()).map_err(|_| Refusal::Bad)?,
    };
    // Where `part`, a piece of `bytes` that `httparse` handed back, is in it.
    let base = bytes.as_ptr() as usize;
    let place = |part: &[u8]| {
        let start = (part.as_ptr() as usize).checked_sub(base).filter(|start| start + part.len() <= len);
        start.map(|start| (start, start + part.len())).ok_or(Refusal::Bad)
    };
    let target = place(target.as_bytes())?;
    let http11 = version == 1;
    indices.clear();
    // A connection's list with no room yet is the thread's spare one, where one is kept, before
    // its first line is pushed (`super::LinePlaces`). Here, not when the connection is made or
    // its head first looked through: a head refused before its lines are noted would take the
    // spare and give it back for nothing, about 45 instructions under the counted kit.
    if indices.capacity() == 0 && !req.headers.is_empty() {
        super::borrow_lines(indices);
    }
    for header in req.headers.iter() {
        // As hyper, where it notes each line's place (`record_header_indices`): a name `http`
        // has no `HeaderName` for is a head too long, whatever the app's limit.
        if header.name.len() > MAX_NAME {
            return Err(Refusal::TooLarge);
        }
        let (name, value) = (place(header.name.as_bytes())?, place(header.value)?);
        indices.push((name.0, name.1, value.0, value.1));
    }
    Ok(Some(Scanned { len, method, target, http11 }))
}

/// The same `HeaderName` as `HeaderName::from_bytes`, matching common browser names in lower
/// case and with their usual capitals. That spares `http` lowering each byte and allocating
/// for names it has no constant for. The [archived header-name observations] cover ordinary
/// reads, not the extra names below.
///
/// Every read plan declines `Expect` and the six names on writes, ranges and switches for which
/// Request Cost shows a conversion cost: `Origin`, `Range`, `If-Match`, `Upgrade`,
/// `Sec-WebSocket-Key` and `Sec-WebSocket-Version`, and the write plan all of them but `Origin`.
/// The same byte match gives the name and its class, and marks an `Origin` or `Sec-Fetch-Site`
/// line (`PlannedRead::SITED`) in any spelling, as the same-origin check reads either. All other
/// names and spellings are `http`'s to read or refuse. A Go front end's `Sec-Websocket-Key`,
/// for example, goes through `http` and gets the same name and class.
///
/// [archived header-name observations]: https://github.com/corten-run/corten/blob/fc9f13cc68ddea133dfc9326a7320fb76a487f0b/docs/design.md#L14491-L14526
#[inline(always)]
fn field_name(name: &[u8], names: &mut u8) -> Result<HeaderName, Refusal> {
    // A name a planned read declines (`PlannedRead::names`) is noted in `names` here, known from
    // the bytes already matched; a name `http` reads is classed by that list itself, and `build`
    // notes the names whose values the plan reads.
    const OUT: u8 = PlannedRead::DECLINES;
    // One the write plan declines as well: all but a write's type, framing and `Origin`.
    const WRITE_OUT: u8 = PlannedRead::WRITE_DECLINES;
    let taken = match name {
        b"host" | b"Host" => header::HOST,
        b"user-agent" | b"User-Agent" => header::USER_AGENT,
        b"accept" | b"Accept" => header::ACCEPT,
        b"accept-language" | b"Accept-Language" => header::ACCEPT_LANGUAGE,
        b"accept-encoding" | b"Accept-Encoding" => header::ACCEPT_ENCODING,
        b"connection" | b"Connection" => header::CONNECTION,
        b"content-length" | b"Content-Length" => {
            *names |= OUT;
            header::CONTENT_LENGTH
        }
        b"content-type" | b"Content-Type" => {
            *names |= OUT;
            header::CONTENT_TYPE
        }
        b"transfer-encoding" | b"Transfer-Encoding" => {
            *names |= OUT;
            header::TRANSFER_ENCODING
        }
        b"cookie" | b"Cookie" => header::COOKIE,
        b"referer" | b"Referer" => header::REFERER,
        b"origin" | b"Origin" => {
            *names |= OUT | PlannedRead::SITED;
            header::ORIGIN
        }
        b"range" | b"Range" => {
            *names |= OUT | WRITE_OUT;
            header::RANGE
        }
        b"if-match" | b"If-Match" => {
            *names |= OUT | WRITE_OUT;
            header::IF_MATCH
        }
        b"upgrade" | b"Upgrade" => {
            *names |= OUT | WRITE_OUT;
            header::UPGRADE
        }
        b"sec-websocket-key" | b"Sec-WebSocket-Key" => {
            *names |= OUT | WRITE_OUT;
            header::SEC_WEBSOCKET_KEY
        }
        b"sec-websocket-version" | b"Sec-WebSocket-Version" => {
            *names |= OUT | WRITE_OUT;
            header::SEC_WEBSOCKET_VERSION
        }
        b"upgrade-insecure-requests" | b"Upgrade-Insecure-Requests" => {
            *names |= OUT | WRITE_OUT;
            header::UPGRADE_INSECURE_REQUESTS
        }
        b"if-none-match" | b"If-None-Match" => {
            *names |= OUT | WRITE_OUT;
            header::IF_NONE_MATCH
        }
        b"sec-fetch-site" | b"Sec-Fetch-Site" => {
            *names |= PlannedRead::SITED;
            const { HeaderName::from_static("sec-fetch-site") }
        }
        b"sec-fetch-mode" | b"Sec-Fetch-Mode" => const { HeaderName::from_static("sec-fetch-mode") },
        b"sec-fetch-dest" | b"Sec-Fetch-Dest" => const { HeaderName::from_static("sec-fetch-dest") },
        b"sec-fetch-user" | b"Sec-Fetch-User" => const { HeaderName::from_static("sec-fetch-user") },
        b"sec-ch-ua" | b"Sec-Ch-Ua" => const { HeaderName::from_static("sec-ch-ua") },
        b"sec-ch-ua-mobile" | b"Sec-Ch-Ua-Mobile" => const { HeaderName::from_static("sec-ch-ua-mobile") },
        b"sec-ch-ua-platform" | b"Sec-Ch-Ua-Platform" => const { HeaderName::from_static("sec-ch-ua-platform") },
        b"priority" | b"Priority" => const { HeaderName::from_static("priority") },
        b"purpose" | b"Purpose" => {
            *names |= OUT | WRITE_OUT;
            const { HeaderName::from_static("purpose") }
        }
        b"corten" | b"Corten" => {
            *names |= OUT | WRITE_OUT;
            const { HeaderName::from_static("corten") }
        }
        b"expect" | b"Expect" => {
            *names |= OUT | WRITE_OUT;
            header::EXPECT
        }
        _ => {
            let taken = HeaderName::from_bytes(name).map_err(|_| Refusal::Bad)?;
            let class = PlannedRead::names(&taken);
            *names |= class & (OUT | WRITE_OUT);
            // Both lines the same-origin check reads are ones the write admits, so a name the
            // write declines is neither and skips the comparisons.
            if class & WRITE_OUT == 0 && (taken == header::ORIGIN || taken == "sec-fetch-site") {
                *names |= PlannedRead::SITED;
            }
            return Ok(taken);
        }
    };
    // Every arm is the name `http` makes of the same bytes, declined where the plan's list
    // declines it, which each debug test holds.
    debug_assert_eq!(HeaderName::from_bytes(name).ok().as_ref(), Some(&taken), "{name:?}");
    debug_assert_eq!(PlannedRead::names(&taken) & (OUT | WRITE_OUT) & !*names, 0, "{name:?}");
    Ok(taken)
}

/// The field lines of a head a plan may answer, not yet in its request's header map: the head's
/// bytes and where each value is in them, with the name `build` made of each line. Held by the
/// thread while its connection calls its service with the request (`crate::h1::fields`), and
/// put in the map, in the head's order and with the room `build` gives it, by whatever reads
/// the map first ([`Fields::fill`]): the router, before the stages, a layer or a handler that is
/// not a plan's sees the request. A planned answer that reads no field never makes the map. The
/// plans' own checks read the lines here ([`Fields::host`], [`Fields::values`]).
///
/// Each value is the bytes `httparse` let through, which are the bytes `HeaderValue` admits
/// (`a_field_value_is_admitted_by_the_parser_as_by_the_header_value`), so the value made of them
/// when the map is filled is the one `build` would have made, and a head is refused for the same
/// bytes either way.
#[derive(Default)]
pub(crate) struct Fields {
    /// The head's own handle, the values' bytes.
    head: Bytes,
    /// Each line's name, and where its value is in `head`, in the head's order. Kept by the
    /// thread from one request to the next, emptied.
    lines: Vec<(HeaderName, usize, usize)>,
    /// The room `build` gives a map for these lines: one for each line of the head.
    room: usize,
    /// Where the first `Host` line's value is, and whether another follows it.
    host: Option<(usize, usize)>,
    hosts: bool,
    /// It has a `Content-Type` line, which a planned write's reader reads ([`Fields::fill_type`]).
    typed: bool,
}

/// A service plans some `GET` or `HEAD` ([`declines`]).
pub(crate) const READS_PLANNED: u8 = 1;
/// A service plans some `POST` ([`declines`]).
pub(crate) const WRITES_PLANNED: u8 = 2;

/// The names on which a plan declines a head (`PlannedRead::names`), by its method, where its
/// service plans that method (`plans`, of [`READS_PLANNED`] and [`WRITES_PLANNED`]); 0 where no
/// plan may answer it, so [`build`] puts its `lines` lines in its map as it reads them.
#[inline]
pub(crate) fn declines(scanned: &Scanned, lines: usize, plans: u8) -> u8 {
    match scanned.method {
        _ if plans == 0 || !scanned.http11 || lines == 0 => 0,
        Method::GET | Method::HEAD if plans & READS_PLANNED != 0 => PlannedRead::DECLINES,
        Method::POST if plans & WRITES_PLANNED != 0 => PlannedRead::WRITE_DECLINES,
        _ => 0,
    }
}

impl Fields {
    /// No lines, for a thread's first request.
    pub(crate) const fn new() -> Fields {
        Fields { head: Bytes::new(), lines: Vec::new(), room: 0, host: None, hosts: false, typed: false }
    }

    /// No lines yet, for a head `build` begins to read: the lines a refused head left go.
    #[inline]
    fn begin(&mut self) {
        self.lines.clear();
        self.host = None;
        self.hosts = false;
        self.typed = false;
    }

    /// Lets the lines go, with the head's bytes, and keeps their room for the next head.
    #[inline]
    pub(crate) fn clear(&mut self) {
        self.begin();
        self.head = Bytes::new();
    }

    /// The first `Host` line's value, and whether another follows it: what the host check reads
    /// of the head (`crate::security::HostCheck::here_with_line`).
    #[inline]
    pub(crate) fn host(&self) -> (Option<&[u8]>, bool) {
        (self.host.map(|(start, end)| &self.head[start..end]), self.hosts)
    }

    /// The value of each line named `name`, in the head's order.
    #[inline]
    pub(crate) fn values<'a>(&'a self, name: &'a HeaderName) -> impl Iterator<Item = &'a [u8]> + Clone {
        self.lines.iter().filter(move |(each, ..)| each == name).map(|&(_, start, end)| &self.head[start..end])
    }

    /// How many lines there are, as `HeaderMap::len` counts them once they are in the map.
    #[inline]
    #[cfg(any(test, feature = "compress-rust"))]
    pub(crate) fn len(&self) -> usize {
        self.lines.len()
    }

    /// Each line's name, in the head's order.
    pub(crate) fn names(&self) -> impl Iterator<Item = &HeaderName> {
        self.lines.iter().map(|(name, ..)| name)
    }

    /// Puts the lines in `headers`, as [`build`] puts a head's lines in its request's map, and
    /// lets the head's bytes go. Out of line: the router's and `build`'s for a head a plan
    /// declines.
    ///
    /// The lines were not checked as `HeaderValue`s as they were read: `httparse` admits a value
    /// exactly where `HeaderValue` does, byte for byte, which
    /// `a_field_value_is_admitted_by_the_parser_as_by_the_header_value` checks for every byte. A
    /// value `HeaderValue` refused all the same is `Refusal::Bad`, the answer [`build`] gives it
    /// in the map, and the lines after it are not put in; [`Fields::filled`] is the router's, which
    /// can no longer refuse.
    #[inline(never)]
    pub(crate) fn fill(&mut self, headers: &mut HeaderMap) -> Result<(), Refusal> {
        let last = self.lines.last().map_or(0, |&(_, _, end)| end);
        let filled = fill(headers, &mut self.head, self.room, last, self.lines.drain(..));
        self.clear();
        filled
    }

    /// [`Fields::fill`] where the request is past refusing: a value `HeaderValue` refuses there
    /// is a parser that let through what it did not before, and the request goes no further
    /// rather than on without the line, as a host check or a same-origin check would read it.
    #[inline(never)]
    pub(crate) fn filled(&mut self, headers: &mut HeaderMap) {
        if self.fill(headers).is_err() {
            unadmitted();
        }
    }

    /// The first line named `name`'s value, as the map would give it (`HeaderMap::get`): what the
    /// write plan's same-origin check reads of the head (`crate::security::write_allowed_lines`).
    /// A value `HeaderValue` refuses goes no further, as in [`Fields::filled`].
    pub(crate) fn first(&self, name: &HeaderName) -> Option<HeaderValue> {
        let &(_, start, end) = self.lines.iter().find(|(each, ..)| each == name)?;
        match HeaderValue::from_maybe_shared(self.head.slice(start..end)) {
            Ok(value) => Some(value),
            Err(_) => unadmitted(),
        }
    }

    /// Puts the `Content-Type` lines alone in `headers`, the one field a planned write's reader
    /// reads (`Json<T>`), and nothing else. A value `HeaderValue` refuses goes no further, as in
    /// [`Fields::filled`].
    pub(crate) fn fill_type(&self, headers: &mut HeaderMap) {
        if !self.typed {
            return;
        }
        for &(ref name, start, end) in &self.lines {
            if name == header::CONTENT_TYPE {
                match HeaderValue::from_maybe_shared(self.head.slice(start..end)) {
                    Ok(value) => {
                        headers.append(header::CONTENT_TYPE, value);
                    }
                    Err(_) => unadmitted(),
                }
            }
        }
    }
}

/// A held line's value that `HeaderValue` refuses, where the request can no longer be refused
/// ([`Fields::filled`]): the parser and `HeaderValue` admit the same bytes, so this is a change
/// in one of them, which ends the request loudly rather than giving it on without the line.
#[cold]
#[inline(never)]
fn unadmitted() -> ! {
    panic!("httparse admitted a field value HeaderValue refuses; the two must admit the same bytes")
}

/// Puts `lines`, a head's lines whose values are in `head`, in `headers` in their order, after
/// giving the map `room` for a head's lines when it has less. The value that ends at `last`, the
/// head's last, is given `head`'s own handle ([`cut`]), as [`build`] gives it.
#[inline]
fn fill(
    headers: &mut HeaderMap,
    head: &mut Bytes,
    room: usize,
    last: usize,
    lines: impl Iterator<Item = (HeaderName, usize, usize)>,
) -> Result<(), Refusal> {
    if headers.capacity() < room {
        headers.reserve(room);
    }
    for (name, start, end) in lines {
        let value = if end == last { cut(head, start, end) } else { head.slice(start..end) };
        headers.append(name, HeaderValue::from_maybe_shared(value).map_err(|_| Refusal::Bad)?);
    }
    Ok(())
}

/// What [`build`] reads of a head's lines as it goes: what they say of the body and the
/// connection, and what a planned read makes of their names.
struct Reading {
    http11: bool,
    keep_alive: bool,
    closes: bool,
    may_switch: bool,
    length: Option<u64>,
    is_te: bool,
    expects: bool,
    /// What a planned read makes of the names, as each is read, so the plan need not read them
    /// again (`Head::names`, `super::names`).
    names: u8,
}

impl Reading {
    /// Reads the line `name` with `value`: `false` for a `Content-Length` that says the length
    /// again, which the app is not given, and a refusal for a line that frames the body wrongly.
    #[inline(always)]
    fn line(&mut self, name: &HeaderName, value: &[u8]) -> Result<bool, Refusal> {
        match *name {
            header::TRANSFER_ENCODING => {
                if !self.http11 {
                    return Err(Refusal::Bad);
                }
                // Behind a `Content-Length` (every one that was read is a number): refused, where
                // hyper reads the chunks (the module's comment, item 1).
                if self.length.is_some() {
                    return Err(both());
                }
                // A later length still conflicts. Read the coding once, after all lines.
                self.is_te = true;
            }
            header::CONTENT_LENGTH => {
                // Behind a `Transfer-Encoding`, whatever it says.
                if self.is_te {
                    return Err(both());
                }
                let said = digits(value).ok_or(Refusal::Bad)?;
                if let Some(first) = self.length {
                    if first != said {
                        return Err(Refusal::Bad);
                    }
                    // The same length again: the app is given the first line alone.
                    return Ok(false);
                }
                if said > MAX_LENGTH {
                    return Err(Refusal::TooLarge);
                }
                self.length = Some(said);
            }
            // The names whose values a planned read reads, as its list says.
            header::ACCEPT => self.names |= PlannedRead::names(&header::ACCEPT),
            // Any offer is in a planned read's list (`PlannedRead::names`).
            header::ACCEPT_ENCODING => {
                // An offer of a coding, which the stages negotiate before either plan (`PlannedRead::CODED`).
                // The exact bytes first: a case-blind match alone costs a read that sends them more.
                if value != b"identity" && !value.eq_ignore_ascii_case(b"identity") {
                    self.names |= PlannedRead::CODED;
                }
            }
            header::CONNECTION => {
                self.names |= PlannedRead::names(&header::CONNECTION);
                // Once any `Connection` line asks to close, a later `keep-alive` does not undo it.
                if value == b"keep-alive" {
                    self.keep_alive = !self.closes;
                } else if self.closes || has_token_in(value, "close") {
                    self.closes = true;
                    self.keep_alive = false;
                } else if !self.keep_alive {
                    self.keep_alive = has_token_in(value, "keep-alive");
                }
            }
            header::UPGRADE => self.may_switch = true,
            header::EXPECT => self.expects = value.eq_ignore_ascii_case(b"100-continue"),
            _ => {}
        }
        Ok(true)
    }
}

/// [`build`] of a head no plan may answer, which goes in its map as it is read.
pub(crate) fn build_mapped(
    bytes: Bytes,
    scanned: Scanned,
    indices: &[Indices],
    cached: &mut Option<HeaderMap>,
    body: &mut Option<Said>,
) -> Result<Head, Refusal> {
    build::<false>(bytes, scanned, indices, cached, body, None, 0)
}

/// [`build`] with `fields`, for a head a plan may answer. This and [`build_mapped`] are this
/// crate's own functions, compiled with it rather than with each connection that calls them,
/// as `build` was before it took `DEFER`.
pub(crate) fn build_held(
    bytes: Bytes,
    scanned: Scanned,
    indices: &[Indices],
    cached: &mut Option<HeaderMap>,
    body: &mut Option<Said>,
    fields: &mut Fields,
    declines: u8,
) -> Result<Head, Refusal> {
    build::<true>(bytes, scanned, indices, cached, body, Some(fields), declines)
}

/// The request whose head is `bytes` (all of it, and no more), scanned by [`scan`]. `cached`
/// is a header map to fill, emptied by the answer before.
/// `body` receives the framing only when the head declares a nonempty body.
///
/// The target and each field's value share the head's bytes. The last of them (the last field's
/// value, or the target of a head with none) is given the head's own handle, cut to its bytes,
/// rather than another: one count on the shared bytes fewer to take, and one fewer to give back
/// when the head is dropped. An empty last value is the static empty value instead, as
/// [`Bytes::slice`] makes it, so a value the app keeps does not keep the head's bytes.
///
/// With `DEFER`, `fields` and the names a plan declines on ([`declines`]), a head a plan may
/// answer leaves its lines there ([`Fields`], `Head::held`) and its request's map empty: an
/// HTTP/1.1 `GET`, `HEAD` or `POST` of a method its service plans, with a `Host` line and no name
/// in `declines` (`PlannedRead::names`): none a plan declines; the write plan reads a coding offer
/// and the line the same-origin check reads where it is (`Fields::first`). Every
/// line is read into `fields` first, and those of a head that turns out not to be one then go in
/// the map, in order, as without `fields`. Every check of the lines is made as they are read either
/// way, so a head is refused for the same line with the same answer. Without `DEFER`, the
/// connection's path for every other head, none of that is compiled in.
#[inline(always)]
fn build<const DEFER: bool>(
    mut bytes: Bytes,
    scanned: Scanned,
    indices: &[Indices],
    cached: &mut Option<HeaderMap>,
    body: &mut Option<Said>,
    mut fields: Option<&mut Fields>,
    declines: u8,
) -> Result<Head, Refusal> {
    let Scanned { method, target, http11, .. } = scanned;
    let target = if indices.is_empty() { cut(&mut bytes, target.0, target.1) } else { bytes.slice(target.0..target.1) };
    // The length is already checked. For origin-form, use the same parser as Uri without
    // moving a whole Uri through its general constructor. Leave its one-byte cases to it.
    let uri = if target.len() > 1 && target[0] == b'/' {
        http::uri::PathAndQuery::from_maybe_shared(target).map(http::Uri::from)
    } else {
        http::Uri::from_maybe_shared(target)
    }
    .map_err(|_| Refusal::Bad)?;
    let mut headers = cached.take().unwrap_or_default();
    let mut reading = Reading {
        http11,
        keep_alive: http11,
        closes: false,
        may_switch: method == Method::CONNECT,
        length: None,
        is_te: false,
        expects: false,
        names: PlannedRead::READ,
    };
    // The lines stay in `fields` until one of them is read: those of a head a plan may answer.
    let deferring = match fields.as_deref_mut() {
        Some(fields) if DEFER && declines != 0 => {
            fields.begin();
            for &(name, name_end, value_start, value_end) in indices {
                let name = field_name(&bytes[name..name_end], &mut reading.names)?;
                if reading.line(&name, &bytes[value_start..value_end])? {
                    match name {
                        header::HOST if fields.host.is_none() => fields.host = Some((value_start, value_end)),
                        header::HOST => fields.hosts = true,
                        header::CONTENT_TYPE => fields.typed = true,
                        _ => {}
                    }
                    fields.lines.push((name, value_start, value_end));
                }
            }
            // A head a plan declines, or one without a `Host` line, which no plan admits, goes in
            // the map as it would have gone without `fields`.
            let deferring = reading.names & declines == 0 && fields.host.is_some();
            if !deferring {
                fields.head = std::mem::take(&mut bytes);
                fields.room = indices.len();
                fields.fill(&mut headers)?;
            }
            deferring
        }
        _ => {
            if headers.capacity() < indices.len() {
                headers.reserve(indices.len());
            }
            // Where the last field's value ends: no other field's does, so the loop knows the
            // last by it.
            debug_assert!(indices.windows(2).all(|pair| pair[0].3 < pair[1].3));
            let last = indices.last().map_or(0, |&(.., end)| end);
            for &(name, name_end, value_start, value_end) in indices {
                let name = field_name(&bytes[name..name_end], &mut reading.names)?;
                let value =
                    if value_end == last { cut(&mut bytes, value_start, value_end) } else { bytes.slice(value_start..value_end) };
                // `httparse` let the same bytes through as `HeaderValue` does, which checks them
                // again: skipping that needs `unsafe` (hyper's `from_maybe_shared_unchecked`).
                let value = HeaderValue::from_maybe_shared(value).map_err(|_| Refusal::Bad)?;
                if reading.line(&name, value.as_bytes())? {
                    headers.append(name, value);
                }
            }
            false
        }
    };
    let Reading { keep_alive, may_switch, length, is_te, expects, names, .. } = reading;
    let framing = match length {
        _ if is_te && deferring => {
            let fields = fields.as_deref().expect("a head is kept in fields only where it has them");
            transfer_framing(
                fields
                    .lines
                    .iter()
                    .filter(|(name, ..)| name == header::TRANSFER_ENCODING)
                    .map(|&(_, start, end)| &bytes[start..end]),
            )?
        }
        _ if is_te => transfer_framing(headers.get_all(header::TRANSFER_ENCODING).iter().map(HeaderValue::as_bytes))?,
        Some(length) if length > 0 => Framing::Length(length),
        _ => Framing::None,
    };
    if deferring {
        let fields = fields.expect("a head is kept in fields only where it has them");
        fields.head = bytes;
        fields.room = indices.len();
    }
    // A client that expects to be told, with no body to send, is told nothing.
    if framing != Framing::None {
        *body = Some(Said { framing, expects, switches: may_switch });
    }
    let (mut parts, ()) = http::Request::new(()).into_parts();
    parts.method = method;
    parts.uri = uri;
    parts.version = if http11 {
        Version::HTTP_11
    } else {
        parts.extensions.insert(OwnHttp10);
        Version::HTTP_10
    };
    // The map `Request::new` made holds nothing and has no room: `HeaderMap::new` does not
    // allocate. It is let go rather than dropped, an out-of-line call that would free nothing.
    debug_assert_eq!(parts.headers.capacity(), 0);
    std::mem::forget(std::mem::replace(&mut parts.headers, headers));
    Ok(Head { parts, keep_alive, offer: may_switch.then_some(expects && framing != Framing::None), names, held: deferring })
}

/// `bytes[start..end]` in `bytes`'s own handle, which is left empty: the same view of the shared
/// bytes that [`Bytes::slice`] makes, without taking another count on them. An empty range is
/// the static empty value, as `Bytes::slice` gives, and `bytes` is left as it was.
#[inline(always)]
fn cut(bytes: &mut Bytes, start: usize, end: usize) -> Bytes {
    if start == end {
        return Bytes::new();
    }
    let mut own = std::mem::take(bytes);
    own.truncate(end);
    bytes::Buf::advance(&mut own, start);
    own
}

#[cold]
#[inline(never)]
fn switch_request(switch: &mut Option<super::SwitchRequest>, parts: &mut http::request::Parts, expects: bool, tunnels: bool) {
    *switch = if parts.method == Method::CONNECT {
        parts.extensions.insert(crate::access::WireConnect);
        if tunnels && parts.version == Version::HTTP_11 && parts.uri.authority().is_some() && parts.uri.scheme().is_none() {
            let refusal = crate::upgrade::tunnel_framing(&parts.headers);
            Some(super::SwitchRequest::Offered(crate::upgrade::Offered::for_tunnel(&mut parts.extensions, refusal)))
        } else {
            Some(super::SwitchRequest::Connect)
        }
    } else if parts.method == Method::GET && parts.version == Version::HTTP_11 {
        crate::upgrade::Offered::from_upgrade(&parts.headers, &mut parts.extensions, expects).map(super::SwitchRequest::Offered)
    } else {
        None
    };
}

std::thread_local! {
    /// An empty extension map whose table a request's extractors gave back, for the next request
    /// read on this thread: the router puts the route it matched in every staged request's map,
    /// and a map made for each request is two allocations and a table filled from nothing.
    /// `None` once a request has taken it, until one gives a map back.
    static SPARE_EXTENSIONS: std::cell::Cell<Option<http::Extensions>> = const { std::cell::Cell::new(None) };
}

/// The thread's spare extension map, or a new one, which allocates nothing until it is used.
/// Taken by the connection once [`build`] has made the head, not inside it: there, inlined or
/// not, it left values of the field loop on the stack, about two to three instructions a field.
#[inline]
pub(crate) fn spare_extensions() -> http::Extensions {
    SPARE_EXTENSIONS.try_with(std::cell::Cell::take).ok().flatten().unwrap_or_default()
}

/// The most entries a request's extension map may hold as it is given back and be kept: as many
/// as a table of eight buckets holds, which a map grows to at its fourth entry. A staged page's
/// map holds three (its signal, nonce slot and matched route), and the connection's information,
/// an extractor's value or a middleware's is a fourth or a fifth.
const KEPT_ENTRIES: usize = 7;

/// Gives back a request's extension map once nothing reads it, emptied, for the next request read
/// on this thread. A map that holds more than [`KEPT_ENTRIES`] entries as it is given back is
/// dropped: that bounds its entries then, not its table's room, so a map whose extractors put more
/// values in and took them out again keeps its larger table on the thread from one request to
/// the next. A map that holds one to [`KEPT_ENTRIES`] is emptied and becomes the thread's spare.
/// An empty one becomes the spare only where the thread keeps none: it may have no table, and it
/// would take the place of a spare that has one. Where the thread keeps none it is most often
/// the spare this request took, given back as it was by a planned answer, whose route the
/// router does not put in the map ([`crate::router::ReadWriter`]).
#[inline]
pub(crate) fn give_back_extensions(mut extensions: http::Extensions) {
    if extensions.len() > KEPT_ENTRIES {
        return;
    }
    if extensions.is_empty() {
        let _ = SPARE_EXTENSIONS.try_with(|spare| {
            let kept = spare.take();
            #[cfg(test)]
            if kept.is_none() {
                KEPT_EXTENSIONS.with(|kept| kept.set(kept.get() + 1));
            }
            spare.set(Some(kept.unwrap_or(extensions)));
        });
        return;
    }
    extensions.clear();
    let _ = SPARE_EXTENSIONS.try_with(|spare| spare.set(Some(extensions)));
    #[cfg(test)]
    KEPT_EXTENSIONS.with(|kept| kept.set(kept.get() + 1));
}

std::thread_local! {
    /// An empty header map with an answer's room ([`crate::response::APP_HEADERS`]) that a
    /// request's extractors gave back, for the next answer made on this thread: a staged route's
    /// request map was freed as its answer's was allocated, while the connection decodes the next
    /// request in the answer's. A map with no room when none is kept.
    static SPARE_HEADERS: std::cell::RefCell<HeaderMap> = std::cell::RefCell::new(HeaderMap::new());
    /// An empty header map with a compact answer's room ([`crate::response::COMPACT_HEADERS`])
    /// that a request's URL-only handler gave back, for the next compact answer made on this
    /// thread. The connection builds each request's headers in the map of the answer before it,
    /// so behind a compact answer the request's map has that room, and was freed as the next
    /// compact answer's was allocated. A map with no room when none is kept.
    static SPARE_COMPACT: std::cell::RefCell<HeaderMap> = std::cell::RefCell::new(HeaderMap::new());
}

/// Gives back what a request's extractors have read once nothing reads it again: its extension
/// map ([`give_back_extensions`]) and, emptied, a header map with exactly an answer's room, the
/// thread's next [`answer_headers`]. A map with other room is freed, as it was before.
#[inline]
pub(crate) fn give_back(parts: http::request::Parts) {
    let http::request::Parts { headers, extensions, .. } = parts;
    give_back_extensions(extensions);
    give_back_headers(headers);
}

/// Keeps a request's header map, emptied, as the thread's next [`answer_headers`] when it has
/// exactly an answer's room, or as its next [`compact_headers`] when it has exactly a compact
/// answer's, and the thread keeps none of that room yet. A map that is not kept is freed, as it
/// was before, without being emptied first: an answer that takes none (a redirect, a page) leaves
/// the thread's map for a later one.
#[inline]
pub(crate) fn give_back_headers(headers: HeaderMap) {
    match headers.capacity() {
        crate::response::APP_HEADERS => keep_headers(&SPARE_HEADERS, headers),
        crate::response::COMPACT_HEADERS => keep_headers(&SPARE_COMPACT, headers),
        _ => {}
    }
}

#[inline]
fn keep_headers(slot: &'static std::thread::LocalKey<std::cell::RefCell<HeaderMap>>, mut headers: HeaderMap) {
    let _ = slot.try_with(|spare| {
        let mut spare = spare.borrow_mut();
        if spare.capacity() == 0 {
            headers.clear();
            // The map in its place has no room: no table to free.
            std::mem::forget(std::mem::replace(&mut *spare, headers));
            #[cfg(test)]
            KEPT_HEADERS.with(|kept| kept.set(kept.get() + 1));
        }
    });
}

/// An empty header map for a compact answer: the one a request on this thread gave back with a
/// compact answer's room ([`give_back_headers`]), or one with no room, which a compact answer's
/// first header gives that room. Either ends with the same room, so an answer is made the same
/// from either.
#[inline]
pub(crate) fn compact_headers() -> HeaderMap {
    let spare = SPARE_COMPACT.try_with(|spare| std::mem::take(&mut *spare.borrow_mut())).unwrap_or_default();
    #[cfg(test)]
    if spare.capacity() == crate::response::COMPACT_HEADERS {
        TAKEN_HEADERS.with(|taken| taken.set(taken.get() + 1));
    }
    spare
}

/// An empty header map with room for the headers `App` adds to an answer
/// ([`crate::response::APP_HEADERS`]): the one a request on this thread gave back ([`give_back`]),
/// or a new one. Either has the same room, so an answer is made the same from either.
#[inline]
pub(crate) fn answer_headers() -> HeaderMap {
    let spare = SPARE_HEADERS.try_with(|spare| std::mem::take(&mut *spare.borrow_mut())).unwrap_or_default();
    if spare.capacity() == crate::response::APP_HEADERS {
        #[cfg(test)]
        TAKEN_HEADERS.with(|taken| taken.set(taken.get() + 1));
        spare
    } else {
        // None was given back: the cell's empty map has no room, so no table to free.
        debug_assert_eq!(spare.capacity(), 0);
        std::mem::forget(spare);
        HeaderMap::with_capacity(crate::response::APP_HEADERS)
    }
}

#[cfg(test)]
std::thread_local! {
    /// How many extension maps this thread has kept for its next request.
    pub(crate) static KEPT_EXTENSIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many header maps this thread has kept for its next answer.
    pub(crate) static KEPT_HEADERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many answers made on this thread took a kept header map.
    pub(crate) static TAKEN_HEADERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
std::thread_local! {
    /// How many heads of this thread's connections were refused for a `Content-Length` and a
    /// `Transfer-Encoding` together, which hyper takes: the gate lists a stream that has one.
    pub(crate) static BOTH_FRAMINGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Heads refused for another transfer coding before the final chunked.
    pub(crate) static UNSUPPORTED_CODINGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many heads of this thread's connections were refused with a 501 for a method that
    /// reached the limit, which hyper refuses with a 431: the gate lists a stream that has one.
    pub(crate) static LONG_METHODS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The refusal of a head that has both a `Content-Length` and a `Transfer-Encoding`.
#[cold]
fn both() -> Refusal {
    #[cfg(test)]
    BOTH_FRAMINGS.set(BOTH_FRAMINGS.get() + 1);
    Refusal::Bad
}

/// Keep the coding list out of the loop over every request's headers. Only its last
/// item decides the framing error; only a single bare chunked can be decoded. `lines` is the
/// value of each `Transfer-Encoding` line, in the head's order.
#[inline(never)]
fn transfer_framing<'v>(mut lines: impl DoubleEndedIterator<Item = &'v [u8]>) -> Result<Framing, Refusal> {
    let last = lines.next_back().ok_or(Refusal::Bad)?;
    // httparse already stripped the surrounding spaces and tabs.
    if last.eq_ignore_ascii_case(b"chunked") && lines.next().is_none() {
        return Ok(Framing::Chunked);
    }
    // As `HeaderValue::to_str` reads it ([`has_token_in`]).
    if !text(last)
        || !last.rsplit(|&byte| byte == b',').next().is_some_and(|item| item.trim_ascii().eq_ignore_ascii_case(b"chunked"))
    {
        return Err(Refusal::Bad);
    }
    #[cfg(test)]
    UNSUPPORTED_CODINGS.set(UNSUPPORTED_CODINGS.get() + 1);
    Err(Refusal::NotImplemented)
}

/// Whether `value`, a comma-separated list, has `token` (in any case).
pub(crate) fn has_token(value: &HeaderValue, token: &str) -> bool {
    value.to_str().is_ok_and(|list| list.split(',').any(|each| each.trim().eq_ignore_ascii_case(token)))
}

/// [`has_token`] of a value's bytes: in a list of visible ASCII and tabs, whose only whitespace
/// a `str`'s `trim` takes is spaces and tabs, as `trim_ascii` takes them.
fn has_token_in(value: &[u8], token: &str) -> bool {
    text(value) && value.split(|&byte| byte == b',').any(|each| each.trim_ascii().eq_ignore_ascii_case(token.as_bytes()))
}

/// Whether `HeaderValue::to_str` gives a value with these bytes as text: each is visible ASCII or
/// a tab.
#[inline]
fn text(value: &[u8]) -> bool {
    value.iter().all(|&byte| (b' '..0x7f).contains(&byte) || byte == b'\t')
}

fn connection_tokens(value: &[u8]) -> impl Iterator<Item = &[u8]> + Clone {
    value.split(|byte| *byte == b',').map(<[u8]>::trim_ascii)
}

/// How long an answer's body says it is before it is read, as hyper's `BodyLength`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Known {
    /// The body is at its end already.
    Nothing,
    Exactly(u64),
    Unknown,
}

/// How an answer's body is written after its head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Coding {
    /// This many more bytes, and no more.
    Length(u64),
    Chunked,
    /// Until the connection closes (an HTTP/1.0 client, a body of unknown length).
    Close,
}

/// What the answer's head needs of its request.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Asked {
    pub head: bool,
    pub http11: bool,
    /// The connection goes on after this answer, unless the answer says otherwise.
    pub keep_alive: bool,
}

/// An HTTP/1.0 request whose answer Corten, not hyper, will encode. The access log needs this
/// distinction because hyper can send a `101` in HTTP/1.0 and this connection cannot.
#[derive(Clone)]
pub(crate) struct OwnHttp10;

/// The final status when an HTTP/1 encoder has to substitute an empty `500` for an interim answer.
///
/// `write` sends that `500` with none of the answer's headers and closes the connection after
/// it; on HTTP/1.1 it says so with `connection: close` (RFC 9112 9.6), which hyper's leaves
/// out, so a client that pipelined a request behind it knows that request was not taken.
pub(crate) fn final_status(status: StatusCode, sends_101: bool) -> StatusCode {
    if status.is_informational() && !(sends_101 && status == StatusCode::SWITCHING_PROTOCOLS) {
        return StatusCode::INTERNAL_SERVER_ERROR;
    }
    status
}

/// A head whose framing cannot be sent: nothing of it is written and the connection closes.
///
/// On either version: where content is sent, a `Content-Length` that is not the size of an
/// exactly sized body (hyper's release build writes it, and its debug build asserts).
///
/// On HTTP/1.1 it is decided as `write` meets the fields. hyper's encoder refuses two of these
/// too: a framing field of the other kind (`Content-Length` or `Transfer-Encoding`) after one
/// was written, and on a body of unknown length a `Content-Length` that is not a number or
/// disagrees with the first. The third hyper does not refuse: where a length is written and no
/// content follows (the answer to a `HEAD`, a `304`), one that is not a decimal number or that
/// disagrees with the first. hyper writes such a value as given, which a strict client rejects
/// with the connection, and on a `HEAD` refuses any second length, where equal ones are written
/// here once. A `204`'s lengths, and those of any other answer with an empty body that is not to
/// `HEAD` (a `304` with no body among them), are dropped, not checked.
///
/// On HTTP/1.0 it is decided before any of the head is written, whatever the order of the
/// fields: a `Content-Length` that is not a number, and, where a length is written (the answer
/// has content or is to `HEAD`), lengths that disagree or one beside a `Transfer-Encoding`.
///
/// An answer the encoder replaces with a `500` is not checked.
#[derive(Debug)]
pub(crate) struct Unsendable;

impl Unsendable {
    #[cold]
    fn warn(message: std::fmt::Arguments<'_>) -> Self {
        tracing::warn!(target: "corten::h1", message = message);
        Self
    }
}

// Assemble the fixed text at compile time, keeping one tracing callsite and a formatted
// message field so both Corten's logger and an app's subscriber see the same event.
macro_rules! unsendable {
    ($reason:literal) => {
        Unsendable::warn(format_args!(concat!("cannot send response head; closing connection: ", $reason)))
    };
}

/// Adjusts the headers of an HTTP/1.0 reply and returns whether they permit reuse.
#[cold]
fn http10_headers(
    headers: &mut HeaderMap,
    version: Version,
    status: StatusCode,
    body: Known,
    asked: Asked,
) -> Result<bool, Unsendable> {
    // Reuse requires a `keep-alive` token on the wire. As hyper does, we can add it to a
    // reply authored as HTTP/1.1; unlike hyper, rewriting HTTP/2 alone cannot keep the socket.
    // A body of unknown length without an explicit length ends at EOF. HEAD and bodyless
    // statuses have a boundary without either a length or a close.
    let mut keep_alive = asked.keep_alive
        && !(body == Known::Unknown && can_chunk(status, asked) && !headers.contains_key(header::CONTENT_LENGTH));
    if keep_alive {
        let mut says = false;
        'fields: for value in headers.get_all(header::CONNECTION) {
            for token in connection_tokens(value.as_bytes()) {
                if token.eq_ignore_ascii_case(b"close") {
                    keep_alive = false;
                    break 'fields;
                }
                // An opaque field can veto reuse, but cannot newly grant it.
                says = says || token.eq_ignore_ascii_case(b"keep-alive") && value.to_str().is_ok();
            }
        }
        if keep_alive && !says {
            keep_alive = version == Version::HTTP_11;
            if keep_alive {
                headers.append(header::CONNECTION, HeaderValue::from_static("keep-alive"));
            }
        }
    }
    for value in headers.get_all(header::CONTENT_LENGTH) {
        let value = value.as_bytes();
        if value.is_empty() || !value.iter().all(u8::is_ascii_digit) {
            return Err(unsendable!("invalid Content-Length"));
        }
    }
    if status == StatusCode::NO_CONTENT {
        headers.remove(header::CONTENT_LENGTH);
        return Ok(keep_alive);
    }
    // Framing is decided here, before any of the head is written, so the order of the fields
    // cannot change it, where `write` alone would refuse a coding behind a length and drop one
    // ahead of it, as hyper does on HTTP/1.0. `write` drops every length of an answer with no
    // content that is not to `HEAD`, as hyper does, so only a length it writes is held to the
    // others and to the coding. (`write` holds each length to an exactly sized body it sends.)
    let mut lengths = headers.get_all(header::CONTENT_LENGTH).iter();
    let Some(first) = lengths.next().filter(|_| body != Known::Nothing || asked.head) else { return Ok(keep_alive) };
    if lengths.any(|other| significant(other.as_bytes()) != significant(first.as_bytes())) {
        return Err(unsendable!("conflicting Content-Length values"));
    }
    if headers.contains_key(header::TRANSFER_ENCODING) {
        return Err(unsendable!("conflicting response framing fields"));
    }
    Ok(keep_alive)
}

/// A decimal length without its leading zeros, which compares as the number it is.
fn significant(value: &[u8]) -> &[u8] {
    let zeros = value.iter().take_while(|digit| **digit == b'0').count();
    &value[zeros..]
}

/// The writer receives exactly one of these from the connection. An ordinary body's writer is
/// unchanged; a planned body knows its type, lines and length before it ever gets here.
pub(crate) struct Output<'a> {
    pub out: &'a mut Vec<u8>,
    pub parts: &'a mut http::response::Parts,
    pub asked: Asked,
}

pub(crate) type Written = Result<(Coding, bool), Unsendable>;

#[cfg(test)]
std::thread_local! {
    pub(crate) static PLANNED_WRITES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Output<'_> {
    /// A second router kept the GET representation's fields but not its content. Use the
    /// ordinary GET framing rules for HTTP/1.1, without writing even a chunk terminator.
    pub(crate) fn relayed_head(self) -> Written {
        let Self { out, parts, asked } = self;
        if asked.head && asked.http11 && parts.version != Version::HTTP_10 && has_length(parts.status) {
            write(out, parts.status, parts.version, &mut parts.headers, Known::Unknown, Asked { head: false, ..asked }, None)
                .map(|(_, last)| (Coding::Length(0), last))
        } else {
            write(out, parts.status, parts.version, &mut parts.headers, Known::Nothing, asked, None)
        }
    }

    #[inline(never)]
    pub(crate) fn planned(self, fields: &crate::app::ReadFields, length: u64) -> Written {
        if !self.asked.http11 || self.parts.version != Version::HTTP_11 || self.parts.status != StatusCode::OK {
            return self.ordinary(fields, length);
        }
        let headers = &mut self.parts.headers;
        let head_length = if self.asked.head {
            match headers.get(header::CONTENT_LENGTH) {
                Some(value) if digits(value.as_bytes()).is_some() => Some(value),
                _ => return self.ordinary(fields, length),
            }
        } else {
            None
        };
        let coding = match headers.len().checked_sub(usize::from(head_length.is_some())) {
            Some(0) => None,
            Some(1) if cfg!(feature = "compress-rust") => match headers.get(header::CONTENT_ENCODING) {
                Some(value) => Some(value),
                None => return self.ordinary(fields, length),
            },
            _ => return self.ordinary(fields, length),
        };
        let out = self.out;
        #[cfg(test)]
        PLANNED_WRITES.set(PLANNED_WRITES.get() + 1);
        // The room the fixed lines took before, and 24 for the longest `content-encoding` line.
        out.reserve(fields.bytes().len() + 124);
        out.extend_from_slice(b"HTTP/1.1 200 OK\r\n");
        out.extend_from_slice(fields.bytes());
        if let Some(coding) = coding {
            out.extend_from_slice(b"content-encoding: ");
            out.extend_from_slice(coding.as_bytes());
            out.extend_from_slice(b"\r\n");
        }
        if let Some(value) = head_length {
            out.extend_from_slice(b"content-length: ");
            out.extend_from_slice(value.as_bytes());
            out.extend_from_slice(b"\r\n");
        }
        if !self.asked.keep_alive {
            out.extend_from_slice(b"connection: close\r\n");
        }
        // The map is the request's, which `ReadOutput::prepare` emptied, holding at most the two
        // fields read above. Emptied again only where it holds one: clearing an empty map
        // rewrites every slot of its table, and changes nothing.
        if !headers.is_empty() {
            headers.clear();
        }
        // The length's line ends in the copy that begins the date's.
        if self.asked.head {
            out.extend_from_slice(b"date: ");
        } else {
            out.extend_from_slice(b"content-length: ");
            number(out, length);
            out.extend_from_slice(b"\r\ndate: ");
        }
        date(out);
        out.extend_from_slice(b"\r\n\r\n");
        Ok((Coding::Length(if self.asked.head { 0 } else { length }), !self.asked.keep_alive))
    }

    #[cold]
    fn ordinary(self, fields: &crate::app::ReadFields, length: u64) -> Written {
        fields.materialize(&mut self.parts.headers);
        let known = if length == 0 { Known::Nothing } else { Known::Exactly(length) };
        write(self.out, self.parts.status, self.parts.version, &mut self.parts.headers, known, self.asked, None)
    }
}

/// Writes the head of an answer to `out`, emptying `headers`, and returns how its body is
/// written and whether the connection closes after it.
///
/// The bytes come from status text, constants, `HeaderName`s and `HeaderValue`s. A deferred
/// policy is compiled from allowlisted `HeaderName`s and validated `HeaderValue`s joined with
/// constant delimiters. Neither header type can hold a CR or an LF, so what a handler puts in
/// an answer cannot end a line of its head, or the head.
pub(crate) fn write(
    out: &mut Vec<u8>,
    status: StatusCode,
    version: Version,
    headers: &mut HeaderMap,
    body: Known,
    asked: Asked,
    policy: Option<&crate::security::DeferredPolicy>,
) -> Result<(Coding, bool), Unsendable> {
    let start = out.len();
    let sent = final_status(status, asked.http11);
    let mut keep_alive = asked.keep_alive;
    // HTTP/1.0, HTTP/1.1 or HTTP/2, which is written as HTTP/1.1: an answer marked with another
    // version is marked HTTP/1.1 before here (`crate::watch::Answer`).
    let mut version = version;
    if !asked.http11 {
        if sent == status {
            keep_alive = http10_headers(headers, version, status, body, asked)?;
        }
        version = Version::HTTP_10;
    } else if !keep_alive && !headers.get_all(header::CONNECTION).iter().any(|value| has_token(value, "close")) {
        headers.append(header::CONNECTION, HeaderValue::from_static("close"));
    }
    let mut body = body;
    let mut wrote_len = false;
    let mut last = !keep_alive;
    if sent != status {
        headers.clear();
        body = Known::Nothing;
        if asked.http11 {
            version = Version::HTTP_11;
        }
        last = true;
    } else if status == StatusCode::SWITCHING_PROTOCOLS {
        // A final 101 ends HTTP. The connection sends one for a committed switch alone.
        last = true;
    }
    let replaced = sent != status;
    let mut policy = policy.filter(|_| !replaced);
    let status = sent;
    out.reserve(30 + headers.len() * 30 + policy.map_or(0, |p| p.as_bytes().len()));
    if version != Version::HTTP_10 && status == StatusCode::OK {
        out.extend_from_slice(b"HTTP/1.1 200 OK\r\n");
    } else {
        out.extend_from_slice(if version == Version::HTTP_10 { b"HTTP/1.0 " } else { b"HTTP/1.1 " });
        out.extend_from_slice(status.as_str().as_bytes());
        out.push(b' ');
        out.extend_from_slice(status.canonical_reason().unwrap_or("<none>").as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    // The `500` in place of an interim answer ends the connection, and on HTTP/1.1 says so
    // (`final_status`). Its headers were cleared, so this is its only `Connection`.
    if replaced && version != Version::HTTP_10 {
        out.extend_from_slice(b"connection: close\r\n");
    }
    let content = can_chunk(status, asked);
    let chunks = version != Version::HTTP_10 && content;
    let mut coding = Coding::Length(0);
    let mut wrote_date = false;
    // A header with several values that is written as one line: `name: a, b`.
    let mut joined = None;
    let mut adds_chunked = false;
    let mut first_length = None;
    // The first length written where no content follows, as its bytes.
    let mut first_said: Option<&[u8]> = None;
    macro_rules! end_joined {
        () => {
            out.extend_from_slice(if adds_chunked { b", chunked\r\n".as_slice() } else { b"\r\n" });
        };
    }
    // A deferred policy goes where the stages put theirs: after every field the answer brought
    // and before the first one a later stage or this writer added. The stages add
    // `Cache-Control` first (`cache::settle`), then an `ETag` or a new `Vary`; a settled block
    // holds that `Cache-Control` itself, and compression's `Vary` after it where the answer has
    // one. This writer adds only a `Connection`. Such an answer's first field is its
    // Content-Type, written here without the search below. An unstaged route's lines
    // (`crate::route::Lane`) take the same place.
    let mut fields = headers.iter();
    if let Some(block) = policy {
        if headers.iter().next().is_some_and(|(name, _)| name == header::CONTENT_TYPE) {
            let (_, kind) = fields.next().expect("first field was Content-Type");
            out.extend_from_slice(b"content-type: ");
            out.extend_from_slice(kind.as_bytes());
            out.extend_from_slice(b"\r\n");
        }
        // A settled block holds the `Cache-Control` as well. Its answer brought its type at
        // most, so whatever else the map holds came after the block.
        if block.settled() {
            out.extend_from_slice(block.as_bytes());
            policy = None;
        }
    }
    // Like drain, iter visits each name's values together, in the map's order.
    for (name, value) in fields {
        if joined.is_some_and(|joined| joined != name) {
            end_joined!();
            joined = None;
        }
        let prefix: &[u8] = match *name {
            // A `204` cannot say a length (RFC 9110 8.6); hyper writes one it is given.
            header::CONTENT_LENGTH if status == StatusCode::NO_CONTENT => continue,
            header::CONTENT_LENGTH => {
                // Every length written joins the line it begins, and a name's values come
                // together: only a `Transfer-Encoding` can have been written before.
                if wrote_len && joined.is_none() {
                    headers.clear();
                    out.truncate(start);
                    return Err(unsendable!("conflicting response framing fields"));
                }
                match body {
                    Known::Exactly(known) if content => {
                        // Where the body is sent, every length has to be its size, or the bytes
                        // after it would be read as the next answer. hyper's release build
                        // trusts the header here; its debug build asserts that they agree.
                        let length = digits(value.as_bytes());
                        if length != Some(known) {
                            headers.clear();
                            out.truncate(start);
                            return Err(if length.is_some() {
                                unsendable!("Content-Length does not match the response body size")
                            } else {
                                unsendable!("invalid Content-Length")
                            });
                        }
                        if joined.is_none() {
                            coding = Coding::Length(known);
                            out.extend_from_slice(b"content-length: ");
                            out.extend_from_slice(value.as_bytes());
                            wrote_len = true;
                            joined = Some(name);
                        }
                        continue;
                    }
                    Known::Unknown => {
                        let Some(length) = digits(value.as_bytes()) else {
                            headers.clear();
                            out.truncate(start);
                            return Err(unsendable!("invalid Content-Length"));
                        };
                        match first_length {
                            Some(first) if first != length => {
                                headers.clear();
                                out.truncate(start);
                                return Err(unsendable!("conflicting Content-Length values"));
                            }
                            Some(_) => {}
                            None => {
                                coding = Coding::Length(length);
                                out.extend_from_slice(b"content-length: ");
                                out.extend_from_slice(value.as_bytes());
                                wrote_len = true;
                                joined = Some(name);
                                first_length = Some(length);
                            }
                        }
                        continue;
                    }
                    // No body: the header stands only on the answer to a `HEAD`.
                    Known::Nothing if !asked.head => continue,
                    // No content follows (a `HEAD`, a `304`): the length says the representation's
                    // size, not this body's, but it is still a length, so it is held to what one
                    // is on HTTP/1.0: decimal, of any size, and the same number as the others.
                    // Equal ones are written once, as the first. hyper writes the first as given
                    // and on a `HEAD` refuses a second (`Unsendable`).
                    Known::Exactly(_) | Known::Nothing => {
                        let length = value.as_bytes();
                        if length.is_empty() || !length.iter().all(u8::is_ascii_digit) {
                            headers.clear();
                            out.truncate(start);
                            return Err(unsendable!("invalid Content-Length"));
                        }
                        match first_said {
                            Some(first) if significant(first) != significant(length) => {
                                headers.clear();
                                out.truncate(start);
                                return Err(unsendable!("conflicting Content-Length values"));
                            }
                            Some(_) => {}
                            None => {
                                out.extend_from_slice(b"content-length: ");
                                out.extend_from_slice(length);
                                wrote_len = true;
                                joined = Some(name);
                                first_said = Some(length);
                            }
                        }
                        continue;
                    }
                }
            }
            header::TRANSFER_ENCODING => {
                if wrote_len && joined.is_none() {
                    headers.clear();
                    out.truncate(start);
                    return Err(unsendable!("conflicting response framing fields"));
                }
                if !chunks {
                    continue;
                }
                wrote_len = true;
                // `chunked` is the last coding, or is added. (hyper leaves this set once a
                // `transfer-encoding` line has needed it, and so ends a joined line after it, a
                // `connection`'s, with `, chunked` too.)
                adds_chunked = !value
                    .to_str()
                    .is_ok_and(|list| list.rsplit(',').next().is_some_and(|last| last.trim().eq_ignore_ascii_case("chunked")));
                if joined.is_some() {
                    out.extend_from_slice(b", ");
                } else {
                    coding = Coding::Chunked;
                    joined = Some(name);
                    out.extend_from_slice(b"transfer-encoding: ");
                }
                out.extend_from_slice(value.as_bytes());
                continue;
            }
            header::CONNECTION => {
                if let Some(policy) = policy.take() {
                    out.extend_from_slice(policy.as_bytes());
                }
                if !asked.http11 && !keep_alive {
                    let tokens = connection_tokens(value.as_bytes());
                    // Leave an unfiltered field's bytes alone, including its spacing.
                    if tokens.clone().any(|token| token.eq_ignore_ascii_case(b"keep-alive")) {
                        for token in tokens.filter(|token| !token.is_empty() && !token.eq_ignore_ascii_case(b"keep-alive")) {
                            if joined.is_some() {
                                out.extend_from_slice(b", ");
                            } else {
                                joined = Some(name);
                                out.extend_from_slice(b"connection: ");
                            }
                            out.extend_from_slice(token);
                        }
                        continue;
                    }
                }
                if !last && has_token(value, "close") {
                    last = true;
                }
                if joined.is_some() {
                    out.extend_from_slice(b", ");
                } else {
                    joined = Some(name);
                    out.extend_from_slice(b"connection: ");
                }
                out.extend_from_slice(value.as_bytes());
                continue;
            }
            header::DATE => {
                wrote_date = true;
                b"date: "
            }
            // Trailers are not sent (the module's comment), so none are announced.
            header::TRAILER => continue,
            // Copy a common field's name and separator together, whatever its value.
            header::CONTENT_TYPE => b"content-type: ",
            header::CONTENT_SECURITY_POLICY => b"content-security-policy: ",
            header::X_CONTENT_TYPE_OPTIONS => b"x-content-type-options: ",
            header::REFERRER_POLICY => b"referrer-policy: ",
            header::X_FRAME_OPTIONS => b"x-frame-options: ",
            header::CACHE_CONTROL => {
                if let Some(policy) = policy.take() {
                    out.extend_from_slice(policy.as_bytes());
                }
                b"cache-control: "
            }
            header::VARY => b"vary: ",
            _ => {
                out.extend_from_slice(name.as_str().as_bytes());
                b": "
            }
        };
        out.extend_from_slice(prefix);
        out.extend_from_slice(value.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    if joined.is_some() {
        end_joined!();
    }
    // An answer with neither still gets its policy, after its own fields.
    if let Some(policy) = policy {
        out.extend_from_slice(policy.as_bytes());
    }
    headers.clear();
    if !wrote_len {
        coding = match body {
            Known::Unknown if chunks => {
                out.extend_from_slice(b"transfer-encoding: chunked\r\n");
                Coding::Chunked
            }
            Known::Unknown => Coding::Close,
            Known::Nothing | Known::Exactly(0) => {
                if has_length(status) && !asked.head {
                    out.extend_from_slice(b"content-length: 0\r\n");
                }
                Coding::Length(0)
            }
            Known::Exactly(length) if has_length(status) => {
                out.extend_from_slice(b"content-length: ");
                number(out, length);
                out.extend_from_slice(b"\r\n");
                Coding::Length(length)
            }
            Known::Exactly(_) => Coding::Length(0),
        };
    }
    // No body after a `HEAD`, a 1xx, a 204 or a 304.
    if !can_chunk(status, asked) {
        coding = Coding::Length(0);
    }
    if wrote_date {
        out.extend_from_slice(b"\r\n");
    } else {
        out.extend_from_slice(b"date: ");
        date(out);
        out.extend_from_slice(b"\r\n\r\n");
    }
    Ok((coding, last))
}

/// Whether an answer may have a body (hyper's `can_chunked`). The connection replaces a
/// successful CONNECT before framing; a non-successful CONNECT can carry a body.
fn can_chunk(status: StatusCode, asked: Asked) -> bool {
    !(asked.head || status.is_informational()) && !matches!(status, StatusCode::NO_CONTENT | StatusCode::NOT_MODIFIED)
}

/// Whether an answer may say a length (hyper's `can_have_content_length`).
fn has_length(status: StatusCode) -> bool {
    !status.is_informational() && !matches!(status, StatusCode::NO_CONTENT | StatusCode::NOT_MODIFIED)
}

fn digits(value: &[u8]) -> Option<u64> {
    if value.is_empty() {
        return None;
    }
    value.iter().try_fold(0u64, |length, digit| {
        digit.is_ascii_digit().then_some(())?;
        length.checked_mul(10)?.checked_add(u64::from(digit - b'0'))
    })
}

/// `number` in decimal. One of up to three digits is written as that many bytes, a length known
/// when this is compiled: a longer one is copied from its place in `text`, a length known only as
/// it runs, which is a call to `memcpy` that costs a short number more than its digits do. The
/// longer one is told apart first, with one compare, so it pays no more than that for the cut.
#[inline(always)]
fn number(out: &mut Vec<u8>, mut number: u64) {
    let digit = |number: u64| b'0' + (number % 10) as u8;
    if number >= 1000 {
        let mut text = [0u8; 20];
        let mut at = text.len();
        loop {
            at -= 1;
            text[at] = digit(number);
            number /= 10;
            if number == 0 {
                break;
            }
        }
        out.extend_from_slice(&text[at..]);
    } else if number < 10 {
        out.push(digit(number));
    } else if number < 100 {
        out.extend_from_slice(&[digit(number / 10), digit(number)]);
    } else {
        out.extend_from_slice(&[digit(number / 100), digit(number / 10), digit(number)]);
    }
}

/// An answer with no body that ends the connection, with `headers`: a parser refusal, which uses
/// the last successfully parsed version, as hyper does, or the 503 of the own connection's quiet
/// bound. HTTP/1.1 adds `connection: close`; HTTP/1.0 needs no connection line.
pub(crate) fn refuse(out: &mut Vec<u8>, status: StatusCode, http11: bool, headers: &mut HeaderMap) {
    let asked = Asked { head: false, http11, keep_alive: false };
    let _ = write(out, status, Version::HTTP_11, headers, Known::Nothing, asked, None);
}

/// A body piece's size line when the body is chunked: its length in hexadecimal, as hyper
/// writes it (upper case).
pub(crate) fn chunk_size(out: &mut Vec<u8>, length: usize) {
    let mut text = [0u8; 16];
    let mut at = text.len();
    let mut rest = length;
    loop {
        at -= 1;
        text[at] = b"0123456789ABCDEF"[rest & 15];
        rest >>= 4;
        if rest == 0 {
            break;
        }
    }
    out.extend_from_slice(&text[at..]);
    out.extend_from_slice(b"\r\n");
}

/// The time as `Date` gives it, written once a second for each thread.
struct Dated {
    text: [u8; 29],
    /// When the text is next out of date.
    until: SystemTime,
}

thread_local! {
    static DATED: RefCell<Dated> = RefCell::new(Dated::at(SystemTime::now()));
}

impl Dated {
    /// Written by `httpdate`, as hyper writes its own: an IMF-fixdate (RFC 9110, 5.6.7), always
    /// 29 bytes. That crate takes no time before 1970 or from the year 10000, so a clock that
    /// says one is read as the nearest time it takes.
    fn at(now: SystemTime) -> Dated {
        const LAST: u64 = 253_402_300_799;
        let since = now.duration_since(UNIX_EPOCH).unwrap_or_default();
        let until = now + Duration::new(1, 0) - Duration::from_nanos(u64::from(since.subsec_nanos()));
        let whole = UNIX_EPOCH + Duration::from_secs(since.as_secs().min(LAST));
        let mut text = [b' '; 29];
        let written = std::io::Write::write_fmt(&mut &mut text[..], format_args!("{}", httpdate::HttpDate::from(whole)));
        debug_assert!(written.is_ok(), "a date is 29 bytes");
        Dated { text, until }
    }
}

/// Brings the thread's `Date` text up to date: called when the connection's task has waited, so
/// answers written in one go share it.
pub(crate) fn tick() {
    let now = SystemTime::now();
    DATED.with(|dated| {
        let mut dated = dated.borrow_mut();
        if now > dated.until {
            *dated = Dated::at(now);
        }
    });
}

fn date(out: &mut Vec<u8>) {
    DATED.with(|dated| out.extend_from_slice(&dated.borrow().text));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes `httparse` lets through in a field value are the bytes `HeaderValue` admits:
    /// each byte alone, and in a value long enough for the parser's vector search. So the value
    /// made of a line `build` left outside its map ([`Fields::fill`]) is the one it would have
    /// made, and a head is refused for the same bytes either way: no held value reaches
    /// `unadmitted`.
    #[test]
    fn a_field_value_is_admitted_by_the_parser_as_by_the_header_value() {
        for byte in 0..=u8::MAX {
            for around in [1, 40] {
                let mut value = vec![b'a'; around];
                value.push(byte);
                value.extend(std::iter::repeat_n(b'a', around));
                let head = [b"GET / HTTP/1.1\r\nX-Value: ".as_slice(), &value, b"\r\n\r\n"].concat();
                let parsed = matches!(scan(&head, 64 * 1024, &mut Vec::new()), Ok(Some(_)));
                assert_eq!(parsed, HeaderValue::from_bytes(&value).is_ok(), "byte {byte:#04x}, {around} on each side");
            }
        }
    }

    /// A head `build` leaves its lines outside its map for ([`Fields`]) fills, when anything
    /// reads it, the map it makes of the same head without: the same lines in the same order, with
    /// the same room, and the same request, framing and names; a head it refuses is refused with
    /// the same answer. Each head is left outside or put in the map as the list says: a line a
    /// plan declines on puts the lines before it in the map, at the head's last line and before.
    #[test]
    fn a_head_whose_lines_wait_outside_its_map_fills_the_map_it_would_have_made() {
        const ANY: &str = "Host: localhost\r\n";
        let cases: &[(&str, String, Option<bool>)] = &[
            ("a host alone", format!("GET /a?b=1 HTTP/1.1\r\n{ANY}\r\n"), Some(true)),
            (
                "admitted names",
                "GET /a HTTP/1.1\r\nUser-Agent: x\r\nHost: localhost:8080\r\nAccept-Language: en\r\nAccept: */*\r\nConnection: keep-alive\r\nPriority: u=1\r\nX-Forwarded-For: 192.0.2.7\r\nAccept-Language: fr\r\n\r\n".into(),
                Some(true),
            ),
            ("an empty last value", format!("GET / HTTP/1.1\r\n{ANY}Referer:\r\n\r\n"), Some(true)),
            ("a close", format!("GET / HTTP/1.1\r\n{ANY}Connection: close\r\n\r\n"), Some(true)),
            ("two hosts", format!("GET / HTTP/1.1\r\n{ANY}{ANY}\r\n"), Some(true)),
            ("a head", format!("HEAD / HTTP/1.1\r\n{ANY}Cookie: a=b\r\n\r\n"), Some(true)),
            ("a coding offer", format!("GET / HTTP/1.1\r\n{ANY}Accept-Encoding: gzip\r\nUser-Agent: x\r\n\r\n"), Some(true)),
            ("a declined name first", format!("GET / HTTP/1.1\r\nX-Api-Key: k\r\n{ANY}User-Agent: x\r\n\r\n"), Some(false)),
            ("a declined name alone", "GET / HTTP/1.1\r\nIf-None-Match: \"a\"\r\n\r\n".into(), Some(false)),
            ("a declined name last", format!("GET / HTTP/1.1\r\nUser-Agent: x\r\n{ANY}X-Api-Key: k\r\n\r\n"), Some(false)),
            ("a declined name between", format!("GET / HTTP/1.1\r\n{ANY}X-Api-Key: k\r\nUser-Agent: x\r\n\r\n"), Some(false)),
            ("a read's type", format!("GET / HTTP/1.1\r\n{ANY}Content-Type: a/b\r\n\r\n"), Some(false)),
            ("no host", "GET / HTTP/1.1\r\nUser-Agent: x\r\nAccept: */*\r\n\r\n".into(), Some(false)),
            ("an upgrade", format!("GET / HTTP/1.1\r\n{ANY}Connection: upgrade\r\nUpgrade: websocket\r\n\r\n"), Some(false)),
            ("HTTP/1.0", format!("GET / HTTP/1.0\r\n{ANY}\r\n"), Some(false)),
            ("another method", format!("PUT / HTTP/1.1\r\n{ANY}Content-Length: 2\r\n\r\n"), Some(false)),
            ("a write", format!("POST /w HTTP/1.1\r\n{ANY}Content-Type: application/json\r\nContent-Length: 2\r\n\r\n"), Some(true)),
            ("a write's type last", format!("POST /w HTTP/1.1\r\nContent-Length: 2\r\n{ANY}Content-Type: text/plain\r\n\r\n"), Some(true)),
            ("a chunked write", format!("POST /w HTTP/1.1\r\n{ANY}Transfer-Encoding: chunked\r\n\r\n"), Some(true)),
            ("a write's equal lengths", format!("POST /w HTTP/1.1\r\n{ANY}Content-Length: 2\r\nContent-Length: 2\r\n\r\n"), Some(true)),
            ("a write's length last", format!("POST /w HTTP/1.1\r\n{ANY}Content-Length: 2\r\nUser-Agent: x\r\nContent-Length: 2\r\n\r\n"), Some(true)),
            ("a write's origin", format!("POST /w HTTP/1.1\r\n{ANY}Origin: http://localhost\r\nContent-Length: 2\r\n\r\n"), Some(true)),
            ("a write's fetch site", format!("POST /w HTTP/1.1\r\n{ANY}Sec-Fetch-Site: none\r\n\r\n"), Some(true)),
            ("a write that waits", format!("POST /w HTTP/1.1\r\n{ANY}Content-Length: 2\r\nExpect: 100-continue\r\n\r\n"), Some(false)),
            ("a write's coding offer", format!("POST /w HTTP/1.1\r\n{ANY}Accept-Encoding: br\r\n\r\n"), Some(true)),
            ("a write's identity offer", format!("POST /w HTTP/1.1\r\n{ANY}Accept-Encoding: identity\r\n\r\n"), Some(true)),
            ("both framings", format!("POST /w HTTP/1.1\r\n{ANY}Content-Length: 2\r\nTransfer-Encoding: chunked\r\n\r\n"), None),
            ("framing behind a coding", format!("POST /w HTTP/1.1\r\n{ANY}Transfer-Encoding: chunked\r\nContent-Length: 2\r\n\r\n"), None),
            ("another coding", format!("POST /w HTTP/1.1\r\n{ANY}Transfer-Encoding: gzip, chunked\r\n\r\n"), None),
            ("a coding with a parameter", format!("POST /w HTTP/1.1\r\n{ANY}Transfer-Encoding: chunked;q=1\r\n\r\n"), None),
            ("two codings", format!("POST /w HTTP/1.1\r\n{ANY}Transfer-Encoding: gzip\r\nTransfer-Encoding: chunked\r\n\r\n"), None),
            ("unequal lengths", format!("POST /w HTTP/1.1\r\n{ANY}Content-Length: 2\r\nContent-Length: 3\r\n\r\n"), None),
            ("a length past the largest", format!("POST /w HTTP/1.1\r\n{ANY}Content-Length: 18446744073709551615\r\n\r\n"), None),
            ("a length that is no number", format!("POST /w HTTP/1.1\r\n{ANY}Content-Length: 2a\r\n\r\n"), None),
        ];
        for (label, head, outside) in cases {
            let bytes = Bytes::from(head.clone());
            let mut indices = Vec::new();
            let scanned = scan(&bytes, 64 * 1024, &mut indices).unwrap().unwrap();
            let mut said = None;
            let made = build_mapped(bytes.clone(), scanned, &indices, &mut None, &mut said);
            let scanned = scan(&bytes, 64 * 1024, &mut indices).unwrap().unwrap();
            let (mut fields, mut left) = (Fields::new(), None);
            let declines = declines(&scanned, indices.len(), READS_PLANNED | WRITES_PLANNED);
            let waited = build_held(bytes.clone(), scanned, &indices, &mut None, &mut left, &mut fields, declines);
            let (made, waited) = match (made, waited, outside) {
                (Err(made), Err(waited), None) => {
                    assert_eq!(made, waited, "{label}");
                    continue;
                }
                (Ok(made), Ok(waited), Some(outside)) => {
                    assert_eq!(waited.held, *outside, "{label}");
                    (made, waited)
                }
                (made, waited, _) => panic!("{label}: {:?} and {:?}", made.err(), waited.err()),
            };
            let mut waited = waited;
            if waited.held {
                assert!(waited.parts.headers.is_empty(), "{label}");
                assert_eq!(fields.names().count(), made.parts.headers.len(), "{label}");
                fields.filled(&mut waited.parts.headers);
                assert!(fields.names().next().is_none(), "{label}");
            } else {
                assert!(fields.names().next().is_none(), "{label}: the lines went in the map");
            }
            let each =
                |head: &Head| head.parts.headers.iter().map(|(name, value)| (name.clone(), value.clone())).collect::<Vec<_>>();
            assert_eq!(each(&waited), each(&made), "{label}");
            assert_eq!(waited.parts.headers.capacity(), made.parts.headers.capacity(), "{label}");
            assert_eq!(
                (&waited.parts.method, &waited.parts.uri, waited.parts.version, waited.keep_alive, waited.names, waited.offer),
                (&made.parts.method, &made.parts.uri, made.parts.version, made.keep_alive, made.names, made.offer),
                "{label}"
            );
            assert_eq!(left, said, "{label}");
        }
    }

    #[test]
    fn parsed_field_count_preserves_wire_multiplicity_except_for_equal_lengths() {
        for (fields, skipped) in [
            (vec!["Host: localhost"], 0),
            (vec!["Host: localhost", "Host: localhost"], 0),
            (vec!["Host: localhost", "Connection: keep-alive", "Upgrade: example", "Expect: 100-continue"], 0),
            (vec!["Host: localhost", "X-Name: a", "X-Name: b", "Transfer-Encoding: chunked"], 0),
            (vec!["Host: localhost", "Content-Length: 0", "Content-Length: 0"], 1),
        ] {
            let bytes = Bytes::from(format!("GET / HTTP/1.1\r\n{}\r\n\r\n", fields.join("\r\n")));
            let mut indices = Vec::new();
            let scanned = scan(&bytes, 1024, &mut indices).unwrap().unwrap();
            assert_eq!(indices.len(), fields.len());
            let head = build_mapped(bytes, scanned, &indices, &mut None, &mut None).unwrap();
            assert_eq!(head.parts.headers.len(), fields.len() - skipped);
            let ordinary: Vec<_> = fields.iter().filter_map(|line| line.strip_prefix("X-Name: ")).collect();
            assert!(head.parts.headers.get_all("x-name").iter().map(|v| v.as_bytes()).eq(ordinary.iter().map(|v| v.as_bytes())));
            if skipped != 0 {
                assert!(head.parts.headers.contains_key(header::CONTENT_LENGTH));
            }
        }
    }

    /// The target and every nonempty value are views of the head's bytes, not copies, the last of
    /// them too (with no fields, that is the target), and bytes read behind the head are in none.
    /// An empty value is not a view of the head, so keeping it keeps none of the head's bytes.
    /// Whether the last takes the head's own handle (`cut`) or another count on the bytes is not
    /// seen here: the request's instruction count is what shows it.
    #[test]
    fn the_last_value_or_a_bare_target_is_a_view_of_the_head() {
        for (head, target, values) in [
            ("GET /a?b HTTP/1.0\r\n\r\n", "/a?b", &[][..]),
            ("GET /a HTTP/1.1\r\nHost: localhost\r\n\r\n", "/a", &["localhost"][..]),
            ("GET /a HTTP/1.1\r\nHost: localhost\r\nX-Empty:\r\n\r\n", "/a", &["localhost", ""][..]),
            // The last line repeats the first length, which the app is not given again.
            ("POST /a HTTP/1.1\r\nContent-Length: 2\r\nHost: h\r\nContent-Length: 2\r\n\r\n", "/a", &["2", "h"][..]),
        ] {
            let mut read = bytes::BytesMut::from(head);
            read.extend_from_slice(b"GET /next HTTP/1.1\r\n");
            let mut indices = Vec::new();
            let scanned = scan(&read, 1024, &mut indices).unwrap().unwrap();
            let bytes = read.split_to(scanned.len).freeze();
            let within = bytes.as_ptr_range();
            let within = |text: &[u8]| within.start <= text.as_ptr() && text.as_ptr_range().end <= within.end;
            let made = build_mapped(bytes, scanned, &indices, &mut None, &mut None).unwrap();
            let path = made.parts.uri.path_and_query().unwrap().as_str();
            assert!(path == target && within(path.as_bytes()), "{head:?}");
            let got: Vec<_> = made.parts.headers.values().map(HeaderValue::as_bytes).collect();
            assert!(got.iter().copied().eq(values.iter().map(|value| value.as_bytes())), "{head:?}");
            assert!(got.iter().all(|value| within(value) != value.is_empty()), "{head:?}");
            assert_eq!(&read[..], b"GET /next HTTP/1.1\r\n");
        }
    }

    #[test]
    fn built_targets_agree_with_the_general_uri_parser() {
        for (method, target) in [
            ("GET", "/"),
            ("POST", "/a?x=%2F"),
            ("get", "//host/a"),
            ("X-extra", "/a#part"),
            ("GET", "/a?"),
            ("GET", "http://localhost/a?x=1"),
            ("OPTIONS", "*"),
            ("CONNECT", "localhost:80"),
            ("GET", "http://[invalid"),
            // `httparse` passes these to `build`; `http` refuses the first and keeps a bare key in
            // the second, on either path.
            ("GET", "/a?<"),
            ("GET", "/a?flag"),
        ] {
            let bytes = Bytes::from(format!("{method} {target} HTTP/1.1\r\nHost: localhost\r\n\r\n"));
            let mut indices = Vec::new();
            let scanned = scan(&bytes, 1024, &mut indices).unwrap().unwrap();
            let result = build_mapped(bytes, scanned, &indices, &mut None, &mut None);
            let expected = http::Uri::from_maybe_shared(Bytes::from_static(target.as_bytes())).map_err(|_| Refusal::Bad);
            let text = |uri: &http::Uri| uri.path_and_query().map(|both| both.as_str().to_owned());
            let expected = expected.map(|uri| (Method::from_bytes(method.as_bytes()).unwrap(), text(&uri), uri));
            let made = result.map(|head| (head.parts.method, text(&head.parts.uri), head.parts.uri));
            assert_eq!(made, expected, "{method} {target}");
        }
    }

    #[test]
    fn a_date_is_written_as_rfc_9110_gives_it() {
        let text = |at: SystemTime| String::from_utf8(Dated::at(at).text.to_vec()).unwrap();
        let since = |seconds: u64, nanos: u32| UNIX_EPOCH + Duration::new(seconds, nanos);
        assert_eq!(text(since(0, 0)), "Thu, 01 Jan 1970 00:00:00 GMT");
        // RFC 9110's own example, and the same second at its end.
        assert_eq!(text(since(784_111_777, 0)), "Sun, 06 Nov 1994 08:49:37 GMT");
        assert_eq!(text(since(784_111_777, 999_999_999)), "Sun, 06 Nov 1994 08:49:37 GMT");
        // A leap day, and the last second of a year.
        assert_eq!(text(since(1_709_164_800, 0)), "Thu, 29 Feb 2024 00:00:00 GMT");
        assert_eq!(text(since(1_798_761_599, 0)), "Thu, 31 Dec 2026 23:59:59 GMT");
        // A clock outside what the formatter takes: the nearest time it does.
        assert_eq!(text(UNIX_EPOCH - Duration::from_secs(5)), "Thu, 01 Jan 1970 00:00:00 GMT");
        assert_eq!(text(since(300_000_000_000, 0)), "Fri, 31 Dec 9999 23:59:59 GMT");
        // The text is good until the next whole second.
        assert_eq!(Dated::at(since(784_111_777, 250_000_000)).until, since(784_111_778, 0));
    }

    #[test]
    fn a_chunks_size_is_upper_case_hexadecimal() {
        let size = |length| {
            let mut out = Vec::new();
            chunk_size(&mut out, length);
            String::from_utf8(out).unwrap()
        };
        assert_eq!(size(1), "1\r\n");
        assert_eq!(size(255), "FF\r\n");
        assert_eq!(size(65536), "10000\r\n");
    }

    /// A length is written in decimal whatever its number of digits, the short ones written apart
    /// from the rest included.
    #[test]
    fn a_length_is_written_in_decimal() {
        let written = |length| {
            let mut out = b"content-length: ".to_vec();
            number(&mut out, length);
            String::from_utf8(out).unwrap()
        };
        for length in (0..=1_100).chain([9_999, 10_000, 123_456_789, u64::MAX - 1, u64::MAX]) {
            assert_eq!(written(length), format!("content-length: {length}"));
        }
    }

    #[test]
    fn the_end_of_a_head_is_seen_across_pieces() {
        assert!(may_be_whole(b"GET / HTTP/1.1\r\n\r\n", 0));
        assert!(may_be_whole(b"GET / HTTP/1.1\r\n\r\n", 17));
        assert!(may_be_whole(b"GET / HTTP/1.1\n\n", 15));
        assert!(!may_be_whole(b"GET / HTTP/1.1\r\nhost: a\r\n", 3));
    }

    #[test]
    fn the_end_search_agrees_with_a_byte_search_at_every_split() {
        for padding in [0, 1, 7, 15, 16, 31, 32, 63, 64, 255] {
            let mut prefix = b"GET / HTTP/1.1\r\nhost: ".to_vec();
            prefix.extend(std::iter::repeat_n(b'x', padding));
            for ending in [b"\r\n\r\n".as_slice(), b"\n\n", b"\r\n\n", b"\n\r\n", b"\n\r", b"\r\r", b"\nx\n", b""] {
                for (leading, after) in [(b"".as_slice(), b"".as_slice()), (b"", b"GET /next HTTP/1.1\r\n"), (b"\n\r\n", b"")] {
                    let bytes = [leading, prefix.as_slice(), ending, after].concat();
                    for had in 0..=bytes.len() {
                        // The old byte search accepted these endings in the new bytes and the three before them.
                        let window = &bytes[had.saturating_sub(3)..];
                        let expected = [b"\r\n\r\n".as_slice(), b"\n\n", b"\n\r\n"]
                            .iter()
                            .any(|end| window.windows(end.len()).any(|part| part == *end));
                        assert_eq!(may_be_whole(&bytes, had), expected, "{padding} {ending:?} {after:?} {had}");
                    }
                }
            }
        }
    }

    #[test]
    fn only_an_opted_in_app_builds_a_tunnel_offer() {
        let bytes = Bytes::from_static(b"CONNECT peer.example:443 HTTP/1.1\r\nHost: localhost\r\n\r\n");
        for tunnels in [false, true] {
            let mut indices = Vec::new();
            let scanned = scan(&bytes, 1024, &mut indices).unwrap().unwrap();
            let mut switch = None;
            build_mapped(bytes.clone(), scanned, &indices, &mut None, &mut None).unwrap().offer(&mut switch, tunnels);
            assert!(if tunnels {
                matches!(switch, Some(super::super::SwitchRequest::Offered(offer)) if offer.tunnel)
            } else {
                matches!(switch, Some(super::super::SwitchRequest::Connect))
            });
        }
    }

    #[test]
    fn only_an_http_1_1_get_can_offer_a_switch() {
        for method in ["GET", "POST", "CONNECT"] {
            for version in ["HTTP/1.0", "HTTP/1.1"] {
                for name in ["Upgrade", "UPGRADE", "x-upgrade"] {
                    let sent = Bytes::from(format!("{method} / {version}\r\n{name}: echo\r\nConnection: upgrade\r\n\r\n"));
                    let mut indices = Vec::new();
                    let scanned = scan(&sent, 1024, &mut indices).unwrap().unwrap();
                    let mut switch = None;
                    build_mapped(sent.clone(), scanned, &indices, &mut None, &mut None).unwrap().offer(&mut switch, true);
                    let offers = method == "GET" && version == "HTTP/1.1" && name != "x-upgrade";
                    assert_eq!(
                        matches!(&switch, Some(super::super::SwitchRequest::Offered(offer)) if !offer.tunnel),
                        offers,
                        "{sent:?}"
                    );
                    assert_eq!(
                        switch.as_ref().is_some_and(super::super::SwitchRequest::connect),
                        method == "CONNECT",
                        "{sent:?}"
                    );
                }
            }
        }
    }

    /// What a head says of its body, for each way to say it; the refusals are held to hyper's
    /// in `tests/h1_body.rs`, over a connection of each.
    #[test]
    fn a_heads_framing_is_its_last_word_on_it() {
        let read_version = |version: &str, lines: &str| {
            let head = Bytes::from(format!("POST / HTTP/{version}\r\n{lines}\r\n"));
            let mut indices = Vec::new();
            let scanned = scan(&head, 1 << 16, &mut indices).unwrap().unwrap();
            let mut body = None;
            build_mapped(head, scanned, &indices, &mut None, &mut body).map(|head| {
                let lengths = head.parts.headers.get_all(header::CONTENT_LENGTH).iter().count();
                let (framing, expects) = body.map_or((Framing::None, false), |said| (said.framing, said.expects));
                (framing, head.keep_alive, expects, lengths)
            })
        };
        let read = |lines: &str| read_version("1.1", lines);
        let read_10 = |lines: &str| read_version("1.0", lines);
        assert_eq!(read("").unwrap(), (Framing::None, true, false, 0));
        assert!(!read_10("").unwrap().1);
        assert!(read("Connection: keep-alive\r\n").unwrap().1);
        assert!(read_10("Connection: keep-alive\r\n").unwrap().1);
        for lines in [
            "Connection: close\r\nConnection: keep-alive\r\n",
            "Connection: keep-alive\r\nConnection: close\r\n",
            "Connection: keep-alive, CLOSE\r\n",
            "Connection: close\r\nConnection: Keep-Alive\r\n",
            "Connection: close\r\nConnection: x-hop, keep-alive\r\n",
        ] {
            assert!(!read(lines).unwrap().1, "{lines:?}");
            assert!(!read_10(lines).unwrap().1, "{lines:?}");
        }
        // A line that is not text says nothing, as in hyper.
        assert!(read("Connection: \u{e9}, close\r\n").unwrap().1);
        assert!(!read_10("Connection: \u{e9}, keep-alive\r\n").unwrap().1);
        assert_eq!(read("content-length: 0\r\n").unwrap(), (Framing::None, true, false, 1));
        assert_eq!(read("content-length: 5\r\n").unwrap(), (Framing::Length(5), true, false, 1));
        assert_eq!(read("content-length: 5\r\nContent-Length: 05\r\n").unwrap(), (Framing::Length(5), true, false, 1));
        assert_eq!(read("transfer-encoding: gzip, Chunked \r\n").err(), Some(Refusal::NotImplemented));
        assert_eq!(read("transfer-encoding:\t Chunked \t\r\n").unwrap(), (Framing::Chunked, true, false, 0));
        // Both, in either order and whatever either says: refused, where hyper reads the chunks.
        for both in [
            "content-length: 5\r\ntransfer-encoding: chunked\r\n",
            "transfer-encoding: chunked\r\ncontent-length: 5\r\n",
            "transfer-encoding: chunked\r\ncontent-length: x\r\n",
            "content-length: 0\r\ntransfer-encoding: chunked\r\n",
            "content-length: 5\r\ncontent-length: 5\r\ntransfer-encoding: chunked\r\n",
            "transfer-encoding: gzip\r\ncontent-length: 5\r\ntransfer-encoding: chunked\r\n",
            "transfer-encoding: gzip, chunked\r\ncontent-length: 5\r\n",
            "content-length: 5\r\ntransfer-encoding: gzip, chunked\r\n",
        ] {
            BOTH_FRAMINGS.set(0);
            assert_eq!(read(both).err(), Some(Refusal::Bad), "{both:?}");
            assert_eq!(BOTH_FRAMINGS.get(), 1, "{both:?}");
        }
        assert_eq!(read("content-length: 5\r\nexpect: 100-Continue\r\n").unwrap(), (Framing::Length(5), true, true, 1));
        assert!(!read("content-length: 5\r\nexpect: 100-continue\r\nexpect: x\r\n").unwrap().2);
        let length = |value: u64| format!("content-length: {value}\r\n");
        assert_eq!(read(&length(MAX_LENGTH)).unwrap().0, Framing::Length(MAX_LENGTH));
        assert_eq!(read(&length(MAX_LENGTH + 1)).err(), Some(Refusal::TooLarge));
        for bad in [
            "content-length: 5\r\ncontent-length: 6\r\n",
            "content-length: 5, 5\r\n",
            "content-length: +5\r\n",
            "content-length:\r\n",
            "content-length: 18446744073709551616\r\n",
            "content-length: x\r\ntransfer-encoding: chunked\r\n",
            "transfer-encoding: chunked\r\ntransfer-encoding: gzip\r\n",
            "transfer-encoding: chunked, gzip\r\n",
            "transfer-encoding: chunked,\r\n",
            "transfer-encoding: chunked;q=1\r\n",
            "transfer-encoding: \u{e9}, chunked\r\n",
            "transfer-encoding:\r\n",
        ] {
            assert_eq!(read(bad).err(), Some(Refusal::Bad), "{bad:?}");
        }
    }

    /// A refused head whose next bytes are an HTTP/2 preface is closed without a status, empty
    /// lines before the preface or not; the `501` of a coding stays, whatever comes behind it.
    #[test]
    fn a_preface_behind_a_refused_head_is_known_past_empty_lines() {
        for lines in ["", "\r\n", "\n\n", "\r\n\r\n\r\n"] {
            let unread = [lines.as_bytes(), H2_PREFACE].concat();
            assert_eq!(Refusal::Bad.after_taken_head(&unread), Refusal::Http2, "{lines:?}");
            assert_eq!(Refusal::NotImplemented.after_taken_head(&unread), Refusal::NotImplemented, "{lines:?}");
            assert_eq!(Refusal::Bad.after_taken_head(&unread[..unread.len() - 1]), Refusal::Bad, "{lines:?}");
        }
        assert_eq!(Refusal::Bad.after_taken_head(b" PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"), Refusal::Bad);
    }

    /// The head `write` makes of an answer with no body, on an HTTP/1.1 connection that closes after it.
    fn wrote_last(
        status: StatusCode,
        lines: &[(HeaderName, &'static str)],
        policy: Option<&crate::security::DeferredPolicy>,
    ) -> String {
        let mut headers = HeaderMap::new();
        for (name, value) in lines {
            headers.append(name.clone(), HeaderValue::from_static(value));
        }
        let asked = Asked { head: false, http11: true, keep_alive: false };
        let mut out = Vec::new();
        write(&mut out, status, Version::HTTP_11, &mut headers, Known::Nothing, asked, policy).unwrap();
        String::from_utf8(out).unwrap()
    }

    /// An answer that says `close` itself is not given a second one.
    #[test]
    fn a_closing_answer_says_so_once() {
        for said in [&[][..], &[(header::CONNECTION, "close")], &[(header::CONNECTION, "x-hop, Close")]] {
            let head = wrote_last(StatusCode::OK, said, None);
            assert_eq!(head.to_ascii_lowercase().matches("close").count(), 1, "{said:?}: {head}");
        }
    }

    /// The `500` an interim status becomes has none of the answer's lines, its page's policy among
    /// them.
    #[test]
    fn a_replaced_answer_keeps_no_line() {
        let policy = crate::security::DeferredPolicy::new(b"x-policy: 1\r\n".to_vec(), false);
        assert!(wrote_last(StatusCode::OK, &[], Some(&policy)).contains("\r\nx-policy: 1\r\n"));
        let head = wrote_last(StatusCode::CONTINUE, &[(header::LINK, "</a.css>")], Some(&policy));
        assert!(head.starts_with("HTTP/1.1 500 ") && !head.contains("x-policy") && !head.contains("link"), "{head}");
    }
}
