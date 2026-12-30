# page-repeat-revalidated: `revalidated` across placements, the gated run

Run sealed-v2-15a954cf-e11b-4cc2-946e-142fd8055044, plan sha256 ef2fc4027b1310940bb13f0460130bdddb7e159d246fbd3279bc60cb99fe0631, inputs sha256 d4a489b4135d78b2fb62ac64acdadf07f006890ba441431a15a72b8904ddb34f (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base fed3278badde2d937edcc40121db2b298ed7909e, head 26bd4f91ebcf23887c4bba68662fea9559fa7737; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123003. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 3e52840ad3b40294646c2d58d6e1f0950930382eb9f13030a663d7049bbcbfad, and link-orders.txt).

The workload as the plan declares it: GET /same with a browser's headers and If-None-Match: *, answered 304: tagged, and compressed on neither side. The stages carry one more flag on the head (kind 3). Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no Brotli.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 2949a36e8a07e54c618d031389c1d3fa4658a21386cc402307afd3e774c20246).

Replay checked the original two-start mask proof at every reply position.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-revalidated, as recorded | 53 of 53 | +0.32% | +1.49% | -0.33% | |
| aa-revalidated, labels swapped | | -0.31% | +0.33% | -1.47% | A/A: **resolved** |
| change-revalidated | 53 of 53 | -0.75% | +0.26% | -1.20% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -7.88% to +5.10% (standard deviation 2.60%); the change's: -4.19% to +4.84%.

- The margin, `revalidated`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.224, p 0.065; Spearman's correlation with run order rho 0.088, p 0.531; zero inside -0.33% to +1.49%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 2.60%; Shapiro-Wilk p 0.217, Anderson-Darling p 0.342; models kept: normal and smoothed
- +2% of total cycles is +3.01% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 45 of 53 (resolution: 45; margin: 45) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 45 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 41 | yes | no |
| Change: margin | 33rd value `< 0.02` | 36 | yes | no |

