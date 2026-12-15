# trend-2026-12-15: `plain` across placements, the gated run

Run sealed-v1-5632662b-22a7-4547-8e22-0dc4a63bd193, plan sha256 e9a8f51ba932ce152b7dff454dc4c3084494cc22eb192257f0dab9d8e7fb7ae0, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 0b961beb8a5537f2de275a64f3bac686b011f489, head 6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.117+deb13-amd64. K = 42 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121501. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 27th smallest of the 42 placement medians and the lower bound the 16th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /private to the probe's configuration plain, no request header of its own: the record page for one visitor, about 6 KB, not kept. In the trend because it is the whole of a page's request: the connection, the routing, the stages, the handler, the page rendered and its headers written, so a cost added to any of them on this request's path shows here. Not read by it: a cost on a path this request does not take (a request body, a compressed answer, a stream, a patch, a session), which the two workloads together do not show either.

K = 42 is the smallest at which the sizing check passes from run sealed-v1-087ee334-b108-4b1f-89ea-2541b9d88671: normal 5654 failing draws of 200000, smoothed 8153 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-plain, as recorded | 42 of 42 | +0.16% | +0.60% | +0.02% | |
| aa-plain, labels swapped | | -0.16% | -0.02% | -0.59% | A/A: **resolved** |
| change-plain | 42 of 42 | -0.23% | +0.07% | -0.72% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -3.40% to +2.66% (standard deviation 1.32%); the change's: -2.49% to +2.95%.

- The margin, `plain`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 38 of 42 (resolution: 38; margin: 38) if the remaining placements are valid. All 42 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 27th value `< 0.01` | 38 | yes | yes |
| A/A labels swapped: resolution | 27th value `< 0.01` | 33 | yes | no |
| Change: margin | 27th value `< 0.01` | 31 | yes | no |

