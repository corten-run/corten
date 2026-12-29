//! [`Caller`]: who is asking, looked up when a handler reads it and not before.
//!
//! An app says how a caller of each kind is found with [`Identify`]: a person by their session
//! cookie, a partner by its API key. A handler that needs one takes it, and the type says what the
//! route needs:
//!
//! ```
//! use corten::{http::request::Parts, prelude::*, security::cookie};
//!
//! #[derive(Clone, Hash)]
//! struct Viewer { name: String }
//!
//! impl<S: Sync> Identify<S> for Viewer {
//!     async fn identify(parts: &Parts, _state: &S) -> Result<Self, Refused> {
//!         // A real app reads its session store here.
//!         match cookie::get(&parts.headers, "viewer") {
//!             Some(name) => Ok(Viewer { name: name.to_string() }),
//!             None => Err(Refused::sign_in(&url::SignIn)),
//!         }
//!     }
//! }
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/account", get = account)]
//!     pub struct Account;
//!
//!     #[route("/sign-in", get = sign_in)]
//!     pub struct SignIn;
//! }
//!
//! // Someone signed in, or the browser goes to sign in: the handler never runs without one.
//! async fn account(Caller(viewer): Caller<Viewer>) -> String {
//!     viewer.name
//! }
//!
//! async fn sign_in() -> &'static str {
//!     "sign in"
//! }
//! # let _ = App::new(url::router()).router();
//! ```
//!
//! 1. Only a handler that reads a caller pays for the lookup; a page that does not (a public
//!    landing page) never touches the session store. Several readers in one request (a
//!    middleware, the handler, a caller type that is a rule over this one, through
//!    [`Caller::find`], and the error page) share one lookup.
//! 2. Reading one makes the answer private (`Cache-Control: private`), and a [`crate::Public`]
//!    answer's handler cannot take one: that does not compile.
//! 3. The caller is part of the page's key, so after signing in or out the runtime loads the next
//!    page in full and the layout shows who is asking now.
//! 4. Without one, the request fails as [`Identify::identify`] says: a browser is sent to sign
//!    in (a 303, or `corten-location` for a form patch), a data client and a JSON route get a
//!    401, and a refusal is the app's error page for 403 ([`crate::Failure`]).
//! 5. `Option<Caller<T>>` is for a page that shows something either way (a layout's "Sign in" or
//!    "Signed in as"): `None` when there is no caller, and the handler runs.
//! 6. A routes module with `caller = Viewer` holds every handler in it to taking
//!    `Caller<Viewer>`: a route added there without it does not compile (see [`crate::routes`]).
//!
//! A [`crate::Public`] answer cannot read who is asking:
//!
//! ```compile_fail,E0277
//! use std::time::Duration;
//! use corten::{http::request::Parts, prelude::*};
//!
//! #[derive(Clone, Hash)]
//! struct Partner;
//!
//! impl<S: Sync> Identify<S> for Partner {
//!     async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> {
//!         Err(Refused::unauthorized(Challenge::bearer("partners")))
//!     }
//! }
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/rates", get = rates)]
//!     pub struct Rates;
//! }
//!
//! async fn rates(_: Caller<Partner>) -> Public<&'static str> {
//!     Public::new(Duration::from_secs(60), "rates for this partner")
//! }
//! # fn main() { let _ = url::router(); }
//! ```

use std::{
    future::Future,
    hash::{Hash, Hasher},
    pin::Pin,
    task::Poll,
};

use crate::extract::{FromRequestParts, OptionalFromRequestParts};
use crate::http::is_token;
use crate::response::IntoResponse;
use crate::response::Response;
use http::request::Parts;
use http::HeaderMap;
use http::HeaderValue;
use http::StatusCode;

use crate::{route::Href, Error, Signal};

/// Who is asking, as `T`, found by `T`'s [`Identify`] when the handler reads it. See
/// [`crate::caller`].
///
/// It reads as the `T` it holds, so a handler that may have none passes it on with
/// `viewer.as_deref()`:
///
/// ```
/// use corten::{http::request::Parts, prelude::*};
///
/// #[derive(Clone, Hash)]
/// struct Viewer {
///     name: String,
/// }
///
/// impl<S: Sync> Identify<S> for Viewer {
///     async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> {
///         Err(Refused::unauthorized(Challenge::bearer("app")))
///     }
/// }
///
/// fn greeting(viewer: Option<&Viewer>) -> String {
///     viewer.map_or("Hello".into(), |v| format!("Hello, {}", v.name))
/// }
///
/// async fn home(viewer: Option<Caller<Viewer>>) -> String {
///     greeting(viewer.as_deref())
/// }
/// ```
pub struct Caller<T>(pub T);

impl<T> std::ops::Deref for Caller<T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        &self.0
    }
}

/// How a caller of this type is found: a session cookie, an API key, a token. `S` is the routes'
/// state (a session store); implement it for every `S` when the lookup needs none.
pub trait Identify<S>: Clone + Hash + Send + Sync + 'static {
    /// Who is asking, or why the request may not go on.
    ///
    /// On the PWA's offline page ([`crate::Failure::Offline`]) `parts` is a request without headers or
    /// extensions, only its method and URL: one copy is kept for whoever uses the browser, so it is
    /// drawn for no one. A lookup that needs what is not there refuses, as for any request without
    /// it. One that panics is logged, and an optional caller is none there, unless an extractor
    /// before it took the request's [`Signal`] away: such a panic is not caught, as on any error
    /// page.
    fn identify(parts: &Parts, state: &S) -> impl Future<Output = Result<Self, Refused>> + Send;
}

