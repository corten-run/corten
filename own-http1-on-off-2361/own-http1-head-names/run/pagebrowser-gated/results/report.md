# own-http1-head-names: `pagebrowser` across placements, the gated run

Run fe6a1ded-cdad-42cb-b513-a2eee9c52d18, plan sha256 e475d20fb874094da543d0ed72e1a5785ac52d0d495a54a8b27a7a7bfc94a348, inputs sha256 4640f351b08c7a7672670b4a3663ff98d274851070219f2d1547f5230e354ffc (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 371e7aea5c0c88ba67ad1073750ad462671ade76, head 24af1bcbf59a620351b5ced69b33c4f719f5612f; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 33 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112902. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 22nd smallest of the 33 placement medians and the lower bound the 12th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: page-browser: one bodyless GET at a time per connection to the staged page, with the same Firefox lines and a zstd answer. It exercises the byte matches in a much larger rendering and compression workload. Read only for the +1% margin, with no floor.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 8d9a52f4a24d0e9693374ce3a8ed02b2c5e1d349c6df24d268e9873d3ef84936).

Replay checked the original two-start mask proof at every reply position.

K = 33 is the smallest at which the sizing check passes from run 3824783b-b71e-4628-8803-e8fd0ccfcb43: smoothed 8960 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-pagebrowser, as recorded | 33 of 33 | +0.42% | +0.64% | -0.25% | |
| aa-pagebrowser, labels swapped | | -0.42% | +0.26% | -0.63% | A/A: **resolved** |
| change-pagebrowser | 33 of 33 | -0.80% | -0.39% | -1.02% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -2.64% to +2.07% (standard deviation 1.20%); the change's: -6.64% to +3.97%.

