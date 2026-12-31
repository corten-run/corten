# <a id="choice-access-logs"></a>**Access logging is an opt-in `App` switch, off in every app the template's included, and an event through the existing tracing subscriber after the response is finished.**

[Back to the design index](../design.md#choices)

`App::access_log(true)` emits an `INFO` event with target `corten::access`, with method,
path without the query, the route that answered when one did, final status, final body's known size
(or `"stream"`) and elapsed time until the response is ready. A final informational status
replaced by an empty `500` is logged as `500` with zero bytes. For a `101`, or an answer
that would open a `CONNECT` tunnel, the own connection can still replace the status. The
router leaves the event in the answer's extensions until the connection knows the final status
([Choice 78](078-own-http1.md)); the event records it once, with zero bytes, in the tracing
span the router answered in, if there was one. Where no connection of Corten's settles that answer (a tower
service around the router replaced it or edited its status, another server has it, or its
connection failed before writing the head), the event is written as the answer's last copy
drops, with the router's own status, which is what the line of any other answer has there. A response
future dropped before it is ready writes nothing; a ready response's line is not changed by a later
disconnect. It sees the host check's
`421` and `400`, cross-site refusals, error-page replacements, conditional `304`s, compression and
app layers. It never polls a body to count it, so a live stream is logged when its answer
is ready, not at a close it may never reach; a body HTTP gives no content (a `204`, a `304`,
a `1xx`, a `2xx` to `CONNECT`) counts zero. The existing subscriber still owns formatting,
escaping and routing, including a filter on the line's fields: the check before a request
names them. No access-log format or dependency is added. With logging off, the wrapper is
absent: it reads no clock and keeps no route.
Ordinary enabled requests keep the route beside the answer's future, without a response
extension, second wrapper or URI clone; the route's name is the router's own `Arc<str>`,
counted, not copied. Only an app with tower layers
needs a shared route handoff: a layer can dispatch
on another task and replace the whole response, defeating both response extensions and
task-local storage, so a layer that sends clones of one request to several routes is logged
with the last one matched. The enabled wrapper repeats the route-name lookup in an index built
only when enabled, separate from normal dispatch so its lookup keeps its original caller,
and makes the two decisions after the match that dispatch makes: a segment without the text
its route writes after a parameter is the app's `404`, and a path an API's prefix holds that a
route outside it matched is the API's (`Scopes::foreign`, the stages' check), so neither names
a route. Disabled dispatch has no recording branch, additional caller or logging index.

