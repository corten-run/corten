# accept-loop-2: `multiworker` across placements, the gated run

Run sealed-v2-c06ae138-607c-4112-b0d5-c29a37edf8d6, plan sha256 7b97239cf9c8da4e3d0ba04b2d8be8f3b23260ea63fed1061879b90491007c9f, inputs sha256 2a85cdab558757473171f733abcbcf256887273e0db00b41b7082086b86be7b7 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 2f2f139a928f884c5ccef317f1e8bff87db9c4af, head da83629d951e5d774c1367929b99e4f43bebe72a; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121931. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 ea48e0558361f99322bd8b7a0e05bf9a75df4a36f5178082db722f293f6122a3, and link-orders.txt).

The workload as the plan declares it: GET /unstaged with Connection: close, a new connection for each short text response, on one shared app with two per-core workers, each accepting from a listening socket of its own (App::per_core_sockets, on both sides). Each request wakes a worker's accept loop (serve_listener on a worker), which is the changed code: on the base the loop makes a new wait for shutdown at each accept and polls it, taking the shutdown channel's notification lock and reading its shared state; on the head it polls one wait only when that wait's own waker has fired, and makes it anew when the loop is polled by another task's waker (kinds 1 and 2). Class ordinary-shuffled: one short request a connection, no deliberate wait, no pipelining, no compression. Margin only, no reduction is claimed: the counted kit (Request Cost, both parts, da83629d95 against 2f2f139a92) counts 29 of its 30 connection-turnover cases 1,177 to 1,286 instructions a connection lower, which is estimated at under 2.5% of a connection's user plus kernel cycles, and the first plan's reading did not establish a 1% reduction. The load client does not count connections, so turnover is what the request asks for, not a measured count.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-multiworker, as recorded | 53 of 53 | +0.19% | +0.32% | -0.01% | |
| aa-multiworker, labels swapped | | -0.18% | +0.02% | -0.31% | A/A: **resolved** |
| change-multiworker | 53 of 53 | -0.58% | -0.32% | -0.80% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.95% to +1.83% (standard deviation 0.87%); the change's: -2.15% to +1.59%.

- The margin, `multiworker`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.135, p 0.240; Spearman's correlation with run order rho 0.129, p 0.351; zero inside -0.01% to +0.32%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 0.87%; Shapiro-Wilk p 0.071, Anderson-Darling p 0.180; models kept: normal and smoothed
- +2% of total cycles is +10.69% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 34 of 53 (resolution: 34; margin: 34) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 33 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 34 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 33 | yes | no |