## aa-revalidated: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.32% | +1.49% | -0.33% | -7.88% to +5.10% | -0.31% | +0.33% | -1.47% |
| cycles, user | +0.41% | +1.84% | -0.17% | -11.18% to +6.10% | -0.40% | +0.17% | -1.81% |
| cycles, kernel | -0.05% | +0.24% | -0.35% | -1.97% to +3.19% | +0.05% | +0.36% | -0.24% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +1.02% | +1.90% | +0.37% | -7.65% to +7.88% | -1.01% | -0.36% | -1.86% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 49 | base-p17728 | base-p5696 | 67808 | 66176 | -2.38% | -4.59% to -1.20% | -3.30% | -0.90% | -0.00% | -0.94% |
| 4 | 2 | base-p15120 | base-p12160 | 67044 | 65768 | -0.89% | -2.77% to -0.02% | -1.64% | +0.75% | -0.00% | -3.13% |
| 5 | 23 | base-p26592 | base-p37584 | 65945 | 66197 | +0.32% | -0.88% to +1.76% | +0.41% | +0.13% | +0.00% | -0.20% |
| 8 | 24 | base-p37296 | base-p26896 | 67510 | 69830 | +3.55% | +2.54% to +4.61% | +5.05% | +0.59% | +0.00% | -2.42% |
| 9 | 7 | base-p35808 | base-p32464 | 66908 | 68051 | +2.02% | +0.66% to +2.66% | +1.85% | +2.29% | +0.00% | +2.62% |
| 12 | 40 | base-p32176 | base-p35664 | 65653 | 67597 | +2.74% | +0.98% to +5.04% | +3.70% | +1.15% | +0.00% | +3.52% |
| 13 | 47 | base-p33248 | base-p31856 | 68277 | 67921 | -0.62% | -1.02% to -0.52% | -0.79% | -0.29% | +0.00% | +3.62% |
| 16 | 22 | base-p15888 | base-p11408 | 66859 | 66198 | -0.99% | -1.46% to -0.41% | -1.68% | +0.43% | -0.00% | -6.58% |
| 17 | 13 | base-p26176 | base-p38000 | 66339 | 67195 | +1.49% | +0.43% to +1.96% | +3.46% | -1.97% | +0.00% | -4.38% |
| 20 | 10 | base-p30992 | base-p33184 | 68369 | 67727 | -0.85% | -3.01% to +0.26% | -0.92% | -0.70% | +0.00% | +2.34% |
| 21 | 35 | base-p11488 | base-p14400 | 69938 | 64363 | -7.88% | -9.04% to -7.00% | -11.18% | -1.21% | -0.00% | -2.90% |
| 24 | 41 | base-p1856 | base-p23072 | 69077 | 66491 | -3.64% | -4.47% to -2.23% | -5.12% | -0.13% | -0.00% | -1.32% |
| 25 | 53 | base-p27712 | base-p40592 | 66074 | 67707 | +2.47% | +1.65% to +2.95% | +3.34% | +0.72% | +0.00% | -0.20% |
| 28 | 30 | base-p31760 | base-p36528 | 66731 | 67901 | +1.79% | +1.57% to +2.48% | +2.72% | +0.42% | +0.00% | -5.68% |
| 29 | 3 | base-p25824 | base-p38336 | 66403 | 66798 | +0.78% | -0.38% to +3.15% | +0.72% | +0.89% | +0.00% | +1.02% |
| 32 | 9 | base-p20288 | base-p7008 | 65694 | 67198 | +2.68% | +1.24% to +2.82% | +4.70% | -1.47% | +0.00% | +1.89% |
| 33 | 27 | base-p36576 | base-p31712 | 68685 | 65384 | -5.07% | -5.40% to -4.13% | -7.11% | -0.72% | -0.00% | +0.37% |
| 36 | 44 | base-p38064 | base-p25440 | 66772 | 66944 | +0.00% | -1.40% to +1.69% | +0.20% | -0.38% | +0.00% | -7.65% |
| 37 | 42 | base-p12560 | base-p9504 | 65605 | 66731 | +1.72% | +0.21% to +3.50% | +2.87% | -0.45% | +0.00% | +3.21% |
| 40 | 50 | base-p32528 | base-p34240 | 68824 | 67628 | -2.00% | -3.91% to -0.58% | -2.25% | -1.51% | -0.00% | -4.40% |
| 41 | 48 | base-p7088 | base-p19312 | 67557 | 67086 | -1.11% | -1.33% to +1.10% | -1.76% | -0.05% | -0.00% | -2.26% |
| 44 | 4 | base-p40624 | base-p27648 | 65890 | 68795 | +4.16% | +2.91% to +7.96% | +5.90% | +1.06% | +0.00% | -0.23% |
| 45 | 32 | base-p16304 | base-p12080 | 64447 | 66374 | +2.13% | +1.24% to +4.50% | +3.03% | +1.61% | +0.00% | +3.42% |
| 48 | 51 | base-p2272 | base-p21632 | 67311 | 66234 | -1.81% | -4.06% to -0.57% | -2.77% | +0.12% | -0.00% | -0.59% |
| 49 | 46 | base-p22544 | base-p3376 | 66913 | 65007 | -2.79% | -3.76% to -2.02% | -3.83% | -0.76% | -0.00% | +2.87% |
| 52 | 18 | base-p5904 | base-p17280 | 68836 | 68010 | -1.20% | -5.41% to -0.27% | -1.54% | -0.51% | -0.00% | -2.56% |
| 53 | 21 | base-p1088 | base-p22096 | 68286 | 69106 | +1.55% | -2.58% to +9.11% | +0.97% | +2.72% | +0.00% | +5.20% |
| 56 | 8 | base-p5552 | base-p17680 | 66972 | 68753 | +2.41% | +1.92% to +3.96% | +2.88% | +1.75% | +0.00% | -3.63% |
| 57 | 14 | base-p36880 | base-p27312 | 68352 | 68440 | +0.17% | -7.76% to +1.80% | +0.99% | -1.74% | -0.00% | -1.22% |
| 60 | 28 | base-p6320 | base-p16928 | 65864 | 67908 | +2.39% | +1.77% to +5.03% | +3.67% | -0.04% | +0.00% | +4.15% |
| 61 | 29 | base-p16960 | base-p6256 | 66988 | 67136 | +0.37% | -1.32% to +1.78% | +0.27% | -0.20% | -0.00% | +0.57% |
| 64 | 15 | base-p10720 | base-p12528 | 67968 | 68271 | -0.25% | -0.95% to +0.82% | -0.29% | +0.50% | +0.00% | +3.67% |
| 65 | 31 | base-p1504 | base-p20528 | 68326 | 68363 | +0.15% | -0.84% to +1.09% | +0.15% | -0.35% | +0.00% | +0.58% |
| 68 | 20 | base-p31408 | base-p32768 | 66147 | 66783 | +0.86% | -0.26% to +2.85% | +1.84% | -0.95% | -0.00% | +2.53% |
| 69 | 43 | base-p27360 | base-p37920 | 68773 | 65557 | -4.59% | -6.92% to -3.65% | -6.34% | -0.60% | -0.00% | -5.30% |
| 72 | 16 | base-p21424 | base-p1840 | 69002 | 65973 | -4.32% | -4.89% to -1.43% | -5.48% | -1.40% | -0.00% | +1.60% |
| 73 | 6 | base-p21008 | base-p2192 | 68640 | 68288 | -0.70% | -1.26% to -0.13% | -1.06% | -0.09% | -0.00% | +7.17% |
| 76 | 1 | base-p320 | base-p22848 | 67820 | 68348 | +0.49% | -0.76% to +3.68% | +0.72% | +0.42% | +0.00% | +0.52% |
| 77 | 12 | base-p15536 | base-p11808 | 65629 | 67298 | +2.19% | +0.04% to +4.33% | +3.18% | +0.24% | +0.00% | +1.99% |
| 80 | 25 | base-p11072 | base-p16224 | 66951 | 66990 | +0.17% | -0.39% to +0.38% | -0.10% | +0.71% | -0.00% | +1.90% |
| 81 | 38 | base-p6672 | base-p16656 | 66253 | 68664 | +3.98% | +3.47% to +4.50% | +5.51% | +0.56% | +0.00% | +7.88% |
| 84 | 19 | base-p16608 | base-p6592 | 67844 | 66776 | -1.50% | -1.58% to +0.69% | -1.99% | +0.35% | -0.00% | +0.60% |
| 85 | 36 | base-p22192 | base-p832 | 65040 | 66362 | +2.20% | +1.95% to +2.70% | +3.13% | +1.08% | +0.00% | +0.40% |
| 88 | 37 | base-p32832 | base-p29200 | 66249 | 67328 | +1.53% | -1.14% to +2.58% | +2.54% | -0.37% | +0.00% | -0.66% |
| 89 | 33 | base-p26944 | base-p39424 | 66996 | 68461 | +1.77% | +0.88% to +3.45% | +3.27% | -0.76% | +0.00% | +3.78% |
| 92 | 45 | base-p11840 | base-p12848 | 66924 | 66439 | -0.40% | -3.12% to +1.33% | +0.23% | -1.60% | -0.00% | +3.16% |
| 93 | 26 | base-p21776 | base-p1440 | 67525 | 69679 | +3.37% | +1.93% to +11.32% | +5.18% | -0.04% | +0.00% | +1.47% |
| 96 | 52 | base-p12976 | base-p16256 | 65689 | 66478 | +0.77% | -1.07% to +2.68% | +1.29% | +0.02% | +0.00% | +2.30% |
| 97 | 39 | base-p17376 | base-p7248 | 65208 | 68266 | +5.10% | +1.90% to +7.21% | +6.10% | +3.19% | +0.00% | +1.76% |
| 100 | 17 | base-p36160 | base-p32064 | 67194 | 69536 | +3.49% | +3.36% to +3.89% | +4.97% | +0.50% | +0.00% | +1.22% |
| 101 | 11 | base-p736 | base-p22496 | 68358 | 66273 | -3.38% | -4.33% to -1.87% | -4.21% | -1.71% | -0.00% | +3.30% |
| 104 | 34 | base-p37648 | base-p27008 | 67800 | 66334 | -2.40% | -2.60% to +0.96% | -2.88% | -1.29% | -0.00% | +6.95% |
| 105 | 5 | base-p10304 | base-p12880 | 67116 | 66924 | -0.33% | -1.11% to +1.50% | -0.17% | -0.18% | -0.00% | +3.47% |

