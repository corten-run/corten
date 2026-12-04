# trend-2026-12-03: `unstaged` across placements, the gated run

Run 2f13f82c-f4d7-49fd-a7bd-7245ecf7fc61, plan sha256 c52408673baeec8f69568bfb023601fe0c80d76fa115db6bf2fa8d1eddae1061, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 907da923b9088fde5f433be20d61613e41d91777, head 380ead3e1af3b3a5dd54561882cfe887e2ddd688; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 26 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026120302. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 18th smallest of the 26 placement medians and the lower bound the 9th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 26 is the smallest at which the sizing check passes from run 5f4bd2c5-f98d-4cdd-bac8-47df578de6f7: normal 7635 failing draws of 200000, smoothed 9262 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 26 of 26 | +0.09% | +0.47% | -0.29% | |
| aa-unstaged, labels swapped | | -0.09% | +0.29% | -0.46% | A/A: **resolved** |
| change-unstaged | 26 of 26 | -1.26% | -0.78% | -1.67% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.81% to +2.59% (standard deviation 1.06%); the change's: -2.21% to +0.59%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.09% | +0.47% | -0.29% | -1.81% to +2.59% | -0.09% | +0.29% | -0.46% |
| cycles, user | +0.22% | +1.82% | -1.26% | -4.52% to +8.14% | -0.20% | +1.32% | -1.79% |
| cycles, kernel | -0.02% | +0.27% | -0.19% | -0.76% to +1.27% | +0.02% | +0.19% | -0.27% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -1.19% | -0.51% | -2.01% | -4.85% to +6.57% | +1.21% | +2.06% | +0.51% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 15 | base-p10720 | base-p12528 | 33152 | 32913 | +0.10% | -3.66% to +3.13% | -2.84% | +0.38% | +0.00% | -1.19% |
| 4 | 18 | base-p5904 | base-p17280 | 33274 | 33476 | +0.25% | -2.89% to +2.03% | +2.73% | -0.66% | +0.00% | +6.57% |
| 5 | 19 | base-p16608 | base-p6592 | 33476 | 33490 | -0.59% | -1.93% to +3.83% | +0.75% | -0.19% | +0.00% | -3.84% |
| 8 | 13 | base-p26176 | base-p38000 | 33649 | 33359 | -0.66% | -2.89% to +2.67% | -4.14% | +0.12% | -0.00% | -2.32% |
| 9 | 12 | base-p15536 | base-p11808 | 33647 | 33158 | -0.99% | -3.94% to +0.41% | -1.73% | -0.62% | -0.00% | -4.85% |
| 12 | 23 | base-p26592 | base-p37584 | 33206 | 33373 | +0.59% | -2.64% to +1.66% | -0.79% | +0.93% | +0.00% | -4.20% |
| 13 | 6 | base-p21008 | base-p2192 | 32670 | 33398 | +2.38% | -3.98% to +5.14% | +8.14% | +1.27% | +0.00% | -2.46% |
| 16 | 20 | base-p31408 | base-p32768 | 33234 | 33462 | +0.19% | -9.76% to +2.14% | +2.00% | -0.09% | -0.00% | +0.52% |
| 17 | 14 | base-p36880 | base-p27312 | 33367 | 33488 | +0.77% | -3.32% to +3.46% | +1.64% | +0.69% | +0.00% | -0.51% |
| 20 | 24 | base-p37296 | base-p26896 | 32911 | 33127 | -0.29% | -4.20% to +3.68% | +0.35% | +0.20% | +0.00% | -1.19% |
| 21 | 8 | base-p5552 | base-p17680 | 33207 | 33162 | +0.09% | -4.53% to +2.50% | +0.10% | +0.47% | +0.00% | -1.02% |
| 24 | 16 | base-p21424 | base-p1840 | 32419 | 33284 | +2.59% | -1.65% to +4.55% | +7.01% | +1.20% | +0.00% | +6.55% |
| 25 | 5 | base-p10304 | base-p12880 | 33481 | 33110 | -0.49% | -3.60% to +4.04% | -1.94% | -0.08% | -0.00% | -0.87% |
| 28 | 22 | base-p15888 | base-p11408 | 33005 | 33092 | +0.47% | -1.66% to +3.74% | +0.95% | +0.04% | -0.00% | -0.29% |
| 29 | 9 | base-p20288 | base-p7008 | 33101 | 33060 | +0.12% | -2.75% to +2.18% | +1.82% | -0.24% | -0.00% | -3.90% |
| 32 | 21 | base-p1088 | base-p22096 | 33285 | 32988 | -0.91% | -6.36% to +4.39% | -4.52% | -0.20% | +0.00% | -4.27% |
| 33 | 25 | base-p11072 | base-p16224 | 33330 | 33187 | -0.27% | -4.51% to +4.03% | -1.26% | +0.18% | +0.00% | -4.50% |
| 36 | 3 | base-p25824 | base-p38336 | 33521 | 33771 | +1.23% | -0.36% to +2.59% | +3.86% | +0.27% | +0.00% | -2.01% |
| 37 | 11 | base-p736 | base-p22496 | 33766 | 33701 | +0.68% | -2.56% to +4.62% | +3.83% | -0.76% | -0.00% | +1.21% |
| 40 | 2 | base-p15120 | base-p12160 | 33767 | 33000 | -1.81% | -4.99% to +1.25% | -3.24% | -0.76% | -0.00% | -0.50% |
| 41 | 17 | base-p36160 | base-p32064 | 33692 | 33237 | -1.66% | -3.41% to +1.01% | -3.90% | -0.56% | -0.00% | -1.83% |
| 44 | 10 | base-p30992 | base-p33184 | 33255 | 33341 | +0.79% | -2.14% to +3.72% | +3.63% | -0.10% | +0.00% | -1.46% |
| 45 | 26 | base-p21776 | base-p1440 | 33298 | 33105 | -0.72% | -1.99% to +0.18% | -0.74% | -0.41% | -0.00% | +0.80% |
| 48 | 4 | base-p40624 | base-p27648 | 33143 | 33667 | +1.66% | -0.38% to +3.89% | +4.28% | +0.78% | +0.00% | +2.62% |
| 49 | 7 | base-p35808 | base-p32464 | 33315 | 33353 | +0.03% | -0.99% to +2.60% | -1.67% | +0.79% | +0.00% | -2.01% |
| 52 | 1 | base-p320 | base-p22848 | 33474 | 33229 | -0.01% | -2.55% to +0.95% | -0.48% | -0.09% | -0.00% | -0.79% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -1.26% | -0.78% | -1.67% | -2.21% to +0.59% | +1.28% | +1.70% | +0.79% |
| cycles, user | -3.31% | -1.62% | -4.66% | -6.53% to +1.20% | +3.44% | +4.89% | +1.67% |
| cycles, kernel | -0.31% | +0.12% | -0.62% | -1.42% to +0.98% | +0.31% | +0.62% | -0.12% |
| instructions, user | -1.25% | -1.25% | -1.26% | -1.26% to -1.25% | +1.27% | +1.27% | +1.27% |
| L1 instruction-cache misses, user | -3.64% | -3.05% | -4.27% | -8.14% to +3.71% | +3.79% | +4.49% | +3.17% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 15 | base-p10720 | head-p10720 | 33366 | 32899 | -1.44% | -2.84% to -0.19% | -5.55% | -0.32% | -1.26% | -3.59% |
| 3 | 18 | base-p5904 | head-p5904 | 33545 | 33253 | +0.28% | -2.51% to +1.40% | +0.52% | +0.18% | -1.25% | -3.88% |
| 6 | 19 | base-p16608 | head-p16608 | 33865 | 33239 | -1.72% | -5.06% to +1.71% | -4.18% | -0.96% | -1.25% | -4.93% |
| 7 | 13 | base-p26176 | head-p26176 | 33250 | 33176 | -0.18% | -3.58% to +1.67% | -1.09% | +0.46% | -1.25% | -1.51% |
| 10 | 12 | base-p15536 | head-p15536 | 32851 | 33211 | +0.59% | -3.90% to +2.79% | -0.65% | +0.98% | -1.25% | -0.58% |
| 11 | 23 | base-p26592 | head-p26592 | 33520 | 33098 | -1.20% | -3.08% to +1.63% | -4.66% | +0.17% | -1.26% | +0.79% |
| 14 | 6 | base-p21008 | head-p21008 | 32979 | 32948 | +0.07% | -3.37% to +2.79% | +1.07% | +0.15% | -1.25% | +2.27% |
| 15 | 20 | base-p31408 | head-p31408 | 33390 | 32884 | -2.21% | -8.20% to +1.06% | -4.33% | -1.02% | -1.26% | -3.43% |
| 18 | 14 | base-p36880 | head-p36880 | 33179 | 33213 | -1.02% | -3.10% to +2.06% | -3.32% | -0.09% | -1.25% | -3.33% |
| 19 | 24 | base-p37296 | head-p37296 | 32826 | 32808 | -0.41% | -2.08% to +2.77% | +0.03% | -0.42% | -1.25% | +3.71% |
| 22 | 8 | base-p5552 | head-p5552 | 33450 | 32681 | -1.87% | -6.00% to +3.31% | -4.14% | -1.42% | -1.26% | -4.27% |
| 23 | 16 | base-p21424 | head-p21424 | 32784 | 32625 | -0.77% | -2.02% to +6.60% | -1.38% | -0.30% | -1.25% | -0.78% |
| 26 | 5 | base-p10304 | head-p10304 | 33247 | 32645 | -1.69% | -4.12% to +0.30% | -3.07% | -0.79% | -1.26% | -4.70% |
| 27 | 22 | base-p15888 | head-p15888 | 32887 | 33364 | +0.16% | -1.30% to +3.25% | +1.20% | +0.12% | -1.25% | +1.67% |
| 30 | 9 | base-p20288 | head-p20288 | 33647 | 32898 | -1.74% | -3.92% to +2.03% | -3.07% | -0.93% | -1.26% | -4.11% |
| 31 | 21 | base-p1088 | head-p1088 | 33483 | 32791 | -1.98% | -5.25% to -0.43% | -6.22% | -0.65% | -1.25% | -7.71% |
| 34 | 25 | base-p11072 | head-p11072 | 33413 | 32977 | -1.34% | -2.57% to +2.65% | -5.54% | +0.41% | -1.26% | -3.31% |
| 35 | 3 | base-p25824 | head-p25824 | 33320 | 33026 | -1.05% | -3.45% to +0.88% | -5.21% | +0.23% | -1.25% | -3.70% |
| 38 | 11 | base-p736 | head-p736 | 33330 | 33252 | -0.77% | -2.83% to +1.65% | -1.13% | -0.62% | -1.25% | +0.62% |
| 39 | 2 | base-p15120 | head-p15120 | 33510 | 33137 | -0.78% | -3.57% to +4.41% | -1.62% | +0.38% | -1.25% | -5.11% |
| 42 | 17 | base-p36160 | head-p36160 | 32996 | 32879 | -1.45% | -7.99% to +1.81% | -5.53% | -0.40% | -1.26% | -5.66% |
| 43 | 10 | base-p30992 | head-p30992 | 33325 | 32895 | -1.67% | -2.14% to +2.56% | -3.31% | -0.80% | -1.25% | -5.15% |
| 46 | 26 | base-p21776 | head-p21776 | 33290 | 32732 | -1.77% | -4.68% to +3.11% | -5.27% | -0.60% | -1.25% | -3.70% |
| 47 | 4 | base-p40624 | head-p40624 | 33193 | 32747 | -1.23% | -3.59% to -0.06% | -2.58% | -0.67% | -1.25% | -3.05% |
| 50 | 7 | base-p35808 | head-p35808 | 33033 | 32909 | -1.29% | -2.23% to +0.33% | -5.22% | +0.08% | -1.26% | -5.84% |
| 51 | 1 | base-p320 | head-p320 | 33424 | 33017 | -1.76% | -4.15% to +4.81% | -6.53% | -0.09% | -1.25% | -8.14% |

## Code aligned beyond 16 bytes

`base`: 3339 input sections in `.text` (by alignment: 1: 162, 4: 46, 8: 24, 16: 3107), 0 aligned beyond 16 bytes.

`head`: 3576 input sections in `.text` (by alignment: 1: 164, 4: 59, 8: 24, 16: 3329), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

