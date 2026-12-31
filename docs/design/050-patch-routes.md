# <a id="choice-patch-routes"></a>**A route a part is read again from says `patches`, and its `get` handler's type says it answers a patch: `HtmlResult<Patches>`.**

[Back to the design index](../design.md#choices)

`ReadAgain::from` has the runtime fetch a route
with `corten: action` and apply the patch it answers; a page or a redirect there gives it
nothing to apply, so the part stops updating with an error in the console and no build or test
failing. A handler's result now carries what the runtime's read can get, as a second parameter
of `HtmlResponse` beside `For` ([Choice 27](027-caller-types.md)): `AnyAnswer` (a page, a
patch or a redirect, what `HtmlResult` is) or `Patches`, which only `action.patch`,
`action.patch_with_status`, `req.patch_or`, `req.patch_or_with`, `req.invalid` and
`req.invalid_with` make (the last four a patch in `Mode::Action` and their caller's page or
redirect otherwise, `patch_or_with` taking the patch's side as a closure too, so a part with a
read of its own runs it only for the read, [Choice 44](044-slow-part-link.md); the first two
require the borrowed builder from `req.action()`, which checks that effective mode,
[Choice 58](058-plain-request-patch.md)), since `HtmlResponse`'s
constructor is the crate's own. A route says `patches` in its routes module; the module checks
its `get` handler's result is `HtmlResult<Patches>` (or `Public<..>` or `NoStore<..>` of it),
at the handler's name, and only such a route is a `PatchRoute`, the one kind of route
`ReadAgain::from` takes. So a refactor that drops a `patch_or` fails the build. It is one
handler model: the same request APIs, `?` on any `corten::Error`, and a handler that both
redirects and patches (a write's) stays an `HtmlResult`; only the handler a part is read from
names `Patches`, and there a redirect or page goes on `patch_or`'s other side, for a browser
without JavaScript. The macro cannot read a handler's return type (it sees the handler's
name), and stable Rust cannot name that type where the macro writes the route's impl, so no
trait the route implements can follow its handler; a `const` there can, but only as a value,
which only an assertion after monomorphization can refuse (Not chosen, below). So the route
says `patches` and the macro checks it, as `rows = Level` is said and checked against
`FeedResponse<Level>`. The trait the macro implements for such a route,
`route::__private::AnswersPatch`, is public only because that impl is written in the app's
crate and must name it; it is hidden and not an API. A route given by
hand, a `#[derive(Route)]` struct, is never a `PatchRoute`: nothing ties its type to its
handler, so `ReadAgain::from` refuses it rather than trusting it. A `PatchRoute` mounted by
hand is held to its word as well, since `Area::route` and `Api::route` take a route type and
any handlers: each answer type says its kind (`Answer::Kind`, `AnyAnswer` or `Patches`, as
each says its `Rows`), `get(h)` carries `h`'s on the `Methods` it makes (`Methods<S, Patches>`;
every other method's, and handlers with no `get`, are `AnyAnswer`, the default), and the
routes macro tells `#[derive(Route)]` the route said `patches` (a hidden `Route::PATCHES`,
true), so those two, and the routes macro's own `Routes::__route`, refuse such a route with
any other `get`, or none. The kind is sealed, so an answer cannot claim it: `Answer::Kind` is
bounded by `KindOf<Self>`, which `AnyAnswer` is for every answer and `Patches` only for the
answers of a sealed trait, `PatchAnswer`, that holds `HtmlResponse<_, Patches>` and
`corten::Result`, `Public` and `NoStore` of one; those three forward their answer's kind
through `KindOf`'s hidden associated types, so the forwarding is proved for any answer they
hold, an `impl Answer` among them, and an app's own type that says `Patches`, or forwards
another answer's kind with `A::Kind`, does not compile (`compile_fail` doctests on
`Answer::Kind`). The routes module's check of its own `get` reads the same `Answer::Kind`
the mount reads, as a bound only `Patches` meets (a hidden `PatchKind`) with its wording at
the handler's name, so the two checks cannot disagree on what answers a patch. The shape to
write, and the one the message names, is `HtmlResult<Patches>`; as a compatibility detail, a
handler returning `impl Answer<.., Kind = Patches>` passes both checks too (a test in
[`tests/patches.rs`](../../crates/corten/src/tests/patches.rs)), but rustc warns on it (`opaque_hidden_inferred_bound`: the `impl` does not
prove `Kind`'s bound, which only the hidden type's impl can), which fails an app that denies
warnings. The mount's side of that can only be a `const`: stable Rust has no bound for
"a route that is not a `PatchRoute`", so it is an inline `const { assert!(..) }` beside the
path-shape assertions the same functions already make
([Limit 11](../design.md#limit-caller-types)), which the compiler evaluates only when it generates the
code that mounts the route: `cargo build`, and `cargo test` (or `cargo test --lib`) when
something it generates reaches the mount, a test, a doctest or a library's own public code,
with its message; not `cargo check`, clippy or rust-analyzer, which generate no code, nor a
`cargo test` that generates nothing reaching the mount: `cargo test --lib` when no unit
test reaches it, and `cargo test` when only a binary's `main` mounts the route (its test
build never generates `main`'s callees), which `corten check` covers by building every
target before its tests. Its error points into
Corten's `mounted_with`, naming the route there (`mounted_with::<url::Status, AnyAnswer>`),
not at the app's call: the note for a generic call names the call that instantiated the
function holding the `const`, and `Area::route` cannot hold it itself, since its `Methods` is
an `impl` argument it cannot name (an explicit type parameter would end `route::<R>(..)`);
`#[track_caller]` changes nothing at compile time. That costs every
answer type one associated type (an app's own says `type Kind = AnyAnswer;`), and `Methods`
a defaulted second parameter, which a `get` of a `Patches` handler, or of one that hides its
kind (`corten::Result<impl Answer<Inputs = AnyInputs>>`, which names it,
`Kind = AnyAnswer`, where a `Methods` is named), changes.

What still steps around it, each on purpose and none by mistake: implementing the hidden
`route::__private::AnswersPatch` for a route, which makes it a `PatchRoute` whose handler
nothing checked; calling the hidden `Methods::__patches`, which says any handlers answer a
patch; and a second route at the same path, a `#[derive(Route)]` struct or a `Route` written
by hand, mounted with a `get` that answers its page where the `patches` route's own module is
not mounted: `ReadAgain::from(url::Status)` reads the path, and the other route's handler
answers it; and a handler that writes `req.mode` (to `Mode::Document`, say) before
`patch_or`, `invalid` or `invalid_with`, which then answer the mode it wrote, the page or
a redirect, as they do for any `HtmlResult` handler (a test in [`tests/patches.rs`](../../crates/corten/src/tests/patches.rs)). Writing
`req.mode` is the app's explicit override, and it stays one: a mode those three read but
the handler cannot write would change what an ordinary `HtmlResult` handler that writes it
gets, and splitting them by kind would add a concept for a case few apps write. The derive's
hidden `__patches` word is not one: it only adds the mount check.

The cost to every app is that the
patch-making methods have one more type parameter, which a handler's return type fixes; a
closure handler whose result nothing fixes, or a call that names `For` with a turbofish,
names it too (`action.patch::<ForOne, AnyAnswer>`). A `data-patch` form takes any route, as
before: one whose handler answers its page gets that page swapped in, a working form that
sends and draws the whole page, and the [requests guide](../guide/requests-and-forms.md#request-modes)
says so. Not chosen: a debug build answering 500, or `dev.js` saying so on the page, when a
`ReadAgain::from` read gets a page, which finds the mistake only on a page someone opens under
`corten dev` and only while the read happens; a `patches` word with no type behind it, which
a refactor could leave standing on a handler that no longer patches; returning `Patches` from
every patch-making method, which every handler that redirects on one path and patches on
another would have to convert; requiring `patches` of a `data-patch` form's route, which
would refuse forms that work; and a `const PATCHES: bool = false` on `Answer` beside `PAGE`,
true for `HtmlResponse<ForOne, Patches>`, which the routes macro could copy onto every route
from its `get` handler with no word (a `const` in the route's impl calling a generic
`const fn` with `&handler`, as the `patches` check does) and `ReadAgain::from` could refuse
with an inline `const { assert!(R::PATCHES, ..) }`. That works on stable, but the assertion
fails only when the call is monomorphized: `cargo check` and rust-analyzer show nothing, only
`cargo build` (or a test) fails, and its message is the assertion's, with no
`on_unimplemented` wording at the route or the handler, where a trait bound fails where it is
written, in the editor. For a route mounted by hand the same assertion is taken, because no
bound can say it there; `ReadAgain::from`, where one can, keeps the bound. Also not chosen
for that mount: refusing a `PatchRoute` in `Area::route` and `Api::route` outright, which
leaves no way to mount one by hand with a handler that does answer a patch; a flag on
`Methods` checked when the app starts, a panic at run time where the assertion stops the
build; and `Methods` naming its `get` handler's whole answer type, which would change the
type of every `get(..)` an app names as `Methods` (`Answer::Kind` changes only a
`Patches` handler's and a hidden one's). And not chosen for the seal: `KindOf<Self>` without
the hidden associated types, each wrapper saying `type Kind = A::Kind` where
`A::Kind: KindOf<Self>`, which no bound proves for an `impl Answer` it holds, so
`corten::Result<impl Answer<Inputs = AnyInputs>>` would stop being an answer at all; and
leaving `Kind` open, which an app's own answer type could set to `Patches` and serve the
runtime's read a page.

Stands on: platform (a procedural macro gets the tokens of `#[route(..)]`, so `get = alerts`
and not `alerts`'s signature, and stable Rust has no way to name a function's return type in
an impl, `type_alias_impl_trait` being unstable, so no trait the route implements can follow
its handler without a word on the route; a `const` in the impl can follow it as a value, and
a `const { assert!(..) }` that reads it fails only after monomorphization, under
`cargo build` and not `cargo check`, with no `on_unimplemented` wording; stable Rust has
no negative bounds or specialization, so `Area::route` cannot refuse a `PatchRoute` with a
`Methods<_, AnyAnswer>` by a bound, and associated type defaults are unstable, so `Route`
cannot gain a type every `Route` written by hand would not have to name; the route's side of
that check is the hidden `const PATCHES`, which has a default); reasoned (`HtmlResponse::new` is `pub(crate)`, so an app cannot make a
`Patches` answer but through the methods that answer a patch to the runtime, and `Patches` is
a `KindOf` only of an answer of the sealed `PatchAnswer`, so no answer type of the app's own
can say it; the marker types
are zero-sized `PhantomData`, so the response and every method's work are what they were, and
the check is a `const` with nothing to run); measured (callgrind, release, instructions per
request through a route's `patch_or` in process, 1,200 requests less 200 over 1,000, with the
`#[ignore]` test `what_a_patch_or_request_costs` in [`tests/patches.rs`](../../crates/corten/src/tests/patches.rs), three
alternate runs of each build, the median and the range, on `0ff569c69` (before) and on
`811324247` (after, a handler returning `HtmlResult` and one returning
`HtmlResult<Patches>`): the patch (`Mode::Action`) 17,971.83 before (17,971.80 to
17,971.84), 17,972.76 after with `HtmlResult` (17,972.75 to 17,972.83) and 17,972.76 with
`HtmlResult<Patches>` (17,972.76 to 17,972.90), one more; the page (`Mode::Document`)
18,404.68 before (18,404.65 to 18,406.15), 18,389.72 after with `HtmlResult` (18,389.65 to
18,389.74) and 18,389.60 with `HtmlResult<Patches>` (18,388.02 to 18,389.69), 15 fewer; both
differences are in how the generic methods were inlined, not work added or removed, and the
two kinds cost the same); bet (the routes a part is read from are few and
declared in a routes module, so the one word and the one return type cost an app little, and
no app reads a part again from a route given by hand); value (mistakes fail at compile time,
Values 4).

Revisit when: Rust can name a function's return type where the macro writes the route's impl
(`type_alias_impl_trait` or return-type notation for functions stable), so the marker could
follow the handler without `patches`; or `cargo check` and rust-analyzer report an inline
`const` assertion that fails after monomorphization, and it can carry a diagnostic of the
crate's own, which would make the word-free `const PATCHES` as early and as clear as a bound,
and the mount check as early; or stable Rust gains negative bounds or specialization, so
`Area::route` and `Api::route` could refuse a `PatchRoute` with an `AnyAnswer` `get` by a
bound;
or an app needs `ReadAgain::from` on a route given by
hand; or a `data-patch` form whose handler lost its patch is reported as sending whole pages
unnoticed, which would make the form's route worth checking too.

Last checked: 2026-11-14, rustc 1.99.1 and 1.88 (`rust-version`), `type_alias_impl_trait`
still unstable, and the `compile_fail` doctests on `ReadAgain::from`, `Patches`,
`Public::new` and `corten::routes` with the messages `tests/handler_message.rs` holds, on
`811324247` (merged with main at `0ff569c69`), first written on `d1cb28f9`; 2026-11-14, a
`patches` route mounted by hand (`Area::route`) with a `get` that answers its page refused
when the app builds (the `compile_fail,E0080` doctest on `Methods`) and with one that answers
`HtmlResult<Patches>` serving the patch
(`a_route_that_says_patches_mounted_by_hand_with_a_patch_handler_answers_a_patch`), and a
handler returning `corten::Result<impl Answer<Inputs = AnyInputs>>` building once its patch
names `::<ForOne, AnyAnswer>` (the doctest on `AnyAnswer`; `Kind = AnyAnswer` on the `impl`
still leaves it E0283), on `a2351ef92` merged with main at `de46e974`; 2026-11-14, an answer
type of an app's own that says `type Kind = Patches;`, or forwards `A::Kind`, refused (the
`compile_fail,E0277` doctests on `Answer::Kind`), `HtmlResult<Patches>` and `Public` and
`NoStore` of it still `Patches` (the `Public::new` and `Methods` doctests), a `get` of
`corten::Result<impl Answer<Inputs = AnyInputs, Kind = AnyAnswer>>` named as `Methods` (the
doctest on `AnyAnswer`), a post-only mount refused with the mount's message
(`tests/handler_message.rs`), and, in a scratch crate with the same assertion, a mount only
`main` reaches passing `cargo test` and failing `cargo build --bins`, on `75d031c24`;
2026-11-14, a handler returning `impl Answer<.., Kind = Patches>` taken by its routes module
and by a mount, and its patch served
(`an_opaque_patch_answer_is_the_get_of_a_patches_route_in_its_module_and_mounted_by_hand`),
an app's own answer that holds a patch refused as such a route's `get` (the
`compile_fail,E0277` doctest on `PatchRoute`), the routes module's message still at the
handler's name (`tests/handler_message.rs`), on `89e355062`; 2026-11-16, with Corten itself,
a `patches` route only a binary's `main` mounts with a `get` that answers a page passing
clippy, `cargo test` and `cargo check --bins` and refused with E0080 by `cargo build --bins`
and `cargo build --all-targets`, the same mount only an example's `main` reaches refused by
`cargo test`, and one only a bench's own `main` (`harness = false`) reaches passing `cargo test`
and refused by `cargo build --all-targets`, on `30bed57ed`.
