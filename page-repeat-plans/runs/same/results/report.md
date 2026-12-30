# page-repeat-same: `same` across placements, the gated run

Run sealed-v2-85c29980-86ce-4e44-bbed-1e28398d87c3, plan sha256 b98e1b45ad81da73028cc42dfc4208eaaecb159111637d9b85750eda9fcda93d, inputs sha256 a19a49b82029d42fd44ad7b4c27c6f962d7fac880179014a03348b22cd94050f (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base fed3278badde2d937edcc40121db2b298ed7909e, head 26bd4f91ebcf23887c4bba68662fea9559fa7737; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123001. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 76d276f011542cd397ff5a237e71703a56298a6c59aea6a4e9a0e35376f0a6a8, and link-orders.txt).

The workload as the plan declares it: GET /same with a browser's headers: one HTML document of about 11 KB, the same for every request, which Corten tags and compresses with zstd. The head holds its compressed form from the second request on and sends it again (kinds 3 and 7). The margin, and a reduction of at least 10%, are read. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no Brotli.

Replay checked the original two-start GET mask proof.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-same, as recorded | 53 of 53 | -0.25% | +0.43% | -1.10% | |
| aa-same, labels swapped | | +0.26% | +1.11% | -0.43% | A/A: **resolved** |
| change-same | 53 of 53 | -39.93% | -39.57% | -40.23% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.73% to +3.76% (standard deviation 1.81%); the change's: -42.73% to -35.47%.

- The margin, `same`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -4.2e-2, p 0.858; Spearman's correlation with run order rho -2.1e-2, p 0.881; zero inside -1.10% to +0.43%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.81%; Shapiro-Wilk p 0.832, Anderson-Darling p 0.526; models kept: normal and smoothed
- +2% of total cycles is +2.66% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win, a smallest worthwhile reduction of 10.00%: the change's bound -39.57% against -10.00%, the A/A's lower bound -1.10% as recorded and -0.43% with the labels swapped: **reduction established**.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 38 of 53 (resolution: 38; margin: 38; reduction: 38) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 36 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 38 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 33 | yes | no |
| A/A as recorded: reduction | 21st value `> -0.1` | 33 | yes | no |
| A/A labels swapped: reduction | 21st value `> -0.1` | 33 | yes | no |
| Change: reduction | 33rd value `<= -0.1` | 33 | yes | no |

