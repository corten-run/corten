# The app

[Back to the guides](../../README.md#documentation)

`corten::serve(App::new(url::router())).await` puts everything a production app needs around
your routes. Each default can be replaced in one line. An app with live streams also needs
an HTTP/2 proxy or CDN in front ([Deploying](deploy.md)); ending TLS in `serve_wrapped` does
not remove that requirement.

| Concern | Default | Override |
|---|---|---|
| Address | `HOST` (both loopback addresses, `127.0.0.1` and `[::1]`, so `localhost` answers at once however it resolves), `PORT` (`3000`) | environment; `corten::serve_on(listeners, app)` for listeners of your own (a Unix socket) with the same shutdown, `corten::serve_wrapped(listeners, move \|tcp\| acceptor.accept(tcp), app)` for HTTPS ([below](#your-own-listeners)) |
| Where connections run | the runtime that called `serve` | `.per_core()` on Linux, for a server with 16 or more CPUs whose handlers never block a thread, or with one CPU ([one event loop per core](#one-event-loop-per-core)); a runtime of your own, for 24 or more CPUs without it ([many CPUs without per_core](#many-cpus-without-per_core)); `.per_core_sockets(true)` or `(false)` to choose how workers accept, which otherwise depends on their number ([a listening socket for each worker](#a-listening-socket-for-each-worker)) |
| Names it answers to | `localhost`, names under it and IP addresses; any other requested name gets `421`; a missing HTTP/1.1 `Host`, or a repeated or malformed `Host`, gets `400` ([below](#host-names)) | `HOSTS=shop.example,.shop.example` in the environment, or `Policy::host("shop.example")` |
| The document | none: each page brings its own, the app's layout component with the page in it (`req.page(html! { <Layout ..>..</Layout> })`); `corten new` writes the layout | the layout is the app's code ([views](views.md#the-document)) |
| Routes | a `#[corten::routes]` module: each route names its handlers, and `router()` is what `App::new` takes; every handler is checked when the crate compiles, there and in `Area::route` and `Api::route` (Corten's `get`, `post`, ...), so no route reaches the app unchecked | |
| What handlers share | nothing | `#[corten::routes(state = Shared)]` and `router(shared)`; on `Shared`, `#[derive(Clone, FromRef)]`: `Clone` lets each route have a copy and a handler take the whole state, and `FromRef` lets a handler take one part, `State<Market>` (each field's type once; `#[from_ref(skip)]` leaves a field out; [design Choice 33](../design.md#choice-state-derives)) |
| What a route answers | its handler's return type: `HtmlResult` (a page, a patch, a redirect; failures are the error page) or `JsonResult<T>` (failures are JSON too; `Result<JsonResponse, JsonError>` for a status or cookie of the handler's own, or another server's answer passed on) | `Public<..>` around either for an answer that is the same for everyone, `NoStore<..>` (or `no_store` on the route) for one nothing may keep ([below](#caching)); `HtmlResult<Patches>` for a handler that answers only patches (`req.patch_or`, `action.patch`, `req.invalid`): the `get` of a route that says `patches`, one a part of a page is read again from ([Requests and forms](requests-and-forms.md#a-read-that-has-not-caught-up-yet)), and a typed write route, which skips its copy of the request head. Middleware taking `Req` before the route and raw `Table` handlers taking `Req` can still copy it ([layout reads](views.md#the-document)) |
| The client's address | the connection's peer; no `X-Forwarded-For` is read | a handler takes `ClientIp`; behind a proxy, `PROXIES=10.0.0.0/8` in the environment or `Policy::proxy("10.0.0.0/8")` ([below](#the-clients-address)) |
| Who is asking | nothing: no lookup runs | a handler takes `Caller<Viewer>` (`Viewer: Identify`), looked up only then, once per request ([below](#who-is-asking)) |
| A part of the app | none | `.area(admin::area)` for a `#[corten::routes(area = Admin)]` module: its routes under the prefix (a route outside it does not compile), with `.components(&[..])` for a stylesheet only its pages load and `caller = Staff` for who may use it ([below](#areas)) |
| Error pages | every [`Failure`](#error-pages) in a plain document, in the request's mode (page, swap or JSON), sent with `X-Robots-Tag: noindex`; the error is logged, and shown only under `corten dev`; right for an API or a first sketch; an app with a layout sets one, and a debug build warns once at startup when an app with a stylesheet has none | `.error_page(page, state)`: `async fn(Failure, Req, ..extractors) -> HtmlResult`, in the app's layout and for who is asking; `corten new` writes one that names each case |
| JSON-only routes | none | `.api(api::api)` for a `#[corten::routes(api = ApiRoot)]` module: every failure under the prefix is JSON, unknown URLs included, with no document ([below](#json-only-routes)) |
| WebSockets and relays | none | a handler takes `Upgrade` and returns its `websocket(..)` or `switch(..)`; `Relay` passes another server's answer on as it came ([below](#websockets-and-relays)) |
| Security | a CSP that allows no inline script of Corten's but the `default` Trusted Types policy, by hash, when scripts load from another host (a nonce only when the layout or a handler asks for one), and requires Trusted Types, with only the runtime's policy, so no script writes markup from a string, a `Permissions-Policy` on each full document that denies 16 powerful features (camera, microphone, screen recording, location, motion sensors, installed fonts, idle detection, window placement, payment, and devices: USB, serial, HID, Bluetooth, MIDI), nosniff, referrer, frame and opener headers, a same-origin check on unsafe methods; forms go to this origin only | `.policy(Policy::new()...)`: another origin for scripts, styles, images, `fetch`, frames, fonts, or `.form_action("https://pay.example")` for a form (or a form's redirect) that hands the user to another site, `.trusted_types_policy(name)` for a third-party script's own Trusted Types policy, `.allow_feature(Feature::Geolocation)` for a feature the app uses, `.frame_ancestors("https://partner.example")` for a site that may show the pages in a frame; one part of the app's pages only: `Area::policy` ([below](#a-policy-for-part-of-the-app)); `.without_security_headers()` for an app no browser loads as a page (a service other programs call, a benchmark): none of these headers for the whole app (no area or route can keep them), so a browser that loads an answer as a page loses the CSP (scripts it was not meant to run are no longer blocked and Trusted Types is not enforced), framing protection, nosniff and the opener policy; HSTS under `.hsts()`, an `unstaged` route's nosniff and sandbox lines and the request checks stay, and the sources, features, frame and opener settings above do nothing (a debug build names each one set at startup) |
| Caching | static files and the runtime cached forever; everything rendered `private, no-cache` ([below](#caching)) | return `Public<HtmlResult>` (or `Public<JsonResult<T>>`) for an answer that is the same for everyone; `.policy(Policy::new().without_default_cache_control())` sends no `Cache-Control` on an answer that says nothing of caching and is no visitor's ([below](#caching)) |
| Static files | component scripts and the components' stylesheets (one file, plus one per area that lists components and one per set of areas that list the same components) at content-hashed, immutable URLs; each script loaded by the pages whose handlers use it | `.assets(Static)`: `static/`, compiled into the program by `corten::assets::embed!` (a constant per file, `req.asset(Static::STYLE_CSS)`) and served the same way ([below](#static-files)); `/favicon.ico` answers the directory's `favicon.ico`, else its `favicon.svg`, cached a day, unless a route of the app's matches the path; `.components(&[..])`, `Area::components(&[..])` ([styles](styles.md#areas)) |
| Middleware of your own | none | `.middleware((RequestId, RateLimit))`: steps of the app's own, at one place in Corten's order; `Area::middleware`, `Api::middleware` for the requests at a prefix ([below](#your-own-middleware)) |
| Health | `/health/live`, `/health/ready` (always ready; a check that has not answered in 800 ms is `unavailable`, [below](#health)) | `.ready(\|\| async { db_ok().await })`, `.ready_within(Duration::from_millis(500))` |
| Work that lives as long as the app | none | `.task("refresh", refresh)`: started by `serve`, told when shutdown begins ([below](#tasks)); on a schedule, with `corten::time`'s intervals ([below](#on-a-schedule)) |
| Connections | a request's head (its line and headers) must arrive within 30 seconds of the connection opening or its last answer, or the connection is closed; it may be 32 KiB, with up to 100 headers, or it is answered 431 and the connection closed; a write that waits 60 seconds for room in the send buffer closes its connection; no limit on how many are open | `.header_timeout(d)` (`None` behind a proxy that buffers heads), `.max_request_head(bytes)`, `.send_timeout(d)` (`None` still leaves 60 seconds as the bound on a quiet wait after a client's FIN, [item 8 below](#cortens-own-connection)), `.max_connections(n)`: past it, connections wait to be accepted (each default listener asks for a queue of 1,024, subject to the OS cap), and a WebSocket or tunnel counts until its route closes it; connections are HTTP/1.1, so an app with live streams goes behind a proxy or CDN that serves HTTP/2 or HTTP/3 ([Deploying](deploy.md)) |
| Open files | on Linux serving raises the process's soft limit to its hard one ([Deploying](deploy.md#open-files)) | the hard limit: `LimitNOFILE=` in a systemd unit, `docker run --ulimit nofile=` |
| Deadline | a handler that has not started its answer in 30 seconds is answered 503 (`Failure::TimedOut`), or, under `serve`, the client's 408 when it was waiting for the body (`Failure::Failed`) | `.deadline(d)` (`None` for none); `Area::deadline`, `Api::deadline` for slower routes at a prefix |
| Request bodies | `Json`, `Form`, `String` and `Bytes` read at most 2 MiB, a `RelayRequest` passes on as much, and an `Upload` keeps as much unless its handler sets `upload.limit(bytes)`; over it, a 413 | `.body_limit(bytes)`; `Area::body_limit`, `Api::body_limit` (the innermost prefix that sets one decides); a proxy in front sizes its own body limit from it (nginx's `client_max_body_size`, [Deploying](deploy.md)) |
| Shutdown | Ctrl-C and `SIGTERM` (on Windows Ctrl-C, Ctrl-Break, the console closing and system shutdown), or the app's `corten::shutdown()`, tell the tasks, end live streams, close the listeners, let requests in progress finish and answers be written for the longer of the grace and the request's deadline (its area's or API's where that sets one; a connection still open then is closed), and wait for the tasks and for work handlers finish (`Signal::finish`) (5 seconds) | `.shutdown_grace(d)`; the platform's wait before it kills the process (`docker stop`: 10 seconds; Kubernetes: 30) above the longer of the grace and the deadline of every route whose requests should finish |
| Logs | errors, warnings and other `tracing` events at `INFO` and above to stdout, one line each, as `tracing-subscriber`'s `fmt()` writes them without targets (`2026-11-06T21:20:29.018154Z  WARN corten: ...`), in its colors when stdout is a terminal and `NO_COLOR` is unset; control characters other than a tab are escaped in every field, so request text cannot start a line of its own or send the terminal a command; spans are not printed (feature `log`, a subscriber of Corten's own with no dependency) | set your own `tracing` subscriber first (`tracing_subscriber::fmt().init()` for spans, filters such as `RUST_LOG` or JSON lines); `serve` then leaves it alone |
| Access logs | off, also in the app `corten new` writes | `.access_log(true)`: one `INFO` event per response, target `corten::access`, after every stage and app layer, and one per route an agent calls through a route tool, target `corten::access::tool`, at a measured cost ([below](#access-logs)) |
| Compression | pages per request (zstd, then gzip up to 16 KiB and brotli past it, [Choice 82](../design.md#choice-request-gzip-first)), static files once at the highest levels, JSON held as bytes (`json::Raw`) once when it is sent again, live streams per event with the compression context kept, so a redraw costs what changed, and a `Media::stream` download per chunk the same way (zstd, else gzip, never brotli, which Playwright's WebKit on Windows holds back; feature `compress`; the Dockerfile `corten new` writes links zstd to the build image's libzstd, `ZSTD_SYS_USE_PKG_CONFIG=1`, rather than compiling its C sources, which cut a clean release build's time by about a third, so the server needs `libzstd.so.1` in the image it runs in; a build elsewhere compiles zstd unless that variable is set where pkg-config finds libzstd); a `Relay`'s answer goes on as the upstream sent it | feature `compress-rust` in place of `compress`: the same in Rust alone, for a build with no C compiler, without zstd, so a client that offers it gets gzip or Brotli for a page, as above, and gzip for a stream, at a measured cost in bytes and CPU ([Response compression](deploy.md#response-compression)) |
| Installable app | off | `.pwa(Pwa::new(manifest))`: manifest, generated service worker, offline page; `.network_only("/auth/")` for paths whose answers the worker never caches or replaces with the offline page (sign-in, checkout, an OAuth callback), where a GET navigation still reaches the server once: the worker answers it with the request navigation preload already sent, or leaves it to a browser without navigation preload ([design Choice 56](../design.md#choice-network-only-preload)) |
| A route outside all of the above | none: every route gets every default here | `unstaged` on one route's `#[route(..)]`: no same-origin check, middleware, security headers, cache rule, deadline or error page, for an answer the same for everyone who can reach it; the host check and, under `Policy::hsts`, `Strict-Transport-Security` stay ([below](#a-route-outside-the-stages)); `without(deadline, error_pages, compression, allowed_origins)`, any of the four, for a route that goes without some ([below](#a-route-without-some-stages)); `without(same_origin)` for one post that a form on any site may send ([below](#a-form-post-from-a-site-not-known-in-advance)); `unchecked_origin` for a relay to a server that checks other sites' writes itself ([below](#a-relay-that-leaves-the-same-origin-check-to-the-server-behind-it)) |
| Languages | none | `.messages::<Msg>()`: `req.t()` and `req.lang()` follow `Accept-Language`, or the locale a page's URL names (a `Locale<Msg>` route field the handler gives `req.set_locale`, [Views](views.md#a-locale-in-the-url)); each page says its locale in `Content-Language` |
| Visitors' time zones | not known: dates are UTC unless a zone is given | `.client_zone()`: the runtime keeps the browser's zone in a `corten-zone` cookie, `Option<ClientZone>` reads its name and, with the `zones` feature, `req.zone()` gives it with its rules; `.zoned_dates()` (`zones` feature) also writes dates in it ([Views](views.md)) |
| Dev mode | when `CORTEN_DEV` is set (`corten dev` sets it): errors shown on the page, open pages reload after a rebuild, and the browser's console names a form control drawn with a value its own attributes refuse (a stored `250` under `step="100"`), which stops its form being sent, and a live region drawn inside another (`errors.form_message()` inside the kit's destructive `Alert`), which a screen reader may announce twice, and a handler given a form field its form does not have as the handler takes it (`js::fill(f.weight)` where the form draws `weight` as a select, or no `weight`), with what the form has, which the runtime would refuse when the handler runs ([Scripts](scripts.md#form-fields)), and it warns of a closed `<dialog>` or popover that a rule inside `@media` or `@container` gives a `display` (a filters rail drawn in place from a breakpoint, or an open look written without `[open]`), which the components' stylesheet keeps hidden, with the rule for each, from `/corten/dev.js` and the modules it imports, `/corten/on.js` (the `data-on` parser) and `/corten/field.js` (the field lookup), which only a dev server serves | `.dev(bool)` |

`App::header_timeout` (30 seconds unless set) bounds what comes before a request: a client that
opens connections and sends its head slowly, or never finishes it, cannot hold them (an idle
keep-alive connection closes after it too). It counts from when an answer's last bytes have been
handed to the socket (the system may still hold some of them to send), not from when the server
took the answer's last part, so a long download its client reads steadily is not cut by it. A
connection that switches, with a `101` (a WebSocket) or a `2xx` to `CONNECT` (a tunnel), is the
route's from then on: the header timeout no longer applies and `App::send_timeout` bounds only
its writes that wait, so one on which neither side sends stays open until the route ends it, and
idle limits there are the route's
([design Limit 13](../design.md#limit-protocol-switch)). It counts against `App::max_connections`
while it is open, so a route that accepts them ends idle ones (closing one that has sent no frame
for a set time, and pinging one that only listens so its pongs count) and bounds how many it
keeps, or idle sockets take the cap from every other request. A `CONNECT` to a host and port is
answered `501 Not Implemented` unless the app registers a [CONNECT handler](#connect-tunnels).
A `CONNECT` with a path or absolute URL gets `400 Bad Request` before a route handler runs.
All CONNECT refusals close the connection. A clock of
the server's own checks the header timeout a few times a
second, so a connection closes within a tenth of the timeout of it (at most a second either way),
and up to 50 ms after that if part of a head, or a next request, has arrived and the client keeps
its side open. It applies to `serve`, `serve_on` and `serve_wrapped` alike (where a TLS handshake's time counts toward it), on
every listener. `App::send_timeout` (60 seconds unless set, nginx's `send_timeout`) bounds what
comes after: a write that finds the connection's send buffer full may wait that long for room,
or the connection closes, so a client that sends requests and stops reading cannot hold its
connection, and a live stream, a feed or a WebSocket to one ends rather than waiting on it. With
`None`, such a client holds its connection until shutdown, whether its answer is a stream or a
whole body: the header timeout does not start until the answer has been sent. On a blocked write
the timeout counts from when the connection last reported room. A quiet stream is not cut for
silence alone (see [item 8 below](#cortens-own-connection)). A download blocked
on a write is cut only when its reader goes that long without the
system reporting room, which it does once a good part of the buffer is free, so a reader that
takes a little each minute can be. Over TLS a write or a flush stays pending while the TLS library
sends what it holds to a client reading slower than the server writes, and its wait starts over at
each report of room too. How far apart the reports come depends on how the client takes bytes
from its socket: one that takes them in bursts (a TLS client that reads whole records,
`curl --limit-rate`) leaves longer gaps than one taking the same rate evenly, over TLS and plain
HTTP alike. Keep the timeout well above the gaps your slowest readers leave: with the 60-second
default, a reader taking 2 KiB every 4 seconds (512 bytes a second) evenly from its socket was kept
past 300 seconds over plain HTTP, and a tokio-rustls client at that rate, reading whole records, was
cut after 123 (one try each, [measured](../performance.md#slow-readers)).
While the connection's task has spent tokio's cooperative budget (a route reading a flood of
input), a report of room does not start the wait over. A TLS connection's last record, written
as it closes, is held to it too. The same clock checks it; with both timeouts `None` (behind a
proxy) the clock and its work per request are gone. Once shutdown begins, a connection
still answering has the longer of `App::shutdown_grace` and the deadline of the request it is
answering (the app's, or its area's or API's), then is closed (a long download too; the number
closed is logged). With the defaults that is 30 seconds, the deadline's, so a client that has
stopped reading can hold shutdown that long: past `docker stop`'s 10 seconds unless Compose's
`stop_grace_period` is set above it (Kubernetes' 30, `terminationGracePeriodSeconds`, leaves no
room either), or the deadline is lowered. An area with a long deadline (an hour for an import
job) holds shutdown that long only while one of its own requests is in progress; a page's
connection keeps the page's, and one whose request has not reached Corten yet (a first
request's head still arriving, or any request held by a layer of the app's, `App::layer`) has
the grace, then its request's deadline once known, or the longest if it is still not known when
the grace has passed. A route whose deadline is removed (`None`) has the longest. Keep the
platform's wait above the deadline of the routes whose requests should finish: one whose work
can be run again (the import) may be left past it, to end with the process when the platform
kills it. Only an app with an area or API whose deadline is not the app's keeps each request's,
about 50 instructions a keep-alive request (callgrind); in an app without one, which pays
nothing, every connection has the longer of the grace and the deadline. A switched connection
(a WebSocket or a tunnel) is told and not waited for.
`App::max_request_head(bytes)` (32 KiB unless set) bounds how large the head may be, a URL
included: one past it is answered `431 Request Header Fields Too Large` as soon as it passes, by
the HTTP server, with no body and none of the app's headers, and the connection closes (a client
still sending the rest may see it reset instead). With the limit raised above 64 KiB, a URL over
64 KiB gets 414. A request has at most 100 headers whatever the size.
At the byte limit the server parses the bounded prefix: a malformed header byte within it
gets 400, while a still-unfinished header gets 431 even if a read already brought a bad byte
past the limit. Neither refusal dispatches a request or keeps the connection open.
<a id="connection-budget"></a>
`App::max_connections(n)` caps how many connections are open across the listeners (none unless
set, [design Choice 19](../design.md#choice-head-size)). A switched connection, a WebSocket after
its `101` or a tunnel after a `2xx` to `CONNECT`, counts until its route drops the socket
([design Limit 13](../design.md#limit-protocol-switch)), so every connection the app accepted
counts until it closes. A relayed switch's connection to its upstream is not counted itself;
there is at most one per client connection, which is. Other connections the app opens itself (to
a database, an API) are not counted.
The head limit bounds the request line and headers, not all memory held by a connection.
On Corten's HTTP/1 connection, budget for a read buffer of 256 KiB or
the configured head limit, whichever is larger, per waiting connection, plus other memory
such as TLS buffers and allocator overhead. The buffer can keep room grown for a previous
body while waiting for the rest of the next head. A connection that has waited for a request
for 6 to 7 seconds after short requests (sooner or later when the server's clock thread runs
late) holds no read buffer and no buffer of answers: it frees them to the allocator, and its next
request makes them again, for about 500 to 1,000 instructions more. Connections that come later
reuse that memory, but the server's resident memory
[did not fall when measured](../performance.md#waiting-connections), so do not count on resident
memory falling. Requests that follow each other sooner keep both buffers, and a server with
neither a header timeout nor a send timeout never frees them
([design Choice 78](../design.md#choice-own-http1)). The next header timeout runs after the
preceding answer flushes. The buffer can already be retained while that answer is waiting
for room to send, so the header timeout alone does not bound the full retention time.

A flood of connections that never finish their heads can cost memory after it ends: glibc's
allocator (Debian's, the Dockerfile's base) keeps memory the app freed, and each further flood grows
what it keeps. jemalloc with its background thread gives it back.
An app that faces clients directly sets `max_connections` from its container's memory with
room to spare and measures peak memory under its own traffic, not just the first peak.
Use the read-buffer budget above. An app with WebSockets or tunnels counts the ones it
keeps open within the same cap, each holding what its route keeps for it (a WebSocket
library's read and write buffers), so it sizes the cap from that too. A feed's live stream that
resumes from an old cursor holds its own copy of the patches it missed, up to 8 MiB, until its
client reads them or `send_timeout` ends it: count that for each stream of a feed whose replay log
can fill, and cap how many of them one user opens on an instance with `corten::feed::Limiter`, whose
permit `Feed::live_with` holds for the stream. Leave room for the platform's health probes: they
wait behind a full cap like any other connection, and a platform restarts an app whose liveness
probe keeps timing out. Past the cap, connections wait in each listener's queue. `corten::listeners`
asks for 1,024 per socket for each CPU below 32 and 1,024 from 32 (below), subject to the OS cap. By
how Linux queues connections (reasoned), a client chooses how much to send before the app accepts
it, up to the queued socket's receive buffer. The
[measured queue cost](../design.md#choice-listen-backlog) used clients sending 1 KiB each, not a
bound on what the kernel can hold. The Dockerfile `corten new` writes preloads jemalloc in the
image's last stage with its background thread and a 512 KiB thread cache, which keeps brotli's
buffers between responses for a page up to about 200 KB
([design Choice 23](../design.md#choice-jemalloc-image)); on a quiet Linux host, eight floods of
4,000 unfinished heads left card-market holding 9.3 to 10.3 MiB with it and 329 to 354 with glibc's
allocator ([measured](../performance.md#memory-after-a-flood-of-heads)). The cache holds what its
threads used and an idle app does not give it back, so count 3 to 5 MiB a CPU for it in the
container's memory when responses run to hundreds of KB. jemalloc's own rule allows 57 MiB a thread
at the most; no run came near that and none was built to reach it.

When Corten compresses a whole response body of at most 16 KiB (its size before encoding) with
Brotli for the request at hand (a dynamic answer, or a held value or file whose stored encodings
are not ready yet; bodies under the 1 KiB compression minimum are sent as they are), it keeps
scratch on the thread that did the work regardless of the allocator. Budget about 177 KiB per thread
that serves those bodies, not per open connection (requested bytes, not resident memory;
[design Choice 23](../design.md#choice-jemalloc-image) has the count). A new encoder starts every
response; the thread releases its scratch when it exits. Larger bodies still use the allocator as
before.

An image of the app's own adds the same three lines, before any `USER` line; removing them runs the app on glibc's allocator:

```dockerfile
RUN apt-get update && apt-get install -y --no-install-recommends libjemalloc2 && rm -rf /var/lib/apt/lists/*
ENV LD_PRELOAD=libjemalloc.so.2
ENV MALLOC_CONF=background_thread:true,tcache_max:524288
```

<a id="repeated-answers"></a>
Each thread also holds answers it has sent more than once, with their compressed form, so a page
that comes out byte for byte as before is not compressed again: up to 1 MiB a thread, set with
`App::repeated_answers(bytes)` (`0` holds none; features `compress` or `compress-rust`). This is for
pages that are not `Public`, which are made for every request; a `Public` one is
[kept whole](#the-pages-the-app-keeps). What is held stays in memory after its answer is sent, one
visitor's pages among them. It is sent only where the whole body is the same, and an answer that
says `NoStore` is never held: use it for a page that must not stay in memory, or set the bound to
`0`. An API's answers and those with an `ETag` of the app's own are not held either. Apps answered on
the same threads share what each thread holds, and each keeps to its own bound as it adds to it
([design Choice 102](../design.md#choice-repeated-answers)).

<a id="stream-coders"></a>
A compressed stream (a live stream, a feed, a streamed `Media`; features `compress` or
`compress-rust`) holds its coder for as long as it is open, besides its connection's buffers. Each
reserves what its coder may allocate, 480 KiB for zstd and 360 KiB for gzip, from one budget for the
process, from when its answer is wrapped for streaming, before its first byte is sent, until it
ends, and a stream that would pass the budget is sent uncompressed for as long as it is open:
`App::compressed_streams(bytes)`, 256 MiB unless set (`0` compresses none), which holds 546 zstd or
728 gzip streams ([design Choice 32](../design.md#choice-stream-coding)). An API
[served with no app](#an-api-with-no-app) sets it by the same name. A stream holds less
resident than it reserves: the [site's deploy
README](../../examples/corten-site/deploy/README.md#what-it-holds) measured about 130 KiB for a zstd
stream and 270 KiB for a gzip one, and the default's 728 gzip streams about 191 MiB more than the
same streams sent as they are. A browser asks for its streams compressed, and one without zstd gets
gzip, so an app that browsers reach directly counts the gzip figure. An app in less memory than
that, such as a 128 MiB container, sets the budget below its memory with room for the rest of what
it holds, and measures peak memory under its own traffic: `.compressed_streams(32 << 20)` holds 91
gzip streams or 68 zstd ones. `max_connections` bounds streams along with every other connection;
this bounds only what their compression holds. The budget is the process's: building an app's router
sets it if the app does, so with more than one `App` in a process the last one built that sets it
decides it for all of their streams; set it on one of them, or the same on each.

Behind a proxy that buffers heads, the proxy's own limit applies first (nginx: four buffers of
8 KiB, no line over one); it adds headers of its own (`X-Forwarded-For`, `X-Forwarded-Proto`),
so keep `max_request_head` a little above what the proxy lets through.
`App::deadline` (30 seconds unless set) bounds how long a handler may take to start its answer;
an area or an API with slower routes sets its own (`Area::deadline`, `Api::deadline`), so the
rest keep the app's. Past it the answer is a 503 (`Failure::TimedOut`), unless the handler was
waiting for the client to send the rest of the body: then the request did not arrive in time,
and the answer is the client's 408 (`Failure::Failed`, as a stalled upload's `?` gives), so a
client that stops sending a form is not told the server was slow. With the defaults the deadline
(30 seconds) comes before an upload's idle time (`Upload::idle`, a minute), so it is the deadline
that answers a stalled upload, with that 408. A deadline that passes while a body over an
`Upload`'s or a `pieces_up_to` limit, or over the limit of `Json`, `Form`, `String`, `Bytes` or a `RelayRequest` whose length was said (`App::body_limit`, 2 MiB unless set),
is read past is the 413 that read gives. Only a request
`corten::serve` reads from its connection is marked as waiting for its body; through
`app.router()` served another way that deadline is the 503 (the 413 still holds). A connection
loop of the app's own gives each request its client's address as a `corten::PeerAddr` in the
request's extensions, which `ClientIp` starts from as it does from `serve`'s connection. See
[Cancellation](cancellation.md).

```rust,ignore
let app = App::new(url::router())
    .error_page(views::error_page, db.clone())     // in the app's layout, for who is asking
    .middleware((RequestId, RateLimit))            // the app's own steps, in this order
    .components(&[TOKENS, OfferList])              // components with scripts or styles
    .area(|area| admin::area(area).components(&[SalesChart]))
    .messages::<Msg>()                             // the locales req.lang() follows
    .pwa(Pwa::new(Manifest::new("Shop", "Shop").icon(Static::ICONS_192_PNG, "192x192")));
corten::serve(app).await
```

The layout around `<main>` renders on full page loads and on a write's own page (a form drawn
again, [layout reads](views.md#the-document)); a client navigation gets the `<title>`, the page's
head tags and `<main>`'s children. Every page carries a key hashed from the
caller its handler read (if any), the deploy and the [layout](views.md#the-document) that
rendered it. When a navigation or a form answer arrives with a different key
(sign-in, sign-out, a new release, a page in another layout), the runtime loads the whole
document. A caller only a [layout read](views.md#the-document) found is not in the key; the page
names them beside it. Where the layout has a `<corten-live>` or an `on:connect` of the app's own, the
page after a write that changed a cookie loads in full, and so does one that names others.

The deploy includes the runtime, assets, configured head and the application build,
read once when the process builds its first `App`. On Linux, Corten reads the GNU build ID
from `/proc/self/exe` when available. Don't fix the ID across builds (a linker argument such
as `-Wl,--build-id=0x...`) or change the executable's code after linking: Rust-only
changes would then keep the old key. Without a usable ID, and on other platforms, Corten hashes the whole executable.
Outside Linux, replacing the file at `current_exe()` before that first
`App` can make the old process hash the new file. If the executable is unreadable,
Corten warns once on stderr and omits the build from the key. Replicas with the same
fallback still agree, but a Rust-only release on those hosts won't reload an open page
until the executable is readable at startup.

Configuration alone can change retained markup without changing the build. Mark content
that changes on navigation [`page`](views.md#the-document) and use [layout reads](views.md#the-document)
for dynamic data on full loads and a write's own page.

## Corten's own connection

`corten::serve` reads requests and bodies, including on kept HTTP/1.0 connections. It also
handles HTTP/1.1 [protocol switches](#websockets-and-relays) and opt-in
[CONNECT tunnels](#connect-tunnels) on the calling runtime and on
[per-core workers](#one-event-loop-per-core). [Design Choice 78](../design.md#choice-own-http1)
records why Corten's connection serves every app, the differential tests against hyper, and
what would reopen the decision. Its deferred `get` cycle reading applies only to the tested
workload on the earlier tree with both serving paths.

`App::own_http1` was removed. Drop calls that passed `true`. If you passed `false` to wait
for each previous answer to flush, use `App::strict_pipelining(true)`. Replace raw hyper
upgrades with `Upgrade::websocket` or `Upgrade::switch`, and use `App::connect` and its
handler's `Connect` for tunnels. The public body, Tower and relay interfaces are unchanged.
Corten does not write response trailers or announce them with `Trailer`. It writes the
standard status reason phrase instead of an app's custom one. If a response needs to carry
that metadata or text, put it in a response header or in the body. Request trailers are
still available to the handler.

For common response fields such as `Content-Type` and `Cache-Control`, Corten copies the
field name and `: ` together. It still writes the values your app supplies, including empty
values and repeated lines for those fields.

A reply that sends a body of exact size can carry no `Content-Length`
but that size: one that says another, or is not a number, is refused with none of the reply
sent and the connection closed. When Corten's encoder refuses a reply's head, it logs one
warning before closing: `cannot send response head; closing connection`, followed by the reason.
Use the `corten::h1` target to filter the warning in a subscriber; Corten's default subscriber
omits the target and writes the event as a single line. The warning does not include header values
or app-supplied header names. A `204` is sent without a `Content-Length`. Where no content
follows (the answer to a `HEAD`, a `304` that still carries a body), a `Content-Length` says
the representation's size, not the bytes sent, but it still has to be a decimal number, or the
reply is refused the same way. On HTTP/1.1 a `304` with no body drops its lengths, unchecked.
Equal lengths there are sent once, as the first; lengths that disagree are refused.

An HTTP/1.0 client receives HTTP/1.0 answers. Its connection closes by default; an exact
`keep-alive` token in any `Connection` line opts in, unless any line says `close`. A reply
whose body has no length ends at EOF. Corten's own connection omits the `keep-alive` token
from any HTTP/1.0 reply it already knows will close, including the last reply when it has
already read the end of the client's sending side. A fixed-length reply, `HEAD`, or a reply
with no content can leave the connection open only if the reply also says `keep-alive` and
does not say `close`. Corten adds the token to an app-authored
HTTP/1.1 reply when the connection can still be kept; a reply authored with another version
has to supply it. Before sending any of the head, Corten refuses a reply with a non-decimal
`Content-Length`, and one that sends a length (it has content or answers `HEAD`) beside
another length that disagrees or beside a `Transfer-Encoding`, in whichever order the fields
come. A reply with no content to another method has its lengths and coding dropped. None of this applies when Corten replaces the reply and throws away its headers. Decimal
lengths on `HEAD` and `304` describe the representation, not the bytes on the wire. Neither
chunked coding nor trailers are sent on HTTP/1.0. `Host` may be absent, but is checked when
supplied. A fixed-length request body is read normally and `Transfer-Encoding` is refused with
400. `Expect: 100-continue` and `Upgrade` have no effect, and a final informational answer
becomes an empty `500` that closes the connection. For a `101` it closes without waiting for
the rest of an upload; for another status, an upload a task still reads is read
to its end first. A parser refusal uses the last accepted request's version, or HTTP/1.1 if
there has been none. A `CONNECT` answered with `2xx` or `101` is replaced by an HTTP/1.0
`501`, not a tunnel.

When a connection ends, its thread keeps at most one empty 1 KiB answer buffer for the next
connection that needs to write. A buffer that grew beyond that size is not kept. It also keeps
at most one emptied list of where a head's lines were, with the room it had, up to 64 lines
(2 KiB), for the next connection that reads a head: after a head of 33 to 64 lines, the thread
keeps the whole 2 KiB.

An answer is marked HTTP/1.1 unless a handler or layer sets its version, and the version it is
marked with is a marker, not a protocol. One marked HTTP/0.9 or HTTP/3 (`Version::HTTP_09`,
`Version::HTTP_3`) is marked HTTP/1.1 before encoding. An ordinary answer to an HTTP/1.0
request is written as HTTP/1.0. A final informational status other than `101` becomes an
empty `500` in the request's version, after which the connection closes; on HTTP/1.1 that
`500` says `connection: close`. An answer marked with one of those versions must
still pass the same WebSocket or CONNECT handoff checks as an answer marked HTTP/1.1.

A `Content-Length` is that many bytes. A single `Transfer-Encoding: chunked` (any case,
with spaces or tabs around the value allowed) gives the handler the chunks' data, skipping
extensions and giving it the trailers as a frame of their own. A head is refused with 400 for
two lengths that differ, a length that is anything but digits (a sign, a space, a list), a
last coding other than bare `chunked` (including an empty last item), any `Transfer-Encoding` on HTTP/1.0, or both a
`Content-Length` and a `Transfer-Encoding` (item 13 below).
Otherwise, any item or field line before the final `chunked` gets 501. That includes
`gzip, chunked`, `identity, chunked`, repeated `chunked` and an empty first item.
Both refusals close the connection before the app runs, without sending `100 Continue`.

A body that is not framed as its head said (a chunk size that is not hexadecimal or does not
fit 64 bits, a size line that is not HTTP's grammar (item 16), a line that does not end in CR
and LF, extensions of 16 KiB or more together, trailers as long together as `max_request_head`
or more than 100 of them), or whose client
closes its side before its end, fails where the handler reads it, and the connection is closed
behind that request's answer. What the answer is then is the reader's: `Json`,
`Form`, `String` and `Bytes` answer 400. An HTTP/1.1 client that sent `Expect: 100-continue` is told to
send when the handler first asks for the body, and is told nothing if the handler answers
without asking. The app's usual body limits and request deadline still apply.
Of a body that has already arrived, the connection gives the app two pieces (a piece can be one
byte, a chunk of a body of one-byte chunks) each time it runs the connection, counting what the
handler and an answer streamed from that body take together, and then lets other connections run.
The body's end does not count. Small chunks that have arrived together are given as one piece of
up to 64 bytes with their framing, and such a piece is all a run gives behind the piece taken
first. The piece handed over with the request, a chunk too large to share 64 bytes, and every
chunk of a body from its first chunk extension or zero before a size on are given one at a time.

The body is read from the connection only as the handler asks for it, a read at a time. What its
client has sent beyond that waits unread (in the socket, or in a transport that reads ahead, such
as TLS), so a handler that reads slowly holds its client back, and a body no handler reads costs
the server what came with its head. The connection has no body-read timeout of its own. A slow
body is bounded by the
request deadline and any limits the reader sets, but a background task that keeps the body
unread after the answer can keep the connection open without a body-read deadline. When the
app drops the reader of a body the connection has not read to its end, Corten's own connection
keeps the connection only if, checking without waiting, it finds the end within two pieces
and 24 KiB, fewer by each chunk it was given gathered behind the first of a piece, as hyper's
connection gives a chunk a piece. So it is never kept where hyper's closes; a handler that reads
to a number of bytes, given them in fewer pieces than on hyper's, can have it closed where
hyper's keeps it. The last socket read or decoder step can go past this reuse threshold (item 5
below). If the connection is not kept, it stops parsing the body; any read while the
answer waits is a separate drain (item 8 below).

The differential gate sends the same streams to Corten and to the hyper test oracle, and
compares the answers byte for byte apart from `Date` and documented differences. It does
not promise hyper's answers or byte ordering for every request. The server's connection
limits and [host checks](#host-names) apply. The details are:

1. Small answers to requests that arrived together (a pipeline) can share one write. No answer waits for a request that has not come: the connection
   tries to send what is written before it waits. Here, up to 16 answers can finish before the
   connection must drain and flush them to the transport before it begins another request. The
   count holds when handlers wait or writes are partial. The 16 KiB buffer threshold can make
   the connection flush sooner, and the separate yield still lets other tasks run after 16 ready
   requests. A successful flush means the transport took the bytes, not that the client read them.
   So a handler can run for a request whose answer is never sent: the client left or stopped reading, or the connection closed on an answer before
   its own. A handler that changes something has changed it then, and a request with a body
   is such a request like any other: a `POST` sent behind other requests by a client that
   reads nothing is read and handled while the answers ahead of it wait (as many `POST`s as
   `GET`s in the same measurement). A non-pipelining proxy limits that run-ahead, but even
   a single request can run after its client leaves with a clean FIN (item 8). HTTP promises
   a client nothing about a request it got no answer to. Bound costly or state-changing work for
   each client or by how much can run at once. With `App::strict_pipelining(true)`, Corten will not
   start the next request until the previous final answer is written in full and the transport flush
   succeeds, including when `serve_wrapped` supplies a TLS transport. The same read-ahead limits still
   apply. An upload ending does not release the next request while the final flush is pending.
   This trades batching for ordering, not a limit on how much work a client can request. It does
   not wait for the client to read the answer or guarantee that a retried request runs only once.
   The setting is off by default.
2. An answer's trailers are not sent, nor a `Trailer` line with them, and a status's reason
   phrase is always its own.
3. An unfinished head that reaches the size limit is refused. Whether a malformed head fails
   with 400 or reaches 431 first depends on which bytes it read by the limit.
4. An answer whose body fails before any of it had to be sent is not sent at all; preceding
   answers are sent and the connection closes. If the head and some of the body already went
   out, the answer is cut short.
5. A body a handler dropped before the connection read it to its end keeps the connection only if
   the connection, checking without waiting, finds its end within two pieces (fewer by each chunk
   the handler was given gathered behind another) and 24 KiB; 24 KiB
   is a threshold, not a cap on what the last socket read brings or the last decoder step
   consumes. Otherwise it closes behind the answer instead of parsing a new head (a read error
   ends the connection as item 8 says).
6. Pipelining clients that read nothing can hold socket buffer space. Limit how many
   connections can hold it with `max_connections` and how long stalled writes can wait with
   `send_timeout`. [Choice 78](../design.md#choice-own-http1) records the flood measurement.
7. A panic while polling an app-supplied response body ends the answer as a body failure does.
   A panic in its `size_hint`, `is_end_stream` or destructor ends the connection; buffered
   answers not yet sent are lost with it.
8. A client that closes its sending side of the connection (a TCP half-close) and goes on
   reading. Corten's policy is to answer complete requests in order, then close, subject to
   the usual limits and connection-ending rules. For example, no requests are processed behind
   one with `Connection: close`. [RFC 9112 section 9.6](https://www.rfc-editor.org/rfc/rfc9112.html#section-9.6)
   allows this: a half-close neither delimits a request nor means an answer is unwanted. A
   merely incomplete request head gets no answer, and a malformed unfinished one gets a 400; a
   body cut short fails the handler's read and can get a 400. A standalone `Server` also
   keeps a complete request waiting for readiness after a clean half-close, under its
   [admission timeout](#serve-without-an-app).

   A read error (such as a reset) ends the connection. A handler reading its body
   is given the error first, but nothing it answers after that is written; answers already
   made go out first if the transport takes them without waiting. Over TLS this policy holds
   only for clients that send `close_notify` before their FIN: a TCP FIN without it is a read
   error. The header timeout is not a transport error: after its answer has gone, an upload
   fails when its next transport read notices expiry. The connection closes as after a clean
   FIN, waiting for the transport's shutdown under `send_timeout`. With `send_timeout(None)`
   that wait has no timeout: plain TCP shuts down without waiting, but TLS can wait to send
   `close_notify` and still holds its place under `max_connections`. For an ordinary response, a clean FIN does not cancel
   waiting work. Once the server has read it and flushed its output, `send_timeout` (60 s by
   default) bounds a wait in which nothing is written, even with `deadline(None)`. With
   `send_timeout(None)`, the 60 s bound is only for this quiet wait. On a runtime with no clock (built
   with tokio's `enable_io()` alone), which the server finds out once as it starts, there is
   no such bound: a waiting handler holds its connection until it answers, and the connection
   closes without the brief drain below, so input left unread can turn the close into a
   reset. That check makes a timer, which panics on such a runtime: the server catches it,
   but built with `panic = "abort"` it now exits as it starts, where it served before with
   `deadline(None)`, a compatibility change. When that bound ends a wait whose
   answer has not started, the client gets a `503` with no body, with `connection: close` on
   HTTP/1.1 (an HTTP/1.0 request, whose connection closes by default, gets `HTTP/1.0 503` with
   no connection field); an answer already started is cut. The client may still be reading,
   and to it a cut answer that its close ends (HTTP/1.0 without a length, or a stream with
   neither a length nor chunks) looks complete. A proxy may tell the app its client left by
   closing its upstream connection cleanly, which looks the same
   ([Deploying](deploy.md#cortens-own-connection)), and so does a browser that aborts a fetch.
   So on plain TCP on Linux, a handler that waits behind a known FIN on an HTTP/1.1 request,
   with no body left for it to read and none of its answer written, has `HTTP/1.1 100 Continue`
   sent ahead of its answer, once a connection. Every HTTP/1.1 client must accept an interim
   answer it did not ask for ([RFC 9110 section 15.2](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.2)).
   A client that has closed its socket answers it with a reset, and the reset drops the handler
   (`Abort::Disconnected`) about a round trip after the client left, as any reset does; a
   client that closed only its sending side reads the `100` and then its answer. A handler that
   answers without waiting is never probed, an HTTP/1.0 request (to which no `1xx` may go) and
   other transports keep the bounds above, and a client that vanished without a reset, or one
   behind a relay that takes the reset itself ([Deploying](deploy.md#cortens-own-connection)),
   is still held to them. A started [live feed subscription](live-data.md#rows-feeds)
   returned as a `FeedResponse` and a [`corten::live_watch`](live-data.md#resuming) stream are
   cut once EOF is known, the producer is waiting, and the server has flushed its output. An
   open stream of the app's own that ends only when its client leaves follows the same rule once
   the app marks it: a `corten::live` stream with `LiveResponse::ends_with_client`, and any
   other body, such as a relayed one, with
   [`Body::ends_with_client`](https://docs.rs/corten-run/latest/corten/http/struct.Body.html#method.ends_with_client).
   It need not wait for the next event or keep-alive. A client that still
   wants events must leave its sending side open. Other responses, including unmarked
   `corten::live` streams, ordinary relayed event streams and a feed's finite resync reply, keep
   the ordinary half-close rule. The mark does not change an answer with a declared
   length, compressed or not.
   Keep a handler deadline and bound any stream that must end when EOF is not visible.

   If an upload its handler gave up on does not end in Corten's reuse check (item 5), no
   more of it is parsed. While the answer waits, Corten can read and discard up to 24 KiB
   of additional input to see the client's end. On reaching the discard limit Corten stops
   reading and, once what it has written is flushed, starts the same bound, with no FIN seen,
   since a FIN behind that input could not be seen otherwise (a write that cannot flush is
   governed by `send_timeout` instead). So a
   client still sending such an upload, whose answer then writes nothing for longer than the
   bound, gets the `503` (or a cut answer) rather than the
   handler's answer, even though it is still there. That `503` is a best effort: the
   connection closes right behind it with the rest of the upload unread, which can turn the
   close into a reset the client sees in its place. Short of
   both, unread input can hide a FIN or reset, behind an active upload too; the handler
   deadline and the timeout for blocked writes or flushes still apply. A client can choose
   that hold: one byte sent behind its request, then its FIN, keeps the FIN unseen while the
   handler waits, until the handler's deadline, and with `deadline(None)` or an answer that
   streams and then goes quiet, without bound. When closing
   normally, the server shuts its write side and checks once for unread input (on TCP by
   asking the kernel). If any was read or already buffered, it briefly drains without
   dispatching requests. Input arriving after that check or the drain's bound can still
   cause a reset. The drain begins with the connection's request state released: an answer
   body that was never sent is dropped first, so a drop guard it owns runs before the wait,
   and a request body still being read elsewhere ends with the closed-body error then, not
   when the socket closes.
9. A bare LF among chunk trailers fails the handler's read and closes the connection behind
   the answer. The server does not treat the LF as part of a trailer.
10. The connection reads a body when the handler asks; the chunk boundaries the app reads
    need not match the boundaries a client wrote.
11. When the handler drops a body it held unread and the connection had not read it to its end,
    the connection can be kept only if its reuse check (item 5) finds the body's end.
12. An unused switch offer does not take the socket. The connection still flushes a refusal
    of a later request. A refused CONNECT closes before reading a later head.
13. A request that sends both `Content-Length` and `Transfer-Encoding` gets 400 and closes
    without invoking a handler, including a switch offer or CONNECT request and after a
    declined switch or kept HTTP/1.0 request. This avoids disagreeing with a proxy about
    framing and which bytes belong to the request.
14. A request without a body arrives with `Body::empty()`: it does not allocate, reports that
    it has ended and has exact length zero.
15. A [protocol switch](#websockets-and-relays) validates the final 101 and proves the
    request's end. It does not echo a request's `close` into a committed 101. Only an
    [admitted authority-form CONNECT](#connect-tunnels) opens a tunnel.
16. A chunk's size line must follow RFC 9112 section 7.1.1. Spaces and tabs before a `;`
    separator or around its `=` are allowed, but trailing whitespace without an extension
    is not. A missing name, bad token or malformed quoted value fails the read. Leading
    zeros and the whitespace before the separator count toward the 16 KiB extension bound.
17. More than 32 bytes of empty lines before the request line gets 400 and closes, whatever
    follows. The lines also count toward `max_request_head`; reaching that limit is 431.
18. A method longer than every registered method that fills `max_request_head` (less any
    leading empty lines) gets 501, regardless of what follows. A head too large for any
    other reason is 431, including one for which the remaining limit is 17 bytes or fewer
    (the longest registered method is `UPDATEREDIRECTREF`).

What this connection costs a request, and what a waiting one holds, is measured in
[Performance](../performance.md#cortens-own-connection).

## Access logs

Set `.access_log(true)` on `App` to write one event for each response through the tracing
subscriber the app already uses. Under `serve`, feature `log` installs Corten's subscriber when
none is set; `router()` and `test()` do not install one. No new log format or dependency is
needed, and the subscriber's control-character escaping stays in force. It is off unless the app
sets it, in the app `corten new` writes too: many deployments already log each request at their
proxy, and a line costs every request (below).

```rust,ignore
let app = App::new(url::router()).access_log(true); // one line per response, target corten::access
```

The event is `INFO` with target `corten::access`. Its fields are `method`, `path` without the
query, `route` when a route answered (its pattern, such as `/items/{id}`), `status`, `bytes` and
`duration`. A route that matched and refused the request is named (its `400`, `405` or `500`);
an unknown URL's `404` names none, including a path an API's prefix holds that a route outside
the API matched, and a segment without the text its route writes after a parameter
(`/feeds/news.rss` for `/feeds/{name}.xml`). A tower layer that sends one request's clones to
several routes is logged with the last one matched. The status and bytes describe the final
response, after the host and cross-site
checks, the error page, a conditional `304`, compression, the app's tower layers and the router's
final HTTP handling (`HEAD` has zero body bytes, as do a `204`, a `304` and a `2xx` to
`CONNECT`, which opens a tunnel rather than sending content). `duration` is the elapsed time until that
response is ready, including the error page's waits, not the time to transmit the body.
`bytes` is the final body's known size, or the string `"stream"` when its size is unknown;
logging never consumes a stream or waits for it to close. A connection rejected before it
reaches the router, such as a head too large for the HTTP parser, has no access event.
An informational status that the HTTP/1 server replaces with an empty `500` is logged as that
`500`, with zero bytes: a final `100`, `102`, or `103`. For a `101` and for a would-be `CONNECT`
tunnel, the connection writes the same access event once it knows the wire status, with zero body
bytes: a committed switch is logged as `101`, and any other `101` with the status sent in its
place (`500`, or the `400` or `501` of [a refused switch](#websockets-and-relays)). Where a tower
service around the router replaces such an answer or changes its status, another server sends it,
or its connection fails before writing it, the event has the router's own status, as it has for
every other answer.
A response future dropped before its response is ready (a connection that ended, a timeout of
the app's own around the router) writes no line, and none is made up for it; once a response is
ready its line is written, and a later disconnect or a stream that fails does not change it.

A route an agent calls through a route tool
([Route-derived MCP tools](requests-and-forms.md#route-derived-mcp-tools)) is reached inside the
access log, which saw only the `POST` to the MCP endpoint. So the request that call sends its
route writes an event of its own, before that `POST`'s line: `INFO`, target
`corten::access::tool`, with `tool` (the tool's name), `method`, `path`, `route`, `status` and
`duration`, each the route's as above.

```text
INFO corten: tool call tool="alerts.delete" method=DELETE path="/alerts/7" route="/alerts/{id}" status=200 duration=310µs
INFO corten: request method=POST path="/mcp" route="/mcp" status=200 bytes=112 duration=402µs
```

It is no client request, so a count of requests by target `corten::access` leaves it out; a filter
such as `corten::access=info` takes both, and `corten::access::tool=off` leaves this one out.

An event with no `status` is a call that ended before its route answered: the endpoint's own
deadline passed, or the client left. The route may have done its work by then. An event with no
`route` is a path the API that holds it answered instead, as above. A call whose request is never
sent writes no event: a missing argument or one the tool does not have, or a path that is another
route's or no route's. Nor does a tool written as a closure, so log what it does in the closure.

An argument that fills a path parameter is in `path`, as it is in a client's line for that URL. One
that goes in the query or the body is in neither event.

An app with its own subscriber can filter or route `corten::access` as it does other tracing
targets, including on the line's fields (`corten::access[{status}]=info`). Filtering the target out
skips the line's clock reads and copies, but keeps the switch's wrapper; leaving the switch off
removes it.

A line took a parameter route from 13,098 instructions a request to 22,295.5 when last measured, on
2026-11-29 with Rust 1.100.0, Corten's subscriber writing to a sink
([design Choice 61](../design.md#choice-access-logs)). Writing the line to stdout comes on top: its
system call, and any wait when stdout is slow. With the switch off a request cost what it did before
the switch existed, within a dozen instructions.

## Host names

A request for a path takes its host and port from `Host`. When the request-target names its
own authority (host and optional port), that authority takes precedence over `Host`.
[RFC 9112 section 3.2.2](https://www.rfc-editor.org/rfc/rfc9112#section-3.2.2) requires this
for absolute-form targets; Corten also uses the authority of an authority-form target. A different
but valid `Host` does not change the requested host or by itself cause a refusal. The header
still has to pass the checks below. Without `Sec-Fetch-Site`, the write check compares
`Origin` with the requested authority. If a proxy puts an internal address there, the
check trusts that internal origin rather than the public one, and can refuse the app's own
browsers. Forward a path with the public `Host`, or an absolute URL with the public authority.

An app answers a request only when the requested host is `localhost` (or a name under it, such as
`app.localhost`), an IP address, missing (HTTP/1.0, a test's `app().test()`), or a name the app lists.
Any other name gets `421 Misdirected Request` before routing: no handler, middleware, caller
lookup or error page runs (at a route that says `unstaged` too;
[below](#a-route-outside-the-stages)). Otherwise a page on a name someone else controls could point that
name at this machine (DNS rebinding) and then use every route as its own origin, writes
included, since the browser treats the rebound page as same-origin. On loopback, where only this
machine can reach the app, that is the access model it would break, so the check is the default
rather than a setting to remember.

<a id="host-compatibility"></a>
The same check answers `400 Bad Request` to a request HTTP does not allow, whatever names the
app has and with `Policy::any_host()` too, and nothing of the app runs for it either. The
first two are what HTTP requires, and the last two are Corten's choice where HTTP leaves one:

1. an HTTP/1.1 request with no `Host` line, or a request with more than one, the same value or
   not, which [RFC 9112](https://www.rfc-editor.org/rfc/rfc9112#section-3.2) (3.2) requires;
2. a `Host` that is not a host and maybe a port, which it requires too: one with a user
   (`user@shop.example`), a path (`shop.example/x`), a space (`shop.example, other.example`),
   a port that is no number, or an IPv6 address with a zone (`[fe80::1%25eth0]`, which
   [RFC 9844](https://www.rfc-editor.org/rfc/rfc9844) took back out of a URI's host). Names
   joined by a comma alone (`shop.example,other.example`) are not refused: a comma is a
   character a host's name may hold
   ([RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-3.2.2), 3.2.2), so the value
   is read as one name, as it was before: the `421` unless the app answers to any host, and a
   subdomain where its end is under a name the app lists with a leading dot;
3. by Corten's choice: a `Host` with nothing in it, or a port alone, which HTTP lets a server
   read as its own default name (also beside a target that names its host, as in
   `GET http://shop.example/ HTTP/1.1` with `Host:`, where HTTP has a server ignore what `Host`
   says); an address in brackets that is not IPv6 (`[v1.fe80]`: the grammar has a place
   for an address of a later version, none is defined, and RFC 3986 asks for an error where
   the version is not known); and a target that names its host
   (`GET http://shop.example/ HTTP/1.1`, or a host alone) where that host and port are not
   what a `Host` is held to above: a user in it (`http://user@shop.example/`), which HTTP says
   a server should treat as an error, a port that is no number (`http://shop.example:abc/`),
   or an address in brackets that is not IPv6 or has a zone (`http://[v1.fe80]/`,
   `http://[fe80::1%25eth0]/`). The target's host is the one the request asks for, so the
   check reads it where it would read `Host`, and by the same rule;
4. by Corten's choice too, of the rest of a request-target, which HTTP says a server should
   answer with a `400` or a redirect when it is invalid: a byte outside ASCII in its path or
   query (`/café` from a client that sends it as typed; a browser sends `/caf%C3%A9`, which is
   answered), which no URI holds (Corten strips a fragment before the check reads the target,
   so `/spec#café` is answered as `/spec`), and `*` with any method but
   `OPTIONS`, the one it is for
   ([RFC 9112](https://www.rfc-editor.org/rfc/rfc9112#section-3.2.4), 3.2.4).

`OPTIONS *` asks what the server supports, and is answered `204 No Content` with an `Allow`
that lists the methods some route has a handler for, and `GET`, `HEAD` and `OPTIONS`, which
every app has; no handler runs, and the app's middleware sees it as it sees a `404`. The `Allow`
is on that `204` alone: a refusal of the same request (the `421`, the `400`, a middleware's
`429`) has none. A `CONNECT`
to a host and port (`CONNECT shop.example:443`), which asks for a tunnel, is held to the rules
above for `Host` and a target's host (a missing or invalid `Host`, or a target that is no host
and port, is the `400`), must name a port from 0 to 65535 (`CONNECT shop.example` and
`CONNECT shop.example:` are the `400`, as RFC 9110 9.3.6 asks). Without a [CONNECT handler](#connect-tunnels)
it gets `501 Not Implemented`, whatever host it names. With one, the app authorizes the target
and port; neither the `Host` line nor the target must be one of the app's names. A `CONNECT`
that Corten reads from a connection must use a host and port alone as its target. A path,
absolute URL or `*` gets `400` before a route handler runs. This CONNECT target rule does not
apply to requests constructed in process and sent directly to the router. Of what else the
parse lets through that no URI holds, a `|` or a `%` before no hex digits, and a host alone
with a method other than `CONNECT`, nothing is refused.

A CONNECT refusal closes. After a `400` or `421` for an ordinary request, the connection stays
open when the server knows where the request
ends, so the next one on the connection is answered (one whose body had not all arrived is
closed, as after any answer that leaves a body unread). A request-line that cannot be parsed at
all (a target that is not UTF-8) never reaches the check: the server answers its own bare `400`
and closes. A request with no `Host` is still answered when it is HTTP/1.0, and when Corten's
server did not read it off a connection: a test's `app().test()`, or a `Router` another
library's server calls as a tower `Service`, which answers for the requests it reads (every
other case above is a `400` there too). What reaches the server is what counts: a proxy that
speaks HTTP/1.1 to the app and passes on no `Host` for a client that sent none sends a request
that gets the `400`. nginx as [the deploy guide](deploy.md#nginx) sets it up is not
such a proxy. Run with that configuration (nginx 1.31.9, `proxy_set_header Host $http_host`,
the app with `HOSTS=shop.example`): for an HTTP/1.0 client that sends no `Host`, nginx writes
`Host: app`, the name of its `upstream` block, as the first line of an HTTP/1.1 request, and
the app answers that name with the `421`, as it did before this check refused anything; an
HTTP/1.1 client with no `Host` gets nginx's own `400` and the app is not asked; a client that
names `shop.example`, over HTTP/1.0 or HTTP/1.1, is answered. The first request
refused for each reason is logged, with its method, its path and the reason: never its query,
and of a `Host` or a target's host that is none only the name in it, without a user before or a
path after (no name at all where an `@` comes after a `/`, a `?` or a `#`, since which part is
the user cannot then be told; a name with a space in it is logged as sent). A method, a path or
a name longer than 200 bytes is given by its first 200 and its length, in that line and in the
`421`'s.

A deployed app lists the names it is served under, where the deploy sets `HOST` and `PORT`:

```sh
HOSTS=shop.example,.shop.example   # the domain, and (leading dot) every subdomain
```

or in code, `App::policy(Policy::new().host("shop.example"))`. When a proxy sends a path to
the app and rewrites `Host`, list the name it sends. A health check that calls the app by an IP address, or
by `localhost`, is answered as before, when it sends a `Host` line or speaks HTTP/1.0: a check
written by hand as `GET /health/live HTTP/1.1` with no `Host` is the `400` above. The first refused name is logged, so a deploy that forgot
its name says why it answers 421. An app served under names it cannot list in advance (each
customer's own domain) says `Policy::any_host()` (`HOSTS=*`) and checks them itself; its `Host`
is still read, for the `400` above. The check reads one header and compares it with a short
list; what it does not find there as written (a subdomain's own part, another host's name, any
name when the app answers to any) is also checked, and is taken only when every byte of it
passes; a name with a byte that does not is refused.

### A site for each customer's name

The app reads the name a request asks for twice: a middleware refuses a name that is no customer's,
which `any_host` leaves to the app, and an extractor gives a handler the customer whose name it is.
Both read it with one function, by the rule above: the target's own host first, then `Host`:

```rust
use std::{collections::HashMap, net::IpAddr, sync::Arc, time::Duration};
use corten::{
    answer::Anonymous,
    extract::FromRequestParts,
    http::{header::HOST, request::Parts, uri::Authority, HeaderMap, IntoResponse, Request, Response, StatusCode, Uri},
    prelude::*,
    security::Policy,
    Error,
};

#[derive(Clone)]
struct Customer { title: String }

/// Each customer by the name of their site, in lowercase. A real app fills it from its store.
#[derive(Clone)]
struct Sites(Arc<HashMap<String, Customer>>);

/// The name a request asks for, in lowercase, without a port or a last dot; `None` when it names
/// none. A `Host` this cannot read is an empty name, which no customer has, and not `None`.
fn asked(uri: &Uri, headers: &HeaderMap) -> Option<String> {
    let at = match uri.authority() {
        Some(target) => Some(target.clone()),
        None => headers.get(HOST)?.to_str().ok().and_then(|host| host.parse::<Authority>().ok()),
    };
    let name = at.map_or_else(String::new, |at| at.host().to_ascii_lowercase());
    Some(name.strip_suffix('.').unwrap_or(&name).to_owned())
}

/// Refuses a name that is no customer's. Like Corten's own check, it lets through `localhost` and
/// the names under it, an IP address (a health check's) and a request that names no host.
struct KnownNames(Sites);

impl Middleware for KnownNames {
    async fn call(&self, req: Request, next: impl Next) -> Response {
        let known = asked(req.uri(), req.headers()).is_none_or(|name| {
            let local = name == "localhost" || name.ends_with(".localhost");
            local || name.trim_matches(['[', ']']).parse::<IpAddr>().is_ok() || self.0.0.contains_key(&name)
        });
        if !known {
            return Error::status(StatusCode::MISDIRECTED_REQUEST).into_response();
        }
        next.run(req).await
    }
}

/// The customer whose name the request asks for; a 404 where it is no customer's.
struct Site(Customer);

impl FromRequestParts<Sites> for Site {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, sites: &Sites) -> Result<Self, Error> {
        let name = asked(&parts.uri, &parts.headers).ok_or_else(Error::not_found)?;
        sites.0.get(&name).cloned().map(Site).ok_or_else(Error::not_found)
    }
}

// It reads which site is asked for and nothing of who asks, so a `Public` handler may take it.
impl Anonymous for Site {}

#[corten::routes(state = Sites)]
mod url {
    #[route("/", get = home)]
    pub struct Home;
}

async fn home(Site(customer): Site) -> Public<String> {
    Public::new(Duration::from_secs(60), format!("{} status", customer.title))
}

fn app(sites: Sites) -> App<impl Middleware> {
    App::new(url::router(sites.clone())).policy(Policy::new().any_host()).middleware(KnownNames(sites))
}
# #[tokio::main(flavor = "current_thread")]
# async fn main() {
#     let sites = ["status.acme.example", "status.globex.example"].map(|name| {
#         (name.to_string(), Customer { title: name.split('.').nth(1).unwrap().to_string() })
#     });
#     let app = app(Sites(Arc::new(HashMap::from(sites)))).test();
#     let get = |path: &str, name: &str| {
#         let ask = app.get(&corten::Local::parse(path).unwrap());
#         if name.is_empty() { ask } else { ask.header(HOST, name) }
#     };
#     for (name, text) in [
#         ("status.acme.example", "acme status"),
#         ("status.globex.example", "globex status"),
#         ("Status.Globex.Example.:8443", "globex status"),
#     ] {
#         let page = get("/", name).await;
#         assert_eq!((page.status(), page.text()), (StatusCode::OK, text), "{name}");
#         assert!(page.headers()["cache-control"].to_str().unwrap().starts_with("public"), "{name}");
#     }
#     // No customer's name, at any address, one Corten's check takes and this cannot read included.
#     for name in ["evil.example", "status.acme.example.evil.example", "status.acme.example,evil.example", "acme%2eexample"] {
#         for path in ["/", "/nope", "/health/live"] {
#             assert_eq!(get(path, name).await.status(), StatusCode::MISDIRECTED_REQUEST, "{path} at {name}");
#         }
#     }
#     for name in ["", "localhost:3000", "acme.localhost:3000", "10.0.0.7:3000", "[::1]:3000"] {
#         assert_eq!(get("/health/live", name).await.status(), StatusCode::OK, "{name}");
#         assert_eq!(get("/", name).await.status(), StatusCode::NOT_FOUND, "{name}");
#     }
# }
```

1. The check is a middleware and not left to the handlers, so a route added later has it too. What
   goes through no middleware is answered at every name: a route that says `unstaged`
   ([below](#a-route-outside-the-stages)), so use that word only for an answer any site may read,
   an API's answer to a preflight, the `403` for a write another site sent, and what a layer around
   the app (`App::layer`) answers itself. In an app that serves [tunnels](#connect-tunnels) the
   check has to let `CONNECT` through, whose target is where the tunnel goes and not a name of the
   app's.
2. The name says which customer's page is asked for, never who asks: any client can send any name.
   What is private to a customer takes a `Caller` too, found to belong to that customer.
   `Policy::allow_origin` holds for the whole app, so an origin it lists may write to every
   customer's site. Where customers' sites share a parent domain, name session cookies `__Host-..`,
   or one site can set another's.
3. The name is the one that reaches the app. Behind a proxy that puts one name of its own in
   `Host`, every customer's request asks for that one, so have the proxy pass on the name it was
   asked for ([deploy](deploy.md#what-the-proxy-must-do)). Corten does not read
   `X-Forwarded-Host`, which any client can write: read it only in an app that no client reaches
   but through a proxy that replaces it.
4. A shared cache in front must have in its key the same name the app reads (what it is sent as
   `Host`, or the header of item 3), or it gives one customer's page to another's visitors. nginx's
   default key does not: it has the upstream's name. Where nginx sends `Host $http_host`, a location
   that caches pages takes `proxy_cache_key $scheme://$http_host$request_uri`; `$host` there can be
   another name than the one sent, in a request whose target names a host too.
5. An error page's request has no `Host`, so an error page that takes `Site` fails, and the visitor
   gets plain text. Give it the customer from the middleware, with `signal.provide`
   ([Error pages](#error-pages)); it is `None` where the name was refused, or the write was.

## The client's address

A handler that needs the visitor's IP address (to pass it to an API whose limits are per client,
or to limit by it itself) takes `ClientIp`:

```rust,ignore
async fn sign_up(req: Req, ClientIp(ip): ClientIp, form: Form<SignUp>) -> HtmlResult {
    accounts.create(&form, ip).await?; // the API counts each visitor on its own
    req.redirect(&url::Welcome)
}
```

Without a proxy it is the connection's peer. Behind one, every request comes from the proxy, which
names the client in `X-Forwarded-For`; the app trusts that header only from the proxies it lists,
where the deploy sets `HOST` and `PORT`:

```sh
PROXIES=10.0.0.0/8,fc00::/7   # an address, or a network, per proxy
```

or in code, `App::policy(Policy::new().proxy("10.0.0.0/8"))`. A request from a listed address is
followed back through `X-Forwarded-For`, right to left, to the first address that is not a proxy;
anything further left is whatever the client wrote, so it is never read. A request on a Unix socket
counts as from a proxy when the app lists any. Only `X-Forwarded-For` is read, which every common
proxy sets: a proxy sets one of it and `Forwarded`, and reading the other would take what a client
wrote there. List only the addresses requests reach the app from through the proxy: a client that
can reach the app directly from a listed address can name any address it likes.

`ClientIp` tells who is asking, so a `Public` handler cannot take it, and an answer that read it is
private like one that read a `Caller`. Unlike a `Caller` it is not in the page's key: a write that
passes the address on answers with its own page, and the runtime draws it although the page the
form is on never read the address. An element of the layout that draws from the address (a link
only the office network sees) is marked `page`, so that each page sends its own
([The document](views.md#the-document)). A handler that only passes the request on to another server
reads the address from its [`RelayRequest`](#relays) instead, which leaves that server's
`Cache-Control` as it is. Where the address cannot be known (a Unix socket and no
proxy, a listener of the app's own whose address is not a socket address, a test's request
without `.peer(..)`), `ClientIp` is a 500 that says why and `Option<ClientIp>` is `None`. A test
gives the request an address with `.peer(ip)` ([Testing an app](#testing-an-app)). The peer is at hand while
the request's own future runs, so a layer of the app's own that hands the request to another task
(`tower`'s `Buffer`) leaves it unknown past that layer.

## Tasks

Work that is not a request's (a refresh loop on a timer, a queue consumer, a supervised child
process, a periodic flush) is a task of the app's, an async function of a `Signal`:

```rust,ignore
async fn refresh(quotas: Quotas, signal: Signal) {
    let mut every = corten::time::interval(Duration::from_secs(120));
    every.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            biased;
            _ = signal.aborted() => return,
            // Given the signal: it stops its slow reads there, and still finishes its journal write.
            _ = every.tick() => quotas.refresh(&signal).await,
        }
    }
}

let app = App::new(url::router(quotas.clone())).task("refresh", move |signal| refresh(quotas, signal));
corten::serve(app).await
```

Three things in the loop matter. `biased` polls the signal first, so no run starts once shutdown
has begun (`select!` otherwise picks among ready branches at random). A run in progress is
outside that `select!`, so the signal reaches it only if the run takes it: a step that can take
longer than `App::shutdown_grace` (a remote read with a 10 s timeout, a page of 25 calls) races
its slow awaits against `signal.aborted()` and returns at the first, where its writes are whole.
Corten does not race the whole step for it: a step dropped mid-write leaves half a write, and only
the step knows where it can stop. A task still running at the end of the grace is ended anyway.
With `MissedTickBehavior::Skip` a run that took longer than the interval is followed by one late
run, and then the interval's marks again: the default, `Burst` (Tokio's too), runs once for each mark
missed, back to back.

`serve` starts the tasks once it listens; `app.test()` and `app.router()` start none, so a test of the app does
not run them. On Ctrl-C or `SIGTERM` the signal aborts with `Abort::Shutdown` first, then live
streams end and the listeners close, and `serve` returns once requests in progress and the
tasks have finished, waiting for the tasks up to `App::shutdown_grace` (5 seconds unless set),
and then, within the same grace, for work handlers finish ([`Signal::finish`](cancellation.md#work-that-must-finish)).
A task still running then is ended and logged by name, so a stuck one cannot hold the process,
and so is one that panics; whether to restart it is the app's choice. A task that returns before
shutdown began (it could not reach its database, or gave up) is logged by name as well
(`corten: task "pricing worker" returned before shutdown began`), so the log tells a task that
stopped from one that runs. A task the configuration turns off is not registered at all (the task
does not read the configuration and return), and a task with work to do once (warming a cache
after the app listens) waits for the signal when it is done (`warm(&cache, &signal).await;
signal.aborted().await`), so only a task that stopped early is logged. The builder chain ends
before the switched tasks:

```rust,ignore
let app = App::new(routes).middleware(Stamp).area::<Admin>(admin).task("sales", sales);
let app = match config.pricing_worker {
    Some(settings) => app.task("pricing worker", move |signal| worker::run(settings, signal)),
    None => app, // the app's own log line says the worker is off
};
```

Work that must finish before the first request (a migration) is done before `serve`, not in a task.

### A queue a request fills

A worker for jobs that requests queue (a batch to price, a file to import) claims a job, works
it, and waits for the next. The queue (a claim with a lease, `FOR UPDATE SKIP LOCKED`, its renewal,
putting back the claims of a worker that died) is the app's storage and its SQL, kept in a module
of the app's own that every worker shares. The loop around it is a task:

```rust,ignore
async fn worker(jobs: Jobs, queued: Arc<Notify>, signal: Signal) {
    while !signal.is_aborted() {
        let wait = match jobs.claim().await {
            Ok(Some(job)) => {
                // A block of its own, so the work (and a connection it holds) is gone before
                // `finished`.
                let outcome = {
                    let work = jobs.work(&job); // made once: `select!` below would start it again
                    tokio::pin!(work);
                    let mut renew = interval(Duration::from_secs(2));
                    renew.tick().await; // the first tick is at once, and the claim is new
                    loop {
                        tokio::select! {
                            biased;
                            _ = signal.aborted() => break Outcome::Released,
                            done = &mut work => break Outcome::Done(done),
                            _ = renew.tick() => {
                                // One that fails or stalls keeps the lease it has (30 s).
                                if let Ok(Ok(false)) = timeout(Duration::from_secs(1), jobs.renew(&job)).await {
                                    break Outcome::LeaseLost;
                                }
                                renew.reset(); // the next a whole period after this one ended
                            }
                        }
                    }
                };
                jobs.finished(&job, outcome).await; // released for the next process, or put back
                continue;
            }
            Ok(None) => Duration::from_secs(1), // jobs another process queued
            Err(error) => {
                tracing::warn!(%error, "claiming a job");
                Duration::from_secs(5)
            }
        };
        tokio::select! {
            biased;
            _ = signal.aborted() => return,
            _ = queued.notified() => {}, // the handler that queues a job calls `notify_one()`
            _ = sleep(wait) => {},
        }
    }
}
```

The job's work races the signal here, unlike a step above, because each write it makes is whole
(a transaction) and doing the job again is harmless: dropping it releases the claim, and the next
process prices the batch again. Work whose writes are not like that takes the signal instead.
`finished` and every write the work makes are fenced by the claim (`WHERE claimed_by = $1`), so a
worker whose lease ran out, after a lost renewal or between its last one and `finished`, writes
nothing, and the worker that holds the lease now writes the result. A job that failed and is put
back waits in the queue's SQL (a `run_after` the claim filters on, later with each attempt), not
in the loop, so one that fails at once is not claimed again at once. The idle wait is a `sleep`
from now, not an interval, which would tick at once after a long job. A test runs the task on a
paused clock with a signal from `Signal::task()`, whose `Shutdown::begin` aborts it as `serve`
does, and checks the job is released at once.

### On a schedule

A job at a mark on the clock (hourly at :15) is an interval that starts there; jobs that must not
overlap (they share a lock) are branches of one task's loop, which runs one at a time, and the
loop keeps what each did for the app's status page:

```rust,ignore
const HOUR: Duration = Duration::from_secs(3600);

/// The next time the clock (UTC) is `past` a multiple of `period` (`past` under `period`).
fn next_mark(past: Duration, period: Duration) -> Instant {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let into = (now + period - past).as_nanos() % period.as_nanos();
    Instant::now() + period - Duration::from_nanos(into as u64)
}

async fn models(models: Models, status: Status, signal: Signal) {
    let mut hourly = interval_at(next_mark(Duration::from_secs(15 * 60), HOUR), HOUR);
    let mut recheck = interval(Duration::from_secs(5 * 60)); // the first tick is at once
    hourly.set_missed_tick_behavior(MissedTickBehavior::Skip);
    recheck.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        let job = tokio::select! {
            biased;
            _ = signal.aborted() => return,
            _ = hourly.tick() => Job::Refresh,
            _ = recheck.tick() => Job::Recheck,
        };
        let (started, clock) = (SystemTime::now(), Instant::now());
        let outcome = match job {
            // Given the signal: its slow reads stop there, where its writes are whole.
            Job::Refresh => models.refresh(&signal).await,
            Job::Recheck => models.recheck().await,
        };
        let ran = Ran { started, took: clock.elapsed(), outcome };
        status.lock().expect("never poisoned").insert(job, ran);
    }
}
```

`App::task`'s documentation has it whole, run on a paused tokio clock (`start_paused`): three
hours in which each refresh is an hour after the last, at :15, and a refresh that overruns the
recheck's marks is followed by one recheck, not one for each; a test of an app's own schedule does
the same. Daily at 03:30 UTC is `next_mark(HOUR * 7 / 2, 24 * HOUR)`. Jobs in separate tasks that
must not overlap share a `tokio::sync::Mutex`.

The loop and the `Mutex` hold within one process. An app that runs as several (a blue/green or
rolling release while the old and the new both run, an app scaled out) runs each of its tasks in
each of them, so each runs the schedule. A lock does not fix that: the instance whose tick comes a
second after another's run ended finds it free and runs the job again. A job that must run once
across them claims its run in the store they share, a row for the job and the mark the run is for,
and runs only where the claim added the row:

```rust,ignore
const MINUTE: Duration = Duration::from_secs(60);

/// The mark a tick is for: the nearest `past + k * period` on the wall clock to when the tick was
/// due (`tick()` returns that), the same in every instance whose tick for it came early or late.
/// `now` is the task's wall clock (below).
fn mark_of(now: SystemTime, due: Instant, past: Duration, period: Duration) -> i64 {
    let at = now - due.elapsed();
    let at = at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    let (past, period) = (past.as_secs() as i64, period.as_secs() as i64);
    past + (at - past + period / 2).div_euclid(period) * period
}

/// Whether this instance runs `job` for `mark`: the first to claim it does, the others skip it.
/// `CREATE TABLE job_runs (job text, mark bigint, PRIMARY KEY (job, mark))`. `db` is the pool, or
/// a transaction's connection.
async fn claim(db: impl PgExecutor<'_>, job: &str, mark: i64) -> sqlx::Result<bool> {
    let added = sqlx::query("INSERT INTO job_runs (job, mark) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(job)
        .bind(mark)
        .execute(db)
        .await?;
    Ok(added.rows_affected() == 1)
}
```

`mark_of` takes the wall clock's time rather than reading it, since a test on a paused tokio
clock (`start_paused`) does not move the wall clock, and every tick would land on the first mark.
Every interval under a claim starts on the clock's marks, so all instances tick on the same ones:
`recheck` above starts at once, and under a claim it starts as `hourly` does,
`interval_at(next_mark(Duration::ZERO, 5 * MINUTE), 5 * MINUTE)`. Started when each process did,
two instances that tick either side of half a period name adjacent marks, and both run it seconds
apart. In the loop (the task given the pool, a wall clock `wall: impl Fn() -> SystemTime` that is
`SystemTime::now` in the app and, in a test on a paused clock, the time the test started plus
`Instant`'s elapsed time since, and `Job` a `name()` for its row), each tick gives when it was
due, and the job runs only when its claim says so:

```rust,ignore
let (job, mark) = tokio::select! {
    biased;
    _ = signal.aborted() => return,
    due = hourly.tick() => (Job::Refresh, mark_of(wall(), due, 15 * MINUTE, HOUR)),
    due = recheck.tick() => (Job::Recheck, mark_of(wall(), due, Duration::ZERO, 5 * MINUTE)),
};
// Raced with shutdown: a claim waiting for a connection would outlast the grace.
let claimed = tokio::select! {
    biased;
    _ = signal.aborted() => return,
    claimed = claim(&pool, job.name(), mark) => claimed,
};
match claimed {
    Ok(true) => {} // run it, as above
    Ok(false) => continue, // another instance has this one
    Err(error) => {
        tracing::warn!(%error, "claiming a run"); // the schedule goes on; this run is skipped
        continue;
    }
}
```

The claim gives at most one run for each mark. An instance that claims a run and stops before it is
done or fails (a deploy's shutdown, a crash, an error) leaves that run undone; a job that must not
miss one records what it finished, and the next run takes up what the last left, as the queue above
does. The table gains a row per run, so a prune of old marks belongs in the job. Each mark runs at
most once whatever the clocks say, since each instance names its own tick's mark. A clock ahead of
the others runs each mark early by as much, and when the instance that runs changes (one with a
faster clock starts, or it stops), the time between two runs is a period less or more that skew; a
skew near a period puts two runs moments apart. Keep the clocks in sync (NTP), which a short period
needs most. Across a release the claim holds only while the old and the new both claim and name the
job and its marks alike: the release that brings the claim in, or renames a job or moves its marks,
runs it in both while they overlap, so it goes out with the old drained first.

A claim keeps apart runs of one job for one mark, and nothing else: one job's run that overran its
period overlaps the next, and two jobs kept apart by one loop or one `Mutex` (the refresh and the
recheck above) run at once on two instances. Jobs that must not overlap, across instances, take one
lock for all of them before they claim, and a busy lock skips the tick with its mark unclaimed: a
mark whose every tick meets another job's run (jobs in separate tasks, every instance ticking while
it runs) is run nowhere, so a job that must not miss one records what it finished, as above. For
work of seconds that is the advisory lock in [Work that must not run twice at
once](requests-and-forms.md#work-that-must-not-run-twice-at-once), with the timeouts it sets there,
and the claim and the job's writes run on the lock's transaction (`held.conn()` in place of the
pool), so the job holds one connection and a run that fails rolls its claim back with it. Then an
instance whose tick for that mark comes later may run it again: the failed run's database writes
went with its claim, a call outside the database did not. For work of minutes it is the queue's
leased claim, renewed while the work runs.

Each instance's status (the map above) holds only the runs it claimed, so behind a load balancer
a status page shows a different last run from each. Status shown across instances is kept in the
shared store too: the run's row, given when it started, how long it took and how it ended.

Limits, which are the app's to handle:

1. The interval keeps time on the monotonic clock, which a change of the wall clock does not move
   and some systems stop while asleep (a laptop): after such a jump its marks are off the clock's
   until the interval is made again from `next_mark` (when a tick comes a period late, say).
2. The next run's time, for a status page, is worked out the same way; the interval does not
   say.
3. UTC marks are the same local marks only in zones a whole number of hours from UTC. A wall time in
   a zone with daylight saving time (daily at 03:30 where the server is) takes a time-zone library
   (jiff, chrono-tz).

Corten has no scheduler of its own: a task and `corten::time`'s intervals are the one way.

## Health

`/health/live` answers while the process runs; `/health/ready` runs the app's check
(`App::ready`), so a load balancer or Kubernetes sends an instance no traffic while what it needs
is down. A check that has not answered in 800 ms is dropped and `/health/ready` answers
`unavailable`, inside Kubernetes' one-second probe timeout, and one warning is logged until it
answers again; `App::ready_within(d)` changes the limit, kept under the probe's own timeout.
The `200` sends `Cache-Control: no-store` by default; it is a plain header, so a staged middleware
that rewrites `Cache-Control` or adds a CDN's own caching header can change what caches do with
it. The `503` is a `NoStore` answer and Corten's own failure, so it goes out `private, no-store`
with no CDN caching header whatever a middleware writes on it, as does the error page a browser
gets in its place.

With a database, set the pool's wait for a connection well under the app's deadline
(`App::deadline`): sqlx's `acquire_timeout` and Corten's deadline are both 30 seconds by default,
so with the database down every page that reads it waits the whole deadline and the visitor learns
nothing sooner. `PgPoolOptions::new().acquire_timeout(Duration::from_secs(5))` fails those pages
in 5 seconds. The readiness check needs no timeout of its own:

```rust,ignore
let pool = db.clone();
app.ready(move || {
    let pool = pool.clone();
    async move { sqlx::query("SELECT 1").execute(&pool).await.is_ok() }
})
```

<a id="sqlx-pool-sweep"></a>
**On SQLx 0.8, turn off the pool's two limits.** A task of the pool wakes every 10 minutes by
default to close connections past `idle_timeout` or `max_lifetime`. In SQLx 0.8 a connection given
back at that moment can make it read a wrapped count and loop without end, which holds one of the
server's threads at 100% CPU until a restart. With both limits off the task never starts. This
checks the same limits as a connection is taken:

```rust,ignore
use sqlx::{Connection, postgres::PgPoolOptions};

let db = PgPoolOptions::new()
    .acquire_timeout(Duration::from_secs(5))
    .idle_timeout(None)
    .max_lifetime(None)
    .test_before_acquire(false) // the ping below, after the limits
    .before_acquire(|conn, was| Box::pin(async move {
        if was.idle_for > Duration::from_secs(600) || was.age > Duration::from_secs(1800) {
            return Ok(false); // closed, and a new one opened in its place
        }
        conn.ping().await.map(|()| true)
    }))
    .connect(&url)
    .await?;
```

An idle connection past a limit stays open until a request takes it, so the pool can hold
`max_connections` open through a quiet night. The two calls about `before_acquire` can go where
nothing needs the limits, as with a SQLite file: SQLx then pings each connection as it is taken and
replaces one that fails. Keep them for a database server. SQLx advises retiring connections, since
a session's memory there can grow, and behind a proxy that drops a quiet connection without a
word, the ping waits out `acquire_timeout`.

SQLx 0.9.1 fixes the loop and needs Rust 1.94; an app on `corten-cluster` shares its SQLx 0.8
([Choice 51](../design.md#choice-msrv)).

## Data

Persistence belongs to the app. Put its pool or other database handle in the app state and give
that state to the routes. The app owns the migrations, models, queries and transactions. Corten
does not own a database connection or a schema.

### Read and render

A read follows the request path: the handler takes the state it needs, asks the app's store or
driver for committed data, builds the view data, and renders with `req.page`. The auction example
keeps its `Store` in `Auction`, whose `refresh` reads a lot from it into the in-memory room after a change,
and `lot_page` renders a lot's standing from that room; the listings example reads a feed backed by Postgres, builds `Line` values, and passes
them to `page::page`.

```rust,ignore
let feed = cluster.feed(&at.seller).await.map_err(unavailable)?.ok_or_else(Error::not_found)?;
let (shown, total) = feed.read(|rows| (rows.values().take(SHOWN).cloned().collect(), rows.len()));
let lines: Vec<Line> = shown.iter().map(|listing| Line::new(t, listing)).collect();
req.page(page::page(&req, &at.seller, &instance.name, &lines, total, false, t))
```

The store or driver error is an `Error` returned with `?`. Corten turns that failure into the
request's answer: an error page for a page or patch, or the JSON failure for a data or API request.
If the database is used while identifying the caller, return `Refused::unavailable(error)` instead.
That is the 503 unidentified answer, not a sign-in redirect. `auction-room` does this in its
`session` function when its session query fails.

### Write and redirect

Keep the check and the write in one transaction. Store a `SubmitKey` with a write that belongs to
one submission, so a lost answer or a retry is answered once. The form and the retry rules are in
[Requests and forms](requests-and-forms.md#forms).

```rust,ignore
async fn save(req: Req, State(db): State<PgPool>, Form(input): Form<OrderInput>) -> HtmlResult {
    let mut tx = db.begin().await?;
    record_cost(&mut tx, &input.order, input.submit.as_str()).await?;
    tx.commit().await?;
    req.redirect(&url::Order { id: input.order.id })
}
```

The example's `store.bid` starts `BEGIN IMMEDIATE`, checks the submit key and lot state, inserts
the bid, updates the lot version, and calls `tx.commit()`. For a Postgres feed, the same boundary
is `corten_cluster::begin`, changes on `write.conn()`, and `write.commit(&changes)`: the database
rows and the feed outbox write commit together.

Validation is not a database failure. Add field messages to `Errors` and answer with
`req.invalid(&errors, form, page)`. Corten answers those errors per request mode: a 422 form
patch, a page for a browser without JavaScript, or a Problem Details response for JSON. After a
successful write, use `req.redirect` so reloading the destination does not submit the write again.

### Cancellation and live data

When the client leaves or the request deadline passes, Corten drops the handler future, so an
in-flight query awaited by the handler is dropped with it. A query running in another task is not
reached by that drop; use the request `Signal` as described in
[Cancellation](cancellation.md#work-that-must-finish). That guide also explains the caveat:
session state left on a pooled connection, such as a Postgres advisory lock, `SET` without
`LOCAL`, or a temporary table, returns with the connection and must be cleared or the connection
closed before another request uses it.

When a write must be visible to a feed, observe the committed path, not an in-memory value. The
[live-data guide's committed write path](live-data.md#rows-feeds) describes `Write::commit`: the
database change and outbox row commit together, then the feed observes the committed change and
clients receive its snapshot or patch.

### Testing and library choice

For database tests, use the app's pool or connection in the app state and follow the existing
[database testing subsection](#with-a-database). A fresh database per test is the preferred
choice when the test needs the handler to open its own transaction; a transaction rolled back by
the test is useful when the code under test accepts the test connection.

Corten will not ship an ORM or a database dependency in `corten`. The app may use SQLx, Diesel,
SeaORM, rusqlite, tokio-postgres, or another Rust library. Corten only sees the handler's future,
its result, and the request boundary. This is the app-owned Persistence surface in the
[architecture table](../architecture.md#what-belongs-in-the-framework) and the decision recorded
in [Choice 89](../design.md#choice-background-work-app). Revisit that decision only if its stated
signal changes: repeated app demand for one Corten-owned integration contract, or a request-path
guarantee that an external integration cannot keep.

For an end-to-end example, read [`examples/auction-room`](../../examples/auction-room/README.md):
it follows state, reads, a transactional `SubmitKey` write, errors, and live updates in one app.
Its README points to [`smoke.mjs`](../../examples/auction-room/smoke.mjs) as its browser test, and
CI runs that test after building the example. For a multi-instance Postgres and feed path, see
[`examples/listings-feed`](../../examples/listings-feed/README.md).

## Testing an app

A test asks the app as a browser would, through every middleware, area and error page and
without a socket: `app().test()` is a `corten::testing::Client`, and `corten new`'s tests use it.

```rust,ignore
let app = app().test();
let home = app.get(&url::Home).await;
assert_eq!(home.status(), 200);
let greeting = app
    .post(&url::Home)
    .mode(Mode::Action)
    .field(GreetForm::FIELDS.name, "Ada")
    .await;
assert!(greeting.text().contains("Hello, Ada!"));
```

What it sends is what the app's own pages send, typed the same way:

1. The address is a route, or a `Local` path a test read from an answer (`answer.location()` after
   a redirect, an asset's URL in a page) or names on purpose: `Local::parse("/nope")` for the error
   page, a path Corten serves that has no route (`corten::pwa::MANIFEST_PATH`, `/health/ready`),
   or what a browser writes that a link does not. A route's address written as text does not
   compile.
2. A form is `.post(&route)` with `.field(name, value)`: the name is the form's `FieldName` and the
   value its type's (`5` for a `u32`, `Condition::Mint`, text for a `String` or an `Entry`). A
   value the type cannot hold goes through the name made untyped: a word the form refuses
   (`.field(f.condition.untyped(), "mint")`), the blank an empty number input sends. A form with
   nothing filled is `.post(&route)` alone. A list is one `.field` for each item
   (`.field(f.pick, 0).field(f.pick, 2)`), and the value of a `#[fields(map)]` key is text
   (`.field(f.counts.at(&sku), "3")`). A `GET` has no fields; its query is the route's, and a
   GET form's checkbox (`?mine=on`, where a link writes `true`) is a `Local`.
3. A request asks for HTML as a browser's page load does. `.mode(Mode::Action)` asks as the
   runtime's `data-patch` submit does, `Mode::Navigation` as its link, `Mode::Data` as a client
   that wants JSON. So the same form posted without `.mode(..)` is the browser without JavaScript:
   in a test (a debug build) a handler that answers it with a patch, or with a page at a path with
   no `GET`, gets a 500 that says why ([Where a form posts](requests-and-forms.md#where-a-form-posts)).
   `Mode::Action` sends `Prefer: corten-draws=whole` as the runtime does, so a write that answers
   its own page (`req.page(..)`) is answered with the whole document, layout and layout reads
   included ([Choice 66](../design.md#choice-write-own-page-whole)). To ask as a runtime from before
   that, which is answered with `<main>`, add
   `.header(HeaderName::from_static("prefer"), "corten-draws=main")` (`corten::http::HeaderName`):
   a preference the test sets is sent first, and the first is the one read.
4. `.cookie(name, value)` sends a cookie (`answer.cookie(name)` reads one an answer set),
   `.header(name, value)` any other header, `.peer(ip)` the connection's address
   ([`ClientIp`](#the-clients-address)), and `Client::call(method, &route).body(type, bytes)` a body that
   is not a form (JSON, a multipart upload).

The answer is read to its end: `status()`, `headers()`, `text()`, `bytes()`. No server sent it, so
its headers are the app's alone: it has no `Content-Length`, which the server writes from the body
(only a `HEAD`'s has one, from the router, or an answer whose handler set it), and its length is
`bytes().len()`. A live stream has no end, so a test reads one an event at a time, with the same
client that sends the change it waits for:

```rust,ignore
let mut live = app.get(&url::RoomLive { id: 1 }).stream().await;
app.post(&url::Room { id: 1 }).field(Say::FIELDS.text, "Hello").await;
let event = live.next().await.expect("an event");
assert_eq!(event.id(), Some("1")); // the fragment's cursor
assert!(event.text().contains("Hello"));
```

`next()` waits five seconds for an event, or what `.timeout(duration)` says, and gives `None` when
the stream ended. One that times out, breaks or is not an event stream fails the test and says why.
The wait follows Tokio's clock, so under `#[tokio::test(start_paused = true)]` it takes no time.
An event's `name()` is its type, and with the `json` feature `json()` reads data that is JSON.
Dropping `live` closes the stream, as leaving the page does. To connect again as a browser does, send the last id:
`.header(HeaderName::from_static("last-event-id"), "1")`.

The test client starts none of the app's tasks, so a test of a task runs its function itself with
`Signal::task()`.
Test handlers through the app so their extractors get the same context as in production.
`Signal`, `Req`, `Nonce`, body extractors, `RelayRequest`, `ClientIp` (including
`Option<ClientIp>`), `Option<ClientZone>`, and a requested `Upgrade` answer 500 and log what is missing if the request
skips the stages that supply their context. The 2 MiB body limit is an app default, not a
fallback for a request with no staged signal. `Nonce` also rejects under `App::api`, where
there is no CSP nonce slot. [Middleware that edits a request](#your-own-middleware) should preserve its
extensions; rebuilding it without them can lose this context.
`corten check` runs `cargo test`, so it runs every test that is not `#[ignore]`d. A test is a
debug build, so a page it asks for that renders a component its area does not get, or one the
app does not list, answers 500 with why in the error page's `failure.detail()`, which the error
page `corten new` writes shows (so a status assert that prints the body names the component), and
prints it to stderr too: a test that asks for each screen (a step behind a query string included) checks them
all. A component no test draws is not missed for that: before the tests, `corten check` fails,
naming the file and line, for a component with a stylesheet, script or view that no array names
(`pub const COMPONENTS: &[corten::Component] = &[..]`, `.components(&[..])` or a `vec![..]` passed to
it), by its name or a `use .. as` one, in its own crate or in a workspace member that depends on
it, directly or through another, so an app may list a shared crate's component, whether the check
runs at the root or in one member's directory. It reads each target's root and the files its
`mod x;` declarations name (not one only a test build has, a file `include!` brings in or a
module a macro declares), and any array outside markup and a
component's body counts as a list, so a name in an unrelated array can hide a missed one; a class
array in markup (`class={[Row, Selected]}`, a look's `[Tile, Raised]`) lists nothing. Which pages
get a listed one stays the app's choice, which a drawn page checks.

An app that calls another service over HTTP points it, in a test, at a stand-in started on a
local port. The stand-in is the other service, not the app, so it keeps none of the app's
defaults (its headers, CSP, shutdown) that the service does not have: it is a server of the
test's own, here axum's as a dev-dependency (`axum = { version = "0.8", default-features = false,
features = ["http1", "tokio"] }`, and `"json"` for a stand-in that reads or answers
`axum::Json`), since Corten depends on no web framework
([design Choice 21](../design.md#choice-own-extractors)):

```rust,ignore
let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
let origin = format!("http://{}", listener.local_addr().unwrap());
let stand_in = axum::Router::new().fallback(platform).with_state(calls.clone());
tokio::spawn(async move { axum::serve(listener, stand_in).await.unwrap() });
let app = app(Config { platform: origin }).test();
```

### Accessibility

`html!` refuses a name a screen reader would drop: `aria-label` or `aria-labelledby` on a
`<div>` or `<span>` with no `role`, or on an `<a>` with no `href`, does not compile, and neither
does an `<a>` named that way whose `href={..}` is an `Option` (a previous link at the first item),
which is no link when it is `None`. Name such a link by text in it,
`<span class={VisuallyHidden {}}>"Previous shipment"</span>`, which stays when the `href` does not.
(The rule is in [views](views.md#accessible-names).)

The rest (contrast, a scroll region a keyboard cannot reach, a missing label) is an audit's to
find in a browser. A page's CSP requires Trusted Types, so an audit script is not added to the page
as a `<script>` (Playwright's `page.addScriptTag` fails with "This document requires
'TrustedScript' assignment"), and the page's CSP need not be bypassed either: evaluate the script
in the page instead, which the CSP does not cover.

```js
import { readFileSync } from "node:fs";
const axe = readFileSync(new URL(import.meta.resolve("axe-core/axe.min.js")), "utf8");
await page.goto(url);
await page.evaluate(axe); // not addScriptTag, and no bypassCSP
const { violations, incomplete } = await page.evaluate(() => globalThis.axe.run());
```

Read `incomplete` too: axe puts some findings there that it could not decide alone (a prohibited
name on an element that also has text, a contrast over an image).

That runs in Chromium, Firefox and WebKit (axe-core 4.14 with Playwright 1.64, measured on the
ui-gallery's pages). Open each dialog, popover and menu before an audit, since what is closed is
not checked.

An audit reads the page and presses no key. A widget's keys (a menu's or the tabs' arrow keys,
Home, End, Escape) are a browser test's to press, with the browser's own keyboard (Playwright's
`page.keyboard.press`), as [`examples/ui-gallery/smoke/`](../../examples/ui-gallery/smoke) does
for every key corten-ui's scripts handle and for Enter and Space on a menu's items. A checker
that dispatches key events from a script in the page tests only what scripts do with them: what
the browser does with a key itself (Escape closing a popover, Tab staying in a modal `<dialog>`)
does not answer a dispatched event, so the platform's own elements read as broken. UI SDK's
`checkPattern` is one (`@ui-sdk/core` 0.1.0-beta.16, run on the ui-gallery's pages in Chromium
159 on 2026-11-23): it found no fault in corten-ui's tabs, choice group and combo box, and
reported a popover menu that Escape does not close and a modal `<dialog>` that Tab leaves,
neither of which a pressed key reproduces, and each `<details>` as no disclosure, for having no
button with `aria-expanded`.

### In a browser

A link or a form the runtime follows changes the address when the page's answer is in, where the
browser lets a navigation say when its address changes (the Navigation API's `precommitHandler`),
and when the navigation starts where it does not; either way, before the new page is drawn. A
browser test that waits only for the address (Playwright's `page.waitForURL`) can read the page
it left: wait for something the new page draws as well (its heading, a row it lists).

```js
await page.getByRole("link", { name: "Orders" }).click();
await page.waitForURL("**/orders");
await page.getByRole("heading", { name: "Orders" }).waitFor(); // the new page, not only its address
```

### With a database

Corten has no database layer; the app's driver (sqlx, say) owns the connection, and tests follow
from how the app's code takes one. Code that writes takes the connection it writes on rather than
the pool, so a test can hand it a transaction:

```rust,ignore
// The app's write: a transaction in a handler, a test's transaction in a test.
pub async fn record_cost(db: &mut PgConnection, order: &Order) -> sqlx::Result<()> { .. }

async fn save(State(db): State<PgPool>, Form(order): Form<Order>) -> HtmlResult {
    let mut tx = db.begin().await?;
    record_cost(&mut tx, &order).await?;
    tx.commit().await?;
    ..
}
```

Then pick one of two ways to keep tests from leaving rows behind:

1. **A fresh database per test**: `#[sqlx::test]` (sqlx's `migrate` feature) creates one with the
   role in `DATABASE_URL`, which must be allowed to create databases, applies `./migrations`
   (`migrator`, `fixtures` or `migrations = false` for a schema the app does not own) and gives
   the test a pool or a connection; a passing test's database is dropped, a failing one's is kept
   for a look and dropped by the next run. Code that commits is tested as it runs, and tests do
   not see each other's rows. This is the one to reach for, and the one a handler test needs: a
   handler opens its transaction from the pool, so the test builds the app's state with the test's
   pool and asks `app(shared).test()` as above.
2. **A transaction per test, rolled back**: `let mut tx = pool.begin().await?;`, the code under
   test given `&mut tx` (its own transactions become savepoints), the result read on `tx`, and
   `tx` dropped or rolled back at the end. This works against a shared database (a dev copy) but
   cannot test code that commits on its own connection, and tests that write the same rows can
   deadlock under cargo's parallel threads (Postgres `40P01`). Tests
   that write the same rows take one lock first, `SELECT pg_advisory_xact_lock(hashtext('stock'))`
   on `tx`, released with the transaction.

`corten check` runs `cargo test` alone, so a test that needs a database the machine may not have is
`#[ignore = "needs DATABASE_URL"]`, and the app's CI runs `cargo test -- --ignored` with a
database. Such a test reads `DATABASE_URL` and fails with that name when it is missing rather than
panicking somewhere later.

The app is a library (`corten new` writes the routes, handlers and `app()` in `src/lib.rs`, and a
`main.rs` that only serves it), so a test target of its own, `tests/db.rs`, an example and a
second binary all reach the app's code. `cargo test --test db -- --ignored` runs the database tests
and nothing else. Something that calls a live service and writes files (a fixture recorder) is not
a test: make it an example (`examples/record_fixtures.rs`, run with `cargo run --example
record_fixtures`) or a binary, so no `cargo test` run, `--include-ignored` or not, starts it. An
app made before `corten new` wrote `src/lib.rs` (its modules declared in `main.rs`) moves them and
`app()` there; a module declared in both files is a second copy of its components, which fails
to build.

## Your own listeners

`corten::serve(app)` is `corten::serve_on(corten::listeners(3000).await?, app)`: `listeners(3000)`
binds `HOST`:`PORT` (both loopback addresses without `HOST`, port 3000 without `PORT`), and `serve_on` serves the app on anything
that implements `corten::Listener`, with `serve`'s shutdown across all of them
(tasks told, live streams ended, every listener closed and drained, tasks waited for). A Unix
socket, or a socket a supervisor hands over, is a listener of the app's own.
Each of `listeners`' sockets asks the system to queue 1,024 connections that finished their
TCP handshake but have not been accepted for each CPU the process may use, rather than the
standard library's 128 ([design Choice 34](../design.md#choice-listen-backlog)), below 32 CPUs,
so 4 CPUs ask for 4,096. `serve` then sizes its framework-owned shared listener by the workers
that drain it on Linux: the default runtime and `App::max_connections` use Tokio's actual
calling-runtime worker count, a successful `App::per_core` uses its started worker count, and a
per-core startup fallback uses the calling runtime's count. It raises only, so a bind-time depth
larger than that count stays. From 32 on Linux `listeners` initially asks for 1,024, sized for
`per_core`, which gives each worker a socket of its own there, each asking for 1,024;
`per_core_sockets(true)` keeps one queue of 1,024 per worker. `serve_on`, `serve_wrapped` and
`Server::serve_tcp` leave an app-supplied listener at its own depth. Off Linux it is 1,024 for
each CPU at any count. A burst that fits can wait in the queue rather than about a second for a
TCP retry. The newcomers that would have retried are let in at once, and when they come over TLS
their handshakes fill the server's CPUs. The handshakes take turns
([Your own listeners](#your-own-listeners)), so the requests of clients already connected are
answered between them: in bursts of 2,048 and 4,096 on 4 CPUs, their p99 in the burst's first second
was about 2 ms on the default runtime and 11 to 15 ms on `per_core`
([design Choice 92](../design.md#choice-handshake-turns)). Linux caps the
requested depth at
`net.core.somaxconn` (4,096 by default since 5.4) without an error, so past 4 CPUs a queue
deeper than 4,096 needs a raised setting. macOS caps it at `kern.ipc.somaxconn`, 128
by default, so it needs a raised setting to use the larger queue. Windows 11
held 200 and refused the next connection in one run that asked for 511; a requested depth of 1,024
was not tested there. A listener of the app's own sets its own backlog.
With 32 workers and plain HTTP, the shared queue ends the drops and retries of a burst of 16,384
newcomers, and established clients' p99 in the burst's first second rises from about 0.6 to about
3 ms ([design Choice 34](../design.md#choice-listen-backlog)).

Each connection accepted from a tokio `TcpListener` (one of `listeners`', or one the app passes to
`serve_on` or `serve_wrapped`) has Nagle's algorithm off (`TCP_NODELAY`), as Go's `net/http` and
nginx do. A feed's patches or a live element's fragments made one after another then go out as
they are made: with it on, one written while the last was not yet acknowledged waited for nginx's
delayed acknowledgement, about 40 ms on Linux
([design Choice 41](../design.md#choice-tcp-nodelay)). A whole answer is one write either way. A
listener of the app's own sets what it chooses, and one that wants Nagle's algorithm calls
`set_nodelay(false)` on what it accepts. A `Router` served as a tower `Service` by another library's
server never passes through Corten's accept, so `TCP_NODELAY` is that server's to set. An answer's
`Content-Length` is that server's to write too, as it is Corten's: the router sets the header only
on a `HEAD`, whose body it drops, and any other answer says its length in its body's `size_hint`,
which the connection writes as `Content-Length` (a `Media::stream_sized` says it in the header itself). A
test that sends a request through `app.router()` reads the length there too.

HTTPS is a step on each connection before HTTP, which `corten::serve_wrapped` takes: the TLS
handshake. TLS stays the app's choice of library, and so does its configuration. With
`tokio-rustls`, around the same loopback pair:

```rust,ignore
let mut config = server_config; // the app's rustls ServerConfig, from its certificate and key
config.alpn_protocols = vec![b"http/1.1".to_vec()]; // what Corten speaks (no HTTP/2: docs/design.md#limit-http1)
let acceptor = tokio_rustls::TlsAcceptor::from(std::sync::Arc::new(config));
corten::serve_wrapped(corten::listeners(3000).await?, move |tcp| acceptor.accept(tcp), app).await
```

The step runs in its connection's own task. A client waiting in its handshake does not hold up
other connections, including with `per_core()`, except that it counts against `App::max_connections`
from before the TCP accept. `App::header_timeout` runs from the accept, so a client that never
sends its ClientHello, or never sends a request after the handshake, is closed at the same time.
A step that fails closes the connection, and shutdown ends the steps in progress. A listener of
the app's own that ran the handshake before `serve_on` saw the connection would have it outside
both limits.

When many connections arrive at once, their handshakes take turns, so they do not hold up the
requests of clients already connected: a handshake's poll costs the server about a millisecond,
a request tens of microseconds, and Tokio runs ready tasks in the order they became ready. A
listener has one turn for each worker thread; a step that follows another gives way to the
connections with a request ready; and on a worker kept busy by requests, the steps get about as
much of its time as the requests that kept them waiting. A connection alone in its step is
polled as it always was, and a client that stalls its handshake holds no turn. There is nothing
to set ([design Choice 92](../design.md#choice-handshake-turns)).

The turns favor the clients a server already has. On a server whose workers are all busy, what
that costs a burst's newcomers depends on the runtime. With `per_core()` every worker has its
own listener and its own steps waiting, so the steps get their share of each worker and the
newcomers get the fairer share under load. On the default runtime a step waits on the worker
Tokio queued it on, and the workers with no step queued give the steps nothing, so newcomers
there wait longer: in a burst of 1,024 on 4 busy CPUs the slowest newcomer finished about 1.34 times
later than without turns, and with `per_core()` when it did before
([design Choice 92](../design.md#choice-handshake-turns)). On Linux, an app that expects
bursts of new TLS connections while it is busy should serve with `per_core()`
([One event loop per core](#one-event-loop-per-core)). That has costs of its own: a handler
that blocks stops its worker's other connections and accepts, a busy worker's connections are
not moved to an idle one, `block_in_place` panics, and a pool opened in `main` keeps its I/O on
that runtime. Off Linux the option does nothing, so the default runtime's cost is the one an
app has there.

In return, the requests of clients already connected had about half the p99 during the burst that
they had without turns. That has its price too: with `per_core()` that p99 is 1.6 to 1.8 times what
it would be if the newcomers were given no time back, and on the default runtime the server's other
requests were served at a rate between no change and 8% lower, which two readings did not settle. On
an idle server a burst took 2% to 8% more of the server's CPU time, and one new connection at a time
cost what it did.

When the step learns something the request needs, use `serve_wrapped_with`: it returns
`(io, value)` and each request receives `ConnectionInfo<T>`. The value is cloned for each
request, never read from a header. [Client certificates](deploy.md#client-certificates)
shows mTLS and how `Identify` reads a verified certificate.

An app behind a proxy that ends TLS needs none of this: `serve` is plain HTTP for the proxy
([Deploying](deploy.md) lists what the proxy must do).
The proxy is also where HTTP/2 or HTTP/3 to browsers comes from (Corten speaks HTTP/1.1), which an
app with live streams needs: over HTTP/1.1 a browser opens about six connections to a host, each
open stream holds one, and a page with a few live elements open in a few tabs uses them up. So
`serve_wrapped` facing browsers directly is for an app without live streams; an app with them
puts a proxy or CDN in front even though it could end TLS itself (why Corten does not speak
HTTP/2 itself: [design Limit 14](../design.md#limit-http1)).
This requirement has an operational cost: a second server and ten proxy-specific concerns
in the deployment guide (the other three rows concern optional caching, health and HTTPS).
HTTP/2 in `serve` is not planned, and there is no `http2` feature: a
[prototype](../../bench/http2/README.md) kept eight live tabs open but did not hold the send
timeout or, by inspection, the idle one, and the proxy already gives browsers HTTP/2.
An app whose own default port is not 3000 (another service has it on that machine) passes its
port, and `PORT` still overrides it: `corten::serve_on(corten::listeners(8320).await?, app)`,
rather than setting `PORT` from the program, which is `unsafe` once threads may be running.

### An accept loop of your own

A program that decides for itself which connections are served, or that gets them from somewhere
other than a listening socket, implements `corten::Listener`. `accept` gives the next connection to
serve, so a listener around tokio's can close the ones it does not want and wait for the next. Where
the loop has to be the program's own task, the listener is the receiving end of a channel:

```rust,no_run
use corten::{prelude::*, Listener};
use std::{io, net::SocketAddr};
use tokio::{net::{TcpListener, TcpStream}, sync::mpsc};

/// The connections a loop of the program's hands over.
struct Handed(mpsc::Receiver<(TcpStream, SocketAddr)>, SocketAddr);

impl Listener for Handed {
    type Io = TcpStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (TcpStream, SocketAddr) {
        match self.0.recv().await {
            Some(next) => next,
            // The loop has ended. The server goes on with the connections it has until its stop.
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        Ok(self.1)
    }
}

/// Accepts a connection only when the server has taken the one before, until the server stops.
async fn accept(mut listener: TcpListener, hand: mpsc::Sender<(TcpStream, SocketAddr)>) {
    while let Ok(room) = hand.reserve().await {
        tokio::select! {
            // As a `Listener`: with `TCP_NODELAY` set, and a failed accept logged and tried again.
            (stream, addr) = Listener::accept(&mut listener) => {
                if may_connect(addr) {
                    room.send((stream, addr));
                }
            }
            () = hand.closed() => break,
        }
    }
}

fn may_connect(addr: SocketAddr) -> bool {
    !addr.ip().is_multicast() // the program's own rule
}

async fn run(app: App) -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:3000").await?;
    let (hand, handed) = mpsc::channel(1);
    let handed = Handed(handed, listener.local_addr()?);
    tokio::spawn(accept(listener, hand));
    corten::serve_on(vec![handed], app).await
}
```

All that happens to a connection after `accept` stays the server's: `max_connections`, the timeouts,
the `serve_wrapped` step, `ClientIp`, and the stop, at which it drops its listeners. A connection in
the channel is not counted yet and has no timeout running, and one still there at the stop is closed
unserved, so keep the channel at one: this loop then holds at most one connection more than
`max_connections`. The same listener goes to a
[`Server`](#serve-without-an-app).

### Serve without an app

Use `Server::default().serve_on(listeners, service, stop)` to serve an infallible tower
`Service<Request, Response = Response>` on Corten's HTTP/1 connection without an `App`.
Pass `corten::shutdown_signal()` for Ctrl-C or `SIGTERM`, or give it a supervisor's stop future.
What follows, down to [One handler](#one-handler), is about a tower service, which
owns its policy. An API written as a routes module keeps Corten's checks without an app: that
section has it. A `Server` given an `App` or its router serves them as `serve` does.
The server checks HTTP framing, request-target and authority syntax, including the
[Host compatibility exceptions](#host-compatibility). For an absolute-form target its URI
authority wins; the original `Host` value still reaches the service unchanged. An authority-form
`GET host:80` reaches it with an empty path. The transport bounds neither request-body size nor
read time: apply those bounds in the service or a proxy.

Only a complete, valid request head waits for service readiness. An idle socket holds no
service permit, and bad heads are refused without waiting. Earlier replies can flush while
admission waits. A clean half-close still lets a complete request wait for readiness. With an
empty read buffer and no FIN seen, the server can observe a failed read and end the connection;
that read can also buffer one piece of an unfinished upload. As with `App` when it stops reading,
a reset behind buffered input or after a known FIN can go unseen. Unless a write reports failure,
that wait ends only on readiness, idle expiry or shutdown. With `header_timeout(None)`, the socket
can keep its connection slot until readiness or shutdown.

Readiness uses the same idle clock as keep-alive: `header_timeout` runs from acceptance or the
previous reply's flush, not from when the new head arrives. A request on a long-idle connection
gets only the remaining time to wait for readiness, not a new timeout. With no complete head
when that clock expires, the connection closes without a reply.

Like `App`, `Server` polls the connection before observing shutdown, so it may read and answer a
head that arrives on the same wake. A complete head dispatches if its service is ready on that poll,
even after shutdown is observed or the idle clock has just expired. If the service is still pending
when either limit is reached, `Server` sends an empty `503` with `Cache-Control: private, no-store`
and closes without dispatching. Shutdown grace covers calls and writes already in progress, not a
further wait for service capacity. A saturated concurrency or rate limit can therefore turn queued
admission into `503`s at idle expiry or shutdown.

A transport refusal after parsing a complete head, or an admission `503`, stops the idle clock,
and so does any orderly close once it begins to shut the write side.
On an admission `503`, the server also drops the service clone before flushing or draining.
Blocked writes remain subject to `send_timeout`; the usual closing drain still applies to
unread input.

The server does not supply a host allowlist, origin policy, security headers, cache rules,
error pages or request deadlines. A slow upload can keep a service permit. Set `max_connections`
to bound open connections, and limit body reads and request time in the service or a proxy.
The service owns those decisions, and [`Floor`](#one-handler) makes the first ones for it. Keep
`corten::serve(App::new(routes))` for the app defaults, including state-changing routes that
rely on the same-origin check.

`Server::serve_tcp` takes exclusive ownership of TCP sockets and stops them on shutdown even if
an opted-in Linux worker is blocked. `serve_on`, `serve_wrapped` and `serve_wrapped_with` only
close their copies of supplied listeners, and none of these APIs resizes a supplied listener's
backlog. The wrapped variants run a handshake under the same
head timeout and cap; `serve_wrapped_with` gives each request its typed `ConnectionInfo<T>`.
On Linux `Server::per_core()` uses the same workers as `App::per_core()`. A tower service's calls
and writes in progress get `shutdown_grace` to finish before the server drops their futures and
sockets; those of an app or its router get their request's deadline where that is longer (below).
Passing a custom `stop` future stops this server without starting process-wide drain.
Give work spawned apart from the call, other than a switch's callback (below), its own
cancellation: for a tower service `Server` neither signals it nor waits for it. On Linux
`Server` raises the process's soft limit on
[open files](deploy.md#open-files) as it starts, as `serve` does.
For a tower service `Server` refuses CONNECT, before the service is asked. It switches protocols
as `serve` does, for a Corten router inside the service: a route that takes
[`Upgrade`](#websockets-and-relays) holds the request to the app's origins, and its callback
hears this server's stop. The server returns without the callback, whose socket counts against
this server's `max_connections` until the callback drops it. A service with no Corten router
switches nothing: an offer, `h2c` too, is an ordinary request, and a `101` the service writes
itself is an empty `500` and a close. For a listener on which no route may switch, take the
request's `Upgrade` header off in a layer of the app's: `Upgrade` then refuses the request with a
`400`.

#### One handler

`corten::service` makes a tower service of one handler, which takes the whole request and answers
anything a response is made of. `Floor` puts around it, or around any other tower service, what every
route of an app keeps:

```rust,no_run
use corten::http::{IntoResponse, Request, Response, StatusCode};
use corten::{security::Policy, stage::Floor, Server};
use std::time::Duration;

async fn hook(req: Request) -> Response {
    let body = http_body_util::Limited::new(req.into_body(), 64 << 10);
    match corten::time::timeout(Duration::from_secs(5), http_body_util::BodyExt::collect(body)).await {
        Ok(Ok(body)) => format!("took {} bytes", body.to_bytes().len()).into_response(),
        Ok(Err(_)) => StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        Err(_) => StatusCode::REQUEST_TIMEOUT.into_response(),
    }
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let floor = Floor::of(Policy::from_env().host("hooks.example"));
    let service = floor.around(corten::service(hook));
    Server::default().serve_on(corten::listeners(3000).await?, service, corten::shutdown_signal()).await
}
```

The floor is what a route that says `unstaged` has, and the check on a write that such a route never
needs:

1. The host check: `421` for a name the policy does not list, `400` for a request HTTP does not allow.
2. The same-origin check: `403` for a write another site's page sent, but for the policy's
   `allow_origin` sites.
3. A panic logged and answered `500`.
4. `X-Content-Type-Options: nosniff` and `Content-Security-Policy: sandbox` on every answer, and
   `Strict-Transport-Security` under `Policy::hsts`. An answer that sets a cookie, or that the handler
   drew a form's new submit key for, is `private`.

It bounds neither the body nor the time, which the handler above does itself, and it adds no
`Cache-Control` to an answer that names none. `floor.client_ip(&req)` is the address of who is asking,
by the proxies the policy names. `floor.refusal(&req)` is the first two checks alone, for a program
that decides for each request what else it does.

A program with more than one path, or that reads JSON or a form, has less to write as an API with no
app: its handlers take typed readers, under a deadline and a body limit.

#### An API with no app
A program that answers JSON and no page needs none of what an `App` adds for pages. Its API is a
routes module that says `standalone`, and `Router::of(policy)` serves it:

```rust,no_run
use corten::{http::StatusCode, prelude::*, security::Policy, ClientIp, Router, Server};

#[derive(Clone)]
struct Shop(std::sync::Arc<Vec<u32>>);

#[corten::routes(api = Prices, standalone, state = Shop)]
mod prices {
    #[route("/v1")]
    pub struct Prices;

    #[route("/v1/prices/{id}", get = price, put = set_price)]
    pub struct Price {
        pub id: usize,
    }

    #[route("/v1/health", get = health, unstaged)]
    pub struct Health;
}

async fn price(State(shop): State<Shop>, price: Params<prices::Price>) -> JsonResult<u32> {
    match shop.0.get(price.id) {
        Some(cents) => Ok(Json(*cents)),
        None => Err(corten::Error::new("no such item").with_status(StatusCode::NOT_FOUND).into()),
    }
}

async fn set_price(ClientIp(who): ClientIp, price: Params<prices::Price>, Json(cents): Json<u32>) -> String {
    format!("{who} set {} to {cents}", price.id)
}

async fn health() -> &'static str {
    "ok"
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let shop = Shop(vec![50, 1200].into());
    let router = Router::of(Policy::from_env().hsts())
        .deadline(std::time::Duration::from_secs(5))
        .body_limit(64 << 10)
        .api(|api| prices::api(api, shop).allow_origin("https://partner.example"));
    Server::default().serve_on(corten::listeners(3000).await?, router, corten::shutdown_signal()).await
}
```

A request meets what it meets under [`App::api`](#json-only-routes), and the same module mounted in
an `App` with the same policy answers the same bytes:

1. The host check: `421` for a name the policy does not list, `400` for a request HTTP does not
   allow, both plain text.
2. The same-origin check on writes, but for the API's `allow_origin` sites.
3. A deadline of 30 seconds and a body limit of 2 MiB unless set, on the router or on an API.
4. A panic logged and answered `500`, and every failure but the host check's as the API's JSON, an
   unknown URL's `404` too, wherever it is.
5. Compression, `private` caching unless the handler says otherwise and always for an answer that
   sets a cookie, the API's security headers, and `Strict-Transport-Security` under `Policy::hsts`.
6. `Public` answers kept in 32 MiB and given again in the handler's place, as [an app keeps
   them](#the-pages-the-app-keeps). A write to an answer's path drops it. `.kept_answers(bytes)` sets
   how much is kept, and `0` keeps none. A router with no app keeps answers under `corten dev` too,
   where an app does not. For data that changes anywhere else,
   `Alone::with_kept_invalidation(|kept| Router::of(policy)..)` hands its closure a `KeptAnswers`, to
   put in the state of the routes that write: `kept.changed(&link)` drops what is kept at the path of
   a `Public` route's link.

`.layer(..)` puts a tower layer around the whole router, as `App::layer` does around an app. It sees
a request before the host and same-origin checks, and an answer it makes itself has met none of them
and has none of the security headers. A `Server` does not take a layer put around `.router()`, whose
error is the router's. With that error mapped it serves a tower service: it does not keep to the
router's deadlines at the drain, nor wait for the work its handlers finish.

What it has not, and what to do about it:

| Not there | Instead |
|---|---|
| `/health/live`, `/health/ready` and everything under `/corten/` | A route of the API's, as `Health` above. A probe that asks a host by its IP address passes the host check |
| The environment: `HOSTS`, `PROXIES` and `CORTEN_DEV` are not read | `Policy::from_env()` reads the first two; `.host("prices.example")` and `.proxy("10.0.0.0/8")` name them in the program. A policy that names no host answers to `localhost` and IP addresses alone. Where `PROXIES` is set and the policy names no proxy, one line says so as the router is built. `corten::listeners` still reads `HOST` and `PORT` |
| An access log (`App::access_log`) | An `App`, or an `Api::middleware` that writes a line for each request that reaches the API. It sees no refusal made before it, such as the host check's |
| Error pages, and pages at all | A failure is JSON, or the host check's plain text. A program that draws a page has an `App` |
| Live streams, feeds, relays and `CONNECT` tunnels | An `App`, which mounts the same module: `App::new(routes).api(prices::api)` |
| Tasks (`App::task`) | Spawn the work beside the server, with a stop of its own |

The module's word is checked when the crate compiles. Its handlers take only what a request has without
an app (`corten::stage::Standalone` lists them: `Params`, `State`, the head, `Signal`, `Caller`,
`ClientIp`, `ConnectionInfo`, `Upgrade` and a body's readers), and answer text, JSON, a status, a file
or a protocol switch. An extractor of the app's own says that it needs nothing an app makes with
`impl corten::stage::Standalone for Tenant {}`, and an answer type of its own that it is no document
or stream with `const KEEPS_STAGES: bool = false`, one that wraps a `Switch` too. A module that does
not say `standalone`, or a route added by hand (`Api::route`), is refused by
`Router::of(policy).api(..)` for the same reason. An MCP endpoint is
`.api(|api| mcp::api(api).tools::<mcp::Mcp, _>(tools, state))` here, with `()` for the state where its
tools take no `Caller`, and a route that is a tool of it is one of the same router's.
An `Api::middleware` is not held to that list: it is given the whole request, after the checks.

A [WebSocket](#websockets-and-relays) is a route of the module like any other: its handler takes
`Upgrade` and answers a `Switch`, or a `SwitchOr<Json<T>>` where the URL answers JSON too. A page of
another site is refused with a `403` unless the policy or the API allows its origin, and the callback's
`Signal` aborts at the stop the `Server` was given.

With the `log` feature the server prints the log as `serve` does, unless the program has set a
`tracing` subscriber. In a test, `Router::of(policy).api(prices::api).router()` is a `Router` that takes
a request in process (`tower::ServiceExt::oneshot`).

#### An API behind a gateway

An API reached only through an API gateway, a reverse proxy or a service mesh keeps Corten's defaults,
and names what the gateway decides. [`Router::of(policy)`](#an-api-with-no-app) on a `Server` is enough
where that section's table lacks nothing it needs; otherwise an `App` mounts the same module, and all
of this still holds. [Deploying](deploy.md#an-api-behind-a-gateway) has the gateway's side.

```rust,no_run
use corten::{prelude::*, security::Policy, Router, Server};
use std::time::Duration;

#[corten::routes(api = Totals, standalone)]
mod totals {
    #[route("/v1")]
    pub struct Totals;

    #[route("/v1/total", post = total, without(compression))] // the gateway compresses
    pub struct Total;

    #[route("/v1/health", get = health, unstaged)]
    pub struct Health;
}

async fn health() -> &'static str {
    "ok"
}

async fn total(Json(cents): Json<Vec<u32>>) -> Json<u64> {
    Json(cents.into_iter().map(u64::from).sum())
}

/// Serves on for 5 seconds after `SIGTERM`, while the gateway stops sending requests here.
async fn stop() {
    corten::shutdown_signal().await;
    corten::time::sleep(Duration::from_secs(5)).await;
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // HOSTS=totals.example and PROXIES=10.0.3.10, the gateway's address.
    let router = Router::of(Policy::from_env().hsts()).deadline(Duration::from_secs(5)).api(totals::api);
    Server::default().serve_on(corten::listeners(3000).await?, router, stop()).await
}
```

1. **Names.** `HOSTS` lists every [name](#host-names) the gateway puts in `Host`, the caller's or one of
   its own. A `421` means a name not listed: one of the gateway's that was forgotten, or one a caller
   made up and the gateway passed on. The log names the first refused. `Router::of` has no
   `/health/live`, so the API has a health route of its own, as above; a probe that asks the instance
   itself, by IP address, needs no name.
2. **Addresses.** `PROXIES` lists the gateway's own addresses and those of any proxy in front of it,
   not a network they share with other machines: each is believed about
   [who the client is](#the-clients-address). With none listed, `ClientIp` is the gateway for every
   caller, and on a Unix socket, which has no address, a handler that takes it answers `500`: list one
   there too, such as `127.0.0.1`.
3. **The port.** Only the gateway and the probes may reach it: by a firewall's rule, on loopback or a
   Unix socket beside a sidecar, or over TLS that
   [asks for the gateway's certificate](deploy.md#client-certificates). A header in which the gateway
   names the caller proves nothing otherwise: whoever reaches the port can write it, listed in
   `PROXIES` or not. The gateway also has to drop the one a caller sent.
4. **Time.** Keep the deadline, shorter than the gateway's timeout, so the caller gets the API's JSON
   `503` and not the gateway's page. That timeout is no reason for `without(deadline)`: a handler can
   run on [after the gateway has left](deploy.md#cortens-own-connection). A write answered `503` may
   have done part of its work, so the gateway must not repeat it. The gateway, not the API, closes an
   idle connection between them: keep `Server::header_timeout` (30 seconds) above its idle time.
5. **The stop.** At its stop a server closes its listener and idle connections and answers the requests
   in progress. Take the instance out of the gateway before that, or serve on for a while as above (live
   streams and WebSockets are told at the signal all the same). The platform's wait before it kills the
   process covers that while and the longer of the grace and the deadline.

| Do it in one place | In the API | At the gateway |
|---|---|---|
| TLS, HSTS | `Policy::hsts` where callers have only HTTPS, even if the gateway sends the header: the check on a write then knows an `http` page is not the API's own | Ends TLS; drops the API's `Strict-Transport-Security` if it adds one |
| Other sites' pages (CORS) | `Api::allow_origin`, and `without(allowed_origins)` on a route only services call | Passes on `Origin`, `Sec-Fetch-Site` and `OPTIONS`, a preflight without asking for a token, and adds no `Access-Control-` line. A site allowed only here still gets the API's `403` for a write |
| Compression | Feature `compress`, given the caller's `Accept-Encoding` | Compresses and sends `Vary: Accept-Encoding`; the API is built without the feature or says `without(compression)` |
| Access log | `App::access_log`, or an `Api::middleware` | Its own, the only one with the requests it answers itself |
| Who is calling | [`Caller`](#who-is-asking), whose `Identify` checks the token | Checks the token and names the caller in a header for `Identify` to read (item 3). What that caller may do stays the API's to check |
| Rate limits | An `Api::middleware`, by `ClientIp` or credentials | Refuses before the API is asked; [`max_connections`](deploy.md#connection-budget) still bounds the API |

The API refuses an allowed origin's write only when it carries a cookie. A gateway that knows a browser
by something the browser sends unasked (a session cookie it turns into such a header, a client
certificate, HTTP Basic) leaves the API no cookie to see. Allow no origin there.

Of the words a route can [go without](#a-route-without-some-stages), a gateway is a reason for
`compression` alone. It takes no protection off: the answer goes out uncoded and without
`Vary: accept-encoding`, which an answer of a type worth compressing otherwise has at any size.

The host check, the same-origin check and the body limit stay though the callers are services, and no
`without(..)` in an API takes them off. A browser may reach the gateway too, and another site's page can
have it send a write with a cookie or certificate the gateway accepts; a program sends neither `Origin`
nor `Sec-Fetch-Site` and passes. The host check refuses a page that reaches the port under a name
pointed at it, and the body limit bounds what one request can make a handler hold.

#### An app or its router on a `Server`

A `Server` also takes an `App`, or the `Router` taken out of one, and serves either on the
connection `serve` uses (`corten::Serve` is what it takes; an app cannot implement it).

Given the app, it is `serve_on` with a stop of your own: the app's tasks, the work its handlers
finish, each request's deadline at the drain, protocol switches and tunnels. At that stop its
live streams (`corten::live`, `corten::live_watch`) and its feeds' open streams (`Feed::live`)
end as they do when the process drains, so the server returns without waiting out their
deadline. `app.server()` is
the server `serve` gives the app, its connection settings and grace:

```rust,ignore
app.server().serve_on(corten::listeners(3000).await?, app, stop).await
```

A setting the app does not name may be set on that server. One the app names and the server
has otherwise (`App::max_connections(100)` given to `Server::default()`) stops the server as it
starts, with the setting's name, since one of the two would be dropped without a word. A tower
layer goes on the app (`app.layer(x)`), not around its router.

Given `app.router()`, the server runs none of the app's tasks, and says so once as it starts
when the app has any: tasks belong to whoever serves the `App`. The line is logged where the
program has set a `tracing` subscriber and written to standard error where it has set none,
since this server sets up no log of its own. It lets a request in progress have its route's
deadline past the server's own grace, ends its live streams and its feeds' open streams at its
stop, and commits a route's
protocol switch, whose callback hears this server's stop. It offers no tunnel: a `CONNECT`
is refused as a tower service's is, before a layer of the app's or `App::connect`'s handler sees it. The
connection settings are the server's.

A router is `Clone`, and each server it is given to keeps to its own: the work a handler
finishes (`Signal::finish`) is told of the stop of the server that accepted its request, and
that server waits for it, within its grace. Another server of the same router goes on untold,
and the router can be served again after a stop. A kept page being made again apart from its
request is that server's too: the run ends at its stop.

Four things are outside that, because a request is known by the connection's task that polls
its handler:

1. Anything done on another task than the connection's: by a tower layer of the app's that
   spawns the call, or by the handler's own `tokio::spawn`.
   Under a router's server, what is finished there is not told of a stop or waited for.
   Under any server, an app's too, a live stream or a feed's open stream made there does
   not end at the server's stop: it ends when the process drains or its client leaves, and
   until then holds the server to the request's deadline.
2. `Signal::finish` called from the stream of a response's body (after the handler has
   returned), under a router's server: that work is not told of the stop or waited for. Under
   an app's server it is told, as it is counted with the app.
3. `Signal::finish` called inside other finish work or inside an `Ahead` read, under a
   router's server: both run on a task other than the connection's, so that work is not told
   or waited for either.
4. `Signal::finish` called by a handler while its kept page is being made again, under a
   router's server: that work is told of the stop, through the run's signal, but the server
   does not wait for it, so the process ending can cut it off. It was not waited for before
   this either.

This is the way to a second listener of another kind, since a server takes listeners of one
type: the public port is given the app and a Unix socket beside it the router, so the tasks
run once. The second server then says its line about tasks at every start, though nothing is
missing; a program that has set a `tracing` subscriber can filter it there, as it is then a
`WARN` event of `corten::app` and not a line on standard error.

```rust,ignore
let public = app();
let public = public.server().serve_on(corten::listeners(3000).await?, public, corten::shutdown_signal());
let socket = tokio::net::UnixListener::bind("/run/app.sock")?;
let local = corten::Server::default().serve_on(vec![socket], app().router(), corten::shutdown_signal());
tokio::try_join!(public, local)?;
```

As a tower service the router's error is `corten::RouterError`, which has no value, so that a
`Server` can tell a router from any other service. A server or a tower utility that asks for
`Error = Infallible` takes `app.router().map_err(std::convert::Infallible::from)`
(`tower::ServiceExt`), and `.oneshot(request).await.unwrap()` reads as before. A router inside
another service is that service: `Server` does not take it with the router's error, and with the
error mapped it is a tower service like any other, whose routes still switch protocols. A tower
layer of the
app's own that asks the service inside it for `Error = Infallible` is given the router the same
way: `app.layer(ServiceBuilder::new().layer(Own).map_err(Infallible::from))`.

What changed for `app.router()` on a `Server`, all of it to what `serve` does (before this, a
`Server` served it as a tower service, and `app.router().map_err(Infallible::from)` still
does):

1. A request in progress at the stop has its route's deadline, and a live stream or a feed's
   open stream ends at the stop, where all had the server's grace.
2. The work its handlers finish is told of the stop and waited for.
3. A request with a missing or malformed `Host` reaches a tower layer of the app's
   (`App::layer`), where the connection refused it before the service was called. The app's
   middleware does not see it. It gets the app's `400` with its headers, where it got an empty
   one.

A route that takes `Upgrade` switches on a `Server` either way, where both answered `400`, so
`map_err` does not bring that `400` back. The socket counts against the server's
`max_connections`, of which a `Server` has none unless it is set.

## One event loop per core

On Linux, `corten::serve(App::new(url::router()).per_core()).await` gives each available CPU a
single-threaded Tokio runtime with its own timers and I/O driver, called a worker below. Without
it, `serve` uses the runtime you called it on. Off Linux the setting does nothing.

Try it on a server with 16 or more CPUs whose handlers never block a thread, when it answers many
short requests, opens many connections that each send few, or has many requests waiting on timers
or I/O at once. One runtime shared by that many CPUs spends more CPU on each request, and on 24 it
left some CPUs idle. In a loopback test of small answers over 512 open connections, `per_core()`
served 9 to 15% more requests a second than the default on 2 to 8 CPUs, 30% more on 16 and 75%
more on 24. Handlers that each waited 10 ms gained nothing up to 16 CPUs, 15% on 24 and 65% on 32.
With a new connection every ten requests it served 12 to 63% more, but on 4 and 8 CPUs its p99 was
almost twice the default's. On 2 to 8 CPUs keep the default unless your own measurement says
otherwise: the gain is small, and one handler that blocks stops a larger share of the server
([design Choice 79](../design.md#choice-per-core) has the runs).

On one CPU, try it too. The default has a single worker there, so a handler that blocks stops the
other requests either way. `per_core()` served 3 to 12% more small answers a second, and with 512
requests waiting at once its p99 was 6 to 11 ms against the default's 67 to 71 ms. With 256 or fewer
the two were alike. Keep the default if a dependency calls `tokio::task::block_in_place`, which
panics on a `per_core()` worker.

Budget about four runtime file descriptors per worker, plus one per worker per listening address
for TCP. If a worker runtime or thread cannot start, Corten logs a warning and serves on the
calling runtime. With fewer than 32 workers they accept from the same TCP listening sockets: even one HTTPS listener can use all of
them. With 32 or more, each accepts from a socket of its own on each address
([below](#a-listening-socket-for-each-worker)). With a Unix
socket, a custom listener or a TCP descriptor that cannot be duplicated or registered, workers
take turns accepting instead. If workers run out of descriptors while accepting, each can log
one error a second per listening address. A connection's handshake, requests and the tasks its
handlers spawn stay on its worker. For each server, a worker yields after at most eight
consecutive accepts without waiting (64 from a socket of its own), giving connections already
on the worker a chance to run.
Waiting for the listener or for a connection permit starts a fresh batch. A handshake waiting
for the client does not pause accepts. The OS schedules the threads; the option
does not pin them to CPUs.

It is still one app. The workers share its handlers, state, stages, cached answers, connection
limit, timeouts and shutdown. Each worker has its own copy of the route table: each route's
matched path, and its API's planned JSON and text reads and writes, one copy of each plan a
worker. A planned answer then changes no reference count another worker changes, unless the
handler or its state holds a reference count. The rest is shared as before: a route through the stages, a planned one whose plan declines a request
included, takes a count on the app's stages for each request, and each handler call clones the
state it is given. An app with an access log or a layer (`App::access_log`, `App::layer`) gives its
workers one shared table, as it did before. Your app state is not copied: a counter or lock in it
that every request updates is still one for all the workers. App tasks run once on the calling
runtime. Workers are shared by servers in the
same process and last until the process exits. A detached task spawned by a handler, and any app
resources it owns, can outlive both `serve` and the runtime that called it. Use a request's
[`Signal`](cancellation.md) to cancel request work, [`Signal::finish`](cancellation.md#work-that-must-finish)
for work Corten should track through shutdown, or [`App::task`](#tasks) for work that belongs to the app.
The option changes no HTTP or security headers.

Use nonblocking handlers. A long computation or a blocking call stops the worker's other
connections and accepts, including those of other servers. When workers take turns accepting,
one blocked worker can stop all new accepts for a server: it can hold the pending accept or be
next in line for it. Even with duplicated TCP listeners, an idle accept takes a permit from
`max_connections` before any connection opens. If a worker blocks while holding the last permit,
other workers cannot accept even if the server has no open connections.

`tokio::task::block_in_place` panics on these runtimes, including when a dependency calls it.
Corten turns an unwinding handler panic into a 500; a build with `panic = "abort"` exits instead.
Move blocking work to `spawn_blocking`, and bound it across workers: each has its own blocking
pool. A few busy proxy connections can leave other workers idle; there is no work stealing.

A database pool opened in `main` still uses that runtime for its sockets. Measure throughput,
CPU per request and tail latency with the actual pool, proxy and traffic before deploying. To
keep pool I/O local, initialize a pool on each worker as its handlers first need it, dividing
your **total** database connection budget rather than giving each worker the full pool. A busy
worker cannot borrow an idle worker's pool slots. Keep the default when the gain does not pay
for that trade ([design Choice 79](../design.md#choice-per-core)).

On shutdown, or if you drop the serving future, `serve` stops listening on the TCP sockets it
opened, including when workers take turns accepting. A worker may still hold the descriptor, but
it no longer keeps the socket listening. For listeners you pass to `serve_on` or `serve_wrapped`,
Corten only drops its own descriptors, so a supervisor can keep using its copy. A blocked worker
can leave its copy listening and the accept queue open until it yields. During shutdown, the
caller waits for workers until the greater of the server's own shutdown grace and longest
request deadline, plus 100 ms to collect the workers' close counts. This does not extend the
connections' deadlines.
If the caller stops waiting before all workers finish, the warning notes that the count may
be incomplete. If the thread that enforces the caller's limit cannot start, Corten logs a
warning and sets the same timer on each worker. Any worker still running can enforce the
limit. If all workers are blocked, the caller waits until one can run again. Connections and
tasks on a blocked worker can outlive their limits; an async timer cannot interrupt synchronous code.

### Waiting on a worker

An app waits with `corten::time`: `sleep`, `sleep_until`, `timeout`, `timeout_at`, `interval` and
`interval_at`, on Tokio's `Instant`, with Tokio's signatures, but for the error a timeout gives:
`corten::time::Elapsed` is Corten's own, since Tokio's cannot be made outside Tokio. Use it for the waits a handler or task
makes: a delay, a timeout around a call, a ping on a schedule. Off these workers, and off Linux,
they are Tokio's, so the same code runs under the default runtime and in tests. On a worker they are
the worker's own. The timers Corten keeps for each connection (its deadline, its send and
body-read timeouts, an event stream's keep-alive) stay on Tokio's timer: they need no finer time.

Tokio's timer counts whole milliseconds: it rounds a deadline up to the next one, and an idle
worker sleeps whole milliseconds counted from the one it went idle in, so a wait ends about a
millisecond late, and on a busy worker the waits due in the same millisecond all end at once and
then run one after another. A worker ends its due waits each time it is about to wait for I/O and
each time it wakes; while it is idle, a kernel timer (`timerfd`) ends the wait for I/O at the
earliest deadline, no sooner than 0.1 ms ahead and on a 0.05 ms step every worker shares, so the
waits due within one step end in one wake. On an idle worker the timer goes off at most 0.15 ms
after a deadline, the bound the 0.1 ms floor and 0.05 ms step imply (not a reading), and a wait
never ends early. A busy worker seldom runs out of tasks, so it seldom looks at its waits that
way: once it has not for a millisecond, the next wait made there has it end the due ones, and
while none is made its timer wakes a task of the worker's own, which runs after the tasks already
queued. So there a wait ends up to about a millisecond late, or by as long as those tasks take,
and its task then waits its turn. A wait made for a duration reads the clock once, and a wait
already past its deadline when it is first polled ends at that poll or at the worker's next look:
within one 0.05 ms step on an idle worker, and on a busy one as late as any other wait there.

The price is the wakes for waits no I/O was going to end, and it falls on an app that waits.
Where the workers have CPU to spare it pays: on four of them, each answering after a 10 ms wait at
2,000 connections, a client that waits for each answer got 14.6% more answers a second than with
Tokio's timer, for 6.4% more CPU time a request. Where they are saturated it does not: at 4,000
connections no change showed, at 8,000 it cost 10% more CPU a request and is not shown to match
Tokio's answers a second or its tail, and at 16,000 it gave 3.7% more answers a second, each a
little slower (a mean response 4.3% longer; [design Choice 88](../design.md#choice-worker-timer) has
the readings). A wait due on a
saturated worker ends at the worker's next look, up to a millisecond on while waits keep being
made there, and its task then runs after those queued ahead of it. If a saturated worker's tail
or CPU matters more to an app than the gain where workers have CPU to spare, wait with
`tokio::time` there. Routes that do not wait moved 1% or less, within the
measurement's spread. An idle worker does not wake, and a worker that has never waited has no queue,
timer or task of its own: its hooks find nothing to look at.

More costs come with a worker's waits. A worker that has waited keeps one `timerfd` and one task
for as long as it runs. A wait dropped, polled or reset on another thread than its worker's takes
a lock all the workers share there, and its worker takes that lock once to let go of it; no other
worker does. A wait made on a worker and polled, before it has ended,
on a thread with no Tokio runtime panics, where a Tokio wait made on a runtime can be polled
anywhere: poll such a wait on a Tokio runtime, or make it there. A wait a task on a worker waits
on, reset from another thread (one shared behind a lock), wakes that task once when the worker
lets go of it and again at its new deadline, where Tokio's wakes it only at the deadline. And a
wait made again on each message, such as an idle deadline restarted whenever a message arrives,
leaves the worker's queue each time; when it was the soonest wait there, the worker sets its timer
again at its next park, one more system call (`timerfd_settime`) for that message.

`tokio::time` still works on a worker, at Tokio's precision, and a dependency's waits are Tokio's.
It is still the one for what `corten::time` does not have: pausing and advancing a test's clock
(`tokio::time::pause` and `advance`; `corten::time` follows that clock off a worker, where such
tests run), a stream of ticks (`IntervalStream` in `tokio-stream` takes Tokio's `Interval`), and
the rest of Tokio's time module (its `Sleep` where a library names that type, `error::Elapsed`,
`DelayQueue` in `tokio-util`).

### Many CPUs without per_core

If you have 24 or more CPUs and cannot use `per_core()`, because a handler blocks its thread or a
dependency calls `block_in_place`, build the shared runtime yourself and have it look for new I/O
more often. This `main` replaces the one with `#[tokio::main]`:

```rust,ignore
fn main() -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().event_interval(7).build()?;
    runtime.block_on(corten::serve(App::new(url::router())))
}
```

A busy Tokio worker looks for new I/O once every 61 tasks it runs. With a few hundred open
connections over many CPUs that is late: other workers sleep while requests wait. In the loopback
test of small answers over 512 connections, `event_interval(7)` served 41% more requests a second
on 24 CPUs and 28% more on 32. Below 24 CPUs keep Tokio's own interval unless your measurement says
otherwise, because the shorter one can make answers later: on 16 it served 9% more with a p99 16%
longer, and on 8 with 4,096 connections it served no more and the p99 tripled. Handlers that wait on
timers gained nothing on 24. Measure it with your own traffic
([design Choice 79](../design.md#choice-per-core) has the runs).

### A listening socket for each worker

When every worker waits on one listening socket, each new connection wakes them all and they
contend for the socket's lock. That cost grows with the number of workers, so from 32 workers
`per_core()` gives each a TCP listening socket of its own on each address instead: Corten sets
`SO_REUSEPORT` on the socket you give it, or on the one `serve` opened, and opens one more on the
same address for each other worker, and Linux spreads new connections over them by a hash of
each connection's addresses. Budget two descriptors per worker per listening address.
`App::per_core_sockets(true)` does this at any number of workers, and
`App::per_core_sockets(false)` keeps the one socket at any number.

With 4,096 clients and a new connection every ten requests on a 64-CPU machine, sockets of their own
served 5-9% more requests than one socket with 32 workers and three to five times as many with 48 or
56. Below 32 one socket did better: with 8 or 16 workers, sockets of their own served 4-7% fewer
([design Choice 79](../design.md#choice-per-core),
[the latency](../performance.md#a-listening-socket-for-each-worker)). A worker takes up to 64
connections in a row from a socket of its own, since one waiting there waits for that worker alone.
Sockets of their own cost:

1. The share is uneven. Connections go by hash, not to a worker that is free, so a connection
   can wait for a busy worker while another is idle.
2. A blocked worker holds the connections hashed to its socket, about one in N of the new
   connections for N workers, until it yields, besides its open ones.
3. When the server stops, Corten takes the connections waiting in each socket it opened (and,
   under `serve`, in the socket it bound) and closes that socket at once; one that arrives in
   between is reset unless the system moves it (`sysctl net.ipv4.tcp_migrate_req=1`). Each
   connection taken has its handshake and waits for its first request, which is then answered
   with `Connection: close`; one that sends nothing is closed at the shutdown grace (on a worker
   blocked then, once it runs again), without holding up the others. A supervisor or a
   replacement server that keeps the listener you supplied gets only those waiting in that one.
   With one socket, every connection waiting in a listener you supplied stays there for it.
4. Another process of the same user can bind the address with `SO_REUSEPORT` and be given some
   of its connections. A socket without it, or of another user, is still refused.

The sockets Corten opens take your listener's address, its IPv6-only setting and the device it
is bound to (`SO_BINDTODEVICE`, as a VRF or systemd's `BindToDevice=` sets), and Corten's
backlog of 1,024 (capped by `net.core.somaxconn`). They do not take your listener's backlog,
`TCP_DEFER_ACCEPT` or `TCP_FASTOPEN`. A listener `corten::listeners` opened asks for the depth
determined by the number of CPUs alone, but `serve` raises its framework-owned shared listener
on Linux to 1,024 per actual draining worker, and never lowers the bind-time depth.
`per_core_sockets(true)` keeps a 1,024 queue on each worker's socket, while
`App::max_connections` and `per_core_sockets(false)` share the deeper queue. With
`App::max_connections`, every worker accepts from the
one socket, because a worker takes its permit before it accepts. Where Linux refuses the
sockets, as for a systemd socket created as root for a service that runs as another user, or a
port below 1024 without `CAP_NET_BIND_SERVICE`, Corten logs a warning, puts your listener's
`SO_REUSEPORT` setting back and every worker accepts from your listener.

## The request path

`App` is one middleware around the routes: the same-origin check, the request signal, the
deadline, the app's middleware, error pages, security headers and compression run in one future
per request, in a fixed order (`corten::middleware`). Each script Corten serves imports Corten's
modules by URL, linked once at startup, so pages carry no import map and the CSP's `script-src` is
`'self'` with no hash. The one inline script Corten writes is the `default` Trusted Types policy, on
the pages of an app whose policy lets scripts load from another host, and the policy then names its
hash. A nonce is made only when something asks for one (`req.nonce()` in the layout, or a handler
that takes `Nonce`). A layout's own inline module script under that nonce imports the runtime by its
URL, `corten::runtime_path()`, since no import map names `corten`; asking for it gives a page that
says `<Corten handlers />` the whole runtime, so such a page's script imports
`corten::handlers_path()`. JavaScript a handler or a relay answers is not linked either, and imports
the runtime the same way; Corten's other modules (`corten/keys`, `corten/read`) have no public URL
for it, so code that needs them is a served script. A session lookup runs only for a handler that
takes a `Caller`, so static files, the runtime, the health checks and public pages never touch the
session store.

A JSON API handler returning `Json<T>`, or a text one returning `String` or `&'static str`, and
taking only `Params` or no arguments needs no extra configuration. For a native HTTP/1.1 `GET`
or `HEAD`, Corten can run that handler and its stages in one future and write the scope's fixed
response fields together. Each `Params` reads the same matched URL directly, with the usual
path decoding and query checks. The host check, the scope's deadline, and the private JSON
failure responses still apply.

Alongside `Host`, the plan allows fields such as curl's `User-Agent` and `Accept: */*`,
`Accept: application/json`, `X-Forwarded-For`, `Connection: keep-alive` and a single
`Connection: close`, and a browser's `Cookie` or a client's `Authorization`. Such a handler
cannot read the credentials and its answer goes out `private` to every caller alike, so they
change nothing it sends; each request still runs the handler, and nothing one caller is sent is
kept for another. A handler whose answer depends on who asks takes a `Caller`, and uses the
ordinary stages. The [deploy guide's nginx recipe](deploy.md#nginx) can forward a curl
read on the planned path: it keeps `Host`, adds `X-Forwarded-For` and sends neither
`Connection` nor `Upgrade` for that read. What reaches Corten counts. An upstream HTTP/1.0
request or an upgrade uses the ordinary stages, as do requests with `Origin`, conditional
fields, ranges, body framing or fields outside the
[allow list](../design.md#choice-fixed-stages), including `X-Forwarded-Proto`,
`X-Forwarded-Host`, `Forwarded` and an app's own key header such as `X-Api-Key`. The plan also
takes any `Accept-Encoding`, so browser and Node `fetch` reads with their default compression
offers use it too. In a build with `compress` the offer is negotiated once for the request, and
the planned answer is compressed with the coding, size threshold and `Vary` the ordinary stages
would use. Without `compress` it goes out uncoded, as the stages would send it. Both paths give
the same answer.

Dev mode, stored `Json<Raw>` responses, routes that can match more than one API scope, apps
with outer layers or an access log, and scopes with middleware or CORS (allowed origins)
also use the ordinary stages. `App::router()` and `App::test()` always use those stages; use
a running server to test the planned wire response.

An API `POST` whose handler takes `Params` (or nothing) and then `Json<T>`, `String` or `Bytes`,
and returns `Json<T>` or text (`String`, `&'static str`), is planned the same way on a native
HTTP/1.1 connection. A `String` or `Bytes` write answering text needs no feature; `Json<T>`, read
or answered, needs `json`. The write must pass the host check and then the same-origin check the stages make for every write, with the app's
allowed origins and its HTTPS-only setting. A write the host check refuses takes the ordinary
stages; one the same-origin check refuses gets the same 403 the stages send. Its handler never
runs. The body is read with the scope's limit and deadline, so a body over the limit is still a
413, one that stops arriving a 408, one that is not JSON a 415, 400 or 422 for `Json<T>` and one
that is not UTF-8 a 400 for `String`, answered as on the stages. Besides the read's fields the
plan admits `Content-Type`, `Content-Length`, `Transfer-Encoding` and `Origin`. None of the three
readers can read the credentials, and a cross-site write that carries them is refused before the
handler like any other. A write that offers a compression coding, as a browser's `fetch` does, is
planned too, and answered with the coding, threshold and `Vary` the stages would use. `Expect`
takes the stages.
An app with a `Public` route counts
its writes against the answers it keeps, which only the stages do, so none of its writes is
planned.

Each scope (the app, an area, an API) keeps the security headers and the `Cache-Control` it gives an
answer that brings none of them, made once when the router is built. The scope stores them in
order, including repeated fields. An answer with no header, its `Content-Type` alone, or its
`Content-Type` and then one `Vary` line (a screen's data, a data client's Problem Details from
a page route) can be given those lines in one pass without looking up their names in the
scope; any other answer (a page, an answer with a header of its own), and any answer the
stages would treat differently (one whose request took a nonce, for example), has each
inserted as before. When
serving a buffered API answer directly, Corten can write the fixed security lines with the
response head rather than first copying them into the header map, and the scope's
`Cache-Control` and compression's `Vary: accept-encoding` with them unless the answer has a
`Vary` of its own. The plain buffered body has
room for a policy index, so deferring the lines needs no second box. The wire order and bytes
are the same. An HTTP/1.1 GET that the plan above admits (a qualifying `Json<T>`, `String` or
`&'static str` route, with `Host` and only the fields it allows) takes that planned path
and never uses this deferral; one it declines takes the ordinary stages and can still defer.
Public routers, outer layers, access logging and `corten dev` keep the ordinary path, and so
does every answer the eligibility gate in [design Choice 28](../design.md#choice-fixed-stages)
excludes: among others, a status other than `200`, a request that drew a form's submit key, and
an answer with any header but one `Content-Type`, or one
`Content-Type` and then one `Vary`, before the policy is added. The lines are made when the app
starts and say nothing of who asked, so an answer read from who asks can leave them to the head as
well, and so can one the request lets Corten compress. Such an answer looked up a `Caller` (even
where there is none), a `ClientIp` or a `ConnectionInfo`, took `ClientZone` or called
`req.provided()` (whether or not there is a value), called `req.zone()` or drew a date under
`App::zoned_dates` where the visitor's zone is known, called `req.notice()` where there is one, or
drew a layout read that looked up who asks. It stays private, as the lines say `private, no-cache`.
An app without the default
`Cache-Control` (`Policy::without_default_cache_control`) has no lines compiled for its scopes, so
all its staged answers keep the ordinary path. A page's own document takes
the same deferral when served directly: the page
`Req::page` makes, with nothing added to it but cookies (a notice adds a header of its own), to a plain `GET` for the document that names no
`If-None-Match`, outside `corten dev`. A page that sets a cookie is still `private`. Its security lines are what the
stages give it, sent in the same place, before `Cache-Control`. A `HEAD`, a conditional
`GET` and its `304`, the runtime's navigations and actions, a request for data, a public page,
a redirect and the error page keep the ordinary path for the document. Any other answer of a
page scope that is given its lines in one pass (a handler's text or JSON with its type alone,
for example, or its HTML where the policy gives a document no line of its own) takes the
scope's lines as one block the same way, to a `GET` that names no `If-None-Match`,
under the same gate; an answer whose request took a nonce keeps the
ordinary path, so its nonce is new each time.
What a request costs through the stages, and what each change to them saved, is counted in
[Performance](../performance.md#the-request-path).

For the server's native HTTP/1.1 connection, a staged API's `GET` or `HEAD` can use a plan made
at startup. The handler takes only `Params` (or no arguments) and returns `String`, `&'static
str`, or buffered `Json<T>`. When the request carries `Host` and only the client fields listed
[above](#the-request-path), and the host check accepts it, the writer sends the compiled scope
headers, and any negotiated coding, without allocating a response header map. On a connection
whose last request a plan answered, the server does not build the request's header map for a head
the plan may answer either: the plan's checks read the head's lines where they are, and a request
the plan does not answer gets the same map, in the same order, before anything else reads it. Once
a connection sends such a request behind a planned one, it gets every later map built as it is
read, so a client that mixes API reads with pages pays for one map built late. The handler still
runs under its deadline, its failures use the API's error response, and the wire answer is
unchanged. A GET and a POST may share a route, but use a separate handler if the POST reads a
body. APIs with allowed origins, apps in dev mode, scopes with middleware, an outer app layer or
access logging, and other requests or answer types keep the ordinary stages. The public `Router`
always returns the headers in its response.

## Your own middleware

Every request goes through the same stages in the same order, outside in, each needing the one
before it (a route that says `unstaged` goes through none;
[below](#a-route-outside-the-stages)):

1. Compression is negotiated (`Accept-Encoding`); it is applied last. Weights use RFC 9110's
   qvalue grammar (0 to 1, at most three decimals), as `Accept-Language` does. A coding with
   a malformed or repeated weight is ignored rather than given the default weight of 1.
   A comma inside another parameter's closed quoted value does not start a new coding, and
   weight-like text inside that value is not a repeated weight. If the quote never closes, that
   item is ignored and the remaining text is split on commas to recover other codings.
   Only space and tab may surround the weight's `;`, and no whitespace may touch its `=`.
   A coding with no weight still has weight 1. Corten does not recode a response with a
   `Content-Digest` or `Repr-Digest` header, or one that names either field in `Trailer`:
   the digest would not describe the new bytes.
2. A write another site sent is refused (`Failure::CrossSite`), unless its route
   [leaves that to the server behind it](#a-relay-that-leaves-the-same-origin-check-to-the-server-behind-it)
   or takes [a form post from any site](#a-form-post-from-a-site-not-known-in-advance). A browser's gets the error page,
   with the request's `Signal` made for it as in stage 3; its layout reads are not started.
3. The request gets its `Signal`, its nonce and the app.
4. The deadline and the panic catch start (`Failure::TimedOut`, `Failure::Panicked`).
5. The app's middleware, in the order given. The route has been matched, so
   `corten::middleware::MatchedPath` names it (it is absent for an unknown URL, and for a path under an API's prefix
   that a route outside the API matched, which answers with an empty `Allow` whatever its method). Then, for a request under an area's or an API's prefix, its own
   middleware: the areas' (outer first), then the APIs' (outer first), each in the order given.
6. The handler's extractors (a `Caller` is looked up here, only when read), then the handler.
   In an app with layout reads (`App::layout_read`, [views](views.md)), a whole document's `GET`
   starts them as a page route is called, or as a handler takes its `Req`, beside the handler,
   and a write that draws a page rather than redirect starts the reads its page draws once it
   has answered. Either way the page is filled with their values before its answer goes back out
   through 5: a middleware sees the filled page, and the time it measures around `next`
   includes the reads' wait ([design Choice 20](../design.md#choice-layout-reads)).
   A `Public` page, JSON, text or file the app has kept is given here in the handler's place
   ([Caching](#the-pages-the-app-keeps)): stages 1 to 5 ran for the request as for any other,
   and 7 and 8 follow.
7. A failure becomes its route's answer: JSON for a JSON route or a data client, the app's error
   page for a browser. For a failure the request is at fault for (an unknown URL, a wrong method,
   a method no route has (the router's 501, not one a handler or a middleware answers), a refusal other than a 429, a handler's `Refused` included, a request that does not parse),
   the error page starts the layout reads not started yet and waits for them, here, outside 5: a
   middleware sees neither the error page nor that wait.
8. Security headers, `Cache-Control` (private when anything read a caller), then the weak `ETag` on
   an eligible answer to a `GET` or `HEAD` (outside an API and Corten's own paths). A `GET` must
   send `If-None-Match` or explicitly accept a non-identity coding to get a tag: with the `compress`
   feature, only a coding Corten can send, named with a positive weight, counts; without it, any
   named non-identity coding with a positive weight counts, and so does a positive `*`.
   `304 Not Modified` replaces the body when the client's tag matches
   ([design Limit 21](../design.md#limit-etag)), then compression. A middleware sees the `200` with the
   whole body, also when the client gets the `304`. On eligible buffered responses, compression still
   adds `Vary: accept-encoding` even when sending the body as it is, such as when it is too small to encode.

Corten's stages hold the request once and hand it to the first middleware, or straight to the
handler when there is none. The outer stages keep only what they need to finish the response.
They read the incoming request's mode, credentials and cache validators before middleware (under
an API they do not read the mode: nothing there depends on it). Those
decisions and the error page's saved request are not changed by middleware edits. A `Req` taken
by middleware or the handler reads the headers there, including edits by an earlier extractor.
The WebSocket origin check and the choice of notice cookie also use the URI at extraction.
If middleware replaces a whole URL with a path, those two use `Host`, not the authority the
stages used for admission. As before, an `Origin` matching that `Host` can pass the handshake
check or match for the notice cookie even though admission never judged that name. Preserve the authority when rewriting the path if these must agree.
For an API or data request there is no HTML error snapshot: a session cookie can settle the cache
decision without reading `Authorization`.

Access logging (`App::access_log`) is outside this order, and outside `App::layer`: it sees the
finished response, including refusals that never reached a middleware and an error page or
`304` that replaced what the middleware saw. An `unstaged` route is logged too when enabled.

A step of the app's own is a `Middleware`, given once to `App::middleware`; several are a tuple,
run in order:

```rust
use std::{sync::Arc, time::Duration};
use corten::{http::{HeaderValue, IntoResponse, Request, Response}, prelude::*, security::Nonce, Signal};

/// Gives each request an id, for its answer's `X-Request-Id` and for the page.
struct RequestId;

#[derive(Clone)]
struct Id(Arc<str>);

impl Middleware for RequestId {
    async fn call(&self, req: Request, next: impl Next) -> Response {
        let id = Nonce::generate().0; // 128 random bits as text
        if let Some(signal) = req.extensions().get::<Signal>() {
            signal.provide(Id(id.clone())); // for `req.provided::<Id>()`
        }
        let mut res = next.run(req).await;
        res.headers_mut().insert("x-request-id", HeaderValue::from_str(&id).expect("ASCII"));
        res
    }
}

struct RateLimit;

impl Middleware for RateLimit {
    async fn call(&self, req: Request, next: impl Next) -> Response {
        if req.headers().contains_key("x-flood") {
            return Refused::too_many(Duration::from_secs(30)).into_response();
        }
        next.run(req).await
    }
}

async fn error_page(failure: Failure, req: Req) -> HtmlResult {
    let (title, text) = failure.default_text();
    let id = req.provided::<Id>();
    req.page(html! {
        <Layout req={&req} title={title}>
            <p>{text}</p>
            if let Some(Id(id)) = &id { <p>"Request "{id}</p> }
        </Layout>
    })
}

fn app() -> App<impl Middleware> {
    App::new(Routes::new()).middleware((RequestId, RateLimit)).error_page(error_page, ())
}
# #[component]
# fn Layout(req: &Req, title: &str, children: impl Render) -> impl Document {
#     html! { <html lang={req.lang()}><head><title>{title}</title><Corten /></head><body><main>{children}</main></body></html> }
# }
# #[tokio::main(flavor = "current_thread")]
# async fn main() {
#     let app = app().test();
#     let mut seen = Vec::new();
#     for status in [404, 429] {
#         let ask = app.get(&corten::Local::parse("/nope").unwrap());
#         let flood = corten::http::HeaderName::from_static("x-flood");
#         let answer = if status == 429 { ask.header(flood, "1").await } else { ask.await };
#         let id = answer.headers()["x-request-id"].to_str().unwrap().to_string();
#         assert_eq!(answer.status(), status);
#         assert!(answer.text().contains(&format!("<p>Request {id}</p>")), "{}", answer.text());
#         assert!(!seen.contains(&id));
#         seen.push(id);
#     }
# }
```

An `App` with middleware is another type than `App`, so a function that returns one says
`App<impl Middleware>`, as `app` does. A page that reads a provided value is that visitor's, so it is
sent `private, no-cache` ([views](views.md#the-document)).

Whatever a middleware answers (the 429 above) leaves through stages 7 and 8 like a handler's
answer, so it gets the error page (with the headers it set, `Retry-After` included), the security
headers and `Cache-Control`. One that turns a request away answers with a `Refused`
(`too_many`, `forbidden`, `not_found`, `unauthorized`, `unavailable`), which is answered in the
request's mode as a `Caller`'s refusal is: the error page for a browser, JSON for an API or a data
client.
A middleware can
read a `Caller` the same way a handler does (`Caller::<Viewer>::from_request_parts`), and the
handler then reuses that lookup. `ClientIp::of(&mut req)` returns `Ok(Some(ip))` for a known
address and `Ok(None)` when there is no address. If the trusted proxy settings are missing, it
returns `Err(error)` instead; a rate limiter should return `error.into_response()` so the request
gets a 500 rather than passing uncounted. Use it in `App::middleware`, not an outer `App::layer`
that runs before the request has those settings. The tuple is resolved when the crate compiles, so nothing is
boxed: a middleware that only passes the request on costs about 230 instructions (its `async fn`
moves the request into its future).

When forwarding the same request, edit its headers with `req.headers_mut()` or its body with
`req.body_mut()`, then pass it to `next.run(req)`. If an extractor needs the parts, split
the request with `req.into_parts()` and pass `Request::from_parts(parts, body)` to `next.run`,
as [the auction's bid limit](../../examples/auction-room/src/app.rs) does. The original parts
carry the request's extensions, including its cancellation signal and any caller lookup already
made. Copying just the method, URI and headers into a new request drops that context, so a
handler that takes `Req`, `Signal`, a body reader, `ClientIp` or `ClientZone` then rejects with
500 instead of falling back.

Middleware that belongs to part of the app is given to that part, an area or an API, and runs for
every request at its prefix, never by a path the middleware compares. A request anywhere else
never meets it:

```rust
# use corten::{http::{Request, Response}, prelude::*};
# struct WriteLimit;
# impl Middleware for WriteLimit {
#     async fn call(&self, req: Request, next: impl Next) -> Response { next.run(req).await }
# }
#[corten::routes(area = Items)]
mod items {
    #[route("/items")]
    pub struct Items;
}

#[corten::routes(api = ApiRoot)]
mod api {
    #[route("/api")]
    pub struct ApiRoot;
}

let app = App::new(Routes::new())
    .area(|area| items::area(area).middleware(WriteLimit))   // the item pages' forms
    .api(|routes| api::api(routes).middleware(WriteLimit)); // the partner API
# let _ = app.router();
```

Like an area's deadline and policy, its middleware covers every request at its prefix or under
it: its routes, its nested areas' and APIs' (the outer area's middleware runs first), an app
route declared at a path under it, and an unknown URL there. Given again, a middleware runs after what was given before. Each one a request meets costs
one boxed future on top of what it does. In an app with no middleware of its own, the first one
a route's request meets, the outermost area's or API's first, needs no box, save on a route that
says `without(same_origin)` and for a request that looks its area up by its path (below). Several
given together, `.middleware((A, B))`, count as one. In an app where no area or API has any, a request
goes through the app's middleware
alone, with no boxed step. card-market limits writes this way. A request finds its area's or API's
middleware, with its deadline, body limit and policy, on the route it matched, resolved once when
the app starts. Only an unknown URL and a route that can match a path under another prefix (an
area's, an API's, or one of Corten's own: `/corten/`, the assets') look them up by the request's
path, a scan of the prefixes. Which routes can is counted segment by segment, a parameter
matching one segment and a catch-all the rest: an app's `/{*rest}` can, and so can `/{slug}`
beside an area at `/shop`, but not beside `/shop/desk` or in an app with no areas.

A tower layer still goes around the whole app (`.layer(l)`), outside the router and every stage, for
what must see the raw request first: a cap on body size. It sees the request before its route is
matched, so with no `MatchedPath`, and is made once for the whole app, so a limit it keeps counts
every route's requests together. It sees each request a client sends, not one Corten makes inside
the app: a call to an MCP tool that is a route reaches that route through the router and its
middleware, past the layers, which saw only the MCP request, a `POST` to the endpoint's path
([Route-derived MCP tools](requests-and-forms.md#route-derived-mcp-tools)). A check that decides by
path or method belongs in middleware, which sees the call as its route's request.
There is no layer for one route: what a route needs is in its handler's arguments (an
extractor) and its return type.

### A route outside the stages

A route whose answer must cost as little as the server allows, and is the same for everyone who
can reach it (a public figure behind a CDN, a value every client polls), says `unstaged` in its
routes module, the app's, an area's or an API's; the probes a load balancer sends are Corten's own
`/health/live` and `/health/ready`. It goes through none of the stages above: no same-origin
check, signal or deadline, no middleware (the app's, its area's or its API's), no error page,
security headers, `Cache-Control`, tag, compression or allowed origins. What it keeps adds no
stage: the host check every request meets (a name the app does not answer to gets `421`, and a
request HTTP does not allow `400`),
`X-Content-Type-Options: nosniff` and `Content-Security-Policy: sandbox` on its answer (below),
a panic answered `500`, and, under an API's prefix, the API's JSON for a failure. Its handler's
answer is otherwise sent as it made it, a raw `Response` too, and every other route keeps every
stage, so the fast route and a page that needs all of them sit side by side:

```rust
use corten::{http::Response, prelude::*};

#[corten::routes]
mod url {
    #[route("/ping", get = ping, unstaged)]
    pub struct Ping;

    #[route("/", get = home)]
    pub struct Home;
}

#[corten::routes(api = ApiRoot)]
mod api {
    #[route("/api")]
    pub struct ApiRoot;

    #[route("/api/figure", get = figure, unstaged)]
    pub struct Figure;
}

async fn ping() -> Response {
    let text = "text/plain; charset=utf-8";
    Response::builder().header("content-type", text).body("pong".into()).unwrap()
}

async fn figure() -> NoStore<JsonResult<u32>> {
    NoStore(Ok(Json(42)))
}

async fn home(req: Req) -> HtmlResult {
    req.page(html! { <html><head><title>"Home"</title><Corten /></head><body><main></main></body></html> })
}

let app = App::new(url::router()).api(api::api);
# let _ = app.router();
```

The listings-feed example serves the sequence its failover benchmark reads this way, bounding its
own wait for Postgres.

The route says it where it is declared, so a reader of the routes module sees which routes skip
the stages. What the compiler can check, it does:

1. The handler takes only the request's method and URL (`Params`, `Method`, `Uri`) and the module's
   `State`
   (`corten::answer::Unstaged`). `Req`, `Signal`, `Nonce`, `Caller` and `ClientIp` read what a stage
   gives; `HeaderMap` and the whole `Request` read the visitor's cookies and credentials, which no
   stage would keep a shared cache from storing; and `Form`, `Json`, `Bytes`, `String` and
   `Upload` read the body, which no deadline there bounds. None compiles there.
2. It answers reads only: `get` (which `HEAD` takes too), never `post` or another method, since
   no same-origin check keeps another site from sending it a write (a form posted to it needs no
   preflight).
3. A routes module with `caller = ..` cannot have one, since every route there takes the caller.
   Nor can a route whose path can answer at a path of Corten's own, as far as the path shows: a
   first segment that is a parameter or a catch-all (`/{section}/ping`, `/{*rest}`, which can
   stand at `/corten/`), a path under `/corten`, or a parameter after `/health`
   (`/health/{check}`). When it starts, the app refuses the rest: one that can match a path the
   app adds (under its assets, the PWA's files and offline page, an API's or area's companion
   routes), one declared outside the module of the innermost area or API whose prefix holds its
   path (`/docs/ping` in the app's routes beside a `/docs` area), whose settings it would skip
   where a reader of that module would not see it, one whose parameter can reach an area's or
   API's prefix (`/pay/{step}` beside an API at `/pay/api`), and one whose path another module
   routes too (`/feeds/{id}.json` beside an unstaged `/feeds/{n}.xml` is the same path to the
   router), where the methods it lacks would answer with no stage.
4. `no_store`, `rows` and `gives(..)` are applied by stages, so an unstaged route does not say
   them; an unstaged handler that must not be kept returns `NoStore<..>` itself. Nor does it say
   `patches`: its handler takes no `Req`, so it cannot answer a patch.
5. It is not a page: `Req::serves` does not send a visitor there after sign-in, and a link to it
   is never prefetched (it does not say `prefetch = ..`). A link a visitor follows to it takes
   `download` or `data-reload`, as one to a `Media` does: without them the runtime fetches it as a
   page, finds it is not one, and loads it again, so the handler runs twice. A link carries
   only what its route says about prefetching, not that it is not a page, so Corten does not add
   `data-reload` for it, as it does not for a link to any route that answers data.

What it gives up is the app's to weigh. Nothing ends its handler at a deadline: one that waits on
another service bounds the wait itself (a pool's acquire timeout, a client's). A middleware of
the app's, its area's or its API's does not cover it, so neither does a rate limit or a check of
theirs, and an API's allowed origins are not sent: a partner's page reads it only if its handler
sends `Access-Control-Allow-Origin` itself, and only with a request that needs no preflight (a
preflight's `OPTIONS` gets the route's 405). A handler that panics is logged and answered `500`
(plain, or the API's JSON under an API's prefix). A 5xx it answers is logged when it is a
`corten::Error`, which logs itself, or under an API's prefix when Corten renders a held plain-text
failure. If there is no usable detail, the server logs that fact without adding a detail to the response.
Under an API's prefix a failure (the handler's, a path that does not parse, a method it has no handler for)
is the API's Problem Details document, or its `Api::errors` shape, as every failure there is;
anywhere else a failure is sent as the handler made it: a `JsonResult`'s `Err` is the status's
reason as plain text, and a path that does not parse is the extractor's plain-text rejection.
No stage gives its answer a CSP or `frame-ancestors`; a document it builds from what the request
says (HTML, SVG) would run script on the app's origin, where it can read every other page with
the visitor's cookies, but for the sandbox below. An unstaged answer is data (text, JSON, a file)
with its `Content-Type` set, as `&'static str` and `String` set it and a raw `Response` does not
until the handler says. Every unstaged answer gets `X-Content-Type-Options: nosniff`, which keeps
a browser from taking it as another type and a page of the app's from loading it as a script, and
a `Content-Security-Policy: sandbox` header of its own beside any policy the handler set: a
browser enforces every policy it is sent, so whatever type the answer says, a document it sends
(an uploaded SVG a `Media` sends) runs no script on the app's origin. The sandbox leaves data
alone, and a PDF the browser opens (a `Media::inline`, or one with no `Content-Disposition`)
still shows in its viewer in Chrome, Edge and Firefox (checked in Chrome 156, Edge 157 and Firefox
157). Safari was not run: WebKit's bug tracker records that its viewer showed nothing for one
until a fix in December 2024. A PDF that must open in every browser is sent from a route with
stages, or as a `Media::attachment`, which a download saves without making a document. Neither
header reads the answer's type or policy, so no type or policy a handler writes gets past them; an
answer whose own script must run is a page, not an unstaged route's. Its answer has no
`Cache-Control` unless the handler sets one, so a shared cache may keep it by its own rules
([Caching](#caching) describes the stages' rules, which it does not meet): an answer that changes
says so (`NoStore`, which sends `private, no-store`, or `Public`), as the figure above does. One
that sets a cookie is `private, no-cache` (`private, no-store` when it says `no-store`), whatever
caching it says, and it and a `NoStore` one (a `NoStore<Relay>`'s upstream headers included) lose
any `*-cache-control` header and the other caching headers a CDN reads first that
[Caching](#caching) lists (`Surrogate-Control`, `Edge-Control`, ...), so no shared cache hands one
visitor's cookie or one-time answer to another; a `304`, a `206` or the answer to a `HEAD` that does
not say `private` or `no-store` itself goes out without the cookie
([why](#the-pages-the-app-keeps)). One that sets a cookie carries that with it, as a staged answer
does: another app of Corten's whose staged middleware relays it inline and takes the cookie off still sends it as that visitor's ([Caching](#caching)).
In an app whose policy says `Policy::hsts`, every answer from an unstaged route's path carries
`Strict-Transport-Security` as a staged answer does: its handler's, the host check's `421` and
`400`, the router's `404`, `405` and `501`, and a panic's `500` (the API's JSON under its prefix
too). Without `hsts` none of them carries it.
When an unstaged handler draws a form's new submit key, its answer must not be shared
([Caching](#caching)). Corten watches handlers that return `Public`, a raw `Response`, an
app-defined answer type, or a JSON answer (`JsonResponse` can replace its response). It also
watches these types inside `NoStore` or a tuple, including a tuple whose header part can
return a raw `Response` on error. A watched answer whose handler drew a key goes out like one
that sets a cookie, even when another app relays it inline, and loses any `ETag` it was given.
An unstaged handler returning plain text alone runs without this watch.
A request for a method the route has no handler for gets a plain 405 with the router's `Allow`,
or a plain 501 with none when no route in the app has a handler for the method ([error
pages](#error-pages)), and one whose segment lacks the route's suffix (`/feeds/x` for `/feeds/{name}.xml`) a plain 404,
each with the headers every unstaged answer gets, not the app's error page (the API's JSON under
an API's prefix); any other unknown URL is still the app's 404, inside its
stages. A tower layer the app puts around the whole app (`.layer(l)`) still goes around it, and
so does `serve`'s handling of connections: the head's size and time, connection limits, and
shutdown, which lets an unstaged route's request run for the longer of the shutdown grace and the
app's longest deadline, since it records none of its own.

The same JSON takes 7,030 instructions a request from an unstaged route and 17,723 through the
stages beside it (in process, with jemalloc). [Performance](../performance.md#an-unstaged-route)
says how that was counted and what the host check adds.

### A route without some stages

Between every stage and none, a route can name the stages it goes without, where it is declared,
with `without(..)` in its `#[route(..)]`. The words are the route's, so they hold for each of its
handlers, reads and writes. Four stages have a word, each because a route that names
it alone measured fewer cycles a request than the same route keeping it
([Router layers](../router-layers.md#the-order-it-is-built-in), step 5):

1. `deadline`: no deadline ends the handler, and it gets no `Signal`. For a handler that answers
   at once or bounds its own wait.
2. `error_pages`: a failure goes out as the handler made it, not as the app's error page. Outside
   an API only, where an API's JSON for a failure is kept by every route.
3. `compression`: the answer is never coded and does not vary on the client's `Accept-Encoding`.
   In an API the offer is not read; outside one it is still read to decide whether to tag a
   page's answer, as for a route that keeps the stage (below).
4. `allowed_origins`: in an API's module only. The API's allowed origins are not read for this
   route: Corten sends no `Access-Control-Allow-Origin` for it and answers no preflight, so only a
   page of the app's own origin, or a client that is not a browser, reads it. A preflight's
   `OPTIONS` gets the route's 405, or on a route with an `any` or `options` handler runs that
   handler, whose answer Corten adds no `Access-Control-Allow-Origin` to either. A write from one
   of those origins is refused `403`, as any other site's is. The WebSocket such a route answers
   opens for the app's own pages, for a client that is not a browser and for the sites
   `Policy::allow_origin` names, not for the API's. Such a
   route can take the API's planned read or planned write
   ([design Choice 28](../design.md#choice-fixed-stages)), which an API that names an origin
   otherwise gives none of its routes.

```rust
use corten::prelude::*;

#[corten::routes(api = ApiRoot)]
mod api {
    #[route("/api")]
    pub struct ApiRoot;

    #[route("/api/figure", get = figure, post = set_figure, without(allowed_origins, compression))]
    pub struct Figure;
}

#[corten::routes]
mod url {
    #[route("/version", get = version, without(deadline, error_pages))]
    pub struct Version;
}

async fn figure() -> JsonResult<u32> {
    Ok(Json(42))
}

/// Reads a body, so its route keeps the deadline that ends the read.
async fn set_figure(Json(figure): Json<u32>) -> JsonResult<u32> {
    Ok(Json(figure))
}

async fn version() -> &'static str {
    "1.4.2"
}

let app = App::new(url::router()).api(|api| api::api(api.allow_origin("https://partner.example")));
# let _ = app.router();
```

Every other stage is kept: the middleware, the security headers and the cache rule have no word,
since going without them measured no saving, and nothing removes what an `unstaged` route keeps
either (the host check, `nosniff` and `sandbox`, a panic's `500`, an API's JSON for a failure and,
under `Policy::hsts`, `Strict-Transport-Security`). Each of these routes keeps the same-origin
check on a write too: its word, `same_origin`, is not for speed but for a post that has to come
from another site, with rules of its own
([below](#a-form-post-from-a-site-not-known-in-advance)). The rules, each checked when the crate
compiles unless it says otherwise:

1. `unstaged` beside `without(..)`, `without()` with no word, a word twice and a word that is not
   one of these are errors.
2. A handler of a route without `deadline` takes only readers of the request line and head:
   `Params`, `State`, `Method`, `Uri`, `Version`, `HeaderMap`, `Caller` and `ConnectionInfo`
   (`corten::stage::WithoutDeadline`). It reads no body (`Json<T>`, `Form<T>`, `Upload<T>`,
   `String`, `Bytes`, `Body`): a body is read under the route's deadline and body limit, so a
   route whose handler takes one keeps `deadline`, and may name the other words. One without
   `error_pages` takes none that a page or an app's error page needs: not `Req`, `Caller`, the
   whole `Request`, `Upgrade`, `LiveSince` or `feed::Since`
   (`corten::stage::WithoutErrorPages`). An extractor of the app's own takes either only if the
   app implements that trait for it, and on a route without `deadline` only if it reads the
   request's head alone.
3. A route without `deadline` or `error_pages` does not answer a page, a live stream, a feed, a
   `Relay` or a protocol switch (`Answer::KEEPS_STAGES`): text, JSON, a status or a file.
4. Outside an API, `without(deadline)` comes with `error_pages`: the app's error page answers a
   deadline, and it is a page drawn for whoever is asking.
5. When the app starts, a route without `deadline` refuses to run where a middleware does (the
   app's, its area's or its API's): a middleware is given the whole request, and the deadline
   is what ends one that waits on it. Keep the deadline, or say `unstaged`, which goes without
   the middleware too.
6. When the app starts, a route that names words is held where `unstaged` is (rule 3 of
   [the section above](#a-route-outside-the-stages)): declared in the module of the innermost
   area or API that holds its path, with no parameter that reaches another prefix, no path
   another module routes and none that meets Corten's own.
7. When the app starts, a route without `allowed_origins` refuses to run in an API that allows
   no other origin, since it has none to go without: remove the word. An app whose API takes its
   origins from configuration (`api.allow_origin(..)` for each one a setting lists) stops there
   when the setting names none, so name the word only where an origin is always allowed.

What the route answers otherwise is what it would answer with every stage, less that stage's
work: the same security and cache lines, and the host check's refusal and a panic's `500` as
for any route of the scope. Without `error_pages` the app's page is what goes, and only that: a
failure goes out as it was made (an `Error`'s status in plain text, and a JSON route's problem
JSON as with the page), a failure Corten makes with no body (a `501` for a method no route has, a
bare status) says its status in plain text, a body the handler cannot read, or one past its limit
or its deadline, is refused in plain text, and a cross-site write is refused in plain text where
the page would have drawn its refusal. A request for data gets what it gets with the page: every
failure, the `501` among them, as problem JSON, and a cross-site write's refusal in plain text. A
request is for data when the first media type of its `Accept` is `application/json` (its
parameters aside, in any case) and the runtime's `corten` header does not name a mode: `corten:
nav`, `action` or `page` comes first and makes it a request for a page. Without `compression` a page still gets the `ETag` a browser
that offers a coding revalidates with, and its `304` names no coding in `Vary`.

### A form post from a site not known in advance

Some sign-in providers send the visitor back with a form: OpenID Connect's
`response_mode=form_post` and SAML's POST binding have the browser post the answer from the
provider's page to a route of the app's. That is a write another site sent, which every route
refuses. Where the app knows the provider's origin, `Policy::allow_origin("https://id.example")`
lets it through; it does so on every write of the app, with the visitor's cookies. Where it does
not (each customer brings its own SAML server, or the provider's page sends no referrer, so its
form says `Origin: null` as any sandboxed frame does), one route says `without(same_origin)`, and
any site may post to it.

So anyone can have any visitor's browser post anything there, and three checks are the app's own.
Leave out one and the route is a hole:

1. The provider wrote the answer: its signature, issuer, audience and expiry, by the protocol's
   library.
2. It answers a sign-in this app began, and does so once. The app makes a `state` and a `nonce`
   for each sign-in and keeps the `nonce` under the `state`. The provider sends the `state` back
   beside its answer and writes the `nonce` into what it signs.
3. This visitor's browser began it. A cookie given out at the start says so.

The post makes the first two. Its handler never learns whose browser sent it, and no
`SameSite=Lax` cookie comes with another site's post anyway. So it compares the `nonce` kept under
the `state`, puts the answer in that sign-in's place under a new key and redirects to a `get` with
that key. The browser asks for that one with its cookies, and it makes the third check and signs in:

```rust
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use corten::{
    http::{HeaderMap, StatusCode, Uri},
    prelude::*,
    security::cookie::{self, SetCookie},
    Error,
};

#[corten::routes(state = Shared)]
mod url {
    #[route("/account", get = account)]
    pub struct Account;

    /// A link starts it, not a form: a form's redirect to a site the policy does not name is blocked.
    #[route("/sign-in", get = sign_in)]
    pub struct SignIn;

    #[route("/sign-in/return", post = returned, without(same_origin))]
    pub struct Return;

    #[route("/sign-in/finish", get = finish)]
    pub struct Finish {
        pub key: String,
    }
}

/// Sign-ins under way: by `state` until the provider answers, then by the key `returned` makes. In
/// the database where the app runs more than once.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<HashMap<String, Started>>>);

struct Started {
    /// The cookie of the browser that began it, which the provider never sees.
    browser: String,
    /// What the provider has to write into its answer.
    nonce: String,
    until: Instant,
    /// Whom the answer names, once it has come.
    user: Option<User>,
}

struct User {
    id: u64,
}

impl Shared {
    /// Anyone can begin a sign-in, so there is a limit to how many are kept.
    const MOST: usize = 10_000;

    fn keep(&self, key: &str, started: Started) -> corten::Result<()> {
        let mut kept = self.0.lock().expect("no holder panics");
        if kept.len() >= Self::MOST {
            kept.retain(|_, started| started.until > Instant::now());
        }
        if kept.len() >= Self::MOST {
            return Err(Error::status(StatusCode::SERVICE_UNAVAILABLE));
        }
        kept.insert(key.to_owned(), started);
        Ok(())
    }

    /// The `nonce` of a sign-in this app began and nobody has answered, or a refusal.
    fn nonce(&self, state: &str) -> corten::Result<String> {
        let kept = self.0.lock().expect("no holder panics");
        let waiting = kept.get(state).filter(|at| at.user.is_none() && at.until > Instant::now());
        Ok(waiting.ok_or_else(|| Error::status(StatusCode::FORBIDDEN))?.nonce.clone())
    }

    /// Puts whom the answer names in the sign-in's place, under `key`. One lock for both, so one
    /// answer gets there and it needs no room of its own (one transaction in a database).
    fn answer(&self, state: &str, key: &str, user: User) -> corten::Result<()> {
        let mut kept = self.0.lock().expect("no holder panics");
        let started = Self::take(&mut kept, state, false)?;
        kept.insert(key.to_owned(), Started { user: Some(user), ..started });
        Ok(())
    }

    fn answered(&self, key: &str) -> corten::Result<Started> {
        Self::take(&mut self.0.lock().expect("no holder panics"), key, true)
    }

    /// Takes it out, so each step is made once. A step that is not the next one takes nothing.
    fn take(kept: &mut HashMap<String, Started>, key: &str, answered: bool) -> corten::Result<Started> {
        let next = kept.get(key).is_some_and(|at| at.user.is_some() == answered && at.until > Instant::now());
        next.then(|| kept.remove(key)).flatten().ok_or_else(|| Error::status(StatusCode::FORBIDDEN))
    }
}

#[derive(Fields)]
struct Answer {
    state: String,
    id_token: String,
}

async fn sign_in(req: Req, State(shared): State<Shared>) -> HtmlResult {
    // Each is 128 bits from the operating system's random source, as text a cookie and a URL carry.
    let (state, nonce, browser) = (random_token(), random_token(), random_token());
    // Beside them, the client's id, its `redirect_uri` and `scope=openid`.
    let provider = Uri::try_from(format!(
        "https://id.example/authorize?response_type=id_token&response_mode=form_post&state={state}&nonce={nonce}"
    ))
    .map_err(Error::new)?;
    let cookie = SetCookie::new("__Host-sign-in", &browser).max_age(600);
    let until = Instant::now() + Duration::from_secs(600);
    shared.keep(&state, Started { browser, nonce, until, user: None })?;
    Ok(req.redirect(&provider)?.with_cookie(cookie))
}

/// Any site can send this. It signs no one in.
async fn returned(req: Req, State(shared): State<Shared>, Form(answer): Form<Answer>) -> HtmlResult {
    let Some(user) = verify(&answer.id_token, &shared.nonce(&answer.state)?) else {
        return Err(Error::status(StatusCode::FORBIDDEN));
    };
    // A new key, which only the browser that sent this post is given. Whoever began the sign-in
    // knows its `state`, and could ask for the answer under it before that browser does.
    let key = random_token();
    shared.answer(&answer.state, &key, user)?;
    req.redirect(&url::Finish { key })
}

async fn finish(
    req: Req,
    Params(url::Finish { key }): Params<url::Finish>,
    State(shared): State<Shared>,
    headers: HeaderMap,
) -> HtmlResult {
    let started = shared.answered(&key)?;
    // The browser that sent the post, by its key, is the one that began the sign-in, by its cookie;
    // one with another cookie, or none, has used the answer up.
    let began = cookie::get(&headers, "__Host-sign-in") == Some(started.browser.as_str());
    let Some(user) = started.user.filter(|_| began) else {
        return Err(Error::status(StatusCode::FORBIDDEN));
    };
    let session = start_session(user.id);
    Ok(req
        .redirect(&url::Account)?
        .with_cookie(SetCookie::new("__Host-session", &session))
        .with_cookie(SetCookie::remove("__Host-sign-in")))
}

/// The provider's library: the signature by the provider's keys, the issuer, the audience, the
/// expiry, and that the token's `nonce` is the one given here. A stand-in that refuses every
/// answer, so a copy refuses until the real check replaces it.
fn verify(_id_token: &str, _nonce: &str) -> Option<User> {
    None
}
# fn random_token() -> String { "a-token".to_owned() }
# fn start_session(_user: u64) -> String { "a-session".to_owned() }
# async fn account(_: Req) -> &'static str { "yours" }

let app = App::new(url::router(Shared::default()));
# let _ = app.router();
# // An answer needs no room of its own: one sign-in more is kept here than `keep` lets in.
# let begun = || Started {
#     browser: String::new(), nonce: String::new(), until: Instant::now() + Duration::from_secs(600), user: None,
# };
# let full = Shared::default();
# full.0.lock().unwrap().extend((0..=Shared::MOST).map(|n| (n.to_string(), begun())));
# assert!(full.keep("more", begun()).is_err());
# full.answer("0", "key", User { id: 7 }).unwrap();
# assert!(full.answer("0", "again", User { id: 7 }).is_err() && full.nonce("key").is_err());
# assert!(full.answered("key").is_ok_and(|at| at.user.unwrap().id == 7) && full.answered("key").is_err());
```

What is tried against such a route, and what refuses it:

1. **A stolen token**, posted by its thief under the `state` of a sign-in of their own: the token
   has another `nonce`. Posted under its own `state`, if the thief has that too, it is refused
   when the sign-in has been answered. Otherwise the answer waits for a cookie the thief does not
   have, and the visitor signs in again.
2. **The same post again**: the first one's answer took the place of what was under its `state`.
3. **A sign-in the visitor did not begin.** Someone has the visitor's browser post an answer
   that names themselves, to have the visitor work in their account: the browser's cookie is not
   the one kept with that answer.
4. **A link to the provider that carries the thief's `state` and `nonce`**: the visitor's own
   provider signs an answer that names the visitor, for a sign-in the thief began. Only the
   visitor's browser is given the key, and only the thief's has the cookie, so neither finishes.
5. **A second tab** is no attack: beginning again replaces the cookie, so the sign-in begun last
   finishes, and the one in the earlier tab is refused and has to begin again. Any site can do that
   to a visitor by sending their browser to `/sign-in`, a nuisance that signs no one in.

Beginning sign-ins until the limit is reached keeps others from signing in for ten minutes, so
`/sign-in` belongs under the app's rate limit.

The `__Host-` in the cookies' names has the browser refuse one that another host set for the whole
domain, which a page on a sibling subdomain could otherwise put in place of the visitor's. Keep
`__Host-sign-in` `SameSite=Lax`, as `SetCookie` makes it: a `strict()` cookie is not sent on the
redirect that follows another site's post, so `finish` would refuse everyone. For the same reason a
session cookie that is `strict()` is not sent on the way to `/account`: the visitor is signed in, but
that first page is drawn as for someone who is not, until they follow a link on it.

What the word needs and does, each checked when the crate compiles unless it says otherwise:

1. The route's only handler is `post = ..`, in a module without `caller = ..` and with no
   `tool`. A read never meets the check, and no form sends another method. It is not in an API's
   module: an API says which sites may write to it with `Api::allow_origin`, or
   `Api::allow_any_origin` for every one. Where an API's prefix is `/`, every path is the API's and
   there is nowhere to declare such a route: give the API a prefix such as `/api`.
2. The handler takes nothing that can tell who is asking: not `Caller` or `Option<Caller>`,
   `HeaderMap`, the whole `Request`, `RelayRequest`, `ConnectionInfo`, `ClientIp`, `ClientZone`, `Upgrade`,
   `LiveSince` or `feed::Since`. It takes the route's `Params`, `State`, `Signal`, `Req` and a body.
   An extractor of the app's own is refused unless the app implements
   `corten::stage::WithoutSameOrigin` for it, which says it never reads who is asking, from the
   request, the connection or what a middleware provided.
3. At run time, a post to the route loses its `Cookie` and `Authorization` headers before any
   middleware runs, whichever site sent it, the app's own too. So a middleware, what it provides
   (`req.provided`), the notice, a signed cookie, a layout's reads and the error page all find a
   visitor who is not signed in. A middleware that turns away whoever is not signed in turns
   every post to this route away.
4. The host check, the deadline, the body limit, the middleware and the security headers are as on
   any route. The word goes beside the others, and when the app starts its route is held where
   theirs are (rule 6 of [the section above](#a-route-without-some-stages)). So a path that begins
   with a parameter, `/{tenant}/saml/acs`, does not start in any app, since it could answer under
   Corten's own `/corten/`: write `/sso/{tenant}/acs`.

What Corten cannot take away, so the app must not act on it for such a route: a header a proxy in
front adds to say who is asking (an identity-aware proxy's), the client's address or certificate
where a middleware reads them, what an `App::layer` found, since it runs before the cookies are
taken off, and being reachable only from an office network the visitor's browser is on. A session
middleware that gives every request without a session a new one would replace the visitor's own on
this route: have it skip this path. And the answer can still set a cookie, so a `returned` that
signed the visitor in itself would compile, and would be the hole of check 3.

The `nonce` is compared in `returned`, by `verify`, with the one `sign_in` kept, as OpenID Connect
has the app do for a token that comes through the browser (Core 1.0, 3.2.2.11). In SAML the request's
id does its work, which the answer names in `InResponseTo`, and `RelayState` that of the `state`. An
answer no visitor asked for (SAML's sign-in started at the provider) has nothing kept to compare:
have `returned` redirect to `sign_in`, which begins one that has. Where the app has more than one
provider, keep beside the `nonce` which one was asked, and check the answer by that one's keys and
issuer alone: any of them can sign an answer that names another one's user.

## Static files

The app's `static/` directory is compiled into the program, so the binary is the whole deploy:
nothing beside it to copy, find at run time or keep in step with the build. `embed!` reads the
directory when the crate compiles and gives each file a constant (`icons/192.png` is
`ICONS_192_PNG`), and a page names a file by it:

```rust,ignore
corten::assets::embed!(pub struct Static = "static"); // from the crate's root

App::new(url::router()).assets(Static)
// in the layout:
<link rel="stylesheet" href={req.asset(Static::STYLE_CSS)}>
```

A misspelled or removed file does not compile. The PWA names its files the same way:
`Manifest::icon(Static::ICONS_192_PNG, "192x192")`, `Screenshot::new(Static::SHOTS_CART_PNG, "1280x720")`
and `Pwa::import_script(Static::SW_PUSH_JS)`; an icon another site serves is a `Uri`, as every URL
outside the app is. The manifest's other members are typed too: `display`, `display_override` and
`orientation` take enums, and the `id` and a `Shortcut` name a page of the app by its route
(`Shortcut::new("Watchlist", &Watchlist)`, with `icon` or `maskable_icon` as the manifest has).
A name that comes from data (a stored picture's path) is `req.find_asset(name)`, `None` when the
directory has no such file. Files are hashed when the app starts, and each is served from memory at
a URL with that version.

An edited file rebuilds the crate. A file added to the directory with no change to the code is in
the program from the next build that compiles the crate (a macro cannot ask cargo to watch a
directory); the Dockerfiles `corten new` writes touch every source before building, so a release
build has every file. `corten dev` reads the directory where `embed!` read it, so it serves a
new file at once, and an edit or a new file there alone restarts the app without compiling it
(a removed file, or any other change, builds). File
names are URLs, so they are letters, digits and `- _ . ~ @ + , = !`; another character is a
compile error. A program with two apps gives
each its own `embed!`. Dotfiles are left out.

Browsers still ask for `/favicon.ico` on their own for a document that names no icon (a PDF, an
image or JSON opened in a tab), and so do feed readers and crawlers. Corten answers that path
from the directory: its `favicon.ico` (`image/x-icon`) when it has one, else its `favicon.svg`
(`image/svg+xml`, the file itself rather than a redirect to its versioned URL,
[design](../design.md#choice-favicon-path)), each sent `public, max-age=86400` with its ETag, so
a browser asks again after a day and gets a 304. With neither it is a 404 with no body, sent
`public, max-age=3600` so an icon added later is seen within the hour, and never JSON, whatever
the client accepts or an API at `/`. Either way no layout read starts and no page is drawn. The file is chosen
when the app starts. A page or API route of the app's that matches `/favicon.ico` takes the path
instead, whatever its methods: one written as that path, or one with a parameter or a catch-all
(`/{*rest}`) that the router would pick for it. Every static file's ETag is compared as
`If-None-Match` is (weakly, a list or `*`), so a proxy that marks it weak still gets a 304.
The fixed icon uses a weak content tag that stays the same when its background-compressed
forms become ready. A versioned file's stored Brotli or gzip tag hashes the encoded bytes.
When Corten selects the validator, a static `304` carries the same tag as the whole `200`,
including the weak tag of a file compressed as it is sent. Corten can settle revalidation
after middleware returns, so middleware can see a provisional `200` that is sent as a `304`.
Forwarding a rebuilt request without all its original request extensions can also defer revalidation.
Middleware that changes the tag depending on the response status must keep its own `200`
and `304` validators consistent.
`If-Match` is checked first, before `If-None-Match` or a range: `*` matches an existing file,
and a list must include the strong tag of the whole representation selected for that request.
A mismatch is a bare `412` with the
selected ETag and `Cache-Control: private, no-store`, not the app's error page. The fixed icon
and a whole file compressed as it is sent have weak tags, so only `*` can satisfy their
`If-Match`. A range sent unencoded still compares against the unencoded file's strong tag.
Corten can settle these conditions in the file handler when it already knows the coding,
for example for a small identity file or stored gzip. If response middleware changes the
validator on an already-settled answer, it is responsible for preserving those conditions.
When a matching range must wait for this decision, Corten slices the selected identity bytes
in their existing response body rather than boxing them again. An empty `416` in that case
names the length of the final unencoded body.

A file is sent with the type its extension names: scripts, styles, HTML, JSON and source maps,
web manifests, images, fonts, `wasm`, video (`mp4`, `webm`), captions (`vtt`), text
and XML; any other is `application/octet-stream`. A `GET` of a versioned URL for a file sent as
it is stored (a video, a font or a raster image, which are never compressed; a file too small to
compress; or any file sent unencoded) answers a `Range`, so a `<video>` seeks without downloading
what it skips: one range of bytes is a `206 Partial Content` with its `Content-Range`, a range
the file cannot hold (one that starts past the end, or an empty suffix) is a bare `416` naming
the file's length (never the app's error page), and several ranges or another unit get the whole
file, as RFC 9110 allows. `If-Range` keeps the range only while it names the file's own strong
ETag, and a `HEAD` is answered whole. An old version's URL is answered the same way from this
version's file, so a page left open across a deploy still plays and seeks its clip (Safari on iOS
plays media only from ranges); while a fleet runs two versions, or when a deploy lands between two
ranges, a player that sends no strong validator may join ranges of a clip whose bytes changed. An
old tag in `If-Range` asks for the whole new file; in `If-Match`, it instead refuses the changed
file with a `412`. A file sent compressed is sent whole, since the
compressed bytes' offsets are not the file's, and so is the favicon, whose URL outlives every
deploy. If middleware supplies its own transfer coding before Corten settles a deferred range,
Corten also sends the whole file once its preconditions pass: a range names representation bytes,
not the wire bytes made by that transfer coding. If `If-Match` fails, the empty `412` does not
carry the discarded body's transfer coding. No answer sends `Accept-Ranges`: browsers ask
for a range without it ([design Choice 37](../design.md#choice-asset-ranges)). The PWA's service worker leaves a range,
an `If-Match` request, and the video or audio a player loads to the network. The worker caches
whole files (including captions and posters), not ranges, and a player does not read a video
back from it, so a video does not play offline. A video is
compiled into the program like every static file
([design Choice 8](../design.md#choice-compiled-static-files)), so a short clip fits; serve long
or many videos from storage of their own.

Scripts name the runtime by its own URL, a hash of its content, so a deploy that changes the runtime
changes it ([Scripts](scripts.md)). A page that imports a script late (an upload field's module, a
component a live fragment or a patch brings) from a server of the other version, during a rolling
deploy or, for a page the old version drew, any time after it, gets a script that names the other
runtime. The browser loads that runtime beside the page's own, or the import fails with a `404` when
a server of the page's version answers, since each serves only its own runtime. A runtime loaded
beside another adds no listener, policy or element, so the page's events are handled once, and its
exports hand each call to the page's runtime: `keep()`, `subscribe()`, `patch()` and `patchRoots()`
act on the page's state as the page's own would, and `ready` is the page's. A page drawn before this
version runs a runtime with nothing to hand to (it is found by its `<corten-live>` definition), so
there, as beside a build without that export, a call throws an error that says to reload the page,
and `ready` rejects with it (beside the handlers runtime, the error says to write the module's URL
with `req.asset` in the page's markup instead: [Scripts](scripts.md)). The next navigation meets the new shell key and loads the whole page,
which ends it. A deploy that leaves the runtime as it was changes none of this
([design Choice 86](../design.md#choice-modules-by-url)).

## Caching

Static files, component scripts, the components' stylesheet and the runtime have content-hashed
URLs and are sent `public, max-age=31536000, immutable`; the PWA's worker keeps them. The icon at
`/favicon.ico`, a fixed path, is sent `public, max-age=86400` ([above](#static-files)). Everything
else `App` serves that does not set `Cache-Control` is sent `private, no-cache`, except a route
that says `unstaged`, whose answer is sent as its handler made it
([above](#a-route-outside-the-stages)): the browser
may keep it but asks again before using it, and no shared cache (a CDN, a proxy) stores it. A
page's layout may show who is asking, so a shared copy could show one user's page to another.

An app that serves no one signed in, or whose every answer is the same for everyone, can send
no default: with `Policy::new().without_default_cache_control()` an answer that says nothing of
caching goes out with no `Cache-Control` and caches apply their own rules. One Corten knows is a
visitor's (it sets a cookie, carries the nonce, drew a form's submit key, or something read a
`Caller` or a value provided for the request, `req.provided`) is still `private, no-cache`, and
so are the answers Corten makes itself and never shares: a host check's refusal, a CORS
preflight's answer, a write the same-origin check turns away and Corten's own failures (an
API's `404`, for example). The setting is the whole app's;
no area or route can choose otherwise. The request's credentials no longer decide it: an
answer to a request with a cookie, for which nothing read a `Caller`, goes out with no line, and a shared cache
may keep it (one to a request with `Authorization` it keeps only when a line allows it).

An answer that is the same for every visitor says so in its type, `Public<..>`:

```rust,ignore
async fn home(req: Req) -> Public<HtmlResult> {
    let page = req.page(html! { <Layout req={&req} title="Home">{view}</Layout> });
    Public::new(Duration::from_secs(60), page).stale_while_revalidate(Duration::from_secs(600))
}
```

The app itself may give that page until it is 11 minutes old, its 60 seconds and the 600 more, while
the handler makes it again ([Past its lifetime](#past-its-lifetime)).

Its handler may only take inputs that cannot tell who is asking (`Params`, `Form`,
`State`, `Req`, `Signal`, `Json`, ..., marked `Anonymous`), so a `Caller`, a `HeaderMap` or a
cookie in a public handler does not compile. Only a successful answer or a redirect is shared;
a failure keeps `private, no-cache`.

`max_age` is the browser's lifetime and every shared cache's. A page whose data changes slowly
(a catalog, a help article) can let a CDN keep it longer than a browser with `.shared(..)`, so the
origin renders it once a day instead of once a minute for each edge:

```rust,ignore
Public::new(Duration::from_secs(60), page).shared(Duration::from_secs(86_400))
// public, max-age=60, s-maxage=86400
```

The lifetimes are values, so one known only when the request is answered (an API's own
`s-maxage`, an operator's setting) is passed the same way. A response sent privately (the rows
below) drops `s-maxage` with `public`. `s-maxage` also forbids a shared cache to serve the page
stale (RFC 9111), so a shared cache that follows it serves neither of the stale directives below
on an answer with `.shared(..)`.

When the app is down, restarting, or answers 500, 502, 503 or 504 during a bad deploy, a cache
holding a recently expired copy serves the error unless the answer allows otherwise.
`.stale_if_error(..)` lets it serve the copy instead (RFC 5861), for up to the given time past
`max_age`:

```rust,ignore
Public::new(Duration::from_secs(60), page)
    .stale_while_revalidate(Duration::from_secs(600))
    .stale_if_error(Duration::from_secs(86_400))
// public, max-age=60, stale-while-revalidate=600, stale-if-error=86400
```

Both stale directives stay on an answer sent privately, for any private cache that implements
them (Chromium and Firefox implement `stale-while-revalidate`, not `stale-if-error`). The app
follows both for [the answers it keeps](#past-its-lifetime), so they work with no CDN in front.

`App` still checks what it can see before it lets a shared cache keep the answer (on every route
but an unstaged one):

| The request or response | Sent |
|---|---|
| a full document, no `Cookie` or `Authorization`, nothing read a caller | as asked, plus `Vary: cookie` |
| a request with a `Cookie` or `Authorization`, or one whose handler or middleware read a caller, or whose page read a value provided for the request ([`req.provided`](views.md#the-document)) | `private, no-cache` |
| a client navigation, a form answer or a data client's JSON from a page route | `private`, same lifetime: only the document is shared |
| a response that sets a cookie, HTML with the request's nonce, a page that draws a form's new submit key (`SubmitKey::field`), or a `Public` answer (or an answer type of the app's own) whose handler drew one, however it rendered it | `private, no-cache`, logged under `corten dev` |

By the second row, a page asked for with a cookie of the app's is `private`, so give a cookie that few
pages read the path those pages are at ([a cart's count](views.md#the-document)).

An answer Corten knows is personal goes out without the caching headers a CDN or proxy reads
before `Cache-Control` that a middleware wrote, whatever its own `Cache-Control` says (none, a
plain `private`, or `no-store`), so a CDN that obeys them does not keep one visitor's answer for
the next: `CDN-Cache-Control` (RFC 9213), `Cloudflare-CDN-Cache-Control`,
`Vercel-CDN-Cache-Control`, `Surrogate-Control`, Akamai's `Edge-Control` and nginx's
`X-Accel-Expires`. Such an answer read a caller, sets a cookie (an unstaged route's too), has the
request's nonce or draws a submit key, or is a `Public` answer to a request with credentials, or
is any answer from an MCP endpoint whose tools take a `Caller` (the list of tools and
`initialize` included). The
answer carries that with it: another app
of Corten's whose staged middleware asks it for an answer inline and relays it (as it is, or
changed in place, its cookie taken off included) sends it the same way, though that app's own
request read no caller. For consistency, Corten also keeps the in-process mark on an already
unshareable failure when its request was marked personal, and on an early HTML refusal when
rendering the error page marked it personal (for example, by reading a `Caller`, the visitor's
date zone, or `ConnectionInfo`). This changes neither HTTP cache headers nor sharing. When the
relayed answer is a failure and the relaying app's error page takes its place (or the PWA's offline
page does), that page is sent the same way too, whatever it says of caching itself. An answer that
middleware makes in place of a relayed answer, or one that nothing made personal, keeps what it
writes. An answer relayed over HTTP carries only its headers. A `no-store` on it goes out
`private, no-store`: some CDNs ignore a bare `no-store`, and none keeps a `private` answer. A
`NoStore` answer, a `Public` one the third row sends as the browser's alone, a refused write's
error page, the error page for a failure Corten made rather than a handler, the one in place of any failure that names
`private` or `no-store` ([Error pages](#error-pages)), and a refusal or the router's own
failure in any other form it goes out in (all below) lose those headers too,
whatever a middleware made of their `Cache-Control` (a `NoStore` one still goes out
`private, no-store`, below, and so does a `Public` one sent as the browser's alone whose header
names `no-store` anywhere: `must-understand`, a second line, or `no-store=1` beside a plain
`private` included). Those names, matched
exactly, are the whole list (a `Public` answer cannot set one either); any other answer keeps the
ones a middleware wrote. An answer that draws a submit key loses a tag (`ETag`) too, not only
the one Corten would make: one the app (`Public::header`), a middleware or a relayed upstream
gave it names a body whose key the browser may already have sent, and a `304` to it would keep
that body. It loses its date (`Last-Modified`) for the same reason: Corten answers no
`If-Modified-Since` itself, but a `304` the app or a middleware gives to one would keep the body
too.

Keeping a personal answer out of a shared cache by any other means is the deployment's: a name
its CDN is configured to read (RFC 9213 allows any), a layer around the app (`App::layer`, which
runs after Corten settles the answer), and an edge rule that caches whatever the origin says. A
submit key marks the answer it is rendered for: a page, a patch, the layout's reads, and a
`Rendered` placed in one; one made with `req.rendered` marks the request's answer wherever it is
placed (in text or `Json<T>` too). A `Public` route's handler is also watched
for a key it draws any other way, rendered to a string and put in JSON, in text, in a file or
relay it made, or in a page as `raw` markup, and such an answer goes out as a page that draws
one does, in every build, with or without the app's kept answers, and on a route that says
`unstaged` too. So is the handler of an answer type of the app's own (one that implements
`Answer`), since it may hold a `Public` answer on one branch, and of `NoStore` or a tuple of
headers around either (a `no-store` there does not take away a CDN's own caching header), or a
tuple whose header part of the app's own refuses with one, since a refusal is the whole answer.
That includes a part returning a raw `Response`: it may have been converted from `Public`, so
a handler that drew a fresh submit key still makes it private.
So is the handler of a page or a JSON answer (`HtmlResult`, `PageOr`, `JsonResponse`, and
`JsonResult<T>`, whose `JsonError` may hold a `JsonResponse`): its `DerefMut` lets the handler
put a `Public` answer it converted in its place (`*page = Public::new(..).into_response()`). The
stages keep the mark past the app's middleware for an answer that comes back through the `next`
of the request they gave it: a middleware that makes a new response of that answer does not take
the mark away, nor one that also gives `next` a rebuilt request, on whatever thread it calls or
polls `next`. This includes keys `req.rendered` drew into text or `Json<T>` when the rebuilt
request kept its page context; without that context, `Req` fails instead of rendering. A
middleware that asks another router for an answer of its own (a router it holds, called on its own)
and makes a new response of that
one must keep the response's extensions (`Response::from_parts` with the parts it was given):
without them this app may tag that answer, keep it, or keep a lifetime a middleware gives it. The watch
sees what the handler draws itself, before it returns: a key a bare render (`to_html()`) draws in
a task it spawned, a blocking task or a thread of its own is not seen, nor is one drawn as a
body is sent after the handler returned (`Media::stream`, a relay's body, a live stream's
fragments), nor one already in bytes the app relays or in a feed's rows. A render that marks the
answer itself (a page's, a patch's, one made with `req.rendered`) does not rely on the watch and is
seen on whatever thread it runs. On a staged route, whatever the answer's type, a key drawn while
the route's extractors and handler run is also seen however it was drawn (a bare `to_html()` in
text or `Json<T>` included), and so are a caller read and a locale negotiated from
`Accept-Language`, even through a `Req` whose signal an extractor of the app's own replaced with
one that carries the page context, or one a handler made itself from the whole request: Corten
notes each on the thread the route's work runs on and gives it to the request's own signal. A
fragment rendered elsewhere (`Rendered`) that holds a key is seen where it is placed. A caller or
`ConnectionInfo` read after an extractor took the signal away still makes the answer private;
`ClientIp` and `ClientZone` fail if they cannot read the scope's settings.
A `Req` the handler takes, or makes itself while it runs, can be moved to a task it spawns and
awaits, a blocking task or a thread of its own: what it marks there is seen too, whatever its
signal. A caller read in such a task also marks the answer when the handler moves the request
or its parts as given (even if middleware rebuilt it), or gives it a `Signal::default()` made
while the route's extractors and handler run. A `Req` still needs the page context; neither a
missing signal nor `Signal::default()` can supply it. Not seen: a bare `to_html()` in such a task,
whose text carries no mark (render with the moved `Req`, `req.rendered`, and place what it gives);
or a caller or `ConnectionInfo` read there with neither a signal nor the rebuilt request's mark
carrier, or with a signal neither tied to the request nor carried by middleware (such as one
made in the task). If you are changing the request's extensions, make the `Req` and read the
caller or connection value in the handler before moving them. The app's error page is watched as a
route is: a key drawn with a replacement carrying page context, or a caller read after an
extractor replaced or removed the signal, keeps it from shared caches. So a `Public` handler
draws its forms itself, an answer whose body may draw a key later is not `Public`, says
`Cache-Control: private` itself and carries none of those headers ([live data](live-data.md)),
and a per-visitor key never goes in a feed's rows, snapshot or replay.

A `Public` answer cannot set a cookie the way a private one does: the page inside
`Public<HtmlResult>` is made for everyone (`HtmlResponse<ForAll>`), and `with_cookie` on it does
not compile. `req.page`, `req.redirect` and the other `Req` methods take who the page is for from
where it goes, the handler's return type or `Public::new`, so a handler, a closure given to
Corten's `get` or `post`, and `Public::new(age, req.page(..))` are written as before. A helper is
where it shows: one that makes a page for a `Public` handler returns
`corten::Result<HtmlResponse<For>>` for any `For` (not `HtmlResult`, a page for one visitor,
which `Public::new` refuses: "is not an answer made for everyone, so it cannot be `Public`"), and one that
wraps a page in `Public` takes `corten::Result<HtmlResponse<ForAll>>`. A `Set-Cookie` header
written by hand is still caught when the answer is sent (the row above).

A `Cache-Control` written by hand (by a middleware, or on an `HtmlResponse`) is kept as written,
except that the last row applies to it, and a caller read makes it private. One that says `private`
or `no-store` on a failure also holds for [the error page in its place](#error-pages). An extractor of the app's own is not `Anonymous` until the app says
so, so a public answer cannot read a credential through one by accident. An `App::api` route has one form only, so its public responses
stay public for clients without credentials. A cache in front of the app must key on `Vary`
(`corten`, `accept`, `accept-encoding`, `cookie` on an answer to a request without one, and
`accept-language` with `App::messages`, unless the handler took the page's locale from its URL, and on any other answer whose handler, error page or middleware read messages in the language the header asks for (`req.t()`) before the answer left the app: a page, built before or after the read, a screen's JSON, an `App::api` answer, a redirect, the error page of a refused cross-site write). Messages read while a streamed body is written come after its headers: negotiate before answering, or keep that answer out of shared caches. A middleware may change the request's `Accept-Language` only before any extractor that reads the request runs: a `Req` keeps the header as it was when extracted, with `App::messages` the locale first chosen holds for the whole request, and a kept page is keyed on the header the handler sees, so once any `Req` has been extracted, leave the header alone. An answer that depends on another header the middleware read needs that header in `Vary` from the middleware, or a private policy. A `Public` text or JSON answer whose handler reads `req.mode` does not name the headers that choose it, as a page does: have a middleware add `Vary: corten, accept`. The [deploy guide](deploy.md#caching) names the setting for nginx, Cloudflare and CloudFront.
A `Public` page in an app with several locales is one copy per `Accept-Language` string in a cache that keys on it, and one language for everyone in one that ignores `Vary`: put its locale in its URL ([Views](views.md#a-locale-in-the-url)), so the cache keys on the URL alone.
`NoStore<..>` keeps an answer out of every cache:
`async fn statement(req: Req) -> NoStore<HtmlResult>`. Back asks the server again for a page that
holds one the runtime drew (a followed link's page, a patch, a part): the runtime takes such a page
off the document as the visitor leaves it, so what they typed there is gone; they come back to the
place they had scrolled to. For a page the browser loaded in full itself, the browser's
back/forward cache decides: Firefox asks again, and Chromium may show the page as it was left until a cookie of the site
changes, `HttpOnly` or not. So have a sign-out change one: after a sign-out that changes no cookie in
this browser (a session ended on the server alone), such a page may be shown again. It goes out
`private, no-store` (`private`
for a CDN that ignores a bare `no-store`) with none of the CDN caching headers above, whatever a
staged middleware made of its `Cache-Control`. Corten skips parsing an unchanged `private, no-store`
line and checks other policies for a `no-transform` directive to preserve. `NoStore` may be all that
says an answer is someone's (a code in a link, before sign-in). A failure it returns is not kept either: the error page for
an expired code or someone else's statement goes out the same way, as does the error a debug build
sends in place of an answer a browser would show wrongly (a `Refresh` header, a redirect outside
`form-action`). In a
routes module the route can say it instead, `#[route("/statement", get = statement, no_store)]`,
and the handler keeps its own result: a handler that uses `?` (`async fn statement(req: Req) ->
HtmlResult`) is wrapped as it is, where `NoStore<HtmlResult>` would need its body moved into an
`async` block, and every handler the route names is covered, the failures each returns included,
and so is a request its extractors refuse before the handler runs (a path that does not parse, a
`Caller` that is not signed in). A route whose page is ordinary and whose write's answer
carries the secret (a new key shown once) names the methods instead,
`#[route("/account/key", get = page, post = rotate, no_store(post))]`: only `rotate`'s answers
and refusals are `private, no-store`, and the page keeps its usual caching (and the back/forward
cache, until it shows one of those answers).
Use `no_store` in a routes module and `NoStore<..>` for a handler added by hand (`Api::route`,
`Area::route`). Some failures never reach either: a handler that panics, one past its deadline,
and, for `NoStore<..>`, a request refused before the handler runs. Each sends the app's error page,
which can read the request's `Cookie` and `Authorization` without reading a caller, so Corten never
lets it be shared, as for a refused write: it goes out `private, no-cache` (`private, no-store`
when a middleware's header or its own names `no-store`), with none of the CDN caching headers
above, whoever wrote them. The same holds for the error page in place of the router's own answer
to a request no handler takes (the 404 of an unknown URL, the 405 of a method the route lacks,
the 501 of one no route has, the 400 of a post whose `do` names none of the page's posts or
names two), the PWA's offline page included, which its service worker keeps
whatever its `Cache-Control` says, and for the 404 of a request for the app's static files that
names no file (one the version served lacks, an old version's included) or its 400 for a path that
is not one, and for the 500 Corten sends when a page whose layout reads it fills cannot be read
(its body fails), whatever that page was; a handler's own 404 is its answer, under the rules above. Nor
is the router's own failure shared as it is or as JSON (an API's 404 for a path under its prefix
that a route outside it matched included), whatever a middleware wrote into it or made of it in
place (another status, a redirect, a body of its own): the router marks the answer as it makes it.
A response a middleware makes of its own in its place, whether or not it ran the route
(`next.run(req)`), is the middleware's, a failure included, and keeps what it says. A
request refused before the handler runs is not shared in the other forms it goes out in either,
whatever the refusal is: a `200` its extractor's rejection chose, a redirect, a relayed failure
or a sign-in goes out as it was made, a failure as it is to a client that does not ask for HTML,
or as JSON. Nor is a `Refused` in any form, whoever returns it (an extractor, a handler, a
middleware turning a request away), whatever status a handler (`Error::with_status`, a 404 in
place of a 403) or a middleware gives it after (a redirect, a `200`), nor a panic's or the
deadline's failure as JSON, nor the answer an extractor of the app's error page refuses with in
the page's place (a redirect, or the plain text a failed error page is replaced with); a response a
middleware makes in a refusal's place is its own. Corten marks each of these answers where it makes it, and the mark goes
out with the answer: a refusal made in a task the handler spawned, before the request came in, or
by another app of Corten's that a middleware asks for an answer inline (the error page or sign-in
redirect that app drew in a refusal's place included) is never shared, whatever status the
middleware sends it with. So is every other failure Corten makes rather than a handler: an
extractor's or a protocol's refusal of the request (a body over its limit, too slow, or not what
the route reads, a WebSocket handshake), an MCP endpoint's own errors (a JSON-RPC error it answers
`200` with, a call that names no tool it has or whose arguments do not fit the tool's input, a
refusal before any tool ran; an error result the tool itself returns is the tool's), the 503 of
`/health/ready` (`NoStore` too), a static
file's 416, the 421 for another host, the 403 for a cross-site write, the 500 for an answer whose
header is not one (`private, no-store` when the answer was `NoStore` or a `Cache::no_store()` part
of the same tuple asks for it, whatever order the parts are in), a document with no `<Corten />` or a
kept page that cannot be read, the empty answer sent in place of one whose body failed as Corten
read it to tag it (`private, no-store`, without the answer's validators or transfer coding), and a debug
build's error about the app's code, which keeps a `NoStore` answer's `private, no-store` where it
replaces one. A handler that passes such a failure on with `?`, or gives it another status, keeps
the mark, as one does that met an extractor's rejection as a value (`Result<Json<T>, BodyRejection>`,
a `FormRejection` the extractor made) and passes it on with `?`. A `BodyError` or `UploadError`
is the request's refusal whoever made it: one a handler builds itself and passes on with `?` is
never shared either, so a failure of the handler's own is an `Error` of its own (`Error::status`); a `FormRejection` the handler made
itself (`FormRejection::new`) is its own, passed on or answered, and one that wraps a rejection
(`Error::new(error)`) makes it its own, except an `Error` that holds a refusal (`Refused`), which `Error::new` keeps as the refusal it
is (inside an error of another type, `io::Error::other(error)`, it is the handler's). A handler's own failure is its answer, a plain-text one too: the error
page a browser gets in its place keeps what a middleware wrote, as for its own 404, unless that names `private` or
`no-store` ([Error pages](#error-pages)). An unstaged route's `NoStore`
answer goes out `private, no-store` with none of them either
([a route outside the stages](#a-route-outside-the-stages)); its other answers, refusals
included, go out as its handler made them, since no stage runs the cache rule there. A handler
cannot mark an answer public any other way: a response it builds by hand is not an answer a route
can name, and if anything read a caller the answer is private whatever its header says.

<a id="cache-control-by-hand"></a>A `Cache-Control` written by hand counts for what it plainly says:
a `no-store` on any of its lines, and a `private` only when the header is one line of plain text
with no quoted value (with more lines, a quoted value or a byte that is not text, a cache could read
it another way) and no `no-store` (`no-store=1` too) sits beside `must-understand` (a browser that
knows the status could still keep the answer). A directive with a value (`private="set-cookie"`, which lets a
shared cache keep the rest, or `no-store=1`) or inside a quoted value does not count, nor does a
`no-store` beside `must-understand` (with or without a value: a cache that knows the status may
ignore the `no-store`), which is left as written unless the answer is personal. A `no-store`
goes out where every reader sees it. When the rules for personal answers, partial pages or new
submit keys do not rewrite the header, one line of unquoted text such as `no-transform, no-store`
stays as written, and several lines of unquoted text are joined in their original order. Beside
a quoted value or a byte that is not text, Corten drops the other directives, except a bare
`no-transform`: that still tells Corten not to compress the response. A personal answer (it
sets a cookie, read a caller, has the CSP nonce, draws a form's new submit key, or is a `Cache`
answer to a request with credentials) whose header does not count goes out `private, no-cache`,
or `private, no-store` if any reader could find a `no-store` in its header, and both keep a bare
`no-transform`: an answer that sets a cookie and says `no-transform, no-store` sends
`private, no-store, no-transform`.

An answer at a URL that names its content (a hash of its bytes, as an uploaded picture's can be)
never changes there. `Public::immutable(answer)` sends it as Corten's versioned files are sent,
`public, max-age=31536000, immutable`, and since the URL alone says what it is, a request's
cookies do not make it private and no `Vary: cookie` is added. A cookie it sets or a caller
something read still does. Its handler is held to the same rule as any `Public` handler. It takes
`Media` or `corten::Result<Media>` only: a page, a redirect or JSON changes with the deploy, so
`Public::immutable(req.page(..))` does not compile, and neither does a `PageOr<Media>`, which
may be a redirect. `Public::new` takes one, with the page inside made for everyone. A URL that does not name its content
(`/me/picture`) takes `Public::new` with a lifetime.

A header of the app's goes on a public answer with `Public::header`, named by a type: a file
that must stay out of search (`llms.txt`, a manifest), a canonical link. A download's file
name is the answer's own, `Media::attachment(name)`
(see [Requests and forms](requests-and-forms.md)).

```rust,ignore
use corten::answer::XRobotsTag;

async fn manifest() -> Public<Media> {
    let noindex = HeaderValue::from_static("noindex, nofollow");
    Public::new(Duration::from_secs(3600), Media::new("application/json", MANIFEST)).header::<XRobotsTag>(noindex)
}
```

The answer is compressed and shared as it would be without the header, which a `Relay` (another
server's answer, sent as it came) is not. Corten names `XRobotsTag`, `Link` and
`ContentLanguage`; an app names another with `impl
corten::answer::Header for ContentLocation { const NAME: &'static str = "content-location"; }`.
Which names a public answer may set is checked when the app builds (`cargo build` and `cargo
test`; `cargo check` does not evaluate it): `set-cookie` (the answer would be one visitor's), the
headers Corten sets itself (`cache-control`, any `*-cache-control` and the other caching headers
a CDN would obey over Corten's that [Caching](#caching) lists, `vary`, the encoding and length, the
security headers, CORS's `access-control-*`, `corten-*`), those the answer has (`content-type`,
`location`, `content-disposition`) and the connection's (`transfer-encoding`) do not compile. Headers are added to a
success or a redirect; an error is the error page, without them.

A full document never carries `corten-page`, so if a cache hands one to a client navigation by
mistake, the runtime loads the URL as a whole page instead of swapping it in.

### The pages the app keeps

The app is the first shared cache of its own `Public` pages, and of its `Public` JSON,
text and files of 1,024 bytes or more (below). The whole document a `Public` page's handler made for a `GET` that shows nothing about who asks is kept, and given to the next
such request in the handler's place until the answer's shared lifetime ends: `s-maxage` where
the answer has `.shared(..)`, else `max_age`, and past that within
[its stale directives](#past-its-lifetime). So a `Public` page's handler does not run for
every request, and what it read may be that old when a visitor sees it, as it already may be
behind a CDN. Count views in a middleware rather than in the handler, and give a page whose data
must show at once a short lifetime with no stale directive, or leave it private. An answer given again carries `Age`,
counted from when the request it was made for reached the handler, so a browser and a CDN count
the lifetime from when the page was made.

<a id="past-its-lifetime"></a>Past that lifetime the app gives a kept answer for as long as the
answer's stale directives say, counted from the lifetime's end
([RFC 5861](https://www.rfc-editor.org/rfc/rfc5861.html)), and its `Age` keeps counting from when
it was made. With `.shared(..)` it never does, since `s-maxage` forbids that to a shared cache.

- Within `.stale_while_revalidate(..)` a request is given the kept answer at once, and the handler
  makes it again in the background, once at a time for each copy. That run has the request as your
  middleware left it, on a `Signal` of its own, and your middleware does not run for it, so a
  task-local your middleware sets is not there for the handler. It ends at the route's deadline,
  at the window's end, at shutdown or when the copy leaves the store,
  whichever is first. When it fails, the kept answer stays, and the next run for that copy starts a
  second later at the earliest.
- After that, within `.stale_if_error(..)`, a request waits for the handler, and is given the kept
  answer if that answers `500`, `502`, `503` or `504`, panics, passes its deadline, or makes a body
  that cannot be read to be kept. For a panic or a passed deadline it goes out `private, no-store`,
  with none of the caching headers a CDN reads first, whatever a middleware writes on it. A failure
  in your own middleware is sent as the failure it is. A handler's failure is also sent as it is
  once another request has made the
  page again and ended the old answer; if the new page was kept, the next request is given it. Where
  a middleware polls the rest of the request in a `FuturesUnordered`, a passed deadline is answered
  `503` even within the window, since the deadline cannot reach the handler through it.

Anything else the handler answers takes the old answer's place, or ends it when it may not be
kept: a redirect, a `404`, a page that reads who asks. A failure that read who asks, or drew a
form's submit key, is sent as it is. A write to the path ends both windows as it ends a fresh
answer, also for a run already begun. A `HEAD` can be given an answer within
`.stale_while_revalidate(..)`, and has nothing made again.

A kept page stands where the handler does, after [your own middleware](#your-own-middleware). Every
stage runs for every request: a middleware that refuses, counts or stamps a header still does, and
sees the `200` with the whole body; the security headers and `Cache-Control` are written as for any
answer; and a request that names the page's tag gets its `304`. What a kept page saves is the
handler with what it reads, the render, the tag's hash and the compression, since the hash and each
coding's bytes are made once and stay with the page. On the catalog benchmark's page, marked
`Public` for a minute, a kept page took 14.5% fewer CPU cycles a request where nothing is compressed
and 46.3% fewer where each answer is, at the medians of 12 paired rounds
([design Choice 70](../design.md#choice-kept-pages) has the rounds and what they did not resolve).

What a middleware does to the answer after the handler is for that request alone: a `private` it
writes there does not keep the page out of the store, so an answer that is one visitor's must not
be `Public`. A task-local your middleware sets is not part of what a page is kept for, so what a
`Public` handler reads from one is given to everyone.

A `HEAD` that uses the route's `GET` handler can use the same kept answer, under the same
request rules, for pages, JSON, text and files. Its handler does not run on a hit. It sends
the negotiated `GET` coding and length but no content. The ordinary tag rule still applies:
an otherwise taggable `HEAD` sends its validator even for identity; an identity `GET` with
no condition gets no generated tag, whether it fills the store or reads from it.
On a miss (including after a write drops the entry), the handler sees `HEAD` as before.
Its answer does not fill the store, leave a mark that the URL was asked for, or count toward a
body route's run of misses. A route with an explicit `HEAD` handler always uses that handler.

What makes it safe is the rule above, checked when the app compiles: a `Public` handler takes
only inputs that cannot tell who is asking. A page is kept when each of them is one of Corten's
own for a page (`Params`, `Form`, `State`, `Req`, `Signal`, `Method`, `Uri`), as Corten fills
it, since all those read of a page's request is in the key below. An `Option` of one is not,
nor a `Form` before the handler's last argument: Corten fills neither, so it would be the app's
own. For `State<T>`, the handler is eligible only when Corten fills it from the router's state
through `FromRef`, not when an extractor of the app's own fills it. An extractor of the app's own that is `Anonymous`
may read another header (a device, a country) and still not tell who asks, so a page whose
handler takes one is made for every request, and an extractor has no way to say otherwise. A
value the URL alone gives (a page number, a filter) is read with `Params` instead, as a query
field of the page's route, plain or a type of the app's own that implements
`corten::route::FromQuery` for a rule over the fields it declares
([Requests and forms](requests-and-forms.md)), or from `Uri` in the handler, and the page stays
eligible to be kept under the rest of the rules below. The request must show nothing
else a page could differ by, and the answer nothing made for one request:

| | Kept and given again | The handler answers |
|---|---|---|
| the handler | takes only Corten's own inputs for a page | takes an extractor of the app's own |
| the request | a `GET` for the whole document, at the URL the router matched; a `HEAD` using its handler can read but not fill the store | anything the runtime asks for (a navigation's swap, a page fetched whole: a `corten` header), a data client's JSON from a page route, a request with a body, a notice sent back, a stream resumed (`Last-Event-ID`), one whose URI a middleware changed or whose target names its host (a proxy's form) |
| who asks | no `Cookie` (the time zone's alone does not count: a `Public` page is written in UTC), no `Authorization`, no caller read by a middleware | any other cookie, `Authorization`, a caller read |
| the answer | a `200` page of a known size, with a lifetime | an error, a redirect, a stream, a lifetime of zero, a page larger than an eighth of the bound, the first answer for a URL once the kept pages are within an eighth of the bound |
| what it carries | | more than 1,024 distinct header names as the route's stages leave it (before the app's middleware and outer stages see the answer, so a name they add or remove does not count), a `Set-Cookie`, the request's nonce, a form's new submit key (drawn by the handler itself: one a bare `to_html()` draws in a task it spawned, a blocking task or a thread of its own is not seen; one `req.rendered` or a page's render draws is seen on any thread), a `Vary` of the app's own |

Nothing is kept under `corten dev`, so the log says instead what a release build does with a
`Public` route's answer to a `GET`: that it would keep it, and for how long, while its store has
room (at `INFO`), or the first reason it does not and what to change (at `WARN`), such as an
extractor of the app's own, a cookie it sets, the request's nonce, a form's submit key, a body
under 1,024 bytes, a status other than `200` or a bound of `0` (`kept_answers(0)`):

```text
WARN corten: /items is Public, but a release build does not keep its answer: it sets a cookie; set it on an answer that is not Public
```

The reasons come from the code that decides what a release build keeps, which runs under
`corten dev` with a store that keeps nothing and gives nothing (writes are counted as a release
build counts them), so they cannot say other than that build does. That an answer would be kept
says it may be, not that it is: the store under `corten dev` holds nothing, so it is never full,
and a full one keeps the answer for a URL only when that URL was asked for before (below). A
page's body is held whole, so its verdict is said as the answer leaves. Any other body of a known
size is said as it ends, not before, and it still reaches your middleware and the browser as it
comes, trailers and all. That verdict is what `corten dev` saw as the body was sent, after the
route answered: a release build reads the body before the answer leaves, within the route's
deadline, then checks for writes under the lock that replaces the stored answer. A write after
that check still invalidates the answer for later requests. So "would keep its answer ... if it
reads the body whole within the route's deadline" means a slow body may still miss it, and a body that
failed under `corten dev` is said to have failed as `corten dev` read it, without a status a
release build would answer, since one that fails only once the request's signal has ended
(`Abort::Responded`, as the answer leaves) reads whole in a release build. A
reason the route's type decides (its handler's inputs, an answer that is neither a page nor a
whole body, `unstaged`) is said for any `GET`; one a middleware decides before the handler (a
caller it read, a URL it
changed) or the answer decides, only for a request a kept answer could stand for, one that shows
nothing about who asks. So open the page signed out, or in a private window: a request
with a session's cookie, a navigation inside the app, a `HEAD` or a write is its handler's whatever
the page does, and says nothing. Each route says each verdict once while the app runs (kept with its body held whole, kept if
it reads the body in time, or each reason, whatever its numbers), so loading a page again adds nothing, and a page that answers
another way says the new verdict once; `corten dev` starts the app again on each change, so a
changed page says its verdict again.

A page is kept for the `Host` and the URL it was asked with, path and query: `/items?page=2` is
not `/items`. Where the request's language chooses the page's (`App::messages`, or messages read
with `req.t()` without it, before or after the page was built) it is also kept for the `Accept-Language` it was asked with, as the
header was sent, so `fr` and `fr-FR` are two copies of one page, and a copy given for it names
`accept-language` in `Vary` as it leaves the app, whatever `Vary` a middleware put on it; a page whose locale is in its
URL ([Views](views.md#a-locale-in-the-url)) is one. A locale a middleware chose (`req.set_locale`
before the handler ran) has a copy of its own too, so an app whose middleware sets one on every
request keeps a page once for each locale. A URL has at most eight copies, and a new
one takes the place of one not read since it was kept or since room was last made (the oldest
of those, else the oldest of all), so a way of asking seen once does not push out one seen
often.

A write (any method but `GET`, `HEAD`, `OPTIONS` and `TRACE`) drops every page kept at its
path, whatever the query (a named post is `?do=save` at its page's path) and however the path
is escaped, whatever it is answered: a handler or a middleware that refused it (a `409`, a
`422`), failed, passed its deadline or lost its client may have saved first, and a status does
not say, so a `405` for a method the path has no handler for counts too. Work that outlives its
request (`signal.finish`) drops the page again when it ends. So any client can have a kept page
made again by sending a write to its path, and one such request drops every copy kept there, for
every query, host and language. Each is made again when it is next asked for, which costs what
the page cost before the app kept pages and the copy into the store. Only a write that does not
reach the app's middleware is not counted: one another site sent, one for a host the app does
not answer, or one a layer in front (`App::layer`) answered itself. A write
that went through also drops the page at the place on the site its answer
names (`Location`, `Content-Location` or the runtime's `corten-location`). A path from the root
counts. An `http://`, `https://` or `//` URL counts only when its authority matches the write's
[requested host and port](#host-names), compared as written without regard to case
([RFC 9111 section 4.4](https://www.rfc-editor.org/rfc/rfc9111.html#section-4.4)). This applies
to a write with an absolute-form target even though a `GET` in that form bypasses the store.
A page whose handler was reading while a write went through is sent and not kept. That also
holds if the write went through while the app was reading the answer's body to keep it: the
older answer cannot evict a fresh copy kept in the meantime. So the process that answered a
form posted to its own page, or one that redirects to the list, shows what was saved on the
next load. A write that fails before it names the list (it passes its deadline, or its
client leaves) drops its own path alone.

A write is counted when it is answered, so what it saves must be there for a reader by then, or
be saved under `signal.finish`. One that lands later (a task the handler started and did not
wait for, a database whose readers lag its writer) can leave the page as it was until its
lifetime and [its stale directives](#past-its-lifetime) end.

If a write at `/items/7/edit` updates the list but returns a patch rather than a redirect to
the list, build the app with `App::with_kept_invalidation`, which hands its closure the handle
to put in the state of the routes that write, a `kept: KeptAnswers` field of a
`#[derive(Clone, FromRef)]` state, and the write's handler takes `State(kept): State<KeptAnswers>`.
The router clones a route's whole state for each request it serves, and each clone of the handle
increments and then decrements a count every worker shares, so the handle costs every request of
every route whose state holds it, whether or not that handler names a change. The app's routes
module has one state for all its routes. To keep the cost to the writes, give the handle only to
their state: an area's or an API's routes module with a state of its own
(`#[corten::routes(area = super::Admin, state = Editing)]`, mounted with
`.area(|area| admin::area(area, Editing { db, kept }))`), or a route mounted with
`.with_state(..)` on its `Methods`. In the app's shared state it costs every request under that
state; put it there only where that is acceptable.
Once the change is visible to readers, call `kept.changed(&items::List)` using the same typed
route as a link. That drops the path for every query and for each language `Accept-Language`
chose there; a page whose path names its language (`/{lang}/..`, [Views](views.md#a-locale-in-the-url)) has a path
per language, so name each one. A job can capture a clone of the same handle in its
`App::task` closure.
Keep that work out of `Public` handlers, which need not run on a cache hit. The next
lookup no longer serves the old kept copy; an answer already in flight can finish but cannot
refill the store with a view from before the call.
It does not reach another process, a browser cache, or a CDN. The same counter rules apply as
for a write: two paths can share a count, and a change before the app has made its first
count can affect other paths. Purging a CDN in front does not purge the app, which can still
give it the kept page with its `Age`.
A request's own `Cache-Control: no-cache` (a hard reload) gets the kept page too: how long a
page stands is the app's to say. Give a page whose changes must show at once a short lifetime and
no stale directive.

`App::kept_answers(bytes)` sets how much is kept: 32 MiB unless set, and `0` keeps none. What is
counted is each page's key (its URL once, its `Host`, and its `Accept-Language` where the page
varies on it), headers and body and each compressed form made of it, with an allowance for what
holds them. The allowance is generous: in one measured example under jemalloc, the template's
allocator, a kept page of 6,124 bytes with four header lines and no compressed form made took
7,112 bytes of allocations (about 7,270 of resident memory) and counted for about 7,800
([design Choice 70](../design.md#choice-kept-pages)); a page with more or longer headers, or
with compressed forms, takes more. Earlier
releases counted the URL twice, so under the same bound a page with a long
URL near its share (an eighth of the bound) may now be kept where it was not, and the store
reaches the point where it is full a little later. Past the bound, a page not read since room was last made goes
first. With room, every page is kept the first time it is made. Once the kept pages are within
an eighth of the bound, keeping one may drop another, so a page is kept only when its URL was
asked for before: a crawler's first walk over more URLs than there is room for, or searches no
one repeats, are answered by the handler and all but a few of them take no kept page's room.
The app remembers the URLs asked for as bits in a table, not as a list, and forgets them all
once an eighth of the bits are set (after 131,072 new URLs at 32 MiB), so a crawler's second
walk over the same URLs is kept as the first was before this rule. The price is one more run
of a page's handler: in a full store the answer to the first request for a URL the app does
not remember is not kept, whether the page is new, or was kept while there was room or before
the bits were last cleared and has since passed its lifetime or been dropped. A store that has filled mostly stays full, since a page past its lifetime keeps
its room until another needs it. Nothing is kept under `corten dev`,
so a change shows on the next load (the log says what a release build keeps, above). An app with no `Public` page and no `Public` JSON, text or file route keeps nothing whatever the
bound, and its writes are not counted, so it pays nothing for pages it cannot keep; one whose `Public` JSON, text and files
are all too small to keep, or streams or files at URLs that name their content, still holds a store, since a body's size is known only when it is made, and
pays for no count by path: writes are counted by path from the first answer the app may keep,
and until then all together, so a write that was under way when that first answer was made drops
every answer kept by the time it ends, and so does work it left (`signal.finish`) each time
some ends. An app's tests keep pages as a deploy does (`App::test`, `App::router`).
To test that `KeptAnswers::changed` drops a copy, leave caching on and check that the copy was
kept before the change. A test not about caching can use `.kept_answers(0)` when it changes the
underlying data without a write or an explicit invalidation. Each process keeps its own: two
instances behind a load balancer can show versions of a page up to a lifetime apart (and
[its stale directives](#past-its-lifetime) past that), as two
edges of a CDN do. A write drops the page only in the instance that answered it, and a restart
starts empty.

A `Public` route that answers JSON (`Public<JsonResult<T>>`) or text is kept the same way from
a size: its whole body, when that is 1,024 bytes or more, whatever its type and whether or not the
build has the `compress` feature, under every rule above and by the same key (the language too, where the
handler reads it with `req.t()` or `req.lang()`), with, outside
an API (whose answers are not tagged), the tag's hash made once, and each coding's bytes where the
app compresses it. What it saves is the handler with what it
reads, the writing of the JSON, the hash and the compression, and once kept it is given to a
request that accepts no coding as well. That request saves no hash if it asks for no tag.
Where its handler makes nothing, an untagged hit measured more than the handler: in a build
with `compress`, 1.3% more cycles for a file of 8,000 bytes and 3.0% more for one of 1,024 at the
mean of five builds of the same code on two CPUs, and up to 7.8% more in one of the ten.
A smaller body is its handler's for every request: the hash a kept body saves grows
with its size, and the instructions asking for it costs do not
([design Choice 70](../design.md#choice-kept-pages)). A route whose bodies are all under the size
stops asking the store after 64 answers in a row of which none was kept (one left out for another
reason, a failure or a form's submit key, counts too, so 64 failures in a row from a route with
bodies kept make it leave as well), but for about one request in 256, so it
costs a load and a draw more than it did before bodies were kept and is found out if its bodies grow; a route
where fewer than about one request in twelve is for a body large enough leaves the store out more
often than not. While it does, a body it kept earlier is made again for each request, and the kept
one may be given after a newer one, for as long as it is kept. Such a route has one answer at its URL, where a page route has the
document, its swap and its data, so a data client's request (`Accept: application/json` first) is
kept too, as a copy apart from a request that does not ask for JSON first: a handler that takes
`Req` can read which of the two asked. What an API adds for the site that asks
(`Access-Control-Allow-Origin`) is written for each request and is no part of what is kept, so no
site is sent another's. A write drops it as it drops a page: `PUT /api/items/7` drops what is
kept for `GET /api/items/7`, and not the list at `/api/items`, which shows the change when its
lifetime and [its stale directives](#past-its-lifetime) end.

A file (`Media`), a sitemap and `robots.txt` (`seo::File`) are kept as text is: from 1,024
bytes, whatever the type, so a CSV, an SVG, a sitemap, a PNG or a PDF of that size is kept, with the headers
its handler gave it (its type, its file name), and a short `robots.txt` or a small icon is its
handler's for every request. A picture is kept as it is, since no coding makes it smaller: what
keeping it saves is its handler and the hash of its `ETag`, which is otherwise made from the whole
file for every request that names a coding, as every browser's does. A request with a cookie other than the time zone's, or with `Authorization`, is its handler's,
as for a page: an app whose visitors carry a session, consent or analytics cookie gains this for
those without one, for crawlers and for the caches in front. The app holds a second copy
of a kept file's bytes while it is kept (past its lifetime too, until its room is needed), within what it keeps in all (`App::kept_answers`), so a
file larger than an eighth of that (4 MiB unless set) is not kept. A few large files can fill
what the app keeps and turn its pages out: eight near 4 MiB are the 32 MiB it keeps unless set,
and each query string asked for is a copy of its own. Raise `kept_answers` for such an app, and
send a large file that never changes at a URL that names its content. A file sent as a stream (`Media::stream`) has no body to hold, and
one at a URL that names its content (`Public::immutable`) is left to the caches that keep it for
a year, so neither is kept. A file of a known size that a page route answers in its page's place
(`PageOr<Media>`) is kept as that page would be, also under 1,024 bytes.

A relay, a live stream and a feed are not kept: each is its handler's for every request, and so
is JSON the app holds as bytes (`Json<json::Raw>`), which already keeps its compressed forms where the build compresses and is left out in every build. Nothing that is not `Public` is kept either: a
page for one visitor runs its handler for every request, because a key that had to cover the
caller is where a mistake shows one user's page to another. Cache the data such a page reads in
the app, where it knows when the data changes.

A page route's answer to a `GET` or `HEAD` (the page, a navigation's swap, a patch read again, a
data client's JSON, a `Media` file) carries a weak `ETag` made from the body it rendered, its type
and its `corten-*` headers, and a request whose `If-None-Match` names it is answered `304 Not
Modified`: the answer is still made (unless it is one the app kept), but not compressed
or sent. The browser keeps a `private,
no-cache` page and asks before reusing it, so this is what lets it reuse its copy: on a page loaded
again by a typed URL or a link without the runtime (every browser), on a reload (Chromium and
Firefox; WebKit was seen sending no tag on one in Playwright's ephemeral context), and on the
runtime's navigations and prefetches (Chromium and Firefox, and WebKit in a profile on disk, which
answered the runtime's Back to a private page with a `304`; in an ephemeral context Playwright's
WebKit asked without a tag, which is taken to mean it keeps no HTTP cache there,
[design Choice 91](../design.md#choice-no-page-snapshot)). Chromium
keeps one copy per URL, so after the runtime fetched a page's swap a reload names the swap's tag and
is sent the document whole, and the other way round. A `304` is the answer as the client has it,
whoever is asking, since the tag is made from the answer this request would be sent; it still
carries the answer's headers and cookies. The runtime's headers count because a cache keeps a
stored header the `304` leaves out: a copy that came with a notice must not stand in for an
answer without one.

Whether a shared cache may hold the answer counts too, since a cache also adds every header a
`304` brings to the copy its tag names. So the same `Public` page has one tag as everyone's and
another as one visitor's (the request has a cookie or an `Authorization`, or the answer sets a
cookie). A cache that asks for a signed-in visitor with the tag of everyone's copy gets the whole
page, `private`, which it does not keep; the visitor's own browser gets a `304` for its copy, with a
renewed session cookie if the app sets one. The first `Public` page after signing in or out is sent
whole. An answer that is private for everyone has one tag, whoever asks. A `private` counts here as
[in a `Cache-Control` written by hand](#cache-control-by-hand): one on a header line of its own, or
after a quoted value, does not.

An answer without a tag of Corten's cannot be told apart that way: one with an `ETag` of the app's
own, a static file, a relayed or `unstaged` answer, an API's. A `304`, a `206` and the answer to a
`HEAD` are what a cache joins to a copy it holds, so where such an answer sets a cookie:

- If it says, apart from that cookie, that a shared cache may hold it, it goes out without the
  cookie. The cookie goes with the visitor's other answers, a whole one at the same URL included.
- A `304` or a `200` that loses its cookie so has the `Cache-Control` everyone's has, unless Corten
  keeps it private for another reason: it is a `Public` answer to a request with credentials, a
  caller was read for it, or it is a `HEAD`'s `200` that gets no tag after all (`no-store` beside
  `must-understand`). Any other status goes out `private`, an app's own `206` with its bytes included.
- If it says `private` or `no-store` itself, in one line, it keeps the cookie. So does one that says
  nothing where the default is `private, no-cache`: not on an `unstaged` route or under
  `without_default_cache_control`.

An app that makes its own tag gives an answer for one visitor another tag than everyone's, since
Corten does not change it. Its own `304` has to repeat the `Cache-Control`, `Vary`, `ETag`, `Expires`
and `Content-Location` its `200` would have had
([RFC 9110 section 15.4.5](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.4.5)). Corten takes
one that leaves out a `public` for an answer that says nothing, so it goes out `private` with its
cookie, and a cache adds that `304`, its cookie included, to the copy it holds under the tag.

A layer around the app (`App::layer`) runs after the tag and this rule, so neither covers a cookie
or a `Cache-Control` it adds to an answer everyone shares.

The tag costs about 1.3 instructions a byte of a page or file of many KiB and 3 of one under 1 KiB,
and a `304` saves the compression and the body. A `GET` that does not explicitly accept a
non-identity coding and sends no `If-None-Match` (a benchmark, `curl`) gets no generated tag, kept
or not: it would pay for a hash it does not use. A proxy in front of the app must pass the browser's
`Accept-Encoding` on
([deploying](deploy.md#response-compression)). With `compress`, only explicitly named codings
Corten can send count; without it, any
non-identity coding or `*` with a positive weight counts. In both builds, an otherwise taggable
`HEAD` gets an `ETag` regardless of coding when Corten holds its body (see below), so a shared cache does not freshen an untagged `GET`
just because the lengths match ([RFC 9111 section 4.3.5](https://www.rfc-editor.org/rfc/rfc9111.html#section-4.3.5)).
Not tagged: a body with this request's nonce or a form's new submit key (`SubmitKey::field`;
either is never the same twice), an answer nothing may
keep (`NoStore`, or `no_store` on its route) or that is immutable, one with an `ETag` or an encoding of its own, a stream, a
relayed page, an error, a write and an API's answer. A body of exact size the app did not hand
over whole (its own `Body::new`, or a request body it sends back) is tagged only for a request
whose `If-None-Match` names a tag (or is `*`), `HEAD` included, and only when its exact size is at
most 2 MiB: Corten then reads it whole first, with no deadline of its own. On a successful read,
the head waits until the body ends (its trailers too), and the trailer frames and `Trailer` header
are dropped. A body that fails while read, or goes on past 2 MiB after giving a smaller size,
gives an empty `private, no-store` answer instead. Any other request, an empty `If-None-Match`,
one that names no tag and a body over 2 MiB included, gets it untagged and unread; send your own
`ETag` for a large body whose version you know
([deploying](deploy.md#response-compression)). An answer compression sends as it is (a PNG, a
PDF, `no-transform`) is tagged as well: its `304` saves no compression, but the whole body.
Adding or removing the compression opt-out changes the generated tag: an old tag alone cannot
revalidate a copy with the old compression policy.
A header of the app's own that only some answers at one URL carry (`Content-Disposition`, `Link`)
is not in the tag, and a cache keeps the stored one
on a `304`; send such a header on every answer at that URL, or none. The hash's key is made when the
process starts, so a tag from another process (a restart, or another instance behind a load
balancer) does not match and the page is sent whole ([design](../design.md#limits)).

## JSON-only routes

A page answers every request mode, so how it fails depends on what the client asked for: the
error page for a browser, JSON for `Accept: application/json`. A route with no screen (a
webhook, an OAuth callback, a call between services, a public API) is called by programs, and
most HTTP clients send `Accept: */*` or nothing. A handler that returns `JsonResult<T>` answers
every failure of its route as JSON, a path that does not parse included, wherever the route is.
See [Choosing a status](requests-and-forms.md#choosing-a-status) for a handler that returns a
normal 200 or chooses a 400, and when to use 409 or 422 instead.
Routes that share a prefix and its settings (cross-origin callers) go in a module of their own,
`#[corten::routes(api = ApiRoot)]`, whose `api` function `App::api` takes. Each route names its
handler, as any routes module's does, so an API route nobody serves does not compile; the
prefix's own route is the one that may name none:

```rust
use corten::prelude::*;

#[corten::routes(api = ApiRoot)]
mod api {
    #[route("/api")]
    pub struct ApiRoot;

    #[route("/api/items/{id}/price", get = price)]
    pub struct ItemPrice<'a> { pub id: &'a str }
}

async fn price(Params(item): Params<api::ItemPrice<'_>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "id": item.id, "lowest": "$0.50" }))
}

fn app(pages: Routes) -> App {
    App::new(pages).api(|routes| api::api(routes).allow_origin("https://partner.example"))
}
# let _ = app(Routes::new()).router();
```

A JSON answer is `200` with the value's JSON. One with a status or a cookie of its own is a
`JsonResponse`, made from the value (or from a `Relay`, [below](#websockets-and-relays)), and its
handler returns `Result<JsonResponse, JsonError>`:
`Json(started).with_status(StatusCode::ACCEPTED)` for a job begun,
`Json(session).with_cookie(SetCookie::try_new("session", &token)?)` for a sign-in (never a
`Set-Cookie` header by hand). That status and body are the app's own answer and reach the client
as written. A failure (`Err`) is answered in Corten's shape (or the API's own, `Api::errors`),
except a refusal in the app's own shape, below. A `JsonResponse` is for the client who asked, so
`Public` of one does not compile; a public JSON answer is a `JsonResult<T>`, and a refusal in it
is never shared (one that sets a cookie is private).

A refusal in the app's own shape (a document that does not exist yet,
`{"error":"No forecast yet"}` with a 503, or another server's error shape the route keeps) is an
`Err`: a `JsonResponse` converts into a `JsonError` (`JsonError::Own`, boxed so a helper's
`Result<_, JsonError>` stays small), so a helper refuses with `?`, and it is answered as written,
status, body and cookies. `Ok` is for the route's answers. Its status is a 4xx or 5xx: another
panics in a debug build, and in release is logged and answered as a 500. A route that keeps
another server's shape for a body it refuses too takes the whole `corten::http::Request` and
reads the body with `corten::extract::bytes_up_to(request.into_body(), max)` (`None` when over
`max`), since `Json<T>` refuses before the handler in Corten's shape. Its `Err`, a body that could
not be read, says why (`error.to_string()`, the log's message) and with what status
(`error.status_code()`), so the route can answer that in its own shape too.

```rust
use corten::{http::StatusCode, prelude::*, JsonError, JsonResponse};

#[derive(ToJson)]
struct Problem<'a> { error: &'a str }

#[derive(ToJson)]
struct Batch<'a> { batch: &'a str }

fn refused(status: StatusCode, error: &str) -> JsonResponse {
    Json(Problem { error }).with_status(status)
}

fn created(request: Option<&str>) -> Result<JsonResponse, JsonError> {
    let id = request.filter(|id| !id.trim().is_empty()).ok_or_else(|| refused(StatusCode::BAD_REQUEST, "requestId is required"))?;
    Ok(Json(Batch { batch: id }).with_status(StatusCode::CREATED))
}
# let _ = created;
```

JSON the app already holds as bytes (a document built once when its data changes, a file sent as
it was written) is a `corten::json::Raw`: `Json(raw.clone())` sends the bytes as they are, with
no serialization and no copy. `Raw::new` reads them through once and returns an `InvalidJson`
error when they are not one JSON value in UTF-8 (a file saved in another encoding, or with a byte
order mark, included), so a corrupt file is an error the app handles, not a broken answer. Keep
the `Raw` and clone it for each request: with feature `compress`, one sent again is compressed
once, at brotli 9 and gzip 9, on one background thread that takes them in turn, and later reads
get those forms instead of compressing it per request (a client that ranks zstd higher still
gets zstd). For a 79 KB document, compressing it on every read took about 162 µs with zstd 1 or
about 634 µs with brotli 1, and compressing it once at brotli 9 about 17 ms
([measured](../performance.md#json-held-as-bytes) on a desktop with other builds running). A `Raw`
made for one request is compressed as any answer is.

An endpoint built from a value rather than a function, the MCP endpoint (`agent::Tools`), is
added to its API with `Api::route`: `.api(|routes| mcp::api(routes).route::<mcp::Mcp>(tools.route()))`,
or with `Api::tools` on a router [with no app](#an-api-with-no-app).
Corten's `get` and the others check its handlers as a routes module does.

A tool finds who is calling the way a route's handler does: it takes a `Caller<T>` as its first
argument, found by `T`'s `Identify` with the state its route is made for
(`tools.route::<S>().with_state(state)`, [Who is asking](#who-is-asking)), so a key or token
looked up in a store serves the tools as it serves the API routes that read it. `T` reads the
request's own credentials (`caller::bearer`), not a session cookie: tools found by a page's
session would let a page on an origin the app allows call them with its visitor's cookies, and a
cookie-only `Identify` that answers `Refused::sign_in` gives an agent a `Bearer` challenge it
cannot meet, since that `Identify` never reads a token. A rule the tools share with routes (who
may change stock) is a caller type over the token-reading one, whose `Identify` reads it with
`Caller::<Agent>::find(parts, state)` and checks the rule, so one lookup serves both. The
endpoint looks the caller up once for each request, from its head and
before its body is read, and a refusal is answered from that one `Refused`, in JSON-RPC's
envelope with a `null` id (the table under [Who is asking](#who-is-asking) has its column). Every
tool of an endpoint takes the same first argument, `()` for anyone or one `Caller<T>`, so mixing
them does not compile, and an endpoint whose tools take a `Caller` identifies every request to it,
`initialize` and `tools/list` included, and answers each privately:

```rust,ignore
impl Identify<Agents> for Agent {
    async fn identify(parts: &Parts, agents: &Agents) -> Result<Self, Refused> {
        let challenge = Challenge::bearer("card-market");
        match caller::bearer(&parts.headers) {
            Some(token) => agents.find(token).await.map_err(Refused::unavailable)?
                .ok_or_else(|| Refused::unauthorized(challenge.param("error", "invalid_token"))),
            None => Err(Refused::unauthorized(challenge)),
        }
    }
}

let tools = Tools::new("card-market", env!("CARGO_PKG_VERSION"))
    .tool("alerts.create", "Set a price alert", |Caller(agent): Caller<Agent>, input: CreateAlert| async move { .. });
let app = app.api(|routes| mcp::api(routes).route::<mcp::Mcp>(tools.route::<Agents>().with_state(agents)));
```

A tool can also be a route the app already has, so the action is written once:
`Tools::from_route::<url::Alert>()` adds each tool the route names, and a call is a request
to that route, which finds its own caller from the credentials the client sent with the MCP request
([Route-derived MCP tools](requests-and-forms.md#route-derived-mcp-tools)).

When the endpoint's tokens come from an OAuth authorization server, `Tools::authorization` says
which one, as the MCP authorization spec asks of a server that checks tokens:

```rust,ignore
let authorization = Authorization::new::<mcp::Mcp>(&origin, "https://auth.example").scopes(&["inventory:read"]);
// https://cards.example/mcp: the audience the caller's `Identify` takes a token for.
let audience = Audience(authorization.resource().to_string());
let tools = Tools::new("card-market", env!("CARGO_PKG_VERSION"))
    .authorization(authorization)
    .read_tool("inventory.get", "An item's stock", |Caller(agent): Caller<Agent>, input: ItemId| async move { .. });
let app = app.api(|routes| mcp::api(routes).route::<mcp::Mcp>(tools.route::<Audience>().with_state(audience)));
```

Corten then serves the endpoint's protected-resource metadata (RFC 9728) at
`/.well-known/oauth-protected-resource/mcp`, the path RFC 9728 makes from the route's, and
every 401 from the endpoint names it: the challenge the caller's `Identify` refused with gets
`resource_metadata`, and the scopes when it is `Bearer`, unless it names them itself, as in
`WWW-Authenticate: Bearer realm="card-market", resource_metadata="https://cards.example/.well-known/oauth-protected-resource/mcp", scope="inventory:read"`.
A client that is refused reads the authorization server from there, gets a token for the
resource `https://cards.example/mcp`, and calls again. The `Identify` takes only tokens issued
for that resource, as the spec requires: `Authorization::resource` is the one Corten publishes,
so the check and the document cannot disagree. Since the caller is found for every request, a
client without a token is refused at `initialize` and learns where to get one before its session
starts. A caller sent to sign in (`Refused::sign_in`, a page's refusal, which an `Identify` that
reads a token has no reason to give) is a 401 with the endpoint's own challenge, since an agent
has no page to sign in on; `forbidden` is
a 403, `not_found` a 404, `too_many` a 429 with `Retry-After`, and `unavailable` a 503 whose error
is logged and not sent, each with the refusal's message. An endpoint in an area (`Area::route`, behind the
area's middleware) has its metadata served the same way, outside the area. A call whose token
lacks a scope answers `Err(ToolError::InsufficientScope("inventory:read inventory:write".into()))`:
a 403 with `error="insufficient_scope"` and those scopes, so the client asks for them. The origin
is the one clients reach (from the environment, since it differs in each deployment); the path
comes from the route type, and one with a parameter or a trailing slash does not compile;
mounting the endpoint at another route panics at startup. The origin and each issuer must be
`https` (or `http` on `localhost` or a loopback address), checked when given. Without
`authorization`, a 401 carries the challenge the `Identify` gave, and a caller sent to sign in is
told `Bearer` and the endpoint's name as its realm (`mcp` when the name is empty or not printable
ASCII), for tokens handed out by hand. Either way a 401 with a `Bearer` challenge for a request
that sent a token adds `error="invalid_token"` unless the challenge names an error: one with an
`Authorization` line that is `Bearer ` and something other than whitespace, whether or not
`corten::caller::bearer` can read it (RFC 6750 3.1 leaves the error out only for a request without
bearer credentials); `Bearer` with nothing after it counts as no token, so the client is told
where to get one. The `Identify` reads the token with `caller::bearer(&parts.headers)`.

The endpoint speaks the MCP revisions in `agent::PROTOCOL_VERSIONS` (`2025-11-25`, `2025-06-18`
and `2025-03-26`). A request whose `MCP-Protocol-Version` header names another, or that sends the
header twice (RFC 9110, 5.3: it holds one revision, not a list), is answered `400 Bad Request` with
a JSON-RPC error that has no `id` (`-32600`, with `data` listing the revisions it speaks as
`supported` and the header as `requested`), as both revisions that define the header require; a
request without the header is read as `2025-03-26`, which they say to assume. An `initialize`
request is not checked: a client sends it before a revision is agreed, and the header is for the
requests after it (an `initialize` without an `id` is a notification, and is checked). A body that
is not JSON, or a batch, gets its usual JSON-RPC error (`-32700` or `-32600`), with a 400 rather
than a 200 when the header names a revision the endpoint does not speak. The caller is found
before the header is checked, from the request's head as a route's is: a request without a token
is told where to get one whatever revision it names, an `initialize` included, and one whose
caller is found is then refused a revision the endpoint does not speak. The code is JSON-RPC's
own rather than one a later revision defines (`-32022` in `2026-07-28`), so a client that tries a
later revision first reads the 400 as an earlier server's, as that revision says, and falls back
to `initialize`.

For a JSON-RPC request with an `id`, send `"jsonrpc": "2.0"`. A missing, numeric,
or different version is an invalid request (`-32600`, with the request's `id`).
This is the message version, not the separate `MCP-Protocol-Version` header.

A tool can have a view, which a host that renders
[MCP Apps](https://github.com/modelcontextprotocol/ext-apps/blob/main/specification/2026-01-26/apps.mdx)
shows for its result in a sandboxed frame: an `agent::Ui` (named for the spec's `_meta.ui`), a
name and a whole HTML document, given
to `Tools::ui` and served at `ui://{endpoint}/{name}`
([design Choice 94](../design.md#choice-mcp-apps)):

```rust,ignore
let card = Ui::new("item", ITEM_CARD)
    .title("Item card")
    .description("An item and its price, as a card")
    .shows("items.get")
    .owns("items.refresh")
    .border(true)
    .loads("https://cdn.cards.example")
    // Its API allows the host's sandbox origin by CORS: each host chooses it.
    .connects("https://api.cards.example")
    .allow(Permission::ClipboardWrite);
let tools = Tools::new("card-market", env!("CARGO_PKG_VERSION"))
    .read_tool("items.get", "An item and its price", |Caller(agent): Caller<Agent>, input: ItemId| async move { .. })
    .read_tool("items.refresh", "The item's price now", |Caller(agent): Caller<Agent>, input: ItemId| async move { .. })
    .ui(card);
```

`tools/list` names the view in each tool's `_meta.ui.resourceUri`. `shows` links a tool the agent
and the view both call; `owns` one only the view calls (a refresh, a page of results), marked
`visibility: ["app"]`, which hosts keep out of the agent's list. It is still listed to every
client and answered to any caller that calls it, so it is no more private than the others: its
handler checks what any tool's does. Several tools may show one view, a tool shows one, and a
view shows one at least.

The host builds the frame's policy from what the view declares, in the spec's lists, and the
frame loads nothing from another origin that is not named. `loads` names an origin for static
resources (`resourceDomains`), which hosts allow for scripts, stylesheets, images, fonts and media
alike: the spec has one list for all of them, so an origin named for its images may also run
scripts in the view, and only an origin the app trusts with its scripts goes there. `connects`
names one the view's `fetch` and `WebSocket` reach (`connectDomains`). The view runs on the
host's sandbox origin, which each host chooses (and may vary by conversation), not the app's, so
an API it calls with `fetch` must allow that origin by CORS. `frames` names one it shows in an
`<iframe>` (`frameDomains`), and `base` one its `<base href>` may name (`baseUriDomains`). An
origin is `https` and a host, perhaps with a port, or `http` on `localhost` or a loopback address,
and for `connects` `wss` too, or `ws` on loopback. A host whose last label is a number is an IPv4
address, written as the browser writes it (`127.1` is `127.0.0.1`), and panics if it is not one
(`999.0.0.1`, `cards.123`), as `new URL` throws on it; a path, a wildcard (`https://*.example.com`,
which would let every subdomain run scripts in the view), a keyword (`'self'`) or a scheme alone
(`data:`) panics when it is given, naming the method. `allow` asks for an `agent::Permission`
(`Camera`, `Microphone`, `Geolocation` or `ClipboardWrite`, the spec's `permissions`), which a
host may refuse, so the view checks before it uses one. `border` asks the host to draw a border,
or not; left out, the host decides. `title` is a name for people, beside the view's `name`. The
spec's `domain`, the view's own sandbox origin, is not written: its format is each host's.

`Ui::new` takes a document written by hand. `Ui::view` writes one from an `html!` document, the
components whose stylesheets and scripts it holds, and the app's own origin, as the app starts:

```rust,ignore
let item = Ui::view("item", "https://cards.example", views::ITEM_APP, views::item_app_document(Msg::default()))
    .title("Item")
    .shows("items.get");
```

The document is a page's (`<!DOCTYPE html>`, `<html lang>`, a `<title>`, `<Corten />` in the `<head>`, one `<main>`).
At `<Corten />` Corten writes the view's policy, one `<style>` with the listed components'
stylesheets (their `tokens!` files among them) and the values the render wrote, and one
`<script type="module">` with the view runtime, `corten/host` and the scripts the render used,
each a function rather than a module ([Scripts](scripts.md#in-an-agents-host)). The policy is a
`<meta http-equiv="Content-Security-Policy">` that allows those two elements by their hashes,
images and fonts only as `data:` URLs, no `<base>`, no form posts, and Trusted Types, so the view
loads nothing in the host's frame: `loads`, `connects`, `frames` and `base` panic on a view
`Ui::view` wrote, since its own policy would refuse what they allow (they stay for a document
given to `Ui::new`). The app's static
stylesheet (`static/`) is not in it; list the components a view needs. Its links open from the
app's origin, through the host: `http://localhost:8080` in development, the public origin in
production. The origin is read as `loads` reads one (`https`, `http` only on `localhost` or a
loopback address, a port from 1 to 65535) and written lowercase without its default port, so a
public origin over plain HTTP panics as the app starts rather than send the view's links there.

The host reads the document once, before any call and without the call's arguments, so the server
draws a shell (titles, labels, empty tables, a `<template>` of a row) and the script fills it from
the tool's result. What a document cannot hold panics as the app starts, naming the view and what it
found: a document that does not start with `<!DOCTYPE html>`, which a browser would draw in quirks
mode (where the root is as tall as the frame, so the view could grow but not shrink), or has no
`<Corten />`; a live part (`<corten-live>`), a part to read again (`ReadAgain`) or a `data-patch`
form, which need the app's server; a script module the render used that none of the listed
components has; a handler that takes a format, a field or an upload's progress, whose modules a view
does not hold; a script that imports another module than `corten`, `corten/host` and `corten/views`,
imports from them other than by name, or exports other than `export function` and
`export async function`; a `<link>`, an `<iframe>` or another element that loads, or a `style`
attribute; a `<meta http-equiv="refresh">`, which would navigate the host's frame where the
policy does not reach (a view's links open through the host); a mark only the whole runtime reads,
however it was written; a component's stylesheet with an `@import`, named by its component;
anything in its markup or stylesheets that would make a
request the view's policy blocks, but a form's address (`action`, `formaction`), the one exception,
whose post the policy refuses as it is sent; a link's `ping` and an `attributionsrc`, whatever they
hold; a named character reference other than `&amp;`, `&lt;`, `&gt;`, `&quot;` and `&apos;` in what
is checked (write the character, or a numeric reference such as `&#40;`); and a stylesheet or
script with `</script`, `</style`, `<!--` or a NUL in it. The policy allows `data:` URLs only for
images and fonts, so a `data:` URL is held only as one: the `src` of an `<img>`, an
`<input type="image">` or a `<mglyph>`, a `poster`, each candidate of a `srcset`, the old
`background` attribute on any element, the `href` of SVG's `<image>` and `<feImage>`, an image in
CSS (`background-image`, `content`, `cursor`, `list-style-image`, `border-image`, a mask without a
`#`) and an `@font-face` rule's `src`. A reference to the document's own element (`#id`) is held
only where it names an element: an `href` on anything but a link (`<a>` and `<area>`, which are not
checked) and `<image>` and `<feImage>` (which fetch it as an image), such as `<use href="#icon">` or
a gradient's, and the `url(..)` of `fill`, `stroke`, `filter`, `clip-path`, a marker or a mask, in a
stylesheet or a presentation attribute. Anything else is refused: the `src` of a `<video>`, an
`<audio>`, a `<source>` or a `<track>`, even a `data:` one; a `data:` URL as a paint server or in a
`<use>`; a `url(..)` in a custom property, whose value could go anywhere; an image a `var()` gives;
and an SVG `<set>` or `<animate>` that sets an `href`, or sets `fill` and the rest to a URL they
refuse. CSS is read as the browser reads it (`\75 rl(` is a `url(`, a comment or a string is not,
and `src(..)` and `image(..)` name URLs as `url(..)` does). Markup is read as the browser's HTML
parser reads it; what it reads as text in HTML but as elements in an `<svg>` or a `<math>` (the
content of a `<title>`, a `<textarea>` or a `<noscript>`) is read both ways, so markup written into
such text is refused if it would load. A quoted value in such text that holds `<` or `>` can hide
tags another reading reads, so each reading reads them again; markup that would take the check more
than 16 reads of its length is refused (write those characters as `&lt;` and `&gt;`). Line ends are
written as `\n`, as the HTML parser reads them before it checks the hashes, so a component saved
with Windows line ends runs. A script with a top-level `await` is not refused (Corten does not parse
scripts) but stops the document's other scripts, so keep `await` inside its functions. Card-market's
item view (`views::ITEM_APP`) is 26,351 bytes, 10,021 gzipped, as `resources/read` returned it at
`13b361d295`.

With a view, `initialize` names the `resources` capability and the
`io.modelcontextprotocol/ui` extension, and the endpoint answers `resources/list` (each view once)
and `resources/read` (the document as `text/html;profile=mcp-app`, with what it declares), written
once when the route is made. They go through the same path as `tools/list`: an endpoint whose
tools take a `Caller` finds it first and answers that caller alone. A read of a URI the endpoint
does not serve is `-32002` with the URI in `data`. An endpoint without a view answers as before,
and `resources/*` there are methods it does not have (`-32601`). A host that does not render
views, or a client that never names the extension, calls the tool as any other and reads its
text and `structuredContent`, so a view adds to a tool and never replaces its result. The route
panics when it is made, naming them, for a view that shows no tool, one the endpoint lacks or
one twice, two views with one name, a tool two views show, a view name that is not one segment of
a URI's path (lowercase letters, digits and `-._~!$&'()*+,;=:@`, no `%`), or an endpoint name
that cannot be the URI's authority (lowercase letters, digits and `-._~` are safe), since a read
matches the URI exactly and a host may lowercase the authority.

APIs nest as areas do, so each feature owns its JSON routes as it owns its pages. A feature's
module has a prefix under the app's (`/api/forecast-calibration` in `/api`), and both are
mounted:

```rust
use corten::prelude::*;
use std::time::Duration;

// The app's own API: here a relay of what has not moved yet.
#[corten::routes(api = ApiRoot)]
mod api {
    #[route("/api")]
    pub struct ApiRoot;

    #[route("/api/{*rest}", any = relay)]
    pub struct Rest<'a> { pub rest: &'a str }
}

// src/features/forecast/api.rs
#[corten::routes(api = Forecast)]
mod forecast {
    #[route("/api/forecast-calibration", get = report)]
    pub struct Forecast;
}

// The path as the client sent it, not the decoded `rest` (below).
async fn relay(Params(_): Params<api::Rest<'_>>, uri: corten::http::Uri) -> Json<String> {
    Json(format!("relayed {}", uri.path()))
}
async fn report() -> Json<&'static str> { Json("report") }

fn app(pages: Routes) -> App {
    App::new(pages)
        .api(|routes| api::api(routes).deadline(Duration::from_secs(15 * 60)))
        .api(forecast::api)
}
# let _ = app(Routes::new()).router();
```

The inner API keeps its routes, their checks and its `state`, and its own settings; what it leaves
unset (`deadline`, `body_limit`, `errors`) it takes from the API around it, whose middleware runs before its
own. A setting the inner API gives replaces the outer one; `deadline(None)` removes an inherited
deadline, but nothing turns an inherited `errors` off: an inner API under an outer API with
`errors` writes its failures that way, not as Problem Details. Partner sites are the exception: an inner API allows only the origins it names itself
(`allow_origin`), so nesting a feature under a partner-enabled `/api` grants those partners
nothing, and a site both serve is named in both; `allow_any_origin` is not inherited either. No
parameter or catch-all route outside the inner API answers a path under its prefix: the outer
catch-all (`/api/{*rest}`) no longer answers `/api/forecast-calibration/old`, the inner API's 404
does, so nothing under the prefix is relayed once the feature owns it. The same holds for every API
and a page's catch-all (`/{*rest}`): a path under the API's prefix is the API's 404, as JSON. A path
is matched as the client sent it: `/api/forecast-calibratio%6E` is not under the prefix, and an
outer catch-all that relays it decoded reaches the old route, so a relay forwards the path as it
came. A route the outer API writes under the inner prefix (`/api/forecast-calibration/raw` in `api`)
does not start, and the message names the API it belongs in; a route of the app's own written under
an API's prefix is answered with that API's settings and middleware, so it goes in the API. The same
prefix given twice does not start either.

A module costs nothing per request: its `api` function adds the same routes a hand-written
`Api::route` would ([counted](../performance.md#a-routes-module)).

Under the prefix:

1. Every failure is one JSON shape, whatever the client accepts: a Problem Details document
   (RFC 9457, `application/problem+json`), `{"title":"Not Found","status":404,"detail":"No item 7."}`,
   which clients, gateways and API tools read without knowing Corten. `title` is the status's
   reason, `detail` the message (left out when it would only repeat the title), and `type` is
   left out, which means `about:blank`: the status says what went wrong. That covers a handler's `corten::Error`, an
   extractor's rejection (a body that does not parse), an unknown URL, a wrong method (with
   `Allow`), a method no route has (501) and the deadline's 503. A 4xx message is sent, so write it for the client
   (`Error::new("no item 7").with_status(StatusCode::NOT_FOUND)`); a 5xx message stays in the
   log except under `corten dev`. A failure answered with a JSON body of the handler's own
   passes through, and validation errors are `Errors` as the error, which adds
   `"fields": {"email": "..."}`. A JSON body that parses but does not fit its input type is a 422
   with `fields` too: the path of the first field that does not fit (`lines[7].qty`) and what is
   wrong with it. Only the first is named, since reading stops there. To name the first fault of each
   field (without the path inside it), give the fields a type of the app's own that keeps the error,
   `struct Given<T>(Result<T, String>)`, and add each to `Errors` in the handler. Its `Deserialize`,
   written by hand, reads the whole value first, as an `Option<serde_json::Value>` (`None` for a field
   left out), then `T` from that: a `T` read straight from the body that fails partway leaves the rest
   unreadable. Its `FromJsonSchema` answers `T`'s. The 400 for a path or query parameter that does not
   fit has `fields` too: the first one, by the name the URL uses, and what was expected
   (`"fields": {"limit": "invalid value, expected u32"}`), in words that leave out the value sent
   (what a type of the app's own expects is said in its words). A body that does not parse (400) has no
   `fields`, nor does a set whose `FromQuery` refuses, an answer a middleware writes over the refusal,
   or an API that answers with its own `Api::errors` shape.
2. There is no document and no nonce, and responses are `private, no-cache` unless the handler
   returns `Public<..>`. The CSP is `default-src 'none'; frame-ancestors 'none'`. API answers
   omit `X-Frame-Options` unless the CSP is report-only and omit `Referrer-Policy` unless
   the scope set a stricter policy or the answer brings its own ([security headers](#a-policy-for-part-of-the-app)).
   A handler that needs to know who is calling takes a `Caller` ([below](#who-is-asking)); a
   refused one is a JSON 401, 403 or 404.
3. The deadline, the request signal, compression and the same-origin check on writes are the
   same as for pages; `Api::deadline` gives these routes a deadline of their own.
4. `Api::errors(|status, message| ..)` writes those failures in another shape, for an API that
   speaks another protocol's errors (an Anthropic- or OpenAI-compatible gateway, or an MCP
   endpoint's JSON-RPC errors, as `examples/card-market`'s `/mcp` answers them): it returns a
   `ToJson` value, so a key check in `Identify` and the API's unknown URLs, wrong methods,
   methods no route has (501), deadline and refusals all answer as its clients parse them. A `421` for a host the app does
   not answer, or the `400` for a request HTTP does not allow ([Host names](#host-names)), is not the API's (no route ran), and a URL outside the prefix is the pages' 404.
5. `Api::allow_origin` lets one site's pages call these routes from the browser: Corten answers
   its CORS preflight, adds `Access-Control-Allow-Origin` and lets its writes through. Its script
   can also read the `Location`, `Retry-After`, `WWW-Authenticate` and `Content-Disposition` an
   answer has (`Access-Control-Expose-Headers` names those that are there); a handler that answers
   with another header the script needs names it in that header itself. The
   pages keep refusing that site's writes. The site authenticates with a token: a write from it
   that carries the user's cookies is refused, and no `Access-Control-Allow-Credentials` is sent.
   Make it a bearer token, not HTTP Basic: a browser can send a Basic sign-in it remembers by
   itself, and that is not a cookie, so the refusal does not cover it.
   It takes one origin, as `Policy::allow_origin` (a site whose pages may write with the user's
   cookies) does: a scheme, a host (a name, an IPv4 address or a bracketed IPv6 one) and a
   port. Both keep it as a browser writes it in `Origin` (RFC 6454) and compare a request's
   `Origin` with that: the scheme and host lowercase, and the scheme's default port (`:443` for
   `https`, `:80` for `http`) and a trailing `/` left out, so `https://partner.example:443/` is
   `https://partner.example` and `https://partner.example:8443` keeps its port. An app webview's
   or a browser extension's own scheme is kept the same way with any port it names, so
   `capacitor://localhost`, `tauri://localhost` or `chrome-extension://<id>` can be allowed
   ([why](../design.md#choice-allowed-origin-schemes)). `capacitor://localhost` is every
   Capacitor iOS app's default origin, so prefer a distinct `server.hostname`; Capacitor on
   Android defaults to `https://localhost` and Tauri on Windows to `http://tauri.localhost` (or
   `https://`), loopback origins any local server can also serve in an ordinary browser. A name
   may hold `_`; a Unicode name is written in its `xn--` form, as browsers send it. A value no
   `Origin` could equal (no scheme, a path, a query, a user, a wildcard, a comma-separated list,
   `null`, or a scheme no page sends from: `file`, `data`, `blob`, `javascript`, `about`,
   `ws`, `wss`, `ftp`) panics at startup and names the setter.

   `Api::allow_any_origin()` lets every site's pages call the API, for a public one whose callers
   cannot be listed: a widget others put on their sites, a token API called from any front end, a
   receiver of other sites' browser reports. The
   rule is the same: a write that carries cookies is refused unless it is the app's own page's, and
   no `Access-Control-Allow-Credentials` is sent, so a script on another site reads only what
   anyone could. An answer says `Access-Control-Allow-Origin: *`, the same whoever asked, so a
   shared cache keeps one copy with no `Vary: Origin`. A sandboxed frame and a page opened from a
   file (`Origin: null`) are let in as well. It is this API's alone, not an API's nested in it, and
   a route of it that says `without(allowed_origins)` is the app's own pages' again. What a cookie
   does not carry is not covered: an API that knows a caller by HTTP `Basic` credentials the
   browser remembers, by a client certificate or by the network it is reached on is not one to
   open to every site.
6. `Json` in the prelude is `corten::Json` (feature `json`). It reads a request body into a
   `FromJson` (item 8) with the value and the rejections axum's `Json` gave (recorded from axum
   0.8.9 and held by a test): a body with a JSON content type (`application/json`,
   `application/problem+json`, either with parameters such as a `charset`) is read by Corten's
   reader, and by `serde_json` only where that reader gives up, so the content type does not
   choose the reader. What it writes is a `ToJson`: derive it (`#[derive(ToJson)]`, also in the
   prelude) on the response type. It needs no `Serialize` unless the app's own code writes the type
   with serde or it is a feed row; an agent tool's output is a `ToJson` too, and its input a
   `FromJson`. The derive lays the JSON out when the crate compiles, so a response copies one byte
   string between each pair of values instead of writing every key, quote and comma, into a `Vec`
   the body keeps. The `Vec` starts at what the type wrote before on the same thread and an eighth
   more: up at once after a larger answer, a thirty-second of the way down after a smaller one, and
   all the way down when the smaller answer's written length is less than `size / 4` (integer
   division; with a larger answer of length `L`, whose hint is `L + floor(L / 8)`, that is about
   9/32 of `L`, subject to both roundings), so a smaller answer above that can start at up to four
   times its length. Instantiations of one generic response type share one hint on a thread. Past 64
   KiB it starts only as far as both of the last two answers needed: one large answer leaves the
   next at no more than 64 KiB, or than what the answer before it needed if that was more, and
   steady large answers start at their size from the third on. The cost is a small answer after two
   or more large ones, which starts at their size once. It reads `#[serde(...)]` and writes the
   bytes `serde_json` would. A `#[serde(flatten)]` field whose type is a struct that derives
   `ToJson` is written in place, its members laid out the same way; an attribute it cannot follow
   (`flatten` of a map or an enum, `serialize_with`) does not compile. A field whose type has only
   `Serialize` (an id or a date from another crate) is written by `serde_json`, and so is a whole
   field around one (`Vec<theirs::Id>`, a map whose values are one) or a map whose key is not a
   `JsonKey` (`BTreeMap<theirs::Key, u32>`). An app's own key type is a `JsonKey` when it is an
   externally tagged enum of unit variants that derives `ToJson`, or by `impl
   corten::json::JsonKey`, whose `write_key` writes the one JSON string serde writes for it, quotes
   included (an agent tool's output that holds a hand-written `ToJson`, `ToJsonMembers` or `JsonKey`
   is parsed before it is sent). `serde_json::Value` is a `ToJson`, as above, and its answer (or a `Map`'s) starts at
   a size the same way a derived type's does, but never past 64 KiB, even after large answers in a
   row: every route that answers a `Value` shares its size.
7. Numbers are written as serde_json writes them, a whole float as `2.0`
   ([Numbers in JSON](#numbers-in-json)).
8. To read JSON another service answers, derive `FromJson` (in the prelude) and read it with
   `corten::json::from_slice` or `from_str`. The derive writes the type's serde `Deserialize` too,
   so it needs no second derive (one beside it does not compile). Corten's reader takes the fields
   the type declares and skips the rest; on anything it does not follow (an escaped key, a missing
   or duplicate field) `serde_json` reads the text instead, so the value and every error are
   `serde_json`'s, except that both refuse a value read through more than 128 types inside one
   another (an `Option` holding a value, a newtype), or past 8 levels with more than 1 MiB of stack
   ([design Limit 35](../design.md#limit-form-nesting)). It reads `#[serde(...)]` as serde's
   derive does and refuses one it cannot follow
   (`flatten`, `deserialize_with`); a field of a type with only `Deserialize` is read by
   `serde_json`, and an empty `impl corten::FromJson for T {}` lets such a type be read alone. A
   `#[derive(Fields)]` form input or a `#[derive(UrlValue)]` enum is a `FromJson` already (with
   feature `json`, and has its schema with `types`), so `FromJson` beside either does not compile
   either. A generic one (`Offer<T>`) is a `FromJson` wherever its `Deserialize` applies, read by
   serde_json rather than Corten's reader, and a `UrlValue` enum with a `#[serde(other)]` variant
   reads any other word as that variant (its schema is any string). A form input whose fields borrow
   from the input (`&'a str`, `#[serde(borrow)]`) cannot be a `FromJson`, which reads owned values;
   give it owned fields (`String`) to read it from JSON. A type serde reads with `tag`,
   `untagged` or `flatten` keeps a copy of the value and reads it again outside those
   bounds, so an app that reads one that can hold itself from a request bounds its depth itself
   ([design Limit 35](../design.md#limit-form-nesting)).

Each route is a `#[derive(Route)]` struct, and the API's prefix is one too (`ApiRoot` above), so
the router and the links name the same URL, and a route outside the prefix (`/apis/items`
under `/api`) does not compile rather than be served as a page. A handler that takes `State`
gets it on its `Methods`: `.route::<ItemJson>(get(item_json).with_state(source))`. `get`
(and `post`, ...) is Corten's, which checks the handler as a routes module does. An API
whose prefix is `/` makes the whole app an API (the health checks and the runtime keep their
behavior).

A screen that a native app or an agent reads is not an API route: it stays a page that answers
with `req.screen`, so every surface shares one handler (see [Surfaces](../architecture.md)).

### An OpenAPI document

An API's module names a route of its own, with no handler, where Corten serves an OpenAPI 3.1
document of its routes (feature `types`): `openapi = ApiDoc`. The document is generated from the
route table and the handlers' types, so a partner, a client generator, a gateway or a contract
test reads the contract the handlers enforce, not a copy beside them:

```rust
# #[cfg(feature = "types")]
# {
use corten::prelude::*;

#[derive(ToJson)]
struct Price { lowest: String }

#[corten::routes(api = ApiRoot, openapi = ApiDoc)]
mod api {
    #[route("/api")]
    pub struct ApiRoot;

    /// The OpenAPI document of these routes.
    #[route("/api/openapi.json")]
    pub struct ApiDoc;

    /// An item's lowest price.
    #[route("/api/items/{id}/price", get = price)]
    pub struct ItemPrice { pub id: u32, pub currency: Option<String> }
}

async fn price(Params(item): Params<api::ItemPrice>) -> JsonResult<Price> {
    Ok(Json(Price { lowest: format!("{} for item {}", "$0.50", item.id) }))
}
# let _ = App::new(Routes::new()).api(api::api).router();
# }
```

`GET /api/openapi.json` then describes `/api/items/{id}/price`: an operation named after its
handler (`operationId: price`), summarized by the route's doc comment, with `id` a required
integer in the path and `currency` an optional string in the query, a 200 whose body is `Price`'s
JSON Schema, and a `default` response for every failure, a Problem Details document (or the API's
own JSON, with `Api::errors`). A `Json<T>` argument is the request body, with `T`'s schema as it
is read. Each parameter has its field's doc comment as its description, a `#[route(query)]` set's
included, and its type's JSON Schema (a `#[derive(UrlValue)]` enum's words, one of
which it must be); a parameter whose type has none fails the document, naming the type, as a
body's does. It is required unless it is an `Option`, a list or has a serde default. Whoever can
fetch the document reads these comments, `#[doc(hidden)]` or not, so write a note that is not for
them with `//`. Schemas are the ones `corten::types` and MCP tools use, under `components/schemas`.

Every argument and answer of a handler in such a module says how it appears, checked when the
crate compiles, so no route is left out or described as less than it is. Corten's extractors and
answers do, a protocol switch's `Upgrade` and `Switch` and a stream's `since` and
`Last-Event-ID` included. An extractor of the app's own implements `corten::openapi::Argument`,
empty when the document has nothing to show of it (a session, a pool), with
`Operation::bearer("..")` for a key or token it checks, or `Operation::api_key("x-api-key", "..")`
for a header of an existing API's own, which no 401 challenge can name (each a security scheme
of the document, which `Option<Caller<..>>` makes optional), or with
`Operation::header` for another header it reads; for another crate's type, a newtype around it
implements it. What the types cannot say is described as what it is: a `JsonResponse` or a
`StatusCode` is a 2XX the handler chooses, a `Relay` or a `Media` any content, a body the
handler reads itself any content, a `Form` or an `Upload` an object of fields, and a
`#[route(prefix = ..)]` family, which no OpenAPI parameter can name, is listed in the operation's
`x-corten-query-prefixes` ([design Choice 24](../design.md#choice-openapi)). An answer that can carry
a failure of its own adds it to its `default` response: JSON for a `JsonResponse` or a
`JsonResult` (its `JsonError::Own`), any content for a `Relay`. Two handlers with one name are named by route and method instead
(`item_price_get`). A route added by hand (`Api::route`, an MCP endpoint) is not in it.

An API whose routes are in several modules still has one document. The module above serves it, and
each other module of the API names that route by its path,
`#[corten::routes(api = crate::prices::ApiRoot, openapi = crate::prices::ApiDoc)]`, which adds its
operations. A debug build says at startup which modules of the API name none.

For a custom media type, use `Operation::request_body` from the extractor's `Argument` impl
and `Operation::response_body` from the answer's `Answers` impl. Give each an inline JSON
Schema for its body and the concrete media type without parameters. The document keeps the
supplied schema, with its references to itself (`#/$defs/Status`) pointed at where the document
has it, and writes the type and subtype in
lowercase. The sample compares them without regard to case and rejects parameters rather
than silently ignoring them. These calls only describe the operation: the adapter still
reads and writes the bytes.

A response body description needs a status that can carry a body and is not for a `HEAD`
handler. For an explicit 4xx or 5xx, the document includes the answer's format and every format
in the operation's `default` response, including the framework's failure format and any
handler failure it already describes. If they can use the same media type, its schema allows
either. The `default` still describes failures at unlisted statuses. To keep an error body
sent with `Media::new` as written, send a nonempty body with a `Content-Type` other than
`text/plain`, a `Content-Encoding` that describes its bytes, or a streaming body. The error filter
does not collect a body wrapped from an external HTTP body with `Body::new` or made with
`Body::from_stream`. The API renders
empty errors and plain-text errors held in memory without `Content-Encoding` or `Transfer-Encoding`
in its own format. The media type is case-insensitive, and parameters do not change the match.
The charset controls only whether Corten can use the detail, as on an [error page](#error-pages).
A plain-text failure with repeated `Content-Type` fields gets the generic error without detail.

```rust
# #[tokio::main(flavor = "current_thread")]
# async fn main() {
# #[cfg(feature = "types")]
# {
use corten::{
    answer::{AnyInputs, Format, NotAFeed},
    extract::FromRequest,
    http::{header::CONTENT_TYPE, Bytes, IntoResponse, Request, Response, StatusCode},
    openapi::{Answers, Argument, Operation},
    Answer, AnyAnswer, Media,
};
use serde_json::json;

const PACKET: &str = "application/vnd.example.packet";
const RECEIVED: StatusCode = StatusCode::ACCEPTED;
struct Packet(Bytes);

impl FromRequest<()> for Packet {
    type Rejection = Response;

    async fn from_request(req: Request, state: &()) -> Result<Self, Response> {
        let media = req.headers().get(CONTENT_TYPE).and_then(|value| value.to_str().ok());
        if !media.is_some_and(|value| value.eq_ignore_ascii_case(PACKET)) {
            return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response());
        }
        // Forward the reader's rejection as an HTTP response, not as a new Error (500).
        Bytes::from_request(req, state).await.map(Self).map_err(IntoResponse::into_response)
    }
}

impl Argument for Packet {
    fn describe(operation: &mut Operation<'_>) {
        operation.request_body(PACKET, json!({})); // Opaque bytes in this example.
    }
}

impl IntoResponse for Packet {
    fn into_response(self) -> Response {
        (RECEIVED, Media::new(PACKET, self.0)).into_response()
    }
}

impl Answer for Packet {
    const FORMAT: Format = Format::Json; // The route's failures are still JSON.
    type Inputs = AnyInputs;
    type Rows = NotAFeed;
    type Kind = AnyAnswer;
}

impl Answers for Packet {
    fn describe(operation: &mut Operation<'_>) {
        operation.response_body(RECEIVED, "Packet accepted", PACKET, json!({}));
    }
}
# #[corten::routes(api = Root, openapi = Doc)]
# mod api {
#     #[route("/api")]
#     pub struct Root;
#     #[route("/api/openapi.json")]
#     pub struct Doc;
#     #[route("/api/packets", post = receive)]
#     pub struct Packets;
# }
# async fn receive(packet: Packet) -> Packet { packet }
# let client = corten::App::new(corten::Routes::new()).api(|api| api::api(api).body_limit(4)).test();
# let response = client.call(corten::http::Method::POST, &api::Packets).body("Application/Vnd.Example.Packet", "bytes").await;
# assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
# assert_eq!(response.headers()[CONTENT_TYPE], "application/problem+json");
# assert!(response.text().contains("length limit exceeded"));
# }
# }
```

The document is built once, when the router is, so a type in it with no JSON Schema fails then,
naming the type, and serving it costs a clone of its bytes. Distinct Rust types with the same
name, even the same printed path from two dependency versions, get separate component schemas
(`Payload`, `Payload2`) and references to their own definitions. Avoid the name `Problem` for an
app schema when using the default Problem Details response: it takes that component name. A test
keeps a copy in the repository, for a generator or a reviewer to diff, with `corten::openapi::sync`,
which rewrites the file and fails the test when the routes changed, as `Types::sync` does:

```rust,ignore
#[tokio::test]
async fn the_openapi_document_is_current() {
    let doc = app().test().get(&api::ApiDoc).await;
    corten::openapi::sync(concat!(env!("CARGO_MANIFEST_DIR"), "/openapi.json"), doc.text());
}
```

### Numbers in JSON

Numbers in a JSON response, a feed's rows and an agent tool's output are written as `serde_json`
writes them, whether by a `ToJson` or by `serde_json` for a field it hands on: the shortest digits
that read back as the same value, a whole float with its fraction (`2.0`, where JavaScript's
`JSON.stringify` writes `2`; Python's `json.dumps` writes `2.0` too), an exponent (`1e+16`,
`5e-6`) when the magnitude is at least `1e16` or nonzero and below `1e-5` for an `f64` (at least
`1e13` or nonzero and below `1e-6` for an `f32`, whose digits are the `f32`'s), where
`JSON.stringify` writes digits below `1e21` and down to `0.000001`, `-0.0` (where it writes `0`),
and `null` for NaN and infinity.

Both `2` and `2.0` are the number 2 in JSON's grammar, and RFC 8259 leaves how a reader types a
number to the reader; one that types it by its text tells them apart: Python's `json` reads a
float, `serde_json::Value` keeps them apart, and serde or Go reading into an integer field refuse
`2.0`. Keeping the fraction is what lets those readers type a float field the same way for every
value (with `JSON.stringify`'s form, `2` reads as an integer and `2.5` as a float). So:

1. A value the API's contract calls an integer (a count) is an integer field (`u64`), converted
   where the response is built, even when the app sums or scales it as an `f64`. `as u64` turns
   NaN, negative values and minus infinity into 0, and plus infinity or a value from `u64::MAX as
   f64` (2^64) up into `u64::MAX`, with no error, so check first:
   `(0.0..9_007_199_254_740_992.0).contains(&total)` refuses all of those and keeps a JavaScript
   client exact (past 2^53 a count is a string for one).
2. A parity test against the service a route replaces reads both bodies into the route's response
   type, or walks both `Value`s and compares numbers with `as_i64` or `as_u64` when both are
   integers and `as_f64` on both otherwise, and flags a field the old service sent as an integer
   that now arrives as a float: that field should be an integer type.
3. Text that must match another service's byte for byte is written by the app and sent as `Raw`,
   which is a `ToJson` and so can be one field of a derived response or of an agent tool's output
   (its schema is any JSON value). `Raw` has no `Serialize`, so a feed row, which serde writes,
   holds `Box<serde_json::value::RawValue>` instead (serde_json's `raw_value` feature; for
   generated types its schema is any JSON value). A patch is one line, so it leaves out the line
   breaks between that JSON's tokens; followers and `Replica` read it as the patch has it.
   JavaScript's number form comes from
   `serde_json::Serializer::with_formatter` over a type that derives `Serialize`, with a
   `Formatter` whose `write_f64` and `write_f32` write it (`-0.0` as `0`, digits below `1e21` and
   down to `1e-6`, an exponent outside that), sent with `Raw::new`.
4. A checksum shared with other services is taken over canonical JSON (RFC 8785, which writes
   numbers the JavaScript way), not any serializer's output; Corten has no RFC 8785 writer, so that
   is a crate of the app's.

Handler arguments in markup are the exception: only the browser's `JSON.parse` reads them, so a
float passed for a `number` parameter is written as Rust's `Display` writes it, with no fraction on
a whole number and never an exponent (`JSON.parse` reads the digits as the same number), and NaN
and infinity as `null`. A value passed whole (an `any` parameter, a generated type) is written by
its `ToJson`, as above.

## WebSockets and relays

A route can switch its connection to another protocol, or pass on another server's answer, and
stay a route like any other: it is in a routes module, an area or an API, takes `Caller<T>`, and
goes through the host check and the app's middleware.

A WebSocket's handler takes `corten::upgrade::Upgrade` and returns what `upgrade.websocket(run)`
gives: the 101 with its `Sec-WebSocket-Accept`, and `run(stream, signal)` on the connection once
it has switched. Corten reads the handshake and hands over the bytes; the frames are a WebSocket
library's (`examples/watchlist`'s `/quotes` uses tokio-tungstenite):

```rust,ignore
async fn quotes(viewer: Caller<Viewer>, upgrade: Upgrade) -> corten::Result<Switch> {
    upgrade.websocket(move |stream, signal| async move {
        let mut socket = WebSocketStream::from_raw_socket(stream, Role::Server, Some(config)).await;
        // A client is pinged every PING (30 s, say) and closed once it has sent nothing, not even
        // a pong, for IDLE (a minute): a deadline from the last frame heard, which a send arm
        // added to this `select!` does not restart. A ping or the idle close that waits past SLOW
        // (10 s, say) for the client to take it ends the socket; the other sends here wait up to
        // `App::send_timeout`, where the watchlist bounds every send by SLOW.
        let mut heard = corten::time::Instant::now();
        let mut ping = corten::time::interval_at(heard + PING, PING);
        // One wait for the whole loop: the callback's signal allocates for each wait made on it.
        let mut stopped = std::pin::pin!(signal.aborted());
        loop {
            let message = tokio::select! {
                message = socket.next() => {
                    heard = corten::time::Instant::now();
                    message
                }
                _ = ping.tick() => {
                    let sent = corten::time::timeout(SLOW, socket.send(Message::Ping(Default::default())));
                    if !matches!(sent.await, Ok(Ok(()))) {
                        break;
                    }
                    continue;
                }
                () = corten::time::sleep_until(heard + IDLE) => {
                    // Idle: say goodbye as going away (1001), with the reason.
                    let idle = CloseFrame { code: CloseCode::Away, reason: "no answer to pings".into() };
                    let _ = corten::time::timeout(SLOW, socket.close(Some(idle))).await;
                    break;
                }
                _ = &mut stopped => {
                    let _ = socket.close(None).await; // shutting down: say goodbye
                    break;
                }
            };
            match message {
                // The library queued the answer to a client's close; a flush sends it.
                Some(Ok(Message::Close(_))) => { let _ = socket.flush().await; break; }
                Some(Err(_)) | None => break,
                // .. answer it; check the viewer again here if a revoked key must end the socket
                Some(Ok(_message)) => {}
            }
        }
    })
}
```

1. The handshake is a `GET` that carries the user's cookies with no CORS check, so it is held to
   what a write is: the app's own pages, a site `Policy::allow_origin` names (under an API, its
   `Api::allow_origin` sites too, or any under `allow_any_origin`, without cookies), or a client
   that is not a browser. Another site's page gets a 403. A browser sends `Sec-Fetch-Site` only to a
   secure origin, Chromium and Firefox not on a handshake at all, and browsers too old for it not on
   a write; then the `Origin` must be an `http` or `https` origin on the
   [requested host](#host-names): the same name and port as the target's authority, or as `Host`
   when the target names none, a port left out being its scheme's default (80 for `http`, 443 for
   `https`, so `https://app.example` is `Host: app.example:443`). Another scheme (an app's own,
   `capacitor://localhost`) is refused. Under `Policy::hsts` the `Origin` must also be `https`,
   or loopback (`localhost`, a name under it, `127.0.0.0/8`, `[::1]`), which browsers count as
   secure over plain `http`. So an app with `hsts` refuses every write and handshake from a
   plain-http page other than loopback, in every browser: a server on its host's port 80, its
   own name before the browser has cached HSTS, and also the app itself reached as
   `http://192.168.1.5` or `http://tool.lan`, so an app served that way must not set `hsts`.
   Without `hsts` the scheme is not compared and such a page passes: behind a proxy that ends TLS
   the app cannot tell which scheme it is served over (it reads no `X-Forwarded-Proto`;
   [design Limit 26](../design.md#limit-origin-scheme)), so an app served only over HTTPS says
   so with `hsts`. A route whose callers must not be browsers at all refuses them in its
   `Identify` (a request with `Origin` or `Sec-Fetch-Site`).
2. A request that does not ask to switch gets a 400: the extractor serves tunnels too, so it
   cannot name a required protocol in the `Upgrade` header a 426 must carry. An HTTP/1.0
   request does not ask, whatever its headers say, since HTTP/1.0 cannot switch, nor does one
   whose `Connection` named `upgrade` only once a layer added it: the option must come over
   the wire, in any case and anywhere in its list. An offer with no protocol or an invalid
   protocol name or version gets a 400.
   Corten ignores empty list items and reads all `Upgrade` lines in order (RFC 9110, 5.6.1.2).
   `upgrade.protocol()` returns the first protocol, with its original case and optional version:
   that is the client's first preference and the default for `upgrade.switch`. An app relaying
   an upstream's 101 can instead supply the protocols the upstream actually selected. A WebSocket
   handler calling `upgrade.websocket` accepts an unversioned `websocket` item anywhere in the
   offer, case-insensitively (RFC 6455, 4.2.1). Its 101 sends only `Upgrade: websocket`: a 101
   names the selected protocol, not the offer (RFC 9110, 7.8).

   `websocket()` requires exactly one `Sec-WebSocket-Key`: the standard base64 of 16 bytes, with
   padding and no nonzero padding bits. A missing, invalid or repeated key gets a 400. A
   handshake without exactly one `Sec-WebSocket-Version: 13` gets a 426 with
   `Sec-WebSocket-Version: 13`, `Upgrade: websocket` and `Connection: upgrade`, kept on the
   error page and JSON failures. A handler that gives that error a 400 (`with_status`) keeps
   only `Sec-WebSocket-Version: 13`; any other status (a 404 that hides the socket) carries none
   of the three. A route that does not take `Upgrade` never switches: only an `Upgrade` makes
   the 101, so a socket opens only where a route declared one. A URL that is a socket and also
   something else (a page, or a gateway's relayed answer) takes `Option<Upgrade>`, `None` when
   the request does not ask, and returns `SwitchOr<A>`: `upgrade.websocket(run)?.into()` or
   `SwitchOr::Answer(page)`. Its failures are answered as `A`'s are, and a switch it asks for is
   checked as above.
3. The request's own `Signal` ends with the 101, so the callback gets its own. It aborts with
   `Abort::Shutdown` when process drain begins, at the stop of the server that accepted the
   connection where that is another (a `Server`, at the `stop` it was given), or when that
   server's serving future is dropped while the process goes on (a
   `tokio::select!` or a timeout around `corten::serve`), even for a clone kept by a task after
   the callback returns. A callback that
   starts after one of them has begun receives an already-aborted signal. Shutdown does not wait for
   the callback: the server returns without it, and the socket closes when the callback drops
   the stream. Each wait made on this signal (`signal.aborted()`) allocates once, so a loop
   makes one wait and keeps it, as above; `signal.is_aborted()` takes a lock of the signal's
   own. Work that should go on after its serving future is dropped waits on a stop of the app's
   own instead of the callback's `Signal`: a `tokio::sync::watch` that a task started before
   the app serves sets after `corten::shutdown_signal().await`. The callback runs in a task of
   its own, so it spawns nothing for that (`corten::upgrade::Switch` shows it).
   `App::send_timeout` still holds on the switched connection: a write the client has made no
   room for in 60 seconds fails with `TimedOut`, and the socket should end there. The
   connection counts against `App::max_connections` until the work drops the stream, and
   nothing of Corten's ends one where neither side sends: the work ends idle sockets (a deadline
   from the last frame heard, with pings for a client that only listens, as above and in
   `examples/watchlist`'s `socket.rs`) and should bound how many it keeps, or they take the cap
   from every other request.
4. Message size, compression, what may wait to be sent and per-message checks are the
   WebSocket library's settings and the route's code: Corten does not read frames.
5. `upgrade.switch(headers, run)` answers with an upstream's 101 and its headers instead, for a
   tunnel that relays another server's switch and then passes bytes both ways
   (`tokio::io::copy_bidirectional`).
6. Only HTTP/1.1 connections served by `corten::serve` or a `Server` switch; an HTTP/2 request (no extended
   `CONNECT`) and a test's `app().test()` get a 400. A 400 needs no `Upgrade`, so it has none
   (nor `Connection`), and HTTP/2 forbids both headers anyway.

The final response after middleware must still carry this request's
`Switch` and select exactly what the helper selected: `websocket` alone for `websocket()`, and
for `switch()` the `Upgrade` the `Switch` has when it becomes a response (from its headers or
`Switch::header`), in the same order, each protocol offered. A declined or replaced non-101
answer stays HTTP and starts no work. A helper's 101 whose selection middleware changed, or
with an unoffered protocol, no `Connection: upgrade` or a response `close` option, becomes an
empty 500 and the connection closes (RFC 9110, 7.8; RFC 9112, 9.6). A WebSocket 101 must
select only unversioned `websocket`, with a valid request handshake and exactly one matching
`Sec-WebSocket-Accept` (RFC 6455, 4.1, 4.2.2 and 11.3.3). Its `Sec-WebSocket-Protocol`, if it
has one, must be a single line holding exactly one of the values the client sent, compared in
its case: a subprotocol the client did not offer, two of them, or one a layer added to the
request is the same 500, since the client would end the connection (RFC 6455, 4.1). One with
space around it is the same 500 by Corten's rule that the value the app set is exactly one
offered value, not because a client must reject it (HTTP allows optional whitespace around a
field value, RFC 9110, 5.5). It must also be the one the route selected (with `Switch::header`, or among a
relay's headers), or none where the route selected none: a 101 whose subprotocol a layer
replaced, removed or added is the same 500, so the work never runs for a subprotocol its route
did not choose. `Sec-WebSocket-Extensions` is not checked. Nothing is started when the handler
builds or converts the `Switch`, so a `Switch` dropped, replaced, or lost to an error or a
panic starts nothing; the work begins only for the valid 101 the connection sends. A layer
that builds a fresh 101 with the same lines and moves the response's extensions onto it keeps
the switch; a 101 that carries another request's `Switch` is a 500. A requested 101 without
a matching `Switch` is also a 500, and so is any 101 to a request that asked for no switch: the
only 101 a connection sends is a committed switch. The connection strips
its body and framing fields, including `Trailer`, and flushes the head and earlier replies
before handing over the socket.

A request's `Connection: upgrade, close` can still switch: `close` ends HTTP persistence,
not the upgraded stream. Corten does not echo `close` into the 101 (RFC 9112, 9.6).

If the body was read to its end, by the handler or by the connection, and any reuse check
([item 5](#cortens-own-connection)) run on it kept the connection, the first byte the stream
reads is the first byte after that body. Otherwise the connection replaces the 101 with an
empty 400 and closes (a read error while it checks ends the connection with neither). It also
does so when the framing indicates content and `Expect: 100-continue` was not answered by
ordinary body demand: RFC 9110, 7.8 requires the 100 before a 101. No late 100 is sent for a
switch.
These 400s are for a switch that is otherwise valid: a 101 that does not carry this request's
`Switch` is the 500 whatever the request's body or `Expect`. Without content framing, or with `Content-Length: 0`, the switch proceeds without a 100 (RFC 9110, 10.1.1). Replacement responses are private and not cacheable.

### CONNECT tunnels

`App::connect(handler, state)` serves an HTTP/1.1 `CONNECT host:port`. Without it a well-formed
authority-form request gets `501`; an invalid `Host` or target, including a path or absolute
URL in place of the authority, gets `400` before a route handler runs.
The handler is an async function of the `corten::upgrade::Connect` the endpoint admitted and then
up to six readers of the request, as a route's handler has (`HeaderMap`, `State<T>`), with the
state they read, `()` for none. The handler, and what a closure captures, must be `Clone`. A
`CONNECT` has no content, so a reader of the body does not compile, and no route can ask for a
`Connect`. A `Caller<T>` that finds nobody answers as a route's does, with a server's `401` or a
redirect to sign in. A proxy asks with `407` and `Proxy-Authenticate`, so read
`Option<Caller<T>>` or the headers and answer that yourself, as the example below does.
`Host` must occur once and have valid syntax, but neither it nor the target is checked against
[the app's host names](#host-names). The handler can receive any syntactically valid target,
including IP literals, loopback and link-local addresses. Put proxy authentication at app scope
or in the handler, and authorize the exact destination **and port** before dialing. A name can
resolve to a loopback, link-local or metadata service address: check the resolved address you
actually connect to, not just the authority text. The
handler runs after the usual app checks and middleware. There is no path, so no area's or API's
steps apply, even for an API mounted at `/`. A Tower layer can still authenticate; only the
registered handler can accept the tunnel. The endpoint refuses a nonzero
`Content-Length` or any `Transfer-Encoding` with `400`, and `Expect: 100-continue` with `417`
when the framing is otherwise empty. It also refuses with `400` a request whose target your
middleware took off its URI.

This proxy serves one configured peer. `authorized` is the app's credential verifier and
`upstream` is a configured address, never an address supplied by the client.

```rust
use corten::{http::{header, HeaderMap, IntoResponse, StatusCode}, prelude::*, time::timeout, upgrade::Connect};
use std::{net::SocketAddr, time::Duration};
use tokio::{io::copy_bidirectional, net::TcpStream};

fn proxy(upstream: SocketAddr, authorized: fn(&HeaderMap) -> bool) -> App {
    let relay = move |connect: Connect, headers: HeaderMap| async move {
        if !authorized(&headers) {
            return (StatusCode::PROXY_AUTHENTICATION_REQUIRED,
                    [(header::PROXY_AUTHENTICATE, "Basic realm=\"relay\"")]).into_response();
        }
        if connect.authority() != "peer.example:443" {
            return StatusCode::FORBIDDEN.into_response();
        }
        let mut peer = match timeout(Duration::from_secs(3), TcpStream::connect(upstream)).await {
            Ok(Ok(peer)) => peer,
            Ok(Err(_)) => return StatusCode::BAD_GATEWAY.into_response(),
            Err(_) => return StatusCode::GATEWAY_TIMEOUT.into_response(),
        };
        connect.tunnel(move |mut stream, signal| async move {
            tokio::select! {
                _ = copy_bidirectional(&mut stream, &mut peer) => {},
                _ = signal.aborted() => {},
            }
        }).into_response()
    };
    App::new(Routes::new()).connect(relay, ())
}
```

Return the `Switch` that `connect.tunnel` answers. The connection starts the callback after it sends
the final `2xx` carrying this request's acceptance. Middleware can edit the response head or move
its empty body onto a new response. A refusal or replacing the body drops the acceptance and does
not start the callback. Corten never answers CONNECT in the browser runtime's modes,
regardless of `corten` or `Accept`, even if middleware changes the method before the tunnel
handler runs. Sign-in and handler redirects send an HTTP redirect with
`Location`, never `204` with `corten-location`.
A successful response has no body, `Content-Length` or `Transfer-Encoding`; buffered bytes beyond the request arrive
first on `Stream`, even if they look like another HTTP request. A refusal such as `407` closes
without processing further requests on that connection (RFC 9931, section 8). The connection
flushes the refusal before closing. A `2xx` to `CONNECT` tells the client the connection now
tunnels (RFC 9110, section 9.3.6), so only one carrying this request's acceptance is sent as one.
A `2xx` without admission or without that acceptance (the handler never called
`connect.tunnel`, or replaced its body), or any `101` to `CONNECT`, becomes a closing `501`.
A test that calls `app.router()` with a `CONNECT` reaches the handler and sees its refusals; no
connection offers a tunnel there, so `connect.tunnel` answers the `501`.

A tunnel holds a connection permit until its stream is dropped, even when idle. The HTTP header
timeout and handler deadline no longer bound it; the send timeout still bounds a blocked write.
Production handlers should cap concurrent tunnels and end inactive ones with an application idle
timeout. Select the callback's `Signal` for shutdown: the process's, the stop of the server
that accepted the connection, or that server's serving future being dropped while the process
goes on. This is
not the request's signal: the callback's signal does not abort when the HTTP response is sent.
As with a protocol switch, retained clones observe `Abort::Shutdown` even after the callback
returns, and a tunnel meant to go on after its serving future is dropped waits on a stop of
the app's own instead.
Shutdown does not wait for the tunnel callback.
The access event records the wire status and zero HTTP content bytes on success. Record the
destination in the handler if needed; the access event's path field is empty for authority-form.

### Relays

`corten::Relay::new(status, headers, body)` is another server's answer passed on as it came, for a
gateway or a backend for a frontend: its status, its headers less the hop-by-hop ones, and its body
as it arrives (`Body::from_stream(res.bytes_stream())` from reqwest). A failure status keeps the
upstream's body, never the error page or the JSON error. The app's security and cache rules still
apply, except that a `Content-Security-Policy` the upstream sent replaces the app's: a relayed
page's scripts were written for its own policy (their nonces and hosts), which the app's would
block. Who may frame it stays the app's: its `frame-ancestors` is enforced beside the upstream's
policy, and its `X-Frame-Options` (none, for a page another origin may frame) replaces the
upstream's ([below](#a-policy-for-part-of-the-app)).
Without an upstream policy, the app's applies. A `Permissions-Policy` the upstream sent is kept the
same way, and a relayed page without one gets the app's. A streamed body is passed on as each piece
arrives. Corten compresses no relayed body, buffered or streamed, an event stream included, so a
long relayed stream holds no compression context: the encoding is the upstream's. A relay that
should be compressed forwards the client's `Accept-Encoding`, and the upstream's encoded body goes
on as it is, as long as the HTTP client does not decode it (for reqwest, leave its `gzip`, `brotli`
and `zstd` features off). When the connection drops the body, it also drops the upstream request.
A client's clean close looks the same as one that only finished sending and still reads its answer,
so an ordinary relay is kept for a while after it. A relayed stream that ends only when its client leaves, such as
an event stream, is passed as `Body::from_stream(upstream.bytes_stream()).ends_with_client()`: the
connection drops it, and the upstream request, once it has read the client's close and written what
was produced. Do not mark a file or another answer that ends by itself. `send_timeout`
(60 seconds when it is `None`) bounds a quiet relay after a known FIN or when an abandoned upload
reaches its discard limit. Otherwise a hidden EOF can leave it waiting
([connection behavior](#cortens-own-connection)). The route decides what else to drop (such as
`Set-Cookie`).

A route that answers some requests itself and passes the rest on (by method, body or tenant,
while it moves off another service; a cache in front of an upstream) names one answer for both.
A page route's is `PageOr<Relay>`, a page or the relayed answer. A JSON route's is
`Result<JsonResponse, JsonError>`: `Ok(Json(value).into())` for its own answer and
`Ok(relay.into())` for the upstream's, which stays the upstream's (its status, headers and
failure body, its encoding) as a `Relay` is anywhere. A route that only relays returns `Relay`:
its own failures (a path that does not parse) are then the error page, and it can be `Public`
(with `Request` in place of the `RelayRequest` below).
A JSON route that relays some requests is never `Public`, as no `JsonResponse` is, so a shared
cache keeps neither of its answers.

An app moved onto Corten a slice at a time serves its own paths and relays the rest to the
old server behind a catch-all route. `any = relay` serves every method there, those the app never
names included (`OPTIONS`, `PROPFIND`), so the upstream answers them, not Corten's 405 or 501.
Since the upstream may implement any method, an app with a relay anywhere implements every one:
at a path the app routes itself, a method its route lacks is a 405 with that route's `Allow`,
`PROPFIND` included, never a 501 ([error pages](#error-pages)). Where every such route says
[`unchecked_origin`](#a-relay-that-leaves-the-same-origin-check-to-the-server-behind-it), the app
implements the methods that word passes on, and any other is a 501. Corten
still answers what it answers for every route first: a write from another site is a 403 (only a server
that refuses such writes itself may
[have the check left to it](#a-relay-that-leaves-the-same-origin-check-to-the-server-behind-it)), and
under an API that allows other origins a CORS preflight from one of them is Corten's (one from
any other origin reaches the old server, and the write after it is still refused). It is
the route's only handler, which the module checks when it compiles, so `any` is named in a
`#[corten::routes]` module (an area's or an API's as well) and has no builder for routes added by
hand. A path the app routes itself keeps only the methods it names: when the
old server still takes a `POST` where the app now serves the `GET`, name a relay for it there
too. A route with a parameter holds its handlers to taking its `Params`, so a handler cannot
ignore what the path says by mistake; for a catch-all that means the relay sees the paths its
`rest: &str` can read (one that is not UTF-8 once decoded is a 400). One relay for several
catch-alls is generic over the route, and the compiler picks the route at each name. A route
without a parameter has no `Params`, so it takes a handler without one, `any = relay_here`, that
calls the same forwarding code:

```rust,ignore
/// The old server: its scheme and host, no path and no slash after them.
const OLD: &str = "http://old.internal:8080";

/// Follows no redirect, since a `Location` is the visitor's to follow, and takes no proxy from the
/// environment, which would get the visitor's cookies.
static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    let client = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).no_proxy();
    client.build().expect("a client starts")
});

async fn relay<R: FromUrl>(_: Params<R>, request: RelayRequest) -> corten::Result<Relay> {
    let mut headers = request.headers;
    if let Some(client) = request.client {
        headers.insert("x-forwarded-for", HeaderValue::try_from(client.to_string())?);
    }
    // Only in an app that lists its hosts with `Policy::host`.
    if let Some(host) = request.host {
        headers.insert("x-forwarded-host", host);
    }
    // Only in an app served over HTTPS alone.
    headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));

    // A stream has no length of its own, so write the one the visitor said. A write with no body
    // says 0, without which some servers refuse it.
    let length = http_body::Body::size_hint(&request.body).exact();
    if let Some(length) = length.filter(|length| *length > 0 || !request.method.is_safe()) {
        headers.insert("content-length", length.into());
    }
    // The address is put together as text, never with a URL library's `join`.
    let mut old = CLIENT.request(request.method, format!("{OLD}{}", request.uri));
    if length != Some(0) {
        old = old.body(reqwest::Body::wrap_stream(request.body.into_data_stream()));
    }
    let answer = old.headers(headers).send().await?;
    Ok(Relay::new(answer.status(), answer.headers().clone(), Body::from_stream(answer.bytes_stream())))
}

#[corten::routes]
pub mod url {
    #[route("/{*rest}", any = relay)]
    pub struct Elsewhere<'a> { pub rest: &'a str }

    #[route("/api/{*rest}", any = relay)]
    pub struct OldApi<'a> { pub rest: &'a str }
}
```

This is the form for reqwest, with its `stream` feature and the `http-body` crate. Its
`Body::wrap` does not take the body, which is not `Sync`; a stream does, and without the length
line every request would go out chunked, which some old servers refuse.

Never resolve `request.uri` against the old server's address with a URL library's `join`. A path may
begin with two slashes, and `//evil.example/x` joined to any address is `http://evil.example/x`: a
link on any site would send the visitor's cookies there. An HTTP client may also resolve `..` and its
encoded form (`%2e%2e`) before it sends, so a relay that is to reach only part of the old server
checks the path for them first.

A catch-all outside an `App::api` does not reach under its prefix: with an API at `/api/v2`,
`/api/{*rest}` relays `/api/v1/..` and `/api/v2` answers its own unknown URLs with its JSON 404.
What the old server still serves under the API's prefix is relayed from the API's own module, a
`#[route("/api/v2/{*rest}", any = relay)]` there, so it meets the API's settings.

`RelayRequest` is the request to pass on, as fields: the method, the path and query as sent, the
headers, the unread body, the host the request asked for and the visitor's address. Corten takes
out of the headers what belongs to one connection and what a visitor can write about itself:

1. What was said to this connection alone: `Connection` and what it names (but not `Origin` or a
   `Sec-Fetch-*`, which say where a write came from), `Keep-Alive`, `Proxy-Connection`, `Proxy-Authenticate`, `Proxy-Authorization`, `TE`, `Trailer`,
   `Transfer-Encoding`, `Upgrade` and `Expect`. A relay does not pass a protocol switch on: a
   WebSocket's route takes [`Upgrade`](#websockets-and-relays).
2. What a visitor can write about itself: every `X-Forwarded-*`, `Forwarded` and `X-Real-IP`. Write
   the ones the old server reads, as above, from `client`, the address as `ClientIp` finds it
   through the [proxies the app trusts](#the-clients-address), and `host`. The lines of a
   proxy in front of the app are dropped too, `X-Forwarded-Proto` included: the app knows its scheme,
   and writes `https` only if it is served over HTTPS alone. Write `X-Forwarded-Host` from `host`
   only where the app lists its hosts with `Policy::host`: elsewhere a client can name an IP address,
   or under `any_host` any host, and an old server that writes links from it would mail them. If the
   old server believes a header of another name, remove it or write it yourself: another for the
   address (`X-Client-IP`, `True-Client-IP`), or one that changes what is asked (`X-Original-URL`,
   `X-HTTP-Method-Override` and
   [their like](#a-relay-that-leaves-the-same-origin-check-to-the-server-behind-it)).
3. `Host`. The HTTP client sends the old server's own name. An old server that compares `Origin`
   with its host refuses every write until it is given the visitor's, so write `host` where it reads it.
4. `Content-Length`. The body says its length where the request did, so one the handler changes
   does not go out with the old one: write it from the body, as above, or give the body to an HTTP
   client that takes an `http_body::Body` and reads the length itself.

`Via` and `Max-Forwards` are the handler's: they go on as sent, and a relay that is to count as a
gateway (RFC 9110 7.6) adds its own `Via` and answers an `OPTIONS` or a `TRACE` whose `Max-Forwards`
is 0. The body's trailers are not passed on.

`Cookie` and `Authorization` go on, several `Cookie` lines (HTTP/2) as one, joined with `"; "`. The
app's own session cookie is among them, so take it out where the old server is not to act as the
visitor, and a `Set-Cookie` that server answers with comes back for the app's host: leave it out of
the relay's headers where it is not to write there. A `Location` with the old server's own address
reaches the visitor as written, so rewrite it to the app's, or have that server write relative ones.

The handler's whole answer must be the old server's,
`Relay` or a `Result` of one, or the app does not compile; one that also answers for itself
(`PageOr<Relay>`, a `JsonResponse`) or is `Public` takes `corten::http::Request`, and both lists
are its own to keep. Reading `client` here does not make the answer private, as `ClientIp`
does: the old server's `Cache-Control` goes out as it sent it, so a page that server makes for an
address must say so itself.

The body is held to the route's limit (`App::body_limit`, 2 MiB unless set, or its area's or API's
own). A request that says it is longer is a 413 before the handler runs. One that does not say, and
passes the limit on the way, ends in an error, so the old server never takes the part it got for the
whole. The visitor gets the 413 if the handler then returns an `Err`, and the old server's answer if
it gave a complete one; an answer still streaming when the body passes the limit breaks off. The 413
needs the HTTP client's error passed on with its source, as `?` does above, and over HTTP/2 to the
old server reqwest does not keep it: that visitor gets a 500 and the log an error line, while the
old server sees a reset and never a short body. An old server reached over `https` may choose HTTP/2
by itself, so build the client with `.http1_only()` to keep the 413 there.

If the old server takes uploads, raise the limit of the area or API its relay is in, and its
deadline too (`.deadline(..)`, 30 seconds unless set), which runs until that server begins its
answer.

### A relay that leaves the same-origin check to the server behind it

Corten refuses another site's write before a relay's handler runs. Some servers take such writes on
purpose and check them themselves: a sign-in server that any provider's page may post back to, or
one with its own list of sites. The relay in front of it says `unchecked_origin`, and Corten passes
every request on, whichever site sent it, with the visitor's cookies and `Authorization`. A CORS
preflight goes to that server too, also in an API that allows other origins.

```rust,ignore
#[route("/auth/{*rest}", any = relay, unchecked_origin)]
pub struct Auth<'a> { pub rest: &'a str }
```

The handler is the one [above](#relays). Give the word to the narrowest path that needs it, and only
where both of these hold:

1. **The server behind the route refuses other sites' writes itself**, by `Origin` and
   `Sec-Fetch-Site`, on every method that writes, and answers its own preflights. One that relied on
   Corten's check, or on its cookie being `SameSite`, can be written to by every site from the day the
   word is added, and no test of the app fails. Both lines go on as the visitor's browser sent them; a
   handler that takes them out switches that server's check off.
2. It has to take such writes. For any other server leave the word out: `any = relay` passes everything
   else on, and Corten refuses the rest. A webhook needs no word either: a provider's server sends no
   `Origin`, and `post = relay` takes it.

**Adding the word can stop the app from starting.** An app with such a relay has no two routes with
paths in common once case is left out: with `/a/{x}` beside `/A/{*y}`, neither of them the relay,
`App::router` panics, and the message names both. It names one route where servers read its own text in
more ways than one, such as `/a/.../b`. Give one of the two, or that one, another path.

**What the app's own code sees.** `Cookie` and `Authorization` are off a write, whichever site sent it,
until the handler has it. A `GET`, `HEAD` or `OPTIONS` keeps them, as on every route. So:

1. A middleware that turns away whoever is not signed in turns every write to the relay away. One that
   counts or logs by user finds no user on a write, and the error page for a server that is down is
   drawn as for a visitor who is not signed in.
2. Nothing else that says who is asking is hidden. A header that a proxy in front adds, a client
   certificate, the address, a key in a header of the app's own (`X-Api-Key`, which a script on another
   site can send once the server behind says yes to its preflight) and what an `App::layer` found are
   there while a middleware runs, on another site's write too. It must not act on them for such a route.
3. A `Cookie` or `Authorization` line that a middleware writes replaces the visitor's, and so goes out
   with a write from any site.
4. The two travel in the request's extensions, so a middleware that makes a new `Request` must move
   those over (`Request::into_parts`); where it does not, the visitor gets a 500 and the log says why.
   So does a read, which has nothing hidden but is marked as one there: with the mark gone too, Corten
   cannot tell it from a write that lost its visitor and was made a `GET`.
5. The method the request came to the route with decides. A middleware that makes a `GET` of a write
   finds no visitor, and the server behind does. One that makes a write of a `GET` sends another site's
   request on as a write with the visitor's cookies, on a relay without the word too, since Corten's
   check has let the `GET` by.

**It is no guard in front of the old server.** Which paths the relay answers (below) says which program
answers. The old server keeps its own guard for its own `/admin`. It also shares the app's origin: it is
sent the app's session cookie, and can set any cookie for the host. Take the app's own out of `headers`,
and out of a `Set-Cookie`, where it should not. Under `Policy::without_default_cache_control`, an answer
it sends with no `Cache-Control` goes out with none, so that server must say `private` itself.

**What Corten cannot see** is a server that

1. takes its route from something else than the path (`/index.php/admin/x`, `?r=admin/x`), or the method
   from a form's `_method`;
2. rewrites the path by rules of its own;
3. folds or normalizes letters beyond ASCII, or reads an overlong UTF-8 `/`;
4. reads a Windows stream name (`admin::$..`) or short name (`/ADMIN~1/x`);
5. decodes a path twice and then drops a `%` it cannot read: `/admin%25` goes on, as every percent sign
   written correctly does, and that server sees `/admin`;
6. writes on a `GET`: it gets other sites' `GET`s with the visitor's cookies, as on every route.

**The paths it answers.** A relay with the word answers the paths of the area, the API or the app that
its module declares, and leaves the others to a 404. So `/{*rest}` in the app's module may stand before
a whole old server, beside an area at `/admin`: `/admin/nothing-here` is that area's 404, and no
spelling Corten reads goes around the area's middleware (`/%61dmin/x`, `//admin/x`, `/Admin/x`,
`/admin;v=1/x`, `/admin%2Fx`, `/admin./x`). What the old server still serves there is relayed from a
module of the area, a second one where the first says `caller = ..`. An old server that has an `/Admin`
of its own beside the app's `/admin` cannot be reached at it. `/corten/` is always Corten's, and
`/assets/` in an app with static files.

**Nor does it go around another route of the app's**, of whatever methods. A path is the relay's only if
every way the old server may read it finds this relay again. Beside `/{*rest}` with the word, the app's
own `/account` and a webhook's `post = relay` keep every spelling of their paths: `/Account`,
`/account;x`, `/account/` and `/%61ccount` are a 404, so an old server's own `/Account` cannot be
reached. An encoded `/` is read both as a slash and as text, and `/@scope%2Fname` goes on. A route holds
its own paths and no more: `/old` and `/old/` are not `/old/{*rest}`'s, and are the wide relay's until
they have routes too.

A path that servers read in different ways is a 404 too, wherever it leads, and the old server never
sees it:

1. an empty segment, a `.` and one of `;` parameters alone, which some servers leave out: a path that
   carries a whole URL (`/img/https://cdn.example/a.png`) or a key with `//` needs a relay without the
   word. A last `/` is none;
2. a `..` segment, however it is spelled, and any other name of dots and spaces alone;
3. a `\`, encoded or not;
4. a control byte, encoded or not;
5. an encoded `/` after a `;` in the same segment (`/a;path=b%2Fc`);
6. an escape left once the path is decoded: `/%2561`, `/%u0061`, and so a literal `%` written `%25`
   before two hex digits (`/100%2520off`). A `%25` before anything else goes on (`/100%25`);
7. a `%` as sent without two hex digits after it (`/100%`, `/%zz`), which some servers drop.

A path passed on goes on as it was sent. One that is not UTF-8 once decoded (`/caf%E9`) is a 400, as
for every relay that takes `Params`. `{*rest}` matches one byte or more, so a server at `/legacy` takes
three routes: `/legacy`, `/legacy/` and `/legacy/{*rest}`.

**What else changes on such a route**, checked when the crate compiles unless it says otherwise:

1. `any = ..` is its only handler, with no `without(..)`, `unstaged`, `tool`, `data`, `rows`,
   `patches`, `gives` or `no_store`, in a module without `caller = ..`. `relay = ..` is an error that
   names both forms.
2. The handler takes `RelayRequest` last, before it any of `Params`, `State`, `Method`, `Uri`,
   `Version` and `Signal`, and nothing else. It answers a `Relay` or a `Result` of one.
3. At run time, seven more headers are taken out, with `_` for `-` too, which name another path or method than the
   one Corten checked: `X-Original-URL`, `X-Original-URI`, `X-Rewrite-URL`, `X-Envoy-Original-Path`,
   `X-HTTP-Method-Override`, `X-HTTP-Method` and `X-Method-Override`. `Proxy-Authorization`, which no
   relay passes on, is taken out in both spellings here.
4. It passes on `GET`, `HEAD`, `POST`, `PUT`, `PATCH`, `DELETE`, `OPTIONS`, `QUERY`, `PROPFIND`,
   `PROPPATCH`, `MKCOL`, `COPY`, `MOVE`, `LOCK`, `UNLOCK` and `REPORT`. Any other method, `TRACE` and
   `CONNECT` too, is a 405.
5. It passes no WebSocket on. That path keeps `any = ..` with [`Option<Upgrade>`](#websockets-and-relays)
   and Corten's check.

The host check, the deadline, the body limit, the middleware, the security headers and the cache rule
are as on every relay ([design Choice 28](../design.md#choice-fixed-stages)).

## Other protocols

Corten speaks HTTP/1.1 with pages, forms, JSON, server-sent events and WebSockets. Other
protocols and formats are the app's, and each has one place beside the framework, not a second
router merged after `app.router()` or a second server with a shutdown of its own: there they
would skip the host check, the app's middleware, `Caller<T>` and the grace that `serve` gives
requests and tasks.

1. A binary or XML body (Protobuf, CBOR, MessagePack, XML): a route under `App::api` whose
   handler takes the whole `corten::http::Request`, reads the body with
   `bytes_up_to(request.into_body(), max)` up to the route's own limit, decodes it with the
   format's crate (`prost`, `ciborium`, `rmp-serde`, `quick-xml`), and answers
   `Media::new(content_type, bytes)`, or JSON. Its failures are the API's JSON (`Api::errors`
   for another shape). A body too large to hold (a file `PUT` to a store) is read as it
   arrives with `pieces_up_to(request.into_body(), max)` instead, under an API whose
   `deadline` leaves time for it (its idle time and minimum rate, not the deadline, are what
   give up on a client that trickles it in; a body read whole, by `bytes_up_to`, `Form` or
   `Json`, is bounded by the deadline alone, so keep one on those routes); a large upload sent
   as a form is `Upload`
   ([requests and forms](requests-and-forms.md)).
2. Webhooks a vendor sends: a `POST` route under `App::api`, as above, in a routes module
   without `caller =` ([Areas](#areas)). The signature covers the bytes as sent, so the handler
   reads them with `bytes_up_to`, checks the signature by the vendor's scheme, comparing it in
   constant time (the `hmac` crate's `verify_slice`), and only then parses them
   (`serde_json::from_slice`). A server's request usually has no `Origin` or `Sec-Fetch-Site`,
   so Corten's check of writes from other sites lets it through. A vendor that sends `Origin` is
   refused until an API allows it (`Api::allow_origin`), which opens every route of that API to
   the vendor's pages: give the webhook an API of its own (`/api/hooks`, nested in the app's) and
   allow the origin there alone (`allow_any_origin` there, where the vendor sends more than one or
   does not say which). The signature is the check, and an `Identify` cannot make it,
   since it does not read the body. Vendors retry and deliver an event more than once: the
   handler records the event's id and answers a repeat as done, and answers quickly, leaving slow
   work to a task.
3. GraphQL, for an app that must offer it: a library such as `async-graphql` on a `POST` route
   under `App::api`, the body read with `bytes_up_to` and the response written as
   `Json(corten::json::Raw::new(bytes)?)` (which checks the library's bytes are JSON, one parse
   per response, since each is new). It is a second way to read what the screens read, which
   [architecture](../architecture.md#rules-that-keep-surfaces-from-drifting) keeps to one, a
   `POST` that no cache keeps (no `Public`), and the depth and cost limits of a query are the
   library's to set.
4. gRPC: `tonic` on a port of its own, in an `App::task`. It needs HTTP/2 end to end, which
   Corten does not serve ([design Limit 14](../design.md#limit-http1)), so it is not a route: its
   own interceptors check who calls it, and a browser reaches it only through a gRPC-Web proxy.
   Its port is bound before `serve`, as the example below binds its own, and served with tonic's
   `serve_with_incoming_shutdown` until the task's signal aborts.
5. A raw TCP or UDP protocol: a socket bound before `serve`, so a port that is taken stops the app
   at startup rather than leaving it ready without it, and handed to an `App::task`. It is bound
   where `main` builds the app, not in the function tests build it with, which then starts no task
   and binds no port. A TCP task accepts until the signal aborts, then stops listening and lets the
   connections it accepted finish within the grace (a task still running at its end is ended,
   [Tasks](#tasks)); a connection that lasts (a session of many requests) takes a clone of the
   signal and stops at the next request boundary once it aborts. A UDP task reads datagrams until
   the signal aborts.

```rust
use std::time::Duration;

use corten::{
    extract::bytes_up_to,
    http::{Request, StatusCode},
    json::Raw,
    prelude::*,
    Error, Media, Signal,
};
use tokio::{io::AsyncWriteExt, net::TcpListener, task::JoinSet};

/// The largest batch the route takes.
const MAX_BATCH_BYTES: usize = 4 * 1024 * 1024;
/// The largest event a vendor sends.
const MAX_EVENT_BYTES: usize = 64 * 1024;
/// The largest GraphQL query the route takes.
const MAX_QUERY_BYTES: usize = 64 * 1024;

#[corten::routes(api = Ingest)]
mod api {
    #[route("/ingest")]
    pub struct Ingest;

    #[route("/ingest/batch", post = batch)]
    pub struct Batch;

    #[route("/ingest/vendor-events", post = vendor_event)]
    pub struct VendorEvent;

    #[route("/ingest/graphql", post = graphql)]
    pub struct Graphql;
}

/// A binary batch in, a binary receipt out.
async fn batch(request: Request) -> corten::Result<Media> {
    let body = bytes_up_to(request.into_body(), MAX_BATCH_BYTES)
        .await?
        .ok_or_else(|| Error::status(StatusCode::PAYLOAD_TOO_LARGE))?;
    // Decoded with the format's crate here: `prost::Message::decode(body)`.
    let receipt = (body.len() as u64).to_be_bytes();
    Ok(Media::new("application/octet-stream", receipt.to_vec()))
}

/// A vendor's event: the signature is checked on the bytes as sent, then they are parsed.
async fn vendor_event(request: Request) -> corten::Result<StatusCode> {
    let signature = request.headers().get("vendor-signature").cloned();
    let body = bytes_up_to(request.into_body(), MAX_EVENT_BYTES)
        .await?
        .ok_or_else(|| Error::status(StatusCode::PAYLOAD_TOO_LARGE))?;
    if !signature.is_some_and(|signature| verify(&body, signature.as_bytes())) {
        // Not a 401: no HTTP authentication scheme would let the vendor send it another way.
        return Err(Error::status(StatusCode::FORBIDDEN));
    }
    let event: serde_json::Value = serde_json::from_slice(&body).map_err(|_| Error::status(StatusCode::BAD_REQUEST))?;
    // The event's id is recorded, so a repeat is answered as done; slow work goes to a task.
    let _id = event.get("id");
    Ok(StatusCode::NO_CONTENT)
}

/// The vendor's scheme: an HMAC of `body` with the app's secret, compared with `signature` in
/// constant time (the `hmac` crate's `verify_slice`). A stand-in here that refuses every event,
/// so a copy refuses until the real check replaces it.
fn verify(_body: &[u8], _signature: &[u8]) -> bool {
    false
}

/// A GraphQL query in, the library's JSON out.
async fn graphql(request: Request) -> corten::Result<Json<Raw>> {
    let _query = bytes_up_to(request.into_body(), MAX_QUERY_BYTES)
        .await?
        .ok_or_else(|| Error::status(StatusCode::PAYLOAD_TOO_LARGE))?;
    // The library executes the query here and writes its response.
    let response = br#"{"data":{"lots":[]}}"#.to_vec();
    Ok(Json(Raw::new(response)?))
}

/// A line protocol on a port of its own: each connection is told the app's name. Connections in
/// progress when the signal aborts finish, within the grace.
async fn hello(listener: std::net::TcpListener, signal: Signal) {
    let Ok(listener) = TcpListener::from_std(listener) else { return };
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            biased;
            _ = signal.aborted() => break,
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
            accepted = listener.accept() => match accepted {
                Ok((mut socket, _)) => {
                    connections.spawn(async move {
                        let _ = socket.write_all(b"corten\n").await;
                    });
                }
                // Out of file descriptors, say: logged, and tried again after a pause.
                Err(error) => {
                    tracing::warn!("hello: accept failed: {error}");
                    corten::time::sleep(Duration::from_millis(100)).await;
                }
            },
        }
    }
    // New connections are refused from here; those accepted finish.
    drop(listener);
    while connections.join_next().await.is_some() {}
}

/// The app, as the tests build it: no port, no task.
fn app(pages: Routes) -> App {
    App::new(pages).api(api::api)
}

/// The app `main` serves, with the protocol on its port, bound here, before `serve`: a port
/// that is taken stops the app as it starts. On `HOST` when it is set, as `serve` is (`0.0.0.0`
/// in a container), and on this machine alone otherwise (IPv4 here; `serve` also takes `::1`).
fn served(pages: Routes) -> std::io::Result<App> {
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let listener = std::net::TcpListener::bind((host.as_str(), 7070))?;
    listener.set_nonblocking(true)?;
    Ok(app(pages).task("hello", move |signal| hello(listener, signal)))
}
# let _ = app(Routes::new()).router();
```

## Who is asking

A handler that needs to know who is asking takes a `Caller<T>`, where `T` says how one is
found (`Identify`): a person by a session cookie, a partner by an API key. The handler's
arguments say what the route needs, and Corten answers for it in the request's mode:

```rust
use corten::{http::request::Parts, prelude::*, security::cookie};

#[derive(Clone, Hash)]
struct Viewer { name: String }

impl<S: Sync> Identify<S> for Viewer {
    async fn identify(parts: &Parts, _state: &S) -> Result<Self, Refused> {
        // A real app reads its session store here (`S` is the routes' state).
        match cookie::get(&parts.headers, "session") {
            Some(name) => Ok(Viewer { name: name.to_string() }),
            None => Err(Refused::sign_in(&url::SignIn)),
        }
    }
}

#[corten::routes]
mod url {
    #[route("/", get = home)]
    pub struct Home;

    #[route("/account", get = account)]
    pub struct Account;

    #[route("/sign-in", get = sign_in)]
    pub struct SignIn;
}

// "Sign in" or the name: the handler runs either way.
async fn home(req: Req, viewer: Option<Caller<Viewer>>) -> HtmlResult {
    let name = viewer.as_deref().map_or("Sign in", |v| v.name.as_str());
    req.page(html! { <Layout req={&req} title="Home"><p>{name}</p></Layout> })
}

// Someone signed in, or the browser goes to sign in: the handler never runs without one.
async fn account(req: Req, Caller(viewer): Caller<Viewer>) -> HtmlResult {
    req.page(html! { <Layout req={&req} title="Account"><h1>{&viewer.name}</h1></Layout> })
}

async fn sign_in(req: Req) -> HtmlResult {
    req.page(html! { <Layout req={&req} title="Sign in"><h1>"Sign in"</h1></Layout> })
}

#[component]
fn Layout(req: &Req, title: &str, children: impl Render) -> impl Document {
    html! { <html lang={req.lang()}><head><title>{title}</title><Corten /></head><body><main>{children}</main></body></html> }
}
# let _ = App::new(url::router()).router();
```

| `identify` says | Page, or a form post without JavaScript | Form patch | Data client, JSON route | MCP tool (JSON-RPC, `null` id) |
|---|---|---|---|---|
| `Ok(caller)` | the handler runs | the handler runs | the handler runs | the tool runs |
| `Refused::sign_in(&route)` | 303 to the route (`corten-location` to the runtime's fetch when the route is on another site or names a place) | `corten-location`, and the runtime goes there | JSON 401, without `WWW-Authenticate` | 401, with the endpoint's own `WWW-Authenticate` |
| `Refused::unauthorized(challenge)` | the error page, `Failure::Refused` (401), with `WWW-Authenticate` | the error page, swapped in, with `WWW-Authenticate` | JSON 401, with `WWW-Authenticate` | 401, with `WWW-Authenticate` (and `resource_metadata` with `Tools::authorization`) |
| `Refused::forbidden()` | the error page, `Failure::Refused` (403) | the error page, swapped in | JSON 403 | 403 |
| `Refused::not_found()` | the error page, `Failure::NotFound` (404) | the error page, swapped in | JSON 404 | 404 |
| `Refused::too_many(wait)` | the error page, `Failure::Refused` (429), with `Retry-After` | the error page, swapped in | JSON 429, with `Retry-After` | 429, with `Retry-After` |
| `Refused::unavailable(error)` | the error page, `Failure::Unidentified` (503) | the error page, swapped in | JSON 503 | 503, the error logged |

1. Only a handler that takes a `Caller` pays for the lookup: a public landing page, static
   files and the health checks never touch the session store. Several readers in one request
   (a middleware, the handler and the error page) share one lookup. The first value a request
   keeps on its `Signal` is inline (in practice, a route's one caller lookup); a second value
   moves both into the list that keeps later cells.
2. Reading one makes the answer private (`Cache-Control: private`) and puts the caller in the
   page's key, so after signing in or out the runtime loads the next page in full and the layout
   shows who is asking now. A `Public` answer's handler cannot take one: that does not compile.
   A page that takes a caller, even an `Option<Caller<Viewer>>` that is `None`, and a page that
   takes none have different keys, so a link between the two always loads the page in full. Where
   the runtime follows links itself (a browser with the Navigation API), it learns that only from
   the answer, so the page is asked for twice, by it and then by the browser. Write `data-reload` on
   such a link, or on an element around several (a shop's link from its public pages to the cart),
   and the browser asks once. A `data-patch` form whose write redirects from one kind to the other
   still asks twice. Where the full load itself shows (a script's state in the header, music that
   should go on playing), let both pages take the same `Option<Caller<Viewer>>`.
3. A refused request never reaches the handler's later extractors: the body is not read and
   nothing is written. Refuse with `Refused::unavailable` when who they are cannot be known
   now (the session store is down), so no one is sent to sign in again for nothing.
4. Callers of different kinds are different types with their own lookup: `Caller<Viewer>` from
   a session cookie on the pages, `Caller<Partner>` from a key sent as a bearer token
   (`Authorization: Bearer <key>`) on a `JsonResult` route, where a missing key is a JSON 401
   with `WWW-Authenticate: Bearer realm="partners"`. A type that is a rule over another
   (staff is a viewer with a role) reads the other in its `identify` with
   `let Caller(viewer) = Caller::<Viewer>::find(parts, state).await?;`, so the session is read
   once in the request whichever of the two the handler, a middleware and the error page take.
   The page's key takes each caller's value, not its type, so a rule that holds only the viewer
   (`Seller(Viewer)`, or `Staff<R>(Viewer, PhantomData<R>)` for a rule per permission) keys a
   page as the viewer does: a navigation between a `Caller<Staff<Intake>>` page and a
   `Caller<Staff<Returns>>` page for one person swaps `<main>` instead of loading the document
   in full. A rule that holds more (the org it acts for, a role) is keyed by that too, so a
   layout that draws it is never kept for another, and a rule that refuses is keyed by its
   type, so a layout that reads rules as `Option<Caller<Staff<R>>>` to draw a link per
   permission is keyed by which ones passed. Because a caller is keyed by its data, caller types
   that mean different things should hold data that differs: `Viewer(5)` and `Tenant(5)` hash
   alike, so a type whose ids can equal another's hashes a tag of its own as well (a hand-written `Hash` that writes a constant before the id).
5. A sign-in page whose handler needs a caller would send the browser round in a loop; Corten
   answers it with a 500 instead, and under `corten dev` the page says why.
6. Signing in and out set the cookie on the answer:
   `Ok(req.redirect(&url::Home)?.with_cookie(SetCookie::new("session", &token)))`, and
   `SetCookie::remove("session")` to sign out. `new` panics on a value a cookie cannot carry,
   which suits a token the app made; for one from elsewhere (another service's session token),
   `SetCookie::try_new` returns an `InvalidCookie` the handler maps to its own answer (a 502,
   say; `?` alone is a 500). `SetCookie` (`corten::security::cookie`) makes
   `HttpOnly; Secure; SameSite=Lax; Path=/` the default, and an answer that sets a cookie is never
   stored by a shared cache. A JSON sign-in sets it the same way, `Json(session).with_cookie(..)`.
   Never append a `Set-Cookie` header by hand.
   `SetCookie::path` takes the path as your links write it, such as a typed route's `href()`: a
   browser matches the cookie's path against the request path byte for byte, and asks for the
   path its link wrote. Bytes a browser encodes in a path (non-ASCII, a space and a few
   punctuation marks) are encoded the same way, so `path("/café")` is `Path=/caf%C3%A9`; the
   rest, `%` included, are sent as given. A route's `href()` escapes more than a browser does
   (`'`, `@` in a parameter), so pass the href, not the text it was made from, and leave off any
   query or fragment. A path no request can match is refused: no leading `/`, a semicolon, a `?`
   or `#`, a `|` (browsers disagree on it), an ASCII control byte, a backslash, a `.` or `..`
   segment, an escaped letter, digit or `-._~`, or more than 1,024 bytes once encoded. Like
   `new`, `path` panics on one, which suits a literal; for a path that holds text a request sent
   (a route whose parameter came from the URL), `SetCookie::try_path` returns an
   `InvalidCookiePath` the handler answers instead.
   A return address the sign-in page was given (`?next=/account/cart`) is text from outside:
   `corten::Local::parse(&next)` keeps it only when it is a path on this site (not `//host`,
   `/\host`, a `..` segment or a full URL, so the redirect cannot lead elsewhere; nor a
   percent-escaped letter, digit or `-._~`, which a browser may ask for as another path), and
   `req.serves(&local)` says whether the route the router picks for its path (the app's own or
   an area's, not an API's) has a `GET` handler. Send the user to it with `req.redirect(&local)`.
   A path another app of the product serves is that app's address with the path after it
   (`Uri::try_from(format!("https://shop.example{local}"))`), and anything else goes to a page of
   the app's own.
7. `.message("Invalid API key")` on a refusal is what a client that reads the failure is told:
   the JSON error's message (in the API's own shape, `Api::errors`). The error page a browser
   gets does not show it, and a 503 from `Refused::unavailable` never sends its error. Counting
   failed attempts is the app's (by address or account, in its own store); `Refused::too_many`
   is how the lookup says the count is reached, checked before the credentials so a locked-out
   client learns nothing about them.
   A 401 says how to send credentials (RFC 9110 requires it): `Refused::unauthorized` takes the
   `Challenge` that goes in `WWW-Authenticate`, `Challenge::bearer("partners")` for a key or
   token in `Authorization` (RFC 6750, whose challenge names a realm), with
   `.param("error", "invalid_token")` when the one sent is wrong, and no error when the request
   sent none or another scheme's credentials (RFC 6750 3.1). The lookup reads the key with
   `corten::caller::bearer(&parts.headers)`, which returns the token of RFC 6750's credentials
   (`Bearer` in any case, one or more spaces, the token trimmed) and `None` for no
   `Authorization`, another scheme's credentials, `Bearer` with nothing after it, or credentials
   it cannot read as one token (a value outside visible ASCII, or two `Authorization` lines, which
   RFC 9110 does not let a client send): `None` gets the challenge alone, and a token the app does
   not know adds the error. A lookup that wants RFC 6750's `invalid_token` for unreadable
   credentials treats an `Authorization` that is present but unreadable as a malformed token. The
   reader does not check the token's syntax (RFC 6750's `b64token`); a malformed one is a wrong
   one. `Challenge::basic(realm)` makes a
   browser show its own sign-in prompt. A key in a header of the app's own
   (`X-Api-Key`) has no scheme to name, so send it as a bearer token; an API whose clients
   already send that header takes the key as a bearer token too and challenges `Bearer`. Another
   scheme is a `const` of the app's (`const NEGOTIATE: Challenge = Challenge::new("Negotiate");`),
   so one that is not a token does not compile (called elsewhere, `new` checks it as it runs);
   a parameter's value is always sent quoted and in ASCII, and is checked when the challenge is
   made, so a test that sends a refused request finds a mistake in it; a realm from configuration
   goes into a `Challenge` the app builds once at startup, keeps in its state and clones for each
   refusal, so a bad one stops the app from starting. `Refused::sign_in`'s 401
   to a data client has no challenge: a session cookie has no HTTP authentication scheme. A lookup
   that also takes a token should refuse a request that sent a wrong one with `unauthorized`.
8. A check that depends on the record (only the author may edit a draft) stays in the handler,
   which loads the record, and refuses as a lookup does: `Err(Refused::forbidden())?`. That is
   answered as an extractor's refusal (the error page at 403, the layout's reads drawn as for a
   404, a 429's `Retry-After` kept), where `Error::status(StatusCode::FORBIDDEN)` is a failure that
   may be the app's own (a service that is down, answered with a 4xx), so its error page starts no
   layout read. Where a 403 would tell someone that a private record exists, answer it and a missing
   one alike, with `Refused::not_found()`.
9. Test it the way a user meets it: a router test that sends each route signed out and signed
   in without the permission.

A caller can depend on the address: a member of the team in `/t/{team}`, on every page of the
team. `Params::<url::Team>::of(parts)` reads the parameters of `Team`'s path, typed, from a request
for `Team` or for any route whose path starts with it:

```rust
use corten::{http::request::Parts, prelude::*, security::cookie};

#[derive(Clone, Hash)]
struct Viewer { name: String }

impl<S: Sync> Identify<S> for Viewer {
    async fn identify(parts: &Parts, _state: &S) -> Result<Self, Refused> {
        match cookie::get(&parts.headers, "session") {
            Some(name) => Ok(Viewer { name: name.to_string() }),
            None => Err(Refused::sign_in(&open::SignIn)),
        }
    }
}

/// Someone in the team the address names.
#[derive(Clone, Hash)]
struct Member { team: String, viewer: Viewer }

impl<S: Sync> Identify<S> for Member {
    async fn identify(parts: &Parts, state: &S) -> Result<Self, Refused> {
        let Params(at) = Params::<url::Team<'_>>::of(parts)?;
        let Caller(viewer) = Caller::<Viewer>::find(parts, state).await?;
        // One question, so a private team and one that does not exist are one answer.
        if is_member(&at.team, &viewer).await {
            Ok(Member { team: at.team, viewer })
        } else {
            Err(Refused::not_found())
        }
    }
}

// A real app asks its store for a membership with this team and this viewer.
async fn is_member(team: &str, viewer: &Viewer) -> bool {
    (team, viewer.name.as_str()) == ("red", "ada")
}

// Every route of a team, those added later too, is for its members only.
#[corten::routes(caller = Member)]
mod url {
    #[route("/t/{team}", get = team)]
    pub struct Team<'a> { pub team: &'a str }

    #[route("/t/{team}/board/{id}", get = board)]
    pub struct Board<'a> { pub team: &'a str, pub id: u32 }
}

// Not for members only, so a module of its own.
#[corten::routes(area = SignIn)]
mod open {
    #[route("/sign-in", get = sign_in)]
    pub struct SignIn;
}

async fn team(Caller(member): Caller<Member>, _: Params<url::Team<'_>>) -> String {
    format!("{}, seen by {}", member.team, member.viewer.name)
}

async fn board(Caller(member): Caller<Member>, at: Params<url::Board<'_>>) -> corten::Result<String> {
    // Is there such a board in this team? The caller says nothing of it, so the handler asks.
    if at.id != 7 {
        return Err(corten::Error::not_found());
    }
    Ok(format!("board {} of {}", at.id, member.team))
}

async fn sign_in() -> &'static str {
    "Sign in"
}
# let _ = App::new(url::router()).area(open::area).router();
```

| Asked by `ada`, a member of `red` | Answer |
|---|---|
| `/t/red`, `/t/red/board/7` | the page |
| `/t/blue`, a team that exists and is not hers | 404 |
| `/t/nowhere`, no team | the same 404 |
| `/t/red/board/8`, no such board in her team | 404, from the handler |

1. Someone signed out is sent to sign in for all of these, whether the team exists or not, since
   the viewer is found first. The answers of a private and a missing team are the same to the
   header; how long the store takes is the app's to keep alike, which one query does.
2. The route matched must start with `R`'s path, whole segments with the same parameter names:
   `/t/{team}/board/{id}` is under `/t/{team}`, and `/team/{team}` and `/t/{slug}` are not. On a
   route that is not under it, the caller is the app's mistake: a 500 with the reason in the log,
   for `Option<Caller<Member>>` too. So it is, on every route, for an `R` with a query field that a
   request must send (only the path is read, so give `R` none, or optional ones), and on a request
   whose `Signal` an extractor or a middleware took out. A test that sends each route once finds it.
3. A value that does not parse as its parameter's type (`/orgs/seven` for a `u32`) is
   `Refused::not_found()`: it names no record.
4. Read the address this way and not from `parts.uri`, which a middleware may have changed. The
   caller is found once for a request's own address. An MCP tool made from a route
   (`from_route`) finds the route's caller for the team its call names, whatever caller the
   endpoint found; the tools of an endpoint at `/mcp` take a caller that needs no address.
5. The caller answers for the team and nothing below it. A handler that loads a board asks for it
   by its team and its id, so that `/t/red/board/7` never shows another team's board 7.
6. The error page's `Option<Caller<Member>>` is the member the handler or a middleware found, and
   `None` when neither looked.
7. A page whose layout shows the team takes `Caller<Member>` in its handler, and `Member` holds the
   team: a navigation keeps the layout that is on the page unless the handler's caller differs, so
   if only the layout read the caller, going to another team would leave the old one in the header.
8. Where every page of a team has one caller, its routes are a module with `caller = Member`, as here.
   Where some have another (settings for the owners alone), each caller's routes are a module of
   their own, and the modules are one area at the plain path before the parameter (`/t`), since an
   area's prefix takes no parameters: [Pages for members of a team](../start/members.md) is that app.

[examples/auction-room](../../examples/auction-room) refuses each way: its `Identify` sends someone
signed out to sign in, answers `Refused::unavailable` when its SQLite store cannot answer, and
refuses with `Refused::forbidden` a signed-in bidder at the house's desk and the house where buyers
bid (each area's caller type); its bid limit, the buyers' area's middleware, reads the same
`Caller` and refuses with `Refused::too_many`, as its sign-in limit does for an address with many
refused sign-ins.

A page and the form that posts back to it share one URL (`get = show, post = save`), and each
method names its handler, so who may read and who may write are each handler's arguments:
`show` takes `Option<Caller<Viewer>>`, `save` takes `Caller<Viewer>`.

## Areas

A part of the app with something of its own (an admin area, an account, seller tools) is an
area: its routes under one prefix, a stylesheet only its pages load
([styles](styles.md#areas)) if it needs one, and the caller every route there needs. Its routes
are a module of their own, `#[corten::routes(area = Admin)]`, where `Admin` is the route at
the prefix, mounted with the module's `area` function (`area(area, state)` with
`state = Db`). `caller = Staff` holds every handler in the module to taking
`Caller<Staff>`:

```rust
use corten::{http::request::Parts, prelude::*};

/// Someone on the staff: anyone else is refused (403).
#[derive(Clone, Hash)]
struct Staff;

impl<S: Sync> Identify<S> for Staff {
    async fn identify(_parts: &Parts, _state: &S) -> Result<Self, Refused> {
        // A real app reads the session and checks the role.
        Err(Refused::forbidden())
    }
}

#[corten::routes(area = Admin, caller = Staff)]
mod admin {
    #[route("/admin", get = dashboard)]
    pub struct Admin;

    #[route("/admin/users/{id}", get = user)]
    pub struct User<'a> { pub id: &'a str }
}

async fn dashboard(req: Req, _: Caller<Staff>) -> HtmlResult {
    req.page(html! { <Layout req={&req} title="Admin"><h1>"Admin"</h1></Layout> })
}

async fn user(req: Req, _: Caller<Staff>, Params(user): Params<admin::User<'_>>) -> HtmlResult {
    req.page(html! { <Layout req={&req} title="User"><h1>{user.id}</h1></Layout> })
}

#[component]
fn Layout(req: &Req, title: &str, children: impl Render) -> impl Document {
    html! { <html lang={req.lang()}><head><title>{title}</title><Corten /></head><body><main>{children}</main></body></html> }
}

fn app(pages: Routes) -> App {
    App::new(pages).area(admin::area)
}
# let _ = app(Routes::new()).router();
```

1. A route added to the module later without `Caller<Staff>` does not compile, and the error
   is at the handler's name in `#[route(..)]`. A handler cannot forget who may use it.
2. A route without a handler, two routes with one path, and a route outside the prefix
   (`/admn/users` in the `/admin` area) do not compile, so a link from an area's page cannot
   reach a route nobody serves. Neither does a prefix that is not a plain path (`/admin/{id}`).
   An area with no page at its prefix (`/docs/{page}` and nothing at `/docs`) gives the prefix
   route no handler, `#[route("/docs")] pub struct Docs;`: it is then only the prefix (a
   `corten::Prefix`), not a link, so `Docs.href()` does not compile and the app's 404 answers
   `/docs`.
3. Who passes is the app's model: `Staff::identify` reads the session and refuses with
   `Refused::sign_in` (no one signed in) or `Refused::forbidden` (not staff). Stricter parts
   are stricter types: `caller = Billing` on a `/admin/billing` area of its own.
4. A route in an area that another caller may use (an order's review form under
   `/account/purchases`, which needs another permission than the orders do) is in a module of
   its own in the same area, with that caller: `#[corten::routes(area = super::orders::Purchases,
   caller = Reviewer)]`. The app passes both modules to one area,
   `.area(|area| reviews::area(orders::area(area)))`, and each module's handlers are held to its
   caller. The area's stylesheet, deadline and prefix check apply to both. A module may hold a
   single route. The checks across modules are the app's at build rather than the module's:
   a route outside the prefix is a compile error at the `.area(..)` call, and two modules
   serving one path and method, or the same area given in two `.area(..)` calls, stop the app
   at startup.
5. An area a library ships is a function the app passes on,
   `.area(shop_admin::area)`. `Area::route::<R>(get(h))` adds a route by hand; Corten's `get`
   checks the handler as a routes module does, and `R`'s path must have the shape
   `#[derive(Route)]` writes (plain text, and parameters that are whole segments or followed by
   text in theirs, `/feeds/{name}.atom`), or the app does not compile. A route that says
   `patches` in its routes module takes only a `get` handler that returns `HtmlResult<Patches>`
   there too (with no `get`, or another, it does not compile). Both checks are made when the
   code that mounts the route is compiled: `cargo build`, and `cargo test` when a test or the
   library reaches it, but not `cargo check`, nor `cargo test` when only a binary's `main`
   mounts it ([design Limit 11](../design.md#limit-caller-types)).
6. Areas nest (`/admin` and `/admin/billing`, each with its own routes and stylesheet).

How the common cases look:

| The app | How |
|---|---|
| A signed-in area (account, dashboard) | `#[corten::routes(area = Account, caller = Viewer)]`, whose `identify` sends anyone else to sign in |
| A role's area, stricter inside | an area with `caller = Staff` and one on `/admin/billing` with `caller = Billing` |
| A page in an area that another permission opens (`/account/purchases/{id}/review`) | a second module in the area with its own caller, `.area(\|area\| reviews::area(orders::area(area)))` |
| Anyone reads, signed-in users write (reviews, a price alert posted back to its page) | the `get` handler takes `Option<Caller<Viewer>>`, the `post` handler `Caller<Viewer>` |
| Private everywhere (an internal tool) | `caller = Staff` on the app's routes module, and the sign-in route (and any webhook) in a module without it |
| A team's or tenant's pages (`/t/{team}/..`) | `caller = Member` on their routes module, whose `identify` reads `{team}` with `Params::of` ([above](#who-is-asking)); with a stricter caller for some, two modules of one area at `/t` ([a whole app](../start/members.md)) |
| An API only some callers may use | handlers that take `Caller<Partner>` and return `JsonResult<T>` |
| Only the author edits, members see their organization's records at an address that does not name it | the handler, which loads the record |
| A payment provider's scripts and frames, or style attributes in rich text, on some pages | an area with `.policy(..)` ([below](#a-policy-for-part-of-the-app)) |

### A policy for part of the app

What only some pages need is allowed on those pages only: an area adds to the app's policy for
the pages at its prefix and under it. A payment page that embeds a provider's fields, for example,
or the pages that show rich text with `style` attributes written in it (a size drawn from data needs
no policy: it is a [custom property](styles.md#values-from-data)):

```rust,ignore
App::new(url::router())
    .area(|area| payments::url::area(area).policy(|p| {
        p.script_src("https://js.stripe.com").frame_src("https://js.stripe.com").connect_src("https://api.stripe.com")
    }))
    .area(|area| help::url::area(area).policy(|p| p.allow_style_attributes()))
```

A source is one token of visible ASCII: an empty one, or one with a space, `;`, `,` or a byte
outside visible ASCII, stops the app at startup with a message naming it. Write an internationalized host in punycode,
`https://xn--bcher-kva.example` for `bücher.example`.

An area only adds (the closure gets `Sources`, which has no way to remove one), so no page allows
less than the app; nested areas add up, outermost first. The referrer policy below is the one
setting that goes the other way: an area can only make it send less. Each area's header is built once at
startup, and a request looks up its area by path only when some area sets a policy. A document
keeps the policy it loaded with, so a client navigation into or out of such an area loads the page
in full (the page's shell key includes the area's policy); a patch is applied under the policy of
the page it lands on. A `data-patch` form on a page in such an area whose route, elsewhere,
answers with a whole page (not a patch) gets that page under the other policy, so the runtime
loads the current page again rather than swap it in: answer such a form with a patch or a redirect.
An area that adds only sources the app already has keeps the app's policy and shell key. A policy for a single route is an area of one page. An `App::api` keeps its
own `default-src 'none'`.

No site may show a page in a frame (`frame-ancestors 'none'`, and `X-Frame-Options: DENY` for
browsers that do not read it), so another site cannot lay its own page over one of the app's to
steer a click. An unstaged route's answer is sent with neither unless its handler sets one: it
is data, not a page, and runs no script ([A route outside the stages](#a-route-outside-the-stages)).
A widget other sites embed (an item's card, a chart) is an area whose policy names them,
`p.frame_ancestors("https://partner.example")`, and every other page keeps the denial; the card
market's `/embed` area takes them from `EMBED_ORIGINS`. A source is a host or a scheme, or
`'self'` for the app's own pages; `*` or a bare scheme (`https:`) lets any site frame them. On
a staged route the policy decides `X-Frame-Options`, whatever a handler, middleware or relayed
upstream sets: pages another origin may frame are sent none (it cannot name one) and pages only
the app may frame `SAMEORIGIN`. Who may frame a page stays enforced where the app's CSP is not: a
relayed answer that brings its own CSP, and under `Policy::report_only` a page another origin may
frame, are also sent an enforced `Content-Security-Policy` of their `frame-ancestors` alone.
This split is intentional: pages keep the fallback for browsers that only read `X-Frame-Options`.
Staged API answers and early staged host refusals (such as `421`) are not Corten pages and omit
that extra header when Corten's `frame-ancestors 'none'` is enforced. With `Policy::report_only`,
they keep `X-Frame-Options: DENY`; an API relay with an enforced CSP of its own also gets an
enforced `frame-ancestors 'none'` beside that policy. A legacy browser can therefore frame an
HTML answer from an API under the default policy if it does not enforce `frame-ancestors`
([design Choice 81](../design.md#choice-api-security-headers)).
Frame read-only pages: a
parent on another site gets none of the app's `SameSite` cookies (Corten's cookie helper makes them
`Lax`), so the page is drawn signed out there, but a parent on the same site (`blog.example.com`
framing `app.example.com`) gets them, so the page is signed in and a write from it carries the
session while the parent can lay its page over the button. A link meant to leave the frame (to a
page that may not be framed) opens in the parent's tab: `<base target="_top">` in the framed page's
head, with `data-no-prefetch` around its links, since a hover's prefetch would fetch a page the
frame never shows.

To read a part of the page again from a script, use a hidden GET `data-patch` form with
`requestSubmit()`, or render `ReadAgain::from` for a server-chosen delay
([example](scripts.md#reading-a-part-again)). `patch(html, signal?)` takes `TrustedHTML`, not
the text read from a fetched response; it does not pass a script's input through the runtime's policy.

Every page requires [Trusted Types](https://developer.mozilla.org/en-US/docs/Web/API/Trusted_Types_API)
(`require-trusted-types-for 'script'`), so the browser holds scripts to [Rule 1](../design.md#rule-html-macro):
markup reaches the page from a string (`innerHTML`, `insertAdjacentHTML`, `DOMParser`, the
runtime's `patch`) only through a policy, and the only one a page may make is the runtime's
(`trusted-types corten`), which takes nothing but the server's answers to the runtime's own
requests, from the page's own origin: a `data-patch` form, `ReadAgain` or `<corten-live>` a
script points at another origin gets nothing drawn, nor does a `Response` a script made (it has no
URL) or an event it dispatched. That catches a script's mistake; it is not a guard against a script
that sets out to forge what the runtime reads (a replaced `fetch` or `EventSource`, a `Response`
given a URL), which can feed any policy on the page. A script that builds markup from a string, the app's or one an area allows, gets a
`TypeError`. A third-party script that makes a policy of its own (a payment SDK, a sanitizer)
needs its name allowed, on its area's pages: `p.trusted_types_policy("payments-sdk")`, with the
name its provider documents (or the one its console error names). A script loaded from another
host needs no policy of its own: on a page whose `script_src` names one, a script sets a
`<script>`'s `src` the usual way (`script.src = "https://js.stripe.com/.."`), and so do the scripts
it loads (an SDK loading its parts), through a `default` policy `<Corten />` makes there, in an
inline script allowed by its hash, before any script after it runs. Set a `src` from a script
after `<Corten />` (a handler module, or a `<script src>` in the body); a `<script src>` tag
written in the markup needs no policy wherever it stands, but one that runs before `<Corten />`
and sets a `src` itself gets a `TypeError`, and one there that makes `default` itself takes the
policy's place (the console says so). That policy passes an http or https URL on
another origin, which `script-src` then holds to the sources listed (so a broad one,
`https://*.example.com`, lets in what it names), and nothing else: a URL on the page's own origin,
markup and script text from a string are still refused. A source that is a keyword or a scheme
alone (`'wasm-unsafe-eval'`, `https:`) names no host and makes no policy, and neither does a page
whose `script_src` has `'strict-dynamic'`, under which the browser ignores the hosts listed. One that writes strings with no policy runs once the app's own script
creates a `default` policy for it (`trustedTypes.createPolicy("default", ..)`, which then sees
every such string on the page and decides what passes) and the area allows
`trusted_types_policy("default")`; `<Corten />` then makes none, so the app's passes script URLs
too. A name is letters, digits and `-#=_/@.%`, and not `corten`;
like a source, it gives the area's pages their own shell key. The service worker is served under
the pages' policy too, and loads `Pwa::import_script`s through a policy of its own, under the
policy of its path, `/service-worker.js` (the app's, unless an area is mounted at `/`). A script it imports that calls `importScripts` itself (a library
that loads its parts) is refused: list each part as an `import_script`, or have the first one
create a `default` policy and allow `"default"`.

A form's handler that redirects to another origin (a hosted checkout, a sibling app, a return
address the app does not serve) needs that origin in `form-action`: Chromium and WebKit hold the
redirects a submission follows to the form's page's policy, and stop one it does not allow there,
on the form's page, with only a console error. A test that runs the request in process sees the
303 either way, so a debug build checks for the browser. It answers as a 500 that names the
origin and `Policy::form_action` (the error page's detail in every debug build, and logged; outside
`corten dev` it is printed to stderr too):

1. a `POST` whose body a form can send (none, `application/x-www-form-urlencoded`,
   `multipart/form-data` or `text/plain`), plain or `data-patch` (the same form without
   JavaScript is stopped),
2. from one of the app's pages: `Sec-Fetch-Site: same-origin` with an `Origin`, an `Origin` on
   the [requested host](#host-names) when `Sec-Fetch-Site` is absent, or neither header, as a
   test or a client that is not a browser sends,
3. whose redirect (any a handler answers: `req.redirect`, a `Location` set by hand, a sign-in
   redirect, or a `data-patch` answer's `corten-location`) goes to an origin that is not the
   page's own (its `Origin`, else its host; for a request that names neither, the app's
   `Policy::host` names) and that the page's `form-action` does not allow.

The page is the one the `Referer` names, so a test that sends it is held to that page's policy.
Without one, or with a `Referer` of `/` (what every page sends under a referrer policy that
sends only the origin, one a page sets itself included), it may be any of the app's pages, and
the redirect passes if any of the app's policies allows it.

Not checked: another method (no form sends it), a script's own `fetch` (held to `connect-src`),
a post from another site's page, a browser's post that does not say its page's origin
(`Origin: null`), a `Relay` answer, an app under `Policy::report_only` (the browser reports the
redirect and follows it), and a release build, which sends the redirect as written and does no
work for the check. The browser holds every redirect the submission follows to the form's
page's `form-action`, not only the write's own: a write that redirects to `/`, where a
signed-out `Caller` is sent to sign in on another origin, is stopped too. A later redirect
answers a `GET` the server cannot tell from a link, so it is not checked; allow those origins
as well. A form on a relayed page posting to one of the app's routes is held to the app's policy
at the page's path, not to the CSP the relayed page came with, which the app does not see: allow
the origin there too, or relay the write.

Every page is sent with `Cross-Origin-Opener-Policy: same-origin`, so a window another site
opened, or one this page opens on another site, cannot reach it. Two things loosen it, for the
whole app on `Policy` or, better, for the pages that need it on their area's `Sources`:
`allow_popups()` (`same-origin-allow-popups`: a popup this page opens keeps `window.opener`, for a
sign-in or payment flow that reports back from it) and `allow_cross_origin_opener()`
(`unsafe-none`, the browser's default, for an embed whose sign-in popup on the provider's origin
talks back to the page, such as Stripe's Connect embedded components, which both stricter values
break). `unsafe-none` gives up the page's isolation from other sites' windows (one that opened
it can navigate it and see when it closes, which cross-site leak attacks use), so keep it to the
pages that embed such a thing. An area only loosens it, and like a CSP source it gives its pages
their own shell key:

```rust,ignore
// With the script, frame, connect and image sources the provider's guide lists for its embed.
.area(|area| settings::url::area(area).policy(|p| p.script_src("https://connect-js.stripe.com").allow_cross_origin_opener()))
```

Page routes send `Referrer-Policy: strict-origin-when-cross-origin` by default: other sites get
only the origin, not the full address. Staged API answers and early staged host refusals omit the
header at that default because browsers that follow the spec use the same policy without it.
A page whose address carries a secret (an OAuth consent's `?token=`, a password reset,
an invitation, a magic link) should not send it even to the app's own logs with the stylesheet and
font requests it makes, so its area makes the policy stricter with `referrer(Referrer::StrictOrigin)`
(the origin only, to everyone), `Referrer::SameOrigin` (nothing to other sites) or
`Referrer::NoReferrer` (nothing at all); `Policy::referrer` does it for the whole app. There is no
looser value, so nothing sends more than the default; nested areas, the app and the area each send
the least any of them allows, and like a CSP source a changed policy gives the area's pages their
own shell key. An `App::api` under the area sends its stricter policy too. An answer that brings a
policy of its own (a relayed service's redirect, a handler's response) sends the least of its and
the area's, read as the browser reads it (every line, the last token it knows): `no-referrer` is
kept, `origin` becomes `strict-origin`, and `unsafe-url` gives the area's. A handler's own policy
counts only when the browser loads its page in full: a page reached by a link the runtime follows
is drawn into the document already open, which keeps the policy it was loaded with. A link into an
area with another policy loads in full, for its other shell key. A `<meta name="referrer">`
in the page applies only from where the parser reaches it, after the layout's own requests. So use
the area:

```rust,ignore
use corten::security::Referrer;
.area(|area| consent::url::area(area).policy(|p| p.referrer(Referrer::NoReferrer)))
```

Every full document (a first load, a reload, the page a write redirects to, an error page) is sent
with a `Permissions-Policy` that denies the powerful features no page uses unless the app says so:
the camera, the microphone, the screen's recording, the user's location, the motion sensors,
installed fonts, idle detection, window placement, payment and devices (USB, serial, HID,
Bluetooth, MIDI). A script the policy allows (an analytics tag, a payment SDK) then cannot ask the
user for one under the app's name, or read the motion sensors, which ask no one, and no frame in
the page can be given one. A page that uses one allows it, for its area or the whole app
(`Policy::allow_feature`), and is then back to the browser's default for it: this origin, and a
frame the app's markup gives it with `allow`. A payment provider's button that runs the Payment
Request API in its frame needs `Feature::Payment` on the checkout's area and `allow="payment"` on
its `<iframe>` (or what its guide lists):

```rust,ignore
use corten::security::Feature;
.area(|area| checkout::url::area(area).policy(|p| p.allow_feature(Feature::Payment)))
.area(|area| stores::url::area(area).policy(|p| p.allow_feature(Feature::Geolocation)))
```

Like a source, a feature an area allows gives its pages their own shell key. Chromium on Linux,
which has no Web Bluetooth, logs one console warning a page load, "Unrecognized feature:
'bluetooth'", and applies the rest; it is kept for the systems that have it. Only Chromium-based
browsers read the header today; in Firefox and WebKit (Safari) these features are the browser's
to grant, as before. Only a document is sent it, an HTML or XML answer (XHTML, SVG, `text/xml`, any `+xml`
type, which may run an XHTML `<script>`; Chromium shows a feed as text) other than one the runtime draws into the page it has: a
page, an error page, an HTML file the app serves. A navigation's or a patch's page (`corten-page`,
`corten-patch`), JSON, scripts and stylesheets are not, since the browser reads it only from the
document it loads (16 features: 250 bytes with the header's name, on HTTP/1.1, before any header
compression). It is decided by the answer and the request's mode together, so an HTML file a navigation fetched,
which the browser may later load from its cache as the page, has it, and so does a `corten-page`
or `corten-patch` answer that a browser's own request got. A relayed page keeps the one
its upstream sent, as it keeps its CSP; one that brought none gets Corten's. A line the app's
middleware or a handler sets goes after Corten's, and the browser reads the lines as one list in which a
feature's last entry counts, so the middleware denies more than `Feature` names
(`fullscreen=()`); one that names a feature Corten denies (`camera=(self)`) allows it there, so
allow a feature with `allow_feature` instead. The browser holds a document to the line it was loaded
with. So a line that only some pages send does not count for one the runtime draws after a followed
link or a form's redirect, and one it was loaded with still counts for the pages drawn next: mark the
links to such pages and the links on them `data-reload`, and do not rely on the line after a form's
redirect. A line must be valid structured-field syntax
(`feature=()` or `feature=(self "https://a.example")`): Chromium drops the whole header when one
line does not parse (the old `Feature-Policy` form `fullscreen 'none'`, say), every denial with
it, and logs "Parse of permissions policy failed".

An app upgrading to this default that embeds a provider's frame or script using one of these (a
wallet button's Payment Request, a map's location, a support widget's camera) loses it in Chromium,
with a console error naming the feature, until its area allows it. `report_only` does not cover the
header: Chromium's `Permissions-Policy-Report-Only` logs nothing to the console (Chromium 156)
and reports only to a reporting endpoint, which `Policy::report_to` (below) does not name for it,
so try the change on a staging copy in Chromium and look for that error.

### Reports of what a policy blocks

`Policy::report_to(&url::CspReports)` gives the browser somewhere to send a report of each thing a
page's CSP blocks, or under `report_only` would block: a third-party script writing markup from
a string (which Trusted Types refuses), a fetch to an origin `connect_src` does not list, an
inline script without the nonce. Without it a blocked script is seen only in the visitor's console,
so an app learns of it from a user, and a policy tried with `report_only` on a live site tells the
app nothing. With it, every page's CSP, its areas' too, ends `report-to csp`, and a full document
is sent `Reporting-Endpoints: csp="/csp-reports"` (a navigation's and a patch's answers are not:
the page keeps the endpoints it loaded with). The route is the app's own, and its handler takes
`security::Violations` (feature `json`):

```rust,ignore
use corten::security::{Policy, Violations};

#[route("/csp-reports", post = csp_reports)]
pub struct CspReports;

async fn csp_reports(Violations(found): Violations) -> StatusCode {
    // A few lines a post: one post may hold 100, and anyone can send them.
    for v in found.iter().take(4) {
        // The page without its query, which may hold a secret (a reset token).
        let page = v.document_url.split(['?', '#']).next();
        let (directive, blocked) = (&v.directive, &v.blocked_url);
        tracing::warn!(?directive, ?blocked, ?page, report_only = v.report_only, "a policy blocked something");
    }
    // 202 when the body held only reports of other types: still a success, so it is not sent again.
    if found.is_empty() { StatusCode::ACCEPTED } else { StatusCode::NO_CONTENT }
}

App::new(url::router()).policy(Policy::new().report_to(&url::CspReports))
```

Browsers do not send one shape: Firefox (157) posts a batch in the Reporting API's format
(`application/reports+json`, a list), about a minute after the first violation, and WebKit (27.2)
posts each report as it happens, alone, as `application/csp-report`; an app that read the body
as `Json<Vec<_>>` would answer every one of Safari's 415 and never see it. `Violations` reads
both, leaves out reports of other types, and gives each violation's page, directive, what was
blocked, whether the policy only reported it, the script, line and column when the browser says,
and the start of what was blocked (`sample`, which may hold the visitor's data). A list gives
at most its first 100 violations. A body of another type is answered 415, one that does not read
400, and one whose length is over 256 KiB 413. The page's URL (`document_url`) keeps its query,
which on a password reset or an invitation holds a secret, so a log that is kept should drop it.
Chromium (156,
Playwright's build) queued its reports for a local endpoint (`http://localhost`, and `https`
with a certificate it was told to accept) and sent none in testing, so the smoke checks delivery
in Firefox and WebKit. Anyone can post to the route, so a report is a hint,
not a fact: log it as debug text (`?field`, which escapes a line break), count it, and never
put its URLs in a page unescaped or trust them. One post can hold 100 violations, so a busy app
counts them, or puts the route under a rate limit, rather than log each. The route must have a
`post` handler, in a module that requires no caller (a browser posts a report without the
visitor's session): any other route passed to `report_to` does not compile. What is not seen
at compile time is a handler that takes a `Caller` itself, or middleware that refuses a request
without a session: either compiles, and every report is refused, so the handler takes no
`Caller` and the route sits outside such middleware. A collector
elsewhere is an `https://` URL instead (`Policy::report_to(&Uri::from_static("https://csp.example.com/r"))`),
which must accept a cross-origin post of either type, and answer the CORS preflight that
`application/reports+json` brings. Browsers send reports only to a secure origin,
`https:` or `localhost`, from a page whose own origin is secure; startup panics on an `http:`
URL to another host, which a browser would drop without a word. `card-market` logs its reports,
and its smoke checks that Firefox and WebKit deliver one, and that it is read, for a script that
writes markup from a string.

The old `report-uri` directive is not written: the current release of each engine reads
`report-to` (Firefox and WebKit were seen sending to it), and a browser that reads `report-to`
ignores `report-uri`, so an older release still in use (an older Safari or Firefox) sends
nothing. `Violations` still reads that older shape (`{"csp-report": {..}}`), which a collector
may forward. The endpoint is named
for the CSP only; `Permissions-Policy` violations are not reported to it. A trial of one
directive (the enforced policy plus a report-only one carrying the change) is not built in:
reports from the enforced policy already show what a change would have to allow, and
`report_only` tries the whole policy on a staging copy or a live site.

## Error pages

Every way a request can fail is a `Failure`, given to the app's error page for a browser
(`App::error_page`), sent with `failure.status()` and `X-Robots-Tag: noindex`:

| `Failure` | When | Status |
|---|---|---|
| `NotFound` | no route has the URL, the handler returned a 404, or `Refused::not_found()` | 404 |
| `WrongMethod` | the route has the URL but not the method, which the app implements elsewhere (`Allow` is kept) | 405 |
| `UnknownMethod` | the route has the URL and no route in the app has the method (no `Allow`), and the router's 501 still has an ended body of known zero size; an otherwise empty 501 from a handler or middleware is `Failed`; unencoded plain text held in memory is `Rejected` and other bodies are kept as written | 501 |
| `CrossSite` | a write another site sent, refused before anything else ran | 403 |
| `Refused { status }` | a `Caller` refused, with nowhere to sign in | 401, 403, 429 |
| `Unidentified { detail }` | who is asking could not be looked up (`Refused::unavailable`), unlike a handler's own 503 | 503 |
| `Rejected { status, detail }` | the path, the query or the body did not parse | 400, 415, 422 |
| `Failed { status, detail }` | the handler returned an `Error`, or the deadline passed while it waited for the client to send the body | 500, or its status; 408 for the body |
| `Panicked { detail }` | the handler panicked | 500 |
| `TimedOut` | the handler ran past its deadline (`App::deadline`, or its area's or API's), not waiting for the body | 503 |
| `Offline` | the PWA's offline page | 200, so the worker keeps it; its own failure's where the page cannot be drawn |

With the service worker in control of the page, a link the runtime follows offline shows the offline
page, except under a `network_only` path. A link to a [`Public`](#caching) page shows the browser's
cached copy instead while the browser may still use it, its `stale_while_revalidate` time included.
After a write the runtime sent in that tab, such a link shows the offline page, not a copy from before
the write. The runtime does not know of a write from another tab, a script's own `fetch` or a form the
browser sent itself.

The service worker asks for the offline page without cookies or HTTP credentials, since it shows
the one copy to everyone who uses the browser: a language or theme a cookie holds is not in it. On
the error page drawn for `Offline`, a `Caller` lookup finds no one, in the page and its layout,
whoever a middleware found before, and no layout read is drawn. One that must have a caller cannot
be drawn there: after a refusal the worker is installed without an offline page. After one with
`429`, or a lookup that failed (`503`), it is not installed, on any load until that is mended, and
an earlier worker that is active stays. Take `Option<Caller<..>>`. The request still passes the
app's middleware, and what one provides with `Signal::provide` is drawn, as is a `ClientIp`
(behind a proxy too), so do not draw a visitor's name or address from either on that page. A route of
your own at the page's path is drawn as any page is. Behind a login proxy, or a bot check
that answers a request without cookies with a `403`, let the page's path through: where a request
without credentials gets a redirect or a `4xx` other than `429`, or the server takes no connection
without a client certificate, or the network fails the new connection the request needs while the
page's own still answers, the worker is installed with no offline page, and offline the browser
shows its own error until the next deploy's worker asks again. Chromium offers a client certificate
it has even here, so do not draw on that page who holds one.

When a handler or middleware sends its own nonempty error body, a browser gets the error page
for `Content-Type: text/plain` held in memory, regardless of case or parameters. The error filter
leaves a streaming body, a body with `Content-Encoding` or `Transfer-Encoding`, or a different media
type such as `text/plain-example` alone. A body wrapped from an external HTTP body with `Body::new`
or made with `Body::from_stream` counts as a stream; the filter does not collect it for detail.
Corten uses the detail only when it can read it as UTF-8
(the default for Corten's error text) or explicitly declared US-ASCII, up to 16 KiB. An unsupported
charset, repeated `Content-Type` fields, malformed parameters, or invalid bytes give the same error
without a detail. The browser only gets
the detail in dev mode, and a JSON client does not get a 5xx detail in production. When the error
filter replaces a body, it drops the original transfer coding and trailer declaration, the fields
that describe the old body (`Content-Encoding`, `Content-Disposition`, `Content-Language` and
`Content-Location`), and digests and validators (`Content-Digest`, `Repr-Digest`,
`ETag`, and `Last-Modified`). A `HEAD` has no body and carries the replacement `GET` length, not
the original `Content-Length`. On a 416, it keeps `Content-Range`, which describes the requested
representation, not the error body; on any other status it drops it. A streaming body can still send trailers after zero data bytes, so
the error filter does not treat a zero byte count alone as an empty body.

A method is one the app implements when some route in it has a handler for that method, or
when it is `GET`, `HEAD` (which every server implements, RFC 9110 9.1) or `OPTIONS` (whose
caller asks what a resource allows, which the 405's `Allow` tells it). A route that takes every
method (`any = relay`) makes every method one the app implements, since the server behind it
may. At a URL a route has, a method the app implements and the route does not is a 405 with the
route's `Allow` (RFC 9110 15.5.6). Only that router response supplies the header: a host refusal
or a middleware's own answer does not inherit it, even if the middleware also answers 405.
Any other method (`PROPFIND`, `QUERY`, `PUT` in an app that routes
none, or `get`, since a method's name is case-sensitive) is a 501 with no `Allow` (9.1), since
no resource here supports it and the route's `Allow` is not the answer. The path is matched first: an unknown URL is a 404 whatever its
method, as it is for a method the app does implement. Only a request that reaches a route's
405 checks the method again, so a request a route answers costs no more (within 3 instructions
of Corten's own code when measured, [design Choice 25](../design.md#choice-axum-router), Stands on). Such a 501 is a
refusal of a method the app does not implement, not a failure: Corten does not log it as an
error. Scanners send `PROPFIND`, `TRACE` and made-up methods to any site, so these raise a
proxy's or a CDN's 5xx rate, and a client that retries every 5xx by default (Polly's
`HandleTransientHttpError`, .NET's standard resilience handler) retries them unless told not
to. CloudFront's stock `5xxErrorRate` and Cloudflare's error-rate notifications cannot tell them
apart, since neither filters by method (Cloudflare's Monitors may; the deploy guide says what to
check); an alert built from access logs leaves out `status = 501 AND method not in the app's served methods` (the methods
its routes name, with `GET`, `HEAD` and `OPTIONS`), which hides neither a handler's `501` to
a method it serves nor any other 5xx. An app with an `any` route without `unchecked_origin` answers no
such `501` and leaves nothing out ([Deploying](deploy.md#monitoring)).

Without `App::error_page`, a browser's failure is Corten's plain document: no stylesheet of the app's, no
navigation. That is right for an API or a first sketch; an app with a layout sets one so a failure
is drawn in it. In a debug build (`corten dev`, a router test), an app that has a stylesheet (its
components', an area's, or a `.css` file among its static files) and no error page is told so once,
at startup.

The error page keeps the headers the failed response had (a request id, `Retry-After`,
`WWW-Authenticate`, `Server-Timing`, `Allow`), so what a handler or a middleware said about a
failure still reaches the client. The ones that described the old body (`Content-*`, `ETag`,
`Last-Modified`) and `Cache-Control` are the error page's own. Every `Set-Cookie` of both goes out,
the page's last, so where both set the same cookie a browser keeps the page's. Any other header the
error page sets wins, except where the failure names `private` or `no-store`: in its
`Cache-Control` or a [CDN caching
header](#caching), on any line and however a cache could find it (`private="set-cookie"`, and a
`private` beside `public`, included). Whoever wrote that said no shared cache may keep the failure,
so the error page goes out `private, no-cache`, whatever the page says of caching itself (a lifetime
for the browser alone, as in `private, max-age=60`, goes too), with no CDN caching header, the
page's own or a middleware's. It is `private, no-store` where the failure's `Cache-Control` or the
page's names `no-store`. A CDN caching header speaks to shared caches alone, so a
`CDN-Cache-Control: no-store` that a middleware writes on everything does not stop the browser from
keeping the page. A
failure another Corten app sent, relayed inline, usually names `private`: that app's default does.
Only those two words carry over: a failure's `no-cache`, `max-age=0` or `s-maxage=0` says nothing of
the page, so an error page that sets a lifetime of its own is kept for that long.
A `NoStore` answer's page, or a `no_store` route's, is `private, no-store` whatever a middleware
made of the failure's header. The page keeps its own `no-transform` if it set one; it does not
inherit that directive from the discarded body.

If Corten observes the error page draw a new submit key in one of its polls, the response follows
the same [cache policy as other answers that draw a key](#caching): `private, no-cache` (or
`private, no-store`), with no CDN caching headers, `ETag` or `Last-Modified`. This applies even if the error page
discards the key or refuses and Corten sends plain text instead. When a refused write's
error page draws a key on another thread with `req.rendered`, it also loses its `ETag` and `Last-Modified`,
even if the page discards the rendered text.

Subject to those cache rules, the page for a handler's own failure (its 404, its `Error`) keeps
what a middleware wrote, `CDN-Cache-Control` and `Surrogate-Control` included, as the handler's
answer would. So a middleware that tells a CDN to keep every answer must not
do so for an error page that reads the raw `Cookie` or `Authorization` header itself (an
extractor of the app's own, with no `Caller`): a CDN would keep one visitor's page and give it to
the next. Have such a middleware leave failures alone (`res.status().is_client_error()` or
`is_server_error()`), or have the error page find who is asking through a `Caller`, which makes
its answer private.

The error page is an async function of the `Failure` and then extractors, as a handler's
arguments are, with the state they read given beside it (`()` for none). A layout that shows
who is asking takes the caller as a page does, so a signed-in user who mistypes a URL or is
refused still sees themselves signed in, in their theme:

```rust,ignore
async fn error_page(failure: Failure, req: Req, viewer: Option<Caller<Viewer>>) -> HtmlResult {
    let (title, text) = match failure {
        Failure::UnknownMethod => ("Method not supported", "This site does not support that request method."),
        Failure::NotFound
        | Failure::WrongMethod
        | Failure::CrossSite
        | Failure::Refused { .. }
        | Failure::Unidentified { .. }
        | Failure::Rejected { .. }
        | Failure::Failed { .. }
        | Failure::Panicked { .. }
        | Failure::TimedOut
        | Failure::Offline => failure.default_text(),
    };
    req.page(html! {
        <Layout req={&req} viewer={viewer.as_deref()} title={title}>
            <h1>{title}</h1>
            <p>{text}</p>
        </Layout>
    })
}
// App::new(url::router()).error_page(error_page, store.clone())
```

Match `Failure` exhaustively without a `_` arm, as the error page from `corten new` does.
When Corten adds a variant, the compiler points to the place where you need to decide what
its page should say instead of silently drawing a catch-all page for a new status. Group
named variants in one arm with `failure.default_text()` to use the default page's English
title and message in your own layout ([design Choice 67](../design.md#choice-exhaustive-failure)).

Its extractors see the request's URL, `Cookie`, `Authorization` (but for `Offline`, which has
neither), `Accept-Language` and mode, not its body (a body extractor does not compile). A
`HeaderMap` compiles there and holds those headers alone: any other, one the client sent (`Host`) or
one a layer or a middleware added to the request (`X-Request-Id`), is missing from it, and nothing
says so. `ClientIp` there is the visitor's address behind a listed proxy too. It is found as the
request comes in, so a middleware that changes `X-Forwarded-For` or gives a `PeerAddr` changes what
the handler reads and not this. If your proxy passes on an `X-Forwarded-For` the client wrote and a
middleware corrects it, the address here is still the one the client wrote: do not limit, block or
log by it, nor identify a `Caller` by it (`identify` runs for the error page too, and a layout read
there finds the same address). Have the proxy, or a layer outside the app (`App::layer`), set the
header right instead. The caller is looked up only when the error
page takes one and only for a failure: an unknown URL looks it up once, and a handler that read
it and then failed (refused, say) gives the error page the caller it found, with no second
lookup: the page shows who the handler saw (a sign-out that removed the session and then failed
still shows them signed in), and a lookup that failed because the store was down is not tried
again. A middleware's own request extensions do not reach it: the handler took that request,
and keeping them for a failure would copy every request's. A value a middleware makes for the page
(a request id to quote to support) is given with `signal.provide(id)` and read here with
`req.provided::<Id>()`, as in [the middleware example](#your-own-middleware); it is `None` for a
write another site sent, which is refused before the middleware. Who is asking is a `Caller`, and a
trace span goes in `App::layer`, around the error page too. Start the span there, name it
from `MatchedPath` in middleware when a route matches, and record the final status back in
the layer. When the lookup itself fails, an optional caller is `None` there, so the page is drawn signed
out rather than not at all.

`failure.detail()` is what went wrong, under `corten dev` only; in production it is logged as
the error itself, so Corten's log line names each error under the message as `error.sources`
(the reset connection under an HTTP client's "error sending request"). A subscriber of the
app's own decides how to show them: `tracing-subscriber`'s text format does the same, its JSON
format writes the message alone. Each source's message is its library's own and can quote what it
read (a JSON error names the value it could not parse, so part of an upstream answer), as the
message above it could already (an HTTP client's names the URL); none of it reaches the client.
A debug build's error about the app's own code (a component it
does not serve, a `Refresh` header, a write redirected outside `form-action`, a page answering
a post to a path with no `GET`, a patch answering a browser's plain request
([Where a form posts](requests-and-forms.md#where-a-form-posts)))
is the exception:
it is set in every debug build, so a router test's error page names it.
A JSON route's failures, a data client's and every failure under `App::api` are a JSON
Problem Details document instead
(`application/problem+json`, `{"title","status","detail"}`).

A page keeps the request's credentials for the error page (two header lookups and a reference
count each); in an app with a layout read, or whose error page takes `ClientIp`, a `Caller` or an
extractor of its own, it also keeps what tells the visitor's address, behind a listed proxy the
`X-Forwarded-For`. A failure rebuilds the request for the error page's extractors and runs them. When the
error page came to take extractors, an unknown URL's HTML 404 page went from 20,650 to 26,122
instructions, and a small page from 21,100 to 21,201.
[Performance](../performance.md#the-error-page) has both counts, and those of a request through
[all the stages](../performance.md#the-request-path).
