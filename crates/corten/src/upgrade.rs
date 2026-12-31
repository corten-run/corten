//! A route that switches its connection to another protocol: a WebSocket, or a tunnel that relays
//! an upstream's switch. See [`Upgrade`].

use std::{
    future::Future,
    io,
    pin::Pin,
    sync::{Arc, Mutex, OnceLock},
    task::{Context, Poll},
};

use crate::extract::{FromRequestParts, OptionalFromRequestParts};
use crate::response::IntoResponse;
use crate::response::Response;
use http::header;
use http::request::Parts;
use http::HeaderMap;
use http::HeaderName;
use http::HeaderValue;
use http::Method;
use http::StatusCode;
use http::Version;
#[cfg(test)]
#[path = "upgrade_oracle.rs"]
pub(crate) mod oracle;
#[cfg(test)]
use oracle::{HyperCommit, HyperRequest, OnUpgrade, TokioIo, TunnelHyper, Upgraded};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use crate::{signal::ServerStop, Error, Signal};

/// A request that asks to switch protocols (`Connection: upgrade`, `Upgrade: websocket`): the
/// handler answers it with a [`Switch`], and its work then runs on the connection's [`Stream`].
/// It is a route like any other, so it takes `Caller<T>` and is in a routes module, an area or an
/// API, and a browser's switch from another site is refused (403) as a cross-site write is. A
/// request that does not ask to switch is answered 400, as is one whose `Connection` named
/// `upgrade` only once a layer added it, and a route that does not take `Upgrade` never
/// switches. An offer with no protocol or an invalid protocol name or version
/// also gets a 400. A URL that is both a page (or a relayed answer) and a socket takes
/// `Option<Upgrade>`, which is `None` for a request that does not ask, and answers
/// [`SwitchOr`]. A switch cannot check its origin without the deadline stage's policy context;
/// missing context is a 500.
///
/// Corten reads the handshake and hands over the bytes; frames are the app's to read, for
/// example with `tokio_tungstenite::WebSocketStream::from_raw_socket(stream, Role::Server, config)`,
/// whose config sets the largest message and how much may wait to be sent.
///
/// ```
/// use corten::{prelude::*, upgrade::{Switch, Upgrade}};
/// use tokio::io::{AsyncReadExt, AsyncWriteExt};
///
/// async fn echo(upgrade: Upgrade) -> corten::Result<Switch> {
///     upgrade.websocket(|mut stream, signal| async move {
///         let mut buf = [0u8; 1024];
///         // One wait for the whole loop: this signal's wait allocates, so it is not made anew
///         // for each read.
///         let mut stopped = std::pin::pin!(signal.aborted());
///         // Raw bytes here; a WebSocket library reads them as frames.
///         loop {
///             let read = tokio::select! {
///                 read = stream.read(&mut buf) => read,
///                 // The app is shutting down: a WebSocket would send its close frame here.
///                 _ = &mut stopped => break,
///             };
///             match read {
///                 Ok(0) | Err(_) => break,
///                 Ok(n) => {
///                     if stream.write_all(&buf[..n]).await.is_err() {
///                         break;
///                     }
///                 }
///             }
///         }
///     })
/// }
/// # let _: Methods = get(echo);
/// ```
pub struct Upgrade {
    on: On,
    protocol: HeaderValue,
    websocket: bool,
    websocket_key: Result<HeaderValue, BadHandshake>,
}

/// Kept as the error's source so its response can carry the handshake's required headers,
/// as a `Refused` carries its challenge, without adding headers to every `Error`.
#[derive(Debug)]
pub(crate) struct WrongVersion;

impl std::fmt::Display for WrongVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a WebSocket handshake must be version 13")
    }
}

impl std::error::Error for WrongVersion {}

impl WrongVersion {
    /// The headers its refusal at `status` (a 400 or a 426) carries: the version this server
    /// speaks (RFC 6455, 4.2.2 and 4.4), and on a 426 the `Upgrade` it must have, with its
    /// `Connection` option (RFC 9110, 15.5.22 and 7.8). Only `websocket` knows which protocol
    /// to name.
    pub(crate) fn headers(status: StatusCode, headers: &mut HeaderMap) {
        headers.insert(header::SEC_WEBSOCKET_VERSION, HeaderValue::from_static("13"));
        if status == StatusCode::UPGRADE_REQUIRED {
            headers.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
            headers.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
        }
    }
}

/// Whether a request asks to switch protocols: a `GET` with `Upgrade` and `upgrade` among its
/// `Connection` tokens, over HTTP/1.1 or later. An HTTP/1.0 request's `Upgrade` is ignored
/// (RFC 9110, 7.8), so it is answered as one that does not ask; an HTTP/2 request goes on to
/// `Upgrade::take`, which says its connection cannot switch.
pub(crate) fn asks(parts: &Parts) -> bool {
    parts.method == Method::GET
        && parts.version >= Version::HTTP_11
        && parts.headers.contains_key(header::UPGRADE)
        && connection_upgrades(&parts.headers)
}

