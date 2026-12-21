# trend-2026-12-20: `plain` across placements, the gated run

Run sealed-v2-5cef6045-5557-4e7c-894a-6e1f25b00b46, plan sha256 a9d6d26fc3db1f6b6b616562c0a3a29b579546851acd10cacc2cf5a3505d620d, inputs sha256 dd26a5390d8fd9d1cb4d7ce0f66df487112fc3753d213708603607667c71b4f3 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 6ab6a7d6991ebe4fbd5c0a182f8e6ad019184cbe, head 7ac04ffbc3d53ccda1479daab908396d757c1ee6; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 49 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122001. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 31st smallest of the 49 placement medians and the lower bound the 19th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /private to the probe's configuration plain, no request header of its own: the record page for one visitor, about 6 KB, not kept. In the trend because it is the whole of a page's request: the connection, the routing, the stages, the handler, the page rendered and its headers written, so a cost added to any of them on this request's path shows here. Not read by it: a cost on a path this request does not take (a request body, a compressed answer, a stream, a patch, a session), which the two workloads together do not show either.

K = 49 is the smallest at which the sizing check passes from run sealed-v2-b9bf059e-67d6-4a58-94d4-ce3720179332: normal 2620 failing draws of 200000, smoothed 9554 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-plain, as recorded | 49 of 49 | -0.04% | +0.58% | -0.39% | |
| aa-plain, labels swapped | | +0.04% | +0.40% | -0.58% | A/A: **resolved** |
| change-plain | 49 of 49 | -3.64% | -2.82% | -4.35% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -4.31% to +4.55% (standard deviation 1.69%); the change's: -6.68% to -0.82%.

- The margin, `plain`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 45 of 49 (resolution: 45; margin: 45) if the remaining placements are valid. All 49 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 31st value `< 0.01` | 45 | yes | yes |
| A/A labels swapped: resolution | 31st value `< 0.01` | 39 | yes | no |
| Change: margin | 31st value `< 0.01` | 31 | yes | no |

