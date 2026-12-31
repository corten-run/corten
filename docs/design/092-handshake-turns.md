# <a id="choice-handshake-turns"></a>**Connections take turns at a listener's step before HTTP, so a burst of TLS handshakes does not hold up the requests of connections already established.**

[Back to the design index](../design.md#choices)

A step before HTTP (`serve_wrapped`, `serve_wrapped_with` and the `Server`
methods of those names: a TLS handshake) runs in its connection's task, and Tokio runs the
tasks that are ready in the order they became ready. A TLS 1.3 handshake costs the server one
poll of about a millisecond (the key exchange and the signature) and a request on an
established connection tens of microseconds, so when a burst of connections arrives, every
request that becomes ready waits behind every handshake that was ready before it
([Choice 34](034-listen-backlog.md) measured that wait as the established clients' p99 and
accepted it as the cost of its deeper queue). So each poll of a step takes a turn
(`crates/corten/src/turns.rs`), by four rules that read only what the server already knows
(how many connections are in their step, when the last step poll ended, how long it took and
how long a step then waited for its own):

1. A connection that is alone in its step is polled as before: no turn is taken and no clock
   read, so one new connection at a time costs what it did.
2. Otherwise a poll of the step first takes a turn. A listener has one turn for each worker
   thread of the runtime its connections run on (on `per_core`, each worker has one for each
   listener), and a step waits for one in line, first come, first polled, without being
   runnable meanwhile.
3. A step polled sooner after the last step poll than that poll took gives way to the
   runtime once, holding its turn (`tokio::task::yield_now`): Tokio polls its I/O driver,
   which makes the tasks whose sockets are ready runnable, before it comes back to the step.
   So while steps follow one another, a worker runs the connections that have a request
   ready between two step polls. With nothing else ready the yield returns at once.
4. A worker that always has requests ready takes longer to come back to a step than a step
   poll takes: Tokio polls the driver again only after 61 tasks, and a runtime of one thread
   queues a step that was handed its turn behind every task already waiting. The steps are
   owed the time a step's poll waited for its thread once it was asked for (by what the step
   waited on, by the turn it was handed in line, or by its yield; the step's waker notes
   when), each stretch between two step polls on a thread once and 10 ms at most, and each
   poll in a turn takes its length off what is owed. While a poll of the recent mean length
   is owed, a step takes its turn without the yield, and the steps in line are lent as many
   more turns as such polls are owed (at most 64, and no more than there are steps in line);
   a lent turn is taken once, without the yield. So on a worker kept busy the steps get
   about as much of its time as the tasks that kept them waiting, in runs of about what is
   owed, where the first three rules alone give them one poll for each 61 tasks; a thread with
   nothing else to run owes them nothing. What is owed lapses when no step has been polled
   in a turn for 10 ms, and a turn lent that no step took is taken back.
A turn is held for one poll and the yield before it, never while the step waits for its
client, so a client that stalls its handshake holds no turn; a step dropped in line or in its
yield gives its turn back, and one that panics in a lent turn has used it. A listener with no
step (`serve`, `serve_on`) takes no turns, and its connections' tasks are what they were: the
listener chooses once, by the step's type. There is no setting: the rules have no figure an
app knows better than the server's own clock, and the two bounds (10 ms, 64 turns) only limit
how long one run of step polls holds a worker that was busy that long with other tasks.

Measured (2026-12-19, tag `evidence/handshake-turns-run-3`). On a c-8 with the server on 4
CPUs, 192 established HTTPS clients requested JSON while 1,024, 2,048 or 4,096 newcomers
dialed over TLS at once (the burst of [Choice 34](034-listen-backlog.md)): twelve
interleaved rounds against `main`, with `main`'s image a second time as an A/A and a fresh
server each trial. This over `main`, as the median of the rounds' ratios [one-sided 95%
bounds]; the p99 counts the requests begun in the first second after the release:

