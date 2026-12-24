//! Pages and patches: what a handler returns and how it reaches each kind of client.

use std::{
    cell::{Cell, RefCell},
    future::Future,
    hash::{Hash, Hasher},
    pin::Pin,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

use crate::body::Body;
use crate::extract::FromRequestParts;
use crate::handler::Request;
use crate::response::IntoResponse;
use crate::response::Response;
use http::header;
use http::request::Parts;
use http::Extensions;
use http::HeaderMap;
use http::HeaderName;
use http::HeaderValue;
use http::StatusCode;
use http::Uri;

use crate::{
    app::{Inbound, Next},
    extract::{Over, Waited},
    security::NonceSlot,
    Error, Result,
};

/// Request header the runtime sets: `nav` for navigations, `action` for form submits, `page` for
/// the whole page it fetches after a write.
pub const MODE_HEADER: HeaderName = HeaderName::from_static("corten");
/// `Prefer` (RFC 7240), the request header in which a runtime that draws a write's own page whole
/// says so with each form submit: `Prefer: corten-draws=whole` ([`DRAWS_WHOLE`]). A write the
/// runtime sent without it (a tab whose runtime predates this, open across a deploy) gets its own
/// page as `<main>`, which such a runtime swaps in; a whole page it would take for an answer it
/// cannot draw (#1370). A server that predates it (a fleet halfway through a deploy) ignores a
/// preference it does not know, as RFC 7240 asks, and reads `corten: action` as it always did.
pub(crate) const PREFER: HeaderName = HeaderName::from_static("prefer");
/// The preference a runtime that draws a write's own page whole sends in [`PREFER`].
pub(crate) const DRAWS_WHOLE: &str = "corten-draws=whole";
pub(crate) const PAGE_HEADER: HeaderName = HeaderName::from_static("corten-page");
pub(crate) const PATCH_HEADER: HeaderName = HeaderName::from_static("corten-patch");
pub(crate) const LOCATION_HEADER: HeaderName = HeaderName::from_static("corten-location");
pub(crate) const SHELL_HEADER: HeaderName = HeaderName::from_static("corten-shell");
/// A navigation's page with a notice: `m=<text>`, form-encoded, and `&d` when the page drew it.
pub(crate) const NOTICE_HEADER: HeaderName = HeaderName::from_static("corten-notice");

/// Responses depend on the mode header and, for [`Mode::Data`], on `Accept`.
pub(crate) const VARY: &str = "corten, accept";
/// The same, for an answer whose locale follows `Accept-Language`.
pub(crate) const VARY_LANGUAGE: &str = "corten, accept, accept-language";
/// The default page line after a shared answer adds the cookie dependency.
pub(crate) const VARY_COOKIE: &str = "corten, accept, cookie";

/// Settles the answer's dependency on `Accept-Language` as it leaves the app, whatever made it: a
/// page, JSON, a redirect, the error page, or a middleware that read messages after `next` or put
/// its own `Vary` on a kept page (which says the language it was kept for, [`crate::kept`]). When
/// something negotiated the request's locale from the header (`asked`, read from
/// [`crate::Signal::asked_language`] before the answer's body is wrapped) and no line of the
/// answer's `Vary` names it (or `*`), it is added ([`add_language`]). A page that read messages
/// before it was made names it on its own line ([`Req::vary`]), which is taken as it is, unscanned.
/// Returns whether the answer has a `Vary`, so the security headers do not look it up again.
///
/// Inlined, so the common answer (a page's own line, or nothing negotiated) costs the lookup the
/// security headers would make anyway and a comparison.
#[inline(always)]
pub(crate) fn vary_on_language(asked: bool, headers: &mut HeaderMap) -> bool {
    match headers.get(header::VARY) {
        None if !asked => false,
        Some(first) if !asked || first.as_bytes() == VARY_LANGUAGE.as_bytes() => true,
        _ => {
            name_language(headers);
            true
        }
    }
}

/// A page route's failure whose answer the mode header and `Accept` chose: Problem Details for a
/// request for data, where a browser gets the error page (or, on a route without it, the failure
/// as made), and what another client gets in its place. Each names them in `Vary`, as the page's
/// own answer does (RFC 9110, 12.5.5; #3532), the 406 [`Req::page`] gives a data client
/// included; a failure every client gets alike (a relayed one, one sent as it is, a body of the
/// handler's that is not plain text) names neither. A `Vary` the failure brought (a screen's own,
/// a handler's) keeps its lines, with the names they lack beside. A redirect's lone `corten`
/// ([`Req::redirect`]'s, as the error page may answer) is replaced by `corten, accept`, the one
/// line a page's own answer has, rather than given a second line.
#[cold]
pub(crate) fn vary_as_the_page(headers: &mut HeaderMap) {
    match headers.entry(header::VARY) {
        header::Entry::Vacant(none) => {
            none.insert(const { HeaderValue::from_static(VARY) });
        }
        header::Entry::Occupied(lines) => merge_existing_vary(lines),
    }
}

#[cold]
fn merge_existing_vary(mut lines: http::header::OccupiedEntry<'_, HeaderValue>) {
    let mut each = lines.iter();
    let alone = matches!((each.next(), each.next()), (Some(only), None) if only.as_bytes() == MODE_VARY.as_bytes());
    if alone {
        lines.insert(const { HeaderValue::from_static(VARY) });
        return;
    }
    let mut named = 0;
    for line in lines.iter() {
        for name in line.as_bytes().split(|&b| b == b',').map(<[u8]>::trim_ascii) {
            if name == b"*" {
                return;
            }
            if name.eq_ignore_ascii_case(b"corten") {
                named |= 1;
            } else if name.eq_ignore_ascii_case(b"accept") {
                named |= 2;
            }
        }
    }
    let missing = match named {
        3 => return,
        0 => const { HeaderValue::from_static(VARY) },
        2 => const { HeaderValue::from_static(MODE_VARY) },
        1 => const { HeaderValue::from_static("accept") },
        _ => unreachable!(),
    };
    lines.append(missing);
}

/// The rest of [`vary_on_language`]: `accept-language` added unless a line names it or `*`.
#[inline(never)]
fn name_language(headers: &mut HeaderMap) {
    let named = headers.get_all(header::VARY).iter().any(|line| {
        line.as_bytes()
            .split(|&b| b == b',')
            .map(<[u8]>::trim_ascii)
            .any(|name| name == b"*" || name.eq_ignore_ascii_case(b"accept-language"))
    });
    if !named {
        add_language(headers);
    }
}

/// Names `accept-language` in a `Vary` none of whose lines does: in the place of a page's own
/// line when it is the only one, as a page that read messages before it was made says it
/// ([`Req::vary`]), else on a line of its own beside the others.
pub(crate) fn add_language(headers: &mut HeaderMap) {
    let mut lines = headers.get_all(header::VARY).iter();
    let own = lines.next().is_some_and(|line| line.as_bytes() == VARY.as_bytes()) && lines.next().is_none();
    if own {
        headers.insert(header::VARY, HeaderValue::from_static(VARY_LANGUAGE));
    } else {
        headers.append(header::VARY, HeaderValue::from_static("accept-language"));
    }
}

/// How the client asked for this response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A normal browser request: first load, reload, or any request without JavaScript; also the
    /// runtime's fetch of the page a write redirects to, whose layout it draws again (`corten:
    /// page`).
    Document,
    /// The runtime is navigating to a page and will swap it into `<main>`.
    Navigation,
    /// The runtime submitted a `<form data-patch>`: it applies a patch's fragments by id, follows a
    /// redirect, and draws a page. A write's own is whole, layout included, when the runtime
    /// prefers it (`Prefer: corten-draws=whole`); otherwise it draws a fragment, as for `GET` and `HEAD`.
    Action,
    /// A client that renders by itself (a native screen, an agent) asked for
    /// `Accept: application/json`. [`Req::screen`] answers with the page's data. A page without
    /// data ([`Req::page`]) answers a `GET` or `HEAD` with the HTML document only when `Accept`
    /// admits `text/html` too, and with `406 Not Acceptable` otherwise; a write still gets its
    /// page, as the write has happened by then.
    Data,
}

