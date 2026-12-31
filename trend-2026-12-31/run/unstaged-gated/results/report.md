# trend-2026-12-31: `unstaged` across placements, the gated run

Run sealed-v2-1cac92e7-2cc0-47e9-af0c-577cca2ffee3, plan sha256 db119c4988bf6b6f195e75a8f8cc9a6f6ba9d88fef0f9a77f3050ddc712c8a9f, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 42292a84c1a119fad434e5fc0660c6e82065c2d2, head 28736569ef7941a16c988f1ffb4d305e9f6eb458; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.122+deb13-amd64. K = 35 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123102. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 23rd smallest of the 35 placement medians and the lower bound the 13th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own: a route that says unstaged, a short str out. In the trend because it is the least a request can be: the connection, the routing and the answer written, with no stage and no page, so a cost added around the handler is the largest share of this request that it is of any. Not read by it: a stage's cost, a page's rendering, and every path neither workload takes; two requests to one probe do not show every cost a change counts.

K = 35 is the smallest at which the sizing check passes from run sealed-v2-f7c08aab-abf5-4048-ba67-f64221afb925: normal 7714 failing draws of 200000, smoothed 8252 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 35 of 35 | -0.24% | +0.26% | -0.44% | |
| aa-unstaged, labels swapped | | +0.24% | +0.44% | -0.26% | A/A: **resolved** |
| change-unstaged | 35 of 35 | -0.70% | -0.16% | -0.91% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -2.51% to +1.87% (standard deviation 0.91%); the change's: -2.48% to +0.91%.

