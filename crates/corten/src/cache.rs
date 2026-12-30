//! HTTP caching of what the app renders.
//!
//! Static files and the runtime are content-addressed and cached forever ([`crate::assets`]).
//! Every other response [`crate::App`] serves that does not say otherwise gets
//! `Cache-Control: private, no-cache`: the browser may keep it but asks the server before reusing
//! it, and no shared cache (a CDN, a proxy) stores it, since a page may carry the signed-in
//! user's data.
//!
//! A route whose answer is the same for everyone says so in its type, [`crate::Public`], whose
//! handler cannot read who is asking (that does not compile), and one that nothing may keep, a
//! statement or a one-time code, says [`crate::NoStore`] (or `no_store` on its route, in a routes
//! module, or `no_store(post)` for only some of its methods):
//!
//! ```ignore
//! async fn home(req: Req) -> Public<HtmlResult> {
//!     Public::new(Duration::from_secs(60), req.page(html! { <Layout req={&req} title="Home">{view}</Layout> }))
//! }
//! ```
//!
//! `App` lets shared caches keep it only when nothing about the request could make it differ
//! between users:
//!
//! - when the request carried credentials (`Cookie`, other than the time zone of
//!   [`crate::App::client_zone`], or `Authorization`), or anything read a
//!   [`crate::Caller`] for it (an API key in a header of the app's own included), the response is
//!   `private, no-cache`;
//! - when it is not the full document (a client navigation, a form answer, a data client's JSON
//!   from the same URL as the page), or is the document as the runtime fetches it after a write
//!   (`corten: page`, whose redirect to a place differs), only the browser keeps it (`private`,
//!   same lifetime), so a cache that ignores `Vary` cannot hand one form to another client. An
//!   [`crate::App::api`] route has one form only, so it may be shared;
//! - a response that keeps a lifetime also varies on `cookie`: after the user signs in or out,
//!   the browser fetches the page again instead of reusing the other one.
//!
//! Some things are never shared, whoever set the header (`Public`, or a `Cache-Control` written by
//! hand, by a middleware or on an [`crate::HtmlResponse`]): a response that sets a cookie, HTML
//! with this request's CSP nonce (`req.nonce()` in the layout, or a handler that takes
//! [`crate::security::Nonce`]), a page that draws a form's new submit key
//! ([`crate::SubmitKey::field`]: each visitor needs a key of their own), and an answer to a request
//! whose handler or middleware read a [`crate::Caller`]. They get `private, no-cache`, and
//! `corten dev` logs the first three. Such an answer, and a `Public` answer to a request with
//! credentials, is personal: whatever its `Cache-Control` says (none, `private`, `no-store`), it
//! also loses the caching headers a CDN reads first, by name (such as `CDN-Cache-Control`
//! and `Surrogate-Control`), and a `no-store` on it goes out
//! `private, no-store`, for a CDN that ignores a bare one. A `NoStore` answer says
//! `private, no-store` itself, and goes out so whatever a middleware made of its header since (the
//! error page that replaces a failure it returns too); it and a `Public` one sent as the browser's
//! alone (below, `private, no-store` where its header names `no-store`) lose those headers as
//! well, and so does the error page for a failure no handler answered (a request refused before
//! the handler ran, a panic, the deadline, the router's own `404`, `405` or `501`), which is
//! private whatever it said, as is such a refusal in any other form it goes out in (a redirect, a
//! relayed failure, a sign-in, the failure as it is or as JSON), and a [`crate::Refused`] in every
//! form, whoever returned it. A [`crate::live`] stream's fragments are text rendered after its
//! headers went out, so they carry no such mark.
//!
//! The app is the first shared cache of its own `Public` pages, JSON, text and files: the whole document
//! or body one made for a request without credentials is kept for its shared lifetime, and past it as
//! its stale directives say, and given again in the handler's place
//! ([`crate::App::kept_answers`], `docs/design.md#choice-kept-pages`), and goes out through
//! the same checks as the handler's own answer.
//!
//! A cache adds the headers of a `304` to the copy its tag names, so the tag Corten makes says whether
//! a shared cache may hold the answer (`docs/design.md#choice-tag-says-who-holds-it`): one
//! visitor's answer and everyone's never have the same one. An answer a cache joins to its copy
//! without such a tag (a `304`, a `206`, a `HEAD`'s) sets no cookie where a shared cache may hold it.
//!
//! A `Public` handler cannot read a cookie or a header through an extractor of the app's own unless
//! the app marks it [`crate::answer::Anonymous`]. A `Cache-Control` written by hand is the app's
//! own choice apart from the rules above, and one that says `private` or `no-store` on a failure
//! holds for the error page in its place. A cache in front must key on `Vary` (`corten`, `accept`,
//! `accept-encoding`, `cookie` on an answer to a request without one, and `accept-language` with
//! [`crate::App::messages`] unless the handler took the locale from the URL,
//! [`crate::Req::set_locale`]); the deploy guide names the setting for nginx, Cloudflare and CloudFront.

use std::{borrow::Cow, time::Duration};

use crate::body::Body;
use crate::response::IntoResponseParts;
use crate::response::Response;
use crate::response::ResponseParts;
use http::header;
use http::HeaderMap;
use http::HeaderValue;
use http::StatusCode;

/// What caches may do with a response, as [`crate::Public`] and [`crate::NoStore`] set it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cache {
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// `shared` is `s-maxage` (a shared cache's own lifetime) when it is not `max_age`;
    /// `stale` is `stale-while-revalidate` and `if_error` `stale-if-error`, each left out at 0.
    Public {
        max_age: u64,
        shared: Option<u64>,
        stale: u64,
        if_error: u64,
    },
    NoStore,
    /// At a URL that names its content: a year, and the browser does not ask again.
    Immutable,
}

impl Cache {
    /// Any cache may keep the response for `max_age` (whole seconds) and give it to anyone, when
    /// nothing about the request makes it personal.
    pub(crate) fn public(max_age: Duration) -> Self {
        Cache { kind: Kind::Public { max_age: max_age.as_secs(), shared: None, stale: 0, if_error: 0 } }
    }

    /// A shared cache (a CDN, a proxy) keeps the response for `shared` instead (`s-maxage`), while
    /// the browser keeps `max_age`.
    pub(crate) fn shared(self, shared: Duration) -> Self {
        match self.kind {
            Kind::Public { max_age, stale, if_error, .. } => {
                Cache { kind: Kind::Public { max_age, shared: Some(shared.as_secs()), stale, if_error } }
            }
            Kind::NoStore | Kind::Immutable => self,
        }
    }

    /// After `max_age`, a cache may still serve the response for up to `stale` while it fetches
    /// a fresh one in the background.
    pub(crate) fn stale_while_revalidate(self, stale: Duration) -> Self {
        match self.kind {
            Kind::Public { max_age, shared, if_error, .. } => {
                Cache { kind: Kind::Public { max_age, shared, stale: stale.as_secs(), if_error } }
            }
            Kind::NoStore | Kind::Immutable => self,
        }
    }

    /// After `max_age`, a cache that cannot get a fresh answer (the server is down, or answers
    /// 500, 502, 503 or 504) may serve the response for up to `if_error` instead (RFC 5861).
    pub(crate) fn stale_if_error(self, if_error: Duration) -> Self {
        match self.kind {
            Kind::Public { max_age, shared, stale, .. } => {
                Cache { kind: Kind::Public { max_age, shared, stale, if_error: if_error.as_secs() } }
            }
            Kind::NoStore | Kind::Immutable => self,
        }
    }

    /// Nothing keeps the response, not even the browser's own cache (a statement, a one-time
    /// code). What its back/forward cache does with such a page: [`crate::NoStore`].
    pub(crate) fn no_store() -> Self {
        Cache { kind: Kind::NoStore }
    }

    /// At a URL that names its content, so the answer there never changes: any cache keeps it
    /// for a year, whatever cookies the request carried.
    pub(crate) fn immutable() -> Self {
        Cache { kind: Kind::Immutable }
    }

    /// The mark of an answer with this: for how long a shared cache may keep it (`s-maxage` where
    /// it has one, else `max-age`, RFC 9111 section 4.2.1), 0 for one nothing keeps or that its URL
    /// names, and for how long after that it may give it stale. With `s-maxage` that is never: it
    /// says what `proxy-revalidate` does (sections 5.2.2.10 and 4.2.4).
    fn typed(self) -> Typed {
        let (lifetime, stale, if_error) = match self.kind {
            Kind::Public { shared: Some(shared), .. } => (shared, 0, 0),
            Kind::Public { max_age, shared: None, stale, if_error } => (max_age, stale, if_error),
            Kind::NoStore | Kind::Immutable => (0, 0, 0),
        };
        let seconds = |said: u64| u32::try_from(said).unwrap_or(u32::MAX);
        Typed {
            named: self.kind == Kind::Immutable,
            no_store: self.kind == Kind::NoStore,
            lifetime: seconds(lifetime),
            stale: seconds(stale),
            if_error: seconds(if_error),
        }
    }

    fn header(self) -> HeaderValue {
        let (max_age, shared, stale, if_error) = match self.kind {
            Kind::Public { max_age, shared, stale, if_error } => (max_age, shared, stale, if_error),
            // `private` too: some CDNs keep an answer that says only `no-store`.
            Kind::NoStore => return PRIVATE_NO_STORE,
            Kind::Immutable => return crate::assets::IMMUTABLE,
        };
        // Written here and copied into a value of its own length: one allocation, where a vector
        // with room is two (its bytes, and what shares them), and a kept answer holds the room
        // for as long as it is kept (docs/design.md#choice-kept-pages).
        let mut text = [0; LONGEST];
        let mut at = 0;
        let mut push = |name: &str, n: u64| {
            for part in [name.as_bytes(), crate::ascii::digits(n, &mut [0; 20])] {
                text[at..at + part.len()].copy_from_slice(part);
                at += part.len();
            }
        };
        push("public, max-age=", max_age);
        if let Some(shared) = shared {
            push(", s-maxage=", shared);
        }
        if stale > 0 {
            push(", stale-while-revalidate=", stale);
        }
        if if_error > 0 {
            push(", stale-if-error=", if_error);
        }
        HeaderValue::from_bytes(&text[..at]).expect("digits are a valid header")
    }
}

/// The longest `Cache-Control` a [`Cache`] writes: each of its four names with a number of
/// twenty digits, the most a `u64` has.
const LONGEST: usize = "public, max-age=, s-maxage=, stale-while-revalidate=, stale-if-error=".len() + 4 * 20;

impl Cache {
    fn write_header(self, headers: &mut HeaderMap) {
        if self.kind == Kind::NoStore {
            restrict(headers, PRIVATE_NEVER);
        } else {
            headers.insert(header::CACHE_CONTROL, self.header());
        }
    }

    /// Sets the response's `Cache-Control` to this, as [`settle`] reads it.
    pub(crate) fn apply(self, res: &mut Response) {
        self.write_header(res.headers_mut());
        res.extensions_mut().insert(self.typed());
    }
}

impl IntoResponseParts for Cache {
    type Error = std::convert::Infallible;

    fn into_response_parts(self, mut res: ResponseParts) -> Result<ResponseParts, Self::Error> {
        self.write_header(res.headers_mut());
        res.extensions_mut().insert(Typed { named: false, ..self.typed() });
        Ok(res)
    }
}

/// Marks a `Cache-Control` that came from [`Cache`], which [`settle`] checks against the request.
/// One extension, not two, since each costs a lookup.
#[derive(Clone, Copy)]
pub(crate) struct Typed {
    /// A [`Cache::immutable`] answer: its URL names it, so the request's cookies do not change it.
    named: bool,
    /// A [`Cache::no_store`] answer: no cache, and so no CDN, may keep it.
    no_store: bool,
    /// For the app's own keeping of the answer ([`crate::kept`]), in seconds: its lifetime, and
    /// how long past it `stale-while-revalidate` and `stale-if-error` let a shared cache give it
    /// ([`Cache::typed`]). More than a `u32` holds (136 years) is the most it holds.
    lifetime: u32,
    stale: u32,
    if_error: u32,
}

impl Typed {
    pub(crate) fn lifetime(self) -> u64 {
        self.lifetime.into()
    }

    /// How long past its lifetime it may be given while it is made again.
    pub(crate) fn stale(self) -> u64 {
        self.stale.into()
    }

    /// How long past its lifetime it may be given in a failure's place.
    pub(crate) fn if_error(self) -> u64 {
        self.if_error.into()
    }

    /// How long it may be given for at all: its lifetime and the longer of its windows past it.
    pub(crate) fn lasts(self) -> u64 {
        self.lifetime() + self.stale().max(self.if_error())
    }

    /// `res`'s mark and its lifetime in seconds, when it is an answer a shared cache may keep for
    /// one: what the app itself keeps ([`crate::kept`]).
    pub(crate) fn shared(res: &Response) -> Option<(Typed, u64)> {
        let typed = *res.extensions().get::<Typed>()?;
        (!typed.named && typed.lifetime > 0).then_some((typed, typed.lifetime()))
    }

    /// Whether `res` is a [`crate::NoStore`] answer: the error page that replaces it is marked
    /// again ([`Cache::apply`]), so [`settle`] still holds it to that.
    pub(crate) fn is_no_store(res: &Response) -> bool {
        res.extensions().get::<Typed>().is_some_and(|typed| typed.no_store)
    }

    /// Whether `res` carries a [`Cache`] mark, its own or a kept answer's: [`settle`] holds it to
    /// the mark (a `NoStore` one goes out `private, no-store`, a `Public` one to a request with
    /// credentials is one visitor's) even when a middleware took its header out, so the one pass
    /// ([`crate::security::Applied::ready`]) leaves it to the stages.
    pub(crate) fn marked(res: &Response) -> bool {
        res.extensions().get::<Typed>().is_some() || crate::kept::Kept::typed(res.extensions()).is_some()
    }

    #[cfg(test)]
    pub(crate) fn for_test() -> Self {
        Typed::windowed(60, 0, 0)
    }

    #[cfg(test)]
    pub(crate) fn windowed(lifetime: u32, stale: u32, if_error: u32) -> Self {
        Typed { named: false, no_store: false, lifetime, stale, if_error }
    }
}

