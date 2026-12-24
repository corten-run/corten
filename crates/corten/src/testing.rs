//! Requests to an app in its tests, without a socket: `app.test()` gives a [`Client`], which
//! sends a request through the finished app (its layers, middleware and error page included) and
//! gives back the whole [`Answer`], or reads a live stream an event at a time ([`Call::stream`]).
//!
//! ```
//! # tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
//! use corten::{http::StatusCode, prelude::*, testing::Client};
//!
//! #[corten::routes]
//! mod url {
//!     #[route("/", get = home, post = greet)]
//!     pub struct Home;
//! }
//!
//! #[derive(Fields)]
//! struct GreetForm {
//!     name: String,
//! }
//!
//! async fn home() -> &'static str {
//!     "Hello"
//! }
//!
//! async fn greet(Form(form): Form<GreetForm>) -> String {
//!     format!("Hello, {}!", form.name)
//! }
//!
//! let app: Client = App::new(url::router()).test();
//! let home = app.get(&url::Home).await;
//! assert_eq!((home.status(), home.text()), (StatusCode::OK, "Hello"));
//! let greeting = app.post(&url::Home).field(GreetForm::FIELDS.name, "Ada").await;
//! assert_eq!(greeting.text(), "Hello, Ada!");
//! # });
//! ```
//!
//! What it sends is what a browser would:
//!
//! 1. The address is a route, as in a view, or a [`Local`] path the test read from an answer
//!    ([`Answer::location`], an asset's URL in a page) or names on purpose (an unknown one, for
//!    the error page). Text is not an address.
//! 2. A form's fields are named by their `FieldName`s and take values of their types; a value the
//!    type cannot hold (a word the form refuses, a blank number input) is sent through the name
//!    made [untyped](crate::FieldName::untyped).
//! 3. A request asks for HTML as a browser's does, unless [`Call::mode`] makes it the runtime's
//!    or a data client's. Every header it sends is one a test chose, or that: a browser's fetch
//!    metadata (`Sec-Fetch-Site`, `Origin`) is the test's to set where the app reads it.
//!
//! ```compile_fail,E0277
//! # async fn f(app: corten::testing::Client) {
//! app.get(&"/").await;
//! # }
//! ```
//!
//! ```compile_fail,E0277
//! # use corten::prelude::*;
//! #[derive(Fields)]
//! struct Order {
//!     quantity: u32,
//! }
//!
//! # #[derive(Route)]
//! # #[route("/order")]
//! # struct Orders;
//! # async fn f(app: corten::testing::Client) {
//! app.post(&Orders).field(Order::FIELDS.quantity, "two").await;
//! # }
//! ```
//!
//! A `GET` has no fields: its query is the route's, and what a browser writes that a link does
//! not (a checkbox's `on`) is a [`Local`].
//!
//! ```compile_fail,E0599
//! # use corten::prelude::*;
//! # #[derive(Fields)]
//! # struct Search { q: String }
//! # #[derive(Route)]
//! # #[route("/search")]
//! # struct Find;
//! # async fn f(app: corten::testing::Client) {
//! app.get(&Find).field(Search::FIELDS.q, "pika").await;
//! # }
//! ```
//!
//! A form's body is its fields, not text:
//!
//! ```compile_fail,E0599
//! # use corten::prelude::*;
//! # #[derive(Route)]
//! # #[route("/order")]
//! # struct Orders;
//! # async fn f(app: corten::testing::Client) {
//! app.post(&Orders).body("application/x-www-form-urlencoded", "quantity=2").await;
//! # }
//! ```

use std::{
    collections::VecDeque,
    fmt::{self, Display},
    future::{Future, IntoFuture},
    marker::PhantomData,
    net::{IpAddr, SocketAddr},
    pin::Pin,
    time::Duration,
};

use crate::{body::BodyDataStream, http::Body};

use crate::Router;
use bytes::Bytes;
use futures_util::StreamExt;
use http::{header, HeaderMap, HeaderName, HeaderValue, Method, Request, Response, StatusCode};
use tower_service::Service;

use crate::{
    form::{DrawZone, Entry, EntryValue, FieldName, FormZone, Place, SubmitKey, Untyped},
    page::{Mode, MODE_HEADER},
    route::{Href, Local, Route},
};

/// What a browser's `Accept` asks for on a page load.
const BROWSER_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";

/// The HTML standard's parser of an event stream, for [`LiveStream`].
#[derive(Default)]
struct Parser {
    bytes: Vec<u8>,
    events: VecDeque<LiveEvent>,
    id: Option<String>,
    name: String,
    data: String,
    has_data: bool,
    started: bool,
}

impl Parser {
    /// Reads the lines `bytes` ends. At the stream's `end` a last `\r` ends one too, and what is
    /// left of an event with no empty line after it is no event.
    fn read(&mut self, bytes: &[u8], end: bool) {
        self.bytes.extend_from_slice(bytes);
        while let Some((line, consumed)) = self.next_line(end) {
            self.bytes.drain(..consumed);
            self.line(&line);
        }
    }

    fn next_line(&self, end: bool) -> Option<(Vec<u8>, usize)> {
        for (at, byte) in self.bytes.iter().copied().enumerate() {
            let width = match byte {
                b'\n' => 1,
                b'\r' if at + 1 < self.bytes.len() => 1 + usize::from(self.bytes[at + 1] == b'\n'),
                b'\r' if end => 1,
                _ => continue,
            };
            return Some((self.bytes[..at].to_vec(), at + width));
        }
        None
    }

    fn line(&mut self, bytes: &[u8]) {
        let line = std::str::from_utf8(bytes).expect("a test's live stream is not valid UTF-8");
        let line = if std::mem::replace(&mut self.started, true) { line } else { line.strip_prefix('\u{feff}').unwrap_or(line) };
        if line.is_empty() {
            return self.dispatch();
        }
        if line.starts_with(':') {
            return;
        }
        let (field, value) =
            line.split_once(':').map_or((line, ""), |(field, value)| (field, value.strip_prefix(' ').unwrap_or(value)));
        match field {
            "event" => self.name = value.to_owned(),
            "data" => {
                self.data.push_str(value);
                self.data.push('\n');
                self.has_data = true;
            }
            "id" if !value.contains('\0') => self.id = Some(value.to_owned()),
            // `retry` tells a browser when to reconnect, and an unknown field says nothing.
            _ => {}
        }
    }

