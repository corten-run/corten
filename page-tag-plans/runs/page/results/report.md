# page-tag-page: `page` across placements, the gated run

Run sealed-v2-9d4fa481-113c-45cb-90d6-df5e786603ec, plan sha256 b294657a4ec332452fcff1712bbb3f953fd42469a3fcbccd0955fa0e32afcd4c, inputs sha256 a19a49b82029d42fd44ad7b4c27c6f962d7fac880179014a03348b22cd94050f (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 42292a84c1a119fad434e5fc0660c6e82065c2d2, head 24694bf9e6a1589e1ad701eb102f559c48c6d94d; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123101. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 d1df630c5f2615fb469cecccaf1872813be59488979f28a30093ee20bd25aa56, and link-orders.txt).

The workload as the plan declares it: GET /same with a browser's headers: one HTML document of about 11 KB, the same for every request, which both sides tag and compress with zstd each time. The head folds it for its tag under a key of 1,040 bytes that the base does not have (kind 3). Margin only: no reduction in cycles is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no Brotli.

Replay checked the original two-start GET mask proof.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-page, as recorded | 53 of 53 | -0.27% | +0.60% | -0.74% | |
| aa-page, labels swapped | | +0.27% | +0.74% | -0.60% | A/A: **resolved** |
| change-page | 53 of 53 | -4.00% | -3.68% | -4.60% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.91% to +3.00% (standard deviation 1.47%); the change's: -7.97% to -1.62%.

- The margin, `page`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -2.0e-1, p 0.188; Spearman's correlation with run order rho -2.1e-1, p 0.121; zero inside -0.74% to +0.60%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.47%; Shapiro-Wilk p 0.325, Anderson-Darling p 0.213; models kept: normal and smoothed
- +2% of total cycles is +2.51% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 35 of 53 (resolution: 35; margin: 35) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 35 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 35 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 33 | yes | no |

