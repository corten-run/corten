# page-tag-text: `text` across placements, the gated run

Run sealed-v2-3348c7a5-5f06-4764-8072-ad72442b29b4, plan sha256 5b49b8bbd9c9ee49ae099f567554ff178f46a889bad68c5262a5d04dd5db7ae3, inputs sha256 a19a49b82029d42fd44ad7b4c27c6f962d7fac880179014a03348b22cd94050f (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 42292a84c1a119fad434e5fc0660c6e82065c2d2, head 24694bf9e6a1589e1ad701eb102f559c48c6d94d; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123103. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 fcb3ad358178a5034da72089e79996c9df7ac6e7ca7d2eefa2b88316403ee901, and link-orders.txt).

The workload as the plan declares it: GET /short with a browser's headers: a two-byte text, tagged on both sides. It is under 1,024 bytes, so the head does not fold it: the request pays for the choice, 38 instructions by the count, and saves nothing (kind 3). Margin only: no reduction in cycles is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no Brotli.

Replay checked the original two-start GET mask proof.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-text, as recorded | 53 of 53 | +0.36% | +0.68% | -0.23% | |
| aa-text, labels swapped | | -0.36% | +0.24% | -0.68% | A/A: **resolved** |
| change-text | 53 of 53 | +0.10% | +0.32% | -0.16% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.55% to +3.06% (standard deviation 1.35%); the change's: -4.22% to +3.87%.

- The margin, `text`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -2.9e-1, p 0.044; Spearman's correlation with run order rho -1.6e-2, p 0.907; zero inside -0.23% to +0.68%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.35%; Shapiro-Wilk p 0.308, Anderson-Darling p 0.321; models kept: normal and smoothed
- +2% of total cycles is +5.78% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 37 of 53 (resolution: 35; margin: 37) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 35 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 34 | yes | no |
| Change: margin | 33rd value `< 0.02` | 37 | yes | yes |

