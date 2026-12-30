# server-switch-tower: `tower` across placements, the gated run

Run sealed-v2-1ec62869-c048-4df2-8459-d2b4511e6112, plan sha256 ea776638098339967f03100599522dcb23c3b945da280a9a953664081f7dddbf, inputs sha256 8af4363d99fc4b36c555a4e0d6636f9292bee978cdfe722adf8539fe67cf86b5 (the 15 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5b7e3008a8baaa3c7c1369983f1a27d93b41e0db, head 278d15701ac9e9811611d8a35d21e9baa670d060; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122914. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 e238f0d75b2375a1a4108883a748c040f300d1f2b5d5fa884598e0b0231b1122, and link-orders.txt).

The workload as the plan declares it: GET /pipeline to the counted kit's configuration server-tower: a tower service of the probe's own on Server::serve_on, with no App. On the head its connection reads a head as an App's does and has no check of its own on the answer. No counted case is a switch on a Server, which the change is for (kind 5): the base refuses one, and the placement kit cannot verify one. This is the request the changed connection answers most. Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-tower, as recorded | 53 of 53 | +0.34% | +0.96% | -0.34% | |
| aa-tower, labels swapped | | -0.34% | +0.34% | -0.94% | A/A: **resolved** |
| change-tower | 53 of 53 | -0.44% | +0.06% | -1.10% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.80% to +3.69% (standard deviation 1.67%); the change's: -3.73% to +4.13%.

- The margin, `tower`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -7.5e-2, p 0.690; Spearman's correlation with run order rho -2.1e-1, p 0.131; zero inside -0.34% to +0.96%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.67%; Shapiro-Wilk p 0.520, Anderson-Darling p 0.675; models kept: normal and smoothed
- +2% of total cycles is +11.79% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 40 of 53 (resolution: 40; margin: 40) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 40 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 33 | yes | no |
| Change: margin | 33rd value `< 0.02` | 37 | yes | no |

