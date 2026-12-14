//! A route's stack as one value: what [`App::router`](super::App::router) resolves once, when the
//! router is built, of everything the route's requests meet (docs/router-layers.md).
//!
//! A [`Stack`] holds the floor every route keeps and a slot for each layer of the fixed order
//! (docs/design.md#choice-fixed-stages), with what that layer resolved at startup, or nothing
//! where the route goes without the layer. The router runs a shape of it, chosen here and nowhere
//! else: [`Stack::lane`] for the stack with every slot empty (a route that says `unstaged`), and
//! [`Stack::staged`] for the stack that keeps every layer, with the read and write plans its slots
//! allow. No route keeps some layers and not others, so no shape between the two exists.
//!
//! The value is read when the router is built and not by a request. Each shape is a future of its
//! own over the steps it shares with the others (the host check, the same-origin check, the API's
//! JSON for a failure): a request that read a slot to find its steps would pay for the read on
//! every answer, and the lane's budget is about 53 instructions
//! (docs/design.md#choice-counted-or-measured), where one step or field more in it was counted at
//! 26 to 29 (`crate::route::Lane`).

use super::{At, Layer, PlannedRead, ReadPlans, Scope, Steps};
use crate::security::{Deferral, HostCheck, Lines, PolicyIndex, Wire, WirePolicies};
use std::sync::Arc;

/// What every route keeps, as far as it is resolved when the router is built. No slot holds it,
/// since no route goes without it.
pub(crate) struct Floor {
    /// The host check: the names the server answers to.
    pub(crate) hosts: HostCheck,
    /// Under an API's prefix, a failure is the API's JSON: how the API writes one, and whether the
    /// app runs under `corten dev`, where a 5xx's detail is shown.
    pub(crate) json: Option<(Option<crate::api::ErrorShape>, bool)>,
    /// The app's policy says [`crate::security::Policy::hsts`], so every answer carries
    /// `Strict-Transport-Security`, the floor's own refusals included.
    pub(crate) hsts: bool,
    /// The lines the floor gives an answer no security headers layer finishes
    /// ([`crate::route::HSTS_LINES`]), as one block of the router's: only under `hsts`, where
    /// Corten's own connection writes the app's answers with nothing between.
    pub(crate) block: Option<PolicyIndex>,
}

/// The deadline and signal layer: whether each connection keeps its request's deadline for
/// shutdown. The deadline and the body limit are its scope's.
struct Deadline {
    bounds: bool,
}

/// The middleware layer: the steps of the route's scope, which run after the app's own
/// ([`Steps::scope`]). It is typed by the app's tuple, since whether any step runs is the type's
/// to say where it can ([`Steps::has_middleware`]): an app whose tuple always has a step is then
/// compiled with no planned shape ([`Stack::plans`]).
pub(super) struct Middleware<'a, S: Steps>(S::Scope<'a>);

/// The error pages layer: under an API the floor's JSON for a failure, elsewhere the scope's page.
enum ErrorPages {
    Json,
    Page,
}

/// The security headers layer: its scope's lines, and where Corten's own connection writes the
/// app's answers with nothing between (`direct`), the block it writes in their place
/// ([`Deferral`]) when the lines compile to one.
struct SecurityHeaders<'a> {
    lines: &'a Lines,
    direct: bool,
    wire: Option<Deferral>,
}

/// The cache rule layer: whether the app counts writes against the answers it keeps
/// (`crate::kept::Answers::writing`), which only the stage future does.
struct CacheRule {
    /// Read for the write plan, which is JSON's alone.
    #[cfg(feature = "json")]
    counts_writes: bool,
}

/// The compression layer. Nothing of it is resolved for a scope alone: a planned read's `Vary`
/// line is made with its fields, from its media type ([`super::ReadFields`]).
struct Compression;

/// The allowed origins layer: whether the API names an origin.
struct AllowedOrigins {
    named: bool,
}

/// One route's stack (the module's documentation): the floor, then a slot a layer in the order
/// the layers run. `M` is what the middleware slot holds: [`Middleware`] over the app's tuple, or
/// for the stack that keeps no layer nothing a value can be.
pub(super) struct Stack<'a, M = std::convert::Infallible> {
    floor: Floor,
    deadline: Option<Deadline>,
    middleware: Option<M>,
    error_pages: Option<ErrorPages>,
    security_headers: Option<SecurityHeaders<'a>>,
    cache_rule: Option<CacheRule>,
    compression: Option<Compression>,
    allowed_origins: Option<AllowedOrigins>,
}

impl<M> Stack<'_, M> {
    /// How many of the seven layers the route keeps.
    fn kept(&self) -> usize {
        [
            self.deadline.is_some(),
            self.middleware.is_some(),
            self.error_pages.is_some(),
            self.security_headers.is_some(),
            self.cache_rule.is_some(),
            self.compression.is_some(),
            self.allowed_origins.is_some(),
        ]
        .into_iter()
        .filter(|kept| *kept)
        .count()
    }
}

