# trend-2026-12-30: `plain` across placements, the gated run

Run sealed-v2-281b369e-1542-412a-932b-b15d74452cf7, plan sha256 d9ab11d9eeed2fe8832eaaac42ae75ad87fc44f3b6641d00eb98ec9e278f38ad, inputs sha256 9557d4ed2896752274574a36472250bb3bc2b91dd31332d927e77f809b8d72dc (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 1c5427afa28656eea06b7c5cfeeab6844b510a20, head 60b9ea013ff8eb736268950fcb4b6776ce5aeced; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.122+deb13-amd64. K = 28 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123001. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 19th smallest of the 28 placement medians and the lower bound the 10th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /private to the probe's configuration plain, no request header of its own: the record page for one visitor, about 6 KB, not kept. In the trend because it is the whole of a page's request: the connection, the routing, the stages, the handler, the page rendered and its headers written, so a cost added to any of them on this request's path shows here. Not read by it: a cost on a path this request does not take (a request body, a compressed answer, a stream, a patch, a session), which the two workloads together do not show either.

K = 28 is the smallest at which the sizing check passes from run sealed-v2-a7b3051a-32aa-49af-b5c8-04983c9c8a80: normal 7809 failing draws of 200000, smoothed 9235 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-plain, as recorded | 28 of 28 | +0.00% | +0.56% | -0.65% | |
| aa-plain, labels swapped | | +0.02% | +0.66% | -0.55% | A/A: **resolved** |
| change-plain | 28 of 28 | +1.17% | +1.50% | +0.85% | **misses +1%** |

The A/A's lowest and highest placement median as recorded: -2.09% to +2.36% (standard deviation 1.30%); the change's: -1.48% to +3.09%.

- The margin, `plain`: **miss** (misses +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 25 of 28 (resolution: 25; margin: 25) if the remaining placements are valid. All 28 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 19th value `< 0.01` | 24 | yes | no |
| A/A labels swapped: resolution | 19th value `< 0.01` | 25 | yes | yes |
| Change: margin | 19th value `< 0.01` | 16 | no | no |

## aa-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.00% | +0.56% | -0.65% | -2.09% to +2.36% | +0.02% | +0.66% | -0.55% |
| cycles, user | +0.38% | +0.88% | -0.21% | -3.41% to +3.87% | -0.38% | +0.22% | -0.87% |
| cycles, kernel | -0.33% | -0.02% | -1.11% | -3.32% to +4.17% | +0.34% | +1.12% | +0.03% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.05% | +0.70% | -0.80% | -3.67% to +4.85% | -0.05% | +0.80% | -0.68% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 8 | base-p5552 | base-p17680 | 35444 | 36216 | -1.20% | -1.62% to +5.39% | +0.40% | -1.11% | -0.00% | +0.70% |
| 4 | 2 | base-p15120 | base-p12160 | 36380 | 35996 | -0.65% | -3.20% to +2.58% | -1.87% | -0.55% | -0.00% | +2.64% |
| 5 | 4 | base-p40624 | base-p27648 | 35559 | 35561 | +0.01% | -3.84% to +3.01% | +1.24% | -1.53% | -0.00% | +1.66% |
| 8 | 25 | base-p11072 | base-p16224 | 36708 | 36670 | +0.56% | -2.07% to +2.55% | +1.36% | -0.59% | +0.00% | +1.11% |
| 9 | 5 | base-p10304 | base-p12880 | 35770 | 36227 | +0.66% | -1.61% to +4.14% | +1.24% | +1.29% | +0.00% | -1.35% |
| 12 | 15 | base-p10720 | base-p12528 | 35911 | 36048 | +0.05% | -0.63% to +2.23% | -0.57% | +0.71% | +0.00% | -0.58% |
| 13 | 26 | base-p21776 | base-p1440 | 35809 | 35661 | -0.50% | -1.97% to +1.86% | -0.53% | -0.14% | +0.00% | -0.32% |
| 16 | 17 | base-p36160 | base-p32064 | 35957 | 35751 | -1.26% | -3.17% to +2.50% | -0.19% | -1.21% | +0.00% | -0.80% |
| 17 | 9 | base-p20288 | base-p7008 | 39788 | 37786 | -2.09% | -10.64% to +4.47% | -2.59% | -3.05% | -0.00% | -0.11% |
| 20 | 27 | base-p36576 | base-p31712 | 36302 | 36417 | +0.93% | -0.98% to +3.39% | +0.58% | +1.86% | +0.00% | +2.23% |
| 21 | 12 | base-p15536 | base-p11808 | 36723 | 35674 | -2.08% | -5.20% to +2.63% | +0.36% | -3.32% | +0.00% | -0.29% |
| 24 | 11 | base-p736 | base-p22496 | 44042 | 46740 | +2.22% | -21.46% to +39.47% | +2.31% | +2.19% | -0.00% | -1.40% |
| 25 | 6 | base-p21008 | base-p2192 | 36136 | 35896 | -0.36% | -22.08% to +2.24% | -1.99% | -0.80% | -0.00% | -3.67% |
| 28 | 19 | base-p16608 | base-p6592 | 35989 | 35971 | +0.47% | -2.63% to +9.94% | +0.60% | -0.02% | -0.00% | +0.73% |
| 29 | 16 | base-p21424 | base-p1840 | 37096 | 36462 | -2.06% | -4.74% to +2.58% | -2.56% | -2.29% | +0.00% | -3.53% |
| 32 | 18 | base-p5904 | base-p17280 | 36552 | 36956 | +1.75% | -1.52% to +3.17% | +1.52% | +1.99% | +0.00% | +4.85% |
| 33 | 10 | base-p30992 | base-p33184 | 36073 | 37162 | +2.36% | -0.81% to +3.80% | +1.48% | +4.17% | +0.00% | +4.84% |
| 36 | 7 | base-p35808 | base-p32464 | 35984 | 36225 | +1.04% | -2.42% to +24.04% | +3.87% | -0.10% | +0.00% | -2.84% |
| 37 | 1 | base-p320 | base-p22848 | 35805 | 36345 | +1.46% | -0.59% to +3.31% | +0.94% | +0.88% | +0.00% | +0.22% |
| 40 | 24 | base-p37296 | base-p26896 | 36003 | 35422 | -0.86% | -2.66% to +3.93% | -0.63% | -0.53% | +0.00% | -3.18% |
| 41 | 14 | base-p36880 | base-p27312 | 36243 | 36327 | +0.24% | -22.73% to +3.28% | +0.22% | -0.06% | -0.00% | +0.52% |
| 44 | 13 | base-p26176 | base-p38000 | 36101 | 35363 | -1.78% | -3.34% to +0.58% | -3.41% | -0.10% | -0.00% | -2.31% |
| 45 | 23 | base-p26592 | base-p37584 | 35743 | 35845 | -0.45% | -4.63% to +4.16% | -0.05% | -1.11% | -0.00% | +0.38% |
| 48 | 3 | base-p25824 | base-p38336 | 36522 | 36597 | -0.01% | -3.06% to +6.56% | +0.77% | -1.31% | -0.00% | +0.74% |
| 49 | 28 | base-p6320 | base-p16928 | 35938 | 36269 | +0.89% | -4.67% to +6.42% | +1.31% | +0.42% | +0.00% | -2.19% |
| 52 | 21 | base-p1088 | base-p22096 | 35672 | 35149 | -1.29% | -3.35% to +3.17% | -0.40% | -1.71% | -0.00% | -2.11% |
| 53 | 22 | base-p15888 | base-p11408 | 35614 | 36177 | +1.81% | -4.57% to +3.69% | -0.21% | +2.06% | -0.00% | +0.42% |
| 56 | 20 | base-p31408 | base-p32768 | 36091 | 35844 | -0.72% | -1.51% to +2.17% | +0.88% | -1.39% | -0.00% | +0.87% |

## change-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +1.17% | +1.50% | +0.85% | -1.48% to +3.09% | -1.14% | -0.84% | -1.47% |
| cycles, user | +1.60% | +2.66% | +0.96% | -0.51% to +5.32% | -1.57% | -0.94% | -2.59% |
| cycles, kernel | +0.85% | +1.06% | +0.24% | -3.21% to +2.63% | -0.83% | -0.24% | -1.05% |
| instructions, user | +0.06% | +0.06% | +0.06% | +0.06% to +0.06% | -0.06% | -0.06% | -0.06% |
| L1 instruction-cache misses, user | +2.41% | +3.17% | +1.59% | -1.05% to +6.96% | -2.35% | -1.57% | -3.07% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 8 | base-p5552 | head-p5552 | 36235 | 36711 | +1.11% | -3.14% to +6.66% | +3.59% | +0.02% | +0.06% | +6.30% |
| 3 | 2 | base-p15120 | head-p15120 | 36379 | 36777 | +1.83% | -1.97% to +2.78% | +1.77% | +1.05% | +0.06% | +3.37% |
| 6 | 4 | base-p40624 | head-p40624 | 35397 | 36272 | +2.85% | -2.33% to +5.09% | +3.79% | +2.02% | +0.06% | +4.14% |
| 7 | 25 | base-p11072 | head-p11072 | 36160 | 36447 | +1.23% | -3.22% to +6.51% | +0.95% | +1.10% | +0.06% | +2.55% |
| 10 | 5 | base-p10304 | head-p10304 | 35924 | 35948 | +0.90% | -4.17% to +3.77% | -0.19% | +0.92% | +0.06% | +3.17% |
| 11 | 15 | base-p10720 | head-p10720 | 35818 | 36426 | +0.85% | -4.76% to +3.81% | +0.63% | +1.48% | +0.06% | -0.82% |
| 14 | 26 | base-p21776 | head-p21776 | 35935 | 36468 | +1.01% | -1.93% to +4.23% | +2.64% | +0.36% | +0.06% | +4.84% |
| 15 | 17 | base-p36160 | head-p36160 | 36009 | 35663 | -0.71% | -4.13% to +5.74% | +0.21% | +0.17% | +0.06% | -0.64% |
| 18 | 9 | base-p20288 | head-p20288 | 36666 | 37103 | +0.87% | -2.41% to +7.53% | +2.95% | -0.57% | +0.06% | +1.88% |
| 19 | 27 | base-p36576 | head-p36576 | 36490 | 37565 | +3.09% | -0.22% to +8.57% | +5.32% | +1.59% | +0.06% | +0.18% |
| 22 | 12 | base-p15536 | head-p15536 | 35624 | 36527 | +2.03% | -0.38% to +5.15% | +4.10% | +1.06% | +0.06% | +6.96% |
| 23 | 11 | base-p736 | head-p736 | 36342 | 36732 | +1.42% | -6.19% to +3.26% | -0.43% | +1.51% | +0.06% | -1.05% |
| 26 | 6 | base-p21008 | head-p21008 | 36023 | 35812 | -1.48% | -3.78% to +4.60% | -0.51% | -2.83% | +0.06% | +0.56% |
| 27 | 19 | base-p16608 | head-p16608 | 35886 | 36481 | +2.12% | -3.07% to +3.99% | +1.43% | +2.63% | +0.06% | +1.35% |
| 30 | 16 | base-p21424 | head-p21424 | 36148 | 36491 | -0.01% | -1.56% to +3.02% | +0.52% | -0.58% | +0.06% | +1.59% |
| 31 | 18 | base-p5904 | head-p5904 | 35506 | 36332 | +1.98% | -1.64% to +5.33% | +1.43% | +2.24% | +0.06% | +6.16% |
| 34 | 10 | base-p30992 | head-p30992 | 36335 | 36450 | +0.36% | -4.03% to +4.46% | +0.67% | +0.93% | +0.06% | +4.25% |
| 35 | 7 | base-p35808 | head-p35808 | 36427 | 37154 | +2.71% | -2.43% to +4.28% | +3.39% | +1.68% | +0.06% | +3.06% |
| 38 | 1 | base-p320 | head-p320 | 35892 | 35575 | +0.19% | -6.37% to +1.90% | +1.08% | -1.63% | +0.06% | +0.58% |
| 39 | 24 | base-p37296 | head-p37296 | 36411 | 36199 | -1.31% | -22.36% to +3.65% | +1.18% | -3.21% | +0.06% | +2.59% |
| 42 | 14 | base-p36880 | head-p36880 | 35788 | 36260 | +1.32% | -0.18% to +27.55% | +2.64% | +0.83% | +0.06% | +0.93% |
| 43 | 13 | base-p26176 | head-p26176 | 36888 | 36581 | -0.46% | -5.14% to +3.47% | +0.96% | -1.79% | +0.06% | +3.12% |
| 46 | 23 | base-p26592 | head-p26592 | 36371 | 36838 | +1.50% | -0.65% to +3.25% | +2.98% | +1.12% | +0.06% | +2.21% |
| 47 | 3 | base-p25824 | head-p25824 | 35956 | 36336 | +0.81% | -1.09% to +4.65% | +3.05% | -0.97% | +0.06% | +0.49% |
| 50 | 28 | base-p6320 | head-p6320 | 35636 | 36198 | +2.26% | -0.89% to +5.03% | +3.72% | +0.74% | +0.06% | +5.22% |
| 51 | 21 | base-p1088 | head-p1088 | 35790 | 36274 | +1.90% | -1.93% to +3.94% | +2.66% | +0.87% | +0.06% | +2.00% |
| 54 | 22 | base-p15888 | head-p15888 | 36431 | 36337 | -0.18% | -3.33% to +3.19% | +0.48% | +0.24% | +0.06% | +2.27% |
| 55 | 20 | base-p31408 | head-p31408 | 35941 | 36419 | +1.30% | -4.00% to +5.75% | +2.26% | +0.68% | +0.06% | +6.17% |

## Code aligned beyond 16 bytes

`base`: 4208 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 43, 16: 3897), 0 aligned beyond 16 bytes.

`head`: 4376 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 47, 16: 4061), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

