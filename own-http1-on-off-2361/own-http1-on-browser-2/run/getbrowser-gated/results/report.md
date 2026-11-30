# own-http1-on-browser-2: `getbrowser` across placements, the gated run

Run 94ae1405-fee1-47ac-9256-5d5ee2d4ed49, plan sha256 def7d307a115b9f2d910556ebab3feddfcc4c37a51df415405e96026992523e5, inputs sha256 c181d3afa506dad2aab6cd721d9f36eae540ab335913ee2266e1cb54e7382b0d (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 34701528250c6f72051926218bfeaffadf218bd1, head 9373ed7e7dec088e555064ae61f2df40cc23af95; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 35 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112925. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 23rd smallest of the 35 placement medians and the lower bound the 13th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: get-browser: one bodyless GET at a time per connection to the staged API route, with the request-cost probe's seven Firefox navigation header lines and a short answer. The connection serving it changes from hyper to Corten's own. Read for the +1% margin with no floor and a 2% smallest worthwhile reduction in cycles per request, not a forecast.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 be41de448b00ce920518b3d01da463464b98d19138e9d241d857127b0ac21c02).

K = 35 is the smallest at which the sizing check passes from run 3831a724-546f-4678-bd93-30eb07cc5289: normal 7707 failing draws of 200000, smoothed 3992 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-getbrowser, as recorded | 35 of 35 | -0.41% | +0.08% | -0.72% | |
| aa-getbrowser, labels swapped | | +0.41% | +0.73% | -0.07% | A/A: **resolved** |
| change-getbrowser | 35 of 35 | -7.43% | -7.15% | -8.13% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -2.06% to +2.87% (standard deviation 1.19%); the change's: -9.33% to -5.43%.

