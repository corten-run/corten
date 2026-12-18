# idle-buffers: `unstaged` across placements, the gated run

Run sealed-v2-26ec5b2b-9df0-4a7a-8377-f676559ccf7c, plan sha256 61d1f2ee20ad42ccae598f7a2230b0765be4341be18b09c24d8bcc7ddd1143a6, inputs sha256 b657d3bf6762844a5a58b0bd06ce8b8c4aa2117bd6d3fe33bed8fbb612fe1a63 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base f357a37284313b0172a3bbf9cb13e8a58453e564, head 3c803650a653db048ce5c5018c8e2a6fc7b0805c; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121802. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 dbd43c134a5a2568e692fc246e055dc33b25c7ce483ca9591648c103691a10aa, and link-orders.txt).

The workload as the plan declares it: GET /unstaged on one worker of the same probe (1 after the port), the control for the two-worker workload: the same load of the watch word as each head read waits, and the same compare at each tick, on one serving thread. No connection reaches the mark. Ordinary class: no deliberate wait, pipelining or compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 53 of 53 | -0.17% | +0.49% | -0.37% | |
| aa-unstaged, labels swapped | | +0.18% | +0.38% | -0.48% | A/A: **resolved** |
| change-unstaged | 53 of 53 | -0.34% | +0.14% | -0.44% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.84% to +6.51% (standard deviation 1.93%); the change's: -4.04% to +4.75%.

