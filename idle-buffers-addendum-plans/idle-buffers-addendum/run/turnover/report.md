# idle-buffers-addendum: `turnover` across placements, the gated run

Run sealed-v2-dd143beb-88c4-4f0d-ab9f-d0bf519d07a6, plan sha256 10fa419bf00af0fe641cfdf6cf8072d1bcdad2ea5c0a45a2286cb53d983a9ae0, inputs sha256 b657d3bf6762844a5a58b0bd06ce8b8c4aa2117bd6d3fe33bed8fbb612fe1a63 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5c80bf64855180c49470558e4e1dbc3c523259d2, head 39d967d4cf7cd01c46edfd97c80238e6fefb8754; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121805. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 344a6fa69c7d8d9a18670d3eca70664fd7babcc850f0c0afd0403cd69d6c2495, and link-orders.txt).

The workload as the plan declares it: GET /unstaged with Connection: close, a new connection for each short text answer, on one worker of the multiworker probe (1 after the port). Each connection's first read and first answer look in the thread's lists of spare buffers, and its close gives its buffer of answers to one (kind 3: the list of answers is now a RefCell of a Vec where base kept one spare in a Cell, and the list of read buffers is new). No connection waits the 6 seconds to the mark, so none lends. The load client does not count connections, so turnover is what the request asks for, not a measured count. Ordinary class: no deliberate wait, pipelining or compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-turnover, as recorded | 53 of 53 | +0.19% | +0.75% | -0.26% | |
| aa-turnover, labels swapped | | -0.19% | +0.27% | -0.74% | A/A: **resolved** |
| change-turnover | 53 of 53 | +0.53% | +0.64% | +0.07% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.88% to +3.26% (standard deviation 1.32%); the change's: -2.67% to +4.40%.

- The margin, `turnover`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.5e-1, p 0.337; Spearman's correlation with run order rho 0.228, p 0.101; zero inside -0.26% to +0.75%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.32%; Shapiro-Wilk p 0.844, Anderson-Darling p 0.703; models kept: normal and smoothed
- +2% of total cycles is +11.94% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 35 of 53 (resolution: 35; margin: 35) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 35 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 35 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 35 | yes | yes |

