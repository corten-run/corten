//! A route's stack as one value: what [`App::router`](super::App::router) resolves once, when the
//! router is built, of everything the route's requests meet (docs/router-layers.md).
//!
//! A [`Stack`] holds the floor every route keeps and a slot for each layer of the fixed order
//! (docs/design.md#choice-fixed-stages), with what that layer resolved at startup, or nothing
//! where the route goes without the layer. Every stack of one router starts from the same
//! [`Base`]. The shape the router runs for a stack is chosen here: [`Stack::lane`] for the stack
//! with every slot empty (a route that says `unstaged`), and [`Stack::staged`] for a stack that
//! keeps the middleware, security headers and cache rule layers, with the read and write plans its
//! slots allow. A route that names words (`without(..)`, [`crate::stage`]) empties the slots of
//! the deadline, error pages, compression or allowed origins layers, which the stage future then
//! skips: no route keeps some of the other three and not the rest, since none of them has a word.
//! In an app with no middleware of its own, an area or API that has some gets a stage future typed
//! by its first ([`Steps::around`]), which then needs no box of its own.
//! Which of a stack's shapes one route takes is still decided where its handler is bound (`staged` in `app.rs`, by the route's path,
//! and `crate::router::Endpoint::bind_read` and `bind_write`, by its handler's types).
//!
//! The value is read when the router is built. A request reads none of its slots, only its words:
//! the stage future reads them, a byte its stage value (`At`) holds (`Words::NONE` where the route
//! names none), where each stage a word can empty is, on every staged request. Each shape is a
//! future of its own over the steps it shares with the others (the host check, the same-origin
//! check, the API's JSON for a failure): a request that read a slot to find its steps would pay
//! for the read on every answer, and the lane's budget is about 53 instructions
//! (docs/design.md#choice-counted-or-measured), where one step or field more in it was counted at
//! 26 to 29 (`crate::route::Lane`).

use super::{At, Layer, PlannedRead, ReadPlans, Scope, Steps};
use crate::security::{Deferral, HostCheck, Lines, PolicyIndex, Wire, WirePolicies};
use std::sync::Arc;

/// What every stack of one router starts from, the same for each of its routes: the policy's part
/// of the floor, and how the router is served.
pub(super) struct Base {
    /// The host check: the names the server answers to.
    hosts: HostCheck,
    /// The policy says [`crate::security::Policy::hsts`].
    hsts: bool,
    /// The app runs under `corten dev`, where a 5xx's detail is shown.
    dev: bool,
    /// Corten's own connection writes the app's answers with nothing between: no layer around the
    /// app, no access log, not `corten dev`. Only then may a line resolved at startup be written
    /// from a block of the router's ([`WirePolicies`]) in place of the answer's header map.
    direct: bool,
    /// The floor's block ([`Floor::block`]), made for the first stack that needs it and shared by
    /// the rest.
    block: Option<PolicyIndex>,
}

impl Base {
    pub(super) fn new(hosts: HostCheck, hsts: bool, dev: bool, direct: bool) -> Self {
        Base { hosts, hsts, dev, direct, block: None }
    }

    /// The floor of a route under `mount`, the innermost API whose prefix holds it, or under none.
    /// `block` is the floor's own block, for a stack with no security headers layer to finish its
    /// answers.
    fn floor(&self, mount: Option<&crate::api::Mount>, block: Option<PolicyIndex>) -> Floor {
        Floor { hosts: self.hosts.clone(), json: mount.map(|mount| (mount.errors.clone(), self.dev)), hsts: self.hsts, block }
    }
}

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

/// The error pages layer: under an API the floor's JSON for a failure, with a 5xx's `detail`
/// shown under `corten dev`; elsewhere the scope's page.
enum ErrorPages {
    Json { detail: bool },
    Page,
}

/// The security headers layer: its scope's lines, and the block Corten's own connection writes in
/// their place ([`Deferral`]) where it writes the answers itself ([`Base::direct`]) and the lines
/// compile to one.
struct SecurityHeaders<'a> {
    lines: &'a Lines,
    wire: Option<Deferral>,
}

/// The cache rule layer. Nothing of it is resolved for a scope alone: its lines are among the
/// security headers layer's ([`SecurityHeaders::lines`]), and the count of writes against the
/// answers the app keeps is no layer's (`Stack::counts_writes`).
struct CacheRule;

/// The compression layer. Nothing of it is resolved for a scope alone: a planned read's `Vary`
/// line is made with its fields, from its media type ([`super::ReadFields`]).
struct Compression;

/// The allowed origins layer: whether the API names an origin, or allows any.
struct AllowedOrigins {
    named: bool,
}

/// What a stack that keeps its layers was resolved for: the app's layer and one of its scopes.
pub(super) struct For<'a, S: Steps> {
    layer: &'a Arc<Layer<S>>,
    scope: &'a Arc<Scope>,
}

