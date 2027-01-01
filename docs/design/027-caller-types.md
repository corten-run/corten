# <a id="choice-caller-types"></a>**Who may use a route is in its handler's type, and every route reaches the app through the checks that read it.**

[Back to the design index](../design.md#choices)

A handler takes `Caller<T>`, whose `Identify` finds the caller or
refuses (sign in, 401, 403, 404, 429, 503), and a routes module's `caller = T` holds every
handler in it to that at compile time, so a route added later is covered. The lookup runs only
when a handler or middleware reads it, once per request, and reading it makes the answer
private. A caller may depend on a part of the address that every route of a module starts with
(a member of the team in `/t/{team}`): its `Identify` reads that part with
`Params::<R>::of(parts)`, `R` being any route struct with that path. It is compared with the
matched route's path as both are written, by whole segments and parameter names, and its values
are those the router matched, so it never reads another parameter's value or a URL a middleware
rewrote. A route not under `R` is a logged 500, the app's mistake, and so are an `R` with a
required query field, since only the path is read, and a request whose `Signal` the app took
out: a lookup would then be kept with the request, which a handler may hand to another app at
another address. A value that does not parse is a 404, as one that names no record is.
`Refused::not_found` is that 404: the answer `Error::not_found` is, so a lookup can refuse a
private team as it refuses a missing one. What is left of a refusal in it (it is never shared,
whatever a middleware says for a shared cache, and its page has the key of a refused caller) is
the same for both. Not chosen: a parameter in an area's prefix, which would make an area one per
team where its stylesheet, policy and deadline are one for all; the prefix as a type on
`Identify`, checked against every route of a module, which every caller type would name to serve
the few that read an address, and which would not see a middleware's or an unlisted route's read;
a 400 for a value that does not parse, which would tell a team's name from what cannot be
one; and a caller type's own word that no layout draws it, which would leave it out of the
[page's key](010-app-owns-document.md) so that its pages and public ones swap. The document
would then outlive the person: text typed in the header, a count patched into it and a page
fetched ahead of a click each met the next person at the same browser in trials of one, and
the app's word covers only what its layout draws. A link between the two kinds of page has
`data-reload` instead, and is asked for once
([#3637 A link between a page that takes the caller and one that does not asks for the page twice](https://github.com/corten-run/corten/issues/3637)).
The first value a request keeps on its `Signal` is inline (in practice, a route's one
caller lookup); a second value moves both into a list. A 401 from
`Refused::unauthorized` carries the app's `Challenge` in `WWW-Authenticate`, which RFC 9110
(15.5.2) requires on every 401, so its constructor takes one and no `unauthorized` leaves it
out: `Challenge::bearer(realm)` (RFC 6750 (3) has a parameter follow the scheme, and a realm
is the one every Bearer API has) and `Challenge::basic(realm)` (RFC 7617 requires the realm),
or a scheme in a `const` of the app's, checked when the program compiles as a token that is
neither `Bearer` nor `Basic` (a `Challenge::new` outside a `const` is checked as it runs),
with parameters always sent as quoted strings and checked when the challenge is made (a
challenge is built where the request is refused, so a mistake in a literal shows on the first
refused request, which an app's tests send; [Rule 8](../design.md#rule-compile-errors) gives way here
because Corten has no startup point for an app's challenges, and a `const` form would be a
second way to write one: an app whose realm comes from configuration builds its `Challenge`
once at startup and clones it, which fails at startup). The MCP endpoint answers with the
challenge its caller's `Identify` refused with, adding its `Authorization`'s
`resource_metadata`, and its scopes to a `Bearer` one ([Choice 93](093-tool-caller.md)); for a
caller sent to sign in, which an agent cannot follow, it builds its own from its origin and
scopes when it is mounted, and without an `Authorization` names itself as the realm, or `mcp`
when its name, which is also its `serverInfo` and may be any text, is empty or not printable
ASCII.
`caller::bearer` takes `Bearer` with no token after it as no token, so an `Identify` that
asks for one tells the client where to get one (RFC 6750 2.1 does not allow an empty token,
and 3.1 would let it be `invalid_request`, a 400 no `Refused` makes). A 401
sends one challenge, with parameters and no token68 (`Negotiate <data>`); a client offered two
schemes at once (RFC 9110 11.6.1 allows a list) is not one an app has needed.
Of the 401s `Refused` makes, `sign_in`'s to a data client is the one that falls short of
RFC 9110: it carries no challenge, since a session cookie has no HTTP authentication scheme
to name ([Limit 11](../design.md#limit-caller-types); a 401 an app writes by hand, `Error::status`, is
its own). A key sent in a header of the app's own (`X-Api-Key`) has no scheme either, so an
API that keeps one for clients that already send it also takes the key as a bearer token and
challenges `Bearer`. Corten reads the credentials it tells every API to take, with
`caller::bearer` (the scheme in any case, RFC 9110 11.1; an empty token, a value outside
visible ASCII or two `Authorization` lines, which RFC 9110 5.3 does not let a client send,
none), so no app parses `Authorization` by hand; an MCP tool's `Identify` reads the token with
it as a route's does, and the endpoint's 401 with a `Bearer` challenge that names no error
names a token invalid whenever the request used the bearer method (an `Authorization` line
that is `Bearer` and something other than whitespace), readable or not, since RFC 6750 3.1
leaves the error out only for a request without bearer credentials.
Not chosen for the type: `unauthorized()` sending `Bearer` by default, which would have
kept every caller compiling but named a scheme for an app that takes another; a `BEARER`
constant with no parameter, which RFC 6750 (3) does not allow; a method per RFC 6750 error
code (`.invalid_token()`), which would tie a type every scheme uses to one scheme's three
codes, each a literal the app's tests send; a raw
`HeaderValue`, which checks neither the scheme nor the quoting; and a `&'static str` scheme
with no parameters, which cannot say `error="invalid_token"` (RFC 6750 3.1). Not chosen for
`sign_in`: a scheme of Corten's own (`Cookie`), which no client reads and which
[Rule 10](../design.md#rule-standard-formats) would hold to a reason it lacks; `Basic`, which a browser
answers with its own prompt for a password the app never asked for; a 403 in its place (as
Django REST framework answers a session API), which tells a client that its credentials were
refused when it sent none, so a native app cannot tell "sign in" from "not allowed"; nor a
challenge `sign_in` would carry, a second way to say what `unauthorized` says for a client
that sends a token, which a lookup that takes both should refuse with `unauthorized` when the
request sent a wrong one. A route's
answer type says how it fails (`HtmlResult`: the error page; `JsonResult<T>`: JSON) and
whether a shared cache may keep it (`Public<..>`, whose handler may only take `Anonymous`
inputs and whose page cannot set a cookie). A route that says `no_store` is checked as
answering `NoStore<..>` of its handler's type (`no_store(post)`: only the handlers of the
methods it names), so that one word in the route, not the handler's signature, says nothing
may keep it; a handler there that returns `NoStore<..>` too says it twice, and a hand-added
route says it with `NoStore<..>`. Every route reaches the app through these checks: `App::new`
takes the `Routes` a `#[corten::routes]` module makes, and `Area::route` and `Api::route` take
`Methods`, made by Corten's `get`, `post` and the others, which check the same things. Nothing
else (another framework's router, a tower service) fits any of them, so no route given to the `App` is
unchecked (what an app answers in a `.layer(l)` around the `Router` that `App::router()` hands
out, or in a server of its own around it, is its own). A WebSocket (`Upgrade`)
and another server's answer passed on (`Relay`) are such routes too. A route that says
`unstaged` ([Choice 28](028-fixed-stages.md)), in any routes module, meets no stage, so
its answer type is not checked; its handler is checked instead to take only what the request line and the app hold
(`corten::answer::Unstaged`: the route's `Params`, `Uri`, `Method` and `State`): no `Caller` and no headers, which carry
the cookies and credentials, so no input Corten gives it says who is asking (an extractor of
the app's own that implements `Unstaged` is the app's to keep so, as with `Anonymous`), and no
reader of the body, which no deadline would end there and no same-origin check would keep
another site from posting. A module with `caller = T`
cannot hold one, and its handlers are a type (`UnstagedMethods`) that only the hidden
`__unstaged_route`s of `Routes`, `Area` and `Api` take, so `Area::route` and `Api::route` still
take only checked `Methods`. Not chosen: guards and
a context object checked per request (`App::guard`, `Area::guard`, `App<C>`), which Corten
had and removed in
[#81 A route's handler says what it answers, who may call it and how it caches, checked for every route](https://github.com/corten-run/corten/pull/81).
They covered a URL prefix, so a route added under it was covered, but one outside the prefix
or opened with `App::unguarded` was open, nothing in its handler's type said so, and only a
request found it. What the type cannot see stays the handler's
([Limit 11](../design.md#limit-caller-types)).

Stands on: reasoned (a handler's arguments and return type are checked where the routes module
is compiled, so a module's `caller = T`, `Public` and `no_store` hold every handler in it,
and `Routes` and `Methods` are the only types `App::new`, `Area::route` and `Api::route`
take, so no route given to the `App` skips them, an unstaged route's arguments standing in for
its answer's); bet (most of an app's access rules are
about who is asking, which a type can name, and the rest depend on the record, which the
handler reads anyway); bet (a challenge's realm and error code are literals, or configuration
an app builds one `Challenge` from at startup, so checking them when a challenge is made finds
a mistake in the first test that refuses a request or when the app starts, and a value from a
store or a request is the app's to clean); bet (a caller read on a route outside its address is
a 500 on every request to it, so the first test of that route finds it, and a check at compile
time is not worth a second thing to declare); platform (RFC 9110 15.5.2: a 401 MUST send
`WWW-Authenticate`; RFC 6750 (3) for Bearer's parameters and (2.1) for the credentials
`caller::bearer` reads, with the scheme in any case (RFC 9110 11.1) and one `Authorization`
line (RFC 9110 5.3); RFC 7617 (2) for Basic's realm;
IANA's HTTP Authentication Scheme Registry, which has no scheme for a session cookie); measured
(refusing a second `Authorization` line costs `caller::bearer` 17 instructions a call, 466
against 449 for reading the first alone, by callgrind over 1,200 and 200 calls in a scratch
harness, three runs that gave the same counts); measured (callgrind 3.26.0, release, jemalloc
preloaded, 1,200 requests less 200, two runs a side, against `c628fc8d6c`: the plain route
costs 10,150.3 instructions a request against 10,163.2, 12.9 fewer, with 17 allocations in
both; the `Caller<T>` route costs 11,846.0 against 11,961.0, 115.0 fewer, with 20 against
21 allocations; at `dc9d0a18e8`; `Inner` is 240 bytes at both, keeping its jemalloc 256-byte
size class); value
(mistakes fail at compile time, Value 4: a
route's caller, and a challenge's scheme in a `const`; a challenge's realm and parameters are
the bet above).

Revisit when: an app needs an access rule a type cannot name and a handler cannot check
without repeating it in every handler of a module (a rule on the address the module's routes
share was one, which
[#3633 A caller cannot read its route's address through a type, and a refusal cannot say "not found"](https://github.com/corten-run/corten/issues/3633)
reported and `Params::of` answers); or a caller on a route outside its address reaches
production, which a check at startup or compile time would then stop; or a way to give the `App`
a route is found that does not pass `Routes` or `Methods`; or an HTTP authentication scheme for a
session cookie is registered, which `Refused::sign_in`'s 401 would then name; or an app needs
two challenges on one 401, or a token68 one; or a public page can say who is asking and stay
shared, which would let the runtime tell one person's document from the next's; or an app needs
to tell unreadable bearer credentials (a value outside visible ASCII, two `Authorization`
lines) from none, which `caller::bearer` answers alike.

Last checked: 2026-12-23, the requests of a link between a public page and a caller's, with
`data-reload` (one) and without (two), in Chromium, Firefox and WebKit, by a stand-in server at
`32f583cf46`, and what met the next person in the trial of a caller out of the key
([#3647 Keep a caller no layout draws out of its pages' shell key](https://github.com/corten-run/corten/pull/3647)),
the tests of the address read and the refused 404
(`crates/corten/src/tests/caller.rs`, and an MCP tool's call of a team's route in
`crates/corten/src/agent.rs`) at `f8f9d8cc4d`, and those of a request handed to another app,
with its `Signal` and without it, at `382a14bc89`; 2026-12-20, the inline-first `Kept`
concurrency test, `Inner` size measurements
(240 bytes at `c628fc8d6c` and `dc9d0a18e8`, jemalloc's 256-byte class), and the two-run
callgrind and allocation comparison at `dc9d0a18e8`; 2026-11-06, the `compile_fail` doctests
that hold `caller = T`
(`crates/corten/src/route.rs`) and the caller's own (`crates/corten/src/caller.rs`) at
`bcd31ffe`; 2026-11-09, the `unstaged` `compile_fail` doctests in
`crates/corten/src/route.rs` (a stage's input, a header reader, a body reader, a
`caller = T` module, a path that reaches Corten's own, a method other than `get`,
`prefetch`, `/health/live`, `/{*rest}`), at `f703d3f8`; 2026-11-10, IANA's HTTP
Authentication Scheme Registry (no scheme for a session cookie) and the tests that a 401
keeps its challenge as JSON and on the error page ([`tests/caller.rs`](../../crates/corten/src/tests/caller.rs)), at
`96e2c907`, the commit that adds them; 2026-11-10, the tests that a handler's own 401, the
page swapped in and a middleware's refusal keep it, at `2d6b88d0`; 2026-11-10, those tests
with a realm on every Bearer challenge and Basic through a handler and a middleware, the
MCP endpoint's realm and 400 challenge (`crates/corten/src/agent.rs`), and the
`compile_fail` doctest that holds `Challenge::new("bearer")` out, at `075bda73`; 2026-11-10,
the tests of the MCP endpoint's `mcp` realm, of a scheme `Challenge::new` makes in a `const`,
and of card-market's empty bearer token, at `7d743d7a`; 2026-11-10, the MCP endpoint's test
of `Bearer` alone or with only whitespace after it, and card-market's agents with a lowercase
scheme and its partners' empty key, at `ea4aff53`; 2026-11-11, the test of `caller::bearer`'s
credentials (`crates/corten/src/caller.rs`: the scheme in any case, two spaces, `Bearer` alone
or with whitespace, `Basic`, a value outside visible ASCII), at `751e26bb`, the commit that
adds it; 2026-11-11, the reader's test of two `Authorization` lines, the MCP endpoint's test
that a token outside visible ASCII is named invalid (`crates/corten/src/agent.rs`), and the
callgrind count of the reader, at `de945242`, the commit that adds them; 2026-11-11, the MCP
endpoint's test that a bearer token on either of two `Authorization` lines is named invalid, at
`e4d024b0`, the commit that adds it.