## aa-same: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.25% | +0.43% | -1.10% | -4.73% to +3.76% | +0.26% | +1.11% | -0.43% |
| cycles, user | -0.15% | +0.39% | -1.59% | -5.93% to +5.26% | +0.15% | +1.62% | -0.39% |
| cycles, kernel | +0.25% | +0.45% | -0.21% | -2.86% to +1.69% | -0.25% | +0.21% | -0.45% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.03% to +0.03% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.62% | +1.02% | -0.05% | -4.23% to +6.36% | -0.60% | +0.06% | -1.00% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 4 | base-p40624 | base-p27648 | 117278 | 119768 | +1.65% | +1.55% to +3.19% | +2.94% | -1.87% | -0.00% | -2.41% |
| 4 | 11 | base-p736 | base-p22496 | 120011 | 120115 | +0.09% | -0.92% to +5.69% | -0.07% | +0.85% | +0.02% | +3.30% |
| 5 | 20 | base-p31408 | base-p32768 | 122786 | 120439 | -2.18% | -2.43% to -1.01% | -2.79% | +0.67% | -0.01% | -2.19% |
| 8 | 44 | base-p38064 | base-p25440 | 118317 | 119269 | +1.18% | -0.33% to +1.40% | +1.01% | +1.51% | -0.01% | +4.50% |
| 9 | 48 | base-p7088 | base-p19312 | 120743 | 119868 | -0.66% | -1.06% to +0.52% | -0.86% | +0.01% | +0.01% | +2.52% |
| 12 | 34 | base-p37648 | base-p27008 | 120526 | 118895 | -1.31% | -2.76% to -0.37% | -1.59% | -1.04% | -0.01% | -0.24% |
| 13 | 30 | base-p31760 | base-p36528 | 121479 | 120531 | -1.13% | -2.55% to +2.23% | -1.63% | +0.39% | +0.02% | -3.24% |
| 16 | 46 | base-p22544 | base-p3376 | 119496 | 121418 | +1.58% | -0.28% to +3.76% | +2.77% | -1.01% | -0.02% | +2.15% |
| 17 | 23 | base-p26592 | base-p37584 | 120740 | 118245 | -2.87% | -3.23% to -0.82% | -3.65% | +0.36% | +0.00% | +1.63% |
| 20 | 28 | base-p6320 | base-p16928 | 118938 | 117142 | -0.93% | -1.89% to -0.36% | -0.88% | -0.66% | +0.01% | -2.42% |
| 21 | 13 | base-p26176 | base-p38000 | 118324 | 120811 | +1.88% | +0.40% to +3.53% | +2.41% | +0.32% | +0.01% | +1.18% |
| 24 | 16 | base-p21424 | base-p1840 | 118242 | 121831 | +2.82% | +1.78% to +4.11% | +3.58% | +0.51% | -0.01% | +0.37% |
| 25 | 15 | base-p10720 | base-p12528 | 120187 | 118185 | -1.58% | -2.04% to -1.29% | -2.12% | +0.54% | -0.02% | +2.96% |
| 28 | 10 | base-p30992 | base-p33184 | 118154 | 119809 | +1.13% | +0.13% to +2.61% | +1.77% | +0.64% | -0.02% | -1.57% |
| 29 | 14 | base-p36880 | base-p27312 | 117704 | 118243 | +0.55% | +0.20% to +2.55% | +0.94% | -0.25% | -0.01% | -3.44% |
| 32 | 8 | base-p5552 | base-p17680 | 120520 | 118813 | -1.35% | -1.67% to -0.13% | -1.59% | -0.76% | -0.01% | +0.77% |
| 33 | 24 | base-p37296 | base-p26896 | 121834 | 119576 | -1.50% | -3.87% to +1.21% | -2.07% | +0.25% | +0.01% | +1.48% |
| 36 | 32 | base-p16304 | base-p12080 | 118730 | 119174 | +0.43% | -1.08% to +0.97% | +0.19% | +0.14% | +0.01% | +2.61% |
| 37 | 36 | base-p22192 | base-p832 | 120427 | 118637 | -1.94% | -2.29% to -0.35% | -2.21% | -0.98% | +0.02% | +3.86% |
| 40 | 52 | base-p12976 | base-p16256 | 122331 | 118325 | -3.11% | -4.89% to -2.21% | -4.69% | +1.35% | -0.03% | -0.05% |
| 41 | 7 | base-p35808 | base-p32464 | 123280 | 118501 | -3.64% | -6.19% to -1.49% | -4.59% | -0.65% | -0.01% | -2.27% |
| 44 | 1 | base-p320 | base-p22848 | 116954 | 120831 | +2.55% | +2.07% to +4.35% | +4.08% | +0.43% | +0.01% | -3.07% |
| 45 | 12 | base-p15536 | base-p11808 | 119636 | 118895 | -1.00% | -1.27% to +2.37% | -1.70% | +1.32% | -0.00% | +1.02% |
| 48 | 6 | base-p21008 | base-p2192 | 120004 | 121180 | +1.08% | -2.09% to +3.02% | +1.59% | -0.06% | -0.02% | +1.70% |
| 49 | 9 | base-p20288 | base-p7008 | 118275 | 118885 | +0.63% | -1.46% to +1.12% | +0.39% | +0.86% | -0.00% | +3.43% |
| 52 | 22 | base-p15888 | base-p11408 | 123196 | 119749 | -3.44% | -4.64% to -1.46% | -4.03% | -1.60% | +0.01% | +1.19% |
| 53 | 35 | base-p11488 | base-p14400 | 121217 | 120712 | -1.25% | -1.99% to +0.37% | -1.88% | +0.86% | -0.01% | +2.89% |
| 56 | 21 | base-p1088 | base-p22096 | 119886 | 121351 | +1.36% | -0.53% to +2.46% | +1.43% | +0.56% | -0.01% | +1.99% |
| 57 | 38 | base-p6672 | base-p16656 | 119324 | 120059 | +1.16% | -1.17% to +2.23% | +1.32% | +0.67% | +0.02% | +1.86% |
| 60 | 26 | base-p21776 | base-p1440 | 119911 | 117448 | -1.48% | -2.47% to +0.65% | -1.74% | -0.70% | +0.00% | +0.10% |
| 61 | 45 | base-p11840 | base-p12848 | 119890 | 121774 | +0.88% | -0.05% to +1.87% | +1.42% | -0.16% | +0.01% | -2.73% |
| 64 | 50 | base-p32528 | base-p34240 | 117927 | 119573 | +1.19% | -0.82% to +2.01% | +1.20% | +1.10% | +0.00% | +0.60% |
| 65 | 42 | base-p12560 | base-p9504 | 121655 | 120202 | -1.10% | -1.36% to -0.83% | -1.64% | +0.73% | -0.00% | +0.53% |
| 68 | 53 | base-p27712 | base-p40592 | 117041 | 120840 | +3.76% | +2.31% to +4.27% | +5.26% | -0.88% | -0.00% | +0.74% |
| 69 | 19 | base-p16608 | base-p6592 | 120776 | 118617 | -1.50% | -2.74% to -0.53% | -2.13% | +0.46% | -0.00% | -4.23% |
| 72 | 33 | base-p26944 | base-p39424 | 118754 | 119300 | +0.68% | -0.52% to +1.55% | +0.40% | +1.13% | -0.00% | -4.13% |
| 73 | 31 | base-p1504 | base-p20528 | 120881 | 119795 | -1.13% | -1.97% to +0.18% | -1.38% | -0.63% | -0.01% | +0.15% |
| 76 | 40 | base-p32176 | base-p35664 | 120673 | 118594 | -1.72% | -6.73% to -0.86% | -1.97% | -2.48% | -0.00% | -3.86% |
| 77 | 3 | base-p25824 | base-p38336 | 122160 | 116925 | -3.81% | -7.58% to -2.38% | -4.12% | -2.86% | +0.00% | -1.48% |
| 80 | 51 | base-p2272 | base-p21632 | 117808 | 118693 | +0.50% | -1.25% to +3.69% | +1.09% | -1.23% | +0.00% | +1.82% |
| 81 | 18 | base-p5904 | base-p17280 | 119308 | 118280 | -0.99% | -2.27% to +3.26% | -0.86% | -1.40% | +0.03% | +0.99% |
| 84 | 25 | base-p11072 | base-p16224 | 118249 | 118877 | +0.02% | -0.60% to +1.59% | +0.40% | -0.21% | +0.00% | +0.78% |
| 85 | 17 | base-p36160 | base-p32064 | 117700 | 117680 | +0.13% | -0.26% to +0.37% | +0.02% | +0.35% | -0.03% | +0.62% |
| 88 | 2 | base-p15120 | base-p12160 | 119665 | 119281 | -0.07% | -3.34% to +1.96% | -0.01% | -0.76% | +0.01% | +1.18% |
| 89 | 49 | base-p17728 | base-p5696 | 121461 | 121361 | -0.25% | -0.29% to +0.55% | -0.15% | -0.15% | +0.02% | -1.86% |
| 92 | 29 | base-p16960 | base-p6256 | 117852 | 119434 | +1.35% | +0.27% to +6.21% | +1.71% | +0.49% | +0.01% | -2.07% |
| 93 | 27 | base-p36576 | base-p31712 | 119797 | 117487 | -2.17% | -4.89% to -0.19% | -2.66% | -0.42% | -0.01% | -1.29% |
| 96 | 47 | base-p33248 | base-p31856 | 121041 | 115516 | -4.73% | -5.19% to -1.62% | -5.93% | -0.39% | +0.00% | +3.74% |
| 97 | 5 | base-p10304 | base-p12880 | 120234 | 120099 | -0.75% | -1.32% to +1.21% | -1.07% | +0.53% | +0.03% | +0.99% |
| 100 | 39 | base-p17376 | base-p7248 | 120853 | 121267 | +0.29% | -0.34% to +0.78% | +0.17% | +0.45% | +0.02% | -2.51% |
| 101 | 41 | base-p1856 | base-p23072 | 119029 | 117802 | -1.10% | -1.30% to -0.01% | -2.06% | +1.69% | +0.01% | -0.47% |
| 104 | 43 | base-p27360 | base-p37920 | 118630 | 121051 | +2.51% | -3.55% to +5.42% | +2.79% | +1.69% | -0.00% | +6.36% |
| 105 | 37 | base-p32832 | base-p29200 | 118883 | 119486 | +0.66% | +0.30% to +15.07% | +1.08% | -0.61% | -0.00% | -3.79% |

