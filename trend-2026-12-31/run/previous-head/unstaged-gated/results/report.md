# trend-2026-12-31: `unstaged` across placements, the gated run

Run sealed-v2-65cba4f9-7aea-433d-b869-129ab17d7040, plan sha256 7916a90c13e15af5d2326ee93c797383782a0347ae68d893c128fa92a1cf69cf, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 60b9ea013ff8eb736268950fcb4b6776ce5aeced, head 28736569ef7941a16c988f1ffb4d305e9f6eb458; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.122+deb13-amd64. K = 21 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123102. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 15th smallest of the 21 placement medians and the lower bound the 7th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 21 is the smallest at which the sizing check passes from run sealed-v2-42f5687f-5cdf-4154-8894-88ce27488f9e: normal 6914 failing draws of 200000, smoothed 6837 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 21 of 21 | -0.00% | +0.22% | -0.29% | |
| aa-unstaged, labels swapped | | +0.00% | +0.30% | -0.22% | A/A: **resolved** |
| change-unstaged | 21 of 21 | -0.29% | +0.11% | -0.81% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -1.43% to +1.64% (standard deviation 0.85%); the change's: -2.22% to +2.34%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 18 of 21 (resolution: 18; margin: 18) if the remaining placements are valid. All 21 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 15th value `< 0.01` | 17 | yes | no |
| A/A labels swapped: resolution | 15th value `< 0.01` | 18 | yes | yes |
| Change: margin | 15th value `< 0.01` | 15 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.00% | +0.22% | -0.29% | -1.43% to +1.64% | +0.00% | +0.30% | -0.22% |
| cycles, user | -1.23% | +0.27% | -2.21% | -3.76% to +3.77% | +1.25% | +2.26% | -0.27% |
| cycles, kernel | -0.03% | +0.42% | -0.50% | -1.64% to +1.07% | +0.03% | +0.51% | -0.42% |
| instructions, user | -0.00% | -0.00% | -0.02% | -0.06% to +0.04% | +0.00% | +0.02% | +0.00% |
| L1 instruction-cache misses, user | -0.54% | +1.76% | -0.95% | -6.24% to +5.33% | +0.55% | +0.96% | -1.72% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 4 | base-p40624 | base-p27648 | 23202 | 22778 | -1.43% | -4.03% to +0.02% | -2.92% | -1.23% | -0.00% | -0.54% |
| 4 | 5 | base-p10304 | base-p12880 | 22700 | 22887 | +1.25% | -1.57% to +2.12% | +3.77% | +0.42% | -0.01% | -1.53% |
| 5 | 10 | base-p30992 | base-p33184 | 22566 | 22521 | +0.39% | -2.62% to +2.68% | -1.54% | +0.60% | +0.01% | -1.19% |
| 8 | 8 | base-p5552 | base-p17680 | 22664 | 22796 | +0.69% | -2.47% to +5.04% | +1.42% | +0.95% | -0.03% | -0.38% |
| 9 | 17 | base-p36160 | base-p32064 | 22981 | 22919 | -0.27% | -3.02% to +1.28% | -0.15% | -0.70% | -0.00% | +3.00% |
| 12 | 2 | base-p15120 | base-p12160 | 22743 | 22777 | +0.14% | -1.75% to +1.63% | +1.82% | -0.32% | -0.00% | +2.43% |
| 13 | 9 | base-p20288 | base-p7008 | 22751 | 22675 | -0.29% | -2.17% to +2.21% | -3.03% | +0.89% | -0.00% | -2.83% |
| 16 | 19 | base-p16608 | base-p6592 | 22962 | 22626 | -1.39% | -3.77% to +0.52% | -3.03% | -0.84% | +0.04% | -0.86% |
| 17 | 20 | base-p31408 | base-p32768 | 22755 | 22781 | -0.23% | -1.14% to +2.39% | -2.21% | -0.03% | -0.06% | -0.74% |
| 20 | 13 | base-p26176 | base-p38000 | 22664 | 22633 | -0.00% | -3.43% to +2.24% | +0.27% | -0.50% | -0.03% | +2.05% |
| 21 | 21 | base-p1088 | base-p22096 | 22759 | 22782 | -0.21% | -3.27% to +2.92% | -2.36% | +0.10% | +0.02% | -6.24% |
| 24 | 18 | base-p5904 | base-p17280 | 22632 | 22810 | +0.92% | -1.76% to +2.82% | +2.47% | +0.22% | -0.01% | +2.73% |
| 25 | 15 | base-p10720 | base-p12528 | 22693 | 22972 | +1.64% | -2.58% to +4.76% | +3.53% | +1.06% | -0.03% | +0.77% |
| 28 | 1 | base-p320 | base-p22848 | 22863 | 22641 | -1.26% | -3.45% to +1.67% | -0.83% | -1.01% | +0.01% | +2.22% |
| 29 | 6 | base-p21008 | base-p2192 | 22897 | 22970 | -0.48% | -1.86% to +5.19% | -1.98% | -0.34% | -0.00% | -3.41% |
| 32 | 11 | base-p736 | base-p22496 | 22912 | 22984 | +0.19% | -3.70% to +2.45% | -2.40% | +1.07% | -0.02% | -3.36% |
| 33 | 3 | base-p25824 | base-p38336 | 22572 | 22637 | +0.55% | -1.70% to +4.57% | -1.23% | +0.97% | -0.04% | -0.69% |
| 36 | 7 | base-p35808 | base-p32464 | 22652 | 22640 | +0.22% | -1.86% to +1.59% | +2.47% | -0.67% | -0.00% | +5.33% |
| 37 | 12 | base-p15536 | base-p11808 | 23003 | 22745 | -1.16% | -2.88% to +1.75% | -1.05% | -1.64% | +0.03% | -0.05% |
| 40 | 16 | base-p21424 | base-p1840 | 22924 | 22765 | -0.91% | -3.87% to +1.47% | -3.76% | -0.07% | +0.02% | -0.95% |
| 41 | 14 | base-p36880 | base-p27312 | 22620 | 22632 | +0.18% | -3.40% to +3.98% | -1.61% | +0.40% | -0.02% | +1.76% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.29% | +0.11% | -0.81% | -2.22% to +2.34% | +0.29% | +0.82% | -0.11% |
| cycles, user | -1.18% | -0.33% | -2.22% | -5.89% to +4.16% | +1.19% | +2.28% | +0.34% |
| cycles, kernel | -0.12% | +0.67% | -0.64% | -1.73% to +1.32% | +0.12% | +0.65% | -0.66% |
| instructions, user | +0.00% | +0.01% | -0.00% | -0.06% to +0.02% | -0.00% | +0.00% | -0.01% |
| L1 instruction-cache misses, user | -0.14% | +2.83% | -1.85% | -6.89% to +5.48% | +0.14% | +1.88% | -2.75% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 4 | base-p40624 | head-p40624 | 22927 | 22660 | -0.58% | -1.81% to +3.22% | -0.24% | +0.09% | +0.01% | -6.89% |
| 3 | 5 | base-p10304 | head-p10304 | 22925 | 22599 | -2.22% | -5.35% to +6.21% | -3.00% | -1.73% | -0.02% | -3.26% |
| 6 | 10 | base-p30992 | head-p30992 | 22763 | 22694 | -0.26% | -5.72% to +5.81% | -2.49% | +0.67% | -0.00% | +5.48% |
| 7 | 8 | base-p5552 | head-p5552 | 23081 | 23146 | +0.52% | -4.19% to +2.54% | -1.91% | +1.00% | -0.03% | -1.72% |
| 10 | 17 | base-p36160 | head-p36160 | 22977 | 22759 | -0.22% | -3.07% to +1.54% | -0.98% | -0.07% | +0.02% | +0.77% |
| 11 | 2 | base-p15120 | head-p15120 | 22695 | 22657 | +0.26% | -1.75% to +1.61% | -0.00% | +0.29% | -0.06% | +4.21% |
| 14 | 9 | base-p20288 | head-p20288 | 22971 | 22817 | -0.31% | -1.34% to +2.88% | +0.27% | -0.12% | -0.01% | +0.89% |
| 15 | 19 | base-p16608 | head-p16608 | 22906 | 23029 | -0.81% | -2.60% to +3.23% | -0.24% | -0.87% | +0.00% | -1.27% |
| 18 | 20 | base-p31408 | head-p31408 | 22754 | 22624 | -0.54% | -5.70% to +3.43% | -2.22% | -0.70% | +0.00% | -2.98% |
| 19 | 13 | base-p26176 | head-p26176 | 22720 | 22608 | +0.11% | -3.52% to +2.23% | -2.64% | +1.24% | +0.02% | +2.62% |
| 22 | 21 | base-p1088 | head-p1088 | 22875 | 22521 | -1.44% | -3.93% to +1.02% | -4.39% | -0.70% | -0.00% | +3.15% |
| 23 | 18 | base-p5904 | head-p5904 | 22572 | 22655 | -0.29% | -2.46% to +3.80% | +0.82% | -0.64% | -0.00% | +3.78% |
| 26 | 15 | base-p10720 | head-p10720 | 22572 | 22660 | +0.80% | -1.77% to +1.98% | -0.33% | +1.32% | +0.02% | -0.14% |
| 27 | 1 | base-p320 | head-p320 | 22835 | 22676 | -0.10% | -4.74% to +2.20% | -0.87% | -0.32% | -0.00% | +2.83% |
| 30 | 6 | base-p21008 | head-p21008 | 23052 | 22882 | -0.88% | -1.71% to +1.88% | -1.08% | -0.87% | +0.01% | +3.04% |
| 31 | 11 | base-p736 | head-p736 | 22907 | 22631 | -0.88% | -3.35% to +0.96% | -2.40% | -0.44% | +0.01% | -4.39% |
| 34 | 3 | base-p25824 | head-p25824 | 22700 | 22681 | +0.30% | -2.02% to +1.88% | -1.29% | +1.07% | +0.02% | -1.06% |
| 35 | 7 | base-p35808 | head-p35808 | 22904 | 22828 | +0.38% | -3.18% to +1.74% | -1.18% | +0.96% | +0.00% | -1.85% |
| 38 | 12 | base-p15536 | head-p15536 | 22998 | 22589 | -1.22% | -4.73% to +0.60% | -1.35% | -1.08% | -0.00% | -2.53% |
| 39 | 16 | base-p21424 | head-p21424 | 22942 | 22581 | -1.31% | -7.14% to +1.39% | -5.89% | -0.15% | -0.01% | -2.00% |
| 42 | 14 | base-p36880 | head-p36880 | 22776 | 23189 | +2.34% | -1.99% to +2.97% | +4.16% | +1.03% | +0.00% | +5.22% |

## Code aligned beyond 16 bytes

`base`: 4376 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 47, 16: 4061), 0 aligned beyond 16 bytes.

`head`: 4406 input sections in `.text` (by alignment: 1: 168, 4: 101, 8: 47, 16: 4090), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