The request a route tool's call sends its route ([Choice 95](095-route-tools.md)) reaches it
inside the log, so no line names it, and a `DELETE` an agent makes would be read only as a `POST`
to the endpoint, as a `tools/list` is
([#3560 A route an agent calls through a route tool writes no access line, so its write is logged only as POST /mcp](https://github.com/corten-run/corten/issues/3560)).
With the switch on, that request writes an `INFO` event with target `corten::access::tool`: the
tool, and the method, path, route and status it reached, with the time to the route's answer.
A call that ends before the route answers (the endpoint's own deadline, a client that left)
writes it without a status, where a client's dropped request writes no line: the MCP request
may still be answered and logged as a `503`, and the route may have done its work, which
nothing else in the log would say. Where an API's prefix holds the path and the API answers
in the route's place, it names no route, as the line does.

It is a target of its own because the call is no client request: who counts `corten::access`
events still counts those alone, and a filter on `corten::access`, which a subscriber reads as
a prefix, takes both or turns both off. It is not fields on the MCP request's line, which would
need the endpoint to hand them out through the stages and the app's layers, on every request
with the switch on, and which would put a second status and path beside the ones the line is
about. It gives no size, since the route's answer is read into the tool's
result, and names no caller, as a line names none. A closure tool's call sends no request, so it
writes none: what a closure did is the app's to log. With the switch off a call makes one test.

Counted on 2026-12-21 (`tests::cache::what_an_mcp_call_costs`, whose `MCP_ACCESS` turns the
switch on; release build, rustc 1.100.1, Callgrind with jemalloc preloaded, (1,200 requests
minus 200) / 1,000, medians of three runs of each build in alternating order). "Before" is
`9c8dc5d90d`, the `main` this change was merged with, given this change's `log.rs` and
`tests/cache.rs` so that it has the same counter; "after" is `e4a0955de8`. Instructions a
request:

| Case | Access event | Before | After | Change |
| --- | --- | ---: | ---: | ---: |
| Closure tool's call | Off | 24,353.5 | 24,353.5 | 0 |
| `tools/list` | Off | 60,895.6 | 60,895.5 | 0 |
| Route tool's call, a `GET` | Off | 34,504.6 | 34,545.7 | +41 |
| Route tool's call, a JSON write | Off | 39,682.5 | 39,721.6 | +39 |
| Route tool's call, a `GET` | Accepting | 35,624.8 | 36,633.0 | +1,008 |
| Route tool's call, a JSON write | Accepting | 40,805.0 | 41,783.9 | +979 |
| Route tool's call, a `GET` | Formatted | 40,839.8 | 47,461.2 | +6,621 |
| Route tool's call, a JSON write | Formatted | 46,027.8 | 52,721.2 | +6,693 |

With the switch off a route tool's call costs about 41 instructions more (0.12%) and allocates
nothing more, and a call that is no route tool's costs nothing more. With it on, the event
costs about 1,000 and 2 allocations before a subscriber formats it, and about 6,700 with
Corten's own. No case of the Request Cost kit sends an MCP message, so CONTRIBUTING asks for
cycles; by the maintainer's rule that a tiny change in instructions needs no cycle reading,
applied here on 2026-12-21, the 41 are accepted on the count, and what they cost in cycles is
not known.

Measured with CONTRIBUTING's request-path count (release build, Callgrind 3.19, (1,200
requests minus 200) / 1,000, three runs in alternating order;
`log::tests::what_an_access_request_costs`, an unlayered app answering through `oneshot` with
the body collected). "Before" is `38587c414` with only that test added (its framework and
lockfile are those of `main` then); the others are `65ac1dc47`, this change merged with `main`
at `e006be831`. Instructions per request, median [min, max]:

| Request | Before | Off | On | Accepting subscriber |
| --- | --- | --- | --- | --- |
| Parameter route | 17,681.0 [17,680.9, 17,681.1] | 17,679.0 [17,678.9, 17,679.1] | 27,299.7 [27,258.1, 27,300.7] | 19,101.1 [19,101.0, 19,102.6] |
| Unknown URL `404` | 19,135.0 [19,135.0, 19,135.0] | 19,123.0 [19,122.9, 19,123.1] | 27,307.7 [27,307.5, 27,314.4] | 20,505.0 [20,505.0, 20,505.0] |

The line adds 9,619 (54%) and 8,173 (43%). Preparing the event and handing it to `tracing`
is about 1,400 of that (the accepting subscriber takes the event and writes nothing); the rest
is Corten's subscriber formatting the line (timestamp, fields, escaping) into its buffer and
handing the bytes to a sink that discards them. Writing them to stdout is not counted: its
system call, and any wait when stdout is a slow pipe or terminal, come on top, as do an app's
tower layers and their shared route handoff. With the switch off a request costs 2 and 12
instructions fewer than before, and the ranges do not overlap, but the off path runs nothing
of the feature: this is code layout, not saved work.

The switch follow-up ran the same in-process test again, with all crate features, Rust
1.100.0 and Callgrind 3.24.0 (no allocator preload). Three 1,200-minus-200 pairs per route and
subscriber setting alternated commit order. `0a90cf296` is the request-bodies merge base,
`3996135e7` is the immediate parent of `c4bc4b1cd`, and `d170f412a` changes the access check.
At `d170f412a` the GET skipped the second method comparison, and only native offers and
CONNECT requests marked by the own connection needed the response-status check for deferral;
an ordinary GET looked for its marker before the extractor could take it, and neither measured
route had one. Since 2026-12-29 no request is asked for a marker but a `CONNECT`: the event of
every `101` waits for the connection. These figures are instructions per request, median
[min, max], not socket or output costs, and are compared within this run, not against the
older toolchain:

| Route | Access event | `0a90cf296` | `3996135e7` | `c4bc4b1cd` | `d170f412a` |
| --- | --- | ---: | ---: | ---: | ---: |
| Parameter route | Off | 13,163.0 [13,163.0, 13,163.0] | 13,098.0 [13,098.0, 13,098.0] | 13,098.0 [13,098.0, 13,098.0] | 13,098.0 [13,098.0, 13,098.0] |
| Parameter route | Formatted | 22,323.9 [22,307.6, 22,327.6] | 22,260.4 [22,253.5, 22,325.3] | 22,299.7 [22,251.8, 22,307.8] | 22,295.5 [22,265.0, 22,296.3] |
| Parameter route | Accepting | 14,564.6 [14,564.6, 14,564.7] | 14,521.6 [14,521.6, 14,521.7] | 14,521.7 [14,521.6, 14,521.7] | 14,515.6 [14,515.6, 14,515.6] |
| Unknown URL `404` | Off | 19,609.3 [19,609.3, 19,609.4] | 19,632.3 [19,632.3, 19,632.3] | 19,632.3 [19,632.3, 19,632.4] | 19,632.3 [19,632.3, 19,632.3] |
| Unknown URL `404` | Formatted | 27,504.0 [27,487.8, 27,504.8] | 27,537.3 [27,532.6, 27,552.8] | 27,533.9 [27,533.7, 27,534.0] | 27,541.0 [27,525.4, 27,542.4] |
| Unknown URL `404` | Accepting | 20,919.0 [20,919.0, 20,919.0] | 20,963.9 [20,962.8, 20,964.0] | 20,964.0 [20,964.0, 20,964.0] | 20,958.0 [20,958.0, 20,958.1] |

Against `c4bc4b1cd`, the accepting subscriber reads about six fewer instructions on each
route, with logging off unchanged to a tenth of an instruction. Formatted medians move
-4.2 and +7.1, inside overlapping ranges. Formatting includes the timestamp and elapsed
duration, which are not held fixed by the count; the exact source of that spread was not
isolated. With just the accepting subscriber, the cost above Off is still about 16
instructions higher on each route than at the stack base.

Not chosen: an app middleware, which cannot see early refusals or the response after
the error page, conditional GET and compression; a tower layer each app writes, which
repeats framework knowledge and dependencies; always-on logging, which changes existing
apps and charges apps that already log at their proxy; enabling it in the app `corten new`
writes, which would charge every new app the measured cost for a line its proxy may already
write; carrying dispatch's own match out to the log, which would put a check in the request
path of every app, logging or not; a separate text format such as
Common Log Format, which makes logs a second output channel beside tracing; or wrapping
every body to count bytes and time to close, which costs streams for a different measure.

Stands on: reasoned (the outer router boundary sees every stage and app layer; the own
connection sees the subsequent switch decisions and reuses the router's event for those
answers; unknown-size bodies cannot be counted without polling them);
measured (the instruction counts above);
bet (deployments that want a request line from the app set the switch, and the rest already
log at their proxy); value (README Values 1, 6 and 7, and the conflict order's performance at
the user's end before developer convenience: the line is opt-in, shares the existing
subscriber and adds no dependency).

Revisit when: an app needs body-completion timing or actual streamed byte counts rather than
response-readiness timing and a stream marker, or a tracing event cannot express the fields
an operator needs without a separate log format; or an enabled line costs a small share of
a request (then the template could turn it on); or the switch off costs more than the
measured difference above; or the stages decide after the match in another way the index
does not repeat; or the HTTP server Corten runs on sends a final informational status other
than `101` (then the line logs it as itself), or another transport can replace a response
after the access event has been written.

Last checked: 2026-11-16, the request stages, final HTTP handling, the API boundary and
subscriber read, at `f5f2132aa`; 2026-11-17, hyper 1.12's HTTP/1 server answering a final
`100` and `103` with an empty `500` over a socket, at `67d888836`; 2026-11-17, a subscriber
filtering on the line's fields, a `CONNECT` tunnel's empty answer over a socket, and the costs
above, at `65ac1dc47` against `38587c414`; 2026-11-24, the line for the host check's `400`
and `421`, at a route through the stages and at one that says `unstaged`, by `log::tests` at
`b231f99d0` (the costs above were not taken again); 2026-11-28, the access event and the HTTP/1
wire status for final `102` and `101` in `http_1_final_informational_answer_logs_its_wire_status`
at `b079aeba9` (the costs above were not taken again); 2026-11-29,
`access_logging_counts_the_final_status_once` at `74fa66f5e` compared the access event to
the wire for a committed 101 and each own-connection replacement (400, 500 and 501);
2026-11-29, the original access-cost test repeated at `0a90cf296`, `3996135e7`, `c4bc4b1cd`
and `d170f412a` as above, with the wire-status test repeated at `d170f412a`; 2026-12-21, a
route tool's call and its event (the tool, a call the endpoint's deadline ends, a path an
API answers) by `a_route_tool_s_call_writes_its_event_under_the_access_log` and
`a_route_tool_s_call_its_route_did_not_answer_writes_what_is_known`, and what it costs, at
`e4a0955de8` against `9c8dc5d90d` as above (the other costs were not taken again);
2026-12-29, one event for each `101` of a router inside a tower service, where the service
keeps, replaces, edits or copies the answer, calls the router on another task or rebuilds the
request, each in the service's span, by
`access_logging_counts_a_101_once_whatever_a_service_around_the_router_does`
at `3fd35f1782` (the costs were not taken again: the event waits for a `101` or a `CONNECT`
alone, and any other request does one marker look less).
