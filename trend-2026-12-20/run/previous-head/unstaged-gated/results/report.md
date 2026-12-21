# trend-2026-12-20: `unstaged` across placements, the gated run

Run sealed-v2-4f418eae-110e-4826-9ecc-415c13dce72e, plan sha256 a9d6d26fc3db1f6b6b616562c0a3a29b579546851acd10cacc2cf5a3505d620d, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe, head 7ac04ffbc3d53ccda1479daab908396d757c1ee6; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 21 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122002. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 15th smallest of the 21 placement medians and the lower bound the 7th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 21 is the smallest at which the sizing check passes from run sealed-v2-9acf91fc-1e2f-49c5-b66c-a968966678d6: normal 9368 failing draws of 200000, smoothed 8472 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 21 of 21 | +0.24% | +0.70% | -0.06% | |
| aa-unstaged, labels swapped | | -0.24% | +0.06% | -0.70% | A/A: **resolved** |
| change-unstaged | 21 of 21 | -1.65% | -1.15% | -1.87% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.10% to +2.47% (standard deviation 0.85%); the change's: -2.96% to -0.25%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 19 of 21 (resolution: 19; margin: 19) if the remaining placements are valid. All 21 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 15th value `< 0.01` | 19 | yes | yes |
| A/A labels swapped: resolution | 15th value `< 0.01` | 16 | yes | no |
| Change: margin | 15th value `< 0.01` | 15 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.24% | +0.70% | -0.06% | -1.10% to +2.47% | -0.24% | +0.06% | -0.70% |
| cycles, user | +0.32% | +1.44% | -0.26% | -2.02% to +5.72% | -0.31% | +0.26% | -1.41% |
| cycles, kernel | +0.23% | +0.55% | -0.24% | -0.91% to +1.18% | -0.23% | +0.24% | -0.55% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.26% | +1.95% | -0.54% | -3.62% to +5.83% | -0.24% | +0.54% | -1.91% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 3 | base-p25824 | base-p38336 | 24773 | 24551 | -0.38% | -2.27% to +0.15% | -1.77% | -0.24% | -0.00% | +3.66% |
| 4 | 17 | base-p36160 | base-p32064 | 24342 | 24444 | +0.66% | -2.55% to +3.39% | -0.24% | +0.23% | +0.00% | -0.54% |
| 5 | 1 | base-p320 | base-p22848 | 24489 | 24548 | +0.35% | -3.35% to +2.78% | +0.38% | +0.55% | +0.00% | -2.23% |
| 8 | 2 | base-p15120 | base-p12160 | 24420 | 24726 | +1.99% | -1.59% to +2.47% | +2.61% | +1.02% | +0.00% | -1.48% |
| 9 | 6 | base-p21008 | base-p2192 | 24428 | 24515 | +0.24% | -2.48% to +1.23% | +1.44% | -0.91% | +0.00% | +1.00% |
| 12 | 10 | base-p30992 | base-p33184 | 24494 | 24694 | +0.70% | -1.23% to +4.66% | +3.31% | -0.40% | +0.00% | +1.95% |
| 13 | 8 | base-p5552 | base-p17680 | 24498 | 24674 | -0.06% | -1.63% to +5.30% | -1.49% | +0.56% | -0.00% | +4.00% |
| 16 | 13 | base-p26176 | base-p38000 | 24435 | 24334 | -0.43% | -4.70% to +8.53% | +0.27% | -0.32% | -0.00% | -2.04% |
| 17 | 18 | base-p5904 | base-p17280 | 24636 | 24578 | -0.03% | -3.05% to +2.10% | +0.69% | -0.07% | -0.00% | +0.45% |
| 20 | 14 | base-p36880 | base-p27312 | 24519 | 24284 | -1.10% | -4.63% to +1.62% | -1.09% | -0.49% | -0.00% | -0.02% |
| 21 | 12 | base-p15536 | base-p11808 | 24557 | 24622 | +0.05% | -1.38% to +1.41% | -1.16% | +0.38% | +0.00% | +0.26% |
| 24 | 19 | base-p16608 | base-p6592 | 24694 | 24616 | -0.02% | -2.27% to +2.61% | +0.32% | +0.20% | +0.00% | +4.72% |
| 25 | 21 | base-p1088 | base-p22096 | 24413 | 24774 | +1.29% | +0.27% to +2.17% | +3.53% | +0.66% | +0.00% | +2.30% |
| 28 | 20 | base-p31408 | base-p32768 | 24281 | 24558 | +1.01% | -1.13% to +2.63% | -0.26% | +0.47% | +0.00% | -3.62% |
| 29 | 16 | base-p21424 | base-p1840 | 24578 | 24755 | +0.83% | -1.34% to +2.15% | +2.41% | +0.87% | +0.00% | +5.83% |
| 32 | 11 | base-p736 | base-p22496 | 24435 | 24797 | +1.22% | -0.59% to +2.89% | +2.64% | +0.88% | +0.00% | -0.01% |
| 33 | 9 | base-p20288 | base-p7008 | 24578 | 24493 | -0.08% | -1.59% to +1.91% | +1.07% | -0.74% | -0.00% | +1.77% |
| 36 | 5 | base-p10304 | base-p12880 | 24542 | 24512 | -0.37% | -1.72% to +2.23% | -0.15% | -0.85% | -0.00% | -1.66% |
| 37 | 4 | base-p40624 | base-p27648 | 24603 | 24645 | -0.09% | -4.18% to +2.04% | -2.02% | +0.44% | -0.00% | -1.77% |
| 40 | 15 | base-p10720 | base-p12528 | 24590 | 24600 | +0.36% | -2.73% to +1.51% | -1.75% | +0.15% | -0.00% | +0.15% |
| 41 | 7 | base-p35808 | base-p32464 | 24578 | 25232 | +2.47% | -0.78% to +4.07% | +5.72% | +1.18% | +0.00% | +2.49% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -1.65% | -1.15% | -1.87% | -2.96% to -0.25% | +1.69% | +1.91% | +1.17% |
| cycles, user | -4.99% | -4.50% | -5.82% | -7.79% to -2.89% | +5.25% | +6.18% | +4.72% |
| cycles, kernel | -0.03% | +0.29% | -0.34% | -1.38% to +0.55% | +0.03% | +0.34% | -0.29% |
| instructions, user | -10.13% | -10.13% | -10.13% | -10.13% to -10.13% | +11.28% | +11.28% | +11.27% |
| L1 instruction-cache misses, user | -2.59% | -1.61% | -3.27% | -6.63% to +0.68% | +2.67% | +3.38% | +1.64% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 3 | base-p25824 | head-p25824 | 24315 | 23882 | -0.59% | -3.10% to +2.35% | -4.80% | +0.43% | -10.13% | -2.99% |
| 3 | 17 | base-p36160 | head-p36160 | 24568 | 24192 | -1.15% | -3.29% to +1.03% | -3.46% | +0.50% | -10.13% | -1.07% |
| 6 | 1 | base-p320 | head-p320 | 24446 | 24169 | -1.65% | -3.87% to +1.78% | -4.99% | -0.47% | -10.13% | -1.16% |
| 7 | 2 | base-p15120 | head-p15120 | 24326 | 24071 | -1.25% | -2.29% to +1.62% | -4.90% | +0.29% | -10.13% | -2.75% |
| 10 | 6 | base-p21008 | head-p21008 | 24770 | 24400 | -2.12% | -4.46% to +0.59% | -5.22% | -0.35% | -10.13% | -2.33% |
| 11 | 10 | base-p30992 | head-p30992 | 24451 | 24002 | -2.11% | -6.49% to +1.22% | -5.49% | -0.34% | -10.13% | -0.11% |
| 14 | 8 | base-p5552 | head-p5552 | 24448 | 24413 | -0.27% | -5.32% to +1.83% | -2.89% | +0.14% | -10.13% | -3.64% |
| 15 | 13 | base-p26176 | head-p26176 | 24567 | 24153 | -1.82% | -2.67% to -0.20% | -5.88% | +0.01% | -10.13% | -4.69% |
| 18 | 18 | base-p5904 | head-p5904 | 24406 | 24188 | -0.25% | -4.19% to +1.13% | -3.93% | +0.35% | -10.13% | +0.68% |
| 19 | 14 | base-p36880 | head-p36880 | 24655 | 24489 | -1.10% | -1.81% to +0.79% | -4.34% | +0.44% | -10.13% | -4.21% |
| 22 | 12 | base-p15536 | head-p15536 | 24639 | 24136 | -1.88% | -2.79% to -0.12% | -7.55% | +0.17% | -10.13% | -1.70% |
| 23 | 19 | base-p16608 | head-p16608 | 24289 | 24071 | -0.94% | -2.23% to +1.02% | -3.97% | +0.55% | -10.13% | -1.61% |
| 26 | 21 | base-p1088 | head-p1088 | 24538 | 24102 | -1.68% | -3.08% to +1.28% | -5.82% | -0.04% | -10.13% | -0.75% |
| 27 | 20 | base-p31408 | head-p31408 | 24615 | 24355 | -1.21% | -2.96% to +0.19% | -4.50% | -0.09% | -10.13% | -2.59% |
| 30 | 16 | base-p21424 | head-p21424 | 24798 | 24189 | -2.15% | -3.87% to +0.32% | -6.31% | -0.13% | -10.13% | -1.86% |
| 31 | 11 | base-p736 | head-p736 | 24349 | 24053 | -0.71% | -3.41% to +1.85% | -5.18% | +0.44% | -10.13% | -4.54% |
| 34 | 9 | base-p20288 | head-p20288 | 24649 | 23927 | -1.60% | -4.93% to -0.54% | -4.76% | -0.94% | -10.13% | -3.27% |
| 35 | 5 | base-p10304 | head-p10304 | 24990 | 24373 | -2.96% | -4.79% to -1.06% | -7.54% | -1.38% | -10.13% | -6.63% |
| 38 | 4 | base-p40624 | head-p40624 | 24814 | 24252 | -1.81% | -5.53% to +0.37% | -3.87% | -1.23% | -10.13% | -2.80% |
| 39 | 15 | base-p10720 | head-p10720 | 24547 | 24112 | -1.87% | -2.64% to +3.38% | -7.04% | -0.03% | -10.13% | -1.49% |
| 42 | 7 | base-p35808 | head-p35808 | 24865 | 24068 | -2.66% | -5.55% to -0.76% | -7.79% | -0.38% | -10.13% | -3.40% |

## Code aligned beyond 16 bytes

`base`: 3886 input sections in `.text` (by alignment: 1: 166, 4: 78, 8: 33, 16: 3609), 0 aligned beyond 16 bytes.

`head`: 4100 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3796), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

