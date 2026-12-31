# page-tag-revalidated: `revalidated` across placements, the gated run

Run sealed-v2-e5eec72f-7660-43e9-a0f0-bda21394989b, plan sha256 53e4fb58ea2bfe0f7bc665d7593af2dde1784fdc363d3e98fa9ce17892e32765, inputs sha256 d4a489b4135d78b2fb62ac64acdadf07f006890ba441431a15a72b8904ddb34f (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 42292a84c1a119fad434e5fc0660c6e82065c2d2, head 24694bf9e6a1589e1ad701eb102f559c48c6d94d; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123102. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 6a8952b94fc7e231c96bed5741947c7dd92fdfb7aa6797b6a954ee3fd132ecdc, and link-orders.txt).

The workload as the plan declares it: GET /same with a browser's headers and If-None-Match: *, answered 304: the same document made and tagged on both sides and compressed on neither, so the tag, and the larger key it reads on the head (kind 3), are the largest share of a request they can be. Margin only: no reduction in cycles is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no Brotli.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 2949a36e8a07e54c618d031389c1d3fa4658a21386cc402307afd3e774c20246).

Replay checked the original two-start mask proof at every reply position.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-revalidated, as recorded | 53 of 53 | +0.99% | +1.73% | -0.40% | |
| aa-revalidated, labels swapped | | -0.98% | +0.40% | -1.70% | A/A: **resolved** |
| change-revalidated | 53 of 53 | -5.67% | -4.54% | -6.70% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.00% to +6.48% (standard deviation 2.53%); the change's: -11.61% to -0.72%.

- The margin, `revalidated`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -8.4e-2, p 0.630; Spearman's correlation with run order rho -1.2e-1, p 0.397; zero inside -0.40% to +1.73%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 2.53%; Shapiro-Wilk p 0.367, Anderson-Darling p 0.341; models kept: normal and smoothed
- +2% of total cycles is +3.13% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 50 of 53 (resolution: 50; margin: 50) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 50 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 39 | yes | no |
| Change: margin | 33rd value `< 0.02` | 33 | yes | no |