    fn dispatch(&mut self) {
        if !self.has_data {
            self.name.clear();
            return;
        }
        self.data.pop();
        self.events.push_back(LiveEvent {
            id: self.id.clone(),
            name: if self.name.is_empty() { "message".to_string() } else { std::mem::take(&mut self.name) },
            text: std::mem::take(&mut self.data),
        });
        self.has_data = false;
    }
}

/// Sends requests to an app in its tests: [`crate::App::test`]. Clones send to the same app, so
/// its state, sessions and stores are shared, as a server's requests share them.
#[derive(Clone)]
pub struct Client {
    router: Router,
}

impl Client {
    pub(crate) fn new(router: Router) -> Self {
        Client { router }
    }

    /// A `GET` of `to`.
    pub fn get(&self, to: &impl Address) -> Call<'_, NoForm> {
        self.start(Method::GET, to, Sent::Nothing)
    }

    /// A `POST` of a form to `to`: its fields are the body, as a browser posts them (a form with
    /// none checked or filled posts an empty body of the form's type).
    pub fn post(&self, to: &impl Address) -> Call<'_, FormBody> {
        self.start(Method::POST, to, Sent::Form(String::new()))
    }

    /// A request of any method to `to` that is not a form: `HEAD`, `OPTIONS`, `DELETE`, or a
    /// `POST` of JSON or of a multipart upload ([`Call::body`]).
    pub fn call(&self, method: Method, to: &impl Address) -> Call<'_, NoForm> {
        self.start(method, to, Sent::Nothing)
    }

    fn start<K>(&self, method: Method, to: &impl Address, body: Sent) -> Call<'_, K> {
        let mut uri = String::new();
        to.write_address(&mut uri);
        Call {
            client: self,
            method,
            uri,
            mode: Mode::Document,
            headers: HeaderMap::new(),
            cookies: String::new(),
            body,
            peer: None,
            kind: PhantomData,
        }
    }
}

mod sealed {
    pub trait Sealed {}

    /// What [`super::FieldValue`] is implemented for, and nothing else.
    pub trait Value<T> {}
}

/// Where a test can send a request: a route, one of a page's posts ([`crate::route::Action`]), or a
/// [`Local`] path.
pub trait Address: sealed::Sealed {
    #[doc(hidden)]
    fn write_address(&self, out: &mut String);
}

impl<R: Route> sealed::Sealed for R {}
impl<R: Route> Address for R {
    fn write_address(&self, out: &mut String) {
        self.write_link(out, false);
    }
}

/// One of a page's posts ([`crate::route::Action`]): `app.post(&page.hold())`, urlencoded, or
/// `app.call(Method::POST, &page.hold()).body(..)` for a multipart upload.
impl<R: Route + ?Sized> sealed::Sealed for crate::route::Action<'_, R> {}
impl<R: Route + ?Sized> Address for crate::route::Action<'_, R> {
    fn write_address(&self, out: &mut String) {
        use std::fmt::Write as _;
        let _ = write!(out, "{self}");
    }
}

impl sealed::Sealed for Local {}
impl Address for Local {
    fn write_address(&self, out: &mut String) {
        out.push_str(self.as_str());
    }
}

/// A [`Call`] that posts a form: it takes [fields](Call::field).
pub enum FormBody {}

/// A [`Call`] that is not a form: it takes a [body](Call::body), or none.
pub enum NoForm {}

enum Sent {
    Nothing,
    Form(String),
    Body(HeaderValue, Bytes),
}

/// One request a [`Client`] is building; `.await` sends it and gives the [`Answer`].
#[must_use = "a call is sent when it is awaited"]
pub struct Call<'c, K> {
    client: &'c Client,
    method: Method,
    uri: String,
    mode: Mode,
    headers: HeaderMap,
    cookies: String,
    body: Sent,
    peer: Option<IpAddr>,
    kind: PhantomData<fn() -> K>,
}

/// A new submit key, as [`SubmitKey::field`] draws into a form: what a test posts in a
/// `SubmitKey` field, and posts again to send the same submission twice (a double click, a retry).
pub fn submit_key() -> SubmitKey {
    SubmitKey::new()
}

/// A value a field of type `T` takes, as its control would send it: the type's own (`5` for a
/// `FieldName<u32>`, `Condition::Mint` for a `FieldName<Condition>`, a [`submit_key`], `true` for a
/// checked checkbox, which the form reads as a browser's `on`: an unchecked one is a field left
/// out), text for
/// a `String` field, its value or any text for an [`Entry`] (which reads whatever was typed), the
/// [`DrawZone`] the page drew or any text for a [`FormZone`], and
/// any text for an [untyped](crate::FieldName::untyped) name (a word the form refuses, the blank
/// an empty number input sends).
pub trait FieldValue<T>: sealed::Value<T> {
    /// The text the field posts.
    fn write_value(&self, out: &mut String);
}

impl<T: Display> sealed::Value<T> for T {}
impl<T: Display> FieldValue<T> for T {
    fn write_value(&self, out: &mut String) {
        use fmt::Write;
        let _ = write!(out, "{self}");
    }
}

impl<T: Display> sealed::Value<T> for &T {}
impl<T: Display> FieldValue<T> for &T {
    fn write_value(&self, out: &mut String) {
        (**self).write_value(out);
    }
}

impl sealed::Value<String> for &str {}
impl FieldValue<String> for &str {
    fn write_value(&self, out: &mut String) {
        out.push_str(self);
    }
}

impl<T: EntryValue + Display> sealed::Value<Entry<T>> for T {}
impl<T: EntryValue + Display> FieldValue<Entry<T>> for T {
    fn write_value(&self, out: &mut String) {
        FieldValue::<T>::write_value(self, out);
    }
}