- The margin, `pagebrowser`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-pagebrowser: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.42% | +0.64% | -0.25% | -2.64% to +2.07% | -0.42% | +0.26% | -0.63% |
| cycles, user | +0.27% | +0.56% | -0.29% | -2.70% to +2.09% | -0.27% | +0.30% | -0.56% |
| cycles, kernel | +0.23% | +0.60% | -0.10% | -2.44% to +2.55% | -0.23% | +0.14% | -0.58% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.02% to +0.01% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.41% | +0.64% | -1.07% | -5.84% to +5.43% | +0.41% | +1.08% | -0.60% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 25 | base-p11072 | base-p16224 | 115523 | 114197 | -0.95% | -19.25% to +0.99% | -1.38% | -0.50% | +0.00% | -1.00% |
| 4 | 33 | base-p26944 | base-p39424 | 114182 | 114656 | +0.44% | -0.52% to +11.39% | +0.65% | +0.47% | -0.00% | -0.05% |
| 5 | 21 | base-p1088 | base-p22096 | 115225 | 114202 | -0.66% | -1.91% to +10.55% | -0.88% | +0.38% | -0.00% | +2.30% |
| 8 | 26 | base-p21776 | base-p1440 | 114411 | 116004 | +0.64% | -0.58% to +5.76% | +0.57% | +1.59% | +0.00% | -1.07% |
| 9 | 6 | base-p21008 | base-p2192 | 114389 | 115845 | +0.76% | -20.54% to +2.75% | +0.72% | +0.23% | -0.00% | -0.07% |
| 12 | 18 | base-p5904 | base-p17280 | 113723 | 114773 | +0.90% | -17.08% to +4.89% | +1.07% | +0.54% | +0.00% | -1.03% |
| 13 | 20 | base-p31408 | base-p32768 | 116587 | 113824 | -2.18% | -8.22% to +1.31% | -2.33% | -1.96% | -0.02% | -4.90% |
| 16 | 1 | base-p320 | base-p22848 | 115362 | 115242 | +0.12% | -12.33% to +2.55% | -0.12% | +0.60% | +0.01% | +0.66% |
| 17 | 32 | base-p16304 | base-p12080 | 115389 | 114968 | +0.10% | -2.02% to +10.87% | +0.29% | +0.07% | -0.00% | +2.99% |
| 20 | 8 | base-p5552 | base-p17680 | 114257 | 116345 | +1.75% | +0.11% to +9.65% | +2.09% | +0.68% | +0.00% | +3.02% |
| 21 | 19 | base-p16608 | base-p6592 | 115151 | 114009 | -1.25% | -8.15% to -0.34% | -1.57% | -0.96% | -0.01% | -1.15% |
| 24 | 11 | base-p736 | base-p22496 | 118345 | 114565 | -2.19% | -9.48% to +0.36% | -2.25% | -1.99% | -0.00% | +1.02% |
| 25 | 14 | base-p36880 | base-p27312 | 114781 | 117034 | +0.69% | -11.03% to +7.54% | +1.21% | +0.58% | +0.00% | +0.64% |
| 28 | 9 | base-p20288 | base-p7008 | 114235 | 113503 | -0.11% | -7.31% to +0.79% | -0.01% | -0.29% | -0.00% | -2.25% |
| 29 | 29 | base-p16960 | base-p6256 | 118100 | 115408 | -2.06% | -13.85% to +10.21% | -2.55% | +0.22% | -0.00% | +3.10% |
| 32 | 4 | base-p40624 | base-p27648 | 114550 | 115345 | -0.11% | -7.22% to +14.56% | +0.20% | -0.30% | -0.00% | -1.26% |
| 33 | 23 | base-p26592 | base-p37584 | 115019 | 117395 | +1.91% | -6.47% to +8.72% | +1.88% | +1.82% | +0.00% | +0.07% |
| 36 | 28 | base-p6320 | base-p16928 | 116335 | 114663 | +0.43% | -5.30% to +4.68% | +0.52% | +0.69% | -0.00% | -1.24% |
| 37 | 5 | base-p10304 | base-p12880 | 115190 | 115163 | -0.25% | -21.12% to +10.09% | -0.29% | -0.10% | +0.00% | -0.41% |
| 40 | 31 | base-p1504 | base-p20528 | 114937 | 114503 | -0.57% | -3.01% to +15.49% | -1.00% | -0.60% | +0.00% | -2.16% |
| 41 | 12 | base-p15536 | base-p11808 | 115095 | 114879 | -0.68% | -19.22% to +3.77% | -0.52% | -1.26% | -0.00% | -3.89% |
| 44 | 27 | base-p36576 | base-p31712 | 116294 | 114301 | -1.09% | -10.59% to +10.22% | -0.93% | -1.94% | -0.01% | -0.72% |
| 45 | 30 | base-p31760 | base-p36528 | 116988 | 114412 | -2.64% | -6.10% to +9.12% | -2.70% | -2.44% | -0.00% | -4.09% |
| 48 | 2 | base-p15120 | base-p12160 | 115091 | 115747 | +1.09% | -11.31% to +4.89% | +1.02% | +1.26% | +0.00% | -1.44% |
| 49 | 17 | base-p36160 | base-p32064 | 114934 | 115137 | +0.46% | -4.87% to +21.80% | +0.44% | +0.72% | -0.02% | +4.01% |
| 52 | 15 | base-p10720 | base-p12528 | 114540 | 115341 | +0.95% | -1.76% to +8.79% | +0.26% | +2.00% | -0.01% | +2.49% |
| 53 | 16 | base-p21424 | base-p1840 | 114059 | 115451 | +1.00% | -2.08% to +28.46% | +0.75% | +0.82% | +0.00% | -0.05% |
| 56 | 10 | base-p30992 | base-p33184 | 114735 | 118978 | +1.41% | -8.75% to +21.89% | +1.68% | +0.65% | -0.00% | -0.72% |
| 57 | 24 | base-p37296 | base-p26896 | 114338 | 116398 | +2.07% | -3.43% to +24.27% | +1.91% | +2.55% | -0.01% | +5.43% |
| 60 | 3 | base-p25824 | base-p38336 | 115619 | 115519 | +0.42% | -2.81% to +15.97% | +0.27% | +1.01% | +0.00% | +0.73% |
| 61 | 22 | base-p15888 | base-p11408 | 114571 | 114539 | +0.65% | -9.99% to +1.73% | +0.41% | +0.22% | -0.00% | -2.65% |
| 64 | 13 | base-p26176 | base-p38000 | 114397 | 114575 | -0.58% | -16.94% to +5.07% | -0.85% | -0.25% | -0.01% | -5.84% |
| 65 | 7 | base-p35808 | base-p32464 | 115352 | 116124 | +0.54% | -8.67% to +9.19% | +0.56% | +0.12% | -0.00% | +0.77% |