/// Why there is no caller, from [`Identify::identify`], why a middleware turned a request away
/// (`Refused::too_many(wait).into_response()`), or why a handler did (`Err(Refused::forbidden())?`).
///
/// It does not implement `std::error::Error`: `From<Refused> for corten::Error` would then overlap
/// the blanket `From<E: Error>`, and `?` would answer a refusal as a plain failure.
#[derive(Debug)]
pub struct Refused(Why);

#[derive(Clone, Debug)]
enum Why {
    SignIn(HeaderValue, Option<std::sync::Arc<str>>),
    /// A 401, 403, 404 or 429, with what the client is told and the header its status needs.
    Refusal {
        status: StatusCode,
        message: Option<std::sync::Arc<str>>,
        header: Option<RefusalHeader>,
    },
    Unavailable(std::sync::Arc<str>),
    /// The app's mistake: a route's address read where it is not ([`crate::Params::of`]), logged there.
    Misplaced(std::sync::Arc<str>),
}

/// The header a refusal sends, named by what it is rather than by the status.
#[derive(Clone, Debug)]
enum RefusalHeader {
    /// A 401's `WWW-Authenticate`.
    Challenge(HeaderValue),
    /// A 429's `Retry-After`.
    RetryAfter(HeaderValue),
}

impl Refused {
    /// No one is signed in, or their session ended: a browser is sent to `to` (a typed route, a
    /// [`crate::Local`] return address, or a `corten::http::Uri` on another site), the way [`crate::Req::redirect`] sends it. A data
    /// client and a JSON route get a 401 with no `WWW-Authenticate`, short of what RFC 9110 asks
    /// of a 401, since a session cookie has no HTTP authentication scheme to name
    /// (`docs/design.md#choice-caller-types`). An app whose data clients send a token refuses one
    /// that sent it with [`Refused::unauthorized`] instead.
    pub fn sign_in(to: &(impl Href + ?Sized)) -> Self {
        match crate::route::header_value(to) {
            Ok(to) => Refused(Why::SignIn(to, None)),
            Err(error) => Refused(Why::Unavailable(error.to_string().into())),
        }
    }

    /// No credentials, and nowhere to sign in (an API key that is missing or wrong): a 401 with
    /// `challenge` in `WWW-Authenticate` (RFC 9110 15.5.2), saying how the client should send
    /// them: `Refused::unauthorized(Challenge::bearer("partners"))`. It takes one, so none is left out:
    ///
    /// ```compile_fail,E0061
    /// let _ = corten::Refused::unauthorized();
    /// ```
    pub fn unauthorized(challenge: Challenge) -> Self {
        let header = Some(RefusalHeader::Challenge(challenge.0));
        Refused(Why::Refusal { status: StatusCode::UNAUTHORIZED, message: None, header })
    }

    /// Someone is known but may not do this (not staff): a 403.
    pub fn forbidden() -> Self {
        Refused(Why::Refusal { status: StatusCode::FORBIDDEN, message: None, header: None })
    }

    /// What the address names is not there, or is not for this caller to know of (a team they are
    /// not in): a 404, answered as [`Error::not_found`]'s is, the app's error page as
    /// [`crate::Failure::NotFound`]. A 403 says that the record exists; refuse a private one and a
    /// missing one both with this, from the one lookup, and their answers are the same.
    ///
    /// Two things still differ from the 404 of a handler that read no caller, and neither says which
    /// of the two it was: a refusal is never shared, so it drops what a middleware says for a shared
    /// cache, and it has the page's key of a refused caller (`corten-shell`).
    pub fn not_found() -> Self {
        Refused(Why::Refusal { status: StatusCode::NOT_FOUND, message: None, header: None })
    }

    /// Too many failed attempts from this client (counted by the app, by address or account):
    /// a 429 with `Retry-After` (whole seconds, rounded up). A lookup that checks this before the
    /// credentials tells a locked-out client nothing about them.
    pub fn too_many(retry_after: std::time::Duration) -> Self {
        let seconds = retry_after.as_secs() + u64::from(retry_after.subsec_nanos() > 0);
        let header = Some(RefusalHeader::RetryAfter(seconds.into()));
        Refused(Why::Refusal { status: StatusCode::TOO_MANY_REQUESTS, message: None, header })
    }

    /// What a client that reads the failure is told, in place of the status's reason: the JSON
    /// error's message, and [`crate::Api::errors`]'s: `Refused::forbidden().message("Not your order")`.
    /// A browser gets the app's error page, which does not show it, and one sent to sign in is
    /// sent there as before (a data client gets the 401 with it). An [`unavailable`](Refused::unavailable)
    /// lookup's 503 keeps its status's reason: its error is logged, never sent.
    pub fn message(self, message: impl Into<std::sync::Arc<str>>) -> Self {
        let message = Some(message.into());
        Refused(match self.0 {
            Why::SignIn(to, _) => Why::SignIn(to, message),
            Why::Refusal { status, header, .. } => Why::Refusal { status, message, header },
            why @ (Why::Unavailable(_) | Why::Misplaced(_)) => why,
        })
    }

    /// A caller type used on a route whose address it cannot read: a 500, logged here, so an app
    /// that takes the caller as an `Option` or drops the refusal hears of it too.
    #[cold]
    pub(crate) fn misplaced(message: String) -> Self {
        tracing::error!("corten: {message}");
        Refused(Why::Misplaced(message.into()))
    }

