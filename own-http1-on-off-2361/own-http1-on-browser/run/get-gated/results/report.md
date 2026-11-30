# own-http1-on-browser: `get` across placements, the gated run

Run 3b2a0067-2159-45aa-95e7-13ffcb8990b4, plan sha256 6bcb895ba4f4730e7a8ed81cbf9a96c3512a088da57fdde629ad3666b5f6643a, inputs sha256 21d423c387fbdb7464c74847cf97beed98db36d44024f63d43bc6e1b9d591172 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 34701528250c6f72051926218bfeaffadf218bd1, head 9373ed7e7dec088e555064ae61f2df40cc23af95; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 26 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112913. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 18th smallest of the 26 placement medians and the lower bound the 9th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: get: one bodyless GET at a time per connection to the same staged API route without the Firefox lines. A touched reference on the same host, not a negative control or a repeat of the earlier comparison at another commit. Read for the +1% margin with no floor and the earlier plan's 3% smallest worthwhile reduction in cycles per request.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 1936406e9a701cfc9b5960088db1ec62e279c5a0449b081a6aaef2a4f4693463).

K = 26 is the smallest at which the sizing check passes from run 3496332b-911c-4f15-a694-000d5455c9b1: smoothed 8840 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-get, as recorded | 26 of 26 | +0.08% | +0.84% | -0.20% | |
| aa-get, labels swapped | | -0.08% | +0.20% | -0.83% | A/A: **resolved** |
| change-get | 26 of 26 | -8.05% | -7.69% | -8.34% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -2.11% to +3.18% (standard deviation 1.17%); the change's: -9.63% to -6.53%.