## aa-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.16% | +0.60% | +0.02% | -3.40% to +2.66% | -0.16% | -0.02% | -0.59% |
| cycles, user | -0.01% | +0.57% | -0.34% | -4.46% to +2.50% | +0.01% | +0.34% | -0.57% |
| cycles, kernel | +0.31% | +0.61% | +0.03% | -3.07% to +3.46% | -0.30% | -0.03% | -0.61% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.33% | +0.39% | -0.96% | -6.23% to +4.35% | +0.36% | +0.97% | -0.39% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 36 | base-p22192 | base-p832 | 37882 | 37302 | -1.00% | -5.38% to +2.51% | -0.56% | -0.40% | +0.00% | +0.38% |
| 4 | 11 | base-p736 | base-p22496 | 37985 | 38524 | +1.18% | -3.04% to +3.74% | +0.95% | +0.61% | -0.00% | -2.57% |
| 5 | 27 | base-p36576 | base-p31712 | 37565 | 37559 | +0.19% | -2.71% to +5.29% | +0.48% | -0.02% | -0.00% | -1.93% |
| 8 | 7 | base-p35808 | base-p32464 | 37844 | 37707 | +0.11% | -3.71% to +2.39% | -0.85% | +0.74% | +0.00% | +3.22% |
| 9 | 12 | base-p15536 | base-p11808 | 37416 | 37226 | -1.44% | -2.91% to +3.15% | -2.59% | +0.47% | +0.00% | -4.56% |
| 12 | 34 | base-p37648 | base-p27008 | 36942 | 37120 | +0.39% | -1.85% to +4.47% | +0.57% | +0.24% | -0.00% | -1.13% |
| 13 | 40 | base-p32176 | base-p35664 | 36863 | 36907 | +0.60% | -2.41% to +3.21% | +0.71% | +0.17% | -0.00% | -0.96% |
| 16 | 20 | base-p31408 | base-p32768 | 37316 | 37129 | -0.86% | -2.63% to +2.11% | -0.11% | -1.05% | +0.00% | -3.05% |
| 17 | 26 | base-p21776 | base-p1440 | 38145 | 37807 | +0.05% | -5.34% to +5.10% | +0.31% | +0.10% | +0.00% | -6.23% |
| 20 | 1 | base-p320 | base-p22848 | 37300 | 37450 | -0.00% | -1.68% to +4.20% | +0.60% | +0.15% | +0.00% | +0.61% |
| 21 | 30 | base-p31760 | base-p36528 | 37024 | 37517 | +1.57% | -0.71% to +4.69% | +1.25% | +1.51% | +0.00% | +0.52% |
| 24 | 33 | base-p26944 | base-p39424 | 37900 | 37423 | -0.84% | -5.82% to +5.36% | -1.98% | +0.17% | -0.00% | -3.23% |
| 25 | 23 | base-p26592 | base-p37584 | 37895 | 38174 | +0.14% | -2.13% to +2.46% | -1.50% | +1.52% | -0.00% | -0.30% |
| 28 | 16 | base-p21424 | base-p1840 | 37388 | 37078 | -0.72% | -3.63% to +1.98% | -0.34% | -0.17% | -0.00% | -0.26% |
| 29 | 6 | base-p21008 | base-p2192 | 37578 | 36342 | -2.38% | -5.13% to -0.66% | -2.78% | -2.34% | -0.00% | -1.49% |
| 32 | 32 | base-p16304 | base-p12080 | 38157 | 37293 | -2.32% | -5.53% to +4.10% | -4.46% | -2.42% | +0.00% | -3.63% |
| 33 | 29 | base-p16960 | base-p6256 | 36636 | 37489 | +2.32% | -0.77% to +4.80% | +2.43% | +2.09% | +0.00% | +0.54% |
| 36 | 10 | base-p30992 | base-p33184 | 37234 | 37670 | +1.29% | -1.52% to +3.74% | +2.06% | +0.94% | +0.00% | -0.82% |
| 37 | 15 | base-p10720 | base-p12528 | 37772 | 38281 | +0.12% | -1.96% to +3.96% | +1.20% | -0.86% | -0.00% | +2.86% |
| 40 | 18 | base-p5904 | base-p17280 | 37952 | 37397 | -1.69% | -3.49% to +1.94% | -1.01% | -2.02% | -0.00% | +0.87% |
| 41 | 2 | base-p15120 | base-p12160 | 37151 | 37324 | +0.02% | -3.12% to +3.42% | +0.16% | +1.20% | +0.00% | +2.23% |
| 44 | 4 | base-p40624 | base-p27648 | 37401 | 38151 | +1.94% | -1.15% to +5.08% | +1.47% | +2.01% | +0.00% | +0.55% |
| 45 | 3 | base-p25824 | base-p38336 | 37465 | 37568 | +0.14% | -4.08% to +3.95% | -0.51% | +0.41% | +0.00% | -0.93% |
| 48 | 21 | base-p1088 | base-p22096 | 38103 | 38212 | -0.26% | -5.32% to +2.29% | -0.50% | -0.82% | -0.00% | -0.21% |
| 49 | 8 | base-p5552 | base-p17680 | 37885 | 38513 | +1.04% | -3.32% to +5.72% | -0.33% | +2.02% | +0.00% | +2.02% |
| 52 | 25 | base-p11072 | base-p16224 | 37462 | 37482 | +1.47% | -3.14% to +2.78% | +1.49% | +0.92% | +0.00% | +1.20% |
| 53 | 35 | base-p11488 | base-p14400 | 37301 | 37554 | +0.23% | -2.65% to +5.37% | -1.62% | +1.65% | +0.00% | +0.39% |
| 56 | 5 | base-p10304 | base-p12880 | 37850 | 37782 | +1.49% | -5.42% to +4.14% | +1.56% | +0.37% | +0.00% | -1.67% |
| 57 | 13 | base-p26176 | base-p38000 | 38291 | 37088 | -3.40% | -6.15% to +1.78% | -3.54% | -3.07% | -0.00% | -1.95% |
| 60 | 19 | base-p16608 | base-p6592 | 37451 | 38073 | +0.50% | -0.13% to +3.94% | +1.04% | +0.55% | +0.00% | +0.29% |
| 61 | 9 | base-p20288 | base-p7008 | 38031 | 38161 | +0.61% | -3.64% to +5.90% | +0.12% | +0.50% | +0.00% | -2.47% |
| 64 | 14 | base-p36880 | base-p27312 | 37040 | 37955 | +2.66% | -2.36% to +4.38% | +2.50% | +3.46% | +0.00% | +2.44% |
| 65 | 31 | base-p1504 | base-p20528 | 37378 | 38092 | +2.00% | -4.28% to +4.03% | +1.77% | +1.67% | +0.00% | +3.80% |
| 68 | 28 | base-p6320 | base-p16928 | 37339 | 37709 | +0.75% | -2.65% to +2.38% | -0.21% | +0.67% | +0.00% | -0.36% |
| 69 | 24 | base-p37296 | base-p26896 | 38051 | 37680 | -1.26% | -5.84% to +2.07% | -2.10% | -0.44% | -0.00% | -0.79% |
| 72 | 17 | base-p36160 | base-p32064 | 37220 | 37157 | -0.14% | -4.02% to +3.42% | -0.32% | -0.08% | +0.00% | -3.45% |
| 73 | 42 | base-p12560 | base-p9504 | 37551 | 38196 | +1.51% | -0.77% to +3.01% | +2.15% | +0.76% | +0.00% | +4.35% |
| 76 | 37 | base-p32832 | base-p29200 | 37614 | 37364 | -1.10% | -4.17% to +1.19% | -0.51% | -1.23% | -0.00% | -1.37% |
| 77 | 41 | base-p1856 | base-p23072 | 37719 | 38294 | +1.69% | -1.71% to +4.11% | +2.20% | +1.20% | -0.00% | -0.53% |
| 80 | 22 | base-p15888 | base-p11408 | 37622 | 37613 | +0.73% | -2.93% to +3.73% | -0.06% | -0.26% | -0.00% | +0.57% |
| 81 | 39 | base-p17376 | base-p7248 | 38579 | 38109 | -0.87% | -4.75% to +1.32% | -2.59% | +0.03% | -0.00% | +1.28% |
| 84 | 38 | base-p6672 | base-p16656 | 37698 | 38004 | +0.23% | -3.30% to +3.34% | +0.04% | -0.52% | -0.00% | -1.76% |

