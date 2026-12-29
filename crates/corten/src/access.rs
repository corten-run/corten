//! An opt-in event after the router has finished the response, not an app middleware.

use std::{
    sync::{Arc, Mutex},
    time::Instant,
};

use crate::h1::head::{final_status, OwnHttp10};
use crate::http::{Method, Request, Version};
use http::Response;

#[derive(Clone)]
pub(crate) struct Access {
    started: Instant,
    method: Method,
    path: String,
}

/// A response the HTTP connection can still replace. Taken before its head is written.
#[derive(Clone)]
pub(crate) struct Deferred(Access, Option<Arc<str>>);

impl Deferred {
    pub(crate) fn write(self, res: &Response<impl http_body::Body>) {
        self.0.write(res, self.1, true);
    }
}

/// A CONNECT parsed by either HTTP/1.1 connection can have its successful answer replaced.
#[derive(Clone)]
pub(crate) struct WireConnect;

/// Only apps with tower layers need a shared handoff: a layer can dispatch on another task
/// and replace the entire response, so neither a task-local nor response extensions suffice.
/// A layer that sends one request's clones to several routes leaves the last one matched.
#[derive(Clone, Default)]
pub(crate) struct Shared(Arc<Mutex<Option<Arc<str>>>>);

impl Shared {
    pub(crate) fn set(self, route: Option<Arc<str>>) {
        *self.0.lock().unwrap() = route;
    }

    fn take(&self) -> Option<Arc<str>> {
        self.0.lock().unwrap().take()
    }
}

/// The route's name is shared with the router's copy, not copied for each request.
pub(crate) fn answer(
    mut req: Request,
    shared: bool,
    matched: impl FnOnce(&Request) -> Option<Arc<str>>,
    next: impl FnOnce(Request) -> crate::router::RouterFuture,
) -> crate::router::Answering {
    // The check names the line's fields, so a subscriber that filters on one of them sees it.
    if !tracing::event_enabled!(
        target: "corten::access",
        tracing::Level::INFO,
        message,
        method,
        path,
        route,
        status,
        bytes,
        duration
    ) {
        let answering = next(req);
        return Box::pin(async move {
            let Ok(res) = answering.await;
            res
        });
    }
    let access = Access::start(&req);
    let sends_101 = req.version() != Version::HTTP_10 || req.extensions().get::<OwnHttp10>().is_none();
    let (native_offer, wire_connect) = if req.method() == Method::GET {
        (req.extensions().get::<crate::upgrade::Native>().is_some(), false)
    } else {
        (false, req.method() == Method::CONNECT && req.extensions().get::<WireConnect>().is_some())
    };
    let matched = matched(&req);
    let route = shared.then(|| {
        let route = Shared::default();
        req.extensions_mut().insert(route.clone());
        route
    });
    let answering = next(req);
    Box::pin(async move {
        let Ok(mut res) = answering.await;
        let matched = match route {
            Some(route) => route.take(),
            None => matched,
        };
        // The switch check writes deferred events, and sends no 101 but a committed switch. An
        // HTTP/1.0 101 goes straight to the encoder for its empty 500 even with a foreign marker,
        // unless CONNECT already decides the status. A bare 101 is deferred where a connection of
        // Corten's polls this; one a layer has answered on another task is logged as the app's,
        // and the connection's warning gives both statuses.
        let switching = res.status() == http::StatusCode::SWITCHING_PROTOCOLS;
        if (wire_connect && (switching || res.status().is_success()))
            || (switching && sends_101 && (native_offer || crate::upgrade::has_commit(&res) || crate::client::connected()))
        {
            res.extensions_mut().insert(Deferred(access, matched));
        } else {
            access.write(&res, matched, sends_101);
        }
        res
    })
}

/// The event of the request a route tool's call sends its route (`corten::agent::Tools::from_route`),
/// which reaches the route inside the access log, so no access line names it. A target of its own,
/// under the access log's, so counting `corten::access` events still counts client requests.
#[cfg(feature = "agent")]
pub(crate) struct ToolLine {
    access: Access,
    tool: &'static str,
    /// The route as written, where it answers: `None` where an API does in its place.
    route: Option<&'static str>,
}

/// A [`ToolLine`] whose request was sent, written as this drops: with the route's status, or with
/// none when the call ended first (the endpoint's own deadline, a client that left), since the
/// route may have done its work by then.
#[cfg(feature = "agent")]
struct Sent(ToolLine, Option<u16>);

#[cfg(feature = "agent")]
impl Drop for Sent {
    fn drop(&mut self) {
        let Sent(line, status) = self;
        let duration = line.access.started.elapsed();
        tracing::info!(
            target: "corten::access::tool",
            tool = line.tool,
            method = %line.access.method,
            path = line.access.path,
            route = line.route,
            status = *status,
            ?duration,
            "corten: tool call"
        );
    }
}

#[cfg(feature = "agent")]
impl ToolLine {
    /// `None` when no subscriber takes the event, by a check that names its fields as
    /// [`answer`]'s does.
    pub(crate) fn start(req: &Request, tool: &'static str, route: Option<&'static str>) -> Option<Self> {
        tracing::event_enabled!(
            target: "corten::access::tool",
            tracing::Level::INFO,
            message,
            tool,
            method,
            path,
            route,
            status,
            duration
        )
        .then(|| Self { access: Access::start(req), tool, route })
    }

    /// `answering`, the route's answer, with the event written once it is ready, or once it is
    /// dropped before that. It gives no size: this answer is read into the tool's result, not sent.
    pub(crate) fn around(self, answering: crate::router::Answering) -> crate::router::Answering {
        Box::pin(async move {
            // Made at the first poll, so a request never sent writes none.
            let mut sent = Sent(self, None);
            let res = answering.await;
            sent.1 = Some(res.status().as_u16());
            res
        })
    }
}

impl Access {
    pub(crate) fn start(req: &Request) -> Self {
        Self { started: Instant::now(), method: req.method().clone(), path: req.uri().path().to_owned() }
    }

    fn write(self, res: &Response<impl http_body::Body>, matched: Option<Arc<str>>, sends_101: bool) {
        let route = matched.as_deref();
        let duration = self.started.elapsed();
        let status = final_status(res.status(), sends_101).as_u16();
        macro_rules! line {
            ($bytes:expr) => {
                tracing::info!(
                    target: "corten::access",
                    method = %self.method,
                    path = self.path,
                    route,
                    status,
                    bytes = $bytes,
                    ?duration,
                    "corten: request"
                )
            };
        }
        // HTTP has no content for these statuses, even if an app layer left a body on them; the
        // `500` sent in place of another `1xx` has none either, and a `2xx` to `CONNECT` opens a
        // tunnel instead of sending its body.
        let size = if res.status().is_informational()
            || matches!(res.status(), http::StatusCode::NO_CONTENT | http::StatusCode::NOT_MODIFIED)
            || (self.method == Method::CONNECT && res.status().is_success())
        {
            Some(0)
        } else {
            http_body::Body::size_hint(res.body()).exact().or_else(|| (self.method == Method::HEAD).then_some(0))
        };
        match size {
            Some(bytes) => line!(bytes),
            None => line!("stream"),
        }
    }
}
