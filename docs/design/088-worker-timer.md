# <a id="choice-worker-timer"></a>**On a per-core worker, an app's waits are the worker's: `corten::time` ends them in the worker's park hooks; Corten's connection timers stay Tokio's.**

[Back to the design index](../design.md#choices)

On a `per_core` worker ([Choice 79](079-per-core.md)) on Linux, the waits an app
makes with `corten::time` (`sleep`, `sleep_until`, `timeout`, `timeout_at`, `interval`,
`interval_at`, on Tokio's `Instant`, with Tokio's signatures but for the error a timeout gives,
Corten's own `Elapsed`, since Tokio's cannot be made outside Tokio) are kept in the worker's
own queue, which starts at the worker's first such wait, with its `timerfd` and its
task (below): a worker that never waits has none of them. The queue files a wait due within
4,096 of the timer's 0.05 ms steps (204.8 ms) by the step it is due by, in a ring of steps
with a bitmap of the filled ones, so queueing, dropping and ending such a wait take the same
few instructions however many wait, and a step's waits end together, in the order they were
queued; a wait further off is kept in a heap, as every wait was until `4e0e021c53`, and is
filed by its step once a look finds it that near. A wait made for a duration reads the clock
once, for its deadline. The queue reads it once each time it looks for due waits, and as a
wait is queued or moved only when the timer has to be set sooner for it; a wait the queue
ended is found ended at its next poll without the clock or the queue's lists (until
`4e0e021c53` a wait read the clock five times: as it was made, three times at its first poll
and once at the poll that found it ended). So a wait whose deadline has passed by its first
poll ends at that poll when the queue knows the time has passed, by its own last reading or
by the one its thread last took for a deadline, and otherwise at the queue's next look, which
the timer, set for a step no later than the one that deadline falls in, brings (until
`4e0e021c53` it always ended at that poll). A wait dropped or moved on the
worker's thread leaves it at once; one dropped, polled or reset on another thread wakes that
task, which lets go of it, as does the worker's next park, and the task that last polled the
wait is woken then. The worker's runtime
ends the due ones from Tokio's `on_thread_park` and `on_thread_unpark` hooks, each time it is
about to wait for I/O and each time it wakes. One Linux `timerfd`, registered with the
worker's I/O driver, is set as the worker parks for the earliest deadline left, and sooner as
a wait is queued or moved on the worker's thread when that wait is due before the timer is
set for, no sooner than
0.1 ms ahead, rounded up to a 0.05 ms step every worker shares, and cleared at a park when
nothing is queued, so a wait that was dropped costs no wake on a worker that parks before its
deadline; a busy worker that does not park can still have its timer go off for it, once, which
runs its task. It ends an idle worker's wait for I/O. A busy
worker runs the hooks only when its run queue is empty, and after every 61 tasks it polls its
I/O driver without them. If the timer has gone off, that poll wakes the worker's backstop task,
which joins the back of the run queue; the due waits end, and the timer is set for the next,
only when that task runs. So on a busy worker a wait ends later by as long as the tasks queued
ahead of the backstop task take, where a wait on Tokio's timer has its task woken in the
driver's turn itself (measured below, at 8,000 and 16,000 connections). From `4e6528ff62` a
worker that has not looked at its queue for 1 ms also looks as a wait is queued, by the
reading of the clock that wait took for its deadline (the time is no earlier), and wakes the
tasks of the waits that are due: it reads no clock and sets no timer for that look, and a
timer that has gone off still brings the backstop task, which sets it for the next wait. So
a busy worker on which waits keep being made ends its due waits a millisecond's worth at a
time, as Tokio's timer does, and one on which none is made still waits for the backstop
task. A wait polled on another thread after its worker queued
it (moved there, to another worker's thread or into `spawn_blocking`) is Tokio's from then on,
and its worker lets go of it when its task is woken for it or at its next park, whichever is
first; one first polled on another thread (made on the worker and handed to `spawn_blocking`
before it is polled, say) is Tokio's from the start and never queued. If the timer cannot be
set, the worker gives its
waits to Tokio's timer. A worker's queue starts only under the worker's own runtime (its id
is recorded with the worker), so a wait first polled under another Tokio runtime entered on
the worker's thread is that runtime's; once the queue has started that is not looked at again,
and such a wait is queued and ends only when the worker's runtime next parks or wakes (until
`eec442d6d2` the queue could start under the other runtime). A wait made on a worker
and polled on a thread with no Tokio runtime before it has ended panics, where a Tokio wait
made on a runtime can be polled anywhere. A wait not polled since it was made or moved reads
as not ended (`is_elapsed`), even past its deadline, as Tokio's does; one in a worker's queue
reads as ended once its deadline has passed, up to 0.15 ms before the worker ends it, where
Tokio's reads so only once its timer has gone off. After a tick, an interval's next wait is
given to no timer until the next `tick` polls it, as with Tokio's, so a task that stops ticking
is not woken (until `eec442d6d2`, off a worker it was, once, at the next tick). Reset on another thread, a queued wait leaves the
queue as above: its task is woken when the worker lets go of it, and its next poll queues the
wait for the new deadline, so the task is woken at that deadline as Tokio's would be, and once
before it (until `f41d4eb9a3` nothing woke it, and a task whose wait another thread moved could
wait forever). The waits take part
in Tokio's cooperative budget as Tokio's do. Off a worker and off Linux, `corten::time` is
Tokio's, so a test that pauses Tokio's clock, which runs off a worker, sees its waits follow
that clock. On a worker the queue reads the system's clock, which Tokio's auto-advance and
`advance` do not move, and a wait made there for a duration reads the system's clock for its
deadline (from `2087b2a394`; Tokio's until then, the same clock unless a test has paused
it). The queue takes that reading as a lower bound of the time, and a paused clock moved
ahead of the system's had it take a time that had not come: a wait already queued ended
early, with a panic at its next poll in a debug build, and a wait made after was held back
by the lead. An interval's start, an interval reset to now and `is_elapsed` read that same
clock there (from `9984619089`). So under a paused clock a wait there can end before the paused clock reaches
its deadline or long after: it ends when the system's clock reaches it, which two tests
check with a worker's clock paused and moved ahead. A deadline an app takes from Tokio's
`Instant::now()` under such a clock and hands to `sleep_until`, `timeout_at`, `interval_at`
or a reset is still that clock's, and ends the lead later. The timers Corten keeps for a
connection (its deadline, its
send and body-read timeouts, an event stream's keep-alive) are Tokio's everywhere, as before
this Choice ([Choice 77](077-deadline-timer.md)). The guide and the examples wait only with
`corten::time`; `tokio::time` still works anywhere, at Tokio's precision, and a dependency's
waits stay Tokio's.

The crate needs Tokio 1.53. Every `current_thread` runtime from 1.47.0 on looks for work again
after `on_thread_park` and does not block when the hook left some, but before
[tokio-rs/tokio#8222 runtime: don't skip the driver when before_park schedules work](https://github.com/tokio-rs/tokio/pull/8222)
it then skips its driver entirely, and its loop starts its count of 61 tasks again: it neither
reads its sockets nor fires its timers at that park (read in 1.47.0, 1.50.0, 1.51.1, 1.51.3 and
1.52.3; the stall reported in
[tokio-rs/tokio#8212 The current-thread runtime is not checking the IO/timer driver when `on_thread_park()` spawns a task in Tokio 1.50](https://github.com/tokio-rs/tokio/issues/8212)).
The worker's park hook wakes the tasks of the waits it ends, so a worker whose parks keep
ending waits would go that long without reading its sockets or its `timerfd`, starving its I/O.
The fix polls the driver once without blocking there; it is in 1.53.0, 1.51.4 and 1.52.4
(read in each). It makes and sets the `timerfd` through rustix's safe API (`timerfd_create`,
`timerfd_settime`; `rustix` 1, of which this needs only the `std` and `time` features, on Linux
alone), a new dependency: neither Tokio nor mio exposes a `timerfd`, and the libc calls need `unsafe`, which
Corten's own code does not have ([Rule 11](../design.md#rule-no-unsafe)). On x86-64 and aarch64 Linux rustix
calls the kernel itself (`linux-raw-sys`), with no libc. It added 0.25 s (+2.5%) to a clean dev
build of the crate (`json,compress`, 8 jobs) and 0.17 s (+0.8%) to a release one, two builds a
side; rustix's library unit took 0.8 to 0.9 s of the dev builds and 1.1 s of the release ones,
and `linux-raw-sys` 0.1 s of each.

Why: Tokio's timer counts whole milliseconds. It rounds a deadline up to the next one, and a
current-thread runtime with nothing to run parks for whole milliseconds counted from the one it
went idle in. Under the HttpArena `/delay/10` handler with 32 workers, a probe build
(`63690bb507`) timed each wait: Tokio's timer fired 1.07, 1.04 and 0.93 ms after the deadline on
average at 1,024, 4,096 and 16,000 connections (p99 1.7 to 1.9 ms), and the woken task then
waited 0.13, 0.39 and 0.79 ms more in the worker's queue behind the others the same tick woke (a
weighted mean of 28, 73 and 90 waits per tick). CPU scheduling was not the cause: run-queue wait
was under 0.2% of each worker's time and pinning the workers to CPUs changed nothing. ntex,
which the arena's async test compares, runs its due timers on each turn of its loop and parks
for the exact time left (`ntex-rt` 4.11.0, `Runtime::poll`). Tokio 1.54.1 runs `on_thread_park`
before it decides to block and blocks only when the hook left nothing to run
(`current_thread::Context::park`), so waits ended there cost no extra wake.

Measured on this form (the crate's source of `b1d16afbc1` but for comments and one import's
place) against main (`f357a37284`), the arena's entry with its sleep switched to
`corten::time::sleep` (`tokio::time::sleep` on main), PGO builds, on one 8-vCPU cloud VM (Xeon
Platinum 8280), the server on 4 vCPUs (two cores and their siblings) and the arena's load
generator on the other 4, at the arena's connections per server CPU (256 for baseline,
limited-conn and json, 2,000 for async) and at 4,000 and 8,000 for async, ten rounds alternated,
10 s runs (15 s for json), as paired geometric means of the rounds' ratios with 95% intervals.
Async answered 14.6% more requests a second (+13.5..+15.8), with mean response 0.872 and p99
0.842 of main's, at 6.4% more CPU a request (+2.4..+10.5): main left the server's CPUs 38% idle
there (2.46 of 4 busy, against 3.00), so the wakes cost CPU that was free. The rate follows from
the time: the load is a closed loop, each connection sending its next request when the last is
answered, so a shorter wait is more requests, not more capacity. Baseline, limited-conn and
json, which do not wait, moved +0.7%, +0.6% and +1.0% in requests a second and -0.7%, -0.6% and
-1.0% in CPU a request, every interval spanning zero. Once async saturates the CPUs, at 4,000
and 8,000 connections, requests a second moved -1.2% (-3.0..+0.7) and -0.3% (-2.6..+2.0) and
CPU a request +1.9% (0.0..+3.8) and +2.2% (-2.3..+6.9), and p99 rose 18.3% (+15.5..+21.1) at
8,000, to 65.8 ms from 55.6: on a busy worker the due waits end only when the backstop task the
timer woke reaches the front of the run queue (below).

The tail at saturation was read twice more against main `0a7aac15e0`, each time on one 8-vCPU
cloud VM with the placement and settings above. First, on `8f2ad7d65e`'s crate, eight
alternated rounds (Xeon Platinum 8280) beside two runs an arm of builds that also counted
which path ended each wait and timed how late each `/delay` wait resumed its handler. A busy
worker's run queue is seldom empty, so its hooks seldom run: at 8,000 connections a worker
parked 294 times a second, and 93.5% of the waits were ended by the backstop task, 457 each
time it ran, 8.4 ms after their deadline on average (p99 17.4 ms); at 16,000, 96.0%, 15.9 ms
late on average (p99 38 ms). A handler resumed 36 ms after its wait's deadline at p99 against
main's 24 ms at 8,000, and 76 ms against 42 ms at 16,000 (histogram bucket edges). Main's waits,
on Tokio's timer, have their tasks woken in the driver's turn, so they join the run queue once;
this form's wait for the backstop task to come round first. Those rounds read p99 1.172 of
main's (1.054..1.303) at 8,000 and 1.080 (1.020..1.143) at 16,000, with requests a second and
mean response intervals crossing 1 at both. Second, on `8314ca1ee3`, nine alternated rounds on
another VM (Xeon Platinum 8168), a screen alone, which reproduced the tail: p99 1.231 of main's
(1.210..1.253) at 8,000, with requests a second 0.997 (0.981..1.012) and mean 1.003
(0.988..1.019), and 1.309 (1.240..1.382) at 16,000, where requests a second read 0.917
(0.883..0.952) and mean 1.107 (1.059..1.157). At the arena's 2,000 connections the two read
1.155 (1.150..1.160) and 1.109 (1.094..1.125) of main's requests a second, at 4,000 0.980
(0.971..0.990) and 0.984 (0.956..1.013).

The queue by step and the busy worker's look (`4e0e021c53` and `4e6528ff62`; every wait was in
the heap until then) came from counting a wait's instructions on main `3fcc18ca9f`: the
arena's entry on a local Linux machine (AMD Ryzen 9 9955HX), the server on two cores and their
siblings and the load generator on two more, `/delay/10`, 10 s runs under `perf stat`, with a
profile's shares scaled to the count. At 4,000 connections a request ran 10,378 to 10,516 user
instructions, against 9,251 to 9,278 for the same commit waiting with `tokio::time::sleep`
and 8,803 for the commit before this Choice (`67df237c33`). Of the difference the heap's
`take` was 694 and its `swap` 287, the clock's reads 335 (428 against 93), `Sleep::poll` 270,
and cloning and waking a waker 329, where Tokio's own `Sleep::poll`, `sleep`, drop and
`wake_all` ran 771. With the ring a request ran 8,972 to 9,048 (`4e6528ff62`, three runs):
the heap's two functions run for no such wait, the clock's reads are 165 and `Sleep::poll`
138.
It was then screened with the placement and settings of the first 8-vCPU screens (above) on
one 8-vCPU cloud VM (Xeon Platinum 8280), ten alternated rounds of five arms: the commit
before this Choice, main `3fcc18ca9f`, the ring alone (`4e0e021c53`), the ring with the busy
worker's look (`4e6528ff62`, this form) and this form with FX (Not chosen below). Against
main, this form read requests a second 1.004 (1.001..1.006) at 500 async connections, 1.011
(0.981..1.042) at 2,000, 1.038 (1.007..1.070) at 4,000, 1.061 (0.986..1.142) at 8,000 and
1.036 (1.020..1.052) at 16,000, with p99 0.994 (0.988..0.999), 0.939 (0.823..1.071), 0.911
(0.795..1.043), 0.868 (0.773..0.974) and 0.880 (0.867..0.894), and CPU a request 0.969
(0.946..0.993) at 4,000, 0.943 (0.878..1.013) at 8,000 and 0.965 (0.951..0.980) at 16,000;
baseline read 1.012
(0.988..1.037) and json 1.043 (0.988..1.100), no change shown. Against the commit before this
Choice it keeps the gain at 500 and 2,000 (1.134, 1.131..1.137, and 1.156, 1.137..1.175),
shows no change at 4,000 (1.004, 0.966..1.044, with p99 0.972, 0.925..1.021) and at 16,000
answers 3.7% more (1.037, 1.027..1.048) and slower: a mean response of 1.043 (1.015..1.073;
93.5 ms against 89.7 ms), a p90 of 1.018 (1.004..1.033) and a p99 of 1.014 (1.006..1.023),
where main's read 1.080 (1.050..1.112), 1.107 (1.089..1.125) and 1.152 (1.138..1.166). At
8,000 it costs more CPU than that commit and is not shown to
be no worse in the rest: CPU a request 1.101 of that commit's (1.013..1.196), a rise the
interval shows, with 0.962 of its requests a second (0.887..1.043) at a p99 of 1.115
(0.931..1.335), those two intervals wide because a round's p99 there was either about 39 ms
or about 53 ms. The lower came in 7 of the 10 rounds for the earlier commit, in 5 for the
ring alone, in 4 for this form, in 4 with FX and in none for main, which read 0.906 of that
commit's requests a second (0.851..0.966) at a p99 of 1.285 (1.156..1.428) and 1.167 of its
CPU a request (1.094..1.245); the ring alone read 1.054 of that CPU (0.991..1.121) and FX
1.104 (1.065..1.145). At 4,000 and 16,000 this form's CPU a request read 0.964
(0.925..1.005) and 0.972 (0.939..1.005) of that commit's. So this form recovers most of
what this Choice lost at 8,000 connections and not all of it: a tenth more CPU a request
is shown there, and at 16,000 a mean response 4.3% longer, a p90 1.8% higher and a p99 1.4%
higher. The hardware counters of two more passes
an arm on that VM read 7,582 and 7,782 user instructions a request at 2,000 and 4,000
connections, against main's 8,742 and 9,102 and the earlier commit's 7,290 and 7,367. In
user plus kernel cycles a request they read 33,437 at 2,000 against main's 36,044 and the
earlier commit's 34,097, and at 4,000 more than either: 41,116 against 39,978 and 39,403
(two passes an arm, no interval). The screened code is this form's but for comments and
for the clock a worker's deadline is read from (`2087b2a394`), which leaves the machine
code as it was (the placement reading, below).

