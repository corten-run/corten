# trend-2026-12-23: `plain` across placements, the gated run

Run sealed-v2-a25b315a-d88e-42c1-915d-5f2000de4325, plan sha256 e69458247c699e8f473f3132112a1455fa7223dd348f6b77c804dee66ec37ba2, inputs sha256 5b728c8c0a6e2db14edb034c307732232d4225732089f3dae0927d76bc3562d5 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 7ac04ffbc3d53ccda1479daab908396d757c1ee6, head d7ba133c9f929ec71b6db745e5b92b47db789505; CPU INTEL(R) XEON(R) GOLD 6548N, kernel 6.12.122+deb13-amd64. K = 11 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122301. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 9th smallest of the 11 placement medians and the lower bound the 3rd. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /private to the probe's configuration plain, no request header of its own: the record page for one visitor, about 6 KB, not kept. In the trend because it is the whole of a page's request: the connection, the routing, the stages, the handler, the page rendered and its headers written, so a cost added to any of them on this request's path shows here. Not read by it: a cost on a path this request does not take (a request body, a compressed answer, a stream, a patch, a session), which the two workloads together do not show either.

K = 11 is the smallest at which the sizing check passes from run sealed-v2-37a5dc72-6101-487b-affa-d314e2d11bf9: normal 4172 failing draws of 200000, smoothed 6219 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-plain, as recorded | 11 of 11 | -0.02% | +0.44% | -0.81% | |
| aa-plain, labels swapped | | +0.02% | +0.82% | -0.44% | A/A: **resolved** |
| change-plain | 11 of 11 | -0.64% | -0.39% | -0.89% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.46% to +0.56% (standard deviation 0.67%); the change's: -1.19% to +0.24%.

- The margin, `plain`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 10 of 11 (resolution: 10; margin: 10) if the remaining placements are valid. All 11 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 9th value `< 0.01` | 9 | yes | no |
| A/A labels swapped: resolution | 9th value `< 0.01` | 10 | yes | yes |
| Change: margin | 9th value `< 0.01` | 9 | yes | no |

## aa-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.02% | +0.44% | -0.81% | -1.46% to +0.56% | +0.02% | +0.82% | -0.44% |
| cycles, user | +0.19% | +1.03% | -1.21% | -2.14% to +1.25% | -0.19% | +1.22% | -1.02% |
| cycles, kernel | -0.14% | -0.02% | -0.59% | -1.25% to +0.41% | +0.14% | +0.60% | +0.02% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.15% | +0.85% | -0.71% | -1.57% to +1.15% | -0.15% | +0.71% | -0.84% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 10 | base-p30992 | base-p33184 | 31414 | 30835 | -1.46% | -3.05% to +0.18% | -2.14% | -0.59% | -0.00% | +1.15% |
| 4 | 11 | base-p736 | base-p22496 | 31151 | 31168 | +0.53% | -1.33% to +2.01% | -0.10% | +0.41% | +0.00% | -0.13% |
| 5 | 3 | base-p25824 | base-p38336 | 31293 | 31269 | +0.56% | -1.83% to +1.45% | +0.48% | +0.32% | -0.00% | -0.71% |
| 8 | 7 | base-p35808 | base-p32464 | 31547 | 31490 | +0.39% | -2.10% to +1.95% | +1.03% | -0.14% | +0.00% | -0.24% |
| 9 | 9 | base-p20288 | base-p7008 | 31291 | 31176 | -0.82% | -1.64% to +0.32% | -1.26% | -0.09% | -0.00% | +0.95% |
| 12 | 1 | base-p320 | base-p22848 | 31542 | 31661 | +0.44% | -2.45% to +2.71% | +1.25% | -0.02% | -0.00% | +0.34% |
| 13 | 6 | base-p21008 | base-p2192 | 31370 | 31357 | -0.32% | -1.04% to +0.86% | +0.19% | -0.94% | -0.00% | +0.85% |
| 16 | 2 | base-p15120 | base-p12160 | 31183 | 30930 | -0.68% | -1.58% to -0.14% | -1.21% | -0.45% | -0.00% | -0.93% |
| 17 | 4 | base-p40624 | base-p27648 | 31530 | 31341 | -0.81% | -4.87% to +0.29% | +0.22% | -1.25% | +0.00% | -1.57% |
| 20 | 5 | base-p10304 | base-p12880 | 31481 | 31399 | -0.02% | -2.22% to +1.99% | -0.27% | -0.06% | -0.00% | +0.83% |
| 21 | 8 | base-p5552 | base-p17680 | 31880 | 31726 | +0.05% | -3.01% to +2.51% | +1.05% | -0.57% | +0.00% | +0.15% |

## change-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.64% | -0.39% | -0.89% | -1.19% to +0.24% | +0.64% | +0.90% | +0.39% |
| cycles, user | -1.24% | -0.71% | -1.59% | -1.81% to -0.59% | +1.26% | +1.61% | +0.72% |
| cycles, kernel | -0.39% | +0.01% | -0.73% | -0.84% to +0.53% | +0.39% | +0.73% | -0.01% |
| instructions, user | -0.69% | -0.69% | -0.69% | -0.70% to -0.69% | +0.70% | +0.70% | +0.70% |
| L1 instruction-cache misses, user | +1.08% | +1.34% | +0.74% | +0.20% to +2.28% | -1.07% | -0.74% | -1.33% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 10 | base-p30992 | head-p30992 | 31342 | 31124 | -0.82% | -3.12% to +3.14% | -1.81% | -0.39% | -0.69% | +1.34% |
| 3 | 11 | base-p736 | head-p736 | 31105 | 30853 | -0.40% | -2.53% to +1.68% | -1.59% | +0.53% | -0.69% | +0.31% |
| 6 | 3 | base-p25824 | head-p25824 | 31231 | 30907 | -0.89% | -2.64% to +0.35% | -1.51% | -0.24% | -0.69% | +1.08% |
| 7 | 7 | base-p35808 | head-p35808 | 31459 | 31462 | -0.18% | -1.24% to +0.96% | -0.59% | +0.01% | -0.69% | +0.74% |
| 10 | 9 | base-p20288 | head-p20288 | 31190 | 30933 | -0.39% | -2.07% to +0.34% | -1.15% | -0.36% | -0.69% | +1.28% |
| 11 | 1 | base-p320 | head-p320 | 31582 | 31412 | -0.58% | -1.92% to +0.76% | -0.89% | -0.73% | -0.69% | +2.28% |
| 14 | 6 | base-p21008 | head-p21008 | 31264 | 30980 | -1.12% | -3.19% to +1.05% | -1.24% | -0.74% | -0.70% | +1.84% |
| 15 | 2 | base-p15120 | head-p15120 | 31230 | 30938 | -1.19% | -1.83% to +0.74% | -1.65% | -0.58% | -0.69% | +1.11% |
| 18 | 4 | base-p40624 | head-p40624 | 31208 | 31276 | +0.24% | -1.29% to +1.25% | -0.69% | +0.48% | -0.69% | +0.20% |
| 19 | 5 | base-p10304 | head-p10304 | 31308 | 31117 | -0.64% | -1.51% to +1.20% | -0.71% | -0.57% | -0.69% | +1.00% |
| 22 | 8 | base-p5552 | head-p5552 | 31762 | 31605 | -0.79% | -3.35% to +1.16% | -1.25% | -0.84% | -0.69% | +0.87% |

## Code aligned beyond 16 bytes

`base`: 4100 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3796), 0 aligned beyond 16 bytes.

`head`: 4184 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 43, 16: 3873), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

