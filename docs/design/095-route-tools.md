# <a id="choice-route-tools"></a>**A route can be an MCP tool, and a call to it is a request to the route through the app's own routes and stages.**

[Back to the design index](../design.md#choices)

A route names its tool, `tool = "name"`, on its `GET` (read-only) or on its one other method
(`POST`, `PUT`, `PATCH` or `DELETE`), and `Tools::from_route::<R>()` adds it to an endpoint;
a route with a `get` and a write (a form's page and its submit) makes its tool of the write.
Beside one write or several, `tool(get) = "name"` makes the `get` a tool as well, and
`from_route` adds both. This Choice was reopened for it: a REST collection's `GET` and `POST`
share a path, so an app wrote its reads again as closures
([#3632 A route with a read and a write cannot offer its read as an MCP tool](https://github.com/corten-run/corten/issues/3632)).
The read's tool is the one a `GET`-only route has: the whole query, no body, and `data = T` or
`tool_output(get) = T` for its output. `tool_description(get) = ".."` describes it where the
route's doc comment describes the write.
A write's tool is marked `idempotentHint` by the rule `Tools::tool` follows: when its input
requires a `SubmitKey`, or when the route says `tool(idempotent) = "name"`, a write a repeated
call leaves as one would. The input is the route's path and query parameters (a
`#[route(query)]` set's each, by its own name; a `#[route(prefix = ..)]` family, whose names
are data, is left out) with each field's doc comment, then the fields of the handler's last
argument, a `Json<T>` or a `Form<T>`, or nothing more for a handler whose arguments read no
body (`Params`, a `Caller`, `State`, `Req`). The write of a route that also has a `get`
leaves out a query parameter a request may leave out: it says what the page shows (card-market's
`offers`), which would be an argument that does nothing, and a write's own option belongs in
its body, where every client's submit carries it. One the route requires stays, since a request
without it is refused. The tool's description is the route's doc comment, or
`tool_description = ".."` where that describes the page. The output is what the handler answers a data
client: a `Json<T>`, a screen's `data` ([Choice 55](055-screen-read.md)), or `Mixed<T>`, each
also inside `Public` or `NoStore`. Only `Req::patch_or_with_data`, whose page, patch and data
sides are each written (its data side a `Screen<T>` from `req.screen`), makes a `Mixed<T>`
(and `req.invalid`, which answers a data client its refusal's Problem Details): `patch_or`,
`patch_or_with` and `Action::patch` answer no data, and `req.screen` alone answers the
runtime's read a whole page where `Mixed` says it gets a patch, so a handler that says
`Mixed<T>` with them does not compile; nor does a route that says `data = T` with a `get`
that answers `Mixed<T>`, since such a `get` answers a screen, never a patch the runtime
applies (a route says `data` or `patches`, not both). The build refuses what cannot be one
tool: a handler for another method that reads its body another way, a path or query
parameter of the tool's input with a body field's wire name (its serde rename; one the input
leaves out may have it, as a collection's filter does: [#3643 A write's MCP tool refuses an optional query field with a body field's name, though the tool leaves that field out](https://github.com/corten-run/corten/issues/3643)), a handler whose data is not the
named output, an `unstaged` route, another method, `tool` on a route with two writes,
`tool(get)` on a route with no `get` or with nothing else, one name for a route's two tools,
and a route generic over a type. A call writes the arguments into the route's URL and body, refusing as
invalid one the input does not have, a missing one and an object where the URL takes text,
and is sent through the app's own routes, which the router gives an endpoint with a route tool
as it is made (`Dispatch::bind_route_tools` and `Reentry` in `crates/corten/src/router.rs`): a
copy that shares each route's path, handlers and stages with the routes that answer the MCP
request, under `App::per_core` the worker's own, whose route paths its own requests write
their counts on (inside an `App::layer` or the access log the workers share one set of routes,
for a call as for any request). The path must reach the same route, which then runs its entry's stages and middleware as a client's request does (the app's middleware and its area's
or API's, its deadline, the security policy and the route's `without(..)`, with the app's
shared state), each middleware seeing the route's method, URL, body and `MatchedPath`, so a
middleware that decides by route or method decides for the call. The MCP request went through
the app's middleware and its endpoint's area's or API's before, so a middleware around both
meets one client request twice; the call's request carries `agent::ToolCall` in its
extensions, which only Corten constructs (its field is private and no header sets it; a
middleware can copy one from a marked request, not make one), so a middleware can tell the
call from a client's own request. A limit may pass a marked request only for a count its MCP
request went through too: a rate limit of each client's requests, whatever their route (the
app's, or an area's around both the endpoint and the route), may skip counting the call only
where it counted the MCP request against the same client, and a concurrency limit whose place
the MCP request holds until it is answered should not take a second one, which a limit of one
place would wait for until the request's deadline ends it (the deadline starts outside the
middleware); a limit
of one route's or one method's requests never counted the MCP request, a `POST` to the
endpoint's path, and must count and limit the call, or an agent gets past it without end
(`ToolCall` documents each, with a middleware of the first kind;
`a_per_route_limit_counts_and_refuses_a_route_tool_s_call` holds the last). The mark is no
authorization, since it says what the request is, not who sent it.

The call runs inside the app's tower layers and access log, which have seen the MCP request, not through them again, so the
access log has no line for the route's request, only the MCP request's `POST`: with the log on the
call writes an event of its own instead, under a target of its own
([Choice 61](061-access-logs.md)). This is a decision with a
security consequence: an `App::layer` that decides by path or method saw only a `POST` to the
endpoint's path and never decides for the call, so a route is reached past a layer's check
written for it. Layers are not run again because a layer is a tower `Service` the app puts
around the whole app, once, to see each client request once (a trace span, a body cap, a
limit of the app's requests, the access log), and an ordinary layer does not read Corten's
mark. The call's request carries `ToolCall` from when it is built, so a layer run on it could
see the mark, but tower's `ConcurrencyLimitLayer`, tower-http's trace layer and a rate limit
written as a layer do not look for it: run for the call, such a layer would count the one
client request twice and log it twice, and a limit of one place would wait for the place the
MCP request holds until that request's deadline ends both. Middleware is Corten's, and its
documentation and `ToolCall`'s tell it how to read the mark. A check that decides by route or
method is middleware's to make, which sees the call as its route's request:
`App::layer`'s documentation, `ToolCall`'s and the guide say so.
What the layers or a middleware put in the MCP request's extensions does not reach the route
(below); no plan answers
it, since a plan reads what Corten's connection noted of a head this request does not have. The route's deadline bounds
the call, but the connection it came on keeps the MCP request's deadline for shutdown
(`client::Unbound`): that is the request the connection read and answers. The call carries
the MCP request's HTTP version, scheme and authority, the headers the client sent
(`agent::Sent`, kept by the router before the stages and any middleware run, so a header the
app's middleware or the endpoint's area's or API's adds or rewrites on the MCP request, a
trusted identity header among them, does not reach a route in another scope, which a client's
own request to that route would not carry either; an `App::layer`'s, which runs before the
router, does: one a layer adds to every request reaches the route as it would on the
client's own request to it, but one it adds on the endpoint's path alone, an `x-client:
verified` after a check it makes there, reaches the route too, which the client's own request
to that route would not carry, so the guide says to add such a header in middleware or on
every path) but those that
frame, encode, describe (a digest, language or range), negotiate or make conditional the MCP
request's own body and answer and those of MCP and Corten's runtime, and the client's
`PeerAddr` and `ConnectionInfo` (as `serve_wrapped_with` gives it: one an app's own connection
loop inserts comes without the means to copy it, and its route finds none), as the router found both
before the stages and any middleware run (`agent::Sent` too, so one a middleware sets on the
MCP request does not reach the route), and nothing else of the
MCP request's extensions (what an `App::layer`, a middleware or Corten's stages put there: the
route's request gets its own), so the route's own
`Identify` finds its caller as over HTTP, in each extractor form (`Caller<T>`,
`Option<Caller<T>>`, `Caller::find`), and its policy reads the same origin. For an endpoint
with a route tool the router copies, for each `POST` it is sent and before the stages, the
client's headers a call would forward, its `PeerAddr` and the connection's value (where the
request has one, as on a connection `serve_wrapped_with` serves). Only the body says whether
the message calls a route tool, so this is done for every message. Only the connection knows its
value's type, so the request says how to copy it (`client::ForwardInfo`, a function pointer in
its extensions): a `POST` alone does, as a message is one, and only to an app with a route
tool, which its router notes as the routes are made. A layer (`App::layer`) or a service
(`Server::serve_wrapped_with`) of the app's own may answer from a router with such a tool where
Corten cannot see it, so each `POST` to an app with a layer, or to such a service, says so. A call borrows its
endpoint's routes and its tool's input to send its request, and takes no count on either: by
reading the code, neither a message nor a call reads or writes anything other threads share
that an MCP message on main, or a client's own request to the route, does not. Every other route,
an endpoint without a route tool among them, pays one flag read in the router (in a build with
`agent`). The endpoint's
`Tools<A>` still decides who may call the endpoint at all ([Choice 93](093-tool-caller.md)).
A route on an area or API finds its caller with its own `Identify`: one that reads a bearer
token reads the token the MCP client sent for the endpoint and checks its audience as it
checks any, Corten neither widening it nor issuing another, so the route takes a token issued
for the endpoint's resource or refuses it (an area's `Identify` that accepts the endpoint's
audience accepts it on every route of that area, over plain HTTP as over MCP, so the tools'
routes get an area of their own, or check the audience themselves, when that reaches too
far); one that reads a session cookie finds a caller only when the MCP request carries that
cookie. A route that refuses its caller answers the call with the endpoint's HTTP status, as
[Choice 93](093-tool-caller.md) makes the endpoint's own refusal, so a client learns where to
get a token (MCP's authorization spec asks a 401 of a request without a valid token): on an
endpoint that found no caller (`Tools<()>`), or found one without a bearer token (an
`Identify` that takes a request without one as an anonymous caller, where the route's 401 is
still what tells a client with no token where to get one), a 401 is the endpoint's 401, with the challenge the
route sent when it is in the form `Challenge::param` writes (its `Bearer` one when it sent
several), or the endpoint's own (a cookie route's sign-in comes back as the endpoint's
`Bearer` challenge, which that route will not accept), its `resource_metadata` always the
endpoint's or none (a route's own is dropped, and a challenge left with no parameter is the
endpoint's own), since a client checks that the metadata names the resource it asked and
refuses another's (RFC 9728, section 3.3), the endpoint's scopes added under
`Tools::authorization` when the route named none (a route's own `scope` is kept: it says what
this call needs, RFC 6750 section 3, where the endpoint's say what it asks in general), and
`error="invalid_token"` when a bearer token was sent. On an endpoint whose `Tools<Caller<T>>`
found a caller for a request that sent a bearer token (an `Authorization: Bearer` line with a
token, `sent_bearer`), the endpoint took the request, and MCP clients answer any 401 by
authorizing again, then meet the same refusal, so a route's 401 there is the tool's
`Forbidden` failure, with the route's `detail` as its message. The rule reads that a token was
sent, not that the endpoint's `Identify` read or validated it, which Corten cannot see: an
`Identify` that admits anonymous callers and ignores a token it cannot validate turns an
expired token into "not allowed", with no sign to get a new one. So an `Identify` an endpoint
with route tools uses must refuse a bearer token it cannot validate, which the endpoint then
answers with its own 401 and `resource_metadata` before any call
(`an_endpoint_that_refuses_a_bad_token_answers_it_with_its_own_401`); the guide says so. A 403 whose `Bearer`
challenge says `error="insufficient_scope"` is the endpoint's 403 for that scope, named when it
is a list of scope tokens, its `resource_metadata` the endpoint's. Every other status is the tool's failure, with its Problem Details `detail` as the message: 403 is `Forbidden`
(the route refused the caller it found); 409, 410, 412 and 429 are `Refused` (429 keeps
`Retry-After`); 502, 503 and 504 are `Upstream` (503 keeps `Retry-After`, which says when to
try again for it as for 429); a redirect and any other 4xx are `Invalid`;
anything else is `Internal`, logged, not sent. A route the endpoint's app does not serve at
all is `Internal` for each call, whatever the arguments: the app's fault. Arguments that give
a path another of the app's routes answers (`new` for `/items/{id}` beside `/items/new`), or
none does, are `Invalid`, their message naming the path, since the caller can correct them.
A closure tool that fails with a `corten::Error` follows the same table, but a 3xx it was given
(`with_status`) is `Internal`, and its 401 and its 403 are always `Forbidden`, a 403 for a scope
too (a closure names a scope with `ToolError::InsufficientScope`), since such a failure is its
tool's result, in a 200 with no challenge, and the 401 that tells a client where to get a token
is the endpoint's `Identify`'s to give before any tool runs ([Choice 93](093-tool-caller.md)).
The status and `Content-Type` are read before the
body: a failure's body only when it is JSON, for its `detail`, up to 64 KiB (a document
Corten writes is far smaller); a success that is not JSON is `Internal`, its body not read. A
success is read whole, as a closure tool's output is, and parsed before it is sent, since a
middleware may have put its own bytes in it. A release build skips that parse for one body:
JSON Corten's own writer wrote, for a type whose `ToJson` promises a well-formed value
(`__well_formed`, [Choice 38](038-json-derives.md), whose trust in a hand-written `Serialize`
this shares). While the call polls its route the thread says so (`client::for_tool`), and
`Json` then asks the type and has the body say yes (`Body::json`), until anything takes its
bytes to change them; a body a middleware made, replaced or wrapped says no, and so does one
made on another thread or kept (`Public`). The answer to any other request is the body it was
before, its type not asked. A screen's document is always parsed, to take out its `data`. Of
the route's headers only `Content-Type`, `WWW-Authenticate` and a 429's or 503's
`Retry-After` are read; a `Set-Cookie`
is dropped, since an MCP client is not the browser the route sets it for and the endpoint's
answer would scope it to the endpoint's path, so an action whose result is a cookie (signing
in) is no tool. A call's result, and a tool failure its route answered, is personal
(`cache::Personal`), since the route answered its caller.
Not chosen: calling the handler with a method set of its own and a test signal, which skipped
every stage, so an area's middleware that checks a caller did not run for the tool (Value 4:
no route reaches the app another way); an override that hands the route the endpoint's
caller, which only the required `Caller<T>` read, which app code could forge, and which would
make a route's caller depend on the surface; going through the tower layers or the app's
access log again, which would count or log one client request twice, since an ordinary tower
layer does not read Corten's mark (above); sending the call through the routes `App::router`
made rather than the worker's own, which under `App::per_core` wrote each call's counts on
routes every worker shares; giving each message a count on the routes that answered it, a
shared write for every message to the endpoint, a call or not; keeping those routes' address
with each message for a call to find them by, in a list of the app's routes and its workers'
copies, under a lock every worker's calls took; a process-wide list of the connection value
types to copy, which every message read (under a lock, then with acquire loads); saying how to
copy the connection's value in every request's extensions, which cost an ordinary request on
such a connection about 211 instructions (1.2%: 17,449.4 against main's 17,238.7) for what
only an MCP message reads (each an earlier form of this Choice, the last a draft); taking the
client's address and the connection's value
from the MCP request as the endpoint's middleware left it (an earlier form too), so a `PeerAddr` or
`ConnectionInfo` a middleware set reached the route; a route at the tool's path that the
arguments miss as `Internal` (an earlier form too), which told the caller nothing it could correct;
forwarding the MCP request's headers as
the endpoint's middleware left them (this Choice's form before its sixth review), which let a
header that middleware adds or rewrites (a trusted identity header, an `Authorization` it
swaps) reach a route in another scope that a client's own request could not reach with it;
deciding the 401 by whether the endpoint's `Identify` read the token, which Corten cannot see;
a mark that tells a limit to skip every marked request, which a per-route or per-method limit
must not; running each middleware once for
the client's request, the call going past the app's middleware and an area's or API's the
endpoint shares with the route, which the MCP request had been through (this Choice's form
before its fifth review): such a middleware saw only the endpoint's path and `POST`, so one
that decides by route or method (one that guards `DELETE`, or a check on an admin prefix)
never decided for the call, and a route was reached past a check written for it (Value 4),
while what that form prevented, a rate limit counting a call twice and a concurrency limit
asked for a second place, the mark lets a middleware prevent, at the cost of the shared
middleware's work twice (below); a mark a header sets, or one app code can make, which a
client or a layer could put on a request of its own; passing every stage the MCP request went through, the
deadline and policy too, which would leave the route's request without its own deadline and
the checks its scope makes (they count nothing, so running them again costs only their work);
keeping two closures, a tool's and a route's, for one action; a route's 401 and 403 as the
tool's `Forbidden` result on an endpoint that found no caller, a 200 that tells a client with
no token nothing of where to get one, or on one whose `Identify` took a request with no token
as an anonymous caller, for the same reason; the endpoint's `scope` in place of the route's in
that 401, which names what the endpoint asks in general, not what the refused call lacks;
requiring `tool(idempotent)` of every write, which marked one that a retry
repeats as safe; a failure kind of its own for the tool (`ToolError` has the kinds the table
needs); `tool(post) = ".."`, a second way to write `tool = ".."`; letting the route's deadline
stage tell the MCP request's connection its deadline,
which made the connection's shutdown bound the route's, not its request's; the endpoint's body
limit on the route's successful answer, which no closure tool's output has; splicing a
route's JSON in unparsed because the route's type writes well-formed JSON, which a middleware's
bytes need not be (what the body says is of its own bytes); asking the type for every answer,
whose walk of its fields every `Json<T>` route paid, or keeping the function that answers in
every JSON body, 8 bytes more in each (both below); a route's 401 as the
endpoint's 401 on an endpoint that found the caller, even without `error="invalid_token"`,
which sends a client to authorize again, then to the same refusal; keeping a route's own `resource_metadata` in the endpoint's 401, which names another
resource's metadata, which the client refuses;
passing a route's `Set-Cookie` on in the endpoint's answer (above); and a write tool's
handler answering `Json<T>` or `Screen<T>` instead of `Mixed<T>`: `Json<T>` answers the
browser that posted the form without JavaScript with JSON, and `Screen<T>` the runtime's
submit with a whole page where it applies a patch, so the form would need a second handler,
while `Mixed<T>` gives each of its three clients the answer it reads from one handler, each
side written and checked by its type.