## change-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.23% | +0.07% | -0.72% | -2.49% to +2.95% | +0.23% | +0.73% | -0.06% |
| cycles, user | -0.55% | -0.28% | -1.02% | -4.56% to +2.32% | +0.56% | +1.03% | +0.28% |
| cycles, kernel | -0.13% | +0.38% | -0.62% | -2.80% to +4.14% | +0.14% | +0.62% | -0.37% |
| instructions, user | +0.04% | +0.04% | +0.04% | +0.03% to +0.04% | -0.04% | -0.04% | -0.04% |
| L1 instruction-cache misses, user | -0.95% | -0.16% | -1.39% | -5.62% to +3.76% | +0.96% | +1.41% | +0.17% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 36 | base-p22192 | head-p22192 | 37976 | 37197 | -1.21% | -5.35% to +0.39% | -4.56% | -0.35% | +0.04% | -4.83% |
| 3 | 11 | base-p736 | head-p736 | 37928 | 37740 | +0.11% | -1.97% to +3.10% | -0.21% | +0.27% | +0.04% | -0.16% |
| 6 | 27 | base-p36576 | head-p36576 | 37062 | 37451 | +0.23% | -5.53% to +3.50% | +1.67% | -0.49% | +0.04% | -0.14% |
| 7 | 7 | base-p35808 | head-p35808 | 37729 | 38068 | +0.50% | -2.31% to +3.07% | +0.01% | +0.56% | +0.04% | +0.52% |
| 10 | 12 | base-p15536 | head-p15536 | 37329 | 37465 | +0.20% | -3.13% to +2.92% | -1.21% | +0.29% | +0.04% | -5.27% |
| 11 | 34 | base-p37648 | head-p37648 | 37288 | 37474 | +0.56% | -1.75% to +4.42% | +0.37% | +0.96% | +0.04% | -0.69% |
| 14 | 40 | base-p32176 | head-p32176 | 37227 | 38037 | +2.95% | -2.72% to +4.57% | +1.53% | +4.14% | +0.04% | -0.16% |
| 15 | 20 | base-p31408 | head-p31408 | 37801 | 37679 | -0.07% | -3.92% to +1.32% | -1.40% | +0.99% | +0.04% | -2.57% |
| 18 | 26 | base-p21776 | head-p21776 | 37583 | 37479 | +0.48% | -3.07% to +2.20% | +0.62% | +0.56% | +0.04% | -1.30% |
| 19 | 1 | base-p320 | head-p320 | 38003 | 37708 | -0.93% | -1.67% to +3.03% | -0.28% | -0.94% | +0.04% | -1.58% |
| 22 | 30 | base-p31760 | head-p31760 | 37631 | 37490 | -0.32% | -1.33% to +2.63% | +0.43% | -1.02% | +0.04% | +0.06% |
| 23 | 33 | base-p26944 | head-p26944 | 37677 | 37362 | -0.59% | -4.24% to +5.61% | -1.43% | -0.78% | +0.04% | +0.16% |
| 26 | 23 | base-p26592 | head-p26592 | 38169 | 38009 | -0.94% | -3.93% to +4.79% | -0.51% | -0.26% | +0.04% | +3.12% |
| 27 | 16 | base-p21424 | head-p21424 | 37287 | 37058 | -2.06% | -4.75% to +5.59% | -0.66% | -2.22% | +0.04% | -0.38% |
| 30 | 6 | base-p21008 | head-p21008 | 37567 | 37084 | -1.00% | -4.57% to +4.23% | -1.69% | -0.96% | +0.04% | -0.92% |
| 31 | 32 | base-p16304 | head-p16304 | 37961 | 37343 | -0.37% | -3.93% to +1.27% | -2.36% | +0.38% | +0.04% | -5.22% |
| 34 | 29 | base-p16960 | head-p16960 | 36828 | 37161 | +0.67% | -4.84% to +5.50% | +0.98% | +1.29% | +0.04% | +1.49% |
| 35 | 10 | base-p30992 | head-p30992 | 37783 | 37690 | -0.22% | -2.32% to +3.62% | -0.56% | +0.37% | +0.04% | -1.00% |
| 38 | 15 | base-p10720 | head-p10720 | 38109 | 38233 | +0.07% | -3.10% to +3.29% | -0.78% | +0.45% | +0.04% | +2.47% |
| 39 | 18 | base-p5904 | head-p5904 | 37490 | 37169 | -1.51% | -3.51% to -0.18% | -1.57% | -1.15% | +0.04% | -0.98% |
| 42 | 2 | base-p15120 | head-p15120 | 37431 | 37578 | -0.86% | -3.82% to +1.49% | -0.81% | -0.92% | +0.04% | -1.38% |
| 43 | 4 | base-p40624 | head-p40624 | 37677 | 38186 | +2.95% | -3.85% to +4.12% | +1.25% | +3.02% | +0.04% | -3.48% |
| 46 | 3 | base-p25824 | head-p25824 | 37910 | 38615 | +1.95% | +0.31% to +3.57% | +2.32% | +2.17% | +0.04% | +3.17% |
| 47 | 21 | base-p1088 | head-p1088 | 38360 | 37566 | -1.77% | -3.13% to +1.61% | -0.88% | -1.62% | +0.04% | -1.39% |
| 50 | 8 | base-p5552 | head-p5552 | 37342 | 37635 | +0.09% | -1.12% to +2.61% | -1.06% | +1.56% | +0.04% | -1.52% |
| 51 | 25 | base-p11072 | head-p11072 | 37710 | 37774 | -0.12% | -1.52% to +1.81% | +0.34% | -0.62% | +0.04% | +0.04% |
| 54 | 35 | base-p11488 | head-p11488 | 37804 | 37643 | -1.03% | -2.64% to +1.12% | -0.36% | -0.96% | +0.04% | +3.76% |
| 55 | 5 | base-p10304 | head-p10304 | 37525 | 38017 | +1.83% | -2.42% to +5.82% | +1.15% | +0.56% | +0.04% | +1.66% |
| 58 | 13 | base-p26176 | head-p26176 | 38167 | 37693 | -1.26% | -2.75% to -0.71% | -3.11% | -0.01% | +0.03% | -4.91% |
| 59 | 19 | base-p16608 | head-p16608 | 38069 | 37803 | +0.17% | -3.08% to +2.56% | -0.19% | +0.42% | +0.04% | +1.39% |
| 62 | 9 | base-p20288 | head-p20288 | 37842 | 37559 | -1.17% | -2.37% to +5.17% | -0.44% | -1.67% | +0.04% | -2.64% |
| 63 | 14 | base-p36880 | head-p36880 | 37710 | 37078 | -2.49% | -4.18% to +2.21% | -3.41% | -1.37% | +0.04% | -5.62% |
| 66 | 31 | base-p1504 | head-p1504 | 38017 | 37860 | -0.06% | -6.61% to +2.92% | -0.54% | +1.32% | +0.04% | +1.93% |
| 67 | 28 | base-p6320 | head-p6320 | 37721 | 37961 | -0.10% | -4.89% to +2.78% | -2.33% | +1.88% | +0.04% | -0.89% |
| 70 | 24 | base-p37296 | head-p37296 | 37097 | 36997 | -0.23% | -3.64% to +2.46% | -1.27% | +0.35% | +0.04% | -2.66% |
| 71 | 17 | base-p36160 | head-p36160 | 37302 | 37533 | +0.64% | -1.31% to +4.21% | +0.50% | -0.26% | +0.04% | +1.03% |
| 74 | 42 | base-p12560 | head-p12560 | 38347 | 37540 | -0.72% | -4.13% to +1.83% | -1.56% | -0.43% | +0.04% | -1.82% |
| 75 | 37 | base-p32832 | head-p32832 | 37943 | 36952 | -1.80% | -7.80% to +4.19% | -2.01% | -2.73% | +0.04% | -3.00% |
| 78 | 41 | base-p1856 | head-p1856 | 36912 | 37989 | +2.34% | -0.05% to +2.95% | +1.27% | +1.60% | +0.04% | +0.99% |
| 79 | 22 | base-p15888 | head-p15888 | 36961 | 36773 | -0.52% | -3.37% to +1.78% | -0.35% | -1.38% | +0.04% | -1.30% |
| 82 | 39 | base-p17376 | head-p17376 | 37304 | 36420 | -2.37% | -6.69% to +2.40% | -1.71% | -2.80% | +0.04% | -3.44% |
| 83 | 38 | base-p6672 | head-p6672 | 37110 | 37208 | -1.37% | -4.33% to +5.47% | -1.02% | -2.02% | +0.04% | -3.23% |

## Code aligned beyond 16 bytes

`base`: 3855 input sections in `.text` (by alignment: 1: 164, 4: 78, 8: 33, 16: 3580), 0 aligned beyond 16 bytes.

`head`: 3886 input sections in `.text` (by alignment: 1: 166, 4: 78, 8: 33, 16: 3609), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