impl Mode {
    /// The runtime keeps the page it has for this answer ([`Mode::Navigation`], [`Mode::Action`]):
    /// a navigation's page renders only its title, head tags and `<main>`, a `GET` form's too, and
    /// a patch replaces elements by id, so the layout around `<main>` (the header, a cart's count in
    /// it) stays as the full load drew it. What a write changed there is drawn by the two answers to
    /// a write that are pages: the page it redirects to, which the runtime fetches as a
    /// [`Mode::Document`], and its own page ([`Req::page`] for a method other than `GET` or `HEAD`),
    /// which is whole in document mode or an action with `Prefer: corten-draws=whole`.
    /// A value only the layout shows is a [`crate::LayoutRead`], which Corten
    /// starts for those answers and no others; code that reads such a value itself before the
    /// handler (an [`crate::Ahead`] in an extractor) skips it only for a swap that is no write:
    ///
    /// ```
    /// use corten::{http::{request::Parts, Method}, prelude::*};
    ///
    /// /// A conservative check: an action write may prefer to draw its own page whole.
    /// fn may_draw_the_layout(parts: &Parts) -> bool {
    ///     let mode = Mode::of(&parts.headers);
    ///     !mode.swaps() || (mode == Mode::Action && !matches!(parts.method, Method::GET | Method::HEAD))
    /// }
    /// # let _ = may_draw_the_layout;
    /// ```
    #[inline]
    pub const fn swaps(self) -> bool {
        matches!(self, Mode::Navigation | Mode::Action)
    }

    /// The mode a request's headers ask for, without considering its method. [`Req::mode`]
    /// ignores these headers on CONNECT. Use this header decoder for code that runs before
    /// the handler has its `Req`, an extractor or a [`crate::Middleware`] that starts a read only
    /// a full load needs (see [`crate::Ahead`]). A handler reads `req.mode`.
    pub fn of(headers: &HeaderMap) -> Mode {
        Mode::asked(headers).0
    }