## change-revalidated: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.75% | +0.26% | -1.20% | -4.19% to +4.84% | +0.75% | +1.21% | -0.26% |
| cycles, user | -1.04% | -0.11% | -2.10% | -6.25% to +7.31% | +1.05% | +2.15% | +0.11% |
| cycles, kernel | +0.06% | +0.21% | -0.15% | -2.20% to +1.99% | -0.06% | +0.15% | -0.21% |
| instructions, user | +0.11% | +0.11% | +0.11% | +0.10% to +0.11% | -0.11% | -0.11% | -0.11% |
| L1 instruction-cache misses, user | +1.10% | +1.70% | +0.14% | -10.33% to +7.11% | -1.06% | -0.10% | -1.67% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 49 | base-p17728 | head-p17728 | 67602 | 67001 | -0.74% | -2.91% to +0.62% | -0.89% | -0.43% | +0.11% | -1.36% |
| 3 | 2 | base-p15120 | head-p15120 | 67639 | 66892 | -0.70% | -2.21% to +1.71% | -0.93% | +0.06% | +0.11% | +0.04% |
| 6 | 23 | base-p26592 | head-p26592 | 66119 | 64440 | -2.00% | -3.13% to -0.44% | -2.86% | -0.33% | +0.11% | -2.31% |
| 7 | 24 | base-p37296 | head-p37296 | 66911 | 67031 | +0.21% | -0.95% to +0.80% | -0.45% | +1.43% | +0.11% | +1.96% |
| 10 | 7 | base-p35808 | head-p35808 | 66947 | 64263 | -4.08% | -4.84% to -3.08% | -5.36% | -1.44% | +0.11% | +0.97% |
| 11 | 40 | base-p32176 | head-p32176 | 65167 | 67546 | +3.76% | +0.55% to +5.38% | +5.22% | +0.75% | +0.11% | +2.73% |
| 14 | 47 | base-p33248 | head-p33248 | 68583 | 67363 | -1.93% | -2.23% to +5.43% | -2.32% | -0.32% | +0.11% | +1.17% |
| 15 | 22 | base-p15888 | head-p15888 | 67331 | 68434 | +1.23% | -1.74% to +3.48% | +2.45% | -1.07% | +0.11% | -10.33% |
| 18 | 13 | base-p26176 | head-p26176 | 65715 | 65790 | +0.29% | -1.07% to +0.67% | +0.41% | +0.81% | +0.11% | +0.14% |
| 19 | 10 | base-p30992 | head-p30992 | 67952 | 65607 | -3.99% | -4.73% to -2.28% | -5.85% | +0.21% | +0.11% | +1.71% |
| 22 | 35 | base-p11488 | head-p11488 | 68977 | 68035 | -1.84% | -2.20% to -1.03% | -3.44% | +1.99% | +0.11% | -3.23% |
| 23 | 41 | base-p1856 | head-p1856 | 68467 | 68300 | -1.16% | -2.97% to +2.08% | -2.07% | +0.38% | +0.11% | -1.70% |
| 26 | 53 | base-p27712 | head-p27712 | 66221 | 66128 | +0.40% | -1.25% to +0.93% | +0.95% | -1.46% | +0.11% | -0.75% |
| 27 | 30 | base-p31760 | head-p31760 | 66401 | 67080 | +1.02% | -0.44% to +2.38% | +1.67% | +0.34% | +0.11% | -0.85% |
| 30 | 3 | base-p25824 | head-p25824 | 66449 | 66058 | -0.72% | -1.10% to +0.28% | -1.04% | -0.22% | +0.11% | +1.70% |
| 31 | 9 | base-p20288 | head-p20288 | 65588 | 67026 | +3.05% | +2.00% to +3.94% | +5.02% | -0.74% | +0.11% | +1.51% |
| 34 | 27 | base-p36576 | head-p36576 | 69220 | 66911 | -2.65% | -4.18% to -1.51% | -3.84% | -1.00% | +0.11% | -1.76% |
| 35 | 44 | base-p38064 | head-p38064 | 66437 | 65611 | -0.75% | -2.84% to -0.18% | -1.44% | +0.32% | +0.11% | -4.65% |
| 38 | 42 | base-p12560 | head-p12560 | 64898 | 65163 | +0.41% | -1.10% to +2.27% | +0.14% | +0.92% | +0.11% | +1.13% |
| 39 | 50 | base-p32528 | head-p32528 | 68601 | 67765 | -1.02% | -2.01% to -0.64% | -1.57% | +0.11% | +0.11% | -2.29% |
| 42 | 48 | base-p7088 | head-p7088 | 68396 | 67064 | -2.02% | -6.55% to -0.36% | -2.89% | +1.19% | +0.11% | +0.52% |
| 43 | 4 | base-p40624 | head-p40624 | 67531 | 66185 | -2.10% | -3.46% to +0.45% | -2.15% | -1.99% | +0.11% | +0.58% |
| 46 | 32 | base-p16304 | head-p16304 | 65029 | 68398 | +4.82% | +2.71% to +7.21% | +7.22% | +0.28% | +0.11% | +0.21% |
| 47 | 51 | base-p2272 | head-p2272 | 67586 | 65431 | -3.33% | -4.73% to -2.16% | -5.08% | +0.17% | +0.11% | -1.84% |
| 50 | 46 | base-p22544 | head-p22544 | 66736 | 67900 | +1.37% | +0.70% to +2.69% | +2.39% | -0.17% | +0.11% | -0.28% |
| 51 | 18 | base-p5904 | head-p5904 | 67973 | 68365 | +0.26% | -0.94% to +1.46% | -0.30% | +1.40% | +0.11% | +3.77% |
| 54 | 21 | base-p1088 | head-p1088 | 68045 | 66535 | -2.97% | -4.34% to +0.75% | -4.93% | +1.04% | +0.11% | -3.15% |
| 55 | 8 | base-p5552 | head-p5552 | 67622 | 66688 | -2.29% | -3.89% to -0.39% | -2.41% | -1.71% | +0.11% | +1.78% |
| 58 | 14 | base-p36880 | head-p36880 | 67922 | 68967 | +1.82% | -0.14% to +2.29% | +2.79% | -0.46% | +0.11% | +0.39% |
| 59 | 28 | base-p6320 | head-p6320 | 65811 | 67053 | +1.81% | +1.39% to +2.45% | +3.56% | -1.32% | +0.11% | -0.16% |
| 62 | 29 | base-p16960 | head-p16960 | 66761 | 67942 | +1.57% | +0.12% to +2.17% | +2.93% | -1.37% | +0.11% | +3.72% |
| 63 | 15 | base-p10720 | head-p10720 | 68022 | 66791 | -1.10% | -2.34% to -0.61% | -2.10% | +0.09% | +0.11% | +1.70% |
| 66 | 31 | base-p1504 | head-p1504 | 69061 | 66344 | -3.93% | -4.74% to -2.51% | -5.02% | -2.20% | +0.11% | +1.79% |
| 67 | 20 | base-p31408 | head-p31408 | 66034 | 65978 | -0.09% | -0.95% to +1.15% | -0.11% | -0.03% | +0.11% | +3.01% |
| 70 | 43 | base-p27360 | head-p27360 | 68715 | 67282 | -2.00% | -4.57% to -0.48% | -3.11% | +0.27% | +0.11% | -4.49% |
| 71 | 16 | base-p21424 | head-p21424 | 68991 | 66200 | -4.05% | -6.11% to -2.96% | -5.40% | -1.30% | +0.11% | -5.77% |
| 74 | 6 | base-p21008 | head-p21008 | 68392 | 65798 | -3.77% | -4.95% to -1.36% | -5.88% | +0.56% | +0.11% | +3.54% |
| 75 | 1 | base-p320 | head-p320 | 68648 | 65913 | -4.19% | -5.27% to -3.15% | -6.25% | -0.14% | +0.10% | -1.87% |
| 78 | 12 | base-p15536 | head-p15536 | 65757 | 66768 | +1.04% | +0.62% to +2.65% | +0.73% | +1.65% | +0.11% | +2.30% |
| 79 | 25 | base-p11072 | head-p11072 | 66850 | 66130 | -1.28% | -3.57% to +0.01% | -2.28% | +0.71% | +0.11% | +4.93% |
| 82 | 38 | base-p6672 | head-p6672 | 66904 | 65279 | -2.43% | -3.67% to +2.56% | -2.63% | -1.93% | +0.11% | +1.10% |
| 83 | 19 | base-p16608 | head-p16608 | 68241 | 68849 | +0.80% | -0.26% to +2.91% | +1.30% | +0.12% | +0.11% | +2.65% |
| 86 | 36 | base-p22192 | head-p22192 | 64381 | 66900 | +3.83% | +2.42% to +4.54% | +5.17% | +1.28% | +0.11% | +6.68% |
| 87 | 37 | base-p32832 | head-p32832 | 66325 | 65878 | -1.20% | -2.23% to -0.13% | -1.47% | -0.12% | +0.11% | +1.74% |
| 90 | 33 | base-p26944 | head-p26944 | 66763 | 68310 | +1.63% | +0.72% to +6.57% | +2.53% | -0.14% | +0.11% | +3.06% |
| 91 | 45 | base-p11840 | head-p11840 | 66631 | 69685 | +4.84% | +3.29% to +5.81% | +6.81% | +0.35% | +0.11% | +2.69% |
| 94 | 26 | base-p21776 | head-p21776 | 67580 | 66237 | -2.13% | -3.32% to +1.23% | -2.73% | -0.82% | +0.11% | -1.76% |
| 95 | 52 | base-p12976 | head-p12976 | 66485 | 67398 | +1.30% | -0.78% to +2.75% | +1.09% | +1.71% | +0.11% | +5.59% |
| 98 | 39 | base-p17376 | head-p17376 | 65033 | 68037 | +4.50% | +4.33% to +5.99% | +7.31% | +0.05% | +0.11% | +1.16% |
| 99 | 17 | base-p36160 | head-p36160 | 66952 | 66528 | -0.98% | -2.05% to +0.48% | -0.95% | -1.04% | +0.11% | -1.06% |
| 102 | 11 | base-p736 | head-p736 | 68532 | 68822 | +0.32% | -0.01% to +0.88% | +0.56% | -0.15% | +0.11% | +7.09% |
| 103 | 34 | base-p37648 | head-p37648 | 67403 | 66800 | -0.90% | -1.92% to -0.49% | -2.10% | +0.86% | +0.11% | +6.80% |
| 106 | 5 | base-p10304 | head-p10304 | 66986 | 65827 | -1.44% | -4.75% to +0.47% | -2.23% | +0.10% | +0.11% | +7.11% |

## Code aligned beyond 16 bytes

`base`: 4458 input sections in `.text` (by alignment: 1: 168, 4: 103, 8: 48, 16: 4139), 0 aligned beyond 16 bytes.

`head`: 4465 input sections in `.text` (by alignment: 1: 168, 4: 103, 8: 48, 16: 4146), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