    /// Who is asking cannot be known now (the session store is down): a 503, so no one is sent
    /// to sign in again for nothing. The message is logged.
    pub fn unavailable(error: impl std::fmt::Display) -> Self {
        Refused(Why::Unavailable(error.to_string().into()))
    }

    /// The status it is answered with.
    pub(crate) fn status(&self) -> StatusCode {
        match &self.0 {
            Why::SignIn(..) => StatusCode::UNAUTHORIZED,
            Why::Refusal { status, .. } => *status,
            Why::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            Why::Misplaced(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// What it tells the client, for the MCP endpoint, which writes its own refusal in JSON-RPC's
    /// envelope from the same status, message and header.
    #[cfg(feature = "agent")]
    pub(crate) fn told(&self) -> Told<'_> {
        match &self.0 {
            Why::SignIn(_, message) => Told::SignIn(message.as_deref()),
            Why::Refusal { status, message, header } => Told::Refusal {
                status: *status,
                message: message.as_deref(),
                challenge: match header {
                    Some(RefusalHeader::Challenge(value)) => Some(Challenge(value.clone())),
                    _ => None,
                },
                retry_after: match header {
                    Some(RefusalHeader::RetryAfter(value)) => Some(value),
                    _ => None,
                },
            },
            Why::Unavailable(error) => Told::Unavailable(error),
            Why::Misplaced(_) => Told::Misplaced,
        }
    }
}

/// A [`Refused`] as the MCP endpoint answers it ([`Refused::told`]).
#[cfg(feature = "agent")]
pub(crate) enum Told<'a> {
    /// [`Refused::sign_in`]: a 401 with the endpoint's own challenge, since an agent has no page
    /// to sign in on.
    SignIn(Option<&'a str>),
    /// A 401, 403, 404 or 429, with the challenge or the wait the app gave.
    Refusal { status: StatusCode, message: Option<&'a str>, challenge: Option<Challenge>, retry_after: Option<&'a HeaderValue> },
    /// [`Refused::unavailable`]: a 503, its error logged.
    Unavailable(&'a str),
    /// The app's mistake, a 500, logged already.
    Misplaced,
}

/// How a client should send its credentials, sent in a 401's `WWW-Authenticate` (RFC 9110
/// 11.6.1): a scheme, and that scheme's parameters, for [`Refused::unauthorized`].
///
/// ```
/// use corten::{caller, http::request::Parts, prelude::*};
///
/// #[derive(Clone, Hash)]
/// struct Partner { name: String }
///
/// impl<S: Sync> Identify<S> for Partner {
///     async fn identify(parts: &Parts, _state: &S) -> Result<Self, Refused> {
///         match caller::bearer(&parts.headers) {
///             // No key, or another scheme's credentials: say how to send one, and no error (RFC
///             // 6750 3.1).
///             None => Err(Refused::unauthorized(Challenge::bearer("partners"))),
///             // A real app looks the key up here.
///             Some("dev-key") => Ok(Partner { name: "dev".into() }),
///             // A key that is wrong.
///             Some(_) => Err(Refused::unauthorized(Challenge::bearer("partners").param("error", "invalid_token"))),
///         }
///     }
/// }
/// ```
///
/// Another scheme is a `const` of the app's, so one that is not a token does not compile:
///
/// ```compile_fail,E0080
/// const NEGOTIATE: corten::Challenge = corten::Challenge::new("Negotiate realm");
/// ```
///
/// `Bearer` and `Basic` need a parameter (RFC 6750 3, RFC 7617 2), so `new` does not make them
/// either:
///
/// ```compile_fail,E0080
/// const BEARER: corten::Challenge = corten::Challenge::new("bearer");
/// ```
#[derive(Clone, Debug)]
pub struct Challenge(HeaderValue);

impl Challenge {
    /// `Bearer` (RFC 6750): a key or token sent in `Authorization`, with a `realm` naming what it
    /// protects, since RFC 6750 (3) has the scheme followed by at least one parameter. Panics as
    /// [`Challenge::param`] does.
    #[track_caller]
    pub fn bearer(realm: &str) -> Self {
        Challenge::scheme("Bearer").param("realm", realm)
    }

    /// Another scheme the client knows, written as a `const` of the app's
    /// (`const NEGOTIATE: Challenge = Challenge::new("Negotiate");`), where one that is not a token
    /// (RFC 9110 5.6.2) does not compile; called at run time it panics. `Bearer` and `Basic`, in any
    /// case, are refused too, since each needs a parameter: they are [`Challenge::bearer`] and
    /// [`Challenge::basic`].
    #[track_caller]
    pub const fn new(scheme: &'static str) -> Self {
        assert!(is_token(scheme.as_bytes()), "corten: an authentication scheme is a token (RFC 9110 5.6.2)");
        assert!(
            !eq_ignore_case(scheme.as_bytes(), b"bearer") && !eq_ignore_case(scheme.as_bytes(), b"basic"),
            "corten: Bearer and Basic take a realm: Challenge::bearer(realm) or Challenge::basic(realm)"
        );
        Challenge::scheme(scheme)
    }

    /// A scheme Corten names itself, followed by the parameters its RFC asks for.
    pub(crate) const fn scheme(scheme: &'static str) -> Self {
        Challenge(HeaderValue::from_static(scheme))
    }

    /// A parameter of the scheme's (`realm`, RFC 6750's `error` or `scope`), its value always sent
    /// as a quoted string, with `"` and `\` escaped: a scheme with a parameter that must be a bare
    /// token (Digest's `algorithm`) is not written with it, and keeping `"` and `\` out of RFC
    /// 6750's `error`, `error_description` and `scope`, which must not hold them, is the app's.
    /// It runs when the challenge is made, so a challenge is best built from literals the app's
    /// tests send a request through, or, for a realm from configuration, once at startup, kept in
    /// the app's state and cloned for each refusal, so a bad one stops the app from starting.
    /// Panics when `name` is not a token or the challenge has it already (RFC 9110 11.2, in any
    /// case), or `value` has a control character or a byte outside ASCII,
    /// Corten's rule since the authentication framework has no reliable way to carry another
    /// character set (RFC 7617 3): a value from a request or a store is the app's to clean first.
    #[track_caller]
    pub fn param(self, name: &str, value: &str) -> Self {
        assert!(is_token(name.as_bytes()), "corten: a challenge's parameter name is a token: {name:?}");
        assert!(!self.names().any(|had| had.eq_ignore_ascii_case(name.as_bytes())), "corten: a challenge names {name:?} twice");
        assert!(
            value.bytes().all(|b| b == b'\t' || (b.is_ascii() && !b.is_ascii_control())),
            "corten: a challenge's parameter value has no control character and is ASCII"
        );
        let mut text = Vec::with_capacity(self.0.len() + name.len() + value.len() + 5);
        text.extend_from_slice(self.0.as_bytes());
        // The first parameter follows the scheme after a space, the others a comma.
        text.extend_from_slice(if self.0.as_bytes().contains(&b'=') { b", " } else { b" " });
        text.extend_from_slice(name.as_bytes());
        text.extend_from_slice(b"=\"");
        for b in value.bytes() {
            if matches!(b, b'"' | b'\\') {
                text.push(b'\\');
            }
            text.push(b);
        }
        text.push(b'"');
        Challenge(HeaderValue::from_bytes(&text).expect("checked: visible ASCII"))
    }

    /// The names of its parameters, read back from the text `param` wrote: after the scheme, each
    /// name, `=`, a quoted value with `\` before an escaped byte, then `, ` before the next.
    fn names(&self) -> impl Iterator<Item = &[u8]> {
        self.params().map(|(name, _)| name)
    }

    /// Its parameters as `param` wrote them: each name, and its value as quoted, escapes kept.
    fn params(&self) -> impl Iterator<Item = (&[u8], &[u8])> {
        let text = self.0.as_bytes();
        let mut at = text.iter().position(|&b| b == b' ').map_or(text.len(), |space| space + 1);
        std::iter::from_fn(move || {
            let name = at..at + text.get(at..)?.iter().position(|&b| b == b'=')?;
            // Past the name, `=` and the opening quote, to the closing quote.
            let start = name.end + 2;
            at = start;
            while text[at] != b'"' {
                at += if text[at] == b'\\' { 2 } else { 1 };
            }
            let value = start..at;
            at += 3;
            Some((&text[name], &text[value]))
        })
    }

    /// A challenge in the form [`Challenge::param`] writes, read from a response's
    /// `WWW-Authenticate` (a route's, which the MCP endpoint answers with as its own): a scheme
    /// that is a token, then each parameter a token, `=` and a quoted value, separated by `, `.
    /// `None` for text in any other form, which Corten does not add to.
    #[cfg(feature = "agent")]
    pub(crate) fn read(value: &HeaderValue) -> Option<Challenge> {
        let text = value.as_bytes();
        let (scheme, mut rest) = match text.iter().position(|&b| b == b' ') {
            Some(space) => (&text[..space], &text[space + 1..]),
            None => (text, &text[text.len()..]),
        };
        if !is_token(scheme) || (scheme.len() < text.len() && rest.is_empty()) {
            return None;
        }
        let mut first = true;
        while !rest.is_empty() {
            if !first {
                rest = rest.strip_prefix(b", ")?;
            }
            first = false;
            let equals = rest.iter().position(|&b| b == b'=')?;
            if !is_token(&rest[..equals]) {
                return None;
            }
            rest = rest[equals + 1..].strip_prefix(b"\"")?;
            loop {
                match rest.first()? {
                    b'"' => break,
                    b'\\' if rest.len() > 1 => rest = &rest[2..],
                    b'\\' => return None,
                    _ => rest = &rest[1..],
                }
            }
            rest = &rest[1..];
        }
        Some(Challenge(value.clone()))
    }

    /// The value of its parameter `name`, in any case, unescaped.
    #[cfg(feature = "agent")]
    pub(crate) fn get(&self, name: &str) -> Option<String> {
        let (_, value) = self.params().find(|(had, _)| had.eq_ignore_ascii_case(name.as_bytes()))?;
        let mut out = Vec::with_capacity(value.len());
        let mut escaped = false;
        for &b in value {
            if b == b'\\' && !escaped {
                escaped = true;
            } else {
                out.push(b);
                escaped = false;
            }
        }
        String::from_utf8(out).ok()
    }

    /// `Basic` (RFC 7617), with the `realm` it requires: a browser answers it with its own
    /// sign-in prompt, naming the realm. Panics as [`Challenge::param`] does.
    #[track_caller]
    pub fn basic(realm: &str) -> Self {
        Challenge::scheme("Basic").param("realm", realm)
    }

    /// The header's value, for the agent endpoint, which writes its own refusal.
    #[cfg(feature = "agent")]
    pub(crate) fn value(&self) -> &HeaderValue {
        &self.0
    }

    /// With `name` set to `value` unless it names it already, in any case: what the MCP endpoint
    /// adds to an app's challenge (RFC 9728's `resource_metadata`, RFC 6750's `error`).
    #[cfg(feature = "agent")]
    pub(crate) fn or_param(self, name: &str, value: &str) -> Self {
        if self.names().any(|had| had.eq_ignore_ascii_case(name.as_bytes())) {
            self
        } else {
            self.param(name, value)
        }
    }

    /// Without its parameter `name`, in any case: what the MCP endpoint takes from a route's
    /// challenge it answers with (RFC 9728's `resource_metadata`, which must be the endpoint's).
    /// `None` when no parameter is left, as `Bearer` and `Basic` need one (RFC 6750 3, RFC 7617 2).
    #[cfg(feature = "agent")]
    pub(crate) fn without(self, name: &str) -> Option<Self> {
        if !self.names().any(|had| had.eq_ignore_ascii_case(name.as_bytes())) {
            return Some(self);
        }
        let text = self.0.as_bytes();
        let scheme = text.iter().position(|&b| b == b' ').map_or(text, |space| &text[..space]);
        let mut kept = Vec::with_capacity(text.len());
        kept.extend_from_slice(scheme);
        for (had, value) in self.params().filter(|(had, _)| !had.eq_ignore_ascii_case(name.as_bytes())) {
            // As `param` writes them: a space before the first, a comma before the others.
            kept.extend_from_slice(if kept.len() == scheme.len() { b" " } else { b", " });
            kept.extend_from_slice(had);
            kept.extend_from_slice(b"=\"");
            kept.extend_from_slice(value);
            kept.push(b'"');
        }
        (kept.len() > scheme.len()).then(|| Challenge(HeaderValue::from_bytes(&kept).expect("the bytes of a header value")))
    }

    /// Whether its scheme is `Bearer`, in any case (RFC 9110 11.1).
    #[cfg(feature = "agent")]
    pub(crate) fn is_bearer(&self) -> bool {
        let text = self.0.as_bytes();
        let scheme = text.iter().position(|&b| b == b' ').map_or(text, |space| &text[..space]);
        scheme.eq_ignore_ascii_case(b"bearer")
    }
}

/// The token a request sends as bearer credentials (RFC 6750 2.1), `Authorization: Bearer <token>`,
/// the scheme [`Challenge::bearer`] asks a client to use, for an [`Identify`] that looks up a key
/// or token, a route's or an MCP tool's:
///
/// ```
/// use corten::{caller, http::HeaderMap};
///
/// let mut headers = HeaderMap::new();
/// headers.insert("authorization", "bearer  dev-key ".parse().unwrap());
/// assert_eq!(caller::bearer(&headers), Some("dev-key"));
/// ```
///
/// The scheme is matched in any case (RFC 9110 11.1) and followed by one or more spaces, and the
/// token is trimmed of spaces and tabs. It is `None` without an `Authorization`, for another
/// scheme's credentials (`Basic YTpi`), and for `Bearer` with no token after it, which RFC 6750
/// does not allow. It is `None` too for credentials it cannot read as one token: a value with a
/// byte outside visible ASCII (RFC 6750's token is ASCII, and such a byte, obs-text in RFC 9110
/// 5.5, has no character set to read it by), and two `Authorization` lines, which RFC 9110 (5.3)
/// does not let a client send, since two readers could each take a different one. An app that
/// wants RFC 6750's `error="invalid_token"` for those treats an `Authorization` that is present
/// but unreadable as a malformed token, as the MCP endpoint does for one that starts `Bearer `.
///
/// The token is not checked against RFC 6750's `b64token` syntax: whether it is one the app knows
/// is the lookup's to say, and a malformed one is refused there as a wrong one,
/// `error="invalid_token"`, which RFC 6750 (3.1) names for a malformed token too.
pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    let mut sent = headers.get_all(http::header::AUTHORIZATION).iter();
    let value = sent.next()?;
    if sent.next().is_some() {
        return None;
    }
    let (scheme, token) = value.to_str().ok()?.split_once(' ')?;
    let token = token.trim_ascii();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

/// Whether `a` and `b` are the same ASCII text in any case, in a `const`.
const fn eq_ignore_case(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut at = 0;
    while at < a.len() {
        if !a[at].eq_ignore_ascii_case(&b[at]) {
            return false;
        }
        at += 1;
    }
    true
}

/// A [`Refused`] a handler returned as its error (`Err(Refused::forbidden())?`), carried in a
/// [`crate::Error`] and answered as the refusal it is.
#[derive(Debug)]
pub(crate) struct AsError(pub(crate) Refused);

impl std::fmt::Display for AsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 .0 {
            Why::Unavailable(message) => write!(f, "who is asking cannot be known: {message}"),
            Why::Misplaced(message) => f.write_str(message),
            _ => match self.message() {
                Some(message) => f.write_str(message),
                None => write!(f, "refused: {}", self.0.status()),
            },
        }
    }
}

impl std::error::Error for AsError {}

impl AsError {
    /// What the client is told (`Refused::message`), if anything.
    pub(crate) fn message(&self) -> Option<&str> {
        match &self.0 .0 {
            Why::Refusal { message: Some(message), .. } | Why::SignIn(_, Some(message)) => Some(message),
            _ => None,
        }
    }