## aa-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.04% | +0.58% | -0.39% | -4.31% to +4.55% | +0.04% | +0.40% | -0.58% |
| cycles, user | +0.09% | +0.59% | -0.75% | -6.04% to +7.04% | -0.09% | +0.76% | -0.58% |
| cycles, kernel | +0.28% | +0.52% | -0.25% | -3.13% to +2.59% | -0.28% | +0.26% | -0.51% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.01% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.02% | +0.37% | -1.03% | -5.56% to +5.36% | +0.05% | +1.05% | -0.37% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 31 | base-p1504 | base-p20528 | 45630 | 46231 | +1.63% | -2.92% to +4.37% | +1.33% | +1.81% | -0.00% | +0.17% |
| 4 | 45 | base-p11840 | base-p12848 | 45861 | 46051 | -0.39% | -2.26% to +4.13% | +0.36% | -0.75% | +0.00% | -4.00% |
| 5 | 22 | base-p15888 | base-p11408 | 46318 | 46004 | -0.88% | -2.24% to +1.28% | -1.19% | +0.04% | -0.00% | +0.38% |
| 8 | 27 | base-p36576 | base-p31712 | 45675 | 45072 | -0.42% | -2.00% to +2.21% | -0.92% | +0.20% | -0.00% | -0.20% |
| 9 | 35 | base-p11488 | base-p14400 | 44624 | 45416 | +1.71% | -5.43% to +5.78% | +2.09% | +1.72% | +0.00% | +1.82% |
| 12 | 49 | base-p17728 | base-p5696 | 45254 | 45127 | -0.04% | -2.90% to +3.18% | -0.94% | +0.45% | -0.00% | +1.11% |
| 13 | 18 | base-p5904 | base-p17280 | 46839 | 44984 | -4.31% | -5.74% to -1.92% | -6.04% | -3.13% | -0.00% | -2.81% |
| 16 | 15 | base-p10720 | base-p12528 | 45659 | 46246 | +1.80% | +0.98% to +4.71% | +3.12% | +0.83% | +0.00% | +1.45% |
| 17 | 4 | base-p40624 | base-p27648 | 45942 | 45353 | -1.28% | -3.80% to +1.54% | -1.35% | -1.03% | -0.00% | +0.82% |
| 20 | 28 | base-p6320 | base-p16928 | 45543 | 45231 | -0.04% | -2.32% to +1.42% | -1.50% | +0.28% | -0.00% | -0.69% |
| 21 | 32 | base-p16304 | base-p12080 | 46806 | 46896 | +0.82% | -2.27% to +3.67% | +1.43% | +0.86% | +0.00% | -0.74% |
| 24 | 46 | base-p22544 | base-p3376 | 46139 | 45979 | -0.79% | -2.05% to +2.77% | -0.88% | -0.50% | -0.00% | +1.86% |
| 25 | 17 | base-p36160 | base-p32064 | 45454 | 45365 | -0.11% | -2.18% to +2.05% | +0.09% | +0.28% | +0.00% | +0.33% |
| 28 | 23 | base-p26592 | base-p37584 | 45532 | 46107 | +1.20% | -0.88% to +5.26% | +1.61% | +0.48% | +0.00% | +3.94% |
| 29 | 20 | base-p31408 | base-p32768 | 46265 | 44826 | -3.18% | -5.55% to -0.93% | -4.24% | -2.32% | -0.00% | -3.25% |
| 32 | 9 | base-p20288 | base-p7008 | 45162 | 46062 | +1.27% | -0.18% to +4.10% | +2.63% | +0.35% | +0.00% | +5.33% |
| 33 | 40 | base-p32176 | base-p35664 | 45978 | 46338 | +0.15% | -1.06% to +4.04% | +0.84% | -0.47% | +0.00% | +0.37% |
| 36 | 24 | base-p37296 | base-p26896 | 45692 | 45768 | -0.46% | -3.24% to +1.79% | +0.11% | -1.29% | -0.00% | +0.16% |
| 37 | 7 | base-p35808 | base-p32464 | 45489 | 46388 | +1.95% | -1.09% to +2.61% | +3.03% | +0.62% | +0.00% | -1.95% |
| 40 | 21 | base-p1088 | base-p22096 | 45358 | 46000 | +1.23% | -0.58% to +4.87% | +1.40% | +0.76% | +0.00% | -2.30% |
| 41 | 39 | base-p17376 | base-p7248 | 45768 | 46300 | +1.10% | -2.58% to +4.94% | +1.45% | +0.82% | +0.01% | +3.76% |
| 44 | 47 | base-p33248 | base-p31856 | 44931 | 46333 | +3.34% | +2.19% to +5.08% | +4.17% | +2.49% | -0.00% | +5.36% |
| 45 | 10 | base-p30992 | base-p33184 | 46433 | 45638 | -1.18% | -2.68% to +0.77% | -2.49% | -0.48% | -0.00% | -2.80% |
| 48 | 43 | base-p27360 | base-p37920 | 45703 | 45919 | +0.58% | -1.79% to +8.41% | +0.59% | +0.81% | +0.00% | +0.16% |
| 49 | 33 | base-p26944 | base-p39424 | 45641 | 45151 | -2.05% | -5.31% to +2.29% | -1.93% | -2.11% | -0.00% | +3.46% |
| 52 | 25 | base-p11072 | base-p16224 | 45477 | 47092 | +4.55% | -1.73% to +18.24% | +7.04% | +2.59% | +0.00% | -0.02% |
| 53 | 6 | base-p21008 | base-p2192 | 46637 | 46307 | -0.95% | -2.08% to +0.92% | -0.46% | -0.66% | +0.00% | -2.04% |
| 56 | 13 | base-p26176 | base-p38000 | 45158 | 44927 | -0.09% | -2.09% to +5.16% | +0.55% | -0.63% | +0.00% | +0.96% |
| 57 | 14 | base-p36880 | base-p27312 | 47165 | 46329 | -2.16% | -3.40% to +0.62% | -3.29% | -1.40% | -0.00% | -2.02% |
| 60 | 36 | base-p22192 | base-p832 | 45396 | 45285 | +0.01% | -2.63% to +2.52% | -0.39% | +0.52% | -0.00% | -1.30% |
| 61 | 42 | base-p12560 | base-p9504 | 46785 | 46020 | -1.66% | -4.92% to +1.12% | -3.50% | -0.25% | -0.00% | -1.47% |
| 64 | 8 | base-p5552 | base-p17680 | 45839 | 46168 | +1.20% | -2.92% to +2.92% | +1.85% | +0.61% | +0.00% | +2.51% |
| 65 | 34 | base-p37648 | base-p27008 | 46062 | 45694 | -0.78% | -3.27% to +0.62% | -2.70% | +0.74% | -0.00% | -1.56% |
| 68 | 44 | base-p38064 | base-p25440 | 45902 | 44909 | -2.19% | -4.14% to +1.56% | -2.89% | -1.82% | -0.00% | -0.82% |
| 69 | 41 | base-p1856 | base-p23072 | 44655 | 45297 | +1.42% | -2.60% to +3.99% | +2.07% | +0.56% | +0.00% | +5.27% |
| 72 | 19 | base-p16608 | base-p6592 | 45540 | 45078 | -0.58% | -5.47% to +0.57% | -1.15% | -0.40% | +0.00% | -1.64% |
| 73 | 29 | base-p16960 | base-p6256 | 45268 | 45690 | +0.98% | -4.11% to +2.17% | +2.01% | +0.05% | -0.00% | -2.06% |
| 76 | 30 | base-p31760 | base-p36528 | 45871 | 45626 | +0.06% | -2.57% to +2.39% | -0.75% | +0.64% | -0.00% | -2.33% |
| 77 | 48 | base-p7088 | base-p19312 | 45786 | 46105 | +1.13% | -1.10% to +3.29% | +0.29% | +1.26% | +0.00% | +0.73% |
| 80 | 1 | base-p320 | base-p22848 | 45476 | 45675 | +0.45% | -1.08% to +4.67% | -0.41% | +0.84% | -0.00% | -1.03% |
| 81 | 3 | base-p25824 | base-p38336 | 45515 | 45323 | -0.76% | -2.83% to +1.30% | -1.28% | -0.63% | -0.00% | -2.48% |
| 84 | 37 | base-p32832 | base-p29200 | 45795 | 45972 | +1.62% | -2.22% to +4.15% | +1.94% | +0.53% | +0.00% | +3.90% |
| 85 | 38 | base-p6672 | base-p16656 | 46444 | 46574 | +0.34% | -2.61% to +1.98% | +0.40% | +0.22% | -0.00% | -5.56% |
| 88 | 2 | base-p15120 | base-p12160 | 46244 | 44757 | -3.51% | -4.79% to -1.34% | -5.01% | -2.15% | -0.00% | -0.85% |
| 89 | 12 | base-p15536 | base-p11808 | 46489 | 46252 | -0.18% | -1.90% to +1.93% | -0.49% | +0.21% | +0.00% | +0.85% |
| 92 | 5 | base-p10304 | base-p12880 | 45483 | 46045 | +1.03% | -0.94% to +2.77% | +1.71% | +0.48% | -0.00% | -1.17% |
| 93 | 26 | base-p21776 | base-p1440 | 46706 | 44924 | -3.06% | -5.65% to -0.04% | -4.55% | -1.92% | -0.00% | -1.79% |
| 96 | 16 | base-p21424 | base-p1840 | 45954 | 45741 | -0.25% | -3.11% to +1.74% | -0.64% | -0.41% | -0.00% | +0.20% |
| 97 | 11 | base-p736 | base-p22496 | 44957 | 45648 | +1.31% | -0.13% to +3.12% | +1.26% | +1.01% | +0.00% | +2.61% |

