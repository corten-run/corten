# <a id="choice-listen-backlog"></a>**A listener asks the system to queue 1,024 completed TCP connections for each worker that takes from it.**

[Back to the design index](../design.md#choices)

`corten::listeners` asks for that depth
before it knows the app's worker mode; `serve` raises its framework-owned shared listener to
that depth per worker when the app makes the sharing decision. It asks for connections whose
handshake is done and that the server has not yet accepted, times the CPUs the process may use
below 32, where every connection comes through that one socket (the default runtime,
`App::per_core`'s workers, one per CPU, and `App::max_connections`); from 32 on Linux it asks
for 1,024 initially, then `serve` raises the shared socket to 1,024 per worker for the default
runtime, `App::max_connections` and `per_core_sockets(false)`. `per_core_sockets(true)` keeps
1,024 on each socket of its own ([Choice 79](079-per-core.md)). Off
Linux, where no worker has a socket of its own, it is 1,024 per CPU at any count.
`TcpListener::bind` asks for 128 (mio's and the standard library's number).
Investigating round r17's page timeouts and dropped load iterations
([#1128 Benchmark r17: investigate widespread page timeouts and dropped load iterations](https://github.com/corten-run/corten/issues/1128))
found a burst-connect delay, not proven to be the cause of r17's failures. With 1,024 k6 clients
starting against a page on one CPU, depth 128 overflowed 142 and 485 times in two runs and the
slowest connects took 1.27 and 2.08 s. Depth 511 had no overflows in two runs and its slowest
connects took 0.28 and 0.24 s; one run at 4,096 had no overflows either. That was the reason to
use 511, also the default in Node and in nginx on Linux, rather than 128.

In the newer synchronized burst, 1,024 newcomers dialed while 192 established HTTPS clients
requested JSON. At depth 511, 12 of 12 trials overflowed and 2,286 newcomers retransmitted
their SYN and took at least 900 ms to connect. The slowest connect in each trial took about a
second. At depth 1,024 there were no overflows, drops or newcomer SYN retries in 12 trials,
with the slowest connect in any trial under 40 ms. Depths 2,048 and 4,096 avoided no further
overflows or retries. A separate one-CPU page run overflowed in two of three trials at 511,
with one second-long connect, and in none of the nine trials at higher depths
([#3153 A 1,024-connection burst overflows the 511 listen backlog, so the last clients wait a second for a SYN retry](https://github.com/corten-run/corten/issues/3153#issuecomment-7637521333)).

The tradeoff is that established clients can wait longer during a burst: median established
HTTPS request p99 during TLS arrivals rose from 6.60 to 13.79 ms on the default runtime and
from 52.26 to 59.25 ms on `per_core`. Newcomers now arrive together instead of some waiting
a second for a retry. A full queue also holds more kernel memory while `App::max_connections`
keeps it from draining. With each queued client sending 1 KiB, receive memory charged for
queued sockets rose from 2.00 to 4.00 MiB and active TCP slab growth from 1.20 to 2.37 MiB.
These measurements are for cooperative clients filling the queue, not a bound or allocations
made by an idle listener. By how Linux queues connections (reasoned), each client chooses
how much to send before accept, up to the queued socket's receive buffer.

The OS caps the requested depth: Linux at `net.core.somaxconn` (defaults to 4,096 since 5.4,
128 before), macOS at `kern.ipc.somaxconn` (128 by default, so a larger queue needs a raised
setting). Windows 11 held 200 and refused the next connection in one loopback run asking for
511; Windows with a requested depth of 1,024 was not tested. A listener of the app's own
(`serve_on`) sets its own backlog. `Server::serve_tcp` also leaves each supplied listener at
the depth chosen by its owner; Corten only resizes the framework-owned sockets opened by
`serve`.
Not chosen: 128 or 511 (the overflows and second-long connects above); 2,048 or 4,096 for one
queue (neither held a measured burst that 1,024 did not, but full-queue memory was about twice
and four times as high, respectively; the 2026-12-18 revisit below sizes the shared queue by
the CPUs below 32, which reaches those depths on 2 and 4 CPUs, for bursts that grow with the
CPUs, and measures what that costs established clients); the system's maximum (which may
queue even more without a demonstrated benefit); a setting on `App` (an app that needs
another depth can already set it on a listener of its own). 1,024 is the smallest tested depth that held the newer burst, not a measured
minimum for every burst.

Revisited 2026-12-15: with `per_core` and every worker accepting from one socket, HttpArena's
`limited-conn` overflowed this queue 5,502 to 13,154 times a round, and `async` 202,266 times
in one ([#2835 Corten serves HttpArena's baseline at 72% of hyper's rate and limited-conn at 62%, at about 1.6 times its CPU a request](https://github.com/corten-run/corten/issues/2835)).
The queue was not too shallow: its workers could not take from it fast enough, waiting on
its lock. With a socket of its own for each worker (from 32 workers, or
`App::per_core_sockets(true)`; [Choice 79](079-per-core.md)), each with this depth,
`limited-conn` overflowed in none of its rounds and `async` 12 times in one, so the depth
stays. With sockets of their own an address has a queue for each worker, so up to this depth
times the workers can wait on it, each
holding the kernel memory of an established socket; the full-queue memory measured here is
for one queue.

Revisited 2026-12-18: that left an address on 32 or more CPUs 1,024 queued connections per
worker, and one on fewer 1,024 in all, though a burst grows with the clients a server's CPUs
serve, not with how its sockets are split. HttpArena's `async` opens 500 connections per
server CPU at once. On a c-8 with the server on 4 CPUs, ten interleaved rounds of `main`
(one queue of 1,024) against 1,024 per worker (`ss` showed 4,096), each run 10 s in a fresh
container, gave, as median [min-max] over the rounds:

| Load (connections) | Overflows, main | Overflows, per worker | SYN retries, main / per worker | Accepted, main / per worker | p99.9 ms, main | p99.9 ms, per worker |
|---|---|---|---|---|---|---|
| `async` 1x (2,000) | 944 [931-946] | 0 [0-0] | 943 / 0 | 2,000 / 2,000 | 14.8 [14.6-18.2] | 15.3 [14.9-21.5] |
| `async` 2x (4,000) | 3,903 [3,717-4,646] | 0 [0-0] | 2,876 / 0 | 4,000 / 4,000 | 20.4 [19.6-22.2] | 54.3 [43.5-68.4] |
| `async` 4x (8,000) | 14,834 [11,132-17,830] | 3,672 [2,913-3,807] | 6,622 / 3,648 | 8,000 / 8,000 | 334.6 [40.1-565.1] | 54.6 [46.9-77.0] |
| `async` 8x (16,000) | 54,880 [40,239-68,337] | 21,110 [7,841-23,463] | 13,234 / 10,338 | 14,582 / 16,000 | 4,500 [4,090-4,730] | 4,350 [1,010-5,000] |
| `baseline` 8x (2,048) | 928 [802-929] | 0 [0-0] | 928 / 0 | 2,048 / 2,048 | 8.6 [8.2-12.8] | 10.1 [8.0-13.1] |

Overflows and drops were equal in every run (`nstat`'s `ListenOverflows` and `ListenDrops`);
accepted is `TcpPassiveOpens`. Requests per second moved by 1.033 [1.013-1.054] at 8x, where
every connection was accepted within the run, and by no more than 0.970 [0.899-1.047] to 1.011
[0.991-1.031] elsewhere (geometric mean of per-round ratios, 95% interval); `baseline` 1x
changed in nothing measured, and `async` 1x in nothing but its overflows. The tradeoff is
the one above: a client whose SYN the full queue dropped had waited a second or more to
connect, which gcannon's request latency leaves out (it times a request from its send), and
now connects at once and waits behind the others. At 2x the p99.9 rose 2.60 times
[2.33-2.90] while the p99 held (1.006 [0.962-1.052]). It was read from the counters as the
first requests of all 4,000 connections arriving in the same instant; the 2026-12-19 revisit
below finds that it holds only in part: spreading the connects removed the tail, but the
first requests arriving together do not account for it alone. At 4x the p99 rose
1.145 times [1.029-1.273] and the p99.9 fell to 0.249 [0.121-0.511]. The container's peak memory held
at 1x to 4x and rose 7.9% [4.0-12.0%] at 8x (195.4 to 212.9 MiB), serving 1,418 more
connections; by Linux's source (reasoned), a queued socket is charged to the container's
memory only once accepted, so that peak leaves out what the queue held. Outgoing TCP
segments per response on `main` (`nstat`'s `TcpOutSegs` over gcannon's responses, medians
over the rounds) were 2.12 at 1x (mean latency 12.5 ms), 2.09 at 2x (16.8 ms), 2.31 at 4x
(36.7 ms) and 3.34 at 8x (90.0 ms), the figures [Performance](../performance.md) cites.

Revisited 2026-12-19, on that p99.9 at 2x `async` (measured; tag
`evidence/fd-pregrow-run-3`). On a c-8 with a Xeon Platinum 8168 (Skylake), Linux 7.0.0, the
server on 4 CPUs and builds without PGO, twelve interleaved rounds of `main` `7d599f84ca`
(one queue of 4,096, as `ss` showed) on `per_core` gave a p99.9 of 88.3 ms [70.2-97.7] against
a p99 of 26.6 ms [26.0-28.6], median [min-max] over the rounds. With the same 4,000
connections spread instead (gcannon `--ramp 4 --ramp-up 2s`: 4 opened before the window and
the other 3,996 evenly over its first 2 s), the p99.9 was 28.9 ms [26.6-32.2]: the tail
comes with the connections opening together. The first requests arriving together do not
account for it alone: with the process's descriptor table grown to 65,536 before the first
accept, whether by #3458's head `24c2e6581f`
([#3458 Grow the descriptor table before serving, so a connect burst does not stall every worker in accept4](https://github.com/corten-run/corten/pull/3458))
or by starting `main`'s own binary with the table already grown, the connections still opened
at once and the p99.9 was 0.390 [0.337-0.451] and 0.408 [0.371-0.449] of `main`'s (geometric
mean of per-round ratios, 95% interval). Neither part explains it all: with the table grown
and the connects still together, the p99 rose 1.215 [1.085-1.361] times, so a slower group of
requests remains when the connections open at once. `main`'s table starts at 64 slots and
grows as connections arrive, and by the kernel's source (reasoned) a thread that needs a slot
past the table waits while a table its threads share grows, so accepts during the burst
would wait on it. The run tried to measure that wait and did not confirm it: in two
diagnostic trials of each, `main` accepted 99% of the connections within 280 and 380 ms and
#3458's head within 320 and 150 ms, and the worst 10 ms bin's p99 in the first trial was
274.4 ms for `main` and 286.9 ms for the head. The accept bins did not separate the builds, so
the wait stays reasoned. With the connects spread, growing the table first changed the p99.9
by 1.035 [0.971-1.103] and the p99 by 0.989 [0.965-1.015]. The depth is not what this revisit
measured: every run here had the same queue, and none overflowed.

Not chosen: growing the descriptor table before serving (#3458 above, closed), which removed
that tail only when every connection opened at once. On the 8168 it cost the `per_core`
`baseline` rate 0.954 [0.922-0.986] and the `async` 1x rate 0.942 [0.910-0.975] of `main`'s,
and `main`'s binary with only the table grown cost 0.970 [0.960-0.979] and 0.944
[0.905-0.985], so the cost is the grown table's, not the change's code. The head capped at
8,192 (`0de93185c5`, `24c2e6581f` with that one constant changed; tag
`evidence/fd-pregrow-arms`) held the `baseline` rate (0.989 [0.976-1.002]) but cost the
`async` 1x rate 0.953 [0.926-0.982]. Growing first raised the `async` 2x `per_core` p99 1.215
[1.085-1.361] times. On the default runtime the head's rate was 0.987 [0.963-1.012] at
`baseline`, 0.983 [0.960-1.007] at `async` 1x and 0.965 [0.943-0.989] at `async` 2x, where its
p99.9 was 0.777 [0.721-0.838]. An earlier run on a Xeon Platinum 8358 (Ice Lake) measured no
`per_core` `baseline` drop for `main`'s binary with the table grown (1.009 [0.982-1.036]) and
repeated the tail result at `async` 2x: rate 0.980 [0.967-0.993], p99 1.174 [1.079-1.278],
p99.9 0.448 [0.391-0.513]. That is one host of each CPU, so whether the CPU decides the
`baseline` drop is not established. With the connects spread over 2 s, growing first changed
neither the p99 nor the p99.9 (above).

The synchronized burst above was then run on the default runtime, which the arena does not
use: on a c-8 with the server on 4 CPUs (so `main` asked for 1,024 and this rule for 4,096; `ss`
checked each trial), 192 established HTTPS clients requested JSON from one client CPU while
one process on each of the other three opened its share of the newcomers over TLS. Each
newcomer process issued all its connects at the release before any handshake, so the SYNs
went out within 7 to 43 ms of it; a first version that handshook as each connect finished
spread them over two seconds and never filled `main`'s queue. Twelve interleaved rounds, a
fresh server each trial; the table's established p99 counts only requests started in the
first second after the release; median [min-max] over the rounds, and the ratio this rule
over `main` as the geometric mean of per-round ratios [95% interval] (measured):

| Newcomers | Overflows, main / this | Established p99 ms, main | this | ratio | Newcomers' mean ready ms, main / this | Slowest newcomer ms, main / this |
|---|---|---|---|---|---|---|
| 1,024 | 0 / 0 | 186.4 [158.4-203.4] | 168.0 [140.6-202.0] | 0.918 [0.848-0.993] | 338 / 349 | 456 / 453 |
| 2,048 | 752 [323-970] / 0 | 194.9 [156.5-414.2] | 376.8 [266.5-410.4] | 1.694 [1.427-2.011] | 774 / 702 | 1,384 / 895 |
| 4,096 | 3,980 [2,967-4,155] / 0 | 230.8 [190.1-282.5] | 649.8 [492.4-800.5] | 2.707 [2.369-3.093] | 1,447 / 1,364 | 2,161 / 1,785 |

At the earlier burst's 1,024 newcomers neither queue overflowed and the established p99 was
0.918 times. Past it, the newcomers `main`'s full queue turned away retried their SYN after a
second (751 and 2,730 a trial), and this rule let all of them in at once, so the established
clients' p99 in that first second rose 1.7 times at 2,048 and 2.7 times at 4,096 (p99.9 1.46
[1.23-1.73] and 2.53 [2.28-2.82] times; median from about 0.32 to 0.43 ms). Over the whole
run the established p99 rose 1.721 [1.448-2.044] times at 2,048 and 2.325 [1.983-2.726]
times at 4,096. The newcomers
gained less than the retries suggest: their mean time to a finished TLS handshake fell to
0.894 [0.868-0.921] at 2,048 and did not move at 4,096 (0.963 [0.916-1.012]), and the
slowest fell to 0.657 and 0.834 times, while their median rose 1.33 times at 2,048 (the
first 1,024 on `main` had the server to themselves). Those bursts' handshakes kept the 4
server CPUs busy for about a second and a half (reasoned from the newcomers' times), so the
deeper queue did not add capacity: it moved the waiting from a SYN retry onto every client's
requests. `main` also reset 2 to 14 newcomers in 7 of its 12 trials at 4,096 (left out of
its times), this rule none. The container's peak memory rose 13.7% at 2,048 and 7.0% at
4,096. `per_core` gave the same shape: established p99 in the first second 0.957
[0.758-1.209], 1.551 [1.289-1.866] and 3.009 [2.395-3.782] times at 1,024, 2,048 and 4,096
newcomers, and over the whole run 0.957, 1.624 [1.371-1.925] and 2.872 [2.329-3.543] times.
The established clients' cost is the one this
Choice accepted from 511 to 1,024 (6.60 to 13.79 ms), larger here because these bursts
outlast the retry they replace: with plain HTTP (`async` above), where admission is cheap,
the retries went away and the p99 held to 2x.

The maintainer decided the trade (2026-12-18, recorded in
[#3449 Size the shared listener's backlog by the workers that drain it (Choice 34)](https://github.com/corten-run/corten/pull/3449))
in two answers, both relayed to the change's author rather than given on the pull request.
The first question was "#3449: keep the deeper queue, accepting the 1.7 to 2.7x p99 rise for
clients already connected during bursts above 1,024? I recommend yes.", asked in one message
with a second question about
[#3366 Give per-core workers Corten's own time: corten::time, ended in the park hooks](https://github.com/corten-run/corten/pull/3366);
the reply, "Yes to both, go with your recommendations", answered both. That question named
the default runtime's figures only. The second question, after a table of `per_core`'s
figures and a recommendation to accept them, was "Does your acceptance also cover the
per-core runtime's 1.55x to 3.01x?", and the reply was "go with your recommendation". So the
accepted trade is the one measured above with 4 server CPUs: the established clients' p99 in
the burst's first second at 1.69 [1.43-2.01] times with 2,048 newcomers and 2.71
[2.37-3.09] times with 4,096 on the default runtime, 1.55 [1.29-1.87] and 3.01 [2.40-3.78]
times on `per_core`, no change at 1,024, and no overflows or resets with the deeper queue.
It does not cover the shared socket from 32 CPUs on Linux (below), which stays a separate
change.

Revisited 2026-12-19, on that cost (measured; tag `evidence/handshake-turns-run-3`): it came
from the order Corten's tasks ran in, not from the depth. With connections taking turns at
their handshakes ([Choice 92](092-handshake-turns.md)) and this rule's depth on both sides,
the same bursts on a c-8 with 4 server CPUs (a Xeon Platinum 8280, twelve interleaved
rounds) left the established clients' p99 in the first second at 1.9, 2.1 and 2.1 ms with
1,024, 2,048 and 4,096 newcomers on the default runtime, where it was 176.6, 367.0 and 483.1
ms without turns (0.011 [0.010-0.012], 0.006 [0.006-0.007] and 0.004 [0.003-0.005] times,
the median of the rounds' ratios [one-sided 95% bounds]), and at 7.5, 11.0 and 15.0 ms on
`per_core`, where it was 171.6, 381.5 and 521.4 ms (0.045 [0.032-0.053], 0.028 [0.021-0.037]
and 0.023 [0.019-0.042] times). Neither side overflowed its queue, every newcomer finished,
and the newcomers' mean and slowest times to a finished handshake stayed within 0.865 to
1.125 times. That is under what the shallower queue read above (186.4 to 230.8 ms), though
on another host and not beside it. So for a listener whose step takes turns, the depth
stands without the cost accepted for it; the acceptance above stays as the record of what
was measured before the turns.

The premises of the depth, for the shared queue:
- The cap: Linux lowers a larger request to `net.core.somaxconn` without an error (4,096
  by default since 5.4), so on a default kernel the shared queue stops growing at 4 CPUs.
  Corten does not read `/proc/sys/net/core/somaxconn`: the system applies it per network
  namespace at `listen`, and reading it could only warn or ask for less, which queues
  nothing more.
- Memory: the system reserves nothing for an empty queue; the depth is a bound. A queued
  connection is a socket as an accepted one is, holding what its client sent before accept,
  up to its receive buffer. With 1 KiB clients a full 1,024 held 6.37 MiB (4.00 MiB of
  receive memory and 2.37 MiB of active TCP slab) and a full 4,096 about 25.5 MiB (16.00 and
  9.49; measured, #3153 above), and 1,024 per worker is what the queues of their own from 32
  workers already allowed.
- 1,024 was the smallest depth that held a 1,024-client burst on one queue; the arena's
  bursts above scale with CPUs, and each queue a worker drains alone keeps 1,024.

The depth is initially chosen when `listeners` binds, which takes only a port, by the CPU count
the per-core pool uses (`std::thread::available_parallelism`). `serve` then uses the workers
that actually drain the shared socket: the calling Tokio runtime's `Handle::metrics().num_workers()`
for the default runtime and `App::max_connections`, the started worker-handle count for a
successful `per_core`, and the calling runtime's count when per-core startup falls back. It
raises only, so a larger bind-time depth stays. `per_core_sockets(true)` keeps 1,024 on each
socket of its own. The measurement above found the shared queue prevents the main arm's
overflows and retries, but moves work onto established clients; the maintainer accepted that
32-worker plain-HTTP cost on 2026-12-20 ([decision](https://github.com/corten-run/corten/pull/3498#issuecomment-7887349180)).
With `App::per_core_sockets(true)` below 32 the first worker's socket keeps the shared depth; under `App::max_connections` a full queue can hold up to the CPU
count times the memory above while the cap holds off accepts. Not chosen: reading
`somaxconn` (above); resizing a supplied listener when workers start (`listen` again can
lower a deeper backlog the app or systemd chose, and Corten has no safe way to read a
socket's backlog); more than 1,024 per worker (4x and 8x still overflowed at 4,096, a
default kernel caps there anyway, and no deeper full-queue memory was measured); a setting
on `App` (as above).

Revisited 2026-12-19: the shared-socket change was measured on one c-48 (48 vCPUs) in
`sfo2`, Ubuntu Linux `7.0.0-48-generic`, with 32 server CPUs and the remaining CPUs for
clients. The main arm was `671c6c722b`; the head was `ba7ff5fca3074fefd7a4f6959cdd1fbbbb29a147`.
Eight interleaved rounds used a fresh server per trial, 192 established HTTP clients, and
synchronized newcomer bursts of 1,024, 4,096 and 16,384. `net.core.somaxconn` was 65,535;
`ss` read back 1,024 for main and 32,768 for the head. All 96 trials finished, and every
newcomer issue window was at most 37.8 ms. The table is median [min-max] over eight rounds;
ratios are head/main geometric means of per-round ratios with 95% intervals. `p99/1s` is
established-client p99 during the burst's first second, `p99/run` the same over the whole
trial; `ready` is newcomer time to ready.

| Mode, newcomers | ListenOverflows main/head | ListenDrops main/head | SYN retries main/head | p99/1s ratio | p99/run ratio | Ready ratio | Peak memory ratio |
|---|---:|---:|---:|---:|---:|---:|---:|
| default, 1,024 | 0 / 0 | 0 / 0 | 0 / 0 | 1.102 [0.837-1.451] | 1.102 [0.837-1.451] | 0.990 [0.923-1.063] | 0.994 [0.970-1.019] |
| default, 4,096 | 4,240 [4,235-4,465] / 0 [0-0] | 4,240 [4,235-4,465] / 0 [0-0] | 3,246 [3,069-3,733] / 2 [0-4] | 1.081 [0.912-1.281] | 0.294 [0.171-0.506] | 0.038 [0.035-0.040] | 1.222 [1.155-1.292] |
| default, 16,384 | 28,032 [26,651-35,961] / 0 [0-0] | 28,032 [26,651-35,961] / 0 [0-0] | 16,038 [15,217-28,593] / 16 [3-22] | 4.849 [2.928-8.031] | 0.679 [0.438-1.054] | 0.097 [0.081-0.117] | 3.016 [2.359-3.855] |
| `App::max_connections`, 1,024 | 0 / 0 | 0 / 0 | 0 / 0 | 1.113 [0.915-1.353] | 1.113 [0.915-1.353] | 0.985 [0.901-1.076] | 1.001 [0.965-1.038] |
| `App::max_connections`, 4,096 | 4,240 [4,238-4,240] / 0 [0-0] | 4,240 [4,238-4,240] / 0 [0-0] | 3,264 [3,016-4,122] / 2 [0-16] | 1.076 [0.910-1.274] | 0.346 [0.228-0.527] | 0.039 [0.036-0.042] | 1.183 [1.055-1.326] |
| `App::max_connections`, 16,384 | 28,556 [23,551-35,989] / 0 [0-0] | 28,556 [23,551-35,989] / 0 [0-0] | 16,070 [15,317-28,137] / 10 [6-31] | 4.741 [3.339-6.732] | 0.683 [0.477-0.977] | 0.092 [0.077-0.110] | 2.749 [2.056-3.676] |

In the 4,096 and 16,384 bursts the main queue overflowed and dropped connections, while
the deeper queue did not; the small head SYN-retry counts remained. The deeper queue moved
that wait to established clients: its first-second p99 rose about 1.08 to 1.11 times at
4,096 and 4.74 to 4.85 times at 16,384 (from about 0.6 ms to 2.8 to 3.2 ms). Over the whole
trial their p99 fell instead, to 0.29 to 0.35 times at 4,096 and about 0.68 times at 16,384,
because the main arm's dropped newcomers kept retrying after the first second. This was plain HTTP rather than TLS, so TLS-specific
handshake cost was not measured. **Maintainer decision: accepted** on 2026-12-20
([decision](https://github.com/corten-run/corten/pull/3498#issuecomment-7887349180)): the established-client cost at 32 workers is taken for ending the
overflows, drops and retries.

Stands on: measured (the 2026-12-19 c-48 shared-socket run above, 96 trials in eight rounds,
receipt sha256 `4760fc93c5886e12090bfb8b72808fbeb0e855eb406bb20214d0b97f434db2ab`; Linux
7.0.0, three interleaved trials per depth for each arrival type,
TCP and TLS, and runtime, default and `per_core`; three k6 one-CPU page trials and three
full-queue memory trials at each depth, the memory trials held by `App::max_connections(1)`;
the earlier k6 and Windows loopback runs above; for the depth per CPU, ten interleaved
rounds of each `async` and `baseline` load above and twelve of the synchronized burst on the
default runtime and `per_core`, each on one c-8 with 4 server CPUs, `nstat` and `ss` per
run; for the p99.9 at 2x `async` and growing the descriptor table first, twelve interleaved
rounds of four builds on one c-8 with a Xeon Platinum 8168 with the connects together, two of
them (`main` and #3458's head) also with the connects spread over 2 s, two 10 ms time-series
trials of those two, and an earlier twelve rounds on a Xeon Platinum 8358, tags
`evidence/fd-pregrow-run-3` and `evidence/fd-pregrow-arms`; for the established clients'
cost once handshakes take turns, twelve interleaved rounds of the synchronized burst on one
c-8 with a Xeon Platinum 8280, tag `evidence/handshake-turns-run-3`); platform (Linux admits backlog plus one in these tests; the caps above;
`std::thread::available_parallelism` counts the CPUs the affinity mask and the cgroup's CPU
quota allow, on Linux 7.0 with cgroup v2 and Rust 1.100.1: 4,096 under a 4-CPU cpuset and
2,048 under a 2-CPU quota, read back with `ss`); reasoned (the per-core pool uses those CPUs,
while the default runtime's actual worker count is read from Tokio's metrics, and every
connection comes through the one socket below 32; that accepts wait while a shared descriptor
table grows; that a queued socket is charged to the
container's memory only once accepted; that the synchronized bursts were bound by the
server's handshakes); value (avoid a second-long connect under a burst, Values 1, as a
default with no setting to find, Values 7, at the established clients' cost measured in the
accepted 4-CPU TLS trade above and the 32-worker plain-HTTP trade the maintainer accepted on
2026-12-20).

Revisit when: a round or app sees listen overflows at 1,024 per worker in a burst the server
should take; the tested full-queue memory cost or delay to established clients is shown to
outweigh the benefit in a deploy; a like burst measures the established clients' p99 ratio
above the 95% interval of the accepted 4-CPU TLS figure (above 2.01 or 3.09 times on the
default runtime, or 1.87 or 3.78 times on `per_core`, at 2,048 or 4,096 newcomers on 4
CPUs); a like burst of 16,384 newcomers on 32 workers measures the established clients'
first-second p99 ratio above the 95% interval of the accepted 32-worker figure (above 8.03
times on the default runtime or 6.73 times under `App::max_connections`), or sees the
shared queue overflow or drop at 4,096 or 16,384; `per_core_sockets(false)`'s shared socket
from 32 CPUs, which that run did not take, is measured under a burst; the per-core pool's size or the 32-worker threshold for sockets of their own changes;
`available_parallelism` stops counting the cgroup quota or affinity; a descriptor table
grown before serving is shown not to cost the `per_core` rate on a host like the 8168 (the
drop is measured on one such host, its absence on one 8358), or the kernel grows a table
threads share without making them wait; or a
platform's cap changes or is shown to need a different default.

Last checked: 2026-12-19, the c-48 shared-socket run above (sfo2, Linux 7.0.0-48-generic,
96 trials, receipt sha256 `4760fc93c5886e12090bfb8b72808fbeb0e855eb406bb20214d0b97f434db2ab`,
accepted by the maintainer on 2026-12-20); 2026-12-19, the established clients' cost with handshakes taking
turns, as [Choice 92](092-handshake-turns.md) records it (`7e8e34301b` against `main`
`076bcf5b5a`, tag `evidence/handshake-turns-run-3`); 2026-12-19, the p99.9 at 2x `async` and growing the descriptor table first on
Linux 7.0.0 (a c-8, Xeon Platinum 8168, the server on 4 CPUs, `net.core.somaxconn` raised to
65,535), the arena entry without PGO at `main` `7d599f84ca`, at #3458's head `24c2e6581f` and
at the cap build `0de93185c5` (tag `evidence/fd-pregrow-arms`), gcannon
0.16.1, receipts sha256 cae76e8a45b5b2e6799adb83b366b8a577f5b5185425e686834524abed39a279,
with the earlier run on a Xeon Platinum 8358 (receipts sha256
d547f69fce9eea7089c502c4280f4857b66432819064815b6442a17208f71a97), both summarized under the
tag `evidence/fd-pregrow-run-3`; 2026-12-18, the depth per worker on Linux 7.0.0 (a c-8, Xeon Platinum 8280,
`net.core.somaxconn` raised to 65,535 as HttpArena does), the arena entry with PGO at `main`
`1609f40bcf` against `e220172d8e`, gcannon 0.16.1; 2026-12-18, the synchronized burst on
Linux 7.0.0 (a c-8, Xeon Platinum 8358, the same host tuning, the server in the host's
network on 4 CPUs), the arena entry without PGO serving TLS on `corten::listeners(8081)`
with HttpArena's RSA-2048 test certificate and choosing its runtime by an environment
variable, at `main` `1609f40bcf` against `db7fdb75ea`, the generator a Python 3.14 `asyncio`
script not in the Corten repository; 2026-12-18, `available_parallelism` on Linux 7.0 with
cgroup v2, Rust 1.100.1; 2026-12-15, the `limited-conn` and `async` rounds in
[Choice 79](079-per-core.md) of `6ab6a7d699` and `62de700fb9` (Linux 7.0,
`nstat` per round); 2026-11-08, earlier k6 bursts on Linux 6.18 at `c65c10ec` (128), `3249bbed`
(511) and `1a84048d` (4,096), and the Windows 11 loopback run recorded in `c62a8706`;
2026-12-11, the synchronized TCP and TLS bursts, the one-CPU page runs and the full-queue
memory measurements on Linux release builds without PGO, using Corten
`6a5eb77a27e3ff858b90e7d2c894deec14c74c2c`. For each depth the build set `BACKLOG` in
`crates/corten/src/app.rs` to that depth before building both the arena entry and the marketplace
Corten app. The HttpArena entry SHA (`http-arena/HttpArena@8bf890c9ba08e971cf8e2df3d424d2e7a7c608a3`)
identifies an unpublished local snapshot. The entry used that Corten checkout as a path dependency
and `corten::listeners` for both ports instead of a hard-coded TLS backlog. The run selected
the default or `per_core` runtime without rebuilding. The synchronized burst used a Python
`asyncio` generator (`burst.py`) that is not in the Corten repository.
