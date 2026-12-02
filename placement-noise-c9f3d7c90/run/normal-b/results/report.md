# noise-normal-b: `get` across placements, the pilot

Run 4ffbdcf0-a62f-4ab2-8cfb-b3ee5a4b6d50, plan sha256 c52329222c1f374aef65f363bb4a58d4480515f63d87c67a1417cb94f220e12a, inputs sha256 17917e16b0a4fbb748926693965b9e8afa397bb0114a206a117f3c00c791a8ba (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base c9f3d7c90e9d97751eb13f56a6bc09785ce618c2; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 30 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026113005. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 20th smallest of the 30 placement medians and the lower bound the 11th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Switch-on staged GET, ordinary turn shape, second block. Base against base only; no threshold reading.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 1936406e9a701cfc9b5960088db1ec62e279c5a0449b081a6aaef2a4f4693463).

## The spread

30 of 30 placements read. Placement medians: median +0.13%, standard deviation 1.38% (labels swapped 1.39%), lowest -3.13%, highest +2.34%. A pilot is read only for this spread: its bounds (+0.42% as recorded, +0.74% with the labels swapped) decide nothing.

## Sizing

- sizing from pilot-get of run 4ffbdcf0-a62f-4ab2-8cfb-b3ee5a4b6d50 (plan c52329222c1f374aef65f363bb4a58d4480515f63d87c67a1417cb94f220e12a): 30 of 30 placements read, R = 8
- eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.7e-1, p 0.428; Spearman's correlation with run order rho 0.067, p 0.728; zero inside -0.73% to +0.42%, the 11th to the 20th sorted median: yes)
- placement medians: standard deviation 1.38%; Shapiro-Wilk p 0.626, Anderson-Darling p 0.722; models kept: normal and smoothed
- K = 58, the smallest from 5 to 254 at which every kept model's count of failing draws is at most 10000 of 200000 (seed 1983): normal 1783 (the 36th), smoothed 9078 (the 36th); at the K's before it: 55: normal 4187 (the 35th), smoothed 15865 (the 35th); 56: normal 2523 (the 35th), smoothed 10971 (the 35th); 57: normal 3095 (the 36th), smoothed 13238 (the 36th)

