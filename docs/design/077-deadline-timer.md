# <a id="choice-deadline-timer"></a>**A connection keeps one timer for its requests' deadlines.**

[Back to the design index](../design.md#choices)

A request's deadline needs a timer once its handler waits
([design Choice 30](030-deadline-body.md) says what it then answers). Every deadline made
one and dropped it, and in tokio 1.54.1 a timer made and a timer dropped each take the one
lock of the runtime's timer wheel, so on the multi-threaded runtime every thread serving such
requests queued there twice a request. A connection `corten::serve` accepts now keeps one
(`crates/corten/src/deadline.rs`) once two distinct polls of the connection have each
returned pending after a deadline of its made a timer of its own during that poll (the
deadline need not still be waiting when the poll returns). Until then those deadlines make
their own, as before; where the connection's runtime has no clock the connection makes
none, and its later deadlines go on trying to make their own. A deadline that borrows the
connection's timer sets it to its own time (`Sleep::reset`, a compare-and-swap with no lock
while the timer is still set and the new time is not earlier). When that deadline is
dropped, it returns the timer if its own connection is the one being polled and the
thread's place for a timer is still there, without clearing it if it is still set;
otherwise it drops the timer, and later deadlines cannot borrow it. A timer the connection
still holds is dropped with the connection. A
connection only one of whose polls ends so makes none. The connection's task
owns the timer and lends it to the thread only while the connection is polled, under a number
of the connection's own, so a deadline finds it there and gives it back only to the
connection that made it. A deadline that finds none tries to make its own on the runtime it
is polled on, as every deadline did, and drops it, whether the
connection has not made a timer, another deadline is using it, or the request is polled
anywhere else (`app.router()` served another way, a call a layer moved to another task).

What it gave is requests a second where threads queued on that lock, measured on this form
(`bf13f4822` against `main` at `e2d0c464e`; every run, with its scripts, under the tag
`evidence/deadline-timer-4`). One machine of 48 CPUs, a Xeon Platinum 8280, the server on 24
of them and the load on the other 24 (which of them share a core was not recorded), a new
server every run, ten rounds with the builds' order reversed in even rounds and two runs of
the base's build in each, 720 runs, none failed. What would be read was written down before
the first run: a workload's noise is the largest difference between the base's two runs of
one round, and a difference is resolved when its median is beyond that noise with at least
nine rounds of ten on the median's side. A staged route whose handler sleeps 10 ms on
tokio's timer, on tokio's multi-threaded runtime with 24 workers, answered 14.4% more
requests a second at 32,000 connections in 10 s runs (11.4% to 17.0% round by round, 353,056
and 400,814 by the medians, noise 5.2%) and 13.0% more in 40 s runs (10.2% to 15.4%, noise
2.8%), its p50 and p99 12.6% to 13.7% lower; 31.4% more at 8,192 connections (27.6% to
33.8%, noise 4.9%); and 18.5% more with 48 workers on the same 24 CPUs (15.5% to 24.5%,
noise 4.7%). Nothing was resolved where threads do not queue: at 1,024 connections, where
the handler's sleep bounds the load (0.3% fewer, noise 0.5%, though the server's CPU time a
request fell 23.5% there, in every round); with 4 workers on 4 CPUs (0.9% more, noise 4.2%);
with 16 workers on 16 CPUs (6.3% more, every round up, under a noise of 9.4%); and with one
single-threaded runtime a core at 32,000 connections (0.6% fewer, no round up, noise 1.4%).
So on this machine the gain begins somewhere above 4 busy workers and is not shown below 24.
That handler makes and drops a tokio timer of its own, so the deadline's two takings of the
lock were two of its four. Under that contention the server's cycles a request, counted over
its CPUs for the whole run, fell 11.9% (noise 9.8%) and 16.2% (noise 4.0%): time no longer
spent at the lock, not a cheaper request, since on one single-threaded runtime, where the
lock is never waited for, a staged request whose handler sleeps 1 ms costs 134 and 132
instructions fewer of 23,810. Requests that never wait, at 64 and at 1,024 busy connections
beside 48 connections that each wait once a second, resolved nothing in requests a second,
p99 or cycles a request (0.7% and 0.5% more cycles, noise 2.8% and 3.3%). It is a
measurement of time, of one build of each tree on one host, with the placement of the code
not varied; the server's CPU time is recorded by it but was not among the values written
down before it ran.

An earlier session measured the change's earlier forms (`69663386e`, and `4c6cdf4ad` or, in
two of its four passes, a patch one `mut` from it), which made the connection's timer at its
first request to wait and took it from the second, where this form makes it at the second
and takes it from the third; its results are under the tag `evidence/deadline-timer`. On
another machine of the same model and the same division of its CPUs, six passes of three to
five 10 s runs a build (two with each build's runs together, the second in the reverse
order, four alternating the builds run by run), the same route at 32,000 connections
answered 371,061 to 381,443 requests a second on the base (pass medians) and 435,601 to
447,668 with the kept timer, 17.0% to 18.7% more pass by pass, with a p99 of 131 to 135 ms
against 158 to 164; four 40 s runs of each read 368,321 to 374,014 and 439,502 to 447,122.
The run on this form did not reproduce that size: with the earlier form's build
(`4c6cdf4ad`) and its base (`be1192a7b`) built again and run in the same rounds, the earlier
form read 13.0% and 13.2% over its own base (10 s and 40 s runs), and this form 1.0% and
0.3% over the earlier form. The earlier base answered fewer requests here (347,782 and
351,051 by the medians of its 40 s and 10 s runs, this form's base 345,921 and 353,056,
against 368,321 to 381,443 then); the builds differ (the whole tree's lock file, with hyper
1.12.0, here; the crates alone, resolving hyper 1.13.0, then) and so does the machine, and
which of those it is was not isolated. That session also read: with the deadline off, the
route answered 18.8% and 20.5% more, which is all there was to gain there; a staged route
that waits on a pooled connection to a local service instead (4,096 connections) answered
5.7%, 3.6%, 2.8%, 2.5% and 1.6% more in five passes and 0.1% fewer in one, a gain its runs
do not separate from their own spread; routes that do not wait answered within -0.3% and
+1.5% of the base, and one that waits 10 ms with no deadline within -0.6% and +0.8%.

