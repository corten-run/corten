# json-size-per-thread: `rowstwo` across placements, the gated run

Run sealed-v2-0e8ff2ea-5fe4-41cc-b53b-78a3ee687add, plan sha256 386e83ad33e1e593ca0827b37bcaa42e465fe69f16fdd9a0f767ce0400a1deec, inputs sha256 8ee78d098422d910bb60e73b561f567d2cd283d575a90c96d0ed0b1c6c0f3e8b (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 27d9fe5a400c08e4c307b83f569ae6062095c182, head 06c473435b0e12ed6289a3312b7d4f66af574ff4; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121711. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 2dac790ed47096869997af963a7aab623eefe3483e91226f14fba5991a22157c, and link-orders.txt).

The workload as the plan declares it: GET /api/rows, a derived ToJson struct of 50 rows (about 4 KB) served identity through the API stages, on two per-core workers of one App::per_core(): the per-thread size against the shared atomic.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-rowstwo, as recorded | 53 of 53 | +0.07% | +0.62% | -0.42% | |
| aa-rowstwo, labels swapped | | -0.07% | +0.43% | -0.61% | A/A: **resolved** |
| change-rowstwo | 53 of 53 | +0.25% | +0.91% | -0.04% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.91% to +8.57% (standard deviation 2.45%); the change's: -3.73% to +6.52%.

- The margin, `rowstwo`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -2.7e-1, p 0.056; Spearman's correlation with run order rho 0.071, p 0.610; zero inside -0.42% to +0.62%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 2.45%; Shapiro-Wilk p 0.030, Anderson-Darling p 0.115; models kept: smoothed
- +2% of total cycles is +4.87% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 40 of 53 (resolution: 40; margin: 40) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 40 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 40 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 37 | yes | no |