fn connection_upgrades(headers: &HeaderMap) -> bool {
    let upgrades =
        |value: &HeaderValue| value.as_bytes().eq_ignore_ascii_case(b"upgrade") || crate::h1::head::has_token(value, "upgrade");
    if headers.len() == headers.keys_len() {
        headers.get(header::CONNECTION).is_some_and(upgrades)
    } else {
        headers.get_all(header::CONNECTION).iter().any(upgrades)
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Upgrade {
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN;
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Response> {
        if !asks(parts) {
            return Err(Error::corten(
                "this route switches protocols: send an HTTP/1.1 GET with Connection: upgrade and an Upgrade header",
            )
            .with_status(StatusCode::BAD_REQUEST)
            .into_response());
        }
        Upgrade::take(parts).map_err(IntoResponse::into_response)
    }
}

/// `None` for a request that does not ask to switch; one that asks is held to what [`Upgrade`]
/// is (a switch from another site's page is a 403).
impl<S: Send + Sync> OptionalFromRequestParts<S> for Upgrade {
    const __FILLED: crate::handler::Filled = crate::handler::Filled::BY_CORTEN;
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Option<Self>, Response> {
        if !asks(parts) {
            return Ok(None);
        }
        Upgrade::take(parts).map(Some).map_err(IntoResponse::into_response)
    }
}

impl Upgrade {
    /// The switch a request asks for, once it is allowed.
    fn take(parts: &mut Parts) -> Result<Upgrade, Error> {
        // A WebSocket's handshake is a GET that carries the user's cookies with no CORS check, so
        // it is held to what a write is: the app's own pages, an origin the policy allows, or a
        // client that is not a browser. Checked here, where it costs other requests nothing:
        // looking for `Upgrade` on every GET cost 130 instructions a request, hyper's mark 50.
        let shared =
            parts.extensions.get::<Signal>().and_then(Signal::shared).ok_or_else(|| {
                Error::corten("corten::Upgrade: missing the deadline stage's allowed origins and HTTPS setting")
            })?;
        // Under an API, the sites it allows too, without cookies, as for its writes, unless the route
        // says `without(allowed_origins)`: the stages, which read that word, are behind it here.
        let own_origin = || {
            let route = parts.extensions.get::<crate::router::MatchedPath>();
            route.is_some_and(|route| shared.own_origin.iter().any(|own| own == route.as_str()))
        };
        let api = || shared.scopes.as_ref().and_then(|scopes| scopes.mount(parts.uri.path())).filter(|_| !own_origin());
        if !crate::security::write_allowed(&shared.allowed_origins, shared.https_only, &parts.uri, &parts.headers)
            && !api().is_some_and(|mount| mount.admits(&parts.headers))
        {
            return Err(Error::corten("a switch from another site's page is refused, as a cross-site write is")
                .with_status(StatusCode::FORBIDDEN));
        }
        let on = parts.extensions.remove::<Native>().map(On::Native);
        #[cfg(test)]
        let on = on.or_else(|| {
            let request = parts.extensions.remove::<HyperRequest>()?;
            Some(On::Hyper(request, parts.extensions.remove::<OnUpgrade>()?))
        });
        let Some(on) = on else {
            return Err(Error::corten(
                "this connection cannot switch protocols: an HTTP/1.1 connection of corten::serve or a corten::Server can (not HTTP/2, not a test's app.test())",
            )
            .with_status(StatusCode::BAD_REQUEST));
        };
        let mut first = None;
        let mut websocket = false;
        for value in parts.headers.get_all(header::UPGRADE) {
            for item in protocols(value.to_str().map_err(|_| invalid_offer())?) {
                let Some((name, version)) = protocol(item) else { return Err(invalid_offer()) };
                first.get_or_insert((item, value));
                websocket |= version.is_none() && name.eq_ignore_ascii_case("websocket");
            }
        }
        let (item, value) = first.ok_or_else(invalid_offer)?;
        let protocol = if item.as_bytes() == value.as_bytes() {
            value.clone()
        } else {
            HeaderValue::from_str(item).expect("a validated protocol is a header value")
        };
        let websocket_key = websocket_key(&parts.headers, on.wire_key()).cloned();
        Ok(Upgrade { on, protocol, websocket, websocket_key })
    }

    /// The client's first offered protocol, with its original case and optional version. Empty
    /// items are ignored and all `Upgrade` lines are read in order. RFC 9110 7.8 puts the client's
    /// preference first, so this is the single protocol [`Self::switch`] selects by default.
    pub fn protocol(&self) -> &str {
        self.protocol.to_str().unwrap_or("")
    }

    /// Accepts a WebSocket handshake (RFC 6455): a 101 with its `Sec-WebSocket-Accept`, and
    /// `run` on the connection once it has switched. `websocket` can be anywhere in the offer,
    /// matched without regard to case (RFC 6455 4.2.1). The 101 names only `websocket`, the
    /// protocol selected, rather than echoing the client's list (RFC 9110 7.8).
    ///
    /// A handshake needs exactly one `Sec-WebSocket-Key`, the standard base64 of 16 bytes,
    /// or it gets a 400. One without exactly one `Sec-WebSocket-Version: 13` gets a 426
    /// with `Sec-WebSocket-Version: 13`, `Upgrade: websocket` and `Connection: upgrade`,
    /// including on the app's error page. Given a 400 with [`Error::with_status`], it keeps only
    /// `Sec-WebSocket-Version: 13`; any other status (a 404 that hides the socket) carries none of
    /// them.
    ///
    /// A subprotocol the route selects ([`Switch::header`] with `Sec-WebSocket-Protocol`) must be
    /// one of the values the client offered, alone on one line and in the client's case, with no
    /// space around it (RFC 6455 4.2.2); a 101 with any other `Sec-WebSocket-Protocol` is
    /// answered with an empty 500. So is a 101 whose subprotocol a layer replaced or removed, or
    /// added where the route selected none: the work runs for the route's choice only.
    pub fn websocket<F, Fut>(self, run: F) -> crate::Result<Switch>
    where
        F: FnOnce(Stream, Signal) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        if !self.websocket {
            return Err(Error::corten(format!("the request asks to switch to {:?}, not websocket", self.protocol()))
                .with_status(StatusCode::BAD_REQUEST));
        }
        let key = match &self.websocket_key {
            Ok(key) => key,
            Err(BadHandshake::Version) => return Err(Error::corten(WrongVersion).with_status(StatusCode::UPGRADE_REQUIRED)),
            Err(BadHandshake::Key) => {
                return Err(Error::corten("a WebSocket handshake needs one Sec-WebSocket-Key, the base64 of 16 bytes")
                    .with_status(StatusCode::BAD_REQUEST))
            }
        };
        // A layer may have changed the request's key. The helper answers the key it was given;
        // the connection always checks the one that came over the wire.
        let accepted = match self.on.wire_key() {
            Some(original) if original.key == *key => original.accept().clone(),
            _ => accept_value(key),
        };
        // Leave room for the policy and cache lines App adds to the handshake.
        let mut headers = crate::h1::head::answer_headers();
        headers.insert(header::SEC_WEBSOCKET_ACCEPT, accepted);
        // In the order the 101 has always had its lines: accept, connection, upgrade.
        headers.insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
        headers.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
        Ok(Self::register(self.on, headers, run, true))
    }

    /// Switches with `headers` (an upstream's 101, relayed) and runs `run` on the connection
    /// once it has: for a tunnel that passes bytes both ways, or a protocol of the app's own.
    /// If omitted from `headers`, `Connection` defaults to `upgrade` and `Upgrade` to the first
    /// offered protocol (see [`Self::protocol`]). Supply `Upgrade` to select a different offer
    /// or list the protocol layers the upstream actually switched to. A relayed WebSocket 101
    /// (`Upgrade: websocket`) is held to what [`Self::websocket`]'s is: its
    /// `Sec-WebSocket-Accept` and any `Sec-WebSocket-Protocol` are checked against the request as
    /// it came over the wire, and the final 101 must carry the `Sec-WebSocket-Protocol` the
    /// [`Switch`] has when it is converted to a response (or none, if it has none): the one in
    /// `headers`, or one [`Switch::header`] set after it.
    pub fn switch<F, Fut>(self, mut headers: HeaderMap, run: F) -> Switch
    where
        F: FnOnce(Stream, Signal) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        headers.entry(header::CONNECTION).or_insert(HeaderValue::from_static("upgrade"));
        headers.entry(header::UPGRADE).or_insert(self.protocol);
        Self::register(self.on, headers, run, false)
    }

    /// Leaves `run` with this request's offer, where only the connection can start it: nothing
    /// is spawned or waited on here or when the [`Switch`] is converted to a response.
    fn register<F, Fut>(on: On, headers: HeaderMap, run: F, websocket: bool) -> Switch
    where
        F: FnOnce(Stream, Signal) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let mut res = StatusCode::SWITCHING_PROTOCOLS.into_response();
        *res.headers_mut() = headers;
        let registered = match on {
            #[cfg(test)]
            On::Hyper(request, on) => request.0.register((on, oracle::start_hyper(run))).then_some(Registered::Hyper(request)),
            On::Native(native) => native.0.register(start(run)).then_some(Registered::Native(native)),
        };
        Switch { res, registered, websocket }
    }
}