A deadline fired when it did. 200 deadlines of 50 ms on one connection were answered, on
the earlier forms (three runs of each; the logs do not name their build), 0.87 to 0.97 ms
late at the least, 2.03 to 2.07 ms at the median and 2.80 to 3.21 ms at the most on the
base, and 0.87 to 0.94, 2.06 to 2.08 and 2.86 to 3.45 ms with the kept timer, whose third
run was later at the most than any run of the base. On this form, on another machine (so
its figures are not to be read beside those), five rounds of the same test with nothing
else running, the base (`e2d0c464e`, with the test carried to it) and then this form
(`bf13f4822`'s code) in each: 1.48 to 1.55 ms late at the least, 2.65 to 2.70 at the
median and 3.46 to 3.61 at the most on the base, and 1.48 to 1.55, 2.65 to 2.67 and 3.46
to 3.69 with the kept timer, whose most was above the base's in two rounds and below it
in three. The runs do not tell the two apart (tag `evidence/deadline-timer-4`).

What it costs, in instructions a request by callgrind (medians of three counts, two rounds,
`main` at `81e77162a` against this form's code, `ca259c467`; every count, with its commands,
is under the tag `evidence/deadline-timer-2`; the counts of a set timer in cost 1 are of
`main` at `e2d0c464e` against `bf13f4822`, the same code, under the tag
`evidence/deadline-timer-4`), and otherwise:

1. Every connection is polled through a wrapper. For a connection that has made no timer,
   which is every one fewer than two of whose requests have waited, that was 13 instructions
   a poll in the form before this one, whose poll of such a connection differs only in the
   values it compares (not counted again a poll until the fourth merge of `main`, where
   by function it is 17: below). A staged request that does not wait costs
   8 more of 19,980 in both rounds on one single-threaded runtime and 6 and 5 of 20,590 on
   the multi-threaded one; a route with no deadline (`unstaged`) 17 and 18 more of 12,170
   when it does not wait and 37 and 27 of 18,200 when it does. The requests that do not wait
   after a connection's one request that did run the same code as the first of those (the
   connection has made no timer) and counted 1 fewer and 4 more on the multi-threaded
   runtime and 49 and 28 more on the single-threaded one. There a build's counts of one
   request sit on one of two levels about 21 apart (`main` 19,961 or 19,981, the change
   19,988 or 20,010, on this row and the first alike), and which level of one answers which
   of the other is not known, so either row reads 7 or 8 more, 28, or 49 by which levels
   meet: an earlier count of the same binaries gave 7 and 28 on the first row and 7 in both
   rounds on this one. A connection for each request that does not wait was not readable:
   three counts of one build are up to 886 apart, and the two rounds gave 20 fewer and 4
   more on the multi-threaded runtime and 384 more and 720 fewer on the single-threaded one.
   A connection that has made its timer lends it to the thread and takes it back in every
   poll, whatever it is serving: after two requests that waited, a request that does not
   wait costs 33 and 29 more (32 and 53 single-threaded, with the same levels).

   From a connection's third request that waits its timer is set, and a set timer costs
   somewhere else, and not its own connection alone. While any timer waits in a runtime's
   timer wheel, tokio's time driver reads the clock and works out a timeout each time it
   parks, and looks for timers that are due when it wakes: about 190 instructions a park,
   paid by whatever the thread serves next. A connection that never waited, one request a
   park, beside one idle connection that had waited three times, costs 193 and 187 more a
   request of 20,620 (192 and 193 of 19,980 single-threaded), 0.9% and 1.0%, which is what
   the connection whose own timer is set pays, less the lend (223 and 188; 219 and 221);
   beside a connection that waited once, which makes no timer, 11 more and 37 fewer (7 and
   7). A busy thread parks less often than it answers, so the cost thins: in a closed loop
   of connections that had each waited three times, a request costs 216 and 217 more on one
   connection (220 and 220), at one park a request, and 47 and 59 more on 8 (53 and 61), at
   0.13 to 0.15 parks a request; on 64, at 0.02, it read 49 and 51 more (25 and 29), where
   the same loop with no waits before it read 8 fewer and 59 more (7 more and 11 fewer), so
   it is not told from nothing there. It lasts until the time the last deadline to take a
   timer set it for, a deadline's length after the runtime's last request that waited on a
   kept timer (30 s by default): beside an idle connection it was still there after 1.5 s
   under that deadline (210 and 145; 193 and 194) and gone after 3 s under a deadline of
   2 s (0 more and 14 fewer; 7 and 7), and a connection that waited three times and then
   sent 200 requests that do not wait, 20 ms apart under a deadline of 1 s, paid 89 and 84
   more a request over them all (87 and 81), the timer's time coming among them.

   An app that has a timer of its own waiting pays those parks without this change: with a
   task that sleeps in a loop, `main`'s request that does not wait costs 184 and 188 more
   than `main` without it where the sleep is 1 s (177 and 179 single-threaded), 191 and
   159 (187 and 187) at 30 s and 197 and 186 (195 and 196) at an hour, and beside the 30 s
   one this form's request after three waits is 11 and 37 over `main`'s (32 and 32). So
   the cost is new only to a runtime that had no timer waiting between requests.

   In time, on the machine of 48 CPUs above: one connection that never waits, one request
   a park, beside one idle connection that had waited three times within the deadline's
   length, took 4.0% more of the server's CPU time a request on the multi-threaded runtime
   with 24 workers (1.4% to 5.5% round by round, every round up, noise 2.1%; 18.59 to 19.26
   microseconds, about 0.7 more) and 4.3% more on one single-threaded runtime (2.5% to
   5.1%, every round up, noise 2.6%; 18.24 to 19.02), and answered 1.1% and 1.5% fewer
   requests a second, nine rounds of ten down and neither resolved (noise 2.3% and 2.4%).
   With no idle connection the same request read 1.2% more CPU time on both runtimes, not
   resolved, so not all of the 4% is the set timer's. By the rule that measurement wrote
   down for a workload of two conditions, which reads a build's change from no idle
   connection to one against the base's own, the set timer's part is 2.6% on the
   multi-threaded runtime (0.9% to 4.1%, every round up, under a noise of 3.6%, so not
   resolved) and 3.3% on the single-threaded one (2.3% to 4.6%, every round up, noise
   3.1%, resolved). Either reading is three to four times what the instructions give:
   callgrind counts none of the kernel's, and a park with a timeout has the kernel set a
   timer of its own (reasoned, not measured). The CPU time is recorded by that measurement
   but was not among the values written down before it ran. It is the request the change
   costs most. No cycle run has read it; the one this change is gated
   by declares, in the pull request and before its first turn, the workloads it reads.
