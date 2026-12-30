# page-repeat-short: `short` across placements, the gated run

Run sealed-v2-800e5f4d-cc8c-48f9-bff0-169d2e9f2ae2, plan sha256 4e854f3ce895095fe6e56dcd05f22b42a9d22c0e48799377645fb921080efcc0, inputs sha256 a19a49b82029d42fd44ad7b4c27c6f962d7fac880179014a03348b22cd94050f (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base fed3278badde2d937edcc40121db2b298ed7909e, head 26bd4f91ebcf23887c4bba68662fea9559fa7737; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123004. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 2b177423bc23c8278c44e811c87ebc99a3fe8fc0a1ea3440ef3673d1d1d5ddc2, and link-orders.txt).

The workload as the plan declares it: GET /short with no coding offered: a two-byte text through the same stages. It reads the app's shared settings, a structure one field larger on the head, and nothing else of the change (kind 3). Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no Brotli.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-short, as recorded | 53 of 53 | -0.17% | +0.29% | -0.49% | |
| aa-short, labels swapped | | +0.20% | +0.49% | -0.28% | A/A: **resolved** |
| change-short | 53 of 53 | +0.04% | +0.22% | -0.29% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.62% to +3.05% (standard deviation 1.33%); the change's: -4.02% to +2.95%.

- The margin, `short`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -9.8e-2, p 0.557; Spearman's correlation with run order rho 0.083, p 0.552; zero inside -0.49% to +0.29%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.33%; Shapiro-Wilk p 0.829, Anderson-Darling p 0.591; models kept: normal and smoothed
- +2% of total cycles is +7.67% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 39 of 53 (resolution: 38; margin: 39) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 35 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 38 | yes | no |
| Change: margin | 33rd value `< 0.02` | 39 | yes | yes |

