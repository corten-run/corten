# trend-2026-12-23: `unstaged` across placements, the gated run

Run sealed-v2-ff8a4c84-77fa-4fed-a491-36b6c6130d42, plan sha256 3855351566bd4d9fa1ef9cdb52555539e789cbfc4fbfed09f6e84514df442229, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 6f9c562ea181e8c0319b916b88441c8e40febd91, head d7ba133c9f929ec71b6db745e5b92b47db789505; CPU INTEL(R) XEON(R) GOLD 6548N, kernel 6.12.122+deb13-amd64. K = 8 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122302. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 7th smallest of the 8 placement medians and the lower bound the 2nd. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 8 is the smallest at which the sizing check passes from run sealed-v2-895d7914-0ddc-40c3-b283-7008ba61a41e: normal 5852 failing draws of 200000, smoothed 9851 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 8 of 8 | +0.07% | +0.71% | -0.21% | |
| aa-unstaged, labels swapped | | -0.07% | +0.21% | -0.70% | A/A: **resolved** |
| change-unstaged | 8 of 8 | +0.32% | +0.73% | -0.10% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -0.75% to +0.83% (standard deviation 0.50%); the change's: -0.33% to +1.14%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 8 of 8 (resolution: 7; margin: 8) if the remaining placements are valid. All 8 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 7th value `< 0.01` | 7 | yes | no |
| A/A labels swapped: resolution | 7th value `< 0.01` | 7 | yes | no |
| Change: margin | 7th value `< 0.01` | 8 | yes | yes |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.07% | +0.71% | -0.21% | -0.75% to +0.83% | -0.07% | +0.21% | -0.70% |
| cycles, user | +0.22% | +0.97% | -0.37% | -1.83% to +2.88% | -0.22% | +0.37% | -0.96% |
| cycles, kernel | +0.01% | +0.50% | -0.17% | -0.35% to +0.67% | -0.01% | +0.17% | -0.50% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.08% | +2.69% | -3.69% | -3.84% to +5.16% | +0.09% | +3.85% | -2.62% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 6 | base-p21008 | base-p2192 | 19311 | 19455 | +0.71% | -1.25% to +2.03% | -0.00% | +0.67% | +0.00% | +0.33% |
| 4 | 7 | base-p35808 | base-p32464 | 19473 | 19569 | +0.23% | -0.28% to +1.15% | +0.07% | +0.50% | +0.00% | -1.67% |
| 5 | 3 | base-p25824 | base-p38336 | 19625 | 19652 | -0.01% | -1.44% to +1.81% | +0.97% | -0.35% | +0.00% | +2.69% |
| 8 | 5 | base-p10304 | base-p12880 | 19627 | 19540 | -0.75% | -1.89% to +0.73% | -1.83% | -0.17% | -0.00% | -3.69% |
| 9 | 2 | base-p15120 | base-p12160 | 19662 | 19778 | +0.83% | -1.86% to +1.87% | +2.88% | +0.30% | +0.00% | +5.16% |
| 12 | 1 | base-p320 | base-p22848 | 19885 | 19741 | -0.21% | -1.12% to +1.00% | -0.37% | +0.02% | -0.00% | +1.02% |
| 13 | 4 | base-p40624 | base-p27648 | 19794 | 19801 | +0.09% | -0.74% to +1.04% | +0.37% | -0.00% | +0.00% | -0.49% |
| 16 | 8 | base-p5552 | base-p17680 | 19506 | 19541 | +0.05% | -1.22% to +6.12% | +0.38% | -0.13% | +0.00% | -3.84% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.32% | +0.73% | -0.10% | -0.33% to +1.14% | -0.32% | +0.11% | -0.73% |
| cycles, user | +0.33% | +0.71% | -0.03% | -0.64% to +0.86% | -0.32% | +0.03% | -0.70% |
| cycles, kernel | +0.25% | +0.82% | -0.05% | -0.78% to +0.85% | -0.25% | +0.05% | -0.81% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.89% | +1.99% | -3.32% | -3.43% to +3.34% | +0.90% | +3.43% | -1.94% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 6 | base-p21008 | head-p21008 | 19447 | 19682 | +0.73% | -1.47% to +2.71% | -0.03% | +0.85% | +0.00% | +0.98% |
| 3 | 7 | base-p35808 | head-p35808 | 19637 | 19617 | +0.23% | -0.96% to +2.68% | +0.36% | -0.05% | -0.00% | +1.99% |
| 6 | 3 | base-p25824 | head-p25824 | 19936 | 19984 | +0.41% | -0.41% to +1.15% | +0.86% | +0.04% | +0.00% | -0.14% |
| 7 | 5 | base-p10304 | head-p10304 | 19636 | 19629 | -0.10% | -1.55% to +2.34% | +0.06% | -0.03% | +0.00% | -1.64% |
| 10 | 2 | base-p15120 | head-p15120 | 19658 | 19693 | +0.10% | -1.06% to +1.41% | -0.64% | +0.47% | +0.00% | +3.34% |
| 11 | 1 | base-p320 | head-p320 | 19654 | 19781 | +1.14% | -1.74% to +1.80% | +0.71% | +0.77% | -0.00% | -2.88% |
| 14 | 4 | base-p40624 | head-p40624 | 19720 | 19754 | +0.49% | -1.18% to +1.11% | +0.46% | +0.82% | -0.00% | -3.32% |
| 15 | 8 | base-p5552 | head-p5552 | 19668 | 19532 | -0.33% | -2.95% to +0.95% | +0.30% | -0.78% | -0.00% | -3.43% |

## Code aligned beyond 16 bytes

`base`: 4127 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 43, 16: 3816), 0 aligned beyond 16 bytes.

`head`: 4184 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 43, 16: 3873), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