    /// Answered as an extractor's refusal is. An unavailable lookup is logged where it is answered.
    pub(crate) fn into_response(self) -> Response {
        if !matches!(self.0 .0, Why::Unavailable(_)) {
            tracing::debug!(status = self.0.status().as_u16(), "corten: request refused by its handler");
        }
        self.0.into_response()
    }
}

/// The lookup's outcome for `T`, for the next reader in the request.
#[derive(Clone)]
struct Found<T>(Result<T, Why>);

/// On the response for a request sent to sign in: where to. The failure stage answers it in the
/// request's mode.
#[derive(Clone)]
pub(crate) struct SignIn(pub HeaderValue);

/// The caller, looked up once per request and type. In an app the lookup is kept on the
/// request's [`Signal`], which its error page shares; outside one (a bare router in a test), in
/// the request's extensions, when they can be written.
async fn find<S: Sync, T: Identify<S>>(parts: &Parts, state: &S) -> Result<T, Why> {
    let Some(signal) = parts.extensions.get::<Signal>() else {
        // An extractor of the app's own may have taken the signal away (#2205): the answer is
        // still the caller's, noted where the route's work runs, though no key is marked.
        if parts.extensions.get::<crate::layout::Asking>().is_none() {
            crate::signal::saw_personal(&parts.extensions);
        }
        if let Some(Found(found)) = parts.extensions.get::<Found<T>>() {
            return found.clone();
        }
        return T::identify(parts, state).await.map_err(|Refused(why)| why);
    };
    if signal.draws_for_no_one() {
        return no_one(parts, state, signal).await;
    }
    // One cell per type for the request: readers at the same time (a middleware's two derived
    // types joined) wait for the one lookup, which alone marks the page's key.
    let cell = signal.found::<(Found<T>, u64, std::sync::atomic::AtomicBool)>();
    let (Found(found), hash, marked) = cell
        .get_or_init(|| async {
            // A layer outside the app's (`App::layer`) read it before the request had its signal.
            let found = match parts.extensions.get::<Found<T>>() {
                Some(Found(found)) => found.clone(),
                None => T::identify(parts, state).await.map_err(|Refused(why)| why),
            };
            // The page's key mixes in who it is for by the caller's value, not its type: a rule
            // over another caller that holds only that one (`Seller(Viewer)`,
            // `Staff<R>(Viewer, PhantomData<R>)`) hashes as it does, and a hash is marked once, so
            // pages for one person behind different rules share the layout. A rule that holds data
            // of its own (an org, a role) is keyed by that data too. A refusal is keyed by its
            // type, so a layout that reads several rules as `Option` is keyed by which passed.
            let mut hasher = std::hash::DefaultHasher::new();
            match &found {
                Ok(found) => Some(found).hash(&mut hasher),
                Err(_) => std::any::type_name::<T>().hash(&mut hasher),
            }
            (Found(found), hasher.finish(), std::sync::atomic::AtomicBool::new(false))
        })
        .await;
    if signal.draws_for_no_one() {
        // The offline page began while this lookup ran: it finds no one, and the page's key takes
        // nothing from it. `T` is not asked again: `state` kept over the wait for that would make
        // every lookup's future larger.
        mark_no_one(parts, signal);
        return Err(Why::Unavailable("the offline page is drawn for no one".into()));
    }
    // Marked by the first reader that is not a layout read, so the handler's read keys the page
    // even when a layout read looked the caller up first. A layout read's (`crate::LayoutRead`)
    // is noted on the read instead, since a client navigation does not start it, and the page
    // names it beside its key (`crate::layout::CALLERS`).
    match parts.extensions.get::<crate::layout::Asking>() {
        Some(asking) => asking.mark_caller(*hash, found.is_ok()),
        None => {
            if !marked.swap(true, std::sync::atomic::Ordering::Relaxed) {
                signal.mark_caller(*hash);
            }
        }
    }
    found.clone()
}

/// The caller on the PWA's offline page: what `T` makes of a request without headers or extensions,
/// so not who a cookie, a header, a middleware or an earlier lookup says is asking. A `T` that takes
/// visitors it does not know still has its value for one, and one that panics without what the
/// request lacks cannot be looked up, so the page is drawn all the same. Boxed, so every other
/// lookup's future stays the size it is.
#[cold]
fn no_one<'a, S: Sync, T: Identify<S>>(
    parts: &'a Parts,
    state: &'a S,
    signal: &'a Signal,
) -> Pin<Box<impl Future<Output = Result<T, Why>> + Send + 'a>> {
    Box::pin(async move {
        let (mut bare, ()) = http::Request::new(()).into_parts();
        bare.method = parts.method.clone();
        bare.uri = parts.uri.clone();
        let mut lookup = std::pin::pin!(async { T::identify(&bare, state).await });
        let found = std::future::poll_fn(|cx| {
            let polled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lookup.as_mut().poll(cx)));
            polled.unwrap_or_else(|panic| {
                let (name, message) = (std::any::type_name::<T>(), crate::task::panic_message(&*panic));
                tracing::error!("corten: the lookup of {name} panicked on the offline page, whose request has no headers or extensions: {message}");
                Poll::Ready(Err(Refused::unavailable("its lookup panicked")))
            })
        })
        .await
        .map_err(|Refused(why)| why);
        mark_no_one(parts, signal);
        found
    })
}