## aa-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.19% | +0.32% | -0.01% | -2.95% to +1.83% | -0.18% | +0.02% | -0.31% |
| cycles, user | +0.29% | +0.69% | -0.41% | -5.30% to +4.12% | -0.27% | +0.45% | -0.68% |
| cycles, kernel | +0.15% | +0.27% | +0.05% | -2.41% to +1.58% | -0.15% | -0.05% | -0.27% |
| instructions, user | -0.06% | +0.25% | -0.18% | -1.69% to +1.51% | +0.06% | +0.18% | -0.24% |
| L1 instruction-cache misses, user | +0.59% | +0.95% | +0.01% | -4.15% to +4.87% | -0.59% | -0.01% | -0.90% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 23 | base-p26592 | base-p37584 | 113840 | 111926 | -1.68% | -2.99% to -0.98% | -2.37% | -1.63% | -1.01% | -1.39% |
| 4 | 50 | base-p32528 | base-p34240 | 113598 | 113962 | +0.48% | -3.60% to +3.24% | +0.33% | +0.52% | +1.15% | +0.94% |
| 5 | 16 | base-p21424 | base-p1840 | 113316 | 113118 | -0.32% | -2.21% to +1.13% | -1.94% | +0.05% | +0.85% | +3.19% |
| 8 | 46 | base-p22544 | base-p3376 | 112814 | 113799 | +0.32% | -0.45% to +1.71% | +0.69% | +0.15% | +0.13% | +3.19% |
| 9 | 17 | base-p36160 | base-p32064 | 114278 | 114450 | +0.15% | -0.16% to +1.11% | +0.65% | +0.04% | +0.92% | -1.08% |
| 12 | 3 | base-p25824 | base-p38336 | 114647 | 114862 | +0.31% | -0.09% to +1.77% | +0.29% | +0.55% | +0.62% | +0.25% |
| 13 | 39 | base-p17376 | base-p7248 | 113620 | 114193 | +0.63% | -2.82% to +2.52% | +1.27% | +0.49% | -0.16% | +0.84% |
| 16 | 7 | base-p35808 | base-p32464 | 113234 | 113392 | -0.18% | -1.10% to +0.67% | -0.17% | -0.19% | -0.37% | +0.21% |
| 17 | 21 | base-p1088 | base-p22096 | 114317 | 113814 | -0.44% | -0.95% to +0.08% | -0.46% | -0.22% | -0.35% | -2.00% |
| 20 | 2 | base-p15120 | base-p12160 | 113040 | 113800 | +0.52% | -0.25% to +2.88% | +2.29% | +0.29% | +0.65% | -1.61% |
| 21 | 12 | base-p15536 | base-p11808 | 113863 | 113790 | -0.19% | -2.33% to +3.32% | -1.52% | +0.15% | -0.20% | -3.39% |
| 24 | 28 | base-p6320 | base-p16928 | 113459 | 113808 | -0.01% | -0.42% to +3.44% | -2.00% | +0.47% | +1.51% | +0.46% |
| 25 | 18 | base-p5904 | base-p17280 | 114017 | 110687 | -2.95% | -3.56% to -2.02% | -5.30% | -2.41% | -1.69% | -4.05% |
| 28 | 51 | base-p2272 | base-p21632 | 113599 | 113269 | -0.36% | -1.43% to +0.66% | -0.45% | +0.05% | -0.48% | +2.67% |
| 29 | 24 | base-p37296 | base-p26896 | 113627 | 113589 | +0.04% | -2.04% to +0.89% | +0.22% | -0.00% | -0.15% | -0.64% |
| 32 | 38 | base-p6672 | base-p16656 | 112649 | 113085 | +0.74% | -0.96% to +1.04% | +0.46% | +0.78% | +0.25% | +0.53% |
| 33 | 14 | base-p36880 | base-p27312 | 113310 | 113706 | +0.03% | -0.03% to +1.93% | +1.92% | -0.23% | -0.34% | +1.11% |
| 36 | 41 | base-p1856 | base-p23072 | 113846 | 112701 | -0.83% | -5.23% to +0.88% | -2.65% | -0.42% | -0.23% | +0.97% |
| 37 | 47 | base-p33248 | base-p31856 | 113846 | 114625 | +0.90% | +0.23% to +1.33% | +2.71% | +0.50% | -0.20% | -0.65% |
| 40 | 22 | base-p15888 | base-p11408 | 112834 | 114346 | +1.62% | +0.72% to +2.60% | +3.50% | +1.18% | +0.51% | -0.54% |
| 41 | 33 | base-p26944 | base-p39424 | 113882 | 113049 | -0.17% | -2.34% to +1.26% | -1.33% | +0.16% | +0.91% | -0.26% |
| 44 | 48 | base-p7088 | base-p19312 | 112637 | 113366 | -0.29% | -0.54% to +2.46% | +0.27% | -0.09% | +0.30% | +0.01% |
| 45 | 19 | base-p16608 | base-p6592 | 114251 | 114501 | -0.01% | -0.40% to +0.63% | -0.11% | -0.09% | -0.37% | +0.89% |
| 48 | 53 | base-p27712 | base-p40592 | 113645 | 114507 | +0.96% | +0.53% to +1.97% | +1.38% | +0.97% | -0.50% | +1.56% |
| 49 | 34 | base-p37648 | base-p27008 | 114908 | 114601 | +0.30% | -3.08% to +1.82% | +0.53% | +0.25% | +0.45% | +1.60% |
| 52 | 52 | base-p12976 | base-p16256 | 113097 | 113529 | +0.58% | -0.84% to +2.20% | +2.47% | +0.15% | +0.48% | +2.66% |
| 53 | 32 | base-p16304 | base-p12080 | 114059 | 113443 | -0.54% | -2.68% to +0.64% | -1.89% | -0.25% | +0.09% | +0.95% |
| 56 | 31 | base-p1504 | base-p20528 | 113286 | 112558 | -0.63% | -1.04% to +1.77% | -1.52% | -0.40% | -0.58% | -0.59% |
| 57 | 15 | base-p10720 | base-p12528 | 114189 | 114225 | -0.03% | -1.15% to +1.08% | -1.11% | +0.17% | -0.18% | +0.77% |
| 60 | 6 | base-p21008 | base-p2192 | 112575 | 114283 | +1.83% | +0.50% to +2.95% | +4.12% | +1.31% | +0.37% | -0.49% |
| 61 | 30 | base-p31760 | base-p36528 | 111605 | 113559 | +1.71% | -0.52% to +3.27% | +2.73% | +1.48% | +1.18% | -0.77% |
| 64 | 45 | base-p11840 | base-p12848 | 113734 | 114180 | +0.22% | -0.18% to +0.97% | +0.02% | +0.41% | -0.27% | +3.77% |
| 65 | 8 | base-p5552 | base-p17680 | 112601 | 112781 | +0.19% | -2.69% to +1.26% | -2.23% | +0.81% | -0.41% | -0.97% |
| 68 | 37 | base-p32832 | base-p29200 | 113342 | 112986 | -0.97% | -1.89% to +1.23% | -3.35% | -0.40% | -0.34% | -0.42% |
| 69 | 20 | base-p31408 | base-p32768 | 113903 | 112381 | -1.04% | -1.71% to -0.47% | -1.48% | -1.08% | +0.05% | -1.13% |
| 72 | 40 | base-p32176 | base-p35664 | 113896 | 113563 | -0.15% | -0.58% to -0.01% | -0.90% | -0.05% | -0.32% | +0.84% |
| 73 | 1 | base-p320 | base-p22848 | 113391 | 113905 | +0.43% | -0.30% to +1.23% | +0.52% | +0.70% | -0.08% | +0.59% |
| 76 | 5 | base-p10304 | base-p12880 | 112582 | 113770 | +0.63% | +0.28% to +2.34% | +1.80% | +0.50% | -0.07% | +2.04% |
| 77 | 42 | base-p12560 | base-p9504 | 112781 | 113825 | +0.93% | -0.45% to +4.09% | +1.67% | +0.76% | -0.05% | +1.33% |
| 80 | 26 | base-p21776 | base-p1440 | 112921 | 113173 | +0.14% | -1.01% to +2.41% | -0.41% | +0.27% | +0.56% | -4.15% |
| 81 | 4 | base-p40624 | base-p27648 | 113292 | 114139 | +0.46% | -2.78% to +3.19% | +2.15% | +0.08% | -0.88% | +0.55% |
| 84 | 49 | base-p17728 | base-p5696 | 113271 | 113867 | +1.17% | -1.15% to +4.26% | +3.56% | +0.62% | +0.64% | +3.90% |
| 85 | 29 | base-p16960 | base-p6256 | 113802 | 112973 | -0.95% | -2.19% to +1.11% | -1.57% | -0.80% | -0.71% | -3.72% |
| 88 | 13 | base-p26176 | base-p38000 | 114755 | 113939 | -0.65% | -1.07% to +1.01% | -1.31% | -0.26% | +1.28% | +4.47% |
| 89 | 36 | base-p22192 | base-p832 | 113071 | 114133 | +1.29% | -2.86% to +2.68% | +3.25% | +0.84% | +0.30% | +1.41% |
| 92 | 35 | base-p11488 | base-p14400 | 112392 | 112836 | +0.36% | -1.91% to +2.12% | +0.93% | +0.23% | +0.75% | +4.87% |
| 93 | 9 | base-p20288 | base-p7008 | 113262 | 113003 | +0.41% | -3.01% to +2.04% | +1.60% | +0.07% | +0.44% | +1.24% |
| 96 | 11 | base-p736 | base-p22496 | 113743 | 114104 | +0.30% | -0.71% to +4.56% | +2.41% | -0.01% | +0.23% | +1.79% |
| 97 | 27 | base-p36576 | base-p31712 | 113354 | 113936 | +0.42% | -0.16% to +1.00% | +1.05% | +0.10% | -0.11% | -0.41% |
| 100 | 25 | base-p11072 | base-p16224 | 113129 | 111300 | -1.25% | -4.51% to -0.10% | -1.77% | -1.13% | -0.86% | -2.76% |
| 101 | 44 | base-p38064 | base-p25440 | 113480 | 112243 | -0.92% | -2.27% to -0.25% | -2.99% | -0.41% | -0.61% | +1.28% |
| 104 | 43 | base-p27360 | base-p37920 | 113003 | 114337 | +1.63% | -1.58% to +2.60% | +1.33% | +1.58% | +1.08% | +1.69% |
| 105 | 10 | base-p30992 | base-p33184 | 113600 | 113906 | +0.28% | -0.17% to +3.28% | +0.83% | +0.27% | -0.06% | +3.32% |

