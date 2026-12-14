# trend-2026-12-14: `unstaged` across placements, the gated run

Run sealed-v1-46809ced-0ad0-4fd9-a64e-a6c2e6bb5071, plan sha256 bc7a06e68b398e4e32a6ce84eb9ef530efd3311b17abcb4896244ea9708462db, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 940e4df7f97254624cc2f5b06c687a49f13ae02f, head 0b961beb8a5537f2de275a64f3bac686b011f489; CPU INTEL(R) XEON(R) GOLD 6548N, kernel 6.12.117+deb13-amd64. K = 11 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121402. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 9th smallest of the 11 placement medians and the lower bound the 3rd. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 11 is the smallest at which the sizing check passes from run sealed-v1-92340c9b-dba6-4cce-90b8-de0fe48decf6: normal 2112 failing draws of 200000, smoothed 1632 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 11 of 11 | -0.47% | -0.13% | -0.93% | |
| aa-unstaged, labels swapped | | +0.47% | +0.94% | +0.13% | A/A: **resolved** |
| change-unstaged | 11 of 11 | +0.06% | +0.79% | -0.84% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.07% to +0.49% (standard deviation 0.48%); the change's: -1.14% to +1.20%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 10 of 11 (resolution: 10; margin: 10) if the remaining placements are valid. All 11 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 9th value `< 0.01` | 9 | yes | no |
| A/A labels swapped: resolution | 9th value `< 0.01` | 10 | yes | yes |
| Change: margin | 9th value `< 0.01` | 10 | yes | yes |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.47% | -0.13% | -0.93% | -1.07% to +0.49% | +0.47% | +0.94% | +0.13% |
| cycles, user | -0.69% | +0.60% | -0.97% | -1.34% to +1.98% | +0.69% | +0.99% | -0.59% |
| cycles, kernel | -0.66% | -0.09% | -0.87% | -1.12% to +0.30% | +0.67% | +0.88% | +0.09% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.22% | +2.26% | -2.80% | -3.92% to +3.42% | -0.21% | +2.88% | -2.21% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 2 | base-p15120 | base-p12160 | 19617 | 19635 | -0.29% | -1.17% to +1.72% | +1.98% | -0.66% | -0.00% | +2.26% |
| 4 | 1 | base-p320 | base-p22848 | 19640 | 19595 | -0.13% | -1.55% to +1.77% | -1.31% | +0.30% | -0.00% | +0.22% |
| 5 | 10 | base-p30992 | base-p33184 | 19504 | 19537 | -0.19% | -2.31% to +1.21% | +0.60% | -0.48% | -0.00% | +2.83% |
| 8 | 9 | base-p20288 | base-p7008 | 19701 | 19510 | -0.93% | -2.36% to +1.17% | -1.34% | -0.71% | -0.00% | +3.42% |
| 9 | 11 | base-p736 | base-p22496 | 19885 | 19682 | -0.97% | -2.33% to +3.21% | -0.96% | -1.05% | -0.00% | +0.98% |
| 12 | 6 | base-p21008 | base-p2192 | 19614 | 19538 | -0.47% | -1.74% to +1.88% | +0.30% | -0.16% | -0.00% | +0.36% |
| 13 | 3 | base-p25824 | base-p38336 | 19590 | 19445 | -1.07% | -1.40% to +0.78% | -0.69% | -1.12% | -0.00% | -2.31% |
| 16 | 7 | base-p35808 | base-p32464 | 19523 | 19616 | -0.05% | -0.94% to +1.32% | -0.81% | +0.20% | +0.00% | -3.92% |
| 17 | 4 | base-p40624 | base-p27648 | 19452 | 19503 | +0.49% | -1.89% to +2.55% | +1.02% | -0.09% | -0.00% | -0.48% |
| 20 | 5 | base-p10304 | base-p12880 | 19524 | 19451 | -0.89% | -2.10% to +0.86% | -0.97% | -0.75% | +0.00% | -2.89% |
| 21 | 8 | base-p5552 | base-p17680 | 19526 | 19435 | -0.64% | -2.17% to +0.06% | -0.60% | -0.87% | +0.00% | -2.80% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.06% | +0.79% | -0.84% | -1.14% to +1.20% | -0.06% | +0.85% | -0.78% |
| cycles, user | +0.12% | +0.73% | -0.76% | -1.31% to +2.75% | -0.11% | +0.76% | -0.73% |
| cycles, kernel | -0.19% | +0.32% | -0.75% | -1.14% to +1.23% | +0.19% | +0.76% | -0.32% |
| instructions, user | +1.53% | +1.53% | +1.53% | +1.53% to +1.54% | -1.51% | -1.51% | -1.51% |
| L1 instruction-cache misses, user | +4.07% | +5.40% | +2.08% | +1.97% to +7.86% | -3.91% | -2.03% | -5.13% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 2 | base-p15120 | head-p15120 | 19689 | 19706 | +0.06% | -0.75% to +2.57% | +0.73% | -0.21% | +1.53% | +7.86% |
| 3 | 1 | base-p320 | head-p320 | 19618 | 19692 | +0.94% | -1.01% to +2.48% | +0.12% | +1.01% | +1.53% | +3.43% |
| 6 | 10 | base-p30992 | head-p30992 | 19483 | 19637 | +0.68% | -2.37% to +2.19% | +1.47% | +0.32% | +1.54% | +6.16% |
| 7 | 9 | base-p20288 | head-p20288 | 19677 | 19887 | +1.20% | -0.77% to +2.82% | +0.22% | +1.23% | +1.54% | +1.97% |
| 10 | 11 | base-p736 | head-p736 | 19755 | 19630 | -1.14% | -2.82% to +2.52% | -0.72% | -0.96% | +1.53% | +2.08% |
| 11 | 6 | base-p21008 | head-p21008 | 19704 | 19860 | +0.79% | -0.22% to +2.25% | +2.75% | +0.32% | +1.53% | +5.40% |
| 14 | 3 | base-p25824 | head-p25824 | 19564 | 19474 | -0.24% | -1.44% to +1.06% | +0.27% | -0.19% | +1.53% | +4.20% |
| 15 | 7 | base-p35808 | head-p35808 | 19735 | 19514 | -0.84% | -3.15% to +1.73% | -0.76% | -0.62% | +1.53% | +1.99% |
| 18 | 4 | base-p40624 | head-p40624 | 19492 | 19474 | +0.19% | -2.72% to +0.94% | -0.02% | -0.10% | +1.53% | +4.79% |
| 19 | 5 | base-p10304 | head-p10304 | 19699 | 19500 | -0.84% | -2.84% to +0.98% | -0.99% | -0.75% | +1.53% | +3.68% |
| 22 | 8 | base-p5552 | head-p5552 | 19706 | 19627 | -0.97% | -2.07% to +1.41% | -1.31% | -1.14% | +1.53% | +4.07% |

## Code aligned beyond 16 bytes

`base`: 3584 input sections in `.text` (by alignment: 1: 164, 4: 61, 8: 25, 16: 3334), 0 aligned beyond 16 bytes.

`head`: 3855 input sections in `.text` (by alignment: 1: 164, 4: 78, 8: 33, 16: 3580), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

