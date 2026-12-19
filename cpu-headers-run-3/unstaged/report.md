# cpu-headers-3: `unstaged` across placements, the gated run

Run sealed-v2-ac298b3a-4e94-42a0-b470-8389fd13970c, plan sha256 72dfcfdec1da78bedb8e3813f51d657fcb617ac6d668706e92d35db2527e6649, inputs sha256 968e72fc9f1cca94a3abe28f02bff45ec0f237a50ec38305a30de658592ae534 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5c80bf64855180c49470558e4e1dbc3c523259d2, head aaa1d76b1a86a0465f6c3968dc93a0e3252950a9; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121814. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 d2d2614176f4edd0383aa6e07b89ab05962332893fe8bc05c898ac375d9d53df, and link-orders.txt).

The workload as the plan declares it: GET /unstaged, a route that says unstaged and returns a short str, with only the kit's Host line: no plan, no stages. The probe's router plans, so on the head a head after a planned answer would be held, but no request here is planned, so every head is decoded eagerly on both sides; the control for the change's added fields and thread-local on a path that never holds (kind 3). Ordinary class: one short request a write, no wait, no pipelining.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 53 of 53 | +0.14% | +0.79% | -0.04% | |
| aa-unstaged, labels swapped | | -0.13% | +0.05% | -0.79% | A/A: **resolved** |
| change-unstaged | 53 of 53 | +0.33% | +0.91% | -0.38% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.25% to +4.41% (standard deviation 1.58%); the change's: -2.74% to +4.16%.

