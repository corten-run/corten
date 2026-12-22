# stale-windows: `kept` across placements, the gated run

Run sealed-v2-39124381-819c-4fb7-84fd-2596eae7482b, plan sha256 f142210a3a9cdc9aedee59b90006a2450ac499136485043eadcffdd2d5d4f5e5, inputs sha256 015763fed1e308db2f7a5381af1edfc6e5ec8c9f3e90591e4dd0b715046c9f75 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 05610297796ba6b354668eb8fcca7d5891686744, head 37f617f4d43493bbff0a12fdd1063e76fdb463c8; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122211. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 c1fde2bc57e1f2a41ee425bb37e54b88444371e4f41e80ae4c7c471bd14757d5, and link-orders.txt).

The workload as the plan declares it: GET /page, a page of about 6 KB the app keeps, given from the kept copy: Public for an hour, whose handler runs once in a start and would answer 500 a second time, so every counted answer after the first is the kept copy. A middleware of the probe drops Age, on both sides. Head's kept entry is 368 bytes from 360 and the app's shared state 504 from 488 (kind 3), and this request reads both. No lock, atomic, wake, timer or system call is added to it. Ordinary class (Choice 72): a short nonwaiting GET with no pipelining and no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-kept, as recorded | 53 of 53 | -0.35% | -0.01% | -0.55% | |
| aa-kept, labels swapped | | +0.35% | +0.56% | +0.03% | A/A: **resolved** |
| change-kept | 53 of 53 | +0.17% | +0.52% | -0.20% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.63% to +3.29% (standard deviation 1.48%); the change's: -2.27% to +3.04%.

- The margin, `kept`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -5.0e-2, p 0.819; Spearman's correlation with run order rho -2.9e-3, p 0.984; zero inside -0.55% to -0.01%, the 21st to the 33rd sorted median: no)
  - placement medians: standard deviation 1.48%; Shapiro-Wilk p 0.226, Anderson-Darling p 0.151; models kept: normal and smoothed
- +2% of total cycles is +5.15% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 36 of 53 (resolution: 36; margin: 36) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 36 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 34 | yes | no |
| Change: margin | 33rd value `< 0.02` | 35 | yes | no |

