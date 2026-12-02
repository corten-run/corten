# noise-normal-a: `get` across placements, the pilot

Run 5dc0e1a3-6619-4729-92fe-e1246d1051bd, plan sha256 79b049dbc9ae64eb7ad98d1d6f5f9794c26850cf0386299a311e3da2802759d7, inputs sha256 17917e16b0a4fbb748926693965b9e8afa397bb0114a206a117f3c00c791a8ba (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base c9f3d7c90e9d97751eb13f56a6bc09785ce618c2; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 30 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026113001. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 20th smallest of the 30 placement medians and the lower bound the 11th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Switch-on staged GET, ordinary turn shape, first block. Base against base only; no threshold reading.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 1936406e9a701cfc9b5960088db1ec62e279c5a0449b081a6aaef2a4f4693463).

## The spread

30 of 30 placements read. Placement medians: median -0.05%, standard deviation 1.38% (labels swapped 1.37%), lowest -2.98%, highest +2.46%. A pilot is read only for this spread: its bounds (+0.55% as recorded, +0.65% with the labels swapped) decide nothing.

## Sizing

- sizing from pilot-get of run 5dc0e1a3-6619-4729-92fe-e1246d1051bd (plan 79b049dbc9ae64eb7ad98d1d6f5f9794c26850cf0386299a311e3da2802759d7): 30 of 30 placements read, R = 8
- eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.1e-1, p 0.660; Spearman's correlation with run order rho -1.6e-3, p 0.994; zero inside -0.65% to +0.55%, the 11th to the 20th sorted median: yes)
- placement medians: standard deviation 1.38%; Shapiro-Wilk p 0.458, Anderson-Darling p 0.488; models kept: normal and smoothed
- K = 51, the smallest from 5 to 254 at which every kept model's count of failing draws is at most 10000 of 200000 (seed 1983): normal 3372 (the 32nd), smoothed 9123 (the 32nd); at the K's before it: 48: normal 8002 (the 31st), smoothed 16926 (the 31st); 49: normal 4663 (the 31st), smoothed 11081 (the 31st); 50: normal 5878 (the 32nd), smoothed 13681 (the 32nd)