/// The offline page's key says it was drawn for no one, so the runtime loads the next page in full.
fn mark_no_one(parts: &Parts, signal: &Signal) {
    match parts.extensions.get::<crate::layout::Asking>() {
        Some(asking) => asking.mark(),
        None => signal.mark_caller(1),
    }
}

impl<T> Caller<T> {
    /// Who is asking as `T`, from the request's one lookup of `T`: for a caller type that is a
    /// rule over another (a seller is a viewer who may sell), whose [`Identify`] reads the other
    /// this way rather than calling its `identify`, so the session is read once in the request,
    /// whichever types the handler, its middleware and the error page take:
    ///
    /// ```
    /// use corten::{http::request::Parts, prelude::*};
    ///
    /// #[derive(Clone, Hash)]
    /// struct Viewer { name: String, sells: bool }
    ///
    /// impl<S: Sync> Identify<S> for Viewer {
    ///     async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> {
    ///         // A real app reads its session store here.
    ///         Ok(Viewer { name: "ada".into(), sells: true })
    ///     }
    /// }
    ///
    /// #[derive(Clone, Hash)]
    /// struct Seller(Viewer);
    ///
    /// impl<S: Sync> Identify<S> for Seller {
    ///     async fn identify(parts: &Parts, state: &S) -> Result<Self, Refused> {
    ///         let Caller(viewer) = Caller::<Viewer>::find(parts, state).await?;
    ///         if viewer.sells { Ok(Seller(viewer)) } else { Err(Refused::forbidden()) }
    ///     }
    /// }
    /// ```
    ///
    /// On the PWA's offline page ([`crate::Failure::Offline`]) it finds no one: `identify` is given
    /// a request without headers or extensions, whoever a middleware found before.
    ///
    /// A refusal of `T`'s is the derived type's too, unless it maps it. Outside an
    /// [`crate::App`] (a bare router in a test) each `find` looks `T` up again.
    ///
    /// The page's key takes each caller's value, not its type, once: a derived type that holds
    /// only `T`, as `Seller` does here (or `T` and a marker, `Staff<R>(Viewer, PhantomData<R>)`),
    /// hashes as `T` does, so pages for one person behind different rules (`Caller<Seller>`,
    /// `Caller<Viewer>`) share it and a navigation between them swaps `<main>` rather than
    /// loading the document again. One that holds more (an org, a role) is keyed by that too,
    /// and a refusal by the type refused. Since a caller is keyed by its data, two caller types
    /// that mean different things should hold data that differs: `Viewer(5)` and `Tenant(5)`
    /// hash alike, so a type whose ids can equal another's hashes a tag of its own as well (a
    /// hand-written `Hash`).
    pub async fn find<S: Sync>(parts: &Parts, state: &S) -> Result<Self, Refused>
    where
        T: Identify<S>,
    {
        find::<S, T>(parts, state).await.map(Caller).map_err(Refused)
    }
}

