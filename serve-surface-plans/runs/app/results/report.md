# serve-surface-app: `app` across placements, the gated run

Run sealed-v2-4e636f6f-af35-4ce2-83ef-6e3cf13e1184, plan sha256 b8dfa06f8421bedcdf1b8e9f78df1ac0cbda5566644eeedbf6f466f759e4d1ef, inputs sha256 b526aefb3d7dc642013bacbd1bc683db10e132133aaceecb2b7df833280274c3 (the 15 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 1970c8c130ef58e9d9d9ad06315b0623c42bb47b, head 01d93d2f102a2d9b2df4fc82160fd9280ded6cc0; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122903. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 f6f6817e0145136c585ffc0c7d25259db9907bb1399c45715863bee456b529ca, and link-orders.txt).

The workload as the plan declares it: GET /baseline11?a=1&b=2 to the counted kit's configuration api: an App on corten::serve_on. router::Dispatch, which every routed request reads, is one pointer larger on the head (kind 3). Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-app, as recorded | 53 of 53 | -0.42% | +0.24% | -0.55% | |
| aa-app, labels swapped | | +0.42% | +0.55% | -0.24% | A/A: **resolved** |
| change-app | 53 of 53 | -0.28% | +0.03% | -0.61% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.48% to +2.34% (standard deviation 1.29%); the change's: -3.62% to +2.59%.

- The margin, `app`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.8e-1, p 0.230; Spearman's correlation with run order rho -4.3e-2, p 0.751; zero inside -0.55% to +0.24%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.29%; Shapiro-Wilk p 0.343, Anderson-Darling p 0.319; models kept: normal and smoothed
- +2% of total cycles is +7.30% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 35 of 53 (resolution: 35; margin: 35) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 35 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 34 | yes | no |
| Change: margin | 33rd value `< 0.02` | 34 | yes | no |