2. A connection whose only request waits, the default of a proxy that opens a connection for
   each request, makes no timer, and pays for the first deadline telling the connection it
   waited: 171 and 199 instructions more of 35,060, 0.5% and 0.6%, on one single-threaded
   runtime, the client waiting 10 ms after each close (the change's six counts are within
   76 there and `main`'s within 31), and 81 and 124 of 38,400 on the multi-threaded one; an
   earlier count of the same binaries gave 168 and 169, and 110 and 127. No allocation
   more. Among the requests the rule below reads it is the one the change costs most, and
   the cycle run reads it as a touched workload (`close`). On `main` as it was at the
   fourth merge the single-threaded figure read 184 and 190, and the multi-threaded one
   is unread: its recount gave 150 and 546 where the control, the binaries of the figures
   above built again, gave 313 more and 428 fewer, in a session whose counts of one build
   spanned 648 on that row (below). A recount with the machine to itself would read it.
3. Every connection `serve` accepts asks its allocator for 128 bytes more, whether a
   request of its ever waits, and for 240 more, in one block more, from its second request
   that waits until it closes. Those are bytes asked for and not yet freed, as DHAT counts
   them, on the benchmark app built with `--cfg tokio_unstable`; they are not a reading of
   the memory a process holds (DHAT's bytes live with 600 idle connections less 100, over
   500, `main` at
   `e2d0c464e` against `bf13f4822`: 20,158 a connection on `main` in every state, 20,286
   here after a request that does not wait or one that does, and 20,398 after two or three
   that wait; tokio 1.54.1, x86-64 Linux; under the tag `evidence/deadline-timer-4`). The
   second step is the kept timer, a boxed `Sleep` of 112 bytes. The first is the wrapper's
   two words taking the connection's task over a step of its allocation, which tokio
   aligns to 128 bytes on x86-64 (read in tokio 1.54.1; reasoned, since no count separates
   it). That is 128 MB for a million idle connections and 240 MB for a million that have
   each waited twice, of bytes asked for. The request-cost kit's reading of resident
   memory, of its probe built as an app builds by default and run with jemalloc preloaded,
   does not show the 128: 5,000 connections that had each answered one request held
   8,473, 8,472 and 8,471 bytes each on `main` at `d15d3ac3a` and 8,471 in each of three
   runs on the merge `ffc686e39` (after three of a browser's requests 12,563, 12,563 and
   12,562 against 12,562, 12,562 and 12,534; under the tag `evidence/deadline-timer-8`),
   and the hosted job read a median of 8,430 for both builds in each of its two runs
   named below. So the 128 is not shown for a default build, where a connection may hold
   less than that more, or nothing more; why was not looked for. No reading of the kit is
   of a connection that has waited, so the 240 has none.
4. A kept timer that is set, and that no deadline takes before its time is up, wakes the
   connection's task once, for nothing: after the connection's third request that waited, or
   a later one. A test on tokio's paused clock counts that wake under a deadline of 30 s:
   none at 29.998 s, one at 30.002 s and no other in the 90 s after. And a timer
   moved later stays where it was in the wheel until the driver reaches that time and puts
   it where it now belongs, about once a connection for each deadline's length of time:
   work moved to the timer driver, under its lock, not removed. Where requests that wait
   are many to a deadline's length that is lost in what they save, and where they are few
   it is not: one connection whose requests each wait 1 ms, 150 ms apart, costs 118 and 19
   fewer instructions a request than `main` under the default deadline (multi-threaded and
   single-threaded, one round), and under a deadline of 1 s, the driver waking 0.19 times a
   request more, 83 and 62 more than `main` (171 and 155 single-threaded). In the runs of
   requests a second, the 40 s ones outlast the 30 s deadline, so each of their 32,000
   timers was moved by the driver once; they read 13.0% more where the 10 s runs read
   14.4%, each inside the other's range.
5. The timer keeps the waker of whatever polled it last until it fires or is polled again. That
   is the connection's task, except where a handler polls its request another way (it blocks
   on a runtime of its own, or a layer polls through a `FuturesUnordered`): then that waker,
   and what it holds (an inner runtime's handle, after that runtime is dropped), stays for up
   to the deadline, an hour under an area's long one.
6. A handler can serve a request on a runtime of its own inside a connection's poll
   (`block_in_place` and `block_on`, which a test here treats as supported). If the inner
   deadline borrows the connection's timer, it waits on the outer runtime's timer: the
   borrowed timer is set to the deadline instant the inner runtime would use, and the outer
   driver runs it, so the clocks must agree for it to follow the inner runtime's deadline.
   Once that driver has shut down, a poll of the timer that reaches tokio's check of its
   driver panics inside the handler's catch, and the inner request is answered 500. If the
   deadline instead made a timer on its
   own runtime, the outer runtime's shutdown does not stop that timer; if the deadline
   fires, the request is answered as any whose deadline fires
   ([design Choice 30](030-deadline-body.md)). The test waits for the borrow and the
   timer's first pending poll before shutting the outer runtime down. Whether the current
   runtime is the timer's is not checked: the way to a runtime's identity is
   `Handle::current()`, which
   clones the runtime's `Arc`, two atomic operations on a count every thread shares. Making
   a timer and registering it cloned it twice, and `Sleep::reset` clones it once itself
   (read in tokio 1.54.1), so a deadline on the kept timer does that pair once where it did
   it twice, and the check would make it twice again: no better than before on that count,
   for a case no app is known to have. And `Handle::id`, behind `tokio_unstable` before
   tokio 1.49 (the crate's minimum was 1.44 when this was written, then 1.47, and is 1.53 since
   [Choice 88](088-worker-timer.md)), is a handle's method, so it is reached through that clone.
7. A test on tokio's paused clock that leaves a served connection open sees the clock move to
   the kept timer's time when nothing else is due, once three requests of the connection
   have waited: after three requests of 40 ms under a 300 ms deadline the clock stood at
   120 ms on the base while the connection sat idle and went to 380 ms with the kept timer;
   after one such request it stays at 40 ms and after two at 80 ms, the timer made and not
   set (the guide says what a test does about it).
8. On a runtime with no clock a handler that waits is answered 500, as before (making its
   deadline's timer panics inside the handler's catch), and the connection goes on serving:
   a deadline tells the connection it has waited only after it has made its own timer, and
   the connection makes its timer inside a catch of its own, for a handler that made its
   timer on a runtime it had entered.

The branch then merged `main` at `df9242b56`, which had changed `answer.rs` and `route.rs`
on every request's path, and the rows the cycle plan's expectations rest on were counted
again, that commit against the merge, `2a653b1d0`, in one session with the pair above as a
control (round 1 and round 2; under the tag `evidence/deadline-timer-3`). A staged request
that does not wait costs 7 and 2 more on the multi-threaded runtime and 5 and 28 on the
single-threaded one; the kept-alive request that waits 131 and 139 fewer, and 125 and 128;
a connection for each request whose handler waits 152 and 137 more, and 185 and 155 with
the wait after each close; a request that does not wait after three that did 215 and 216
more, and 220 and 219. The control read 2 and 4, and 48 and 27; 134 and 129 fewer, and 136
and 132; 144 and 96, and 181 and 175; 213 and 209, and 220 and 221. `main` itself counts
within 22 of what it did at the earlier base on each of these rows, so the costs above
stand on this base as counted. The branch merged `main` once more, at `e2d0c464e`, for
the rules its cycle run is read by (the merge is `185e1a1b1`): that commit changes nothing
under `crates/`, no manifest and no lock file since `df9242b56`, and the two merges hold
the same `crates/`, so those counts are of the code as it then was. The counts of a set
timer in cost 1 and the runs of requests a second were then taken on that base and this
form's commit `bf13f4822`, and read the same rows again: the staged request that does not
wait 5 and 3 more (7 and 9 single-threaded), the kept-alive request that waits 117 and 119
fewer (134 and 132), a connection for each request whose handler waits 131 and 105 more
(152 and 149 with the wait after each close), a request that does not wait after three
that did 223 and 188 more (219 and 221). The branch merged `main` a third time, at
`26ab0e37f`: that commit too changes nothing under `crates/`, no manifest and no lock file
since `e2d0c464e`. Since `bf13f4822` the crate has changed in one comment of
`deadline.rs`, which takes the lines it took, and in its tests.

The fourth merge of `main`, at `d15d3ac3a` (the merge is `ffc686e39`), was not like those:
`main` had changed 42 files under `crates/`, every request's path among them, and the
function the wrapper sits in, where the connection's wait for shutdown is no longer an arm
of a `select!` beside the connection but is polled after it, and only when a waker of its
own has fired. So what rested on the task as it was was taken again, `d15d3ac3a` against
`ffc686e39`, with the pair before the merge (`26ab0e37f` and `f8934bc99`) built again
beside them as a control; every count, with its scripts, is under the tag
`evidence/deadline-timer-8`.

1. An idle connection's bytes (cost 3) did not move. `main` holds 20,198 a connection in
   every state, 40 bytes and one block more than it did, and the merge 20,326 after a
   request that does not wait or one that does and 20,438 after two or three that wait:
   128 and 240 more, as before. The control read 20,158, 20,286 and 20,398 again.
2. A poll (cost 1) was counted by function, which it had not been since the form before
   this one. The staged request that does not wait polls its connection once, and the
   function that polls it counts 386 instructions a request with the wrapper against 369
   without it: 17 a poll, in both pairs and on both runtimes, not the 13 of the earlier
   form. In all four builds that poll is a function of its own that the task calls; with
   the wrapper, hyper's poll is compiled into the wrapper's and has no copy of its own.
   On that row the request as a whole reads less than 17 more (3.7 in the profile's one
   single-threaded count of the merged pair) because the deadline's own code counts 14
   fewer where no deadline waits: 31 fewer in the function that runs the handler, 17 more
   where its futures are dropped.
3. The rows were counted again by the session that counted them after `df9242b56`
   (round 1 and round 2; multi-threaded, then single-threaded). A staged request that
   does not wait: 4 and 55 fewer, then 4 and 8 more. The kept-alive request that waits:
   182 and 110 fewer, then 75 and 145 fewer. A connection for each request whose handler
   waits: 150 and 546 more, then 184 and 190 more with the wait after each close. A
   request that does not wait after three that did: 200 and 257 more, then 175 and 216
   more. The control read 28 more and 58 fewer, then 34 and 1 more; 134 and 145 fewer,
   then 155 and 208 fewer; 313 more and 428 fewer, then 164 and 147 more; 221 and 229
   more, then 214 and 212 more. This session read worse than those before it: the machine
   ran other work beside it, and three counts of one build were up to 125 apart on the
   kept-alive rows, on levels about 50 apart, and up to 648 apart on a connection for
   each request. It shows no row that moved, and what carries that is those spans: on
   every row but one, in both rounds, the merged pair's figure is no farther from the
   control's than three counts of one build were apart at the widest on that row (71,
   106, 648 and 97 on the four rows above on the multi-threaded runtime, where the pair
   is 32 and 3, 48 and 35, 163 and 974, and 21 and 28 from the control; 92, 85, 112 and
   63 on the single-threaded one, where it is 30 and 7, 80 and 63, 20 and 43, and 39 and
   4). The one is a connection for each request on the multi-threaded runtime in round
   2, 974 against 648, and the control's own two rounds, of the same two binaries, are
   741 apart there: the session does not read that row, so cost 2's figure for the
   multi-threaded runtime is unread on this base. The control does not carry the
   conclusion. It is 23 and 61, 17 and 26, 182 and 533, and 2 and 41 from what the same
   code counted before (5 and 3 more; 117 and 119 fewer; 131 and 105 more; 223 and 188
   more, multi-threaded), and the merged pair is farther from it than that in both
   rounds on the kept-alive request that waits and in round 2 on a connection for each
   request, as it is in round 1 on the other two rows. The session could not show a row
   that moved by less than about 100 on the kept-alive rows. Of the rows it reads, the
   nearest to a move is the kept-alive request that waits on the single-threaded
   runtime, whose gain read 80 and 63 less than the control's, under the 85 its counts
   spanned.
   `main` itself counts about 700 fewer than at the
   earlier base on the staged request that does not wait (673 to 731) and 937 to 999
   fewer on the one that waits.