## aa-kept: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.35% | -0.01% | -0.55% | -3.63% to +3.29% | +0.35% | +0.56% | +0.03% |
| cycles, user | -0.35% | +0.30% | -1.05% | -5.85% to +5.72% | +0.35% | +1.07% | -0.29% |
| cycles, kernel | -0.22% | +0.06% | -0.43% | -2.16% to +2.34% | +0.22% | +0.44% | -0.06% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.01% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -1.06% | +0.08% | -2.14% | -9.14% to +8.86% | +1.15% | +2.18% | -0.07% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 22 | base-p15888 | base-p11408 | 40443 | 40817 | +0.49% | -1.40% to +4.40% | -0.35% | +1.08% | +0.00% | -2.85% |
| 4 | 42 | base-p12560 | base-p9504 | 41262 | 40947 | -0.19% | -2.93% to +0.68% | +0.77% | -0.98% | -0.00% | -7.53% |
| 5 | 35 | base-p11488 | base-p14400 | 39963 | 41303 | +3.29% | +2.50% to +4.32% | +4.76% | +1.91% | -0.00% | +2.04% |
| 8 | 24 | base-p37296 | base-p26896 | 40650 | 40915 | -0.50% | -3.43% to +3.93% | +2.60% | -1.91% | -0.00% | +2.91% |
| 9 | 44 | base-p38064 | base-p25440 | 40701 | 39924 | -1.70% | -5.50% to -0.33% | -1.94% | -1.55% | -0.00% | -1.99% |
| 12 | 49 | base-p17728 | base-p5696 | 40722 | 42385 | +3.10% | +1.92% to +5.40% | +5.72% | +1.99% | +0.00% | +8.86% |
| 13 | 13 | base-p26176 | base-p38000 | 39737 | 39679 | -0.01% | -1.99% to +1.76% | -1.30% | +0.80% | -0.00% | -9.14% |
| 16 | 30 | base-p31760 | base-p36528 | 40941 | 40764 | -0.43% | -2.32% to +1.66% | -0.61% | -0.67% | +0.00% | -3.35% |
| 17 | 38 | base-p6672 | base-p16656 | 40267 | 40797 | +1.32% | -0.92% to +1.46% | +1.52% | +1.16% | +0.00% | +4.31% |
| 20 | 7 | base-p35808 | base-p32464 | 40896 | 40395 | -1.30% | -1.41% to -0.81% | -2.07% | -0.84% | -0.00% | -0.52% |
| 21 | 37 | base-p32832 | base-p29200 | 40705 | 39962 | -1.82% | -3.76% to -0.27% | -2.88% | -1.15% | -0.00% | -2.17% |
| 24 | 43 | base-p27360 | base-p37920 | 40309 | 39524 | -1.97% | -2.51% to -1.77% | -4.68% | -0.09% | -0.00% | -5.56% |
| 25 | 46 | base-p22544 | base-p3376 | 40797 | 40212 | -0.84% | -2.24% to +0.27% | +0.30% | -1.56% | -0.00% | +0.68% |
| 28 | 48 | base-p7088 | base-p19312 | 40201 | 39629 | -1.48% | -3.23% to -0.73% | -3.23% | -0.43% | -0.00% | -3.34% |
| 29 | 12 | base-p15536 | base-p11808 | 39723 | 39611 | -0.38% | -0.62% to -0.27% | -0.35% | -0.47% | -0.00% | -1.30% |
| 32 | 1 | base-p320 | base-p22848 | 39854 | 40157 | +0.76% | -0.63% to +3.67% | +1.38% | +0.37% | +0.00% | +1.51% |
| 33 | 2 | base-p15120 | base-p12160 | 39583 | 40803 | +2.86% | +1.81% to +3.58% | +3.76% | +2.34% | +0.00% | +5.36% |
| 36 | 31 | base-p1504 | base-p20528 | 41156 | 40769 | -1.18% | -2.02% to +2.23% | -0.78% | -1.19% | +0.00% | -1.04% |
| 37 | 17 | base-p36160 | base-p32064 | 40749 | 41040 | +1.16% | -1.75% to +3.34% | +0.51% | +1.57% | +0.00% | -1.73% |
| 40 | 9 | base-p20288 | base-p7008 | 40641 | 39957 | -1.68% | -4.45% to +0.98% | -3.57% | -0.37% | -0.00% | -2.14% |
| 41 | 52 | base-p12976 | base-p16256 | 39834 | 39829 | +0.05% | -2.58% to +0.50% | -0.77% | +0.44% | -0.00% | -4.21% |
| 44 | 39 | base-p17376 | base-p7248 | 40313 | 40232 | -0.08% | -1.37% to +2.78% | +0.60% | -0.31% | +0.00% | -1.28% |
| 45 | 25 | base-p11072 | base-p16224 | 41102 | 40321 | -1.89% | -3.91% to -0.10% | -3.73% | -0.39% | -0.00% | -0.89% |
| 48 | 50 | base-p32528 | base-p34240 | 40830 | 40332 | -0.73% | -1.92% to -0.56% | -0.97% | -1.02% | +0.00% | -3.22% |
| 49 | 4 | base-p40624 | base-p27648 | 40088 | 40666 | +1.24% | -1.19% to +3.60% | +2.91% | +0.01% | -0.00% | +1.02% |
| 52 | 5 | base-p10304 | base-p12880 | 39983 | 39990 | -0.60% | -1.90% to +3.49% | -1.42% | +0.48% | +0.00% | +3.50% |
| 53 | 32 | base-p16304 | base-p12080 | 40557 | 40249 | -0.75% | -2.87% to -0.04% | -2.05% | -0.36% | +0.00% | -3.92% |
| 56 | 29 | base-p16960 | base-p6256 | 40238 | 41089 | +1.74% | +1.52% to +3.76% | +4.32% | +0.35% | +0.00% | +2.47% |
| 57 | 16 | base-p21424 | base-p1840 | 40452 | 40298 | -0.40% | -2.46% to +2.55% | -0.24% | -0.50% | +0.00% | -1.06% |
| 60 | 10 | base-p30992 | base-p33184 | 42220 | 41627 | -1.47% | -3.18% to +0.77% | -3.75% | +0.06% | -0.00% | -2.29% |
| 61 | 6 | base-p21008 | base-p2192 | 41479 | 41707 | +0.33% | -1.14% to +3.35% | -0.01% | +0.91% | -0.00% | -7.72% |
| 64 | 28 | base-p6320 | base-p16928 | 40257 | 40519 | +0.65% | -0.81% to +1.19% | -0.05% | +0.39% | +0.00% | +1.09% |
| 65 | 15 | base-p10720 | base-p12528 | 40448 | 41239 | +1.99% | -1.15% to +2.90% | +2.19% | +1.86% | -0.01% | +3.44% |
| 68 | 45 | base-p11840 | base-p12848 | 40711 | 41445 | +1.46% | -0.58% to +3.54% | +2.43% | +0.85% | +0.00% | -5.96% |
| 69 | 11 | base-p736 | base-p22496 | 40866 | 40471 | -0.09% | -3.62% to +0.45% | +0.85% | -0.75% | -0.00% | -2.80% |
| 72 | 21 | base-p1088 | base-p22096 | 40108 | 39964 | -0.29% | -1.85% to +0.01% | -1.60% | -0.18% | -0.00% | -2.45% |
| 73 | 18 | base-p5904 | base-p17280 | 39600 | 41062 | +3.19% | +2.18% to +4.50% | +3.88% | +2.32% | +0.00% | +5.40% |
| 76 | 14 | base-p36880 | base-p27312 | 40715 | 40159 | -0.92% | -4.85% to +1.71% | -1.44% | -0.58% | -0.00% | +0.08% |
| 77 | 41 | base-p1856 | base-p23072 | 40358 | 40622 | +0.78% | +0.56% to +1.60% | +1.81% | +0.36% | +0.00% | +0.65% |
| 80 | 53 | base-p27712 | base-p40592 | 40337 | 40091 | -0.72% | -2.49% to +0.55% | -1.05% | -0.52% | -0.00% | -2.70% |
| 81 | 40 | base-p32176 | base-p35664 | 41720 | 40204 | -3.63% | -5.89% to -2.59% | -5.85% | -2.16% | -0.00% | -2.93% |
| 84 | 34 | base-p37648 | base-p27008 | 40704 | 40812 | +0.07% | -0.95% to +2.48% | -1.19% | +1.30% | -0.00% | -3.28% |
| 85 | 8 | base-p5552 | base-p17680 | 40875 | 40714 | -1.04% | -2.13% to +0.07% | -2.50% | -0.75% | +0.00% | +2.31% |
| 88 | 27 | base-p36576 | base-p31712 | 41064 | 40769 | -0.03% | -1.83% to +1.64% | +0.28% | -0.22% | +0.00% | +1.92% |
| 89 | 19 | base-p16608 | base-p6592 | 41172 | 40199 | -3.18% | -3.69% to +0.11% | -5.41% | -1.70% | -0.00% | -1.35% |
| 92 | 47 | base-p33248 | base-p31856 | 40595 | 40345 | -0.57% | -1.56% to -0.32% | -1.11% | -0.04% | -0.00% | -0.16% |
| 93 | 51 | base-p2272 | base-p21632 | 40362 | 40143 | -0.40% | -2.18% to +1.09% | -1.90% | -0.24% | -0.01% | -0.33% |
| 96 | 33 | base-p26944 | base-p39424 | 40264 | 40784 | +0.95% | -1.27% to +3.82% | +0.48% | +1.25% | +0.00% | +1.04% |
| 97 | 36 | base-p22192 | base-p832 | 40442 | 39801 | -1.58% | -3.03% to +3.39% | -1.27% | -1.22% | -0.00% | -3.82% |
| 100 | 23 | base-p26592 | base-p37584 | 40258 | 40608 | +1.24% | +0.39% to +1.47% | +2.57% | +0.35% | +0.00% | +1.65% |
| 101 | 3 | base-p25824 | base-p38336 | 40121 | 40877 | +0.98% | -1.77% to +3.89% | +2.10% | -0.05% | +0.00% | +1.07% |
| 104 | 26 | base-p21776 | base-p1440 | 40060 | 39850 | -0.35% | -1.44% to +0.10% | +0.59% | -0.94% | -0.00% | +1.53% |
| 105 | 20 | base-p31408 | base-p32768 | 40905 | 40594 | -0.55% | -2.58% to -0.50% | +0.22% | -1.73% | -0.00% | -2.97% |

