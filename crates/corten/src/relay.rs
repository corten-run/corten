//! The request a relay passes on: [`RelayRequest`], the counterpart of [`crate::Relay`], and the
//! handler that takes one.

use std::{
    borrow::Cow,
    future::Future,
    marker::PhantomData,
    net::IpAddr,
    pin::Pin,
    task::{Context, Poll},
};

use bytes::Bytes;
use http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri};
use http_body::Body as _;

use crate::{
    answer::Signature,
    body::Body,
    extract::{BodyRejection, FromRequestParts},
    handler::{Handler, Request},
    response::{IntoResponse, Response},
    router::{Answering, Endpoint, Route},
    ClientIp, Error, Relay,
};

/// A request to pass on to another server, for a handler that answers with that server's answer
/// ([`crate::Relay`]): what the client sent, less what was said to this connection alone and what
/// a client may have written about itself.
///
/// ```
/// use corten::{http::{header, Body, HeaderMap, HeaderValue, StatusCode}, prelude::*, route::FromUrl, Relay, RelayRequest};
///
/// #[corten::routes]
/// mod url {
///     #[route("/{*rest}", any = pass_on)]
///     pub struct Elsewhere<'a> { pub rest: &'a str }
/// }
///
/// async fn pass_on<R: FromUrl>(_: Params<R>, request: RelayRequest) -> corten::Result<Relay> {
///     // Put after the old server's scheme and host as text, never joined as a URL.
///     let url = format!("http://old.internal:8080{}", request.uri);
///     let mut headers = request.headers;
///     // The old server reads the visitor's address and host here, and only this app writes them.
///     if let Some(client) = request.client {
///         headers.insert("x-forwarded-for", HeaderValue::try_from(client.to_string())?);
///     }
///     // In an app that lists its hosts with `Policy::host`: elsewhere a client can name any.
///     if let Some(host) = request.host {
///         headers.insert("x-forwarded-host", host);
///     }
///     // In an app served over HTTPS alone.
///     headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
///     // `request.method`, `url`, `headers` and `request.body` go to the app's HTTP client (the app
///     // guide, Relays, has the form for reqwest), and what it answers comes back as the relay.
///     let (status, headers, body) = (StatusCode::OK, HeaderMap::new(), Body::from(url));
///     Ok(Relay::new(status, headers, body))
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// Never in `headers`:
///
/// 1. What was said to this connection: `Connection` and the headers it names (never `Origin` or a
///    `Sec-Fetch-*`, which a server tells another site's write by), `Keep-Alive`,
///    `Proxy-Connection`, `Proxy-Authenticate`, `Proxy-Authorization`, `TE`, `Trailer`,
///    `Transfer-Encoding`, `Upgrade` and `Expect`.
/// 2. What a client can write about itself, and a server behind the app would believe: every
///    `X-Forwarded-*`, `Forwarded` and `X-Real-IP`, with `_` for `-` too, which some servers read as
///    the same name. The handler writes the ones that server reads, from `client` and `host`. An
///    app behind a proxy of its own loses that proxy's lines too: `client` is read from them
///    first, and the app knows its scheme from its settings. Any other name that server believes
///    is the handler's to remove: another for the address (`X-Client-IP`, `True-Client-IP`), or one
///    that changes what is asked (`X-Original-URL`, `X-HTTP-Method-Override` and their like, which a
///    route that says `unchecked_origin` never passes on).
/// 3. `Host`: it is `host`. An HTTP client sends the server's own name unless the handler says
///    otherwise. A server that compares `Origin` with its host needs the visitor's.
/// 4. `Content-Length`: the body says its own length ([`http_body::Body::size_hint`], exact where
///    the client said one), so a body the handler changes never goes out with the old one. An
///    HTTP client given the body as an `http_body::Body` frames it from that; one that takes a
///    stream needs the length written.
///
/// `Via` and `Max-Forwards` go on as sent: a handler that is to count as a gateway (RFC 9110 7.6)
/// adds its own `Via` and reads `Max-Forwards` of an `OPTIONS` or a `TRACE`.
///
/// `Cookie` and `Authorization` are in it: the server behind the route is the one that reads them.
/// The app's own session cookie is one of them, so take it out where that server is not to act as
/// the visitor. Several `Cookie` lines, as a browser may send over HTTP/2, are one line, joined
/// with `"; "` (RFC 9113 8.2.3).
///
/// So a handler takes this only where its whole answer is that server's, a [`crate::Relay`] or a
/// `Result` of one, and neither it nor its `client` makes the answer private: the server's own
/// `Cache-Control` speaks for it. A page, text, JSON, a `PageOr`, a `NoStore` or a
/// [`crate::Public`] answer does not compile:
///
/// ```compile_fail,E0277
/// use corten::{prelude::*, RelayRequest};
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home)]
///     pub struct Home;
/// }
///
/// async fn home(request: RelayRequest) -> String {
///     format!("{:?}", request.headers.get("cookie"))
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use std::time::Duration;
/// use corten::{http::{Body, HeaderMap, StatusCode}, prelude::*, Relay, RelayRequest};
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home)]
///     pub struct Home;
/// }
///
/// async fn home(_: RelayRequest) -> Public<Relay> {
///     Public::new(Duration::from_secs(60), Relay::new(StatusCode::OK, HeaderMap::new(), Body::empty()))
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// Nor does a route that goes without a stage, by `unstaged` or by a word of `without(..)`:
///
/// ```compile_fail,E0277
/// use corten::{http::{Body, HeaderMap, StatusCode}, prelude::*, Relay, RelayRequest};
///
/// #[corten::routes]
/// mod url {
///     #[route("/", get = home, unstaged)]
///     pub struct Home;
/// }
///
/// async fn home(_: RelayRequest) -> Relay {
///     Relay::new(StatusCode::OK, HeaderMap::new(), Body::empty())
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// ```compile_fail,E0277
/// use corten::{http::{Body, HeaderMap, StatusCode}, prelude::*, Relay, RelayRequest};
///
/// #[corten::routes]
/// mod url {
///     #[route("/sign-in/return", post = returned, without(same_origin))]
///     pub struct Return;
/// }
///
/// async fn returned(_: RelayRequest) -> Relay {
///     Relay::new(StatusCode::OK, HeaderMap::new(), Body::empty())
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// It is a handler's last argument, since it holds the body. An extractor of the app's own cannot
/// read one: it is made for a handler alone.
///
/// **The body limit.** The body is held to its route's limit ([`crate::App::body_limit`], 2 MiB
/// unless set, or the area's or API's own): an old server that takes uploads needs it raised where
/// its relay is. A request that says it is longer is a 413 before the handler runs. One that does
/// not say, and passes the limit on its way, ends in an error (a [`BodyRejection`] with a 413) in
/// place of its end, so the server behind the route never gets a cut body as a whole one. The visitor
/// gets that 413 where the handler returns an `Err` with it among its sources, as its HTTP client's
/// failure passed on with `?` mostly has it. An `Err` that has lost it, made of the failure's text or
/// by a client that does not keep it, stays the 500 or other status it says. A `Relay` the handler
/// returns stands, since a server may answer before it has read the body; one still streaming when
/// the body passes the limit breaks off. A body's trailers are not passed on.
///
/// **What Corten still does.** The route is held to every stage, as with any handler: a write from
/// another site is a 403 before it. A request without the deadline stage's signal is a 500.
///
/// **Leaving that check to the server behind.** A route that says `unchecked_origin` beside its
/// `any = ..` passes every request on, whichever site sent it, with the visitor's cookies and
/// credentials, and leaves a preflight to that server too: **it must refuse other sites' writes
/// itself**, by the `Origin` and `Sec-Fetch-Site` lines, which are in `headers` as sent. Then:
///
/// 1. Nothing of the app's but the handler finds who is asking: `Cookie` and `Authorization` are off the
///    request while its middleware and error page run. One a middleware writes replaces the visitor's.
/// 2. The route answers only paths of the area, the API or the app its module declares. A path in
///    another's, as sent or as another server may read it, is a 404 there. So is one that servers
///    read differently: with a `..` or another segment of dots and spaces alone but `.`, a `\`, a
///    control byte, an encoded slash after a `;`, or an escape left once it is decoded (`%2561`,
///    `%u0061`).
/// 3. What asks for another path or method than the request line's is not in `headers`:
///    `X-Original-URL`, `X-Original-URI`, `X-Rewrite-URL`, `X-Envoy-Original-Path`,
///    `X-HTTP-Method-Override`, `X-HTTP-Method` and `X-Method-Override`. A method a body names
///    (`_method` in a form) is in the body still.
/// 4. It serves HTTP's own methods but `TRACE` and `CONNECT`, and WebDAV's; any other is a 405.
#[non_exhaustive]
pub struct RelayRequest {
    /// The method, as sent.
    pub method: Method,
    /// The path and query as sent, not decoded. Never a host, also where the client sent a whole
    /// URL (a request through a proxy): that is `host`.
    ///
    /// Put it after the other server's scheme and host as text,
    /// `format!("http://old.internal:8080{}", request.uri)`. Never resolve it against a base with a
    /// URL library's `join`: a path may begin with two slashes, and `//evil.example/x` joined to any
    /// base is a URL on `evil.example`, which the request then goes to with the visitor's cookies.
    pub uri: Uri,
    /// The host the request asked for, with its port, as the host check read it: the request
    /// line's where it names one, else the `Host` line. It is one of the app's names only where the
    /// app lists them ([`Policy::host`](crate::security::Policy::host)); elsewhere it can be any IP
    /// address, or any name at all under `Policy::any_host`, so do not pass it on there to a server
    /// that writes links from it. `None` where a request names none (HTTP/1.0).
    pub host: Option<HeaderValue>,
    /// The visitor's address, as [`ClientIp`] finds it through the proxies the app trusts. `None`
    /// where it cannot be known (a Unix socket and no proxy).
    pub client: Option<IpAddr>,
    /// The headers to pass on.
    pub headers: HeaderMap,
    /// The body, unread.
    pub body: Body,
}

