# <a id="choice-own-extractors"></a>**An app's own extractor implements Corten's `FromRequestParts`, which keeps axum's name, `Rejection` and signature.**

[Back to the design index](../design.md#choices)

An app reads a value from the request's head (a visitor's cookie, a
started read) with an extractor of its own. Corten's router now calls handlers through
Corten's own `Handler` ([Choice 25](025-axum-router.md), step 3), so the traits it reads
arguments with are Corten's too: `corten::extract` names `FromRequestParts`,
`OptionalFromRequestParts`, `FromRequest` and `State`, each written in `crate::handler`,
with the names, the `type Rejection: IntoResponse` and the
`from_request_parts(parts: &mut Parts, state: &S)` signature they had as axum's 0.8 traits. An
extractor written against `corten::extract` compiles as it was, and one written against axum's
paths compiles with its `use` changed. `Option<T>` and `Result<T, T::Rejection>` read as they
did, and so do `String`, `Bytes`, `Body` and the whole `Request` as a handler's last argument.
`RelayRequest`, the request a relay passes on, is a last argument that implements none of these
traits: a handler that takes it has a second `Handler` impl, which also asks that its answer is
a `Relay` or a `Result` of one. A `FromRequest` impl cannot see the answer, and the reader gives
the visitor's cookies and address without making the answer private, which is right only where
the whole answer is the other server's.
A tuple of extractors no longer reads as one: axum's impls for tuples were a second way to
read two values, which an extractor does by reading each in turn, so one that delegated to a
tuple changes. Before, these were re-exports of axum's (axum's
handlers needed every argument to implement axum's trait, and Rust's orphan rule forbade a
trait of Corten's bridged to it), so an axum release that changed the trait changed every
app's extractors with it; now the shape is Corten's and changes only with a Corten release
that says so. `Request` and `Response` are the `http` crate's over Corten's own body
(`corten::http::Body`), `corten::http` names `IntoResponse` and `IntoResponseParts`,
Corten's since step 4 with axum-core's names and shapes, and `corten::http::Bytes` and
`corten::Listener` the rest. `FromRef` (the trait and the derive) is Corten's too: a
conversion of the routes' state that Corten's `State` reads, with the impl for the state
itself that axum-core's had. axum's
own extractors (`Path`, `Query`, `RawQuery`, `Json`, `Extension`, `ConnectInfo`,
`MatchedPath`, `Parts`) implement axum's traits, not these, so a handler that takes one does
not compile: a route's path and query are its `Params`, a body its `Json`, `Form` or
`Upload`, and the head its `Req`; a second reader of each would be a second way. Before,
axum's `Path` and `RawPathParams` compiled and answered `500` to every request on Corten's
router, refused at startup by type name; now they fail to compile as any type implementing
neither trait does (the `compile_fail` doctest in `extract.rs` holds that with a type of the
app's own; axum is not a dependency to name in one). A handler that takes the whole
`Request` reads its body up to a limit of its own with `corten::extract::bytes_up_to`, as an upload's file is read with `File::bytes_up_to`, not
axum's `to_bytes`, whose one error is both a body over the limit and one that broke, and which
leaves the rest of a body over it unread, so a client still sending can miss the answer; a
body too large to hold is read piece by piece with `pieces_up_to`. `Bytes`, `String` and Corten's
`Json` and `Form` read a whole body with Corten's reader at a limit (2 MiB, axum's, unless set) and with its
texts: a 413 over it, a 400 for a body that broke or text that is not UTF-8, a 415 for a
content type that is not the reader's, each one `corten::extract::BodyRejection` (plain text)
where axum had a type for each. A body over the limit is read past until twice the limit has arrived, at most the limit and
64 MiB (and the piece that crossed that), so a browser still sending sees the 413, and one
whose length says it is longer is refused unread: these readers serve every route that takes
one, so a refused request costs about what the limit allows, not the 64 MiB `bytes_up_to` and
an upload read past, which an app chooses per route. The limit is set where the deadline is,
`App::body_limit`, `Area::body_limit` and `Api::body_limit`, resolved by the same prefix
rules (the innermost area or API that sets one), and it is what an `Upload` keeps unless its
handler says otherwise: an app that takes large documents under `/api` raises it there, and
an area of short forms lowers it, without either changing every page. It was fixed at 2 MiB
when axum left (axum's `DefaultBodyLimit` layer set it per route, and no example app read a
larger whole body). It is a setting again because the limit is the readers' defence and one
size serves neither end of an app well: a public area of short forms is cheaper to refuse at
a few KiB, and an API that takes documents needs more than 2 MiB without dropping `Json` for
`bytes_up_to` and parsing by hand. No example app sets one yet, so that is a bet, and every
app pays for it whether it sets one or not: a whole body read costs about 1% more (below). Not chosen: a limit per route, which axum's layer gave and which
would be a second place a route's settings live beside its area or API; and a type parameter
on the readers (`Json<T, LIMIT>`), which puts a server setting in every handler's signature.
The request's `Signal`, which every staged request already allocates, carries the limit,
so setting one adds no allocation: each request reads the limit from the scope of its area or
API, given to its route when the router is built, or for an unknown URL and a route that can
match under another prefix found by the request's path ([Choice 28](028-fixed-stages.md)),
and pays an XOR as its signal is made, and a reader the lookup of the signal and another XOR.
The readers wait for a slow client until the deadline, not an idle time as an `Upload` does,
so a raised limit is held that long: a prefix that raises one keeps a deadline. A route that
says `unstaged` reads no body; one that takes more than its prefix allows takes the whole
`Request` and reads it with `bytes_up_to`.
One reader per body, a whole one: a body declared over the limit is read past from its first
piece and none of it is kept. `Json`'s answers are axum 0.8.9's, recorded before it left and
held by a test (`json.rs`, `AXUM_0_8_9`), and so is which content types it takes: mime
0.3.17's grammar, narrower than RFC 9110's (8.3.1: no tab, no space before `;`, no escapes in
a quoted value), kept so an app's clients are answered as before; `Form` reads its content
type with Corten's media-type reader (`api::media_type`), which takes the type before any `;`
with the whitespace around it trimmed and does not check the parameters, so the two differ for
a content type the RFC allows and mime did not (a space before `;`). A test's stand-in for another server the
app calls is not the app, so Corten names nothing for it: the test depends on a server of its
own (axum as a dev-dependency, say), as the app guide shows.

