# own-http1-ahead-2: `page` across placements, the gated run

Run 12cf4ac7-e297-42ca-9b47-7932beb88c93, plan sha256 1cfbf9f90e45a280e8b72d99206ad941c36f3d2ea2612cd3c4ecc76312e34a2f, inputs sha256 78fbaa552e087bbf892b540743aea25e476813def7a074af09be7992c6edecdd (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base dfc2ea497a032de1af6b994f6e830e4d677376e9, head 91d438cabd0ddf846c4257a2c01bfcb6390caacb; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 28 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112926. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 19th smallest of the 28 placement medians and the lower bound the 10th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Bodyless GET /page, one outstanding per connection, to a staged page with an uncompressed answer of about 12 KB. It runs the changed connection's answer path with rendering and a longer response. Read only for the +1% margin, with no floor.

K = 28 is the smallest at which the sizing check passes from run d1836822-9e94-493c-847a-d7aa04cd13e3: smoothed 8786 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-page, as recorded | 28 of 28 | +0.07% | +0.73% | -0.32% | |
| aa-page, labels swapped | | -0.07% | +0.32% | -0.72% | A/A: **resolved** |
| change-page | 28 of 28 | -0.06% | +0.62% | -0.39% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -2.76% to +2.07% (standard deviation 1.20%); the change's: -2.26% to +1.95%.

- The margin, `page`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-page: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.07% | +0.73% | -0.32% | -2.76% to +2.07% | -0.07% | +0.32% | -0.72% |
| cycles, user | -0.20% | +1.04% | -0.86% | -3.46% to +3.98% | +0.21% | +0.87% | -1.03% |
| cycles, kernel | +0.31% | +0.56% | -0.15% | -1.88% to +1.81% | -0.31% | +0.15% | -0.55% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.23% | +1.97% | -0.71% | -4.91% to +4.12% | -0.22% | +0.77% | -1.84% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 2 | base-p15120 | base-p12160 | 54490 | 54849 | +0.47% | -1.11% to +2.34% | +0.70% | -0.06% | -0.00% | -1.13% |
| 4 | 1 | base-p320 | base-p22848 | 54486 | 55538 | +2.07% | -2.28% to +5.20% | +2.97% | +1.81% | +0.00% | +3.61% |
| 5 | 26 | base-p21776 | base-p1440 | 55104 | 55207 | +0.48% | -3.20% to +2.20% | -0.75% | +0.75% | +0.00% | -0.81% |
| 8 | 22 | base-p15888 | base-p11408 | 54775 | 54137 | -1.45% | -6.36% to +0.71% | -2.54% | -0.64% | -0.00% | -3.67% |
| 9 | 28 | base-p6320 | base-p16928 | 54959 | 53938 | -2.00% | -2.80% to -0.50% | -3.46% | -0.87% | -0.00% | -4.04% |
| 12 | 20 | base-p31408 | base-p32768 | 54831 | 55277 | +1.32% | -1.53% to +5.11% | +3.98% | -0.17% | +0.00% | -1.54% |
| 13 | 27 | base-p36576 | base-p31712 | 54391 | 54616 | -0.19% | -2.88% to +1.64% | -1.41% | +0.55% | -0.00% | +0.14% |
| 16 | 5 | base-p10304 | base-p12880 | 55042 | 54604 | -1.00% | -3.29% to +2.62% | -0.51% | -1.16% | -0.00% | -0.71% |
| 17 | 21 | base-p1088 | base-p22096 | 54669 | 54985 | -0.05% | -7.97% to +3.65% | -0.86% | +0.56% | -0.00% | +0.99% |
| 20 | 8 | base-p5552 | base-p17680 | 55113 | 55122 | -0.83% | -2.13% to +2.72% | -0.70% | -0.77% | +0.00% | -0.80% |
| 21 | 3 | base-p25824 | base-p38336 | 54609 | 55176 | +1.16% | -0.30% to +3.27% | +2.34% | +0.37% | +0.00% | +2.00% |
| 24 | 23 | base-p26592 | base-p37584 | 53979 | 54762 | +0.73% | -0.16% to +2.93% | +0.80% | +0.63% | +0.00% | +2.87% |
| 25 | 10 | base-p30992 | base-p33184 | 55571 | 55353 | -1.21% | -3.00% to +8.81% | -1.24% | -1.01% | +0.00% | -4.91% |
| 28 | 11 | base-p736 | base-p22496 | 54052 | 54858 | +1.49% | -3.37% to +7.68% | +3.16% | +0.74% | +0.00% | +3.39% |
| 29 | 13 | base-p26176 | base-p38000 | 54544 | 55009 | +1.22% | -1.65% to +4.62% | +1.27% | +1.01% | +0.00% | +3.14% |
| 32 | 17 | base-p36160 | base-p32064 | 55503 | 54554 | -2.76% | -4.96% to +1.46% | -2.86% | -1.88% | -0.00% | -0.77% |
| 33 | 14 | base-p36880 | base-p27312 | 54328 | 54913 | +0.72% | -3.10% to +2.25% | +1.45% | +0.31% | -0.00% | -0.54% |
| 36 | 15 | base-p10720 | base-p12528 | 55450 | 55607 | +0.19% | -2.82% to +3.75% | +0.10% | +0.31% | +0.00% | +3.17% |
| 37 | 18 | base-p5904 | base-p17280 | 54685 | 54687 | -0.59% | -2.06% to +3.43% | +0.15% | -0.44% | -0.00% | -3.35% |
| 40 | 4 | base-p40624 | base-p27648 | 54669 | 55482 | +1.57% | -6.42% to +6.40% | +1.98% | +1.34% | +0.00% | +1.97% |
| 41 | 24 | base-p37296 | base-p26896 | 55433 | 55698 | +0.91% | -4.23% to +6.35% | +1.04% | +0.78% | +0.00% | +0.21% |
| 44 | 7 | base-p35808 | base-p32464 | 54510 | 54653 | +1.41% | -2.61% to +3.47% | +1.33% | +0.56% | +0.00% | +2.72% |
| 45 | 9 | base-p20288 | base-p7008 | 54911 | 54869 | -0.05% | -2.37% to +5.64% | -1.33% | +0.08% | -0.00% | +4.12% |
| 48 | 6 | base-p21008 | base-p2192 | 53871 | 54397 | +1.11% | -2.88% to +2.97% | +2.22% | +0.34% | +0.00% | +0.68% |
| 49 | 12 | base-p15536 | base-p11808 | 54559 | 54690 | -0.80% | -5.59% to +2.32% | -1.71% | -0.28% | -0.00% | +0.01% |
| 52 | 19 | base-p16608 | base-p6592 | 55002 | 54750 | -0.23% | -4.93% to +1.45% | -1.68% | +0.89% | -0.00% | +0.30% |
| 53 | 25 | base-p11072 | base-p16224 | 55768 | 55857 | -1.39% | -2.10% to +2.07% | -1.73% | -0.15% | +0.00% | +3.85% |
| 56 | 16 | base-p21424 | base-p1840 | 54864 | 55010 | -0.32% | -2.62% to +3.64% | -0.64% | -0.12% | -0.00% | +0.25% |

## change-page: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.06% | +0.62% | -0.39% | -2.26% to +1.95% | +0.06% | +0.40% | -0.61% |
| cycles, user | +0.31% | +0.98% | -0.78% | -4.13% to +2.54% | -0.30% | +0.78% | -0.96% |
| cycles, kernel | +0.05% | +0.21% | -0.58% | -1.55% to +1.17% | -0.05% | +0.58% | -0.21% |
| instructions, user | +0.02% | +0.02% | +0.02% | +0.02% to +0.02% | -0.02% | -0.02% | -0.02% |
| L1 instruction-cache misses, user | +0.39% | +0.76% | -1.04% | -5.79% to +5.36% | -0.38% | +1.06% | -0.76% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 2 | base-p15120 | head-p15120 | 54455 | 54756 | +0.45% | -6.52% to +4.70% | +2.22% | -0.71% | +0.02% | +0.49% |
| 3 | 1 | base-p320 | head-p320 | 55856 | 54067 | -2.26% | -4.25% to +3.65% | -3.47% | -1.55% | +0.02% | +4.57% |
| 6 | 26 | base-p21776 | head-p21776 | 55435 | 55759 | +0.37% | -1.33% to +7.25% | +0.12% | +1.02% | +0.02% | -0.32% |
| 7 | 22 | base-p15888 | head-p15888 | 55984 | 54830 | -2.05% | -3.70% to +0.83% | -4.13% | -0.99% | +0.02% | -3.84% |
| 10 | 28 | base-p6320 | head-p6320 | 54920 | 54942 | +0.04% | -2.08% to +4.13% | +0.03% | +0.71% | +0.02% | -0.35% |
| 11 | 20 | base-p31408 | head-p31408 | 55003 | 55338 | +0.86% | -3.48% to +7.05% | +1.58% | +0.39% | +0.02% | -1.75% |
| 14 | 27 | base-p36576 | head-p36576 | 55596 | 54955 | -1.05% | -5.28% to +2.66% | -2.46% | -0.58% | +0.02% | +1.42% |
| 15 | 5 | base-p10304 | head-p10304 | 55138 | 55703 | +0.62% | -3.38% to +2.92% | +0.83% | +0.26% | +0.02% | +0.61% |
| 18 | 21 | base-p1088 | head-p1088 | 54557 | 55087 | +1.95% | -1.31% to +3.12% | +2.10% | +1.17% | +0.02% | +5.36% |
| 19 | 8 | base-p5552 | head-p5552 | 54875 | 55228 | +0.62% | -1.95% to +2.75% | +1.50% | +0.21% | +0.02% | +1.10% |
| 22 | 3 | base-p25824 | head-p25824 | 54741 | 54601 | -0.17% | -4.13% to +2.52% | -0.74% | +0.15% | +0.02% | +0.29% |
| 23 | 23 | base-p26592 | head-p26592 | 54876 | 55099 | +0.76% | -2.11% to +4.92% | +1.98% | +0.07% | +0.02% | +3.42% |
| 26 | 10 | base-p30992 | head-p30992 | 55063 | 55105 | -0.26% | -3.90% to +3.54% | +1.81% | -0.78% | +0.02% | -2.47% |
| 27 | 11 | base-p736 | head-p736 | 54540 | 54812 | +1.28% | -4.74% to +7.70% | +2.54% | +0.45% | +0.02% | -0.93% |
| 30 | 13 | base-p26176 | head-p26176 | 54637 | 54204 | -0.37% | -3.67% to +1.39% | +0.18% | -0.98% | +0.02% | +1.76% |
| 31 | 17 | base-p36160 | head-p36160 | 55492 | 54553 | -1.10% | -3.36% to +0.20% | -1.71% | -0.90% | +0.02% | +0.48% |
| 34 | 14 | base-p36880 | head-p36880 | 54876 | 55000 | +0.83% | -2.71% to +2.47% | +0.44% | +0.85% | +0.02% | -1.04% |
| 35 | 15 | base-p10720 | head-p10720 | 54930 | 54350 | -1.59% | -2.71% to +1.32% | -2.82% | -0.90% | +0.02% | -5.79% |
| 38 | 18 | base-p5904 | head-p5904 | 54574 | 54487 | -1.01% | -5.43% to +2.45% | -1.43% | -0.67% | +0.02% | -4.66% |
| 39 | 4 | base-p40624 | head-p40624 | 55236 | 55628 | +0.65% | -2.14% to +4.62% | +0.98% | +0.53% | +0.02% | +0.50% |
| 42 | 24 | base-p37296 | head-p37296 | 55040 | 55371 | -0.33% | -1.27% to +2.41% | +0.52% | -0.43% | +0.02% | -3.32% |
| 43 | 7 | base-p35808 | head-p35808 | 55215 | 55390 | -0.39% | -3.60% to +3.86% | -1.30% | -0.02% | +0.02% | -2.61% |
| 46 | 9 | base-p20288 | head-p20288 | 55769 | 55058 | -1.13% | -6.44% to +3.87% | -1.64% | -0.53% | +0.02% | +4.72% |
| 47 | 6 | base-p21008 | head-p21008 | 54405 | 54610 | +0.66% | -1.60% to +5.42% | +1.98% | +0.03% | +0.02% | -1.79% |
| 50 | 12 | base-p15536 | head-p15536 | 55184 | 54107 | -1.80% | -5.62% to +2.89% | -2.70% | -1.52% | +0.02% | -1.64% |
| 51 | 19 | base-p16608 | head-p16608 | 54489 | 54787 | -0.53% | -9.43% to +9.92% | -0.78% | +0.07% | +0.02% | +1.55% |
| 54 | 25 | base-p11072 | head-p11072 | 54708 | 54883 | +0.37% | -5.06% to +9.80% | +0.79% | +0.20% | +0.02% | +1.92% |
| 55 | 16 | base-p21424 | head-p21424 | 54226 | 54998 | +1.36% | -1.65% to +3.14% | +1.90% | +0.83% | +0.02% | +0.76% |

## Code aligned beyond 16 bytes

`base`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

`head`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