impl RelayRequest {
    /// Reads it, or answers why not.
    async fn read(req: Request) -> Result<Self, Response> {
        let (parts, body) = req.into_parts();
        let limit = crate::extract::body_limit(&parts.extensions).map_err(IntoResponse::into_response)?;
        let client = ClientIp::unmarked(&parts.extensions, &parts.headers).map_err(IntoResponse::into_response)?;
        let http::request::Parts { method, uri, mut headers, extensions, .. } = parts;
        crate::h1::head::give_back_extensions(extensions);
        let host =
            crate::security::request_host(&uri, || headers.get(header::HOST)).and_then(crate::security::RequestHost::into_header);
        let uri = match uri.authority() {
            None => uri,
            Some(_) => uri.into_parts().path_and_query.map(Uri::from).unwrap_or_default(),
        };
        leave_out(&mut headers);
        let size = body.size_hint();
        let body = if size.lower() > limit as u64 {
            // Refused as every reader of a whole body refuses it: read past up to a bound, so a
            // client that is still sending reads the answer.
            return Err(match crate::extract::whole(body, limit).await {
                Err(refused) if refused.status() != StatusCode::PAYLOAD_TOO_LARGE => refused.into_response(),
                _ => over_limit().into_response(),
            });
        } else if body.is_end_stream() || body.held().is_some() {
            // Nothing to come after its bytes.
            body
        } else {
            let left = if size.exact().is_some() { Left::Said } else { Left::Bytes(limit) };
            Body::new(PassedOn { body, left })
        };
        Ok(RelayRequest { method, uri, host, client: client.map(|ClientIp(ip)| ip), headers, body })
    }
}