enum On {
    #[cfg(test)]
    Hyper(HyperRequest, OnUpgrade),
    Native(Native),
}

impl On {
    fn wire_key(&self) -> Option<&WebSocketKey> {
        match self {
            #[cfg(test)]
            Self::Hyper(request, _) => request.0.websocket_key.as_ref(),
            Self::Native(native) => native.0.websocket_key.as_ref(),
        }
    }
}

/// Marks a request the router sent to the tunnel endpoint, which no path reaches: the host check
/// passes its target, and it is always read as a document's request, never as one of the browser
/// runtime's modes. It takes no part in the claim, which is the [`Connect`]'s alone.
#[derive(Clone)]
pub(crate) enum TunnelRoute {
    Selected,
    Admitted,
}

#[derive(Clone)]
struct TunnelNative(Native);

#[derive(Clone, Copy)]
pub(crate) enum TunnelRefusal {
    Content,
    Continue,
    /// Middleware took the target's authority off the request. Where a tower layer took it, the
    /// router finds no tunnel in the request and never sends it to the endpoint.
    Target,
}

impl TunnelRefusal {
    pub(crate) fn status(self) -> StatusCode {
        match self {
            Self::Content | Self::Target => StatusCode::BAD_REQUEST,
            Self::Continue => StatusCode::EXPECTATION_FAILED,
        }
    }

    pub(crate) fn response(self) -> Response {
        crate::cache::unshared(self.status().into_response())
    }
}

/// Replace the head after the switch decision, when none of the app's fields or markers may
/// survive. Clearing both maps keeps their storage for the wire refusal. The caller discards
/// the body and applies the connection's closing rules.
#[cold]
pub(crate) fn refuse_switch<B>(res: &mut http::Response<B>, status: StatusCode) {
    *res.status_mut() = status;
    *res.version_mut() = Version::HTTP_11;
    res.headers_mut().clear();
    res.headers_mut().insert(header::CACHE_CONTROL, crate::cache::PRIVATE_NO_STORE);
    res.extensions_mut().clear();
    res.extensions_mut().insert(crate::cache::Unshared);
}

/// A CONNECT has no content (RFC 9110 9.3.6). Any transfer coding or nonzero or invalid
/// length is a 400 (RFC 9112 6.3, RFC 9110 15.5.1); the endpoint cannot honor a request for
/// 100 Continue and answers 417 instead (RFC 9110 10.1.1 and 15.5.18).
pub(crate) fn tunnel_framing(headers: &HeaderMap) -> Option<TunnelRefusal> {
    if headers.contains_key(header::TRANSFER_ENCODING)
        || headers.get_all(header::CONTENT_LENGTH).iter().any(|value| {
            let digits = value.as_bytes();
            digits.is_empty() || digits.iter().any(|&digit| digit != b'0')
        })
    {
        Some(TunnelRefusal::Content)
    } else if headers.get_all(header::EXPECT).iter().any(|value| crate::h1::head::has_token(value, "100-continue")) {
        Some(TunnelRefusal::Continue)
    } else {
        None
    }
}

/// Called at the tunnel endpoint, after policy and middleware, even when the handler does
/// not take the socket. Check the wire framing as well as the headers a layer passed on;
/// changing the headers cannot move the reader's HTTP boundary.
pub(crate) fn admit_tunnel(parts: &mut Parts) -> Result<Connect, TunnelRefusal> {
    let native = parts.extensions.remove::<TunnelNative>().map(|TunnelNative(offer)| offer);
    let refusal = native.as_ref().and_then(|offer| offer.0.tunnel_refusal);
    #[cfg(test)]
    let hyper = parts.extensions.remove::<TunnelHyper>().map(|TunnelHyper(offer)| offer);
    #[cfg(test)]
    let refusal = refusal.or_else(|| hyper.as_ref().and_then(|offer| offer.0.tunnel_refusal));
    if let Some(refusal) = refusal.or_else(|| tunnel_framing(&parts.headers)) {
        return Err(refusal);
    }
    let authority = parts.uri.authority().cloned().ok_or(TunnelRefusal::Target)?;
    parts.extensions.insert(TunnelRoute::Admitted);
    let offer = native.map(Registered::Native);
    #[cfg(test)]
    let offer = offer.or(hyper.map(Registered::Hyper));
    Ok(Connect { authority, offer })
}

/// A `CONNECT` request that [`App::connect`](crate::App::connect)'s endpoint admitted: the first
/// argument of the handler given to it, and of no other. It is what a tunnel is claimed with, so
/// a claim cannot be written anywhere else. The connection checks the final answer again.
///
/// ```
/// use corten::{http::{uri::Authority, HeaderMap, StatusCode}, prelude::*, upgrade::{Connect, Switch}, Error};
///
/// /// The app's own check of who is asking, and of the exact destination and port.
/// type MayOpen = fn(&HeaderMap, &Authority) -> bool;
///
/// async fn echo(connect: Connect, headers: HeaderMap, State(may_open): State<MayOpen>) -> corten::Result<Switch> {
///     if !may_open(&headers, connect.authority()) {
///         return Err(Error::status(StatusCode::FORBIDDEN));
///     }
///     connect.tunnel(|mut stream, _signal| async move {
///         // Sends the client's bytes back to it. A proxy copies them to its peer instead.
///         let (mut from, mut to) = tokio::io::split(&mut stream);
///         let _ = tokio::io::copy(&mut from, &mut to).await;
///     })
/// }
/// # fn app(may_open: MayOpen) -> App {
/// App::new(Routes::new()).connect(echo, may_open)
/// # }
/// ```
///
/// No route is given one:
///
/// ```compile_fail,E0277
/// use corten::{prelude::*, upgrade::{Connect, Switch}};
///
/// async fn relay(connect: Connect) -> corten::Result<Switch> {
///     connect.tunnel(|_stream, _signal| async {})
/// }
/// let _: Methods = get(relay);
/// ```
pub struct Connect {
    authority: http::uri::Authority,
    /// What the connection offered; none where no connection parsed the request (a test's call).
    offer: Option<Registered>,
}

impl Connect {
    /// The target the client asks for, `host:port`, as the request has it after the app's
    /// middleware. It is any syntactically valid one, IP literals, loopback and link-local
    /// addresses included: authorize the exact host and port before connecting to it.
    pub fn authority(&self) -> &http::uri::Authority {
        &self.authority
    }