## aa-app: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.42% | +0.24% | -0.55% | -3.48% to +2.34% | +0.42% | +0.55% | -0.24% |
| cycles, user | -0.76% | +0.50% | -1.19% | -9.52% to +6.79% | +0.78% | +1.21% | -0.48% |
| cycles, kernel | -0.04% | +0.17% | -0.36% | -2.55% to +1.54% | +0.05% | +0.36% | -0.17% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.01% to +0.02% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.27% | +0.77% | -1.21% | -6.11% to +9.26% | +0.27% | +1.29% | -0.69% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 48 | base-p7088 | base-p19312 | 34602 | 34595 | +0.24% | -0.35% to +3.31% | +2.46% | -0.05% | -0.00% | -2.53% |
| 4 | 49 | base-p17728 | base-p5696 | 34643 | 34903 | +0.59% | -0.94% to +1.83% | +3.16% | -0.36% | +0.00% | -2.41% |
| 5 | 5 | base-p10304 | base-p12880 | 34512 | 34775 | +0.74% | +0.29% to +1.25% | +1.29% | +0.39% | +0.00% | +3.16% |
| 8 | 18 | base-p5904 | base-p17280 | 34920 | 34352 | -1.48% | -7.04% to +0.75% | -6.29% | -0.54% | +0.00% | -1.86% |
| 9 | 41 | base-p1856 | base-p23072 | 34828 | 34966 | +0.67% | -2.65% to +1.63% | +0.54% | +0.14% | -0.00% | -1.72% |
| 12 | 3 | base-p25824 | base-p38336 | 35795 | 35149 | -0.93% | -4.08% to +3.16% | -0.64% | -1.04% | -0.00% | -2.06% |
| 13 | 35 | base-p11488 | base-p14400 | 34990 | 35147 | +0.45% | -3.07% to +3.10% | +0.50% | +0.43% | +0.00% | -2.60% |
| 16 | 23 | base-p26592 | base-p37584 | 34906 | 34954 | -0.08% | -1.50% to +0.53% | -1.19% | +0.34% | -0.00% | +1.33% |
| 17 | 9 | base-p20288 | base-p7008 | 34434 | 34962 | +1.35% | -1.21% to +2.01% | +2.71% | +0.90% | -0.01% | +5.17% |
| 20 | 38 | base-p6672 | base-p16656 | 34722 | 34549 | -0.50% | -3.00% to +1.38% | -2.53% | +0.17% | -0.00% | -2.86% |
| 21 | 40 | base-p32176 | base-p35664 | 34413 | 34526 | +0.12% | -1.16% to +1.67% | -0.76% | +0.76% | -0.00% | -2.49% |
| 24 | 12 | base-p15536 | base-p11808 | 34837 | 34494 | -0.97% | -2.79% to -0.56% | -3.35% | -0.20% | +0.00% | -0.71% |
| 25 | 43 | base-p27360 | base-p37920 | 35333 | 34865 | -1.67% | -2.54% to +2.14% | -1.97% | -1.56% | +0.01% | +2.46% |
| 28 | 8 | base-p5552 | base-p17680 | 34832 | 35170 | +1.65% | -1.20% to +3.72% | +3.13% | +0.64% | +0.00% | +5.36% |
| 29 | 22 | base-p15888 | base-p11408 | 34018 | 34896 | +2.34% | +1.19% to +3.31% | +4.44% | +1.54% | +0.00% | +7.64% |
| 32 | 1 | base-p320 | base-p22848 | 35330 | 34789 | -1.33% | -2.52% to -0.84% | -3.79% | -0.78% | -0.00% | +4.76% |
| 33 | 2 | base-p15120 | base-p12160 | 34620 | 34610 | -0.50% | -1.01% to +4.97% | -0.94% | +0.17% | -0.00% | +0.61% |
| 36 | 6 | base-p21008 | base-p2192 | 35391 | 34936 | -1.08% | -2.45% to -0.16% | -0.80% | -0.63% | -0.00% | +0.41% |
| 37 | 37 | base-p32832 | base-p29200 | 34786 | 35290 | +1.69% | -3.22% to +3.26% | +3.20% | +1.02% | +0.00% | -1.09% |
| 40 | 21 | base-p1088 | base-p22096 | 34431 | 34809 | +1.10% | -1.66% to +2.55% | +4.53% | -0.18% | -0.01% | +1.20% |
| 41 | 26 | base-p21776 | base-p1440 | 35456 | 34917 | -1.41% | -2.68% to +0.78% | -3.22% | -0.75% | +0.00% | -2.51% |
| 44 | 25 | base-p11072 | base-p16224 | 34444 | 34457 | -0.55% | -1.99% to +3.40% | -1.71% | +0.26% | -0.00% | +0.98% |
| 45 | 13 | base-p26176 | base-p38000 | 34814 | 34594 | -0.60% | -1.14% to -0.18% | +0.95% | -1.33% | +0.00% | +4.52% |
| 48 | 47 | base-p33248 | base-p31856 | 34747 | 35270 | +1.48% | -0.57% to +3.15% | +1.38% | +0.53% | +0.01% | -1.18% |
| 49 | 4 | base-p40624 | base-p27648 | 34714 | 34672 | +0.34% | -0.84% to +0.54% | +2.25% | -0.88% | +0.00% | +9.26% |
| 52 | 29 | base-p16960 | base-p6256 | 35142 | 34432 | -2.52% | -3.66% to -0.25% | -2.51% | -1.50% | -0.00% | -0.09% |
| 53 | 17 | base-p36160 | base-p32064 | 35040 | 35512 | +1.36% | -0.44% to +3.02% | +1.32% | +1.22% | +0.00% | +4.32% |
| 56 | 16 | base-p21424 | base-p1840 | 34647 | 34703 | -0.82% | -3.51% to +1.94% | -3.14% | +0.07% | +0.00% | +0.05% |
| 57 | 52 | base-p12976 | base-p16256 | 34643 | 34370 | -0.87% | -1.95% to +0.52% | -0.95% | -0.84% | -0.00% | -0.27% |
| 60 | 46 | base-p22544 | base-p3376 | 34503 | 34197 | -0.85% | -3.03% to +0.56% | -0.55% | -1.25% | +0.00% | +0.03% |
| 61 | 31 | base-p1504 | base-p20528 | 34493 | 34247 | -0.55% | -1.10% to -0.11% | -2.60% | +0.01% | -0.01% | +1.13% |
| 64 | 33 | base-p26944 | base-p39424 | 34260 | 34226 | +0.34% | -0.40% to +0.69% | -1.19% | +0.33% | -0.00% | -1.38% |
| 65 | 32 | base-p16304 | base-p12080 | 35102 | 34546 | -1.42% | -2.83% to +1.44% | -5.62% | +0.04% | +0.01% | +1.20% |
| 68 | 53 | base-p27712 | base-p40592 | 34209 | 34909 | +2.05% | -0.69% to +14.35% | +5.85% | +0.68% | +0.00% | +0.77% |
| 69 | 10 | base-p30992 | base-p33184 | 34947 | 34200 | -2.05% | -4.18% to +1.34% | -3.62% | -1.42% | -0.00% | -2.05% |
| 72 | 42 | base-p12560 | base-p9504 | 34335 | 34427 | +0.06% | -0.89% to +1.47% | -1.16% | +0.49% | -0.00% | -0.30% |
| 73 | 44 | base-p38064 | base-p25440 | 34340 | 34748 | +1.43% | -0.82% to +2.46% | +3.37% | +0.89% | +0.00% | -2.49% |
| 76 | 20 | base-p31408 | base-p32768 | 34580 | 34369 | -0.82% | -1.61% to +2.35% | -2.42% | -0.04% | -0.00% | -5.03% |
| 77 | 27 | base-p36576 | base-p31712 | 35053 | 34632 | -1.45% | -3.53% to -0.13% | -2.91% | -1.00% | -0.00% | -3.70% |
| 80 | 7 | base-p35808 | base-p32464 | 34995 | 34567 | -0.53% | -2.03% to +0.38% | -2.88% | -0.04% | +0.00% | -1.21% |
| 81 | 50 | base-p32528 | base-p34240 | 34255 | 34274 | -0.47% | -1.60% to +1.50% | -0.07% | -0.48% | -0.00% | +3.63% |
| 84 | 36 | base-p22192 | base-p832 | 35085 | 33800 | -3.48% | -7.06% to -2.17% | -9.52% | -0.57% | -0.00% | -2.77% |
| 85 | 28 | base-p6320 | base-p16928 | 34516 | 35208 | +1.29% | +0.89% to +4.23% | +6.79% | -0.52% | +0.00% | +5.82% |
| 88 | 14 | base-p36880 | base-p27312 | 34143 | 34392 | +1.03% | -2.71% to +3.41% | +1.05% | +1.02% | +0.00% | -2.88% |
| 89 | 19 | base-p16608 | base-p6592 | 34271 | 34365 | -0.42% | -7.93% to +0.66% | -0.81% | -0.88% | +0.00% | -4.04% |
| 92 | 30 | base-p31760 | base-p36528 | 34549 | 35024 | +1.25% | -0.01% to +3.55% | +5.45% | +0.36% | -0.00% | +5.00% |
| 93 | 45 | base-p11840 | base-p12848 | 34911 | 34451 | -0.34% | -8.45% to +0.04% | -2.01% | -0.20% | +0.02% | -1.00% |
| 96 | 34 | base-p37648 | base-p27008 | 36034 | 34924 | -3.26% | -4.46% to -0.79% | -5.06% | -2.55% | -0.00% | -2.40% |
| 97 | 15 | base-p10720 | base-p12528 | 34846 | 34564 | -0.42% | -2.34% to +0.05% | -2.45% | -0.30% | -0.00% | -6.11% |
| 100 | 24 | base-p37296 | base-p26896 | 34818 | 34587 | -0.31% | -2.47% to +2.26% | +0.71% | -0.70% | +0.01% | -2.61% |
| 101 | 11 | base-p736 | base-p22496 | 35227 | 34816 | -0.71% | -1.44% to +8.09% | -0.66% | -0.73% | -0.00% | +3.04% |
| 104 | 51 | base-p2272 | base-p21632 | 34320 | 34622 | +1.11% | -0.76% to +3.59% | +3.05% | +0.65% | +0.00% | +3.85% |
| 105 | 39 | base-p17376 | base-p7248 | 34150 | 34431 | +0.83% | -1.75% to +6.55% | -0.57% | +1.35% | +0.00% | +4.92% |

