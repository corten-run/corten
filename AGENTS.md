# Working on Corten

Read `README.md`, the guide in `docs/guide/` for the area you are changing, `docs/design.md`
(Choice index, rules, limits), the relevant Choices in `docs/design/` and `docs/architecture.md`
(surfaces) before changing anything. Keep the framework small: a change that adds a dependency or a new concept needs a
reason that a smaller change cannot meet.

## Values

Every change follows the values in `README.md` (Values), and when two conflict, the order given
there decides. A change is reviewed against them before it is done (below). A header, wire
format or file format of Corten's own where a standard exists needs a Choice in
`docs/design/` saying why ([Rule 10](docs/design.md#rule-standard-formats)). Add a Choice as
`docs/design/NNN-short-name.md` and [index it](docs/design.md#choices). A Choice ends with
what it stands on, when to revisit it and when its evidence was last checked (`docs/design.md`,
Choices); a change that makes a Revisit-when condition true, or takes away a premise, reopens that
Choice in the same pull request.

## Where things go

1. Wire format and client-side feed logic: `crates/corten-protocol`. No async or web
   dependencies there; it must build for native and agent clients.
2. Server feed (replay, live streams, followers): `crates/corten-feed`.
3. Pages, request modes, patches, handlers, the runtime, `App` defaults: `crates/corten`.
   Put new crate-level `corten` tests in the area's file under `crates/corten/src/tests/`.
   Markup is `html!` and `#[component]`, links are `#[derive(Route)]` structs, behavior is a
   `#[component(js)]` (plain `export function`s with JSDoc in the script next to it, called from
   its markup: `let save = refs();`, `ref={save}`, `on:click={js::enable(save)}`) and text is
   `messages!` (`crates/corten-macros`, no dependencies: keep it on `proc_macro` alone). Never
   write a URL, `data-ref`, `data-on`, `data-scope` or message key as a string in a view, and give
   an element a patch replaces or removes a `#[derive(Id)]` id.
   Behavior has one pattern, a function the markup calls; do not add built-in client behaviors
   or a second component model. Cleanup is the `signal` keyword alone (an `AbortSignal`): runtime APIs that start lasting work take
   `{ signal }` and return nothing, and nothing hands back a stop function. On the server, work
   that outlives the handler's future takes `corten::Signal`.
   Styles are a CSS file per component (`#[component(css)]`, scoped at compile time, `class={Name}`)
   and tokens from `tokens!`; never write one of a component's classes as a string, and keep
   inline `style=` out (the CSP blocks it).
   A compile-time guarantee gets a `compile_fail` doctest next to the feature. A change to what
   `html!` generates measures the item page's `render_cost` before and after (below), so
   rendering does not get slower unnoticed.
4. The `corten` command: `crates/corten-cli`, standard library only. `template/` is the app
   `corten new` writes; it must pass `corten check` with rustfmt's default settings.
   `corten fmt` lays out `html!` bodies and only ever changes whitespace (it compares tokens
   before writing); run it on `crates examples bench` after editing markup.
5. Edit the runtime in `crates/corten/js/corten.js` and `view.js` (`dev.js`, the checks only
   `corten dev` serves, is embedded as written); the crate embeds their minified builds in
   `js/dist/`, which only `npm run build:js` writes, with the runtime's size in the README and each
   module size a guide gives after a module's name, as `(3,005 bytes, 1,492 gzipped)`
   (`npm run check` fails when any of them is stale). The `data-on` format is written by
   `crates/corten/src/script.rs` and read by `crates/corten/js/on.js`; a change to it updates
   `crates/corten/src/script/wire.json`, which both sides are tested against (`cargo test` and
   `npm run check`).
6. Every behavior the runtime has is covered by `scripts/smoke.mjs` against `examples/watchlist`
   (live reload under `corten dev` by `scripts/smoke-dev.mjs`), and production modules (security, assets, PWA, head tags, compression) by
   `examples/card-market/smoke.mjs`. Add the check with the behavior.
7. Types across seams: never hand-write a type the server already defines. Handler calls are
   checked against each handler's JSDoc when the crate compiles; feed rows and typed events
   (`#[event]`) against the declarations `corten::types` generates (`examples/*/types/app.d.ts`,
   rewritten by the `script_types_match_the_server` test); a typing guarantee gets an
   `@ts-expect-error` line in `scripts/checks/typecheck-fixture.js` or a `compile_fail` doctest.
8. Widgets the browser lacks go in `crates/corten-ui`: headless `#[component(js)]`s (no CSS; parts are
   styled by role and ARIA state), labels from the app, links as typed routes (`&dyn Href`), working as
   plain HTML before the script loads. Add one only when an app needs it and the platform has no
   element for it; remove it when the platform does. Each is tested in a browser by
   `examples/ui-gallery/smoke.mjs`.
9. `bench/` is not part of the workspace. Its apps are built only by `bench/fullstack` scripts.

## Before you report done

1. Follow [Checks](CONTRIBUTING.md#checks): reproduce the bug when feasible, run focused checks
   locally, and cover applicable checks that hosted CI does not run. Link passing hosted checks
   for the current candidate instead of repeating them locally. Remove local test containers.
2. Measure a change to rendering, the runtime or the request path with the number that can see
   it, as [CONTRIBUTING.md](CONTRIBUTING.md#pull-requests) (item 2) describes. Before a change
   made for speed, read [Experiments not taken](docs/experiments.md): the idea may have been
   measured already. Add a row there when you drop one.
3. Update the guide that describes a changed behavior. Add a short, linked app-author note in
   `changelog.d/` following the [pull request rules](CONTRIBUTING.md#pull-requests), not a line
   under Unreleased in `CHANGELOG.md`.
4. Have the change reviewed as [CONTRIBUTING.md](CONTRIBUTING.md#review) describes: start a new
   agent that did not write it, and give it the diff, `README.md` (Values), `docs/design.md`,
   the relevant Choices in `docs/design/` and
   CONTRIBUTING.md (Review), not your reasoning or summary. Fix each finding or say why it
   stands, and review again after a fix that changes behavior.
5. Report the checks, the measurements, and each finding with what you did about it, in the
   pull request description and to whoever asked for the change. A pull request merges only
   after its review.
