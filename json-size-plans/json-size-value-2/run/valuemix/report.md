# json-value-size-2: `valuemix` across placements, the gated run

Run sealed-v2-9d1287e3-6888-470e-85c3-92309ac57223, plan sha256 5d468a368332bc009bd88e82c0388d4db542f8b93f45a9c6a09913a2aea3e6e6, inputs sha256 f52b4451c11eb25032ef56f598c6a86d526ac0f5d78fd4007dd972044e5303b4 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 06c473435b0e12ed6289a3312b7d4f66af574ff4, head 7177c1fa50b67708b56184a4ed46592501b5a1c0; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121723. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 2ef98e454f1afeb2677e7770f7e7b67239f1c5a223a42fd9053290207343a8fd, and link-orders.txt).

The workload as the plan declares it: GET /api/value-mix, the serde_json::Value rows made at start, by a fixed sequence of the worker's answers, the same in every binary: 50 rows for its first eight, then 10 to 100 rows, stepping by 37 rows an answer, on one worker: the size rule on mixed sizes. Replaces valuemixed, whose answers differ between two requests to one binary, which verification refuses.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-valuemix, as recorded | 53 of 53 | +0.00% | +0.36% | -0.58% | |
| aa-valuemix, labels swapped | | -0.00% | +0.59% | -0.30% | A/A: **resolved** |
| change-valuemix | 53 of 53 | -2.90% | -2.41% | -3.84% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.50% to +6.82% (standard deviation 2.63%); the change's: -8.02% to +4.01%.

- The margin, `valuemix`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -2.8e-1, p 0.047; Spearman's correlation with run order rho 0.094, p 0.507; zero inside -0.58% to +0.36%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 2.63%; Shapiro-Wilk p 0.384, Anderson-Darling p 0.474; models kept: normal and smoothed
- +2% of total cycles is +3.59% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 45 of 53 (resolution: 45; margin: 45) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 40 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 45 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 34 | yes | no |