Stands on: measured (`tests::cache::what_an_mcp_call_costs` and
`tests::cache::what_a_wrapped_request_costs` under callgrind with jemalloc preloaded, 1,200
requests less 200 over 1,000, allocations as calls into the allocator, rustc 1.100.1 and
valgrind 3.26.0, on 2026-12-21: this form at `84c461232f`, each case counted twice, the two
counts within 1.2 instructions and with the same allocations, their mean shown; and, counted
earlier the same day, main at `0956f36678`, this branch's base (the wrapped test copied in,
which it lacks), and `326691ad30` (review 4's form, which ran the app's middleware once for a
route tool's call), each twice, within 3.4 instructions and by no allocation but in one of
main's `route` counts, 4 fewer over the 1,000 requests:
a call to a closure tool is 24,330.5 instructions and 51 allocations against main's 24,247.0
and 51, 83.5 (0.34%) more, one whose tool takes the caller 27,594.8 and 57 against 27,456.5
and 57, 138.3 (0.504%) more, a refused call 27,057.2 and 56 against 26,994.1 and 56, a call to a
tool the endpoint does not have 24,695.0 and 49 against 24,640.8 and 49, and `tools/list`
20,995.4 and 28 (counted later and in another build, below; main's test had no such case); a
route alone is 10,460.8 and 20 against
10,463.9 and 20, and one that takes its caller 13,301.8 and 26 against 13,302.3 and 26; in an
app with middleware of its own (one that writes six caching headers) a route is 18,704.6 and 27
against 18,712.1 and 27, and a closure tool's call 32,566.2 and 58 against 32,497.2 and 58. An
ordinary request on a connection `serve_wrapped_with` serves, in a build with `agent`, is
17,237.3 and 11 against 17,238.7 and 11 (a `GET` to an app with no layer; a `POST` on such a
connection to an app with an `App::layer`, or to a service of the app's own, also carries the
way to copy the value, which cost every request about 211 instructions in the draft below and
was not counted for these). A call to a route tool
is a closure tool's call and a request to its route: 34,434.2 and 64 for a `GET`, 39,623.7
and 79 for a JSON `POST` and 40,449.5 and 79 for a form's. With one header it forwards
(`MCP_FORWARD`, as a client's `Host`, which every HTTP/1.1 request carries, or its
`Authorization` would be) a `GET`'s call is 35,625.3 and 66 and a JSON `POST`'s 40,947.0 and
81. `tools/list` on an endpoint with route tools is 21,556.0 and 29 with no header to forward;
with one, a message that is no call pays the copy of the client's headers, 1,416.7
instructions and four allocations when the list was still built for each request, so that no
middleware can add to what reaches the route. The two `tools/list` figures are of the list
written once, when the endpoint's route is made: counted on 2026-12-24 at `3edc4e8115` (its
production code is `5fa9cae9b6`'s) by the same test (rustc 1.100.1, Callgrind with jemalloc
preloaded, (1,200 requests minus 200) / 1,000, medians of three runs of each build in
alternating order, each within 0.1 instructions; allocations from one run of each), in a
release build with LTO off and 32 codegen units, so they do not compare with the figures
around them. Its base `f9f8c157df`, whose test binary also held one test module more, built
the list for each request: 85,275.7 and 159, and 74,712.7 and 130 with route tools. Each
endpoint in the test has one tool, so what an app saves depends on how many tools it has and
how large their schemas are; the requests run in process, with no socket, no header to forward
and no access log. In an app with
middleware, a route tool's call runs that middleware for the route's request as well as for
the MCP request: a `GET`'s call is 50,381.2 instructions and 78 allocations against 45,302.5
and 71 at `326691ad30` (5,078.7, 11.2%, and 7 more) and a JSON `POST`'s 55,581.0 and 93
against 50,499.8 and 86 (5,081.2 and 7 more), where the same middleware costs a closure
tool's call 8,235.7 and 7 (its call with the middleware less without). That is this
feature's own cost, not a fix's: route tools are not on main and `326691ad30` is this feature's earlier form, so the
[correctness-cost policy](../../CONTRIBUTING.md#accepting-a-correctness-cost), which is for a fix
to code on main, does not decide it. It is accepted because the order README.md (Values) gives
when two values conflict puts correctness and security before performance: only a middleware
that runs for the route's request sees the route's method and path and can decide for them
(an authorization check, a limit of one route's requests), and the cost is paid only on that
path: closure tools, other MCP messages and every other request counted as above. It grows
with what the app's middleware does; it is instructions, not cycles or time, which were not
measured, and no middleware but this one was counted. The test that the design holds,
`every_middleware_sees_a_route_tool_s_call_as_its_route_s_request`, fails on `326691ad30`
(run there with the mark's column taken out of what its middleware records, as that commit
has no `ToolCall`): the app's middleware saw `POST /derived/mcp` twice and never the routes'
`GET /derived/items/1` or `DELETE /derived-api/things/2`. A middleware that only adds headers
to its answer decides nothing for the call, and the tool's result takes nothing of them, so it
may pass a marked call on, as `ToolCall` says
([#3547 A route tool's call pays the app's middleware twice: about 5,080 more instructions and 7 allocations in an app with a six-header middleware](https://github.com/corten-run/corten/issues/3547)).
With the six-header middleware doing so (`MCP_CDN=passed`), at `289563bd2b` on 2026-12-21, a
`GET`'s call is 44,946.8 instructions and 71 allocations against 50,656.2 and 78 without, and a
JSON `POST`'s 50,125.6 and 86 against 55,838.0 and 93 (medians of three counts, within 1.1):
5,709.4 and 5,712.4 fewer, and the 7 allocations of its second run. Corten cannot do this for
the app: it cannot tell a middleware that only adds headers from one that decides.
An endpoint without a route tool, which main has, is of the kind whose cycles CONTRIBUTING asks
for, since no case of the Request Cost kit sends an MCP message, and so are the `POST`s above
that carry the way to copy a connection's value: by the maintainer's rule that a tiny change in
instructions needs no cycle reading, applied here on 2026-12-21, a call's at most 0.504% more,
with no allocation more, and those `POST`s' about 211 are accepted on the counts, so what
they cost in cycles is not known.
Without the parse of JSON Corten wrote (above), card-market's `items.get` (`tool_cost`) was
counted at `717941ed2a` against main at `bc3997308a` on 2026-12-22, release with jemalloc, 1,200
calls less 200, the middle of three runs, which are within 1.3 instructions of each other. The
closure tool it was is 271,704.4 instructions and 90 allocations a call; the same read as a
route tool is 405,928.3 and 108 with the parse, and 283,418.0 and 107 without: 122,510.3 fewer,
91.3% of what the route cost over the closure. The other 11,713.6 (4.3%) and 17 allocations are
the route's own stages, the app's middleware and the answer's head. An ordinary `GET` of a
`Json<T>` route in the same builds (`what_a_json_route_call_costs`) is 10,067.7 instructions
against 10,074.6 for a type of one field and 10,673.9 against 10,681.9 for one that holds three
others, with 19 allocations for the first and a body's box of 40 bytes in both builds: what it
pays, in a build with `agent`, is one read of a flag of its thread. The two forms not chosen:
asking the type for every answer was 39 instructions more for one field and 426 more for a type
that holds others (a review's count, with types of its own, at `6f6d58fbeb`), and keeping the
function that answers made each JSON body's box 48 bytes (at `4a6fd6c891`). No case of the Request Cost kit
sends a tool's call or builds with `agent`; the call is far fewer instructions and the flag's
read a tiny change, so by the same rule both are accepted on the counts, and their cycles are
not known.
The Request Cost kit's `page`, `json`, `screen-json`, `post`, `text` and `get-browser` were 5
to 8 instructions fewer at `fef01d5a32` than at `34825cb719` and `page-browser` 51 more
(208,556 against 208,505), each with the same allocations and the same answers but the
shell's key, which the build's ID sets; its probe builds Corten without `agent`, and it was not
counted again for this round, whose ordinary requests are the `route` and wrapped cases
above; what other threads share is not in a count: by reading the code, neither a message nor a
call takes a lock, a count or a shared atomic beyond those of an MCP message on main and of an
ordinary request to the route); reasoned (a tool call that reaches its route as a
request does keeps one set of stages, one caller lookup and one refusal path for each action,
and the build refuses what cannot be one); platform (HTTP's status classes, MCP's tool result and error
envelopes, RFC 9457's `detail`, RFC 6750's `scope`); value (Value 4, no route reached another
way and mistakes caught at build; Value 5, one way to find a caller; Value 8, one server for
every surface).

Revisit when: a route tool needs an input that is not one JSON object of named values (a
`#[route(prefix = ..)]` family, a body that is not a struct, a streamed body), or an output
that is not one JSON value; a route generic over a type should be a tool; MCP defines a
per-call idempotency key or a status-specific error the table cannot say; a plan should answer
a tool's call; an app needs a forwarded header this Choice withholds, or one it forwards proves
unsafe to forward, or a route's response header it drops (a `Set-Cookie`) in a tool's answer;
a middleware needs more than the mark to tell a tool's call from its MCP request; a tool's result
takes a header of its route's answer that it drops now (then a middleware that adds it must run);
or a route
tool's call costs more over a closure tool's than measured above.

Last checked: 2026-12-24, at `3edc4e8115`, the counts of `tools/list` above;
2026-12-22, at `446be34a89`, which types' answers a release build parses, flattened
fields included ([Choice 38](038-json-derives.md)); 2026-12-22, at `717941ed2a`, the counts of
`items.get` and of a `Json<T>` route above, `Body::json` in `crates/corten/src/body.rs` with
`only_json_corten_wrote_whole_is_known_well_formed`, and the route-tool tests in
`crates/corten/src/agent.rs` (`derived_routes`, among them
`a_route_tool_s_answer_an_app_s_own_to_json_wrote_is_parsed`,
`every_middleware_sees_a_route_tool_s_call_as_its_route_s_request`,
`a_route_tool_s_call_goes_through_its_worker_s_own_routes`,
`a_limit_that_skips_a_tool_call_counts_each_call_once`,
`a_limit_of_one_place_that_admits_a_tool_call_answers_it`,
`a_middleware_that_only_adds_headers_may_pass_a_route_tool_s_call_on`,
`a_per_route_limit_counts_and_refuses_a_route_tool_s_call`,
`an_endpoint_that_refuses_a_bad_token_answers_it_with_its_own_401`,
`a_header_the_endpoint_s_middleware_adds_does_not_reach_the_route`,
`a_client_cannot_mark_its_request_a_tool_call`,
`a_route_s_401_is_the_endpoint_s_unless_the_endpoint_took_the_request_s_token`,
`a_route_tool_s_route_reads_the_client_s_address_and_the_connection_s_value`,
`a_peer_or_connection_value_the_endpoint_s_middleware_sets_does_not_reach_the_route`,
`arguments_that_reach_another_route_are_the_caller_s_to_correct` and
`only_a_post_to_an_app_with_a_route_tool_says_how_to_copy_the_connection_s_value`, the doctests on
`ToolCall`, `RouteTool` and `Mixed`), `RouteEndpoint`, `Reentry` and
`Dispatch::bind_route_tools`, by which a call goes through its worker's own routes, and
the router's call to `agent::sent` in `crates/corten/src/router.rs`, `ForwardInfo` and
`forwarded_info` in `crates/corten/src/client.rs`, the generation in
`crates/corten-macros/src/routes.rs`, and card-market's `alerts.create`; 2026-12-21, at
`7fe17c1615`, those of `crates/corten` again, with the cases of a connection value an app's own
loop inserts and of an app with a layer; 2026-12-21, the
counts above at `84c461232f`, `0956f36678` and `326691ad30`, each counted
twice, the middleware test failing on `326691ad30`, and the Request Cost kit's at
`fef01d5a32`; 2026-12-23, at `366721c008`, `tool(get)`: `collection_routes` and its tests in
`crates/corten/src/agent.rs`, and what the build refuses in `crates/corten/tests/handler_message.rs`
(`a_read_tool_that_cannot_be_one_says_why`).
