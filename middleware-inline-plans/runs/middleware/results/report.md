# middleware-inline-middleware: `middleware` across placements, the gated run

Run sealed-v2-36524b75-8d6f-4dfd-ba3e-86ef1de92f37, plan sha256 0ba98a82107b51f685938fbedc6182518c7eee94bb48a4ed007bb35dedb6ba50, inputs sha256 8af4363d99fc4b36c555a4e0d6636f9292bee978cdfe722adf8539fe67cf86b5 (the 15 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 99d2f7efd8fec0db96d0c37f1bc134c9f342b402, head cf59f76293795b1f8b88914904d44f169ebc5a35; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122913. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 37e19805e91f70c37229e652ff1b4009207418dfccb4a9412805ffc709a879ce, and link-orders.txt).

The workload as the plan declares it: GET /baseline11?a=1&b=2 to the counted kit's configuration api-middleware: the api configuration's app, whose API has one middleware that passes each request on. On the head that middleware runs in the stages' own future, which is another type and size (kind 3), and takes no box. Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-middleware, as recorded | 53 of 53 | +0.15% | +0.55% | -0.51% | |
| aa-middleware, labels swapped | | -0.15% | +0.52% | -0.54% | A/A: **resolved** |
| change-middleware | 53 of 53 | -0.85% | -0.29% | -1.29% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.34% to +4.09% (standard deviation 1.78%); the change's: -5.27% to +3.94%.

- The margin, `middleware`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -3.9e-2, p 0.897; Spearman's correlation with run order rho -1.4e-1, p 0.304; zero inside -0.51% to +0.55%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.78%; Shapiro-Wilk p 0.586, Anderson-Darling p 0.606; models kept: normal and smoothed
- +2% of total cycles is +5.74% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 38 of 53 (resolution: 38; margin: 38) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 38 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 38 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 36 | yes | no |

