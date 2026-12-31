//! The address of who is asking, for an app that passes it on (to an API's per-client limit) or
//! limits by it itself.
//!
//! [`ClientIp`] is the connection's peer, or behind a proxy the app trusts
//! ([`Policy::proxy`](crate::security::Policy::proxy), `PROXIES`) the nearest address in
//! `X-Forwarded-For` that is not one of its proxies. Only that header is read: a proxy sets one
//! of `X-Forwarded-For` and `Forwarded`, and reading the other would take whatever a client
//! wrote in it.

use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

use crate::extract::{FromRequestParts, OptionalFromRequestParts};
use http::{request::Parts, Extensions, HeaderMap, StatusCode};

use crate::response::{IntoResponse, Response};

use crate::{app::Bound, Error, Signal};

/// A fact learned once for this connection by [`crate::serve_wrapped_with`], such as a verified
/// client certificate. Every request on the connection receives its own clone. Several facts
/// belong in one struct; an `Arc` keeps a large value cheap to clone.
///
/// A handler takes `ConnectionInfo<T>`; an [`crate::Identify`] borrows it with [`Self::of`].
/// Reading it makes the answer private, but it does not key a page's layout by an arbitrary
/// value: identify a [`crate::Caller`] when the layout depends on the caller.
///
/// It may identify who is asking, so a [`Public`](crate::Public) handler cannot take it:
///
/// ```compile_fail,E0277
/// use corten::{prelude::*, ConnectionInfo};
/// use std::time::Duration;
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home)]
///     pub struct Home;
/// }
/// async fn home(ConnectionInfo(cert): ConnectionInfo<String>) -> Public<String> {
///     Public::new(Duration::from_secs(60), cert)
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// Taking it without a value of that type is a 500; `Option<ConnectionInfo<T>>` is `None`.
/// A handler of a documented API may take either; it adds nothing to the document.
/// An app's own connection loop or a test may insert `ConnectionInfo(value)` in the request's
/// extensions. Read it with the extractor or `of`, not directly from extensions, so a read
/// makes the answer private there too. A value inserted so does not go with a route-derived MCP
/// tool's call (`corten::agent::Tools::from_route`), whose route then finds none: only the value
/// `serve_wrapped_with` gives does.
#[derive(Clone, Debug)]
pub struct ConnectionInfo<T>(pub T);

/// How to copy the connection's value from one request's extensions into another's: only the
/// connection knows the value's type, and a route-derived MCP tool's call
/// ([`crate::agent::Tools::from_route`]) forwards the value to its route. In the extensions of each
/// `POST` on a connection of Corten's own with a value ([`crate::serve_wrapped_with`],
/// [`crate::Server::serve_wrapped_with`]) to a service that may have such a tool. A value an app's
/// own connection loop inserts comes without one, and does not go with the call.
#[cfg(feature = "agent")]
#[derive(Clone, Copy)]
pub(crate) struct ForwardInfo(fn(&http::Extensions, &mut http::Extensions));

#[cfg(feature = "agent")]
impl ForwardInfo {
    pub(crate) fn of<T: Clone + Send + Sync + 'static>() -> Self {
        fn copy<T: Clone + Send + Sync + 'static>(from: &http::Extensions, to: &mut http::Extensions) {
            if let Some(info) = from.get::<ConnectionInfo<T>>() {
                to.insert(info.clone());
            }
        }
        Self(copy::<T>)
    }
}

/// The connection's value in `from`, a request's extensions, as a route tool's call takes it into
/// its route's request, read by the router before any middleware runs (`crate::agent::sent`);
/// `None` when the request has none, or none a call can copy ([`ForwardInfo`]).
#[cfg(feature = "agent")]
pub(crate) fn forwarded_info(from: &http::Extensions) -> Option<http::Extensions> {
    let ForwardInfo(copy) = from.get::<ForwardInfo>()?;
    let mut to = http::Extensions::new();
    copy(from, &mut to);
    (!to.is_empty()).then_some(to)
}

impl<T: Send + Sync + 'static> ConnectionInfo<T> {
    /// This connection's value from an [`crate::Identify`]'s request parts, without another
    /// clone. Reading it makes the answer private, as taking the extractor does.
    pub fn of(parts: &Parts) -> Option<&Self> {
        let info = parts.extensions.get::<Self>()?;
        match parts.extensions.get::<crate::layout::Asking>() {
            Some(asking) => asking.mark(),
            None => match parts.extensions.get::<Signal>() {
                Some(signal) => signal.mark_personal(),
                // An extractor of the app's own took it away: still private (#2205).
                None => crate::signal::saw_personal(&parts.extensions),
            },
        }
        Some(info)
    }
}

