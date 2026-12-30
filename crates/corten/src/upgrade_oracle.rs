//! Reference-only WebSocket and CONNECT adapters for hyper's connection.
use super::*;
pub(super) use hyper::upgrade::{OnUpgrade, Upgraded};
pub(super) use hyper_util::rt::TokioIo;

/// This request's offer on hyper's connection, which starts its work with hyper's upgrade.
#[derive(Clone)]
pub(super) struct HyperRequest(pub(super) Arc<Offer<HyperWork, Option<OnUpgrade>>>);

#[derive(Clone)]
pub(super) struct TunnelHyper(pub(super) HyperRequest);

/// [`Commit`] on hyper's connection.
#[derive(Clone)]
pub(super) struct HyperCommit(pub(super) HyperRequest, pub(super) Selection, pub(super) Subprotocol);

pub(super) type StartHyper = Box<dyn FnOnce(OnUpgrade, ServerStop) + Send>;
pub(super) type HyperWork = (OnUpgrade, StartHyper);

/// [`start`] on hyper's upgrade, once hyper has sent the head.
pub(super) fn start_hyper<F, Fut>(run: F) -> StartHyper
where
    F: FnOnce(Stream, Signal) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    Box::new(|on, stop| {
        tokio::spawn(async move {
            let Ok(upgraded) = on.await else { return };
            run(Stream(StreamIo::Hyper(TokioIo::new(upgraded))), Signal::handoff(stop)).await;
        });
    })
}

impl HyperRequest {
    /// [`Connect::tunnel`]'s claim: the endpoint admitted this offer, and nothing has claimed it.
    pub(super) fn claim<F, Fut>(&self, run: F) -> bool
    where
        F: FnOnce(Stream, Signal) -> Fut + Send + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let mut pending = self.0.pending.lock().expect("never poisoned");
        let Pending::Open(handle) = &mut *pending else { return false };
        let Some(on) = handle.take() else { return false };
        *pending = Pending::Work((on, start_hyper(run)));
        true
    }
}

/// The end of a request's offer on hyper's connection that the future handing hyper its answer
/// holds, as [`Offered`] is the own connection's. Dropped with that future, it drops the work
/// and hyper's upgrade handle the request registered unless a final 101 or CONNECT success
/// commits it, even if middleware kept the response's marker. A raw `OnUpgrade` stays on a
/// non-CONNECT request for an app that takes it, and is not checked here.
pub(crate) struct HyperOffer(HyperRequest);

impl HyperOffer {
    /// Only a request hyper keeps an upgrade for has one; for any other this is one look at
    /// extensions, which are empty.
    #[inline]
    pub(crate) fn for_request<B>(req: &mut http::Request<B>, tunnels: bool) -> Option<Self> {
        req.extensions().get::<OnUpgrade>()?;
        match *req.method() {
            Method::GET => Self::capture(req),
            Method::CONNECT => Self::capture_tunnel(req, tunnels),
            _ => None,
        }
    }

    #[cold]
    fn capture_tunnel<B>(req: &mut http::Request<B>, tunnels: bool) -> Option<Self> {
        // Hyper can hand off the socket on a closing refusal when it still holds the
        // request's upgrade. No layer or path route gets the unchecked handle for CONNECT.
        let on = req.extensions_mut().remove::<OnUpgrade>()?;
        if !tunnels || req.version() != Version::HTTP_11 || req.uri().authority().is_none() || req.uri().scheme().is_some() {
            return None;
        }
        let request = HyperRequest(Arc::new(Offer::tunnel(tunnel_framing(req.headers()), Some(on))));
        req.extensions_mut().insert(TunnelHyper(request.clone()));
        Some(Self(request))
    }

    /// Commit only the offer admitted by the endpoint for this wire request.
    fn commit_tunnel(&self, commit: Option<&TunnelCommit>, stop: ServerStop) -> bool {
        match (self.0 .0.close(), commit) {
            (Pending::Work((on, start)), Some(TunnelCommit(Registered::Hyper(request))))
                if Arc::ptr_eq(&self.0 .0, &request.0) =>
            {
                start(on, stop);
                true
            }
            _ => false,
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

/// At the final 101 on hyper's connection, as Corten's service hands it to hyper: the one place
/// the helper's work is started there. A 101 that carries this request's marker and still
/// selects what the helper selected starts it, waiting on hyper's upgrade, which yields the
/// socket once hyper has sent the 101, and goes without a body, `Content-Length` or
/// `Transfer-Encoding`, as on the own connection. One with a marker of either connection that does not
/// becomes an empty 500 that closes, as on the own connection. Only a 101 with no marker at all
/// (a raw hyper upgrade) is hyper's.
#[cold]
pub(crate) fn finish_hyper<B>(
    offer: Option<&HyperOffer>,
    res: &mut http::Response<B>,
    stop: ServerStop,
    empty: impl FnOnce(&mut B),
) where
    B: http_body::Body,
{
    let commit = res.extensions_mut().remove::<HyperCommit>();
    if commit.is_none() && res.extensions().get::<Commit>().is_none() {
        if let Some(access) = res.extensions_mut().remove::<crate::access::Deferred>() {
            access.write(res.status());
        }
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
            start(on, stop);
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
        access.write(res.status());
    }
}

/// Finish an HTTP/1.1 CONNECT at the wire, after every app layer. RFC 9931 section 8 requires
/// a refusal to close without interpreting any following bytes as another HTTP request.
#[cold]
pub(crate) fn finish_hyper_connect(
    offer: Option<&HyperOffer>,
    request_version: Version,
    res: &mut Response,
    stop: ServerStop,
) -> bool {
    let status = res.status();
    let switched = status.is_success() && offer.is_some_and(|offer| offer.commit_tunnel(res.body().tunnel_commit(), stop));
    let access = res.extensions_mut().remove::<crate::access::Deferred>();
    if switched {
        res.headers_mut().remove(header::CONTENT_LENGTH);
        res.headers_mut().remove(header::TRANSFER_ENCODING);
        *res.body_mut() = crate::body::Body::empty();
    } else {
        if status.is_success() || status == StatusCode::SWITCHING_PROTOCOLS {
            crate::upgrade::refuse_switch(res, StatusCode::NOT_IMPLEMENTED);
            *res.body_mut() = crate::body::Body::empty();
            if access.is_none() {
                tracing::warn!(target: "corten::h1", app_status = status.as_u16(), wire_status = 501u16, "CONNECT has no successful admitted tunnel on this connection");
            }
        }
        if request_version == Version::HTTP_10 {
            // HTTP/1.0 closes by default. Mark the answer as 1.0 too, so hyper cannot
            // append keep-alive on behalf of an HTTP/1.0 client that requested reuse.
            *res.version_mut() = Version::HTTP_10;
            res.headers_mut().remove(header::CONNECTION);
        } else {
            res.headers_mut().insert(header::CONNECTION, HeaderValue::from_static("close"));
        }
    }
    if let Some(access) = access {
        access.write(res.status());
    }
    switched
}
