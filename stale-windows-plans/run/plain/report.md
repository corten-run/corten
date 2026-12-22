# stale-windows: `plain` across placements, the gated run

Run sealed-v2-b609943b-315b-4339-8267-f464f4e9b4d9, plan sha256 f142210a3a9cdc9aedee59b90006a2450ac499136485043eadcffdd2d5d4f5e5, inputs sha256 015763fed1e308db2f7a5381af1edfc6e5ec8c9f3e90591e4dd0b715046c9f75 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 05610297796ba6b354668eb8fcca7d5891686744, head 37f617f4d43493bbff0a12fdd1063e76fdb463c8; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122212. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 78115de95c08322bafebc89d79a908f719c16467e623b45d741fa91b28fda6e4, and link-orders.txt).

The workload as the plan declares it: GET /private, the same page for one visitor, not kept, with no middleware: the whole of a page's request. Head's shared state, which every request reads, is 504 bytes from 488 (kind 3); this request keeps nothing and is given nothing kept. Ordinary class (Choice 72): a short nonwaiting GET with no pipelining and no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-plain, as recorded | 53 of 53 | -0.02% | +0.27% | -0.30% | |
| aa-plain, labels swapped | | +0.03% | +0.32% | -0.26% | A/A: **resolved** |
| change-plain | 53 of 53 | -0.03% | +0.15% | -0.80% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -5.05% to +3.89% (standard deviation 1.64%); the change's: -4.99% to +3.29%.

- The margin, `plain`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -6.3e-2, p 0.731; Spearman's correlation with run order rho -4.8e-2, p 0.736; zero inside -0.30% to +0.27%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.64%; Shapiro-Wilk p 0.079, Anderson-Darling p 0.021; models kept: smoothed
- +2% of total cycles is +4.54% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 37 of 53 (resolution: 37; margin: 37) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 37 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 37 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 36 | yes | no |

