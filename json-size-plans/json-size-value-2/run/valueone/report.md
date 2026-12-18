# json-value-size-2: `valueone` across placements, the gated run

Run sealed-v2-d6b33e87-070b-41d3-8860-a5b58c225cee, plan sha256 5d468a368332bc009bd88e82c0388d4db542f8b93f45a9c6a09913a2aea3e6e6, inputs sha256 f52b4451c11eb25032ef56f598c6a86d526ac0f5d78fd4007dd972044e5303b4 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 06c473435b0e12ed6289a3312b7d4f66af574ff4, head 7177c1fa50b67708b56184a4ed46592501b5a1c0; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121721. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 62547c345a1556403fd9b777276b0ee76dc077e5bf796a2addaf150b18a411e1, and link-orders.txt).

The workload as the plan declares it: GET /api/value, a static serde_json::Value of 50 rows (about 4 KB) served identity through the API stages on one worker: a sized vector against one grown from 128 bytes.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-valueone, as recorded | 53 of 53 | -0.51% | +0.76% | -0.92% | |
| aa-valueone, labels swapped | | +0.52% | +0.93% | -0.75% | A/A: **resolved** |
| change-valueone | 53 of 53 | -2.98% | -2.14% | -3.63% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.80% to +10.09% (standard deviation 3.15%); the change's: -9.36% to +2.30%.

- The margin, `valueone`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.222, p 0.062; Spearman's correlation with run order rho -1.0e-1, p 0.468; zero inside -0.92% to +0.76%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 3.15%; Shapiro-Wilk p 9.5e-4, Anderson-Darling p 0.006; models kept: smoothed
- +2% of total cycles is +3.80% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 47 of 53 (resolution: 47; margin: 47) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 39 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 47 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 34 | yes | no |