    /// The mode, and whether the runtime sent the request (`corten` is `nav`, `action` or
    /// `page`), in one lookup: a redirect to a place or another site is then named in
    /// `corten-location`, as `fetch` cannot follow one, and the answer is not shared (#1034).
    pub(crate) fn asked(headers: &HeaderMap) -> (Mode, bool) {
        Self::read(headers, false).0 .0
    }

    /// The mode, and whether the runtime sent the request, from the two headers that say so:
    /// `corten`, and the first `Accept` line, which is asked for only where `corten` names no
    /// mode. With them, that `Accept` as text, empty where it was not asked for, not sent or not
    /// text. The rule is written here and nowhere else in the request's path: [`Mode::asked`]
    /// looks the two up and `crate::kept` gives them from its pass over a request's headers, so
    /// a header this function is made to read is an argument each of them has to give. A request
    /// under an API is the one the stages do not pass here: they ask nothing of its mode
    /// ([`RequestPage::read`]), and a handler's [`Req`] there still does. Browsers never put JSON
    /// first for a navigation.
    pub(crate) fn said<'a>(
        runtime: Option<&HeaderValue>,
        accept: impl FnOnce() -> Option<&'a HeaderValue>,
    ) -> ((Mode, bool), &'a str) {
        let runtime = match runtime.map(HeaderValue::as_bytes) {
            Some(b"nav") => Some(Mode::Navigation),
            Some(b"action") => Some(Mode::Action),
            Some(b"page") => Some(Mode::Document),
            _ => None,
        };
        if let Some(mode) = runtime {
            return ((mode, true), "");
        }
        let accept = accept().and_then(|accept| accept.to_str().ok()).unwrap_or("");
        // The first item's media type, without its parameters and the whitespace around it, is
        // JSON: the line starts with it after whitespace, and whitespace then ends the item or
        // starts its parameters. Read so, a line that starts otherwise is not looked at further.
        let json = accept.as_bytes().trim_ascii_start().split_at_checked(crate::api::JSON.len()).is_some_and(|(ty, rest)| {
            (ty == crate::api::JSON.as_bytes() || ty.eq_ignore_ascii_case(crate::api::JSON.as_bytes()))
                && matches!(rest.trim_ascii_start().first(), None | Some(b',' | b';'))
        });
        let mode = if json { Mode::Data } else { Mode::Document };
        ((mode, false), accept)
    }

    /// CONNECT is not a browser fetch: a successful navigation instruction would accept a tunnel.
    /// The selected endpoint stays a tunnel route if middleware changes the method before admission.
    /// For other requests the stages omit the headers under an API, where they format errors as JSON.
    fn for_request(
        method: &http::Method,
        extensions: &Extensions,
        headers: Option<&HeaderMap>,
        check_html: bool,
    ) -> ((Mode, bool), bool) {
        const DOCUMENT: ((Mode, bool), bool) = ((Mode::Document, false), false);
        if *method == http::Method::CONNECT {
            return DOCUMENT;
        }
        // Only the stages of a mounted API omit the headers. The tunnel endpoint is app-scoped.
        let Some(headers) = headers else { return ((Mode::Data, false), false) };
        let asked = Self::read(headers, check_html).0;
        if asked != DOCUMENT && extensions.get::<crate::upgrade::TunnelRoute>().is_some() {
            DOCUMENT
        } else {
            asked
        }
    }

    /// [`Mode::for_request`] for a handler's [`Req`], without the HTML check, with the first
    /// `Accept` line it read and whether more follow, so [`Req::new`] need not look `Accept` up
    /// again to decide whether a data client takes the HTML document.
    #[inline(always)]
    fn for_handler<'a>(
        method: &http::Method,
        extensions: &Extensions,
        headers: &'a HeaderMap,
    ) -> (((Mode, bool), bool), Option<&'a HeaderValue>, bool) {
        const DOCUMENT: ((Mode, bool), bool) = ((Mode::Document, false), false);
        if *method == http::Method::CONNECT {
            return (DOCUMENT, None, false);
        }
        let mut read = Self::read(headers, false);
        if read.0 != DOCUMENT && extensions.get::<crate::upgrade::TunnelRoute>().is_some() {
            read.0 = DOCUMENT;
        }
        read
    }

    /// [`Mode::said`] of the request's two headers, and whether a document was asked for by an
    /// `Accept` that names HTML; with the first `Accept` line it read and whether another follows
    /// ([`Mode::for_handler`]). A directly dispatched kept route can reuse this reading;
    /// after middleware it must decide from the headers its handler actually receives.
    fn read(headers: &HeaderMap, check_html: bool) -> (((Mode, bool), bool), Option<&HeaderValue>, bool) {
        // A short request often names neither field. Check the names once in that
        // case, and leave the first-line rule to the usual lookups otherwise.
        // `Accept` is looked up only when `corten` names no mode, as `Mode::said` asks for it.
        let (mut accept, mut more) = (None, false);
        let (asked, accept_text) = if headers.keys_len() <= crate::response::COMPACT_HEADERS
            && !headers.keys().any(|name| name == header::ACCEPT || name == MODE_HEADER)
        {
            Mode::said(None, || None)
        } else {
            Mode::said(headers.get(MODE_HEADER), || {
                let mut accepts = headers.get_all(header::ACCEPT).iter();
                accept = accepts.next();
                more = accepts.next().is_some();
                accept
            })
        };
        // A browser's navigation names HTML first, so the start is looked at before the line is
        // searched: `str::contains` prepares a search made for long text before it looks.
        let html = || accept_text.starts_with("text/html") || accept_text.contains("text/html");
        ((asked, check_html && !asked.1 && asked.0 == Mode::Document && html()), accept, more)
    }
}