impl Stack<'_> {
    /// The stack that keeps no layer, a route's that says `unstaged`: `floor` with every slot
    /// empty.
    pub(super) fn unstaged(floor: Floor) -> Self {
        Stack {
            floor,
            deadline: None,
            middleware: None,
            error_pages: None,
            security_headers: None,
            cache_rule: None,
            compression: None,
            allowed_origins: None,
        }
    }

    /// The shape of the stack with every slot empty: the floor alone around the route written
    /// `written` ([`crate::route::Lane`]).
    pub(super) fn lane(self, written: &'static str) -> Arc<dyn crate::router::Stages> {
        assert!(self.kept() == 0, "corten: the route {written:?} keeps a layer and has no lane");
        crate::route::lane(self.floor, written)
    }
}

impl<'a, S: Steps> Stack<'a, Middleware<'a, S>> {
    /// The stack that keeps every layer, each with what `scope` sets: the one place a layer's
    /// startup half is resolved for the routes of a scope. `direct`: Corten's own connection
    /// writes the app's answers with nothing between (no layer around the app, no access log,
    /// not `corten dev`), so a line resolved here may be written from its scope's block, which is
    /// added to `policies`.
    pub(super) fn of(layer: &'a Layer<S>, scope: &'a Scope, direct: bool, policies: &mut WirePolicies) -> Self {
        let mount = scope.mount.as_ref();
        let named = mount.is_some_and(|mount| !mount.origins().is_empty());
        let wire = match mount {
            _ if !direct => None,
            Some(_) if named => None,
            Some(_) => Wire::of(&scope.lines, policies).map(Deferral::Api),
            // A page scope's documents, not Corten's own routes, outside `corten dev`.
            None if !scope.own && !layer.shared.dev => {
                Wire::document(&layer.policy, &scope.csp, policies).map(Deferral::Document)
            }
            None => None,
        };
        Stack {
            floor: Floor {
                hosts: layer.policy.host_check(),
                json: mount.map(|mount| (mount.errors.clone(), layer.shared.dev)),
                hsts: layer.policy.sends_hsts(),
                block: None,
            },
            deadline: Some(Deadline { bounds: layer.bounds }),
            middleware: Some(Middleware(layer.steps.scope(scope))),
            error_pages: Some(if mount.is_some() { ErrorPages::Json } else { ErrorPages::Page }),
            security_headers: Some(SecurityHeaders { lines: &scope.lines, direct, wire }),
            cache_rule: Some(CacheRule {
                #[cfg(feature = "json")]
                counts_writes: layer.shared.kept.is_some(),
            }),
            compression: Some(Compression),
            allowed_origins: Some(AllowedOrigins { named }),
        }
    }

    /// The shape of the stack that keeps every layer: the app's stage future with `scope`'s
    /// settings (the scope this stack was resolved for), and the read and write plans a method
    /// of such a route may bind, where the slots allow them ([`Stack::plans`]).
    pub(super) fn staged(self, layer: &Arc<Layer<S>>, scope: &Arc<Scope>) -> (Arc<At<S, false>>, Option<ReadPlans>) {
        assert!(self.kept() == 7, "corten: a stack that keeps some layers and not others has no shape");
        let wire = self.security_headers.as_ref().and_then(|headers| headers.wire.clone());
        let plans = self.plans(layer, scope, wire.as_ref());
        (Arc::new(At { layer: layer.clone(), scope: Some(scope.clone()), wire }), plans)
    }

    /// The planned shapes: a buffered text or JSON read's and a buffered JSON write's, each the
    /// same layers with their startup halves alone left to run. A request's half of a layer must
    /// then be nothing: no middleware step, a failure that is the floor's JSON, the security and
    /// cache lines one fixed block that nothing after the handler reads or changes, and no origin
    /// an API allows. A write is planned only where the app counts none. `wire` is the stage
    /// future's block: a read the plan declines takes that future with the same scope.
    fn plans(&self, layer: &Arc<Layer<S>>, scope: &Arc<Scope>, wire: Option<&Deferral>) -> Option<ReadPlans> {
        // The middleware first, each way out a return of its own: where the tuple's type says a
        // step always runs, the compiler then builds no planned stage (`At<S, true>`) for the app.
        let Some(Middleware(steps)) = &self.middleware else {
            return None;
        };
        if S::has_middleware(steps) {
            return None;
        }
        let headers = self.security_headers.as_ref().filter(|headers| headers.direct)?;
        let fixed = matches!(self.error_pages, Some(ErrorPages::Json))
            && self.floor.json.as_ref().is_some_and(|(_, dev)| !dev)
            && self.allowed_origins.as_ref().is_some_and(|origins| !origins.named);
        if !fixed {
            return None;
        }
        let bounds = self.deadline.as_ref().is_some_and(|deadline| deadline.bounds);
        let plan = |content_type| PlannedRead::new(layer, scope, headers.lines, self.floor.hosts.clone(), bounds, content_type);
        #[cfg(feature = "json")]
        let json = plan(crate::api::JSON)?;
        Some(ReadPlans {
            #[cfg(feature = "json")]
            write: self.cache_rule.as_ref().is_some_and(|cache| !cache.counts_writes).then(|| {
                Arc::new(super::PlannedWrite {
                    read: json.clone(),
                    allowed: layer.policy.allowed_origins().into(),
                    hsts: self.floor.hsts,
                })
            }),
            #[cfg(feature = "json")]
            json,
            text: plan(crate::response::TEXT)?,
            stages: Arc::new(At::<S, true> { layer: layer.clone(), scope: Some(scope.clone()), wire: wire.cloned() }),
        })
    }
}