impl<S: Send + Sync, T: Clone + Send + Sync + 'static> FromRequestParts<S> for ConnectionInfo<T> {
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN;
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Response> {
        Self::of(parts).cloned().ok_or_else(|| {
            Error::corten(format!(
                "corten::ConnectionInfo<{}>: the request has no connection value of this type; \
                 use serve_wrapped_with, or take Option<ConnectionInfo<T>> where none is an answer",
                std::any::type_name::<T>(),
            ))
            .with_status(StatusCode::INTERNAL_SERVER_ERROR)
            .into_response()
        })
    }
}

impl<S: Send + Sync, T: Clone + Send + Sync + 'static> OptionalFromRequestParts<S> for ConnectionInfo<T> {
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN;
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Option<Self>, Self::Rejection> {
        Ok(Self::of(parts).cloned())
    }
}

/// The IP address of who is asking: `async fn signup(ClientIp(ip): ClientIp, ..)`.
///
/// Without a trusted proxy it is the connection's peer. With one
/// ([`Policy::proxy`](crate::security::Policy::proxy), or `PROXIES` where the deploy sets `HOST`
/// and `PORT`), a request from a proxy is followed back through `X-Forwarded-For`, right to left,
/// to the first address that is not a proxy: entries further left are whatever the client sent.
/// A request on a Unix socket counts as from a proxy when the app has any, since only this
/// machine reaches the socket. IPv4 addresses come as IPv4, also when a dual-stack socket
/// reports them as `::ffff:a.b.c.d`.
///
/// It tells who is asking, so a [`Public`](crate::Public) handler cannot take it, and an answer
/// that read it is private to that address. The address is not in the page's key, as a
/// [`crate::Caller`] is: a page that reads it takes the place of one that does not without a full
/// load, so an element of the layout that draws from the address is marked `page`.
///
/// ```compile_fail,E0277
/// use std::time::Duration;
/// use corten::{prelude::*, ClientIp};
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home)]
///     pub struct Home;
/// }
///
/// async fn home(ClientIp(ip): ClientIp) -> Public<String> {
///     Public::new(Duration::from_secs(60), ip.to_string())
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// When the address cannot be known (a Unix socket and no proxy, a listener whose address is not
/// a socket address, a test's `app.test()`) taking `ClientIp` is a 500 and `Option<ClientIp>` is
/// `None`. A test gives the request one with [`crate::testing::Call::peer`]. Without the deadline
/// stage's trusted proxy settings, both extractors reject with a 500.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClientIp(pub IpAddr);

impl ClientIp {
    /// The address of who sent `req`, for a [`crate::Middleware`] (a limit by address), the
    /// same address as a handler that takes `Option<ClientIp>` gets. `Ok(None)` means the
    /// address is unavailable. Missing trusted proxy settings are logged and returned as an
    /// error, not an absent address. Return that error as a response to refuse the request with
    /// a 500. An answer that used the address is private to it, as a handler's would be.
    pub fn of(req: &mut crate::http::Request) -> crate::Result<Option<Self>> {
        let (found, fresh) = Self::look(req.extensions(), req.headers()).inspect_err(|error| {
            tracing::error!(%error, "corten: ClientIp::of cannot read the client address");
        })?;
        if fresh {
            req.extensions_mut().insert(Found(found));
        }
        Ok(found)
    }

    fn find(parts: &mut Parts) -> Result<Option<Self>, Error> {
        let (found, fresh) = Self::look(&parts.extensions, &parts.headers)?;
        if fresh {
            parts.extensions.insert(Found(found));
        }
        Ok(found)
    }

    /// The address, and whether it was looked up now (to be kept for the next read). Every read of
    /// one makes the answer private, whichever signal the request has by then.
    fn look(extensions: &Extensions, headers: &HeaderMap) -> Result<(Option<Self>, bool), Error> {
        let (signal, found, fresh) = Self::search(extensions, headers)?;
        // Private, but not part of the page's key: a write often passes the address on where the page
        // its form is on never read it, and a key of its own would have the runtime load that page
        // again in place of what the write answered (#3810).
        if found.is_some() {
            match extensions.get::<crate::layout::Asking>() {
                // A layout read's: private when its value is drawn.
                Some(asking) => asking.mark(),
                None => signal.mark_personal(),
            }
        }
        Ok((found, fresh))
    }

