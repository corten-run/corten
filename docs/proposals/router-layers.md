# Router layers: a route's stages as layers, and a router served without `App`

[Back to the README](../../README.md)

A design ahead of its code. Nothing on this page is built. [docs/design.md](../design.md) records
what Corten does, and has no Choice that is decided and not built, so this design is kept here
until it is: each step [below](#the-order-it-is-built-in) lands on its own reading, moves the
text it makes true into a Choice in the house form (and rewrites
[design Choice 28](../design.md#choice-fixed-stages) and
[design Limit 12](../design.md#limit-fixed-stages) where it changes them), and this page goes
with the last. Until then a route takes every stage or, with `unstaged`, none.

It answers
[#3047 Design a typed router that is safe to serve without App](https://github.com/corten-run/corten/issues/3047)
and steps 2 to 5 of
[#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030).
The goal is that an app composes only what it uses, with `App` the default composition and no
private path. The names are this page's; the pull request that adds one may spell it better and
says so here.

## The floor

What every route keeps is not a stage, and no word removes it:

1. The host check: a name the server does not answer to gets `421`, a request HTTP does not
   allow `400`.
2. The same-origin check on a write: every method but `GET`, `HEAD` and `OPTIONS`, so `TRACE`
   and a method Corten does not name as well. A word for it could only ever be a mistake (it
   does nothing on a read, and a write may not lose it), so there is none. An API's allowed
   origins widen the check; nothing replaces it.
3. A panic logged and answered `500`.
4. `X-Content-Type-Options: nosniff` and `Content-Security-Policy: sandbox` on an answer the
   security headers stage does not finish. The maintainer decided on 2026-12-11 that these
   stay and have no word.
5. `private` on an answer that sets a cookie or says `NoStore`, with a CDN's caching lines
   taken off; and an answer whose handler drew a form's submit key made `private, no-cache`
   with no CDN line and no tag, whatever it said of itself.
6. Under an API, the API's JSON for a failure.
7. On a router served alone, `Strict-Transport-Security` when its `Policy` says `hsts`: with
   no page to send it, the floor does.

Items 1 and 3 to 6 are what an `unstaged` route keeps today; it answers reads only, so item 2
never runs for it. A router without `App` keeps the floor too. The `Server` proposed in
[#3046 Serve a tower service on Corten's HTTP/1 connection without an App](https://github.com/corten-run/corten/pull/3046)
(open as this is written) would check framing, the target and the authority's syntax and
nothing of policy, so a router that dropped the host check there would answer to a rebound
name; that pull request took its bare router out for this reason.

A stage Corten adds later applies to every stack, `unstaged` included, unless the change that
adds it also names a word for it: a new protection is on by default.

## Layers

Each stage of [design Choice 28](../design.md#choice-fixed-stages)'s order is a layer with two
halves: what it resolves once at startup from the route's declaration (its methods, its
handler's argument and answer types, its scope's settings), and what is left for a request.

| Layer | Resolved at startup | Left for a request |
|---|---|---|
| Host check (the floor) | The names the server answers to | The `Host` line or the target's authority |
| Same-origin check (the floor) | Nothing to run for a method that changes no state | `Sec-Fetch-Site`, then `Origin`, on a write |
| Deadline and signal | The scope's deadline and body limit; whether a reader takes the body or a `Signal`, or the answer can stream | The connection's timer once the handler is pending ([design Choice 77](../design.md#choice-deadline-timer)); a `Signal` only where one is read or the answer streams |
| Middleware | Whether the app's, the area's and the API's tuples are all empty | The steps |
| Error pages | The scope's page or JSON shape | A failure, when there is one |
| Security headers | The scope's lines as one encoded block for each class of answer | A document's nonce |
| Cache rule | Whether a reader can see the caller or the request's credentials, and whether the answer type can be shared or tagged; the fixed line where neither | A cookie set, a `NoStore` or submit-key mark, and the tag and `304` where the answer type tags |
| Compression | The `Vary` line; whether the answer type can ever be coded | `Accept-Encoding`, where it can |
| Allowed origins | Whether the API names an origin | `Origin` and the preflight, where it does |

The order is not an app's to change. A stack is a subset of these layers in that one order, so
no route runs an order that no other route runs, which is what
[design Choice 28](../design.md#choice-fixed-stages) refused in presets and flags ("each another
path to read and test"): the paths to test are each layer present and absent, not every
permutation. A line resolved at startup is written from the scope's encoded block only where
nothing after the layer can read or change the answer's `HeaderMap` (no middleware in the scope
and no layer around the app, as the planned JSON read decides today); elsewhere it is inserted
into the map as now.

## Naming a stack

A route keeps every stage unless it names the ones it goes without, where it is declared:
`#[route("/api/figure", get = figure, without(security_headers, cache_rule))]`. There are seven
words: `deadline`, `middleware`, `error_pages`, `security_headers`, `cache_rule`, `compression`
and `allowed_origins`. `unstaged` stays: it is all seven, on a route that answers reads only.

1. The route says what it goes without, not what it keeps, so a word forgotten keeps a
   protection.
2. Only the route says it, so a route's stack is read in one place and no route has to take
   back what its module gave away.
3. Settings stay where [design Rule 7](../design.md#rule-app-and-areas) puts them, on `App`,
   `Area` and `Api`: a route names stages, never a setting.
4. `App::new(routes)` is every layer with the app's settings, built through the constructors a
   router without `App` is given. A test holds the two equal: an API's module answers byte for
   byte the same mounted in an `App` and served alone with the same stack and `Policy`.

## What the type system holds

Each guarantee is a bound the route macro's constructors carry, as `unstaged`'s are today
(`answer::Unstaged` over `Signature::Args`, and constructors that exist for `get` alone), or
the macro's own error, and each has `compile_fail` doctests beside it
([design Rule 8](../design.md#rule-compile-errors)).

The bounds are allow lists, as `answer::Unstaged` is, never lists of what to refuse: a word
has a sealed marker trait (`stage::WithoutDeadline`, `stage::WithoutCacheRule`,
`stage::WithoutSecurityHeaders`, `stage::WithoutErrorPages`) that Corten implements for the
readers a route without that stage may take, and a route that names the word requires it of
every argument. A reader with no row below, an app's own extractor and a reader Corten adds
later are on no list, so a route that takes one keeps all four stages. One trait a word lets
its `#[diagnostic::on_unimplemented]` message name the reader, the word and the fix.
`compression`, `middleware` and `allowed_origins` bound no reader.

Every reader Corten implements (`FromRequest` and `FromRequestParts` at `c6d973c068`), and the
stages a route that takes it keeps:

| Reader | Keeps | Why |
|---|---|---|
| `Params<R>`, `State<T>`, `Method`, `Uri`, `Version` | Nothing | The route, the app's state and the request line: the four `unstaged` takes today, and `Version` |
| `Signal` | `deadline` | The stage makes it |
| `Bytes`, `String`, `Body`, `Json<T>`, `Violations` | `deadline` | It owns the body limit and the deadline while a body arrives ([design Choice 30](../design.md#choice-deadline-body)) |
| `Form<T>`, `Upload<T>` | `deadline`, `cache_rule` | A body, and a form is one visitor's |
| `HeaderMap` | `cache_rule` | It holds the cookie and `Authorization` lines; with the rule gone nothing marks the answer personal |
| `Request` | `deadline`, `cache_rule` | Both of the above |
| `Caller<T>` | `cache_rule`; outside an API, `error_pages` | Who is asking; a sign-in is answered in the request's mode |
| `ConnectionInfo<T>` | `cache_rule` | It marks the answer personal |
| `ClientIp`, `ClientZone` | `deadline`, `cache_rule` | The scope's proxies and settings ride on the signal the stage makes; the address or the zone cookie is one visitor's |
| `Nonce` | `deadline`, `security_headers`, `cache_rule` | The stage that makes the signal makes the nonce's slot, the header carries it, and an answer with a nonce is one visitor's |
| `Req` | `deadline`, `error_pages`, `security_headers`, `cache_rule`, and an `App` | A page's context: its notice cookie, nonce, layout and error page |
| `Upgrade`, `LiveSince`, `feed::Since` | Every stage | A protocol switch is held to what a write is, with the scope's origins; a live stream or a feed needs the signal and is one client's |
| `Option<T>`, `Result<T, T::Rejection>` | What `T` keeps | |
| An app's own extractor | `deadline`, `error_pages`, `security_headers`, `cache_rule` | It is given the request's parts, or the whole request |

The guarantees:

1. A write meets the same-origin check. It is the floor's and has no word, so nothing has to
   be bounded. `unstaged` stays reads only (today's doctests).
2. A body is read under a deadline and a limit: the `deadline` rows above. Until step 5 a
   route that names any word takes no body reader at all.
3. A reader's context comes from the stage that makes it: the `Signal`, `Nonce`, `Req`,
   `ClientIp` and `ClientZone` rows. Where types cannot reach (a `Router` driven by another
   server or a test that skips its stages), the reader answers `500` and logs the stage that
   was missing, as `ClientIp` does for a missing peer address. Today `Signal` falls back to a
   signal nothing cancels, `Req` to a shared default, `Nonce` to a fresh nonce no header
   carries, a body reader to the 2 MiB default limit where its scope set a smaller one,
   `ClientIp` to no trusted proxies and `Upgrade` to an app that is not HTTPS only.
4. A reader of credentials keeps the cache rule: the `cache_rule` rows. A document, `Req` and
   `Nonce` keep it too, so no page goes out with its nonce and no `Cache-Control`.
5. A stack that keeps `middleware` keeps `deadline` and `cache_rule`. A middleware is given
   the whole `Request`, so it can read a body or a cookie the bounds on the handler's readers
   never see; `without(deadline)` or `without(cache_rule)` on a route that does not also say
   `without(middleware)` is the macro's error.
6. A document keeps its stages. A page or a patch is made only through `Req`, whose row keeps
   `security_headers`, `error_pages`, `cache_rule` and `deadline`, and the answer type itself
   (`HtmlResponse`, a page's and a patch's) carries the same bound, so a constructor added
   later cannot open it. Any other answer is the floor's: sent as made, sandboxed and not sniffed.
   `Public<A>` writes its own `Cache-Control` and is allowed without the cache rule, as on
   `unstaged` today, where the floor's item 5 still makes it private.
7. The floor has no word. `without(host)`, `without(same_origin)` or any word not in the list
   is the macro's error naming the seven; `Router::of` takes the `Policy` that names the hosts
   and there is no constructor without one.
8. A route that names any word is held to the limits an `unstaged` route has at startup
   ([design Limit 12](../design.md#limit-fixed-stages)): it is declared in the module of the
   innermost area or API whose prefix holds it, its parameter or catch-all cannot reach
   another area's or API's prefix, its path is routed by no other module and does not meet
   Corten's own. Otherwise `/{slug}` in the app's routes with `without(middleware)` would
   answer `/shop` and skip that area's steps.
9. A router without `App` serves only what needs no app. A routes module that says
   `standalone` (an API's: a page needs the app's nonce, error pages, runtime and assets) has
   every handler checked against a stack with no app in it, and `Router::of(policy)` takes
   only such a module (`.api(prices::api)`, the function `App::api` takes, with the same `Api`
   settings). `Caller<T>` is allowed there: an API that authenticates by token needs it, and
   `Identify` reads the state, not the app. `Req`, `Nonce` and a document are not. An `App`
   mounts a `standalone` module as any other. A router served alone has none of the app's own
   paths (`/health`, `/corten`).

Doctests: one for each constructor a bound refuses (each of `post`, `put`, `patch`, `delete`,
`trace` and `any` on `unstaged`, and on a named stack until step 5), one for each reader in
the table against each word its row keeps, one for each rule between words (guarantees 5 and
7), and one for each of guarantee 9's refusals. A test lists the crate's `FromRequest` and
`FromRequestParts` impls against the table's rows, so a reader added without a row fails
`cargo test`.

## Typed or boxed

A route answers through one boxed future for its stages around one boxed future for its
handler ([design Choice 28](../design.md#choice-fixed-stages)). Two prototypes on `c6d973c068`,
kept under the tag `evidence/router-layers`, changed only how an `unstaged` route's lane is put
together. The request-cost kit counted them on one kept connection and one serving thread: the
median of three counts of 1,000 requests, two rounds agreeing within one instruction, the three
builds' answers byte-identical (measured). The kit's routes are an API's.

| Build | `unstaged` | `pipeline` | `unstaged`, depth 16 | `pipeline`, depth 16 | Staged `get`, untouched | Allocations (`unstaged`, `pipeline`) | Stripped probe, bytes |
|---|---|---|---|---|---|---|---|
| `c6d973c068`: the lane's one boxed future around the handler's boxed future | 10,545 | 9,204 | 8,138 | 6,796 | 15,577 | 10, 8 | 5,353,024 |
| `bafacfe50b`: three boxed layers chosen at startup in place of the lane's one (the panic catch, the header pass, the API's failure JSON) | 10,956 | 9,619 | 8,550 | 7,212 | 15,576 | 12, 10 | 5,362,976 |
| `bbde601cff`: the lane's future holds the handler's concrete future, in one box | 10,582 | 9,084 | 8,175 | 6,674 | 15,593 | 9, 7 | 5,471,024 |

Three boxes where there was one cost 411 to 416 instructions and two allocations a request:
about 207 instructions and one allocation for each box added. Nine layers chained that way in
place of today's one stage future would be eight boxes more, about 1,650 instructions and eight
allocations on a route that keeps them all (estimated from the two). Holding the handler's
future inline takes one allocation off and does not pay evenly: 120 to 122 fewer instructions
for a handler that answers a `&'static str`; 37 more for one that reads `Params` and answers a
`String`, and 16 more on the staged route the change does not touch, both inside
[design Choice 76](../design.md#choice-counted-or-measured)'s budget and of a size that where
code is placed can move; and 118,000 bytes (2.2%) on the probe, where the prototype
instantiates the lane for every handler. That agrees with what
[design Choice 28](../design.md#choice-fixed-stages) records of generic combinators. The typed
stack prototyped for the issue above
([its report](https://github.com/corten-run/corten/issues/3030#issuecomment-7574264377))
took a JSON read from 17,465 to 10,879 instructions and from 14 to 10 allocations (measured on
a prototype not on `main`), at 387,192 bytes for one route. Its profile's largest groups were
shared header and extension maps (1,736), policy and security (1,481) and the stage and
handler futures (733); the report calls them not separable, so they show where the path got
shorter, not how much each change saved. So:

1. Layers are never boxed one by one. The stack is one value with a slot a layer, resolved at
   startup, and the request runs one future over it whose steps are shared functions that are
   not generic over the handler, as the stage future and the lane are now.
2. A stack is typed over its handler's future one shape at a time, where a counted reading
   shows every kit case that takes the shape lower by more than
   [design Choice 76](../design.md#choice-counted-or-measured)'s budget and no other case over
   it, with the binary's size and the build's time recorded beside it, and a cycle reading
   before any claim of speed. The planned JSON read is the one such shape on `main`: 11,763
   instructions in place of 17,119 and 9 allocations in place of 14 (measured, in
   [design Choice 28](../design.md#choice-fixed-stages)), and 11.1% fewer cycles a request on
   its `core` workload
   ([#3049 Bind planned JSON reads at startup in App](https://github.com/corten-run/corten/pull/3049)).
   By the table the `unstaged` lane does not qualify, and stays as it is.
3. A stack with middleware, error pages or a document stays one boxed stage future: its steps
   are the app's own types, and a failure's future is boxed apart so no answer pays for it.

## The HttpArena entry

Its routes are an API's. Each would name what it goes without; every route keeps the floor,
and so the same-origin check on its writes:

| Route | Goes without | Keeps beyond the floor | Lines beyond the status line, `content-type`, `content-length` and `date` |
|---|---|---|---|
| `GET /pipeline` | `unstaged` | Nothing | `nosniff`, `sandbox` |
| `GET` and `POST /baseline11`, the body a `String` | `security_headers`, `cache_rule`, `compression`, `middleware` | Deadline and body limit | `nosniff`, `sandbox` |
| `GET /delay/{ms}` | `security_headers`, `cache_rule`, `compression`, `middleware` | Deadline: its handler waits | `nosniff`, `sandbox` |
| `GET /json/{count}` | `security_headers`, `cache_rule`, `middleware` | Deadline; compression, which the compressed profile asks for | `nosniff`, `sandbox`, `vary: accept-encoding`, and `content-encoding` when coded |
| `POST /echo`, the body `Bytes` | `security_headers`, `cache_rule`, `compression`, `middleware` | Deadline and body limit | `nosniff`, `sandbox` |
| `GET`, `POST` and `OPTIONS /spec` | `security_headers`, `cache_rule`, `compression`, `middleware` | Deadline and body limit | `nosniff`, `sandbox`, and `allow` on `OPTIONS` |
| `GET` and `POST /spec/headers`, which reads `HeaderMap` | `security_headers`, `compression` | Deadline; the cache rule (guarantee 4) | `nosniff`, `sandbox`, `cache-control: private, no-cache` |

HttpArena's validation reads `Content-Type` on the text and JSON routes, `Content-Encoding` on
the compressed profile, `Allow` on `OPTIONS /spec` and the echoed headers, and no other line
(`http-arena/HttpArena@dad3e5792d`). The baseline answer is 391 bytes at `628589f586`
(measured) and would be 185 (estimated from that answer's measured lines: its
`Content-Security-Policy` 69, `Referrer-Policy` 50, `X-Frame-Options` 23,
`Cross-Origin-Opener-Policy` 41, `Cache-Control` 34 and `Vary` 23 gone, `sandbox` 34 added),
against 103 for the same answer from ntex 4.12.1 (measured). If
[#3089 Send no redundant browser headers on API answers](https://github.com/corten-run/corten/pull/3089)
merges first, the default answer is 318 and the composition still 185. Of the 82 over ntex, 67
are the floor's two lines and 15 are `; charset=utf-8`. The target was what HttpArena checks
and nothing more, and the floor's lines are more: the maintainer decided they stay ("Do what
keeps it standard", 2026-12-11), since Corten cannot see from a route whether a browser reaches
it and an answer a browser sniffs or runs is what the floor is for.

Whether the composition is HttpArena's Standard is HttpArena's to say, and has not been asked.
Its rule (`http-arena/HttpArena@dad3e5792d`): "Non-default configuration is allowed only if the
framework's official production deployment guide recommends it", and not allowed are
"Undocumented flags found by reading framework source code", "Experimental or unstable options
that trade safety for speed" and "Settings that disable buffering, validation, or error
handling". Corten's reading, which step 7 puts to HttpArena before the entry moves:

1. The guide can recommend the composition honestly for one case: an API whose callers are
   services, behind a gateway that owns what a browser is told. There a route goes without
   `security_headers` (a page's policy, framing and referrer lines protect a document, and the
   floor's two remain), without `cache_rule` where neither its handler nor a middleware reads
   a caller, credentials or headers (guarantees 4 and 5), and without `compression` where the
   answers are small or the gateway codes them. The guide does not recommend it for a route a
   browser calls.
2. The words are documented route attributes, not flags, and stable once they ship. They are
   not on by default, and they do take protections off a route, so whether they "trade safety
   for speed" in the rule's sense is the open question: Corten's answer is that what they take
   off protects a browser's page and the gateway sends it, and HttpArena may read it
   otherwise.
3. Nothing that validates or handles errors goes: the host check, the same-origin check on
   writes, the body limit and the handling of a panic or a failure stay on every route, and
   the deadline on every route but `/pipeline`, which says `unstaged` and waits on nothing.
4. The benchmark calls the entry directly, with no gateway in front, so the entry would run
   the composition outside the case the guide recommends it for. That is the weakest point of
   the claim and is said to HttpArena as it is.

If HttpArena reads it otherwise, the entry keeps the default stages, as it does today, and
`/pipeline` its `unstaged`. Until the guide's section exists and HttpArena has answered, the
entry is not moved.

## The order it is built in

Smallest first, each pull request reviewable and readable alone.

1. Missing context fails with its reason (guarantee 3's runtime half): `Signal`, `Req` and
   `Nonce` where no stage made their context; a body reader with no signal to carry its
   scope's limit, in place of the 2 MiB default; `ClientIp` where the scope's proxies cannot
   be read; `Upgrade` where the scope's origins and HTTPS setting cannot. Each answers `500`
   and logs the missing stage. [Values](../../README.md#values) 4: what the compiler cannot
   see fails where it is seen.
   Tests: each reader through a `Router` driven without its stages; the existing suites.
   Reading: counted. Estimated cost: none to about 10 instructions on `get` (the lookups
   exist; a default becomes a branch), none on `unstaged`, whose handlers cannot take these
   readers. Benefit: closes what took the bare router out of the standalone `Server`'s pull
   request, and step 6 needs it. It changes what a test that calls a handler outside an app
   sees, so it carries a changelog note.
2. The startup halves, one a pull request, inside `App`, no word and no stage omitted:
   1. The planned read for text and byte answers: the security and cache lines written from
      the scope's encoded block to the wire for a request that carries only `Host`, as the
      planned JSON read does. This is not the "compiled API header maps" variant the issue
      measured at 14 instructions more on `GET` and 48 more at depth 16
      ([its report](https://github.com/corten-run/corten/issues/3030#issuecomment-7571936079)):
      that one cloned a compiled `HeaderMap` for every answer and then grew it to insert
      `Vary`; this one makes no map on the planned path and leaves every other request on
      today's ordered lines.
   2. No `Signal` made where no reader takes one and the answer cannot stream.
   3. A write's plan for buffered readers.
   4. Compression decided at startup for an answer type that can never be coded (an empty
      answer, a redirect, a `Media` of a coded type). This is not the "deferred API
      negotiation" variant the same report measured at 61 to 65 instructions more: that one
      still read the offer for every answer, only later; this one reads none for such a
      route and leaves every other route negotiating where it does. It covers none of the
      HttpArena routes, whose `String` and JSON bodies can be coded, so no benefit is
      estimated for them; it lands only if a kit case shows one.

   Values 1 and 6: the default path gets cheaper with no new concept. Tests: the planned and
   the ordinary path held equal for each answer class, as the JSON read's parity test does,
   and the security, cache and cancellation suites. Reading: counted for no regression, with
   answers byte-identical; cycles for a claim of speed. Estimated benefit of item 1: the
   kit's staged `get` costs 5,032 instructions and two allocations more than `unstaged` at
   `c6d973c068` (measured), an upper bound for a text read since the staged handler also takes
   a body; the JSON read took 5,356 of its 17,119 (measured). Cost: a planned path for each
   answer class, kept equal by its test, and binary size (0.83% for the JSON read, measured in
   its pull request).
3. One stack value. `App` builds each route's plan as one value with a slot a layer;
   `unstaged`'s lane is that value with every slot empty and the planned JSON read one shape
   of it. No surface. Values 6: the default is built from the pieces. Tests: every kit case's
   answer byte-identical; `router::tests::staged_page_future_sizes`. Reading: counted, every
   case inside the budget (0.5%: about 53 instructions on `unstaged` and 78 on `get` as
   counted at `c6d973c068`), allocations and idle live bytes unchanged. Benefit: none a
   request; steps 4 to 6 become one path, not three. If the lane goes over its budget it
   stays its own function over the same steps.
4. `without(...)` on a read that takes no body, with guarantees 2 to 8, their doctests and
   the table's test. This is the pull request that rewrites
   [design Choice 28](../design.md#choice-fixed-stages) and
   [design Limit 12](../design.md#limit-fixed-stages). A word is part of it only if, measured
   after step 2, a route that names the word costs fewer cycles a request under load than the
   same route keeping it, by more than the spread of alternated rounds: that is
   [design Choice 28](../design.md#choice-fixed-stages)'s condition for a flag, and the
   surface waits for it, not only the guide. Bytes on the wire count through that reading and
   not on their own: a word is not added for bytes alone. Values 4, 5 and 7: one spelling, the
   default unchanged, each mistake a compile error. Tests: each word alone and all together
   against the full stack's answer less that layer's lines; the doctests; a smoke check in
   `examples/card-market`. Reading: measured for each word (above); counted for routes that
   name nothing, which must not move. Estimated benefit after step 2: what a request alone
   decides, and bytes, 206 of the baseline answer's 391 (estimated; 133 of 318 if the header
   change linked above merges first).
5. Writes and bodies on a named stack: a body reader on a stack that keeps `deadline`
   (guarantee 2), and the write constructors on a named stack. `unstaged` still answers reads
   only. Tests: the doctests; a cross-site write refused on a route without security headers;
   the body limit and the deadline while a body arrives on a named stack. Reading: counted
   (`post` unchanged, a kit case for a named write).
6. A router without `App`: `Router::of(policy)` and `standalone`, with guarantees 7 and 9
   and the floor's `Strict-Transport-Security`, on the standalone `Server` once its pull
   request merges; protocol handoff stays with
   [#3048 Design protocol handoff for standalone Server](https://github.com/corten-run/corten/issues/3048).
   Values 6. Tests: the HTTP/1 differential suite through the router on `Server`; the floor
   (421, 400, a cross-site write, a panic, its lines); byte equality with the same module in
   an `App`; the doctests. Reading: counted: a route served alone costs no more than the same
   stack in an `App`, within the budget.
7. The guide's section for an API behind a gateway (`docs/guide/app.md`,
   `docs/guide/deploy.md`), HttpArena asked whether the composition is Standard, and the entry
   moved to it only if it is. Tests: HttpArena's validation and the entry's captured answers.
   Reading: measured, server CPU a request on each profile against the entry as it was, with
   the bytes on the wire recorded.
8. A typed stack for a shape that earns it (rule 2 of [Typed or boxed](#typed-or-boxed)), a
   shape a pull request.

## Not chosen

1. A list of the stages a route keeps (`stages(host, deadline)`): a stage forgotten is a
   protection missing.
2. Stages as tower layers, or any chain of boxed layers: no stage is a tower service
   ([design Choice 25](../design.md#choice-axum-router)), and each box added measured about 207
   instructions and an allocation.
3. An order a route or an app chooses.
4. `without` on a routes module, an area or the app, which would have a route's stack read in
   two places.
5. A word for the floor, the same-origin check included, or a router that serves without a
   host policy.
6. A setting on a route.
7. A second builder for the router served alone: it takes the `Policy` and the `Api` an app
   takes.
8. Every route's stack typed over its handler: measured uneven above, and paid in the binary
   by every handler.
9. Lists of the readers a word refuses: a reader nobody listed would then be allowed.

The page layer behind a feature, the last step of the issue above, is not part of this design.

## What it stands on

In the kinds [design.md's Choices](../design.md#choices) use, the one most likely to move first:

1. Measured: the three builds above, instructions and allocations counted on one build host
   with no cycle reading, so they rank shapes and do not claim speed.
2. Measured, of a prototype not on `main`: the typed stack's 17,465 to 10,879 instructions and
   its profile's groups
   ([its report](https://github.com/corten-run/corten/issues/3030#issuecomment-7574264377)),
   and the two step-2 variants that cost more than they saved
   ([their report](https://github.com/corten-run/corten/issues/3030#issuecomment-7571936079)).
3. Measured: the planned JSON read's instructions in
   [design Choice 28](../design.md#choice-fixed-stages) and its cycles in its pull request,
   linked above.
4. Platform: a browser sends `Sec-Fetch-Site`, or `Origin`, on a cross-site write, as
   `Policy::same_origin` documents (read there, not probed for this page); HttpArena validates
   the lines named above and defines Standard as quoted.
5. Reasoned: a stack that is a subset in one order adds a present and an absent case a layer,
   not an order; a word that takes away keeps a protection when it is forgotten; an allow list
   refuses what nobody classified.
6. Bet: a client that is not a browser sends neither `Sec-Fetch-Site` nor `Origin` and
   authenticates with a token, not an ambient cookie, so the floor's check costs it nothing;
   the apps that want part of the stages are APIs called by services, behind a gateway; such
   an API needs `Caller<T>` and not the app's health paths.
7. Value: Values 6 (higher-level features built from the pieces an app can use directly);
   Values 7 (the default stays production-ready); Values 4 (each combination the defaults
   prevent fails to compile); and correctness and security before speed, which keeps the
   floor.

## Revisit when

1. A step's reading goes against it. The step is then not landed and this page says so: a
   word in step 4 saves no cycles beyond the spread of alternated rounds after step 2 (the
   word is not added); step 3 puts the `unstaged` lane or the staged `get` over
   [design Choice 76](../design.md#choice-counted-or-measured)'s budget.
2. An app needs a stage order this one cannot give.
3. An API served alone needs the app's health paths, or a page.
4. HttpArena says the composition is not Standard (the entry keeps the default stages), or
   changes what Standard allows or what its validation reads.
5. A counted reading shows a stack shape other than the JSON read that pays typed.
6. A reader or an answer type is added: its row, or its place on no list, is decided with it.

## Last checked

1. 2026-12-11, the three request-cost builds: `c6d973c068`, `bbde601cff` and `bafacfe50b`
   (the last two under `evidence/router-layers`), the kit's `unstaged`, `pipeline` and `get`
   cases at depth 1 and the first two at depth 16, three counts of 1,000 requests in each of
   two rounds, allocations once, answers compared with `Date` masked.
2. 2026-12-11, the baseline answer's lines, captured at `628589f586`.
3. 2026-12-10, the typed stack and the step-2 variants, as their reports on the issue give
   them; they ran on prototype commits that no branch or tag keeps, so they were read, not
   repeated.
4. 2026-12-11, the planned JSON read's instructions as
   [design Choice 28](../design.md#choice-fixed-stages) records them (`29c84c5a16` against
   `ba8aeb9643`), and its cycle readings as its pull request records them; read, not repeated.
5. 2026-12-11, the readers, their fallbacks, the lane, its submit-key rule, the startup
   refusals for an `unstaged` route and `Policy::same_origin`, read at `c6d973c068`. No
   browser was probed for this page.
6. 2026-12-11, HttpArena's `scripts/validate.sh`, its Standard rules and its request files,
   read at `http-arena/HttpArena@dad3e5792d`.
