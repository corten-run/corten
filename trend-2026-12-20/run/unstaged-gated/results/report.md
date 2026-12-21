# trend-2026-12-20: `unstaged` across placements, the gated run

Run sealed-v2-15ad5a1a-ac1a-4cb8-9cd2-a344ace2f3a7, plan sha256 a9d6d26fc3db1f6b6b616562c0a3a29b579546851acd10cacc2cf5a3505d620d, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe, head 7ac04ffbc3d53ccda1479daab908396d757c1ee6; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 21 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122002. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 15th smallest of the 21 placement medians and the lower bound the 7th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 21 is the smallest at which the sizing check passes from run sealed-v2-9b449fac-ae8e-4ecd-b6b9-579f3a11fb67: normal 3822 failing draws of 200000, smoothed 9414 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 21 of 21 | +0.26% | +0.69% | -0.16% | |
| aa-unstaged, labels swapped | | -0.26% | +0.17% | -0.68% | A/A: **resolved** |
| change-unstaged | 21 of 21 | -1.39% | -0.87% | -1.95% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -2.56% to +1.81% (standard deviation 0.97%); the change's: -3.91% to -0.02%.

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
| cycles, user and kernel | +0.26% | +0.69% | -0.16% | -2.56% to +1.81% | -0.26% | +0.17% | -0.68% |
| cycles, user | +0.23% | +1.99% | -1.12% | -6.46% to +10.72% | -0.23% | +1.14% | -1.95% |
| cycles, kernel | +0.11% | +0.45% | -0.01% | -1.03% to +1.44% | -0.11% | +0.01% | -0.45% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +1.38% | +2.42% | -0.89% | -6.40% to +7.12% | -1.36% | +0.89% | -2.36% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 3 | base-p25824 | base-p38336 | 24378 | 24505 | +0.50% | -2.19% to +4.69% | +3.78% | +0.11% | +0.00% | +3.42% |
| 4 | 17 | base-p36160 | base-p32064 | 24655 | 24595 | -0.16% | -2.26% to +1.10% | +0.23% | -0.01% | -0.00% | -0.89% |
| 5 | 1 | base-p320 | base-p22848 | 24764 | 24199 | -2.56% | -3.79% to -0.64% | -6.46% | -1.03% | -0.00% | -6.40% |
| 8 | 2 | base-p15120 | base-p12160 | 24537 | 24421 | -0.17% | -2.08% to +3.09% | -1.17% | +0.57% | +0.00% | +1.38% |
| 9 | 6 | base-p21008 | base-p2192 | 24354 | 24451 | +0.69% | -2.97% to +2.14% | +0.99% | +0.01% | +0.00% | +1.58% |
| 12 | 10 | base-p30992 | base-p33184 | 24168 | 24740 | +1.81% | -0.05% to +6.03% | +10.72% | -0.22% | +0.00% | +7.12% |
| 13 | 8 | base-p5552 | base-p17680 | 24146 | 24383 | +0.26% | -1.89% to +3.65% | +2.49% | -0.18% | -0.00% | -1.85% |
| 16 | 13 | base-p26176 | base-p38000 | 24358 | 24585 | +1.04% | -3.03% to +3.92% | +1.99% | +1.07% | +0.00% | +3.85% |
| 17 | 18 | base-p5904 | base-p17280 | 24337 | 24690 | +1.67% | -2.94% to +3.63% | +0.94% | +0.81% | +0.00% | -3.30% |
| 20 | 14 | base-p36880 | base-p27312 | 24534 | 24441 | -0.52% | -1.92% to +1.40% | -1.12% | -0.43% | -0.00% | +1.07% |
| 21 | 12 | base-p15536 | base-p11808 | 24502 | 24639 | -0.32% | -1.32% to +2.15% | -1.69% | +0.07% | -0.00% | +4.58% |
| 24 | 19 | base-p16608 | base-p6592 | 24464 | 24632 | +0.06% | -0.73% to +4.73% | +1.31% | +0.95% | +0.00% | +3.58% |
| 25 | 21 | base-p1088 | base-p22096 | 24523 | 24453 | -0.13% | -1.48% to +0.61% | +0.11% | -0.08% | -0.00% | +0.50% |
| 28 | 20 | base-p31408 | base-p32768 | 24357 | 24612 | +0.95% | -0.58% to +3.26% | -0.11% | +1.44% | +0.00% | +1.98% |
| 29 | 16 | base-p21424 | base-p1840 | 24098 | 24415 | +1.61% | -0.72% to +2.99% | +5.72% | +0.78% | +0.00% | +4.00% |
| 32 | 11 | base-p736 | base-p22496 | 24480 | 24482 | +0.02% | -2.28% to +2.80% | -1.81% | +0.15% | -0.00% | -1.28% |
| 33 | 9 | base-p20288 | base-p7008 | 24624 | 24584 | -0.45% | -1.54% to +1.36% | -1.41% | -0.06% | -0.00% | -3.10% |
| 36 | 5 | base-p10304 | base-p12880 | 24489 | 24770 | +0.86% | -0.93% to +2.91% | +2.87% | +0.45% | -0.00% | +0.89% |
| 37 | 4 | base-p40624 | base-p27648 | 24400 | 24249 | -0.60% | -1.88% to +0.80% | -2.51% | +0.17% | -0.00% | -3.06% |
| 40 | 15 | base-p10720 | base-p12528 | 24227 | 24283 | +0.69% | -0.82% to +1.42% | +2.09% | +0.29% | +0.00% | +2.27% |
| 41 | 7 | base-p35808 | base-p32464 | 24474 | 24598 | +0.31% | -2.45% to +1.97% | +0.17% | +0.08% | -0.00% | +2.42% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -1.39% | -0.87% | -1.95% | -3.91% to -0.02% | +1.41% | +1.99% | +0.88% |
| cycles, user | -5.73% | -4.70% | -6.52% | -11.02% to -3.01% | +6.07% | +6.98% | +4.93% |
| cycles, kernel | +0.03% | +0.49% | -0.26% | -0.99% to +1.05% | -0.03% | +0.26% | -0.49% |
| instructions, user | -10.13% | -10.13% | -10.13% | -10.13% to -10.13% | +11.28% | +11.28% | +11.27% |
| L1 instruction-cache misses, user | -4.72% | -2.60% | -6.23% | -8.33% to +1.35% | +4.96% | +6.65% | +2.68% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 3 | base-p25824 | head-p25824 | 24349 | 24053 | -1.39% | -4.57% to +1.87% | -5.95% | -0.26% | -10.13% | -2.52% |
| 3 | 17 | base-p36160 | head-p36160 | 24577 | 24060 | -2.47% | -3.95% to -0.84% | -6.48% | -0.86% | -10.13% | -2.60% |
| 6 | 1 | base-p320 | head-p320 | 24624 | 24119 | -2.21% | -4.22% to -0.12% | -6.59% | -0.13% | -10.13% | -4.35% |
| 7 | 2 | base-p15120 | head-p15120 | 24525 | 24436 | -0.09% | -2.40% to +1.33% | -4.29% | +1.05% | -10.13% | -4.76% |
| 10 | 6 | base-p21008 | head-p21008 | 24355 | 23892 | -1.95% | -4.39% to -0.13% | -6.52% | -0.48% | -10.13% | -7.33% |
| 11 | 10 | base-p30992 | head-p30992 | 24373 | 24140 | -0.87% | -2.20% to -0.33% | -4.70% | +0.05% | -10.13% | +1.35% |
| 14 | 8 | base-p5552 | head-p5552 | 24433 | 24285 | -0.58% | -2.02% to +2.44% | -3.14% | +0.91% | -10.13% | -8.27% |
| 15 | 13 | base-p26176 | head-p26176 | 24625 | 24415 | -1.79% | -6.16% to +1.21% | -6.73% | +0.03% | -10.13% | -4.72% |
| 18 | 18 | base-p5904 | head-p5904 | 24270 | 24165 | -0.60% | -2.35% to +1.30% | -3.01% | +0.61% | -10.13% | -5.28% |
| 19 | 14 | base-p36880 | head-p36880 | 24472 | 24015 | -1.98% | -3.04% to -0.86% | -6.65% | -0.09% | -10.13% | -1.48% |
| 22 | 12 | base-p15536 | head-p15536 | 24305 | 23954 | -1.30% | -2.16% to +1.16% | -3.63% | +0.23% | -10.13% | -6.32% |
| 23 | 19 | base-p16608 | head-p16608 | 24494 | 23952 | -1.83% | -3.05% to -0.83% | -5.73% | -0.44% | -10.13% | -8.33% |
| 26 | 21 | base-p1088 | head-p1088 | 24334 | 23926 | -1.84% | -4.89% to +1.06% | -6.78% | +0.49% | -10.13% | -5.44% |
| 27 | 20 | base-p31408 | head-p31408 | 24226 | 24261 | -0.02% | -1.67% to +1.65% | -3.98% | +1.05% | -10.13% | -2.08% |
| 30 | 16 | base-p21424 | head-p21424 | 24466 | 24129 | -1.16% | -4.55% to +0.96% | -4.71% | -0.08% | -10.13% | -3.92% |
| 31 | 11 | base-p736 | head-p736 | 24258 | 24144 | -0.85% | -3.10% to +0.86% | -3.33% | +0.32% | -10.13% | -0.05% |
| 34 | 9 | base-p20288 | head-p20288 | 24681 | 24145 | -2.28% | -4.42% to -1.33% | -8.83% | -0.41% | -10.13% | +0.24% |
| 35 | 5 | base-p10304 | head-p10304 | 24586 | 24327 | -0.98% | -2.83% to +1.16% | -6.25% | +0.79% | -10.13% | -6.23% |
| 38 | 4 | base-p40624 | head-p40624 | 24489 | 24296 | -0.71% | -2.11% to +0.58% | -5.41% | +0.66% | -10.13% | -3.87% |
| 39 | 15 | base-p10720 | head-p10720 | 24404 | 23721 | -2.05% | -3.58% to +1.09% | -4.91% | -0.99% | -10.13% | -6.91% |
| 42 | 7 | base-p35808 | head-p35808 | 24698 | 23605 | -3.91% | -5.02% to -2.72% | -11.02% | -0.92% | -10.13% | -7.95% |

## Code aligned beyond 16 bytes

`base`: 3886 input sections in `.text` (by alignment: 1: 166, 4: 78, 8: 33, 16: 3609), 0 aligned beyond 16 bytes.

`head`: 4100 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3796), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