## aa-tower: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.34% | +0.96% | -0.34% | -2.80% to +3.69% | -0.34% | +0.34% | -0.94% |
| cycles, user | +1.06% | +3.77% | -1.33% | -8.28% to +13.94% | -1.00% | +1.42% | -3.58% |
| cycles, kernel | +0.21% | +0.42% | -0.03% | -2.37% to +1.94% | -0.21% | +0.03% | -0.41% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.05% to +0.12% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.55% | +1.67% | -0.32% | -5.82% to +13.25% | -0.37% | +0.34% | -1.60% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 26 | base-p21776 | base-p1440 | 27378 | 28205 | +1.73% | -0.09% to +3.40% | +7.24% | +0.80% | +0.01% | +3.17% |
| 4 | 10 | base-p30992 | base-p33184 | 27327 | 27589 | +0.96% | +0.07% to +1.83% | +2.80% | +0.21% | +0.00% | +4.28% |
| 5 | 42 | base-p12560 | base-p9504 | 27507 | 27940 | +1.57% | +0.21% to +4.61% | +6.63% | +0.61% | +0.00% | +0.02% |
| 8 | 39 | base-p17376 | base-p7248 | 28101 | 28140 | +0.14% | -0.10% to +0.38% | +2.85% | -0.31% | +0.00% | -2.21% |
| 9 | 19 | base-p16608 | base-p6592 | 28230 | 27895 | -1.70% | -2.89% to +2.44% | -6.99% | -0.55% | -0.00% | -5.27% |
| 12 | 50 | base-p32528 | base-p34240 | 28534 | 27929 | -0.74% | -5.02% to +1.05% | -3.51% | -0.77% | -0.00% | -4.47% |
| 13 | 12 | base-p15536 | base-p11808 | 28249 | 27765 | -1.59% | -2.39% to +2.63% | -3.42% | -0.98% | -0.00% | -3.43% |
| 16 | 15 | base-p10720 | base-p12528 | 27536 | 27980 | +2.04% | +0.31% to +3.09% | +5.04% | +1.25% | -0.01% | -3.25% |
| 17 | 14 | base-p36880 | base-p27312 | 27742 | 28035 | +0.95% | +0.20% to +1.56% | +2.67% | +0.66% | -0.00% | +13.25% |
| 20 | 46 | base-p22544 | base-p3376 | 28348 | 28218 | -0.45% | -1.55% to +1.35% | -4.59% | +0.41% | -0.00% | +6.23% |
| 21 | 27 | base-p36576 | base-p31712 | 27913 | 28351 | +2.63% | -0.75% to +3.86% | +4.98% | +1.64% | -0.01% | -0.62% |
| 24 | 24 | base-p37296 | base-p26896 | 27796 | 27622 | -0.42% | -1.68% to +4.36% | -6.16% | +0.74% | -0.00% | -1.42% |
| 25 | 40 | base-p32176 | base-p35664 | 27733 | 28143 | +2.75% | +0.48% to +3.14% | +7.54% | +1.16% | +0.00% | +5.37% |
| 28 | 23 | base-p26592 | base-p37584 | 27674 | 27987 | +1.47% | -0.52% to +3.47% | +6.22% | +0.63% | +0.00% | +3.08% |
| 29 | 18 | base-p5904 | base-p17280 | 27636 | 27790 | +0.76% | -0.29% to +2.01% | +4.84% | -0.09% | +0.00% | +5.96% |
| 32 | 3 | base-p25824 | base-p38336 | 27739 | 28398 | +2.64% | +0.42% to +5.59% | +7.76% | +1.94% | -0.01% | +3.59% |
| 33 | 6 | base-p21008 | base-p2192 | 28024 | 27991 | +0.24% | -1.82% to +2.42% | +0.19% | +0.26% | +0.00% | +2.04% |
| 36 | 4 | base-p40624 | base-p27648 | 28142 | 27916 | -0.80% | -1.95% to +1.73% | -1.33% | -0.68% | +0.01% | +0.02% |
| 37 | 33 | base-p26944 | base-p39424 | 27895 | 28045 | -0.02% | -1.49% to +2.36% | -1.83% | -0.04% | +0.00% | -5.21% |
| 40 | 13 | base-p26176 | base-p38000 | 27752 | 28103 | +1.60% | -3.56% to +2.37% | +7.93% | +0.34% | +0.00% | +1.11% |
| 41 | 2 | base-p15120 | base-p12160 | 27722 | 28189 | +1.54% | +1.02% to +2.26% | +7.69% | +0.74% | -0.00% | +4.42% |
| 44 | 36 | base-p22192 | base-p832 | 28047 | 28659 | +1.65% | -3.15% to +5.21% | +7.55% | +0.42% | +0.00% | +1.67% |
| 45 | 32 | base-p16304 | base-p12080 | 28034 | 27673 | -0.84% | -4.02% to -0.68% | -3.38% | -0.58% | -0.00% | -5.81% |
| 48 | 28 | base-p6320 | base-p16928 | 28263 | 28848 | +3.35% | +0.14% to +7.45% | +13.40% | +1.42% | +0.00% | +7.80% |
| 49 | 37 | base-p32832 | base-p29200 | 28580 | 29040 | +2.20% | -4.14% to +4.05% | +7.82% | +0.91% | +0.04% | +4.90% |
| 52 | 41 | base-p1856 | base-p23072 | 28449 | 28276 | -1.26% | -2.58% to +1.24% | -0.21% | -1.02% | -0.00% | -3.39% |
| 53 | 8 | base-p5552 | base-p17680 | 27893 | 27905 | +0.66% | -2.15% to +2.86% | +3.77% | +0.04% | +0.00% | -1.10% |
| 56 | 52 | base-p12976 | base-p16256 | 27789 | 28253 | +1.97% | +1.19% to +4.99% | +12.18% | -0.05% | +0.01% | +8.83% |
| 57 | 20 | base-p31408 | base-p32768 | 28265 | 28526 | +0.42% | -0.86% to +2.75% | -1.38% | +0.78% | +0.06% | -0.14% |
| 60 | 38 | base-p6672 | base-p16656 | 28302 | 28476 | +0.34% | -0.89% to +1.10% | +0.33% | +0.68% | -0.00% | +2.09% |
| 61 | 1 | base-p320 | base-p22848 | 28260 | 28202 | -0.77% | -2.45% to +5.88% | -4.26% | -0.03% | +0.01% | -0.64% |
| 64 | 22 | base-p15888 | base-p11408 | 28290 | 27994 | -0.11% | -3.30% to +0.31% | +1.14% | -0.74% | -0.01% | +0.87% |
| 65 | 7 | base-p35808 | base-p32464 | 28887 | 28315 | +0.31% | -3.52% to +1.06% | -5.04% | +0.01% | -0.00% | +4.02% |
| 68 | 21 | base-p1088 | base-p22096 | 27552 | 28247 | +3.69% | +0.51% to +4.39% | +13.94% | +1.06% | +0.00% | +7.48% |
| 69 | 5 | base-p10304 | base-p12880 | 28254 | 27612 | -2.48% | -2.62% to +1.01% | -4.39% | -0.66% | -0.00% | -1.57% |
| 72 | 31 | base-p1504 | base-p20528 | 29101 | 28240 | -2.10% | -6.56% to +0.32% | -2.78% | -2.02% | +0.01% | -0.58% |
| 73 | 53 | base-p27712 | base-p40592 | 27900 | 27820 | +1.87% | -2.61% to +3.94% | +6.35% | +1.04% | -0.02% | +1.95% |
| 76 | 51 | base-p2272 | base-p21632 | 28418 | 27639 | -2.74% | -4.80% to -0.08% | -8.28% | -1.45% | -0.00% | +0.10% |
| 77 | 45 | base-p11840 | base-p12848 | 27892 | 27600 | -0.44% | -5.22% to +2.29% | -2.56% | +0.02% | -0.00% | +0.13% |
| 80 | 34 | base-p37648 | base-p27008 | 27732 | 27950 | +1.44% | -0.78% to +2.28% | +5.04% | +0.75% | +0.00% | +0.55% |
| 81 | 11 | base-p736 | base-p22496 | 27524 | 27805 | +1.18% | -1.30% to +2.42% | +5.10% | +0.63% | +0.06% | +3.93% |
| 84 | 43 | base-p27360 | base-p37920 | 28815 | 29208 | +2.61% | -3.48% to +5.39% | +11.53% | +0.38% | +0.05% | -1.59% |
| 85 | 35 | base-p11488 | base-p14400 | 29050 | 28339 | -1.08% | -7.83% to +4.98% | -4.79% | +0.13% | -0.00% | +0.83% |
| 88 | 25 | base-p11072 | base-p16224 | 27674 | 29073 | +3.46% | +1.74% to +8.31% | +13.04% | +1.52% | +0.00% | +6.68% |
| 89 | 29 | base-p16960 | base-p6256 | 28423 | 27931 | -1.54% | -7.06% to +1.13% | -6.76% | -0.30% | -0.05% | -2.22% |
| 92 | 9 | base-p20288 | base-p7008 | 28060 | 28043 | -0.34% | -2.30% to +2.90% | -0.80% | +0.06% | +0.00% | +1.54% |
| 93 | 17 | base-p36160 | base-p32064 | 27834 | 27362 | -2.80% | -3.70% to -0.75% | -5.95% | -2.37% | +0.02% | -5.82% |
| 96 | 44 | base-p38064 | base-p25440 | 28504 | 28325 | -1.03% | -1.69% to +7.02% | -2.46% | -0.11% | -0.02% | -2.64% |
| 97 | 30 | base-p31760 | base-p36528 | 28281 | 27914 | -2.23% | -2.68% to +1.20% | -2.75% | -1.97% | +0.12% | +0.94% |
| 100 | 49 | base-p17728 | base-p5696 | 27519 | 27881 | +2.08% | -1.75% to +4.18% | +2.79% | +1.63% | +0.00% | +5.45% |
| 101 | 47 | base-p33248 | base-p31856 | 28264 | 28169 | -0.34% | -3.88% to +4.29% | +1.06% | -0.61% | +0.00% | -0.78% |
| 104 | 48 | base-p7088 | base-p19312 | 27561 | 27475 | -0.80% | -3.68% to +8.38% | -3.68% | -0.13% | +0.01% | -0.32% |
| 105 | 16 | base-p21424 | base-p1840 | 27948 | 28043 | +0.34% | -2.62% to +2.03% | +0.53% | +0.30% | +0.00% | -5.43% |

