//! A route that switches its connection to another protocol: a WebSocket, or a tunnel that relays
//! an upstream's switch. See [`Upgrade`].

use std::{
    future::Future,
    io,
    pin::{pin, Pin},
    sync::{Arc, Mutex},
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
use hyper::upgrade::{OnUpgrade, Upgraded};
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use crate::{Abort, Error, Signal};

/// A request that asks to switch protocols (`Connection: upgrade`, `Upgrade: websocket`): the
/// handler answers it with a [`Switch`], and its work then runs on the connection's [`Stream`].
/// It is a route like any other, so it takes `Caller<T>` and is in a routes module, an area or an
/// API, and a browser's switch from another site is refused (403) as a cross-site write is. A
/// request that does not ask to switch is answered 400, and a route that does not take
/// `Upgrade` never switches. An offer with no protocol or an invalid protocol name or version
/// also gets a 400. A URL that is both a page (or a relayed answer) and a socket takes
/// `Option<Upgrade>`, which is `None` for a request that does not ask, and answers
/// [`SwitchOr`].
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
///         // Raw bytes here; a WebSocket library reads them as frames.
///         loop {
///             let read = tokio::select! {
///                 read = stream.read(&mut buf) => read,
///                 // The app is shutting down: a WebSocket would send its close frame here.
///                 _ = signal.aborted() => break,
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
    headers.get_all(header::CONNECTION).iter().any(|value| crate::h1::head::has_token(value, "upgrade"))
}

impl<S: Send + Sync> FromRequestParts<S> for Upgrade {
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
        let shared = parts.extensions.get::<Signal>().and_then(Signal::shared);
        let allowed = shared.map_or(&[][..], |s| &s.allowed_origins[..]);
        let https_only = shared.is_some_and(|s| s.https_only);
        // Under an API, the sites its `allow_origin` names too, as for its writes.
        let api = shared.and_then(|s| s.scopes.as_ref()?.mount(parts.uri.path()));
        if !crate::security::write_allowed(allowed, https_only, &parts.uri, &parts.headers)
            && !api.is_some_and(|mount| crate::security::allowed(&parts.headers, mount.origins()))
        {
            return Err(Error::corten("a switch from another site's page is refused, as a cross-site write is")
                .with_status(StatusCode::FORBIDDEN));
        }
        let on =
            parts.extensions.remove::<Native>().map(On::Native).or_else(|| parts.extensions.remove::<OnUpgrade>().map(On::Hyper));
        let Some(on) = on else {
            return Err(Error::corten(
                "this connection cannot switch protocols: an HTTP/1.1 connection served by corten::serve can (not HTTP/2, not a test's app.test())",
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
        let websocket_key = websocket_key(&parts.headers).cloned();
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
            Ok(key) => key.as_bytes(),
            Err(BadHandshake::Version) => return Err(Error::corten(WrongVersion).with_status(StatusCode::UPGRADE_REQUIRED)),
            Err(BadHandshake::Key) => {
                return Err(Error::corten("a WebSocket handshake needs one Sec-WebSocket-Key, the base64 of 16 bytes")
                    .with_status(StatusCode::BAD_REQUEST))
            }
        };
        let mut headers = HeaderMap::with_capacity(3);
        headers.insert(header::SEC_WEBSOCKET_ACCEPT, HeaderValue::try_from(accept(key)).expect("base64 is a header value"));
        headers.insert(header::UPGRADE, HeaderValue::from_static("websocket"));
        Ok(self.switch(headers, run))
    }

    /// Switches with `headers` (an upstream's 101, relayed) and runs `run` on the connection
    /// once it has: for a tunnel that passes bytes both ways, or a protocol of the app's own.
    /// If omitted from `headers`, `Connection` defaults to `upgrade` and `Upgrade` to the first
    /// offered protocol (see [`Self::protocol`]). Supply `Upgrade` to select a different offer
    /// or list the protocol layers the upstream actually switched to.
    pub fn switch<F, Fut>(self, mut headers: HeaderMap, run: F) -> Switch
    where
        F: FnOnce(Stream, Signal) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        headers.entry(header::CONNECTION).or_insert(HeaderValue::from_static("upgrade"));
        headers.entry(header::UPGRADE).or_insert(self.protocol);
        let mut res = StatusCode::SWITCHING_PROTOCOLS.into_response();
        *res.headers_mut() = headers;
        let start_hyper: Option<Box<dyn FnOnce() + Send>> = match self.on {
            On::Hyper(on) => Some(Box::new(|| {
                tokio::spawn(async move {
                    let Ok(upgraded) = on.await else { return };
                    work(Stream(StreamIo::Hyper(TokioIo::new(upgraded))), run).await;
                });
            })),
            On::Native(native) => {
                let mut pending = native.0.pending.lock().expect("never poisoned");
                if matches!(*pending, Pending::Open) {
                    *pending = Pending::Work(Box::new(|stream| {
                        tokio::spawn(work(stream, run));
                    }));
                    res.extensions_mut().insert(Commit(native.clone()));
                }
                None
            }
        };
        Switch { res, start_hyper }
    }
}

