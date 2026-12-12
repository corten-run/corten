<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/corten-weathering-lockup-light.svg">
    <img src="docs/brand/corten-weathering-lockup.svg" alt="Corten" width="420">
  </picture>
</h1>

**Fast web apps: Rust on the server, plain JavaScript in the browser, and each doing the work it is fastest at.**

[![CI](https://github.com/corten-run/corten/actions/workflows/ci.yml/badge.svg)](https://github.com/corten-run/corten/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-orange.svg)](Cargo.toml)

[Getting started](docs/guide/getting-started.md) |
[Guides](#documentation) |
[Examples](#examples) |
[Performance](docs/performance.md) |
[Changelog](CHANGELOG.md)

Corten is a Rust web framework for apps where speed at the user's end matters. The server
renders every page as finished HTML with `html!`, a JSX-like macro. In the browser, plain
JavaScript next to each component does what the page can do with the data it already has, with
no request. When the server is needed, a small runtime swaps pages and patches part of one, and
live data streams in over server-sent events. One handler answers the browser, native apps and
AI agents.

Visit [corten.run](https://corten.run) for a page that demonstrates Corten.

## Highlights

- **HTML that works on its own.** Every page arrives rendered. Links are links and forms post,
  so a page works before its scripts load, and without them.
- **Plain JavaScript where it is fastest.** Behavior is a function in a script next to its
  component, called from the markup by name. No WASM, no virtual DOM, no hydration.
  A 17.5 KB (gzip) runtime.
- **Partial updates from the same handler.** A handler can send just the elements to replace
  when a form marked `data-patch` submits with JavaScript, and the whole page without it.
- **Live data.** `<corten-live>` fragments and keyed feeds stream numbered patches over
  server-sent events, with replay and resume, and one feed can run across several instances.
- **Typed end to end.** Routes, form fields, element ids, CSS classes, handler calls, events and
  messages are Rust types, and the TypeScript types for scripts are generated from Rust. A typo
  at these seams fails the build, `corten check` or startup, before any request.
- **One server, every surface.** The same handler answers a browser with HTML, a native app
  with JSON, and an AI agent as a Model Context Protocol tool.
- **Production defaults.** A strict CSP, a cross-site write check, error pages, versioned
  assets, cache headers that never share one user's page with another, compression, health
  checks, graceful shutdown and an installable PWA, from `corten::serve(App::new(routes))`.
  Apps with live streams also need an HTTP/2 proxy or CDN in front
  ([Deploying](docs/guide/deploy.md)), even when the app ends TLS itself.
- **One binary.** No JavaScript build step or bundler in the app; `static/` is compiled into the
  program.

## Quick start

```sh
cargo install corten-cli    # or cargo binstall corten-cli, for the prebuilt binary
npm install --global typescript    # needs Node.js; corten check needs TypeScript 6.0 or later
corten new my-app
cd my-app
corten dev    # serves http://localhost:3000 and reloads on save
```

`cargo binstall` checks the prebuilt binary's download only by HTTPS; to check it against its
build first, download it as in
[Verify a prebuilt binary](docs/guide/getting-started.md#verify-a-prebuilt-binary), using GitHub
artifact attestations and `SHA256SUMS`. Corten keeps no minisign signing key
([Choice 49](docs/design.md#choice-release-verification)).

`corten new` writes a working app: a page, a form that patches part of the page, a component
with a script, a test and a Dockerfile. [Getting started](docs/guide/getting-started.md) walks
through it.

## Example

A form posts a name. With JavaScript, `greet` sends only the greeting and leaves the form
untouched. Without JavaScript, the same handler returns the whole page.

```rust,no_run,edition2024
use corten::prelude::*;

async fn greet(req: Req, Form(form): Form<GreetForm>) -> HtmlResult {
    let name = form.name.as_str();
    req.patch_or(Greeting { name }, || async { req.page(home_page(&req, name)) }).await
}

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
`<main>`. Behavior lives in a script next to the component: plain functions the
markup calls with the elements they use.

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
When writing a new handler, [`corten stub`](docs/guide/scripts.md#starting-a-handler) can generate
its parameters and JSDoc from the call. The script stays plain JavaScript.

## How it works

1. **The server renders.** Each route is a typed struct with its handler. The handler returns
   a page, a patch or a redirect, written with `html!` and components
   ([Views](docs/guide/views.md), [Requests and forms](docs/guide/requests-and-forms.md)).
2. **The browser acts on what it has.** Sorting, filtering, selecting, totals and editing run
   in plain JavaScript functions next to their components; views are typed classes over the
   rows the server rendered, so taking over a page reads it instead of rebuilding it
   ([Scripts](docs/guide/scripts.md)).
3. **The runtime fills the gaps.** Links swap the page's content, forms patch the elements
   that changed, and `AbortSignal` cancels work in the browser and on the server alike
   ([Cancellation](docs/guide/cancellation.md)).
4. **Live data is patches.** `<corten-live>` redraws a fragment and feeds keep keyed rows in
   step, both over server-sent events that resume where they left off
   ([Live data](docs/guide/live-data.md)).
5. **Every client uses the same routes.** A screen answers a request for JSON with its data,
   actions are the same `POST`s, and `corten-protocol` gives native and agent clients the feed
   ([Surfaces](docs/architecture.md)).

## Performance

These [workload results](bench/results/README.md) measure `ac299f4fc886d8e12647da8fa54fef367fa46f9d`
on c-8 hosts (c-32 for Catalog Page and JSON API), except Marketplace, which measures `63aa9895c82bba0852ed1ec4913c195c30017e0b` on c-8.

At 64 users in [Catalog Page](bench/results/catalog-page/report.md), Corten led at 51,586 successful requests/s from memory and
15,156 over HTTP, versus 42,663 and 13,677 for axum + Maud. FastAPI's in-memory failures at 256 users leave the baseline incomplete.

At 64 users in [Localized Marketplace](bench/results/localized-marketplace/report.md), Corten led by median total requests/s on
in-memory HTML (20402.76 vs. Topcoat's 4669.61), HTTP-backed HTML (5225.66 vs. 2823.63), and in-memory JSON (24452.30 vs. 17435.89).
On HTTP-backed JSON, Corten recorded 0.00% failed but trailed Topcoat (2626.24 vs. 4818.37 req/s), Leptos, and ASP.NET. It used
380.89 CPU us/request versus Topcoat's 207.48 ([#3130 Corten's JSON over an HTTP upstream costs twice the CPU of its pages and trails Topcoat, Leptos and ASP.NET by up to 45%](https://github.com/corten-run/corten/issues/3130)).

In [JSON API](bench/results/json-api/report.md) on c-32 at 64 users, Corten led both in-memory cases: 51,459 req/s for catalog-v1 versus ntex's 48,832,
and 41,091 for marketplace-v2 versus ntex's 33,430. With an HTTP upstream it trailed: catalog-v1 at 3,997 versus ASP.NET's 7,854,
and marketplace-v2 at 3,557 versus ASP.NET's 5,062 ([#3130 Corten's JSON over an HTTP upstream costs twice the CPU of its pages and trails Topcoat, Leptos and ASP.NET by up to 45%](https://github.com/corten-run/corten/issues/3130)). FastAPI is excluded for client timeouts; the other nine apps are comparable.

In [Hardening](bench/results/hardening/report.md), Corten qualified with 12/12 cells observed. The matrix observed 108/108 cells, with production gaps for Spring.
In [Mixed Production](bench/results/mixed-production/report.md), Corten passed 50/53 functional checks versus 53/53 for ASP.NET and Express.
Corten failed cancellation checks ([#3085 Corten keeps a cancelled request's upstream call running after the client's FIN, where ASP.NET and Express cancel it](https://github.com/corten-run/corten/issues/3085)).
None of Corten's HTTP-upstream steady windows were accepted. The group failed its functional gate; the load-paced rates are not throughput comparisons.

Corten passed 24/24 cases in [Fullstack Browser](bench/results/fullstack-browser/report.md). The group captured 239/240 and did not qualify
because one Rails case failed. In [Client Heavy](bench/results/client-heavy/report.md), Corten had the lowest diagnostic medians for mount-ready
(29.2 ms vs. React's 45.5 ms) and creating 1000 rows (69.2 ms vs. Solid's 72.9 ms), over three samples per adapter, not a ranking.

At four clients in [Live Delivery](bench/results/live-delivery/report.md), Corten recorded the lowest container CPU time (50.7 ms vs. Leptos's
52.2 ms); p95 was 23.9 ms vs. Gin's 22.6 ms. Both live groups ran once per fan-out level, so small latency or CPU gaps are not conclusive.
In [Recoverable Live](bench/results/recoverable-live/report.md), Corten passed 6/6 journeys but needed 1004.1 ms to recover from a disconnect
versus 10.6 to 86.3 ms for the other adapters ([#3096 Corten's live feed waits about 1 s before its first reconnect, where every other Recoverable Live adapter recovers in 11 to 82 ms](https://github.com/corten-run/corten/issues/3096)).
Laravel's four-client fan-out failed, so the group did not complete all its gates.

### Historical Marketplace baseline

Historical round r20 is the **first validated v2 production baseline**, measured on 2026-11-12 (UTC)
at `43550265076e378d2159a9ebc254cf9412a2355a` on one dedicated c-8 (Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz).
It is a saved measurement of that commit, not today's code or a baseline for the newer
workload-group campaign. There is no speed delta from r16, catalog c1/c2 or another workload.

Group `production`, feature profile `marketplace-production/v1`, native
`PROFILE=matched`, connection cap 1000. Corten and ASP.NET Core qualified in both sources
and passed every browser/content gate. Next.js, FastAPI, Express, Topcoat, Leptos were
probed and excluded, not timed. The report preserves each missing requirement and lists all
omitted adapters, which were not tested. These are measured adapter configurations, not claims
about what their frameworks could implement. Conditional GET/ETag and downstream readiness
are disclosed exceptions; logging remains native, not normalized.

The table is Corten's median [min-max] of 3 passes. Pages format values per request;
the other page locales and both admitted adapters are in the
[full results](docs/performance.md#on-the-server) and [raw report](bench/marketplace/results/r20/report.md).

| Profile, 64 users | Corten req/s | p95 ms | Counted CPU us/request |
|---|---:|---:|---:|
| Localized page from memory, en-US | 20,544.98 [19,501.83-21,843.88] | 8.12 [7.36-8.34] | 41.58 [39.27-43.30] |
| Locale-neutral JSON from memory | 22,218.09 [21,286.85-23,037.44] | 7.76 [7.62-8.30] | 30.92 [28.56-35.06] |
| Localized page from HTTP, en-US | 6,696.24 [6,220.59-7,233.94] | 13.29 [13.21-13.72] | 149.18 [138.00-160.59] |
| Locale-neutral JSON from HTTP | 8,465.41 [7,546.34-8,486.89] | 11.43 [11.07-12.47] | 117.74 [117.42-131.97] |

At fixed 150 en-US memory pages/s, Corten used 3.38 [2.41-3.48]% of one core
and 11.39 [11.25-11.41] MiB steady memory (11.64 [11.60-11.65] MiB sampled peak).
Container start to first complete en-US memory page was 182.00 [176.00-183.00] ms,
before readiness/warmup, not process-exec or browser-interactive time.

Warmup is 10s and each phase 15s, with identity encoding. Closed-loop throughput is
observed, not proven maximum capacity: Corten's memory-source app CPU is below 95% in some
closed-loop passes. No measured HTTP phase reached 80% upstream CPU; the highest phase average was 74.89% of one core.
Full pass-specific limits stay
beside the detailed tables. No request failures, dropped fixed-rate iterations or app stops
were recorded. Short-window ranges are not confidence intervals or an overall speed ranking.

### Historical Measurements

The following table preserves earlier measurements, including the site's measurement
certificate references. Its first five rows are the old marketplace implementation from
r16, not v2: requests were uncompressed and untagged, and localization work differed
between frameworks. They establish neither a fair framework ranking nor a comparison
with r20. Browser, bytes and build measurements remain
[historical](docs/performance.md#historical-measurements). The final row is the separate
client-heavy round browser-4 (2026-11-11, at
`3fb4b1ac`, on a Xeon Platinum 8358), not the marketplace workload:

| What | Corten, measured |
|---|---|
| Item pages rendered from memory | 20,705 a second, 47 µs of CPU each |
| The same item as JSON | 26,385 a second |
| Memory after the first request | 1.3 MiB |
| JavaScript the item page loaded | 14.1 KB (gzip) |
| Interactive on a throttled phone, on desktop | 468 ms, 59 ms |
| Taking over 1,000 server-rendered rows | 10.2 ms, 101 bytes of memory per row |

See [Performance](docs/performance.md) and the [nightly procedure](bench/marketplace/nightly.md)
for scope, methodology and limits. Framework capabilities remain separate in
[Highlights](#highlights), not inferred from benchmark speed.

## When to use it

Corten fits apps where speed at the user's end matters: stores, marketplaces, dashboards, admin
tools, rich editing screens, content with live parts. The server owns the data and decides what
a write does; the browser does everything it can with the data it already has. It suits teams
that want Rust on the server and the platform's own JavaScript in the browser, with types across
the seam between them.

Look elsewhere for an offline-first app whose data lives on the device (Corten's offline support
is a fallback page and cached files), for server-side TSX or React components, or for a pure
static site (a static site generator is simpler).

## Documentation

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
| [Headless components](docs/guide/ui.md) | `corten-ui`: number field, combobox, tabs, menu button, toaster, copy button, relative time, checkbox group, required-when |
| [The UI kit](docs/guide/kit.md) | `corten ui`: theme tokens and styled components copied into the app as source |
| [Deploying](docs/guide/deploy.md) | behind a proxy or CDN: what it must do, an nginx configuration, cache settings for Cloudflare and CloudFront; the release profile and what it costs; a profile-guided build and what it gained |
| [Surfaces](docs/architecture.md) | one server for web, native apps and agents |
| [Design decisions and limits](docs/design.md) | why it is built this way, and what it does not do |
| [Performance](docs/performance.md) | every benchmark table, against seventeen other apps and five client frameworks |

API reference: `cargo doc --open -p corten-run`. Building an app with an AI agent? The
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

| Crate | What it is |
|---|---|
| [`corten-run`](crates/corten) | the framework, whose library is `corten`: `App`, `Req`, `html!`, handlers, the HTTP server, the browser runtime |
| [`corten-cli`](crates/corten-cli) | the `corten` command: `new`, `dev`, `check`, `build` |
| [`corten-macros`](crates/corten-macros) | the macros, on `proc_macro` alone (no `syn`) |
| [`corten-ui`](crates/corten-ui) | optional headless components for widgets the browser lacks |
| [`corten-feed`](crates/corten-feed) | live feeds: rows, numbered patches, replay, resume |
| [`corten-cluster`](crates/corten-cluster) | one feed across instances: Postgres outbox, NATS JetStream |
| [`corten-protocol`](crates/corten-protocol) | the feed wire format and a client replica, for native and agent clients |

## Status

Corten is 0.4: usable and tested, on Rust 1.89 or later, and built for
[Chase Sets](https://chasesets.com). The API will change before 1.0; [CHANGELOG.md](CHANGELOG.md)
lists what changed. A release publishes every crate at one version on crates.io and attaches a
prebuilt `corten` for Linux, macOS and Windows to the GitHub release. The framework's package is
`corten-run` (`corten` on crates.io is someone else's) and its library is `corten`, so an app
depends on `corten = { package = "corten-run", version = ".." }` (`corten new` writes it) and its
code writes `use corten::...`. The runtime and `corten-ui` are tested in Chromium, Firefox and
WebKit. `corten::serve` speaks HTTP/1.1, so an app with live streams goes behind a proxy or CDN
that serves browsers HTTP/2 or HTTP/3 ([Deploying](docs/guide/deploy.md)).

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
   browser ([design Choice 17](docs/design.md#choice-handler-on-any-element)). Build only what the platform lacks, and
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

## Contributing

Issues and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) has the layout, the
checks and how a change is reviewed; report security issues as [SECURITY.md](SECURITY.md)
describes.

## License

[MIT](LICENSE). The kit's icons (`crates/corten-cli/kit/icon.rs`, which `corten ui add icon` copies
into an app) are [Lucide](https://lucide.dev)'s, under its ISC license and, for those derived from
Feather, Feather's MIT license; both are in that file.

## Name

Cor-ten is weathering steel: it is meant to rust, and the rust layer is what protects it. Rust
underneath, a thin protective surface on top. "COR-TEN" is a U.S. Steel trademark for steel.