## aa-valuemix: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.00% | +0.36% | -0.58% | -4.50% to +6.82% | -0.00% | +0.59% | -0.30% |
| cycles, user | +0.30% | +0.67% | -1.50% | -6.48% to +7.55% | -0.29% | +1.53% | -0.66% |
| cycles, kernel | +0.03% | +0.44% | -0.32% | -2.50% to +5.86% | +0.00% | +0.32% | -0.44% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.01% to +0.01% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.23% | +1.45% | -0.37% | -5.72% to +7.47% | -0.23% | +0.37% | -1.43% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 2 | base-p15120 | base-p12160 | 50542 | 52394 | +4.27% | -3.85% to +5.93% | +7.07% | +0.02% | +0.00% | -0.34% |
| 4 | 3 | base-p25824 | base-p38336 | 51659 | 50669 | -1.98% | -2.26% to -1.57% | -3.92% | +0.78% | +0.00% | -3.46% |
| 5 | 5 | base-p10304 | base-p12880 | 50082 | 51783 | +3.78% | +1.68% to +5.77% | +6.95% | +0.68% | +0.01% | -0.72% |
| 8 | 9 | base-p20288 | base-p7008 | 50325 | 49663 | -1.04% | -1.90% to +1.69% | -1.79% | +0.76% | +0.00% | -0.54% |
| 9 | 16 | base-p21424 | base-p1840 | 49932 | 50250 | +0.70% | -1.18% to +1.34% | +0.67% | +0.53% | +0.00% | +4.09% |
| 12 | 28 | base-p6320 | base-p16928 | 50989 | 49843 | -2.25% | -5.10% to +2.70% | -4.99% | +1.24% | -0.00% | +0.23% |
| 13 | 20 | base-p31408 | base-p32768 | 52399 | 50374 | -3.81% | -5.33% to -2.97% | -6.48% | +0.44% | -0.01% | -5.69% |
| 16 | 36 | base-p22192 | base-p832 | 49282 | 50404 | +1.65% | -0.25% to +5.99% | +2.70% | +0.75% | +0.00% | +3.55% |
| 17 | 35 | base-p11488 | base-p14400 | 51497 | 49757 | -2.78% | -7.90% to -0.78% | -3.50% | -2.22% | -0.01% | -4.19% |
| 20 | 6 | base-p21008 | base-p2192 | 50718 | 49580 | -1.95% | -2.35% to +0.94% | -2.04% | -1.43% | +0.00% | -0.40% |
| 21 | 32 | base-p16304 | base-p12080 | 52109 | 51129 | -1.59% | -2.40% to -0.43% | -2.06% | -1.33% | -0.00% | +0.46% |
| 24 | 17 | base-p36160 | base-p32064 | 49397 | 50181 | +1.04% | -0.64% to +3.30% | +1.24% | +1.69% | +0.00% | +1.88% |
| 25 | 53 | base-p27712 | base-p40592 | 50410 | 50399 | +0.26% | -2.33% to +1.01% | +0.76% | -0.36% | -0.00% | -0.37% |
| 28 | 19 | base-p16608 | base-p6592 | 50148 | 51442 | +0.78% | -8.10% to +4.05% | +1.76% | -1.00% | -0.00% | -2.21% |
| 29 | 7 | base-p35808 | base-p32464 | 51941 | 50234 | -2.68% | -4.95% to -0.96% | -5.05% | +1.34% | -0.01% | -3.56% |
| 32 | 46 | base-p22544 | base-p3376 | 49798 | 51988 | +4.40% | -5.97% to +6.41% | +6.53% | +1.76% | +0.01% | +5.19% |
| 33 | 31 | base-p1504 | base-p20528 | 52904 | 50452 | -4.30% | -10.22% to +10.05% | -6.14% | -1.86% | -0.01% | +2.86% |
| 36 | 42 | base-p12560 | base-p9504 | 50235 | 51330 | +2.17% | -11.80% to +5.79% | +4.80% | -1.08% | +0.00% | +2.47% |
| 37 | 18 | base-p5904 | base-p17280 | 50708 | 50484 | -0.04% | -3.97% to +3.70% | -0.72% | +0.81% | +0.00% | +1.45% |
| 40 | 1 | base-p320 | base-p22848 | 50214 | 50275 | +0.12% | -9.33% to +3.81% | +0.66% | -0.53% | +0.00% | +4.31% |
| 41 | 27 | base-p36576 | base-p31712 | 51740 | 51177 | -0.29% | -3.20% to +4.75% | -1.89% | +1.76% | +0.00% | -1.81% |
| 44 | 15 | base-p10720 | base-p12528 | 52236 | 50465 | -3.04% | -3.91% to -1.69% | -4.90% | -0.69% | -0.01% | +0.16% |
| 45 | 24 | base-p37296 | base-p26896 | 51138 | 50946 | +0.07% | -1.49% to +1.13% | +0.89% | -0.94% | +0.00% | +0.18% |
| 48 | 37 | base-p32832 | base-p29200 | 51715 | 49895 | -2.72% | -5.02% to -2.06% | -4.66% | -0.26% | -0.00% | -0.51% |
| 49 | 13 | base-p26176 | base-p38000 | 52477 | 56891 | +6.82% | -1.12% to +25.74% | +7.55% | +5.86% | +0.01% | +5.02% |
| 52 | 33 | base-p26944 | base-p39424 | 49820 | 49927 | -0.29% | -2.43% to +4.09% | +0.30% | -0.32% | -0.00% | +2.46% |
| 53 | 29 | base-p16960 | base-p6256 | 50281 | 49915 | -0.58% | -4.45% to +1.05% | -0.32% | -1.05% | +0.00% | -3.40% |
| 56 | 39 | base-p17376 | base-p7248 | 52069 | 51086 | -2.63% | -3.24% to +0.25% | -5.04% | +2.42% | -0.01% | +0.77% |
| 57 | 41 | base-p1856 | base-p23072 | 50371 | 50389 | +0.01% | -0.63% to +1.83% | +0.04% | +0.07% | -0.00% | +4.85% |
| 60 | 26 | base-p21776 | base-p1440 | 52479 | 50321 | -4.17% | -4.76% to +0.06% | -5.91% | -1.92% | -0.01% | -4.57% |
| 61 | 48 | base-p7088 | base-p19312 | 50717 | 50903 | +0.36% | -6.18% to +3.09% | +0.59% | +0.03% | +0.00% | -1.95% |
| 64 | 22 | base-p15888 | base-p11408 | 50294 | 52891 | +3.42% | +1.70% to +13.83% | +6.28% | -0.12% | +0.01% | +5.03% |
| 65 | 4 | base-p40624 | base-p27648 | 49960 | 49855 | -0.21% | -4.24% to +2.96% | -0.50% | +0.17% | +0.00% | -0.94% |
| 68 | 40 | base-p32176 | base-p35664 | 50894 | 50800 | +1.02% | -2.73% to +3.11% | +0.96% | +1.09% | +0.00% | +0.42% |
| 69 | 49 | base-p17728 | base-p5696 | 51895 | 50661 | -2.18% | -4.41% to +0.47% | -3.43% | +0.11% | +0.00% | -0.04% |
| 72 | 51 | base-p2272 | base-p21632 | 50664 | 49450 | -1.55% | -5.03% to -0.67% | -2.39% | -1.01% | -0.00% | -2.85% |
| 73 | 11 | base-p736 | base-p22496 | 51188 | 49343 | -4.42% | -6.72% to -3.31% | -5.88% | -2.50% | -0.01% | -5.72% |
| 76 | 34 | base-p37648 | base-p27008 | 49329 | 50978 | +3.71% | +1.20% to +5.22% | +7.18% | -1.11% | +0.01% | +3.36% |
| 77 | 47 | base-p33248 | base-p31856 | 49558 | 49180 | -0.76% | -4.42% to +3.67% | -1.51% | +0.18% | -0.00% | +3.73% |
| 80 | 23 | base-p26592 | base-p37584 | 50426 | 50368 | +0.06% | -5.71% to +1.49% | -1.04% | +1.41% | +0.00% | -3.89% |
| 81 | 45 | base-p11840 | base-p12848 | 49987 | 51517 | +3.29% | +2.73% to +7.81% | +6.70% | -0.79% | +0.01% | +6.35% |
| 84 | 52 | base-p12976 | base-p16256 | 49684 | 52088 | +4.84% | +2.80% to +6.12% | +6.91% | +2.27% | +0.01% | +1.81% |
| 85 | 8 | base-p5552 | base-p17680 | 48957 | 49631 | +1.56% | -1.01% to +2.64% | +2.23% | -0.01% | +0.00% | +5.92% |
| 88 | 21 | base-p1088 | base-p22096 | 50067 | 50799 | +1.04% | -0.33% to +2.15% | +0.89% | +1.34% | +0.00% | -3.34% |
| 89 | 12 | base-p15536 | base-p11808 | 50242 | 49685 | -1.26% | -7.07% to -0.14% | -1.50% | -1.05% | -0.00% | +1.51% |
| 92 | 30 | base-p31760 | base-p36528 | 50318 | 50876 | -0.04% | -4.76% to +1.89% | +0.46% | -0.65% | +0.00% | -1.55% |
| 93 | 14 | base-p36880 | base-p27312 | 50248 | 50689 | +1.39% | +0.35% to +2.49% | +0.57% | +1.54% | +0.00% | -0.49% |
| 96 | 50 | base-p32528 | base-p34240 | 49383 | 49966 | +1.11% | +0.40% to +1.81% | +1.50% | +0.47% | +0.00% | +0.32% |
| 97 | 43 | base-p27360 | base-p37920 | 51411 | 49260 | -4.50% | -5.58% to -1.96% | -6.25% | -0.84% | -0.01% | +7.47% |
| 100 | 10 | base-p30992 | base-p33184 | 50537 | 53001 | +2.92% | +1.03% to +6.70% | +6.80% | -0.26% | +0.01% | +3.48% |
| 101 | 38 | base-p6672 | base-p16656 | 51164 | 49928 | -3.14% | -9.21% to -0.93% | -5.84% | +0.43% | -0.01% | -0.04% |
| 104 | 44 | base-p38064 | base-p25440 | 50021 | 50916 | +3.08% | -9.31% to +18.09% | +2.92% | +3.29% | +0.01% | +1.31% |
| 105 | 25 | base-p11072 | base-p16224 | 50729 | 50573 | +0.00% | -1.79% to +0.56% | +0.45% | -1.09% | -0.00% | +1.59% |