## aa-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.02% | +0.27% | -0.30% | -5.05% to +3.89% | +0.03% | +0.32% | -0.26% |
| cycles, user | -0.22% | +0.04% | -0.67% | -6.74% to +5.94% | +0.25% | +0.68% | -0.04% |
| cycles, kernel | -0.10% | +0.50% | -0.42% | -3.71% to +2.29% | +0.11% | +0.43% | -0.49% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.01% to +0.01% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.38% | +0.59% | -1.63% | -7.74% to +7.40% | -0.38% | +1.66% | -0.58% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 49 | base-p17728 | base-p5696 | 45493 | 45078 | -0.30% | -3.06% to +2.52% | -0.10% | -0.46% | +0.00% | -1.40% |
| 4 | 35 | base-p11488 | base-p14400 | 45224 | 45486 | -0.24% | -1.67% to +2.42% | -0.15% | -0.17% | +0.00% | -1.66% |
| 5 | 23 | base-p26592 | base-p37584 | 45332 | 45229 | -0.49% | -1.43% to +1.24% | -0.79% | -0.05% | +0.00% | -3.15% |
| 8 | 2 | base-p15120 | base-p12160 | 46143 | 45929 | -0.05% | -3.06% to +0.38% | -0.22% | +0.08% | -0.00% | -2.31% |
| 9 | 34 | base-p37648 | base-p27008 | 44083 | 45215 | +2.57% | +0.37% to +6.63% | +3.70% | +1.70% | +0.01% | -4.59% |
| 12 | 25 | base-p11072 | base-p16224 | 45697 | 45095 | -1.44% | -3.90% to +0.13% | -0.47% | -2.19% | -0.00% | +0.24% |
| 13 | 14 | base-p36880 | base-p27312 | 44852 | 45354 | +1.02% | -1.77% to +1.18% | +1.13% | -0.23% | +0.00% | +5.14% |
| 16 | 10 | base-p30992 | base-p33184 | 45719 | 46249 | +0.54% | -0.33% to +1.93% | +1.34% | -0.08% | +0.00% | +1.97% |
| 17 | 52 | base-p12976 | base-p16256 | 44537 | 44556 | +0.04% | -1.39% to +0.49% | -0.70% | +0.43% | +0.01% | +3.34% |
| 20 | 46 | base-p22544 | base-p3376 | 45211 | 44864 | -1.58% | -1.62% to +3.47% | -2.23% | -0.84% | -0.01% | +0.50% |
| 21 | 17 | base-p36160 | base-p32064 | 44987 | 44777 | -0.47% | -2.00% to +0.50% | +0.04% | -0.52% | -0.00% | -2.93% |
| 24 | 11 | base-p736 | base-p22496 | 44472 | 44648 | +0.45% | -0.79% to +3.06% | -1.19% | +1.74% | +0.00% | -2.75% |
| 25 | 47 | base-p33248 | base-p31856 | 44875 | 44685 | +0.79% | -3.27% to +2.18% | +2.10% | -0.24% | +0.00% | -5.82% |
| 28 | 45 | base-p11840 | base-p12848 | 44612 | 45805 | +2.69% | -0.04% to +3.89% | +2.92% | +2.12% | +0.00% | -1.63% |
| 29 | 27 | base-p36576 | base-p31712 | 44949 | 45615 | +0.94% | -0.11% to +4.31% | +0.96% | +0.95% | +0.00% | +1.77% |
| 32 | 13 | base-p26176 | base-p38000 | 44088 | 45540 | +2.77% | +2.32% to +3.70% | +5.58% | +0.98% | +0.00% | +5.08% |
| 33 | 26 | base-p21776 | base-p1440 | 45088 | 45194 | -0.31% | -2.42% to +2.05% | -1.56% | +0.69% | -0.00% | -5.91% |
| 36 | 36 | base-p22192 | base-p832 | 45190 | 45048 | -0.58% | -1.22% to +2.30% | -0.47% | -0.34% | +0.00% | +0.51% |
| 37 | 8 | base-p5552 | base-p17680 | 45780 | 46072 | +0.04% | -1.61% to +1.29% | -0.53% | +0.49% | -0.00% | +2.27% |
| 40 | 19 | base-p16608 | base-p6592 | 44801 | 45410 | +1.62% | +0.44% to +2.69% | +2.01% | +1.02% | +0.00% | +1.58% |
| 41 | 1 | base-p320 | base-p22848 | 43823 | 45535 | +3.89% | +1.87% to +4.57% | +4.89% | +2.29% | +0.00% | +6.16% |
| 44 | 30 | base-p31760 | base-p36528 | 44862 | 44238 | -2.74% | -5.12% to +0.55% | -5.78% | -0.30% | -0.00% | -3.29% |
| 45 | 38 | base-p6672 | base-p16656 | 45605 | 45369 | +0.33% | -2.00% to +2.45% | +1.34% | -0.46% | +0.00% | +1.61% |
| 48 | 20 | base-p31408 | base-p32768 | 45999 | 44690 | -3.52% | -4.17% to -0.14% | -4.53% | -2.14% | -0.00% | -3.38% |
| 49 | 15 | base-p10720 | base-p12528 | 45797 | 45816 | +0.11% | -2.31% to +1.95% | -0.97% | +0.99% | -0.00% | +5.05% |
| 52 | 37 | base-p32832 | base-p29200 | 45312 | 45503 | +0.33% | -1.84% to +2.77% | -0.21% | +0.75% | +0.01% | +3.24% |
| 53 | 18 | base-p5904 | base-p17280 | 45692 | 45116 | -1.27% | -1.76% to -0.86% | -2.35% | -0.42% | -0.00% | +0.49% |
| 56 | 32 | base-p16304 | base-p12080 | 45802 | 45076 | -1.24% | -3.53% to +0.78% | -1.49% | -1.04% | -0.00% | -1.38% |
| 57 | 21 | base-p1088 | base-p22096 | 44941 | 45287 | +0.27% | -1.20% to +1.70% | -0.21% | +0.56% | +0.00% | +0.45% |
| 60 | 42 | base-p12560 | base-p9504 | 45606 | 45281 | -1.12% | -3.66% to +0.25% | -2.31% | -0.63% | -0.00% | -1.93% |
| 61 | 39 | base-p17376 | base-p7248 | 45589 | 45665 | -0.30% | -2.75% to +2.18% | -0.68% | -0.77% | -0.00% | -7.74% |
| 64 | 24 | base-p37296 | base-p26896 | 44536 | 45306 | +0.53% | -0.46% to +5.14% | +0.57% | +0.50% | +0.00% | +4.80% |
| 65 | 16 | base-p21424 | base-p1840 | 45950 | 45715 | -0.17% | -1.95% to +0.47% | -0.44% | -0.49% | -0.00% | -2.26% |
| 68 | 44 | base-p38064 | base-p25440 | 45629 | 44105 | -2.80% | -4.88% to -1.57% | -4.54% | -1.43% | +0.00% | -4.90% |
| 69 | 7 | base-p35808 | base-p32464 | 45506 | 45382 | -0.78% | -2.40% to +1.26% | -0.67% | -0.65% | -0.00% | +4.79% |
| 72 | 22 | base-p15888 | base-p11408 | 45532 | 45121 | -2.10% | -2.98% to +1.31% | -2.30% | -0.91% | -0.00% | -5.01% |
| 73 | 40 | base-p32176 | base-p35664 | 45337 | 44655 | -1.45% | -2.53% to -1.03% | -2.22% | -1.19% | +0.00% | -2.77% |
| 76 | 43 | base-p27360 | base-p37920 | 44885 | 44973 | +0.20% | -1.60% to +2.08% | +1.95% | -1.19% | -0.00% | +0.55% |
| 77 | 3 | base-p25824 | base-p38336 | 45454 | 45481 | -0.19% | -2.18% to +1.18% | -1.08% | +0.51% | -0.00% | -4.40% |
| 80 | 4 | base-p40624 | base-p27648 | 45743 | 45379 | -1.17% | -2.53% to +0.20% | -0.61% | -1.61% | -0.00% | -4.47% |
| 81 | 29 | base-p16960 | base-p6256 | 45009 | 45499 | +1.55% | -3.15% to +3.31% | +1.85% | +1.32% | +0.00% | +1.92% |
| 84 | 53 | base-p27712 | base-p40592 | 44753 | 46117 | +2.86% | +1.64% to +3.68% | +5.94% | +0.57% | +0.00% | +2.23% |
| 85 | 48 | base-p7088 | base-p19312 | 45596 | 45903 | +0.68% | -0.13% to +3.83% | +0.83% | +0.69% | +0.00% | +3.02% |
| 88 | 6 | base-p21008 | base-p2192 | 45572 | 45790 | +0.02% | -3.00% to +6.32% | -1.01% | +0.84% | +0.01% | -5.35% |
| 89 | 12 | base-p15536 | base-p11808 | 45603 | 45217 | -0.02% | -2.72% to +1.73% | -1.36% | +1.03% | -0.00% | +0.59% |
| 92 | 28 | base-p6320 | base-p16928 | 46203 | 45665 | -0.40% | -3.33% to +1.36% | -0.21% | -0.56% | -0.00% | -1.52% |
| 93 | 9 | base-p20288 | base-p7008 | 45538 | 46465 | +2.14% | +0.65% to +3.33% | +2.70% | +1.40% | +0.00% | +7.40% |
| 96 | 5 | base-p10304 | base-p12880 | 45404 | 44436 | -0.25% | -3.93% to +0.75% | +0.17% | -0.90% | -0.00% | +3.24% |
| 97 | 31 | base-p1504 | base-p20528 | 46375 | 45792 | -1.22% | -5.75% to +0.59% | -1.67% | -1.18% | -0.01% | -0.43% |
| 100 | 33 | base-p26944 | base-p39424 | 45595 | 45380 | +0.29% | -3.98% to +1.83% | +0.81% | -0.10% | +0.00% | +1.85% |
| 101 | 51 | base-p2272 | base-p21632 | 45325 | 46122 | +0.51% | +0.15% to +5.88% | +0.38% | +0.77% | +0.00% | +1.40% |
| 104 | 50 | base-p32528 | base-p34240 | 46366 | 44765 | -5.05% | -6.80% to +0.01% | -6.74% | -3.71% | -0.00% | -7.05% |
| 105 | 41 | base-p1856 | base-p23072 | 45269 | 46125 | +2.65% | +0.41% to +3.36% | +2.86% | +1.90% | +0.00% | +0.38% |

