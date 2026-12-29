# serve-surface-tower: `tower` across placements, the gated run

Run sealed-v2-61316b3b-b3ad-48e3-b8e6-b01d3760d1b0, plan sha256 4708d120dcbda6e25381c5933780297d8d10a96abfab4b0069d88055cd83dc06, inputs sha256 b526aefb3d7dc642013bacbd1bc683db10e132133aaceecb2b7df833280274c3 (the 15 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 1970c8c130ef58e9d9d9ad06315b0623c42bb47b, head 01d93d2f102a2d9b2df4fc82160fd9280ded6cc0; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122906. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 834c5c67bf23001c00b973fcb6fe10e51946a7e3b82e0a56961a714bafbb1bd6, and link-orders.txt).

The workload as the plan declares it: GET /pipeline to the counted kit's configuration server-tower: a tower service of the probe's own on Server::serve_on, with no App. No type of it changed; its count is over the budget (+0.58%), because the compiler copies the request once more (kind 6). Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-tower, as recorded | 53 of 53 | +0.02% | +0.44% | -0.37% | |
| aa-tower, labels swapped | | -0.02% | +0.39% | -0.43% | A/A: **resolved** |
| change-tower | 53 of 53 | +0.45% | +0.78% | -0.19% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.91% to +2.81% (standard deviation 1.57%); the change's: -3.55% to +4.05%.

- The margin, `tower`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.018, p 0.784; Spearman's correlation with run order rho -2.8e-1, p 0.045; zero inside -0.37% to +0.44%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.57%; Shapiro-Wilk p 0.594, Anderson-Darling p 0.775; models kept: normal and smoothed
- +2% of total cycles is +10.40% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 38 of 53 (resolution: 38; margin: 38) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 38 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 35 | yes | no |
| Change: margin | 33rd value `< 0.02` | 37 | yes | no |

