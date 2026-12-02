# noise-fast-b: `get` across placements, the pilot

Run 0798b90d-48b8-4fee-ae07-c332c7bb8106, plan sha256 68c5db5c0b0dfedfa576df610edc8945f77426b82a5071bb25e6e81dab9161c8, inputs sha256 17917e16b0a4fbb748926693965b9e8afa397bb0114a206a117f3c00c791a8ba (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base c9f3d7c90e9d97751eb13f56a6bc09785ce618c2; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 30 placements, R = 4 recorded pairs in each after one that is not, 1 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026113005. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 20th smallest of the 30 placement medians and the lower bound the 11th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Switch-on staged GET, short turns and fewer pairs, second block. Base against base only; no threshold reading.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 1936406e9a701cfc9b5960088db1ec62e279c5a0449b081a6aaef2a4f4693463).

## The spread

30 of 30 placements read. Placement medians: median -0.05%, standard deviation 1.96% (labels swapped 1.94%), lowest -3.15%, highest +5.93%. A pilot is read only for this spread: its bounds (+0.71% as recorded, +0.78% with the labels swapped) decide nothing.

## Sizing

- sizing from pilot-get of run 0798b90d-48b8-4fee-ae07-c332c7bb8106 (plan 68c5db5c0b0dfedfa576df610edc8945f77426b82a5071bb25e6e81dab9161c8): 30 of 30 placements read, R = 4
- eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.009, p 0.800; Spearman's correlation with run order rho 0.055, p 0.768; zero inside -0.72% to +0.71%, the 11th to the 20th sorted median: yes)
- placement medians: standard deviation 1.96%; Shapiro-Wilk p 0.232, Anderson-Darling p 0.435; models kept: normal and smoothed
- K = 82, the smallest from 5 to 254 at which every kept model's count of failing draws is at most 10000 of 200000 (seed 1983): normal 9339 (the 49th), smoothed 7425 (the 49th); at the K's before it: 79: normal 15233 (the 48th), smoothed 12376 (the 48th); 80: normal 10857 (the 48th), smoothed 8739 (the 48th); 81: normal 13128 (the 49th), smoothed 10509 (the 49th)