/// The default for what the app renders.
pub(crate) const PRIVATE: HeaderValue = HeaderValue::from_static("private, no-cache");

/// A personal answer that says `no-store`: some CDNs keep an answer that says only `no-store`
/// (Fastly), and none keeps one that says `private`.
pub(crate) const PRIVATE_NO_STORE: HeaderValue = HeaderValue::from_static("private, no-store");

/// The caching headers a CDN or proxy reads before `Cache-Control`, by exact name: RFC 9213's
/// `CDN-Cache-Control`, Cloudflare's and Vercel's own, `Surrogate-Control`, Akamai's `Edge-Control`
/// and nginx's `X-Accel-Expires`. [`settle`] removes them from a personal answer, a `NoStore` one
/// and a `Public` one it sends as the browser's alone, a refused write's page and the error page
/// for a failure no handler answered lose them, the error page in place of any failure that names
/// `private` or `no-store` does too ([`kept_from_shared`]), an unstaged route's answer that sets a cookie or is
/// `NoStore` loses them and any other `*cache-control`, and a
/// [`crate::Public`] answer may not set one. A name a deployment configures for itself (RFC 9213
/// allows one) is the deployment's.
pub(crate) const CDN_CACHING: [&str; 6] = [
    "cdn-cache-control",
    "cloudflare-cdn-cache-control",
    "vercel-cdn-cache-control",
    "surrogate-control",
    "edge-control",
    "x-accel-expires",
];

/// [`CDN_CACHING`] as header names, made once.
static CDN_HEADERS: [header::HeaderName; CDN_CACHING.len()] = {
    let [a, b, c, d, e, f] = CDN_CACHING;
    [
        header::HeaderName::from_static(a),
        header::HeaderName::from_static(b),
        header::HeaderName::from_static(c),
        header::HeaderName::from_static(d),
        header::HeaderName::from_static(e),
        header::HeaderName::from_static(f),
    ]
};

/// What the layer knows about a request, for [`settle`].
pub(crate) struct Seen {
    /// A `Cookie` or `Authorization` header.
    pub credentials: bool,
    /// Something read a [`crate::Caller`]: the answer is that caller's, whoever set the header.
    pub caller: bool,
    /// Not the full document of a page route (a navigation, a form answer, JSON for a data client).
    pub partial: bool,
    /// The response's HTML has this request's nonce.
    pub nonce: bool,
    pub dev: bool,
}

/// A head of one line, its `Host`, as a client that sends nothing else writes it: no other line a
/// staged request looks up (`Accept-Encoding`, `Cookie`, `Authorization`) is in it, so each lookup
/// is skipped, as a planned read skips its offer on a head of one line. The one name is compared,
/// not assumed: a head of one other line (HTTP/1.0 needs no `Host`) is still looked up.
#[inline(always)]
pub(crate) fn host_alone(headers: &HeaderMap) -> bool {
    headers.len() == 1 && headers.keys().next() == Some(&header::HOST)
}

/// The staged request's credentials. Keep the cookie iterator so inspecting more than one line
/// (for the zone-only exception or the visitor's zone) needs no second lookup.
pub(crate) struct Credentials<'a> {
    /// `None` for a head of its `Host` alone ([`host_alone`]), which has no `Cookie` or
    /// `Authorization` to look up.
    cookies: Option<header::GetAll<'a, HeaderValue>>,
}

impl<'a> Credentials<'a> {
    #[inline]
    pub(crate) fn read(headers: &'a HeaderMap) -> Self {
        Self { cookies: (!host_alone(headers)).then(|| headers.get_all(header::COOKIE)) }
    }

    pub(crate) fn has_cookie(&self) -> bool {
        self.cookies.as_ref().is_some_and(|cookies| cookies.iter().next().is_some())
    }

    /// The zone cookie by itself says nothing about who is asking. `authorized` looks for an
    /// `Authorization` line, which a head of its `Host` alone has not: it is not called for one.
    pub(crate) fn personal(&self, authorized: impl FnOnce() -> bool) -> bool {
        let Some(cookies) = &self.cookies else { return false };
        let mut cookies = cookies.iter();
        cookies.next().is_some_and(|cookie| !zone_only(cookie) || cookies.next().is_some()) || authorized()
    }

    /// The visitor's zone, from the zone cookie.
    #[cfg(feature = "zones")]
    pub(crate) fn zone(&self) -> Option<crate::client::ZoneName> {
        self.cookies.as_ref().and_then(|cookies| crate::client::ZoneName::of(cookies.iter()))
    }

    pub(crate) fn for_error_page(&self, headers: &HeaderMap) -> crate::page::Credentials {
        match &self.cookies {
            None => crate::page::Credentials::default(),
            Some(cookies) => crate::page::Credentials {
                cookie: cookies.iter().next().cloned(),
                authorization: headers.get(header::AUTHORIZATION).cloned(),
            },
        }
    }
}

/// A `Cookie` header with only [`crate::App::client_zone`]'s cookie in it.
fn zone_only(cookie: &HeaderValue) -> bool {
    let cookie = cookie.as_bytes();
    cookie.starts_with(b"corten-zone=") && !cookie.contains(&b';')
}

/// Capture the client's validators before middleware. A GET with no named tag or accepted coding
/// skips the hash; a HEAD still gets a validator (RFC 9111 section 4.3.5).
pub(crate) fn request_tags(method: &http::Method, headers: &HeaderMap, accepts_coding: bool) -> Option<Vec<HeaderValue>> {
    if !matches!(*method, http::Method::GET | http::Method::HEAD) {
        return None;
    }
    let tags = headers.get_all(header::IF_NONE_MATCH);
    let lines = tags.iter();
    (*method == http::Method::HEAD || accepts_coding || tags.iter().next().is_some()).then(|| lines.cloned().collect())
}

/// Corten's removal of a redirect's notice, on the page it was for (either cookie it rides in): that
/// page is private, by the request's cookie, but not the app's mistake.
const NOTICE_GONE: [&[u8]; 2] = [b"__Host-corten-notice=;", b"corten-notice=;"];

/// Whether `headers` set a cookie other than Corten's removal of a redirect's notice. The first
/// line settles it unless it is that removal: only then are the others read.
fn sets_cookie(headers: &HeaderMap) -> bool {
    let set = |cookie: &HeaderValue| !NOTICE_GONE.iter().any(|gone| cookie.as_bytes().starts_with(gone));
    match headers.get(header::SET_COOKIE) {
        None => false,
        Some(first) if set(first) => true,
        Some(_) => headers.get_all(header::SET_COOKIE).iter().skip(1).any(set),
    }
}

/// Sets the response's `Cache-Control`: the default when it has none, and a private one instead
/// of a shared one when the response may differ between users. An answer Corten knows is personal
/// (it sets a cookie, has the nonce, drew a submit key, read a caller, is a [`Cache`] answer to a
/// request with credentials, or another Corten app marked it [`Personal`]), one
/// [`crate::NoStore`] keeps out of every cache, and a page route's
/// [`Cache`] answer asked for as anything but its full document also lose the caching headers a
/// CDN reads first ([`CDN_CACHING`]), whatever its `Cache-Control` says, and a `NoStore` one goes
/// out `private, no-store` whatever a middleware made of its header.
pub(crate) fn settle(res: &mut Response, seen: Seen, path: &str, cache_default: bool) {
    settle_drawn(res, seen, path, false, cache_default);
}

/// Under [`crate::security::Policy::without_default_cache_control`]: whether `res` says nothing of
/// caching and is no visitor's (`personal`: a caller was read or it has the nonce), so it goes out
/// with no `Cache-Control`.
#[cold]
#[inline(never)]
fn unmarked_open(res: &Response, personal: bool) -> bool {
    !personal && !res.headers().contains_key(header::CACHE_CONTROL) && !sets_cookie(res.headers())
}

/// [`settle`], for the stages, which know from their signal whether the answer drew a form's new
/// submit key (`drew_key`) and have marked it so ([`unrepeatable`]): one that did is not looked
/// up for the mark again. `cache_default`: whether an answer that says nothing of caching and is
/// no visitor's gets `private, no-cache` (`false` under
/// [`crate::security::Policy::without_default_cache_control`]), an argument rather than a field of
/// [`Seen`], which every staged request builds.
pub(crate) fn settle_drawn(res: &mut Response, seen: Seen, path: &str, drew_key: bool, cache_default: bool) {
    // An answer marked as no handler's own ([`Unshared`]): never shared, whatever it says and
    // whatever status it goes out with. The usual answer has no extensions, so this is a null check.
    if res.extensions().get::<Unshared>().is_some() {
        settle_unshared(res, drew_key, seen.caller);
        return;
    }
    // An answer that drew a submit key ([`Unrepeatable`]) is the browser's alone, whatever its
    // `Cache-Control` says: a CDN reads its own header first, so none of those Corten names stays,
    // and no tag either.
    let drew_key = drew_key || res.extensions().get::<Unrepeatable>().is_some();
    if drew_key {
        drop_keyed_reuse(res.headers_mut());
    }
    // Another Corten app settled it as one visitor's ([`Personal`]) and a middleware here relays
    // it: it is that visitor's still, as if this request had read the caller.
    let marked = res.extensions().get::<Personal>().is_some();
    let caller = seen.caller || marked;
    // The directives of every line count, as HTTP joins them (a second line is rare: only a header
    // written by hand has one). Only a plain `private` makes the answer private:
    // `private="set-cookie"` still lets a shared cache keep the rest. A `no-store` or `private` is
    // trusted as written only when every reader sees it alike: one line of plain text with no
    // quoted value. Otherwise a `no-store` goes out as one line of plain text (the lines joined, or
    // `no-store` alone, but for a bare `no-transform`, beside a quoted value or a byte that is not
    // text), and such a `private` is
    // not trusted (an answer that sets a cookie or read a caller is still made private below).
    // With `must-understand`, a cache that knows the status may ignore `no-store` (RFC 9111
    // 5.2.2.3), `must-understand` with or without a value: the header is left as written unless the
    // answer is personal, and a `private` beside them is not trusted.
    let (mut no_store, mut is_private, mut must_understand) = (false, false, false);
    let (mut lines, mut unquoted_text) = (0, true);
    // A kept answer given again carries its mark with what was kept, not as an extension.
    let typed = res.extensions().get::<Typed>().copied().or_else(|| crate::kept::Kept::typed(res.extensions()));
    // For a partial (below), whether any reader could find a `no-store` in its header
    // (`no-store=1`, beside `must-understand`), read with the rest rather than looked up again.
    let mut mentioned = false;
    if !cache_default && typed.is_none() && !drew_key && unmarked_open(res, caller || seen.nonce) {
        return;
    }
    match res.headers_mut().entry(header::CACHE_CONTROL) {
        header::Entry::Vacant(entry) => {
            entry.insert(PRIVATE);
            // The usual response says nothing and has no [`Cache`] mark: private already, and one
            // Corten knows is personal loses the CDN's own headers too, for two flags and one
            // lookup. A marked one whose header a middleware took out is settled below as one that
            // says `private, no-cache`.
            if typed.is_none() {
                // `caller` first: a marked answer needs no look for its cookie.
                let personal = caller || seen.nonce || sets_cookie(res.headers());
                if !drew_key && personal {
                    drop_cdn_caching(res.headers_mut());
                }
                if !marked && personal {
                    res.extensions_mut().insert(Personal);
                }
                return;
            }
            (is_private, lines) = (true, 1);
        }
        // Corten's own default alone on an answer with no [`Cache`] mark, as the error page for a
        // failure no handler answered already has it: a plain `private`, without reading its
        // directives.
        header::Entry::Occupied(entry) if typed.is_none() && entry.get() == PRIVATE && entry.iter().nth(1).is_none() => {
            (is_private, lines) = (true, 1);
        }
        // Neither of the file policies names a restriction. Still check for personal
        // answers below, and read every directive if middleware added another line.
        header::Entry::Occupied(entry)
            if typed.is_none()
                && (entry.get() == "no-cache" || entry.get() == crate::assets::IMMUTABLE)
                && entry.iter().nth(1).is_none() =>
        {
            lines = 1;
        }
        header::Entry::Occupied(entry) => {
            if let Some(typed) =
                typed.filter(|typed| typed.no_store && entry.get() == PRIVATE_NO_STORE && entry.iter().nth(1).is_none())
            {
                settle_typed_no_store(res, seen, typed, drew_key, marked);
                return;
            }
            for line in entry.iter() {
                let says = says(line.as_bytes());
                no_store |= says.no_store;
                is_private |= says.private;
                must_understand |= says.must_understand;
                lines += 1;
                if seen.partial {
                    mentioned |= mentions_no_store(line.as_bytes());
                }
            }
            // Only no-store or private needs the shape check. If either is present, check the
            // whole header, including any lines before the directive.
            if no_store || is_private {
                let is_unquoted_text = |line: &HeaderValue| !line.as_bytes().contains(&b'"') && line.to_str().is_ok();
                unquoted_text = if lines == 1 { is_unquoted_text(entry.get()) } else { entry.iter().all(is_unquoted_text) };
            }
        }
    }
    let plain = lines == 1 && unquoted_text;
    let cookie = !seen.nonce && sets_cookie(res.headers());
    let bug = if seen.nonce {
        Some("its HTML has this request's CSP nonce (req.nonce() in the layout, or a handler that takes Nonce)")
    } else if cookie {
        Some("it sets a cookie")
    } else if drew_key {
        // The mark that keeps its tag off and the app from keeping it: each visitor needs a key
        // of their own, and the browser one it has not sent.
        Some("it draws a form's new submit key (SubmitKey::field), and each visitor needs a key of their own")
    } else {
        None
    };
    // The answer is this visitor's, whoever set its header.
    let asked_by = typed.is_some_and(|typed| seen.credentials && !typed.named);
    let personal = bug.is_some() || caller || asked_by;
    // What makes it personal goes on it as a mark, for an app that relays it inline: a middleware
    // there may take its cookie off and keep the rest (a key it drew is marked already).
    if !marked && (seen.nonce || cookie || seen.caller || asked_by) {
        res.extensions_mut().insert(Personal);
    }
    // `NoStore`, whatever a middleware made of its header since.
    let kept_out = typed.is_some_and(|typed| typed.no_store);
    // A page route's answer asked for as anything but its full document is the browser's alone:
    // a CDN that read its own header would keep this form at the page's URL.
    let partial = seen.partial && typed.is_some();
    let headers = res.headers_mut();
    // A CDN reads its own caching header before `Cache-Control`, so none of those Corten names stays
    // on any of these, whatever `Cache-Control` says (a page that drew a key lost them above).
    if !drew_key && (personal || kept_out || partial) {
        drop_cdn_caching(headers);
    }
    if kept_out {
        // As `NoStore` writes it: `private` too, for a CDN that ignores a bare `no-store`.
        restrict(headers, PRIVATE_NEVER);
        return;
    }
    if no_store && !must_understand {
        // A personal answer, and one sent as the browser's alone, says `private` too, for a CDN
        // that ignores `no-store`.
        if (personal || partial) && !(is_private && plain) {
            restrict(headers, PRIVATE_NEVER);
        } else if drew_key {
            // Already a plain `private` with its `no-store`: a lifetime beside them goes, as on
            // every answer that drew a form's new submit key ([`keyed_private`]).
            keyed_private(headers);
        } else if !unquoted_text {
            enforce_no_store(headers);
        } else if lines > 1 {
            let mut joined = Vec::new();
            for line in headers.get_all(header::CACHE_CONTROL) {
                if !joined.is_empty() {
                    joined.extend_from_slice(b", ");
                }
                joined.extend_from_slice(line.as_bytes());
            }
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_bytes(&joined).unwrap_or(NO_STORE));
        }
        return;
    }
    // With `must-understand`, a `no-store` any reader could find (`no-store=1` too) is one a cache
    // that knows the status may ignore, and a partial keeps any such `no-store` (below): `private`
    // alone does not keep the browser out.
    if is_private
        && plain
        && !(if partial {
            mentioned
        } else {
            must_understand && headers.get_all(header::CACHE_CONTROL).iter().any(|line| mentions_no_store(line.as_bytes()))
        })
    {
        // A browser asks again before it shows an answer that drew a form's new submit key: one it
        // reused unasked would send the key that answer had, as the guide says it never does. So
        // a lifetime a middleware or the app gave it goes, as one a CDN reads does above.
        if drew_key {
            keyed_private(headers);
        }
        return;
    }
    if let Some(bug) = bug {
        if seen.dev {
            tracing::warn!("corten: {path} is marked for shared caches, but {bug}, so it was sent private, no-cache (or no-store, if its header names it)");
        }
    }
    if personal {
        // `private, no-store` if any reader could find a `no-store` in it (`no-store=1`, inside a
        // quoted value, with `must-understand`): stricter than `private, no-cache` for every
        // reading, and `private` for a CDN that ignores `no-store`. One lookup reads and replaces it.
        restrict_private(headers, false);
        return;
    }
    let Some(typed) = typed else { return };
    if seen.partial {
        // A `no-store` any reader could find (`no-store=1`, beside `must-understand`) is kept,
        // with `private` for a CDN that ignores a bare one; otherwise the same lifetime.
        if mentioned {
            restrict(headers, PRIVATE_NEVER);
            return;
        }
        // Use only the first line's lifetime, but honor a compression opt-out on any line.
        if let header::Entry::Occupied(mut entry) = headers.entry(header::CACHE_CONTROL) {
            let first = entry.get();
            let mut browser = match first.to_str() {
                Ok(text) => {
                    let mut rest = entry.iter().skip(1).peekable();
                    let field = field_value(first, &mut rest);
                    private(&field, text.len(), rest)
                }
                // As before, do not carry a lifetime from an opaque line.
                Err(_) if no_transform(entry.iter()) => HeaderValue::from_static("private, no-transform"),
                Err(_) => HeaderValue::from_static("private"),
            };
            // A retained directive can contain bytes from more than one marked field line.
            browser.set_sensitive(entry.iter().any(HeaderValue::is_sensitive));
            entry.insert(browser);
        }
    }
    if !typed.named {
        vary_on_cookie(headers);
    }
}