#[inline]
fn accept(headers: &HeaderMap) -> &str {
    headers.get(header::ACCEPT).and_then(|v| v.to_str().ok()).unwrap_or("")
}

/// Whether `Accept` gives the page's `text/html; charset=utf-8` a weight above zero (RFC 9110
/// 12.5.1): the most specific range that matches it decides, `text/html` over `text/*` over
/// `*/*`, each with a matching `charset=utf-8` over without, and of equally specific ones the
/// highest weight. A range with a parameter the page does not have (`level=1`, another charset)
/// or one that does not parse does not match it, and an item whose weight does not parse is skipped. Read only for a data client's `GET` or `HEAD` ([`Req::page`]), whose `Accept` starts
/// with `application/json`, so there is a field to read.
#[inline(always)]
fn admits_html<'a>(first: Option<&'a HeaderValue>, rest: impl Iterator<Item = &'a HeaderValue>) -> bool {
    use crate::http::{list_items, weight};
    // (specificity, weight) of the best match so far.
    let mut best = (0u8, 0u16);
    for value in first.into_iter().chain(rest) {
        let bytes = value.as_bytes();
        // Only `text/html`, `text/*` or `*/*` can match, so a line with no `*` and no `text/`
        // (a data client's usual `application/json`) names nothing here and is not parsed.
        if !may_name_html(bytes) {
            continue;
        }
        for range in list_items(bytes) {
            let item = &bytes[range];
            let (name, params) = match item.iter().position(|&b| b == b';') {
                Some(at) => (&item[..at], Some(&item[at + 1..])),
                None => (item, None),
            };
            let name = name.trim_ascii();
            let range = if name.eq_ignore_ascii_case(b"text/html") {
                3
            } else if name.eq_ignore_ascii_case(b"text/*") {
                2
            } else if name == b"*/*" {
                1
            } else {
                continue;
            };
            let Some(matched) = params.map_or(Some(0), html_parameters) else { continue };
            let specific = range * 2 + matched;
            let Some(weight) = params.map_or(Some(1000), weight) else { continue };
            if specific > best.0 || (specific == best.0 && weight > best.1) {
                best = (specific, weight);
            }
        }
    }
    best.1 > 0
}

/// Whether an `Accept` line holds a `*` or `text/` (in any case), which every range that can
/// match the page has: a cheap look before [`admits_html`] parses the line.
fn may_name_html(mut bytes: &[u8]) -> bool {
    while let Some(at) = memchr::memchr3(b'*', b't', b'T', bytes) {
        if bytes[at] == b'*' || bytes.get(at..at + 5).is_some_and(|text| text.eq_ignore_ascii_case(b"text/")) {
            return true;
        }
        bytes = &bytes[at + 1..];
    }
    false
}

/// Whether a media range's parameters (those before its weight) all hold for the page's
/// `text/html; charset=utf-8`: `Some(1)` when they name `charset=utf-8`, `Some(0)` when there
/// are none, `None` when one names anything else or does not parse (RFC 9110 5.6.6: no whitespace
/// around `=`; an empty parameter, as in `text/html;`, is allowed and names nothing).
fn html_parameters(params: &[u8]) -> Option<u8> {
    fn ows(bytes: &[u8]) -> &[u8] {
        let at = bytes.iter().position(|&b| !matches!(b, b' ' | b'\t')).unwrap_or(bytes.len());
        &bytes[at..]
    }
    let mut matched = 0;
    let mut rest = ows(params);
    loop {
        // An empty parameter (`;;`, a trailing `;`) names nothing.
        if let [b';', tail @ ..] = rest {
            rest = ows(tail);
            continue;
        }
        if rest.is_empty() {
            return Some(matched);
        }
        let eq = rest.iter().position(|&b| matches!(b, b'=' | b';' | b' ' | b'\t'))?;
        let name = &rest[..eq];
        if rest[eq] != b'=' || name.is_empty() {
            return None;
        }
        if name.eq_ignore_ascii_case(b"q") {
            return Some(matched);
        }
        rest = &rest[eq + 1..];
        let mut value = Vec::new();
        if let [b'"', tail @ ..] = rest {
            let mut bytes = tail.iter().enumerate();
            let end = loop {
                match bytes.next()? {
                    (at, b'"') => break at + 1,
                    (_, b'\\') => value.push(*bytes.next()?.1),
                    (_, &byte) => value.push(byte),
                }
            };
            rest = &tail[end..];
        } else {
            let end = rest.iter().position(|&b| matches!(b, b';' | b' ' | b'\t')).unwrap_or(rest.len());
            value.extend_from_slice(&rest[..end]);
            rest = &rest[end..];
        }
        if !name.eq_ignore_ascii_case(b"charset") || !value.eq_ignore_ascii_case(b"utf-8") {
            return None;
        }
        matched = 1;
        // A parameter ends at `;` or the range's end, with only whitespace before either.
        rest = ows(rest);
        match rest {
            [] => return Some(matched),
            [b';', ..] => {}
            _ => return None,
        }
    }
}

