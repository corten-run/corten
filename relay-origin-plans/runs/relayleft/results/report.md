# relay-origin-relayleft: `relayleft` across placements, the gated run

Run sealed-v2-6fbc0e2e-7d66-4d25-8a00-9d35fb649877, plan sha256 838852517f2ae08095b52336126defdb21b35c242c03e9d17ce98de012464caf, inputs sha256 66f4d624f2aa26fd438479199cc53c8485d2a80aa268f4097e3a7e539cf5f265 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 2a9456606434b6f8f8b880580bef78e53a79e76d, head 7be9cb311234ebb33d1763fd92fde144676cb187; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122731. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 2ae57f774774b1a392ee24b7bbb0744394a774dca2a03af4ecb76270e4f2ad5d, and link-orders.txt).

The workload as the plan declares it: GET /left/account/orders with a cookie, to a relay of every path under /left. Head: any = leave, unchecked_origin, the changed code itself: the path read as the server behind may read it, the headers that name another path or method taken off, sixteen methods, the relay's stages inside its endpoint. Base: the same route and handler without the word, which it does not have. The answers are alike. Its count is over the budget, +5.5% (kind 6). Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-relayleft, as recorded | 53 of 53 | +0.44% | +1.01% | +0.08% | |
| aa-relayleft, labels swapped | | -0.44% | -0.07% | -1.00% | A/A: **resolved** |
| change-relayleft | 53 of 53 | +3.61% | +4.39% | +3.04% | **misses +2%** |

The A/A's lowest and highest placement median as recorded: -4.31% to +9.09% (standard deviation 2.33%); the change's: -1.10% to +8.19%.