async fn work<F, Fut>(stream: Stream, run: F)
where
    F: FnOnce(Stream, Signal) -> Fut,
    Fut: Future<Output = ()>,
{
    let signal = Signal::default();
    let mut work = pin!(run(stream, signal.clone()));
    let draining = pin!(crate::draining());
    if let futures_util::future::Either::Right(((), work)) = futures_util::future::select(work.as_mut(), draining).await {
        signal.abort(Abort::Shutdown);
        work.await;
    }
}

enum On {
    Hyper(OnUpgrade),
    Native(Native),
}

#[derive(Clone)]
pub(crate) struct Native(Arc<Offer>);

/// Present only on the response that registered the work, not on any other 101.
#[derive(Clone)]
struct Commit(Native);

struct Offer {
    expects: bool,
    protocols: Vec<HeaderValue>,
    websocket_key: Option<HeaderValue>,
    pending: Mutex<Pending>,
}

type Start = Box<dyn FnOnce(Stream) + Send>;

enum Pending {
    Open,
    Work(Start),
    Closed,
}

/// The connection's end of an offer, tied to the request even if middleware retains extensions.
/// Drop cancels it, so a stale upgrade cannot register or start work later.
pub(crate) struct Offered {
    native: Native,
}

impl Offered {
    #[cold]
    pub(crate) fn from_upgrade(headers: &HeaderMap, extensions: &mut http::Extensions, expects: bool) -> Option<Self> {
        if !connection_upgrades(headers) {
            return None;
        }
        let native = Native(Arc::new(Offer {
            expects,
            protocols: headers.get_all(header::UPGRADE).iter().cloned().collect(),
            websocket_key: websocket_key(headers).ok().cloned(),
            pending: Mutex::new(Pending::Open),
        }));
        extensions.insert(native.clone());
        Some(Self { native })
    }

    pub(crate) fn expects(&self) -> bool {
        self.native.0.expects
    }

    pub(crate) fn selects(&self, res: &http::Response<crate::watch::Answered>) -> bool {
        if !res.extensions().get::<Commit>().is_some_and(|commit| Arc::ptr_eq(&self.native.0, &commit.0 .0))
            || !matches!(res.version(), Version::HTTP_11 | Version::HTTP_2)
        {
            return false;
        }
        let headers = res.headers();
        let connection = headers.get_all(header::CONNECTION);
        if !connection.iter().any(|v| crate::h1::head::has_token(v, "upgrade"))
            || connection.iter().any(|v| crate::h1::head::has_token(v, "close"))
        {
            return false;
        }
        let offer = &self.native.0;
        let (mut selected, mut websocket) = (false, false);
        for value in headers.get_all(header::UPGRADE) {
            let Ok(value) = value.to_str() else { return false };
            for name in protocols(value) {
                let Some((name, version)) = protocol(name) else { return false };
                if !offer
                    .protocols
                    .iter()
                    .filter_map(|v| v.to_str().ok())
                    .flat_map(protocols)
                    .any(|offered| protocol(offered).is_some_and(|(n, v)| n.eq_ignore_ascii_case(name) && v == version))
                {
                    return false;
                }
                selected = true;
                websocket |= name.eq_ignore_ascii_case("websocket");
            }
        }
        // Unlike a generic Upgrade list, a client checks the WebSocket answer against one token.
        selected
            && (!websocket
                || (single_header(headers, header::UPGRADE)
                    .is_some_and(|value| value.as_bytes().trim_ascii().eq_ignore_ascii_case(b"websocket"))
                    && offer.accepts_websocket(headers)))
    }

    fn close(&self) -> Pending {
        std::mem::replace(&mut *self.native.0.pending.lock().expect("never poisoned"), Pending::Closed)
    }

    pub(crate) fn start<I>(self, io: I, prefix: bytes::Bytes)
    where
        I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        if let Pending::Work(start) = self.close() {
            start(Stream(StreamIo::Native(Box::new(Switched { io, prefix }))));
        }
    }
}

impl Drop for Offered {
    fn drop(&mut self) {
        drop(self.close());
    }
}

