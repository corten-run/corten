# trend-2026-12-23: `plain` across placements, the gated run

Run sealed-v2-b8a9477d-c5ce-4651-8cfb-b32afb8c07ec, plan sha256 3855351566bd4d9fa1ef9cdb52555539e789cbfc4fbfed09f6e84514df442229, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 6f9c562ea181e8c0319b916b88441c8e40febd91, head d7ba133c9f929ec71b6db745e5b92b47db789505; CPU INTEL(R) XEON(R) GOLD 6548N, kernel 6.12.122+deb13-amd64. K = 13 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122301. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 10th smallest of the 13 placement medians and the lower bound the 4th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /private to the probe's configuration plain, no request header of its own: the record page for one visitor, about 6 KB, not kept. In the trend because it is the whole of a page's request: the connection, the routing, the stages, the handler, the page rendered and its headers written, so a cost added to any of them on this request's path shows here. Not read by it: a cost on a path this request does not take (a request body, a compressed answer, a stream, a patch, a session), which the two workloads together do not show either.

K = 13 is the smallest at which the sizing check passes from run sealed-v2-56069000-44e3-4c6e-ae6c-acfdaae309e7: normal 9284 failing draws of 200000, smoothed 9194 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-plain, as recorded | 13 of 13 | +0.08% | +0.34% | -0.31% | |
| aa-plain, labels swapped | | -0.08% | +0.32% | -0.34% | A/A: **resolved** |
| change-plain | 13 of 13 | +0.06% | +0.49% | -0.82% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -0.94% to +1.02% (standard deviation 0.56%); the change's: -1.41% to +1.57%.

- The margin, `plain`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 11 of 13 (resolution: 11; margin: 11) if the remaining placements are valid. All 13 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 10th value `< 0.01` | 11 | yes | yes |
| A/A labels swapped: resolution | 10th value `< 0.01` | 10 | yes | no |
| Change: margin | 10th value `< 0.01` | 11 | yes | yes |

## aa-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.08% | +0.34% | -0.31% | -0.94% to +1.02% | -0.08% | +0.32% | -0.34% |
| cycles, user | -0.00% | +0.83% | -0.32% | -0.75% to +2.96% | +0.00% | +0.32% | -0.83% |
| cycles, kernel | -0.03% | +0.19% | -0.24% | -1.09% to +0.95% | +0.03% | +0.24% | -0.19% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.57% | +0.55% | -1.03% | -1.24% to +1.46% | +0.58% | +1.04% | -0.55% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 12 | base-p15536 | base-p11808 | 30996 | 31259 | +1.02% | -1.33% to +3.03% | +2.96% | -0.14% | +0.00% | -1.03% |
| 4 | 10 | base-p30992 | base-p33184 | 31298 | 31403 | +0.08% | -1.40% to +2.38% | +0.96% | -0.24% | +0.00% | -1.11% |
| 5 | 2 | base-p15120 | base-p12160 | 31379 | 31430 | +0.29% | -1.65% to +1.01% | -0.09% | +0.12% | -0.00% | +1.09% |
| 8 | 4 | base-p40624 | base-p27648 | 31077 | 31317 | +0.47% | -3.26% to +1.38% | +0.83% | +0.07% | +0.00% | +0.55% |
| 9 | 7 | base-p35808 | base-p32464 | 31618 | 31516 | +0.25% | -1.54% to +1.44% | -0.43% | +0.55% | -0.00% | +0.29% |
| 12 | 13 | base-p26176 | base-p38000 | 31157 | 31275 | +0.34% | -1.69% to +2.46% | -0.00% | +0.22% | +0.00% | -0.79% |
| 13 | 11 | base-p736 | base-p22496 | 31601 | 31285 | -0.94% | -2.06% to -0.18% | -0.23% | -1.09% | -0.00% | +0.90% |
| 16 | 1 | base-p320 | base-p22848 | 31248 | 31198 | -0.08% | -3.27% to +1.29% | -0.32% | +0.19% | -0.00% | -0.49% |
| 17 | 8 | base-p5552 | base-p17680 | 30802 | 30952 | +0.72% | -1.72% to +1.81% | +0.62% | +0.95% | -0.00% | -0.57% |
| 20 | 3 | base-p25824 | base-p38336 | 31251 | 31093 | -0.70% | -2.90% to +1.60% | -0.75% | -0.18% | -0.00% | +1.46% |
| 21 | 5 | base-p10304 | base-p12880 | 31132 | 31135 | -0.31% | -3.22% to +3.44% | +0.82% | -1.07% | -0.00% | -1.24% |
| 24 | 6 | base-p21008 | base-p2192 | 31265 | 31057 | -0.51% | -2.62% to +1.02% | -0.72% | -0.40% | -0.00% | -0.85% |
| 25 | 9 | base-p20288 | base-p7008 | 31298 | 31376 | +0.02% | -0.38% to +1.09% | +0.94% | -0.03% | +0.00% | -1.22% |