/// A page without data, asked for by a data client that does not accept HTML ([`Req::page`]):
/// its failure in the client's form, at its status, or `406 Not Acceptable` in place of any other.
#[cold]
#[inline(never)]
fn no_document(status: StatusCode) -> Error {
    if status.is_client_error() || status.is_server_error() {
        Error::status(status)
    } else {
        Error::corten("this page has no data: its address answers with HTML only, so ask with an Accept that admits text/html")
            .with_status(StatusCode::NOT_ACCEPTABLE)
    }
}

/// A write the runtime sent (`mode`, `method`) that answers its own page whole: one whose runtime
/// says it draws one ([`PREFER`]). Looked up only for such a write.
#[inline]
fn own_page_whole(mode: Mode, method: &http::Method, headers: &HeaderMap) -> bool {
    mode == Mode::Action && !matches!(*method, http::Method::GET | http::Method::HEAD) && prefers_whole(headers)
}

/// Whether the request prefers `corten-draws=whole` (RFC 7240, 2): its first `corten-draws`
/// preference across every `Prefer` line, named case aside, its value as written (a token, or a
/// quoted string without an escape), its parameters aside. Any other value, or none, is `<main>`,
/// which every runtime draws.
pub(crate) fn prefers_whole(headers: &HeaderMap) -> bool {
    for line in headers.get_all(PREFER) {
        // The line the runtime sends, read without taking it apart: nothing before it in the
        // request named `corten-draws`, and it names nothing else.
        if line.as_bytes() == DRAWS_WHOLE.as_bytes() {
            return true;
        }
        for preference in crate::cache::split_unquoted(line.as_bytes(), b',') {
            let named = crate::cache::split_unquoted(preference, b';').next().unwrap_or_default();
            let (name, value) = match named.iter().position(|&b| b == b'=') {
                Some(at) => (&named[..at], &named[at + 1..]),
                None => (named, &b""[..]),
            };
            if !name.trim_ascii().eq_ignore_ascii_case(b"corten-draws") {
                continue;
            }
            let value = value.trim_ascii();
            let value = value.strip_prefix(b"\"").and_then(|v| v.strip_suffix(b"\"")).unwrap_or(value);
            return value == b"whole";
        }
    }
    false
}

/// A debug build's error about the app's own code (a component the app does not serve, a hint no
/// control names, a `Refresh` header, a layout read the route says it gives and the page did not,
/// a page whose answer type is not a page), made by [`unserved`]: its answer is marked
/// [`KeepsDetail`].
#[derive(Debug)]
pub(crate) struct Unserved(String);

impl std::fmt::Display for Unserved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unserved {}

/// Marks a debug build's failed answer whose message describes the app's code, not the request, so
/// the error page's [`Failure`] keeps it outside `corten dev` (where every other detail is only
/// logged). A release build never sets it.
#[derive(Clone, Copy)]
pub(crate) struct KeepsDetail;

/// Why a failed response failed, when its status and body do not say: set by the stage that
/// answered it, read when the error page is chosen.
#[derive(Clone, Copy)]
pub(crate) enum Cause {
    Panicked,
    TimedOut,
    Refused,
    Unidentified,
    /// The router's `501`: no route in the app has the method.
    UnknownMethod,
}

/// The request's credentials, `Cookie` and `Authorization`: read once, for the cache rules and for
/// the error page's caller. Values already in the request, shared, not copied.
#[derive(Default)]
pub(crate) struct Credentials {
    pub cookie: Option<HeaderValue>,
    pub authorization: Option<HeaderValue>,
}

/// Saved before dispatch for the panic/deadline log, error page and dev cache warning.
pub(crate) struct RequestTarget {
    method: http::Method,
    pub uri: Uri,
}

impl RequestTarget {
    pub(crate) fn of(req: &Request) -> Self {
        Self { method: req.method().clone(), uri: req.uri().clone() }
    }

    /// [`Self::of`] for a request whose handler reads nothing of its URI: the URI is moved here
    /// rather than copied, and the request keeps `/`. A planned read's
    /// ([`crate::app::PlannedRead::run`]), whose handler reads only the route the router matched
    /// ([`crate::router::MatchedPath`], which holds the path it matched). A copy would add a
    /// count on the request's bytes, an atomic write and another when it is dropped.
    pub(crate) fn taken(req: &mut Request) -> Self {
        Self { method: req.method().clone(), uri: std::mem::take(req.uri_mut()) }
    }
}

/// What the stages know about the page before dispatch. A handler or its extractors see the
/// actual, possibly changed request, not this snapshot.
pub(crate) struct RequestPage {
    /// The request's mode where it is under no API. Under one a non-CONNECT request is
    /// `(Mode::Data, false)` and `accepts_html` is `false` whatever it said ([`RequestPage::read`]), so a stage
    /// that reads either for a request under an API reads the request's headers instead.
    pub mode: (Mode, bool),
    pub accepts_html: bool,
    pub credentials: Credentials,
    pub target: RequestTarget,
    pub nonce: Option<NonceSlot>,
    #[cfg(debug_assertions)]
    pub form_check: Option<crate::security::FormCheck>,
}

