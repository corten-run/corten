# own-http1-ahead: `shallow` across placements, the gated run

Run c372d3d3-274d-4838-8e9c-5a960c7bbdaa, plan sha256 c21a7bec2e21fa0df613e6dc605657e3823d10c296721a1c04a534923c4850d2, inputs sha256 9ab3b0c1868e72503d37d0974b43c119aa48a33a9864c7655f96e9a3ddf9a6f9 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base dfc2ea497a032de1af6b994f6e830e4d677376e9, head 91d438cabd0ddf846c4257a2c01bfcb6390caacb; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 28 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112902. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 19th smallest of the 28 placement medians and the lower bound the 10th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Bodyless GET /pipeline, four written together per connection, with the same unstaged route and short answer. This takes the changed connection path without reaching its 16-answer limit in a batch. Read only for the +1% margin, with no floor.

Answer checks use the generated GET request: 4 replies in order per connection write (request.lua SHA-256 41df204bec067d5a29c6e5c0c47bdffbc12b7bc848225b55d188044325de4724).

K = 28 is the smallest at which the sizing check passes from run 25ad7780-efb9-488a-9c91-779c7120cd92: normal 8871 failing draws of 200000, smoothed 9645 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-shallow, as recorded | 28 of 28 | -0.02% | +0.55% | -0.57% | |
| aa-shallow, labels swapped | | +0.03% | +0.57% | -0.54% | A/A: **resolved** |
| change-shallow | 28 of 28 | +0.25% | +0.58% | -0.30% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.67% to +2.66% (standard deviation 0.96%); the change's: -0.77% to +2.49%.

