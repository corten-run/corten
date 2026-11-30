# own-http1-bodies-chunked: `postchunked` across placements, the gated run

Run b0420627-414d-4dfc-ba4a-5343db13228c, plan sha256 5507f698f884ac32382dcbd2acf5f284f7627b447e12b30e32855670f8b215c1, inputs sha256 e0df9757ef513ef8eceeb0c58caa4bee0b9b8499e87aaf0dbd9acccc0afc905e (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 1160f8d104cd359027235aad08c0200ad3c22958, head 00d419ec57e274524560bfbfff5bde158cf106c8; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 28 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112924. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 19th smallest of the 28 placement medians and the lower bound the 10th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Kind 5: post-chunked, one staged POST at a time per connection, with 18 one-byte chunks. Reads per-chunk handling, not bulk body transfer. Read the +1% margin, no floor, and a 10% smallest worthwhile reduction in cycles per request.

Answer checks use the generated POST request: 1 reply in order per connection write (request.lua SHA-256 836f621543d467ba5a1fdb47fb23153eace6acb3023800d95a4ef51ad10f68db).

K = 28 is the smallest at which the sizing check passes from run bebc6694-52a0-4db9-a1c9-a6b7705f7763: smoothed 8180 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-postchunked, as recorded | 28 of 28 | -0.22% | +0.36% | -0.57% | |
| aa-postchunked, labels swapped | | +0.22% | +0.58% | -0.36% | A/A: **resolved** |
| change-postchunked | 28 of 28 | -29.84% | -29.53% | -30.24% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.74% to +2.72% (standard deviation 1.01%); the change's: -31.63% to -28.13%.

- The margin, `postchunked`: **pass** (meets +1%).
- A CPU-cost win, a smallest worthwhile reduction of 10.00%: the change's bound -29.53% against -10.00%, the A/A's lower bound -0.57% as recorded and -0.36% with the labels swapped: **reduction established**.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-postchunked: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.22% | +0.36% | -0.57% | -1.74% to +2.72% | +0.22% | +0.58% | -0.36% |
| cycles, user | +0.11% | +0.40% | -0.28% | -2.19% to +3.43% | -0.10% | +0.28% | -0.39% |
| cycles, kernel | -0.13% | +0.55% | -0.29% | -2.04% to +1.53% | +0.14% | +0.29% | -0.54% |
| instructions, user | +0.01% | +0.03% | -0.00% | -0.10% to +0.15% | -0.01% | +0.00% | -0.03% |
| L1 instruction-cache misses, user | -0.88% | +1.55% | -1.49% | -7.05% to +12.76% | +0.89% | +1.52% | -1.52% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 14 | base-p36880 | base-p27312 | 81147 | 81075 | -0.19% | -3.12% to +0.99% | -1.05% | +1.07% | -0.10% | -1.63% |
| 4 | 19 | base-p16608 | base-p6592 | 81549 | 80026 | -1.07% | -4.96% to +2.91% | -1.21% | -0.93% | +0.02% | -7.05% |
| 5 | 13 | base-p26176 | base-p38000 | 78658 | 78800 | +0.31% | -1.25% to +0.75% | +0.30% | -0.13% | +0.01% | +8.06% |
| 8 | 6 | base-p21008 | base-p2192 | 79156 | 80416 | +0.92% | -15.50% to +3.05% | +1.13% | -0.14% | -0.07% | -2.46% |
| 9 | 25 | base-p11072 | base-p16224 | 78167 | 78308 | +0.36% | -5.73% to +7.59% | +0.40% | +0.55% | +0.05% | +7.42% |
| 12 | 16 | base-p21424 | base-p1840 | 79943 | 79404 | -0.54% | -4.04% to +1.99% | -0.12% | -0.92% | +0.05% | -4.16% |
| 13 | 1 | base-p320 | base-p22848 | 81396 | 80458 | -0.27% | -3.86% to +7.01% | +0.03% | -0.29% | +0.05% | -2.55% |
| 16 | 10 | base-p30992 | base-p33184 | 78474 | 79226 | +0.66% | -7.16% to +2.91% | +0.70% | +0.50% | +0.03% | +6.01% |
| 17 | 17 | base-p36160 | base-p32064 | 80919 | 80880 | -0.07% | -5.80% to +5.44% | +0.18% | -0.30% | +0.10% | -1.07% |
| 20 | 2 | base-p15120 | base-p12160 | 77521 | 78829 | +1.06% | -1.29% to +38.28% | +1.37% | +1.53% | +0.00% | +2.21% |
| 21 | 4 | base-p40624 | base-p27648 | 79200 | 78398 | -0.80% | -19.37% to +1.77% | -0.24% | -2.04% | -0.10% | -0.76% |
| 24 | 12 | base-p15536 | base-p11808 | 79899 | 78810 | -1.74% | -27.61% to +1.30% | -2.19% | -0.18% | -0.04% | +0.82% |
| 25 | 15 | base-p10720 | base-p12528 | 78482 | 77631 | -1.09% | -1.83% to +14.56% | -1.29% | -0.79% | -0.05% | -1.54% |
| 28 | 8 | base-p5552 | base-p17680 | 80530 | 79634 | -0.57% | -4.09% to +3.66% | +0.46% | -1.43% | -0.00% | +0.32% |
| 29 | 5 | base-p10304 | base-p12880 | 78803 | 78263 | +0.59% | -5.51% to +38.66% | +0.38% | +0.98% | +0.15% | +3.42% |
| 32 | 7 | base-p35808 | base-p32464 | 80499 | 81461 | +0.76% | -2.11% to +4.33% | +0.60% | +0.89% | +0.01% | -1.36% |
| 33 | 3 | base-p25824 | base-p38336 | 80996 | 83631 | +2.25% | -5.31% to +34.59% | +3.09% | +0.77% | +0.00% | -4.46% |
| 36 | 24 | base-p37296 | base-p26896 | 80838 | 79767 | -0.69% | -5.59% to +12.70% | -0.76% | -1.11% | -0.03% | -0.99% |
| 37 | 20 | base-p31408 | base-p32768 | 78218 | 78688 | +0.78% | -5.25% to +14.28% | +0.27% | +0.85% | +0.04% | -0.32% |
| 40 | 21 | base-p1088 | base-p22096 | 79466 | 79455 | -0.78% | -2.98% to +2.11% | -1.24% | +0.05% | -0.08% | -5.48% |
| 41 | 28 | base-p6320 | base-p16928 | 80052 | 81912 | +2.72% | -8.03% to +17.56% | +3.43% | +1.46% | +0.05% | +12.76% |
| 44 | 11 | base-p736 | base-p22496 | 78824 | 78007 | -0.58% | -2.55% to +6.39% | -0.28% | -1.66% | -0.07% | -2.36% |
| 45 | 22 | base-p15888 | base-p11408 | 78981 | 78160 | -0.82% | -3.09% to +0.89% | -0.55% | -1.18% | +0.05% | -1.30% |
| 48 | 26 | base-p21776 | base-p1440 | 79883 | 79163 | +0.26% | -3.99% to +17.19% | +0.68% | +0.74% | +0.01% | +5.98% |
| 49 | 23 | base-p26592 | base-p37584 | 78484 | 78249 | -0.26% | -2.34% to +4.94% | -0.33% | +0.29% | +0.02% | +1.55% |
| 52 | 18 | base-p5904 | base-p17280 | 80546 | 79904 | -0.95% | -2.62% to +10.31% | -1.11% | -0.16% | +0.09% | +2.84% |
| 53 | 27 | base-p36576 | base-p31712 | 78822 | 79439 | -0.25% | -1.19% to +3.05% | -0.18% | -0.18% | -0.03% | -1.49% |
| 56 | 9 | base-p20288 | base-p7008 | 78442 | 78628 | +0.87% | -1.30% to +45.53% | +0.80% | +0.99% | +0.03% | +7.94% |

## change-postchunked: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -29.84% | -29.53% | -30.24% | -31.63% to -28.13% | +42.54% | +43.36% | +41.92% |
| cycles, user | -40.96% | -40.51% | -41.24% | -42.12% to -38.85% | +69.38% | +70.18% | +68.09% |
| cycles, kernel | -10.29% | -9.76% | -10.81% | -12.20% to -7.69% | +11.48% | +12.12% | +10.82% |
| instructions, user | -34.54% | -34.50% | -34.56% | -34.63% to -34.35% | +52.77% | +52.82% | +52.68% |
| L1 instruction-cache misses, user | -16.71% | -16.10% | -17.77% | -24.29% to -10.86% | +20.07% | +21.60% | +19.21% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 14 | base-p36880 | head-p36880 | 78589 | 55476 | -29.12% | -31.84% to -25.99% | -40.80% | -8.92% | -34.42% | -16.29% |
| 3 | 19 | base-p16608 | head-p16608 | 80237 | 55705 | -30.31% | -44.75% to -27.79% | -42.00% | -9.65% | -34.35% | -21.85% |
| 6 | 13 | base-p26176 | head-p26176 | 79712 | 58239 | -28.13% | -30.22% to -3.74% | -39.40% | -7.69% | -34.48% | -12.52% |
| 7 | 6 | base-p21008 | head-p21008 | 80851 | 56277 | -29.72% | -33.29% to -28.15% | -40.49% | -10.31% | -34.47% | -17.10% |
| 10 | 25 | base-p11072 | head-p11072 | 80765 | 56851 | -29.53% | -33.16% to -11.88% | -40.99% | -10.71% | -34.61% | -15.53% |
| 11 | 16 | base-p21424 | head-p21424 | 79691 | 55311 | -31.20% | -36.85% to -15.21% | -42.12% | -11.22% | -34.52% | -17.77% |
| 14 | 1 | base-p320 | head-p320 | 77709 | 54250 | -30.41% | -43.53% to -23.72% | -41.51% | -10.93% | -34.60% | -15.80% |
| 15 | 10 | base-p30992 | head-p30992 | 79061 | 55627 | -29.83% | -35.66% to -1.78% | -41.35% | -9.28% | -34.42% | -16.64% |
| 18 | 17 | base-p36160 | head-p36160 | 78934 | 56425 | -30.08% | -45.38% to -7.65% | -40.34% | -11.34% | -34.62% | -14.41% |
| 19 | 2 | base-p15120 | head-p15120 | 79287 | 56615 | -28.96% | -43.15% to -25.37% | -40.06% | -8.65% | -34.55% | -15.82% |
| 22 | 4 | base-p40624 | head-p40624 | 79135 | 56359 | -29.19% | -30.73% to -0.71% | -40.93% | -9.17% | -34.63% | -15.25% |
| 23 | 12 | base-p15536 | head-p15536 | 79791 | 55017 | -30.72% | -32.14% to -30.31% | -41.54% | -11.22% | -34.60% | -18.98% |
| 26 | 15 | base-p10720 | head-p10720 | 81526 | 58036 | -28.36% | -47.39% to -22.69% | -38.85% | -11.13% | -34.48% | -18.96% |
| 27 | 8 | base-p5552 | head-p5552 | 81017 | 56842 | -30.05% | -34.02% to -16.48% | -41.05% | -10.27% | -34.56% | -19.87% |
| 30 | 5 | base-p10304 | head-p10304 | 79902 | 55018 | -30.36% | -37.77% to -26.77% | -41.46% | -10.14% | -34.39% | -13.24% |
| 31 | 7 | base-p35808 | head-p35808 | 80844 | 56436 | -30.24% | -31.66% to -21.30% | -41.09% | -9.69% | -34.58% | -20.50% |
| 34 | 3 | base-p25824 | head-p25824 | 80428 | 55585 | -30.50% | -32.57% to -28.88% | -41.38% | -10.79% | -34.61% | -24.29% |
| 35 | 24 | base-p37296 | head-p37296 | 81291 | 55505 | -31.63% | -38.96% to -21.15% | -41.79% | -12.20% | -34.56% | -20.80% |
| 38 | 20 | base-p31408 | head-p31408 | 77908 | 54977 | -29.60% | -30.43% to -24.76% | -40.66% | -9.89% | -34.50% | -17.22% |
| 39 | 21 | base-p1088 | head-p1088 | 78940 | 54489 | -30.45% | -34.96% to -17.06% | -41.19% | -11.80% | -34.55% | -16.77% |
| 42 | 28 | base-p6320 | head-p6320 | 79716 | 55803 | -29.35% | -31.46% to -25.74% | -39.76% | -10.48% | -34.58% | -16.13% |
| 43 | 11 | base-p736 | head-p736 | 80526 | 55714 | -30.59% | -33.16% to -28.92% | -41.24% | -11.78% | -34.63% | -21.36% |
| 46 | 22 | base-p15888 | head-p15888 | 79424 | 55701 | -29.73% | -36.17% to +7.87% | -40.20% | -11.07% | -34.50% | -16.10% |
| 47 | 26 | base-p21776 | head-p21776 | 78363 | 55820 | -29.12% | -32.61% to +3.75% | -40.05% | -9.67% | -34.56% | -16.52% |
| 50 | 23 | base-p26592 | head-p26592 | 78432 | 54953 | -29.86% | -39.31% to -27.17% | -40.65% | -10.81% | -34.51% | -17.63% |
| 51 | 18 | base-p5904 | head-p5904 | 77997 | 55012 | -29.37% | -33.48% to -28.74% | -40.51% | -9.76% | -34.50% | -13.55% |
| 54 | 27 | base-p36576 | head-p36576 | 78535 | 55158 | -30.13% | -35.34% to -26.64% | -41.41% | -10.08% | -34.49% | -21.13% |
| 55 | 9 | base-p20288 | head-p20288 | 78503 | 55623 | -28.96% | -30.16% to -23.07% | -40.21% | -8.82% | -34.54% | -10.86% |

## Code aligned beyond 16 bytes

`base`: 3577 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3329), 0 aligned beyond 16 bytes.

`head`: 3614 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3366), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