## change-app: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.28% | +0.03% | -0.61% | -3.62% to +2.59% | +0.28% | +0.66% | -0.01% |
| cycles, user | -1.22% | +0.23% | -2.55% | -7.74% to +9.11% | +1.27% | +2.63% | -0.22% |
| cycles, kernel | +0.17% | +0.38% | -0.14% | -2.67% to +2.18% | -0.17% | +0.15% | -0.36% |
| instructions, user | +0.08% | +0.08% | +0.08% | +0.07% to +0.09% | -0.08% | -0.08% | -0.08% |
| L1 instruction-cache misses, user | +0.71% | +1.57% | +0.10% | -7.05% to +9.34% | -0.70% | -0.10% | -1.52% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 48 | base-p7088 | head-p7088 | 34560 | 34261 | -0.91% | -4.99% to +0.39% | -2.76% | -0.54% | +0.08% | -4.24% |
| 3 | 49 | base-p17728 | head-p17728 | 34489 | 35035 | +1.49% | -0.43% to +2.67% | +3.77% | +0.66% | +0.08% | +1.55% |
| 6 | 5 | base-p10304 | head-p10304 | 34948 | 35131 | +0.53% | -0.55% to +2.40% | +3.43% | -0.14% | +0.08% | -5.17% |
| 7 | 18 | base-p5904 | head-p5904 | 34806 | 34877 | +0.12% | -0.95% to +1.38% | -2.55% | +1.26% | +0.08% | +3.32% |
| 10 | 41 | base-p1856 | head-p1856 | 34733 | 34558 | -0.61% | -2.13% to +1.72% | -0.38% | -0.60% | +0.08% | +0.13% |
| 11 | 3 | base-p25824 | head-p25824 | 35002 | 34491 | -1.47% | -2.24% to +0.47% | -3.02% | -0.65% | +0.08% | +7.04% |
| 14 | 35 | base-p11488 | head-p11488 | 34749 | 34410 | -0.72% | -4.22% to +0.29% | -2.86% | -0.11% | +0.08% | -7.05% |
| 15 | 23 | base-p26592 | head-p26592 | 35327 | 35140 | -0.45% | -3.06% to +3.24% | -2.55% | +0.38% | +0.07% | -1.28% |
| 18 | 9 | base-p20288 | head-p20288 | 34785 | 34439 | -0.88% | -2.21% to +0.60% | -2.34% | -0.38% | +0.08% | +0.12% |
| 19 | 38 | base-p6672 | head-p6672 | 34558 | 34580 | -0.03% | -0.83% to +0.97% | -1.00% | +0.34% | +0.08% | +0.78% |
| 22 | 40 | base-p32176 | head-p32176 | 34881 | 34459 | -1.18% | -4.13% to +0.93% | +0.40% | -1.77% | +0.08% | -3.36% |
| 23 | 12 | base-p15536 | head-p15536 | 35120 | 34702 | -1.50% | -2.18% to +6.03% | +0.23% | -1.83% | +0.08% | +0.27% |
| 26 | 43 | base-p27360 | head-p27360 | 34871 | 34489 | -1.09% | -3.21% to +2.85% | -2.45% | -0.57% | +0.08% | +4.15% |
| 27 | 8 | base-p5552 | head-p5552 | 34892 | 35022 | +0.37% | -1.12% to +1.70% | -0.63% | +1.37% | +0.08% | +1.57% |
| 30 | 22 | base-p15888 | head-p15888 | 34388 | 34861 | +1.41% | -1.50% to +5.56% | +3.95% | +0.46% | +0.08% | +3.26% |
| 31 | 1 | base-p320 | head-p320 | 34816 | 34691 | -0.34% | -3.52% to +2.21% | -4.33% | +0.17% | +0.09% | +0.71% |
| 34 | 2 | base-p15120 | head-p15120 | 34726 | 34529 | +0.03% | -3.63% to +2.32% | -0.78% | +0.32% | +0.08% | +0.80% |
| 35 | 6 | base-p21008 | head-p21008 | 35045 | 34280 | -1.66% | -4.33% to +1.20% | -6.14% | +0.09% | +0.08% | -3.92% |
| 38 | 37 | base-p32832 | head-p32832 | 34855 | 34504 | -0.71% | -3.84% to +0.68% | -1.73% | -0.58% | +0.08% | -2.47% |
| 39 | 21 | base-p1088 | head-p1088 | 34354 | 34950 | +2.40% | +0.38% to +2.46% | +4.16% | +1.12% | +0.08% | +2.73% |
| 42 | 26 | base-p21776 | head-p21776 | 35043 | 34424 | -1.71% | -5.89% to -0.66% | -7.47% | +0.61% | +0.08% | -5.47% |
| 43 | 25 | base-p11072 | head-p11072 | 34438 | 34374 | -0.26% | -1.80% to +1.85% | -0.66% | -0.11% | +0.08% | +1.80% |
| 46 | 13 | base-p26176 | head-p26176 | 34914 | 34694 | +0.96% | -2.69% to +2.16% | +1.05% | +0.51% | +0.07% | +7.20% |
| 47 | 47 | base-p33248 | head-p33248 | 34528 | 35205 | +1.28% | -0.73% to +4.26% | +2.72% | +0.76% | +0.08% | +2.56% |
| 50 | 4 | base-p40624 | head-p40624 | 34648 | 34891 | +0.97% | -0.56% to +1.30% | +2.08% | +0.35% | +0.08% | +5.97% |
| 51 | 29 | base-p16960 | head-p16960 | 34473 | 34217 | -0.90% | -3.70% to +0.40% | -5.11% | +0.71% | +0.08% | +1.32% |
| 54 | 17 | base-p36160 | head-p36160 | 34818 | 34618 | -0.36% | -3.15% to +0.57% | -2.85% | +0.37% | +0.08% | -0.74% |
| 55 | 16 | base-p21424 | head-p21424 | 35335 | 35459 | +0.13% | -1.26% to +3.84% | +1.01% | -0.22% | +0.08% | +4.24% |
| 58 | 52 | base-p12976 | head-p12976 | 34592 | 34772 | +1.08% | -0.56% to +4.35% | +2.77% | +0.79% | +0.07% | +5.42% |
| 59 | 46 | base-p22544 | head-p22544 | 34303 | 34739 | +1.35% | -2.01% to +3.47% | +5.10% | -0.03% | +0.08% | +4.94% |
| 62 | 31 | base-p1504 | head-p1504 | 34888 | 34672 | -1.77% | -3.73% to +0.27% | -5.15% | -0.55% | +0.08% | +2.53% |
| 63 | 33 | base-p26944 | head-p26944 | 33758 | 33984 | +0.39% | -0.76% to +2.05% | -2.10% | +2.18% | +0.07% | -3.67% |
| 66 | 32 | base-p16304 | head-p16304 | 34686 | 35001 | +1.00% | -4.73% to +2.17% | +0.42% | +0.59% | +0.08% | +6.11% |
| 67 | 53 | base-p27712 | head-p27712 | 34943 | 34715 | -0.59% | -3.84% to +4.78% | +1.25% | -1.15% | +0.08% | +5.14% |
| 70 | 10 | base-p30992 | head-p30992 | 35170 | 34801 | -1.05% | -4.33% to +1.18% | -2.81% | -0.82% | +0.08% | -0.40% |
| 71 | 42 | base-p12560 | head-p12560 | 35088 | 34617 | -1.53% | -17.48% to +7.46% | -3.29% | -0.78% | +0.08% | +0.31% |
| 74 | 44 | base-p38064 | head-p38064 | 34161 | 34950 | +1.91% | +0.59% to +2.70% | +2.88% | +1.83% | +0.08% | -1.06% |
| 75 | 20 | base-p31408 | head-p31408 | 34737 | 34366 | -1.86% | -2.54% to +3.35% | -5.68% | +0.56% | +0.08% | -0.54% |
| 78 | 27 | base-p36576 | head-p36576 | 34478 | 34383 | -0.28% | -2.20% to +1.14% | -4.02% | +0.82% | +0.08% | -0.68% |
| 79 | 7 | base-p35808 | head-p35808 | 35084 | 34010 | -3.62% | -4.59% to -1.08% | -5.96% | -2.67% | +0.07% | -4.51% |
| 82 | 50 | base-p32528 | head-p32528 | 34534 | 34663 | +0.72% | -3.35% to +1.85% | +3.54% | -0.72% | +0.08% | +2.51% |
| 83 | 36 | base-p22192 | head-p22192 | 35080 | 34144 | -3.00% | -4.32% to -2.46% | -7.74% | -1.02% | +0.08% | -3.06% |
| 86 | 28 | base-p6320 | head-p6320 | 34493 | 34825 | +0.96% | -0.35% to +2.65% | +2.03% | +1.02% | +0.08% | +4.04% |
| 87 | 14 | base-p36880 | head-p36880 | 34318 | 34870 | +2.39% | -2.69% to +3.08% | +3.64% | +1.55% | +0.08% | +1.15% |
| 90 | 19 | base-p16608 | head-p16608 | 33780 | 34743 | +2.59% | -0.05% to +5.56% | +9.11% | +0.23% | +0.08% | +2.82% |
| 91 | 30 | base-p31760 | head-p31760 | 34838 | 34169 | -1.41% | -5.77% to +0.82% | -1.22% | -1.53% | +0.09% | -0.82% |
| 94 | 45 | base-p11840 | head-p11840 | 34761 | 34679 | -0.26% | -2.48% to +1.50% | -3.65% | +1.01% | +0.08% | +0.47% |
| 95 | 34 | base-p37648 | head-p37648 | 34532 | 34205 | -2.03% | -2.58% to -0.09% | -3.63% | -1.38% | +0.09% | -3.65% |
| 98 | 15 | base-p10720 | head-p10720 | 34580 | 34551 | -0.27% | -1.85% to +2.22% | -1.83% | +0.07% | +0.08% | +0.10% |
| 99 | 24 | base-p37296 | head-p37296 | 34161 | 34044 | -0.32% | -1.10% to +1.22% | -3.12% | +0.80% | +0.08% | -5.74% |
| 102 | 11 | base-p736 | head-p736 | 35756 | 34823 | -2.40% | -3.88% to -1.68% | -6.75% | -0.83% | +0.08% | -1.50% |
| 103 | 51 | base-p2272 | head-p2272 | 34005 | 34622 | +1.88% | +0.66% to +2.72% | +3.21% | +1.38% | +0.08% | +5.57% |
| 106 | 39 | base-p17376 | head-p17376 | 33909 | 33866 | -0.06% | -5.31% to +0.77% | +1.00% | -0.60% | +0.08% | +9.34% |

## Code aligned beyond 16 bytes

`base`: 6103 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5698), 0 aligned beyond 16 bytes.

`head`: 6064 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5659), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

