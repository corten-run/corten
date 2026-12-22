# trend-2026-12-22: `unstaged` across placements, the gated run

Run sealed-v2-d713a95e-9006-4ca1-be0e-e862d5e83399, plan sha256 8ec0548893383ac3ac7dc0ee46e9332edf7d8a15263906cf4a73929e66b29676, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 7ac04ffbc3d53ccda1479daab908396d757c1ee6, head 6f9c562ea181e8c0319b916b88441c8e40febd91; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.122+deb13-amd64. K = 13 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122202. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 10th smallest of the 13 placement medians and the lower bound the 4th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 13 is the smallest at which the sizing check passes from run sealed-v2-b2ca6f12-3a27-4040-9dc6-8ff828ef1717: normal 7695 failing draws of 200000, smoothed 7866 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 13 of 13 | +0.28% | +0.81% | -0.15% | |
| aa-unstaged, labels swapped | | -0.28% | +0.15% | -0.80% | A/A: **resolved** |
| change-unstaged | 13 of 13 | +0.15% | +0.82% | -0.02% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.48% to +1.16% (standard deviation 0.81%); the change's: -0.79% to +1.35%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 13 of 13 (resolution: 12; margin: 13) if the remaining placements are valid. All 13 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 10th value `< 0.01` | 10 | yes | no |
| A/A labels swapped: resolution | 10th value `< 0.01` | 12 | yes | no |
| Change: margin | 10th value `< 0.01` | 13 | yes | yes |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.28% | +0.81% | -0.15% | -1.48% to +1.16% | -0.28% | +0.15% | -0.80% |
| cycles, user | +0.27% | +1.84% | -0.33% | -2.77% to +3.17% | -0.27% | +0.33% | -1.81% |
| cycles, kernel | +0.08% | +0.40% | -0.44% | -1.04% to +0.83% | -0.08% | +0.44% | -0.40% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.03% to +0.01% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.30% | +0.46% | -1.15% | -2.60% to +6.84% | +0.30% | +1.18% | -0.46% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 6 | base-p21008 | base-p2192 | 22749 | 22944 | +0.21% | -0.89% to +4.30% | +1.84% | +0.08% | +0.00% | -2.09% |
| 4 | 2 | base-p15120 | base-p12160 | 22867 | 22928 | +0.28% | -1.85% to +1.75% | -0.33% | +0.01% | -0.00% | +0.67% |
| 5 | 7 | base-p35808 | base-p32464 | 23092 | 22858 | -0.70% | -2.29% to +0.98% | -0.11% | -0.74% | -0.00% | -0.30% |
| 8 | 12 | base-p15536 | base-p11808 | 22772 | 22828 | -0.11% | -1.23% to +2.74% | -0.48% | +0.67% | +0.00% | +0.11% |
| 9 | 13 | base-p26176 | base-p38000 | 22641 | 22911 | +0.93% | -1.19% to +2.38% | +2.10% | +0.40% | +0.00% | +6.84% |
| 12 | 4 | base-p40624 | base-p27648 | 23049 | 22698 | -1.48% | -2.83% to +1.26% | -2.77% | -1.00% | -0.00% | -2.60% |
| 13 | 1 | base-p320 | base-p22848 | 22770 | 22839 | +0.79% | -1.22% to +3.27% | +3.17% | +0.40% | -0.03% | -0.91% |
| 16 | 9 | base-p20288 | base-p7008 | 22856 | 22947 | +0.28% | -2.05% to +1.22% | +0.84% | -0.06% | +0.00% | +0.37% |
| 17 | 10 | base-p30992 | base-p33184 | 22784 | 22719 | -0.15% | -2.79% to +1.17% | -0.87% | +0.36% | +0.00% | -1.15% |
| 20 | 5 | base-p10304 | base-p12880 | 22965 | 22920 | +0.81% | -2.06% to +2.34% | +2.94% | -0.44% | +0.01% | +0.46% |
| 21 | 8 | base-p5552 | base-p17680 | 23201 | 22965 | -1.01% | -2.49% to +0.87% | -0.16% | -1.04% | -0.03% | +2.89% |
| 24 | 11 | base-p736 | base-p22496 | 22703 | 22712 | +0.86% | -2.25% to +1.82% | +0.27% | +0.31% | +0.00% | -0.71% |
| 25 | 3 | base-p25824 | base-p38336 | 22810 | 22847 | +1.16% | -1.79% to +1.80% | +0.60% | +0.83% | +0.00% | -1.78% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.15% | +0.82% | -0.02% | -0.79% to +1.35% | -0.15% | +0.02% | -0.81% |
| cycles, user | +0.95% | +1.87% | -0.05% | -1.76% to +2.79% | -0.94% | +0.05% | -1.83% |
| cycles, kernel | +0.13% | +0.44% | -0.19% | -0.71% to +1.12% | -0.13% | +0.19% | -0.44% |
| instructions, user | -0.01% | -0.01% | -0.01% | -0.04% to -0.01% | +0.01% | +0.01% | +0.01% |
| L1 instruction-cache misses, user | +0.49% | +0.77% | -1.07% | -2.44% to +4.60% | -0.48% | +1.08% | -0.77% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 6 | base-p21008 | head-p21008 | 22636 | 22785 | +0.78% | -1.27% to +2.60% | -0.09% | +0.47% | -0.01% | -2.44% |
| 3 | 2 | base-p15120 | head-p15120 | 22815 | 22592 | +0.06% | -2.65% to +0.87% | -0.05% | -0.19% | -0.01% | -1.07% |
| 6 | 7 | base-p35808 | head-p35808 | 22920 | 22913 | -0.12% | -2.21% to +1.24% | +0.95% | -0.36% | -0.04% | +0.49% |
| 7 | 12 | base-p15536 | head-p15536 | 22889 | 22968 | +0.18% | -1.50% to +2.76% | -0.00% | +0.44% | -0.01% | +4.09% |
| 10 | 13 | base-p26176 | head-p26176 | 22948 | 22878 | -0.13% | -1.25% to +1.31% | +0.58% | -0.29% | -0.01% | -2.41% |
| 11 | 4 | base-p40624 | head-p40624 | 22832 | 22750 | -0.79% | -2.17% to +0.63% | -1.25% | -0.71% | -0.02% | +1.74% |
| 14 | 1 | base-p320 | head-p320 | 22778 | 23030 | +1.25% | -0.92% to +3.80% | +2.79% | +0.40% | -0.01% | +0.25% |
| 15 | 9 | base-p20288 | head-p20288 | 22765 | 22827 | +0.82% | -1.78% to +1.86% | +1.09% | +0.41% | -0.01% | +0.60% |
| 18 | 10 | base-p30992 | head-p30992 | 22840 | 23078 | +1.24% | -0.59% to +2.98% | +2.32% | +1.12% | -0.01% | +0.27% |
| 19 | 5 | base-p10304 | head-p10304 | 22884 | 22949 | +0.15% | -0.76% to +0.90% | +1.87% | -0.07% | -0.01% | -1.74% |
| 22 | 8 | base-p5552 | head-p5552 | 22863 | 23122 | +1.35% | -0.35% to +2.74% | +1.68% | +0.90% | -0.01% | +0.77% |
| 23 | 11 | base-p736 | head-p736 | 22909 | 23005 | +0.07% | -0.63% to +3.01% | +2.18% | +0.13% | -0.01% | +4.60% |
| 26 | 3 | base-p25824 | head-p25824 | 23013 | 23027 | -0.02% | -2.43% to +0.71% | -1.76% | +0.07% | -0.01% | +0.64% |

## Code aligned beyond 16 bytes

`base`: 4100 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3796), 0 aligned beyond 16 bytes.

`head`: 4127 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 43, 16: 3816), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

