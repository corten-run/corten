# <a id="choice-fixed-stages"></a>**A request uses one fixed stage order. An app's own steps are one `Middleware` tuple in that order. A route may keep every stage, name which of four it goes without, or use `unstaged`; one `post` outside an API may also go without the same-origin check, and a relay may leave that check to the server behind it.**

[Back to the design index](../design.md#choices)

The stages
are `corten::middleware`'s and are resolved at compile time. `Server` does not choose or reorder
`App` stages ([Choice 25](025-axum-router.md)), and a router served with no `App` has the same
ones (`Router::of`, below). The page-tag stage may skip a `GET` hash, but
not an otherwise taggable `HEAD`, because a same-length older page must not be freshened
([Limit 21](../design.md#limit-etag)).

A route's stack is built once. Every route keeps the safety floor: the host check, same-origin
check for writes (but for `same_origin` and `unchecked_origin`, below), panic response, response
security headers, API JSON failures and HSTS where configured. `nosniff` and `sandbox` have no
word: Corten cannot see from a route whether a browser reaches it (decided by the maintainer on
2026-12-11).
`without(deadline, error_pages, compression, allowed_origins)` is the only partial form of the
stages. It is a typed route form: each of the route's handlers, a write's as a read's, is held
to the words. `unstaged` is the only all-stage omission, and answers reads only. A route that
names a stage it cannot safely omit is rejected at compile time or app startup. A route without
`deadline` cannot read a body, which that stage ends ([Choice 30](030-deadline-body.md)), by
Corten's readers or an extractor of the app's, nor request, page, nonce, client-IP, client-zone,
upgrade or live context, cannot answer a document, feed, relay or switch, and is refused when
middleware would run without a deadline. Outside an API it also omits `error_pages`. A route
without `allowed_origins` is allowed only where an API has origins to omit; Corten adds no CORS
header to its answers, leaves a preflight to the route (its 405, or its `any` or `options`
handler) and refuses a write from one of them, since they no longer widen
its same-origin check. A route without `compression` never codes its answer and
does not send `Vary: accept-encoding`. What each reader keeps is the `corten::stage` traits it
implements, and what each answer keeps is its `Answer::KEEPS_STAGES`. `tests::words` lists
every one of both, and fails for one added without a row. The implementation is in
`App::build_router`, `Stack`, `Layer` and `Applied`.

Four rules hold for the words there are and for any later one:

1. The route says what it goes without, not what it keeps, so a word forgotten keeps a
   protection. A stage added later applies to every stack, `unstaged` included, unless the
   change that adds it also names a word for it.
2. Only the route says it, so its stack is read in one place: a module, an area and the app
   cannot take a stage away. The macro is the one spelling. A `Methods` built by hand has lost
   the handler's types the checks read, so it carries no words and its route keeps every stage.
3. What a word lets a handler read is an allow list, never a list of what to refuse, so a reader
   nobody classified keeps the stage. An app adds an extractor of its own by implementing the
   trait, and then holds the obligation the trait documents. Sealed traits were not chosen: they
   would send an app with one such extractor back to `unstaged`. A relay's list
   (`stage::UncheckedOrigin`, below) is sealed, since its handler has nothing to extract.
4. A stack is a subset of the stages in their one order, which no route or app chooses. So the
   paths to test are each stage present and absent, not every order.

**One boxed future, and when a shape is typed.** Stages are never boxed one by one. A route's
stack is one value with a slot a stage, resolved at startup. It picks the one future the
route's requests run, and a request reads none of its slots, only the words. Three boxed
layers in place of the `unstaged` lane's one future cost a request 411 to 416 instructions
and two allocations more, about 207 and one for each box added. Eight more boxes would then
cost a route that keeps every stage about 1,650 instructions and eight allocations (estimated).
A stack with middleware, an error page or a document stays one boxed stage future, whose
steps are the app's own types.

A stack is typed over its handler's future one shape at a time, and only where a counted
reading shows every kit case that takes the shape lower by more than
[Choice 76](076-counted-or-measured.md)'s budget and no other case over it. The binary's size
and the build's time are recorded beside it, and a claim of speed needs cycles. This is a
standing rule and no planned work. The planned JSON
read was the first such shape. The planned text read and the planned write, below, take the
same form, and no other shape has met the rule. The `unstaged` lane does not: with its
handler's future held inline, a handler that answers a `&'static str` took 120 to 122
instructions fewer, but one that reads `Params` and answers a `String` took 37 more, and the
probe grew by 118,000 bytes (2.2%).

`without(same_origin)` lets a form on any site post to one route, for a sign-in provider that
returns the visitor by a form (OAuth 2.0's `form_post`, SAML's POST binding) from an origin the
app cannot name in advance. The check stops another site from acting as the visitor, so the
route may not know the visitor: `post` is its only handler, it is no tool, its module is no
API's and names no caller, its readers are held by an allow list (`stage::WithoutSameOrigin`:
no `Caller`,
`HeaderMap`, whole `Request`, connection, address or live context), and every `POST` to it
loses `Cookie` and `Authorization` before the app's middleware, so what no bound sees (a
middleware, what it provides, a layout's reads, the error page) finds no one. It has no planned
write, which always makes the check. The app must check what was posted; the guide shows
the word only with the provider's signature, a `state` and `nonce` the app kept and takes once,
and the browser that began the sign-in, compared on a second request
([A form post from a site not known in advance](../guide/app.md#a-form-post-from-a-site-not-known-in-advance)),
which names what stays uncovered: identity a proxy adds, a middleware's reading of the
connection, a tower layer's work and a network the visitor is on. An API may allow any origin
(`Api::allow_any_origin`) under the rule its named ones have: a cross-site write that carries
cookies is refused and no answer allows credentials. Its answers say `*` and do not vary on
`Origin`. Not chosen: the word beside a reader of who is asking, which is the forgery itself; the
word in an API's module, since a protection goes by name only where a real case needs it, none
is named for an API, whose sites are its own to allow, and allowing it later breaks no app;
an origin the app decides per request, which would be decided by what another site sent; and
taking the credentials off every cross-site write of every route in place of refusing it.

`any = pass_on, unchecked_origin` passes every request of a relay on, whichever site sent it, with
the visitor's cookies and `Authorization`, and leaves a preflight to the server behind: some
servers take other sites' writes on purpose and check them themselves (an auth server whose
callback any provider posts, a server with a list of its own). It is the one route that may have
another site's write and the visitor in one request, and that the server behind refuses the
writes it does not want is the first guarantee here that no compiler, startup or test of the app
holds. So the word is long, is said on the route alone, and gives up nothing else: every stage but
the check and the API's allowed origins runs. What Corten holds is that the app finds no cookie
or `Authorization` on such a write, and that it goes nowhere the route was not declared for:

1. The handler takes `RelayRequest`, which only a handler that answers a `Relay` can, and beside
   it `Params`, `State`, `Method`, `Uri`, `Version` and `Signal` (`stage::UncheckedOrigin`,
   sealed: no extractor of an app's own is one). Its module names no caller.
2. `Cookie` and `Authorization` are off a write while the app's middleware, what it provides,
   layout reads and the error page run, in an extension of a type no app can name, and the handler
   alone gets them back. A read keeps them, as on every route: the check they stand in for is made
   of writes alone. A write is one by the method the route had the request with, whatever a
   middleware has made of it since. A middleware's line of either name replaces the visitor's.
   Where a middleware made a new request and lost them, the answer is a 500 with a log line, never
   an anonymous request passed on. A read is marked as one in the same place, so one that lost its
   extensions is a 500 too: without the mark it could be a write that lost them and was made a read.
3. It answers the paths of the area, the API or the app its module declares and no others. An area's
   middleware is what guards the area, and an app-level relay would go around it. So the path is
   compared with every prefix as sent and as the server behind may read it: decoded once, `;`
   parameters and the dots and spaces a name ends in left out, without ASCII case. A spelling that
   servers read in more ways than that is a 404, wherever it leads. The path goes on as sent.

   Nor does it answer for another route of the app's, whatever that one's methods: **a path is
   the relay's only if every reading of it finds the relay.** An app with the word has its
   routes in a second matcher, made at startup, their text read as a path's is and in lowercase.
   A path with an encoded slash is looked up with it as a slash and as text, any other once, and
   without its last `/` it finds no route that Corten checks. Where a relay writes text after a
   parameter, its reading has the text too. No route is missing from the second matcher: one
   whose text servers read in more ways, and two with paths in common there, whether or not one
   is the relay, are refused at startup by name.

   What some servers leave out and others keep, an empty or `.` segment or one of parameters
   alone, is a 404 always: it would take a lookup for each mix of what is kept. This costs a path
   that carries a whole URL (`/img/https://..`), and can be loosened later without breaking an app.
4. The headers that name another path or method to a server that reads them are taken off, and
   `Connection` cannot name `Origin` or a `Sec-Fetch-*` away. It serves HTTP's own methods but
   `TRACE` and `CONNECT`, and WebDAV's.

[The guide](../guide/app.md#a-relay-that-leaves-the-same-origin-check-to-the-server-behind-it) lists the
spellings, the headers and what is not covered: ways of a server's own to find a route or a method
that are not in the path as Corten reads it, and an identity found by another way than the two
headers (what a proxy adds, the connection's address or certificate, a tower layer's work, a
network the visitor is on).
`Methods::__unchecked_origin`, hidden, checks no handler, as `__without` checks none: a call written
by hand gives any handler such writes with the credentials.

Not chosen: `any` alone passing other sites' writes on, since a server that relied on Corten's
check would lose it unseen; `relay = ..`, a second spelling of `any` that does not say what is
given up, and is an error that names both forms; `without(same_origin)` for this as well, so that an
app learns one word and not two, which was weighed: that word promises that the route finds no
visitor, and its credentials are gone for good, where this one passes them on, for every method and
beside no other word of `without(..)`, so one name would hold two rules that share only the check
they leave out, and an author who knows the first would think the second as safe (the macro names
this word where it finds the other on an `any`); the word for one method, since a server's own
check covers all it serves; a list of the sites that may write through one relay, which serves a
server whose sites are known in advance, and no app has asked for; working out a path with `..`
in place of refusing it, for which no fixed number of readings is enough; answering under an
area's prefix with the area's settings, which goes around its module; refusing to start where
the pattern reaches another prefix, which would leave no `/{*rest}` before an old server; holding
the credentials of reads too, which hides nothing that a read of any other route does not show;
and comparing a path with some of the app's routes and not all.

`Router::of(policy)` serves an API with no `App`
([#3047 Serve a typed router without App: Router::of(policy)](https://github.com/corten-run/corten/issues/3047)).
It is an `App` that holds nothing but its APIs, marked while its router is built: every route
takes the stack, the stage future and the connection it takes in an app, the deadline, the body
limit and the `Public` answers it keeps start from an app's defaults and are set by the same
names, and no request reads the mark. It has none of Corten's own
paths, answers an unknown URL as an API does, and reads neither `HOSTS`, `PROXIES` nor
`CORTEN_DEV`, so the `Policy` it cannot be made without is all that says which hosts and proxies it
knows (`Policy::from_env` reads the two a deploy sets). It takes only modules that say
`standalone`, held when the crate compiles: each handler's arguments are on an allow list of what a
request has without an app (`stage::Standalone`), its answer is no document, live stream, feed
or relay, and the type of the `Api` says where it is served, so neither a module without
the word nor a route added by hand fits. An API's middleware is not held to the list: it runs after
the checks, as in an app. Not chosen: a second builder with stages of its own, which
would be a second path to keep safe; the word on a route, since a router takes a module whole; a
router that takes any API and refuses at startup what needs an app, which a type can say
earlier; and the environment read as an app reads it, since a library that serves an API inside
another program would then answer to hosts its caller never named.

What serves an API is a type, so the compiler leaves what only pages run out of a program with
no `App`: a stripped program of one JSON API is 19% smaller for it. Not chosen: the pages behind
a crate feature, which any crate in a program turns on for all of it; and an `App` made of a
router alone with a page layer around it, since each stage asks what the route is as it goes (a
nonce, the error page in the deadline's place, a document's tag), so a layer around finished
answers would do that work again or need a hook in each stage.

`corten::stage::Floor` puts the safety floor, but for an API's JSON failures, around a service
with no router: one handler (`corten::service`) or any other tower service. It wraps a service
and not a call, so a program writes no clone for each request, and it adds no box. Its answers
are finished by the function that finishes an `unstaged` route's (`route::unstaged_headers`).
Its `403` is its own, since such a route answers no write. It takes a `Policy`, never none,
and reads nothing from the environment. `Floor::client_ip` knows the peer in the service's
future alone: lent to its call as well, the peer cost every tower service on a `Server` 40
instructions a request. An answer that read the address is not marked private, since with no
stages nothing carries the mark.

**The HttpArena entry is an `App`.** It is submitted as Standard, in HttpArena's terms, the way
it is meant to be. HttpArena is not asked beforehand: it says if that is not allowed. The entry
moves to another composition, or to a new version, only once a side-by-side measurement on
HttpArena's profiles shows that it should beat the entry as it is (decided by the maintainer on
2026-12-31). By the counts an API served with no `App` does not clear that: a `GET` takes 9,473
instructions, against 9,524 in an `App` (0.5% fewer).

`unstaged` is for a public, uniform answer that needs no body, deadline or same-origin
protection. It still performs the host check, supplies the response floor, adds the sandbox
and `nosniff` headers, preserves HSTS, makes cookie and `NoStore` answers private, and
returns API failures in the API's shape. It cannot reach a Corten-owned path, an overlapping
area or API prefix, or a path whose methods would answer without stages. A parameter route
that can cross a prefix is rejected or handled by the staged path. The route's declaration
determines its stack; a request does not select one by path after the router is built.
Corten does not use an app-owned tower layer as a second route-stage mechanism, hooks at
several stage positions, or additional stage presets and flags. A layer around the whole app
remains the place for work that must see the raw request ([Limit 12](../design.md#limit-fixed-stages)).

The native planned read is limited to a direct, production `App` router without middleware,
CORS, access logging or dev mode. A `GET` or `HEAD` handler may use only Corten `Params`
(or no reader) and return buffered `Json<T>`, `String` or `&'static str`. It needs HTTP/1.1,
a valid `Host`, one API scope and no CORS. Its closed request-field list is `User-Agent`,
`Accept-Language`, `Cache-Control`, `Pragma`, `Referer`, `Priority`, the `Sec-Fetch-*`
and `Sec-CH-UA*` fields, `X-Forwarded-For`, `Cookie`, `Authorization`, `Accept: */*`
or `application/json`, `Connection: keep-alive` or one `close`, and any
`Accept-Encoding` offer. Every occurrence must pass. Origins, validators, ranges, framing,
upgrades, proxy credentials and unknown fields decline to the ordinary stages. The plan does
not choose a page mode, language or kept answer. `ClientIp` alone reads
`X-Forwarded-For`, and the handler cannot take it. Without `compress`, offers are answered
uncoded.

A planned `POST` may use only `Params` followed by Corten `Json<T>`, `String` or `Bytes`
and return buffered JSON or text. It has no kept answers and admits the body and policy fields
`Content-Type`, `Content-Length`, `Transfer-Encoding`, `Origin`, `Cookie`,
`Authorization` and any `Accept-Encoding`. Framing is already checked. The body reader
uses the scope limit. The same-origin check and host check run before the handler, a refused
origin is the stages' 403, and a refused field takes the ordinary stages. The handler never
sees a refused write. A planned answer takes the negotiated coding and compiled policy fields;
a declined answer uses the ordinary stages without negotiating the offer twice. A `String`
body that is not UTF-8 gets the stages' 400; `Bytes` takes the body as bytes. A planned
handler is compiled only when its own binding constants permit it. A route that names words
takes either plan on the same terms, with what it names left out of the plan: without
`allowed_origins` its API may name origins, and without `compression` its answer is not coded.

The native plan is an optimization, not a new policy. It must be byte-equivalent to the staged
service apart from the documented dynamic fields, and it must leave public routers, outer
layers, access logging, dev mode, unsupported methods, non-buffered answers, failures and
answers with their own headers on the ordinary path. The connection may classify a head once
and hold its lines outside the request map only while the synchronous service call is in the
note's guard. A declined or alternating request is filled as the ordinary path would be. The
plan may reuse the request header storage, but a larger map is not retained for an idle
connection. A page never loses its document security headers or deadline. A last-stage pass
may copy the same compiled scope lines only for its closed eligible answer shapes.

**Accepted costs and limits.** The four `without` words are retained because their placement
medians were wins: `allowed_origins` -14.34% (upper bound -13.55%), `deadline` -1.77%
(upper bound -1.35%), `compression` -1.09% (upper bound -0.85%) and `error_pages` -1.25%
(upper bound -0.87%). The maintainer accepted the latter two by median despite their bounds,
in [#3343 Let a read name the stages it goes without: without(..)](https://github.com/corten-run/corten/pull/3343).
A stage has a word only by such a reading. `middleware` read -0.37% (upper bound +0.12%), and a
route without the security headers or the cache rule counted 4 and 5 instructions more than
with it, so those three have none.
The route stack's 72-byte value and up to +0.48% cost for routes naming nothing were accepted
inside the +0.5% budget in that same decision; the 64-byte alternative reached +0.54% and was
rejected. The page's about 3,500-cycle security-header cost is accepted because correctness
comes first. The unstaged lane's implementation stays within about 100 instructions over its
measured Corten baseline, and the area-scope and catch-all costs remain the recorded limits
for [#1213 The stages find a request's area by its path in six prefix tables after the router has already matched its route](https://github.com/corten-run/corten/issues/1213).
The planned JSON write's browser coding offer was admitted after the earlier +156 (+0.87%)
decline exceeded the counted budget; the current comparison is 24,718 to 16,676 instructions
and 15 to 6 allocations, with no cycle, time or throughput claim ([#3571 A browser's JSON write takes every stage because it offers a coding: 24,700 instructions and 15 allocations, against 12,600 and 6 without the offer](https://github.com/corten-run/corten/issues/3571)).
The `String` and `Bytes` extension is the reviewed response to
[#3404 Plan a POST that reads its body as String or Bytes](https://github.com/corten-run/corten/pull/3404).
A change that exceeds a named bound, changes an answer's bytes, or moves a safety check
reopens this Choice rather than being excused by a green check.

[The earlier Choice 28 text at the immutable measured commit](https://github.com/corten-run/corten/blob/928ec03291fb177c41103ba9617edd229735cccc/docs/design.md#L2719-L5051)
holds the run history, including superseded experiments and per-pull measurements.

The current measured decisions are these. The private API policy block is deferred only when
its lines and bytes match the staged answer, with `get-own` falling from 14,835 to 13,935 and
`post-own` from 16,911 to 16,010 at `1ab95860a0`, at the cost of one allocation
in each body-box case. Filling the original box at `aaea555e44` lowered `get-own` from
13,941 to 13,838 and `post-own` from 16,017 to 15,914, each with one fewer allocation;
the plain body box is 40 rather than 32 bytes. The page document block saves 2,485 instructions
on `page` at `8953ae2692`, with all 36 answers byte-identical and no allocation
increase. A page scope's block for other answers saves 1,740 on `close` at `7e24a4b13c`
and about 1,765 on its other buffered answers; the document answer is 14 to 18 instructions
dearer. The settled block saves 309 on `get` at `ed6b20cebf`, 311 on JSON, 299 on
text and 298 on close, with the largest rise 0.17%. The coding-offer and caller block saves
2,874 on `page-browser`, 2,162 on `text-browser`, 1,747 on `get-browser` and
3,059 on a signed-in page at `3c31079f59`. A page that sets a cookie takes its block too:
at `d18f1f32ab` a signed-in one saves 2,825 with no coding offered and 3,156 for a browser.
Compression's `Vary` block saves 375 on `get`, 385 on text, 373 on JSON and 391 on close at `c20f3f19c5`, with
a 0.16% maximum rise and no allocation change. These blocks were retained instead of a second
policy path because their native and staged bytes, order, marks and nonce behavior are checked
by the named wire tests; the lifted-exclusions prototype at `f6a9b9fd37` failed on a held
event stream and was rejected.

A page's own `Set-Cookie` leaves it its document block; any other header of its own, a notice's
`corten-notice` among them, leaves the page to the stages, since a CSP or a `Cache-Control` of
its own is a line they settle with the scope's. No stage changes a `Set-Cookie` and the block
holds none. It stays in the map, so it goes out before the block as it did before the stages'
lines, and the cache stage still finds it there and makes the page `private`:
`a_page_that_sets_a_cookie_is_private_whoever_writes_its_scopes_lines` holds each such page
private and its bytes the stages'.

The held-lines and head-note design keeps a planned head's fields out of the request map only
while the guarded synchronous call needs them. It saves 106 on `json-read-host`, 755 to
3,809 on planned reads, 211 to 692 on planned writes, 608 on `post` and 838 on
`post-chunked`, with at most 49 instructions on an unheld request and no idle-memory rise
at `5c931ffa3b`. Holding every head failed the placement margin, so mixed connections hold
no head. The note's `SITED` and `CODED` marks are required for same-origin and coding
decisions; `Expect`, `Origin`, `Range`, `If-Match`, `Upgrade`, and the WebSocket
names return to `http` if classing stops. The one-pass last stage saves 450 text and 312
API instructions at `fad2caf29`; it is rejected if bytes or marks differ, or if it saves
under about 150. The tag lookup saves 565 on `text-browser` at `10bfc8a21`. The host
check's first-line look is retained because HTTP requires the refusal; its measured changes are
19 to 60 instructions for later or missing `Host` and 84.5 to 285.6 for any-host apps.
The unstaged HSTS block retains the no-store and security floor, and its measured no-store cost
is 11 instructions, bringing the about-100 bound to about 109.

Stands on: reasoned (a reader cannot supply a setting its stage did not install.
`extractors_reject_a_router_missing_its_stages` drives a bare router with no signal and
with a signal without scope settings. It checks that readers that need missing context log
the reason and return an unshared 500, and that an optional upgrade still accepts a request
that offers no switch); reasoned (the native read plan uses the handler's concrete reader and
return types, the existing route-to-scope resolution and an uninterrupted path to the native
writer); measured (against `ba8aeb9643`, `29c84c5a16` took 11,763 instead of 17,119
instructions per request at depth 1 and 8,998 instead of 14,385 at depth 16 for a 202-byte
JSON answer to an HTTP/1.1 GET carrying only `Host: localhost`. Both depths took 9 allocations
instead of 14. Callgrind, one kept connection,
two fresh processes per cell, 96 warm and 480 counted requests per process, with complete
replies equal except for `Date`. These are gains for the planned handler, not a claim about other routes);
measured (fixed text at `8b83b996a` against `083efaac0`, [hosted Request Cost](https://github.com/corten-run/corten/actions/runs/48928971502/job/150547401533),
Callgrind 3.26.0 and rustc 1.100.1. The run passed as counted: `text-planned` went from 15,133
to 10,087 instructions per request (-5,046, -33.344%) and from 12 to 7 allocations and frees.
The Cookie fallback went from 15,688 to 15,723 (+35, +0.223%) with 12 allocations and frees
in both builds. `get`, `post` and `get-browser` each added one instruction, `get-10` added two,
`page` was unchanged and `page-browser` saved one. All other allocation counts were unchanged,
and the remaining instruction changes were between -0.127% and +0.055%. Both builds gave the
same wire answers in all 91 slots (69 distinct configurations), with `Date` and non-static
`ETag` masked. Allocator-live growth over 5,000 idle connections was unchanged in all six
readings: 22,621,024 bytes before any byte, 35,338,400 after one request, and 35,978,400 after
three browser requests, in both probe modes. The archived probe grew from 6,373,312 to
6,455,752 bytes (+82,440, +1.29%). The build steps took 84 and 74 seconds, single timings,
not a build speed claim. The request counts do not measure cycles or throughput);
measured (the release `staged_page_future_sizes`: 2,464 bytes for the stage, 760 for the
handler and 240 for the request on both revisions in the paired local check. The
[hosted release check](https://github.com/corten-run/corten/actions/runs/48928971534/job/150536023288)
confirmed those sizes on the test merge);
measured ([Request Cost](../../bench/request-cost/README.md#the-cases), Callgrind 3.24.0, rustc
1.100.1, release, `b48f5aaab3` against `0c7febe72e` after the planned text read merged, three
windows of 1,000 requests per build and case, one kept native HTTP/1.1 connection at depth
one, medians below. The probe serves `/read/7`, `Params` in and `Json<u32>` out. All 14
captured replies were byte-identical between the builds after masking `Date` and `ETag`.
Curl 8.23.0 with `Host`, `User-Agent` and `Accept: */*` took 11,299 instead of 15,223
instructions (-25.8%), a head constructed from the deploy guide's nginx recipe 12,375 instead
of 16,245, and the Firefox `read()` head with its encoding offer replaced by `identity` 18,003
instead of 21,335: 7, 8 and 7 allocations instead of 12, 13 and 12. Those allocation counts
hold while the decoded head fits a staged answer's twelve header slots, so up to twelve lines
with `Host`. The `json-read-wide` head, fifteen admitted names after `Host` on the kept
connection, was counted at `1c81645ad2` against the same base, the same way: 21,867 instead
of 25,415 instructions (-14.0%) and 13 allocations instead of 18. Each of its planned answers
leaves the larger map with its request, so the next request is decoded into a new map, as
after a staged answer: both paths take six allocations more than for curl's head. That count
reproduced the other rows here within one instruction at the candidate and three at the base.
The `Host`-only control, planned in both builds, took 9,625 instead of 9,602, and
`text-planned` 9,999 instead of 9,976 (+23 each, +0.24%), for the inlined field scan's wider
planned method and the check of the decoded map's room; the scan is inlined into each planned
handler's method, so every planned route carries its own copy. Node 24.22.1 `fetch`, Firefox
159 `fetch` and Corten's `read()` in that browser sent coding offers and stayed staged, taking
15 instructions more each (+0.08%, +0.07%, +0.07%). The planned text route's Cookie fallback
took 15,052 instead of 15,003 (+49, +0.33%), and curl's fields followed by `X-Api-Key`, which
the scan declines on its last name, 16,189 instead of 16,111 (+78, +0.48%), with 13
allocations in both. At the previous head `d1aa0da232`, counted the same way, the scan looked
up `Accept`'s value before reaching the declining name: that head took 16,379 (+1.66%) and
the Cookie fallback 15,070 (+0.45%).
Reading every name before any value took the late decline to 16,232, and inlining the scan
into the planned method, which saved a call's registers, to the figure above. An earlier head
took the Cookie fallback to 15,164 (+1.15%) in another build directory. `get`, `unstaged`,
`pipeline` and `page-browser` moved by at most one instruction, and no other allocation count
changed. The release `staged_page_future_sizes` reads 2,168 bytes for the stage on both
revisions, and 2,832 in a debug build: the planned stages' coding offer is a zero-sized type
for the ordinary stages (the previous head recorded 2,176, for an optional offer every stage
future held). The handler's future is 760 bytes and the request 240 on both. The probe grew
from 6,475,864 to 6,491,560 bytes (+0.24%).
These are instruction counts on those heads, not a latency or throughput claim);
measured (callgrind, release, five runs each, on a bench binary that is not in the
repository, against main `9200aae4`: a request in an area with a pass-through middleware,
one boxed future, 21,374 to 21,511 instructions against 20,497 to 20,646 with none; a request
outside that area 19,909 to 19,913 against 19,706, which was then a scan of the areas'
prefixes on every request and since
[#1213 The stages find a request's area by its path in six prefix tables after the router has already matched its route](https://github.com/corten-run/corten/issues/1213)
is paid only where the route can match under one (measured below); an app whose areas and
APIs have none runs Corten's own code within 18 instructions of before, while its whole
request rose from 19,696
to 19,976 to 19,988 in the allocator with the same allocations, so the same layout effect may
be in the request outside the area); measured (callgrind, release, the same JSON handler
answering `Media`, a request counted as the run of 1,200 less the run of 200 over 1,000, five
runs each, this change's request path, the staged variants alternating with main `c65c10ec`,
median and range: with jemalloc an unstaged route 8,479 instructions a request in all five
runs, 8,537 in an API's module, the same handler through the stages 21,220 (21,218 to 21,228;
main 21,307, 21,300 to 21,317), a staged route beside an unstaged one 21,252 (21,245 to
21,265), an API request 15,725 against main's 15,813, its 404 14,106 against 14,082 and a
page's 404 19,991 against 19,996, and a plain axum router 7,559; with glibc's allocator an
unstaged route 9,537 (9,531 to 9,539), 9,589 in an API's module, and a plain axum router
8,635. Before the host check (`stages = bare` at `3452790a`) the same route was 7,985 (7,984
to 7,986) with jemalloc and 9,040 with glibc, and with the host check and the API's JSON in
a `route_layer` 9,230; the 494 the host check adds is mostly its read of `Host` and the
match against the app's names (`security::named`, about 400 in the profile)); measured
(callgrind, release, five runs each, the same handler on Corten's router at `373a10f9`:
unstaged 6,932 with jemalloc and 7,745 with glibc in every run, against 7,099 and 8,117 for a
plain axum router in the same build); measured (callgrind, release, jemalloc, five runs each
alternating with main `31de4268`, a request counted as the run of 1,200 less the run of 200
over 1,000 by `tests::what_a_request_in_an_area_costs`, median and range: each route given
its scope at `f7d33ce2` against six prefix lookups a request, in an app with two areas (one
inside the other) and an API that each set a deadline, a body limit and a middleware, a page
in the inner area 23,733 (23,733 to 23,733) against 24,061 (24,061 to 24,061) and the API's
JSON 13,647 (13,647 to 13,648) against 13,870 (13,870 to 13,870), and in an app with none,
where both are the app's own routes, the same page 18,261 (18,261 to 18,261) against 18,399
(18,397 to 18,399) and the same JSON handler 12,957 (12,957 to 12,957) against 13,095 (13,095
to 13,095)); measured (callgrind, release, jemalloc, three runs each, both apps in one build at
`6ffc316f`, which shares one set of stages among each scope's routes, the same harness: the
page in the inner area 23,732.9 (23,731.5 to 23,732.9) against 18,261.3 (18,259.9 to
18,261.3) as an app route, 5,471.6 more (5,470.2 to 5,473.0), and the API's JSON 13,647.3
(13,647.1 to 13,647.4) against 12,956.9 (12,956.9 to 12,957.0) for the same handler as an app
route, 690.3 more (690.2 to 690.5)); measured (callgrind, release, jemalloc, three runs each,
the routes counted by segment at `084db982` against `416882fa`, the same harness with its
`slug`, `routed` and `rest` targets: a page at `/{slug}` in the app with no areas 18,406.4
(18,406.4 to 18,407.8) against 18,520.7 (18,520.7 to 18,520.8), 114.4 fewer, now 145.4 over
the same page at a fixed route, 18,261.0; in the app with areas, where `/{slug}` can match
`/shop` and still looks its scope up by path, 18,740.7 against 18,740.8; and there a page an
app `/{*rest}` answers outside every area 19,236.7 (19,236.6 to 19,238.3) against 18,569.8
(18,569.7 to 18,569.8) at `/elsewhere/item`, 667.0 more in both builds; every other target
within 0.1 of before); measured (callgrind, release, five runs each, the same
handler through its lane at `bfa20380`: 7,003 with jemalloc in every run and 7,068 in an
API's module, against 6,932 and 6,982 with its checks in its handler at `8ddeaea2`, and 7,085
for a plain axum router in both builds; 7,812 and 7,879 with glibc, three runs, against 7,745
and 7,797, and 8,099 for a plain axum router in both); reasoned (every route the router holds
has whole-segment parameters, which is what keeps the segment count independent of matchit's
version: `#[derive(Route)]`'s `parse_path` refuses text before a parameter, an area's and an
API's routes are held to `route::route_shaped` when the app compiles, and text after a
parameter is stripped before the router holds the path (`suffixed`); a `Route` written by hand
and given to the hidden `Routes::__route` can put text before one, and the count follows
matchit 0.9.2 for that too; such a route can also meet 0.9.2's order-dependent conflict,
a known limit [Choice 48](048-matchit.md) records); platform (matchit 0.9.2, exactly pinned by
[Choice 48](048-matchit.md), read in `tree.rs`: a parameter takes at least one byte after
any text before it and before any suffix, a segment holds one parameter, and a catch-all
takes the nonempty rest of the path. Corten still strips suffixes before insertion, so
0.9's tightened prefix/suffix conflicts do not change the shapes its macros insert.
`Router::new` still reports every insertion error with the rejected path and matchit's
conflicting route. The count now refuses empty parameter values, including a hand-written
`/corten{x}/{b}` against `/corten/`. It is not exact: a static route beside a route may
answer first the paths it counts. `tests::url::can_match_under_never_says_no_where_matchit_matches`
checks the count against 0.9.2 and requires every tested route to insert); measured (callgrind,
release, three runs each, every run the same, an uncommitted variant of `fa0b1525` whose
`laned` adds the headers as it takes the handler's answer: 7,022
and 7,083 against 7,003 and 7,068); measured (callgrind, release, three runs each with
jemalloc and with glibc, every run the same, step 4 at `5548c97a` against step 3 at
`67e7f5f5`, in the harness with the control (the same numbers on the uncommitted tree before
review): an unstaged route 7,030 against 7,019 and
7,076 in an API's module against 7,065, a `service_fn` with no framework 3,190 in both, a
plain axum router 7,059 against 7,092; with glibc 7,834 against 7,823, 7,882 against 7,871,
3,568 in both, and 8,073 against 8,106; the harness built before the control, two runs each:
7,022 against 7,012 and 7,073 against 7,063); measured (callgrind, release, jemalloc, a
request counted as callgrind's collection over 1,000 requests on one connection after 240 it
does not count, a bench app the repository does not hold, the host check with HTTP's refusals
at `5c7b006dc` against main `c46092aeb`, against main built a second time as the control and
against the head before its reader of a `Host` no name holds was changed, `68057e40d`, the
four builds counted one after another for each request and that three times, the build that
goes first moving on by one each time, median and range; with `Host: localhost:8080` the
first line in an app that names its hosts: an unstaged route 12,885 (12,883 to 12,886) against
13,011 (13,009 to 13,012), the control 13,011 and the earlier head 12,911; a `GET` through
the stages under an API 19,052 (19,049 to 19,057) against 19,176 (19,176 to 19,181), the
control 19,176 and the earlier head 19,084; the same with a browser's seven lines after
`Host` 24,593 (24,589 to 24,597) against 24,718 (24,714 to 24,724), the control 24,718 and
the earlier head 24,624; its `POST` 23,729 (23,727 to 23,758) against 23,851 (23,845 to
23,883), the control 23,850 and the earlier head 23,758; and a 12 KB page 43,438 (43,433 to
43,441) against 43,528 (43,526 to 43,532), the control 43,526 and the earlier head 43,468;
with `Host` after an `Accept` line, the unstaged route 13,616 (13,613 to 13,620) against
13,597 (13,595 to 13,600), the control 13,598 and the earlier head 13,634, and the `GET`
19,813 against 19,796, the control 19,797 and the earlier head 19,847; with `Host` the last
of a browser's eight lines 18,472 (18,469 to 18,476) against 18,423 (18,415 to 18,424) and
24,825 against 24,771, the control 18,417 and 24,772 and the earlier head 18,497 and 24,856;
in an app that answers to any host (`HOSTS=*`) with `Host` first 12,820 against 12,709 and
18,989 against 18,876, the control 12,707 and 18,874 and the earlier head 12,886 and 19,060,
and there with `Host` last of eight 18,407 against 18,096 and 24,759 against 24,447, the
control 18,095 and 24,447 and the earlier head 18,472 and 24,830; every one of these thirteen
answers the same bytes in the four builds, its `Date` and `ETag` masked; in process,
`tests/router_cost.rs`, whose requests have no `Host`, a request counted as the run of 1,200
less the run of 200 over 1,000, the same four builds in turn three times, every run within 2:
an unstaged route 5,391 against 5,331, a parameter route through the stages 12,254 against
12,203 and an unknown URL's 404 17,096 against 17,075, the control 5,331, 12,203 and 17,074
and the earlier head 5,385, 12,254 and 17,097. Over a socket the run of 1,240 requests less
the run of 240, which the counts before these were, differed between two counts of one build
by up to 207 on the machine these were taken on, which other work shared, so a request was
counted as said; a build counted that way three times over was within 2. A build of
`5c7b006dc` whose reader finds the line and reads none of its bytes, counted in turn with it
twice, for what the read itself costs: 34 and 36 more than main in an app that answers to any
host with `Host` first, and 235 with it last of eight. Readers of a `Host` no name holds,
each counted alone (the run of 2,000,000 calls less the run of 1,000,000, a call's
instructions for `localhost:8080`, for `shop.example` and for a name of 33 bytes; the
earlier head's and the one kept counted twice, the same each time, the others once): the
earlier head's, the colon searched for from the end and the name a byte at a look, 144, 175
and 427; the port taken off the end and the name four bytes at a look, which is kept, 93, 74
and 147; eight at a look 91, 82 and 136; every byte's look joined, with no branch for a byte,
104, 85 and 164; one pass from the start to the port's colon 131, 107 and 254; a look at each
byte from the end by its kind 126, 99 and 204; and eight bytes at a look as one word with no
table, for lower-case letters, digits, `-`, `.` and a port, the table's reader for any other
value, 134, 123 and 203. No control that shares no code with Corten was counted. Names
an app holds other ways were counted only at `c4c19eee5`, which still scanned the target, each
build's runs together and not in turn: a name under `localhost`, a listed name and a subdomain
of one cost 4 to 51 fewer than on main with `Host` first. The counts from here to the end of
this entry are by the earlier method, a request counted as the run of 1,240 less the run of
240: each is set against the main or the head counted beside it, given here where one was
recorded, and not against the counts above. Designs of the same change tried before this one,
three runs each and the median, the `GET` and the unstaged route, against main `3aee8a5db`: a
request the server read known by a thread-local set around the router's call 19,243 and 13,052
(uncommitted), and by a mark on the request's body 19,215 and 13,023 at `58d81af93`, which a
layer of the app's that replaces the body loses, main beside these two 19,152 (19,136 to
19,153) and 12,966 (12,965 to 12,966); by the mark it has now with the headers searched for
`Host` on every request 19,207 and 13,015 at `0b82b0dca`, with no count of main recorded
beside it; and with the scan of the request-target this change no longer has, 19,107 and
12,915 at `c4c19eee5`, main beside it 19,152 (19,151 to 19,152) and 12,953 (12,952 to 12,965),
its unstaged route counting 12,952 to 12,954 in some runs and 12,965 to 12,967 in others.
Tried at `31212aa1d` for an app that answers to any host, counted in turn with it and with
main `430e1ac1f` (`31212aa1d` then 12,843 and 19,034 against main's 12,666 and 18,850 in such
an app with `Host` first, and 12,870 and 19,061 against 12,966 and 19,152 in one that names
its hosts), and not kept: the value read once from its start for every app, with no search for
the colon, which took 28 to 41 from such an app's request with `Host` first (12,802 against
12,843 and 19,006 against 19,034) and added 23 to 25 to every request of an app that names its
hosts, which reads nothing of a name it holds as written (12,894 against 12,869, 19,083
against 19,060, `31212aa1d` in that count); the same read for such an app alone, 13 to 23
fewer in one count and none in the next; and the later lines read in turn for `Host` in place of
the hashed search, which took 70 to 80 from a request with `Host` second and 18 from one with it
last of eight and added 12 to every request with it first, or, held out of line, added about 80
to one with it last of eight); measured (callgrind, release, jemalloc, rustc 1.100.0 and
valgrind 3.24.0 on Debian 13, a request counted as callgrind's collection over 1,000
requests on one keep-alive connection after 240 it does not count, a bench app the
repository does not hold, `Host: localhost:8080` first, after an `Accept` line and last of a
browser's eight, the any-host reader at `b52f57475` against its base `fca4ccd58`, main
`ba6a7fe56` and main built a second time as the control, each built from the same path, the
four counted one after another for each request and that three times, median, every build's
three runs within 2 of each other and the control within 1 of main: an unstaged route in an
app that answers to any host 11,352, 12,081 and 16,989 with `Host` first, second and last of
eight, against the base's 11,379, 12,109 and 17,015 and main's 11,267, 11,854 and 16,703;
in one that names its hosts 11,434, 12,163 and 17,070 against 11,443, 12,172 and 17,079 and
main's 11,567, 12,154 and 17,025; a `GET` through the stages in an app that answers to any
host 16,637, 17,507 and 22,795 against 16,655, 17,525 and 22,814 and main's 16,553, 17,281
and 22,511; in one that names its hosts 16,718, 17,588 and 22,876 against 16,720, 17,590 and
22,878 and main's 16,855, 17,583 and 22,835; allocations the same in the three builds, 13.64
a request at the unstaged route and 18.60 through the stages with `Host` first; in process,
`tests/router_cost.rs`, the run of 1,200 less the run of 200 over 1,000, the three in turn
three times, every run within 1: an unstaged route 5,387 against 5,392 and main's 5,332, and
the parameter route through the stages 11,764 against 11,764 and 11,716. No cycles were
counted, and no control that shares no code with Corten); measured (callgrind, release, three runs each, the stages written as combinators
on Corten's router, an uncommitted variant of `8ddeaea2`: 92 to 367 instructions more a
staged request with jemalloc and 16 to 298 with glibc); measured
(callgrind, inclusive counts by function, jemalloc, one run each, the bench binary at
`3452790a`: of the 13,266 instructions the stages add to a request, the tag's hash and body
read 3,494, the security headers 2,371, and the error page's plumbing, the signal and the
boxed future most of the rest); measured (callgrind, release, the same request path, on an
uncommitted variant of main `c65c10ec` with the stages written as combinators on axum's
router, which the repository does not hold: about 200 to 360 instructions a request fewer
than main with glibc's allocator, about 200 to 263 more with jemalloc); measured (the lean
catalog lane at `229b1e928`, one binary with switches to turn stages off, `perf stat` on the
server pinned to one CPU and `wrk` with 64 connections on three others, 500 record IDs
requested with `Accept-Encoding: identity`, 12 alternated rounds for the stage switches.
In cycles a request, user and kernel together: the tag cost 14,003 by the difference of the low quartiles and 16,561 by the difference of the
medians, within that one batch (cycle levels are not compared across batches, which drifted by up to 15%);
the cache rule cost nothing the rounds could see; all security headers together cost about
3,500; the host check, same-origin check, nonce slot, signal and credentials together cost
about 5,000. In a separate 14-round batch at the same commit, with the request-based tag
rule and the request held once, Corten sending every security header cost 3% more by the low
quartile and 9% more by the median of the per-round differences than axum + Maud sending
none, and 3% to 10% less than axum + Maud sending the same headers by one middleware.
[The stage decision and figures](https://github.com/corten-run/corten/issues/1651#issuecomment-6985183384)
and [the tables and method](https://github.com/corten-run/corten/issues/1644#issuecomment-6985178754)
give the rounds);
reasoned (one place for the app's steps is
one order to read, a tuple resolved at compile time costs no box, and a route that needs none
of it says so where it is declared); platform (a PDF sent with a sandbox shows in the viewers of
Chrome, Edge and Firefox as one sent without it, probed as Last checked says; Safari's is not
run, since the repository's WebKit has no PDF viewer, and WebKit's bug tracker records that it
showed nothing for one until a fix in December 2024, which was read, not run); bet (apps have an answer anyone may read whose cost the
stages would make about 2.5 times as costly, beside pages that need them all; listings-feed's
sequence route, which its failover benchmark reads, is the first use, and no app's in
production is yet); measured (callgrind, x86-64 Linux release, `catalog-lean` identity GETs:
sharing the staged header reads reduced named request-map lookups from 17 to 14, kept three
response-map lookups and three request extension inserts, and reduced median instructions per
request from 43,274.3 (43,274.1 to 43,275.6) to 42,763.2 (42,762.1 to 42,770.4).
A mounted JSON GET with a session cookie kept six named request-map lookups, none for
`Authorization`, and went from 35,796.1 (35,794.0 to 35,797.9) to 35,650.6 (35,647.5 to
35,654.7) median instructions per request; since `91e193bce` a request under an API no
longer has `corten` and `Accept` looked up by the stages, two of those six by reading the
code, and the six were not counted again; an `Accept-Encoding` line that is one of three is
compared whole and not parsed, and with a browser's headers a mounted API's `GET`, a short
text and a 12 KB page cost 1,791, 1,752 and 2,009 fewer instructions at `66fa66c49` than at
its base with the first of the three lines, and 993, 954 and 1,212 fewer with curl's
`deflate, gzip, br, zstd`, which is not one of them, callgrind over a socket, three runs a
case); platform (the three lines are the ones Playwright 1.66.0's Chromium 160, Firefox 162
and WebKit 27.2 sent on Linux, over HTTP and HTTPS: `gzip, deflate, br, zstd`,
`gzip, deflate, br` and `gzip, deflate`; Playwright's WebKit on Windows sends
`deflate, gzip, br` ([Choice 32](032-stream-coding.md)), which is not in the list and is
parsed as before; Safari was not tried); bet (the line reaches the app as the browser sent
it; behind a proxy that rewrites `Accept-Encoding` the list matches nothing and a request
pays its three comparisons before the parse, which was not checked behind one); bet (most
requests reach the app with `Host` their first header line, where RFC 9110 7.2 says a user
agent should write it: Playwright 1.66.0's Chromium 160 and Firefox 162 on Linux write it
first, a navigation and a `fetch` alike, and so does curl 8.5.0; its WebKit 27.2 there
writes it later (sixth or seventh), so its requests, and any behind a
proxy that writes its own lines first, pay the search they paid before and a look at each name
before `Host`, the 17 to 54 counted when 1.65.1's WebKit wrote it seventh and tenth; Safari and a proxy that writes its own lines were not
tried, and nginx as the deploy guide sets it up writes `Host` first);
measured
(the one pass at the last stage, callgrind, release, jemalloc, `fad2caf29` against main
`c9666dc96`. Over one keep-alive connection to a benchmark app the repository does not
hold, 1,240 requests less 240 over 1,000, the median of three counts, two rounds of each
build, before and then after: a short text from a route under an API 19,171 and 19,170,
then 18,855 and 18,861; the same answering a `POST` 24,042 and 24,054, then 23,734 and
23,735; a short text from a page scope 18,071 and 18,078, then 17,631 in both; the first
and the third with a browser's request headers 24,716 and 24,709, then 24,395 and 24,390,
and 26,737 and 26,743, then 26,288 and 26,290; a 12 KB page, which does not take the pass,
43,500 and 43,501, then 43,506 and 43,512, and compressed for a browser 221,963 and
221,962, then 221,980 and 221,981; allocations a request the same in every case. In
process with `crates/corten/tests/router_cost.rs`, three runs each: text from a route with
a parameter 10,694 to 10,244, text under an API 8,207 to 7,895, text answering a `POST`
11,075 to 10,625, and the 404 page, which does not take it, 15,322 to 15,343; with glibc
12,207 to 11,716, 9,518 to 9,155, 12,682 to 12,235 and 17,078 to 17,105); measured
(the tag of an answer that took the pass, made without a search of its lines,
`bench/request-cost` at `10bfc8a21` against main `e87ad02da`, instructions a request, the
median of three counts, valgrind 3.24.0 and rustc 1.100.0: `text-browser`, the kit's one
case that takes the pass and is tagged, 25,840 to 25,275, 565 fewer; the staged cases that
take the pass and are not tagged one more, which carries that the pass was taken to the
stage after it, three of them two more at a median (`get` 18,352 to 18,353, `post` 22,834
to 22,835, `text` 17,193 to 17,194, `get-browser` 23,892 to 23,893); `page`, which takes
neither, 33,214 to 33,215 and `page-browser`, tagged after a search as before, 211,828 to
211,836; the unstaged cases within one; allocations a request the same in all 19 cases
and idle memory no higher. A scope is 336 bytes before and after, with each of its other
fields at the offset it had and the new byte beside `own` (x86-64 Linux, rustc 1.100.0,
all features; without the `types` feature a scope is 328 bytes with the byte, `own` at 320
and the byte at 321, read on the change alone; `a_scope_s_layout` in
`crates/corten/src/router.rs` holds the size for each and that the byte is in `own`'s
word). How the search is compiled decides more than the change does on a tagged
page: at `dd17a6e8c`, which handed the stage the byte itself where `10bfc8a21` hands it by
reference, `page-browser` counted 211,891, 55 more, the lookup of `Cache-Control` a call
there); measured (with compiled lines kept in an ordered slice, a scope is 256 bytes with
`types` and 248 without it. The tag byte still follows `own`, at offsets 249 and 241
respectively. One `a_scope_s_layout` test run per feature set, x86-64 Linux, rustc 1.100.1,
test profile);
measured (deferring the native API policy at `1ab95860a0` against `438f3c461b`:
[Request Cost](https://github.com/corten-run/corten/actions/runs/49060307598/job/150920122300),
median of three counts, fell from 14,835 to 13,935 instructions a request on `get-own`
and from 16,911 to 16,010 on `post-own`. Replacing the body box to hold a shared policy
reference raised allocations from 12 to 13 and 14 to 15 respectively);
measured (filling a slot in the original box at `aaea555e44` against `9c1f109edc`:
[Request Cost, kept connections](https://github.com/corten-run/corten/actions/runs/49096529424/job/151026215555),
median of three counts. `get-own` fell from 13,941 to 13,838 instructions a request and
from 13 to 12 allocations; `post-own` from 16,017 to 15,914 and from 15 to 14. The plain
outgoing whole body reserves an optional index even when it never defers: a 40-byte box
instead of 32 on x86-64 Linux in release builds. `text` rose 26 instructions (+0.17%),
`page` 8, `json` 28 and `text-browser` 26, with no change in allocations on those four.
Deferral fills the slot once. The native writer borrows the compiled lines from the same
router dispatch that assigned the index at startup, never from a lookup by request path
or a table shared between apps);
measured (buffered compression reusing scope defaults, `bench/request-cost`,
`65cfed591f` against `d000391f0d`, callgrind, median of three counts. Staged `get` went from
15,942 to 15,609 instructions a request, 333 fewer; `post`, `post-absolute` and `json` also
saved 333, `text` 334, `get-browser` 342, `text-browser` 34, `page` 24 and `page-browser` 16.
`unstaged` and `pipeline` were unchanged. Allocations and idle live memory did not rise, and
all 79 slots answered byte for byte with `Date` and `ETag` masked. See the full table in
[#3037 Reuse scope defaults in buffered compression](https://github.com/corten-run/corten/pull/3037#issuecomment-7572764510));
measured (deferring a page document's lines, `bench/request-cost`, `8953ae2692` against
`282ab54baa`, Callgrind 3.24.0, rustc 1.100.1, median of three counts: `page` went from
31,096 to 28,611 instructions a request, 2,485 fewer, and `prefill-f32` and `prefill-f64`,
whose pages are deferred too, saved 2,483 and 2,484. Answers that decline cost a little
more: `page-public` 40, `screen-json` 36, `text` 28, `json` 26, `post` 25, `get` 20,
`page-browser` and `get-browser` 12 and 13, `unstaged`, `pipeline` and the planned JSON
rows 1 to 4, none over 0.2%. Allocations were the same on all 18 rows, and the 36 answers
were byte for byte the same with `Date` masked. Hosted Request Cost on `f88028ae9b` against
`6a3b515531` counted every row: `page` 2,499 fewer, and the rows that decline at most
+0.462% (`cookie-path` +87; `idle-feed-own` +87, `media-stream` +41 and
`post-long-many-fields` +114 a connection, each under 0.25%), all inside the kit's budget,
no allocation rising and all 114 slots the same);
measured (a page scope's other answers given its lines as one block, `bench/request-cost`,
`7e24a4b13c` against `1f5d4287cd`,
[hosted Request Cost](https://github.com/corten-run/corten/actions/runs/50819131940/job/156861897089),
Callgrind, rustc 1.100.1, median of three counts: `close`, a page route's short text on a
connection that closes, 20,312 to 18,572 instructions a request, 1,740 fewer; the scope's
other buffered text, JSON and media answers about 1,765 fewer each; the page's document,
which already took its block, 14 to 18 more; no row above +0.112% (`cookie-path`, whose
`Set-Cookie` leaves it to the stages), no allocation or idle reading rising, and every
answer the same but for the build's shell key); reasoned (a page scope's block holds no
per-request value: `Applied::lines` builds the scope's lines with a nonce slot no request has
taken, and the pass leaves to the stages an answer whose request took its nonce, so a nonce
is still drawn and written for each request that takes one);
measured (an answer's `Cache-Control` in its scope's block, `bench/request-cost`, `ed6b20cebf`
against `c597889dd2`,
[hosted Request Cost](https://github.com/corten-run/corten/actions/runs/50914208348/job/157187043700),
Callgrind, rustc 1.100.1, median of three counts: `get` 12,442 to 12,133 instructions a
request, 309 fewer, `json` 311 fewer, `text` 299 and `close` 298, `get` and `text` sixteen at
a time 308 each; the largest rise in 131 rows 0.17% (`pipeline-hsts`, 13 more), `screen-json`,
whose own `Vary` keeps `Cache-Control` in its map, 19 more, and no allocation or idle reading
rising);
measured (the same, a local count of one window of 1,000, `6aae965c9e` against `c597889dd2`,
Callgrind 3.26.0, native HTTP/1.1: `get` 308 fewer, `json` 311, `text` 299 and `close` 361,
63 more than the hosted count saw, `get` and `text` sixteen at a time 304 and 262; `page`,
whose document keeps `Cache-Control` in its map, 10 more);
reasoned (a scope's `Cache-Control` is Corten's own default: `Applied::lines` settles an
answer with no header, to which `cache::settle` adds `private, no-cache` or, under
`Policy::without_default_cache_control`, nothing);
reasoned (no stage after `Applied::ready` reads such an answer's `Cache-Control`: the settle
stage does not run for it, the tag stage and compression are given what it says
(`cache::BesideATag`, `compress::BesideCoding`), a scope that names origins has no block, and an
outer layer, access logging or `corten dev` turns every block off);
measured (a coding offer's answer and a caller's given their scope's block, `bench/request-cost`,
a local count of one window of 1,000, `3c31079f59` against `bc3997308a`, Callgrind 3.26.0,
native HTTP/1.1: `page-browser` 208,618 to 205,744 instructions a request, 2,874 fewer,
`text-browser` 2,162 fewer (9.8%), `get-browser` 1,747 fewer (9.0%) and `page-caller-browser`,
a signed-in page, 3,059 fewer. An answer that took its block before pays for `Owing` and the
last step: `get` 41 more (0.35%), `text` 39, `json` 38 and `page` 52 (0.19%). `page-304-browser`
pays 51 (0.07%) and `page-public` 21; planned and unstaged answers none. In cases the kit
does not have (tags named, `HEAD`, errors, held event streams, callers' text), one
window each, the largest rise is 0.36% (API text with no offer, 41 more). Every `GET` and
`POST` answer was the same but for the build's shell key. The stage's future is 1,992 bytes and the handler's 664, as before);
measured (a page with a `Set-Cookie` given its document's block, `bench/request-cost`, a local
count, medians of five windows of 1,000, `d18f1f32ab` against `f47deb8bff`, Callgrind 3.26.0,
rustc 1.100.1, native HTTP/1.1: with one cookie and no coding offered 31,655 to 28,831
instructions a request for a visitor not signed in (8.9%) and 34,520 to 31,695 for one who is
(8.2%), with five or twenty cookies 2,719 fewer, and for a browser 3,050 to 3,197 fewer. `page`,
`page-browser` and `page-caller-browser` take 16, 71 and 30 fewer, and `page-public`,
`page-304-browser`, `text` and `get` move by 1 at most. A page still refused for another header
of its own takes 2 to 74 fewer with none, one, five or twenty cookies, as the check reads each
name once: one that read every line, at `ddb7b27cbc`, cost such a page about 26 a cookie, 518
at twenty (0.94%, over the +0.5% counted budget). No allocation total changed, and every answer
was the same but for the build's shell key and, where coded, the length it compresses to);
measured (a prototype that only lifted the exclusions, at `f6a9b9fd37`, release build:
`an_answer_is_sent_the_same_whoever_writes_its_scopes_lines` fails on a held event stream sent
with gzip, whose head has none of its scope's lines);
measured (compression's `Vary` in the block, `bench/request-cost`, `c20f3f19c5` against
`9419d17454`,
[hosted Request Cost](https://github.com/corten-run/corten/actions/runs/50944770637/job/157289159332),
Callgrind, median of three counts: `get` 12,127 to 11,752 instructions a request, 375 fewer,
`text` 385, `json` 373 and `close` 391, `get` and `text` sixteen at a time 377 and 375; the
largest rise in 131 rows 0.16% (`post-long-method-byte-own`, 68 more on a connection of two
requests), `get-browser` 18 more and `screen-json` 11; no allocation total changed in 126
rows, and five of six idle readings are equal, the sixth 64 bytes more over 5,000
connections);
measured (the same, a local count of one window of 1,000, `a1706e0758` against `143d508b24`,
Callgrind 3.26.0, native HTTP/1.1: `get` 376 fewer, `text` 385, `json` 373 and `close`,
median of seven, 267; `screen-json`, whose own `Vary` keeps the line in its map, 10 more; in
the kit's 126 cases the allocations a request the same, and every answer but for the build's
shell key);
measured (the same count of the answers the kit has no case for: the largest rise 25
instructions, 0.22%, a short text from an app without security headers or a default
`Cache-Control`, which has no block to take the line; 10 for an answer with a `Vary` of its
own; and 2 for a page scope's short text with gzip offered and for its long text, which is
compressed. The kit's `get-browser`, an API's short text with a coding offered, rises by 19,
the same in five counts: an API has no tag stage, so its answer reaches compression as one
given its scope's lines and the length of its map is read, 12 instructions in
`compress::finish`, where the page scope's stops at the test before; the other 6 are the
allocator's own periodic work, 55 calls against 53 in the 1,000 requests);
reasoned (nothing after `compress::finish` reads such an answer's `Vary`: the router's last
step adds only a `HEAD`'s length, the connection reads its `Connection`, length and framing,
`route_output` its status, type, challenges and `Retry-After`, and an outer layer, access
logging or `corten dev` turns every block off);
measured (the text write's hosted count at `703f451667` and its declined writes' local
count at `bac5f499d8`, given with the write plan above, and its wire tests against the
stages);
measured (a coding offer planned in a build without `compress`, given with the admission rules
above);
measured (a write that offers a coding planned, given with the write plan's counts above);
measured (an answer's type and one `Vary` given in the pass, `bench/request-cost` on its own
connection, `528e39c9ca` against `34825cb719`, Callgrind, median of three counts:
`screen-json`, a screen's data, 18,612 to 17,796 instructions a request; a data client's
`406` from a page route and a screen's `404`, counted with two cases outside the kit, which
carry `Vary` only after the change, 23,604 to 24,025 and 17,453 to 17,886; `json`, `text`
and `get-browser` 10 or 11 more (not profiled), `post` 1, `page` and
`page-browser` the same; allocations a request the same in all nine);
measured (again, with the names added only where a failure is replaced in JSON and given to
the answer another client gets in its place, #3532: `3b5bb1d83d` against `34825cb719`, the
same way: `screen-json` 18,597 to 17,780; the `406` and the `404` 23,584 to 23,995 and
17,438 to 17,861; `json`, `text`, `get-browser` and `page-browser` 8 or 9 more, `page` 3
fewer, `post` the same; a screen's `404` page to a browser and to an `Accept: */*` client,
two more cases outside the kit, 1 fewer each; allocations a request the same in all eleven);
measured (again, after the second review for
[#3532 A data client's Problem Details from a page route does not name Accept in Vary, while the browser's error page does](https://github.com/corten-run/corten/issues/3532):
a sign-in redirect's `Vary` written as one line, a redirect the error page gives and its
plain fallback named, a page route's plain text told a failure without reading its text and
`Vary` looked up once, `fc023bf36f` against
`34825cb719`, the same way, both built in one directory, with eight cases outside the kit:
`screen-json` 18,612 to 17,796; to a data client, the `406` 23,604 to 23,999, a screen's
`404` 19,681 to 20,076 and a `without(error_pages)` route's `404` 17,928 to 18,321; that
route's plain-text `404` to a browser 21,748 to 22,187; a typed parameter's plain-text `400`
to an `Accept: text/plain` client 21,038 to 21,759 (22,100 at `c8c81bf8c8`, which read the
text to tell it); the error page's plain fallback when that page fails 35,011 to 35,388; a
sign-in redirect to a browser 23,912 to 23,962 (at `1ab20f42c9`, whose second `Vary` line
this replaces, 25,311 and 21 allocations against 23,929 and 19 in another build); a screen's
`404` page to a browser and to an `Accept: */*` client 1 and 2 fewer; `json`, `text` and
`get-browser` 9 more, `post` 1, `page` 2 fewer, `page-browser` 54 more (its count had 268
instructions on other threads); allocations a request the same in all sixteen. The rows of
`crates/corten/tests/router_cost.rs` at the same commits, glibc then jemalloc, median of
three: a route with a parameter 10,473 to 10,492 and 9,879 to 9,898, under an API 7,835 to
7,851 and 7,265 to 7,281, a `POST` 10,704 to 10,726 and 10,121 to 10,140, the 404 page
16,646 to 16,644 and 16,002 to 16,000, unstaged 4,514 and 4,530 both sides; the 16 to 22
more are the pass's test of a second line (`Applied::give`, 21 a request in the profile at
`da40b8df74`), and a test that looked for `Vary` on every error page, at that commit, cost
the 404 page 153 and was taken out);
measured (the #3536 follow-up at `6c66240834` against main `1f5d4287cd`, the same native
request-cost fixture on CPU 0 with Callgrind and three counts per row: the vacant-`Vary`
page failures fell by 9 to 12 instructions a request, `page-data-406` 23,978 to 23,969,
`screen-data-404` 17,868 to 17,858, and `without-data-404` 17,869 to 17,857, and the
plain-text typed-parameter failure fell 24, `rejected-text-400` 21,214 to 21,190. The
browser failures, sign-in redirect and ordinary `json`, `text` and `get-browser` rows were
unchanged within the count, `screen-browser-404` 28,625 to 28,624, `screen-other-404`
23,559 unchanged, `without-browser-404` 28,625 unchanged, `sign-in-browser` 25,585 to
25,585, `json` 14,149 unchanged, `text` 13,897 to 13,896 and `get-browser` 19,244
unchanged, `page` was 27,135 unchanged and `page-browser` 208,549 to 208,565. The
allocations were unchanged on all measured rows. The in-process `router_cost` rows, with
the two request windows subtracted and divided by 1,000, were parameter 10,976.116 to
10,976.116, API 8,332.033 to 8,332.130 and POST 11,202.995 to 11,202.992, and that fixture
has no global allocator and so has no allocation count. The answer files' `Vary` lines were
identical, with no duplicate line added, and only generated shell and connection digests differed.);
measured (a head's field lines held outside its map behind a planned answer,
`bench/request-cost` both parts, `5c931ffa3b` against its merge base `2f2f139a92`, Callgrind
3.24.0, rustc 1.100.1, median of three 1,000-request windows a case: the figures given with
the lines above, every one of the 129 instruction rows between -24.78% (`json-read-wide`) and
+0.32% (`pipeline` and `pipeline-own`, 16 at a time), the 124 allocation rows the same but
`json-read-wide` (9 to 7), the six idle readings unchanged and the native syscall totals of
the three cases it reports the same; the record is the tag `evidence/cpu-headers-count-4`,
the count at `6b3b19365c` against `3fcc18ca9f` the tag `evidence/cpu-headers-count-3`, and
the counts at `aaa1d76b1a` and `1dc8d812aa` against `5c80bf6485` the tags
`evidence/cpu-headers-count-2` and `evidence/cpu-headers-count`); measured (holding
behind every planned answer missed the placement margin on a connection that alternates a
planned read with a page, the plan-2 reading given with the lines above, which is why a
connection that mixes holds no head, and plan 3's readings of that connection and of an
unplanned request at `aaa1d76b1a`, both within it); reasoned (a held
line's value is made a `HeaderValue` only when the map is filled, and the map holds every
value the parser admits: `a_field_value_is_admitted_by_the_parser_as_by_the_header_value`
puts each of the 256 byte values in a field value, short and long enough for the parser's
vector search, and requires the connection's scan (httparse 1.10.1) to accept the head
exactly when `HeaderValue::from_bytes` admits the value, so a value the parser admitted
reaches no refusal when it is filled, and one that did would panic (`head::unadmitted`)
rather than drop the line unseen); measured (a write that names words, `bench/request-cost`
at `90e7ad2517` against `18247eb5ea`, the median of three windows of 1,000 requests a case:
`words-write`, a text `POST` without `allowed_origins`,
16,686 to 9,866 instructions a request and 10 allocations to 5, `post` 9,865 to 9,864, and
four cases over the budget by up to 1.719%, which rose by at most 6.5 instructions (0.015%)
when read again in six rounds of three windows a build, for
[#3685 Let a write or a body reader name the stages its route goes without](https://github.com/corten-run/corten/pull/3685));
reasoned (`same_origin`
costs a route that names nothing no step: the word is read only of a write the check has
already refused, and the credentials are taken off by a `Stages` value of its own, which
`Stack::staged` gives a route that names the word); platform (a browser sends no
`SameSite=Lax` cookie on another site's `POST`, and sends it on the top-level `GET` a redirect
makes of it, draft-ietf-httpbis-rfc6265bis-20, 5.6.7, which the guide's second request rests on;
a browser lets no script write `Origin`, `Connection` or a `Sec-Fetch-*`, by the Fetch standard;
a browser gives a script no answer that says `*` to a request with credentials, by the Fetch
standard); reasoned (the guide's checks follow OpenID Connect Core 1.0, 3.2.2.11 and
15.5.2, the `nonce` compared and bound to the browser; RFC 9700, 2.1, a `state` used once and bound to
the browser, and 4.4.2, the provider asked kept with it); bet (an app that names `same_origin` makes
the checks the guide shows, which Corten cannot see); measured (`unchecked_origin`'s paths,
asked of apps and read by a model of 1,536 ways to read a path, by a run outside the tree over
every path of up to four of 17 pieces chosen to be hard, a part of which the tree's tests read:
of 171,634 beside an area, 49,112 are passed on, and of 687,412 beside routes of the app's own
that begin alike, 79,256, none of which any reader finds in another scope or at another route
that Corten checks. Of the first, 56,970 are refused though every reader agrees: 28,508 with a
segment that is there for some servers alone, 20,147 with a `\`, 3,384 with a name of dots and
spaces, 2,112 with an encoded slash after a `;` and 2,819 with a `%25` before two hex digits,
which a server that decodes once reads as text; the pieces say nothing of how often a real path
has one; and what the word costs a relay whose path is plain, 2,720 instructions and two
allocations a request over the same relay without it, `relay-unchecked` 19,928 to 22,648 at
`d131bf62bc`); bet (the server behind a relay that says `unchecked_origin` refuses the writes it
does not want, on every method, as the guide's first warning asks, and reads a path in no way
the list above leaves out); measured (the `unstaged` lane put together three ways, the request
cost kit's median of three counts of 1,000 requests on one kept connection, two rounds within
one instruction of each other, the answers byte-identical, as `unstaged` and `pipeline` at depth
1 and then 16: one boxed future, at `c6d973c068`, 10,545, 9,204, 8,138 and 6,796 instructions
with 10 and 8 allocations; three boxed layers, at `bafacfe50b`, 10,956, 9,619, 8,550 and 7,212
with 12 and 10; the handler's future inline, at `bbde601cff`, 10,582, 9,084, 8,175 and 6,674
with 9 and 7, and the staged `get` 15,593 against 15,577. No cycles were read, so they rank
shapes and claim no speed); measured (`Floor`, callgrind, runs not recorded, at `28bc7cf252`:
one handler's `GET` on a `Server` 6,633 instructions with no floor and 8,199 with it, with no
allocation more, and 8,498 for the same answer from an `unstaged` route of an `App`); measured
(one module in an `App` and served alone, callgrind, in process, runs not recorded, at
`15114391e6`: a `GET` 9,524 and 9,473 instructions, a `POST` 13,104 and 13,110, an unknown path
9,285 and 9,160); measured (a program of one JSON API with no `App`, default features and
`json`, a stripped release build for x86-64 Linux, runs not recorded: 3,561,536 bytes with the
page stages in it and 2,874,656 without, where the same module in an `App` is 3,558,640);
platform (HttpArena's rules for Standard, at `http-arena/HttpArena@dad3e5792d`, allow
"Non-default configuration" only where the framework's own production deployment guide
recommends it, and its validation reads `Content-Type` on text and JSON, `Content-Encoding` on
the compressed profile, `Allow` on `OPTIONS /spec` and the echoed headers, and no other line);
bet (the apps that want part of the stages are APIs that services call, behind a
gateway, and such an API needs `Caller<T>` and not an app's health paths; a client that is not a
browser sends neither `Sec-Fetch-Site` nor `Origin`, so the floor's check refuses it nothing;
and an app that implements a word's trait for its extractor keeps the obligation the trait
documents);
value (one way to do each thing, Value 5, and good defaults with easy
overrides, Value 7; one place that says what goes around a route, the stages or an unstaged
route's lane, for 71 to 86 instructions that keep the route inside the bound below, Value 5
within Value 1).

Revisit when: a planned handler can fail on its own (every non-200 is now treated as
Corten's own failure), a write stage other than the host and same-origin checks comes to run
before an API handler (a planned write would skip it), a stage comes to read `Cookie` or
`Authorization` for an API answer with no `Cache` mark (a session the stages keep, a cache
rule or a `Vary` on credentials), another reader or answer enters the fixed response path (last
met when `String` and `Bytes` joined the write plan and a planned write came to answer text,
2026-12-16), its scope's
lines change, an admitted field other than `Accept-Encoding` (whose one
negotiation the planned writer already applies) starts to affect a stage, or a different answer
class wins a byte-identical comparison; an app must have another site's post and the visitor in
one request, which `same_origin` refuses, other than to pass it on to a server that checks it
(`unchecked_origin`; this condition was met by such a relay on 2026-12-27), or finds the visitor
on such a route by a way the guide does not name; a server behind a relay that says
`unchecked_origin` is found reading a path that was passed on as another scope's, or needs one
that is refused; an app must let sites it can name write through one relay; an API has a post
that only a form on a site not known in advance can send, and
that `Api::allow_any_origin` cannot let in; a browser keeps something to identify its visitor by,
other than a cookie, that an API open to any origin takes for a caller;
browsers stop sending `Sec-Fetch-Site`, or send a `SameSite=Lax` cookie on another site's post;
an app's extractor that implements a word's trait is found reading what the stage protects,
which says the documented obligation is not enough and the traits should close; a counted
reading shows another stack shape that meets the rule for typing one, or an app needs planned
byte answers; an API served with no `App` needs an app's health paths or a page; HttpArena says
the entry is not Standard, or changes what Standard allows or what its validation reads, or a
side-by-side measurement on its profiles puts another composition ahead of the entry; an app
needs the stages in another order, or a step at a stage the tuple's place cannot reach and a
tower layer around the app cannot serve it; or a stage with no word (the middleware,
the security headers, the cache rule) saves cycles a request under load beyond the spread of
alternated rounds when a route goes without it, after taking out the work the request or the
route's declaration already shows the answer cannot use, without taking away a document's
security headers, or a word's saving falls inside that spread (`compression` and `error_pages`,
whose upper bounds did not clear 1%, are read again with the next change to their stage); or a
browser the runtime supports shows a PDF sent with a sandbox differently from one sent without
it; or no
app but listings-feed uses `unstaged` by the next minor release; or an unstaged route costs more
than about 100 instructions over 6,943 in the app's routes and 6,993 in an API's module with
jemalloc: what it cost with its checks in its handler at `8ddeaea2` (6,932 and 6,982), and the
11 that reading a `NoStore` mark added, measured in the app's routes and taken as the same in
an API's module, whose lane runs the same `unstaged_headers` (7,003 and 7,068 through its lane,
7,030 and 7,076 since step 4), and over what its host check has cost
since it refuses what HTTP does not allow (`5c7b006dc`: 19 to 49 for a request whose first
header line is not `Host`, and in an app that answers to any host 84.5 with `Host` first and
285.6 with it last of eight since `b52f57475`, measured), when a control that shares no code with
Corten counts the same in both builds (a plain axum router, 7,085 in both, until step 4; since
step 4 a `service_fn` with no framework, 3,190 in both), or the control itself moves between
builds by more than the route does, which says the harness no longer separates them; or, in
one build of `tests::patches::what_a_request_in_an_area_costs` with jemalloc, a request in its app
with two areas and an API costs more than about 100 instructions over the same request in its
app with none, beyond the difference measured once each route was given its scope (at
`6ffc316f`: 5,472 for the page in the inner area against the same page as an app route, and
690 for the API's JSON route against the same handler as an app route); or, in one build of
the same harness in its app with areas, a page an app catch-all answers outside every area,
which looks its scope up by path, costs more than about 100 instructions over the same page at
an app route there, beyond the 667 measured at `084db982` (19,236.7 through the catch-all
against 18,569.8 at the route, a catch-all's match counted in it); or a route whose every
path is outside the other prefixes is sent by path for a reason other than a static route
beside it answering those paths first, which says the segment count has grown looser
than it reads; or one is given a scope while one of its paths is under another prefix, which a
request would then answer with the wrong area's settings; or
`tests::url::can_match_under_never_says_no_where_matchit_matches` fails, which says the matchit a
build resolves matches a path the count says a route cannot reach; or Corten's exact
matchit 0.9.2 pin changes, whose matching and conflict rules must be read again;
or a derived route, or an area's or API's, may put text before a parameter, which
`parse_path` and `route_shaped` refuse today; any of which the count must then follow.
Also revisit if `router::tests::staged_page_future_sizes` fails on x86-64 Linux because a
boxed future grew. It measures the real stages and typed handler for a small page without
app middleware or layout reads, and holds each boxed future within the size of one request
of what its build profile measured, so a stage that holds the request again across the
stages after it fails the test. A compiler that moves a future's layout by that much fails
it too, with no change to the stages, and so does a change that shrinks a future by that
much, which only lowers the measurement. Measure both profiles again before moving a
measurement.
Move the class of each name out of the head when planned reads come to be served by a
connection that does not write it, or behind app layers, whose router can run after the
connection has cleared the note; when plans come to admit different names, or a name's class
to depend on more than the name; when anything between the head's read and the planned stages
can change the request's fields, which the note stands on: it is of the fields as the
connection read them, and a layered router that runs synchronously inside the service's call
runs inside the note's window, so a layer that changed the fields first would be planned on
names the request no longer has (a debug build asserts the note against the fields in
`PlannedRead::accepts`); or when the note costs `get` more than about 30 instructions
(14 at `495e81b986`). Put every head's lines in its map as it is read again when a plan comes
to read a field the head's lines do not hold for it, or something between the head's read and
`Dispatch::fill` comes to read the map; when a connection other than Corten's comes to be
answered by a plan (today a plan binds only on a router built `direct`, for Corten's own
connection with no app layer or access log and not in dev mode, which `App::router()`
and the hyper connection the differential tests compare against build without, and both
plans require HTTP/1.1); or when holding the lines saves the planned reads with a browser's
lines fewer than about 1,000 instructions, or costs a request it does not hold more than
about 50.
The write plan's same-origin answer stands on the note as well: a head
without the `PlannedRead::SITED` mark is admitted without `Origin::permits` reading it, so a
field `Origin::permits` comes to read must set that mark as the head is read, and a coding the
stages come to choose from a field other than `Accept-Encoding` must set `PlannedRead::CODED`,
which leaves the offer unread when it is clear. Give `Expect`, `Origin`, `Range`, `If-Match`,
`Upgrade`, `Sec-WebSocket-Key` and `Sec-WebSocket-Version` back to `http` when the head stops
classing names. Every plan declines them, so `field_name` can record that decision as it matches
their bytes. The last six are here for the cost of reading them on particular requests
([Choice 78](078-own-http1.md)), not for how often a browser sends them.
Read the three `Accept-Encoding` lines the compression stage compares whole again when a
browser Playwright runs sends another line (the list then takes it, and drops one no
browser sends), or when requests are found to reach apps with the line rewritten more often
than not.
Read the host check's look at the first header line again when requests are found to reach
apps with `Host` on a later line more often than not, or when Safari is found to write it
later, as Playwright's WebKit does on Linux: a request then pays the look and the search.
Take the one pass at the last stage out, so that every answer is given each line by the
stages again, when it saves the short answers that take it fewer than about 150
instructions (`router_cost.rs` with jemalloc: 450 on its text and 312 under an API at
`fad2caf29`); or when the pass and the stages differ in what they send or in the marks an
in-process relay receives; or
when a stage comes to read something of an answer or its request that the pass's two tests
cannot vary, so that nothing would hold the two paths equal. Search every answer's lines
again if a tag depends on a header that `cache::BesideATag` does not check at startup:
it now carries the compression opt-out as well as checking which lines accompany the tag.
Revisit also when leaving the search out saves `text-browser` fewer than about 150
instructions (565 at `10bfc8a21`); or when a scope comes to be larger than it was before
it kept what its lines say, or to keep that where a request reads nothing else, which
`a_scope_s_layout` fails on. Revisit deferring a private API answer's lines if the ordinary
router and native writer disagree on their order or bytes, a later stage needs to read a
deferred field, or the saved work no longer justifies the larger box on plain buffered
answers that never defer. Revisit deferring a page's document lines if the native writer and
the stages disagree on a page's lines or their order, a stage after `Layer::secure` comes to
read a document line, a public or kept page is to defer (measure cache hits and invalidation
first), or `page` saves fewer than about 1,000 instructions a request by it (2,485 at
`8953ae2692`, Stands on).
Revisit a page scope's block for its other answers if the native writer and the stages
disagree on their lines or their order, a stage after `Layer::secure` comes to read one of
those lines or to put a per-request value among them, the pass comes to take an answer whose
nonce was taken, or `close` saves fewer than about 300 instructions a request by it (1,740
at `7e24a4b13c`, Stands on).
Revisit a settled block if a stage after `Applied::ready` comes to read `Cache-Control` from
the map of an answer that brings its type at most, or to add a line that belongs before the
scope's, if a scope can set a `Cache-Control` of its own (`Wire::of` asserts it cannot: one
that says `no-transform` would have to stay in the map for compression), or if `get` saves
fewer than about 80 instructions a request by it (309 at `ed6b20cebf`, Stands on).
Revisit the block of an answer to a coding offer or of one read from who asks if a scope's
lines come to say anything of the request or of who asked, if a scope can have a
`Cache-Control` other than Corten's default, if the app's code comes to run for a whole answer
after `Layer::secure` reads that mark, if an answer gets a second way out of the stages beside
`Owing::through`, if a stage comes to run after that step (one that put another body on an
answer would lose the whole block), if something in the last stage comes to put another body
on an answer after compression has named itself in the block (it would lose that `Vary`), if a
`HEAD`, a `CONNECT` or a switched answer comes to take one, or if `page-browser` saves fewer than
about 1,000 instructions a request by it (2,874 at `3c31079f59`, Stands on).
Revisit leaving a page that sets a cookie its block if the cache stage comes to look for the
cookie anywhere but the header map or not to run for a page that took its block, if a stage
other than the cache stage comes to read a `Set-Cookie`, if any stage or the block comes to
write or move one, if a refused page comes to pay for each cookie it sets, or if
`page-caller-cookie` saves fewer than about 1,000 instructions a request by it (2,824 at
`d18f1f32ab`, Stands on).
Revisit compression's `Vary` in that block if anything after `compress::finish` comes to read
`Vary` from such an answer's map or to add a line that belongs before it, if compression comes
to give a buffered answer another line or value (`Wire::of` holds the one it gives), or if
`get` saves fewer than about 80 instructions a request by it (375 at `c20f3f19c5`, Stands on).
Revisit the unstaged lane's block under `hsts` if it stops saving instructions on the
`unstaged-hsts` and `pipeline-hsts` cases, if anything between the lane and the native writer
comes to read or change an unstaged answer's header map, or if the lane without `hsts` moves
for it.
Revisit a route's stack as a value when the words its stage future reads on every staged
request cost a route that names nothing more than the +0.5% counted budget, or when a shape and `Stack::of`
come to resolve the same setting of a scope in two places again.
Reopen the buffered compression shortcut if any step between `Applied::ready` and
`compress::finish` can add `Cache-Control: no-transform`, `Content-Encoding` or `Content-Range`.
Revisit the one-pass reads of a short request (`Mode::read`, `range_header`) if
`COMPACT_HEADERS` changes, or if `http`'s lookups on a short map get cheap enough that the
counted range and page cases no longer save instructions with them.
Revisit holding a planned answer's request once in the router's box when
`planned_answer_future_sizes` or `planned_read_future_sizes` fails, a planned box or the
plan's stage having grown by a request's size or more, or when something a plan admits
comes to read the request after the handler's call has taken it.

Last checked: 2026-12-31, a router served with no `App`, by `tests::alone`, `tests/alone.rs`,
`tests::words` and the doctests of `corten::stage`, at `a985fd7575`; 2026-12-30, `Floor`, by
`tests::floor` and its counts at `28bc7cf252`; 2026-12-30, the size of a program with no `App`,
recorded at `b3b502d57a`; 2026-12-29, one module's counts in an `App` and alone, at
`15114391e6`; 2026-12-28, the paths of
`unchecked_origin`, by `tests::relay` at `777a003d68`, read by a
model of 6,144 readers, with no other server run; 2026-12-27, the word itself, by `tests::relay`,
`tests::words` and the doctests of `corten::stage` at `d131bf62bc`, and its form of `..` by the `url` crate
2.5.9, with no browser run;
2026-12-25, `same_origin` and an API open to any origin, by `tests::words`,
`tests::api` and the doctests of `corten::stage` at `6e14bcce6b`, with no browser run;
2026-12-24, words on a write and beside a body reader, by `tests::words` and the
counts at `90e7ad2517` against `18247eb5ea`;
2026-12-22, a page with a `Set-Cookie` given its document's block, its bytes and
its counts at `d18f1f32ab` against `f47deb8bff`;
2026-12-22, a coding offer's answer and one read from who asks given their scope's
block, and what is sent with and without the blocks, at `3c31079f59` against `bc3997308a`;
2026-12-22, a write that offers a coding, by its wire tests at `c1a4a3c0c6` and its counts at
`b5239b7d57` against `7fc75134ba`; 2026-12-15, the four-word placement and maintainer decision at
`9e94ca2fc6` against `e5d11d62f9`; 2026-12-14, browser `Accept-Encoding` and `Host` placement
in Chromium 160, Firefox 162 and WebKit 27.2; 2026-12-19, planned header holding and future
sizes at `4fb7969c53` against `8f7065a4b8`; 2026-12-16, `http` 1.6.0 and the String/Bytes
write plan at `703f451667` and `bc8818d14f`; 2026-12-22, the stage and route implementation
reasoning at `3c31079f59`; 2026-12-11, the lane's three forms, at `c6d973c068`, `bafacfe50b` and
`bbde601cff`; 2026-12-11, HttpArena's Standard rules and its `scripts/validate.sh`, read at
`http-arena/HttpArena@dad3e5792d`.