/// Takes out of `headers` what is for one connection alone, in a request or an answer: `Connection`
/// and what it names, and the headers that are so by their own definition (RFC 9110 7.6.1).
pub(crate) fn leave_out_the_connections(headers: &mut HeaderMap) {
    leave_out_the_connections_but(headers, |_| false);
}

/// [`leave_out_the_connections`], but for the names `Connection` may not take out, by `kept`.
fn leave_out_the_connections_but(headers: &mut HeaderMap, kept: impl Fn(&str) -> bool) {
    let named: Vec<String> = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty() && !kept(name))
        .collect();
    for name in &named {
        headers.remove(name.as_str());
    }
    for name in [
        header::CONNECTION,
        header::PROXY_AUTHENTICATE,
        header::PROXY_AUTHORIZATION,
        header::TE,
        header::TRAILER,
        header::TRANSFER_ENCODING,
        header::UPGRADE,
    ] {
        headers.remove(name);
    }
    headers.remove("keep-alive");
}

/// Takes out of a request's `headers` what [`RelayRequest`] says is never in them.
fn leave_out(headers: &mut HeaderMap) {
    // The lines a server tells another site's write by: without them it takes one for its own.
    leave_out_the_connections_but(headers, |name| name == "origin" || name.starts_with("sec-fetch-"));
    headers.remove("proxy-connection");
    for name in [header::EXPECT, header::HOST, header::CONTENT_LENGTH] {
        headers.remove(name);
    }
    join_cookies(headers);
    let own: Vec<HeaderName> = headers.keys().filter(|name| says_who_asks(name.as_str())).cloned().collect();
    for name in own {
        headers.remove(name);
    }
}