## pilot-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.05% | +0.71% | -0.72% | -3.15% to +5.93% | +0.05% | +0.78% | -0.69% |
| cycles, user | -0.41% | +0.83% | -1.58% | -7.75% to +10.15% | +0.42% | +1.63% | -0.81% |
| cycles, kernel | -0.11% | +0.62% | -0.54% | -2.51% to +3.89% | +0.11% | +0.55% | -0.62% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.01% to +0.01% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.30% | +1.49% | -1.33% | -4.93% to +7.36% | +0.34% | +1.35% | -1.47% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 2 | base-p15120 | base-p12160 | 37693 | 36404 | -3.09% | -11.98% to -0.43% | -7.75% | -0.81% | -0.01% | -2.80% |
| 2 | 10 | base-p30992 | base-p33184 | 37060 | 36583 | -0.37% | -2.79% to +1.24% | -1.69% | +0.16% | +0.00% | +0.56% |
| 3 | 22 | base-p15888 | base-p11408 | 36956 | 36975 | -0.22% | -1.51% to +2.07% | +0.83% | -0.54% | -0.00% | +3.78% |
| 4 | 13 | base-p26176 | base-p38000 | 36995 | 36864 | -0.72% | -15.47% to +1.83% | -1.32% | -1.28% | +0.01% | -2.51% |
| 5 | 18 | base-p5904 | base-p17280 | 36666 | 36321 | -1.02% | -4.07% to +2.10% | -3.13% | -0.04% | -0.00% | -0.15% |
| 6 | 5 | base-p10304 | base-p12880 | 36727 | 36522 | +0.97% | -1.90% to +5.86% | +4.61% | -0.65% | -0.00% | +3.85% |
| 7 | 14 | base-p36880 | base-p27312 | 37154 | 36365 | -1.91% | -2.71% to -0.83% | -2.18% | -0.91% | -0.00% | -4.28% |
| 8 | 24 | base-p37296 | base-p26896 | 36736 | 36894 | -3.15% | -5.04% to +5.43% | -4.20% | -2.22% | -0.01% | -4.93% |
| 9 | 19 | base-p16608 | base-p6592 | 37986 | 40398 | +5.93% | +1.76% to +12.97% | +10.15% | +3.89% | +0.00% | +2.42% |
| 10 | 26 | base-p21776 | base-p1440 | 36600 | 37121 | +1.44% | -1.19% to +1.57% | +2.52% | +0.74% | -0.00% | +1.28% |
| 11 | 6 | base-p21008 | base-p2192 | 36724 | 36920 | +0.36% | -1.70% to +2.09% | -1.50% | +1.23% | -0.00% | +1.37% |
| 12 | 9 | base-p20288 | base-p7008 | 37079 | 36978 | +0.98% | -2.95% to +5.27% | +0.65% | +0.71% | +0.00% | +6.53% |
| 13 | 7 | base-p35808 | base-p32464 | 36723 | 36479 | +0.71% | -4.16% to +2.15% | +2.32% | -0.26% | -0.00% | +1.49% |
| 14 | 30 | base-p31760 | base-p36528 | 36684 | 36192 | -1.37% | -1.96% to -0.72% | -2.24% | -1.08% | +0.00% | -1.63% |
| 15 | 16 | base-p21424 | base-p1840 | 36708 | 37789 | +2.94% | -5.41% to +13.59% | +4.45% | +2.24% | +0.00% | +4.73% |
| 16 | 1 | base-p320 | base-p22848 | 36069 | 36824 | +2.34% | -1.94% to +13.75% | +3.61% | +1.77% | +0.00% | +7.36% |
| 17 | 23 | base-p26592 | base-p37584 | 36101 | 36408 | +0.12% | -0.83% to +2.73% | -0.97% | +0.62% | -0.00% | -1.58% |
| 18 | 3 | base-p25824 | base-p38336 | 37263 | 36825 | -1.48% | -2.95% to +16.64% | -3.26% | -0.64% | -0.00% | -3.48% |
| 19 | 29 | base-p16960 | base-p6256 | 36132 | 36582 | +2.93% | -1.06% to +4.13% | +4.71% | +2.22% | +0.00% | +5.48% |
| 20 | 4 | base-p40624 | base-p27648 | 36886 | 36205 | -1.45% | -2.46% to -0.58% | -4.84% | +0.10% | -0.00% | -2.06% |
| 21 | 27 | base-p36576 | base-p31712 | 36414 | 36310 | -0.29% | -3.59% to +1.96% | +0.54% | -1.14% | -0.00% | -3.51% |
| 22 | 12 | base-p15536 | base-p11808 | 37839 | 37489 | +0.46% | -3.09% to +1.67% | +2.33% | -0.52% | +0.01% | -1.32% |
| 23 | 28 | base-p6320 | base-p16928 | 36140 | 36620 | +2.22% | -0.16% to +3.96% | +3.95% | +1.47% | -0.00% | +2.40% |
| 24 | 25 | base-p11072 | base-p16224 | 36350 | 37261 | +2.12% | -0.49% to +5.20% | +3.48% | +1.49% | -0.00% | +5.71% |
| 25 | 11 | base-p736 | base-p22496 | 36670 | 36905 | +0.15% | -6.57% to +1.47% | -0.81% | -0.18% | +0.00% | +3.11% |
| 26 | 20 | base-p31408 | base-p32768 | 36870 | 36827 | -0.72% | -2.50% to +21.83% | -2.61% | +0.20% | -0.00% | -0.46% |
| 27 | 15 | base-p10720 | base-p12528 | 36801 | 36226 | -1.55% | -5.92% to +2.51% | +0.56% | -2.51% | +0.00% | -3.73% |
| 28 | 8 | base-p5552 | base-p17680 | 36734 | 36034 | -1.81% | -2.40% to -0.21% | -1.73% | -1.73% | -0.00% | -1.10% |
| 29 | 21 | base-p1088 | base-p22096 | 36935 | 37245 | -1.51% | -4.23% to +2.26% | -1.58% | -0.39% | +0.00% | -0.79% |
| 30 | 17 | base-p36160 | base-p32064 | 36368 | 36730 | +0.82% | -1.46% to +3.74% | -0.00% | +0.88% | -0.00% | -1.33% |

## Code aligned beyond 16 bytes

`base`: 3660 input sections in `.text` (by alignment: 1: 164, 4: 59, 8: 27, 16: 3410), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