- The margin, `getbrowser`: **pass** (meets +1%).
- A CPU-cost win, a smallest worthwhile reduction of 2.00%: the change's bound -7.15% against -2.00%, the A/A's lower bound -0.72% as recorded and -0.07% with the labels swapped: **reduction established**.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-getbrowser: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.41% | +0.08% | -0.72% | -2.06% to +2.87% | +0.41% | +0.73% | -0.07% |
| cycles, user | -0.30% | +0.47% | -0.80% | -3.96% to +4.83% | +0.30% | +0.81% | -0.47% |
| cycles, kernel | -0.28% | -0.00% | -0.49% | -2.00% to +1.75% | +0.28% | +0.49% | +0.01% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.02% | +0.53% | -0.98% | -4.44% to +4.02% | -0.02% | +1.01% | -0.49% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 21 | base-p1088 | base-p22096 | 42676 | 41934 | -1.95% | -5.52% to +3.14% | -2.12% | -2.00% | -0.00% | +0.55% |
| 4 | 4 | base-p40624 | base-p27648 | 42126 | 42881 | +1.39% | -5.26% to +4.16% | +1.97% | +1.10% | -0.00% | -0.25% |
| 5 | 2 | base-p15120 | base-p12160 | 42944 | 42682 | -0.42% | -1.29% to +6.11% | +0.55% | -0.79% | +0.00% | +0.02% |
| 8 | 33 | base-p26944 | base-p39424 | 42776 | 42392 | -0.73% | -3.55% to +2.24% | -1.55% | -0.48% | -0.00% | +0.70% |
| 9 | 25 | base-p11072 | base-p16224 | 42904 | 42770 | +0.04% | -5.47% to +5.44% | -0.43% | +1.22% | -0.00% | +2.09% |
| 12 | 19 | base-p16608 | base-p6592 | 42764 | 42404 | -0.41% | -3.22% to +4.37% | -0.24% | -0.49% | +0.00% | +0.53% |
| 13 | 12 | base-p15536 | base-p11808 | 42570 | 42860 | +0.44% | -0.90% to +1.42% | -0.30% | +0.41% | +0.00% | -0.98% |
| 16 | 18 | base-p5904 | base-p17280 | 42575 | 42597 | -0.66% | -4.69% to +5.02% | +0.77% | -0.57% | -0.00% | -1.69% |
| 17 | 30 | base-p31760 | base-p36528 | 42925 | 42333 | -0.72% | -6.46% to +2.71% | -1.01% | -0.58% | -0.00% | +0.58% |
| 20 | 34 | base-p37648 | base-p27008 | 43120 | 42130 | -2.06% | -4.22% to +1.99% | -2.93% | -1.19% | +0.00% | -2.35% |
| 21 | 28 | base-p6320 | base-p16928 | 42766 | 42049 | -0.72% | -3.64% to +4.93% | -0.80% | -0.29% | +0.00% | -1.35% |
| 24 | 35 | base-p11488 | base-p14400 | 41942 | 42993 | +2.87% | -0.35% to +4.76% | +4.24% | +1.04% | +0.00% | +0.43% |
| 25 | 1 | base-p320 | base-p22848 | 43136 | 43185 | -0.01% | -5.36% to +4.64% | +0.14% | -1.75% | +0.00% | +0.49% |
| 28 | 20 | base-p31408 | base-p32768 | 42269 | 42764 | +0.91% | -2.06% to +4.76% | +1.77% | +1.11% | -0.00% | +4.02% |
| 29 | 23 | base-p26592 | base-p37584 | 44284 | 43638 | -1.25% | -7.52% to +2.09% | -0.61% | -1.51% | -0.00% | -1.62% |
| 32 | 31 | base-p1504 | base-p20528 | 43991 | 43820 | -0.01% | -13.80% to +2.69% | +0.45% | -0.58% | -0.00% | -4.44% |
| 33 | 27 | base-p36576 | base-p31712 | 43537 | 43933 | +2.11% | -4.29% to +5.94% | +3.30% | +0.91% | +0.00% | +0.80% |
| 36 | 10 | base-p30992 | base-p33184 | 42807 | 42522 | -0.65% | -4.47% to +5.18% | -0.77% | -0.94% | -0.00% | +2.48% |
| 37 | 8 | base-p5552 | base-p17680 | 43351 | 42915 | -1.26% | -4.32% to +1.47% | -1.19% | -0.37% | -0.00% | +0.01% |
| 40 | 29 | base-p16960 | base-p6256 | 43177 | 44088 | +1.21% | -3.44% to +3.53% | +1.16% | +0.89% | +0.00% | +1.42% |
| 41 | 3 | base-p25824 | base-p38336 | 42314 | 42901 | +1.36% | -3.54% to +3.45% | +1.91% | +1.75% | +0.00% | -1.10% |
| 44 | 13 | base-p26176 | base-p38000 | 42438 | 42632 | +1.94% | -5.13% to +9.29% | +2.02% | +1.41% | +0.00% | +1.72% |
| 45 | 26 | base-p21776 | base-p1440 | 43220 | 43378 | +0.24% | -10.93% to +7.44% | +0.66% | -0.00% | +0.00% | -3.47% |
| 48 | 11 | base-p736 | base-p22496 | 43891 | 43229 | -0.95% | -3.69% to +5.30% | -2.33% | -0.12% | -0.00% | +1.08% |
| 49 | 7 | base-p35808 | base-p32464 | 43514 | 43981 | +1.64% | -3.68% to +4.76% | +4.83% | -0.24% | +0.00% | +0.58% |
| 52 | 24 | base-p37296 | base-p26896 | 42289 | 42448 | -0.37% | -1.36% to +3.49% | +0.13% | +0.82% | -0.00% | +1.09% |
| 53 | 14 | base-p36880 | base-p27312 | 42748 | 42577 | -0.76% | -2.20% to +1.29% | -0.97% | -0.49% | +0.00% | -1.78% |
| 56 | 17 | base-p36160 | base-p32064 | 42960 | 43063 | +0.26% | -2.53% to +7.12% | +0.47% | -0.28% | -0.00% | -1.35% |
| 57 | 9 | base-p20288 | base-p7008 | 42810 | 42702 | +0.11% | -3.67% to +1.87% | -2.18% | +1.09% | +0.00% | -0.14% |
| 60 | 15 | base-p10720 | base-p12528 | 42812 | 43053 | +0.08% | -5.31% to +5.39% | +0.73% | -0.09% | +0.00% | -4.17% |
| 61 | 16 | base-p21424 | base-p1840 | 43059 | 42011 | -0.59% | -10.90% to +2.47% | -1.73% | +0.48% | +0.00% | -2.18% |
| 64 | 5 | base-p10304 | base-p12880 | 42892 | 42582 | -1.32% | -3.21% to +2.83% | -1.95% | -1.03% | -0.00% | +0.21% |
| 65 | 32 | base-p16304 | base-p12080 | 42596 | 42724 | -1.27% | -2.26% to +3.85% | -0.48% | -0.76% | -0.00% | -0.79% |
| 68 | 6 | base-p21008 | base-p2192 | 42605 | 42090 | -1.21% | -5.35% to +7.45% | -1.46% | -0.97% | -0.00% | +0.49% |
| 69 | 22 | base-p15888 | base-p11408 | 43124 | 42502 | -1.49% | -6.85% to +2.45% | -3.96% | -0.13% | -0.00% | -1.00% |