## aa-text: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.36% | +0.68% | -0.23% | -2.55% to +3.06% | -0.36% | +0.24% | -0.68% |
| cycles, user | +0.39% | +1.32% | -0.58% | -5.80% to +9.44% | -0.28% | +0.65% | -1.30% |
| cycles, kernel | +0.06% | +0.23% | -0.30% | -2.19% to +2.11% | -0.06% | +0.30% | -0.22% |
| instructions, user | +0.06% | +0.12% | -0.01% | -0.55% to +0.47% | -0.06% | +0.01% | -0.12% |
| L1 instruction-cache misses, user | +0.94% | +1.83% | -0.17% | -6.95% to +9.87% | -0.93% | +0.17% | -1.80% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 32 | base-p16304 | base-p12080 | 38985 | 38703 | -0.39% | -2.33% to +0.49% | -1.30% | +0.10% | +0.15% | +0.64% |
| 4 | 41 | base-p1856 | base-p23072 | 38514 | 38680 | +0.95% | -0.96% to +1.97% | +0.57% | +0.74% | +0.24% | +2.67% |
| 5 | 20 | base-p31408 | base-p32768 | 38166 | 38647 | +1.06% | +0.66% to +2.15% | +3.02% | +0.66% | +0.18% | +9.87% |
| 8 | 49 | base-p17728 | base-p5696 | 39183 | 39258 | -0.28% | -1.00% to +1.05% | +2.59% | -1.79% | -0.27% | -4.40% |
| 9 | 22 | base-p15888 | base-p11408 | 38689 | 39150 | +1.19% | -1.39% to +2.51% | +1.66% | +0.91% | -0.11% | -2.71% |
| 12 | 2 | base-p15120 | base-p12160 | 39305 | 39110 | +0.37% | -0.73% to +2.44% | +0.61% | +1.28% | +0.08% | -0.51% |
| 13 | 7 | base-p35808 | base-p32464 | 38728 | 39011 | +0.84% | +0.04% to +1.43% | +2.25% | +0.17% | -0.35% | +2.44% |
| 16 | 6 | base-p21008 | base-p2192 | 38425 | 39113 | +1.87% | -0.08% to +5.06% | +4.64% | +0.51% | +0.46% | -0.27% |
| 17 | 12 | base-p15536 | base-p11808 | 39167 | 39010 | -1.95% | -3.53% to +0.50% | -5.80% | +0.22% | -0.13% | -1.48% |
| 20 | 13 | base-p26176 | base-p38000 | 38525 | 38476 | -0.56% | -1.52% to +1.52% | -1.77% | +0.54% | -0.11% | +2.66% |
| 21 | 33 | base-p26944 | base-p39424 | 39465 | 38924 | -1.75% | -2.95% to +1.97% | -3.07% | -0.96% | -0.48% | +3.98% |
| 24 | 45 | base-p11840 | base-p12848 | 39376 | 39374 | -0.11% | -1.21% to +2.77% | +0.15% | -0.49% | -0.08% | +4.98% |
| 25 | 24 | base-p37296 | base-p26896 | 39321 | 38615 | -1.06% | -4.67% to -0.41% | -3.31% | -0.69% | -0.21% | -1.16% |
| 28 | 47 | base-p33248 | base-p31856 | 39437 | 39430 | +0.39% | -0.70% to +1.22% | +1.32% | +0.80% | +0.15% | +1.83% |
| 29 | 38 | base-p6672 | base-p16656 | 38710 | 39505 | +2.65% | -5.18% to +4.87% | +3.64% | +2.11% | +0.21% | +4.21% |
| 32 | 51 | base-p2272 | base-p21632 | 39594 | 39888 | +0.74% | -1.77% to +2.66% | +0.28% | +0.33% | -0.55% | +1.47% |
| 33 | 27 | base-p36576 | base-p31712 | 39200 | 40057 | +1.32% | -0.91% to +2.75% | +3.57% | +0.06% | +0.06% | +2.33% |
| 36 | 14 | base-p36880 | base-p27312 | 39903 | 40028 | +0.32% | -4.61% to +5.73% | -1.45% | +1.29% | -0.29% | +1.05% |
| 37 | 18 | base-p5904 | base-p17280 | 39337 | 39379 | +0.99% | -1.85% to +2.15% | +0.96% | +0.87% | +0.10% | -6.95% |
| 40 | 1 | base-p320 | base-p22848 | 39545 | 39311 | -1.40% | -2.33% to -0.46% | -0.86% | -1.96% | +0.12% | -2.65% |
| 41 | 35 | base-p11488 | base-p14400 | 39383 | 38872 | -0.09% | -3.72% to +1.10% | -0.22% | -0.47% | +0.38% | -1.15% |
| 44 | 25 | base-p11072 | base-p16224 | 39733 | 38785 | -1.59% | -4.42% to +1.71% | -4.75% | +0.18% | +0.41% | -4.12% |
| 45 | 3 | base-p25824 | base-p38336 | 39566 | 38838 | -1.45% | -4.39% to +0.65% | -4.16% | -0.55% | -0.01% | +0.39% |
| 48 | 46 | base-p22544 | base-p3376 | 38220 | 38636 | +1.37% | +0.42% to +1.80% | +3.28% | -0.52% | +0.03% | +3.45% |
| 49 | 23 | base-p26592 | base-p37584 | 39029 | 38800 | -0.23% | -1.61% to +4.04% | -0.58% | +0.13% | -0.06% | +3.57% |
| 52 | 17 | base-p36160 | base-p32064 | 39523 | 38940 | -1.86% | -4.45% to +0.99% | -3.56% | -1.90% | -0.18% | -1.63% |
| 53 | 16 | base-p21424 | base-p1840 | 39106 | 39160 | +0.86% | -3.97% to +2.34% | +1.46% | +0.54% | -0.02% | -0.17% |
| 56 | 53 | base-p27712 | base-p40592 | 39024 | 39177 | +1.04% | -2.48% to +2.79% | +2.53% | +0.23% | +0.22% | -5.26% |
| 57 | 11 | base-p736 | base-p22496 | 39597 | 38585 | -2.55% | -5.64% to +4.14% | -3.21% | -2.19% | -0.01% | +0.39% |
| 60 | 9 | base-p20288 | base-p7008 | 38551 | 39602 | +3.05% | -0.14% to +3.84% | +9.44% | -1.74% | +0.38% | +3.42% |
| 61 | 48 | base-p7088 | base-p19312 | 39013 | 38728 | -1.15% | -1.37% to -0.36% | -1.96% | -0.79% | +0.07% | -2.39% |
| 64 | 10 | base-p30992 | base-p33184 | 38545 | 39219 | +1.41% | -0.68% to +3.93% | +4.13% | +0.26% | +0.12% | +4.75% |
| 65 | 31 | base-p1504 | base-p20528 | 39514 | 39161 | -0.30% | -4.96% to +3.07% | +0.45% | -1.60% | -0.03% | -0.43% |
| 68 | 8 | base-p5552 | base-p17680 | 38418 | 38777 | +0.36% | -0.60% to +2.83% | +1.76% | -0.24% | +0.47% | -3.43% |
| 69 | 5 | base-p10304 | base-p12880 | 38947 | 39159 | +0.54% | -1.94% to +1.43% | +0.57% | -0.30% | +0.18% | +4.62% |
| 72 | 50 | base-p32528 | base-p34240 | 39176 | 39077 | -1.27% | -2.31% to +1.24% | -2.69% | -0.47% | -0.01% | -2.49% |
| 73 | 30 | base-p31760 | base-p36528 | 38609 | 38350 | -0.85% | -1.30% to -0.47% | -1.11% | -0.77% | -0.06% | +3.19% |
| 76 | 4 | base-p40624 | base-p27648 | 39289 | 39132 | +0.99% | -1.66% to +3.16% | +1.58% | -0.20% | +0.32% | +0.11% |
| 77 | 19 | base-p16608 | base-p6592 | 38960 | 39285 | -0.59% | -1.64% to +4.64% | +0.19% | -0.47% | +0.31% | +0.94% |
| 80 | 43 | base-p27360 | base-p37920 | 38334 | 38597 | +0.68% | -0.55% to +3.01% | +0.39% | +0.31% | +0.34% | +4.41% |
| 81 | 29 | base-p16960 | base-p6256 | 38052 | 38159 | +0.41% | -2.50% to +1.16% | -1.75% | +1.08% | +0.01% | +4.18% |
| 84 | 21 | base-p1088 | base-p22096 | 39811 | 40077 | -0.10% | -1.93% to +3.88% | +2.40% | -0.85% | +0.02% | +5.58% |
| 85 | 39 | base-p17376 | base-p7248 | 38847 | 39588 | +2.55% | -2.88% to +3.16% | +3.89% | +0.92% | +0.01% | +1.46% |
| 88 | 42 | base-p12560 | base-p9504 | 39452 | 39153 | -1.11% | -3.59% to +2.59% | -1.54% | -0.45% | +0.04% | +1.06% |
| 89 | 37 | base-p32832 | base-p29200 | 39139 | 39325 | +0.30% | -0.78% to +2.73% | -1.12% | +0.66% | -0.08% | -4.69% |
| 92 | 40 | base-p32176 | base-p35664 | 39899 | 39227 | -1.57% | -4.14% to +1.00% | -1.96% | -0.17% | -0.19% | -1.62% |
| 93 | 36 | base-p22192 | base-p832 | 37642 | 38694 | +2.42% | +0.26% to +4.80% | +3.32% | +1.94% | +0.36% | +5.95% |
| 96 | 28 | base-p6320 | base-p16928 | 39117 | 38367 | -1.90% | -4.55% to +2.20% | -2.59% | -1.40% | +0.23% | -3.11% |
| 97 | 44 | base-p38064 | base-p25440 | 38635 | 38469 | +0.69% | -5.29% to +2.56% | +0.27% | +0.90% | +0.44% | +1.69% |
| 100 | 26 | base-p21776 | base-p1440 | 38555 | 38482 | +0.70% | -2.83% to +1.22% | +4.57% | -1.19% | -0.01% | +0.86% |
| 101 | 34 | base-p37648 | base-p27008 | 39452 | 38964 | -1.24% | -3.03% to +4.38% | -3.18% | -0.15% | +0.25% | -1.88% |
| 104 | 15 | base-p10720 | base-p12528 | 38634 | 38816 | +0.47% | -1.55% to +1.55% | +1.36% | -0.01% | +0.11% | +6.24% |
| 105 | 52 | base-p12976 | base-p16256 | 39134 | 39946 | +3.06% | -3.49% to +5.30% | +6.50% | +1.22% | +0.15% | +4.80% |