fn vary_on_cookie(headers: &mut HeaderMap) {
    // A lone page line can name the cookie too, without allocating for a repeated field.
    if headers.len() == headers.keys_len() {
        if let Some(line) =
            headers.get_mut(header::VARY).filter(|v| !v.is_sensitive() && v.as_bytes() == crate::page::VARY.as_bytes())
        {
            *line = const { HeaderValue::from_static(crate::page::VARY_COOKIE) };
            return;
        }
    }
    headers.append(header::VARY, VARY_ON_COOKIE);
}

/// `Vary: cookie`, made at compile time: `from_static` checks its bytes when it runs.
const VARY_ON_COOKIE: HeaderValue = HeaderValue::from_static("cookie");

/// A typed `NoStore` with its single ordinary policy line needs no rewrite by [`restrict`].
/// The caller, nonce, credentials and cookie still count for an inline relay's [`Personal`] mark.
#[cold]
fn settle_typed_no_store(res: &mut Response, seen: Seen, typed: Typed, drew_key: bool, marked: bool) {
    if !marked && (seen.caller || seen.nonce || (seen.credentials && !typed.named) || sets_cookie(res.headers())) {
        res.extensions_mut().insert(Personal);
    }
    if !drew_key {
        drop_cdn_caching(res.headers_mut());
    }
}

/// The mark of an answer [`settle`] found to be one visitor's: it sets a cookie, read a caller,
/// has this request's nonce, or is a [`Cache`] answer to a request with credentials ([`Seen`]); an
/// unstaged route's answer that sets a cookie (`unstaged_headers` in `route.rs`); or the MCP
/// endpoint made it for a caller its check found (`personal`). A submit key it drew is
/// marked already ([`Unrepeatable`]). Put on as the answer is settled, it stays on the answer as
/// [`Unshared`] does: another Corten app whose staged middleware relays it inline, as it is or
/// changed in place (its cookie taken off included), settles it as personal too ([`settle`]),
/// though that app's own request read no caller, so a middleware there cannot give it a CDN's
/// lifetime. The answer Corten makes in its place there (the error page, for a failure) takes the
/// mark ([`Marks`]); one a middleware makes in its place is its own, and an answer nothing made
/// personal is not marked. Only in process: an app that relays it over HTTP sees its headers alone.
#[derive(Clone, Copy)]
pub(crate) struct Personal;

/// `res`, made for one caller (the MCP endpoint's answer to a caller its check found, or any answer
/// its endpoint-wide check let through), marked [`Personal`]: settled as one visitor's here and by
/// an app that relays it inline.
#[cfg(feature = "agent")]
pub(crate) fn personal(mut res: Response) -> Response {
    res.extensions_mut().insert(Personal);
    res
}

/// Removes the caching headers a CDN reads before `Cache-Control` ([`CDN_CACHING`]) from an
/// answer no shared cache may keep.
pub(crate) fn drop_cdn_caching(headers: &mut HeaderMap) {
    if has_cdn_caching(headers) {
        for name in &CDN_HEADERS {
            headers.remove(name);
        }
    }
}

/// Whether an answer has a caching header a CDN reads before `Cache-Control` ([`CDN_CACHING`]). One
/// pass comparing names: the usual answer has none of them, and a lookup of each costs more.
fn has_cdn_caching(headers: &HeaderMap) -> bool {
    // A bit for each length one of them has, which tells most names apart by one test.
    const LENGTHS: u32 = {
        let (mut lengths, mut i) = (0, 0);
        while i < CDN_CACHING.len() {
            lengths |= 1 << CDN_CACHING[i].len();
            i += 1;
        }
        lengths
    };
    headers.keys().any(|name| {
        let name = name.as_str();
        name.len() < 32 && LENGTHS >> name.len() & 1 == 1 && CDN_CACHING.contains(&name)
    })
}

/// Whether an answer with these lines is one a shared cache may hold ([`Form::of`]). `unsaid`: what
/// an answer with no `Cache-Control` and no caching header a CDN reads first is.
fn shareable(headers: &HeaderMap, unsaid: bool) -> bool {
    match headers.contains_key(header::CACHE_CONTROL) {
        true => matches!(Form::of(headers, false), Form::Shared | Form::SharedOptedOut),
        false => unsaid || has_cdn_caching(headers),
    }
}
/// Whether a `Cache-Control` of this one line says a plain `private` or `no-store` every reader
/// sees. A `private` counts where it comes before a quoted value or a byte that is not text, as the
/// one [`private`] writes does, which keeps the directives after it.
#[inline(never)]
fn bars_shared(line: &HeaderValue) -> bool {
    let line = line.as_bytes();
    // As [`Cache`] writes a public one: told apart without reading its directives where no `p` or
    // `n` follows, so neither does a `private` or a `no-store`, which [`settle`] trusts as written.
    if line.strip_prefix(b"public, ").is_some_and(|rest| !rest.iter().any(|b| matches!(b | 0x20, b'p' | b'n'))) {
        return false;
    }
    let plain = match line.iter().position(|&b| b == b'"' || !(b == b'\t' || (b' '..=b'~').contains(&b))) {
        None => line,
        Some(at) => &line[..line[..at].iter().rposition(|&b| b == b',').unwrap_or(0)],
    };
    let says = says(plain);
    // Beside `must-understand` a cache may ignore `no-store` (RFC 9111 5.2.2.3).
    says.private || (says.no_store && !says.must_understand && plain.len() == line.len())
}
/// Whether `res`, not settled yet, may lose its cookies ([`drop_joined_cookies`]): it sets one, it
/// is of a kind a cache joins to an answer it holds, and without the cookie a shared cache may hold
/// that answer. `whole`: the answer a `GET` that names no validator gets. Any other `200` (a
/// `HEAD`'s, or a file's whose condition is settled after the stages) may be joined, as every `304`
/// and `206` is (RFC 9111 4.3.4, 4.3.5 and 3.4). `unsaid`: whether an answer that says nothing of
/// caching goes out so.
#[inline]
pub(crate) fn joins_shared(res: &Response, whole: bool, unsaid: bool) -> bool {
    (!whole || matches!(res.status(), StatusCode::NOT_MODIFIED | StatusCode::PARTIAL_CONTENT))
        && res.headers().contains_key(header::SET_COOKIE)
        && shareable(res.headers(), unsaid)
}

/// Takes the cookies off an answer [`joins_shared`] found, and says whether it is still one
/// visitor's. A cache adds the header lines of such an answer to the one it holds, and that one
/// goes to everyone: taken off before the answer is settled, a `304` or a `200` keeps the
/// `Cache-Control` everyone's has. Any other stays the visitor's ([`Personal`]): a part has bytes
/// the app set a cookie beside, and an app that relays a failure draws its error page in its place.
/// An answer with a tag [`tag`] made keeps its cookies: that tag names no answer a shared cache may
/// hold ([`Form`]).
#[cold]
pub(crate) fn drop_joined_cookies(res: &mut Response) -> bool {
    res.headers_mut().remove(header::SET_COOKIE);
    let personal = !matches!(res.status(), StatusCode::OK | StatusCode::NOT_MODIFIED);
    if personal {
        res.extensions_mut().insert(Personal);
    }
    personal
}

/// Removes from an answer that drew a form's new submit key what would let it be given again: the
/// caching headers a CDN reads first ([`drop_cdn_caching`]) and its validators, a tag or a date,
/// whoever set them (the app, a middleware, an upstream it relays). Corten makes no tag for one
/// ([`tag`]) and answers no `If-Modified-Since` itself; a validator it was given names a body whose
/// key a browser may already have sent, and a `304` to the browser's `If-None-Match` or
/// `If-Modified-Since` (one the app answers itself) would keep that body. One pass over the names
/// finds them all, as [`drop_cdn_caching`]'s does: the usual answer has none.
pub(crate) fn drop_keyed_reuse(headers: &mut HeaderMap) {
    let (mut cdn, mut tag, mut dated) = (false, false, false);
    for name in headers.keys() {
        if *name == header::ETAG {
            tag = true;
        } else if *name == header::LAST_MODIFIED {
            dated = true;
        } else if CDN_CACHING.contains(&name.as_str()) {
            cdn = true;
        }
    }
    if cdn {
        for name in &CDN_HEADERS {
            headers.remove(name);
        }
    }
    if tag {
        headers.remove(header::ETAG);
    }
    if dated {
        headers.remove(header::LAST_MODIFIED);
    }
}

/// Gives an answer that drew a form's new submit key, whose `Cache-Control` is already a plain
/// `private`, the policy every such answer goes out with: `private, no-store` where any reader
/// could find a `no-store` in it, `private, no-cache` otherwise, so a lifetime it was given (a
/// middleware's `private, max-age=60`) does not let the browser show it again unasked.
#[cold]
#[inline(never)]
fn keyed_private(headers: &mut HeaderMap) {
    restrict_private(headers, false);
}

/// The mark of an answer that is no handler's own: every failure or refusal Corten makes itself,
/// rather than one a handler chose to answer with, and the page, redirect or plain text Corten draws
/// in the place of one. It is put on as the answer is made, by one of four constructors:
/// [`crate::Error::corten`] for a failure made as an error (an extractor's, a protocol's, a debug
/// build's error about the app's code, a body that cannot be read), [`unshared`] for one made as a
/// response (the router's `404`, `405`, `501` and named post's `400`, a typed [`crate::Refused`]
/// whoever returned it, a panic or a passed deadline, a static file the version lacks),
/// [`unshared_in_place_of`] for one sent in the place of an answer Corten could not send (a page
/// it could not fill, a debug build's diagnostic), which keeps that answer's `NoStore`, and
/// [`crate::upgrade::refuse_switch`] for a refused switch, which discards the original marks. A
/// typed rejection ([`crate::extract::BodyRejection`], the form's and the path's) marks itself as
/// it becomes a response, and every extractor's rejection is marked where the handler or the error
/// page meets it too. The audit of these places is in #1890; `tests::cache` checks each one and
/// holds the crate's source to the constructors. Such an answer may be about who is asking (the
/// error page can read the request's `Cookie` and `Authorization` without reading a caller), so it
/// is never shared, in whatever form and with whatever status it goes out ([`settle`]). The mark
/// stays on the answer: a middleware that changes the answer in place (its status, headers or
/// body) keeps it, another Corten app that relays the answer inline settles it the same way, and
/// an answer a middleware builds in its place is its own. A handler's own failure (its `404`, an
/// `Error` it made) is its answer, and the error page in its place takes only its marks
/// ([`Marks`]).
#[derive(Clone, Copy)]
pub(crate) struct Unshared;