    /// Accepts the tunnel, with `run` on the connection once it is open. Authorize the
    /// destination before calling this, then return the answer. The connection starts `run` only
    /// if its final successful answer still carries this request's acceptance, after sending its
    /// head. Middleware can edit the head; replacing the body discards the acceptance. A `2xx`
    /// without it, including one from a handler that never called this, becomes a closing `501`.
    /// The stream holds the connection permit and includes bytes read ahead. The callback gets
    /// the same shutdown [`Signal`] contract as that of [`Upgrade::switch`], including for
    /// retained clones: it aborts at process drain, at the stop of the server that accepted the
    /// connection, or when that server's serving future is dropped.
    ///
    /// A request that no connection of Corten's offers a tunnel for, such as a test's call of
    /// the app's router, is answered `501`.
    pub fn tunnel<F, Fut>(self, run: F) -> crate::Result<Switch>
    where
        F: FnOnce(Stream, Signal) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let claimed = match self.offer {
            Some(Registered::Native(offer)) => offer.0.register(start(run)).then_some(Registered::Native(offer)),
            #[cfg(test)]
            Some(Registered::Hyper(offer)) => offer.claim(run).then_some(Registered::Hyper(offer)),
            None => None,
        };
        let claimed =
            claimed.ok_or_else(|| Error::corten("no CONNECT tunnel on this request").with_status(StatusCode::NOT_IMPLEMENTED))?;
        Ok(Switch { res: Response::new(crate::body::Body::tunnel(TunnelCommit(claimed))), registered: None, websocket: false })
    }
}

/// A handler of [`App::connect`](crate::App::connect): an async function of the [`Connect`] and
/// then up to six readers of the request's parts, as a route's handler has them, with the state
/// they read (`()` for none). It is `Clone`, as each request runs a copy, and answers anything a
/// handler does. A reader's rejection is sent in the answer's place and opens no tunnel.
///
/// ```
/// use corten::{http::StatusCode, prelude::*, upgrade::{Connect, Switch}, Error};
///
/// #[derive(Clone)]
/// struct Peers(&'static [&'static str]);
///
/// async fn relay(connect: Connect, State(peers): State<Peers>) -> corten::Result<Switch> {
///     if !peers.0.iter().any(|peer| connect.authority() == *peer) {
///         return Err(Error::status(StatusCode::FORBIDDEN));
///     }
///     connect.tunnel(|_stream, _signal| async {})
/// }
/// let _ = App::new(Routes::new()).connect(relay, Peers(&["peer.example:443"]));
/// ```
///
/// A `CONNECT` has no content, so one that reads the body does not compile:
///
/// ```compile_fail,E0277
/// use corten::{http::StatusCode, prelude::*, upgrade::{Connect, Switch}};
///
/// async fn relay(connect: Connect, _body: String) -> corten::Result<Switch> {
///     connect.tunnel(|_stream, _signal| async {})
/// }
/// let _ = App::new(Routes::new()).connect(relay, ());
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a tunnel's handler with the state `{S}`",
    label = "not a handler of App::connect",
    note = "it is an async function whose first argument is `upgrade::Connect`, and then at most six readers of the request's parts (`HeaderMap`, `Method`, `Caller<T>`, `State<T>`), with the state they read given to `App::connect` (`()` for none)",
    note = "a CONNECT has no content, so none of them reads the body; the handler and what it captures are `Clone`, and its answer is `IntoResponse`"
)]
pub trait ConnectFn<T, S>: Clone + Send + Sync + 'static {
    #[doc(hidden)]
    fn answer(self, connect: Connect, parts: Parts, state: S) -> impl Future<Output = Response> + Send + 'static;
}

macro_rules! connect_fn {
    ($($t:ident),*) => {
        #[allow(non_snake_case, unused_mut, unused_variables)]
        impl<F, Fut, R, S, $($t,)*> ConnectFn<($($t,)*), S> for F
        where
            F: FnOnce(Connect, $($t,)*) -> Fut + Clone + Send + Sync + 'static,
            Fut: Future<Output = R> + Send + 'static,
            R: IntoResponse,
            S: Send + Sync + 'static,
            $($t: FromRequestParts<S> + Send + 'static,)*
        {
            fn answer(self, connect: Connect, mut parts: Parts, state: S) -> impl Future<Output = Response> + Send + 'static {
                async move {
                $(
                    let $t = match $t::from_request_parts(&mut parts, &state).await {
                        Ok(value) => value,
                        Err(rejection) => return crate::cache::unshared(rejection.into_response()),
                    };
                )*
                self(connect, $($t,)*).await.into_response()
                }
            }
        }
    };
}
connect_fn!();
connect_fn!(T1);
connect_fn!(T1, T2);
connect_fn!(T1, T2, T3);
connect_fn!(T1, T2, T3, T4);
connect_fn!(T1, T2, T3, T4, T5);
connect_fn!(T1, T2, T3, T4, T5, T6);

/// The callback of a switch or a tunnel, as its connection starts it: a task of its own, given
/// the socket and the signal that hears its server's stop.
fn start<F, Fut>(run: F) -> Start
where
    F: FnOnce(Stream, Signal) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    Box::new(move |mut stream| {
        tokio::spawn(async move {
            let signal = stream.signal();
            run(stream, signal).await
        });
    })
}

/// This request's offer on the own connection, which starts its work on the socket.
#[derive(Clone)]
pub(crate) struct Native(Arc<Offer<Start>>);

/// The offer a switch or CONNECT helper registered its work with.
enum Registered {
    Native(Native),
    #[cfg(test)]
    Hyper(HyperRequest),
}

/// The successful answer returned by the tunnel helper, bound to its wire request.
pub(crate) struct TunnelCommit(Registered);

/// The marker a [`Switch`] adds when it is converted to a response: which request's helper
/// registered the work, and what it selected, and nothing more. A layer that builds a fresh 101
/// with the same lines and moves the whole extension map onto it has kept the helper's answer,
/// since every line the rule names is compared on the final answer against the selection and
/// against the request as it came over the wire ([`Offer::accepts`]); one that changes any of
/// them starts nothing. A 101 with a helper's marker (Corten's, or in tests that of hyper's
/// reference connection) that does not commit its own request's switch starts nothing and is
/// replaced with a refusal. One that carries its own connection's valid marker and also a marker
/// of the other connection's kind commits by its own; the foreign marker authorizes nothing and
/// starts nothing.
#[derive(Clone)]
struct Commit(Native, Selection, Subprotocol);

/// The `Sec-WebSocket-Protocol` a [`Switch`] carried when it became a response: a WebSocket's
/// final 101 must carry the same, as it must name the same `Upgrade` ([`Selection`]).
#[derive(Clone)]
enum Subprotocol {
    None,
    One(HeaderValue),
    /// More than one line, which no final 101 can carry (RFC 6455 4.2.2).
    Several,
}

impl Subprotocol {
    /// One look at a response with no subprotocol, and nothing allocated.
    fn from_headers(headers: &HeaderMap) -> Self {
        let mut lines = headers.get_all(header::SEC_WEBSOCKET_PROTOCOL).iter();
        match (lines.next(), lines.next()) {
            (None, _) => Self::None,
            (Some(one), None) => Self::One(one.clone()),
            (Some(_), Some(_)) => Self::Several,
        }
    }
}

/// The `Upgrade` the helper selected, in order, before middleware: a 101 that names anything
/// else does not start the work registered for it.
#[derive(Clone)]
enum Selection {
    WebSocket,
    /// One line that is not a WebSocket's, as `curl --http2` sends (`h2c`): held with nothing allocated.
    One(HeaderValue),
    Lines(Vec<HeaderValue>),
}

impl Selection {
    fn from_headers(headers: &HeaderMap) -> Self {
        match single_header(headers, header::UPGRADE) {
            Some(one) if one.as_bytes().eq_ignore_ascii_case(b"websocket") => Self::WebSocket,
            Some(one) => Self::One(one.clone()),
            None => Self::Lines(headers.get_all(header::UPGRADE).iter().cloned().collect()),
        }
    }