## change-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -3.64% | -2.82% | -4.35% | -6.68% to -0.82% | +3.78% | +4.55% | +2.90% |
| cycles, user | -5.39% | -4.34% | -7.13% | -9.60% to -0.55% | +5.71% | +7.67% | +4.54% |
| cycles, kernel | -2.21% | -1.63% | -2.39% | -3.70% to +0.20% | +2.26% | +2.46% | +1.66% |
| instructions, user | -5.77% | -5.77% | -5.77% | -5.78% to -5.77% | +6.13% | +6.13% | +6.12% |
| L1 instruction-cache misses, user | -4.65% | -3.85% | -5.28% | -8.51% to +3.04% | +4.88% | +5.57% | +4.00% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 31 | base-p1504 | head-p1504 | 45295 | 43831 | -2.69% | -7.44% to -1.64% | -4.34% | -1.73% | -5.77% | -4.44% |
| 3 | 45 | base-p11840 | head-p11840 | 45320 | 44034 | -2.62% | -3.58% to -0.11% | -3.02% | -1.69% | -5.77% | -6.08% |
| 6 | 22 | base-p15888 | head-p15888 | 46368 | 44048 | -4.76% | -6.49% to -2.61% | -8.26% | -2.35% | -5.77% | -5.28% |
| 7 | 27 | base-p36576 | head-p36576 | 45529 | 44556 | -3.20% | -3.81% to +0.06% | -4.68% | -1.36% | -5.77% | -5.43% |
| 10 | 35 | base-p11488 | head-p11488 | 44838 | 44434 | -1.40% | -2.92% to +0.78% | -1.98% | -0.58% | -5.77% | -6.04% |
| 11 | 49 | base-p17728 | head-p17728 | 45407 | 44500 | -3.41% | -4.02% to -0.07% | -3.57% | -2.74% | -5.77% | -4.52% |
| 14 | 18 | base-p5904 | head-p5904 | 46275 | 43199 | -6.39% | -8.70% to -3.72% | -9.52% | -3.10% | -5.77% | -5.55% |
| 15 | 15 | base-p10720 | head-p10720 | 45562 | 44052 | -2.72% | -5.50% to -1.73% | -4.11% | -1.50% | -5.77% | -8.51% |
| 18 | 4 | base-p40624 | head-p40624 | 46304 | 43503 | -5.69% | -8.05% to -1.74% | -8.42% | -3.29% | -5.77% | -3.85% |
| 19 | 28 | base-p6320 | head-p6320 | 46111 | 44863 | -2.20% | -6.24% to -1.49% | -4.76% | -0.70% | -5.77% | -3.73% |
| 22 | 32 | base-p16304 | head-p16304 | 46515 | 43884 | -5.62% | -7.41% to -4.71% | -8.14% | -3.27% | -5.77% | -3.65% |
| 23 | 46 | base-p22544 | head-p22544 | 46376 | 43867 | -5.57% | -8.20% to -2.57% | -9.57% | -2.43% | -5.77% | -5.53% |
| 26 | 17 | base-p36160 | head-p36160 | 45678 | 44925 | -1.15% | -5.43% to +2.34% | -1.25% | -1.07% | -5.77% | -6.07% |
| 27 | 23 | base-p26592 | head-p26592 | 45598 | 43717 | -3.65% | -6.10% to -2.46% | -5.67% | -2.33% | -5.77% | -3.04% |
| 30 | 20 | base-p31408 | head-p31408 | 46398 | 44583 | -3.96% | -5.97% to -2.49% | -6.93% | -1.51% | -5.77% | -6.24% |
| 31 | 9 | base-p20288 | head-p20288 | 45276 | 44777 | -0.82% | -2.64% to +1.99% | -1.09% | +0.20% | -5.77% | -1.85% |
| 34 | 40 | base-p32176 | head-p32176 | 47052 | 44280 | -5.96% | -7.49% to -2.53% | -8.76% | -2.73% | -5.77% | -7.05% |
| 35 | 24 | base-p37296 | head-p37296 | 46182 | 44397 | -3.93% | -6.57% to -1.09% | -5.84% | -2.39% | -5.77% | -3.74% |
| 38 | 7 | base-p35808 | head-p35808 | 45695 | 44500 | -2.02% | -4.26% to -0.83% | -4.36% | -0.62% | -5.77% | -4.65% |
| 39 | 21 | base-p1088 | head-p1088 | 45506 | 44179 | -3.26% | -8.58% to +5.40% | -5.39% | -1.53% | -5.77% | -2.23% |
| 42 | 39 | base-p17376 | head-p17376 | 45814 | 44348 | -2.89% | -5.81% to -0.45% | -4.69% | -1.44% | -5.77% | -3.86% |
| 43 | 47 | base-p33248 | head-p33248 | 45075 | 44270 | -2.05% | -5.68% to +0.34% | -3.66% | -1.08% | -5.77% | -4.64% |
| 46 | 10 | base-p30992 | head-p30992 | 45705 | 43564 | -3.92% | -6.11% to -2.03% | -6.91% | -1.91% | -5.77% | -5.58% |
| 47 | 43 | base-p27360 | head-p27360 | 46044 | 44837 | -2.60% | -6.37% to +1.75% | -4.01% | -1.13% | -5.77% | -3.25% |
| 50 | 33 | base-p26944 | head-p26944 | 45764 | 44549 | -2.82% | -4.17% to -1.97% | -3.22% | -2.79% | -5.77% | -3.79% |
| 51 | 25 | base-p11072 | head-p11072 | 45801 | 44652 | -2.69% | -4.99% to +0.59% | -3.82% | -2.25% | -5.77% | -6.12% |
| 54 | 6 | base-p21008 | head-p21008 | 46681 | 43606 | -6.68% | -11.15% to -3.68% | -9.18% | -3.56% | -5.77% | -7.82% |
| 55 | 13 | base-p26176 | head-p26176 | 44982 | 44152 | -1.28% | -4.95% to -0.28% | -2.17% | -1.13% | -5.77% | -2.04% |
| 58 | 14 | base-p36880 | head-p36880 | 46335 | 43654 | -5.93% | -8.30% to -4.26% | -9.38% | -2.98% | -5.77% | -5.73% |
| 59 | 36 | base-p22192 | head-p22192 | 45107 | 43636 | -4.35% | -28.50% to -1.48% | -7.57% | -1.61% | -5.77% | -4.75% |
| 62 | 42 | base-p12560 | head-p12560 | 46239 | 43704 | -5.11% | -8.31% to -3.68% | -8.36% | -2.84% | -5.77% | -7.83% |
| 63 | 8 | base-p5552 | head-p5552 | 46184 | 43772 | -4.90% | -6.95% to -2.96% | -7.13% | -3.08% | -5.77% | -3.36% |
| 66 | 34 | base-p37648 | head-p37648 | 46082 | 43487 | -5.74% | -9.13% to -2.39% | -8.94% | -2.91% | -5.77% | -4.01% |
| 67 | 44 | base-p38064 | head-p38064 | 45867 | 43680 | -5.01% | -6.43% to -2.95% | -7.89% | -3.18% | -5.77% | -0.61% |
| 70 | 41 | base-p1856 | head-p1856 | 44591 | 44503 | -0.85% | -3.88% to +5.22% | -0.55% | -1.27% | -5.77% | +3.04% |
| 71 | 19 | base-p16608 | head-p16608 | 45875 | 44679 | -2.57% | -6.15% to +0.96% | -3.73% | -1.69% | -5.77% | -2.56% |
| 74 | 29 | base-p16960 | head-p16960 | 44825 | 44352 | -1.42% | -3.96% to +0.87% | -1.96% | -0.99% | -5.77% | -3.63% |
| 75 | 30 | base-p31760 | head-p31760 | 46149 | 43898 | -5.26% | -7.00% to -4.13% | -9.08% | -2.42% | -5.77% | -6.42% |
| 78 | 48 | base-p7088 | head-p7088 | 45970 | 43755 | -4.93% | -6.31% to -1.36% | -7.94% | -2.26% | -5.77% | -4.99% |
| 79 | 1 | base-p320 | head-p320 | 45596 | 44175 | -3.21% | -5.92% to -0.56% | -3.77% | -2.57% | -5.77% | -5.21% |
| 82 | 3 | base-p25824 | head-p25824 | 45648 | 44090 | -3.64% | -6.43% to -1.10% | -4.97% | -2.21% | -5.77% | -2.98% |
| 83 | 37 | base-p32832 | head-p32832 | 45235 | 44656 | -1.42% | -3.54% to +1.59% | -1.68% | -1.12% | -5.77% | -2.35% |
| 86 | 38 | base-p6672 | head-p6672 | 46348 | 44166 | -5.17% | -7.69% to -2.42% | -8.91% | -2.29% | -5.77% | -5.93% |
| 87 | 2 | base-p15120 | head-p15120 | 46242 | 43781 | -5.99% | -15.71% to -4.19% | -9.60% | -2.84% | -5.77% | -6.10% |
| 90 | 12 | base-p15536 | head-p15536 | 45832 | 44035 | -4.11% | -7.57% to -2.21% | -7.06% | -1.64% | -5.77% | -4.85% |
| 91 | 5 | base-p10304 | head-p10304 | 45549 | 44469 | -2.38% | -5.22% to +3.18% | -3.65% | -1.34% | -5.77% | -3.07% |
| 94 | 26 | base-p21776 | head-p21776 | 47041 | 43909 | -5.79% | -7.92% to -2.77% | -9.04% | -3.12% | -5.78% | -5.04% |
| 95 | 16 | base-p21424 | head-p21424 | 46124 | 43279 | -6.05% | -8.95% to -3.64% | -8.86% | -3.70% | -5.77% | -7.04% |
| 98 | 11 | base-p736 | head-p736 | 45267 | 44037 | -2.67% | -5.63% to -1.21% | -3.44% | -1.63% | -5.77% | -2.81% |

## Code aligned beyond 16 bytes

`base`: 3886 input sections in `.text` (by alignment: 1: 166, 4: 78, 8: 33, 16: 3609), 0 aligned beyond 16 bytes.

`head`: 4100 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3796), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

