# noise-fast-a: `get` across placements, the pilot

Run 72a95980-a8ad-4b2c-9104-76e3be1aeba8, plan sha256 504413c8ee1b6099b82cddb5294b92faffef02da40d325dec9b5a57d38676021, inputs sha256 17917e16b0a4fbb748926693965b9e8afa397bb0114a206a117f3c00c791a8ba (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base c9f3d7c90e9d97751eb13f56a6bc09785ce618c2; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 30 placements, R = 4 recorded pairs in each after one that is not, 1 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026113001. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 20th smallest of the 30 placement medians and the lower bound the 11th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Switch-on staged GET, short turns and fewer pairs, first block. Base against base only; no threshold reading.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 1936406e9a701cfc9b5960088db1ec62e279c5a0449b081a6aaef2a4f4693463).

## The spread

30 of 30 placements read. Placement medians: median +0.31%, standard deviation 2.15% (labels swapped 2.11%), lowest -3.72%, highest +6.69%. A pilot is read only for this spread: its bounds (+0.77% as recorded, +0.29% with the labels swapped) decide nothing.

## Sizing

- sizing from pilot-get of run 72a95980-a8ad-4b2c-9104-76e3be1aeba8 (plan 504413c8ee1b6099b82cddb5294b92faffef02da40d325dec9b5a57d38676021): 30 of 30 placements read, R = 4
- eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.013, p 0.784; Spearman's correlation with run order rho -2.9e-1, p 0.130; zero inside -0.28% to +0.77%, the 11th to the 20th sorted median: yes)
- placement medians: standard deviation 2.15%; Shapiro-Wilk p 0.189, Anderson-Darling p 0.222; models kept: normal and smoothed
- K = 100, the smallest from 5 to 254 at which every kept model's count of failing draws is at most 10000 of 200000 (seed 1983): normal 9365 (the 59th), smoothed 1685 (the 59th); at the K's before it: 97: normal 14226 (the 58th), smoothed 2849 (the 58th); 98: normal 10531 (the 58th), smoothed 2033 (the 58th); 99: normal 12614 (the 59th), smoothed 2439 (the 59th)