## change-plain: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.03% | +0.15% | -0.80% | -4.99% to +3.29% | +0.06% | +0.82% | -0.15% |
| cycles, user | -0.09% | +0.34% | -0.91% | -7.03% to +5.71% | +0.10% | +0.96% | -0.29% |
| cycles, kernel | -0.24% | +0.01% | -0.47% | -3.37% to +1.93% | +0.25% | +0.47% | -0.01% |
| instructions, user | +0.01% | +0.01% | +0.01% | +0.01% to +0.02% | -0.01% | -0.01% | -0.01% |
| L1 instruction-cache misses, user | -0.37% | +0.62% | -1.09% | -6.29% to +16.76% | +0.39% | +1.11% | -0.59% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 49 | base-p17728 | head-p17728 | 44378 | 44727 | -0.06% | -1.10% to +3.25% | +1.25% | -1.07% | +0.01% | -4.91% |
| 3 | 35 | base-p11488 | head-p11488 | 45229 | 44492 | -1.04% | -2.76% to +0.06% | -2.66% | +0.04% | +0.01% | -5.18% |
| 6 | 23 | base-p26592 | head-p26592 | 45152 | 44306 | -1.87% | -3.40% to -1.11% | -1.91% | -1.97% | +0.01% | -3.06% |
| 7 | 2 | base-p15120 | head-p15120 | 46260 | 45692 | -0.84% | -3.73% to +0.22% | -1.04% | -0.77% | +0.01% | -1.24% |
| 10 | 34 | base-p37648 | head-p37648 | 44851 | 45367 | +0.36% | -0.63% to +2.05% | +0.28% | -0.09% | +0.01% | +0.36% |
| 11 | 25 | base-p11072 | head-p11072 | 45410 | 45810 | +0.15% | -0.21% to +2.04% | +0.97% | -0.09% | +0.01% | +3.96% |
| 14 | 14 | base-p36880 | head-p36880 | 44876 | 45770 | +1.63% | -0.13% to +5.35% | +4.18% | -0.30% | +0.01% | +16.76% |
| 15 | 10 | base-p30992 | head-p30992 | 45219 | 44492 | -1.43% | -3.05% to -0.77% | -2.37% | -0.86% | +0.01% | -4.28% |
| 18 | 52 | base-p12976 | head-p12976 | 45220 | 45484 | +0.11% | -0.34% to +1.51% | +0.22% | +0.01% | +0.01% | -1.96% |
| 19 | 46 | base-p22544 | head-p22544 | 45205 | 45719 | +2.24% | -1.09% to +3.60% | +3.07% | +1.55% | +0.01% | +3.74% |
| 22 | 17 | base-p36160 | head-p36160 | 44983 | 45545 | +0.77% | -0.04% to +2.08% | +2.23% | -0.27% | +0.01% | -0.43% |
| 23 | 11 | base-p736 | head-p736 | 45273 | 46028 | +1.52% | +1.32% to +2.10% | +4.15% | -0.34% | +0.01% | +5.18% |
| 26 | 47 | base-p33248 | head-p33248 | 44605 | 46036 | +3.29% | +0.23% to +5.45% | +5.71% | +1.93% | +0.02% | +1.68% |
| 27 | 45 | base-p11840 | head-p11840 | 44524 | 45253 | +0.21% | -2.53% to +3.88% | -0.87% | +1.06% | +0.01% | +0.94% |
| 30 | 27 | base-p36576 | head-p36576 | 45223 | 45308 | +0.17% | -2.03% to +3.12% | +0.29% | +0.07% | +0.01% | -2.70% |
| 31 | 13 | base-p26176 | head-p26176 | 44604 | 44793 | +0.15% | -2.03% to +3.04% | +0.87% | -0.24% | +0.01% | -0.93% |
| 34 | 26 | base-p21776 | head-p21776 | 46664 | 44260 | -4.99% | -7.03% to -1.28% | -7.03% | -3.37% | +0.01% | -5.52% |
| 35 | 36 | base-p22192 | head-p22192 | 44997 | 45663 | +1.70% | +0.38% to +2.29% | +3.58% | +0.14% | +0.01% | -0.37% |
| 38 | 8 | base-p5552 | head-p5552 | 45435 | 45315 | -0.80% | -4.05% to +1.72% | -1.68% | -0.11% | +0.01% | +5.74% |
| 39 | 19 | base-p16608 | head-p16608 | 45373 | 44905 | -1.16% | -2.26% to +2.47% | -0.09% | -1.99% | +0.01% | +1.10% |
| 42 | 1 | base-p320 | head-p320 | 44065 | 45387 | +2.33% | +0.61% to +3.52% | +3.98% | +1.05% | +0.01% | +3.02% |
| 43 | 30 | base-p31760 | head-p31760 | 44960 | 44070 | -2.17% | -2.62% to -1.85% | -4.17% | -0.81% | +0.01% | -2.53% |
| 46 | 38 | base-p6672 | head-p6672 | 44901 | 44996 | -0.17% | -2.12% to +0.76% | -0.68% | +0.07% | +0.01% | -1.86% |
| 47 | 20 | base-p31408 | head-p31408 | 45929 | 45571 | -0.93% | -4.31% to +1.22% | -0.98% | -1.59% | +0.01% | +0.01% |
| 50 | 15 | base-p10720 | head-p10720 | 45398 | 45552 | +0.90% | -1.53% to +1.98% | +0.52% | +0.72% | +0.01% | +4.18% |
| 51 | 37 | base-p32832 | head-p32832 | 45578 | 44781 | -2.17% | -5.82% to +1.54% | -2.25% | -2.11% | +0.01% | -0.30% |
| 54 | 18 | base-p5904 | head-p5904 | 45970 | 44879 | -2.78% | -3.22% to -1.23% | -3.34% | -2.11% | +0.01% | -0.95% |
| 55 | 32 | base-p16304 | head-p16304 | 45897 | 45860 | -0.03% | -2.54% to +2.84% | +0.34% | -0.18% | +0.01% | -2.67% |
| 58 | 21 | base-p1088 | head-p1088 | 45527 | 44927 | -1.61% | -4.28% to -0.19% | -2.43% | -0.95% | +0.01% | -6.29% |
| 59 | 42 | base-p12560 | head-p12560 | 45411 | 45437 | +0.06% | -3.48% to +3.55% | -0.76% | +0.71% | +0.01% | -0.88% |
| 62 | 39 | base-p17376 | head-p17376 | 44982 | 45088 | +0.06% | -1.42% to +3.15% | +1.27% | -0.86% | +0.01% | -0.21% |
| 63 | 24 | base-p37296 | head-p37296 | 45424 | 45133 | -1.17% | -2.92% to +2.40% | -1.27% | -0.85% | +0.01% | +2.12% |
| 66 | 16 | base-p21424 | head-p21424 | 46317 | 46024 | -0.12% | -6.16% to +0.73% | -0.21% | -0.94% | +0.01% | +0.79% |
| 67 | 44 | base-p38064 | head-p38064 | 46459 | 46421 | +0.30% | -3.38% to +0.78% | +0.69% | -0.29% | +0.01% | +0.48% |
| 70 | 7 | base-p35808 | head-p35808 | 45168 | 44338 | -1.36% | -4.49% to -1.16% | -2.18% | -0.82% | +0.01% | +1.54% |
| 71 | 22 | base-p15888 | head-p15888 | 45786 | 46181 | +1.16% | -3.28% to +1.79% | +1.56% | +0.85% | +0.01% | +5.22% |
| 74 | 40 | base-p32176 | head-p32176 | 45325 | 44242 | -2.99% | -4.28% to +2.61% | -4.66% | -1.64% | +0.01% | -2.63% |
| 75 | 43 | base-p27360 | head-p27360 | 44195 | 45612 | +2.53% | -2.65% to +3.89% | +3.88% | +1.33% | +0.01% | +6.24% |
| 78 | 3 | base-p25824 | head-p25824 | 45519 | 45773 | +0.41% | -0.98% to +1.50% | +1.37% | -0.34% | +0.01% | +0.93% |
| 79 | 4 | base-p40624 | head-p40624 | 45632 | 44507 | -3.19% | -3.60% to -0.71% | -4.50% | -2.03% | +0.01% | -4.23% |
| 82 | 29 | base-p16960 | head-p16960 | 45953 | 45026 | -1.99% | -6.71% to +3.63% | -3.11% | -1.09% | +0.01% | +2.80% |
| 83 | 53 | base-p27712 | head-p27712 | 44707 | 45161 | +1.35% | -1.17% to +2.73% | +2.85% | +0.20% | +0.01% | +2.67% |
| 86 | 48 | base-p7088 | head-p7088 | 45658 | 45748 | +0.07% | -1.44% to +2.94% | +0.02% | +0.10% | +0.01% | -1.06% |
| 87 | 6 | base-p21008 | head-p21008 | 45959 | 44988 | -2.17% | -3.45% to -0.90% | -3.69% | -0.47% | +0.01% | -3.93% |
| 90 | 12 | base-p15536 | head-p15536 | 45316 | 45143 | -0.83% | -1.65% to +0.49% | -2.48% | +0.32% | +0.01% | -1.94% |
| 91 | 28 | base-p6320 | head-p6320 | 46266 | 47431 | +2.25% | +0.48% to +2.54% | +1.96% | +1.36% | +0.01% | +2.21% |
| 94 | 9 | base-p20288 | head-p20288 | 45498 | 45735 | +0.21% | -3.57% to +6.78% | +0.02% | +0.36% | +0.01% | -1.22% |
| 95 | 5 | base-p10304 | head-p10304 | 45005 | 44635 | -0.82% | -1.59% to -0.07% | -0.86% | -0.90% | +0.01% | +0.62% |
| 98 | 31 | base-p1504 | head-p1504 | 46306 | 46111 | -0.49% | -1.64% to +1.72% | -0.91% | -0.07% | +0.01% | -1.67% |
| 99 | 33 | base-p26944 | head-p26944 | 44921 | 45222 | +1.08% | +0.07% to +3.13% | +1.67% | +0.63% | +0.01% | -1.09% |
| 102 | 51 | base-p2272 | head-p2272 | 45641 | 46829 | +2.37% | -0.38% to +4.45% | +4.16% | +1.01% | +0.01% | +7.72% |
| 103 | 50 | base-p32528 | head-p32528 | 45788 | 44859 | -2.59% | -4.72% to +0.04% | -3.08% | -1.98% | +0.01% | -4.06% |
| 106 | 41 | base-p1856 | head-p1856 | 45228 | 44832 | -0.39% | -4.94% to +0.34% | -1.38% | +0.01% | +0.01% | -1.96% |

## Code aligned beyond 16 bytes

`base`: 4221 input sections in `.text` (by alignment: 1: 168, 4: 101, 8: 46, 16: 3906), 0 aligned beyond 16 bytes.

`head`: 4280 input sections in `.text` (by alignment: 1: 168, 4: 101, 8: 46, 16: 3965), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