| Runtime, newcomers | Established p99 ms, `main` | this | ratio | Established requests begun | Newcomers' mean time to a finished handshake | Slowest newcomer | Server CPU time | Peak memory |
|---|---|---|---|---|---|---|---|---|
| default, 1,024 | 176.6 | 1.9 | 0.011 [0.010-0.012] | 1.287 [1.257-1.295] | 1.002 [0.915-1.078] | 1.023 [0.947-1.113] | 1.080 [1.016-1.102] | 1.031 [1.001-1.048] |
| default, 2,048 | 367.0 | 2.1 | 0.006 [0.006-0.007] | 2.253 [1.945-2.443] | 1.003 [0.950-1.035] | 0.989 [0.957-1.036] | 1.051 [1.020-1.095] | 1.024 [1.006-1.047] |
| default, 4,096 | 483.1 | 2.1 | 0.004 [0.003-0.005] | 1.645 [1.409-1.718] | 1.010 [0.949-1.074] | 1.033 [0.985-1.064] | 1.073 [1.015-1.119] | 1.074 [1.047-1.087] |
| `per_core`, 1,024 | 171.6 | 7.5 | 0.045 [0.032-0.053] | 1.263 [1.195-1.292] | 1.011 [0.904-1.032] | 0.935 [0.865-1.020] | 1.058 [1.024-1.105] | 1.007 [0.979-1.024] |
| `per_core`, 2,048 | 381.5 | 11.0 | 0.028 [0.021-0.037] | 2.128 [1.790-2.408] | 1.028 [0.989-1.113] | 1.077 [0.993-1.125] | 1.024 [1.016-1.052] | 0.999 [0.961-1.025] |
| `per_core`, 4,096 | 521.4 | 15.0 | 0.023 [0.019-0.042] | 1.586 [1.470-1.699] | 1.059 [0.970-1.093] | 1.052 [0.967-1.093] | 1.076 [1.033-1.123] | 1.015 [1.003-1.036] |

Every newcomer finished on both sides. `main` against itself read 0.877 to 1.306 times on
that p99 (the medians of the six cells) and 0.925 to 1.019 on the other columns. So the
newcomers' times held (every bound between 0.865 and 1.125), and the turns cost the server
1.02 to 1.08 times the CPU time of a trial (every lower bound above 1) and up to 1.074 times
its peak memory (72.3 to 78.0 MiB at 4,096 on the default runtime). One newcomer at a time
(400 connections, the step alone) cost what it did: the handshake's p50 was 1.000
[0.992-1.014] and 0.996 [0.992-1.004] times, and the server's CPU time for a connection
1.004 [0.990-1.019] and 0.993 [0.988-0.998], on the default runtime and `per_core`.

On a server whose 4 CPUs plain HTTP load kept busy (gcannon, 256 connections), over eight
rounds of the 1,024 burst, the established clients' p99 in the first second was 0.420
[0.334-0.474] times `main`'s on the default runtime (59.1 to 23.4 ms) and 0.539
[0.442-0.618] on `per_core` (41.5 to 22.5 ms). The newcomers' mean time to a finished
handshake was 1.013 [0.968-1.074] and 0.913 [0.866-0.982] times, and the slowest newcomer's
1.442 [1.343-1.508] times on the default runtime (1,565 to 2,222 ms: the limit below) and
0.971 [0.945-1.019] on `per_core`. A build with nothing owed, so the first three rules
alone, read that p99 at 0.356 and 0.325 times `main`'s and the slowest newcomer at 1.635 and
1.738 times: rule 4 gives the newcomers that time back (the slowest 0.852 and 0.548 times
the three rules') for 1.156 and 1.754 times the three rules' p99.

On what the turns cost the plain load's own rate, two declared readings disagree. This one
read 0.935 [0.920-0.999] times `main`'s on the default runtime, a decided drop of up to 8%
(and rule 4 against the three rules alone 0.968 [0.945-0.980]), and decided nothing on
`per_core`: 0.955 [0.916-1.052], where `main` against itself read 0.966 [0.862-1.019],
outside the factor of 1.15 the plan allowed an A/A. A reading of that rate alone
(2026-12-20, sixteen rounds, this change with `main` merged against that `main`, tag
`evidence/handshake-turns-run-4`) read no change: 1.013 [0.973-1.057] times on the default
runtime and 1.004 [0.993-1.028] on `per_core`, with `main` against itself at 0.972
[0.927-1.024] and 1.007 [0.970-1.054]. Both clear the bound of 0.90 the plans gave that
rate. Their intervals overlap only between 0.973 and 0.999, on different builds of `main`,
so the default runtime's cost to the load is not settled between none and 8%.

The same plan on the head before a fix that changed no rule (`ae5f0c8fe9`, on a Xeon
Platinum 8168, tag `evidence/handshake-turns-run-2`) passed every one of those bounds too,
and decided the load's rate in neither cell (lower bounds 0.927 and 0.809, beside A/A lower
bounds of 0.840 and 0.814). Not measured: more than 4 server CPUs, a step other than a
rustls handshake with an RSA-2048 certificate, resumed sessions, and a server kept busy by
TLS requests rather than plain HTTP.

