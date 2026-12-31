# Router layers: a route's stages as layers, and a router served without `App`

[Back to the README](../README.md)

Missing stage context fails with its reason, fixed text reads can use a startup plan, an
`unstaged` answer carries `Strict-Transport-Security` under `hsts`, `App` builds each
route's stack as one value, a route, a read or a write, names the stages it goes without, of
four, a route whose one handler is a `post`, or a relay, may name one check of the floor, and
an API's module that says `standalone` is served with no `App` by `Router::of(policy)`
([Choice 28](design.md#choice-fixed-stages)). The remaining steps are still designs.
[docs/design.md](design.md) records what Corten does, and has no Choice that is decided and
not built, so this design is kept here until it is: each step [below](#the-order-it-is-built-in)
lands on its own reading, moves the
text it makes true into a Choice in the house form (and rewrites
[design Choice 28](design.md#choice-fixed-stages) and
[design Limit 12](design.md#limit-fixed-stages) where it changes them). The page is removed
when its last step lands or the design is abandoned (a handoff step that waits for an app
does not keep it: [Handoff steps](#handoff-steps)); until then its
[Revisit when](#revisit-when) binds a change as a Choice's does
([Review](../CONTRIBUTING.md#review)), and a route takes every stage, every stage but the ones
its `without(..)` names, or, with `unstaged`, none.

It answers
[#3047 Serve a typed router without App: Router::of(policy)](https://github.com/corten-run/corten/issues/3047)
and steps 2 to 5 of
[#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030).
The goal is that an app composes only what it uses, with `App` the default composition and no
private path. The names are this page's; the pull request that adds one may spell it better and
says so here. What a `Server` with no `App` does with a socket that leaves HTTP,
[#3048 Design protocol handoff for standalone Server](https://github.com/corten-run/corten/issues/3048),
is [its own section](#protocol-handoff-without-app) with its own steps.

## The floor

What every route keeps is not a stage, and no word removes it, but for the one post and the relay
item 2 names:

1. The host check: a name the server does not answer to gets `421`, a request HTTP does not
   allow `400`.
2. The same-origin check on a write: every method but `GET`, `HEAD` and `OPTIONS`, so `TRACE`
   and a method Corten does not name as well. Its word, `same_origin`, is for one `POST` that a
   form on any site may send, and is refused on every other route
   ([below](#a-post-from-any-site)). A relay that says `unchecked_origin` leaves the check to the
   server behind it ([below](#a-relay-that-leaves-the-check-to-the-server-behind-it)). An API's allowed origins widen the check, by name or to any
   origin (`Api::allow_any_origin`), except on a route that names `allowed_origins`; nothing
   replaces it.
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
never runs for it. A router without `App` keeps the floor too. The `Server` added in
[#3046 Serve a tower service on Corten's HTTP/1 connection without an App](https://github.com/corten-run/corten/pull/3046)
(merged as `280189fc7d`) checks framing, the target and the authority's syntax and
nothing of policy, so a router that dropped the host check there would answer to a rebound
name; that pull request took its bare router out for this reason. A service with no router can
have the floor too, but for item 6: `corten::stage::Floor` ([step 10](#the-order-it-is-built-in)).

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
| Same-origin check (the floor) | Nothing to run for a method that changes no state; what takes the credentials off, on a route that names `same_origin` or says `unchecked_origin` | `Sec-Fetch-Site`, then `Origin`, on a write |
| Deadline and signal | The scope's deadline and body limit; whether a reader takes the body or a `Signal`, or the answer can stream | The connection's timer once the handler is pending ([design Choice 77](design.md#choice-deadline-timer)); a `Signal` only where one is read or the answer streams |
| Middleware | Whether the app's tuple and that of every area and API around the route are all empty | The steps |
| Error pages | The scope's page or JSON shape | A failure, when there is one |
| Security headers | The scope's lines as one encoded block for each class of answer | A document's nonce |
| Cache rule | Whether a reader can see the caller or the request's credentials, and whether the answer type can be shared or tagged; the fixed line where neither | A cookie set, a `NoStore` or submit-key mark, and the tag and `304` where the answer type tags |
| Compression | The `Vary` line; whether the answer type can ever be coded | `Accept-Encoding`, where it can |
| Allowed origins | Whether the API names an origin or allows any | `Origin` and the preflight, where it does |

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
`#[route("/api/figure", get = figure, without(allowed_origins, compression))]`. Four stages have
a word, `deadline`, `error_pages`, `compression` and `allowed_origins`: the ones of the seven
designed that passed their gate (step 5, which records each reading). `middleware`,
`security_headers` and `cache_rule` did not, so they are not words, the macro refuses them with
the reason, and every named stack keeps those stages. The fifth word, `same_origin`, takes away
a check of the floor's and saves nothing: it is there for a post that has to come from another
site ([below](#a-post-from-any-site)).

1. The route says what it goes without, not what it keeps, so a word forgotten keeps a
   protection.
2. Only the route says it, so a route's stack is read in one place and no route has to take
   back what its module gave away. The macro is the one spelling: it hands the words to the
   route's `Methods` (a hidden `__without`) once it has checked the handler against them. A
   `Methods` an app builds by hand (`get(handler)` given to `Area::route` or `Api::route`) has
   lost the handler's types those checks read, so it carries no words and its route keeps every
   stage.
3. `error_pages` is a word outside an API only. Under an API the stage is the API's JSON for
   a failure, which is the floor's, so the word would take nothing off and the macro refuses
   it in an API's module, as it refuses `host`, the other of the floor's checks.
   `allowed_origins` is a word in an API's module only, the one scope that has the setting, and
   `same_origin` outside one only: an API allows other sites itself, by name or every one.
   `unchecked_origin` is no word of `without(..)`: it says who makes the check in Corten's place, goes with
   no other word, and is said in any scope's module.
4. `unstaged` stays, with the meaning it has, and is defined by stages, not by words: the
   stack that keeps no stage, on a route that answers reads only. Since three stages have no
   word, no `without(..)` can leave none, and the empty stack keeps one spelling. `without()`
   with no word is the macro's error, which says to name a word or write `unstaged`.
5. Settings stay where [design Rule 7](design.md#rule-app-and-areas) puts them, on `App`,
   `Area` and `Api`: a route names stages, never a setting.
6. `App::new(routes)` is every layer with the app's settings, and a router without `App` is
   built through the same constructor: it is an `App` with nothing in it but its APIs
   ([step 7](#the-order-it-is-built-in)). A test holds the two equal: an API's module answers byte
   for byte the same mounted in an `App` and served alone with the same stack and `Policy`,
   `Strict-Transport-Security` included, since the floor sends it in both.

### A post from any site

A sign-in provider that answers with a form (OAuth 2.0's `response_mode=form_post`, SAML's POST
binding) has the visitor's browser post to the app from the provider's own page. Where the
provider is not known in advance, a customer's own SAML server or one behind a broker,
`Policy::allow_origin` has no origin to name, and it would open every write of the app to that
site, with the visitor's cookies. `without(same_origin)` lets any site post to one route, and
takes from that route what makes such a post dangerous: that it acts for the visitor whose
browser sent it. What it does, and why each part is there:

1. The route's one handler is `post = ..`. A form sends nothing else that writes, a read never
   meets the check, and a `get` at the same path would be a page whose own form then posts
   unchecked.
2. Its handler takes only readers that cannot tell who is asking (`stage::WithoutSameOrigin`,
   the third word that bounds a reader), and its module does not say `caller = ..`. The
   compiler refuses the rest.
3. A `POST` to it loses its `Cookie` and `Authorization` lines before the middleware runs, from
   the app's own pages as well, so what the compiler cannot see finds no one: a middleware, what
   it provides, a layout's reads, the error page, a lookup inside an extractor of the app's own.
   Taken off only when another site sent it, the route would answer one way in a test and
   another behind the provider.
4. It is no agent's tool. A route tool's call is made for a caller, and it is no form.
5. It is not in an API's module, where no case for it is known: a page of another site calls an
   API with a token, and `Api::allow_origin` and `Api::allow_any_origin` let it. A protection is
   turned off by name only where a real case needs it, and allowing it there later breaks no app.
6. It takes no planned write, whose check is not optional
   ([Choice 28](design.md#choice-fixed-stages)): those are an API's alone.

So the handler has only what was posted, which the app must check: the provider's signature, that
it answers a sign-in the app began and nobody answered yet (a `state` kept and taken once, and the
`nonce` kept under it), and that this browser began it. The handler cannot make the last one,
since the browser's cookie is not there (nor would a `SameSite=Lax` one be sent on such a post at
all): it keeps the checked answer under a new key, given to nobody but the browser that posted, and
redirects to a `get` that compares the cookie with the one kept and signs in. Kept under the
`state`, the answer could be fetched by whoever began the sign-in, who need not be the visitor it
names. The guide has the whole of it
([A form post from a site not known in advance](guide/app.md#a-form-post-from-a-site-not-known-in-advance)).

What no part of this covers, and the guide says: an identity a proxy in front of the app adds as
a header, the address or certificate a middleware reads from the connection, a tower layer
around the app, which runs before the lines are taken off, and an app that can be reached only
from a network the visitor is on.

### A relay that leaves the check to the server behind it

A server behind a relay may take other sites' writes on purpose and check them itself.
`#[route("/auth/{*rest}", any = pass_on, unchecked_origin)]` passes every request on to it, whichever
site sent it, with the visitor's `Cookie` and `Authorization`, and a preflight too
([#3700 An `any = relay` route answers a write from another site with 403 before the server behind it is asked, and no route can leave that check to that server](https://github.com/corten-run/corten/issues/3700)).
What it does, and why each part is there:

1. The route's one handler is `any = ..`: that server's check covers every method it serves.
   `relay = ..` is the macro's error, which names the form with the word and the one without.
2. The handler takes `RelayRequest`, and beside it only what the table's `Relay` column says. The list
   is closed (`stage::UncheckedOrigin` is sealed): an app's extractor would read who is asking, and
   an answer of the app's own made from it is the forgery the check stops.
3. `Cookie` and `Authorization` are off a write before the middleware runs, held in its extensions
   under a type no app can name, and given back to the handler alone. A line of either name that is
   there by then is the app's and stays. Without what was held the answer is a `500`, logged. A read
   keeps the two, as on every route, and is marked as one.
4. It answers its own scope's paths and no others, since an area's middleware is what guards the area,
   and no path that a reading finds another route of the app's for (`router::AsRead`).
   Every request is checked, whatever the pattern, on the path as sent and as the server behind may read
   it, and a path that servers read in more ways than one reading holds is a `404`
   ([the guide](guide/app.md#a-relay-that-leaves-the-same-origin-check-to-the-server-behind-it) has the list). `Scopes::instead_of` decides it, in front
   of the stages, so a path left to a `404` is an unknown URL: the ordinary stages, no matched route,
   and another site's write there refused.
5. The headers that name another path or method than the request line's are taken off, and it serves
   sixteen methods, `TRACE` and `CONNECT` not among them.
6. It takes no planned write, and its stages are its endpoint's (`router::Staged::Endpoint`), so its
   requests count one set of them, as any route's do.

What it rests on is not Corten's to hold: that the server behind refuses the writes it does not want.
The guide says so first, and what else is not covered
([A relay that leaves the same-origin check to the server behind it](guide/app.md#a-relay-that-leaves-the-same-origin-check-to-the-server-behind-it)).

## What the type system holds

Each guarantee is a bound the route macro's checks carry, as `unstaged`'s are
(`answer::Unstaged` over `Signature::Args`, and constructors that exist for `get` alone), a
`const` assertion, the macro's own error or, where none of those can see it, a refusal at
startup. Each that the compiler holds has `compile_fail` doctests beside it
([design Rule 8](design.md#rule-compile-errors)), in `corten::stage`.

### Readers

The bounds are allow lists, as `answer::Unstaged` is, never lists of what to refuse. A word
that bounds a reader has a marker trait (`stage::WithoutDeadline`, `stage::WithoutErrorPages`,
`stage::WithoutSameOrigin`)
that Corten implements for the readers a route without that stage may take, and a route that
names the word requires it of every argument. A reader Corten adds later is on no list until
its row is decided. The traits are public, as `answer::Unstaged` is, with the same documented
obligation: an app implements one for an extractor of its own that reads nothing the stage
protects (no body and nothing the stages put on the request for `WithoutDeadline`; nothing an
error page answers for `WithoutErrorPages`; nothing that says who is asking for
`WithoutSameOrigin`), and an extractor it implements none for keeps
both stages and the check. `answer::Unstaged` itself is not changed, so an `unstaged` route keeps
taking the app's extractors that implement it. Each trait's `#[diagnostic::on_unimplemented]`
message names the reader, the word and the fix. `compression` and `allowed_origins` bound no reader.
Of the four traits designed, `WithoutCacheRule` and `WithoutSecurityHeaders` were not built:
their words did not pass, and every named stack keeps those stages.

A router served alone has a list of its own, `stage::Standalone`, an allow list as well: the
table's "Served alone" column. An app implements it for an extractor of its own that needs nothing an
`App` makes. An `unstaged` route's handlers in a `standalone` module are held to it too, beside
`answer::Unstaged`, whose list is the shorter.

Every reader Corten implements (`FromRequest`, `FromRequestParts` and
`OptionalFromRequestParts`, and `RelayRequest`, which is none of them), the stages a route that takes it keeps, and whether a
`standalone` module may take it. "Both" is `deadline` and `error_pages`; in an
API, where `error_pages` is no word, it is `deadline` alone. "Asker" says whether the reader may
tell who is asking, so that its route keeps the same-origin check too, and "Relay" whether the handler
of a relay that says `unchecked_origin` takes it (`stage::UncheckedOrigin`):

| Reader | Keeps | Asker | Relay | Served alone | Why |
|---|---|---|---|---|---|
| `Params<R>`, `State<T>`, `Method`, `Uri`, `Version` | Nothing | No | Yes | Yes | The route, the app's state and the request line: the four `unstaged` takes, and `Version` |
| `HeaderMap` | Nothing | Yes | No | Yes | It holds the cookie and `Authorization` lines, which the cache rule reads, and every named stack keeps the cache rule; and an identity a proxy adds |
| `Signal` | `deadline` | No | Yes | Yes | The stage makes it. What a middleware provides on it was found without the credentials ([above](#a-post-from-any-site), item 3) |
| `Bytes`, `String`, `Body`, `Json<T>`, `Form<T>`, `Upload<T>` | `deadline` | No | No | Yes | It owns the body limit and the deadline while a body arrives ([design Choice 30](design.md#choice-deadline-body)), so a route without `deadline` takes none (guarantee 2) |
| `Violations` | `deadline` | No | No | No | A body; the reports are a page's policy's |
| `Request` | Both | Yes | No | Yes | The whole request: its body, its headers and every extension a stage put there |
| `RelayRequest` | Both | Yes | Yes, last | No | The whole request but its extensions, for a handler that answers a `Relay` or a `Result` of one: it reads the body limit and the trusted proxies from the signal, and marks no caller. It implements no reader trait, so a handler that answers anything else, and an extractor of the app's, cannot read it |
| `Caller<T>` | `error_pages` (outside an API, and with it, by guarantee 6, `deadline`) | Yes | No | Yes | Who is asking. Outside an API a sign-in is answered by the error page |
| `ConnectionInfo<T>` | Nothing | Yes | No | Yes | A client's certificate is one of the values an app gives a connection. The value is put there by `serve_wrapped_with`, on a `Server` as beside `serve`, so a router served alone reads its connection's; a server that gives none is a `500`, as in an app |
| `ClientIp` | `deadline` | Yes | No | Yes | The scope's proxies ride on the signal the stage makes. Served alone, the `Server` lends the router the peer as it lends an app's, and the proxies are its `Policy`'s, which reads no `PROXIES` by itself |
| `ClientZone` (optional only) | `deadline` | Yes | No | No | `App::client_zone`, read from the signal |
| `Nonce` | `deadline` | No | No | No | The stage that makes the signal makes the nonce's slot |
| `Req` | Both | No | No | No | A page's context: its notice cookie, nonce, layout and error page. It is what a handler redirects with, and its cookies are gone where the check is |
| `Upgrade` | Both | Yes | No | Yes | A protocol switch is held to what a write is, with the scope's origins, which are its `Policy`'s and its API's served alone too; it is offered on the standalone `Server` ([handoff](#handoff-steps) step 2) |
| `LiveSince`, `feed::Since` | Both | Yes | No | No | A live stream or a feed needs the signal and the app's shutdown, and is one client's |
| `Option<T>`, `Result<T, T::Rejection>` | What `T` keeps | As `T` | No | As `T` | |
| An app's own extractor | Both, unless the app implements a word's trait for it | Yes, unless the app implements `stage::WithoutSameOrigin` for it | No | No, unless the app implements `stage::Standalone` for it | It is given the request's parts, or the whole request |

The rows that said `cache_rule` and `security_headers` before step 5 (`HeaderMap`, `Form<T>`,
`Upload<T>`, `Caller<T>`, `ConnectionInfo<T>`, `ClientIp`, `ClientZone`, `Nonce`) lost those
columns with their words. `tests::words` lists the crate's `FromRequest`, `FromRequestParts` and
`OptionalFromRequestParts` impls against the table's rows and asks each row's type which word
traits it implements, so a reader added without a row, or a row that disagrees
with its impls, fails `cargo test`. `RelayRequest`'s row is named in the test itself.

### Answers

A reader bound cannot see what an answer is, and an app writes answer types of its own
(`Answer` is public, and a type that wraps a page says `const PAGE: bool = true`). So what an
answer keeps is a `const` on `Answer`, `KEEPS_STAGES`, which is true unless the type says
otherwise (Corten's plain answers, text, a status, JSON and a file, say false, so a wrapper of an
app's own that forwards `PAGE` alone keeps the stages rather than losing a relay's), forwarded by the types that wrap another (`Public<A>`, `NoStore<A>`,
`Result<A, Error>`, `Result<A, JsonError>`, and an app's wrapper as it forwards `PAGE`). Only
`deadline` and `error_pages` bound an answer, so one `const` holds both. "Served alone" is whether a
handler of a `standalone` module may answer it (guarantee 10), which is what keeps nothing, and a
switch; an app's own wrapper of a switch says there that it keeps nothing, and does not forward:

| Answer | Keeps | Served alone | Why |
|---|---|---|---|
| Text (`&'static str`, `String`), `StatusCode`, `Json<T>`, `JsonResult<T>`, `JsonResponse`, `Media`, `seo::File` | Nothing | Yes | The floor's: sent as made, sandboxed and not sniffed, as on `unstaged` |
| `Public<A>`, `NoStore<A>`, `Result<A, Error>`, `Result<A, JsonError>` | What `A` keeps | As `A` | `Public<A>` writes its own `Cache-Control`; the cache rule, which every named stack keeps, still settles it |
| `HtmlResponse` (a page, a patch, a screen), `PageOr<A>`, and any answer whose `PAGE` is true | Both | No | A document: its error page, and a deadline around what it draws |
| `LiveResponse`, `FeedResponse<T>` | Both | No | A stream ends with the signal, and a live fragment is drawn into a page |
| `Relay` | Both | No | Another app's answer, as long as its upstream takes |
| `upgrade::Switch`, `upgrade::SwitchOr<A>` | Both, whatever `A` keeps | Yes, and `SwitchOr<A>` as `A` | A protocol switch, which only a route that took `Upgrade` or the tunnel's handler can answer |
| An app's own answer type | What it says; its `PAGE` if it says nothing | Where it says it keeps nothing | Sent as made, as on `unstaged` |

The route macro checks the stack against the answer in a `const` item of the routes module
(`const _: () = route::__private::without::<..>(&handler)`), so unlike a `const` block in a
generic constructor it is evaluated by `cargo check`, clippy and rust-analyzer too, and fails
there with the assertion's message. A document is covered twice: it is made only through `Req`,
whose row keeps both. `tests::words` lists the crate's `Answer` impls against this table's rows
and reads each row's `KEEPS_STAGES`, as the readers' test does, so an answer type added without a
row fails `cargo test`.

### The guarantees

1. A write meets the same-origin check, or its handler cannot tell whose browser sent it, or its
   handler passes it on to a server that makes the check. The third arm is the first that the
   compiler cannot hold: it holds the handler to `RelayRequest`, to a `Relay` and to the `Relay`
   column's "Yes" rows, `Methods::__unchecked_origin` asserts the one `any`, and that the server
   refuses other sites' writes is the app's to know ([A relay that leaves the check to the server
   behind it](#a-relay-that-leaves-the-check-to-the-server-behind-it)). The check is the floor's,
   and `same_origin`, its word, goes with one `post` outside an API
   whose readers are all
   in the `Asker` column's "No" rows ([A post from any site](#a-post-from-any-site)); every other
   route, with any method, names words and keeps the check. `Methods::__without` asserts the one
   `post` again when the router is built. `unstaged`, which has no such check, stays reads only.
2. A body is read under a deadline and a limit: the `deadline` rows of the reader table. The
   limit is the scope's and has no word. Where a route names `deadline`, the macro also requires
   each handler's last argument to be read from the request's head, as a `FromRequestParts`,
   which is never given the body (`stage::FromTheHead`, sealed), so an app's own extractor that
   is given the whole request is refused there whatever trait or marker the app implements for
   it: that this one stage ends every read of a body is the compiler's to hold, not the
   documented obligation's.
3. A reader's context comes from the stage that makes it: the `Signal`, `Nonce`, `Req`,
   `ClientIp` and `ClientZone` rows. Where types cannot reach (a `Router` driven by another
   server or a test that skips its stages), the reader answers `500` and logs the stage that
   was missing. The runtime part is built ([Choice 28](design.md#choice-fixed-stages)); the
   reader bounds for a named stack came with step 5, and the standalone router's with step 7,
   whose stage makes the `Signal` as an app's does, so `ClientIp` and `Upgrade` are on its list and
   the readers of what only an `App` makes (`Req`, `Nonce`, `ClientZone`, `LiveSince`, `Since`,
   `Violations`) are not.
4. A reader of credentials keeps the cache rule. The cache rule has no word, so every named
   stack keeps it and there is nothing to bound.
5. A middleware never runs without the deadline. A middleware is given the whole `Request`,
   so it can read a body or wait on another service where no bound on the handler's readers
   sees it, and whether a scope has one is the app's type, which a route's macro cannot see. So
   it is a refusal at startup: a route that says `without(deadline)` does not start where the
   app's middleware tuple, or that of any area or API around the route (each one that encloses
   it runs, not only the innermost), is not empty. The message names the route, the steps it
   would run without the deadline (the tuples' type names) and the two fixes: keep the
   deadline, or say `unstaged`, which means none of those steps runs for this route. As
   designed it had a third fix, `without(middleware)`, and a second stage, `cache_rule`; with
   neither a word, a named stack always runs its scope's middleware and keeps its cache rule,
   so the deadline is what is left to pair. A route without `error_pages`, `compression` or
   `allowed_origins` starts under middleware: what a middleware answers on such a route goes
   out with the stages that route keeps, its failure as the middleware made it where
   `error_pages` is named.
6. Outside an API, a stack without `deadline` is without `error_pages` too: naming `deadline`
   alone is the macro's error. The app's error page is a document drawn for who is asking (it
   takes `Req` and may take `Option<Caller<T>>`), and it answers a deadline; with the
   deadline gone and the page kept, it would be drawn for a request no stage bounds. This is
   also what holds the `Caller<T>` row outside an API: its refusal is that page. The rule is
   the scope's, not the reader's: the macro knows an API's module from `api =`, where
   `error_pages` does not exist and a failure is the floor's JSON, so in an API `deadline`
   stands alone. As designed it also tied `security_headers` and `cache_rule` to `error_pages`;
   those have no word.
7. A document keeps its stages: the `HtmlResponse` row of the answer table, and `Req`'s row.
   No word takes away a document's policy, which
   [design Choice 28](design.md#choice-fixed-stages) rules out: the security headers have no
   word, and `deadline` and `error_pages` are refused for a document by `KEEPS_STAGES`. A page
   may go without `compression`, which changes its bytes and not its policy.
8. The floor has one word, `same_origin`, held as guarantee 1 says, and one route, a relay that says
   `unchecked_origin`, beside `without(..)` and never in it or with it. `without(host)`, a word not in
   the list (the three that did not pass their gate among them, each with the reason), a word twice,
   a word its scope does not have, or `without()` with none, is the macro's error. When the app
   starts, the layers a route keeps are counted against the words that name one, which `same_origin`
   does not. No list can leave
   a route no stage while three stages have no word. `Router::of` takes the `Policy` that names
   the hosts and there is no constructor without one. The policy is all it knows of them: a
   router alone reads no `HOSTS`, so one whose policy names no host answers to `localhost` and IP
   addresses alone, and `Policy::from_env()` is how it is told to read `HOSTS` and `PROXIES`.
9. A route that names any word is held to the limits an `unstaged` route has at startup
   ([design Limit 12](design.md#limit-fixed-stages)): it is declared in the module of the
   innermost area or API whose prefix holds it, its parameter or catch-all cannot reach
   another area's or API's prefix, its path is routed by no other module and does not meet
   Corten's own. Otherwise `/{slug}` in the app's routes with `without(error_pages)` would
   answer `/shop` and skip that area's error page. The checks are the ones `unstaged` has,
   read for the named routes as well, each message naming the words. A relay that says
   `unchecked_origin` is held to them but one: its parameter or catch-all may reach another prefix,
   as `/{*rest}` before an old server does, and each request is held to its scope instead.
10. A router without `App` serves only what needs no app, by an allow list: a routes module
    that says `standalone` (an API's: a page needs the app's nonce, error pages, runtime and
    assets) requires `stage::Standalone` of every handler's arguments, the table's "Served
    alone" column, and an answer the answer table says is served alone (not a document, a live
    stream, a feed or a relay). `Router::of(policy)` takes only such a module
    (`.api(prices::api)`, the function `App::api` takes, with the same `Api` settings). Where an
    API is served is in its type, `Api<P, K = App>`: only a `standalone` module's `api` function
    is generic over `K`, and `Router::of` gives an `Api<P, Alone>`, so a module without the word
    does not compile there, nor a route added by hand (`Api::route`), which nothing has checked.
    An MCP endpoint is taken by a method of its own, `Api::tools`: its handler is Corten's and takes
    only the request and a `Caller`, and the method takes the tools, not their `Methods`, to which a
    program could add a handler.
    An API's middleware is not held to the list: it is given the whole request, after the checks.
    `Caller<T>` is on the list: an API that authenticates by token needs it, and `Identify`
    reads the state, not the app. An `App` mounts a `standalone` module as any other. A
    router served alone has none of the app's own paths (`/health`, `/corten`, `/favicon.ico`), and
    a path no route has is the API's JSON `404` wherever it is. It reads nothing from the
    environment (`HOSTS`, `PROXIES`, `CORTEN_DEV`). An `Api` that
    sets no deadline or body limit takes the app's, and served alone there is no app to take
    them from, so `Router::of` starts from the defaults `App::new` has (30 seconds and
    2 MiB): no API served alone runs without a deadline it did not ask to remove.

Doctests, in `corten::stage`: `unstaged` beside `without`; a body reader without `deadline`, in an
API and outside one, and an app's own extractor of the whole request there; an action whose
reader needs a stage its route names (each handler is held to the words, not the `get` alone);
each word that is not one
(`security_headers`, `cache_rule`, `middleware`, `host`), a word twice and
`without()`; `error_pages` in an API and `allowed_origins` outside one; `deadline` alone
outside an API (guarantee 6); each reader the two traits refuse that a handler can name
(`Signal`, `ClientIp`, `Option<ClientZone>`, `Nonce`, `Req`, `Upgrade` and `LiveSince` against
`deadline`; `Caller<T>`, `Req`, `Upgrade` and `LiveSince` against `error_pages`), and the
`KEEPS_STAGES` assertion for a page, with passing examples beside them, among them `post`, `put`,
`patch`, `delete`, `trace`, `any` and a named post, and a body reader that keeps `deadline`; and
`same_origin` on a `get`, a `get` with a `post`, a `put`, an `any`, a tool, in an API's module and in
one with a caller, and with `Option<Caller<T>>`, `HeaderMap`, the whole `Request` and an app's own
extractor,
beside one that compiles. In `corten::stage::UncheckedOrigin`, `unchecked_origin` with a `HeaderMap`, a
`ClientIp`, an extractor of the app's own, no `RelayRequest`, a `post`, a `without(..)`, and
`relay = ..`, beside one that compiles.
In `corten::stage::Standalone`,
guarantee 10's: each reader off the list, an app's own extractor with and without the trait, and one on
an `unstaged` route; a document, a live stream, a feed, a relay and a switch or a document, each from a
handler that takes nothing; a module without the word, a route added by hand and the word without
`api =`; beside two modules that both an `App` and a router alone take, one of them with routes that
switch. Guarantees 5 and 9 are startup refusals, each with a test in `tests::words` that the
app does not start, and one that a route with the other words starts under middleware.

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

Its routes are an API's, with no middleware and no allowed origin. As designed its words were
`deadline`, `middleware`, `security_headers`, `cache_rule`, `compression` and
`allowed_origins`; of those, step 5 made `deadline`, `compression` and `allowed_origins` words,
and the last saves nothing where the API names no origin. So the composition this section
designed (its routes without `security_headers` and `cache_rule`, which took the baseline answer
from 391 bytes to an estimated 185) is not available, and step 5 corrected it here:

| Route | Goes without | Keeps beyond the floor |
|---|---|---|
| `GET /pipeline` | `unstaged` | Nothing |
| `GET` and `POST /baseline11`, the body a `String` | `compression` | Every other stage: its handler reads a body, so it keeps the deadline |
| `GET /delay/{ms}` | `compression` | Every other stage: its handler waits, so it keeps the deadline |
| `GET /json/{count}` | `deadline`, where its handler answers at once | Every other stage: compression, which the compressed profile asks for |
| `POST /echo`, the body `Bytes`; `GET`, `POST` and `OPTIONS /spec`; `GET` and `POST /spec/headers` | `compression`, and `deadline` where none of the route's handlers reads a body | Every other stage |

Every route keeps the floor and the stages that have no word: the security headers and the
cache rule, so every answer keeps the lines the stages give it today, less `Vary` on a route
without `compression`. The entry has no middleware, so guarantee 5 refuses nothing.

HttpArena's validation reads `Content-Type` on the text and JSON routes, `Content-Encoding` on
the compressed profile, `Allow` on `OPTIONS /spec` and the echoed headers, and no other line
(`http-arena/HttpArena@dad3e5792d`). The baseline answer is 391 bytes at `628589f586`
(measured), against 103 for the same answer from ntex 4.12.1 (measured); the design's 185 is
gone with the two words, and the bytes stay what the default stages send. The maintainer
decided the floor's lines stay ("Do what keeps it standard", 2026-12-11), since Corten cannot
see from a route whether a browser reaches it and an answer a browser sniffs or runs is what
the floor is for.

Whether a composition is HttpArena's Standard is HttpArena's to say, and has not been asked.
Its rule (`http-arena/HttpArena@dad3e5792d`): "Non-default configuration is allowed only if the
framework's official production deployment guide recommends it", and not allowed are
"Undocumented flags found by reading framework source code", "Experimental or unstable options
that trade safety for speed" and "Settings that disable buffering, validation, or error
handling". The guide's section for an API behind a gateway (step 8) recommends going without
`compression` where the gateway compresses, and does not recommend going without `deadline`. With
the words step 5 kept, what a route of the entry could name takes no protection off: `compression`
changes the bytes and nothing a browser is told, and `deadline` on a handler that answers at once
ends nothing it would have ended. Step 8 still asks before the entry moves, and asking waits for the
maintainer. Until HttpArena has answered, the entry keeps the default stages and `/pipeline` its
`unstaged`.

## Protocol handoff without `App`

This section answers
[#3048 Design protocol handoff for standalone Server](https://github.com/corten-run/corten/issues/3048).
Like the rest of the page it is a design. Steps 1, 2 and 5, the stop path, switches and the
tunnel's handler, and step 4's switches with no `App` are built
([Handoff steps](#handoff-steps)), and the standalone `Server`,
which is a `Server` given a tower service, still refuses `CONNECT`; "today" below is the commit
named at the end of this paragraph. A `Server` given an `App` or
the `Router` taken out of one is not standalone in this page's sense: it serves them on the
app's connection ([Built beside the steps](#built-beside-the-steps))
([design Limit 13](design.md#limit-protocol-switch)). File and line references are all at
`1c6cdb6586`, a bare file name being under `crates/corten/src/`, and tests are named by
their function in `crates/corten/src/tests/`.

Handoff is where a connection stops being HTTP and its socket goes to the app's code: a `101`
to an `Upgrade` offer (a WebSocket, a relayed switch, a protocol of the app's own) or a `2xx`
to `CONNECT` (a tunnel). The pull request that added `Server`
([#3046 Serve a tower service on Corten's HTTP/1 connection without an App](https://github.com/corten-run/corten/pull/3046))
took handoff out for the two reasons the issue records: its prototype admitted a tunnel by a
second rule beside the router's endpoint, and the work it handed a socket to could outlive the
server that accepted it, with nothing to tell it when a custom stop future resolved.

### The rule

A socket leaves HTTP on a `Server` only as it does under `App`. Four things happen, each by
one party, and `Server` adds none of its own:

1. The connection offers. It notes, for one request, that its socket may be taken: an
   HTTP/1.1 `GET` with an `Upgrade` line whose `Connection` names `upgrade`
   (`h1/head.rs:453`, `h1/head.rs:478`, `h1/head.rs:492-493`, `upgrade.rs:615-622`), or an
   HTTP/1.1 authority-form `CONNECT` (`h1/head.rs:484-491`, `upgrade.rs:596-600`). The offer
   rides in the request's extensions as a type no app can name (`upgrade.rs:334`,
   `upgrade.rs:457`) and is closed when the connection drops it (`upgrade.rs:642-646`).
   Under `App` today the tunnel offer is made only where the connection's `tunnels` setting
   is on (`h1/head.rs:486`). It is off by default (`app.rs:624`), and `App::connect` alone
   sets it, in the call that registers the endpoint (`app.rs:1102-1103`). A `Server` builds
   its connections from its own settings (`app.rs:884`) and has no endpoint to set it with.
   So by this design the setting goes, and there is one rule: every connection, an `App`'s
   and a `Server`'s, makes the tunnel offer for every HTTP/1.1 authority-form `CONNECT`,
   whatever is behind it. On a `Server` that costs each such `CONNECT` an `Arc<Offer>` and
   the extension that carries it (`upgrade.rs:596-600`), and every `CONNECT` the marker that
   it came over the wire (`h1/head.rs:485`), which the router's host check and the access
   event read (`security.rs:2296-2300`, `access.rs:79`) and a `Server`'s request does not
   carry today (`security.rs:2827`). On an `App` with no endpoint, whose `CONNECT` carries
   the marker already, it costs the `Arc<Offer>` and its extension on a request the app
   then refuses and closes behind. Step 3 counts both.
2. Corten's router admits. A switch is admitted by the `Upgrade` reader, which holds the
   request to what a write is and reads the deadline stage's policy context to do it
   (`upgrade.rs:156-172`). A tunnel is admitted at the router's one authority-form endpoint,
   after the floor's checks and the app's middleware (`router.rs:1313-1326`,
   `router.rs:105-108`, `upgrade.rs:389-409`).
3. The handler claims. `Upgrade::websocket`, `Upgrade::switch` or `upgrade::tunnel` leaves
   the work with the offer, and nothing is spawned (`upgrade.rs:279-307`,
   `upgrade.rs:418-432`). Step 5 gives a tunnel the shape a switch has: the endpoint's
   admission is a value the handler is given, and the claim is that value's method.
4. The connection commits. The work starts only when the final answer, after every layer,
   still carries this request's claim (`upgrade.rs:605-612`, `upgrade.rs:624-628`), the
   request's end is proven and the head is flushed (`h1.rs:1983-2057`, `h1.rs:2773-2781`,
   `app.rs:3276-3278`).

So a tower service with no Corten router in it does not take a socket, on two grounds of
different strength:

1. A tunnel, by the types. `upgrade::tunnel` is public, and it claims only for a request that
   carries the mark of admission and an offer in its admitted state (`upgrade.rs:423-426`).
   The endpoint alone makes both (`upgrade.rs:400-407`), and the mark is a type no app can
   name (`upgrade.rs:327-331`). Without them the call answers `501` (`upgrade.rs:452`), and a
   `2xx` the service writes itself is the closing `501` (`h1.rs:2005-2010`). From step 5 the
   claim is a method of a value the endpoint passes to its handler and no extractor makes,
   so the ground is the compiler's alone: such a service is never given one.
2. A switch, by a check at run time. The `Upgrade` extractor is public (`extract.rs:176`,
   `upgrade.rs:124-138`), so such a service can call it, and what refuses it, today and once
   a `Server` makes the offer, is the missing deadline context, a `500`
   (`upgrade.rs:161-164`). That is not a compile-time guarantee, and it has a limit: a
   `Signal` that an `App` in the same process staged, put into the request's extensions,
   would pass the check, and the switch would then be held to that app's origins. It takes
   code written to do it.

There is one framing check for a tunnel (`upgrade.rs:371-384`), and it runs in one place,
the endpoint. `Server` stays what
[design Choice 25](design.md#choice-axum-router) calls it, the other side of the router's
seam, with no policy of its own.

### What each protocol gets

What `App` does today is what the design keeps, but for the three things it changes on
both connections: the commit's answer to a `101` that carries no switch (row 4), the offer
made with no setting (row 5) and the shape of a tunnel's handler (step 5). The last column
is `Server` once the
[steps](#handoff-steps) land; "as `App`" means through a Corten router in the service, which
before step 7 is `app.router()` (`app.rs:1826`).

| What arrives | Under `App` today | On `Server` today | On `Server` by this design |
|---|---|---|---|
| 1. An HTTP/1.1 `GET` with `Connection: upgrade` and an `Upgrade` line: a WebSocket, a relayed switch, a protocol of the app's own | The connection makes this request's offer. A route that takes `Upgrade` is held to what a write is (`403` from another site's page); its handler registers the work; the work starts for the final `101` that still carries this request's `Switch` and selection, once the request's end is proven and the head is flushed. A route that does not take `Upgrade` answers as for any `GET` | No offer is made, so it is an ordinary `GET`. A route that takes `Upgrade` answers `400` | As `App` |
| 2. The same with `Upgrade: h2c` | An offer like any other. Nothing in Corten speaks HTTP/2, so the request is answered over HTTP/1.1 unless a route of the app's own takes the offer | An ordinary `GET` | As `App`. Corten never switches a connection to HTTP/2 itself |
| 3. An `Upgrade` line on HTTP/1.0, or on a method other than `GET` | No offer and no effect | The same | Unchanged |
| 4. A `101` that commits no switch (a service or a layer wrote it) | An empty `500` and close where the request made an offer or was HTTP/1.0; on HTTP/1.1 with no offer, the head as written and close | Always an empty `500` and close | The same answer, from one rule on both: the only `101` a connection sends is a committed switch, and every other is the empty `500` and close at the commit. `App` takes the stricter rule and `Server`'s own answer check goes (step 2, a break for `App`) |
| 5. `CONNECT host:port` on HTTP/1.1 with no content framing | Without `App::connect`, `501` from the host check. With it, the router selects the tunnel endpoint after the syntax and same-origin checks and the app's middleware; the endpoint admits; the handler authorizes the destination and claims with `upgrade::tunnel`; only the final `2xx` that still carries the claim opens the tunnel. A `2xx` without it, or any `101`, becomes a closing `501`. Another status is sent and the connection closes | `501` before the service is asked | As `App` with `App::connect`, the offer made for every such `CONNECT` with no setting ([The rule](#the-rule), item 1). A service with no router is asked, as a tower layer around an `App` is today; nothing it answers opens a tunnel, and the connection closes behind its answer: a `2xx` or a `101` becomes the closing `501`, as under `App`, and another status is sent |
| 6. `CONNECT` whose target is not `host:port` (no port, a path, an absolute URL, `*`), or with a missing or malformed `Host` | `400` at the host and target check, before a handler runs | `400` before the service is asked | Unchanged |
| 7. `CONNECT` with a nonzero `Content-Length`, a `Transfer-Encoding` the parser takes (a coding it does not support is the parser's `501` first), or `Expect: 100-continue` | `400`, or `417` for the expectation, at the endpoint, after policy and middleware, from the framing as it came over the wire as well as the headers a layer passed on. Without `App::connect`, the `501` | `400` or `417` before the service is asked, by the same function | As `App`: the endpoint's refusal, in the endpoint's place |
| 8. `CONNECT` on HTTP/1.0 | No offer. A `2xx` or `101` to it is replaced by an HTTP/1.0 `501` | `501` before the service is asked | As `App`: never a tunnel |
| 9. `Expect: 100-continue` on an HTTP/1.1 request with content | `100 Continue` when the handler first asks for the body, and nothing if it answers without asking. No effect on HTTP/1.0. The connection acts on no other expectation | The same code | Unchanged. This is not a handoff |
| 10. `Expect: 100-continue` on a request that then switches | A `101` while the client still waits for its `100` is replaced by an empty `400` and close; no late `100` is sent. Without content framing the switch needs none | No switch | As `App` |
| 11. The HTTP/2 client preface (prior knowledge) | The complete preface closes the connection with no HTTP/1 answer; a partial one waits for the rest | The same parser | Unchanged. There is no request, so nothing could admit a handoff |
| 12. TLS, and HTTP/2 by ALPN | The handshake is a step of the app's own before HTTP (`serve_wrapped`, `serve_wrapped_with`), counted and timed as the connection. The step owns the IO before HTTP begins, so what it does there is the app's own code, before any request and outside the rule. Corten never sees ALPN: the guide has the app's configuration offer `http/1.1` alone, and a client that negotiates `h2` anyway meets row 11. A handed-off `Stream` is the step's IO with the bytes already read in front, so a switch or tunnel reads and writes through TLS | The same step (`Server::serve_wrapped`, `Server::serve_wrapped_with`), and no handoff | As `App` |
| 13. HTTP/2's extended `CONNECT` (RFC 8441) | Not supported: no HTTP/2 connection exists to carry it | The same | Unchanged |

Where each row is held today:

1. Row 1: `h1/head.rs:492-493`, `upgrade.rs:156-202`, `upgrade.rs:279-307`,
   `h1.rs:2016-2036`, `h1.rs:2773-2781`; on `Server`, `h1.rs:846-847` and `h1.rs:956-960`
   make no offer and `upgrade.rs:179-184` answers the `400`. Tests:
   `an_upgrade_route_switches_for_its_own_origin_and_refuses_other_sites`,
   `a_switch_starts_only_after_a_successful_flush`,
   `every_split_or_truncation_delivers_only_bytes_past_a_whole_request`,
   `public_server_ignores_upgrade_offers_and_refuses_service_switches`.
2. Row 2: the same code; the `h2c` case of
   `public_server_ignores_upgrade_offers_and_refuses_service_switches`;
   [design Limit 14](design.md#limit-http1).
3. Row 3: `h1/head.rs:492`; `docs/guide/app.md:295`.
4. Row 4: `h1.rs:2016-2019`, `h1.rs:2038-2044`, `app.rs:921-936`;
   [design Choice 78](design.md#choice-own-http1). Tests:
   `a_101_with_another_requests_marker_of_either_kind_is_refused_on_both_connections`,
   `public_server_refuses_a_service_switch_after_reading_a_body`.
5. Row 5: `h1/head.rs:484-491`, `security.rs:2560-2570`, `app.rs:1090-1105`,
   `router.rs:1313-1326`, `upgrade.rs:389-453`, `h1.rs:1986-2010`; on `Server`,
   `security.rs:2834-2837`. Tests:
   `a_tunnel_runs_after_host_and_app_policy_and_holds_its_connection_permit`,
   `a_success_without_this_requests_acceptance_is_refused_even_after_admission`,
   `a_tower_layer_cannot_accept_a_tunnel_in_place_of_the_endpoint`,
   `public_server_refuses_connect_without_dispatch`.
6. Row 6: `security.rs:2545-2561`, `security.rs:2825-2833`. Tests:
   `connect_target_forms_with_and_without_a_body`,
   `public_server_refuses_connect_without_dispatch`.
7. Row 7: `upgrade.rs:371-399`, `security.rs:2834-2837`; the parser's `501`,
   `h1/head.rs:86-87` and `h1/head.rs:460`. Tests:
   `a_tunnel_endpoint_refuses_framing_before_the_handler_on_both_connections`,
   `public_server_a_transport_refusal_drains_after_the_idle_watch_expires` (in `h1.rs`).
8. Row 8: `h1/head.rs:486`, `router.rs:1317`, `security.rs:2834-2837`;
   `docs/guide/app.md:299-300`. Test:
   `only_http11_authority_form_reaches_a_registered_tunnel_endpoint`.
9. Row 9: `h1/head.rs:454`, `h1/head.rs:464-466`, `h1.rs:1491-1503`;
   `docs/guide/app.md:295`, `docs/guide/app.md:329-331`.
10. Row 10: `h1.rs:2020`; `docs/guide/app.md:3411-3419`. Tests:
    `switching_needs_a_complete_body_and_a_continue_if_expected`,
    `a_bodiless_switch_needs_no_continue_on_either_connection`.
11. Row 11: `h1.rs:921-929`, `h1/head.rs:88-89`, `h1/head.rs:114`. Tests:
    `only_cortens_connection_waits_for_the_rest_of_an_exact_preface`,
    `a_split_unfinished_head_and_a_split_preface_keep_their_refusal`.
12. Row 12: `app.rs:782`, `app.rs:813`, `app.rs:3248-3266`, `upgrade.rs:632-638`;
    `docs/guide/app.md:1281-1303`. Tests:
    `a_step_before_http_is_counted_and_timed_as_the_connection`,
    `a_switched_connection_after_a_step_counts_against_max_connections`.
13. Row 13: [design Limit 13](design.md#limit-protocol-switch);
    [design Choice 25](design.md#choice-axum-router) (`docs/design.md:1715`).

The last columns of rows 5 and 7 are where the design changes what a service with no router
sees: a `CONNECT` with a well-formed target reaches it, whatever its framing, where today the
transport answers `501`, `400` or `417`. It already sees an authority-form target on a `GET`
(`docs/guide/app.md:1331-1332`), and what it answers is safe on the wire: a `2xx` becomes the
closing `501`, and so does a `101` (with `Server`'s own answer check gone by step 2, row 4,
the commit is what meets it), anything else is sent, and the connection closes behind each
(`h1.rs:1986-2010`). Why the
transport does not keep its refusals is under
[Not chosen for handoff](#not-chosen-for-handoff), items 3 and 4.

### What the floor still guarantees

1. A request that asks for handoff is a request, and through a router it meets
   [the floor](#the-floor) before anything can admit it: the host check (a `CONNECT`'s `Host`
   must be valid, and its target is not held to the server's names, `app.rs:1090-1095`,
   `security.rs:2560-2573`), the same-origin check on a `CONNECT`, which is a write, and a
   panic answered `500` with nothing started
   (`an_error_or_panic_after_registering_a_switch_stays_http_on_both_connections`). A
   refusal the router makes goes through its stages as any answer does. One the connection
   makes at the commit replaces the answer's head and is empty, with
   `Cache-Control: private, no-store` alone (`upgrade.rs:359-366`).
2. A switch is a `GET`, which the floor's same-origin check does not cover, so the `Upgrade`
   reader holds it to what a write is (`upgrade.rs:157-172`). That is why its row in the
   [reader table](#readers) keeps `deadline`: the check reads the stage's context, and without
   it the reader answers `500` (guarantee 3).
3. The committed `101` or `2xx` goes out with no content and no framing field
   ([design Limit 13](design.md#limit-protocol-switch);
   `a_committed_101_goes_without_a_body_or_framing_alike_on_both_connections`,
   `a_connect_answered_with_a_length_is_sent_without_it`).
4. Past the handoff nothing of the floor applies: the bytes are not HTTP. What remains is the
   connection's: the socket holds its place under `max_connections` until the callback drops
   the `Stream` (`watch.rs:260-272`), a blocked write is still held to the send timeout, and
   the header timeout and the deadline are gone
   (`the_stream_keeps_its_permit_and_send_timeout_but_not_http_timeouts`). And the callback's
   `Signal`, [below](#the-stop-path).
5. On `Server` a complete head waits for the service's `poll_ready`, and a head still waiting
   at the stop or the idle expiry is answered `503` (`h1.rs:2518-2557`). An offer held that
   long starts nothing. A tower permit belongs to the call and its answer, whose body the
   commit discards (`h1.rs:2008`), not to the socket, so a service's own concurrency limit
   does not count handed-off work and `max_connections` does (reasoned; step 2 tests it).
6. A service with no router has the transport's checks alone (framing, the target and the
   authority's syntax, `docs/guide/app.md:1329-1333`) and no handoff.

### The stop path

Handed-off work is a task of the app's on a socket the server no longer drives. Under `App`
it is told of shutdown through its own `Signal` and is not waited for
([design Limit 13](design.md#limit-protocol-switch)): the signal reads the process's drain
(`signal.rs:131-143`, `signal.rs:499-501`, `signal.rs:598-605`, `signal.rs:618-625`), which
`corten::shutdown_signal()` starts (`lib.rs:1284-1334`) and every public way to serve an `App`
stops on (`app.rs:2224`, `app.rs:2265`, `app.rs:2299`, `app.rs:2351`). A `Server` takes any
`stop` future, and one that is not `shutdown_signal()` stops that server without starting the
process's drain (`app.rs:727-732`), while the per-core workers its connections may run on are
the process's, "so work a handler spawns can outlive its server" (`app.rs:2721-2722`). That is
the gap the issue names. The contract:

1. A handed-off callback's `Signal`, and every clone of it, aborts with `Abort::Shutdown` at
   the first of two events: the process's drain, as today, or the stop of the server that
   accepted its connection, which is that server's `stop` future resolving or its serving
   future being dropped.
2. Under `App` the two are one event, so nothing an app sees changes but one case: a serving
   future dropped without a shutdown, where before step 1 only the HTTP connections closed
   (`a_server_dropped_without_a_shutdown_closes_its_connections`) and handed-off work was not
   told.
3. The work is told, not waited for and not cut, as under `App`. `Server::shutdown_grace`
   bounds calls and writes in progress (`app.rs:723-725`), and a handed-off socket is
   neither. The server's future returns without the callback: a connection's task ends where
   it starts the work (`app.rs:3276-3278`), and the listener waits only for those tasks
   (`app.rs:3186-3192`). The socket closes and its place under `max_connections` is given
   back when the callback drops the `Stream`. So handed-off sockets can outlive the future
   `Server::serve_on` returns, and a server started after it has a limit of its own that
   does not count them (reasoned: the place is held in the server that accepted the socket,
   `watch.rs:260-272`).
4. A switch committed while its server drains still starts, with a `Signal` that has already
   aborted, as a late start under `App` sees a drain that has begun
   ([design Limit 13](design.md#limit-protocol-switch)).
5. There is no second hook: no handle on `Server`, no stop future passed to the callback and
   no new `Abort`. A tunnel once stopped on a public future of its own, and
   [#3172 Give CONNECT tunnel callbacks their own shutdown Signal](https://github.com/corten-run/corten/pull/3172)
   (`d2618b4a73`) took that away for the one `Signal`
   ([#2953 A CONNECT tunnel stops on a new public corten::draining() future, not the corten::Signal a protocol switch's work gets, so a hijacked socket has two shutdown hooks](https://github.com/corten-run/corten/issues/2953)).

How the signal learns of the stop is the code step's. What it may spend is not:

1. A request that does not hand off, and a connection that never does, stay inside
   [design Choice 76](design.md#choice-counted-or-measured)'s budget with no allocation more.
   A connection's task already holds its server's stop, a receiver that reports a stop sent
   and a server gone alike (`app.rs:3206`, `app.rs:3337-3360`), and still holds it where it
   starts the work (`app.rs:3276-3278`), so the stop travels with the socket. This bound
   first read `nothing`, estimated from reading the code. Step 1 counted what is true: 8 to
   10 instructions on a request whose signal is dropped, and 7 to 37 in all on a connection
   of Corten's own HTTP/1.1 that answers one request and closes (the step's record, below).
2. No task for a handed-off connection, and no subscription until code waits, which
   [design Limit 13](design.md#limit-protocol-switch) promises today.
3. `Signal::is_aborted` and `Signal::reason` stay checks that do not wait
   (`signal.rs:588-605`), and they see the server's stop as they see the drain.
4. A request's `Signal` does not grow: its state is packed so that one more byte would cost
   every request eight (`signal.rs:172-179`). If it must, that is a change to the request
   path, read the measured way ([CONTRIBUTING.md](../CONTRIBUTING.md#pull-requests), item 2).
5. What gives is the handoff. A handed-off signal is the same state as a request's
   (`signal.rs:499-501`), and none of its fields is the stop's. It leaves `write`, `callers`,
   `marked`, `found` and `shared` unused (`signal.rs:145-208`), so the code step may find
   the stop a place among them; if it does not, with item 4 held, the stop is kept beside
   the state. This bound first allowed the handoff one allocation more and the cases that
   do not hand off nothing. Step 1 chose the other way, because a rise in allocations is a
   miss under [design Choice 76](design.md#choice-counted-or-measured) whatever the
   instructions are, and instructions inside its budget are not: the handoff allocates
   nothing more (the kit's `switch-own`, counted), every request pays the few instructions
   of item 1, and the rest of the cost is the work's own, where it asks: a wait on its
   signal allocates once, and a check takes the signal's lock and loads its server's
   channel once, about 10 ns where a request's check is 1.2 to 1.6 ns (measured, below).

As step 1 built it: the connection's task gives the work the receiver it heard its server's
stop on, where it starts the work. The receiver travels in the stream's own allocation, so
the starter takes the one argument it took before, and the work's signal takes it from there
as the work starts and keeps it in the place it keeps its values (`found`): in place, so the
handoff is a move with no allocation, lock or shared counter, and in the list under a type
of Corten's own once the callback's code keeps a value of its own there, so its lookups
neither find it nor lose it. The handoff takes no lock to ask whether the stop has begun:
the connection says whether its task had heard it, and then the work is given a signal that
has aborted and keeps no receiver, as is work on a connection a worker took from its queue
at shutdown, whose task is told of the stop only at the grace. Otherwise the receiver handed
over has not seen the stop, so `Signal::is_aborted` and `Signal::reason` read the process's
drain and then whether the receiver's channel changed or its sender is gone: the signal's
own lock and one load, with no write to anything the server's sockets share, where reading
the channel's value took a lock they all share and cloning the receiver to read it wrote
counters they all share. `Signal::aborted` waits on the two, in a box (an allocation for
each wait of handed-off work), since held in place the two waits made the future of every
wait on a signal 344 bytes where it was 128 (a debug build, Linux on x86-64, measured at
`da85123b9d` and on this step). Work that waits in a loop keeps one wait across it, as the
guide's WebSocket example and the `Upgrade` example do. An app meets all of this in one case
until step 2: its serving future dropped while the process goes on.

### The smallest API

Corten is before 1.0, so a step breaks an app where the API that results is clearer or
smaller, and says so ([What the design breaks](#what-the-design-breaks)).

1. `Server` gets no method and no type, and loses a check of its own. Its connection makes
   the upgrade offer `App`'s makes (`h1.rs:846-847` and `h1.rs:956-960` are where it makes
   none) and, from step 3, the tunnel offer every connection then makes (item 1 of
   [The rule](#the-rule)). The commit is `App`'s too: a `101` is sent only as this request's
   committed switch, and every other is the empty `500`, or to a `CONNECT` the closing
   `501` (`h1.rs:2009-2019`). For that to be one rule, `App` gives up sending a `101` that
   answers no offer as it was written (`h1.rs:2038-2044`), and `Server` its answer check
   (`app.rs:921-936`), in step 2.
2. `Signal`, `Abort`, `Stream`, `Upgrade` and `SwitchOr` keep their signatures.
   `Abort::Shutdown` keeps its name, and its meaning for a task's signal and for work a
   handler finishes (`signal.rs:95-97`, `task.rs:43-45`). The stop path changes one clause
   of it, the one for a switch's or a tunnel's callback: that signal aborts when the server
   that accepted its connection stops, or the process drains. The change is in its
   documentation and theirs.
3. Before step 7 the only router was `app.router()`. Served by a `Server` it has the app's
   `Policy`, its stages and the endpoint `App::connect` registered (`app.rs:1826`,
   `router.rs:1021`), and none of the app's connection settings, `tunnels` among them
   (`app.rs:731-732`, `app.rs:884`). Today the transport answers its `CONNECT` with `501`
   first; were that refusal alone removed, the endpoint would be there and the offer not,
   and every tunnel would still be the closing `501` (`h1.rs:2009-2010`). Step 2 makes its
   switches work and step 3, with the offer every connection then makes, its tunnels, with
   no new name.
4. A `standalone` module may take `Upgrade` and answer `Switch`, or `SwitchOr<A>` where `A` is
   served alone. The reader's check needs the allowed origins and the HTTPS setting from the
   deadline stage's context (`upgrade.rs:161-168`), the two the floor's check on a write reads from
   the `Policy`. The page's step 7 makes that context: a router alone has an `App`'s stages, with
   its `Policy`'s origins and HTTPS setting on the signal.
5. One name, and only when an app needs it: `.connect(handler, state)` on
   `Router::of(policy)`, taking what `App::connect` takes by then (item 6), with
   `App::connect` built through it as [Naming a stack](#naming-a-stack), item 6, has `App`
   built through the router's constructors. `App::connect` serves a tunnel today, so the
   name waits for an app that needs one with no `App`.
6. A tunnel's handler is given what the endpoint admitted, in step 5. Today a tunnel is the
   one handoff with a shape of its own: `App::connect` takes a closure over the whole
   `Request` (`app.rs:1096-1099`, `router.rs:99-104`), and the claim is a free function,
   `upgrade::tunnel(&mut req, run)`, that any code can call on any request and that answers
   an untyped `Response`, or `501` at run time where the endpoint did not admit the request
   (`upgrade.rs:418-453`). A switch has the other shape: a value that is the admission, a
   method of it that is the claim, and `Switch` as the answer. The design gives a tunnel
   that shape:
   1. `upgrade::Connect` is what the endpoint admitted. It is not a reader. It implements
      no extractor trait, has private fields, and is passed as the handler's first
      argument, as `App::error_page` passes `Failure` (`app.rs:1332-1346`,
      `page.rs:1378-1408`). So a route cannot ask for one and nothing but the tunnel's
      handler is ever given one.
   2. `connect.tunnel(run)` returns `corten::Result<Switch>`: the `Switch` that claims the
      socket for `run`, the `FnOnce(Stream, Signal)` a switch's is, or the `501` that
      `upgrade::tunnel` answers today where the request carries no offer
      (`upgrade.rs:452`). `connect.authority()` is the authority of the request's URI as
      the endpoint was given it, after the app's middleware, which is what a handler reads
      today (`docs/guide/app.md:3453`). It is not a copy from the wire: that would have to
      be stored in the offer, and is not made.
   3. `App::connect(handler, state)`, as `App::error_page(page, state)` is: an async
      function of the `Connect` and then readers of the request's parts, with the state
      they read (`()` for none). The state is what lets `Caller<T>` compile, since it needs
      `T: Identify<S>` (`caller.rs:590`); the endpoint runs inside the app's stages
      (`router.rs:1323-1325`), so the readers have their context. A `CONNECT` has no
      content, so a reader of the body is not accepted, as the error page's is not
      (`page.rs:1368-1377`). The handler answers anything that is an answer, and it must be
      `Clone`, as a route's and the error page's are (`handler.rs:369`, `page.rs:1378`),
      which today's closure need not be (`app.rs:1098`).
   4. A `Connect` is made whenever the endpoint admits, offer or none. The endpoint admits a
      request no connection parsed, with the framing checked from its headers
      (`upgrade.rs:389-409`), and that is how a test drives the handler through
      `app.router()` with no socket: its `407` and its `403` are answered, and a claim is
      the `501` of item 2. That stays. `App::test`'s client does not reach the endpoint
      today, since what it can address is a route, a page's post or a local path, none of
      them authority-form (`testing.rs:173-202`), and the step leaves that as it is.
   5. `upgrade::tunnel` is removed. `Switch` is then the one answer that hands a socket
      off, a `101` or a tunnel's `2xx`.

   What this buys is one shape and a guarantee, not less to write or fewer names. The claim
   is the compiler's: it can be written only where a `Connect` is given
   ([What is refused, and when](#what-is-refused-and-when), item 4). The surface is not
   smaller: a function goes, and a type and the bound `App::connect` names, as
   `ErrorPageFn` is `App::error_page`'s, come. The handler is not shorter either. The
   guide's proxy ([CONNECT tunnels](guide/app.md#connect-tunnels)), as the step would rewrite it:

   ```rust,ignore
   use corten::{http::{header, HeaderMap, IntoResponse, StatusCode}, prelude::*, time::timeout, upgrade::Connect};
   use std::{net::SocketAddr, time::Duration};
   use tokio::{io::copy_bidirectional, net::TcpStream};

   fn proxy(upstream: SocketAddr, authorized: fn(&HeaderMap) -> bool) -> App {
       let relay = move |connect: Connect, headers: HeaderMap| async move {
           if !authorized(&headers) {
               return (StatusCode::PROXY_AUTHENTICATION_REQUIRED,
                       [(header::PROXY_AUTHENTICATE, "Basic realm=\"relay\"")]).into_response();
           }
           if connect.authority().as_str() != "peer.example:443" {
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

   It is the length it was, and three things in it are no better than today. The `407`
   with its challenge is still a response built by hand, since an `Error` carries no
   headers (`upgrade.rs:82-83`). Each answer is still converted by hand, since the five are
   of different types. And the `HeaderMap` reader copies the map (`handler.rs:259-266`),
   where the closure borrowed the request's; an app that identifies its client with
   `Caller<T>` pays no copy, and that is the reader the state is for.

   Built as step 5, with these names, and the guide has this example. One thing came out better
   than this: `upgrade::SwitchOr<A>` holds the tunnel or a refusal `A` of one type.

No header, wire format or file format of Corten's own is added: the `101`, the `2xx` to
`CONNECT`, `100 Continue`, `417` and `501` are HTTP's, so
[design Rule 10](design.md#rule-standard-formats) asks for no Choice.

### What is refused, and when

When the crate compiles:

1. A `Switch` is made only from an `Upgrade` (from step 5, or from a `Connect`: item 4),
   and an `Upgrade` only by its extractor, which is the admission: both have private fields
   (`upgrade.rs:75-80`, `upgrade.rs:900-904`), and the two constructors take the `Upgrade`
   by value (`upgrade.rs:228`, `upgrade.rs:269`).
2. Code outside the crate cannot make the offer, a tunnel's mark of admission or the marker
   a commit is checked against (`upgrade.rs:327-334`, `upgrade.rs:457-467`,
   `upgrade.rs:479-480`). Whether it is given an `Upgrade` is not the compiler's: that is the
   check at run time under [The rule](#the-rule).
3. In a `standalone` module, `Upgrade`, `Switch` and `SwitchOr<A>` compile, but for an `A` that is not
   served alone (a page, a relay), by guarantee 10's doctests and `tests::words`.
4. From step 5, a tunnel's claim is made only from a `Connect`, which has private fields,
   implements no extractor trait and is passed to one function, the handler `App::connect`
   registers. A route whose handler takes a `Connect` does not compile, since nothing can
   fill the argument, and no other code is given one: the claim on a request the endpoint
   did not admit, which compiles today and answers `501` (`upgrade.rs:452`), has nothing to
   be written with. This is stronger than item 1, whose `Upgrade` any handler may ask for
   and is refused at run time. Step 5 adds two `compile_fail` doctests: a route that takes
   `Connect`, and a tunnel's handler that takes a reader of the body. A `2xx` that carries
   no claim is still a status the handler chose, so it stays the commit's to refuse.

At startup, nothing new. `Server` is given a tower service and cannot see whether a router is
in it. `App` has one setting today that has to agree with its router, `tunnels`, and keeps
the two together by setting both in `App::connect` (`app.rs:1102-1103`). Behind a `Server`
nothing could, so the design takes the setting away, from both: every connection makes the
tunnel offer (item 1 of [The rule](#the-rule)), and nothing is left to get wrong. The TLS
configuration is the app's: an ALPN list that offers `h2` is invisible to `Server` and shows
only as connections closed at the preface (row 11).

For a request, in the order it meets them:

1. The transport, before the service is asked: a head that is not HTTP/1.x (the HTTP/2
   preface closes; the rest are the parser's `400`, `431`, `414` and `501`,
   `h1/head.rs:108-116`); an HTTP/1.1 request with no `Host`, a malformed `Host`, or a
   `CONNECT` target that is not `host:port`, `400` (`security.rs:2825-2833`); and a service
   not ready by the stop or the idle expiry, `503`.
2. The floor: `421`, a cross-site write's refusal, and `501` for a `CONNECT` where the router
   has no endpoint (`security.rs:2560-2570`).
3. Admission. The `Upgrade` reader: `403` from another site's page, `400` for a request that
   does not ask or asks badly, `500` without the stage's context (`upgrade.rs:32-42`,
   `upgrade.rs:156-202`). The
   endpoint: `400` for content framing and `417` for an expectation (`upgrade.rs:371-399`).
4. The handler's own refusal (a `407`, a `403`), sent as it is. Behind a refused `CONNECT`
   the connection closes (`h1.rs:1987-1997`).
5. The commit, one rule on both connections from step 2. A `101` without this request's
   switch is an empty `500` and close, whether or not the request made an offer. A `2xx` to
   `CONNECT` without this request's claim, or any `101` to it, is a closing `501`. A valid
   switch whose request's end is not proven, or whose client still waits for a `100`, is an
   empty `400` and close (`h1.rs:2005-2046`). A head that cannot be flushed starts nothing
   (`a_stalled_switch_flush_times_out_without_starting_work`).

### Handoff steps

Each is a pull request of its own, and steps 1 to 4 land in that order. Steps 1 and 2 need
nothing from [the page's own order](#the-order-it-is-built-in) and are built now. Step 3,
and the `.connect` of step 4, wait for an app that needs a tunnel with no `App`; the rest of
step 4 is built, after the page's step 7. Step 5 changes `App`'s own tunnel API, needs
none of the others and is built now, before step 3 and the `.connect` of step 4, so neither
is built on the shape it replaces. A step whose changelog note is marked breaking starts it
with `**Breaking:**` ([CONTRIBUTING.md](../CONTRIBUTING.md#pull-requests)); what each
breaks is under [What the design breaks](#what-the-design-breaks).

The issue does not close with step 2. Two of the four tests it names, invalid framing and
unclaimed success, are tunnel tests and land with step 3, so
[#3048 Design protocol handoff for standalone Server](https://github.com/corten-run/corten/issues/3048)
stays open for the tunnel half, or is split and that half given an issue of its own. A step
that waits does not keep this page either. When the page's other steps have landed, the pull
request that removes the page writes what is still unbuilt into
[design Limit 13](design.md#limit-protocol-switch), as what would lift it, and moves step 3
and the `.connect` of step 4, which are all that remain by then, as they are written here
to the issue that stays open for them.

1. The stop path: a handed-off `Signal` learns its server's stop. It adds no name, and it
   has a surface: an `App` whose serving future is dropped now tells its handed-off work
   (item 2 of [The stop path](#the-stop-path)). So the step carries a changelog note, marked
   breaking, and rewrites what says such a signal aborts at the process's drain:
   [design Limit 13](design.md#limit-protocol-switch)'s paragraph on the callback's own
   `Signal` state, the documentation of `Switch`, `Stream`, `upgrade::tunnel` and
   `Abort::Shutdown` (`upgrade.rs:898-899`, `upgrade.rs:1005-1007`, `upgrade.rs:416-417`,
   `signal.rs:95-97`), the comment on the state a handed-off signal starts in, which says
   only the process's drain can abort it (`signal.rs:130`), and the guide's paragraphs on a
   switch's and a tunnel's callback (`docs/guide/app.md:3361-3364`,
   `docs/guide/app.md:3489-3492`). Tests, on an
   `App` served with a stop of the test's own (`app::run`, as
   `a_switched_connection_counts_against_max_connections_until_it_closes` serves one), for a
   switch and for a tunnel, on the caller's runtime and with `per_core`: the stop resolves
   with no process drain, and the callback's `Signal` aborts with `Abort::Shutdown` for code
   that waits and for a clone asked after the callback returned; the serving future is
   dropped, the same; a second server in the process that has not stopped, whose callbacks
   stay unaborted; a switch committed during the drain, which starts aborted; stop with an
   open socket, where the server's future returns inside its grace without the callback, and
   then, when the callback drops the `Stream` after the server has returned, the socket
   closes, its permit under `max_connections` is released and the clock's thread ends
   (`watch.rs:59-60`); `handed_off_work_observes_process_drain` unchanged; and a test that
   asserts the size of `Signal`'s state, which nothing asserts today. The test's reference
   connection is given the same stop (`app.rs:3180`), so the tests that hold the two
   connections equal still do, and one stop test runs on it
   (`the_reference_connection_tells_the_work_it_handed_off`). Reading: counted. The cases
   that do not hand off (the kit's `close-own` and `closing-drain-own`, and `get`,
   `unstaged` and `pipeline`) inside
   [design Choice 76](design.md#choice-counted-or-measured)'s budget, allocations and idle
   live bytes unchanged, with the future sizes `router::tests::staged_page_future_sizes`
   asserts and the size the connection's task records (`app.rs:3225`) unchanged. Estimated
   before the step was built, and not what it counted (the record below, and bounds 1 and 5
   under [The stop path](#the-stop-path) as they now read): no instruction on a request that
   does not hand off, and `switch-own` as the case that may move, by up to one allocation
   and its instructions for each handoff; the step records what it counts. If a
   request's `Signal` or a connection's task grows, the step is read the measured way.

   That condition was met, so the step is read the measured way. The task of a standalone
   server's connection grew by eight bytes (1,240 to 1,248 optimized, in a task cell of
   1,408 both ways), and the handed-off stream's transport from 88 bytes to 104
   ([CONTRIBUTING.md](../CONTRIBUTING.md#pull-requests), item 2, kind 3); and neither a wait
   nor a check on a handed-off signal is run by any case of the kit (kind 5). A request's
   `Signal` and the task of an `App`'s connection did not grow. No cycles were read, so
   the step's cost in time is not known. What follows records the counts and the sizes, which
   the maintainer accepted without cycles on 2026-12-27, the count at +0.54% with them
   ([#3761 Tell handed-off work of its own server's stop](https://github.com/corten-run/corten/pull/3761)).

   Built. Counted with the kit on one host, this step (`89dcdb2155`) against `e07cb29764`,
   instructions a request as the median of five windows of 1,000: `switch-own` 33,959 to
   34,088 (+129, +0.38%; +0.35% and +0.33% counted twice more, and +0.54% in a fourth count
   whose windows spread 485 and 423 instructions where the other counts' spread 15 to 48)
   with 28 allocations on both, so the handoff allocates nothing; `close-own` 18,041 to
   18,048 (+0.04%; +0.13%, +0.10% and +0.11% counted three times more); `closing-drain-own`
   21,343 to 21,362 (+0.09%; +0.19%, +0.09% and +0.18%), beside a spread of 27 to 65
   instructions in the base's own windows, so it bounds a change under 0.5%; `get` 11,949 to
   11,958 (+0.08%), `unstaged` 9,744 to 9,746, `pipeline` 8,515 on both, with every
   allocation count unchanged. The step's code before its check and its flag changed
   (`ae2978bb8d` against `8938c1ca35`) read `switch-own` +0.37%, +0.41% and +0.34%,
   `close-own` +0.13%, +0.21% and +0.16% and `closing-drain-own` +0.06%, +0.12% and +0.08%,
   and `1037130d48` against `e07cb29764` read `switch-own` +0.38% twice and `close-own`
   +0.08% and +0.16%, with no allocation count moved in either. So cases that do not hand
   off moved, inside [design Choice 76](design.md#choice-counted-or-measured)'s budget,
   which is what bound 1 under [The stop path](#the-stop-path) now says. A request whose
   signal is dropped pays 8 to 10 instructions, since the code that drops a signal's values
   has a variant more and is a call where it was laid out in its caller; a connection on
   Corten's own HTTP/1.1 that answers one request and closes pays 7 to 37 in all over nine
   counts (`close-own`), the rest of it for what its task carries to the handoff. The
   simpler form, the stop in a cell of its own, costs a handoff an allocation, which the
   budget counts as a miss. The state a `Signal` allocates is the size it was (asserted now,
   136 bytes in a release build without zones), and so is the future of a wait on one (128
   bytes), which is why a handed-off signal's wait is kept in a box. The task of a
   connection with no step is the size it was, 1,024 bytes optimized, the bound
   `a_connection_task_fits_a_block_of_1024_bytes` holds it to: an earlier head of this step
   kept a flag in the task and read 1,032, which failed that test in the hosted release job.
   The task of a standalone server's connection is 1,248 bytes where it was 1,240, in a task
   cell of 1,408 both ways, for the note of whether it still holds the receiver (sizes the
   compiler printed for an optimized build of a small program, not the library's own test
   build). An `Option` emptied at the handoff needs no such note and kept that task at
   1,240, but read `switch-own` +0.48%, +0.51% and +0.47% (`13de25b0e0`), at the budget's
   edge, and was not kept. An earlier head kept the stop in an allocation of its own and
   asked at the handoff whether it had begun: `switch-own` then read +1.05% with 29
   allocations (`bc4929d639` against `05e5461ee7`, three windows), over the budget, and was
   not landed. A later one read the channel's value where the work asked, under a lock every
   socket of a server shares, and the one after it cloned the receiver for each check, which
   writes counters they all share. Measured in the library itself, an optimized build,
   tunnels one `App` handed off with one thread checking each signal 3,000,000 times, three
   rounds, on one shared 32-CPU host: a check is 10.3 to 10.5 ns with one thread and 10.1 to
   11.6 ns with eight as kept, where the form that cloned (`86d029ee64`) was 26.7 to 26.8 ns
   and 398 to 422 ns, and main's own check is 1.2 to 1.6 ns (the reviewer's reading, in the
   library too). Threads that ask clones of one signal at once share its lock: 482 to 525 ns
   a check with eight in a tight loop (the reviewer's reading, an upper bound). Measured by
   the step's reviewer in a program apart, with the code copied into it: a check about 34 ns
   and about a microsecond with eight threads for the form that read the value; a new wait
   polled once, 139 to 157 ns with one allocation of 320 bytes, against 42 to 45 ns with
   none before. Whether a connection was taken at shutdown is read from the flag that closes
   it after its answer (`unkept`): a head kept it in a bit of its own, on the reading that a
   request's unread body sets the flag too. It does, but it ends the connection with it, and
   a connection that has ended commits no switch
   (`a_switch_with_an_unread_body_starts_unaborted_or_is_refused`), so the bit was dropped.
2. Switches on `Server`, and one rule for a `101`. The standalone connection makes the
   upgrade offer and commits a helper's `101`; a service with no router that calls none of
   Corten's helpers sees no difference. The commit becomes the same on both connections:
   `App`'s answers a `101` that carries no switch with the empty `500` where the request
   made no offer too, in place of the head as written (`h1.rs:2038-2044`), and `Server`'s
   answer check goes (`app.rs:921-936`). Two changelog notes, both marked breaking: a
   Corten router behind a `Server` now switches, where `Server` is documented to ignore
   upgrade offers and never send a `101` (`app.rs:634`) and a route that takes `Upgrade`
   answers `400`; and an `App` handler's own `101` to a request that offered no switch is
   now an empty `500`. Before it, a pull request of its own adds the kit's first cases served
   through `Server`, a `get` through a tower service and a `get` through `app.router()`, so
   this step has a base to read against: no case under `bench/request-cost` serves through
   `Server` today (searched at `1c6cdb6586`). Tests: the switch cases of
   `tests/h1_switch.rs` and `tests/server.rs` held again with the app's router served as a
   `Server` serves it (the origin refusal, a `101` with another request's marker, a replaced
   or dropped `Switch`, the WebSocket accept and subprotocol, the body and `100 Continue`
   rules, the flush before the start, the split and truncated requests, a switch behind
   sixteen answers); `public_server_ignores_upgrade_offers_and_refuses_service_switches` and
   `public_server_refuses_a_service_switch_after_reading_a_body` unchanged, a service's own
   `101` still the empty `500`, now the commit's; on an `App`, a handler's `101` to a
   request with no `Upgrade` line, and to one whose method is not `GET`, answered the empty
   `500` and closed, with the reference connection's answer recorded as a difference where
   it differs; a head with an offer answered `503` at the stop, starting
   nothing; the tower permit released when the answer is returned while the socket keeps its
   place (`public_server_releases_a_tower_permit_before_the_socket_finishes_draining` beside
   it); step 1's stop tests on a `Server` with a custom stop; a switch over a wrapped step;
   and a service with no router that calls the `Upgrade` extractor on an offered request,
   which gets the extractor's `500` with nothing started (ground 2 of
   [The rule](#the-rule)). Reading: counted. The two `Server` cases must not move against
   their base, nor `App`'s cases, none of which answers a `101` of its own; a switch through
   `app.router()`
   on a `Server` is new, has no base and is recorded. Benefit: none a request. The guide's
   "Serve without an app", what [design Limit 13](design.md#limit-protocol-switch) says of
   `Server` and [design Choice 78](design.md#choice-own-http1)'s standalone paragraphs are
   rewritten here, and `Server::serve_on`'s documentation says that handed-off sockets
   outlive the future it returns and are outside the `max_connections` of a server started
   after it. The one rule for a `101` rewrites what says an `App` sends a bare `101` as its
   head and closes: [design Choice 78](design.md#choice-own-http1), the guide's protocol-switch paragraph
   (`docs/guide/app.md:3403-3404`), its access-log paragraph, where "a `101` sent as such"
   is then only a committed switch (`docs/guide/app.md:571-575`), and the comment on the
   commit's arm (`h1.rs:2038-2039`).

   Built. The standalone connection reads a head as `App`'s does, so it keeps the offer while
   the head waits for the service, and its answer check is gone. A `101` that commits no
   switch goes through the one commit on both connections. On HTTP/1.0, which has no switch,
   the encoder puts the empty `500` in its place as before, now on a standalone connection too,
   so that one answer there has no `Cache-Control` line where it had one. The access event of
   every `101` travels with the answer to the connection, which writes it with the status it
   sends, and is written with the router's own status if a service around the router drops it.
   37 of the switch tests in `tests/h1_switch.rs` run a second time with the app's
   router a tower service on a `Server` (`behind_a_service`).

   Reading: counted, `3fd35f1782` against `eaa42406a7`, instructions a request, medians of five
   windows. `server-tower-get` 6,740 to 6,631 (-1.62%), its answer check gone; the 14 other cases
   read are lower too, by 0.02% to 0.33%, and `get-10-log-own` by 2.78% and two allocations, since
   an HTTP/1.0 request no longer carries a marker for the access log. The kit has no case for two
   requests, read with copies of it. A WebSocket switch through a router in a tower service costs
   34,967 and 29 allocations, where `switch-own` on `App` costs 34,120 and 28; the base refused it.
   An offer that nothing takes (`Upgrade: websocket` to a service with no Corten router, answered
   `200`) costs 9,529 where it cost 8,176, 1,353 more (+16.5%), and 7 allocations where it made 3:
   the connection now makes the offer, as `App`'s does, before it can know that no route takes it.
3. Tunnels on `Server`, and one rule for the offer. The transport's `CONNECT` branch goes
   (`security.rs:2834-2837`), and the `tunnels` setting with it: every connection makes the
   tunnel offer for every HTTP/1.1 authority-form `CONNECT` (item 1 of
   [The rule](#the-rule)). Built when an app needs a tunnel with no `App`. Its changelog
   note is marked breaking, since a service with no router now receives a well-formed
   `CONNECT` where the transport answered `501`, `400` or `417` without asking it. An `App`
   sees no change in what it answers: with no endpoint its `CONNECT` is still the host
   check's `501`, byte for byte, so the setting's going needs no note. Before it, a pull
   request of its own adds the kit's case that can see the `Server` half, a `CONNECT` to a
   service with no router on a `Server`, which is the transport's `501` today. The kit's
   `connect-tunnel-own` and `connect-portless-own` serve an `App` with no handler
   (`bench/request-cost/README.md:80-81`) and make no offer today; from this step they do
   wherever the target parses as an authority, so they are the base for the `App` half.
   Tests, the four the issue names first. Invalid framing: the cases of
   `public_server_refuses_connect_without_dispatch`, where a bad target or `Host` is still
   `400` with no dispatch, and a nonzero `Content-Length`, a `Transfer-Encoding` and an
   `Expect` get the endpoint's `400` and `417`, byte for byte what the same router answers
   in an `App` (`a_tunnel_endpoint_refuses_framing_before_the_handler_on_both_connections`).
   Unclaimed success: a handler that answers `2xx` without claiming, a layer that replaces
   the success, a claim reused for another request, a tower layer that answers `2xx` in the
   endpoint's place and a service with no router that answers `200`, each the closing `501`
   with no callback run
   (`a_success_without_this_requests_acceptance_is_refused_even_after_admission`,
   `a_tunnel_callback_does_not_run_if_a_layer_replaces_the_success`,
   `a_connect_acceptance_cannot_be_reused_for_another_request`,
   `a_tower_layer_cannot_accept_a_tunnel_in_place_of_the_endpoint`,
   `unadmitted_connect_success_and_refusal_both_close`). Stop with an open socket: step 1's
   test on an open tunnel under a custom stop. Release of the connection permit: held while
   the `Stream` lives, given back when it drops, and given back behind each refusal above
   (`a_tunnel_runs_after_host_and_app_policy_and_holds_its_connection_permit`). Also
   `per_core_serves_connect_tunnels_on_both_connections` and
   `connect_target_forms_with_and_without_a_body` through a `Server`. And two for a service
   with no router. Every answer it gives a `CONNECT` is sent with the status the design
   names and closes the connection: a `2xx` and a `101` as the closing `501`, a `404` and a
   `500` as written. That such a service cannot claim needs no test at run time: step 5 has
   landed by then, and a claim is written only from a `Connect`, which no service is given
   (ground 1 of [The rule](#the-rule), and step 5's `compile_fail` doctests). Also the
   `tunnels` cases of the parser's own test, which become
   one (`h1/head.rs:1373-1381`). Reading: counted. The routerless `CONNECT` case on a
   `Server` rises by what the design spends on it: the `Arc<Offer>`, its extension and the
   wire marker's extension each such `CONNECT` now gets, and the call to the service where
   the transport answered alone. The two `App` cases rise by the `Arc<Offer>` and its
   extension on a `CONNECT` the app then refuses (estimated: one allocation and its
   instructions). The step records both counts, and no other case may move. A tunnel
   through `app.router()` on a `Server` is new, has no base and is recorded.
4. A router served alone hands off: item 4 of [The smallest API](#the-smallest-api), with
   the page's step 7, and item 5 when an app needs it. Tests: guarantee 10's doctests,
   rewritten; a `standalone`
   module's WebSocket answering the same bytes mounted in an `App` and served alone; a
   cross-site switch refused alike in both. Reading: counted, as step 7's. It adds what did
   not compile before, so its note is not marked breaking.

   Built (2026-12-30), but for item 5. `Upgrade` implements `stage::Standalone`, and what an answer
   is served alone by is a hidden `const` of `Answer`, `STANDALONE`: what keeps no stage, unless the
   type says otherwise, which `Switch` and `SwitchOr<A>` do and the wrappers forward.
   `KEEPS_STAGES` could not say it, since a switch still keeps `deadline` and `error_pages` on a
   route that names words. An answer type of the app's own that wraps a switch says
   `KEEPS_STAGES = false` to be served alone, as any other of the app's own does. Nothing that runs
   changed: the two are read when the crate compiles, and a router alone had the stage, the origins
   and the connection's offer from the page's step 7.
5. A tunnel's handler is given what the endpoint admitted: item 6 of
   [The smallest API](#the-smallest-api). `Connect` and its `tunnel` method,
   `App::connect(handler, state)`, and `upgrade::tunnel` removed. Its changelog note is
   marked breaking and shows the handler before and after. Rewritten with it: the guide's
   tunnel section and example ([CONNECT tunnels](guide/app.md#connect-tunnels)) and its line on moving from
   raw hyper upgrades ([Corten's own connection](guide/app.md#cortens-own-connection));
   [design Choice 78](design.md#choice-own-http1), where a success with no acceptance is
   "the handler never called `upgrade::tunnel`"; and the
   documentation of `App::connect` (`app.rs:1090-1095`), of `Switch`, which says it is a
   `101` from an `Upgrade` (`upgrade.rs:884-899`), of `SwitchOr`, whose other arm is "the
   request did not ask to switch" (`upgrade.rs:970-971`), and of `Stream`, which names
   `tunnel` (`upgrade.rs:1003-1007`). `Connect` is not a reader, so the reader table
   [above](#readers) gets no row; the answer table's `Switch` row says it answers a route
   that took `Upgrade` or the tunnel's handler. This step and step 1 both touch what is
   said of a tunnel callback's `Signal` (`upgrade.rs:416-417`), and may land in either
   order: whichever lands second works on what the first left, so step 1 after this one
   rewrites that sentence on `Connect::tunnel`, and this step after step 1 carries the
   rewritten sentence there. Tests: every caller of `upgrade::tunnel` and of the closure
   rewritten to the handler, their answers on the wire unchanged byte for byte: the tunnel
   cases of `tests/h1_switch.rs` (the framing refusals, the unclaimed and replaced
   success, the claim reused for another request, the permit, `per_core`), those of
   `tests/server.rs`, `tests/h1_fuzz.rs` and `tests/h1_outcomes.rs`, and the access-log
   test that registers a closure (`log.rs:896-905`). New: the two `compile_fail` doctests
   ([What is refused, and when](#what-is-refused-and-when), item 4); a handler that takes
   `Connect` and then `Caller<T>`, with its state; a handler driven through `app.router()`
   with no connection, answering its `407` and `403` and, for a claim, the `501`; and a
   handler that answers `2xx` without claiming, the closing `501`. Reading: counted. The
   kit has no case that opens a tunnel, so the step adds one on `App` in a pull request
   before it, as steps 2 and 3 do, and holds it inside
   [design Choice 76](design.md#choice-counted-or-measured)'s budget, with
   `connect-tunnel-own` and `connect-portless-own` unchanged. Estimated from reading: the
   endpoint already runs inside the stages (`router.rs:1323-1325`), so the readers have
   their context, and what the handler adds over the closure is the extraction of its
   arguments, a copy of the headers where it takes `HeaderMap` among them.

   Built, before step 3 and step 4. The handler is any function of a `Connect` and up to six
   readers of the request's parts (`upgrade::ConnectFn`), a trait of its own: its first argument
   is not a reader, and no later one may read the body, as a route's `Handler` lets the last do.
   `Connect` holds the offer itself, so the state between admission and claim is gone from the
   offer. A `Connect` dropped unclaimed leaves the offer open until the connection drops it with
   the final answer, as before, so a layer that sends one request to the endpoint twice still
   gets one claim at most. One refusal is new: a `CONNECT` whose target middleware took off the
   request is a closing `400`, since a `Connect` always has an authority; before, the handler ran
   and found none. The `407` is the handler's own, from `Option<Caller<T>>` or the headers: a
   `Caller<T>` that finds nobody is a server's `401`.

   Reading: counted, `2a4a3940c7` against `ff40655cbd`, instructions a request, medians of 21
   windows: `tunnel-own` 22,166 to 22,094 (-0.32%), `connect-portless-own` 18,385 to 18,459
   (+0.40%), `switch-own` 34,351 to 34,347, `close-own` 18,142 to 18,204 (+0.34%), the last three
   with windows that differ by 600 to 2,000 on one build. Of five windows: `connect-tunnel-own`
   18,044 to 18,036, and `get`, `post`, `unstaged` and `server-tower-get` unchanged to the
   instruction. No allocation more or fewer; a tunnel makes 29.

### Decided in review

The first draft of this section left five questions open. The review of
[#3331 Design protocol handoff for the standalone Server](https://github.com/corten-run/corten/pull/3331)
answered them on 2026-12-14, and the text above is written to the answers:

1. Whether a service with no router is asked about a well-formed `CONNECT`, or the
   transport keeps its `501` behind a setting. It is asked, with no setting. That lands only
   with step 3, with its changelog note and a test that every answer such a service gives a
   `CONNECT` closes the connection.
2. Whether tunnels on `Server`, and `.connect` on a router served alone, are built now.
   No: when an app asks.
3. Whether a tower service with no Corten router may ever take a socket. No, on the two
   grounds under [The rule](#the-rule), the second with its limit.
4. Whether a server's stop waits for handed-off work or cuts it. Neither: the work is told,
   not waited for and not cut. `Server::serve_on`'s documentation says that handed-off
   sockets outlive the future it returns and are outside the `max_connections` of a server
   started after it (step 2), and step 1 asserts that the permit, the socket and the
   clock's thread are released when the `Stream` drops after the server has returned.
5. How the signal learns of the stop. Left to the code step, inside the bounds under
   [The stop path](#the-stop-path), whose item 5 says which of them gives.

### What the design breaks

Corten is before 1.0, and the maintainer said on 2026-12-14 that a design step may break an
app, the more so where the API gets better for it. The section, and the parts of the page it
touches (the page's steps 6 to 9, `Router::of(policy)`, `standalone`, `.connect`, `Server`'s
builder, `Signal` and `Abort`), were read once for a shape kept only because changing it
would break an app, and for an API a break would make clearer or smaller. Five changes came
of it, each with what it replaces:

1. A tunnel's handler is given what the endpoint admitted (step 5, breaking).
   `upgrade::Connect` as the handler's first argument, `connect.tunnel(run)` answering
   `Switch`, and `App::connect(handler, state)` with readers of the request's parts after
   it. It replaces `App::connect`'s closure over the whole `Request` and the free function
   `upgrade::tunnel(&mut req, run)`, which is removed. A socket is then handed off one
   way, a value that is the admission, its method the claim and `Switch` the answer, and a
   tunnel's claim can be written nowhere but in its handler. It is not a smaller surface
   and the handler is no shorter (item 6 of [The smallest API](#the-smallest-api)).
2. One rule for a `101` (step 2, breaking for `App`). The only `101` a connection sends is
   a committed switch. It replaces two rules: `App` sending a handler's `101` as written
   where the request made no offer, and `Server` replacing every `101` in a check of its
   own, which goes. A `101` to a request that asked for no switch tells the client of a
   protocol that will not be spoken, so the stricter rule is the one both keep.
3. One rule for the tunnel offer (step 3, not a break). Every connection makes it for every
   HTTP/1.1 authority-form `CONNECT`. It replaces the `tunnels` setting, which only
   `App::connect` could set and a `Server` could not. No app names the setting and no
   answer changes; the price is an allocation on a `CONNECT` that an `App` with no endpoint
   refuses, counted by the kit's two cases.
4. A `Server`'s service is asked about `CONNECT` (step 3, breaking), and a Corten router
   behind a `Server` switches (step 2, breaking). They replace the transport's `501`, `400`
   and `417` before the service, and `Server` ignoring upgrade offers. Both were in the
   design already; their notes are now marked.
5. `Abort::Shutdown` on a switch's or a tunnel's callback means that the server which
   accepted its connection stops, or the process drains (step 1, breaking). It replaces
   that clause's process drain: an `App` whose serving future is dropped now tells its
   handed-off work. What the reason means for a task's signal and for work a handler
   finishes does not change (`signal.rs:95-97`, `task.rs:43-45`).

Kept, each on its merits and not for an app's sake:

1. `Server` gets no method, type or setting for handoff. It cannot see inside its service,
   so anything it were told could only disagree with what is there.
2. `Server`'s stop stays a future. `corten::shutdown_signal()` is one, and so is anything
   else an app waits on; a `Signal` in its place would need a second way to say "until the
   process is told to stop".
3. The callback keeps `(Stream, Signal)`, and `Abort` gets no variant for a server's stop.
   `Signal` is how every piece of lasting work is told to stop, and the work does the same
   thing for a server's stop as for the process's.
4. Told, not waited for and not cut. A handed-off socket has no end a server can know, so
   a wait is bounded only by a timeout, which is a cut; and only the app's code can end
   its own protocol cleanly, which is what the signal is for. An app that wants a bound
   sets one around its callback. That holds for `App` as for `Server`, so neither changes.
5. `.connect` on a router served alone waits for an app that needs it, and `App::connect`
   stays beside it: a name nobody uses is surface, and `App` is the default composition of
   what the router has ([Naming a stack](#naming-a-stack), item 6).
6. The transport's `400` for a `CONNECT` target that is not `host:port`, or for a bad
   `Host`, stays in front of the service: it is the request line's syntax, checked for
   every request.
7. The `Upgrade` reader's check for its stage's context stays a `500` at run time. A
   switch is a route's, so its admission has to be something a route can ask for, which a
   tunnel's need not be; the extractor trait is public so that a handler can name it, and
   the page's guarantee 3 already puts a reader's missing context there.
8. When this was decided the page's steps 6 to 9, `Router::of(policy)` and `standalone` were not
   built, so nothing in them was kept for an app's sake. Handoff changes one thing in them: the answer
   table's `Switch` row, which step 5 rewrites.

### Not chosen for handoff

1. Admission at the transport, which the first prototype had: two rules to hold equal, and
   a tower service could then take a socket with no host check and no origin check in front
   of it.
2. A public claim for a service with no router (a call that takes the socket from any
   request). A switch from a browser is held to what a write is, and a service with no
   `Policy` has no origins to hold it to; a tunnel's admission would be a second rule again.
3. A setting on `Server` that turns handoff on, with the transport's `501` kept where it is
   off. It would keep a `CONNECT` from a service with no router, at the price of two places
   that have to agree: a router with an endpoint behind a `Server` not told would answer
   `501` to every tunnel, and neither the compiler nor startup can see it, since `Server`
   cannot see inside its service. That is the failure `App`'s own `tunnels` setting would
   bring to a `Server` if it were carried over as it is: `App` holds it and the endpoint
   together in one call (`app.rs:1102-1103`), and a `Server` has no such call. Values 4 puts
   such a mistake before a request, and with the offer always made there is none to make.
   Nor is the setting kept for `App` alone: it would be a second rule for the same request,
   carried through every connection to save an allocation on a `CONNECT` that is refused.
   The price is the offer's allocation on every `CONNECT` a connection is sent, which step
   3 counts.
4. The transport's `CONNECT` refusals kept in front of a router that has an endpoint: the
   framing check would then run in two places, and before policy and middleware where
   `App` runs it after them.
5. A second shutdown hook, or a new `Abort` for a server's stop: the work does the same
   thing for either reason.
6. Waiting for handed-off work at the stop, or cutting its socket at the grace, on `Server`
   or on `App`. The reasons are under [What the design breaks](#what-the-design-breaks),
   kept item 4, and they are not the cost: cutting would not be costly to build, since a
   handed-off socket's reads already consult the connection's watch (`watch.rs:303-321`).
   Doing either on `Server` alone would also be a second way to stop. What a server is
   left with instead is under [Decided in review](#decided-in-review), item 4.
7. A task for each handed-off connection that watches the stop.
8. Handing a connection that opens with the HTTP/2 preface to a service's own HTTP/2
   server, or offering `h2` or RFC 8441: no request exists to admit, and HTTP/2 is
   [design Choice 25](design.md#choice-axum-router)'s to reopen
   ([design Limit 14](design.md#limit-http1)). A `serve_wrapped` step owns the IO before
   HTTP begins and may do with it what it likes; that is the app's own code before any
   request, outside the rule, and nothing here makes it a handoff.
9. A page of its own for this design: [Revisit when](#revisit-when), item 8, would move both
   to a directory, and step 7 already depends on it.
10. `upgrade::tunnel` kept beside `Connect`, for the apps that call it: two ways to claim a
    tunnel, one of them checked only at run time. Nor `Connect` as a reader, as `Upgrade`
    is: any route could then ask for one and be refused `501` for each request, where a
    first argument cannot be asked for at all. Nor a refusal when the route is mounted,
    through a hidden constant on the reader traits as `__FILLED` is (`handler.rs:86-87`,
    `handler.rs:568-570`): it would be later than the compiler and one more constant on
    every reader, where the first argument needs neither.
11. An answer type of a tunnel's own beside `Switch`: both hand the socket to a callback
    with the same arguments, and a route's `SwitchOr<A>` already says "this, or an answer".
12. `Server`'s stricter rule for a `101` kept beside `App`'s looser one: two answers to the
    same mistake, and a check in `Server` that `App` does not have.

### What handoff stands on

In the kinds [design.md's Choices](design.md#choices) use, the one most likely to move first:

1. Bet: an app that needs handoff with no `App` serves a Corten router (an API with a
   WebSocket), not a tower service of another kind; no app has asked for a tunnel with no
   `App`; handed-off work selects on its `Signal`, as the guide tells it to
   (`docs/guide/app.md:3486-3492`); a tunnel's handler needs nothing of the request that
   its `Connect` and a reader of the request's parts do not give it, and a copy of the
   headers where it reads them is a price an app accepts for the guarantee; no app relies
   on a handler's own `101` going out where the client offered no switch. None is measured,
   and the handler's shape is built (step 5) but no app has used it.
2. Platform: a `101` ends HTTP on the connection and a `100` asked for comes before it
   (RFC 9110 7.8, 10.1.1); a `2xx` to `CONNECT` makes the connection a tunnel and the request
   has no content (RFC 9110 9.3.6); the target is authority form (RFC 9112 3.2.3); a refused
   `CONNECT` closes (RFC 9931 section 8); the WebSocket handshake (RFC 6455 4.2). Each as
   the code and [design Choice 78](design.md#choice-own-http1) cite it; none was read again
   for this page. That a server does not switch to a protocol the client did not offer is
   RFC 9110 7.8's MUST NOT, read for step 2 on 2026-12-29. So is what the same section says of
   HTTP/1.0, whose `Upgrade` line a server MUST ignore.
3. Reasoned: admission in one place cannot disagree with itself; a tunnel's admission is a
   type a service cannot name, so it cannot forge one; a switch's admission is a check at
   run time, the deadline stage's context (`upgrade.rs:161-164`), which a service with no
   router lacks unless it is handed an `App`'s `Signal` on purpose, so that half holds
   against a mistake and not against code written to pass it; the server's stop is already
   at the point of handoff, so telling the work costs a request nothing; with the tunnel
   offer always made there is no setting to get wrong; a value that no extractor makes
   and only the tunnel's handler is passed cannot be asked for by a route, so a claim made
   from it cannot be written anywhere else.
4. Value: Values 5 (one way to hand off, for a tunnel as for a switch; one rule for the
   offer and one for a `101`; one hook to stop); Values 6 (no new concept on `Server`, a
   name only when an app needs it, and a setting fewer; the tunnel's handler is not a
   smaller surface, a function going and a type and a bound coming); Values 4 (a tunnel's
   claim outside its handler fails to compile, and what cannot be checked before a request
   is left with nothing to check); and correctness and security before the rest, which
   keeps the router's admission in front of every socket.

### Revisit handoff when

1. An app needs to take a socket from a tower service that has no Corten router: items 1
   and 2 of [Not chosen for handoff](#not-chosen-for-handoff) are then weighed against a
   public admission that carries its own origin rule.
2. A service with no router is found to mishandle the `CONNECT` it is newly given (step 3):
   the transport's `501` returns, behind the setting item 3 of
   [Not chosen for handoff](#not-chosen-for-handoff) describes.
3. An app needs a tunnel with no `App`: step 3 and `.connect` are built.
4. The stop path cannot be had inside its bounds: `Signal` grows, a request that does not
   hand off pays, or a switch needs a task. The step is not landed and this section says
   so.
5. An app needs its server to wait for handed-off work, or to cut it at the grace.
6. Corten speaks HTTP/2 ([design Limit 14](design.md#limit-http1)): which transport gives a
   switched stream is decided again, as [design Choice 78](design.md#choice-own-http1)'s
   Revisit when already says.
7. Step 7 changes what a router served alone is given (its `Policy`, its context for a
   reader): item 4 of [The smallest API](#the-smallest-api) is read again.
8. A tunnel's handler needs something its `Connect` and a reader of the request's parts
   cannot give it, or step 5's tunnel case goes over its budget: the closure and
   `upgrade::tunnel` are then kept, and this section says so.
9. The offer on a `CONNECT` that an `App` with no endpoint refuses costs more than the
   setting it replaces is worth (step 3's count on the kit's two cases): the setting stays
   for `App`, and a `Server` still makes the offer always.
10. An app is found to rely on a handler's own `101` where the client offered no switch:
    the looser rule is weighed again, for both connections at once.

### Built beside the steps

Not a handoff step: what a `Server` is given. `corten::Serve`, which no app implements, is an
infallible tower service, an `App`, or the `Router` taken out of one. `App::server()` is the
server `serve` gives an app, and a router's error as a tower service is `RouterError`, a type
with no value, so that the three cannot overlap. An `App` given to a `Server` is served as
`serve` serves it, with a stop of the caller's own. A `Router` given to one is served on the
app's connection, with its routes' deadlines kept, none of the app's tasks, and no tunnel
offer: the connection refuses its `CONNECT` as it does a tower service's, before the router or
a layer around it has the request. What says that no tunnel is offered is then nothing a layer
can take off a request or leave behind on another task.

A router is `Clone` and may be on two servers at once, or on one after another. So what a
stop tells belongs to the server that accepted the request, not to the router: the work a
handler finishes, a kept page made again apart from its request, and a live stream or a
feed's open stream. A
connection is lent its server's number beside its peer's address (two bytes, in what was
padding: after the peer in the service and the request's future, and after the flags in
what a server gives each connection, so the connection's task is no larger), and they
ask by it for their server's work and stop: the streams once, as they are made. A
server given a router alone counts that work itself, tells it of its own stop and waits for
it; a server given the app uses the app's, as `serve` does. `serve`, `serve_on` and the
wrapped two take no number: their stop is the process's drain, which a stream hears by
itself, so a stream under them looks at the two bytes, finds no server, and pays for no
lookup and no wait of its own. A request a layer moved to
another task has no number there and falls back to the app's work, which a router's server
neither tells nor waits for. So does a request that outlives its server (its connection
is polled once more after the serving future is dropped, in a `select!` say). The channel each
connection hears its server's stop on holds the number, and a number is given to no second
server while anything holds it, so that request finds no server by its own and is not counted
with, or stopped by, the next. There are 32,767 numbers; the table of them takes 16 bytes for
each of the most that were held at once. A server that would start while all are held returns
an error from `serve_on` instead: without a number it could not tell its requests of its stop.

A stream does not wait on the server's one signal but on a copy its thread keeps. A thread
asks the table once for each server, and again after a server has returned, and the stop
aborts each thread's copy. With the one signal (`01d93d2f10`), every stream asked the table and
registered in places all workers share, and cost more with each worker. The cycles of
`GET /live`, a stream of one fragment, on a router's server with a stop of its own, against
`1970c8c130` before any of this:

| Per-core workers | One signal, `01d93d2f10` | A copy for each thread, `850adf7b09` |
| ---: | ---: | ---: |
| 1 | +4.24% | +0.78% |
| 2 | +3.68% | +1.07% |
| 4 | +6.24% | +0.54% |
| 8 | +12.59% | +1.25% |
| 16 | +6.79% | +0.52% |

Medians of 12 pairs, the three builds in turn on one host of 32 processors, one placement of
each build: a diagnostic, not a gate. Instructions are about 1% more in both. The first form of
the copies (`1f2130967a`), on another such host, read -1.95% to +0.53%.

What it took from the steps above. Of step 2, one half of the first of its two breaking
notes: a Corten router given to a `Server` switches, since it is served on `App`'s
connection, which made the offer and committed already, and its callback hears that server's
stop (step 1). A router inside a service on a `Server` switches since step 2, on the
standalone connection. Step 3 is as it was: no service on a `Server` is asked about a `CONNECT`.

Reading: measured. A router given to a `Server` changes connection, so its connection's task
and the service in it are other types (1,232 bytes to 1,024 optimized, in a task cell of 1,408
and of 1,152), and the router's routes, which every routed request of every app reads, hold
one pointer more, to what a server keeps of the app (`router::Dispatch`, 280 bytes to 288), as
does the allocation that holds an app's tower layer, after the layer's service
([CONTRIBUTING.md](../CONTRIBUTING.md#pull-requests), item 2, kind 3). The pull request
gives the counts and the cycles.

### Handoff last checked

1. 2026-12-14, the code and tests cited above, read at `1c6cdb6586`: the offer and the
   `tunnels` setting that gates a tunnel's, the admission, the claim and the commit; the
   public `Upgrade` extractor and its check for the deadline stage's context; the standalone
   transport's refusals and its answer check; the callback's `Signal`, its state and the
   process's drain; a server's stop, its connection tasks and the per-core workers; the wrap
   step, the `Stream`, its watch and the clock's thread; the kit's `CONNECT` cases. Nothing
   was run or prototyped for this section, and no reading was taken.
2. 2026-12-14, the issue, its two comments and the pull request that added `Server` (merged
   as `280189fc7d`), read on GitHub.
3. 2026-12-14, the RFC sections named under [What handoff stands on](#what-handoff-stands-on),
   as the code and `docs/design.md` cite them at `1c6cdb6586`; not read again.
4. 2026-12-14, for [What the design breaks](#what-the-design-breaks), read at `1c6cdb6586`:
   every use of the `tunnels` setting; the commit's arm for a `101` that answers no offer
   and `Server`'s answer check; `App::connect`, the endpoint that calls its closure and the
   stages the router runs it in; `upgrade::tunnel` and its callers in the tests; the
   `Handler` trait; `App::error_page`, `ErrorPageFn` and how `Failure` is passed; `Caller`'s
   bound on the state; the `HeaderMap` reader; the hidden constant on the reader traits;
   what `App::test`'s client can address; a task's stop; `Server`'s builder and the four
   ways to serve an `App`; `Signal`'s and `Abort`'s public items; the guide's tunnel
   example. Read, not prototyped: no handler was written against the proposed `Connect`,
   and the example on this page was not compiled.
5. 2026-12-27, step 1 as built
   ([#3761 Tell handed-off work of its own server's stop](https://github.com/corten-run/corten/pull/3761)).
   Run on one build host, with all features unless said. At `89dcdb2155`: the 22 stop and
   signal tests, and six deliberate faults in the step's code, each of which fails at least
   one of them; `a_switch_with_an_unread_body_starts_unaborted_or_is_refused` 40 times; the
   counts of step 1's record, eleven cases at five windows; Clippy over the workspace. At the
   merged head `4a94a0a435`, which differs from it in this page alone: the formatter's check
   and the document checks. In a merge of that head with `main` at `c41ac0c8f9` and
   [#3763 Give a relay the request to pass on, without the lines that must not go on](https://github.com/corten-run/corten/pull/3763),
   never published: the library's tests (2,545 passed, 39 ignored), the same without default
   features (2,007 passed, 27 ignored), the server tests named `per_core` 55 times, and the
   optimized sizes the record gives. Not run on the merged head alone: the library's whole
   tests and the doc tests. No cycles were read.
6. 2026-12-27, [Built beside the steps](#built-beside-the-steps), read and run at the head
   its pull request names: what `Server` does with each of the three it is given, a
   `CONNECT` on each, the drain's bound, whether a relay reads the same request through
   each, and clones of one router on two servers: the work, the kept pages and the live
   streams of each at the stop of one, and the router served again.
7. 2026-12-29, step 2 as built: RFC 9110 7.8, read in the RFC Editor's text; the counts of the
   step's record; and, by test on a `Server` given a tower service with a Corten router in it,
   37 of the switch tests of `tests/h1_switch.rs`, the callback's signal at that server's stop, at its
   serving future dropped and during its drain, the socket's close when the callback drops it
   after the server has returned, an offer that waits for the service (its later bytes, the stop,
   the idle expiry), and one access event for each `101`. The cycles of a tower service's request,
   plain and with an offer that nothing takes, are on
   [#3821 Switch protocols for a tower service on a Server](https://github.com/corten-run/corten/pull/3821).
8. 2026-12-29, step 5 as built: the counts of the step's record; and, by test, a handler with its
   caller and state through `app.router()` and through a connection (its `407`, `403` and `501`),
   one request sent to the endpoint twice, a claim after the refusal was sent, an error and a
   panic after a claim, and a target that middleware took. RFC 9110 15.5.8 as cited, not read
   again. No cycles were read.
9. 2026-12-30, step 4 as built, but for `.connect`: by test, twenty-one requests for a switch
   (another site's, one the policy or the API allows, with and without cookies, a route's that goes
   without the API's, a name the policy does not list and offers a WebSocket cannot take among them)
   answered with the same bytes by a router alone, by the router taken out of it, by that router in a
   tower service and in an `App`, and a router alone's switched work past the API's deadline and at its server's
   stop; guarantee 10's doctests; and the readers' and answers' rows by `tests::words`. No cycles
   were read, since no code a request runs changed.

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
   future, with the planned JSON and text reads and writes, the shapes of the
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
   shape as well. That function was not built or counted for this step. Step 5 was to add a
   shape for a named stack where a counted reading admits one ([Typed or boxed](#typed-or-boxed),
   rule 2); it added none: a named stack runs the stage future with its empty slots skipped, or
   the planned read.
5. Built in [#3343 Let a read name the stages it goes without: without(..)](https://github.com/corten-run/corten/pull/3343):
   `without(..)` on a read that takes no body, with guarantees 2 to 9 as the reduced set
   leaves them, their doctests, both table tests, and the readers' impls and the `Answer`
   impls each against its table ([Choice 28](design.md#choice-fixed-stages),
   [Limit 12](design.md#limit-fixed-stages)). A word was to be part of it only if, measured
   after step 3, a route that names the word alone costs fewer cycles a request under load than
   the same route keeping it, by more than the spread of alternated rounds, read as a placement
   gate ([design Choice 72](design.md#choice-placement-runs)). That is
   [design Choice 28](design.md#choice-fixed-stages)'s condition for a flag. Bytes on the wire
   count through that reading and not on their own. Each word was measured on a prototype of
   the words (a hidden `Methods::__without` on a branch from `1c6cdb6586`, before step 4, not
   kept), each fixture's word case against its control at the same path, at sixteen
   connections, with the median change of cycles a request and the bound of its interval:

   | Word | Fixture: the same route with and without the word | Reading | Decision |
   |---|---|---|---|
   | `allowed_origins` | The `get` shape in an API that names one origin, the request carrying no `Origin` | -14.34% cycles (upper bound -13.55%); 15,142 to 9,797 instructions and 11 to 5 allocations, since the route then takes the planned read | A word |
   | `deadline` | The same route, whose handler waits once | -1.77% (-1.35%) | A word |
   | `error_pages` | The kit's `text` shape: a text route in the app's own routes, outside an API | -1.25% (-0.87%) | A word, by the maintainer's decision |
   | `compression` | The `get` shape with the `Accept-Encoding` line a browser sends, where negotiation is still a request's work after step 3 | -1.09% (-0.85%) | A word, by the maintainer's decision |
   | `middleware` | A text route in a scope with one pass-through step, as the kit's `-pass` apps have | -0.37% (+0.12%) | No word: no saving |
   | `security_headers`, `cache_rule` | The kit's `get` shape: an API's `GET /baseline11`, typed query in, a short `String` out, no middleware in scope, the request carrying only `Host` | 4 and 5 instructions more without the stage than with it, counted | No word: no saving by count, so no cycle gate was run |

   `error_pages` and `compression` cleared 1% at the median and not at the bound. The maintainer
   took them on the median: "Unless it's a lot of effort to build, 1% is 1%, so I say go with
   the median on this one." That is the maintainer's decision recorded with its bounds, not a
   gate this page passed, and [Revisit when](#revisit-when) item 1 reads them again. `deadline`
   was read with a handler that waits once; one ready at its first poll was not read for the
   decision. The prototype's counts of the same fixtures (instructions a request, not cycles)
   were 12,319 to 11,520 for `deadline`, 15,089 to 14,791 for `error_pages`, 10,915 to 10,559
   for `compression` and 15,281 to 15,162 for `middleware`. The kit counts each kept word's case
   on its own probe routes since this step (`words-deadline`, `words-error-pages`,
   `words-compression`, `words-origins`), each against the same route keeping every stage on a
   commit without words.

   What the smaller set changed in this design, each said where it stands: three of the seven
   words are gone, so guarantee 4 bounds nothing, guarantee 5 pairs the deadline alone and has
   `unstaged` as its only other fix, guarantee 6 pairs `deadline` with `error_pages` alone, and
   guarantee 8's empty stack cannot be named. As built: a route's words reach its stack value
   before its shape is chosen (`Stack::of` resolves one value for each scope and set of words a
   route names, with those slots emptied before any block is made); the stage future (`At`)
   skips each empty slot's work where the stage runs, reading the words, a byte the stage value
   (`At`) holds (`Words::NONE` for a value that keeps every stage), where each is used: the value
   is 72 bytes in a release build against 64 before the words (in the scope's padding the byte
   left it at 64 but cost each staged request more to read; below). The two
   functions of the future that take the words as a parameter hold that byte across their
   awaits, in padding the future already had, and nothing worked out from it, so the future's
   size is the same. One future serves every stack of an app (a second, for the stacks that
   name words, was one more copy of the whole future for every app type: below); the two startup
   assertions now refuse a value that keeps other than every stage less a route's words; and a
   route without `allowed_origins` reads its plan through its own value, where step 4's gate by
   scope gave no route of an API that names origins a plan. A planned write is made only for a
   value that keeps every stage, which no named stack was before step 6. Tests: each word's
   answer against the same route keeping it (`tests::words`), the doctests, the startup
   refusals, and a route without `allowed_origins` reading its plan. The smoke check in
   `examples/card-market` that the step named was not added: no route of that app goes without
   a stage, and the words' answers are tested in process. Reading: measured, since the words take the
   stage value (`At`) from 64 bytes to 72 (CONTRIBUTING.md, Pull requests, item 2.3). The
   placement reading was taken at `9e94ca2fc6` against `e5d11d62f9` and passed on all three of
   its workloads, every A/A resolved, as change bound and median in cycles a request: `get`
   -0.24% and -0.97%, `get` 16 at a time +0.91% and +0.28%, `text` +0.04% and -0.34%
   ([the placement reading on #3343 Let a read name the stages it goes without: without(..)](https://github.com/corten-run/corten/pull/3343#issuecomment-7743326350)). Its counts are kept below.
   The step asked that routes that name nothing not move. They move, since the stage future
   reads the words on every staged request, and the step missed that aim. That rise was accepted inside the +0.5% counted
   budget by the coordinator under the maintainer's standing approval (the decision is recorded
   on [#3343 Let a read name the stages it goes without: without(..)](https://github.com/corten-run/corten/pull/3343)), since it buys back the release build's memory (below). At `9994b6c9bc`, the hosted
   plan counted `get` 13,941 to 13,980 instructions a request (+0.280%), and the largest rise
   was `get` 16 at a time, +0.330%. The kit's whole plan, run locally at `84d2118c60` merged
   into `main` as it stood on 2026-12-15, against `e5d11d62f9`, passed as counted: the word
   cases fell, `words-origins` 15,033 to 9,799 instructions a request (-34.8%, 11 allocations to
   5), `words-deadline` 12,310 to 11,516 (-6.5%), `words-compression` 10,917 to 10,565 (-3.2%)
   and `words-error-pages` 14,965 to 14,742 (-1.5%); routes that name nothing rose by up to
   +0.48% and allocated the same, `get` 13,902 to 13,957 and `get` 16 at a time 11,479 to 11,534;
   those that take no stage future (`unstaged`, `pipeline`) did not move. On `get` that
   is 17 instructions more than the same plan counted at `77e713d990`. Between the two, the branch
   answered a request for data with problem JSON without the error page, a check that keeps one
   more value past the handler's await, and each head was merged into `main` as it stood that day;
   the difference was not profiled. Two layouts
   that kept the value at 64 bytes did not hold: the byte in the padding of the scope the future
   reads cost `get` 16 at a time 62 instructions (+0.54%, past the budget), and the byte read once
   before the future starts grew the future to 2,856 bytes (2,192 in a release build). The words
   were first held across the future's awaits, which cost every staged request about 60
   instructions and grew its future from 2,848 bytes to 2,864; then they were a type, `()` for
   a stack that keeps every stage, which cost such a route 9 instructions but built a second
   copy of the whole future for every app type, and a planned copy beside it a third. The
   release build of the crate's own tests (`cargo test --release --workspace --all-features`
   with four jobs, as on a hosted runner, the compilers' memory sampled every 2 s) then held up
   to 16.8 GiB in its largest compiler against base's 15.3 and took 915 s against 793, and the
   hosted release job was stopped while that compiler ran. Read as a byte, the words leave one
   future, 2,848 bytes (2,184 in a release build, as on base), and the job's own command, under
   `/usr/bin/time -v`, peaks at 16,533,532 KB and takes 15 m 52 s against base's 16,210,336 KB and
   15 m 13 s.
6. Built: writes and bodies on a named stack. `without(..)` goes with every method and with
   actions, and a body reader compiles on a stack that keeps `deadline` (guarantee 2).
   `unstaged` still answers reads only. No stage changed: the same-origin check, the body limit
   and the kept answers' write count were read from the route's value or from no word at all, so
   what kept a write off a named stack was the macro's refusal and the bound on a body reader.
   The macro now checks each of a route's handlers against its words, where step 5 had one to
   check, and the bound that a handler's last argument is read from the head
   (`stage::ReadsNoBody`) holds only where `deadline` is named.

   Three things the step did not say, decided as built:

   1. `without(allowed_origins)` on a write takes away the API's origins from the same-origin
      check as it does from the answer's lines, so a write from one of them is the 403 any other
      site's is.
   2. A planned write is made for a value that names words, as a planned read is
      ([Choice 28](design.md#choice-fixed-stages)). Step 5's condition on it, a value that keeps
      every stage, held because no other value could write; kept, it would have made a planned
      `POST` that names a word cost more than the same `POST` naming none.
   3. The step asked for a cross-site write refused "on a route without security headers". There
      is no such route since step 5 left that stage without a word, so the test refuses one on
      routes naming each word alone and several at once, and holds the refusal's lines to those of
      the route that names none.

   Tests: the doctests in `corten::stage`; in `tests::words`, the refusal above, a write from an
   API's origin with and without the word, each method's handlers held to the words, the body
   limit and the deadline while a body arrives on a named stack, and a write on one dropping
   what is kept at its path, answered or dropped; in `tests::h1`, a planned named write against
   the same request through the stages.

   Reading: counted, the kit's whole plan at `90e7ad2517` against `18247eb5ea` on a shared
   machine. `words-write`, a text `POST` without `allowed_origins`, went from 16,686 instructions
   a request to 9,866 (-40.9%) and from 10 allocations to 5, since it then takes the planned
   write; its answer no longer says `Vary: origin`. `post` went from 9,865 to 9,864 and `get` from
   11,862 to 11,863, no other case on a kept connection rose by more than 0.054%, and every other
   allocation row and the idle readings were the same. The plan did not pass as counted: four
   cases that open a connection a request, whose windows on one build differ by up to 411
   instructions there, read over the +0.5% budget (`close` +310, `connect-tunnel` +259,
   `post-long-method-byte` +289, `empty-leading-lines` +66). Read again in six alternated rounds
   of three windows a build, their medians were 18,067.5 to 18,021, 17,891 to 17,888.5, 42,138 to
   42,144.5 and 12,443 to 12,437: the largest rise is 6.5 (0.015%), `post-long-method-byte`'s. The
   second reading explains the first and does not replace it: the hosted count decides.

   A step of its own after it, for
   [#3673 A route cannot take a form post from another site whose origin is not known in advance (sign-in form_post, SAML), nor can an API allow every origin](https://github.com/corten-run/corten/issues/3673):
   `without(same_origin)` ([A post from any site](#a-post-from-any-site)) and
   `Api::allow_any_origin`. It had no gate to pass, since neither saves anything. Tests: the
   doctests in `corten::stage`; in `tests::words`, posts from four kinds of other site against a
   route that keeps the check, what each way of finding who is asking gets with and without the
   word, every other check on such a route, and an API's route given the word by hand, which does
   not start; in `tests::api`, any origin's
   reads, writes, preflights and switches. A route that names nothing runs what it ran: the word
   is read only of a write the check has already refused, and what takes the credentials off is a
   wrapper `staged` gives a route that names it.

   Another, for
   [#3700 An `any = relay` route answers a write from another site with 403 before the server behind it is asked, and no route can leave that check to that server](https://github.com/corten-run/corten/issues/3700):
   `unchecked_origin`
   ([A relay that leaves the check to the server behind it](#a-relay-that-leaves-the-check-to-the-server-behind-it)).
   Tests: in `tests::relay`, what reaches the server behind of nine kinds of request at a relay of the
   app, of an area and of an API, each with and without the word; every path left to a `404`, by
   spelling and by a model of the ways servers read one; what middleware and the error page find; the
   headers and methods; in `tests::words`, the `Relay` column; the doctests; and the messages in
   `tests/handler_message.rs`.
7. A router without `App`: `Router::of(policy)` and `standalone`, with guarantees 8 and 10,
   on the standalone `Server` (its pull request merged as `280189fc7d`). Protocol handoff is
   [designed above](#protocol-handoff-without-app) for
   [#3048 Design protocol handoff for standalone Server](https://github.com/corten-run/corten/issues/3048)
   and lands by [its own steps](#handoff-steps), its step 4 after this one. Values 6.

   As built (2026-12-30):

   1. `Router::of(policy)` is an `Alone`, which has `.api`, `.deadline`, `.body_limit`, `.layer`,
      `.router()` and the settings of item 6, and which a `Server` takes as it takes an `App` (`corten::Serve`). It holds an
      `App` with no routes, whose router is built as the one of a router alone. That is read while the
      router is built and at no request: it leaves out Corten's own paths and the environment, and adds
      an empty API at `/` where the program has none there, whose JSON answers an unknown URL. So the stack, the stage
      future (`At`, and `Around` where an API's middleware runs first) and the connection are an
      `App`'s, and neither point step 4 left for this step needed a change: `Base` still takes its
      parts from the policy and how the router is served, and `Stack::of` its halves from a `Layer`.
   2. The word is the module's, `#[corten::routes(api = Prices, standalone)]`, and checks each
      handler at its name. `Api<P, K = App>` carries what serves it (guarantee 10): `K` is
      `App` or `Alone`, so neither needed a marker type.
   3. `ClientIp` and `ConnectionInfo<T>` are "Yes": over a socket, `ClientIp` is the peer, and the
      client a proxy of the policy's names, and never what the header says where the peer is no
      proxy; and `ConnectionInfo<T>` is the value `serve_wrapped_with` gave that connection.
   4. `Policy::from_env()` is new, the default policy with `HOSTS` and `PROXIES` as an `App` reads
      them. Where `PROXIES` is set and the policy names no proxy, the router says so once as it is
      built, in the log, or on standard error where the program has no subscriber.
   5. `.layer` is `App::layer`. A `Server` refuses a layer around `.router()`, and serves it with
      the error mapped as a tower service, which has neither its requests' deadlines nor the wait
       for their finishing work at the drain.
      `.task` is left out: nothing above asks for it and no program is known to need it. Work beside
      the server is spawned beside it with its own stop.
   6. `Public` answers are kept as in an app, in an app's default of 32 MiB, and set as an app's are
      (built after the first seven here): `.kept_answers(bytes)`, `Alone::with_kept_invalidation` for the
      `KeptAnswers`, and `.compressed_streams(bytes)`.
   7. With the feature `log`, a server given an `Alone` prints the log where the program set no
      subscriber, as one given an `App` does and one given a bare `Router` does not: the program that
      wrote `Router::of` has nothing else that would show it a failure.
   8. An MCP endpoint is `Api::tools::<R, S>(tools, state)` (built after the seven above). A kind of its
      own in the endpoint's `Methods`, for one line in an app and alone, was built first and is not what
      this has: a handler added to such a `Methods` keeps the kind. Counted on 2026-12-30 under
      callgrind on x86-64 Linux, a `tools/call` of one closure tool on a kept connection: 26,460
      instructions in an `App` and 26,448 alone.
   9. What only an app's pages run is not in the program (built after the seven above). What serves an
      API is a type (`Api<P, K>`), and its stages are compiled for it: the hidden trait `ServedBy` says
      whether `K` has pages, and where it has none the error page, the layout's reads, the assets, the
      PWA and the routes of `corten dev` are branches the compiler takes out. No answer under
      an API changes, an app's code is the same as it was, and an API's middleware is erased as one of
      its `K`'s. A path Corten adds beside an API's, an MCP endpoint's metadata, fails in JSON as the
      API does. Measured on 2026-12-30, a program of one JSON API (default features and `json`, a
      stripped release build for x86-64 Linux): 3,561,536 bytes before and 2,874,656 after, 19% less,
      where the same module in an `App` is 3,558,640 and a tower service with no router 1,354,552.

   Tests: in `tests::alone`, over a socket through `Server`, the floor (421, 400, a cross-site
   write, a panic, a cookie, `Strict-Transport-Security`), the default deadline and body limit, the
   two readers above, missing context, the paths it has not, an API's middleware, a tower layer, a
   kept `Public` answer and a graceful stop; in `tests/alone.rs`, one list of requests answered byte for byte as in an `App`, the
   router alone in an environment made to open what reads it, and the startup line and its absence;
   the `Served alone` column in `tests::words`; an MCP endpoint's answers byte for byte as in an `App`,
   in `tests::alone`; and the doctests in `corten::stage::Standalone`. The
   HTTP/1 differential suite is not run again through an `Alone`: a `Server` serves it by the code
   that serves an `App`. Reading: counted: a route served alone costs no more than the same stack in
   an `App`, within the budget. Counted at `15114391e6` under callgrind, in process, the same module in
   both, in instructions a request: a `GET` 9,524 in an `App` and 9,473 alone, a `POST` 13,104 and
   13,110, an unknown path 9,285 and 9,160.
8. In two halves. Built: the guide's section for an API behind a gateway
   ([the API's side](guide/app.md#an-api-behind-a-gateway),
   [the gateway's](guide/deploy.md#an-api-behind-a-gateway)). It gives a gateway as a reason for one
   word, `compression`: the gateway's timeout does not end a handler, so `deadline` stays, and
   `allowed_origins` is for a route only services call, whatever is in front.
   Not built: HttpArena asked whether the composition is Standard, and the entry moved to it only if
   it is. The question is still unasked. It is a message to another project, so it waits for the
   maintainer, and until it is answered the entry stays as it is. Tests: HttpArena's validation and
   the entry's captured answers. Reading: measured, server CPU a request on each profile against
   the entry as it was, with the bytes on the wire recorded.
9. A typed stack for a shape that earns it (rule 2 of [Typed or boxed](#typed-or-boxed)), a
   shape a pull request.
10. The floor and a handler with no router. Built out of its order, since it needs nothing after
    step 7. `corten::service(handler)` is a tower service of one `Fn(Request) -> Future`, and
    `Floor::of(policy).around(service)` puts the floor around it or around any other tower service.
    What building it decided:

    1. The floor wraps a service, not a call (`floor.around(req, handler)`, as first designed): the
       program then writes no clone for each request, and a service from elsewhere takes it as a
       handler does. No box is added: the wrapped future is one type.
    2. Its answers are an `unstaged` route's outside an API, by the function that finishes one
       (`route::unstaged_headers`), a panic's `500` with no `Cache-Control` included. Its `403` is its
       own, since such a route answers no write.
    3. `refusal` and `client_ip` are public for a service that has to choose for each request. An
       answer that read the address is not marked private: nothing carries the mark with no stages. The
       address is known in the service's future alone: lent to its call as well, it cost every tower
       service on a `Server` 40 instructions a request.
    4. It takes a `Policy`, never none, and reads nothing from the environment, as `Router::of`.

    Tests: `tests::floor`, over a socket: each path of a small app's `unstaged` routes answered with
    the same status, fields and body by the same handlers with no router, by method, host and `hsts`
    (`Connection: close` alone may stand elsewhere among the fields); the write check against
    `Policy::same_origin`; a panic in the call and in the future; the address behind a proxy. Reading:
    counted at `28bc7cf252` under callgrind, the kit's cases on Corten's connection, in instructions a
    request: the same handler's `GET` is 6,633 with no floor (`server-tower-get`) and 8,199 with it
    (`floor-get`), with no allocation more for the floor. A write, which has the same-origin check
    too, was 10,063 to the same handler; it is no case of the kit, as no commit before `Floor`
    answers one the same way. The same answer from an `unstaged` route of an `App`, which has a
    router too, is 8,498 (`pipeline`).

## Not chosen

1. A list of the stages a route keeps (`stages(host, deadline)`): a stage forgotten is a
   protection missing.
2. Stages as tower layers, or any chain of boxed layers: no stage is a tower service
   ([design Choice 25](design.md#choice-axum-router)), and each box added measured about 207
   instructions and an allocation.
3. An order a route or an app chooses.
4. `without` on a routes module, an area or the app, which would have a route's stack read in
   two places.
5. A word for the rest of the floor, or a router that serves without a host policy. The
   same-origin check was on this list as "a word for it could only ever be a mistake", which was
   wrong: a sign-in provider's form comes from another site, one an app cannot always name. For
   it, not chosen: the word in an API's module, for which no case is known; the word on a
   write that knows its visitor, which is the forgery the check
   stops, but for a relay, whose handler acts for nobody; an allowed origin taken from what was
   posted, which is read after the check and is the sender's to write; the check left on with the
   credentials taken off for every cross-site
   write, which would let any site post to every route of every app; and taking off the cookies
   alone, or only on another site's post.
6. A setting on a route.
7. A second builder for the router served alone: it takes the `Policy` and the `Api` an app
   takes.
8. Every route's stack typed over its handler: measured uneven above, and paid in the binary
   by every handler.
9. Lists of the readers a word refuses, or of the readers a router served alone refuses: a
   reader nobody listed would then be allowed.
10. Sealed word traits: `answer::Unstaged` is public and apps implement it, and a word that
    an app's own extractor could never go without would send it back to `unstaged`.
    `stage::UncheckedOrigin` is sealed: a relay's handler passes a request on and has nothing to
    extract.
11. Requiring a word beside `without(deadline)` in the macro for a scope with middleware: the
    macro cannot see a scope's middleware, and a route in a scope with none would have to name
    something that saves it nothing. As designed that word was `middleware`, which has none now.
12. A second spelling of the empty stack: a `without` that leaves no stage is refused for
    `unstaged`. Nor the empty stack defined by words: a scope whose every word is named still
    keeps stages that have none.
13. Words for `middleware`, `security_headers` and `cache_rule`, which their fixtures measured
    saving nothing (step 5); and words built for a stage whose gate was not read.
14. A public `Methods::without`: a `Methods` has lost its handler's types, so the checks of
    guarantees 2 to 7 could not be made where it is built.
15. A server driven by the program's own accept loop (`Server::drive`, which would hand the loop a place
    for each connection). `corten::Listener` already is that loop: its `accept` gives the next
    connection to serve, from a socket, from a task of the program's over a channel or from anywhere
    else ([guide](guide/app.md#an-accept-loop-of-your-own)). A loop that asked for places would have
    three duties a `Listener` around tokio's does not (`TCP_NODELAY`, the wait after a failed accept, a
    wait that ends at the stop), and could hold a place it never serves. Counted on 2026-12-30 under
    callgrind on x86-64 Linux, a connection that asks one request of a bare service, median of three:
    14,094 instructions on tokio's listener, 14,211 on one of the program's around it and 15,958 over
    the channel, so what `drive` could save is a channel's 1,864, once a connection.
16. The page layer behind a crate feature, the last step of
    [#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030).
    A feature is for a whole program, turned on by any crate in it, so one that serves pages and an API
    alone would not have the smaller stack. What an API is served by is in its type already, and that
    leaves the pages out for each router (step 7, item 9).
17. An `App` that is a router alone with a page layer around it. Each of an app's stages asks what the
    route is as it goes (a nonce, the error page in the deadline's place, the tag of a document), so a
    layer around finished answers would do that work again or need a hook in each. One stack compiled
    twice gives what the split was for, the smaller program, and keeps one place for a stage.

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
   `Policy::same_origin` documents (read there, not probed for this page); it sends a
   `SameSite=Lax` cookie on the top-level `GET` that follows another site's post and not on the
   post, by the cookie specification's draft (read, not probed); HttpArena validates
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
   `answer::Unstaged`; and an app that names `same_origin` makes the three checks the guide shows
   of what is posted, and one that says `unchecked_origin` has a server behind the route that
   refuses the writes it does not want, which nothing here can see it do.
7. Value: Values 6 (higher-level features built from the pieces an app can use directly);
   Values 7 (the default stays production-ready); Values 4 (each combination the defaults
   prevent fails to compile, or at startup where the compiler cannot see it); and correctness
   and security before speed, which keeps the floor.

## Revisit when

1. A step's reading goes against it. The step is then not landed and this page says so:
   step 4 puts the `unstaged` lane or the staged `get` over
   [design Choice 76](design.md#choice-counted-or-measured)'s budget. For step 5: a word's
   saving falls inside the spread of alternated rounds when its stage next changes, which for
   `compression` and `error_pages`, kept on their medians, is read with that change and puts
   the word to the maintainer again; a stage with no word comes to save cycles beyond the spread
   when a route goes without it; or a route that names nothing moves by more than the budget for
   what the stage future reads of its words.
2. An app needs a stage order this one cannot give.
3. An API served alone needs the app's health paths, or a page.
4. HttpArena says the composition is not Standard (the entry keeps the default stages), or
   changes what Standard allows or what its validation reads.
5. A counted reading shows another stack shape that pays typed, or an app needs planned byte answers.
6. A reader or an answer type is added: its row, or its place on no list, is decided with it.
7. An app's extractor that implements a word's trait is found reading what the stage
   protects, which says the documented obligation is not enough and the traits should close.
8. A route needs another site's post and the visitor in one request (a provider whose answer can
   be read only once, with no store to keep it in), which `same_origin` refuses, other than to pass
   it on (`unchecked_origin`); a server behind such a relay is found reading a path that was passed
   on as another scope's or as a route's that Corten checks; an API has a post
   only a form on a site not known in advance can send; an app that names
   `same_origin` is found acting for the visitor by a way the page does not list; or browsers stop
   sending `Sec-Fetch-Site` or start sending a `Lax` cookie on a cross-site post.
9. A second design ahead of its code needs a page: the two then move to a directory of their
   own, with its rules in CONTRIBUTING.md.
10. A condition under [Revisit handoff when](#revisit-handoff-when) comes true: it binds as
    these do.
11. A program needs to serve a connection at a moment of its own choosing, not in the order its
    `Listener` gives them, or pays for the channel where connections carry one request each.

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
10. 2026-12-14, step 5: the words' placement gates as their receipts give them (the prototype
    of the words, each fixture's word case against its control, at sixteen connections), read,
    not repeated; the maintainer's decision on `compression` and `error_pages` as given that
    day; the readers, their word-trait impls and the `Answer` impls held to the tables by
    `tests::words`; the build and the kit's counts against `e5d11d62f9` in [#3343 Let a read name the stages it goes without: without(..)](https://github.com/corten-run/corten/pull/3343).
11. 2026-12-24, step 6: `App::secure`, the kept answers' write count, `App::plans` and the
    macro's checks read at `18247eb5ea`, the merge this step was built on, and the kit's plan
    counted at `90e7ad2517` against it.
12. 2026-12-24, `same_origin`: every `FromRequest`, `FromRequestParts` and
    `OptionalFromRequestParts` impl read for what it says of who is asking, and held to the table
    by `tests::words`; OAuth 2.0 Form Post Response Mode 1.0, and `SameSite=Lax` in
    draft-ietf-httpbis-rfc6265bis-20 (5.6.7: not on a cross-site `POST`, sent on the top-level
    `GET` a redirect makes of it), OpenID Connect Core 1.0 (3.2.2.11, 15.5.2) and RFC 9700 (2.1,
    4.4.2), read; SAML's POST binding not read, and no browser or provider run.
13. 2026-12-27, `unchecked_origin`, at `d131bf62bc`: what a relay passes on and what it leaves to a `404`, by
    `tests::relay`; the readers held to the `Relay` column by `tests::words`; the path the `url`
    crate 2.5.9 makes of the model's paths, compared with the model's; no other server run.
    Read: Tomcat's
    [`CoyoteAdapter`](https://github.com/apache/tomcat/blob/11.0.x/java/org/apache/catalina/connector/CoyoteAdapter.java),
    which cuts path parameters, then decodes, then resolves dot segments; and Microsoft's
    [File path formats on Windows systems](https://learn.microsoft.com/en-us/dotnet/standard/io/file-path-formats#trim-characters),
    by which a segment loses one last dot and a path all the dots and spaces it ends in.
14. 2026-12-30, step 7, at `409b423f95`: what `App::build_router` takes from the environment and adds
    beside an app's routes read, and what a router alone does without each tested by `tests::alone`
    and `tests/alone.rs`; every reader's and answer's row held to the tables by `tests::words`.