## change-getbrowser: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -7.43% | -7.15% | -8.13% | -9.33% to -5.43% | +8.02% | +8.85% | +7.70% |
| cycles, user | -12.06% | -11.45% | -12.64% | -14.65% to -9.08% | +13.73% | +14.48% | +12.93% |
| cycles, kernel | -5.18% | -4.92% | -5.26% | -5.98% to -3.11% | +5.46% | +5.55% | +5.17% |
| instructions, user | -5.55% | -5.55% | -5.55% | -5.56% to -5.55% | +5.88% | +5.88% | +5.88% |
| L1 instruction-cache misses, user | -14.27% | -14.07% | -15.36% | -17.88% to -11.63% | +16.64% | +18.17% | +16.37% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 21 | base-p1088 | head-p1088 | 42246 | 38775 | -8.04% | -12.59% to -5.79% | -12.27% | -5.26% | -5.55% | -15.60% |
| 3 | 4 | base-p40624 | head-p40624 | 43356 | 39740 | -8.48% | -10.23% to -4.44% | -13.68% | -5.18% | -5.56% | -17.52% |
| 6 | 2 | base-p15120 | head-p15120 | 42509 | 38658 | -8.30% | -13.08% to -5.78% | -13.62% | -5.26% | -5.56% | -15.28% |
| 7 | 33 | base-p26944 | head-p26944 | 43175 | 39813 | -7.37% | -15.01% to -4.38% | -12.23% | -4.72% | -5.55% | -15.36% |
| 10 | 25 | base-p11072 | head-p11072 | 42636 | 39095 | -8.21% | -10.90% to -7.29% | -12.39% | -5.84% | -5.55% | -15.54% |
| 11 | 19 | base-p16608 | head-p16608 | 43004 | 39458 | -8.41% | -15.88% to +1.34% | -12.86% | -5.73% | -5.56% | -13.76% |
| 14 | 12 | base-p15536 | head-p15536 | 43116 | 39994 | -7.04% | -13.39% to -2.27% | -10.71% | -4.80% | -5.55% | -15.89% |
| 15 | 18 | base-p5904 | head-p5904 | 42584 | 39036 | -7.43% | -17.72% to -4.39% | -12.54% | -4.76% | -5.55% | -15.17% |
| 18 | 30 | base-p31760 | head-p31760 | 42384 | 38685 | -8.26% | -9.72% to -3.82% | -13.02% | -5.49% | -5.55% | -14.19% |
| 19 | 34 | base-p37648 | head-p37648 | 42230 | 39425 | -6.39% | -11.04% to -3.90% | -9.57% | -4.92% | -5.55% | -12.32% |
| 22 | 28 | base-p6320 | head-p6320 | 42906 | 39218 | -6.69% | -10.27% to -2.34% | -10.35% | -4.39% | -5.55% | -12.84% |
| 23 | 35 | base-p11488 | head-p11488 | 41658 | 39202 | -6.13% | -11.00% to -4.10% | -11.94% | -3.39% | -5.55% | -13.40% |
| 26 | 1 | base-p320 | head-p320 | 43101 | 40021 | -7.15% | -9.51% to +0.41% | -12.06% | -4.22% | -5.55% | -14.59% |
| 27 | 20 | base-p31408 | head-p31408 | 42498 | 38718 | -8.50% | -10.37% to -5.12% | -12.81% | -5.30% | -5.56% | -15.47% |
| 30 | 23 | base-p26592 | head-p26592 | 43578 | 39752 | -8.20% | -11.45% to -6.02% | -14.65% | -5.49% | -5.55% | -15.68% |
| 31 | 31 | base-p1504 | head-p1504 | 43137 | 40216 | -5.72% | -14.80% to +2.86% | -9.08% | -3.76% | -5.55% | -14.19% |
| 34 | 27 | base-p36576 | head-p36576 | 43233 | 39955 | -7.57% | -9.54% to -5.48% | -11.84% | -5.46% | -5.55% | -12.45% |
| 35 | 10 | base-p30992 | head-p30992 | 41516 | 39552 | -5.43% | -8.22% to -4.18% | -10.32% | -3.11% | -5.55% | -14.07% |
| 38 | 8 | base-p5552 | head-p5552 | 43141 | 39493 | -8.23% | -10.62% to -7.89% | -13.57% | -5.82% | -5.55% | -17.21% |
| 39 | 29 | base-p16960 | head-p16960 | 42504 | 39411 | -7.11% | -9.94% to -4.38% | -11.40% | -4.66% | -5.55% | -15.73% |
| 42 | 3 | base-p25824 | head-p25824 | 42394 | 39430 | -7.01% | -20.12% to -4.86% | -11.95% | -5.22% | -5.55% | -13.78% |
| 43 | 13 | base-p26176 | head-p26176 | 43372 | 39689 | -9.33% | -10.40% to -5.54% | -13.78% | -5.89% | -5.56% | -13.62% |
| 46 | 26 | base-p21776 | head-p21776 | 43318 | 39727 | -8.22% | -10.35% to -4.19% | -11.45% | -5.58% | -5.55% | -14.19% |
| 47 | 11 | base-p736 | head-p736 | 43298 | 39740 | -7.29% | -18.67% to -2.47% | -9.93% | -5.00% | -5.56% | -15.33% |
| 50 | 7 | base-p35808 | head-p35808 | 42212 | 39222 | -6.84% | -8.44% to -4.10% | -9.24% | -5.04% | -5.55% | -12.88% |
| 51 | 24 | base-p37296 | head-p37296 | 42391 | 39552 | -6.96% | -10.24% to -4.96% | -11.26% | -5.26% | -5.55% | -13.58% |
| 54 | 14 | base-p36880 | head-p36880 | 42575 | 39588 | -6.81% | -9.48% to -1.42% | -9.71% | -4.02% | -5.55% | -12.00% |
| 55 | 17 | base-p36160 | head-p36160 | 42235 | 39187 | -8.13% | -9.46% to -4.62% | -13.69% | -5.86% | -5.55% | -16.42% |
| 58 | 9 | base-p20288 | head-p20288 | 42496 | 39057 | -8.35% | -15.82% to +0.40% | -14.16% | -4.95% | -5.56% | -17.88% |
| 59 | 15 | base-p10720 | head-p10720 | 42345 | 39137 | -7.40% | -10.19% to -6.17% | -12.64% | -4.21% | -5.55% | -16.55% |
| 62 | 16 | base-p21424 | head-p21424 | 42210 | 39300 | -7.17% | -7.83% to -2.89% | -11.12% | -5.01% | -5.55% | -11.63% |
| 63 | 5 | base-p10304 | head-p10304 | 42409 | 39283 | -8.05% | -10.45% to -6.15% | -12.75% | -5.24% | -5.55% | -17.66% |
| 66 | 32 | base-p16304 | head-p16304 | 42357 | 39490 | -6.73% | -11.51% to -4.31% | -11.40% | -4.54% | -5.55% | -14.27% |
| 67 | 6 | base-p21008 | head-p21008 | 42423 | 39287 | -7.81% | -11.72% to -3.85% | -11.76% | -5.25% | -5.55% | -14.09% |
| 70 | 22 | base-p15888 | head-p15888 | 43633 | 39564 | -9.11% | -10.58% to -7.86% | -13.41% | -5.98% | -5.56% | -12.68% |

## Code aligned beyond 16 bytes

`base`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

`head`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