    /// The address without the mark that makes the answer private to it, for a request passed on
    /// to another server, whose own `Cache-Control` speaks for its answer
    /// ([`crate::RelayRequest`]).
    pub(crate) fn unmarked(extensions: &Extensions, headers: &HeaderMap) -> Result<Option<Self>, Error> {
        Self::search(extensions, headers).map(|(_, found, _)| found)
    }

    /// The request's signal, the address, and whether it was looked up now and not kept from an
    /// earlier read.
    fn search<'a>(extensions: &'a Extensions, headers: &HeaderMap) -> Result<(&'a Signal, Option<Self>, bool), Error> {
        let missing = || Error::corten("corten::ClientIp: missing the deadline stage's trusted proxies");
        let signal = extensions.get::<Signal>().ok_or_else(missing)?;
        let proxies = &signal.shared().ok_or_else(missing)?.proxies;
        if let Some(Found(found)) = extensions.get::<Found>() {
            return Ok((signal, *found, false));
        }
        Ok((signal, Found::walk(extensions, headers, proxies).0, true))
    }
}

/// The address of the client's end of the connection a request came on, for an app that serves
/// [`crate::App::router`] with a connection loop of its own: put in the request's extensions
/// (`req.extensions_mut().insert(PeerAddr(addr))`), it is what [`ClientIp`] starts from, as
/// [`crate::serve`]'s connection is. A test gives one with [`crate::testing::Call::peer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeerAddr(pub SocketAddr);

/// The request's [`ClientIp`], once looked up.
#[derive(Clone, Copy)]
pub(crate) struct Found(Option<ClientIp>);

/// Not parsed for each request, as a name given as text is.
static FORWARDED_FOR: http::HeaderName = http::HeaderName::from_static("x-forwarded-for");

impl Found {
    fn walk(extensions: &Extensions, headers: &HeaderMap, proxies: &[Network]) -> Self {
        let lines = (!proxies.is_empty()).then(|| headers.get_all(&FORWARDED_FOR));
        Self::of(peer(extensions), lines.iter().flat_map(|lines| lines.iter()), proxies)
    }

    fn of<'a>(peer: Peer, lines: impl DoubleEndedIterator<Item = &'a http::HeaderValue>, proxies: &[Network]) -> Self {
        let forwarded = lines.rev().flat_map(|value| {
            // A value that is not text ends the walk where it is, like an entry that is not an address.
            value.to_str().map_or_else(|_| "?".split(','), |value| value.split(',')).rev()
        });
        Self(client(peer, forwarded, proxies).map(ClientIp))
    }
}

/// The address of who sent `req` where no stage keeps it with the request's signal
/// ([`crate::stage::Floor::client_ip`]).
pub(crate) fn address_of(req: &crate::http::Request, proxies: &[Network]) -> Option<IpAddr> {
    Found::walk(req.extensions(), req.headers(), proxies).0.map(|ClientIp(ip)| ip)
}

/// An address the request was given first (a test's, or a server's of the app's own), then the
/// connection's.
fn peer(extensions: &Extensions) -> Peer {
    match extensions.get::<PeerAddr>() {
        Some(PeerAddr(peer)) => Peer::Ip(peer.ip()),
        None => PEER.get().peer,
    }
}

/// The visitor's address as the request came in, kept for the error page. The request made again for
/// that page ([`crate::page::Asked`]) has neither `X-Forwarded-For` nor a [`PeerAddr`]. Keeping it
/// marks nothing, as nothing has read it yet.
pub(crate) enum Before {
    Found(Found),
    /// Behind a proxy, from the request's one `X-Forwarded-For` line, which is read only where an
    /// error page is drawn.
    Line(Peer, http::HeaderValue),
}

impl Before {
    pub(crate) fn of(extensions: &Extensions, headers: &HeaderMap, proxies: &[Network]) -> Self {
        if let Some(found) = extensions.get() {
            return Self::Found(*found);
        }
        if !proxies.is_empty() {
            let mut lines = headers.get_all(&FORWARDED_FOR).iter();
            if let (Some(line), None) = (lines.next(), lines.next()) {
                return Self::Line(peer(extensions), line.clone());
            }
        }
        Self::Found(Found::walk(extensions, headers, proxies))
    }

