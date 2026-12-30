# server-switch-offer: `offer` across placements, the gated run

Run sealed-v2-34592372-7002-4f1c-8224-e2a15dbdf835, plan sha256 792098817c99662c0228b5caee367ebe56c62f9fe7e13f4072b0b6f2023c52bf, inputs sha256 8af4363d99fc4b36c555a4e0d6636f9292bee978cdfe722adf8539fe67cf86b5 (the 15 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5b7e3008a8baaa3c7c1369983f1a27d93b41e0db, head 278d15701ac9e9811611d8a35d21e9baa670d060; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122915. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 748ea2394ecc4e069d4b003d1aea92ad1710729d3085a5189da2fa14c0dae449, and link-orders.txt).

The workload as the plan declares it: GET /pipeline with Connection: upgrade and Upgrade: websocket to the counted kit's configuration server-tower, whose service has no Corten router and answers 200 on both sides. The base made no offer of a switch; the head makes one, which nothing takes, and closes it (kinds 1 and 5). Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-offer, as recorded | 53 of 53 | +0.04% | +0.33% | -0.33% | |
| aa-offer, labels swapped | | -0.01% | +0.33% | -0.32% | A/A: **resolved** |
| change-offer | 53 of 53 | +4.27% | +4.69% | +3.90% | **misses +2%** |

The A/A's lowest and highest placement median as recorded: -3.00% to +3.38% (standard deviation 1.38%); the change's: +0.59% to +6.69%.

