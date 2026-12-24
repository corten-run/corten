# trend-2026-12-23: `unstaged` across placements, the gated run

Run sealed-v2-8987a036-0e06-4c90-b71d-90c3efde02e0, plan sha256 e69458247c699e8f473f3132112a1455fa7223dd348f6b77c804dee66ec37ba2, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 7ac04ffbc3d53ccda1479daab908396d757c1ee6, head d7ba133c9f929ec71b6db745e5b92b47db789505; CPU INTEL(R) XEON(R) GOLD 6548N, kernel 6.12.122+deb13-amd64. K = 11 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122302. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 9th smallest of the 11 placement medians and the lower bound the 3rd. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 11 is the smallest at which the sizing check passes from run sealed-v2-8e8fcaf7-3aa9-4b96-8ce9-6b5cbb9260b6: normal 6229 failing draws of 200000, smoothed 5891 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 11 of 11 | +0.05% | +0.67% | -0.83% | |
| aa-unstaged, labels swapped | | -0.05% | +0.84% | -0.67% | A/A: **resolved** |
| change-unstaged | 11 of 11 | +0.02% | +0.32% | -0.69% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -0.90% to +1.02% (standard deviation 0.72%); the change's: -1.48% to +1.37%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 11 of 11 (resolution: 11; margin: 11) if the remaining placements are valid. All 11 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 9th value `< 0.01` | 11 | yes | yes |
| A/A labels swapped: resolution | 9th value `< 0.01` | 9 | yes | no |
| Change: margin | 9th value `< 0.01` | 9 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.05% | +0.67% | -0.83% | -0.90% to +1.02% | -0.05% | +0.84% | -0.67% |
| cycles, user | -0.18% | +0.93% | -1.94% | -2.43% to +1.86% | +0.18% | +1.98% | -0.92% |
| cycles, kernel | +0.13% | +0.76% | -0.35% | -0.85% to +1.38% | -0.13% | +0.35% | -0.75% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.33% | +1.20% | -1.48% | -3.87% to +5.28% | -0.33% | +1.51% | -1.18% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 11 | base-p736 | base-p22496 | 19693 | 19704 | +0.05% | -0.58% to +1.61% | -0.61% | +0.13% | +0.00% | -1.48% |
| 4 | 1 | base-p320 | base-p22848 | 19613 | 19693 | +0.45% | -1.18% to +2.32% | +0.59% | +0.47% | -0.00% | -0.43% |
| 5 | 4 | base-p40624 | base-p27648 | 19250 | 19447 | +1.02% | -0.65% to +2.20% | +0.93% | +1.38% | +0.00% | -3.87% |
| 8 | 7 | base-p35808 | base-p32464 | 19562 | 19484 | +0.02% | -1.93% to +1.05% | +0.75% | -0.07% | -0.00% | +1.11% |
| 9 | 8 | base-p5552 | base-p17680 | 19430 | 19636 | +0.44% | -0.87% to +2.40% | +1.47% | +0.23% | -0.00% | +1.01% |
| 12 | 6 | base-p21008 | base-p2192 | 19619 | 19513 | -0.83% | -2.17% to +1.75% | -2.23% | -0.35% | -0.00% | +1.92% |
| 13 | 9 | base-p20288 | base-p7008 | 19456 | 19559 | +0.67% | -0.37% to +1.42% | -0.18% | +0.77% | +0.00% | +1.20% |
| 16 | 3 | base-p25824 | base-p38336 | 19502 | 19447 | -0.26% | -1.22% to +1.10% | -1.94% | +0.03% | +0.00% | -0.76% |
| 17 | 2 | base-p15120 | base-p12160 | 19570 | 19480 | -0.90% | -1.53% to +2.41% | -0.55% | -0.85% | -0.00% | -3.41% |
| 20 | 5 | base-p10304 | base-p12880 | 19448 | 19666 | +1.02% | -0.90% to +2.89% | +1.86% | +0.76% | +0.00% | +5.28% |
| 21 | 10 | base-p30992 | base-p33184 | 19744 | 19561 | -0.87% | -5.69% to -0.02% | -2.43% | -0.57% | +0.00% | +0.33% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.02% | +0.32% | -0.69% | -1.48% to +1.37% | -0.02% | +0.69% | -0.32% |
| cycles, user | +0.35% | +2.32% | +0.28% | -1.48% to +3.47% | -0.35% | -0.28% | -2.27% |
| cycles, kernel | -0.21% | +0.07% | -0.55% | -1.83% to +0.91% | +0.21% | +0.55% | -0.07% |
| instructions, user | -0.01% | -0.01% | -0.01% | -0.01% to -0.01% | +0.01% | +0.01% | +0.01% |
| L1 instruction-cache misses, user | -0.16% | +1.60% | -2.18% | -2.42% to +2.43% | +0.17% | +2.23% | -1.57% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 11 | base-p736 | head-p736 | 19484 | 19475 | +0.04% | -1.87% to +1.59% | -0.36% | +0.07% | -0.01% | -0.16% |
| 3 | 1 | base-p320 | head-p320 | 19677 | 19514 | -0.70% | -1.67% to +0.74% | +0.35% | -1.05% | -0.01% | +1.19% |
| 6 | 4 | base-p40624 | head-p40624 | 19542 | 19549 | -0.20% | -3.03% to +2.18% | +2.10% | -0.18% | -0.01% | -0.60% |
| 7 | 7 | base-p35808 | head-p35808 | 19416 | 19571 | +0.32% | -2.14% to +1.79% | +2.62% | -0.41% | -0.01% | +1.99% |
| 10 | 8 | base-p5552 | head-p5552 | 19643 | 19623 | +0.10% | -2.11% to +1.64% | +2.32% | -0.55% | -0.01% | -1.67% |
| 11 | 6 | base-p21008 | head-p21008 | 19489 | 19368 | -0.69% | -1.52% to +1.32% | -1.48% | -0.21% | -0.01% | -2.42% |
| 14 | 9 | base-p20288 | head-p20288 | 19642 | 19740 | +0.02% | -1.86% to +2.65% | +0.30% | -0.05% | -0.01% | +1.02% |
| 15 | 3 | base-p25824 | head-p25824 | 19618 | 19746 | +0.70% | -0.76% to +2.65% | +0.82% | +0.74% | -0.01% | +1.60% |
| 18 | 2 | base-p15120 | head-p15120 | 19564 | 19525 | -0.29% | -1.38% to +2.54% | +0.32% | -0.53% | -0.01% | -2.18% |
| 19 | 5 | base-p10304 | head-p10304 | 19424 | 19643 | +1.37% | -1.18% to +2.54% | +3.47% | +0.91% | -0.01% | +2.43% |
| 22 | 10 | base-p30992 | head-p30992 | 19763 | 19439 | -1.48% | -2.81% to +0.67% | +0.28% | -1.83% | -0.01% | -2.23% |

## Code aligned beyond 16 bytes

`base`: 4100 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3796), 0 aligned beyond 16 bytes.

`head`: 4184 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 43, 16: 3873), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