    fn lines(&self) -> &[HeaderValue] {
        static WEBSOCKET: [HeaderValue; 1] = [HeaderValue::from_static("websocket")];
        match self {
            Self::WebSocket => &WEBSOCKET,
            Self::One(value) => std::slice::from_ref(value),
            Self::Lines(values) => values,
        }
    }
}

struct Offer<W, H = ()> {
    protocols: Selection,
    websocket_key: Option<WebSocketKey>,
    tunnel_refusal: Option<TunnelRefusal>,
    pending: Mutex<Pending<W, H>>,
}

/// A WebSocket handshake's fields as the request came over the wire.
struct WebSocketKey {
    key: HeaderValue,
    accepted: OnceLock<HeaderValue>,
    /// The `Sec-WebSocket-Protocol` lines: empty, with nothing allocated, when it offers none.
    subprotocols: Box<[HeaderValue]>,
}

impl WebSocketKey {
    fn accept(&self) -> &HeaderValue {
        self.accepted.get_or_init(|| accept_value(&self.key))
    }

    /// RFC 6455 4.2.2 and 4.1: the 101 selects no subprotocol, or one line holding exactly one of
    /// the values the client offered, compared byte for byte; and it is what the `Switch` carried
    /// when it became a response (`chosen`), so a layer can neither replace nor remove the
    /// route's choice, nor add one where the route chose none. One look at a 101 that has none.
    fn selects_subprotocol(&self, headers: &HeaderMap, chosen: &Subprotocol) -> bool {
        let mut lines = headers.get_all(header::SEC_WEBSOCKET_PROTOCOL).iter();
        match (lines.next(), chosen) {
            (None, Subprotocol::None) => true,
            (Some(selected), Subprotocol::One(chosen)) => selected == chosen && lines.next().is_none() && self.offers(selected),
            _ => false,
        }
    }

    #[cold]
    fn offers(&self, selected: &HeaderValue) -> bool {
        let Ok(selected) = selected.to_str() else { return false };
        token(selected)
            && self
                .subprotocols
                .iter()
                .filter_map(|line| line.to_str().ok())
                .flat_map(protocols)
                .any(|offered| offered == selected)
    }
}

/// Starts a callback on its socket. The stream carries the stop of the server that accepted the
/// connection ([`Stream::signal`]), so the starter takes what it took before the stop was told:
/// one argument more made its task's future a value copied through `tokio::spawn` (128
/// instructions a switch, counted).
type Start = Box<dyn FnOnce(Stream) + Send>;
enum Pending<W, H> {
    Open(H),
    Work(W),
    Closed,
}

/// The connection's end of an offer, tied to the request even if middleware retains extensions.
/// Drop cancels it, so a stale upgrade cannot register or start work later.
pub(crate) struct Offered {
    native: Native,
    pub(crate) tunnel: bool,
    /// The client is still waiting for the connection to send 100 Continue.
    pub(crate) expects: bool,
    /// The connection had heard its server's stop when it handed the socket off, as it says
    /// itself (`h1::serve_with_readiness`): the work then starts with a signal that has aborted,
    /// and otherwise is given a receiver that has not seen the stop ([`ServerStop::Watched`]).
    pub(crate) stopping: bool,
}

impl Offered {
    pub(crate) fn for_tunnel(extensions: &mut http::Extensions, refusal: Option<TunnelRefusal>) -> Self {
        let native = Native(Arc::new(Offer::tunnel(refusal, ())));
        extensions.insert(TunnelNative(native.clone()));
        Self { native, expects: false, tunnel: true, stopping: false }
    }

    /// Whether a final `2xx` opens this request's tunnel: only one that still carries the
    /// acceptance [`Connect::tunnel`] registered for it (RFC 9110 9.3.6: a `2xx` to `CONNECT` means
    /// the connection now tunnels). An admitted request whose handler never called it opens nothing.
    pub(crate) fn selects_tunnel(&self, commit: Option<&TunnelCommit>) -> bool {
        match *self.native.0.pending.lock().expect("never poisoned") {
            Pending::Work(_) => {
                matches!(commit, Some(TunnelCommit(Registered::Native(request))) if Arc::ptr_eq(&self.native.0, &request.0))
            }
            _ => false,
        }
    }

    #[cold]
    pub(crate) fn from_upgrade(headers: &HeaderMap, extensions: &mut http::Extensions, expects: bool) -> Option<Self> {
        if !connection_upgrades(headers) {
            return None;
        }
        let native = Native(Arc::new(Offer::new(headers)));
        extensions.insert(native.clone());
        Some(Self { native, expects, tunnel: false, stopping: false })
    }

    pub(crate) fn selects(&self, res: &http::Response<crate::watch::Answered>) -> bool {
        res.extensions().get::<Commit>().is_some_and(|Commit(request, selected, subprotocol)| {
            Arc::ptr_eq(&self.native.0, &request.0) && self.native.0.accepts(res, selected, subprotocol)
        })
    }

    #[cold]
    #[inline(never)]
    pub(crate) fn start<I>(self, io: I, prefix: bytes::Bytes, stop: ServerStop)
    where
        I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        if let Pending::Work(start) = self.native.0.close() {
            start(Stream(StreamIo::Native(Box::new(Switched { io, prefix, stop }))));
        }
    }
}

impl Drop for Offered {
    fn drop(&mut self) {
        drop(self.native.0.close());
    }
}

impl<W, H: Default> Offer<W, H> {
    fn tunnel(tunnel_refusal: Option<TunnelRefusal>, handle: H) -> Self {
        Self {
            protocols: Selection::Lines(Vec::new()),
            websocket_key: None,
            tunnel_refusal,
            pending: Mutex::new(Pending::Open(handle)),
        }
    }

    fn new(headers: &HeaderMap) -> Self {
        Self {
            protocols: Selection::from_headers(headers),
            websocket_key: websocket_key(headers, None).ok().map(|key| WebSocketKey {
                key: key.clone(),
                accepted: OnceLock::new(),
                subprotocols: headers.get_all(header::SEC_WEBSOCKET_PROTOCOL).iter().cloned().collect(),
            }),
            tunnel_refusal: None,
            pending: Mutex::new(Pending::Open(H::default())),
        }
    }

    fn register(&self, work: W) -> bool {
        let mut pending = self.pending.lock().expect("never poisoned");
        if matches!(*pending, Pending::Open(_)) {
            *pending = Pending::Work(work);
            true
        } else {
            false
        }
    }

    fn close(&self) -> Pending<W, H> {
        std::mem::replace(&mut *self.pending.lock().expect("never poisoned"), Pending::Closed)
    }