## change-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.06% | +0.49% | -0.82% | -1.41% to +1.57% | -0.06% | +0.82% | -0.48% |
| cycles, user | +0.85% | +1.56% | -1.04% | -1.41% to +1.87% | -0.84% | +1.06% | -1.53% |
| cycles, kernel | -0.15% | -0.02% | -1.05% | -1.60% to +1.40% | +0.15% | +1.06% | +0.02% |
| instructions, user | -0.04% | -0.04% | -0.04% | -0.04% to -0.04% | +0.04% | +0.04% | +0.04% |
| L1 instruction-cache misses, user | +0.36% | +1.07% | -0.28% | -0.69% to +1.48% | -0.36% | +0.28% | -1.06% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 12 | base-p15536 | head-p15536 | 30892 | 30985 | +0.06% | -1.57% to +2.15% | +1.87% | -1.30% | -0.04% | +0.74% |
| 3 | 10 | base-p30992 | head-p30992 | 31149 | 30939 | -0.97% | -1.73% to +0.05% | -1.41% | -0.42% | -0.04% | +0.36% |
| 6 | 2 | base-p15120 | head-p15120 | 31205 | 31158 | -0.32% | -1.65% to +0.26% | -1.04% | +0.02% | -0.04% | +1.48% |
| 7 | 4 | base-p40624 | head-p40624 | 30887 | 31151 | +0.33% | -0.91% to +2.32% | +1.77% | -0.15% | -0.04% | +1.33% |
| 10 | 7 | base-p35808 | head-p35808 | 31576 | 31228 | -0.82% | -2.28% to -0.62% | -1.08% | -1.05% | -0.04% | +1.04% |
| 11 | 13 | base-p26176 | head-p26176 | 31341 | 31819 | +1.57% | -0.21% to +3.20% | +1.85% | +1.40% | -0.04% | -0.66% |
| 14 | 11 | base-p736 | head-p736 | 31218 | 30942 | -1.20% | -1.92% to +0.85% | -0.40% | -1.32% | -0.04% | +1.22% |
| 15 | 1 | base-p320 | head-p320 | 30966 | 31151 | +0.61% | -0.50% to +2.05% | +1.28% | +0.41% | -0.04% | -0.28% |
| 18 | 8 | base-p5552 | head-p5552 | 31047 | 31090 | +0.49% | -0.98% to +2.25% | +1.36% | -0.02% | -0.04% | -0.24% |
| 19 | 3 | base-p25824 | head-p25824 | 31379 | 31539 | -0.04% | -2.45% to +2.56% | +0.32% | -0.21% | -0.04% | +1.07% |
| 22 | 5 | base-p10304 | head-p10304 | 31197 | 31359 | +0.32% | -1.07% to +15.41% | +0.85% | -0.02% | -0.04% | -0.69% |
| 23 | 6 | base-p21008 | head-p21008 | 31522 | 31059 | -1.41% | -3.11% to +0.24% | -1.13% | -1.60% | -0.04% | -0.46% |
| 26 | 9 | base-p20288 | head-p20288 | 31299 | 31393 | +0.53% | -0.61% to +1.47% | +1.56% | -0.15% | -0.04% | +0.12% |

## Code aligned beyond 16 bytes

`base`: 4127 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 43, 16: 3816), 0 aligned beyond 16 bytes.

`head`: 4184 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 43, 16: 3873), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

