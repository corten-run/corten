# trend-2026-12-30: `unstaged` across placements, the gated run

Run sealed-v2-5f3bbe0f-b3d9-434a-9476-19d4d0b35504, plan sha256 912fff272f7e9e882da4a8fef22d8cfb6a9d08aeb8a0ea28b91d2d67ebf2dbc4, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base d7ba133c9f929ec71b6db745e5b92b47db789505, head 60b9ea013ff8eb736268950fcb4b6776ce5aeced; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.122+deb13-amd64. K = 26 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123002. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 18th smallest of the 26 placement medians and the lower bound the 9th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 26 is the smallest at which the sizing check passes from run sealed-v2-b106365f-0a90-4596-b758-00f71137f234: normal 8072 failing draws of 200000, smoothed 8119 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 26 of 26 | +0.18% | +0.73% | -0.74% | |
| aa-unstaged, labels swapped | | -0.18% | +0.76% | -0.72% | A/A: **resolved** |
| change-unstaged | 26 of 26 | -0.25% | +0.39% | -0.50% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -2.85% to +2.09% (standard deviation 1.22%); the change's: -1.87% to +1.69%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 24 of 26 (resolution: 24; margin: 24) if the remaining placements are valid. All 26 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 18th value `< 0.01` | 24 | yes | yes |
| A/A labels swapped: resolution | 18th value `< 0.01` | 23 | yes | no |
| Change: margin | 18th value `< 0.01` | 21 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.18% | +0.73% | -0.74% | -2.85% to +2.09% | -0.18% | +0.76% | -0.72% |
| cycles, user | -0.35% | +0.52% | -1.16% | -5.68% to +3.70% | +0.35% | +1.18% | -0.51% |
| cycles, kernel | +0.31% | +0.74% | -0.88% | -2.46% to +1.71% | -0.30% | +0.89% | -0.73% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.03% to +0.05% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.72% | +0.48% | -1.32% | -5.98% to +5.55% | +0.73% | +1.34% | -0.47% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 7 | base-p35808 | base-p32464 | 22816 | 22618 | -0.74% | -2.19% to +2.17% | -0.49% | -0.92% | +0.05% | +5.55% |
| 4 | 2 | base-p15120 | base-p12160 | 22488 | 22688 | +1.19% | -3.66% to +3.41% | +0.52% | +1.54% | -0.01% | +1.32% |
| 5 | 12 | base-p15536 | base-p11808 | 22450 | 22675 | +0.80% | -0.89% to +1.83% | +2.01% | +0.16% | -0.00% | -1.65% |
| 8 | 1 | base-p320 | base-p22848 | 22502 | 22890 | +0.29% | -2.12% to +3.62% | -0.21% | +0.45% | +0.00% | -1.32% |
| 9 | 23 | base-p26592 | base-p37584 | 22894 | 22642 | -1.15% | -3.61% to +3.73% | -1.18% | -0.88% | -0.02% | -4.91% |
| 12 | 4 | base-p40624 | base-p27648 | 22585 | 22433 | -1.42% | -15.10% to +0.89% | -2.09% | -1.21% | -0.00% | -4.60% |
| 13 | 16 | base-p21424 | base-p1840 | 22762 | 22915 | +0.73% | -0.88% to +2.35% | +2.65% | +0.74% | +0.00% | +0.28% |
| 16 | 8 | base-p5552 | base-p17680 | 22828 | 22672 | -0.22% | -4.42% to +2.25% | -0.94% | -1.03% | -0.00% | -0.41% |
| 17 | 26 | base-p21776 | base-p1440 | 22715 | 22849 | +0.84% | -3.59% to +4.26% | +2.35% | +0.48% | -0.03% | +2.61% |
| 20 | 5 | base-p10304 | base-p12880 | 22540 | 22621 | +1.56% | -3.22% to +2.76% | -0.90% | +1.59% | +0.01% | -5.98% |
| 21 | 24 | base-p37296 | base-p26896 | 22363 | 22647 | +1.24% | -2.78% to +3.20% | +2.79% | +0.94% | +0.04% | -0.66% |
| 24 | 17 | base-p36160 | base-p32064 | 22409 | 22148 | -0.60% | -2.87% to +1.35% | -1.00% | -0.49% | +0.01% | -0.82% |
| 25 | 9 | base-p20288 | base-p7008 | 22682 | 22403 | -1.18% | -3.65% to +2.37% | -2.79% | -0.96% | -0.02% | -4.14% |
| 28 | 18 | base-p5904 | base-p17280 | 22645 | 22491 | -0.97% | -3.33% to +1.45% | -1.32% | -0.86% | +0.04% | +0.48% |
| 29 | 11 | base-p736 | base-p22496 | 22805 | 23040 | +1.32% | -3.72% to +3.02% | +2.72% | +0.87% | +0.00% | +4.17% |
| 32 | 21 | base-p1088 | base-p22096 | 22318 | 22307 | +0.46% | -2.04% to +2.46% | -1.16% | +0.57% | +0.02% | +1.81% |
| 33 | 14 | base-p36880 | base-p27312 | 22677 | 22731 | +0.34% | -5.19% to +4.75% | +0.18% | +0.51% | -0.02% | +0.14% |
| 36 | 22 | base-p15888 | base-p11408 | 22372 | 22730 | +2.09% | -0.15% to +4.35% | +3.70% | +1.71% | +0.00% | +2.91% |
| 37 | 15 | base-p10720 | base-p12528 | 22815 | 22558 | -0.83% | -2.51% to +0.99% | -1.89% | -0.51% | +0.01% | +1.12% |
| 40 | 25 | base-p11072 | base-p16224 | 22886 | 22545 | -2.01% | -3.45% to +3.39% | -2.02% | -1.76% | -0.00% | -3.68% |
| 41 | 6 | base-p21008 | base-p2192 | 22434 | 22870 | +1.51% | -2.91% to +3.29% | +2.87% | +1.46% | -0.03% | -0.80% |
| 44 | 10 | base-p30992 | base-p33184 | 22792 | 22252 | -2.85% | -5.61% to -0.57% | -5.68% | -2.46% | +0.01% | -0.98% |
| 45 | 3 | base-p25824 | base-p38336 | 22898 | 22585 | -0.69% | -4.18% to +0.92% | +2.24% | -1.89% | -0.00% | -0.77% |
| 48 | 20 | base-p31408 | base-p32768 | 22595 | 22659 | +0.43% | -0.68% to +3.24% | -0.13% | +1.25% | -0.02% | -4.18% |
| 49 | 19 | base-p16608 | base-p6592 | 22698 | 22544 | -0.88% | -1.67% to +2.39% | +0.28% | -1.01% | -0.01% | -3.98% |
| 52 | 13 | base-p26176 | base-p38000 | 22830 | 23076 | +0.07% | -2.17% to +2.39% | -1.98% | +0.74% | +0.00% | +1.06% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.25% | +0.39% | -0.50% | -1.87% to +1.69% | +0.25% | +0.50% | -0.39% |
| cycles, user | -0.35% | +0.37% | -1.30% | -4.50% to +4.60% | +0.35% | +1.31% | -0.37% |
| cycles, kernel | -0.01% | +0.24% | -0.55% | -2.88% to +2.74% | +0.02% | +0.55% | -0.23% |
| instructions, user | -0.22% | -0.21% | -0.22% | -0.25% to -0.17% | +0.22% | +0.22% | +0.21% |
| L1 instruction-cache misses, user | +0.23% | +0.63% | -0.29% | -4.10% to +3.18% | -0.22% | +0.30% | -0.62% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 7 | base-p35808 | head-p35808 | 22486 | 22392 | -0.45% | -3.96% to +3.05% | -1.91% | +0.28% | -0.20% | -1.06% |
| 3 | 2 | base-p15120 | head-p15120 | 22640 | 22675 | +0.75% | -3.84% to +2.50% | +1.99% | +0.21% | -0.21% | +1.73% |
| 6 | 12 | base-p15536 | head-p15536 | 22773 | 22790 | +0.71% | -1.67% to +27.68% | +0.28% | +0.84% | -0.17% | -1.32% |
| 7 | 1 | base-p320 | head-p320 | 23050 | 23094 | +0.83% | -1.56% to +7.85% | +0.37% | +1.36% | -0.22% | -1.14% |
| 10 | 23 | base-p26592 | head-p26592 | 22870 | 22504 | -1.33% | -5.45% to +1.66% | -3.54% | -0.66% | -0.22% | -4.10% |
| 11 | 4 | base-p40624 | head-p40624 | 22882 | 23315 | +1.18% | -10.76% to +3.32% | +3.23% | +0.56% | -0.24% | +0.54% |
| 14 | 16 | base-p21424 | head-p21424 | 22842 | 22795 | -0.39% | -2.05% to +2.64% | +2.17% | -0.66% | -0.18% | +3.18% |
| 15 | 8 | base-p5552 | head-p5552 | 22675 | 22807 | +0.98% | -4.94% to +2.54% | -0.71% | +1.03% | -0.22% | +0.03% |
| 18 | 26 | base-p21776 | head-p21776 | 22858 | 23179 | +0.39% | -4.67% to +3.40% | +0.02% | +0.11% | -0.22% | +1.78% |
| 19 | 5 | base-p10304 | head-p10304 | 22829 | 22567 | -1.54% | -9.94% to +2.96% | -2.86% | -1.44% | -0.21% | +0.63% |
| 22 | 24 | base-p37296 | head-p37296 | 22657 | 22550 | -0.55% | -2.26% to +0.92% | -0.97% | -0.55% | -0.20% | +0.75% |
| 23 | 17 | base-p36160 | head-p36160 | 22267 | 22669 | +1.69% | -2.08% to +3.22% | -1.14% | +2.74% | -0.25% | +0.48% |
| 26 | 9 | base-p20288 | head-p20288 | 23062 | 22973 | +0.12% | -2.68% to +1.66% | -1.20% | +0.58% | -0.21% | -1.42% |
| 27 | 18 | base-p5904 | head-p5904 | 22655 | 22502 | -0.54% | -2.62% to +3.40% | -2.24% | -0.67% | -0.20% | +1.09% |
| 30 | 11 | base-p736 | head-p736 | 22818 | 22709 | -0.16% | -3.44% to +0.85% | -1.53% | +0.16% | -0.22% | +1.82% |
| 31 | 21 | base-p1088 | head-p1088 | 22494 | 22580 | -1.22% | -3.32% to +4.39% | +1.07% | -1.66% | -0.22% | +0.43% |
| 34 | 14 | base-p36880 | head-p36880 | 22378 | 22400 | +0.30% | -3.54% to +2.18% | +2.52% | -1.10% | -0.22% | +0.42% |
| 35 | 22 | base-p15888 | head-p15888 | 22642 | 22861 | +1.48% | -1.94% to +2.36% | +4.60% | +0.19% | -0.21% | +1.11% |
| 38 | 15 | base-p10720 | head-p10720 | 22957 | 22726 | -0.50% | -2.62% to +0.47% | -2.32% | -0.13% | -0.21% | -0.29% |
| 39 | 25 | base-p11072 | head-p11072 | 22759 | 22428 | -1.58% | -4.33% to +1.42% | -4.50% | -0.95% | -0.22% | -1.70% |
| 42 | 6 | base-p21008 | head-p21008 | 22787 | 22442 | -1.87% | -3.36% to +3.78% | +0.54% | -2.88% | -0.22% | -0.14% |
| 43 | 10 | base-p30992 | head-p30992 | 22906 | 22907 | -0.05% | -3.16% to +1.97% | -1.30% | +0.24% | -0.22% | -3.41% |
| 46 | 3 | base-p25824 | head-p25824 | 22438 | 22402 | -0.44% | -4.46% to +4.90% | +1.21% | -0.54% | -0.24% | +0.03% |
| 47 | 20 | base-p31408 | head-p31408 | 22707 | 22613 | -0.35% | -3.13% to +2.58% | +0.33% | -0.46% | -0.21% | -2.84% |
| 50 | 19 | base-p16608 | head-p16608 | 22581 | 22827 | +0.89% | -1.14% to +2.26% | +0.35% | +0.95% | -0.22% | -0.14% |
| 51 | 13 | base-p26176 | head-p26176 | 23090 | 22970 | -0.71% | -2.62% to +0.16% | -1.66% | -0.43% | -0.17% | +1.02% |

## Code aligned beyond 16 bytes

`base`: 4184 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 43, 16: 3873), 0 aligned beyond 16 bytes.

`head`: 4376 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 47, 16: 4061), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