/// Makes one `Cookie` line of several, which HTTP/2 lets a client send and a server that reads
/// one line would lose all but the first of (RFC 9113 8.2.3).
fn join_cookies(headers: &mut HeaderMap) {
    if headers.get_all(header::COOKIE).iter().nth(1).is_none() {
        return;
    }
    let lines: Vec<&[u8]> = headers.get_all(header::COOKIE).iter().map(HeaderValue::as_bytes).collect();
    let line = HeaderValue::from_bytes(&lines.join(&b"; "[..])).expect("header values joined with visible text are one");
    headers.insert(header::COOKIE, line);
}

/// Whether a proxy writes the header `name` to say who asked it, in either spelling: a server that
/// gives its app the headers as CGI variables reads `X_Forwarded_For` as `X-Forwarded-For`.
fn says_who_asks(name: &str) -> bool {
    starts(name, "x-forwarded-") || is(name, "forwarded") || is(name, "x-real-ip")
}

/// Whether `name` is `of`, a `_` in it read as a `-`.
fn is(name: &str, of: &str) -> bool {
    name.len() == of.len() && starts(name, of)
}

/// Whether `name` begins with `with`, a `_` in it read as a `-`.
fn starts(name: &str, with: &str) -> bool {
    name.len() >= with.len() && name.bytes().zip(with.bytes()).all(|(a, b)| a == b || (a == b'_' && b == b'-'))
}

/// The methods a route that says `unchecked_origin` passes on: HTTP's own and WebDAV's. Not `TRACE`,
/// whose answer would have the visitor's credentials in it, nor `CONNECT`, which asks for a tunnel.
pub(crate) const PASSED_ON: [&str; 16] = [
    "GET",
    "HEAD",
    "POST",
    "PUT",
    "PATCH",
    "DELETE",
    "OPTIONS",
    "QUERY",
    "PROPFIND",
    "PROPPATCH",
    "MKCOL",
    "COPY",
    "MOVE",
    "LOCK",
    "UNLOCK",
    "REPORT",
];

/// What a write to a route that says `unchecked_origin` says of who is asking, taken off it before
/// any of the app's code sees it and given back to its handler alone ([`Unchecked`]). It is in the
/// request's extensions, where only its type finds it, and no app can name that.
#[derive(Clone)]
pub(crate) struct Held([Option<Lines>; 2]);

/// A header's lines, the first apart: a request has one of each, which takes no allocation.
type Lines = (HeaderValue, Vec<HeaderValue>);

impl Held {
    const NAMES: [HeaderName; 2] = [header::COOKIE, header::AUTHORIZATION];

