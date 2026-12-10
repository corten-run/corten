# trend-2026-12-10: `unstaged` across placements, the gated run

Run 531f67bf-4258-46de-a2b7-ba6d0f71a03a, plan sha256 5350b5821aa9ed1f7c8d3a3639b6104d788a6fb5285e003c2f7f8f9575210026, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 124aafa8c937672c9bdc8f856751e51b8bb8a7ec, head 940e4df7f97254624cc2f5b06c687a49f13ae02f; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.117+deb13-amd64. K = 37 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121002. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 24th smallest of the 37 placement medians and the lower bound the 14th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 37 is the smallest at which the sizing check passes from run b5b5f41c-b19e-4789-ae9c-9870bf7f8bbc: normal 8561 failing draws of 200000, smoothed 8635 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 37 of 37 | +0.16% | +0.48% | +0.00% | |
| aa-unstaged, labels swapped | | -0.16% | -0.00% | -0.47% | A/A: **resolved** |
| change-unstaged | 37 of 37 | -8.38% | -8.12% | -8.74% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -2.57% to +2.89% (standard deviation 1.28%); the change's: -10.58% to -5.04%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.16% | +0.48% | +0.00% | -2.57% to +2.89% | -0.16% | -0.00% | -0.47% |
| cycles, user | -0.19% | +0.47% | -0.47% | -2.87% to +3.77% | +0.20% | +0.47% | -0.46% |
| cycles, kernel | +0.22% | +0.48% | -0.26% | -2.77% to +3.37% | -0.21% | +0.26% | -0.48% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.14% | +0.64% | -1.38% | -5.35% to +6.22% | +0.14% | +1.42% | -0.60% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 21 | base-p1088 | base-p22096 | 25107 | 24948 | -0.49% | -3.61% to +0.42% | -0.14% | -0.65% | -0.00% | +0.31% |
| 4 | 16 | base-p21424 | base-p1840 | 24557 | 24715 | +0.97% | -5.01% to +5.66% | +2.32% | +0.48% | -0.00% | -0.39% |
| 5 | 22 | base-p15888 | base-p11408 | 24846 | 24990 | +0.24% | -2.37% to +2.90% | +1.06% | -0.08% | -0.00% | +2.41% |
| 8 | 11 | base-p736 | base-p22496 | 25560 | 25031 | -1.47% | -5.29% to +2.01% | -2.09% | -1.25% | -0.00% | -1.72% |
| 9 | 28 | base-p6320 | base-p16928 | 24827 | 25160 | +2.89% | -3.16% to +4.62% | +1.07% | +3.37% | +0.00% | -5.35% |
| 12 | 31 | base-p1504 | base-p20528 | 25538 | 24982 | -2.57% | -5.31% to +3.44% | -0.92% | -2.77% | -0.00% | -1.38% |
| 13 | 15 | base-p10720 | base-p12528 | 25691 | 25019 | -2.30% | -4.06% to +1.14% | -1.37% | -1.88% | -0.00% | -0.47% |
| 16 | 32 | base-p16304 | base-p12080 | 25062 | 24546 | -2.18% | -4.06% to +1.04% | -2.87% | -1.80% | -0.00% | -2.85% |
| 17 | 27 | base-p36576 | base-p31712 | 24904 | 24949 | +1.94% | -2.41% to +9.40% | -0.13% | +2.19% | +0.00% | +2.03% |
| 20 | 29 | base-p16960 | base-p6256 | 25202 | 25122 | -0.36% | -2.43% to +4.90% | -0.36% | +0.41% | -0.00% | -0.14% |
| 21 | 23 | base-p26592 | base-p37584 | 25144 | 25212 | +0.20% | -4.80% to +3.46% | -0.35% | +0.66% | +0.00% | +2.26% |
| 24 | 34 | base-p37648 | base-p27008 | 25523 | 25149 | -0.99% | -5.84% to +2.07% | -1.14% | -1.31% | -0.00% | +0.83% |
| 25 | 1 | base-p320 | base-p22848 | 25050 | 25102 | +0.18% | -2.77% to +4.51% | -0.11% | +0.33% | +0.00% | +0.21% |
| 28 | 17 | base-p36160 | base-p32064 | 25164 | 25433 | +0.93% | -2.18% to +4.51% | +1.19% | +0.03% | +0.00% | +0.90% |
| 29 | 19 | base-p16608 | base-p6592 | 24651 | 25185 | +1.39% | -1.46% to +6.20% | +3.77% | +0.37% | +0.00% | +6.22% |
| 32 | 33 | base-p26944 | base-p39424 | 25225 | 25230 | +0.03% | -5.89% to +3.55% | +1.40% | -0.50% | -0.00% | +0.11% |
| 33 | 20 | base-p31408 | base-p32768 | 24919 | 25083 | +0.02% | -3.26% to +1.16% | -0.26% | -0.26% | -0.00% | -3.69% |
| 36 | 25 | base-p11072 | base-p16224 | 24863 | 25170 | +1.11% | -1.01% to +3.55% | +0.47% | +1.55% | +0.00% | -4.16% |
| 37 | 18 | base-p5904 | base-p17280 | 25380 | 25315 | +0.29% | -2.24% to +1.34% | -0.47% | +0.54% | +0.00% | +3.86% |
| 40 | 7 | base-p35808 | base-p32464 | 24699 | 24797 | +0.04% | -2.87% to +6.11% | -2.24% | +1.57% | -0.00% | -1.84% |
| 41 | 36 | base-p22192 | base-p832 | 25018 | 25379 | +0.87% | -3.25% to +3.93% | +0.80% | +0.52% | +0.00% | +1.65% |
| 44 | 8 | base-p5552 | base-p17680 | 25039 | 25324 | +2.19% | -3.66% to +4.00% | +0.45% | +2.86% | -0.00% | -2.58% |
| 45 | 10 | base-p30992 | base-p33184 | 25358 | 25404 | +0.11% | -4.94% to +3.17% | +1.06% | -0.30% | +0.00% | -4.67% |
| 48 | 3 | base-p25824 | base-p38336 | 25610 | 25699 | +0.00% | -2.57% to +3.90% | +0.58% | +0.22% | +0.00% | +3.48% |
| 49 | 6 | base-p21008 | base-p2192 | 25608 | 25094 | -1.75% | -4.86% to -0.84% | -1.86% | -1.82% | -0.00% | -0.27% |
| 52 | 12 | base-p15536 | base-p11808 | 25265 | 24884 | -1.24% | -6.35% to +4.34% | -0.31% | -0.70% | -0.00% | -4.84% |
| 53 | 4 | base-p40624 | base-p27648 | 25162 | 25144 | +0.81% | -4.72% to +2.18% | +2.21% | +0.01% | -0.00% | +3.68% |
| 56 | 26 | base-p21776 | base-p1440 | 25119 | 25079 | +0.55% | -5.58% to +5.18% | -0.70% | +1.02% | +0.00% | +0.64% |
| 57 | 13 | base-p26176 | base-p38000 | 25621 | 25332 | -0.62% | -2.85% to +1.94% | -1.20% | -0.83% | -0.00% | -4.57% |
| 60 | 9 | base-p20288 | base-p7008 | 25161 | 25351 | +0.48% | -2.62% to +5.30% | +3.64% | -0.93% | -0.00% | -1.54% |
| 61 | 2 | base-p15120 | base-p12160 | 25116 | 25264 | -0.24% | -2.94% to +1.56% | -1.77% | +0.56% | +0.00% | +0.07% |
| 64 | 35 | base-p11488 | base-p14400 | 25388 | 25300 | -0.88% | -4.30% to +3.92% | -0.19% | -0.83% | -0.00% | +2.76% |
| 65 | 5 | base-p10304 | base-p12880 | 24660 | 25164 | +1.87% | -1.67% to +4.71% | +0.81% | +3.15% | +0.00% | -2.15% |
| 68 | 14 | base-p36880 | base-p27312 | 24785 | 25430 | +2.24% | -2.51% to +4.35% | +2.15% | +2.13% | +0.00% | +4.67% |
| 69 | 37 | base-p32832 | base-p29200 | 25114 | 25171 | +0.84% | -2.15% to +4.72% | -0.78% | +1.22% | -0.00% | -1.25% |
| 72 | 30 | base-p31760 | base-p36528 | 25176 | 25221 | +0.16% | -3.10% to +1.13% | -1.45% | +0.45% | -0.00% | -2.07% |
| 73 | 24 | base-p37296 | base-p26896 | 25476 | 25592 | -0.50% | -2.85% to +2.95% | -1.15% | +0.18% | -0.00% | +1.65% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -8.38% | -8.12% | -8.74% | -10.58% to -5.04% | +9.15% | +9.58% | +8.85% |
| cycles, user | -15.46% | -14.68% | -15.90% | -19.58% to -10.63% | +18.29% | +18.91% | +17.21% |
| cycles, kernel | -6.07% | -5.69% | -6.35% | -8.09% to -2.90% | +6.47% | +6.78% | +6.03% |
| instructions, user | -16.08% | -16.08% | -16.08% | -16.08% to -16.06% | +19.16% | +19.16% | +19.16% |
| L1 instruction-cache misses, user | -18.95% | -18.47% | -19.48% | -22.25% to -14.97% | +23.38% | +24.21% | +22.66% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 21 | base-p1088 | head-p1088 | 25353 | 23028 | -8.38% | -11.12% to -7.27% | -15.37% | -6.07% | -16.08% | -18.03% |
| 3 | 16 | base-p21424 | head-p21424 | 25196 | 22948 | -8.63% | -12.95% to -7.44% | -16.50% | -6.35% | -16.08% | -19.89% |
| 6 | 22 | base-p15888 | head-p15888 | 24819 | 22856 | -7.80% | -11.13% to -4.44% | -14.97% | -5.68% | -16.08% | -14.97% |
| 7 | 11 | base-p736 | head-p736 | 25651 | 22837 | -10.04% | -11.70% to -7.96% | -18.22% | -7.33% | -16.08% | -18.95% |
| 10 | 28 | base-p6320 | head-p6320 | 25267 | 23246 | -8.95% | -17.86% to -5.44% | -14.57% | -6.75% | -16.08% | -20.92% |
| 11 | 31 | base-p1504 | head-p1504 | 25508 | 23462 | -8.18% | -10.75% to -6.10% | -13.73% | -6.56% | -16.08% | -20.71% |
| 14 | 15 | base-p10720 | head-p10720 | 25424 | 23208 | -8.18% | -10.64% to -6.53% | -16.02% | -5.64% | -16.07% | -17.12% |
| 15 | 32 | base-p16304 | head-p16304 | 25033 | 22736 | -9.33% | -11.18% to -5.30% | -13.96% | -7.85% | -16.08% | -19.48% |
| 18 | 27 | base-p36576 | head-p36576 | 24978 | 23360 | -7.44% | -9.03% to -4.20% | -12.08% | -5.30% | -16.08% | -18.51% |
| 19 | 29 | base-p16960 | head-p16960 | 24912 | 22941 | -8.12% | -12.38% to -4.08% | -15.95% | -5.19% | -16.08% | -19.06% |
| 22 | 23 | base-p26592 | head-p26592 | 25225 | 22874 | -8.74% | -11.58% to -5.51% | -15.46% | -6.54% | -16.08% | -17.51% |
| 23 | 34 | base-p37648 | head-p37648 | 25246 | 22959 | -8.67% | -11.04% to -7.58% | -14.81% | -6.04% | -16.06% | -20.04% |
| 26 | 1 | base-p320 | head-p320 | 25294 | 22983 | -8.77% | -12.30% to -6.43% | -16.13% | -6.20% | -16.07% | -17.09% |
| 27 | 17 | base-p36160 | head-p36160 | 24912 | 22862 | -7.55% | -12.58% to -2.71% | -15.68% | -5.15% | -16.08% | -18.47% |
| 30 | 19 | base-p16608 | head-p16608 | 24526 | 22945 | -6.98% | -8.56% to -2.85% | -12.68% | -5.23% | -16.07% | -17.52% |
| 31 | 33 | base-p26944 | head-p26944 | 25185 | 23049 | -8.48% | -10.59% to -6.99% | -15.52% | -6.64% | -16.08% | -18.77% |
| 34 | 20 | base-p31408 | head-p31408 | 25097 | 23012 | -8.42% | -9.83% to -4.89% | -16.14% | -5.69% | -16.08% | -20.08% |
| 35 | 25 | base-p11072 | head-p11072 | 25267 | 22837 | -9.92% | -10.62% to -7.12% | -16.99% | -7.36% | -16.07% | -19.69% |
| 38 | 18 | base-p5904 | head-p5904 | 25118 | 23071 | -8.77% | -9.43% to -6.84% | -15.88% | -6.15% | -16.08% | -19.08% |
| 39 | 7 | base-p35808 | head-p35808 | 25047 | 23078 | -7.79% | -9.16% to -4.88% | -14.81% | -5.37% | -16.08% | -18.58% |
| 42 | 36 | base-p22192 | head-p22192 | 25818 | 27762 | -5.04% | -12.01% to +31.57% | -10.63% | -2.90% | -16.08% | -18.24% |
| 43 | 8 | base-p5552 | head-p5552 | 25186 | 22834 | -9.53% | -13.51% to -5.61% | -13.99% | -6.97% | -16.07% | -21.63% |
| 46 | 10 | base-p30992 | head-p30992 | 25142 | 23174 | -8.08% | -10.84% to -5.54% | -13.60% | -6.07% | -16.08% | -16.72% |
| 47 | 3 | base-p25824 | head-p25824 | 25121 | 22919 | -8.26% | -12.83% to -6.95% | -14.68% | -6.25% | -16.06% | -19.13% |
| 50 | 6 | base-p21008 | head-p21008 | 25111 | 22894 | -9.26% | -11.10% to -6.22% | -16.37% | -6.59% | -16.07% | -19.93% |
| 51 | 12 | base-p15536 | head-p15536 | 25546 | 23082 | -9.78% | -11.12% to -8.40% | -16.74% | -7.11% | -16.08% | -22.25% |
| 54 | 4 | base-p40624 | head-p40624 | 25343 | 23264 | -7.29% | -11.13% to -5.28% | -11.46% | -5.82% | -16.08% | -15.61% |
| 55 | 26 | base-p21776 | head-p21776 | 25544 | 23535 | -7.99% | -9.36% to -6.08% | -12.29% | -5.67% | -16.08% | -16.66% |
| 58 | 13 | base-p26176 | head-p26176 | 25398 | 23329 | -7.97% | -10.96% to -2.00% | -16.63% | -4.82% | -16.08% | -20.04% |
| 59 | 9 | base-p20288 | head-p20288 | 24946 | 22975 | -7.91% | -9.20% to -4.80% | -14.31% | -5.60% | -16.08% | -18.97% |
| 62 | 2 | base-p15120 | head-p15120 | 25039 | 23072 | -7.61% | -11.18% to -6.34% | -15.71% | -4.77% | -16.08% | -18.76% |
| 63 | 35 | base-p11488 | head-p11488 | 25449 | 22831 | -10.28% | -12.75% to -8.59% | -19.58% | -6.69% | -16.08% | -20.04% |
| 66 | 5 | base-p10304 | head-p10304 | 25360 | 23080 | -9.00% | -11.18% to -4.85% | -15.90% | -6.53% | -16.08% | -18.43% |
| 67 | 14 | base-p36880 | head-p36880 | 24964 | 23048 | -6.87% | -10.95% to -3.47% | -12.37% | -5.00% | -16.08% | -15.35% |
| 70 | 37 | base-p32832 | head-p32832 | 25504 | 22930 | -10.58% | -12.45% to -6.10% | -16.36% | -8.09% | -16.08% | -20.69% |
| 71 | 30 | base-p31760 | head-p31760 | 25291 | 23050 | -8.87% | -10.35% to -6.75% | -16.16% | -6.24% | -16.08% | -21.82% |
| 74 | 24 | base-p37296 | head-p37296 | 24968 | 22970 | -8.24% | -13.64% to -6.45% | -14.65% | -5.80% | -16.07% | -17.45% |

## Code aligned beyond 16 bytes

`base`: 3339 input sections in `.text` (by alignment: 1: 162, 4: 46, 8: 24, 16: 3107), 0 aligned beyond 16 bytes.

`head`: 3584 input sections in `.text` (by alignment: 1: 164, 4: 61, 8: 25, 16: 3334), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

