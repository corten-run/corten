# own-http1-on-browser: `pagebrowser` across placements, the gated run

Run 2781fc92-89cd-492f-9d56-ec48f2a51388, plan sha256 6bcb895ba4f4730e7a8ed81cbf9a96c3512a088da57fdde629ad3666b5f6643a, inputs sha256 4640f351b08c7a7672670b4a3663ff98d274851070219f2d1547f5230e354ffc (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 34701528250c6f72051926218bfeaffadf218bd1, head 9373ed7e7dec088e555064ae61f2df40cc23af95; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 13 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112912. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 10th smallest of the 13 placement medians and the lower bound the 4th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: page-browser: one bodyless GET at a time per connection to the staged page, with the same Firefox lines and a zstd answer. The connection changes here too, but rendering and compression are much more of the work. Read only for the +1% margin, with no floor; mask the process-keyed ETag.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 8d9a52f4a24d0e9693374ce3a8ed02b2c5e1d349c6df24d268e9873d3ef84936).

Replay checked the original two-start mask proof at every reply position.

K = 13 is the smallest at which the sizing check passes from run 4a510ade-cdc1-4d19-ba88-81e4fa87d5be: smoothed 8854 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-pagebrowser, as recorded | 13 of 13 | -0.22% | +0.12% | -0.69% | |
| aa-pagebrowser, labels swapped | | +0.22% | +0.70% | -0.12% | A/A: **resolved** |
| change-pagebrowser | 13 of 13 | -4.02% | -3.50% | -4.16% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.23% to +1.29% (standard deviation 0.66%); the change's: -4.99% to -2.37%.

- The margin, `pagebrowser`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-pagebrowser: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.22% | +0.12% | -0.69% | -1.23% to +1.29% | +0.22% | +0.70% | -0.12% |
| cycles, user | -0.18% | +0.24% | -0.47% | -1.07% to +0.84% | +0.18% | +0.48% | -0.24% |
| cycles, kernel | +0.14% | +0.60% | -0.87% | -2.26% to +1.70% | -0.14% | +0.88% | -0.60% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.02% to +0.02% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.16% | +1.40% | -1.55% | -3.66% to +3.82% | -0.15% | +1.57% | -1.38% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 11 | base-p736 | base-p22496 | 121373 | 121467 | +0.12% | -0.75% to +3.76% | +0.23% | +0.16% | +0.02% | +0.16% |
| 4 | 12 | base-p15536 | base-p11808 | 121696 | 121171 | -0.22% | -3.34% to +12.81% | -0.21% | +0.60% | +0.00% | -3.66% |
| 5 | 8 | base-p5552 | base-p17680 | 122282 | 123634 | +0.55% | -5.23% to +5.38% | +0.33% | +1.14% | +0.00% | -0.18% |
| 8 | 9 | base-p20288 | base-p7008 | 122563 | 122012 | -0.75% | -6.15% to +0.06% | -0.68% | -1.06% | -0.00% | +0.93% |
| 9 | 2 | base-p15120 | base-p12160 | 121633 | 122804 | +0.30% | -1.45% to +3.60% | -0.18% | +1.70% | -0.02% | +1.40% |
| 12 | 1 | base-p320 | base-p22848 | 122353 | 121508 | -0.69% | -3.06% to +0.98% | -0.43% | -1.19% | -0.01% | -1.87% |
| 13 | 13 | base-p26176 | base-p38000 | 122679 | 122578 | +0.08% | -0.56% to +3.63% | +0.75% | +0.22% | +0.02% | +1.88% |
| 16 | 6 | base-p21008 | base-p2192 | 121754 | 121950 | -0.28% | -1.81% to +2.65% | -0.47% | +0.14% | +0.02% | +2.38% |
| 17 | 3 | base-p25824 | base-p38336 | 122364 | 121801 | -0.80% | -4.73% to +1.55% | -0.63% | -0.87% | -0.00% | -0.44% |
| 20 | 4 | base-p40624 | base-p27648 | 122996 | 124013 | +1.29% | -0.34% to +5.42% | +0.84% | +1.38% | +0.00% | -1.58% |
| 21 | 7 | base-p35808 | base-p32464 | 123998 | 122941 | -1.23% | -3.26% to +9.58% | -1.07% | -0.24% | +0.00% | +3.82% |
| 24 | 10 | base-p30992 | base-p33184 | 123664 | 123095 | -0.21% | -1.58% to +3.77% | +0.24% | -0.53% | +0.00% | -1.55% |
| 25 | 5 | base-p10304 | base-p12880 | 123764 | 123236 | -0.44% | -3.16% to +1.46% | +0.04% | -2.26% | +0.00% | +0.18% |