## pilot-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.13% | +0.42% | -0.73% | -3.13% to +2.34% | -0.13% | +0.74% | -0.42% |
| cycles, user | +0.06% | +1.37% | -1.24% | -5.36% to +5.17% | -0.04% | +1.28% | -1.33% |
| cycles, kernel | -0.25% | +0.26% | -0.55% | -1.97% to +1.86% | +0.25% | +0.56% | -0.26% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.15% | +1.25% | -0.92% | -5.49% to +6.05% | +0.15% | +0.93% | -1.23% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 2 | base-p15120 | base-p12160 | 37143 | 36240 | -1.79% | -6.00% to +1.83% | -4.05% | -0.92% | -0.00% | -5.49% |
| 2 | 10 | base-p30992 | base-p33184 | 36046 | 36724 | +0.77% | -2.05% to +4.16% | +1.67% | +0.26% | +0.00% | +6.05% |
| 3 | 22 | base-p15888 | base-p11408 | 36670 | 37012 | +1.18% | -3.80% to +5.56% | +2.71% | +0.49% | +0.00% | +5.31% |
| 4 | 13 | base-p26176 | base-p38000 | 36370 | 36674 | +1.12% | -7.01% to +3.21% | +2.23% | -0.32% | +0.00% | +0.68% |
| 5 | 18 | base-p5904 | base-p17280 | 37011 | 36008 | -3.11% | -4.54% to +1.12% | -5.23% | -1.20% | -0.00% | -3.05% |
| 6 | 5 | base-p10304 | base-p12880 | 36323 | 36645 | +1.26% | -3.20% to +8.19% | +2.26% | +0.89% | +0.00% | +2.71% |
| 7 | 14 | base-p36880 | base-p27312 | 36323 | 36042 | -0.76% | -7.49% to +6.56% | -2.84% | +0.28% | -0.00% | -0.85% |
| 8 | 24 | base-p37296 | base-p26896 | 37599 | 36246 | -3.13% | -5.62% to +4.96% | -5.36% | -1.97% | -0.00% | -4.47% |
| 9 | 19 | base-p16608 | base-p6592 | 36315 | 36624 | +0.60% | -2.31% to +3.91% | +0.18% | +0.81% | -0.00% | -0.92% |
| 10 | 26 | base-p21776 | base-p1440 | 36864 | 36811 | -1.09% | -5.55% to +5.56% | -0.69% | -0.64% | -0.00% | -0.71% |
| 11 | 6 | base-p21008 | base-p2192 | 36855 | 36639 | -1.28% | -4.07% to +5.08% | -1.67% | -1.13% | -0.00% | -1.98% |
| 12 | 9 | base-p20288 | base-p7008 | 36779 | 35994 | -2.34% | -5.95% to -0.54% | -2.36% | -1.94% | -0.00% | +1.47% |
| 13 | 7 | base-p35808 | base-p32464 | 36589 | 37284 | +1.90% | -5.64% to +5.80% | +4.74% | +0.69% | +0.00% | -0.45% |
| 14 | 30 | base-p31760 | base-p36528 | 36599 | 36740 | +0.10% | -4.51% to +2.94% | +1.37% | -0.52% | +0.00% | -1.24% |
| 15 | 16 | base-p21424 | base-p1840 | 36894 | 36630 | -0.73% | -3.56% to +2.65% | -0.70% | -0.73% | +0.00% | +1.75% |
| 16 | 1 | base-p320 | base-p22848 | 36360 | 36744 | +0.88% | -2.28% to +4.11% | +0.81% | +0.80% | -0.00% | +2.31% |
| 17 | 23 | base-p26592 | base-p37584 | 36410 | 36895 | +0.94% | -2.44% to +4.57% | +2.67% | +0.45% | +0.00% | -0.26% |
| 18 | 3 | base-p25824 | base-p38336 | 36524 | 36507 | +0.42% | -5.60% to +4.47% | -0.06% | +0.64% | -0.00% | -2.54% |
| 19 | 29 | base-p16960 | base-p6256 | 36977 | 36886 | +0.17% | -4.10% to +6.41% | +1.63% | -0.28% | +0.00% | +1.50% |
| 20 | 4 | base-p40624 | base-p27648 | 36834 | 37657 | +2.34% | -3.10% to +19.89% | +3.20% | +1.86% | +0.00% | -1.00% |
| 21 | 27 | base-p36576 | base-p31712 | 36644 | 36423 | -1.57% | -2.70% to +3.84% | -1.64% | -1.12% | -0.00% | -2.55% |
| 22 | 12 | base-p15536 | base-p11808 | 36754 | 36522 | -1.18% | -3.18% to +1.66% | -2.87% | -0.75% | +0.00% | -4.77% |
| 23 | 28 | base-p6320 | base-p16928 | 36490 | 36462 | +0.18% | -4.44% to +5.93% | -0.34% | -0.22% | +0.00% | +0.66% |
| 24 | 25 | base-p11072 | base-p16224 | 37058 | 37324 | +0.36% | -2.91% to +5.49% | +1.46% | +0.42% | +0.00% | +5.31% |
| 25 | 11 | base-p736 | base-p22496 | 36596 | 36552 | -0.43% | -4.98% to +3.20% | -1.74% | -0.55% | +0.00% | +1.25% |
| 26 | 20 | base-p31408 | base-p32768 | 37524 | 37113 | -0.30% | -28.70% to +1.38% | -2.39% | -0.29% | -0.00% | -3.68% |
| 27 | 15 | base-p10720 | base-p12528 | 37145 | 36594 | -0.84% | -11.29% to +62.84% | -1.24% | -0.66% | +0.00% | +1.39% |
| 28 | 8 | base-p5552 | base-p17680 | 36462 | 36713 | +1.67% | -1.62% to +3.22% | +5.17% | -0.21% | -0.00% | +4.46% |
| 29 | 21 | base-p1088 | base-p22096 | 36694 | 36648 | +0.36% | -6.07% to +2.96% | +0.63% | +0.22% | +0.00% | +0.83% |
| 30 | 17 | base-p36160 | base-p32064 | 36395 | 36969 | -0.09% | -24.82% to +2.27% | +0.55% | -0.19% | +0.00% | -0.04% |

## Code aligned beyond 16 bytes

`base`: 3660 input sections in `.text` (by alignment: 1: 164, 4: 59, 8: 27, 16: 3410), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

