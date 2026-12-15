# trend-2026-12-15: `unstaged` across placements, the gated run

Run sealed-v1-0346f11e-44ca-44f9-bb53-6b66037009e8, plan sha256 e9a8f51ba932ce152b7dff454dc4c3084494cc22eb192257f0dab9d8e7fb7ae0, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 0b961beb8a5537f2de275a64f3bac686b011f489, head 6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.117+deb13-amd64. K = 30 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121502. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 20th smallest of the 30 placement medians and the lower bound the 11th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 30 is the smallest at which the sizing check passes from run sealed-v1-aa5f43f7-75eb-45b8-b32c-5f549752bc5f: normal 7099 failing draws of 200000, smoothed 8337 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 30 of 30 | -0.08% | +0.33% | -0.51% | |
| aa-unstaged, labels swapped | | +0.08% | +0.52% | -0.32% | A/A: **resolved** |
| change-unstaged | 30 of 30 | -0.62% | -0.20% | -0.97% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.55% to +2.04% (standard deviation 0.87%); the change's: -2.30% to +1.49%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 24 of 30 (resolution: 24; margin: 24) if the remaining placements are valid. All 30 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 20th value `< 0.01` | 23 | yes | no |
| A/A labels swapped: resolution | 20th value `< 0.01` | 24 | yes | yes |
| Change: margin | 20th value `< 0.01` | 22 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.08% | +0.33% | -0.51% | -1.55% to +2.04% | +0.08% | +0.52% | -0.32% |
| cycles, user | -0.09% | +0.53% | -0.59% | -3.48% to +3.31% | +0.09% | +0.59% | -0.53% |
| cycles, kernel | +0.14% | +0.79% | -0.23% | -2.08% to +2.73% | -0.14% | +0.23% | -0.78% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.01% to +0.02% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.02% | +0.55% | -0.49% | -3.93% to +4.19% | -0.01% | +0.50% | -0.54% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 9 | base-p20288 | base-p7008 | 22817 | 23037 | +0.66% | -2.35% to +4.08% | +3.26% | -0.58% | +0.00% | -0.09% |
| 4 | 25 | base-p11072 | base-p16224 | 23065 | 23173 | +0.54% | -4.16% to +5.47% | +0.01% | +0.83% | +0.00% | -2.84% |
| 5 | 12 | base-p15536 | base-p11808 | 22871 | 22751 | -1.16% | -3.73% to +2.65% | -1.04% | -0.46% | -0.01% | +0.47% |
| 8 | 10 | base-p30992 | base-p33184 | 23246 | 23629 | +1.14% | -2.88% to +7.78% | +2.02% | +0.79% | +0.00% | +3.87% |
| 9 | 21 | base-p1088 | base-p22096 | 22977 | 22673 | +0.21% | -3.27% to +3.28% | -0.03% | -0.23% | +0.00% | -0.42% |
| 12 | 2 | base-p15120 | base-p12160 | 22995 | 23009 | -0.51% | -4.26% to +2.64% | -1.58% | -0.08% | -0.00% | +2.49% |
| 13 | 22 | base-p15888 | base-p11408 | 22890 | 22612 | -0.92% | -3.35% to +0.33% | -0.58% | -1.19% | -0.00% | -2.85% |
| 16 | 29 | base-p16960 | base-p6256 | 22990 | 22884 | -0.52% | -3.39% to +1.91% | +0.19% | -0.14% | +0.01% | -1.40% |
| 17 | 20 | base-p31408 | base-p32768 | 23097 | 22988 | -0.66% | -1.95% to +5.04% | -3.48% | +0.93% | -0.00% | -3.93% |
| 20 | 3 | base-p25824 | base-p38336 | 22685 | 23473 | +2.04% | +1.10% to +7.20% | +3.31% | +2.12% | -0.01% | +3.75% |
| 21 | 14 | base-p36880 | base-p27312 | 23076 | 23318 | +1.08% | -2.21% to +2.83% | +1.79% | +1.12% | -0.00% | +4.19% |
| 24 | 18 | base-p5904 | base-p17280 | 22905 | 23159 | -0.18% | -1.67% to +2.04% | +0.92% | +0.12% | -0.00% | +3.90% |
| 25 | 30 | base-p31760 | base-p36528 | 23590 | 23360 | -0.37% | -2.11% to +3.29% | -0.10% | -0.62% | -0.00% | +3.63% |
| 28 | 8 | base-p5552 | base-p17680 | 23180 | 22987 | -0.08% | -2.84% to +2.74% | -0.56% | +0.73% | +0.00% | -2.90% |
| 29 | 13 | base-p26176 | base-p38000 | 23231 | 22824 | -0.90% | -5.71% to +2.55% | +0.85% | -1.19% | +0.02% | -0.35% |
| 32 | 7 | base-p35808 | base-p32464 | 22789 | 22735 | -0.26% | -1.84% to +1.07% | -1.21% | +0.16% | +0.00% | +0.98% |
| 33 | 16 | base-p21424 | base-p1840 | 22985 | 22995 | +0.33% | -1.94% to +4.27% | +0.70% | +0.27% | +0.00% | -1.84% |
| 36 | 11 | base-p736 | base-p22496 | 23350 | 22956 | -1.02% | -4.42% to +0.88% | -1.13% | -1.45% | -0.00% | +0.33% |
| 37 | 26 | base-p21776 | base-p1440 | 23265 | 23026 | -1.55% | -4.32% to +5.08% | -0.90% | -2.08% | -0.00% | +0.55% |
| 40 | 19 | base-p16608 | base-p6592 | 23363 | 23053 | -1.24% | -3.69% to +4.05% | -0.08% | -1.26% | +0.00% | +1.95% |
| 41 | 23 | base-p26592 | base-p37584 | 23357 | 23458 | -0.02% | -1.41% to +3.38% | -3.03% | +1.75% | +0.00% | +1.58% |
| 44 | 4 | base-p40624 | base-p27648 | 22727 | 22822 | +0.34% | -2.78% to +3.30% | -0.61% | +0.60% | -0.01% | -1.66% |
| 45 | 5 | base-p10304 | base-p12880 | 23120 | 23403 | +0.54% | -2.15% to +2.82% | -0.59% | +1.70% | +0.00% | +0.13% |
| 48 | 24 | base-p37296 | base-p26896 | 22998 | 23167 | +0.55% | -2.54% to +2.19% | +2.08% | +0.04% | +0.00% | -0.87% |
| 49 | 6 | base-p21008 | base-p2192 | 23065 | 23413 | +0.51% | -1.90% to +3.67% | +0.53% | +0.85% | -0.01% | -3.46% |
| 52 | 28 | base-p6320 | base-p16928 | 22581 | 22618 | -0.09% | -2.58% to +1.82% | -1.48% | +0.91% | -0.00% | -1.38% |
| 53 | 1 | base-p320 | base-p22848 | 23461 | 23296 | -1.04% | -3.30% to +3.43% | -0.21% | -1.06% | -0.00% | -0.29% |
| 56 | 15 | base-p10720 | base-p12528 | 23020 | 23063 | +0.12% | -0.87% to +3.90% | +1.98% | +0.81% | -0.00% | +0.20% |
| 57 | 17 | base-p36160 | base-p32064 | 22869 | 23232 | +1.63% | -0.54% to +4.69% | +0.57% | +2.73% | +0.00% | +1.03% |
| 60 | 27 | base-p36576 | base-p31712 | 23534 | 23272 | -0.65% | -3.14% to +2.31% | -1.01% | -0.42% | +0.00% | -0.49% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.62% | -0.20% | -0.97% | -2.30% to +1.49% | +0.63% | +0.98% | +0.21% |
| cycles, user | -1.75% | -1.14% | -2.65% | -5.74% to +1.20% | +1.79% | +2.73% | +1.15% |
| cycles, kernel | -0.34% | +0.32% | -0.61% | -1.82% to +2.19% | +0.34% | +0.62% | -0.32% |
| instructions, user | -0.44% | -0.44% | -0.45% | -0.45% to -0.43% | +0.45% | +0.45% | +0.45% |
| L1 instruction-cache misses, user | -1.63% | -0.39% | -2.31% | -7.19% to +3.95% | +1.66% | +2.39% | +0.39% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 9 | base-p20288 | head-p20288 | 22998 | 23054 | -0.37% | -5.43% to +3.90% | -2.45% | -0.90% | -0.45% | -3.70% |
| 3 | 25 | base-p11072 | head-p11072 | 23261 | 22818 | -1.72% | -4.88% to +2.86% | -4.91% | -0.50% | -0.44% | -3.47% |
| 6 | 12 | base-p15536 | head-p15536 | 23034 | 22886 | +0.12% | -4.31% to +2.65% | -1.38% | +0.32% | -0.44% | -3.38% |
| 7 | 10 | base-p30992 | head-p30992 | 23337 | 22995 | +0.46% | -3.54% to +2.43% | +0.25% | +0.59% | -0.45% | +0.97% |
| 10 | 21 | base-p1088 | head-p1088 | 23327 | 23410 | -0.20% | -2.28% to +2.32% | -0.05% | -0.21% | -0.45% | -0.34% |
| 11 | 2 | base-p15120 | head-p15120 | 23000 | 22746 | -0.63% | -6.14% to +1.87% | +0.33% | -0.65% | -0.45% | -0.24% |
| 14 | 22 | base-p15888 | head-p15888 | 22699 | 22897 | +1.35% | -1.51% to +3.25% | -0.02% | +1.21% | -0.44% | -3.34% |
| 15 | 29 | base-p16960 | head-p16960 | 23175 | 22991 | -0.97% | -3.51% to +1.56% | -0.07% | -1.21% | -0.45% | -2.55% |
| 18 | 20 | base-p31408 | head-p31408 | 22950 | 22632 | -1.17% | -5.87% to +0.27% | -2.73% | -0.37% | -0.44% | -2.60% |
| 19 | 3 | base-p25824 | head-p25824 | 22933 | 22925 | -0.01% | -1.55% to +3.93% | -1.83% | +0.59% | -0.44% | -1.55% |
| 22 | 14 | base-p36880 | head-p36880 | 23078 | 22863 | -1.53% | -7.12% to +3.82% | -3.14% | -0.61% | -0.44% | -2.00% |
| 23 | 18 | base-p5904 | head-p5904 | 23071 | 22811 | -1.11% | -3.12% to +1.31% | -2.81% | -0.10% | -0.45% | +0.25% |
| 26 | 30 | base-p31760 | head-p31760 | 22786 | 22532 | -1.76% | -4.59% to +2.17% | -2.65% | -0.97% | -0.44% | -0.31% |
| 27 | 8 | base-p5552 | head-p5552 | 22820 | 22599 | -0.84% | -4.92% to +2.15% | -5.74% | +0.46% | -0.45% | -7.19% |
| 30 | 13 | base-p26176 | head-p26176 | 23015 | 22831 | -1.13% | -4.41% to +2.65% | -3.70% | -0.42% | -0.44% | +0.86% |
| 31 | 7 | base-p35808 | head-p35808 | 22941 | 22679 | -0.12% | -2.26% to +1.35% | -3.79% | +0.51% | -0.44% | -2.12% |
| 34 | 16 | base-p21424 | head-p21424 | 22696 | 22585 | -0.61% | -2.65% to +2.98% | +1.06% | -0.83% | -0.45% | -3.18% |
| 35 | 11 | base-p736 | head-p736 | 22942 | 22816 | -0.68% | -3.87% to +2.13% | -3.17% | -0.37% | -0.43% | +0.93% |
| 38 | 26 | base-p21776 | head-p21776 | 23237 | 22597 | -2.30% | -7.42% to +1.09% | -3.50% | -1.82% | -0.44% | -1.39% |
| 39 | 19 | base-p16608 | head-p16608 | 23073 | 22884 | -1.02% | -1.83% to +1.50% | -1.68% | -0.74% | -0.43% | +3.95% |
| 42 | 23 | base-p26592 | head-p26592 | 22737 | 22972 | +1.49% | -2.46% to +7.65% | -1.47% | +2.19% | -0.45% | -0.08% |
| 43 | 4 | base-p40624 | head-p40624 | 23072 | 22793 | -1.62% | -5.08% to +2.49% | -3.69% | -1.05% | -0.44% | -1.56% |
| 46 | 5 | base-p10304 | head-p10304 | 23038 | 23281 | +0.76% | -3.65% to +3.07% | +1.04% | +1.08% | -0.44% | +0.08% |
| 47 | 24 | base-p37296 | head-p37296 | 22796 | 23068 | +0.98% | -0.93% to +4.64% | +1.20% | +1.06% | -0.45% | -1.52% |
| 50 | 6 | base-p21008 | head-p21008 | 23270 | 23032 | -0.10% | -4.90% to +1.64% | +0.16% | -0.31% | -0.44% | -2.31% |
| 51 | 28 | base-p6320 | head-p6320 | 23387 | 23166 | -0.45% | -2.84% to +3.44% | -1.14% | -0.14% | -0.45% | -2.80% |
| 54 | 1 | base-p320 | head-p320 | 22983 | 22848 | -0.86% | -1.90% to +1.09% | -2.54% | +0.38% | -0.45% | -3.18% |
| 55 | 15 | base-p10720 | head-p10720 | 22954 | 22832 | -0.22% | -2.27% to +2.50% | -1.28% | -0.63% | -0.44% | -0.39% |
| 58 | 17 | base-p36160 | head-p36160 | 22874 | 22956 | +1.19% | -0.94% to +3.08% | +0.55% | +1.82% | -0.45% | -1.70% |
| 59 | 27 | base-p36576 | head-p36576 | 23188 | 22754 | -1.74% | -3.87% to +1.06% | -2.55% | -1.66% | -0.45% | -2.14% |

## Code aligned beyond 16 bytes

`base`: 3855 input sections in `.text` (by alignment: 1: 164, 4: 78, 8: 33, 16: 3580), 0 aligned beyond 16 bytes.

`head`: 3886 input sections in `.text` (by alignment: 1: 166, 4: 78, 8: 33, 16: 3609), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