    /// Whether a final 101 switches as the helper selected: `Connection: upgrade` and no `close`
    /// option (RFC 9110 7.8, RFC 9112 9.6), and `Upgrade` naming the selected protocols in their
    /// order, each of them offered; a WebSocket's with the subprotocol the `Switch` carried.
    fn accepts(&self, res: &http::Response<impl Sized>, selected: &Selection, subprotocol: &Subprotocol) -> bool {
        if !matches!(res.version(), Version::HTTP_11 | Version::HTTP_2) {
            return false;
        }
        let headers = res.headers();
        // These are comparisons of the final headers, not a mark that middleware can leave
        // behind. Other spellings and lists still go through the general selection check.
        if matches!((&self.protocols, selected), (Selection::WebSocket, Selection::WebSocket))
            && single_header(headers, header::CONNECTION).is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"upgrade"))
            && single_header(headers, header::UPGRADE).is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"websocket"))
        {
            return self.accepts_websocket(headers, subprotocol);
        }
        if selected.lines().iter().any(|v| v.to_str().is_err())
            || !connection_upgrades(headers)
            || headers.get_all(header::CONNECTION).iter().any(|v| crate::h1::head::has_token(v, "close"))
        {
            return false;
        }
        let mut expected = selected.lines().iter().filter_map(|v| v.to_str().ok()).flat_map(protocols).map(protocol);
        let (mut any, mut websocket) = (false, false);
        for value in headers.get_all(header::UPGRADE) {
            let Ok(value) = value.to_str() else { return false };
            for item in protocols(value) {
                let Some((name, version)) = protocol(item) else { return false };
                let same = |(n, v): (&str, Option<&str>)| name.eq_ignore_ascii_case(n) && version == v;
                if !expected.next().flatten().is_some_and(same)
                    || !self
                        .protocols
                        .lines()
                        .iter()
                        .filter_map(|v| v.to_str().ok())
                        .flat_map(protocols)
                        .filter_map(protocol)
                        .any(same)
                {
                    return false;
                }
                any = true;
                websocket |= name.eq_ignore_ascii_case("websocket");
            }
        }
        // Unlike a generic Upgrade list, a client checks the WebSocket answer against one token.
        any && expected.next().is_none()
            && (!websocket
                || (single_header(headers, header::UPGRADE)
                    .is_some_and(|value| value.as_bytes().trim_ascii().eq_ignore_ascii_case(b"websocket"))
                    && self.accepts_websocket(headers, subprotocol)))
    }

    fn accepts_websocket(&self, headers: &HeaderMap, subprotocol: &Subprotocol) -> bool {
        self.websocket_key.as_ref().is_some_and(|key| {
            single_header(headers, header::SEC_WEBSOCKET_ACCEPT).is_some_and(|value| value == key.accept())
                && key.selects_subprotocol(headers, subprotocol)
        })
    }
}

#[inline]
fn single_header(headers: &HeaderMap, name: HeaderName) -> Option<&HeaderValue> {
    if headers.len() == headers.keys_len() {
        return headers.get(name);
    }
    let mut values = headers.get_all(name).iter();
    let first = values.next()?;
    values.next().is_none().then_some(first)
}

enum BadHandshake {
    Key,
    Version,
}

fn websocket_key<'a>(headers: &'a HeaderMap, validated: Option<&WebSocketKey>) -> Result<&'a HeaderValue, BadHandshake> {
    if single_header(headers, header::SEC_WEBSOCKET_VERSION).is_none_or(|version| version.as_bytes() != b"13") {
        return Err(BadHandshake::Version);
    }
    let key = single_header(headers, header::SEC_WEBSOCKET_KEY).ok_or(BadHandshake::Key)?;
    // Multiplicity and version belong to the current request. Only the base64 alphabet and
    // padding are already known when its key is byte-for-byte the validated wire value.
    if validated.is_some_and(|wire| wire.key == *key) {
        return Ok(key);
    }
    let [first @ .., last, b'=', b'='] = key.as_bytes() else { return Err(BadHandshake::Key) };
    // The final sextet of the base64 of 16 bytes has two data bits and four zero pad bits.
    if first.len() == 21
        && first.iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
        && matches!(last, b'A' | b'Q' | b'g' | b'w')
    {
        Ok(key)
    } else {
        Err(BadHandshake::Key)
    }
}

fn invalid_offer() -> Error {
    Error::corten("Upgrade must offer at least one protocol, each with a valid name and optional version")
        .with_status(StatusCode::BAD_REQUEST)
}

fn protocols(list: &str) -> impl Iterator<Item = &str> {
    list.split(',').map(str::trim).filter(|name| !name.is_empty())
}