/// `res`, a failure or refusal Corten made itself, marked [`Unshared`].
#[cold]
pub(crate) fn unshared(mut res: Response) -> Response {
    res.extensions_mut().insert(Unshared);
    res
}

/// `failed`, a failure Corten sends in the place of the answer whose extensions are `answer`, which
/// it could not send as it was (a page it could not fill, a debug build's diagnostic):
/// marked [`Unshared`] whatever that answer was, and a `NoStore` one's replacement is `NoStore` too
/// ([`Marks`]), whatever a middleware then makes of its headers.
#[cold]
pub(crate) fn unshared_in_place_of(answer: &http::Extensions, mut failed: Response) -> Response {
    Marks { unshared: true, ..Marks::of(answer) }.put(&mut failed);
    failed
}

/// What an answer's replacement keeps of it, read from the answer it replaces: that it is no
/// handler's own ([`Unshared`]), that it is a [`crate::NoStore`] answer, and that it is one
/// visitor's ([`Personal`]) or drew a form's new submit key ([`Unrepeatable`]), as another Corten
/// app this one relays inline marked it. The error page in a failure's place, the plain text in a
/// failed error page's, and a debug build's diagnostic in an answer's each read them with
/// [`Marks::of`] and put them on what they send ([`Marks::put`]), so [`settle`] holds the
/// replacement to what held the answer, whatever a middleware made of its headers. A replacement
/// has no key of the answer's, but one in place of a handler's failure that drew a key is settled
/// as if it had, as when this app drew the key (its signal says so, `middleware::Keyed`): it keeps
/// no lifetime, tag or date of its own. In place of a relayed failure that is [`Unshared`] too,
/// the key is not looked for and the replacement keeps a tag or a date it brought: it is private
/// all the same, and holds no key for a `304` to give again.
#[derive(Clone, Copy, Default)]
#[must_use = "put the marks on the answer that replaces the one they were read from"]
pub(crate) struct Marks {
    pub(crate) unshared: bool,
    pub(crate) no_store: bool,
    pub(crate) personal: bool,
    pub(crate) keyed: bool,
}

impl Marks {
    /// The marks of the answer whose extensions are `answer`. One that is [`Unshared`] is not
    /// looked up for what makes it a visitor's: that mark alone keeps it from every shared cache.
    #[inline]
    pub(crate) fn of(answer: &http::Extensions) -> Self {
        let unshared = answer.get::<Unshared>().is_some();
        Marks {
            unshared,
            no_store: answer.get::<Typed>().is_some_and(|typed| typed.no_store),
            personal: !unshared && answer.get::<Personal>().is_some(),
            keyed: !unshared && answer.get::<Unrepeatable>().is_some(),
        }
    }

    /// Puts the marks on `res`, the answer that replaces the one they were read from: [`Unshared`],
    /// [`Personal`], [`Unrepeatable`], and a `NoStore` one's storage restriction and mark, not its
    /// compression policy.
    #[inline]
    pub(crate) fn put(self, res: &mut Response) {
        if self.unshared {
            res.extensions_mut().insert(Unshared);
        }
        if self.personal {
            res.extensions_mut().insert(Personal);
        }
        if self.keyed {
            unrepeatable(res);
        }
        if self.no_store {
            Cache::no_store().apply(res);
        }
    }
}

/// Settles an [`Unshared`] answer: the default, whatever it said, and none of the CDN caching
/// headers written on it. One that names `no-store`, or is a `NoStore` answer whatever a
/// middleware made of its header, goes out `private, no-store`, as [`settle`] gives a personal one.
/// One that drew a submit key ([`Unrepeatable`], an error page with a form) loses a tag it was
/// given too ([`drop_keyed_reuse`]).
#[cold]
fn settle_unshared(res: &mut Response, drew_key: bool, caller: bool) {
    // Match `Applied::ready`: even an unshared answer carries a caller read.
    if caller && res.extensions().get::<Personal>().is_none() {
        res.extensions_mut().insert(Personal);
    }
    drop_unshared_headers(res, drew_key);
    let kept_out = Typed::is_no_store(res);
    restrict_private(res.headers_mut(), kept_out);
}

fn drop_unshared_headers(res: &mut Response, drew_key: bool) {
    let drew_key = drew_key || res.extensions().get::<Unrepeatable>().is_some();
    let headers = res.headers_mut();
    if drew_key {
        drop_keyed_reuse(headers);
    } else {
        drop_cdn_caching(headers);
    }
}

/// A late file refusal always gets our no-store policy. Apply it once: no middleware
/// runs between this write and removing the CDN headers and any keyed validators.
pub(crate) fn settle_precondition_failed(res: &mut Response) {
    Cache::no_store().apply(res);
    res.extensions_mut().insert(Unshared);
    drop_unshared_headers(res, false);
}

/// Marks and settles a refused write's answer, which goes out without [`settle`], as `settle` does
/// an [`Unshared`] one: an app that relays it inline settles it the same way.
pub(crate) fn settle_refused(res: &mut Response) {
    res.extensions_mut().insert(Unshared);
    settle_unshared(res, false, false);
}

/// The empty answer sent in place of one whose exact-size body failed as it was read after the
/// cache rules ran ([`settle`]), to be tagged ([`tag`]). It is Corten's, not the
/// handler's, and nothing it says is the answer's: marked [`Unshared`] and settled here, since no
/// stage after this one settles it, `private, no-store` (an empty answer no cache may keep in place
/// of the page), with none of the caching headers a CDN reads first, and without the answer's
/// validators, length, transfer coding or `Trailer` header, which were about the body it does
/// not have. Its status is the answer's.
/// It is a [`crate::NoStore`] answer too ([`Marks`]), so an app that relays it inline and rewrites
/// its `Cache-Control` still sends it `private, no-store`.
#[cold]
fn unread(mut parts: http::response::Parts) -> Response {
    for name in [
        header::ETAG,
        header::LAST_MODIFIED,
        header::CONTENT_LENGTH,
        header::CONTENT_ENCODING,
        header::CONTENT_RANGE,
        header::TRANSFER_ENCODING,
        header::TRAILER,
    ] {
        parts.headers.remove(name);
    }
    // Received, not held: an empty held body would still be coded where its type is (an event
    // stream), and this answer replaces a body that was never the app's to hand over whole.
    let mut res = Response::from_parts(parts, Body::received(bytes::Bytes::new()));
    drop_cdn_caching(res.headers_mut());
    Marks { unshared: true, no_store: true, ..Marks::default() }.put(&mut res);
    res
}

/// In a debug build: whether an answer's headers, as sent, let a shared cache keep it: one of
/// [`CDN_CACHING`], or no line of its `Cache-Control` says a plain `private` (some CDNs keep an
/// answer that says only `no-cache` or `no-store`).
#[cfg(debug_assertions)]
pub(crate) fn sent_shared(headers: &HeaderMap) -> bool {
    CDN_HEADERS.iter().any(|name| headers.contains_key(name))
        || !headers.get_all(header::CACHE_CONTROL).iter().any(|line| says(line.as_bytes()).private)
}

/// Whether the client explicitly accepts a coding other than identity. A positive wildcard counts:
/// it allows a non-identity coding not named in the field (RFC 9110 12.5.3). An absent field is
/// not an explicit signal for tagging, even though HTTP permits any coding in that case.
#[cfg(not(feature = "compress-rust"))]
pub(crate) fn accepts_a_coding(headers: &HeaderMap) -> bool {
    use crate::http::{is_token, list_items, weight};

    headers.get_all(header::ACCEPT_ENCODING).iter().any(|value| {
        let bytes = value.as_bytes();
        list_items(bytes).any(|range| {
            let item = &bytes[range];
            let (name, params) = match item.iter().position(|&b| b == b';') {
                Some(at) => (&item[..at], Some(&item[at + 1..])),
                None => (item, None),
            };
            let name = name.trim_ascii();
            !name.eq_ignore_ascii_case(b"identity") && is_token(name) && matches!(params.map_or(Some(1000), weight), Some(1..))
        })
    })
}

/// The key a page's tag is made with ([`tag`]), random for each process. Drawn as an app's router
/// is built: the start fails where the system has no random source, and waits where it is not ready.
pub(crate) static TAG_KEY: std::sync::LazyLock<TagKey> = std::sync::LazyLock::new(|| {
    let mut fold = [[0; 8]; FOLD_KEY];
    getrandom::fill(fold.as_flattened_mut()).expect("the OS random source is available");
    TagKey { hash: std::hash::RandomState::new(), fold: fold.map(u64::from_ne_bytes) }
});

pub(crate) struct TagKey {
    hash: std::hash::RandomState,
    /// [`fold`]'s, from the system: two `RandomState`s of one thread have related keys.
    fold: [u64; FOLD_KEY],
}

/// The words of [`fold`]'s key: a block's, and the two its second pass is moved by.
const FOLD_KEY: usize = FOLD_BLOCK / 8 + 2;
const FOLD_BLOCK: usize = 1024;
/// The least bytes of a body whose tag is made from its folds. None is where a word is 32 bits: the
/// multiplications are four each there, and what they would save is not measured.
const FOLD_FROM: usize = if cfg!(target_pointer_width = "64") { 1024 } else { usize::MAX };

impl TagKey {
    /// The keyed hash of a body and its length, for [`tagged`] to add the headers to. It reads a
    /// long body's folds in the body's place, in half the instructions
    /// (docs/design.md#choice-page-tag).
    pub(crate) fn read(&self, body: &[u8]) -> std::hash::DefaultHasher {
        use std::hash::{BuildHasher, Hasher};
        let mut hasher = self.hash.build_hasher();
        // The length first, so no body and headers read as another body and fewer headers, and
        // no body's folds as those of the same body and a zero.
        hasher.write_usize(body.len());
        if body.len() < FOLD_FROM {
            hasher.write(body);
        } else {
            for block in body.chunks(FOLD_BLOCK) {
                hasher.write(&fold(block, &self.fold));
            }
        }
        hasher
    }
}

/// A block of at most [`FOLD_BLOCK`] bytes in 32: NH on 64-bit words, twice, the second time with
/// the key moved on two words (UMAC's Toeplitz construction). The last 16 bytes are filled with
/// zeros, so only blocks of one length may be compared by it.
fn fold(block: &[u8], key: &[u64; FOLD_KEY]) -> [u8; 32] {
    let product = |pair: &[u8; 16], key: &[u64; 2]| {
        let pair = u128::from_le_bytes(*pair);
        u128::from((pair as u64).wrapping_add(key[0])) * u128::from(((pair >> 64) as u64).wrapping_add(key[1]))
    };
    let (pairs, rest) = block.as_chunks::<16>();
    let (keys, _) = key.as_chunks::<2>();
    let (mut first, mut second) = (0u128, 0u128);
    for ((pair, key), moved) in pairs.iter().zip(keys).zip(&keys[1..]) {
        first = first.wrapping_add(product(pair, key));
        second = second.wrapping_add(product(pair, moved));
    }
    if !rest.is_empty() {
        let mut last = [0; 16];
        last[..rest.len()].copy_from_slice(rest);
        first = first.wrapping_add(product(&last, &keys[pairs.len()]));
        second = second.wrapping_add(product(&last, &keys[pairs.len() + 1]));
    }
    let mut folded = [0; 32];
    folded[..16].copy_from_slice(&first.to_le_bytes());
    folded[16..].copy_from_slice(&second.to_le_bytes());
    folded
}

/// Marks `res` as an answer that drew a form's new submit key ([`Unrepeatable`]), where the mark
/// is not on it already: a second insert into a full map would grow it. The stages call it too
/// where the request says its answer drew one and a middleware made a new response of that
/// answer, with its body and without its extensions.
#[cold]
#[inline(never)]
pub(crate) fn unrepeatable(res: &mut Response) {
    if res.extensions().get::<Unrepeatable>().is_none() {
        res.extensions_mut().insert(Unrepeatable);
    }
}

/// Marks an answer whose body holds a value drawn for this request alone (a [`crate::SubmitKey`]'s
/// new key): its tag would never match, so it is not made; no cache may give it to another
/// visitor or reuse it unasked ([`settle`]), and the app does not keep it ([`crate::kept`]).
/// The render that draws the key sets it on a page, a patch or the layout's reads, and the watch
/// around the handler of a route whose answer may be `Public` sets it on any answer whose handler
/// drew one, rendered to a string included (`answer::Made`; an unstaged route's `route::Watched`,
/// whose mark another Corten app that relays the answer inline reads, as it reads [`Personal`]).
/// A render also marks the request's signal ([`crate::Signal::mark_key_drawn`]); the watch marks
/// the answer alone. The route's answer, with the mark, marks the signal the stages hold as it
/// comes back past the app's middleware (`middleware::Keyed`, on whatever thread polled it), which
/// they read before [`settle`]: so a middleware that rebuilds the response, and the request it
/// gives `next` too, does not take the mark away. The error page in place of a relayed failure that
/// has the mark takes it too ([`Marks`]), though it holds no such value.
#[derive(Clone, Copy)]
pub(crate) struct Unrepeatable;