That cost against Tokio's timer comes from replacing Tokio's timer on a worker with
`corten::time`
([#3366 Give per-core workers Corten's own time: corten::time, ended in the park hooks](https://github.com/corten-run/corten/pull/3366)),
and this form is not shown by any interval to add to it. Stated as read, against the commit
before this Choice:
at 8,000 connections a tenth more CPU a request (1.101, 1.013..1.196) with requests a
second and p99 not shown to match; at 16,000 a mean response 4.3% longer (1.043,
1.015..1.073), a p90 1.8% higher (1.018, 1.004..1.033) and a p99 1.4% higher (1.014,
1.006..1.023), for 3.7% more requests a second. Main runs the form this one replaces, every
wait in the heap, and in the same rounds read 1.167 of that commit's CPU a request at 8,000
with 0.906 of its requests a second and a p99 of 1.285, and at 16,000 a mean response of
1.080 and a p99 of 1.152. Against main, no cost figure the screen read rises with an
interval that excludes no change (requests a second do rise). These fall, by their intervals: at 500 mean response and p99, each
by under 1%; at 4,000 CPU a request (0.969, 0.946..0.993) and mean response (0.964,
0.935..0.994), with 3.8% more requests a second; at 8,000 p99 (0.868, 0.773..0.974) and p90
(0.865, 0.755..0.990); at 16,000 p99 (0.880, 0.867..0.894), p90 (0.920, 0.911..0.929), mean
response (0.966, 0.951..0.981) and CPU a request (0.965, 0.951..0.980), with 3.6% more
requests a second. CPU a request at 8,000 read 0.943 of main's (0.878..1.013) and requests
a second there 1.061 (0.986..1.142): neither is shown to move, since each interval reaches
no change. One reading goes the other way and has no interval: in the hardware counters'
two passes an arm at 4,000 (above) this form is the worst of the five arms, at 41,116 cycles
a request against main's 39,978, 18.61 µs of CPU a request against 17.98 and 215,417
requests a second against 222,910. No form screened removes what is left against Tokio's timer
without a cost elsewhere that its intervals show: the ring alone keeps the heap's tail at
16,000, FX misses at 8,000, and PD and PDC lose requests a second at 4,000 (Not chosen
below). It is paid on a saturated worker's waits; where workers have CPU to spare, the
gain this Choice was made for stands (1.134 and 1.156 of that commit's requests a second at
500 and 2,000 connections). The maintainer's decisions of 2026-12-18 (below) accepted the
tail at 8,000 and 16,000 as the heap read it. The screens they rest on did not show CPU a
request at 8,000 to differ (+2.2%, -2.3..+6.9); this screen does, for the heap (1.167) and
for this form (1.101). That figure is this Choice's cost, read more closely here: merging
this form is not shown by any interval to add to it and is not a decision about it.

Its placement plan (`delaytwo` on two per-core workers, the class `delay-shuffled` with 82
placements, `7e85717354` against main `2f2f139a92`, on one fresh 8-vCPU cloud VM, Xeon
Platinum 8168) ran to its end and read nothing for it: the same-run A/A did not resolve, its
bound +2.23% with the labels swapped (+0.61% as recorded) against the +2% margin. The
change's own figures in that run were -1.67% in user plus kernel cycles a request with the
bound at +0.72%, user cycles -4.56% (bound -0.93%), kernel cycles -0.09% (bound +0.91%) and
user instructions -6.92% (every placement -7.61% to -5.81%). The plan's predeclared retry,
with 123 placements on another fresh VM of the same kind, is the reading: its A/A resolved
(bounds +0.92% as recorded and +1.49% with the labels swapped), and the change is -1.58% in
user plus kernel cycles a request with its bound at -1.11%, which meets the +2% margin. User
cycles read -5.33% (bound -3.86%), kernel cycles -0.19% (bound +0.40%) and user
instructions -6.91% (every placement -7.77% to -5.52%); the plan declares no reduction, so
it reads no CPU-cost win.

The placed head read a worker's deadline from Tokio's clock, and `2087b2a394` reads it from
the system's on a worker. Where Tokio's clock cannot be paused (no `test-util`, as in the
plan's probe) the two are one call, and the compiler folds them. Built by the placement kit
in a fresh container from the placed head and from the placed head with that commit's
`time.rs`, the probe's two files are not the same file (SHA-256 `d2384389...` and
`2884b7b3...`, 328 bytes apart), and they hold the same machine code: 31 of the 34
sections are byte for byte the same, among them `.text`, `.rodata`, `.data`, the thread's
data and the unwind tables, with the same program headers. The three that differ are the
static symbol table and its strings, where ThinLTO ends 323 names of the crate's own module
with a number made from that module's contents (with that ending taken off, the two tables
are the same in every symbol's address, size and name), and the build-id note, a hash of
the file. With the symbol table and the note removed the two files are the same file, and
so are the two builds' six shuffled placements in the kit's dry run, pad for pad. So the
reading above is of the machine code this form runs, at the addresses it runs at. The same
was read again after the second change to which clock is read (an interval's start, a
reset to now and `is_elapsed`, `9984619089`): that probe's file is a third (`2055a408...`),
with the same 31 sections, program headers and stripped file as the placed head's.

The counted kit, run locally on the placed pair, has no case that waits on a per-core
worker. It read one case over its budget, `connect-tunnel` at +317 instructions a request
(+1.55%, the budget 102), in a reading whose three windows were 21,224, 20,819 and 20,527
against base's 20,502; five repeats of that case read 20,501 to 20,511 against base's 20,502
to 20,510. No other row moved by more than 21 instructions, and no allocation row or
idle-memory reading differs. That is a miss as counted, and the placement reading does not
decide it: its request opens no tunnel. A counted miss is decided by a new head within
budget or by the maintainer's recorded decision (CONTRIBUTING.md, Pull requests, item 2,
the sixth kind). The head that has the fix decides it: on `2087b2a394` merged into main
`e3904a6579` the kit, run locally again as the hosted job runs it, passes as counted, with
`connect-tunnel` at 20,436 instructions a request against base's 20,433 (+3, the budget
102), its windows 20,443, 20,431 and 20,436 against base's 20,445, 20,433 and 20,425. No
instruction row rises by more than 13. The largest move is a fall, `closing-drain-own` by
209 (-0.80%), where head's windows were 26,170, 25,868 and 25,812 against base's 26,046,
26,087 and 26,077: one case's reading unsteady again, this time downward. No allocation row
or idle-memory reading differs. The hosted job then read the pull request's head,
`708ce280dd` against main `6afa3f7b54`, and every row is within budget: `connect-tunnel`
at 19,138 against base's 19,129 (+9, the budget 95), its windows 19,150, 19,138 and 19,129
against base's 19,153, 19,127 and 19,129. The largest rise there is `reset-own`, +89 of
22,123 (the budget 110), from windows that overlap (22,219, 22,212 and 22,124 against
22,123, 22,214 and 22,084); no allocation row differs, and idle memory is equal in five
readings and 1,024 bytes up in one, where 16,384 are allowed.

