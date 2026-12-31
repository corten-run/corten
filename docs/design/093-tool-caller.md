# <a id="choice-tool-caller"></a>**An MCP tool finds who is calling as a route's handler does: it takes a `Caller<T>`, found by the app's `Identify` once for every request to the endpoint, and the refusal is that `Refused`.**

[Back to the design index](../design.md#choices)

`Tools<A>` is typed by the first argument every tool takes, `()` for anyone or one
`Caller<T>` (sealed in `agent::ToolCaller<S>`), and `Tools::route::<S>()` takes it only where
`T: Identify<S>` for the state `S` its route is made for (`.with_state(state)`). So a key or
token looked up in a store, async and with the routes' state, serves the tools as it serves the
API routes that read it ([Choice 27](027-caller-types.md)), and a rule the tools share with
routes is a caller type over the token-reading one that reads it with `Caller::find`. `T` reads
the request's own credentials (`caller::bearer`), not a session cookie: tools found by a page's
session would let a page on an origin the app allows call them with its visitor's cookies, and
a cookie-only `Identify` that answers `Refused::sign_in` gives an agent a `Bearer` challenge it
cannot meet. An `Identify` for another state, or tools of
one endpoint taking different callers, does not compile (the `compile_fail` doctests in
`crates/corten/src/agent.rs`). The endpoint finds the caller from the request's head before it
reads the body, as a route's `Caller` is found, on every request (`initialize`, `tools/list`
and `ping` too), and every answer it then gives is that caller's (`cache::personal`). A
refusal is answered in JSON-RPC's envelope with a `null` id, since the body that holds the id
was not read (JSON-RPC 2.0, 5): the refusal's status and message (or the status's), its
`Retry-After`, and its challenge, to which an `Authorization` adds RFC 9728's
`resource_metadata`, and to a `Bearer` one its scopes (RFC 6750 3), unless the challenge names
them, and to a `Bearer` 401 for a request that sent bearer credentials `error="invalid_token"`
unless it names an error (RFC 6750 3.1). A caller sent to sign in, which an agent cannot follow,
gets the endpoint's own challenge, and one that cannot be looked up now a 503 whose error is
logged and not sent, as a route's is. The mismatch the issue names, a header closure next to
the route's `Identify`, ends: the refusal comes from one place for both surfaces.
Not chosen: keeping `Tools::auth(|headers| ..)` beside it, a second way to find a caller
(Value 5) that is synchronous and sees only the headers, not the routes' state, so a key in a
store is a blocking call or a cache of the app's own, and whose refusal was a 401 with no
message (`ToolError::Unauthorized`) or a tool result, never a 429 or a 503; a deprecation
period for it, which Corten has not kept before 1.0 (a breaking change ships with its changelog
note); finding the caller per tool call rather than per request, which leaves `initialize` and
`tools/list` open (the old `Authorization` path already checked every request) and reads the
body before a refusal a route would give unread; a caller per tool (`Option<Caller<T>>`, or two
types on one endpoint), which would look up per tool and is not one an app has needed: tools
open to anyone go on an endpoint of their own; and reading the id from the body to put on the
refusal; refusing a caller type that reads a cookie, which Corten cannot see from outside the
app's `Identify`, and which a check of the request's headers would get wrong both ways (an API
key in a header of the app's own, a browser that sends cookies beside its token): the guide and
`agent`'s documentation say it instead. What an app sees change: `tools/list`, `initialize` and `ping` without credentials are a 401
on an endpoint whose tools take a caller, a refusal's id is `null`, a request is refused for
its caller before its `MCP-Protocol-Version` is read (which is still a 400 when unsupported),
a token check that answered `ToolError::Invalid` (a 400 `invalid_request`) is now its `Refused`
401, a lookup that fails is a 503 (was a 500), on an endpoint without `Tools::authorization` a
refusal that is not a 401 (a 403, a 429, a 503) is that HTTP status, not a tool result with
`isError`, and an endpoint with no tools
names its caller, `Tools::<()>::new`. Deriving the tool from the route
(`#[route(.., tool = "..")]`, so each action is written once) is
[Choice 95](095-route-tools.md), not this one.

Stands on: measured (`tests::cache::what_an_mcp_call_costs` under callgrind with jemalloc
preloaded, 1,200 calls less 200 over 1,000, two runs of each case at `c628fc8d6c` and at
`79506a72d4`, which agreed within 1.2 instructions, the first shown: a call to an endpoint
whose tool takes the caller is 27,061.8 instructions and 58 allocations against 25,420.5 and
55 with `Tools::auth`'s closure, 1,641.3 (6.5%) and 3 more, and a call to an endpoint for
anyone 23,751.9 and 51 against 23,673.0 and 51. A route's handler that takes the same
`Caller` is 12,900.0 and 27 against 9,969.6 and 20 for the same handler without it, 2,930.4
and 7 more, where the endpoint whose tool takes it is 3,309.9 and 7 more than the endpoint for
anyone. Callgrind puts the endpoint's 3 allocations over `Tools::auth`'s in the lookup a
route's `Caller` makes as well: the cell for it and the list of cells on the request's
`Signal`, which keep it for the request's other readers (`Caller::find`, the error page), and
the copy the tool takes while the cell keeps its own. So the endpoint pays about what a route
pays to read a caller, and 1,641.3 instructions and 3 allocations a call more than the closure
it replaces, a cost the maintainer accepted for one way to find a caller on 2026-12-20
([decision](https://github.com/corten-run/corten/pull/3499#issuecomment-7887349576)). These
counts were read before
[#3502 Keep the first value a request stores on its Signal inline](https://github.com/corten-run/corten/pull/3502),
which keeps a request's first kept value inline and so removes the list's allocation for a
request that keeps one. Counted again with it on 2026-12-20 the same way, two runs of each, with
rustc 1.100.0 and `--features agent` (so not comparable digit for digit with the counts
above), at `7339283315` and, with [Choice 94](094-mcp-apps.md)'s views, at `d0c7cda9e3`: the
endpoint whose tool takes the caller is 26,916.6 instructions and 57 allocations against
23,724.9 and 51 for the endpoint for anyone, 3,191.7 and 6 more, and 26,909.7 and 57 against
23,719.8 and 51, 3,189.9 and 6 more; the runs of each agreed within 0.1); platform (RFC 9728 5.1 for
`resource_metadata` in `WWW-Authenticate`, RFC 6750 3 and 3.1, JSON-RPC 2.0 5 for a `null` id
when the request's cannot be read, and the MCP 2025-11-25 authorization spec, whose server
answers a request without a valid token with a 401 naming its metadata); reasoned (one lookup per request, made before the body
as a route's `Caller` is, is the same `Identify` and `Caller::find` a route runs, so a route
and a tool cannot disagree on who is asking or how a refusal reads); bet (an app's tools share
one caller type, as a routes module's `caller = T` does); value (one way to find a caller, Value
5, ahead of keeping the closure for convenience; security first in the order: every request to
a checked endpoint is identified, and its answers are never shared).

Revisit when: an app needs tools for anyone and tools for a caller on one endpoint, or a caller
per tool; MCP specifies an error id or envelope for a request refused before its body is read;
an app's tool needs a refusal `Refused` cannot say (a 400 for a malformed token); or a call to
an endpoint whose tool takes the caller, counted as above, costs more than 5% above 3,309.9
instructions, or more than 7 allocations, over the same call to the endpoint for anyone.

Last checked: 2026-12-19, the tests and `compile_fail` doctests in `crates/corten/src/agent.rs`,
the cache tests in `crates/corten/src/tests/cache.rs` and card-market's MCP test at
`79506a72d4`, and the callgrind counts above; 2026-12-20, the callgrind counts taken again at
`7339283315` and `d0c7cda9e3`, and the tests in `crates/corten/src/agent.rs` and the MCP cache
tests at `d0c7cda9e3`.
