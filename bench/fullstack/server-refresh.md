# Server dependency refresh

Checked against official registries on 2026-11-13. These are production comparison
inputs, not performance measurements or changes to published baselines. Worker
counts, native transports and benchmark gates stay unchanged. The refresh includes
native Rails, Phoenix and Laravel marketplace alerts and correctness repairs.

## Corten's Catalog and Marketplace clients, 2027-01-02

Both apps move their exact reqwest pin from 0.13.5 to
[0.13.6](https://github.com/seanmonstar/reqwest/releases/tag/v0.13.6) (December 29,
14:49 UTC). The client avoids some header copies and reparses the response URL only after
a redirect. Both locks take hyper-util 0.1.23 (December 29, 13:06 UTC) and tower-http 0.7.1
(August 31, 14:49 UTC). All three kept the [three-day wait](../../CONTRIBUTING.md#waiting-period).

The HTTP page sources use reqwest. Native JSON reads still use the apps' own connection
pools. These are new build inputs for future runs, not a change to published results.

## Client Heavy Svelte, 2027-01-02

Client Heavy takes Svelte 5.63.0 to
[5.64.0](https://github.com/sveltejs/svelte/releases/tag/svelte%405.64.0), published
December 30 at 13:57:52 UTC. Unlike the container-only SvelteKit app, Client Heavy installs
its compiler and runtime on the host, so it kept the [three-day wait](../../CONTRIBUTING.md#waiting-period).
The lock drops aria-query and axobject-query and adds no package or install script.

Vue stays at 3.5.48 until 3.5.49 clears the wait on January 4 at 01:39 UTC. The Babel packages
stay on 7. The new Svelte input applies to future builds, not the published measurements.

## Proa, Leptos, ntex and Rust locks, 2027-01-02

These seven [comparison apps](../../CONTRIBUTING.md#comparison-apps) take new releases without
the three-day wait. Publication times are UTC.

- **Proa** 0.4.8 to [0.4.9](https://github.com/proa-labs/proa/releases/tag/proa-v0.4.9), including
  core, macros, stream, framework core and the Axum adapter. rsjs and rsjs_macros move from
  0.4.3 to 0.4.4, and rsjs_ir, rsjs_transport and rsjs_web from 0.4.2 to 0.4.4 (January 2,
  03:21 to 03:26). Catalog uses synchronous rendering, not independent Suspense sections.
- **Leptos** 0.8.23 to [0.8.24](https://github.com/leptos-rs/leptos/releases/tag/v0.8.24) in
  Fullstack and Live, with leptos_integration_utils 0.8.10, reactive_graph 0.2.17 and
  reactive_stores_macro 0.4.5 (January 1, 15:05 to 15:11). The macro now uses the locked
  syn 3 instead of syn 2. Live reports the new version at configuration and in its inventory.
- **ntex** stays at 4.13.5. Its lock takes [ntex-io 4.12.0](https://crates.io/crates/ntex-io/4.12.0),
  ntex-net 4.16.0, ntex-dispatcher 4.8.0, ntex-error 3.2.0, ntex-bytes 1.18.2 and ntex-rt 4.12.2
  (January 2, 09:28 to 09:45), plus cc 1.17.0 and find-msvc-tools 0.1.19 (January 1, 14:38).
  ntex-error adds a direct dependency on the existing pin-project-lite. ntex-net and ntex-rt
  switch to the locked windows-sys 0.101.0.
- All but axum + Maud take thiserror and thiserror-impl 2.0.32 (January 2, 06:29).
  axum + Maud, Fullstack Leptos and both Topcoat apps take brotli-decompressor 6.4.3
  (January 1, 21:06).

Still held: leptos_axum 0.8.10 needs tower-http 0.6, Axum 0.8.9 pins matchit 0.8.4,
and Live Topcoat and topcoat-core 0.12.1 require base64 0.22. crypto-common 0.1.7 pins
generic-array 0.14.7 and Proa's oxc_allocator 0.160.0 pins allocator-api2 0.2.21.

No package enters or leaves the locks. These are future build inputs, not new measurements.
Published results keep their measured versions.

## Proa, FastAPI, Astro, Vue, bootsnap and Rust locks, 2027-01-01

These [comparison apps](../../CONTRIBUTING.md#comparison-apps) take the releases available on
January 1 without the three-day wait. All times below are UTC.

- **Proa** 0.4.7 to [0.4.8](https://github.com/proa-labs/proa/releases/tag/proa-v0.4.8), including
  its Axum adapter, core, macros, stream and framework core, with rsjs and rsjs_macros 0.4.3
  (January 1, 03:00 to 03:04). Proa can now stream independent sections in order for clients
  without JavaScript. Catalog uses ordinary Axum routes and `RouteResponse::ssr` with a synchronous
  template, not Proa's `.page()` routes or Suspense.
- **FastAPI** 0.170.8 to [0.170.9](https://github.com/fastapi/fastapi/releases/tag/0.170.9)
  (December 31, 15:00): dependency caches no longer keep overrides and apps alive. The server
  uses one app without dependency overrides. The release declares the same dependencies.
- **Astro** 7.5.5 to [7.5.8](https://github.com/withastro/astro/releases/tag/astro%407.5.8),
  with @astrojs/internal-helpers 0.14.2, @astrojs/vite-plugin-astro 0.1.10 and @astrojs/runtime
  0.1.9 (December 31, 15:43 to 22:34). The intervening patches fix middleware rewrites for
  actions and endpoints, and how Astro removes slot wrappers. The app calls `next()` without
  rewriting the URL and renders Astro templates without a UI framework integration.
- **Vue** 3.5.48 to [3.5.49](https://github.com/vuejs/core/blob/v3.5.49/CHANGELOG.md) in Nuxt,
  with the matching compiler, reactivity, runtime, server renderer and shared packages
  (January 1, 01:38 to 01:41). This includes fixes to resolving type imports with TypeScript
  7.1, which the app uses, and to hydration of selects and reactive styles. Nuxt stays at 4.7.1.
- **bootsnap** 1.27.1 to [1.27.2](https://github.com/rails/bootsnap/releases/tag/v1.27.2) in both
  Rails locks (December 31, 12:48). It fixes cache reads, including YAML and paths through
  symlinks. Fullstack precompiles the cache and loads bootsnap at startup. Live installs the
  gem with `require: false` and does not load its setup.

The seven Rust comparison locks move only versions, checksums and references to those versions:

- All seven take smallvec 1.16.8, syn 3.0.15 and ryu 1.0.24 (December 31, 14:37, 18:52 and
  20:24). All but axum + Maud take thiserror and thiserror-impl 2.0.30 (January 1, 00:15).
- axum + Maud, Fullstack Leptos and both Topcoat apps take async-compression 0.4.59 and
  compression-codecs 0.4.53 (January 1, 09:19). Those four and ntex take adler32furious 0.1.3
  (December 31, 14:58).
- Both Leptos apps take async-trait 0.1.96 and anyhow 1.0.106 (January 1, 00:30 and 04:25).
  Proa takes jiff and jiff-static 1.2.0 and jiff-core 1.1.2 (December 31, 23:58 to 23:59).

Still held:

- leptos_axum 0.8.10 requires tower-http 0.6 in both Leptos apps. Axum 0.8.9 and Topcoat
  0.12.1 require tokio-tungstenite 0.29. Live Topcoat still asks for base64 0.22, like topcoat-core.
- Axum 0.8.9 pins matchit 0.8.4 in axum + Maud, both Leptos apps and Proa. crypto-common 0.1.7
  pins generic-array 0.14.7 in both Leptos and both Topcoat apps. Proa's oxc_allocator 0.160.0
  pins allocator-api2 0.2.21.
- Nuxt's build still uses glob 14 through @vercel/nft, tar 7 through @mapbox/node-pre-gyp and
  minimatch 10 through readdir-glob. The Vue update changes none of those requirements.

No lock adds a package or install script. These inputs apply to future builds only. Saved results
keep their measured versions; no performance difference was measured.

## Proa, SvelteKit, nitro, FastAPI and Rust locks, 2026-12-31

Comparison apps take new releases without the 72-hour wait
([rule](../../CONTRIBUTING.md#comparison-apps)). By each release's notes or source:

- **Proa** 0.4.6 to [0.4.7](https://crates.io/crates/proa/0.4.7), with proa_dsl 0.2.4 and RSJS 0.4.2
  (2026-12-31T10:46Z to 10:52Z). `FrameworkBuilder`, which the adapter uses, now resolves its
  handlers once and puts its middleware in one layer instead of boxing each, and a render takes over
  the request's copy of the headers instead of making a second. What that saves was not measured.
  False ARIA values are now written out; the adapter has only fixed `aria-label` text.
- **SvelteKit** 3.7.0 to
  [3.7.1](https://github.com/sveltejs/kit/releases/tag/%40sveltejs%2Fkit%403.7.1) (2026-12-31T09:23Z):
  every hydrated page's inline start script is written another way, about 140 bytes longer before
  compression (estimated from the source, not measured on a page), so a change in page bytes across
  this date is SvelteKit's. It checks the request method before it reads `accept`, on every page and
  not only for a form action, passes the request's headers on as an object and copies a page's data
  less often.
- **adapter-node** 6.0.8 to
  [6.0.9](https://github.com/sveltejs/kit/releases/tag/%40sveltejs%2Fadapter-node%406.0.9)
  (2026-12-31T09:21Z), with adapter-server 0.3.0 (09:21Z), where its environment parsing now is. The
  images set only `HOST`, `PORT` and, for Marketplace, `ORIGIN`, which both versions ignore with a
  warning, since the app is built with its origin. An invalid `XFF_DEPTH` now stops the server at
  startup; neither image sets it.
- **nitro** 3.0.26122300 to
  [3.0.26123000](https://github.com/nitrojs/nitro/releases/tag/v3.0.26123000) (2026-12-30T19:11Z), in
  TanStack Start: matched route rules are on the event context. The other changes are for hosts,
  tasks and development.
- **FastAPI** 0.170.7 to [0.170.8](https://github.com/fastapi/fastapi/releases/tag/0.170.8)
  (2026-12-30T18:54Z): a fix for OpenAPI with more than 128 parameter models, which the app does not
  have.
- **ntex-polling** 4.5.0 (2026-12-30T22:47Z) and **ntex-tls** 4.13.1 (19:46Z), under ntex 4.13.5,
  which is still the newest: their changes are for kqueue and Windows, and ntex-polling drops its
  optional `tracing` feature.
- **async-compression** 0.4.58 (2026-12-31T04:21Z), in axum + Maud, Fullstack Leptos and both Topcoat
  apps: fixes to its writer side.
- **bitflags** 2.13.4 (2026-12-31T02:15Z), **syn** 3.0.14 (2026-12-30T21:58Z) and **wasm-bindgen**
  0.2.132 with js-sys 0.3.109 (2026-12-31T03:22Z), in all seven Rust apps, and web-sys 0.3.109 in
  all but Live Topcoat, which has none. **thiserror** 2.0.28 (02:50Z) is in all but axum + Maud, and
  **uuid** 1.30.1 (02:15Z) in both Leptos apps and ntex. `cargo-leptos` takes its wasm-bindgen
  tool's version from the lock, so no Dockerfile changes.

No package is new and none adds an install script. Proa's lock loses anyhow.

Still held on 2026-12-31 by the newest release of what asks for it, but for the last:

- tower-http 0.6.11 in both Leptos apps while 0.7.1 is out: leptos_axum 0.8.10 asks for `^0.6`.
  Fullstack Leptos declares 0.6 itself too, to match those layers.
- tokio-tungstenite 0.29.0 in both Leptos and both Topcoat apps while 0.30.0 is out: axum 0.8.9 and
  topcoat 0.12.1 ask for `^0.29`.
- matchit 0.8.4 in both Leptos apps, axum + Maud and Proa while 0.9.2 is out: axum 0.8.9 pins it.
- base64 0.22.1 in Live Topcoat while 0.23.1 is out: the app declares 0.22 itself, so that it shares
  the copy topcoat-core 0.12.1 asks for. Other apps have 0.22.1 through their frameworks alone.

These are inputs to future builds: do not read a change in one of these rows across this date as
Corten's or the runner's. Saved results keep theirs, and this makes no performance claim.

## Rust, FastAPI, Laravel and Gin apps, 2026-12-30

Comparison apps take new releases without the 72-hour wait
([rule](../../CONTRIBUTING.md#comparison-apps)). These reach a request, by reading each release's
notes or source:

- **ntex** 4.13.4 to [4.13.5](https://crates.io/crates/ntex/4.13.5) (2026-12-29T07:21Z): HTTP/1
  error responses, declined upgrades and an empty line after a request are handled as RFC 9112 asks.
- **Proa** 0.4.5 to [0.4.6](https://crates.io/crates/proa/0.4.6) (2026-12-29T05:00Z), with RSJS
  0.4.1 (04:59Z). Its new page router is opt-in, and the adapter's source is unchanged. Its client
  navigation is not: `FrameworkBuilder`, which the adapter uses, now puts that middleware around
  every route and adds two routes of its own. Each request clones a router, reads one more header and
  passes a step that finalizes the response's headers. What that costs was not measured.
- **reqwest** 0.13.5 to [0.13.6](https://github.com/seanmonstar/reqwest/releases/tag/v0.13.6)
  (2026-12-29T14:49Z), the upstream client in the five Fullstack Rust apps: fewer header copies, and
  the response URL is parsed again only after a redirect. It now asks for tower-http 0.7, so that
  is the only copy left in axum + Maud, ntex, Proa and Topcoat, and a second one in Leptos.
- **hyper-util** 0.1.23 (2026-12-29T13:06Z), in all seven Rust apps, and **serde_json** 1.0.158
  (2026-12-30T18:25Z), which fixes map keys in `to_value` and the recursion limit after an error.
- **async-compression** 0.4.57 and compression-codecs 0.4.52 (2026-12-30T09:55Z), in axum + Maud,
  Leptos and both Topcoat apps: an encoder flushes only when its reader has nothing ready.
- **FastAPI** 0.170.1 to [0.170.7](https://pypi.org/project/fastapi/0.170.7/) (2026-12-30T16:13Z):
  fixes for type aliases, streaming return types and OpenAPI callbacks, none of which the app uses.
- **Laravel** 13.49.0 to [13.50.0](https://github.com/laravel/framework/releases/tag/v13.50.0)
  (2026-12-29T21:47Z), both apps: it remembers compiled view paths and parses validation rules once
  per attribute.
- **Livewire** 4.4.13 to [4.4.14](https://github.com/livewire/livewire/releases/tag/v4.4.14)
  (2026-12-29T02:38Z), both apps, a security fix: stricter checks of an update's content type and
  of nested component state. Its browser script is byte-identical, so Fullstack's rebuilt script
  keeps its checksums and both patches.
- **Symfony** 8.2.3, sixteen packages in both apps (2026-12-17T20:47Z to 2026-12-30T11:09Z).
  HttpFoundation looks up a request's format faster. CommonMark 2.13.0 (2026-12-30T12:20Z) also
  moves; neither app renders Markdown.
- **Gin**'s modules: validator 10.30.6 (2026-10-29T22:49Z), which is called on the alert form
  but finds no rule there, and sse 1.2.1 (2026-11-04T14:08Z), which writes the live stream. x/crypto 0.62.0 (2026-12-15T17:53Z) and
  quic-go 0.67.0 (2026-12-20T03:05Z) are linked but serve no request here. sonic 1.16.0
  (2026-12-04T05:58Z) and go-json 0.12.0 (2026-10-29T03:09Z) are not compiled in. `go.mod` lists the
  other thirteen, published from 2026-07-05 to 2026-12-29T03:31Z.

Both Laravel apps move from PHPUnit 12.5.51 to 13.5.7 (2026-12-29T06:18Z), which needs PHP 8.4.1.
Fullstack now asks for PHP `^8.6`, the version its image runs, instead of `^8.3`. The lock gains
sebastian/file-filter 1.0.0, sebastian/git-state 1.1.0 and sebastian/version-requirement 1.0.0,
published between 2026-04-22 and 2026-10-30, and loses theseer/tokenizer; no package adds an install script. The production images install without
these packages. No test needed a change: both apps' checks are plain PHP scripts that do not use
PHPUnit. Neither app has a PHPUnit configuration or test, so `php artisan test` stops at the missing
`phpunit.xml`, as it did on PHPUnit 12.

Live Topcoat's Dockerfile now names its frontend `docker/dockerfile:1`, as every other Dockerfile
here that names one does, instead of pinning the digest of 1.27.1.

Held by an upstream requirement:

- Fullstack Leptos keeps tower-http 0.6.11 for its own layers while 0.7.1 is out: leptos_axum
  0.8.10, the newest, asks for `^0.6`.
- Live Topcoat keeps base64 0.22.1 while 0.23.1 is out: topcoat-core 0.12.1, the newest, asks for
  `^0.22`.
- Leptos and Topcoat keep tokio-tungstenite 0.29 while 0.30.0 is out: axum 0.8.9 and topcoat
  0.12.1, the newest, ask for `^0.29`.

These are inputs to future builds: do not read a change in one of these rows across this date as
Corten's or the runner's. Saved results keep theirs, and this makes no performance claim.

## TypeScript 7 and the JavaScript apps, 2026-12-30

All six JavaScript apps move to TypeScript
[7.1.2](https://www.npmjs.com/package/typescript/v/7.1.2) (2026-12-17T21:07Z): Next.js, React Router
and TanStack Start from 5.9.3, and Astro, Nuxt and SvelteKit from 6.0.3. No app is held back. Only
Next.js type-checks while it builds. TypeScript 7 no longer has the compiler API that `next build`
used, and Next.js 16.5.3 runs `tsc` itself instead. The other five builds compile TypeScript with
their own tools. The compiler brings one new package per platform, `@typescript/typescript-*`, and no
install script.

Three apps' tests called that API to compile a page. React Router's and TanStack Start's now use
Vite's transform, and Next.js's use Next's own.

The compiler changes nothing that Nuxt, React Router, TanStack Start or Next.js sends to a browser:
the built client files are the same as before, apart from the identifiers Next.js makes for each
build. React Router's image is 11.4 MB larger, since `npm prune --omit=dev` keeps the compiler, an
optional peer of its server packages. The server does not load it.

These also move:

- **Astro** 7.5.4 to [7.5.5](https://github.com/withastro/astro/releases/tag/astro%407.5.5)
  (2026-12-29T21:57Z), with `@astrojs/runtime` 0.1.7 (2026-12-29T21:57Z). It now escapes `<` in
  dynamic attribute values. The client files are unchanged.
- **SvelteKit**'s Svelte 5.63.0 to
  [5.64.0](https://github.com/sveltejs/svelte/releases/tag/svelte%405.64.0) (2026-12-30T13:57Z). It
  writes interpolated attributes straight into the server's template and skips a cleanup walk when a
  page has nothing to clean up. The client's scripts are 122,021 bytes instead of 121,358. aria-query
  and axobject-query leave the lock. Client Heavy's Svelte keeps the 72-hour wait.
- **React Router** and **TanStack Start** take isbot 5.2.11 (2026-12-29T19:08Z), from 5.2.10 and
  5.2.8: new patterns for the check each page request makes.
- **Nuxt**'s tracer takes minimatch 11.0.31 (2026-12-29T16:50Z), past
  [GHSA-p9q2-3w37-w9wr](https://github.com/isaacs/minimatch/security/advisories/GHSA-p9q2-3w37-w9wr),
  with `@isaacs/nonrecursive-glob-match` 1.1.14 (2026-12-28T22:05Z). It runs only while the app
  builds.

Do not read a change in Astro's, SvelteKit's, React Router's or TanStack Start's rows across this
date as Corten's or the runner's.

Still held on 2026-12-30, each by the newest release of the package that asks for it, and each used
only while the app builds:

- Astro's css-what 7 and domutils 3: svgo 4.1.0 asks for css-what `^7.0.0` and css-select `^6.0.0`.
  Only css-select 7.0.0 takes the fixed versions.
- Nuxt's minimatch 10
  ([#2310 Nuxt's archiver build dependency still requires minimatch 10 through readdir-glob 3](https://github.com/corten-run/corten/issues/2310)):
  nitropack 2.14.0 asks for archiver `^8.0.0`, and archiver 8.0.0 for readdir-glob `^3.0.0`.
- Nuxt's tar 7
  ([#2686 Nuxt benchmarks still resolve tar 7 through node-pre-gyp after the compatible security refresh](https://github.com/corten-run/corten/issues/2686)):
  `@vercel/nft` 1.11.23 asks for node-pre-gyp `^2.0.0`, and node-pre-gyp 2.0.3 for tar `^7.4.0`.

These are inputs to future builds. Saved results keep theirs, and this makes no performance claim.

## Ruby 4.1.0 and Nuxt's node-forge, 2026-12-29

Both Rails apps move from Ruby 4.0.10 to [4.1.0](https://github.com/ruby/ruby/releases/tag/v4.1.0)
(2026-12-25), on `ruby:4.1.0-slim`, index
`sha256:3f3a5326879d9881702b780805a42d9b2865ba103564f66a60c7eb8adcfeac6a` (pushed
2026-12-27T19:59Z, still Debian 13). The interpreter runs every line of both apps. Both locks were
resolved again on that image with the Bundler it carries, 4.1.4, so Live no longer installs its own.

Besides Ruby, these gems reach a request: erb 6.1.0, whose `html_escape` now uses SIMD; nio4r 2.8.1,
which fixes crashes and a leak in the selector that Puma and Live's Action Cable use; and uri 1.1.4,
whose parsing expressions changed and which Rack and the upstream call use. The locks also take
action_text-trix 2.1.21, connection_pool 3.0.3, crass 1.0.10 (two advisories for CSS sanitizers,
[GHSA-cpc4-vxpc-8mf7](https://github.com/rgrove/crass/security/advisories/GHSA-cpc4-vxpc-8mf7) and
[GHSA-r354-rvfx-wqvc](https://github.com/rgrove/crass/security/advisories/GHSA-r354-rvfx-wqvc)), date
3.7.1, globalid 1.5.0, io-console 0.9.6, net-imap 0.7.0, prism 2.3.0, zeitwerk 2.8.4 and the
debugger's and test packages (debug 1.13.3, drb 2.3.2, irb 1.19.0, minitest 6.1.0, rbs 4.4.1, rdoc
8.2.0, reline 0.8.0). twitter_cldr's normalizer, camertron-eprun, moves from 2.0.0 to 3.0.0
(Fullstack); the app's calls never load it. Live's image now compiles prism, which was a precompiled
gem. Bundler also lists nokogiri's source gem and mini_portile2; both images install the precompiled
nokogiri 1.20.0, as before.

Do not read a change in Rails' rows across this date as Corten's or the runner's.

Nuxt's lock moves node-forge from 1.4.5 to
[1.6.0](https://www.npmjs.com/package/node-forge/v/1.6.0) (2026-12-29T00:21Z), past seven advisories
of 2026-12-28. Only Nitro's development server asks for it,
and the built image does not contain it. It brings no dependency and no install
script, and nothing else in that lock moves.

These are inputs to future builds. Saved results keep theirs, and this makes no performance claim.

## htmx 4.0.2 and Spring's runtime image, 2026-12-29

The eight htmx apps (ASP.NET, axum + Maud, Django, Drogon, Express, FastAPI, Gin and Spring) move from
htmx 4.0.1 to [4.0.2](https://github.com/bigskysoftware/htmx/releases/tag/v4.0.2), published
2026-11-18. The pages' markup is unchanged. The script is 37,477 bytes instead of 37,448, which every
page that loads it sends. Compared with 4.0.1, a new trigger cancels only pending delays of its own
`hx-trigger`, history restore works in Firefox 159 and later, and the workaround for Chrome 150 to
156 dropping HTML comments is gone; no app here swaps comments.

Spring's `eclipse-temurin:27-jre` moves to the digest pushed 2026-12-11,
`sha256:e75a6c838b4ae25e225bd1c3d9cec1e705a2f451ab766b14315b93882623267d`. Its packages and its
Java, 27.0.1.1+4, are the same as before. The .NET images are in
[the .NET notes](dotnet-runtime-refresh.md#net-1101-image-rebuild-2026-12-21).

These are inputs to future builds. Saved results keep theirs, and this makes no performance claim.

## Comparison apps, 2026-12-28

Comparison apps take new releases without the 72-hour wait
([rule](../../CONTRIBUTING.md#comparison-apps)), so this batch brings them to the releases current
on the day. The pull request lists every locked package that moved, with its publish time.

These reach a request, by reading each release's notes or source:

- **Astro** 7.5.3 to [7.5.4](https://github.com/withastro/astro/releases/tag/astro%407.5.4), with
  `@astrojs/node` 11.2.3: escaping in hydrated islands, HEAD cancellation and absolute-form
  request targets.
- **FastAPI** 0.168.5 to [0.170.1](https://pypi.org/project/fastapi/0.170.1/): a GET route now
  answers HEAD by itself, so the app no longer lists HEAD on its JSON routes. In the default
  profile, which did not list it, HEAD used to get a 405.
- **axum + Maud**: Maud 0.27.0 to [0.28.0](https://github.com/lambda-fairy/maud/blob/main/CHANGELOG.md),
  whose API and rendering code were rewritten, and hyper 1.12.0 to 1.13.1. The app names Maud's page
  type `Html`, as `Markup` is deprecated.
  [Design Choice 1](../../docs/design/001-markup-macro.md) has its new instruction count.
- **Ntex**: ntex-server 4.10.1, ntex-io 4.11.1, ntex-h2 4.11.0, ntex-dispatcher 4.7.0 and ntex-util
  4.12.2, which change how a full write buffer and a graceful stop are handled.
- **Laravel** (both apps): Guzzle 8.9.1 and promises 3.3.0, which make the upstream call, and
  CommonMark 2.12.0, `nette/utils` 4.1.7, email-validator 4.0.7 and portable-ascii 2.1.2.
- **Phoenix**: Mint 1.12.2 (Fullstack) reads the upstream's headers more strictly and no longer
  allocates by a hostile `Content-Length`; Bandit 1.16.0 (Live) is the server itself.
- **Rails** (both apps): json 3.3.2, nokogiri 1.20.0, msgpack 1.8.8 and bigdecimal 4.1.4. json 3.2
  changes what `script_safe` escapes; neither app nor Active Support's encoder uses that option.

Live Leptos moves to 0.8.23, Proa to comrak 1.5.0, React Router to isbot 5.2.10 and Fullstack Phoenix
to ex_cldr_numbers 2.38.6 and lazy_html 0.1.17 (tests only). The Rust locks also take tokio 1.55.1,
flate2 1.2.0 and other patches. flate2 1.2.0 adds two names to the locks, `sirocco` and
`adler32furious`; they are optional, and no app here compiles them.

Not taken: TypeScript 7 and PHPUnit 13 (new majors), tower-http 0.7 for Leptos and base64 0.23 for
Live Topcoat (outside what the app asks for), and Nuxt's tar 7 and minimatch 10, which wait on
Nuxt's own packages. Next.js, Express and both ASP.NET apps keep the 72-hour wait.

These are inputs to future builds: do not read a change in one of these rows across this date as
Corten's or the runner's. Saved results keep their measured inputs, and this makes no performance
claim.

## Gin 1.13.0, Carbon 3.17.0 and small moves, 2026-12-28

Gin moves from 1.12.0 to [1.13.0](https://github.com/gin-gonic/gin/releases/tag/v1.13.0)
(2026-12-26T05:08Z), with the modules it asks for. By reading, two of its changes affect the app's
ordinary requests:

- `Run` now sets a 10-second limit on reading a request's headers, and Go sets a read deadline for it
  on each request. The default profile takes it. The matched profile builds its own server and keeps
  its 30-second limits. The Catalog lean profile now builds its own server too, without a header
  timer, as before and as [that recipe](../catalog/README.md) does for Corten and Express.
- The access log is written with fewer allocations, in the default and matched profiles.

Do not read a change in Gin's rows across this date as Corten's or the runner's.

Both Laravel apps take:

- Carbon [3.17.0](https://github.com/CarbonPHP/carbon/releases/tag/3.17.0) (2026-12-26T11:58Z), which
  fixes three advisories. By reading, neither app's own code calls the affected functions.
- Guzzle's promises 3.2.1 (2026-12-25T19:49Z) and psr7 3.8.0 (2026-12-25T19:45Z), and the test
  packages PHPUnit 12.5.51 (2026-12-25T13:20Z), php-code-coverage 12.5.11 (2026-12-25T08:19Z) and
  global-state 8.0.5 (2026-12-25T11:13Z).

CommonMark stays on 2.11.4. 2.12.0 (2026-12-28T11:09Z) fixes a
[denial of service in its Embed extension](https://github.com/thephpleague/commonmark/security/advisories/GHSA-5gh6-chcf-gvwv),
which neither app uses. It and newer Guzzle, `nette/utils`, email-validator and portable-ascii
releases are left for a later refresh.

ASP.NET's test parser moves AngleSharp from 1.11.3 to 1.11.4 (2026-12-25T15:09Z).

Gin and Carbon are taken inside the 72-hour wait, which most benchmark apps of other frameworks no
longer have; the rest had cleared it. These are inputs to future builds; saved results keep their
measured inputs, and this makes no performance claim.

## Rails twitter_cldr 6.15.2, 2026-12-28

Fullstack Rails moves twitter_cldr, which writes its numbers, currencies and plurals, from 6.15.0 to
[6.15.2](https://rubygems.org/gems/twitter_cldr/versions/6.15.2) (2026-12-26T21:53Z). The packages
differ in calendar data and in a fallback when a number format is missing; by reading, the app's
calls reach neither. The project now lives at
[ruby-i18n/twitter-cldr-rb](https://github.com/ruby-i18n/twitter-cldr-rb).

Live Rails drops the gem. Nothing in that app called it, but `Bundler.require` loaded it at startup,
so future builds install and load less.

6.15.2 is taken inside the 72-hour wait, as Gin above. These are inputs to future builds; saved
results keep their measured inputs, and this makes no performance claim.

## Proa 0.4.5 and Rust comparison locks, 2026-12-28

The Catalog Proa adapter moves from 0.4.3 to [0.4.5](https://crates.io/crates/proa/0.4.5)
(2026-12-25T08:12Z). An earlier lock refresh had moved some of its framework crates to 0.4.4 beside
the 0.4.3 pins; those are now 0.4.5, with `proa_ir` 0.3.0, `proa_dsl` 0.2.3, `proa_assets`
0.1.2, `proa_html_policy` 0.1.1 and RSJS 0.4.0. Proa's
[changelog](https://github.com/Proa-Labs/proa/blob/main/CHANGELOG.md) calls the release
source-breaking for code that matches two of its enums; the adapter matches neither and its source
is unchanged. By reading, Proa's Axum layer now adds `Vary: X-Proa-Client` to an HTML page that
does not name it, so the adapter's pages gain that header and the check behind it. Do not read a
change in Proa's rows across this date as Corten's or the runner's.

The other moves are in the locks alone:

- ntex takes ntex-io 4.11.0, ntex-net 4.15.3 and ntex-dispatcher 4.6.1 (2026-12-25T11:36Z), and
  cc 1.16.0 (2026-12-25T11:43Z). ntex itself stays at 4.13.4, the newest.
- axum + Maud, ntex and both Leptos apps take wasm-bindgen 0.2.131 with the crates released beside
  it (2026-12-24T21:22Z). Only Leptos ships WebAssembly built with it.
- Both Leptos apps take inventory 0.3.29 (2026-12-24T21:20Z).
- axum + Maud, Fullstack Leptos and both Topcoat apps take async-compression 0.4.55 and
  compression-codecs 0.4.50 (2026-12-25T04:36Z).

Each has cleared the 72-hour wait. These are inputs to future builds; saved results keep their
measured inputs, and this makes no performance claim.

## FastAPI 0.168.5 and small lock moves, 2026-12-28

FastAPI moves from 0.168.4 to
[0.168.5](https://github.com/fastapi/fastapi/releases/tag/0.168.5) (2026-12-25T15:27Z), which
changes how a request finds its route. The project reports large gains for apps with hundreds of
routes; the benchmark app has a few, and no gain is claimed here. Do not read a change in
FastAPI's rows across this date as Corten's or the runner's.

The Fullstack Phoenix lock takes mint 1.12.1 (2026-12-14T17:14Z) and nimble_options 1.2.0
(2026-11-02T08:37Z). The Fullstack Proa and Topcoat locks and Live's Topcoat lock take siphasher
1.0.6 (2026-12-24T09:05Z) and wasm-bindgen 0.2.131 with the crates released beside it
(2026-12-24T21:22Z), and both Topcoat locks take inventory 0.3.29 (2026-12-24T21:20Z). React
Router and TanStack Start take isbot 5.2.8 (2026-12-25T12:54Z). Each has cleared the 72-hour
wait. These are inputs to future builds; saved results keep their measured inputs.

## Laravel on FrankenPHP 1.14.3, 2026-12-27

Both Laravel recipes move from FrankenPHP 1.14.2 to the same digest-pinned
[FrankenPHP 1.14.3](https://github.com/php/frankenphp/releases/tag/v1.14.3) image
([#3725 Both Laravel benchmark apps build on FrankenPHP 1.14.2 while 1.14.3 is a security release for seven advisories that also hangs less on reloads and does less work per request](https://github.com/corten-run/corten/issues/3725)). PHP stays 8.6.1 ZTS and `mbstring` is still installed explicitly.
The release was published 2026-12-24T23:08Z and this change lands after
2026-12-27T23:08Z. It fixes seven advisories, one of them in the built-in Mercure
hub, which neither app uses. By reading, none of the seven reaches these apps as
configured. The project also reports less work per request in worker mode, so do
not read a change in Laravel's rows across this date as Corten's or the runner's.

Both Composer locks take what has cleared the 72-hour wait: Laravel 13.49.0
(2026-12-22T15:23Z), Livewire 4.4.13 (2026-12-14T16:10Z), whose notes say it
includes security fixes, from 4.4.12 in Fullstack and 4.4.11 in Live, and smaller
moves in packages they bring in. Fullstack's browser asset build moves to the same
Livewire commit with both of its patches unchanged. Live also takes Reverb 1.15.0
(2026-12-08T15:19Z) and Echo 2.6.5 (2026-12-23T19:57Z). Carbon stays on 3.16.1,
because 3.17.0 (2026-12-26T11:48Z) is inside the wait, as are newer Guzzle,
CommonMark and `nette/utils` releases.

These are inputs to future builds. Saved results keep the images they recorded,
and this makes no performance claim.

## Vite 8.4.6, 2026-12-27

Vite moves to 8.4.6 (2026-12-24T05:15:29Z) and its bundler Rolldown to 1.6.0
(2026-12-23T13:56Z): from 8.4.5 in React Router, SvelteKit, TanStack Start and Nuxt, and from
8.4.4 in Astro. Astro 7.5.3 asks for Rolldown `~1.5.0` itself, so its lock now holds 1.5.1 for
Astro and 1.6.0 for Vite, and its image, which keeps its production packages, carries both.
Vite and Rolldown run in the build, not in the server. A different bundler can change the scripts
and server code an app ships, so earlier results keep their measured inputs. This makes no
performance claim.

## Weekly refresh, 2026-12-26

This batch takes only versions that cleared the repository's 72-hour waiting
period. Earlier results keep their measured inputs. These are future build inputs
only and make no performance claim.

- ntex moves from 4.12.4 to 4.13.4 (2026-12-21T18:51:56Z) and its exact Tokio pin
  from 1.54.1 to 1.55.0 (2026-12-20T19:49:08Z). Two of ntex's
  own defaults change what its [JSON API](../json-api/README.md) rows measure, and the app keeps
  both, as an ntex user would get them. Since 4.13.0 ntex encodes JSON with `serde_json`, where
  4.12 used `sonic-rs`, which leaves the lock with the crates only it used. Since 4.13.3
  `Compress` compresses a small in-memory answer when it is made and sends it with
  `Content-Length` instead of in chunks. The timed requests ask for no compression, so only the
  first is in their figures. Do not read a change in ntex's rows across this date as Corten's or
  the runner's.
- The ntex, proa, axum + Maud, Leptos and Topcoat locks, and Live's Leptos and Topcoat
  locks, take what Cargo's three-day resolver allows, among them Tokio 1.55.0,
  thiserror 2.0.24, uuid 1.30.0, ntex-h2 4.10.0 and fearless_simd 1.4.0.
- Astro moves from 7.5.2 to 7.5.3 (2026-12-21T21:27Z) and `@astrojs/node` from
  11.2.1 to 11.2.2 (2026-12-21T21:26Z).
- Nuxt moves from 4.6.4 to 4.7.1 (2026-11-30T16:09Z). It was held for packages in its
  graph, Vite 8.4.5 and Nuxt devtools among them, that have now cleared the wait.
- SvelteKit's app moves Kit from 3.5.3 to 3.7.0 (2026-12-22T22:26:47Z), the Node adapter
  from 6.0.7 to 6.0.8 (2026-12-22T00:27Z), the Vite plugin from 7.3.3 to 7.4.0
  (2026-12-21T19:26Z) and Svelte from 5.62.0 to
  5.63.0 (2026-12-20T17:11Z).
- TanStack Router moves from 1.171.0 to 1.172.1 (2026-12-23T18:20Z), Start from 1.170.1 to
  1.170.3 (2026-12-23T18:19Z), the Vite React plugin from 6.3.1 to 6.4.0
  (2026-12-22T10:20Z) and Nitro from 3.0.261103-rc to 3.0.26122300
  (2026-12-23T17:56Z).
- Vite moves from 8.4.4 to 8.4.5 (2026-12-21T08:26Z) in React Router, SvelteKit and
  TanStack Start.
- Both Rails apps move Bootsnap from 1.26.2 to 1.27.1 (2026-12-23T09:19Z). Live, whose
  Dockerfile installs Bundler itself, moves it from 4.0.24 to 4.1.4 (2026-12-23T05:05Z).
  Fullstack keeps 4.0.20, the version its Ruby image ships: with a newer one in the lock,
  `bundle install` downloads that version and starts again.
- FastAPI moves from 0.168.3 to 0.168.4 (2026-12-21T14:34Z).
- ASP.NET moves MessageFormat from 8.0.0 to 8.0.1 (2026-12-21T21:28Z) and its test
  parser AngleSharp from 1.11.2 to 1.11.3 (2026-12-21T14:42Z).

### Held

- `npm audit` still lists css-what and domutils under Astro. They come with svgo
  4.1.0, the newest release, whose own ranges keep the fixed versions out. The app
  has no SVG for it to optimize.
- Under Nuxt it still lists tar 7 and minimatch 10
  ([#2686 Nuxt benchmarks still resolve tar 7 through node-pre-gyp after the compatible security refresh](https://github.com/corten-run/corten/issues/2686),
  [#2310 Nuxt's archiver build dependency still requires minimatch 10 through readdir-glob 3](https://github.com/corten-run/corten/issues/2310)):
  the newest node-pre-gyp and archiver still ask for them.
- Both Laravel apps waited for FrankenPHP 1.14.3, which they
  [have since taken](#laravel-on-frankenphp-1143-2026-12-27), and for Carbon 3.17.0, taken on
  2026-12-28 (above). Both fix published advisories.

## Language images and Puma, 2026-12-26

The Python, Ruby and Elixir images move to their rebuilds on Debian `trixie-20261218`, the base
the [Debian security refresh](../workloads/version-refresh-rust.md#debian-security-refresh-2026-12-24)
describes. The Python and Ruby versions stay the same; the Elixir image now has OTP 29.2.1.

| Image | New pinned index digest | Pushed |
| --- | --- | --- |
| `python:3.15.3-slim` | `sha256:0f67aa500f18586fe4e9bb124c4431661e28e5254fddab76027fc8b8fc751b8a` | 2026-12-23T14:08Z |
| `ruby:4.0.10-slim` | `sha256:a8dbaa17068941812c9eeee3cfccf8ee4e46ca862eb70edf12659bc261b49f57` | 2026-12-23T22:58Z |
| `elixir:1.20.5-otp-29` | `sha256:236299437b11381a951b01fb245507e3cd183e387b06096184aef3ded823b854` | 2026-12-22T02:47Z |

Both Rails locks move Puma from 8.2.0 to [8.2.1](https://rubygems.org/gems/puma/versions/8.2.1)
(2026-12-23T14:47:55Z) for
[GHSA-g9rf-rjhq-wqqj](https://github.com/puma/puma/security/advisories/GHSA-g9rf-rjhq-wqqj):
one client that sends a body in 1-byte chunks can stall other connections. Nothing else moves in
either lock. Earlier results keep their measured inputs; these are future build inputs only.

## Remix 3.5.0 in Client Heavy, 2026-12-25

`bench/browser` moves Remix from 3.3.0 to 3.5.0 (2026-12-16T20:02:49Z). 3.4.0 was skipped because it kept
a detached page in memory
([#2729 Remix 3.4.0 leaves reachable detached DOM in the Client-heavy repeat-mount check](https://github.com/corten-run/corten/issues/2729)).
In Chromium, three rounds of mounting the Client Heavy app, running its actions, disposing and removing it, then
collecting garbage, left 0 of its 1,222 elements each round with 3.3.0 and 3.5.0, and all 1,222 with 3.4.0. That
was a one-off check, not a test in this repository.

`@remix-run/test` 1.2.2 still asks for esbuild `^0.27.1`, so its private copy stays pinned to 0.27.2, outside
[GHSA-g7r4-m6w7-qqqr](https://github.com/advisories/GHSA-g7r4-m6w7-qqqr). Remix's bundle changes, so its next
Client Heavy result is not comparable with earlier ones. The other apps' bundles are the same.

## Laravel and Phoenix security refresh, 2026-12-25

`composer audit --locked` reported 44 advisories for the Live Laravel lock and 33 for the
Fullstack one, most from Symfony's releases of 2026-12-16; it now reports none for either.
Both locks take the same versions:

- the `symfony/*` packages the fixes name at 8.2.2 (2026-12-14 to 2026-12-16 UTC), and the
  rest of the family with them at its newest compatible release;
- `guzzlehttp/guzzle` 8.8.1 (2026-12-17T00:46:46Z), `psr7` 3.7.0 and `promises` 3.2.0.
  Fullstack crosses a major version in all three (from 7.18.0, 2.13.7 and 2.6.2), to the
  ones Live had;
- `laminas/laminas-diactoros` 3.10.2, `laravel/octane` 2.28.0 and `vlucas/phpdotenv` 5.8.1;
- `nesbot/carbon` 3.16.1 (2026-12-21T21:25:25Z) and `league/commonmark` 2.11.1
  (2026-12-22T01:44:06Z). 2.11.2 was still inside the wait.

Both Phoenix locks move `plug` from 1.20.6 to 1.21.0 (2026-12-22T10:02:59Z) for
[CVE-2026-155471](https://cna.erlef.org/cves/CVE-2026-155471.html), and nothing else moves.
1.21.0 lowers the default JSON body limit to 1 MB. The suites send at most 122 KB in a body,
so the endpoints keep the defaults. Earlier results keep their measured inputs; these
are future build inputs only.

## Weekly refresh, 2026-12-22

This weekly batch takes only versions and image indexes that cleared the
repository's 72-hour waiting period at 2026-12-22 14:15:10 UTC. Earlier results
keep their measured inputs. These are future build inputs only and make no
performance claim.

### Moves

- Bun moves from 1.4.5 to 1.5.0, released at 2026-12-18T22:02:22Z, with
  Docker Hub index `sha256:01967713f1169462f5d7a800801b3371a1061262bb44b9425a9049cee5d8eed8`,
  pushed at 2026-12-18T22:09Z. Bun 1.5's breaking defaults do not reach this
  Express adapter, which does not use `Bun.serve()`, `bun build` or `bun test`.
- Vue moves 3.5.47 to 3.5.48 in Nuxt and Client Heavy. Vue was published at
  2026-12-18T06:47:08Z. Nuxt 4.7.1 is held because its resolved graph adds
  post-cutoff packages, including Vite 8.4.5, Rollup 5.1.0 and Nuxt devtools.
- Svelte moves from 5.61.1 to 5.62.0 in `bench/browser` and from 5.61.0 to 5.62.0
  in SvelteKit. npm published it at 2026-12-19T14:05:13Z. The latest-stable
  registry record and its assertion test were refreshed with the exact
  2026-12-22T14:06:23.000Z response identity.
- Next.js moves 16.5.2 to 16.5.3, published at 2026-12-17T05:48:56Z. Its
  lock changed only the Next package family required by that release.
- The Fullstack and Live Gin builders move to Go index
  `sha256:8a75a689dd0c842764e6df05ff6d8a06fd2c2824f3668352f747bef28e6b39fa`,
  pushed at 2026-12-17T19:23Z. The Go version and module locks are unchanged.
- Spring's two Maven build stages move to index
  `sha256:d83a21e811015316979636601b39ad091a98b3dd544268e4ebb3521401daa6b4`,
  pushed at 2026-12-17T04:37Z. Spring Boot moves 4.2.0 to 4.2.1 in the
  production, mixed and transport-proof POMs; Maven Central published 4.2.1 at
  2026-12-17T14:37Z.
- FastAPI moves to 0.168.3 (uploaded 2026-12-17T21:44:05Z). Uvicorn moves from
  0.56.0 to 0.58.0 (2026-12-16T10:15:26Z) in FastAPI and Django: what 0.57 and
  0.58 add is off by default or needs a package neither app installs. FastAPI's
  OpenTelemetry API moves to 1.46.2 (2026-12-17T10:10:55Z) and python-multipart
  to 0.0.37 (2026-12-18T14:58:25Z).
- ASP.NET's test parser moves AngleSharp 1.11.1 to 1.11.2, published at
  2026-12-18T23:43Z. The test source is unchanged.
- Node moves from 26.15.0 to 26.15.1 in every app, tool and upstream
  ([Node runtime refresh](refresh-node-runtime.md#node-26151-refresh-2026-12-22)).
- Fullstack and Live challenger locks use Cargo 1.100.1's three-day resolver.
  Moved packages include smallvec 1.16.7 (2026-12-19T09:16:56Z), icu_locale
  and icu_locale_data 2.4.1 (2026-12-18T02:38:50Z and 02:38:43Z),
  block-buffer 0.12.3 (2026-12-18T16:01:48Z), and eligible ntex, cc,
  generator and supporting patch releases. `ntex-h2` remains 4.9.0 because
  4.10.0 is under the wait.

### Held

- Nuxt 4.7.1 is held because its dependency graph contains packages published
  after the cutoff, including Vite 8.4.5, Rollup 5.1.0 and Nuxt devtools.
- Remix 3.5.0 was held in this batch because the repeat-mount control required by
  [#2729 Remix 3.4.0 leaves reachable detached DOM in the Client-heavy repeat-mount check](https://github.com/corten-run/corten/issues/2729)
  was not available to run and pass in this checkout. It was taken on 2026-12-25 (above).

## Rust challenger locks, 2026-12-20

The Live Leptos and Topcoat locks and the Fullstack axum + Maud, Leptos, ntex,
proa and Topcoat locks were refreshed with Cargo 1.100.1, whose
`global-min-publish-age = "3 days"` setting limits each move to the newest
compatible version published at least three days earlier. No manifest changed.
Live Leptos and Topcoat move from hyper 1.12.0 to 1.13.1 and tokio 1.54.1 to
1.54.2, with h2, http, socket2, mio and the compression crates; ntex moves its
`ntex-*` crates (for example `ntex-tls` 4.12.5 and `ntex-net` 4.15.1); proa moves
its framework crates to 0.4.4; the other locks take patch releases such as
brotli 9.1.6 and zlib-rs 0.6.10. Newer releases still inside the wait (for
example smallvec 1.16.7 and libc 0.2.192) stay for a later refresh. The HTTP/2
probe keeps its registry pins for its recorded results. Each app passes
`cargo check --locked`. Earlier results keep their measured inputs; this changes
future build inputs only and makes no performance claim.

## Laravel 13.48.0, 2026-12-19

Both Laravel benchmark apps move `laravel/framework` to
[13.48.0](https://github.com/laravel/framework/releases/tag/v13.48.0): Fullstack moves
from 13.46.0 and Live moves from 13.45.0. Packagist records the version at
2026-12-16T15:02:24Z and its published time at 2026-12-16T15:02:34Z. Composer, using
the PHP 8.6 and Composer 2.11.4 tools pinned by each Dockerfile, changed only that
framework entry in each lock; the lock audit found no changed transitives and no
package held for the waiting period. Earlier results keep their measured inputs;
this changes future Laravel build inputs only.

## React Router 8.5.5, 2026-12-19

The React Router app moves `@react-router/dev`, `@react-router/express`,
`@react-router/node` and `react-router` from 8.5.4 to 8.5.5. They were published on
December 16 at 17:32:19, 17:30:41, 17:29:12 and 17:30:58 UTC, respectively. The lock
was resolved with npm's `--before=2026-12-16T17:36:09.669Z` cutoff. A registry audit of
the five new name@version entries, transitives included, found no failures: the four
direct packages and the required `@remix-run/node-fetch-server` 1.1.0 are all past the
wait. The transitive moved only as required by React Router 8.5.5. Earlier results keep
their measured inputs; this changes future build inputs only.

## Rails debug 1.12.0, 2026-12-19

Both Rails benchmark apps move `debug` to 1.12.0: Fullstack moves from 1.11.2
and Live moves from 1.11.1. RubyGems records `created_at` as
2026-12-16T21:30:40.307Z. Bundler resolved the locks in the pinned Ruby
4.0.10-slim image with Bundler 4.0.20 for Fullstack and 4.0.24 for Live. The
existing `irb` and `reline` runtime dependencies remain unchanged, so no other
gem moved. This takes the `debug` candidate the refresh below deferred. Earlier
results keep their measured inputs; this changes future Rails build inputs only.

## Eligible server dependency refresh, 2026-12-19

This refresh takes only candidates that had cleared the repository's 72-hour
waiting period at edit time. Both Phoenix apps lock
[Phoenix LiveView 1.2.18](https://hex.pm/packages/phoenix_live_view/1.2.18),
published at 15:26:47 UTC on December 15, up from 1.2.17. The FastAPI app moves
from 0.168.0 to [0.168.1](https://pypi.org/project/fastapi/0.168.1/), uploaded
at 18:08:46 UTC on December 14. Their images, commands, workload definitions and
saved results stay unchanged; this changes future build inputs and makes no
performance claim.

Mix also moved Phoenix 1.8.18 to 1.8.19 (published at 10:53:57 UTC on December
14), Plug 1.20.4 to 1.20.6 (11:10:54 UTC on December 12), Telemetry 1.4.2 to
1.4.3 (18:00:40 UTC on November 16), and Websock 0.5.3 to 0.5.4 (18:24:20 UTC
on December 11) in both Phoenix locks. `lazy_html` 0.1.17 was published at
10:16:51 UTC on December 18, so it remains at 0.1.16 until its 72-hour wait
expires.

OpenTelemetry 1.46.2 and python-multipart 0.0.36 were not moved: their PyPI
uploads on December 17 had not reached 72 hours at the edit time. Laravel
13.48.0 was also deferred because its 15:02:34 UTC December 16 publication
reached 72 hours after this edit began. Rails `debug` 1.12.0 was not moved
because its 21:30:40 UTC December 16 publication reached 72 hours after this
edit began. Those candidates remain for a later refresh rather than being
represented by a hand-edited lock.

## JavaScript Fullstack dependencies, 2026-12-19

Future Fullstack builds use Astro 7.5.2 and `@astrojs/node` 11.2.1, both published on
December 15 at 18:52 UTC; `isbot` 5.2.6, published December 16 at 09:51 UTC; Vite
8.4.4, published December 15 at 11:32 UTC, in React Router, SvelteKit and TanStack
Start; SvelteKit 3.5.3, published December 14 at 12:47 UTC; and `@types/react` 19.3.4,
published December 14 at 16:42 UTC. The four locks were regenerated at 15:21 UTC on
December 19 with npm's `--before=2026-12-16T15:21:25Z` cutoff. A registry audit of
every new name@version entry in those locks, transitives included, found no version
published after that cutoff. The lockfiles retain exact direct versions and record the
eligible transitive resolutions required by those releases. Earlier results keep their
measured inputs; this changes future build inputs only.

This refresh left the React Router family at 8.5.4 because 8.5.5 was published on
December 16 at 17:29--17:32 UTC and had not reached the waiting period; the
React Router 8.5.5 section above takes it. The SvelteKit app's
Svelte stays at 5.61.0 in this refresh: 5.61.1 (December 15) is past the wait, but
5.62.0, published December 19 at 14:05 UTC, is newer and is not, so a later refresh
takes whichever is newest and eligible then. No Fullstack Browser asset pin covers these
apps, so its verifier needs no regeneration for this refresh.

## Composer security release, 2026-12-19

Both Laravel Dockerfiles (Fullstack and Live) copy Composer from the
[2.11.4 image](https://hub.docker.com/_/composer) by its index digest
`sha256:872f2298b722b665f5f3e6d8589d77fdc37f509da946e6835e59d08b86d0f9d6`, pushed
2026-12-16T09:13Z, in place of 2.11.3.
[Composer 2.11.4](https://github.com/composer/composer/releases/tag/2.11.4) is a security
release (GHSA-9hpw-685q-356f, and the Perforce and archive symlink fixes). Docker Hub's
`2.11.4` tag has since moved to a rebuild pushed 2026-12-17T21:13Z, still under the
three-day wait; both images carry the same `/usr/bin/composer` (SHA-256
`564e8ef1c09f08d3e3244b652e61379ee5153a8ea014debce0490ac9f81ec8de`, `Composer version 2.11.4
2026-12-09`), the only file the Dockerfiles take from it. Composer runs only at build time, to
install the locked packages; the lock files are unchanged. These are new build inputs, not
measurements.

## Next.js security refresh, 2026-12-18

The Next.js app locks [Next.js 16.5.2](https://registry.npmjs.org/next/16.5.2), the
[security release](https://github.com/vercel/next.js/releases/tag/v16.5.2) that fixes five
high-severity advisories, [Server Action redirect credential disclosure](https://github.com/vercel/next.js/security/advisories/GHSA-4f2j-f7g9-g3gf),
[unsafe `distDir`](https://github.com/vercel/next.js/security/advisories/GHSA-rq6j-fh97-5944),
[streaming Route Handler HEAD denial of service](https://github.com/vercel/next.js/security/advisories/GHSA-88fg-wmqf-r2vf),
[TIFF image optimization denial of service](https://github.com/vercel/next.js/security/advisories/GHSA-8887-pcm3-cj28) and
[remote image optimization denial of service](https://github.com/vercel/next.js/security/advisories/GHSA-7v27-pfr2-q832), and three
moderate ones, [link prefetch cross-site scripting](https://github.com/vercel/next.js/security/advisories/GHSA-v7pf-f7p7-pj9g),
[Proxy query matcher authorization bypass](https://github.com/vercel/next.js/security/advisories/GHSA-v3w4-h9c5-whmh) and
[Turbopack font fetching certificate trust](https://github.com/vercel/next.js/security/advisories/GHSA-ccxq-p9j9-rxm5). Its type
declarations use [@types/react 19.3.4](https://registry.npmjs.org/@types%2freact/19.3.4).
React and React DOM stay at 19.3.1.

The advisories are published only in the Next.js repository; on December 17 none was in
the GitHub Advisory Database, so the [security fix rule](../../CONTRIBUTING.md#security-fixes)
does not apply and the refresh takes the ordinary
[waiting period](../../CONTRIBUTING.md#waiting-period). `next` 16.5.2 was published at
18:55:01 UTC on December 15 and its `@next/env` and eight `@next/swc-*` packages between
18:43 and 18:46 UTC; @types/react 19.3.4 at 16:42 UTC on December 14. The change merges no
earlier than 18:55:02 UTC on December 18. [16.5.3](https://registry.npmjs.org/next/16.5.3),
published at 05:48 UTC on December 17, is not past the wait. The lock was resolved with
`npm install --before=2026-12-15T19:00:00Z`, and only `next`, `@next/env`, the
`@next/swc-*` packages and @types/react change. Next.js 16.5.2 lists the same dependencies
as 16.5.1 apart from `@next/env` and the `@next/swc-*` versions, and has no install script.
The `v16.5.2` tag in vercel/next.js is commit
[48b4194cf6864e85853d656e8f0a12ad090726bc](https://github.com/vercel/next.js/commit/48b4194cf6864e85853d656e8f0a12ad090726bc),
the commit npm's provenance attestation names for `next`, `@next/env` and the SWC
packages, built by the repository's `build_and_deploy.yml` workflow and published by the same
GitHub Actions publisher as 16.5.1.

By code reading, not exercised: the app's live price feed is a `GET`-only streaming Route
Handler (`app/live/prices/route.ts`) with no `HEAD` export, which is the denial-of-service
path the fix closes. Its Server Action (`app/items/[id]/actions.ts`) returns a message and
never redirects; the matched build's Proxy (`proxy.matched.ts`) only sets a CSP nonce and
matches no query; the config sets no `distDir`, `images` or remote patterns, and the app
uses no `next/font`. The default `/_next/image` endpoint is served whether or not the app
uses `next/image`, but the TIFF fix matters only where a same-origin route serves
attacker-controlled image bytes: `public/` holds only CSS and the handlers return JSON or
the price stream's `data:` lines. Its `<Link>` targets are same-origin paths
built from upstream record IDs. Earlier
results keep their measured inputs; this is not a speed comparison.

## Phoenix LiveView security refresh, 2026-12-17

Both the item-page and Live Delivery apps lock
[Phoenix LiveView 1.2.17](https://hex.pm/packages/phoenix_live_view/1.2.17), the
fixed 1.2 release for [EEF-CVE-2026-147458](https://osv.dev/vulnerability/EEF-CVE-2026-147458)
(swapped session and static join tokens skip `live_session` `on_mount` hooks),
[EEF-CVE-2026-144882](https://osv.dev/vulnerability/EEF-CVE-2026-144882) (a
client `sticky` join parameter survives `push_navigate/2`) and
[EEF-CVE-2026-134907](https://osv.dev/vulnerability/EEF-CVE-2026-134907)
(quadratic upload entry registration). Hex lists the same requirements for
1.2.16 and 1.2.17, so only the `phoenix_live_view` lock entry changes, and both
`mix.exs` floors rise to `~> 1.2.17` so a lock refresh cannot fall back. The published package matches the
`v1.2.17` tag and was published by the same GitHub Actions workflow as 1.2.16,
with no new dependency or build step. It also carries bug fixes the advisories
do not explain (HTML formatter, tag parser, component cleanup, client DOM
patching), so under the [security fix rule](../../CONTRIBUTING.md#security-fixes)
it takes the ordinary [waiting period](../../CONTRIBUTING.md#waiting-period):
published at 18:38 UTC on December 14, it is past the wait from 18:38 UTC on
December 17. [1.2.18](https://hex.pm/packages/phoenix_live_view/1.2.18), published
at 15:26 UTC on December 15, is not.
Neither app defines an `on_mount` hook, calls `push_navigate` or allows
uploads, so by code reading neither reaches the fixed paths. Earlier results keep
their measured inputs; this is not a speed comparison.

## Fullstack SvelteKit and ntex dependencies, 2026-12-16

Future SvelteKit builds use [Svelte 5.61.0](https://registry.npmjs.org/svelte/5.61.0)
with Kit 3.5.2 and Vite 8.4.2. The standalone JSON adapter uses
[ntex 4.12.4](https://crates.io/crates/ntex/4.12.4) and
[Hyper 1.13.1](https://crates.io/crates/hyper/1.13.1) for its upstream client.
These releases were at least 72 hours old at 09:48 UTC on December 16.
Earlier results keep their measured inputs.

## Fullstack and Live Gin dependencies, 2026-12-15

Future Fullstack builds use [FastAPI 0.168.0](https://pypi.org/project/fastapi/0.168.0/),
[Bandit 1.16.0](https://hex.pm/packages/bandit/1.16.0) in Phoenix and
[twitter_cldr 6.15.0](https://rubygems.org/gems/twitter_cldr/versions/6.15.0)
in Rails. Rails requests the CLDR currency symbol explicitly so French USD
prices still show `$US` rather than the narrow `$`. Live Phoenix is unchanged.

Both Gin apps use [x/crypto v0.61.0](https://pkg.go.dev/golang.org/x/crypto@v0.61.0),
[x/sys v0.51.0](https://pkg.go.dev/golang.org/x/sys@v0.51.0) and
[x/text v0.45.0](https://pkg.go.dev/golang.org/x/text@v0.45.0).
Both now use [x/net v0.65.0](https://pkg.go.dev/golang.org/x/net@v0.65.0), the version the
[deployment test](../workloads/deployments.test.mjs) requires.
Earlier results keep their measured inputs. This is not a speed comparison.

## Fullstack app dependencies, 2026-12-14

Future builds use updated locks for Next.js, React Router, SvelteKit and
TanStack Start, plus Vue in Nuxt and Node types in Astro. The Python apps
use Uvicorn 0.56.0. FastAPI moves to 0.167.0 and Django to uvloop 0.24.0.
Phoenix updates its HTTP client and WebSocket adapter, and Rails its debug
gem and locked Bundler version. Gin keeps its Go modules until both the
Fullstack and Live apps can move together under the shared version check.
The Spring app, its Mixed WebFlux image and its separate disconnect probe
use the same [Spring Boot 4.2.0 parent](https://repo.maven.apache.org/maven2/org/springframework/boot/spring-boot-starter-parent/4.2.0/).

Laravel pins the [Composer 2.11.3 image](https://hub.docker.com/_/composer)
by digest instead of copying from a moving tag. Its lock now selects Laravel
13.46.0, Octane 2.27.0 and Livewire 4.4.12. The browser asset build uses
the same Livewire commit as the lock and keeps the existing checksum checks.
These are new build inputs, not measurements. Earlier results stay on their
recorded sources and images.

## Phoenix dependency security fixes, 2026-12-13

Both Phoenix apps move from hpax 1.1.0 to [1.1.1](https://hex.pm/packages/hpax/1.1.1).
The Fullstack app also moves from decimal 3.2.0 to
[3.2.1](https://hex.pm/packages/decimal/3.2.1) and from Mint 1.11.0 to
[1.12.0](https://hex.pm/packages/mint/1.12.0). Live uses neither package.
These fixes fit the existing Mix constraints. Both apps keep Bandit 1.15.0
and its compression defaults. Only future builds take the new dependencies;
earlier runs keep their recorded inputs.

## Python security refresh, 2026-12-12

Django and FastAPI move to `python:3.15.3-slim`, pinned by its multi-arch index
digest `sha256:b70a7fb3e60ceaf202ec9643be7d05cfddd334840ec58c54cda64242d743e41d`
(checked against Docker Hub on 2026-12-12). The 3.15.3 security release's fixes are listed in the tracking issue and are not
re-audited here.
The Linux/amd64 image reports `PYTHON_VERSION=3.15.3` and Debian 13.8 (trixie),
the same distribution release as the previous pin. These were network-disabled
version commands in the base image, not app builds or parity results. No app
dependency lock, app source or workload changed. Future builds use the new
input; earlier results and reservations keep the Python 3.15.2 image they
recorded, and this update implies no speed change.

## Phoenix and OTP security refresh, 2026-12-10

Both the item-page and Live Delivery apps require
[Phoenix 1.8.18](https://hex.pm/packages/phoenix/1.8.18) for the
[published socket message memory fix](https://github.com/phoenixframework/phoenix/security/advisories/GHSA-mp48-9ff3-7rrv),
and both builders move to the rebuilt `elixir:1.20.5-otp-29` index
`sha256:d1bb8fde23a55a659c2059417ce4ad099e3efc95e8b444315f5874877fccd02e`, whose
amd64 image reports [OTP 29.2](https://github.com/erlang/otp/releases/tag/OTP-29.2)
(ERTS 17.1.3). Phoenix 1.8.18 has the same requirements as 1.8.17, so only its
lock entry changes. Other locked versions, the Debian 13.8 release runtime and
the workloads stay the same. Future builds use the new inputs; past comparisons
keep the versions they recorded. This is not a performance comparison.

## Phoenix LiveView security refresh, 2026-12-09

Both the item-page and Live Delivery apps require
[Phoenix LiveView 1.2.16](https://hex.pm/packages/phoenix_live_view/1.2.16)
for the [published security fix](https://osv.dev/vulnerability/EEF-CVE-2026-144442).
Other locked versions, the pinned builder and runtime bases, and the workloads
stay the same. Rebuilt app images include the new dependency; past comparisons
keep the versions they recorded. This is not a performance comparison.

## Phoenix server dependency refresh, 2026-12-07

Both the item-page and LiveView applications move Bandit from 1.14.1 to
[1.15.0](https://hex.pm/packages/bandit/1.15.0). The item-page app also moves
[DNSCluster](https://hex.pm/packages/dns_cluster/0.3.1) from 0.2.0 to 0.3.1,
which removes a type warning when building with the pinned Elixir toolchain.
The app still disables DNS discovery when no query is configured, and does not
enable SRV lookup. No other package versions, Elixir and OTP images, or
workloads change. These are inputs for future builds, not changes to the
results of any previously measured run, and imply no speed change.

## Laravel development tools, 2026-12-07

Both Laravel Composer locks move [Pao](https://packagist.org/packages/laravel/pao)
from 1.1.5 to 1.1.6, using the already-locked agent detector 2.0.5. Only that
`packages-dev` entry changes in each lock. Both production images install with
`--no-dev`, so their installed Composer package set is unchanged, though future
builds record the new lockfile. PHPUnit stays on 12: the current PHPUnit 13
requires PHP 8.4.1 or newer, while the Fullstack app still declares PHP 8.3 support.

## Base image re-pin, 2026-12-05

The Docker Official Images' Linux/amd64 manifests show a newer Debian 13.8 base
for Python and Ruby and a newer Ubuntu 26.04 build for the two Spring images.
Pin the image indexes in the recipes and their matching tools. No app dependency
lock or workload changed. New builds use different inputs; the older entries
below still describe their own builds, and this update implies no speed change.

| Image | New pinned index digest |
| --- | --- |
| `python:3.15.2-slim` | `sha256:08a4c22c92b79ec821a7ad49768480039ee5b7accac3955228e75366e30abc8e` |
| `ruby:4.0.10-slim` | `sha256:ccc3afdcf3fdf474e7faea6b82ee071e5744c1c045bbf126cc9ecd407f8ce0df` |
| `maven:3.10-eclipse-temurin-27` | `sha256:6cf6dbf7adbc1b36134edad7a1f0f0b3c1b2426f0ad9d1816e8aced6cee814c8` |
| `eclipse-temurin:27-jre` | `sha256:3c6bf5a5c6d9365435904811c1909a6e34a6a10e9244a77443eebc9291d4f0c7` |

On Linux/amd64, the pinned base images reported Debian 13.8 with Python 3.15.2
and Ruby 4.0.10, and Ubuntu 26.04 with Java 27.0.1.1 in both Spring stages and
Maven 3.10.2 in the builder. These were network-disabled version commands in
the base images, not app builds or parity results.

## Versions

| App | Selected versions | Primary evidence |
| --- | --- | --- |
| Gin | Gin remains 1.12.0; Go 1.27.4; templ 0.3.1118; x/net 0.62.0; x/crypto 0.59.0; x/text 0.44.0; quic-go 0.59.1; x/sys 0.50.0 | [Go](https://go.dev/dl/?mode=json), [templ](https://proxy.golang.org/github.com/a-h/templ/@latest), [net](https://proxy.golang.org/golang.org/x/net/@latest), [crypto](https://proxy.golang.org/golang.org/x/crypto/@latest), [text](https://proxy.golang.org/golang.org/x/text/@latest) |
| Rails | Rails 8.1.4.1; Ruby 3.4.12; Rack 3.2.8; Puma 8.0.3; Bootsnap 1.26.1; Loofah 2.25.3; Nokogiri 1.19.7; msgpack 1.8.7; rails-html-sanitizer 1.7.2 | [Rails](https://rubygems.org/api/v1/gems/rails.json), [Rack](https://rubygems.org/api/v1/gems/rack.json), [Puma](https://rubygems.org/api/v1/gems/puma.json), [Ruby](https://hub.docker.com/_/ruby) |
| Phoenix | Phoenix remains 1.8.16; Bandit 1.14.1; phoenix_html 4.4.0; plug_crypto 2.2.1; ex_cldr_numbers 2.38.4 | [Bandit](https://hex.pm/api/packages/bandit), [HTML](https://hex.pm/api/packages/phoenix_html), [plug_crypto](https://hex.pm/api/packages/plug_crypto), [CLDR](https://hex.pm/api/packages/ex_cldr_numbers) |
| Django | Django 6.1.3; Gunicorn 27.0.1 | [Django](https://pypi.org/pypi/Django/json), [Gunicorn](https://pypi.org/pypi/gunicorn/json) |
| FastAPI | FastAPI 0.162.7 | [Versioned PyPI metadata](https://pypi.org/pypi/fastapi/0.162.7/json) |
| Laravel | Framework 13.42.0; Octane 2.24.0; Reverb 1.13.0; Tinker 3.1.0; Livewire remains 4.4.8; Guzzle 7.16.1; PSR-7 2.13.3; Promises remains 2.6.0; Brick Math 1.0.0 made explicit | [Framework](https://repo.packagist.org/p2/laravel/framework.json), [Octane](https://repo.packagist.org/p2/laravel/octane.json), [Reverb](https://repo.packagist.org/p2/laravel/reverb.json), [Livewire](https://repo.packagist.org/p2/livewire/livewire.json), [Brick Math](https://repo.packagist.org/p2/brick/math.json) |
| Spring | Boot 4.1.2; its BOM resolves Spring Framework 7.0.10, Tomcat 11.0.27 and Jackson 3.1.7 | [Maven Central](https://repo.maven.apache.org/maven2/org/springframework/boot/spring-boot-starter-parent/maven-metadata.xml) |
| Drogon | Drogon remains 1.9.14; dated trixie build/runtime bases become 20261104 | [Stable release](https://api.github.com/repos/drogonframework/drogon/releases/latest), [build image](https://hub.docker.com/v2/repositories/library/debian/tags/trixie-20261104), [runtime](https://hub.docker.com/v2/repositories/library/debian/tags/trixie-20261104-slim) |

Native package managers regenerated the lockfiles. Go and quic-go retain their
release lines with fixes identified by the [Go advisory](https://vuln.go.dev/ID/GO-2026-6859.json)
and [quic-go advisory](https://vuln.go.dev/ID/GO-2026-5676.json). Laravel retains
compatible Guzzle major lines. Spring 4.2 was a release candidate, not the stable
patch selected here; transitive Spring versions come from its BOM.

The [Rails cache advisory](https://github.com/rails/rails/security/advisories/GHSA-2586-8ghr-69fj)
excludes this app's CookieStore, and this app does not install the path-specific
Rack static rules affected by the [Rack advisory](https://github.com/rack/rack/security/advisories/GHSA-wvg4-6p58-3gh3).
The updates do not claim this benchmark exposed those exploits. Package audits
below do not substitute for replaying every upstream exploit.

## Native verification

| App | Completed checks |
| --- | --- |
| Gin | Historical supplied checks used Go 1.27.3, not the selected Go 1.27.4/templ 0.3.1118 source above. Exact new-source/image/version production, native and fixture/API checks remain pending; old checks do not qualify the refresh |
| Django | Production builds; 39 Django tests per defaults/matched profile, respectively seven/one expected profile skips; dependency consistency and matched-inventory OSV audit; catalog/marketplace fixture and API gates |
| FastAPI | Earlier production/native/correctness/audit observations cover 0.162.5 only. Fresh 0.162.7 results are recorded separately in the runtime refresh note; old images do not qualify the new patch |
| Rails | Production build; 13 tests, 203 assertions, zero failures/errors/skips; dependency audit; six-profile native alert browser regression; catalog/marketplace fixture and API gates |
| Phoenix | Production release; final formatter/marketplace tests: ten tests, zero failures; native accepted/rejected state/readback; six-profile native alerts; initial-edit/reconnect regression; Hex and evaluated-lock OSV audits |
| Spring | Production build; 13 Maven tests, zero failures/errors/skips; OSV audit of all 30 resolved runtime dependencies; catalog/marketplace fixture and API gates |
| Laravel | Production build; strict Composer validation/locked audit; native items/catalog/marketplace/alerts tests including 80 concurrent appends; six-profile browser regression and 42 accepted decimal-boundary submissions |
| Drogon | Production/build-stage images; three CTest tests; six Docker-argument cases; twelve rejected startup fixtures; native fixture/API catalog/marketplace JSON checks, 500 exact records each plus cleanup/recovery controls |

Drogon's framework commit, Trantor, flags, app sources and tests are unchanged by
its base refresh. The runtime reports Debian 13.7, OpenSSL package 3.5.7-1~deb13u3,
JsonCpp 1.9.6-3 and ICU 76.1-4. No complete OS vulnerability scan is claimed.
Drogon's bases later moved to `trixie-20261123`, by digest
([Debian 13.8 refresh](../workloads/version-refresh-rust.md#debian-138-refresh-2026-11-26)).

The selected FastAPI patch was corrected after review: PyPI publishes non-yanked
0.162.6 at 2026-11-13T13:36:38Z and 0.162.7 at 2026-11-13T17:47:16Z, both before
the earlier runtime handoff. A fresh registry read selects 0.162.7, not the stale
0.162.5 input. The separate native-live Gin runtime follow-up is a different
application and does not supply the missing fullstack Gin qualification above.

## Correctness repairs

Laravel originally confirmed 1.01 but stored 100 for `1.005`/`1,005` through
ordinary and real Livewire saves. The original ICU-validated decimal now drives
half-up conversion with locked Brick Math, not a binary-double parse. ICU int64
whole-unit formatting plus exact cents preserves readback above binary-double
precision. Permanent PHP/browser regressions cover all locales, ordinary/Livewire
forms, exact confirmation/readback and overflow rejection. Correctness has a real
formatting cost; no comparative speed claim is made.

Phoenix originally erased dirty, blurred fields when its first join reply arrived
after editing. A form ID and `phx-change` alone did not fix it. The pinned
[LiveView source](https://github.com/phoenixframework/phoenix_live_view/blob/v1.2.13/assets/js/phoenix_live_view/view.ts)
skips recovery on the first join. Its documented [DOM callbacks and hooks](https://github.com/phoenixframework/phoenix_live_view/blob/v1.2.13/guides/client/js-interop.md)
now preserve only initial dirty email/target values and synchronize them with the
same non-writing change event. Preservation ends at native mount; normal recovery
owns reconnects. No subtree ignore, replacement renderer, disabled JavaScript,
forced transport or altered fallback is used. Permanent EN/FR ordinary, connected
and held-first-join tests pass, including blur, disconnect/edit/reconnect, invalid
rejection and a later valid save/readback.

Final native repair images:

| App | Image SHA-256 |
| --- | --- |
| Laravel | `9c60c7777bfa153a9447b44e853cdc49b65a444431d661e7310721468be8bb1c` |
| Phoenix | `22961ae438236d821b6c0cffd1d67f9da5ec18f39cebc245cfca5b34bdeb5099` |

## Limits

Original Phoenix marketplace gates assumed HTTP POST saves instead of native
WebSocket/long-poll messages. Earlier checker snapshots, unfrozen parent captures
and an API setup failure are not final exact-source qualification. Original Laravel
URL-recognition failures remain historical too. Native controls above are distinct
from the parent's frozen-checker follow-up and complete grouped campaign admission.

Setup failures included an incorrect Rails fixture mount, Phoenix origin mismatch
and a scratch container-name collision. Those were corrected without changing
the app contract or gate; interrupted runs are not passes.

This does not close [#1300 Benchmark parity: Drogon in approved workload groups](https://github.com/corten-run/corten/issues/1300).
Its prior parser diagnostic retained four of eight failures and 48 of 96 repeated
tracestate failures. Those are different-source diagnostics, not results of this
base-only refresh, and require separate repair/retest. No filtering or gate
weakening is included here.

Original sanitized development evidence, failed attempts and the unabridged note
remain in operator review artifacts. This concise note omits private branch-history
citations rather than presenting them as merged evidence. No grouped timing
baseline, complete group qualification or root framework/image refresh is claimed.

## Security re-pin (2026-11-23)

[#1376 bench/fullstack runs Rails, Phoenix, Gin and Nuxt on releases with published security fixes, so its production comparison is not each framework's supported configuration](https://github.com/corten-run/corten/issues/1376)
lists published security fixes that the 2026-11-13 refresh predates or did not reach.
New builds take the patched release in each framework and runtime line; no OS base changes.
The exception is the live Gin app's four pre-1.0 `golang.org/x` modules (net, crypto, text,
sys): they cross minor versions on purpose, to the fixed versions the fullstack Gin app
already uses, so both Gin apps build the same versions of the modules this change moves
(their other modules, such as go-isatty, still differ).
Rounds and groups measured before this change keep the versions their commit and receipts
record, and nothing here is a performance measurement.

| App | Change | Advisories fixed |
| --- | --- | --- |
| bench/live Gin | x/net 0.51.0 to 0.62.0, x/crypto 0.48.0 to 0.59.0, x/text 0.34.0 to 0.44.0, x/sys 0.41.0 to 0.50.0, quic-go 0.59.0 to 0.59.1 (the fullstack Gin app's versions); Go stays 1.27.4, the newest release | 16 x/net entries, among them GO-2026-6860 and GO-2026-6866; 30 x/crypto entries, among them GO-2026-6355; GO-2026-5970 and GO-2026-6629 (x/text); GO-2026-5024 (x/sys); GO-2026-5676 (quic-go) |
| Both Phoenix apps | Plug 1.20.3 to 1.20.4, Phoenix 1.8.16 to 1.8.17, LiveView 1.2.13 to 1.2.15; mix.exs floors raised to match | [EEF-CVE-2026-120287](https://osv.dev/vulnerability/EEF-CVE-2026-120287) (multipart length limit), [GHSA-pvfx-rx4x-phrr](https://github.com/phoenixframework/phoenix/security/advisories/GHSA-pvfx-rx4x-phrr), [GHSA-5vmc-qgf8-rw36](https://github.com/phoenixframework/phoenix/security/advisories/GHSA-5vmc-qgf8-rw36), [GHSA-v4p7-3pm2-wq6c](https://github.com/phoenixframework/phoenix_live_view/security/advisories/GHSA-v4p7-3pm2-wq6c) |
| Both Rails apps | Ruby 4.0.9 to 4.0.10 (the image stays Debian 13); Rack 3.2.8 to 3.2.9 | [Regexp and String advisories](https://www.ruby-lang.org/en/news/2026/11/18/multiple-vulnerabilities-in-regexp-and-string/); Rack's [3.2.9 security fixes](https://github.com/rack/rack/blob/v3.2.9/CHANGELOG.md): [GHSA-r243-pfwh-7rpx](https://github.com/advisories/GHSA-r243-pfwh-7rpx), [GHSA-58mf-c3jj-277p](https://github.com/advisories/GHSA-58mf-c3jj-277p), [GHSA-mhj6-xc86-54m8](https://github.com/advisories/GHSA-mhj6-xc86-54m8), [GHSA-frgv-948x-h96g](https://github.com/advisories/GHSA-frgv-948x-h96g), [GHSA-f7cc-57h7-qrcg](https://github.com/advisories/GHSA-f7cc-57h7-qrcg) |
| Spring | Same tags, current digests: Temurin 27.0.1.0.2+1 to 27.0.1.1+4, Maven 3.10.0 and Ubuntu 26.04.1 unchanged | [jdk-27.0.1.1+4](https://github.com/adoptium/temurin27-binaries/releases/tag/jdk-27.0.1.1%2B4), the November Critical Patch Update |

| Image | Published index digest |
| --- | --- |
| `ruby:4.0.10-slim` | `sha256:dc488b2df1731a1523a24a845fc38627b3edde052473c4e7bef06ae4d649fd25` |
| `maven:3.10-eclipse-temurin-27` | `sha256:a83dca2f65c72ace081f55a63231adbd6d88741caa4fdc68f7d5c9e450d1070c` |
| `eclipse-temurin:27-jre` | `sha256:8f8cfda6393f63a029dbe83ceda4c19a31d268184662e96d9641f57afdaf870b` |

The Ruby tag was pushed again on 2026-11-22, so its digest differs from the one the issue's
2026-11-19 comment gives; both are Ruby 4.0.10 on Debian 13. The versions above were read
from the images (`ruby -v`, `java -version`, `mvn -v`, `/etc/os-release`). Mix and Go
regenerated the locks in the apps' own pinned toolchain images. `mix deps.update` also
offered telemetry 1.4.3 and, in the fullstack app, websock_adapter 0.7.2; the new releases do
not require either, so the locks keep 1.4.2 and 0.6.0, and `mix deps.get` in each
environment leaves the locks unchanged. The LiveView entries are exactly what Mix writes:
unlocking `phoenix_live_view` and running `mix deps.get` again (Hex 2.7.0) rewrites them
byte for byte. Hex writes the published requirements in a reduced, equivalent form, so
`~> 0.6 and >= 0.6.16` (Igniter) reads `>= 0.6.16 and < 1.0.0-0` and
`~> 3.3 or ~> 4.0 or ~> 4.1` (Phoenix HTML) reads `~> 3.3 or ~> 4.0`. Bundler moved only Rack
(`bundle update --conservative rack` on the apps' Ruby 4.0.10 image, with each lock's own
Bundler version). Rack 3.2.9 also rejects an unquoted multipart boundary outside RFC 9110's
token grammar; browsers quote or generate valid boundaries, and the checks below pass with it.

After the change, an OSV query batch over the live and fullstack Gin `go.mod` files (with
Go's standard library at 1.27.4), both Phoenix `mix.lock` files and both Rails
`Gemfile.lock` files (270 package versions) returned no advisory; the same query on the
previous files returned the advisories in the table. These are package-version queries, not
an image or OS scan, and OSV did not index Rack 3.2.9's five advisories when queried, so it
reported no Rack advisory before or after that change. The same query over the fullstack Nuxt
app's `package-lock.json` (unchanged here) returns Nuxt 4.6.4 and `@nuxt/nitro-server` 4.6.4,
whose advisories GitHub bounds below 4.6.4 on the 4.x line (OSV's 3.x ranges are open-ended),
and two real matches: glob 13.0.7 (GHSA-3g3m-2fjr-6pw4, fixed in 14.0.2) and minimatch 10.2.6
(GHSA-g3hv-75wg-m249, fixed in 11.0.1). Both are the newest releases of their majors, reached
through Nitro's build-time `@vercel/nft` and `archiver`; neither is in the `.output` the Nuxt
image runs. They stay until a follow-up takes those majors.

Checks on the changed apps, run locally on Docker Desktop with the commit's sources, not on a
benchmark host: catalog fixture and API checks for Spring, Rails and Phoenix (500 JSON records
and 120 page checks per source), marketplace fixture and API checks for the same three (500
records, 264 page checks and 12 profiles per source), [the former app checker](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/check-app.mjs) for each against
Corten, the Rails app's 13 tests (203 assertions) on Ruby 4.0.10, Spring's 19 Maven tests on
Temurin 27.0.1.1+4, Phoenix's 10 tests and `hex.audit`, the former live-delivery journeys for the
live Gin, Rails and Phoenix apps (2 of 2 each; that group is now a load test),
recoverable-live parity for live Rails and Phoenix (6 of 6 each), the live Rails store test
(12 runs) and Phoenix store test (14), and `node --test` over `bench/live` and the
workloads live and deployments suites. The Phoenix catalog image first failed to build when
ex_cldr could not reach `raw.githubusercontent.com` for the German locale; the same build
passed on the next attempt. `mix format --check-formatted` reports seven unformatted files
in the fullstack Phoenix app, the same seven at the commit before this change. After Rack
moved to 3.2.9: [the former app checker](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench/fullstack/check-app.mjs) for Rails and Phoenix, catalog and marketplace fixture and API
checks for Rails, Phoenix and Nuxt (the same counts as above), the former live-delivery (2 of 2) and
recoverable-live (6 of 6) parity for live Rails and Phoenix, the fullstack Rails tests (13
runs, 203 assertions) and the live Rails store test (12 runs) all passed.

### Nuxt tracer refresh

A later lockfile refresh takes `@vercel/nft` 1.11.16 within Nitro's existing
range. That tracer now uses `glob` 14.0.6 and its own `minimatch` 11.0.9.
This removes the old `glob` from the lock, **not** every copy of `minimatch`
10.2.6: `archiver` 8 still takes `readdir-glob` 3, which requires that major.
No override is used. Future Nuxt builds use different build tools; this does
not change an earlier run's inputs or establish a performance difference.

With the lock at `d49e439b5`, the production Dockerfile built. On that image
all 13 catalog, marketplace and alert unit checks passed, as did the marketplace
HTTP suite (three checks, including both fixture and HTTP sources). These are
local build and behavior checks, not a new timed result.

The next lockfile refresh takes that nested `minimatch` to 11.0.10 for
[GHSA-3924-r96c-gp9w](https://github.com/advisories/GHSA-3924-r96c-gp9w),
within `glob`'s existing range. The separate `archiver` path is unchanged.
This changes future Nuxt build inputs, not saved results or measured performance.

### Nuxt cross-spawn refresh

Nuxt's lock takes [`cross-spawn` 7.1.2](https://registry.npmjs.org/cross-spawn/7.1.2)
within the existing `execa` range, without changing its dependency ranges.
[GHSA-ghv9-86vm-4v8m](https://github.com/advisories/GHSA-ghv9-86vm-4v8m) applies to
Windows batch-file launches, not the Linux benchmark image. This refresh changes
the lock for future builds, not the workload or any saved result.

## Phoenix locale library refresh

The standalone Phoenix item-page app moves from `ex_cldr` 2.47.5 to
[2.47.6](https://hex.pm/api/packages/ex_cldr/releases/2.47.6). The
[upstream patch](https://github.com/elixir-cldr/cldr/blob/v2.47.6/CHANGELOG.md)
fixes parsing Maltese rule-based number formats with a grouping separator.
Phoenix's Jason setting, other lock entries and the separate Live Phoenix app
stay unchanged. This changes an input for new builds, not saved results; it does
not imply a speedup.

### Phoenix number and HTML test patches (2026-12-07)

The Fullstack Phoenix lock advances [`ex_cldr_numbers` to 2.38.5](https://hex.pm/api/packages/ex_cldr_numbers/releases/2.38.5)
and takes [`cldr_utils` 2.29.8](https://hex.pm/api/packages/cldr_utils/releases/2.29.8),
its new minimum. The [number formatter patch](https://github.com/elixir-cldr/cldr_numbers/blob/v2.38.5/CHANGELOG.md)
corrects implicit negative signs; the app still supplies its explicit negative
currency pattern. [`lazy_html` 0.1.16](https://hex.pm/api/packages/lazy_html/releases/0.1.16)
is test-only and is not installed by the production release. The app's
dependency ranges, transport pins and the separate Live Phoenix lock stay
unchanged. The two CLDR entries are changed inputs for future Phoenix builds;
they do not change older results or establish a performance difference.

## Python adapter refresh (2026-11-30)

This slice of [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)
changes future build inputs only. It does not change existing result or reservation bytes, or
establish a speedup. The Python 3.15.2 image, app sources, launch commands and profiles stay fixed.

| Pin | Where | First PyPI upload (UTC) | Upstream changes |
| --- | --- | --- | --- |
| FastAPI 0.162.7 -> [0.165.0](https://pypi.org/pypi/fastapi/0.165.0/json) | FastAPI | Nov 18 | [Body limits in 0.164.0](https://fastapi.tiangolo.com/release-notes/#01640-2026-11-18), [form limits in 0.165.0](https://fastapi.tiangolo.com/release-notes/#01650-2026-11-18) and a Starlette 1.6 minimum. The app does not opt into new limits. |
| python-multipart 0.0.33 -> [0.0.34](https://pypi.org/pypi/python-multipart/0.0.34/json) | FastAPI | Nov 16 | [Parser changes](https://github.com/Kludex/python-multipart/releases/tag/0.0.34) affect boundaries and headers. |
| Babel 2.18.0 -> [2.19.0](https://pypi.org/pypi/Babel/2.19.0/json) | Both | Nov 24 | [CLDR 49 and formatting fixes](https://github.com/python-babel/babel/releases/tag/v2.19.0) affect localized output. |
| Granian 2.8.8 -> [2.8.9](https://pypi.org/pypi/granian/2.8.9/json) | Django matched WSGI and ASGI | Nov 20 | [WSGI mid-stream errors and early ASGI connection close](https://github.com/emmett-framework/granian/releases/tag/v2.8.9). |
| HTTPX 0.28.1 -> [0.29.0](https://pypi.org/pypi/httpx/0.29.0/json) | FastAPI and Django matched ASGI | Nov 26 | [Python 3.10 floor and public `FunctionAuth`](https://github.com/encode/httpx/releases/tag/0.29.0); neither needs an app change. Django's WSGI path still uses Requests. |

Django 6.1.3 and Gunicorn 27.0.1 already match PyPI's stable versions at the check date.
Both apps keep Uvicorn 0.54.0. The non-yanked [0.55.0](https://pypi.org/pypi/uvicorn/0.55.0/json)
first shipped at 13:03 UTC on Nov 28 and was less than three days old at the check. This
refresh uses the same waiting window as Cargo as a precaution, not a pip requirement.
[0.55.0](https://github.com/Kludex/uvicorn/releases/tag/0.55.0) supports Python 3.15 but changes
HTTP header handling and logs the raw request target; rerun the native gates when taking it.

Local Docker Desktop amd64 builds used the actual production Dockerfiles (FastAPI and Django
defaults, matched and matched-ASGI). `pip check` passed in all four images. The build log and
`pip freeze` give the resolved dependencies, including Starlette 1.10.0 in FastAPI; these
requirements pin direct dependencies, not an entire transitive lock.

FastAPI's 29-test suite passed in each profile, its native HTTP driver passed all 86 checks,
and its serialization trace passed in both profiles. Django ran 50 tests in each of defaults
and matched (seven and one expected skips respectively); six real socket tests, including the
shipped matched-ASGI entry point, passed. Check-only Catalog and Marketplace parity passed
for both default images in both fixture and API modes: 500 JSON records per app/source,
plus 120 page checks and eight browser profiles for Catalog and 264 page checks and 12
profiles for Marketplace. Django's matched WSGI image also passed its bounded Marketplace
qualification and browser gate in both source modes. These are local correctness checks,
not grouped qualification or evidence about resistance to a connection flood.

## Uvicorn 0.55.0 refresh (2026-12-01)

FastAPI and all rebuilt Django images move from 0.54.0 to the non-yanked
[Uvicorn 0.55.0 wheel](https://pypi.org/project/uvicorn/0.55.0/), first uploaded at
13:03 UTC on Nov 28. It has cleared the three-day waiting window. The
[upstream release](https://github.com/Kludex/uvicorn/releases/tag/0.55.0) adds Python 3.15
support, logs the raw request target and changes HTTP and WebSocket handling. The Python
base image and launch commands do not change. Django installs Uvicorn in the shared
image layer, but only its Live ASGI entry point runs it. Default and matched Django
still use Gunicorn and Granian respectively.

This changes the dependency input for new builds, not the saved versions or results.
Run the existing FastAPI native HTTP and Django Live ASGI checks before measuring those
new builds. Do not infer a speedup for either adapter from the upstream release.

## Laravel package refresh (2026-12-01)

Both Laravel benchmark locks move to [Laravel 13.45.0](https://github.com/laravel/framework/releases/tag/v13.45.0),
[Octane 2.26.0](https://github.com/laravel/octane/releases/tag/v2.26.0),
[Reverb 1.14.0](https://github.com/laravel/reverb/releases/tag/v1.14.0),
[Tinker 3.2.0](https://github.com/laravel/tinker/releases/tag/v3.2.0) and
[Livewire 4.4.10](https://github.com/livewire/livewire/releases/tag/v4.4.10).
Composer also updates HttpFoundation, HttpKernel, Mailer and Routing and adds
the Symfony DeepClone polyfill. Neither recipe's base image, app code or
JavaScript lock changes in this refresh.

Reverb changes connection and channel accounting, and the Live app bundles
the installed Livewire client. Verify the native socket limits and browser
recovery as well as the HTTP parity checks before measuring these builds.
Saved results remain on their original dependency inputs; these updates do
not establish a speedup or full workload qualification.

## Rust pin-projection refresh

The workspace and the two Leptos apps take `pin-project` and
`pin-project-internal` 1.2.0; the macro uses the Syn 3 version already in each
lock. The workspace and nine standalone app locks move `pin-project-lite`
from 0.2.17 to 0.2.18. The HTTP/2 probe keeps the lock that goes with its
recorded results. The locks that already used the new versions are unchanged.

New builds from these locks have different dependency inputs. This refresh
does not change workload definitions, update old results, or imply a speedup.

### Avoid the yanked pin-project-lite releases

New Rust builds use [`pin-project-lite` 0.2.19](https://github.com/taiki-e/pin-project-lite/releases/tag/v0.2.19)
in place of yanked 0.2.17 and 0.2.18. Corten requires at least 0.2.19; the
workspace, standalone apps and current HTTP/2 probe lock it. No other registry
pin, measured workflow or saved result changes. Reproduce an earlier run at its
recorded commit rather than using these dependencies to compare with its result.

## React Router and TanStack bot detection

Both benchmark apps now lock [`isbot` 5.2.5](https://registry.npmjs.org/isbot/5.2.5).
React Router's direct pin was 5.1.40; TanStack Start's transitive dependency
resolved to 5.2.3. The framework versions, Node image, and launch commands stay
the same. Keep saved results on the versions they recorded and verify adapter
parity before measuring an image built with these locks. No speedup is implied.

## Rails Puma refresh (2026-12-01)

Fullstack Rails and Live Rails move from Puma 8.0.3 to
[8.1.4](https://rubygems.org/gems/puma/versions/8.1.4). The [upstream release](https://github.com/puma/puma/releases/tag/v8.1.4)
changes HTTP/1 request framing and connection handling. Bundler regenerated both locks with
only the Puma version changed; the Ruby image, app sources, launch commands and workload
definitions stay fixed.

Compare later builds using their recorded lock and image. Saved results and reservations
retain their original dependencies. Run the existing Rails conformance and parity checks
before measuring the new builds. This refresh makes no performance claim.

## Rails WebSocket dependencies

The Fullstack Rails and Live Rails locks take [websocket-driver 0.9.2](https://rubygems.org/gems/websocket-driver/versions/0.9.2)
and [websocket-extensions 0.3.0](https://rubygems.org/gems/websocket-extensions/versions/0.3.0),
up from 0.8.2 and 0.1.5. Bundler regenerated each lock with its own pinned
version; no unrelated gem, app source, base image, or workload definition changed.
The production builds passed their existing Rails tests, and Live Rails passed
the six bounded Action Cable browser scenarios with these locks.

These locks are inputs to future builds. Saved results and reservations retain
their original dependencies. The checks establish compatibility in those cases,
not a performance improvement.

## Catalog Proa 0.4.3

Superseded by 0.4.5 on 2026-12-28 (above). This refresh pinned both [`proa`](https://crates.io/crates/proa/0.4.3)
and [`proa_framework_axum`](https://crates.io/crates/proa_framework_axum/0.4.3)
at 0.4.3, up from 0.4.1. Their required lock changes include the Proa and
RSJS companion crates. The adapter, feature flags, image recipe, and Catalog
workload are unchanged.

Hosted Catalog parity checks Proa's production image when its files change. Check
it by hand with the [explicit Catalog group's fixture and API checks](../catalog/README.md#explicit-catalog-page-group)
before measuring it.

These dependencies are inputs to future builds. Saved results and reservations
keep the inputs they recorded; the Proa 0.4.1 admission pilot is still a 0.4.1
result. Do not infer a speedup from this refresh.

## FrankenPHP 1.14.2 security release (2026-12-20)

Both Laravel recipes move from FrankenPHP 1.14.1 with PHP 8.6.0 to the same
digest-pinned [FrankenPHP 1.14.2](https://github.com/php/frankenphp/releases/tag/v1.14.2)
image with PHP 8.6.1 ZTS, keeping the explicit `mbstring` install. The release
fixes 13 FrankenPHP advisories, including worker-mode ones that keep a previous
request's session ID or body, and PHP 8.6.1 fixes 15 PHP vulnerabilities. The
release was published 2026-12-17T18:49Z, but the `1.14.2-php8.6-trixie` tag is
rebuilt daily on Debian updates, so the wait runs from the pinned build, pushed
2026-12-20T04:28Z, as for the Composer image above; this change lands after
2026-12-23T04:28Z. Run the Laravel apps' existing Catalog, Live and fullstack
correctness checks before measuring these builds; hosted CI builds only the
Fullstack image. Future Laravel builds change their measured runtime; saved
results keep the images they recorded.

## Django, FrankenPHP, and Nuxt security patches (2026-12-03)

Django moves from 6.1.3 to [6.1.4](https://www.djangoproject.com/weblog/2026/dec/02/security-releases/)
in the shared requirements used by the default, matched, and matched-ASGI
images. Both Laravel recipes take the same digest-pinned
[FrankenPHP 1.14.1](https://github.com/php/frankenphp/releases/tag/v1.14.1)
image, retaining PHP 8.6.0 ZTS and the explicit `mbstring` install.

Nuxt's lock takes `node-forge` 1.4.4, `terser` 5.51.4, and `tar` 7.5.24
within the existing dependency ranges. The first two take the fixes in
[node-forge's advisory](https://github.com/advisories/GHSA-w73w-hhm4-q25p) and
[terser's advisory](https://github.com/advisories/GHSA-6jpm-p5cq-9q44).
`tar` 7.5.24 addresses [one advisory](https://github.com/advisories/GHSA-ph3c-p786-j4rp);
it does not resolve the advisories that require `tar` 8. The benchmark's
`@mapbox/node-pre-gyp` 2.0.3 still declares `tar` `^7.4.0`, so taking `tar` 8
requires a compatible upstream update. No version-range override is used. See
[#2686 Nuxt benchmarks still resolve tar 7 through node-pre-gyp after the compatible security refresh](https://github.com/corten-run/corten/issues/2686).

These are inputs to future builds, not changes to saved results or reservations.
They do not establish deployed exposure or a performance change. Run the existing
adapter and browser correctness checks on the new images before measuring them.

## Livewire 4.4.11 security refresh (2026-12-03)

Both Laravel benchmark locks take [Livewire 4.4.11](https://github.com/livewire/livewire/releases/tag/v4.4.11),
whose release notes recommend upgrading for security fixes. The Browser DOM
check accepts only the public script marker from that revision's asset manifest.
The retired-form listener hook is unchanged; this does not resolve
[#2634 Fullstack Browser Laravel retains a submit listener that changes detached Marketplace DOM](https://github.com/corten-run/corten/issues/2634).
Future builds have a different dependency input; results and existing reservations
stay pinned to their measured source. Replay each result with its measured checkout.

## Astro and its Node adapter (2026-12-03)

The Astro benchmark app moves from 7.4.11 to [Astro 7.4.14](https://www.npmjs.com/package/astro/v/7.4.14)
and from 11.1.12 to [the Node adapter 11.1.15](https://www.npmjs.com/package/@astrojs/node/v/11.1.15).
npm resolved their updated build and runtime dependencies in this app's own lock.
The standalone adapter mode, middleware preload, Node image and workload definitions are unchanged.
These dependencies change future build inputs; replay saved runs with their measured checkout.
This refresh does not establish a speedup or qualify a new result.

The Astro app's build also takes the
[`@types/node` 24.19.4 patch](https://www.npmjs.com/package/@types/node/v/24.19.4),
keeping the 24.x declaration line. Only that lock entry changes; the `undici-types`,
TypeScript, Astro, and Node adapter pins are unchanged. This updates a future
build input, not a timing result or an existing reservation.

## React Router and TanStack Start build tools (2026-12-03)

The two apps move from Vite 8.3.8 to [Vite 8.4.1](https://www.npmjs.com/package/vite/v/8.4.1).
TanStack Start also takes the [Vite React plugin 6.3.1](https://www.npmjs.com/package/@vitejs/plugin-react/v/6.3.1),
up from 6.3.0. Their framework pins, Node image, application code, and workload
definitions are unchanged. The compiler and its lock dependencies are different
inputs to future builds, so name the change when comparing build costs or compiled
assets. Saved results and reservations retain their measured inputs. This refresh
does not establish a performance change.

## React Router framework patch (2026-12-04)

The standalone React Router app takes [React Router 8.5.3](https://github.com/remix-run/react-router/blob/react-router%408.5.3/CHANGELOG.md#v853)
for the router, Express and Node adapters, and build package. This includes the
8.5.2 fixes; among the two releases are changes to discarded HEAD bodies, form
submission, and navigation. React, Vite, the Node image, app code and workload
definitions keep their existing pins or bytes. The framework and its resolved
dependencies change future builds and compiled assets, not the inputs of saved
results or pinned reservations. No performance effect was measured.

## Rails Bootsnap (2026-12-04)

The Fullstack and Live Rails locks take [Bootsnap 1.26.2](https://rubygems.org/gems/bootsnap/versions/1.26.2).
The Ruby image, Rails, Puma and the rest of each lock stay unchanged. Both image
builds install the gem, but only Fullstack Rails loads it at boot. This refresh
does not measure build or boot time. Existing results and reservations retain
their original inputs.

## FastAPI framework patches (2026-12-04 and 2026-12-06)

The FastAPI benchmark app takes [FastAPI 0.165.1](https://github.com/fastapi/fastapi/releases/tag/0.165.1),
which fixes multiple upload pickers in Swagger UI and updates translations.
The app retains Uvicorn, OpenTelemetry and the Python image pins. The FastAPI
patch changes a future build input, not a saved result or pinned reservation.
No performance effect was measured.

The FastAPI benchmark app then takes [FastAPI 0.165.2](https://github.com/fastapi/fastapi/releases/tag/0.165.2),
which supports the public OpenTelemetry 1.46 logging API. OpenTelemetry 1.46.1,
Uvicorn, the Python image, and the production command keep their existing pins
or settings. This changes future FastAPI builds, not saved results or pinned
reservations. No performance effect was measured.

## Gin catalog and marketplace Go modules (2026-12-05)

The Fullstack Gin app moves to [currency 1.5.1](https://github.com/bojanz/currency/releases/tag/v1.5.1)
and [x/net 0.63.0](https://proxy.golang.org/golang.org/x/net/@v/v0.63.0.mod).
Currency brings CLDR 49 and requires apd 3.2.3. The Gin, templ, Go image and Live Gin
pins stay unchanged. This changes future build inputs, including locale data, without
changing the workload contract. Saved runs retain their measured source and images;
this refresh does not establish a timing change.

## Matched Django Granian patch (2026-12-06)

The matched WSGI and ASGI images take
[Granian 2.8.10](https://github.com/emmett-framework/granian/releases/tag/v2.8.10),
which fixes TLS key loading and updates Prometheus handling and dependencies.
The default Gunicorn and Live Uvicorn dependency pins and commands stay unchanged,
as do both matched profiles' launch settings. Fresh default builds still copy the
changed source files into their image, but do not install Granian. Saved results
and pinned reservations retain their original inputs. No performance effect was
measured.

## Fullstack Gin x/crypto refresh (2026-12-07)

The Fullstack Gin app moves from x/crypto 0.59.0 to
[0.60.0](https://proxy.golang.org/golang.org/x/crypto/@v/v0.60.0.mod),
whose x/net requirement matches the app's existing 0.63.0 pin. The Live Gin
lock, Go image, and workload are unchanged. This changes a dependency input for
future builds, not the measured inputs of saved results. No performance effect
was measured.

## Fullstack Express Helmet (2026-12-09)

The Fullstack Express app takes [Helmet 9.0.0](https://github.com/helmetjs/helmet/blob/v9.0.0/CHANGELOG.md#900---2026-12-08)
for its matched profile. The pinned Node 26 already meets the new Node 22 minimum,
and the profile supplies directive arrays and a nonempty referrer policy. The
middleware settings, default profile, Live Express app and existing reservations
are unchanged. This changes a dependency input to future builds, not earlier
results. No performance effect was measured.

## Gin Go security refresh (2026-12-09)

Both Gin apps moved to [Go 1.27.5](https://go.dev/doc/devel/release#go1.27.5)
on the same digest-pinned Alpine 3.24 builder, and both modules selected
[`golang.org/x/net` v0.64.0](https://proxy.golang.org/golang.org/x/net/@v/v0.64.0.info).
The Live app also took the required `x/crypto` v0.60.0. The Gin framework,
Debian runtime bases, and workload settings did not change. The refresh changed
the Go standard library and module graph for subsequent builds; earlier results
retain the inputs they recorded. No performance effect was measured.
See the [later Alpine 3.25 builder pin](../workloads/version-refresh-go.md#alpine-325-builder-for-gin).

## Rails Puma (2026-12-09)

Both Rails locks take [Puma 8.2.0](https://github.com/puma/puma/releases/tag/v8.2.0).
It adds a Date response header, tightens HTTP parsing and bounds the time to
receive request headers. Its Ruby and nio4r requirements are unchanged. The
Rails app source, server configuration and all other locked gems stay unchanged.
Future builds use the new Puma; pinned reservations and saved results keep
their original inputs. No performance effect was measured.

## Matched Django Granian 3 (2026-12-30)

The matched Django images, and the default Mixed ASGI image, take
[Granian 3.0.0](https://github.com/emmett-framework/granian/releases/tag/v3.0.0),
published 2026-12-29. The launch command is unchanged, but its `--backpressure 1000`
now limits requests queued for Python instead of open connections
([Django production notes](apps/django/production.md#deployment)). The default Mixed
ASGI image passes no `--backpressure`; its limit is Granian's default, 1024, with the
same new meaning. The WSGI and ASGI
apps and the default Gunicorn image are otherwise unchanged. Saved results keep
Granian 2.8.10. No performance effect was measured.
