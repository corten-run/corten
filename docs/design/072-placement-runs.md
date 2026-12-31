# <a id="choice-placement-runs"></a>**New measured pull requests read affected workloads across a fixed number of placements, with their own A/A.**

[Back to the design index](../design.md#choices)

See
[Pull requests, item 2](../../CONTRIBUTING.md#fixed-placement-gates) for the decision rule and
[Choice 76](076-counted-or-measured.md) for which changes owe it. The legacy single-build
and pilot rules below still govern already declared readings, including their binding
misses. The standing trend keeps its +1% A/A but no longer runs a pilot. The former
[Choice 78](078-own-http1.md) waiver stays with that historical reading.

**Standing trend, 2026-12-31.** Fix K at 69 for `plain` and 49 for `unstaged`, for both the
A/A and the change. These are not PR classes. Keep R = 8 and the three-second turns.
Print the same-run A/A's eligibility checks for review. Only its bounds decide resolution:
both must be below +1%.

The ten tags from `evidence/trend-2026-11-26` through `evidence/trend-2026-12-31` hold
31 pilots, including three ineligible ones, and 28 gated A/As, counting both pairs. Read
the two cycle medians per placement from each report, in placement index order. Only the
first two tags also contain raw counts. Their 514 A/A placements give the same medians.
The fit checks kept both models (normal and smoothed). For each spread take the first K at
which neither model misses resolution more than 10,000 times in 200,000 draws, seed 1983.
Then check the largest such K against *every* spread again: the bound's rank changes in
steps, so a larger K need not pass.

| Workload | Pilots | Largest first pass, pilots | Gated A/As | Largest first pass, gates | Worst modelled miss at chosen K, pilots / gates |
| --- | ---: | ---: | ---: | ---: | ---: |
| `plain` | 15 | 62 | 13 | 69 | 3.14% / 4.41% |
| `unstaged` | 16 | 37 | 15 | 49 | 1.25% / 4.49% |

At the pilot maxima (62 and 37), two gated spreads per workload missed the sizing rule.
At 69 and 49 none did. All 28 measured A/As resolved at their original K. Taking the
first 69 or 49 placements in run order, all 31 pilots resolve too. Neither check measures
what a longer gated run would have read. The counts are an in-sample estimate: the same
spreads set K and test it. A noisier host can still leave a workload unread.

The ten release pairs averaged 6.49 hours of turns from start to last placement in the
logs, including pilots. At each workload's gated seconds per placement (pilot's when
there was no gate), the estimate for 236 placements is 5.11 hours per pair. Keeping pilots
and using these counts only after a veto would take an estimated 7.32 hours and keep
two ways to size a run.

We give up sizing on the day's host and the only binding screen for dependence,
drift and an off-center A/A. The old rule tested the pilot, not the gated A/A.
Replaying those checks on the 28 gated A/As flags five (18%): three on the zero
check, one on lag-1 correlation and one on run order. All five resolved. That share
is close to the estimate for chance alone in [Choice 76](076-counted-or-measured.md);
it does not tell us which warnings were chance. A reading can count despite any of
them. Review the diagnostics: dependence can make the nominal rank less reliable.

**Fixed PR classes.** Classify the work the measured request actually does. `ordinary`
covers short nonwaiting requests served without pipelining or Brotli generation, including
plain pages, GET and POST API work. `pipeline` covers multiple requests sent before reading
their replies. `delay` covers a workload that intentionally waits or yields on the request
path. `brotli` covers responses compressed on the measured path with Brotli, not a hit that
sends already compressed bytes. Use the largest K among applicable classes; review checks
that the closest class is credible. If none covers the workload, record no reading and
return to the maintainer. The table is fixed for these class names; a future change must
select new names so old plans keep their K.

| Plan's `K` | Fixed placements per comparison | Eligible R = 4 pilots in cohort | Largest simulated A/A failure count of 200,000 at K | Estimated paired turn time |
| --- | ---: | ---: | ---: | ---: |
| `ordinary` | 23 | 22 of 31 archived, one archived at R = 8 | 6,641 | 30–31 min |
| `pipeline` | 33 | 6 of 6 | 9,023 | 43–44 min |
| `delay` | 51 | 2 of 3 | 9,614 | 67 min |
| `brotli` | 80 | 5 of 6 | 9,411 | 106–107 min |

To size each cohort, replay eligible R = 4 pilots with the same seeded normal (when kept)
and smoothed models below, using +2% instead of +1% in both A/A directions. Take the largest
of the pilots' first passing K values and check that exact K on every pilot in the cohort;
every retained model must have at most 10,000 failing draws in 200,000 (seed 1983). This
is an in-sample sizing estimate, not a held-out failure rate. Ineligible pilots contribute
no size. The turns estimate uses twice the observed mean seconds per pilot placement for
the change and its same-run A/A, excluding builds and verification. The new gate retains
the matched change and A/A, the checks on their turns and answers, and the same one-sided
nominal 95% rank. Both A/A bounds must be strictly below +2% at the chosen K; an A/A that
does not resolve stays not passed. At most one retry is allowed. Declare the retry before
the first plan's first turn. Run it only when the first run is complete and its A/A reads
`not resolved`; an incomplete run goes to the maintainer. No new pilot or downgrade to
counted clears it. A CPU win still needs the separately declared reduction bound as well as
the two A/A lower bounds. A short run's
confidence interval cannot reliably distinguish each individual +1% regression.

**Shuffled link order.** `ordinary-shuffled`, `pipeline-shuffled` and `delay-shuffled` read
the same classes across placements that differ in link order as well as in pad, and are
the classes a new plan (`"plan": 2`) declares. A plan 2 reads `ordinary`, `pipeline` or
`delay`, the classes of pads alone, only where a side has code aligned beyond 16 bytes,
which takes a second pad that a shuffled order would move: the kit stops such a plan before
any placement is linked, and refuses its results, where neither side's record of its
unpadded link has such code. A plan declared before these classes (`"plan": 1`) keeps the
class it declared, and a decided reading stands under the class it was read with; a fixed
class's report says which link order its reading used. Separately, the maintainer decided,
in the campaign conversation on 2026-12-15, to read
[#3360 Give each per-core worker its own route table, and stop planned reads writing shared counts](https://github.com/corten-run/corten/pull/3360)
again under this kit when it ships; that is a decision for that pull request, not a rule
for others. A placement is a pad and a link order: the pad first, then every `.text.*`
input section in LLD's `--shuffle-sections` order for a seed taken from the workload's seed
and the pad's size. Base and head at one pad share that seed, and the A/A's two sides never
do; a seed orders a side's own list of `.text.*` sections, so base and head get one order
only when their lists match, and any change to the list (a section added, removed or
renamed) gives them unrelated orders. Each link is reproduced from the plan alone (the kit
links each twice and refuses two that differ). Brotli has no shuffled class: no shuffled
Brotli run has been made to check one, and the model below asks K = 113 for it (170 for a
retry), about 150 minutes of turns by its class's estimate, so it keeps K = 80 with pads
alone until one is.

| Plan's `K` | Fixed placements per comparison | Predeclared retry | Implied spread of the class above | With the order's spread | Estimated paired turn time |
| --- | ---: | ---: | ---: | ---: | ---: |
| `ordinary-shuffled` | 53 | 80 | 2.04% | 3.15% | 69–71 min |
| `pipeline-shuffled` | 62 | 93 | 2.42% | 3.41% | 81–83 min |
| `delay-shuffled` | 82 | 123 | 3.08% | 3.91% | 108 min |

The arithmetic, under the normal model above (200,000 draws, seed 1983, at most 10,000
failing A/As at +2%): a class's K passes up to a placement-median spread s_K (the largest
spread its K passes: 23 at 2.04%, 33 at 2.42%, 51 at 3.08%). A pad keeps every function's
neighbours, so the class spreads hold none of the spread a link order adds, s_order. K is
sized for the A/A, which must resolve, and whose two sides each carry an order of their own:
its spread is taken as sqrt(s_K² + s_order²), with s_order the spread two independent orders
add, and the smallest K the same model passes at it is the table's. s_order is 2.40%,
sqrt(2) × 1.70%, from 12 shuffle seeds of one pair: each side's per-seed medians spread
1.76% (base) and 1.50% (head), 1.70% and 1.43% once each seed's own three-pair noise (0.8% a
pair) is taken out, and the larger is taken for both sides. That the change's spread is no
wider than the A/A's is a bet (Stands on), and the relink K is sized from contradicts it: on
#3360's pair the per-seed change medians spread 3.02%, wider than the 2.40% K is sized at,
because base and head under one seed moved against each other (their per-seed costs
correlate at -0.69). Each seed's own noise taken out as for the sides above, 0.8% a pair
over three pairs, leaves 2.98%; the change's own spread between a seed's three pairs, 2.03%
a pair (measured), taken out instead leaves 2.78%. That is one pair. K is kept, and authors
bear the cost: with the order's spread at 2.78% to 2.98%, the model (seed 1983, 200,000
draws) fails a true zero 3.6% to 6.3% of the time across the three classes, against 2.2%
to 2.3% at 2.40%. Such a fail is a false fail, never a false pass. It gets no retry, since a
retry is only for an A/A that does not resolve, and K is not widened by retrying a change
that failed, which would read until one passed; it stands as the reading's miss, which only
the maintainer can waive. The Revisit-when below resizes K if shuffled readings show such
spreads. The retry is 1.5 times K, rounded up, as for every fixed class. The time is the class's
estimate above scaled by the new K, turns only; the runs of #3360 took longer a placement
(48.8 s `multiworker`, 45.8 s `pipelined`, measured), which at these K is 86 and 95
minutes, and the evidence below took 82 to 86 minutes at K = 51 on `multiworker`.

