# What a request costs the server, over a socket

For HTTP/1.1 connection turnover under ordinary traffic, use the
[JSON transport comparison](../json-api/README.md#optional-transport-comparison).
It counts successful responses, CPU, latency and actual requests per connection; this
probe instead explains an individual request's instruction, allocation and idle-memory cost.

Three numbers for a change to the request path
([CONTRIBUTING.md](../../CONTRIBUTING.md#pull-requests), Pull requests, item 2), each read from a
small Corten app, the [probe](probe/src/main.rs), built against the commit being measured:

1. Instructions a request, counted by callgrind. Kept-connection cases count the serving
   thread's work. Turnover cases count all probe threads, including accepting and closing the
   socket and the clock's cleanup, except for the [upload cap's connection task](#how-a-number-is-read).
2. Allocations a request: calls into the allocator, from the same callgrind profile.
3. Memory idle connections hold: growth in allocator live bytes after one request, after three,
   or before any byte. The same run also reports resident growth; it does not decide the gate.

Nothing here is part of the workspace or of `corten`. The scripts use Node's standard library
and a POSIX shell. The Linux allocator byte and native syscall diagnostics both require
Python 3. The syscall diagnostic also requires strace.

## Which tool for which number

| Tool | What it runs | What its count holds |
| --- | --- | --- |
| [`crates/corten/tests/router_cost.rs`](../../crates/corten/tests/router_cost.rs) | The router in process, called with `oneshot`: no socket, no connection | Routing, the stages, the handler and the answer's body. Not reading or parsing the request, the connection's task, timers, or writing the answer. Use it for a change inside the router. |
| This kit | The probe as a server under callgrind, with one kept connection or one connection a request | The whole request too: the read, the parse, the connection, the router, the write. The handlers do nearly nothing, so a connection change is a large part of the count. The kit can compare named commits, write 16 requests at a time, and measure allocations and idle connection memory. Use it to compare two commits on a change to the connection or to anything a request passes on its way in or out. |
| [`bench/fullstack/count.mjs`](../fullstack/count.mjs) | A catalog app's container under load, counted by `perf stat` | User and kernel instructions and cycles of the catalog's item page or JSON. Use it when the change is exercised by those routes, and for cycles. |

The optional per-crate and per-default tools are retired. Use this kit for total request
cost or the [paired counter](../fullstack/README.md#the-catalog-count-and-its-aa) for
catalog changes. Neither isolates a crate or the cost of removing a default.

Callgrind counts user-space instructions only: it does not see the kernel. A count from this kit
reads work, not speed: it decides a change item 2 has counted, and of one it has measured
item 2 asks for cycles under load as well, which this kit does not give.

To count a rendered router `405` in process, use the same `router_cost` test binary with
`--ignored --exact rendered_method_refusal_cost`: `ROUTER_REQUESTS=1200` and again with
`ROUTER_REQUESTS=200`. Subtract the totals and divide by 1,000. This sends `OPTIONS` to a
matched staged GET route, checks one `Allow: GET,HEAD` line and a rendered HTML error page,
then reads each counted answer's body to completion. Use the same fixture source on both
commits. This measures neither an early refusal nor socket work or latency. Report the default
staged GET (`--ignored --exact request_cost`, with `ROUTER_TARGET` unset) alongside the 405.
Do not subtract that GET's count from the 405: the two cases do different work.

For a middleware that returns another router's HEAD, build the all-feature release library
tests and count `--ignored --exact tests::cache::relayed_head_cost` with the same two
`ROUTER_REQUESTS` values. Set `EXACT_HEAD=1` for an exact-size unheld event stream or leave
it unset for an unsized stream. Leave `HEAD_ROUTE` unset for two staged routers, or set it to
`outer` for coding only at the outer router, `direct` for one staged router, or `held` for
the direct held-text control. All offer gzip; none includes writing the wire head.

## The cases

Each case measures one request unless the table names a request pair. The `api` and `pages`
configurations keep every `App` default
unless a case asks for Corten's own connection or access logging. The former has an API and no
pages; the latter has pages and no API. The `public-page` configuration serves the same document as `pages` at the
same address, but the handler returns `Public<HtmlResult>` and `kept_answers(0)` disables the
store. Each request therefore measures public-page handling, not a cache hit. All configurations answer
to the names an app answers to by default (`localhost`, a name under it and IP addresses) but in
the cases with `-any` in their name, where the probe is started with `HOSTS=*` and answers
to any host. A `HOSTS` in the environment the kit is run in never reaches the probe.

| Case | Configuration | Request | Answer |
| --- | --- | --- | --- |
| `get` | `api` | `GET /baseline11?a=1&b=2`: a staged route, typed query parameters in, a body reader, a short `String` out | `3` |
| `text-planned` | `planned-text` | The same GET with only `Host`, but to an API whose handler reads only the typed query | `3` |
| `text-planned-cookie` | `planned-text` | The same request with `Cookie: probe=1`, which the plan admits: the handler cannot read it and the answer is the same for every caller | `3` |
| `words-deadline` | `words-api`: an API with no allowed origin and no middleware | `GET /wait?a=1&b=2` with only `Host`, to a route whose handler waits once (it yields to the runtime) and, where the commit has the words, says `without(deadline)` | `3` |
| `words-compression` | `words-api` | `GET /coded?a=1&b=2` with a browser's `Accept-Encoding`, to a route that, where the commit has the words, says `without(compression)` | `3`, not coded |
| `words-origins` | `words-cors`: an API that names one allowed origin | The `get` request, with no `Origin` and a handler that reads only the typed query, to a route that, where the commit has the words, says `without(allowed_origins)` | `3` |
| `words-write` | `words-write`: an API that names one allowed origin, with a route tree of its own | The `post` request, with no `Origin` and a handler that reads the typed query and the body as a `String`, to a route that, where the commit lets a write name the stages it goes without, says `without(allowed_origins)`: with the word it takes the planned write, which an API that names an origin gives none of its routes | `23` |
| `words-error-pages` | `words-pages`: an app without an API | The `text` request, to a route that, where the commit has the words, says `without(error_pages)` | `ok` |
| `relay-client` | `relay`: an app without an API | `GET /old`, to a route that reads the visitor's address with `ClientIp`, writes it in the headers it would pass on, and answers a `Relay` made in the probe: no other server is asked | `127.0.0.1`, `Cache-Control: private, no-cache` |
| `relay-unchecked` | `relay` | `GET /left/account/orders` with `Cookie: session=1`, to an `any` relay of every path under a prefix that, where the commit has the word, says `unchecked_origin`: the path is also read as the server behind may read it | `session=1`, `Cache-Control: private, no-cache` |
| `relay-unchecked-post` | `relay` | `POST /left/account/orders` with `Cookie: session=1` and the body `20`, to the same relay: where the commit has the word, the cookie is also held from the app's code until the handler has it | `session=1`, `Cache-Control: private, no-cache` |
| `server-tower-get` | `server-tower`: a tower service of the probe's own on `Server::serve_on`, with no `App`; it reads nothing of the request | The `pipeline` request | `ok` |
| `server-router-get` | `server-router`: the `api` configuration's router, taken out of its app with `App::router`, on `Server::serve_on` | The `get` request | `3` |
| `server-app-get` | `server-app`: the `api` configuration's app on the server it gives, `app.server().serve_on(listeners, app, stop)`, where the commit's Corten has `App::server`, and on `serve_on` where it has not | The `get` request | `3` |
| `server-alone-get` | `server-alone`: the `api` configuration's routes with no app, `Router::of(Policy::new())`, on `Server::serve_on`, where the commit's Corten has it, and `server-app` where it has not | The `get` request | `3` |
| `floor-get` | `server-floor`: one handler that answers `ok`, `corten::service`, with `stage::Floor` around it, on `Server::serve_on`, where the commit's Corten has them, and `server-app` where it has not, whose `unstaged` route gives the same answer | The `pipeline` request | `ok` |
| `layer-get` | `api-layer`: the `api` configuration's app inside a tower layer that does nothing (`App::layer` with `tower_layer::Identity`) | The `get` request | `3` |
| `middleware-get` | `api-middleware`: the `api` configuration's app, whose API has one middleware that passes each request on (`Api::middleware`) | The `get` request | `3` |
| `error-page` | `error-pages`: an app whose handlers fail, with an error page | `GET /failure`, whose handler's failure says nothing of caching | `500`, the app's error page, `Cache-Control: private, no-cache` |
| `error-page-private` | `error-pages` | `GET /private-failure`, whose handler's own failure says `Cache-Control: private` | As `error-page` |
| `error-page-relayed` | `error-pages` | `GET /relayed-failure`, which a middleware answers with another Corten app's failure: that app is in the same process and its own middleware read a `Caller` | As `error-page` |
| `get-10`, `get-10-own` | `api`, with `App::own_http1` off and on, respectively | As `get`, but HTTP/1.0 with `Connection: keep-alive`, one request at a time on a kept connection | `HTTP/1.0 200 OK`, `Connection: keep-alive`, `Content-Length: 1`, `3` |
| `get-log` | `api`, with `App::access_log(true)` and `App::own_http1` off | As `get` | As `get` |
| `get-10-log-own` | `api`, with `App::access_log(true)` and `App::own_http1(true)` | As `get-10` | As `get-10` |
| `post` | `api` | `POST /baseline11?a=1&b=2` with a two-byte `text/plain` body | `23` |
| `post-absolute` | `api` | `post` with an absolute-form target and a matching `Host` and `Origin`, no `Sec-Fetch-Site` | `23` |
| `post-fields` | `api` | `post` with `X-Request-Id` and `Traceparent` after `Host`, as a traced service client sends them: a `String` write whose request no planned write admits, so it counts the stages' body read whatever plan `post` takes | `23` |
| `post-api-key` | `api` | `post` with curl's `User-Agent` and `Accept` after `Host` and `X-Api-Key` after its type and length: a `String` write the planned write declines on `X-Api-Key`, a name off its list, from the connection's note of the names, before the plan is asked | `23` |
| `post-coding` | `api` | `post` with `Accept-Encoding: gzip, deflate`: a `String` write whose planned writer applies the stages' negotiated coding (the short answer remains below the compression threshold) | `23` |
| `post-chunked`, `post-chunked-own` | `api`, with `App::own_http1` off and on, respectively | Same route as `post`, with 123456789123456789 in 18 one-byte `text/plain` chunks | 123456789123456792 |
| `post-chunked-extensions`, `post-chunked-extensions-own` | Same as `post-chunked` | The same chunks with whitespace before a `probe=sample` extension on every size line, including the last | 123456789123456792 |
| `options-star`, `options-star-own` | `api`, with `App::own_http1` off and on, respectively | `OPTIONS *`, without calling a route | A bodyless 204 with the probe's `Allow`: GET, HEAD, POST, OPTIONS |
| `connect-tunnel`, `connect-tunnel-own` | Same as `options-star` | One authority-form `CONNECT` per connection to a probe without a tunnel handler, asking for close on both builds | A length-framed 501, `Not implemented.`, then EOF |
| `connect-portless`, `connect-portless-own` | Same as `connect-tunnel` | `CONNECT localhost` without the target port, asking for close | A length-framed 400, `Bad request.`, then EOF |
| `empty-leading-lines`, `empty-leading-lines-own` | Same as `options-star` | 34 CRLFs before a `get` that asks for close | Hyper: length-framed 200 with `3`; Corten: empty 400. Both close |
| `long-method-head`, `long-method-head-own` | `short-head`: `api` with a 300-byte request head limit | Exactly 300 method bytes, with no request-line suffix | Hyper: empty 431; Corten: empty 501. Both close |
| `short-method-head`, `short-method-head-own` | Same as `long-method-head` | A 20-byte method and an unfinished target, stopping at the 300-byte head limit | An empty 431 followed by close |
| `post-long-many-fields`, `post-long-many-fields-own` | Same as `long-method-head` | `post` with a 400-byte body, followed on the same socket by an over-limit method and too many fields | The kept POST's 200 and `23`, then Hyper's empty 431 or Corten's empty 501, then clean EOF |
| `post-long-method-byte`, `post-long-method-byte-own` | Same as `long-method-head` | The same POST, then the over-limit method with a control byte beyond the head limit | The same 200, then Hyper's empty 400 or Corten's empty 501, then clean EOF |
| `many-request-fields`, `many-request-fields-own` | Same as `options-star` | A GET with 101 fields, including `Host` | An empty 431 followed by close |
| `reset-own` | `api`, with `App::own_http1(true)` | One `get` per connection, then a client TCP reset after reading the answer | Length-framed `3`, without `Connection: close` |
| `unsendable-head-own` | `unsendable-head`, with `App::own_http1(true)` | `GET /unsendable-head`: an unstaged route returns `Content-Length: 3` with a two-byte body | No bytes, then clean EOF |
| `switch`, `switch-own` | `switch`, with `App::own_http1` off and on | `GET /socket` with a WebSocket handshake, once per connection | 101, `Connection: upgrade`, `Upgrade: websocket`, the expected `Sec-WebSocket-Accept`, `88 00` (an empty WebSocket close frame, hexadecimal), then EOF |
| `close`, `close-own` | `switch`, with `App::own_http1` off and on | `GET /socket` with `Connection: close`, once per connection | 200, `Connection: close`, length-framed `ok`, then EOF |
| `quiet-timeout-own`, `quiet-timeout-10-own` | `quiet`, with `App::own_http1(true)` and a 4 ms send timeout | `GET /wait` over HTTP/1.1 or HTTP/1.0, then close only the client's writing side while the handler stays pending | Bodyless 503 at the request's HTTP version, `Cache-Control: private, no-store`, `Connection: close` only for HTTP/1.1, then clean EOF; over HTTP/1.1, a build that probes a FIN ([Choice 78](../../docs/design.md#choice-own-http1)) sends one `100 Continue` before it, which the kit accepts on either build |
| `half-close-reply-own` | `fin-reply`, with `App::own_http1(true)` and the default send timeout | HTTP/1.1 `GET /wait`, then close only the client's writing side while the handler waits for the socket's EOF | Plain `200` with `waited`, one `Content-Length`, no `Connection` field, then clean EOF |
| `idle-feed-own` | `idle-feed`, Corten's native HTTP/1 connection | HTTP/1.1 `GET /feed`, then FIN after the opening chunk of an idle subscription | Chunked `200 text/event-stream`, exactly one `retry: 1000` frame and clean EOF without a terminating chunk |
| `abandoned-upload-cap-own` | `discard`, with `App::own_http1(true)` and a 4 ms send timeout | An HTTP/1.1 POST with `Expect: 100-continue`: send one byte to the handler, then 24 KiB to discard, without completing the body or sending FIN | One exact interim 100, then an empty 503 with `Cache-Control: private, no-store` and `Connection: close`, then clean EOF |
| `closing-drain-own` | `switch`, with `App::own_http1(true)` over plain TCP | `GET /socket` with `Connection: close`, then 128 queued GETs and FIN on that socket | One length-framed 200 with `ok` and `Connection: close`, then clean EOF |
| `tunnel-own` | `tunnel`: an app with `App::connect`, on Corten's native HTTP/1 connection | `CONNECT localhost:<port>`, once per connection | 200 with no framing and no `Connection` field, `open` from the tunnel's own work, then EOF |
| `body-reset-own` | `api`, with `App::own_http1(true)` | `POST /baseline11?a=1&b=2` with `Expect: 100-continue`, one byte of the declared 400, then TCP reset after that byte is read | One exact `100 Continue` before the reset; no final reply is expected |
| `stalled-offer-own` | `stalled-offer`, with `App::own_http1(true)` and a probe-only transport wrapper | Sixteen small numbered GETs, then FIN; the wrapper keeps the writer pending until it presents the read error | Sixteen whole 200s with bodies 1 to 16 in order, then clean EOF |
| `unstaged` | `api` | `GET /unstaged11?a=1&b=2`: the same answer from a route that says `unstaged` | `3` |
| `pipeline` | `api` | `GET /pipeline`: an `unstaged` route | `ok` |
| `text` | `pages` | `GET /text` | `ok` |
| `page` | `pages` | `GET /page` | A page of about 12 KB |
| `patch-cookie` | `cost-patch` | `POST /patch` with `Cookie: theme=dark` and `Corten: action`: a patch that sets a session cookie the browser did not have, as a sign-in does | The saved patch, exactly one `Set-Cookie` and `corten-cookies: changed` |
| `page-layout` | `cost-layout` | `GET /page` with `Cookie: session=1`: a full load whose layout reads a count for the caller beside the handler | The items page with `Count 7` in its layout and a name for whom it was read (`corten-callers`) |
| `page-public` | `public-page` | `GET /page` | The same page; requires a single `Cache-Control: public, max-age=60` and no `Age` (a kept hit has one even in its first second) |
| `page-prose` | `prose` | `GET /prose` | An Items page with four item descriptions escaped as HTML paragraphs |
| `prefill-f32` | `prefills` | `GET /prefill-f32`: a large stepped `f32` on a zero-based grid that needs a repaired spelling | HTML with the exact native prefill `335545.10` and its bounds |
| `prefill-f32-exact` | `prefills` | `GET /prefill-f32-exact`: a large `f32` already on that grid | HTML with the unchanged native prefill `335545.25` and the same bounds |
| `prefill-f64` | `prefills` | `GET /prefill-f64`: a stepped `f64` whose origin needs more places than its step | HTML with the exact native prefill `0.35` and its bounds |
| `media`, `media-stream` | `answers` | `GET /media` or `GET /media-stream`: `Media::new` or one chunk from `Media::stream_sized` | `application/octet-stream`, exactly `ok` (buffered) or `st` (streamed) |
| `json` | `answers` | `GET /json`: a `Json<i64>` answer | `application/json`, exactly `42` |
| `json-prose` | `prose` | `GET /json-prose` | `application/json`, the same four descriptions as an array of strings |
| `json-read-host`, `json-read-curl` | `json-read` API | `GET /read/7`, `Params` in and `Json<u32>` out, with only `Host` or curl 8.23.0's `User-Agent` and `Accept: */*` | `application/json`, exactly `7` |
| `json-read-nginx` | `json-read` API | The curl GET as the [deploy guide's nginx recipe](../../docs/guide/deploy.md#nginx) forwards it, constructed from the recipe rather than captured: HTTP/1.1 with `Host`, `X-Forwarded-For` and curl's two fields, no `Connection` or `Upgrade` | Same |
| `json-read-node` | `json-read` API | The same GET with Node 24.22.1 `fetch`'s seven fields, including `Accept-Encoding: gzip, deflate` | Same |
| `json-read-node-auth` | `json-read` API | The `json-read-node` head with `Authorization: Bearer probe` after its lines, as an authenticated app's `fetch` sends it: a credential the plan admits, sent last, after the compression offer and every other admitted name | Same |
| `json-read-node-apikey` | `json-read` API | The `json-read-node` head with `X-Api-Key: probe` after its lines, as an app that keys its API sends it: a name outside the plan's list, sent last, after the compression offer and every admitted name | Same |
| `json-read-browser`, `json-read-corten` | `json-read` API | Same-origin Firefox 159 `fetch` and Corten's `read()` request heads, including the browser's compression offer; `read()` adds `Accept: application/json` | Same |
| `json-read-identity` | `json-read` API | The `json-read-corten` head with only the encoding offer replaced by `identity`, as when a proxy asks the origin for identity | Same |
| `json-read-browser-cookie` | `json-read` API | The `json-read-browser` head with `Cookie: probe=1` after its lines: a credential the plan admits, sent last, after the compression offer and every other admitted name | Same |
| `json-read-api-key` | `json-read` API | The `json-read-curl` GET with `X-Api-Key: probe` after curl's fields: a name outside the plan's list that comes last, so the plan reads every field before it takes the ordinary stages | Same |
| `json-read-wide` | `json-read` API | The GET with fifteen admitted fields after `Host` (curl's two, `Accept-Language`, `Cache-Control`, `Pragma`, `Referer`, `Priority`, the four `Sec-Fetch-*` and three `Sec-CH-UA*` hints, `X-Forwarded-For`): more than a staged answer's twelve header slots, so each planned answer leaves the decoded map with its request and the next is decoded in a new one | Same |
| `json-write`, `json-write-origin` | `json-read` API | `POST /read/sum/7`, `Params` and a `Json<u32>` body `20` in and `Json<u32>` out, with `Content-Type: application/json` and a fixed length, and no `Origin` or a same-origin page's `Origin`: the write plan, behind the host and same-origin checks | `application/json`, exactly `27` |
| `json-write-cross-site` | `json-read` API | The same POST with another site's `Origin`, which the same-origin check refuses before any handler; the write plan answers it with the stages' refusal | 403 problem JSON |
| `json-write-cookie` | `json-read` API | The same POST with a session `Cookie`, which neither reader can read: the write plan admits it | `application/json`, exactly `27` |
| `json-write-api-key` | `json-read` API | The POST with curl's `User-Agent` and `Accept` before its type and length and `X-Api-Key: probe` after them: a name outside the plan's list that comes last, so the plan reads every field before it declines and takes the ordinary stages | Same |
| `json-write-browser` | `json-read` API | A same-origin browser `fetch` POST in Firefox's field order with the read rows' Firefox 159 fields, `Origin`, a session `Cookie` and the offer `gzip, deflate, br, zstd`: the planned stages negotiate the offer once, and the write plan answers (the body is below the compression threshold) | Same |
| `json-value` | `json-value` API | `POST /value/count` with `Content-Type: application/json` and a fixed length: a 7,295-byte document, an array of 17 records eight levels deep, read whole as `Json<serde_json::Value>` by a handler that reads nothing else: the write plan, behind the host and same-origin checks | `application/json`, exactly `17` |
| `json-compressed-own` | `planned-json`, Corten's HTTP/1.1 connection | `GET /json/50?m=1` with only `Host` and `Accept-Encoding: gzip, br`, to a buffered `Json<T>` handler in an API scope | Length-framed gzip (Brotli from a build before gzip took the tie, chosen as below), `Vary: accept-encoding`, exactly 50 decoded JSON rows |
| `rebuilt-json` | `rebuilt` | `GET /rebuilt-json`: the same handler behind middleware that rebuilds both messages without extensions | `application/json`, exactly `42` |
| `static-get`, `static-range` | `static`, real App embedded file, no encoding offer | GET a 3,520-byte VTT at an old version URL, whole or with `Range: bytes=157-1180` | 200 with the entire file or 206 with the exact slice and Content-Range |
| `static-match-range`, `static-stale-range` | Same as `static-range` | The same range with a matching or stale strong If-Match | 206 with the same slice, or empty 412 with no-store; the file's strong tag is checked, not masked |
| `static-match-range-pass` | Same file with pass-through App middleware | Same as `static-match-range`, through final representation selection | The same 206, fields and bytes |
| `static-match-unsatisfiable` | `static` | Matching strong If-Match with `bytes=4096-` | Empty 416, `Content-Range: bytes */3520`, no tag |
| `static-304-identity`, `static-304-zstd`, and each with `-pass` | `static` and `static-pass` | If-None-Match for the identity file or its dynamically coded representation with a zstd-only offer | Before capture, require the whole 200 with and without a stale validator, including decoded bytes and selected encoding; then require a bodyless 304 with a strong or weak file tag, respectively, an IMF-fixdate Date, and Vary: accept-encoding |
| `screen-json` | `screen` | `GET /listing` with `Accept: application/json`, to a typed route using `Req::screen` | 200, one `Content-Type: application/json`, exactly `{"title":"Listing","data":{"name":"Ashen"}}` |
| `get-browser`, `text-browser`, `page-browser` | as above | The same with the seven header lines a browser sends with a navigation | The same; the page compressed with zstd |
| `page-new-browser` | `new-pages` | As `page-browser`, to a page with a number in it that no earlier answer had: `page-browser` sends the same page again and again, which Corten need not compress again | The page compressed with zstd |
| `page-caller-browser` | `caller-page` | As `page-browser` with `Cookie: session=1`, to a page whose handler reads its `Caller` | The page compressed with zstd |
| `page-304-browser` | `pages` | As `page-browser` with `If-None-Match: *`, which matches whatever tag the page has | An empty 304 |
| `page-caller-cookie` | `caller-page` | `GET /page/cookie` with `Cookie: session=1` and no coding offered, to a page whose handler reads its `Caller` and sets a cookie | The page of `page`, with exactly one `Set-Cookie` |
| `get-any`, `unstaged-any` | `api`, `HOSTS=*` | As `get` and `unstaged` | `3` |
| `get-any-last`, `unstaged-any-last` | `api`, `HOSTS=*` | As `get` and `unstaged` with the browser's seven lines before `Host`, which is the last of eight | `3` |
| `unstaged-any-name` | `api`, `HOSTS=*` | As `unstaged` to `Host: shop-2.example-cdn.region-9.example.test` and the port, a name of 40 bytes | `3` |
| `unstaged-any-long` | `api`, `HOSTS=*` | As `unstaged` to a name of 4,095 `a` and a `_` and the port | `3` |
| `unstaged-any-encoded` | `api`, `HOSTS=*` | As `unstaged` to a name of 4,093 `a` and `%4a` and the port | `3` |
| `unstaged-any-short` | `api`, `HOSTS=*` | As `unstaged` to `Host: a.test` and the port, a name of 6 bytes | `3` |
| `unstaged-subdomain` | `api` | As `unstaged` to `Host: seller-desk.localhost` and the port, a name under `localhost` whose 11 bytes before it are read as a name | `3` |
| `get-ip` | `api` | As `get` to `Host: 127.0.0.1` and the port, as a load generator on the same host names it (HttpArena's connection profiles send this host): an IPv4 address, which an app that names its hosts answers to as it is written | `3` |
| `get-ip-other` | `api` | As `get` to `Host: 10.0.0.7` and the port, an address on a private network, as a client in another container or on the same LAN names it: read as an address a part at a time, where `127.0.0.1` is matched alone | `3` |
| `unstaged-fields` | `api` | As `unstaged` with `X-Request-Id` and `Traceparent` after `Host`, as a traced service client sends them: two names the connection leaves to `http` to read | `3` |
| `unstaged-hsts`, `pipeline-hsts` | `api-hsts`: `api` with `Policy::hsts` | As `unstaged` and `pipeline` | As `unstaged` and `pipeline`, with one `Strict-Transport-Security: max-age=31536000; includeSubDomains` |
| `get-own`, `post-own`, `unstaged-own`, `pipeline-own`, `get-browser-own`, `page-browser-own`, `unstaged-any-long-own` | as the case without `-own`, with `App::own_http1(true)` | The same | The same |
| `unstaged-any-long-split`, `unstaged-any-long-split-own` | as `unstaged-any-long`, switch off and on | The same bytes in four writes, cut at 37, 2,048 and two bytes before the end | `3` |
| `get-handed-own` | `api`, with `App::own_http1(true)` | One uncounted `post` followed by bodiless `get` requests on the same native connection; the historical case name is unchanged | `3` |

**Long text.** Like `answers`, the `prose` configuration has its own route tree so its
handlers do not change lookup in existing cases. Unlike the literal rows in `page`,
the four descriptions in `page-prose` are expressions that the HTML writer checks
for escapes at run time. `json-prose` sends
the same strings through `ToJson`. Each is 182 to 189 bytes, above the 128-byte cutoff
for testing two words at a time. Three need no escapes. The last ends with a quoted
label containing an ampersand, so HTML and JSON must escape it differently. Each case
adds one answer capture, three depth-one instruction windows and one allocation window
per build to the hosted job, with no new depth-16 or idle reading.

**Number field prefills.** The hosted job counts these three cases at depth one. Manual
pipelined runs also include them unless `--cases` narrows the selection. They exercise the
[`Bounds::input_value`](../../docs/guide/requests-and-forms.md#forms) path shared with
`NumberField`, without requiring a separate widget dependency. The `f32` value takes the
large zero-origin grid repair; the already-exact `f32` returns before checking rounding
neighbors. The `f64` value takes the step-index estimate. They keep separate counts so a cost
in one does not cancel a saving in another. The kit requires each build's answer to contain
the expected input in the probe's only main content. It reports full-answer differences
for review; it does not measure native submission or browser work.

**Choosing the connection.** When either build is native-only, ordinary comparisons run
both builds on Corten's connection in every slot. The unsuffixed cases use the native twin's
answer and I/O checks where a twin exists. Both names remain in the plan so every slot has a
reading, and the verdict reports the slot and distinct-configuration totals. The other
unsuffixed cases run their unchanged requests natively. A probe without native support cannot be paired this way. For a manual
native comparison, set `REQUEST_COST_NATIVE=1` on both builds' `count.mjs` (including
`--answers`) and `idle.mjs` commands and on `compare.mjs`, and keep the verified capability
files with the readings. Every JSON receipt must name the collection mode: `connection: "native"`
or `connection: "historical"`. The same mode and the SHA-256 of each masked `.http` answer
are saved beside it in `<case>.http.connection`. The ordinary comparison refuses a missing
or mismatched record; recapture the answer in the selected mode. Read older receipts and
captures with their original kit.

**Historical switchable comparisons.** The probe explicitly selects the connection, regardless of
the app default: every case without `-own` runs on hyper. All but `get-handed-own`,
`reset-own`, `unsendable-head-own`, `quiet-timeout-own`, `quiet-timeout-10-own`, `half-close-reply-own`,
`abandoned-upload-cap-own`, `closing-drain-own`, `body-reset-own`, `stalled-offer-own`
and `idle-feed-own` repeat requests on hyper, so that a change to Corten's own HTTP/1.1 connection
([design Choice 78](../../docs/design.md#choice-own-http1)) is counted. These include the bare
`get`, `unstaged` and `pipeline` (also 16 at a time), `get-browser` and `page-browser` with a
browser's lines, and `unstaged-any-long`, whose head is longer than the connection's first read
of 2,560 bytes. `get-10` and `get-10-own` count the staged GET on a kept HTTP/1.0 connection.
Each adds one answer capture, three depth-one instruction windows and one allocation window per
build, with no depth-16 or idle runs. `post-own` and `post-chunked-own` count POSTs on Corten's
connection. In `get-handed-own`, the initial POST's answer is checked before sending any GET,
and the 240 warm-up requests and the counted window contain only bodiless GETs. No case counted
the old handoff itself, and no request hands off to hyper with the switch on now. The probe is
started for the switch-on cases with
`PROBE_OWN_HTTP1=1`, read once as it starts; every other case is started without it, whatever
the environment the kit runs in holds, so the cases without `-own` count what they counted
before the switch was a case. The probe's `READY` line says which mode it applied. A switch-on
run requires `own_http1=on` on that line; a probe that omits the mode can only be used for
switch-off runs.

**The access-log cases.** `get-log` and `get-10-log-own` count producing the `corten::access`
INFO event, not formatting it or writing it to a terminal. Only these cases start the probe with
`PROBE_ACCESS_LOG=1`. The probe then installs an access-only tracing subscriber that discards
accepted events and sets `App::access_log(true)`. The other cases leave the app's access log off
and retain `serve_on`'s default subscriber. Each log case adds one answer capture, three depth-one
instruction windows and one allocation window per build. The hosted job adds no depth-16 or idle
runs for them.

The split case sends one request at a time. Outside Valgrind, after each nonfinal write the
client uses Linux `ss -ti` (iproute2) to check the probe's endpoint: it must have received
all bytes written so far, then a later sample must show its receive queue empty. The two
fields of one sample are not an atomic snapshot. Under Valgrind the client instead waits for
actual reads of the accepted socket in Valgrind's syscall log. After the run it checks the
whole log against the planned cuts, including every request's end. A piece may take several
reads, but a read across a cut gives no figure. Neither check adds code to the serving thread.

The post-body turnover cases send the POST head first, wait for that head to be read, then
writes the body and the following request together. The count includes **both requests and one
socket's full life**, not the cost of an isolated refusal. In each counted run the syscall trace
must establish, separately for every accepted socket, that a read beginning in the POST body
also brought in the complete following request. Sending the bytes together is not proof of that
read. Each saved count window carries the case, port, verified head and final offsets, and one
body-relative start offset for that last read on every warm-up and counted socket, in order.
The reader refuses missing or out-of-range proof. In these figures the JSON field `requests`
counts the pairs, one pair per socket. The answer capture requires exactly two strictly framed
responses in order and clean EOF;
an absent, partial, or extra reply is not an answer for the case. The row does not measure latency.

For the two switch-on post-body counts, the client keeps its sending side open until the
accepted socket's first one-byte read after shutting its write side reports would-block.
The client then sends FIN and does not open the next connection until that same socket
reads EOF and closes. The syscall log must prove the full sequence for every warm-up and
counted connection. The comparison reader requires the `held-fin/v1` receipt and keeps the
whole-multiple allocation check. The Hyper control and untimed answer captures are unchanged.
Read pre-change figures with their original kit; do not compare those figures with this
close sequence. A missed drain deadline still gives no figure.

[`build.sh`](build.sh) first builds the probe with the `own-http1` feature that calls
`App::own_http1`. Unrelated stdout, including JSON with a non-Cargo `reason`, does not invalidate
a successful build. The kit tries without the feature only when the failed build's output is
structured and Cargo's only compiler error is
that the probe's guarded call in `switched` has no such method. The diagnostic must point to
that call in the copied source; moving it keeps the match, but changing the guard, signature
or call requires updating the matcher. Before saving a build with the switch, `build.sh` checks
both modes on the compiled probe over loopback: a method that fills the request head limit
gets a complete, empty, closing 501 from Corten or a 431 from hyper. Any other answer fails
the check. After the absent-method diagnostic, the same check identifies the default. A
verified always-native probe is rebuilt with its native cases and must give the native answer
with and without requesting the switch before recording `native`. A verified hyper-only probe
records `without`; a probe with both modes records `with`.
The launcher accepts the probe's exact `NO own_http1:` line only with exit status 1, the
switch requested and a `without` build record. Any other stop before `READY` fails the run.
For an accepted refusal, `count.mjs` and `idle.mjs` print the line in place of a figure, as
`not run:` or, with `--json`, as the run's `unsupported`; `count.mjs --answers` writes it to
`<case>.unsupported` in place of the answer. Each goes on to the next case and exits 0.

The `answers` configuration has its own route tree so the new handlers do not change lookup in
existing cases. It counts `Json<i64>` serialization and both the buffered and sized-stream `Media`
constructors. Each adds one answer capture, three depth-one instruction windows and one allocation
window per build to the hosted job. Its depth-16 cases and idle workloads are unchanged. A manual
`--depth 16` run without `--cases` includes all three.

The `json-read` API has its own route tree; the `answers` configuration's `json` is not an API
route and never takes the plan. Each of the twelve read heads and six write heads adds a capture, a depth-one instruction
reading and an allocation reading to the hosted job, with no new depth-16 or idle runs. The
one-byte JSON body is below the compression threshold, so the compression-offer rows negotiate
the offer but none of them measures encoding a compressed body (`json-compressed-own` does).
Its 2,791-byte body is gzip on a build with
[#3226 Answer small per-request bodies with a Rust gzip coder before Brotli](https://github.com/corten-run/corten/pull/3226)
and Brotli on one before it; paired pull request runs choose which from each measured commit's
ancestry of the commit that made gzip take the tie, as for `cookie-path` below, so both builds are
counted. Release comparisons make no such choice: no release has Corten's own connection
(v0.3.2 refuses every `-own` slot), and the next release is cut after that change merges.
`json-read-browser-cookie` is the browser head with `Cookie` after its offer, and
`json-read-node-auth` and `json-read-node-apikey` Node's head with `Authorization` or
`X-Api-Key` after its offer: the connection classes each name as it reads the head, so the plan
admits the credentials and declines `X-Api-Key`, a name outside its list, without reading a
field, and the ordinary stages take that read.

The `json-value` API has its own route tree too. Its handler reads the body whole as a
`serde_json::Value`, as an app does that takes JSON of no fixed shape, and answers only how many
records the document holds, so the count is the read and not a large answer. The request's
fields (`Host`, `Content-Type`, `Content-Length`) are ones the write plan admits
(`PlannedWrite::accepts_fields`), so on Corten's connection it takes the write plan, as the
`json-write` rows do. The document is an array of 17 objects with nested objects and arrays,
integers, fractions, strings with escapes (a quote, a backslash, a tab and a control character
written `\u0007`) and text beyond ASCII, booleans and null, 7,295 bytes of UTF-8 and eight levels
deep. With its head it fits one 8,192-byte read of a kept connection, so every request's body is
settled the same way. A larger body is taken in more than one read, which can settle alternate
requests differently and make the figure a mean of two patterns that hides a change to one. It
is fixed, so every request reads the same bytes. The case adds one capture, three depth-one
instruction windows and one allocation window per build to the hosted job, with no added idle or
hosted depth-16 runs.

`post-fields` and `post-api-key` are `post` as the write plan declines it: on a name off its list
sent first and on one sent last. Each takes the ordinary stages on `post`'s route. `post-coding`
is different: the native connection notes the offer, the stages negotiate it once, and the
planned writer applies that result without rereading the field. Each adds one capture, three
depth-one instruction windows and one allocation window per build to the hosted job, with no
added idle or hosted depth-16 runs.

The `response-fields` configuration keeps its own route tree. `cookie-path` returns JSON with
`Set-Cookie` containing the exact `Path=/caf%C3%A9` from `SetCookie::path("/café")`.
`redirect-target` returns a 301 with a typed URI and keeps the raw UTF-8 in its `Location` path and
query. Both require one exact header value and one `Content-Length` with no `Transfer-Encoding`.
Paired pull request runs select the cookie answer from each measured commit's ancestry, so a
pre-encoding build must still send the raw UTF-8 path. For a direct comparison of a pair saved by
`job.sh`, give `compare.mjs` the `--source-commits` flag to use the saved commit records.
Release comparisons record that exact wire difference instead of comparing its counts.
Each case adds one capture, three depth-one instruction windows and one allocation window per
build to the hosted job, with no added idle or hosted depth-16 runs.

`unstaged-hsts` and `pipeline-hsts` count an unstaged route's answer in an app whose policy says
`hsts`, which carries the policy's `Strict-Transport-Security` since
[#3219 Send Strict-Transport-Security on unstaged answers and the floor's refusals](https://github.com/corten-run/corten/pull/3219).
Each answer must carry that line once and no other value of it. Paired pull request runs select
the answer without the line for a measured commit before that change, as they select the cookie
answer, and release comparisons record the added line as that exact wire difference. The kit
has no case for a refusal at an unstaged route's path without `hsts`, so it has none with it.
Each case adds one capture, three depth-one instruction windows and one allocation window per
build to the hosted job, with no added idle or hosted depth-16 runs.

The screen has its own route tree. Before saving its JSON answer, `--answers` requests the
same listing without an `Accept` line and requires the HTML document with its title and name.
That control is not counted. The lowercase media type compares **successful JSON** on both
commits; a request that changes from HTML to JSON is a correctness check, not that comparison.
The extra case adds one answer capture, three depth-one instruction windows and one allocation
window per build. It adds no depth-16 or idle runs. A kit-only change builds the same framework
inputs on both sides with the new probe; that is not a measurement of a framework change.

`get` and `unstaged` differ by more than the stages. The historical handler, which also answers
`post`, takes the request's body; a handler of a route that says `unstaged` cannot (the compiler
refuses it). `get` takes the stages. `post`, a `String` write, takes the planned write on a native
connection ([design Choice 28](../../docs/design.md#choice-fixed-stages)), and `post-fields`,
whose fields that plan does not admit, the stages. `text-planned` reads only `Params`, so it qualifies for the built-in text
read plan ([design Choice 28](../../docs/design.md#choice-fixed-stages)). `text-planned-cookie`
adds a session cookie, which the plan admits, counting a signed-in caller's read of the same
route. Each adds an
answer capture, three instruction windows and one allocation window per build, without changing
`get` or its controls. The five `words-` cases each count a route that names one stage it goes
without ([Router layers](../../docs/router-layers.md#the-order-it-is-built-in), steps 5 and 6). The
probe's `build.rs` reads whether the built commit's Corten has the words (its
`crates/corten/src/stage.rs`) and whether a write may name them: with them each route names its
word, and without them the same route keeps every stage, so a pull request that adds a word, or
changes what one saves, is
counted against the same request through the full stack. `server-tower-get` and
`server-router-get` count Corten's connection with no `App` around it
([#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)):
`server-tower-get` a service that does nothing, so what it counts is the connection and what
`Server` adds to it, and `server-router-get` the request and the routes `get` counts, served as
a service. What the second reads above `get` is not `Server`'s alone: the router `App::router`
gives away keeps the app's stages but not the direct way to the wire that `serve` gives it. A
change to how `Server` is given what it serves is read in `server-tower-get` and
`server-router-get` beside `get` and `pipeline`. Where the commit's Corten serves a router given to a `Server` on the app's
connection (`corten::Serve`), `server-router-get` counts that connection, and
`server-app-get` counts the app itself on the server it gives, which is `get`'s work by
another way in. `server-alone-get` counts the same routes served by
`Router::of`, with no app. It takes nearly the same path as `server-app-get` today, and is here to
show if the two drift apart. A commit before `Router::of` (v0.8.0 and older) serves the app for it,
so against such a base its difference holds both the other way to serve and whatever else changed
between the commits. `server-app-get`'s difference in the same report has only the second: compare
the two before calling a change the way of serving. `floor-get` beside `server-tower-get` counts
what the host check and the floor's lines cost a handler that has no router. A commit before
`stage::Floor` serves the app for it, whose `unstaged` route is how such a commit gives the same
answer, so against that base its difference is the router and the app too, as `server-alone-get`'s
is. No case counts a write to the floor: an `unstaged` route takes none, and every other route keeps
the security headers and the cache rule, so such a commit has nothing that answers one the same way.
`layer-get` is `get` through a tower layer of the app's, the one place a
request passes the structure that holds the layer. `middleware-get` is `get` through an API's
own middleware, which no other case has. A `Server`
has no `App::own_http1` to turn, and where the commit's Corten has no `Server` the probe has
neither configuration. The chunked pair uses the historical handler: it collects the
whole body as a `String`, parses the 18 digits and adds the two query values. Losing any
chunk or reordering chunks so the byte sequence changes gives a different answer. This reads
per-chunk handling, 18 size lines and their line ends, not bulk body bytes; use a
[placement workload](../placement/README.md#the-plan-file) for the bulk reading. The pair
adds one answer capture, three depth-one instruction windows and one allocation window per
case per build, with no new depth-16 or idle runs.

The four `/socket` turnover cases use one staged route in a separate probe configuration: a route that
says `unstaged` cannot take `Option<Upgrade>`, so both answers carry the stages' security
headers, and the plain answer its `Content-Type` and `Vary`. With an upgrade it calls
`Upgrade::websocket` and writes only an empty close frame before dropping the stream. The frame
proves the upgraded task received the stream, not just that HTTP sent a 101. The fixed key is
the RFC 6455 example (the base64 of `the sample nonce`), with version 13. The request offers no
subprotocol or extension, so the client rejects either negotiation header in the answer
([RFC 6455, section 4.1](https://www.rfc-editor.org/rfc/rfc6455#section-4.1)). Without an upgrade
the handler returns `ok`. The client waits for server EOF in both cases; the plain close pair
controls for connection turnover without a protocol switch. Each adds one answer capture, three
depth-one instruction windows and one allocation window per build. There are no depth-16 or
idle runs for them.

`tunnel-own` is the same reading of an accepted `CONNECT`, where `connect-tunnel` and
`connect-portless` read refusals: the endpoint admits the request, the handler accepts it without
looking at the target, and the tunnel's work writes four bytes and drops the stream. The bytes
prove the work was given the socket, not just that a `200` was sent. The client sends nothing
behind its head and waits for EOF. It adds one answer capture, three depth-one instruction
windows and one allocation window per build to the hosted job, and no depth-16 or idle run.

The three `error-page` cases count a page route's failure and the small error page the app draws in
its place, in an app with one middleware. They differ in what the failure says of caching, which
the page keeps: nothing, `private` in its own `Cache-Control`, or the mark another Corten app put
on one visitor's failure. The last counts both apps' work. A middleware relays it because an app
that relays in a route's handler takes the visitor the other app read for one its own route read,
and marks the page itself. All three answers have the same status, body and `Cache-Control`, so a
check of the answer does not show which way it was made.

The eight head turnover cases also count accepting the connection and closing it. The client
reads through server EOF, with both 300-byte writes stopping at the size limit so no excess
bytes are left for the server to discard. Each case adds one answer capture, three
depth-one instruction windows and one allocation window per build, and no depth-16 or idle
runs.

`reset-own` counts a client reset between requests. It sends the same GET as `get-own`,
checks the whole answer, then calls `socket.resetAndDestroy()` (TCP `SO_LINGER` zero).
In a counted run the driver waits for the serving thread's syscall trace to show that the
accepted socket read the complete request, received `ECONNRESET` instead of EOF, and closed
before opening the next socket. The reset is inside the window, not a way to clean up after
it. Like `close-own`, the case counts one request per connection, with no pipeline or idle run.
The driver parks each client until the serving thread has entered its second blocked
`epoll_wait` after an initial would-block read. The final witness (`parked-reset-own/v2`)
requires the same listener accept, two ready reactor turns, complete request read, answer,
`ECONNRESET`, failed write-side shutdown, epoll removal and close on every warm and counted
socket. Clock samples and unrelated maintenance-thread calls are not part of this socket
sequence; a different serving-thread sequence refuses the window, and an instruction spread
over the +0.5% budget is inconclusive rather than averaged.
Like `body-reset-own`, the counted case disables jemalloc's timed page purges
(`dirty_decay_ms:-1,muzzy_decay_ms:-1`). With them on, the serving thread could wait on a
private futex during warmup while the clock thread purged pages, which the witness refuses
([#3554 Request Cost's reset-own warmup refuses an off-thread futex, failing unrelated counted changes again](https://github.com/corten-run/corten/issues/3554)).
A serving-thread futex is still refused in either window. v1 receipts were taken with purges on;
do not compare their figures to v2 as a change in server cost.

`unsendable-head-own` counts an answer head that Corten's own connection refuses to send,
not a refused request head. It uses a separate route tree and sends an ordinary GET without
asking to close. There is no hyper twin: hyper does not take this refusal path. The client
requires clean server EOF without any bytes on every connection, including the three used for
capture. A successful capture is a present, zero-byte `.http` file; a missing file is not a
capture. An empty close shows the wire behavior, not its cause: a build that closed cleanly
before reaching the handler would pass the capture too. The framework's own tests check that
the handler ran and the head was refused; the kit does not. The hosted job adds one capture, three instruction windows and one paced allocation
window per build, all per connection, with no depth-16 or idle runs. The probe uses `serve_on`'s
default subscriber, so a warning there would be formatted and written to stdout, which the kit
discards for these runs. Callgrind counts the formatting, not the kernel's work on the write.
Covering this path does not waive [item 2.1's rule for a new system call](../../CONTRIBUTING.md#pull-requests).

A request that ends its connection also makes work for Corten's clock: it holds a weak
reference to the connection's watch and frees it on its next tick. Except for the upload cap's
instruction count, turnover figures include that work and the clock's allocator calls.
[How a number is read](#how-a-number-is-read) explains how the kit checks the counts of
matching cleanup calls on either side of the boundary, without identifying individual frees.

Except for the two unfinished request lines at the head limit, every request has a `Host` line and nothing
else it does not need. An app that answers to any host
reads its `Host` by itself and not against names, and finds it on a later line by other searches
than on the first: the cases of `HOSTS=*` count those reads, with `Host` first and last, with a
name of 6 bytes, fewer than the eight a name needs to be read in line, and with names longer than
`localhost`: one of the letters, digits, `-` and `.` most names are made of, and
one whose last byte is none of those, which is read to its end before that byte is found, and one
whose last three bytes are a percent-encoded byte, which is read from the look that found the `%`
and not again from the name's start. That case counts the read but does not by itself catch a
reader given the name from its start again, as the merge base it is counted against reads the
whole name twice; a unit test in `crates/corten/src/security.rs`
(`a_long_names_encoded_bytes_are_read_from_the_look_that_found_them`) does, by seeing the bytes
that reader is given. An app that names its hosts matches `localhost` and its own names as they
are written; a name it holds subdomains under is matched at the end, and what is before it is
read as a name (a name it matches no way is read whole before its 421):
`unstaged-subdomain` counts the subdomain's read, of `seller-desk` in `seller-desk.localhost`, 11 bytes,
which are read in line. `get-ip` counts the match of `127.0.0.1`, which is matched alone as
`localhost` is, and `get-ip-other` the read of another IPv4 address, `10.0.0.7`, a part at a time.
Every answer is checked
against the table: the status, the encoding or none, and the response bytes, which for the page
are the whole of it from its doctype to its last row. The compressed page is decompressed (with
Node's own zstd) and checked as the page is. `count.mjs --depth 16` writes 16 requests at a time,
as a client that pipelines does. Without `--cases`, depths above one omit split, turnover and
HTTP/1.0 cases; explicitly naming one at those depths is an error. `idle.mjs` also refuses
turnover cases. The rows read at depth 16 have been `pipeline`, `get`, `unstaged` and `text`,
and are those four and `pipeline-own`.

## Running it

On Linux, with the Rust toolchain, Node (the repository's `.node-version`; 22.15 at least, for
zstd), `git`, `taskset`, `getconf`, valgrind, jemalloc (`libjemalloc.so.2`), `pkg-config` and libzstd's
headers. On Debian 13, or in the `rust:1-trixie` container with Node added:

```sh
apt-get update && apt-get install -y iproute2 valgrind libjemalloc2 pkg-config libzstd-dev
```

Build the probe against each commit to compare, one after another in one directory outside the
checkout and any other git repository, from a checkout that has the commits:

```sh
sh bench/request-cost/build.sh <commit> <directory>
```

[`build.sh`](build.sh) puts the commit's `crates`, `docs`, `README.md`, `Cargo.toml` and
`Cargo.lock` at `<directory>/work` and a copy of the probe beside it with that `Cargo.lock`,
builds it with the repository's release profile and leaves the binary at
`<directory>/bin/<commit>`, with the build record at `<directory>/bin/<commit>.own-http1`.
Keep the record with its binary, including when copying or renaming the binary. Three things
about the build:

1. It removes `work` and `probe` in the directory first, so it refuses a directory inside this
   checkout or inside any git repository, where a `probe` could be a checkout's own.
2. It fails when the build used a crate, by name and version, that the commit's `Cargo.lock`
   does not have. Names and versions are all it compares: a crate of a locked name and version
   from another source, or with another checksum, is not noticed.
3. A build that fails for either reason, or does not compile, leaves no `bin/<commit>`: the
   binary of an earlier build of that commit is removed first.

The probe's source is this checkout's, the same for every commit: only Corten and its locked
crates differ. Use one checkout of the kit and one directory for every commit of a comparison
(the first point under [What a count is not](#what-a-count-is-not)). This probe uses
`kept_answers(0)` at build time even when you run only a private case. Corten v0.3.0
has that API; v0.2.0 does not. To compare a commit without it, use the same compatible
older kit for both builds and compare only the cases that kit supports.

Compiling the probe does not mean an older commit can answer every case. A commit whose routes
cannot say `without(error_pages)`, as those before v0.6.0 cannot, has no `error-pages`
configuration: a pull request's comparison has no figure for its three cases there, and a release
comparison, which needs every case's answer, refuses a tag that old, so comparing one takes the kit
as it was before those cases. The `server-` configurations are likewise only on a commit
whose Corten has `Server`. For example, v0.3.0
and v0.3.1 can render the numeric fields but lack the later exact-grid spellings required by
the repaired `f32` and finer-origin `f64` cases. The ordinary oracle refuses those old answers
even when both sides send the same bytes. The [release comparison](#compare-a-release-with-its-candidate)
selects the known v0.3.1 answers by source history. For older tags without a release oracle, use the
same compatible older kit on both sides rather than treating declined rows as a pass.

None of CI's own checks builds the probe: Corten is at `../work/crates/corten` only after
`build.sh` has put a commit there. `corten fmt --check`, which CI runs over `bench`, reads its
markup; a change to Corten that stops it compiling shows the next time the kit is run, which
for a pull request [the hosted job](#the-hosted-job) counts is in that job.

Then, with `<probe>` for one of those binaries and `<cpu>` for a CPU the server is held to:

```sh
node bench/request-cost/count.mjs <probe> --cpu <cpu> --answers <directory>/answers
node bench/request-cost/count.mjs <probe> --cpu <cpu>
node bench/request-cost/count.mjs <probe> --cpu <cpu> --depth 16 --cases pipeline,get,unstaged,text,pipeline-own
node bench/request-cost/count.mjs <probe> --cpu <cpu> --allocations
node bench/request-cost/idle.mjs <probe> --cpu <cpu> --allocator
node bench/request-cost/idle.mjs <probe> --cpu <cpu> --allocator --case get-browser --requests 3
node bench/request-cost/idle.mjs <probe> --cpu <cpu> --allocator --silent
node bench/request-cost/idle.mjs <probe> --cpu <cpu> --allocator --case pipeline-own
node bench/request-cost/idle.mjs <probe> --cpu <cpu> --allocator --case get-browser-own --requests 3
node bench/request-cost/idle.mjs <probe> --cpu <cpu> --allocator --silent --case pipeline-own
```

The last three are the idle readings with `App::own_http1` on. Each is decided against base's
reading with the switch on, not against the one with it off.

1. `--answers` clears past captures and refusals for the selected cases, then writes each
   answer as sent, with `Date` masked and `ETag` masked except for static files, or the probe's refusal.
   It captures every kept case first. Each capture has a 10-second deadline shared by probe startup,
   reading the three answers and clean EOF, and probe shutdown; an expired deadline kills the probe.
   A failed capture leaves no file for that case; the kit continues to the remaining captures
   and switch-on refusals before reporting the failure, subject to the hosted batch's own deadline.
   Compare the two builds' directories (`diff -r`) before counting: item 2 asks that the answers
   be verified, and a count of two builds that answer differently compares two different jobs.
   Every reading also checks each answer against the case's own, as above.
2. The second and third lines print, for each case, the median, least and most of three counts
   (`--reps`) and the counts themselves, in instructions a request. Between them are two
   columns to read a count by: `seconds`, how long the longest of the three windows lasted, and
   `other threads`, the most that threads other than the serving one ran in a window and how
   many they were (`243 in 1`). Turnover rows also show the serving and other threads' raw
   instructions and the warm-up and counted watch frees for each window.
   [How a number is read](#how-a-number-is-read) says what each is for.
3. `--allocations` prints allocations and frees a request, and the calls they are made of.
   Turnover rows also show the exact allocation total, the serving and other threads' rates
   separately, and the same watch-free counts.
4. `idle.mjs` prints bytes a connection for 5,000 connections (`--connections`), the resident
   growth in bytes and the page size it is read from (Idle memory, below). One client
   address has ports for about 28,000: for more, `--addresses` spreads them over that many
   loopback addresses, and both processes must be allowed that many open files (`ulimit -n`).

`--cases` takes a list of cases, and `--port` (8080 by default) the port the probe listens on,
for two runs side by side on CPUs of their own. `--depth` takes at most 240. `--json`, on a
count, on `--allocations` or on `idle.mjs`, prints in place of the text a line of JSON a case
with what was measured, unrounded: each window's counted instructions, seconds and other
threads' instructions, the allocator's calls and the requests they are over, an idle run's bytes
per connection, its connections, its resident before and after, growth and page size. It is what
[`compare.mjs`](compare.mjs) reads; the text is for people. A count of several cases prints
each case's line as it is counted. A failed turnover case leaves no figure, but both manual
counters still take the remaining cases before reporting the failure. A failed kept case stops
the command. The hosted job counts one case an invocation. `idle.mjs` prints its line once the
probe has stopped.

### What a build costs

A generic layer or a second copy of the connection can leave every count where it was and still
make the probe larger or slower to build. No job reads either. Read them by hand: `time` a
`build.sh` of each commit into a new directory, with no compiler cache and the crates already
downloaded, and `wc -c` on each `<directory>/bin/<commit>`. Two builds of one commit differ too,
by a few hundred bytes and by tens of seconds on a busy machine.
### Strict pipelining

To measure `App::strict_pipelining(true)` on a commit with that method, build a separate probe
in the same build directory:

```sh
sh bench/request-cost/build.sh <commit> <directory> --strict-pipelining
node bench/request-cost/count.mjs <directory>/bin/<commit>-strict --cpu <cpu> --depth 16 --strict-pipelining
```

The build checks that a queued pipeline is flushed once per complete answer in strict mode and
that the same check rejects the default connection's batching. The count flag selects only
`get-own` and `pipeline-own`, and requires the running probe to acknowledge
strict mode on its `READY` line. Compare answers before counting, with the same binary and distinct
capture directories:

```sh
node bench/request-cost/count.mjs <directory>/bin/<commit>-strict --cpu <cpu> --cases get-own,pipeline-own --answers answers-off
node bench/request-cost/count.mjs <directory>/bin/<commit>-strict --cpu <cpu> --strict-pipelining --answers answers-on
cmp answers-off/get-own.http answers-on/get-own-strict.http
cmp answers-off/pipeline-own.http answers-on/pipeline-own-strict.http
```

For the off count, likewise omit `--strict-pipelining` and select `--cases get-own,pipeline-own`.
Strict JSON readings, captures (including `.unsupported`), and capture digests use a `-strict`
case suffix and are not ordinary comparison inputs. Hosted and release comparisons use the
standard builds. The count command refuses strict mode with the historical release oracle.

### Allocator diagnostics

To investigate what moves RSS, repeat the idle workload with `idle.mjs --allocator`.
Use the same case, requests, connections, addresses and CPU on both builds. To take the
kit's full matched diagnostic set from both binaries left by `job.sh build` in a merge
checkout, run the separate plan and report:

```sh
STOP_AT=$(($(date +%s) + 1440)) bash bench/request-cost/job.sh diagnose <build-directory> <cpu> <new-diagnostic-directory>
node bench/request-cost/compare.mjs <new-diagnostic-directory> --allocator
```

The diagnostic directory must not exist: use a fresh path for every collection, including
retries. Before running either probe, the collector checks that both are executable and
match the SHA-256 records left by their successful builds. Use a trusted local host and
build directory. Do not rebuild either probe or edit the build or collection files while
collection runs.
This runs the same six idle readings three times per build, with the switch off and on, without capturing answers
or repeating the instruction or allocation counts. The completion record holds the commits,
collection mode and the SHA-256 of each receipt in its base or head run slot. The report checks the exact bytes
it reads, so moving or substituting a receipt with different bytes refuses the match even if it
describes the same case. An interrupted collection, a record without the digests, or a missing
or mismatched diagnostic pair leaves the report incomplete and it exits 1. Read a retained
collection with the originating version of the kit. This reader reports a plan mismatch for the
earlier switch-off-only plan (18 receipt slots), not a current match (36 slots). A report reads
only the collection's own pair, not the current contents of the build directory.
The report shows resident growth alongside all three allocator growths for each run. Neither
the observed RSS nor missing diagnostics can change the verdict from the required observer-on
runs. The hosted job does not run this optional plan.

Observer-off JSON keeps `kind: "idle"`. An explicit `--allocator --json` run writes
`kind: "idle-allocator"` and adds `allocator` growths and two `sweepNanos` values (before
and after). The scripts use distinct receipt names: the original `idle-{request,browser,silent}-*.json`
for the gate, and `idle-allocator-*.json` for diagnostics. Both require complete observer-on
readings. There is no fallback to observer-off receipts or to RSS if live bytes are missing.

## Compare a release with its candidate

For [release readiness](../../RELEASING.md#readiness-checkpoints), use one clean kit
checkout with the published tag and the exact candidate commit available. A tag
from a maintenance branch need not be an ancestor of the candidate. Use the
same Linux tools as above, an unused loopback port 8080 and a CPU available to the
probe. Give the build a new directory outside any checkout:

```sh
tag=vX.Y.Z
candidate=FULL_CANDIDATE_SHA
out=/path/to/new-release-cost-directory
cpu=CPU_FOR_THE_PROBE
bash bench/request-cost/job.sh build-release "$out" "$tag" "$candidate"
STOP_AT=$(( $(date +%s) + 2700 )) bash bench/request-cost/job.sh read-release "$out" "$cpu"
node bench/request-cost/release.mjs report "$out" > "$out/report.json"
```

The collector pins both build identities, probe checksums and switch records
before collection. It launches the pinned probe after checking those bytes,
without selecting it again from the side's build record. The collector
records each successful reading's digest for its probe and plan slot before
moving the reading into that slot. The answer writer digests the bytes it
captures, including historical answers and switch refusals. When each group
finishes, the collector compares its files with those digests before adding
them to the record. Each capture, reading and seal uses the ID issued when
that collection began. Build and read commands use `flock` on the directory
itself before writing anything. Ordinary and release writers cannot overlap,
and a refused command leaves no lock file. A release build also refuses if
another writer used the new directory before the release build locked it.
The completion seal binds both records and the exact accepted bytes to the
tag, both commits and kit checkout. Sealing and reporting reject replaced
answers or readings and missing, duplicate or extra records. Keep both records
from the same uninterrupted collection. A reading excluded by the plan for a
known wire difference cannot be present. Unrelated files are not evidence.
It includes every equivalent case's instructions, allocations and idle readings
that the ordinary kit asks for; instruction rows more than 2% above the tag are
marked for release review when the probe binaries differ. For identical probe
binaries a difference greater than 2% of the lower median is marked
`sameProbeInconsistent`: treat it as a disagreement between repeated counts,
not a regression between releases. Identical binaries must also produce
identical masked answers; build-marker normalization is only for different
binaries. This is not a PR Request Cost verdict. Keep the raw
readings out of Git and record the report's conclusions and evidence in the
release-preparation pull request. If a probe does not build, keep its build log
and apply the separate documented release procedure; do not report a comparison.

An older build with no `App::own_http1` may not recognize an own-connection-only
probe mode. For `fin-reply`, the reader checks the switch against the same binary
in its `check-mode`. The binary must still exit with the exact switch refusal;
the build's `without` record alone does not count as evidence.

For a case with a known historical answer, the release oracle selects each side's
expectation from its exact source history before capture. Use a full clone, not a
shallow checkout. For the known v0.3.1 responses, a candidate with the corresponding
change uses the current expectation for its connection; a patch descended from the
tag without that change uses the same historical expectation as the tag. The saved
pair binds those selections. If expectations match, the collector checks the answers
and counts the case on both sides. The CONNECT refusal cases use a fresh connection
for each request, including when both builds keep the historical answer. A failed
answer check never selects a different expectation. The v0.3.1/v0.3.2 static-file
answers differ when If-Match starts to refuse stale ranges, when matching ranges
and the 416 are finalized later, and when dynamic-zstd 304s retain the selected
weak tag. The release plan captures both answers for those cases and reports them
as not compared; the ordinary PR oracle does not take this path.

The collector also binds the connection mode for each side. A candidate that loses
the tag's native support refuses the comparison. For a hyper-only tag and a
native-only candidate, unsuffixed slots compare two different connections, hyper on
the tag and Corten on the candidate. The report labels this release-only pairing.
The tag must explicitly refuse the `-own` slots. The exact published v0.3.1 and
v0.3.2 commits share the declared mixed-connection differences; arbitrary descendants
do not inherit them. The oracle checks both answers for those differences as well as
for source-history differences. For each declared difference the report lists the reason
and both answer digests instead of comparing counts. The remaining bytes must still
agree after removing only the declared change and any verified build markers. An
unexplained difference fails. Other cases must give the same complete answer with
`Date` masked and `ETag` masked except for static files. To normalize a build-identity difference, the reader
checks each probe's shell key and versioned runtime URLs against its own page,
and the import-map hash in its CSP against that page's actual map. A page that reads
its `Caller`, an error page and `page-layout`, which have layouts of their own, have keys of their
own, each checked against its own document. The name of whom a layout's reads found
(`corten-callers`) is compared by how it differs from that key, since both have the build in them.
It reports those differences only when every other header and body byte matches. The key alone
moves a compressed page's length by a few bytes, so that length is compared as what
the build sent beyond the kit's own zstd of the same document, and the frame's
descriptor must match. Every
planned reading must be valid. A deadline, missing reading or unexplained
difference does not establish readiness. As with
ordinary readings, retry a refused reading, not a figure you did not like.

## How a number is read

**Instructions.** A count is one run of the probe under callgrind. The client checks the case's
first request if it has one and sends 240 warm-up requests; the probe then dumps and zeros its
counts (`callgrind_control -d`), the client sends 1,000 more requests, and the probe dumps again.
The count is what the second dump holds for the threads the case counts, divided by the
requests and rounded to the nearest instruction. Kept-connection cases open before the first
dump and close after the second. At a depth of 16 they send whole batches, so the window holds
992 requests. Turnover cases open a fresh connection and read through server close, except
`reset-own`, where the client resets it after the answer, and `body-reset-own`, where the
client resets it during the upload. The kit waits 1.25 seconds after the last close of both
warm-up and counted requests, before each dump. The default header and send timeouts make `Clock::start` use its one-second
maximum tick interval; the extra 250 ms gives the connection task and clock time to finish.
The quiet-timeout cases instead use a 4 ms send timeout and the clock's 10 ms minimum tick.
They use the same settle time and count the whole connection, including the clock's work.
They do not isolate the quiet timer's cost or subtract the idle work of a faster tick.

The delayed `200` uses the default send timeout. A probe-only wrapper notifies that connection's
handler when a real read reports EOF; the handler yields before returning. The wrapper passes
through the underlying reads and writes unchanged. The answer capture checks the wire only.
For each counted quiet `503` or delayed `200` window (including allocation counts), the kit reads the serving thread's
syscall trace: every accepted socket, including warm-up, must read exactly the request and then
EOF on a nonempty read before its first write attempt. The write must eventually send bytes;
the client checks the whole answer and clean EOF. In each serving-thread profile, every
connection must arm the quiet timer, and only the timed-out connections may call the last-reply
writer. The count includes the EOF notification, handler yield and turnover;
it does not measure latency or the quiet bound's cost in isolation.

The idle feed uses a real [subscription](../../docs/guide/live-data.md#rows-feeds) at the
current cursor of an empty feed. There is no replay or publisher. Only the native connection
has this FIN policy; it is also the default now. In a count (`idle-feed-fin/v2`), the client
waits for the accepted socket's first read to return would-block before sending the request.
It reads the entire opening chunk before sending FIN. At both boundaries, after the missed
read and after the successful write, it waits through the ready reactor turns until the
next blocking poll entry. If the serving thread writes the eight-byte eventfd wake after
reading the request, the log must show two post-write turns. A coalesced wake may omit
that write and has one post-write turn instead. The first counted connection selects the
choice, and every connection in the window must show the same choice. The whole request
must still be read in one read, followed by one write, EOF and close on that socket before
the next accept, and nothing else may be written before it. The process writes its signal pipe
and log only after the last close, when it is told to stop. The answer-only capture checks the
wire without the reactor waits. The wake and its extra turn are the serving thread's work, so
they are in the count. The two choices can be compared because the request, the answer and the order on the socket are the same in both.
An extra event, a keep-alive comment, a chunk terminator or a reset is not the expected answer.

The handler checks that no previous reader or guard remains. In each warm and counted
serving-thread dump the kit requires one call to the probe's `feed_released` per connection
from the guard held by `Feed::live_with`, including the last connection. Each figure includes
accept, subscription, the opening frame, teardown, the guard checks and the clock's cleanup.
It is not the cost of dropping the stream alone. This adds three depth-one instruction
windows and one paced allocation window, not a pipeline or idle-memory reading. A build that
keeps the feed open past the capture deadline supplies no comparable teardown figure.

The abandoned upload declares 32 KiB, waits for an exact HTTP/1.1 `100 Continue`, then sends one
byte. The handler reads only that byte, drops the upload and stays pending. The driver waits
for that read before sending the remaining 24 KiB. In counted windows the live syscall trace
sets this boundary; answer-only runs observe the socket's received bytes and empty receive queue
with Linux `ss`. Replay checks the interim write, the isolated application byte, and exact
discard in reads of at most 4 KiB before the first final write attempt on every accepted socket.
No peer EOF may precede the final reply. There is no switch-off counterpart with this discard policy.

For `abandoned-upload-cap-own` instructions only (`parked-upload-task/v2`), the driver holds
the head until the accepted socket's first read returns would-block. The trace must show
that wait, the whole head, the isolated byte and six 4 KiB reads with no other read before
the reply. Each socket must send the `100 Continue` in one attempt that writes all of it, and
the 503 in one more attempt: a split, short or retried send of either reply is different work
and refuses the window. The real 4 ms send timeout still expires. In both dumps, require six
polls per connection in aggregate, one timer arm and one final write per connection in
aggregate. These totals are not a per-socket attribution. Every call that arms the timer or
writes the last reply must be made by a function the profile places only inside the
connection task's polls: the poll itself, or a function called only by such functions. A
caller that anything outside the poll also calls is ambiguous. Each of those functions' inclusive
cost must equal its own cost and what it calls, so a cost on that path is in the figure.
Missing, ambiguous or unattributed profile evidence refuses the count. The wire and
watch-free checks still apply.

Count the inclusive instructions on the serving thread's one Tokio `task::raw::poll` edge
for Corten's own connection. This includes reading, dispatch, discard, timer setup, handling
expiry, writing the 503 and closing. It excludes accept, scheduler and timer-driver work
outside those polls, and the clock thread. Wall time changes the number of reactor turns
while waiting for the client and the timer; those turns are not work in the connection
task. Raw thread totals remain visible for context. A change moving work across this
boundary needs another measurement. The two builds use the same kit and the same +0.5%
budget on the task median. Earlier whole-thread readings require their original kit and
cannot measure a change against these. Answer captures and all-thread allocations are unchanged.

The closing drain uses the same route as `close-own` with a train of pipelined requests behind
the closing one. The queued bytes exceed the initial read but fit inside the drain's bound.
The client checks that only the closing request is answered. Beyond the complete reply, the
count needs the serving thread's trace on every accepted socket: a successful write-side
shutdown, a successful one-byte kernel read, then the rest of the queued bytes through peer
EOF and close. At least one byte of the pipeline must already have been read before the
first write attempt. A lone 200 or a receive before shutdown is not that evidence. There is no
switch-off case for this particular plain TCP drain.

The body reset uses the ordinary route that reads a full text body. After exactly one
`100 Continue`, the client sends one byte, waits for it to be read, then resets the TCP
connection instead of sending FIN. The count requires the serving thread to read that
byte and then get Linux `ECONNRESET` on the same accepted socket while the declared body
is still incomplete. In counted windows (`parked-upload-reset/v6`), each successful accept
is followed by epoll registration, TCP socket setup and one would-block accept on the same
listener before the accepted socket's first read. The client holds the head until that socket reads would-block and the reactor
finishes its first ready turn and waits again. After the interim write, the trace may either
show the eight-byte eventfd wake followed by two ready turns, or the coalesced `sendto`
followed by one ready turn. The first counted connection selects the choice and every
connection in the window must match it. The driver releases the body byte at the selected
turn's poll entry, which makes that turn observe the byte rather than waiting for another
reactor turn.
After the byte is read, the next blocking poll releases the reset.
Each intervening poll must return one ready event. Between connections, the trace must
show a close, a blocking poll and its one-event result before the next accept, without
an extra poll. The kit records byte offsets immediately before and after **both** dump
requests. Each cut must fall between whole trace lines. Only inside each dump may the
pending wait return `EINTR` once. The replacement wait must be outstanding in the guest
trace at the end of that dump: an async `epoll_wait` entry with no logged completion at
the cut. This does not prove the thread is asleep in the kernel.
After warmup, that same pending poll must return one event before the next accept.
After the last close, no ready result is allowed through the counted dump's end.

The witness reads Valgrind's `--trace-syscalls=yes` log with no syscall-name filter.
From the first accept entry through the counted dump it checks every serving-thread
entry **and** result against the Linux x86-64 sequence in [body-reset.mjs](body-reset.mjs).
That includes the monotonic clock reads around each turn, the optional 8-byte wake write
before the interim send, the failed write-side shutdown after reset, epoll removal and close.
One coarse-clock read can occur between the listener's would-block and the first socket
read. Only the decoded `epoll_wait` form with a nonzero wait is supported; another
reactor call, an unknown trace form, or an unmatched completion refuses the count.
In the [hosted Request Cost run](https://github.com/corten-run/corten/actions/runs/48806237123/job/150092267278),
Valgrind printed the `setsockopt` descriptor `10` as 133143986186 because it printed the full
register. The witness compares only the low 32 bits of 32-bit syscall arguments, as the kernel
does. It checks descriptor identity after that conversion and does not truncate pointers or
`size_t` lengths.
This counted case and `reset-own` disable jemalloc's timed page purges
(`dirty_decay_ms:-1,muzzy_decay_ms:-1`). In a Linux trace, the clock thread issued
`madvise(MADV_DONTNEED)` during a sweep while the serving thread waited on a private
futex after TCP socket setup. The clock thread woke that same futex before the next accept.
That wait is extra counted work, not an alternative spelling of the would-block accept.
The witness still refuses it and now also refuses off-thread `madvise` or `futex` in the
trace window, even without a serving-thread wait. The clock and its required warm and counted
watch frees stay enabled. Earlier receipts require their original kit; do not compare
their figures to v5 as a change in server cost.
This is guest syscall evidence, not a trace of arbitrary userspace work, a full check of
other threads, or a check of startup before the first accept or shutdown after the final cut.
The count includes these turns: do not compare it to a pre-change count as a server cost.
Corten reports a read failure to the pending body reader. The
trace must end with that socket closed. An answer-only capture holds just the interim
reply; it does not prove what error the server read. The count includes connection
turnover, not just error handling, and has no switch-off counterpart.
For a paired counted comparison, the difference between the largest and smallest
instruction counts on **either** build must fit the existing +0.5% budget against
the base median. If it does not, the table keeps the observed counts and medians,
but does not decide a difference for this row. An inconclusive row does not pass
as counted; keep the counts and take the measured way. Do not retry windows to
find a favorable spread. Wire, allocation, and release comparisons are unchanged.

The stalled offer uses a probe-only `serve_wrapped` transport. It holds output until
the first write has returned pending and the real socket has read the client's FIN.
It presents that EOF as `UnexpectedEof` and lets the pending writer take what it can in
the same poll. A TCP reset could not demonstrate successful delivery of the replies.
This is a controlled read error, not a TLS test or a claim that plain TCP treats FIN as
an error. The serving thread's syscall trace has to show the whole request batch, then
EOF, a single write of the small reply batch, write-side shutdown and close on every
socket. The two Callgrind dumps also have to show calls to Corten's `Conn::offer` totaling
one per connection in each window. The answer check requires all sixteen complete replies
in order. The figures include all sixteen requests per connection and the wrapper, not
just the offer. There is no switch-off equivalent to the Corten offer.

The wait is not the proof. Both kinds of run count direct external calls to `free` whose
Callgrind caller name contains `corten::watch::Clock`'s `start` or `tick` on a thread other
than the serving thread. The dumps give no Rust call-site file or line for these edges, so a
free of another kind in either clock function would count too. Each dump must have exactly
one matching call per request, all on the same non-serving thread by Callgrind's `thread:` ID:
240 before the counted window and 1,000 inside it. Matching totals do not identify which
objects were freed. A short warm-up total or an excess in the second dump can mean a late warm-up
sweep; a short counted total can mean a missed counted sweep. Either excess or shortfall can
also mean the clock frees a watch differently or the compiler lays out the call differently.
The refusal prints both totals and expectations without naming a cause. The receipt retains
the thread ID, matching calls, all direct external `free` calls and instructions per non-serving profile;
the comparator checks the same rule and cross-checks the counted profiles against the
instruction split or allocator totals.
Neither mode includes the probe's start, the first requests' one-time work or shutdown. Both
include writing a dump (775 instructions measured on the serving thread over a window with no
request, under one a request) and the serving thread's work by the clock, below.

*Which threads count.* The probe has two threads. Its first serves: its runtime is a
current-thread one, on the thread `main` starts on. The other is Corten's clock, which wakes
once a second and ran 243 instructions a tick with one connection open. Callgrind runs with
`--separate-threads=yes`, so each dump has a file per thread. The kit reads them all and reports
what the threads other than thread 1 ran and how many they were. Kept-connection cases count
thread 1 alone. Turnover cases show the split for each window and, except for the upload
cap's task-only figure above, add every thread's work to the count. Besides the turnover
sweep proof, the kit refuses a run in two cases:

1. The first thread ran less than one instruction a request: it did not serve them. The probe
   rebuilt on a multi-thread runtime with one worker is refused this way ("the probe's first
   thread ran 0 instructions for 1000 requests, so it did not serve them (2 other threads ran
   19574250)"). The kit cannot count such a probe.
2. In a kept-connection case, the other threads together ran more than the clock's ticks
   explain: 300 instructions a tick for each whole second of the window and two more (600 for
   a window under a second). The 300 allows a little more than the clock's measured 243; it is
   not measured again for each commit. Work within the allowance is reported but not counted.
   Without this check, work moved off the serving thread could look like a saving. Turnover
   cases use the sweep proof instead, including the task-only row.

The clock is also why a count is not callgrind's total at exit, nor the difference of two such
totals (a run of 240 requests and one of 1,240), which is how this kit first read it. When the
probe is stopped just before a tick, the clock's thread ends before the process does and gives
back its allocator cache, about 42,000 instructions that are in one run's total and not in the
other's: 42 a request. Stops aimed at that moment brought it out in 17 of 60 runs. With the two
dumps, 60 runs aimed the same way read `get` as 18,987 every time, the clock's thread having
ended first in 14 of them.

*A count grows with how long its window lasts.* The serving thread does one thing by the
second, not by the request: hyper keeps the `Date` line it sends and renders it again when the
second has changed, about 600 instructions each time. So a window that lasts a second longer
counts 0.6 more a request. With the 1,000 requests paced to stretch the window (on `c9666dc96`):

| Window | `get` | `post` | `Date` lines rendered |
| --- | --- | --- | --- |
| 0.9 seconds | 18,987.4 | 23,656.1 | 1 |
| 1.8 to 1.9 seconds | 18,987.4 | 23,656.8 | 1 and 2 |
| 3.7 to 3.8 seconds | 18,988.6 | 23,657.4 | 3 |
| 6.6 to 6.7 seconds | 18,991.1 | 23,659.2 | 7 and 6 |
| 17.1 seconds | 18,997.1 | 23,665.8 | 17 |

The count is not corrected for it. The line is rendered while these requests are served and is
part of what serving them cost; how many seconds a window crosses is not its length but where it
began in a second; and the 600 is this commit's, which a commit to compare could change. So
`count.mjs` prints the seconds, and two counts are compared as they are when their seconds are
alike. On the 16-CPU host these were read on, a window lasted 0.7 to 1.9 seconds for the nine
cases in that run and 0.7 to 0.8 at a depth of 16. One binary's counts agreed closely: 30 counts
of each of that run's 13 rows spanned at most 1 instruction, and 30 of `get`, `post`, `text` and
`page` with two busy loops on the probe's own CPU spanned at most 1 and read at most 1 more
(rustc 1.100.0, valgrind 3.24.0). That is that host's, not the method's. On a slower, loaded
machine, where windows last longer and vary more, the second review of the pull request that
added this kit
([#2097 Add bench/request-cost: what a request costs the server over a socket, and what an idle connection holds](https://github.com/corten-run/corten/pull/2097))
read one binary's counts up to 3 apart within one condition (24 and 22 counts each of four
cases) and up to 4 apart across the two.

The four standalone refusals with Corten's connection on (leading empty lines, the short
and long method heads, and too many request fields) hold the client's FIN. On each serial
socket, the serving thread must shut its write side and get would-block on a one-byte
receive. The driver sends FIN only after it sees the first logged poll entry with a nonzero
timeout after that receive. That entry does not show whether the kernel has begun waiting,
and the poll may already have returned when the driver sees it. The finished trace must
account for all request bytes before shut-write, pair each nonzero-timeout poll during
drain with its return, and prove EOF and close on the same accepted socket. A poll can
return zero (timeout) or the number of ready events. The receipt
does not say whether FIN woke a poll, or subtract the instructions of intervening reactor
turns. This applies to both warm-up and counted connections. Instructions and
allocations carry a separate `parked-fin/v2` receipt; an older receipt without this proof
does not count for these four rows in the current reader. Use its own kit to read an old
report.

Holding FIN until the first would-block alone fixes which path arms the drain, but does not
require that the trace reach a poll before the driver sends FIN. Waiting for the logged entry
adds that observation without delaying the request write. The fixture counts the whole window
and makes no subtraction or change to the instruction or allocation limits. It selects a
specific close sequence rather than measuring the timing of arbitrary clients. Switch-off
and post-body rows, answer capture, and the probe's code and deadlines are unchanged.
See [#2816 Own-connection refusal cases in request-cost vary more between windows than the counted budget](https://github.com/corten-run/corten/issues/2816).

**Allocations.** The same dump format, written without name compression. Kept
connections count only the serving thread and all turnover cases count all probe threads, reporting
the serving and other threads separately. Calls to `malloc`, `calloc`, `realloc`, the aligned
forms and jemalloc's `mallocx` and `rallocx` are allocations, and calls to `free`, `sdallocx` and
`dallocx` are frees; calls the allocator makes to itself are left out. A dump with fewer
allocations than requests is refused: every case allocates for each request, so it is not a
profile of them.

**Allocator bytes (report only).** A separate job after the verdict pairs requested sizes
with the usable bytes jemalloc actually supplies (its size classes). A calloc requests count
times size. A realloc contributes the full new requested and usable sizes, even in place.
Frees subtract nothing. Neither column measures retained memory or RSS.

These eight depth-one cases keep a single connection so the figure excludes connection setup
and the job needs no turnover pauses. Alongside `get` and `post`, `get-browser` adds browser
headers, `post-absolute` changes target and origin handling, `get-10-own` explicitly exercises
Corten's HTTP/1.0 persistence and `json` serializes an answer. These count the serving thread.
The static file pair, `static-range` (206) and `static-stale-range` (412 refusal), counts all
threads as in the static allocation rows, checking serving and other calls separately.

Only this diagnostic installs the [jemalloc 5.3.0 allocation hooks](https://github.com/jemalloc/jemalloc/blob/5.3.0/include/jemalloc/internal/hook.h).
The hook reads `sallocx(ptr, 0)` on a successful allocation or move and the expansion hook's
new usable size for an in-place resize. The client reads cumulative calls and both byte sums
before and after each Callgrind dump. It subtracts the counters at 240 warm-up replies from
those at 1,240 replies and divides by 1,000. A figure requires stable counters across each dump, agreement with the
same window's allocation call total, and whole calls and bytes per request. A different hook ABI,
missing or inconsistent counters, or a failed wire check gives no byte figure, not zero.
The report accepts only the driver's single JSON line with whole decimal byte counts;
duplicate fields and numbers that round to integers are invalid. Differences require
matching masked answers from the counted windows. Identical probe bytes
with matching capabilities give one observation, not a comparison.

Run `node bytes.mjs BASE_PROBE HEAD_PROBE CPU [PORT]` on Linux with Python 3 and the kit's
probe dependencies. The job summary has its own table. Each distinct build adds eight windows,
one attempt per case. Node starts each window in its own process group with a Python
subreaper to stop and reap the driver and orphaned helpers. Before each exec, Linux's
parent-death signal binds the driver to the supervisor and the probe and dump command to
the driver. Each checks its parent again after arming the signal. At 15 seconds or on
interruption Node cancels the window and resumes a stopped supervisor. If it has not
exited within another 250 ms, Node kills that child. Even an unexpected supervisor exit
kills the driver and its direct helpers without signaling a former process group.
That is at most 244 seconds of deadlines for a pair,
in a separate six-minute job including setup. No gated collector installs the hook, reads
this table, waits for it, or spends any of its retry or time budget on it.

**Native syscalls (report only).** Run `node syscalls.mjs BASE_PROBE HEAD_PROBE CPU [PORT]`
on Linux with Python 3, strace and the normal probe libraries. A separate job after the verdict takes
one native trace per distinct build for kept depth-one `get`, `post` and `get-10-own`
(HTTP/1.0 on the own connection). This covers a read, a body and an explicitly kept own
connection without tracing the whole case matrix. It neither changes nor reads the gated
counts or their retries, though [Pull requests](../../CONTRIBUTING.md#pull-requests) (item 2)
says when its totals send a change to the measured way. Identical binaries with matching
capabilities give one observation;
when both binaries are observed the masked answers for the case must match.

The driver checks each reply on one socket. The two cuts are completed writes to the
accepted descriptor at exactly the cumulative response bytes the client read after 240
and 1,240 replies. For each syscall name the report subtracts the first cumulative count
from the second and shows both the integer difference and that difference divided by 1,000.
These are **returns** in that window, including failed calls; a call blocked across a cut
belongs to the window in which it returns. The trace follows the native probe and its threads
and descendants, including the clock thread, not the Node client or the tracer. It includes
work those threads did while serving, not kernel-internal operations or vDSO calls. It
does not measure elapsed time or untraced scheduling. The existing Valgrind guest socket
witnesses answer a different question and cannot supply this count.

Only the accepting thread supplies the byte cuts and socket close. A child forked by
that thread before accept has a separate descriptor table: its calls count but its
writes and closes cannot mark the socket. An ambiguous same-descriptor write or close
refuses the trace. Every thread or process observed besides the probe itself must have
its ID returned by a successful fork, vfork, clone or clone3. The probe and every returned
child ID need a clean exit, even if the child ran before the parent resumed.

The report requires one accepted socket, both exact byte cuts and a complete trace.
A Linux child subreaper starts a guard as the leader of a fresh process group, then
starts the tracer in that group. On a normal stop the subreaper records
the tracer's only direct child from `/proc` as the probe and asks the group to finish.
The guard ignores that signal; the tracer blocks it and waits for the probe. On timeout or loss of the Node
driver the subreaper kills the group and reaps the children. It never signals the group
after reaping its leader. If the subreaper itself dies, the guard sees EOF on a private
socket and kills its own group. That covers even the initial stop, before strace attaches
to its child and `--kill-on-exit` takes effect. The tracer also has the byte window's
parent-death check. The guard runs outside the trace.
A zero is an observed difference, never a substitute for a missing name or trace.
Missing tools, a refused trace, malformed records, failed replies or an expired 30-second
window give no figure. The gated verdict does not wait for this table or use it to decide;
the review reads its totals as Pull requests (item 2) says.

How many watches accumulate before a sweep can change the number of `realloc` calls as the
clock's watch list grows. The switch cases share that call site with other reallocations, so
rather than subtract calls the kit paces the counted turnover connections: batches of at most
160, with a 1.25-second pause after the last connection closes before opening the next batch.
Warm-up still sends its 240 connections without pauses. In syscall traces of each turnover case
on builds of main and the historical switches branch, all 240 arrived in one warm-up tick
([#2431 Count a protocol switch and a close, one connection a request, in the request-cost kit](https://github.com/corten-run/corten/pull/2431)).
That leaves a capacity of 256: the watch list's vector doubles as it grows and keeps its capacity
on sweep. The paced window had at most 160 arrivals per tick in those traces, leaving 96 slots
of headroom. The six extra pauses add an estimated 7.5 seconds per allocation reading, or
60 seconds to the hosted job across both builds, before retries. Instruction windows and kept
cases do not use this pace.

The pace makes growth in the counted window unlikely, not impossible. A turnover allocation
reading is refused if any allocator function's calls, including frees, are not a whole
multiple of the requests counted, on the serving thread or across all threads. The refusal
names the scope, function, calls and requests. The JSON receipt keeps both call maps and the
batch size and pause as `pace`; the comparator checks the same rule before comparing exact
totals. The rule cannot tell even work from uneven work that sums to a multiple: allocating
twice on half the requests can pass it. A non-multiple has no figure; no calls are subtracted.

The hosted job takes a failed collection again once if time remains. If both attempts fail,
the row has `no figure` and the check fails and names the row for two distinct binaries with
`Request path: counted`. This is not a pass. Run the job again first to fill the missing row,
not to replace a decided miss. A change that really allocates unevenly takes the measured way.

**Idle memory.** The probe is started without callgrind and warmed with 50 connections. The
client then opens the connections 64 at a time (below), sends what the case says on each and reads
the answers, and waits a second. The growth of the process's `VmRSS` over those connections,
divided by their number, is the figure. The kernel's socket buffers are not the process's and
are not in it. Resident memory moves a page at a time (`getconf PAGESIZE`, 4,096 bytes on
x86-64 Linux), so two readings differ by whole pages, and one page, under a byte a connection
over 5,000 with 4,096-byte pages (13 with 65,536-byte ones), is the least they can differ by: the step of the reading, not a measured bound on
its accuracy. The run prints the growth in bytes and the page
size beside the rounded figure. Neither resident figure decides the gate.
[`idleRise`](figures.mjs) compares the growths in allocator live bytes. It allows a rise of at least four pages
([The idle floor](#the-idle-floor) says why four and not the one page of the step), and it
refuses readings over fewer connections than a page has bytes, where four pages are more than
four bytes a connection: over 40, four 4,096-byte pages are 410 bytes a connection, a step the
gate would let pass unseen.

With `--allocator` (the counted gate and the [separate diagnostic](#allocator-diagnostics)), a kit-only signal at the two resident
readings asks the probe's serving thread for an allocator snapshot, with no extra connection
or HTTP request. The reply starts with `IDLE_ALLOCATOR` and
a space on the probe's stdout and ends with a line feed. The kit skips ordinary stdout logs
and refuses an unterminated, malformed or oversized observer reply. The observer is warmed
once before the warm connections and is off for instruction and allocation counts. Each
snapshot advances jemalloc's
`epoch` and reads process-wide live bytes (`stats.allocated` less
`stats.arenas.4096.tcache_bytes`, the cache bytes across all arenas), the serving thread's net
bytes (`thread.allocated` less `thread.deallocated`), and bytes in active pages (`stats.active`).
Debian's jemalloc 5.3.0 includes cached regions in `stats.allocated`. Subtracting them distinguishes
memory still held by the app from space held by the allocator. The thread reading covers only
that thread's allocations and frees; active bytes describe allocator pages, not the process's
resident footprint. A run reports each growth as after less before, in bytes, not per connection.
The observer itself moves resident memory: in a control on one binary (three runs on, three
off), resident growth was 1 to 3 pages lower with it on. That control does not show that the
shift cancels between builds. Only live bytes decide; both collections show RSS from their
own observer-on runs. If a probe cannot
give the counters, the requested diagnostic refuses rather than falling back to RSS or reporting
missing counters as zero.

A run prints no figure, and says why, when the probe did not hold every connection: when it
closed any of them, or when its open files (`/proc/<pid>/fd`) did not grow by their number, as
when it may open fewer files than there are connections and the rest wait in its listen queue.
The kit checks both at the final resident reading. In an allocator diagnostic it checks both
again after the reply, so a connection lost during the sweep also refuses that run.
It also refuses a run whose last reading ended more than five seconds after its first connection
opened (`IDLE_READ_WITHIN` in `figures.mjs`): a connection of Corten's own HTTP/1.1 frees its two
buffers once it has waited six seconds for a request, so a later reading would find some
connections with them and others without ([design Choice 78](../../docs/design.md#choice-own-http1)).
So the kit opens the connections 64 at a time, each sending its requests and reading the answers
before taking the next. With `--addresses` above 1 it binds at most 4,096 to each client address
(it refuses more; the default single address is not bound): as a bound address's ports fill, opening slows. The 65,536 connections a host with
65,536-byte pages needs ([Pull requests](../../CONTRIBUTING.md#pull-requests)) take
`--connections 65536 --addresses 16`. On a 32-CPU x86-64 host (Linux, the default port range,
`--allocator`, the pipeline case with one request, at `ebd845844`), 65,536 opened in 1.9 to 2.2
seconds 64 at a time over 16 or 64 addresses (2.0 at 256 at a time), against 2.6 and 2.9 one
after another. Those layouts are what the bound comes from: read 64 at a time before it existed,
over 8 addresses (8,192 each) they took 12.3 seconds to the reading and were refused, and over 4
they had not all opened when the probe closed the first at its 30 seconds; both are refused now
before anything starts.
Every reading that finished gave the same live growth, 402,121,760 bytes, one after another or
64 at a time, and 5,000 gave 30,698,400 either way. Those were read in 4,096-byte pages; no
reading has been taken on a host with 65,536-byte pages, whose opening rate is its own. The kit's
5,000 open in well under five seconds (at most 2.3 seconds on a hosted runner). `--wait` (milliseconds, a second by default) takes a reading on purpose that long after
the last answer, past that check, for a person comparing connections before and after the mark: it
prints the sentence alone and refuses `--json`, so compare.mjs never reads one. A counted reading
likewise refuses a case whose kept connection waited five seconds or more between its last warm
answer and its first counted request (`keptWarm` in `figures.mjs`), since the probe's first dump
comes between them and a connection that waited past the mark would count making its buffers again.
A request on a connection waiting there is not answered while it waits, and such a run ends in
one of two ways: no answer has come for 30 seconds, or the probe closed connections first,
since Corten closes the ones it holds at its own 30 seconds and then accepts those that
waited. Which of the two comes first is a race between those two clocks; either way the run
exits 1 and prints no figure. Corten waits 30 seconds for a connection's next request unless
the app says otherwise, so a run reads only as many connections as open in that time. How long
that takes is the machine's: on the 16-CPU host these were read on, 5,000 opened in 0.4 to 1.9
seconds and
100,000 over 16 addresses (6,250 each, a layout the 4,096 bound now refuses) in 6 to 19, reading 2,641 to 2,645 bytes a connection before any byte
and 8,421 after one request (on `c9666dc96`). A run of 100,000 started in the minute after
another one, in the same network namespace, took 58 to 71 seconds to open and was refused (three
runs). The earlier run's connections were then still in `TIME_WAIT` (100,027 sockets, counted
before one of the three), which is the likely cause. Wait a minute between runs of that size, or
give each a container of its own.

**The allocator** is jemalloc by `LD_PRELOAD`, with the thread cache the image `corten new`
writes sets (`tcache_max:524288`). That image also turns jemalloc's background thread on; here
it is off, so what the allocator does is done by the thread that asked. The
probe refuses to start when jemalloc is not the allocator in use. With the 64 KiB cache of
earlier images the nine cases measured then counted up to 22 instructions fewer (`get` 18,972 against 18,987,
`unstaged` 12,838 against 12,860, `page-browser` the same).

`json-value` alone is counted with a larger thread cache for small blocks
(`tcache_nslots_small_min:1024,tcache_nslots_small_max:1024`), and with `abort_conf:true`, so
jemalloc stops the probe if it does not know those settings. With the default cache the count moved in
steps with the number of routes the app registers, which this request does not use: with 0 to 32 more
routes, `019e0af56e` read from 406,736 to 418,925 instructions a request, and now reads from 368,807 to
369,088
([#3683 Request Cost's json-value count steps by 1% to 3% with the number of routes the app registers, so a change that adds no work can fail it](https://github.com/corten-run/corten/issues/3683)).
The likely cause, which was not traced to a block size, is that one of these requests takes more small
blocks than the default cache keeps, so each sent some back to the arena and fetched them again, at a
cost that followed what startup had left there. Limits of 128, 200, 256 and 512 still stepped within
33 more routes; 1,024 reads within one instruction of 2,048 at every number tried up to 256. So the
figure leaves out work an app's allocator does have, about 9% of the whole request's instructions,
and a change that alters only the sizes or the reuse of this case's blocks, and not their number, can
pass unseen here. The allocations are counted as before. Do not compare the figure with one taken
before this.

## What a count is not

1. Not a property of Corten alone. The count is of this probe's binary, run one way. Beside
   Corten's commit five things move it: the allocator's setting and how long the window lasted,
   both above, and these three.
   - The program. The same request to the same commit costs a different number of instructions
     in a program with other routes, or one that also serves TLS, because the compiler lays out
     and inlines the connection's and the router's code by everything that uses it. Never
     compare a count from here with a count of another program.
   - The probe's source. A page carries an id made from where its markup is in the source. A
     comment that moved the probe's markup two lines down changed that id, 22 bytes of the
     answer, and `page-browser`, which compresses the page, read 162 instructions more (221,971
     against 221,809) where `page` read the same. Compare counts taken with one checkout of the
     kit.
   - Where it is built. The directory's name is in the binary. `c9666dc96` built in five
     directories gave five different binaries. Four counted every case within 2 of each other.
     The fifth counted 32 to 37 more on seven cases (`get` 19,019 against 18,987) and the same
     on `unstaged` and `pipeline`, on every repeat and however the count was read. Two commits
     with the same crates built one after the other in one directory gave the same binary, byte
     for byte. Build every commit of a comparison in one directory.
2. Not time or cycles, and not the kernel's work: see the table above.
3. Not HTTP/2, TLS, or chunked or unknown-length HTTP answers: the client reads ordinary
   answers by `Content-Length`, including the sized stream, even when the request is chunked.
   The one exception is `idle-feed-own`: it reads one complete opening SSE chunk, then clean
   EOF after its own FIN. That is not general support for chunked answers.
   The switch reads the 101's head and
   post-upgrade bytes through EOF instead.
4. Not an app's runtime. The probe serves on one thread; the app `corten new` writes runs a
   runtime of several. Even the turnover counts that include all probe threads do not measure
   what those threads cost each other. Kept-connection counts exclude work on other threads
   and refuse it above the clock's allowance.
5. Not memory under attack. Peak memory under a list of hostile clients needs those clients and
   a sampler of the container's memory, which this kit does not have.

## The probe and placement runs

The probe is shaped as the placement kit asks of a plan's probe
([`bench/placement`](../placement/README.md), `probe.dir`;
[design Choice 72](../../docs/design.md#choice-placement-runs)), so that a plan for such a run
can name it for these requests rather than write another: its binary is called `probe` and it
takes Corten from `../work/crates/corten`. It is started as `<bin> <port> <configuration>`, says
`READY` on standard error once it listens, and `PROBE_ALLOCATOR` makes it refuse to start under
another allocator, which a plan's `probe.start` would have to say. Three placement plans have
been run with it: the two [connection on/off plans](https://github.com/corten-run/corten/blob/fc9f13cc68ddea133dfc9326a7320fb76a487f0b/docs/design.md#L14839-L14854)
and the [header-name plan with Corten's connection enabled in both builds](https://github.com/corten-run/corten/blob/fc9f13cc68ddea133dfc9326a7320fb76a487f0b/docs/design.md#L14581-L14589).
Their records are under the tag `evidence/own-http1-on-off-2361`. None reported the placement
spread needed to interpret differences in instruction counts between commits. The
[header-name pilot's spread estimate](https://github.com/corten-run/corten/blob/4ef809bf642e65c7cefb774910d5db86c18018a3/own-http1-on-off-2361/own-http1-head-names/run/getbrowser-pilot/results/report.md#L9-L11)
sized its cycle run; it does not settle that question. A difference of a few tens of
instructions, as the 32 to 37 above, may be where the code was placed and not the change.

## The hosted job

The `Request Cost` workflow ([`.github/workflows/request-cost.yml`](../../.github/workflows/request-cost.yml))
counts a pull request against its base when it changes what the probe is built from or counted
with, so its author prepares no host. It counts when the pull request changes `crates/corten`,
`crates/corten-macros`, `crates/corten-feed`, `crates/corten-protocol`, the root `Cargo.toml`
or `Cargo.lock`, this kit, the workflow, the script that scopes it, `.node-version` or a
`.gitattributes` in any directory (which says what the archive `build.sh` builds from holds),
and otherwise says in its summary that it counted nothing, and passes
(`scripts/benchmark-scope.mjs`, by the diff of the pull request's merge against the base). A
scope step that says neither fails the job. The Catalog-only policy is in
`scripts/catalog-scope.mjs`; this job neither loads it nor counts for a change confined to it.
The probe enables `feed` on both builds for `idle-feed-own`, so it uses all four crates.
Read older counts with their original probe and feature set. The probe is a workspace of its own
with its own release profile, so a profile or a `[patch]` changed in the root's `Cargo.toml`
selects the job and is not what either probe is built with: such a change is measured, by the
fourth kind of item 2.1's list. The root's `.cargo` configuration is in neither build and
selects nothing.

A draft pull request is not counted: the job skips its preparation and readings, and the
`request-cost` verdict fails with a note that the count runs once the pull request is marked
ready for review, which starts a run of its own.

It builds once, reads two disjoint parts in parallel, and leaves the comparison to the required
`request-cost` verdict. Base and head still share a CPU for each row. Kept and idle readings,
plus every other turnover allocation in turnover-plan order, stay together on one runner; all
turnover instructions and the remaining turnover allocations use the other.

1. Preparation uses [`job.sh`](job.sh) to build the probe against the merge base and then against the head, in one directory, with
   the kit of the pull request's merge, so the probe's source is the same for both. The head
   is counted against the commit where it left the base's branch, not as merged: what the
   base gained since is in neither build. The build limit is 420 seconds. An unsuccessful
   build leaves its error or `timeout`'s status and timing, as below. That build is not run at
   all, whatever it left, and the table is written without its figures. A successful build
   leaves its probe's SHA-256, which the log prints (`the probe built against base: sha256 ...`).
   Preparation uploads the same build outputs for both readers.
2. Each reader verifies the executable checksums before running either probe. It uses
   `job.sh read --reuse-identical --part` to take its answers and the readings
   [`compare.mjs`](compare.mjs) names, pairing base then head for distinct probes, or reading
   just one set for matching binaries and capabilities. Kept takes kept instructions (three windows
   each), five depth-16 rows, kept allocations, the six idle readings and the allocations of the
   first, third, fifth and so on turnover cases in plan order. Turnover takes all turnover
   instructions and the remaining turnover allocations. The moved allocation runs need no answer
   capture; turnover answers are still captured just before the turnover part's first instruction.
   A failed answer capture leaves later cases eligible for capture. A kept answer is saved only
   after the socket closes with no bytes left over.
3. Each reader samples the clock just before starting `timeout` and starts no reading at or
   past `STOP_AT`, 45 minutes from its own first step. This keeps each reader's checkout,
   tool setup and download within its budget. The split addresses the earlier serial run that spent
   its budget before completing allocation rows ([#2848 Request Cost can spend its 36-minute budget before counting every allocation row](https://github.com/corten-run/corten/issues/2848)).
   Otherwise the job gives the reading the
   remaining time at that sample, at most 120 seconds. A launch can cross the cutoff after
   the sample, and a stopped run can take 10 more seconds to end. The 51-minute job limit
   leaves time to seal and upload the part, not a guarantee.
   A failed reading, including a turnover allocation window with a non-multiple, gets one
   retry (at most two attempts) in the same job if time remains. The job keeps the status
   and timing for statuses 124 and 137, and otherwise the kit's error, its last line or its
   exit status. If neither attempt gives a count, the summary says `no figure` for the row
   and lists each reason under **Runs that gave no figure**. A reading is never taken again
   for its figure.
   When `body-reset-own` refuses an unsupported syscall, the uploaded `.refused` line and
   the verdict summary show the traced name and number, argument types and digit widths
   without values, and the expected step. The one-based entry index counts serving-thread syscall
   entries from the first accept in warmup and starts over after the warmup dump. The line
   is bounded; the raw Valgrind log is not saved as evidence.
4. The verdict verifies the two parts against the checkout, run and attempt, build records,
   and exact disjoint file inventories before assembling the original comparison input. A
   missing, wrong or failed part cannot pass as a scope skip. Cancellation or a skipped
   comparison on a counted run cannot count as a completed verdict. To retry an inconclusive
   verdict, rerun the full workflow with `gh run rerun <id>`, not `--failed` or `--job`.
   A partial rerun can leave the build or readings in a previous attempt, and the verdict
   does not combine artifacts across attempts. A full rerun rebuilds both probes and takes
   both readings again. The verdict runs
   `compare.mjs` on the joined directories with the pull request's description, and
   writes what it prints to the job's summary: for each case base, head, the difference and
   the percent, every count of every run with its longest window and the most that other
   threads ran in one, the allocator's calls, every idle run's live growth in bytes with its
   resident growth and what base's runs allow, each idle run's line with its resident
   before, after, growth and page size, each attempt that gave
   no figure, and one
   line of verdict. The summary names the compiler that built the probes, and the CPU model,
   tools and elapsed readings for each part. The required job passes only when the scope proves
   there is nothing to count or the comparison completes and passes.

From the repository root, run `node scripts/request-cost-record.mjs PR_NUMBER [ATTEMPT]` with
an authenticated GitHub CLI. It reads the latest attempt by default, or the attempt number
you give, and lists commands for the run's other attempts. It prints the verdict table and
the same attempt's native syscall totals and requested and usable allocator bytes.
The two report-only jobs write to their logs as well as their summaries.
The reader checks each table against the SHA-256 of its
summary and stops on a mismatch. It notes a missing, skipped or unavailable report instead
of dropping the verdict. For older reports without a checksum in the log, see the job
summary. The script reads one attempt at a time when the PR head has a single run.
If the head has more than one run, read each run's hosted job summary instead.
[Report each run and attempt separately](../../CONTRIBUTING.md#pull-requests).

The hosted job starts with a fresh directory. When reusing one locally, `job.sh read` clears
known readings and case captures from both sides before looking for a probe or checking the
cutoff. It leaves unrelated captures and the build records alone. `compare.mjs` compares only
validated case captures; `job.sh read` does not compare the directories. It appends its `answers` and
`readings` times to `seconds`, so that file also holds the times from prior invocations.
`compare.mjs` does not read it.

`compare.mjs` holds the figures to the rule of
[CONTRIBUTING.md](../../CONTRIBUTING.md#pull-requests) (Pull requests, item 2.1, Counted): no
case's instructions a request more than +0.5% over base's by the kit's medians, no case's
allocations up, and no idle reading that rises by
[`idleRise`](figures.mjs): head's median live growth exceeds base's median by more than
the larger of base's three-run span and four pages ([The idle floor](#the-idle-floor)).
At a 16,384-byte allowance, an increase of 16,384 live bytes passes and 16,385 fails,
regardless of resident growth. The kit still requires each whole reading: the specified case,
requests and connections, complete allocator counters and sweep times, and resident before,
after, growth and page size. Missing live bytes mean no figure. The job's connections stay 5,000: on a runner whose page
has more bytes than that (65,536-byte pages), four pages are more than four bytes a connection
(52), and `idleRise` refuses the reading; `compare.mjs` refuses six runs not all of one page size before
asking `idleRise`. Either way the reading is not decided and cannot be counted. Allocation
rows compare the allocator's exact calls over the same requests: 16,004 against 16,000 in
1,000 requests is a rise even though both print as 16.00. Turnover and static-file allocation
rows have no figure unless each allocator function's calls are a whole multiple of the
requests counted, both on the serving thread and across all threads. Turnover allocation rows
also require the paced window described under [Allocations](#how-a-number-is-read). Both kinds of turnover
reading must carry the sweep proof.

An ordinary answer capture contains one whole answer by its `Content-Length`, with nothing
after it, and must match the case. Static 304 captures are header-only: the probe requires
no `Content-Length`, although [RFC 9110 §8.6](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.6)
permits it when it equals the size of the corresponding 200 content.
Static ETags are retained; only other cases' ETags and the Date are masked. Static
answers must not advertise `Accept-Ranges` ([Choice 37](../../docs/design.md#choice-asset-ranges)).
The static 206 and 304 must both retain `Vary: accept-encoding`, and the 304 must
send one IMF-fixdate `Date` before masking it to `-` for saved replay. The
unconditional and stale-validator controls must both return the whole `200`
with the same encoding offer as the matching request. Both identity 304s settle in the
asset handler: the pass-through App marks an identity offer before middleware
and the middleware keeps that mark. The zstd case without middleware also
settles in the asset handler, which selects the weak tag for the unchanged
offer. Only `static-304-zstd-pass` defers revalidation until after middleware,
when compression finalization selects the coding and keeps its weak tag.
Only these four revalidation cases use header-only 304 framing. The kept count
checks for unread response bytes after the window, through socket close.
The post-body pair instead has two length-framed answers in
order, each checked against its request. An abandoned-upload capture keeps the exact interim
100 before its length-framed 503; neither frame may be missing. A switch capture contains the 101 head and exactly
the expected WebSocket close frame. There is no `Content-Length` or `Transfer-Encoding` on
that 101: the client reads through EOF, and the comparator bypasses the length parser and checks
the complete saved bytes with the case oracle. `tunnel-own` is read and checked so too, its 200
without framing and the four bytes behind it. The unsendable head capture also bypasses the
length parser: it must exist and hold exactly zero bytes. The `idle-feed-own` capture also
bypasses it: it must hold exactly the opening SSE chunk and then clean EOF after the client's
FIN. Anything else is no figure or no answer, and a
reading with no figure on either build, a case either build
gave no answer to, an idle reading not decided, and a base that did not build are each a case
that cannot be counted. The
job fails when the head does not build, whatever is declared.

`compare.mjs` treats the missing switch as a fact about a build, not about one file. Base's
kept switch-on rows require a `without` build record and the probe's exact refusal in place
of every kept switch-on figure and capture. Turnover rows also require every turnover
switch-on refusal. Missing or contradictory turnover evidence is a miss but cannot remove
the waiver for kept rows. A waived row with valid head evidence is `not compared`, neither
passing nor failing; the verdict names what was not compared. The same checks apply to head
whether or not base can run the switch:
for idle memory, all three runs must give a figure in one page size with at least as many
connections as the page has bytes. Missing or invalid head evidence is still a miss, even
when neither probe can turn the switch on. A change whose code only the skipped rows would run is still of
the fifth kind of item 2.1's list.

The kit, and so the probe's source, is the checkout's for both builds: a pull request against
a branch whose Corten has `App::own_http1` but whose kit has no switch-on rows counts them on
both builds and compares them as any other.
The description's line says what a miss does:

| The description says | The rule holds | It does not |
| --- | --- | --- |
| `Request path: counted` | Passes | Fails, naming each case, and says the change is then measured |
| `Request path: measured` | Figures are reported and decide nothing; build failures still apply | The same |
| No such line, or more than one | Passes, and names the line to add | Fails, and names the line to add |

A declaration line is a line of the description's text, as it is written, that is
`Request path: counted` or `Request path: measured` from its first character with nothing
after it but spaces, whether the line ends in a line feed or in a carriage return and a line
feed. The description declares a way when it holds exactly one. The job reads no Markdown,
so such a line counts wherever it stands, in an example's block, a quote or a comment as in
the text, and a description that says the line and also quotes it whole in an example holds
two: more than one is read as none, whether or not they agree. So write the line once, on a
line of its own, and where the description speaks of the line, write it inside a sentence.
The verdict says what was read: the way and its line's number, that there is no declaration
line, or how many there are and at which lines. When two different binaries answer differently,
those cases are named above the table and fail nothing: a change may be meant to change an
answer, and the review weighs a count of two different jobs. A page names its build by a hash, in
the runtime's URL and in its shell key. Pages that differ in that alone are the same answer, and
the verdict lists them on their own.

**One binary.** Hosted `job.sh read --reuse-identical` rehashes both probes. If their
checked SHA-256 and exact HTTP/1 capability records match, the checkout's kit and runner use
only head's probe. The verdict is `One binary: nothing compared.`, with the checksum; a
complete single observation passes regardless of the description, and missing or refused
evidence is reported and fails the single-observation run. There are no synthetic base
readings, deltas or A/A claims. The hosted report requires the read job's collection receipt
for either path. It binds both probe hashes (or a failed build) and, for the single set,
both saved capability records. A rebuild removes the receipt. A missing or conflicting
receipt cannot select the legacy report.
To study runner spread explicitly, use `job.sh read` without
`--reuse-identical`: the earlier two-set report still reads those A/A figures without applying
the comparison thresholds. [Design Choice 76](../../docs/design.md#choice-counted-or-measured)
records the reason. Builds that are two binaries are compared as above, whatever the change is: a change
that is not to rendering, the runtime or the request path but changes the probe's binary
(a comment can: built as `build.sh` builds it, with Corten's crates as at `4fd6fd348`, the
probe differed from the unedited build when a comment was added at the top of
`crates/corten/src/app.rs`, moving every line below it. It matched the unedited build when a
separate edit added a different comment at the end, one build of each version. The line
numbers a panic's location carries are a likely cause, not checked) and misses is measured,
by item 2.1 as it stands. The job's verdict is of the comparison it ran and nothing earlier:
whether an older miss still keeps a pull request measured is read in review, by
[item 2.1](../../CONTRIBUTING.md#pull-requests), which since 2026-11-29 excepts an idle miss
by resident growth beside unchanged live bytes.

The description is the one the event carried when the run started. A line added afterwards is
read by the next run a push, a reopening or marking the pull request ready starts, not by a
rerun, and an edit starts no run, since it would count the same commits again and so draw them
again. Converting a pull request to draft and marking it ready again counts the same commits
again too, and is held to the rule below against taking a count again for its result, as a
reopening is. So a
red check on a pull request that has since declared `measured` stands, with its reason in its
summary, until such a run: a maintainer reads the summary and the description as it now is,
and the check's color only for the commit and description it ran with. The check is required
on `main`, so unless the maintainer bypasses it with a written reason, that pull request does
not merge until such a run has read the line and passed. Under `measured`, the figures do not
set the hosted job's status; an ordinary head build failure still fails the job. A green job
is not a pass in review: the original counted miss remains in the description, and a cycle
pass cannot clear it under [item 2.1](../../CONTRIBUTING.md#pull-requests). The proposed
unaffected-case exception is not available until this kit prints a reach map. For
`body-reset-own` or `reset-own`, measured cycles decide an instruction row made inconclusive
by the window span rule. This is not a waiver for a decided counted miss; [#3515 Make Request Cost's reset-own windows count the same work, so its noise stops failing unrelated counted changes](https://github.com/corten-run/corten/issues/3515)
keeps the reset-own client and serving-thread work aligned before this rule is reached.

**Build and reading exits.** GNU `timeout` returns 124 when it stops a command at its limit
and 137 when it has to kill it. A command that exits 124 on its own or is killed by something
else can give the same status. An early exit can look late if the calling shell does not run
again until after the limit, so status and elapsed time cannot prove what stopped the command.
The job reports both without classifying the cause, for example
`the build ended with status 124 after 420 s (limit 420 s)`. The seconds are rounded down and
include time spent waiting for the command to exit after a signal. A **build** that returns
124 or 137 on either side leaves no pair to compare: `Nothing compared:` names the side and
reports the record, and the job exits 1 whatever the declaration. It does not say the change
broke the probe. An ordinary head build failure keeps its verdict even if the base returned
124 or 137. A build that consistently exceeds its limit keeps the job red however often it
is run again. Fix what takes too long or change the limit; rerunning is not the remedy.

A **reading** that returns 124 or 137 leaves a refusal line, for example
`the reading ended with status 137 after 130 s (limit 120 s)`. Like any failed reading, it is
tried once more if time remains. A row still missing a figure says `no figure`, and **Runs
that gave no figure** lists each refusal. A reading that gave a figure on its second attempt
is marked `taken again, and counted`. Other compared rows still decide as in a full table.

**Running the job again.** The maintainer ruled on 2026-11-27 that a job that decided nothing
may be run again. The option as offered: "a run that printed no comparison table decided
nothing, so running it again is not taking a count again, and this includes a head build or
readings cut off by a time limit". Separately, the maintainer ruled that the run on the commit
being merged decides. A push made only to draw a new count stays forbidden by the existing
rule against taking a count again for its result, whether or not a row was decided. Review is
where that is caught.

This pull request reads the first ruling to include a table with no decided row, not just a
job with no table. When at least one row was decided, those rows stand, including any miss;
a missing reading does not make them replaceable. The pull request also treats reopening
solely to draw a new count like a push for that purpose. These are the pull request's
interpretations, not additional rulings.

A verdict that the probe did not build against head for an ordinary reason, not a 124 or 137
record, is a decision even with no table row decided and whatever happened to base. Fix the
change rather than rerunning the job to replace that verdict.

A green check is evidence for a reviewer to read, not an attestation: the counts are of the
pull request's own tree, by its own workflow, scope, kit and comparison. A pull request that
changes any of those has that change reviewed for what it does to the verdict. Being required
makes the check no more than that: it is green for a pull request it did not count, for one
whose builds are one binary, and for one that declares no way when the rule holds. Under
`measured`, figures alone cannot make it red; an ordinary head build failure or a
`Nothing compared:` build verdict still does
([CONTRIBUTING.md](../../CONTRIBUTING.md#pull-requests), Pull requests, item 2.1, Counted).
The kit checks whether the archived base can compile the call, and checks the record against
its outputs. A change confined to head's framework source cannot change the archived base,
but a change to this shared kit can change how either probe is built or checked. A green
check is not independent evidence that base lacked the method or that its switch-on rows ran.

The same comparison of two builds counted on a host of one's own: put the `--json` outputs
in files as `--readings` names them, keep the `--answers` captures and their `.http.connection`
records under `answers/`, and copy each binary's `.own-http1` file to `own-http1` in its readings
directory, as `job.sh read` does.
Keep the kit revision with saved readings. Reopen older results with the kit that produced
them; a newer kit can require cases the older kit never ran.

```sh
node bench/request-cost/compare.mjs --readings
node bench/request-cost/compare.mjs <base's directory> <head's directory> --description <file>
```

For a local one-binary verdict, start with fresh results directories. For each side, take
all readings and answers with one unchanged executable and write that exact file's hash in
its results directory (`sha256sum < "$probe" | cut -c 1-64 > "$results/sha256"`, with `probe`
and `results` set to those paths; 64 lowercase hex digits and a line feed). Do not reuse a hash
from an earlier build or replace a probe while taking its readings. The hashes are the caller's
evidence: `compare.mjs` reads the files but does not verify them against a binary. Omit them if
you cannot tie them to the readings. If either hash is missing, unreadable or malformed, or
the two hashes differ, the regular comparison applies.

What hosted runners gave, in the job's first four runs, for the pull request that added it
([#2124 Count what a request costs for a pull request against its base in a hosted job](https://github.com/corten-run/corten/pull/2124)):
`651d61f71`, `28d9af174` and `20960f56d`, each against `1bef46229`, and `1df3829c6` against
`aa526350f`, each base's crates the same as its head's, so that a run's two probes were one
binary, byte for byte (the second, third and fourth runs printed their checksums). Each runner
had 4 CPUs, of an Intel Xeon Platinum 8573C, an AMD EPYC 9V45 and, twice, an AMD EPYC 7763,
with valgrind 3.26.0 and rustc 1.100.0:

1. The job took 5 minutes 19 seconds, 4 minutes 7, 5 minutes 42 and 5 minutes 46. In the
   first, third and fourth, the probe built against base, with nothing built before, in 52, 64
   and 63 seconds, and against head, with base's crates built, in 40, 39 and 41; the 62 runs of
   the kit took 193, 212 and 212. The second restored the first's compiled crates from a cache
   (66 MB), as the workflows' other Rust jobs do: 32 and 26 seconds to build, and 154 for the
   runs, on another runner. Installing valgrind, jemalloc and libzstd's headers took 8 to 13
   seconds. That is one run with a cache beside three without, on runners that differ, so
   what a cache saves was not measured; the job ends in about five minutes and keeps none.
2. No run was refused, of 248. The runners allow 65,536 open files, each idle run's 5,000
   connections opened in 0.2 to 2.2 seconds, and 13,215 to 13,979 sockets were in
   `TIME_WAIT` when a job's last run ended.
3. In the first three runs each row's eighteen counts, six a job, spanned at most 1
   instruction in all 13 rows, on the three CPU models alike (`get` 18,504 and 18,505,
   `page-browser` 219,794 and 219,795), which is as close as the 16-CPU host under
   [How a number is read](#how-a-number-is-read) read one binary. In the fourth, twelve rows'
   six counts did, and `get`'s spanned 3, base's being 18,387, 18,388 and 18,390, where the
   budget is 91. In no run did a median differ from the other build's by more than 1, and
   every allocation count was the same.
4. An idle reading's six runs spanned 0 to 4 bytes a connection in a job (over the four:
   8,430 to 8,433 after one request, 12,521 to 12,525 after three of a browser's, 2,655 to
   2,661 before any byte). In a fifth run, of `bd7506d60`, the six before any byte spanned 5,
   2,657 to 2,662.

The historical resident-memory rule could read a rise between two builds that were the same. The
simulation below models resident spans, not allocator live bytes. That rule compared two
medians of three by a span of three, or four pages when that is more: base's growths within
four pages of each other and a head five pages above base's median would be one. A model says
how often, not the runners. When the rule compared the figures a connection by base's span
alone, with every run drawn independently from one distribution, it did so in 8.7% of
comparisons and 23.8% of jobs, a job being three readings, when the draws are normal, and in
5.5% and 15.7% when they are normal with a standard deviation of 1.5 bytes a connection and
rounded to whole bytes. On the growths, with that standard deviation over 5,000 connections
(7,500 bytes, 1.8 pages of 4,096), each draw rounded to whole pages and the mean placed
anywhere in a page, the same draws read one by base's span alone in 5.9% of comparisons and
16.7% of jobs, with one page allowed, the rule until 2026-11-27, in 5.4% and 15.3%, and with
the four pages now allowed in 0.38% and 1.1% (each simulated, 1,000,000 jobs): most of the
fall from 8.7% to 5.4% is the rounding, the one page took away about half a point more, and
the four pages take away nearly all the rest at that spread. The model is
[`idle-model.mjs`](idle-model.mjs), which no check runs and which decides nothing: one seed
gives the same figures each time, and `node bench/request-cost/idle-model.mjs 1000000 1`
gives these. The figures before four pages are those the description of
[#2149 Let the counted gate allow an idle reading's own resolution, and print it beside each figure](https://github.com/corten-run/corten/pull/2149)
gave, which kept no script. The kept one was written again from that description's words on
2026-11-27, and at seeds 1 and 2 it gives each of them again within 0.12 of a point (the
farthest is 15.18% of jobs with one page at seed 1, where 15.3% stands above), and for four
pages 0.38% of comparisons both times and 1.13% and 1.12% of jobs (Node 24.22.1, the script
as it is at `3603a9856`).

The spread is an assumption, 1.5 bytes a connection for every reading, which the comment that
first gave the model fitted by eye to the spans the hosted job had then read, and not a rate
seen on runners: a wider one gives more. It fits the hosted runs this page cites poorly. In
the nine under [The idle floor](#the-idle-floor), base's span of three averaged 6,827 bytes
after one request, 4,551 after three of a browser's requests and 18,660 before any byte, where
the one spread gives about 12,700 for each: two readings are narrower than assumed and the
reading before any byte is wider. With a standard deviation for each reading that brings the
model's mean span near those (0.81, 0.54 and 2.2 bytes a connection, a crude fit to nine runs
a reading), the same script reads a rise with four pages allowed in 0.71% of comparisons and
2.1% of jobs, all of them, to that figure, on the reading before any byte, and with one page
in 3.4% and 9.8% (`node bench/request-cost/idle-model.mjs 1000000 1 0.81 0.54 2.2`; seed 2
gives 0.71% and 2.1%, and 3.4% and 9.9%). In this model, two builds of one binary would read
as an idle-memory miss under the two-binary rule about once in fifty jobs with four pages,
not once in ninety, and about once in ten with one page, not once in seven. These are not
failures of the required check: a job with one binary passes uncompared. In the 27 hosted
readings the largest rise, 16,384 bytes, was on the reading before any byte. None of the five
runs read such a rise, whose figures were compared, not their growths, which those runs did
not print. A job of two different binaries that fails on idle memory alone is to be read with
that in mind; its readings are not taken again for their result.

## The idle floor

The initial live-byte floor keeps the four-page allowance of the former resident-memory rule.
In the [hosted self-comparison](https://github.com/corten-run/corten/actions/runs/46129076580/job/140930069470),
live growth spanned 0, 0 and 2,048 bytes across six readings per case (after one request, after
three browser requests, before any byte). The 16,384-byte floor covered all three; this is not
a bound for every runner. The measurements and simulations below concern the older RSS rule.

The least a rise of idle memory is allowed, whatever base's runs span, is four pages of the
size the runs were read in: 16,384 bytes in 4,096-byte pages, under 3.3 bytes a connection over
the default 5,000, and four bytes a connection over 4,096, the fewest connections `idleRise`
takes a reading in such pages over. It was one page, the step of the reading, until
2026-11-27, when the maintainer raised it to four
([design Choice 76](../../docs/design.md#choice-counted-or-measured) records the ruling). It is
a ruling on readings, not a measured bound, and the readings are these, each of head's median
over base's, over 5,000 connections from one address in 4,096-byte pages, in pull requests
whose descriptions say that nothing they add is held for a connection:

| Pull request | Reading | Where | Base's three growths, bytes | Head's three | Head over base | Base's span |
| --- | --- | --- | --- | --- | ---: | ---: |
| [#2176 Read a route's query in one pass, decoding only what is escaped](https://github.com/corten-run/corten/pull/2176) | after one request | hosted run 45925331794, against `0ccda3bc9` | 42,147,840 42,147,840 42,147,840 | 42,151,936 42,156,032 42,151,936 | 4,096 | 0 |
| the same, the same two commits | after one request | another host, as its description gives it | 98,054,144 98,054,144 98,054,144 | 98,058,240 98,054,144 98,058,240 | 4,096 | 0 |
| [#2185 Hand on a request's body that has already ended without wrapping and boxing it](https://github.com/corten-run/corten/pull/2185) | after three of a browser's requests | hosted runs 45924526246, against `cbca34579`, and 45931927301, against `e8734f929`: the same growths in both | 62,603,264 62,599,168 62,603,264 | 62,611,456 62,611,456 62,611,456 | 8,192 | 4,096 |
| the same, the second run's two commits | after three of a browser's requests | another host, as its description gives it | 99,971,072 99,966,976 99,966,976 | 99,979,264 99,975,168 99,979,264 | 12,288 | 4,096 |
| [#2194 Tag an answer given its scope's lines in one pass without searching its lines](https://github.com/corten-run/corten/pull/2194) | after one request | hosted run 45951160493, against `e87ad02da` | 42,147,840 42,147,840 42,156,032 | 42,156,032 42,164,224 42,156,032 | 8,192 | 8,192 |

The hosted rows were read from those jobs' logs (valgrind 3.26.0, rustc 1.100.0); the two of
another host are the descriptions' and were not read from a log. Under one page the first two
rows were at the limit, the third and fourth over it, and the fifth at the limit base's span
set. In the nine hosted runs of those three pull requests that had run to their end when they
were read (27 readings), base's own three spanned 0 to 40,960 bytes, and head's median was
above base's by 4,096 in seven readings, by 8,192 in three and by 16,384 in one, whose base
spanned 20,480; it was the same in twelve and below in four.

What made the pages was established in none of them. The description of the second pull
request reads its reading over 1,000, 2,500, 10,000 and 20,000 connections as well, on that
other host: for the two commits of the fourth row, three pages over at 5,000, head read one
page over at 1,000, and at the other three counts base's own runs are 21 to 513 pages apart,
which hides a difference of this size. So where it can be seen the difference grew with the
count, from one page to three where the connections grew five times: less than in proportion,
and more than none. Whole pages cannot tell pages the process touches by where the allocator
puts things from a cost of two to three bytes a connection, which is 2,000 to 3,000 bytes over
1,000 connections, no page or one, and 10,000 to 15,000 over 5,000, two to four. The readings
fit either and show neither: no run says what the pages are, so memory a connection holds is
not ruled out.

What the floor gives up, and keeps:

1. A cost under about 3.3 bytes a connection is not seen at the default: it reads at most
   16,384 bytes over 5,000 connections, which passes. Under one page that was about 0.8. A
   reading is whole pages, so a cost of 4 bytes a connection, 20,000 bytes, can read as four
   pages or as five.
2. 8 bytes more a connection is 40,000 bytes over 5,000 connections and 32,768 over 4,096,
   each more than the floor, so by arithmetic it is still a rise wherever base's span is
   under it. No run has read an added field, and resident memory moves by the allocator's
   size classes, so a field can read as nothing or as more. A span of base's over four pages
   governs as before, and hides more.
3. It is one rule for both page sizes. In 65,536-byte pages four pages are 262,144 bytes, over
   at least 65,536 connections, so at most the same four bytes a connection. No reading in
   such pages stands behind that: every reading above is in 4,096-byte pages, and that a
   process which touches a few more pages does so whatever their size is reasoned, not read.
   The hosted job, at 5,000 connections, still leaves such a runner's readings not decided.
4. The fewest connections stay the page's bytes. Keeping the floor at a byte a connection
   would take 16,384 connections for 4,096-byte pages and refuse the default 5,000, the
   setting the ruling names and every reading above was taken at.

Items 3 and 4 are how the ruling was read when the rule was written, with no separate ruling
behind them: it spoke of 16,384 bytes over 5,000 connections, which are four 4,096-byte pages,
and not of the other page size or of four bytes a connection over as few as 4,096.

## Tests

`node --test bench/request-cost/*.test.mjs`, which `npm run check` runs file by file. No test
runs the probe, valgrind or cargo: [`stand-in.mjs`](stand-in.mjs) and scripts on `PATH` stand in
for them. On Linux with strace and Python 3, a stand-in probe under a real tracer also
checks cancellation while the tracer is stopped and cleanup after supervisor death.
A stand-in tracer holds its child stopped before attachment to test that interval too.

| File | What it holds |
| --- | --- |
| `requests.test.mjs` | Each case's request byte for byte, its `HOSTS`, switch and access-log settings, and the answer it must get, splitting a connection's bytes into answers, the masking |
| `figures.test.mjs` | The arithmetic of a count and of an idle reading, and when a window or a run is refused |
| `allocations.test.mjs` | Reading a profile |
| `probe.test.mjs` | The client against a stand-in server: every request sent, whole batches at a depth, an answer that is not the case's refused, an answer that never comes |
| `run.test.mjs` | `count.mjs` and `idle.mjs` against the stand-ins: the counted window and thread, per-case `HOSTS`, `PROBE_OWN_HTTP1` and `PROBE_ACCESS_LOG`, observer-on allocator readings, and refusals, including what a probe without the switch leaves |
| `build.test.mjs` | `build.sh` with a stand-in Cargo: refused directories and lockfile versions, failure leaving neither binary nor capability record, and the diagnostic that permits `own-http1` to be disabled. Also pins the probe markup's source positions |
| `compare.test.mjs` | `compare.mjs` against two builds' directories: budgets, the four-page idle floor and larger base spans, undecidable idle readings, malformed or missing evidence, build failures and timeouts, declarations and checksums, verified switch absence and invalid head evidence, and the separate allocator report |
| `job.test.mjs` | `job.sh` with stand-ins in a checkout made for it: merge base, checksums and capability records, build failures and timeout statuses, reading retries and cutoffs, clearing reused evidence, and collecting separate allocator diagnostics |

`run.test.mjs` (but its refusals of an option), `build.test.mjs` and `job.test.mjs` need Linux
with `sh` or `bash` and `git`. The byte-window tests also require Python 3 as `python3`.
The markup position check runs on any platform. The
unreadable-checksum test needs unprivileged Linux.
The hosted check runs on Linux. What no test covers is checked by running the kit: the probe
itself, callgrind's own dumps, and a real build. Of the hosted job, the workflow's own steps
around `job.sh` have no test but the workflow's shape (`scripts/benchmark-scope.test.mjs`).

The resident memory `idle.mjs` reads in `run.test.mjs` is the stand-in's. For resident memory it
reads the probe's `/proc/<pid>/status`; the tests start it with `node --import` of
[`stand-in-status.mjs`](stand-in-status.mjs), which turns that read into one of the status
`stand-in.mjs` writes, and nothing else loads that file. The stand-in's status is 10,240 kB and a
page each connection it closed left behind, and two pages more for each open connection and one
for each request answered on it. Each idle run that reads it and prints a figure is checked for
its exact before, after, growth and figure, so a run that read memory once, or read its before
ahead of the warm connections, fails. Two runs are checked less: one starts `idle.mjs` without
the preload and reads the stand-in's own status in `/proc`, as a host does, and is checked only for
a growth that is its after less its before, a figure that is that growth over the connections and
a before that is not the stand-in's; the `--json` run with a 65,536-byte page is checked only for
the page size it carries. The required run never asks for a sample. When explicitly requested,
the stand-in replies with known counters; tests check their growth, the two sweep times,
ignored logs, and refusal on a missing or malformed reply or a connection closed before the
final reply. The collection and report tests exercise the separate paths and refuse substituted
or incomplete evidence.

The probe is outside the workspace's test suite. On Linux, after `build.sh` has built the probe
against a named commit in `<directory>`, run the Rust counter test against that same copied
source and resolved lock. Set `build_dir` to the absolute path passed to `build.sh`:

```sh
build_dir=/tmp/request-cost
(cd "$build_dir/probe" && CARGO_TARGET_DIR="$build_dir/target" ZSTD_SYS_USE_PKG_CONFIG=1 \
  cargo test --locked --release --bin probe -- idle_memory::tests)
```

For a real observer check, run
`node bench/request-cost/idle.mjs <directory>/bin/<commit> --cpu <cpu> --connections 40 --json --allocator`
and verify that the receipt has kind `idle-allocator`, integer `allocator` growths and two
`sweepNanos` values. Without `--allocator` it must have kind `idle` and neither diagnostic field.
This is a smoke check of the actual jemalloc and signal path, not a counted idle reading.
