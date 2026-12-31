# <a id="choice-head-size"></a>**A request's head may be 32 KiB unless the app raises it, and connections stay unbounded.**

[Back to the design index](../design.md#choices)

In the original measurements, hyper's ceiling was its read buffer, about 400 KiB, so a client
that sends large heads and never finishes them held that much per connection for the header
timeout: 4,000 of them took card-market to 913 MiB of its 1 GiB. 32 KiB matches nginx's limit
(four 8 KiB buffers, no line over 8 KiB) and Kestrel's for headers (with 8 KiB more for its
request line), and it holds what Corten itself sends: its cookie (`corten-zone`) and headers
(`corten`, the notice) are a few hundred bytes, as is a route's URL. A head that reaches the
limit before it ends, or ends past it, is refused, as is one with more than 100 header lines,
mostly with an empty 431 (a 400 where the parser finds it malformed first, a 501 where a method
longer than any registered one fills the limit); a well-formed head within the limit and 100
header lines whose target is over 65,534 bytes gets 414, and
[the app guide](../guide/app.md#cortens-own-connection) gives further refusals of a head. These
refusals never reach the app and carry none of its headers, and a client still sending the rest
of a head may see the connection reset instead, since the connection drains only briefly before
it closes. The byte limit bounds the head itself, and also a chunked body's trailers; the
header count has no setting of its own.
`App::max_request_head` raises it for an app whose requests carry more. In the original
measurements on hyper at 32 KiB, 4,000 unfinished heads took card-market (one CPU, 1 GiB) from
3.4 to 225 MiB, about 57 KiB a connection, since its read buffer grew past the head it held, and
300 KiB heads were answered 431 with memory at 1.3 MiB
([#856 App::max_request_head: a request's head may be 32 KiB unless set (#822)](https://github.com/corten-run/corten/pull/856)).
Memory not given back after a flood is the allocator keeping freed pages, not something kept per
connection; [Performance](../performance.md#memory-after-a-flood-of-heads) gives the figures for
repeated floods and each allocator
([#852 Memory a flood of unfinished request heads takes is not given back when the connections close, and each flood grows it further (217 to 464 MiB over eight)](https://github.com/corten-run/corten/issues/852)).
`App::max_connections` stays unbounded unless set, as Kestrel's is: Corten cannot tell how much
memory the process has to spare or how many connections its traffic needs, and a cap chosen for
one host refuses real visitors on a larger one or does not protect a smaller one. The guide gives
[the connection budget](../guide/app.md#connection-budget), including a read buffer grown for
an earlier request body. The historical hyper head measurements compare allocator behavior,
not the memory budget of Corten's own connection. An app exposed directly sets the cap from
its container's memory; a proxy in front bounds connections and heads before they reach
the app. The process's limit on open files is not a memory budget, includes the app's own
files and outbound sockets, and is raised as the app starts ([Choice 100](100-open-files.md)).
The starter does not choose a cap without a deployment budget
([#2603 Decide whether serve caps connections by default: slow readers and undeadlined bodies are bounded only by max_connections](https://github.com/corten-run/corten/issues/2603)).

Stands on: bet (an app's requests fit in 32 KiB: Corten's own headers and cookie are a few
hundred bytes); measured, runs not recorded (under hyper's own ceiling, 4,000 unfinished heads
took card-market to 913 MiB of its 1 GiB); measured, one flood each (at 32 KiB the same took it
from 3.4 to 225 MiB, and 300 KiB heads were refused with memory at 1.3 MiB); platform (nginx's
and Kestrel's limits); reasoned (Corten cannot see how much memory the process has to spare, so
connections stay unbounded).

Revisit when: apps raise `App::max_request_head` for ordinary traffic (large cookies, long URLs);
the read buffer a fresh connection grows while reading its first head no longer holds
memory proportional to that head (a buffer kept from an earlier request, head or body, is
the connection budget's, above); or Corten can read the memory its container is given
(cgroup v2's `memory.max`) well enough to choose a bound for connections.

Last checked: 2026-12-08, the native head bound in `crates/corten/src/h1.rs` at `211d98fd0`;
2026-11-04, the floods, recorded at `a4214e4a`; 2026-11-04, nginx's and Kestrel's
limits, as written at `a4214e4a` with no versions named, and not read since; 2026-11-06, hyper
1.12.0's read buffer, 8 KiB and 400 KiB more.