## aa-page: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.27% | +0.60% | -0.74% | -2.91% to +3.00% | +0.27% | +0.74% | -0.60% |
| cycles, user | -0.16% | +0.75% | -0.95% | -3.44% to +3.57% | +0.16% | +0.96% | -0.75% |
| cycles, kernel | -0.13% | +0.03% | -0.42% | -1.95% to +1.59% | +0.13% | +0.43% | -0.02% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.03% to +0.04% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.10% | +1.02% | -0.76% | -7.37% to +6.11% | +0.10% | +0.77% | -1.00% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 40 | base-p32176 | base-p35664 | 118855 | 120699 | +1.58% | +0.23% to +2.23% | +1.70% | +0.92% | -0.00% | +0.21% |
| 4 | 9 | base-p20288 | base-p7008 | 118488 | 119533 | +0.57% | +0.21% to +2.23% | +0.99% | -1.06% | +0.04% | -1.19% |
| 5 | 25 | base-p11072 | base-p16224 | 117331 | 119258 | +1.60% | +1.09% to +3.91% | +2.55% | -0.78% | +0.01% | -2.68% |
| 8 | 3 | base-p25824 | base-p38336 | 119861 | 120229 | +0.04% | -0.49% to +1.16% | +0.48% | -1.38% | +0.03% | -4.22% |
| 9 | 23 | base-p26592 | base-p37584 | 120749 | 121345 | +0.43% | +0.19% to +2.09% | +1.19% | -1.88% | +0.00% | +1.30% |
| 12 | 7 | base-p35808 | base-p32464 | 119541 | 118197 | -0.74% | -1.36% to -0.39% | -0.95% | -0.16% | -0.01% | +1.43% |
| 13 | 14 | base-p36880 | base-p27312 | 118827 | 120995 | +1.85% | +1.27% to +2.76% | +2.37% | -0.92% | +0.03% | +1.51% |
| 16 | 31 | base-p1504 | base-p20528 | 120549 | 118745 | -1.50% | -2.08% to -0.34% | -2.17% | +1.10% | +0.04% | +3.42% |
| 17 | 42 | base-p12560 | base-p9504 | 119133 | 120347 | +1.14% | -0.73% to +2.26% | +1.35% | +0.34% | +0.02% | +1.45% |
| 20 | 39 | base-p17376 | base-p7248 | 120824 | 119938 | -0.92% | -1.18% to +2.68% | -1.31% | +0.97% | -0.03% | -7.37% |
| 21 | 6 | base-p21008 | base-p2192 | 120201 | 120939 | +0.58% | -0.53% to +1.90% | +0.54% | -0.06% | -0.00% | -2.07% |
| 24 | 22 | base-p15888 | base-p11408 | 119641 | 122320 | +2.16% | +2.13% to +3.32% | +2.81% | -0.36% | +0.00% | -4.92% |
| 25 | 29 | base-p16960 | base-p6256 | 121615 | 120584 | -0.80% | -1.06% to -0.41% | -0.67% | -1.19% | -0.01% | -0.86% |
| 28 | 1 | base-p320 | base-p22848 | 120961 | 119805 | -0.96% | -3.07% to +1.25% | -1.00% | -0.78% | -0.02% | +4.54% |
| 29 | 15 | base-p10720 | base-p12528 | 121039 | 120378 | -0.66% | -2.13% to -0.06% | -0.98% | -0.78% | +0.01% | +0.92% |
| 32 | 20 | base-p31408 | base-p32768 | 118569 | 121318 | +2.69% | +1.57% to +3.96% | +3.10% | -0.12% | +0.01% | +2.03% |
| 33 | 16 | base-p21424 | base-p1840 | 119308 | 121540 | +1.57% | +0.58% to +2.07% | +1.87% | -0.38% | +0.00% | +3.13% |
| 36 | 2 | base-p15120 | base-p12160 | 121091 | 120191 | -0.94% | -1.96% to +0.22% | -1.03% | -0.46% | +0.00% | +1.60% |
| 37 | 53 | base-p27712 | base-p40592 | 120251 | 119374 | -0.66% | -1.62% to +1.11% | -0.63% | -0.78% | -0.01% | -1.51% |
| 40 | 34 | base-p37648 | base-p27008 | 119504 | 120288 | +0.74% | -0.44% to +1.73% | +1.34% | -0.58% | -0.00% | -0.69% |
| 41 | 4 | base-p40624 | base-p27648 | 123032 | 119324 | -2.91% | -4.11% to -2.52% | -3.44% | -0.66% | +0.00% | -3.33% |
| 44 | 47 | base-p33248 | base-p31856 | 121780 | 120491 | -1.24% | -1.59% to -0.34% | -1.36% | -0.48% | -0.01% | -1.55% |
| 45 | 5 | base-p10304 | base-p12880 | 119145 | 120668 | +0.92% | -0.13% to +1.63% | +1.63% | -1.95% | -0.01% | -0.98% |
| 48 | 33 | base-p26944 | base-p39424 | 120704 | 119941 | -0.65% | -1.20% to +1.15% | -1.55% | +1.59% | +0.00% | +6.11% |
| 49 | 43 | base-p27360 | base-p37920 | 120447 | 121660 | +0.65% | -0.21% to +2.13% | +0.48% | +1.31% | +0.00% | +4.09% |
| 52 | 17 | base-p36160 | base-p32064 | 122995 | 119992 | -2.53% | -3.14% to -0.89% | -3.12% | +0.01% | -0.01% | -4.08% |
| 53 | 36 | base-p22192 | base-p832 | 120057 | 120917 | +0.81% | -0.27% to +1.85% | +0.87% | +0.66% | +0.00% | -1.10% |
| 56 | 38 | base-p6672 | base-p16656 | 120325 | 119112 | -1.09% | -2.75% to +5.66% | -1.59% | +0.88% | +0.01% | -3.96% |
| 57 | 48 | base-p7088 | base-p19312 | 118331 | 119931 | +1.35% | -0.16% to +2.73% | +1.97% | -0.02% | -0.01% | +1.02% |
| 60 | 32 | base-p16304 | base-p12080 | 120837 | 120117 | -0.81% | -1.04% to +0.40% | -1.08% | +0.27% | -0.01% | +3.11% |
| 61 | 18 | base-p5904 | base-p17280 | 118632 | 119408 | +0.60% | -1.59% to +1.47% | +0.75% | +0.03% | -0.01% | -1.22% |
| 64 | 41 | base-p1856 | base-p23072 | 120365 | 119776 | -0.13% | -1.20% to +0.38% | -0.04% | -0.42% | +0.03% | -0.07% |
| 65 | 28 | base-p6320 | base-p16928 | 119081 | 117748 | -1.46% | -2.42% to -0.37% | -1.39% | -1.57% | -0.01% | +0.17% |
| 68 | 50 | base-p32528 | base-p34240 | 120173 | 118178 | -1.45% | -2.94% to +5.73% | -1.90% | +0.32% | +0.00% | -4.26% |
| 69 | 45 | base-p11840 | base-p12848 | 121651 | 121321 | -0.27% | -1.41% to +1.69% | -0.16% | -0.71% | +0.03% | +1.97% |
| 72 | 13 | base-p26176 | base-p38000 | 122212 | 119784 | -1.99% | -2.88% to -0.95% | -2.51% | +0.01% | -0.01% | -0.76% |
| 73 | 49 | base-p17728 | base-p5696 | 120513 | 121959 | +1.33% | +0.37% to +1.55% | +1.27% | +0.51% | -0.02% | -0.65% |
| 76 | 8 | base-p5552 | base-p17680 | 121115 | 122205 | +0.90% | -0.17% to +1.63% | +0.92% | +0.83% | -0.00% | +1.55% |
| 77 | 46 | base-p22544 | base-p3376 | 121124 | 117904 | -2.41% | -2.99% to -1.97% | -2.92% | -0.42% | -0.00% | +1.24% |
| 80 | 19 | base-p16608 | base-p6592 | 119514 | 117313 | -2.04% | -2.45% to -1.15% | -2.48% | +0.45% | +0.02% | -4.24% |
| 81 | 27 | base-p36576 | base-p31712 | 119826 | 121411 | +1.10% | +0.81% to +1.81% | +1.32% | +0.88% | +0.01% | +1.18% |
| 84 | 26 | base-p21776 | base-p1440 | 118698 | 122067 | +3.00% | +1.33% to +3.98% | +3.57% | +0.63% | +0.01% | +2.46% |
| 85 | 10 | base-p30992 | base-p33184 | 120825 | 117504 | -2.73% | -4.63% to -2.16% | -3.30% | -0.62% | +0.01% | -0.10% |
| 88 | 24 | base-p37296 | base-p26896 | 119682 | 120036 | +0.80% | -0.54% to +2.61% | +1.01% | +0.48% | -0.03% | -1.38% |
| 89 | 52 | base-p12976 | base-p16256 | 118531 | 117840 | -0.58% | -2.06% to +0.49% | -0.67% | -0.24% | +0.02% | -0.20% |
| 92 | 12 | base-p15536 | base-p11808 | 119515 | 119052 | -0.48% | -1.48% to +0.94% | -0.31% | -1.11% | -0.02% | +1.06% |
| 93 | 21 | base-p1088 | base-p22096 | 117234 | 118889 | +1.63% | +0.56% to +1.87% | +1.99% | -0.13% | -0.02% | +0.68% |
| 96 | 35 | base-p11488 | base-p14400 | 121261 | 119176 | -1.78% | -2.43% to -0.70% | -2.46% | +0.47% | +0.00% | +1.48% |
| 97 | 30 | base-p31760 | base-p36528 | 120221 | 120941 | +0.61% | -0.80% to +1.32% | +0.64% | +0.49% | -0.00% | -0.58% |
| 100 | 11 | base-p736 | base-p22496 | 121279 | 120595 | -0.85% | -1.84% to -0.02% | -0.58% | -1.50% | +0.00% | -1.37% |
| 101 | 37 | base-p32832 | base-p29200 | 120508 | 121643 | +1.16% | +0.15% to +1.56% | +1.37% | +0.34% | +0.02% | +2.19% |
| 104 | 44 | base-p38064 | base-p25440 | 120111 | 117735 | -2.25% | -2.35% to -1.30% | -3.09% | +1.22% | -0.01% | -0.48% |
| 105 | 51 | base-p2272 | base-p21632 | 121430 | 118319 | -2.16% | -3.32% to -1.94% | -2.74% | -0.60% | -0.00% | -1.84% |