    pub(crate) fn found(self, proxies: &[Network]) -> Found {
        match self {
            Self::Found(found) => found,
            Self::Line(peer, line) => Found::of(peer, std::iter::once(&line), proxies),
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN_WITH_ADDRESS;
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Response> {
        ClientIp::find(parts).map_err(IntoResponse::into_response)?.ok_or_else(|| {
            Error::corten(
                "corten::ClientIp: the request has no client address (a Unix socket with no Policy::proxy, a listener \
                 without socket addresses, a router served without a PeerAddr, or a test without Call::peer); take \
                 Option<ClientIp> where no address is valid",
            )
            .with_status(StatusCode::INTERNAL_SERVER_ERROR)
            .into_response()
        })
    }
}

impl<S: Send + Sync> OptionalFromRequestParts<S> for ClientIp {
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN_WITH_ADDRESS;
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Option<Self>, Self::Rejection> {
        ClientIp::find(parts).map_err(IntoResponse::into_response)
    }
}

/// The visitor's time zone, as the browser names it (IANA: `America/Chicago`), with
/// [`App::client_zone`](crate::App::client_zone): `async fn schedule(zone: Option<ClientZone>, ..)`.
/// Its name only: with Corten's `zones` feature, `req.zone()` is the zone with its rules (the zone
/// a page draws a form's dates and times in, `DrawZone::from(req.zone())`, whose post reads them
/// in the zone the form sends back, a `FormZone`), and with
/// `App::zoned_dates` dates are written in it while Corten renders the answer, so a handler that
/// only draws dates takes neither. This is for the name itself (a log line, "Alerts follow America/Chicago time").
///
/// It is `None` until the runtime has run once on a page of the app (the first page a browser
/// loads, or a browser without JavaScript), so it is only taken as an `Option`: a bare
/// `ClientZone` does not compile. The answer differs by zone, so a [`Public`](crate::Public)
/// handler cannot take it either:
///
/// ```compile_fail,E0277
/// use corten::{prelude::*, ClientZone};
///
/// async fn schedule(zone: ClientZone) -> &'static str {
///     "scheduled"
/// }
/// # let _: Methods = get(schedule);
/// ```
///
/// ```compile_fail,E0277
/// use std::time::Duration;
/// use corten::{prelude::*, ClientZone};
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home)]
///     pub struct Home;
/// }
///
/// async fn home(zone: Option<ClientZone>) -> Public<String> {
///     Public::new(Duration::from_secs(60), format!("{zone:?}"))
/// }
/// # fn main() { let _ = url::router(); }
/// ```
///
/// Taking it in an app without `App::client_zone` is a 500 that names the setting in a debug
/// build, and logged as an error and `None` in a release build. A request missing the deadline
/// stage's context is a 500 in either build.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ClientZone(pub String);

/// The cookie the runtime keeps the browser's time zone in.
pub(crate) const ZONE_COOKIE: &str = "corten-zone";

/// An IANA zone name as a browser writes it: letters, digits and `/ _ + -`, at most 64 bytes.
pub(crate) fn zone_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && !value.starts_with(['/', '-', '+'])
        && value.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'+' | b'-'))
}

/// The zone the browser reported in the request's cookie, if it is a zone name.
pub(crate) fn zone_of(headers: &http::HeaderMap) -> Option<&str> {
    crate::security::cookie::get(headers, ZONE_COOKIE).filter(|name| zone_name(name))
}

/// A zone name kept for the request without allocating: at most 64 bytes, as `zone_name` allows.
#[cfg(feature = "zones")]
#[derive(Clone, Copy)]
pub(crate) struct ZoneName {
    len: u8,
    bytes: [u8; 64],
}

#[cfg(feature = "zones")]
impl ZoneName {
    /// The zone in the request's cookie, if any.
    pub(crate) fn of(cookies: http::header::ValueIter<'_, http::HeaderValue>) -> Option<Self> {
        let name = crate::security::cookie::get_in(cookies, ZONE_COOKIE).filter(|name| zone_name(name))?;
        let mut bytes = [0; 64];
        bytes[..name.len()].copy_from_slice(name.as_bytes());
        Some(ZoneName { len: name.len() as u8, bytes })
    }

    pub(crate) fn as_str(&self) -> &str {
        // Checked by `zone_name`: ASCII.
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).unwrap_or("")
    }
}

