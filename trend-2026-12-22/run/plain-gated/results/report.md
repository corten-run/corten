# trend-2026-12-22: `plain` across placements, the gated run

Run sealed-v2-a99c8f7d-a573-4b43-83e8-1fc938d2c09e, plan sha256 8ec0548893383ac3ac7dc0ee46e9332edf7d8a15263906cf4a73929e66b29676, inputs sha256 5b728c8c0a6e2db14edb034c307732232d4225732089f3dae0927d76bc3562d5 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 7ac04ffbc3d53ccda1479daab908396d757c1ee6, head 6f9c562ea181e8c0319b916b88441c8e40febd91; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.122+deb13-amd64. K = 26 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122201. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 18th smallest of the 26 placement medians and the lower bound the 9th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /private to the probe's configuration plain, no request header of its own: the record page for one visitor, about 6 KB, not kept. In the trend because it is the whole of a page's request: the connection, the routing, the stages, the handler, the page rendered and its headers written, so a cost added to any of them on this request's path shows here. Not read by it: a cost on a path this request does not take (a request body, a compressed answer, a stream, a patch, a session), which the two workloads together do not show either.

K = 26 is the smallest at which the sizing check passes from run sealed-v2-56e4f5fd-ba83-45a5-adb3-22eae3a9a06b: normal 4862 failing draws of 200000, smoothed 7691 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-plain, as recorded | 26 of 26 | +0.03% | +0.37% | -0.26% | |
| aa-plain, labels swapped | | -0.03% | +0.26% | -0.37% | A/A: **resolved** |
| change-plain | 26 of 26 | -0.38% | +0.09% | -0.59% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.86% to +1.97% (standard deviation 0.88%); the change's: -2.65% to +2.33%.

- The margin, `plain`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 21 of 26 (resolution: 21; margin: 21) if the remaining placements are valid. All 26 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 18th value `< 0.01` | 21 | yes | yes |
| A/A labels swapped: resolution | 18th value `< 0.01` | 21 | yes | yes |
| Change: margin | 18th value `< 0.01` | 19 | yes | no |