- The margin, `relayleft`: **miss** (misses +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.281, p 0.020; Spearman's correlation with run order rho -1.5e-2, p 0.918; zero inside +0.08% to +1.01%, the 21st to the 33rd sorted median: no)
  - placement medians: standard deviation 2.33%; Shapiro-Wilk p 0.001, Anderson-Darling p 0.012; models kept: smoothed
- +2% of total cycles is +5.59% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 39 of 53 (resolution: 39; margin: 39) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 39 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 37 | yes | no |
| Change: margin | 33rd value `< 0.02` | 26 | no | no |

## aa-relayleft: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.44% | +1.01% | +0.08% | -4.31% to +9.09% | -0.44% | -0.07% | -1.00% |
| cycles, user | +0.77% | +1.98% | -0.25% | -7.93% to +16.76% | -0.77% | +0.25% | -1.92% |
| cycles, kernel | +0.31% | +0.43% | -0.02% | -1.61% to +3.83% | -0.31% | +0.02% | -0.43% |
| instructions, user | +0.00% | +0.02% | -0.00% | -0.51% to +0.77% | -0.00% | +0.00% | -0.02% |
| L1 instruction-cache misses, user | +0.38% | +1.99% | -0.92% | -7.63% to +8.14% | -0.37% | +0.94% | -1.95% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 24 | base-p37296 | base-p26896 | 41009 | 41396 | +2.19% | -0.64% to +2.55% | +4.10% | -0.36% | +0.25% | -5.46% |
| 4 | 45 | base-p11840 | base-p12848 | 39593 | 40217 | +1.41% | +0.02% to +2.42% | +2.27% | +0.39% | +0.25% | +3.25% |
| 5 | 21 | base-p1088 | base-p22096 | 39273 | 39976 | +1.96% | +0.71% to +2.39% | +4.46% | +0.86% | -0.50% | +4.99% |
| 8 | 28 | base-p6320 | base-p16928 | 40968 | 41995 | +1.63% | -4.33% to +4.86% | +3.08% | +1.03% | +0.24% | +3.84% |
| 9 | 26 | base-p21776 | base-p1440 | 40393 | 40381 | -0.56% | -1.89% to +2.57% | -0.13% | -0.39% | -0.00% | -2.25% |
| 12 | 43 | base-p27360 | base-p37920 | 40145 | 41157 | +1.96% | -1.84% to +5.27% | +4.42% | +0.43% | +0.01% | -0.75% |
| 13 | 32 | base-p16304 | base-p12080 | 40193 | 38716 | -3.70% | -4.05% to -2.02% | -6.59% | -1.60% | -0.01% | -2.78% |
| 16 | 52 | base-p12976 | base-p16256 | 38785 | 39418 | +1.04% | -0.43% to +1.76% | +0.77% | +1.33% | -0.25% | -3.51% |
| 17 | 40 | base-p32176 | base-p35664 | 40767 | 39495 | -2.53% | -3.98% to -0.57% | -5.14% | -0.57% | -0.51% | -0.94% |
| 20 | 19 | base-p16608 | base-p6592 | 40986 | 40866 | -0.29% | -2.67% to +2.19% | -2.16% | +0.30% | +0.51% | -2.41% |
| 21 | 14 | base-p36880 | base-p27312 | 40741 | 39960 | -1.17% | -5.03% to -0.10% | -3.05% | -0.06% | -0.25% | +0.38% |
| 24 | 5 | base-p10304 | base-p12880 | 40136 | 40050 | -0.23% | -1.70% to +2.87% | +0.23% | -0.48% | -0.25% | +2.11% |
| 25 | 9 | base-p20288 | base-p7008 | 40053 | 40298 | +0.62% | -5.97% to +6.23% | +0.24% | +0.83% | -0.01% | -5.53% |
| 28 | 4 | base-p40624 | base-p27648 | 41224 | 40683 | -1.52% | -3.86% to +2.98% | -4.14% | -0.02% | -0.26% | -3.87% |
| 29 | 27 | base-p36576 | base-p31712 | 40342 | 40653 | +1.57% | -1.05% to +3.27% | +3.21% | +0.90% | +0.24% | -0.82% |
| 32 | 38 | base-p6672 | base-p16656 | 40728 | 40870 | +0.41% | -1.16% to +5.05% | +0.86% | +0.34% | -0.25% | +7.27% |
| 33 | 33 | base-p26944 | base-p39424 | 41007 | 40003 | -2.44% | -5.56% to +4.72% | -4.65% | -0.54% | +0.25% | -3.01% |
| 36 | 31 | base-p1504 | base-p20528 | 40429 | 40459 | +0.08% | -2.88% to +2.12% | +1.09% | -0.02% | +0.25% | +5.39% |
| 37 | 34 | base-p37648 | base-p27008 | 40526 | 41167 | +1.58% | +0.21% to +4.24% | +2.97% | +0.80% | -0.25% | +0.95% |
| 40 | 12 | base-p15536 | base-p11808 | 40931 | 41511 | +1.42% | -2.07% to +8.95% | +3.10% | +0.43% | +0.00% | +6.37% |
| 41 | 3 | base-p25824 | base-p38336 | 39549 | 40061 | +1.35% | -0.40% to +2.99% | +1.15% | +1.49% | -0.25% | -0.35% |
| 44 | 6 | base-p21008 | base-p2192 | 40204 | 40127 | +0.53% | -2.83% to +3.30% | +0.19% | +0.73% | +0.00% | -0.36% |
| 45 | 2 | base-p15120 | base-p12160 | 40124 | 39697 | -0.89% | -2.33% to +1.61% | -1.55% | -0.76% | +0.51% | -0.60% |
| 48 | 44 | base-p38064 | base-p25440 | 40565 | 40581 | +0.04% | -1.30% to +0.34% | -0.71% | +0.31% | -0.50% | -7.63% |
| 49 | 17 | base-p36160 | base-p32064 | 39670 | 39904 | +1.01% | -3.16% to +2.02% | -0.82% | +1.30% | -0.25% | -3.90% |
| 52 | 22 | base-p15888 | base-p11408 | 41302 | 40563 | -2.70% | -4.38% to +1.50% | -4.03% | -1.61% | +0.50% | -4.16% |
| 53 | 51 | base-p2272 | base-p21632 | 41007 | 40947 | -1.58% | -16.75% to +1.42% | -2.09% | -1.31% | +0.01% | +0.47% |
| 56 | 16 | base-p21424 | base-p1840 | 40497 | 41592 | +2.38% | -0.11% to +3.04% | +3.28% | +2.16% | -0.25% | +1.24% |
| 57 | 37 | base-p32832 | base-p29200 | 40124 | 40621 | +1.71% | -2.29% to +3.39% | +4.19% | +0.35% | +0.26% | +2.17% |
| 60 | 8 | base-p5552 | base-p17680 | 40267 | 39797 | -1.68% | -2.04% to -0.53% | -3.71% | -0.73% | -0.25% | -6.23% |
| 61 | 18 | base-p5904 | base-p17280 | 40543 | 40937 | +0.44% | -1.64% to +1.72% | +2.63% | -0.79% | +0.51% | +4.52% |
| 64 | 10 | base-p30992 | base-p33184 | 40254 | 40646 | +0.36% | -2.98% to +4.08% | -0.77% | +1.01% | -0.25% | -1.65% |
| 65 | 48 | base-p7088 | base-p19312 | 40658 | 40131 | -1.77% | -3.46% to +1.45% | -3.82% | -0.22% | +0.77% | -5.49% |
| 68 | 53 | base-p27712 | base-p40592 | 40027 | 42830 | +7.53% | +3.71% to +8.27% | +11.51% | +3.83% | +0.25% | +0.80% |
| 69 | 20 | base-p31408 | base-p32768 | 39798 | 43635 | +9.09% | +5.79% to +10.68% | +16.76% | +3.34% | -0.00% | +5.05% |
| 72 | 36 | base-p22192 | base-p832 | 41309 | 42385 | +3.68% | -3.18% to +6.44% | +7.45% | +0.96% | +0.26% | +4.91% |
| 73 | 11 | base-p736 | base-p22496 | 40858 | 41167 | +0.75% | -1.84% to +1.34% | -0.25% | +0.84% | -0.00% | -1.52% |
| 76 | 46 | base-p22544 | base-p3376 | 39803 | 40788 | +2.41% | -0.05% to +3.62% | +5.12% | -0.01% | -0.51% | +5.13% |
| 77 | 23 | base-p26592 | base-p37584 | 40813 | 40484 | -2.63% | -7.25% to +5.35% | -6.79% | -0.57% | +0.00% | +3.76% |
| 80 | 30 | base-p31760 | base-p36528 | 39773 | 40541 | +1.29% | -1.46% to +2.34% | +2.76% | +0.23% | +0.52% | +6.18% |
| 81 | 42 | base-p12560 | base-p9504 | 39722 | 39755 | +0.11% | -2.12% to +1.97% | -0.12% | -0.25% | +0.51% | +8.14% |
| 84 | 39 | base-p17376 | base-p7248 | 40938 | 40540 | +0.02% | -6.69% to +1.78% | -0.69% | +0.36% | +0.00% | -1.89% |
| 85 | 25 | base-p11072 | base-p16224 | 40088 | 41360 | +3.17% | -0.59% to +7.93% | +4.18% | +2.60% | +0.52% | +2.34% |
| 88 | 49 | base-p17728 | base-p5696 | 39974 | 40088 | +0.28% | -4.27% to +2.43% | +1.98% | -0.64% | +0.01% | +5.74% |
| 89 | 29 | base-p16960 | base-p6256 | 39594 | 40734 | +1.01% | -0.45% to +5.62% | +2.38% | +0.27% | -0.25% | +1.72% |
| 92 | 50 | base-p32528 | base-p34240 | 41375 | 41288 | -1.54% | -2.25% to +1.84% | -4.51% | +0.48% | +0.25% | -2.29% |
| 93 | 13 | base-p26176 | base-p38000 | 41816 | 40750 | -4.31% | -5.57% to +3.00% | -7.93% | -1.60% | +0.25% | -4.15% |
| 96 | 7 | base-p35808 | base-p32464 | 40442 | 40233 | -1.25% | -4.73% to +8.45% | -2.80% | -0.28% | -0.26% | -0.92% |
| 97 | 15 | base-p10720 | base-p12528 | 39344 | 40031 | +1.22% | -0.21% to +2.26% | +1.89% | +1.50% | +0.00% | +2.40% |
| 100 | 1 | base-p320 | base-p22848 | 40034 | 41703 | +2.94% | -4.81% to +5.87% | +6.10% | +0.70% | +0.01% | +3.37% |
| 101 | 35 | base-p11488 | base-p14400 | 40567 | 40121 | +0.80% | -7.67% to +7.23% | +1.09% | +0.67% | +0.02% | -0.96% |
| 104 | 41 | base-p1856 | base-p23072 | 40762 | 40699 | +0.16% | -2.15% to +1.90% | -0.76% | +0.26% | +0.25% | +3.58% |
| 105 | 47 | base-p33248 | base-p31856 | 40151 | 40360 | -0.50% | -2.09% to +3.42% | +3.20% | -1.46% | +0.00% | +1.99% |

## change-relayleft: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +3.61% | +4.39% | +3.04% | -1.10% to +8.19% | -3.47% | -2.95% | -4.20% |
| cycles, user | +8.51% | +10.38% | +7.54% | -1.58% to +17.52% | -7.81% | -7.01% | -9.39% |
| cycles, kernel | +0.85% | +1.17% | +0.46% | -1.70% to +3.20% | -0.82% | -0.45% | -1.15% |
| instructions, user | +5.83% | +5.83% | +5.82% | +5.05% to +6.88% | -5.51% | -5.50% | -5.51% |
| L1 instruction-cache misses, user | +10.66% | +12.50% | +9.50% | +0.94% to +17.78% | -9.63% | -8.66% | -11.10% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 24 | base-p37296 | head-p37296 | 40933 | 41745 | +1.77% | -0.57% to +2.54% | +4.30% | +0.08% | +5.83% | +7.25% |
| 3 | 45 | base-p11840 | head-p11840 | 40389 | 41404 | +2.69% | -0.28% to +3.47% | +5.83% | -0.02% | +6.11% | +10.92% |
| 6 | 21 | base-p1088 | head-p1088 | 39967 | 40709 | +2.07% | -0.33% to +3.22% | +4.60% | +0.50% | +6.11% | +8.95% |
| 7 | 28 | base-p6320 | head-p6320 | 40136 | 42877 | +4.39% | +3.60% to +10.74% | +8.36% | +3.05% | +6.88% | +9.11% |
| 10 | 26 | base-p21776 | head-p21776 | 39507 | 41469 | +5.28% | +1.44% to +8.07% | +12.11% | +1.47% | +6.08% | +9.49% |
| 11 | 43 | base-p27360 | head-p27360 | 40098 | 41467 | +2.68% | +1.43% to +4.67% | +7.20% | +0.46% | +6.10% | +3.49% |
| 14 | 32 | base-p16304 | head-p16304 | 40718 | 41932 | +3.04% | +0.73% to +6.80% | +6.80% | +1.16% | +5.83% | +10.66% |
| 15 | 52 | base-p12976 | head-p12976 | 40075 | 41918 | +5.63% | +3.37% to +6.43% | +13.17% | +1.02% | +5.83% | +8.86% |
| 18 | 40 | base-p32176 | head-p32176 | 40871 | 41950 | +3.37% | -3.08% to +5.37% | +6.40% | +1.20% | +5.33% | +12.12% |
| 19 | 19 | base-p16608 | head-p16608 | 41058 | 41600 | +1.35% | -0.27% to +2.24% | +3.81% | -0.28% | +5.83% | +8.09% |
| 22 | 14 | base-p36880 | head-p36880 | 40053 | 41771 | +4.93% | +2.64% to +5.37% | +11.98% | +0.73% | +5.81% | +17.67% |
| 23 | 5 | base-p10304 | head-p10304 | 39509 | 40751 | +3.38% | -0.99% to +5.93% | +8.70% | +0.25% | +5.84% | +13.41% |
| 26 | 9 | base-p20288 | head-p20288 | 39383 | 42206 | +7.78% | +5.21% to +10.19% | +16.26% | +3.11% | +5.83% | +15.08% |
| 27 | 4 | base-p40624 | head-p40624 | 40131 | 41917 | +4.39% | +2.91% to +6.89% | +8.51% | +2.06% | +5.56% | +6.19% |
| 30 | 27 | base-p36576 | head-p36576 | 41073 | 42237 | +3.04% | -0.06% to +6.02% | +7.65% | +0.52% | +5.83% | +10.41% |
| 31 | 38 | base-p6672 | head-p6672 | 41124 | 43486 | +6.27% | +3.54% to +7.98% | +17.52% | +0.15% | +6.09% | +10.79% |
| 34 | 33 | base-p26944 | head-p26944 | 39816 | 40753 | +1.88% | -2.27% to +3.72% | +4.52% | +0.10% | +5.82% | +9.07% |
| 35 | 31 | base-p1504 | head-p1504 | 40697 | 42448 | +4.30% | +2.34% to +8.03% | +12.10% | -0.04% | +5.57% | +9.79% |
| 38 | 34 | base-p37648 | head-p37648 | 39927 | 41636 | +4.83% | +3.72% to +6.66% | +10.90% | +1.49% | +5.81% | +17.45% |
| 39 | 12 | base-p15536 | head-p15536 | 39719 | 41510 | +4.51% | -0.65% to +6.31% | +9.10% | +2.01% | +6.37% | +17.78% |
| 42 | 3 | base-p25824 | head-p25824 | 40855 | 41870 | +2.72% | +1.49% to +4.57% | +8.06% | -0.17% | +5.58% | +9.81% |
| 43 | 6 | base-p21008 | head-p21008 | 40329 | 42855 | +6.46% | -0.84% to +10.43% | +12.46% | +3.18% | +5.84% | +6.96% |
| 46 | 2 | base-p15120 | head-p15120 | 41008 | 41168 | -0.06% | -1.08% to +3.54% | +2.79% | -1.70% | +5.83% | +12.60% |
| 47 | 44 | base-p38064 | head-p38064 | 40622 | 41382 | +1.80% | +0.33% to +3.45% | +4.55% | +0.07% | +6.08% | +0.94% |
| 50 | 17 | base-p36160 | head-p36160 | 40026 | 40957 | +2.11% | +1.49% to +4.47% | +4.41% | +1.67% | +5.81% | +5.56% |
| 51 | 22 | base-p15888 | head-p15888 | 40682 | 42291 | +3.95% | +0.01% to +6.11% | +8.27% | +1.50% | +5.57% | +5.67% |
| 54 | 51 | base-p2272 | head-p2272 | 41094 | 43465 | +6.24% | +3.22% to +8.59% | +15.22% | +1.76% | +5.57% | +12.64% |
| 55 | 16 | base-p21424 | head-p21424 | 39826 | 42418 | +7.16% | +5.84% to +9.99% | +15.46% | +3.20% | +5.32% | +16.05% |
| 58 | 37 | base-p32832 | head-p32832 | 39701 | 41477 | +5.00% | +2.83% to +5.88% | +12.21% | +0.72% | +5.33% | +12.90% |
| 59 | 8 | base-p5552 | head-p5552 | 40368 | 42816 | +6.62% | +1.79% to +8.60% | +13.73% | +2.24% | +5.59% | +15.89% |
| 62 | 18 | base-p5904 | head-p5904 | 40436 | 42808 | +4.91% | +1.74% to +8.10% | +10.94% | +1.50% | +5.83% | +16.52% |
| 63 | 10 | base-p30992 | head-p30992 | 40164 | 41534 | +3.61% | -3.56% to +5.24% | +7.82% | +0.85% | +5.05% | +8.04% |
| 66 | 48 | base-p7088 | head-p7088 | 41387 | 41779 | +1.45% | +0.05% to +6.54% | +4.10% | +0.01% | +6.09% | +7.53% |
| 67 | 53 | base-p27712 | head-p27712 | 40760 | 42036 | +3.01% | +0.22% to +5.17% | +5.87% | +1.39% | +5.58% | +11.00% |
| 70 | 20 | base-p31408 | head-p31408 | 40243 | 41319 | +2.09% | +1.04% to +5.42% | +7.00% | -0.57% | +5.85% | +9.55% |
| 71 | 36 | base-p22192 | head-p22192 | 39741 | 41542 | +4.08% | +2.44% to +9.92% | +11.59% | +0.11% | +6.09% | +13.52% |
| 74 | 11 | base-p736 | head-p736 | 41031 | 43812 | +5.75% | +3.46% to +8.86% | +11.24% | +2.67% | +6.10% | +13.48% |
| 75 | 46 | base-p22544 | head-p22544 | 39859 | 41368 | +3.45% | +1.05% to +7.28% | +8.61% | +0.62% | +5.82% | +12.50% |
| 78 | 23 | base-p26592 | head-p26592 | 40361 | 41931 | +3.12% | +1.70% to +7.85% | +5.99% | +1.34% | +5.05% | +7.99% |
| 79 | 30 | base-p31760 | head-p31760 | 39473 | 41392 | +4.60% | +3.68% to +5.96% | +10.13% | +1.48% | +5.83% | +15.22% |
| 82 | 42 | base-p12560 | head-p12560 | 43866 | 42690 | -1.10% | -4.12% to +5.73% | -1.58% | -0.79% | +6.12% | +8.17% |
| 83 | 39 | base-p17376 | head-p17376 | 41170 | 41361 | +0.25% | -1.70% to +1.17% | +0.77% | -0.40% | +5.58% | +10.50% |
| 86 | 25 | base-p11072 | head-p11072 | 40250 | 41948 | +6.61% | +0.78% to +9.31% | +13.01% | +2.58% | +6.09% | +11.92% |
| 87 | 49 | base-p17728 | head-p17728 | 40656 | 41940 | +3.63% | +2.79% to +5.93% | +11.08% | +0.13% | +5.84% | +16.57% |
| 90 | 29 | base-p16960 | head-p16960 | 39209 | 41386 | +5.56% | +2.32% to +12.55% | +13.81% | +1.17% | +5.56% | +16.24% |
| 91 | 50 | base-p32528 | head-p32528 | 40891 | 40902 | +0.68% | -1.88% to +2.34% | +2.40% | -0.13% | +5.57% | +4.26% |
| 94 | 13 | base-p26176 | head-p26176 | 41119 | 42146 | +3.41% | -4.69% to +6.59% | +8.56% | +0.45% | +6.62% | +5.37% |
| 95 | 7 | base-p35808 | head-p35808 | 39865 | 41632 | +4.81% | -0.15% to +5.59% | +12.12% | +0.86% | +5.82% | +17.10% |
| 98 | 15 | base-p10720 | head-p10720 | 39715 | 41106 | +5.10% | -0.42% to +6.15% | +10.38% | +1.03% | +6.11% | +9.50% |
| 99 | 1 | base-p320 | head-p320 | 40174 | 41089 | +2.65% | +1.10% to +5.55% | +6.19% | +1.11% | +5.83% | +14.66% |
| 102 | 35 | base-p11488 | head-p11488 | 39147 | 42208 | +8.19% | +2.10% to +9.56% | +16.98% | +2.51% | +5.83% | +13.26% |
| 103 | 41 | base-p1856 | head-p1856 | 42292 | 42381 | +0.34% | -5.36% to +6.48% | +3.76% | -1.63% | +5.58% | +7.98% |
| 106 | 47 | base-p33248 | head-p33248 | 39729 | 40893 | +2.05% | +0.93% to +6.03% | +7.54% | -0.75% | +5.84% | +15.74% |

## Code aligned beyond 16 bytes

`base`: 4528 input sections in `.text` (by alignment: 1: 172, 4: 109, 8: 46, 16: 4201), 0 aligned beyond 16 bytes.

`head`: 4610 input sections in `.text` (by alignment: 1: 172, 4: 109, 8: 47, 16: 4282), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

