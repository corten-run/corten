<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/corten-weathering-lockup-light.svg">
    <img src="docs/brand/corten-weathering-lockup.svg" alt="Corten" width="420">
  </picture>
</h1>

**Fast web apps: Rust on the server, plain JavaScript in the browser, and each doing the work it is fastest at.**

[![CI](https://github.com/corten-run/corten/actions/workflows/ci.yml/badge.svg)](https://github.com/corten-run/corten/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/corten-run.svg)](https://crates.io/crates/corten-run)
[![docs.rs](https://docs.rs/corten-run/badge.svg)](https://docs.rs/corten-run)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-orange.svg)](Cargo.toml)

[Getting started](docs/guide/getting-started.md) |
[Guides](#documentation) |
[Examples](#examples) |
[API docs](https://docs.rs/corten-run) |
[Performance](#performance) |
[Changelog](CHANGELOG.md)

Corten is a Rust web framework for apps where speed at the user's end matters. The server
renders every page as finished HTML with `html!`, a JSX-like macro. In the browser, plain
JavaScript next to each component does what the page can do with the data it already has, with
no request. When the server is needed, a small runtime swaps pages and patches part of one, and
live data streams in over server-sent events. One handler answers the browser, native apps and
AI agents.

It is for teams that want Rust on the server and the platform's own HTML and JavaScript in the
browser, with the seams between them checked by the compiler.
[When to use it](#when-to-use-it) says what it fits and where it does not.
[corten.run](https://corten.run) is a page built with Corten that demonstrates it.

## Status

Corten is 0.9: usable and tested, on Rust 1.89 or later, and built for
[Chase Sets](https://chasesets.com). It is pre-1.0: the API will change before 1.0, and any minor
version may break it; [CHANGELOG.md](CHANGELOG.md) lists what changed. Security fixes go to the
newest release ([SECURITY.md](SECURITY.md)).

A release publishes every crate at one version on crates.io and attaches a prebuilt `corten` for
Linux, macOS and Windows to the [GitHub release](https://github.com/corten-run/corten/releases).
The framework's package is `corten-run` (`corten` on crates.io is someone else's) and its library
is `corten`, so an app depends on `corten = { package = "corten-run", version = ".." }`
(`corten new` writes it) and its code writes `use corten::...`.

`corten::serve` speaks HTTP/1.1, so an app with live streams goes behind a proxy or CDN that
serves browsers HTTP/2 or HTTP/3 ([Deploying](docs/guide/deploy.md)).

## Requirements

1. **Rust 1.89 or later**, the workspace's `rust-version`, which CI checks the workspace with
   ([MSRV policy](docs/design/051-msrv.md)).
2. **A C compiler** for the starter app, whose `compress` feature builds `zstd-sys`. Change it to
   `compress-rust` to build without one, with Brotli and gzip but no zstd
   ([Response compression](docs/guide/deploy.md#response-compression)).
3. **Node.js and TypeScript 6.0 or later** for `corten check`, which type-checks the app's scripts
   with `tsc`; `corten stub` needs Node.js too. `corten dev`, `corten build` and the built app
   need neither: an app has no JavaScript build step.
4. **Platforms.** The prebuilt `corten` command is released for Linux (x86-64, Arm64), macOS
   (Intel, Apple silicon) and Windows (x86-64); `cargo install` builds it from source. CI runs
   on Linux and compiles the framework for Windows and macOS. `corten build --profile-from` (a
   profile-guided build) needs a Unix system.
5. **Browsers.** The runtime and `corten-ui` are tested in Chromium, Firefox and WebKit. Pages swap
   without a full load where the browser has the Navigation API (Chrome, Edge, Firefox 147+,
   Safari 26.2+); elsewhere each link is a full page load, and forms, patches, handlers and the
   buttons that open a dialog still work ([design Limit 1](docs/design.md#limit-navigation-api)).

## Quick start

```sh
cargo install corten-cli    # or cargo binstall corten-cli, for the prebuilt binary
npm install --global typescript    # needs Node.js; corten check needs TypeScript 6.0 or later
corten new my-app
cd my-app
corten dev    # serves http://localhost:3000 and reloads on save
```

Open <http://localhost:3000>, then edit `src/views.rs` and save: `corten dev` rebuilds the app and
the page reloads. `corten new` wrote a working app: a page, a form that patches part of the page,
a component with a script, tests and a Dockerfile. Then:

```sh
corten check    # format, lint, build, tests, then type-check the scripts
corten build    # release binary in target/release
```

[Getting started](docs/guide/getting-started.md) walks through the app and every `corten`
command. `cargo binstall` checks the prebuilt binary's download only by HTTPS; to check it
against its build, use [Verify a prebuilt binary](docs/guide/getting-started.md#verify-a-prebuilt-binary)
(GitHub artifact attestations and `SHA256SUMS`;
[design Choice 49](docs/design/049-release-verification.md)).

Then [Start here](docs/start/README.md): short pages that each build one small app, such as a
form, a sign-in, a JSON API or a live page.

## Example

A form posts a name. With JavaScript, `greet` sends only the greeting and leaves the form
untouched. Without JavaScript, the same handler returns the whole page. This block is compiled
as a doctest, so it stays in step with the API. It is the smallest example that shows Corten's
progressive enhancement model; the full API is in the guides.

For a production-shaped tour, run [`watchlist`](examples/watchlist), then
[`card-market`](examples/card-market) to see live data, typed browser behavior, security
defaults, localization and JSON routes in a complete app.

The route table comes first: it gives the page a typed address and names the handler for each
request method. The app entry point follows, then the handlers and the view they share.

```rust,no_run,edition2024
use corten::prelude::*;

#[corten::routes]
mod url {
    #[route("/", get = home, post = greet)]
    pub struct Home;
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let app = App::new(url::router());
    corten::serve(app).await
}

async fn home(req: Req) -> HtmlResult {
    req.page(home_page(&req, ""))
}

async fn greet(req: Req, Form(form): Form<GreetForm>) -> HtmlResult {
    let name = form.name.as_str();
    req.patch_or(Greeting { name }, || async { req.page(home_page(&req, name)) }).await
}

#[derive(Fields)]
struct GreetForm {
    name: String,
}

fn home_page(req: &Req, name: &str) -> impl Document {
    let f = GreetForm::FIELDS;
    html! {
        <!DOCTYPE html>
        <html lang={req.lang()}>
            <head><title>"Welcome"</title><Corten /></head>
            <body><main>
                <h1>"Welcome"</h1>
                <form method="post" action={url::Home} data-patch>
                    <label>"Your name" <input name={f.name} value={name} required></label>
                    <button>"Greet me"</button>
                </form>
                <p aria-live="polite"><Greeting name={name} /></p>
            </main></body>
        </html>
    }
}

#[derive(Id)]
struct GreetingId;

#[component]
fn Greeting(name: &str) -> impl Patch {
    html! {
        <span id={GreetingId}>
            if !name.is_empty() {
                "Hello, " {name} "!"
            }
        </span>
    }
}
```

The page and the patch use the same `Greeting` component. Its id tells the browser which
element to replace. For a form that always returns a page instead, see
[the whole app in one file](docs/guide/getting-started.md#a-whole-app-in-one-file).

A misspelled route, field, prop or id does not compile, and neither does a route without a
handler, a patch with a top-level element the browser would drop (one without an id), or a
document without its `<title>`, `<Corten />` (where the runtime and the page's scripts go) or
`<main>`. Behavior lives in a script next to the component: plain functions the markup calls
with the elements they use.

### Plain JavaScript at the seam

The server-rendered page can also call a plain JavaScript function. Corten checks the export,
the ref's element type and the JSDoc parameter when the crate compiles; there is no hydration
step or client component runtime to learn.

```rust,ignore
// src/click_counter.rs
#[component(js)]
pub fn ClickCounter() -> impl Render {
    let total = refs();
    html! {
        // A click calls count() in click_counter.js with the <output>.
        <button type="button" on:click={js::count(total)}>
            "Clicks: "
            <output ref={total}>"0"</output>
        </button>
    }
}
```

```js
// src/click_counter.js
/** @param {HTMLOutputElement} total */
export function count(total) {
  total.value = String(Number(total.value) + 1);
}
```

`js::count` exists because the script exports `count`, and it takes `total` because the JSDoc
says an `HTMLOutputElement` and the ref is on an `<output>`. Either mismatch is a compile error.
[`corten stub`](docs/guide/scripts.md#starting-a-handler) can write a new handler's parameters
and JSDoc from its call. The script stays plain JavaScript.

## Highlights

- **HTML that works on its own.** Every page arrives rendered. Links are links and forms post,
  so a page works before its scripts load, and without them
  ([Views](docs/guide/views.md)).
- **Plain JavaScript where it is fastest.** Sorting, filtering, totals and editing run in
  functions in a script next to their component, called from the markup by name. No WASM, no
  virtual DOM, no hydration: views read the rows the server rendered instead of rebuilding them.
  A 20.3 KB (gzip) runtime ([Scripts](docs/guide/scripts.md)). Nothing of it loads on first
  use: a runtime that loaded navigation and forms later missed a form a script submitted in the
  same turn
  ([#3294 A page that uses only views and handlers loads the whole runtime: 19.2 KB brotli against Solid's 4.5 KB in a js-framework-benchmark entry (measured)](https://github.com/corten-run/corten/issues/3294),
  [#3298 Measure a synchronous runtime core that defers everything but navigation and form handling](https://github.com/corten-run/corten/issues/3298)).
  Instead a page whose scripts need only handlers says so, `<Corten handlers />`, and gets
  [a build with handlers and views alone](docs/guide/scripts.md#pages-that-use-only-handlers)
  (4,395 bytes against 16,563 with Brotli 11, at `a444d19843`; the keyed js-framework-benchmark
  entry measured 19.2 KB compressed with the whole runtime, and with this build about 7.7 KB,
  estimated, not run again, KB of 1,024 bytes throughout); its links and forms work
  as plain HTML, and a page that draws what has no such fallback gets the whole runtime, noted as
  it renders with nothing scanned, or handed over by the smaller build as it starts when the
  server did not see it ([Choice](docs/design/087-runtime-per-page.md)).
- **Partial updates from the same handler.** A handler can send just the elements to replace
  when a form marked `data-patch` submits with JavaScript, and the whole page without it
  ([Requests and forms](docs/guide/requests-and-forms.md)).
- **Live data.** `<corten-live>` fragments and keyed feeds stream numbered patches over
  server-sent events, with replay and resume, and one feed can run across several instances
  ([Live data](docs/guide/live-data.md)).
- **Typed end to end.** Routes, form fields, element ids, CSS classes, handler calls, events and
  messages are Rust types, and the TypeScript types for scripts are generated from Rust. A typo
  at these seams fails the build, `corten check` or startup, before any request
  ([Type safety](docs/guide/type-safety.md)).
- **Scoped styles.** A CSS file per component, scoped at compile time, with design tokens and
  themes ([Styles](docs/guide/styles.md)).
- **One way to cancel.** `AbortSignal` stops work in the browser and on the server alike, with
  deadlines ([Cancellation](docs/guide/cancellation.md)).
- **One server, every surface.** The same handler answers a browser with HTML, a native app
  with JSON, and an AI agent as a Model Context Protocol tool
  ([Surfaces](docs/architecture.md)).
- **Production defaults.** A strict CSP, a cross-site write check, error pages, versioned
  assets, cache headers that never share one user's page with another, compression, health
  checks, graceful shutdown and an installable PWA, from `corten::serve(App::new(routes))`, each
  replaceable ([The app](docs/guide/app.md)). Apps with live streams also need an HTTP/2 proxy or
  CDN in front ([Deploying](docs/guide/deploy.md)), even when the app ends TLS itself.
- **One binary.** No JavaScript build step or bundler in the app; `static/` is compiled into the
  program.

## When to use it

Corten is the web layer of a server-rendered Rust app: pages, forms, plain-JavaScript behavior,
live data, and their production defaults.

Corten fits apps where speed at the user's end matters: stores, marketplaces, dashboards, admin
tools, rich editing screens, content with live parts. The server owns the data and decides what
a write does; the browser does everything it can with the data it already has.

Look elsewhere for:

- an offline-first app whose data lives on the device (Corten's offline support is a fallback
  page and cached files);
- server-side TSX or React components;
- a pure static site (a static site generator is simpler);
- a framework that brings the database, job queue and mailer: Corten is the web layer, and those
  are the app's to choose;
- an API that must stay stable now: Corten is pre-1.0 ([Status](#status)).

### How it compares

| If you are weighing | What is different with Corten |
|---|---|
| axum or another Rust server with a template engine | A Rust server either way. Corten adds typed routes and links, form patches, script handlers checked against the markup, live streams and the production defaults above. |
| htmx | HTML first either way. Corten's behavior is JavaScript functions beside their component, checked against the markup when the crate compiles. |
| Leptos or another WASM framework | Nothing is compiled to WASM and nothing hydrates. The server renders, and a script acts on the page that arrived. |
| Next.js, SvelteKit or Nuxt | No hydration, no bundler, and the server is Rust. You give up rendering React, Svelte or Vue components on the server and the component libraries built for them. |
| Rails, Phoenix or Laravel | Corten is the web layer only: it brings no ORM, job queue or mailer, so the app chooses its own. |

The measured comparisons are under [Performance](#performance); the reasons behind each choice and
what Corten does not do are in [Design decisions and limits](docs/design.md).

## Performance

Every figure here is measured, not estimated, and each row links its report, which gives the
host, passes and limits. A report compares the adapters of one run; it is not a ranking across
runs or of what each framework could do. The method is in [Performance](docs/performance.md),
with every table, and in the [workload guide](bench/workloads/README.md) and the READMEs it links.

Each row is a group's latest [published run](bench/results/README.md), and its report names the
commit it measured. The pass-or-fail groups (Hardening, Mixed Production, Recoverable Live and
Fullstack Browser) run weekly, the others nightly. [corten.run](https://corten.run/) lists the
cells where another app did better than Corten.

<!-- Workload results -->

| Group | Run | Corten's result |
|---|---|---|
| [Catalog Page](bench/results/catalog-page/report.md) | 2027-01-01, c-32 | At 64 users, 43,856 successful requests a second from memory and 13,257 over HTTP, ahead of axum + Maud's 37,313 and 12,430. FastAPI timed out over HTTP at 256 users, so the report is not a complete baseline. |
| [Localized Marketplace](bench/results/localized-marketplace/report.md) | 2027-01-01, c-8 | At 64 users with a browser's Accept-Encoding, the highest median requests a second in all four cases: HTML from memory 9,863 against Topcoat's 2,395, HTML over HTTP 4,307 against Topcoat's 1,835, JSON from memory 20,726 against ASP.NET's 6,620, JSON over HTTP 7,367 against ASP.NET's 3,153. Failed a load profile: none. |
| [Hardening](bench/results/hardening/report.md) | 2026-12-20, c-8 | Qualified, 12/12 cells observed. The matrix observed 108/108 cells, with production gaps for Spring. |
| [JSON API](bench/results/json-api/report.md) | 2027-01-01, c-32 | At 64 users, the highest requests a second in all four cases: from memory, catalog-v1 58,230 requests a second against ntex's 50,704 and marketplace-v2 48,866 against ntex's 38,101; over an HTTP upstream, catalog-v1 20,078 against axum + Maud's 17,921 and marketplace-v2 14,093 against axum + Maud's 10,580. No app had a failed request. |
| [Mixed Production](bench/results/mixed-production/report.md) | 2026-12-20, c-8 | 53/53 functional checks; all nine adapters passed them, and the group passed its functional gate. Its load-paced rates are not throughput comparisons. |
| [Fullstack Browser](bench/results/fullstack-browser/report.md) | 2026-12-13, c-8 | 24/24 cases. The group captured 228/240 and did not qualify because Leptos's 12 JavaScript cases failed. |
| [Client Heavy](bench/results/client-heavy/report.md) | 2027-01-01, c-8 | Corten created 1000 rows in 61.5 ms against Solid's 64.3 ms. Corten's mount-ready time was 33.9 ms against React's 44.0 ms. Three samples per adapter, not a ranking. |
| [Live Delivery](bench/results/live-delivery/report.md) | 2027-01-01, c-8 | With 10,000 clients on one core, 99,858 updates delivered a second of the 100,000 sent, with median p99 delay of 234.4 ms (Leptos 271.0; Gin 558.0), and 114 MiB (Drogon 122). When every client dropped at once, all were back in 2,048 ms with nothing missed (Leptos 2,312 ms). These are medians of five passes; overlapping ranges are not rankings. |
| [Recoverable Live](bench/results/recoverable-live/report.md) | 2026-12-22, c-8 | Passed all six journeys, as did the other six apps: normal updates, a disconnect, missed updates, expired history, a gap and a slow reader. Pass or fail, not timings. |

<!-- End workload results -->

### Earlier measurements

Corten's own figures from the earlier marketplace workload, round r16 (2026-11-06 to 2026-11-07,
at `eea6adb`, one c-8, one CPU and 1 GiB per app), except the last row, from client-heavy round
browser-4 (2026-11-11, at `3fb4b1ac`). In r16 the apps' localization work differed and requests
were uncompressed, so it is not a fair framework ranking; axum + Maud rendered more item pages a
second than Corten (27,327 against 20,705). Every app's row is in
[Historical measurements](docs/performance.md#historical-measurements), and the v2 Marketplace
baseline, round r20, in [On the server](docs/performance.md#on-the-server).

| What | Corten, measured |
|---|---|
| Item pages rendered from memory | 20,705 a second, 47 µs of CPU each |
| The same item as JSON | 26,385 a second |
| Memory after the first request | 1.3 MiB |
| JavaScript the item page loaded | 14.1 KB (gzip) |
| Interactive on a throttled phone, on desktop | 468 ms, 59 ms |
| Taking over 1,000 server-rendered rows | 10.2 ms, 101 bytes of memory per row |

## Documentation

New to Corten: [Start here](docs/start/README.md) says which page to read for what you want to
build. Each is one small app with its test. The guides below cover each subject in full.

| Guide | What it covers |
|---|---|
| [Getting started](docs/guide/getting-started.md) | the `corten` command and the parts of an app |
| [Views](docs/guide/views.md) | `html!`, components, typed links and messages |
| [Requests and forms](docs/guide/requests-and-forms.md) | request modes, patches, validation, redirects |
| [Scripts](docs/guide/scripts.md) | behavior in the browser: handlers, refs, typed events, views |
| [Styles](docs/guide/styles.md) | a scoped CSS file per component, design tokens, themes |
| [Live data](docs/guide/live-data.md) | `<corten-live>`, feeds, running a feed across instances |
| [Cancellation](docs/guide/cancellation.md) | `AbortSignal` in the browser and on the server, deadlines |
| [Type safety](docs/guide/type-safety.md) | every seam between server and client, and how it is checked |
| [The app](docs/guide/app.md) | every default `App` puts around your routes, and how to replace each |
| [Headless components](docs/guide/ui.md) | `corten-ui`: widgets the browser lacks, such as a combobox, number field, tabs, menu button, toaster and tooltip |
| [The UI kit](docs/guide/kit.md) | `corten ui`: theme tokens and styled components copied into the app as source |
| [Deploying](docs/guide/deploy.md) | behind a proxy or CDN: what it must do, an nginx configuration, cache settings for Cloudflare and CloudFront; the release profile and what it costs; a profile-guided build and what it gained |
| [Surfaces](docs/architecture.md) | one server for web, native apps and agents |
| [Design decisions and limits](docs/design.md) | index of the [Choices](docs/design/), rules and limits |
| [Performance](docs/performance.md) | every benchmark table, its method and its limits |
| [Experiments not taken](docs/experiments.md) | performance and composability ideas that were measured and left out, and what would reopen each |

API reference: [docs.rs/corten-run](https://docs.rs/corten-run) for the latest release, or
`cargo doc --open -p corten-run` for a checkout. Building an app with an AI agent? The
[corten skill](skills/corten/SKILL.md) gives it the rules and recipes.

## Examples

In the order to read them; each README says how to run it and where each piece is.

1. [watchlist](examples/watchlist): start here. A stock watchlist with live prices, news, price
   alerts and an account; each route shows one piece of Corten.
2. [card-market](examples/card-market): a card store with every production module on (security,
   PWA, i18n, caching, JSON routes for partners and agents). Read it before you deploy.
3. [seller-desk](examples/seller-desk): a client-heavy inventory screen, for a screen that does
   more in the browser than forms and links.
4. [deck-builder](examples/deck-builder): drag and drop and keyboard moves, undo and redo, a
   chart drawn in the browser, and autosave that rolls back a change the server refuses. Read it
   when a screen keeps state in the browser and saves it as the user works.
5. [auction-room](examples/auction-room): a live auction where signed-in people bid on the same
   lots at once, with SQLite, per-bidder notices and rate limits. Read it when several people
   act on shared data in real time.
6. [ui-gallery](examples/ui-gallery): every `corten-ui` component and every UI kit component.
7. [listings-feed](examples/listings-feed): one live feed served by several instances through
   Postgres and NATS, for when one instance is not enough, with a failover benchmark that kills
   instances while browsers follow.
8. [corten-site](examples/corten-site): Corten's own site, one page that demonstrates itself,
   with the files that deploy it to one small machine. Read it for a page of content rather than
   an app, and for a deploy without a container.

## Crates

All seven are published on crates.io at one version.

| Crate | What it is |
|---|---|
| [`corten-run`](crates/corten) | the framework, whose library is `corten`: `App`, `Req`, `html!`, handlers, the HTTP server, the browser runtime |
| [`corten-cli`](crates/corten-cli) | the `corten` command: `new`, `dev`, `check`, `build`, `fmt`, `stub`, `ui` |
| [`corten-macros`](crates/corten-macros) | the macros, on `proc_macro` alone (no `syn`) |
| [`corten-ui`](crates/corten-ui) | optional headless components for widgets the browser lacks |
| [`corten-feed`](crates/corten-feed) | live feeds: rows, numbered patches, replay, resume |
| [`corten-cluster`](crates/corten-cluster) | one feed across instances: Postgres outbox, NATS JetStream |
| [`corten-protocol`](crates/corten-protocol) | the feed wire format and a client replica, for native and agent clients |

## Values

1. **Fast, and proven fast.** Speed at the user's end is the goal, and every claim has a measured
   number behind it. The work goes where it is fastest for the user: the server renders the first
   page and anything that needs its data, and the browser does what it can with what it already
   has. A server render that is slower than a client action is the wrong choice. A change to
   rendering, the runtime or the request path is measured before and after with the number that
   can see it: instructions per request, time, or bytes shipped
   ([CONTRIBUTING.md](CONTRIBUTING.md#pull-requests)). We say no to features that cost
   every user to help a few, like view transitions on every swap.
2. **Standards first, extended rather than replaced.** Use what the browser, HTTP and the web's
   other standards already provide: custom elements, `FormData`, `AbortSignal`, the Navigation
   API, popover, server-sent events, native validation, Problem Details, CLDR. Where Corten needs
   more, it builds on the standard (a custom element, an `Event` subclass, a `data-` attribute)
   rather than adding a concept of its own. Corten uses a custom element where the behavior is
   the element's own (`<corten-live>` holds a live connection); a component's behavior is a
   handler on whatever element fits, since a table row cannot be a custom element in every
   browser ([design Choice 17](docs/design/017-handler-on-any-element.md)). Build only what the platform lacks, and
   remove it once the platform catches up. One idea should work the same everywhere, so
   cancellation is `AbortSignal` in the browser and on the server.
3. **HTML that works on its own.** Every page's first render comes from the server, and links and
   forms work without JavaScript. Scripts make a page faster and richer but never hold it up. A
   feature only a browser can provide (drag and drop, a canvas) needs JavaScript, and the page
   around it still works.
4. **Mistakes fail at compile time.** No strings at the seams between server and client: routes,
   handler calls, refs, class names, form fields and messages are all typed. TypeScript types are
   generated from Rust, never written by hand. The app's own setup is held to the same bar: a
   route outside its area, a signed-in route whose handler does not take the caller, a public
   (cacheable) answer whose handler reads who is asking, a handler that hides what its route
   answers, or a prefix with a parameter does not build, and no route reaches the app another
   way. Where the compiler cannot see a mistake, it fails at startup, and only what depends
   on the request is checked per request. If a guarantee exists, a test proves it fails to
   compile when broken.
5. **One way to do each thing.** Behavior is a function the markup calls, cleanup has one hook,
   and a request handler serves every mode. Fewer concepts make large codebases readable for
   people and for agents. The behavior sits next to its markup, and each call names everything
   the function touches.
6. **Small surface, deliberate dependencies.** A dependency or a new concept has to clearly earn
   its place. The framework owns what nearly every app needs, like security headers,
   cancellation, error pages and assets. Domain logic and things only some apps use belong to the
   app or platform. Build higher-level features from the same small, typed pieces an app can use
   directly; specialize the implementation without making apps give up those pieces or learn a
   second way to use them.
7. **Good defaults, easy overrides.** `corten::serve(App::new(routes))` should be production-ready.
   Every default can be replaced in one line, and the common case stays short.
8. **One server, every surface.** The same handler and data serve the browser, native apps and AI
   agents. The server is the source of truth for the data and for what a write does; the state
   of a screen (a sort, a selection, an open panel) belongs to the client showing it.
9. **Verified, not assumed.** Every runtime behavior has a browser smoke test. Reliability work,
   like failover and lost-patch counts, is benchmarked rather than argued.

When two values conflict, this order decides:

1. Correctness, security, privacy and reliability. We don't keep incorrect or unsafe behavior
   to meet a performance target. We measure what the fix costs and track any remaining regression
   under the [performance tradeoff policy](CONTRIBUTING.md#accepting-a-correctness-cost).
   Following a standard where one fits is part of being correct:
   a header or format of Corten's own in its place needs a recorded reason
   ([design rule 10](docs/design.md#rule-standard-formats)), and typing wraps a standard rather than replacing it.
2. Performance at the user's end.
3. Compile-time safety and one way to do things: a mistake the compiler can catch is a compile
   error, not a startup panic or a per-request check ([design rules](docs/design.md#rules)).
4. Developer convenience.

Corten is built on the premise that AI coding agents make specialized code easier to write and
maintain. Users still pay for the time each request takes and the memory each connection holds.
Between equally correct and reliable implementations, we will take code that is harder to read
when measurements show a meaningful saving in latency, CPU time or memory. When the measurements
show no meaningful difference, keep the compile-time guarantees and the same way to do each
thing. Between implementations that preserve both, prefer the clearer code.

So the deadline timer that cost 640 ns per request was reworked rather than kept for
convenience, and a nicer API that slows every page loses. Every pull request is reviewed against
these values, in this order, before it merges ([CONTRIBUTING.md](CONTRIBUTING.md#review)).

## Help

Start with [Getting started](docs/guide/getting-started.md) and the focused guides above. For a
bug or a question that the documentation does not answer, use the repository's
[issues](https://github.com/corten-run/corten/issues) and include a small reproduction when you
can. Report security vulnerabilities privately as [SECURITY.md](SECURITY.md) describes.

## Contributing

Issues and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) has the layout, the
checks and how a change is reviewed against the [values](#values).

## License

[MIT](LICENSE). The kit's icons (`crates/corten-cli/kit/icon.rs`, which `corten ui add icon` copies
into an app) are [Lucide](https://lucide.dev)'s, under its ISC license and, for those derived from
Feather, Feather's MIT license; both are in that file.

## Name

Cor-ten is weathering steel: it is meant to rust, and the rust layer is what protects it. Rust
underneath, a thin protective surface on top. "COR-TEN" is a U.S. Steel trademark for steel.
