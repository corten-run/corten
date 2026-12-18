# worker-timer-nowait: `multiworker` across placements, the gated run

Run sealed-v2-07e8832c-ac10-4f1a-9dd8-9dab5ef644cb, plan sha256 271b2c78a0227d32cc86ac444be66ba8d1593e2259be4be0459872b8909d5354, inputs sha256 b657d3bf6762844a5a58b0bd06ce8b8c4aa2117bd6d3fe33bed8fbb612fe1a63 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base f357a37284313b0172a3bbf9cb13e8a58453e564, head 4de78e63f0e2fea953f506e08fc568abd3509368; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121802. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 dbd43c134a5a2568e692fc246e055dc33b25c7ce483ca9591648c103691a10aa, and link-orders.txt).

The workload as the plan declares it: GET /unstaged, the kit's short text answer with no wait, on two per-core workers of one App::per_core(): the multiworker probe unchanged. Neither side waits with corten::time. Head's workers run its park and unpark hooks at every park and wake, each a look at a thread-local queue slot that stays empty, since the queue, its timerfd and its backstop task start only at a worker's first corten::time wait (kind 1, the no-wait control for the change's park hooks). Ordinary class: no deliberate wait, pipelining or compression.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-multiworker, as recorded | 53 of 53 | -0.03% | +0.49% | -0.34% | |
| aa-multiworker, labels swapped | | +0.05% | +0.35% | -0.48% | A/A: **resolved** |
| change-multiworker | 53 of 53 | +0.18% | +0.72% | -0.51% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -11.95% to +4.52% (standard deviation 2.78%); the change's: -4.58% to +19.32%.

- The margin, `multiworker`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.6e-1, p 0.269; Spearman's correlation with run order rho 0.236, p 0.086; zero inside -0.34% to +0.49%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 2.78%; Shapiro-Wilk p 2.1e-4, Anderson-Darling p 0.003; models kept: smoothed
- +2% of total cycles is +9.10% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 43 of 53 (resolution: 42; margin: 43) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 41 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 42 | yes | no |
| Change: margin | 33rd value `< 0.02` | 43 | yes | yes |