## aa-valueone: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.51% | +0.76% | -0.92% | -4.80% to +10.09% | +0.52% | +0.93% | -0.75% |
| cycles, user | -0.50% | +0.37% | -1.12% | -8.31% to +16.46% | +0.52% | +1.15% | -0.32% |
| cycles, kernel | +0.21% | +0.46% | +0.03% | -1.70% to +7.54% | -0.21% | -0.03% | -0.45% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.01% to +0.02% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.77% | -0.47% | -1.10% | -7.28% to +9.98% | +0.87% | +1.12% | +0.49% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 12 | base-p15536 | base-p11808 | 45987 | 46086 | -0.34% | -1.00% to +0.74% | -0.75% | +0.15% | +0.00% | -0.77% |
| 4 | 35 | base-p11488 | base-p14400 | 45125 | 45555 | +1.59% | -5.19% to +4.12% | +2.33% | +0.77% | +0.00% | +3.24% |
| 5 | 14 | base-p36880 | base-p27312 | 46669 | 45615 | -2.37% | -16.94% to +0.33% | -3.54% | -1.04% | -0.00% | -5.94% |
| 8 | 6 | base-p21008 | base-p2192 | 47530 | 45189 | -4.80% | -5.11% to -3.63% | -8.31% | +0.06% | -0.01% | -1.10% |
| 9 | 37 | base-p32832 | base-p29200 | 45522 | 45402 | -0.53% | -1.78% to +1.68% | -1.07% | +0.14% | -0.00% | -4.54% |
| 12 | 9 | base-p20288 | base-p7008 | 45924 | 45231 | -1.51% | -8.24% to +1.64% | -1.33% | -1.70% | -0.00% | -0.72% |
| 13 | 27 | base-p36576 | base-p31712 | 45492 | 46969 | +3.33% | +1.56% to +4.29% | +6.13% | +0.16% | +0.01% | -1.11% |
| 16 | 48 | base-p7088 | base-p19312 | 46323 | 50453 | +10.09% | -11.17% to +21.72% | +12.37% | +7.54% | +0.01% | +9.98% |
| 17 | 32 | base-p16304 | base-p12080 | 45446 | 46270 | +2.55% | -1.80% to +7.71% | +3.33% | +1.73% | +0.00% | -4.89% |
| 20 | 5 | base-p10304 | base-p12880 | 45902 | 49570 | +6.96% | +2.75% to +17.70% | +11.37% | +2.13% | +0.01% | +2.32% |
| 21 | 21 | base-p1088 | base-p22096 | 45610 | 45983 | +0.79% | +0.35% to +2.12% | +0.76% | +1.32% | +0.00% | -0.63% |
| 24 | 52 | base-p12976 | base-p16256 | 46073 | 45657 | +0.88% | -3.23% to +3.51% | +0.83% | +1.21% | -0.00% | +0.80% |
| 25 | 42 | base-p12560 | base-p9504 | 44771 | 46890 | +4.79% | +3.90% to +5.34% | +8.68% | +0.46% | +0.01% | +4.85% |
| 28 | 11 | base-p736 | base-p22496 | 45047 | 45546 | +1.46% | -6.86% to +2.07% | +0.30% | +2.31% | +0.00% | -0.76% |
| 29 | 30 | base-p31760 | base-p36528 | 47284 | 46152 | -2.03% | -3.70% to +11.76% | -2.76% | -0.96% | -0.00% | +1.35% |
| 32 | 34 | base-p37648 | base-p27008 | 45602 | 46104 | +1.10% | -0.65% to +1.95% | +0.41% | +0.88% | +0.00% | -2.13% |
| 33 | 16 | base-p21424 | base-p1840 | 46166 | 45554 | -1.19% | -3.28% to +0.40% | -1.50% | -0.42% | -0.00% | +1.06% |
| 36 | 2 | base-p15120 | base-p12160 | 45851 | 45743 | -0.45% | -1.23% to +2.78% | -0.94% | +0.43% | -0.00% | -1.61% |
| 37 | 20 | base-p31408 | base-p32768 | 45331 | 45269 | -0.68% | -3.06% to +0.68% | -0.22% | -1.06% | -0.01% | -1.93% |
| 40 | 33 | base-p26944 | base-p39424 | 47950 | 46743 | -2.86% | -5.90% to +13.81% | -3.56% | -1.59% | -0.01% | -1.03% |
| 41 | 53 | base-p27712 | base-p40592 | 46682 | 45225 | -3.37% | -7.61% to -1.43% | -4.09% | -1.55% | -0.01% | +0.17% |
| 44 | 45 | base-p11840 | base-p12848 | 47277 | 45317 | -4.04% | -5.05% to -2.59% | -6.24% | -1.37% | -0.01% | -0.59% |
| 45 | 38 | base-p6672 | base-p16656 | 48146 | 46794 | -3.74% | -4.90% to -0.75% | -7.34% | +1.45% | -0.01% | -2.95% |
| 48 | 10 | base-p30992 | base-p33184 | 45914 | 46063 | +0.51% | -0.20% to +3.93% | -0.10% | +1.26% | +0.00% | -1.55% |
| 49 | 40 | base-p32176 | base-p35664 | 47972 | 46333 | -3.23% | -4.77% to +0.27% | -5.89% | +0.27% | -0.00% | -0.81% |
| 52 | 17 | base-p36160 | base-p32064 | 46532 | 45663 | -2.34% | -3.46% to -0.54% | -3.30% | -1.16% | -0.00% | -3.50% |
| 53 | 47 | base-p33248 | base-p31856 | 46358 | 45611 | -0.51% | -4.28% to +1.45% | -1.12% | -0.11% | -0.00% | -4.09% |
| 56 | 44 | base-p38064 | base-p25440 | 45479 | 46487 | +1.30% | -0.70% to +3.00% | +1.00% | +0.57% | +0.00% | +0.34% |
| 57 | 19 | base-p16608 | base-p6592 | 45615 | 46123 | +0.05% | -21.34% to +12.68% | -0.02% | +0.13% | +0.00% | -1.04% |
| 60 | 22 | base-p15888 | base-p11408 | 46236 | 46495 | +0.92% | -4.10% to +2.94% | +2.39% | -0.72% | +0.00% | -4.59% |
| 61 | 28 | base-p6320 | base-p16928 | 45622 | 46000 | +0.76% | -1.17% to +1.83% | -0.03% | +1.62% | +0.00% | +0.25% |
| 64 | 51 | base-p2272 | base-p21632 | 47574 | 46686 | -1.98% | -11.48% to -1.71% | -4.81% | +0.30% | -0.00% | -1.02% |
| 65 | 13 | base-p26176 | base-p38000 | 45775 | 45917 | -0.58% | -1.64% to +2.12% | -0.50% | +0.03% | +0.00% | -4.10% |
| 68 | 1 | base-p320 | base-p22848 | 45761 | 46339 | +1.20% | -2.06% to +1.97% | +1.16% | +0.41% | +0.00% | +0.91% |
| 69 | 31 | base-p1504 | base-p20528 | 47570 | 45646 | -2.45% | -5.81% to -2.17% | -7.59% | +3.45% | -0.00% | -1.72% |
| 72 | 41 | base-p1856 | base-p23072 | 46769 | 47501 | +1.66% | +0.06% to +3.91% | +3.84% | -0.79% | +0.00% | -7.28% |
| 73 | 24 | base-p37296 | base-p26896 | 45700 | 46966 | +2.59% | +2.45% to +6.86% | +4.22% | +1.22% | +0.00% | +4.56% |
| 76 | 29 | base-p16960 | base-p6256 | 45692 | 45622 | -0.92% | -1.31% to +2.02% | -1.11% | +0.21% | +0.00% | +0.81% |
| 77 | 25 | base-p11072 | base-p16224 | 46860 | 47657 | +1.47% | +0.25% to +3.24% | +1.70% | +0.91% | +0.00% | +1.80% |
| 80 | 46 | base-p22544 | base-p3376 | 47336 | 46056 | -2.70% | -13.16% to -2.23% | -6.36% | -0.56% | -0.00% | +0.15% |
| 81 | 39 | base-p17376 | base-p7248 | 47246 | 45513 | -3.79% | -4.58% to +3.11% | -7.35% | +0.22% | -0.00% | +0.81% |
| 84 | 7 | base-p35808 | base-p32464 | 45142 | 45425 | +0.83% | -14.46% to +1.64% | +1.11% | +0.54% | +0.00% | -1.07% |
| 85 | 3 | base-p25824 | base-p38336 | 45323 | 49458 | +9.53% | +5.29% to +17.88% | +16.46% | +2.41% | +0.02% | +3.00% |
| 88 | 49 | base-p17728 | base-p5696 | 45799 | 45338 | -1.01% | -1.65% to -0.43% | -1.96% | -0.08% | -0.00% | +0.96% |
| 89 | 50 | base-p32528 | base-p34240 | 46807 | 45653 | -3.14% | -4.00% to -1.55% | -6.32% | -0.01% | -0.00% | +0.87% |
| 92 | 26 | base-p21776 | base-p1440 | 45430 | 47524 | +5.43% | +2.34% to +23.68% | +8.35% | +2.24% | +0.01% | -0.47% |
| 93 | 4 | base-p40624 | base-p27648 | 45908 | 45500 | -0.57% | -6.59% to +0.90% | +0.37% | -1.61% | -0.00% | -2.12% |
| 96 | 43 | base-p27360 | base-p37920 | 46481 | 46780 | -0.51% | -19.03% to +1.53% | -0.53% | -1.27% | -0.00% | -4.03% |
| 97 | 36 | base-p22192 | base-p832 | 45696 | 47169 | +3.06% | +0.56% to +5.91% | +6.91% | -0.72% | +0.01% | +4.66% |
| 100 | 8 | base-p5552 | base-p17680 | 45973 | 45109 | -2.15% | -7.63% to -1.03% | -5.25% | +1.45% | +0.00% | -1.88% |
| 101 | 23 | base-p26592 | base-p37584 | 47326 | 46579 | -1.18% | -4.43% to +2.90% | -3.03% | +0.94% | +0.00% | -2.04% |
| 104 | 15 | base-p10720 | base-p12528 | 48238 | 45305 | -4.38% | -28.27% to +3.40% | -7.53% | -0.68% | -0.00% | -1.79% |
| 105 | 18 | base-p5904 | base-p17280 | 45768 | 46179 | +0.32% | -1.20% to +1.64% | +0.51% | -0.15% | +0.00% | -0.60% |

