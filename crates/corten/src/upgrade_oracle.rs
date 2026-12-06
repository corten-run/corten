//! Test-only adapter for hyper protocol switches. The native server never links this module.
use super::*;
use hyper::upgrade::OnUpgrade;
use hyper_util::rt::TokioIo;
pub(super) enum On {
    Hyper(HyperRequest, OnUpgrade),
    Native(Native),
}

impl On {
    pub(super) fn wire_key(&self) -> Option<&WebSocketKey> {
        match self {
            Self::Hyper(request, _) => request.0.websocket_key.as_ref(),
            Self::Native(native) => native.wire_key(),
        }
    }
}

impl On {
    pub(super) fn take(parts: &mut Parts) -> Option<Self> {
        let on = parts.extensions.remove::<Native>().map(On::Native);

        let on = on.or_else(|| {
            let request = parts.extensions.remove::<HyperRequest>()?;
            Some(On::Hyper(request, parts.extensions.remove::<OnUpgrade>()?))
        });
        on
    }
    pub(super) fn register<F, Fut>(self, run: F) -> Option<Registered>
    where
        F: FnOnce(Stream, Signal) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        match self {
            On::Hyper(request, on) => {
                let start: StartHyper = Box::new(|on| {
                    tokio::spawn(async move {
                        let Ok(upgraded) = on.await else { return };
                        work(Stream(Box::new(TokioIo::new(upgraded))), run).await;
                    });
                });
                request.0.register((on, start)).then_some(Registered::Hyper(request))
            }
            Self::Native(native) => native.register(run).map(Registered::Native),
        }
    }
}
/// This request's offer on hyper's connection, which starts its work with hyper's upgrade.
#[derive(Clone)]

pub(super) struct HyperRequest(Arc<Offer<HyperWork>>);

/// The offer a [`Switch`] registered its work with.
pub(super) enum Registered {
    Native(Native),

    Hyper(HyperRequest),
}

impl Registered {
    pub(super) fn mark(self, res: &mut Response, selected: Selection, subprotocol: Subprotocol) {
        match self {
            Registered::Native(native) => {
                native.mark(res, selected, subprotocol);
            }

            Registered::Hyper(request) => {
                res.extensions_mut().insert(HyperCommit(request, selected, subprotocol));
            }
        }
    }
}
/// [`Commit`] on hyper's connection.
#[derive(Clone)]

struct HyperCommit(HyperRequest, Selection, Subprotocol);

type StartHyper = Box<dyn FnOnce(OnUpgrade) + Send>;

type HyperWork = (OnUpgrade, StartHyper);

/// The end of a request's offer on hyper's connection that the future handing hyper its answer
/// holds, as [`Offered`] is the own connection's. Dropped with that future, it drops the work
/// and hyper's upgrade handle the request registered unless the final 101 started them, even
/// if middleware kept the response's marker. A raw `OnUpgrade` stays on the request for an app
/// that takes it, and is not checked here.

pub(crate) struct HyperOffer(HyperRequest);

impl HyperOffer {
    /// Only a request hyper keeps an upgrade for has one; for any other this is one look at
    /// extensions, which are empty.
    #[inline]
    pub(crate) fn for_request<B>(req: &mut http::Request<B>) -> Option<Self> {
        if req.extensions().get::<OnUpgrade>().is_some() && req.method() == Method::GET {
            Self::capture(req)
        } else {
            None
        }
    }

    /// hyper keeps an upgrade for an HTTP/1.1 request with an `Upgrade` line whatever its
    /// `Connection` says; the request offers a switch, as on the own connection
    /// ([`Offered::from_upgrade`]), only if the `Connection` it came with names `upgrade`.
    #[cold]
    fn capture<B>(req: &mut http::Request<B>) -> Option<Self> {
        if !connection_upgrades(req.headers()) {
            return None;
        }
        let request = HyperRequest(Arc::new(Offer::new(req.headers())));
        req.extensions_mut().insert(request.clone());
        Some(Self(request))
    }
}

impl Drop for HyperOffer {
    fn drop(&mut self) {
        drop(self.0 .0.close());
    }
}

pub(super) fn has_commit<B>(res: &http::Response<B>) -> bool {
    res.extensions().get::<HyperCommit>().is_some()
}
/// At the final 101 on hyper's connection, as Corten's service hands it to hyper: the one place
/// the helper's work is started there. A 101 that carries this request's marker and still
/// selects what the helper selected starts it, waiting on hyper's upgrade, which yields the
/// socket once hyper has sent the 101, and goes without a body, `Content-Length` or
/// `Transfer-Encoding`, as on the own connection. One with a marker of either connection that does not
/// becomes an empty 500 that closes, as on the own connection. Only a 101 with no marker at all
/// (a raw hyper upgrade) is hyper's.
#[cold]

pub(crate) fn finish_hyper<B>(offer: Option<&HyperOffer>, res: &mut http::Response<B>, empty: impl FnOnce(&mut B))
where
    B: http_body::Body,
{
    let commit = res.extensions_mut().remove::<HyperCommit>();
    if commit.is_none() && res.extensions().get::<Commit>().is_none() {
        return;
    }
    let access = res.extensions_mut().remove::<crate::access::Deferred>();
    let work = commit.and_then(|HyperCommit(request, selected, subprotocol)| {
        offer.filter(|offer| Arc::ptr_eq(&offer.0 .0, &request.0) && request.0.accepts(res, &selected, &subprotocol))
    });
    if let Some(offer) = work {
        // A 101 has no content (RFC 9110 15.2.2): a body and framing lines a layer gave it are not
        // sent, as on the own connection, where hyper would write the length it was given.
        let headers = res.headers_mut();
        headers.remove(header::CONTENT_LENGTH);
        headers.remove(header::TRANSFER_ENCODING);
        empty(res.body_mut());
        if let Pending::Work((on, start)) = offer.0 .0.close() {
            start(on);
        }
    } else {
        let headers =
            [(header::CACHE_CONTROL, crate::cache::PRIVATE_NO_STORE), (header::CONNECTION, HeaderValue::from_static("close"))];
        let (parts, _) = crate::cache::unshared((StatusCode::INTERNAL_SERVER_ERROR, headers).into_response()).into_parts();
        *res.headers_mut() = parts.headers;
        *res.extensions_mut() = parts.extensions;
        *res.status_mut() = parts.status;
        *res.version_mut() = parts.version;
        empty(res.body_mut());
        if access.is_none() {
            tracing::warn!(target: "corten::h1", app_status = 101u16, wire_status = 500u16, "a 101 did not carry a valid switch for its current request");
        }
    }
    if let Some(access) = access {
        access.write(res);
    }
}
