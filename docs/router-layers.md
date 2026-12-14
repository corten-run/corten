# Router layers: a route's stages as layers, and a router served without `App`

[Back to the README](../README.md)

Missing stage context fails with its reason, fixed text reads can use a startup plan, an
`unstaged` answer carries `Strict-Transport-Security` under `hsts`, and `App` builds each
route's stack as one value ([Choice 28](design.md#choice-fixed-stages)). The remaining steps
are still designs.
[docs/design.md](design.md) records what Corten does, and has no Choice that is decided and
not built, so this design is kept here until it is: each step [below](#the-order-it-is-built-in)
lands on its own reading, moves the
text it makes true into a Choice in the house form (and rewrites
[design Choice 28](design.md#choice-fixed-stages) and
[design Limit 12](design.md#limit-fixed-stages) where it changes them). The page is removed
when its last step lands or the design is abandoned; until then its
[Revisit when](#revisit-when) binds a change as a Choice's does
([Review](../CONTRIBUTING.md#review)), and a route takes every stage or, with `unstaged`, none.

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
7. `Strict-Transport-Security` wherever the `Policy` says `hsts`, in an `App` or on a router
   served alone, on the floor's own refusals as on a handler's answer, as the staged path
   sends it. This one was new for `unstaged`: step 2 added it, so its answers in such an app,
   and the refusals its lane makes, carry it too.

Items 1 and 3 to 7 are what an `unstaged` route keeps today; it answers reads only, so item 2
never runs for it. A router without `App` keeps the floor too. The `Server` proposed in
[#3046 Serve a tower service on Corten's HTTP/1 connection without an App](https://github.com/corten-run/corten/pull/3046)
(open as this is written) would check framing, the target and the authority's syntax and
nothing of policy, so a router that dropped the host check there would answer to a rebound
name; that pull request took its bare router out for this reason.

An answer Corten itself makes on a route that names words (the host refusal, a cross-site
write's refusal, a panic's `500`, a `404` or `405` at its path, a deadline's answer) carries
its scope's full security and cache lines, whatever the route names: it is rare, and it is
Corten's answer, not the handler's. An `unstaged` route's stay as they are today, each its
own: the host refusal with the floor's lines and `private`, and a wrong method or a missing
suffix plain ([design Limit 12](design.md#limit-fixed-stages)); a panic's `500` plain, with
the floor's lines, no `Cache-Control` and the mark that keeps a relay from sharing it
(`route::laned`).

One more thing is no layer's and no word removes it. In an app that keeps answers, a write is
counted against what is kept at its path, when it is answered and when it is dropped before
that. The count sits inside the floor's two checks and around the other seven layers: a
write the host check or the same-origin check refuses is not counted, and every other write
on a named stack drops the kept page at its path as a write on any route does.

A stage Corten adds later applies to every stack, `unstaged` included, unless the change that
adds it also names a word for it: a new protection is on by default.

## Layers

Each stage of [design Choice 28](design.md#choice-fixed-stages)'s order is a layer with two
halves: what it resolves once at startup from the route's declaration (its methods, its
handler's argument and answer types, its scope's settings), and what is left for a request.

| Layer | Resolved at startup | Left for a request |
|---|---|---|
| Host check (the floor) | The names the server answers to | The `Host` line or the target's authority |
| Same-origin check (the floor) | Nothing to run for a method that changes no state | `Sec-Fetch-Site`, then `Origin`, on a write |
| Deadline and signal | The scope's deadline and body limit; whether a reader takes the body or a `Signal`, or the answer can stream | The connection's timer once the handler is pending ([design Choice 77](design.md#choice-deadline-timer)); a `Signal` only where one is read or the answer streams |
| Middleware | Whether the app's tuple and that of every area and API around the route are all empty | The steps |
| Error pages | The scope's page or JSON shape | A failure, when there is one |
| Security headers | The scope's lines as one encoded block for each class of answer | A document's nonce |
| Cache rule | Whether a reader can see the caller or the request's credentials, and whether the answer type can be shared or tagged; the fixed line where neither | A cookie set, a `NoStore` or submit-key mark, and the tag and `304` where the answer type tags |
| Compression | The `Vary` line; whether the answer type can ever be coded | `Accept-Encoding`, where it can |
| Allowed origins | Whether the API names an origin | `Origin` and the preflight, where it does |

The order is not an app's to change. A stack is a subset of these layers in that one order, so
no route runs an order that no other route runs, which is what
[design Choice 28](design.md#choice-fixed-stages) refused in presets and flags ("each another
path to read and test"): the paths to test are each layer present and absent, not every
permutation. A line resolved at startup is written from the scope's encoded block only where
nothing after the layer can read or change the answer's `HeaderMap` (no middleware in the scope
and no layer around the app, as the planned native reads decide today); elsewhere it is inserted
into the map as now.

## Naming a stack

A route keeps every stage unless it names the ones it goes without, where it is declared:
`#[route("/api/figure", get = figure, without(security_headers, cache_rule))]`. There are at
most seven words: `deadline`, `middleware`, `error_pages`, `security_headers`, `cache_rule`,
`compression` and `allowed_origins`. Each is added only if it passes its gate (step 5), so
there may be fewer, and a stage with no word is one every named stack keeps.

1. The route says what it goes without, not what it keeps, so a word forgotten keeps a
   protection.
2. Only the route says it, so a route's stack is read in one place and no route has to take
   back what its module gave away.
3. `error_pages` is a word outside an API only. Under an API the stage is the API's JSON for
   a failure, which is the floor's, so the word would take nothing off and the macro refuses
   it in an API's module, as it refuses a word for anything else of the floor.
4. `unstaged` stays, with the meaning it has, and is defined by stages, not by words: the
   stack that keeps no stage, on a route that answers reads only. A `without(...)` that would
   leave no stage is the macro's error telling the author to write `unstaged`, so the empty
   stack has one spelling. While any stage of the scope has no word, no `without` can leave
   none, and nothing is refused: if an API's words turn out to be `security_headers`,
   `cache_rule` and `compression` alone, a route that names all three still keeps the
   deadline, the middleware and the allowed origins, takes a body and answers writes.
5. Settings stay where [design Rule 7](design.md#rule-app-and-areas) puts them, on `App`,
   `Area` and `Api`: a route names stages, never a setting.
6. `App::new(routes)` is every layer with the app's settings, built through the constructors a
   router without `App` is given. A test holds the two equal: an API's module answers byte for
   byte the same mounted in an `App` and served alone with the same stack and `Policy`,
   `Strict-Transport-Security` included, since the floor sends it in both.

## What the type system holds

Each guarantee is a bound the route macro's constructors carry, as `unstaged`'s are today
(`answer::Unstaged` over `Signature::Args`, and constructors that exist for `get` alone), a
`const` assertion, the macro's own error or, where none of those can see it, a refusal at
startup. Each that the compiler holds has `compile_fail` doctests beside it
([design Rule 8](design.md#rule-compile-errors)).

### Readers

The bounds are allow lists, as `answer::Unstaged` is, never lists of what to refuse. A word
has a marker trait (`stage::WithoutDeadline`, `stage::WithoutCacheRule`,
`stage::WithoutSecurityHeaders`, `stage::WithoutErrorPages`) that Corten implements for the
readers a route without that stage may take, and a route that names the word requires it of
every argument. A reader Corten adds later is on no list until its row is decided. The traits
are public, as `answer::Unstaged` is, with the same documented obligation: an app implements
one for an extractor of its own that reads nothing the stage protects (no body for
`WithoutDeadline`; no caller, cookie, credential or header for `WithoutCacheRule`; no nonce
for `WithoutSecurityHeaders`; nothing an error page answers for `WithoutErrorPages`), and an
extractor it implements none for keeps all four stages. `answer::Unstaged` itself is not
changed, so an `unstaged` route keeps taking the app's extractors that implement it. One trait
a word lets its `#[diagnostic::on_unimplemented]` message name the reader, the word and the
fix. `compression`, `middleware` and `allowed_origins` bound no reader.

A router served alone has a list of its own, `stage::Standalone`, an allow list as well: the
table's third column. An app implements it for an extractor of its own that needs nothing an
`App` makes.

Every reader Corten implements (`FromRequest`, `FromRequestParts` and
`OptionalFromRequestParts` at `c6d973c068`), the stages a route that takes it keeps, and
whether a `standalone` module may take it. "All four" is the most a reader can keep, since
only four words bound a reader; in an API, where `error_pages` is no word, it is the other
three:

| Reader | Keeps | Served alone | Why |
|---|---|---|---|
| `Params<R>`, `State<T>`, `Method`, `Uri`, `Version` | Nothing | Yes | The route, the app's state and the request line: the four `unstaged` takes today, and `Version` |
| `Signal` | `deadline` | Yes | The stage makes it |
| `Bytes`, `String`, `Body`, `Json<T>` | `deadline` | Yes | It owns the body limit and the deadline while a body arrives ([design Choice 30](design.md#choice-deadline-body)) |
| `Form<T>`, `Upload<T>` | `deadline`, `cache_rule` | Yes | A body, and a form is one visitor's |
| `Violations` | `deadline` | No | A body; the reports are a page's policy's |
| `HeaderMap` | `cache_rule` | Yes | It holds the cookie and `Authorization` lines; with the rule gone nothing marks the answer personal |
| `Request` | `deadline`, `error_pages`, `security_headers`, `cache_rule` | Yes | The whole request: its body, its headers and every extension a stage put there |
| `Caller<T>` | `cache_rule`; outside an API also `error_pages`, and with it (guarantee 6) `deadline` and `security_headers` | Yes | Who is asking. Outside an API a sign-in is answered by the error page |
| `ConnectionInfo<T>` | `cache_rule` | No, until step 7 decides it | It marks the answer personal. The value is put there by `serve_wrapped_with`, which takes an `App` today; served alone it waits for step 7, a candidate yes once the standalone `Server` can carry a connection's value |
| `ClientIp` | `deadline`, `cache_rule` | No, until step 7 decides it | The scope's proxies ride on the signal the stage makes, and the address is one visitor's. Served alone it waits for step 7 to give the router the peer and its `Policy`'s proxies |
| `ClientZone` (optional only) | `deadline`, `cache_rule` | No | `App::client_zone`, and the zone cookie is one visitor's |
| `Nonce` | `deadline`, `security_headers`, `cache_rule` | No | The stage that makes the signal makes the nonce's slot, the header carries it, and an answer with a nonce is one visitor's |
| `Req` | `deadline`, `error_pages`, `security_headers`, `cache_rule` | No | A page's context: its notice cookie, nonce, layout and error page |
| `Upgrade` | `deadline`, `error_pages`, `security_headers`, `cache_rule` | No | A protocol switch is held to what a write is, with the scope's origins; the standalone `Server` refuses switches |
| `LiveSince`, `feed::Since` | `deadline`, `error_pages`, `security_headers`, `cache_rule` | No | A live stream or a feed needs the signal and the app's shutdown, and is one client's |
| `Option<T>`, `Result<T, T::Rejection>` | What `T` keeps | As `T` | |
| An app's own extractor | All four, unless the app implements a word's trait for it | No, unless the app implements `stage::Standalone` for it | It is given the request's parts, or the whole request |

A test lists the crate's `FromRequest`, `FromRequestParts` and `OptionalFromRequestParts`
impls against the table's rows, so a reader added without a row fails `cargo test`.

### Answers

A reader bound cannot see what an answer is, and an app writes answer types of its own
(`Answer` is public, and a type that wraps a page says `const PAGE: bool = true`). So what an
answer keeps is a `const` on `Answer`, forwarded by the types that wrap another (`Public<A>`,
`NoStore<A>`, `Result<A, Error>`, `Result<A, JsonError>`, `PageOr<A>`, and an app's wrapper
as it forwards `PAGE` today),
and each route constructor asserts its stack against it in a `const` block. As for readers,
the four below are the most an answer keeps, and in an API, where `error_pages` is no word,
they are the other three:

| Answer | Keeps | Why |
|---|---|---|
| Text (`&'static str`, `String`), `StatusCode`, `Json<T>`, `JsonResult<T>`, `JsonResponse`, `Media`, `seo::File` | Nothing | The floor's: sent as made, sandboxed and not sniffed, as on `unstaged` today |
| `Public<A>`, `NoStore<A>`, `Result<A, Error>`, `Result<A, JsonError>` | What `A` keeps | `Public<A>` writes its own `Cache-Control` and is allowed without the cache rule, as on `unstaged` today, where the floor's item 5 still makes it private |
| `HtmlResponse` (a page, a patch, a screen), `PageOr<A>`, and any answer whose `PAGE` is true | `deadline`, `error_pages`, `security_headers`, `cache_rule` | A document: its policy and nonce, its error page, and it is one visitor's |
| `LiveResponse`, `FeedResponse<T>` | `deadline`, `error_pages`, `security_headers`, `cache_rule` | A stream ends with the signal, is one client's, and a live fragment is drawn into a page |
| `Relay` | `deadline`, `error_pages`, `security_headers`, `cache_rule` | Another app's answer, whose marks the cache rule and the security headers read |
| `upgrade::Switch` | `deadline`, `error_pages`, `security_headers`, `cache_rule` | A protocol switch, which only a route that took `Upgrade` can answer |
| `upgrade::SwitchOr<A>` | The same four, whatever `A` keeps | It may answer the switch, so it keeps what `Switch` does: `SwitchOr<Relay>` is held as `Relay` is |
| An app's own answer type | What it forwards; nothing if it wraps none of the above | Sent as made, as on `unstaged` today |

A `const` assertion in a generic constructor is evaluated only when the compiler generates the
code that mounts the route, so these fail `cargo build`, `cargo test` where something it
builds reaches the mount, and `corten check`, and not `cargo check`, clippy or rust-analyzer:
[design Limit 11](design.md#limit-caller-types)'s caveat, which the `patches` check already
has. Each one's `compile_fail` doctest mounts its route in `main`. The reader bounds are
trait bounds and fail `cargo check` too. A document is covered twice: it is made only through
`Req`, whose row keeps the same four stages. A test lists the crate's `Answer` impls against
this table's rows, as the readers' test does, so an answer type added without a row fails
`cargo test`.

### The guarantees

1. A write meets the same-origin check. It is the floor's and has no word, so nothing has to
   be bounded. `unstaged` stays reads only (today's doctests).
2. A body is read under a deadline and a limit: the `deadline` rows of the reader table.
   Until step 6 a route that names any word takes no body reader at all.
3. A reader's context comes from the stage that makes it: the `Signal`, `Nonce`, `Req`,
   `ClientIp` and `ClientZone` rows. Where types cannot reach (a `Router` driven by another
   server or a test that skips its stages), the reader answers `500` and logs the stage that
   was missing. This runtime part is built ([Choice 28](design.md#choice-fixed-stages)); the
   reader bounds for the layers and standalone router come in later steps.
4. A reader of credentials keeps the cache rule: the `cache_rule` rows. A document, `Req` and
   `Nonce` keep it too, so no page goes out with its nonce and no `Cache-Control`.
5. A middleware never runs without the deadline or the cache rule. A middleware is given the
   whole `Request`, so it can read a body or a cookie that no bound on the handler's readers
   sees, and whether a scope has one is the app's type, which a route's macro cannot see. So
   it is a refusal at startup: a route that says `without(deadline)` or `without(cache_rule)`
   and keeps `middleware` does not start where the app's middleware tuple, or that of any
   area or API around the route (each one that encloses it runs, not only the innermost), is
   not empty. The message names the route, the steps it would run without that stage (the
   tuples' type names) and the two fixes: keep the stage, or say
   `without(middleware)`, which means none of those steps runs for this route, whatever they
   do there: a rate limit, a request id, a sign-in check. In a scope with no middleware the
   route needs no third word, so naming `middleware` is never asked of a route it saves
   nothing.
6. Outside an API, a stack that keeps `error_pages` keeps `deadline`, `security_headers` and
   `cache_rule`: naming any of the three without `error_pages` is the macro's error. The
   app's error page is a document drawn for who is asking (it takes `Req` and may take
   `Option<Caller<T>>`), and it answers a `404`, a `405`, a deadline or a handler's `Err` on a
   route whose own readers and answer show none of that; with the cache rule or the security
   headers gone it would go out with the viewer's name and no `Cache-Control` or policy. This
   is also what holds the `Caller<T>` row outside an API: its refusal is that page. The rule
   is the scope's, not the reader's: the macro knows an API's module from `api =`, where the
   word does not exist and a failure is the floor's JSON, so `Caller<T>` needs no second
   trait.
7. A document keeps its stages: the `HtmlResponse` row of the answer table, and `Req`'s row.
   No word takes away a document's policy, which
   [design Choice 28](design.md#choice-fixed-stages) rules out.
8. The floor has no word. `without(host)`, `without(same_origin)`, a word not in the list, a
   word its scope does not have, or a list that leaves the route no stage, is the macro's
   error; the last says to write `unstaged`, and cannot happen while a stage of the scope has
   no word. `Router::of` takes the `Policy` that names the hosts and there is no constructor
   without one.
9. A route that names any word is held to the limits an `unstaged` route has at startup
   ([design Limit 12](design.md#limit-fixed-stages)): it is declared in the module of the
   innermost area or API whose prefix holds it, its parameter or catch-all cannot reach
   another area's or API's prefix, its path is routed by no other module and does not meet
   Corten's own. Otherwise `/{slug}` in the app's routes with `without(middleware)` would
   answer `/shop` and skip that area's steps.
10. A router without `App` serves only what needs no app, by an allow list: a routes module
    that says `standalone` (an API's: a page needs the app's nonce, error pages, runtime and
    assets) requires `stage::Standalone` of every handler's arguments, the table's third
    column, and an answer the answer table gives no app-made stage (not a document, a live
    stream, a feed, a relay or a switch). `Router::of(policy)` takes only such a module
    (`.api(prices::api)`, the function `App::api` takes, with the same `Api` settings).
    `Caller<T>` is on the list: an API that authenticates by token needs it, and `Identify`
    reads the state, not the app. An `App` mounts a `standalone` module as any other. A
    router served alone has none of the app's own paths (`/health`, `/corten`). An `Api` that
    sets no deadline or body limit takes the app's, and served alone there is no app to take
    them from, so `Router::of` starts from the defaults `App::new` has (30 seconds and
    2 MiB): no API served alone runs without a deadline it did not ask to remove.

Doctests: one for each constructor a bound refuses (each of `post`, `put`, `patch`, `delete`,
`trace` and `any` on `unstaged`, and on a named stack until step 6); one for each reader in
the table against each word its row keeps, and against `standalone` where its column says no;
one for each answer row against each word it keeps; one for each rule between words
(guarantees 6 and 8, each of the three words of guarantee 6 alone); and one for each of
guarantee 10's refusals. Guarantee 5 and guarantee 9 are startup refusals, each with a test
that the app does not start.

## Typed or boxed

A route answers through one boxed future for its stages around one boxed future for its
handler ([design Choice 28](design.md#choice-fixed-stages)). Two prototypes on `c6d973c068`,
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
[design Choice 76](design.md#choice-counted-or-measured)'s budget and of a size that where
code is placed can move; and 118,000 bytes (2.2%) on the probe, where the prototype
instantiates the lane for every handler. That agrees with what
[design Choice 28](design.md#choice-fixed-stages) records of generic combinators. The typed
stack prototyped for
[#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)
([its report](https://github.com/corten-run/corten/issues/3030#issuecomment-7574264377))
took a JSON read from 17,465 to 10,879 instructions and from 14 to 10 allocations (measured on
a prototype not on `main`), at 387,192 bytes for one route. Its profile's largest groups were
shared header and extension maps (1,736), policy and security (1,481) and the stage and
handler futures (733); the report calls them not separable, so they show where the path got
shorter, not how much each change saved. So:

1. Layers are never boxed one by one. The stack is one value with a slot a layer, resolved at
   startup and read only then (step 4): it chooses the one future the route's requests run,
   whose steps are shared functions that are not generic over the handler, as the stage
   future and the lane are now. A request reads that future's own fields and not the value.
2. A stack is typed over its handler's future one shape at a time, where a counted reading
   shows every kit case that takes the shape lower by more than
   [design Choice 76](design.md#choice-counted-or-measured)'s budget and no other case over
   it, with the binary's size and the build's time recorded beside it, and a cycle reading
   before any claim of speed. The planned JSON read was the first such shape: 11,763
   instructions in place of 17,119 and 9 allocations in place of 14 (measured on a `Host`-only
   GET in [design Choice 28](design.md#choice-fixed-stages)), and 11.1% fewer cycles a request
   on its `core` workload
   ([#3049 Bind planned JSON reads at startup in App](https://github.com/corten-run/corten/pull/3049)).
   By the table the `unstaged` lane does not qualify, and stays as it is.
3. A stack with middleware, error pages or a document stays one boxed stage future: its steps
   are the app's own types, and a failure's future is boxed apart so no answer pays for it.

## The HttpArena entry

Its routes are an API's, with no middleware and no allowed origin, so its words are
`deadline`, `middleware`, `security_headers`, `cache_rule`, `compression` and
`allowed_origins`. Each route would name what it goes without, among the words that pass
their gates (step 5); a word that does not pass is dropped from its row.

| Route | Goes without | Keeps beyond the floor | Lines beyond the status line, `content-type`, `content-length` and `date` |
|---|---|---|---|
| `GET /pipeline` | `unstaged` | Nothing | `nosniff`, `sandbox` |
| `GET` and `POST /baseline11`, the body a `String` | `security_headers`, `cache_rule`, `compression` | Deadline and body limit; middleware; allowed origins | `nosniff`, `sandbox` |
| `GET /delay/{ms}` | `security_headers`, `cache_rule`, `compression` | Deadline: its handler waits; middleware; allowed origins | `nosniff`, `sandbox` |
| `GET /json/{count}` | `security_headers`, `cache_rule` | Deadline; compression, which the compressed profile asks for; middleware; allowed origins | `nosniff`, `sandbox`, `vary: accept-encoding`, and `content-encoding` when coded |
| `POST /echo`, the body `Bytes` | `security_headers`, `cache_rule`, `compression` | Deadline and body limit; middleware; allowed origins | `nosniff`, `sandbox` |
| `GET`, `POST` and `OPTIONS /spec` | `security_headers`, `cache_rule`, `compression` | Deadline and body limit; middleware; allowed origins | `nosniff`, `sandbox`, and `allow` on `OPTIONS` |
| `GET` and `POST /spec/headers`, which reads `HeaderMap` | `security_headers`, `compression` | Deadline; the cache rule (guarantee 4); middleware; allowed origins | `nosniff`, `sandbox`, `cache-control: private, no-cache` |

Every route keeps the floor: the same-origin check on its writes, and the API's JSON for a
failure, which is why `error_pages` is no word here. The two stages every route but
`/pipeline` keeps without using cost a request nothing: the entry has no middleware (so
guarantee 5 refuses nothing, and no route needs to say `without(middleware)`) and its API
names no origin, and both facts are resolved at startup. Naming either word would add nothing,
and neither is expected to pass its gate.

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
handling". Corten's reading, which step 8 puts to HttpArena before the entry moves:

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

1. Built in [#3132 Reject extractors without their request context](https://github.com/corten-run/corten/pull/3132):
   missing context fails with its reason (guarantee 3's runtime half). The implemented behavior
   is in [Choice 28](design.md#choice-fixed-stages). This closes what took the bare router out
   of the standalone `Server`'s pull request, and step 7 needs it. Tests drive each reader
   through a `Router` without its stages; the examples test that missing proxy settings stop a
   rate-limited write. Reading: counted. The design estimated none to about 10 additional
   instructions on `get`, where the body limit lookup already existed, and none on `unstaged`,
   whose handlers cannot take these readers. `Body` and `Violations` add a signal lookup rather
   than changing an existing one; see the pull request for the candidate's readings.
2. Built in [#3219 Send Strict-Transport-Security on unstaged answers and the floor's refusals](https://github.com/corten-run/corten/pull/3219):
   the floor's `Strict-Transport-Security`. An `unstaged` answer, and the floor's own
   refusals, carry it in an app whose `Policy` says `hsts`
   ([Choice 28](design.md#choice-fixed-stages)). A security fix to a default, so it landed on
   its own with a changelog note. Tests: the line on an `unstaged` answer, on a `421` and on
   each other answer the router makes at its path with `hsts`, and on none without it. Reading:
   counted; the kit's `unstaged` cases set no `hsts` and did not move, since the lane is chosen
   with or without the line when the app is built (a flag read for each answer cost them
   instructions), and an app with it pays one more line, 64 bytes and its insert, on answers
   that lacked it (counted with the probe's policy set to `hsts`), a correctness cost recorded as
   [CONTRIBUTING.md](../CONTRIBUTING.md#accepting-a-correctness-cost) asks; see the pull
   request for the readings. Then
   [#3228 Unstaged answers with hsts cost about 335 more instructions since Strict-Transport-Security was added to them](https://github.com/corten-run/corten/issues/3228)
   had the lane under `hsts` write its three lines from one block the router compiles at
   startup, on the plain `200` answers Corten's own connection writes, as a staged API answer's
   are ([Choice 28](design.md#choice-fixed-stages)); every other answer keeps the inserts, and
   the kit's `unstaged-hsts` and `pipeline-hsts` cases count it.
3. The startup halves, one a pull request, inside `App`, no word and no stage omitted:
   1. Built in [#3134 Plan fixed text API reads at startup](https://github.com/corten-run/corten/pull/3134):
      the planned read for text answers ([Choice 28](design.md#choice-fixed-stages)). The
      security and cache lines are written from the scope's encoded block to the wire, as the
      planned JSON read does, for a request whose fields the plan admits, which that Choice lists.
      [#3136 Plan buffered text and JSON reads when the client offers compression](https://github.com/corten-run/corten/pull/3136)
      extends that list, with `compress`, to any `Accept-Encoding`: the stages negotiate the
      offer once and the planned writer sends the winning coding beside the compiled fields,
      using the ordinary buffered size threshold, encoder and length-settled tie of gzip and
      brotli ([Choice 82](design.md#choice-request-gzip-first)). The connection classes each name
      as that list does while it reads the head, so a name outside it declines the read, and an
      admitted head goes on to its values, before the plan reads a field.
      This is not the "compiled API header maps" variant measured at
      14 instructions more on `GET` and 48 more at depth 16
      ([its report](https://github.com/corten-run/corten/issues/3030#issuecomment-7571936079)):
      that one cloned a compiled `HeaderMap` for every answer and then grew it to insert
      `Vary`; this one makes no map on the planned path and leaves every other request on
      today's ordered lines. Planned byte answers wait until an app needs them; this step adds
      no new `Answer` type.
   2. No `Signal` made where no reader takes one and the answer cannot stream.
   3. A write's plan for buffered readers. Built for one of them in
      [#3235 Bind buffered JSON API writes at startup, behind the same host and same-origin checks](https://github.com/corten-run/corten/pull/3235):
      a `POST` whose readers are `Params`, or none, and then Corten's `Json<T>`, answered with a
      buffered `Json<T>`, where the planned read applies and the app keeps no answers
      ([Choice 28](design.md#choice-fixed-stages)). A write that reads `Bytes`, `String` or
      `Form<T>` has no plan.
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
   answers byte-identical; cycles for a claim of speed. The two historical rows do not isolate
   the benefit: staged `get` costs 5,032 instructions and two allocations more than `unstaged`
   at `c6d973c068` (measured), but its handler also takes a body. The kit uses `text-planned`
   to measure item 1, `text-planned-cookie` to measure it for a request that carries a cookie,
   and the JSON `X-Api-Key` rows to measure its declined path. The JSON read took
   5,356 of its 17,119 instructions (measured). Cost: a planned path for each answer class,
   kept equal by its test, and larger probes: 0.83% for JSON in its pull request and 1.17% for
   text at `5d305f092a` against `68decebf5d` (measured).
4. Built in [#3321 Build each route's stack as one value with a slot a layer](https://github.com/corten-run/corten/pull/3321):
   one stack value. `App` builds each route's plan as one value with a slot a layer;
   `unstaged`'s lane is that value with every slot empty and planned JSON and text reads shapes
   of it. No surface. Values 6: the default is built from the pieces. Tests: every kit case's
   answer byte-identical; `router::tests::staged_page_future_sizes`. Reading: counted, every
   case inside the budget (0.5%: about 53 instructions on `unstaged` and 78 on `get` as
   counted at `c6d973c068`), allocations and idle live bytes unchanged. Benefit: none a
   request; steps 5 to 7 become one path, not three. If the lane goes over its budget it
   stays its own function over the same steps.

   As built, the value is `app::stack::Stack` (`app_stack.rs`): the floor; what is no layer's
   (whether Corten's own connection writes the answers, and whether a write is counted against
   the answers the app keeps); then what each of the seven layers resolved at startup, or
   nothing where the route goes without the layer. Every stack of a router starts from one
   `Base` (the host check, `hsts`, `corten dev` and how the router is served), which makes
   each route's floor, and a stack with no security headers layer takes the floor's block
   there. `unstaged`'s lane is the shape of the value with every slot empty, and the stage
   future, with the planned JSON and text reads and the planned JSON write, the shapes of the
   one that keeps every layer. The middleware slot holds the scope's steps, typed by the app's
   tuple, so an app whose tuple always has a step is still compiled with no planned stage.

   How the criteria read. The answers were the same byte for byte in every kit case but for
   the shell key in the seven page cases, which is made from the executable, and the sizes
   were the same. The local plan did not pass as counted: one case of 119,
   `closing-drain-own`, read 158 instructions over its base's 26,734 against a budget of 133,
   where base's own three windows were 215 apart and six more readings a side gave ranges
   that overlap. Every other case was within 30, with allocations and idle live bytes unchanged
   ([Last checked](#last-checked), item 9). The criterion stands as written and the plan was
   not taken again for its result: the hosted count on the pull request decides the step, and
   a miss there is the maintainer's to excuse.

   What is one path, and what is not. It is one startup path. The lane's floor, the staged
   floor, each layer's startup half and the choice between the lane, the stage future and the
   plans are in that module, where three places decided them (the lane in `App::router`, the
   block a scope's answers defer their lines to in `staged`, and whether a scope has plans in
   `ReadPlans::for_scope`). Which of a full stack's shapes one route takes is still decided
   where its handler is bound: by its path in `staged` (an API whose prefix an app's own route
   reaches plans only the paths under that prefix) and by its handler's types in
   `Endpoint::bind_read` and `bind_write`. Steps 5 and 7 say what each still has to change.

   It is not one request path. The value is read when the router is built and not by a
   request, and each shape stays its own function over the steps it shares with the others
   (the host check, the same-origin check, the API's JSON for a failure), as this step allowed
   for the lane. One function over the value would read a slot to find each step, on every
   answer: the lane's budget is about 53 instructions, and one value more passed into it was
   counted at 26 to 29 on `unstaged`, `pipeline` and `unstaged-fields`
   ([Choice 28](design.md#choice-fixed-stages), Last checked, the lane's block under `hsts`).
   The floor's answers also differ between the shapes by design ([The floor](#the-floor): an
   `unstaged` route's refusals stay "each its own"), so each shared step would branch on the
   shape as well. That function was not built or counted for this step. Step 5 adds a shape
   for a named stack where a counted reading admits one ([Typed or boxed](#typed-or-boxed),
   rule 2).
5. `without(...)` on a read that takes no body, with guarantees 2 to 9, their doctests and
   both table tests, the readers' impls and the `Answer` impls each against its table. This
   is the pull request that rewrites
   [design Choice 28](design.md#choice-fixed-stages) and
   [design Limit 12](design.md#limit-fixed-stages). A word is part of it only if, measured
   after step 3, a route that names the word alone costs fewer cycles a request under load
   than the same route keeping it, by more than the spread of alternated rounds, read as a
   placement gate ([design Choice 72](design.md#choice-placement-runs)). That is
   [design Choice 28](design.md#choice-fixed-stages)'s condition for a flag, and the surface
   waits for it, not only the guide. Bytes on the wire count through that reading and not on
   their own: a word is not added for bytes alone. The fixture that decides each word:

   | Word | Fixture: the same route with and without the word |
   |---|---|
   | `security_headers`, `cache_rule` | The kit's `get` shape: an API's `GET /baseline11`, typed query in, a short `String` out, no middleware in scope, the request carrying only `Host` |
   | `compression` | The same route with the `Accept-Encoding` line a browser sends, where negotiation is still a request's work after step 3 |
   | `deadline` | The same route, whose handler is ready at its first poll, and a handler that waits once |
   | `error_pages` | The kit's `text` shape: a text route in the app's own routes, outside an API |
   | `middleware` | A text route in a scope with one pass-through step, as the kit's `-pass` apps have |
   | `allowed_origins` | The `get` shape in an API that names one origin, the request carrying no `Origin` |

   A word that needs another to be legal (outside an API, guarantee 6's three need
   `error_pages`) is read as the pair against `error_pages` alone. After step 3, `deadline`,
   `allowed_origins` and `middleware` in a scope with none are expected to leave a request
   nothing to save (estimated), so they may have no word; the HttpArena entry's rows need
   none of them. A stage whose word is not added is kept by every named stack, and two of
   them decide what the others can do. If `error_pages` has no word, guarantee 6 leaves no
   route outside an API able to name `deadline`, `security_headers` or `cache_rule`: those
   are then words of an API's routes alone, and a route of the app's own or an area's has
   whichever of `middleware` and `compression` pass their gates, and `unstaged`
   (`allowed_origins` is an API's setting). If `middleware` has no word, guarantee 5's
   refusal has one fix, not two: in a scope with middleware a route keeps `deadline` and
   `cache_rule`, or says `unstaged`. Values 4, 5 and 7: one spelling, the default unchanged,
   each mistake a compile error. Tests: each word alone and all together against the full
   stack's answer less that layer's lines; the doctests; the startup refusals; a smoke check
   in `examples/card-market`. Reading: measured for each word (above); counted for routes
   that name nothing, which must not move. Estimated benefit after step 3: what a request
   alone decides, and bytes, 206 of the baseline answer's 391 (estimated; 133 of 318 if the
   header change linked above merges first).

   What step 4 left for this step to change in `app_stack.rs` and around it:

   1. `Stack::of` resolves one stack for a scope, which every route of the scope shares. A
      named stack is a route's, so the route's words must reach the value before its shape is
      chosen.
   2. `Stack::of` adds the scope's block to the router's table as it resolves, and
      `Stack::staged` takes the value whole. Slots must be emptied before a block is made
      for them, and a stack without `security_headers` must take the floor's block, which only
      `Stack::unstaged` takes now.
   3. Two startup assertions refuse a stack between the lane's and the full one. They go when
      a shape runs such a stack.
   4. The plan's gate by path in `staged` and the handler's in `Endpoint::bind_read` and
      `bind_write` choose among a full stack's shapes outside the value. They must read the
      route's stack, or move behind it.
6. Writes and bodies on a named stack: a body reader on a stack that keeps `deadline`
   (guarantee 2), and the write constructors on a named stack. `unstaged` still answers reads
   only. Tests: the doctests; a cross-site write refused on a route without security headers,
   with the full lines on the refusal; the body limit and the deadline while a body arrives
   on a named stack; a write on a named stack dropping the kept page at its path, answered or
   dropped. Reading: counted (`post` unchanged, a kit case for a named write).
7. A router without `App`: `Router::of(policy)` and `standalone`, with guarantees 8 and 10,
   on the standalone `Server` once its pull request merges; protocol handoff stays with
   [#3048 Design protocol handoff for standalone Server](https://github.com/corten-run/corten/issues/3048).
   This step also decides `ClientIp` and `ConnectionInfo<T>` served alone, each with its
   test: whether the `Server` lends the router the peer and a connection's value, and the
   router its `Policy`'s proxies. Values 6. Tests: the HTTP/1 differential suite through the
   router on `Server`; the floor (421, 400, a cross-site write, a panic, its lines,
   `Strict-Transport-Security`); an API that sets no deadline answering the JSON `503` past
   the default 30 seconds, and refusing a body over the default limit; byte equality with the
   same module in an `App`; the doctests. Reading: counted: a route served alone costs no
   more than the same stack in an `App`, within the budget.

   What step 4 left for this step to change in `app_stack.rs` and around it:

   1. `Base` takes only a host check, `hsts`, `corten dev` and how the router is served, which
      a `Policy` and a `Server` can give. `App::build_router` decides the last from the app's
      layers and access log, so a router served alone must decide it from its `Server`.
   2. `Stack::of` reads each layer's startup half from `App`'s `Layer<S>` and `Scope`, and the
      stage future (`At`) holds them. A router without `App` needs those halves from its
      `Policy` and its routes' declarations, and a stage future over that.
8. The guide's section for an API behind a gateway (`docs/guide/app.md`,
   `docs/guide/deploy.md`), HttpArena asked whether the composition is Standard, and the entry
   moved to it only if it is. Tests: HttpArena's validation and the entry's captured answers.
   Reading: measured, server CPU a request on each profile against the entry as it was, with
   the bytes on the wire recorded.
9. A typed stack for a shape that earns it (rule 2 of [Typed or boxed](#typed-or-boxed)), a
   shape a pull request.

## Not chosen

1. A list of the stages a route keeps (`stages(host, deadline)`): a stage forgotten is a
   protection missing.
2. Stages as tower layers, or any chain of boxed layers: no stage is a tower service
   ([design Choice 25](design.md#choice-axum-router)), and each box added measured about 207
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
9. Lists of the readers a word refuses, or of the readers a router served alone refuses: a
   reader nobody listed would then be allowed.
10. Sealed word traits: `answer::Unstaged` is public and apps implement it, and a word that
    an app's own extractor could never go without would send it back to `unstaged`.
11. Requiring `without(middleware)` beside `without(deadline)` or `without(cache_rule)` in
    the macro: a route in a scope with no middleware would have to name a word that saves it
    nothing, which the word's gate would never admit.
12. A second spelling of the empty stack: a `without` that leaves no stage is refused for
    `unstaged`. Nor the empty stack defined by words: a scope whose every word is named may
    still keep stages that have none.

The page layer behind a feature, the last step of
[#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030),
is not part of this design.

## What it stands on

In the kinds [design.md's Choices](design.md#choices) use, the one most likely to move first:

1. Measured: the three builds above, instructions and allocations counted on one build host
   with no cycle reading, so they rank shapes and do not claim speed.
2. Measured, of a prototype not on `main`: the typed stack's 17,465 to 10,879 instructions and
   its profile's groups
   ([its report](https://github.com/corten-run/corten/issues/3030#issuecomment-7574264377)),
   and the two variants step 3 says it differs from, which cost more than they saved
   ([their report](https://github.com/corten-run/corten/issues/3030#issuecomment-7571936079)).
3. Measured: the planned JSON read's instructions in
   [design Choice 28](design.md#choice-fixed-stages) and its cycles in its pull request,
   linked above. The planned text read uses the same writer and is held against the ordinary
   stages by its own wire tests ([Choice 78](design.md#choice-own-http1)).
4. Platform: a browser sends `Sec-Fetch-Site`, or `Origin`, on a cross-site write, as
   `Policy::same_origin` documents (read there, not probed for this page); HttpArena validates
   the lines named above and defines Standard as quoted.
5. Reasoned: a stack that is a subset in one order adds a present and an absent case a layer,
   not an order; a word that takes away keeps a protection when it is forgotten; an allow list
   refuses what nobody classified; what the compiler cannot see (a scope's middleware) is
   refused at startup.
6. Bet: a client that is not a browser sends neither `Sec-Fetch-Site` nor `Origin` and
   authenticates with a token, not an ambient cookie, so the floor's check costs it nothing;
   the apps that want part of the stages are APIs called by services, behind a gateway; such
   an API needs `Caller<T>` and not the app's health paths; an app that implements a word's
   trait for its extractor keeps the obligation the trait documents, as with
   `answer::Unstaged`.
7. Value: Values 6 (higher-level features built from the pieces an app can use directly);
   Values 7 (the default stays production-ready); Values 4 (each combination the defaults
   prevent fails to compile, or at startup where the compiler cannot see it); and correctness
   and security before speed, which keeps the floor.

## Revisit when

1. A step's reading goes against it. The step is then not landed and this page says so: a
   word in step 5 saves no cycles beyond the spread of alternated rounds after step 3 (the
   word is not added); step 4 puts the `unstaged` lane or the staged `get` over
   [design Choice 76](design.md#choice-counted-or-measured)'s budget.
2. An app needs a stage order this one cannot give.
3. An API served alone needs the app's health paths, or a page.
4. HttpArena says the composition is not Standard (the entry keeps the default stages), or
   changes what Standard allows or what its validation reads.
5. A counted reading shows another stack shape that pays typed, or an app needs planned byte answers.
6. A reader or an answer type is added: its row, or its place on no list, is decided with it.
7. An app's extractor that implements a word's trait is found reading what the stage
   protects, which says the documented obligation is not enough and the traits should close.
8. A second design ahead of its code needs a page: the two then move to a directory of their
   own, with its rules in CONTRIBUTING.md.

## Last checked

1. 2026-12-11, the three request-cost builds: `c6d973c068`, `bbde601cff` and `bafacfe50b`
   (the last two under `evidence/router-layers`), the kit's `unstaged`, `pipeline` and `get`
   cases at depth 1 and the first two at depth 16, three counts of 1,000 requests in each of
   two rounds, allocations once, answers compared with `Date` masked.
2. 2026-12-11, the baseline answer's lines, captured at `628589f586`.
3. 2026-12-10, the typed stack and the two variants step 3 names, as their reports on the
   issue give them; they ran on prototype commits that no branch or tag keeps, so they were
   read, not repeated.
4. 2026-12-11, the planned JSON read's instructions as
   [design Choice 28](design.md#choice-fixed-stages) records them (`29c84c5a16` against
   `ba8aeb9643`), and its cycle readings as its pull request records them; read, not repeated.
   [Choice 28](design.md#choice-fixed-stages) records the planned text wire tests, with and
   without a compression offer.
5. 2026-12-11, the readers and their fallbacks, the `Answer` impls and `PAGE`, the app's
   error page and what it takes, `Middleware::call`, the lane, its submit-key rule and its
   header pass (which sends no `Strict-Transport-Security`), the kept answers' write count,
   the app's default deadline and body limit and what an `Api` inherits, the startup
   refusals for an `unstaged` route and `Policy::same_origin`, read at `c6d973c068`. No
   browser was probed for this page.
6. 2026-12-11, HttpArena's `scripts/validate.sh`, its Standard rules and its request files,
   read at `http-arena/HttpArena@dad3e5792d`.
7. 2026-12-12, step 2: the lane's header pass sends `Strict-Transport-Security` under `hsts`,
   tested by `an_unstaged_route_and_the_floor_s_refusals_send_hsts_when_the_policy_says_so`
   against `9a14402477`, with the kit's counts in its pull request.
8. 2026-12-13, step 2: the lane's block under `hsts`, tested by
   `an_unstaged_lane_s_lines_are_identical_with_and_without_deferral` at `cd876c8e05`, with the
   kit's counts in [Choice 28](design.md#choice-fixed-stages)'s Last checked.
9. 2026-12-14, step 4: a route's stack as one value at `b951bf87b3` against `aa37ef5d6b`: the
   existing suites with every feature, with none and in a release build,
   `router::tests::staged_page_future_sizes` (the same sizes on both) and the kit's whole plan,
   which did not pass as counted on `closing-drain-own` alone, with its counts in
   [Choice 28](design.md#choice-fixed-stages)'s Last checked. `7207148011` then moved what is
   no layer's out of the slots and the lane's floor into the value, all of it read when the
   router is built: the suites and the sizes were run again there and the plan was not. One
   function over the value in place of the lane and the stage future was not built or counted
   for this step: what it would cost the lane is taken from the reading at `8743ad34e8`. Step
   3.3 was read in its pull request and in `PlannedWrite` and `Endpoint::bind_write` at
   `aa37ef5d6b`.