## aa-rowstwo: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.07% | +0.62% | -0.42% | -3.91% to +8.57% | -0.07% | +0.43% | -0.61% |
| cycles, user | +0.33% | +1.14% | -0.64% | -6.25% to +11.59% | -0.32% | +0.66% | -1.09% |
| cycles, kernel | +0.27% | +0.54% | -0.32% | -2.60% to +6.49% | -0.22% | +0.32% | -0.50% |
| instructions, user | -0.00% | +0.00% | -0.01% | -0.06% to +0.12% | +0.00% | +0.01% | -0.00% |
| L1 instruction-cache misses, user | -0.26% | +0.78% | -1.36% | -6.50% to +6.62% | +0.28% | +1.38% | -0.78% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 8 | base-p5552 | base-p17680 | 32615 | 32954 | +0.76% | -3.85% to +3.69% | +3.57% | -1.15% | -0.00% | -1.05% |
| 4 | 29 | base-p16960 | base-p6256 | 34038 | 34026 | +3.39% | -3.96% to +4.70% | +4.94% | +2.29% | -0.01% | +5.49% |
| 5 | 19 | base-p16608 | base-p6592 | 32644 | 34193 | +5.71% | +3.28% to +6.36% | +6.92% | +4.56% | -0.03% | -0.63% |
| 8 | 6 | base-p21008 | base-p2192 | 33745 | 32395 | -3.66% | -9.58% to -0.90% | -6.08% | -1.97% | +0.00% | -6.50% |
| 9 | 35 | base-p11488 | base-p14400 | 33016 | 33109 | -1.35% | -3.66% to +4.47% | -0.64% | -0.07% | -0.00% | +0.47% |
| 12 | 38 | base-p6672 | base-p16656 | 33244 | 33143 | -0.76% | -1.72% to +0.58% | -0.82% | -1.07% | -0.01% | +1.11% |
| 13 | 13 | base-p26176 | base-p38000 | 32384 | 32808 | +1.12% | -0.92% to +1.80% | +1.40% | +0.77% | -0.00% | -0.79% |
| 16 | 47 | base-p33248 | base-p31856 | 34029 | 33557 | +1.29% | -6.47% to +11.46% | +1.27% | +1.33% | -0.01% | -2.04% |
| 17 | 5 | base-p10304 | base-p12880 | 33145 | 32971 | -0.65% | -2.85% to +6.25% | -4.01% | +1.99% | -0.06% | -0.88% |
| 20 | 34 | base-p37648 | base-p27008 | 32545 | 32576 | +0.00% | -0.94% to +2.59% | +1.37% | -0.93% | +0.00% | +1.25% |
| 21 | 45 | base-p11840 | base-p12848 | 32509 | 32596 | +0.11% | -1.79% to +1.22% | +0.40% | -0.09% | +0.00% | +1.69% |
| 24 | 52 | base-p12976 | base-p16256 | 32739 | 33330 | +0.88% | -3.77% to +5.82% | +2.53% | -0.24% | -0.01% | +0.38% |
| 25 | 15 | base-p10720 | base-p12528 | 33779 | 33040 | -2.64% | -6.21% to +3.99% | -3.30% | -2.16% | +0.01% | +2.20% |
| 28 | 3 | base-p25824 | base-p38336 | 32154 | 33969 | +5.85% | +0.90% to +7.83% | +6.76% | +4.94% | -0.01% | +4.26% |
| 29 | 36 | base-p22192 | base-p832 | 32836 | 33278 | -0.90% | -2.66% to +8.29% | +1.23% | -2.40% | +0.04% | +3.88% |
| 32 | 49 | base-p17728 | base-p5696 | 32652 | 32524 | -0.42% | -4.43% to +2.08% | -0.79% | -0.16% | -0.01% | +5.90% |
| 33 | 32 | base-p16304 | base-p12080 | 32830 | 32308 | -1.86% | -3.93% to -0.93% | -2.22% | -2.00% | +0.07% | -3.28% |
| 36 | 43 | base-p27360 | base-p37920 | 33963 | 34843 | +2.13% | -6.39% to +6.33% | +1.07% | +1.52% | +0.00% | +3.53% |
| 37 | 14 | base-p36880 | base-p27312 | 34318 | 32647 | -3.91% | -6.93% to -1.27% | -5.57% | -2.37% | -0.00% | -0.14% |
| 40 | 2 | base-p15120 | base-p12160 | 32379 | 32284 | -0.16% | -6.42% to +1.59% | -0.14% | -0.42% | +0.04% | -2.27% |
| 41 | 50 | base-p32528 | base-p34240 | 34314 | 32558 | -0.82% | -17.56% to -0.01% | +0.16% | -2.60% | +0.12% | -1.48% |
| 44 | 40 | base-p32176 | base-p35664 | 32946 | 33150 | +0.62% | -0.80% to +2.96% | +1.39% | +0.51% | +0.01% | -1.27% |
| 45 | 11 | base-p736 | base-p22496 | 33535 | 32562 | -2.64% | -3.92% to -1.24% | -3.99% | -2.12% | -0.01% | -1.53% |
| 48 | 39 | base-p17376 | base-p7248 | 33032 | 33859 | +1.48% | -6.75% to +5.20% | +0.45% | +2.21% | -0.04% | -0.05% |
| 49 | 41 | base-p1856 | base-p23072 | 32955 | 33444 | +1.50% | -1.69% to +9.11% | +2.46% | +0.82% | -0.02% | +0.78% |
| 52 | 27 | base-p36576 | base-p31712 | 34129 | 33225 | -2.00% | -3.74% to -1.34% | -3.55% | -1.35% | +0.08% | -4.35% |
| 53 | 4 | base-p40624 | base-p27648 | 32846 | 32703 | -1.42% | -6.44% to +5.17% | -0.79% | -1.84% | +0.02% | -3.14% |
| 56 | 37 | base-p32832 | base-p29200 | 33051 | 37450 | +8.57% | -1.66% to +17.92% | +11.59% | +6.49% | -0.01% | +4.30% |
| 57 | 22 | base-p15888 | base-p11408 | 34571 | 33566 | -2.93% | -6.68% to +13.59% | -3.76% | -2.31% | -0.00% | +3.22% |
| 60 | 20 | base-p31408 | base-p32768 | 32445 | 32390 | +1.22% | -3.97% to +4.28% | -0.97% | +0.96% | +0.04% | -4.86% |
| 61 | 9 | base-p20288 | base-p7008 | 32605 | 32671 | +0.30% | -2.41% to +1.38% | +0.33% | +0.28% | +0.01% | +1.17% |
| 64 | 1 | base-p320 | base-p22848 | 32625 | 33245 | +2.03% | -1.89% to +4.62% | +3.38% | +0.41% | +0.02% | +3.08% |
| 65 | 26 | base-p21776 | base-p1440 | 33169 | 33155 | +0.07% | -0.42% to +1.64% | -0.18% | +0.54% | +0.00% | -3.79% |
| 68 | 42 | base-p12560 | base-p9504 | 32954 | 33121 | +0.53% | -4.45% to +2.76% | +0.89% | +0.27% | -0.01% | +1.89% |
| 69 | 25 | base-p11072 | base-p16224 | 33537 | 34041 | -1.04% | -9.08% to +6.52% | -1.62% | -0.62% | -0.03% | -5.11% |
| 72 | 48 | base-p7088 | base-p19312 | 33765 | 32967 | -1.43% | -2.89% to -0.57% | -3.00% | -0.32% | -0.02% | -1.93% |
| 73 | 30 | base-p31760 | base-p36528 | 33418 | 34599 | +3.45% | -0.32% to +7.60% | +5.96% | +1.70% | +0.01% | +2.38% |
| 76 | 33 | base-p26944 | base-p39424 | 33319 | 32269 | -3.22% | -5.10% to -2.52% | -5.51% | -1.61% | -0.00% | -3.06% |
| 77 | 44 | base-p38064 | base-p25440 | 32750 | 32574 | -0.96% | -1.73% to +2.12% | -1.21% | +0.64% | -0.01% | -0.26% |
| 80 | 53 | base-p27712 | base-p40592 | 33218 | 33333 | -0.18% | -3.05% to +15.20% | -0.29% | -0.10% | +0.00% | -1.92% |
| 81 | 10 | base-p30992 | base-p33184 | 33301 | 32723 | -1.19% | -4.16% to -0.35% | -4.45% | +0.47% | +0.00% | +2.16% |
| 84 | 51 | base-p2272 | base-p21632 | 33427 | 33233 | -1.26% | -2.91% to +9.84% | -1.59% | -1.04% | -0.00% | +0.07% |
| 85 | 7 | base-p35808 | base-p32464 | 32464 | 32537 | -0.39% | -7.63% to +1.88% | -0.87% | -0.81% | -0.01% | -3.51% |
| 88 | 24 | base-p37296 | base-p26896 | 32101 | 32823 | +2.32% | +1.50% to +4.04% | +4.37% | +0.97% | -0.04% | +1.06% |
| 89 | 31 | base-p1504 | base-p20528 | 33021 | 33029 | +0.55% | -7.06% to +3.39% | +2.36% | -0.70% | +0.00% | +6.62% |
| 92 | 18 | base-p5904 | base-p17280 | 32414 | 32539 | -0.04% | -0.35% to +0.78% | +0.13% | +0.34% | -0.02% | -3.20% |
| 93 | 12 | base-p15536 | base-p11808 | 32809 | 32634 | +0.68% | -2.81% to +5.41% | +3.07% | +0.63% | -0.01% | +3.10% |
| 96 | 16 | base-p21424 | base-p1840 | 32924 | 33440 | +3.47% | -3.91% to +8.15% | +6.14% | +1.64% | +0.04% | +2.38% |
| 97 | 46 | base-p22544 | base-p3376 | 32387 | 32746 | +2.43% | -1.07% to +3.20% | +1.14% | +2.58% | -0.00% | -2.71% |
| 100 | 17 | base-p36160 | base-p32064 | 34679 | 33686 | -3.40% | -6.56% to -0.78% | -6.25% | -1.34% | -0.00% | -1.37% |
| 101 | 28 | base-p6320 | base-p16928 | 32210 | 33531 | +1.77% | -0.47% to +5.92% | +4.97% | +0.76% | -0.05% | -1.36% |
| 104 | 21 | base-p1088 | base-p22096 | 32155 | 32343 | +0.61% | -14.28% to +6.66% | +0.52% | +0.67% | -0.01% | -3.34% |
| 105 | 23 | base-p26592 | base-p37584 | 32166 | 33760 | +3.67% | +0.76% to +8.61% | +5.29% | +2.52% | -0.05% | -3.45% |