Earlier, on the form that also kept the connection's timers in the worker's queue (`2f4f327d33`
against main `5d34fe2454`, 32 workers on one 64-vCPU VM, three rounds, 8 s runs), the mean
response at 1,024, 4,096 and 16,000 connections took 10.35, 10.43 and 10.85 ms against 11.37,
11.90 and 12.58, at 13.43, 13.67 and 15.62 µs of CPU a request against 12.95, 12.81 and 15.10
(+3.7%, +6.7% and +3.4%); at 64 connections, two a worker, a worker woke 266 times a second
against 189 and CPU a request was 25.4 µs against 23.2 (+9.4%). Idle for 60 s after a burst,
no worker woke on either build. The wakes are the cost: at 4,096 connections a request made
0.104 `timerfd_settime` calls, 0.172 calls to `epoll_wait` and 0.133 context switches on the
server's CPUs, against main's 0, 0.068 and 0.045, and a profile at 16,000 showed no function of
the timer's above 0.4% of the samples.

The trade, against the values: `corten::time` is a second way to wait beside `tokio::time`,
which still works and which a dependency's waits use (Values 5, one way to do each thing), and
it adds a public module, a dependency (`rustix`, on Linux) and a Tokio minimum raised from 1.47
to 1.53 (Values 6, small surface and deliberate dependencies). What it buys is a wait on a
worker that ends when the app asked, rather than about a millisecond late, at the CPU a request
above (Values 1). It changes no rank: applied to the arena's rows, the screen's ratios move
Corten's composite from 6,007.5 to 6,132.9 in the experimental view and from 6,590.4 to
6,728.0 in the default one, rank 8 of 42 and rank 2 of 120 both before and after (estimated,
in the description of
[#3366 Give per-core workers Corten's own time: corten::time, ended in the park hooks](https://github.com/corten-run/corten/pull/3366)).
Values 1 comes before 5 and 6 in the README's order, which is the
case for this Choice. The maintainer decided this Choice's trade three times on 2026-12-18,
each decision relayed rather than posted, and each recorded in the description of
[#3366 Give per-core workers Corten's own time: corten::time, ended in the park hooks](https://github.com/corten-run/corten/pull/3366).

First, the maintainer accepted four recommendations together ("Go with your recommendations on
all four", relayed). One concerns this Choice: "accept the screens' +6.4% CPU a request on
async at 2,000 connections on the passing placement reading, and the Values 5 and 6 trade (a
second way to wait, a dependency, a Tokio minimum of 1.53)". The others are about other pull
requests and an earlier local commit. That decision does not cover the saturated loads. In the
first 8-vCPU screens (above), at 4,000 and 8,000 connections requests a second and CPU a
request have intervals that reach or cross no change (CPU a request at 4,000 has its lower
bound at 0.0%), though the upper bounds of CPU a request (+3.8% and +6.9%) are above the +2%
margin; the first tail screen later read 2.0% fewer requests a second at 4,000 (0.980,
0.971..0.990), a cost the second decision covers. And p99 at 8,000, +18.3% (+15.5..+21.1), is a
clear miss, which the second decision covers. Nor does the first cover the no-wait reading or
the counted figures, which stand on their own.

Second, the tail at 8,000. With its cause read (above), the recommendation put to the
maintainer was to screen one more form, PD with a 1 ms step while busy (PDC, Not chosen below),
to fold it into this pull request if it kept the gain at 2,000 connections and matched main at
4,000 and 8,000, and otherwise to merge this form as it is, with the tail accepted and
recorded here, and to take adaptive timing up in a pull request of its own. The maintainer
replied "Proceed with recommendations" (relayed). PDC missed both marks, so the trade accepted
is the tail as read: p99 +17.2% to +23.1% at 8,000 connections in three screens (1.172, 1.183
and 1.231 of main's), with requests a second and mean response unchanged there (each interval
crossing 1); at 4,000, requests a second 2.0% fewer in one screen (0.980, 0.971..0.990) and
no change shown in the other two (0.988 and 0.984, each interval crossing 1); for +10.9% to
+15.5% requests a second at the arena's 2,000 (1.146, 1.155 and 1.109).

Third, the figures at 16,000 connections, which only the tail screens read: p99 +8.0% on the
first host (1.080, 1.020..1.143, with requests a second and mean unchanged), and on the second
p99 +30.9% (1.309, 1.240..1.382), 8.3% fewer requests a second (0.917, 0.883..0.952) and a mean
10.7% longer (1.107, 1.059..1.157). Asked "#3366: accept the 16,000-connection throughput cost
(-8.3% on one host) and merge? I recommend yes.", the maintainer replied "Yes to both, go with
your recommendations" (relayed). The
guide and the examples wait only with `corten::time`, so an app is shown one way. Its cost
falls on waits, not on apps: a worker that has never waited runs its two hooks at each park
and wake, and each finds its thread's slot for a queue empty. One that has waited keeps, for
as long as it runs, its queue, one `timerfd` (a descriptor) and one backstop task, and reads
its queue's own flag at each park. A wait dropped, polled or reset on another thread than its
worker's takes one lock all the workers share (`AWAY`) on that thread and wakes the worker's
backstop task; the worker then takes that lock once, at the task's run or its next park, to
let go of its own such waits, listing them in one `Vec`. No other worker takes the lock for
it: until `c15e60eeb6` one flag was shared, so while any queue had such a wait every worker with
a queue took the lock and built two `Vec`s at each park. The queue's lists (its heap, its
places and their free list) grow to the most waits it has held at once and never shrink, so a
worker that once held many waits keeps that memory while it runs; its ring of steps and their
bitmap are 16,904 bytes from the queue's start, whatever it holds. Read under the placement
kit with no wait at all (below), the hooks cost +0.18% in cycles a request, within the margin,
and +0.37% in user instructions. Off a
worker Corten's own requests do not touch `corten::time`.

What would retire it: the same precision in Tokio itself, a timer resolution under a millisecond
set on the runtime's builder with a park that waits until the exact deadline. Both are
proposed upstream, neither is merged: a `Builder::timer_resolution` behind `tokio_unstable`, in
[tokio-rs/tokio#8921 rt: unstable option to set the timer resolution](https://github.com/tokio-rs/tokio/issues/8921)
and
[tokio-rs/tokio#8922 rt: add unstable `Builder::timer_resolution`](https://github.com/tokio-rs/tokio/pull/8922),
which on Linux needs mio to wait with `epoll_pwait2` (a timeout in nanoseconds) in place of
`epoll_wait` (whole milliseconds), in
[tokio-rs/mio#2077 epoll: wait with `epoll_pwait2` for a sub-millisecond timeout](https://github.com/tokio-rs/mio/pull/2077).
An option behind `tokio_unstable` does not retire this Choice: building Corten, and every app
on it, with `--cfg tokio_unstable` opts into all of Tokio's unstable surface, which its
semantic versioning does not cover, for one setting. The Choice retires when a released Tokio has the
option stable, with a released mio that waits until the exact deadline, or when Corten
accepts building with `tokio_unstable`, which would need a Choice of its own. Then Corten sets
the resolution on the per-core builder, `corten::time` becomes re-exports of Tokio's, and the
worker's queue, hooks, `timerfd` and rustix's `time` feature are removed
([Choice 100](100-open-files.md) uses the crate too).

Not chosen: Corten's connection timers in the worker's queue too, the form this Choice first
took. Measured beside this one in the same rounds, with the same safe `timerfd`, it gave async at
2,000 connections the same: +15.3% requests a second against main (+14.8..+15.8) at +6.4% CPU a
request, against this form's +14.6% (this form against it: -0.6%, -1.5..+0.4). Where the
connection's timers are the only ones, it cost more: baseline -1.6% (-3.0..-0.1) against main
where this form moved +0.7%, so this form answered 2.3% more (+0.9..+3.8); at 8,000 async
connections -3.2% (-4.7..-1.7) at +5.5% CPU a request where this form moved -0.3% and +2.2%, so
this form answered 3.0% more (+0.8..+5.1); and at 4,000, -2.9% (-5.2..-0.6) against -1.2%. An
earlier screen of that form with libc's calls (`8389cb846d`, the crate's `forbid` relaxed for
it, the same VM and settings) read json at -2.8% (-3.8..-1.7) and +2.9% CPU a request against
main, and the counted kit read four cases of `2f4f327d33` (above) on the default runtime, where
a connection's timers went through `corten::time` around Tokio's, at 177 to 356 more
instructions a request (+0.66% to +0.97%). A connection's timers need no finer time than
Tokio's, and in the queue they cost every request they guard. Also not chosen, each measured against main alternated on one
64-vCPU VM, three rounds: ending due waits only from a task woken by the timer, with no hooks
(`b51137a2f2`): 23.3, 22.3 and 16.3 CPU µs per request in an earlier screen against main's
12.7, 12.7 and 14.5, since each wait not due with another woke its worker twice; the hooks
without the shared step (`f5e05bd0df`): 16.2, 16.0 and 15.9 µs for 10.15, 10.18 and 10.69 ms in
that screen; steps of 0.1 and 0.25 ms (`1c05d535d0`, with `CORTEN_EXP_STEP_US`): +1.5%, +2.5%
and +3.9%, and +0.7%, +1.8% and -0.1% CPU a request against main at 1,024, 4,096 and 16,000
connections, for mean responses of 10.43, 10.67 and 11.05 ms, and 10.39, 10.86 and 11.48,
against the 0.05 ms step's 10.35, 10.43 and 10.85 at +3.7%, +6.7% and +3.4%: the coarser steps
cost less where the workers are busy and answer later there, so neither is better on both; a
busy worker's timer set no sooner than 1 ms ahead (`2f4f327d33`): 13.43, 13.67 and 15.62 µs
against 13.02, 13.56 and 15.69 with no such floor, with p99 12.9 ms against 12.1 at 16,000, so it
was dropped; a dropped or moved wait left in the queue until its deadline (`d2a63038d3`): 13.09,
13.40 and 15.73 µs, and at 64 connections 180 wakes a second and 22.7 µs a request against 266
and 25.4, kept out because a wait left in the queue holds its task's waker and can wake the
worker until its deadline; a 0.25 ms grain with no step (`f86e88d60c`): 15.4, 15.0 and 15.8 µs;
leaving waits on Tokio's timer and setting the worker's `timerfd` for Tokio's next millisecond
as it parks (`2ae036b42f`): 11.00, 11.02 and 12.04 ms against main's 11.39, 11.94 and 12.51, at
+18% CPU per request at 1,024, since the round-up and the bursts stay; Tokio's `event_interval`
at 16 or 4, `max_io_events` at 64 and pinning workers (`278e54401b`, none helped); and changing
Tokio, which is the lasting fix (above) but not one Corten can ship. Also not chosen, after the
tail at saturation (above), each screened beside this form against main in the same rounds on
the 8-vCPU VMs, with no commit or build kept (PA's and PD's patches are kept with the tail's
evidence, below): a worker that has not run out of work
for 1 ms giving its new waits to Tokio's timer (PA): it showed no tail (p99 1.096 of main's
at 8,000, 0.971..1.236), but it lost the gain at 2,000, where 80% of the waits went to
Tokio's timer and requests a second read 1.003 of main's (0.998..1.008); ending the due waits
from the `timerfd`'s readiness waker, in the I/O driver's turn, with the backstop task only for
what that cannot end (PD): it kept the gain at 2,000 (1.152 and 1.102 of main's) and removed
the tail (p99 1.040, 1.021..1.058, at 8,000 and 1.036 at 16,000 in the second screen), but it
ends waits in smaller batches and read 0.952 (0.938..0.966) and 0.947 (0.920..0.976) of main's
requests a second at 4,000, 0.971 of this form's, at 5.9% and 7.1% more CPU a request than
main; and PD with a 1 ms step while the driver ends a worker's waits (PDC), no different from
PD (requests a second within 1.3% of PD's at every load, each interval reaching 1), at 0.956
(0.935..0.977) of main's requests a second at 4,000 and p99 1.035 (1.012..1.059) at 8,000.
Also not chosen, each an arm of the five-arm screen above: every wait in the heap, the form
until `4e0e021c53`, which is main in those rounds and costs each wait the instructions counted
above; the ring without the busy worker's look (`4e0e021c53`), the same as this form from 500
to 8,000 connections (at 8,000, 1.004 of the earlier commit's requests a second, 0.944..1.067,
at a p99 of 1.078, 0.925..1.256), but it keeps main's tail at 16,000, a p99 of 1.151 of the
earlier commit's (1.122..1.180) and 0.999 of main's (0.973..1.026), against this form's 1.014
and 0.880; and this form with the worker's I/O driver ending the due waits in its own turn,
by the timer's readiness waker and an `eventfd` the worker owns, written when the next wait
is due within 1 ms so that the next read of I/O looks at the queue again (FX; it needs
rustix's `event` feature, and is PD's idea carried onto the ring). It read no different from
this form against main (requests a second 1.005, 1.021, 1.031, 1.058 and 1.033 of main's at
500 to 16,000 connections against this form's 1.004, 1.011, 1.038, 1.061 and 1.036, p99
within 0.013 of this form's at each), and against the commit before this Choice it is a
clear miss at 8,000, 0.959 of its requests a second (0.925..0.994) at a p99 of 1.113
(0.996..1.243): a second descriptor, a system call a turn and a feature of the dependency for
nothing the busy worker's look does not give. A timer thread with no
new dependency, holding the waits' deadlines and wakers behind a lock, sleeping with
`std::thread::park_timeout` until the earliest and waking each due wait's task through its
`Waker` from its own thread: the standard library cannot remove the kernel's timer slack
(50 µs by default) from that sleep, and doing so (`prctl(PR_SET_TIMERSLACK)`) needs `unsafe` or
a crate again, and every due wait becomes a wake from another thread, which goes through the
runtime's shared queue and its driver's wakeup. Measured with a stand-alone program on one
current-thread runtime (its source and output kept with this Choice's evidence below), on a
local Linux machine (AMD Ryzen 9 9955HX, the program on two CPUs, 8 s runs, two rounds), against
a `timerfd` the runtime's driver reads, as here: one task waiting 1 ms again and again ended
55.1 µs late at the median against 2.1 to 2.2 µs, at 3.0 context switches a wait against 1.0
and 6.0 µs of CPU a wait against 1.9 to 2.0; with the slack set to 1 ns, 5.0 to 5.1 µs late at
5.6 to 5.7 µs of CPU. With 64 tasks waiting 1 ms, the thread ended them 56.1 to 56.2 µs late at
the median at 0.48 to 0.51 µs of CPU a wait against 3.2 µs and 0.38 to 0.40, and with the
slack removed 3.8 to 4.1 µs late (p99 15.5 to 16.0 against 12.9 to 13.0) at 1.01 to 1.04 µs;
with 64 tasks waiting 10 ms, 55.9 to 56.3 µs late at 1.69 to 1.84 µs a wait, and 5.3 to 5.4 µs
at 2.19 to 2.25 with the slack removed, against 3.0 to 3.1 µs at 0.96 to 1.04. So it is either
about 0.05 ms later than this design or not free of a dependency, and in both forms costs more
CPU a wait. The `nix` crate's safe
`timerfd` was not tried: it calls the kernel through libc, where rustix's `time` feature alone
calls it directly on the targets above.

Read under the placement kit ([Choice 72](072-placement-runs.md)) on `e368f29f9e` against
main `f357a37284`, class `delay-shuffled` (K = 82), on an 8-vCPU cloud VM (Intel Xeon Platinum
8168): the arena's async request (a 10 ms wait) on two per-core workers, base waiting with
`tokio::time::sleep` and head with `corten::time::sleep`, read -1.43% in user plus kernel cycles
a request with its bound at -0.69%, meeting the +2% margin, and the same-run A/A resolved
(bounds +1.99% as recorded and +0.06% with labels swapped). Head's user instructions a request
rose 8.55% and its user cycles 5.23%, and its kernel cycles fell 3.98%. That head started a
worker's queue with the worker; from `4de78e63f0` it starts at the first wait, which a worker
serving that request makes at its first request (reasoned, not read again). The kit's reading
and the screens above differ in sign: -1.43% cycles a request here, +6.4% CPU time a request
in the screens at 2,000 connections. They measure different things: the screens read the
container's whole CPU time at the arena's connection counts, with the load generator on the
same VM, and the kit the server's own cycles at 64 connections. And in the kit's turns head
answered about 9% more requests a turn than base (a median 18,077 against 16,572 in 3 s), as
its waits end sooner, so the two readings divide by different counts. Neither reading explains
the other away, and the screens' misses stand at those loads; the maintainer accepted the one at 2,000
async connections and the tail at 8,000 and 16,000 (above).

The no-wait control, read under the same kit on `4de78e63f0` against main `f357a37284`, class
`ordinary-shuffled` (K = 53), on an 8-vCPU cloud VM of the same model: the kit's `GET
/unstaged`, with no wait, on two per-core workers (the `multiworker` probe), where head's
workers run the two hooks at every park and wake and never start a queue. It read +0.18% in
user plus kernel cycles a request with its bound at +0.72%, meeting the +2% margin, and the
same-run A/A resolved (bounds +0.49% as recorded and +0.35% with labels swapped). Head's user
instructions a request rose 0.37% (bounds +0.21% to +0.53%), the hooks' own work; its user
and kernel cycles moved +0.04% and +0.08%, and a 3 s turn answered a median 652,975 requests
against base's 651,244.

Neither reading was taken again after `f41d4eb9a3`, which wakes a task whose wait another
thread reset, after `c15e60eeb6`, which gives each queue its own flag in place of the shared
one, or after `eec442d6d2`, which reads the current runtime's id once, when a queue starts, and
changes only `is_elapsed` and an interval's next wait, which neither reading's request makes.
None adds work to a park or a wake, nor to a wait made, polled, moved or dropped on the
worker's thread; the backstop task, which runs each time the timer goes off, also compares its
waker with the one it left (taking the shared lock only the first time) and reads its queue's
flag, as a park does. A worker that never waits runs none of it, so the no-wait reading stands
as read; the wait reading is taken to stand (reasoned, not read again).

The 64-vCPU screens' results, round by round, with the scripts that took and read them, are
kept under the tag `evidence/worker-timer` (`worker-timer/`), as
[Choice 77](077-deadline-timer.md) keeps its own. The experiment builds `278e54401b` and
`63690bb507` are tagged `evidence/278e5440` and `evidence/63690bb5`, whose messages give this
Choice the number 85 it had when they were made. The 8-vCPU screens this Choice's arena
figures and the maintainer's acceptance rest on, round by round with their receipts (the VM's
host name and package log scrubbed) and the scripts that took and read them, are kept under
`evidence/worker-timer-screens` (`worker-timer-screens/`). The timer-thread program (`wakes`) and its output, with the placement
plan this form is read under, are kept under the tag `evidence/worker-timer-plans`
(`worker-timer-plans/`), and that plan's run under `evidence/worker-timer-run`
(`worker-timer-plans/worker-timer/run/`). The no-wait control's plan is kept under
`evidence/worker-timer-nowait-plans` (`worker-timer-nowait-plans/`) and its run under
`evidence/worker-timer-nowait-run` (`worker-timer-nowait-plans/worker-timer-nowait/run/`).
The counted kit's run on `27bd3a6280`, its whole output with the answers that differ, is kept
under `evidence/worker-timer-counted` (`worker-timer-counted/`). The two tail screens, their
summaries with every round, the per-path counts and handler resume times (`diag.txt`), the
scripts that took and read them, and the patches PA, PD and the counters added, are kept
under `evidence/worker-timer-tail` (`worker-timer-tail/`), each receipts archive given by its
SHA-256 and not kept; the PA, PD and PDC builds are not kept, nor is PDC's change. The queue
by step's counts, the five-arm screen's summary with every round, the scripts that took and
read them and the FX patch are kept under `evidence/timer-perwait-plans`
(`timer-perwait-plans/`), with the placement plan that form is read under; the screen's
receipts archive is given there by its SHA-256 and not kept, nor are the arms' builds. That
plan's run and the counted kit's run on `7e85717354`, its whole output with the answers that
differ, are kept under `evidence/timer-perwait-run` (`timer-perwait-plans/timer-perwait/run/`
and `timer-perwait-plans/counted/`), and the plan's retry under `evidence/timer-perwait-run-2`
(`timer-perwait-plans/timer-perwait/run-2/`), each run's per-turn records in an archive given
there by its SHA-256 and not kept. The probe built from the placed head beside the one built
with `2087b2a394`'s fix, compared section by section, that fix's test failing without it,
the four changes to the look that the ring's tests each fail, and the counted kit's run on
`2087b2a394` are kept under `evidence/timer-perwait-fix`
(`timer-perwait-plans/timer-perwait/fix/`); the two binaries are not kept. The probe built
again with `9984619089`'s `time.rs`, compared the same way, and that commit's tests are kept
under `evidence/timer-perwait-fix-2` (`timer-perwait-plans/timer-perwait/fix-2/`).

Stands on: measured (the placement reading and the no-wait control, the 8-vCPU screens and the
64-vCPU screens and stock-harness A/B above, closed-loop loopback, not a deploy, and the counted
kit, which runs no per-core worker; the tail at saturation and its cause, the backstop task's
place at the back of a busy worker's run queue, read by path and by handler resume at 8,000
and 16,000 connections, with PA, PD and PDC screened beside it, kept under
`evidence/worker-timer-tail`, where the PA, PD and PDC builds are not kept; the queue by step
and the busy worker's look, counted on a local machine and screened in five arms on one
8-vCPU VM, a closed loop over loopback like the rest, kept under
`evidence/timer-perwait-plans`, and its own placement reading, the plan's predeclared retry
after a first run whose A/A did not resolve, kept under `evidence/timer-perwait-run` and
`evidence/timer-perwait-run-2`, read on `7e85717354`, whose machine code the fix after it,
`2087b2a394`, leaves as it was though not its file, kept under
`evidence/timer-perwait-fix`); platform
(Tokio's millisecond timer, its park hooks and that `park` still polls its driver when
`on_thread_park` left work, from 1.53, the crate's minimum since this Choice; `timerfd` on Linux, Tokio's
`AsyncFd`, registered with `AsyncFd::with_interest`, which Tokio deprecated in 1.53.3 as
unsound for want of I/O safety
([tokio-rs/tokio#8587 io: add `AsyncFd::register` and deprecate `AsyncFd::new`](https://github.com/tokio-rs/tokio/pull/8587)):
its replacements, `register` and `register_with_interest`, are `unsafe`, which
[Rule 11](../design.md#rule-no-unsafe) keeps out of the crate, and are not in 1.53.0, and no safe
constructor is left (read in 1.55.0); the worker's `OwnedFd` is behind
an `Arc` and only read, never replaced, taken back or closed while it is registered, which is
what the `unsafe` replacement asks its caller to promise; rustix 1.1.6's safe `timerfd_create`
and `timerfd_settime`, which keep
[Rule 11](../design.md#rule-no-unsafe)'s `forbid(unsafe_code)` on the crate); value (a wait the app asks for
ends when it asked, Values 1, with one way to wait, Values 5, against the CPU a request above:
within the +2% margin in the placement reading, over it in the arena's screens where an app
waits and the workers have CPU to spare, which an app that waits pays and one that does not wait
does not, Values 1 and 6; the maintainer's three decisions of 2026-12-18 above, the second
accepting the tail at 8,000 connections and the third the costs at 16,000).

Revisit when: a released Tokio has a builder-set timer resolution under a millisecond, stable
and not behind `tokio_unstable`, and parks until the exact deadline
([tokio-rs/tokio#8922 rt: add unstable `Builder::timer_resolution`](https://github.com/tokio-rs/tokio/pull/8922)
with
[tokio-rs/mio#2077 epoll: wait with `epoll_pwait2` for a sub-millisecond timeout](https://github.com/tokio-rs/mio/pull/2077)
released; then this Choice is retired as above); either of those is merged, or changed so that
the option would not serve a per-core worker (read it again then); Corten considers building
with `tokio_unstable`; rustix leaves Corten's tree or stops offering a safe `timerfd`;
Tokio removes `AsyncFd`'s deprecated constructors, or gives an owned descriptor a safe one
(then the worker registers its `timerfd` through that, or this Choice needs another way to have
the driver read it); Tokio's `park` again skips its driver when `on_thread_park` leaves work; a deploy shows
the extra wakes cost more than the waits gain, or a saturated worker's tail (p99 +17% to +23%
at 8,000 connections, and at 16,000 on one host p99 +31%, 8.3% fewer requests a second and a
mean 10.7% longer, above) matters to an app more than the gain where workers have CPU to
spare (from `4e6528ff62` the tail at 8,000 is a p99 of 1.115 of the commit before this
Choice's, 0.931..1.335, in one screen, and at 16,000 1.014, with a mean response of 1.043
and a p90 of 1.018); a
design ends a busy worker's due waits while no wait is being made there, or sooner than a
millisecond's worth at a time, without waiting for the backstop task's turn and without PD's
cost at 4,000 connections or FX's at 8,000 (above; the busy worker's look, from `4e6528ff62`,
ends them only as a wait is queued); a screen shows this form worse against Tokio's timer
than the five-arm screen read it, with an interval that excludes that reading (at 8,000
connections CPU a request above 1.101 of the commit before this Choice's, or requests a
second under 0.962 or a p99 above 1.115; at 16,000 a mean response above 1.043, a p90
above 1.018 or a p99 above 1.014), or shows any rise
against the form it replaces, every wait in the heap, with an interval that excludes no
change (what that screen read against Tokio's timer is this Choice's cost as it stood when
this form merged, above); or Tokio gives the runtime a hook
in its driver's turn
(then the waits end there, as a park hook ends them); or the workers' I/O driver changes
(io_uring) so the `timerfd` is no longer read with the sockets.

Last checked: 2026-12-23, Tokio 1.55.0's `current_thread` park, builder and `AsyncFd`: `park`
still polls its driver once without blocking when `on_thread_park` left work, no option sets
the timer's resolution, and `AsyncFd`'s only safe constructors are still the deprecated ones;
2026-12-19, the queue by step and the busy worker's look, counted and screened
on `4e6528ff62` against main `3fcc18ca9f` and the commit before this Choice, `67df237c33`,
with the ring alone and FX beside it (kept under `evidence/timer-perwait-plans`), and on
`a3097a2899`, whose code is the same, tested: a wait behind the timer's step reading no clock
as it is queued, a wait further off than the ring kept in the heap and filed once it is
near, a step's waits ending in the order they were queued, a wait reset near and far, an
already-due wait behind a timer that has gone off, waits of many lengths as their steps come
round, and a busy worker ending its due waits as a later wait is queued; 2026-12-19, the
placement run of `7e85717354` against main `2f2f139a92`, complete with its A/A not resolved,
and the counted kit's local run on the same pair (kept under `evidence/timer-perwait-run`),
then that plan's predeclared retry, which meets the margin (kept under
`evidence/timer-perwait-run-2`); 2026-12-19, `2087b2a394`, which reads the system's clock
for a worker's deadlines, tested with a worker's clock paused and moved ahead, a test that
panics without it, and with the queue driven by made-up times through both ends of a step,
a late look, the 4,095 and 4,096 step horizon, the step under way, and a wait taken out of
a step and out of the heap, six tests that four one-line changes to the look each fail,
with its probe built beside the placed head's, the same machine code in a file that
differs, and the counted kit's local run on it against main `e3904a6579`, which passes
(kept under `evidence/timer-perwait-fix`); 2026-12-19, the hosted counted run on
`708ce280dd` against main `6afa3f7b54`, every row within budget, and `9984619089`, which
has an interval's start, a reset to now and `is_elapsed` read the worker's clock, tested
with a worker's clock paused and moved an hour ahead, with its probe again the placed
head's machine code (kept under `evidence/timer-perwait-fix-2`), the hosted counted run on
`2567b68281` against main `6249a56f60`, declared measured and every row within budget (the
largest rise `reset-own`, +102 of 22,114, the budget 110), and the counter passes at 4,000
read again from the kept screen, this form the worst of the five arms in both;
2026-12-18,
[tokio-rs/tokio#8921 rt: unstable option to set the timer resolution](https://github.com/tokio-rs/tokio/issues/8921),
[tokio-rs/tokio#8922 rt: add unstable `Builder::timer_resolution`](https://github.com/tokio-rs/tokio/pull/8922)
and
[tokio-rs/mio#2077 epoll: wait with `epoll_pwait2` for a sub-millisecond timeout](https://github.com/tokio-rs/mio/pull/2077)
read, the pull requests at their heads `tokio-rs/tokio@0f9f6fb883` and `tokio-rs/mio@9d07f758f5`
(each open, neither change merged; the option is behind `tokio_unstable`); 2026-12-18, the
tail at 8,000 and 16,000 connections against main `0a7aac15e0`: its cause read by path and by
handler resume on `8f2ad7d65e`'s crate, with PA and PD beside it, and screened again on
`8314ca1ee3`, with PD and PDC beside it, each on an 8-vCPU cloud VM (kept under
`evidence/worker-timer-tail`); 2026-12-18, on
`eec442d6d2`, an interval not ticked again waking no task (off a worker, beside Tokio's), a
wait reset on another thread while its worker is parked ending at its new deadline (with the
backstop task's wake; without it, not within 1 s), a wait under another runtime on a worker's
thread starting no queue, and `is_elapsed` of a wait not polled, tested, each failing without
its change; 2026-12-18, on
`c15e60eeb6`, a wait moved between two workers (only its first worker takes the lock to let go
of it), a wait of `Duration::MAX` on a worker and a deadline's step at the edge of a `u64` of
nanoseconds (rounding up cannot overflow), tested; 2026-12-18, a wait reset, and an interval started again, on another thread than
its worker's while a task there waits on it (each wakes that task at the new deadline; on
`4a7f5a0db5` neither did within 5 s), and a queue that ends on a failed timer set ending its
task, tested on `f41d4eb9a3`; 2026-12-18, the counted kit on `27bd3a6280` against main
`0a7aac15e0` (no case's instructions up more than +0.10%, no allocation or system call count
changed; local, not the hosted job; kept under `evidence/worker-timer-counted`);
2026-12-18, the no-wait placement reading of `4de78e63f0`; 2026-12-18, the queue started at a worker's first wait, the park
hooks' tests and the tests of `reset_immediately`, `reset_after`, `Timeout::get_mut` and an
`IntoFuture` timeout, on `4de78e63f0`; 2026-12-18, `AsyncFd`'s constructors read in Tokio
1.54.2 and on its `master` at `tokio-rs/tokio@c0187b1b03` for a safe one; 2026-12-18, the placement reading of `e368f29f9e`; 2026-12-18, the
timer-thread program's runs, kept at `ddee8708ce`; 2026-12-18, Tokio 1.47.0, 1.50.0,
1.51.1, 1.51.3, 1.51.4, 1.52.3, 1.52.4 and 1.53.0's `current_thread` park read for the driver
skip; 2026-12-18, the 8-vCPU screens of this form, of the connection's timers in the
queue and of `8389cb846d`'s form against main `f357a37284`, rustix 1.1.6 (`Cargo.lock`) read
for its `timerfd` calls and the build's added time measured on `b1d16afbc1`'s crate source;
2026-12-15, Tokio 1.54.1's `current_thread` park and its hooks read for this Choice, and
1.53.0's tests of the worker's queue run; 2026-12-15,
the screen, the light and idle readings and the stock-harness A/B of `2f4f327d33` and the
experiment build `1c05d535d0` against main `5d34fe2454`, with `d2a63038d3` beside them, on a
64-vCPU cloud VM (AMD EPYC 9555P, Linux 7.0), server on 32 CPUs and the load generator on the
other 32; 2026-12-15, the earlier screens (`b51137a2f2`, `f5e05bd0df`, `2ae036b42f`,
`f86e88d60c`, `8fcd7f7292`) on VMs of the same size against main `5c2139ad09`.