/// An HTTP token (RFC 9110 5.6.2).
fn token(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

/// RFC 9110 7.8: a protocol name and optional version, each an HTTP token.
fn protocol(value: &str) -> Option<(&str, Option<&str>)> {
    let (name, version) = value.split_once('/').map_or((value, None), |(name, version)| (name, Some(version)));
    (token(name) && version.is_none_or(token)).then_some((name, version))
}

fn accept_value(key: &HeaderValue) -> HeaderValue {
    accept(key.as_bytes())
}

/// `Sec-WebSocket-Accept` for a key: SHA-1 of the key and the protocol's GUID, base64.
fn accept(key: &[u8]) -> HeaderValue {
    // The validated wire key is the 24 base64 characters, not their 16 decoded bytes.
    let mut text = [0; 60];
    text[..24].copy_from_slice(key);
    text[24..].copy_from_slice(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    let mut encoded = [0; 28];
    for (out, group) in encoded.as_chunks_mut::<4>().0.iter_mut().zip(crate::security::base64_groups(&sha1(&text))) {
        *out = group;
    }
    // The wire offer and the response share these bytes. Owning the array directly avoids
    // promoting a String's allocation to shared storage at its first clone.
    HeaderValue::from_maybe_shared(bytes::Bytes::from_owner(encoded)).expect("base64 is a header value")
}

/// SHA-1 (FIPS 180-4), which the WebSocket handshake names; not used for anything secret.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let (blocks, rest) = data.as_chunks::<64>();
    let mut tail = [0; 128];
    tail[..rest.len()].copy_from_slice(rest);
    tail[rest.len()] = 0x80;
    let len = if rest.len() < 56 { 64 } else { 128 };
    tail[len - 8..len].copy_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in blocks.iter().chain(tail[..len].as_chunks::<64>().0) {
        let mut w = [0u32; 80];
        for (word, bytes) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let groups = w.as_chunks::<20>().0;
        let mut state = h;
        let parity = |b, c, d| b ^ c ^ d;
        rounds(&mut state, &groups[0], 0x5A827999, |b, c, d| (b & c) | (!b & d));
        rounds(&mut state, &groups[1], 0x6ED9EBA1, parity);
        rounds(&mut state, &groups[2], 0x8F1BBCDC, |b, c, d| (b & c) | (b & d) | (c & d));
        rounds(&mut state, &groups[3], 0xCA62C1D6, parity);
        for (state, add) in h.iter_mut().zip(state) {
            *state = state.wrapping_add(add);
        }
    }
    let mut out = [0u8; 20];
    for (bytes, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *bytes = word.to_be_bytes();
    }
    out
}

/// SHA-1 uses one mixing function and constant for each group of twenty rounds.
#[inline]
fn rounds(state: &mut [u32; 5], words: &[u32; 20], k: u32, mix: impl Fn(u32, u32, u32) -> u32) {
    let [mut a, mut b, mut c, mut d, mut e] = *state;
    for w in words {
        let t = a.rotate_left(5).wrapping_add(mix(b, c, d)).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
        (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
    }
    *state = [a, b, c, d, e];
}

/// The answer that hands the connection to work of the app's own: a 101, from
/// [`Upgrade::websocket`] or [`Upgrade::switch`], or a tunnel's 200, from [`Connect::tunnel`],
/// which says when its work starts. A switch's starts only once the request's final
/// response, after middleware, is this 101 and still selects what the helper selected:
/// `websocket` alone for [`Upgrade::websocket`], and for [`Upgrade::switch`] the `Upgrade` the
/// answer has when it is converted to a response (one set with [`Switch::header`] included). A
/// WebSocket's 101 also needs its accept, and the `Sec-WebSocket-Protocol` the answer had when
/// it was converted: none, or the one value, which must be one the client offered. A 101 that
/// selects anything else, or carries another request's
/// `Switch`, is answered with an empty 500 and starts nothing. Dropping the answer, or
/// replacing it with another response, starts nothing either. A rebuilt 101 that keeps every
/// line and the extensions of this one is still this switch.
///
/// The connection starts the work only once the request's end is known and the 101 has been
/// flushed through the transport (`docs/design.md#limit-protocol-switch`).
/// The callback gets its own [`Signal`]. It and its clones observe [`crate::Abort::Shutdown`]
/// at process drain, at the stop of the server that accepted the connection (the `stop` a
/// [`crate::Server`] was given), or when that server's serving
/// future is dropped while the process goes on (a `tokio::select!` or a timeout around
/// [`crate::serve`]), even after the callback returns. Shutdown does not wait for the callback.
///
/// Work meant to go on after its serving future is dropped, until the process is asked to
/// stop, waits on a stop of the app's own instead of this signal. The callback already runs in
/// a task of its own that no server cancels, so it spawns nothing:
///
/// ```
/// use corten::upgrade::{Switch, Upgrade};
/// use tokio::{io::AsyncReadExt, sync::watch};
///
/// /// Made once at startup, before the app serves, so no signal is missed: `true` once the
/// /// process is asked to stop.
/// fn process_stop() -> watch::Receiver<bool> {
///     let (stopped, stop) = watch::channel(false);
///     tokio::spawn(async move {
///         corten::shutdown_signal().await;
///         stopped.send_replace(true);
///     });
///     stop
/// }
///
/// /// What a handler that holds a clone of that receiver returns.
/// fn outlives_its_server(upgrade: Upgrade, mut stop: watch::Receiver<bool>) -> corten::Result<Switch> {
///     upgrade.websocket(move |mut stream, _signal| async move {
///         let mut buf = [0u8; 1024];
///         let mut stopped = std::pin::pin!(stop.wait_for(|stopped| *stopped));
///         loop {
///             tokio::select! {
///                 read = stream.read(&mut buf) => match read {
///                     Ok(0) | Err(_) => break,
///                     Ok(_) => {}
///                 },
///                 _ = &mut stopped => break,
///             }
///         }
///     })
/// }
/// # let _ = (process_stop, outlives_its_server);
/// ```
pub struct Switch {
    res: Response,
    registered: Option<Registered>,
    websocket: bool,
}

impl Switch {
    /// The answer with one more header, such as the `Sec-WebSocket-Protocol` the route chose.
    pub fn header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        self.res.headers_mut().insert(name, value);
        self
    }
}

impl IntoResponse for Switch {
    #[inline]
    fn may_share() -> crate::answer::sealed::MayShare {
        crate::answer::sealed::MayShare::NO
    }

    /// Marks the response with the selection, which needs no runtime: a conversion on a thread
    /// of its own starts nothing. The selection is the `Upgrade` and the `Sec-WebSocket-Protocol`
    /// the answer has now, after the route's [`Switch::header`] and before any layer.
    fn into_response(self) -> Response {
        let Switch { mut res, registered, websocket } = self;
        if let Some(registered) = registered {
            let selected = if websocket { Selection::WebSocket } else { Selection::from_headers(res.headers()) };
            let subprotocol = Subprotocol::from_headers(res.headers());
            match registered {
                Registered::Native(native) => {
                    res.extensions_mut().insert(Commit(native, selected, subprotocol));
                }
                #[cfg(test)]
                Registered::Hyper(request) => {
                    res.extensions_mut().insert(HyperCommit(request, selected, subprotocol));
                }
            }
        }
        res
    }
}

impl crate::Answer for Switch {
    const FORMAT: crate::answer::Format = crate::answer::Format::Html;
    // Only a route that took Upgrade can answer one, and the stages hold its check.
    const KEEPS_STAGES: bool = true;
    // A router with no App has those stages, and its connection makes the offer.
    const STANDALONE: crate::answer::sealed::Standalone = crate::answer::sealed::Standalone(true);
    type Inputs = crate::answer::AnyInputs;
    type Rows = crate::answer::NotAFeed;
    type Kind = crate::AnyAnswer;
}

/// What a route that takes `Option<Upgrade>` answers: the [`Switch`] a request asked for, or the
/// route's answer `A` to one that did not. The route's failures are answered as `A`'s are. A
/// tunnel's handler ([`ConnectFn`]) can answer one too: the tunnel, or its refusal `A`, such as a
/// `407` with its challenge.
///
/// ```
/// use corten::{prelude::*, upgrade::{SwitchOr, Upgrade}, HtmlResponse};
///
/// async fn chat(req: Req, upgrade: Option<Upgrade>) -> corten::Result<SwitchOr<HtmlResponse>> {
///     let Some(upgrade) = upgrade else {
///         // A plain GET: the page, whose script opens the socket at the same URL.
///         return Ok(SwitchOr::Answer(req.page(html! {
///             <!DOCTYPE html>
///             <html><head><title>"Chat"</title><Corten /></head><body><main></main></body></html>
///         })?));
///     };
///     Ok(upgrade.websocket(|_stream, _signal| async {})?.into())
/// }
/// # let _: Methods = get(chat);
/// ```
pub enum SwitchOr<A> {
    /// The connection switches.
    Switch(Switch),
    /// The request did not ask to switch, or its tunnel is refused.
    Answer(A),
}

impl<A> From<Switch> for SwitchOr<A> {
    fn from(switch: Switch) -> Self {
        SwitchOr::Switch(switch)
    }
}

impl<A: IntoResponse> IntoResponse for SwitchOr<A> {
    #[inline]
    fn may_share() -> crate::answer::sealed::MayShare {
        A::may_share()
    }

    fn into_response(self) -> Response {
        match self {
            SwitchOr::Switch(switch) => switch.into_response(),
            SwitchOr::Answer(answer) => answer.into_response(),
        }
    }
}

impl<A: crate::Answer> crate::Answer for SwitchOr<A> {
    const FORMAT: crate::answer::Format = A::FORMAT;
    const PAGE: bool = A::PAGE;
    // It may answer the switch, whatever A keeps.
    const KEEPS_STAGES: bool = true;
    const STANDALONE: crate::answer::sealed::Standalone = A::STANDALONE;
    type Inputs = A::Inputs;
    type Rows = A::Rows;
    // It may answer the switch instead.
    type Kind = crate::AnyAnswer;
}

/// The connection after a protocol switch or a successful CONNECT: bytes both ways
/// (`tokio::io::AsyncRead` and `AsyncWrite`). An EOF is a read of zero bytes. The socket's
/// connection permit is held until it is dropped. Both [`Switch`] and [`Connect::tunnel`] callbacks
/// receive a [`Signal`] that aborts at process drain, at the stop of the server that accepted
/// the connection, or when that server's serving future is dropped, even if only a retained
/// clone remains. Shutdown waits for neither
/// callback: the socket closes, and gives back its place under
/// [`crate::App::max_connections`], when the callback drops this stream.
pub struct Stream(StreamIo);

enum StreamIo {
    #[cfg(test)]
    Hyper(TokioIo<Upgraded>),
    Native(Box<dyn Transport>),
}

trait Transport: AsyncRead + AsyncWrite + Unpin + Send {
    /// The stop of the server that handed the socket off, taken once, for its work's signal.
    /// Required, with no default: a transport that left it out would hand its work a signal
    /// that says nothing of why.
    fn stop(&mut self) -> ServerStop;
}

/// The reference connection gives its work the stop itself (`oracle::StartHyper`), so its
/// stream is never asked for one.
#[cfg(test)]
impl Transport for TokioIo<Upgraded> {
    fn stop(&mut self) -> ServerStop {
        unreachable!("the reference connection's work is given its server's stop as it starts")
    }
}

impl<I: AsyncRead + AsyncWrite + Unpin + Send> Transport for Switched<I> {
    fn stop(&mut self) -> ServerStop {
        std::mem::replace(&mut self.stop, ServerStop::Begun)
    }
}

impl Stream {
    fn io(&mut self) -> Pin<&mut dyn Transport> {
        Pin::new(match &mut self.0 {
            #[cfg(test)]
            StreamIo::Hyper(io) => io,
            StreamIo::Native(io) => io.as_mut(),
        })
    }

    /// The signal of the work this stream is handed to, made once, as the work starts: it hears
    /// the stop of the server that accepted the connection ([`Signal::handoff`]).
    fn signal(&mut self) -> Signal {
        Signal::handoff(self.io().get_mut().stop())
    }

    /// Whether Corten's own HTTP/1.1 connection handed this stream off, not hyper's.
    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn is_own(&self) -> bool {
        matches!(self.0, StreamIo::Native(_))
    }
}

impl AsyncRead for Stream {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        self.io().poll_read(cx, buf)
    }
}