impl<S: Send + Sync> OptionalFromRequestParts<S> for ClientZone {
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN;
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Option<Self>, Response> {
        let context = parts.extensions.get::<Signal>().and_then(|signal| signal.shared().map(|shared| (signal, shared)));
        let Some((signal, shared)) = context else {
            return Err(Error::corten("corten::ClientZone: missing the deadline stage's client zone settings").into_response());
        };
        if !shared.client_zone {
            let message = "corten::ClientZone: the app does not learn its visitors' time zones; add App::client_zone()";
            if cfg!(debug_assertions) {
                return Err(Error::corten(message).with_status(StatusCode::INTERNAL_SERVER_ERROR).into_response());
            }
            tracing::error!("{message}");
            return Ok(None);
        }
        let zone = zone_of(&parts.headers).map(str::to_string);
        // The answer is for this zone: private. Not part of the page's key, as a caller is: the
        // layout does not change with it, and the cookie arrives after the first page, so keying
        // by it would load the next page in full, and the error page after a handler read it.
        signal.mark_personal();
        Ok(zone.map(ClientZone))
    }
}

/// Where a connection came from, by its listener's address type.
#[derive(Clone, Copy)]
pub(crate) enum Peer {
    Ip(IpAddr),
    /// A Unix socket: only this machine reaches it.
    #[cfg_attr(not(unix), allow(dead_code))]
    Local,
    /// A listener of the app's own whose address is neither.
    Unknown,
}

/// A connection's peer with the number of the server that accepted it: what its task lends
/// the thread while it polls a request. The number is two bytes after the peer's seventeen,
/// in what was padding in the connection's service and the request's future. The task itself
/// keeps the peer alone and takes the number from what its server gives every connection
/// ([`crate::app::OwnHttp1`]).
#[derive(Clone, Copy)]
pub(crate) struct Accepted {
    pub(crate) peer: Peer,
    pub(crate) server: crate::task::Serves,
}

impl Accepted {
    const NONE: Accepted = Accepted { peer: Peer::Unknown, server: crate::task::Serves::NONE };
}

/// The number of the server that accepted the connection of the request being polled on this
/// thread ([`crate::task::Serves`]).
pub(crate) fn server() -> crate::task::Serves {
    PEER.get().server
}

std::thread_local! {
    /// The peer of the request being polled on this thread, and its server's number, while
    /// [`WithPeer`] polls it.
    static PEER: std::cell::Cell<Accepted> = const { std::cell::Cell::new(Accepted::NONE) };
    /// Where the request being polled on this thread tells its connection its deadline, while
    /// [`WithPeer`] polls it, in an app whose routes' deadlines differ.
    static BOUND: std::cell::Cell<Option<Arc<Bound>>> = const { std::cell::Cell::new(None) };

    /// Whether the poll is of a route a tool's call reaches ([`Unbound`]).
    #[cfg(feature = "agent")]
    static FOR_TOOL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pin_project_lite::pin_project! {
    /// A request's future with its connection's peer at hand while it is polled, and the place to
    /// tell the connection the request's deadline ([`answering`]) where it keeps one. What the
    /// request moves to another task (a layer that spawns its call) does not have them there.
    pub(crate) struct WithPeer<F> {
        peer: Accepted,
        bound: Option<Arc<Bound>>,
        #[pin]
        inner: F,
    }
}

impl<F> WithPeer<F> {
    pub(crate) fn new(peer: Accepted, bound: Option<Arc<Bound>>, inner: F) -> Self {
        WithPeer { peer, bound, inner }
    }
}

/// Puts back the peer the thread had, also when what ran meanwhile panics.
struct Restore(Accepted);

impl Drop for Restore {
    fn drop(&mut self) {
        PEER.set(self.0);
    }
}

/// `call` with its connection's peer at hand: a service of the app's own may ask for it before it
/// makes the future [`WithPeer`] polls ([`crate::stage::Floor::client_ip`]).
#[inline]
pub(crate) fn lent<T>(peer: Accepted, call: impl FnOnce() -> T) -> T {
    let _restore = Restore(PEER.replace(peer));
    call()
}

impl<F: std::future::Future> std::future::Future for WithPeer<F> {
    type Output = F::Output;

    fn poll(self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<F::Output> {
        /// Takes the bound back from the thread, also when the poll panics.
        struct Lent<'a>(&'a mut Option<Arc<Bound>>, Option<Arc<Bound>>);
        impl Drop for Lent<'_> {
            fn drop(&mut self) {
                *self.0 = BOUND.replace(self.1.take());
            }
        }
        let this = self.project();
        let _restore = Restore(PEER.replace(*this.peer));
        let _lent = match this.bound.take() {
            None => None,
            bound => Some(Lent(this.bound, BOUND.replace(bound))),
        };
        this.inner.poll(cx)
    }
}