## aa-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.03% | +0.49% | -0.34% | -11.95% to +4.52% | +0.05% | +0.35% | -0.48% |
| cycles, user | +0.32% | +1.11% | -1.09% | -18.95% to +11.22% | -0.27% | +1.10% | -0.83% |
| cycles, kernel | -0.11% | +0.19% | -0.43% | -9.84% to +5.53% | +0.12% | +0.43% | -0.17% |
| instructions, user | +0.11% | +0.25% | -0.10% | -1.19% to +1.24% | -0.11% | +0.10% | -0.25% |
| L1 instruction-cache misses, user | +0.51% | +1.38% | -1.15% | -9.74% to +9.34% | -0.50% | +1.19% | -1.35% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 53 | base-p27712 | base-p40592 | 29138 | 28968 | -0.72% | -1.51% to +1.66% | -1.92% | -0.37% | -0.01% | +0.23% |
| 4 | 7 | base-p35808 | base-p32464 | 28643 | 29712 | +2.85% | -3.03% to +5.37% | +11.22% | +0.58% | +0.63% | +2.29% |
| 5 | 49 | base-p17728 | base-p5696 | 29074 | 29415 | +1.04% | -2.53% to +1.33% | +0.28% | +0.49% | -0.25% | -2.48% |
| 8 | 40 | base-p32176 | base-p35664 | 30255 | 28910 | -5.84% | -21.09% to +2.75% | -9.08% | -4.92% | +0.16% | +1.75% |
| 9 | 25 | base-p11072 | base-p16224 | 28459 | 29199 | +2.68% | -0.30% to +12.33% | +4.46% | +2.55% | +0.26% | +3.04% |
| 12 | 32 | base-p16304 | base-p12080 | 29317 | 29251 | -0.34% | -16.15% to +11.21% | +0.58% | -0.61% | -0.37% | +3.73% |
| 13 | 1 | base-p320 | base-p22848 | 29343 | 28980 | -1.47% | -18.79% to +0.96% | -1.93% | -1.35% | +0.13% | -4.99% |
| 16 | 23 | base-p26592 | base-p37584 | 30137 | 31375 | -2.76% | -7.08% to +24.57% | -3.29% | -2.59% | -0.27% | -0.21% |
| 17 | 42 | base-p12560 | base-p9504 | 29085 | 28642 | -1.52% | -2.87% to +0.25% | -6.82% | -0.11% | +0.96% | -4.58% |
| 20 | 48 | base-p7088 | base-p19312 | 28860 | 29123 | +0.45% | +0.27% to +1.97% | +2.37% | +0.07% | -0.06% | -4.12% |
| 21 | 11 | base-p736 | base-p22496 | 30579 | 28722 | -5.67% | -11.80% to -1.72% | -13.49% | -3.25% | +0.36% | -4.48% |
| 24 | 6 | base-p21008 | base-p2192 | 29726 | 29697 | -2.80% | -14.79% to +7.99% | -7.03% | -1.54% | -0.27% | -3.51% |
| 25 | 45 | base-p11840 | base-p12848 | 28991 | 29608 | +2.95% | +0.79% to +6.12% | +6.97% | +1.88% | +0.47% | +1.32% |
| 28 | 35 | base-p11488 | base-p14400 | 29119 | 29703 | -0.51% | -11.38% to +13.71% | -2.07% | -0.06% | +0.36% | +4.90% |
| 29 | 22 | base-p15888 | base-p11408 | 29300 | 28511 | -2.54% | -4.46% to -0.91% | -6.63% | -1.38% | +0.30% | -8.23% |
| 32 | 33 | base-p26944 | base-p39424 | 30167 | 29049 | -3.70% | -12.53% to +11.76% | -6.88% | -2.73% | +0.81% | -1.18% |
| 33 | 47 | base-p33248 | base-p31856 | 29180 | 28954 | -0.22% | -1.37% to +2.00% | -1.69% | +0.50% | +0.45% | +0.99% |
| 36 | 18 | base-p5904 | base-p17280 | 29012 | 28744 | -1.24% | -7.64% to +21.81% | -2.46% | -0.90% | -0.10% | +2.95% |
| 37 | 30 | base-p31760 | base-p36528 | 29685 | 29431 | -1.82% | -2.69% to +2.04% | -2.00% | -1.52% | -0.30% | +1.38% |
| 40 | 21 | base-p1088 | base-p22096 | 29077 | 29062 | -0.46% | -0.94% to +3.47% | -0.14% | -0.14% | -0.46% | -8.02% |
| 41 | 24 | base-p37296 | base-p26896 | 28970 | 29083 | +0.06% | -11.25% to +1.41% | +1.83% | -0.43% | -0.44% | +1.77% |
| 44 | 39 | base-p17376 | base-p7248 | 28745 | 28890 | +0.72% | -4.97% to +3.55% | +6.04% | -0.70% | -1.19% | +4.81% |
| 45 | 4 | base-p40624 | base-p27648 | 28997 | 28935 | -0.15% | -0.59% to +3.87% | -3.57% | +1.00% | +0.18% | -3.13% |
| 48 | 26 | base-p21776 | base-p1440 | 28739 | 29115 | +1.31% | -10.28% to +6.05% | +2.36% | +1.03% | +0.45% | -2.58% |
| 49 | 31 | base-p1504 | base-p20528 | 32203 | 32317 | +2.14% | -3.93% to +14.93% | +1.73% | +2.24% | +0.89% | +1.96% |
| 52 | 46 | base-p22544 | base-p3376 | 29218 | 29134 | +0.51% | -21.22% to +10.96% | +2.42% | -0.01% | +0.64% | -1.20% |
| 53 | 51 | base-p2272 | base-p21632 | 29505 | 28785 | -3.43% | -7.43% to +25.29% | -7.76% | -2.20% | -0.13% | +0.23% |
| 56 | 17 | base-p36160 | base-p32064 | 29399 | 29250 | -0.01% | -17.21% to +3.37% | +1.78% | -0.50% | +0.14% | +0.90% |
| 57 | 13 | base-p26176 | base-p38000 | 28986 | 28971 | +0.45% | -1.64% to +4.10% | +1.11% | +0.27% | -0.26% | -2.96% |
| 60 | 9 | base-p20288 | base-p7008 | 28792 | 29374 | +3.01% | -0.57% to +21.93% | +9.77% | +1.24% | +0.17% | +4.01% |
| 61 | 34 | base-p37648 | base-p27008 | 28943 | 29244 | +0.90% | -0.05% to +1.62% | -0.30% | +1.15% | +0.55% | -1.35% |
| 64 | 3 | base-p25824 | base-p38336 | 28531 | 29402 | +3.05% | +0.81% to +4.28% | +9.33% | +1.72% | -0.15% | +2.09% |
| 65 | 36 | base-p22192 | base-p832 | 29514 | 29224 | +0.49% | -3.21% to +14.80% | +2.07% | +0.19% | +0.36% | +4.52% |
| 68 | 28 | base-p6320 | base-p16928 | 29956 | 33020 | +4.52% | -7.35% to +63.55% | +1.02% | +5.53% | -0.08% | +4.45% |
| 69 | 37 | base-p32832 | base-p29200 | 29910 | 29251 | -2.58% | -7.55% to +2.72% | -7.05% | -1.26% | +0.36% | -1.92% |
| 72 | 38 | base-p6672 | base-p16656 | 29395 | 30364 | -0.52% | -11.94% to +6.06% | -2.62% | +0.10% | +0.11% | +9.34% |
| 73 | 29 | base-p16960 | base-p6256 | 28999 | 29619 | +2.89% | -0.93% to +8.21% | +6.77% | +1.83% | +0.25% | +4.04% |
| 76 | 27 | base-p36576 | base-p31712 | 30668 | 29387 | -4.46% | -12.91% to +9.84% | -7.17% | -3.62% | +0.64% | -6.78% |
| 77 | 8 | base-p5552 | base-p17680 | 29135 | 29102 | -0.05% | -4.12% to +1.04% | +0.88% | -0.50% | -0.13% | -2.36% |
| 80 | 19 | base-p16608 | base-p6592 | 29078 | 28812 | -1.40% | -7.50% to +0.81% | -1.09% | -1.48% | -0.91% | -0.72% |
| 81 | 16 | base-p21424 | base-p1840 | 28906 | 28996 | -0.03% | -1.08% to +5.53% | +0.74% | -0.16% | -0.31% | +0.51% |
| 84 | 20 | base-p31408 | base-p32768 | 29172 | 29205 | +0.97% | -1.64% to +27.46% | +2.14% | +0.64% | -0.21% | +7.01% |
| 85 | 2 | base-p15120 | base-p12160 | 28728 | 28852 | -0.13% | -1.92% to +2.06% | +0.32% | -0.39% | -0.19% | -3.10% |
| 88 | 12 | base-p15536 | base-p11808 | 30665 | 31102 | +1.92% | -5.92% to +4.22% | -0.45% | +1.73% | +0.03% | +1.29% |
| 89 | 41 | base-p1856 | base-p23072 | 29458 | 29762 | +0.92% | -1.23% to +4.33% | -3.27% | +1.56% | +0.97% | +5.26% |
| 92 | 14 | base-p36880 | base-p27312 | 29101 | 28793 | -0.31% | -3.94% to +1.44% | -0.09% | -0.36% | -0.65% | -9.74% |
| 93 | 43 | base-p27360 | base-p37920 | 29174 | 29820 | +2.19% | -2.13% to +12.60% | +2.67% | +2.08% | +0.47% | +2.82% |
| 96 | 15 | base-p10720 | base-p12528 | 29338 | 30613 | +4.28% | -2.08% to +12.38% | +8.58% | +3.06% | -0.53% | -2.81% |
| 97 | 44 | base-p38064 | base-p25440 | 33794 | 29267 | -11.95% | -31.33% to +2.36% | -18.95% | -9.84% | +1.24% | -1.15% |
| 100 | 5 | base-p10304 | base-p12880 | 29257 | 29283 | +1.07% | -0.56% to +21.15% | +0.37% | +1.47% | -0.22% | +0.28% |
| 101 | 50 | base-p32528 | base-p34240 | 30634 | 30960 | +0.52% | -10.63% to +13.63% | +2.00% | +0.07% | +0.00% | +1.03% |
| 104 | 10 | base-p30992 | base-p33184 | 28954 | 28839 | +0.05% | -1.95% to +1.67% | +2.46% | -0.60% | -0.50% | +2.05% |
| 105 | 52 | base-p12976 | base-p16256 | 39196 | 35723 | -0.40% | -41.44% to +42.16% | +3.98% | -1.95% | +0.53% | +2.88% |