Not chosen: new names for the traits (`FromHead`, `FromBody`), which would say what they read
better but make every app's extractor change for no behavior; keeping axum's traits as
re-exports after Corten owns dispatch, which leaves axum's version in every app's extractor
signature for nothing Corten uses; and `#[async_trait]` or boxed futures, which axum 0.8 itself
dropped for `impl Future` in the trait.

Stands on: measured (callgrind, release, Corten's handler traits against axum's, step 3
against step 2 at `7bba1e2b`: about 100 instructions fewer a staged request with jemalloc
and 150 to 170 with glibc, an unstaged one the same; [Choice 25](025-axum-router.md), Stands
on);
bet (the maintainer asked for the limit to be set where the deadline is, after the review of
the framework without axum; an app that needs a size other than 2 MiB for `Json` or `Form`
is expected, not yet seen);
measured (callgrind, release, jemalloc, 1,200 against 200 requests in process through the
stages, one run each, the settable limit against `9653c20c`: a plain answer 13,234
instructions a request before and 13,261 after, and a 1 KiB body `Bytes` reads 17,291 before
and 17,461 after, the same with `App::body_limit(4 << 20)` set (an area's limit then added a
prefix lookup like the deadline's, not measured; since
[#1213 The stages find a request's area by its path in six prefix tables after the router has already matched its route](https://github.com/corten-run/corten/issues/1213)
it is read from the route's scope with the area's deadline and middleware, which
[Choice 28](028-fixed-stages.md) measures together, Stands on); a limit put on the request as
an extension of its own instead cost 17,969 with one set);
measured (axum 0.8.9's `Json` answers to twelve bodies under eight content types, recorded
before it left and held by `json.rs`'s `AXUM_0_8_9` table);
measured (Request Cost's kit, `573def11a7` against `8938c1ca35`, medians of three: a relay
that existed, `relay-client`, 18,538 instructions a request to 18,544 with 22 allocations
on both; and callgrind, release, 1,200 requests less 200 in process, a route that relays:
31,562 with `RelayRequest` against 33,070 for a handler that takes the `Request` and keeps
both lists by hand; no cycles were read, so the cost in time is not known, and the
maintainer accepted the counts without them on 2026-12-27,
[#3763 Give a relay the request to pass on, without the lines that must not go on](https://github.com/corten-run/corten/pull/3763));
reasoned (the trait's shape is axum 0.8's, so an extractor's `impl` body compiles unchanged;
the router calls `Handler` once per request, as it called axum's); value (one way to read
each part of a request, Value 5, and a mistake that fails when the app compiles rather than
when it answers, Value 4).

Revisit when: an app needs an extractor that cannot be written with this signature (one that
borrows from the request beyond its call, say); or an `http` release changes what `Parts`
holds; or an app needs a body limit for one route that differs from its area's or API's,
which would add one per route; or by the 0.2 release no example or reported app sets a
body limit, which takes the setting away again; or a client is refused a JSON content type RFC 9110 allows, which
moves `Json` to one reader of the RFC's grammar, shared with `Form`, so a content type is
parsed one way.

Last checked: 2026-11-09, axum 0.8.9 (`axum-core` 0.5.6) and rustc 1.99.1, Corten's own
traits at the commit that adds them ([Choice 25](025-axum-router.md), Last checked);
2026-11-10, `IntoResponse`, `FromRef` and the body readers Corten's, axum gone
([Choice 25](025-axum-router.md), step 4), with axum 0.8.9's `Json` answers recorded first;
2026-11-10, the limit set per app, area and API and its cost, measured against `9653c20c`;
2026-11-12, an area's limit read from its route's scope, not by a prefix lookup, measured
with the area's other settings at `f7d33ce2` against main `31de4268`
([Choice 28](028-fixed-stages.md), Stands on); 2026-12-27, `RelayRequest`'s counts at
`573def11a7` against `8938c1ca35`.