- The margin, `unstaged`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 30 of 35 (resolution: 30; margin: 30) if the remaining placements are valid. All 35 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 23rd value `< 0.01` | 24 | yes | no |
| A/A labels swapped: resolution | 23rd value `< 0.01` | 30 | yes | yes |
| Change: margin | 23rd value `< 0.01` | 23 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.24% | +0.26% | -0.44% | -2.51% to +1.87% | +0.24% | +0.44% | -0.26% |
| cycles, user | +0.11% | +1.09% | -0.92% | -4.78% to +4.00% | -0.11% | +0.93% | -1.07% |
| cycles, kernel | -0.04% | +0.28% | -0.55% | -2.82% to +1.78% | +0.04% | +0.56% | -0.28% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.08% to +0.06% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.28% | +0.98% | -1.47% | -7.36% to +5.32% | +0.28% | +1.50% | -0.97% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 19 | base-p16608 | base-p6592 | 22764 | 22998 | +0.98% | -3.53% to +2.50% | +1.13% | +0.27% | +0.03% | -1.86% |
| 4 | 11 | base-p736 | base-p22496 | 22496 | 22891 | +0.96% | -1.88% to +5.24% | +2.80% | +0.64% | +0.00% | +2.25% |
| 5 | 28 | base-p6320 | base-p16928 | 22563 | 22622 | +0.50% | -1.45% to +3.54% | +1.09% | +0.46% | +0.00% | -1.14% |
| 8 | 8 | base-p5552 | base-p17680 | 22673 | 22806 | +0.26% | -1.32% to +3.62% | +1.93% | -0.45% | -0.00% | +4.96% |
| 9 | 25 | base-p11072 | base-p16224 | 22787 | 22851 | +0.70% | -3.78% to +1.62% | -1.32% | +1.25% | -0.00% | +4.09% |
| 12 | 26 | base-p21776 | base-p1440 | 22642 | 22748 | +0.60% | -2.57% to +2.36% | -1.41% | +1.11% | +0.00% | +0.01% |
| 13 | 31 | base-p1504 | base-p20528 | 22953 | 22853 | -0.35% | -1.89% to +1.45% | -2.77% | +0.28% | +0.00% | -1.70% |
| 16 | 4 | base-p40624 | base-p27648 | 22879 | 22740 | -1.14% | -2.02% to +1.50% | -1.53% | -0.40% | +0.00% | +0.59% |
| 17 | 22 | base-p15888 | base-p11408 | 23045 | 22775 | -1.02% | -2.60% to +3.40% | -4.78% | -0.04% | +0.00% | -4.39% |
| 20 | 34 | base-p37648 | base-p27008 | 22664 | 22787 | +0.95% | -0.61% to +2.25% | +0.73% | +1.01% | -0.01% | +4.56% |
| 21 | 24 | base-p37296 | base-p26896 | 22878 | 23254 | +0.35% | -1.93% to +4.06% | +1.46% | +0.38% | -0.02% | +2.71% |
| 24 | 10 | base-p30992 | base-p33184 | 23049 | 22836 | -1.14% | -6.88% to +4.13% | -1.89% | -1.68% | +0.00% | +0.24% |
| 25 | 33 | base-p26944 | base-p39424 | 23262 | 23038 | -1.23% | -3.34% to +0.55% | +1.10% | -1.76% | +0.00% | -2.90% |
| 28 | 18 | base-p5904 | base-p17280 | 22936 | 22707 | -1.17% | -1.99% to +4.77% | -3.16% | -0.55% | +0.06% | -7.36% |
| 29 | 16 | base-p21424 | base-p1840 | 23138 | 23186 | -0.27% | -2.30% to +3.49% | +2.44% | -0.72% | -0.00% | -3.25% |
| 32 | 13 | base-p26176 | base-p38000 | 22946 | 22758 | -0.93% | -2.36% to +1.48% | -0.76% | -0.67% | +0.01% | +1.76% |
| 33 | 7 | base-p35808 | base-p32464 | 23021 | 22855 | -0.30% | -1.83% to +0.18% | +0.07% | -0.05% | -0.00% | +0.98% |
| 36 | 30 | base-p31760 | base-p36528 | 22754 | 22785 | +0.33% | -1.68% to +2.90% | -1.61% | +0.79% | +0.00% | -1.47% |
| 37 | 9 | base-p20288 | base-p7008 | 23025 | 22623 | -1.41% | -3.64% to +3.59% | +2.10% | -1.21% | -0.02% | +5.32% |
| 40 | 6 | base-p21008 | base-p2192 | 22673 | 22819 | +0.64% | -1.11% to +3.30% | +0.52% | +0.01% | -0.08% | -0.28% |
| 41 | 35 | base-p11488 | base-p14400 | 22668 | 23148 | +1.87% | -0.39% to +4.54% | +2.14% | +1.78% | +0.00% | -0.71% |
| 44 | 17 | base-p36160 | base-p32064 | 22931 | 22447 | -0.86% | -4.76% to +1.67% | +1.10% | -1.79% | +0.00% | -0.58% |
| 45 | 2 | base-p15120 | base-p12160 | 22571 | 22670 | +0.76% | -3.07% to +3.45% | +0.11% | +1.20% | -0.03% | -4.06% |
| 48 | 15 | base-p10720 | base-p12528 | 22985 | 22934 | -0.44% | -1.71% to +1.54% | -2.99% | -0.00% | +0.00% | -3.08% |
| 49 | 3 | base-p25824 | base-p38336 | 23134 | 22855 | -0.65% | -6.03% to +2.16% | -1.13% | -0.62% | -0.00% | -4.97% |
| 52 | 14 | base-p36880 | base-p27312 | 22902 | 22834 | -0.16% | -4.46% to +4.09% | +2.14% | -0.57% | -0.04% | +2.07% |
| 53 | 29 | base-p16960 | base-p6256 | 22970 | 23026 | -0.24% | -1.54% to +4.94% | +0.45% | -0.18% | +0.00% | +3.59% |
| 56 | 1 | base-p320 | base-p22848 | 23002 | 22990 | +0.08% | -1.79% to +1.87% | +4.00% | -1.53% | +0.00% | +3.43% |
| 57 | 32 | base-p16304 | base-p12080 | 22700 | 22385 | -2.51% | -3.96% to +0.93% | -1.11% | -2.82% | +0.03% | -2.49% |
| 60 | 21 | base-p1088 | base-p22096 | 23087 | 23013 | -0.58% | -3.12% to +5.71% | +0.68% | -0.85% | +0.01% | +2.33% |
| 61 | 5 | base-p10304 | base-p12880 | 22672 | 22731 | +0.12% | -3.25% to +3.72% | -0.23% | +0.30% | +0.02% | +0.78% |
| 64 | 12 | base-p15536 | base-p11808 | 22460 | 22931 | +1.22% | -3.06% to +5.89% | +2.51% | +0.42% | -0.01% | +3.66% |
| 65 | 20 | base-p31408 | base-p32768 | 22435 | 22617 | -0.27% | -5.49% to +4.01% | -2.78% | +0.50% | -0.04% | -4.00% |
| 68 | 27 | base-p36576 | base-p31712 | 22755 | 22831 | -0.02% | -2.05% to +2.51% | -0.30% | +0.00% | -0.00% | -1.07% |
| 69 | 23 | base-p26592 | base-p37584 | 23405 | 23103 | -1.03% | -3.36% to +4.54% | -0.92% | -1.00% | +0.00% | -3.25% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.70% | -0.16% | -0.91% | -2.48% to +0.91% | +0.71% | +0.92% | +0.16% |
| cycles, user | -2.39% | -1.67% | -3.19% | -6.26% to +1.74% | +2.45% | +3.30% | +1.71% |
| cycles, kernel | -0.10% | +0.20% | -0.50% | -1.95% to +1.25% | +0.10% | +0.50% | -0.20% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.05% to +0.06% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.82% | +0.09% | -1.57% | -5.64% to +3.30% | +0.83% | +1.60% | -0.09% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 19 | base-p16608 | head-p16608 | 22887 | 22389 | -1.74% | -4.96% to -0.89% | -4.40% | -0.56% | +0.00% | -4.36% |
| 3 | 11 | base-p736 | head-p736 | 22554 | 22565 | -0.13% | -2.37% to +1.05% | -5.27% | +1.24% | +0.02% | -1.73% |
| 6 | 28 | base-p6320 | head-p6320 | 22610 | 22307 | -1.40% | -4.23% to +1.37% | -3.06% | -0.73% | -0.00% | -1.52% |
| 7 | 8 | base-p5552 | head-p5552 | 22571 | 22817 | +0.66% | -1.10% to +4.59% | +0.82% | +0.81% | +0.00% | +3.30% |
| 10 | 25 | base-p11072 | head-p11072 | 23044 | 22415 | -2.15% | -5.37% to +1.28% | -4.92% | -0.87% | +0.02% | +0.35% |
| 11 | 26 | base-p21776 | head-p21776 | 23039 | 22955 | +0.38% | -4.08% to +3.61% | -1.65% | +0.20% | +0.00% | -0.78% |
| 14 | 31 | base-p1504 | head-p1504 | 23094 | 22918 | -0.70% | -3.15% to +1.29% | -0.46% | -0.75% | +0.00% | -0.63% |
| 15 | 4 | base-p40624 | head-p40624 | 22834 | 22461 | -1.89% | -4.05% to +0.70% | -2.00% | -1.95% | +0.00% | -2.08% |
| 18 | 22 | base-p15888 | head-p15888 | 22904 | 22695 | -1.33% | -5.15% to +1.02% | -3.79% | +0.40% | +0.00% | -5.64% |
| 19 | 34 | base-p37648 | head-p37648 | 22879 | 22729 | -0.35% | -2.40% to +3.14% | +0.53% | -0.43% | -0.00% | +0.35% |
| 22 | 24 | base-p37296 | head-p37296 | 22946 | 23022 | +0.56% | -1.33% to +1.92% | -1.67% | +1.17% | +0.00% | -1.41% |
| 23 | 10 | base-p30992 | head-p30992 | 23117 | 22865 | -1.21% | -5.81% to +0.84% | -4.64% | -0.10% | +0.03% | -3.32% |
| 26 | 33 | base-p26944 | head-p26944 | 22947 | 23007 | +0.18% | -1.80% to +3.04% | -1.01% | -0.43% | -0.05% | +1.09% |
| 27 | 18 | base-p5904 | head-p5904 | 23040 | 22712 | -0.94% | -4.07% to +1.98% | -0.45% | -1.06% | +0.01% | -0.36% |
| 30 | 16 | base-p21424 | head-p21424 | 22981 | 22862 | -0.46% | -2.95% to +1.76% | -3.02% | +0.18% | +0.06% | -2.24% |
| 31 | 13 | base-p26176 | head-p26176 | 22894 | 22911 | -0.20% | -2.08% to +3.03% | -0.41% | -0.28% | -0.05% | +2.86% |
| 34 | 7 | base-p35808 | head-p35808 | 22771 | 22610 | -0.24% | -1.70% to +1.57% | -2.39% | +0.49% | -0.00% | -1.08% |
| 35 | 30 | base-p31760 | head-p31760 | 22647 | 22600 | -0.03% | -2.21% to +0.91% | -1.13% | +0.51% | -0.00% | +1.05% |
| 38 | 9 | base-p20288 | head-p20288 | 22910 | 22776 | -0.85% | -2.00% to +0.94% | -2.26% | -0.50% | -0.00% | +1.55% |
| 39 | 6 | base-p21008 | head-p21008 | 22768 | 22708 | +0.11% | -3.10% to +3.41% | +1.74% | -0.52% | +0.03% | +2.02% |
| 42 | 35 | base-p11488 | head-p11488 | 22777 | 22750 | -1.21% | -5.82% to +2.78% | -4.58% | -0.79% | -0.00% | -0.82% |
| 43 | 17 | base-p36160 | head-p36160 | 22672 | 22517 | -0.91% | -3.29% to +3.10% | -1.14% | -0.42% | +0.02% | +0.14% |
| 46 | 2 | base-p15120 | head-p15120 | 22732 | 22856 | +0.70% | -3.22% to +2.71% | -0.75% | +0.96% | +0.00% | +2.05% |
| 47 | 15 | base-p10720 | head-p10720 | 22921 | 22861 | -1.32% | -5.94% to +3.23% | -3.88% | -0.53% | -0.00% | -3.49% |
| 50 | 3 | base-p25824 | head-p25824 | 23125 | 22537 | -1.17% | -4.39% to +1.30% | -2.17% | -0.69% | +0.00% | -4.11% |
| 51 | 14 | base-p36880 | head-p36880 | 22657 | 22603 | +0.23% | -4.19% to +3.11% | -3.70% | +0.64% | -0.01% | -1.02% |
| 54 | 29 | base-p16960 | head-p16960 | 22792 | 22781 | -0.73% | -1.68% to +1.01% | -4.38% | +0.49% | -0.01% | +1.90% |
| 55 | 1 | base-p320 | head-p320 | 22465 | 22530 | -0.16% | -1.28% to +4.17% | -1.79% | +0.19% | +0.00% | +0.09% |
| 58 | 32 | base-p16304 | head-p16304 | 23055 | 22866 | -0.91% | -2.31% to +1.58% | -3.90% | +0.19% | +0.02% | -4.45% |
| 59 | 21 | base-p1088 | head-p1088 | 23332 | 22593 | -2.47% | -5.58% to -1.14% | -5.50% | -1.36% | -0.00% | -1.57% |
| 62 | 5 | base-p10304 | head-p10304 | 22578 | 22668 | +0.91% | -3.01% to +7.02% | +1.27% | +0.74% | +0.00% | +0.80% |
| 63 | 12 | base-p15536 | head-p15536 | 22567 | 22366 | +0.29% | -3.07% to +2.13% | -2.47% | +1.25% | +0.00% | -0.15% |
| 66 | 20 | base-p31408 | head-p31408 | 23060 | 22563 | -2.48% | -6.64% to +2.11% | -6.26% | -1.45% | -0.00% | -2.77% |
| 67 | 27 | base-p36576 | head-p36576 | 22916 | 22634 | -0.73% | -4.45% to +0.63% | -3.19% | -0.09% | +0.01% | -3.33% |
| 70 | 23 | base-p26592 | head-p26592 | 23208 | 22863 | -0.02% | -4.51% to +0.59% | -2.72% | +0.49% | +0.02% | -2.21% |

## Code aligned beyond 16 bytes

`base`: 4376 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 47, 16: 4061), 0 aligned beyond 16 bytes.

`head`: 4406 input sections in `.text` (by alignment: 1: 168, 4: 101, 8: 47, 16: 4090), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