## aa-turnover: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.19% | +0.75% | -0.26% | -2.88% to +3.26% | -0.19% | +0.27% | -0.74% |
| cycles, user | +0.77% | +1.28% | -0.65% | -8.83% to +7.33% | -0.77% | +0.69% | -1.25% |
| cycles, kernel | +0.04% | +0.29% | -0.06% | -2.58% to +2.90% | -0.04% | +0.07% | -0.29% |
| instructions, user | +0.00% | +0.24% | -0.01% | -1.50% to +1.34% | -0.00% | +0.01% | -0.23% |
| L1 instruction-cache misses, user | +0.15% | +0.81% | -1.25% | -7.41% to +9.40% | -0.14% | +1.33% | -0.78% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 30 | base-p31760 | base-p36528 | 91679 | 91603 | -0.26% | -0.84% to +1.52% | -2.47% | +0.29% | -0.83% | +1.29% |
| 4 | 14 | base-p36880 | base-p27312 | 91500 | 91442 | -0.45% | -6.06% to +4.98% | -3.39% | +0.15% | +0.92% | -7.41% |
| 5 | 29 | base-p16960 | base-p6256 | 91847 | 90646 | -1.06% | -2.10% to -0.50% | -2.57% | -0.52% | -1.50% | -3.61% |
| 8 | 12 | base-p15536 | base-p11808 | 90975 | 89675 | -1.64% | -2.41% to +0.31% | -5.65% | -0.83% | +0.03% | -7.32% |
| 9 | 48 | base-p7088 | base-p19312 | 90028 | 91799 | +1.53% | +0.43% to +2.70% | +3.27% | +1.20% | +1.06% | -1.70% |
| 12 | 7 | base-p35808 | base-p32464 | 90891 | 91463 | -0.31% | -2.96% to +2.93% | +0.52% | -0.26% | -0.00% | +9.40% |
| 13 | 4 | base-p40624 | base-p27648 | 91349 | 91070 | -0.16% | -0.96% to +0.58% | +0.39% | -0.13% | +0.86% | +0.88% |
| 16 | 8 | base-p5552 | base-p17680 | 92940 | 92232 | -1.36% | -3.17% to -0.02% | -4.69% | -0.38% | +0.43% | +1.90% |
| 17 | 22 | base-p15888 | base-p11408 | 90112 | 90189 | -0.04% | -0.43% to +0.60% | +0.94% | -0.09% | +0.00% | +0.54% |
| 20 | 51 | base-p2272 | base-p21632 | 91259 | 90719 | -0.98% | -2.76% to +1.94% | -4.09% | -0.36% | +1.06% | -2.39% |
| 21 | 27 | base-p36576 | base-p31712 | 90036 | 90972 | +0.98% | -2.30% to +1.22% | +0.97% | +0.49% | +0.35% | -6.65% |
| 24 | 33 | base-p26944 | base-p39424 | 92827 | 90773 | -1.94% | -2.93% to -0.10% | -8.83% | -0.51% | -0.74% | -6.88% |
| 25 | 45 | base-p11840 | base-p12848 | 90229 | 90686 | +0.89% | -0.18% to +1.40% | +4.11% | -0.03% | +0.25% | +0.16% |
| 28 | 39 | base-p17376 | base-p7248 | 90378 | 92453 | +1.81% | +0.07% to +4.45% | +2.84% | +1.71% | -1.10% | +1.49% |
| 29 | 6 | base-p21008 | base-p2192 | 89770 | 92587 | +3.13% | -2.41% to +16.73% | +4.30% | +2.90% | -0.55% | +1.81% |
| 32 | 31 | base-p1504 | base-p20528 | 91875 | 90497 | -1.26% | -2.98% to +0.14% | -4.76% | -0.69% | +0.45% | -3.04% |
| 33 | 37 | base-p32832 | base-p29200 | 90242 | 90668 | +0.59% | -0.55% to +1.93% | +5.20% | -0.05% | -0.62% | +1.31% |
| 36 | 5 | base-p10304 | base-p12880 | 90527 | 90084 | -0.42% | -1.66% to +0.45% | -2.43% | -0.02% | -0.85% | -0.81% |
| 37 | 17 | base-p36160 | base-p32064 | 89996 | 92123 | +2.30% | -1.12% to +4.76% | +5.23% | +1.72% | +0.49% | +0.07% |
| 40 | 36 | base-p22192 | base-p832 | 91015 | 89933 | -1.02% | -4.19% to +3.01% | -3.01% | -0.62% | -0.01% | -3.16% |
| 41 | 41 | base-p1856 | base-p23072 | 91503 | 92369 | +0.95% | -5.14% to +3.76% | +0.16% | +1.12% | +0.25% | -5.41% |
| 44 | 20 | base-p31408 | base-p32768 | 90861 | 92009 | +1.63% | -0.93% to +2.60% | +5.87% | +0.66% | +0.27% | +0.35% |
| 45 | 3 | base-p25824 | base-p38336 | 91774 | 91342 | -0.89% | -5.29% to +1.54% | -1.58% | -0.75% | -0.83% | -5.80% |
| 48 | 52 | base-p12976 | base-p16256 | 91363 | 90352 | -0.82% | -3.07% to +0.28% | -0.68% | -1.10% | -0.85% | +1.78% |
| 49 | 23 | base-p26592 | base-p37584 | 92032 | 93582 | +0.87% | -0.45% to +2.38% | +5.36% | +0.26% | +0.41% | +0.78% |
| 52 | 26 | base-p21776 | base-p1440 | 90486 | 91311 | -0.16% | -1.77% to +2.93% | -0.65% | -0.06% | -0.42% | -3.04% |
| 53 | 18 | base-p5904 | base-p17280 | 92865 | 92850 | +0.52% | -2.30% to +2.08% | +0.15% | +0.60% | -0.00% | +0.81% |
| 56 | 16 | base-p21424 | base-p1840 | 92601 | 89793 | -2.71% | -4.00% to -1.76% | -6.68% | -1.68% | -0.45% | -1.54% |
| 57 | 24 | base-p37296 | base-p26896 | 91877 | 92248 | +1.14% | -0.76% to +2.85% | +4.06% | +0.01% | -1.24% | +3.70% |
| 60 | 46 | base-p22544 | base-p3376 | 91511 | 91163 | -0.15% | -3.44% to +1.81% | -1.43% | -0.25% | -0.00% | +0.67% |
| 61 | 35 | base-p11488 | base-p14400 | 92072 | 91620 | -0.77% | -1.97% to +2.15% | +1.27% | -1.00% | -0.12% | -0.04% |
| 64 | 32 | base-p16304 | base-p12080 | 91711 | 92788 | +1.87% | -1.43% to +5.73% | +4.15% | +0.82% | +0.47% | -1.15% |
| 65 | 25 | base-p11072 | base-p16224 | 94657 | 91089 | -2.88% | -4.84% to +0.80% | -3.23% | -2.58% | +0.24% | +1.75% |
| 68 | 53 | base-p27712 | base-p40592 | 90861 | 90362 | -0.43% | -2.54% to +0.32% | -2.30% | -0.05% | -0.01% | -3.17% |
| 69 | 9 | base-p20288 | base-p7008 | 93269 | 93135 | +0.19% | -2.80% to +4.16% | +0.91% | +0.04% | +0.42% | +0.15% |
| 72 | 47 | base-p33248 | base-p31856 | 92118 | 92167 | +0.98% | -2.48% to +2.67% | +2.51% | +0.68% | +0.11% | -1.25% |
| 73 | 15 | base-p10720 | base-p12528 | 90925 | 91913 | +0.65% | -2.18% to +5.00% | +2.38% | +0.27% | +0.02% | +2.24% |
| 76 | 13 | base-p26176 | base-p38000 | 91299 | 91225 | +0.75% | -1.46% to +1.32% | -1.51% | +1.07% | +0.86% | -1.76% |
| 77 | 49 | base-p17728 | base-p5696 | 89853 | 91573 | +1.26% | -0.69% to +2.17% | +2.93% | +0.91% | +0.10% | +5.94% |
| 80 | 11 | base-p736 | base-p22496 | 90032 | 90127 | +0.40% | -0.45% to +0.91% | +2.20% | +0.05% | -0.15% | +4.19% |
| 81 | 50 | base-p32528 | base-p34240 | 91715 | 90720 | -1.38% | -3.16% to +0.39% | -2.95% | -1.06% | -0.45% | -1.69% |
| 84 | 44 | base-p38064 | base-p25440 | 91944 | 92261 | +1.16% | -0.98% to +11.18% | +3.92% | +0.58% | +0.69% | +3.29% |
| 85 | 28 | base-p6320 | base-p16928 | 91316 | 91044 | +1.42% | -2.46% to +2.35% | +5.71% | +0.49% | -0.01% | +3.84% |
| 88 | 40 | base-p32176 | base-p35664 | 91038 | 90685 | -0.73% | -1.92% to +5.40% | +1.28% | -0.89% | +0.15% | +1.86% |
| 89 | 10 | base-p30992 | base-p33184 | 90876 | 91249 | +0.75% | -2.03% to +2.84% | +0.77% | +0.61% | +1.22% | +1.38% |
| 92 | 21 | base-p1088 | base-p22096 | 90918 | 91138 | -0.03% | -1.45% to +0.41% | -1.66% | +0.21% | +0.32% | -3.51% |
| 93 | 19 | base-p16608 | base-p6592 | 89976 | 91148 | +1.40% | -0.58% to +2.64% | +3.21% | +1.05% | -0.01% | -3.76% |
| 96 | 38 | base-p6672 | base-p16656 | 90796 | 91924 | +0.82% | +0.28% to +2.42% | +2.75% | +0.50% | +0.00% | -4.07% |
| 97 | 2 | base-p15120 | base-p12160 | 91637 | 93763 | +3.26% | -0.28% to +9.06% | +7.33% | +2.45% | +1.34% | +1.21% |
| 100 | 43 | base-p27360 | base-p37920 | 89947 | 90486 | +0.61% | -1.08% to +1.57% | +0.99% | +0.54% | -1.01% | +1.34% |
| 101 | 42 | base-p12560 | base-p9504 | 92222 | 90491 | -1.01% | -3.77% to +3.20% | -0.59% | -1.09% | -0.47% | +0.14% |
| 104 | 1 | base-p320 | base-p22848 | 91005 | 90074 | -0.87% | -2.41% to +0.74% | -1.45% | -0.43% | -0.14% | -4.43% |
| 105 | 34 | base-p37648 | base-p27008 | 91724 | 92813 | +1.74% | -1.84% to +3.68% | +3.07% | +1.47% | +0.27% | +3.88% |