## aa-revalidated: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.99% | +1.73% | -0.40% | -4.00% to +6.48% | -0.98% | +0.40% | -1.70% |
| cycles, user | +1.82% | +3.02% | +0.09% | -5.71% to +8.67% | -1.78% | -0.09% | -2.93% |
| cycles, kernel | -0.24% | -0.15% | -0.51% | -2.17% to +1.70% | +0.25% | +0.52% | +0.15% |
| instructions, user | +0.00% | +0.00% | +0.00% | -0.00% to +0.00% | -0.00% | -0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.16% | +0.61% | -0.85% | -7.61% to +12.18% | +0.16% | +0.86% | -0.60% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 22 | base-p15888 | base-p11408 | 76207 | 74639 | -1.92% | -3.22% to -0.74% | -2.88% | -0.21% | -0.00% | -7.61% |
| 4 | 38 | base-p6672 | base-p16656 | 77629 | 76201 | -1.58% | -3.42% to +25.23% | -3.65% | +1.31% | -0.00% | +1.76% |
| 5 | 30 | base-p31760 | base-p36528 | 75969 | 78399 | +3.54% | +1.39% to +8.33% | +4.74% | +1.41% | +0.00% | +2.37% |
| 8 | 25 | base-p11072 | base-p16224 | 77165 | 76512 | -1.47% | -7.46% to +1.55% | -2.39% | +0.42% | -0.00% | +7.02% |
| 9 | 11 | base-p736 | base-p22496 | 77634 | 78198 | +0.56% | -5.41% to +1.85% | +1.23% | -0.65% | +0.00% | +0.37% |
| 12 | 9 | base-p20288 | base-p7008 | 74397 | 75488 | +2.25% | +0.22% to +3.64% | +3.15% | -0.15% | +0.00% | +1.33% |
| 13 | 17 | base-p36160 | base-p32064 | 75312 | 78179 | +3.69% | +3.03% to +4.82% | +5.46% | +0.49% | +0.00% | +1.33% |
| 16 | 40 | base-p32176 | base-p35664 | 74834 | 77518 | +2.71% | -7.74% to +4.75% | +4.18% | +0.15% | +0.00% | +0.61% |
| 17 | 5 | base-p10304 | base-p12880 | 77648 | 78110 | +0.35% | -0.08% to +1.56% | +0.60% | -0.22% | +0.00% | -3.22% |
| 20 | 44 | base-p38064 | base-p25440 | 79241 | 77543 | -2.59% | -3.96% to +0.18% | -3.36% | -1.08% | +0.00% | -4.50% |
| 21 | 18 | base-p5904 | base-p17280 | 75854 | 78201 | +2.58% | -1.04% to +4.16% | +4.30% | -0.41% | +0.00% | -3.63% |
| 24 | 53 | base-p27712 | base-p40592 | 77500 | 75473 | -2.28% | -4.00% to -0.60% | -2.90% | -1.17% | -0.00% | -2.05% |
| 25 | 28 | base-p6320 | base-p16928 | 77082 | 77883 | +1.45% | -0.09% to +3.28% | +3.26% | -1.75% | +0.00% | -3.82% |
| 28 | 32 | base-p16304 | base-p12080 | 76793 | 78808 | +2.62% | -1.76% to +3.86% | +3.75% | -0.47% | +0.00% | -0.85% |
| 29 | 49 | base-p17728 | base-p5696 | 77364 | 78493 | +1.74% | +0.09% to +3.49% | +2.85% | -0.24% | +0.00% | +12.18% |
| 32 | 47 | base-p33248 | base-p31856 | 77244 | 78454 | +1.60% | +0.75% to +2.31% | +2.69% | -0.65% | -0.00% | -2.17% |
| 33 | 7 | base-p35808 | base-p32464 | 74982 | 76864 | +2.95% | +1.24% to +3.08% | +3.89% | +1.18% | +0.00% | +4.89% |
| 36 | 1 | base-p320 | base-p22848 | 74551 | 77870 | +4.76% | +2.24% to +7.36% | +7.11% | +0.61% | +0.00% | -4.30% |
| 37 | 46 | base-p22544 | base-p3376 | 78604 | 75616 | -3.58% | -5.62% to -2.94% | -5.24% | -0.37% | -0.00% | +1.29% |
| 40 | 15 | base-p10720 | base-p12528 | 76557 | 78151 | +2.09% | +0.96% to +2.87% | +3.54% | -1.25% | +0.00% | -1.30% |
| 41 | 36 | base-p22192 | base-p832 | 76480 | 76271 | -0.42% | -0.89% to +1.33% | +0.09% | -0.58% | +0.00% | +0.28% |
| 44 | 45 | base-p11840 | base-p12848 | 75587 | 76580 | +1.32% | -1.54% to +2.24% | +1.82% | +0.25% | +0.00% | -0.16% |
| 45 | 14 | base-p36880 | base-p27312 | 75420 | 77128 | +2.00% | +1.11% to +4.88% | +3.81% | -0.08% | +0.00% | +2.32% |
| 48 | 6 | base-p21008 | base-p2192 | 76248 | 78827 | +4.64% | +0.98% to +5.87% | +6.31% | +1.70% | +0.00% | -0.58% |
| 49 | 29 | base-p16960 | base-p6256 | 77425 | 74545 | -3.71% | -5.60% to -2.64% | -5.26% | -0.79% | -0.00% | +3.43% |
| 52 | 12 | base-p15536 | base-p11808 | 75186 | 77127 | +2.69% | +1.39% to +4.41% | +4.35% | -0.21% | +0.00% | +0.83% |
| 53 | 21 | base-p1088 | base-p22096 | 75899 | 76430 | +0.99% | -3.39% to +1.68% | +1.34% | -0.80% | +0.00% | -5.28% |
| 56 | 48 | base-p7088 | base-p19312 | 75641 | 74837 | -0.73% | -1.39% to -0.29% | -0.74% | -0.69% | -0.00% | -4.43% |
| 57 | 37 | base-p32832 | base-p29200 | 75175 | 74872 | -0.40% | -1.07% to +0.39% | -0.09% | -0.82% | -0.00% | +7.21% |
| 60 | 24 | base-p37296 | base-p26896 | 77184 | 75172 | -2.52% | -3.24% to -1.54% | -3.23% | -1.24% | -0.00% | -1.35% |
| 61 | 35 | base-p11488 | base-p14400 | 76934 | 75554 | -2.55% | -3.42% to +0.20% | -3.76% | -0.24% | -0.00% | +3.06% |
| 64 | 39 | base-p17376 | base-p7248 | 75741 | 78239 | +3.22% | +1.26% to +4.82% | +4.40% | +0.79% | +0.00% | +2.41% |
| 65 | 27 | base-p36576 | base-p31712 | 76134 | 77728 | +1.96% | +1.76% to +2.31% | +2.32% | +1.24% | +0.00% | +0.12% |
| 68 | 42 | base-p12560 | base-p9504 | 76235 | 75850 | -0.41% | -1.28% to +0.50% | -1.02% | +0.80% | +0.00% | +0.56% |
| 69 | 13 | base-p26176 | base-p38000 | 74364 | 75408 | +1.64% | -0.11% to +2.15% | +3.13% | -0.88% | +0.00% | -4.08% |
| 72 | 52 | base-p12976 | base-p16256 | 76505 | 76355 | -0.58% | -0.80% to +0.52% | +0.06% | -0.70% | -0.00% | +4.82% |
| 73 | 16 | base-p21424 | base-p1840 | 77680 | 76724 | -1.23% | -4.01% to +0.78% | -1.08% | -1.28% | -0.00% | -1.00% |
| 76 | 10 | base-p30992 | base-p33184 | 77501 | 77325 | +0.53% | -1.47% to +3.15% | +0.24% | +0.23% | -0.00% | -1.79% |
| 77 | 43 | base-p27360 | base-p37920 | 75678 | 77972 | +3.56% | +2.00% to +7.67% | +5.02% | +0.46% | +0.00% | -0.53% |
| 80 | 51 | base-p2272 | base-p21632 | 73991 | 78789 | +6.48% | +4.92% to +8.07% | +8.67% | +1.40% | +0.00% | +10.92% |
| 81 | 3 | base-p25824 | base-p38336 | 76084 | 76470 | +0.41% | -1.07% to +3.90% | +2.06% | -1.31% | +0.00% | -3.08% |
| 84 | 26 | base-p21776 | base-p1440 | 74161 | 77857 | +4.71% | +3.62% to +5.62% | +7.13% | +0.33% | +0.00% | -0.57% |
| 85 | 4 | base-p40624 | base-p27648 | 78861 | 75854 | -4.00% | -4.14% to -1.90% | -5.71% | +0.85% | -0.00% | +4.40% |
| 88 | 23 | base-p26592 | base-p37584 | 76692 | 75840 | -1.15% | -1.46% to +2.24% | -1.71% | -0.21% | +0.00% | -1.63% |
| 89 | 20 | base-p31408 | base-p32768 | 75915 | 77266 | +1.18% | +0.93% to +2.69% | +2.48% | -0.51% | +0.00% | -0.17% |
| 92 | 2 | base-p15120 | base-p12160 | 77667 | 75133 | -2.84% | -4.47% to -1.55% | -2.93% | -2.17% | -0.00% | -1.07% |
| 93 | 50 | base-p32528 | base-p34240 | 77589 | 75569 | -2.62% | -4.15% to +4.79% | -3.91% | +1.18% | -0.00% | -0.31% |
| 96 | 33 | base-p26944 | base-p39424 | 76211 | 78557 | +3.01% | +2.09% to +4.06% | +4.88% | -0.59% | +0.00% | +6.66% |
| 97 | 8 | base-p5552 | base-p17680 | 75157 | 77423 | +2.14% | +1.93% to +4.05% | +3.96% | -0.90% | +0.00% | -3.96% |
| 100 | 19 | base-p16608 | base-p6592 | 77734 | 76810 | -1.19% | -3.04% to +6.12% | -1.50% | -0.55% | -0.00% | +1.94% |
| 101 | 31 | base-p1504 | base-p20528 | 77910 | 78248 | +0.43% | -0.37% to +5.73% | +0.42% | +0.47% | +0.00% | -0.01% |
| 104 | 41 | base-p1856 | base-p23072 | 77932 | 75089 | -3.68% | -5.47% to -1.77% | -5.50% | -0.37% | -0.00% | -4.76% |
| 105 | 34 | base-p37648 | base-p27008 | 75054 | 76724 | +1.73% | +0.98% to +5.22% | +3.02% | -0.41% | +0.00% | +6.26% |