impl<T: EntryValue> sealed::Value<Entry<T>> for &str {}
impl<T: EntryValue> FieldValue<Entry<T>> for &str {
    fn write_value(&self, out: &mut String) {
        out.push_str(self);
    }
}

/// The zone the page drew its form in, as its hidden input sends it.
impl sealed::Value<FormZone> for &DrawZone {}
impl FieldValue<FormZone> for &DrawZone {
    fn write_value(&self, out: &mut String) {
        out.push_str(self.name());
    }
}

/// Any text, as another client could send it (a zone no page of the app's draws is a 422).
impl sealed::Value<FormZone> for &str {}
impl FieldValue<FormZone> for &str {
    fn write_value(&self, out: &mut String) {
        out.push_str(self);
    }
}

impl sealed::Value<Untyped> for &str {}
impl FieldValue<Untyped> for &str {
    fn write_value(&self, out: &mut String) {
        out.push_str(self);
    }
}

impl<'c, K> Call<'c, K> {
    /// Asks as the runtime or a data client does: [`Mode::Action`] for a `data-patch` form's
    /// submit (with `Prefer: corten-draws=whole`, as the runtime sends it, so a write's own page is
    /// the whole document, #1370; a `prefer` of `corten-draws=main` set with [`Call::header`] comes
    /// first and asks as a runtime from before), [`Mode::Navigation`] for a link the runtime follows, [`Mode::Data`] for a client
    /// that asks for JSON. Without it (or with [`Mode::Document`]) the request asks for HTML as a
    /// browser's page load does, which the page the runtime fetches whole after a write renders as
    /// too. An `Accept` the test sets with [`Call::header`] is kept; with
    /// [`Mode::Data`] it must ask for JSON first, or the request is not a data client's (a panic
    /// says so).
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    /// Sends the cookie `name=value`. Several are sent together, in one `Cookie` header.
    pub fn cookie(mut self, name: &str, value: &str) -> Self {
        if !self.cookies.is_empty() {
            self.cookies.push_str("; ");
        }
        self.cookies.push_str(name);
        self.cookies.push('=');
        self.cookies.push_str(value);
        self
    }

    /// Sends the header `name` with `value`, in place of any it had (`Accept` included):
    /// `accept-language`, `authorization`, `origin`, `sec-fetch-site`. The ones the call
    /// writes itself are set the call's way: `Content-Type` by its fields or [body](Call::body),
    /// `Cookie` by [`Call::cookie`], Corten's `corten` by [`Call::mode`].
    pub fn header(mut self, name: HeaderName, value: &str) -> Self {
        let way = if name == header::CONTENT_TYPE {
            Some("its fields or .body(..)")
        } else if name == header::COOKIE {
            Some(".cookie(name, value)")
        } else if name == MODE_HEADER {
            Some(".mode(..)")
        } else {
            None
        };
        if let Some(way) = way {
            panic!("a test sets {name} with {way}, not .header(..)");
        }
        self.headers.insert(name, value.parse().expect("a header value is visible ASCII"));
        self
    }

    /// Sends the request from `ip`, the connection's peer: what [`crate::ClientIp`] reads (and a
    /// limit per client counts) when the app is served. Without it the request has no address.
    pub fn peer(mut self, ip: impl Into<IpAddr>) -> Self {
        self.peer = Some(ip.into());
        self
    }

    /// Opens a server-sent event stream, asking for one as a browser's `EventSource` does unless
    /// the test set an `Accept`. `next` waits five seconds by default; use
    /// [`LiveStream::timeout`] to choose another limit.
    ///
    /// ```no_run
    /// # async fn example(app: &corten::testing::Client, route: &impl corten::testing::Address) {
    /// let mut stream = app.get(route).stream().await;
    /// let event = stream.next().await.unwrap();
    /// assert_eq!(event.name(), "message");
    /// # }
    /// ```
    pub async fn stream(mut self) -> LiveStream {
        if matches!(self.mode, Mode::Document) {
            self.headers.entry(header::ACCEPT).or_insert(HeaderValue::from_static("text/event-stream"));
        }
        let res = self.response().await;
        assert!(
            is_stream(&res),
            "a test calls .stream(), but the answer was {} with content type {:?}",
            res.status(),
            res.headers().get(header::CONTENT_TYPE).and_then(|value| value.to_str().ok())
        );
        let (parts, body) = res.into_parts();
        LiveStream {
            body: body.into_data_stream(),
            parser: Parser::default(),
            timeout: Duration::from_secs(5),
            body_ended: false,
            status: parts.status,
            headers: parts.headers,
        }
    }

    async fn response(self) -> Response<Body> {
        let Call { client, method, uri, mode, mut headers, cookies, body, peer, kind: _ } = self;
        match mode {
            Mode::Document => {
                headers.entry(header::ACCEPT).or_insert(HeaderValue::from_static(BROWSER_ACCEPT));
            }
            Mode::Navigation => {
                headers.insert(MODE_HEADER, HeaderValue::from_static("nav"));
            }
            Mode::Action => {
                headers.insert(MODE_HEADER, HeaderValue::from_static("action"));
                // As the runtime sends a form: it draws a write's own page whole. After any `Prefer`
                // the test set, so a `corten-draws` of its own comes first and is the one read.
                headers.append(crate::page::PREFER, HeaderValue::from_static(crate::page::DRAWS_WHOLE));
            }
            Mode::Data => {
                let accept = headers.entry(header::ACCEPT).or_insert(HeaderValue::from_static("application/json"));
                let json = crate::api::media_type(accept.to_str().unwrap_or("").split(',').next().unwrap_or(""));
                assert!(
                    json.eq_ignore_ascii_case("application/json"),
                    "Mode::Data asks for JSON first: an Accept of {accept:?} makes it another mode; leave out .mode(..)"
                );
            }
        }
        if !cookies.is_empty() {
            headers.insert(header::COOKIE, cookies.parse().expect("a cookie is visible ASCII"));
        }
        let body = match body {
            Sent::Nothing => Body::empty(),
            Sent::Form(fields) => {
                headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/x-www-form-urlencoded"));
                Body::from(fields)
            }
            Sent::Body(kind, bytes) => {
                headers.insert(header::CONTENT_TYPE, kind);
                Body::from(bytes)
            }
        };
        let mut req = Request::builder().method(method).uri(uri).body(body).expect("an address is a URI");
        *req.headers_mut() = headers;
        if let Some(ip) = peer {
            req.extensions_mut().insert(crate::PeerAddr(SocketAddr::new(ip, 4000)));
        }
        let mut router = client.router.clone();
        let Ok(()) = std::future::poll_fn(|cx| Service::<Request<Body>>::poll_ready(&mut router, cx)).await;
        let Ok(res) = router.call(req).await;
        res
    }

