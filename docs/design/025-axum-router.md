# <a id="choice-axum-router"></a>**Corten's request path is built from parts of its own using `http`, tokio and matchit: a connection loop, stages, a router, handlers and the readers they take. axum left it in four steps, each measured, and tower's traits stay only at its edges: `App::layer` takes a tower layer, and the whole router is a tower `Service` for a server of the app's own.**

[Back to the design index](../design.md#choices)

Keep the layer available by default for work that must surround the final response,
including an error page. Matched-route middleware cannot surround that work. Keeping the
router a service separately lets an app drive it from its own server or test.
The native server alone can bypass the ordinary stage future with a startup plan for a
matched buffered JSON or fixed text read ([Choice 28](028-fixed-stages.md)). It does not bypass the
host check, deadline or error response. The public service and a pass-through layer keep
the ordinary stages and real HTTP fields. `planned_json_fields_reach_only_the_native_writer`
checks that boundary; the native and layered wire tests compare their complete replies.
Each part of the request path is built on the one before it:

1. Transport: tokio's TCP listeners, and the app's own (`corten::Listener`, a TLS step in
   `serve_wrapped`). UDP is only HTTP/3's, which [Limit 14](../design.md#limit-http1) leaves to the proxy.
   A `Listener` is also how a program uses an accept loop of its own
   ([guide](../guide/app.md#an-accept-loop-of-your-own)). Not chosen: a `Server` that such a loop
   drives, asking it for a place for each connection. The loop would then have three duties that
   a `Listener` around tokio's does not have (setting `TCP_NODELAY`, waiting after a failed
   accept and ending its wait at the stop), and it could hold a place it never serves. What it
   could save is the channel between the two, 1,864 instructions once a connection.
2. Protocol: this step originally kept hyper's HTTP/1.1 to read and write the connection.
   Framing is where a server's worst bugs live (request smuggling, chunked bodies, pipelining),
   and nothing measured here pointed at hyper. [Choice 78](078-own-http1.md) reopens this
   step: Corten reads and answers every connection, including bodies, protocol switches and
   registered CONNECT tunnels. Where the two share behavior, the differential gate still
   compares against hyper, a dev-dependency, not a server alternative.

   While a connection is idle, a request's head must arrive within `App::header_timeout` (30
   seconds), which also closes an idle keep-alive connection, and be at most
   `App::max_request_head` (32 KiB, [Choice 19](019-head-size.md)) with at most 100 headers; an answer must make
   progress, a write that finds the send buffer full waiting at most `App::send_timeout` (60
   seconds, nginx's `send_timeout` and its meaning, rather than Kestrel's minimum rate of 240
   bytes a second, which would need a count of bytes and a window in the connection's writer, for
   every connection; the wait starts over each time the connection reports room, since over
   TLS a write or a flush stays pending while the TLS library sends what it holds, where a
   plain socket's write would go through: before that, with 16 KiB buffers, a client reading
   4 KiB every 62 ms against a 700 ms timeout got its whole answer over plain HTTP in 5 of 5
   rounds and was cut over tokio-rustls through `serve_wrapped` in 5 of 5, as the
   [steady reader control](../../bench/http2/README.md#steady-reader-control) had reasoned, and
   after it got it over both in 5 of 5. A slower reader is still cut where it takes bytes
   from its socket in bursts: a tokio-rustls client reading 2 KiB every 125 ms against
   2 seconds was cut within 9 seconds in every round (3 before the change, 5 after), its
   socket reads coming as whole 16 KiB records; in 2 traced rounds the server's socket
   reported room about a second apart twice and then not for the last 1.8 or 2 seconds
   before the cut, where plain HTTP's came every 1.5 seconds. The same rate read evenly from
   the socket was kept past 30 seconds over TLS and plain HTTP alike, and plain readers in
   bursts (16 KiB a second, `curl --limit-rate 16K`) were cut, so the reading pattern decides
   it, not TLS
   ([#1757 send_timeout cuts a slow reader that takes bytes from its socket in bursts, over TLS and plain HTTP alike](https://github.com/corten-run/corten/issues/1757));
   and while the connection's task has spent tokio's cooperative budget a report of room
   does not start the wait over
   ([#1742 A TLS flush that stays pending while a slow client reads steadily may trip send_timeout: test serve_wrapped over TLS with a steady reader](https://github.com/corten-run/corten/issues/1742)));
   a request body read as it arrives (`pieces_up_to`, `Upload`) gives up on a client that sends
   nothing for its idle time (a minute, nginx's `client_body_timeout`) or whose
   waits, in all, pass that idle time plus a second for every 240 bytes that came (Kestrel's
   minimum body rate, the idle time being how far behind it a client may fall), counting only the
   time spent waiting for the client, since one byte resets an idle time alone and a long upload's
   route has a long deadline or none. That reader is Corten's own and already notes when a wait
   begins, so the rate costs it a count and clearing when the client went quiet for each piece,
   and for each piece it waited for a second clock read, a sum and the earlier of two due times; a
   request that reads no body makes no reader, so it pays nothing. Counted with callgrind against
   `fed087d8` (release, 50 and 250 reads, one run each, which callgrind repeats to within 0.1%): a
   piece `Pieces` waited for, one byte each, went from 2,038 to 2,256 instructions (+218, 10.7%);
   an upload of one-byte pieces from 2,027,784 to 2,196,349 (+8.3%) when they came at once and
   from 5,353,909 to 5,888,581 (+10.0%) when it waited for each; a body read whole was unchanged.
   A one-byte piece is the worst case: a piece of a few KiB, as clients send, pays the same
   instructions over far more bytes. It assumes the handler asks for the next piece promptly, as
   a handler that spends a fixed time on each piece lets a client that sends one in that time go
   on unbounded, as Kestrel's does. A body read whole (`bytes_up_to`, `Form`, `Json`) is bounded
   by the route's deadline alone, which a route that removes it keeps for those; how many may be
   open is `App::max_connections`, unbounded unless set.

   Live streams still require a proxy or CDN speaking HTTP/2 to browsers, even when
   `serve_wrapped` ends TLS itself. The earlier watchlist check (two streams per page)
   saw the fourth HTTP/1.1 tab get no answer in 15 seconds, against eight loaded over h2
   through nginx; the browser cap is about six connections per host, not eight tabs.
   The app cannot diagnose this at startup: a feed's snapshot and stream both have rows,
   and a TLS-wrapped origin behind a re-encrypting proxy is valid. The deployment guide
   has ten proxy-specific concerns, not thirteen extra requirements: its rows 5 (shared
   caching), 9 (health) and 12 (HTTPS policy) are conditional or apply without a proxy.
   The measured nginx `$host` port loss causing a WebSocket 403 shows a real configuration
   failure. Operator time, money and memory have not been measured, not counted as zero.

   The opt-in `http2` prototype at `1a8adcb5f`, retained under
   [evidence/http2-prototype](https://github.com/corten-run/corten/tree/evidence/http2-prototype),
   was weighed against `ecbef5eb`. Off, the template still has 59 dependency crates with
   the same tree and the item test's identical executable code section (not identical
   whole binaries). Three alternating callgrind pairs give 74,531 instructions per item
   request against 74,751, with overlapping ranges, so no speed difference is shown.
   On, it adds eight crates (67 total), with TLS still the app's choice. Eight direct-TLS
   watchlist tabs loaded and received live events over h2 in Chromium and Firefox.
   WebKit's SSL connect error was not investigated; environment versus protocol is unknown.
   A small TLS page counted 58,724 instructions/request over h2 against 40,519 over HTTP/1.1
   through the feature-on hyper-util auto builder, not the shipping `http1::Builder` path.
   Events counted 5,174 against 2,806 through that same builder. These medians do not
   include the missing security-bound implementation. Workloads, ranges, client scripts
   and the partial coverage are in [HTTP/2 evidence](../../bench/http2/README.md).

   The prototype does not ship. With a 100 ms send timeout, a zero-window response
   resumed after 500 ms once the client granted credit: the socket watch misses that wait.
   The partial-head probe, however, kept stream 1 open at `/quiet` while stream 3 waited
   for CONTINUATION. HTTP/1.1's header watch is BUSY while an answer is open too, so this
   is not evidence of a weakened header guarantee. The historical probe did not cover an
   idle h2 connection with no open streams. The historical prototype's first h2 request
   calls `watch.take()` then `busy()`, removing the response's path back to idle.

   **Idle disposition:** use protocol stream activity, not response-body lifetime.
   Direct [h2's active-stream count](https://github.com/hyperium/h2/blob/v0.4.20/src/server.rs#L562-L565)
   passed all eight [idle cases](../../bench/http2/README.md#follow-up-results) in three runs:
   the reused connection with an incomplete head closed in 110.5 to 113.2 ms with 100 ms set,
   the watch returned to idle after overlap, reset and cancellation, and an open sibling
   kept the watch busy. The Hyper service count passed those cases but went idle too early
   with a final DATA tail still waiting for credit (closed in 97.5 to 100.9 ms from its
   first byte); direct h2 stayed busy until the tail drained. Hyper does not expose the h2
   count. This establishes an idle-watch candidate independently of the send decision.
   It is not a wire-flush signal or a header-block timer while a sibling remains open.

   A detector based only on polling and dropping Corten's `Answered` body cannot preserve
   the send bound. In [hyper 1.12.0's send loop](https://github.com/hyperium/hyper/blob/v1.12.0/src/proto/h2/mod.rs#L157-L186),
   a body may be waiting to produce data or hyper may be waiting for room to send a chunk
   it already took. Seeing the handoff can distinguish those two waits, but hyper hands
   the whole chunk to h2 as soon as it has some capacity, and can finish the body at that
   point. [h2 0.4.20's send queue](https://github.com/hyperium/h2/blob/v0.4.20/src/proto/streams/prioritize.rs#L749-L838)
   can still hold the unsent part. The same body poll and drop can therefore mean either
   a normal end or a buffered tail still waiting for credit. Clearing a timer on body
   drop misses the latter; leaving it armed without a completion signal can close the
   former. Socket writes cannot identify progress on one response rather than a sibling.

   **Send disposition:** do not use body polls and drop alone. The tested `Answered`
   detector closed the zero-window connection in 111.8 to 117.3 ms but missed both final-tail
   cases: the old DATA still arrived after the client gave credit past 500 ms, with or
   without a progressing sibling. A parser-free `Body::Data` tracker stayed with the
   bytes after the body ended. In the pinned Hyper/h2 probe it closed all three stalls
   in 111.0 to 116.6 ms, and distinguished quiet production, normal completion, resumed or
   incremental credit, and reset. This is a measured candidate for flow-control waits,
   not a general send guarantee: h2 can consume the buffer into its encoder before
   TLS flush, so the socket write watch still matters.

   Keep HTTP/1.1 in `serve` and HTTP/2 at the proxy. The probe's
   [combined mode](../../bench/http2/README.md#combined-results) has since run the h2 count,
   the buffer tracker and a socket write watch like `Watched` on one connection path with
   no frame parser. The 17 original combined controls passed in every round, including a
   paused TCP reader that only the socket watch closed, with h2 holding no DATA buffers. The
   steady reader control, the 18th, failed 1 of 7 rounds with a false close by the socket
   watch, so the combined evidence is not complete, and it is not being completed. HTTP/2 in
   `serve` is not planned
   ([#1739 HTTP/2 in corten::serve: an opt-in path that passes the combined bounds suite and the shipping checks](https://github.com/corten-run/corten/issues/1739)):
   with hyper out of the server ([Choice 78](078-own-http1.md)) it would be a second
   connection loop on the `h2` crate beside Corten's own, with bounds of its own for streams,
   resets, header lists and shutdown, and each later change to the transport made twice, for
   what the proxy that live streams need already gives browsers.
   Do not add a second frame parser or treat closing the whole connection as a substitute
   for detecting the stall.
   The auto builder's missing HTTP/1 `max_header_size` setter is also a prototype
   limitation, not a reason HTTP/2 cannot ship: Corten could detect the preface itself
   and retain its HTTP/1 builder. Decoded h2 head limits, concurrent-stream/reset bounds,
   GOAWAY with open streams and HTTP/1 WebSocket fallback still need verification.
   Do not advertise RFC 8441 unless implemented; explicit h2 refusal is an alternative.

   This weighs two reliability failures, not reliability against convenience alone:
   the no-proxy live app already fails at the fourth tab, and an opt-in feature would
   leave the default unchanged. The reason to defer is that a feature must not silently
   weaken a security bound. Keep the proxy requirement (option 2); Revisit when says what
   reopens the connection-level design (option 1), which must hold both bounds on an opt-in
   `serve` path. One stream per page
   (option 3) still exhausts the cross-tab cap and adds a custom format where HTTP/2 is
   standard, against [Rule 10](../design.md#rule-standard-formats). HTTP/3 remains out: `quinn` and an
   unstable `h3`, TLS tied to QUIC, and no need for it merely to remove this connection cap.
3. Vocabulary: one module, `corten::http`: the `http` crate's types (`StatusCode`,
   `HeaderMap`, `Uri`), which hyper, HTTP clients and HTTP/3 libraries share, and what Corten
   builds on them: `Body` (and `BodyDataStream`), `Request` and `Response` over it, `Bytes`,
   and `IntoResponse`, `IntoResponseParts` and `ResponseParts`, which are Corten's contract
   for how a handler answers rather than shared ones, kept here so an app imports one module
   for a request and its answer. Nothing above names the connection's protocol, and an app
   names this layer from one place; the crate defines each type where it is used (the body in
   `body`, the request in `handler`, the response in `response`) and the module gathers them.
   Until it was one module, an app named the body from `answer`, the request from `extract`
   and the response from `middleware`. `MatchedPath` stays in `middleware`: it is the
   route's pattern, which the router gives, not HTTP's.
4. Stages: what goes around a route ([Choice 28](028-fixed-stages.md)), each one a future that
   wraps the route's, in Corten's one order. A route goes through all of them or says
   `unstaged` and goes through none, its lane in their place (the host check and the headers
   every answer needs); nothing reorders them.
5. Router: the method and path to a route (matchit), boxing once per request.
6. Handlers: a function whose arguments are read from the request and its stages, and whose
   answer is any `IntoResponse`, a raw `Response` included.
7. Typed routes, `#[corten::routes]`, areas, APIs and `App`, which say what each route gets.

Today the HTTP types in 3 come from `http`, and the rest is Corten's own code (the
accept loop and connection limits, the stages, `corten::Router` on matchit, `Params`, the
readers `Form`, `Json` and `Upload`, `Upgrade`, since step 3 the `Handler` impls and
`FromRequestParts`, and since step 4 the body, `IntoResponse`, the server-sent events writer
and `Listener`): axum is no longer a dependency. Until step 2 the stages sat on tower's `Layer` and `Service`
because axum's router took them. That seam was what an app paid for: axum boxed every layered
route again and cloned that box on each request, so what went around one route had to be
written into its handler to cost nothing more. An `unstaged` route's host check and its API's
JSON, written first as a `route_layer` around those routes, cost 9,230 instructions a request
against 8,479 written into the route's handler. A prototype pipeline of Corten's own (`prototypes/pipeline` at `7cea4970`, on the branch
`codex/pipeline-prototype`, which is not yet pushed or merged, so these numbers cannot yet be
checked from the repository) took 5,393 instructions for one JSON request through its router
against axum's 8,508, and 9,493 with every default stage against Corten's 17,336. tower's
`Service` (`poll_ready`, `&mut self`, a clone per call) is a shape for backpressure that
a request's route does not have; it stays only at the edges: `App::layer` takes a tower
layer ([Limit 12](../design.md#limit-fixed-stages)), `corten::Router` is a `Service` (its `poll_ready`
always ready) so an app's own loop or tower's tools can serve it, and the connection loop
calls it so. `Server` opens the other side of that seam: it serves an infallible tower
`Service` over Corten's HTTP/1 connection, without a router or policy. `App` still passes
its always-ready, policy-aware router to the same listener and connection code, without
the standalone service's transport-only check, and a `Server` given an `App`, its
`Router` or an API with no `App` (`Router::of`, [Choice 28](028-fixed-stages.md)) does the
same (`corten::Serve`, sealed, is what a `Server` takes). So that the
three cannot be confused, the router's error as a `Service` is a type of its own with no
value, `RouterError`, not `Infallible`: a router is then never also "an infallible tower
service", and one inside a service of the app's own is that service. A consumer that asks
for `Infallible` maps it (`map_err(Infallible::from)`), as does a tower layer of the app's
own whose service asks it of the service inside. A router is `Clone`, so what a server's
stop tells (work a handler finishes, a kept page made again, a live or feed stream) is found by
the number of the server that accepted the request, lent to the connection beside its
peer's address, and not kept in the router. A live or feed stream waits on a copy of that
stop which its thread keeps. With one signal that every worker shares, a stream cost more with
each worker (Stands on). These are not competing HTTP implementations or ways to write handlers.
The connection contract is [Choice 78](078-own-http1.md).
No stage, route or handler is a `Service`. At that edge the router gives a `HEAD` the
length its `GET`'s body has, where its `GET` says one (none for a `1xx`, a `204` or a
`304`, nor for an answer that says `Transfer-Encoding`), and drops the body. It leaves
every other answer's `Content-Length` to the server. Corten's HTTP/1 encoder writes it from
the body's exact size where the status allows a length and the answer is framed by none
other, including `content-length: 0` for an empty body. Hyper's encoder did so too: a
header the router set as well was made in two allocations and inserted only for the
encoder to find again: 803 instructions and two allocations of the lean catalog page's
44,134 and 22 a request (Stands on has the runs, and that the cycles a request under load
did not tell the two builds apart). Three answers differ on the wire from when the router
set it, each as HTTP asks: a `204` or a `304` given a body with bytes said that body's
length, which hyper wrote from the header without looking at the status, and says none now;
a `HEAD` said `Content-Length: 0` for a `204` or a `304` (RFC 9110 8.6 allows a `204` none,
and a `304` only its `200`'s); and an answer whose handler set `Transfer-Encoding` over a
body of known size, which hyper refused to send with the router's length beside it (the
client got no answer), is sent chunked, and its `HEAD` says no length (RFC 9112 6.2). Each
was seen on the wire at `0aef5330c`, with the test Stands on names run against it. A `101`
a handler answered itself was inferred to differ the same way as a `204`, from hyper's
source, not from that wire test. Hyper's source also placed the synthesized length after
`connection: close`, where the router's length came before it. An
answer Corten's server did not send (`App::test()`'s, or one taken from `corten::Router` by
a test or by an app's own loop that serves the router) says its length in its body, not in
a header, unless it answers a `HEAD` or its handler set one; an `App::layer` never saw the
header, which was set outside it.

The steps, in order, each landing only when the one before it has:
1. The dispatch suite (`crates/corten/tests/dispatch.rs`): raw HTTP/1.1 to `serve_on` and the
   answer's bytes, naming no router type, for matching (a segment of text chosen over a
   parameter, the path before the method, nothing decoded before matching, an empty segment
   before another segment, which on axum's matchit 0.8.4 matched a parameter as an empty
   value and since matches none, as an empty segment at the end never did), `HEAD`, `405` with `Allow` for a
   method the route lacks, percent-decoding of parameters, catch-alls, text after a parameter, an area's and
   an API's prefix, every path under an API's prefix being its own, an API's failures, the
   host check, and an unstaged route's. It passes on axum now, and every later step passes it
   unchanged; a case the next step finds missing is added to it first, on axum.
   Once axum had left, one case changed on purpose: a method no route in the app has a
   handler for (`PROPFIND`, `QUERY`) is a `501` with no `Allow`, as RFC 9110 9.1 says, where
   axum's router answered `405` with the route's `Allow`, which 15.5.6 keeps for a method the
   server implements and the resource lacks
   ([#1216 A method the app routes nowhere (PROPFIND, QUERY) is answered 405, where RFC 9110 9.1 says 501](https://github.com/corten-run/corten/issues/1216)).
   The deliberate matchit 0.9.2 upgrade later made every path parameter nonempty: an empty
   segment no longer matches it, though another route such as a catch-all may answer
   ([Choice 48](048-matchit.md)); the dispatch suite now requires that rule.
   The path is still matched first, so an unknown URL is a `404` whatever its method: RFC 9110
   sets no order among its errors when more than one applies, and the `404` keeps the app's
   own not-found page for a mistyped address, where a `501` would say nothing about it.
   A browser's `501` is the error page's `Failure::UnknownMethod`, which the request is at
   fault for as it is for a `405`, so the page waits for the layout's reads; the router marks
   its `501` (a response extension), so a `501` a handler or a middleware answers for a part
   not built yet stays `Failure::Failed`, a failure of the app's; the mark counts only while
   the answer is still the router's empty `501` (the body has ended and its size is known to be zero), so a
   middleware that turned it into another status, or gave it a body of its own that is not
   unencoded plain text held in memory, keeps what it wrote on the error page's path, as it
   does on an API's; unencoded plain text held in memory is `Failure::Rejected { status: 501 }`
   for a browser and JSON for an API's client, as a handler's same `501` is. The full type
   and subtype match ignoring ASCII case ([RFC 9110 §8.3.1](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.3.1));
   parameters affect only the detail: Corten uses valid UTF-8 or explicitly declared US-ASCII
   within its 16 KiB limit, and omits the detail if it cannot decode it or the response has
   more than one `Content-Type` field (a singleton, [RFC 9110 §8.3](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.3)).
   A replacement discards the old `Content-Length`; a `HEAD` has no body and advertises the
   replacement `GET` length. An empty stream
   not yet known to have ended is sent as a bare `501` with no error page, as the router's
   `404` and `405` are then. An origin-form `CONNECT` that reaches this router
   rule is from a request constructed in process or rewritten by the app. On the wire it
   is a `400` at admission. The authority form (`CONNECT host:443`) names no path; its
   opt-in endpoint is described in [Choice 78](078-own-http1.md).
   The methods some route has are gathered when the router is built, with `GET`, `HEAD` and
   `OPTIONS` always among them (`OPTIONS` because its caller asks what a resource allows,
   which the `405`'s `Allow` tells it, where a `501` would tell it nothing), and every method
   once any route takes every method (`any`, a relay whose upstream may implement it); only a
   request that reaches a route's `405` reads them, so no other request does more work
   (Stands on has the counts).
   A `501` is a 5xx, so a scanner's `PROPFIND` or `TRACE` raises a proxy's or a CDN's 5xx
   rate, where a `405` did not; RFC 9110 9.1 says a server SHOULD answer it so, a client
   reads from it that no resource here takes the method, and Corten does not log it as an
   error. Nothing on the wire tells the router's `501` from a handler's, and CloudFront's
   stock 5xx metric and Cloudflare's error-rate notifications filter by no method (Stands on),
   so leaving them out takes an alert built from access logs or the app's own metrics: the deploy guide gives the filter,
   `status = 501 AND method not in the app's served methods`
   ([Deploying](../guide/deploy.md#monitoring)). That cost is accepted rather than keeping the
   `405` the standard does not ask for: Standards first (Value 2) comes before Good defaults
   (Value 7) in the order the Values give, the cost falls on alerting and on clients that
   retry every 5xx by default (Stands on), each with a setting that leaves these out, rather
   than on what a client is told, and the `405` would tell every client a wrong thing (that this resource
   lacks a method the server implements) to spare an operator's alert.
2. A router of Corten's on matchit in place of axum's `Router` and `MethodRouter`, and
   `unstaged` as a route whose stages are left out rather than checks written into its
   handler. The stages keep the shape they have unless callgrind counts fewer for another:
   rewritten as combinators on axum's router they cost about 200 to 263 instructions more with
   jemalloc ([Choice 28](028-fixed-stages.md), Not chosen), so the prototype's one future with
   no `async` block per stage is measured again on the new router before it replaces them.
   It lands when the suite passes and callgrind (CONTRIBUTING.md, Pull requests) counts no
   more on card-market's item page, its JSON and an API request than axum's router does.
   It has landed. With the router (at `373a10f9`) the suite passes unchanged, and every request
   measured costs less (jemalloc,
   median of five runs in process, three over a socket): card-market's item page 79,731
   instructions against 82,792 and its JSON 59,754 against 63,008; an API request 13,112
   against 15,726, a page route 18,277 against 21,222, their 404s 12,171 and 18,091 against
   14,094 and 19,980, and an `unstaged` route 6,932 against 8,479, under axum's plain router
   in the same build (7,099). Most of it is fewer copies of the request and fewer allocations
   (`memcpy`, `malloc` and `free` about 1,100 fewer on the API request). The stages kept their
   shape, now one boxed future the router calls (`router::Stages`) rather than a tower
   service in a `route_layer`: the prototype's shape, the stages written as combinators with
   no `async` block of their own, measured on this router (on `8ddeaea2`, the same
   requests), cost more on every one, an API request 13,226 against 13,120, a page route
   18,657 against 18,298, one with a middleware 18,788 against 18,583 and their 404s 12,263 and
   18,458 against 12,171 and 18,091 with jemalloc, and 16 to 298 more with glibc's allocator,
   so it was not taken. An unstaged route is a route whose stages are left out: the router
   sends it through a lane (`route::Lane`) in their place, a `Stages` of its own that holds
   the host check, the headers every unstaged answer gets, the panic catch and, under an API's
   prefix, the API's JSON, and that its `404` for a segment without the text after its
   parameter and its `405` and `501`, the router's own, meet as its handler's answer does. Its handler
   is the app's; the lane wraps the handler's boxed future in a box of its own (two boxes, since axum's
   handler boxed its own future; step 3, below, keeps two). It costs 71 to 86 instructions more than those checks written into the handler: 7,003
   against 6,932 in the app's routes and 7,068 against 6,982 in an API's module (67 and 82
   with glibc), within the about 100 [Choice 28](028-fixed-stages.md) allows, which says why
   it is taken. Staged requests moved by 24 fewer to 8 more, within what two builds differ by.
   Three other shapes were measured and not taken, each on one build with no control of its
   own, so the differences are within what two builds can differ by and the choice between
   them is tentative: the lane boxed as a second future of its own, 110 more than the checks
   in the handler; a `laned` that moves its answer less, 19 more than the lane; and the lane
   held by the router's future, outside `Stages`, 55 fewer than the checks in the handler (126
   fewer than the lane) for an unstaged route but 16 to 60 more for each of six staged
   requests, all in the same direction, and staged requests are most of an app's. Wall times (in process, seven runs of 200,000 requests) differ by less than
   their runs do: 859 ns against 839 for an unstaged route, with runs from 768 to 1,064. Until
   step 3, a handler that took one of axum's readers of what axum's router stored (`Path`,
   `RawPathParams`, `MatchedPath`), which compiled and would have answered `500` to every
   request, was refused when its route was made, by its arguments' type names; step 3 refuses
   it when the app compiles.
3. The handler and reader traits Corten's own, keeping axum's names, `Rejection` and
   `from_request_parts(parts, state)` ([Choice 21](021-own-extractors.md)), so an app's own
   extractors keep compiling, with a note for each change an app sees.
   It has landed (`crates/corten/src/handler.rs`): `Handler`, `FromRequestParts`,
   `OptionalFromRequestParts`, `FromRequest` and `State` are Corten's, one `Handler` impl per
   arity reading the arguments in axum's order, the head's first and the last from the whole
   request (and since, one more per arity for a last `RelayRequest`,
   [Choice 21](021-own-extractors.md)). The dispatch suite passes unchanged, and so do every
   crate test and doctest but the message test, whose second error now names Corten's trait in Corten's words. What an
   app sees is in the changelog: an extractor's `impl` names `corten::extract`, not axum; axum's
   own extractors (`Path`, `Query`, `Extension`, ..) and `axum::extract::State` no longer fill a
   handler argument and fail to compile, where `Path` and `RawPathParams` were refused at
   startup. Measured against step 2 at `7bba1e2b` (callgrind, release, five runs with jemalloc and
   three with glibc, every run the same), every staged request that reaches a handler costs
   about 100 fewer with jemalloc and 150 to 170 fewer with glibc, and the rest the same: an API
   request 13,006 against 13,110 (14,034 against 14,187 with glibc), a page route 18,185
   against 18,288 (19,490 against 19,655), one with a middleware 18,469 against 18,573
   (19,771 against 19,938), a staged route beside an unstaged one 18,196 against 18,299
   (19,520 against 19,677), an unstaged route 7,009 against 7,007 and 7,060 against 7,072 in
   an API's module (7,813 against 7,811 and 7,866 against 7,878), the 404s, which call no
   handler of the app's, 12,167 and 18,098 against 12,167 and 18,099, and axum's plain router
   7,085 (8,099) in both. Two other shapes were measured once each and not
   taken: the request split into its head and body inside the handler's future rather than
   before it, 62 more an unstaged request and about 60 more a staged one; and an unstaged
   route's handler boxed once with its lane (step 2's `call_in`, which makes one box of the two
   now that the handler's future is not boxed by axum) rather than boxed by itself
   and again by the lane, 29 more an unstaged request, though staged requests, which it does
   not touch, moved by 18 too, so the two are within what layout moves and the simpler one,
   with no `call_in`, is taken. `Bytes`, `Json` and `Form` still read a body with
   axum's readers until step 4.
4. Server-sent events written by Corten (`text/event-stream`, a standard format) and
   `corten::Listener` a trait of its own; then axum leaves Corten's dependencies, which
   reopens [Choice 21](021-own-extractors.md)'s `corten::axum` for a test's stand-in server:
   an app's test that wants one then depends on axum itself.
   It has landed. The body (`corten::http::Body`), `IntoResponse` and `IntoResponseParts`,
   the readers of a whole body, the server-sent events writer and `Listener` are Corten's, and
   `corten::axum`, `compress::apply` and `Policy::apply` are gone: compression and the
   security headers are stages `App` puts around every route, and a route with neither is
   `unstaged`. corten-feed answers with the `http` crate's `Response` over a body of its own
   (`FeedBody`). Corten's workspace keeps axum only as a dev-dependency: card-market's bench
   binary answers with it beside Corten. The benchmark apps outside the workspace that measure
   axum as a framework (axum-maud, leptos) depend on it as they always did, and Corten's own
   bench apps no longer do. The dispatch suite passes unchanged.

   Measured at `5548c97a` against step 3 at `67e7f5f5` with a harness outside the repository
   (the same JSON item answered in process by each request shape, built with feature `json`;
   callgrind, release, the run of 1,200 requests less the run of 200 over 1,000, three runs of
   each build with jemalloc and with glibc's allocator in brackets, every run the same but the
   feed's below): a
   staged page costs 478 fewer and the rest is within 24: a page route 17,717 against 18,195
   (18,960 against 19,500), one with a middleware 18,001 against 18,479 (19,241 against
   19,781), a staged route beside an unstaged one 17,723 against 18,201 (18,985 against
   19,517), an API request 13,057 against 13,059 (14,089 against 14,075), its 404 12,227
   against 12,251 (13,366 against 13,369) and a page's 18,087 against 18,101 (19,996 against
   20,010), and an unstaged route 7,030 against 7,019 and 7,076 against 7,065 in an API's
   module (7,834 against 7,823 and 7,882 against 7,871). A service of no framework in the same
   harness (tower's `service_fn` answering the same JSON) counted 3,190 (3,568) in both builds,
   so the builds are comparable; a plain axum router, which shares no code with Corten either,
   counted 7,059 against 7,092 (8,073 against 8,106), axum's own code compiled differently
   beside a different Corten ([Choice 28](028-fixed-stages.md) has its profile). The
   differences of 2 to 24 are small and their cause is not separated: two builds of the
   harness moved the same Corten code by up to 8 ([Choice 28](028-fixed-stages.md)), less than
   some of them, and no profile was taken to tell layout from code. Wall times
   (in process, one CPU, jemalloc, seven runs of 200,000 requests alternating the builds, on
   Docker Desktop) differ by less than their runs do: an API request 2,626 ns against 2,683
   (runs 1,874 to 3,485), a page 3,748 against 3,963 (2,894 to 6,397) and an unstaged route
   1,077 against 1,119 (847 to 1,804).

   The body is two words: none for an empty one and one box for any other, the bytes of a whole
   one included. Held as bytes beside a box, four words where axum's body was two, it made a
   `Response<Body>` 144 bytes rather than 128, and every request moves one through the stages:
   `memcpy` was called 40 to 57 times a request rather than under once, and an API request cost
   13,393, its 404 12,416 and a page's 404 18,561 (jemalloc, five runs, every run the same, on
   an uncommitted variant built without feature `json`), 246 to 468 more than step 3 in the
   same runs (13,009, 12,170 and 18,093). With the body two words, `memcpy`'s cost on the API
   request is step 3's to the instruction (1,594,184 over the run), and a compile-time assertion
   keeps `Response<Body>` at 128 bytes or fewer. A JSON body read whole by `Json` under an API,
   now through Corten's reader, costs 409 fewer: a `POST` 14,165 against 14,574 (15,707 against
   15,969), and in wall time a median of 2,694 ns against 3,372, though the two builds' runs overlap (2,062
   to 2,930 against 2,249 to 3,728). A
   [`live`](../guide/live-data.md) stream's events are Corten's writer's: one patch event with its
   id, read from the response's body, costs 2,161 instructions against axum's `Sse` 4,982
   (2,402 against 4,074), its buffer sized for the fragment up front; grown from empty, as
   axum's was, it cost 4,451 (3,461) in an earlier build of the harness. A feed's live event (a
   row written, its patch read from the stream) costs 28 to 36 more, 7,553 to 7,561 against
   7,525 (7,668 to 7,674 against 7,560 to 7,573, about 100 more): corten-feed's body
   (`FeedBody`, which names no Corten type) boxes its stream, and Corten boxes that body as it
   boxes any other, so each event passes one more `poll_frame` than axum's one box did, and a
   stream opens with one more allocation. Not taken out: one box needs a stream type Corten can
   box itself, which `FeedBody` cannot name (its stream holds an `async fn`'s future) without
   making the public `FeedBody` generic, for 0.5% of an event (1.5% with glibc).

Not chosen: keeping axum's router and handlers, which this Choice held until the seam above
was measured (functions named for axum, tower or matchit were 2.5% of the item page's user
instructions, which undercounts what owning dispatch saves, since allocations and copies axum
causes are counted in other rows); its reason was correctness, that a router of Corten's
would write again what axum's tests hold it to (`HEAD`, `405` with `Allow`,
percent-decoding, nesting, fallbacks), and in the prototype four review rounds in a row each
found a `HEAD` fault. The suite in step 1 is that risk's answer: those cases are now Corten's
tests, read on the wire, before anything replaces axum. Nor stages an app orders itself, as
the prototype has them, where nothing checks that the host check comes before an app's
middleware; nor, at the time, replacing hyper (step 2 was later reopened by
[Choice 78](078-own-http1.md)); nor a transport of Corten's
for UDP or QUIC before HTTP/3 is ([Limit 14](../design.md#limit-http1)); nor the server-sent events
encoder first, which saves nothing measured and is the smallest of the parts.

`#[corten::routes]` names each handler through Corten's `RouteHandler`, one impl per arity
with `Handler`'s bounds written out, so a handler argument no request can fill fails Corten's
trait in its words and a second error names the argument in Corten's words too ("a request
cannot fill `T`", `tests/handler_message.rs`); one impl over every `Handler` reported the
unmet `Handler<_, ()>` and named no argument. Until step 4, axum's features were only
`http1` and `tokio` (and `json` with Corten's `json`): `original-uri` copied every request's
URI for nothing to read (153 instructions a request at `fa597483`), `matched-path` named the
route for axum's router, which Corten's now does itself (`corten::middleware::MatchedPath`), and
`form`, `query`, `tracing` and `tower-log` serve readers Corten has its own of.

The router's own `404`, `405` and `501`, and its `400` for a named post none of the page's
handlers is for, carry a private mark in their extensions from where the router makes them
(`cache::Unshared`), so the error page in their place, and the failure sent as it is or as
JSON, are never shared ([caching](../guide/app.md#caching)), whatever a middleware does to the
answer in place: another status, a redirect, a body of its own. One that answers with a
response it made itself, having run the route or not, has answered the request. Until round
10 of the review the router marked the request instead, on the signal the stages hold, which
`Next` carried past the app's middleware (`router::Unrouted`), and the cache rule read that
signal with the final status; a middleware that turned the router's `404` into a `200` or a
redirect in place then kept the CDN caching headers on it, and the answer's own mark does not
depend on its status. Before that, a mark in the answer's
extensions allocated the empty map on the bare `404` and, with its settlement after the page,
cost 1,336 instructions a request on the default missing-route probe
(`tests::cache::what_settling_a_page_costs`, `SETTLE_CASE=missing`: 19,421.7 at `7935404da`
against main `e7e89add8`'s 18,085.6), where the signal's bit and settling the page's few
headers as they are carried cost 364 (18,449.5 at `d9dbf11d2`), and an app's own error page
the same (`custom`: 18,783.9 against 18,420.3); against main `a0eeeacca`, 380 at `d7404206d`
(18,453.6 against 18,073.6, `custom` 18,788.8 against 18,408.3); and with the mark carried
by `Next`, 341 at `4630a2ff2` against main `cf4435c91` (18,411.6 in every run against
18,069.2 to 18,070.6; `custom` 18,748.3 to 18,748.4 against 18,407.3 to 18,408.8); and 322
at `402a11a08` against main `56e9b6b66` (18,421.6 in every run against 18,099.5 to 18,099.6;
`custom` 18,745.3 to 18,745.4 against 18,421.8 to 18,423.3). The named post's `400`, which
the router marks too at `402a11a08`, is settled there: 376 more than at `2e8d9bafc`, which
left it unmarked, and 579 more than main (`SETTLE_CASE=unnamed`, a
same-origin post naming a post the page has none of: 17,569.9 in every run against 17,193.8
to 17,193.9 and 16,988.6 to 16,991.0), on a failure only a post the app's own pages never
send meets. The chooser passing the signal on costs a named post that has a handler 12
(`tests::actions::what_a_page_with_posts_costs`, `ACTION_CASE=named`: 21,641.0 against
21,629.0 at `2e8d9bafc`; by function, 8 in `Chooser::answer`, 3 in `page::run` and 1 in the
handler's `answer`). A probe
whose middleware writes the CDN caching headers is cheaper than main (25,672.2 against
27,558.5 at `d7404206d`), but main sends those headers, so that pair is not like for like.
This probe is not the harness this Choice's 404 counts against axum come from, so it says
nothing about the axum bound in Revisit when. Since `696d96a71` the router's failure is also
marked on the answer as it goes out (`cache::Unshared`), so another app that relays it inline
keeps it private, which allocates the answer's extensions again: the router's `404` costs 853
against main `153be9116` (18,964.6 against 18,111.5; `custom` 19,283.5 against 18,429.3),
537 more than round 7's head merged with that main (`f02560816`), about 400 of it
allocating, filling and freeing the extensions map, and the named post's `400` 694 (17,717.9
against 17,023.9), 115 more than `f02560816`. With the six CDN caching headers written on
it, the named post's `400` costs 993 more than `f02560816` (27,025.3 against 26,032.5), as
those headers are now taken out as the answer goes out, after the security headers are
added, so the header map grows to hold them all first. At `57f2138a4`, which merged main
`7a275ef15`, the counts against that main are the same: the `404` 853 (18,964.7 against
18,111.5; `custom` 854) and the `400` 694 (17,718.0 against 17,023.9). With the CDN headers
the `400` costs 2,139 (27,032.2 against 24,893.2), 7 more than at `696d96a71`: by
function, `memcmp` called from `cache::drop_cdn_caching` as many times as before, taking
more instructions a call. With the mark on the answer alone, at `2960a7abe` against main
`63e7c3314` (whose `crates/` are `7a275ef15`'s), the router's `404` costs 1,512 instructions a
request (19,624.0 in every run against 18,111.6; `custom` 1,510: 19,939.6 against 18,429.4),
659 more than at `57f2138a4`: by function against main, the extensions map is now allocated
on the bare `404` as the router makes it and again on the error page in its place
(`hashbrown`'s insert, rehash and drop, `malloc` and `free`, about 800 together), reading the
two marks a replacement keeps (`cache::Marks::of`, 81) and looking for the CDN caching headers
to drop (`cache::drop_cdn_caching`, 187). The named post's `400` costs 978 (18,002.0 against
17,023.9), 284 more than at `57f2138a4`, and with the six CDN caching headers 2,416 (27,309.3
against 24,893.2). Correctness comes first (the README's Values): a mark on the request was
lost when a middleware edited the answer in place, and a mark on the answer is not. Since
round 11 of the review, the error page drawn in place of an answer whose extensions hold the
mark alone takes that map rather than a new one (`page::carried_from`); nothing else of the
failed answer's is carried. Against main `a138e2391` the router's `404` costs 1,152
instructions a request at `30cadaaeb` (19,257.6 against 18,105.5, each in every run; `custom`
1,153, medians 19,576.6 against 18,423.4) and the plain page 111 (16,509.6 against 16,398.6), the `404` 367 less than
the same head without the move (19,625.0; by function, `hashbrown`'s insert, rehash and drop,
`malloc` and `free`). Taking the map before the page is drawn kept it in the request's
future across that await and cost the plain page 12 (`memcpy`), so it is taken once the page
is drawn. In this Choice's own harness (step 2's, ported to the API of today's `App`), against
axum's router at `7e897bd68` in the same container, the PR's head counts a page's `404` at
17,417 against axum's 19,980 and an API's `404` at 11,932 against 14,101 (main `a138e2391`:
16,284 and 11,128), a page 12,991, one with a middleware 13,208, an API request 11,882 and an
unstaged route 6,474 against 21,216, 21,465, 15,726 and 8,479: fewer than axum's on each of
these, so Revisit when is not met by them. Card-market's item page and its JSON, which step 2
also counted, were not counted again: this conclusion is about the six shapes counted, and
the two left are neither met nor cleared by it until they are counted against a comparable
axum run.

Request Cost now counts an error page three ways, and the app's error page in place of a
failure marked as one visitor's (another Corten app's, relayed by a middleware) or as having
drawn a submit key takes that failure's map too, emptied first. `d7ba133c9f` made that page
keep the mark, which had cost two allocations a request: counted by hand, `error-page-relayed`
makes 54 at `d666701dc2`, which lost the mark, 56 at main `55ec86b1ee` and 54 at `0a927b5e60`,
in 43,546, 45,441 and 45,228 instructions. The other two cases and the router's `404` with that
page (a scratch case, not in the kit) cost 12, 12 and 7 instructions more at `0a927b5e60` than
at `55ec86b1ee` (26,120, 27,291 and 22,260), with as many allocations.

Stands on: platform (RFC 9110 9.1: an origin server SHOULD answer `501` to a method it does
not recognize or implement, and every server implements `GET` and `HEAD`; 15.5.6: `405` is
for a method the server knows that the target resource does not support, and MUST carry
`Allow`; 15.6.2: `501`, which requires no `Allow`; and 9.1 again, a method's name is
case-sensitive; migration step 1); reasoned (Corten's HTTP/1 encoder, `h1::head::write`,
writes `Content-Length` from the body's exact size where the status allows a length and the
answer is framed by none other, held on the wire by the dispatch suite's `HEAD` case and
`tests::the_server_writes_an_answer_s_length_from_its_body`); platform (hyper 1.12.0's
encoder, the test-only reference, read in its `proto/h1/role.rs`, wrote it from the body's
exact size for an answer without the header, to an HTTP/1.0 client too, and left it off a
`1xx` and a `204`, as RFC 9110 8.6 requires, off a `304`, which 8.6 allows only its
`200`'s, and, for an HTTP/1.1 client, off an answer with `Transfer-Encoding` (an HTTP/1.0
client, which reads no chunks, was sent the length and no `Transfer-Encoding`));
measured (callgrind, release, glibc's allocator, in a Linux container on Docker Desktop,
the lean catalog page of `bench/catalog` over one kept-alive connection, a run of 1,300
requests less one of 300, three runs of each build with the builds taking turns: 44,134
instructions a request with the router setting `Content-Length`, 44,121 to 44,143, and
43,331 with the length left to the server, 43,289 to 43,333, with 22 calls to `malloc` a
request with the router setting it against 20 without; and `perf stat` on the same two
builds in the same container under `wrk` with 64 connections, the server on one CPU and
the load on three others, ten rounds with the builds taking turns: 116,559 cycles a request
at the median with the router setting it and 110,507 without, but the difference within a
round was a median of 1,689 fewer, its quartiles 8,949 fewer and 1,157 more, lower in 6
rounds of 10, so the cycles do not tell the builds apart and the count does; no script in
the repository drives either run); bet (no app serves `corten::Router` by a server that
leaves the length of a body of known size unsaid; nothing here has counted what serves
Corten apps; at the time Corten's loop used hyper's HTTP/1 server); reasoned (Corten's
encoder now supplies the exact length, [Choice 78](078-own-http1.md)); platform, an accepted
cost (migration step 1, the docs as
read on 2026-11-13: a CloudWatch alarm on CloudFront's `5xxErrorRate` counts every `501`,
since the metric has no dimension but `DistributionId` and `Region`
([Types of metrics for CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/programming-cloudwatch-metrics.html)),
and Cloudflare's Origin Error Rate notification filters only by domain and sensitivity and its
Advanced Error Rate notification by status code and IP address
([Platform Notifications](https://developers.cloudflare.com/notifications/notification-available/));
Cloudflare's Monitors run a SQL query with filters by field
([Monitors](https://developers.cloudflare.com/notifications/monitors/)), but the pages read do
not say whether `events.httpRequests`, the dataset their example queries, carries the method
(a dataset's columns are listed by an authenticated introspection call,
[Datasets](https://developers.cloudflare.com/analytics/sql-api/datasets/)), so a monitor by
method is a built-in route not verified here; the method is in their access logs, CloudFront's `cs-method`
([Standard logging reference](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/standard-logs-reference.html))
and Cloudflare Logpush's `ClientRequestMethod`
([HTTP requests](https://developers.cloudflare.com/logs/logpush/logpush-job/datasets/zone/http_requests/)),
so an operator who wants these out builds the alert from logs or from the app's metrics);
platform, an accepted cost (migration step 1, the docs as read on 2026-11-13: a client that
retries every 5xx by default retries the router's `501` where it did not retry the `405`:
Polly's `HandleTransientHttpError` handles 408, any status of 500 or more and
`HttpRequestException`
([HTTP client integrations](https://www.pollydocs.org/community/http-client-integrations.html)),
as Polly.Extensions.Http's `HttpPolicyExtensions.HandleTransientHttpError` does
([README](https://github.com/App-vNext/Polly.Extensions.Http/blob/master/README.md)), and the
retry strategy of Microsoft.Extensions.Http.Resilience, which its standard handler uses,
handles 408, 429 and 500 and above by default
([HttpRetryStrategyOptions constructor](https://learn.microsoft.com/en-us/dotnet/api/microsoft.extensions.http.resilience.httpretrystrategyoptions.-ctor),
[Build resilient HTTP apps](https://learn.microsoft.com/en-us/dotnet/core/resilience/http-resilience));
each lets its caller say which answers to retry, and a retried `501` costs the client its
retries' delay and the server a cold answer, not a different outcome);
reasoned (migration step 1: with the request's method and status, as access logs and an app's metrics
carry them, an operator can tell the router's `501` from the app's own, since the app's
routes serve a short list of methods and a scanner's are outside it; RFC 9110
sets no order among its errors, so the path is matched first and an unknown URL keeps the
app's `404` page, which says more about a mistyped address than a `501`; and `OPTIONS` is
always one the app implements because its caller asks what a resource allows, which the
`405`'s `Allow` answers and a `501` would not); reasoned (the mark is checked against the
`501` only when it is there, so the counts below hold for every request but that `501`,
whose check is one comparison on a cold path); measured (callgrind, release, glibc's allocator, the run of 1,200
requests less the run of 200 over 1,000 in process, three runs of each build alternating,
every run within 2 of the others, on `8b02835d` and on it with migration step 1's `501` and its
marker, in a harness outside the repository: a page route 17,403 instructions against
17,585, the 182 fewer all in glibc's `_int_malloc` and `unlink_chunk` with every function of
Corten's within 3; an unstaged route 7,023 against 7,022 and a page's `404` 21,991 against
21,988; a `405` 6,557 against 6,529 at an unstaged route and 22,352 against 22,323 at a page,
the 28 to 29 the method's second look costs; and `PROPFIND` as a `501` 6,978 against 6,623 as a
`405` at the unstaged route and 22,906 against 22,425 at the page, the marker's extension
map allocated on that cold path); measured (callgrind, release, three runs of each build with jemalloc and with
glibc, every run the same but the feed's, step 4 at `5548c97a` against step 3 at `67e7f5f5`, built with
feature `json`, in a harness outside the repository that answers the same JSON item by each
request shape, the dispatch suite unchanged: a staged page 478 fewer, every other request
within 24, a `POST` read by `Json` 14,165 against 14,574, a service of no framework 3,190 in
both; a `live` stream of 1,200 fragments less one of 200, over 1,000, 2,161 instructions an
event against 4,982; a feed's live event 7,553 to 7,561 against 7,525); measured (wall time,
in process, one CPU, jemalloc, seven runs of 200,000 requests each alternating the builds on
Docker Desktop, the same commits: medians within the runs' ranges for an API request, a page
and an unstaged route, and a JSON `POST`, whose runs overlap too, 2,694 ns against 3,372); measured (callgrind,
release, two runs, an earlier build of the live harness on the uncommitted tree: 4,451
instructions an event with the buffer grown from empty); measured (callgrind, release, on an
uncommitted variant with the body four words, without feature `json`, five runs with jemalloc and three with glibc, an API
request 384 more, its 404 246 and a page's 404 468, against step 3's 13,009, 12,170 and
18,093 in the same runs, with `memcpy` called 40 to 57 times a
request); reasoned (LLVM copies a move of up to 128 bytes on x86-64 with inline stores and
calls `memcpy` past it, and 144 is past it); measured (callgrind, release, five runs with
jemalloc and three with glibc, every run the same, Corten's handler traits against axum's, step 3 at its commit against step 2 at
`7bba1e2b`: staged requests 103 to 104 fewer with jemalloc and 153 to 167 with glibc, an
unstaged route and the 404s within 12; on uncommitted variants of it, one run each, the
request split inside the handler's future 62 more unstaged and about 60 more staged, and
`call_in` 29 more unstaged with staged requests moved 18); measured (callgrind, release, jemalloc and glibc, five runs each in process and
three over one keep-alive socket for card-market, Corten's router at `373a10f9` against
axum's at `7e897bd6`: every request above costs less, by 1,547 to 3,254 instructions with
jemalloc and 1,791 to 4,135 with glibc); measured (callgrind, release, three runs each, every
run the same, Corten's router at `8ddeaea2` against an uncommitted variant of it with the
stages written as combinators, the variant [Choice 28](028-fixed-stages.md) measured on axum's
router carried over: 92 to 367 instructions more a staged request with jemalloc, 16 to 298 with
glibc); measured (callgrind, release, five runs each with jemalloc and three with glibc, every
run the same, an unstaged route through its lane at `bfa20380` against its checks in its
handler at `8ddeaea2`: 7,003 against 6,932 in the app's routes and 7,068 against 6,982 in an
API's with jemalloc, 7,812 against 7,745 and 7,879 against 7,797 with glibc; an API request
13,110 against 13,120, a page route 18,288 against 18,298, one with a middleware 18,573
against 18,583, a staged route beside an unstaged one 18,299 against 18,323, and the 404s
12,167 and 18,099 against 12,171 and 18,091; on uncommitted variants, one run each, the lane
as a second boxed future 7,042 and the lane held by the router's future 6,877, with staged
requests 16 to 60 more; wall times, seven runs each in process with jemalloc, medians 859 ns
against 839 unstaged, 882 against 942 in an API's module and 1,989 against 2,066 for an API
request, every pair's runs overlapping by more than the difference); measured (callgrind, release, five runs each: an `unstaged` route in the app's
routes with its host check in a `route_layer` 9,230 (9,229 to 9,233) instructions a request against 8,479 with its checks in the handler, both
with jemalloc, against main `c65c10ec`); measured (callgrind, release, five runs each, the
prototype at `7cea4970` on the branch `codex/pipeline-prototype`, not yet pushed or merged, its
result files in `prototypes/pipeline/results` there, against axum 0.8.9 and Corten at `f4d340c3`: 5,393 against axum's
8,508 for one JSON request in process through a router with no stages, 9,493 with every
default stage against Corten's 17,336, and over a loopback socket 12,485 against 15,904;
whole pipelines, not the router alone, and the prototype's defaults do less than Corten's: no
error page, tag, compression or layout reads); measured, one pair of runs (functions named for
axum, tower or matchit 1.7% of the item page's user instructions, 2.5% with their code inside
Corten's, the item's JSON 3.8%, on `b79a6b23`); platform (hyper 1.12 reads and writes
HTTP/1.1, matchit 0.9.2 matches paths ([Choice 48](048-matchit.md)), and `http` 1 is the type hyper and its clients share);
platform (rustc names the argument no request can fill for one impl per arity, where one impl
over every axum `Handler` did not); reasoned (the dispatch suite reads only the wire, so it
holds a router of Corten's to what axum does without naming either); measured (the partial
HTTP/2 weighing at `1a8adcb5f`, driver correction `70e523f3b`, against `ecbef5eb`:
three alternating differential callgrind runs per variant, 59 dependencies off and 67 on,
eight direct-TLS tabs live in Chromium and Firefox, and a zero-window send resumed after
500 ms with 100 ms configured, as [HTTP/2 evidence](../../bench/http2/README.md) records);
reasoned (the open-sibling header probe matches HTTP/1.1's busy-watch contract, while
`watch.take()` in the prototype loses the return to idle); reasoned (hyper
1.12.0 can finish the body while h2 0.4.20 still has queued data, so body polls and drop
alone do not tell Corten that a stream made progress or completed); measured
([follow-up raw TLS cases](../../bench/http2/README.md#follow-up-results), three rounds
on the publish-age-checked lockfile, repeating every earlier pass and failure:
h2's active count preserved the idle bound where Hyper's service count did not, and a
byte-consumption watch preserved the send bound on these cases where body polls and drop
alone did not; the passing candidates were tested separately, with
[Callgrind medians](../../bench/http2/README.md#follow-up-cost) off to on of 25,940 to 26,721
instructions per page for the direct h2 count and 5,043 to 5,696 per event for buffer
tracking); measured ([combined probe](../../bench/http2/README.md#combined-results) at
`a8431b062`, three rounds at 100 ms in one Linux container with the paused reader's
receive buffer capped at 128 KiB: all 17 combined cases passed, every stall closed in
105.6 to 116.4 ms and the socket watch expired 154 to 165 ms after its request; uncapped,
two of six rounds missed only the socket case, one with no socket timeout reported
within the 500 ms window and one with no socket timeout at all, and a sampled uncapped
run's receive buffer grew to 632,943 bytes (about 618 KiB) with the watch firing after a
103 ms wait, 514 ms after the request; Callgrind medians off to on of 26,142 to 27,939
instructions per page and 4,179 to 5,115 per event, three rounds each, not against
HTTP/1.1); measured ([steady reader control](../../bench/http2/README.md#steady-reader-control)
at `ec476a9f6`, seven rounds of the combined suite at 100 ms with the cap: the 17 earlier
cases passed every time, but a client reading at least 16 KiB every 20 ms received the
whole answer in six rounds and was closed in one by the socket watch on a `flush` pending
for 100 ms, a false close, so the combined evidence does not yet include a socket watch
that leaves steady readers open; a TLS flush pending while records drain and a capped
receive window reopening only in large steps both fit, each reasoned, not measured on the
probe; the first has since been measured on shipping HTTP/1.1 over tokio-rustls, which cut
such a reader until the send timeout's wait started over at each report of room, and a
slower reader that takes its bytes in bursts is still cut at a 2-second timeout
(Protocol, item 2 above));
reasoned (the examples and starter do not install a tower layer, but the Chase Sets pilot
starts a tracing span in one, names it in matched-route middleware and records the final
status in the layer; separately, [card-market's tests](../../examples/card-market/src/app.rs)
drive the router as a service; a standalone server needs no new request or service trait,
and App's router need not repeat the transport-only target check);
measured (callgrind on x86-64 Linux, a connection that asks one request of a bare service,
median of three: 14,094 instructions on tokio's listener, 14,211 on one of the program's
around it and 15,958 through a channel from a loop of the program's); measured (cycles of
`GET /live`, a stream of one fragment, on a router's `Server` with a stop of its own, against
`1970c8c130`, at 1, 2, 4, 8 and 16 per-core workers: +3.68% to +12.59% with one signal for
all of them, at `01d93d2f10`, and +0.52% to +1.25% with a copy for each thread, at
`850adf7b09`; medians of 12 pairs on one host of 32 processors, one placement of each build,
so a diagnostic and not a gate);
value (fast and proven fast, Value 1; one way to serve HTTP and match typed routes, Value 5;
small surface, deliberate dependencies, Value 6; correctness before speed,
which is why the dispatch suite comes first and an opt-in protocol must not silently
weaken a security bound even though the no-proxy live app already fails).

Revisit when: ordinary middleware can cover the whole-request uses above or a breaking
change in tower's traits would reach apps (revisit the tower edge); a program needs to serve
a connection at a moment of its own choosing, not in the order its `Listener` gives them, or
pays for the channel where connections carry one request each; a single connection
entry point is needed independently of listener ownership, or the standalone target check
can replace App's check with identical refusals and no extra work; a router of Corten's
cannot pass the dispatch suite without changing a case
(other than the deliberate `501` and empty-segment changes migration step 1 records), or
counts more than axum's on any request measured in step 2 (that step then waits, and this
Choice says why); a `Response<Body>` grows past 128 bytes (step 4); Corten's server uses an
encoder other than its HTTP/1 encoder ([Choice 78](078-own-http1.md)), or that encoder stops
writing a length an answer needs from the body's size (the wire test
`tests::the_server_writes_an_answer_s_length_from_its_body` checks it): the router then sets
the length again unless the sender is shown not to need it. When an app serves a `Router`
with another library, that server writes the length ([the app guide](../guide/app.md)). For
HTTP/2, the proxy decision reopens when an app with live streams is shown that cannot put an
HTTP/2 proxy or CDN in front, or when that proxy is measured to cost an app more than a second
connection loop costs Corten. An opt-in path must then pass the 18
[combined controls](../../bench/http2/README.md#combined-results), steady reader included, in 10
consecutive rounds with zero failures. The probe failed that reader in 1 of 7 rounds, and
later traces of the failure saw TCP accept no bytes during the wait that cut it
([#1686 HTTP/2 in corten::serve: show the idle and send bounds together with the socket watch on one opt-in path](https://github.com/corten-run/corten/issues/1686)),
so its send timer needs a design before a rerun. An upstream header-block timeout
([hyperium/h2 #928 Proposal: enable an HTTP/2 header-block read timeout](https://github.com/hyperium/h2/issues/928))
settles the header half only. The historical open-sibling case is a control, not a demand
for a stronger header guarantee. Shipping then still needs shutdown with open streams,
reset-flood and resource checks, decoded head limits, explicit h2 Upgrade refusal and
HTTP/1 WebSocket fallback, full three-engine TLS smoke, and the enabled path's cost
against HTTP/1.1.
HTTP/3 also waits for a stable `h3` and a need beyond this cap. A new protocol stays below
the vocabulary in 3 and leaves 4 to 7 as they are.
The `501` itself (migration step 1) is reopened when a named client or tool is reported
failing on these `501`s where it handled the `405`, in a way no documented setting of it
avoids. A retry policy that retries every 5xx and a 5xx alarm that cannot filter by method
are known and accepted (Stands on): the one can be told which answers to retry and the other
replaced by an alert built from access logs, so neither alone reopens it.

Last checked: 2026-12-30, the three listeners' counts, recorded at `18ce2df602`; 2026-12-29,
a stream's wait on its server's stop, at `01d93d2f10` and `850adf7b09` against `1970c8c130`;
2026-12-23, at `0a927b5e60`, the error page's instructions and allocations, by
`bench/request-cost`'s `error-page` cases (callgrind, by hand); 2026-12-22, at `0561029779`,
`Cargo.lock` for HTTP/2: no `h2`, and `hyper` only as a dev-dependency of `corten`;
2026-12-16, at `bc8818d14f`, the 128-byte bound in `response.rs` against
`http` 1.6.0: the answer still holds its header map inline, but the map now boxes its
extra values and collision state together on demand;
2026-12-12, at `adf98acb65`, an unsized stream that declared a `Content-Digest`
trailer kept its data and its trailer frame without a coding; 2026-12-11, at `960704ec3`, API and page error-media tests cover repeated `Content-Type`
fields and the replacement `HEAD` length; 2026-12-11, at `ba3491d8a`, tests cover case, charset, lookalike subtypes and
pending trailers. The native HTTP/1 loopback with gzip negotiation preserves an app's
transfer coding in [#2556 Match failure media types by their full type](https://github.com/corten-run/corten/pull/2556);
2026-12-10, standalone loopback tests (including `BoxCloneService`), and
App's release parser, concrete router call and shared shutdown wait, at `08409a5f7`;
2026-12-10, the code and tests at `1660a54193` in the final head of
[#3049 Bind planned JSON reads at startup in App](https://github.com/corten-run/corten/pull/3049/commits):
a scoped middleware runs on the native router and sees real headers, and the stored,
fallible and dev-mode answers do not take the plan;
2026-12-08, step 2 and the native service edge in `crates/corten/src/app.rs` at `211d98fd0`;
2026-11-05, the split by crate on `b79a6b23`, recorded at `0154ac63`; 2026-11-06,
the `original-uri` runs on `fa597483`; 2026-11-06, rustc 1.99.1's error for an argument no
request fills, held by `crates/corten/tests/handler_message.rs` at `84d33d0b`; 2026-11-08,
the prototype's runs (`prototypes/pipeline/results/round4.tsv` and `round4-socket.tsv`),
the prototype at `7cea4970`; 2026-11-09, the `route_layer` runs, on an uncommitted variant of
`3452790a` with the host check and the API's JSON in a `route_layer`; 2026-11-09, the
dispatch suite on axum 0.8.9, hyper 1.12.0 and matchit 0.8.4, at `599c302a`; 2026-11-09,
Corten's router against axum's, at `373a10f9`, with the suite unchanged; 2026-11-09, the
stages as combinators on Corten's router, on the uncommitted variant of `8ddeaea2`, and the
unstaged route's lane, at `bfa20380`, with the suite unchanged; 2026-11-10, Corten's handler
traits (step 3) at `6d78a069` against step 2 at `7bba1e2b`, with the suite unchanged;
2026-11-10, axum gone (step 4) at `5548c97a` against step 3 at `67e7f5f5`, with the suite
unchanged; 2026-11-09, the lane boxed
as a second future and held by the router's future, uncommitted variants of `8ddeaea2`, and
the `laned` variant of `fa0b1525`; 2026-11-12, the dispatch suite with its one case changed
for RFC 9110 9.1 (the `501`), on `794e6c7f` and on it with that change; 2026-11-13, RFC 9110 9.1, 15.5.6 and 15.6.2 as Stands on cites
them, and the seven requests Stands on counts for the `501`, on `8b02835d` and on it with
the `501` and its marker; 2026-11-13, CloudFront's and Cloudflare's metric, alert and log
pages as Stands on cites them, read for migration step 1 with main at `c3d455a1`; 2026-11-13,
Polly's, Polly.Extensions.Http's and Microsoft.Extensions.Http.Resilience's retry defaults and
Cloudflare's Monitors and SQL API datasets pages as Stands on cites them, read for migration
step 1 with main at `f12d3daa`; 2026-11-13, hyper
1.12.0, hyper-util 0.1.21 and h2 0.4.20, prototype `1a8adcb5f` and driver `70e523f3b`
against `ecbef5eb`, with the corrected watch semantics read in `watch.rs` and `app.rs`,
and the untried connection-level alternative distinguished from the measured send stall;
2026-11-13, matchit 0.9.2's matching and insertion source read and the dispatch suite's
17 tests passed with empty parameters refused ([Choice 48](048-matchit.md)); 2026-11-14,
the same dispatch suite passed in the merged workspace's full debug tests at `66cb2936e`;
2026-11-18, the deployment guide's rows counted again at `83da31ef1`, with its thirteenth
(what a proxy passes on for a page's tag and its `304`): ten are proxy-specific;
2026-11-18, hyper 1.12.0's send loop and h2 0.4.20's active count and send queue read
against Corten's `Answered` at `e927c2463`, then exercised in the
[standalone TLS probe](../../bench/http2/README.md#follow-up-results); 2026-11-19,
the same probe rerun with bytes 1.12.1 and smallvec 1.16.5 in its lockfile, three wire
and Callgrind rounds per mode; 2026-11-19, hyper 1.12.0's HTTP/1 encoder read for the
`Content-Length` it writes, each answer the socket test asks for seen on the wire before
and after, and the lean catalog page counted under callgrind and under `perf stat` with
rustc 1.99.1, on `0aef5330c` and on it with the router leaving the length to the server;
2026-11-20, the probe's combined mode at `a8431b062`
with getrandom 0.4.3 and r-efi 6.0.0 in its lockfile, three wire and Callgrind rounds,
and one round of each isolated mode with the same dispositions; 2026-11-20, the steady
reader control at `ec476a9f6` on the same probe build, seven rounds with one false close;
2026-11-20, the send timeout over tokio-rustls 0.26.6 through `serve_wrapped` against plain
HTTP, steady readers at three rates, before the wait started over on each report of room
(five rounds each at `4bf5b1e78`, and three of the 2-second case at `efdb1df36`, whose
crates are the same) and after (five rounds each at `ee411b38e`), recorded at the commit
that adds this entry, and the gaps between the socket's reports of room traced in two of
the 2-second case's rounds each, plain and TLS, at `ee411b38e`; 2026-11-20, the 2-second
case at `5596df8b5` with the reading pattern varied, five rounds each: even 2 KiB reads
every 125 ms from the socket over TLS and plain kept, tokio-rustls cut, 16 KiB a second
over plain cut, `curl --limit-rate 16K` (7.88.1) over plain and TLS cut; 2026-11-22, the
router's `404` with and without an error page of the app's under callgrind (release,
jemalloc, three rounds alternating the builds, every run within 2 of the others) at
`d9dbf11d2` and `7935404da` against main `e7e89add8`, and at `d7404206d` against main
`a0eeeacca`, and at `4630a2ff2` against main `cf4435c91` (every run within 1.5 of the others),
and with the named post's `400` at `402a11a08` against main `56e9b6b66` and `2e8d9bafc`
(main six runs, every run within 2.4 of the others), and a named post by function against
`2e8d9bafc`; 2026-11-22, the router's `404`, with and without the app's error page, and the
named post's `400` at `696d96a71` against main `153be9116` and `f02560816` (three rounds
alternating the three builds, every run within 1.5 of the others), and the `404` and the
`400` by function against `f02560816`; 2026-11-22, the same and the `400` with the CDN
headers at `57f2138a4` against main `7a275ef15` (three rounds alternating the two builds,
every run within 2.2 of the others), and the `400` with the CDN headers by function against
`696d96a71`; 2026-11-22, the router's `404`, with and without the app's error page, and the
named post's `400`, with and without the CDN headers, at `2960a7abe` against main `63e7c3314`
(three rounds alternating the two builds, every run within 1.5 of the others), and the `404`
and the `400` by function against that main; 2026-11-22, the router's `404`, with and without
the app's error page, and the plain page at `30cadaaeb` (round 11's head), with and without the error page
taking the failed answer's map, against main `a138e2391` (three rounds alternating the
builds, every run within 2 of the others), and by function; 2026-11-22, a page's and an API's
`404`, a page with and without a middleware, an API request and an unstaged route in step 2's
harness at that head and that main against axum's router
at `7e897bd68` (jemalloc, three rounds alternating the three builds, every run within 16 of
the others); 2026-11-23, the router's `404` (the default error page) and the plain page at
`ef2c15eb8` (round 12's head) against main `04530f7e0` (its code as at `a02c81e86`, with the
head's probe; three rounds alternating the two builds, every run within 1.2 of the others):
the `404` 1,146 more (19,144.6 against 17,998.5), the plain page 105 more (16,384.6 against
16,279.7); 2026-11-23, the same two at `6fb4c7fcc` (round 13's head) against that main built
again (three rounds alternating the two builds, every run within 0.1 of the others): the `404`
1,180 more (19,158.6 against 17,978.5), the plain page 104 more (16,399.6 against 16,295.6);
2026-11-23, the same two at `ee2d8f7f0` (round 14's head) against main `a01dd5109`, which it
merged (three rounds alternating the two builds, every run within 1.2 of the others): the
`404` 1,156 more (19,154.6 against 17,998.5), the plain page 104 more (16,383.6 against
16,279.6); 2026-11-23, the same two at `2dc94faf2` (round 15's head) against main `14126d2a8`,
which it merged (three rounds alternating the two builds, every run within 0.3 of the others):
the `404` 1,180 more (19,155.6 against 17,975.6), the plain page 104 more (16,396.6 against
16,292.6); 2026-11-23, the same two at `b5f02010b` (round 16's code) against main `6f1bbf055`,
which it merged, and round 15's head `d2f6c8731` (three rounds alternating the three builds,
every run within 0.1 of the others): the `404` 1,177 more (19,155.6 against 17,978.5; round
15's head 19,155.5), the plain page 126 more (16,421.6 against 16,295.6), 25 more than round
15's head (16,396.6), all of it `cache::settle` looking for round 16's `Personal` mark;
2026-11-23, the plain page at `75a353e3f` (round 17's code) against round 16's head `0f91c708d`,
built with Rust 1.100.0 (three rounds alternating the two builds, every run within 1.8 of the
others): 2 fewer (16,400.6 against 16,402.7), and the `404` was not counted again, as round 17 does
not change its path; 2026-11-25, the
answer head Corten's own HTTP/1.1 connection writes read against hyper 1.12.0's encoder, and
`tests::the_server_writes_an_answer_s_length_from_its_body` passed on hyper's connection and
on Corten's own, at `596a8a353`; 2026-11-29, the examples and starter at `dfc2ea497` and
the [pilot's trace implementation](https://github.com/chase-sets/chase-sets/blob/df07713193ddf8c6bc54d3933e892ccd07111ed3/deployables/corten-pilot/platform/src/telemetry.rs#L218-L291)
and [app that installs it](https://github.com/chase-sets/chase-sets/blob/df07713193ddf8c6bc54d3933e892ccd07111ed3/deployables/corten-pilot/marketplace/src/app.rs#L1998-L2003)
at `chase-sets/chase-sets@df0771319`.