## change-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.18% | +0.72% | -0.51% | -4.58% to +19.32% | -0.18% | +0.54% | -0.71% |
| cycles, user | +0.04% | +2.01% | -1.65% | -10.56% to +37.87% | -0.04% | +1.68% | -1.93% |
| cycles, kernel | +0.08% | +0.51% | -0.31% | -4.37% to +14.24% | -0.08% | +0.32% | -0.50% |
| instructions, user | +0.37% | +0.53% | +0.21% | -0.63% to +1.44% | -0.36% | -0.21% | -0.53% |
| L1 instruction-cache misses, user | +0.53% | +1.37% | -1.08% | -7.02% to +11.49% | -0.52% | +1.09% | -1.35% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 53 | base-p27712 | head-p27712 | 29043 | 29485 | +1.52% | -1.44% to +4.28% | +6.68% | +0.08% | -0.06% | +2.56% |
| 3 | 7 | base-p35808 | head-p35808 | 28967 | 29399 | +2.28% | -37.29% to +22.70% | +4.89% | +1.58% | +1.38% | +4.47% |
| 6 | 49 | base-p17728 | head-p17728 | 29202 | 29211 | +0.72% | -1.48% to +1.59% | +2.77% | +0.30% | +0.37% | -6.42% |
| 7 | 40 | base-p32176 | head-p32176 | 28975 | 29262 | +1.64% | -1.28% to +15.12% | +7.03% | +0.18% | +0.31% | +5.71% |
| 10 | 25 | base-p11072 | head-p11072 | 29030 | 29127 | +1.15% | -3.99% to +13.89% | +2.15% | +0.88% | +0.55% | +3.08% |
| 11 | 32 | base-p16304 | head-p16304 | 29336 | 29055 | -0.60% | -13.76% to +0.35% | -1.48% | -0.56% | +0.73% | +3.70% |
| 14 | 1 | base-p320 | head-p320 | 29253 | 30929 | +3.52% | -1.59% to +10.95% | +5.78% | +2.84% | +0.65% | +0.77% |
| 15 | 23 | base-p26592 | head-p26592 | 29644 | 30306 | +2.24% | -1.85% to +5.92% | +2.50% | +2.18% | +0.43% | +1.50% |
| 18 | 42 | base-p12560 | head-p12560 | 29295 | 29050 | -0.69% | -3.54% to +2.51% | -2.22% | -0.25% | +0.47% | -3.86% |
| 19 | 48 | base-p7088 | head-p7088 | 29147 | 29024 | -0.36% | -8.35% to +26.81% | -0.86% | -0.22% | -0.36% | -5.69% |
| 22 | 11 | base-p736 | head-p736 | 29016 | 29205 | +0.35% | -1.24% to +18.08% | -3.85% | +1.73% | +0.91% | +11.49% |
| 23 | 6 | base-p21008 | head-p21008 | 28930 | 29762 | +3.19% | +0.68% to +38.44% | +8.23% | +1.84% | -0.30% | +4.92% |
| 26 | 45 | base-p11840 | head-p11840 | 28850 | 29434 | +0.37% | -2.19% to +9.80% | +3.63% | -0.28% | +0.25% | +3.54% |
| 27 | 35 | base-p11488 | head-p11488 | 29303 | 28641 | -1.94% | -9.19% to -0.24% | -5.51% | -0.93% | +0.45% | -3.71% |
| 30 | 22 | base-p15888 | head-p15888 | 29777 | 28628 | -3.55% | -4.44% to -1.98% | -10.32% | -1.53% | +0.47% | -7.02% |
| 31 | 33 | base-p26944 | head-p26944 | 29217 | 28954 | +0.05% | -10.35% to +12.79% | -3.12% | +0.96% | +0.92% | +4.74% |
| 34 | 47 | base-p33248 | head-p33248 | 32450 | 30863 | -3.87% | -17.44% to +19.66% | -3.98% | -3.48% | -0.08% | -0.26% |
| 35 | 18 | base-p5904 | head-p5904 | 28944 | 29101 | +0.41% | -2.16% to +4.91% | +1.21% | +0.17% | +0.54% | -2.66% |
| 38 | 30 | base-p31760 | head-p31760 | 28695 | 30877 | +6.83% | +1.20% to +15.98% | +13.77% | +4.91% | +0.59% | +3.91% |
| 39 | 21 | base-p1088 | head-p1088 | 29250 | 30204 | +2.15% | -10.01% to +20.13% | +2.69% | +2.01% | +0.81% | +1.69% |
| 42 | 24 | base-p37296 | head-p37296 | 30056 | 28883 | -3.88% | -11.12% to +4.55% | -6.57% | -3.07% | -0.55% | -6.51% |
| 43 | 39 | base-p17376 | head-p17376 | 30115 | 29222 | +1.30% | -6.77% to +12.78% | +3.25% | +0.79% | +0.59% | -2.88% |
| 46 | 4 | base-p40624 | head-p40624 | 29222 | 29089 | -0.26% | -1.13% to +4.55% | +2.43% | -0.83% | +0.03% | -1.08% |
| 47 | 26 | base-p21776 | head-p21776 | 28954 | 29247 | +0.72% | +0.11% to +25.30% | -1.81% | +1.64% | +0.53% | +1.97% |
| 50 | 31 | base-p1504 | head-p1504 | 29265 | 28797 | -0.51% | -2.48% to +1.44% | -1.21% | -0.31% | +0.22% | +3.21% |
| 51 | 46 | base-p22544 | head-p22544 | 28829 | 29312 | +2.12% | +0.81% to +20.14% | +7.63% | +0.78% | -0.04% | +0.53% |
| 54 | 51 | base-p2272 | head-p2272 | 29297 | 28781 | -1.36% | -4.03% to -0.43% | -4.25% | -0.53% | +0.22% | -1.10% |
| 55 | 17 | base-p36160 | head-p36160 | 29037 | 28516 | -2.25% | -8.28% to +0.55% | -6.53% | -1.05% | -0.26% | -1.55% |
| 58 | 13 | base-p26176 | head-p26176 | 31317 | 33130 | +6.51% | -19.30% to +68.80% | +13.18% | +4.45% | -0.36% | +0.02% |
| 59 | 9 | base-p20288 | head-p20288 | 30305 | 34806 | +19.32% | -1.69% to +63.11% | +37.87% | +14.24% | -0.41% | +10.47% |
| 62 | 34 | base-p37648 | head-p37648 | 29250 | 29226 | +0.81% | -10.61% to +9.24% | +2.66% | +0.32% | +0.62% | -6.32% |
| 63 | 3 | base-p25824 | head-p25824 | 29691 | 28676 | -2.92% | -11.22% to +1.17% | -3.89% | -2.57% | -0.36% | -1.79% |
| 66 | 36 | base-p22192 | head-p22192 | 28854 | 28929 | -1.01% | -2.64% to +1.93% | -0.15% | -1.50% | +0.08% | +6.53% |
| 67 | 28 | base-p6320 | head-p6320 | 29316 | 28845 | -2.27% | -8.98% to +7.74% | -5.03% | -1.49% | +0.59% | -0.49% |
| 70 | 37 | base-p32832 | head-p32832 | 29614 | 29283 | +0.07% | -4.22% to +6.18% | -1.65% | +0.56% | +0.17% | +1.29% |
| 71 | 38 | base-p6672 | head-p6672 | 28927 | 29481 | +2.06% | +0.81% to +15.85% | +1.52% | +2.57% | +1.27% | +0.96% |
| 74 | 29 | base-p16960 | head-p16960 | 28879 | 28986 | +0.72% | -0.82% to +1.46% | +2.02% | +0.03% | +0.21% | +0.26% |
| 75 | 27 | base-p36576 | head-p36576 | 29074 | 29282 | +0.27% | -6.09% to +1.00% | -0.12% | +0.06% | +0.94% | +0.02% |
| 78 | 8 | base-p5552 | head-p5552 | 28888 | 29011 | -0.13% | -5.70% to +2.47% | +1.15% | -0.47% | +0.23% | -6.94% |
| 79 | 19 | base-p16608 | head-p16608 | 30814 | 29377 | -4.58% | -7.68% to +0.29% | -1.86% | -4.37% | -0.35% | +1.37% |
| 82 | 16 | base-p21424 | head-p21424 | 28687 | 28903 | +0.70% | -2.57% to +1.69% | -2.47% | +1.29% | +1.44% | +1.89% |
| 83 | 20 | base-p31408 | head-p31408 | 29077 | 29412 | +0.96% | -0.23% to +9.16% | +1.60% | +0.79% | +0.18% | -2.25% |
| 86 | 2 | base-p15120 | head-p15120 | 28900 | 28916 | +0.84% | -10.17% to +13.57% | +2.01% | +0.51% | -0.62% | -6.28% |
| 87 | 12 | base-p15536 | head-p15536 | 30373 | 29101 | -4.15% | -9.73% to +2.45% | -6.18% | -2.79% | +0.87% | +0.63% |
| 90 | 41 | base-p1856 | head-p1856 | 29137 | 30718 | +5.62% | +0.31% to +23.33% | +12.59% | +4.36% | -0.63% | -2.86% |
| 91 | 14 | base-p36880 | head-p36880 | 29225 | 29084 | -0.96% | -19.33% to +1.59% | +1.06% | -1.51% | -0.01% | +1.66% |
| 94 | 43 | base-p27360 | head-p27360 | 30251 | 29010 | -4.46% | -10.25% to +0.33% | -10.56% | -2.89% | +0.50% | +1.70% |
| 95 | 15 | base-p10720 | head-p10720 | 29029 | 29204 | +0.18% | -1.37% to +2.47% | +0.04% | +0.53% | +1.05% | +5.65% |
| 98 | 44 | base-p38064 | head-p38064 | 29544 | 28802 | -2.49% | -8.37% to -0.71% | -7.24% | -1.47% | +0.55% | +1.16% |
| 99 | 5 | base-p10304 | head-p10304 | 29841 | 28859 | -3.26% | -20.58% to +0.34% | -3.50% | -3.19% | +0.10% | -4.00% |
| 102 | 50 | base-p32528 | head-p32528 | 29170 | 28947 | -0.94% | -3.16% to +1.77% | -4.95% | +0.22% | +0.90% | -1.24% |
| 103 | 10 | base-p30992 | head-p30992 | 30544 | 30161 | -2.37% | -15.44% to +2.11% | +2.76% | -3.78% | -0.57% | -3.51% |
| 106 | 52 | base-p12976 | head-p12976 | 30047 | 29032 | -2.68% | -7.67% to +2.53% | -2.69% | -2.53% | +0.54% | -4.67% |

## Code aligned beyond 16 bytes

`base`: 4121 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3817), 0 aligned beyond 16 bytes.

`head`: 4136 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 45, 16: 3828), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