## change-text: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.10% | +0.32% | -0.16% | -4.22% to +3.87% | -0.10% | +0.16% | -0.32% |
| cycles, user | +0.22% | +1.11% | -0.84% | -6.98% to +7.34% | -0.22% | +0.85% | -1.03% |
| cycles, kernel | -0.02% | +0.31% | -0.36% | -2.49% to +2.97% | +0.03% | +0.36% | -0.31% |
| instructions, user | +0.22% | +0.27% | +0.18% | -0.15% to +0.58% | -0.22% | -0.18% | -0.27% |
| L1 instruction-cache misses, user | -0.04% | +1.05% | -0.92% | -5.85% to +8.52% | +0.09% | +0.94% | -1.03% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 32 | base-p16304 | head-p16304 | 38334 | 39053 | +1.31% | -0.85% to +2.37% | +1.57% | +0.84% | +0.22% | +0.79% |
| 3 | 41 | base-p1856 | head-p1856 | 40187 | 38906 | -2.19% | -6.39% to +3.42% | -2.64% | -1.94% | +0.28% | -3.94% |
| 6 | 20 | base-p31408 | head-p31408 | 38632 | 38857 | +0.62% | -0.05% to +5.66% | +0.90% | +0.48% | +0.47% | -0.67% |
| 7 | 49 | base-p17728 | head-p17728 | 39845 | 38972 | -2.11% | -5.05% to +1.03% | -2.80% | -1.54% | +0.35% | -1.14% |
| 10 | 22 | base-p15888 | head-p15888 | 38666 | 38691 | +0.02% | -1.19% to +1.28% | +0.67% | -0.63% | +0.25% | -5.85% |
| 11 | 2 | base-p15120 | head-p15120 | 38573 | 38736 | +0.29% | -1.04% to +6.61% | +3.10% | -0.71% | +0.34% | +2.55% |
| 14 | 7 | base-p35808 | head-p35808 | 39137 | 39352 | +0.83% | -3.41% to +2.53% | -0.84% | +0.31% | -0.01% | +0.63% |
| 15 | 6 | base-p21008 | head-p21008 | 39340 | 39263 | -0.58% | -2.22% to +2.23% | -2.13% | +0.27% | +0.33% | -3.37% |
| 18 | 12 | base-p15536 | head-p15536 | 39114 | 38701 | -0.61% | -1.53% to +2.13% | -0.11% | -0.64% | +0.36% | +2.20% |
| 19 | 13 | base-p26176 | head-p26176 | 39919 | 38045 | -4.22% | -5.41% to -2.26% | -6.98% | -2.49% | +0.14% | +2.28% |
| 22 | 33 | base-p26944 | head-p26944 | 38826 | 39029 | +0.24% | -1.49% to +5.54% | +2.12% | -0.08% | +0.16% | +0.72% |
| 23 | 45 | base-p11840 | head-p11840 | 38686 | 39662 | +2.52% | -4.09% to +4.44% | +3.73% | +1.91% | -0.01% | -0.26% |
| 26 | 24 | base-p37296 | head-p37296 | 39707 | 38948 | -1.92% | -2.54% to +0.18% | -2.83% | -1.33% | +0.51% | -0.79% |
| 27 | 47 | base-p33248 | head-p33248 | 39110 | 39083 | -0.49% | -2.60% to +3.28% | -1.34% | -0.02% | -0.03% | -1.75% |
| 30 | 38 | base-p6672 | head-p6672 | 39116 | 39801 | +1.75% | +0.44% to +3.47% | +3.16% | +1.32% | -0.11% | +4.20% |
| 31 | 51 | base-p2272 | head-p2272 | 39124 | 39860 | +1.90% | -2.89% to +4.88% | +4.27% | +0.63% | -0.15% | +8.52% |
| 34 | 27 | base-p36576 | head-p36576 | 38856 | 39323 | +2.32% | -3.65% to +4.28% | +1.11% | +2.97% | +0.04% | -3.41% |
| 35 | 14 | base-p36880 | head-p36880 | 39408 | 38314 | -2.85% | -3.87% to +2.47% | -3.60% | -2.31% | +0.15% | -3.88% |
| 38 | 18 | base-p5904 | head-p5904 | 39427 | 39183 | +0.64% | -3.34% to +1.22% | +0.47% | +0.23% | +0.44% | +1.05% |
| 39 | 1 | base-p320 | head-p320 | 39684 | 39794 | +0.26% | -3.26% to +2.40% | -2.33% | +1.48% | -0.01% | -1.88% |
| 42 | 35 | base-p11488 | head-p11488 | 38946 | 39404 | +0.04% | -1.35% to +3.31% | +0.05% | +0.03% | +0.26% | -1.95% |
| 43 | 25 | base-p11072 | head-p11072 | 39808 | 38891 | -1.52% | -4.01% to -1.06% | -3.75% | -0.55% | +0.14% | +4.79% |
| 46 | 3 | base-p25824 | head-p25824 | 39893 | 38538 | -3.67% | -4.02% to -2.87% | -6.49% | -1.64% | +0.49% | +0.82% |
| 47 | 46 | base-p22544 | head-p22544 | 38588 | 39242 | +1.72% | -0.17% to +2.73% | +2.58% | +0.79% | +0.22% | +2.47% |
| 50 | 23 | base-p26592 | head-p26592 | 39148 | 38821 | -1.09% | -4.06% to +1.85% | -2.88% | +1.00% | +0.20% | -2.08% |
| 51 | 17 | base-p36160 | head-p36160 | 39475 | 38702 | -2.20% | -4.01% to -0.37% | -2.37% | -2.05% | +0.57% | -1.68% |
| 54 | 16 | base-p21424 | head-p21424 | 39742 | 38765 | -2.38% | -3.82% to -0.93% | -2.42% | -1.38% | +0.10% | -3.31% |
| 55 | 53 | base-p27712 | head-p27712 | 38551 | 39119 | +1.33% | -2.53% to +2.36% | +3.57% | -0.08% | +0.51% | +3.13% |
| 58 | 11 | base-p736 | head-p736 | 38705 | 39797 | +2.14% | +0.69% to +5.31% | +4.11% | +1.37% | +0.31% | -1.76% |
| 59 | 9 | base-p20288 | head-p20288 | 38855 | 38973 | -0.18% | -3.07% to +3.21% | -1.44% | +0.70% | +0.21% | -0.42% |
| 62 | 48 | base-p7088 | head-p7088 | 38820 | 38644 | -0.11% | -1.74% to +3.12% | -1.18% | +0.63% | +0.13% | +1.21% |
| 63 | 10 | base-p30992 | head-p30992 | 38889 | 38785 | +0.61% | -2.30% to +3.00% | +2.31% | -0.58% | +0.18% | +3.77% |
| 66 | 31 | base-p1504 | head-p1504 | 38777 | 39897 | +2.96% | +1.60% to +3.89% | +7.34% | +1.06% | +0.08% | +4.29% |
| 67 | 8 | base-p5552 | head-p5552 | 39465 | 39876 | +0.30% | -1.32% to +3.08% | +3.54% | -1.38% | +0.23% | +4.61% |
| 70 | 5 | base-p10304 | head-p10304 | 39066 | 38984 | +0.32% | -2.58% to +1.24% | +1.59% | -0.80% | +0.46% | +4.77% |
| 71 | 50 | base-p32528 | head-p32528 | 39579 | 39484 | -1.35% | -2.01% to +0.94% | -3.48% | +0.02% | +0.27% | -1.99% |
| 74 | 30 | base-p31760 | head-p31760 | 38502 | 39030 | +1.80% | -2.60% to +4.93% | +2.31% | +1.54% | +0.11% | +4.52% |
| 75 | 4 | base-p40624 | head-p40624 | 38570 | 38915 | +0.05% | -2.64% to +3.16% | -0.49% | +0.33% | +0.13% | -0.04% |
| 78 | 19 | base-p16608 | head-p16608 | 39307 | 39649 | +0.10% | -0.72% to +1.55% | +1.08% | -0.36% | +0.09% | +6.49% |
| 79 | 43 | base-p27360 | head-p27360 | 38481 | 38795 | +0.69% | -0.25% to +2.31% | +2.85% | -0.28% | +0.58% | +0.52% |
| 82 | 29 | base-p16960 | head-p16960 | 38946 | 38960 | -0.36% | -1.23% to +3.78% | +0.13% | +0.14% | +0.28% | +1.74% |
| 83 | 21 | base-p1088 | head-p1088 | 38527 | 38808 | +1.39% | -1.67% to +2.44% | +1.27% | +1.33% | +0.34% | -1.42% |
| 86 | 39 | base-p17376 | head-p17376 | 39149 | 39249 | +1.37% | -3.28% to +2.25% | +2.69% | +0.69% | +0.47% | -0.60% |
| 87 | 42 | base-p12560 | head-p12560 | 39320 | 38453 | -2.20% | -3.30% to +0.26% | -4.16% | -1.17% | +0.10% | -2.55% |
| 90 | 37 | base-p32832 | head-p32832 | 38949 | 38919 | -0.08% | -1.63% to +4.32% | +0.99% | -0.65% | +0.29% | -4.92% |
| 91 | 40 | base-p32176 | head-p32176 | 39338 | 38776 | +0.18% | -5.03% to +1.33% | -0.61% | +0.43% | +0.20% | -2.89% |
| 94 | 36 | base-p22192 | head-p22192 | 37853 | 38343 | +1.29% | -1.13% to +2.77% | +1.96% | +0.77% | +0.22% | +3.93% |
| 95 | 28 | base-p6320 | head-p6320 | 38221 | 38429 | +0.57% | -0.48% to +2.88% | +6.00% | -1.05% | +0.42% | -0.92% |
| 98 | 44 | base-p38064 | head-p38064 | 39535 | 38620 | -2.31% | -3.68% to +4.78% | -3.87% | -1.10% | +0.26% | +2.09% |
| 99 | 26 | base-p21776 | head-p21776 | 38627 | 40279 | +3.87% | +1.67% to +6.05% | +6.33% | +2.94% | +0.26% | +1.70% |
| 102 | 34 | base-p37648 | head-p37648 | 39467 | 38816 | -1.32% | -6.08% to +1.74% | -3.62% | -0.07% | +0.16% | -4.92% |
| 103 | 15 | base-p10720 | head-p10720 | 39421 | 38941 | -1.46% | -3.01% to -0.39% | -3.44% | -0.15% | +0.35% | +3.31% |
| 106 | 52 | base-p12976 | head-p12976 | 38868 | 38826 | -0.16% | -1.11% to -0.05% | +0.22% | -0.93% | +0.10% | -1.64% |

## Code aligned beyond 16 bytes

`base`: 4427 input sections in `.text` (by alignment: 1: 167, 4: 103, 8: 48, 16: 4109), 0 aligned beyond 16 bytes.

`head`: 4436 input sections in `.text` (by alignment: 1: 167, 4: 103, 8: 48, 16: 4118), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

