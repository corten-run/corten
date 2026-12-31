# <a id="choice-layout-floor"></a>**The legacy single-build cycle gate allows a measured layout floor on a negative control named before the run whose instructions are flat.**

[Back to the design index](../design.md#choices)

This floor still applies where an already declared plan used it. It never applies to the
new fixed-class placement comparison. The proposed counted reach-map exception in
[Choice 76](076-counted-or-measured.md) is about executed machine code, not a layout floor
on measured cycles; it is unavailable until the kit provides the proof.

Under the historical rule, a request-path pull request holds a
workload it should leave as fast as it was to a margin of +1% in paired cycles, declared before
the run ([Pull requests](../../CONTRIBUTING.md#pull-requests), item 2). Placement alone moves
cycles by more than that: on a DigitalOcean c-8 whose CPU is a Xeon Platinum 8358, main built
against main with one never-called function added, which moved all 3,402 functions common to the
two binaries and changed the count of user instructions retired per request by at most 0.0102%
in any pair, took 1.16% more user and kernel cycles a request at the median of the pairs, with a
one-sided 95% bound of +1.62%, while main built twice met the margin at +0.59%. So the gate
makes one exception, for a negative control only: a workload the run's plan (its `margin.md`)
names before the run as one whose code paths the change does not touch, with the reason, which
the pull request's review accepts. If such a control's bound is at or above +1% but under the
floor that applies, and its user instructions pass a screen (the median of their paired changes
between -0.02% and +0.02%, its one-sided 95% bound at or below +0.02%), the pull request reports
it as "missed +1%; placement and regression not distinguished", with its user and kernel split
and no claim about its speed, and the miss does not block it, unless the run's plan made +1%
decisive for it before this exception existed or other evidence corroborates a regression. That
accepts a residual risk on
controls; it does not show they are unchanged, and a placement cost in the binary that ships is
still a cost, which no check here measures: the gate reads the change, and a release binary is
one placement of it ([design Choice 72](072-placement-runs.md)). A workload the change touches
keeps +1% with no floor, however flat its
instructions, since a change to the data a request reads, its allocation, the kernel's work or
its waiting can cost cycles on the same instructions; so does a workload not named before the
run, and the affected-route, memory and waiting measurements are required as before. All of
this is said of a change Pull requests (item 2) has measured: a counted pull request has
no workload held to +1% in cycles on its own, and
[design Choice 76](076-counted-or-measured.md) says what is given up by it. This
answers
[#1923 Control workloads with flat instructions miss the +1% cycle margin by up to 2.8% of user cycles, so the gate blocks changes it cannot attribute](https://github.com/corten-run/corten/issues/1923),
whose pull requests missed by bounds of +1.13% to +1.67% on controls whose reported user
instruction counts changed by no more than 0.03%; as that issue proposed, a workload the change
touches keeps the margin.

The floor is +1.62%, the larger of the two layout bounds measured (+1.619274%, rounded up to two
places; a run's bound is compared with it unrounded). It applies to one workload, the one it was
calibrated on: `plain`, a `GET /private` with no request header of its own, sent by `wrk` to the
probe app that
[#1829 Run a kept page's handler once for requests that miss its copy together](https://github.com/corten-run/corten/pull/1829)
was measured with, which answers `200` with the record page for one visitor
(`cache-control: private, no-cache`, a 6,124-byte body). It applies to no other workload or
request, and only to a run that records a setup matching the calibration's in every item: a Xeon
Platinum 8358 (the exact model, not the family) with one thread a core; Linux 6.12.117 (Debian's
`6.12.117+deb13-amd64`); jemalloc 5.3.0 by `LD_PRELOAD=libjemalloc.so.2` with
`MALLOC_CONF=background_thread:true,tcache_max:65536` exactly (the starter image's setting when
the floor was measured; the image has set 512 KiB since [Choice 23](023-jemalloc-image.md)
changed it, the floor was not measured with that, and a run that sets it has no recorded
floor); the server pinned to one CPU, the
load on two others and the driver and `perf` on a fourth, all four distinct; rustc 1.100.0 and
LLD 23.1.5, with the probe built as the receipt's `build.sh` builds it (the release profile,
features `json` and `compress`, zstd linked to the system's `libzstd`), the same third-party
crate versions as the receipt's `probe/Cargo.lock` (main `14471284c`'s) and Debian's `libzstd1`
1.5.7+dfsg-1 (these listed inputs must match; matching them does not show that every other
build input, such as the native compiler, is the same); and `wrk` 4.1.0
with `-t2 -c64` and 3 s turns, every turn, warm-up included, on a freshly started build, the
builds' order turned every pair, 100 recorded pairs after one that is not and the bound the 59th
of the 100 sorted per-pair changes. Any VM counts if it matches. A difference in any item, such
as another CPU model or each build started once, means no recorded floor. Any other negative
control, and `plain` on any other setup, gets a floor only from its own A/A layout control in
the same run, under the run's protocol and measured on each negative control whose miss it would
waive; one without a qualifying A/A in that run is held to +1%. That control is named in the
run's plan before the run, is built from the candidate's base commit with the candidate's build
inputs, and repeats this calibration on each such workload: main built twice and the receipt's same two pads, 100
recorded pairs each, read with the candidate's statistic, the 59th of the 100 sorted changes; a
comparison with fewer than 100 valid pairs gives no bound and the control no floor. It gives a
workload a floor of its larger pad bound there only if that bound is at or below +2%. A larger
bound above +2% gives no floor, and is not read as a floor of +2%: that run holds every workload
to +1%. The +2% limit leaves room above the +1.62% measured here for a host whose placement
costs a little more, and stops a noisy or unlucky layout control from making the gate whatever
it measured.

A layout control, the recorded one or a same-run one, gives a floor only if the run records that
it passes every check: each comparison's two builds answer the workload's request with
byte-identical status, headers but `Date`, and body, compared with only `Date` removed; main
built twice is byte-identical and meets +1% on that workload; the pad is in the padded binary
and moved code (the count of function symbols in both binaries whose addresses changed is above
zero); every counter ran 100% of every turn and the load tool reported no error in any turn; and
each pad comparison passes the user-instruction screen above, as a candidate must. If any check
fails, the control gives no floor and the run holds every workload to +1%: a pad whose answers
or instruction count moved measures more than placement, and a floor from it would waive a cost
it cannot attribute. The recorded calibration passes checks 2 to 5 as written. It passes the
first only as its kit compared, which normalized the whole `curl -i` output, headers and
body, before comparing it (carriage returns removed, `Date` lines dropped, `Age` and `ETag`
values masked): all three comparisons' answers to `/private` were identical after that
(7,098 bytes as compared, no `Age` or `ETag` present), and the bytes before it were not kept. It
is accepted with that weaker evidence, and only for this receipt, because the two builds of main
are one binary and each pad adds a function nothing calls, so no path that writes the answer
changed, and the pads' instruction counts agree with that; a later control, recorded or
same-run, is held to the comparison as written. The two builds of main were byte-identical and
met +1% at +0.59%. Each pad build held its one added function, which neither main build has, and
all 3,402 function symbols it shares with main moved (none in main built twice). All 1,818
counter readings in pass 1's 606 turns, warm-up pairs included, and all 496 in pass 2's 124 ran
100%, and `wrk` reported no connect, read, write, status or timeout error in any of those 730
turns. The pads' user instructions passed the screen: medians of +0.00082% (40 bytes) and
+0.00008% (3,100 bytes), bounds of +0.00130% and +0.00061%.

The screen is set by the A/A runs. In all three comparisons the count of user instructions
retired per request changed by at most 0.0102% in any pair (about four of the `plain` page's
39,455), the medians were between +0.0001% and +0.0008% and the bounds at most +0.0013%; 0.02%,
about eight instructions there, is twice the widest single pair. A count says how many
instructions a request retired, not which: these counts show the pads added no per-request work
a count can see, not that the same instructions ran in the same order. The screen is a
screening rule, not an equivalence test: it turns away a control whose instruction count
visibly moved, and passing it does not show the instruction stream or its CPU cost unchanged,
or make a touched workload a control.

A layout floor never applies to the benefit side: these runs measured how far placement raised
cycles on one route, not how far it can lower them, so a floor cannot establish a CPU-cost win.
The CPU-win rule in Pull requests decides wins as before. Nor does a floor apply to a workload
read across placements ([design Choice 72](072-placement-runs.md)), whose own A/A says what
the run resolves; this Choice's floor and its calibration are for single-build runs, whose
protocol that Choice leaves as it was except for a touched workload, where a single-build
bound whose distance from its threshold is inside the placement spread recorded for its
setup or, with none, that Choice's default band, by that Choice's one test, no longer
decides it, for the margin or for a win.

The runs: one host with nothing else running (Debian 13, Linux 6.12.117, rustc 1.100.0 with LLD
23.1.5 and the repository's release profile, jemalloc 5.3.0 preloaded), every binary built there
from main `14471284c`, under the protocol pull requests are gated on. The workload was `plain`:
a page for one visitor in a probe app that keeps pages, a control on which those pull requests
missed. Every turn ran on a freshly started build pinned to one CPU and loaded for 3 s by
`wrk -t2 -c64` on two others, the two builds' order turned every pair, their answers compared
first; 100 recorded pairs after one that was not, `cycles:u`, `cycles:k` and `instructions:u`
counted by `perf stat` at 100% running and divided by the requests answered; the bound is the
59th of the 100 sorted per-pair changes. The plan was written before the run and tested no
margin. The layout builds add a function marked `#[inline(never)]` whose body is 40 or 3,100 NOP
bytes after the imports of `crates/corten/src/router.rs`, kept by one `black_box` of its address
in `Router::new`, which runs once as the app starts; no request calls it. All 3,402 functions
common to the two binaries moved, by 64 to 160 bytes with 40 and by 64 to 3,216 with 3,100. The
two builds of main, each from an emptied target directory, were byte-identical (the same SHA-256
and 4,546,144 bytes), so `main twice` compares one binary with itself; the 40-byte and 3,100-byte
builds were 448 and 3,504 bytes larger.

| Comparison | User+kernel median | Bound | Range | User median / bound | Kernel median / bound | Instructions:u |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| main twice | +0.09% | +0.59% | -7.52% to +6.60% | -0.02% / +0.87% | +0.44% / +0.74% | +0.00% |
| 40-byte pad | +1.16% | +1.62% | -9.58% to +9.90% | +1.40% / +1.71% | +0.89% / +1.41% | +0.00% |
| 3,100-byte pad | +1.06% | +1.39% | -10.83% to +6.61% | +1.83% / +2.58% | +0.28% / +0.66% | +0.00% |

A second pass on the two layout comparisons, 30 recorded pairs each (the bound the 20th of 30),
counted user L1 instruction-cache misses, iTLB misses and branch misses beside user
instructions, each at 100% running. L1 instruction-cache misses fell, by 1.09% and 1.84% at the
median with bounds of -0.38% and -0.97%, of about 2,000 a request. iTLB misses moved by +2.24%
and +4.71% with bounds of +7.74% and +18.94%, of about 13 a request, too spread to resolve.
Branch misses rose by 9.85% and 7.45%, with bounds of +14.26% and +16.14%, of about 22 a
request. That is consistent with branch-predictor aliasing at the new addresses; it does not
show it is the mechanism, or the only one. What the runs do not show: the floor on another host,
another workload or another placement, any of which may be larger or smaller (one host, `plain`
alone, two pads in one place); how far a placement can lower cycles; a protocol with each build
started once; and latency, since these are cycles under load.

The receipt is commit `24c0d897`: the kit (its plan, scripts, probe and pads) and every result
file of the run (`results-b7`: `floor.md`, `host.txt`, `margin.md`, the CSVs and the logs), with
the aggregate tables also on
[#1923 Control workloads with flat instructions miss the +1% cycle margin by up to 2.8% of user cycles, so the gate blocks changes it cannot attribute](https://github.com/corten-run/corten/issues/1923).

Not chosen: the exception for any workload whose instructions are flat (this Choice as first
proposed), which would pass a real cost on a workload the change touches, such as data laid out
to miss the cache more, work in the kernel or waiting on a lock, whose instructions stay flat;
the margin raised to the floor for every workload, which would let a change that adds
instructions pass a cost of up to 1.62%; an instruction band of 0.05% either way, which the A/A
data do not support and which admits about 20 more instructions a request on `plain`; the miss
reported and the pull request held until a rerun met +1%, the rule until now, which held a pull
request whose same two builds (the same SHA-256s in both runs) missed with one start and with
fresh starts alike, and would pass a real cost of the same size on a lucky placement; a
same-run floor capped at +2% when the layout bound is above it (this Choice's second version),
since a capped floor would pass a miss on a run whose own placement measured more; the recorded
floor carried to the gate's other negative controls on a matching setup (this Choice's second
and third versions), since `plain` is the only workload measured and another hot path can be
more or less sensitive to the same pads; the recorded floor reused on another setup, or a
same-run A/A on a workload other than the one whose miss it waives, since neither measures the
placement that control saw; a layout control that gives a floor without checks that its pads
changed only placement, since a pad that changed the answers or the work would be read as
placement; a cycle reduction on flat instructions claimed as a win by a cutoff below minus the
floor or by a placement check reading the pads in both directions (the second and third
versions), since two pads read backwards do not bound what another placement does; more pairs,
pooled runs or a margin declared again after a run, since more pairs narrow the bound around the
placement's own offset (+1.16% here), not toward zero, and the others are what Values 9 rules
out; a layout control in every run, which adds about 35 minutes of host time a workload where
the recorded floor applies (main built twice and the two pads took 34 minutes 52 seconds here,
about 11 minutes 37 seconds for each comparison of 100 pairs), and is still asked of any run it
does not cover; and builds that pin placement (function alignment, a fixed link order), not
tried, which would gate a binary other than the one apps build.

Stands on: measured (the three comparisons and the second pass above, one run of each on one
host and one workload, 100 pairs for cycles and 30 for the misses, passing checks 2 to 5 as
written and the response check only after its kit's normalization, which review accepted for
this receipt alone); reasoned (the layout builds changed the count of user instructions retired
per request by no more than 0.0102% in any pair, so a control whose code the change does not
touch and whose instruction count passes the screen is, as far as a count shows, where the A/A
builds were in its user code; the screen shows no more than that); bet (a declaration, accepted
in review, that a control's code paths are untouched is right, so a cost the change adds through
data layout, the kernel or waiting does not fall on it); value (Fast, and proven fast: a cycle
change is attributed to the code that made it before it blocks a change or proves one fast;
Verified, not assumed: the floor is measured with A/A builds rather than argued, and is held to
the workload and setup it was measured on, README Values).

Revisit when: a new fixed-class PR plan relies on the historical single-build floor to clear
a miss, or a purported counted control reaches different machine code; for readings that
still use the legacy floor, the gate runs on a CPU model it has no floor for (another droplet size, or a c-8
with another CPU: the c-8s used for the gate have also had a Xeon Platinum 8168 and 8280), whose
own layout control then gives a floor to record here; the gate's load protocol changes (its
starts, pinning, turn length, `wrk` threads or connections, pairs or statistic); the gate's
toolchain changes how code is placed, such as a rustc whose LLVM is a new major version
(LLVM 23 under rustc 1.100.0 here) or whose release notes change inlining or function alignment,
a linker other than LLD, or a release profile with other LTO, codegen units or opt-level; the
host's kernel, the allocator or its settings change (Linux 6.12.117, jemalloc 5.3.0 and its
`MALLOC_CONF` here); the probe's workloads or main's layout change materially; a later A/A of
main built twice under the same protocol has a bound at or above +1%, so the protocol and not the
placement fails the gate; a layout control on `plain` on another matching setup has a bound over
the recorded floor, or a same-run one has a larger bound over +2%, which gives that run no floor;
same-run layout controls on another workload give floors often enough to be worth recording one
here; an A/A's user instruction count moves by more than 0.02%, or a run cannot resolve that
band; or a control that missed inside the floor is later measured as a real cost.

Last checked: 2026-12-11, checked the new fixed-class rule against the legacy floor on
`ac299f4fc8` without recalibrating that floor; 2026-11-22, the runs above at `14471284c` on a DigitalOcean c-8 in sfo3 (Xeon
Platinum 8358, one thread a core, Linux 6.12.117), rustc 1.100.0, LLD 23.1.5, perf 6.12.117,
`wrk` 4.1.0 and Debian's libjemalloc2 5.3.0. The host's own record gives the CPU model, topology
and versions, but not the droplet size and region, which come from the account that made it and
which a later calibration records with the rest.