/// A page's `200` to a `GET` or `HEAD` with a weak `ETag` from its body and its `corten-*`
/// headers, or `304 Not Modified` in its place when the request's `If-None-Match` (`has`, each
/// line) names that tag. The tag is made from the answer this request would be sent (rendered
/// for it, or the kept answer given in its place, `crate::kept`), so a `304` says the
/// client's copy is what it would get now, whoever is asking. The runtime's headers count because
/// a cache keeps a stored header the `304` does not send (RFC 9111 4.3.4): a copy that came with a
/// notice or a place to go must not be reused for an answer without one. Whether a shared cache may
/// hold the answer counts too ([`Form`]): it adds the lines of a `304` to the answer the tag names,
/// so one visitor's `304` never names the answer it gives everyone.
///
/// Weak, since the body is compressed per request. Only an answer the client may keep, revalidates and is all there (an
/// exact size: never a stream) is tagged, and one that has a tag or an encoding of its own, or a
/// value drawn for this request ([`Unrepeatable`]), is left as it is. An answer compression sends
/// as it is (an image, a PDF, `no-transform`) is tagged too: its `304` saves no compression but the
/// whole body, which costs the client far more to receive than the hash costs here.
///
/// A body of exact size that Corten does not hold whole (an app's own `Body::new`, a received
/// frame sent back) is read only for a request that names a tag (a line of `has` names one or is
/// `*`, [`names_any`]), and only when its size is at most [`READ_FOR_A_TAG`]. A `GET` that only
/// accepts a coding, a `HEAD`, an `If-None-Match` that names no tag (empty, commas alone, a list
/// that does not parse), or a larger body leaves it untagged and unread, so its head is not held
/// back for its last byte and its trailers are kept (#2560). `*` is read for a tag too, though it
/// matches any answer: a `304` without one would have a cache that holds an untagged copy freshen
/// it (RFC 9111 4.3.4). A conditional request for a body it reads waits for the whole body, with
/// no deadline of its own: a body that never ends holds the head back until the client leaves.
/// What it read is sent as read, without its trailers, and is not held for compression, so it goes
/// out uncoded as it does to the request without the condition. A body that goes on past the bound
/// though its size said less fails as read (#3120).
///
/// `given` is what the answer's scope's lines say of themselves ([`BesideATag`]) when it was
/// given them in one pass ([`crate::security::Applied::ready`]): it brought its `Content-Type` and
/// a `Vary` at most, neither of which leaves it untagged and only the first of which is part of a
/// tag, and every other line it has is one of those. Where none of them leaves an answer
/// untagged or is part of a tag, its lines are not searched for one that does and its tag is made
/// from its type alone: the answer and the tag the search would give. Any other answer is
/// searched. It is handed over where the scope keeps it, not copied: with the byte itself for an
/// argument the search's lookup of `Cache-Control` was a call again and a compressed page's
/// request counted 55 instructions more (`bench/request-cost`, `page-browser`, at `dd17a6e8c`),
/// which is why [`untagged`] is kept in line.
///
/// `said` is the route's words ([`crate::stage::Words`]): a `304` to a route without compression
/// names no coding in `Vary`, as its `200` does not. `bare`: the answer is known to have no caching
/// header a CDN reads first ([`Form::of`]).
pub(crate) async fn tag(
    res: Response,
    has: &[HeaderValue],
    given: Option<&BesideATag>,
    said: crate::stage::Words,
    bare: bool,
) -> Response {
    let known = given.and_then(|lines| lines.0);
    let ready = known.is_some();
    if res.status() != StatusCode::OK
        || (!ready && untagged(res.headers()))
        || res.extensions().get::<crate::answer::Relayed>().is_some()
        || res.extensions().get::<Unrepeatable>().is_some()
        || http_body::Body::size_hint(res.body()).exact().is_none()
    {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    let validator = |parts: &http::response::Parts, bytes: &bytes::Bytes| {
        let form = known.unwrap_or_else(|| Form::of(&parts.headers, bare));
        (crate::kept::Kept::validator(&parts.extensions, bytes, &parts.headers, ready, form), form)
    };
    // An exact size is not necessarily one frame. Only a body held whole can be hashed in place.
    let ((tag, _form), body, collected) = if let Some(bytes) = body.held() {
        (validator(&parts, bytes), if bytes.is_empty() { Body::empty() } else { body }, None)
    } else if !has.iter().any(|line| names_any(line.as_bytes()))
        || http_body::Body::size_hint(&body).exact().is_none_or(|size| size > READ_FOR_A_TAG as u64)
    {
        return Response::from_parts(parts, body);
    } else {
        let Ok(bytes) = crate::body::to_bytes(body, READ_FOR_A_TAG).await else {
            return unread(parts);
        };
        parts.headers.remove(header::TRAILER);
        (validator(&parts, &bytes), Body::empty(), Some(bytes))
    };
    if has.iter().any(|line| names(line.as_bytes(), &tag.as_bytes()[2..])) {
        parts.status = StatusCode::NOT_MODIFIED;
        // What a cache updates its copy with (RFC 9110 15.4.5): not the body's type or length, and
        // the `Vary` compression would have given the `200`.
        #[cfg(not(feature = "compress-rust"))]
        let _ = said;
        #[cfg(feature = "compress-rust")]
        if !_form.opted_out()
            && !said.has(crate::stage::Words::COMPRESSION)
            && crate::compress::supports(parts.headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or(""))
        {
            crate::compress::vary(&mut parts.headers);
        }
        parts.headers.remove(header::CONTENT_TYPE);
        parts.headers.remove(header::CONTENT_LENGTH);
        parts.headers.insert(header::ETAG, tag);
        return Response::from_parts(parts, Body::new(Unsized));
    }
    parts.headers.insert(header::ETAG, tag);
    // Bytes read here were not the app's to hand over whole: they stay out of compression.
    let body = match collected {
        None => body,
        Some(bytes) => Body::received(bytes),
    };
    Response::from_parts(parts, body)
}

/// The most of a body Corten does not hold whole that it reads to make a tag ([`tag`]): 2 MiB, the
/// default of what a request's own body is read to ([`crate::extract::BODY_LIMIT`]), so a request
/// that names a tag makes Corten read no more of an answer it did not make whole than a request may
/// by default make it read of the body it sends. It is fixed: it does not follow an app's
/// `body_limit`, which an app raises for its uploads, not for its answers. A body whose exact size
/// is more is not read: it goes out as it does to a request without the condition, untagged and
/// uncoded (#3120).
pub(crate) const READ_FOR_A_TAG: usize = crate::extract::BODY_LIMIT;

/// A `304`'s empty body, of no stated size: a `304`'s `Content-Length` may only be the `200`'s
/// (RFC 9110 8.6), which compression has not decided, so nothing after this reads a length of
/// zero from the body and says it.
struct Unsized;

impl http_body::Body for Unsized {
    type Data = bytes::Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        std::task::Poll::Ready(None)
    }

    fn is_end_stream(&self) -> bool {
        true
    }
}

/// `W/"..."`: 64 bits of the hash of the body (with its length), its `Content-Type` (a `304` leaves the stored one),
/// the `corten-*` headers (each name and value, with their lengths) and its [`Form`] under [`TAG_KEY`], in hex.
#[cfg(test)]
fn weak_tag(body: &[u8], headers: &HeaderMap) -> [u8; 20] {
    let body = bytes::Bytes::copy_from_slice(body);
    crate::kept::Kept::validator(&http::Extensions::new(), &body, headers, false, Form::of(headers, false))
        .as_bytes()
        .try_into()
        .unwrap()
}

/// Whether a header line of an answer leaves it without a tag ([`tag`]): a tag or an encoding of
/// its own, a part of a body, or a `Cache-Control` that keeps it out of every cache or says it
/// never changes. In line in [`tag`], which asks it of every answer whose lines it searches: as a
/// function `tag` called, the lookup of `Cache-Control` became a call inside it and a compressed
/// page's request (`bench/request-cost`, `page-browser`) counted more than with it in line.
#[inline(always)]
fn untagged(headers: &HeaderMap) -> bool {
    // Keep this lookup separate from the many owned-name lookups in switch validation. Sharing
    // their out-of-line get_all cost the compressed page even when it offered no switch.
    static CACHE_CONTROL: header::HeaderName = header::CACHE_CONTROL;
    static UNTAGGED: [header::HeaderName; 3] = [header::ETAG, header::CONTENT_ENCODING, header::CONTENT_RANGE];
    UNTAGGED.iter().any(|name| headers.contains_key(name))
        || headers.get_all(&CACHE_CONTROL).iter().any(|line| {
            // The default says neither, and most answers have it: it is compared, not searched.
            // An immutable answer is never asked about again.
            *line != PRIVATE
                && (mentions_no_store(line.as_bytes())
                    || directives(line.as_bytes()).any(|d| d.trim_ascii().eq_ignore_ascii_case(b"immutable")))
        })
}

/// Whether a header line of this name is part of an answer's tag ([`tagged`]).
pub(crate) fn counts(name: &header::HeaderName) -> bool {
    name == header::CONTENT_TYPE || name.as_str().starts_with("corten-")
}

/// What an answer's lines say of the answer a cache holds under its tag, beside the lines that
/// count in the tag themselves ([`counts`]): whether a shared cache may hold it ([`shareable`]), and
/// whether it opts out of compression. Part of the tag, so two answers of the same bytes that
/// differ in it never stand for each other. A `304` to one visitor carries their `Set-Cookie` and
/// `private`, and a cache adds those to the answer the tag names (RFC 9111 4.3.4), leaving a CDN's
/// own caching header the `304` lacks as it was: so one visitor's tag is never that of an answer
/// given to everyone, nor the other way round. The copy in that visitor's browser has their tag,
/// and is answered `304`.
///
/// The usual answer, `private, no-cache`, is `Private`, which adds nothing to the hash.
#[derive(Clone, Copy)]
#[repr(u8)]
pub(crate) enum Form {
    Private = 0,
    PrivateOptedOut = 1,
    Shared = 2,
    SharedOptedOut = 3,
}

impl Form {
    /// How many there are, each its own place among a kept answer's tags.
    pub(crate) const COUNT: usize = 4;

    /// The form of an answer with these lines, settled ([`settle`]). A shared cache may hold it
    /// unless its `Cache-Control` is one line that says a plain `private` or `no-store`
    /// ([`bars_shared`]) and it has no caching header a CDN reads first; one that says nothing of
    /// caching once settled, a cache may hold by its own rules. `bare`: it is known to have none of
    /// a CDN's ([`crate::security::Applied::defer_document`] names every line it may have).
    #[inline]
    fn of(headers: &HeaderMap, bare: bool) -> Self {
        let mut lines = headers.get_all(header::CACHE_CONTROL).iter();
        let (private, opted_out) = match (lines.next(), lines.next()) {
            (None, _) => return Form::Shared,
            // The default, and most answers have it: compared, not searched.
            (Some(line), None) if *line == PRIVATE => (true, false),
            (Some(line), None) => (bars_shared(line), no_transform(std::iter::once(line))),
            (Some(_), Some(_)) => (false, no_transform(headers.get_all(header::CACHE_CONTROL).iter())),
        };
        let opted_out = cfg!(feature = "compress-rust") && opted_out;
        match (private && (bare || !has_cdn_caching(headers)), opted_out) {
            (true, false) => Form::Private,
            (true, true) => Form::PrivateOptedOut,
            (false, false) => Form::Shared,
            (false, true) => Form::SharedOptedOut,
        }
    }

    #[cfg(feature = "compress-rust")]
    fn opted_out(self) -> bool {
        matches!(self, Form::PrivateOptedOut | Form::SharedOptedOut)
    }
}

/// Whether a scope's lines ([`crate::security::Applied::lines`]) are beside the tag of an answer
/// they are given to: none leaves it untagged ([`untagged`]) and none is part of its tag
/// ([`counts`]), and then the [`Form`] they give it. Made only by [`BesideATag::of`], from the
/// lines it is given and by the two tests [`tag`] makes of an answer's lines, once for each scope when the router is built: so it is
/// true to the lines it is given whatever a later change makes them (that they are the scope's
/// own is `Scopes::new`'s, which makes both in one closure), and it is what lets `tag` make
/// neither test of an answer whose other lines are its scope's. No line a scope has today does
/// either, so it holds of every scope; where a line comes to, its scope's answers are searched
/// as any other's.
#[derive(Clone, Copy)]
pub(crate) struct BesideATag(Option<Form>);

impl BesideATag {
    pub(crate) fn of(lines: &HeaderMap) -> Self {
        let beside = !untagged(lines) && !lines.keys().any(counts);
        BesideATag(beside.then(|| Form::of(lines, false)))
    }

    #[cfg(test)]
    pub(crate) fn holds(self) -> bool {
        self.0.is_some()
    }
}

/// The tag from `hasher`, which has read the body with its length
/// ([`crate::kept::Kept::validator`]), and the headers that count, in the order the answer has them:
/// found among all of them, or, for an answer whose other lines are beside a tag (`ready`,
/// [`tag`]), its `Content-Type` alone, the one line of such an answer that can count.
pub(crate) fn tagged(mut hasher: std::hash::DefaultHasher, headers: &HeaderMap, ready: bool, form: Form) -> [u8; 20] {
    use std::hash::Hasher;
    let mut line = |name: &header::HeaderName, value: &HeaderValue| {
        hasher.write_usize(name.as_str().len());
        hasher.write(name.as_str().as_bytes());
        hasher.write_usize(value.len());
        hasher.write(value.as_bytes());
    };
    if ready {
        if let Some(kind) = headers.get(header::CONTENT_TYPE) {
            line(&header::CONTENT_TYPE, kind);
        }
    } else {
        for (name, value) in headers {
            if counts(name) {
                line(name, value);
            }
        }
    }
    // A 304 must not leave a previously coded body under a new Vary without Accept-Encoding, nor
    // one visitor's lines on an answer a shared cache gives everyone.
    if !matches!(form, Form::Private) {
        hasher.write_u8(form as u8);
    }
    let hash = hasher.finish();
    let mut tag = *b"W/\"0000000000000000\"";
    crate::ascii::hex(hash, (&mut tag[3..19]).try_into().expect("16 bytes"));
    tag
}

/// Whether an `If-None-Match` line names `opaque` (a tag with its quotes, `W/` aside), compared
/// weakly (RFC 9110 8.8.3.2), or is `*`. A line that does not parse names nothing.
pub(crate) fn names(line: &[u8], opaque: &[u8]) -> bool {
    line.trim_ascii() == b"*" || names_list::<false>(line, |tag| tag == opaque).unwrap_or(false)
}

/// Whether an `If-None-Match` line could name any tag: it is `*`, or [`names`] would compare at
/// least one tag in it. An empty line, commas alone or a list that does not parse where its
/// first tag should be names none, so no body is read to make a tag for it.
fn names_any(line: &[u8]) -> bool {
    line.trim_ascii() == b"*" || names_list::<false>(line, |_| true).unwrap_or(false)
}