## change-page: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -4.00% | -3.68% | -4.60% | -7.97% to -1.62% | +4.17% | +4.82% | +3.82% |
| cycles, user | -5.10% | -4.63% | -5.87% | -10.12% to -1.90% | +5.38% | +6.23% | +4.86% |
| cycles, kernel | -0.07% | +0.28% | -0.37% | -2.21% to +1.55% | +0.07% | +0.38% | -0.28% |
| instructions, user | -5.84% | -5.84% | -5.84% | -5.89% to -5.82% | +6.20% | +6.21% | +6.20% |
| L1 instruction-cache misses, user | +0.70% | +1.79% | -0.62% | -6.78% to +5.59% | -0.67% | +0.63% | -1.73% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 40 | base-p32176 | head-p32176 | 117952 | 113823 | -3.50% | -6.73% to -1.91% | -4.24% | -0.65% | -5.83% | +4.86% |
| 3 | 9 | base-p20288 | head-p20288 | 118895 | 113504 | -4.53% | -5.98% to -4.33% | -5.87% | -0.07% | -5.89% | +2.14% |
| 6 | 25 | base-p11072 | head-p11072 | 117288 | 114103 | -2.51% | -3.19% to -0.19% | -3.54% | +1.40% | -5.83% | -3.43% |
| 7 | 3 | base-p25824 | head-p25824 | 119295 | 115157 | -3.39% | -4.63% to -3.12% | -4.52% | +0.98% | -5.84% | -1.45% |
| 10 | 23 | base-p26592 | head-p26592 | 120039 | 116283 | -3.47% | -4.14% to -2.21% | -4.63% | +0.91% | -5.86% | +1.26% |
| 11 | 7 | base-p35808 | head-p35808 | 119558 | 115086 | -3.98% | -4.27% to -3.58% | -4.90% | -1.10% | -5.84% | +0.08% |
| 14 | 14 | base-p36880 | head-p36880 | 119813 | 116065 | -3.18% | -5.80% to -1.38% | -3.87% | +0.17% | -5.84% | +4.44% |
| 15 | 31 | base-p1504 | head-p1504 | 120597 | 115424 | -4.29% | -4.35% to -4.10% | -5.47% | +0.49% | -5.88% | +3.99% |
| 18 | 42 | base-p12560 | head-p12560 | 120055 | 114000 | -4.88% | -6.47% to -3.80% | -5.90% | -0.95% | -5.83% | +5.59% |
| 19 | 39 | base-p17376 | head-p17376 | 120410 | 115632 | -4.31% | -4.73% to -3.88% | -5.60% | +1.05% | -5.84% | -5.72% |
| 22 | 6 | base-p21008 | head-p21008 | 120399 | 116591 | -3.51% | -3.70% to -2.36% | -4.15% | +0.53% | -5.86% | +1.94% |
| 23 | 22 | base-p15888 | head-p15888 | 119035 | 114918 | -3.75% | -4.86% to -3.28% | -4.82% | +0.43% | -5.84% | -3.06% |
| 26 | 29 | base-p16960 | head-p16960 | 120824 | 116143 | -3.94% | -5.39% to -3.84% | -5.10% | -1.29% | -5.82% | +1.12% |
| 27 | 1 | base-p320 | head-p320 | 121005 | 113328 | -6.87% | -8.55% to -4.29% | -8.34% | -1.12% | -5.82% | +2.82% |
| 30 | 15 | base-p10720 | head-p10720 | 121983 | 114933 | -5.16% | -7.86% to -4.53% | -6.72% | +0.20% | -5.85% | +3.57% |
| 31 | 20 | base-p31408 | head-p31408 | 119321 | 114700 | -4.00% | -6.28% to -2.54% | -5.13% | +0.35% | -5.87% | +3.20% |
| 34 | 16 | base-p21424 | head-p21424 | 119852 | 117147 | -2.37% | -2.56% to -1.63% | -2.58% | +0.47% | -5.85% | +2.87% |
| 35 | 2 | base-p15120 | head-p15120 | 120164 | 114379 | -4.89% | -5.52% to -4.33% | -6.10% | -0.24% | -5.82% | -1.25% |
| 38 | 53 | base-p27712 | head-p27712 | 120371 | 115956 | -3.99% | -4.27% to -2.69% | -4.99% | -0.09% | -5.84% | +0.44% |
| 39 | 34 | base-p37648 | head-p37648 | 119538 | 112646 | -5.72% | -6.09% to -5.37% | -7.04% | -1.22% | -5.85% | +2.65% |
| 42 | 4 | base-p40624 | head-p40624 | 121898 | 112313 | -7.97% | -8.62% to -6.58% | -10.12% | +0.77% | -5.83% | +0.00% |
| 43 | 47 | base-p33248 | head-p33248 | 121775 | 114478 | -5.99% | -6.39% to -5.46% | -7.58% | +0.36% | -5.83% | -2.62% |
| 46 | 5 | base-p10304 | head-p10304 | 118682 | 116019 | -2.24% | -2.44% to -1.37% | -2.63% | -0.52% | -5.86% | -2.04% |
| 47 | 33 | base-p26944 | head-p26944 | 121045 | 116358 | -3.48% | -4.19% to -2.82% | -4.56% | +0.91% | -5.88% | +3.72% |
| 50 | 43 | base-p27360 | head-p27360 | 120608 | 117215 | -2.81% | -5.03% to -2.16% | -3.61% | +0.28% | -5.84% | +5.15% |
| 51 | 17 | base-p36160 | head-p36160 | 122288 | 115400 | -6.18% | -8.57% to -4.41% | -7.15% | -2.21% | -5.84% | -0.62% |
| 54 | 36 | base-p22192 | head-p22192 | 118861 | 114679 | -3.72% | -4.18% to -2.91% | -4.64% | -0.45% | -5.85% | +4.46% |
| 55 | 38 | base-p6672 | head-p6672 | 119869 | 114785 | -4.24% | -5.30% to -3.20% | -5.36% | +0.14% | -5.82% | -2.04% |
| 58 | 48 | base-p7088 | head-p7088 | 118526 | 116750 | -1.62% | -1.96% to -1.42% | -1.90% | +0.11% | -5.82% | +1.50% |
| 59 | 32 | base-p16304 | head-p16304 | 121066 | 114719 | -5.20% | -5.90% to -4.53% | -6.86% | +0.99% | -5.84% | +3.27% |
| 62 | 18 | base-p5904 | head-p5904 | 118979 | 115853 | -2.55% | -3.79% to -2.21% | -3.25% | +0.28% | -5.84% | -1.45% |
| 63 | 41 | base-p1856 | head-p1856 | 120011 | 115978 | -3.36% | -4.08% to -2.88% | -4.30% | +0.85% | -5.86% | +1.63% |
| 66 | 28 | base-p6320 | head-p6320 | 118948 | 113984 | -4.17% | -4.69% to -2.77% | -4.92% | -1.02% | -5.88% | -2.85% |
| 67 | 50 | base-p32528 | head-p32528 | 120448 | 112943 | -6.40% | -7.16% to -5.17% | -7.93% | -0.12% | -5.87% | -2.51% |
| 70 | 45 | base-p11840 | head-p11840 | 121431 | 113950 | -5.81% | -6.78% to -4.73% | -7.15% | -1.47% | -5.82% | -1.50% |
| 71 | 13 | base-p26176 | head-p26176 | 121845 | 114405 | -6.06% | -8.04% to -5.94% | -7.26% | -1.55% | -5.84% | -2.86% |
| 74 | 49 | base-p17728 | head-p17728 | 120096 | 116059 | -3.45% | -4.18% to -1.76% | -4.19% | -0.51% | -5.83% | +1.66% |
| 75 | 8 | base-p5552 | head-p5552 | 121311 | 114535 | -5.87% | -7.36% to -4.06% | -6.93% | -1.21% | -5.84% | -0.67% |
| 78 | 46 | base-p22544 | head-p22544 | 121699 | 114130 | -6.15% | -6.74% to -5.61% | -7.30% | -0.79% | -5.83% | +2.72% |
| 79 | 19 | base-p16608 | head-p16608 | 118838 | 116618 | -2.09% | -3.05% to -1.35% | -2.55% | -0.19% | -5.84% | +2.66% |
| 82 | 27 | base-p36576 | head-p36576 | 119678 | 113140 | -5.44% | -5.49% to -5.32% | -7.02% | +0.61% | -5.84% | -0.66% |
| 83 | 26 | base-p21776 | head-p21776 | 119021 | 116219 | -2.84% | -4.63% to -2.33% | -3.84% | +1.00% | -5.85% | -0.86% |
| 86 | 10 | base-p30992 | head-p30992 | 122012 | 113329 | -7.11% | -8.74% to -6.65% | -8.45% | -1.60% | -5.86% | -0.56% |
| 87 | 24 | base-p37296 | head-p37296 | 119395 | 115633 | -3.06% | -3.26% to -1.84% | -3.35% | -1.34% | -5.84% | -4.74% |
| 90 | 52 | base-p12976 | head-p12976 | 118784 | 114418 | -3.68% | -3.93% to -3.49% | -4.57% | -0.37% | -5.84% | -1.23% |
| 91 | 12 | base-p15536 | head-p15536 | 118411 | 115331 | -2.58% | -3.22% to -2.07% | -3.22% | -0.27% | -5.84% | +1.79% |
| 94 | 21 | base-p1088 | head-p1088 | 116205 | 114384 | -1.96% | -3.06% to +0.14% | -2.60% | +0.41% | -5.84% | +4.30% |
| 95 | 35 | base-p11488 | head-p11488 | 122642 | 113004 | -7.72% | -9.47% to -6.22% | -9.56% | -0.45% | -5.85% | +2.27% |
| 98 | 30 | base-p31760 | head-p31760 | 120425 | 114293 | -5.09% | -5.96% to +1.43% | -6.80% | +1.55% | -5.84% | +2.06% |
| 99 | 11 | base-p736 | head-p736 | 121228 | 112943 | -6.53% | -7.18% to -6.18% | -7.65% | -1.81% | -5.83% | -6.78% |
| 102 | 37 | base-p32832 | head-p32832 | 120209 | 116205 | -3.23% | -4.42% to -2.39% | -4.06% | +0.02% | -5.85% | +0.70% |
| 103 | 44 | base-p38064 | head-p38064 | 120524 | 114587 | -4.60% | -5.13% to -4.46% | -5.51% | -0.69% | -5.85% | -0.55% |
| 106 | 51 | base-p2272 | head-p2272 | 121214 | 113523 | -6.28% | -7.51% to -4.86% | -7.95% | +0.35% | -5.83% | -1.88% |

## Code aligned beyond 16 bytes

`base`: 4427 input sections in `.text` (by alignment: 1: 167, 4: 103, 8: 48, 16: 4109), 0 aligned beyond 16 bytes.

`head`: 4436 input sections in `.text` (by alignment: 1: 167, 4: 103, 8: 48, 16: 4118), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