## aa-tower: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.02% | +0.44% | -0.37% | -3.91% to +2.81% | -0.02% | +0.39% | -0.43% |
| cycles, user | -0.19% | +1.48% | -1.68% | -16.04% to +12.88% | +0.55% | +1.75% | -1.13% |
| cycles, kernel | +0.08% | +0.33% | -0.22% | -1.97% to +1.80% | -0.08% | +0.22% | -0.32% |
| instructions, user | -0.00% | -0.00% | -0.00% | -0.13% to +0.07% | +0.00% | +0.00% | +0.00% |
| L1 instruction-cache misses, user | +1.35% | +2.02% | +0.59% | -7.79% to +10.34% | -1.31% | -0.58% | -1.96% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 12 | base-p15536 | base-p11808 | 28721 | 28287 | -0.17% | -3.64% to +3.54% | -3.45% | -0.22% | +0.07% | +0.59% |
| 4 | 11 | base-p736 | base-p22496 | 28474 | 28171 | -0.39% | -4.00% to +0.32% | -2.37% | -0.48% | -0.01% | -4.81% |
| 5 | 7 | base-p35808 | base-p32464 | 28878 | 28698 | -1.01% | -3.88% to +3.01% | +0.06% | -0.67% | -0.00% | -1.60% |
| 8 | 53 | base-p27712 | base-p40592 | 28940 | 28510 | -1.60% | -2.00% to +4.81% | -6.16% | +0.08% | -0.01% | -3.71% |
| 9 | 30 | base-p31760 | base-p36528 | 29200 | 29116 | +0.32% | -1.00% to +3.08% | +2.90% | -0.11% | +0.04% | -5.42% |
| 12 | 34 | base-p37648 | base-p27008 | 28380 | 28849 | +1.59% | -1.30% to +3.50% | +10.36% | -0.35% | +0.04% | +5.13% |
| 13 | 44 | base-p38064 | base-p25440 | 28380 | 27891 | -1.72% | -2.06% to -0.69% | -3.32% | -1.05% | +0.06% | +1.33% |
| 16 | 26 | base-p21776 | base-p1440 | 29079 | 28835 | -0.37% | -2.98% to +1.85% | -1.22% | +0.33% | -0.00% | -0.20% |
| 17 | 49 | base-p17728 | base-p5696 | 28732 | 28550 | +1.08% | -2.71% to +4.71% | +4.53% | +0.39% | -0.00% | -0.85% |
| 20 | 21 | base-p1088 | base-p22096 | 28663 | 28800 | +0.67% | -1.11% to +1.99% | +0.58% | +0.44% | -0.06% | +2.99% |
| 21 | 31 | base-p1504 | base-p20528 | 28102 | 28654 | +2.78% | -2.65% to +4.43% | +12.74% | +0.51% | -0.12% | +1.35% |
| 24 | 9 | base-p20288 | base-p7008 | 27750 | 28056 | +1.17% | -2.18% to +3.98% | +2.98% | +0.78% | -0.00% | +2.87% |
| 25 | 39 | base-p17376 | base-p7248 | 28055 | 27858 | +0.92% | -2.84% to +2.69% | +1.50% | +0.73% | -0.00% | -2.38% |
| 28 | 42 | base-p12560 | base-p9504 | 28517 | 29040 | +1.42% | -0.23% to +4.80% | +4.69% | +0.63% | -0.05% | +0.97% |
| 29 | 10 | base-p30992 | base-p33184 | 28683 | 28561 | +0.44% | -3.13% to +2.54% | +3.18% | -0.27% | +0.00% | +5.44% |
| 32 | 22 | base-p15888 | base-p11408 | 28274 | 28537 | +0.94% | -1.77% to +4.61% | +3.61% | +0.34% | +0.06% | +2.63% |
| 33 | 23 | base-p26592 | base-p37584 | 28247 | 28292 | +0.41% | -1.52% to +2.12% | +0.51% | +0.54% | -0.05% | +3.44% |
| 36 | 27 | base-p36576 | base-p31712 | 27929 | 28676 | +2.39% | +0.07% to +4.63% | +4.67% | +1.72% | +0.00% | +10.18% |
| 37 | 16 | base-p21424 | base-p1840 | 28025 | 28713 | +2.81% | +0.57% to +6.60% | +7.18% | +1.80% | -0.01% | +1.13% |
| 40 | 45 | base-p11840 | base-p12848 | 28467 | 29035 | +2.25% | -0.15% to +5.09% | +12.88% | +0.21% | -0.02% | +1.75% |
| 41 | 41 | base-p1856 | base-p23072 | 28765 | 28886 | -0.10% | -1.79% to +2.78% | +0.62% | +0.92% | +0.03% | -3.64% |
| 44 | 38 | base-p6672 | base-p16656 | 28404 | 27878 | -2.14% | -2.92% to -1.27% | -8.53% | -0.53% | -0.00% | -5.37% |
| 45 | 6 | base-p21008 | base-p2192 | 28314 | 28319 | +1.53% | -2.92% to +4.60% | +8.04% | +0.14% | +0.06% | +2.64% |
| 48 | 32 | base-p16304 | base-p12080 | 28455 | 28732 | +2.32% | -2.66% to +3.90% | +4.95% | +1.12% | -0.00% | +1.91% |
| 49 | 5 | base-p10304 | base-p12880 | 28547 | 27855 | -2.73% | -4.40% to -2.03% | -10.75% | -1.97% | -0.02% | -7.79% |
| 52 | 46 | base-p22544 | base-p3376 | 28841 | 28642 | -0.85% | -2.40% to +3.89% | -1.67% | -0.55% | -0.00% | -3.66% |
| 53 | 43 | base-p27360 | base-p37920 | 28462 | 28981 | +1.82% | -3.12% to +5.38% | +4.88% | +1.08% | -0.02% | +2.15% |
| 56 | 20 | base-p31408 | base-p32768 | 28669 | 28737 | +0.51% | -0.86% to +1.87% | +3.66% | +0.22% | +0.05% | +1.52% |
| 57 | 1 | base-p320 | base-p22848 | 28818 | 28373 | -0.88% | -4.52% to +2.22% | -2.63% | -0.47% | -0.01% | +0.72% |
| 60 | 52 | base-p12976 | base-p16256 | 28957 | 28662 | -0.40% | -2.22% to +1.66% | -2.31% | +0.45% | -0.00% | +3.21% |
| 61 | 51 | base-p2272 | base-p21632 | 28271 | 28328 | +0.98% | -1.77% to +4.47% | +1.48% | +0.96% | +0.00% | -0.31% |
| 64 | 40 | base-p32176 | base-p35664 | 28806 | 28377 | -0.27% | -4.74% to +6.68% | +0.96% | -0.53% | -0.00% | +3.98% |
| 65 | 35 | base-p11488 | base-p14400 | 27182 | 27521 | +1.71% | -4.35% to +4.30% | +8.44% | +0.35% | +0.00% | +10.34% |
| 68 | 15 | base-p10720 | base-p12528 | 28215 | 27757 | -1.11% | -3.62% to +0.41% | -3.63% | -0.41% | -0.04% | +5.50% |
| 69 | 36 | base-p22192 | base-p832 | 28129 | 28617 | +1.49% | -1.75% to +2.75% | +3.32% | +0.03% | +0.05% | +5.53% |
| 72 | 3 | base-p25824 | base-p38336 | 28762 | 28155 | -1.77% | -4.38% to +0.37% | -4.79% | -1.00% | +0.05% | -3.64% |
| 73 | 8 | base-p5552 | base-p17680 | 28403 | 28128 | +0.33% | -6.44% to +1.75% | -1.64% | +0.01% | -0.00% | +1.54% |
| 76 | 19 | base-p16608 | base-p6592 | 29098 | 28002 | -3.91% | -4.65% to +4.84% | -16.04% | -0.73% | +0.00% | -6.30% |
| 77 | 29 | base-p16960 | base-p6256 | 28243 | 28224 | -1.17% | -1.89% to +1.79% | -1.03% | -1.05% | -0.06% | +0.10% |
| 80 | 24 | base-p37296 | base-p26896 | 28201 | 28234 | +0.02% | -2.17% to +0.86% | -2.16% | +0.24% | -0.02% | +3.03% |
| 81 | 37 | base-p32832 | base-p29200 | 27900 | 27941 | +0.14% | -0.33% to +3.61% | -0.19% | +0.50% | -0.02% | -3.23% |
| 84 | 2 | base-p15120 | base-p12160 | 28305 | 27838 | -1.01% | -4.61% to +1.35% | -3.84% | -0.34% | -0.06% | -3.96% |
| 85 | 48 | base-p7088 | base-p19312 | 28576 | 28504 | -0.13% | -2.29% to +2.98% | -1.68% | +0.09% | -0.00% | +4.51% |
| 88 | 18 | base-p5904 | base-p17280 | 28998 | 28082 | -2.69% | -7.00% to -0.07% | -9.97% | -0.90% | +0.00% | -0.50% |
| 89 | 33 | base-p26944 | base-p39424 | 28746 | 28742 | +0.28% | -3.03% to +3.15% | -0.50% | -0.41% | -0.00% | +2.02% |
| 92 | 17 | base-p36160 | base-p32064 | 28056 | 27730 | -1.26% | -5.28% to +6.04% | -2.33% | -1.03% | +0.01% | -0.10% |
| 93 | 13 | base-p26176 | base-p38000 | 27964 | 28184 | +1.25% | -0.29% to +4.72% | +5.30% | +0.39% | +0.01% | +3.21% |
| 96 | 25 | base-p11072 | base-p16224 | 29211 | 28275 | -2.62% | -7.13% to -0.44% | -6.47% | -1.54% | -0.00% | -3.91% |
| 97 | 50 | base-p32528 | base-p34240 | 28432 | 28369 | -0.41% | -2.08% to +1.58% | -3.90% | +0.45% | -0.06% | +6.09% |
| 100 | 14 | base-p36880 | base-p27312 | 29134 | 28647 | -0.16% | -4.02% to +1.82% | -2.48% | -0.04% | -0.13% | +4.79% |
| 101 | 4 | base-p40624 | base-p27648 | 29086 | 28313 | -2.66% | -3.17% to -2.16% | -6.08% | -1.42% | -0.00% | +1.01% |
| 104 | 47 | base-p33248 | base-p31856 | 28668 | 28750 | +1.67% | -2.63% to +3.29% | +3.38% | +1.02% | -0.09% | +1.41% |
| 105 | 28 | base-p6320 | base-p16928 | 28924 | 28514 | -2.01% | -2.28% to +1.02% | -8.76% | -0.16% | -0.03% | +2.02% |