## pilot-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.31% | +0.77% | -0.28% | -3.72% to +6.69% | -0.30% | +0.29% | -0.75% |
| cycles, user | +0.97% | +1.62% | -0.88% | -6.20% to +12.17% | -0.88% | +1.04% | -1.58% |
| cycles, kernel | -0.08% | +0.69% | -0.63% | -2.88% to +4.14% | +0.09% | +0.64% | -0.68% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.01% to +0.01% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.65% | +2.18% | +0.10% | -3.63% to +7.03% | -0.64% | -0.09% | -2.13% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 22 | base-p15888 | base-p11408 | 36707 | 36472 | -1.00% | -4.39% to +0.56% | -2.32% | -0.01% | -0.00% | +0.61% |
| 2 | 8 | base-p5552 | base-p17680 | 36357 | 38428 | +6.69% | -0.85% to +10.50% | +12.17% | +4.14% | +0.01% | +5.57% |
| 3 | 28 | base-p6320 | base-p16928 | 37111 | 37995 | -0.16% | -1.90% to +11.23% | +1.06% | -0.43% | -0.00% | +0.67% |
| 4 | 29 | base-p16960 | base-p6256 | 36366 | 36367 | -1.06% | -2.37% to +3.63% | -1.17% | -1.01% | -0.00% | +6.89% |
| 5 | 7 | base-p35808 | base-p32464 | 36761 | 37827 | +3.04% | -8.27% to +13.14% | +3.91% | +2.68% | +0.00% | +0.37% |
| 6 | 4 | base-p40624 | base-p27648 | 36453 | 36743 | +0.78% | -1.63% to +10.73% | +1.04% | +0.69% | -0.00% | +0.63% |
| 7 | 21 | base-p1088 | base-p22096 | 35947 | 36150 | +0.74% | -3.56% to +1.81% | -0.14% | +0.48% | -0.00% | +2.18% |
| 8 | 27 | base-p36576 | base-p31712 | 37081 | 36883 | -1.05% | -6.36% to +9.73% | -3.39% | +0.07% | +0.00% | +1.50% |
| 9 | 20 | base-p31408 | base-p32768 | 36335 | 36899 | -1.17% | -2.70% to +4.78% | -1.06% | -0.86% | -0.00% | -3.63% |
| 10 | 30 | base-p31760 | base-p36528 | 36736 | 36836 | +0.27% | -5.49% to +0.63% | +2.37% | -1.05% | -0.00% | +0.10% |
| 11 | 9 | base-p20288 | base-p7008 | 36617 | 36682 | +0.35% | -4.63% to +3.46% | +2.56% | -0.66% | +0.00% | +2.72% |
| 12 | 16 | base-p21424 | base-p1840 | 36677 | 37904 | +3.53% | -0.95% to +8.08% | +6.82% | +1.79% | +0.00% | +3.14% |
| 13 | 15 | base-p10720 | base-p12528 | 36352 | 36464 | +0.81% | -0.47% to +1.10% | +0.63% | +1.15% | +0.00% | +2.88% |
| 14 | 19 | base-p16608 | base-p6592 | 36194 | 36747 | +1.88% | +0.96% to +2.59% | +4.53% | +1.24% | -0.00% | +1.35% |
| 15 | 12 | base-p15536 | base-p11808 | 37186 | 37387 | +1.65% | -2.36% to +4.06% | +1.49% | +0.03% | +0.00% | -0.79% |
| 16 | 6 | base-p21008 | base-p2192 | 36990 | 36505 | -0.28% | -13.40% to +1.15% | +0.91% | -1.28% | -0.01% | +2.86% |
| 17 | 23 | base-p26592 | base-p37584 | 36312 | 36906 | +2.10% | -1.64% to +17.18% | +3.42% | +1.50% | +0.01% | -1.18% |
| 18 | 5 | base-p10304 | base-p12880 | 36826 | 36895 | +0.14% | -0.16% to +2.20% | +2.08% | -0.17% | +0.00% | +3.08% |
| 19 | 2 | base-p15120 | base-p12160 | 36585 | 36874 | +0.77% | -1.77% to +5.98% | +1.05% | +1.21% | +0.00% | -3.44% |
| 20 | 1 | base-p320 | base-p22848 | 36633 | 36829 | +0.12% | -0.92% to +6.59% | +1.91% | -0.70% | -0.00% | +7.03% |
| 21 | 3 | base-p25824 | base-p38336 | 36821 | 38399 | +0.89% | -6.67% to +7.71% | +0.49% | +1.07% | +0.00% | -1.18% |
| 22 | 26 | base-p21776 | base-p1440 | 37689 | 35931 | -3.72% | -9.82% to -0.81% | -5.76% | -2.88% | -0.00% | -3.04% |
| 23 | 17 | base-p36160 | base-p32064 | 36766 | 36513 | -0.39% | -8.03% to +3.03% | -0.88% | -0.15% | -0.00% | -2.87% |
| 24 | 10 | base-p30992 | base-p33184 | 35741 | 36175 | +2.11% | -2.41% to +2.23% | +1.62% | +1.81% | +0.00% | +2.51% |
| 25 | 18 | base-p5904 | base-p17280 | 36867 | 36047 | -2.72% | -3.41% to -0.18% | -6.20% | -0.63% | -0.01% | -1.59% |
| 26 | 14 | base-p36880 | base-p27312 | 36772 | 36187 | -2.72% | -3.76% to +2.98% | -2.70% | -2.57% | -0.01% | -1.12% |
| 27 | 25 | base-p11072 | base-p16224 | 37025 | 37203 | +0.51% | -7.64% to +2.71% | +2.43% | -1.17% | -0.01% | +2.82% |
| 28 | 11 | base-p736 | base-p22496 | 36316 | 36614 | +0.38% | -1.38% to +1.88% | -1.33% | +1.25% | +0.00% | +1.47% |
| 29 | 13 | base-p26176 | base-p38000 | 37613 | 36786 | -3.51% | -11.01% to -0.18% | -5.33% | -2.64% | -0.01% | +0.40% |
| 30 | 24 | base-p37296 | base-p26896 | 37252 | 36668 | -2.02% | -5.73% to +1.46% | -4.65% | -0.40% | -0.00% | -2.91% |

## Code aligned beyond 16 bytes

`base`: 3660 input sections in `.text` (by alignment: 1: 164, 4: 59, 8: 27, 16: 3410), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