    /// Takes off `req` what a server could take for another path or method than those the route's stage
    /// has seen; and off a write, whichever site it came from, who is asking, which it leaves in the
    /// request's extensions. A read's stays: Corten checks the site of none
    /// ([`crate::security::Origin::checks`]), so the app's code finds the visitor on it as on any route's.
    pub(crate) fn take(req: &mut Request) {
        let write = crate::security::Origin::checks(req.method());
        let headers = req.headers_mut();
        let goes = |name: &&HeaderName| is(name.as_str(), "proxy-authorization") || asks_for_another(name.as_str());
        let going: Vec<HeaderName> = headers.keys().filter(goes).cloned().collect();
        for name in going {
            headers.remove(name);
        }
        if !write {
            req.extensions_mut().insert(Read);
            return;
        }
        let held = Self::NAMES.map(|name| match headers.entry(name) {
            header::Entry::Occupied(lines) => {
                let mut lines = lines.remove_entry_mult().1;
                lines.next().map(|first| (first, lines.collect()))
            }
            header::Entry::Vacant(_) => None,
        });
        req.extensions_mut().insert(Held(held));
    }

    /// Puts it back where the app has written no line of that name: one that is there is the app's.
    fn give_back(self, headers: &mut HeaderMap) {
        for (name, lines) in Self::NAMES.into_iter().zip(self.0) {
            let Some((first, more)) = lines else { continue };
            if let header::Entry::Vacant(none) = headers.entry(name) {
                let mut lines = none.insert_entry(first);
                more.into_iter().for_each(|line| lines.append(line));
            }
        }
    }
}

/// Says of a request that it was a read when its route had it, so nothing of it is [`Held`]: one with
/// neither lost the extensions it had.
#[derive(Clone)]
struct Read;

/// Whether the header `name` asks for another path or method than the request line's, in either
/// spelling.
fn asks_for_another(name: &str) -> bool {
    name.starts_with('x') && ANOTHER.iter().any(|of| is(name, of))
}

/// The headers that name another path or method than the request line's to a server that reads them:
/// a rewriting proxy's, and those of forms and clients that cannot send every method. Each begins with
/// an `x`, which [`asks_for_another`] looks for first.
const ANOTHER: [&str; 7] = [
    "x-original-url",
    "x-original-uri",
    "x-rewrite-url",
    "x-envoy-original-path",
    "x-http-method-override",
    "x-http-method",
    "x-method-override",
];
const _: () = {
    let mut at = 0;
    while at < ANOTHER.len() {
        assert!(ANOTHER[at].as_bytes()[0] == b'x');
        at += 1;
    }
};

/// The handler of a route that says `unchecked_origin`, behind the stages and the middleware: what
/// was [`Held`] is on the request again as it reaches the handler, and a method not [`PASSED_ON`] is
/// the route's `405`.
pub(crate) struct Unchecked(pub(crate) Route);

impl Endpoint for Unchecked {
    fn call(&self, req: Request) -> Answering {
        self.call_with_accept(req, None)
    }

    fn call_with_accept(&self, mut req: Request, data: Option<bool>) -> Answering {
        if !PASSED_ON.contains(&req.method().as_str()) {
            let mut refused = crate::cache::unshared(StatusCode::METHOD_NOT_ALLOWED.into_response());
            refused.headers_mut().insert(header::ALLOW, HeaderValue::from_str(&PASSED_ON.join(",")).expect("method names"));
            return Box::pin(std::future::ready(refused));
        }
        // By what was held and not by the method, which a middleware may have changed since.
        if let Some(held) = req.extensions_mut().remove::<Held>() {
            held.give_back(req.headers_mut());
        } else if req.extensions().get::<Read>().is_none() {
            tracing::error!("corten: a request to a route that says unchecked_origin reached its handler without what its stage put in the request's extensions: a middleware that makes a new request gives it the old one's extensions");
            let refused = crate::cache::unshared(StatusCode::INTERNAL_SERVER_ERROR.into_response());
            return Box::pin(std::future::ready(refused));
        }
        self.0.call_with_accept(req, data)
    }
}

/// A path as the server behind a relay may read it ([`read_again`]).
pub(crate) struct Reading<'a> {
    pub(crate) path: Cow<'a, str>,
    /// How much of `path` every server reads alike, up to a segment's end, where that is not all of it.
    pub(crate) sure: Option<usize>,
}