## change-valueone: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -2.98% | -2.14% | -3.63% | -9.36% to +2.30% | +3.09% | +3.77% | +2.21% |
| cycles, user | -6.10% | -4.88% | -7.22% | -14.83% to +3.90% | +6.50% | +7.79% | +5.13% |
| cycles, kernel | -0.30% | -0.07% | -0.60% | -3.69% to +2.70% | +0.30% | +0.61% | +0.08% |
| instructions, user | -3.87% | -3.87% | -3.87% | -3.88% to -3.86% | +4.03% | +4.03% | +4.02% |
| L1 instruction-cache misses, user | -6.03% | -5.65% | -6.52% | -10.88% to +4.51% | +6.44% | +6.98% | +5.99% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 12 | base-p15536 | head-p15536 | 46216 | 44053 | -5.30% | -7.64% to -2.77% | -9.32% | -0.68% | -3.87% | -10.88% |
| 3 | 35 | base-p11488 | head-p11488 | 45712 | 46166 | +1.00% | -8.90% to +5.89% | +1.55% | +0.44% | -3.86% | -3.24% |
| 6 | 14 | base-p36880 | head-p36880 | 45903 | 44874 | -1.59% | -3.23% to +0.40% | -2.95% | +0.18% | -3.87% | -1.86% |
| 7 | 6 | base-p21008 | head-p21008 | 48134 | 44677 | -6.64% | -14.44% to -3.35% | -13.38% | +0.38% | -3.87% | -8.12% |
| 10 | 37 | base-p32832 | head-p32832 | 45537 | 45606 | +0.54% | -3.84% to +7.81% | +0.90% | +0.74% | -3.87% | -0.23% |
| 11 | 9 | base-p20288 | head-p20288 | 46039 | 44573 | -3.35% | -4.79% to +1.61% | -6.26% | -0.83% | -3.87% | -6.45% |
| 14 | 27 | base-p36576 | head-p36576 | 45287 | 44400 | -1.86% | -7.11% to -1.54% | -4.07% | -0.13% | -3.87% | -6.16% |
| 15 | 48 | base-p7088 | head-p7088 | 45546 | 44800 | -1.66% | -18.99% to -0.03% | -3.43% | +0.07% | -3.87% | +0.83% |
| 18 | 32 | base-p16304 | head-p16304 | 45823 | 45883 | +0.24% | -3.44% to +17.10% | +1.43% | -1.05% | -3.86% | -9.24% |
| 19 | 5 | base-p10304 | head-p10304 | 46218 | 44926 | -2.80% | -7.92% to +1.22% | -7.58% | +2.70% | -3.87% | -5.76% |
| 22 | 21 | base-p1088 | head-p1088 | 45618 | 44256 | -2.69% | -5.98% to +9.44% | -5.21% | +0.67% | -3.87% | -6.49% |
| 23 | 52 | base-p12976 | head-p12976 | 46315 | 44009 | -3.51% | -17.00% to -1.42% | -5.49% | -1.32% | -3.87% | -8.53% |
| 26 | 42 | base-p12560 | head-p12560 | 46148 | 45057 | -1.66% | -2.51% to -0.92% | -4.17% | +1.58% | -3.87% | -5.90% |
| 27 | 11 | base-p736 | head-p736 | 45731 | 44000 | -3.63% | -4.75% to -3.00% | -6.10% | -1.10% | -3.87% | -7.31% |
| 30 | 30 | base-p31760 | head-p31760 | 47710 | 43968 | -8.75% | -14.41% to -6.31% | -13.11% | -3.69% | -3.88% | -5.50% |
| 31 | 34 | base-p37648 | head-p37648 | 45883 | 45963 | +0.49% | -0.66% to +2.80% | +2.22% | -0.68% | -3.87% | -8.82% |
| 34 | 16 | base-p21424 | head-p21424 | 46233 | 44725 | -3.10% | -12.13% to -0.08% | -6.86% | -0.14% | -3.87% | -2.39% |
| 35 | 2 | base-p15120 | head-p15120 | 47548 | 44091 | -4.42% | -20.82% to -3.19% | -7.22% | -2.52% | -3.87% | -6.50% |
| 38 | 20 | base-p31408 | head-p31408 | 45396 | 46138 | +1.41% | +1.00% to +2.38% | +2.86% | -0.07% | -3.86% | -8.70% |
| 39 | 33 | base-p26944 | head-p26944 | 47698 | 44792 | -6.13% | -9.72% to -2.39% | -10.97% | -0.96% | -3.88% | -5.65% |
| 42 | 53 | base-p27712 | head-p27712 | 46723 | 43999 | -5.42% | -9.78% to -2.99% | -9.21% | -2.40% | -3.88% | -5.14% |
| 43 | 45 | base-p11840 | head-p11840 | 47832 | 44359 | -6.20% | -8.34% to -5.33% | -11.52% | +0.00% | -3.88% | -3.75% |
| 46 | 38 | base-p6672 | head-p6672 | 47197 | 43983 | -6.81% | -10.41% to +8.39% | -13.31% | +0.79% | -3.88% | +4.51% |
| 47 | 10 | base-p30992 | head-p30992 | 45135 | 43953 | -2.62% | -3.79% to -2.34% | -5.76% | +0.20% | -3.87% | -8.95% |
| 50 | 40 | base-p32176 | head-p32176 | 47706 | 45365 | -6.79% | -10.10% to -3.49% | -12.36% | -1.65% | -3.87% | -6.52% |
| 51 | 17 | base-p36160 | head-p36160 | 45590 | 46283 | +1.85% | -0.11% to +11.40% | +2.71% | +0.92% | -3.86% | -7.10% |
| 54 | 47 | base-p33248 | head-p33248 | 45851 | 44885 | -1.86% | -4.41% to +0.47% | -3.41% | -1.00% | -3.87% | -10.01% |
| 55 | 44 | base-p38064 | head-p38064 | 45669 | 45465 | -0.48% | -1.18% to +1.65% | +0.19% | -0.60% | -3.86% | -3.26% |
| 58 | 19 | base-p16608 | head-p16608 | 46242 | 44261 | -4.82% | -6.65% to -1.76% | -8.72% | -0.33% | -3.87% | -4.22% |
| 59 | 22 | base-p15888 | head-p15888 | 45625 | 43964 | -4.14% | -5.21% to -2.98% | -7.76% | +0.52% | -3.87% | -6.69% |
| 62 | 28 | base-p6320 | head-p6320 | 46365 | 44396 | -3.97% | -4.39% to -1.31% | -7.28% | +0.19% | -3.87% | -4.83% |
| 63 | 51 | base-p2272 | head-p2272 | 47762 | 46225 | -3.56% | -4.23% to -2.80% | -6.32% | -0.30% | -3.87% | -5.89% |
| 66 | 13 | base-p26176 | head-p26176 | 45311 | 45958 | +2.30% | +0.61% to +3.39% | +3.90% | +0.17% | -3.86% | -8.74% |
| 67 | 1 | base-p320 | head-p320 | 45646 | 44553 | -2.39% | -4.77% to -1.15% | -6.42% | +2.01% | -3.87% | -5.33% |
| 70 | 31 | base-p1504 | head-p1504 | 47878 | 46570 | -1.69% | -4.68% to -0.47% | -2.62% | -0.57% | -3.87% | -2.91% |
| 71 | 41 | base-p1856 | head-p1856 | 46112 | 44326 | -4.20% | -5.42% to -2.96% | -8.59% | -0.62% | -3.87% | -7.88% |
| 74 | 24 | base-p37296 | head-p37296 | 45744 | 44790 | -1.46% | -4.50% to +3.16% | -3.75% | +0.31% | -3.87% | -7.36% |
| 75 | 29 | base-p16960 | head-p16960 | 45945 | 44959 | -2.14% | -4.26% to -0.21% | -4.82% | -1.14% | -3.87% | -10.00% |
| 78 | 25 | base-p11072 | head-p11072 | 47048 | 44034 | -6.67% | -11.54% to -6.09% | -13.33% | +1.22% | -3.88% | -4.56% |
| 79 | 46 | base-p22544 | head-p22544 | 47283 | 44202 | -6.85% | -17.78% to -3.51% | -12.25% | -0.63% | -3.88% | -3.52% |
| 82 | 39 | base-p17376 | head-p17376 | 48075 | 43956 | -9.36% | -10.24% to -7.71% | -14.83% | -2.76% | -3.88% | -6.52% |
| 83 | 7 | base-p35808 | head-p35808 | 45858 | 43750 | -4.60% | -24.60% to -3.89% | -7.78% | -1.50% | -3.87% | -5.77% |
| 86 | 3 | base-p25824 | head-p25824 | 44830 | 44096 | -2.13% | -2.44% to -0.54% | -3.90% | -0.16% | -3.87% | -6.03% |
| 87 | 49 | base-p17728 | head-p17728 | 45981 | 44416 | -2.98% | -6.60% to -0.73% | -6.05% | +0.30% | -3.87% | -6.86% |
| 90 | 50 | base-p32528 | head-p32528 | 47556 | 43948 | -7.59% | -10.28% to -6.47% | -13.94% | -0.06% | -3.88% | -6.77% |
| 91 | 26 | base-p21776 | head-p21776 | 46146 | 44509 | -3.60% | -7.16% to -0.11% | -6.26% | -0.63% | -3.87% | -7.25% |
| 94 | 4 | base-p40624 | head-p40624 | 46181 | 44340 | -4.53% | -5.61% to +0.31% | -7.81% | -0.53% | -3.87% | -3.62% |
| 95 | 43 | base-p27360 | head-p27360 | 46557 | 44643 | -2.07% | -7.59% to -0.16% | -5.09% | -0.56% | -3.87% | -4.29% |
| 98 | 36 | base-p22192 | head-p22192 | 45784 | 45383 | -2.62% | -14.56% to +0.98% | -4.88% | -0.21% | -3.87% | -4.22% |
| 99 | 8 | base-p5552 | head-p5552 | 46728 | 46083 | -1.09% | -4.69% to +2.31% | -1.60% | -0.50% | -3.87% | -3.48% |
| 102 | 23 | base-p26592 | head-p26592 | 47666 | 46200 | -2.04% | -4.45% to -1.51% | -4.20% | -0.08% | -3.87% | -6.60% |
| 103 | 15 | base-p10720 | head-p10720 | 47633 | 44321 | -6.06% | -8.17% to -5.71% | -11.47% | -1.53% | -3.87% | -5.68% |
| 106 | 18 | base-p5904 | head-p5904 | 45821 | 45902 | -0.63% | -15.90% to +2.98% | +1.09% | -2.49% | -3.86% | -6.40% |

## Code aligned beyond 16 bytes

`base`: 4253 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 47, 16: 3943), 0 aligned beyond 16 bytes.

`head`: 4254 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 47, 16: 3944), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