4. Two other counts read the change on this base to an instruction, and neither is of
   the benchmark app, so they are not the rows above. `main`'s own kit,
   [`bench/request-cost`](../../bench/request-cost/README.md) (its probe, jemalloc
   preloaded, three counts of a case within 2 of each other), counted the merge over
   `d15d3ac3a` at 22 more on `get` (of 18,335, 0.12%), 30 on `unstaged` (of 12,528,
   0.24%), 31 on `pipeline` (of 10,569, 0.29%) and 21 on `text` (of 17,181, 0.12%), and
   at 16 requests at a time 5 fewer, 3 more, 2 more and 5 fewer; each is within 2 of what
   it counted `f8934bc99` over `26ab0e37f`. The pull request's hosted job (the
   `Request Cost` workflow, whose log holds each count) read 23, 30, 29 and 19, then 5
   fewer, 3 more, 3 more and 8 fewer, for `ffc686e39` over `d15d3ac3a` (run
   45880658451), and 21, 30, 29 and 21, then 5 fewer, 2 more, 2 more and 9 fewer, for
   `cce69b778` over `49e9a3a1f` (run 45901199943); the run of a later head is in the
   pull request's description, not here.

   The kit's sizes are not the rows' for the same kind of request, and no count here
   says why. A staged request that does not wait is 4 and 8 more on the benchmark app's
   single-threaded row (3.7 in its profile) and 22 on the kit's `get`; a route with no
   deadline that does not wait is 17 and 18 more in cost 1 (this session's recount of
   that row, 74 fewer and 18 more beside a control of 69 and 11 more, does not read it)
   and 30 on the kit's `unstaged`. The kit's two figures for a case, one request at a
   time and 16, solve to 28 to 31 instructions for each batch of requests the connection
   reads, and to 7 fewer for each staged request (`get`, `text`) and 0 to 1 more for
   each that is not (`unstaged`, `pipeline`), where the benchmark app's profile gives 17
   a poll and 14 fewer a staged request. So either the probe's connection is polled more
   than once for a request written alone, or a poll through the wrapper costs more in a
   build without `tokio_unstable`, or the two apps differ some other way; nothing kept
   says which. A count by function on the kit's probe, with the calls of the wrapper's
   poll a request, as item 2 took it on the benchmark app, would settle it. The larger
   figures are the kit's, and they are the ones held to the line below. And the harness
   [design Choice 60](060-connection-info.md)'s Last checked describes, a typed route's
   plain request through `corten::serve` on one single-threaded runtime, built again and
   counted in two sessions of three rounds: `d15d3ac3a` 16,972.596 and 16,974.877
   instructions and the merge 16,998.608 and 16,997.529, 26.0 and 22.7 more, and with
   jemalloc preloaded 15,412.503 and 15,414.189 against 15,434.935 and 15,435.759, 22.4
   and 21.6 more, 0.13% to 0.15%. That Choice holds a change to the connection task, which
   this is, to +0.5% of its base on the kit's `get`, `unstaged`, `pipeline` and `text`,
   one request at a time or 16: the most here is 0.29%, on `pipeline`, so this change
   does not reopen it. (Until 2026-11-26 its line was a fixed count, about 17,557 on that
   harness at `9060dfb2a`, which read 17,554.920 and 17,554.916 in the same sessions;
   the merge is about 560 under it.)