## change-pagebrowser: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.80% | -0.39% | -1.02% | -6.64% to +3.97% | +0.81% | +1.04% | +0.39% |
| cycles, user | -1.04% | -0.50% | -1.29% | -7.52% to +4.21% | +1.07% | +1.31% | +0.50% |
| cycles, kernel | -0.05% | +0.73% | -0.42% | -3.75% to +3.44% | +0.05% | +0.42% | -0.72% |
| instructions, user | -0.63% | -0.63% | -0.63% | -0.65% to -0.62% | +0.63% | +0.64% | +0.63% |
| L1 instruction-cache misses, user | +0.33% | +0.87% | -0.08% | -2.85% to +3.87% | -0.32% | +0.09% | -0.86% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 25 | base-p11072 | head-p11072 | 115451 | 114740 | -0.39% | -9.66% to +11.51% | -0.67% | +1.23% | -0.63% | +1.94% |
| 3 | 33 | base-p26944 | head-p26944 | 117238 | 122799 | -0.87% | -31.44% to +18.93% | -1.04% | -0.31% | -0.62% | -2.23% |
| 6 | 21 | base-p1088 | head-p1088 | 115021 | 114965 | +0.20% | -2.66% to +8.23% | -0.50% | +1.75% | -0.63% | +2.16% |
| 7 | 26 | base-p21776 | head-p21776 | 115500 | 115251 | -1.22% | -4.12% to +8.25% | -1.69% | +0.71% | -0.63% | -2.27% |
| 10 | 6 | base-p21008 | head-p21008 | 114575 | 113642 | -1.02% | -2.49% to +0.98% | -1.42% | +0.78% | -0.63% | +0.40% |
| 11 | 18 | base-p5904 | head-p5904 | 114383 | 112294 | -1.23% | -2.30% to +13.29% | -1.44% | -0.68% | -0.63% | -1.35% |
| 14 | 20 | base-p31408 | head-p31408 | 113912 | 113595 | -0.58% | -2.62% to +0.15% | -0.74% | -0.82% | -0.63% | -1.82% |
| 15 | 1 | base-p320 | head-p320 | 116715 | 116833 | -1.02% | -12.93% to +11.28% | -1.12% | -1.19% | -0.63% | -0.79% |
| 18 | 32 | base-p16304 | head-p16304 | 116470 | 114382 | -1.07% | -13.35% to +3.69% | -1.15% | -0.05% | -0.63% | -0.01% |
| 19 | 8 | base-p5552 | head-p5552 | 115640 | 113777 | -1.30% | -12.14% to +6.63% | -1.60% | -0.27% | -0.64% | +0.25% |
| 22 | 19 | base-p16608 | head-p16608 | 115426 | 117096 | +1.89% | -5.40% to +5.39% | +1.73% | +1.34% | -0.63% | -0.45% |
| 23 | 11 | base-p736 | head-p736 | 117041 | 120029 | +1.64% | -14.49% to +15.70% | +1.85% | +0.82% | -0.63% | +0.95% |
| 26 | 14 | base-p36880 | head-p36880 | 115650 | 115289 | -0.32% | -4.08% to +8.90% | -0.44% | +0.71% | -0.63% | +0.42% |
| 27 | 9 | base-p20288 | head-p20288 | 113793 | 114295 | +0.56% | -2.64% to +3.67% | +0.40% | +1.09% | -0.63% | +2.41% |
| 30 | 29 | base-p16960 | head-p16960 | 115751 | 114597 | -0.70% | -12.74% to +13.50% | -1.29% | +0.81% | -0.63% | +0.15% |
| 31 | 4 | base-p40624 | head-p40624 | 116241 | 113909 | -2.54% | -20.88% to +0.70% | -3.02% | -1.43% | -0.65% | -1.32% |
| 34 | 23 | base-p26592 | head-p26592 | 115778 | 120481 | +2.79% | -1.87% to +28.24% | +3.22% | +2.11% | -0.63% | +3.87% |
| 35 | 28 | base-p6320 | head-p6320 | 114760 | 114192 | -0.88% | -13.35% to +4.06% | -1.63% | +1.10% | -0.63% | -0.08% |
| 38 | 5 | base-p10304 | head-p10304 | 122661 | 116005 | -6.64% | -18.31% to +3.01% | -7.52% | -3.75% | -0.64% | +0.33% |
| 39 | 31 | base-p1504 | head-p1504 | 114774 | 114344 | -0.85% | -8.77% to +3.68% | -0.98% | -1.46% | -0.64% | -0.37% |
| 42 | 12 | base-p15536 | head-p15536 | 116677 | 126056 | +3.97% | -0.09% to +20.86% | +4.21% | +3.44% | -0.63% | +1.56% |
| 43 | 27 | base-p36576 | head-p36576 | 114418 | 115368 | +0.23% | -8.90% to +2.17% | -0.11% | +1.16% | -0.62% | +0.87% |
| 46 | 30 | base-p31760 | head-p31760 | 114815 | 114937 | -0.57% | -19.13% to +10.61% | -0.97% | +0.73% | -0.63% | +0.88% |
| 47 | 2 | base-p15120 | head-p15120 | 116890 | 115904 | -1.93% | -17.37% to +13.43% | -1.94% | -1.94% | -0.63% | +0.21% |
| 50 | 17 | base-p36160 | head-p36160 | 117791 | 116477 | -1.56% | -8.74% to +13.48% | -2.19% | -0.12% | -0.63% | +1.91% |
| 51 | 15 | base-p10720 | head-p10720 | 115876 | 114934 | -0.61% | -12.17% to +10.13% | -0.33% | -0.42% | -0.64% | +1.13% |
| 54 | 16 | base-p21424 | head-p21424 | 114431 | 113446 | -0.80% | -10.48% to +0.33% | -1.19% | -0.46% | -0.63% | -1.27% |
| 55 | 10 | base-p30992 | head-p30992 | 114756 | 113292 | -1.18% | -3.73% to +8.96% | -1.08% | -0.77% | -0.64% | -2.85% |
| 58 | 24 | base-p37296 | head-p37296 | 113450 | 113534 | +0.61% | -1.89% to +27.50% | +0.46% | +0.44% | -0.63% | +0.75% |
| 59 | 3 | base-p25824 | head-p25824 | 115443 | 113723 | -1.37% | -11.02% to +2.31% | -1.44% | -0.50% | -0.63% | -1.24% |
| 62 | 22 | base-p15888 | head-p15888 | 114173 | 115280 | +0.91% | -0.64% to +36.14% | +1.27% | +0.22% | -0.63% | +1.54% |
| 63 | 13 | base-p26176 | head-p26176 | 113746 | 113968 | +0.03% | -2.21% to +3.03% | +0.26% | -0.29% | -0.63% | +2.45% |
| 66 | 7 | base-p35808 | head-p35808 | 115360 | 113610 | -1.67% | -7.10% to +0.21% | -1.75% | -1.56% | -0.63% | +0.49% |

## Code aligned beyond 16 bytes

`base`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

`head`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