## change-pagebrowser: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -4.02% | -3.50% | -4.16% | -4.99% to -2.37% | +4.19% | +4.34% | +3.63% |
| cycles, user | -3.15% | -2.93% | -3.50% | -4.67% to -2.07% | +3.25% | +3.63% | +3.03% |
| cycles, kernel | -5.31% | -5.03% | -5.71% | -6.28% to -3.78% | +5.61% | +6.06% | +5.29% |
| instructions, user | -0.54% | -0.53% | -0.54% | -0.55% to -0.52% | +0.54% | +0.54% | +0.54% |
| L1 instruction-cache misses, user | -10.37% | -10.13% | -10.68% | -12.00% to -8.90% | +11.57% | +11.95% | +11.27% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 11 | base-p736 | head-p736 | 121478 | 116979 | -3.49% | -7.91% to +4.41% | -2.96% | -5.31% | -0.54% | -10.37% |
| 3 | 12 | base-p15536 | head-p15536 | 122855 | 118757 | -4.16% | -5.47% to +4.22% | -3.47% | -5.29% | -0.53% | -10.53% |
| 6 | 8 | base-p5552 | head-p5552 | 121973 | 118528 | -2.37% | -6.67% to +0.52% | -2.09% | -3.78% | -0.54% | -8.90% |
| 7 | 9 | base-p20288 | head-p20288 | 121707 | 117383 | -3.50% | -4.55% to -2.60% | -2.89% | -4.75% | -0.53% | -9.56% |
| 10 | 2 | base-p15120 | head-p15120 | 121639 | 116931 | -4.16% | -5.90% to -2.40% | -3.50% | -5.12% | -0.54% | -12.00% |
| 11 | 1 | base-p320 | head-p320 | 122074 | 117097 | -4.16% | -6.17% to -3.05% | -3.20% | -6.28% | -0.55% | -10.24% |
| 14 | 13 | base-p26176 | head-p26176 | 122987 | 117692 | -3.96% | -10.11% to +0.20% | -2.93% | -5.03% | -0.53% | -10.57% |
| 15 | 6 | base-p21008 | head-p21008 | 121213 | 117817 | -3.60% | -4.24% to -1.89% | -3.00% | -4.92% | -0.54% | -10.30% |
| 18 | 3 | base-p25824 | head-p25824 | 122649 | 119233 | -3.30% | -6.69% to +4.58% | -2.07% | -5.71% | -0.52% | -10.13% |
| 19 | 4 | base-p40624 | head-p40624 | 123585 | 118420 | -4.99% | -6.25% to -3.33% | -4.67% | -5.58% | -0.54% | -10.84% |
| 22 | 7 | base-p35808 | head-p35808 | 123763 | 118440 | -4.31% | -9.85% to -2.35% | -4.20% | -5.31% | -0.54% | -9.57% |
| 23 | 10 | base-p30992 | head-p30992 | 123259 | 118579 | -4.02% | -6.73% to -0.86% | -3.15% | -6.27% | -0.54% | -11.96% |
| 26 | 5 | base-p10304 | head-p10304 | 123140 | 117524 | -4.77% | -7.84% to -3.13% | -4.53% | -6.12% | -0.55% | -10.68% |

## Code aligned beyond 16 bytes

`base`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

`head`: 3576 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3328), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

