# <a id="choice-counted-or-measured"></a>**Counted decides by default, measured decides what a count cannot, and the standing trend checks what adds up on `main`.**

[Back to the design index](../design.md#choices)

Historically,
Pull requests (item 2) asked every change around the handler for
cycles a request, held to +1%. One build's cycles say where its code landed as much as what
the change costs: the default band is -2.98% to +3.33%
([design Choice 72](072-placement-runs.md)), so for the margin one build decides only a
bound under -1.98% or over +4.33% where no spread is recorded, and a smaller change was read
across placements, which that Choice estimates at about 4.1 to 8.4 hours of turns for one
workload on a setup with no eligible A/A. A count is the other way about.
[`bench/request-cost`](../../bench/request-cost/README.md) counts the serving thread's
instructions for a kept connection and all probe threads' instructions for a turnover case,
except for `abandoned-upload-cap-own`, which counts only its connection task's polls on the
serving thread (below). On the 16-CPU host it was read on, where `get` counts 18,987, 30 counts of one binary spanned
at most 1 instruction in each of its 13 rows, and 30 of four cases with two busy loops on the
probe's CPU spanned at most 1 and read at most 1 more; on a slower, loaded machine one binary's
counts were up to 4 apart. Those kept-connection counts repeated to a few instructions,
which one build's cycles do not. A count does not see the kernel's work, lock contention,
time spent waiting, cache misses, or other threads' work for a kept connection.

So [Pull requests](../../CONTRIBUTING.md#pull-requests) (item 2) names three ways a change is
decided and which one a change takes, counted, measured and the trend. They are not said
again here; these are the reasons. See also
[Workloads on separate hosts](../../CONTRIBUTING.md#workloads-on-separate-hosts).
The measured kinds remain, including uncovered paths and claimed CPU wins. A counted miss
sends the affected change to measurement, but a cycle pass does not replace the count or
clear a counted miss. The only prospective exception is an instruction movement within
base's own window span on a case with no executed function whose machine bytes differ
between builds. Source reachability is not enough: inlining, thin LTO and layout can change
the executable comparison. The reach map must use the counted windows of both binaries,
show all changed or unmatched functions and what cases hit them, and survive independent
review. Until the kit can print it, the exception is unavailable.
[#3122 Print what each Request Cost case reaches in the built binaries before waiving a noisy instruction count](https://github.com/corten-run/corten/issues/3122)
also adds request variants to check work outside the repeated fixtures. The +0.5% instruction,
allocation and idle rules stay.
[#3123 Count syscalls and allocated bytes per request, and measure lock changes with more than one worker](https://github.com/corten-run/corten/issues/3123)
added native syscall totals, requested and usable allocator bytes, and a two-worker
placement workload for changes to locks or shared atomics. A change that keeps an existing
atomic's operations, orderings, shared locations, call sites and counts per request, moves no
operation to a path that runs more often, and changes only its type or the arithmetic around it,
is not one (decided 2026-12-18 by the maintainer, on [#3446 Let an app set the compressed-stream
budget](https://github.com/corten-run/corten/pull/3446), which swapped a count of bytes held for
a count of room left): a second worker contends on the same locations through the same
operations as before, so a two-worker run has no new contention to find, and the reviewer checks
the sameness from base's and head's code. The syscall totals decide
whether a count can stand, because the instruction count sees none of the kernel's work:
a case whose head total is at least 10 calls in 1,000 requests above base's is a reason to
measure, which the measured way decides, its total cycles including `cycles:k`. The report
counts returns on every probe thread, timing calls among them, so a rise does not show what
changed, and it is not a counted miss. Ten in 1,000 is a proposal, as
the instruction budget is, not a measured threshold. It leaves room for calls whose number
follows timing rather than the request, such as the clock thread's `clock_nanosleep`, and
catches a net observed rise of ten, which a call added to every hundredth request makes
unless timing calls happen to cancel part of it; one call more on every request is a third
more than `get`'s three. The rule finds a change its author did not list as touching system
calls; one that does is measured already. The byte figures decide nothing: retained memory has the idle
rule, the allocator's own instructions are already in the count, and no reading here shows
a usable-byte rise costing cycles that instructions and allocations miss.
New measured plans use [Choice 72](072-placement-runs.md)'s fixed classes and +2% of total
cycles; [Choice 71](071-layout-floor.md) applies only where the legacy rule did. A reading
already declared finishes under its original rules.
[#3125 Score a report-only simulated cost estimate without changing Request Cost's counted instructions](https://github.com/corten-run/corten/issues/3125)
tracks a future estimate that cannot fail a pull request. It runs in its own process and job
on kept connections only, without changing the authoritative counted readings. Pin its
geometry, measure placement sensitivity and score independent archived pairs against measured
user cycles and instructions alone before reconsidering it as a decision metric.

A [compatible workspace lock refresh](../../CONTRIBUTING.md#compatible-lock-refreshes)
names upstream changes of kinds 1, 2, 3 and 5 but stays counted unless the count misses.
The next standing trend row on `main` takes the place of a run for the refresh. It
cannot see a cost outside its workloads or by itself attribute a rise to the refresh.

The [standing trend](../../bench/placement/README.md#the-trend), owned by maintainers, compares
`main` with the last release on its standing workloads across placements. No pull request
waits for it. [Releases from main](../releasing.md#readiness-checkpoints) take a row against
the last release, flagging any workload whose lower bound is at or above +2%. Normally the
row must resolve and remain unflagged; the release rule covers preparation-only changes,
urgent patches and accepted correctness costs. A row shows only the trees and workloads it names; earlier
savings can hide a new cost. The 2026-12-10 row's measured medians were -7.43% and -8.38%;
it could not reveal an isolated +2% step concealed by those savings. A release tag need
not be an ancestor of `main`, as the 2026-12-03 row shows.

[#3124 Read the weekly placement trend against its previous head so release-relative savings cannot hide a new cost](https://github.com/corten-run/corten/issues/3124)
tracks the matched comparison against the prior row's head, not a subtraction of rows.
The runner now compares the standing workloads in the same run, with a separate A/A.
A resolved lower bound strictly above +0.5% flags release readiness, not a pull request.
The runner skips the comparison when the head is unchanged, and when the previous head is
the release's own commit it reads the release pair under both thresholds instead of
measuring the same two commits again; the
[release checkpoint](../releasing.md#readiness-checkpoints) reads every row in the release
interval, so a later row cannot clear an earlier flag or unread result.
Extra workloads come back only on the condition under Revisit when. For the original coverage gap, see
[#2113 Nothing reads main's cycles a request across placements over time, so small costs that each pass can add up unseen](https://github.com/corten-run/corten/issues/2113).
Maintainers bisect a step with a lower bound of at least +1% across first-parent merges
with the same workload and resolved A/As, then
check attribution with a direct narrow comparison. Unresolved readings must not become
bisect verdicts. A weaker or diffuse drift has no single culprit established by a bisect;
the counted tables that in-scope merged pull requests record against their merge bases
trace the counted part and do not measure cycles. A pull request Request Cost leaves out
of scope has no table, which is missing evidence, not a zero. On 2026-12-14 four planned additions were dropped
because their cost was not matched by what they would show:

1. JSON, POST, pipelined and compressed workloads in the standing run. Request Cost counts
   those requests on every pull request in its scope (`json`, `post`, `pipeline`,
   `json-compressed-own` and their neighbours), and each workload would add hours of
   turns to a weekly run then estimated at about 15 hours.
2. A weekly placement audit of one randomly chosen counted pull request. On each workload
   it resolves, the previous-head comparison reads the changes between the two heads
   together and flags a lower bound above +0.5%. The first comparison read only `unstaged`.
3. A separate per-merge Request Cost series, beside the tables pull requests already record.
4. A release-relative line in each pull request's Request Cost comment. It was context that
   decided nothing, at the cost of a third build on every in-scope pull request.

Bisect stays the manual procedure above until a step needs one.

The performance verdict and the decision to ship a necessary fix answer different
questions. Under the [correctness-cost policy](../../CONTRIBUTING.md#accepting-a-correctness-cost),
a maintainer can accept a cost on an exceptional or ordinary path rather than keep
incorrect or unsafe behavior. Affected and unaffected comparisons show where the work
changed in the units actually read; neither an instruction count nor a decision establishes
a cycle bound. Independent review, an exact-head decision and a linked recovery issue
keep the tradeoff visible. This follows the README's ordering of values; it is not a new
performance threshold.

The budget is +0.5% of base's instructions in a case, about 95 on `get`. It is a proposal,
not a measured threshold. It is well over the 4-instruction spread measured for
kept-connection cases, 0.02% of `get`'s count. Turnover single windows spanned more than a
quarter of that budget (Stands on). A turnover row keeps the same budget, read on the
median of its three windows as every row is. The same-binary and separate-build readings
under Stands on are observations, not bounds. What is given up
is a single turnover window resolving the budget, which
[#2430 Single windows of the request-cost kit's turnover cases repeat to about 0.13%, wider than a quarter of the budget](https://github.com/corten-run/corten/issues/2430)
is for. For [#3045 Request Cost's body-reset-own case varies between windows of one build by more than its budget](https://github.com/corten-run/corten/issues/3045),
two hosted base builds spanned 564 and 654 instructions a request, against a budget of about
207. The saved counters put the variation in serving instructions. Locally, the same probe
showed that Tokio's reactor and timer work varied with little change in which read calls
completed; waiting for the previous server-side socket close removed overlap but did not
tighten the spread in four paired observations. This does not establish the hosted cause or
a tolerance for all turnover cases. When either side of this row spans more than the same
budget, report both sets of windows and leave the comparison inconclusive, not a pass or
a cost attributed to the change. The local v4 check below shows repeatable counted work
through the reset on one build. Keep the within-build refusal: that check does not bound
spread on hosted runners or on either build in a future comparison. The budget and the
measured way are unchanged.

For [#3251 Make Request Cost's abandoned-upload-cap-own windows count the same work, so timer noise stops failing unrelated changes](https://github.com/corten-run/corten/issues/3251),
the Intel gap's measured standard deviation was 178 instructions against a budget of
about 186. A real timer still has to expire to exercise this case. Count the inclusive
[connection task polls](../../bench/request-cost/README.md#how-a-number-is-read) instead of
charging the request for a variable number of reactor turns. Hold the head through the
first would-block read so the task starts the same way. This gives up seeing work
outside that task in this instruction row, not the wire, cleanup or all-thread allocation
checks. Moving work across the boundary is not evidence of a saving: the count refuses a
profile whose timer arm or last write is not made inside those polls, and a window where
a socket splits or retries either reply's send. Both builds use
the new scope and the same +0.5% rule, not a larger allowance for a noisy case.

The budget is not well over
what two builds can differ by. The kit's page
records builds of one commit 32 to 37 instructions apart on seven cases, from the name of
the build directory (`get` 19,019 against 18,987, 0.17%), which building both sides in one
directory keeps out, and says of two commits that a difference of a few tens of
instructions "may be where the code was placed and not the change". The budget is 64 on
`unstaged`, under twice that, so that a rise or a saving of that size is the change's is a
bet (below), which can send a change that costs nothing to the measured way or pass one
that costs a few tens. It was half the former +1% cycle margin, not a conversion from
instructions to cycles. And 0.5% of user instructions is the line the fourth placement run's plan drew, for another
purpose, under which a nearby commit compiles a path nearly as its base. The calibration
below does not establish the cost in cycles of a rise at that budget, so that a
rise inside the budget costs under +1% is a bet too. Idle memory has a statistic of its
own, since the kit prints one figure a run and its page records one binary at 2,641 to
2,645 bytes a connection between runs: three runs a build, and a rise only when the median
of head's growths in allocator live bytes is above base's by more than the larger of
base's three-run span and four pages. On 2026-11-27 the maintainer was asked whether
allocator live bytes should decide, with resident memory reported, conditional on hosted
readings of one binary agreeing within the existing floor. The answer was “Option one is
approved” ([#2271 Decide the counted lane's idle-memory rule on the allocator's live bytes, with resident growth reported (the maintainer's ruling of 2026-11-27)](https://github.com/corten-run/corten/issues/2271)).
The [hosted self-comparison](https://github.com/corten-run/corten/actions/runs/46129076580/job/140930069470)
on 2026-11-28 gave six readings per case: live bytes spanned 0 after one request, 0 after
three browser requests, and 2,048 before any byte, all within 16,384. Keep that floor
initially to tolerate variation in the live reading, not to round it to whole pages.
That premise, one binary's runs within a few pages of each other, holds only while nothing
the probe does on a timer frees memory during the reading. The freeing of idle buffers in
[Choice 78](078-own-http1.md) first came 1 to 2 seconds after an answer, inside the reading,
and one of head's 18 local runs of it read about 16 MB of 5,000 connections' live bytes
below the others. It now comes past 6 seconds, and on 2026-12-18 nine local runs of each of
the six idle readings on each of base `f357a37284` and `8a3da400ab` (a version that lent the
buffers to lists on the thread, with the mark and clock of the version kept) spanned 0 in
five readings on each side and 8,192 bytes in the sixth, the same reading on both (before any
byte, without `own_http1`), so the premise still holds.
The same run supplies the resident reading for context; it cannot stand in for missing live bytes.
A [separate matched diagnostic](../../bench/request-cost/README.md#allocator-diagnostics)
prints each of its runs' growth in jemalloc live bytes (allocated less thread-cache bytes),
the serving thread's net allocated bytes and jemalloc active bytes, alongside RSS from
that same run. Its optional collection does not replace any required reading.
Before this ruling, observer-off resident growth decided:
Resident memory is reported a page at a time, so base's three can agree exactly and one
page is the least step a run can show. One page was the
least allowed, the step of the reading and not a measured bound on its accuracy, from
[#2149 Let the counted gate allow an idle reading's own resolution, and print it beside each figure](https://github.com/corten-run/corten/pull/2149)
until 2026-11-27, when the maintainer raised it to four (The idle floor, below): four pages
of the size the runs print, only over at
least as many connections as a page has bytes, so they are at most four bytes a connection,
and 16,384 bytes, under 3.3 a connection, at the gate's 5,000 in 4,096-byte pages; a reading
over fewer decides nothing. The figures a
connection are rounded and do not decide it: on
[#2134 Read an any-host app's Host sixteen bytes at a look](https://github.com/corten-run/corten/pull/2134),
head's median rounded figure a connection was 1 byte above base's three equal figures. Rounding
keeps the order, so head's growth was above base's, and over 5,000 connections in 4,096-byte
pages by one or two pages: a rise, which the rule of that time, on rounded figures with no
allowance, failed. The growths in bytes were not recorded
([#2136 The counted gate fails idle memory one page over base when base's three readings agree, below what bench/request-cost can resolve](https://github.com/corten-run/corten/issues/2136)),
so the rule that followed, which allowed one page, could not decide that run (one page
passed, two failed), and the hosted job's growths on its head decided it. No run is taken
again for its
result, as no count or placement of the measured way is; a run the kit refuses gave no
figure, so taking it again is not that. The [hosted run on `f3df7acb5`](https://github.com/corten-run/corten/actions/runs/46075454535/job/140762020599)
against `2f8984ddc`, with the same crates on both builds, read a rise before any byte with
the switch off (one run, three readings a build): head's median was 13,295,616 bytes over
5,000 connections against base's 13,275,136, 20,480 more, over that branch's 4,096-byte
allowance (one page). The rise also exceeds the 16,384 bytes of `main`'s later four-page
floor. This met the resident-memory revisit condition that stood then. The run establishes
no cause and changes no floor. The maintainer accepted both figures, this budget
and the 2% between releases (Revisit when, below), as proposals on 2026-11-25, told that
neither is measured: they are bets still, and the description of
[#2116 Name three ways a change around the handler is decided: counted, measured and the trend](https://github.com/corten-run/corten/pull/2116)
records the decision.

What is given up: no required PR cycle reading sees a cost that leaves a counted change
within budget. The catalog's `page` and `json` are not measured for an ordinary counted
change. Changes to data access, allocation, kernel work or waiting can cost cycles on the
same instructions; the measured kinds guard known blind spots, not all regressions. Review
checks which kinds apply. The weekly standing comparison can detect aggregate costs on its
own paths, not guarantee that a 1% or 2% regression will be found within a week. The current
paths are `plain` and `unstaged` on one serving worker, not coverage of every path or scaling.
A future's size cannot be told from a diff. The test `staged_page_future_sizes`
prints the stage's and the handler's, so a change that edits an `async` body gives those
two for base and head, and that a future it does not print kept its size is a bet. A saving is claimed in instructions and
not as a CPU-cost win for the same reason
turned about: in the first placement run
[#1955 Give a kept answer again with three fewer allocations](https://github.com/corten-run/corten/pull/1955)
ran 1.52% fewer user instructions on `kept` and read 0.07% fewer cycles across placements,
with a bound of +0.28%, one change in a reading that gated nothing.

A change to Corten's own HTTP/1.1 connection ([design Choice 78](078-own-http1.md)) was of
the list's fifth kind whatever it changed, since no case of the kit turned `App::own_http1`
on. On 2026-11-27 the maintainer chose to add switch-on cases and hold such changes to
the same list as other changes. Under that ruling a change was still measured where the
cases did not run its code or it was of another listed kind, such as a change to when the
connection writes to its socket.

History, until the switch became the default. The maintainer replaced that ruling for code
only a server with the switch on ran, in the
[2026-11-30 decision on #2361 Retire hyper: serve HTTP/1.1 on Corten's own connection alone, in stages](https://github.com/corten-run/corten/issues/2361#issuecomment-7279023603).
While the switch was off unless set, the `-own` cases counted those changes under
[Pull requests, item 2.1](../../CONTRIBUTING.md#pull-requests), even a change of another listed
kind, such as one to when the connection made a system call. Its premise was that no app ran
that code unless it opted in. The request-body run's three workloads took 13 hours 33 minutes of a dedicated
host. In its three base-against-base pilots (K = 100, R = 8, under
`evidence/own-http1-bodies-2277`), the standard deviation of placement medians was 1.27%,
1.23% and 1.73% (`GET`, `POST`, sixteen pipelined requests), and a pair's change about its
own placement's median spread by 5.4%, 3.2% and 4.0% (the square root of the summed
squared differences over K × (R − 1)). For each R, the variance across placements of the
median of a fixed subset of R pair positions, averaged over every such subset, was fitted
as P + W/R by least squares with P held at or above 0. P, the part more pairs do not
remove, as an estimated share of the fitted variance at R = 8 on these pilots: 0% for the
bodyless `GET` over R = 1 to 8 and over R = 4 to 8; 23% and 24% for the fixed-length
`POST`; and for the sixteen pipelined requests 10% and 68%, which does not decide. These
are point estimates. The correction linked below also gave approximate 95% intervals from
a bootstrap whose seed was not kept; a reviewer's 2,500 resamples of whole placements put
the upper end for the `GET` over R = 1 to 8 near 24%, not about 20%, so no interval is
stated here and nothing rests on one. So, as
estimated, for the first two most of the spread is noise from turn to turn, which
[a correction to the decision record](https://github.com/corten-run/corten/issues/2361#issuecomment-7279563639)
states in place of its first reading. The trade-off was that a
regression the counts do not show could go unnoticed until a same-tree placement reading.
The maintainer waived that reading for the default on 2026-12-05
([Choice 78](078-own-http1.md)). If a regression is found later, the counts from each pull
request can help trace it, but do not bound its cycle cost. The rule ended when the switch
became the default, which took its premise away: every app that
leaves the switch alone now runs that code. Since then
[Pull requests, item 2.1](../../CONTRIBUTING.md#pull-requests) holds a change to either
connection to its whole list, as it holds any other change: one of a listed kind, a change
to when a task is woken, a timer is set or a system call is made among them, is measured on
whichever connection it is on, and code no case of the kit runs for its connection is of the
fifth kind. A count does not show a win in cycles, so a saving from a count is claimed in
instructions.

Earlier placement runs in [Choice 78](078-own-http1.md) read a browser's request in cycles
both with the switch on against off and across the header-name change with the switch on in
both builds. The latter was run under the
[maintainer's ruling of 2026-11-29](https://github.com/corten-run/corten/pull/2233#issuecomment-7253336178)
on that pull request, which says the comparison is not owed by the counted lane and gates
nothing. It is evidence beside one counted change, not a reading the counted way asks for,
and it makes no general exception: a counted change still has no required cycles reading,
and a pull request that declares a plan to be decided by it is measured. The change that
added the switch is measured, by the second kind among others, and these readings do not
move it. The default flip reopens which rows represent an app that leaves the switch alone:
it now runs on the connection counted by the `-own` rows. The probe still selects each
connection explicitly, so the existing rows and their comparisons do not change modes.
The waiver does not turn the kit's like-named rows across two commits into a switch-off
against switch-on comparison, or change which later work is counted or measured.

The trend's first run. Its first run with every workload read was a condition under Revisit
when (below), and that run has been made. It read `main` at `056aba61c` against `v0.2.0`
at `a833b4e3e`, started 2026-11-26T18:03:43Z and ended 2026-11-27T00:52:27Z with exit 0
(tag `evidence/trend-2026-11-26`, commit `d4a002f34`), and its row reads `pass: no rise of
+2.00% shown`. Cycles a request, user and kernel, `main` against the release, across
placements (measured, one run): `plain` -6.53% by the lower bound and -5.77% by the bound,
median -6.17%, at K = 60, and `unstaged` -1.84% and -0.96%, median -1.62%, at K = 28, each K
the smallest at which the sizing check passed from that workload's pilot of 100 placements.
In this run both A/As, the release against itself in the same run, resolved: bounds of
+0.62% as recorded and +0.31% with its labels swapped on `plain`, and +0.47% and +0.61% on
`unstaged`, each under the +1% the kit asks of an A/A. The Choice was read again for it on
2026-11-27
(UTC). The run bears out three of the statements it stands on: the plan, its command and
the placement kit make a run with every workload read, at the K the sizing rule gives; the
kit's example probe builds at the release's tag and at `main` on both workloads (the
placement kit's probe, not `bench/request-cost`'s); and the
release and `main` answer `plain` differently, by a difference the run recorded and nobody
reviewed (the `corten-shell` header, the script hash in the policy and the body, 6,124 bytes
on each side), so part of what `plain` read can be the answer and not the path to it. It
left the rest open. The threshold was then still a proposal nobody had accepted: the A/A
bounds are what this one run resolved, not a limit on what a run of the plan can show and
not what rise a release can carry, and it was the maintainer's to settle (The threshold
settled, below).
One run of one commit says nothing of runs made weekly and before each release. A reading
of every change since the release together, here less on both workloads, attributes a cost
to none of them, so it does not show that a change that merged counted costs a request
under +1%, and a span that costs less as a whole can hold a change that costs more. Two
requests to one probe still do not take every path a counted change can cost on. So the
Choice decided as it did, and under Revisit when the condition the run met gave way to
the one that followed it, the threshold settled.

The threshold settled. That condition is met as well, so the Choice was read again on
2026-11-27. The maintainer was asked how to settle the trend's threshold, told that the
first row is merged, what it reads on `plain` and `unstaged`, that the release against
itself read between +0.31% and +0.62% in that run, and that +2% on the lower bound was
still only a proposal, and settled it at +2%. The ruling rests on two things. One run's
A/A bounds, +0.31% to +0.62%: +2% is over three times the largest of them, so a rise of
that size is not what that run read between two builds that are the same. And the 2% a
release may carry, which the maintainer accepted as a proposal on 2026-11-25 for the kit's
counts of a release's candidate (Revisit when, below): the same figure in another unit,
instructions in a case there and the lower bound of cycles here. What it does not show:
one run's bounds are not a limit on what a run of the plan can show, and no run shows what
rise a release can carry, so the figure is a ruling and not a measured threshold, and it
stays among the bets below. At the time nothing gated on the trend, so the ruling then
decided what a row said and when the command drafted an issue, not what shipped. The figure is
the plan's as it was (`threshold`, 0.02), so the row already published reads as it did.
The Choice then kept the count gating and the trend reporting, and called for a review
of the threshold at four rows.

The trend's second run. It read `main` at `380ead3e1` against the release tag `v0.3.1`,
started 2026-12-03T18:33:28Z and ended 2026-12-04T00:17:25Z with exit 3 (tag
`evidence/trend-2026-12-03`, commit `d970c2478`). The dry run exited 0 and read nothing.
Whoever made the run records that the host was fresh, `setup.sh` prepared it and it was
left alone while the command ran. The tag does not keep the setup output.

This run first met the condition that a trend row leaves a workload unread. The `plain`
pilot was ineligible and sized no K, so there was no gated part
([design Choice 72](072-placement-runs.md) gives the pilot's figures). The answer check
before the turns recorded a difference in the two commits' shell key (`corten-shell`),
the script hash in the content security policy and the body: both bodies were 6,124 bytes.
The difference was recorded, not reviewed, and it was the pilot's ineligibility, not
the difference, that left `plain` unread. The `unstaged` answers were alike. For `unstaged`,
cycles a request, user and kernel, were -1.67% by the lower bound and -0.78% by the bound,
with a median of -1.26% at K = 26. Its A/A resolved with a lower bound of -0.29% and a bound
of +0.47% as recorded, and -0.46% and +0.29% with the labels swapped.

The Choice stands. The row reports the `unstaged` reading and says nothing about the cost
of `plain`. It is not a pass and cannot replace release counts. The unread workload leaves
a gap in what accumulated costs the trend can show, not a reason to read past the kit's
rule or change the threshold.

The four-row review, 2026-12-14. Keep +2% on the release comparison's lower bound.
Here are the two one-sided bounds (95% nominal) on user plus kernel cycles a request,
rounded to two decimal places. A/A compares the release with itself, first as recorded
and then with the labels swapped. The last column compares the head with that release.

| Run | Workload | K | A/A | A/A swapped | Against release |
| --- | --- | ---: | --- | --- | --- |
| 2026-11-26 | `plain` | 60 | -0.30% to +0.62% | -0.61% to +0.31% | -6.53% to -5.77% |
| 2026-11-26 | `unstaged` | 28 | -0.61% to +0.47% | -0.46% to +0.61% | -1.84% to -0.96% |
| 2026-12-03 | `plain` | none | no gated part | no gated part | not read |
| 2026-12-03 | `unstaged` | 26 | -0.29% to +0.47% | -0.46% to +0.29% | -1.67% to -0.78% |
| 2026-12-10 | `plain` | 62 | -0.33% to +0.22% | -0.22% to +0.33% | -7.78% to -6.97% |
| 2026-12-10 | `unstaged` | 37 | +0.00% to +0.48% | -0.47% to -0.00% | -8.74% to -8.12% |
| 2026-12-14 | `plain` | 8 | -0.48% to +0.55% | -0.54% to +0.48% | -9.06% to -8.00% |
| 2026-12-14 | `unstaged` | 13 | -0.46% to +0.61% | -0.60% to +0.46% | -9.27% to -8.80% |

All seven A/As resolved under +1% both ways. The largest upper bound, +0.62%, is
still less than a third of +2%. All seven changes had upper bounds below zero. None
shows a rise that a lower threshold would have caught or a false alarm that a higher
one would have avoided. The missing pilot-sized K on December 3 would leave that
comparison unread at any threshold. The evidence supports keeping the ruling, not
treating +2% as a measured limit on what a release can carry.

The fourth row also reopened the question of missing `plain` readings. This time the
release pair read it. The gap was in the first comparison against the previous head.
Both pairs ran on a Xeon Gold 6548N, not the Xeon Platinum 8358 of
December 10. Against `940e4df7f`, `unstaged` read -0.84% to +0.79% (median +0.06%,
K = 11, A/A resolved), so its lower bound did not flag a rise above +0.5%. For `plain`
the new client runtime meant a different URL, shell key and CSP hash of the import map.
The rule then required identical answers against the previous head, so no pilot ran.
Neither a release pass nor subtracting two rows supplies that missing reading.

The eight-row review, 2026-12-24. Keep +2%. The next four rows, read as above:

| Run | Workload | K | A/A | A/A swapped | Against release |
| --- | --- | ---: | --- | --- | --- |
| 2026-12-15 | `plain` | 42 | +0.02% to +0.60% | -0.59% to -0.02% | -0.72% to +0.07% |
| 2026-12-15 | `unstaged` | 30 | -0.51% to +0.33% | -0.32% to +0.52% | -0.97% to -0.20% |
| 2026-12-20 | `plain` | 53 | -0.41% to +0.62% | -0.62% to +0.41% | -2.69% to -1.99% |
| 2026-12-20 | `unstaged` | 21 | -0.16% to +0.69% | -0.68% to +0.17% | -1.95% to -0.87% |
| 2026-12-22 | `plain` | 26 | -0.26% to +0.37% | -0.37% to +0.26% | -0.59% to +0.09% |
| 2026-12-22 | `unstaged` | 13 | -0.15% to +0.81% | -0.80% to +0.15% | -0.02% to +0.82% |
| 2026-12-23 | `plain` | 11 | -0.81% to +0.44% | -0.44% to +0.82% | -0.89% to -0.39% |
| 2026-12-23 | `unstaged` | 11 | -0.83% to +0.67% | -0.67% to +0.84% | -0.69% to +0.32% |

All eight A/As resolved, on three CPU models. Over the eight rows the largest A/A bound is
+0.84%, so +2% is still more than twice what the kit reads between two builds that are the
same. No release comparison has a lower bound above zero and the largest upper bound is
+0.82%, so no row tests +2%, as none did at four. More rows of this kind would not either,
so the count of rows is no longer a reason to come back; a lower bound above zero is.

The first rise, 2026-12-30. Keep +2%. Read as above, against v0.7.2:

| Run | Workload | K | A/A | A/A swapped | Against release |
| --- | --- | ---: | --- | --- | --- |
| 2026-12-30 | `plain` | 28 | -0.65% to +0.56% | -0.55% to +0.66% | +0.85% to +1.50% |
| 2026-12-30 | `unstaged` | none | no gated part | no gated part | not read |

The lower bound is just above the largest A/A bound of the nine rows' release comparisons,
+0.84%, and below the largest of any pair, +0.94% (`unstaged` against the previous head on
2026-12-14). An A/A does not cover the spread between pairs either: on 2026-12-20 two pairs
of the same commits read `plain` 1.3 points apart. So the row says that `plain` read slower
than in the release, not by how much. In the same turns it ran +0.06% more user instructions
a request; what else the cycles hold is not attributed. The upper bound is under +2%, and a
rule of +1% would not have flagged the row, so it gives no reason to move the figure. It does
show what the rule cannot see: releases that each carry a rise under +2%. The previous-head
rule reads single steps, not their sum, so the next reason to come back is two releases in a
row with a lower bound above zero on the same workload.
`unstaged` went unread against a release for the first time: its pilot's A/A read
-0.34% to -0.00% in the middle and sized no K. The release's record keeps
[a reading of it with a fixed class](https://github.com/corten-run/corten/pull/3825#issuecomment-8225304637),
which is not a pass of the row.

`plain` unread again, 2026-12-31, against v0.8.0. The figures stay; how the trend sizes K
is the open question.

| Run | Workload | K | A/A | A/A swapped | Against release |
| --- | --- | ---: | --- | --- | --- |
| 2026-12-31 | `plain` | none | no gated part | no gated part | not read |
| 2026-12-31 | `unstaged` | 35 | -0.44% to +0.26% | -0.26% to +0.44% | -0.91% to -0.16% |

All 100 pilot placements were read and both run-order tests passed, but the pilot's middle
interval, -0.53% to -0.00%, does not hold zero. So a second row leaves `plain` unread against
its release. No accumulated cost was found behind it: the same run reads `plain` against the
row before at -0.38% to +0.25%. A second, weaker sign is
[a reading planned for 0.9.0's record](https://github.com/corten-run/corten/pull/3850#issuecomment-8257282908)
on another host with a fixed K of 53: -0.13% to +0.91% against v0.8.0. Its own A/A read
+0.06% to +1.00%, resolved by the fixed classes' +2% and not by the trend's +1%, so that host
could not tell about half a percent. It is not a pass of the row.
What recurs is the pilot's veto, not one fault: the lag-1 test on 2026-12-03 and the zero
check on 2026-12-30 and 2026-12-31. With equal builds and independent placements the zero check
alone rejects 8.9% of pilots (binomial, 42nd to 59th of 100) and the two run-order tests 5%
each, so about 18% together if they are independent, and about 32% of release comparisons
with a workload unread. Three of the 20 release pilots so far sized no K, which chance can
explain. Fixed PR classes have no such veto.
[#3862 The placement trend leaves a workload unread by chance in about a third of releases: its pilot vetoes the reading](https://github.com/corten-run/corten/issues/3862)
decides whether the trend goes the same way. Until it does, an unread workload needs its own
decision in the release's record.

Revisited after [#3304 Key the retained layout on the application build](https://github.com/corten-run/corten/pull/3304).
The page's `corten-shell` key now includes a hash of the running executable. Even a
padded relink changes the key, so an unmodified comparison would reject `plain` against
its own unpadded build before timing. The key's value does not change the work per
request: startup hashes the image once and the same path writes 16 digits. The kit
[checks the key](../../bench/placement/README.md#shell-key) in the final header and
refuses folded lines in a block carrying it. Between executables with different
SHA-256s it replaces only that answer's own 16 digits
with `{corten-shell-1}`, a marker that cannot itself be a key,
in the field and every exact copy of `<meta name="corten-shell" content="K">` where K
is that key. The kit refuses the marker in a raw final header block or body so a
literal cannot pass for a replaced key. Without the field it changes no body bytes.
This compares tag count and position like any other bytes without trying to judge
HTML. Repeated replies on one server and both starts of one binary must keep the
original key or all omit it. Byte-identical binaries compare raw even on different
ports. After raw equality the digest for checking against other placements still
accounts for their distinct keys. The two-start batch check also requires identical raw
bodies at each corresponding position. This is not a plan mask. The captures remain
intact.

For other differences, such as a changed runtime URL, each pair records its own
difference and body digests before any turn. Every
placement of the change must reproduce them exactly or the workload is unread. A/As
compare the pair's base with itself and must answer alike. The row says
"answers differ as recorded": the cost may include a change in what was served.
A padded binary must still match its own unpadded build after the key check.

**After the December 31 row.** Three of 20 release pilots stopped a reading before
its A/A. Drop that veto for both pairs. [Choice 72](072-placement-runs.md) sizes
`plain` at 69 and `unstaged` at 49 from both pilots and gated A/As, including the
spreads the old rule rejected. These in-sample estimates replace sizing on the day.
Dropping the pilot also removes the binding screen for dependence, drift and an
off-center A/A. These are now warnings, not vetoes: a reading can count despite them
if the A/A resolves below +1% both ways. Dependence can make the nominal rank less
reliable. Neither the release flag (lower bound at least +2%) nor the previous-head
flag (strictly above +0.5%) changes.
An unread workload stays unread, including those in the earlier rows.

The idle floor. On 2026-11-27 the maintainer raised the least a rise of idle memory is
allowed from one page to four. The question put was what should happen with
[#2185 Hand on a request's body that has already ended without wrapping and boxing it](https://github.com/corten-run/corten/pull/2185),
which failed the count on one idle reading, head over base by 8,192 bytes in the hosted job
and by 12,288 on another host across 5,000 connections, where the rule allowed 4,096, and
the answer chosen was to change the rule and the kit: a rise passes up to the larger of
base's span and 16,384 bytes over 5,000 connections. That is the maintainer changing the
rule, not a check loosened for a result: that pull request is read under the rule on
`main` after its own review, and this Choice does not say how it reads. What the floor
rests on is three sizes of reading, 4,096, 8,192 and 12,288 bytes of head's median over
base's, each over 5,000 connections from one address in 4,096-byte pages, in three pull
requests whose descriptions say that nothing they add is held for a connection: 4,096
after one request with base's three equal, in the hosted job and, by its description, on
another host
([#2176 Read a route's query in one pass, decoding only what is escaped](https://github.com/corten-run/corten/pull/2176));
8,192 after three of a browser's requests with base's three 4,096 apart, in two hosted
jobs, and 12,288 on another host by its description, for the second job's two commits
(the pull request the question named); and 8,192 after one request where base's own
three spanned 8,192, in a hosted job, which passed by that span
([#2194 Tag an answer given its scope's lines in one pass without searching its lines](https://github.com/corten-run/corten/pull/2194)).
[The kit's page](../../bench/request-cost/README.md#the-idle-floor) has each run's growths.
The cause was established in none of them. The description of the pull request the
question named takes its reading over 1,000 to 20,000 connections too, on that other
host: for the two commits that read three pages over 5,000 connections there (and two in
the hosted job), head read one page over base at 1,000, and at 2,500, 10,000 and 20,000
base's own runs are 21 to 513 pages apart, which hides a difference of this size. So
where it can be seen the difference grew with the count, from one page to three where
the connections grew five times: less than in proportion, and more than none. Whole
pages cannot tell pages the process touches by where the allocator puts things from a
cost of two to three bytes a connection, which is 2,000 to 3,000 bytes over 1,000
connections, no page or one, and 10,000 to 15,000 over 5,000, two to four. The question
as put said that the readings do not grow with the count, which they do not show. They
fit either cause and show neither: no run says what the pages are, so memory a
connection holds is not ruled out. What is given up: at the gate's settings a cost under
about 3.3 bytes a connection is no longer seen, where one page saw down to about 0.8, and
since a reading is whole pages a cost of 4 bytes a connection can read as four pages or as
five. What is kept is arithmetic and not a reading: 8 bytes more a connection is 40,000
bytes over 5,000 connections and 32,768 over 4,096, the fewest a reading in 4,096-byte
pages is taken over, each more than the floor, but no run has read an added field, and
resident memory moves by the allocator's size classes, so a field can read as nothing or
as more. It stays one rule for both page sizes, four pages of the size the runs
print: in 65,536-byte pages that is 262,144 bytes over at least 65,536 connections, the
same four bytes a connection at most, with no reading in such pages behind it, and the
hosted job still leaves such a runner's readings not decided. The kit also refuses an idle
reading that ends more than 5 seconds after its first connection opened (`timely` in
`figures.mjs`, [Choice 78](078-own-http1.md)), so a reading over 65,536 connections whose
opening takes more than about four seconds has no figure, and the rule cannot be met in such
pages until the kit opens them faster
([#3457 Request Cost: idle readings over 65,536 connections cannot finish inside the 5 s idle-read window](https://github.com/corten-run/corten/issues/3457)). The fewest connections stay
the page's bytes, since a floor kept to a byte a connection would take 16,384 of them in
4,096-byte pages and refuse the 5,000 the ruling names. Both are this change's reading of
the ruling, which spoke of 16,384 bytes over 5,000 connections, four 4,096-byte pages:
that the floor is four pages of the other size too, and that it is up to four bytes a
connection over as few as 4,096, have no reading and no separate ruling behind them. By
the kit's model ([`idle-model.mjs`](../../bench/request-cost/idle-model.mjs)), two builds
that are the same read a rise in about one comparison in 260 with four pages at its
assumed spread, where one page read one in about nineteen, and in about one in 140 and
one in 30 with a spread fitted to each reading's spans in the hosted runs (Revisit when,
below). Both questions of 2026-11-27 as they were put, and the answers chosen, are in the
description of
[#2225 Record two rulings of the maintainer: the trend's threshold settled at +2%, and the counted lane's idle-memory floor raised to four pages](https://github.com/corten-run/corten/pull/2225).

The way is a line of the description, `Request path: counted` or `Request path: measured`,
the simplest thing a hosted job can read; a label is not, since a fork's author cannot set
one. The job
[#2112 No hosted job counts a pull request's instructions, allocations and idle memory a request against its base](https://github.com/corten-run/corten/issues/2112)
asked for now reads it: the `Request Cost` workflow counts a pull request against its merge
base when it changes what the probe is built from or counted with. The line is optional:
`measured` makes a miss report-only, so it decides nothing, and the job verifies no
measurement ([The hosted job](../../bench/request-cost/README.md#the-hosted-job)).
The job cannot tell from a diff a lock, a wake or a structure's layout, the kinds a count
cannot judge, so the way is still the author's to say and the review's to accept. Its green
check is counts of the pull request's own tree by its own kit, for a reviewer to read, not
an attestation by anything apart from the change. That check, `request-cost`, is required on
`main` from the merge of
[#2245 Say the request-cost check is required on main, pass one binary uncompared, and report ambiguous build exits](https://github.com/corten-run/corten/pull/2245),
by the maintainer's decision, which its description gives as it was asked and answered:
asked when the hosted job becomes a required check, the maintainer answered "After the idle
floor lands". The floor landed on 2026-11-27, in merge commit `456d8fd68`
([#2225 Record two rulings of the maintainer: the trend's threshold settled at +2%, and the counted lane's idle-memory floor raised to four pages](https://github.com/corten-run/corten/pull/2225)).
The answer gives an order and no reason. By the kit's fitted model, two builds of one
binary would read as an idle-memory miss under the two-binary rule in about one job in
fifty with four pages and one in ten with one page (The idle floor, above). These are
modelled misses, not failures of the required check: the first ruling below makes one
binary pass uncompared. Being required makes the check no more an attestation than it was.
A change goes from counted to measured when a count sends it there; a measured reading
cannot retroactively make the counted miss pass. A pull request that declares a plan does
not go from measured to counted under the current rule. A reading published under the rule
as it stood stays published. Under the older transition, one that was not decided, inside
the spread or the band or with an A/A not resolved, did not by itself keep its PR measured. A decided miss keeps
its pull request measured: item 2 says a placement run declared after such a miss does not
clear it, and a count must not clear what that cannot. The maintainer may decide otherwise
on one pull request, in the maintainer's own words, as for any reading. One kind of
decided miss no longer keeps a pull request measured at all, whenever it was published: an
idle reading that missed by resident growth, on a pull request whose head has since been
counted against its base with its live bytes unchanged. On 2026-11-29 the maintainer
answered "Approved for all recommendations" to recommendations that included this one, as
it was put: "a miss under the old resident-memory rule does not hold any pull request to
the measured lane when its live-bytes reading is unchanged"
([the decision as recorded on #2233 Take the header names a browser usually sends by their bytes on Corten's own HTTP/1.1 connection](https://github.com/corten-run/corten/pull/2233#issuecomment-7253336178),
the pull request it was first applied to). That pull request's two misses by resident
growth were at earlier heads, which were not read again. Its live bytes were read later,
by the [hosted job](https://github.com/corten-run/corten/actions/runs/46238816375/job/141270746227)
that counted its head of 2026-11-29 against `371e7aea5`: in all six idle readings, three
with `App::own_http1` off and three with it on, the median of head's three growths equalled
base's (the medians, not every run). The decision removes that miss as a reason for the
measured lane and nothing else: the miss keeps its verdict and stays published and shown,
and every other reason for the lane stands, a kind of change item 2.1 lists, a miss of
instructions or allocations, a declared plan. The reason offered with the recommendation is
not tested: resident growth stopped deciding because it read a rise between two builds of
one binary (The idle floor, above), so such a miss beside live medians that did not move
is a reading of what the rule no longer trusts. Equal live medians do not show that a
change costs nothing in resident memory or in cycles, which no run of such a change has
read. "Unchanged" is taken narrowly, as the word was: every idle reading the hosted job
takes was compared, and in each the median of head's three growths of allocator live bytes
equals base's. An idle case that still has no valid comparison is not an unchanged one
(not compared, or refused with no run taken in its place: an attempt the kit refused and
took again counts by the run that stood), and a
rise inside the allowance is not one either; those wait for the maintainer's word on that
pull request. Where the required
check is red, that decision shows as a bypass of the ruleset with the maintainer's reason
written on the pull request, so the check keeps meaning one thing (the fourth ruling below).

The required check's rulings. On 2026-11-27 the maintainer answered four questions about
the required check, each by choosing one of the answers offered; the description of
[#2245 Say the request-cost check is required on main, pass one binary uncompared, and report ambiguous build exits](https://github.com/corten-run/corten/pull/2245)
gives each question as it was put, with its choices. How a pull request goes on that the
job counts, that changes only documents and that fails on the runner between two builds of
one binary: "Pass when one binary (Recommended)", so where base's and head's probes have
one checksum the job compares nothing. At the time, the identical-binary job passed with
the earlier two-set report; two binaries were compared as before.
When a job that ends with no verdict may be run again: "When nothing was compared
(Recommended)". Which run decides when each push counts again: "The head's run
(Recommended)". How the maintainer deciding otherwise on one pull request shows on a red
required check: "Ruleset bypass (Recommended)". The kit's page says what each does in the
job ([The hosted job](../../bench/request-cost/README.md#the-hosted-job)). The first takes
away nothing a count could see: one binary run twice by one kit has no difference that is
the change's. Those two-set readings remain evidence for the idle floor.

For [#2710 Request Cost times a byte-identical probe twice and runs out of time before every allocation row](https://github.com/corten-run/corten/issues/2710),
the hosted job still compares nothing on identical probes, but it keeps one complete set
of readings instead of an incidental A/A. Incomplete evidence or a missing collection
receipt fails the check as a collection failure, not a performance comparison. Use
`job.sh read` without `--reuse-identical` to look for new runner spread. A single set cannot
establish such spread or an allocation or idle delta. The two-binary comparison, release
trend and placement A/A are unchanged. See [The hosted job](../../bench/request-cost/README.md#the-hosted-job).

Not chosen: cycles asked of every change, the rule as it stood, at a pilot and a gated run
across placements for an effect one build cannot show; a count for every change, which passes
a lock, a wake, kernel work or a structure laid out to miss the cache more; no rise at all,
which sends each change that adds a check to a placement run, the cost this Choice removes;
a budget of +1%, which leaves a counted change nothing under the margin the measured way
holds; a budget of a fixed number of instructions, since `unstaged` counts 12,860 and
`page-browser` 221,809; a budget as narrow as the 0.05% band of instructions
[design Choice 71](071-layout-floor.md) turned down, about 20 instructions on its `plain`:
that band was a screen for waiving a miss in cycles already read, where this budget is a
cost stated and weighed with no miss behind it, and 0.05% of `unstaged` is 6 instructions,
under what two builds of one commit have differed by; a running total of counted costs
kept in the repository, a second record of what the trend reads in the unit that matters;
the way left to the author with no list, since a way taken after a look at a result is a
result chosen; every edit to an `async` body measured, since any can change a future's
size, which leaves the counted way nearly empty; a published reading deciding its pull
request by whatever rule is in force when it merges, which lets a count clear a decided
miss; a reading that was not decided keeping its pull request measured, for a reading
the rule no longer asks of such a change; and the line dropped now that a hosted job
counts, which leaves the job nothing to tell a change that is measured, and so must not
fail on its counts, from one that is counted, and leaves nobody saying a change is none of
the kinds a count cannot judge.

Stands on: measured (three pilot refusals in ten release pairs);
reasoned (the fixed counts and turn estimates in [Choice 72](072-placement-runs.md));
reasoned (contention between workers comes from the shared locations they write and
the operations they write them with, so a change that keeps both, its call sites and its counts
adds none for a two-worker run to see; Corten is a library. An app resolves its own lock and can
take the same compatible release on its next `cargo update` whether or not Corten's lock moves.
Waiting for a placement run per refresh delays Corten's checks against current releases
without keeping them from any app);
measured (the standing trend rows and the archived cycle evidence replayed in
[Choice 72](072-placement-runs.md)); bet (the estimated fixed-class resolution generalizes
beyond the saved models and pilots); reasoned (verified behavior, representative affected and unaffected controls
and independent review inform a decision about the measured cost of a necessary fix,
including when the cost falls on ordinary paths. Accepting that cost follows the ordering
of values and requires an explicit decision. The controls do not prove that an unmeasured
path is unaffected or that a cycle margin was met);
bet (a change of none of the listed kinds whose count stays inside the budget
costs a request under +1% of its cycles, which is not established, the figure being a
proposal; a difference between two commits inside the budget is the change's and not the
build's, which the kit's page says is not known; the list names the ways a change costs
cycles on the same instructions, and an author can say from the diff why a change is of
none and a reviewer check it; a future the test does not print, the connection's among
them, keeps its size under an edit to an `async` body, or costs little when it does not,
which nothing sizes; a cost inside the budget on the kit's probe, whose handlers do nearly
nothing, is inside it in an app, though the kit's page says a count is of one program's
binary and never to be compared with another's; the kit's probe builds against the last
release's tag often enough for a release's count to be taken, which two releases have
tried: a candidate of 0.3.0 was counted against `v0.2.0`
([#2132 An idle connection holds 742 bytes (9.6%) more after one request on 0.3.0's candidate than on 0.2.0](https://github.com/corten-run/corten/issues/2132)),
and the 0.3.1 release counted the kit's 13 socket cases against `v0.3.0`
([#2280 Release Corten 0.3.1 with the compatible submit-key privacy fix](https://github.com/corten-run/corten/pull/2280)),
two tags and not every one; the
trend is made, weekly and before a release, before counted costs add up past what a
release can carry. Eight runs are kept. Against the release all but the second read both
workloads; the previous-head comparison began with the fourth, which read only `unstaged`
there, and the four since read both. This does not establish that coverage; its threshold,
`main` at least +2% over the release on a workload by the lower bound of its cycles, which
the maintainer settled on 2026-11-27, is the rise worth an issue, and a smaller one is not,
which no run shows: the eight rows' release A/A bounds are what the kit resolved and not what rise a
release can carry, the 2% above being of instruction counts between
releases; and the placement kit's example
probe, on the two workloads the trend's plan takes from it, shows what costs around the
handler add up to, though two requests to one probe do not take every path a counted change
can cost on, and the release and `main` answer one of them differently, by a difference a
run records but does not judge, so part of what a run reads there may be the answer and not
the path to it; the former resident-memory rule allowed four pages because a small RSS
rise might reflect allocator placement, though no run established the cause. The
live-byte rule keeps four pages as an initial tolerance, not as evidence that a live
allocation is only placement); bet, historical (the counts of individual changes to code
that ran only with `App::own_http1` on, under the exception that ended with the default,
may help find the cause of a later regression; the counts do not bound its cycle cost);
measured (the historical out-of-fit evaluation compared changes in retired user instructions
with changes in user plus kernel cycles per request, by the published median of placement
medians. It was not blind: some trend outcomes were already known. It scored only resolved
rows: 16 workload pairs from five historical comparisons
under `evidence/trend-2026-12-03`, `evidence/own-http1-cycles` and
`evidence/own-http1-on-off-2361`. The mean absolute error was 5.59 percentage points with
equal weight per resolved workload pair and 3.87 with equal weight per change. Five of 16
were within 0.3 points, and 1 of 9 whose cycles moved by more than 1% in either direction
had the wrong sign. The deep pipeline in `evidence/own-http1-cycles` missed by 61.04
points, 68% of the summed absolute error; the long header read +8.08% instructions against
-4.98% cycles; and the ordinary pipeline missed by 3.01 points. Two rows happened to agree
within 0.01 points on total cycles, not on user cycles. In the trend's `run/unstaged-gated`
(`380ead3e1` against `907da923b`), user instructions changed -1.255%, user cycles -3.313%
and kernel cycles -0.313%. For `on-post-page/page-gated`, which switched the HTTP/1.1
connection (`0bcb3138c` against `2f8984ddc`), the changes were -3.170%, -5.826% and -1.577%,
respectively. The user and kernel contributions put the total near the instruction change
in each case, though instructions missed user cycles by 2.06 and 2.66 points. The
switch-on `own-http1-on-browser/pagebrowser-gated` (`9373ed7e7` against `347015282`)
missed total cycles by 3.48 points. These archives have no handler-only case:
the agreements do not support the bet about counted changes, and the comparisons give no
evidence about the other measured kinds. In the four same-code A/A pilots under
`evidence/placement-noise-c9f3d7c90`, the standard deviation across placement medians was
0.0013% to 0.0039% for user instructions, against 1.38% to 2.15% for cycles and 2.83% to
3.43% for user L1 instruction-cache misses);
measured (the
request-body placement run took 13 hours 33 minutes of a dedicated host; in its
base-against-base pilots, under `evidence/own-http1-bodies-2277`, placement medians had a
standard deviation of 1.23% to 1.73%, and the fit above, a model of those pilots whose
shares are estimates, not measured causes, puts most of that in turn-to-turn noise for a
bodyless `GET` and a fixed-length `POST`, and leaves sixteen pipelined requests
undecided); measured (one hosted
self-comparison on 2026-11-28: across six readings per case on one runner, live growth
spanned 0, 0 and 2,048 bytes, all within 16,384 bytes; this does not bound variation on
other runners; nine local runs of each of the six idle readings on each of two binaries on
2026-12-18, base `f357a37284` and `8a3da400ab`, which gives idle buffers up past 6 seconds,
whose live growth spanned 0 in five readings and 8,192 bytes in the sixth on each; the kit's
repeats as its page records them, 30 counts of one
binary in each of 13 rows on one 16-CPU host, for which the page names no commit, five
builds of `c9666dc96` in five directories, and, by a review of the kit's pull request, 24
and 22 counts of four cases on a slower, loaded machine, none taken again here; four runs
of the hosted job, on 4-CPU runners of three CPU models, with the same crates on both
builds, where the six counts a job of each of 13 rows spanned at most 1 instruction but
for one row of one run, `get`'s 3 of a budget of 91, and
the six runs a job of each idle reading 0 to 4 bytes a connection; head's median idle
growth over base's by 4,096, 8,192 and 12,288 bytes over 5,000 connections in three pull
requests, read from four hosted jobs' logs and, for one reading of 4,096 and the one of
12,288, given by two descriptions of another host and not read from a log; the
default band and the estimate of a reading across placements, which are
[design Choice 72](072-placement-runs.md)'s; and the four trend runs in the review
above, kept under `evidence/trend-2026-11-26`, `evidence/trend-2026-12-03`,
`evidence/trend-2026-12-10` and `evidence/trend-2026-12-14`. The last two read
`940e4df7f` and `0b961beb8` respectively against `v0.3.2`, the last also comparing
those heads directly on `unstaged`); measured
([#2431 Count a protocol switch and a close, one connection a request, in the request-cost kit](https://github.com/corten-run/corten/pull/2431):
two earlier local runs of the four turnover rows of the hosted plan, three instruction windows a row
on each side and one checksum per run. On `fa9146420`, the two sides' medians differed by
8, 6, 2 and 10 instructions a request for `switch`, `switch-own`, `close` and `close-own`,
respectively, at most 0.039%. The head's three `close` windows spanned 0.1377% of their
median, more than a quarter of the +0.5% budget (0.125%); a single window did not resolve it.
Five replacement `close-own` windows on that binary spanned 0.052%. On
[the fetched main revision](https://github.com/corten-run/corten/commit/04cfdc13cd1787eb9329651e4327233420f9a86f),
the median differences were 6, 1, 5 and 12 instructions a request in the same order, at most
0.047%. On the same main revision with the final kit, the local hosted subset measured
head less base medians of -8, -16, -3 and +17 instructions a request, at most 0.067% of
the base count. Forty earlier paced allocation readings on main and the historical
switches revision matched exactly within each case and binary. Eight further paced
readings, one per case and binary, matched those totals with every serving-thread
allocator function at a whole number of calls per request. Eight unpaced controls
instead added one or two `realloc` calls and were refused; the final kit's hosted subset
also measured equal allocation totals on both sides. Hosted runs
[46338915163](https://github.com/corten-run/corten/actions/runs/46338915163) on `c21cbd8d4`
and [46344582159](https://github.com/corten-run/corten/actions/runs/46344582159) on `1d1feff61`,
the latter with the serving-thread refusal rule, each measured eight paced allocation
windows of one binary: `close` 26,000, `switch` 40,000, `close-own` 23,000 and `switch-own`
46,000 calls in 1,000 requests each, on both sides. Every aggregate function count was a
whole multiple. No turnover reading was refused or retried. Sixteen measured windows of
one binary with no refusals do not rule out refusal rates below that order or describe a
distribution. The earlier two separate builds of `304b5841d`, three windows a row in each run,
differed by up to 17 instructions in `switch-own` (0.04% in that row), within the
build-directory differences observed above. The separate builds were not shown to be one
binary. Historically, `switch` on both revisions and `close-own` on the switches build
spanned 0.053% to 0.066% over three windows a case. The historical follow-up reported
about 0.13% over five `close-own` windows on the switches build and attributed the spread
to serving-thread I/O readiness and timer polling with all watches freed. Its raw windows
and checksum were not recorded. These are observed repeats on those setups, not bounds);
reasoned (a bound inside the default band does
not decide, so for a change this small the only cycles reading was across placements; a
kept-connection count of one binary repeated within 4 in 18,987, so a rise of 0.5% is not
that repeat spread, which says nothing of two commits (the bet above); callgrind counts
user-space instructions, so the kernel, lock contention, waits and caches are not in the
count, nor are other threads for kept connections; one idle figure a run
cannot be told from another of the same binary, so a rise is read against base's own
runs; 8 bytes more a connection is 40,000 bytes over the gate's 5,000 connections, over
twice the four pages, so the floor still sees a field a connection keeps, which is
arithmetic no run has read, resident memory moving by the allocator's size classes and
not by a field's bytes; and a count attributes a cost to one pull request where a reading of `main` against
a release cannot, so the count informs the PR decision and the trend informs the release); reasoned, historical (a server
never ran the code behind `App::own_http1` unless the app opted in, while the switch was off
by default: the premise of the exception for that code, which no longer holds and no longer
decides a change now that the switch is the default); bet (untested, and what the maintainer's decision of 2026-11-29 leaves unmeasured: a pull
request whose only decided miss is an idle reading by resident growth, and whose live-byte
medians are unchanged, would not miss the margin of a placement run); measured (one native trace a case of
one release probe gave exactly 1,000 `epoll_wait`, 1,000 `recvfrom` and 1,000 `sendto`
in 1,000 requests for `get`, `post` and `get-10-own`, recorded in
[#3211 Report syscall totals by name per Request Cost case](https://github.com/corten-run/corten/pull/3211));
measured (on one 32-CPU Linux host, `syscalls.mjs` on the hosted probes of
[#3310 Recover document and navigation instructions without dropping output-aware scope](https://github.com/corten-run/corten/pull/3310),
base `fa21a248b` and head `1a5d029ee`: three base-and-head runs and three of head alone,
every case 3,000 calls; 31 runs of head with two busy loops on the probe's CPU read 3,000 or
3,001, the extra call the clock thread's `clock_nanosleep`); bet (a hosted runner's
timing calls stay well under 10 in 1,000 requests, which no repeated hosted trace has read); value (Fast, and proven
fast: a claim has the number that can see it behind it, instructions where a count sees
the change and cycles where only cycles do, README Values; correctness, security,
privacy and reliability come before performance).

Revisit when: the trend's A/As miss the resolution target in [Choice 72](072-placement-runs.md);
a change that kept an atomic's operations, and so ran no two-worker reading, is
later shown by one to cost +1% or more of cycles; a placement comparison of a merged compatible
lock refresh against its base, run after a trend row rises, shows the refresh cost +1% or more
of cycles in a case;
two native traces of one binary differ by 10 or more calls in 1,000
requests in a case, or a measured comparison shows a change with flat instructions,
allocations and syscalls but a usable-byte rise costing at least +1% of cycles; the
prospective simulator gets the sign wrong where measured user cycles
move by more than 1%, or does not improve over instructions alone on held-out readings;
leave it report-only. The previous-head comparison ran by the fourth row, so the temporary
pilot-sized +1% fallback for new plans did not take effect. Revisit the margin when the
row-over-row lower bound is above +0.5% two weeks running, a bisect cannot isolate a
flagged step, or a flagged step is
traced to a counted pull request whose count stayed inside the budget (then add the weekly
audit of a counted pull request back). Add a JSON, POST, pipelined or compressed workload
to the standing run when a cost on that path reaches a release after its counts passed.
Keep a per-merge series when a diffuse drift cannot be traced from the recorded
pull-request tables, and a release-relative line when a decision is shown to have needed it.
If more than about 10% of counted pull requests need the future reach-map exception, fix
the noisy case instead of relying on it. The reach-map signal requires its named follow-up
before it can be observed. Also revisit when a fix accepted with a performance
cost is later shown to regress paths not identified in its review or to cost materially more
than the decision allowed for;
the kit's counts for a patch from a release tag, taken under
[releasing.md](../releasing.md#readiness-checkpoints), are more than 2% over the last release
in a case (four instruction budgets, a proposal as the budget is), or the probe does not
build against that tag and the counts cannot be taken;
further hosted same-binary readings across runner and allocator versions establish a
tighter floor for live bytes; do not use the historical resident-span model to set it;
a change frees memory on a timer that can fire during the kit's idle reading, as the freeing
of idle buffers once did, so one binary's runs differ by what it frees;
a change shown to hold memory a connection keeps passes the idle rule under the four
pages, so the floor hides a real cost; a comparison of two binaries fails on live
bytes alone with no retained memory accounted for: check what the counter and workload
measured before changing the floor; a run explains the page-sized differences in the
historical resident readings, whose cause was not established;
a change that merged counted is later read, by the trend or by any reading
across placements, to cost a request more than +1% of its cycles, so the list misses a kind
or the budget is too wide; the trend moves past its threshold with every change since the
last release counted inside the budget; the same workload has a
lower bound above zero in the trend's release comparison for two releases in a row (`plain`
had one on 2026-12-30; an unread comparison neither counts nor starts the count again, and
one row with such a bound is enough for its release), to reconsider +2% against what they add up to; another row
leaves the same workload unread, or one row leaves all workloads unread, so check what accumulated costs the trend misses
(`plain` went unread against the release on 2026-12-03 and against the previous head
on 2026-12-14, `unstaged` against the release on 2026-12-30, and `plain` against it on
2026-12-31, reviewed above);
a release from `main` ships without a candidate trend record that meets the release policy,
so the release guard is missing; a future
no test sizes is found to have grown under a counted change; repeats of one binary differ
by more than a quarter of the budget in a kept-connection case, or the medians of three
windows do in a turnover case (single turnover windows already do, under Stands on), so a
count no longer resolves it; a placement
run read on the kit's probe shows what a few tens of instructions between two commits are
worth (the three read on it under [Choice 78](078-own-http1.md) declared no recorded
spread, and none was planned to answer that); an explicit two-set reading counts one binary more than
a quarter of the budget apart in a case, comparing medians of three windows for a turnover
case, which fails no job and means its count no longer resolves the budget there (two binaries
of the same crates that differ so are where the
code was placed, which a count cannot tell from a change); after its retry, the hosted job
refuses a turnover allocation reading because an allocator function's calls on the serving
thread or across all threads are not a whole multiple of the requests counted on a change
that did not touch allocation; two accepted readings of one turnover case on one binary differ in an
allocation total; an explicit two-set reading finds a rise in idle allocator live growth
between identical probes. The report does not apply a comparison verdict to one binary;
it shows what the rule would have read. That shows the runner reading more than the floor allows, which
a change of two binaries is held to (under the earlier resident-memory rule, the first run of
[#2245 Say the request-cost check is required on main, pass one binary uncompared, and report ambiguous build exits](https://github.com/corten-run/corten/pull/2245),
of one binary, read before any byte 16,384 resident bytes over base's with 16,384 allowed, at
the floor and not over it; in the resident-memory simulations, three runs a build drawn from
one distribution read a rise in about one comparison in twelve by unrounded figures and base's span alone, in about one in seventeen by
growths in 4,096-byte pages and base's span alone, in about one in nineteen by those
growths with one page allowed, and in about one in 260 with the four pages now allowed,
on the same draws, at a spread of 1.5 bytes a
connection, and in about one in 30 with one page and one in 140 with four at a spread
for each reading fitted to base's spans in nine hosted runs, each simulated by the kit's
`idle-model.mjs`, not a rate seen on runners, which the rule's idle statistic was
not chosen against); a job comes to tell the kinds a count cannot judge
from a diff, so the line says nothing the job does not know and can be dropped; or a reading
across placements comes to cost what a count does, so cycles can be asked of every change;
a stand-in for a cycle reading, declared before its run, meets bars for signed accuracy
and repeatability set before the run and accepted by the review that reopens this Choice.
Fix the candidate and its scoring method before reading any evaluation pair, and keep
those pairs separate from any used to select or tune the candidate. On independent pairs that
include connection and transport changes and are read across placements, its error must
be no larger than the placement reading's own error, estimated independently. Until then
the measured kinds still require their cycle reading, across placements where the measured
way calls for them;
or a later reading finds a regression attributable to code counted under the former
switch-on exception, when those counts can help trace the cause; or the request-cost kit
stops exercising the native connection in the cases that cover it, so changes on that path
become the fifth kind again; or a pull request counted
under the decision of 2026-11-29 on misses by resident growth is later read in cycles and
is a decided miss of the margin.

Last checked: 2026-12-31, the second unread `plain` against the pilot and gated reports of the
run at `28736569e` (tag `evidence/trend-2026-12-31`);
2026-12-30, the first rise against the gated reports of the run at
`60b9ea013` (tag `evidence/trend-2026-12-30`);
2026-12-31, the trend sizing decision at `2c33ee2ddc` against the ten archived rows
through `evidence/trend-2026-12-31`, including both pairs where run;
2026-12-24, the eight-row review against the gated `results/report.json` files at
`233a98025`, `915a31553`, `87f0dea01` and `8b7e1f32e`, with no new run for it;
2026-12-18, the exception for a change that keeps an atomic's operations, read
against the stream reservation in `crates/corten/src/compress.rs` at `1609f40bcf` and #3446's
count of room left, which keeps its one compare-and-swap loop and one release. No new run;
2026-12-18, the spans of one binary's idle readings with the freeing of idle buffers at
`8a3da400ab` and on its base `f357a37284`, as above;
2026-12-16, the workspace lock and `crates/corten/Cargo.toml` at
`bc8818d14f` against the held Tokio, http and jiff releases in
[#2554 Cargo.lock and ten benchmark locks still build hyper 1.12.0, zstd 1.5.7 and 13 other crates past the 3-day publish age: #2017 closed with only the pin-project refresh](https://github.com/corten-run/corten/issues/2554),
and the [standing trend](../../bench/placement/trend/README.md) and its plan at that commit;
2026-12-14, the executable hash in `page.rs` at `6f26e38d89`, the
[answer fixtures](../../bench/placement/answers.test.mjs) for exact shell tag bytes and
key stability on one server, and the
[trend fixtures](../../bench/placement/trend.test.mjs) for separate recorded differences
and refusal of a changed placement, without a new placement run;
2026-12-14, the four-row review against the gated `results/report.json`
files at `d4a002f34`, `d970c2478`, `a541d90c3` and `37f18cf8e`, including the last
run's `previous-head/unstaged-gated` report and its separate `plain` answer check
for `940e4df7f` against candidate `0b961beb8`;
2026-12-14, the trend's run-time estimate and Request Cost's case list at
`902069fc4b`, and the native syscall traces under Stands on, of probes `fa21a248b`
and `1a5d029ee` with strace 6.19; 2026-12-12, the release-probe trace recorded in
[#3211 Report syscall totals by name per Request Cost case](https://github.com/corten-run/corten/pull/3211), at
`1a8092cb17`; 2026-12-13,
`parked-upload-task/v2` at `b95e1c3ba`, which also refuses a
timer arm or last write outside the task's polls and a split or retried reply, read the
[PR's identical base and head probe](https://github.com/corten-run/corten/actions/runs/49141403824)
(`sha256:3e98f3c5215dfeb49982b66e984832420ba7bdc5656d17132392df8fbd6936fe`) as three
successive pairs of three-window medians on each of four hosted runners. Second minus
first, instructions per connection:
[Intel Xeon Platinum 8370C](https://github.com/corten-run/corten/actions/runs/49149747474/job/151193675604)
-1, -1, +1 (sample standard deviation 1.15),
[AMD EPYC 7763](https://github.com/corten-run/corten/actions/runs/49149747474/job/151193675665)
0, +1, 0 (0.58),
[AMD EPYC 7763](https://github.com/corten-run/corten/actions/runs/49149747474/job/151193675240)
0, +1, 0 (0.58) and
[AMD EPYC 7763](https://github.com/corten-run/corten/actions/runs/49149747474/job/151193675689)
-1, 0, -1 (0.58), against 131 allowed. Observations on one runner each, not bounds;
2026-12-13, `parked-upload-task/v1` at `9f7090ebd`, the
[same head probe](https://github.com/corten-run/corten/actions/runs/49134952284)
(`sha256:f8185b07489edc1eb51833d22bb1b4949a6559205e21b9ddf653afc26ca9dad9`),
three successive pairs of three-window medians on each hosted runner.
Second minus first, instructions per connection:
[Intel Xeon Platinum 8370C](https://github.com/corten-run/corten/actions/runs/49140476622/job/151163982289)
+1, 0, +1 (sample standard deviation 0.58) and
[AMD EPYC 7763](https://github.com/corten-run/corten/actions/runs/49140476622/job/151163982556)
-1, +1, 0 (1.00), against 132 allowed. These are observations on one runner each,
not bounds or a comparison of server versions;
2026-12-12, fixture-checked `533e95a21` for matched previous-head plans, unread
cases, the strict +0.5% boundary and same-head rows that leave earlier readings intact, without
a PMU run;
2026-12-11, checked the standing row's scope on `ac299f4fc8` against release
readiness and the archived margin replay in [Choice 72](072-placement-runs.md);
2026-12-11, the local Linux `parked-upload-reset/v5` check, one probe binary read by two kits:
the v4 kit at `8acda93d09`, with jemalloc's timed purging on, refused one window in four at a
serving-thread `futex` the clock thread's `madvise` purge woke, and the v5 kit at
`16be1e676e`, which turns that purging off for this case on both sides, refused none of 12
consecutive windows. Six allocation windows measured 37,000 allocations
and 35,000 frees per 1,000 counted connections and six instruction windows spanned 0.019%. It
isolates the reset sequence from allocator reclamation production can pay, so it is a
same-build check, not a server-cost comparison with v4, which stays as recorded below;
2026-12-11, the local Linux `parked-upload-reset/v4` check at `65d78f74`.
Three instruction windows measured 44,648.692 / 44,665.910 / 44,649.012 instructions per
counted connection. One allocation window measured 37,000 allocations and 35,000 frees
per 1,000 counted connections. All four windows verified all 240 warm and 1,000 counted
connections. The [hosted check at `5c18f043e`](https://github.com/corten-run/corten/actions/runs/48806237123/job/150092267278)
refused both readings: Valgrind printed 133143986186 for `setsockopt` descriptor `10`.
Its low 32 bits are `10`. The kernel does not use the upper bits for an `int` argument.
The witness now compares the 32-bit slots at their ABI width, without truncating pointers
or `size_t` lengths. The local figures are a same-build check, not a
paired cost comparison. It does not replace the within-build inconclusive rule above or
change the +0.5% budget;
2026-12-10, the earlier upload-reset check using probe `4986f1b30` and Valgrind
3.26.0. Three local windows on one build spanned 568 total instructions a request. In a
separate four-pair comparison, the ordinary windows spanned about 20 and those waiting
for server-side close about 74. That does not resolve what varied on the hosted runner;
2026-12-10, the third trend row at `940e4df7f` against `v0.3.2`, checked
against its two gated reports. No workload was unread or past the threshold, and the table
then had three rows, so the trend conditions above did not reopen the decision;
2026-12-08, the request-cost kit's native-only mode at `211d98fd0` keeps every reading slot
and uses a native wire oracle on both probes. 2026-12-06, the preceding entry-only parked-FIN fixture at `ecff0ec522`:
one [hosted Request Cost job](https://github.com/corten-run/corten/actions/runs/47608763914/job/145953360332)
reused identical binaries and reported 10 to 22 instructions of spread in the four refusal
rows. All twelve instruction and four allocation windows recorded 1,240 serial sockets, and
every allocation window recorded 9,000 serving allocations and 9,000 serving frees per
1,000 counted sockets. The completed-poll fixture on Linux with Valgrind 3.24.0
and the probe from `2f4ea4e1b` recorded 8 to 34 instructions of spread in the same
four rows, the same socket totals, and 9,000 allocations and frees in each allocation
window. These check single-binary repeatability, not independent builds or cycles;
2026-11-29, the allocation receipts, tables and verdicts of hosted runs
[46338915163](https://github.com/corten-run/corten/actions/runs/46338915163) on `c21cbd8d4`
and [46344582159](https://github.com/corten-run/corten/actions/runs/46344582159) on `1d1feff61`,
the final local run of the hosted subset and the paced and unpaced turnover allocation
windows with the kit at `945f8d14f`, the earlier turnover
repeatability and clock-call evidence with the kit at `ee60c2d2a` in the local Linux runs
above, the first local repeats with the kit at
`0be36e6a8`, and the separate-build evidence with the earlier kit at `11b3ad5d0`; 2026-11-28, the measured-way rules at `d3630d9d9` compared with
the affected refusal and ordinary control evidence reported in
[#2358 Drop a refused error page's ETag when the request observed a submit key](https://github.com/corten-run/corten/pull/2358)
(not a cycle measurement); 2026-11-25, the kit's page read at `3eb752d8e` for its repeats and its builds
in five directories (taken on `c9666dc96`, not taken again), and
[design Choice 72](072-placement-runs.md) read at `9e209a32f` for the default band, the
hours a reading across placements takes, the fourth run's 0.5% and the first run's reading
of the kept answer's change; 2026-11-25, `crates` searched at `9e209a32f` for a test that
sizes a future (`size_of_val`), `staged_page_future_sizes` alone found; 2026-11-26, the
hosted job's runs on `651d61f71`, `28d9af174` and `20960f56d` against `1bef46229` and on
`1df3829c6` against `aa526350f`, each with its base's crates (valgrind 3.26.0, rustc
1.100.0): 62 runs of the kit each, none refused, in jobs of 4 minutes 7 seconds to
5 minutes 46, read from their summaries and their logs; 2026-11-26, the
trend's plan resolved with the last release at `a833b4e3e` (the tag `v0.2.0`) and `main` at
`28cdc5bc7`, in a Debian 13 container the placement kit's `setup.sh` prepared (the date is
that run's, in UTC): the kit's example probe built on both sides with the plan's toolchain
and build command, `unstaged` answered the same on both, and `plain` differed in its
`corten-shell` header, the script hash of its policy and its body, 6,124 bytes on each,
all of it in a dry run of the trend's command with a stand-in for `perf`, which reads
nothing, no run having been made; 2026-11-26, that dry run made again with `main` at
`aa526350f` and the command as it reads after its first review: both sides built, the
same difference on `plain` and none on `unstaged`, and each of the 36 placements answered
with the bodies the check had recorded for its sides, by their digests; 2026-11-27 (UTC),
the trend's first run, `main` at `056aba61c` against `v0.2.0`, read from its tag at
`d4a002f34` (`evidence/trend-2026-11-26`): `run.out`, `run.started`, `run.ended`,
`run.exit`, `run/row.md`, `run/plan.json` and each part's `results/report.json`, the
change's and the A/A's cycles, user and kernel, as recorded and with the labels swapped,
each K and the pilot it was sized from, and each side's aligned sections and second pads,
none in any part; 2026-11-27, the kit's cases with `App::own_http1` on at `8c4957bea`,
against `2f8984ddc`: the kit's existing rows with the kit before them, at `2f8984ddc`, and
after, on one host, every answer the same byte for byte, every allocation the same and
every median of instructions within 1, which its three counts span; 2026-11-27 (UTC),
the hosted job's log on `f3df7acb5` against `2f8984ddc`: switch-off idle memory before any
byte, 13,295,616 against 13,275,136 bytes over 5,000 connections, 20,480 over, against
4,096 allowed on that branch and 16,384 at `main`'s later floor;
2026-11-27, for the threshold's ruling, the trend's page and plan read at
`e733f3d88` (the first row and `threshold`, 0.02) and the first run's A/A bounds read again
from its tag at `d4a002f34` (`evidence/trend-2026-11-26`), in each gated part's
`results/report.json`: +0.62% and +0.31% on `plain`, +0.47% and +0.61% on `unstaged`,
cycles, user and kernel, as recorded and with the labels swapped; 2026-11-27, for the idle
floor, the hosted job's logs of runs 45925331794 against `0ccda3bc9`, 45924526246 against
`cbca34579`, 45931927301 against `e8734f929` and 45951160493 against `e87ad02da` (valgrind
3.26.0, rustc 1.100.0), each read for every idle run's growth, base's span and what the
rule allowed, with five more runs of the first pull request for how far base's own three
are apart (0 to 40,960 bytes in the nine), and the three descriptions read for the two
readings of another host and for the readings at other numbers of connections, none of
which was read from a log or taken again; 2026-11-27, the model of the idle rule, written
again from the words of the description that first gave it and kept as
`bench/request-cost/idle-model.mjs` at `3603a9856`, run on Node 24.22.1, 1,000,000 jobs
at each of seeds 1 and 2: each earlier figure again within 0.12 of a point (the farthest
15.18% of jobs with one page at seed 1, where the kit's page gives 15.3%), and 0.38% of
comparisons and 1.13% and 1.12% of jobs with four pages allowed; 2026-11-27, that script
at `3603a9856` run so again (Node 24.22.1, the same jobs and seeds) with a standard
deviation of 0.81, 0.54 and 2.2 bytes a connection for the three readings, fitted to
base's mean span of three in the nine hosted logs read for the floor (6,827 bytes after
one request, 4,551 after three of a browser's requests, 18,660 before any byte), 0.71%
of comparisons and 2.14% of jobs with four pages at both seeds, and 3.35% and 9.79%, and
3.37% and 9.87%, with one; 2026-11-27, for the check made required,
`.github/workflows/request-cost.yml`, `scripts/benchmark-scope.mjs`,
`bench/request-cost/compare.mjs` and the kit's page read at `4fd6fd348` for what the job
passes and fails: it passes, uncounted, a pull request that changes nothing the probe is
built from or counted with, passes one declared measured whatever its counts, its verdict
failing that one only when the probe does not build against head, reads
the description from the event its run was started by, and is started by a pull request
opened, pushed to or reopened and not by an edit, with a token that reads and no secret, so
a fork's pull request runs it as any other, once a first-time contributor's run is approved
as every workflow's is; 2026-11-27, for the required check's rulings, the log of hosted run
46060985339 on `969ac34e4`, whose two probes printed one checksum and whose reading before
any byte was 16,384 bytes over base's with 16,384 allowed, and `job.sh` and `build.sh` read
at `969ac34e4` for what a checksum covers: the probe's binary alone, built from each side's
crates in one directory, the scripts that run it being the checkout's for both sides;
2026-11-27, for the allocator observer, the kit's page at `cb6cce8d3` and the control reported in
[#2272 Report allocator live bytes beside resident growth in the request-cost idle reading](https://github.com/corten-run/corten/pull/2272):
six alternating local runs of one release binary over 5,000 connections, three per mode.
Resident growth with the observer off was 62,820,352, 62,816,256 and 62,828,544 bytes.
With it on, it was 62,812,160, 62,812,160 and 62,816,256 bytes. That is 1 to 3 pages lower
(8,192 bytes by the medians), not evidence that the shift is equal across builds;
2026-11-28, for the live-byte floor, the [hosted calibration log](https://github.com/corten-run/corten/actions/runs/46129076580/job/140930069470) at `60f95c44b`:
both builds had the same binary checksum and the job recorded all 18 readings;
2026-11-29, for misses by resident growth, the maintainer's decision as recorded on #2233
and that pull request's readings. The two historical misses, each named with its head in
that record and both before any byte: 278,528 bytes of resident growth over base's against
86,016 allowed with the switch off, and 49,152 against 40,960 with it on, under the rule
then in force. And, apart from those, the
[hosted count](https://github.com/corten-run/corten/actions/runs/46238816375/job/141270746227)
of its later head against `371e7aea5`, whose six idle readings each had equal medians of
allocator live growth on the two sides; 2026-11-30, the maintainer's decision for code
that runs only with the switch on, linked above, read against the rule at `c9f3d7c90`, and
the `own-http1-bodies` plan ([Choice 78](078-own-http1.md)): the per-pair counts of its
three pilots of its base, `ace12e5c2`, against itself (`own-http1-bodies-2277/own-http1-bodies/run/get-pilot`,
`post-pilot` and `pipeline-pilot` under `evidence/own-http1-bodies-2277`) read again for the
spread and the fit above, and its runner's `log/status` there for the duration, from
2026-11-29T15:51:27Z to 2026-11-30T05:24:05Z (no new run); 2026-12-02, reopened by the
change that makes `App::own_http1` the default, which takes away the premise of the
exception for code only the switch ran: that exception and its premise marked historical,
and Pull requests, item 2.1, read at `461484726` and as this change leaves it, for holding a
change to either connection to its whole list (no new run);
2026-12-03, the second trend row and its evidence at `d970c2478` (`evidence/trend-2026-12-03`):
the run and dry run exits, times, resolved plan, `plain` pilot and sizing refusal,
the answer difference and the `unstaged` gated report's recorded change and both directions
of its A/A. The run was not repeated;
2026-12-05, the former switch-on exception and the default reading at `3064be1fda` read
against the maintainer's waiver in [Choice 78](078-own-http1.md). The exception stays
historical and the counted and measured rules still apply to both connections. No new run;
2026-12-07, the instruction-versus-cycle calibration above, using the archived medians at
`d970c2478`, `98c1618aa` and `4ef809bf6` and the A/A pilots at `115e9e7ca`.