## change-kept: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.17% | +0.52% | -0.20% | -2.27% to +3.04% | -0.17% | +0.22% | -0.51% |
| cycles, user | -0.15% | +1.11% | -0.64% | -3.49% to +4.94% | +0.15% | +0.65% | -1.09% |
| cycles, kernel | +0.16% | +0.53% | -0.05% | -2.04% to +2.23% | -0.16% | +0.05% | -0.52% |
| instructions, user | +0.01% | +0.01% | +0.01% | +0.01% to +0.01% | -0.01% | -0.01% | -0.01% |
| L1 instruction-cache misses, user | +0.35% | +1.04% | -0.41% | -6.45% to +5.94% | -0.35% | +0.43% | -1.02% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 22 | base-p15888 | head-p15888 | 39914 | 40544 | +1.37% | +0.32% to +3.54% | +2.41% | +0.73% | +0.01% | +0.41% |
| 3 | 42 | base-p12560 | head-p12560 | 41313 | 41133 | -0.86% | -2.84% to +1.27% | -0.15% | -1.02% | +0.01% | -4.08% |
| 6 | 35 | base-p11488 | head-p11488 | 39599 | 40269 | +1.38% | +0.81% to +3.40% | +2.06% | +1.16% | +0.01% | +5.94% |
| 7 | 24 | base-p37296 | head-p37296 | 39527 | 40189 | +1.69% | -2.07% to +1.89% | +1.20% | +1.00% | +0.01% | +1.57% |
| 10 | 44 | base-p38064 | head-p38064 | 40386 | 40593 | +0.52% | -2.80% to +2.80% | +1.11% | +0.15% | +0.01% | -1.93% |
| 11 | 49 | base-p17728 | head-p17728 | 40423 | 40125 | -0.86% | -2.44% to +1.51% | -0.62% | -0.82% | +0.01% | +2.85% |
| 14 | 13 | base-p26176 | head-p26176 | 40651 | 40329 | -0.07% | -3.60% to +2.25% | -0.64% | +0.29% | +0.01% | -5.29% |
| 15 | 30 | base-p31760 | head-p31760 | 40906 | 40036 | -2.27% | -2.83% to +1.01% | -3.33% | -1.60% | +0.01% | -5.55% |
| 18 | 38 | base-p6672 | head-p6672 | 40317 | 41118 | +1.52% | -0.40% to +4.00% | +3.16% | +0.78% | +0.01% | +1.97% |
| 19 | 7 | base-p35808 | head-p35808 | 41001 | 40235 | -2.08% | -3.30% to +0.17% | -3.49% | -0.77% | +0.01% | -4.01% |
| 22 | 37 | base-p32832 | head-p32832 | 40205 | 40247 | +0.38% | -1.52% to +0.81% | +1.29% | -0.31% | +0.01% | +0.62% |
| 23 | 43 | base-p27360 | head-p27360 | 40703 | 41257 | +0.84% | -1.50% to +2.51% | -0.27% | +1.32% | +0.01% | +1.39% |
| 26 | 46 | base-p22544 | head-p22544 | 40375 | 39683 | -1.71% | -2.59% to +0.57% | -2.01% | -1.51% | +0.01% | -5.14% |
| 27 | 48 | base-p7088 | head-p7088 | 40208 | 40127 | -0.20% | -2.40% to +3.85% | -1.30% | +0.53% | +0.01% | +2.73% |
| 30 | 12 | base-p15536 | head-p15536 | 40714 | 40335 | +0.17% | -2.52% to +1.48% | +0.08% | -0.04% | +0.01% | +1.06% |
| 31 | 1 | base-p320 | head-p320 | 40645 | 41882 | +3.04% | +0.83% to +9.69% | +4.63% | +2.20% | +0.01% | +4.36% |
| 34 | 2 | base-p15120 | head-p15120 | 40191 | 40746 | +1.60% | +0.34% to +1.90% | +1.58% | +1.34% | +0.01% | -1.83% |
| 35 | 31 | base-p1504 | head-p1504 | 40417 | 40436 | -0.06% | -1.05% to +1.09% | -1.75% | +1.01% | +0.01% | -0.42% |
| 38 | 17 | base-p36160 | head-p36160 | 40323 | 39736 | -1.45% | -2.03% to +0.75% | -2.33% | -0.69% | +0.01% | +0.13% |
| 39 | 9 | base-p20288 | head-p20288 | 40503 | 40699 | +0.51% | -0.28% to +1.14% | +2.09% | -0.09% | +0.01% | +4.56% |
| 42 | 52 | base-p12976 | head-p12976 | 39772 | 40785 | +2.54% | -0.84% to +4.20% | +3.63% | +1.86% | +0.01% | +1.94% |
| 43 | 39 | base-p17376 | head-p17376 | 39828 | 40489 | +1.33% | +0.69% to +2.21% | +1.77% | +1.06% | +0.01% | -0.11% |
| 46 | 25 | base-p11072 | head-p11072 | 40333 | 39567 | -1.50% | -4.13% to +1.13% | -2.63% | -0.78% | +0.01% | +0.14% |
| 47 | 50 | base-p32528 | head-p32528 | 40025 | 40072 | +0.15% | -2.20% to +1.98% | -0.92% | +0.84% | +0.01% | -0.69% |
| 50 | 4 | base-p40624 | head-p40624 | 40116 | 40675 | +1.64% | -1.85% to +2.36% | +2.49% | +0.77% | +0.01% | -1.81% |
| 51 | 5 | base-p10304 | head-p10304 | 40053 | 40377 | +0.63% | -0.89% to +2.83% | +0.93% | +0.45% | +0.01% | +1.04% |
| 54 | 32 | base-p16304 | head-p16304 | 41064 | 40319 | -1.65% | -2.35% to -1.18% | -3.06% | -0.69% | +0.01% | +1.03% |
| 55 | 29 | base-p16960 | head-p16960 | 40502 | 40443 | -0.95% | -1.28% to +0.86% | -1.18% | -0.67% | +0.01% | -0.41% |
| 58 | 16 | base-p21424 | head-p21424 | 41029 | 41238 | +0.29% | -0.12% to +0.79% | -0.81% | +1.18% | +0.01% | -0.96% |
| 59 | 10 | base-p30992 | head-p30992 | 42318 | 41976 | -0.81% | -6.35% to +2.60% | -0.52% | -2.04% | +0.01% | +1.48% |
| 62 | 6 | base-p21008 | head-p21008 | 40668 | 40592 | -0.02% | -1.10% to +0.93% | +0.24% | -0.37% | +0.01% | +2.85% |
| 63 | 28 | base-p6320 | head-p6320 | 39965 | 39542 | -1.12% | -1.38% to -0.67% | -1.88% | -0.54% | +0.01% | +0.35% |
| 66 | 15 | base-p10720 | head-p10720 | 40265 | 40876 | +1.72% | -2.23% to +2.67% | +1.18% | +2.07% | +0.01% | -1.97% |
| 67 | 45 | base-p11840 | head-p11840 | 40335 | 40752 | +0.96% | +0.61% to +1.48% | +1.65% | +0.48% | +0.01% | +2.49% |
| 70 | 11 | base-p736 | head-p736 | 40648 | 41233 | +1.44% | +0.35% to +3.68% | +2.55% | +0.79% | +0.01% | +2.69% |
| 71 | 21 | base-p1088 | head-p1088 | 40269 | 40458 | +0.63% | -1.07% to +1.24% | +0.46% | +0.11% | +0.01% | -2.61% |
| 74 | 18 | base-p5904 | head-p5904 | 39493 | 40572 | +2.73% | +1.56% to +5.41% | +4.94% | +1.40% | +0.01% | +3.36% |
| 75 | 14 | base-p36880 | head-p36880 | 40970 | 40181 | -1.52% | -3.22% to -0.90% | -1.30% | -1.23% | +0.01% | +1.28% |
| 78 | 41 | base-p1856 | head-p1856 | 40101 | 39963 | -0.33% | -1.94% to +1.78% | +0.31% | -0.74% | +0.01% | +3.61% |
| 79 | 53 | base-p27712 | head-p27712 | 40156 | 39808 | -0.87% | -3.75% to +0.97% | -2.94% | +0.36% | +0.01% | +0.32% |
| 82 | 40 | base-p32176 | head-p32176 | 41391 | 41350 | -0.09% | -1.95% to +1.24% | -0.57% | +0.16% | +0.01% | -2.97% |
| 83 | 34 | base-p37648 | head-p37648 | 40269 | 40828 | +0.94% | +0.49% to +4.34% | +2.05% | +0.97% | +0.01% | +5.50% |
| 86 | 8 | base-p5552 | head-p5552 | 40579 | 40036 | -1.26% | -2.35% to -0.29% | -2.95% | -0.23% | +0.01% | +2.12% |
| 87 | 27 | base-p36576 | head-p36576 | 40249 | 40048 | -1.15% | -3.48% to +4.61% | -3.05% | +0.04% | +0.01% | +0.61% |
| 90 | 19 | base-p16608 | head-p16608 | 40587 | 40385 | -0.50% | -2.62% to -0.30% | -1.93% | +0.16% | +0.01% | -0.28% |
| 91 | 47 | base-p33248 | head-p33248 | 40285 | 40191 | +0.36% | -2.37% to +2.60% | -0.56% | +0.95% | +0.01% | +0.63% |
| 94 | 51 | base-p2272 | head-p2272 | 40962 | 40067 | -2.26% | -3.13% to +0.82% | -2.91% | -1.26% | +0.01% | -0.82% |
| 95 | 33 | base-p26944 | head-p26944 | 40670 | 41365 | +2.58% | -0.38% to +4.40% | +3.14% | +2.23% | +0.01% | -1.24% |
| 98 | 36 | base-p22192 | head-p22192 | 40378 | 41229 | +0.79% | +0.66% to +8.88% | +2.22% | +0.43% | +0.01% | -6.45% |
| 99 | 23 | base-p26592 | head-p26592 | 40653 | 41082 | +1.00% | -0.57% to +2.34% | +1.74% | +0.53% | +0.01% | -0.84% |
| 102 | 3 | base-p25824 | head-p25824 | 40129 | 40180 | +0.51% | -1.45% to +2.98% | +2.05% | -0.38% | +0.01% | +5.26% |
| 103 | 26 | base-p21776 | head-p21776 | 40120 | 39992 | -0.53% | -2.17% to +0.32% | -1.34% | -0.79% | +0.01% | -1.83% |
| 106 | 20 | base-p31408 | head-p31408 | 40169 | 40080 | -0.22% | -1.11% to -0.12% | -0.81% | -0.05% | +0.01% | -2.94% |

## Code aligned beyond 16 bytes

`base`: 4221 input sections in `.text` (by alignment: 1: 168, 4: 101, 8: 46, 16: 3906), 0 aligned beyond 16 bytes.

`head`: 4280 input sections in `.text` (by alignment: 1: 168, 4: 101, 8: 46, 16: 3965), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