    async fn send(self) -> Answer {
        let res = self.response().await;
        assert!(!is_stream(&res), "a test awaited a live stream as a whole; use .stream() to read its events");
        let (parts, body) = res.into_parts();
        let bytes = crate::body::to_bytes(body, usize::MAX).await.expect("the app's answer is read to its end");
        Answer(Response::from_parts(parts, bytes))
    }
}

fn is_stream(res: &Response<Body>) -> bool {
    res.headers()
        .get(header::CONTENT_TYPE)
        .and_then(|kind| kind.to_str().ok())
        .is_some_and(|kind| crate::api::media_type(kind).eq_ignore_ascii_case("text/event-stream"))
}

/// One event read from a [`LiveStream`]. A clean end is `None` from [`LiveStream::next`].
///
/// ```no_run
/// # async fn example(app: &corten::testing::Client, route: &impl corten::testing::Address) {
/// let mut stream = app.get(route).stream().await;
/// let event = stream.next().await.unwrap();
/// assert_eq!(event.id(), Some("v7"));
/// # }
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct LiveEvent {
    id: Option<String>,
    name: String,
    text: String,
}

impl LiveEvent {
    /// The last event ID set by the stream, or `None` when no ID has been set or an empty `id:`
    /// line cleared it. The value persists across events that do not have their own `id:` line.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref().filter(|id| !id.is_empty())
    }

    /// The event name. An event without an `event:` line is named `message`, as the server-sent
    /// events standard specifies.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The joined `data:` lines.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Deserializes the event's data as JSON. It panics when the data is not valid `T`.
    #[cfg(feature = "json")]
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> T {
        serde_json::from_str(self.text()).expect("a live stream event's data is not valid JSON")
    }
}

/// A bounded reader for a server-sent event response opened with [`Call::stream`]. Dropping it
/// drops the response body, like a browser closing its live connection.
///
/// ```no_run
/// # async fn example(app: &corten::testing::Client, route: &impl corten::testing::Address) {
/// let mut stream = app.get(route).stream().await;
/// let _event = stream.next().await;
/// # }
/// ```
pub struct LiveStream {
    body: BodyDataStream,
    parser: Parser,
    timeout: Duration,
    body_ended: bool,
    status: StatusCode,
    headers: HeaderMap,
}

impl LiveStream {
    /// Changes the limit for each [`LiveStream::next`] call. The default is five seconds.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// The response status.
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The response headers.
    pub fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// Reads the next event, skipping comments and waiting at most the configured timeout.
    ///
    /// A cleanly ended response returns `None`. A timeout, body error or malformed UTF-8 stream
    /// panics with the reason, like an ordinary [`Call`] failure. Under Tokio's
    /// `start_paused` test clock, the timeout advances when the runtime is idle, so a test does
    /// not wait five wall-clock seconds.
    pub async fn next(&mut self) -> Option<LiveEvent> {
        let timeout = self.timeout;
        tokio::time::timeout(timeout, self.read())
            .await
            .unwrap_or_else(|_| panic!("a test's live stream .next() timed out after {timeout:?}"))
    }

    async fn read(&mut self) -> Option<LiveEvent> {
        while self.parser.events.is_empty() && !self.body_ended {
            // A body that is always ready still lets the timeout run.
            tokio::task::coop::consume_budget().await;
            match self.body.next().await {
                Some(Ok(bytes)) => self.parser.read(&bytes, false),
                Some(Err(error)) => panic!("a test's live stream failed while reading: {error}"),
                None => {
                    self.body_ended = true;
                    self.parser.read(&[], true);
                }
            }
        }
        self.parser.events.pop_front()
    }
}

impl<'c> Call<'c, FormBody> {
    /// Adds a field the form posts, named by its [`FieldName`]. One added again is sent again, as
    /// a list's values are.
    pub fn field<T, P: Place>(mut self, name: FieldName<T, P>, value: impl FieldValue<T>) -> Self {
        let mut text = String::new();
        value.write_value(&mut text);
        let Sent::Form(fields) = &mut self.body else { unreachable!("a form's call starts with its form") };
        form_urlencoded::Serializer::for_suffix(fields, 0).append_pair(&name.to_string(), &text);
        self
    }
}

impl<'c> Call<'c, NoForm> {
    /// Sends `body` as it is, with its `Content-Type`: a multipart upload, a JSON-RPC message, a
    /// body a test means to be malformed. A form's body is its fields: a urlencoded one panics,
    /// naming [`Client::post`].
    pub fn body(mut self, content_type: &str, body: impl Into<Bytes>) -> Self {
        let essence = crate::api::media_type(content_type);
        if essence.eq_ignore_ascii_case("application/x-www-form-urlencoded") {
            panic!("a test posts a form with .post(&route).field(name, value), which names its fields");
        }
        self.body = Sent::Body(content_type.parse().expect("a content type is visible ASCII"), body.into());
        self
    }

    /// Sends `value`'s JSON as the body (`application/json`).
    #[cfg(feature = "json")]
    pub fn json(self, value: &impl crate::json::ToJson) -> Self {
        self.body("application/json", value.to_json())
    }
}

impl<'c, K: 'c> IntoFuture for Call<'c, K> {
    type Output = Answer;
    type IntoFuture = Pin<Box<dyn Future<Output = Answer> + Send + 'c>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(self.send())
    }
}