impl Reading<'_> {
    /// Whether every server reads the path as it is, whatever it takes for a letter's case.
    pub(crate) fn is_as_written(&self) -> bool {
        matches!(self.path, Cow::Borrowed(_)) && !self.path.bytes().any(|byte| byte.is_ascii_uppercase())
    }
}

/// `path` as the server behind a relay may read it, but for its letters' case: percent-decoded once, each
/// segment without its `;` parameters and without the dots and spaces it ends in, which Windows leaves
/// off a file's name. A server that decodes less, keeps a parameter or a last dot, or takes a decoded
/// slash for text finds no app's prefix in it that is not in this reading too. A route with a parameter it
/// may find: with a slash as text, `slash_is_text` gives the other reading.
///
/// `None` for a path that servers, or the HTTP client on the way to them, read in ways that differ in
/// more than that, which is refused and not worked out: a segment that some leave out, which is an empty
/// one, a `.` or one of parameters alone; any other of dots and spaces alone, a `..` first of all, however
/// it is spelled; a `\`, which is a `/` to some, encoded or not; an encoded slash after a `;` of the same
/// segment; a control byte, where some cut the path; a `%` without two hex digits after it; and a segment
/// that has an escape still once it is decoded ([`is_escaped`]).
pub(crate) fn read_again(path: &str, slash_is_text: bool) -> Option<Reading<'_>> {
    let names = path.strip_prefix('/').unwrap_or(path);
    let (names, slash) = names.strip_suffix('/').map_or((names, false), |names| (names, true));
    // Most paths have nothing to read in more ways than one, and are their own reading.
    if path == "/" || is_plain(names) {
        return Some(Reading { path: Cow::Borrowed(path), sure: None });
    }
    let mut read = String::with_capacity(path.len());
    for segment in names.split('/') {
        let segment = decoded(segment)?;
        if segment.contains('\\') || is_escaped(&segment) {
            return None;
        }
        if segment.split_once(';').is_some_and(|(_, parameters)| parameters.contains('/')) {
            return None;
        }
        for name in segment.split(|c| c == '/' && !slash_is_text) {
            let name = name.split_once(';').map_or(name, |(name, _)| name).trim_end_matches(['.', ' ']);
            if name.is_empty() {
                return None;
            }
            read.push('/');
            // A `/` that is text ends no segment of a route's.
            read.extend(name.chars().map(|c| if c == '/' { '\\' } else { c }));
        }
    }
    if slash {
        read.push('/');
    }
    Some(Reading { path: Cow::Owned(read), sure: None })
}

/// Whether every server reads `names`, a path without its first and last `/`, as they are: each has a last
/// character that is no dot, and nothing in it that [`read_again`] looks for.
fn is_plain(names: &str) -> bool {
    let mut before = b'/';
    let is_one = |byte: u8| match byte {
        b'/' => !matches!(std::mem::replace(&mut before, byte), b'/' | b'.'),
        _ => {
            before = byte;
            byte.is_ascii_graphic() && !matches!(byte, b'%' | b'\\' | b';')
        }
    };
    names.bytes().all(is_one) && !matches!(before, b'/' | b'.')
}

/// Whether `prefix`, an area's or an API's, holds the path whose reading is `read`
/// ([`read_again`]), whatever the case of either: a segment of the prefix's may end in dots, which
/// the reading has none of.
pub(crate) fn holds_the_reading(prefix: &str, read: &str) -> bool {
    let mut names = read.split('/');
    prefix == "/"
        || prefix.split('/').all(|of| names.next().is_some_and(|name| name.eq_ignore_ascii_case(of.trim_end_matches('.'))))
}