- The margin, `get`: **pass** (meets +1%).
- A CPU-cost win, a smallest worthwhile reduction of 3.00%: the change's bound -7.69% against -3.00%, the A/A's lower bound -0.20% as recorded and -0.83% with the labels swapped: **reduction established**.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.08% | +0.84% | -0.20% | -2.11% to +3.18% | -0.08% | +0.20% | -0.83% |
| cycles, user | +0.09% | +1.64% | -0.49% | -5.28% to +7.20% | -0.08% | +0.49% | -1.61% |
| cycles, kernel | +0.06% | +0.46% | -0.22% | -1.20% to +1.34% | -0.06% | +0.22% | -0.45% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.59% | +1.57% | -0.91% | -7.28% to +5.30% | -0.59% | +0.92% | -1.55% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 9 | base-p20288 | base-p7008 | 40145 | 40202 | +0.14% | -3.65% to +7.41% | +1.73% | -0.37% | +0.00% | +4.37% |
| 4 | 17 | base-p36160 | base-p32064 | 39849 | 40264 | +0.72% | -1.93% to +4.27% | +1.78% | +0.13% | +0.00% | +0.69% |
| 5 | 2 | base-p15120 | base-p12160 | 39489 | 40553 | +2.03% | -1.93% to +6.94% | +3.12% | +1.00% | +0.00% | +3.90% |
| 8 | 15 | base-p10720 | base-p12528 | 41281 | 40258 | -2.11% | -7.56% to +2.72% | -5.28% | -1.14% | -0.00% | -7.28% |
| 9 | 12 | base-p15536 | base-p11808 | 40102 | 40475 | -0.84% | -7.70% to +5.54% | -3.63% | +0.50% | +0.00% | -2.36% |
| 12 | 11 | base-p736 | base-p22496 | 40051 | 41079 | +3.18% | -7.36% to +9.63% | +7.20% | +1.34% | +0.00% | +5.30% |
| 13 | 26 | base-p21776 | base-p1440 | 40041 | 40465 | +1.35% | -1.03% to +3.33% | +1.64% | +0.81% | -0.00% | +2.07% |
| 16 | 3 | base-p25824 | base-p38336 | 39660 | 39807 | -0.20% | -2.57% to +2.38% | -0.01% | -0.42% | -0.00% | -0.58% |
| 17 | 6 | base-p21008 | base-p2192 | 40951 | 40117 | -0.25% | -3.48% to +1.50% | -0.49% | -0.84% | -0.00% | +0.43% |
| 20 | 20 | base-p31408 | base-p32768 | 40286 | 39975 | -0.19% | -2.88% to +1.14% | -1.54% | -0.13% | +0.00% | +3.16% |
| 21 | 14 | base-p36880 | base-p27312 | 39797 | 39818 | -0.14% | -4.09% to +2.08% | +1.02% | -0.42% | +0.00% | -4.04% |
| 24 | 4 | base-p40624 | base-p27648 | 40048 | 39886 | -0.66% | -5.68% to +1.29% | -0.50% | -1.20% | -0.00% | +0.80% |
| 25 | 7 | base-p35808 | base-p32464 | 40857 | 40432 | -1.04% | -4.27% to +2.69% | -3.10% | -0.07% | -0.00% | -4.95% |
| 28 | 21 | base-p1088 | base-p22096 | 40159 | 39730 | -0.50% | -3.93% to +3.55% | -1.87% | -0.22% | -0.00% | -1.48% |
| 29 | 24 | base-p37296 | base-p26896 | 40017 | 39745 | +0.09% | -3.58% to +3.39% | +0.14% | -0.03% | +0.00% | +0.11% |
| 32 | 23 | base-p26592 | base-p37584 | 39959 | 39611 | -0.64% | -3.32% to +0.83% | -0.98% | -0.01% | -0.00% | -3.76% |
| 33 | 1 | base-p320 | base-p22848 | 39728 | 39742 | -0.02% | -5.08% to +5.85% | +0.00% | +0.80% | +0.00% | +3.40% |
| 36 | 18 | base-p5904 | base-p17280 | 39078 | 39686 | +1.53% | -6.92% to +3.96% | +4.77% | +0.36% | +0.00% | +0.54% |
| 37 | 22 | base-p15888 | base-p11408 | 38927 | 39558 | +1.00% | -1.58% to +3.28% | +2.03% | +0.70% | +0.00% | +2.57% |
| 40 | 19 | base-p16608 | base-p6592 | 40512 | 39699 | -1.06% | -9.23% to +2.04% | -1.80% | -0.69% | -0.00% | +0.65% |
| 41 | 25 | base-p11072 | base-p16224 | 40516 | 40392 | +0.06% | -2.65% to +1.51% | -0.16% | -0.27% | +0.00% | -0.91% |
| 44 | 13 | base-p26176 | base-p38000 | 40075 | 40418 | +1.05% | -1.47% to +2.50% | +1.17% | +0.46% | +0.00% | -1.81% |
| 45 | 16 | base-p21424 | base-p1840 | 39765 | 39700 | +0.48% | -4.47% to +2.59% | +0.79% | +0.30% | -0.00% | +1.53% |
| 48 | 10 | base-p30992 | base-p33184 | 40244 | 40626 | +1.60% | -3.11% to +7.14% | +3.09% | +0.87% | -0.00% | +2.63% |
| 49 | 8 | base-p5552 | base-p17680 | 39654 | 40435 | +1.85% | -0.55% to +3.94% | +3.78% | +0.68% | +0.00% | +1.57% |
| 52 | 5 | base-p10304 | base-p12880 | 40179 | 40393 | +0.84% | -3.22% to +13.46% | +0.04% | +0.18% | +0.00% | -5.48% |