5. The review of that merge found that no test would fail if a kept timer's wake were
   lost once shutdown has begun: in the one test where shutdown begins while a request
   waits on a kept timer, the task's own wait for the time its connection is held to
   polls the connection within milliseconds of the deadline. A test whose connection is
   held half a deadline past the request's own time was added (`d79cbad1a`): with that
   wake lost it fails and the earlier one passes. It also asserts, by the count the
   crate's tests keep of deadlines that took a connection's timer, that the request's
   deadline has that timer when shutdown begins, so it cannot pass on a timer of the
   request's own.

The branch merged `main` a fifth time, at `49e9a3a1f` (the merge is `c8f710609`), for
that Choice's line as restated: since `d15d3ac3a` that commit changes, under `crates/`,
the `corten` command alone, no manifest and no lock file. And a sixth, at `cbca34579`
(the merge is `0aada69c3`): since `49e9a3a1f` that commit changes, under `crates/`, how
the crate reads the authority a request names (`security.rs`, the lines of `app.rs`,
`kept.rs`, `page.rs` and `upgrade.rs` that call it, and tests), no manifest and no lock
file, and not the function the wrapper sits in, which serves a connection; nothing under
a tag was counted again for it. Since the fourth merge the crate has changed, of this
change's own, in that test and in one comment of `deadline.rs`.

Not chosen: leaving each deadline its own timer (the numbers above are against it). A pool
of timers a thread keeps, lent to whichever request waits (as fast: 17.4% to 18.5% more
requests a second in the same passes, and 20,599 instructions for the staged request that
does not wait where the kept timer's first form took 20,655 and the base 20,607; but a timer
must go back to a thread of the runtime it was made on, which needs `Handle::id`, unstable
before tokio 1.49 with the crate at 1.47 then; at the crate's minimum since
[Choice 88](088-worker-timer.md), 1.53, it is stable, so that reason is gone and the pool's
other cost decides it alone: up to 4,096 timers a thread outlive their connections). A clock
the watch thread sweeps instead of tokio's timer (19.6% and 20.7% more,
the most of any, since no deadline touches the wheel at all; but a deadline then fires up to
two of the clock's ticks late, a second each at the default header timeout, tokio's paused
test clock no longer moves it, and a request polled outside a connection still needs tokio's
timer, so there would be two mechanisms). Turning on tokio's timer for each worker
(`enable_alt_timer`): behind `tokio_unstable` in 1.54.1, and the runtime is the app's to
build, not `serve`'s.