## aa-middleware: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.15% | +0.55% | -0.51% | -3.34% to +4.09% | -0.15% | +0.52% | -0.54% |
| cycles, user | -0.12% | +0.79% | -0.91% | -6.67% to +7.34% | +0.12% | +0.92% | -0.75% |
| cycles, kernel | +0.17% | +0.36% | -0.39% | -2.40% to +2.25% | -0.16% | +0.39% | -0.35% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.02% to +0.01% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.99% | +1.35% | +0.17% | -10.14% to +10.86% | -0.98% | -0.14% | -1.33% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 37 | base-p32832 | base-p29200 | 29585 | 30601 | +2.88% | +1.45% to +5.96% | +7.13% | +0.67% | +0.00% | +2.27% |
| 4 | 1 | base-p320 | base-p22848 | 30138 | 28959 | -2.59% | -5.35% to -1.44% | -6.67% | -1.43% | -0.01% | -3.68% |
| 5 | 52 | base-p12976 | base-p16256 | 29803 | 29893 | -0.51% | -1.65% to +3.29% | -0.91% | +0.43% | +0.01% | +3.61% |
| 8 | 6 | base-p21008 | base-p2192 | 29000 | 29204 | +0.70% | -0.09% to +1.21% | +3.15% | -0.76% | -0.00% | -1.52% |
| 9 | 17 | base-p36160 | base-p32064 | 29908 | 29892 | +0.29% | -1.59% to +2.21% | +0.50% | +0.36% | -0.00% | +5.84% |
| 12 | 4 | base-p40624 | base-p27648 | 29563 | 29201 | -1.22% | -2.68% to +0.98% | -1.37% | -1.14% | -0.00% | -0.30% |
| 13 | 49 | base-p17728 | base-p5696 | 29141 | 30023 | +2.52% | +0.39% to +4.57% | +6.14% | +0.95% | +0.00% | +8.64% |
| 16 | 19 | base-p16608 | base-p6592 | 28914 | 29003 | +0.31% | -1.32% to +3.41% | +3.09% | -1.00% | -0.00% | +1.65% |
| 17 | 30 | base-p31760 | base-p36528 | 29633 | 30463 | +4.09% | -1.98% to +4.71% | +7.34% | +1.79% | -0.00% | +9.38% |
| 20 | 11 | base-p736 | base-p22496 | 29375 | 28927 | -2.48% | -3.62% to +2.76% | -3.81% | -1.73% | +0.01% | -10.14% |
| 21 | 31 | base-p1504 | base-p20528 | 29082 | 29311 | +0.69% | -2.18% to +4.81% | +1.44% | +0.27% | -0.00% | +0.47% |
| 24 | 47 | base-p33248 | base-p31856 | 29669 | 29771 | +0.34% | -0.80% to +3.65% | +0.48% | +0.97% | +0.00% | +10.86% |
| 25 | 46 | base-p22544 | base-p3376 | 29149 | 28734 | -1.88% | -4.20% to +1.97% | -3.97% | -0.73% | -0.00% | -2.76% |
| 28 | 7 | base-p35808 | base-p32464 | 28727 | 29125 | +1.44% | -1.52% to +3.32% | -0.01% | +2.25% | +0.00% | -1.68% |
| 29 | 44 | base-p38064 | base-p25440 | 28945 | 29032 | +0.13% | -2.48% to +1.57% | -0.43% | +0.20% | +0.00% | +7.62% |
| 32 | 43 | base-p27360 | base-p37920 | 29608 | 29886 | +1.31% | -0.36% to +2.26% | +4.58% | -0.93% | +0.00% | -0.54% |
| 33 | 45 | base-p11840 | base-p12848 | 28953 | 29314 | +1.29% | -3.13% to +2.11% | +2.84% | +0.35% | +0.00% | +1.22% |
| 36 | 48 | base-p7088 | base-p19312 | 29828 | 29263 | -1.91% | -3.83% to +3.12% | -3.38% | +0.29% | -0.02% | +1.96% |
| 37 | 5 | base-p10304 | base-p12880 | 29874 | 29720 | -0.26% | -2.12% to +2.35% | +1.74% | -1.28% | -0.00% | +0.99% |
| 40 | 10 | base-p30992 | base-p33184 | 29166 | 29785 | +2.47% | -1.12% to +3.62% | +5.06% | +0.59% | -0.00% | +2.52% |
| 41 | 32 | base-p16304 | base-p12080 | 29220 | 29856 | +1.96% | -1.99% to +3.14% | +1.84% | +1.51% | +0.00% | +4.88% |
| 44 | 41 | base-p1856 | base-p23072 | 29570 | 29585 | +0.58% | -2.10% to +1.89% | +0.11% | +0.82% | +0.00% | +1.60% |
| 45 | 40 | base-p32176 | base-p35664 | 29629 | 30059 | +2.43% | -3.53% to +3.35% | +3.61% | +1.63% | +0.00% | -2.54% |
| 48 | 12 | base-p15536 | base-p11808 | 29126 | 29348 | +0.78% | -1.47% to +2.37% | -0.14% | +1.29% | -0.00% | -0.64% |
| 49 | 35 | base-p11488 | base-p14400 | 29630 | 29125 | -1.12% | -2.97% to +1.11% | -1.78% | +0.27% | -0.01% | +1.07% |
| 52 | 28 | base-p6320 | base-p16928 | 30046 | 29556 | -1.88% | -2.37% to -1.18% | -3.26% | -1.06% | -0.00% | -3.47% |
| 53 | 15 | base-p10720 | base-p12528 | 29852 | 29453 | -2.40% | -2.86% to +1.84% | -3.86% | -0.87% | +0.00% | -3.29% |
| 56 | 16 | base-p21424 | base-p1840 | 30197 | 30391 | +0.15% | -1.24% to +1.22% | -0.39% | +0.02% | +0.01% | +1.35% |
| 57 | 24 | base-p37296 | base-p26896 | 29384 | 29567 | +0.12% | -3.45% to +4.10% | -1.13% | +0.80% | +0.01% | -5.43% |
| 60 | 26 | base-p21776 | base-p1440 | 29790 | 29379 | -1.52% | -2.99% to -0.20% | -4.16% | -0.16% | -0.00% | -3.26% |
| 61 | 38 | base-p6672 | base-p16656 | 28871 | 28218 | -2.25% | -4.92% to +4.90% | -4.59% | -0.58% | +0.00% | -5.54% |
| 64 | 18 | base-p5904 | base-p17280 | 29084 | 28634 | -2.15% | -4.52% to -0.84% | -2.94% | -1.87% | -0.00% | +7.88% |
| 65 | 36 | base-p22192 | base-p832 | 28842 | 28834 | +0.24% | -1.57% to +1.56% | -0.12% | +0.17% | -0.00% | +3.08% |
| 68 | 22 | base-p15888 | base-p11408 | 29346 | 28847 | -0.82% | -2.55% to -0.39% | -1.83% | -0.42% | -0.00% | +1.19% |
| 69 | 2 | base-p15120 | base-p12160 | 29530 | 29981 | +1.60% | -0.06% to +3.68% | +2.10% | +1.42% | +0.00% | +8.63% |
| 72 | 42 | base-p12560 | base-p9504 | 29105 | 28925 | -0.40% | -2.76% to -0.18% | -1.22% | -0.39% | -0.00% | -6.05% |
| 73 | 20 | base-p31408 | base-p32768 | 29011 | 29277 | +0.57% | -3.98% to +3.27% | -0.66% | +1.24% | -0.00% | +0.57% |
| 76 | 33 | base-p26944 | base-p39424 | 29522 | 29246 | -0.93% | -2.58% to +1.88% | -2.14% | -0.38% | -0.00% | +0.69% |
| 77 | 23 | base-p26592 | base-p37584 | 28716 | 29368 | +2.27% | -2.23% to +5.34% | +5.08% | +0.78% | -0.00% | +1.80% |
| 80 | 25 | base-p11072 | base-p16224 | 29050 | 30188 | +3.69% | +3.14% to +4.27% | +7.32% | +2.03% | +0.01% | +4.05% |
| 81 | 29 | base-p16960 | base-p6256 | 28605 | 28732 | +0.45% | -2.77% to +2.18% | +0.43% | +0.46% | +0.00% | +0.46% |
| 84 | 21 | base-p1088 | base-p22096 | 29341 | 28801 | -1.84% | -4.08% to +0.22% | -1.64% | -2.40% | -0.00% | +1.10% |
| 85 | 51 | base-p2272 | base-p21632 | 29817 | 29817 | -0.71% | -1.28% to +3.49% | +2.40% | -2.09% | +0.00% | +1.17% |
| 88 | 9 | base-p20288 | base-p7008 | 29639 | 29061 | -1.32% | -5.74% to +1.55% | -3.65% | -0.04% | -0.00% | -4.96% |
| 89 | 3 | base-p25824 | base-p38336 | 28856 | 29346 | +2.27% | -2.09% to +3.20% | +2.36% | +2.15% | -0.01% | +4.03% |
| 92 | 14 | base-p36880 | base-p27312 | 28867 | 28885 | -0.13% | -0.91% to +2.24% | +2.51% | -1.05% | +0.00% | +0.36% |
| 93 | 34 | base-p37648 | base-p27008 | 29193 | 29321 | +0.55% | -1.47% to +1.47% | -0.49% | +1.14% | -0.00% | -0.02% |
| 96 | 8 | base-p5552 | base-p17680 | 29982 | 29447 | -1.26% | -2.71% to -0.33% | -3.23% | -0.28% | -0.00% | +0.17% |
| 97 | 50 | base-p32528 | base-p34240 | 28774 | 28961 | +0.56% | -1.89% to +3.37% | +4.32% | -0.95% | -0.01% | +6.50% |
| 100 | 39 | base-p17376 | base-p7248 | 30156 | 28841 | -3.34% | -9.15% to +0.30% | -5.20% | -2.33% | -0.00% | -5.30% |
| 101 | 27 | base-p36576 | base-p31712 | 29294 | 29140 | -0.57% | -1.67% to +2.00% | +0.79% | -0.86% | -0.00% | +4.33% |
| 104 | 13 | base-p26176 | base-p38000 | 29786 | 28692 | -3.02% | -3.93% to -0.23% | -4.79% | -1.23% | -0.02% | -1.12% |
| 105 | 53 | base-p27712 | base-p40592 | 29005 | 29866 | +2.98% | -0.98% to +5.35% | +4.87% | +2.00% | +0.00% | -3.05% |