## change-rowstwo: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.25% | +0.91% | -0.04% | -3.73% to +6.52% | -0.25% | +0.04% | -0.89% |
| cycles, user | +0.38% | +0.84% | -0.32% | -3.64% to +6.62% | -0.36% | +0.32% | -0.84% |
| cycles, kernel | +0.29% | +0.78% | -0.10% | -3.53% to +5.58% | -0.29% | +0.10% | -0.77% |
| instructions, user | +0.07% | +0.07% | +0.06% | +0.00% to +0.16% | -0.07% | -0.06% | -0.07% |
| L1 instruction-cache misses, user | +1.41% | +2.17% | +0.74% | -3.94% to +5.96% | -1.36% | -0.73% | -2.11% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 8 | base-p5552 | head-p5552 | 33225 | 33420 | +1.68% | -2.16% to +4.56% | +1.97% | +1.21% | +0.04% | +0.89% |
| 3 | 29 | base-p16960 | head-p16960 | 33039 | 33427 | +1.21% | -4.14% to +12.02% | +1.01% | +1.36% | +0.02% | +1.93% |
| 6 | 19 | base-p16608 | head-p16608 | 33685 | 33856 | -0.47% | -5.51% to +0.68% | -0.99% | -1.21% | +0.07% | -2.67% |
| 7 | 6 | base-p21008 | head-p21008 | 33736 | 33538 | -0.22% | -8.43% to +2.39% | +0.38% | -0.63% | +0.07% | +2.75% |
| 10 | 35 | base-p11488 | head-p11488 | 34129 | 34641 | +0.88% | -1.14% to +6.41% | +1.61% | +0.33% | +0.07% | +2.91% |
| 11 | 38 | base-p6672 | head-p6672 | 34448 | 33340 | -0.27% | -7.43% to +9.39% | -3.10% | +1.29% | +0.07% | +0.18% |
| 14 | 13 | base-p26176 | head-p26176 | 32296 | 32373 | -0.49% | -1.94% to +23.24% | +0.90% | -0.74% | +0.10% | +4.16% |
| 15 | 47 | base-p33248 | head-p33248 | 32402 | 32798 | +1.08% | +0.47% to +1.32% | +0.62% | +1.01% | +0.07% | +0.42% |
| 18 | 5 | base-p10304 | head-p10304 | 32646 | 32544 | +0.06% | -5.33% to +1.73% | +0.68% | -0.37% | +0.09% | +1.10% |
| 19 | 34 | base-p37648 | head-p37648 | 32165 | 32285 | -0.01% | -5.32% to +1.18% | -1.78% | +0.78% | +0.03% | -0.98% |
| 22 | 45 | base-p11840 | head-p11840 | 32602 | 33854 | +6.52% | +0.82% to +13.78% | +6.62% | +5.58% | +0.08% | -0.33% |
| 23 | 52 | base-p12976 | head-p12976 | 32845 | 32461 | -1.62% | -4.13% to +4.02% | -0.75% | -1.17% | +0.07% | +0.94% |
| 26 | 15 | base-p10720 | head-p10720 | 33462 | 33734 | +1.15% | -3.90% to +8.24% | +2.47% | +0.29% | +0.04% | +3.32% |
| 27 | 3 | base-p25824 | head-p25824 | 32417 | 32371 | -0.73% | -1.76% to +0.37% | -0.57% | -0.49% | +0.06% | +0.74% |
| 30 | 36 | base-p22192 | head-p22192 | 33335 | 33714 | +0.99% | -1.37% to +8.41% | +0.20% | +1.57% | +0.06% | +0.44% |
| 31 | 49 | base-p17728 | head-p17728 | 32357 | 32489 | -0.26% | -12.42% to +1.01% | -2.85% | +1.36% | +0.00% | +5.96% |
| 34 | 32 | base-p16304 | head-p16304 | 32761 | 32523 | -1.36% | -1.83% to +3.13% | -1.61% | -0.25% | +0.08% | -1.66% |
| 35 | 43 | base-p27360 | head-p27360 | 33418 | 33467 | +0.16% | -9.36% to +5.10% | +0.26% | +0.08% | +0.06% | -3.42% |
| 38 | 14 | base-p36880 | head-p36880 | 32095 | 32518 | +1.18% | -1.10% to +7.10% | +2.96% | -0.03% | +0.12% | +3.77% |
| 39 | 2 | base-p15120 | head-p15120 | 32230 | 32472 | +0.91% | -2.13% to +4.86% | +1.21% | +0.71% | +0.07% | -2.82% |
| 42 | 50 | base-p32528 | head-p32528 | 33464 | 33564 | +0.18% | -3.71% to +4.02% | -0.95% | +0.93% | +0.06% | -0.93% |
| 43 | 40 | base-p32176 | head-p32176 | 33199 | 33104 | +1.08% | -1.62% to +5.89% | +0.29% | +1.74% | +0.04% | -1.24% |
| 46 | 11 | base-p736 | head-p736 | 33879 | 32907 | -2.80% | -7.10% to +2.16% | -3.24% | -1.90% | +0.05% | +2.12% |
| 47 | 39 | base-p17376 | head-p17376 | 33159 | 33201 | +2.33% | -2.02% to +2.39% | +2.41% | +1.37% | +0.09% | +2.16% |
| 50 | 41 | base-p1856 | head-p1856 | 32566 | 32917 | +2.16% | -3.75% to +4.10% | +1.22% | +2.44% | +0.05% | -2.67% |
| 51 | 27 | base-p36576 | head-p36576 | 33444 | 33299 | -0.09% | -4.05% to +0.47% | -1.19% | +0.04% | +0.08% | -0.31% |
| 54 | 4 | base-p40624 | head-p40624 | 33694 | 34914 | +0.83% | -1.38% to +6.99% | +2.33% | -0.16% | +0.08% | -2.60% |
| 55 | 37 | base-p32832 | head-p32832 | 32792 | 33092 | -0.08% | -2.18% to +1.49% | -1.35% | -0.08% | +0.05% | +2.51% |
| 58 | 22 | base-p15888 | head-p15888 | 32366 | 32609 | +1.01% | -1.74% to +1.87% | +0.84% | +0.61% | +0.05% | +2.40% |
| 59 | 20 | base-p31408 | head-p31408 | 34464 | 33553 | -3.73% | -10.40% to +32.75% | -3.64% | -3.53% | +0.06% | -0.46% |
| 62 | 9 | base-p20288 | head-p20288 | 33098 | 32497 | -1.33% | -5.73% to +4.78% | -2.31% | -0.65% | +0.05% | +2.50% |
| 63 | 1 | base-p320 | head-p320 | 32847 | 32793 | -0.38% | -3.63% to +4.34% | +2.38% | -1.84% | +0.16% | +3.06% |
| 66 | 26 | base-p21776 | head-p21776 | 32692 | 32714 | -0.11% | -0.88% to +1.31% | +0.19% | -0.12% | +0.07% | +2.28% |
| 67 | 42 | base-p12560 | head-p12560 | 33674 | 32895 | -1.16% | -5.13% to +4.86% | -1.46% | -0.95% | +0.03% | -0.55% |
| 70 | 25 | base-p11072 | head-p11072 | 32493 | 33118 | +2.29% | -4.18% to +6.23% | +2.36% | +2.05% | +0.05% | +2.91% |
| 71 | 48 | base-p7088 | head-p7088 | 33910 | 33174 | -1.12% | -10.92% to +4.25% | -2.53% | -0.12% | +0.16% | +2.18% |
| 74 | 30 | base-p31760 | head-p31760 | 33026 | 32838 | -0.74% | -3.32% to +1.89% | -0.67% | -0.78% | +0.01% | +1.83% |
| 75 | 33 | base-p26944 | head-p26944 | 33717 | 33966 | +1.37% | -10.60% to +2.48% | +2.45% | +0.11% | +0.08% | +5.53% |
| 78 | 44 | base-p38064 | head-p38064 | 32680 | 32847 | +0.47% | -1.96% to +2.32% | -0.31% | +1.00% | +0.07% | -2.06% |
| 79 | 53 | base-p27712 | head-p27712 | 32907 | 33032 | +0.98% | -4.40% to +3.86% | -0.32% | +1.18% | +0.05% | +5.34% |
| 82 | 10 | base-p30992 | head-p30992 | 32928 | 33471 | +1.17% | -1.35% to +3.49% | +1.70% | +0.81% | +0.07% | +3.43% |
| 83 | 51 | base-p2272 | head-p2272 | 33641 | 33172 | -1.56% | -4.84% to +1.42% | -2.68% | -0.76% | +0.06% | +0.88% |
| 86 | 7 | base-p35808 | head-p35808 | 33221 | 32684 | -1.67% | -4.41% to +0.43% | -2.25% | -1.28% | +0.10% | +4.50% |
| 87 | 24 | base-p37296 | head-p37296 | 33123 | 33694 | +0.52% | -1.10% to +7.48% | +1.90% | -0.42% | +0.10% | +2.17% |
| 90 | 31 | base-p1504 | head-p1504 | 32151 | 32125 | +0.25% | -0.98% to +0.52% | -0.53% | +0.40% | +0.06% | +1.41% |
| 91 | 18 | base-p5904 | head-p5904 | 32511 | 32731 | +1.18% | -7.31% to +2.18% | +1.48% | +0.95% | +0.08% | -0.52% |
| 94 | 12 | base-p15536 | head-p15536 | 32652 | 32633 | +1.65% | -2.17% to +4.01% | -1.36% | +1.25% | +0.07% | -3.94% |
| 95 | 16 | base-p21424 | head-p21424 | 32754 | 32471 | +1.15% | -4.82% to +8.77% | +0.41% | +1.26% | +0.10% | +1.33% |
| 98 | 46 | base-p22544 | head-p22544 | 32650 | 33119 | -0.04% | -1.91% to +2.16% | +0.49% | -0.52% | +0.11% | +3.05% |
| 99 | 17 | base-p36160 | head-p36160 | 32455 | 32478 | +0.01% | -1.82% to +1.10% | +1.41% | -0.10% | +0.07% | +4.04% |
| 102 | 28 | base-p6320 | head-p6320 | 32245 | 33172 | +1.72% | -1.98% to +5.52% | +2.72% | +1.04% | +0.07% | -1.58% |
| 103 | 21 | base-p1088 | head-p1088 | 31998 | 32609 | +1.60% | +0.16% to +3.29% | +2.79% | +0.78% | +0.07% | +4.20% |
| 106 | 23 | base-p26592 | head-p26592 | 33060 | 32749 | +0.81% | -2.80% to +2.50% | +0.49% | +0.48% | +0.08% | +2.12% |

## Code aligned beyond 16 bytes

`base`: 4223 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 45, 16: 3915), 0 aligned beyond 16 bytes.

`head`: 4223 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 45, 16: 3915), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