## change-valuemix: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -2.90% | -2.41% | -3.84% | -8.02% to +4.01% | +2.98% | +3.99% | +2.47% |
| cycles, user | -4.58% | -3.97% | -5.99% | -12.55% to +3.16% | +4.83% | +6.38% | +4.15% |
| cycles, kernel | -0.50% | -0.13% | -0.79% | -5.89% to +3.42% | +0.52% | +0.80% | +0.14% |
| instructions, user | -3.34% | -3.34% | -3.34% | -3.35% to -3.33% | +3.46% | +3.46% | +3.45% |
| L1 instruction-cache misses, user | -3.53% | -2.27% | -4.23% | -11.09% to +1.73% | +3.66% | +4.41% | +2.36% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 2 | base-p15120 | head-p15120 | 50800 | 49482 | -2.20% | -5.19% to +1.34% | -4.23% | +0.53% | -3.34% | -0.40% |
| 3 | 3 | base-p25824 | head-p25824 | 52314 | 50166 | -3.13% | -12.06% to -1.94% | -5.41% | -0.71% | -3.35% | -6.80% |
| 6 | 5 | base-p10304 | head-p10304 | 50043 | 48453 | -3.38% | -9.94% to -2.73% | -6.11% | -1.19% | -3.34% | +0.15% |
| 7 | 9 | base-p20288 | head-p20288 | 50458 | 48361 | -3.99% | -4.53% to -2.84% | -5.99% | -1.48% | -3.34% | -4.97% |
| 10 | 16 | base-p21424 | head-p21424 | 50230 | 49693 | -1.24% | -2.02% to +5.76% | -2.78% | +1.01% | -3.33% | -0.76% |
| 11 | 28 | base-p6320 | head-p6320 | 50453 | 48375 | -4.12% | -4.79% to -2.41% | -6.91% | -0.19% | -3.34% | -4.18% |
| 14 | 20 | base-p31408 | head-p31408 | 52268 | 49043 | -6.17% | -15.29% to -5.92% | -10.47% | -1.82% | -3.35% | -9.59% |
| 15 | 36 | base-p22192 | head-p22192 | 49786 | 48406 | -2.88% | -3.74% to -1.87% | -4.31% | -1.12% | -3.34% | -6.25% |
| 18 | 35 | base-p11488 | head-p11488 | 53250 | 50056 | -6.09% | -12.56% to -2.35% | -9.55% | -1.45% | -3.35% | -1.12% |
| 19 | 6 | base-p21008 | head-p21008 | 50378 | 48806 | -3.19% | -13.08% to -0.82% | -7.11% | +1.59% | -3.34% | -1.25% |
| 22 | 32 | base-p16304 | head-p16304 | 51417 | 48989 | -4.72% | -6.48% to +27.43% | -7.94% | -0.26% | -3.34% | -4.12% |
| 23 | 17 | base-p36160 | head-p36160 | 50428 | 52870 | +4.01% | -0.65% to +8.58% | +3.16% | +3.42% | -3.33% | -2.52% |
| 26 | 53 | base-p27712 | head-p27712 | 50664 | 49516 | -1.40% | -4.92% to +0.67% | -2.45% | -0.12% | -3.34% | -4.24% |
| 27 | 19 | base-p16608 | head-p16608 | 50196 | 49567 | -1.18% | -1.55% to -1.07% | -2.46% | +0.66% | -3.34% | -2.16% |
| 30 | 7 | base-p35808 | head-p35808 | 51983 | 50236 | -2.90% | -4.00% to +10.67% | -4.38% | -0.68% | -3.34% | -2.02% |
| 31 | 46 | base-p22544 | head-p22544 | 50640 | 49894 | -1.62% | -8.30% to -0.69% | -3.17% | -0.10% | -3.34% | -2.82% |
| 34 | 31 | base-p1504 | head-p1504 | 50854 | 49716 | -1.61% | -6.44% to -0.71% | -3.87% | +0.23% | -3.34% | -1.67% |
| 35 | 42 | base-p12560 | head-p12560 | 49994 | 49259 | -1.28% | -1.95% to +3.56% | -1.56% | -0.26% | -3.34% | -3.21% |
| 38 | 18 | base-p5904 | head-p5904 | 51005 | 49048 | -3.84% | -10.65% to -1.13% | -5.88% | -1.24% | -3.34% | -3.35% |
| 39 | 1 | base-p320 | head-p320 | 49887 | 49461 | -0.85% | -2.29% to +0.01% | -2.79% | +0.94% | -3.33% | -3.69% |
| 42 | 27 | base-p36576 | head-p36576 | 51124 | 50009 | -2.18% | -5.22% to +2.75% | -3.79% | -0.09% | -3.34% | -1.19% |
| 43 | 15 | base-p10720 | head-p10720 | 52458 | 49507 | -6.51% | -7.26% to -4.52% | -9.68% | -0.90% | -3.34% | +0.88% |
| 46 | 24 | base-p37296 | head-p37296 | 53674 | 50481 | -5.96% | -16.47% to -0.62% | -6.06% | -5.89% | -3.35% | -11.09% |
| 47 | 37 | base-p32832 | head-p32832 | 51877 | 48489 | -6.32% | -15.10% to -5.07% | -8.75% | -3.19% | -3.35% | -6.45% |
| 50 | 13 | base-p26176 | head-p26176 | 51991 | 51184 | -0.99% | -3.54% to +7.13% | -1.57% | -0.26% | -3.34% | -1.63% |
| 51 | 33 | base-p26944 | head-p26944 | 49872 | 49389 | -1.31% | -1.78% to +4.61% | -1.78% | -0.09% | -3.34% | +0.38% |
| 54 | 29 | base-p16960 | head-p16960 | 49584 | 48388 | -2.13% | -6.97% to -1.57% | -3.01% | -1.36% | -3.34% | -4.23% |
| 55 | 39 | base-p17376 | head-p17376 | 51376 | 48181 | -6.30% | -11.77% to -5.85% | -10.87% | -0.77% | -3.35% | -3.09% |
| 58 | 41 | base-p1856 | head-p1856 | 49784 | 48946 | -1.52% | -2.67% to +6.58% | -2.59% | +0.10% | -3.33% | -4.74% |
| 59 | 26 | base-p21776 | head-p21776 | 53250 | 49328 | -8.02% | -8.98% to +3.55% | -12.55% | -2.02% | -3.35% | -5.02% |
| 62 | 48 | base-p7088 | head-p7088 | 50569 | 48668 | -4.13% | -4.97% to -3.03% | -6.84% | -0.46% | -3.34% | -6.44% |
| 63 | 22 | base-p15888 | head-p15888 | 51110 | 50217 | -1.65% | -4.53% to +5.17% | -3.81% | +1.04% | -3.34% | +0.08% |
| 66 | 4 | base-p40624 | head-p40624 | 50269 | 49218 | -2.41% | -3.73% to -1.84% | -4.57% | +0.47% | -3.34% | -1.54% |
| 67 | 40 | base-p32176 | head-p32176 | 50673 | 49045 | -3.04% | -3.53% to -1.54% | -4.40% | -0.62% | -3.34% | -3.53% |
| 70 | 49 | base-p17728 | head-p17728 | 51851 | 49002 | -5.74% | -9.18% to -3.57% | -9.69% | -0.82% | -3.35% | -5.49% |
| 71 | 51 | base-p2272 | head-p2272 | 51323 | 49431 | -3.35% | -7.41% to -0.46% | -3.90% | -2.68% | -3.34% | -8.40% |
| 74 | 11 | base-p736 | head-p736 | 51720 | 48550 | -6.13% | -6.34% to -5.07% | -8.85% | -1.73% | -3.34% | -5.93% |
| 75 | 34 | base-p37648 | head-p37648 | 50547 | 49729 | -0.66% | -4.34% to +6.80% | -2.10% | +1.15% | -3.34% | -0.27% |
| 78 | 47 | base-p33248 | head-p33248 | 51016 | 49039 | -3.96% | -4.82% to -0.45% | -6.06% | -0.79% | -3.34% | +1.73% |
| 79 | 23 | base-p26592 | head-p26592 | 50706 | 48845 | -4.11% | -8.90% to -2.41% | -5.57% | -2.28% | -3.34% | -7.82% |
| 82 | 45 | base-p11840 | head-p11840 | 50563 | 49412 | -2.76% | -4.27% to -1.31% | -3.97% | -0.56% | -3.34% | -6.35% |
| 83 | 52 | base-p12976 | head-p12976 | 50056 | 48656 | -2.80% | -4.93% to +1.47% | -5.27% | +0.28% | -3.34% | -0.42% |
| 86 | 8 | base-p5552 | head-p5552 | 50024 | 49047 | -2.41% | -3.00% to -0.38% | -3.49% | -0.94% | -3.34% | +1.07% |
| 87 | 21 | base-p1088 | head-p1088 | 51062 | 48344 | -4.95% | -10.52% to -1.78% | -6.26% | -3.43% | -3.35% | -4.23% |
| 90 | 12 | base-p15536 | head-p15536 | 49633 | 48870 | -1.90% | -3.66% to -1.06% | -3.70% | +0.33% | -3.34% | -1.97% |
| 91 | 30 | base-p31760 | head-p31760 | 50515 | 50183 | -1.14% | -1.63% to -0.52% | -1.56% | -0.13% | -3.34% | +0.43% |
| 94 | 14 | base-p36880 | head-p36880 | 51850 | 49201 | -5.04% | -5.75% to -2.27% | -6.99% | -2.32% | -3.34% | -5.59% |
| 95 | 50 | base-p32528 | head-p32528 | 50567 | 48908 | -2.47% | -4.76% to -0.53% | -4.58% | +0.56% | -3.34% | -3.68% |
| 98 | 43 | base-p27360 | head-p27360 | 51443 | 48435 | -6.46% | -6.95% to -4.74% | -9.03% | -2.52% | -3.35% | -5.49% |
| 99 | 10 | base-p30992 | head-p30992 | 50567 | 48491 | -4.21% | -6.17% to -3.70% | -7.31% | -1.34% | -3.34% | -5.08% |
| 102 | 38 | base-p6672 | head-p6672 | 51559 | 50460 | -2.03% | -9.94% to +0.75% | -5.15% | +2.03% | -3.34% | -4.10% |
| 103 | 44 | base-p38064 | head-p38064 | 49865 | 48932 | -1.60% | -1.97% to +8.05% | -2.69% | +0.10% | -3.34% | -2.27% |
| 106 | 25 | base-p11072 | head-p11072 | 50362 | 48431 | -3.95% | -7.76% to -1.81% | -6.71% | -0.50% | -3.34% | -5.40% |

## Code aligned beyond 16 bytes

`base`: 4253 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 47, 16: 3943), 0 aligned beyond 16 bytes.

`head`: 4254 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 47, 16: 3944), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