- The margin, `offer`: **miss** (misses +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.4e-1, p 0.363; Spearman's correlation with run order rho -1.5e-1, p 0.275; zero inside -0.33% to +0.33%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.38%; Shapiro-Wilk p 0.651, Anderson-Darling p 0.478; models kept: normal and smoothed
- +2% of total cycles is +10.96% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 38 of 53 (resolution: 38; margin: 38) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 34 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 38 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 22 | no | no |

## aa-offer: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.04% | +0.33% | -0.33% | -3.00% to +3.38% | -0.01% | +0.33% | -0.32% |
| cycles, user | +0.64% | +1.11% | -1.04% | -10.11% to +9.59% | -0.55% | +1.09% | -1.07% |
| cycles, kernel | +0.05% | +0.21% | -0.08% | -2.53% to +2.19% | -0.05% | +0.08% | -0.21% |
| instructions, user | -0.00% | +0.08% | -0.08% | -1.24% to +1.09% | +0.00% | +0.08% | -0.08% |
| L1 instruction-cache misses, user | -0.43% | +0.89% | -1.28% | -10.46% to +9.85% | +0.49% | +1.31% | -0.88% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 26 | base-p21776 | base-p1440 | 27962 | 28153 | +0.68% | -1.96% to +2.90% | +0.93% | +0.64% | -0.73% | +0.52% |
| 4 | 51 | base-p2272 | base-p21632 | 28411 | 28574 | +0.73% | -4.03% to +1.86% | -4.33% | +1.38% | -1.12% | +0.89% |
| 5 | 25 | base-p11072 | base-p16224 | 28341 | 28676 | +1.52% | -0.12% to +1.93% | +2.01% | +1.02% | +0.52% | +2.42% |
| 8 | 46 | base-p22544 | base-p3376 | 27758 | 27976 | +1.39% | -1.53% to +3.08% | +5.21% | +0.59% | +0.52% | +5.05% |
| 9 | 42 | base-p12560 | base-p9504 | 28508 | 28172 | -0.80% | -3.44% to +1.40% | -4.19% | +0.04% | -0.08% | -5.14% |
| 12 | 34 | base-p37648 | base-p27008 | 28014 | 28319 | +0.77% | +0.01% to +3.39% | +5.10% | -0.49% | +0.56% | +0.85% |
| 13 | 10 | base-p30992 | base-p33184 | 27748 | 28731 | +3.08% | +2.17% to +5.79% | +9.59% | +1.79% | +0.66% | +1.94% |
| 16 | 9 | base-p20288 | base-p7008 | 28453 | 28536 | -0.56% | -1.37% to +3.70% | -4.20% | +0.35% | +0.44% | +1.19% |
| 17 | 37 | base-p32832 | base-p29200 | 28609 | 28610 | +0.11% | -3.77% to +2.36% | +4.45% | -0.83% | +0.26% | +2.77% |
| 20 | 45 | base-p11840 | base-p12848 | 27924 | 27827 | -0.22% | -4.07% to +3.11% | -2.79% | +0.35% | -0.39% | +4.11% |
| 21 | 22 | base-p15888 | base-p11408 | 28284 | 27812 | -2.19% | -6.00% to +0.06% | -6.21% | -1.26% | +1.09% | -10.46% |
| 24 | 5 | base-p10304 | base-p12880 | 28843 | 28058 | -2.34% | -3.42% to -1.66% | -9.95% | -0.69% | -0.49% | -5.34% |
| 25 | 20 | base-p31408 | base-p32768 | 29127 | 29065 | +0.64% | -2.40% to +1.56% | +2.57% | +0.21% | -0.16% | -4.60% |
| 28 | 47 | base-p33248 | base-p31856 | 28650 | 28870 | +0.85% | -1.55% to +3.65% | +1.48% | +0.09% | -0.11% | +6.35% |
| 29 | 15 | base-p10720 | base-p12528 | 28745 | 28135 | -1.81% | -5.22% to +0.87% | -3.04% | -1.52% | +0.05% | +1.52% |
| 32 | 44 | base-p38064 | base-p25440 | 28383 | 28231 | +0.72% | -3.74% to +3.12% | +2.23% | +0.40% | -0.44% | +5.14% |
| 33 | 11 | base-p736 | base-p22496 | 29097 | 28372 | -2.59% | -4.86% to -0.68% | -6.69% | -1.80% | -0.60% | -1.22% |
| 36 | 24 | base-p37296 | base-p26896 | 28254 | 28234 | +0.33% | -1.68% to +2.12% | +1.60% | +0.19% | +0.08% | -2.15% |
| 37 | 30 | base-p31760 | base-p36528 | 28892 | 28485 | -1.17% | -2.32% to +1.58% | -5.29% | -0.06% | -0.08% | +3.16% |
| 40 | 36 | base-p22192 | base-p832 | 28349 | 28262 | +0.38% | -1.11% to +1.49% | +2.48% | -0.18% | -0.00% | -1.12% |
| 41 | 8 | base-p5552 | base-p17680 | 28266 | 28801 | +1.89% | +0.09% to +2.33% | +6.30% | +0.84% | +0.60% | +2.26% |
| 44 | 53 | base-p27712 | base-p40592 | 28333 | 27944 | -1.62% | -3.81% to +4.93% | -10.11% | +0.39% | -0.08% | +0.68% |
| 45 | 38 | base-p6672 | base-p16656 | 28365 | 28637 | +1.25% | -2.88% to +3.40% | +1.66% | +1.13% | +0.00% | -4.75% |
| 48 | 29 | base-p16960 | base-p6256 | 28340 | 28353 | -0.20% | -1.83% to +2.33% | +0.11% | -0.05% | -1.07% | -1.80% |
| 49 | 14 | base-p36880 | base-p27312 | 28585 | 28097 | -1.58% | -4.03% to -0.87% | -7.28% | -0.35% | -0.00% | -2.33% |
| 52 | 17 | base-p36160 | base-p32064 | 27764 | 27752 | -0.36% | -3.12% to +4.26% | -2.72% | +0.17% | -1.11% | -0.43% |
| 53 | 13 | base-p26176 | base-p38000 | 27966 | 28442 | +1.70% | -1.40% to +3.15% | +6.43% | +0.39% | -0.57% | +2.38% |
| 56 | 33 | base-p26944 | base-p39424 | 28483 | 28190 | -0.21% | -5.13% to +1.15% | -1.82% | +0.05% | -0.13% | -1.62% |
| 57 | 40 | base-p32176 | base-p35664 | 28696 | 27927 | -2.25% | -5.86% to -1.05% | -5.79% | -1.46% | -0.52% | -6.97% |
| 60 | 4 | base-p40624 | base-p27648 | 28205 | 28443 | +0.08% | -0.77% to +3.39% | +0.95% | -0.08% | +0.00% | +3.57% |
| 61 | 7 | base-p35808 | base-p32464 | 27814 | 28062 | +0.27% | -1.70% to +2.40% | -2.49% | +1.02% | -0.06% | -1.01% |
| 64 | 50 | base-p32528 | base-p34240 | 28174 | 28002 | -0.36% | -1.29% to +2.55% | +2.96% | -1.03% | +0.60% | -1.28% |
| 65 | 27 | base-p36576 | base-p31712 | 28366 | 28059 | -1.91% | -2.80% to -0.17% | -6.19% | -0.94% | -0.16% | -5.26% |
| 68 | 32 | base-p16304 | base-p12080 | 27810 | 28256 | +1.42% | +0.93% to +1.91% | +2.84% | +1.05% | +0.08% | +9.85% |
| 69 | 41 | base-p1856 | base-p23072 | 28663 | 27995 | -3.00% | -5.14% to +4.00% | -0.31% | -2.53% | -0.52% | -2.57% |
| 72 | 3 | base-p25824 | base-p38336 | 28460 | 28765 | +1.08% | -3.72% to +3.33% | +2.83% | +0.69% | +0.58% | -1.34% |
| 73 | 1 | base-p320 | base-p22848 | 28303 | 28331 | -0.33% | -1.10% to +0.43% | -3.30% | -0.01% | +0.65% | -4.06% |
| 76 | 12 | base-p15536 | base-p11808 | 28350 | 28187 | -0.10% | -2.25% to +1.89% | -0.95% | +0.21% | +0.44% | +5.93% |
| 77 | 19 | base-p16608 | base-p6592 | 27949 | 28243 | +0.45% | -1.62% to +3.57% | +0.64% | +0.42% | +0.08% | +0.73% |
| 80 | 6 | base-p21008 | base-p2192 | 27854 | 27739 | -0.40% | -4.82% to +1.92% | -1.04% | -0.26% | -0.60% | -3.31% |
| 81 | 16 | base-p21424 | base-p1840 | 28436 | 28507 | +0.59% | -1.30% to +1.99% | +0.03% | +0.72% | +0.08% | +3.39% |
| 84 | 49 | base-p17728 | base-p5696 | 28136 | 28927 | +3.38% | -2.42% to +6.59% | +8.91% | +2.19% | +0.61% | +5.65% |
| 85 | 18 | base-p5904 | base-p17280 | 28366 | 28288 | -0.64% | -2.52% to +2.22% | +1.67% | -0.77% | +0.11% | +2.70% |
| 88 | 43 | base-p27360 | base-p37920 | 28042 | 28466 | +2.02% | -1.97% to +2.97% | +6.28% | +1.06% | +0.00% | -1.06% |
| 89 | 52 | base-p12976 | base-p16256 | 28140 | 28274 | -0.18% | -0.75% to +2.48% | +3.14% | -0.74% | +0.13% | +3.64% |
| 92 | 35 | base-p11488 | base-p14400 | 28831 | 28477 | -1.29% | -2.65% to +2.24% | -3.78% | -0.72% | +0.08% | -1.50% |
| 93 | 28 | base-p6320 | base-p16928 | 28013 | 28022 | +0.04% | -3.29% to +2.25% | +0.39% | -0.04% | -0.47% | -0.41% |
| 96 | 39 | base-p17376 | base-p7248 | 27976 | 28127 | +0.54% | -3.20% to +4.71% | +0.81% | +0.49% | -0.08% | -3.71% |
| 97 | 31 | base-p1504 | base-p20528 | 28377 | 27893 | -1.69% | -3.83% to +2.68% | -2.40% | -1.45% | -0.13% | -0.61% |
| 100 | 2 | base-p15120 | base-p12160 | 28355 | 27810 | -1.82% | -3.83% to +0.20% | -7.99% | -0.40% | -0.36% | -8.36% |
| 101 | 23 | base-p26592 | base-p37584 | 28498 | 28458 | +0.09% | -0.42% to +1.05% | +1.11% | -0.42% | -1.24% | -1.75% |
| 104 | 48 | base-p7088 | base-p19312 | 28684 | 28756 | +0.21% | -1.01% to +4.06% | +0.66% | +0.12% | +0.68% | +1.96% |
| 105 | 21 | base-p1088 | base-p22096 | 28705 | 28518 | -0.69% | -4.03% to +0.01% | +0.75% | -1.28% | -0.00% | -5.30% |

## change-offer: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +4.27% | +4.69% | +3.90% | +0.59% to +6.69% | -4.08% | -3.74% | -4.48% |
| cycles, user | +17.05% | +18.61% | +15.99% | +8.40% to +28.85% | -14.56% | -13.74% | -15.69% |
| cycles, kernel | +1.31% | +1.42% | +1.02% | -0.77% to +3.36% | -1.29% | -1.00% | -1.40% |
| instructions, user | +18.01% | +18.09% | +17.99% | +16.88% to +19.22% | -15.26% | -15.25% | -15.32% |
| L1 instruction-cache misses, user | +13.94% | +14.74% | +13.15% | +4.59% to +33.36% | -12.21% | -11.61% | -12.73% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 26 | base-p21776 | head-p21776 | 28122 | 29234 | +4.83% | +1.68% to +10.02% | +22.75% | +1.02% | +18.47% | +13.60% |
| 3 | 51 | base-p2272 | head-p2272 | 28411 | 28931 | +2.25% | -1.84% to +2.48% | +8.55% | +0.25% | +17.56% | +6.82% |
| 6 | 25 | base-p11072 | head-p11072 | 28358 | 29877 | +5.14% | +2.57% to +7.82% | +22.22% | +1.31% | +18.08% | +13.40% |
| 7 | 46 | base-p22544 | head-p22544 | 28385 | 29338 | +4.09% | +1.54% to +5.16% | +18.25% | +0.90% | +17.96% | +27.79% |
| 10 | 42 | base-p12560 | head-p12560 | 28181 | 29586 | +4.68% | +3.73% to +8.32% | +15.99% | +2.17% | +18.01% | +13.68% |
| 11 | 34 | base-p37648 | head-p37648 | 28573 | 29362 | +3.18% | -1.35% to +6.80% | +14.77% | +0.54% | +17.82% | +17.45% |
| 14 | 10 | base-p30992 | head-p30992 | 28323 | 29728 | +4.06% | +2.17% to +8.17% | +19.84% | +0.78% | +18.19% | +17.84% |
| 15 | 9 | base-p20288 | head-p20288 | 28307 | 29282 | +4.56% | -1.67% to +5.47% | +17.05% | +1.75% | +17.88% | +23.21% |
| 18 | 37 | base-p32832 | head-p32832 | 28655 | 29196 | +0.59% | +0.03% to +5.13% | +8.40% | -0.70% | +17.74% | +14.38% |
| 19 | 45 | base-p11840 | head-p11840 | 28184 | 29256 | +3.15% | +1.80% to +7.17% | +13.31% | +0.90% | +18.70% | +16.03% |
| 22 | 22 | base-p15888 | head-p15888 | 28552 | 29533 | +3.54% | +2.58% to +7.89% | +19.16% | +0.61% | +18.07% | +11.92% |
| 23 | 5 | base-p10304 | head-p10304 | 28573 | 29335 | +3.56% | -0.33% to +6.90% | +14.78% | +1.06% | +18.64% | +11.48% |
| 26 | 20 | base-p31408 | head-p31408 | 28620 | 29590 | +3.33% | +1.91% to +8.72% | +15.86% | +0.70% | +16.95% | +12.16% |
| 27 | 47 | base-p33248 | head-p33248 | 28444 | 29495 | +3.81% | +2.35% to +7.17% | +14.79% | +1.34% | +17.84% | +13.79% |
| 30 | 15 | base-p10720 | head-p10720 | 28398 | 29889 | +4.33% | +1.47% to +8.08% | +19.87% | +1.68% | +17.99% | +11.71% |
| 31 | 44 | base-p38064 | head-p38064 | 28142 | 30067 | +6.69% | +6.01% to +7.52% | +23.48% | +3.26% | +17.91% | +23.87% |
| 34 | 11 | base-p736 | head-p736 | 28051 | 29762 | +5.72% | +3.47% to +13.78% | +21.55% | +2.72% | +17.95% | +13.94% |
| 35 | 24 | base-p37296 | head-p37296 | 28084 | 29505 | +4.87% | +2.07% to +7.38% | +16.87% | +1.60% | +18.89% | +11.77% |
| 38 | 30 | base-p31760 | head-p31760 | 28896 | 29557 | +2.17% | +0.62% to +6.22% | +11.96% | -0.13% | +18.06% | +4.59% |
| 39 | 36 | base-p22192 | head-p22192 | 28326 | 30121 | +6.48% | +2.34% to +8.52% | +28.85% | +1.28% | +16.88% | +33.36% |
| 42 | 8 | base-p5552 | head-p5552 | 28693 | 30087 | +5.46% | +1.79% to +7.03% | +21.16% | +1.75% | +17.91% | +17.74% |
| 43 | 53 | base-p27712 | head-p27712 | 28432 | 29549 | +3.93% | +0.93% to +5.86% | +13.30% | +1.76% | +18.47% | +18.09% |
| 46 | 38 | base-p6672 | head-p6672 | 28491 | 29292 | +2.35% | +1.13% to +4.24% | +15.01% | -0.77% | +17.99% | +10.26% |
| 47 | 29 | base-p16960 | head-p16960 | 28072 | 29603 | +5.41% | +3.59% to +7.38% | +19.61% | +2.23% | +19.22% | +20.09% |
| 50 | 14 | base-p36880 | head-p36880 | 28693 | 29307 | +2.23% | +0.95% to +2.75% | +10.05% | +0.45% | +16.95% | +8.46% |
| 51 | 17 | base-p36160 | head-p36160 | 27856 | 28883 | +4.20% | +1.59% to +6.70% | +17.76% | +1.41% | +17.50% | +14.74% |
| 54 | 13 | base-p26176 | head-p26176 | 28670 | 28986 | +2.00% | +0.52% to +5.56% | +11.76% | -0.21% | +18.01% | +12.54% |
| 55 | 33 | base-p26944 | head-p26944 | 27957 | 29784 | +5.74% | +4.71% to +7.38% | +20.78% | +2.42% | +19.06% | +15.42% |
| 58 | 40 | base-p32176 | head-p32176 | 29092 | 29716 | +2.14% | +1.91% to +5.64% | +14.11% | -0.10% | +18.01% | +8.43% |
| 59 | 4 | base-p40624 | head-p40624 | 28300 | 29414 | +3.90% | +2.17% to +7.60% | +16.00% | +1.27% | +17.91% | +11.72% |
| 62 | 7 | base-p35808 | head-p35808 | 28088 | 29286 | +4.27% | +2.05% to +8.21% | +15.94% | +1.61% | +17.99% | +9.38% |
| 63 | 50 | base-p32528 | head-p32528 | 27887 | 29043 | +4.28% | +1.51% to +5.01% | +17.34% | +1.03% | +18.21% | +13.15% |
| 66 | 27 | base-p36576 | head-p36576 | 28327 | 29220 | +3.15% | -0.18% to +5.15% | +14.56% | +0.59% | +18.09% | +12.63% |
| 67 | 32 | base-p16304 | head-p16304 | 28152 | 29686 | +4.78% | +3.95% to +9.40% | +15.98% | +2.54% | +18.10% | +16.07% |
| 70 | 41 | base-p1856 | head-p1856 | 28849 | 29673 | +2.39% | +0.97% to +4.79% | +16.46% | -0.37% | +18.70% | +15.30% |
| 71 | 3 | base-p25824 | head-p25824 | 28190 | 29843 | +6.32% | +3.82% to +7.45% | +25.13% | +2.16% | +17.49% | +28.92% |
| 74 | 1 | base-p320 | head-p320 | 28069 | 29597 | +6.49% | +3.09% to +9.16% | +24.51% | +2.54% | +18.00% | +14.38% |
| 75 | 12 | base-p15536 | head-p15536 | 27823 | 29314 | +4.87% | +3.21% to +5.90% | +18.68% | +1.34% | +18.47% | +13.94% |
| 78 | 19 | base-p16608 | head-p16608 | 28166 | 29141 | +4.41% | +1.64% to +5.35% | +18.61% | +0.83% | +17.84% | +14.30% |
| 79 | 6 | base-p21008 | head-p21008 | 28654 | 29670 | +3.55% | +1.48% to +6.33% | +12.68% | +1.42% | +17.88% | +12.78% |
| 82 | 16 | base-p21424 | head-p21424 | 28313 | 29443 | +4.69% | +0.93% to +6.17% | +16.10% | +1.24% | +18.44% | +16.52% |
| 83 | 49 | base-p17728 | head-p17728 | 28339 | 29535 | +5.84% | +0.20% to +8.31% | +21.69% | +2.34% | +18.16% | +17.14% |
| 86 | 18 | base-p5904 | head-p5904 | 28094 | 29550 | +5.49% | -2.14% to +7.57% | +19.62% | +2.42% | +18.54% | +13.03% |
| 87 | 43 | base-p27360 | head-p27360 | 28049 | 29755 | +6.09% | +1.52% to +8.36% | +18.61% | +3.36% | +19.05% | +14.90% |
| 90 | 52 | base-p12976 | head-p12976 | 28077 | 29541 | +5.52% | +1.12% to +6.72% | +24.49% | +1.41% | +18.57% | +13.65% |
| 91 | 35 | base-p11488 | head-p11488 | 29189 | 29424 | +1.72% | -1.01% to +3.08% | +9.28% | -0.22% | +17.93% | +8.60% |
| 94 | 28 | base-p6320 | head-p6320 | 28020 | 29615 | +5.15% | +4.10% to +9.94% | +21.68% | +1.67% | +18.43% | +16.97% |
| 95 | 39 | base-p17376 | head-p17376 | 27974 | 29021 | +4.23% | +2.82% to +5.84% | +14.44% | +2.15% | +18.67% | +13.14% |
| 98 | 31 | base-p1504 | head-p1504 | 28514 | 29265 | +3.45% | +2.32% to +4.51% | +14.21% | +0.81% | +17.99% | +9.30% |
| 99 | 2 | base-p15120 | head-p15120 | 28049 | 29880 | +6.13% | +3.17% to +10.08% | +24.49% | +2.06% | +18.01% | +16.26% |
| 102 | 23 | base-p26592 | head-p26592 | 28367 | 29307 | +2.93% | +2.07% to +4.90% | +16.07% | +0.34% | +17.22% | +9.98% |
| 103 | 48 | base-p7088 | head-p7088 | 28535 | 30244 | +5.99% | +2.81% to +6.69% | +25.75% | +1.37% | +17.31% | +13.95% |
| 106 | 21 | base-p1088 | head-p1088 | 28622 | 29763 | +3.08% | +1.81% to +5.58% | +17.56% | +0.48% | +18.55% | +15.96% |

## Code aligned beyond 16 bytes

`base`: 6245 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 110, 16: 5838), 0 aligned beyond 16 bytes.

`head`: 6235 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 110, 16: 5828), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

