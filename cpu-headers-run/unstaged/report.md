# cpu-headers-2: `unstaged` across placements, the gated run

Run sealed-v2-3def24d6-fcbc-44ba-ade8-4b1641932009, plan sha256 1f62199d5d1e839d7c0d85b17a264e4391a116c405da915437bce596be844459, inputs sha256 968e72fc9f1cca94a3abe28f02bff45ec0f237a50ec38305a30de658592ae534 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5c80bf64855180c49470558e4e1dbc3c523259d2, head 1dc8d812aaa0ffa045ed21e9f79e32b7421d321e; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121814. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 d2d2614176f4edd0383aa6e07b89ab05962332893fe8bc05c898ac375d9d53df, and link-orders.txt).

The workload as the plan declares it: GET /unstaged, a route that says unstaged and returns a short str, with only the kit's Host line: no plan, no stages. The probe's router plans, so on the head a head after a planned answer would be held, but no request here is planned, so every head is decoded eagerly on both sides; the control for the change's added fields and thread-local on a path that never holds (kind 3). Ordinary class: one short request a write, no wait, no pipelining.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 53 of 53 | +0.23% | +0.63% | -0.07% | |
| aa-unstaged, labels swapped | | -0.23% | +0.07% | -0.59% | A/A: **resolved** |
| change-unstaged | 53 of 53 | +0.13% | +0.49% | -0.26% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.58% to +2.72% (standard deviation 1.21%); the change's: -2.89% to +3.47%.