Power, as modelled (normal placement medians from `model.mjs`'s `rng(1983)` and `gauss`,
200,000 draws a point, the bound the kit's rank): with the change's placement medians
spread 1.2%, as the changes of the controls below on the 8168 were (1.19% and 1.21%
measured, 0.77% on the 8358), K = 53 misses the gate on a true +2% change 95.1% of the
time and on +3% every time, on +1.5% 22.7% of the time and on +1% 0.1%; at a spread of 2%
it misses +1.5% 58.0% and +1% 11.0% of the time. It is a gate
at +2%, not a test that tells +1.7% from +1.4%. The controls below are on `ordinary-shuffled`
alone: no control has been run on `pipeline-shuffled` or `delay-shuffled`. The evidence
below checks that the A/As resolve at the K they were run with and that the kit passes a
change near +1% and fails one well past +2%.

The evidence (measured, 2026-12-16, the kit at `eddf416f6a` with K = 51 and 60, before the K
above, rustc 1.100.1 and its LLD, Debian 13 with Linux 6.12.117, each run on its own fresh
c-16, base `5d34fe2454` throughout; every run's results, the relink's rows and the scripts
that laid and read them are under
[`evidence/placement-links`](https://github.com/corten-run/corten/tree/evidence/placement-links/placement-links),
commit `178a096eb6`, on that kit, which replays them). The controls are base with a fixed
spin of dependent multiply-rotate steps on every planned read, commits made for this, not
merged and each kept by its own evidence tag; `multiworker` is #3360's two-worker GET and
`pipelined` its batches of 16.

| Run | Class, K | CPU | A/A bounds (recorded, swapped) | A/A SD | Change median, bound | Verdict | Turns |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| spin 90 steps (`64bb5a0221`), `multiworker` | `ordinary-shuffled`, 51 | 8168 | +0.23%, +0.28% | 1.13% | +0.67%, +0.91% | pass | 85.5 min |
| spin 165 steps (`cae8d1b314`), `multiworker` | `ordinary-shuffled`, 51 | 8168 | +0.10%, +0.56% | 1.01% | +1.43%, +1.64% | pass | 85.5 min |
| spin 275 steps (`c777ad8b14`), `multiworker` | `ordinary-shuffled`, 51 | 8358 | -0.03%, +0.20% | 0.57% | +4.69%, +4.92% | miss | 82.2 min |
| #3360's pair (`cd869d77e3`), `pipelined`, a demonstration | `pipeline-shuffled`, 60 | 8168 | +0.70%, +0.27% | 2.48% | -0.68%, -0.19% | pass | 95.1 min |
| the same pair and host, pads alone | `pipeline`, 33 | 8168 | +0.71%, +0.95% | 2.32% | +0.44%, +1.33% | pass | 52.3 min |

Every shuffled placement answered byte for byte as its unpadded binary (153 and 180 a
run), every link laid twice was the same, and each kept 5 to 11 of 3,863 neighbours. The
spin steps were sized from the 165-step run's counts (29,679 cycles a request, about 3.3 a
step on the 8168), and the 275-step run drew an 8358, on which it read larger than the +3%
aimed at. The pipelined A/A's spread with a shuffled order against its spread with pads alone
on the same host gives a per-side link-order spread of 0.62%, sqrt((2.48² - 2.32²) / 2),
against the 1.70% the K assumes, and on `multiworker` the shuffled A/As spread no more than
#3360's pads-only one (0.83% on an 8358), so on these runs the K is larger than they needed;
it is sized from the 12-seed relink, which measured the larger spread, until archived
shuffled A/As size it again (Revisit when). On this 8168 the pads alone also passed #3360's
pair, so the demonstration shows the shuffled classes reading it, not the shuffle turning
that host's verdict; the +3.96% was read on an 8358, and that the shuffle changes verdicts
on hosts like it is a bet (Stands on) that the first shuffled reading on an 8358 checks.
The demonstration is not #3360's reading.

What is given up is sizing on the current setup and the pilot's binding independence and
zero-centering screen. Ten of the 46 archived pilots were ineligible, nine on their lag-1
or run-order tests. The fixed-class report runs the same eligibility diagnostics on the
same-run A/A, but they neither size K nor veto a comparison by themselves. Dependence can
make the nominal rank less reliable; record the diagnostics for review.

**Runtime and resolution.** In a retrospective replay of 24 complete archived gates,
take prefixes in execution order, after both comparisons at each index. Estimate elapsed
time by apportioning the recorded total turn time evenly across the index pairs. For each
prefix, recalculate the nominal 95% rank and take the larger of the two A/A upper bounds,
using the saved pair-reversed median, not the reciprocal of a forward median. The measured
observations are those archived medians; the prefix runtimes are estimates, not an early
stop rule or a simulated prospective pass rate.

| Estimated turn budget | Gates with both A/A bounds under +1% | Under +2% | Median larger A/A bound | Largest half-width around the change median |
| --- | ---: | ---: | ---: | ---: |
| 20 min | 6/24 | 19/24 | +1.34% | 6.47 points |
| 30 min | 13/24 | 24/24 | +0.93% | 6.19 points |
| 45 min | 19/24 | 24/24 | +0.77% | 5.15 points |
| 60 min | 21/24 | 24/24 | +0.61% | 5.15 points |
| 90 min | 23/24 | 24/24 | +0.65% | 4.55 points |
| Full recorded gates | 23/24 | 24/24 | +0.55% | 3.79 points |

The half-width is the larger distance from the change's median to the upper or lower rank.
The 24 gates are a selected set of completed comparisons, not all workloads that needed
a reading. On all 46 pilot controls (including those that could not size a gate), using the
same prefix calculation with twice the pilot's recorded mean placement time, 42/46 were
below +2% at 30 minutes and 45/46 at 45 minutes; the medians were +0.97% and +0.81%, but the
worst bounds were +4.55% and +4.01%. The cohorts include the archived runs for
[#2859 Let an app serve connections on one event loop per core](https://github.com/corten-run/corten/pull/2859),
[#2870 Let an app finish and flush each answer before Corten's own connection begins the next pipelined request](https://github.com/corten-run/corten/pull/2870),
[#3005 Reuse bounded scratch for small Brotli responses](https://github.com/corten-run/corten/pull/3005),
[#3049 Bind planned JSON reads at startup in App](https://github.com/corten-run/corten/pull/3049), and
[#3055 Finish small Brotli bodies in a single encoder call](https://github.com/corten-run/corten/pull/3055).
+2% is an initial policy on total cycles, not a guarantee about runtime or user cycles.
With a 64% to 85% base kernel share it is about +5.6% to +13.3% of base user cycles if
the kernel cost is unchanged. Report the equivalent for the actual run beside the margin.

Relink the same objects rather than compile each placement afresh: the draw we want to vary
is where the linker puts the code, not what the compiler emits. This entry first held the
neighbours fixed too, varying a pad alone, and that proved too narrow. A pad moves all of
`.text` together, so every placement keeps one relative layout of the request path: on
#3360's `pipelined` workload about 6 KB of start-up code added ahead of the path moved it
for every placement at once, and the change read +3.96% (bound +4.43%) on user plus kernel
cycles while instructions fell 0.3% and DSB hits fell from 1,113 to 207 a request. Relinking
that pair with the shuffle at 12 seeds read each seed's median change from -4.79% to +6.41%,
a mean of +0.51%, and `#[cold]` on the start-up code did not move it. A pad-only reading there measured one
layout's luck, so the shuffled classes vary the order with the pad. The run's own A/A tests
whether it can resolve
the margin. Reading the same pairs in both directions prevents a fast pad list from lending
the comparison apparent resolution. A [layout floor](071-layout-floor.md) is not the answer:
the changed code can cost cycles on flat instructions. An outside-band single-build result
remains binding by policy, not because the observed spread proves it immune to placement.
The default band is evidence from other setups, not a bound on an unmeasured setup.

Balanced-phase blocks are for workloads where an ordinary pilot cannot size a run and
line phase predicts cost. Equal phase weights avoid choosing fast pads or fitting away their
effect. The block reading is not a single-placement spread, and the descriptive screen
does not establish causation. Code aligned beyond 16 bytes also limits what the reading
represents: a relink can vary data's place in a line without varying every function's place
there. The bounds describe the declared placements, not every layout a linker can produce.

The trend's second run reopened [design Choice 76](076-counted-or-measured.md) and this
Choice. Its ordinary `plain` pilot read all 100 placements but failed the lag-1 test with
p = 0.045. Each of the two permutation tests for pilot eligibility rejects at p < 0.05.
Even with independent placements, either test can reject by chance, leaving that
workload unread in that week's row. With calibrated tests and no dependence, the cutoff
gives an estimated false rejection rate of about 5% for each test, not a measured rate
for the kit or a rate for the two tests together. The `plain` pilot might be such a
rejection. One run cannot tell chance from real dependence. Under the rule then in force
the pilot sized nothing and the eligible `unstaged` pilot sized its own gated part.

For catalog `page` and `json`, no tool reads the image across placements. A matched probe
can read the changed request path, but the native counts still matter: that probe may miss
costs specific to the image, and a count that cannot distinguish a change from its own
noise does not decide. See the
[catalog substitution decision](https://github.com/corten-run/corten/blob/6bb99172405e13fead92709ad4ceb729dd4babe3/docs/design.md#L9869-L9941) and
[catalog A/A observations](https://github.com/corten-run/corten/blob/6bb99172405e13fead92709ad4ceb729dd4babe3/docs/design.md#L9943-L9991).
Since [#2150 The catalog count reads json a miss for an image against itself (bound +9.85%), so it cannot hold or clear a pull request](https://github.com/corten-run/corten/issues/2150), the count reads each invocation from the least of three loads in one
container, in user plus kernel cycles a request, keeps every load's row, and reports each
side's loads more than 10% above their own invocation's least and its invocations read from
a least more than 10% above the side's median least. On one host its spread was a
one-sided tail of single slow loads, and one such load in one invocation could decide a
pair ([Why the least of three loads](../../bench/fullstack/README.md#why-the-least-of-three-loads)).
The least reads the core's level, so a change that only makes slow loads more frequent is
not seen in the bound: where the change's slow loads, `head` less `base`, are more than
1.75 sqrt(pairs) loads, rounded up (10 at 30 pairs), the count reports it with the verdict
and goes to the maintainer, and a reading that would pass is not decided and does not pass
on its own; the A/A takes no part, as subtracting its difference only adds its spread
(estimated: 1.9% to 3.0% of 30-pair runs with no change, at every slow share from 20% to 80%;
a rise of 10 or 20 points from each target's own share, 20% `page` and 27.5% `json`, is
sent in 26% to 30% and 65% to 74% of runs, and at 30 pairs from 60% up in no more than 5%). The least also hides what neither the bound nor that count shows: a cost under 10%
of a load that only some loads carry, which it reads nearly whole only where the cost hits
about three loads in four, and a wider spread of the core, which reads as faster, since the
least of three sits about 0.85 standard deviations below their middle. The report gives
each comparison's change read from each invocation's median load beside the bound for
those. Its pairs, ranks, A/A and band are as before.

**Release exclusions.** The unpadded release binary has a placement of its own. Its cost
is not measured by this gate: the unpadded comparisons were diagnostics only. This Choice
adds no release-against-release rule of its own. That comparison includes every change
since the previous release and cannot attribute cost to one pull request. The
[release policy](../releasing.md#readiness-checkpoints) requires its own candidate trend row,
with a preparation-only allowance and maintainer decisions for exceptional patches. That row
is not a pull-request placement verdict.

**Workloads on separate hosts.** The placements are sampled within a workload, not across a
pull request's list of workloads. A work directory holds one workload's part. A new PR plan's
K comes from its fixed class. A previously declared plan can instead use a pilot or an earlier
eligible A/A on the same setup. Each change is read against its own same-run A/A. So [Pull requests, item 2](../../CONTRIBUTING.md#workloads-on-separate-hosts) allows a
new plan to assign workloads to separate hosts of one CPU model before its first turn,
each comparison still paired within one system. A reading then says what the change does
to a workload on its named host. It does not attribute a difference between workloads to
their hosts, and the hosts together are not one representative machine. Not chosen:
dividing one workload's placements or pairs among hosts, which would read its change
across systems whose difference its A/A does not measure, or pooling bounds or spreads.

**Recorded spreads.** The default band is -2.98% to +3.33% (both ends from `kept`).
The first run's historical A/A was on main, not the change's base; its spreads remain
recorded for these setups:
`plain` -2.42% to +2.92% and
`kept` -2.98% to +3.33% (the first run's A/As: main `a02c81e86`, 2026-11-23, tag
`evidence/ee7b0b41`), for the probe program in that tag (the one
[#1829 Run a kept page's handler once for requests that miss its copy together](https://github.com/corten-run/corten/pull/1829)
was measured with, features `json` and `compress`); `plain` a `GET /private` to its `plain`
configuration and `kept` a `GET /page` to its `hit` configuration, warmed twice before the
port opens; jemalloc 5.3.0 by `LD_PRELOAD`, nothing else preloaded, with
`MALLOC_CONF=background_thread:true,tcache_max:65536`; every turn on a freshly started build,
the server on one CPU, the load on two others and the driver and `perf` on a fourth,
`wrk -t2 -c64` and 3 s turns; and a Xeon Platinum 8358. The second run recorded one more
(main `14126d2a8`, 2026-11-23, tag `evidence/0c0c599c`): `young` -2.26% to +2.22%,
for that tag's probe program (the first run's with a route for a PNG of 8,000 bytes kept for
four hours, features `json` and `compress`); a `GET /picture.png` with
`Accept-Encoding: identity` and `Accept: */*` to the probe's configuration named `old`
(which the workload `old` is sent to as well), the answer kept by
the start's first request and under 16 seconds old (0 to 3 in the run); jemalloc as above,
with that tag's clock library preloaded after it and never signalled, which a run preloads
too if it is to match; the same turn protocol; and a Xeon Platinum
8280. Its A/A on that request with the answer 10,005 seconds old did not resolve, so it
records none.

The [original source-pad measurements](https://github.com/corten-run/corten/blob/6bb99172405e13fead92709ad4ceb729dd4babe3/docs/design.md#L9633-L9647)
and [first four run records](https://github.com/corten-run/corten/blob/6bb99172405e13fead92709ad4ceb729dd4babe3/docs/design.md#L10054-L10290)
retain the build identities, response checks, per-workload results, diagnostics and
timings. See also the
[aligned-code experiments](https://github.com/corten-run/corten/blob/6bb99172405e13fead92709ad4ceb729dd4babe3/docs/design.md#L10291-L10616),
[sizing experiments and model counts](https://github.com/corten-run/corten/blob/6bb99172405e13fead92709ad4ceb729dd4babe3/docs/design.md#L10014-L10052),
[balanced-phase pilots and their limitations](https://github.com/corten-run/corten/blob/6bb99172405e13fead92709ad4ceb729dd4babe3/docs/design.md#L9706-L9745),
and [rejected alternatives](https://github.com/corten-run/corten/blob/6bb99172405e13fead92709ad4ceb729dd4babe3/docs/design.md#L10618-L10734).
The [full historical entry](https://github.com/corten-run/corten/blob/6bb99172405e13fead92709ad4ceb729dd4babe3/docs/design.md#L9628-L11071)
includes the original premises and evidence limits.

Stands on: reasoned (the two-way +1% A/A models and turn estimates for the standing trend);
measured (the archived pilot and gate medians and elapsed turn times above;
source pads on two hosts varied same-commit cycles from -4.5% to
+4.0%, one start per placement, which does not separate start from placement; the first
relink run took 99 minutes of turns plus two minutes of checks, excluding setup and
builds, and supplied the two 8358 spreads. Its weaker answer normalization is accepted
only for that receipt, and it did not measure user L1 instruction-cache misses. The
second run recorded `young`, but `old` did not resolve at K = 30. The third resolved
all three A/As at K = 60 and established the declared 1% reduction on the API; its
unrecorded A/A ranges were -1.96% to +2.10%, -3.64% to +3.04% and -5.47% to +4.15%.
The fourth, an apparatus run, resolved `old` at K = 100 and rejected normality; estimated
sizes were 69 under the smoothed model and 91 under the rejected normal model. Neither
estimated failure rate is calibrated. Of 12 pilot-sized trend and own-HTTP/1 A/As
reviewed later, 11 resolved; the remaining one read +1.01% and +0.66%, did not establish
a saving and was not rerun. The first predeclared balanced pilot sized 16 blocks; the
retrospective regroupings were not runs under that protocol and no gated block verdict
was measured here. Aligned-code relinks verified layouts, not the cycle cost of a second
pad. The catalog's base against itself read a +9.85% JSON bound in the motivating
observation); measured (main `c9f3d7c90` against itself on the switch-on `get` workload,
on an eight-CPU Xeon Platinum 8168, in four eligible blocks of K = 30 placements. With
three-second turns and R = 8, the placement-median SDs were 1.377% and 1.384%, at 85.43
and 86.37 host seconds per placement including block overhead. With one-second turns
and R = 4, they were 2.146% and 1.965%, at 40.17 and 36.27 seconds. At equal host time
including overhead, the estimated short-to-normal spread ratio was 0.99 (bootstrap
95% interval [0.77, 1.27], at fixed observed costs). This cost-normalized estimate did not
establish a host-time saving at comparable spread. On 2026-12-01 the maintainer kept
three-second turns and eight pairs per placement. This A/A did not size or decide a gated
run. The records are under `evidence/placement-noise-c9f3d7c90`); platform (rustc and LLD's
section and alignment behavior, validated on the recorded versions; the map checks
layout rather than assuming every shift equals the pad); measured (one trend run under
`evidence/trend-2026-12-03`: `plain` read 100 of 100 pilot placements but its placement
medians gave lag-1 r1 -0.21, p = 0.045, and Spearman rho 0.085, p = 0.402, with a standard
deviation of 1.50%. It sized no K. The eligible `unstaged` pilot sized K = 26 and that
gated A/A resolved. This does not establish how often either result recurs); reasoned
(more pairs on one binary narrow the reading around that binary's own offset;
phase-balanced relinks and same-run A/A address different sources of variation);
bet (the pads represent relevant real builds even though they keep neighbours; pad costs
cancel between sides, including when their second pad sizes differ; line phase is enough
to vary the relevant data placement; one- and two-pad spreads and sizing transfer; the
old 15-of-16 unpadded diagnostic and later offset comparison did not settle pad bias;
a recorded spread still applies after a kernel or toolchain change on an otherwise
matching setup, an assumption not verified by those runs; the default band and sizing
models are useful across applicable runs; matched probes
and resolved catalog A/As stand in for what the image's change can resolve; on independently
qualified hosts of one setup, the host does not interact with the change enough to alter a
workload's verdict); measured (one run for
[#2002 Compare the header lines most requests carry before searching or parsing them](https://github.com/corten-run/corten/pull/2002),
[archived under `evidence/stage-header-checks-2002`](https://github.com/corten-run/corten/tree/evidence/stage-header-checks-2002/stage-header-checks-2002):
three workloads each ran on its own Xeon Platinum 8280, and all three A/As resolved at
K = 60. The run did not repeat any workload on a second host or compare the elapsed time
with a one-host run, and used no pilot-sized gates); measured (on one host for
[#3049 Bind planned JSON reads at startup in App](https://github.com/corten-run/corten/pull/3049),
base `ba8aeb9643`, the [six pilot and five gate progress logs](https://github.com/corten-run/corten/tree/evidence/split-workloads-3049-timing-2/split-workloads-3049-timing)
give 6.67 hours of pilot turns and 6.23 hours of gate turns, 12.90 hours in all. The
`planned` pilot was ineligible. The original archives are retained privately; the
evidence README records their SHA-256s. The [log SHA-256 manifest](https://github.com/corten-run/corten/blob/evidence/split-workloads-3049-timing-2/split-workloads-3049-timing/SHA256SUMS)
has SHA-256 `ceffd735d10c51fab0f7fcfd7795d70474d22d372b0aeda001e1fd2821a9bb2a`.
A replay estimate from those measurements, with two workloads to each of three hosts, is
4.87 hours on the busiest host if `pipeline` shares with `planned`, the best pairing in
hindsight. Pairing `pipeline` with any other workload gives an estimated 5.65 to 5.85 hours.
Total turns are unchanged; no builds, host preparation or provisioning are in those figures,
and no split of that plan was run); reasoned (each workload's measurements
stay paired within one host, so splitting the schedule changes when a comparison is
read, not what it compares); measured (the catalog count of [#3013 Write compiled security fields directly for private buffered API answers](https://github.com/corten-run/corten/pull/3013), 248 invocations of
one load each on one c-16 host, a Xeon Platinum 8168, the kit at `8acda93d09`, read again
load by load: of each target's 120 recorded loads, 24 (`page`) and 33 (`json`) were more
than 10% above their image's median and none more than 5% below; user instructions stayed
within 0.2% (`page`); the load after a slow one in its container did not follow it; and ten of
the 11 `page` changes past +4.33% that made its miss were a slow `head` load against a normal
`base` one. One run on one host; what makes a load slow is not proven. A resampling estimate
from those loads, drawn independently, 20,000 runs a cell at 30 pairs, by `resample.mjs`
with seed 2150 under
[`evidence/catalog-least-of-three`](https://github.com/corten-run/corten/tree/evidence/catalog-least-of-three/catalog-least-of-three),
which keeps that count's `report.json`: read from one load the A/A does not resolve in 12.8%
(`page`) and 40.9% (`json`) of runs, from the least of three in 0.0% of each; a +5% `page`
change reads a miss in 86% of runs from one load and 99.9% from the least of three; with
half the loads slow the least of three leaves 0.6% and 1.2% unresolved and the least of
five none, and where 70% are, 41% and 49%; at a 50% share the report's slow loads, read
against each invocation's own least, read 42%, and at any share at most about 49%, never
half, while invocations read from a least more than 10% above their side's median least are
12.9% of a run's (1% to 3% at a 20% to 30% share); and, by `margin.mjs` with seed 2150
under
[`evidence/catalog-least-of-three-margin-2`](https://github.com/corten-run/corten/tree/evidence/catalog-least-of-three-margin-2/catalog-least-of-three-margin-2),
resampled at 16, 30 and 100 pairs only, with no change the change's slow loads, `head` less
`base`, are more than 1.75 sqrt(pairs), rounded up, in 1.9% to 3.0% of 30-pair runs at
every share from 20% to 80% and at each target's own (at most 3.6% at 16 and 100 pairs), and
a rise of the slow share by 10 or 20 points does so at 30 pairs in 30% and 74% of them from
`page`'s own share (20%), 26% and 65% from `json`'s (27.5%), 29% and 75% from a set 20%,
and from 50% in about 10% and 14% to 19%; and +5% in half of the head's loads moves the bound +1.8% from the
least, +3.4% from one load. Estimated from one host's loads, not measured on another
host or share); measured (one A/A of the new reading,
kit and image at `25cc2268ca`, on one c-16 host, a Xeon Platinum 8280: the image against
itself under a second ID, so both of the run's comparisons were A/As, 16 pairs a target.
From the least of three all four resolved, the largest bound +2.62% (`page`) and +1.48%
(`json`); from each invocation's first load alone the same invocations resolved none, the
largest +17.71% and +17.34%. Slow loads were 121 of 384 there, 5 of 128 invocations were
read from a least more than 10% above their side's median least, neither target's change
had more slow loads on its head than the margin of 7 (`head` less `base`, worked out from
the slow counts `aa.mjs` prints: the change `page` -5 and `json` -2, the A/A `page` +5 and
`json` -9; -9 is past 7 in the direction never referred, and with no change a difference
beyond 7 either way is estimated in about 4% to 7% of 16-pair comparisons), and an
invocation took 40.1 s. Its `report.json`,
ledger and `aa.mjs` are under that tag. Not the 30 pairs the estimates are for, and not an
8168); measured (for the shuffled classes: #3360's `pipelined` reading with pads alone,
+3.96%, bound +4.43%, on a c-16 Xeon Platinum 8358, and a diagnostic relink of the same
pair with LLD's shuffle at 12 seeds, three alternated pairs each, on one c-16-intel host on
2026-12-16, each seed's median change -4.79% to +6.41% and each side's per-seed spread 1.76%
and 1.50% as its rows and `gseeds.mjs` under `evidence/placement-links` give them, the source
of the 2.40% link-order spread; the five runs in the shuffled-order table above, each one run
on one host, with no second run of any workload and three hosts of two CPU models between
them; the power and the false fails above, modelled); reasoned (each side of an A/A carries
orders of its own, independent of the other side's, so its spread holds two orders' spread,
and K is sized at it; base and head at one pad share a seed, which gives them one order
when their lists of `.text.*` sections match and unrelated orders when the lists differ; a
change spread wider than K is sized for costs false fails, never false passes, and those
fails get no retry: authors bear them); bet (a change's spread is no wider than its A/A's,
which #3360's pair contradicts: its per-seed change medians spread 3.02%, 2.78% to 2.98%
without their own noise, with base and head correlating at -0.69 across seeds; the 12 seeds of one pair stand for the
spread a link order adds on other workloads and changes; the normal model sizes K for that
spread as it did for the pads'; LLD's
seeded random orders of `.text.*` stand for the layouts a release build gets, which no
reading here samples; and the shuffle changes verdicts on hosts like the 8358, where #3360's
+3.96% was read with pads alone, which no run here tested, since the demonstration's 8168 read
the pair within the margin with pads alone too: the first shuffled reading on an 8358 checks
it); value
(Fast, and proven fast; Verified, not assumed, README Values).

Revisit when: more than one of twenty consecutive complete trend A/As for either workload
misses +1% in either direction, or its probe, load or placement method changes;
more than two of any twenty consecutive complete, first-attempt A/As in the
same fixed class do not resolve. The fixed sizes traded away current-setup sizing; use those
run outcomes to check that trade. Also revisit when a balanced-phase pilot shows
dependence, drift or no eligible size, a gated
A/A at a sized K fails to resolve, or a same-phase cost at or above +1% recurs in independent
declared runs whose block verdict passes, reopening whether the equal-weight average
represents the costs that ship; a run's A/A on a workload does not resolve +1% at a K sized
by the procedure in Pull requests (`size.mjs`, tag `evidence/placement-sizing-1999`), or, for a
run planned before that rule,
at one for which `resolve-sim.mjs` (tag `evidence/c448780e`) gives under 5% of draws at the
standard deviation an earlier A/A on its setup and workload measured, which asks for another
reading (this
entry first named an A/A not resolving at K = 30, which asks for more placements or pairs;
the second run's on `old` did not, its medians spreading 1.97%, where that calculation has
30 fail more often than not, so the Choice stands on the rule turning away a run that does
not resolve and on the bet that more placements resolve it); a placement run's
change and a single-build run
on the same commits disagree past their bounds often enough to show the pads' placements are not
those real builds land in, or that two functions' distance apart matters; a pad is found to
take more from one side of a comparison than from the other, a base against its head or one
list of pads against the other, so the difference of two padded builds is not the change's
(this entry first named the unpadded build sitting clearly above or below its padded ones,
which the first two runs' diagnostics suggested and the fourth run's exact and two near-base
unpadded builds did not reproduce, though head's sat above its own pads, above;
[#1996 Padded placements cost fewer cycles than the unpadded build in 15 of 16 read so far, so a pad may move cost as well as spread it](https://github.com/corten-run/corten/issues/1996)
asked it and is closed as not planned, its controls not run: the fourth run's unpadded base
cost more than 98 of 200 padded placements, which does not reproduce the 15 of 16 and does not
settle whether a pad moves cost as well as spreading it. That run's head offset less base's,
with zero inside from eight pads, settles the entry's own question neither way, so that pads
stand for real builds stays a bet, above);
rustc stops emitting a section per function or aligns one beyond 16 bytes, the gate's
linker is not LLD, or LLD stops placing an ordering file's sections first or laying each
section at the first multiple of its alignment at or after the end of the one before (the
check failing on a link whose sections are unchanged); a side a pull request needs read
across placements
has a section named for a Rust-mangled symbol from the first one aligned beyond 16 bytes
on, as a build without LTO may, or
a section aligned beyond 64, which the check refuses and the rule gives no reading; a
pad's cost is found to change with its size or with where in `.text` it lies (that
issue's controls include a pad laid last), since the two sides' second pads differ in
size and their cost is then one the sides may not share; a request's cycles are found to
follow where its data lies in a page, since the rule sets the data's place in a line and
leaves the two sides' data 64 bytes apart in the page in some placements; a build read
across placements against a relink of itself that lays a listed function its request runs
elsewhere in its line reads apart from it by more than that run's A/A resolves, so such a
place is worth varying, or refusing a reading for (no run has laid such a relink or
counted which listed functions a request runs, and no issue asks for either); a build
where none of the four
second-pad sizes gives a placement's data the place the rule asks, as one whose data, or
a section between `.text` and it, is aligned beyond 16 bytes, or a side whose largest
alignment is 32 bytes failing the check on its first run; an A/A with second pads has
placement medians that reach past the spread recorded for a setup it otherwise matches,
so such a run needs a spread of its own; Rust code in a section not named for a mangled
symbol (`#[no_mangle]`, `#[export_name]`, `#[link_section]`), other than the compiler's
built-ins, is found from the first such section on or outside `.text`, which the test
does not see; a recorded spread
or the default band is so wide that no single-build reading lands outside it, so one build
decides no touched workload, or so narrow that none land inside; a pull request records or
replaces a spread and an end of the default band moves, which changes what one build decides
on every setup with no spread of its own; a commit read against itself across placements
at 100 pairs a placement, on a setup with no recorded spread, has more than one placement
in 20 with its bound outside the default band, or a single-build reading the band left
decided is read the other way across placements on the same commits and setup; a placement
run with another kernel or toolchain on an
otherwise matching setup records a spread wider than the one here, so they belong among what a
spread must match; a run's time across placements falls to a single-build run's, so the
protocol could be the rule rather than an option (the turn-shape test compared two placement
protocols, not a placement run with a single-build run); a tool reads the image
`count.mjs` starts across placements (its binary linked again with a pad, started and
counted under the turn protocol;
[#2120 Nothing reads the catalog's page or JSON across placements, so a cost only the catalog image shows inside the default band is seen by no reading](https://github.com/corten-run/corten/issues/2120)
asks for it), so the catalog's `page` and `json` can be read as a probe
workload is and need no case of their own; the cause of the count's slow loads is found
([#2150 The catalog count reads json a miss for an image against itself (bound +9.85%), so it cannot hold or clear a pull request](https://github.com/corten-run/corten/issues/2150)),
so the count's arrangement can change again and what its A/A costs a run is asked again;
the count's A/A, read from the least of three loads, does not resolve on a target in more
than one of any ten complete runs, or more than one in eight of a complete run's recorded
invocations, its targets and sides together, are read from a least more than 10% above
their side's median least (estimated, from the 8168 host's loads, for a 30-pair run of both
targets: in 0.1% of runs where 40%
of loads are slow, 52% where half are, at which the least of three was estimated to leave
0.6% to 1.2% of A/As unresolved, and every run at 60%), so the count needs more loads or
another reading; or a
change whose count's own A/A resolved is read by another reading of the same commits past
the band from what its count read, so an A/A in the same run does not stand for its
change's pairs; a count taken under that case reads above the
default band while every probe workload of its plan meets its margin across placements, or
a later reading finds on either target a cost a change brought in under it, so a probe does
not stand in for the image; the kinds of change Pull requests has measured change, or
[design Choice 76](076-counted-or-measured.md) is reopened in a way that changes what this
gate reads (the trend's first unread workload changed no pull request's reading); another
ordinary pilot on the same workload and otherwise matching setup fails a run-order test,
so look for dependence that recurs before changing how a pilot sizes K; a separately declared
diagnostic repeats the same change, workload and placement schedule on matched hosts and
finds conflicting verdicts with both A/As resolved, or an audit finds that a reading was
accepted with a machine or boot ID that does not match its posted assignment; or the
release binary's own placement is asked to be checked. For the shuffled classes: a
workload's link order is measured to spread its placement medians by more than the 1.70% a
side their K assumes, enough that the normal model asks a larger K at sqrt(s_K² + s_order²);
the archived shuffled A/As of a class, replayed with the same model, pass a smaller K for
every one of them, so that K can be sized downward from them (under a new class name, as
the table's names keep their K); a shuffled A/A on a workload that a class of pads alone
resolved does not resolve; a positive control near +3% passes, or one near +1% fails, in a
later run, or a control is run on `pipeline-shuffled` or `delay-shuffled`; the first
shuffled reading on an 8358 is made, which checks the bet that the shuffle changes verdicts
on such hosts; a shuffled reading's change spread (the spread of its placements' change
medians) is above the combined spread its class is sized at (3.15% `ordinary-shuffled`,
3.41% `pipeline-shuffled`, 3.91% `delay-shuffled`) on a second pair, so that K is sized
from change spreads as well as the A/A's (#3360's relink counts as the first pair: it
measured link order alone, a change spread of 3.02%, 2.98% without each seed's own noise,
which with each class's pad spread added, sqrt(s_K² + 2.98²), is 3.61%, 3.84% and 4.29%,
above every class's combined spread; the second must be a pair other than #3360's, so that
it is independent of the first); LLD changes the order
`--shuffle-sections` gives a seed (a placement laid again is then not the plan's) or stops
keeping an ordering file's sections ahead of shuffled ones (the layout check failing); or a
side a pull request needs read has code aligned beyond 16 bytes often enough that the
pads-only classes, which such a side keeps, decide readings the shuffled ones would not.

Last checked: 2026-12-31, the trend counts with the sizing kit at `2c33ee2ddc` against
all 59 archived spreads and the turn estimates against the ten release pairs' progress logs;
2026-12-22, that the unpadded build's rank among the fourth run's 200 padded
placements (98 cheaper, from the archive that
[#1996 Padded placements cost fewer cycles than the unpadded build in 15 of 16 read so far, so a pad may move cost as well as spread it](https://github.com/corten-run/corten/issues/1996)
names by SHA-256) neither shows nor rules out a bias of the pads: the bet that they stand for
real builds stands as one, a single-build reading inside its band is still not decided, and
no rule here changes. The figure is read from that issue, not recomputed, and the rules at
`4ea1ab94bc`;
2026-12-16, reopened by
[#3360 Give each per-core worker its own route table, and stop planned reads writing shared counts](https://github.com/corten-run/corten/pull/3360)'s
`pipelined` reading, a +3.96% cost across a pad-only placement set that relinks in shuffled
orders did not reproduce: added the shuffled classes, their K worked out by the normal model at
sqrt(s_K² + 2.22²), and the five runs in that table, the kit at `eddf416f6a`, and after review
the same day K worked out again at the A/A's 2.40% (53, 62 and 82), new plans made plan 2,
which takes a class of pads alone only for a side with code aligned beyond 16 bytes, and the
runs' results and the relink's rows kept under `evidence/placement-links` (commit
`178a096eb6`), their archives by SHA-256: `b32e25dfe0477b9e4ff9ab286fded95dfbc52bff7633323a42771d6651246bc6`
(90 and 165 steps), `10710f852c5d3ba9709c8b582fa49c6e7f65608d6643c749cbee8aae00e78650`
(the pair, both classes) and `d9192c31cdb15cbc6884579f2d572ccda25fe3a476adac002e5daac77fa34e3a`
(275 steps). After a confirming review the same day, the change-spread premise became a bet
the relink contradicts, with its false fails, the power was drawn again with the kit's
generator, a plan 2 took only fixed classes and a plan 1 with one was refused on a base
whose kit has plan 2, and after a second review the retry claim was corrected (a false fail
from a wide change spread gets no retry), the noise behind the change spread was stated and
the change-spread Revisit-when was given its measure. The classes of pads alone keep their K, and every other rule here is unchanged;
2026-12-12, reopened by reading the catalog count from the least of three
loads ([#2150 The catalog count reads json a miss for an image against itself (bound +9.85%), so it cannot hold or clear a pull request](https://github.com/corten-run/corten/issues/2150)): the 248 invocations of [#3013 Write compiled security fields directly for private buffered API answers](https://github.com/corten-run/corten/pull/3013)'s catalog count read again load by load
and resampled, as Stands on gives, and the A/A of the new reading at `25cc2268ca` on a c-16,
and after its review the same day the slow invocations, the slow-load rule and what the
least hides, each estimate worked out again by `resample.mjs` (seed 2150) and the A/A read
by `aa.mjs`, both with their inputs and output under
[`evidence/catalog-least-of-three`](https://github.com/corten-run/corten/tree/evidence/catalog-least-of-three/catalog-least-of-three),
commit `b6fd81792c`, and the rule's margin by `margin.mjs` (seed 2150) with its output under
[`evidence/catalog-least-of-three-margin`](https://github.com/corten-run/corten/tree/evidence/catalog-least-of-three-margin/catalog-least-of-three-margin),
commit `577882cf39`, and after its re-review the same day the rule read from the change
alone, its margin by `margin.mjs` (seed 2150) with its output under
[`evidence/catalog-least-of-three-margin-2`](https://github.com/corten-run/corten/tree/evidence/catalog-least-of-three-margin-2/catalog-least-of-three-margin-2),
commit `ffa4b5e877`. The fixed classes, sizing and
every other rule here are unchanged;
2026-12-11, replayed 46 archived pilots and 24 complete archived gates
without a new campaign. The inventory and replay script are under
[`evidence/fixed-pr-placement-classes-3119`](https://github.com/corten-run/corten/tree/evidence/fixed-pr-placement-classes-3119/fixed-pr-placement-classes-3119),
commit `4ea70f5e5fe1dc037676a18eff4f79e68f26617c`, using the kit at `013ca5c9a`;
2026-11-22 for the source pads of each side of
[#1955 Give a kept answer again with three fewer allocations](https://github.com/corten-run/corten/pull/1955)
and main against main (`abbd6113f`, `9f628467d` and `ba72c5f23`, tag
`evidence/cheaper-ask-1925`, as [design Choice 70](070-kept-pages.md) records them);
2026-11-23, the dry run of kit 1965 at `a02c81e86` in a Debian 13 container with
rustc 1.100.0 and LLD 23.1.5, and its run on a c-8 the same day (main `a02c81e86`, base `bd6b7741f`, head
`5a22836fc`, rustc 1.100.0 with LLD 23.1.5, Linux 6.12.117, tag `evidence/ee7b0b41`);
2026-11-23, the A/As' bounds with their lists' labels swapped, the saved answers' body
lengths, the warm-up `Age`s, the layouts' section shifts and the binaries' SHA-256s, read
from that tag's results at `ee7b0b417`; 2026-11-23, the second run on a c-8 (base
`14126d2a8`, head `8d02090bf`, rustc 1.100.0 with LLD 23.1.5, Linux 6.12.117, a Xeon Platinum
8280, its plan under the tag `evidence/ca2af2ab` and its results under `evidence/0c0c599c`),
and where its placement medians get their spread and the share of draws in which an A/A of
each size does not resolve, worked out the same day from those results at `c448780e0`, the
scripts and what they print under the tag `evidence/c448780e`; 2026-11-24, the third run on
three c-8s (base `6f1bbf055`, head `66fa66c49`, rustc 1.100.0 with LLD 23.1.5, Linux
6.12.117, a Xeon Platinum 8280 each, tag `evidence/stage-header-checks-2002`); 2026-11-24,
the fourth run on a c-8 (base `14126d2a8` against itself, and unpadded builds of it, of head
`8d02090bf`, of `92bc32678` and of `705d14045`, rustc 1.100.0 with LLD 23.1.5, Linux
6.12.117, a Xeon Platinum 8280, tag `evidence/placement-sizing-1999`), with its sizing and
tests as the kit's `report.mjs` printed them from those results; 2026-11-24, the model
failure rates at K = 69, 70, 91 and 92 from that tag's `results/aa-old` at `912199b97`, by
`sizePilot(readPilot("../results/aa-old"), { K: [69, 70, 91, 92], draws: 200000, seed: 1983 })`
from `size.mjs` in its `kit/`, each model's `Math.round(rate * draws)` in `rows`,
and that its `pads.mjs` builds lists meeting the rule for every K from 5 to 254 and none from
255 to 400; 2026-11-24, that at every K from 31 to 254 those lists keep the first 30 pairs
of the first runs' generator (`pads.mjs` at `ee7b0b417` and, the same file, at
`04d4ec477`), which run on past 30 meets the rule at 31 and 32 alone, each run from its
tag against the rule written apart from both (`pads-compare.mjs` and what it printed at
`bc1d7dabc`, tag `evidence/placement-aligned-code-6`); 2026-11-24,
for code aligned beyond 16 bytes, the layouts of the placement run of 2026-11-23 on base
`14126d2a8` and head `498291116` read against LLD's rule from the files at
`04d4ec477` (tag `evidence/request-gzip-1971-placed`), that kit built again four times
in a Debian 13 container with rustc 1.100.0, LLD 23.1.5 and gcc 14.2.0 and its 92 links
run again with their maps, its head linked 25 times with a second pad last, each of its
90 placements linked with second pads of four sizes and the rule's one checked, the
checks run on placements written by LLD's rule, one file of `libdeflate-sys` 1.26.1
compiled by hand under eleven sets of flags, the input files of the head's map counted,
the check refusing a second pad outside the four sizes, what a run records printed
for both sides, and the sections after `.text` read in the 90 placements, the scripts
and what they print at `b1bbd52e8` (tag
`evidence/placement-aligned-code-4`); 2026-11-24, the `.text*` input sections of the two
unpadded maps kept there read by name for Rust-mangled symbols, and five written cases,
with node alone, by `rust-names.mjs` at `bc1d7dabc` (the tag above); 2026-11-24, the third
run's time read from its
log at `2fb31fbaa` (tag `evidence/stage-header-checks-2002`);
2026-11-24, the default band's two ends read from the recorded spreads, and
`bench/` searched for a script that relinks a build with a pad or sizes K, none found, at
`df9242b56`; 2026-11-24, the third run's A/A ranges and the 18 of 310 placement medians
outside the default band, recomputed from the counts under `evidence/0c0c599c`
(`0c0c599cb`), `evidence/stage-header-checks-2002` (`2fb31fbaa`) and
`evidence/placement-sizing-1999` (`912199b97`), and the third and fourth runs' time a
placement, from the `progress.log`s under the last two (120 placements in 124 minutes 46
seconds on the third's API host, 132 a median 101 s apart in the fourth); 2026-11-25 (UTC),
`bench/placement` run as a dry run, read for nothing, on a c-8 (a Xeon Platinum 8358, Linux
6.12.117, rustc 1.100.0 with LLD 23.1.5): `e2d0c464e` against itself through a pilot part
and a gated part of 6 placements each, and that commit against head `498291116` linked with
second pads and checked, nothing started, its plans and results at `16406ee3e` (tag
`evidence/placement-kit`); 2026-11-25 (UTC), `bench/placement` as it is at `2839ccda6` run
again as a dry run, read for nothing, on a host of that model and kernel: `e2d0c464e`
against itself through a pilot part and a gated part of 6 placements each, the selftest's
seven cases, and a 30-placement A/A declared as a test of the kit, from which `plan.mjs`
sized a gated part's K with nothing of that part built, its plans and results at
`dcdab6d92` (tag `evidence/placement-kit-2`); 2026-11-25 (UTC), `bench/placement` as it is
at `556b23d53` run on that host as a test of the kit, read for nothing: the selftest's seven
cases, and that gated part, which `plan.mjs` sized again at K = 93 from the 30-placement
A/A, built and turned, 186 placements of `e2d0c464e` against itself, complete, with
`report.mjs` printing its page again byte for byte, its plan and results at `647f918c1` (tag
`evidence/placement-kit-3`); 2026-11-25 (UTC), the tree searched for a script that gives a
linker an ordering file (`symbol-ordering-file`), `bench/placement/relink.mjs` alone found,
which runs a probe's captured link again, and `bench/fullstack/count.mjs` read for what it
starts, each app's container from its image, at `1155bfdf8`, with the default band as the
maintainer's decision of that day gives it, -2.98% to +3.33%, read at `c6e9be955`;
2026-11-26, the count of
[#2066 Poll a connection's wait for shutdown only when the wait was woken, not at every wake of its task](https://github.com/corten-run/corten/pull/2066)
and its count of the base's image against itself, read from the kit's reports as posted
([the A/A](https://github.com/corten-run/corten/pull/2066#issuecomment-7193965628),
[the change](https://github.com/corten-run/corten/pull/2066#issuecomment-7187087634)), their
pairs worked again from the posted rows (the label swaps by the two-direction rule, 100,000
draws of a seeded generator), and `count.mjs` and that kit's `run.sh` (tag
`evidence/shutdown-poll-plan`) read for what differs by a side's name, at `4e4146a95`;
2026-11-27 (UTC), the trend's first run, read from its tag at `d4a002f34`
(`evidence/trend-2026-11-26`) for each pilot's K and sizing counts, each gated part's K,
and its A/A's bounds as recorded and with the labels swapped, from each part's
`results/report.json`; 2026-11-28, the eligible `get` pilot's sizing receipt and its gated
report in `evidence/own-http1-cycles` at `98c1618aa`: K = 30, +1.01% as recorded and +0.66%
swapped, reopening this Choice. The unresolved A/A turned the reading away, with no saving
claimed and no repeat. Counted the 12 pilot-sized workload A/As from the gated reports in
that tag and `evidence/trend-2026-11-26`. Their outcomes do not establish the failure rate;
2026-11-28, checked the plan, placement records, counters and answer headers of the four
ordinary pilots of `9fb04bdfa` against the original SHA-256 lists and recomputed the phase diagnostic,
retrospectively regrouped block medians and model counts with the placement kit, from
`evidence/placement-balanced-phase-2337`;
2026-11-29, reopened by the change to [Choice 76](076-counted-or-measured.md) that stops
an idle miss by resident growth, beside unchanged live bytes, from keeping a pull request
measured, and read against item 2 and the placement kit's page at `17076865b`: fewer pull
requests owe a placement reading, and how one is declared, sized, run and read is as it
was, as is a decided miss of a placement run, which nothing clears. This Choice stands,
with no run made for that reopening;
2026-11-29, reopened after reading the first predeclared balanced-phase pilot. Replayed its
eligibility, 0.75% block-median SD and K = 16 from `evidence/placement-balanced-phase-2337-pilot`
with the kit at `ac9317bcf3cca735e83aeb8eb9e206ed31b20a46`, re-verifying admission against the
qualifying ordinary pilot. The rule stands;
2026-11-30, reopened by the change to [Choice 76](076-counted-or-measured.md) for code only
a server with `App::own_http1` on runs, and read against item 2 and 2.1 at `29060651c`:
each single-build test and binding here is a pull request's comparison's, and the reading
before that switch becomes the default is decided by its placement run alone. No run was
made for that reopening, and the measurements above keep their dates;
2026-12-01, the four turn-shape noise blocks on main `c9f3d7c90`, with plans, saved
readings and analysis at `115e9e7ca` (tag `evidence/placement-noise-c9f3d7c90`);
2026-12-03, the trend's second run at `d970c2478` (`evidence/trend-2026-12-03`), the
`plain` pilot's report and refusal to size K, the two run-order tests in `pilot.mjs` at
`380ead3e1`, and the `unstaged` gated report's K and A/A bounds. The rules for sizing and
reading are unchanged;
2026-12-10, the three-host run's declared plan, start logs and gated reports under
`evidence/stage-header-checks-2002` (`2fb31fbaa`), and the six pilot and five gate progress
logs at `49f9e0748` (tag `evidence/split-workloads-3049-timing-2`, base `ba8aeb9643`). The
three-host timing for the latter is a replay, not a new run.
