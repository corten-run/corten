# trend-2026-12-30: `plain` across placements, the gated run

Run sealed-v2-ff13e7b8-357a-4442-a31b-55bc9f84cfdb, plan sha256 912fff272f7e9e882da4a8fef22d8cfb6a9d08aeb8a0ea28b91d2d67ebf2dbc4, inputs sha256 b71cef73adb90008586193bfee27ec125f48591445c626264c758a502e59f72e (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base d7ba133c9f929ec71b6db745e5b92b47db789505, head 60b9ea013ff8eb736268950fcb4b6776ce5aeced; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.122+deb13-amd64. K = 42 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123001. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 27th smallest of the 42 placement medians and the lower bound the 16th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /private to the probe's configuration plain, no request header of its own: the record page for one visitor, about 6 KB, not kept. In the trend because it is the whole of a page's request: the connection, the routing, the stages, the handler, the page rendered and its headers written, so a cost added to any of them on this request's path shows here. Not read by it: a cost on a path this request does not take (a request body, a compressed answer, a stream, a patch, a session), which the two workloads together do not show either.

K = 42 is the smallest at which the sizing check passes from run sealed-v2-92dc03a7-cf8f-438e-93cd-0fdce27ae0bc: normal 7007 failing draws of 200000, smoothed 9035 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-plain, as recorded | 42 of 42 | -0.22% | +0.56% | -0.83% | |
| aa-plain, labels swapped | | +0.22% | +0.84% | -0.56% | A/A: **resolved** |
| change-plain | 42 of 42 | +0.18% | +0.71% | -0.11% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -2.69% to +3.46% (standard deviation 1.56%); the change's: -3.99% to +4.31%.

- The margin, `plain`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 40 of 42 (resolution: 40; margin: 40) if the remaining placements are valid. All 42 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 27th value `< 0.01` | 35 | yes | no |
| A/A labels swapped: resolution | 27th value `< 0.01` | 40 | yes | yes |
| Change: margin | 27th value `< 0.01` | 35 | yes | no |

## aa-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.22% | +0.56% | -0.83% | -2.69% to +3.46% | +0.22% | +0.84% | -0.56% |
| cycles, user | -0.22% | +0.46% | -0.95% | -3.14% to +3.46% | +0.22% | +0.96% | -0.46% |
| cycles, kernel | +0.16% | +0.67% | -0.62% | -3.38% to +4.17% | -0.16% | +0.63% | -0.66% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.01% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.24% | +0.45% | -0.87% | -3.66% to +5.36% | +0.25% | +0.88% | -0.45% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 18 | base-p5904 | base-p17280 | 35878 | 35539 | -1.72% | -2.33% to +2.21% | -2.38% | +0.26% | -0.00% | -1.85% |
| 4 | 6 | base-p21008 | base-p2192 | 35335 | 35992 | +1.75% | -1.18% to +3.78% | +0.46% | +2.56% | +0.00% | +1.42% |
| 5 | 14 | base-p36880 | base-p27312 | 35924 | 35771 | -1.51% | -3.67% to +2.21% | -1.60% | -1.32% | -0.00% | -2.82% |
| 8 | 9 | base-p20288 | base-p7008 | 35770 | 35415 | -0.77% | -4.48% to +3.43% | -0.95% | -0.62% | -0.00% | -1.30% |
| 9 | 3 | base-p25824 | base-p38336 | 36048 | 35602 | -0.73% | -6.14% to +0.87% | -3.00% | +0.67% | +0.00% | +0.45% |
| 12 | 16 | base-p21424 | base-p1840 | 36915 | 36086 | -2.06% | -3.96% to +1.40% | -2.12% | -2.72% | -0.00% | +0.42% |
| 13 | 25 | base-p11072 | base-p16224 | 35465 | 36170 | +3.46% | -2.08% to +14.42% | +2.13% | +4.17% | +0.00% | +2.67% |
| 16 | 10 | base-p30992 | base-p33184 | 36112 | 36249 | +0.09% | -2.73% to +0.96% | -1.11% | +0.48% | +0.00% | -1.75% |
| 17 | 8 | base-p5552 | base-p17680 | 35730 | 36591 | +0.76% | -0.87% to +6.53% | +1.37% | +1.82% | +0.00% | -0.59% |
| 20 | 15 | base-p10720 | base-p12528 | 35581 | 35599 | +0.25% | -2.60% to +3.03% | +0.06% | +0.06% | -0.00% | +1.10% |
| 21 | 1 | base-p320 | base-p22848 | 35552 | 36412 | +3.44% | -1.21% to +6.28% | +2.93% | +3.50% | +0.00% | +5.29% |
| 24 | 7 | base-p35808 | base-p32464 | 36362 | 40671 | +2.21% | -12.08% to +34.44% | +0.01% | +1.88% | -0.00% | -1.01% |
| 25 | 20 | base-p31408 | base-p32768 | 36326 | 36059 | -0.84% | -3.11% to +2.74% | -1.62% | -0.72% | +0.00% | -0.40% |
| 28 | 5 | base-p10304 | base-p12880 | 35869 | 36084 | +0.56% | -1.54% to +1.93% | +0.69% | +0.35% | -0.00% | +0.24% |
| 29 | 39 | base-p17376 | base-p7248 | 36386 | 35397 | -2.69% | -7.67% to +0.41% | -2.75% | -3.38% | -0.00% | +1.03% |
| 32 | 12 | base-p15536 | base-p11808 | 36872 | 35967 | -1.17% | -3.41% to +24.03% | +0.67% | -1.52% | -0.00% | -0.87% |
| 33 | 24 | base-p37296 | base-p26896 | 36225 | 36841 | +2.40% | -1.52% to +7.52% | +1.97% | +2.22% | +0.00% | +1.26% |
| 36 | 11 | base-p736 | base-p22496 | 35912 | 36134 | +0.44% | -3.51% to +38.67% | +1.53% | +0.87% | +0.00% | -2.12% |
| 37 | 26 | base-p21776 | base-p1440 | 36222 | 36256 | +1.17% | -4.22% to +1.71% | -0.35% | +0.87% | -0.01% | +1.81% |
| 40 | 41 | base-p1856 | base-p23072 | 35527 | 35835 | -0.87% | -4.02% to +3.21% | +0.78% | -1.74% | -0.00% | +0.29% |
| 41 | 28 | base-p6320 | base-p16928 | 36065 | 35399 | -1.37% | -3.79% to +0.09% | -0.93% | -1.42% | -0.00% | -2.80% |
| 44 | 17 | base-p36160 | base-p32064 | 35790 | 35891 | +0.91% | -3.50% to +3.33% | +0.65% | +0.83% | +0.00% | -0.08% |
| 45 | 37 | base-p32832 | base-p29200 | 36262 | 35571 | -1.25% | -7.31% to +0.74% | -0.14% | -3.18% | -0.00% | -0.41% |
| 48 | 27 | base-p36576 | base-p31712 | 35897 | 35933 | +0.10% | -5.31% to +4.93% | -0.30% | +0.58% | -0.00% | -0.93% |
| 49 | 35 | base-p11488 | base-p14400 | 36417 | 36058 | -1.25% | -3.67% to +1.52% | -1.50% | -1.20% | -0.00% | +2.52% |
| 52 | 22 | base-p15888 | base-p11408 | 36021 | 36550 | +1.52% | -2.89% to +3.92% | +0.32% | +2.03% | -0.00% | -2.12% |
| 53 | 42 | base-p12560 | base-p9504 | 36224 | 36174 | -0.63% | -4.96% to +5.50% | -0.67% | -0.41% | +0.00% | -0.53% |
| 56 | 33 | base-p26944 | base-p39424 | 35987 | 35689 | -0.83% | -5.48% to +1.86% | -0.04% | -2.16% | -0.00% | -0.63% |
| 57 | 30 | base-p31760 | base-p36528 | 35906 | 35940 | +0.83% | -3.04% to +3.21% | +1.25% | -0.08% | -0.00% | -1.04% |
| 60 | 40 | base-p32176 | base-p35664 | 36022 | 35890 | -1.17% | -4.87% to +1.88% | -1.92% | -0.87% | +0.00% | -0.92% |
| 61 | 19 | base-p16608 | base-p6592 | 36643 | 36319 | -0.26% | -5.09% to +2.76% | -1.95% | +1.85% | +0.00% | +0.56% |
| 64 | 13 | base-p26176 | base-p38000 | 35558 | 36402 | +1.21% | -0.84% to +3.60% | +1.92% | +1.20% | -0.00% | +1.41% |
| 65 | 2 | base-p15120 | base-p12160 | 37002 | 36316 | -2.33% | -6.00% to +0.62% | -1.85% | -2.18% | -0.00% | +0.57% |
| 68 | 38 | base-p6672 | base-p16656 | 46676 | 42987 | -2.19% | -16.02% to +16.35% | -1.41% | -2.85% | -0.00% | -1.20% |
| 69 | 23 | base-p26592 | base-p37584 | 36109 | 35989 | +0.99% | -3.69% to +4.28% | +0.49% | +1.71% | -0.00% | +2.36% |
| 72 | 21 | base-p1088 | base-p22096 | 35986 | 36492 | +0.96% | -0.33% to +4.16% | +1.05% | +1.06% | +0.00% | +3.28% |
| 73 | 36 | base-p22192 | base-p832 | 36290 | 35466 | -2.37% | -4.55% to +1.26% | -1.59% | -2.91% | -0.00% | -3.66% |
| 76 | 4 | base-p40624 | base-p27648 | 36617 | 35659 | -1.83% | -4.56% to +1.04% | -3.14% | -0.74% | -0.00% | +0.42% |
| 77 | 31 | base-p1504 | base-p20528 | 35976 | 36238 | +1.33% | -1.40% to +30.98% | +3.46% | -0.06% | -0.00% | +5.36% |
| 80 | 32 | base-p16304 | base-p12080 | 35903 | 35944 | -0.18% | -1.67% to +14.55% | -0.48% | +0.37% | +0.00% | -1.94% |
| 81 | 34 | base-p37648 | base-p27008 | 36765 | 36526 | -0.53% | -3.93% to +1.94% | -1.76% | -0.39% | -0.00% | -1.91% |
| 84 | 29 | base-p16960 | base-p6256 | 35912 | 36449 | +1.62% | +0.38% to +7.42% | +2.34% | +1.47% | +0.00% | +2.65% |

## change-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.18% | +0.71% | -0.11% | -3.99% to +4.31% | -0.18% | +0.11% | -0.70% |
| cycles, user | +0.66% | +1.45% | -0.01% | -3.57% to +5.44% | -0.65% | +0.01% | -1.43% |
| cycles, kernel | +0.05% | +0.35% | -0.44% | -3.74% to +3.04% | -0.05% | +0.47% | -0.30% |
| instructions, user | +0.24% | +0.24% | +0.23% | +0.23% to +0.24% | -0.23% | -0.23% | -0.24% |
| L1 instruction-cache misses, user | +1.86% | +2.37% | +1.38% | -2.99% to +6.21% | -1.82% | -1.36% | -2.32% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 18 | base-p5904 | head-p5904 | 36180 | 36404 | +0.34% | -1.74% to +1.85% | -0.29% | +1.49% | +0.24% | +1.87% |
| 3 | 6 | base-p21008 | head-p21008 | 35686 | 36157 | +1.44% | -1.81% to +3.02% | +2.25% | +0.54% | +0.24% | +2.63% |
| 6 | 14 | base-p36880 | head-p36880 | 36451 | 36585 | +0.71% | -20.30% to +3.78% | +1.45% | -0.02% | +0.24% | +0.24% |
| 7 | 9 | base-p20288 | head-p20288 | 35762 | 36648 | +2.32% | -0.59% to +5.00% | +2.61% | +1.90% | +0.24% | -1.41% |
| 10 | 3 | base-p25824 | head-p25824 | 36662 | 36691 | -0.86% | -5.74% to +3.21% | -1.26% | +0.19% | +0.23% | +2.12% |
| 11 | 16 | base-p21424 | head-p21424 | 36761 | 36034 | -1.62% | -3.77% to +2.65% | -1.90% | -0.84% | +0.23% | +1.55% |
| 14 | 25 | base-p11072 | head-p11072 | 36475 | 36656 | +1.29% | -1.52% to +4.47% | +2.51% | +0.41% | +0.23% | +4.31% |
| 15 | 10 | base-p30992 | head-p30992 | 36330 | 36504 | +0.99% | -2.54% to +3.47% | +1.60% | +1.37% | +0.24% | -1.76% |
| 18 | 8 | base-p5552 | head-p5552 | 35804 | 35902 | +0.20% | -2.40% to +4.16% | +1.21% | +0.50% | +0.24% | +1.06% |
| 19 | 15 | base-p10720 | head-p10720 | 35931 | 36382 | +1.12% | -0.79% to +5.02% | +1.90% | +1.62% | +0.24% | +2.37% |
| 22 | 1 | base-p320 | head-p320 | 35130 | 36063 | +1.63% | +0.34% to +5.38% | +4.60% | -0.60% | +0.24% | +5.12% |
| 23 | 7 | base-p35808 | head-p35808 | 36433 | 36168 | -0.14% | -3.87% to +4.19% | -0.77% | +0.35% | +0.23% | +1.38% |
| 26 | 20 | base-p31408 | head-p31408 | 36761 | 40007 | +0.92% | -5.09% to +37.84% | +2.07% | +0.68% | +0.23% | +0.56% |
| 27 | 5 | base-p10304 | head-p10304 | 35964 | 36136 | -0.19% | -2.89% to +5.60% | -0.09% | -0.14% | +0.24% | -0.62% |
| 30 | 39 | base-p17376 | head-p17376 | 36508 | 35622 | -1.94% | -3.02% to +0.50% | -0.13% | -2.98% | +0.24% | +1.85% |
| 31 | 12 | base-p15536 | head-p15536 | 35508 | 35532 | -1.08% | -5.18% to +3.44% | -0.87% | -0.85% | +0.24% | +0.53% |
| 34 | 24 | base-p37296 | head-p37296 | 36922 | 36533 | -1.63% | -2.75% to +2.09% | +1.02% | -2.81% | +0.23% | +2.62% |
| 35 | 11 | base-p736 | head-p736 | 36395 | 36289 | -0.06% | -2.72% to +4.38% | -0.17% | +0.05% | +0.23% | +2.87% |
| 38 | 26 | base-p21776 | head-p21776 | 36442 | 36365 | -0.61% | -3.82% to +3.40% | -0.50% | -0.79% | +0.24% | +6.21% |
| 39 | 41 | base-p1856 | head-p1856 | 36010 | 36043 | -0.11% | -2.61% to +2.41% | +0.54% | -0.87% | +0.24% | +2.26% |
| 42 | 28 | base-p6320 | head-p6320 | 36449 | 35903 | -1.67% | -3.55% to +4.30% | -1.52% | -1.38% | +0.23% | -1.15% |
| 43 | 17 | base-p36160 | head-p36160 | 35922 | 36151 | +0.89% | -0.56% to +4.46% | +1.77% | +0.13% | +0.24% | +5.69% |
| 46 | 37 | base-p32832 | head-p32832 | 35930 | 36351 | +0.73% | -1.43% to +4.21% | +2.95% | +0.06% | +0.24% | +1.60% |
| 47 | 27 | base-p36576 | head-p36576 | 35949 | 35791 | +0.59% | -1.98% to +18.65% | +0.52% | +0.73% | +0.24% | +0.22% |
| 50 | 35 | base-p11488 | head-p11488 | 36364 | 36391 | -0.60% | -3.00% to +1.87% | +0.12% | -1.39% | +0.23% | +4.83% |
| 51 | 22 | base-p15888 | head-p15888 | 36223 | 36567 | +0.91% | -4.48% to +6.25% | -0.01% | +1.57% | +0.24% | -2.99% |
| 54 | 42 | base-p12560 | head-p12560 | 36314 | 36518 | +0.85% | -17.25% to +3.38% | +1.95% | +0.06% | +0.24% | +3.80% |
| 55 | 33 | base-p26944 | head-p26944 | 36575 | 36925 | +0.16% | -4.94% to +17.69% | +2.19% | -1.28% | +0.23% | +0.87% |
| 58 | 30 | base-p31760 | head-p31760 | 35773 | 36448 | +1.23% | +0.07% to +3.07% | +0.77% | +1.88% | +0.24% | +2.52% |
| 59 | 40 | base-p32176 | head-p32176 | 35851 | 35673 | -0.72% | -2.81% to +5.71% | -1.11% | -0.27% | +0.23% | +0.08% |
| 62 | 19 | base-p16608 | head-p16608 | 36168 | 36618 | +1.37% | -2.62% to +8.80% | +0.62% | +2.53% | +0.24% | +2.63% |
| 63 | 13 | base-p26176 | head-p26176 | 35545 | 36927 | +2.65% | -1.98% to +4.62% | +4.54% | +0.91% | +0.24% | +3.97% |
| 66 | 2 | base-p15120 | head-p15120 | 38258 | 36416 | -3.99% | -29.38% to +0.34% | -3.57% | -3.74% | +0.23% | -1.53% |
| 67 | 38 | base-p6672 | head-p6672 | 37578 | 37350 | -0.03% | -3.46% to +7.08% | +0.70% | -0.44% | +0.23% | +2.89% |
| 70 | 23 | base-p26592 | head-p26592 | 35975 | 35843 | -0.06% | -4.80% to +3.83% | +2.16% | -1.20% | +0.24% | +2.37% |
| 71 | 21 | base-p1088 | head-p1088 | 36308 | 36564 | +0.54% | -0.68% to +3.75% | +2.65% | -0.12% | +0.24% | +3.68% |
| 74 | 36 | base-p22192 | head-p22192 | 36086 | 36345 | -0.35% | -5.80% to +2.83% | -0.24% | -0.80% | +0.24% | +1.56% |
| 75 | 4 | base-p40624 | head-p40624 | 36306 | 36562 | +0.02% | -4.45% to +3.75% | -2.01% | +1.61% | +0.23% | +1.64% |
| 78 | 31 | base-p1504 | head-p1504 | 36960 | 36716 | -0.41% | -25.18% to +1.49% | +0.88% | -0.75% | +0.23% | +0.13% |
| 79 | 32 | base-p16304 | head-p16304 | 36396 | 35885 | +0.66% | -3.18% to +3.96% | +0.33% | +0.05% | +0.23% | +2.15% |
| 82 | 34 | base-p37648 | head-p37648 | 36818 | 35934 | -2.58% | -6.11% to +3.14% | -1.94% | -2.65% | +0.23% | -1.89% |
| 83 | 29 | base-p16960 | head-p16960 | 35424 | 36561 | +4.31% | -0.25% to +7.51% | +5.44% | +3.04% | +0.24% | +5.32% |

## Code aligned beyond 16 bytes

`base`: 4184 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 43, 16: 3873), 0 aligned beyond 16 bytes.

`head`: 4376 input sections in `.text` (by alignment: 1: 167, 4: 101, 8: 47, 16: 4061), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

