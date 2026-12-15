# trend-2026-12-15: `unstaged` across placements, the gated run

Run sealed-v1-2981f35d-1251-420e-98d1-2427c08b682d, plan sha256 e9a8f51ba932ce152b7dff454dc4c3084494cc22eb192257f0dab9d8e7fb7ae0, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 0b961beb8a5537f2de275a64f3bac686b011f489, head 6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.117+deb13-amd64. K = 21 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121502. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 15th smallest of the 21 placement medians and the lower bound the 7th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 21 is the smallest at which the sizing check passes from run sealed-v1-735c15aa-42d1-475a-b60f-168a844b95b6: normal 8878 failing draws of 200000, smoothed 9212 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 21 of 21 | +0.11% | +0.64% | -0.33% | |
| aa-unstaged, labels swapped | | -0.11% | +0.33% | -0.63% | A/A: **resolved** |
| change-unstaged | 21 of 21 | +0.11% | +0.42% | -0.24% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.33% to +1.92% (standard deviation 0.79%); the change's: -2.04% to +1.16%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 17 of 21 (resolution: 17; margin: 17) if the remaining placements are valid. All 21 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 15th value `< 0.01` | 17 | yes | yes |
| A/A labels swapped: resolution | 15th value `< 0.01` | 16 | yes | no |
| Change: margin | 15th value `< 0.01` | 17 | yes | yes |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.11% | +0.64% | -0.33% | -1.33% to +1.92% | -0.11% | +0.33% | -0.63% |
| cycles, user | +1.19% | +2.33% | -1.53% | -3.08% to +4.47% | -1.16% | +1.56% | -2.28% |
| cycles, kernel | +0.11% | +0.43% | -0.40% | -1.48% to +1.60% | -0.11% | +0.41% | -0.43% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.01% to +0.01% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.45% | +1.61% | -1.38% | -4.99% to +3.22% | -0.45% | +1.40% | -1.59% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 16 | base-p21424 | base-p1840 | 23495 | 23248 | -1.33% | -4.20% to +4.32% | -1.91% | -0.66% | -0.00% | -4.42% |
| 4 | 13 | base-p26176 | base-p38000 | 23451 | 23513 | +0.61% | -2.90% to +3.44% | +2.04% | +0.08% | -0.00% | +3.22% |
| 5 | 5 | base-p10304 | base-p12880 | 23592 | 23544 | +0.09% | -3.51% to +5.09% | -2.58% | +1.60% | +0.00% | -4.99% |
| 8 | 18 | base-p5904 | base-p17280 | 23334 | 23403 | +0.64% | -0.59% to +3.60% | +2.00% | +0.09% | +0.00% | -1.04% |
| 9 | 7 | base-p35808 | base-p32464 | 23613 | 23136 | -0.83% | -2.99% to +1.18% | -3.08% | +0.11% | +0.01% | -2.34% |
| 12 | 9 | base-p20288 | base-p7008 | 23683 | 23908 | +0.43% | -1.53% to +1.32% | +2.59% | -0.58% | -0.00% | +2.75% |
| 13 | 20 | base-p31408 | base-p32768 | 23257 | 23499 | +0.88% | -1.41% to +4.01% | +3.53% | -0.42% | -0.00% | +1.02% |
| 16 | 17 | base-p36160 | base-p32064 | 23359 | 23317 | -0.45% | -2.36% to +1.72% | +2.69% | -1.48% | +0.00% | +2.98% |
| 17 | 6 | base-p21008 | base-p2192 | 23226 | 23096 | -0.41% | -3.80% to +1.08% | -3.06% | +0.15% | -0.00% | +0.45% |
| 20 | 8 | base-p5552 | base-p17680 | 22972 | 23253 | +1.70% | -2.05% to +3.74% | +4.47% | +0.78% | -0.01% | +1.24% |
| 21 | 11 | base-p736 | base-p22496 | 23112 | 23149 | +0.11% | -3.65% to +4.14% | +1.19% | +0.43% | +0.00% | -2.28% |
| 24 | 14 | base-p36880 | base-p27312 | 23172 | 23057 | -0.33% | -1.72% to +0.95% | -2.37% | +0.35% | +0.01% | -1.38% |
| 25 | 2 | base-p15120 | base-p12160 | 23210 | 23328 | +0.73% | -3.99% to +3.46% | +4.37% | -0.40% | -0.00% | +0.42% |
| 28 | 3 | base-p25824 | base-p38336 | 23517 | 23514 | +0.79% | -2.63% to +1.99% | -1.32% | +0.73% | +0.00% | -3.11% |
| 29 | 15 | base-p10720 | base-p12528 | 22972 | 22737 | +0.64% | -4.20% to +2.22% | -1.41% | +0.84% | +0.01% | -2.42% |
| 32 | 4 | base-p40624 | base-p27648 | 22961 | 23249 | +1.92% | -1.09% to +3.61% | +3.46% | +1.46% | +0.01% | +1.31% |
| 33 | 21 | base-p1088 | base-p22096 | 23207 | 23139 | -0.41% | -2.63% to +2.76% | -1.53% | -0.01% | -0.00% | +0.42% |
| 36 | 1 | base-p320 | base-p22848 | 23256 | 23338 | +0.20% | -1.58% to +2.07% | -0.73% | +0.52% | +0.00% | +2.17% |
| 37 | 10 | base-p30992 | base-p33184 | 23187 | 23174 | -0.19% | -0.94% to +2.87% | +2.33% | -0.70% | -0.00% | +2.12% |
| 40 | 12 | base-p15536 | base-p11808 | 23617 | 23571 | -0.08% | -1.75% to +4.92% | +1.33% | -0.44% | -0.00% | +1.61% |
| 41 | 19 | base-p16608 | base-p6592 | 23191 | 23176 | -0.49% | -2.83% to +2.15% | -2.93% | +0.40% | +0.00% | +3.05% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.11% | +0.42% | -0.24% | -2.04% to +1.16% | -0.11% | +0.24% | -0.42% |
| cycles, user | -0.68% | -0.04% | -1.96% | -4.61% to +2.70% | +0.69% | +2.00% | +0.04% |
| cycles, kernel | +0.44% | +0.92% | +0.07% | -2.31% to +1.45% | -0.43% | -0.07% | -0.91% |
| instructions, user | -0.44% | -0.44% | -0.45% | -0.46% to -0.44% | +0.45% | +0.45% | +0.44% |
| L1 instruction-cache misses, user | -0.97% | +0.14% | -2.90% | -4.87% to +2.23% | +1.01% | +3.00% | -0.14% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 16 | base-p21424 | head-p21424 | 23074 | 23393 | +1.16% | -1.34% to +4.89% | +1.66% | +1.21% | -0.44% | +1.58% |
| 3 | 13 | base-p26176 | head-p26176 | 23509 | 23076 | -2.04% | -6.40% to +0.09% | -4.61% | -1.20% | -0.44% | -4.87% |
| 6 | 5 | base-p10304 | head-p10304 | 23322 | 23498 | +1.08% | -1.30% to +3.34% | +0.97% | +0.97% | -0.45% | -3.83% |
| 7 | 18 | base-p5904 | head-p5904 | 23579 | 23148 | -1.59% | -3.95% to +2.29% | +0.16% | -2.31% | -0.45% | -0.09% |
| 10 | 7 | base-p35808 | head-p35808 | 23356 | 23416 | +0.12% | -3.73% to +2.28% | -2.70% | +1.45% | -0.45% | -2.90% |
| 11 | 9 | base-p20288 | head-p20288 | 23501 | 23203 | -0.30% | -3.86% to +0.51% | -2.74% | -0.04% | -0.44% | +0.64% |
| 14 | 20 | base-p31408 | head-p31408 | 23298 | 23572 | +0.87% | -0.14% to +3.69% | +2.70% | +0.39% | -0.45% | +0.66% |
| 15 | 17 | base-p36160 | head-p36160 | 23190 | 23272 | -0.00% | -3.82% to +2.68% | -1.96% | -0.59% | -0.45% | -1.88% |
| 18 | 6 | base-p21008 | head-p21008 | 23256 | 23344 | +0.02% | -3.35% to +2.35% | -0.49% | +0.30% | -0.44% | -0.56% |
| 19 | 8 | base-p5552 | head-p5552 | 23225 | 23243 | +0.11% | -1.62% to +2.25% | -0.04% | +0.34% | -0.45% | +0.14% |
| 22 | 11 | base-p736 | head-p736 | 22927 | 23055 | +0.42% | -1.62% to +2.54% | -1.88% | +1.23% | -0.44% | -2.63% |
| 23 | 14 | base-p36880 | head-p36880 | 23045 | 23069 | -0.24% | -2.58% to +2.28% | -2.02% | +0.78% | -0.44% | -3.09% |
| 26 | 2 | base-p15120 | head-p15120 | 22883 | 23033 | +0.42% | -4.25% to +4.41% | -0.68% | +0.92% | -0.46% | +0.54% |
| 27 | 3 | base-p25824 | head-p25824 | 23610 | 23150 | -1.46% | -3.51% to -0.09% | -3.36% | -1.21% | -0.45% | -1.70% |
| 30 | 15 | base-p10720 | head-p10720 | 23525 | 23226 | -0.92% | -3.02% to +0.75% | -1.46% | -0.95% | -0.44% | -3.27% |
| 31 | 4 | base-p40624 | head-p40624 | 23231 | 23426 | +0.48% | -1.93% to +2.82% | +0.77% | +0.44% | -0.44% | -3.71% |
| 34 | 21 | base-p1088 | head-p1088 | 23338 | 23469 | +0.94% | -2.82% to +2.85% | -0.29% | +1.32% | -0.44% | -0.62% |
| 35 | 1 | base-p320 | head-p320 | 23425 | 23501 | +0.30% | -6.08% to +2.66% | -0.59% | +0.46% | -0.44% | +2.23% |
| 38 | 10 | base-p30992 | head-p30992 | 23114 | 23468 | +0.85% | -2.47% to +4.17% | +1.01% | +1.24% | -0.45% | +0.35% |
| 39 | 12 | base-p15536 | head-p15536 | 23231 | 23147 | -0.43% | -4.76% to +3.00% | -1.96% | +0.07% | -0.44% | -3.90% |
| 42 | 19 | base-p16608 | head-p16608 | 23230 | 23327 | -0.03% | -0.81% to +1.12% | -2.41% | +0.77% | -0.46% | -0.97% |

## Code aligned beyond 16 bytes

`base`: 3855 input sections in `.text` (by alignment: 1: 164, 4: 78, 8: 33, 16: 3580), 0 aligned beyond 16 bytes.

`head`: 3886 input sections in `.text` (by alignment: 1: 166, 4: 78, 8: 33, 16: 3609), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