- The margin, `shallow`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-shallow: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.02% | +0.55% | -0.57% | -1.67% to +2.66% | +0.03% | +0.57% | -0.54% |
| cycles, user | +0.32% | +1.24% | -1.29% | -3.57% to +4.09% | -0.31% | +1.31% | -1.23% |
| cycles, kernel | +0.09% | +0.29% | +0.02% | -1.33% to +1.89% | -0.09% | -0.02% | -0.29% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.24% | +1.77% | -0.99% | -6.87% to +5.84% | -0.24% | +1.00% | -1.74% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 15 | base-p10720 | base-p12528 | 10261 | 10233 | -0.66% | -1.79% to +3.89% | +0.47% | +0.07% | +0.00% | +3.38% |
| 4 | 7 | base-p35808 | base-p32464 | 10350 | 10238 | -1.10% | -3.69% to +3.22% | -1.54% | -0.95% | +0.00% | -3.26% |
| 5 | 10 | base-p30992 | base-p33184 | 10217 | 10237 | +0.48% | -7.48% to +1.84% | +2.02% | -0.44% | -0.00% | -3.40% |
| 8 | 5 | base-p10304 | base-p12880 | 10361 | 10385 | +0.79% | -1.71% to +4.02% | +1.42% | +0.55% | +0.00% | -4.17% |
| 9 | 24 | base-p37296 | base-p26896 | 10409 | 10261 | -0.65% | -3.81% to +1.60% | -2.12% | +0.35% | -0.00% | +1.47% |
| 12 | 27 | base-p36576 | base-p31712 | 10470 | 10464 | -0.57% | -3.39% to +1.25% | -2.40% | +0.23% | -0.00% | +1.77% |
| 13 | 17 | base-p36160 | base-p32064 | 10373 | 10426 | +0.55% | -3.96% to +4.14% | +0.80% | +0.45% | +0.00% | -0.09% |
| 16 | 16 | base-p21424 | base-p1840 | 10383 | 10376 | -0.24% | -3.26% to +2.23% | -0.97% | +1.00% | +0.00% | +0.15% |
| 17 | 28 | base-p6320 | base-p16928 | 10308 | 10380 | +0.85% | -0.87% to +17.83% | +1.81% | +0.06% | +0.00% | -1.80% |
| 20 | 19 | base-p16608 | base-p6592 | 10537 | 10407 | -1.52% | -3.35% to +0.10% | -3.49% | +0.12% | -0.00% | +2.78% |
| 21 | 25 | base-p11072 | base-p16224 | 10330 | 10461 | +0.70% | -4.34% to +7.41% | +1.39% | +0.10% | +0.00% | -6.49% |
| 24 | 26 | base-p21776 | base-p1440 | 10307 | 10406 | +1.07% | -1.18% to +3.44% | +2.60% | +0.29% | +0.00% | +5.84% |
| 25 | 23 | base-p26592 | base-p37584 | 10326 | 10462 | +0.69% | -5.02% to +8.18% | +1.45% | +0.20% | +0.00% | +3.25% |
| 28 | 4 | base-p40624 | base-p27648 | 10436 | 10461 | +0.87% | -2.81% to +2.30% | +3.56% | -0.88% | +0.00% | +3.93% |
| 29 | 21 | base-p1088 | base-p22096 | 10437 | 10274 | -1.67% | -2.66% to +7.06% | -2.34% | -0.62% | -0.00% | -6.87% |
| 32 | 9 | base-p20288 | base-p7008 | 10431 | 10406 | -0.62% | -2.98% to +1.33% | -2.66% | +0.44% | -0.00% | -2.74% |
| 33 | 22 | base-p15888 | base-p11408 | 10279 | 10304 | +0.60% | -2.19% to +4.21% | +0.29% | +1.02% | +0.00% | -2.50% |
| 36 | 2 | base-p15120 | base-p12160 | 10567 | 10371 | -1.37% | -14.13% to +0.27% | -2.58% | -0.95% | -0.00% | -0.19% |
| 37 | 1 | base-p320 | base-p22848 | 10369 | 10343 | +0.42% | -2.18% to +2.64% | +1.24% | -0.06% | -0.00% | +0.99% |
| 40 | 14 | base-p36880 | base-p27312 | 10372 | 10312 | -0.60% | -4.65% to +7.55% | -1.56% | +0.03% | -0.00% | +0.33% |
| 41 | 12 | base-p15536 | base-p11808 | 10280 | 10382 | +0.90% | -13.14% to +8.38% | +0.39% | +0.86% | +0.00% | -0.99% |
| 44 | 13 | base-p26176 | base-p38000 | 10342 | 10644 | +2.66% | +0.21% to +6.32% | +4.09% | +1.89% | +0.00% | +4.18% |
| 45 | 8 | base-p5552 | base-p17680 | 10290 | 10361 | +0.03% | -5.89% to +2.85% | +0.36% | +0.02% | +0.00% | -2.89% |
| 48 | 20 | base-p31408 | base-p32768 | 10286 | 10334 | +0.43% | -3.53% to +8.07% | +1.80% | -0.45% | -0.00% | +1.33% |
| 49 | 3 | base-p25824 | base-p38336 | 10328 | 10262 | -0.08% | -4.01% to +12.34% | -0.70% | -1.33% | +0.00% | +4.75% |
| 52 | 18 | base-p5904 | base-p17280 | 10258 | 10246 | -0.30% | -3.81% to +5.36% | -1.29% | +0.71% | -0.00% | +4.25% |
| 53 | 11 | base-p736 | base-p22496 | 10397 | 10307 | -1.00% | -7.00% to +3.25% | -3.57% | +0.03% | -0.00% | -0.48% |
| 56 | 6 | base-p21008 | base-p2192 | 10399 | 10308 | -0.43% | -4.51% to +2.85% | +0.04% | -0.38% | -0.00% | +2.23% |