- The margin, `unstaged`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -2.2e-1, p 0.124; Spearman's correlation with run order rho 0.019, p 0.894; zero inside -0.37% to +0.49%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.93%; Shapiro-Wilk p 0.016, Anderson-Darling p 0.034; models kept: smoothed
- +2% of total cycles is +9.55% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 36 of 53 (resolution: 36; margin: 36) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 36 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 36 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 34 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.17% | +0.49% | -0.37% | -4.84% to +6.51% | +0.18% | +0.38% | -0.48% |
| cycles, user | +0.25% | +1.30% | -1.35% | -18.56% to +21.18% | -0.06% | +1.37% | -1.18% |
| cycles, kernel | -0.18% | +0.06% | -0.32% | -1.80% to +4.28% | +0.18% | +0.32% | -0.05% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.09% to +0.05% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.23% | +1.37% | -0.64% | -9.24% to +10.50% | -0.21% | +0.65% | -1.34% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 53 | base-p27712 | base-p40592 | 30232 | 30566 | +1.11% | -0.58% to +3.14% | +3.94% | +0.40% | -0.01% | +0.21% |
| 4 | 7 | base-p35808 | base-p32464 | 30439 | 30548 | +0.36% | -4.25% to +1.30% | +1.30% | +0.00% | +0.00% | +2.62% |
| 5 | 49 | base-p17728 | base-p5696 | 30080 | 31764 | +6.51% | +1.66% to +48.37% | +17.04% | +4.28% | -0.03% | +9.49% |
| 8 | 40 | base-p32176 | base-p35664 | 30707 | 30050 | -2.44% | -3.85% to +2.40% | -6.80% | -1.25% | +0.05% | +1.09% |
| 9 | 25 | base-p11072 | base-p16224 | 30544 | 30397 | +0.63% | -2.57% to +1.73% | +1.87% | -1.80% | +0.05% | +4.28% |
| 12 | 32 | base-p16304 | base-p12080 | 30473 | 30741 | +0.89% | -2.15% to +6.44% | +4.92% | -0.07% | -0.00% | -0.93% |
| 13 | 1 | base-p320 | base-p22848 | 31183 | 31007 | -1.39% | -3.69% to +4.71% | -8.63% | +0.79% | -0.05% | -9.24% |
| 16 | 23 | base-p26592 | base-p37584 | 30213 | 30491 | +1.63% | -0.77% to +3.81% | +5.32% | +1.10% | +0.00% | -1.36% |
| 17 | 42 | base-p12560 | base-p9504 | 30945 | 30673 | -0.86% | -3.61% to +6.82% | -2.44% | -0.01% | -0.00% | -0.13% |
| 20 | 48 | base-p7088 | base-p19312 | 30765 | 30913 | +0.49% | -0.96% to +2.38% | -3.52% | +0.84% | -0.08% | +0.23% |
| 21 | 11 | base-p736 | base-p22496 | 30795 | 30460 | -1.19% | -4.18% to -0.79% | -3.28% | -1.28% | -0.00% | +0.91% |
| 24 | 6 | base-p21008 | base-p2192 | 30650 | 30113 | -1.25% | -4.64% to +1.66% | -5.05% | -0.21% | +0.00% | -4.30% |
| 25 | 45 | base-p11840 | base-p12848 | 30846 | 31024 | +0.59% | -2.59% to +4.04% | +1.19% | +0.06% | +0.01% | +2.82% |
| 28 | 35 | base-p11488 | base-p14400 | 30661 | 30879 | +0.12% | -3.11% to +11.55% | +0.25% | +0.57% | +0.01% | -3.25% |
| 29 | 22 | base-p15888 | base-p11408 | 30486 | 30552 | -0.30% | -1.81% to +6.12% | +1.23% | -0.32% | +0.01% | -0.13% |
| 32 | 33 | base-p26944 | base-p39424 | 30938 | 30505 | -1.47% | -4.42% to -0.37% | -5.34% | -0.36% | -0.00% | -1.15% |
| 33 | 47 | base-p33248 | base-p31856 | 30356 | 30410 | +1.30% | -3.48% to +4.16% | +0.08% | +1.08% | -0.00% | +0.18% |
| 36 | 18 | base-p5904 | base-p17280 | 30631 | 30686 | +1.03% | -4.34% to +3.37% | +2.57% | +0.63% | -0.00% | +2.72% |
| 37 | 30 | base-p31760 | base-p36528 | 30439 | 30251 | -0.25% | -1.86% to +2.74% | -0.46% | -0.19% | +0.00% | -3.72% |
| 40 | 21 | base-p1088 | base-p22096 | 30425 | 30966 | -0.17% | -0.95% to +5.22% | +2.44% | -0.38% | +0.00% | -5.62% |
| 41 | 24 | base-p37296 | base-p26896 | 30528 | 30126 | -1.82% | -3.26% to +3.18% | -4.26% | -1.17% | -0.05% | +0.93% |
| 44 | 39 | base-p17376 | base-p7248 | 30314 | 30016 | -1.22% | -2.54% to +1.40% | -2.34% | -0.71% | +0.02% | -0.97% |
| 45 | 4 | base-p40624 | base-p27648 | 31718 | 31335 | -1.20% | -6.71% to +23.69% | -2.72% | -0.77% | -0.00% | -3.47% |
| 48 | 26 | base-p21776 | base-p1440 | 30571 | 30488 | +1.23% | -2.39% to +1.55% | +3.50% | +0.72% | +0.00% | +0.59% |
| 49 | 31 | base-p1504 | base-p20528 | 29539 | 29908 | +0.86% | -1.06% to +4.02% | +3.55% | +0.36% | +0.00% | -0.99% |
| 52 | 46 | base-p22544 | base-p3376 | 31552 | 29920 | -4.84% | -9.55% to -3.20% | -18.56% | -0.84% | -0.00% | -7.93% |
| 53 | 51 | base-p2272 | base-p21632 | 30553 | 31528 | +2.56% | -0.83% to +7.24% | +11.47% | -0.30% | +0.03% | +6.78% |
| 56 | 17 | base-p36160 | base-p32064 | 30974 | 30860 | -0.37% | -0.89% to +0.12% | +0.37% | -0.82% | -0.01% | +3.50% |
| 57 | 13 | base-p26176 | base-p38000 | 30525 | 30621 | -0.12% | -1.52% to +2.41% | -1.35% | +0.26% | -0.00% | +2.21% |
| 60 | 9 | base-p20288 | base-p7008 | 30314 | 30181 | +0.03% | -2.21% to +3.26% | +1.51% | -0.14% | -0.00% | +1.37% |
| 61 | 34 | base-p37648 | base-p27008 | 31514 | 30386 | -3.48% | -5.45% to -0.95% | -10.26% | -1.56% | -0.06% | +0.67% |
| 64 | 3 | base-p25824 | base-p38336 | 30331 | 29797 | -0.95% | -3.11% to +2.76% | -4.42% | -0.04% | +0.00% | +2.13% |
| 65 | 36 | base-p22192 | base-p832 | 30267 | 30801 | +1.86% | +0.89% to +2.65% | +4.74% | +1.10% | -0.00% | +2.55% |
| 68 | 28 | base-p6320 | base-p16928 | 29938 | 30422 | +0.72% | -8.22% to +9.90% | +2.23% | +0.39% | +0.00% | +2.61% |
| 69 | 37 | base-p32832 | base-p29200 | 30593 | 31781 | +3.76% | -7.59% to +9.06% | +9.06% | +1.45% | +0.03% | -2.08% |
| 72 | 38 | base-p6672 | base-p16656 | 30318 | 29822 | -1.95% | -3.11% to +1.73% | -4.06% | -0.83% | +0.00% | +3.54% |
| 73 | 29 | base-p16960 | base-p6256 | 30152 | 30065 | -0.42% | -1.44% to +1.40% | -0.31% | -0.60% | -0.00% | +3.51% |
| 76 | 27 | base-p36576 | base-p31712 | 30326 | 30079 | -0.80% | -2.59% to +1.96% | -2.14% | -0.25% | +0.00% | +1.65% |
| 77 | 8 | base-p5552 | base-p17680 | 30646 | 30410 | -0.04% | -2.72% to +4.58% | +3.93% | -1.14% | +0.00% | -2.67% |
| 80 | 19 | base-p16608 | base-p6592 | 30447 | 30219 | -1.32% | -2.06% to +1.81% | -1.52% | -1.02% | +0.04% | +3.63% |
| 81 | 16 | base-p21424 | base-p1840 | 30488 | 31283 | +2.03% | -0.92% to +8.79% | +5.85% | +1.04% | +0.00% | -0.11% |
| 84 | 20 | base-p31408 | base-p32768 | 30601 | 30116 | -0.83% | -2.71% to +0.47% | -2.31% | -0.42% | +0.00% | +4.82% |
| 85 | 2 | base-p15120 | base-p12160 | 30785 | 30294 | -1.20% | -2.77% to +1.48% | -4.32% | -0.18% | -0.00% | -3.86% |
| 88 | 12 | base-p15536 | base-p11808 | 30735 | 31219 | +1.91% | -0.70% to +4.15% | +5.34% | +0.86% | -0.00% | +10.50% |
| 89 | 41 | base-p1856 | base-p23072 | 30509 | 30115 | -1.64% | -2.28% to +1.56% | -6.16% | -0.32% | +0.01% | -3.88% |
| 92 | 14 | base-p36880 | base-p27312 | 30702 | 30457 | -0.34% | -1.96% to +0.37% | -1.11% | -0.22% | +0.05% | -0.64% |
| 93 | 43 | base-p27360 | base-p37920 | 30444 | 30149 | -0.37% | -2.03% to +1.36% | +0.47% | -0.51% | +0.00% | -2.81% |
| 96 | 15 | base-p10720 | base-p12528 | 29824 | 30562 | +1.96% | -0.88% to +5.69% | +5.79% | +1.00% | -0.09% | +4.25% |
| 97 | 44 | base-p38064 | base-p25440 | 31193 | 30372 | -2.09% | -10.85% to +2.71% | -2.18% | -1.73% | -0.01% | -2.57% |
| 100 | 5 | base-p10304 | base-p12880 | 30637 | 30814 | +0.89% | -7.61% to +3.06% | -1.07% | +1.43% | -0.03% | -1.10% |
| 101 | 50 | base-p32528 | base-p34240 | 30683 | 30931 | +1.41% | -2.57% to +1.80% | +1.49% | +0.87% | +0.00% | -5.32% |
| 104 | 10 | base-p30992 | base-p33184 | 30592 | 32105 | +5.33% | +1.77% to +8.63% | +21.18% | +1.02% | +0.02% | +6.90% |
| 105 | 52 | base-p12976 | base-p16256 | 30075 | 30018 | -0.28% | -2.37% to +1.94% | +0.70% | -0.87% | -0.00% | +7.15% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.34% | +0.14% | -0.44% | -4.04% to +4.75% | +0.34% | +0.47% | -0.13% |
| cycles, user | -0.65% | +0.36% | -1.87% | -11.64% to +15.20% | +0.69% | +2.02% | -0.34% |
| cycles, kernel | +0.07% | +0.32% | -0.37% | -2.45% to +1.40% | -0.07% | +0.37% | -0.32% |
| instructions, user | +0.08% | +0.09% | +0.08% | +0.05% to +0.17% | -0.08% | -0.08% | -0.09% |
| L1 instruction-cache misses, user | +0.33% | +0.91% | -0.76% | -6.85% to +8.79% | -0.33% | +0.80% | -0.87% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 53 | base-p27712 | head-p27712 | 30455 | 31188 | +2.61% | -2.01% to +4.16% | +9.57% | +0.79% | +0.05% | +8.79% |
| 3 | 7 | base-p35808 | head-p35808 | 30437 | 30607 | +0.56% | -0.17% to +1.97% | +4.02% | +0.11% | +0.08% | +7.07% |
| 6 | 49 | base-p17728 | head-p17728 | 30179 | 30173 | +0.74% | -3.18% to +7.46% | -1.77% | +1.40% | +0.05% | +3.29% |
| 7 | 40 | base-p32176 | head-p32176 | 30590 | 30556 | -0.17% | -2.18% to +6.32% | -4.86% | +1.06% | +0.09% | -3.58% |
| 10 | 25 | base-p11072 | head-p11072 | 30104 | 30335 | +1.16% | -4.05% to +6.24% | +2.22% | +0.90% | +0.12% | -0.56% |
| 11 | 32 | base-p16304 | head-p16304 | 30618 | 30452 | -0.60% | -2.01% to +2.55% | +1.66% | -0.79% | +0.12% | +8.34% |
| 14 | 1 | base-p320 | head-p320 | 30912 | 30540 | -1.13% | -3.80% to +1.09% | -2.36% | +0.13% | +0.08% | -2.24% |
| 15 | 23 | base-p26592 | head-p26592 | 31106 | 30151 | -4.04% | -4.51% to +1.31% | -8.87% | -2.45% | +0.08% | -4.68% |
| 18 | 42 | base-p12560 | head-p12560 | 30464 | 30269 | -0.70% | -1.12% to -0.16% | -1.27% | -0.48% | +0.10% | -0.95% |
| 19 | 48 | base-p7088 | head-p7088 | 30905 | 30518 | -0.25% | -3.78% to +2.62% | -4.01% | +0.74% | +0.09% | -1.35% |
| 22 | 11 | base-p736 | head-p736 | 30911 | 30816 | -0.52% | -3.09% to +2.74% | -3.22% | +0.07% | +0.07% | +1.07% |
| 23 | 6 | base-p21008 | head-p21008 | 31108 | 31020 | -0.64% | -3.67% to +2.00% | -0.59% | -0.63% | +0.08% | +0.65% |
| 26 | 45 | base-p11840 | head-p11840 | 30871 | 31056 | -0.17% | -2.53% to +2.64% | -2.42% | +0.67% | +0.08% | +5.90% |
| 27 | 35 | base-p11488 | head-p11488 | 30549 | 30477 | +1.05% | -4.78% to +1.86% | +1.51% | +0.74% | +0.08% | -2.21% |
| 30 | 22 | base-p15888 | head-p15888 | 31008 | 30369 | -1.20% | -5.97% to +3.59% | -3.11% | -0.70% | +0.07% | -2.95% |
| 31 | 33 | base-p26944 | head-p26944 | 30608 | 30567 | -0.37% | -1.78% to +2.41% | +0.34% | -0.44% | +0.08% | +0.95% |
| 34 | 47 | base-p33248 | head-p33248 | 30764 | 29644 | -2.85% | -5.08% to +1.72% | -11.39% | -0.44% | +0.13% | -0.07% |
| 35 | 18 | base-p5904 | head-p5904 | 30547 | 30901 | +1.23% | +0.12% to +2.11% | +4.96% | +0.32% | +0.07% | +5.61% |
| 38 | 30 | base-p31760 | head-p31760 | 31230 | 31006 | -0.11% | -4.65% to +1.29% | -2.10% | -0.66% | +0.09% | +5.07% |
| 39 | 21 | base-p1088 | head-p1088 | 30434 | 30224 | -0.39% | -2.65% to +0.50% | -4.14% | -0.01% | +0.11% | -6.85% |
| 42 | 24 | base-p37296 | head-p37296 | 31420 | 30258 | -3.25% | -7.15% to +0.49% | -11.64% | -0.86% | +0.08% | -5.10% |
| 43 | 39 | base-p17376 | head-p17376 | 30368 | 30351 | -0.43% | -1.76% to +1.07% | +0.33% | -0.63% | +0.09% | +0.33% |
| 46 | 4 | base-p40624 | head-p40624 | 31072 | 30197 | -1.64% | -11.52% to -1.27% | -5.44% | -0.83% | +0.08% | -0.76% |
| 47 | 26 | base-p21776 | head-p21776 | 30212 | 30830 | +1.53% | +0.38% to +3.42% | +4.47% | +1.11% | +0.08% | +3.01% |
| 50 | 31 | base-p1504 | head-p1504 | 30284 | 29843 | -0.46% | -1.78% to +1.48% | +2.65% | -0.73% | +0.09% | -3.38% |
| 51 | 46 | base-p22544 | head-p22544 | 30596 | 30972 | +0.99% | -3.60% to +4.29% | -0.45% | +1.40% | +0.11% | -1.11% |
| 54 | 51 | base-p2272 | head-p2272 | 30655 | 30255 | -0.70% | -2.65% to -0.45% | -1.40% | -1.00% | +0.09% | +0.57% |
| 55 | 17 | base-p36160 | head-p36160 | 30280 | 30708 | +1.37% | -0.76% to +3.74% | +8.19% | +0.49% | +0.09% | +7.97% |
| 58 | 13 | base-p26176 | head-p26176 | 30435 | 30374 | -0.34% | -2.06% to +0.68% | -4.55% | +0.77% | +0.17% | -0.06% |
| 59 | 9 | base-p20288 | head-p20288 | 30496 | 29951 | -2.04% | -12.02% to +1.61% | -3.96% | -1.54% | +0.09% | -3.04% |
| 62 | 34 | base-p37648 | head-p37648 | 30769 | 30642 | +0.15% | -3.16% to +6.02% | +1.11% | +1.09% | +0.08% | +5.73% |
| 63 | 3 | base-p25824 | head-p25824 | 30224 | 30375 | +1.04% | -1.05% to +3.13% | +2.25% | +0.67% | +0.08% | +1.91% |
| 66 | 36 | base-p22192 | head-p22192 | 30211 | 29987 | -0.80% | -1.55% to +0.96% | -2.57% | -0.53% | +0.13% | +1.06% |
| 67 | 28 | base-p6320 | head-p6320 | 29764 | 29723 | +0.56% | -0.79% to +2.90% | +1.96% | +0.32% | +0.08% | +0.91% |
| 70 | 37 | base-p32832 | head-p32832 | 31849 | 32533 | +2.16% | -0.82% to +10.86% | +10.24% | +0.00% | +0.11% | +4.35% |
| 71 | 38 | base-p6672 | head-p6672 | 31128 | 32559 | +4.75% | +0.49% to +6.25% | +15.20% | +0.96% | +0.12% | +7.95% |
| 74 | 29 | base-p16960 | head-p16960 | 30635 | 29913 | -1.93% | -4.68% to +1.26% | -5.76% | -1.11% | +0.05% | -2.99% |
| 75 | 27 | base-p36576 | head-p36576 | 30192 | 30055 | -0.36% | -7.27% to +7.32% | -1.67% | +0.39% | +0.08% | -1.85% |
| 78 | 8 | base-p5552 | head-p5552 | 30125 | 30135 | -0.19% | -1.46% to +1.55% | -1.98% | -0.03% | +0.08% | -4.23% |
| 79 | 19 | base-p16608 | head-p16608 | 30345 | 30505 | +0.66% | -4.42% to +2.91% | +2.87% | +0.12% | +0.08% | +0.22% |
| 82 | 16 | base-p21424 | head-p21424 | 30875 | 30682 | -0.44% | -2.49% to +0.36% | -3.66% | +0.47% | +0.09% | +0.50% |
| 83 | 20 | base-p31408 | head-p31408 | 30516 | 30611 | +1.34% | -2.43% to +2.35% | +5.06% | +0.36% | +0.08% | -2.97% |
| 86 | 2 | base-p15120 | head-p15120 | 30692 | 30161 | -1.93% | -4.21% to +2.37% | -4.00% | -1.33% | +0.08% | -0.99% |
| 87 | 12 | base-p15536 | head-p15536 | 30463 | 30258 | -0.90% | -1.87% to -0.23% | -1.87% | -0.81% | +0.08% | +0.67% |
| 90 | 41 | base-p1856 | head-p1856 | 29934 | 30170 | +1.79% | -0.87% to +3.80% | +3.26% | +0.84% | +0.12% | +0.33% |
| 91 | 14 | base-p36880 | head-p36880 | 30690 | 30449 | -1.27% | -2.98% to +2.16% | +0.36% | -0.49% | +0.09% | -5.01% |
| 94 | 43 | base-p27360 | head-p27360 | 30087 | 30473 | +0.59% | -0.61% to +3.32% | +5.54% | -0.15% | +0.09% | +1.51% |
| 95 | 15 | base-p10720 | head-p10720 | 29615 | 30368 | +3.18% | +0.42% to +3.92% | +9.33% | +1.25% | +0.08% | +3.98% |
| 98 | 44 | base-p38064 | head-p38064 | 30015 | 30312 | +0.99% | -2.90% to +2.84% | +4.36% | +0.15% | +0.08% | +4.21% |
| 99 | 5 | base-p10304 | head-p10304 | 30641 | 30487 | -1.25% | -2.45% to +3.33% | -4.13% | -0.31% | +0.08% | -3.07% |
| 102 | 50 | base-p32528 | head-p32528 | 30031 | 30286 | +0.14% | -1.16% to +2.82% | -1.26% | +0.41% | +0.09% | -3.72% |
| 103 | 10 | base-p30992 | head-p30992 | 30551 | 30364 | -0.44% | -3.27% to +9.42% | -0.65% | -0.38% | +0.08% | +1.62% |
| 106 | 52 | base-p12976 | head-p12976 | 30406 | 30200 | -0.67% | -2.00% to +1.91% | -0.46% | -0.37% | +0.13% | +0.63% |

## Code aligned beyond 16 bytes

`base`: 4121 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3817), 0 aligned beyond 16 bytes.

`head`: 4127 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3823), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