impl RequestPage {
    /// A page has a nonce slot; under an API the stages ask nothing of the mode
    /// (every failure there is JSON, no answer a document the runtime swaps in, and a handler's
    /// `Req` reads the request itself), so neither header is looked up and the mode is set to a
    /// data client's (except on CONNECT), whatever the headers said.
    pub(crate) fn read(req: &Request, nonce: Option<NonceSlot>) -> Self {
        let (mode, accepts_html) = Mode::for_request(req.method(), req.extensions(), nonce.as_ref().map(|_| req.headers()), true);
        RequestPage {
            mode,
            accepts_html,
            credentials: Credentials::default(),
            target: RequestTarget::of(req),
            nonce,
            #[cfg(debug_assertions)]
            form_check: None,
        }
    }

    pub(crate) fn refusal_wants_html(&self, headers: &HeaderMap) -> bool {
        let (mode, fetched) = self.mode;
        // Unlike an ordinary failure, a refused whole-page fetch needs to ask for HTML.
        mode.swaps() || self.accepts_html || (fetched && accept(headers).contains("text/html"))
    }
}

/// What every request shares, without what only pages read.
#[derive(Default)]
pub(crate) struct Shared {
    #[cfg(feature = "zones")]
    pub zoned_dates: bool,
    pub https_only: bool,
    pub dev: bool,
    pub locales: Option<&'static [&'static str]>,
    pub client_zone: bool,
    pub proxies: Vec<crate::client::Network>,
    pub allowed_origins: Vec<String>,
    pub scopes: Option<Arc<crate::app::Scopes>>,
    pub pages: Box<[(&'static str, bool)]>,
    pub not_pages: crate::app::NotPages,
    pub finishing: Arc<crate::task::Finishing>,
    pub layout_reads: [(); 0],
    pub kept: Option<crate::kept::Answers>,
    pub untimed: Box<[String]>,
    pub text_after: Box<[&'static str]>,
}

impl Shared {
    pub(crate) fn new() -> Self {
        Shared::default()
    }
}

/// The hash [`path_key`] writes: of the path with its escapes decoded, an escaped `/` kept.
pub(crate) fn path_hash(bytes: &[u8]) -> u64 {
    let (mut hash, mut i) = (crate::fnv::OFFSET, 0);
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        let byte = match (bytes[i], bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex)) {
            // An escaped `/` stays escaped: `/a%2Fb` is one segment, not the page `/a/b`.
            (b'%', Some(hi), Some(lo)) if hi * 16 + lo != u32::from(b'/') => {
                i += 2;
                (hi * 16 + lo) as u8
            }
            // In one case of its digits, so `%2f` and `%2F` are one segment's.
            (b'f', ..) if i >= 2 && bytes[i - 2] == b'%' && bytes[i - 1] == b'2' => b'F',
            (byte, ..) => byte,
        };
        hash = crate::fnv::extend(hash, &[byte]);
        i += 1;
    }
    hash
}

/// What a redirect varies on: its answer is `corten-location` or a redirect by the `corten`
/// header, so a cache (the browser's too, which `fetch` reads) keeps one for each value.
const MODE_VARY: &str = "corten";

/// A failure a route of Corten's own answers as it is, not as the error page or JSON:
/// `/favicon.ico`'s 404 when the app has no icon, which no person reads and which must start no
/// layout read (#1056), and a static file's 416, whose `Content-Range` the page would drop (#1133).
#[derive(Clone, Copy)]
pub(crate) struct AsIs;

/// Middleware the app installs: a failed request (an [`Error`] from a handler, or an empty error
/// response such as the router's 404 for an unknown URL or 405 for a wrong method) renders the error
/// page in the request's mode, and the PWA's offline path gets Corten's offline page when the app
/// has no route for it. A [`Mode::Data`] request, every request on an `api` route and every
/// failure of a JSON route ([`crate::JsonResult`]) gets the failure as JSON instead
/// ([`crate::api`]). A request a [`crate::Caller`] sent to sign in is redirected there.
/// `errors` is false for a route that says `without(error_pages)`, outside an API: its answer,
/// a failure too, goes out as its handler made it, with the floor's `500` for a panic.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_errors<'s, 'n, 'g, 'm, 'r, 'p, S: crate::app::Steps, const PLANNED: bool>(
    shared: &'s Arc<Shared>,
    pending: Inbound<'r>,
    next: Next<'n, S>,
    deadline: Option<std::time::Duration>,
    signal: &'g crate::Signal,
    api: Option<&'m crate::api::Mount>,
    page: &'p mut RequestPage,
    said: crate::stage::Words,
) -> impl Future<Output = Response> + Send + use<'s, 'n, 'g, 'm, 'r, 'p, S, PLANNED> {
    errors_rendered::<S, PLANNED>(shared, pending, next, deadline, signal, api, page, said)
}