## change-middleware: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.85% | -0.29% | -1.29% | -5.27% to +3.94% | +0.87% | +1.31% | +0.29% |
| cycles, user | -1.59% | -0.55% | -2.85% | -11.86% to +4.75% | +1.62% | +2.93% | +0.55% |
| cycles, kernel | -0.17% | +0.15% | -0.63% | -4.61% to +4.08% | +0.17% | +0.63% | -0.15% |
| instructions, user | -2.21% | -2.21% | -2.21% | -2.22% to -2.19% | +2.26% | +2.26% | +2.26% |
| L1 instruction-cache misses, user | -1.70% | -0.52% | -2.59% | -10.53% to +3.79% | +1.73% | +2.68% | +0.56% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 37 | base-p32832 | head-p32832 | 29854 | 29208 | -1.88% | -4.92% to -1.46% | -5.26% | -0.50% | -2.21% | -4.64% |
| 3 | 1 | base-p320 | head-p320 | 30495 | 29061 | -4.49% | -5.91% to -2.60% | -8.17% | -2.58% | -2.21% | -10.53% |
| 6 | 52 | base-p12976 | head-p12976 | 29734 | 29388 | -1.39% | -2.55% to +1.06% | -1.77% | -0.74% | -2.21% | -0.86% |
| 7 | 6 | base-p21008 | head-p21008 | 29625 | 29452 | -1.20% | -3.21% to +5.11% | -0.55% | -1.20% | -2.21% | +0.94% |
| 10 | 17 | base-p36160 | head-p36160 | 29283 | 29545 | +0.25% | -0.53% to +1.24% | -2.34% | +2.37% | -2.21% | -1.70% |
| 11 | 4 | base-p40624 | head-p40624 | 29848 | 29464 | -0.29% | -3.05% to +0.73% | -0.51% | -0.52% | -2.20% | -0.52% |
| 14 | 49 | base-p17728 | head-p17728 | 29347 | 29122 | -0.59% | -3.57% to +1.12% | -1.57% | -1.81% | -2.21% | +1.94% |
| 15 | 19 | base-p16608 | head-p16608 | 29025 | 28497 | -1.57% | -2.93% to -0.64% | -3.65% | -0.63% | -2.21% | -2.03% |
| 18 | 30 | base-p31760 | head-p31760 | 30034 | 28626 | -4.21% | -5.96% to -3.39% | -3.88% | -4.61% | -2.20% | -3.01% |
| 19 | 11 | base-p736 | head-p736 | 29743 | 29541 | -0.85% | -1.68% to +3.14% | -1.24% | -0.30% | -2.21% | -5.81% |
| 22 | 31 | base-p1504 | head-p1504 | 29123 | 29567 | +1.39% | -0.83% to +3.79% | +2.85% | +1.28% | -2.21% | +3.07% |
| 23 | 47 | base-p33248 | head-p33248 | 29506 | 29555 | +0.61% | -0.33% to +0.99% | +1.95% | +0.15% | -2.21% | +0.91% |
| 26 | 46 | base-p22544 | head-p22544 | 29915 | 29017 | -2.41% | -6.46% to +0.18% | -4.10% | -1.72% | -2.21% | +2.74% |
| 27 | 7 | base-p35808 | head-p35808 | 29472 | 29051 | -2.03% | -2.39% to +2.28% | -5.66% | +0.51% | -2.19% | -8.76% |
| 30 | 44 | base-p38064 | head-p38064 | 28788 | 29120 | +0.66% | +0.21% to +3.31% | +0.20% | +1.43% | -2.20% | +1.98% |
| 31 | 43 | base-p27360 | head-p27360 | 29903 | 30332 | +3.05% | -1.37% to +4.34% | +4.01% | +2.46% | -2.21% | -0.31% |
| 34 | 45 | base-p11840 | head-p11840 | 29094 | 29303 | +1.26% | -3.55% to +2.85% | +0.33% | +1.66% | -2.21% | -0.17% |
| 35 | 48 | base-p7088 | head-p7088 | 29982 | 28955 | -2.88% | -4.30% to -1.76% | -7.06% | -0.56% | -2.21% | -1.90% |
| 38 | 5 | base-p10304 | head-p10304 | 29963 | 29568 | -1.48% | -2.23% to +1.93% | -1.11% | -1.39% | -2.21% | -0.29% |
| 39 | 10 | base-p30992 | head-p30992 | 29054 | 29169 | +0.11% | -0.73% to +1.28% | -1.59% | +1.12% | -2.20% | -0.71% |
| 42 | 32 | base-p16304 | head-p16304 | 28772 | 29664 | +2.48% | -0.50% to +4.06% | +4.75% | +1.25% | -2.22% | -4.26% |
| 43 | 41 | base-p1856 | head-p1856 | 30070 | 29574 | -1.65% | -4.94% to +0.26% | -2.85% | -1.02% | -2.21% | +2.38% |
| 46 | 40 | base-p32176 | head-p32176 | 29897 | 29259 | -2.11% | -7.54% to +0.86% | -5.73% | -0.13% | -2.21% | -9.07% |
| 47 | 12 | base-p15536 | head-p15536 | 28684 | 29489 | +2.45% | +1.15% to +4.73% | +2.10% | +2.63% | -2.21% | +2.17% |
| 50 | 35 | base-p11488 | head-p11488 | 29482 | 29408 | -0.34% | -0.77% to +0.38% | -1.38% | +0.21% | -2.21% | -3.12% |
| 51 | 28 | base-p6320 | head-p6320 | 29864 | 29540 | -0.67% | -4.85% to +1.89% | -2.80% | +0.50% | -2.21% | -0.82% |
| 54 | 15 | base-p10720 | head-p10720 | 29192 | 28820 | -1.26% | -2.26% to -0.28% | -4.23% | +0.10% | -2.21% | -3.31% |
| 55 | 16 | base-p21424 | head-p21424 | 29848 | 28425 | -5.03% | -6.06% to -2.79% | -11.86% | -1.42% | -2.20% | -9.23% |
| 58 | 24 | base-p37296 | head-p37296 | 29449 | 29473 | +0.44% | -2.83% to +0.99% | -0.80% | -0.12% | -2.21% | -1.98% |
| 59 | 26 | base-p21776 | head-p21776 | 29705 | 29305 | -1.62% | -2.82% to +0.54% | -5.46% | -0.17% | -2.21% | -3.03% |
| 62 | 38 | base-p6672 | head-p6672 | 28884 | 28537 | -1.18% | -4.12% to +2.66% | -4.46% | +0.72% | -2.21% | -10.39% |
| 63 | 18 | base-p5904 | head-p5904 | 29460 | 27864 | -5.27% | -6.12% to -4.76% | -10.12% | -2.79% | -2.21% | +0.58% |
| 66 | 36 | base-p22192 | head-p22192 | 29068 | 28478 | -2.55% | -2.69% to -1.38% | -3.19% | -1.25% | -2.21% | -5.27% |
| 67 | 22 | base-p15888 | head-p15888 | 29125 | 29358 | +1.70% | +0.40% to +6.23% | +1.17% | +2.56% | -2.21% | +1.11% |
| 70 | 2 | base-p15120 | head-p15120 | 29539 | 28433 | -3.65% | -3.87% to -2.84% | -8.28% | -1.16% | -2.21% | -8.93% |
| 71 | 42 | base-p12560 | head-p12560 | 29813 | 29399 | -0.47% | -5.26% to +1.80% | -2.01% | +0.35% | -2.19% | -3.02% |
| 74 | 20 | base-p31408 | head-p31408 | 29278 | 29430 | +0.51% | -2.91% to +2.27% | +0.71% | +0.36% | -2.21% | +1.34% |
| 75 | 33 | base-p26944 | head-p26944 | 29832 | 28962 | -3.32% | -4.59% to -1.18% | -5.38% | -0.97% | -2.21% | -3.46% |
| 78 | 23 | base-p26592 | head-p26592 | 29279 | 29345 | +0.21% | -1.99% to +0.79% | +1.17% | -0.82% | -2.21% | -0.29% |
| 79 | 25 | base-p11072 | head-p11072 | 29139 | 28989 | -0.53% | -1.23% to +2.93% | +1.75% | -1.18% | -2.21% | -2.31% |
| 82 | 29 | base-p16960 | head-p16960 | 28993 | 28987 | -0.02% | -0.67% to +0.81% | -0.25% | +0.11% | -2.21% | -1.85% |
| 83 | 21 | base-p1088 | head-p1088 | 29427 | 29250 | -1.09% | -2.51% to +0.80% | +0.75% | -2.07% | -2.21% | -0.42% |
| 86 | 51 | base-p2272 | head-p2272 | 29470 | 29221 | +0.25% | -3.63% to +1.53% | +2.41% | -1.12% | -2.21% | -1.66% |
| 87 | 9 | base-p20288 | head-p20288 | 29160 | 28783 | -1.29% | -6.43% to +0.60% | -4.80% | +0.62% | -2.20% | -6.89% |
| 90 | 3 | base-p25824 | head-p25824 | 29344 | 29846 | +2.28% | +0.32% to +3.03% | +1.43% | +2.05% | -2.21% | -0.43% |
| 91 | 14 | base-p36880 | head-p36880 | 28894 | 29069 | +0.87% | -0.74% to +1.38% | +3.25% | -0.07% | -2.20% | +3.79% |
| 94 | 34 | base-p37648 | head-p37648 | 28773 | 29908 | +3.94% | -3.38% to +4.78% | +3.69% | +4.08% | -2.21% | +1.71% |
| 95 | 8 | base-p5552 | head-p5552 | 29744 | 29168 | -1.25% | -3.87% to -0.76% | -5.84% | +0.52% | -2.21% | -0.55% |
| 98 | 50 | base-p32528 | head-p32528 | 28747 | 28989 | +0.98% | -1.21% to +2.53% | +1.20% | +0.76% | -2.21% | -2.98% |
| 99 | 39 | base-p17376 | head-p17376 | 29775 | 28604 | -3.74% | -4.86% to +0.50% | -8.01% | -1.15% | -2.20% | -4.39% |
| 102 | 27 | base-p36576 | head-p36576 | 29157 | 28923 | -1.71% | -3.24% to +1.35% | -1.74% | -2.20% | -2.21% | -2.59% |
| 103 | 13 | base-p26176 | head-p26176 | 29801 | 29106 | -2.14% | -5.07% to -1.06% | -5.42% | -1.00% | -2.21% | -2.82% |
| 106 | 53 | base-p27712 | head-p27712 | 29353 | 29637 | +0.72% | -1.47% to +3.88% | +2.60% | -0.27% | -2.21% | +0.87% |

## Code aligned beyond 16 bytes

`base`: 6217 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 110, 16: 5810), 0 aligned beyond 16 bytes.

`head`: 6240 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 110, 16: 5833), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