- The margin, `unstaged`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.008, p 0.844; Spearman's correlation with run order rho -1.2e-1, p 0.367; zero inside -0.04% to +0.79%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.58%; Shapiro-Wilk p 0.812, Anderson-Darling p 0.520; models kept: normal and smoothed
- +2% of total cycles is +9.89% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 41 of 53 (resolution: 41; margin: 41) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 41 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 34 | yes | no |
| Change: margin | 33rd value `< 0.02` | 38 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.14% | +0.79% | -0.04% | -3.25% to +4.41% | -0.13% | +0.05% | -0.79% |
| cycles, user | +0.11% | +1.72% | -0.61% | -6.73% to +10.97% | -0.06% | +0.66% | -1.68% |
| cycles, kernel | +0.31% | +0.69% | -0.13% | -2.38% to +2.83% | -0.30% | +0.13% | -0.68% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.05% to +0.05% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.75% | +1.66% | -0.52% | -6.87% to +12.97% | -0.65% | +0.54% | -1.63% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 1 | base-p320 | base-p22848 | 29910 | 30602 | +1.32% | -1.66% to +4.94% | +2.27% | +1.09% | -0.00% | -0.52% |
| 4 | 39 | base-p17376 | base-p7248 | 30708 | 30360 | -1.48% | -3.26% to +2.70% | -1.53% | -1.42% | -0.00% | +3.42% |
| 5 | 49 | base-p17728 | base-p5696 | 30373 | 29532 | -2.31% | -3.17% to +0.62% | -3.76% | -1.54% | -0.00% | +2.07% |
| 8 | 53 | base-p27712 | base-p40592 | 30225 | 30459 | +1.90% | -1.53% to +3.57% | +1.72% | +1.96% | +0.00% | +0.91% |
| 9 | 44 | base-p38064 | base-p25440 | 29890 | 30493 | +2.60% | -1.34% to +5.22% | +4.85% | +2.06% | +0.00% | +3.90% |
| 12 | 24 | base-p37296 | base-p26896 | 30862 | 30718 | -1.29% | -2.54% to +1.83% | -3.59% | -0.51% | -0.00% | +0.69% |
| 13 | 10 | base-p30992 | base-p33184 | 30108 | 30295 | +0.79% | -4.02% to +1.64% | +0.38% | +0.76% | +0.00% | -1.51% |
| 16 | 5 | base-p10304 | base-p12880 | 30229 | 30449 | +0.82% | -1.57% to +3.50% | +2.04% | +0.52% | +0.00% | -3.74% |
| 17 | 23 | base-p26592 | base-p37584 | 30588 | 30298 | -0.70% | -1.63% to +2.64% | -0.27% | -0.53% | +0.00% | -1.33% |
| 20 | 50 | base-p32528 | base-p34240 | 30208 | 30239 | -0.51% | -2.20% to +4.65% | +2.88% | -0.98% | +0.02% | +1.04% |
| 21 | 3 | base-p25824 | base-p38336 | 30127 | 30793 | +2.34% | -0.36% to +6.11% | +8.59% | +0.79% | +0.03% | +1.02% |
| 24 | 7 | base-p35808 | base-p32464 | 30419 | 31069 | +2.14% | +1.15% to +2.59% | +4.67% | +0.83% | +0.00% | +3.86% |
| 25 | 9 | base-p20288 | base-p7008 | 30878 | 30500 | -1.21% | -3.48% to +3.30% | -1.12% | -1.23% | -0.01% | +1.29% |
| 28 | 31 | base-p1504 | base-p20528 | 30202 | 30296 | +1.28% | -4.29% to +3.42% | +2.84% | +0.90% | -0.03% | +4.64% |
| 29 | 32 | base-p16304 | base-p12080 | 30024 | 30678 | +2.67% | -0.59% to +3.13% | +5.31% | +1.03% | +0.00% | +11.37% |
| 32 | 36 | base-p22192 | base-p832 | 30511 | 30548 | +0.11% | -2.40% to +0.78% | -1.83% | +0.61% | +0.00% | +9.17% |
| 33 | 17 | base-p36160 | base-p32064 | 30828 | 30897 | +0.12% | -1.11% to +3.02% | +0.32% | +0.07% | +0.00% | -0.05% |
| 36 | 30 | base-p31760 | base-p36528 | 30705 | 30898 | +0.40% | -0.67% to +2.98% | +3.22% | -0.31% | +0.03% | -0.40% |
| 37 | 8 | base-p5552 | base-p17680 | 30129 | 30186 | +0.42% | -0.98% to +3.20% | -1.28% | +0.86% | -0.00% | -0.54% |
| 40 | 28 | base-p6320 | base-p16928 | 30791 | 30522 | -0.04% | -4.35% to +2.16% | -0.15% | -0.37% | -0.00% | +3.15% |
| 41 | 20 | base-p31408 | base-p32768 | 30171 | 30053 | -0.76% | -1.73% to +2.82% | -0.61% | -0.68% | +0.00% | -0.77% |
| 44 | 21 | base-p1088 | base-p22096 | 30606 | 30721 | +0.81% | -2.04% to +3.63% | -0.05% | +1.04% | +0.00% | -2.71% |
| 45 | 51 | base-p2272 | base-p21632 | 29919 | 30988 | +3.52% | +1.79% to +4.46% | +10.97% | +1.34% | +0.00% | +12.97% |
| 48 | 46 | base-p22544 | base-p3376 | 30402 | 30569 | +0.68% | -1.93% to +2.07% | +4.58% | -0.30% | +0.00% | -2.65% |
| 49 | 11 | base-p736 | base-p22496 | 30642 | 30579 | -0.96% | -3.72% to +4.21% | -1.00% | -0.95% | +0.02% | -1.35% |
| 52 | 15 | base-p10720 | base-p12528 | 30748 | 30549 | -0.65% | -3.16% to +1.05% | -0.34% | -0.73% | -0.00% | -3.29% |
| 53 | 35 | base-p11488 | base-p14400 | 30447 | 30380 | +0.00% | -1.92% to +1.62% | -2.32% | +0.14% | -0.00% | +2.50% |
| 56 | 40 | base-p32176 | base-p35664 | 29782 | 30454 | +2.46% | +1.61% to +4.87% | +6.24% | +2.27% | +0.00% | +3.27% |
| 57 | 34 | base-p37648 | base-p27008 | 30136 | 30663 | +2.22% | -1.44% to +4.48% | +2.57% | +2.13% | +0.00% | -3.03% |
| 60 | 52 | base-p12976 | base-p16256 | 30299 | 30422 | +0.10% | -6.09% to +1.07% | +0.44% | -0.13% | +0.05% | +3.79% |
| 61 | 27 | base-p36576 | base-p31712 | 30203 | 31617 | +4.41% | -0.70% to +10.11% | +10.50% | +2.83% | -0.00% | +1.62% |
| 64 | 6 | base-p21008 | base-p2192 | 30626 | 30655 | +0.14% | -1.67% to +1.22% | -2.25% | +0.69% | -0.00% | -1.91% |
| 65 | 12 | base-p15536 | base-p11808 | 29978 | 30051 | +0.30% | -3.77% to +1.48% | -0.14% | +0.41% | -0.05% | +9.41% |
| 68 | 22 | base-p15888 | base-p11408 | 29771 | 29898 | +1.05% | -0.51% to +1.83% | +2.72% | +0.64% | +0.02% | +2.61% |
| 69 | 37 | base-p32832 | base-p29200 | 30927 | 30703 | -1.16% | -2.50% to +1.03% | -3.80% | -0.26% | -0.00% | -6.87% |
| 72 | 16 | base-p21424 | base-p1840 | 30288 | 31000 | +1.72% | -0.98% to +4.78% | +4.28% | +1.36% | -0.03% | +4.84% |
| 73 | 25 | base-p11072 | base-p16224 | 30491 | 30195 | +0.10% | -3.69% to +0.36% | -1.75% | +0.27% | +0.01% | -3.90% |
| 76 | 48 | base-p7088 | base-p19312 | 30669 | 31200 | +1.87% | -0.82% to +3.33% | +5.12% | +0.93% | +0.00% | +4.56% |
| 77 | 13 | base-p26176 | base-p38000 | 31206 | 30437 | -2.44% | -5.83% to +0.15% | -6.73% | -1.70% | +0.04% | -2.73% |
| 80 | 26 | base-p21776 | base-p1440 | 30641 | 29647 | -3.25% | -4.74% to +0.42% | -6.32% | -2.38% | -0.00% | -0.27% |
| 81 | 2 | base-p15120 | base-p12160 | 30726 | 30555 | -0.94% | -2.65% to +3.23% | -5.53% | +0.31% | -0.00% | -1.32% |
| 84 | 14 | base-p36880 | base-p27312 | 30482 | 30325 | -0.61% | -2.99% to +2.76% | -1.35% | -0.34% | -0.00% | +2.10% |
| 85 | 47 | base-p33248 | base-p31856 | 30458 | 30103 | -1.17% | -5.59% to -0.19% | -2.33% | -1.16% | -0.05% | -5.80% |
| 88 | 19 | base-p16608 | base-p6592 | 30134 | 30319 | +1.09% | -2.38% to +1.53% | +1.22% | +0.93% | -0.00% | -2.94% |
| 89 | 43 | base-p27360 | base-p37920 | 30723 | 30516 | -1.17% | -1.31% to +2.05% | +0.56% | -1.31% | +0.00% | +3.11% |
| 92 | 45 | base-p11840 | base-p12848 | 30726 | 30895 | +0.84% | -2.48% to +3.38% | +0.11% | +1.18% | +0.00% | -4.69% |
| 93 | 4 | base-p40624 | base-p27648 | 30724 | 30179 | -0.83% | -2.18% to +2.84% | -0.83% | -0.65% | -0.00% | +0.35% |
| 96 | 41 | base-p1856 | base-p23072 | 29960 | 29889 | +0.59% | -1.48% to +6.52% | +2.39% | +0.25% | +0.00% | +3.90% |
| 97 | 33 | base-p26944 | base-p39424 | 29626 | 30095 | +2.48% | +0.04% to +3.23% | +8.08% | +0.88% | +0.00% | +0.75% |
| 100 | 29 | base-p16960 | base-p6256 | 30057 | 29831 | -0.84% | -1.99% to +0.48% | -4.83% | +0.38% | -0.00% | -5.55% |
| 101 | 42 | base-p12560 | base-p9504 | 29743 | 30557 | +2.22% | +1.68% to +4.02% | +3.40% | +1.93% | -0.00% | +1.66% |
| 104 | 38 | base-p6672 | base-p16656 | 31347 | 30952 | -1.62% | -3.07% to +2.43% | -3.78% | -0.74% | +0.00% | +4.12% |
| 105 | 18 | base-p5904 | base-p17280 | 30822 | 30398 | -0.25% | -2.28% to +4.11% | -1.18% | +0.00% | -0.05% | -3.24% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.33% | +0.91% | -0.38% | -2.74% to +4.16% | -0.33% | +0.38% | -0.90% |
| cycles, user | +1.10% | +2.59% | -0.56% | -7.58% to +10.74% | -1.08% | +0.58% | -2.33% |
| cycles, kernel | -0.04% | +0.58% | -0.14% | -2.01% to +2.51% | +0.05% | +0.14% | -0.58% |
| instructions, user | +0.27% | +0.27% | +0.27% | +0.25% to +0.33% | -0.26% | -0.26% | -0.27% |
| L1 instruction-cache misses, user | +0.01% | +0.97% | -1.58% | -5.75% to +10.19% | -0.01% | +1.68% | -0.81% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 1 | base-p320 | head-p320 | 29558 | 29826 | +0.91% | +0.44% to +1.34% | +2.84% | +0.44% | +0.31% | -3.70% |
| 3 | 39 | base-p17376 | head-p17376 | 30511 | 29887 | -1.66% | -8.40% to -0.43% | -4.51% | -1.08% | +0.26% | -4.89% |
| 6 | 49 | base-p17728 | head-p17728 | 30225 | 29862 | -1.65% | -3.20% to +2.58% | -3.62% | -0.56% | +0.27% | +1.57% |
| 7 | 53 | base-p27712 | head-p27712 | 30747 | 30827 | -0.40% | -2.53% to +2.62% | +1.10% | -0.79% | +0.26% | -2.40% |
| 10 | 44 | base-p38064 | head-p38064 | 29680 | 30258 | +1.19% | -0.82% to +3.32% | +2.82% | +0.47% | +0.27% | +1.96% |
| 11 | 24 | base-p37296 | head-p37296 | 30858 | 30050 | -2.64% | -4.19% to -2.42% | -7.58% | -1.67% | +0.26% | +2.44% |
| 14 | 10 | base-p30992 | head-p30992 | 30176 | 30456 | +1.91% | -1.36% to +2.87% | +3.73% | +1.45% | +0.27% | -1.81% |
| 15 | 5 | base-p10304 | head-p10304 | 30257 | 30445 | +1.41% | -2.06% to +1.74% | +2.00% | +0.81% | +0.27% | +0.01% |
| 18 | 23 | base-p26592 | head-p26592 | 30556 | 29924 | -2.74% | -5.85% to +0.43% | -6.13% | -1.88% | +0.27% | -4.12% |
| 19 | 50 | base-p32528 | head-p32528 | 30128 | 30233 | +0.33% | -1.57% to +3.28% | +1.96% | -0.07% | +0.27% | -3.11% |
| 22 | 3 | base-p25824 | head-p25824 | 30186 | 30314 | +0.76% | -2.39% to +2.92% | +0.54% | +0.59% | +0.27% | +0.50% |
| 23 | 7 | base-p35808 | head-p35808 | 30801 | 30544 | -1.61% | -2.36% to +1.30% | -3.95% | -0.98% | +0.26% | +3.54% |
| 26 | 9 | base-p20288 | head-p20288 | 31013 | 31012 | +1.91% | -3.56% to +3.90% | +4.82% | +0.79% | +0.27% | -1.74% |
| 27 | 31 | base-p1504 | head-p1504 | 30595 | 30294 | -0.84% | -5.20% to +1.77% | -2.07% | -0.52% | +0.27% | +0.15% |
| 30 | 32 | base-p16304 | head-p16304 | 30999 | 30081 | -2.55% | -3.04% to +0.69% | -7.23% | -0.81% | +0.27% | -3.89% |
| 31 | 36 | base-p22192 | head-p22192 | 30169 | 29648 | -1.73% | -3.05% to -0.28% | -6.81% | -0.90% | +0.26% | -0.83% |
| 34 | 17 | base-p36160 | head-p36160 | 30481 | 30508 | +0.23% | -1.05% to +2.91% | +2.77% | +0.08% | +0.27% | +1.39% |
| 35 | 30 | base-p31760 | head-p31760 | 30190 | 29795 | -0.19% | -2.59% to +1.35% | -0.95% | -0.29% | +0.26% | -2.56% |
| 38 | 8 | base-p5552 | head-p5552 | 30113 | 30725 | +2.47% | +1.09% to +5.59% | +5.71% | +1.34% | +0.28% | -3.12% |
| 39 | 28 | base-p6320 | head-p6320 | 29977 | 30637 | +2.12% | +0.81% to +4.40% | +5.07% | +1.65% | +0.26% | +1.57% |
| 42 | 20 | base-p31408 | head-p31408 | 30263 | 30181 | -0.27% | -2.06% to +2.28% | -0.56% | -0.20% | +0.26% | -1.73% |
| 43 | 21 | base-p1088 | head-p1088 | 30284 | 31395 | +4.16% | -1.75% to +8.68% | +10.74% | +2.51% | +0.27% | +2.36% |
| 46 | 51 | base-p2272 | head-p2272 | 30648 | 30575 | +0.57% | -4.94% to +1.24% | +0.30% | -0.00% | +0.26% | +0.37% |
| 47 | 46 | base-p22544 | head-p22544 | 30360 | 30916 | +1.65% | +0.39% to +2.47% | +2.14% | +1.65% | +0.25% | -2.96% |
| 50 | 11 | base-p736 | head-p736 | 30555 | 30273 | -0.53% | -2.02% to +0.74% | -1.24% | -0.75% | +0.27% | -2.05% |
| 51 | 15 | base-p10720 | head-p10720 | 30440 | 30926 | +1.90% | +0.19% to +3.04% | +8.27% | -0.24% | +0.31% | +6.26% |
| 54 | 35 | base-p11488 | head-p11488 | 30656 | 30948 | +1.75% | -7.32% to +7.66% | +6.16% | +0.65% | +0.33% | +4.19% |
| 55 | 40 | base-p32176 | head-p32176 | 29987 | 30534 | +2.42% | +0.35% to +3.85% | +4.11% | +2.10% | +0.27% | +3.30% |
| 58 | 34 | base-p37648 | head-p37648 | 30737 | 30397 | -0.46% | -2.63% to +1.42% | -2.71% | -0.45% | +0.26% | -2.53% |
| 59 | 52 | base-p12976 | head-p12976 | 30782 | 30222 | -1.25% | -3.66% to +0.72% | -5.53% | -0.13% | +0.26% | +1.95% |
| 62 | 27 | base-p36576 | head-p36576 | 30831 | 30457 | -1.44% | -2.41% to +0.58% | -3.51% | -0.86% | +0.26% | -2.49% |
| 63 | 6 | base-p21008 | head-p21008 | 30136 | 30344 | +1.08% | -1.12% to +2.08% | -0.08% | +1.09% | +0.27% | -1.58% |
| 66 | 12 | base-p15536 | head-p15536 | 30107 | 30899 | +2.94% | +0.06% to +7.68% | +6.00% | +2.18% | +0.27% | +1.52% |
| 67 | 22 | base-p15888 | head-p15888 | 30272 | 30538 | +0.88% | -0.67% to +2.66% | +2.59% | +0.68% | +0.27% | +0.97% |
| 70 | 37 | base-p32832 | head-p32832 | 30673 | 30397 | -1.52% | -2.64% to +0.58% | -7.24% | -0.04% | +0.26% | +3.23% |
| 71 | 16 | base-p21424 | head-p21424 | 30302 | 29873 | -0.86% | -3.64% to -0.19% | -2.60% | -1.01% | +0.28% | -1.25% |
| 74 | 25 | base-p11072 | head-p11072 | 30501 | 29873 | -1.73% | -6.78% to -1.09% | -6.33% | -0.53% | +0.26% | -5.04% |
| 75 | 48 | base-p7088 | head-p7088 | 30376 | 30533 | +0.71% | -2.58% to +2.80% | +3.52% | -0.00% | +0.26% | -0.76% |
| 78 | 13 | base-p26176 | head-p26176 | 30183 | 30733 | +2.92% | -3.60% to +5.57% | +8.96% | +0.87% | +0.28% | +10.19% |
| 79 | 26 | base-p21776 | head-p21776 | 30672 | 30760 | +0.13% | -1.19% to +1.71% | -1.23% | +0.71% | +0.27% | +1.48% |
| 82 | 2 | base-p15120 | head-p15120 | 30667 | 30709 | -0.76% | -2.64% to +4.43% | +0.96% | -0.14% | +0.26% | +1.57% |
| 83 | 14 | base-p36880 | head-p36880 | 30175 | 30750 | +2.51% | +1.19% to +4.41% | +7.05% | +1.79% | +0.27% | +1.63% |
| 86 | 47 | base-p33248 | head-p33248 | 30133 | 30323 | +0.77% | -3.03% to +2.48% | +4.17% | -0.06% | +0.27% | -1.13% |
| 87 | 19 | base-p16608 | head-p16608 | 30656 | 30199 | -0.78% | -4.07% to +2.05% | +4.55% | -2.01% | +0.26% | -5.75% |
| 90 | 43 | base-p27360 | head-p27360 | 30286 | 29956 | -1.53% | -3.10% to +1.12% | -6.47% | -0.26% | +0.27% | -1.80% |
| 91 | 45 | base-p11840 | head-p11840 | 30583 | 30586 | +0.01% | -1.04% to +2.05% | +0.40% | -0.09% | +0.27% | +1.20% |
| 94 | 4 | base-p40624 | head-p40624 | 30784 | 29980 | -2.61% | -5.36% to +2.37% | -5.95% | -1.74% | +0.27% | -0.26% |
| 95 | 41 | base-p1856 | head-p1856 | 30238 | 30517 | +1.23% | +0.58% to +1.78% | +3.23% | +0.69% | +0.27% | +0.31% |
| 98 | 33 | base-p26944 | head-p26944 | 29493 | 30301 | +2.88% | -0.22% to +3.85% | +4.50% | +2.28% | +0.27% | -2.14% |
| 99 | 29 | base-p16960 | head-p16960 | 30259 | 30783 | +2.94% | -3.57% to +5.03% | +4.64% | +2.51% | +0.32% | -3.42% |
| 102 | 42 | base-p12560 | head-p12560 | 30075 | 30566 | +1.42% | -1.20% to +4.20% | +1.99% | +1.34% | +0.27% | +0.79% |
| 103 | 38 | base-p6672 | head-p6672 | 30422 | 30469 | -0.38% | -1.66% to +1.60% | -1.13% | -0.08% | +0.27% | +3.39% |
| 106 | 18 | base-p5904 | head-p5904 | 31031 | 31037 | +0.91% | -2.53% to +3.42% | +2.19% | +0.58% | +0.26% | +0.97% |

## Code aligned beyond 16 bytes

`base`: 4261 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3957), 0 aligned beyond 16 bytes.

`head`: 4284 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3980), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