## change-tower: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.44% | +0.06% | -1.10% | -3.73% to +4.13% | +0.48% | +1.15% | -0.06% |
| cycles, user | -2.21% | -0.03% | -3.04% | -13.60% to +17.41% | +2.28% | +3.54% | +0.07% |
| cycles, kernel | -0.06% | +0.07% | -0.56% | -2.28% to +2.76% | +0.07% | +0.56% | -0.07% |
| instructions, user | -1.75% | -1.75% | -1.75% | -1.81% to -1.70% | +1.78% | +1.78% | +1.78% |
| L1 instruction-cache misses, user | -2.98% | -0.79% | -4.32% | -11.31% to +9.89% | +3.09% | +4.54% | +0.88% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 26 | base-p21776 | head-p21776 | 27100 | 27805 | +2.60% | -2.85% to +6.21% | +11.24% | +1.07% | -1.75% | +7.68% |
| 3 | 10 | base-p30992 | head-p30992 | 27931 | 27072 | -2.94% | -5.66% to -1.93% | -12.01% | -1.18% | -1.75% | -11.31% |
| 6 | 42 | base-p12560 | head-p12560 | 28489 | 28115 | -1.51% | -4.71% to +3.27% | -5.06% | -0.29% | -1.75% | -2.73% |
| 7 | 39 | base-p17376 | head-p17376 | 28172 | 28061 | -0.94% | -2.13% to +0.48% | -2.23% | -0.73% | -1.75% | -5.48% |
| 10 | 19 | base-p16608 | head-p16608 | 27672 | 27223 | -1.79% | -2.20% to -0.15% | -2.80% | -1.42% | -1.75% | -4.47% |
| 11 | 50 | base-p32528 | head-p32528 | 28142 | 28389 | +1.47% | -6.93% to +1.68% | +3.64% | +0.94% | -1.75% | +2.00% |
| 14 | 12 | base-p15536 | head-p15536 | 28428 | 27688 | -2.21% | -3.22% to -1.96% | -7.28% | -1.42% | -1.75% | -3.79% |
| 15 | 15 | base-p10720 | head-p10720 | 27709 | 27767 | +0.06% | -4.34% to +2.88% | +0.17% | +0.04% | -1.75% | -4.17% |
| 18 | 14 | base-p36880 | head-p36880 | 28398 | 28050 | -1.47% | -6.72% to +0.99% | -3.35% | -1.46% | -1.74% | +1.40% |
| 19 | 46 | base-p22544 | head-p22544 | 28796 | 27860 | -2.63% | -6.02% to +0.67% | -12.13% | -0.06% | -1.75% | -3.47% |
| 22 | 27 | base-p36576 | head-p36576 | 28062 | 27522 | -1.91% | -4.04% to -0.36% | -7.45% | -1.25% | -1.75% | -7.73% |
| 23 | 24 | base-p37296 | head-p37296 | 27548 | 27504 | -0.59% | -2.37% to +1.69% | -1.32% | -0.45% | -1.75% | -4.64% |
| 26 | 40 | base-p32176 | head-p32176 | 27743 | 27718 | +0.04% | -0.46% to +1.22% | -1.89% | +0.42% | -1.74% | -1.35% |
| 27 | 23 | base-p26592 | head-p26592 | 28562 | 28571 | -0.09% | -3.54% to +1.54% | +2.02% | -0.50% | -1.75% | -1.32% |
| 30 | 18 | base-p5904 | head-p5904 | 27830 | 28258 | +0.56% | -0.91% to +3.33% | +0.52% | +0.78% | -1.75% | +2.92% |
| 31 | 3 | base-p25824 | head-p25824 | 28324 | 29349 | +4.04% | -1.97% to +7.85% | +17.41% | +1.78% | -1.75% | +3.00% |
| 34 | 6 | base-p21008 | head-p21008 | 27879 | 27930 | +0.20% | -1.48% to +1.69% | +0.87% | +0.10% | -1.75% | +4.13% |
| 35 | 4 | base-p40624 | head-p40624 | 27859 | 27587 | -1.57% | -2.93% to +0.42% | -4.73% | -0.95% | -1.75% | -6.62% |
| 38 | 33 | base-p26944 | head-p26944 | 28093 | 28333 | -0.26% | -0.86% to +3.73% | -0.39% | +0.22% | -1.75% | -4.44% |
| 39 | 13 | base-p26176 | head-p26176 | 27388 | 27505 | +0.13% | -1.63% to +1.54% | -0.94% | +0.34% | -1.75% | -7.20% |
| 42 | 2 | base-p15120 | head-p15120 | 28157 | 28366 | +0.58% | -2.32% to +5.00% | +1.46% | +0.45% | -1.75% | +0.10% |
| 43 | 36 | base-p22192 | head-p22192 | 27636 | 27660 | +0.69% | -1.78% to +4.04% | +1.04% | +0.65% | -1.75% | -8.81% |
| 46 | 32 | base-p16304 | head-p16304 | 28050 | 27736 | -0.72% | -5.84% to +2.92% | -4.50% | +0.04% | -1.75% | -4.41% |
| 47 | 28 | base-p6320 | head-p6320 | 28395 | 28099 | -1.76% | -1.88% to +1.75% | -3.39% | -0.89% | -1.75% | -0.79% |
| 50 | 37 | base-p32832 | head-p32832 | 27402 | 27784 | +2.59% | -2.15% to +3.20% | +6.23% | +1.89% | -1.75% | +2.38% |
| 51 | 41 | base-p1856 | head-p1856 | 28524 | 27921 | -2.10% | -5.29% to +6.25% | -7.78% | -0.85% | -1.75% | -6.55% |
| 54 | 8 | base-p5552 | head-p5552 | 27887 | 27714 | -1.10% | -3.14% to +1.23% | -1.88% | -0.61% | -1.75% | -5.28% |
| 55 | 52 | base-p12976 | head-p12976 | 27810 | 28065 | +1.15% | -0.15% to +1.66% | +3.60% | +0.21% | -1.75% | +1.63% |
| 58 | 20 | base-p31408 | head-p31408 | 27353 | 28518 | +3.32% | -0.30% to +6.59% | +3.49% | +2.76% | -1.75% | +2.02% |
| 59 | 38 | base-p6672 | head-p6672 | 28314 | 28079 | +0.07% | -4.07% to +0.34% | -2.30% | +0.01% | -1.75% | -4.67% |
| 62 | 1 | base-p320 | head-p320 | 27951 | 27905 | -0.35% | -4.04% to +4.57% | -3.04% | -0.11% | -1.75% | -0.59% |
| 63 | 22 | base-p15888 | head-p15888 | 28352 | 27733 | -2.02% | -9.00% to -1.13% | -6.32% | -1.40% | -1.75% | -4.86% |
| 66 | 7 | base-p35808 | head-p35808 | 29164 | 28124 | -3.73% | -5.27% to +3.05% | -13.60% | -0.72% | -1.75% | -10.76% |
| 67 | 21 | base-p1088 | head-p1088 | 27949 | 27608 | -1.20% | -3.53% to +3.71% | -4.97% | -0.39% | -1.78% | -6.83% |
| 70 | 5 | base-p10304 | head-p10304 | 28476 | 28102 | -1.78% | -2.75% to +1.85% | -0.03% | -0.76% | -1.75% | +2.28% |
| 71 | 31 | base-p1504 | head-p1504 | 28452 | 27691 | -2.52% | -6.18% to -0.31% | -6.78% | -1.61% | -1.76% | -0.92% |
| 74 | 53 | base-p27712 | head-p27712 | 28316 | 28260 | +0.43% | -0.93% to +2.58% | +3.75% | +0.07% | -1.75% | +1.54% |
| 75 | 51 | base-p2272 | head-p2272 | 28290 | 27796 | -0.39% | -7.71% to +4.45% | -6.89% | +1.26% | -1.76% | -2.10% |
| 78 | 45 | base-p11840 | head-p11840 | 27986 | 28437 | +0.25% | -2.79% to +2.47% | -2.82% | +0.91% | -1.78% | -4.32% |
| 79 | 34 | base-p37648 | head-p37648 | 27877 | 27800 | +1.12% | -1.65% to +4.01% | +2.65% | +1.14% | -1.75% | -0.47% |
| 82 | 11 | base-p736 | head-p736 | 27933 | 28939 | +4.13% | +0.71% to +5.76% | +14.23% | +2.50% | -1.75% | +0.29% |
| 83 | 43 | base-p27360 | head-p27360 | 28031 | 27855 | -0.68% | -2.69% to +1.64% | -2.71% | -0.56% | -1.75% | -7.69% |
| 86 | 35 | base-p11488 | head-p11488 | 28939 | 28013 | -3.20% | -8.75% to +0.12% | -7.39% | -2.28% | -1.76% | -3.65% |
| 87 | 25 | base-p11072 | head-p11072 | 28069 | 27953 | -0.73% | -1.64% to +1.09% | -4.01% | +0.26% | -1.75% | -4.51% |
| 90 | 29 | base-p16960 | head-p16960 | 27957 | 28146 | +0.91% | +0.25% to +1.30% | +5.09% | +0.02% | -1.81% | +2.06% |
| 91 | 9 | base-p20288 | head-p20288 | 28085 | 27640 | -1.70% | -1.93% to +1.30% | -2.21% | -0.58% | -1.70% | -6.79% |
| 94 | 17 | base-p36160 | head-p36160 | 27592 | 27239 | -1.29% | -3.49% to -0.37% | -7.41% | -0.67% | -1.75% | -2.98% |
| 95 | 44 | base-p38064 | head-p38064 | 27899 | 27372 | -1.88% | -7.98% to +1.98% | -7.16% | -0.76% | -1.74% | -10.26% |
| 98 | 30 | base-p31760 | head-p31760 | 28126 | 27767 | -1.62% | -3.17% to -0.66% | -5.39% | -0.83% | -1.75% | -3.49% |
| 99 | 49 | base-p17728 | head-p17728 | 27622 | 27999 | +1.54% | +0.12% to +4.89% | +8.58% | +0.23% | -1.75% | +9.89% |
| 102 | 47 | base-p33248 | head-p33248 | 27941 | 29214 | +1.83% | -3.75% to +11.57% | +2.33% | +1.77% | -1.81% | +2.16% |
| 103 | 48 | base-p7088 | head-p7088 | 27959 | 28287 | +0.50% | -0.83% to +2.52% | +4.30% | -0.67% | -1.75% | +4.26% |
| 106 | 16 | base-p21424 | head-p21424 | 27621 | 27689 | -0.44% | -0.67% to +1.15% | +1.40% | -0.06% | -1.81% | -0.37% |

## Code aligned beyond 16 bytes

`base`: 6245 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 110, 16: 5838), 0 aligned beyond 16 bytes.

`head`: 6235 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 110, 16: 5828), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