## aa-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.03% | +0.37% | -0.26% | -1.86% to +1.97% | -0.03% | +0.26% | -0.37% |
| cycles, user | -0.21% | +1.06% | -0.86% | -2.61% to +2.90% | +0.21% | +0.87% | -1.03% |
| cycles, kernel | +0.17% | +0.42% | -0.07% | -1.78% to +1.22% | -0.17% | +0.07% | -0.42% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.38% | +0.95% | -0.61% | -4.81% to +3.76% | -0.37% | +0.62% | -0.93% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 21 | base-p1088 | base-p22096 | 37766 | 37198 | -1.01% | -2.62% to +2.78% | -2.01% | -0.02% | -0.00% | -1.47% |
| 4 | 17 | base-p36160 | base-p32064 | 37206 | 37510 | +1.04% | -2.39% to +2.43% | +1.54% | +1.22% | +0.00% | +1.51% |
| 5 | 11 | base-p736 | base-p22496 | 37257 | 37300 | +0.13% | -1.31% to +1.68% | +1.67% | -0.94% | +0.00% | +2.11% |
| 8 | 4 | base-p40624 | base-p27648 | 37047 | 37233 | +0.40% | -3.52% to +2.10% | +0.26% | +0.51% | +0.00% | -4.81% |
| 9 | 10 | base-p30992 | base-p33184 | 37274 | 37000 | -0.38% | -3.44% to +2.09% | -1.10% | +0.13% | +0.00% | +0.58% |
| 12 | 8 | base-p5552 | base-p17680 | 37384 | 37225 | -0.91% | -3.72% to +3.20% | -1.16% | -0.74% | -0.00% | -1.55% |
| 13 | 3 | base-p25824 | base-p38336 | 37483 | 37745 | +0.37% | -2.92% to +1.92% | +0.75% | +0.10% | -0.00% | -0.29% |
| 16 | 7 | base-p35808 | base-p32464 | 37513 | 37287 | -0.05% | -2.38% to +1.63% | -1.18% | +0.56% | -0.00% | -1.62% |
| 17 | 24 | base-p37296 | base-p26896 | 37123 | 37294 | +0.51% | -4.41% to +1.60% | +1.06% | -0.07% | -0.00% | -0.25% |
| 20 | 15 | base-p10720 | base-p12528 | 37291 | 37147 | -0.26% | -1.49% to +2.23% | +0.13% | +0.35% | +0.00% | +1.26% |
| 21 | 5 | base-p10304 | base-p12880 | 37195 | 37210 | -0.22% | -2.35% to +1.47% | -0.86% | +0.21% | +0.00% | +2.13% |
| 24 | 25 | base-p11072 | base-p16224 | 37119 | 36552 | -1.86% | -4.15% to -1.11% | -2.26% | -1.78% | -0.00% | -1.50% |
| 25 | 2 | base-p15120 | base-p12160 | 37190 | 36528 | -1.72% | -3.57% to +0.47% | -2.61% | -1.00% | -0.00% | +0.49% |
| 28 | 14 | base-p36880 | base-p27312 | 37136 | 37743 | +1.97% | -0.52% to +3.00% | +2.90% | +1.17% | +0.00% | -0.61% |
| 29 | 16 | base-p21424 | base-p1840 | 36911 | 37163 | +0.86% | -2.96% to +3.33% | +1.15% | +0.59% | +0.00% | +0.27% |
| 32 | 18 | base-p5904 | base-p17280 | 37177 | 37455 | +1.41% | -1.93% to +4.29% | +1.46% | +0.93% | +0.00% | +0.97% |
| 33 | 20 | base-p31408 | base-p32768 | 37693 | 37715 | +0.12% | -2.19% to +1.09% | -0.62% | +0.28% | +0.00% | -1.04% |
| 36 | 19 | base-p16608 | base-p6592 | 37159 | 37563 | +0.92% | +0.01% to +2.47% | +1.61% | +0.36% | +0.00% | +2.33% |
| 37 | 26 | base-p21776 | base-p1440 | 37367 | 36996 | -0.89% | -3.77% to +1.11% | -1.21% | -0.54% | -0.00% | -1.52% |
| 40 | 1 | base-p320 | base-p22848 | 37653 | 37611 | -0.24% | -2.87% to +2.46% | -0.62% | +0.04% | -0.00% | +3.76% |
| 41 | 12 | base-p15536 | base-p11808 | 37415 | 37346 | -0.30% | -1.01% to +1.41% | -0.73% | +0.45% | -0.00% | -0.47% |
| 44 | 13 | base-p26176 | base-p38000 | 36749 | 36949 | +0.77% | -1.36% to +1.58% | +1.14% | +0.42% | +0.00% | +0.49% |
| 45 | 9 | base-p20288 | base-p7008 | 37223 | 37041 | -0.32% | -1.65% to +0.61% | -0.32% | -0.25% | -0.00% | +0.95% |
| 48 | 22 | base-p15888 | base-p11408 | 37388 | 37250 | +0.15% | -2.30% to +2.75% | +1.97% | -0.68% | -0.00% | +0.65% |
| 49 | 23 | base-p26592 | base-p37584 | 37364 | 37171 | -0.19% | -3.25% to +1.05% | -1.42% | +0.72% | +0.00% | -1.97% |
| 52 | 6 | base-p21008 | base-p2192 | 37170 | 36987 | +0.12% | -2.63% to +2.39% | -0.09% | -0.22% | -0.00% | +1.31% |

