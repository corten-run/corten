# <a id="choice-state-derives"></a>**An app's shared state derives `Clone` and `FromRef`, two derives that each say one thing, not a state attribute that writes both.**

[Back to the design index](../design.md#choices)

`Clone` says the
state can be copied, which routing and a handler that takes the whole state both need:
`#[corten::routes(state = Shared)]` gives each route its own copy
(`Methods::with_state(.., state.clone())`, which takes an `S: Clone` because Corten's router
binds a copy of the state into each of a route's method slots, `router.rs`'s
`MethodSet::with_state`), and a handler's `State<Shared>` goes through `handler.rs`'s
`impl<T: Clone> FromRef<T> for T`. `FromRef` says each field can be taken alone:
it gives each field its own extractor (`State<Market>`), which clones that field and needs no
`Clone` of the containing type. The six examples with shared state route seven state types:
three derive both (watchlist's `Shared`, card-market's `ApiState` and listings-feed's
`Shared`) and four derive `Clone` alone, their handlers taking the whole state (card-market's
`Source` (the state of its pages), auction-room's `Auction`, deck-builder's `Builder` and
seller-desk's `Desk`). A test's state in watchlist's `account.rs` derives both too, but no
route takes it, so it is not counted. A `#[corten::state]` attribute would take one word off
each of the three that derive both (the `Clone` in `#[derive(Clone, FromRef)]`) and give
three of the other four (`Auction`, `Builder`, `Desk`) a choice between it and the derive
they write now; `Source`, an enum, could not take it, since `FromRef` is derived only for a
struct with named fields. That is a third way to write state, and a concept to learn that one
word a type does not earn (Values 5 and 6). The generated code would be the same. `FromRef`
deriving `Clone` itself is not chosen either: a type that writes its own `impl Clone` and
derives `FromRef` would get a second, conflicting impl (no routed state does both today, but
the shape is real: `corten_cluster::Cluster<S>`, routed as a state by
`#[corten::routes(state = Cluster<Items>)]` in its tests, writes its own `Clone` because its
fields are behind an `Arc` and `#[derive(Clone)]` would bound it on its parameter), and the
derive list would no longer say that the type is `Clone`. Not chosen: the attribute; an option
on `FromRef` (`#[from_ref(clone)]`), the same second spelling in another place
([#1045 Evaluate a state declaration that bundles Clone and FromRef](https://github.com/corten-run/corten/issues/1045)).

Stands on: reasoned (each route takes its own copy of the state, in `routes.rs`'s
`Methods::with_state(.., state.clone())`, Corten's router clones it again into each method
slot, `router.rs`'s `MethodSet::with_state`, and once more for each request, `router.rs`'s
`Handled::call`, since `handler.rs`'s `Handler::call` takes the state by value, all bounded
`S: Clone`; a handler takes the whole state through `handler.rs`'s
`impl<T: Clone> FromRef<T> for T`; both are Corten's own since axum left,
[Choice 25](025-axum-router.md), step 4, so `Clone` is Corten's decision, not a platform's;
an impl the derive wrote would conflict with a hand-written `Clone`; and the attribute saves
one word on three types while adding a way to write six of the seven, counts that move with
the examples); value (one way to do each thing and a small surface, Values 5 and 6).

Revisit when: a third mechanical impl is derived beside the pair on two or more of the
examples' routed state types, so an attribute would carry more than two derives' worth; or
Corten stops copying the state into each route (the routes macro) and into each method slot
and request (the router) (a handler given `&S` or one shared `Arc`, say), and `handler.rs`'s
`impl<T: Clone> FromRef<T> for T`, through which a handler takes the whole state, stops
requiring `Clone`, so state no longer needs `Clone`.

Last checked: 2026-11-10, the examples' state types, `from_ref.rs`, `routes.rs`,
`Methods::with_state` and `corten-cluster`'s tests, at `97a63a92` (then also axum 0.8.9 and
axum-core 0.5.6 from `Cargo.lock`, the platform premise this Choice no longer has);
2026-11-11, with axum gone, `router.rs`'s `MethodSet::with_state` and `Slot::bind` (one
clone per method slot) and `Handled::call` (one per request), `corten`'s `route.rs`'s
`Methods::with_state`, `handler.rs`'s `Handler::call` and `FromRef` blanket impl, each
bounded `Clone` or taking the state by value, and no crate under `crates/` depending on axum,
at `25acd6a7`.