## change-shallow: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.25% | +0.58% | -0.30% | -0.77% to +2.49% | -0.25% | +0.30% | -0.57% |
| cycles, user | +0.75% | +1.28% | +0.25% | -3.64% to +4.56% | -0.74% | -0.25% | -1.26% |
| cycles, kernel | -0.01% | +0.34% | -0.34% | -1.05% to +1.22% | +0.01% | +0.34% | -0.34% |
| instructions, user | +0.11% | +0.11% | +0.11% | +0.11% to +0.11% | -0.11% | -0.11% | -0.11% |
| L1 instruction-cache misses, user | +0.44% | +2.04% | -1.26% | -3.18% to +6.30% | -0.44% | +1.28% | -1.98% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 15 | base-p10720 | head-p10720 | 10318 | 10290 | +0.19% | -3.80% to +4.66% | +0.38% | +0.54% | +0.11% | +3.56% |
| 3 | 7 | base-p35808 | head-p35808 | 10326 | 10271 | -0.00% | -5.67% to +4.26% | +1.28% | -0.32% | +0.11% | +3.23% |
| 6 | 10 | base-p30992 | head-p30992 | 10296 | 10485 | +1.56% | -1.69% to +20.57% | +2.88% | +0.97% | +0.11% | +4.01% |
| 7 | 5 | base-p10304 | head-p10304 | 10437 | 10485 | +0.22% | -4.59% to +15.56% | +0.82% | -0.09% | +0.11% | -2.26% |
| 10 | 24 | base-p37296 | head-p37296 | 10265 | 10329 | +0.91% | -1.53% to +4.87% | +1.04% | +0.67% | +0.11% | -1.13% |
| 11 | 27 | base-p36576 | head-p36576 | 10404 | 10341 | -0.43% | -1.97% to +7.80% | +0.35% | -1.03% | +0.11% | +2.48% |
| 14 | 17 | base-p36160 | head-p36160 | 10301 | 10555 | +2.49% | -0.51% to +5.30% | +4.56% | +0.74% | +0.11% | +0.51% |
| 15 | 16 | base-p21424 | head-p21424 | 10356 | 10313 | -0.55% | -5.87% to +1.44% | -0.53% | -0.53% | +0.11% | +1.65% |
| 18 | 28 | base-p6320 | head-p6320 | 10271 | 10457 | +1.98% | -3.27% to +9.69% | +2.94% | +1.22% | +0.11% | +3.54% |
| 19 | 19 | base-p16608 | head-p16608 | 10382 | 10362 | -0.37% | -5.44% to +10.39% | -0.46% | +0.12% | +0.11% | +0.63% |
| 22 | 25 | base-p11072 | head-p11072 | 10435 | 10447 | +0.28% | -3.27% to +1.82% | +0.25% | +0.24% | +0.11% | -2.78% |
| 23 | 26 | base-p21776 | head-p21776 | 10309 | 10389 | +1.12% | -4.32% to +5.08% | +1.89% | +0.34% | +0.11% | +6.30% |
| 26 | 23 | base-p26592 | head-p26592 | 10430 | 10482 | -0.30% | -1.56% to +4.00% | +0.40% | -0.52% | +0.11% | +3.04% |
| 27 | 4 | base-p40624 | head-p40624 | 10507 | 10530 | +0.40% | -19.71% to +8.00% | +1.26% | -0.60% | +0.11% | -1.12% |
| 30 | 21 | base-p1088 | head-p1088 | 10460 | 10480 | -0.51% | -2.57% to +2.48% | -0.68% | -0.21% | +0.11% | -1.57% |
| 31 | 9 | base-p20288 | head-p20288 | 10561 | 10620 | +0.79% | -4.23% to +3.42% | +1.50% | +0.06% | +0.11% | -3.18% |
| 34 | 22 | base-p15888 | head-p15888 | 10273 | 10399 | +1.07% | -2.67% to +3.89% | +0.09% | +1.04% | +0.11% | -1.41% |
| 35 | 2 | base-p15120 | head-p15120 | 10391 | 10277 | -0.77% | -6.48% to +8.12% | -3.64% | +0.16% | +0.11% | -3.00% |
| 38 | 1 | base-p320 | head-p320 | 10358 | 10367 | -0.58% | -5.52% to +1.74% | -0.63% | -0.22% | +0.11% | -1.41% |
| 39 | 14 | base-p36880 | head-p36880 | 10369 | 10505 | +1.53% | -0.40% to +2.54% | +2.19% | +0.96% | +0.11% | +2.04% |
| 42 | 12 | base-p15536 | head-p15536 | 10250 | 10275 | +0.03% | -1.06% to +3.24% | +1.34% | -0.62% | +0.11% | -2.43% |
| 43 | 13 | base-p26176 | head-p26176 | 10338 | 10350 | +0.58% | -2.60% to +5.26% | +2.18% | -0.52% | +0.11% | +1.09% |
| 46 | 8 | base-p5552 | head-p5552 | 10278 | 10174 | -0.69% | -3.92% to +1.42% | -0.13% | -1.05% | +0.11% | -1.66% |
| 47 | 20 | base-p31408 | head-p31408 | 10256 | 10341 | +1.41% | -2.12% to +2.96% | +2.57% | +0.51% | +0.11% | -1.26% |
| 50 | 3 | base-p25824 | head-p25824 | 10298 | 10432 | +0.41% | -15.83% to +7.77% | +1.01% | +0.67% | +0.11% | +4.05% |
| 51 | 18 | base-p5904 | head-p5904 | 10314 | 10311 | +0.44% | -4.87% to +2.22% | +0.67% | -0.64% | +0.11% | -0.59% |
| 54 | 11 | base-p736 | head-p736 | 10426 | 10376 | -0.41% | -3.84% to +1.32% | -0.63% | -0.34% | +0.11% | +0.37% |
| 55 | 6 | base-p21008 | head-p21008 | 10440 | 10356 | -0.50% | -4.06% to +14.08% | -0.34% | -0.60% | +0.11% | +3.74% |

## Code aligned beyond 16 bytes

`base`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

`head`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