/// A list in `If-Match` names this representation only by a strong tag. A malformed list is
/// distinct from a well-formed one naming another representation: another field line cannot
/// rescue it. The caller handles `*`, which must be the whole field.
pub(crate) fn names_strong(line: &[u8], etag: &[u8]) -> Option<bool> {
    names_list::<true>(line, |tag| tag == etag)
}

fn names_list<const STRONG: bool>(line: &[u8], is: impl Fn(&[u8]) -> bool) -> Option<bool> {
    let mut rest = line;
    let mut matched = false;
    loop {
        rest = rest.trim_ascii_start();
        while let [b',', tail @ ..] = rest {
            rest = tail.trim_ascii_start();
        }
        if rest.is_empty() {
            return Some(matched);
        }
        let weak = rest.starts_with(b"W/");
        if weak {
            rest = &rest[2..];
        }
        let [b'"', inner @ ..] = rest else { return None };
        let end = inner.iter().position(|&b| b == b'"')?;
        let (tag, after) = (&rest[..end + 2], inner[end + 1..].trim_ascii_start());
        // A tag ends at a comma or the end of the line.
        if !(after.is_empty() || after[0] == b',') {
            return None;
        }
        if STRONG && inner[..end].iter().any(|b| *b == b' ' || b.is_ascii_control()) {
            return None;
        }
        if is(tag) {
            if !STRONG {
                return Some(true);
            }
            matched |= !weak;
        }
        rest = after;
    }
}

/// Whether a `Cache-Control` line has `no-store` anywhere in it, as a reader that matches text
/// would find it (case aside).
pub(crate) fn mentions_no_store(line: &[u8]) -> bool {
    // Only where an `n` is: most lines have few.
    memchr::memchr2_iter(b'n', b'N', line).any(|at| line.get(at..at + 8).is_some_and(|w| w.eq_ignore_ascii_case(b"no-store")))
}

/// [`mentions_no_store`], for `private`: with a value (`private="set-cookie"`) or inside a quoted
/// one too, where [`says`] finds only the plain directive.
pub(crate) fn mentions_private(line: &[u8]) -> bool {
    memchr::memchr2_iter(b'p', b'P', line).any(|at| line.get(at..at + 7).is_some_and(|w| w.eq_ignore_ascii_case(b"private")))
}

/// Whether a failed answer's headers keep the page in its place out of every shared cache, and then
/// whether out of the browser's too: its `Cache-Control`, or a caching header a CDN reads first
/// ([`CDN_CACHING`]), names `private` or `no-store` on any of its lines, however a reader could find
/// it (`private="set-cookie"` and a `private` beside `public` included). A CDN's header speaks to
/// shared caches alone, so only a `no-store` in `Cache-Control` is the browser's too.
pub(crate) fn kept_from_shared(headers: &HeaderMap) -> Option<bool> {
    let (mut private, mut no_store) = (false, false);
    for (name, line) in headers {
        let line = line.as_bytes();
        if *name == header::CACHE_CONTROL {
            no_store |= mentions_no_store(line);
            private |= mentions_private(line);
        } else if CDN_CACHING.contains(&name.as_str()) {
            private |= mentions_no_store(line) || mentions_private(line);
        }
    }
    (private || no_store).then_some(no_store)
}

const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");

/// Whether a `Cache-Control` line says `no-store` and `private`, each as a directive without a
/// value (`no-store=1` is not one, and `private="set-cookie"` still lets a shared cache keep the
/// rest). Bytes, not text: the whitespace HTTP allows around a directive is ASCII.
pub(crate) fn says(line: &[u8]) -> Says {
    let mut says = Says::default();
    for d in directives(line) {
        let d = d.trim_ascii();
        says.no_store |= d.eq_ignore_ascii_case(b"no-store");
        says.private |= d.eq_ignore_ascii_case(b"private");
        // Only a directive long enough to name it needs its value split off.
        const MUST: &[u8] = b"must-understand";
        if d.len() >= MUST.len() {
            let name = d.split(|&b| b == b'=').next().unwrap_or(d).trim_ascii();
            says.must_understand |= name.eq_ignore_ascii_case(MUST);
        }
    }
    says
}

/// What a `Cache-Control` line plainly says, of what decides whether an answer may be kept.
#[derive(Default)]
pub(crate) struct Says {
    pub(crate) no_store: bool,
    pub(crate) private: bool,
    pub(crate) must_understand: bool,
}

/// A `Cache-Control` line's directives, split at the commas outside a quoted value
/// (`no-cache="a, b"` is one directive, RFC 9110 5.6.4).
fn directives(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    split_unquoted(line, b',')
}

/// `line` split at each `at` outside a quoted string, a backslash escaping the byte after it
/// inside one (RFC 9110 5.6.4): a list's elements at `,`, an element's parameters at `;`.
pub(crate) fn split_unquoted(line: &[u8], at: u8) -> impl Iterator<Item = &[u8]> {
    let mut quotes = Quotes::default();
    line.split(move |&b| quotes.separator(b, at))
}

#[derive(Default)]
struct Quotes {
    open: bool,
    escaped: bool,
}

impl Quotes {
    fn separator(&mut self, b: u8, at: u8) -> bool {
        if self.escaped {
            self.escaped = false;
        } else if self.open && b == b'\\' {
            self.escaped = true;
        } else if b == b'"' {
            self.open = !self.open;
        } else if b == at && !self.open {
            return true;
        }
        false
    }
}

fn directive_name(directive: &[u8]) -> &[u8] {
    directive.split(|&b| b == b'=').next().unwrap_or(directive).trim_ascii()
}

// Each restrictive policy, with and without the independent compression opt-out. Neither
// form copies a lifetime (or any other directive) from the answer being narrowed.
const REVALIDATE: (HeaderValue, HeaderValue) = (PRIVATE, HeaderValue::from_static("private, no-cache, no-transform"));
const PRIVATE_NEVER: (HeaderValue, HeaderValue) = (PRIVATE_NO_STORE, HeaderValue::from_static("private, no-store, no-transform"));
const NEVER: (HeaderValue, HeaderValue) = (NO_STORE, HeaderValue::from_static("no-store, no-transform"));

/// Enforce `no-store` without changing this representation's compression opt-out.
pub(crate) fn enforce_no_store(headers: &mut HeaderMap) {
    restrict(headers, NEVER);
}

/// Make an answer private without dropping its storage or compression opt-out.
pub(crate) fn restrict_private(headers: &mut HeaderMap, kept_out: bool) {
    if kept_out {
        restrict(headers, PRIVATE_NEVER);
        return;
    }
    let mut entry = headers.entry(header::CACHE_CONTROL);
    // A refused file's lone revalidation line has neither opt-out.
    if let header::Entry::Occupied(e) = &mut entry {
        if e.get() == "no-cache" && e.iter().nth(1).is_none() {
            *e.get_mut() = PRIVATE;
            return;
        }
    }
    let no_store = matches!(&entry, header::Entry::Occupied(e) if e.iter().any(|line| mentions_no_store(line.as_bytes())));
    restrict_entry(entry, if no_store { PRIVATE_NEVER } else { REVALIDATE });
}

fn restrict(headers: &mut HeaderMap, policy: (HeaderValue, HeaderValue)) {
    restrict_entry(headers.entry(header::CACHE_CONTROL), policy);
}

#[inline]
fn restrict_entry(entry: header::Entry<'_, HeaderValue>, (ordinary, opted_out): (HeaderValue, HeaderValue)) {
    match entry {
        header::Entry::Vacant(entry) => {
            entry.insert(ordinary);
        }
        header::Entry::Occupied(mut entry) => {
            if entry.get() == ordinary && entry.iter().nth(1).is_none() {
                return;
            }
            if entry.get() == "no-cache" && entry.iter().nth(1).is_none() {
                *entry.get_mut() = ordinary;
                return;
            }
            let policy = if no_transform(entry.iter()) { opted_out } else { ordinary };
            entry.insert(policy);
        }
    }
}

/// RFC 9110 section 5.2: multiple lines have the semantics of their comma-joined value,
/// even when the boundary is inside a quoted extension. Borrow the first line and leave
/// the rest to the caller unless an open quote requires joining across the boundary.
fn field_value<'a>(
    first: &'a HeaderValue,
    rest: &mut std::iter::Peekable<impl Iterator<Item = &'a HeaderValue>>,
) -> Cow<'a, [u8]> {
    let bytes = first.as_bytes();
    if rest.peek().is_none() || !bytes.contains(&b'"') {
        return Cow::Borrowed(bytes);
    }
    let mut quotes = Quotes::default();
    for &b in bytes {
        quotes.separator(b, b',');
    }
    if !quotes.open {
        return Cow::Borrowed(bytes);
    }
    let mut value = bytes.to_vec();
    for line in rest {
        value.extend_from_slice(b", ");
        value.extend_from_slice(line.as_bytes());
    }
    Cow::Owned(value)
}

// RFC 9111 section 5.2.2.6 defines no argument for this directive.
fn forbids_transform(member: &[u8]) -> bool {
    member.trim_ascii().eq_ignore_ascii_case(b"no-transform")
}

pub(crate) fn no_transform<'a>(lines: impl Iterator<Item = &'a HeaderValue>) -> bool {
    let mut quotes = Quotes::default();
    for line in lines {
        let continued = quotes.open;
        // A line without either spelling of the f in no-transform or a quote can neither
        // name the directive nor open a quoted continuation on the next line, unless the
        // previous line already opened one.
        if !continued && (*line == PRIVATE || memchr::memchr3(b'f', b'F', b'"', line.as_bytes()).is_none()) {
            continue;
        }
        // The virtual ", " between lines consumes a pending escape without closing a quote.
        quotes.escaped = false;
        let mut members = line.as_bytes().split(|&b| quotes.separator(b, b','));
        if continued {
            // This member contains a quote from an earlier line, so it cannot be bare.
            members.next();
        }
        if members.any(forbids_transform) {
            return true;
        }
    }
    false
}

/// Keep directives starting on the first line for the browser alone. Of directives starting
/// later only a compression opt-out survives; quoted continuations are not new directives.
/// Written into a buffer of its exact length, measured by the same walk first: one allocation, where
/// a growing vector is that, two reallocations and the shared record of a buffer with room.
fn private<'a>(field: &[u8], first_len: usize, rest: impl Iterator<Item = &'a HeaderValue>) -> HeaderValue {
    const START: &[u8] = b"private";
    const OPT_OUT: &[u8] = b", no-transform";
    let mut len = START.len();
    let (kept_opt_out, open) = browser_directives(field, first_len, |part| len += part.len());
    // Never send a partial page with a malformed quoted value hiding later cache directives.
    if open {
        return HeaderValue::from_static(if kept_opt_out { "private, no-transform" } else { "private" });
    }
    let opted_out = !kept_opt_out && no_transform(rest);
    let mut out = Vec::with_capacity(len + if opted_out { OPT_OUT.len() } else { 0 });
    out.extend_from_slice(START);
    browser_directives(field, first_len, |part| out.extend_from_slice(part));
    if opted_out {
        out.extend_from_slice(OPT_OUT);
    }
    debug_assert_eq!(out.len(), out.capacity());
    HeaderValue::try_from(out).unwrap_or(PRIVATE)
}