/// [`find`], keeping the lookup in the request's extensions outside an app.
async fn find_mut<S: Sync, T: Identify<S>>(parts: &mut Parts, state: &S) -> Result<T, Why> {
    let found = find::<S, T>(parts, state).await;
    if parts.extensions.get::<Signal>().is_none() {
        parts.extensions.insert(Found(found.clone()));
    }
    found
}

impl<S: Send + Sync, T: Identify<S>> FromRequestParts<S> for Caller<T> {
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN_WITH_ADDRESS;
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Response> {
        find_mut::<S, T>(parts, state).await.map(Caller).map_err(|why| Refused(why).into_response())
    }
}

/// A refusal as an answer, for a [`crate::Middleware`] that turns a request away:
/// `return Refused::too_many(wait).into_response();`. It is answered in the request's mode as a
/// [`Caller`]'s refusal is: the error page for a browser (a sign-in is a redirect), JSON for an
/// API or a data client, with `WWW-Authenticate` on a 401 and `Retry-After` on a 429.
impl IntoResponse for Refused {
    #[inline]
    fn may_share() -> crate::answer::sealed::MayShare {
        crate::answer::sealed::MayShare::NO
    }

    fn into_response(self) -> Response {
        // Never shared in any form, whoever returned it and whatever status a middleware gives it
        // later: the mark is on the answer ([`crate::cache::Unshared`]).
        match self.0 {
            Why::SignIn(to, message) => {
                let mut res = crate::cache::unshared(StatusCode::UNAUTHORIZED.into_response());
                res.extensions_mut().insert(SignIn(to));
                if let Some(message) = message {
                    res.extensions_mut().insert(crate::Failed(message));
                }
                res
            }
            Why::Refusal { status, message, header } => refused(status, message, header),
            Why::Unavailable(message) => unidentified(&message),
            // Its message is for the developer: the error page shows it under `corten dev` only.
            Why::Misplaced(message) => {
                let mut res = crate::cache::unshared(StatusCode::INTERNAL_SERVER_ERROR.into_response());
                res.extensions_mut().insert(crate::Failed(message));
                res
            }
        }
    }
}