/// A request Corten makes while it answers another on the same connection (a route-derived MCP
/// tool's call, `crate::router::Reentry`), polled without the place [`answering`] tells the
/// connection a deadline: the connection keeps the deadline of the request it read, not that of
/// the route the request reaches. While it is polled, [`for_tool`] says so.
#[cfg(feature = "agent")]
pub(crate) struct Unbound<F>(pub(crate) F);

#[cfg(feature = "agent")]
impl<F: std::future::Future + Unpin> std::future::Future for Unbound<F> {
    type Output = F::Output;

    fn poll(mut self: std::pin::Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> std::task::Poll<F::Output> {
        /// Puts back what the thread had, also when the poll panics.
        struct Restore(Option<Arc<Bound>>, bool);
        impl Drop for Restore {
            fn drop(&mut self) {
                BOUND.set(self.0.take());
                FOR_TOOL.set(self.1);
            }
        }
        let _restore = Restore(BOUND.take(), FOR_TOOL.replace(true));
        std::pin::Pin::new(&mut self.0).poll(cx)
    }
}

/// Whether what is polled now is a route a tool's call reaches, whose JSON the call reads
/// ([`crate::body::Body::json`]). An answer made on another thread hears no.
#[cfg(feature = "agent")]
#[inline]
pub(crate) fn for_tool() -> bool {
    FOR_TOOL.get()
}

/// Tells the connection of the request being polled the request's deadline, for shutdown
/// ([`crate::app::Drain::each`]); nothing where it keeps none.
pub(crate) fn answering(deadline: Option<std::time::Duration>) {
    BOUND.with(|cell| {
        let bound = cell.take();
        if let Some(bound) = &bound {
            bound.set(deadline);
        }
        cell.set(bound);
    });
}

/// The client: the peer unless it is a trusted proxy (or local, with proxies), then the nearest
/// `forwarded` entry (right to left) that is not one. An entry that is not an address stops the
/// walk at the last address read.
fn client<'a>(peer: Peer, forwarded: impl Iterator<Item = &'a str>, proxies: &[Network]) -> Option<IpAddr> {
    let trusted = |ip: IpAddr| proxies.iter().any(|network| network.contains(ip));
    let mut last = match peer {
        Peer::Ip(ip) => Some(ip.to_canonical()),
        Peer::Local => None,
        Peer::Unknown => return None,
    };
    if proxies.is_empty() || last.is_some_and(|ip| !trusted(ip)) {
        return last;
    }
    for entry in forwarded {
        let Some(ip) = address(entry.trim()) else { return last };
        if !trusted(ip) {
            return Some(ip);
        }
        last = Some(ip);
    }
    last
}

/// An `X-Forwarded-For` entry: an address, with a port or in brackets as some proxies write it.
fn address(entry: &str) -> Option<IpAddr> {
    let ip = entry
        .parse::<IpAddr>()
        .ok()
        .or_else(|| entry.parse::<SocketAddr>().ok().map(|addr| addr.ip()))
        .or_else(|| entry.strip_prefix('[')?.strip_suffix(']')?.parse().ok())?;
    Some(ip.to_canonical())
}

/// An address or a network of them: `10.0.0.0/8`, `127.0.0.1`, `fc00::/7`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Network {
    ip: IpAddr,
    bits: u8,
}

impl Network {
    /// `text` as a network, or `None` when it is not one (a host bit set counts as not one, so a
    /// typo does not trust a wider network than meant).
    pub(crate) fn parse(text: &str) -> Option<Network> {
        let (ip, bits) = match text.split_once('/') {
            Some((ip, bits)) => (ip, Some(bits)),
            None => (text, None),
        };
        let ip = ip.parse::<IpAddr>().ok()?.to_canonical();
        let max = if ip.is_ipv4() { 32 } else { 128 };
        let bits = match bits {
            Some(bits) if !bits.is_empty() && bits.bytes().all(|b| b.is_ascii_digit()) => bits.parse::<u8>().ok()?,
            Some(_) => return None,
            None => max,
        };
        let network = Network { ip, bits };
        (bits <= max && network.masked(ip) == bits_of(ip)).then_some(network)
    }