Not chosen among the forms of the kept timer, each counted on the same rows against `main`
at `81e77162a` (round 1 and round 2; the rows, commands and logs of all three are under the
tag `evidence/deadline-timer-2`):

1. A, the connection's timer made at its first request to wait (`098f56243`, this change as
   first proposed). A connection's second waiting request already takes the timer, but a
   connection whose only request waits makes a timer no later request uses: that request
   cost 458 and 444 instructions more than `main` on one single-threaded runtime (402 and
   393 on the multi-threaded one) and one allocation more, where B as it was counted beside
   A (A with the second stage and nothing else) cost 171 and 148 (114 and 113) and none; B
   as it is, with the second review's findings, is cost 2's 171 and 199 (81 and 124). The
   kept-alive request that waits gained the same:
   136 and 129 fewer for A, 134 and 121 for B. An earlier rule kept A unless B brought that
   request under 100 over `main`; the second review asked why, with the request at +1.3%
   in instructions against a margin of +1% in cycles, and the rule below replaced it.
2. C, a slot for the timer in the connection's `Watch`, behind a mutex (`05c9bf95f`, built
   and counted): no wrapper round the connection, no connection numbers and no states, and a
   deadline gives the timer back from any thread or task. But it lends the watch to the
   thread on every poll of every watched request, 23 to 28 instructions on a staged request
   that does not wait. Its timer is set from the first wait and stays in the wheel, so the
   connection for each request whose handler waits cost 505 and 500 more than `main`
   (single-threaded; 515 and 466 multi-threaded with the same 10 ms after each close), and
   the requests that do not wait after a connection's one request that did cost 214 more
   (217 and 202 multi-threaded), which B costs only after a connection's third. The
   kept-alive request that waits gained 72 and 74 (multi-threaded), where A and B gained 121
   to 136. And a deadline polled while a layer holds another runtime's `EnterGuard` makes
   C's kept timer on that runtime: it fires on time while that runtime lives, and once that
   runtime has shut down every later request of the connection that waits panics in the
   timer's poll and is answered 500, for the life of the connection (measured by a test
   there). A and B make the timer in the connection's own poll and do not have that.
3. Two variants of C's keep policy, counted one round each and not committed. In d the
   first deadline to wait uses its own timer and leaves the connection one not set, as A
   does: the later requests that do not wait came to 20 and 29 over `main` (multi-threaded
   and single-threaded), and the connection for each request stayed about 390 and 450 over.
   In t the first wait leaves a mark and the second makes the timer, as B does: the
   connection for each request came to about 130 and 160 over; it was not a declared
   candidate, and being C otherwise it keeps C's lend on every poll.