## change-revalidated: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -5.67% | -4.54% | -6.70% | -11.61% to -0.72% | +6.01% | +7.19% | +4.76% |
| cycles, user | -9.02% | -7.29% | -10.21% | -16.89% to -2.17% | +9.92% | +11.37% | +7.87% |
| cycles, kernel | -0.08% | +0.22% | -0.30% | -2.28% to +1.58% | +0.08% | +0.31% | -0.21% |
| instructions, user | -11.51% | -11.51% | -11.51% | -11.51% to -11.50% | +13.00% | +13.00% | +13.00% |
| L1 instruction-cache misses, user | +0.80% | +1.77% | -0.32% | -7.06% to +7.25% | -0.79% | +0.33% | -1.73% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 22 | base-p15888 | head-p15888 | 75898 | 70813 | -7.01% | -7.75% to -3.63% | -11.01% | +0.00% | -11.51% | -4.81% |
| 3 | 38 | base-p6672 | head-p6672 | 77223 | 71076 | -8.32% | -8.88% to -7.85% | -12.79% | +0.16% | -11.51% | +6.30% |
| 6 | 30 | base-p31760 | head-p31760 | 76871 | 73566 | -4.85% | -5.95% to -2.72% | -7.22% | -0.63% | -11.51% | -0.32% |
| 7 | 25 | base-p11072 | head-p11072 | 77634 | 71221 | -8.05% | -9.36% to -7.26% | -12.32% | -0.32% | -11.51% | -5.59% |
| 10 | 11 | base-p736 | head-p736 | 78063 | 73474 | -5.90% | -7.52% to -4.22% | -9.03% | -0.58% | -11.51% | -1.51% |
| 11 | 9 | base-p20288 | head-p20288 | 74105 | 73347 | -1.09% | -1.89% to +0.97% | -2.17% | +0.23% | -11.51% | -0.23% |
| 14 | 17 | base-p36160 | head-p36160 | 75860 | 71357 | -6.17% | -6.58% to -4.77% | -9.13% | -0.70% | -11.51% | +3.38% |
| 15 | 40 | base-p32176 | head-p32176 | 77218 | 71232 | -6.94% | -7.92% to -5.80% | -10.53% | +0.28% | -11.51% | +3.88% |
| 18 | 5 | base-p10304 | head-p10304 | 79382 | 70113 | -11.51% | -12.95% to -9.89% | -16.89% | -1.57% | -11.51% | +0.51% |
| 19 | 44 | base-p38064 | head-p38064 | 79095 | 69820 | -11.61% | -12.48% to -10.60% | -16.67% | -2.28% | -11.51% | +0.84% |
| 22 | 18 | base-p5904 | head-p5904 | 75606 | 70901 | -5.61% | -8.91% to -4.52% | -10.19% | +1.54% | -11.51% | -4.30% |
| 23 | 53 | base-p27712 | head-p27712 | 77706 | 73356 | -4.84% | -8.82% to -3.48% | -7.97% | +0.22% | -11.51% | +0.30% |
| 26 | 28 | base-p6320 | head-p6320 | 75967 | 72768 | -4.32% | -4.48% to -1.21% | -6.44% | +0.40% | -11.51% | +0.33% |
| 27 | 32 | base-p16304 | head-p16304 | 76911 | 71473 | -7.37% | -8.52% to -6.59% | -11.05% | -1.29% | -11.51% | -1.44% |
| 30 | 49 | base-p17728 | head-p17728 | 76961 | 70721 | -7.76% | -9.48% to -6.76% | -11.83% | -0.32% | -11.51% | +3.35% |
| 31 | 47 | base-p33248 | head-p33248 | 76839 | 70572 | -7.95% | -9.26% to -6.46% | -12.79% | +0.79% | -11.51% | -1.41% |
| 34 | 7 | base-p35808 | head-p35808 | 75126 | 73587 | -2.32% | -3.60% to -0.69% | -4.39% | +1.58% | -11.51% | -0.04% |
| 35 | 1 | base-p320 | head-p320 | 75900 | 72712 | -4.20% | -7.27% to -1.83% | -7.06% | +0.20% | -11.51% | -5.62% |
| 38 | 46 | base-p22544 | head-p22544 | 77938 | 70439 | -9.32% | -13.28% to -4.86% | -14.73% | +0.73% | -11.51% | +0.80% |
| 39 | 15 | base-p10720 | head-p10720 | 76641 | 71441 | -6.78% | -11.21% to -4.40% | -9.96% | -1.20% | -11.51% | -4.39% |
| 42 | 36 | base-p22192 | head-p22192 | 77518 | 69908 | -10.45% | -11.44% to -8.17% | -15.38% | -1.57% | -11.51% | +5.56% |
| 43 | 45 | base-p11840 | head-p11840 | 75481 | 73128 | -3.03% | -3.80% to -2.44% | -4.97% | +0.24% | -11.51% | +2.89% |
| 46 | 14 | base-p36880 | head-p36880 | 76936 | 71971 | -6.85% | -8.07% to -3.46% | -9.92% | +0.04% | -11.51% | +3.22% |
| 47 | 6 | base-p21008 | head-p21008 | 75167 | 72619 | -3.84% | -4.81% to -2.14% | -5.99% | -0.12% | -11.51% | -3.06% |
| 50 | 29 | base-p16960 | head-p16960 | 76687 | 73668 | -4.54% | -5.88% to -3.32% | -7.29% | -0.24% | -11.51% | -0.96% |
| 51 | 12 | base-p15536 | head-p15536 | 74981 | 73481 | -2.00% | -4.29% to -1.61% | -3.98% | -0.19% | -11.51% | +4.51% |
| 54 | 21 | base-p1088 | head-p1088 | 75463 | 74742 | -0.72% | -2.60% to -0.09% | -2.29% | +1.56% | -11.50% | +1.43% |
| 55 | 48 | base-p7088 | head-p7088 | 75340 | 70287 | -6.70% | -7.82% to -5.05% | -10.94% | +0.74% | -11.51% | +1.58% |
| 58 | 37 | base-p32832 | head-p32832 | 75123 | 70057 | -7.17% | -8.70% to -6.28% | -11.33% | +0.06% | -11.51% | +3.57% |
| 59 | 24 | base-p37296 | head-p37296 | 75257 | 72527 | -4.23% | -4.87% to -0.79% | -6.11% | -0.97% | -11.51% | +1.35% |
| 62 | 35 | base-p11488 | head-p11488 | 75636 | 73055 | -3.36% | -4.78% to -2.25% | -6.35% | +1.35% | -11.51% | +5.76% |
| 63 | 39 | base-p17376 | head-p17376 | 76246 | 73398 | -3.73% | -4.18% to -2.84% | -5.60% | -0.29% | -11.51% | +1.77% |
| 66 | 27 | base-p36576 | head-p36576 | 76727 | 73597 | -4.38% | -6.31% to -0.35% | -6.66% | -0.30% | -11.51% | +2.14% |
| 67 | 42 | base-p12560 | head-p12560 | 76028 | 74936 | -2.21% | -3.53% to -1.10% | -3.82% | +1.46% | -11.51% | +5.77% |
| 70 | 13 | base-p26176 | head-p26176 | 73863 | 72359 | -2.37% | -2.63% to -0.82% | -2.85% | -1.08% | -11.51% | -0.47% |
| 71 | 52 | base-p12976 | head-p12976 | 76272 | 73101 | -4.43% | -5.24% to -2.21% | -6.78% | +0.80% | -11.51% | +7.25% |
| 74 | 16 | base-p21424 | head-p21424 | 77660 | 72220 | -7.16% | -8.63% to -6.66% | -11.37% | +0.59% | -11.51% | +3.62% |
| 75 | 10 | base-p30992 | head-p30992 | 77470 | 72264 | -6.89% | -8.44% to -5.06% | -10.87% | +1.09% | -11.51% | +4.33% |
| 78 | 43 | base-p27360 | head-p27360 | 77175 | 70222 | -8.13% | -10.38% to -6.83% | -12.80% | -0.52% | -11.51% | -1.60% |
| 79 | 51 | base-p2272 | head-p2272 | 74330 | 72074 | -3.20% | -4.05% to -2.12% | -5.18% | -0.21% | -11.51% | +5.42% |
| 82 | 3 | base-p25824 | head-p25824 | 76368 | 72542 | -5.54% | -6.40% to -3.85% | -7.85% | -1.93% | -11.51% | -1.05% |
| 83 | 26 | base-p21776 | head-p21776 | 74789 | 72101 | -2.61% | -6.10% to -2.14% | -4.83% | +0.92% | -11.51% | -1.46% |
| 86 | 4 | base-p40624 | head-p40624 | 78114 | 73132 | -6.32% | -8.59% to -5.23% | -10.21% | +0.44% | -11.51% | +1.83% |
| 87 | 23 | base-p26592 | head-p26592 | 76901 | 71274 | -7.40% | -8.31% to -5.66% | -11.26% | -0.47% | -11.51% | +1.68% |
| 90 | 20 | base-p31408 | head-p31408 | 89074 | 85181 | -2.99% | -14.10% to +10.25% | -4.52% | +0.77% | -11.51% | -3.94% |
| 91 | 2 | base-p15120 | head-p15120 | 78066 | 73640 | -5.67% | -8.16% to -1.54% | -8.73% | -0.08% | -11.51% | -1.28% |
| 94 | 50 | base-p32528 | head-p32528 | 76013 | 73176 | -3.81% | -4.46% to -1.86% | -5.99% | -0.60% | -11.51% | +6.89% |
| 95 | 33 | base-p26944 | head-p26944 | 75856 | 70864 | -6.35% | -8.00% to -4.96% | -10.61% | +1.09% | -11.51% | +6.98% |
| 98 | 8 | base-p5552 | head-p5552 | 76528 | 71816 | -5.83% | -7.86% to -4.48% | -9.02% | -0.41% | -11.51% | -1.62% |
| 99 | 19 | base-p16608 | head-p16608 | 79891 | 71775 | -9.76% | -12.15% to -7.95% | -14.27% | -1.67% | -11.51% | -1.29% |
| 102 | 31 | base-p1504 | head-p1504 | 77261 | 72108 | -7.25% | -8.05% to -3.92% | -10.32% | -0.41% | -11.51% | -2.25% |
| 103 | 41 | base-p1856 | head-p1856 | 77106 | 73033 | -5.34% | -9.09% to +0.43% | -7.74% | -0.93% | -11.51% | -7.06% |
| 106 | 34 | base-p37648 | head-p37648 | 75157 | 71894 | -4.22% | -5.36% to -3.60% | -7.40% | +0.87% | -11.51% | +4.15% |

## Code aligned beyond 16 bytes

`base`: 4427 input sections in `.text` (by alignment: 1: 167, 4: 103, 8: 48, 16: 4109), 0 aligned beyond 16 bytes.

`head`: 4436 input sections in `.text` (by alignment: 1: 167, 4: 103, 8: 48, 16: 4118), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