/// What the app answered, read to its end.
#[derive(Debug)]
pub struct Answer(Response<Bytes>);

impl Answer {
    /// The status.
    pub fn status(&self) -> StatusCode {
        self.0.status()
    }

    /// The headers, as the app set them: no server sent this answer, so it has no
    /// `Content-Length` unless a handler set one or the request was a `HEAD`. Its length is
    /// `bytes().len()`.
    pub fn headers(&self) -> &HeaderMap {
        self.0.headers()
    }

    /// The value of the cookie `name` the answer sets (`Set-Cookie`), without its attributes:
    /// what [`Call::cookie`] sends back. Set more than once, the last is the one a browser keeps;
    /// `None` when that one removes it (`Max-Age=0`, as a sign-out sends).
    pub fn cookie(&self, name: &str) -> Option<&str> {
        let (value, attributes) = self
            .0
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|set| {
                let mut parts = set.to_str().ok()?.split(';');
                let (key, value) = parts.next()?.split_once('=')?;
                (key.trim() == name).then_some((value.trim(), parts))
            })
            .next_back()?;
        let removed = attributes.into_iter().any(|attribute| {
            attribute.split_once('=').is_some_and(|(key, age)| key.trim().eq_ignore_ascii_case("max-age") && age.trim() == "0")
        });
        (!removed).then_some(value)
    }

    /// Where a redirect sends the client, when it is a path on this site: a [`Local`] to send the
    /// next request to.
    pub fn location(&self) -> Option<Local> {
        Local::parse(self.0.headers().get(header::LOCATION)?.to_str().ok()?)
    }

    /// The body as text. Panics on a body that is not UTF-8 (an image, a compressed one): read
    /// [`Answer::bytes`] for it.
    pub fn text(&self) -> &str {
        std::str::from_utf8(self.0.body()).expect("the body is UTF-8 text")
    }

    /// The body as it came.
    pub fn bytes(&self) -> &Bytes {
        self.0.body()
    }

    /// The answer as an `http::Response`.
    pub fn into_response(self) -> Response<Bytes> {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{prelude::*, ClientIp};
    use futures_util::Stream;
    use std::{
        convert::Infallible,
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc, Mutex,
        },
        task::{Context, Poll},
    };

    // Only its field names are used: the form a test fills.
    #[derive(crate::Fields)]
    #[allow(dead_code)]
    struct Order {
        item: String,
        #[serde(default)]
        tags: Vec<String>,
        copies: Entry<u32>,
        zone: FormZone,
    }

    #[cfg(feature = "feed")]
    #[derive(Clone, serde::Serialize)]
    struct FeedItem {
        id: String,
    }

    #[cfg(feature = "feed")]
    impl crate::feed::Row for FeedItem {
        fn id(&self) -> &str {
            &self.id
        }
    }

    #[crate::routes]
    mod url {
        #[route("/echo", get = echo, post = echo, delete = echo)]
        pub struct Echo;

        #[route("/live", get = live)]
        pub struct Live;

        #[route("/ip", get = ip)]
        pub struct Ip;

        #[route("/moved", get = moved)]
        pub struct Moved;

        #[route("/filters", post = filters)]
        pub struct Filtered;
    }

    /// What the request was: its method, query, the headers a test sets, and its body.
    async fn echo(req: crate::http::Request) -> String {
        let (parts, body) = req.into_parts();
        let body = crate::body::to_bytes(body, 1 << 16).await.unwrap();
        let h = |name: &str| parts.headers.get_all(name).iter().map(|v| v.to_str().unwrap()).collect::<Vec<_>>().join("|");
        // `prefer` only when sent, so every other line reads as it did.
        let prefer = h("prefer");
        let prefer = if prefer.is_empty() { String::new() } else { format!(" prefer={prefer}") };
        format!(
            "{} {} accept={} corten={} cookie={} type={} lang={}{} body={}",
            parts.method,
            parts.uri,
            h("accept"),
            h("corten"),
            h("cookie"),
            h("content-type"),
            h("accept-language"),
            prefer,
            String::from_utf8(body.to_vec()).unwrap()
        )
    }

    async fn live() -> crate::LiveResponse {
        crate::live(futures_util::stream::iter([String::from(r#"<p id="live">live</p>"#)]))
    }

    async fn ip(ClientIp(ip): ClientIp) -> String {
        ip.to_string()
    }

    async fn moved(req: Req) -> HtmlResult {
        req.redirect(&url::Echo)
    }

    fn client() -> Client {
        App::new(url::router()).test()
    }

    fn local(path: &str) -> Local {
        Local::parse(path).unwrap()
    }

    fn event_client(chunks: Vec<String>) -> Client {
        let chunks = Arc::new(chunks);
        let routes = crate::router::Table::new().route(
            "/events",
            crate::router::get(move || {
                let chunks = chunks.clone();
                async move {
                    let chunks = (*chunks).clone();
                    let body =
                        futures_util::stream::iter(chunks.into_iter().map(|chunk| Ok::<_, Infallible>(Bytes::from(chunk))));
                    crate::http::Response::builder()
                        .status(StatusCode::ACCEPTED)
                        .header(header::CONTENT_TYPE, "text/event-stream")
                        .header(header::CACHE_CONTROL, "no-cache")
                        .header(header::SET_COOKIE, "token=v7; Path=/")
                        .body(Body::from_stream(body))
                        .unwrap()
                }
            }),
        );
        App::new(Routes::from(routes)).test()
    }

    fn sse_client() -> Client {
        let routes = crate::router::Table::new().route(
            "/events",
            crate::router::get(|| async {
                crate::sse::response(futures_util::stream::iter([crate::sse::Event::new()
                    .id("sse-1")
                    .event("patch")
                    .data("from sse")]))
            }),
        );
        App::new(Routes::from(routes)).test()
    }

    #[cfg(feature = "feed")]
    fn feed_client() -> Client {
        let feed = crate::feed::Feed::new([FeedItem { id: "i1".into() }]);
        let routes = crate::router::Table::new().route(
            "/events",
            crate::router::get(move || {
                let feed = feed.clone();
                async move { feed.live(crate::feed::Since(None)) }
            }),
        );
        App::new(Routes::from(routes)).test()
    }

    fn malformed_client() -> Client {
        let routes = crate::router::Table::new().route(
            "/events",
            crate::router::get(|| async {
                let body = futures_util::stream::once(async { Ok::<_, Infallible>(Bytes::from_static(b"data: \xff\n\n")) });
                crate::http::Response::builder()
                    .header(header::CONTENT_TYPE, "text/event-stream")
                    .body(Body::from_stream(body))
                    .unwrap()
            }),
        );
        App::new(Routes::from(routes)).test()
    }

    fn header_event_client() -> Client {
        let routes = crate::router::Table::new().route(
            "/header-events",
            crate::router::get(|headers: HeaderMap| async move {
                let id =
                    headers.get(HeaderName::from_static("last-event-id")).and_then(|value| value.to_str().ok()).unwrap_or("none");
                let body = Body::from(format!("id: {id}\ndata: ready\n\n"));
                crate::http::Response::builder().header(header::CONTENT_TYPE, "text/event-stream").body(body).unwrap()
            }),
        );
        App::new(Routes::from(routes)).test()
    }

    fn bus_client() -> Client {
        let sender = Arc::new(Mutex::new(None));
        let stream_sender = sender.clone();
        let publish_sender = sender.clone();
        let routes = crate::router::Table::new()
            .route(
                "/events",
                crate::router::get(move || {
                    let sender = stream_sender.clone();
                    async move {
                        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
                        *sender.lock().unwrap() = Some(tx);
                        let fragments = futures_util::stream::unfold(rx, |mut rx| async move {
                            Some((crate::Fragment::new(rx.recv().await?), rx))
                        });
                        crate::live(fragments)
                    }
                }),
            )
            .route(
                "/publish",
                crate::router::post(move || {
                    let sender = publish_sender.clone();
                    async move {
                        sender.lock().unwrap().take().unwrap().send(r#"<p id="message">published</p>"#.into()).unwrap();
                        "published"
                    }
                }),
            );
        App::new(Routes::from(routes)).test()
    }

    struct PendingBody(Arc<AtomicBool>);

    impl Stream for PendingBody {
        type Item = Result<Bytes, Infallible>;

        fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            Poll::Pending
        }
    }

    impl Drop for PendingBody {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    fn pending_client(dropped: Arc<AtomicBool>) -> Client {
        let routes = crate::router::Table::new().route(
            "/events",
            crate::router::get(move || {
                let dropped = dropped.clone();
                async move {
                    crate::http::Response::builder()
                        .header(header::CONTENT_TYPE, "text/event-stream")
                        .body(Body::from_stream(PendingBody(dropped)))
                        .unwrap()
                }
            }),
        );
        App::new(Routes::from(routes)).test()
    }

    struct EndsAfterEvent(u8);

    impl Stream for EndsAfterEvent {
        type Item = Result<Bytes, Infallible>;

        fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            match self.0 {
                0 => {
                    self.0 = 1;
                    Poll::Ready(Some(Ok(Bytes::from_static(b"data: final\n\r"))))
                }
                1 => {
                    self.0 = 2;
                    Poll::Ready(None)
                }
                _ => panic!("the live stream body was polled after it ended"),
            }
        }
    }

    fn end_after_event_client() -> Client {
        let routes = crate::router::Table::new().route(
            "/events",
            crate::router::get(|| async {
                crate::http::Response::builder()
                    .header(header::CONTENT_TYPE, "text/event-stream")
                    .body(Body::from_stream(EndsAfterEvent(0)))
                    .unwrap()
            }),
        );
        App::new(Routes::from(routes)).test()
    }

    #[tokio::test]
    #[should_panic(expected = "use .stream() to read its events")]
    async fn awaiting_a_live_answer_names_the_stream_call() {
        let _ = client().get(&url::Live).await;
    }

    #[tokio::test]
    async fn a_stream_reader_skips_comments_handles_chunks_and_reports_end() {
        let app = event_client(
            [
                "\u{feff}: heartbeat\r",
                "\nid: cursor-7\r\nevent: notice\r\ndata: first\r\ndata: second\r\n\r",
                "\nid: cursor-8\ndata: next\n\n",
                "data: cleared\n\nid:\ndata: no cursor\n\n",
                "data: unfinished\n",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
        );
        let mut stream = app.get(&local("/events")).stream().await;
        let event = stream.next().await;
        assert_eq!(stream.status(), StatusCode::ACCEPTED);
        assert_eq!(stream.headers()[header::CACHE_CONTROL], "private, no-cache");
        assert_eq!(stream.headers()[header::SET_COOKIE], "token=v7; Path=/");
        let event = event.expect("the first event");
        assert_eq!(event.id(), Some("cursor-7"));
        assert_eq!(event.name(), "notice");
        assert_eq!(event.text(), "first\nsecond");
        let event = stream.next().await.expect("the second event");
        assert_eq!(event.id(), Some("cursor-8"));
        let event = stream.next().await.expect("the event before clearing the cursor");
        assert_eq!(event.id(), Some("cursor-8"));
        assert_eq!(event.text(), "cleared");
        let event = stream.next().await.expect("the event after clearing the cursor");
        assert_eq!(event.id(), None);
        assert_eq!(event.text(), "no cursor");
        assert!(stream.next().await.is_none(), "a finite stream reports its end, and an unfinished event is none");
    }

    #[test]
    fn a_character_split_between_chunks_is_read_whole() {
        let mut parser = Parser::default();
        for byte in "event: prix\ndata: 5 \u{20ac}\n\n".as_bytes() {
            parser.read(&[*byte], false);
        }
        let event = parser.events.pop_front().unwrap();
        assert_eq!((event.name(), event.text()), ("prix", "5 \u{20ac}"));
    }

    /// One address that answers with a page or a stream by what the request accepts.
    #[tokio::test]
    async fn a_stream_is_asked_for_as_a_browser_asks() {
        let routes = crate::router::Table::new().route(
            "/events",
            crate::router::get(|headers: HeaderMap| async move {
                let accept = headers[header::ACCEPT].to_str().unwrap().to_owned();
                crate::sse::response(futures_util::stream::iter([crate::sse::Event::new().data(&accept)]))
            }),
        );
        let app = App::new(Routes::from(routes)).test();
        let to = local("/events");
        assert_eq!(app.get(&to).stream().await.next().await.unwrap().text(), "text/event-stream");
        let chosen = app.get(&to).header(header::ACCEPT, "text/event-stream, text/html");
        assert_eq!(chosen.stream().await.next().await.unwrap().text(), "text/event-stream, text/html");
    }

    #[tokio::test]
    #[should_panic(expected = "a test's live stream .next() timed out")]
    async fn a_stream_of_comments_that_never_waits_still_times_out() {
        let routes = crate::router::Table::new().route(
            "/events",
            crate::router::get(|| async {
                let body = futures_util::stream::repeat_with(|| Ok::<_, Infallible>(Bytes::from_static(b":\n\n")));
                crate::http::Response::builder()
                    .header(header::CONTENT_TYPE, "text/event-stream")
                    .body(Body::from_stream(body))
                    .unwrap()
            }),
        );
        let app = App::new(Routes::from(routes)).test();
        let mut stream = app.get(&local("/events")).stream().await.timeout(Duration::from_millis(50));
        let _ = stream.next().await;
    }

    #[tokio::test]
    async fn a_stream_reader_sends_last_event_id_and_reads_one_app_post() {
        let mut headers = header_event_client()
            .get(&local("/header-events"))
            .header(HeaderName::from_static("last-event-id"), "cursor-7")
            .stream()
            .await;
        assert_eq!(headers.next().await.unwrap().id(), Some("cursor-7"));

        let app = bus_client();
        let mut stream = app.get(&local("/events")).stream().await;
        assert_eq!(app.post(&local("/publish")).await.text(), "published");
        assert_eq!(stream.next().await.unwrap().text(), r#"<p id="message">published</p>"#);
    }

    #[tokio::test]
    async fn a_stream_reader_finishes_a_last_event_without_polling_after_eof() {
        let mut stream = end_after_event_client().get(&local("/events")).stream().await;
        assert_eq!(stream.next().await.unwrap().text(), "final");
        assert!(stream.next().await.is_none());
        assert!(stream.next().await.is_none());
    }

    #[tokio::test]
    async fn a_stream_reader_reads_an_event_as_sse_writes_it() {
        let mut stream = sse_client().get(&local("/events")).stream().await;
        let event = stream.next().await.unwrap();
        assert_eq!((event.id(), event.name(), event.text()), (Some("sse-1"), "patch", "from sse"));
    }

    #[tokio::test]
    #[cfg(feature = "feed")]
    async fn a_stream_reader_reads_a_feed_s_events() {
        let mut feed = feed_client().get(&local("/events")).stream().await;
        assert_eq!(feed.next().await.unwrap().name(), "sync");
        assert!(feed.next().await.is_none());
    }

    #[tokio::test(start_paused = true)]
    #[should_panic(expected = "a test's live stream .next() timed out")]
    async fn a_stream_reader_has_a_bounded_next() {
        let dropped = Arc::new(AtomicBool::new(false));
        let mut stream = pending_client(dropped).get(&local("/events")).stream().await.timeout(Duration::from_secs(5));
        let _ = stream.next().await;
    }

    #[tokio::test]
    #[should_panic(
        expected = r#"a test calls .stream(), but the answer was 404 Not Found with content type Some("text/html; charset=utf-8")"#
    )]
    async fn opening_a_non_stream_answer_is_refused() {
        let _ = client().get(&local("/missing")).stream().await;
    }

    #[tokio::test]
    #[should_panic(expected = "a test's live stream is not valid UTF-8")]
    async fn malformed_stream_data_is_refused() {
        let mut stream = malformed_client().get(&local("/events")).stream().await;
        let _ = stream.next().await;
    }

    #[tokio::test]
    #[should_panic(expected = "a test's live stream failed while reading")]
    async fn a_stream_body_error_is_refused() {
        let routes = crate::router::Table::new().route(
            "/events",
            crate::router::get(|| async {
                let body = futures_util::stream::once(async { Err::<Bytes, _>(std::io::Error::other("broken")) });
                crate::http::Response::builder()
                    .header(header::CONTENT_TYPE, "text/event-stream")
                    .body(Body::from_stream(body))
                    .unwrap()
            }),
        );
        let mut stream = App::new(Routes::from(routes)).test().get(&local("/events")).stream().await;
        let _ = stream.next().await;
    }

    #[tokio::test]
    async fn dropping_a_stream_reader_drops_its_body() {
        let dropped = Arc::new(AtomicBool::new(false));
        let stream = pending_client(dropped.clone()).get(&local("/events")).stream().await;
        drop(stream);
        assert!(dropped.load(Ordering::SeqCst), "dropping the reader closes its body");
    }

    #[tokio::test]
    async fn a_form_posts_its_fields_as_a_browser_does() {
        let f = Order::FIELDS;
        let echo =
            client().post(&url::Echo).field(f.item, "Pika & Co").field(f.tags, "a").field(f.tags, "b").field(f.copies, 2).await;
        assert_eq!(
            echo.text(),
            format!(
                "POST /echo accept={BROWSER_ACCEPT} corten= cookie= type=application/x-www-form-urlencoded lang= \
                 body=item=Pika+%26+Co&tags=a&tags=b&copies=2"
            )
        );
        let forged = client().post(&url::Echo).field(f.copies, "two").field(f.item.untyped(), "x").await;
        assert!(forged.text().ends_with("body=copies=two&item=x"), "{}", forged.text());
        // A form's zone: the one the page drew, or any text another client sends.
        let drawn = crate::form::DrawZone::from(crate::i18n::Offset::hours(-6));
        let zoned = client().post(&url::Echo).field(f.zone, &drawn).field(f.zone, "Mars/Olympus").await;
        assert!(zoned.text().ends_with("body=zone=-06%3A00&zone=Mars%2FOlympus"), "{}", zoned.text());
        // Nothing checked or filled: still a form, as a browser posts it.
        let empty = client().post(&url::Echo).await;
        assert!(empty.text().ends_with("type=application/x-www-form-urlencoded lang= body="), "{}", empty.text());
    }

    // A form whose every field may be left out.
    #[derive(crate::Fields)]
    struct Filters {
        #[serde(default)]
        tags: Vec<String>,
        size: Option<u32>,
    }

    async fn filters(Form(form): Form<Filters>) -> String {
        format!("{} {:?}", form.tags.len(), form.size)
    }

    #[tokio::test]
    async fn a_form_posted_with_nothing_filled_reads_as_empty() {
        let app = client();
        assert_eq!(app.post(&url::Filtered).await.text(), "0 None");
        // An empty number input sends a blank, which its type cannot hold.
        assert_eq!(app.post(&url::Filtered).field(Filters::FIELDS.size.untyped(), "").await.text(), "0 None");
    }

    #[test]
    #[should_panic(expected = "a test posts a form with .post(&route).field(name, value)")]
    fn a_form_s_body_is_its_fields() {
        let _ = client().call(Method::POST, &url::Echo).body("application/x-www-form-urlencoded; charset=utf-8", "item=x");
    }

    #[tokio::test]
    async fn a_mode_cookies_and_headers_are_sent_once_each() {
        let echo = client()
            .get(&url::Echo)
            .mode(Mode::Action)
            .mode(Mode::Navigation)
            .cookie("a", "1")
            .cookie("b", "2")
            .header(http::header::ACCEPT_LANGUAGE, "de")
            .header(http::header::ACCEPT_LANGUAGE, "fr")
            .await;
        assert_eq!(echo.text(), "GET /echo accept= corten=nav cookie=a=1; b=2 type= lang=fr body=");
        let data = client().get(&url::Echo).mode(Mode::Data).await;
        assert!(data.text().contains("accept=application/json corten= "), "{}", data.text());
        let own = client().get(&url::Echo).header(http::header::ACCEPT, "*/*").await;
        assert!(own.text().contains("accept=*/* "), "{}", own.text());
        let own = client().get(&url::Echo).header(http::header::ACCEPT, "application/json, */*;q=0.1").mode(Mode::Data).await;
        assert!(own.text().contains("accept=application/json, */*;q=0.1 "), "{}", own.text());
    }

    /// A test's write asks as the runtime does, which draws its own page whole (#1370); a `prefer`
    /// the test sets comes first, so `corten-draws=main` asks as a runtime from before.
    #[tokio::test]
    async fn an_action_prefers_its_own_page_whole_after_any_preference_the_test_sets() {
        let action = client().post(&url::Echo).mode(Mode::Action).await;
        assert!(action.text().contains(" corten=action "), "{}", action.text());
        assert!(action.text().ends_with(" prefer=corten-draws=whole body="), "{}", action.text());
        let older = client()
            .post(&url::Echo)
            .mode(Mode::Action)
            .header(http::HeaderName::from_static("prefer"), "corten-draws=main")
            .await;
        assert!(older.text().ends_with(" prefer=corten-draws=main|corten-draws=whole body="), "{}", older.text());
        let page = client().post(&url::Echo).mode(Mode::Navigation).await;
        assert!(!page.text().contains("prefer="), "{}", page.text());
    }

    #[tokio::test]
    async fn a_body_goes_as_it_is_with_its_type() {
        let echo = client().call(Method::DELETE, &url::Echo).body("application/json", r#"{"id":1}"#).await;
        assert!(
            echo.text().starts_with("DELETE /echo ") && echo.text().ends_with(r#"type=application/json lang= body={"id":1}"#)
        );
    }

    #[test]
    #[should_panic(expected = "a test sets cookie with .cookie(name, value)")]
    fn a_header_the_call_writes_itself_is_refused() {
        let _ = client().get(&url::Echo).header(http::header::COOKIE, "a=1");
    }

    #[tokio::test]
    async fn the_peer_is_the_client_address() {
        assert_eq!(client().get(&url::Ip).peer([203, 0, 113, 7]).await.text(), "203.0.113.7");
        assert_eq!(client().get(&url::Ip).await.status(), 500);
    }

    #[tokio::test]
    async fn a_redirect_is_followed_by_its_location_and_an_unknown_path_is_the_error_page() {
        let app = client();
        let moved = app.get(&url::Moved).await;
        let to = moved.location().unwrap();
        assert!(app.get(&to).await.text().starts_with("GET /echo "));
        let missing = app.get(&Local::parse("/nope").unwrap()).await;
        assert_eq!(missing.status(), 404);
        assert!(missing.text().contains("<html"), "{}", missing.text());
    }

    #[test]
    fn a_cookie_is_read_without_its_attributes() {
        let res = Response::builder()
            .header(header::SET_COOKIE, "theme=dark; Path=/")
            .header(header::SET_COOKIE, "session=; Path=/; Max-Age=0")
            .header(header::SET_COOKIE, "session=abc; Path=/; HttpOnly; Secure")
            .body(Bytes::new())
            .unwrap();
        let answer = Answer(res);
        // A cookie cleared and then set again is the one set.
        assert_eq!((answer.cookie("session"), answer.cookie("theme"), answer.cookie("Path")), (Some("abc"), Some("dark"), None));
        let signed_out =
            Answer(Response::builder().header(header::SET_COOKIE, "session=; Path=/; max-age=0").body(Bytes::new()).unwrap());
        assert_eq!(signed_out.cookie("session"), None, "a removed cookie is not kept");
    }

    #[tokio::test]
    #[should_panic(expected = "Mode::Data asks for JSON first")]
    async fn a_data_client_s_accept_asks_for_json() {
        let _ = client().get(&url::Echo).header(http::header::ACCEPT, "text/csv").mode(Mode::Data).await;
    }
}