## pilot-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.05% | +0.55% | -0.65% | -2.98% to +2.46% | +0.05% | +0.65% | -0.54% |
| cycles, user | -0.76% | +0.98% | -1.29% | -6.69% to +6.31% | +0.77% | +1.31% | -0.96% |
| cycles, kernel | +0.02% | +0.23% | -0.20% | -1.20% to +1.97% | -0.02% | +0.20% | -0.23% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.01% to +0.01% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.25% | +1.30% | -0.24% | -5.30% to +6.18% | -0.24% | +0.24% | -1.28% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 22 | base-p15888 | base-p11408 | 36925 | 36436 | -0.72% | -3.37% to +2.08% | -0.01% | -0.72% | +0.00% | +0.05% |
| 2 | 8 | base-p5552 | base-p17680 | 35963 | 36851 | +2.37% | -0.92% to +5.69% | +4.39% | +1.44% | +0.00% | +6.18% |
| 3 | 28 | base-p6320 | base-p16928 | 36631 | 36903 | +0.55% | -2.50% to +4.62% | +2.14% | -0.20% | +0.00% | -1.34% |
| 4 | 29 | base-p16960 | base-p6256 | 36344 | 36940 | +2.27% | -5.05% to +7.95% | +4.49% | +1.32% | +0.00% | +5.23% |
| 5 | 7 | base-p35808 | base-p32464 | 36358 | 36474 | +0.61% | -1.34% to +8.36% | +0.98% | +0.65% | -0.00% | +2.57% |
| 6 | 4 | base-p40624 | base-p27648 | 36610 | 36299 | -0.93% | -5.35% to +6.86% | -1.69% | -1.20% | -0.00% | -3.52% |
| 7 | 21 | base-p1088 | base-p22096 | 36334 | 36385 | -0.99% | -4.66% to +3.23% | -2.48% | -0.04% | +0.00% | -0.38% |
| 8 | 27 | base-p36576 | base-p31712 | 36527 | 36368 | -0.27% | -2.19% to +3.35% | -0.58% | -0.12% | -0.00% | +0.18% |
| 9 | 20 | base-p31408 | base-p32768 | 36260 | 36487 | +0.79% | -0.79% to +14.37% | -1.29% | +1.34% | +0.00% | -2.21% |
| 10 | 30 | base-p31760 | base-p36528 | 36618 | 36414 | -1.01% | -2.76% to +2.30% | -1.21% | -0.90% | -0.00% | +0.27% |
| 11 | 9 | base-p20288 | base-p7008 | 36373 | 36220 | -1.26% | -3.16% to +1.44% | -1.89% | -0.64% | +0.01% | +0.04% |
| 12 | 16 | base-p21424 | base-p1840 | 36690 | 37107 | +1.25% | -1.20% to +4.57% | +2.74% | +0.60% | +0.00% | +3.26% |
| 13 | 15 | base-p10720 | base-p12528 | 36597 | 36420 | -0.58% | -5.02% to +1.79% | -0.94% | -0.60% | -0.00% | +2.36% |
| 14 | 19 | base-p16608 | base-p6592 | 36704 | 36584 | -0.07% | -3.51% to +11.73% | -0.96% | +0.21% | -0.00% | +0.52% |
| 15 | 12 | base-p15536 | base-p11808 | 36952 | 36698 | -0.78% | -6.45% to +2.30% | -2.43% | +0.05% | -0.00% | -4.99% |
| 16 | 6 | base-p21008 | base-p2192 | 37483 | 37447 | +0.39% | -4.77% to +6.59% | +3.42% | -0.89% | -0.00% | +0.48% |
| 17 | 23 | base-p26592 | base-p37584 | 36514 | 37007 | +1.41% | +0.00% to +11.40% | +3.10% | +0.96% | +0.00% | -0.24% |
| 18 | 5 | base-p10304 | base-p12880 | 36436 | 36372 | -0.28% | -4.20% to +5.32% | -1.20% | -0.26% | -0.00% | +2.96% |
| 19 | 2 | base-p15120 | base-p12160 | 37333 | 36313 | -2.98% | -4.33% to +0.85% | -6.69% | -1.01% | -0.00% | -5.30% |
| 20 | 1 | base-p320 | base-p22848 | 35996 | 35889 | -0.04% | -4.43% to +2.24% | -1.41% | +0.23% | -0.00% | +2.56% |
| 21 | 3 | base-p25824 | base-p38336 | 36599 | 36754 | +0.34% | -1.33% to +3.72% | +1.26% | +0.03% | -0.01% | -3.26% |
| 22 | 26 | base-p21776 | base-p1440 | 36039 | 36484 | +1.27% | -2.51% to +2.93% | +0.75% | +1.52% | -0.00% | +1.86% |
| 23 | 17 | base-p36160 | base-p32064 | 36318 | 36508 | +0.37% | -3.52% to +1.90% | +0.56% | +0.21% | -0.00% | +0.79% |
| 24 | 10 | base-p30992 | base-p33184 | 36211 | 36646 | +1.64% | -6.09% to +3.99% | +2.82% | +1.39% | +0.00% | +0.22% |
| 25 | 18 | base-p5904 | base-p17280 | 37197 | 36374 | -2.34% | -5.71% to -0.49% | -5.37% | -0.77% | -0.00% | -1.68% |
| 26 | 14 | base-p36880 | base-p27312 | 36886 | 36606 | -1.30% | -4.78% to +1.73% | -1.59% | -0.53% | -0.00% | -1.29% |
| 27 | 25 | base-p11072 | base-p16224 | 36321 | 37550 | +2.45% | -0.29% to +6.05% | +4.98% | +1.97% | -0.00% | +5.71% |
| 28 | 11 | base-p736 | base-p22496 | 36398 | 36068 | -0.66% | -2.97% to +3.43% | -1.50% | +0.01% | -0.00% | +1.30% |
| 29 | 13 | base-p26176 | base-p38000 | 36233 | 37185 | +2.46% | -2.83% to +6.66% | +6.31% | +0.91% | +0.00% | +2.85% |
| 30 | 24 | base-p37296 | base-p26896 | 36591 | 36219 | -0.65% | -2.81% to +3.14% | -2.26% | -0.16% | -0.00% | -3.38% |

## Code aligned beyond 16 bytes

`base`: 3660 input sections in `.text` (by alignment: 1: 164, 4: 59, 8: 27, 16: 3410), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