/// What [`private`] keeps after its `private`, each part given to `put` in order: every directive
/// starting on the first line but `public` and `s-maxage`, and a later line's compression opt-out
/// where none was kept. Returns whether it kept an opt-out and whether a quoted value was left open.
fn browser_directives(field: &[u8], first_len: usize, mut put: impl FnMut(&[u8])) -> (bool, bool) {
    let mut start = 0;
    let mut kept_opt_out = false;
    let mut quotes = Quotes::default();
    for raw in field.split(|&b| quotes.separator(b, b',')) {
        let first = start < first_len;
        start += raw.len() + 1;
        let directive = raw.trim_ascii();
        let name = directive_name(directive);
        if first && !directive.is_empty() && !name.eq_ignore_ascii_case(b"public") && !name.eq_ignore_ascii_case(b"s-maxage") {
            put(b", ");
            put(directive);
            kept_opt_out |= forbids_transform(directive);
        } else if !first && !kept_opt_out && forbids_transform(directive) {
            put(b", no-transform");
            kept_opt_out = true;
        }
    }
    (kept_opt_out, quotes.open)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::response::IntoResponse;

    #[test]
    fn a_session_cookie_settles_the_cache_decision_without_authorization() {
        let mut headers = HeaderMap::new();
        assert!(!Credentials::read(&headers).personal(|| false));
        assert!(Credentials::read(&headers).personal(|| true));
        headers.insert(header::COOKIE, HeaderValue::from_static("corten-zone=America/Chicago"));
        assert!(!Credentials::read(&headers).personal(|| false));
        assert!(Credentials::read(&headers).personal(|| true));
        headers.append(header::COOKIE, HeaderValue::from_static("session=abc"));
        assert!(Credentials::read(&headers).personal(|| panic!("the extra cookie settles it")));
        headers.insert(header::COOKIE, HeaderValue::from_static("session=abc"));
        assert!(Credentials::read(&headers).personal(|| panic!("the session cookie settles it")));
    }

    /// Only a head of one line, its `Host`, skips the lookups; the credentials of one are no one's.
    #[test]
    fn a_head_of_its_host_alone_has_no_credentials_to_look_up() {
        let line = |name: header::HeaderName, value: &'static str| (name, HeaderValue::from_static(value));
        let head = |lines: &[(header::HeaderName, HeaderValue)]| {
            let mut headers = HeaderMap::new();
            for (name, value) in lines {
                headers.append(name, value.clone());
            }
            headers
        };
        let host = line(header::HOST, "localhost");
        let alone = head(std::slice::from_ref(&host));
        assert!(host_alone(&alone));
        let credentials = Credentials::read(&alone);
        assert!(!credentials.has_cookie());
        assert!(!credentials.personal(|| panic!("a head of its Host alone has no Authorization")));
        let page = credentials.for_error_page(&alone);
        assert!(page.cookie.is_none() && page.authorization.is_none());
        for lines in [
            vec![],
            vec![line(header::ACCEPT_ENCODING, "gzip")],
            vec![line(header::AUTHORIZATION, "Bearer t")],
            vec![host.clone(), host.clone()],
            vec![host.clone(), line(header::ACCEPT_ENCODING, "gzip")],
            vec![line(header::ACCEPT_ENCODING, "gzip"), host.clone()],
        ] {
            assert!(!host_alone(&head(&lines)), "{lines:?}");
        }
        for lines in [vec![line(header::AUTHORIZATION, "Bearer t")], vec![host.clone(), line(header::AUTHORIZATION, "Bearer t")]]
        {
            let headers = head(&lines);
            let credentials = Credentials::read(&headers);
            assert!(credentials.personal(|| headers.contains_key(header::AUTHORIZATION)), "{lines:?}");
            assert_eq!(credentials.for_error_page(&headers).authorization, Some(HeaderValue::from_static("Bearer t")));
        }
        let cookie = head(&[host, line(header::COOKIE, "session=abc")]);
        let credentials = Credentials::read(&cookie);
        assert!(credentials.has_cookie() && credentials.personal(|| false));
        assert_eq!(credentials.for_error_page(&cookie).cookie, Some(HeaderValue::from_static("session=abc")));
    }

    fn seen() -> Seen {
        Seen { credentials: false, caller: false, partial: false, nonce: false, dev: false }
    }

    #[test]
    fn making_an_answer_private_keeps_restrictions_from_every_cache_control_line() {
        for (lines, kept_out, expected) in [
            (&[][..], false, "private, no-cache"),
            (&[][..], true, "private, no-store"),
            (&["public, no-transform", "note=\"NO-STORE\""], false, "private, no-store, no-transform"),
            (&["public", "max-age=60"], false, "private, no-cache"),
            (&["no-cache"], false, "private, no-cache"),
            (&["no-cache"], true, "private, no-store"),
            (&["no-cache", "no-transform, no-store"], false, "private, no-store, no-transform"),
            (&["private, no-store", "no-transform"], true, "private, no-store, no-transform"),
        ] {
            let mut headers = HeaderMap::new();
            for &line in lines {
                headers.append(header::CACHE_CONTROL, HeaderValue::from_static(line));
            }
            restrict_private(&mut headers, kept_out);
            assert_eq!(headers.get_all(header::CACHE_CONTROL).iter().count(), 1);
            assert_eq!(headers[header::CACHE_CONTROL], expected);
        }
    }

    /// The `Cache-Control` shapes the two checks below read: none, one line, several, a quoted
    /// value left open across lines, `no-store` in a value, a compression opt-out on the first line
    /// or a later one, `must-understand`, and a byte that is not text on a later line.
    const SHAPES: &[&[&[u8]]] = &[
        &[],
        &[b"public, max-age=60"],
        &[b"private, no-cache"],
        &[b"private, no-store"],
        &[b"public, s-maxage=600, max-age=60, stale-while-revalidate=30"],
        &[b"PUBLIC, Max-Age=60, NO-TRANSFORM"],
        &[b"public, max-age=60", b"no-transform"],
        &[b"public, max-age=60", b"must-understand, no-store"],
        &[b"public, max-age=60, ext=\"a, no-store\""],
        &[b"public, max-age=60, ext=\"start", b"no-transform, end\""],
        &[b"public, max-age=60, ext=\"start", b"end\", no-transform"],
        &[b"max-age=60, no-store=1", b"note=\"NO-STORE\""],
        &[b"public, max-age=60", b"note=\xff\xfe"],
        &[b", , public,,max-age=60 ,"],
    ];

    /// A personal answer's policy is read and replaced through one lookup ([`restrict_private`]),
    /// where `settle` read it through `get_all` and replaced it through another: every field, value
    /// and place among the answer's other fields comes out as it did.
    #[test]
    fn a_personal_policy_read_in_one_lookup_is_what_two_lookups_made() {
        for &lines in SHAPES {
            let mut headers = HeaderMap::new();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html"));
            for &line in lines {
                headers.append(header::CACHE_CONTROL, HeaderValue::from_bytes(line).unwrap());
            }
            headers.insert(header::SET_COOKIE, HeaderValue::from_static("seen=1"));
            headers.insert(header::VARY, HeaderValue::from_static("accept"));
            let mut before = headers.clone();
            let no_store = before.get_all(header::CACHE_CONTROL).iter().any(|line| mentions_no_store(line.as_bytes()));
            restrict(&mut before, if no_store { PRIVATE_NEVER } else { REVALIDATE });
            restrict_private(&mut headers, false);
            assert_eq!(headers.iter().collect::<Vec<_>>(), before.iter().collect::<Vec<_>>(), "{lines:?}");
        }
    }

    /// [`private`] measures what it keeps before it writes it, into a buffer of that length; the
    /// vector it wrote into as it grew gives the same bytes for every shape of field a partial reads.
    #[test]
    fn the_browser_policy_written_to_its_length_is_the_one_written_as_it_grew() {
        fn grown<'a>(field: &[u8], first_len: usize, rest: impl Iterator<Item = &'a HeaderValue>) -> HeaderValue {
            let mut out = b"private".to_vec();
            let mut start = 0;
            let mut kept_opt_out = false;
            let mut quotes = Quotes::default();
            for raw in field.split(|&b| quotes.separator(b, b',')) {
                let first = start < first_len;
                start += raw.len() + 1;
                let directive = raw.trim_ascii();
                let name = directive_name(directive);
                if first
                    && !directive.is_empty()
                    && !name.eq_ignore_ascii_case(b"public")
                    && !name.eq_ignore_ascii_case(b"s-maxage")
                {
                    out.extend_from_slice(b", ");
                    out.extend_from_slice(directive);
                    kept_opt_out |= forbids_transform(directive);
                } else if !first && !kept_opt_out && forbids_transform(directive) {
                    out.extend_from_slice(b", no-transform");
                    kept_opt_out = true;
                }
            }
            if quotes.open {
                return HeaderValue::from_static(if kept_opt_out { "private, no-transform" } else { "private" });
            }
            if !kept_opt_out && no_transform(rest) {
                out.extend_from_slice(b", no-transform");
            }
            HeaderValue::try_from(out).unwrap_or(PRIVATE)
        }

        let mut read = 0;
        for &lines in SHAPES {
            let lines: Vec<HeaderValue> = lines.iter().map(|&line| HeaderValue::from_bytes(line).unwrap()).collect();
            // A partial reads only a first line that is text (`settle`).
            let Some(Ok(text)) = lines.first().map(HeaderValue::to_str) else { continue };
            let mut rest = lines[1..].iter().peekable();
            let field = field_value(&lines[0], &mut rest);
            let ours = private(&field, text.len(), rest);
            let mut rest = lines[1..].iter().peekable();
            let field = field_value(&lines[0], &mut rest);
            assert_eq!(ours, grown(&field, text.len(), rest), "{lines:?}");
            read += 1;
        }
        assert_eq!(read, SHAPES.len() - 1, "every shape with a line");
    }

    /// [`tag`] compares a `Cache-Control` line with the default before it searches the line for
    /// what would leave the answer untagged: the default says neither.
    #[test]
    fn the_default_cache_control_says_nothing_that_leaves_an_answer_untagged() {
        let line = PRIVATE;
        let line = line.as_bytes();
        assert!(!mentions_no_store(line));
        assert!(!directives(line).any(|d| d.trim_ascii().eq_ignore_ascii_case(b"immutable")));
    }

    #[test]
    fn the_quick_no_store_search_agrees_with_the_plain_one() {
        for line in [
            "no-store",
            "No-Store",
            "private, no-store=1",
            "private, NO-STOREx",
            "nnno-store",
            "private, no-cache",
            "no-stor",
            "n",
            "",
            "public, max-age=60, no-cache=\"no-store\"",
        ] {
            let plain = line.as_bytes().windows(8).any(|w| w.eq_ignore_ascii_case(b"no-store"));
            assert_eq!(mentions_no_store(line.as_bytes()), plain, "{line}");
        }
    }

    #[test]
    fn a_private_is_found_wherever_a_reader_could_find_it() {
        for line in ["private", "public, PRIVATE", "Private=\"set-cookie\"", "note=\"a, private\"", "pprivate"] {
            assert!(mentions_private(line.as_bytes()), "{line}");
        }
        for line in ["", "p", "privat", "public, max-age=60, proxy-revalidate", "no-store"] {
            assert!(!mentions_private(line.as_bytes()), "{line}");
        }
    }

    #[test]
    fn if_none_match_names_a_tag_weakly_in_a_list_that_parses() {
        let ours = br#""0123456789abcdef""#;
        for line in [r#""0123456789abcdef""#, r#"W/"0123456789abcdef""#, r#" "a" ,, W/"b",  "0123456789abcdef" "#, "*", " * "] {
            assert!(names(line.as_bytes(), ours), "{line}");
        }
        for line in [
            "",
            ",",
            r#""a""#,
            r#""0123456789abcdef"x"#,
            r#""a" "0123456789abcdef""#,
            r#"w/"0123456789abcdef""#,
            r#""0123456789abcdef"#,
            "0123456789abcdef",
            r#"*, "a""#,
        ] {
            assert!(!names(line.as_bytes(), ours), "{line}");
        }
        let tag = weak_tag(b"body", &HeaderMap::new());
        assert_eq!((&tag[..3], tag[19]), (&b"W/\""[..], b'"'));
        assert_eq!(tag, weak_tag(b"body", &HeaderMap::new()), "one key per process");
        assert_ne!(tag, weak_tag(b"bodz", &HeaderMap::new()));
        // The body's type and the runtime's headers count, each name with its value; others do not.
        let with = |pairs: &[(&'static str, &'static str)]| {
            let mut headers = HeaderMap::new();
            for (name, value) in pairs {
                headers.append(*name, HeaderValue::from_static(value));
            }
            weak_tag(b"body", &headers)
        };
        assert_eq!(with(&[("x-request-id", "1")]), tag);
        assert_ne!(with(&[("content-type", "text/html")]), with(&[("content-type", "text/csv")]));
        assert_ne!(with(&[("corten-notice", "m=Saved")]), tag);
        assert_ne!(with(&[("corten-location", "/a")]), with(&[("corten-location", "/b")]));
        assert_ne!(with(&[("corten-page", "1")]), with(&[("corten-patch", "1")]));
    }

    /// The bytes and the key words the folds below were worked out for.
    fn folded_body(len: usize) -> Vec<u8> {
        (0..len).map(|i| (31 * i + 7 * (i / 256) + 1) as u8).collect()
    }

    /// Worked out in Python from the definition in the UMAC paper (sections 4.2 and 5), not by
    /// this code: the first block of 12,077 bytes, its second cut to 1, 9 and 16 bytes and whole,
    /// its third cut to 1, and its last, of 813.
    #[test]
    fn a_block_folds_to_the_two_passes_of_the_umac_paper() {
        let key = std::array::from_fn(|i| 0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(i as u64 + 1));
        let body = folded_body(12_077);
        for (block, folded) in [
            (0..1024, "00fd248c5994b109421f18e317367eb000c8f00fb9af6ea56937e60358fe1090"),
            (1024..1025, "34d070734cee1997c38b2082d3925925306e2459af4555282656990f0f8a3b67"),
            (1024..1033, "4ec420131801482a8f19ef73132a3023bc952400e7428c09b67136f38eb8e862"),
            (1024..1040, "4eecc0b8e04c8146da123f72a2062e19bc45cb11ff3ad325d4cbcf5265cfd754"),
            (1024..2048, "00adaa74376b09a49f7867c3a85617ae00784cace765ebb36dd875f8ee2f28c8"),
            (2048..2049, "ccf4bb4be08e3c33ca8b2082d392592560b7ba09d7869a603356990f0f8a3b67"),
            (11264..12077, "fa00facb64805b11f5fea726524da661c883c94d2a9729d650d0b0b5d2f4a62f"),
        ] {
            let hex: String = fold(&body[block.clone()], &key).iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(hex, folded, "{block:?}");
        }
    }

    /// A body under 1,024 bytes is hashed as it is; a longer one's folds are, block by block. The
    /// length is before either.
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn a_long_body_is_tagged_by_its_folds_and_a_short_one_by_its_bytes() {
        use std::hash::{BuildHasher, Hasher};
        for len in [0, 1023, 1024, 1025, 2049, 12_077] {
            let body = folded_body(len);
            let mut hasher = TAG_KEY.hash.build_hasher();
            hasher.write_usize(len);
            if len < 1024 {
                hasher.write(&body);
            } else {
                body.chunks(1024).for_each(|block| hasher.write(&fold(block, &TAG_KEY.fold)));
            }
            assert_eq!(TAG_KEY.read(&body).finish(), hasher.finish(), "{len}");
        }
    }

    #[test]
    fn a_long_body_s_tag_changes_with_any_byte_its_order_and_its_length() {
        let tag = |body: &[u8]| weak_tag(body, &HeaderMap::new());
        for len in [1023, 1024, 1025, 1033, 1039, 1040, 2048, 2049, 12_077] {
            let body = folded_body(len);
            let whole = tag(&body);
            // The first and the last byte, each side of a word, a pair and a block, and those of
            // the last pair, which zeros fill.
            for at in [0, 7, 8, 15, 16, 1023, 1024, 1039, 1040, 2047, 2048, len - len % 16, len - 1] {
                if at < len {
                    let mut other = body.clone();
                    other[at] ^= 1;
                    assert_ne!(tag(&other), whole, "byte {at} of {len}");
                }
            }
            // Two words, two pairs of words and two blocks, each in the other's place.
            for size in [8, 16, 1024] {
                if len >= 2 * size {
                    let mut other = body.clone();
                    let (a, b) = other[..2 * size].split_at_mut(size);
                    a.swap_with_slice(b);
                    assert_ne!(other, body);
                    assert_ne!(tag(&other), whole, "the first two {size} bytes of {len}");
                }
            }
            // The zeros a last block is filled with are not the body's.
            let longer = [&body[..], &[0]].concat();
            assert_ne!(tag(&longer), whole, "{len} and a zero");
        }
    }

    /// The `Cache-Control` sent for a response with `cache` (from a [`Cache`] when `typed`).
    fn settled(cache: Option<&'static str>, typed: bool, seen: Seen, cookie: bool) -> String {
        let mut res = "x".into_response();
        if let Some(cache) = cache {
            res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
        }
        if typed {
            res.extensions_mut().insert(Typed::for_test());
        }
        if cookie {
            res.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_static("a=b"));
        }
        settle(&mut res, seen, "/x", true);
        res.headers()[header::CACHE_CONTROL].to_str().unwrap().to_string()
    }

    #[test]
    fn unmarked_file_policies_do_not_share_personal_or_keyed_answers() {
        for policy in [HeaderValue::from_static("no-cache"), crate::assets::IMMUTABLE] {
            for (request, cookie, keyed) in [
                (seen(), true, false),
                (Seen { nonce: true, ..seen() }, false, false),
                (Seen { caller: true, ..seen() }, false, false),
                (seen(), false, true),
            ] {
                let mut res = "x".into_response();
                res.headers_mut().insert(header::CACHE_CONTROL, policy.clone());
                for name in CDN_CACHING {
                    res.headers_mut().insert(name, HeaderValue::from_static("public"));
                }
                if cookie {
                    res.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_static("a=b"));
                }
                if keyed {
                    res.extensions_mut().insert(Unrepeatable);
                }
                settle(&mut res, request, "/x", true);
                assert_eq!(res.headers().get_all(header::CACHE_CONTROL).iter().collect::<Vec<_>>(), ["private, no-cache"]);
                for name in CDN_CACHING {
                    assert!(!res.headers().contains_key(name), "{name} survived {policy:?}");
                }
            }
        }
    }

    /// An answer at a URL that names it keeps its year with a request's cookies, but not with a
    /// caller read, a cookie it sets or the request's nonce, and a client navigation is the
    /// browser's alone.
    #[test]
    fn a_named_answer_ignores_only_the_requests_credentials() {
        let named = |seen: Seen, cookie: bool| {
            let mut res = "x".into_response();
            Cache::immutable().apply(&mut res);
            if cookie {
                res.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_static("a=b"));
            }
            settle(&mut res, seen, "/x", true);
            let vary = res.headers().get(header::VARY).map(|v| v.to_str().unwrap().to_string());
            (res.headers()[header::CACHE_CONTROL].to_str().unwrap().to_string(), vary)
        };
        let year = "public, max-age=31536000, immutable".to_string();
        assert_eq!(named(seen(), false), (year.clone(), None));
        assert_eq!(named(Seen { credentials: true, ..seen() }, false), (year, None), "the URL says what it is");
        assert_eq!(named(Seen { caller: true, credentials: true, ..seen() }, false).0, "private, no-cache");
        assert_eq!(named(seen(), true).0, "private, no-cache", "it sets a cookie");
        assert_eq!(named(Seen { nonce: true, ..seen() }, false).0, "private, no-cache");
        assert_eq!(named(Seen { partial: true, ..seen() }, false).0, "private, max-age=31536000, immutable");
    }

    #[test]
    fn the_header_says_what_was_asked() {
        let minute = Duration::from_secs(60);
        assert_eq!(Cache::public(minute).header(), "public, max-age=60");
        assert_eq!(
            Cache::public(minute).stale_while_revalidate(Duration::from_secs(600)).header(),
            "public, max-age=60, stale-while-revalidate=600"
        );
        assert_eq!(Cache::public(Duration::from_millis(1500)).header(), "public, max-age=1", "whole seconds");
        assert_eq!(Cache::no_store().stale_while_revalidate(minute).header(), "private, no-store");
        let day = Duration::from_secs(86_400);
        assert_eq!(Cache::public(minute).shared(day).header(), "public, max-age=60, s-maxage=86400");
        assert_eq!(
            Cache::public(minute).stale_while_revalidate(Duration::from_secs(3600)).shared(day).header(),
            "public, max-age=60, s-maxage=86400, stale-while-revalidate=3600",
            "in either order"
        );
        assert_eq!(Cache::no_store().shared(day).header(), "private, no-store");
        assert_eq!(
            Cache::public(minute).stale_if_error(day).stale_while_revalidate(minute).header(),
            "public, max-age=60, stale-while-revalidate=60, stale-if-error=86400",
            "in either order"
        );
        assert_eq!(
            Cache::public(minute).stale_while_revalidate(minute).stale_if_error(day).shared(day).header(),
            "public, max-age=60, s-maxage=86400, stale-while-revalidate=60, stale-if-error=86400",
            "each keeps the others"
        );
        assert_eq!(
            Cache::public(minute).stale_if_error(day).shared(day).header(),
            "public, max-age=60, s-maxage=86400, stale-if-error=86400"
        );
        assert_eq!(
            Cache::public(minute).shared(day).stale_while_revalidate(minute).stale_if_error(day).header(),
            "public, max-age=60, s-maxage=86400, stale-while-revalidate=60, stale-if-error=86400",
            "neither stale window drops a shared age set before it"
        );
        assert_eq!(Cache::public(minute).stale_if_error(Duration::ZERO).header(), "public, max-age=60", "0 is left out");
        assert_eq!(Cache::no_store().stale_if_error(day).header(), "private, no-store");
        assert_eq!(Cache::immutable().stale_if_error(day).header(), "public, max-age=31536000, immutable");
        // The longest it writes, every number twenty digits, fills what it is written in.
        let most = Duration::from_secs(u64::MAX);
        let longest = Cache::public(most).shared(most).stale_while_revalidate(most).stale_if_error(most).header();
        let n = u64::MAX;
        let text = format!("public, max-age={n}, s-maxage={n}, stale-while-revalidate={n}, stale-if-error={n}");
        assert_eq!((longest.to_str().ok(), text.len()), (Some(text.as_str()), LONGEST));
    }

    /// The windows the app keeps an answer past its lifetime for are the header's; none with
    /// `s-maxage`, which forbids a shared cache to give it stale, and none for an answer at a URL
    /// that names its content.
    #[test]
    fn the_stale_windows_the_app_keeps_by_are_the_header_s_but_under_s_maxage() {
        let (minute, day) = (Duration::from_secs(60), Duration::from_secs(86_400));
        let windows = |cache: Cache| (cache.typed().stale(), cache.typed().if_error());
        assert_eq!(windows(Cache::public(minute)), (0, 0));
        assert_eq!(windows(Cache::public(minute).stale_while_revalidate(minute).stale_if_error(day)), (60, 86_400));
        assert_eq!(windows(Cache::public(minute).stale_if_error(day).shared(day)), (0, 0));
        assert_eq!(windows(Cache::public(minute).shared(day).stale_while_revalidate(minute)), (0, 0));
        assert_eq!(windows(Cache::immutable().stale_if_error(day)), (0, 0));
        let far = Duration::from_secs(u64::from(u32::MAX) + 7);
        assert_eq!(windows(Cache::public(minute).stale_if_error(far)), (0, u64::from(u32::MAX)), "held to 32 bits");
    }

    #[test]
    fn a_response_is_shared_only_when_nothing_makes_it_personal() {
        const PUBLIC: &str = "public, max-age=60, s-maxage=600, stale-while-revalidate=30";
        let public = Some(PUBLIC);
        assert_eq!(settled(None, false, seen(), false), "private, no-cache", "the default");
        assert_eq!(settled(public, true, seen(), false), PUBLIC);
        let partial = Seen { partial: true, ..seen() };
        assert_eq!(settled(public, true, partial, false), "private, max-age=60, stale-while-revalidate=30");
        assert_eq!(settled(Some("max-age=60"), true, Seen { partial: true, ..seen() }, false), "private, max-age=60");
        assert_eq!(settled(public, true, Seen { credentials: true, ..seen() }, false), "private, no-cache");
        for seen in [Seen { credentials: true, ..seen() }, Seen { partial: true, ..seen() }] {
            assert_eq!(settled(public, false, seen, false), PUBLIC, "Corten's own header (a file's) is its choice");
        }
        for typed in [true, false] {
            assert_eq!(settled(public, typed, Seen { caller: true, ..seen() }, false), "private, no-cache", "it read a caller");
        }
        for typed in [true, false] {
            assert_eq!(settled(public, typed, Seen { nonce: true, ..seen() }, false), "private, no-cache");
            assert_eq!(settled(public, typed, Seen { nonce: true, dev: true, ..seen() }, false), "private, no-cache");
            assert_eq!(settled(public, typed, seen(), true), "private, no-cache", "it sets a cookie");
        }
        assert_eq!(settled(Some("Private, max-age=60"), true, Seen { nonce: true, ..seen() }, true), "Private, max-age=60");
        assert_eq!(settled(Some("no-store"), true, Seen { caller: true, ..seen() }, true), "private, no-store");
    }

    /// A page that drew a submit key for this request ([`Unrepeatable`]) is the browser's alone
    /// and asked about again, whoever set its header: a plain `private` with a lifetime goes out
    /// `private, no-cache`, and a `no-store` goes out `private, no-store`, with no lifetime beside
    /// it and `private` since some CDNs keep an answer that says only `no-store`.
    #[test]
    fn an_answer_that_drew_a_submit_key_is_not_shared() {
        let drawn = |cache: Option<Cache>, lines: &[&'static str], seen: Seen| {
            let mut res = "x".into_response();
            res.extensions_mut().insert(Unrepeatable);
            if let Some(cache) = cache {
                cache.apply(&mut res);
            }
            for line in lines {
                res.headers_mut().append(header::CACHE_CONTROL, HeaderValue::from_static(line));
            }
            settle(&mut res, seen, "/x", true);
            let lines: Vec<_> =
                res.headers().get_all(header::CACHE_CONTROL).iter().map(|v| v.to_str().unwrap().to_string()).collect();
            lines.join(" | ")
        };
        let minute = Duration::from_secs(60);
        for (partial, dev) in [(false, false), (true, false), (false, true)] {
            let asked = || Seen { partial, dev, ..seen() };
            assert_eq!(drawn(Some(Cache::public(minute).shared(minute * 60)), &[], asked()), "private, no-cache");
            assert_eq!(drawn(Some(Cache::immutable()), &[], asked()), "private, no-cache", "its URL does not name a new key");
            assert_eq!(drawn(None, &["public, max-age=60"], asked()), "private, no-cache", "a header written by hand");
        }
        assert_eq!(drawn(None, &[], seen()), "private, no-cache", "the default");
        for partial in [false, true] {
            let asked = || Seen { partial, ..seen() };
            assert_eq!(drawn(None, &["private, max-age=60"], asked()), "private, no-cache", "a lifetime the app gave it");
            assert_eq!(drawn(None, &["private, no-store=1"], asked()), "private, no-store", "a no-store with a value");
            assert_eq!(
                drawn(None, &["private, no-store, max-age=60"], asked()),
                "private, no-store",
                "a no-store with a lifetime"
            );
        }
        assert_eq!(drawn(None, &["private, no-store"], seen()), "private, no-store", "already private");
        // Every way a `no-store` goes out keeps the browser out and says `private` to a CDN.
        assert_eq!(drawn(Some(Cache::no_store()), &[], seen()), "private, no-store", "NoStore");
        assert_eq!(drawn(None, &["no-store"], seen()), "private, no-store", "written by hand");
        assert_eq!(drawn(None, &["no-store", "max-age=0"], seen()), "private, no-store", "on two lines");
        assert_eq!(drawn(None, &["no-store, community=\"x\""], seen()), "private, no-store", "beside a quoted value");
        assert_eq!(drawn(None, &["no-store, must-understand"], seen()), "private, no-store", "beside must-understand");
        assert_eq!(drawn(None, &["public, no-store"], seen()), "private, no-store", "beside public");
        assert_eq!(drawn(None, &["no-store"], Seen { caller: true, ..seen() }), "private, no-store", "and a caller read");
    }

    #[test]
    fn a_shared_lifetime_is_only_for_shared_caches() {
        let send = |seen: Seen| {
            let cache = Cache::public(Duration::from_secs(60)).shared(Duration::from_secs(86_400));
            let mut res = (cache, "x").into_response();
            settle(&mut res, seen, "/x", true);
            res.headers()[header::CACHE_CONTROL].to_str().unwrap().to_string()
        };
        assert_eq!(send(seen()), "public, max-age=60, s-maxage=86400");
        assert_eq!(send(Seen { partial: true, ..seen() }), "private, max-age=60", "the browser's lifetime only");
        let stale =
            Cache::public(Duration::from_secs(60)).shared(Duration::from_secs(600)).stale_if_error(Duration::from_secs(3600));
        let mut res = (stale, "x").into_response();
        settle(&mut res, Seen { partial: true, ..seen() }, "/x", true);
        assert_eq!(
            res.headers()[header::CACHE_CONTROL],
            "private, max-age=60, stale-if-error=3600",
            "the browser's cache may use it too"
        );
        for seen in [Seen { credentials: true, ..seen() }, Seen { caller: true, ..seen() }, Seen { nonce: true, ..seen() }] {
            assert_eq!(send(seen), "private, no-cache");
        }
    }

    #[test]
    fn only_a_plain_page_line_takes_the_cookie_in_place() {
        for (sensitive, extra) in [(false, false), (true, false), (false, true)] {
            let mut headers = HeaderMap::new();
            let mut page = HeaderValue::from_static(crate::page::VARY);
            page.set_sensitive(sensitive);
            headers.insert(header::VARY, page);
            if extra {
                headers.append(header::VARY, HeaderValue::from_static("X-Tenant"));
            }
            vary_on_cookie(&mut headers);
            let mut lines = headers.get_all(header::VARY).iter();
            let first = lines.next().unwrap();
            assert_eq!(first.is_sensitive(), sensitive);
            if sensitive || extra {
                assert_eq!(first, "corten, accept");
                if extra {
                    assert_eq!(lines.next().unwrap(), "X-Tenant");
                }
                assert_eq!(lines.next().unwrap(), "cookie");
            } else {
                assert_eq!(first, "corten, accept, cookie");
            }
            assert!(lines.next().is_none());
        }
    }

    #[test]
    fn a_response_that_keeps_a_lifetime_varies_on_the_cookie() {
        let vary = |seen: Seen| {
            let mut res = (Cache::public(Duration::from_secs(60)), "x").into_response();
            settle(&mut res, seen, "/x", true);
            res.headers().get_all(header::VARY).iter().any(|v| v == "cookie")
        };
        assert!(vary(seen()) && vary(Seen { partial: true, ..seen() }));
        assert!(!vary(Seen { credentials: true, ..seen() }), "no-cache: nothing to reuse");
    }
}
