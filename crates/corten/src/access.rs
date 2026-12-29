//! An opt-in event after the router has finished the response, not an app middleware.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use crate::h1::head::final_status;
use crate::http::{Method, Request};
use http::{Response, StatusCode};

pub(crate) struct Access {
    started: Instant,
    method: Method,
    path: String,
}

/// The event of an answer the HTTP connection can still replace (a `101`, a `2xx` to `CONNECT`),
/// in that answer's extensions. It is written once, whatever becomes of the answer: by the
/// connection, with the status it sends, or as its last copy drops, with the status the router
/// gave. The second is for an answer no connection of Corten's commits or refuses: a service
/// around the router replaced it or changed its status, another server has it, or its connection
/// failed before writing its head.
#[derive(Clone)]
pub(crate) struct Deferred(Arc<Held>);

struct Held {
    event: Mutex<Option<Event>>,
    status: StatusCode,
}

/// What the line needs but the status. It is written in the span the router answered in, as the
/// line of any other answer is: a span of a service around the router may not be entered where
/// the connection writes, or where a copy drops. Where the router answered in no span, the line
/// is in whichever span that place is in.
struct Event {
    access: Access,
    matched: Option<Arc<str>>,
    duration: Duration,
    span: tracing::Span,
}

impl Event {
    /// None of these answers has content, nor has what the connection sends in place of one.
    fn write(self, status: StatusCode) {
        let Event { access, matched, duration, span } = self;
        span.in_scope(|| access.line(matched, status, Some(0), duration));
    }
}

impl Deferred {
    pub(crate) fn write(self, status: StatusCode) {
        let event = self.0.event.lock().unwrap().take();
        if let Some(event) = event {
            event.write(status);
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Ok(Some(event)) = self.event.get_mut().map(Option::take) {
            event.write(self.status);
        }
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
    let wire_connect = req.method() == Method::CONNECT && req.extensions().get::<WireConnect>().is_some();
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
        // The connection sends no 101 but a committed switch, and no 2xx to CONNECT but an admitted
        // tunnel's. It writes the event of any other with the status it sends instead.
        let status = res.status();
        if status == StatusCode::SWITCHING_PROTOCOLS || wire_connect && status.is_success() {
            let duration = access.started.elapsed();
            let event = Mutex::new(Some(Event { access, matched, duration, span: tracing::Span::current() }));
            res.extensions_mut().insert(Deferred(Arc::new(Held { event, status })));
        } else {
            access.write(&res, matched);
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

    fn write(self, res: &Response<impl http_body::Body>, matched: Option<Arc<str>>) {
        let duration = self.started.elapsed();
        // HTTP has no content for these statuses, even if an app layer left a body on them; the
        // `500` sent in place of another `1xx` has none either, and a `2xx` to `CONNECT` opens a
        // tunnel instead of sending its body.
        let size = if res.status().is_informational()
            || matches!(res.status(), StatusCode::NO_CONTENT | StatusCode::NOT_MODIFIED)
            || (self.method == Method::CONNECT && res.status().is_success())
        {
            Some(0)
        } else {
            http_body::Body::size_hint(res.body()).exact().or_else(|| (self.method == Method::HEAD).then_some(0))
        };
        // Never a `101`, which waits for the connection ([`Deferred`]).
        self.line(matched, final_status(res.status(), true), size, duration);
    }

    /// The event itself. A size of `None` is a body whose length is not known.
    fn line(self, matched: Option<Arc<str>>, status: StatusCode, size: Option<u64>, duration: Duration) {
        let route = matched.as_deref();
        let status = status.as_u16();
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
        match size {
            Some(bytes) => line!(bytes),
            None => line!("stream"),
        }
    }
}