## change-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.58% | -0.32% | -0.80% | -2.15% to +1.59% | +0.59% | +0.81% | +0.34% |
| cycles, user | -2.55% | -2.23% | -2.85% | -6.49% to +1.49% | +2.65% | +2.94% | +2.30% |
| cycles, kernel | -0.06% | +0.11% | -0.40% | -1.39% to +1.61% | +0.06% | +0.40% | -0.11% |
| instructions, user | -2.84% | -2.75% | -2.93% | -4.12% to -1.32% | +2.93% | +3.01% | +2.82% |
| L1 instruction-cache misses, user | -2.01% | -1.37% | -2.39% | -6.49% to +4.43% | +2.06% | +2.45% | +1.39% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 23 | base-p26592 | head-p26592 | 113973 | 111664 | -2.03% | -4.06% to +1.68% | -6.49% | -0.99% | -3.09% | -1.89% |
| 3 | 50 | base-p32528 | head-p32528 | 113850 | 112706 | -0.98% | -1.83% to +0.88% | -2.96% | -0.11% | -2.67% | -5.32% |
| 6 | 16 | base-p21424 | head-p21424 | 113574 | 112520 | -0.81% | -1.44% to -0.38% | -3.07% | -0.42% | -2.56% | -1.37% |
| 7 | 46 | base-p22544 | head-p22544 | 114081 | 112851 | -1.59% | -1.73% to +2.56% | -5.31% | -0.57% | -3.24% | -2.39% |
| 10 | 17 | base-p36160 | head-p36160 | 112692 | 113293 | +0.67% | -4.00% to +2.37% | -0.84% | +1.03% | -2.13% | -2.65% |
| 11 | 3 | base-p25824 | head-p25824 | 113018 | 113222 | +0.41% | -0.81% to +1.71% | -1.32% | +0.81% | -2.10% | -2.67% |
| 14 | 39 | base-p17376 | head-p17376 | 113124 | 112828 | -0.11% | -1.40% to +1.19% | -2.23% | +0.44% | -2.74% | +0.88% |
| 15 | 7 | base-p35808 | head-p35808 | 112643 | 112972 | +0.03% | -0.41% to +1.99% | -1.00% | +0.46% | -1.32% | -1.33% |
| 18 | 21 | base-p1088 | head-p1088 | 113303 | 113089 | -0.70% | -3.49% to +1.19% | -4.04% | -0.01% | -2.75% | -2.25% |
| 19 | 2 | base-p15120 | head-p15120 | 113171 | 112859 | -0.50% | -1.21% to +1.55% | -2.86% | +0.05% | -2.81% | -3.33% |
| 22 | 12 | base-p15536 | head-p15536 | 113830 | 112561 | -1.67% | -3.32% to -0.20% | -4.94% | -0.91% | -2.84% | -3.47% |
| 23 | 28 | base-p6320 | head-p6320 | 113669 | 112574 | -1.03% | -1.44% to -0.43% | -2.47% | -0.90% | -3.39% | +1.46% |
| 26 | 18 | base-p5904 | head-p5904 | 112924 | 113422 | +1.32% | -0.56% to +2.87% | +1.17% | +1.37% | -1.84% | +0.68% |
| 27 | 51 | base-p2272 | head-p2272 | 114302 | 112982 | -1.15% | -1.97% to -0.38% | -2.76% | -0.51% | -2.01% | -0.43% |
| 30 | 24 | base-p37296 | head-p37296 | 114421 | 113522 | -0.68% | -0.94% to +5.84% | -3.73% | +0.18% | -2.78% | -3.04% |
| 31 | 38 | base-p6672 | head-p6672 | 114649 | 113019 | -2.15% | -3.73% to +0.63% | -6.16% | -1.21% | -3.71% | -4.87% |
| 34 | 14 | base-p36880 | head-p36880 | 113007 | 113571 | +0.65% | -2.50% to +1.12% | +0.49% | +0.55% | -3.29% | -0.83% |
| 35 | 41 | base-p1856 | head-p1856 | 112286 | 113100 | -0.09% | -1.03% to +2.09% | -0.50% | +0.19% | -2.86% | -0.50% |
| 38 | 47 | base-p33248 | head-p33248 | 113432 | 113941 | -0.67% | -2.12% to +2.91% | -0.75% | -0.66% | -2.91% | -3.74% |
| 39 | 22 | base-p15888 | head-p15888 | 113703 | 114089 | -0.49% | -1.59% to +1.67% | -3.28% | +0.42% | -3.05% | -6.49% |
| 42 | 33 | base-p26944 | head-p26944 | 113617 | 112980 | -0.80% | -1.68% to +1.09% | -2.60% | -0.23% | -2.93% | -2.96% |
| 43 | 48 | base-p7088 | head-p7088 | 113910 | 113026 | -0.56% | -2.06% to -0.04% | -2.81% | -0.05% | -1.92% | -2.98% |
| 46 | 19 | base-p16608 | head-p16608 | 114647 | 113244 | -1.07% | -1.38% to +1.17% | -2.83% | -0.66% | -2.84% | +3.07% |
| 47 | 53 | base-p27712 | head-p27712 | 114413 | 112929 | -1.29% | -2.17% to -0.24% | -3.68% | -0.60% | -3.91% | -4.86% |
| 50 | 34 | base-p37648 | head-p37648 | 113062 | 113376 | +0.53% | -0.89% to +0.90% | -2.25% | +1.00% | -1.71% | +1.33% |
| 51 | 52 | base-p12976 | head-p12976 | 113240 | 112225 | -1.36% | -3.17% to +1.18% | -5.13% | -0.50% | -2.93% | -3.49% |
| 54 | 32 | base-p16304 | head-p16304 | 114009 | 112882 | -0.98% | -2.04% to +3.19% | -4.36% | -0.06% | -2.89% | +1.76% |
| 55 | 31 | base-p1504 | head-p1504 | 113658 | 113509 | -0.93% | -4.34% to +3.11% | -1.82% | -0.72% | -3.74% | +0.01% |
| 58 | 15 | base-p10720 | head-p10720 | 114108 | 112457 | -1.45% | -5.02% to -0.52% | -4.91% | -0.63% | -4.12% | -4.85% |
| 59 | 6 | base-p21008 | head-p21008 | 112884 | 112755 | -0.58% | -1.90% to +2.85% | -1.15% | -0.45% | -2.46% | -2.01% |
| 62 | 30 | base-p31760 | head-p31760 | 113503 | 112579 | -0.63% | -4.28% to +0.52% | -2.55% | -0.25% | -3.05% | -5.41% |
| 63 | 45 | base-p11840 | head-p11840 | 112453 | 113166 | +0.68% | -0.15% to +1.88% | -1.27% | +1.14% | -1.94% | +4.43% |
| 66 | 8 | base-p5552 | head-p5552 | 113802 | 113025 | -0.81% | -2.62% to +0.78% | -2.58% | -0.40% | -3.30% | -2.70% |
| 67 | 37 | base-p32832 | head-p32832 | 113591 | 111928 | -1.59% | -2.70% to -1.01% | -4.56% | -0.96% | -3.31% | -2.19% |
| 70 | 20 | base-p31408 | head-p31408 | 113612 | 112906 | -0.90% | -1.73% to +3.76% | -2.85% | -0.41% | -2.70% | -1.23% |
| 71 | 40 | base-p32176 | head-p32176 | 111817 | 112963 | +0.95% | -2.23% to +3.11% | -0.63% | +1.04% | -2.26% | +3.12% |
| 74 | 1 | base-p320 | head-p320 | 113628 | 113181 | -0.28% | -1.95% to +0.25% | -3.23% | +0.66% | -3.13% | -1.93% |
| 75 | 5 | base-p10304 | head-p10304 | 112356 | 112019 | -0.32% | -1.66% to +1.04% | -2.55% | +0.05% | -3.12% | -3.47% |
| 78 | 42 | base-p12560 | head-p12560 | 113107 | 112630 | +0.01% | -2.61% to +2.22% | -1.40% | +0.33% | -3.62% | -1.87% |
| 79 | 26 | base-p21776 | head-p21776 | 114221 | 113611 | -1.81% | -8.02% to +0.79% | -4.93% | -1.10% | -2.91% | -4.87% |
| 82 | 4 | base-p40624 | head-p40624 | 114024 | 113614 | -0.34% | -3.21% to +1.23% | -0.63% | -0.42% | -2.86% | -2.11% |
| 83 | 49 | base-p17728 | head-p17728 | 113614 | 112809 | -0.80% | -1.39% to +0.34% | -2.51% | -0.16% | -3.00% | -1.92% |
| 86 | 29 | base-p16960 | head-p16960 | 113236 | 113413 | +0.32% | -0.98% to +0.95% | +0.23% | +0.20% | -2.74% | -0.27% |
| 87 | 13 | base-p26176 | head-p26176 | 113140 | 112536 | -0.30% | -1.43% to +0.18% | -3.52% | +0.54% | -2.79% | -2.07% |
| 90 | 36 | base-p22192 | head-p22192 | 113202 | 112707 | -0.57% | -0.73% to +0.16% | -1.97% | -0.22% | -2.43% | +0.65% |
| 91 | 35 | base-p11488 | head-p11488 | 112722 | 112934 | +0.24% | -1.26% to +3.68% | -2.26% | +0.87% | -2.48% | -2.15% |
| 94 | 9 | base-p20288 | head-p20288 | 113760 | 113783 | +0.02% | -0.88% to +1.86% | +0.11% | +0.01% | -3.29% | +2.89% |
| 95 | 11 | base-p736 | head-p736 | 111618 | 113368 | +1.59% | -2.17% to +3.60% | +1.49% | +1.61% | -1.71% | -1.09% |
| 98 | 27 | base-p36576 | head-p36576 | 113992 | 113489 | -0.07% | -2.41% to +1.10% | -1.89% | +0.11% | -3.23% | -1.82% |
| 99 | 25 | base-p11072 | head-p11072 | 112842 | 111423 | -1.39% | -2.11% to +0.47% | -4.63% | -0.64% | -2.79% | -4.55% |
| 102 | 44 | base-p38064 | head-p38064 | 112532 | 112829 | +0.86% | -1.65% to +3.01% | -0.45% | +1.16% | -2.19% | +3.25% |
| 103 | 43 | base-p27360 | head-p27360 | 113179 | 111425 | -1.87% | -2.54% to -1.43% | -3.96% | -1.39% | -3.64% | -4.74% |
| 106 | 10 | base-p30992 | head-p30992 | 113486 | 113316 | +0.11% | -1.41% to +1.36% | -0.74% | +0.18% | -2.41% | +0.22% |

## Code aligned beyond 16 bytes

`base`: 4042 input sections in `.text` (by alignment: 1: 167, 4: 91, 8: 43, 16: 3741), 0 aligned beyond 16 bytes.

`head`: 4041 input sections in `.text` (by alignment: 1: 167, 4: 91, 8: 43, 16: 3740), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