/// A failure on a route without the error page (`without(error_pages)`) goes out as it was made,
/// but not empty: one with no body (the router's `501` for a method no route has, a bare status)
/// says its status in plain text, as an `Error` does without the page. A relayed one, or one sent
/// as it is, is left alone. One a request for data gets as Problem Details instead (an `Error`'s,
/// plain text or empty, [`crate::api::render_json_failure`]) names the headers that chose between
/// the two ([`vary_as_the_page`]).
#[cold]
fn without_the_page(mut res: Response) -> Response {
    let made = res.extensions().get::<crate::answer::Relayed>().is_none() && res.extensions().get::<AsIs>().is_none();
    if !made {
        return res;
    }
    let empty = res.body().is_known_empty();
    if empty {
        let reason = res.status().canonical_reason().unwrap_or("Error");
        res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(crate::response::TEXT));
        res.headers_mut().remove(header::CONTENT_LENGTH);
        *res.body_mut() = Body::from(reason);
    }
    if empty || res.extensions().get::<crate::Failed>().is_some() || crate::api::plain_failure(&res).is_some() {
        vary_as_the_page(res.headers_mut());
    }
    res
}

// Like the enclosing security future, keep a single caller per specialization for inlining.
#[allow(clippy::too_many_arguments)]
async fn errors_rendered<S: crate::app::Steps, const PLANNED: bool>(
    shared: &Arc<Shared>,
    pending: Inbound<'_>,
    next: Next<'_, S>,
    deadline: Option<std::time::Duration>,
    signal: &crate::Signal,
    api: Option<&crate::api::Mount>,
    page: &mut RequestPage,
    said: crate::stage::Words,
) -> Response {
    // `said` is a parameter, so this future holds it across its awaits: one byte, in padding the
    // future had before the words. `without(error_pages)` is read from it where it is used, so
    // nothing worked out from it is held as well.
    use crate::stage::Words;
    let (mode, _) = page.mode;
    let dispatch = |pending| within_deadline::<S, PLANNED>(pending, next, deadline);
    let res = run(pending, dispatch, deadline, Some(signal), &page.target).await;
    let status = res.status();
    if !(status.is_client_error() || status.is_server_error()) {
        return res;
    }
    // Without the page layer there is no HTML error page: every failure outside a route that says
    // `error_pages` is Problem Details, as one of a request for data is.
    let answered = res.extensions().get::<crate::answer::Answered>().is_some();
    if said.has(Words::ERROR_PAGES) && api.is_none() && mode != Mode::Data && !answered {
        return without_the_page(res);
    }
    crate::api::render_json_failure(res, shared.dev, api.and_then(|mount| mount.errors.as_ref()), api.is_none() && !answered)
}

/// The handler's response, its deadline failure or, if it panics, a 500 whose message only
/// `corten dev` shows.
pub(crate) async fn run<'r, F: Future<Output = Result<Response, Late>>>(
    pending: Inbound<'r>,
    dispatch: impl FnOnce(Inbound<'r>) -> F,
    deadline: Option<std::time::Duration>,
    signal: Option<&crate::Signal>,
    target: &RequestTarget,
) -> Response {
    use std::{panic::AssertUnwindSafe, pin::pin, task::Poll};
    let RequestTarget { method, uri } = target;
    // Both dispatchers only construct a future here. Polling it, including taking the request
    // and answering a timeout, stays inside the panic catch.
    let mut fut = pin!(dispatch(pending));
    let outcome = std::future::poll_fn(|cx| {
        match std::panic::catch_unwind(AssertUnwindSafe(|| {
            fut.as_mut()
                .poll(cx)
                .map(|result| result.unwrap_or_else(|late| deadline_failure(late, deadline, signal, (method, uri))))
        })) {
            Ok(Poll::Ready(res)) => Poll::Ready(Ok(res)),
            Ok(Poll::Pending) => Poll::Pending,
            Err(panic) => Poll::Ready(Err(panic)),
        }
    })
    .await;
    match outcome {
        Ok(res) => res,
        Err(panic) => {
            let message = panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a panic with no message".to_string());
            tracing::error!("corten: {method} {} panicked: {message}", uri.path());
            let mut res = Error::corten(format!("the handler panicked: {message}")).into_response();
            res.extensions_mut().insert(Cause::Panicked);
            res
        }
    }
}