## change-turnover: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.53% | +0.64% | +0.07% | -2.67% to +4.40% | -0.52% | -0.07% | -0.64% |
| cycles, user | +1.97% | +2.59% | +0.17% | -7.90% to +11.91% | -1.93% | -0.13% | -2.52% |
| cycles, kernel | +0.15% | +0.32% | +0.03% | -2.18% to +3.05% | -0.14% | -0.02% | -0.31% |
| instructions, user | +0.33% | +0.46% | +0.17% | -1.17% to +1.61% | -0.33% | -0.16% | -0.46% |
| L1 instruction-cache misses, user | +1.08% | +2.55% | +0.10% | -6.42% to +9.27% | -1.05% | -0.02% | -2.48% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 30 | base-p31760 | head-p31760 | 94080 | 94505 | +0.78% | -20.43% to +6.20% | +3.47% | +0.19% | +0.35% | +3.86% |
| 3 | 14 | base-p36880 | head-p36880 | 92426 | 92062 | -0.89% | -1.24% to +0.16% | -1.94% | -0.17% | -0.98% | -5.46% |
| 6 | 29 | base-p16960 | head-p16960 | 90080 | 90778 | +0.84% | +0.26% to +5.17% | +3.95% | +0.32% | +1.17% | +1.67% |
| 7 | 12 | base-p15536 | head-p15536 | 92958 | 92705 | -0.07% | -1.22% to +0.77% | +0.03% | -0.54% | -0.55% | -3.40% |
| 10 | 48 | base-p7088 | head-p7088 | 90479 | 90477 | +0.71% | -0.85% to +0.93% | +1.40% | +0.47% | -0.13% | +3.57% |
| 11 | 7 | base-p35808 | head-p35808 | 90744 | 91347 | +0.64% | -0.08% to +1.31% | +1.97% | +0.11% | +0.73% | +5.23% |
| 14 | 4 | base-p40624 | head-p40624 | 93470 | 92573 | -0.87% | -3.31% to +1.47% | -0.94% | -0.90% | -0.14% | +2.55% |
| 15 | 8 | base-p5552 | head-p5552 | 93016 | 90704 | -2.20% | -3.87% to -0.79% | -7.90% | -0.98% | -0.09% | +3.82% |
| 18 | 22 | base-p15888 | head-p15888 | 90430 | 91094 | +0.07% | -1.06% to +2.86% | +2.21% | -0.29% | +0.01% | +4.04% |
| 19 | 51 | base-p2272 | head-p2272 | 92840 | 92851 | -0.37% | -2.13% to +5.50% | -3.61% | +0.32% | -0.51% | +4.22% |
| 22 | 27 | base-p36576 | head-p36576 | 92800 | 93092 | +1.62% | -1.68% to +2.99% | +3.48% | +0.16% | +1.61% | +2.05% |
| 23 | 33 | base-p26944 | head-p26944 | 93559 | 91872 | -2.67% | -5.91% to +0.55% | -5.25% | -2.18% | -0.46% | -3.67% |
| 26 | 45 | base-p11840 | head-p11840 | 92434 | 92451 | -0.33% | -24.00% to +1.22% | -0.88% | -0.22% | -0.11% | +1.08% |
| 27 | 39 | base-p17376 | head-p17376 | 90509 | 92073 | +0.97% | +0.24% to +3.40% | +3.29% | +0.87% | -0.16% | -1.09% |
| 30 | 6 | base-p21008 | head-p21008 | 90665 | 91818 | +1.27% | -0.05% to +1.86% | +6.20% | +0.15% | -0.13% | +1.79% |
| 31 | 31 | base-p1504 | head-p1504 | 91702 | 93791 | +1.62% | -0.85% to +2.90% | +8.30% | +0.08% | -0.20% | +8.02% |
| 34 | 37 | base-p32832 | head-p32832 | 90652 | 94754 | +4.40% | +1.92% to +5.71% | +11.02% | +3.05% | +0.78% | +5.64% |
| 35 | 5 | base-p10304 | head-p10304 | 92346 | 92560 | -0.34% | -1.22% to +5.76% | +2.33% | -0.67% | +0.18% | +5.27% |
| 38 | 17 | base-p36160 | head-p36160 | 90964 | 92119 | +0.60% | -0.38% to +3.16% | +2.84% | +0.51% | +0.46% | -1.38% |
| 39 | 36 | base-p22192 | head-p22192 | 89509 | 92447 | +3.33% | +1.29% to +5.19% | +11.91% | +1.74% | +0.07% | +0.69% |
| 42 | 41 | base-p1856 | head-p1856 | 90145 | 90691 | -0.13% | -3.31% to +0.66% | -4.01% | +0.49% | +0.95% | -6.42% |
| 43 | 20 | base-p31408 | head-p31408 | 91702 | 92436 | +0.67% | -2.54% to +3.14% | +0.82% | +0.64% | +0.50% | +1.06% |
| 46 | 3 | base-p25824 | head-p25824 | 90598 | 90861 | +0.27% | -1.11% to +1.77% | +3.71% | -0.15% | +0.31% | +0.15% |
| 47 | 52 | base-p12976 | head-p12976 | 91929 | 90119 | -1.95% | -2.93% to +0.05% | -1.70% | -1.85% | -0.12% | +6.36% |
| 50 | 23 | base-p26592 | head-p26592 | 89958 | 91318 | +1.75% | -0.75% to +7.51% | +7.90% | +0.53% | +0.31% | +0.78% |
| 51 | 26 | base-p21776 | head-p21776 | 89862 | 90707 | +0.53% | -0.62% to +1.79% | +5.66% | -0.47% | +0.85% | -3.44% |
| 54 | 18 | base-p5904 | head-p5904 | 90405 | 92185 | +0.72% | -1.62% to +2.66% | +2.59% | +0.25% | -0.31% | -0.42% |
| 55 | 16 | base-p21424 | head-p21424 | 91071 | 91331 | -0.33% | -6.92% to +2.68% | -1.85% | -0.26% | -1.17% | -5.95% |
| 58 | 24 | base-p37296 | head-p37296 | 91167 | 90781 | -0.56% | -5.34% to +0.78% | +0.23% | -0.83% | -0.28% | +2.81% |
| 59 | 46 | base-p22544 | head-p22544 | 91315 | 90431 | -1.46% | -1.66% to +0.70% | -0.89% | -1.38% | +1.20% | -1.28% |
| 62 | 35 | base-p11488 | head-p11488 | 90904 | 90229 | -0.38% | -1.33% to +2.19% | -1.22% | -0.21% | +1.25% | -3.72% |
| 63 | 32 | base-p16304 | head-p16304 | 90559 | 90454 | +0.43% | -0.96% to +11.25% | +2.45% | +0.14% | +0.59% | +1.12% |
| 66 | 25 | base-p11072 | head-p11072 | 90566 | 90515 | +0.13% | -2.26% to +3.69% | +0.17% | +0.15% | +0.05% | -2.70% |
| 67 | 53 | base-p27712 | head-p27712 | 90935 | 91379 | -0.07% | -1.76% to +2.25% | -0.33% | +0.00% | +0.62% | +2.77% |
| 70 | 9 | base-p20288 | head-p20288 | 90982 | 91152 | +0.64% | -1.40% to +1.20% | +3.01% | +0.17% | +0.35% | +4.75% |
| 71 | 47 | base-p33248 | head-p33248 | 90356 | 91232 | +1.43% | -0.17% to +2.05% | +6.02% | +0.52% | +0.31% | +3.24% |
| 74 | 15 | base-p10720 | head-p10720 | 93226 | 92569 | -0.39% | -3.60% to +2.33% | -1.96% | -0.02% | +0.40% | -5.37% |
| 75 | 13 | base-p26176 | head-p26176 | 91786 | 92861 | +0.63% | -1.50% to +4.45% | -0.07% | +0.81% | +0.59% | +0.10% |
| 78 | 49 | base-p17728 | head-p17728 | 90772 | 91697 | +0.63% | -0.93% to +5.39% | +4.82% | -0.12% | +0.17% | +3.51% |
| 79 | 11 | base-p736 | head-p736 | 91325 | 93108 | +1.92% | +0.79% to +11.68% | +4.75% | +1.35% | +0.44% | +9.27% |
| 82 | 50 | base-p32528 | head-p32528 | 91192 | 91451 | +0.95% | -3.20% to +3.50% | +2.45% | +0.62% | +0.97% | -5.06% |
| 83 | 44 | base-p38064 | head-p38064 | 91108 | 90914 | -0.33% | -2.70% to +1.94% | +0.64% | -0.53% | +0.36% | +5.30% |
| 86 | 28 | base-p6320 | head-p6320 | 90001 | 90140 | +0.41% | -0.51% to +1.03% | +2.77% | +0.03% | +0.54% | +1.92% |
| 87 | 40 | base-p32176 | head-p32176 | 91352 | 93643 | +1.98% | +0.19% to +3.06% | +6.87% | +0.53% | +1.38% | +4.05% |
| 90 | 10 | base-p30992 | head-p30992 | 89658 | 90782 | +0.79% | +0.46% to +2.13% | +2.28% | +0.68% | +0.78% | +5.63% |
| 91 | 21 | base-p1088 | head-p1088 | 90417 | 91610 | +1.30% | +1.02% to +2.38% | +4.42% | +1.02% | +0.33% | -0.75% |
| 94 | 19 | base-p16608 | head-p16608 | 90161 | 90751 | +0.55% | -0.05% to +2.17% | +0.13% | +0.65% | +0.75% | -1.35% |
| 95 | 38 | base-p6672 | head-p6672 | 91558 | 92077 | +1.00% | -2.09% to +1.89% | -0.12% | +1.23% | +0.18% | -3.07% |
| 98 | 2 | base-p15120 | head-p15120 | 92085 | 91711 | -0.41% | -2.97% to +1.29% | -1.67% | -0.14% | -0.10% | -4.67% |
| 99 | 43 | base-p27360 | head-p27360 | 90956 | 90421 | +0.11% | -2.53% to +2.64% | +0.53% | +0.03% | +0.15% | +0.65% |
| 102 | 42 | base-p12560 | head-p12560 | 92444 | 94243 | +2.72% | -0.38% to +3.09% | +4.96% | +1.08% | +0.75% | +7.42% |
| 103 | 1 | base-p320 | head-p320 | 93254 | 92809 | -0.01% | -1.14% to +0.57% | -0.92% | +0.05% | +0.83% | -3.34% |
| 106 | 34 | base-p37648 | head-p37648 | 91354 | 90459 | -0.46% | -2.06% to +1.66% | -2.30% | +0.44% | +0.69% | -2.99% |

## Code aligned beyond 16 bytes

`base`: 4121 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3817), 0 aligned beyond 16 bytes.

`head`: 4127 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3823), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