The trade, plainly. The turns favor the clients a server already has, and on a server whose
CPUs are all busy someone pays for that. On the default runtime it is the newcomers: the
slowest of a 1,024 burst finished its handshake about 1.34 times later than on `main`
(1.335, 1.442 and 1.337 times in the three readings that have it; their mean did not move).
On `per_core` it is part of the established clients' gain: rule 4 gives the newcomers their
time back there (the slowest at 1.008, 0.971 and 0.996 times `main`'s), and the established
clients' p99 during the burst is then 1.57 to 1.78 times what the first three rules alone
gave them (1.574, 1.754 and 1.783 times), still about half `main`'s (0.503, 0.539 and
0.548 times). On the rate of the server's other requests two readings disagree: a decided
drop of up to 8% on the default runtime in one (0.935 [0.920-0.999]) and no change in the
other (1.013 [0.973-1.057], and 1.004 [0.993-1.028] on `per_core`), both above the bound of
0.90. And a burst on an idle server took 2% to 8% more of the server's CPU time and up to
1.074 times its peak memory (the table above: the third reading's, of the code as it is).

Limit. On the default runtime a step waits on the worker Tokio queued it on, and Tokio
moves a queued task to another worker only when that one has nothing to run. On a server
whose workers are all busy, the workers with no step in their queue owe the steps nothing, so
there the steps get less than the other tasks do and a burst's newcomers finish later than
they did before the turns; on `per_core` every worker has its own listener, turns and steps.

Considered and not taken. Leaving the wait as [Choice 34](034-listen-backlog.md) accepted
it: the cause is the order Corten's own tasks run in, and the rules above remove it for
the cost measured. Running the
step on a runtime or thread pool of its own: threads beyond the app's workers on the same
CPUs hand the same contention to the kernel's scheduler, and a `per_core` worker's
connections would begin on another thread than the one that serves them; not built. A limit
on the handshakes in progress alone (rule 2 without rule 3): Tokio runs a task woken by the
one it just ran next, so the steps would still follow one another without the connections
that have a request ready running between them. The first three rules alone: on a worker
that always has requests ready the steps get one poll for each 61 tasks, so a burst's
newcomers wait for the server's requests instead of sharing its workers with them.

Stands on: platform (Tokio 1.55.0 runs ready tasks in the order they were woken, runs a
task woken by the one it just ran next, three in a row at most, wakes a task that called
`yield_now` after its next poll of the I/O driver, polls the driver every 61 tasks while it
has tasks to run, and moves a queued task to another worker only when that one has nothing
to run); measured (Linux 7.0.0, one c-8 with a Xeon Platinum 8280, the server on 4 CPUs:
twelve interleaved rounds of the synchronized burst at 1,024, 2,048 and 4,096 newcomers and
of one newcomer at a time, and eight of the 1,024 burst on a server kept busy by plain HTTP
load, each on the default runtime and `per_core`, against `main` with an A/A, by a plan
whose gates were declared before the run, tags `evidence/handshake-turns-plans-3` and
`evidence/handshake-turns-run-3`; the same plan on the head before the fix, on a Xeon
Platinum 8168, tag `evidence/handshake-turns-run-2`; the plain load's rate on a busy
server by a plan declared for it alone, sixteen rounds on one c-8 with a Xeon Platinum 8280,
tags `evidence/handshake-turns-plans-4` and `evidence/handshake-turns-run-4`); reasoned (a
step alone in its step takes no turn, so one connection at a time
pays nothing; a turn is never held while a step waits for its client, so no client can
hold one; what is owed is bounded, lapses and is only what a step's poll waited while its
thread ran something else, so an idle server never owes); bet (an app's step before HTTP is
a TLS handshake or costs like one: a long poll or two and short ones; an app prefers its
connected clients' requests answered on time to a burst's newcomers a little sooner, since
the newcomers are waiting on their handshakes either way); value (the request path stays
fast for the clients a server already has, and the framework owns a wait that its own order
of tasks creates).

Revisit when: Tokio orders ready tasks by something other than the time they became ready, or
gives a task a way to run after the tasks whose I/O is ready without the wait for its next
driver poll (then rule 3, or all four, may be the runtime's to do); Tokio gives a task a
way to run on a worker that has nothing to run, or moves queued tasks off a busy worker
(then the limit above may go); Tokio's default of 61 tasks between two driver polls changes,
or Corten sets it (what a step that yields waits for, and what rule 4 makes up); on a busy
server on the default runtime the slowest newcomer of a like burst is shown to finish its
handshake later than about 1.6 times `main`'s (measured 1.34 to 1.44 times with upper bounds
up to 1.51, and 1.60 to 1.66 under the first three rules alone: at 1.6 rule 4 gives the
newcomers nothing back), or on `per_core` later than about 1.15 times (measured 0.97 to 1.01
times with upper bounds up to 1.05, and `main` against itself between 0.92 and 1.02 there:
1.15 is past both spreads together); a like burst measures the established clients' p99
during it, or its newcomers' time to a finished handshake on an idle server, outside the
bounds the reading's plan gated; a busy server's other requests are shown to be served at
less than 0.90 times
`main`'s rate during a burst (the reading's bound); a step other than a TLS handshake (one
whose polls are all short, or one that blocks its thread) is shown to be served worse in
turns; a deploy shows a run of step polls
holding its requests longer than the 10 ms bound allows for; or the step is given a place
of its own to run (then the turns are that place's).

Last checked: 2026-12-23, Tokio 1.55.0 (`Cargo.lock`) read for what this stands on: unchanged.
A worker that parks while no other is looking for work now checks the queues once more, so a
task queued just before it parks is not left for the next wake;
2026-12-19, Tokio 1.54.2 read for the order of ready tasks, the
task run next, `yield_now`, the 61 tasks between two driver polls and when a worker takes
another's task; 2026-12-19, the bursts on Linux 7.0.0 (a c-8, Xeon Platinum 8280, the server
in the host's network on 4 CPUs, `net.core.somaxconn` raised to 65,535), the arena entry
without PGO serving TLS on `corten::listeners(8081)` through `corten::serve_wrapped` with
rustls 0.23.48 and HttpArena's RSA-2048 test certificate, at `7e8e34301b` against `main`
`076bcf5b5a`, the plain load from gcannon 0.16.1 and the bursts from Python 3.14 `asyncio`
scripts kept under the tag, receipts sha256
468228396bd136243abf92c06d6801ed3949dc8181637ace8b65fa6a8df8d26f, tag
`evidence/handshake-turns-run-3`; 2026-12-19, the same bursts at `ae5f0c8fe9` on a Xeon
Platinum 8168, receipts sha256
8d799b27ab27db0b2450c6ef1f0d6dc4e174fd6f878da12b9e065b1ebbb9d928, tag
`evidence/handshake-turns-run-2`; 2026-12-20, the plain load's rate during the 1,024 burst
on a busy server, on the same kind of host with the same entry, at `1b32c17d6e` against
`main` `501a9c66b2`, receipts sha256
0340a23dff7ed04dba8aa2ceb94dddfde5bc4f9312816b0964159f0749397c3a, tag
`evidence/handshake-turns-run-4`.