## aa-short: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.17% | +0.29% | -0.49% | -3.62% to +3.05% | +0.20% | +0.49% | -0.28% |
| cycles, user | -0.18% | +0.71% | -0.84% | -8.63% to +9.94% | +0.21% | +0.85% | -0.66% |
| cycles, kernel | -0.08% | +0.06% | -0.35% | -1.84% to +1.62% | +0.09% | +0.35% | -0.06% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.01% to +0.02% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.49% | +0.92% | -1.52% | -9.98% to +8.32% | +0.54% | +1.57% | -0.90% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 41 | base-p1856 | base-p23072 | 34296 | 33705 | -2.15% | -3.63% to -0.92% | -4.66% | -1.25% | -0.00% | +0.89% |
| 4 | 33 | base-p26944 | base-p39424 | 33442 | 33714 | +1.03% | -0.04% to +2.25% | +5.80% | -0.43% | +0.00% | -1.52% |
| 5 | 36 | base-p22192 | base-p832 | 33400 | 34741 | +3.05% | +1.90% to +6.73% | +9.94% | +1.25% | +0.00% | +8.32% |
| 8 | 39 | base-p17376 | base-p7248 | 34202 | 34580 | +0.59% | -2.04% to +1.67% | -0.62% | +1.43% | +0.00% | -1.54% |
| 9 | 42 | base-p12560 | base-p9504 | 33866 | 34140 | +0.75% | -1.13% to +3.48% | -0.84% | +1.32% | +0.00% | +4.19% |
| 12 | 30 | base-p31760 | base-p36528 | 34060 | 34138 | +0.14% | -1.95% to +3.69% | +1.68% | -0.34% | -0.00% | +2.34% |
| 13 | 18 | base-p5904 | base-p17280 | 33838 | 33978 | +0.58% | -1.37% to +1.33% | -0.80% | +0.35% | -0.00% | -4.75% |
| 16 | 25 | base-p11072 | base-p16224 | 34245 | 33197 | -3.62% | -5.14% to -1.74% | -8.63% | -1.27% | -0.00% | -7.24% |
| 17 | 19 | base-p16608 | base-p6592 | 33907 | 33874 | -0.11% | -1.76% to -0.06% | +0.64% | -0.64% | -0.00% | +7.17% |
| 20 | 20 | base-p31408 | base-p32768 | 34309 | 33810 | -2.03% | -3.10% to +0.96% | -4.13% | -1.14% | -0.00% | +6.39% |
| 21 | 13 | base-p26176 | base-p38000 | 34346 | 34345 | -0.57% | -1.87% to +1.09% | -1.37% | -0.28% | -0.00% | +1.05% |
| 24 | 3 | base-p25824 | base-p38336 | 33877 | 33975 | -0.55% | -2.41% to +1.78% | -0.26% | -0.64% | -0.00% | -4.09% |
| 25 | 7 | base-p35808 | base-p32464 | 34225 | 33844 | -1.11% | -3.87% to +0.65% | -4.63% | -0.54% | -0.00% | +1.91% |
| 28 | 14 | base-p36880 | base-p27312 | 34683 | 33836 | -2.49% | -3.39% to -0.84% | -4.87% | -1.84% | -0.00% | -9.98% |
| 29 | 21 | base-p1088 | base-p22096 | 34196 | 34307 | +0.50% | -1.56% to +2.33% | +1.05% | +0.33% | -0.00% | +3.12% |
| 32 | 44 | base-p38064 | base-p25440 | 33720 | 34383 | +1.07% | +0.28% to +3.84% | +3.65% | +0.42% | +0.01% | -0.65% |
| 33 | 45 | base-p11840 | base-p12848 | 34279 | 34152 | -0.25% | -1.10% to +1.72% | +0.62% | +0.03% | -0.00% | +0.92% |
| 36 | 50 | base-p32528 | base-p34240 | 33103 | 33974 | +2.19% | -0.43% to +8.39% | +7.81% | +0.39% | +0.00% | +2.87% |
| 37 | 26 | base-p21776 | base-p1440 | 33127 | 33192 | +0.19% | -1.27% to +1.58% | -0.18% | -0.02% | +0.00% | -0.61% |
| 40 | 17 | base-p36160 | base-p32064 | 34477 | 34508 | -0.17% | -2.90% to +2.18% | +1.77% | -1.39% | +0.00% | +0.38% |
| 41 | 9 | base-p20288 | base-p7008 | 34130 | 34099 | -0.90% | -3.16% to +0.87% | -2.62% | -0.63% | -0.00% | -1.39% |
| 44 | 22 | base-p15888 | base-p11408 | 33493 | 34111 | +1.47% | -1.22% to +4.83% | +4.57% | +0.36% | +0.00% | -5.69% |
| 45 | 29 | base-p16960 | base-p6256 | 34003 | 33722 | -0.88% | -3.73% to +0.23% | -2.73% | -0.21% | -0.00% | -0.24% |
| 48 | 51 | base-p2272 | base-p21632 | 34218 | 33799 | -1.41% | -2.62% to -0.08% | -2.34% | -1.50% | -0.00% | -5.11% |
| 49 | 1 | base-p320 | base-p22848 | 33808 | 34013 | +0.61% | -2.11% to +3.63% | +1.36% | +0.35% | -0.00% | +0.64% |
| 52 | 35 | base-p11488 | base-p14400 | 33834 | 33831 | -0.82% | -1.62% to +0.90% | -2.41% | -0.40% | +0.00% | -3.92% |
| 53 | 8 | base-p5552 | base-p17680 | 33898 | 33741 | -0.80% | -1.24% to +1.15% | -0.81% | -0.48% | +0.00% | -3.16% |
| 56 | 23 | base-p26592 | base-p37584 | 33376 | 33823 | +1.54% | -0.02% to +1.93% | +3.15% | +0.77% | -0.00% | +7.74% |
| 57 | 15 | base-p10720 | base-p12528 | 33757 | 33744 | -0.23% | -2.00% to +1.43% | +0.12% | -0.24% | +0.00% | +2.60% |
| 60 | 10 | base-p30992 | base-p33184 | 33873 | 34235 | +0.82% | -0.00% to +2.08% | +0.94% | +0.75% | -0.01% | +5.31% |
| 61 | 32 | base-p16304 | base-p12080 | 33702 | 34064 | +1.33% | +0.35% to +2.31% | +3.85% | +0.50% | +0.00% | +2.47% |
| 64 | 12 | base-p15536 | base-p11808 | 33943 | 33363 | -2.31% | -3.49% to +1.44% | -3.89% | -1.60% | -0.00% | -5.57% |
| 65 | 47 | base-p33248 | base-p31856 | 33687 | 34122 | +1.31% | -0.35% to +2.42% | +2.60% | +0.85% | +0.00% | -4.64% |
| 68 | 27 | base-p36576 | base-p31712 | 34187 | 33900 | -0.78% | -1.62% to +0.77% | +0.56% | -1.15% | +0.02% | +3.82% |
| 69 | 24 | base-p37296 | base-p26896 | 34350 | 34260 | +0.21% | -3.47% to +0.71% | -1.39% | +0.35% | +0.00% | -3.45% |
| 72 | 34 | base-p37648 | base-p27008 | 33836 | 33957 | -0.21% | -1.58% to +2.24% | -0.06% | -0.31% | +0.00% | +2.35% |
| 73 | 11 | base-p736 | base-p22496 | 33594 | 33929 | +1.07% | +0.28% to +1.76% | +3.79% | +0.00% | +0.00% | +2.71% |
| 76 | 49 | base-p17728 | base-p5696 | 34102 | 33849 | -0.91% | -2.94% to +2.11% | -2.60% | -0.50% | +0.00% | -1.24% |
| 77 | 38 | base-p6672 | base-p16656 | 33848 | 33681 | -0.49% | -3.54% to +4.23% | -5.81% | +1.43% | +0.00% | -5.77% |
| 80 | 6 | base-p21008 | base-p2192 | 33897 | 34349 | +1.07% | -0.92% to +3.61% | +0.71% | +0.18% | -0.00% | -4.92% |
| 81 | 52 | base-p12976 | base-p16256 | 34332 | 34084 | -0.72% | -2.45% to -0.13% | -2.88% | +0.05% | -0.00% | +5.45% |
| 84 | 31 | base-p1504 | base-p20528 | 34036 | 34181 | -0.03% | -1.20% to +1.56% | -3.31% | +1.17% | +0.01% | -2.12% |
| 85 | 5 | base-p10304 | base-p12880 | 34058 | 34014 | -0.29% | -2.01% to +1.68% | +0.83% | -0.69% | +0.01% | -4.51% |
| 88 | 53 | base-p27712 | base-p40592 | 34317 | 33964 | -1.09% | -2.83% to +3.25% | -5.12% | +0.84% | -0.00% | -2.73% |
| 89 | 46 | base-p22544 | base-p3376 | 33446 | 34238 | +2.37% | +0.21% to +6.87% | +4.54% | +1.62% | +0.00% | -1.40% |
| 92 | 2 | base-p15120 | base-p12160 | 34286 | 33914 | -1.08% | -4.03% to +3.36% | -1.84% | -0.80% | +0.00% | -4.30% |
| 93 | 16 | base-p21424 | base-p1840 | 34019 | 33852 | -0.88% | -1.68% to -0.15% | -1.32% | -1.04% | +0.00% | -1.96% |
| 96 | 28 | base-p6320 | base-p16928 | 33273 | 33460 | +0.29% | -0.64% to +2.73% | +2.91% | -0.35% | +0.00% | +3.94% |
| 97 | 4 | base-p40624 | base-p27648 | 33866 | 33712 | -0.41% | -1.31% to +7.04% | -0.45% | -0.39% | +0.00% | +1.51% |
| 100 | 40 | base-p32176 | base-p35664 | 33624 | 34181 | +2.64% | -2.73% to +4.66% | +6.37% | +1.22% | +0.00% | +0.56% |
| 101 | 48 | base-p7088 | base-p19312 | 33440 | 33942 | +1.64% | -0.78% to +3.11% | +6.41% | -0.08% | +0.01% | -0.49% |
| 104 | 37 | base-p32832 | base-p29200 | 33670 | 33550 | -0.66% | -1.71% to +4.51% | -2.28% | -0.08% | -0.00% | -3.28% |
| 105 | 43 | base-p27360 | base-p37920 | 34067 | 34476 | +0.92% | -0.16% to +3.40% | +3.48% | +0.06% | +0.00% | +1.64% |