- The margin, `unstaged`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -2.3e-1, p 0.117; Spearman's correlation with run order rho -1.0e-1, p 0.476; zero inside -0.07% to +0.63%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.21%; Shapiro-Wilk p 0.944, Anderson-Darling p 0.978; models kept: normal and smoothed
- +2% of total cycles is +9.93% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 38 of 53 (resolution: 35; margin: 38) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 35 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 34 | yes | no |
| Change: margin | 33rd value `< 0.02` | 38 | yes | yes |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.23% | +0.63% | -0.07% | -2.58% to +2.72% | -0.23% | +0.07% | -0.59% |
| cycles, user | -0.29% | +0.88% | -1.49% | -6.50% to +7.97% | +0.34% | +1.51% | -0.72% |
| cycles, kernel | +0.27% | +0.49% | -0.13% | -2.13% to +1.97% | -0.27% | +0.13% | -0.48% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.06% to +0.02% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.80% | +1.92% | +0.54% | -7.18% to +10.16% | -0.79% | -0.52% | -1.87% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 1 | base-p320 | base-p22848 | 30051 | 30064 | -0.07% | -4.39% to +3.00% | -3.62% | +0.85% | -0.01% | -2.13% |
| 4 | 39 | base-p17376 | base-p7248 | 30299 | 30719 | +1.44% | +0.45% to +4.58% | +3.05% | +1.04% | +0.00% | +3.59% |
| 5 | 49 | base-p17728 | base-p5696 | 29904 | 29796 | -0.29% | -3.48% to +0.33% | -0.86% | -0.43% | -0.00% | +2.45% |
| 8 | 53 | base-p27712 | base-p40592 | 30496 | 31068 | +1.12% | -0.58% to +3.95% | -1.49% | +1.83% | -0.00% | +2.07% |
| 9 | 44 | base-p38064 | base-p25440 | 30253 | 30189 | -0.41% | -1.76% to -0.05% | -0.36% | -0.42% | -0.00% | +2.30% |
| 12 | 24 | base-p37296 | base-p26896 | 30691 | 30010 | -1.85% | -2.90% to -1.23% | -3.57% | -2.13% | +0.02% | -1.99% |
| 13 | 10 | base-p30992 | base-p33184 | 30634 | 30983 | +1.40% | -1.44% to +2.81% | +3.13% | +0.77% | +0.00% | -1.29% |
| 16 | 5 | base-p10304 | base-p12880 | 29959 | 30366 | +1.46% | +0.14% to +2.03% | +4.06% | +0.62% | +0.00% | -1.30% |
| 17 | 23 | base-p26592 | base-p37584 | 30102 | 30342 | +0.08% | -6.41% to +1.36% | -1.87% | +0.49% | +0.00% | -2.55% |
| 20 | 50 | base-p32528 | base-p34240 | 30248 | 30511 | +0.86% | -0.32% to +1.85% | +1.86% | +0.72% | -0.01% | +0.80% |
| 21 | 3 | base-p25824 | base-p38336 | 29639 | 30699 | +2.72% | +1.54% to +6.48% | +7.97% | +1.78% | +0.00% | +6.33% |
| 24 | 7 | base-p35808 | base-p32464 | 30631 | 30062 | -1.08% | -3.38% to +0.36% | -3.38% | -0.49% | -0.00% | -7.18% |
| 25 | 9 | base-p20288 | base-p7008 | 30842 | 30364 | +0.37% | -13.81% to +3.02% | +1.25% | +0.15% | +0.00% | +0.47% |
| 28 | 31 | base-p1504 | base-p20528 | 29968 | 30070 | +0.26% | -3.00% to +1.50% | -0.23% | +0.22% | +0.00% | +0.80% |
| 29 | 32 | base-p16304 | base-p12080 | 30103 | 30239 | +0.48% | -2.15% to +7.15% | +1.17% | -0.15% | -0.00% | +10.16% |
| 32 | 36 | base-p22192 | base-p832 | 30527 | 30239 | -0.81% | -8.95% to +1.50% | -1.28% | -1.37% | -0.00% | +2.92% |
| 33 | 17 | base-p36160 | base-p32064 | 30353 | 30333 | +0.29% | -1.85% to +2.18% | -2.23% | +0.22% | -0.00% | -3.92% |
| 36 | 30 | base-p31760 | base-p36528 | 30032 | 29929 | +0.82% | -2.59% to +9.03% | -0.50% | +1.19% | -0.00% | +1.46% |
| 37 | 8 | base-p5552 | base-p17680 | 30399 | 30873 | +2.31% | +1.13% to +4.79% | +4.44% | +1.97% | +0.00% | +0.53% |
| 40 | 28 | base-p6320 | base-p16928 | 31012 | 30076 | -2.58% | -3.97% to -0.62% | -6.50% | -1.67% | -0.05% | -0.87% |
| 41 | 20 | base-p31408 | base-p32768 | 29684 | 30206 | +1.59% | -1.88% to +4.96% | +5.90% | +0.61% | -0.00% | +2.61% |
| 44 | 21 | base-p1088 | base-p22096 | 31157 | 30590 | -1.32% | -2.36% to -0.18% | -3.41% | -0.69% | -0.00% | -4.95% |
| 45 | 51 | base-p2272 | base-p21632 | 30320 | 30248 | -0.68% | -1.78% to +2.76% | +0.88% | -0.30% | -0.00% | +5.91% |
| 48 | 46 | base-p22544 | base-p3376 | 30155 | 30503 | +1.74% | -2.40% to +2.66% | +6.74% | +0.27% | +0.00% | -0.92% |
| 49 | 11 | base-p736 | base-p22496 | 30517 | 30644 | +0.64% | -7.22% to +4.02% | +1.95% | +0.30% | +0.00% | +2.19% |
| 52 | 15 | base-p10720 | base-p12528 | 29964 | 29754 | -0.70% | -5.35% to +1.92% | -1.78% | -0.43% | +0.00% | -4.71% |
| 53 | 35 | base-p11488 | base-p14400 | 29748 | 30248 | +0.63% | -1.82% to +3.70% | -0.29% | +0.39% | -0.01% | +4.13% |
| 56 | 40 | base-p32176 | base-p35664 | 30162 | 30090 | -0.02% | -1.63% to +1.64% | +0.58% | -0.43% | -0.00% | +3.24% |
| 57 | 34 | base-p37648 | base-p27008 | 30171 | 30706 | +1.46% | -1.36% to +6.49% | +3.19% | +1.02% | +0.02% | -5.48% |
| 60 | 52 | base-p12976 | base-p16256 | 30317 | 30681 | +1.17% | +0.74% to +2.67% | +1.62% | +1.22% | -0.00% | +0.76% |
| 61 | 27 | base-p36576 | base-p31712 | 30460 | 30609 | -0.08% | -0.98% to +3.51% | -0.77% | +0.10% | -0.00% | -2.00% |
| 64 | 6 | base-p21008 | base-p2192 | 30115 | 30047 | -0.42% | -3.04% to +2.17% | -4.07% | +0.55% | -0.00% | -3.91% |
| 65 | 12 | base-p15536 | base-p11808 | 29833 | 29849 | -0.01% | -1.24% to +3.68% | -1.51% | +1.06% | -0.00% | +2.96% |
| 68 | 22 | base-p15888 | base-p11408 | 30715 | 30540 | -0.52% | -12.50% to +4.15% | -4.94% | +0.68% | -0.06% | +1.19% |
| 69 | 37 | base-p32832 | base-p29200 | 30673 | 30480 | -0.63% | -6.20% to +5.45% | -1.64% | -0.36% | -0.01% | +1.27% |
| 72 | 16 | base-p21424 | base-p1840 | 29965 | 30239 | +0.50% | -1.85% to +2.43% | +0.47% | +0.38% | +0.00% | +2.44% |
| 73 | 25 | base-p11072 | base-p16224 | 30062 | 30838 | +2.50% | +1.27% to +4.31% | +6.10% | +1.46% | +0.00% | +0.76% |
| 76 | 48 | base-p7088 | base-p19312 | 30428 | 30581 | +0.14% | -7.47% to +1.01% | -2.03% | +0.11% | +0.00% | -0.71% |
| 77 | 13 | base-p26176 | base-p38000 | 30396 | 30075 | +0.17% | -2.91% to +5.37% | -5.13% | +0.40% | -0.01% | +5.70% |
| 80 | 26 | base-p21776 | base-p1440 | 30290 | 30132 | -0.95% | -2.48% to +1.32% | -3.21% | -0.13% | -0.00% | +5.20% |
| 81 | 2 | base-p15120 | base-p12160 | 30041 | 30280 | +0.97% | -2.75% to +1.68% | +2.65% | +0.33% | +0.00% | -1.92% |
| 84 | 14 | base-p36880 | base-p27312 | 30564 | 30076 | -0.67% | -18.03% to +51.85% | -2.72% | -0.14% | +0.02% | +1.03% |
| 85 | 47 | base-p33248 | base-p31856 | 29910 | 29950 | -0.64% | -1.31% to +2.16% | -0.02% | -0.40% | -0.00% | +0.39% |
| 88 | 19 | base-p16608 | base-p6592 | 30174 | 29958 | -1.35% | -2.07% to +0.91% | -3.54% | -1.02% | -0.00% | +2.89% |
| 89 | 43 | base-p27360 | base-p37920 | 29844 | 30634 | +2.52% | +0.26% to +3.77% | +5.95% | +1.43% | +0.00% | +2.43% |
| 92 | 45 | base-p11840 | base-p12848 | 30605 | 30943 | +0.99% | -4.14% to +4.12% | +0.74% | +1.05% | +0.00% | +0.54% |
| 93 | 4 | base-p40624 | base-p27648 | 29735 | 30192 | +1.40% | -0.11% to +4.15% | +1.63% | +1.11% | +0.00% | +1.92% |
| 96 | 41 | base-p1856 | base-p23072 | 30575 | 29933 | -1.26% | -6.21% to -0.03% | -2.78% | -1.45% | +0.01% | +1.04% |
| 97 | 33 | base-p26944 | base-p39424 | 29635 | 30129 | +1.75% | +1.30% to +3.22% | +4.75% | +1.11% | +0.00% | +4.58% |
| 100 | 29 | base-p16960 | base-p6256 | 30346 | 29829 | -1.41% | -4.21% to -0.10% | -3.48% | -0.91% | -0.00% | -4.43% |
| 101 | 42 | base-p12560 | base-p9504 | 30763 | 30387 | -2.08% | -2.65% to +0.61% | -4.96% | -1.04% | -0.00% | +0.58% |
| 104 | 38 | base-p6672 | base-p16656 | 30393 | 30632 | +0.90% | -3.52% to +1.63% | +4.09% | -0.13% | +0.00% | +4.75% |
| 105 | 18 | base-p5904 | base-p17280 | 29814 | 29930 | +0.23% | -0.70% to +1.25% | +2.98% | -0.38% | +0.00% | +0.61% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.13% | +0.49% | -0.26% | -2.89% to +3.47% | -0.11% | +0.27% | -0.47% |
| cycles, user | +0.66% | +2.01% | -0.65% | -7.97% to +12.24% | -0.64% | +0.65% | -1.96% |
| cycles, kernel | -0.19% | +0.01% | -0.44% | -2.63% to +1.75% | +0.20% | +0.45% | +0.00% |
| instructions, user | +0.23% | +0.23% | +0.23% | +0.16% to +0.28% | -0.23% | -0.23% | -0.23% |
| L1 instruction-cache misses, user | -0.70% | +1.22% | -1.43% | -6.78% to +14.32% | +0.73% | +1.48% | -1.20% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 1 | base-p320 | head-p320 | 30159 | 30149 | +0.13% | -1.34% to +2.42% | +3.03% | -0.54% | +0.23% | -2.84% |
| 3 | 39 | base-p17376 | head-p17376 | 30075 | 30053 | -0.39% | -1.30% to +1.21% | +1.96% | -0.67% | +0.23% | -3.60% |
| 6 | 49 | base-p17728 | head-p17728 | 30041 | 29445 | -2.52% | -3.45% to -0.02% | -4.55% | -1.11% | +0.24% | +1.51% |
| 7 | 53 | base-p27712 | head-p27712 | 31138 | 31230 | +0.29% | -0.88% to +1.12% | -0.42% | +0.73% | +0.23% | +2.77% |
| 10 | 44 | base-p38064 | head-p38064 | 30112 | 30255 | +1.41% | -0.57% to +1.80% | +3.16% | +0.70% | +0.23% | +3.83% |
| 11 | 24 | base-p37296 | head-p37296 | 30507 | 30922 | +0.49% | -3.37% to +3.34% | +5.61% | -0.41% | +0.23% | +0.75% |
| 14 | 10 | base-p30992 | head-p30992 | 30246 | 30451 | +0.49% | -1.71% to +2.38% | +3.95% | -0.04% | +0.23% | +2.12% |
| 15 | 5 | base-p10304 | head-p10304 | 29831 | 30255 | +0.68% | +0.55% to +2.29% | +3.85% | +0.15% | +0.28% | -0.29% |
| 18 | 23 | base-p26592 | head-p26592 | 30585 | 30521 | -0.10% | -2.32% to +0.91% | -0.79% | -0.53% | +0.23% | -4.38% |
| 19 | 50 | base-p32528 | head-p32528 | 29850 | 30793 | +3.47% | +1.65% to +5.05% | +12.24% | +1.75% | +0.23% | +2.16% |
| 22 | 3 | base-p25824 | head-p25824 | 30286 | 30159 | +0.12% | -2.70% to +3.83% | +0.27% | +0.01% | +0.23% | -2.85% |
| 23 | 7 | base-p35808 | head-p35808 | 30393 | 30273 | +0.51% | -0.89% to +2.33% | +2.65% | +0.26% | +0.23% | +1.22% |
| 26 | 9 | base-p20288 | head-p20288 | 30225 | 29632 | -2.35% | -2.40% to -1.43% | -6.57% | -0.75% | +0.23% | -5.86% |
| 27 | 31 | base-p1504 | head-p1504 | 30036 | 29570 | -2.24% | -4.13% to +1.83% | -2.01% | -2.30% | +0.23% | -3.47% |
| 30 | 32 | base-p16304 | head-p16304 | 29889 | 30178 | +0.82% | -0.71% to +1.49% | +0.14% | +0.33% | +0.23% | -1.13% |
| 31 | 36 | base-p22192 | head-p22192 | 30159 | 29695 | -1.03% | -3.62% to +0.18% | -2.46% | -1.11% | +0.23% | -1.60% |
| 34 | 17 | base-p36160 | head-p36160 | 30719 | 30370 | -1.03% | -2.56% to +1.47% | -3.22% | -0.44% | +0.23% | -5.11% |
| 35 | 30 | base-p31760 | head-p31760 | 29939 | 30124 | +0.69% | -2.66% to +1.07% | +1.58% | -0.39% | +0.23% | +7.66% |
| 38 | 8 | base-p5552 | head-p5552 | 29975 | 30732 | +2.09% | +0.74% to +4.05% | +5.37% | +1.28% | +0.23% | -2.06% |
| 39 | 28 | base-p6320 | head-p6320 | 30357 | 29801 | -2.20% | -4.86% to +2.73% | -6.00% | -1.21% | +0.23% | -5.69% |
| 42 | 20 | base-p31408 | head-p31408 | 29823 | 29965 | +0.83% | -0.65% to +10.80% | +1.88% | +0.58% | +0.23% | -1.23% |
| 43 | 21 | base-p1088 | head-p1088 | 30233 | 30508 | -0.08% | -1.37% to +1.90% | +1.66% | -0.56% | +0.23% | -1.77% |
| 46 | 51 | base-p2272 | head-p2272 | 29644 | 30091 | +1.38% | -4.61% to +5.56% | +6.54% | +0.19% | +0.23% | +2.38% |
| 47 | 46 | base-p22544 | head-p22544 | 30277 | 30643 | +1.21% | -2.80% to +5.48% | +4.97% | +0.26% | +0.28% | -2.05% |
| 50 | 11 | base-p736 | head-p736 | 29778 | 29533 | -0.63% | -4.04% to +1.84% | -0.89% | -0.49% | +0.23% | -1.39% |
| 51 | 15 | base-p10720 | head-p10720 | 30534 | 30243 | -2.46% | -4.38% to +2.77% | -4.52% | -1.90% | +0.20% | -3.40% |
| 54 | 35 | base-p11488 | head-p11488 | 30092 | 30783 | +1.97% | -0.14% to +4.88% | +4.83% | +1.40% | +0.23% | +3.61% |
| 55 | 40 | base-p32176 | head-p32176 | 29749 | 30102 | +0.71% | -0.29% to +6.29% | +2.61% | +0.34% | +0.27% | +2.60% |
| 58 | 34 | base-p37648 | head-p37648 | 30220 | 30796 | +2.05% | -5.77% to +4.09% | +3.12% | +1.11% | +0.23% | -2.98% |
| 59 | 52 | base-p12976 | head-p12976 | 30770 | 29871 | -2.89% | -4.48% to -1.77% | -7.97% | -1.75% | +0.23% | -1.14% |
| 62 | 27 | base-p36576 | head-p36576 | 30374 | 30158 | -0.45% | -1.60% to +1.50% | -0.88% | -0.17% | +0.23% | +2.62% |
| 63 | 6 | base-p21008 | head-p21008 | 30247 | 30139 | -0.65% | -1.59% to +6.04% | -1.61% | -0.31% | +0.23% | -4.40% |
| 66 | 12 | base-p15536 | head-p15536 | 30107 | 30262 | +2.05% | -2.25% to +4.03% | +5.74% | +0.80% | +0.23% | +4.77% |
| 67 | 22 | base-p15888 | head-p15888 | 30041 | 30505 | +2.04% | -2.69% to +3.90% | +5.91% | +1.17% | +0.23% | -0.70% |
| 70 | 37 | base-p32832 | head-p32832 | 30314 | 29650 | -2.80% | -6.20% to -0.31% | -2.68% | -2.63% | +0.23% | -1.43% |
| 71 | 16 | base-p21424 | head-p21424 | 29812 | 29903 | -0.26% | -1.27% to +3.48% | -0.02% | -0.32% | +0.23% | -0.67% |
| 74 | 25 | base-p11072 | head-p11072 | 29900 | 30428 | +1.77% | -2.17% to +3.40% | +2.01% | +1.71% | +0.23% | -1.02% |
| 75 | 48 | base-p7088 | head-p7088 | 30054 | 30589 | +1.80% | +1.41% to +3.93% | +7.95% | +0.76% | +0.23% | +0.22% |
| 78 | 13 | base-p26176 | head-p26176 | 29974 | 30080 | +0.43% | -5.27% to +2.49% | +4.62% | -0.62% | +0.23% | +14.32% |
| 79 | 26 | base-p21776 | head-p21776 | 29973 | 30058 | +0.03% | -2.45% to +1.76% | -0.96% | -0.07% | +0.23% | +2.64% |
| 82 | 2 | base-p15120 | head-p15120 | 31021 | 30582 | -2.71% | -3.66% to +6.25% | -6.44% | -1.06% | +0.22% | +1.59% |
| 83 | 14 | base-p36880 | head-p36880 | 30123 | 30134 | +0.14% | -1.70% to +1.59% | +0.66% | -0.03% | +0.23% | +6.30% |
| 86 | 47 | base-p33248 | head-p33248 | 29986 | 30247 | -0.03% | -1.50% to +5.82% | +3.22% | -0.19% | +0.23% | +1.95% |
| 87 | 19 | base-p16608 | head-p16608 | 30201 | 29911 | -1.56% | -2.86% to +1.29% | -1.54% | -1.31% | +0.22% | -2.66% |
| 90 | 43 | base-p27360 | head-p27360 | 30327 | 29742 | -2.21% | -2.84% to -1.38% | -7.48% | -0.79% | +0.16% | -6.78% |
| 91 | 45 | base-p11840 | head-p11840 | 30599 | 30633 | +1.76% | -4.84% to +7.54% | +4.49% | +1.08% | +0.27% | -2.31% |
| 94 | 4 | base-p40624 | head-p40624 | 30385 | 30615 | +0.27% | -0.51% to +3.90% | +2.44% | -0.00% | +0.23% | +7.52% |
| 95 | 41 | base-p1856 | head-p1856 | 30488 | 30094 | -1.00% | -3.01% to -0.21% | +0.98% | -1.54% | +0.21% | +2.77% |
| 98 | 33 | base-p26944 | head-p26944 | 29706 | 29824 | +0.21% | -0.62% to +3.81% | +0.36% | +0.17% | +0.23% | -5.65% |
| 99 | 29 | base-p16960 | head-p16960 | 30622 | 30163 | -1.49% | -2.40% to +0.22% | -2.25% | -1.20% | +0.23% | -5.76% |
| 102 | 42 | base-p12560 | head-p12560 | 29798 | 30273 | +0.85% | -0.99% to +2.95% | -0.65% | +1.22% | +0.23% | +0.54% |
| 103 | 38 | base-p6672 | head-p6672 | 30282 | 30113 | -0.70% | -1.49% to +0.03% | -1.76% | -0.54% | +0.23% | +3.97% |
| 106 | 18 | base-p5904 | head-p5904 | 29868 | 29779 | -0.94% | -1.87% to +4.87% | -1.92% | -0.30% | +0.23% | +1.44% |

## Code aligned beyond 16 bytes

`base`: 4261 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3957), 0 aligned beyond 16 bytes.

`head`: 4284 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3980), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

