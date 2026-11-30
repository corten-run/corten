# own-http1-ahead: `get` across placements, the gated run

Run 6605f37f-008b-4874-87ef-ef95f29fe620, plan sha256 c21a7bec2e21fa0df613e6dc605657e3823d10c296721a1c04a534923c4850d2, inputs sha256 78fbaa552e087bbf892b540743aea25e476813def7a074af09be7992c6edecdd (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base dfc2ea497a032de1af6b994f6e830e4d677376e9, head 91d438cabd0ddf846c4257a2c01bfcb6390caacb; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 30 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112903. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 20th smallest of the 30 placement medians and the lower bound the 11th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Bodyless GET /baseline11?a=1&b=2, one outstanding per connection, to a staged API route that parses typed query values and answers 3. It runs the changed connection's answer path without pipelining. Read only for the +1% margin, with no floor.

K = 30 is the smallest at which the sizing check passes from run 0d4c972d-3207-401c-a525-838a5f6ea6c4: normal 6540 failing draws of 200000, smoothed 9365 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-get, as recorded | 30 of 30 | -0.12% | +0.05% | -0.63% | |
| aa-get, labels swapped | | +0.13% | +0.64% | -0.05% | A/A: **resolved** |
| change-get | 30 of 30 | +0.12% | +0.44% | -0.26% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -2.33% to +3.72% (standard deviation 1.10%); the change's: -3.11% to +2.34%.

- The margin, `get`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.12% | +0.05% | -0.63% | -2.33% to +3.72% | +0.13% | +0.64% | -0.05% |
| cycles, user | -0.37% | +0.42% | -1.18% | -3.50% to +6.04% | +0.38% | +1.19% | -0.42% |
| cycles, kernel | -0.09% | +0.21% | -0.18% | -1.38% to +2.60% | +0.10% | +0.18% | -0.21% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.30% | +0.63% | -1.15% | -5.80% to +3.87% | +0.30% | +1.29% | -0.61% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 27 | base-p36576 | base-p31712 | 37160 | 37375 | +0.99% | -1.87% to +2.15% | +3.24% | -0.01% | -0.00% | +3.63% |
| 4 | 19 | base-p16608 | base-p6592 | 37284 | 37100 | -0.06% | -2.77% to +1.52% | +0.20% | -0.52% | -0.00% | -0.16% |
| 5 | 1 | base-p320 | base-p22848 | 37083 | 36875 | +0.56% | -2.52% to +1.41% | +2.18% | -0.12% | +0.00% | -3.70% |
| 8 | 23 | base-p26592 | base-p37584 | 36793 | 37463 | +0.53% | -1.03% to +4.45% | -0.27% | +0.63% | +0.00% | -4.91% |
| 9 | 18 | base-p5904 | base-p17280 | 36970 | 37229 | +0.02% | -4.02% to +5.22% | +1.97% | -0.87% | -0.00% | -0.02% |
| 12 | 21 | base-p1088 | base-p22096 | 36845 | 37353 | +0.43% | -2.25% to +2.57% | +0.29% | +0.61% | +0.00% | -0.37% |
| 13 | 16 | base-p21424 | base-p1840 | 36945 | 36861 | -0.85% | -4.30% to +3.47% | -1.18% | -0.46% | +0.00% | +2.77% |
| 16 | 5 | base-p10304 | base-p12880 | 36952 | 36634 | -1.00% | -6.34% to -0.38% | -2.91% | -0.67% | -0.00% | -0.60% |
| 17 | 26 | base-p21776 | base-p1440 | 37152 | 37035 | +0.80% | -7.72% to +4.33% | +0.85% | +0.24% | -0.00% | +0.83% |
| 20 | 20 | base-p31408 | base-p32768 | 36749 | 37156 | +1.30% | +0.81% to +4.83% | +3.28% | +0.35% | +0.00% | +3.87% |
| 21 | 25 | base-p11072 | base-p16224 | 37410 | 37560 | -0.13% | -3.19% to +3.48% | -0.53% | +0.24% | +0.00% | -1.15% |
| 24 | 9 | base-p20288 | base-p7008 | 36506 | 37076 | +1.29% | -1.28% to +3.13% | +3.75% | +0.32% | +0.00% | +2.08% |
| 25 | 6 | base-p21008 | base-p2192 | 36681 | 36698 | -0.24% | -0.85% to +1.26% | +1.14% | -0.22% | -0.00% | +2.92% |
| 28 | 28 | base-p6320 | base-p16928 | 36894 | 36916 | +0.06% | -2.42% to +1.49% | -0.48% | +0.08% | -0.00% | +2.94% |
| 29 | 30 | base-p31760 | base-p36528 | 37429 | 36954 | -2.33% | -3.50% to +0.84% | -3.32% | -1.38% | -0.00% | -1.28% |
| 32 | 29 | base-p16960 | base-p6256 | 36870 | 36724 | -1.00% | -2.58% to +0.56% | -2.85% | -0.17% | -0.00% | +0.64% |
| 33 | 11 | base-p736 | base-p22496 | 37564 | 37159 | -0.63% | -8.40% to +3.46% | -2.23% | +0.30% | -0.00% | +0.41% |
| 36 | 2 | base-p15120 | base-p12160 | 36857 | 36758 | -0.87% | -3.30% to +3.22% | -1.22% | -0.69% | -0.00% | -2.55% |
| 37 | 4 | base-p40624 | base-p27648 | 36721 | 37243 | +1.42% | -2.31% to +8.86% | +2.42% | +0.21% | +0.00% | -2.14% |
| 40 | 7 | base-p35808 | base-p32464 | 37530 | 38513 | +3.72% | -6.95% to +15.70% | +6.04% | +2.60% | +0.00% | -5.08% |
| 41 | 13 | base-p26176 | base-p38000 | 37225 | 37485 | -0.44% | -3.67% to +2.89% | -0.88% | -0.53% | -0.00% | +0.63% |
| 44 | 10 | base-p30992 | base-p33184 | 36666 | 36836 | +0.05% | -4.13% to +3.15% | +0.89% | -0.07% | -0.00% | +2.31% |
| 45 | 12 | base-p15536 | base-p11808 | 37509 | 36970 | -0.71% | -5.08% to +2.56% | -1.82% | -0.13% | +0.00% | -0.68% |
| 48 | 22 | base-p15888 | base-p11408 | 36700 | 36743 | -0.11% | -2.75% to +3.32% | -1.62% | +0.61% | -0.00% | -1.01% |
| 49 | 14 | base-p36880 | base-p27312 | 36758 | 36845 | -0.63% | -1.38% to +1.72% | -2.02% | +0.30% | -0.00% | -5.28% |
| 52 | 15 | base-p10720 | base-p12528 | 37373 | 36913 | -0.83% | -3.84% to +10.93% | -3.50% | +0.03% | +0.00% | -5.80% |
| 53 | 24 | base-p37296 | base-p26896 | 36964 | 36504 | -1.04% | -3.02% to +21.27% | -2.57% | -0.24% | +0.00% | -0.22% |
| 56 | 3 | base-p25824 | base-p38336 | 36789 | 36799 | +0.03% | -7.02% to +5.80% | +0.42% | -0.13% | +0.00% | -3.70% |
| 57 | 17 | base-p36160 | base-p32064 | 36930 | 36777 | -0.37% | -3.08% to +1.27% | -0.84% | -0.18% | -0.00% | -1.33% |
| 60 | 8 | base-p5552 | base-p17680 | 37378 | 36917 | -0.92% | -2.96% to +1.63% | -0.09% | -0.64% | -0.00% | +0.79% |

## change-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.12% | +0.44% | -0.26% | -3.11% to +2.34% | -0.12% | +0.26% | -0.43% |
| cycles, user | +0.41% | +1.71% | -0.44% | -4.51% to +4.80% | -0.40% | +0.45% | -1.68% |
| cycles, kernel | -0.10% | +0.11% | -0.46% | -2.39% to +0.97% | +0.11% | +0.47% | -0.11% |
| instructions, user | +0.06% | +0.06% | +0.05% | +0.05% to +0.06% | -0.06% | -0.05% | -0.06% |
| L1 instruction-cache misses, user | +1.17% | +2.15% | +0.27% | -3.06% to +6.25% | -1.15% | -0.27% | -2.10% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 27 | base-p36576 | head-p36576 | 36724 | 36445 | -0.84% | -3.64% to +3.40% | -2.11% | -0.06% | +0.05% | +2.05% |
| 3 | 19 | base-p16608 | head-p16608 | 37515 | 37009 | +0.11% | -5.69% to +3.33% | -0.34% | +0.32% | +0.05% | +1.63% |
| 6 | 1 | base-p320 | head-p320 | 36695 | 37037 | +0.42% | -4.97% to +4.18% | +1.32% | -0.07% | +0.06% | +4.11% |
| 7 | 23 | base-p26592 | head-p26592 | 37185 | 37601 | +0.35% | -3.96% to +3.66% | +0.54% | -0.34% | +0.06% | +2.89% |
| 10 | 18 | base-p5904 | head-p5904 | 36792 | 36918 | +1.07% | -8.74% to +4.28% | +3.17% | +0.11% | +0.06% | +4.37% |
| 11 | 21 | base-p1088 | head-p1088 | 36980 | 36762 | -1.31% | -8.63% to +1.63% | -3.68% | -0.52% | +0.05% | +0.78% |
| 14 | 16 | base-p21424 | head-p21424 | 36826 | 36928 | -1.47% | -2.54% to +4.35% | -0.88% | -0.70% | +0.06% | +0.92% |
| 15 | 5 | base-p10304 | head-p10304 | 37252 | 36505 | -1.68% | -8.64% to +0.39% | -3.45% | -0.85% | +0.05% | -3.06% |
| 18 | 26 | base-p21776 | head-p21776 | 37854 | 36570 | -3.11% | -8.71% to -0.22% | -4.51% | -2.39% | +0.05% | -1.26% |
| 19 | 20 | base-p31408 | head-p31408 | 36795 | 36790 | -0.53% | -2.59% to +2.99% | +0.19% | -0.49% | +0.05% | -0.75% |
| 22 | 25 | base-p11072 | head-p11072 | 36943 | 36601 | -1.04% | -2.40% to +2.93% | -2.08% | -0.45% | +0.05% | +4.59% |
| 23 | 9 | base-p20288 | head-p20288 | 36556 | 36787 | +0.41% | -2.22% to +8.63% | +0.41% | +0.31% | +0.06% | +6.25% |
| 26 | 6 | base-p21008 | head-p21008 | 36372 | 36903 | +1.79% | +0.44% to +2.93% | +3.25% | +0.95% | +0.06% | +0.27% |
| 27 | 28 | base-p6320 | head-p6320 | 37039 | 36594 | -0.06% | -2.25% to +1.78% | -0.44% | -0.40% | +0.06% | +1.03% |
| 30 | 30 | base-p31760 | head-p31760 | 36838 | 37285 | +1.04% | -2.49% to +6.51% | +2.54% | -0.53% | +0.05% | -2.74% |
| 31 | 29 | base-p16960 | head-p16960 | 37066 | 37367 | +0.13% | -3.16% to +3.37% | +0.59% | +0.14% | +0.05% | +1.18% |
| 34 | 11 | base-p736 | head-p736 | 37207 | 36998 | -0.13% | -7.18% to +1.59% | -2.05% | +0.60% | +0.05% | +4.41% |
| 35 | 2 | base-p15120 | head-p15120 | 36867 | 37077 | +1.07% | -2.36% to +2.41% | +2.94% | -0.46% | +0.05% | +1.43% |
| 38 | 4 | base-p40624 | head-p40624 | 36915 | 36784 | -0.08% | -8.99% to +3.79% | -0.04% | -0.10% | +0.06% | -2.13% |
| 39 | 7 | base-p35808 | head-p35808 | 37091 | 37280 | -0.60% | -3.86% to +4.48% | -0.51% | -0.52% | +0.06% | +2.15% |
| 42 | 13 | base-p26176 | head-p26176 | 37083 | 37141 | +0.44% | -3.53% to +3.10% | +1.71% | -0.11% | +0.06% | +4.68% |
| 43 | 10 | base-p30992 | head-p30992 | 36863 | 37487 | +1.28% | -3.87% to +4.99% | +2.24% | +0.72% | +0.05% | +2.80% |
| 46 | 12 | base-p15536 | head-p15536 | 36314 | 37084 | +2.34% | -3.73% to +3.65% | +4.80% | +0.97% | +0.06% | +4.37% |
| 47 | 22 | base-p15888 | head-p15888 | 36425 | 36991 | +1.94% | -1.55% to +3.19% | +4.13% | +0.81% | +0.06% | +3.59% |
| 50 | 14 | base-p36880 | head-p36880 | 36408 | 37056 | +1.77% | -1.98% to +3.48% | +4.29% | +0.17% | +0.06% | +0.01% |
| 51 | 15 | base-p10720 | head-p10720 | 37236 | 37217 | -0.26% | -4.50% to +1.72% | +0.41% | -0.57% | +0.06% | -1.03% |
| 54 | 24 | base-p37296 | head-p37296 | 36486 | 36986 | +0.80% | -1.01% to +7.54% | +2.11% | +0.76% | +0.06% | -1.52% |
| 55 | 3 | base-p25824 | head-p25824 | 36787 | 37245 | +1.08% | -1.02% to +4.15% | +4.17% | +0.00% | +0.06% | +1.15% |
| 58 | 17 | base-p36160 | head-p36160 | 37161 | 36392 | -2.00% | -3.89% to +3.51% | -2.92% | -1.26% | +0.05% | -2.48% |
| 59 | 8 | base-p5552 | head-p5552 | 37040 | 36780 | -0.94% | -3.51% to +7.09% | -1.68% | -0.95% | +0.06% | -1.43% |

## Code aligned beyond 16 bytes

`base`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

`head`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