impl AsyncWrite for Stream {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        self.io().poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.io().poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.io().poll_shutdown(cx)
    }

    fn poll_write_vectored(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        self.io().poll_write_vectored(cx, bufs)
    }

    fn is_write_vectored(&self) -> bool {
        match &self.0 {
            #[cfg(test)]
            StreamIo::Hyper(io) => io.is_write_vectored(),
            StreamIo::Native(io) => io.is_write_vectored(),
        }
    }
}

/// The watched socket and only the bytes *after* the final HTTP request's frame.
struct Switched<I> {
    io: I,
    prefix: bytes::Bytes,
    /// The stop of the server that accepted the connection, until the work's signal takes it.
    stop: ServerStop,
}

impl<I: AsyncRead + Unpin> AsyncRead for Switched<I> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        use bytes::Buf as _;
        let this = self.get_mut();
        if buf.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        if !this.prefix.is_empty() {
            let count = this.prefix.len().min(buf.remaining());
            buf.put_slice(&this.prefix[..count]);
            this.prefix.advance(count);
            if this.prefix.is_empty() {
                this.prefix = bytes::Bytes::new();
            }
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut this.io).poll_read(cx, buf)
    }
}

impl<I: AsyncWrite + Unpin> AsyncWrite for Switched<I> {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().io).poll_write(cx, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().io).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().io).poll_shutdown(cx)
    }

    fn poll_write_vectored(self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().io).poll_write_vectored(cx, bufs)
    }

    fn is_write_vectored(&self) -> bool {
        self.io.is_write_vectored()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_switch_field_can_have_repeated_neighbors_but_not_another_line() {
        let mut headers = HeaderMap::new();
        let version = HeaderValue::from_static("13");
        headers.insert(header::SEC_WEBSOCKET_VERSION, version.clone());
        assert_eq!(single_header(&headers, header::SEC_WEBSOCKET_VERSION), Some(&version));
        headers.append(header::CONNECTION, HeaderValue::from_static("keep-alive"));
        headers.append(header::CONNECTION, HeaderValue::from_static("Upgrade"));
        assert!(connection_upgrades(&headers));
        assert_eq!(single_header(&headers, header::SEC_WEBSOCKET_VERSION), Some(&version));
        headers.append(header::SEC_WEBSOCKET_VERSION, version);
        assert_eq!(single_header(&headers, header::SEC_WEBSOCKET_VERSION), None);
    }

    #[test]
    fn refuse_switch_replaces_the_entire_response_head() {
        let mut res = http::Response::builder()
            .status(StatusCode::SWITCHING_PROTOCOLS)
            .version(Version::HTTP_10)
            .header(header::SET_COOKIE, "a=1")
            .header(header::SET_COOKIE, "b=2")
            .header(header::CONTENT_TYPE, "text/plain")
            .header(header::CONTENT_LENGTH, "7")
            .header(header::TRANSFER_ENCODING, "chunked")
            .header(header::CONNECTION, "upgrade")
            .header(header::UPGRADE, "websocket")
            .header(header::CACHE_CONTROL, "public")
            .body(())
            .unwrap();
        let native = Native(Arc::new(Offer::new(res.headers())));
        res.extensions_mut().insert(Commit(native, Selection::WebSocket, Subprotocol::None));
        res.extensions_mut().insert(crate::cache::Typed::for_test());

        refuse_switch(&mut res, StatusCode::NOT_IMPLEMENTED);

        assert_eq!(res.status(), StatusCode::NOT_IMPLEMENTED);
        assert_eq!(res.version(), Version::HTTP_11);
        assert_eq!(res.headers().len(), 1);
        assert_eq!(res.headers()[header::CACHE_CONTROL], "private, no-store");
        assert!(res.extensions().get::<crate::cache::Unshared>().is_some());
        assert!(res.extensions().get::<Commit>().is_none());
        assert!(res.extensions().get::<crate::cache::Typed>().is_none());
        assert_eq!(res.extensions().len(), 1);
    }

    #[test]
    fn the_accept_key_is_the_rfcs() {
        // RFC 6455, section 1.3.
        assert_eq!(accept(b"dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        assert_eq!(
            crate::security::base64(&sha1(b"abc")),
            crate::security::base64(&[
                0xa9, 0x99, 0x3e, 0x36, 0x47, 0x06, 0x81, 0x6a, 0xba, 0x3e, 0x25, 0x71, 0x78, 0x50, 0xc2, 0x6c, 0x9c, 0xd0, 0xd8,
                0x9d
            ])
        );
        // FIPS 180 examples: empty, and two blocks.
        let hex = |bytes: [u8; 20]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(
            hex(sha1(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
    }
}