/// A 503 for a request whose caller could not be looked up, by an extractor or by a handler's
/// `Refused::unavailable`: the error page's [`crate::Failure::Unidentified`], not a plain
/// `Error::status(SERVICE_UNAVAILABLE)`.
fn unidentified(message: &str) -> Response {
    let mut res = Error::corten(format!("who is asking cannot be known: {message}"))
        .with_status(StatusCode::SERVICE_UNAVAILABLE)
        .into_response();
    res.extensions_mut().insert(crate::page::Cause::Unidentified);
    res
}

/// A 401, 403, 404 or 429 for a request without the caller its handler reads, with what the client is
/// told and the header its status needs (`WWW-Authenticate`, `Retry-After`).
fn refused(status: StatusCode, message: Option<std::sync::Arc<str>>, header: Option<RefusalHeader>) -> Response {
    let mut res = crate::cache::unshared(status.into_response());
    res.extensions_mut().insert(crate::page::Cause::Refused);
    if let Some(message) = message {
        res.extensions_mut().insert(crate::Failed(message));
    }
    let header = match header {
        Some(RefusalHeader::Challenge(value)) => Some((http::header::WWW_AUTHENTICATE, value)),
        Some(RefusalHeader::RetryAfter(value)) => Some((http::header::RETRY_AFTER, value)),
        None => None,
    };
    if let Some((name, value)) = header {
        res.headers_mut().insert(name, value);
    }
    res
}

