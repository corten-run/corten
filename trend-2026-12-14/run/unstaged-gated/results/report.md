# trend-2026-12-14: `unstaged` across placements, the gated run

Run sealed-v1-d5963e62-554b-4fc6-ac53-3ddd6200687d, plan sha256 24c3d31c76a786dc07c811ec573893a82afc4e85547a0c263fe5cf7d2f0e2169, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 124aafa8c937672c9bdc8f856751e51b8bb8a7ec, head 0b961beb8a5537f2de275a64f3bac686b011f489; CPU INTEL(R) XEON(R) GOLD 6548N, kernel 6.12.117+deb13-amd64. K = 13 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121402. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 10th smallest of the 13 placement medians and the lower bound the 4th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 13 is the smallest at which the sizing check passes from run sealed-v1-9303a1ef-aaf0-472a-8e8c-87450533b809: normal 5187 failing draws of 200000, smoothed 5060 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 13 of 13 | +0.21% | +0.61% | -0.46% | |
| aa-unstaged, labels swapped | | -0.21% | +0.46% | -0.60% | A/A: **resolved** |
| change-unstaged | 13 of 13 | -9.20% | -8.80% | -9.27% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.10% to +1.31% (standard deviation 0.78%); the change's: -9.70% to -8.15%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 12 of 13 (resolution: 12; margin: 12) if the remaining placements are valid. All 13 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 10th value `< 0.01` | 12 | yes | yes |
| A/A labels swapped: resolution | 10th value `< 0.01` | 11 | yes | no |
| Change: margin | 10th value `< 0.01` | 10 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.21% | +0.61% | -0.46% | -1.10% to +1.31% | -0.21% | +0.46% | -0.60% |
| cycles, user | +0.43% | +0.78% | -0.38% | -1.85% to +1.33% | -0.42% | +0.39% | -0.77% |
| cycles, kernel | -0.00% | +0.81% | -0.64% | -1.29% to +1.68% | +0.00% | +0.64% | -0.80% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.12% | +1.83% | -1.87% | -3.04% to +1.99% | +0.12% | +1.91% | -1.80% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 4 | base-p40624 | base-p27648 | 21510 | 21731 | +0.61% | -1.69% to +3.50% | -0.93% | +1.19% | +0.00% | -2.94% |
| 4 | 1 | base-p320 | base-p22848 | 21547 | 21597 | -0.46% | -1.82% to +2.59% | +0.84% | -0.71% | -0.00% | +1.99% |
| 5 | 13 | base-p26176 | base-p38000 | 21515 | 21709 | +1.31% | -3.13% to +3.66% | +0.43% | +1.68% | +0.00% | +1.19% |
| 8 | 2 | base-p15120 | base-p12160 | 21520 | 21426 | -0.45% | -4.00% to +0.22% | -0.38% | -0.85% | -0.00% | -0.12% |
| 9 | 7 | base-p35808 | base-p32464 | 21583 | 21436 | -0.97% | -3.51% to +1.06% | -0.84% | -0.64% | -0.00% | -1.87% |
| 12 | 12 | base-p15536 | base-p11808 | 21630 | 21315 | -1.10% | -3.42% to +0.76% | -1.85% | -1.29% | -0.00% | -1.63% |
| 13 | 11 | base-p736 | base-p22496 | 21416 | 21463 | +0.21% | -0.75% to +2.01% | +0.61% | -0.10% | +0.00% | +1.97% |
| 16 | 8 | base-p5552 | base-p17680 | 21523 | 21720 | +0.57% | -2.07% to +3.28% | -0.22% | +0.81% | +0.00% | -2.09% |
| 17 | 3 | base-p25824 | base-p38336 | 21636 | 21766 | +0.43% | -2.22% to +3.82% | +0.63% | +0.64% | +0.00% | +0.56% |
| 20 | 9 | base-p20288 | base-p7008 | 21523 | 21645 | +0.73% | -2.01% to +2.29% | -0.27% | +0.47% | +0.00% | +1.83% |
| 21 | 5 | base-p10304 | base-p12880 | 21442 | 21727 | +1.07% | -1.47% to +2.53% | +0.87% | +1.22% | +0.00% | -3.04% |
| 24 | 6 | base-p21008 | base-p2192 | 21681 | 21847 | -0.10% | -1.29% to +2.95% | +1.33% | -0.00% | -0.00% | +1.99% |
| 25 | 10 | base-p30992 | base-p33184 | 21557 | 21494 | -0.69% | -0.87% to +2.20% | +0.78% | -0.43% | -0.00% | -1.41% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -9.20% | -8.80% | -9.27% | -9.70% to -8.15% | +10.14% | +10.22% | +9.66% |
| cycles, user | -14.59% | -14.33% | -15.74% | -17.30% to -13.54% | +17.09% | +18.68% | +16.73% |
| cycles, kernel | -7.09% | -6.95% | -7.48% | -7.95% to -6.63% | +7.63% | +8.09% | +7.47% |
| instructions, user | -14.79% | -14.79% | -14.79% | -14.79% to -14.79% | +17.36% | +17.36% | +17.36% |
| L1 instruction-cache misses, user | -12.12% | -11.03% | -13.77% | -15.47% to -8.48% | +13.79% | +15.97% | +12.40% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 4 | base-p40624 | head-p40624 | 21623 | 19614 | -9.14% | -10.12% to -7.14% | -15.87% | -6.95% | -14.79% | -14.36% |
| 3 | 1 | base-p320 | head-p320 | 21617 | 19763 | -8.64% | -10.33% to -6.73% | -13.54% | -7.09% | -14.79% | -9.47% |
| 6 | 13 | base-p26176 | head-p26176 | 21723 | 19672 | -9.57% | -10.80% to -7.82% | -14.37% | -7.95% | -14.79% | -11.08% |
| 7 | 2 | base-p15120 | head-p15120 | 21504 | 19480 | -9.26% | -13.94% to -8.21% | -15.73% | -6.84% | -14.79% | -11.47% |
| 10 | 7 | base-p35808 | head-p35808 | 21374 | 19447 | -9.20% | -10.84% to -7.39% | -14.49% | -7.48% | -14.79% | -13.77% |
| 11 | 12 | base-p15536 | head-p15536 | 21562 | 19466 | -9.70% | -11.03% to -8.40% | -15.99% | -7.41% | -14.79% | -15.38% |
| 14 | 11 | base-p736 | head-p736 | 21301 | 19455 | -8.80% | -9.47% to -7.71% | -14.59% | -7.09% | -14.79% | -13.55% |
| 15 | 8 | base-p5552 | head-p5552 | 21462 | 19445 | -9.16% | -10.20% to -7.38% | -17.30% | -6.99% | -14.79% | -15.47% |
| 18 | 3 | base-p25824 | head-p25824 | 21690 | 19557 | -9.35% | -12.13% to -7.41% | -15.59% | -7.66% | -14.79% | -12.81% |
| 19 | 9 | base-p20288 | head-p20288 | 21393 | 19654 | -8.15% | -9.59% to -6.75% | -13.83% | -6.77% | -14.79% | -8.48% |
| 22 | 5 | base-p10304 | head-p10304 | 21533 | 19721 | -8.34% | -10.64% to -5.71% | -14.33% | -6.63% | -14.79% | -10.89% |
| 23 | 6 | base-p21008 | head-p21008 | 21630 | 19647 | -9.21% | -10.00% to -7.17% | -14.32% | -7.09% | -14.79% | -12.12% |
| 26 | 10 | base-p30992 | head-p30992 | 21555 | 19474 | -9.27% | -13.06% to -7.64% | -15.74% | -7.55% | -14.79% | -11.03% |

## Code aligned beyond 16 bytes

`base`: 3339 input sections in `.text` (by alignment: 1: 162, 4: 46, 8: 24, 16: 3107), 0 aligned beyond 16 bytes.

`head`: 3855 input sections in `.text` (by alignment: 1: 164, 4: 78, 8: 33, 16: 3580), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