## change-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -8.05% | -7.69% | -8.34% | -9.63% to -6.53% | +8.76% | +9.10% | +8.34% |
| cycles, user | -13.53% | -12.76% | -14.39% | -15.74% to -10.15% | +15.67% | +16.81% | +14.63% |
| cycles, kernel | -5.31% | -4.94% | -5.67% | -6.40% to -4.22% | +5.61% | +6.01% | +5.21% |
| instructions, user | -7.01% | -7.01% | -7.01% | -7.02% to -7.01% | +7.54% | +7.54% | +7.54% |
| L1 instruction-cache misses, user | -15.75% | -15.07% | -16.25% | -18.91% to -13.55% | +18.71% | +19.40% | +17.78% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 9 | base-p20288 | head-p20288 | 40116 | 37126 | -7.57% | -13.12% to -2.72% | -13.56% | -4.62% | -7.01% | -14.79% |
| 3 | 17 | base-p36160 | head-p36160 | 39793 | 36530 | -7.55% | -13.57% to -4.08% | -13.17% | -5.23% | -7.01% | -17.02% |
| 6 | 2 | base-p15120 | head-p15120 | 39769 | 36433 | -9.08% | -10.75% to -1.71% | -15.70% | -4.94% | -7.01% | -14.92% |
| 7 | 15 | base-p10720 | head-p10720 | 40480 | 37232 | -7.95% | -10.81% to +1.60% | -12.66% | -5.63% | -7.01% | -17.00% |
| 10 | 12 | base-p15536 | head-p15536 | 40107 | 36961 | -7.76% | -9.73% to -6.15% | -12.60% | -4.92% | -7.01% | -16.25% |
| 11 | 11 | base-p736 | head-p736 | 39999 | 36946 | -7.63% | -9.55% to -5.32% | -14.73% | -4.54% | -7.01% | -15.71% |
| 14 | 26 | base-p21776 | head-p21776 | 39510 | 36670 | -6.78% | -13.67% to -5.63% | -11.91% | -4.36% | -7.01% | -13.74% |
| 15 | 3 | base-p25824 | head-p25824 | 40243 | 36847 | -8.27% | -11.93% to -6.13% | -12.76% | -5.28% | -7.01% | -17.51% |
| 18 | 6 | base-p21008 | head-p21008 | 39993 | 37346 | -6.53% | -12.95% to -4.29% | -10.22% | -4.77% | -7.01% | -15.97% |
| 19 | 20 | base-p31408 | head-p31408 | 40307 | 36578 | -9.54% | -11.26% to -5.32% | -15.74% | -5.97% | -7.01% | -16.23% |
| 22 | 14 | base-p36880 | head-p36880 | 40252 | 36488 | -8.73% | -16.40% to -5.88% | -14.90% | -6.06% | -7.01% | -16.88% |
| 23 | 4 | base-p40624 | head-p40624 | 40164 | 36976 | -8.15% | -11.34% to -3.77% | -13.00% | -5.49% | -7.02% | -13.55% |
| 26 | 7 | base-p35808 | head-p35808 | 40885 | 37281 | -8.81% | -11.65% to -5.22% | -14.96% | -6.12% | -7.01% | -15.06% |
| 27 | 21 | base-p1088 | head-p1088 | 40955 | 37338 | -9.35% | -11.36% to -6.14% | -15.31% | -6.21% | -7.01% | -15.07% |
| 30 | 24 | base-p37296 | head-p37296 | 40744 | 37144 | -8.32% | -12.64% to -3.73% | -14.88% | -5.27% | -7.01% | -15.79% |
| 31 | 23 | base-p26592 | head-p26592 | 40072 | 36670 | -9.63% | -14.74% to -5.42% | -15.26% | -6.40% | -7.01% | -13.97% |
| 34 | 1 | base-p320 | head-p320 | 41385 | 37627 | -7.69% | -12.75% to -5.33% | -12.41% | -5.20% | -7.01% | -14.51% |
| 35 | 18 | base-p5904 | head-p5904 | 39256 | 36120 | -8.09% | -10.27% to -3.78% | -12.74% | -5.34% | -7.01% | -15.40% |
| 38 | 22 | base-p15888 | head-p15888 | 39596 | 36825 | -7.15% | -11.55% to -3.67% | -13.44% | -4.44% | -7.01% | -15.51% |
| 39 | 19 | base-p16608 | head-p16608 | 39904 | 37126 | -6.55% | -11.63% to -3.18% | -10.15% | -4.87% | -7.01% | -15.34% |
| 42 | 25 | base-p11072 | head-p11072 | 40141 | 36815 | -8.64% | -12.51% to -6.24% | -14.24% | -5.77% | -7.01% | -18.91% |
| 43 | 13 | base-p26176 | head-p26176 | 40189 | 36648 | -7.87% | -16.03% to -6.54% | -14.14% | -5.67% | -7.01% | -17.72% |
| 46 | 16 | base-p21424 | head-p21424 | 39929 | 36910 | -8.34% | -14.58% to -4.47% | -13.72% | -5.70% | -7.01% | -16.77% |
| 47 | 10 | base-p30992 | head-p30992 | 39832 | 37027 | -6.81% | -8.91% to -1.49% | -11.92% | -4.22% | -7.01% | -15.99% |
| 50 | 8 | base-p5552 | head-p5552 | 40444 | 36877 | -9.38% | -13.56% to -4.01% | -14.39% | -5.99% | -7.01% | -14.80% |
| 51 | 5 | base-p10304 | head-p10304 | 40222 | 36750 | -8.02% | -13.50% to -2.94% | -13.50% | -5.37% | -7.01% | -17.92% |

## Code aligned beyond 16 bytes

`base`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

`head`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