4. Forms of B that end cost 1's parks sooner, by taking a set timer out of the wheel or
   setting it nearer, each built from `bf13f4822` and counted on the same rows against
   `main` at `e2d0c464e` (under the tag `evidence/deadline-timer-4`). A timer taken out
   after one or eight polls of its connection that did not use it, or after one or eight
   requests of its that did not wait, does nothing for another connection beside an idle
   one whose timer is set, since an idle connection is not polled (an idle connection of
   Corten's own HTTP/1.1 is now polled once more, at the mark 6 to 7 seconds into its wait
   when it frees its buffers, [Choice 78](078-own-http1.md); that one poll, long after
   these readings' waits, does not reopen this Choice): that request stayed 168
   to 225 over `main`. On the connection's own request after three waits they read 36 to
   91 over `main` where B reads 188 to 223, and they pay for it where requests that wait
   and requests that do not alternate (up to 329 over `main`, B 27 to 50), and most lose
   the kept-alive request's gain (5 more to 27 fewer, B 117 to 134 fewer; the two written
   to leave a poll's cost as it was keep 78 to 97 of it). A timer set no later than 1 s
   ahead, and set again each second
   while its deadline waits, ends the parks a second after the last wait, and costs a
   request that is followed by 1.2 s of quiet 4,447 instructions more than `main` and one
   that waits 2.5 s 12,238 more (multi-threaded, one round). A timer set that near once,
   then to its deadline's own time, and taken out when it is given back, costs those 4,422
   and 6,172 more. A timer moved to a far time when it is given back stays in the wheel,
   and the parks with it (225 to 245 over `main` after three waits).

The rule that chose was written when A's and B's counts were known on every row but the
requests after a connection's one that waited, and before C was built. A form is out if a
test that goes through `serve` fails on it, if it needs `unsafe`, or if it raises the
crate's minimum tokio; it must be within 100 instructions of the best on the kept-alive
request that waits, multi-threaded (all three are); and of those the form is taken whose
worst other row is least over `main`, forms within 50 of each other being tied.
The worst row of each is the connection for each request whose handler waits: B 171, A 458,
C 505 (single-threaded with the wait after each close, round 1; 114, 402 and 515
multi-threaded, the same order), so B, by more than 50. The connection for each request
that does not wait could not be read for any form (cost 1) and decided nothing. The rule's
first point is read with each form's tests asserting that form's own rule for when the
timer is made: as A wrote them, ten tests fail on B, three of them through `serve` and the
same three that fail on variant t, because they assert that a connection's first wait makes
its timer; rewritten for the second wait, all pass.

Stands on: platform (tokio 1.55.1, the version in `Cargo.lock`: the timer wheel of a runtime
has one lock, which `Sleep`'s first registration and its drop take, and `Sleep::reset` to a
time not earlier than a timer still set is a compare-and-swap that takes none, the timer
driver moving the entry when it reaches the old time; while the wheel holds any timer the
driver reads the clock at each park and parks with a timeout, and with none it does
neither, and no public call takes a set timer out of the wheel short of dropping it; at
tokio 1.47.0, the least the crate allowed from when its own connection's close read took
`socket2` 0.6 ([Choice 78](078-own-http1.md),
[A client that closes its side](078-own-http1.md#own-http1-half-close)) until
[Choice 88](088-worker-timer.md) raised it to 1.53, the wheel has the same one lock and `reset` the same
compare-and-swap, so the gain measured here is 1.54.1's and not measured at 1.47; at 1.53.0,
the least since, the same again: 1.53.0 keeps a `Sleep`'s timer as an `Option` in the `Sleep`,
made and registered at its first poll or `reset`
([tokio-rs/tokio#8132 time: move lazy-registration state into Sleep](https://github.com/tokio-rs/tokio/pull/8132)),
and that registration and the drop each take the wheel's one lock, a poll of a timer not yet
due takes none, and `reset` to a time not earlier is the same compare-and-swap with one clone
of the runtime's handle, as in 1.54.1, which differs there only in converting the deadline to
a tick in `Sleep`; 1.53.0's two other changes to a poll that finds its timer not yet due
([tokio-rs/tokio#8124 time: consolidate mutex locks on spurious poll](https://github.com/tokio-rs/tokio/pull/8124),
[tokio-rs/tokio#8107 time: defer waker clone on spurious poll](https://github.com/tokio-rs/tokio/pull/8107))
are in the timer for each worker (`time_alt`, behind `tokio_unstable`) alone; at 1.44.0,
the least before that, `reset` is the same but the wheel is in shards, each with its own
lock under a shared read lock, where threads queue less); bet (connections that serve handlers that wait mostly serve more than two such
requests, so the timer a connection makes is used; a runtime that serves requests that
wait, on any of its connections, mostly either has a timer waiting already (a handler's own
sleep or timeout, an interval of the app's), so that cost 1's parks are not new to it, or
has threads busy enough that one park serves many requests; the runtime that has no timer
of its own, serves a request that waits now and then on a connection that has waited
before, and otherwise parks once a request pays the whole of cost 1 on every request of
every connection for a deadline's length after each such wait, 1% in instructions and 4%
in the server's CPU time as measured, and the bet is that it is rare enough, and that cost
small enough beside the gain where threads queue, to be worth it; no app has been measured
for which of these it is, and no cycle run has read that request yet; a proxy that opens a
connection for each request pays cost 2 instead, and an app whose requests arrive that way
has not been measured in cycles yet; and the one wake of an idle connection and its 128 or
240 bytes are cheap beside what a connection already costs); measured (requests a second
and p99, the base `be1192a7b` against
the change's first form, `69663386e`, in two passes and its form at `4c6cdf4ad` in four, two
of those on a patch one `mut` from it, one machine of 48 CPUs, a Xeon Platinum 8280 whose
topology was not recorded, Linux 7.0, tokio 1.54.1 and hyper 1.13.0 as each image
resolved them, the benchmark app having no lock file of its own; the deadline's lateness
on those forms and the timer's size; every such run's result and scripts under the tag
`evidence/deadline-timer`; instructions and allocations a request, `main` at `81e77162a`
against `ca259c467`, A at `098f56243` and C at `05c9bf95f`, callgrind 3.24, tokio 1.54.1
and hyper 1.12.0, A and B in one session and C with its own count of A in another; the
paused clock and the shut-down runtime on this form; those under the tag
`evidence/deadline-timer-2`; seven of those rows again on `main` at `df9242b56` against the
merge, `2a653b1d0`, with the earlier pair built again as a control, under the tag
`evidence/deadline-timer-3`; on this form, `main` at `e2d0c464e` against `bf13f4822`:
requests a second, latency, the server's CPU time and its cycles a request, with
`be1192a7b` and `4c6cdf4ad` built again beside them, on another machine of 48 CPUs of the
same model, Linux 7.0, tokio 1.54.1 and hyper 1.12.0 by the tree's lock file; the
instructions of a set timer, of a timer of the app's own on `main` and of the forms not
chosen, callgrind 3.24; an idle connection's bytes, DHAT 3.24; the deadline's lateness;
those under the tag `evidence/deadline-timer-4`; after the fourth merge, `main` at
`d15d3ac3a` against the merge `ffc686e39`, with `26ab0e37f` and `f8934bc99` built again
as the control: the rows, an idle connection's bytes and a poll by function, callgrind
and DHAT 3.24, tokio 1.54.1 and hyper 1.12.0; the request-cost kit's counts of the same
four; and a plain request on the harness of
[design Choice 60](060-connection-info.md) on `9060dfb2a`, `d15d3ac3a` and `ffc686e39`,
with glibc's allocator and with jemalloc preloaded; those under the tag
`evidence/deadline-timer-8`; every binary of the benchmark app
measured under any of the tags, which is every count of its rows, of an idle connection's
bytes and of a poll by function, and every run of requests a second, was built with
`--cfg tokio_unstable`, which compiles tokio's timer with the branches of its second
flavour, so none is the build an app makes by default, and the lateness, the timer's
size, the kit's probe with its counts and its readings of resident memory, that harness
and the crate's tests, built by `cargo test`, are without it; the hosted job's counts,
of the same kit, are in the logs of the runs the Choice names and under no tag); platform
(hyper 1.12.0's HTTP/1
server polls one request's future at a time, inside the connection's own poll, and reads no
later request's head while it answers; the code does not need that to be right, since a
deadline that finds the timer taken makes its own, only to be worth having); reasoned (the
connection makes its timer in its own poll, so the timer is of the runtime that polls the
connection whatever a handler had entered; a timer goes back only under its connection's
number and only while that connection is being polled, so no thread holds one between polls
and no connection gets another's; what a poll changed on the thread is put back when the
poll ends, also by a panic, so a connection polled inside another's poll leaves the outer
one's timer in place; a deadline that takes the timer sets and polls it in the same call, so
its waker is registered before the timer can fire; and every path that is not the common one
is what every deadline did before); value (Fast, and proven fast: handlers that wait no
longer queue on one lock, measured on this form where they queued and not shown where they
do not; Verified, not assumed: the costs above are counted, the cost of a set timer in the
server's time too, and what no cycle run has read is said where it stands, README Values).

Revisit when: tokio's timer for each worker (`enable_alt_timer`) is stable and the default,
or tokio's wheel otherwise stops taking one lock for a timer made and dropped, which leaves
this module nothing to save and it is deleted; `Sleep::reset` to a later time takes a lock;
Corten serves HTTP/2 itself, where a connection answers many requests at once and one timer
a connection serves one of them; a cycle run finds a workload its plan declared for this
change over that workload's margin (a connection for each request whose handler waits,
which leaves no cheaper form known here; a request that does not wait while a timer is
set, for which the forms that take the timer out of the wheel were counted and not
chosen), which reopens this Choice; an app is found that pays cost 1's parks on most of its
requests, a runtime with no timer of its own whose connections wait now and then; an app
is found whose handlers serve requests on a runtime of their own under a server it shuts
down first, which asks for the check cost 6 leaves out; a second build or host does not
show the gain measured on this form, or shows the larger one the earlier forms read; or a
run at tokio 1.53 (the least the crate allows since [Choice 88](088-worker-timer.md); 1.47
when this was written), or built without `tokio_unstable`, shows no gain where apps run.

Last checked: 2026-12-30, Tokio 1.55.1's `runtime/time` and `time/sleep.rs` against 1.55.0's: no
line differs;
2026-12-23, Tokio 1.55.0's `runtime/time` and `time/sleep.rs` against 1.54.2's:
a timer's registration and its drop still take the wheel's one lock, and `Sleep::reset` to a
later time is still the compare-and-swap that takes none. The driver now wakes a parked thread
for an earlier timer after it lets go of that lock, and on a `current_thread` runtime only when
the thread is parked. It parks for the exact time left to the wheel's next millisecond, not for
whole milliseconds, but mio 1.2.6 rounds that up to whole milliseconds for epoll, so a park on
Linux ends when it did. The per-worker timer still needs `tokio_unstable`;
2026-12-16, `deadline.rs` at `bc8818d14f` against Tokio 1.54.2:
`runtime/time` and `time/sleep.rs` are unchanged from 1.54.1, including the wheel
lock and the compare-and-swap for a later deadline. The per-worker timer still
needs `tokio_unstable`. The waker replaced differently is a task's join waker,
not the timer's;
2026-11-24, requests a second, p99 and lateness on `be1192a7b`, `69663386e` and
`4c6cdf4ad`, the thread pool's instructions on `be1192a7b` and on `69663386e` with the
pool's module over it, and the timer's size on `6c94d5324`, results under the tag
`evidence/deadline-timer`; 2026-11-24, instructions and allocations a request on
`81e77162a`, `098f56243`, `05c9bf95f` and `ca259c467`, and the paused clock and the tests
against broken rules on `ca259c467`, results under the tag `evidence/deadline-timer-2`;
2026-11-24, instructions and allocations a request on `df9242b56` and `2a653b1d0`, with
`81e77162a` and `ca259c467` as the control, and the tests against broken rules on
`2a653b1d0`, results under the tag `evidence/deadline-timer-3`; 2026-11-24, `crates/`,
`Cargo.toml` and `Cargo.lock` read as the same git objects in `185e1a1b1` and `2a653b1d0`,
and in `e2d0c464e` and `df9242b56`;
2026-11-24, tokio 1.54.1 (`Cargo.lock`) and tokio 1.44.0 read for the wheel's locks and
`Sleep::reset`, and hyper 1.12.0 (`Cargo.lock`) for one request at a time; 2026-11-25,
requests a second, latency, CPU time and cycles a request on `e2d0c464e` and `bf13f4822`,
with `be1192a7b` and `4c6cdf4ad` beside them, the instructions of a set timer, an idle
connection's bytes and the lateness on `e2d0c464e` and `bf13f4822`, and tokio 1.54.1 read
for what its time driver does at a park and for a task's alignment, results under the tag
`evidence/deadline-timer-4`; 2026-11-25, `crates/`, `Cargo.toml` and `Cargo.lock` read as
the same git objects in `26ab0e37f` and `e2d0c464e`; 2026-11-26, after the fourth merge:
instructions and allocations a request, an idle connection's bytes and a poll by function
on `d15d3ac3a` and `ffc686e39`, with `26ab0e37f` and `f8934bc99` as the control, the
request-cost kit's counts of those four, a plain request on the harness of
[design Choice 60](060-connection-info.md) on `9060dfb2a`, `d15d3ac3a` and `ffc686e39`,
and the shutdown tests against a lost wake on
`d79cbad1a`, results under the tag `evidence/deadline-timer-8`; 2026-11-26, `crates/corten`,
`Cargo.toml` and `Cargo.lock` read as the same git objects in `49e9a3a1f` and `d15d3ac3a`;
2026-11-26, after that merge's second review: the rows' figures read again against the
spans of their counts, the kit's readings of resident memory under that tag and the
hosted job's runs 45880658451 and 45901199943 read for cost 3 and for the kit's counts,
and `Cargo.toml`, `Cargo.lock` and the crate's own manifest read as the same git objects
in `cbca34579` and `49e9a3a1f`, with `app.rs` differing in one line, of the request's
layer; 2026-11-27, for cost 6, `Keeps::poll` and the inner-request shutdown test read on
`aff499aa7`, and tokio 1.54.1 read for a timer's shutdown error; 2026-12-03, tokio 1.47.0,
the crate's new minimum, read for the wheel's lock, `Sleep::reset` and `Handle::id`;
2026-12-15, tokio 1.53.0, the minimum raised to it by [Choice 88](088-worker-timer.md), with
the premises that named 1.47 restated; 2026-12-18, tokio 1.53.0's `time/sleep.rs` and
`runtime/time` read for the wheel's lock, `Sleep::reset` and the lazy registration of
tokio-rs/tokio#8132, against 1.54.1's, the files tokio-rs/tokio#8124 and #8107 change read
for which timer they are in, and `Handle::id` read as stable in 1.53.0.