## change-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.38% | +0.09% | -0.59% | -2.65% to +2.33% | +0.38% | +0.60% | -0.09% |
| cycles, user | -1.25% | -0.47% | -1.84% | -4.47% to +2.67% | +1.27% | +1.88% | +0.48% |
| cycles, kernel | +0.19% | +0.60% | -0.28% | -2.13% to +2.20% | -0.19% | +0.29% | -0.60% |
| instructions, user | -0.66% | -0.66% | -0.66% | -0.66% to -0.66% | +0.67% | +0.67% | +0.67% |
| L1 instruction-cache misses, user | +0.16% | +0.98% | -0.68% | -3.12% to +4.89% | -0.15% | +0.69% | -0.97% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 21 | base-p1088 | head-p1088 | 37479 | 37436 | +0.11% | -1.99% to +1.75% | +0.06% | +0.46% | -0.66% | +0.98% |
| 3 | 17 | base-p36160 | head-p36160 | 37170 | 37325 | +0.60% | -2.30% to +2.20% | -0.54% | +1.30% | -0.66% | +1.78% |
| 6 | 11 | base-p736 | head-p736 | 37190 | 37211 | -0.30% | -0.86% to +2.13% | -1.58% | +0.32% | -0.66% | +0.20% |
| 7 | 4 | base-p40624 | head-p40624 | 37247 | 37578 | +0.92% | -0.61% to +3.27% | +0.42% | +0.90% | -0.66% | +0.11% |
| 10 | 10 | base-p30992 | head-p30992 | 37179 | 36673 | -1.20% | -3.67% to +0.27% | -2.92% | -0.30% | -0.66% | -3.12% |
| 11 | 8 | base-p5552 | head-p5552 | 37598 | 37703 | +0.56% | -2.57% to +1.92% | +0.78% | +0.37% | -0.66% | -2.43% |
| 14 | 3 | base-p25824 | head-p25824 | 37080 | 36786 | -0.30% | -3.06% to +0.74% | -1.75% | +0.08% | -0.66% | -1.63% |
| 15 | 7 | base-p35808 | head-p35808 | 37994 | 36920 | -2.65% | -4.34% to +1.07% | -4.47% | -2.13% | -0.66% | -2.86% |
| 18 | 24 | base-p37296 | head-p37296 | 37202 | 37399 | -0.17% | -3.45% to +1.69% | -0.47% | +0.10% | -0.66% | +1.03% |
| 19 | 15 | base-p10720 | head-p10720 | 37212 | 37433 | +1.41% | -3.69% to +2.47% | -0.07% | +2.20% | -0.66% | +2.73% |
| 22 | 5 | base-p10304 | head-p10304 | 37370 | 37051 | -1.11% | -2.82% to +1.01% | -2.80% | -0.31% | -0.66% | -0.34% |
| 23 | 25 | base-p11072 | head-p11072 | 37267 | 37104 | -0.52% | -1.41% to +1.64% | +0.26% | -0.44% | -0.66% | +1.91% |
| 26 | 2 | base-p15120 | head-p15120 | 37735 | 36717 | -1.99% | -3.87% to +0.19% | -3.35% | -1.23% | -0.66% | -0.77% |
| 27 | 14 | base-p36880 | head-p36880 | 37546 | 36982 | -1.32% | -4.15% to +1.36% | -2.35% | -0.28% | -0.66% | +0.80% |
| 30 | 16 | base-p21424 | head-p21424 | 37309 | 37073 | -0.11% | -2.25% to +0.66% | -0.92% | +0.28% | -0.66% | -0.71% |
| 31 | 18 | base-p5904 | head-p5904 | 37137 | 36960 | -0.57% | -1.81% to +1.62% | -0.89% | -0.30% | -0.66% | -1.08% |
| 34 | 20 | base-p31408 | head-p31408 | 37265 | 36992 | -0.86% | -1.77% to +1.41% | -2.17% | -0.05% | -0.66% | +1.94% |
| 35 | 19 | base-p16608 | head-p16608 | 37369 | 37096 | -0.81% | -2.77% to +0.13% | -1.63% | -0.50% | -0.66% | +0.90% |
| 38 | 26 | base-p21776 | head-p21776 | 37257 | 37065 | -1.06% | -3.27% to +0.84% | -2.62% | +0.60% | -0.66% | -0.68% |
| 39 | 1 | base-p320 | head-p320 | 37335 | 37635 | +0.62% | -0.70% to +1.26% | -0.75% | +1.10% | -0.66% | +1.93% |
| 42 | 12 | base-p15536 | head-p15536 | 37226 | 37739 | +1.50% | -2.30% to +4.06% | +1.38% | +1.63% | -0.66% | +0.52% |
| 43 | 13 | base-p26176 | head-p26176 | 37202 | 38036 | +2.33% | -2.30% to +4.89% | +2.67% | +1.97% | -0.66% | +4.89% |
| 46 | 9 | base-p20288 | head-p20288 | 37156 | 36908 | -0.45% | -2.13% to +2.20% | +0.17% | -1.20% | -0.66% | +1.72% |
| 47 | 22 | base-p15888 | head-p15888 | 36970 | 36776 | -0.59% | -1.36% to +1.42% | -1.84% | +1.08% | -0.66% | -0.20% |
| 50 | 23 | base-p26592 | head-p26592 | 37305 | 37152 | +0.09% | -4.02% to +2.17% | -2.13% | +0.75% | -0.66% | -2.52% |
| 51 | 6 | base-p21008 | head-p21008 | 37055 | 37009 | -0.59% | -2.22% to +0.70% | -1.60% | +0.07% | -0.66% | -0.68% |

## Code aligned beyond 16 bytes

`base`: 4100 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3796), 0 aligned beyond 16 bytes.

`head`: 4127 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 43, 16: 3816), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