## change-tower: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.45% | +0.78% | -0.19% | -3.55% to +4.05% | -0.44% | +0.19% | -0.76% |
| cycles, user | +1.19% | +3.76% | -0.96% | -13.69% to +17.46% | -1.18% | +1.17% | -3.42% |
| cycles, kernel | -0.04% | +0.20% | -0.30% | -1.56% to +2.41% | +0.04% | +0.30% | -0.20% |
| instructions, user | +0.60% | +0.60% | +0.60% | +0.50% to +0.69% | -0.60% | -0.60% | -0.60% |
| L1 instruction-cache misses, user | +1.70% | +2.45% | -0.14% | -6.56% to +9.60% | -1.64% | +0.15% | -2.38% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 12 | base-p15536 | head-p15536 | 28280 | 29469 | +3.60% | +3.04% to +5.98% | +15.12% | +1.00% | +0.59% | +5.40% |
| 3 | 11 | base-p736 | head-p736 | 28536 | 28414 | -0.42% | -2.36% to +0.84% | -1.20% | +0.34% | +0.55% | +0.33% |
| 6 | 7 | base-p35808 | head-p35808 | 27833 | 28773 | +3.65% | +1.47% to +4.33% | +17.46% | +0.25% | +0.66% | +2.53% |
| 7 | 53 | base-p27712 | head-p27712 | 28656 | 28494 | -1.64% | -3.93% to +2.93% | -7.36% | -0.11% | +0.61% | -1.77% |
| 10 | 30 | base-p31760 | head-p31760 | 28778 | 28620 | -1.50% | -1.68% to +1.91% | -3.76% | -0.78% | +0.65% | -3.12% |
| 11 | 34 | base-p37648 | head-p37648 | 28713 | 28302 | -1.61% | -3.83% to +0.29% | -2.23% | -1.47% | +0.59% | -1.23% |
| 14 | 44 | base-p38064 | head-p38064 | 28393 | 28546 | +0.59% | -4.13% to +4.85% | -0.96% | -0.50% | +0.61% | -3.99% |
| 15 | 26 | base-p21776 | head-p21776 | 28248 | 27552 | -3.05% | -5.13% to -0.16% | -11.64% | -0.95% | +0.60% | -5.17% |
| 18 | 49 | base-p17728 | head-p17728 | 28006 | 28540 | +1.49% | +0.41% to +4.79% | +5.77% | +1.23% | +0.60% | +8.44% |
| 19 | 21 | base-p1088 | head-p1088 | 29149 | 28371 | -3.39% | -8.16% to -1.12% | -13.69% | -0.82% | +0.60% | -6.56% |
| 22 | 31 | base-p1504 | head-p1504 | 28528 | 28848 | +2.52% | -3.83% to +4.34% | +9.76% | +0.75% | +0.61% | -2.33% |
| 23 | 9 | base-p20288 | head-p20288 | 28799 | 28181 | -1.24% | -3.50% to -0.34% | -7.05% | +0.50% | +0.66% | +0.53% |
| 26 | 39 | base-p17376 | head-p17376 | 28595 | 28661 | -0.19% | -2.97% to +0.50% | +1.19% | -0.53% | +0.60% | -5.31% |
| 27 | 42 | base-p12560 | head-p12560 | 28382 | 28042 | -3.00% | -4.67% to +1.43% | -9.94% | -1.27% | +0.50% | +2.46% |
| 30 | 10 | base-p30992 | head-p30992 | 28798 | 29193 | +1.84% | -0.60% to +3.50% | +7.20% | +0.40% | +0.53% | +1.74% |
| 31 | 22 | base-p15888 | head-p15888 | 28898 | 28186 | -1.06% | -5.77% to +1.55% | +2.53% | -1.13% | +0.62% | +1.70% |
| 34 | 23 | base-p26592 | head-p26592 | 27677 | 27965 | +0.45% | -0.38% to +4.52% | +3.18% | +0.31% | +0.60% | +3.07% |
| 35 | 27 | base-p36576 | head-p36576 | 27943 | 28342 | +0.47% | -0.62% to +5.41% | -3.10% | +1.40% | +0.60% | +3.91% |
| 38 | 16 | base-p21424 | head-p21424 | 28104 | 28540 | +1.55% | -2.83% to +5.42% | +5.39% | +0.72% | +0.53% | +2.49% |
| 39 | 45 | base-p11840 | head-p11840 | 28061 | 28508 | +0.78% | -0.73% to +2.65% | +5.03% | -0.44% | +0.60% | +0.82% |
| 42 | 41 | base-p1856 | head-p1856 | 29155 | 29631 | +1.67% | +0.69% to +2.34% | +2.13% | +1.84% | +0.60% | +2.07% |
| 43 | 38 | base-p6672 | head-p6672 | 28669 | 29237 | +1.48% | -1.74% to +3.74% | +10.41% | +0.03% | +0.65% | +2.29% |
| 46 | 6 | base-p21008 | head-p21008 | 27942 | 28258 | -0.66% | -2.32% to +4.12% | -2.30% | -0.23% | +0.60% | -4.60% |
| 47 | 32 | base-p16304 | head-p16304 | 28557 | 29334 | +2.53% | -0.19% to +4.39% | +10.84% | +0.29% | +0.58% | +6.04% |
| 50 | 5 | base-p10304 | head-p10304 | 28474 | 28738 | +0.77% | -1.04% to +2.28% | +0.56% | +0.62% | +0.55% | -3.83% |
| 51 | 46 | base-p22544 | head-p22544 | 28963 | 28507 | -1.57% | -5.00% to +0.95% | -6.17% | -0.38% | +0.63% | -5.59% |
| 54 | 43 | base-p27360 | head-p27360 | 28751 | 28574 | -0.13% | -1.34% to +0.85% | -0.63% | +0.02% | +0.60% | -1.04% |
| 55 | 20 | base-p31408 | head-p31408 | 28381 | 27954 | -1.74% | -2.54% to +1.15% | -5.80% | -0.41% | +0.60% | +0.43% |
| 58 | 1 | base-p320 | head-p320 | 28172 | 28660 | +1.23% | +0.21% to +3.30% | +4.12% | +0.35% | +0.54% | -0.14% |
| 59 | 52 | base-p12976 | head-p12976 | 28103 | 28774 | +1.53% | +0.05% to +6.64% | +9.35% | +0.15% | +0.60% | +9.60% |
| 62 | 51 | base-p2272 | head-p2272 | 28427 | 28815 | +1.54% | -1.18% to +5.29% | +0.56% | +1.34% | +0.66% | -0.18% |
| 63 | 40 | base-p32176 | head-p32176 | 28370 | 28499 | +0.47% | -2.97% to +2.97% | +1.78% | +0.13% | +0.60% | +2.45% |
| 66 | 35 | base-p11488 | head-p11488 | 28194 | 27879 | -1.34% | -3.08% to +0.48% | -1.51% | -1.23% | +0.60% | +3.21% |
| 67 | 15 | base-p10720 | head-p10720 | 27297 | 27480 | +0.61% | -1.02% to +4.44% | +3.76% | -0.05% | +0.54% | +3.59% |
| 70 | 36 | base-p22192 | head-p22192 | 28409 | 28950 | +1.91% | +0.29% to +4.16% | +11.68% | -0.04% | +0.61% | +6.35% |
| 71 | 3 | base-p25824 | head-p25824 | 28368 | 28144 | +0.03% | -2.07% to +1.51% | +4.04% | -0.83% | +0.69% | +6.83% |
| 74 | 8 | base-p5552 | head-p5552 | 28479 | 27839 | -2.85% | -4.73% to +4.87% | -10.23% | -1.13% | +0.60% | +1.87% |
| 75 | 19 | base-p16608 | head-p16608 | 28459 | 28841 | +0.41% | -1.64% to +6.23% | +5.05% | -0.31% | +0.61% | -1.25% |
| 78 | 29 | base-p16960 | head-p16960 | 27583 | 28200 | +1.18% | -0.03% to +4.19% | +3.25% | +1.01% | +0.61% | +3.16% |
| 79 | 24 | base-p37296 | head-p37296 | 29246 | 28438 | -1.58% | -4.74% to +0.31% | -8.58% | +0.23% | +0.60% | -2.23% |
| 82 | 37 | base-p32832 | head-p32832 | 27799 | 28845 | +4.05% | +1.18% to +7.78% | +10.33% | +2.41% | +0.61% | -6.05% |
| 83 | 2 | base-p15120 | head-p15120 | 28871 | 28757 | -1.32% | -3.00% to +3.59% | -3.77% | -0.73% | +0.60% | -1.74% |
| 86 | 48 | base-p7088 | head-p7088 | 28472 | 28421 | -0.13% | -1.08% to +0.55% | -0.03% | -0.08% | +0.55% | +3.05% |
| 87 | 18 | base-p5904 | head-p5904 | 28940 | 29041 | -0.00% | -1.24% to +1.78% | +0.50% | -0.10% | +0.61% | +3.99% |
| 90 | 33 | base-p26944 | head-p26944 | 29144 | 28110 | -3.55% | -6.17% to -0.49% | -11.19% | -1.56% | +0.60% | -4.95% |
| 91 | 17 | base-p36160 | head-p36160 | 29006 | 28725 | -0.70% | -3.21% to +3.96% | -5.13% | +0.06% | +0.61% | -0.85% |
| 94 | 13 | base-p26176 | head-p26176 | 28766 | 29275 | +1.06% | -1.52% to +6.09% | +3.90% | +0.80% | +0.61% | +2.71% |
| 95 | 25 | base-p11072 | head-p11072 | 28951 | 29197 | +0.86% | -2.52% to +6.35% | +6.42% | -0.54% | +0.60% | +6.55% |
| 98 | 50 | base-p32528 | head-p32528 | 28293 | 29116 | +3.40% | -3.26% to +6.11% | +12.56% | +1.35% | +0.54% | +0.39% |
| 99 | 14 | base-p36880 | head-p36880 | 28127 | 28387 | +1.53% | -1.95% to +3.63% | +9.10% | -0.30% | +0.55% | +4.14% |
| 102 | 4 | base-p40624 | head-p40624 | 28707 | 28268 | -0.53% | -5.11% to +1.22% | -3.56% | -0.65% | +0.60% | +2.19% |
| 103 | 47 | base-p33248 | head-p33248 | 28394 | 28828 | +1.54% | +1.10% to +1.95% | +6.76% | +0.20% | +0.61% | +6.00% |
| 106 | 28 | base-p6320 | head-p6320 | 29330 | 28881 | -2.38% | -3.13% to +1.54% | -9.50% | -0.42% | +0.60% | -2.96% |

## Code aligned beyond 16 bytes

`base`: 6103 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5698), 0 aligned beyond 16 bytes.

`head`: 6064 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5659), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