impl Offer {
    fn accepts_websocket(&self, headers: &HeaderMap) -> bool {
        self.websocket_key.as_ref().is_some_and(|key| {
            single_header(headers, header::SEC_WEBSOCKET_ACCEPT)
                .is_some_and(|value| value.as_bytes() == accept(key.as_bytes()).as_bytes())
        })
    }
}

fn single_header(headers: &HeaderMap, name: HeaderName) -> Option<&HeaderValue> {
    let mut values = headers.get_all(name).iter();
    let first = values.next()?;
    values.next().is_none().then_some(first)
}

enum BadHandshake {
    Key,
    Version,
}

fn websocket_key(headers: &HeaderMap) -> Result<&HeaderValue, BadHandshake> {
    if single_header(headers, header::SEC_WEBSOCKET_VERSION).is_none_or(|version| version.as_bytes() != b"13") {
        return Err(BadHandshake::Version);
    }
    let key = single_header(headers, header::SEC_WEBSOCKET_KEY).ok_or(BadHandshake::Key)?;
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

/// RFC 9110 7.8: a protocol name and optional version, each an HTTP token.
fn protocol(value: &str) -> Option<(&str, Option<&str>)> {
    fn token(value: &str) -> bool {
        !value.is_empty() && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
    }
    let (name, version) = value.split_once('/').map_or((value, None), |(name, version)| (name, Some(version)));
    (token(name) && version.is_none_or(token)).then_some((name, version))
}

/// `Sec-WebSocket-Accept` for a key: SHA-1 of the key and the protocol's GUID, base64.
fn accept(key: &[u8]) -> String {
    let mut text = key.to_vec();
    text.extend_from_slice(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    crate::security::base64(&sha1(&text))
}

/// SHA-1 (FIPS 180-4), which the WebSocket handshake names; not used for anything secret.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in message.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (word, bytes) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i {
                0..20 => ((b & c) | (!b & d), 0x5A827999),
                20..40 => (b ^ c ^ d, 0x6ED9EBA1),
                40..60 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (state, add) in h.iter_mut().zip([a, b, c, d, e]) {
            *state = state.wrapping_add(add);
        }
    }
    let mut out = [0u8; 20];
    for (bytes, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *bytes = word.to_be_bytes();
    }
    out
}

/// The answer that switches the connection: a 101, from [`Upgrade::websocket`] or
/// [`Upgrade::switch`]. Its work starts once the 101 is sent.
pub struct Switch {
    res: Response,
    // Hyper can fulfill an unused OnUpgrade on a later ordinary close. Do not wait on it if
    // the handler dropped this Switch, returned an error, or panicked instead of answering it.
    start_hyper: Option<Box<dyn FnOnce() + Send>>,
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

    fn into_response(self) -> Response {
        if let Some(start) = self.start_hyper {
            start();
        }
        self.res
    }
}

impl crate::Answer for Switch {
    const FORMAT: crate::answer::Format = crate::answer::Format::Html;
    type Inputs = crate::answer::AnyInputs;
    type Rows = crate::answer::NotAFeed;
    type Kind = crate::AnyAnswer;
}

/// What a route that takes `Option<Upgrade>` answers: the [`Switch`] a request asked for, or the
/// route's answer `A` to one that did not. The route's failures are answered as `A`'s are.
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
    /// The request did not ask to switch.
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
    type Inputs = A::Inputs;
    type Rows = A::Rows;
    // It may answer the switch instead.
    type Kind = crate::AnyAnswer;
}

/// The connection once switched: bytes both ways (`tokio::io::AsyncRead` and `AsyncWrite`).
/// The work on it ends when the client closes it (a read gives 0) or the work returns, and its
/// [`Signal`] aborts with [`Abort::Shutdown`] when the app begins to shut down; the work is
/// not waited for then.
pub struct Stream(StreamIo);

enum StreamIo {
    Hyper(TokioIo<Upgraded>),
    Native(Box<dyn Transport>),
}

trait Transport: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Transport for T {}

impl Stream {
    fn io(&mut self) -> Pin<&mut dyn Transport> {
        Pin::new(match &mut self.0 {
            StreamIo::Hyper(io) => io,
            StreamIo::Native(io) => io.as_mut(),
        })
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
            StreamIo::Hyper(io) => io.is_write_vectored(),
            StreamIo::Native(io) => io.is_write_vectored(),
        }
    }
}

/// The watched socket and only the bytes *after* the final HTTP request's frame.
struct Switched<I> {
    io: I,
    prefix: bytes::Bytes,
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
