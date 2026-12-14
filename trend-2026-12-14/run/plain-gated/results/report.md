# trend-2026-12-14: `plain` across placements, the gated run

Run sealed-v1-4961cf44-c691-4e49-a71f-304261f1f67a, plan sha256 24c3d31c76a786dc07c811ec573893a82afc4e85547a0c263fe5cf7d2f0e2169, inputs sha256 2a0e7316f363c8941c51c18e4d97c55577f199f26e953d87dc6205e7cbef814f (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 124aafa8c937672c9bdc8f856751e51b8bb8a7ec, head 0b961beb8a5537f2de275a64f3bac686b011f489; CPU INTEL(R) XEON(R) GOLD 6548N, kernel 6.12.117+deb13-amd64. K = 8 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121401. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 7th smallest of the 8 placement medians and the lower bound the 2nd. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /private to the probe's configuration plain, no request header of its own: the record page for one visitor, about 6 KB, not kept. In the trend because it is the whole of a page's request: the connection, the routing, the stages, the handler, the page rendered and its headers written, so a cost added to any of them on this request's path shows here. Not read by it: a cost on a path this request does not take (a request body, a compressed answer, a stream, a patch, a session), which the two workloads together do not show either.

K = 8 is the smallest at which the sizing check passes from run sealed-v1-ba2258f4-be2c-4dfc-8491-fae42c418313: normal 5447 failing draws of 200000, smoothed 4271 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-plain, as recorded | 8 of 8 | -0.17% | +0.55% | -0.48% | |
| aa-plain, labels swapped | | +0.17% | +0.48% | -0.54% | A/A: **resolved** |
| change-plain | 8 of 8 | -8.63% | -8.00% | -9.06% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -0.63% to +1.02% (standard deviation 0.58%); the change's: -9.17% to -7.70%.

- The margin, `plain`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 8 of 8 (resolution: 8; margin: 8) if the remaining placements are valid. All 8 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 7th value `< 0.01` | 8 | yes | yes |
| A/A labels swapped: resolution | 7th value `< 0.01` | 7 | yes | no |
| Change: margin | 7th value `< 0.01` | 7 | yes | no |

## aa-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.17% | +0.55% | -0.48% | -0.63% to +1.02% | +0.17% | +0.48% | -0.54% |
| cycles, user | -0.05% | +1.02% | -0.74% | -1.00% to +1.18% | +0.05% | +0.75% | -1.01% |
| cycles, kernel | +0.22% | +0.89% | -0.51% | -0.58% to +0.91% | -0.22% | +0.51% | -0.88% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -1.01% | +0.31% | -1.39% | -2.26% to +1.50% | +1.02% | +1.41% | -0.31% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 7 | base-p35808 | base-p32464 | 34285 | 34208 | -0.63% | -3.17% to +1.37% | -0.16% | -0.58% | -0.00% | -1.39% |
| 4 | 2 | base-p15120 | base-p12160 | 34514 | 34729 | +0.55% | +0.05% to +2.25% | +1.02% | +0.43% | +0.00% | -0.24% |
| 5 | 6 | base-p21008 | base-p2192 | 34476 | 34603 | +0.41% | -0.63% to +1.17% | +0.06% | +0.52% | +0.00% | +0.31% |
| 8 | 4 | base-p40624 | base-p27648 | 34381 | 34415 | -0.48% | -1.54% to +1.68% | +0.14% | -0.51% | +0.00% | -2.26% |
| 9 | 5 | base-p10304 | base-p12880 | 34569 | 34467 | -0.16% | -1.14% to +1.27% | -0.65% | +0.91% | -0.00% | -0.99% |
| 12 | 3 | base-p25824 | base-p38336 | 34472 | 34810 | +1.02% | -0.51% to +2.68% | +1.18% | +0.89% | -0.00% | -1.11% |
| 13 | 8 | base-p5552 | base-p17680 | 34521 | 34421 | -0.19% | -2.28% to +0.69% | -1.00% | -0.38% | +0.00% | -1.02% |
| 16 | 1 | base-p320 | base-p22848 | 34499 | 34458 | -0.34% | -0.80% to +0.68% | -0.74% | +0.01% | +0.00% | +1.50% |

## change-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -8.63% | -8.00% | -9.06% | -9.17% to -7.70% | +9.45% | +9.96% | +8.70% |
| cycles, user | -13.10% | -12.63% | -13.87% | -14.86% to -12.58% | +15.08% | +16.10% | +14.45% |
| cycles, kernel | -5.05% | -4.60% | -5.69% | -5.86% to -4.05% | +5.32% | +6.04% | +4.83% |
| instructions, user | -11.09% | -11.09% | -11.09% | -11.09% to -11.09% | +12.47% | +12.47% | +12.47% |
| L1 instruction-cache misses, user | -10.21% | -9.28% | -11.01% | -11.26% to -8.39% | +11.38% | +12.37% | +10.23% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 7 | base-p35808 | head-p35808 | 34413 | 31451 | -8.43% | -8.87% to -7.58% | -13.12% | -5.10% | -11.09% | -11.01% |
| 3 | 2 | base-p15120 | head-p15120 | 34330 | 31335 | -8.69% | -9.41% to -7.89% | -13.09% | -5.86% | -11.09% | -9.28% |
| 6 | 6 | base-p21008 | head-p21008 | 34537 | 31726 | -7.70% | -9.77% to -6.83% | -12.58% | -4.05% | -11.09% | -9.82% |
| 7 | 4 | base-p40624 | head-p40624 | 34475 | 31389 | -9.06% | -9.91% to -6.76% | -14.86% | -4.90% | -11.09% | -10.52% |
| 10 | 5 | base-p10304 | head-p10304 | 34726 | 31522 | -9.17% | -27.95% to -7.16% | -13.87% | -5.69% | -11.09% | -9.91% |
| 11 | 3 | base-p25824 | head-p25824 | 34476 | 31809 | -8.00% | -8.82% to -6.94% | -12.63% | -4.60% | -11.09% | -11.26% |
| 14 | 8 | base-p5552 | head-p5552 | 34394 | 31436 | -8.58% | -10.19% to -6.83% | -13.46% | -5.01% | -11.09% | -10.97% |
| 15 | 1 | base-p320 | head-p320 | 34677 | 31710 | -8.71% | -9.66% to -7.37% | -12.82% | -5.22% | -11.09% | -8.39% |

## Code aligned beyond 16 bytes

`base`: 3339 input sections in `.text` (by alignment: 1: 162, 4: 46, 8: 24, 16: 3107), 0 aligned beyond 16 bytes.

`head`: 3855 input sections in `.text` (by alignment: 1: 164, 4: 78, 8: 33, 16: 3580), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