fn deadline_failure(
    Late(waited): Late,
    deadline: Option<std::time::Duration>,
    signal: Option<&crate::Signal>,
    (method, uri): (&http::Method, &Uri),
) -> Response {
    if let Some(signal) = signal {
        signal.abort(crate::Abort::Deadline);
    }
    match waited {
        // The handler was waiting for the client to send the rest of the body: the request had
        // not arrived whole in time, which is the client's 408 (a stalled upload with the
        // defaults, whose idle time is longer than the deadline), not the server's 503. Still
        // warned of, as the 503 is: a large upload still being sent says the deadline is short.
        Waited::Body => {
            let limit = deadline.expect("timed out");
            tracing::warn!("corten: {method} {} passed its {limit:?} deadline waiting for the request's body", uri.path());
            Error::corten("the request's body did not arrive in time").with_status(StatusCode::REQUEST_TIMEOUT).into_response()
        }
        // A body over its limit, read past so the client reads the 413: still the 413.
        Waited::PastLimit(over) => {
            // Corten's own errors ([`Error::corten`]).
            match over {
                Over::Body(limit) => Error::from(crate::extract::BodyError::TooLarge { limit }),
                Over::Upload(limit) => Error::from(crate::form::UploadError::TooLarge { limit }),
            }
            .into_response()
        }
        // Still held after its last poll: its kept answer could not be given.
        Waited::Nothing | Waited::Held => {
            let limit = deadline.expect("timed out");
            tracing::warn!("corten: {method} {} passed its {limit:?} deadline", uri.path());
            let mut res = crate::cache::unshared(StatusCode::SERVICE_UNAVAILABLE.into_response());
            res.extensions_mut().insert(Cause::TimedOut);
            res
        }
    }
}

/// Dispatch the ordinary request with only the state its deadline can need: its answer, or
/// [`Late`] once it has waited `deadline`. The timer starts the first time the dispatch is not
/// ready, so a handler that answers at once (a page rendered from memory) never registers one:
/// about 600 ns a request measured with `tokio::time::timeout`. It is the connection's where the
/// connection keeps one ([`crate::deadline`]). With a deadline, each poll starts with no wait for
/// the body marked, so the mark read when the timer fires is that poll's; without one the dispatch
/// is polled as it is. A dispatch that waited for a handler with a kept answer behind it when the
/// timer fired is polled once more, which gives that answer ([`crate::extract::LastPoll`]): the time
/// a middleware waited before the handler counts, as it does for every other request.
macro_rules! until_deadline {
    ($dispatch:expr, $deadline:expr) => {{
        use std::{pin::pin, task::Poll};
        let mut fut = pin!($dispatch);
        let mut timer = pin!(crate::deadline::Timer::Unset);
        std::future::poll_fn(|cx| {
            let Some(limit) = $deadline else { return fut.as_mut().poll(cx).map(Ok) };
            // The mark at timeout belongs to this poll. A ready answer never registers a timer.
            crate::extract::forget_wait();
            if let Poll::Ready(out) = fut.as_mut().poll(cx) {
                return Poll::Ready(Ok(out));
            }
            match waited_until(timer.as_mut(), limit, cx) {
                Poll::Ready(Err(Late(Waited::Held))) => Poll::Ready(last_poll(fut.as_mut(), cx)),
                waited => waited,
            }
        })
        .await
    }};
}

/// Polls a dispatch whose deadline passed while it waited for a handler with a kept answer behind
/// it, once more, for that answer. Out of line, so [`until_deadline`] is as it was for every other
/// request.
#[cold]
#[inline(never)]
fn last_poll<F: Future>(fut: std::pin::Pin<&mut F>, cx: &mut std::task::Context<'_>) -> Result<F::Output, Late> {
    let _last = crate::extract::LastPoll::begin();
    crate::extract::forget_wait();
    match fut.poll(cx) {
        std::task::Poll::Ready(out) => Ok(out),
        std::task::Poll::Pending => Err(Late(crate::extract::waited())),
    }
}

async fn within_deadline<S: crate::app::Steps, const PLANNED: bool>(
    pending: Inbound<'_>,
    next: Next<'_, S>,
    deadline: Option<std::time::Duration>,
) -> Result<Response, Late> {
    until_deadline!(next.run(pending.take()), deadline)
}

pub(crate) async fn within<F: Future<Output = Response>>(
    dispatch: impl FnOnce() -> F,
    deadline: Option<std::time::Duration>,
) -> Result<Response, Late> {
    until_deadline!(dispatch(), deadline)
}

/// The deadline expired, and what the future's last poll waited for of the request body
/// ([`crate::extract::Arriving`]).
pub(crate) struct Late(Waited);

#[inline]
fn waited_until<T>(
    timer: std::pin::Pin<&mut crate::deadline::Timer>,
    limit: std::time::Duration,
    cx: &mut std::task::Context<'_>,
) -> std::task::Poll<Result<T, Late>> {
    timer.poll(limit, cx).map(|()| Err(Late(crate::extract::waited())))
}

/// An HTML answer, which varies as `vary` says: [`VARY`] for a patch, [`Req::vary`] for a page.
pub(crate) fn html_response(status: StatusCode, body: String, kind: Option<HeaderName>, vary: HeaderValue) -> Response {
    let mut res = Response::new(Body::from(body));
    *res.status_mut() = status;
    let headers = res.headers_mut();
    // Room for the headers `App` adds too, so the map is allocated once: with HSTS a compressed
    // page holds 13 (its `ETag` included), which a map of 12 would grow for, an app error page 13
    // and the default error page 12. 13 makes 24 slots, which hold a header of the app's own too.
    // Measured when each held one more, the `Content-Length` the server now writes: fewer
    // instructions than 12 in every case, the ranges apart.
    *headers = HeaderMap::with_capacity(13);
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    headers.insert(header::VARY, vary);
    if let Some(kind) = kind {
        headers.insert(kind, HeaderValue::from_static("1"));
    }
    res
}