/// One route's stack (the module's documentation): the floor and what is no layer's, then a slot
/// a layer in the order the layers run. `M` is what the middleware slot holds and `F` what the
/// stack was resolved for: [`Middleware`] and [`For`] over the app's tuple, or for the stack that
/// keeps no layer nothing.
pub(super) struct Stack<'a, M = std::convert::Infallible, F = ()> {
    of: F,
    /// The words its route names, which emptied their slots.
    without: crate::stage::Words,
    floor: Floor,
    /// [`Base::direct`]. It is the router's and no layer's, so a stack keeps it whatever it names.
    direct: bool,
    /// Whether a write on this stack is counted against the answers the app keeps
    /// (`crate::kept::Answers::writing`), which only the stage future does. No layer holds it and
    /// no word removes it (docs/router-layers.md, The floor). The stack that keeps no layer
    /// answers no write, so none of its is counted. Read for the write plans, JSON's and text's.
    counts_writes: bool,
    deadline: Option<Deadline>,
    middleware: Option<M>,
    error_pages: Option<ErrorPages>,
    security_headers: Option<SecurityHeaders<'a>>,
    cache_rule: Option<CacheRule>,
    compression: Option<Compression>,
    allowed_origins: Option<AllowedOrigins>,
}

impl<M, F> Stack<'_, M, F> {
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
    /// The stack that keeps no layer, a route's that says `unstaged`: the floor under `mount`
    /// (the innermost API whose prefix holds the route) with every slot empty. No security
    /// headers layer finishes its answers, so under `hsts` the floor's lines are its own block,
    /// added to `policies` for the first such stack and shared by the rest.
    pub(super) fn unstaged(base: &mut Base, mount: Option<&crate::api::Mount>, policies: &mut WirePolicies) -> Self {
        if base.direct && base.hsts && base.block.is_none() {
            base.block = Some(policies.lines(&crate::route::HSTS_LINES));
        }
        Stack {
            of: (),
            without: crate::stage::Words::NONE,
            floor: base.floor(mount, base.block),
            direct: base.direct,
            counts_writes: false,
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

impl<'a, S: Steps> Stack<'a, Middleware<'a, S>, For<'a, S>> {
    /// The stack that keeps every layer but those `without` names, each with what `scope` sets:
    /// the one place a layer's startup half is resolved for the routes of a scope. A named word
    /// empties its slot; the words a route may name in its scope are the macro's to hold
    /// (`error_pages` and `same_origin` outside an API, `allowed_origins` in one). Where Corten's
    /// own connection writes the answers ([`Base::direct`]), a line resolved here may be written
    /// from its scope's block, which is added to `policies`. The security headers layer finishes
    /// every answer of this stack, so its floor has no block of its own.
    pub(super) fn of(
        base: &Base,
        layer: &'a Arc<Layer<S>>,
        scope: &'a Arc<Scope>,
        policies: &mut WirePolicies,
        without: crate::stage::Words,
    ) -> Self {
        use crate::stage::Words;
        let mount = scope.mount.as_ref();
        // `Methods::__without` is public for the macro, which names each word only in its scope:
        // held here too, so a stack never empties a slot its scope does not have.
        assert!(
            !without.has(if mount.is_some() { Words::ERROR_PAGES | Words::SAME_ORIGIN } else { Words::ALLOWED_ORIGINS }),
            "corten: a route names a word its scope does not have: error_pages or same_origin in an API, or allowed_origins outside one"
        );
        let allowed_origins = (!without.has(Words::ALLOWED_ORIGINS))
            .then(|| AllowedOrigins { named: mount.is_some_and(|mount| !mount.origins().is_none()) });
        // The API's allowed origins add their lines per request, so its answers have no fixed
        // block; a route that goes without them has.
        let named = allowed_origins.as_ref().is_some_and(|origins| origins.named);
        let wire = match mount {
            _ if !base.direct => None,
            Some(_) if named => None,
            Some(_) => Wire::of(&scope.lines, policies).map(Deferral::Api),
            // A page scope's documents and its other answers that bring their type at most, not
            // Corten's own routes, outside `corten dev`.
            None if !scope.own && !base.dev => {
                let document = Wire::document(&layer.policy, &scope.csp, policies);
                Deferral::page(document, Wire::lines(&scope.lines, policies))
            }
            None => None,
        };
        Stack {
            of: For { layer, scope },
            without,
            floor: base.floor(mount, None),
            direct: base.direct,
            counts_writes: layer.shared.kept.is_some(),
            deadline: (!without.has(Words::DEADLINE)).then_some(Deadline { bounds: layer.bounds }),
            middleware: Some(Middleware(layer.steps.scope(scope))),
            error_pages: (!without.has(Words::ERROR_PAGES)).then_some(if mount.is_some() {
                ErrorPages::Json { detail: base.dev }
            } else {
                ErrorPages::Page
            }),
            security_headers: Some(SecurityHeaders { lines: &scope.lines, wire }),
            cache_rule: Some(CacheRule),
            compression: (!without.has(Words::COMPRESSION)).then_some(Compression),
            allowed_origins,
        }
    }

    /// The shape of a stack that keeps the layers no word names: the app's stage future with the
    /// settings of the scope this stack was resolved for, skipping the layers its slots leave
    /// empty, and the read and write plans a method of such a route may bind, where the slots
    /// allow them ([`Stack::plans`]).
    pub(super) fn staged(self) -> (Arc<dyn crate::router::Stages>, Option<ReadPlans>) {
        // The middleware, security headers and cache rule layers have no word, and each word
        // empties its own slot alone: the stage future skips what `without` names. `same_origin`
        // names no layer but a check of the floor's, so it empties none.
        let unnamed = [self.middleware.is_some(), self.security_headers.is_some(), self.cache_rule.is_some()];
        assert!(
            unnamed == [true; 3] && self.kept() == 7 - self.without.layers(),
            "corten: a stack keeps every layer its route does not name"
        );
        let (layer, scope) = (self.of.layer, self.of.scope);
        let wire = self.security_headers.as_ref().and_then(|headers| headers.wire.clone());
        let (layer, scope, without) = (layer.clone(), Some(scope.clone()), self.without);
        if without.has(crate::stage::Words::SAME_ORIGIN) {
            return (Arc::new(super::FromAnySite(Arc::new(At { layer, scope, wire, without }))), None);
        }
        let around = super::Around {
            shared: &layer.shared,
            bounds: layer.bounds,
            policy: &layer.policy,
            scopes: &layer.scopes,
            scope: self.of.scope,
            wire: wire.clone(),
            without,
        };
        // An area's or API's first middleware in the stages' own future, where the app has none.
        // Such a scope has no plan ([`Stack::plans`]).
        if let Some(stages) = S::around(around) {
            return (stages, None);
        }
        let plans = self.plans(wire.as_ref());
        (Arc::new(At::<S, false> { layer, scope, wire, without }), plans)
    }

    /// The planned shapes: a buffered text or JSON read's and write's, each the same layers with
    /// their startup halves alone left to run. A request's half of a layer must
    /// then be nothing: no middleware step, a failure that is the floor's JSON, the security and
    /// cache lines one fixed block that nothing after the handler reads or changes, and no origin
    /// an API allows, or a route that goes without them. A write is planned only where the app
    /// counts none, and it makes the floor's host and same-origin checks both: a route that goes
    /// without the second is no API's ([`Stack::of`]), so it has no plan ([`Stack::staged`]).
    /// The deadline and compression slots say what the plan does of each: a route without
    /// them has no deadline and no coding. `wire` is the stage future's block: a request the plan
    /// declines takes that future with the same scope and words.
    fn plans(&self, wire: Option<&Deferral>) -> Option<ReadPlans> {
        // The middleware first, each way out a return of its own: where the tuple's type says a
        // step always runs, the compiler then builds no planned stage (`At<S, true>`) for the app.
        let Some(Middleware(steps)) = &self.middleware else {
            return None;
        };
        if S::has_middleware(steps) {
            return None;
        }
        let headers = self.security_headers.as_ref().filter(|_| self.direct)?;
        let fixed = matches!(self.error_pages, Some(ErrorPages::Json { detail: false }))
            && self.allowed_origins.as_ref().is_none_or(|origins| !origins.named);
        if !fixed {
            return None;
        }
        let (layer, scope) = (self.of.layer, self.of.scope);
        let deadline = self.deadline.as_ref().map_or((false, false), |deadline| (true, deadline.bounds));
        let code = self.compression.is_some();
        let plan =
            |content_type| PlannedRead::new(layer, scope, headers.lines, self.floor.hosts.clone(), deadline, code, content_type);
        #[cfg(feature = "json")]
        let json = plan(crate::api::JSON)?;
        let text = plan(crate::response::TEXT)?;
        let write = |read: &Arc<PlannedRead>| {
            (!self.counts_writes).then(|| {
                Arc::new(super::PlannedWrite {
                    read: read.clone(),
                    allowed: layer.policy.allowed_origins().into(),
                    hsts: self.floor.hsts,
                })
            })
        };
        Some(ReadPlans {
            #[cfg(feature = "json")]
            write: write(&json),
            write_text: write(&text),
            #[cfg(feature = "json")]
            json,
            text,
            stages: Arc::new(At::<S, true> {
                layer: layer.clone(),
                scope: Some(scope.clone()),
                wire: wire.cloned(),
                without: self.without,
            }),
        })
    }
}