## change-short: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.04% | +0.22% | -0.29% | -4.02% to +2.95% | -0.04% | +0.29% | -0.22% |
| cycles, user | -0.06% | +0.57% | -0.79% | -7.71% to +8.60% | +0.09% | +1.00% | -0.57% |
| cycles, kernel | +0.04% | +0.23% | -0.17% | -2.62% to +2.40% | -0.04% | +0.18% | -0.23% |
| instructions, user | +0.06% | +0.06% | +0.06% | +0.03% to +0.07% | -0.06% | -0.06% | -0.06% |
| L1 instruction-cache misses, user | -0.38% | +0.75% | -1.39% | -8.36% to +11.39% | +0.38% | +1.42% | -0.75% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 41 | base-p1856 | head-p1856 | 34042 | 34006 | -0.11% | -2.33% to +3.14% | -1.80% | +0.52% | +0.06% | -1.36% |
| 3 | 33 | base-p26944 | head-p26944 | 33479 | 34448 | +2.09% | +1.03% to +3.62% | +7.58% | +0.62% | +0.06% | +11.39% |
| 6 | 36 | base-p22192 | head-p22192 | 33535 | 33621 | +0.06% | -1.25% to +0.90% | +0.15% | +0.15% | +0.06% | +3.99% |
| 7 | 39 | base-p17376 | head-p17376 | 33930 | 33627 | -1.16% | -3.00% to +4.11% | -2.32% | -0.74% | +0.06% | -4.90% |
| 10 | 42 | base-p12560 | head-p12560 | 33753 | 34551 | +2.31% | -0.20% to +3.98% | +2.08% | +2.40% | +0.06% | +3.02% |
| 11 | 30 | base-p31760 | head-p31760 | 33737 | 34434 | +1.27% | -1.36% to +4.18% | +4.22% | +0.27% | +0.06% | +2.97% |
| 14 | 18 | base-p5904 | head-p5904 | 34334 | 34365 | +0.25% | -1.12% to +4.92% | +2.44% | +0.23% | +0.03% | +2.95% |
| 15 | 25 | base-p11072 | head-p11072 | 34391 | 34186 | -0.72% | -2.16% to +0.26% | -1.33% | -1.26% | +0.06% | -3.27% |
| 18 | 19 | base-p16608 | head-p16608 | 33919 | 34041 | -0.28% | -5.37% to +2.67% | -0.56% | -0.18% | +0.05% | -0.41% |
| 19 | 20 | base-p31408 | head-p31408 | 34104 | 34093 | +1.56% | -1.52% to +1.90% | +1.55% | +0.84% | +0.06% | +9.75% |
| 22 | 13 | base-p26176 | head-p26176 | 33859 | 33810 | +0.12% | -1.64% to +0.48% | -2.77% | +0.64% | +0.06% | +0.75% |
| 23 | 3 | base-p25824 | head-p25824 | 33783 | 33762 | +0.04% | -4.91% to +2.53% | +1.09% | -0.32% | +0.05% | -0.74% |
| 26 | 7 | base-p35808 | head-p35808 | 33831 | 33839 | +0.22% | -1.61% to +3.09% | +1.23% | -0.13% | +0.07% | +5.18% |
| 27 | 14 | base-p36880 | head-p36880 | 34384 | 34468 | +0.06% | -0.18% to +0.37% | -1.98% | +0.91% | +0.06% | -3.04% |
| 30 | 21 | base-p1088 | head-p1088 | 34350 | 33948 | -1.17% | -3.68% to +3.62% | -3.16% | -0.45% | +0.06% | -4.39% |
| 31 | 44 | base-p38064 | head-p38064 | 34053 | 33792 | -0.93% | -2.51% to +2.02% | -2.47% | -0.47% | +0.06% | +0.29% |
| 34 | 45 | base-p11840 | head-p11840 | 33890 | 34549 | +2.03% | -0.18% to +4.76% | +5.51% | +1.25% | +0.06% | +2.29% |
| 35 | 50 | base-p32528 | head-p32528 | 33409 | 34101 | +2.39% | +1.81% to +3.59% | +8.60% | +0.64% | +0.06% | +7.08% |
| 38 | 26 | base-p21776 | head-p21776 | 33725 | 33657 | -0.20% | -1.89% to +3.99% | +0.69% | -0.04% | +0.06% | +2.60% |
| 39 | 17 | base-p36160 | head-p36160 | 34085 | 33322 | -1.36% | -3.40% to +1.77% | -2.99% | -0.16% | +0.06% | -4.71% |
| 42 | 9 | base-p20288 | head-p20288 | 34065 | 33984 | -0.26% | -2.99% to +2.26% | +0.32% | -0.58% | +0.06% | -3.84% |
| 43 | 22 | base-p15888 | head-p15888 | 33975 | 33846 | -0.30% | -0.38% to +0.54% | +0.45% | -0.56% | +0.06% | -1.61% |
| 46 | 29 | base-p16960 | head-p16960 | 34094 | 34160 | +0.29% | -2.76% to +2.69% | -0.06% | +0.42% | +0.06% | -3.03% |
| 47 | 51 | base-p2272 | head-p2272 | 34401 | 33960 | -1.18% | -4.02% to +1.63% | -3.92% | -0.17% | +0.06% | -3.08% |
| 50 | 1 | base-p320 | head-p320 | 33580 | 33277 | -0.40% | -2.40% to +1.08% | -3.47% | -0.53% | +0.06% | +4.33% |
| 51 | 35 | base-p11488 | head-p11488 | 34245 | 33775 | -1.37% | -1.45% to +2.12% | -3.76% | -0.19% | +0.06% | -4.28% |
| 54 | 8 | base-p5552 | head-p5552 | 33807 | 34220 | +1.40% | -0.81% to +2.43% | +4.39% | +0.05% | +0.06% | -1.06% |
| 55 | 23 | base-p26592 | head-p26592 | 33537 | 34013 | +0.78% | -0.15% to +3.13% | +3.79% | +0.26% | +0.06% | +2.44% |
| 58 | 15 | base-p10720 | head-p10720 | 33355 | 33465 | +0.42% | -0.01% to +1.14% | -0.69% | +0.91% | +0.06% | +0.38% |
| 59 | 10 | base-p30992 | head-p30992 | 33847 | 33419 | -1.20% | -1.97% to +0.17% | -3.17% | -0.45% | +0.06% | -6.76% |
| 62 | 32 | base-p16304 | head-p16304 | 33704 | 34683 | +2.95% | +0.22% to +4.78% | +6.27% | +1.70% | +0.06% | +4.79% |
| 63 | 12 | base-p15536 | head-p15536 | 33284 | 34230 | +2.55% | +2.06% to +3.48% | +7.87% | +0.95% | +0.06% | +8.97% |
| 66 | 47 | base-p33248 | head-p33248 | 33690 | 33840 | +0.84% | -0.31% to +1.34% | +3.00% | +0.20% | +0.06% | +1.15% |
| 67 | 27 | base-p36576 | head-p36576 | 34045 | 33918 | -1.12% | -1.58% to +2.84% | -1.49% | -0.90% | +0.06% | +2.17% |
| 70 | 24 | base-p37296 | head-p37296 | 34112 | 34157 | -0.02% | -1.23% to +1.25% | -1.75% | +0.71% | +0.06% | -2.25% |
| 71 | 34 | base-p37648 | head-p37648 | 34376 | 34475 | -0.29% | -3.41% to +1.41% | -0.08% | -0.35% | +0.06% | +5.53% |
| 74 | 11 | base-p736 | head-p736 | 33708 | 33770 | -0.49% | -2.19% to +3.50% | -2.99% | +0.42% | +0.06% | +0.20% |
| 75 | 49 | base-p17728 | head-p17728 | 33819 | 33917 | +0.12% | -1.23% to +4.87% | +0.68% | -0.08% | +0.06% | -1.39% |
| 78 | 38 | base-p6672 | head-p6672 | 33923 | 34269 | +0.53% | -1.91% to +3.24% | +1.97% | +0.04% | +0.06% | +3.28% |
| 79 | 6 | base-p21008 | head-p21008 | 34313 | 34215 | -0.52% | -1.41% to +1.44% | -0.79% | -0.06% | +0.06% | -1.74% |
| 82 | 52 | base-p12976 | head-p12976 | 33530 | 33696 | +0.63% | -1.05% to +2.06% | +1.75% | +0.25% | +0.06% | -1.32% |
| 83 | 31 | base-p1504 | head-p1504 | 34196 | 33465 | -2.43% | -3.95% to -1.34% | -7.12% | -0.98% | +0.06% | -7.32% |
| 86 | 5 | base-p10304 | head-p10304 | 33842 | 33885 | +0.66% | -2.44% to +1.43% | +1.12% | +0.10% | +0.06% | -4.28% |
| 87 | 53 | base-p27712 | head-p27712 | 34662 | 33262 | -4.02% | -9.41% to +1.19% | -7.71% | -2.62% | +0.06% | -0.20% |
| 90 | 46 | base-p22544 | head-p22544 | 33536 | 33569 | +0.07% | -1.42% to +0.46% | +0.57% | -0.27% | +0.06% | -0.38% |
| 91 | 2 | base-p15120 | head-p15120 | 34274 | 33459 | -1.68% | -3.21% to +0.57% | -3.74% | -0.95% | +0.06% | -7.82% |
| 94 | 16 | base-p21424 | head-p21424 | 33810 | 33285 | -1.85% | -2.51% to -0.16% | -3.92% | -0.63% | +0.06% | -3.46% |
| 95 | 28 | base-p6320 | head-p6320 | 33595 | 33322 | -0.96% | -4.41% to +2.95% | -0.79% | -1.01% | +0.06% | -0.35% |
| 98 | 4 | base-p40624 | head-p40624 | 33634 | 34560 | +2.50% | -1.25% to +3.19% | +7.37% | +0.59% | +0.06% | +3.78% |
| 99 | 40 | base-p32176 | head-p32176 | 33666 | 33661 | -0.46% | -2.01% to +0.95% | +0.07% | -0.39% | +0.06% | -8.36% |
| 102 | 48 | base-p7088 | head-p7088 | 33653 | 33948 | +0.34% | -1.66% to +1.93% | +0.30% | +0.23% | +0.06% | -1.40% |
| 103 | 37 | base-p32832 | head-p32832 | 33894 | 33872 | -0.50% | -1.84% to +0.71% | -1.34% | +0.08% | +0.06% | -2.45% |
| 106 | 43 | base-p27360 | head-p27360 | 33658 | 33803 | +0.35% | -0.52% to +1.27% | -0.42% | +0.78% | +0.06% | +1.99% |

## Code aligned beyond 16 bytes

`base`: 4458 input sections in `.text` (by alignment: 1: 168, 4: 103, 8: 48, 16: 4139), 0 aligned beyond 16 bytes.

`head`: 4465 input sections in `.text` (by alignment: 1: 168, 4: 103, 8: 48, 16: 4146), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

