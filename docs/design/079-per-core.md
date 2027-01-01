# <a id="choice-per-core"></a>**An app may serve connections on single-threaded event loops; the caller's runtime stays the default.**

[Back to the design index](../design.md#choices)

On Linux `App::per_core()` and `Server::per_core()`
use the same pool, one loop per available CPU. Each worker registers descriptors for the
original listening sockets with its own reactor; the reactor that accepts a TCP stream owns
it. This needs neither a port another process can join nor a listener per worker from an
app that serves HTTPS. The connection permit is acquired before accept and can be used on
any address. With 32 or more workers, or with `App::per_core_sockets(true)` or
`Server::per_core_sockets(true)` at any number, each worker instead has a TCP listening
socket of its own on each address (`per_core_sockets(false)` keeps one at any number): the
first worker registers a copy
of the original's descriptor; for each other worker Corten sets `SO_REUSEPORT` on the
original and opens a socket on the same address, with its IPv6-only setting and bound
device and Corten's backlog (not the original's backlog, `TCP_DEFER_ACCEPT` or
`TCP_FASTOPEN`), which joins its group, and the system divides new connections among them
by a hash of their addresses. Under `App::max_connections` every worker registers a copy of
the one socket even then: a worker waiting with a permit on a queue of its own that stays
empty would hold it from connections waiting in another's. If Linux refuses the sockets (an
original of another user, a port below 1024 without `CAP_NET_BIND_SERVICE`), Corten closes
those it opened, which resets any connection already hashed to them, restores the
original's `SO_REUSEPORT`, warns and registers copies. There is one app, not an app per
loop: one set of handlers, stages and app state, kept-answer store, set of app tasks and
shutdown, with the routes declared once. Each
worker answers from its own
copy of the router's table (`Router::for_worker`): each route's matched path and planned
reads and writes, and one copy for the worker of each plan they bind, so the routes of a
scope share it, are copied, because every answer writes a reference count on them, and a
count every core writes moves its cache line between the cores on each request. A copy also
has its own paths' tree and deferred policies, on which no request writes a count: shared
behind a pointer, they cost every request of an app without workers 5 to 14 instructions in
the router (Request Cost, measured), so the table holds them in place and a worker clones them.
The handlers, stages and app state stay shared; a route through the stages still takes a count
on them for each request. On 32 workers serving the
HttpArena entry's pipelined `/pipeline` (4,096 connections, 16 requests deep), the shared
table answered 7.88 million requests a second at 4.66 CPU microseconds each, and the copies
16.87 million at 1.92 (measured on cloud VMs, means of three alternated rounds, not read by a
placement plan, before the workers had sockets of their own; 8.50 against 16.93
million on another VM, and 7.50 against 16.40 million at 5.17 and 1.98 microseconds on a
third, with one copy of each plan a worker; in separate `perf stat` runs, user cycles a
request fell from about 9,500 to 1,700). The copies cost memory for each worker: each
route's entry, path and bound planned method, each scope's plans with their fixed fields (an
encoded header block and header map), and the paths' tree and policies. With 256 planned JSON
reads in one API, a worker held 158,122 live heap bytes against the shared table's 24,491,
which is the worker's runtime alone: 503 bytes a planned route (measured, one against four
workers). That is the best shape, every route sharing one scope's plan. In the worst, 256 APIs
of one planned read each, so each route has a plan of its own, a worker held 478,992 bytes:
1,762 a planned route, about 1,260 of them its plan (measured likewise; the shared table held
the runtime's 24,491). Sharing the tree and policies held 357 bytes a route in one scope, and a
copy of the plan for each route 1,591. The entry's resident memory after the baseline
profile was 94 to 96 MiB with the copies and 94 to 95 without (three rounds each). The
header/send clock starts before the optional workers. If a worker runtime or thread cannot
start, the partial pool is stopped
and joined; that server warns and uses the caller's runtime with the same clock. If the listener
is not Tokio TCP or its descriptor cannot be duplicated or registered, workers serialize
accepts rather than reject an otherwise working listener. A blocked worker can hold or be
next for the pending accept in this mode, stopping accepts on that server. Even with TCP
descriptors on every worker, an idle accept can reserve the server's last connection permit.
If that worker blocks, the other workers cannot accept even when no connection is open.
No request hands its connection to another worker. With sockets of their own, a connection
the system gave to a worker's socket waits for that worker: a blocked worker holds about one
in N of the new connections for N workers as well as its open ones. For each server, a worker yields after at
most eight consecutive accepts without waiting (64 from a socket of its own, where a
connection left waiting waits for that worker alone), even when the listener is still ready. A wait
for a connection permit or an accept resets the count because the worker has already yielded.
Pending handshakes do not add a connection limit: a stalled handshake does not stop accepts
below the server's configured connection limit, even if the head timeout is disabled.

Workers are shared by servers and last for the process, so a blocked handler can delay
other servers' accepts and cleanup on its worker. On shutdown or cancellation of its
future, `serve` stops listening on the TCP sockets it opened itself; `Server::serve_tcp`
does the same for TCP sockets passed with exclusive ownership. When accepts are serialized,
the worker and the caller share ownership of the original descriptor so the caller can
still stop the socket without waiting for a blocked worker. On `serve_on` and the wrapped
entries, Corten drops only its own descriptors; a supervisor or replacement server may
keep using its copy, and every connection still waiting in its queue. An accept loop reads
whether the stop is stored before each accept: the notification reaches its waits one after
another, every open connection's among them, and a worker woken in between took a waiting
connection and closed it unanswered. One the system hands over as the stop is stored can
still be taken. With sockets of their own, those Corten opened for the
other workers are its own whoever supplied the original, and shutdown or cancellation stops
them. Linux resets the connections waiting in a socket
that closes unless `net.ipv4.tcp_migrate_req` is 1, so at shutdown, where each worker has a
socket of its own, Corten accepts those waiting in each (under `serve` the first worker's is
the socket it bound), without waiting, just before it closes that socket, and serves them
under the shutdown's drain. Each answers with `Connection: close` and closes after its
answer, as one whose request asked to close does, and is told of the shutdown only at the
grace, the time a connection with no request is given: until then its step (a TLS handshake)
runs and it reads as any connection does, and then a step still running ends and one still
silent closes. Told at once, one still in its handshake ended unanswered, and over TLS that
was every one of them. Told all together once each had read (`bd30910b44`), one silent
client kept the rest on keep-alive answers until the grace. Told each once its client's
first byte came (a wrapper around each one's IO), the wrapper made a second copy of the
HTTP/1.1 connection code and kept a request pipelined behind a closing answer from the look
that keeps a reset from cutting off that answer (`try_close_read`). Told at once but holding
for its first request (a flag the connection read), with its step bounded by a wrapper of its own, every connection paid for it, 24
instructions a request (callgrind, `get-own`): the connection's wait for shutdown, called
from a second step type, was no longer inlined (22), and the flag's type cost 2. Taken
connections now share every type with any listener's. One that arrives between the
taking and the close is reset, and cancellation resets all of them. With one socket shared
by every worker, `serve`'s queue is reset at shutdown as before, and a supplied one keeps
its connections. A supervisor or a replacement server gets only those
waiting in the original, which keeps `SO_REUSEPORT`. Sockets of their own also let another
socket of the same user that sets `SO_REUSEPORT` bind the address and take some of its
connections; Linux refuses one without it or of another user, and `serve`'s own sockets
bind before they set it, so a second copy of the app is still refused the port.
During shutdown the caller allows the accept loops the greater of
App's grace and longest request deadline (for a `Router` on a `Server`, that server's grace
and the router's longest deadline), or just the standalone server's grace, plus
100 ms to collect the workers' close counts without extending connection deadlines. A slow or
blocked worker may not report its count before that limit; the warning says the count may
be incomplete. The timer normally runs independently of the caller and workers. If its
thread cannot start, each worker runs a timer for the same absolute deadline. Any worker
that can still poll can enforce it; if all are blocked, the caller must wait until one runs
again. A blocked worker may hold accepted connections past their limits.
Detached handler tasks
can outlive `serve` and the caller's runtime; `Signal` and `App::task` are the same lifecycle
hooks as on the default runtime.

The case for separate timers is strongest when many handlers wait concurrently. Keeping a
timer for the framework deadline ([Choice 77](077-deadline-timer.md)) does not move a
handler's own sleep off Tokio's shared timer wheel. Under the 10 ms delay workload, 79 of
640 worker stacks on the default runtime were blocked registering or cancelling a timer,
and 17 on the shared run queue ([#2838 With 32,000 connections each waiting 10 ms, Corten serves 51% of ntex's rate at 1.9 times its CPU a request (HttpArena async)](https://github.com/corten-run/corten/issues/2838#issuecomment-7460259489)).
But using a separate *app* too was not established as a gain: the earlier comparison
changed the Corten revision, the HTTP connection implementation and the run window. In the
same prototype binary, the shared app served 807,577 requests/s and separate apps 808,633,
at 19.74 and 19.62 CPU microseconds per request (medians of three interleaved 10-second
runs, 21,328 connections, 16 server CPUs). Three of 384 shared-app worker stacks waited on
the shutdown channel's notification lock, against none of 384 in the separate apps. The
current connection polls that wait again only when notified, not on each socket wake, and
so does each accept loop, which holds one wait for the whole loop. No
split of app state follows from that difference.

On the HttpArena entry's `/delay/10` handler and its single listening socket, main, the
candidate without the option and the same binary with it served 808,582, 816,696 and
904,426 requests/s; ntex served 1,052,530. Server CPU was 17.09, 16.85, 17.69 and 14.64
microseconds per request respectively, and the p99s were 40.36, 39.91, 27.61 and 23.63 ms.
These are measured, indicative medians of three interleaved runs on a shared host; main's
throughput range overlapped the candidate's without the option. Of 384 serving-worker
stacks sampled with the option off, 82 waited cancelling a timer, 36 registering it and
seven on the shared run queue; five more stopped in the scheduler without identifying
the lock. None of 384 on the local workers showed those waits. The Corten answer headers
except `Date` were identical in every run. On the earlier staged fixture, which supplies
16 listeners sharing one port, the four rates were 719,578, 730,344, 829,299 and 971,356. Here the
candidate's p99 went the other way: 50.37 ms without the setting, 53.64 ms with it. The
separate-app control in the same binary served 850,752 at 18.40 CPU microseconds/request,
against 18.41 for the shared app; their throughput ranges overlapped.

Why register the sockets on each worker rather than share one accept lock? With 21,328
clients connecting in a burst that waits for all opens before sending requests, both one
accept per turn and a batch of up to 32 lost early connections to the unchanged header
timeout. With a descriptor on each worker all 21,328 clients received a checked answer
before timing began in every run. Time from starting the client through validating all
answers and a two-second warmup was 3.29 to 7.36 seconds with this setting and 19.53 to
22.63 seconds in the same binary without it. Opening sockets and serving already open
ones are different measurements.

With the eight-accept yield alone, the established-request p99 during 1,024 new arrivals
was 47.09 ms on the per-core base (`280189fc7d`), 9.68 ms on the per-core candidate
(`2e4781ef16`) and 7.49 ms on the candidate's default runtime for TCP plus TLS. These are
medians of three interleaved loopback runs with 16 server CPUs. The window for starting
requests covered at least one second and the end of each burst; per-core TLS p99 improved
in all three rounds. For TCP-only arrivals the
medians were 10.98, 8.26 and 0.29 ms. Two of three pairs favored the yield and the base
spread (7.74 to 16.48 ms) exceeded the median improvement, so a TCP-only gain is not
established. A matched run on 64 CPUs at `c628fc8d6c` (16 server and 48 client CPUs, 192
paced established clients whose no-burst p99 was about 0.3 ms, 1,024 TCP-only newcomers on a
listen depth of 1,024, three interleaved rounds) reproduced that gap over the whole admission:
established p99 0.11 ms on the default runtime against 2.93 ms per core. A kernel trace of
`accept4`, `epoll_wait`, `sock_def_readable` and `tcp_recvmsg` places it in the accept
itself: the 16 per-core workers' `accept4` p99 was 9.3 to 12.8 ms against 0.02 to 0.04 ms for
the default runtime's one accepting thread, while a ready socket reached its worker's read
within 1.35 ms p99. Tracing roughly doubled the per-core p99, so these durations attribute the
gap rather than measure it. With the depth `listeners` asks for at 16 CPUs (16,384 on the
shared socket), per core was not slower than the default runtime in bursts of 4,096 or 16,384
(whole-admission p99 10.9 and 32.1 ms against 25.7 and 36.2 ms, over 1 to 9 established
requests a window, four rounds), while 16 sockets of their own took about one second to admit
16,384 and overflowed 13 to 20 connections a trial on the hash's uneven share.
[#3147 A burst of new connections stalls in-flight requests on per_core() workers for 44 to 88 ms](https://github.com/corten-run/corten/issues/3147)
gives the runs.
In separate three-round trials the short-lived median rose from 1,011,554 to 1,068,929
requests/s with the yield; the candidate's default runtime served 662,438 requests/s.
Steady JSON/TLS did not show a consistent gain. These are throughput readings, not a
CPU-cost verdict. [#3149 Bound new connection admission on per-core workers](https://github.com/corten-run/corten/pull/3149)
gives the windows and per-profile results.

A version that also capped wrapping steps at 64 per worker (`df9384d0f4`) reduced the
established-request p99 during 1,024 new arrivals from 9.51 to 4.29 ms (TCP only) and
from 51.01 to 11.23 ms (TCP plus TLS), medians of three interleaved loopback runs with
16 server CPUs. Sixty-four silent connections per worker could stop accepts until the head
timeout, or indefinitely with it disabled. The cap was removed. Those timings do not
isolate the eight-accept yield.

Without the option, the [request-cost kit](../../bench/request-cost/README.md) counted
16,650 then 16,654 instructions for `get-own`, 25,334 then 25,237 for `close-own` and
19,359 then 19,360 for `post-own` (`79cb210472` against `2836c2a678`, medians of three
1,000-request windows per build). Allocations/frees stayed at 13/13, 22/22 and 16/15
respectively. Both accept loops now spawn the same task type for the same stream. In
separate kept-request profiles the outer task poll itself used 148 instructions per request
on both builds; jemalloc accounted for 3.3 more instructions per GET and 2.4 per POST in those windows.
On turnover the TCP listener polls its single pending accept directly, with the same
retries and `TCP_NODELAY`, instead of constructing a readiness future per accept.

A socket of its own for each worker reopened this Choice: its condition, turnover rather
than active requests limiting throughput, was met on HttpArena's `limited-conn`, where each
of 4,096 connections sends ten requests and is reset
([#2835 Corten serves HttpArena's baseline at 72% of hyper's rate and limited-conn at 62%, at about 1.6 times its CPU a request](https://github.com/corten-run/corten/issues/2835)).
With every worker holding a copy of one descriptor, 6.5% of the server's sampled cycles were
under `inet_csk_accept` (`accept4`), most of it waiting for that socket's lock, and the queue
overflowed 5,502 to 13,154 times a round; ntex, with a socket per worker, overflowed none
and spent 0.45% there. Sockets of their own
served 1,943,393 requests/s against main's 1,810,890 (medians of four interleaved rounds,
ranges 1,935,791 to 1,948,764 and 1,785,687 to 1,829,139), at 16.16 against 16.76 server CPU
microseconds a request, with no overflow in any round. In profiles of main and of this
change, `inet_csk_accept` fell to 0.41% of sampled cycles, spinning on locks from 4.73% to
0.47%, and cycles a connection from about 845,000 to 738,000 (`perf stat` on the server's
cgroup). The p99 went the other way, 12.0 to 14.4 ms against
5.3 to 7.4 ms: the system hashes each connection to a socket, so a worker's share is not
even, where a shared queue gave each connection to whichever worker was free. The
clock's registration lock, the other cost the arena's code reading named, was not
contended (668 `futex` calls in six seconds of 721,368 accepts), and a sharded watch list
served 1,810,956 requests/s against main's 1,810,890, so it was not kept. One round each,
`baseline` served 2,271,918 against 2,325,535, `async` 1,843,993 against 1,796,057 (its
queue overflowed 202,266 times on main and 12 times here), and `connections-1m` held a
million connections on both at its fixed rate, its queue overflowing 589 times against
164,043. A copy of main's code beside them, built as an arm of its own, served 1,823,252
on `limited-conn` and 2,302,810 on `baseline`. On a second droplet, six interleaved rounds
each, a build that also skipped the `shutdown` of a connection its client reset served
1,937,847 against main's 1,803,985 (ranges 1,929,433 to 1,949,438 and 1,801,770 to
1,814,267) at 16.16 against 16.86 microseconds, `baseline` 2,286,442 against 2,289,404 and
`async` 1,870,900 against 1,869,611; skipping that `shutdown` alone served 1,800,083, within
main's noise, and was not kept. These are measured on droplets of 64
vCPUs (32 for the server, 32 for gcannon; Linux 7.0), HttpArena's harness and profiles
with the server's CPU set halved, every arm built from the entry against the same Corten
commit with its patches. ntex served 1,789,707 to 1,919,138 on `limited-conn` in three
rounds on the same kind of droplet.

Those rounds gave the server half the CPUs. HttpArena gives its server 64 of a 128-thread
host, and its run of the entry (Corten `282ab54baa`, `per_core`) served 921,050 requests/s
at 6,058% CPU, about 66 µs a request. So the server's CPUs were swept on the same 64-vCPU
droplets (EPYC 9555P, no SMT, Linux 7.0), the client on the rest, every build alternated on
one droplet with main and ntex on each, rounds of best-of-three 5-second runs. gcannon
busy-polls, so its CPUs read 96-100% busy whatever the load; the server's busy CPUs show
where it is the bottleneck: through 32 it was (7.9 of 8 to 31.4 of 32 busy), at 48 and 56
the 8 to 16 client CPUs were, for every build. So the 48 and 56 points also had a smaller
client: they show the CPU one socket costs a request, not the rate a larger client would
reach. No host of the [placement kit](../../bench/placement/README.md) reaches 32 or more
workers (its server has two CPUs), so this sweep is the evidence for that path, and the
maintainer accepted it as such
([decision on #3362 Give each per-core worker a listening socket of its own](https://github.com/corten-run/corten/pull/3362#issuecomment-7749827493));
the kit's plans for the default path at two workers and for `per_core_sockets(true)` still
decide the change. With every worker on one socket, `limited-conn`
served within about 3% of sockets of their own with 8 to 24 workers (8: 507,000 to 524,000
against 509,000 to 524,000; 16: 960,000 to 1,000,000 against 950,000 to 990,000; 24:
1,449,000 against 1,436,000), 7 to 11% less with 32 (1,771,000 to 1,860,000 against
1,972,000 to 2,006,000; at 512 connections, 1,551,000 against 1,746,000), and a fifth to a
third with 48 or 56 (172,000 against 893,000; 112,000 to 150,000 against 446,000 to
463,000), where its
workers spent 89 to 117 µs of CPU a request, as in the arena; the arena's pinned revision
measured the same as main at every point. ntex, with a socket per worker, matched sockets of
their own from 32 workers up. Doubling the clients to 8,192 changed none of this. The p99
went the other way below 32: 7 to 21 ms for one socket against 36 to 127 ms with sockets of
their own at 4,096 connections (ntex 6 to 32 ms), and 0.9 against 3.2 ms at 512, where
nothing overflowed. One socket's p99 at 4,096 leaves out its overflows (136,000 to 175,000
a round with 8 or 16 workers), whose clients retry the handshake after a second or more;
gcannon times requests, not connects. With sockets of their own, a connection waits in its
worker's queue (about 3,750 in all with 8 workers, against at most 350 for ntex) because a
worker took eight before letting its connections run. Taking 64 brought the p99 to 50-55 ms
with 8 workers, 11-15 ms with 16 and 5.5-6.3 ms with 32 (eight: 10.9-15.9; ntex 5.3-7.1), at
4-7% fewer requests with 8 or 16, about 1% fewer with 32 (1,955,000 to 2,002,000 against
1,996,000 to 2,006,000) and none fewer with 56; taking up to 4,096 gave 21-26, 11 and 6.0-6.5
ms at 1.5-6% fewer; one at a time was worse than eight. So workers accept from sockets of their own from
32 of them, taking up to 64 in a row, and share one socket below that. `baseline`, whose
connections stay open, was within 2% either way from 8 to 32 workers; with 56 workers and an
8-CPU client it served 686,000 against 835,000 (ntex 703,000), its server mostly idle.
Waking one worker for each connection on the shared socket (`EPOLLEXCLUSIVE`) was the
alternative that would keep one socket's handoff at every size, but Tokio registers sockets
without it, and an inner epoll descriptor given the flag and registered with Tokio woke all
16 of 16 waiters for one connection, as plain registration does, where 16 threads each
blocked in their own epoll woke one (Linux 7.0): the flag takes effect only for a thread
waiting in that epoll itself.

Revisited 2026-12-19 ([Choice 34](034-listen-backlog.md)): the shared-socket backlog
measurement changed no [Choice 79](079-per-core.md) premise: it used the default shared runtime and
`App::max_connections`, not `per_core_sockets(true)`, and tested queue admission rather than
the per-worker socket throughput crossover. [Choice 79](079-per-core.md) still governs giving each worker its
own socket from 32 workers.

Revisited 2026-12-18 ([Choice 34](034-listen-backlog.md)): the sweep above measured one
socket asking for a queue of 1,024 at every worker count, and the listener now asks for
1,024 for each CPU below 32 (8,192 with 8 workers and 16,384 with 16 where `somaxconn`
allows). The throughput crossover stands on the shared socket's lock and wake-ups, which
the depth does not change (reasoned). One socket's lower p99 below 32 at 4,096 connections
does not stand as measured: it left out the 136,000 to 175,000 overflowed clients a round,
and with the deeper queue those clients wait in it and are timed as the clients with sockets
of their own were. Until that point is measured again, sharing below 32 stands on throughput
within about 3% and on the 512-connection p99 (0.9 against 3.2 ms), where nothing overflowed.

Revisited 2026-12-24
([#3671 Corten's default runtime served HttpArena's baseline at 43% of hyper's rate when last measured; the results that beat hyper need per_core()](https://github.com/corten-run/corten/issues/3671)):
does the default lose to hyper through Corten's code or through the runtime it shares? The
control is hyper's HttpArena entry served two ways: as published, a listener and a
single-threaded runtime for each CPU, and from one listener on one multi-thread Tokio
runtime, the shape of Corten's default. Everything ran on one cloud VM of 60 vCPUs (Xeon
Platinum 8358, Linux 7.0, Tokio 1.55.0, Corten `f9f8c157df`), HttpArena's requests over
loopback from gcannon with 16 threads on CPUs the server did not use, in three interleaved
8-second rounds with no errors. Medians, in thousands of requests a second:

| Load (connections) | Server CPUs | Default | hyper, one shared runtime | `per_core` | hyper, one runtime per CPU |
|---|---:|---:|---:|---:|---:|
| `baseline` (512) | 8 | 778 | 774 | 898 | 916 |
| `baseline` (512) | 16 | 1,569 | 1,584 | 2,038 | 1,953 |
| `baseline` (512) | 24 | 1,471 | 1,886 | 2,572 | 2,578 |
| `baseline` (4,096) | 8 | 746 | 766 | 805 | 818 |
| `baseline` (4,096) | 16 | 1,615 | 1,577 | 1,808 | 1,791 |
| `baseline` (4,096) | 24 | 2,156 | 2,009 | 2,355 | 2,386 |
| `limited-conn` (4,096) | 8 | 542 | 604 | 708 | 642 |
| `limited-conn` (4,096) | 16 | 888 | 1,000 | 1,450 | 1,339 |
| `limited-conn` (4,096) | 24 | 858 | 943 | 1,299 | 1,436 |

On 24 CPUs the client used 15.3 or more of its 16 CPUs in every `per_core` and per-CPU hyper
cell of this table and in all four of `baseline` at 4,096 connections, so those are lower
bounds. An
earlier set on the same VM, without a usable shared hyper arm, gives the other sizes. At 512
connections the default and `per_core` served 183 and 211 on 2 CPUs, 369 and 402 on 4, and
1,298 and 2,119 on 32. On `limited-conn` they served 138 and 155, 271 and 324, and 782 and
1,083 (both overflowed the listen queue on 2 CPUs). With 4,096 open connections on 32 CPUs
`per_core` served less, 1,867 against 1,992. Handlers waiting 10 ms, with 500 connections a
CPU in 10-second rounds, were served within 4% of each other through 16 CPUs, where
`per_core` used 18 to 23% less server CPU a request; then the default served 826 against 951
on 24 and 773 against 1,273 on 32 (p99 25.8 against 14.2 ms).

So on `baseline` through 16 CPUs the default matches hyper on the same kind of runtime, which
suggests that what `per_core` adds there is the runtime's shape rather than less work in
Corten's connection; the runs do not isolate that work. It is not all of the gap: on `limited-conn` the default served 9 to 11% less than the shared hyper
server, and on 24 CPUs with 512 connections 22% less at the same CPU a request (12.02 and
12.03 microseconds), with 17.4 CPUs busy against 22.2. The next entry finds the cause.
A fixed million requests a second over 1,024 connections had a p50 of 169 to 199
microseconds on the default and 39 to 42 with `per_core`, on 16 and 24 CPUs; the p99s moved
too much between rounds to compare.

The default stays the caller's runtime. The gain is 9 to 15% at 512 connections on 2 to 8
CPUs, where an app that blocks a worker loses the most, and `limited-conn`'s p99 with
`per_core` was almost twice the default's on 4 and 8 CPUs (122.5 against 63.3 ms, 52.9
against 28.3). The guide now names 16 CPUs as the point to try it. A prototype that served the
app from several multi-thread runtimes of 8 workers each, where a handler may still block,
served 1,970 on 24 CPUs at 512 connections and 1,407 on `limited-conn`, against the
default's 1,471 and 858. It is not adopted: app tasks, pools opened in `main` and shutdown on
runtimes the app did not call `serve` on have no design yet.

Revisited 2026-12-24
([#3689 On 24 CPUs Corten's default runtime leaves more CPUs idle than a hyper server on the same shared runtime, and serves 22% less at 512 connections](https://github.com/corten-run/corten/issues/3689)):
why does the default leave CPUs idle on 24 of them, and is it Corten's to fix? It is Tokio's
shared I/O driver, and hyper escapes part of it by accident. A busy worker polls the driver
once every 61 tasks (`event_interval`), and otherwise the driver waits for a worker with
nothing to run. With 512 connections over 24 workers, ready requests sit in the kernel while
other workers sleep. hyper runs the handler in the connection's own task and gives it a
request's body through a channel, so on a POST that task wakes itself and is polled again:
Tokio counted 1.89 polls a request against Corten's 0.98. That the extra polls bring the next
look sooner and keep workers awake is inferred from two readings: a shorter interval lifts
both servers to about the same rate, and on GETs alone, where hyper is polled 0.98 times too,
it keeps 18.3 of the 24 CPUs busy against Corten's 16.9. `baseline` is two thirds POSTs. Same
VM type, requests and rounds as above, at `220f962366`, both built with Tokio's counters on;
medians in thousands of requests a second, busy CPUs in brackets, on 24 CPUs at 512
connections:

| Load | Default | hyper, one shared runtime | Default, `event_interval(7)` | hyper, `event_interval(7)` |
|---|---:|---:|---:|---:|
| GET (four rounds) | 1,483 (16.9) | 1,531 (18.3) | 2,095 (22.8) | 2,148 (23.3) |
| POST with a length (three) | 1,488 (17.6) | 1,836 (22.5) | not run | not run |
| `baseline`, a third each of GET, POST and chunked POST (four) | 1,476 (17.9) | 1,841 (22.6) | 2,078 (23.7) | 2,066 (23.8) |

Making a Corten connection yield after every answer (`TURN` of 1 in place of 16), which adds
a poll as hyper's self-wake does, served 1,655 against 1,461 for the default on the same load,
in four rounds on another VM of the same type. It is not adopted: it buys part of the gain with
a poll for every answer, and would cut a pipelined batch into one poll and one write for each
answer. On that VM Tokio's `enable_eager_driver_handoff` changed nothing (1,464).

The interval is the runtime's, and the runtime is the caller's, so Corten does not set it; the
guide says when to. It is not a better default. Default, then `event_interval(7)`:

| Load (connections) | Server CPUs | Requests a second, thousands | p99, ms |
|---|---:|---:|---:|
| `baseline` (512) | 16 | 1,525, 1,664 | 0.73, 0.84 |
| `baseline` (512) | 24 | 1,476, 2,078 | 0.84, 0.51 |
| `baseline` (512) | 32 | 1,391, 1,777 | 0.89, 0.84 |
| `baseline` (4,096) | 8 | 742, 742 | 19.3, 58.1 |
| `baseline` (4,096) | 24 | 2,091, 2,065 | 3.69, 3.76 |
| `limited-conn` (4,096) | 16 | 873, 900 | 49.0, 48.5 |
| `limited-conn` (4,096) | 24 | 826, 865 | 49.6, 49.1 |
| handlers that wait 10 ms (12,000) | 24 | 886, 861 | 16.0, 17.2 |

Several multi-thread runtimes inside `serve` are not adopted either. At 512 connections on 24
CPUs that prototype's gain is no more than this one builder call's, and where it gains more, on
connections that turn over, so does `per_core`. An app that wants them can build them, as the
prototype did, with a listener and a `serve_on` for each. hyper's lead on `limited-conn` is the
next entry.

Revisited 2026-12-25 ([#3698 On the default runtime, connections of ten requests are served 9 to 13% slower than by hyper; on 8 CPUs each costs about 14 µs more CPU](https://github.com/corten-run/corten/issues/3698)):
is hyper's lead on connections of ten requests work that Corten's default does for each
connection and could drop? No such work was found. One 32-vCPU VM of the same CPU model, 8
server CPUs, `2078eed560`, 4,096 connections of ten requests unless said, interleaved rounds of
5 to 8 seconds; medians in thousands of requests a second. Rounds of one server spread by up to
20%, so a few percent decides nothing here.

| Load | Default | hyper, one shared runtime | What was tried | Its rate |
|---|---:|---:|---|---:|
| `limited-conn` (eight rounds) | 470 | 522 | no `setsockopt`, and the shutdown and drain channels split 256 ways | 463 |
| `limited-conn` (eight) | 470 | 522 | the same, with the connection clocks off | 466 |
| GET alone (five) | 491 | 501 | a yield after every answer (`TURN` of 1) | 503 |
| POST with a length alone (five) | 458 | 556 | a yield after every answer | 493 |
| `limited-conn` at 128 connections (four) | 418 | 453 | `event_interval(31)` | 475 |

Both make the same system calls for a connection (11 reads, 10 writes, 2 `epoll_ctl`, one
accept, shutdown and close), but for Corten's one `setsockopt` for `TCP_NODELAY`. The lead is on
POSTs: another five rounds of each gave 477 against 492 on GETs and 487 against 536 on POSTs. As
in the last entry, hyper's connection is polled twice for a POST, and a poll added to Corten's
wins part of it back; at 128 connections the lead is idle CPUs, and a shorter event interval
takes it. With 1,000 requests a connection instead of ten, Corten led in both rounds (673 and
681 against 632 and 621).

The lead at 4,096 connections comes with a longer tail. In the three sets of POST rounds, hyper's
median p90 was 46 to 49 ms and its p99 56 to 58 ms, against 25 to 27 ms and 35 to 36 ms here; on
GETs, where the rates are close, the p90s are too (24 and 25 ms against 25 and 25). Why hyper's
order of work costs less CPU, with all 8 CPUs busy in both, is not known. Part may be glibc's
allocator: Corten made 1.4 `futex` calls a connection on POSTs against hyper's 0.6, many of them
under a `free`. But a larger thread cache in glibc changed neither server, and with jemalloc the
two were 502 and 532 (four rounds).
Nothing is changed for it.

Revisited 2026-12-27 ([#1447 Benchmark: measure and report application scaling at 1, 2, 4 and 8 vCPUs](https://github.com/corten-run/corten/issues/1447)):
does the guide's "keep the default on few CPUs" hold on one? No run above had fewer than 2. On
one it does not. The entry at Corten 0.7.1 (Tokio 1.54.1) ran on CPUs of a 48-vCPU VM (Xeon
Platinum 8280, Linux 7.0) with HttpArena's requests from gcannon on 32 others, in three
interleaved 5-second rounds with no errors; median p99 in milliseconds, by open connections:

| Load | Server CPUs | Runtime | 256 | 512 | 1,024 |
|---|---:|---|---:|---:|---:|
| `/json/50` | 1 | default | 5.3 | 67.1 | 172.9 |
| `/json/50` | 1 | default, `global_queue_interval(1)` | 5.2 | 7.8 | 18.2 |
| `/json/50` | 1 | `per_core` | 4.7 | 10.6 | 19.7 |
| `/json/50` | 2 | default | 4.0 | 20.3 | 51.0 |
| `/json/50` | 2 | default, `global_queue_interval(1)` | 4.0 | 59.6 | 10.6 |
| `/json/50` | 2 | `per_core` | 2.6 | 5.3 | 10.0 |
| `baseline`'s GET | 1 | default | 2.8 | 71.1 | 167.9 |
| `baseline`'s GET | 1 | default, `global_queue_interval(1)` | 2.7 | 4.4 | 9.9 |
| `baseline`'s GET | 1 | `per_core` | 2.8 | 5.6 | 11.1 |
| `baseline`'s GET | 2 | default | 2.5 | 15.9 | 39.5 |
| `baseline`'s GET | 2 | default, `global_queue_interval(1)` | 2.3 | 31.0 | 5.7 |
| `baseline`'s GET | 2 | `per_core` | 1.4 | 2.8 | 5.0 |

A worker of Tokio's shared runtime queues 256 tasks of its own and moves half of them to a queue
all workers share when that is full. A busy worker looks there once every 2 to 127 tasks, by how
long they take, and with one worker no other takes them. So up to 256 ready connections are
served in turn and the rest wait: the median falls (4.4 ms against 9.4 on JSON at 512) and the
p99 rises. Looking there first each time removes it on one CPU, which is what shows the cause; on
2 CPUs with 512 connections it made the p99 worse, so the guide does not offer it. A
single-threaded Tokio runtime (`current_thread`) that calls `serve` did as `per_core` does.
`per_core` served 3 to 12% more on one CPU at 64 to 1,024 connections. What the default is kept
for, that a blocked handler leaves other workers running, it does not give with one worker, so
the guide now says to try `per_core` there. It is not switched on by itself: `block_in_place`
works on the caller's runtime with one worker and panics on these.

Stands on: measured (the sleeping-handler comparison above is closed-loop loopback,
not a database workload or an Internet latency result; the crossover at 32 workers is one
CPU model, one kernel and HttpArena's loads, on droplets, since no placement-kit host
reaches it; the maintainer accepted that sweep); platform (on a Tokio current-thread
runtime a handler that blocks stops its worker, `block_in_place` panics and a socket opened
elsewhere keeps its reactor; Linux `SO_REUSEPORT` picks a group's socket for a connection by
a hash of its addresses, not by which socket's worker is free, admits to the group only
sockets of the same user that all set it, and resets the connections waiting in a socket
that closes unless `net.ipv4.tcp_migrate_req` is 1; `EPOLLEXCLUSIVE` wakes one waiter only
among threads waiting in the epoll that registered it, and Tokio does not set it); reasoned (dividing a database pool among workers can strand
idle slots, and many requests behind a few connections do not use all workers); value
(leave the default safe for apps that do not choose those costs).

Revisit when: Tokio gives its multi-thread runtime more than one I/O driver or changes when a
busy worker looks at it, a standalone service needs
per-worker construction instead of clones, a stable shared Tokio runtime removes the
contended timer cost, or a real deployment measures a better default including a small proxy connection pool, blocking
work and upstream pool limits. Revisit serialized accepts if turnover, rather than active
requests, limits throughput with this setting. Revisit the crossover at 32 workers when it is
measured on another CPU, kernel or load, when the 4,096-connection points at 8 and 16
workers are measured again with the shared socket's queue of 1,024 for each CPU and one
socket's p99 no longer beats sockets of their own, or a deploy loses more to the uneven share the hash
gives each worker or to the new connections a blocked worker holds than it gains in
turnover; revisit sockets of their own altogether if Tokio (or a reactor of Corten's) can
register the shared socket with `EPOLLEXCLUSIVE`, which would remove the shared socket's
wake-ups without moving connections into per-worker queues, or if a connection limit is
shown to need them too. Revisit the 64-accept turn if a load shows it delaying a worker's
open connections. Revisit the accept batch if a matched
comparison finds that yielding delays admission of a burst, or finds a different batch that improves established-request
latency without worsening admission or turnover. Revisit the workers' copies of the route
table if an answer stops writing a count on what the router holds, or a worker's copy holds
more than 1,000 bytes a planned route that shares its scope's plan (503 measured), 2,500 bytes
a planned route alone in its scope (1,762 measured), or 1 MiB for an app's whole table.

Last checked: 2026-12-27, the default, `global_queue_interval(1)` and `per_core` on 1 and 2 CPUs
at 0.7.1 (above); 2026-12-25, connections of ten requests on 8 CPUs against hyper at `2078eed560`
(above); 2026-12-24, Tokio's event interval at 61 and less, for the default on 8 to 32 CPUs
and for hyper on 24, at `220f962366` (above); 2026-12-24, the default, `per_core` and hyper on
2 to 32 CPUs at `f9f8c157df` (above); 2026-12-23, Tokio 1.55.0's current-thread scheduler against 1.54.2: a wake from
another thread writes to the driver only when the worker is parked, for two atomic swaps on the
worker's own runtime at each park that may block. It adds no worker, changes no socket
registration and leaves the shared runtime's timer lock in place;
2026-12-19, at `c628fc8d6c`, the per-core TCP-only gap traced to `accept4` on
the shared socket, and 16 sockets of their own against it, on 64 CPUs (above);
2026-12-16, at `bc8818d14f`, Tokio 1.54.2's current-thread
scheduler against 1.54.1: a guard restores the driver if parking unwinds. It
adds no worker, changes no socket registration and leaves the shared runtime's
timer lock in place ([Choice 77](077-deadline-timer.md));
2026-12-15, `a5e3e295f6` against `5d34fe2454`: the copies' memory in one scope
and in 256; 2026-12-15, `d9b27e7d2d` against `5c2139ad09`: the copies' memory with the
paths' tree and policies held in place, and the router's instructions with and without the
pointer; 2026-12-15, `f7ef99d1e4` against `6ab6a7d699`: the three alternated pipelined and baseline
rounds of the workers' route copies, with one copy of each plan a worker. 2026-12-15, on the code
of `c7b4089d50`,
`per_core_sockets_answer_a_taken_connection_whose_next_request_comes_as_it_closes` (it fails
when the close reads through the runtime rather than looking at the socket). At
`c7b4089d50`, `per_core_sockets_close_a_silent_taken_connection_at_the_grace` and
`per_core_sockets_answer_a_pipelined_taken_connection_before_closing_it` (they fail without
the tell at the grace, without `closes`, and told at once), local kit counts against
`5d34fe2454`, three runs each (`get-own` +1, `post-own` 0, `abandoned-upload-cap-own` +3
instructions a request), and card-market's stripped release binary: 7,703,192 bytes against
7,637,936 (+65,256, +0.9%).
2026-12-15, at `46bc02b297`, the tests that a taken connection that sends
nothing is closed at the grace while the others taken with it, asking once or twice in one
write, are answered at once with `Connection: close` and no reset (they fail without the
grace, without the hold, and the single request's without telling from the start), and
card-market's stripped release binary: 7,723,192 bytes against 7,637,936 at `5d34fe2454` (+85,256, +1.1%), where the wrapper around each taken connection's IO had made it +148,968.
2026-12-15, at `40ed27d875`, the test that a taken connection that sends nothing is closed
at the grace while the others taken with it are answered at once with `Connection: close`
(it failed with the earlier tell of all of them together, without the grace and without the
first read's waiting turn).
2026-12-15, at `bd30910b44`, the tests that connections taken from the workers' sockets at
shutdown get a handshake-like step and their request answered (they were reset when told two
yields after being taken), that `serve`'s own socket is emptied too (it fails without), that
a worker takes 64 ready connections in a row from a queue of its own and eight otherwise,
and that `serve_per_core` gives 32 workers sockets of their own and 31 one.
2026-12-15, the server-CPU sweep (8 to 56) above of main (`6ab6a7d699`), HttpArena's pinned
revision (`282ab54baa`), sockets of their own (`62de700fb9`) with 1, 8, 64 and 4,096 accepts
a turn, and ntex, with the `EPOLLEXCLUSIVE` wake count (Linux 7.0) and, at `bced7e8ca7`, the
tests that the worker count chooses the sockets unless the app does, that connections
waiting in a worker's socket at shutdown are answered (the test fails without emptying the
sockets) while those in a supplied listener stay for its supervisor, and that the extra
sockets copy the bound device and the IPv6-only setting.
2026-12-15, the sockets of their own on HttpArena's `limited-conn`, `baseline`, `async` and
`connections-1m` against Corten `6ab6a7d699` with and without the change (above), and the
Linux tests that each of two workers is given connections, that a second server is refused
the address, that every socket stops listening at shutdown and that a supplied socket goes on
taking connections after it.
2026-12-11, the three-round yield-only burst and turnover measurements of
`280189fc7d` and `2e4781ef16` above. The Linux admission test checks the eight-accept bound
across all 65 wrapping steps with none finishing, and that a natural wait gives the next
batch its full allowance. The test checks scheduling, not latency under load.
2026-12-10, a standalone boxed service and
wrapped connection metadata on Linux workers at `33d05f398`; 2026-12-06, the shared and
separate app modes on the same prototype binary at `abfc550a31`, the staged handlers on
`79cb210472` and `4e3d0d8d00`, and the
real entry on `79cb210472` and `2836c2a678` (three interleaved runs per mode including
ntex, every response body checked). Each stack comparison sampled the 16 serving workers
24 times per mode. The earlier samples are linked above. The socket-ownership checks at
`7161c6b542` verified that shutdown stops an owned duplicate while a worker is blocked and
leaves a supervisor's socket usable. The per-core server tests at `a6b11da418` checked that
sockets `serve` owns refuse new connections and can be rebound while the worker is still
blocked: on shutdown after failed duplication, and on cancellation with or without duplication.
The tests at `ebe381f9d` checked that cancellation closes a worker's active connection
without waiting for its shutdown grace, on both HTTP/1.1 connections. 2026-12-06, Tokio
1.54.1 source: the current-thread scheduler has no other worker to take over, `block_in_place`
panics on it, and sockets register with the runtime where they are opened. 2026-12-07, the
supervisor-socket check at `2c5cd740ca` waited for every worker's accept to end before its
probe and found the supervisor's socket usable after both shutdown and cancellation.
