//! The request a relay passes on: [`RelayRequest`], the counterpart of [`crate::Relay`], and the
//! handler that takes one.

use std::{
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
    ClientIp, Relay,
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
///     let mut headers = request.headers;
///     // The old server reads the visitor's address and host here, and only this app writes them.
///     if let Some(client) = request.client {
///         headers.insert("x-forwarded-for", HeaderValue::try_from(client.to_string())?);
///     }
///     if let Some(host) = request.host {
///         headers.insert("x-forwarded-host", host);
///     }
///     headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
///     // `request.method`, `request.uri`, `headers` and `request.body` go to the app's HTTP client,
///     // and what it answers comes back as the relay.
///     let (status, headers, body) = (StatusCode::OK, HeaderMap::new(), Body::from("from the old server"));
///     Ok(Relay::new(status, headers, body))
/// }
/// # fn main() { let _ = App::new(url::router()).router(); }
/// ```
///
/// Never in `headers`:
///
/// 1. What was said to this connection: `Connection` and the headers it names, `Keep-Alive`,
///    `Proxy-Connection`, `Proxy-Authenticate`, `Proxy-Authorization`, `TE`, `Trailer`,
///    `Transfer-Encoding`, `Upgrade` and `Expect`.
/// 2. What a client can write about itself, and a server behind the app would believe: every
///    `X-Forwarded-*`, `Forwarded` and `X-Real-IP`, with `_` for `-` too, which some servers read as
///    the same name. The handler writes the ones that server reads, from `client` and `host`. An
///    app behind a proxy of its own loses that proxy's lines too: `client` is read from them
///    first, and the app knows its scheme from its settings. Any other name that server believes
///    (`X-Client-IP`, `True-Client-IP`) is the handler's to remove.
/// 3. `Host`: it is `host`. An HTTP client sends the server's own name unless the handler says
///    otherwise. A server that compares `Origin` with its host needs the visitor's.
/// 4. `Content-Length`: the body says its own length ([`http_body::Body::size_hint`], exact where
///    the client said one), so a body the handler changes never goes out with the old one. An
///    HTTP client given the body as an `http_body::Body` frames it from that.
///
/// `Cookie` and `Authorization` are in it: the server behind the route is the one that reads them.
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
/// place of its end, so the server behind the route never gets a cut body as a whole one, and the
/// handler answers what its HTTP client's failure becomes. Its trailers are not passed on.
///
/// **What Corten still does.** The route is held to every stage, as with any handler: a write from
/// another site is a 403 before it. A request without the deadline stage's signal is a 500.
#[non_exhaustive]
pub struct RelayRequest {
    /// The method, as sent.
    pub method: Method,
    /// The path and query as sent, not decoded. Never a host, also where the client sent a whole
    /// URL (a request through a proxy): that is `host`.
    pub uri: Uri,
    /// The host the request asked for, with its port, as the host check read it: the request
    /// line's where it names one, else the `Host` line. It is one of the app's names where the app
    /// lists them ([`Policy::host`](crate::security::Policy::host)). `None` where a request names
    /// none (HTTP/1.0).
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
                Err(refused) => refused.into_response(),
                Ok(_) => over_limit().into_response(),
            });
        } else if size.exact().is_some() {
            body
        } else {
            Body::new(Limited { body, left: Some(limit) })
        };
        Ok(RelayRequest { method, uri, host, client: client.map(|ClientIp(ip)| ip), headers, body })
    }
}

/// Takes out of `headers` what is for one connection alone, in a request or an answer: `Connection`
/// and what it names, and the headers that are so by their own definition (RFC 9110 7.6.1).
pub(crate) fn leave_out_the_connections(headers: &mut HeaderMap) {
    let named: Vec<String> = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty())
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
    leave_out_the_connections(headers);
    headers.remove("proxy-connection");
    for name in [header::EXPECT, header::HOST, header::CONTENT_LENGTH] {
        headers.remove(name);
    }
    let own: Vec<HeaderName> = headers.keys().filter(|name| says_who_asks(name.as_str())).cloned().collect();
    for name in own {
        headers.remove(name);
    }
}

/// Whether a proxy writes the header `name` to say who asked it, in either spelling: a server that
/// gives its app the headers as CGI variables reads `X_Forwarded_For` as `X-Forwarded-For`.
fn says_who_asks(name: &str) -> bool {
    let is = |of: &str| name.len() == of.len() && starts(name, of);
    starts(name, "x-forwarded-") || is("forwarded") || is("x-real-ip")
}

/// Whether `name` begins with `with`, a `_` in it read as a `-`.
fn starts(name: &str, with: &str) -> bool {
    name.len() >= with.len() && name.bytes().zip(with.bytes()).all(|(a, b)| a == b || (a == b'_' && b == b'-'))
}

fn over_limit() -> BodyRejection {
    BodyRejection::new(StatusCode::PAYLOAD_TOO_LARGE, "the request body is over the route's limit")
}

/// A body that did not say its length, up to `left` bytes more. Over that (`None`) every read is
/// an error, never the body's end.
struct Limited {
    body: Body,
    left: Option<usize>,
}

impl http_body::Body for Limited {
    type Data = Bytes;
    type Error = crate::body::BoxError;

    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        loop {
            let Some(left) = self.left else { return Poll::Ready(Some(Err(over_limit().into()))) };
            let frame = match std::task::ready!(Pin::new(&mut self.body).poll_frame(cx)) {
                Some(Ok(frame)) => frame,
                Some(Err(error)) => return Poll::Ready(Some(Err(error))),
                None => return Poll::Ready(None),
            };
            // Trailers are the client's word on headers this reader takes out: skipped.
            let Ok(piece) = frame.into_data() else { continue };
            self.left = left.checked_sub(piece.len());
            if self.left.is_some() {
                return Poll::Ready(Some(Ok(http_body::Frame::data(piece))));
            }
        }
    }

    fn size_hint(&self) -> http_body::SizeHint {
        let mut size = http_body::SizeHint::new();
        size.set_lower(self.body.size_hint().lower());
        size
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
pub trait RelayAnswer: sealed::Sealed {}
impl RelayAnswer for Relay {}
impl<E> RelayAnswer for Result<Relay, E> {}

mod sealed {
    pub trait Sealed {}
    impl Sealed for crate::Relay {}
    impl<E> Sealed for Result<crate::Relay, E> {}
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
                        Ok(request) => request,
                        Err(refused) => return crate::cache::unshared(refused),
                    };
                    self($($ty,)* request).await.into_response()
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
