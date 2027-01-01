# <a id="choice-connection-info"></a>**A connection's handshake value reaches requests through an opt-in typed extension.**

[Back to the design index](../design.md#choices)

`serve_wrapped_with` takes a step returning `(Io, T)`, where
`T: Clone + Send + Sync + 'static`, and inserts `ConnectionInfo<T>` into each request's
standard `http::Extensions`. A handler takes that extractor; `Identify` borrows it with
`ConnectionInfo::of`. Reading it makes the answer private, like reading `ClientIp`, but
a page whose layout depends on the caller still uses `Caller`: an arbitrary handshake
value is not required to be hashable or to identify a layout. An app groups several facts
in one struct and uses `Arc` for a value expensive to clone. The wrapper prevents a value
of a framework extension's type from replacing that extension.
A router served with no `App` ([Choice 28](028-fixed-stages.md)) has it too: `Server` puts the
value there, not the app.
`ClientIp` marks its answer the same way: private, and not in the
[page's key](010-app-owns-document.md). A write often passes the address on (to an API with a
limit per client) where the page its form is on never read it. When the address was in the key,
the write's own page had another key than the page on screen, so the runtime loaded that page
again and what the write had said was lost
([#3810 A write that reads ClientIp and answers with its own page is reloaded instead of drawn, because the address keys the layout and the page it came from never read it](https://github.com/corten-run/corten/issues/3810)).
A `Caller` stays in the key, since the next person at the same browser must not meet the last
one's document ([Choice 27](027-caller-types.md)); an address does not tell those two apart, and changes for
one person who moves between networks. An element of the layout that draws from the address is
marked `page`, as one that depends on the page is. Not chosen: a second, unkeyed way to read the address,
which would leave the mistake one argument away and be two ways to do one thing.

The old `serve_wrapped` keeps its return shape, and `serve_on` still needs no step. Their
step returns a zero-sized no-data value selecting the unchanged, non-generic connection
service, not an optional box or a dynamic dispatch on every request. Only the new entry
point wraps that service to clone and insert an extension. All three use the same listener
loop, connection permit, watch and drain; the step still runs after accept, inside the
header timeout and connection limit.
The connection's task makes the step in a scope of its own and lends the connection served
on the IO it gives to one future, `until_done`, awaited once, so the task has room for the
larger of the two, not for both: what a task keeps across several awaits has room of its own
beside every await's, and what it keeps across one shares its room with the others'. A step
holds its stream while it runs (a TLS handshake holds a whole TLS connection). A task that
captured the step, or awaited the connection at several points, kept room for the step's
state beside the connection's for as long as the connection lived, and `serve_wrapped`'s
and `serve_wrapped_with`'s adapters, `async` blocks that awaited the step they captured, kept
room for it twice; they map the step's output with a combinator now. `until_done` is an
`async` block rather than an `async fn`, which kept second copies of its arguments in room of
their own, and keeps the drain's deadline in a scope that ends before a cut connection is
counted, so a plain connection's task is smaller than it was. What a held TLS 1.3 connection
over tokio-rustls takes is measured below.
The task is boxed before it is spawned, where the box takes less room. The runtime moves the
future it is handed into the task's cell and, as a task nobody joins ends, writes a stage as
large as that future over it three times; handed the task itself, every connection paid for
those copies at the task's whole size, which a connection opened for one request paid in
full for that one request. Handed a pointer, the cell holds the pointer and the box the
task: one allocation and one free more for each connection whose task is boxed (one with no
step; a TLS connection's task is not), none for a request on a connection already open. The
counted way allows no rise in allocations, so this one was the maintainer's to decide
(2026-12-20, recorded in
[#3495 Box a connection's task before spawning it](https://github.com/corten-run/corten/pull/3495)),
in an answer relayed to the change's author rather than given on the pull request: asked
whether to accept one allocation and one free more for each new connection for the
instruction and memory savings measured below, with acceptance recommended, the maintainer
answered "Proceed as recommended when confident". Two blocks take
more room than one unless the task lies just under one of the allocator's size classes: the
runtime's cell is aligned to 128 bytes and holds 104 around the future, so a boxed task has
a cell of 128 bytes and a block of its own, and with jemalloc's classes a task of 1,144
bytes, as it was, took 1,408 boxed where its cell took 1,280. So whether to box is decided
from the task's size when the task's type is compiled (`less_room_boxed`, a constant: no
branch runs), with jemalloc's classes, which the idle readings are taken with: a task is
boxed only where the two blocks take less than its cell, and is spawned as it was anywhere
else, so no connection holds more for the box. The same change brought the task of a
connection with no step under the 1,024 class, from 1,144 bytes to 992 (1,160 to 1,024 in
an app with Tokio's multi-thread runtime compiled in, whose handles are 16 bytes), so that
cell and box take 1,152: the wait for shutdown is one closure over the two pinned futures
and its waker's flag, with the waker made when the wait is polled; what ends the
connection (the shutdown, the request's deadline, where a cut is counted) is lent to
`until_done` as one value; and the connection's future no longer keeps across a wait the
body's read-ahead, what `parse` gave, or a second pointer to the handler's future. A test
holds that task at 1,024 bytes, with nothing to spare where the multi-thread runtime is
compiled in: a byte over, it is spawned as it was, and each connection pays for the copies
again. A connection whose step gives a tokio-rustls stream has a task of 2,208 bytes (2,344
before), whose cell takes the 2,560 that a box for it would take beside the 128, so it is
not boxed and holds what it held; under 2,048 bytes it would be, by the same rule.
No TLS library or new dependency belongs to Corten.

Changing `serve_wrapped`'s return shape would break existing apps for a feature they do not
need. A thread-local cannot carry a certificate through middleware that spawns a task;
an extension follows the request. Letting a custom listener finish TLS before returning
its IO puts that handshake outside Corten's timeout and connection limit. A request header
is not proof of a TLS client's identity. Standard request extensions already provide the
typed store, so this adds no wire format, metadata map or second connection loop.

What it costs, in the conflict order. Every plain HTTP request pays 2.1 instructions more
(24,287.261 against 24,285.154, 0.0087%, measured below; the ranges do not overlap, so it is
real), and this Choice accepts that. It is not work the feature does on that path: the
ordinary service runs the same instructions and inserts nothing, and the difference is in how
the compiled connection task, now generic over its step's value, is polled. What was tried
within one loop cost as much or more: the generic service with a no-op insert about 30
instructions, that service kept out of line about 10, and an async plain step or choosing the
service when the handshake ends no less than 2.1. The way left to keep the plain task
unchanged is a second connection loop for the new entry point, rejected above: its permit,
header clock, send timeout and drain would be kept in step with the first by hand, a
reliability cost, and reliability ranks before performance in the README's order. It was not
measured. Value 1 refuses a feature that costs every user to help a few; here every user's
cost is two instructions in 24,000, estimated at about a nanosecond, which no time or latency
measured at the user's end resolves. A TLS request without a value measured no change.

Stands on: measured (release, Callgrind 3.19.0 on x86-64 Linux, a typed route returning
`served` over one persistent socket, default features off, Tokio 1.54.1 and tokio-rustls
0.26.6 with rustls 0.23.46; three rounds alternating before and after, subtracting 200
requests from 1,200 and dividing by 1,000: plain HTTP 24,285.154 instructions per request
before, range 24,284.606-24,286.526, and 24,287.261 after, range
24,286.994-24,288.051, +2.107 or 0.0087%; TLS without metadata 31,337.779 before,
range 31,337.769-31,337.898, and 31,337.723 after, range 31,337.483-31,338.365.
The ordinary service and hyper poll have identical instruction totals; the small HTTP
difference is in task polling, so these counts do not establish literally zero added
instructions. A generic ordinary service added about 30 instructions per request and was
replaced with the non-generic service above); platform (`http` 1.6 extensions require a cloneable, sendable, shareable owned
value); reasoned (selecting the ordinary service for unit data leaves no metadata insertion
on ordinary requests; the tests exercise two connections keeping distinct stand-in
certificates across repeated requests and `Identify`, a forged header cannot replace one,
reads make answers private, a plain connection has none, the metadata step obeys
connection and header limits and shutdown, and a documented API's handler takes the value,
required or optional, with its operation in the document unchanged); measured (a held
connection's memory with the step in a scope of its own, two runs a build, in Last
checked under 2026-12-12; the boxed task's counts, allocations, idle readings and sizes, in
Last checked under 2026-12-19); platform (Tokio 1.55.0 aligns a task's cell to 128 bytes on
x86-64 and aarch64, keeps 104 bytes in it around the future and writes a task's stage by
value each time it changes, `runtime/task/core.rs`; jemalloc 5.3.0 has four size classes
to each doubling, 1,024 then 1,280, 2,048 then 2,560); reasoned (an address
is a network's, not a person's: two people at one browser share it, and one person who moves
has two, so it says nothing of whose document is on screen); value (correctness
before speed, one way to do each thing and a small default surface, README Values).

Revisit when: a change to the connection task, whichever way it is declared, raises a plain
HTTP request by more than the budget [design Choice 76](076-counted-or-measured.md) holds a
counted change to, +0.5% of its base's instructions a request, on
[`bench/request-cost`](../../bench/request-cost/README.md)'s `get`, `unstaged`, `pipeline` or
`text`, one request at a time or 16, with base and head counted the way
[Pull requests](../../CONTRIBUTING.md#pull-requests), item 2.1, counts a counted change, which
the hosted `Request Cost` job does for every pull request that changes what a request is
built from, as a change to the connection task does (for a change declared measured the job
reports the counts and fails nothing, so the line is read from its summary; the line is
drawn from each change's own base and is not the fixed count it was until 2026-11-26, whose
history is in Last checked and in
[#2167 Choice 60's Revisit-when names a fixed count (17,557 instructions at one commit) that main has since fallen about 580 below, on a harness that is not in the repository](https://github.com/corten-run/corten/issues/2167);
the budget is 64 instructions on `unstaged` and about 95 on `get` by the counts of
[design Choice 76](076-counted-or-measured.md), and less on the cheaper rows, about 52 on
`pipeline` and about 41 on it at 16, so twenty to forty-five times the 2.1 accepted above
and on every row more than the 10 and the 30 turned down there: one change can add what was
refused then and not reopen this Choice, and the figure is that Choice's proposal and moves
with it; what changes
that each stay under the budget add up to this line does not see, and nothing reopens this
Choice for it: [design Choice 76](076-counted-or-measured.md) leans for that on
the trend, [`bench/placement/trend`](../../bench/placement/trend/README.md), which reads
`main`'s cycles, not its instructions, against the last release and informs release readiness,
and on the kit's counts for a patch prepared from a release tag
([releasing.md](../releasing.md#readiness-checkpoints)); the kit counts with jemalloc
preloaded, which is what a rise read with glibc's allocator was to be counted again with
before it was believed, since in `tests::server::what_a_request_over_tcp_costs` a count on
one connection with glibc's allocator changed level by about 370 with no change to
what a request does; the 2.1 above is not a regression still to fix); a compiler or code
change lets the one loop poll the plain task at what it cost before the metadata path, which
removes the residual (the rerun of Last checked counts the two the same and cannot say whether
the later compiler or the rebuilt harness is why, so this may already hold); an app needs a
connection value that cannot be cheaply cloned or shared; the framework changes its
connection service or request-extension ownership model; the task of a connection with no
step passes 1,024 bytes where it is optimized, which the test
`a_connection_task_fits_a_block_of_1024_bytes` fails at, since it is then spawned as it was
and each connection pays for the copies again; the task of a connection with a TLS step can
be brought to 2,048 bytes, where it would be boxed and take 384 bytes less; an allocator
with other size classes is what most apps run, for which `less_room_boxed` decides by
classes they do not have; or the runtime stops writing a task's stage by value as it ends,
or lays out its cell otherwise (it is read again at each Tokio release that changes
`runtime/task/core.rs`), which takes away what the box is for or what it is decided by; or an
app's layout has to follow the visitor's address where an element marked `page` cannot.

Last checked: 2026-12-30, the value and the address read by a router with no `App`, over a socket,
by `tests::alone` at `409b423f95`; 2026-12-29, a page's key with and without a read of the address
(`tests::caller::the_client_address_is_not_in_the_page_key`, which fails at `83e6b8d5f5`);
2026-12-28, at `fd811164eb` against `main` at `1970c8c130`, the connection
service once a `Server` takes an `App` or its `Router` (`corten::Serve`), which changes
the service the Revisit-when names: optimized, an
app's connection task is 1,024 bytes as it was, a router's on a `Server` 1,024 where it was
1,232, since it is now the app's, and a tower service's 1,248 as it was, so none is larger
than it was;
2026-12-23, Tokio 1.55.0's `runtime/task/core.rs` against 1.54.2's: the cell and
how a stage is written are the same, and only a lint attribute and a test's spelling differ;
2026-12-20, at `4b42d170d5` against `main` at `2c95a9b368`, the boxed task
once a step before HTTP takes turns ([Choice 92](092-handshake-turns.md), which changed where
the task is spawned): the sizes are as they were, 992 bytes for a connection with no step in
the kit's probe and 1,024 with Tokio's multi-thread runtime compiled in, boxed in both, and
2,208 over tokio-rustls (2,344 on `main`), not boxed, and 5,000 held connections took
66,600,544 live bytes over TLS on both and 27,938,272 against 27,298,272 with no step, three
runs a side;
2026-12-19, at `08921625c3` against `main` at `501a9c66b2`, the boxed task,
with the Request Cost kit on one x86-64 Linux host (Callgrind 3.26.0, jemalloc 5.3.0, three
windows of 1,000 a case, and three runs a side of each idle and held-connection reading):
each of the 30 cases that open a connection for a request counted 476 to 1,372 instructions
a connection fewer (`close` 21,578 to 20,396), with one allocation and one free more, the
other 94 cases moved by -73 to +167 instructions a request, none by more than +0.05%, with
their allocations unchanged, and 5,000 held connections took 640,000 live bytes fewer in
each of the six idle rows, 128 a connection (after one request, 30,698,272 to 30,058,272).
The task of a connection with no step read 1,144 bytes at `6249a56f60` and 992 at
`b63c5c995a` and at `1f64493df1` in the kit's probe (`-Zprint-type-sizes`), and 1,160 and
1,024 in a probe with Tokio's multi-thread runtime compiled in, where the task of a
connection over tokio-rustls 0.26.6 (rustls 0.23.49) read 2,344 and 2,208. 5,000 held TLS
1.3 connections of that probe, each after one request, took 66,600,544 live bytes at
`501a9c66b2` and at `08921625c3`, and 67,240,544 at `b63c5c995a`, where every task was
boxed: 128 a connection more. With glibc 2.43's allocator in place of jemalloc
(`mallinfo2`'s bytes in use, three runs a side), the same 5,000 connections took 28,566,208
bytes at `501a9c66b2` and 28,015,328 at `1f64493df1` with no step, 110 a connection fewer,
and 67,110,080 and 66,470,144 over TLS, 128 fewer. Across 53 placements of a workload that
opens a connection for each request on two per-core workers (plan `boxed-task-1`, declared
at `41b4dd2ab7` before its host existed, `1f64493df1` against `501a9c66b2`, one c-16
host), the A/A resolved and the +2% margin passed: user plus kernel cycles a request moved
by a median of -0.75% (bound -0.61%), and user instructions by -5.83%. The probe, its
readings and the kit's record are under `evidence/boxed-task-plans`, and the glibc readings
and the placement run under `evidence/boxed-task-run`;
2026-12-16, at `bc8818d14f`, the connection value against
`http` 1.6.0's `Extensions::insert`: the bounds and storage are unchanged from 1.5.0;
2026-11-17, before `6c5f17b11` (merged as `b08c48d23`), and the metadata
path's Rust sources matching `caebfa19d` in the counts above, the connection-info
integration tests and handshake bounds test, the `Public` compile-fail doctest, and the
OpenAPI test of a documented route taking it; 2026-11-25, the plain HTTP count alone, on the
harness built again from the description above, since the one those counts were made with is
not in the repository (a crate of its own with one typed `GET /` answering `served`, served by
`corten::serve` on a current-thread runtime, default features off, thin LTO and one codegen
unit, glibc's allocator, a client outside Callgrind that sends the request line and `host`
alone on one socket and checks every status and body, three rounds alternating, 200 requests
from 1,200 over 1,000, Callgrind 3.24.0 and rustc 1.100.0 with Tokio 1.54.1, so a count here is
not one of the counts above): `6c5f17b11` 23,073.241 instructions (range
23,073.221-23,077.401) and `caebfa19d` 23,073.192 (range 23,073.121-23,073.754), which is no
residual, and the rerun cannot say whether the later compiler or the rebuilt harness is why,
then `main` at `8d5160be2` 17,771.037 (range 17,770.049-17,771.622) and `9060dfb2a`, where a
connection's wait for shutdown is polled only when it was woken, 17,552.817 (range
17,552.342-17,552.875), then the last two again in a second session of three rounds,
17,771.565 (range 17,771.150-17,771.818) and 17,554.409 (range 17,553.815-17,556.855), where
the first session's binary of this change was built from `9060dfb2a` and the second's from
`d289718f2`, which changes no code, and the two builds gave one binary by its digest, and in
that second session with jemalloc preloaded 16,217.903 (range 16,217.338-16,218.822) and
15,999.468 (range 15,999.344-16,000.455), with the TLS counts not taken again; 2026-11-26,
that harness once more, to see where the fixed count Revisit when then named stood (the
24,287.261 accepted here was the request's whole count on 2026-11-17 on the harness that is
not in the repository, the one built again reads the same commit about 1,214 lower, the
commits from there to `main` at `8d5160be2` lowered it by 5,302 more, and the connection's
wait for shutdown, polled only when it was woken, by 218 more, which gave 17,552.8 at
`9060dfb2a`, and the line was put at the top of what two sessions read there, about
17,557, which left 0 to 5 instructions over them, so it reopened this Choice for a
rise of a few instructions when it was written and for none under about 580 once `main`
was at `d15d3ac3a`): two sessions of three rounds, `9060dfb2a` 17,554.920 (range
17,554.778-17,556.058) and 17,554.916 (range 17,553.216-17,555.770), inside what 2026-11-25
read, and `main` at `d15d3ac3a` 16,972.596 (range 16,971.613-16,975.479) and 16,974.877
(range 16,972.395-16,975.306), about 580 under that count, and with jemalloc preloaded
16,000.617 and 16,001.631 against 15,412.503 and 15,414.189, where four of those twelve
readings lay about 43 from their build's level and moved no median (about what
[the kit's page](../../bench/request-cost/README.md#how-a-number-is-read) gives for a count read
from totals at exit, as this harness reads one, when the clock's thread ends before the
process). Revisit when was
restated that day as each change's own budget, by the maintainer's decision.
2026-12-12, the connection task with the step in a scope of its own and the connection
awaited once, `ecd6e95b83` against the merge base `8ccb5e0ff6`, rustc 1.100.1 on x86-64
Linux, every reading in
[`evidence/held-connection-memory`](https://github.com/corten-run/corten/tree/evidence/held-connection-memory/held-connection-memory):
the plain connection task the kit's probe spawns (`-Zprint-type-sizes`, the release profile's
optimization) took 1,248 bytes before and 1,168 after. With `until_done` an `async fn`
(`8216da7071`) it took 1,288: `until_done` was 416 bytes, as it kept second copies of four of
its arguments (32 bytes) and the drain's deadline (`closing`, `until`, `by`, 88 bytes) in room
of their own, where the `async` block takes 296, and a connection opened for one request paid
about 124 instructions more in the `close` case, 84 in copying the task, 39 in polling the
extra layer and 11 in dropping it, less 9 in `serve_listener` and under 1 across the rest
(by function, two windows a build).
The test `a_wrapped_connection_task_has_room_for_its_stream_once` (debug), through
`Server::serve_wrapped` and `Server::serve_wrapped_with`, read a task over a stream 1,184
bytes wider than TCP 1,184 larger through each (2,728 against 1,544 and 2,736 against
1,552), where those adapters as `async` blocks read 1,448 and 1,536 larger. The same test
serves through the free `serve_wrapped` and `serve_wrapped_with` too, by way of `run_wrapped`
and `run_wrapped_with`, called with a stop of the test's. Those readings came after the
evidence tag and are in
[#3223 Hold less memory for each idle connection](https://github.com/corten-run/corten/pull/3223)'s
description, not here. An app serving HttpArena's routes over plain HTTP and over TLS 1.3
through `serve_wrapped` (tokio-rustls 0.26.6, rustls 0.23 with ring, jemalloc 5.3.0
preloaded), held by keep-alive connections that each send one `GET` every four seconds, read
its cgroup's `memory.current` at 1,024 and 100,000 connections, two runs a build alternating:
TLS 23,298 and 23,285 bytes a connection before, 17,530 and 17,509 after, and plain 9,895 and
9,901 before, 9,638 and 9,630 after. The kit (Callgrind 3.24.0, two sessions of three windows
a build, each session's medians) read the rows this Choice names 11 to 13 instructions a
request higher one request at a time in both sessions (`get` 14,791 to 14,803 and 14,791 to
14,802, `unstaged` 10,293 to 10,305, `pipeline` 8,951 to 8,963, `text` 14,807 to 14,820,
between 0.07% and 0.14%) and 1 or 2 higher at 16, inside the budget, a connection opened for
one request 9 to 44 higher (`close`, `switch` and `reset-own`, 0.174% at most), and a wrapped
one about 370 lower (`stalled-offer-own`). No allocation more in any of those rows, and
allocator live bytes over 5,000 idle connections the same values on both builds in all four
idle readings.