/// `segment` percent-decoded once, a `char` for each byte, so that a byte that is not ASCII is a letter
/// of no prefix. `None` where it has a control byte or an escape that is not whole.
fn decoded(segment: &str) -> Option<String> {
    let mut bytes = segment.as_bytes().iter();
    let mut text = String::with_capacity(segment.len());
    while let Some(&byte) = bytes.next() {
        let digit = |at: usize| bytes.as_slice().get(at).and_then(|&digit| char::from(digit).to_digit(16));
        let byte = match (byte, digit(0), digit(1)) {
            (b'%', Some(high), Some(low)) => {
                bytes.nth(1);
                (high * 16 + low) as u8
            }
            (b'%', ..) => return None,
            _ => byte,
        };
        if byte.is_ascii_control() {
            return None;
        }
        text.push(char::from(byte));
    }
    Some(text)
}

/// Whether `text`, decoded once, has an escape that a server which decodes again reads: `%` and two
/// digits, or `%u` and four, which is in no standard and which some read the first time.
fn is_escaped(text: &str) -> bool {
    text.split('%').skip(1).any(|after| {
        let (digits, many) = match after.as_bytes() {
            [b'u' | b'U', digits @ ..] => (digits, 4),
            digits => (digits, 2),
        };
        digits.get(..many).is_some_and(|digits| digits.iter().all(u8::is_ascii_hexdigit))
    })
}

const OVER_LIMIT: &str = "the request body is over the route's limit";

fn over_limit() -> BodyRejection {
    BodyRejection::new(StatusCode::PAYLOAD_TOO_LARGE, OVER_LIMIT)
}

/// Whether `error` came of a body that passed the limit: [`over_limit`] is the error it holds or one
/// of that error's sources.
fn came_of_the_limit(error: &Error) -> bool {
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(&*error.source);
    while let Some(error) = cause {
        if error.downcast_ref::<BodyRejection>().is_some_and(|refused| refused.to_string() == OVER_LIMIT) {
            return true;
        }
        // An `io::Error` names as its source the source of the error it was made of, not that error.
        cause = match error.downcast_ref::<std::io::Error>().and_then(std::io::Error::get_ref) {
            Some(made_of) => Some(made_of),
            None => error.source(),
        };
    }
    false
}

/// What a [`PassedOn`] body may still have.
enum Left {
    /// What it said, which its connection holds it to.
    Said,
    /// So many bytes, for one that did not say.
    Bytes(usize),
    /// Nothing: it passed the limit, and every read of it is that error, never its end.
    Over,
}

/// A request's body without its trailers, which are the client's word on headers this reader takes
/// out, and held to the route's limit where it did not say its length.
struct PassedOn {
    body: Body,
    left: Left,
}

impl http_body::Body for PassedOn {
    type Data = Bytes;
    type Error = crate::body::BoxError;

    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        loop {
            if let Left::Over = self.left {
                return Poll::Ready(Some(Err(over_limit().into())));
            }
            let frame = match std::task::ready!(Pin::new(&mut self.body).poll_frame(cx)) {
                Some(Ok(frame)) => frame,
                Some(Err(error)) => return Poll::Ready(Some(Err(error))),
                None => return Poll::Ready(None),
            };
            let Ok(piece) = frame.into_data() else { continue };
            if let Left::Bytes(left) = self.left {
                self.left = left.checked_sub(piece.len()).map_or(Left::Over, Left::Bytes);
                if let Left::Over = self.left {
                    continue;
                }
            }
            return Poll::Ready(Some(Ok(http_body::Frame::data(piece))));
        }
    }

    fn is_end_stream(&self) -> bool {
        matches!(self.left, Left::Said) && self.body.is_end_stream()
    }

    fn size_hint(&self) -> http_body::SizeHint {
        let size = self.body.size_hint();
        if let Left::Said = self.left {
            return size;
        }
        let mut least = http_body::SizeHint::new();
        least.set_lower(size.lower());
        least
    }
}

/// The arguments of a handler whose last is a [`RelayRequest`], where another handler has a tuple
/// that begins with how its last argument is read. A type of its own, so that such a handler has
/// one `Handler` impl, which asks what it answers.
#[doc(hidden)]
pub struct Relaying<Args>(PhantomData<fn() -> Args>);