impl<S: Send + Sync, T: Identify<S>> OptionalFromRequestParts<S> for Caller<T> {
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN_WITH_ADDRESS;
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Option<Self>, Response> {
        match find_mut::<S, T>(parts, state).await {
            Ok(caller) => Ok(Some(Caller(caller))),
            // Not the absence of a caller: the lookup is down, or the app reads it where it cannot be found.
            Err(why @ (Why::Unavailable(_) | Why::Misplaced(_))) => {
                match parts.extensions.get::<Signal>().is_some_and(Signal::is_error_page) {
                    true => Ok(None),
                    false => Err(Refused(why).into_response()),
                }
            }
            Err(_) => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Challenge;
    use http::{header::AUTHORIZATION, HeaderMap, HeaderValue};

    /// RFC 6750 2.1's credentials, with the scheme in any case (RFC 9110 11.1).
    #[test]
    fn a_bearer_token_is_read_from_its_credentials() {
        let read = |sent: &[&[u8]]| {
            let mut headers = HeaderMap::new();
            for line in sent {
                headers.append(AUTHORIZATION, HeaderValue::from_bytes(line).unwrap());
            }
            super::bearer(&headers).map(str::to_owned)
        };
        for (sent, token) in [
            (&b"Bearer t"[..], Some("t")),
            (b"bearer t", Some("t")),
            (b"BEARER t", Some("t")),
            // One or more spaces after the scheme, and the token trimmed.
            (b"Bearer  t ", Some("t")),
            (b"Bearer \tt\t", Some("t")),
            // Not checked against b64token: the lookup refuses it as a wrong token.
            (b"Bearer two words", Some("two words")),
            // No token: none at all, only whitespace, or another scheme's credentials.
            (b"Bearer", None),
            (b"Bearer   ", None),
            (b"Bearer \t", None),
            (b"Bearert", None),
            (b"Bearer\tt", None),
            (b"Basic YTpi", None),
            (b"Bearers t", None),
            // Outside visible ASCII, in UTF-8 or not, is none.
            ("Bearer caf\u{e9}".as_bytes(), None),
            (b"Bearer caf\xe9", None),
        ] {
            assert_eq!(read(&[sent]).as_deref(), token, "{:?}", String::from_utf8_lossy(sent));
        }
        assert_eq!(read(&[]), None);
        // Two lines (RFC 9110 5.3 allows one): neither is taken, whichever is first.
        assert_eq!(read(&[b"Bearer t", b"Bearer u"]), None);
        assert_eq!(read(&[b"Bearer t", b"Basic YTpi"]), None);
    }

    #[test]
    fn a_challenge_is_its_scheme_then_its_parameters_quoted() {
        assert_eq!(Challenge::bearer("partners").0, r#"Bearer realm="partners""#);
        const NEGOTIATE: Challenge = Challenge::new("Negotiate");
        assert_eq!(NEGOTIATE.0, "Negotiate");
        let challenge = Challenge::bearer("partners").param("error", "invalid_token");
        assert_eq!(challenge.0, r#"Bearer realm="partners", error="invalid_token""#);
        assert_eq!(Challenge::basic(r#"say "hi" \ go"#).0, r#"Basic realm="say \"hi\" \\ go""#);
    }

    #[test]
    fn a_name_inside_a_quoted_value_is_not_a_parameter() {
        let challenge = Challenge::scheme("Bearer")
            .param("error_description", "scope=x, realm=\"y\"")
            .param("scope", "y")
            .param("realm", "z");
        assert_eq!(challenge.0, r#"Bearer error_description="scope=x, realm=\"y\"", scope="y", realm="z""#);
        assert_eq!(Challenge::basic("shop").0, r#"Basic realm="shop""#);
    }

    #[test]
    #[should_panic(expected = "is ASCII")]
    fn a_parameter_value_outside_ascii_panics() {
        let _ = Challenge::bearer("caf\u{e9}");
    }

    #[test]
    #[should_panic(expected = "names \"REALM\" twice")]
    fn a_parameter_named_twice_panics() {
        let _ = Challenge::bearer("a \"quoted\", realm=").param("scope", "x").param("REALM", "b");
    }

    #[test]
    #[should_panic(expected = "Bearer and Basic take a realm")]
    fn a_basic_scheme_without_its_realm_panics() {
        let _ = Challenge::new("BASIC");
    }

    #[test]
    #[should_panic(expected = "an authentication scheme is a token")]
    fn a_scheme_with_a_space_panics() {
        let _ = Challenge::new("Bearer realm");
    }

    #[test]
    #[should_panic(expected = "parameter name is a token")]
    fn a_parameter_name_with_a_quote_panics() {
        let _ = Challenge::scheme("Bearer").param("re\"alm", "x");
    }

    #[test]
    #[should_panic(expected = "no control character and is ASCII")]
    fn a_parameter_value_with_a_line_break_panics() {
        let _ = Challenge::bearer("a\r\nSet-Cookie: x=1");
    }
}
