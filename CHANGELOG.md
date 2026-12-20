# Changelog

Notable changes to Corten. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Corten is pre-1.0, so any minor version may change the API.

## Unreleased

Pending entries are in [changelog.d/](changelog.d/).

## 0.6.0 (2026-12-20)

0.6.0 gives a page that uses only handlers a smaller runtime, serves scripts by URL with no
import map, lets an MCP tool find its caller through the app's `Identify`, and gives `per_core()`
workers a listening socket each from 32 workers and a timer of their own. Corten's HTTP/1.1
connection takes fewer instructions for reads, planned API calls and connection turnover, with
the same answers. The six breaking notes come first, and each says what to change.

- **Breaking:** An MCP tool takes `Caller<T>`, not `Tools::auth`
  ([App guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#json-only-routes)):
  `Tools::auth`, `Auth<A>` and `ToolError::Unauthorized` are removed. Move the closure's check
  into an `Identify` for the caller type that reads the request's token (`caller::bearer`), not a
  session cookie, take `Caller<T>` as each tool's first argument, and route the endpoint with
  `tools.route::<S>().with_state(state)`. A caller endpoint checks every message first, so
  `initialize` and `tools/list` without credentials are a 401; a token check that answered
  `ToolError::Invalid` (400) is now its `Refused` 401; without `Tools::authorization` a 403, 429
  or 503 is that status, not `isError`
  ([Choice 93](https://github.com/corten-run/corten/blob/main/docs/design.md#choice-tool-caller)).
  [#692 An MCP tool is a second handler next to its route, with its own auth closure instead of Identify, so each action is written once per surface and drifts](https://github.com/corten-run/corten/issues/692)

- **Breaking:** Pages have no import map, and the CSP's `script-src` loses its hash: each script
  Corten serves names `corten` and its modules by URL. A test or console probe that runs code in
  the page imports the runtime by its URL, the `src` of the page's `corten.js` module script
  ([Scripts](https://github.com/corten-run/corten/blob/main/docs/guide/scripts.md#testing-scripts)).
  ([#3364 Serve scripts linked to Corten's modules by URL, with no import map](https://github.com/corten-run/corten/pull/3364))

- **Breaking:** Script Corten does not serve (inline, or a handler's answer) imports the runtime
  by `corten::runtime_path()`, and `corten/keys` or `corten/read`, which have no public URL,
  through a served script. An app building its own files links them with `corten::script::link`
  and the now public `corten::script::served`.
  ([#3364 Serve scripts linked to Corten's modules by URL, with no import map](https://github.com/corten-run/corten/pull/3364))

- **Breaking:** A static file under `corten-handlers/` is a startup error: Corten serves its handlers-only runtime's modules there, so move or rename such a file. A page that says `<Corten handlers />` loads that smaller runtime, with handlers, `keep()` and views alone (4.3 KB Brotli, not 16.2 KB); its links and forms work as plain HTML, and one needing more gets the whole runtime ([Scripts](https://github.com/corten-run/corten/blob/main/docs/guide/scripts.md#pages-that-use-only-handlers)). `<Corten />` loads the whole runtime as before.

- **Breaking:** With 32 or more workers, `per_core()` gives each worker a listening socket of its own (`SO_REUSEPORT`); at shutdown it answers the connections waiting there instead of leaving them for a supervisor. To keep them in a supplied listener for a supervisor, call `per_core_sockets(false)`; `per_core_sockets(bool)` chooses at any number of workers.
  [#2835 Corten serves HttpArena's baseline at 72% of hyper's rate and limited-conn at 62%, at about 1.6 times its CPU a request](https://github.com/corten-run/corten/issues/2835)

- **Breaking:** `FromRequestParts` no longer has the hidden `__from_planned_url` method, which
  Corten stopped calling: a planned write reads its URL readers from the route it matched, as a
  planned read does. An extractor that defined it removes that method.
  [#3444 Give a planned answer its route and bytes without boxes](https://github.com/corten-run/corten/pull/3444)

- `Policy::without_security_headers()` sends none of the security headers, and
  `Policy::without_default_cache_control()` no `private, no-cache` on an answer that says nothing
  of caching and is no visitor's, for an app no browser loads as a page. The defaults are unchanged.
  [App settings](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#caching),
  [#3363](https://github.com/corten-run/corten/pull/3363)

- Fullstack Browser no-JavaScript cases now ignore browser CSP blocks for script resources while still checking other request failures and HTTP errors.

- Corten's HTTP/1.1 connection reads each request's head where it built it and moves only its
  parts into the request, instead of moving the whole head first, so a request costs a few
  instructions less. Every request is answered as before.
  [#3509 Read a request's head where it was built](https://github.com/corten-run/corten/pull/3509)

- An app that names its hosts reads a `Host` of `127.0.0.1` as one word, as it reads
  `localhost`, and any other IPv4 address a part at a time rather than through the standard
  library's parser, with every host given the verdict it had before.
  [#3508 Read an IPv4 Host a part at a time, and 127.0.0.1 as one word](https://github.com/corten-run/corten/pull/3508)

- An app that names its hosts reads a `Host` of `localhost` as one word rather than a byte at a
  time, with every host given the verdict it had before.
  [#3504 Read localhost a word at a time in the host check](https://github.com/corten-run/corten/pull/3504)

- Ordinary page responses now put their `Vary` names on one line where possible. Read the
  comma-separated names across all lines, not one name per line.
  [#3401 Under http 1.6.0 a page answer allocates once more, and range, switch and JSON answers cost up to 1.3% more instructions](https://github.com/corten-run/corten/issues/3401)

- Fullstack JavaScript builds now use eligible Astro 7.5.2, `@astrojs/node` 11.2.1, Vite
  8.4.4, SvelteKit 3.5.3, `isbot` 5.2.6 and `@types/react` 19.3.4 pins; React Router 8.5.5
  waits for the three-day period. [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Future Fullstack and Live Laravel builds use `laravel/framework` 13.48.0; earlier results keep their measured inputs.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Future Fullstack and Live Rails builds use `debug` 1.12.0; earlier results keep their measured inputs.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Refresh the React Router benchmark app to 8.5.5 for future builds; earlier results keep their measured inputs. [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Future Fullstack benchmark builds use Svelte 5.61.0 in SvelteKit and ntex 4.12.4 with Hyper 1.13.1 in the Rust JSON adapter. Earlier results keep their measured inputs.
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- New benchmark builds use Phoenix LiveView 1.2.18 with Phoenix 1.8.19 and
  FastAPI 0.168.1; earlier results keep their recorded dependencies. See
  [#1384 bench/fullstack's apps are a patch or minor behind their frameworks' current releases, and its Corten apps use reqwest 0.12 while axum + Maud uses 0.13](https://github.com/corten-run/corten/issues/1384)

- Corten now checks strings of 128 bytes or more for HTML and JSON escapes sixteen bytes at a time instead of eight. The output is unchanged.
  [#1809 Text is tested for a byte to escape eight bytes at a time: sixteen at a time, as two word tests joined, takes 5 to 20% fewer instructions a request for the catalog page and its JSON](https://github.com/corten-run/corten/issues/1809)

- Derived `ToJson` responses now check short strings for escapes and copy unescaped strings at the field, without a separate call. The JSON bytes are unchanged.
  [#1974 A JSON answer writes each number by a call of 49 instructions and tests each string by a call of 66: the writer is 52% of the 54,400 instructions a marketplace record takes, on the row where Corten leads by least](https://github.com/corten-run/corten/issues/1974)

- The Client Heavy benchmark now builds Svelte 5.61.0. See [#2092 bench/browser builds the Solid 2 candidate on solid-js and @solidjs/web 2.0.3 and @solidjs/compiler 2.0.2 while 2.0.4 and 2.0.3 are out, and holds @babel/core 7 for the Solid 1 build with no open issue](https://github.com/corten-run/corten/issues/2092).

- Refresh the Client Heavy browser install to Svelte `5.61.1` after its three-day publish wait. [#2092 bench/browser builds the Solid 2 candidate on solid-js and @solidjs/web 2.0.3 and @solidjs/compiler 2.0.2 while 2.0.4 and 2.0.3 are out, and holds @babel/core 7 for the Solid 1 build with no open issue](https://github.com/corten-run/corten/issues/2092)

- Watchlist argument, module retry, history, navigation, upload and failed Alerts read smokes name stalled steps and wait for cleanup before passing. History also waits for the Alerts form before reading it. [#2094 Smoke cases outside the Firefox fixes still make and close contexts, routes and init scripts with no bound, so a stuck call hangs the suite with no step named](https://github.com/corten-run/corten/issues/2094)

- Corten's locked builds now use rustls 0.23.49, which `corten-cluster` reaches through async-nats for TLS connections to NATS. The minimum versions your app can use have not changed.
  [#2554 Cargo.lock and ten benchmark locks still build hyper 1.12.0, zstd 1.5.7 and 13 other crates past the 3-day publish age: #2017 closed with only the pin-project refresh](https://github.com/corten-run/corten/issues/2554)

- Compatible lock refreshes update Corten's workspace and matching benchmark builds to current `autocfg`, `httpdate` and tracing releases.
  [#2554 Cargo.lock and ten benchmark locks still build hyper 1.12.0, zstd 1.5.7 and 13 other crates past the 3-day publish age: #2017 closed with only the pin-project refresh](https://github.com/corten-run/corten/issues/2554)

- The design notes now say why `App::per_core()` answers open connections later than the
  default runtime while a TCP-only burst is accepted on a socket they share: 16 workers wait in
  `accept4` on one queue. With the listen depth Corten asks for, `per_core()` was not slower.
  [#3147 A burst of new connections stalls in-flight requests on per_core() workers for 44 to 88 ms](https://github.com/corten-run/corten/issues/3147)

- An app starts about 0.8 ms sooner: Corten hashes its executable for the layout key with XXH64 instead of SipHash, in larger reads, about 2.4 times as fast on an 8 MB binary.
  [#3370 Hashing the executable for the retained-layout key adds 1.2 ms to every process start (+13.7% on Marketplace's cold start)](https://github.com/corten-run/corten/issues/3370).

- Linux apps start faster: Corten keys the retained layout on the executable's GNU build ID
  instead of reading the whole file. An app that fixes the ID (`--build-id=0x...`) or edits
  the binary after linking no longer reloads open pages on a Rust-only release.
  [#3370 Hashing the executable for the retained-layout key adds 1.2 ms to every process start (+13.7% on Marketplace's cold start)](https://github.com/corten-run/corten/issues/3370)

- `corten build --profile-from` tries another port once if the app exits before it listens.
  Both starts show their output. The command runs at most once, and `--port` disables the retry.
  [#3373 corten build --profile-from frees the port it picked before the copy binds it, so a race fails the build (and the CLI tests)](https://github.com/corten-run/corten/issues/3373)

- Both Phoenix benchmark apps take Phoenix LiveView 1.2.17 for three published security fixes. Earlier results keep their measured inputs.
  [#3383 Both Phoenix benchmark apps lock phoenix_live_view 1.2.16 while 1.2.17 fixes three CVEs published 2026-12-15 and 2026-12-16](https://github.com/corten-run/corten/issues/3383)

- `corten-cluster` takes only the async-nats features it uses. Declare async-nats as the live data guide shows to keep NKeys, WebSockets and the rest out of your build.
  [#3384 corten-cluster takes async-nats's default features, so every cluster app builds nkeys, curve25519-dalek 4.1.3 (RUSTSEC-2026-0620), tokio-websockets and a second syn it never uses](https://github.com/corten-run/corten/issues/3384)

- A CSP source outside visible ASCII, such as `https://bücher.example`, now stops the app at startup with a message naming it and asking for punycode (`xn--bcher-kva.example`). Before, browsers ignored that source, or with `http` 1.6 the policy panicked without naming it.
  [#3399 A non-ASCII CSP source passes security::checked and then panics with a misleading message under http 1.6.0](https://github.com/corten-run/corten/issues/3399)

- Back and forward now return keyboard focus to the link you followed in `<main>`, once,
  without moving the restored scroll position. If the link there leads elsewhere, or focus
  moved meanwhile, the runtime leaves focus alone.
  [#3408 Back restores scroll but loses keyboard focus on the link that opened an item](https://github.com/corten-run/corten/issues/3408)

- The Next.js benchmark app takes Next.js 16.5.2 for its eight security fixes, and @types/react 19.3.4. Earlier results keep their measured inputs.
  [#3412 The Next.js benchmark app pins next 16.5.1, missing the 16.5.2 security release that fixes five high and three moderate advisories](https://github.com/corten-run/corten/issues/3412)

- The example Site deployment now uses Ubuntu 26.04 for its droplet, build container and machine checks; existing deployed machines and benchmark guests are unchanged. [#3413 The Site droplet and the remote benchmark guests are created from Ubuntu 24.04 while DigitalOcean offers Ubuntu 26.04 LTS](https://github.com/corten-run/corten/issues/3413)

- The example Site deployment's droplet is now `s-1vcpu-1gb-intel` in `sfo3`, since DigitalOcean no longer offers the 512 MB size there. [#3413 The Site droplet and the remote benchmark guests are created from Ubuntu 24.04 while DigitalOcean offers Ubuntu 26.04 LTS](https://github.com/corten-run/corten/issues/3413)

- `App::compressed_streams(bytes)` sets how much memory the coders of compressed streams may hold
  at once, 256 MiB unless set.
  [#3436 The compressed-stream budget is a fixed 256 MiB with no App setting, so a 128 MiB app runs out of memory before the budget refuses a gzip stream, and the live examples strip Accept-Encoding from streams to stay inside it](https://github.com/corten-run/corten/issues/3436)

- `MenuButton` and `ComboBox` now use the opener as the popup's implicit anchor. App authors
  styling against `--<id>` anchor names should switch to the implicit anchor.
  [#3437 MenuButton and ComboBox write a named anchor-name and position-anchor from script, while Tooltip and Popover use the implicit anchor popovertarget and showPopover({ source }) give: two ways to anchor a popup](https://github.com/corten-run/corten/issues/3437)

- The example site's machine workflow uses OpenTofu 1.13.12, a security patch release, for configuration checks and deploys, with the same provider lock. See [#3439 The Site machine workflow installs OpenTofu 1.13.11 while 1.13.12 fixes a module-installation file disclosure advisory and three CVEs](https://github.com/corten-run/corten/issues/3439).

- `corten new` now has a documented production app layout, including the API-only path and the boundaries Corten leaves to the app ([#3475 Define Corten's canonical production app architecture and make it the corten new path](https://github.com/corten-run/corten/issues/3475)).

- The docs now say what Corten owns and what each app owns for identity, persistence, background
  jobs, MCP tools, native clients and notifications, and record that background jobs stay the
  app's rather than a Corten companion crate
  ([design Choice 89](https://github.com/corten-run/corten/blob/main/docs/design.md#choice-background-work-app)).
  See [Choose and document the core versus companion boundary for app integrations](https://github.com/corten-run/corten/issues/3476)
  and [Clarify Corten's framework promise, target apps and non-goals](https://github.com/corten-run/corten/issues/3477).

- Added a [data integration recipe](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#data) for app-owned database reads, writes, cancellation, live data and tests, resolving [#3479 Publish persistence integration recipes before choosing an ORM](https://github.com/corten-run/corten/issues/3479).

- A middleware gives the request a typed value with `signal.provide(value)`, and any `Req` for it,
  the error page's too, reads it with `req.provided::<T>()` (a color mode for `<html data-theme>`).
  Reading it makes the answer private, a `Public` one too.
  [#3481 A document component cannot draw the html element from a value read for the request (a color-mode cookie), so apps scope it through a tokio task-local](https://github.com/corten-run/corten/issues/3481)

- After a `data-patch` write, the runtime's next read of each page asks the server, so the writer is not shown a `Public` page kept from before it. The guide now explains Back to a `Public` page from the browser's cache, as browsers already did.
  [Back and forward](https://github.com/corten-run/corten/blob/main/docs/guide/requests-and-forms.md#request-modes),
  [#3484 Back and forward always wait on a full server read, so a public page left a moment ago cannot be shown at once and read again](https://github.com/corten-run/corten/issues/3484)

- The first value a request keeps on its `Signal` stays inline, so a route's one caller lookup avoids the lookup-list allocation. [Keep a request's first caller lookup cell on its Signal, so reading one Caller type makes one allocation fewer](https://github.com/corten-run/corten/issues/3500)

- `Json` answers, JSON screens (which now record it too) and `json::to_vec` size their buffer from what the type wrote before on the same worker thread. One large answer leaves the next at no more than 64 KiB, or what the answer before needed if more; only after two large answers in a row does it start at theirs.
  [#3428 Keep each JSON type's size per worker thread, not in one shared atomic](https://github.com/corten-run/corten/pull/3428)

- A `serde_json::Value` or `Map` answered as `Json` sizes its buffer from what values of its kind wrote before on the same thread, as a derived type does but never starting past 64 KiB, instead of starting at 128 bytes and growing.
  [#3429 Size a serde_json value's JSON buffer as a derived type's](https://github.com/corten-run/corten/pull/3429)

- A deploy that changes the runtime changes its URL, so a page left open that imports a script late
  loads the new runtime beside its own. That one adds no listener and hands its calls to the page's
  runtime; beside one from before this release, a call asks for a reload. A navigation loads the
  page whole ([App](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#static-files)).
  ([#3364 Serve scripts linked to Corten's modules by URL, with no import map](https://github.com/corten-run/corten/pull/3364))

- A read can name the stages it goes without, `#[route("/api/figure", get = figure, without(allowed_origins, compression))]`: `deadline`, `error_pages`, `compression` and `allowed_origins`, each checked against its handler when the crate compiles ([#3343 Let a read name the stages it goes without: without(..)](https://github.com/corten-run/corten/pull/3343), [the app guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#a-route-without-some-stages)).

- Corten's accept loops now poll their wait for shutdown only when it wakes, not at each
  connection they accept, so each new connection takes fewer instructions. Shutdown behaves as
  before.
  [#3461 Wait for shutdown once in each accept loop, and poll it only when it wakes](https://github.com/corten-run/corten/pull/3461)

- A planned API read or write on Corten's HTTP/1.1 connection no longer looks up `Host` a second
  time, reads no `Accept-Encoding` offer when the head offered no coding, and skips the same-origin
  check's `Origin` and `Sec-Fetch-Site` lookups for a write that sent neither. Answers are unchanged.
  [#3411 Skip header lookups the head's note already answers on the planned path](https://github.com/corten-run/corten/pull/3411)

- Corten's HTTP/1.1 connections reuse a closed connection's list of header places, so one that
  closes after a request allocates one less buffer. Short answer lengths skip a copy call.
  [#3465 Keep a closed connection's list of lines for the thread's next, and write a short length without a copy](https://github.com/corten-run/corten/pull/3465)

- With a planned API read or write, Corten's HTTP/1.1 connection no longer builds the header map
  of a head the plan may answer, behind a request a plan answered, until the connection mixes in
  other requests: the plan reads the head's lines in place, and anything else gets the same map
  as before. Answers are unchanged.
  [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path),
  [#3447](https://github.com/corten-run/corten/pull/3447)

- A route's path value with no `%` is read as written instead of through the percent decoder, and
  a planned API read moves its URI into what a panic or deadline failure logs instead of copying
  it. Answers and logs are unchanged.
  [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path),
  [#3488](https://github.com/corten-run/corten/pull/3488)

- An HTTP/1.1 connection idle 6 to 7 seconds frees its two buffers, about 3.6 KB of heap. Its next
  request makes them again (three allocations, about 500 to 1,000 instructions); other requests pay
  about 9 instructions, a connection for each request nothing measurable.
  [App settings](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#connection-budget),
  [#3435 Free an idle connection's read and answer buffers after six seconds](https://github.com/corten-run/corten/pull/3435)

- With `per_core()`, each worker answers from its own copy of the route table, so a planned read writes no shared count: 32 workers served pipelined planned reads about twice as fast on a cloud VM (measured, not a placement reading).
  [#2836 Pipelined GETs on Corten's own HTTP/1.1 connection run at 46% of hyper's rate and 2.6 times its CPU a request (HttpArena pipelined)](https://github.com/corten-run/corten/issues/2836)

- On Linux, Corten's HTTP/1.1 connection looks for a client's end or reset before each
  handler without leaving a waker on a plain TCP socket, so a keep-alive request takes fewer
  instructions. A handler that waits is still woken by its client's end or reset as before.
  [#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462)

- On a per-core worker a `corten::time` wait made for a duration reads the clock once, not five times, and one due within 204.8 ms costs the same to queue and end however many wait.
  A wait already past its deadline when first polled may now end at the worker's next look, not at that poll.
  [#3460 File a per-core worker's waits by timer step](https://github.com/corten-run/corten/pull/3460)

- The placement kit checks that both GET starts return identical bodies. Replay checks A against A-again for new comparisons.
  [#3354 The placement kit's GET starts compare headers only, and replay trusts capture for A and A-again being equal](https://github.com/corten-run/corten/issues/3354)

- A planned API read or write holds its request once while it answers, so the box it is answered
  from is smaller.
  [#3497 Hold a planned answer's request once in its future](https://github.com/corten-run/corten/pull/3497)

- A route finds a query field among a query of up to four pairs by walking the pairs rather
  than searching them, with every field read as before.
  [#3505 Walk a short query's pairs for a field's key](https://github.com/corten-run/corten/pull/3505)

- The README's first code example now follows the order readers encounter an app: typed routes,
  entry point, handlers and shared view, with the plain-JavaScript seam called out separately.

- The README now leads with Corten's purpose, a reproducible quick start, a focused progressive
  enhancement example, fit and comparison guidance, measured performance context, and clear
  paths to examples, documentation, support, security and contribution instructions.

- When a dependency advisory affects code Corten makes reachable and a compatible fixed release
  exists, a patch release raises Corten's minimum requirement past the vulnerable versions; the
  repository takes such a fix without its usual three-day wait.
  [Security policy](https://github.com/corten-run/corten/blob/main/SECURITY.md#dependencies),
  [#3414](https://github.com/corten-run/corten/pull/3414)

- Wait with `corten::time`: on an idle `per_core` worker on Linux a wait ends within 0.15 ms of its
  deadline, not about 1 ms late; on a saturated one it can end later than Tokio's. Needs Tokio 1.53.
  [#3366 Give per-core workers Corten's own time: corten::time, ended in the park hooks](https://github.com/corten-run/corten/pull/3366)

- Elements that carry the same `data-on` text, as a list's rows drawn from one template do, share
  one parse of it, so 1,000 such rows no longer hold 1,000 copies; a text with a JSON object or
  array argument is still parsed for each element.
  ([#3369 Share a data-on text's parse among the elements that carry it](https://github.com/corten-run/corten/pull/3369))

- New Corten Marketplace benchmark builds parse the fixture as text, like Topcoat and Leptos. Earlier results keep their original inputs.
  [#3371 Parse the Corten Marketplace fixture as text, like Topcoat and Leptos](https://github.com/corten-run/corten/pull/3371).

- New Laravel benchmark builds install PEAR from a pinned, checksummed installer and pin `uv` at 0.3.1. Earlier results keep their original inputs.
  [#3393 Install a pinned PEAR before the Laravel images build uv](https://github.com/corten-run/corten/pull/3393)

- An API `POST` whose handler reads the body as `String` or `Bytes` (after `Params` or nothing) and answers with text or `Json<T>` now takes the planned write on a native HTTP/1.1 connection, with the same limits, deadline and origin checks; a text answer needs no feature. A `Json<T>` reader answering text takes it too.
  [#3404 Plan a POST that reads its body as String or Bytes](https://github.com/corten-run/corten/pull/3404)

- A handler that reads a whole body as `Json<serde_json::Value>`, and `corten::json::from_str` and `from_slice` of a whole `Value`, now read an object or array once, not twice, with the same values, errors and nesting depth.
  [#3410 Read a top-level JSON Value once](https://github.com/corten-run/corten/pull/3410)

- A planned API read or write no longer boxes its matched route, and on Corten's own connection a
  short answer is copied behind its head from the handler's bytes, without a shared count.
  [#3444 Give a planned answer its route and bytes without boxes](https://github.com/corten-run/corten/pull/3444)

- `corten::listeners`, and so `serve`, queues 1,024 connections for each CPU below 32 (off Linux,
  at any count), so a burst that fits connects without a one-second SYN retry; clients already
  connected can wait longer meanwhile. Linux caps it at `net.core.somaxconn`.
  [Your own listeners](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#your-own-listeners),
  [#3449 Size the shared listener's backlog by the workers that drain it (Choice 34)](https://github.com/corten-run/corten/pull/3449)

- The guide waits only with `corten::time`: its CONNECT proxy times the upstream dial with
  `corten::time::timeout`, and `tokio::time` is left for what that lacks, such as a paused
  test clock.
  [#3463 The guide's CONNECT proxy waits with tokio::time::timeout and its waits section says either timer will do, while Choice 88 rests on the guide showing only corten::time](https://github.com/corten-run/corten/issues/3463)

- New Laravel benchmark builds copy Composer 2.11.4, a security release, into both images. Earlier results keep their original inputs.
  [#3471 Copy Composer 2.11.4, a security release, into both Laravel benchmark images](https://github.com/corten-run/corten/pull/3471)

- Connections of a listener with a step before HTTP (`serve_wrapped`: a TLS handshake) now take
  turns at it, so a burst of them no longer holds up connected clients. On a busy server the
  burst's slowest newcomers finish 1.3 to 1.4 times as late; on Linux `per_core()` avoids that
  ([guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#your-own-listeners)).
  [#3492 Take turns at a listener's step before HTTP, so a TLS burst does not hold up established clients](https://github.com/corten-run/corten/pull/3492)

- A connection's task is boxed before it is spawned where that takes less memory, and with no
  step it does: a connection opened for one request costs about 1,200 fewer instructions and makes
  one allocation more, and a held one takes 128 bytes less with jemalloc. A TLS connection is as before.
  [#3495 Box a connection's task before spawning it](https://github.com/corten-run/corten/pull/3495)

## Release archive

- [0.5.0](CHANGELOG.0.5.0.md)
- [0.4.0](CHANGELOG.0.4.0.md)
- [0.3.2](CHANGELOG.0.3.2.md)
- [0.3.1](CHANGELOG.0.3.1.md)
- [0.3.0](CHANGELOG.0.3.0.md)
- [0.2.0](CHANGELOG.0.2.0.md)
- [0.1.0](CHANGELOG.0.1.0.md)