/// An answer that is another server's and nothing else: what a handler that takes a
/// [`RelayRequest`] returns. The compiler says so in `RouteHandler`'s note.
#[doc(hidden)]
pub trait RelayAnswer: sealed::Sealed {
    /// The error the handler returned in place of another server's answer.
    fn error(&self) -> Option<&Error>;
}

impl RelayAnswer for Relay {
    fn error(&self) -> Option<&Error> {
        None
    }
}

impl RelayAnswer for Result<Relay, Error> {
    fn error(&self) -> Option<&Error> {
        self.as_ref().err()
    }
}

#[cfg(feature = "json")]
impl RelayAnswer for Result<Relay, crate::JsonError> {
    fn error(&self) -> Option<&Error> {
        match self {
            Err(crate::JsonError::Error(error)) => Some(error),
            _ => None,
        }
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for crate::Relay {}
    impl Sealed for Result<crate::Relay, crate::Error> {}
    #[cfg(feature = "json")]
    impl Sealed for Result<crate::Relay, crate::JsonError> {}
}

macro_rules! relays {
    ($($ty:ident),*) => {
        impl<F, Fut, $($ty,)*> Signature<Relaying<($($ty,)* RelayRequest,)>> for F
        where
            F: FnOnce($($ty,)* RelayRequest) -> Fut,
            Fut: Future,
        {
            type Args = ($($ty,)* RelayRequest,);
            type Out = Fut::Output;
        }

        #[allow(non_snake_case, unused_mut)]
        impl<F, Fut, S, Res, $($ty,)*> Handler<Relaying<($($ty,)* RelayRequest,)>, S> for F
        where
            F: FnOnce($($ty,)* RelayRequest) -> Fut + Clone + Send + Sync + 'static,
            Fut: Future<Output = Res> + Send + 'static,
            S: Send + Sync + 'static,
            Res: IntoResponse + RelayAnswer,
            $( $ty: FromRequestParts<S> + Send + 'static, )*
        {
            type Output = Res;

            // Read only of a `Public` answer, which no such handler has.
            const FILLED_BY_CORTEN: bool = false;

            fn call(self, req: Request, state: S) -> impl Future<Output = Response> + Send + 'static {
                async move {
                    let (mut parts, body) = req.into_parts();
                    $(
                        let $ty = match $ty::from_request_parts(&mut parts, &state).await {
                            Ok(value) => value,
                            Err(rejection) => return crate::cache::unshared(rejection.into_response()),
                        };
                    )*
                    drop(state);
                    let request = match RelayRequest::read(Request::from_parts(parts, body)).await {
                        Ok(read) => read,
                        Err(refused) => return crate::cache::unshared(refused),
                    };
                    let answer = self($($ty,)* request).await;
                    // Before it is made a response, which logs it as the app's failure.
                    if answer.error().is_some_and(came_of_the_limit) {
                        return crate::cache::unshared(over_limit().into_response());
                    }
                    answer.into_response()
                }
            }
        }

        impl<F, Fut, S, Res, $($ty,)*> crate::route::__private::RouteHandler<Relaying<($($ty,)* RelayRequest,)>, S> for F
        where
            F: FnOnce($($ty,)* RelayRequest) -> Fut + Clone + Send + Sync + 'static,
            Fut: Future<Output = Res> + Send + 'static,
            S: Clone + Send + Sync + 'static,
            Res: IntoResponse + RelayAnswer,
            $( $ty: FromRequestParts<S> + Send + 'static, )*
        {
            type Handler = F;
            #[inline(always)]
            fn into_handler(self) -> F {
                self
            }
        }
    };
}
relays!();
relays!(T1);
relays!(T1, T2);
relays!(T1, T2, T3);
relays!(T1, T2, T3, T4);
relays!(T1, T2, T3, T4, T5);
relays!(T1, T2, T3, T4, T5, T6);
relays!(T1, T2, T3, T4, T5, T6, T7);
relays!(T1, T2, T3, T4, T5, T6, T7, T8);
relays!(T1, T2, T3, T4, T5, T6, T7, T8, T9);
relays!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10);
relays!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11);
relays!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12);
relays!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13);
relays!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14);
relays!(T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15);
