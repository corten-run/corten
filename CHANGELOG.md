# Changelog

Notable changes to Corten. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Corten is pre-1.0, so any minor version may change the API.

## Unreleased

Pending entries are in [changelog.d/](changelog.d/).

## 0.4.0 (2026-12-14)

- **Breaking:** `class={on.then_some(Selected)}` (or a quoted outside name) in a view makes `on` a property: set `row.on` in a script. A view already written so must now give `on` to `fill`, `rows().replace` and `rows().push`.
  [#3293 A view cannot bind class to a parameter, so a js-framework-benchmark entry sets the selected row's class by hand and earns the manual-DOM note](https://github.com/corten-run/corten/issues/3293).

- **Breaking:** Only a plain `class` attribute names a component's classes: `data-class={Title}` takes `Title` from Rust's scope, so a stylesheet class there no longer compiles; write `data-class={Title.name()}`.
  [#3293 A view cannot bind class to a parameter, so a js-framework-benchmark entry sets the selected row's class by hand and earns the manual-DOM note](https://github.com/corten-run/corten/issues/3293).

- **Breaking:** When updating the copied kit, add `surface: CardSurface::Raised` to existing `Card` and `CardPanel` values. Custom themes must supply `--muted` even for raised cards. Use `Outline` for a border without a shadow or `Muted` for a tint without either. [#2101 Kit Card and CardPanel cannot express a quiet surface independently of density](https://github.com/corten-run/corten/issues/2101).

- **Breaking:** HTTP/1 `CONNECT` accepts only a host and port as its target. A path or absolute URL
  gets `400 Bad Request` before a route handler runs. Use `App::connect`
  for tunnels. [#2637 Decide whether a CONNECT with a path target is refused before routing on hyper's connection](https://github.com/corten-run/corten/issues/2637)

- **Breaking:** Rebuilding a request without extensions now causes 500s for `Req`, `Signal`, body, address and zone readers;
  `Nonce` rejects under `App::api`. `Req`, `Signal`, `Nonce` and `Option<ClientIp>` now reject with `Response`, `Body` with
  `BodyRejection`; `ClientIp::of` returns `Result`. Use `app.test()`. [#3047 Design a typed router that is safe to serve without App](https://github.com/corten-run/corten/issues/3047)

- **Breaking:** `Feed::backfill` requires deserializable rows. Exhaustive matches need `ApplyError::RowIdMismatch`. After upgrade, refresh replicas that may have loaded bad snapshots or patches. [#2897 A feed write that changes a row's id through Tx::get_mut keeps it under the old key, so a client that loads the next snapshot keeps a row the server removed](https://github.com/corten-run/corten/issues/2897).

- **Breaking:** Change `dialog::modal(target)` to `dialog::modal(target, signal)`. The connect handler
  now names the element lifetime it already used to clean up; modal behavior is unchanged.
  ([#2954 corten_ui::dialog::modal(target) passes the element's signal through corten::script::__private, so its call hides what it holds and no app could write the same wrapper](https://github.com/corten-run/corten/issues/2954)).

- **Breaking:** `SetCookie::path` percent-encodes a non-ASCII path as browsers request it, so the cookie comes back. It panics on a path no request matches (`?`, `#`, `|`, `%2e`, over 1,024 bytes); `try_path` returns an error. [#3051 SetCookie::path sends a non-ASCII path as raw UTF-8, which RFC 6265 does not allow and Chromium never matches, so the cookie is stored but never sent back](https://github.com/corten-run/corten/issues/3051)

- **Breaking:** A single component tag in `html!` now keeps the caller's scope, even
  when a macro or factory builds a button for another component's children. If returning
  that tag as a concrete type such as `Label<'static>` gives E0308, return `impl Render`
  instead. Borrow the view as `&dyn Render`, not `&Label`. `Built<T>` no longer implements
  `Deref`: use `&view.props` for the fields alone, or construct `Label { text }` directly
  if the function should return props rather than a view.
  [#3231 A button built by a macro or factory in component children takes the receiving component's scope](https://github.com/corten-run/corten/issues/3231)

- **Breaking:** [Corten now serves every HTTP/1 connection itself](https://github.com/corten-run/corten/issues/2846). Remove `App::own_http1` calls; use `App::strict_pipelining(true)` for flush-before-next-request ordering.
  Response trailers and `Trailer` are omitted, and Corten writes standard reason phrases. Move metadata to a header or body. See the [upgrade and tunnel migration](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#cortens-own-connection).

- **Breaking:** an app's `ToJson` can no longer override the hidden `__into_response` hook to send
  a whole `Response` of its own (it returns a type only Corten can make); implement `write_json`,
  which `Json<T>` sends as before, and return a response type of your own for anything else
  ([#1895 Keep a Public answer whose handler rendered a submit key out of shared caches, however it was rendered](https://github.com/corten-run/corten/pull/1895)).

- **Breaking:** Pass the URI to `Policy::same_origin(method, uri, headers)`. Without `Sec-Fetch-Site`, a write previously accepted because `Origin` matched `Host` now gets 403 if it differs from the target authority. Forward a path and public `Host`, or a public absolute URL. [#2128 Use the target authority consistently for absolute-form requests](https://github.com/corten-run/corten/pull/2128).

- **Breaking:** `corten dev` refuses a `--port` that is not 1 to 65535, where `--port 0` reached the app, and any argument but `--port`, which it passed over; it now also reads `--port=<port>`, as `corten build` does ([#2153 Read corten dev's --port as corten build reads it, and refuse what dev does not take](https://github.com/corten-run/corten/pull/2153)).

### Upgrading from 0.3

Upgrade the `corten` CLI and all Corten crates together to 0.4.0, including any CLI
version pinned in a Dockerfile. Apply the API and copied-kit changes above, update
and commit the app's `Cargo.lock`, then run `corten check`. Preserve request extensions
in middleware and test through `app.test()`. Refresh feed replicas that may contain
mismatched row IDs.

Review [Corten's own connection](docs/guide/app.md#cortens-own-connection) and retest
proxy writes, protocol switches and tunnels. If a client sends `Transfer-Encoding: gzip, chunked`,
send the uncompressed body with plain `chunked` framing instead. The server now returns
`501` and closes the connection before dispatching an unsupported transfer coding.

### Known issues

With the opt-in `App::per_core()` runtime, a burst of new TCP connections can briefly
delay requests on established connections during the first wave of arrivals. If that
latency matters, omit `.per_core()` and use the default runtime.
See [#3147 A burst of new connections stalls in-flight requests on per_core() workers for 44 to 88 ms](https://github.com/corten-run/corten/issues/3147).

### Other changes

- The default server accepts connections without the extra future used to track a `per_core()` worker's batch. The eight-accept bound on workers is unchanged ([#3258 Win back the counted instructions #3149 added on close and refusal rows](https://github.com/corten-run/corten/issues/3258)).

- Fullstack Browser now builds with Rust 1.100.1 and Node 26.15.0.
  [#2555 Every Rust benchmark image builds on rust:1.100.0 while 1.100.1, the Iterator inference regression fix, has an official rust:1.100.1-trixie image since 2026-11-30](https://github.com/corten-run/corten/issues/2555) and [#2684 Framework CI and every Node benchmark image pin Node 26.13.1 while 26.14.0, the newest LTS release, has had official images since 2026-12-01](https://github.com/corten-run/corten/issues/2684).

- Run [Client Heavy](https://github.com/corten-run/corten/tree/main/bench/client-heavy) through `node bench/remote.mjs --group client-heavy`. The comparison checks each sample during the run. The old browser drivers, saved-run verifiers and repeat-mount diagnostic are gone.

- Run comparisons through the [remote group runner](https://github.com/corten-run/corten/blob/main/bench/REMOTE.md).
  The standalone Fullstack, TCP_NODELAY and HTTP/2 drivers are retired. Request Cost, placement trends and paired instruction counts remain.

- The [nine benchmark reports](https://github.com/corten-run/corten/tree/main/bench/results) stay in the checkout.
  Older raw output is in the [benchmark archive](https://github.com/corten-run/corten/tree/50a0d96e37f1aa2d45040bb6448eacdafc0c6790/bench) instead.

- Run each of the nine [benchmark groups](https://github.com/corten-run/corten/tree/main/bench/workloads) with `node bench/remote.mjs --group <name>`. The separate planner, deployment experiments and multicore pilot are gone.

- Feature `compress-rust` builds Corten's compression without zstd, so with no C compiler; browsers that offer zstd get gzip or Brotli. `compress` is unchanged.
  [#3268 A Corten app needs a C compiler only for zstd: four ways to remove it, measured, and a pure-Rust compress-rust feature recommended](https://github.com/corten-run/corten/issues/3268)

- A page, patch or JSON up to 16 KiB compressed per request now goes out as gzip, not Brotli, to a client offering both at one weight without zstd (Safari before 26.3, CloudFront with both on): [Corten's own gzip](https://github.com/corten-run/corten/pull/3226). With planned reads not measured, JSON and text of 1.4 to 16 KB took 19.9% to 23.8% fewer cycles a request on one host ([measured](https://github.com/corten-run/corten/pull/3226#issuecomment-7676318199) at `9480ab38dd` against `438f3c461b`). See [Response compression](https://github.com/corten-run/corten/blob/main/docs/guide/deploy.md#response-compression).

- A connection served through `serve_wrapped` or `serve_wrapped_with` holds less memory while it waits: its task keeps room for the wrapping step (a TLS handshake) or for the connection served after it, not both. Measured with jemalloc, a held TLS 1.3 connection over tokio-rustls took about 5.6 KiB less.
  ([#3223 Hold less memory for each idle connection](https://github.com/corten-run/corten/pull/3223))

- On Corten's HTTP/1 server, a buffered JSON API `POST` that takes `Params` and `Json<T>` can run its handler and stages in one future, still behind the host and same-origin checks, including one that carries a cookie or `Authorization`; a refused write, credentialed or not, never reaches the handler. [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path).
  [#3091 Bind write handlers without moving the same-origin check](https://github.com/corten-run/corten/issues/3091).

- On Corten's HTTP/1 server, a buffered JSON or text API `GET` or `HEAD` that takes only `Params` now runs its handler and stages in one future when the request carries a `Cookie` or `Authorization`, as it did without them; the answer is the same private one for every caller, and the handler runs for each request. [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path).
  [#3093 Keep caller-sensitive cache decisions outside the fixed field block](https://github.com/corten-run/corten/issues/3093).

- A page's own document, served directly by Corten's connection, has its security headers written from bytes made at startup instead of being added one by one: the same headers in the same order, with nothing to change in the app.
  [#3094 Bind page routes without bypassing validators, layout or CSP](https://github.com/corten-run/corten/issues/3094).

- On eligible JSON and text API reads, Corten passes the matched URL straight to `Params`.
  Path decoding and invalid-query responses stay the same.
  [#3095 Supply typed URL readers from the existing match](https://github.com/corten-run/corten/issues/3095)

- Both Phoenix benchmark apps take the hpax 1.1.1 security fixes. Fullstack also takes
  decimal 3.2.1 and Mint 1.12.0.
  [#3198 Both Phoenix benchmark apps lock hpax 1.1.0, with three CVEs published 2026-12-11, and the Fullstack one decimal 3.2.0 with a fourth; the fixes are inside the locks' constraints](https://github.com/corten-run/corten/issues/3198)

- Under `Policy::hsts`, an unstaged route's plain answer on Corten's own connection writes its
  security lines from one block prepared at startup, cutting the cost the line added. Answers are
  unchanged byte for byte.
  [#3228 Unstaged answers with hsts cost about 335 more instructions since Strict-Transport-Security was added to them](https://github.com/corten-run/corten/issues/3228)

- Pages with a `NumberField` load a smaller script. The keys and buttons still follow the exact decimal step.
  [#3247 Shrink NumberField's served script after the fine-grid fix](https://github.com/corten-run/corten/issues/3247)

- Request Cost now counts the connection task for abandoned uploads, so waiting for the timeout does not add scheduler work to the comparison. [#3251 Make Request Cost's abandoned-upload-cap-own windows count the same work, so timer noise stops failing unrelated changes](https://github.com/corten-run/corten/issues/3251)

- The example site's OpenTofu configuration now installs DigitalOcean provider 2.111.0 instead of 2.109.0 from its lock file.
  See [#3252 corten-site's OpenTofu lock still holds the DigitalOcean provider at 2.109.0 while 2.110.0 and 2.111.0 are out within its 2.107 requirement](https://github.com/corten-run/corten/issues/3252).

- The JSON API benchmark now splits HTTP record reads across two fixed workers and checks CPU headroom for each process.
  [#3253 JSON API cannot verify its HTTP-upstream timing because its single Node upstream saturates for Corten, axum + Maud and ntex](https://github.com/corten-run/corten/issues/3253)

- Request Cost now counts a live feed from subscription through release when the client disconnects while the feed is idle. [#3259 Count an idle feed stream's teardown on client disconnect in Request Cost](https://github.com/corten-run/corten/issues/3259)

- Corten's own tests now declare Tokio 1.50 as their minimum. Apps can still use Tokio 1.47.
  [#3291 The crate's tests do not build below tokio 1.51.1, and at 1.51.1 one paused-clock upload test reads 30.016 s for 30 s](https://github.com/corten-run/corten/issues/3291)

- The JSON API benchmark refuses an upstream pinned to fewer CPUs than its two workers or to CPUs the host lacks, keeps its shared upstream through a k6 timeout, and checks each worker's receipt in functional, failed-sweep and cold checks.
  [#3284 Keep the JSON API's two upstream workers honest under narrow CPU pins, k6 timeouts and per-worker checks](https://github.com/corten-run/corten/pull/3284)

- Eligible buffered JSON and text API reads also use the planned HTTP/1.1 path when the client offers compression, as browser and Node `fetch` reads do by default, and answer with the same coding, `Vary` and bytes as before, with no app changes. [#3092 Plan buffered JSON when the client offers compression](https://github.com/corten-run/corten/issues/3092)

- The README now leads with status, requirements and a quick start through edit, check and build, compares Corten with other choices, and dates each benchmark result. See [#3264 Revamp the README: status, requirements and comparison up front](https://github.com/corten-run/corten/pull/3264).

- A request's extension map is reused on its thread once its last extractor (one that reads only
  the request's parts) or a planned API read or write is done with it, if it holds at most seven
  entries, so the next request on that thread need not allocate one.
  [#2838 With 32,000 connections each waiting 10 ms, Corten serves 51% of ntex's rate at 1.9 times its CPU a request (HttpArena async)](https://github.com/corten-run/corten/issues/2838)

- Fullstack Browser now checks visible Marketplace journeys with and without JavaScript.
  A dependency update no longer requires a [compiled asset repin like the Leptos update](https://github.com/corten-run/corten/pull/3236).

- [corten.run](https://corten.run) now shows the latest run of every workload group, with its date, host and report and where Corten trails, and names the current release; rounds r16 and browser-4 are kept as earlier rounds. See the [benchmark results](https://github.com/corten-run/corten/blob/main/bench/results/README.md).

- Catalog group rounds now retain runtime versions observed in the built images after timing. Earlier rounds keep their original evidence.
  [#1393 bench/fullstack builds on .NET 10, Java 25, Ruby 3.4, PHP 8.4, Python 3.14, Elixir 1.19/OTP 28 and Node 24 while each runtime's newest stable is a line ahead](https://github.com/corten-run/corten/issues/1393)

- The [request-cost kit](https://github.com/corten-run/corten/blob/main/bench/request-cost/README.md#the-cases) counts Corten's own HTTP/1.1 reply when an abandoned upload reaches its discard cap, and verifies the reads without closing the client's sending side.
  ([#2724 Count the half-close paths of Corten's own HTTP/1.1 connection in the request-cost kit](https://github.com/corten-run/corten/issues/2724))

- Ordinary responses on the default HTTP/1 connection take fewer instructions. Response-version handling and its debug log are unchanged.
  See [#2472 The answer-version check costs hyper's default connection about 21 instructions a request where one comparison was expected](https://github.com/corten-run/corten/issues/2472).

- An answer marked HTTP/0.9 or HTTP/3 is now marked HTTP/1.1 before it is encoded, on both
  connections. Before, hyper's connection panicked unless the request was HTTP/1.0, and Corten's
  own closed.
  See [#2391 A handler's answer marked with a version HTTP/1.1 cannot carry (HTTP/3, HTTP/0.9) panics hyper's connection task on the default connection, where Corten's own connection refuses it](https://github.com/corten-run/corten/issues/2391).

- Staged [API answers](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#json-only-routes) omit the default `Referrer-Policy` and rely on CSP to deny framing. A stricter referrer policy still applies, and a report-only CSP keeps `X-Frame-Options: DENY`.

- On Corten's HTTP/1 server, a buffered JSON API read can run the handler and its stages in one future and write the scope's fixed headers together, without changing the route declaration. [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path).
  [#3049 Bind planned JSON reads at startup in App](https://github.com/corten-run/corten/pull/3049), part of [#3030 Corten's defaults are not built from public primitives](https://github.com/corten-run/corten/issues/3030).

- Fullstack Browser checks Astro's same-document actions against its served router module and verifies cleanup across a real Home document navigation. See [#1312 Benchmark parity: Astro in approved workload groups](https://github.com/corten-run/corten/issues/1312).

- Whole-body readers no longer poll frames or grow a temporary buffer for `Body::empty()` or a body Corten already holds whole, such as most fixed-length bodies received with their head, when it fits the limit. [#2835 Corten serves HttpArena's baseline at 72% of hyper's rate and limited-conn at 62%, at about 1.6 times its CPU a request](https://github.com/corten-run/corten/issues/2835)

- A monitored benchmark recognizes its own verified SSH listener when drained setup receipts name different listener identities. Unrelated sessions still block timing. [Monitored admission](https://github.com/corten-run/corten/issues/2591).

- Fullstack Browser waits for Astro's announced route and completed transition before sampling the settled page. See [#1312 Benchmark parity: Astro in approved workload groups](https://github.com/corten-run/corten/issues/1312).

- New dedicated benchmark hosts bound and report the first APT index update without changing package sources or saved runs. See [#2453 Bound the fresh benchmark droplet apt update after Mixed r154 times out before setup](https://github.com/corten-run/corten/issues/2453).

- Fullstack Browser benchmark runs allow five minutes each for the cleanup checkpoint and final executable hash. Cancellation releases the runner's wait for cleanup, and revocation during the final hash prevents proof publication. [#2347 Fullstack Browser r122 refuses at the final executable hash because ctime changed](https://github.com/corten-run/corten/issues/2347).

- [Fullstack Browser](https://github.com/corten-run/corten/tree/main/bench/fullstack-browser) can report a canceled Corten Home request as a complete failure when the exact browser context closes without additional work or errors. A canceled request still cannot qualify.

- Fullstack Browser can bundle a completed cell's compressed evidence pages without changing raw page bytes or measurement criteria. Older evidence still replays. [#2349 Fullstack Browser r122 exhausts the 50,000-file native evidence budget](https://github.com/corten-run/corten/issues/2349).

- The catalog count (`bench/fullstack/count-pairs.mjs`) counts three loads in each invocation and reads the least, reports each side's slow loads, and sends a count to the maintainer when its change's slow loads, `head` less `base`, rise by more than a margin.
  [#2150 The catalog count reads json a miss for an image against itself (bound +9.85%), so it cannot hold or clear a pull request](https://github.com/corten-run/corten/issues/2150)

- The benchmark observer can record a container that stops during its process census when the first census is empty and Docker confirms the same container stopped. This follows [#2188 Record a Docker exit proved by the closing benchmark inspect](https://github.com/corten-run/corten/pull/2188).

- The [Corten Marketplace benchmark app](https://github.com/corten-run/corten/blob/main/bench/marketplace/corten/README.md) opens Home in one document request instead of first fetching a page for a different shell.

- Benchmark checks now catch missing evidence families and protect the Corten-only diagnostic list.
  [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- The FastAPI benchmark app now exposes a liveness endpoint and serves an HTML error when a marketplace page's upstream read fails. [Benchmark parity: FastAPI in approved workload groups](https://github.com/corten-run/corten/issues/1298).

- A failed [benchmark host lookup](https://github.com/corten-run/corten/blob/14397b31eb9ee5dc4aa4845ba46c93837e6a69a8/bench/workloads/CLOUD.md) no longer leaves the collect lock behind when the request and worker are confirmed closed.
  ([#2947 Terminal benchmark collection keeps its lock after a read-only provider lookup fails](https://github.com/corten-run/corten/issues/2947))

- [Benchmark collection](https://github.com/corten-run/corten/blob/14397b31eb9ee5dc4aa4845ba46c93837e6a69a8/bench/workloads/CLOUD.md) reserves the download file after checking the host. A failed lookup no longer leaves an empty file that blocks the next collect.
  ([#2949 Reserve the benchmark archive download only after the host lookup succeeds](https://github.com/corten-run/corten/issues/2949))

- Recover the sealed failed [Fullstack Browser r196 host](https://github.com/corten-run/corten/issues/2956)
  without publishing it as a benchmark result.

- Fullstack Browser can account for a canceled Home icon Chromium reports after Playwright settles, without extending the cleanup deadline or changing ordinary request checks. [Fullstack Browser records Home settled before Chromium reports its canceled icon](https://github.com/corten-run/corten/issues/2958)

- Fullstack Browser now separately accounts for a canceled favicon after a proved same-document
  Leptos Home transition without counting it as HTTP work. [Issue #2961](https://github.com/corten-run/corten/issues/2961).

- Isolated benchmark entry failures now name the startup stage without printing private error details.
  [#2963 JSON API r197 exits before publishing its first campaign state](https://github.com/corten-run/corten/issues/2963)

- Refresh the Astro benchmark app's Node declarations to 24.19.4 without changing its Astro or Node adapter versions. This also exercises the CI reuse from [#2704 Standalone Node benchmark dependency updates rebuild both framework Rust CI lanes](https://github.com/corten-run/corten/issues/2704).

- Updated the [Fullstack Gin benchmark app's x/crypto pin](https://github.com/corten-run/corten/blob/main/bench/fullstack/server-refresh.md#fullstack-gin-xcrypto-refresh-2026-12-07) for future builds. Saved runs retain their measured inputs.

- Future React Router and TanStack Start benchmark builds use isbot 5.2.5; saved comparisons retain their original inputs.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- JSON API benchmark timing accepts batched Docker stats without relaxing request, upstream or load-generator headroom checks ([#3090 Accept JSON API timing without apparatus sample-gap checks](https://github.com/corten-run/corten/pull/3090)).

- The Corten, axum + Maud and ntex benchmark adapters reuse completed HTTP connections for native JSON record reads without replaying a failed GET. See [#3130 Corten's JSON over an HTTP upstream costs twice the CPU of its pages and trails Topcoat, Leptos and ASP.NET by up to 45%](https://github.com/corten-run/corten/issues/3130).

- Future Fullstack and Live Laravel benchmark builds use the refreshed Laravel, Octane, Reverb, Tinker and Livewire locks. Saved comparisons retain their original inputs.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Both Laravel benchmark apps now build on PHP 8.6 and FrankenPHP 1.14 with `mbstring` installed explicitly.
  [#1393 bench/fullstack builds on .NET 10, Java 25, Ruby 3.4, PHP 8.4, Python 3.14, Elixir 1.19/OTP 28 and Node 24 while each runtime's newest stable is a line ahead](https://github.com/corten-run/corten/issues/1393)

- Future Live Laravel benchmark images build with Composer 2.11.3, including its security fixes. Existing results and package locks are unchanged.
  [#2578 Live Laravel benchmark builds pin Composer 2.11.2 before its 2.11.3 security fixes](https://github.com/corten-run/corten/issues/2578)

- A Live-only Laravel Composer lock change no longer queues unrelated Catalog parity jobs. Benchmark Evidence and kernel coverage are unchanged.
  [#2576 A Live-only Laravel Composer lock schedules all 20 Catalog adapters](https://github.com/corten-run/corten/issues/2576)

- Fullstack Browser's typed DOM observer accepts the locked Livewire script's exact public version query without retaining it or weakening the other URL and credential checks. [#2517 Fullstack Browser r163 refuses the public Livewire script version query](https://github.com/corten-run/corten/issues/2517)

- Time every Mixed Production adapter that answers and report functional findings beside its timing, without treating those findings as parity ([#3086 Time the Mixed Production adapters that pass and report the rest](https://github.com/corten-run/corten/pull/3086)).

- Native JSON API record reads (Corten, axum + Maud, ntex, Gin, Spring, ASP.NET, Drogon) now finish or close their upstream connection before answering, including on errors and timeouts. Pages and forms are unchanged.
  See [#2412 JSON API r135 cannot pass its native audit for upstream retries and response completion](https://github.com/corten-run/corten/issues/2412).

- Fullstack Browser can verify Next Pages cleanup when the original document is destroyed and the new Home stays clean. [#2965 Fullstack Browser needs applicable cleanup evidence after a document replacement](https://github.com/corten-run/corten/issues/2965)

- Fullstack Browser records context and store readback times on one clock, so a wall clock discrepancy no longer reverses these receipts. [#2965 Fullstack Browser needs applicable cleanup evidence after a document replacement](https://github.com/corten-run/corten/issues/2965)

- New monitored Noble benchmark hosts use Canonical's HTTPS Azure mirror for the signed security index. Existing reservations keep their original sources. See [#2453 Bound the fresh benchmark droplet apt update after Mixed r154 times out before setup](https://github.com/corten-run/corten/issues/2453).

- [Failed benchmark custody checks](https://github.com/corten-run/corten/pull/2986) reuse one captured campaign digest for both comparisons.

- Update both Phoenix benchmark apps to [Bandit 1.15.0](https://hex.pm/packages/bandit/1.15.0).
  Update the item-page app to [DNSCluster 0.3.1](https://hex.pm/packages/dns_cluster/0.3.1)
  to remove an Elixir compiler warning. Previously measured runs keep their original inputs.
  See [#2931 Refresh Bandit in both Phoenix benchmark apps and DNSCluster on the item page](https://github.com/corten-run/corten/pull/2931).

- The Phoenix item-page benchmark app now locks `ex_cldr` 2.47.6 for new builds. Saved comparisons keep their recorded versions.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Future Fullstack and Live Rails benchmark builds use Puma 8.1.4; saved comparisons retain their original inputs.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Future FastAPI and Django benchmark builds refresh FastAPI, multipart parsing, Babel, Granian and HTTPX. Existing benchmark results keep their measured inputs. [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384).

- Official Fullstack Browser runs seal sampled executables from their own built images before image removal, then verify the bytes again at command end. Other executable proofs and saved formats are unchanged. See [kernel lifetime observations](https://github.com/corten-run/corten/blob/14397b31eb9ee5dc4aa4845ba46c93837e6a69a8/bench/workloads/isolated/CAMPAIGN.md#kernel-lifetime-observations).

- Fullstack Browser's periodic observer can use the remaining one-second budget to acquire the Docker gate, but must still finish the census before that same deadline. See [kernel lifetime observations](https://github.com/corten-run/corten/blob/14397b31eb9ee5dc4aa4845ba46c93837e6a69a8/bench/workloads/isolated/CAMPAIGN.md#kernel-lifetime-observations).

- The benchmark controller can retire the exact sealed Fullstack Browser r191 host without qualifying its failed result. [#1860 Publish benchmark results by workload and measured commit](https://github.com/corten-run/corten/pull/1860)

- Update the standalone React Router benchmark to 8.5.3. Previous results keep their measured inputs.
  ([#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384))

- Future React Router and TanStack Start benchmark builds use Vite 8.4.1; TanStack Start also takes the React plugin 6.3.1. Saved comparisons keep their original inputs.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- The benchmark guide now explains why its fixture and HTTP results cannot rank database-backed workloads. See [#1850 No workload group reads or writes a database: every server benchmark takes its records from memory or one HTTP upstream](https://github.com/corten-run/corten/issues/1850).

- Benchmark diagnostics no longer expose saved command text or failed Docker output in alert-probe cleanup.
  See [#2077 Bench evidence checks still print a saved container entrypoint or command through assert's diff](https://github.com/corten-run/corten/issues/2077)
  and [#2121 The alert probe's published cleanup record keeps the Docker client's message for a failed create or removal](https://github.com/corten-run/corten/issues/2121).

- Run benchmark groups remotely with `bench/remote.mjs` or locally with each group’s runner. The old fleet and droplet launchers are removed. [#3080 Remove the benchmark fleet controller](https://github.com/corten-run/corten/pull/3080)

- Benchmark preparation no longer stalls when Windows reuses a process ID from a verified stopped JSON audit. See [#2758 A reused Windows process ID blocks new benchmark groups when reading a stopped JSON audit receipt](https://github.com/corten-run/corten/issues/2758).

- Starting an independent benchmark group checks settled retirement records instead of reopening unrelated benchmark archives. Reports still verify the original evidence. [Independent groups](https://github.com/corten-run/corten/blob/14397b31eb9ee5dc4aa4845ba46c93837e6a69a8/bench/workloads/CLOUD.md#independent-group-continuation).

- Future FastAPI and Django benchmark images include Uvicorn 0.55.0; existing results keep their recorded versions.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Benchmark continuation can verify a retired attempt's unchanged monitor locks when a protected Windows process reused their PID after the host was destroyed. [Cloud benchmark guide](https://github.com/corten-run/corten/blob/14397b31eb9ee5dc4aa4845ba46c93837e6a69a8/bench/workloads/CLOUD.md#independent-group-continuation)

- The [independent benchmark launch](https://github.com/corten-run/corten/blob/14397b31eb9ee5dc4aa4845ba46c93837e6a69a8/bench/workloads/CLOUD.md#independent-group-continuation) rebuilds the approved plan once under the attempt lock, with the same exact approval and placement checks.

- A Browser benchmark stopped by an account read before monitor registration can collect and retire its exact failed-setup host without restarting it. [#2925 Fullstack Browser r195 abandons an allocated host on an account read before monitor registration](https://github.com/corten-run/corten/issues/2925)

- The [request-cost kit](https://github.com/corten-run/corten/blob/main/bench/request-cost/README.md#the-cases) counts an incomplete HTTP/1.1 upload whose client resets the connection, and checks that Corten reads the reset while the body is still pending.
  ([#2724 Count the half-close paths of Corten's own HTTP/1.1 connection in the request-cost kit](https://github.com/corten-run/corten/issues/2724))

- Request Cost marks an upload-reset instruction comparison inconclusive when either build varies beyond the existing counted budget. It keeps the observed windows without attributing the spread to the change. [#3045 Request Cost's body-reset-own case varies between windows of one build by more than its budget](https://github.com/corten-run/corten/issues/3045)

- New controlled prelogin v5 benchmark reservations suspend needrestart during package setup
  so it cannot restart sshd under the bootstrap watcher.
  [Benchmark bootstrap SSH restart](https://github.com/corten-run/corten/issues/2792)

- The benchmark bootstrap check now exercises a successful session lookup that closes its output before exiting. Its simulated drain no longer interferes with that wait. [#2484 The bootstrap test's fake 119-second sleep can turn a successful session lookup into an unavailable row](https://github.com/corten-run/corten/issues/2484).

- Editing the benchmark's workload CI or host bootstrap tests no longer builds unrelated Catalog apps. [#2488 A bootstrap-test-only change schedules all 20 Catalog adapters even though its Linux checks run separately](https://github.com/corten-run/corten/issues/2488).

- Fullstack Browser benchmarks launch the same Chromium executable they record, so the host can verify the renderer that actually ran. [#2883 Fullstack Browser r191 launches Headless Shell but records the full Chromium binary](https://github.com/corten-run/corten/issues/2883).

- Fullstack Browser accounts separately for Chromium's canceled default icon attempt without
  dropping real network work ([#2891 Fullstack Browser loses Chromium favicon requests from the Playwright request ledger](https://github.com/corten-run/corten/issues/2891)).

- Edits to the Fullstack Browser lifecycle test and guide no longer rebuild unrelated adapters in [Catalog Contract](https://github.com/corten-run/corten/blob/main/bench/catalog/README.md). Benchmark Evidence still runs the test.

- Fullstack Browser can report fully observed late Home GETs as a target failure.
  Missing evidence still blocks the cell. The measured window is unchanged.
  [Browser lifecycle evidence](https://github.com/corten-run/corten/blob/main/bench/fullstack-browser/LIFECYCLE.md).

- An approved Fullstack Browser collect can recover a stranded bootstrap-marker read from its original guest drain receipt, without treating the run as a benchmark result ([issue](https://github.com/corten-run/corten/issues/2787)).

- Fullstack Browser distinguishes Chromium's built-in startup popup from app targets without
  relaxing worker or page cleanup checks ([#2885 Fullstack Browser rejects the full Chromium startup omnibox popup as an unobserved app target](https://github.com/corten-run/corten/issues/2885)).

- Fullstack Browser no longer mistakes an inline icon for a preload; actual network requests still
  require evidence ([#2891 Fullstack Browser loses Chromium favicon requests from the Playwright request ledger](https://github.com/corten-run/corten/issues/2891)).

- New monitored Fullstack Browser hosts allow OpenSSH to close nonresponsive bootstrap clients sooner, without changing the [startup drain check](https://github.com/corten-run/corten/issues/2921) or existing runs.

- Fullstack Browser can recognize a no-JavaScript stylesheet preloaded by its own document's response.
  See [#1309 Benchmark parity: Rails + Hotwire in approved workload groups](https://github.com/corten-run/corten/issues/1309).

- Hosted Browser Evidence now reports which no-JavaScript Wasm preload receipts are missing or mismatched in its Chromium control, without printing the browser journal or changing qualification. [#2901 Hosted Browser Evidence intermittently cannot bind its no-JS Wasm preload](https://github.com/corten-run/corten/issues/2901)

- Editing the Catalog Docker cleanup test still runs it on hosted Linux without rebuilding unrelated adapters.
  [#2550 Changing the Catalog Docker cleanup test queues all twenty adapter builds](https://github.com/corten-run/corten/issues/2550)

- The paired Catalog counter now refuses a host with unreadable counters before starting the schedule. [#2319 The paired catalog count schedules every invocation on a host whose perf cannot give the L1i row: refuse the run before its first invocation, and say what to do](https://github.com/corten-run/corten/issues/2319).

- Catalog browser checks let an in-flight script or stylesheet finish before leaving the page,
  while still refusing failures and stalled assets. [#2512 Catalog Leptos parity aborts its module script between two fixture visits](https://github.com/corten-run/corten/issues/2512)

- Catalog CI retains the original Linux Docker test failure when teardown also fails.
  [#2544 The Catalog Docker cleanup fixture hides the original failure when cleanup also fails](https://github.com/corten-run/corten/issues/2544)

- Catalog parity preserves a failed detached start's receipt and gives late-created containers a bounded cleanup window. It verifies the full container ID and run label before removal and does not reuse an unresolved name. See [#1487 Catalog parity CI: detached TanStack container start exceeds 30-second command bound](https://github.com/corten-run/corten/issues/1487#issuecomment-7295247111).

- Catalog Contract no longer queues unrelated adapter builds when only the standalone Leptos or
  Topcoat Live lock changes; Benchmark Evidence still sees both locks.
  [#2511 Two standalone Live lockfiles queue all twenty Catalog adapters](https://github.com/corten-run/corten/issues/2511).

- Catalog CI no longer rebuilds unrelated adapters when the standalone Live Rails lock or guide changes.
  See [#2572 Live Rails lock and guide schedule all 20 Catalog adapters on a Puma update](https://github.com/corten-run/corten/issues/2572).

- Standalone Catalog parity runs can optionally record runtime versions observed in the app image.
  See [Running the Catalog benchmark](https://github.com/corten-run/corten/blob/main/bench/catalog/README.md#running-it).

- Preview a missing JavaScript handler and its JSDoc from its component's markup with
  `corten stub`. Add `--write` to create or append it; existing handlers stay yours.
  [#2721 Scaffold JavaScript handlers from component markup with corten stub](https://github.com/corten-run/corten/pull/2721).

- Client Heavy has an opt-in Chromium diagnostic for retained resources and detached DOM across repeated mounts in one document. It does not change measured runs. [#1322 Benchmark parity: qualify React, Vue, Solid, Svelte and Remix client-heavy screens](https://github.com/corten-run/corten/issues/1322).

- The [request-cost kit](https://github.com/corten-run/corten/blob/main/bench/request-cost/README.md#the-cases) counts Corten's plain TCP closing drain with pipelined requests queued behind the final reply, and checks that the server reads them after shutting down its writing side.
  ([#2724 Count the half-close paths of Corten's own HTTP/1.1 connection in the request-cost kit](https://github.com/corten-run/corten/issues/2724))

- The Gin benchmark's native Catalog and Marketplace JSON routes now reuse completed upstream connections without retrying a failed fetch ([#3140 Pool Gin's native JSON record client without replaying a fetch, as the other adapters now do](https://github.com/corten-run/corten/issues/3140)).

- Direct text and byte answers from unstaged routes keep less header memory on idle connections when the request fits in the smaller map. Wider requests and staged answers keep the usual reservation. [#2132 An idle connection holds 742 bytes (9.6%) more after one request on 0.3.0's candidate than on 0.2.0](https://github.com/corten-run/corten/issues/2132)

- Catalog alert parity starts Chromium after each app is ready and waits for it to close before
  moving to the next source.
  [#1496 Catalog parity CI: Drogon readiness marker times out without retained browser diagnostics](https://github.com/corten-run/corten/issues/1496)

- Custom exact-size bodies go uncoded. A `GET` offering a coding or a `HEAD` no longer gets a generated
  `ETag` to revalidate. `If-None-Match` naming a tag or `*` still reads the body. App transfer coding
  blocks content coding, except bare `chunked`.
  [#2560 Compression waits for an exact-sized streaming response before returning its headers](https://github.com/corten-run/corten/issues/2560),
  [#2561 Compression puts Brotli outside an app's gzip transfer coding](https://github.com/corten-run/corten/issues/2561).

- A CONNECT tunnel callback gets its own shutdown `Signal`, which reports `Abort::Shutdown`, including to copies it keeps. Return the response from `upgrade::tunnel` so a replacement response cannot start the callback. [#2953 A CONNECT tunnel stops on a new public corten::draining() future, not the corten::Signal a protocol switch's work gets, so a hijacked socket has two shutdown hooks](https://github.com/corten-run/corten/issues/2953)

- `App::connect` opts into HTTP/1.1 tunnels. Authorize the client, destination and port before accepting the tunnel with `corten::upgrade::tunnel`. Refusals close the connection. Even if middleware changes the method, tunnel redirects use HTTP `Location`, never the browser runtime's `204`. [#2857 Serve CONNECT tunnels on Corten's own HTTP/1.1 connection](https://github.com/corten-run/corten/issues/2857)

- Necessary fixes can ship with a documented performance cost and a recovery issue, without
  weakening release checks. See [#2618 Recover the remaining request instruction cost from the 0.3.1 submit-key privacy fix](https://github.com/corten-run/corten/issues/2618)
  for an example.

- Standalone benchmarks refuse unfinished counts from any round on the same boot. Publishing and deletion require host custody; a stalled watch never reboots. See [#2197 A count step's same-boot refusal is per round, so another round on the same droplet and boot runs beside a perf left in the kernel](https://github.com/corten-run/corten/issues/2197).

- Editing only the Fullstack guide or paired-counter files no longer builds unrelated Catalog apps.
  [#2441 Editing only the paired counter, its tests and the Fullstack guide schedules all 20 Catalog parity jobs](https://github.com/corten-run/corten/issues/2441)

- The `corten-run` package description now names Corten's default HTTP/1.1 server. Apps can still opt out to hyper.
  [#2828 corten-run's crates.io description still says the framework runs on hyper after the own HTTP/1.1 connection became the default](https://github.com/corten-run/corten/issues/2828)

- Request-path contributors use [counted evidence by default](https://github.com/corten-run/corten/blob/main/CONTRIBUTING.md#pull-requests),
  fixed placement reads when measured evidence is required, and a resolved trend row before a release from `main`.

- When Corten's own HTTP/1.1 connection drains unread input before closing, an unsent answer body is dropped before the wait, so its drop guard runs up to 50 ms sooner, and a request body read elsewhere ends with the closed-body error as the drain begins. The [guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#cortens-own-connection) describes the drain.
  ([#2777 Bound the own connection's closing drain without a boxed timer](https://github.com/corten-run/corten/pull/2777))

- Held, unencoded `text/plain` failures use the API error format or browser error page regardless of case.
  Unreadable detail and detail from repeated `Content-Type` fields are omitted; other subtypes,
  streams and coded bodies pass through the error filter. Replacements drop stale representation
  headers and preserve `Content-Range` on 416 error pages. [App guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#error-pages).

- Responses with a `Content-Digest` or `Repr-Digest` header or declared trailer keep their bytes instead of being
  compressed with an invalid digest. [App guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path).

- Rebuilding the error page's request headers does less work, offsetting part of the cost of tracking its cache-sensitive reads on a 404 or 405. [#3146 An error page costs about 175 more instructions for keeping its work in custody of the request's signal](https://github.com/corten-run/corten/issues/3146)

- The CI main-tip check and portable Benchmark Evidence jobs move to Ubuntu 26.04; the native ingress check keeps its Ubuntu 24.04 host. Part of [#1820 CI and the release build run on Ubuntu 24.04 runners while Ubuntu 26.04 LTS runners are generally available](https://github.com/corten-run/corten/issues/1820).

- Pull-request Benchmark Evidence can reuse a matching signed Git install from a verified
  main run instead of rebuilding it. The same evidence checks still run.
  ([#2733 Benchmark Evidence rebuilds signed Git on PRs even when the same head can reuse the verified main artifact](https://github.com/corten-run/corten/issues/2733))

- [#2316 A valid f32 step can render off its grid when the float cannot represent the exact decimal, even with a zero minimum](https://github.com/corten-run/corten/issues/2316): A stepped number field can render a large stored `f32` on its native grid without changing its value, so a prefill such as `335545.10` on a zero-based `0.05` grid can be submitted as drawn.

- Pin the FastAPI benchmark's OpenTelemetry API to 1.45.3 so Catalog and Marketplace no longer return HTTP 500 without disabling telemetry. [FastAPI benchmark returns HTTP 500 after resolving OpenTelemetry 1.46.0](https://github.com/corten-run/corten/issues/2756).

- Updating a feed row through `Tx::get_mut` looks up the row once before returning it. Row IDs are still checked before a patch is published. [#2908 Recover the extra instructions on stable-ID feed writes](https://github.com/corten-run/corten/issues/2908).

- The HTTP/1 comparison test now keeps an exact refusal cut distinct from a change in its
  complete Date value. [#2470 The fixed HTTP comparison still fails across a one-second Date change when one writer lacks the earlier date witness](https://github.com/corten-run/corten/issues/2470)

- New Fullstack Leptos and Topcoat benchmark builds use hashbrown 0.17.2 and zerocopy 0.8.66. Earlier rounds keep their recorded inputs.
  [#2554 Cargo.lock and ten benchmark locks still build hyper 1.12.0, zstd 1.5.7 and 13 other crates past the 3-day publish age: #2017 closed with only the pin-project refresh](https://github.com/corten-run/corten/issues/2554)

- The UI Gallery smoke reports the first stepped NumberField failure with the observed value,
  events and script status instead of waiting for a later button timeout.
  [#2895 Chromium Gallery intermittently fails the integer-step smoke on unrelated PRs](https://github.com/corten-run/corten/issues/2895)

- Run the hosted UI Gallery checks away from the runner's network interfaces, keeping both the secure loopback and plain-HTTP LAN cases. [#2895 Chromium Gallery intermittently fails the integer-step smoke on unrelated PRs](https://github.com/corten-run/corten/issues/2895)

- If the UI Gallery's first scripted `End` check fails, its report now distinguishes browser cancellation, network changes, and connection errors without printing fixture URLs ([Chromium Gallery intermittently fails the integer-step smoke on unrelated PRs](https://github.com/corten-run/corten/issues/2895)).

- Gin-only benchmark dependency updates reuse the three example browser smokes only when the
  exact main base ran and passed them. The Listings Feed resource fixture and benchmark checks
  remain in CI. [#2890 Standalone Gin module refreshes run unrelated framework example browser suites](https://github.com/corten-run/corten/issues/2890)

- The benchmark guide explains what its challenger lists mean and which comparisons they leave out. [#1856 Challenger selection rests on one survey's share, so it misses what downloads, growth and stars show: TanStack Start out-downloads Astro, SvelteKit and Nuxt and is not in the 2026 Stack Overflow table](https://github.com/corten-run/corten/issues/1856).

- The host check answers `400` to a byte outside ASCII in a target's path or query and to `*`
  with a method other than `OPTIONS`, `204` with the app's methods to `OPTIONS *`, and `501` to a
  `CONNECT` to a host and port (`400` without a valid port), on both connections.
  See [#2635 Refuse what HTTP/1.1 forbids in targets, CONNECT, chunk lines and empty lines](https://github.com/corten-run/corten/pull/2635).

- With `own_http1` on, a chunk size line outside HTTP's grammar fails the body, more than 32 bytes
  of empty lines before a request are a `400`, and a method that fills over 17 bytes of
  `max_request_head` is a `501` (hyper's connection answers `431`).
  See [#2635 Refuse what HTTP/1.1 forbids in targets, CONNECT, chunk lines and empty lines](https://github.com/corten-run/corten/pull/2635).

- With `own_http1` on, a client that half-closes after complete requests gets their answers,
  in order, and then the connection closes.
  See [#2406 Corten's own HTTP/1.1 connection drops a finished request unanswered when its client has only closed its sending side, as hyper does: decide whether to answer it once hyper is no longer the reference](https://github.com/corten-run/corten/issues/2406).

- `own_http1`: after a known FIN or the upload discard cap, a quiet wait ends at `send_timeout` (60 s if `None`) with a 503 if unstarted, also for a live upload once 24 KiB of it are discarded.
  See [#2406 Corten's own HTTP/1.1 connection drops a finished request unanswered when its client has only closed its sending side, as hyper does: decide whether to answer it once hyper is no longer the reference](https://github.com/corten-run/corten/issues/2406).

- `corten-run` now needs `tokio` 1.47 or later, the first release whose `net` feature uses the `socket2` 0.6 that `own_http1`'s closing read depends on.
  See [#2406 Corten's own HTTP/1.1 connection drops a finished request unanswered when its client has only closed its sending side, as hyper does: decide whether to answer it once hyper is no longer the reference](https://github.com/corten-run/corten/issues/2406).

- `own_http1` without a clock (`enable_io()` alone): no quiet bound, no closing drain. Under `panic = "abort"` such a server now exits at startup, a compatibility change.
  See [#2406 Corten's own HTTP/1.1 connection drops a finished request unanswered when its client has only closed its sending side, as hyper does: decide whether to answer it once hyper is no longer the reference](https://github.com/corten-run/corten/issues/2406).

- Clarify [HTTP/1.1 connection sizing](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#connection-budget)
  and the [dropped-body connection reuse rule](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#cortens-own-connection):
  a read buffer can outlive the request that grew it, and the 24 KiB reuse threshold is not a socket-read cap.
  [#2974 A connection waiting with part of a head behind a large body keeps a 256 KiB read buffer, which the per-connection sizing does not count](https://github.com/corten-run/corten/issues/2974).

- The [request-cost kit](https://github.com/corten-run/corten/blob/main/bench/request-cost/README.md#the-cases) counts the successful reply after a client half-closes, and verifies that Corten's own HTTP/1.1 connection read EOF before writing it.
  ([#2724 Count the half-close paths of Corten's own HTTP/1.1 connection in the request-cost kit](https://github.com/corten-run/corten/issues/2724))

- Tasks that keep a WebSocket or protocol switch callback's `Signal` now observe `Abort::Shutdown` even after the callback returns, just as with CONNECT tunnels. [#3197 A protocol switch's shutdown Signal and a CONNECT tunnel's come from two mechanisms, so a switch's retained clone never aborts while a tunnel's does](https://github.com/corten-run/corten/issues/3197)

- Catalog CI checks run on Ubuntu 26.04. Benchmark guests and app images are unchanged.
  [#1820 CI and the release build run on Ubuntu 24.04 runners while Ubuntu 26.04 LTS runners are generally available](https://github.com/corten-run/corten/issues/1820).

- The standalone HTTP/2 probe builds with the current Corten version and its existing registry pins.
  [#1686 HTTP/2 in corten::serve: show the idle and send bounds together with the socket watch on one opt-in path](https://github.com/corten-run/corten/issues/1686)

- Fullstack Browser now checks Rails Turbo registrations and Home cleanup against native Chromium evidence, and checks SvelteKit against the files emitted by its updated build ([#1309 Benchmark parity: Rails + Hotwire in approved workload groups](https://github.com/corten-run/corten/issues/1309)).

- Fullstack Browser checks SvelteKit's native data navigation and document listeners without treating them as resources owned by a retired page. See [#1311 Benchmark parity: SvelteKit in approved workload groups](https://github.com/corten-run/corten/issues/1311).

- The Fullstack benchmark summary reports missing browser heap samples as unavailable, not zero.
  [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321).

-   Standalone build-cost rows from a local checkout now use the recorded commit for Docker
    context, not a directory that can include untracked files. [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- Standalone build benchmarks keep each round's declared build inputs with its rows and refuse to mix different inputs. Use a new round name when those inputs change; historical rounds are still readable. [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- Find each retained benchmark and diagnostic in the workload guide without mistaking a historical or standalone suite for an official group result.
  [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- Read-only benchmark group plans now point every group to the fleet runbook without implying a launch or qualification. [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- The Listings Feed failover benchmark can record opt-in resource observations for both replicas and
  their shared services, keeping samples from different restarts separate.
  [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321).

- The standalone development reload diagnostic can now run the same visible home-page edit in Corten Card Market and Next.js, without changing the official benchmark workloads or rankings. [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321).

- The standalone paired reload probe [checks the fixture after every edit](https://github.com/corten-run/corten/blob/main/bench/fullstack/README.md#paired-save-to-visible-reload)
  before accepting a timing sample, without including the fixture check in that time.

- The standalone Corten and Next.js development reload probe refuses tracked source changes
  outside Next.js's recorded TypeScript config so its samples can name the checkout they used.
  [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- The standalone Corten and Next.js development reload probe checks its Node version and installed
  tool versions against the checkout before recording a sample.
  [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- Benchmark plans list standalone diagnostics separately from grouped coverage.
  [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- Workload plans no longer relabel detached benchmark coverage cells as evidence for the current contract. Import the full coverage ledger from the measured checkout; the plan shows that it has not replayed the native evidence. [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- The standalone Docker rebuild diagnostic no longer removes another run's BuildKit builder and does not mark an app complete if builder cleanup is unconfirmed. [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- The benchmark planner and coverage guide now list the Client Heavy repeat-mount diagnostic separately from group results. [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- The standalone Watchlist diagnostic records how long a Rust source save takes to become visible in an already-open browser tab under `corten dev`. It is not part of a production benchmark or a cross-framework comparison. [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321).

- The benchmark inventory lists the Watchlist save-to-reload diagnostic as Corten-only and keeps matched cross-framework reload evidence marked unimplemented. [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321).

- Update the HTML parser in the ASP.NET Marketplace tests without changing the app's production dependencies. [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Update the ASP.NET Marketplace benchmark's xUnit test packages without changing the app's production dependencies.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384).

- Refresh Astro and its Node adapter for future benchmark builds without changing past comparisons.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Both Rails benchmark images build with Bootsnap 1.26.2; saved results keep their measured inputs. [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Refresh the Fullstack Express benchmark app's matched-profile middleware to Helmet 9 without changing its configured policies. [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Update the FastAPI benchmark app to 0.165.1 without changing its server or telemetry pins.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384).

- Refresh the FastAPI benchmark app to [FastAPI 0.165.2](https://github.com/fastapi/fastapi/releases/tag/0.165.2) for its OpenTelemetry logging compatibility fix.

- The FastAPI benchmark app uses the OpenTelemetry patch that restores positional logger arguments, with telemetry still enabled. This changes future image inputs, not saved results. See [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384).

- Refreshed the [Fullstack Gin benchmark app's Go modules](https://github.com/corten-run/corten/blob/main/bench/fullstack/server-refresh.md#gin-catalog-and-marketplace-go-modules-2026-12-05) for future builds. Existing measurements keep their original inputs.

- Matched Django benchmark images use Granian 2.8.10 in both WSGI and ASGI; previous results keep their original inputs. [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Future Laravel benchmark builds use the Livewire 4.4.11 security release; saved results keep their original inputs. See [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384).

- Future Nuxt benchmark builds use `cross-spawn` 7.1.2; saved results keep their recorded inputs.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Benchmarks: refresh the Fullstack Phoenix number formatter and its HTML test dependency ([#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)).

- Both Rails benchmarks build with Puma 8.2.0 for future comparisons; saved runs keep their original inputs. [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Future Fullstack and Live Rails benchmark builds take websocket-driver 0.9.2 and websocket-extensions 0.3.0; saved results keep their original inputs.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Refresh the Fullstack SvelteKit benchmark app to SvelteKit 3.4.1 and Svelte 5.60.0. This changes inputs for future builds, not existing results. Part of [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384).

- Benchmark: retain the build SDK in the ASP.NET Native AOT image and the build OTP patch in both Phoenix images
  ([deployment guide](https://github.com/corten-run/corten/blob/main/bench/workloads/deployments.md#build-toolchain-evidence-in-native-images)).

- The opt-in isolated Live recipe binds runtime version receipts to the measured source for both Live groups. Default cloud runs and older evidence are unchanged. See [#1393 bench/fullstack builds on .NET 10, Java 25, Ruby 3.4, PHP 8.4, Python 3.14, Elixir 1.19/OTP 28 and Node 24 while each runtime's newest stable is a line ahead](https://github.com/corten-run/corten/issues/1393).

- Standalone Live Delivery and Recoverable Live runs can record runtime versions from the exact app containers after the measurements ([#1393 bench/fullstack builds on .NET 10, Java 25, Ruby 3.4, PHP 8.4, Python 3.14, Elixir 1.19/OTP 28 and Node 24 while each runtime's newest stable is a line ahead](https://github.com/corten-run/corten/issues/1393)).

- Timed Marketplace benchmarks record observed installed versions from their built app images after load.
  See [Observed runtime versions](https://github.com/corten-run/corten/blob/main/bench/marketplace/nightly.md#observed-runtime-versions).

- Standalone Mixed Production runs can record the installed runtime versions of the exact
  retained app images, without changing benchmark timing or qualification. [#1393 bench/fullstack builds on .NET 10, Java 25, Ruby 3.4, PHP 8.4, Python 3.14, Elixir 1.19/OTP 28 and Node 24 while each runtime's newest stable is a line ahead](https://github.com/corten-run/corten/issues/1393)

- Benchmark adapter labels no longer repeat stale framework or runtime versions. Version claims belong with the measured build; saved results are unchanged.
  [#1393 bench/fullstack builds on .NET 10, Java 25, Ruby 3.4, PHP 8.4, Python 3.14, Elixir 1.19/OTP 28 and Node 24 while each runtime's newest stable is a line ahead](https://github.com/corten-run/corten/issues/1393)

- Document a separate ASP.NET Native AOT multicore JSON benchmark candidate that disables server-GC thread pinning without forcing workstation GC or changing the stock deployment. [#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445)

- Document a separate fixed-workstation-GC ASP.NET Core candidate for future multicore
  Catalog and JSON API comparisons. Existing deployments and results are unchanged.
  [#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445)

- Document the axum + Maud multicore candidate and its untimed scheduler and read checks, without changing the baseline. [#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445)

- Document the stock Corten images' optional multicore deployment for [#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445). No benchmark defaults or results change.

- Document how to keep Drogon on one quota-aware worker policy when preparing future
  multicore Catalog and JSON API comparisons. The default benchmark and saved results are
  unchanged. [#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445)

- The Express benchmark has a separate Node cluster launch candidate for checking worker
  behavior at 1, 2, 4 and 8 vCPUs without changing the single-process baseline.
  [#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445).

- Document Gin's multicore deployment candidate and FastAPI's worker topology limit for [#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445). No benchmark defaults or results change.

- The [multicore benchmark guide](https://github.com/corten-run/corten/blob/main/bench/workloads/multicore/README.md) documents a Spring Boot JVM topology candidate for JSON API and standalone Catalog page reads, without changing deployments or results ([#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445)).

- The [multicore benchmark guide](https://github.com/corten-run/corten/blob/main/bench/workloads/multicore/README.md) adds a read-only check of a candidate container's CPU quota, memory limit and thread affinity ([#1445 Benchmark: qualify fair multicore worker deployments across frameworks](https://github.com/corten-run/corten/issues/1445)).

- Check that the Catalog multicore pilot's live app, upstream and generator get their intended Linux cgroup limits before using the layout for calibration. [#1446 Benchmark: calibrate multicore Droplet capacity, cost and cadence](https://github.com/corten-run/corten/issues/1446)

- Benchmarks: add a read-only CPU sibling preflight for a future Catalog multicore calibration ([#1446 Benchmark: calibrate multicore Droplet capacity, cost and cadence](https://github.com/corten-run/corten/issues/1446)).

- An implicit `HEAD` for a kept public page, JSON, text or file skips its handler on a hit.
  It sends the negotiated `GET` length without the body and keeps its validator even for
  identity. A `GET` that asks for neither a coding nor a tag still gets no generated tag.
  ([#1797 A HEAD for a kept page runs the handler](https://github.com/corten-run/corten/issues/1797))

- The Corten site's deploy job runs on an Ubuntu 26.04 runner and builds in a pinned Ubuntu 24.04 container, the release its machine runs. [#1820 CI and the release build run on Ubuntu 24.04 runners while Ubuntu 26.04 LTS runners are generally available](https://github.com/corten-run/corten/issues/1820)

- Corten skips a cache-header shape check when it cannot affect a staged response's cache policy.
  Hand-written `Cache-Control` and typed `NoStore` keep their existing behavior
  ([#1825 A Public page costs 3,300 instructions more than the same page for one visitor, before anything is kept](https://github.com/corten-run/corten/issues/1825)).

- Hosted compiled Marketplace alert checks now report nearby network notification kinds when Chromium says the network changed.
  [#1906 Gin marketplace readiness times out after both browser script requests fail in fixture-mode CI](https://github.com/corten-run/corten/issues/1906)

- Offline benchmark handoff verifies the same SSH fence on nftables 1.1.3 and 1.1.6 without changing 1.0.9 replay. [#2085 The offline SSH fence's readback check accepts only nftables 1.0.9's JSON, so a newer host refuses its own fence](https://github.com/corten-run/corten/issues/2085)

- Refresh Solid, Svelte and Vue for future Client-heavy runs. Remix stays on 3.3.0; the legacy Solid 1 build keeps Babel 7. Existing measurements keep their inputs.
  [#2092 bench/browser builds the Solid 2 candidate on solid-js and @solidjs/web 2.0.3 and @solidjs/compiler 2.0.2 while 2.0.4 and 2.0.3 are out, and holds @babel/core 7 for the Solid 1 build with no open issue](https://github.com/corten-run/corten/issues/2092)

- The Watchlist data-client, busy-form, and scroll smoke checks name unresponsive setup or browser steps and clean up their own fixtures even when a check fails.
  [#2094 Smoke cases outside the Firefox fixes still make and close contexts, routes and init scripts with no bound, so a stuck call hangs the suite with no step named](https://github.com/corten-run/corten/issues/2094)

- The Watchlist feed recovery smoke names stalled browser steps and removes only its own feed routes after failure. [#2094 Smoke cases outside the Firefox fixes still make and close contexts, routes and init scripts with no bound, so a stuck call hangs the suite with no step named](https://github.com/corten-run/corten/issues/2094)

- The HTML parsing smoke test names stalled setup, markup loads, DOM reads and cleanup, and waits for its context to close before reporting a pass. [#2094 Smoke cases outside the Firefox fixes still make and close contexts, routes and init scripts with no bound, so a stuck call hangs the suite with no step named](https://github.com/corten-run/corten/issues/2094)

- The abandoned-prefetch browser checks name a stalled script or route setup and close their test context before reporting a pass.
  [#2094 Smoke cases outside the Firefox fixes still make and close contexts, routes and init scripts with no bound, so a stuck call hangs the suite with no step named](https://github.com/corten-run/corten/issues/2094)

- The Views browser smoke names a stalled setup or cleanup step and removes only its own fixture routes ([smoke checks](https://github.com/corten-run/corten/blob/main/CONTRIBUTING.md#checks)).

- The Watchlist browser smoke names stalled startup and fixture operations and closes their browser contexts on setup failure without masking the original error. [#2094 Smoke cases outside the Firefox fixes still make and close contexts, routes and init scripts with no bound, so a stuck call hangs the suite with no step named](https://github.com/corten-run/corten/issues/2094)

- The Watchlist browser smoke names stalled no-JavaScript setup and closes each case's browser context even if opening its page or running the case fails. [#2094 Smoke cases outside the Firefox fixes still make and close contexts, routes and init scripts with no bound, so a stuck call hangs the suite with no step named](https://github.com/corten-run/corten/issues/2094)

- A new monitored Catalog benchmark that refuses setup because root sessions remain now records session-state counts and whether their scopes match recorded bootstrap sessions, without changing which runs can proceed. See [#2098 Recoverable Live r81 fails before provisioning with three root sessions and an inactive user manager](https://github.com/corten-run/corten/issues/2098).

- New monitored JSON API and Fullstack Browser benchmark hosts request SSH keepalives so dead connections can drain before setup. The root-session gate is unchanged. ([#2098 Recoverable Live r81 fails before provisioning with three root sessions and an inactive user manager](https://github.com/corten-run/corten/issues/2098))

- For consistency, Corten keeps the personal mark set by a request or early HTML error page on its unshareable response. This internal mark changes neither cache headers nor sharing.
  Part of [#2141 Private, no-store and failure answers cost 2% to 22% more instructions since #1890 settled them through the full cache stages](https://github.com/corten-run/corten/issues/2141).

- [NoStore responses](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#caching) skip parsing an unchanged `private, no-store` line, and a failed kept-page body read marks the replacement as unshared only once. Responses are unchanged.

- Placement runs name a stalled `wrk` or `perf` and publish no count row for the failed turn.
  [#2179 The placement kit's turns.sh waits on wrk and perf with no bound of its own, so a TERM to the shell alone waits for them](https://github.com/corten-run/corten/issues/2179)

- Verify answer seals when reading new benchmark placement runs, without changing historical replay
  ([#2190 The placement report and trend accept a placement's answer check from files the turn left, without re-deriving or sealing them](https://github.com/corten-run/corten/issues/2190)).

- Placement benchmarks reject a malformed final header value instead of hiding it behind the plan's header mask.
  [#2199 A placement's mask checks skip a malformed masked field that the comparison still hides](https://github.com/corten-run/corten/issues/2199).

- An absence-only benchmark retirement retry no longer overwrites the saved reservation if its bytes or lock change during the check.
  [#2200 A benchmark host's absence-only retirement retry saves over a reservation edited while its GET was in flight](https://github.com/corten-run/corten/issues/2200).

- A resumed standalone Fullstack benchmark keeps its earlier log without mistaking an earlier finish for the new run's finish.
  [#2202 A full-stack round relaunched with --from on a droplet where it once finished reads as finished at the first poll](https://github.com/corten-run/corten/issues/2202).

- Local Fullstack and Live round progress files and logs no longer mark the standalone launcher's image sources dirty. See [#2203 droplet.mjs marks CONFORM_IMAGES_FROM dirty when the working tree holds a round's local progress file or log](https://github.com/corten-run/corten/issues/2203).

- A submit key, caller or locale read on a staged route now reaches the answer's caching
  through a `Req` with a replaced signal, also in a task it is moved to, and a keyed answer
  loses `Last-Modified`. Purge affected URLs from shared caches after upgrading.
  [#2205 An extractor that replaces the request's submit-key signal after dispatch reads it lets a keyed text or Json answer stay shareable](https://github.com/corten-run/corten/issues/2205)

- A `Public` page whose `State<T>` an extractor of the app's own fills, rather than Corten's
  through `FromRef`, is no longer kept by the app.
  [#2031](https://github.com/corten-run/corten/issues/2031): An app can fill `State<T>` with an extractor of its own and read a header under a kept page.

- CI runs `npm run check` and the native benchmark apparatus on separate runners, so neither
  waits for the other within its time limit. Both still have to pass.
  ([#2208 smoke (benchmark-checks) ends within three minutes of its 30-minute timeout, so a slower runner cancels it](https://github.com/corten-run/corten/issues/2208))

- Concurrent standalone benchmark launches from the same checkout now validate and send separate source archives.
  [#2209 droplet.mjs checks and sends one shared .upload.tgz per worktree, so another launch can replace the archive between its check and its upload](https://github.com/corten-run/corten/issues/2209).

- Ranked navigation breaks ties by the entry's own URL over an `also` address, then by the order
  passed to `req.nav_of`. Replacing a winning link can mark a surviving entry current, and older
  pages and runtimes still recognize the group and its other addresses
  ([#2212 Two nav entries of equal depth are both marked current, which NavTo::also makes reachable with distinct addresses](https://github.com/corten-run/corten/issues/2212)).

- An SVG anchor with the existing nav attributes takes part in current-page ranking without interrupting HTML navigation. Ranking leaves SVG links without the nav mark alone.
  [#2213 A nav link inside an SVG makes the runtime's current-entry ranking throw, so no entry in the page is marked current](https://github.com/corten-run/corten/issues/2213)

- A waiting form submit is dropped if a visit draws another page before it goes out, rather than sending that page's form with the same `id`.
  A component connecting during the visit can still queue a write on a form the new page keeps.
  [#2267 A write's waiting submit, sent again after a visit drew another page, posts that page's form of the same id](https://github.com/corten-run/corten/issues/2267)

- With JavaScript, NumberField's arrows, buttons and page keys follow the decimal step. End stops at the last legal step even on fine grids. At a limit, the field keeps the draft without sending a change event.
  [#2339 NumberField End and PageUp can miss the last submittable step below an unaligned maximum](https://github.com/corten-run/corten/issues/2339)

- Fullstack Browser saved replay on Windows checks reparse points as it lists evidence files instead of looking up every file twice. [#2349 Fullstack Browser r122 exhausts the 50,000-file native evidence budget](https://github.com/corten-run/corten/issues/2349).

- A stepped `f32` input can submit its inclusive maximum without JavaScript when the grid's decimal spelling reads as the same maximum but was blocked by the old native hint. The server's bound is unchanged. [#2359 A stepped f32 field's native maximum rejects a decimal grid point the server accepts as its inclusive maximum](https://github.com/corten-run/corten/issues/2359)

- Express's benchmark JSON routes return a source error, not a missing record, when an upstream 404 is truncated. [JSON API native transport](https://github.com/corten-run/corten/issues/2412).

- Express's benchmark record JSON routes make one upstream GET without retrying a reused connection's 421. [JSON API native transport](https://github.com/corten-run/corten/issues/2412).

- Native JSON benchmarks stop affected record clients from retrying upstream reads and reject unfinished responses.
  [#2412 JSON API r135 cannot pass its native audit for upstream retries and response completion](https://github.com/corten-run/corten/issues/2412)

- Checking `Cache-Control: no-transform` no longer copies field lines when a quoted extension spans them. Compression and conditional responses follow the same policy.
  [#2416 Checking no-transform copies the remaining Cache-Control lines when a quoted extension spans a field boundary](https://github.com/corten-run/corten/issues/2416).

- When the HTTP/1.1 differential test compares a 400 with a 431, it checks the head limit
  when the 431 begins. App behavior is unchanged. [#2446 The differential gate's head-limit class lists a 431 sent before the limit was reached, and a refusal that does not close](https://github.com/corten-run/corten/issues/2446).

- A placement benchmark can measure an expected HTTP refusal and still reject a different status during load.
  [#2447 The placement kit accepts a 404 workload but rejects every correctly answered timed turn](https://github.com/corten-run/corten/issues/2447)

- Corten's own HTTP/1.0 connection no longer advertises keep-alive when it must close after the reply.
  [#2455 An HTTP/1.0 answer that will close says keep-alive, on both connections](https://github.com/corten-run/corten/issues/2455)

- Benchmark operators can continue after reviewed external cleanup of a stopped JSON API audit wait without changing its saved custody or qualifying the attempt. [#2459 JSON API r135's first recovery SSH read leaves a failed host blocking other groups](https://github.com/corten-run/corten/issues/2459).

- Mixed Production replay checks saved native forms without requiring the live write transport in the archive. See [#2515 Mixed Production r162 refuses its saved forms because replay requires live transport](https://github.com/corten-run/corten/issues/2515).

- The Rails Marketplace benchmark now shows its native not-found page for a missing item, with HTTP `404` even without JavaScript. [#2518 Fullstack Browser r163 Rails Marketplace missing item returns an empty 404](https://github.com/corten-run/corten/issues/2518)

- Astro's Marketplace benchmark now renders a native not-found page for a missing item, with HTTP `404` even without JavaScript. [#2521 Fullstack Browser r163 Astro Marketplace missing item returns plain text](https://github.com/corten-run/corten/issues/2521)

- Browser benchmark checks verify Nuxt's mounted native submit handler without running it and require a matching fetch for JavaScript writes.
  [#2522 Fullstack Browser r163 cannot identify Nuxt's mounted native submit handler](https://github.com/corten-run/corten/issues/2522)

- Fullstack Browser captures whitespace-only and empty text children without a
  Chromium child-count contradiction
  ([#2523 Fullstack Browser rejects Chromium's contradictory whitespace child count](https://github.com/corten-run/corten/issues/2523)).

- Fullstack Browser v2 replay now distinguishes confirmed retained resources on a detached page from missing cleanup evidence. Neither qualifies the case. [#2524 Fullstack Browser r163 retains four invalid-event listeners after React Router and TanStack navigation](https://github.com/corten-run/corten/issues/2524)

- Fullstack Browser can account for the initial document's exact listener and observer registrations when native evidence proves that document was destroyed. Unknown and retired Marketplace resources still block qualification. [#2526 Fullstack Browser r163 cannot attribute initial Corten and Next.js runtime resources](https://github.com/corten-run/corten/issues/2526).

- Fullstack Browser can verify Corten's same-document HTML fetches without treating them as new documents or excusing resource cleanup. [Related: Fullstack Browser r163 cannot attribute initial Corten and Next.js runtime resources](https://github.com/corten-run/corten/issues/2526)

- Fullstack Browser binds initial listeners on proved shallow shadow targets and the measured Corten runtime's unchanged document-global registrations on a live landing. Unknown ownership and retained Marketplace work still refuse. [#2526 Fullstack Browser r163 cannot attribute initial Corten and Next.js runtime resources](https://github.com/corten-run/corten/issues/2526).

- Browser benchmark cleanup can wait within its existing deadline for the new document's HTML root, without treating missing resources as zero. [#2534 Fullstack Browser can sample a new document before its HTML root exists](https://github.com/corten-run/corten/issues/2534).

- Fullstack Browser saved validation keeps sealed cell records bound to the original validated summary in both passes. Qualification rules are unchanged. [#2535 Fullstack Browser saved verification loses the cell binding after rereading summary.json](https://github.com/corten-run/corten/issues/2535).

- Failed native JSON API timing observations now distinguish why an executable inode mismatch could not be retried or accepted. [#2536 JSON API r164 is cancelled on a device-or-inode executable recheck](https://github.com/corten-run/corten/issues/2536).

- Fullstack Browser saved replay reads all pages of a retained typed DOM transcript even if native identity is missing. Missing identity still blocks qualification. [#2539 Fullstack Browser replay leaves typed DOM transcript pages unread when native identity is unavailable](https://github.com/corten-run/corten/issues/2539).

- The benchmark host census rereads a memory peak below its current count once
  within the same census. Saved evidence still uses the same checks.
  [#2542 Fullstack Browser r163 host replay rejects one independently sampled memory current above peak](https://github.com/corten-run/corten/issues/2542).

- The HTTP/1.1 default decision summarizes its current evidence and links to the full historical record. Server behavior is unchanged.
  [#2553 Choice 78 (own-http1) is 154,344 characters, 12% of design.md and twice the next Choice: an implementation description and run log that h1.rs and app.md also hold, the shape #2016 removed from Choice 70](https://github.com/corten-run/corten/issues/2553)

- The native ntex JSON benchmark now builds with `ahash` 0.8.15. This changes the
  dependency input for new builds, not earlier results or the framework.
  See [#2554 Cargo.lock and ten benchmark locks still build hyper 1.12.0, zstd 1.5.7 and 13 other crates past the 3-day publish age: #2017 closed with only the pin-project refresh](https://github.com/corten-run/corten/issues/2554).

- Future Catalog benchmark builds use Proa 0.4.3; saved results keep their original inputs.
  [#2554 Cargo.lock and ten benchmark locks still build hyper 1.12.0, zstd 1.5.7 and 13 other crates past the 3-day publish age: #2017 closed with only the pin-project refresh](https://github.com/corten-run/corten/issues/2554)

- The workspace lock refreshes compatible Rust dependencies without changing compression versions. Standalone benchmark locks keep their own pins for separate benchmark-input checks
  ([#2554 Cargo.lock and ten benchmark locks still build hyper 1.12.0, zstd 1.5.7 and 13 other crates past the 3-day publish age: #2017 closed with only the pin-project refresh](https://github.com/corten-run/corten/issues/2554)).

- Ten benchmark recipes use the pinned Rust 1.100.1 image; the Fullstack Browser Rust builders
  and saved measurements keep their existing pins
  ([Rust benchmark refresh](https://github.com/corten-run/corten/blob/main/bench/workloads/version-refresh-rust.md#rust-11001-patch-refresh)).

- Pace monitored benchmark source-audit transfers so queued data does not starve lease renewals ([#2558 Mixed Production r165 loses its monitor lease during the source audit transfer](https://github.com/corten-run/corten/issues/2558)).

- Catalog CI retains the Next.js parity check when the Browser DOM verifier changes without rebuilding unrelated adapters.
  See [#2582 Scope Catalog parity to the actual consumers of the Fullstack Browser DOM verifier](https://github.com/corten-run/corten/issues/2582).

- A change to the ntex benchmark lock keeps the JSON and Evidence checks without
  scheduling unrelated Catalog adapters.
  See [#2593 An ntex-only lock change queues all 20 Catalog jobs without building ntex](https://github.com/corten-run/corten/issues/2593).

- Run the Proa Catalog correctness check for Proa-only changes without building unrelated adapters.
  [#2602 Run Proa Catalog parity for Proa changes instead of twenty unrelated adapters](https://github.com/corten-run/corten/issues/2602)

- The deployment guide shows how to size `App::max_connections` for direct deployments
  and leave room for ordinary requests alongside long-lived streams. [#2603 Decide whether serve caps connections by default: slow readers and undeadlined bodies are bounded only by max_connections](https://github.com/corten-run/corten/issues/2603).

- Keep the Catalog CI scope check working when a shared parity command has adapter-specific options.
  [#2612 The Proa Catalog scope test fails when the shared check-only command carries Phoenix options](https://github.com/corten-run/corten/issues/2612)

- The [request guide](https://github.com/corten-run/corten/blob/main/docs/guide/requests-and-forms.md#choosing-a-status)
  shows how to return a 400 from a handler and when to use the other common statuses.

- Fullstack Browser distinguishes a retired Livewire alert form's HTML declaration from a component still registered at cleanup. The Laravel fixture records initial hydration once per document. [#2634 Fullstack Browser Laravel retains a submit listener that changes detached Marketplace DOM](https://github.com/corten-run/corten/issues/2634)

- Reuse precomputed decimal scales when prefilling stepped numbers, without changing the displayed
  value ([#2642 Recover the request instructions added by exact-grid NumberField prefills](https://github.com/corten-run/corten/issues/2642)).

- The request-cost check counts native number prefill rendering separately for large `f32` values that need repair or are already on their step, and for fine-origin `f64` values. [#2642 Recover the request instructions added by exact-grid NumberField prefills](https://github.com/corten-run/corten/issues/2642)

- Corten's own HTTP/1.1 connection gives the app two pieces of a request body that has already arrived, handler and streamed answer counted together, each time it runs the connection, so a flood of one-byte chunks no longer doubles a new client's wait.
  ([#2644 A new client waits longer under a flood of one-byte chunks on Corten's own connection](https://github.com/corten-run/corten/issues/2644))

- An edit to the multicore benchmark guide retains Corten, JSON and Evidence checks without
  rebuilding the other Catalog adapters.
  See [#2646 A multicore benchmark guide edit runs all 21 Catalog parity jobs](https://github.com/corten-run/corten/issues/2646).

- Contributors can read staged request future sizes in CI without rebuilding the optimized test suite locally. [#2649 Keep staged future sizes from the release harness CI already builds](https://github.com/corten-run/corten/issues/2649)

- For contributors, the [request-cost fixture](https://github.com/corten-run/corten/tree/main/bench/request-cost#which-tool-for-which-number)
  now has a repeatable in-process count for the router's rendered 405. Application behavior is unchanged.

- Fullstack Browser checks the Leptos enhanced alert write against its declared server action without changing the HTML fallback. [#2656 Fullstack Browser expects the Leptos HTML fallback route for hydrated alert writes](https://github.com/corten-run/corten/issues/2656).

- Browser CI skips the benchmark apparatus for a verified pull request changing only listed test drivers and their allowed companions. Example-browser tests still run. [#2657 Required browser CI spends 14m41s on the native benchmark apparatus for an unrelated smoke-only change](https://github.com/corten-run/corten/issues/2657)

- Fullstack Browser recognizes completed parser-issued Wasm preloads with JavaScript disabled. [#2659 Fullstack Browser cannot attribute a Leptos Wasm preload with JavaScript disabled](https://github.com/corten-run/corten/issues/2659).

- Fullstack Browser now accounts for Leptos's two document-lifetime Window listeners only when capture and replay prove their exact Wasm bootstrap. It still refuses unknown registrations, pending work, and changes to the detached Marketplace page. [#2662 Fullstack Browser cannot attribute Leptos window listeners across the journey](https://github.com/corten-run/corten/issues/2662)

- Fullstack Browser verifies the Leptos Home cleanup link's history navigation without expecting a new HTTP document. [#2663 Fullstack Browser expects a new document for the Leptos same-document Home cleanup](https://github.com/corten-run/corten/issues/2663).

- The benchmark account retry test no longer depends on runner timing to exercise clock rollback. See [#2665 The cloud account settlement workload's retry-timer-rollback test fails now and then](https://github.com/corten-run/corten/issues/2665).

- Compare listed HTTP/1.1 test differences between CI runs without rebuilding either revision
  ([#2668 Retain the HTTP/1.1 differential gate numeric trace in hosted logs](https://github.com/corten-run/corten/issues/2668)).

- The cloud-account settlement test and its fixture no longer rebuild Catalog adapters in CI. The workload test and benchmark evidence checks still run. See [#2671 Keep cloud-account settlement test changes out of Catalog parity](https://github.com/corten-run/corten/issues/2671).

- The request-cost kit counts long-method refusals that arrive in the preceding POST's body read, on both HTTP/1.1 connections. It checks both replies and the server's receive boundaries. [#2672 Count OPTIONS *, CONNECT, empty lines, chunk extensions and long methods in the request-cost kit](https://github.com/corten-run/corten/issues/2672)

- The request-cost kit now checks portless CONNECT, leading empty lines, a method that fills the head limit, and too many request fields on both HTTP/1.1 connections. [#2672 Count OPTIONS *, CONNECT, empty lines, chunk extensions and long methods in the request-cost kit](https://github.com/corten-run/corten/issues/2672)

- The request-cost kit now checks and counts `OPTIONS *`, a well-formed refused `CONNECT`, and chunked request bodies with extensions on both HTTP/1.1 connections. [#2672 Count OPTIONS *, CONNECT, empty lines, chunk extensions and long methods in the request-cost kit](https://github.com/corten-run/corten/issues/2672)

- Approved replay of saved, sealed benchmark archives has a four-hour limit. Ordinary replay is unchanged.
  See [#2677 Mixed Production r173 still reaches the sealed replay deadline during official Windows collection](https://github.com/corten-run/corten/issues/2677).

- Stepped `f32` fields render their native bounds with fewer instructions and keep the same inclusive maximum.
  [#2683 Recover the instruction cost of checking stepped f32 caps that already render correctly](https://github.com/corten-run/corten/issues/2683)

- Framework CI and selected benchmark images use the [Node 26.15.0 security release](https://github.com/nodejs/node/releases/tag/v26.15.0).
  Fullstack Browser keeps its existing app and upstream pins pending an exact asset comparison.
  [#2684 Framework CI and every Node benchmark image pin Node 26.13.1 while 26.14.0, the newest LTS release, has had official images since 2026-12-01](https://github.com/corten-run/corten/issues/2684).

- Future Django, Laravel, and Nuxt benchmark builds use available security patches without changing saved results. See [#2685 The Django and Laravel benchmark apps build on Django 6.1.3 and FrankenPHP 1.14.0 after their security releases 6.1.4 and 1.14.1, and Nuxt's lock keeps node-forge, terser and tar past published advisories](https://github.com/corten-run/corten/issues/2685).

- Live-only Laravel recipe and input-check changes and the workload deployment test no longer rebuild unrelated Catalog adapters. Shared benchmark code still selects the full matrix. See [#2688 Live-only Laravel recipe and a deployment test fan out to all 21 Catalog parity apps](https://github.com/corten-run/corten/issues/2688).

- The Laravel live benchmark's local browser check saves its bounded receipt even in a clean checkout. [#2690 Laravel's local browser check passes all six cases but cannot save its receipt in a clean checkout](https://github.com/corten-run/corten/issues/2690)

- Workload guide tooling changes no longer queue unrelated benchmark adapter builds.
  [#2695 Workload guide tooling starts every Catalog adapter parity job](https://github.com/corten-run/corten/issues/2695)

- Let the sealed collector finish [Mixed Production r173](https://github.com/corten-run/corten/issues/2696) without treating its lost read-only archive check as acknowledged.

- Multicore guide edits on a `codex/prose-` branch can reuse Rust CI from their already-tested base. [#2701 Prose-only benchmark guide edits rebuild both Rust CI lanes](https://github.com/corten-run/corten/issues/2701)

- Reuse successful Rust checks from the exact main base for explicitly opted-in edits to audited standalone Node benchmark package inputs; adapter parity and browser checks still run. [#2704 Standalone Node benchmark dependency updates rebuild both framework Rust CI lanes](https://github.com/corten-run/corten/issues/2704)

- Benchmark Evidence shares one signed Git build across its three hosted suites and keeps a cold-build path.
  [#2705 Benchmark Evidence rebuilds the same Git-capable Playwright image in each job and APT setup can take 20 minutes](https://github.com/corten-run/corten/issues/2705)

- Request Cost collects one set of readings when the verified probes are identical, and still
  compares distinct probes on the same runner.
  [#2710 Request Cost times a byte-identical probe twice and runs out of time before every allocation row](https://github.com/corten-run/corten/issues/2710)

- CI's browser benchmark apparatus can reuse the compiled Git install from a successful Benchmark Evidence run on `main`, with the signed-source build still available when no matching install can be verified. See [#2712 CI's benchmark-apparatus job spends up to 24 minutes rebuilding its Playwright tools image before the tests](https://github.com/corten-run/corten/issues/2712).

- Benchmark Evidence names its compiled Git artifact by the declared recipe inputs and Playwright base digest, without changing what the browser checks run. See [#2712 CI's benchmark-apparatus job spends up to 24 minutes rebuilding its Playwright tools image before the tests](https://github.com/corten-run/corten/issues/2712).

- Changes to the standalone Fullstack build and droplet scripts no longer queue unrelated Catalog adapter builds.
  [#2719 Standalone Fullstack build tooling queues all 21 Catalog adapter parity jobs](https://github.com/corten-run/corten/issues/2719)

- Clarified that `send_timeout(None)` leaves transport shutdown unbounded, and that `header_timeout` after an answer is noticed on a transport read, which an app holding an upload without reading it can defer.
  [#2725 Half-close follow-ups: an unreachable header-timeout arm, the look's invariant, and three doc and test notes](https://github.com/corten-run/corten/issues/2725)

- React Router and TanStack benchmark package updates can reuse verified Rust CI from their
  exact main base without skipping their own parity checks.
  [#2731 Paired React Router and TanStack benchmark lock changes still run both framework Rust CI jobs](https://github.com/corten-run/corten/issues/2731)

- Catalog CI reuses the verified Leptos tools stage without skipping parity or changing benchmark builds.
  [#2735 Leptos holds the full Catalog CI matrix for 15 to 18 minutes without a build and verification timing split](https://github.com/corten-run/corten/issues/2735).

-   Balanced placement diagnostics and admission reuse seeded draws to finish sooner without
    changing which runs qualify. [#2743 Two balanced placement tests spend 98 seconds of hosted CI rechecking sizing](https://github.com/corten-run/corten/issues/2743)

- Pull requests that edit only the listed placement analysis files no longer run unrelated example browser suites. Placement checks still run.
  [#2747 Placement-only benchmark PRs wait for three unrelated example browser suites](https://github.com/corten-run/corten/issues/2747)

- Verified pull requests confined to the standalone placement answer checker and header mask no longer run unrelated example browser tests. Placement tests and the Firefox Listings Feed resource fixture still run. [#2747 Placement-only benchmark PRs wait for three unrelated example browser suites](https://github.com/corten-run/corten/issues/2747)

- The example browser suites no longer run on pull requests that only edit the listed placement turn tools and tests. The placement and Listings Feed resource checks still run. [#2747 Placement-only benchmark PRs wait for three unrelated example browser suites](https://github.com/corten-run/corten/issues/2747)

- Static-file and favicon requests now honor `If-Match`. A stale tag gets `412 Precondition Failed` instead of bytes of a different version.
  [#2748 A static file ignores If-Match, so a range request whose If-Match names an old tag gets 206 bytes of the new file instead of 412](https://github.com/corten-run/corten/issues/2748)

- Hosted Leptos parity uses BuildKit 0.35.1. The verified tools cache gets a new key; benchmark recipes and saved results are unchanged. [#2749 Catalog CI builds the Leptos benchmark image on BuildKit v0.34.2, pinned by digest in a script added 2026-12-04, while v0.35.1 has been out since 2026-11-19](https://github.com/corten-run/corten/issues/2749)

- A dynamically compressed static file keeps the matching `200` response's weak ETag on an `If-None-Match` `304`.
  [#2753 An If-None-Match-only static 304 loses the weak validator of a dynamically encoded 200](https://github.com/corten-run/corten/issues/2753)

- Matching static `If-Match` ranges reuse the selected identity file’s response body after middleware and encoding checks.
  [#2754 Recover the extra instructions and allocations on a matching static If-Match range](https://github.com/corten-run/corten/issues/2754)

- The HTTP/1.1 differential gate checks stricter refusals, refused `CONNECT` requests and
  requests answered after hyper closed against the bytes each connection's own pipe took
  ([#2760 Judge the gate's refusals by the bytes the judged connection took](https://github.com/corten-run/corten/issues/2760),
  [#2771 Differential gate follow-ups from the default flip's seventh reviews: a last request's body limits, control assertions and wording](https://github.com/corten-run/corten/issues/2771)).

- Read-only workload planner edits keep Corten, JSON and evidence checks without rebuilding unrelated Catalog adapters. [#2766 A read-only workload planner edit schedules all 21 Catalog parity jobs](https://github.com/corten-run/corten/issues/2766)

- An unsatisfiable static range needs less work to write its `Content-Range` header. An empty
  `416` still names the unencoded body's length.
  [#2768 Recover the extra instructions on a static 416 with a matching If-Match](https://github.com/corten-run/corten/issues/2768)

- Catalog-only CI selector edits still check all Catalog adapters without rerunning Request Cost. [#2769 Catalog-only selector changes rerun the full Request Cost measurement](https://github.com/corten-run/corten/issues/2769)

- Catalog CI keeps Corten and JSON parity for edits to the standalone multicore topology checker or its test without rebuilding unrelated adapters ([#2775 A standalone multicore topology checker edit schedules all 21 Catalog parity jobs](https://github.com/corten-run/corten/issues/2775)).

- Fullstack Browser budgets teardown from a fresh census, refuses an unsettled Docker CLI at cutoff without releasing its lock early, and keeps images if executable sealing is refused. See [#2778 Fullstack Browser r182 cancels when Nuxt teardown holds the Docker lock past the observer's sample deadline](https://github.com/corten-run/corten/issues/2778).

- Refresh the pinned Python, Ruby and Spring benchmark base images for future builds without changing app dependency locks.
  [#2782 The Django, FastAPI and Rails benchmark images pin Python 3.15.2 and Ruby 4.0.10 digests built on Debian 13.7, while every other Debian benchmark image moved to 13.8](https://github.com/corten-run/corten/issues/2782).

- Corten's HTTP/1.1 connection now warns when its encoder refuses a reply's head and closes without sending it. The warning gives the reason without exposing header values.
  [#2785 Log when the own HTTP/1.1 connection cannot send an answer's head](https://github.com/corten-run/corten/issues/2785)

- Request Cost verifies one close sequence per connection in both own HTTP/1.1 post-body cases, without changing Corten's HTTP behavior. See [#2789 Make the two post-body Request Cost allocation windows use one verified close sequence](https://github.com/corten-run/corten/issues/2789).

- The benchmark durability check accepts extra samples saved before a paused record sync, while still requiring that references wait for the record to be saved.
  [#2795 The native durability test requires exactly two samples before a paused sync](https://github.com/corten-run/corten/issues/2795).

- The placement trend's refusal tests use smaller fixtures without changing benchmark runs or their evidence checks.
  [#2803 Placement trend controls rebuild full result trees for single-record failures](https://github.com/corten-run/corten/issues/2803)

- Editing only the isolated host durability test no longer queues Catalog or JSON parity. Benchmark Evidence and the native Linux kernel check still run it ([#2804 Keep the isolated host durability test out of Catalog and JSON parity](https://github.com/corten-run/corten/issues/2804)).

- Catalog CI tries the Docker Hub mirror for pinned image pulls before falling back to Docker Hub.
  [#2806 Use the hosted Docker Hub mirror for the Catalog harness after its pinned Node pulls hit the anonymous limit](https://github.com/corten-run/corten/issues/2806)

- Request Cost keeps the close sequence consistent across four Corten refusal cases so unrelated changes are less likely to fail on scheduling noise. See [#2816 Own-connection refusal cases in request-cost vary more between windows than the counted budget](https://github.com/corten-run/corten/issues/2816).

- Document, Corten and dashed handlers now count like `on:click`. Previously missed `scope` calls now give the same E0080 for a rootless owner. Use direct `js::name(..)` calls.
  Nested definitions and quotes count too. [#3220 A handler quoted inside another macro counts toward a component's root](https://github.com/corten-run/corten/issues/3220)
  [#3218 Give document, Corten and dashed on: handlers the same component root as on:click](https://github.com/corten-run/corten/pull/3218)

- Future Nuxt benchmark builds use the fixed minimatch 11.0.10 under glob 14; saved results keep their recorded inputs.
  [#2827 Nuxt's benchmark lock keeps minimatch 11.0.9 under glob 14 after GHSA-3924-r96c-gp9w, while the fixed 11.0.10 is inside glob's range](https://github.com/corten-run/corten/issues/2827)

- Corten's HTTP/1.1 server no longer allocates a closing future when it finds a client's reset while reading the next request's head. It still offers any queued answers once without waiting.
  [#2835 Corten serves HttpArena's baseline at 72% of hyper's rate and limited-conn at 62%, at about 1.6 times its CPU a request](https://github.com/corten-run/corten/issues/2835)

- Text responses take less work to finish with compression enabled, and checking a write's `Origin` no longer needs a lowercase copy. The response headers and origin policy are unchanged. [#2835 Corten serves HttpArena's baseline at 72% of hyper's rate and limited-conn at 62%, at about 1.6 times its CPU a request](https://github.com/corten-run/corten/issues/2835)

- Changes confined to the Live review and campaign tests keep Corten, JSON and Linux evidence checks without rebuilding unrelated Catalog adapters. See [#2841 Live-only test and fixture edits schedule every Catalog adapter parity job](https://github.com/corten-run/corten/issues/2841).

- Concurrent Fullstack build checks keep their logs and peak-memory sample files separate, so one step cannot report another step's failure. See [#2843 builds.mjs writes every step's output to a fixed /tmp/step.log, so concurrent checks read each other's output](https://github.com/corten-run/corten/issues/2843).

- The default logger formats short events, including warnings for refused HTTP/1.1 reply heads,
  without allocating a line buffer. Longer events are still written in full. [#2845 Recover the cost of the refused-head warning on Corten's own connection](https://github.com/corten-run/corten/issues/2845).

- Request Cost collects kept and turnover readings in parallel, still pairing base and head
  on the same CPU for each row. One required verdict checks both parts and keeps the existing
  thresholds. [#2848 Request Cost can spend its 36-minute budget before counting every allocation row](https://github.com/corten-run/corten/issues/2848)

- A placement benchmark can measure a 304 revalidation and refuse a different status during load.
  [#2858 Recover the extra instructions and allocation on static revalidation](https://github.com/corten-run/corten/issues/2858)

- Static revalidation can reuse the file's weak validator when the selected response would be compressed on the fly.
  [#2858 Recover the extra instructions and allocation on static revalidation](https://github.com/corten-run/corten/issues/2858).

- Set `App::strict_pipelining(true)` to make Corten's own HTTP/1 connection write and flush each final answer before it starts the next pipelined request. Batching stays on by default.
  See [#2863 Let an app finish and flush each answer before Corten's own connection begins the next pipelined request](https://github.com/corten-run/corten/issues/2863).

- Standalone FastAPI, Django and Gin dependency refreshes can reuse Rust CI from an
  already checked main base without skipping their own benchmark checks.
  [#2872 Standalone Python and Gin benchmark dependency updates rerun both framework Rust CI jobs](https://github.com/corten-run/corten/issues/2872)

- Run only Corten's Catalog adapter parity for standalone Fullstack summary changes, while keeping JSON and Benchmark Evidence checks.
  [#2876 Standalone Fullstack summary edits queue every Catalog adapter parity job](https://github.com/corten-run/corten/issues/2876).

- The example site's machine workflow uses OpenTofu 1.13.11 for configuration checks and deploys, with the same provider lock. See [#2900 The corten-site machine workflow pins OpenTofu 1.13.9, two security patch releases behind 1.13.11](https://github.com/corten-run/corten/issues/2900).

- Keep the hosted no-JavaScript Wasm preload control from depending on Chromium's event delivery race, without changing what saved Browser Evidence accepts. [#2901 Hosted Browser Evidence intermittently cannot bind its no-JS Wasm preload](https://github.com/corten-run/corten/issues/2901)

- Release Request Cost now checks and counts unchanged historical responses on
  tag-based patch releases. [Patch comparison](https://github.com/corten-run/corten/blob/main/bench/request-cost/README.md#compare-a-release-with-its-candidate).

- Require at least `pin-project-lite` 0.2.19 so app locks cannot retain the yanked versions.
  [#2917 Replace the yanked pin-project-lite versions in the workspace and benchmark locks](https://github.com/corten-run/corten/issues/2917)

- Changes to the separate Live Phoenix Mix inputs [no longer start unrelated Catalog parity jobs](https://github.com/corten-run/corten/issues/2934).

- Pull requests that change only the standalone Fullstack round helper no longer rebuild unrelated Catalog adapters. Corten parity, JSON, and Benchmark Evidence still run.
  [#2944 Keep standalone Fullstack round helpers out of unrelated Catalog parity](https://github.com/corten-run/corten/issues/2944)

- Strict Clippy checks no longer report an unused layout-test constant on Windows and other
  targets outside Linux x86-64. [#2951 A test-only scope layout constant is dead code outside Linux x86-64 test builds](https://github.com/corten-run/corten/issues/2951)

- New monitored JSON API benchmark hosts use the same five-second SSH keepalive as Browser, giving lost clients time to drain before the existing bootstrap deadline. [#2963 JSON API r197 exits before publishing its first campaign state](https://github.com/corten-run/corten/issues/2963)

- Fullstack Browser now verifies that Chromium disabled back-forward caching before counting a replaced page as destroyed. [Cleanup evidence issue](https://github.com/corten-run/corten/issues/2965).

- Fullstack Browser accounts for canceled default-icon attempts on proved same-document item routes without counting them as HTTP requests or changing cleanup deadlines. ([#2965 Fullstack Browser needs applicable cleanup evidence after a document replacement](https://github.com/corten-run/corten/issues/2965))

- Fullstack Browser can attribute Livewire's Home fetch and pre-wire favicon cancellation without clearing a cleanup failure. [#2965 Fullstack Browser needs applicable cleanup evidence after a document replacement](https://github.com/corten-run/corten/issues/2965)

- Fullstack Browser binds canceled default-icon attempts to already observed SvelteKit routes and Hotwire Home without changing cleanup windows or dropping HTTP requests. ([#2965 Fullstack Browser needs applicable cleanup evidence after a document replacement](https://github.com/corten-run/corten/issues/2965))

- A benchmark launch checks settled exit-one retirement records without reading the previous failed result. [#2968 Fullstack Browser launch rereads retired failures before it can start a new run](https://github.com/corten-run/corten/issues/2968).

- An interrupted download with an empty placeholder no longer strands a benchmark retry after independently verified pre-campaign host retirement. [#2972 Admit a verified pre-campaign retirement after an interrupted custody download](https://github.com/corten-run/corten/issues/2972)

- Let the next benchmark launch account for an independently retired unused host that stopped before upload. [#2980 A pre-upload benchmark setup failure blocks new runs after its host is removed](https://github.com/corten-run/corten/issues/2980)

- An approved independent benchmark launch that fails its read-only placement check before writing intent no longer strands its two owned locks when transport close is uncertain.
  [#2982 A failed read-only placement check leaves both official benchmark launch locks held](https://github.com/corten-run/corten/issues/2982).

- Benchmark setup can retry a provider account read after a proved connection closure, without repeating provisioning.
  [#2983 A settled provider account read drops an otherwise healthy benchmark setup](https://github.com/corten-run/corten/issues/2983)

- The hosted browser tools can recover from a transient Ubuntu index size mismatch with one bounded, signed APT retry. Invalid signatures and persistent mismatches still stop before install. [#2990 Recover CI image preflights from a transient Ubuntu package index mismatch without relaxing verification](https://github.com/corten-run/corten/issues/2990)

- The Native AOT benchmark image retries an Ubuntu package index size mismatch once before
  installing its compiler dependencies. Persistent mismatches, bad signatures and deadlines still
  stop the build. ([#2990 Recover CI image preflights from a transient Ubuntu package index mismatch without relaxing verification](https://github.com/corten-run/corten/issues/2990))

- Update both Phoenix benchmark apps to [LiveView 1.2.16](https://hex.pm/packages/phoenix_live_view/1.2.16).
  Previously measured runs retain their original inputs.
  [#2991 Both Phoenix benchmark apps lock phoenix_live_view 1.2.15 while 1.2.16 fixes an XSS in dynamic_tag (EEF-CVE-2026-144442)](https://github.com/corten-run/corten/issues/2991)

- Build both Gin benchmark apps with [Go 1.27.5](https://go.dev/doc/devel/release#go1.27.5).
  Earlier benchmark runs keep their recorded inputs.
  [#2992 The Gin benchmark apps build with Go 1.27.4 while Go 1.27.5 has security fixes in net/http, mime/multipart and encoding/json](https://github.com/corten-run/corten/issues/2992)

- Build the ASP.NET benchmark apps with the [.NET 11.0.1 security release](https://github.com/dotnet/core/blob/main/release-notes/11.0/11.0.1/11.0.1.md). Earlier benchmark runs keep their recorded inputs.
  [#2993 The ASP.NET benchmark apps build on .NET SDK 11.0.100 and run on 11.0.0 images while the 11.0.1 security release fixes 24 CVEs](https://github.com/corten-run/corten/issues/2993)

- The benchmark host observer can retry a fresh Docker startup name change found late in the first capture, within the original sample deadline. The retry still checks the exact process and container generation.
  ([#2994 Fullstack Browser r208 cancels before its first case on a Docker process-name change](https://github.com/corten-run/corten/issues/2994))

- Keep redirects to a `Uri` with UTF-8 path or query text working with `http` 1.6.0. [#2996 With http 1.6.0, a cookie path with non-ASCII text panics when its Set-Cookie header is built, and three library tests fail](https://github.com/corten-run/corten/issues/2996)

- Fullstack Browser binds the Leptos hydration listeners to the exact JavaScript and Wasm emitted by the current locked build. Older results still use their measured source. ([#2999 Fullstack Browser Leptos listener pins no longer match the locked build](https://github.com/corten-run/corten/issues/2999))

- Fullstack Browser recognizes Leptos hydration listeners at the exact call sites in the Wasm emitted by the updated Serde lock. Earlier runs still use their measured source. ([#2999 Fullstack Browser Leptos listener pins no longer match the locked build](https://github.com/corten-run/corten/issues/2999))

- Benchmark collection can retry an exact host lookup before a mutation if a transient transport error occurs before any response and the request is proved closed. It keeps the original deadline. ([#3012 Retry a proved-closed exact-host read before benchmark collection](https://github.com/corten-run/corten/issues/3012))

- The hosted Fullstack Browser smoke reports coarse Chromium target observations when worker-absence proof refuses an uncovered target, without printing URLs or identities. See [#3019 Benchmark Evidence browser row fails on an uncovered Chromium target type again](https://github.com/corten-run/corten/issues/3019).

- Start the Next.js native parity app and fixture upstream on child-owned loopback ports, so a competing listener cannot be mistaken for the test app.

- Release Request Cost now checks the known HTTP response differences against the exact Corten 0.3.2 tag when the candidate uses the native connection. It still refuses unexplained differences. [#3040 Release Request Cost drops the known HTTP differences when the last release is 0.3.2](https://github.com/corten-run/corten/issues/3040)

- Fullstack Browser verifies the live History Entry listener at its current Corten runtime call site. [#3043 Fullstack Browser rejects the current Corten History Entry listener site](https://github.com/corten-run/corten/issues/3043)

- Take the [Phoenix 1.8.18 socket memory fix](https://github.com/phoenixframework/phoenix/security/advisories/GHSA-mp48-9ff3-7rrv)
  and [OTP 29.2](https://github.com/erlang/otp/releases/tag/OTP-29.2) in both Phoenix benchmark apps.
  Previously measured runs retain their original inputs.
  [#3052 Both Phoenix benchmark apps lock Phoenix 1.8.17 on OTP 29.1.3 while Phoenix 1.8.18 fixes unbounded socket message memory (EEF-CVE-2026-121807) and OTP 29.2 fixes nine CVEs](https://github.com/corten-run/corten/issues/3052)

- Take Python 3.15.3 and its security fixes in the Django and FastAPI benchmark images, pinned by digest. Existing benchmark results keep their measured inputs.
  [#3053 The Django and FastAPI benchmark images pin Python 3.15.2 while the 3.15.3 security release has 14 security fixes](https://github.com/corten-run/corten/issues/3053).

- The [Browser Evidence startup smoke](https://github.com/corten-run/corten/blob/main/bench/fullstack-browser/LIFECYCLE.md#receipts)
  now distinguishes missing request receipts from ones observed after the proof closed, without logging URLs.
  The retirement check is unchanged.

- Release preparation leaves the section separator out of new changelog archives. [#3062 Do not copy a changelog section separator into a new release archive](https://github.com/corten-run/corten/issues/3062)

- Pull requests on a `codex/catalog-scope-` branch that edit only the Catalog selector, the shared scope script, its test and the Catalog guide reuse both Rust CI jobs from their verified main base instead of rebuilding them. [#3068 Reuse the verified Rust release job for audited Catalog selector-only edits](https://github.com/corten-run/corten/issues/3068)

- On plain TCP on Linux, an HTTP/1.1 handler still waiting after its client's FIN gets a
  `100 Continue` sent ahead of its answer: a client that closed the connection resets it and the
  handler is dropped with `Disconnected`; a half-closed client reads its answer. [#3085 Corten keeps a cancelled request's upstream call running after the client's FIN, where ASP.NET and Express cancel it](https://github.com/corten-run/corten/issues/3085)

- Browser subscriptions retry a dropped live feed promptly from its last cursor. An unavailable
  feed still backs off between attempts. [#3096 Corten's live feed waits about 1 s before its first reconnect, where every other Recoverable Live adapter recovers in 11 to 82 ms](https://github.com/corten-run/corten/issues/3096)

- Request Cost requires the serving thread's upload-reset syscall sequence through both dumps, including a blocked wait after any dump interruption. [#3097 Make Request Cost's body-reset-own windows count the same work, so its noise stops sending unrelated counted changes to the measured way](https://github.com/corten-run/corten/issues/3097).

- Corten's own HTTP/1.1 connection gives the app small chunks of a request body that arrived together as one piece of up to 64 framed bytes, so a POST of 18 one-byte chunks counts about 40% fewer instructions; a flood of small chunks stays bounded by bytes a poll.
  ([#3105 Hand already-buffered small chunks of a request body to the app as one piece on Corten's own connection](https://github.com/corten-run/corten/issues/3105))

- A submit key, caller read or locale in a task a staged route moved its request to, and a caller read or locale in an error page whose extractor replaced or removed its signal, now reach the answer's caching. Purge affected URLs from shared caches after upgrading.
  [#3106 Marks made in a task from a request or parts the handler moved there with another signal stay out of the answer's caching](https://github.com/corten-run/corten/issues/3106)

- Scoped handlers in deferred markup keep their owner's scope name when a helper forwards the markup into a nested component.
  [#3107 Preserve a scoped handler's owner when its markup crosses an opaque Render boundary](https://github.com/corten-run/corten/issues/3107)

- Use `corten::http::Body::wrap_feed` to wrap a live feed for metrics or presence while still releasing idle subscribers on HTTP/1 disconnect.
  [#3109 Only a doc-hidden Body::wrap_feed keeps a wrapped feed's idle-FIN teardown, so an app that wraps a feed body holds its reader and the Live benchmark's Corten adapter uses an API no app may](https://github.com/corten-run/corten/issues/3109).

- Future Fullstack and Live Gin benchmark builds use Alpine 3.25 with Go 1.27.5. The Debian runtime and existing measurements are unchanged. See [#3111 Both Gin benchmark apps build on golang:1.27.5-alpine3.24, an older build of the older line, while Go's default Alpine image is now 1.27.5-alpine3.25](https://github.com/corten-run/corten/issues/3111).

- The [deployment guide](https://github.com/corten-run/corten/blob/main/docs/guide/deploy.md#response-compression) explains how to keep
  compression for whole bytes and supply a validator without reading a custom stream
  ([#3114 Compress exact-size and app transfer-coded responses again where Corten can prove it is safe](https://github.com/corten-run/corten/issues/3114)).

- A request that names an entity tag no longer makes Corten read more than 2 MiB of an
  exact-size body it does not hold: a larger one is sent untagged and unread, as without the condition
  ([#3120 Bound the memory a conditional request makes Corten read from an exact-size body it does not hold](https://github.com/corten-run/corten/issues/3120)).

- Request Cost now shows both the bytes an allocation asks for and the space jemalloc gives it
  across eight request cases, without changing the verdict.
  [#3123 Count syscalls and allocated bytes per request, and measure lock changes with more than one worker](https://github.com/corten-run/corten/issues/3123)

- Weekly placement reports now compare the current head with the previous row's exact head as well as the last release, so earlier savings cannot hide a new release-readiness flag. This adds no pull request gate.
  [#3124 Read the weekly placement trend against its previous head so release-relative savings cannot hide a new cost](https://github.com/corten-run/corten/issues/3124)

- Request Cost's upload reset row now identifies an unsupported syscall in its refusal without
  exposing argument values. [#3150 Request Cost's body-reset-own reader refuses an unsupported syscall without saying which](https://github.com/corten-run/corten/issues/3150)

- Request Cost's upload reset count keeps timed allocator purges out of its window and still
  refuses extra locking work. [#3150 Request Cost's body-reset-own reader refuses an unsupported syscall without saying which](https://github.com/corten-run/corten/issues/3150)

- An `App::connect` handler's `2xx` opens a tunnel only if it is the response from `upgrade::tunnel`. Any other success becomes a closing `501`, so a client is never told a tunnel opened when none did. [#3176 A CONNECT handler that returns a plain 2xx without accepting the tunnel tells the client a tunnel opened, then drops the connection](https://github.com/corten-run/corten/issues/3176)

- When an HTTP/1.1 request head grows the read buffer past 8 KiB, Corten releases it while waiting with nothing unread and offers up to 8 KiB for the next read instead of 2,560 bytes.
  ([#3187 A new client waits 9 to 14% longer under CPU-bound header floods on Corten's own connection than on hyper's](https://github.com/corten-run/corten/issues/3187))

- Builds using Corten's workspace or benchmark lockfiles now use Serde 1.0.230 instead of the yanked 1.0.229.
  [#3189 Move the workspace and benchmark locks off the yanked serde 1.0.229](https://github.com/corten-run/corten/issues/3189)

- The API docs now explain which shutdown signals CONNECT and protocol switch callbacks can rely on.
  [#3196 rustdoc warns 37 times on the workspace: public docs link ten private items, including a CONNECT claim #3172 made false, and no check builds the docs](https://github.com/corten-run/corten/issues/3196)

- Fresh default Mixed Production builds use cancellable Spring WebFlux and Django ASGI reads, and Topcoat enforces its request deadline in both Mixed profiles, not in ordinary defaults. The workload and functional gate are unchanged ([#3203 Mixed Production fails its functional gate because Spring, Django and Topcoat miss cancellation or deadline cells](https://github.com/corten-run/corten/issues/3203)).

- Use `--collect` to download a standalone remote benchmark and retire its droplet after the launcher dies.
  See [#3204 bench/remote.mjs cannot collect a run after its launcher dies, leaving a finished droplet running](https://github.com/corten-run/corten/issues/3204).

- The optional Request Cost syscall report stops its tracer and probe even if the supervisor dies.
  [#3222 The Request Cost syscall report leaves its traced probe running if its supervisor is killed](https://github.com/corten-run/corten/issues/3222)

- The UI guide explains why native NumberField arrows can pass a negative maximum without JavaScript and why the handler refuses that step.
  [#3224 Keep NumberField from stepping past a negative cap rounded toward zero](https://github.com/corten-run/corten/issues/3224)

- `subscribe()` retries a dropped live feed immediately, then spreads later retries if the outage continues.
  [#3234 Corten's live feed still recovers from a disconnect 3 to 6 times slower than Leptos because its quick reconnect waits 20 to 80 ms](https://github.com/corten-run/corten/issues/3234)

- The HTTP/1 server now answers `501` and closes before calling your handler for an unsupported request transfer coding before `chunked`, such as `Transfer-Encoding: gzip, chunked`. Plain `chunked` still works.
  [#3238 Corten's own HTTP/1.1 connection passes a gzip transfer-coded body to the handler undecoded instead of answering 501](https://github.com/corten-run/corten/issues/3238)

- A view rendered in the scope where it was built skips a redundant scope change.
  Moving the view under another component still preserves its original owner.
  [#3241 Win back the render cost of keeping each view's construction scope](https://github.com/corten-run/corten/issues/3241)

- Eligible buffered API answers on the native HTTP/1 server keep their original body allocation when deferring security headers.
  [#3243 Carry a deferred API policy in the whole body's own box, without a second allocation or a shared reference count](https://github.com/corten-run/corten/issues/3243)

- Aborting a feed in its `"syncing"` status callback now stops `subscribe()` before it requests or delivers the snapshot.
  [#3248 A feed aborted from its syncing status callback still requests and delivers its snapshot](https://github.com/corten-run/corten/issues/3248)

- Staged routes reuse precomputed scope defaults to skip redundant compression checks on simple buffered answers, without changing their bytes or `Vary` headers.
  [#3037 Reuse scope defaults in buffered compression](https://github.com/corten-run/corten/pull/3037)

- Stepped integer inputs now advertise the last reachable integer as their maximum, so End can select it without weakening the handler's validation.
  [#2433 End can select an integer maximum the browser accepts but the typed step rejects](https://github.com/corten-run/corten/issues/2433).

- [JSON API benchmark transport checks](https://github.com/corten-run/corten/issues/2412) now bind FastAPI's no-retry record client to its transport version and check FastAPI and Drogon against an upstream that drops the first request before headers.

- Give every HTTP-backed JSON API benchmark app more local TCP source ports in
  its own container, and verify the settings in saved evidence.
  [#2537 JSON API r164 Corten saturates its upstream source ports and returns 19,265 server errors](https://github.com/corten-run/corten/issues/2537)

- [Keep verified JSON API benchmark peers comparable](https://github.com/corten-run/corten/pull/3121)
  when one app has incomplete timing evidence or a verified failure.

- Pair JSON API load-resource clocks without treating a pause between the two
  clock reads as a clock step ([#3026 JSON API r207 stops on a load-acquisition clock discontinuity](https://github.com/corten-run/corten/issues/3026)).

- Contributors can keep a release note's original branch-based filename after opening a pull request.
  See [#2437 Keep a valid changelog fragment name after a pull request gets its number](https://github.com/corten-run/corten/issues/2437).

- Page requests skip copying `Accept-Language` for the built-in error page when neither locales nor layout reads can use it. A directly dispatched kept answer reuses the request's `Accept` decision. [Error pages](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#error-pages) and kept answers are unchanged. [#3182 Skip unused error-page language and reuse Accept on kept answers](https://github.com/corten-run/corten/pull/3182)

- Check whether a page can be gzipped without looking up each digest field on a kept hit.
  A digest in the final headers or named in `Trailer` still prevents recoding.
  [#3179 A kept gzip page hit costs 1.31% more instructions since failure media types and digest-preserving compression landed](https://github.com/corten-run/corten/issues/3179).

- The kept-page design note now puts the measured benefits and costs of caching public pages together, with a link to the original runs.
  [#2016 Choice 70's Stands on is 800 lines of measurement runs, 36% of all Stands on text in design.md, so what it stands on now is buried as #966 found for three other entries](https://github.com/corten-run/corten/issues/2016).

- Update Pao to 1.1.6 in both Laravel benchmark development locks without changing their
  production dependencies. [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Future Leptos and Topcoat Live benchmark builds use hashbrown 0.17.2 and zerocopy 0.8.66; existing runs keep their recorded inputs.
  [#2554 Cargo.lock and ten benchmark locks still build hyper 1.12.0, zstd 1.5.7 and 13 other crates past the 3-day publish age: #2017 closed with only the pin-project refresh](https://github.com/corten-run/corten/issues/2554)

- MCP endpoints check the JSON-RPC version without creating a temporary string on each call. The accepted version is still the string `"2.0"`. [#2906 Recover the extra instructions on ordinary MCP calls after the serde_json security update](https://github.com/corten-run/corten/issues/2906).

- `Media` downloads and `Json<T>` answers now build their response headers with less work, without changing the bytes sent.
  The [request-cost kit](https://github.com/corten-run/corten/tree/main/bench/request-cost) now checks all three answer paths ([#2402 Media and Json responses reserve their header maps the slower way, and no request-cost case runs them](https://github.com/corten-run/corten/issues/2402)).

- Completed and failed same-document visits no longer leave their abort listeners registered.
  [Requests and forms](https://github.com/corten-run/corten/blob/main/docs/guide/requests-and-forms.md)

- The watchlist browser smoke now verifies that leaving a page stops it from starting another read, without depending on when a write lands. [#2217 The News leave smoke case needs a deterministic press and a request-identity check](https://github.com/corten-run/corten/issues/2217).

- Stepped `NumberField` inputs take less work to render on fine decimal grids, with the same
  native hints, stored values and keyboard steps.
  [#3227 Reduce the render cost of NumberField's fine decimal grid without losing a legal step](https://github.com/corten-run/corten/issues/3227)

- [#2311 A NumberField whose min has more decimals than its step draws and steps values off their step, so the form cannot be sent (min 0.5, step 1: 1.5 becomes 2)](https://github.com/corten-run/corten/issues/2311): Home keeps a stepped NumberField's exact minimum instead of rounding it off its grid.

- [#2311 A NumberField whose min has more decimals than its step draws and steps values off their step, so the form cannot be sent (min 0.5, step 1: 1.5 becomes 2)](https://github.com/corten-run/corten/issues/2311): The NumberField step controls now keep the browser's 1.5 instead of rounding it to 2. Server-rendered prefills are unchanged.

- On ordinary decimal grids, `NumberField` now takes End to the last step at or below an unaligned maximum without changing the no-script input.
  [#2339 NumberField End and PageUp can miss the last submittable step below an unaligned maximum](https://github.com/corten-run/corten/issues/2339)

- [#2311 A NumberField whose min has more decimals than its step draws and steps values off their step, so the form cannot be sent (min 0.5, step 1: 1.5 becomes 2)](https://github.com/corten-run/corten/issues/2311): Server-rendered NumberField prefills can keep the decimals of a finer minimum, so a field starting at 1.5 with minimum 0.5 and step 1 can be submitted as drawn.

- Fullstack Browser verifies Nuxt's document listeners, form writes and Home cleanup on the built app. See [#2639 Fullstack Browser Nuxt loads a script during cleanup without a retired-page event](https://github.com/corten-run/corten/issues/2639).

- A public answer whose body finishes reading after a write no longer evicts a fresh copy
  from the app's kept answers.
  [#2490 A kept answer that finishes reading its body after a write can evict the fresh copy](https://github.com/corten-run/corten/issues/2490).

- Find the contributor placement-run procedure in one place, in CONTRIBUTING. No app or
  release behavior changes. [#2091 Choice 72 restates in 876 lines the placement-run procedure CONTRIBUTING gives as the gate, so the two are edited in step (19 of 23 commits on 2026-11-24) and the Choice's decision is buried](https://github.com/corten-run/corten/issues/2091).

- Custom extractors and answers can describe their media types and body schemas in OpenAPI,
  including the actual response status. [#2274 External types cannot declare their request and response media types in generated OpenAPI](https://github.com/corten-run/corten/issues/2274)

- Corten's opt-in HTTP/1.1 connection skips the streaming feed for a fixed-length request body that has already arrived in full. [Retire hyper in stages](https://github.com/corten-run/corten/issues/2361)

- Corten's opt-in HTTP/1.1 connection reads the `Content-Length`, `Content-Type` and `Transfer-Encoding` header names by their bytes when a client writes them all in lower case or with the first letter of each word capitalized, so a request with a body takes fewer instructions. [Retire hyper in stages](https://github.com/corten-run/corten/issues/2361)

- [#2636 Use Corten's own HTTP/1.1 connection by default](https://github.com/corten-run/corten/pull/2636): the measured GET used fewer instructions and allocations, and idle connections held less memory. See the [migration guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#cortens-own-connection) for the connection shipped in this release.

- Corten's opt-in HTTP/1.1 connection can reuse a closed connection's 1 KiB answer buffer instead of allocating a new one. Each thread keeps at most one, and never a buffer that grew. [Retire hyper in stages](https://github.com/corten-run/corten/issues/2361)

- Keep Corten's log assertions reliable when framework tests run in parallel. App logging is unchanged.
  [#2070 Tests that capture logs with one tracing subscriber can miss a line in parallel runs](https://github.com/corten-run/corten/issues/2070)

- On supported patch branches, release maintainers can use the hosted exact-candidate preflight instead of repeating the ordinary CI matrix locally. Tagged CI and publish approval still apply.
  [#2617 Run patch release preflight on the merged SHA without publishing](https://github.com/corten-run/corten/issues/2617)

- On Linux, opt in to one event loop per worker with `App::per_core()`. Connection limits and timeouts still apply. Shutdown or dropping `serve` stops its own TCP sockets even if a worker is blocked. See [One event loop per core](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#one-event-loop-per-core) and [#2838 With 32,000 connections each waiting 10 ms, Corten serves 51% of ntex's rate at 1.9 times its CPU a request (HttpArena async)](https://github.com/corten-run/corten/issues/2838).

- `per_core()` workers yield after at most eight consecutive accepts without waiting, giving existing connections a chance to run during bursts ([#3147 A burst of new connections stalls in-flight requests on per_core() workers for 44 to 88 ms](https://github.com/corten-run/corten/issues/3147)).

- Corten's default TCP listeners now ask the OS to queue 1,024 connections instead of 511, so larger bursts can connect without waiting for a retry. OS caps and custom listeners still apply.
  [#3153 A 1,024-connection burst overflows the 511 listen backlog, so the last clients wait a second for a SYN retry](https://github.com/corten-run/corten/issues/3153)

- Serve a tower service without an `App` using `Server`, with Corten's HTTP/1 limits and graceful shutdown. A complete request still waiting for service readiness at idle expiry or shutdown receives `503` before the connection closes ([#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)).

- Refresh the workspace's pin-projection dependency locks without changing app APIs.
  [#2017 Cargo.lock builds pin-project 1.1.13 and pin-project-lite 0.2.17, which #1919 left for later, while 1.2.0 and 0.2.18 cleared the 3-day publish age on 2026-11-22](https://github.com/corten-run/corten/issues/2017)

- With `App::own_http1(true)`, ordinary pipelined GETs take fewer server instructions; responses and protocol-switch checks are unchanged.
  [#2557 Sixteen pipelined GETs cost about 1.2% more cycles on Corten's own connection since protocol switches moved there: win it back](https://github.com/corten-run/corten/issues/2557)

- The placement benchmark kit no longer writes an unused sed script. Saved plans that use the JSON mask need no changes.
  [#2198 The placement plan still writes mask.sed and the scripts export MASK, though nothing reads it](https://github.com/corten-run/corten/issues/2198).

- Placement benchmark reports show when the declared gate outcomes became fixed if the remaining placements are valid, without stopping the run or changing its verdict.
  Related: [#2987 Cycle readings: evidence from the recent campaign and lighter options to decide on](https://github.com/corten-run/corten/issues/2987).

- A native API read that takes only `Params` or no arguments can send its fixed text answer without allocating response headers. See [#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030).

- New portable smoke tests run in the ordinary checks without a root manifest edit that would select every Catalog adapter. See [#2481 Registering one portable smoke test in package.json selects all 20 Catalog parity jobs](https://github.com/corten-run/corten/issues/2481).

- The server dependency refresh note no longer sends unrelated adapters through Catalog parity. The apps whose pins change still run. See [#2483 A dependency refresh note turns a two-adapter Catalog check into all 20 adapters](https://github.com/corten-run/corten/issues/2483).

- The profiler's test for a copy that exits during the port check now observes that exit directly rather than relying on two sleeps. [#3010 Synchronize the profiler test with the child exit instead of sleeping](https://github.com/corten-run/corten/issues/3010).

- The [request-cost kit](https://github.com/corten-run/corten/blob/main/bench/request-cost/README.md#the-cases) counts the empty `503`
  that Corten's own connection sends at the quiet timeout after an HTTP/1 client half-closes.
  ([#2724 Count the half-close paths of Corten's own HTTP/1.1 connection in the request-cost kit](https://github.com/corten-run/corten/issues/2724))

- Saved, sealed benchmark archives have up to three hours for approved local replay.
  See [#2630 Mixed Production r173 verifies after the sealed archive replay deadline](https://github.com/corten-run/corten/issues/2630).

- [#2619 Retire the sealed failed r175 Fullstack Browser host without qualifying it](https://github.com/corten-run/corten/issues/2619).
  The benchmark controller can take a separate, exact approval for retirement;
  continuation still requires confirmed absence, and the failed round stays unqualified.

- Fullstack Browser binds same-document Turbo HTML reads to their original document without changing their transport.
  See [#1309 Benchmark parity: Rails + Hotwire in approved workload groups](https://github.com/corten-run/corten/issues/1309).

- Fullstack Browser evidence now distinguishes the alert form's public locale and item fields from private hidden values. [Why](https://github.com/corten-run/corten/issues/2620).

- Rails Marketplace keeps native Turbo navigation to Home and drops its page-specific stylesheet.
  See [#1309 Benchmark parity: Rails + Hotwire in approved workload groups](https://github.com/corten-run/corten/issues/1309).

- Ranked navigation no longer stores a match depth per entry or ranks aliased groups twice. Its links and current-page marks are unchanged. [#3115 Recover the instructions ranked navigation added to pages with and without a nav](https://github.com/corten-run/corten/issues/3115)

- The Watchlist browser check now covers a whole page reading itself again even when the first client navigation outlasts the write lag. See [#2126 The smoke case for a page that reads itself again in place after a client navigation races the watchlist's 1.5 s write lag](https://github.com/corten-run/corten/issues/2126).

- [Record an absent failed Browser launch](https://github.com/corten-run/corten/blob/14397b31eb9ee5dc4aa4845ba46c93837e6a69a8/bench/workloads/CLOUD.md#record-an-absent-failed-browser-launch) from a preserved pre-timing archive and an exact-ID 404, so continuation can proceed without a DELETE or a qualified result.

- The browser check for a refused field now waits for its message, focus and visible position together. See [#2122 The WebKit smoke case for a refused field below the fold reads the field's position before it is scrolled into view](https://github.com/corten-run/corten/issues/2122).

- Middleware that returns another router's `HEAD` answer keeps the corresponding stream's coding and length, without sending content.
  [#3126 A relayed HEAD of a body Corten does not hold can be coded by the outer router](https://github.com/corten-run/corten/issues/3126)

- Typing in a field no longer keeps its removed screen alive until navigation. Back and forward still restore edits when the same field returns before the page is left. [#2480 Typing in a field keeps its detached screen reachable until main is redrawn](https://github.com/corten-run/corten/issues/2480).

- Release preparation now verifies both sides of a known response change instead of comparing their request costs as if they did the same work. Unexplained missing evidence still blocks the comparison. [#2809 Release Request Cost cannot compare a tag that builds but intentionally answers differently](https://github.com/corten-run/corten/issues/2809)

- Standalone benchmark hosts now close SSH connections whose clients stop responding.
  [Close benchmark launcher SSH sessions](https://github.com/corten-run/corten/pull/3129)

- Request Cost refuses incomplete, duplicate or inexact instruction totals instead of reporting an ambiguous count. [#2862 Refuse incomplete or inexact Callgrind totals in Request Cost](https://github.com/corten-run/corten/issues/2862).

- Request Cost checks the percent-encoded cookie path that Corten now sends and keeps
  older release comparisons exact. [#3075 Percent-encode a cookie path as a browser requests it](https://github.com/corten-run/corten/pull/3075)

- Request Cost reports native Linux syscall counts by name for three kept-connection cases after the verdict, without changing the request-cost budgets. See [#3123 Count syscalls and allocated bytes per request, and measure lock changes with more than one worker](https://github.com/corten-run/corten/issues/3123).

- Scoped Request Cost tooling changes can reuse the exact base's passing Rust release tests while keeping the other checks.
  ([#2820 Request Cost tooling-only pull requests wait for the unchanged Rust release suite](https://github.com/corten-run/corten/issues/2820))

- Request Cost reports requested allocator bytes for GET and POST in a separate diagnostic after the verdict. A missing byte figure cannot change the gated readings or their retries. See [#3123 Count syscalls and allocated bytes per request, and measure lock changes with more than one worker](https://github.com/corten-run/corten/issues/3123).

- Retained navigation can now compare multiple current links without copying the region just because it also contains an app-owned mark.
  [#2924 Recover retained-navigation comparison cost when two links are current](https://github.com/corten-run/corten/issues/2924)

- Retained layout regions now draw changes to app-owned `aria-current` even when labels or similar attributes mention `data-nav`.
  [#2341 A retained page ignores an app-owned aria-current change when an unmarked anchor's label contains data-nav](https://github.com/corten-run/corten/issues/2341)

- After a named benchmark replacement is verified retired, a higher reservation that never launched can be superseded on a different commit. The next approval binds the unchanged manifest. See [Independent Group Continuation](https://github.com/corten-run/corten/blob/14397b31eb9ee5dc4aa4845ba46c93837e6a69a8/bench/workloads/CLOUD.md#independent-group-continuation).

- Host refusals and fresh responses from middleware no longer inherit a matched route's `Allow`
  header. The router's own 405 still lists the supported methods; middleware that edits that
  response may keep, replace or remove the header. See [#2638 Keep a route's Allow header off the host check's refusals](https://github.com/corten-run/corten/issues/2638).

- CI skips benchmark workload fixtures for a small set of test-driver-only pull requests.
  Other checks still run. [#2509 Required browser CI runs the benchmark workload fixtures for unrelated changes](https://github.com/corten-run/corten/issues/2509)

- Under `Policy::hsts`, a route that says `unstaged` now sends `Strict-Transport-Security` on
  every answer the router makes at its path (its handler's, the host check's `421` and `400`,
  `404`, `405`, `501` and a panic's `500`), as staged answers did.
  [#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)

- Typed route queries with up to two name-value pairs no longer allocate storage for the pairs. Values, ordering, and errors are unchanged ([#2169 A route's query is run through the form decoder even when it holds nothing to decode, about 260 instructions a request](https://github.com/corten-run/corten/issues/2169)).

- The example site's machine checks run on Ubuntu 26.04. The deployed machine and its
  compatibility fixtures remain on Ubuntu 24.04 ([#1820 CI and the release build run on Ubuntu 24.04 runners while Ubuntu 26.04 LTS runners are generally available](https://github.com/corten-run/corten/issues/1820)).

- Rebuilding the browser runtime now updates the example site's size claim alongside the README. [#2493 Building the browser runtime updates its README size but leaves two stale copies in the example site](https://github.com/corten-run/corten/issues/2493).

- Small dynamic Brotli answers reuse their encoder's scratch memory on each worker thread instead of allocating it for every answer; the compressed bytes are unchanged ([#3005 Reuse bounded scratch for small Brotli responses](https://github.com/corten-run/corten/pull/3005)).

- The Watchlist browser smoke preserves the original write-failure check or init-script error when cleanup also fails, and closes contexts that open after setup times out. [#2094 Smoke cases outside the Firefox fixes still make and close contexts, routes and init scripts with no bound, so a stuck call hangs the suite with no step named](https://github.com/corten-run/corten/issues/2094)

- A failed slow-part link click or toast dismissal now reports the failing browser step rather than a later page state. [#2257 The without-JavaScript slow-part smoke and the gallery dialog's Dismiss clicks still swallow a click's error and judge only what follows](https://github.com/corten-run/corten/issues/2257).

- Watchlist smoke checks now distinguish a [slow-part read from an earlier page draw](https://github.com/corten-run/corten/issues/2195)
  and a [module request unrelated to the pressed write](https://github.com/corten-run/corten/issues/2196) from the requests they are testing.

- The watchlist browser smoke names a stalled route or init script and closes the case's browser context when setup or the check fails. [#2094 Smoke cases outside the Firefox fixes still make and close contexts, routes and init scripts with no bound, so a stuck call hangs the suite with no step named](https://github.com/corten-run/corten/issues/2094)

- A malformed request header that reaches its end or the head limit now gets the same 400 or 431 whether its bytes arrive together, across reads, or with the previous request's body. A complete HTTP/2 client preface within the head limit now closes silently even across reads. [#2667 Give a malformed head the same 400 or 431 however its bytes are read](https://github.com/corten-run/corten/issues/2667).

- The [request-cost kit](https://github.com/corten-run/corten/blob/main/bench/request-cost/README.md#the-cases) counts a queued batch of HTTP/1.1 replies offered after a read fails with the writer stalled, and checks that all replies arrive in order.
  ([#2724 Count the half-close paths of Corten's own HTTP/1.1 connection in the request-cost kit](https://github.com/corten-run/corten/issues/2724))

- Standalone Fullstack build evidence records the Docker image used by each measured step, and rebuilds reuse the exact image produced by the earlier step. [#1321 Benchmark groups: retain cold, efficiency, build, instruction and browser evidence by capability](https://github.com/corten-run/corten/issues/1321)

- Fullstack Browser gives SvelteKit's proved one-shot router timer one bounded resource reread without extending recorded action timing. [#1311 Benchmark parity: SvelteKit in approved workload groups](https://github.com/corten-run/corten/issues/1311)

- TanStack Start and React Router use a fresh document for the benchmark Home. Fullstack Browser verifies that Marketplace listeners stay with the old document and that Home lands cleanly. [Browser cleanup](https://github.com/corten-run/corten/issues/2524).

- Find comparison tables and functional outcomes at each workload's measured commit in the [benchmark results](https://github.com/corten-run/corten/blob/main/bench/results/README.md).
  ([#1860 Publish benchmark results by workload and measured commit](https://github.com/corten-run/corten/pull/1860))

- A connection keeps one timer for its requests' deadlines from its second request that waits,
  instead of making one a request, which took a lock all threads share twice a request. Deadlines
  fire when they did; a test on tokio's paused clock that leaves a served connection open can see
  the clock move to that timer's time
  ([cancellation](https://github.com/corten-run/corten/blob/main/docs/guide/cancellation.md#cancellation),
  [#2029 Keep one deadline timer for a connection's requests](https://github.com/corten-run/corten/pull/2029)).

- While a connection's kept deadline timer is set, the runtime's driver runs about 190
  instructions more each time it parks, whichever connection is served next: about 4% more CPU
  time a request, measured where it parks once a request, and nothing new for an app with a
  timer of its own. A connection allocates 128 bytes more
  ([cancellation](https://github.com/corten-run/corten/blob/main/docs/guide/cancellation.md#cancellation),
  [#2029 Keep one deadline timer for a connection's requests](https://github.com/corten-run/corten/pull/2029)).

- A `req.nav_of` entry can be current at another address that serves its page, such as an older
  one stored links still carry: `NavTo::page(&Settings).also(&Governance)`, at first render and
  after a client navigation, ranked by the deepest of its addresses that holds the page
  ([#2119 A nav entry cannot be current at an older address that serves the same page](https://github.com/corten-run/corten/issues/2119)).

- A nav link (`req.nav`, `req.nav_of`, an entry's `also`) whose URL is not a path on this site,
  such as `//host/x` from a route implemented by hand, is never current: the runtime no longer
  marks it after a client navigation where the server did not
  ([#2119 A nav entry cannot be current at an older address that serves the same page](https://github.com/corten-run/corten/issues/2119)).

- A nav link whose `href` no browser can parse as a URL, such as `//[` from a route implemented by
  hand, no longer stops the runtime from marking the page's other nav links current, at a full
  load or after a client navigation
  ([#2119 A nav entry cannot be current at an older address that serves the same page](https://github.com/corten-run/corten/issues/2119)).

- `App::own_http1(true)` has Corten's own code read and answer a connection's HTTP/1.1 requests
  that have no body; a body, an upgrade or a `CONNECT` stays hyper's. Off unless set: clients
  that pipeline and read nothing hold more memory with it on
  ([#2133 Answer an HTTP/1.1 connection's requests without a body on Corten's own connection when an app asks (App::own_http1, off unless set)](https://github.com/corten-run/corten/pull/2133)).

- An app that answers to any host (`Policy::any_host()` or `HOSTS=*`) does less work to read a request's `Host` when its name is eight bytes or longer and made only of letters, digits, `-` and `.`, as most names are, and refuses and answers the same requests as before ([#2134 Read an any-host app's Host sixteen bytes at a look](https://github.com/corten-run/corten/pull/2134)).

- A route's query is read in one pass that decodes only a key or a value with a `%` or a `+` in it, so each request with a query does less work, most when nothing in it is escaped, as in a link the app wrote itself; `Params` reads the same parameters as before ([#2176 Read a route's query in one pass, decoding only what is escaped](https://github.com/corten-run/corten/pull/2176)).

- An integer of up to 64 bits that a view renders or a message takes as an argument is written by
  an inlined writer, with up to three digits written without its loop; the page `bench/request-cost`
  counts ran about 10,000 fewer instructions a request ([#2171 An integer a page renders goes through a call to push_u64 that is not inlined, about 6,800 instructions a page request](https://github.com/corten-run/corten/issues/2171)).

- The Hardening benchmark's TLS edge now preserves the browser's host, and the marketplace adapters can check form origins against their configured public HTTPS origin. See [Preserve the public origin across the Hardening TLS edge](https://github.com/corten-run/corten/pull/2178).

- The catalog count (`bench/fullstack/count.mjs`) counts kernel instructions over a load of their own, so no `perf` session counts user and kernel instructions together ([#2151 Two bench hosts on a Xeon Platinum 8358 stopped as a whole within 30 s of the lockup settings, software watchdog and Docker setup, and did not restart](https://github.com/corten-run/corten/issues/2151)).

- The catalog count keeps a load's counts only when `perf` answered each command once, counted from before the load started until after it ended, and counted on every CPU it was given; a round stops at a count whose `perf` it could not see end ([#2183 The catalog count reads a perf that ended before its load did as one that counted the whole load](https://github.com/corten-run/corten/issues/2183)).

- A catalog round stops on a host where a call or `perf` may still run (a call left running, a count stopped, killed, unstarted or holding its output, a restart in its boot or after a cut progress line), and keeps no count with uneven failures, coverage not exactly 100% or a stray acknowledgment ([#2183 The catalog count reads a perf that ended before its load did as one that counted the whole load](https://github.com/corten-run/corten/issues/2183)).

- The request-cost idle tests read a status the stand-in writes and assert exact resident memory readings, so a run that reads memory once fails them; the README names the two runs checked less ([#2184 Read the idle tests' resident memory from a status the stand-in writes, and assert each reading](https://github.com/corten-run/corten/pull/2184)).

- A request sent without a body makes one allocation fewer: its body, which has ended when it arrives, is no longer wrapped and boxed. No gain in cycles is shown. [#2185 Hand on a request's body that has already ended without wrapping and boxing it](https://github.com/corten-run/corten/pull/2185).

- An answer from a page route that brings only its type (text, JSON, an image and the like) is
  tagged without a search of its header lines on a request that can be tagged, with the same
  `ETag`; a document under the default policy and a `req.page` page are searched as before
  ([#2194 Tag an answer given its scope's lines in one pass without searching its lines](https://github.com/corten-run/corten/pull/2194)).

- `corten_cluster::begin` refuses an idempotency key a write to another feed used, with the new
  `IdempotencyKeyReused` (answer it with a 422), instead of replaying that feed's write.
  ([#2218 corten_cluster::begin looks up an idempotency key without its feed, so a key already used on one feed answers a write to another feed as a replay and nothing is written](https://github.com/corten-run/corten/issues/2218))

- With `App::own_http1(true)`, the connection does less work to read common browser header
  names, without changing which names an app receives.
  [#2233 Take the header names a browser usually sends by their bytes on Corten's own HTTP/1.1 connection](https://github.com/corten-run/corten/pull/2233).

- The request-cost kit covers eight `App::own_http1` cases, including a bodiless request after handoff, and three idle workloads. It verifies the probe applied the switch before accepting a reading; app behavior is unchanged ([#2253 The request-cost kit has no case with App::own_http1 on, so no change to Corten's own HTTP/1.1 connection can be counted](https://github.com/corten-run/corten/issues/2253)).

- Keep a form's working submit button drawn with scripts on: `@media (scripting: enabled)` stays
  true when a module fails to load. The scripts guide now says so, and seller-desk's Filter button
  stays drawn.
  ([#2243 Teach authors not to hide a working form action just because scripting is enabled](https://github.com/corten-run/corten/issues/2243),
  [#2242 Keep seller-desk's Filter button usable when the inventory grid module fails to load](https://github.com/corten-run/corten/issues/2242))

- The benchmark suite selects Proa for catalog pages and ntex for JSON. An optional JSON diagnostic compares compression and HTTP connection reuse without adding another scheduled workload
  ([#2249 Benchmark: compare identity and matched-codec compression on dynamic JSON](https://github.com/corten-run/corten/issues/2249)).

- Benchmark collection can finish an interrupted drain-proof withdrawal when its saved stage proves the exact DELETE was never sent, then retire on a fresh proof. [#2231 A torn drain-proof withdrawal strands its unsent DELETE intent until an operator clears it](https://github.com/corten-run/corten/issues/2231)

- Deck Builder keeps Filter and Save visible without its module and preserves dirty counts
  and focus on late startup. Autosave waits for all counts and sends focused edits too. It refuses keys
  already saved natively and keeps the existing save-note binding for open tabs.
  ([#2258 Keep deck-builder's Filter and Save buttons drawn when its module fails to load](https://github.com/corten-run/corten/issues/2258))

- The forms guides, starter app and examples keep live regions on the page and patch only the message inside, so status updates can be announced.
  [#2230 The forms guide's status line replaces its whole role=status element in a patch, which the UI guide says is not reliably announced](https://github.com/corten-run/corten/issues/2230).

- Retry a timed-out replay of a saved sealed benchmark archive from its original measured commit without rerunning the benchmark. Regular collection keeps its deadline. This extends [#2139 Let verified benchmark cleanup finish replay after confirmed host deletion](https://github.com/corten-run/corten/pull/2139).

- A request no longer repeats three small pieces of work: reading its `Accept` line, setting a page's `Vary`, and writing the shell key in hex; every answer is the same ([#2175 Five small pieces of work a request repeats or does for nothing: the Accept scan, Accept-Language for the built-in error page, Accept-Encoding weights, a page's Vary, the shell key's hex](https://github.com/corten-run/corten/issues/2175)).

- With `App::own_http1(true)`, request bodies are now read by Corten's own connection too. A head
  with both a `Content-Length` and a `Transfer-Encoding` is refused with 400, and a bare LF among
  trailers fails the body, where hyper reads on; a connection handed to hyper keeps its rules
  ([#2277](https://github.com/corten-run/corten/pull/2277)).

- Read `link.is_current()` alongside its item in `req.nav_of(...).links()` to label a breadcrumb from the same decision that marks the link. [#2137 NavLinks does not say which entry it marked current, so a trail or phone bar re-derives the rule](https://github.com/corten-run/corten/issues/2137)

- Checking short `Cache-Control` directives on a `Public` response takes fewer instructions.
  The response headers and caching rules are unchanged.
  ([#1825 A Public page costs 3,300 instructions more than the same page for one visitor, before anything is kept](https://github.com/corten-run/corten/issues/1825))

- Corten does less work to generate `ETag` validators for buffered responses without changing the validators or responses.
  [#2174 A body held whole is taken out of its box and boxed again to hash it for a validator and to compress it, one allocation a request each](https://github.com/corten-run/corten/issues/2174)

- A page's `req.screen` answers a mixed-case `Accept: Application/JSON` with the same JSON as the lowercase spelling
  ([#2312 A page route answers Accept: Application/JSON with HTML: Mode::said compares the media type case-sensitively, while corten::testing and the JSON body check ignore case](https://github.com/corten-run/corten/issues/2312)).

- The README shows how to update just a greeting with `req.patch_or`; Getting Started shows how to return the same form with `req.page`
  ([#2331 Show a targeted patch in the README and a page-only form in Getting Started](https://github.com/corten-run/corten/pull/2331)).

- Placement plans can check the answers to the same POST body or HTTP/1.1 batch that wrk sends.
  Opaque wrk scripts no longer qualify for answer parity.
  ([#2328 The placement kit compares a workload's answers with one GET, so a POST or pipelined workload's own answers are held only to wrk's failure count](https://github.com/corten-run/corten/issues/2328))

- The Next.js benchmark app now serves missing Marketplace items through its native Marketplace route, so the Browser benchmark can verify the 404 and the return to a valid item. [Fullstack Browser rejects the Next.js 404 route announcer shadow root](https://github.com/corten-run/corten/issues/2351).

- Benchmark operators now see when the command budget expired before its first provider request, rather than a generic provider error. [#1710 The cloud provider engine reports provider-command, not deadline, when an action's budget runs out before its request starts](https://github.com/corten-run/corten/issues/1710).

- Contributors can run the benchmark scope tests from a worktree that shares its dependency installs with another checkout. [#2368 Trace linked dependency installs under the checkout in the benchmark scope test](https://github.com/corten-run/corten/pull/2368).

- The deployment guide now covers only deploying an app; benchmark host instructions live in the operator runbook.
  [#1939 The deploy guide ends with 40 lines on running Corten's benchmark hosts, which is no app's deployment](https://github.com/corten-run/corten/issues/1939)

- A change to a known cloud controller test keeps the controller checks and Corten parity without scheduling unrelated Catalog app builds. [#2371 Cloud controller test changes still schedule 19 unrelated Catalog parity builds](https://github.com/corten-run/corten/issues/2371).

- Contributors can use a current hosted run for the checks it covered. A maintainer can accept
  a measured cost confined to an exceptional request path to restore correct or private behavior.
  [#2375 Count hosted checks once and allow an explicit exceptional-path correctness cost](https://github.com/corten-run/corten/pull/2375).

- The patch release guide now links to the framework package, `corten-run`, when checking which version to patch. [#2376 The patch release guide checks the unrelated corten crate for the newest published version](https://github.com/corten-run/corten/issues/2376).

- `App::own_http1(true)` keeps HTTP/1.0 connections, without chunks or trailers, and refuses an
  HTTP/1.0 answer sending disagreeing lengths or a length beside `Transfer-Encoding`. A
  final `1xx` becomes an empty `500`, a `101` closing without awaiting an upload; a `2xx` or `101`
  to `CONNECT` becomes `501`. Switched off, hyper serves every connection
  ([#2380 Keep HTTP/1.0 keep-alive on Corten's own connection](https://github.com/corten-run/corten/pull/2380)).

- With `App::own_http1(true)`, a reply whose `Content-Length` is not the exact size of the body it sends is
  refused and its connection closed, where hyper writes the header as given; a `204` is sent without
  `Content-Length` ([#2380 Keep HTTP/1.0 keep-alive on Corten's own connection](https://github.com/corten-run/corten/pull/2380)).

- Benchmark guides can grow without tripping the size check for benchmark output.
  [#2378 main fails npm run check since 3b4afd3ed: bench/workloads/CLOUD.md is 175 bytes over the 256 KiB size limit, so the required browser check fails on any pull request that merges main](https://github.com/corten-run/corten/issues/2378)

- Editing the benchmark workload overview no longer builds unrelated Catalog apps.
  [#2384 Editing the workload overview selects all 20 Catalog parity builds](https://github.com/corten-run/corten/issues/2384)

- With `App::own_http1(true)`, the next request waits for a flush after at most 16 answers, even when handlers wait or writes are partial.
  See [#2360 Corten's own HTTP/1.1 connection runs up to 219 handlers ahead of a client that reads nothing, and holds more memory under a pipelining flood: bound it by a count of requests before the switch can be the default](https://github.com/corten-run/corten/issues/2360).

-   Raise Mixed Production's cycle cap for two-minute windows and pack large timing receipts without changing their contents. [#2381 Mixed Production r128 fixture windows exhaust 16 cycles before the two-minute target](https://github.com/corten-run/corten/issues/2381)

- With `App::own_http1(true)`, Corten does less work to parse a request head that arrives in pieces. It accepts the same requests and applies the same limits. [#2333 Corten's own HTTP/1.1 connection searches a head that arrives in pieces one byte at a time](https://github.com/corten-run/corten/issues/2333).

- Editing the Catalog guide still checks benchmark evidence without rebuilding unrelated apps.
  [#2392 Editing only the Catalog guide schedules 19 unrelated adapter parity jobs](https://github.com/corten-run/corten/issues/2392)

- [#2394 Switch protocols on Corten's own HTTP/1.1 connection (App::own_http1)](https://github.com/corten-run/corten/pull/2394) enables switches and answers 501 to a `CONNECT` tunnel; leave it off for raw hyper upgrades and tunnels.
  Both connections refuse malformed `Upgrade` offers with 400, check WebSocket handshakes strictly and start a switch's work only for its final 101, which hyper may not send after a body it could not drain. See the [app guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#websockets-and-relays).

- [#2394 Switch protocols on Corten's own HTTP/1.1 connection (App::own_http1)](https://github.com/corten-run/corten/pull/2394): a WebSocket 101 whose `Sec-WebSocket-Protocol` is not one value the client offered, in its case, is now an empty 500 that closes; before, the 101 was sent and the client then failed it. A `Connection: upgrade` a layer adds no longer makes a request switch on hyper's connection. See the [app guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#websockets-and-relays).

- [#2394 Switch protocols on Corten's own HTTP/1.1 connection (App::own_http1)](https://github.com/corten-run/corten/pull/2394): a WebSocket 101 whose subprotocol a layer replaced, removed or added after the route chose it is now an empty 500 that closes, on either connection. On hyper's connection a switch's 101 no longer carries a body, `Content-Length` or `Transfer-Encoding` a layer gave it.

- The guide shows where to start a whole-request trace and where to name its matched route.
  [#1288 tower's Layer and Service are in Corten's public surface (App::layer, Router as a Service), though no app in the repository uses them and Choice 25 says the shape does not fit](https://github.com/corten-run/corten/issues/1288).

- Benchmark operators can run another monitored group while preserving a terminal group's exact allocation and unacknowledged archive download for review. [Recoverable Live r129 collection issue](https://github.com/corten-run/corten/issues/2383).

- Without JavaScript, seller-desk keeps a refused price and its error in the inventory row so the seller can correct it.
  [#2403 seller-desk's price cell redirects a refused price to the grid without JavaScript, so the error and the typed price are dropped and the seller is not told it failed](https://github.com/corten-run/corten/issues/2403)

- Compression honors a bare `no-transform` in any letter case or on a later `Cache-Control` line.
  A quoted mention or `no-transform=off` no longer disables compression. Narrowing an
  answer to private or no-store keeps its compression opt-out.
  [#2408 Compression misses a no-transform directive on a second Cache-Control line or in uppercase, and treats quoted text as the directive](https://github.com/corten-run/corten/issues/2408).

- Monitored benchmark runs give the final SSH drain proof up to 30 seconds after timing ends; a missing proof still prevents qualification. [Terminal drain deadline](https://github.com/corten-run/corten/issues/2417).

- A monitored benchmark can retry after its named replacement fails native validation and is verified retired. The original retained download is left untouched. [Retained archive download](https://github.com/corten-run/corten/issues/2383).

- When compression adds `accept-encoding` to a lone, non-sensitive lowercase `Vary: cookie`
  line, it sends both cache keys on one line instead of two.
  [#2426 Send cookie and compression cache keys on one Vary line](https://github.com/corten-run/corten/pull/2426)

- ASP.NET benchmark JSON routes do not follow upstream redirects or resend a record
  GET the upstream received before disconnecting.
  [JSON API benchmark guide](https://github.com/corten-run/corten/blob/main/bench/json-api/README.md).

- Fullstack Browser leaves collected listener targets out of its live resource details, without changing its cleanup counts. See [#2650 Keep collected Browser listener targets out of live resource details](https://github.com/corten-run/corten/issues/2650).

- Benchmark continuation can account for an abandoned terminal download after an operator removes its exact host, without changing the old evidence or qualifying the attempt. [#2383 Recoverable Live r129 cannot resume collection after an unacknowledged archive download](https://github.com/corten-run/corten/issues/2383)

- A benchmark can retry after an operator confirms the original host is gone and reviews its pre-campaign failure, without reopening that archive or removing its locks. [#2963 JSON API r197 exits before publishing its first campaign state](https://github.com/corten-run/corten/issues/2963)

- Corten writes common HTTP/1 response header names and separators in one copy. The values your app sends and the bytes clients receive are unchanged.
  See [#3004 Write common HTTP/1 response field names and separators together](https://github.com/corten-run/corten/pull/3004).

- Each app, area and API uses less memory for its compiled response headers. Answers keep the same security and cache headers, including repeated fields in their original order.
  See [#3006 Keep each scope's compiled response lines in wire order](https://github.com/corten-run/corten/pull/3006).

- Each ordinary request does a little less work to dispatch its handler under the app's deadline; deadlines, timeouts and cancellation behave as before ([#3008 Poll ordinary dispatch and its deadline in one future](https://github.com/corten-run/corten/pull/3008)).

- An eligible buffered private API answer served by Corten's own HTTP/1 connection writes its scope's security headers from bytes compiled at startup; the headers clients receive are unchanged, and outer Tower layers and public routers still see every header ([#3013 Write compiled security fields directly for private buffered API answers](https://github.com/corten-run/corten/pull/3013)).

- Let [an independently retired failed benchmark](https://github.com/corten-run/corten/issues/3031) admit a fresh attempt without reopening its archived results at launch.

- Dynamic Brotli answers up to 16 KiB finish in one encoder call, with fewer allocations ([#3055 Finish small Brotli bodies in a single encoder call](https://github.com/corten-run/corten/pull/3055)). The compressed bytes and [encoding preferences](https://github.com/corten-run/corten/blob/main/docs/guide/deploy.md#response-compression) are unchanged.

- [Let stopped Browser containers finish removal outside the census lock](https://github.com/corten-run/corten/pull/3066), so ordinary cleanup does not interrupt sampling.

- The standalone remote benchmark launcher now checks for late droplet creates, retries cleanup by exact ID,
  and uses the full Client Heavy comparison profile. [#3073 Run a benchmark group on a throwaway droplet with its own runner](https://github.com/corten-run/corten/pull/3073)

- Measure JSON API and Mixed Production from a clean commit without a separate audit bundle. Functional, timing and resource evidence still determine whether results can be compared ([#3077 Measure JSON API and Mixed Production without per-commit audit receipts](https://github.com/corten-run/corten/pull/3077)).

- Idle live feed subscriptions release their readers on a clean HTTP/1 close after flushing
  queued output. Other event streams keep the ordinary HTTP/1 half-close behavior. [#3078 Release idle server-sent event streams on HTTP/1 disconnect](https://github.com/corten-run/corten/pull/3078)

- Give HTTP-source Marketplace benchmark containers more outbound TCP ports and enable
  TIME_WAIT reuse so short-lived upstream connections do not exhaust the default range.
  See [Outbound sockets for the HTTP source](https://github.com/corten-run/corten/blob/main/bench/marketplace/nightly.md#outbound-sockets-for-the-http-source).

- Eligible buffered JSON and text API reads can use the planned HTTP/1.1 path for ordinary curl requests, including through the deploy guide's nginx configuration, without changing the app or its replies.
  [#3138 Let planned text and JSON reads serve ordinary client requests](https://github.com/corten-run/corten/pull/3138).

## Release archive

- [0.3.2](CHANGELOG.0.3.2.md)
- [0.3.1](CHANGELOG.0.3.1.md)
- [0.3.0](CHANGELOG.0.3.0.md)
- [0.2.0](CHANGELOG.0.2.0.md)
- [0.1.0](CHANGELOG.0.1.0.md)