## change-same: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -39.93% | -39.57% | -40.23% | -42.73% to -35.47% | +66.48% | +67.32% | +65.49% |
| cycles, user | -51.11% | -50.78% | -51.53% | -54.42% to -46.58% | +104.53% | +106.34% | +103.21% |
| cycles, kernel | -5.71% | -5.43% | -5.86% | -8.64% to -2.77% | +6.06% | +6.23% | +5.74% |
| instructions, user | -52.66% | -52.66% | -52.66% | -52.70% to -52.64% | +111.23% | +111.23% | +111.22% |
| L1 instruction-cache misses, user | -34.34% | -33.84% | -34.87% | -38.21% to -27.67% | +52.33% | +53.68% | +51.23% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 4 | base-p40624 | head-p40624 | 117920 | 70108 | -40.54% | -41.32% to -39.59% | -52.24% | -6.09% | -52.69% | -37.03% |
| 3 | 11 | base-p736 | head-p736 | 120413 | 72007 | -40.33% | -41.16% to -39.42% | -51.06% | -7.64% | -52.67% | -34.24% |
| 6 | 20 | base-p31408 | head-p31408 | 122736 | 72964 | -40.42% | -41.95% to -39.85% | -51.84% | -5.51% | -52.66% | -35.13% |
| 7 | 44 | base-p38064 | head-p38064 | 119186 | 70969 | -40.46% | -40.68% to -39.98% | -51.79% | -5.71% | -52.66% | -35.33% |
| 10 | 48 | base-p7088 | head-p7088 | 121395 | 72377 | -40.45% | -40.61% to -40.22% | -51.40% | -7.33% | -52.65% | -35.80% |
| 11 | 34 | base-p37648 | head-p37648 | 120588 | 69285 | -42.69% | -42.81% to -41.78% | -54.33% | -5.86% | -52.66% | -35.96% |
| 14 | 30 | base-p31760 | head-p31760 | 127753 | 73711 | -42.30% | -44.96% to -37.97% | -53.15% | -7.61% | -52.66% | -35.96% |
| 15 | 46 | base-p22544 | head-p22544 | 119490 | 73062 | -38.50% | -39.36% to -37.82% | -49.50% | -5.85% | -52.65% | -33.69% |
| 18 | 23 | base-p26592 | head-p26592 | 122456 | 74792 | -38.92% | -40.76% to -36.70% | -49.64% | -6.00% | -52.68% | -29.83% |
| 19 | 28 | base-p6320 | head-p6320 | 120187 | 72619 | -39.51% | -40.54% to -37.79% | -50.73% | -5.21% | -52.65% | -36.29% |
| 22 | 13 | base-p26176 | head-p26176 | 118127 | 70017 | -40.78% | -41.60% to -40.56% | -52.88% | -5.30% | -52.65% | -32.94% |
| 23 | 16 | base-p21424 | head-p21424 | 120350 | 71813 | -40.28% | -41.04% to -39.49% | -51.11% | -8.64% | -52.66% | -36.86% |
| 26 | 15 | base-p10720 | head-p10720 | 118892 | 69233 | -41.77% | -42.44% to -41.14% | -53.72% | -5.43% | -52.69% | -34.58% |
| 27 | 10 | base-p30992 | head-p30992 | 117622 | 73463 | -37.68% | -37.90% to -37.33% | -48.59% | -5.00% | -52.65% | -32.07% |
| 30 | 14 | base-p36880 | head-p36880 | 118229 | 70912 | -40.15% | -41.67% to -39.94% | -51.90% | -4.71% | -52.65% | -37.32% |
| 31 | 8 | base-p5552 | head-p5552 | 121361 | 70676 | -41.88% | -42.20% to -41.18% | -53.50% | -6.90% | -52.64% | -34.87% |
| 34 | 24 | base-p37296 | head-p37296 | 120212 | 72103 | -39.87% | -46.26% to -39.53% | -51.11% | -6.27% | -52.64% | -31.40% |
| 35 | 32 | base-p16304 | head-p16304 | 117239 | 70301 | -40.11% | -40.57% to -39.69% | -51.95% | -5.19% | -52.70% | -34.34% |
| 38 | 36 | base-p22192 | head-p22192 | 121128 | 75327 | -38.29% | -38.71% to -36.89% | -48.99% | -5.02% | -52.66% | -31.02% |
| 39 | 52 | base-p12976 | head-p12976 | 123046 | 73600 | -40.54% | -40.92% to -39.44% | -51.56% | -5.80% | -52.66% | -34.44% |
| 42 | 7 | base-p35808 | head-p35808 | 121618 | 71537 | -40.65% | -42.49% to -39.80% | -52.40% | -4.98% | -52.66% | -34.11% |
| 43 | 1 | base-p320 | head-p320 | 117944 | 71950 | -38.73% | -39.56% to -38.46% | -49.87% | -5.82% | -52.65% | -33.69% |
| 46 | 12 | base-p15536 | head-p15536 | 120071 | 71746 | -39.93% | -41.19% to -39.41% | -51.53% | -4.90% | -52.66% | -30.66% |
| 47 | 6 | base-p21008 | head-p21008 | 119243 | 74065 | -37.77% | -38.18% to -37.27% | -48.49% | -5.42% | -52.67% | -33.54% |
| 50 | 9 | base-p20288 | head-p20288 | 119656 | 73261 | -38.54% | -39.92% to -37.67% | -49.45% | -5.00% | -52.64% | -32.57% |
| 51 | 22 | base-p15888 | head-p15888 | 121492 | 70705 | -41.53% | -43.75% to -39.06% | -53.08% | -5.52% | -52.66% | -32.58% |
| 54 | 35 | base-p11488 | head-p11488 | 120883 | 71719 | -40.62% | -41.24% to -40.14% | -51.92% | -4.78% | -52.67% | -36.25% |
| 55 | 21 | base-p1088 | head-p1088 | 119885 | 73742 | -38.39% | -38.89% to -38.08% | -49.24% | -4.84% | -52.66% | -35.54% |
| 58 | 38 | base-p6672 | head-p6672 | 118039 | 71055 | -40.10% | -40.68% to -39.35% | -51.41% | -5.25% | -52.66% | -33.84% |
| 59 | 26 | base-p21776 | head-p21776 | 119270 | 72760 | -39.13% | -40.39% to -37.95% | -49.87% | -6.68% | -52.65% | -33.67% |
| 62 | 45 | base-p11840 | head-p11840 | 120470 | 74085 | -38.55% | -39.40% to -38.18% | -49.66% | -6.31% | -52.66% | -32.78% |
| 63 | 50 | base-p32528 | head-p32528 | 117875 | 71611 | -39.62% | -39.73% to -38.65% | -50.69% | -6.03% | -52.65% | -34.66% |
| 66 | 42 | base-p12560 | head-p12560 | 120887 | 73490 | -39.29% | -40.08% to -38.14% | -50.52% | -4.88% | -52.66% | -32.85% |
| 67 | 53 | base-p27712 | head-p27712 | 116578 | 72495 | -37.99% | -38.27% to -37.30% | -49.15% | -4.51% | -52.69% | -34.05% |
| 70 | 19 | base-p16608 | head-p16608 | 120590 | 72458 | -39.69% | -41.35% to -39.59% | -51.03% | -5.64% | -52.65% | -34.95% |
| 71 | 33 | base-p26944 | head-p26944 | 120267 | 69907 | -42.73% | -54.01% to -41.06% | -54.42% | -8.04% | -52.66% | -37.08% |
| 74 | 31 | base-p1504 | head-p1504 | 121530 | 73330 | -39.50% | -43.35% to -37.59% | -50.78% | -6.19% | -52.65% | -35.99% |
| 75 | 40 | base-p32176 | head-p32176 | 122466 | 72122 | -40.93% | -41.54% to -40.31% | -52.41% | -5.80% | -52.70% | -36.03% |
| 78 | 3 | base-p25824 | head-p25824 | 123945 | 74312 | -40.04% | -44.06% to -36.25% | -50.54% | -7.83% | -52.66% | -31.50% |
| 79 | 51 | base-p2272 | head-p2272 | 118734 | 71885 | -39.48% | -40.59% to -38.52% | -50.28% | -6.89% | -52.68% | -33.17% |
| 82 | 18 | base-p5904 | head-p5904 | 119669 | 72165 | -39.57% | -45.23% to -37.92% | -51.05% | -4.76% | -52.65% | -34.19% |
| 83 | 25 | base-p11072 | head-p11072 | 118567 | 70865 | -40.23% | -42.22% to -38.91% | -51.64% | -6.18% | -52.65% | -35.42% |
| 86 | 17 | base-p36160 | head-p36160 | 117287 | 71931 | -38.81% | -39.26% to -36.55% | -49.80% | -5.95% | -52.66% | -34.35% |
| 87 | 2 | base-p15120 | head-p15120 | 119838 | 71761 | -40.16% | -40.28% to -39.72% | -51.33% | -5.76% | -52.65% | -34.70% |
| 90 | 49 | base-p17728 | head-p17728 | 121699 | 72202 | -40.69% | -41.69% to -39.51% | -51.85% | -6.24% | -52.66% | -37.51% |
| 91 | 29 | base-p16960 | head-p16960 | 117578 | 75278 | -35.47% | -38.31% to -31.11% | -46.58% | -2.77% | -52.66% | -33.92% |
| 94 | 27 | base-p36576 | head-p36576 | 119968 | 73498 | -39.88% | -41.09% to -36.08% | -50.93% | -5.57% | -52.65% | -36.04% |
| 95 | 47 | base-p33248 | head-p33248 | 119686 | 71616 | -40.29% | -41.87% to -39.94% | -51.77% | -5.46% | -52.66% | -36.87% |
| 98 | 5 | base-p10304 | head-p10304 | 120467 | 74358 | -38.27% | -39.39% to -37.90% | -49.52% | -3.96% | -52.64% | -27.67% |
| 99 | 39 | base-p17376 | head-p17376 | 120483 | 71286 | -41.24% | -43.07% to -40.33% | -52.84% | -6.24% | -52.66% | -38.21% |
| 102 | 41 | base-p1856 | head-p1856 | 120488 | 72725 | -39.65% | -40.10% to -39.59% | -51.12% | -5.19% | -52.66% | -31.62% |
| 103 | 43 | base-p27360 | head-p27360 | 117294 | 71440 | -39.43% | -40.09% to -38.97% | -50.89% | -5.41% | -52.66% | -32.81% |
| 106 | 37 | base-p32832 | head-p32832 | 119667 | 72114 | -39.38% | -40.47% to -39.03% | -50.47% | -6.88% | -52.65% | -33.23% |

## Code aligned beyond 16 bytes

`base`: 4458 input sections in `.text` (by alignment: 1: 168, 4: 103, 8: 48, 16: 4139), 0 aligned beyond 16 bytes.

`head`: 4465 input sections in `.text` (by alignment: 1: 168, 4: 103, 8: 48, 16: 4146), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