    fn contains(&self, ip: IpAddr) -> bool {
        self.ip.is_ipv4() == ip.is_ipv4() && self.masked(ip) == bits_of(self.ip)
    }

    /// `ip`'s bits with those past the prefix cleared.
    fn masked(&self, ip: IpAddr) -> u128 {
        let width = if ip.is_ipv4() { 32 } else { 128 };
        let keep = u32::from(self.bits);
        let mask = if keep == 0 { 0 } else { u128::MAX << (width - keep) };
        bits_of(ip) & (mask & (u128::MAX >> (128 - width)))
    }
}

fn bits_of(ip: IpAddr) -> u128 {
    match ip {
        IpAddr::V4(ip) => u128::from(u32::from(ip)),
        IpAddr::V6(ip) => u128::from(ip),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `WithPeer` lends its connection's bound to the thread only while it polls, and takes it
    /// back when the poll panics, so no later request's deadline is written into it (#887).
    #[test]
    fn a_poll_lends_the_bound_and_takes_it_back_when_it_panics() {
        use std::{future::Future, task::Poll};
        let lent = || {
            BOUND.with(|cell| {
                let bound = cell.take();
                let some = bound.is_some();
                cell.set(bound);
                some
            })
        };
        let bound = Arc::new(Bound::new());
        let mut request = WithPeer::new(
            Accepted::NONE,
            Some(bound.clone()),
            std::future::poll_fn(|_| -> Poll<()> {
                assert!(lent(), "the thread has it while the request is polled");
                answering(Some(std::time::Duration::from_secs(7)));
                panic!("the handler panics");
            }),
        );
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        let polled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| std::pin::Pin::new(&mut request).poll(&mut cx)));
        assert!(polled.is_err());
        assert!(!lent(), "the thread has it no more");
        assert_eq!(Arc::strong_count(&bound), 2, "the request has it back");
    }

    /// A request Corten makes while it answers another (a route tool's call) does not tell the
    /// connection its own deadline: the connection keeps the one of the request it read, and has
    /// its place back after each poll, also when the poll panics. The thread says a tool's call
    /// reads the answer during those polls alone.
    #[cfg(feature = "agent")]
    #[test]
    fn a_request_made_inside_another_keeps_the_connection_s_deadline() {
        use std::{future::Future, task::Poll, time::Duration};
        let bound = Arc::new(Bound::new());
        bound.set(Some(Duration::from_secs(5)));
        let read = format!("{bound:?}");
        BOUND.set(Some(Arc::clone(&bound)));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        let mut inner = Unbound(std::future::poll_fn(|_| -> Poll<()> {
            assert!(for_tool());
            answering(Some(Duration::from_secs(90)));
            Poll::Ready(())
        }));
        assert!(!for_tool());
        assert!(std::pin::Pin::new(&mut inner).poll(&mut cx).is_ready());
        assert!(!for_tool());
        assert_eq!(format!("{bound:?}"), read, "the inner request's deadline does not reach it");
        let mut panics = Unbound(std::future::poll_fn(|_| -> Poll<()> { panic!("the route's handler panics") }));
        let polled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| std::pin::Pin::new(&mut panics).poll(&mut cx)));
        assert!(polled.is_err() && !for_tool());
        // The outer request still tells it its own.
        answering(Some(Duration::from_secs(90)));
        assert_ne!(format!("{bound:?}"), read, "the place is back on the thread");
        assert!(BOUND.take().is_some_and(|had| Arc::ptr_eq(&had, &bound)));
    }

    fn nets(list: &[&str]) -> Vec<Network> {
        list.iter().map(|n| Network::parse(n).unwrap()).collect()
    }

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn of(peer: Peer, forwarded: &str, proxies: &[&str]) -> Option<IpAddr> {
        client(peer, forwarded.split(',').rev().filter(|e| !e.is_empty()), &nets(proxies))
    }

    /// A zone's name is 1 to 64 letters, digits and `/`, `_`, `+` and `-`, and starts with none of
    /// `/`, `-` and `+`. The cookie it comes from is the client's to write, and [`ZoneName`] has
    /// room for 64 bytes.
    #[test]
    fn a_zone_name_is_up_to_64_bytes_of_a_zones_letters() {
        let longest = "A".repeat(64);
        for name in ["UTC", "America/Argentina/Buenos_Aires", "America/Port-au-Prince", "Etc/GMT+5", "Etc/GMT-14", &longest] {
            assert!(zone_name(name), "{name}");
        }
        let longer = "A".repeat(65);
        for name in ["", "/etc/localtime", "-UTC", "+05:00", "+05", "../UTC", "Europe/Z\u{fc}rich", "UTC ", "Etc.UTC", &longer] {
            assert!(!zone_name(name), "{name}");
        }
        #[cfg(feature = "zones")]
        for (name, kept) in [(&longest, Some(&longest)), (&longer, None)] {
            let mut headers = HeaderMap::new();
            headers.insert(http::header::COOKIE, format!("{ZONE_COOKIE}={name}").parse().unwrap());
            let read = ZoneName::of(headers.get_all(http::header::COOKIE).iter());
            assert_eq!(read.as_ref().map(ZoneName::as_str), kept.map(String::as_str), "{} bytes", name.len());
        }
    }

    #[test]
    fn networks_parse_as_written() {
        assert!(Network::parse("10.0.0.0/8").is_some());
        assert!(Network::parse("127.0.0.1").is_some());
        assert!(Network::parse("fc00::/7").is_some());
        assert!(Network::parse("0.0.0.0/0").is_some());
        for wrong in ["10.0.0.1/8", "10.0.0.0/33", "10.0.0.0/", "10.0.0.0/+8", "shop.example", "::1/129", ""] {
            assert_eq!(Network::parse(wrong), None, "{wrong}");
        }
        let private = Network::parse("172.16.0.0/12").unwrap();
        assert!(private.contains(ip("172.31.255.255")));
        assert!(!private.contains(ip("172.32.0.0")));
        assert!(!private.contains(ip("::ffff:172.16.0.1")), "callers canonicalize first");
        assert!(Network::parse("fc00::/7").unwrap().contains(ip("fd12::1")));
        assert!(Network::parse("::ffff:10.0.0.0/104").is_none(), "a mapped network is read as IPv4, so /104 is too long");
        assert!(Network::parse("::ffff:10.0.0.1").unwrap().contains(ip("10.0.0.1")));
    }

    #[test]
    fn without_proxies_the_peer_is_the_client() {
        let peer = Peer::Ip(ip("203.0.113.9"));
        assert_eq!(of(peer, "198.51.100.1", &[]), Some(ip("203.0.113.9")));
        assert_eq!(of(Peer::Ip(ip("::ffff:203.0.113.9")), "", &[]), Some(ip("203.0.113.9")));
        assert_eq!(of(Peer::Local, "198.51.100.1", &[]), None);
        assert_eq!(of(Peer::Unknown, "198.51.100.1", &["0.0.0.0/0"]), None);
    }

    #[test]
    fn a_peer_that_is_not_a_proxy_is_the_client_whatever_it_forwards() {
        assert_eq!(of(Peer::Ip(ip("203.0.113.9")), "198.51.100.1", &["10.0.0.0/8"]), Some(ip("203.0.113.9")));
    }

    #[test]
    fn behind_proxies_the_nearest_address_that_is_not_one() {
        let proxies = ["10.0.0.0/8", "fc00::/7"];
        let peer = Peer::Ip(ip("10.0.0.2"));
        // The client wrote 1.1.1.1 itself; 198.51.100.7 is what the first proxy saw.
        assert_eq!(of(peer, "1.1.1.1, 198.51.100.7, 10.0.0.1", &proxies), Some(ip("198.51.100.7")));
        assert_eq!(of(peer, "198.51.100.7:4711", &proxies), Some(ip("198.51.100.7")));
        assert_eq!(of(peer, "[2001:db8::7]:4711", &proxies), Some(ip("2001:db8::7")));
        assert_eq!(of(peer, "[2001:db8::7]", &proxies), Some(ip("2001:db8::7")));
        assert_eq!(of(peer, "::ffff:198.51.100.7", &proxies), Some(ip("198.51.100.7")));
        // Only proxies: the furthest one is as near as it goes.
        assert_eq!(of(peer, "10.0.0.9, 10.0.0.1", &proxies), Some(ip("10.0.0.9")));
        // No header: the proxy itself.
        assert_eq!(of(peer, "", &proxies), Some(ip("10.0.0.2")));
        // An entry that is not an address stops at the last address read.
        assert_eq!(of(peer, "198.51.100.7, unknown, 10.0.0.1", &proxies), Some(ip("10.0.0.1")));
        assert_eq!(of(Peer::Local, "198.51.100.7", &proxies), Some(ip("198.51.100.7")));
        assert_eq!(of(Peer::Local, "", &proxies), None);
    }
}
