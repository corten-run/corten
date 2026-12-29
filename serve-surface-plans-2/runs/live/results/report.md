# serve-surface-2-live: `live` across placements, the gated run

Run sealed-v2-3c6be974-e852-4f64-8cee-9123fe0f6846, plan sha256 20b2a702a811598c08fcd478cdb118a31baddee57d887399df55bd4df3b319f5, inputs sha256 af819deeefba888232602b67b627a8e60447bf4da70c08c83fba38388a76f25d (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 83e6b8d5f5cbc4631c71a79337b97c8e36e10a2d, head 81f47fdf8ddcf347e595f26220d3a5423c8d48ed; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122912. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 8d1a1fe4807435d023078809ae19861591062d1457ab9894ba17149776f40937, and link-orders.txt).

The workload as the plan declares it: GET /live, a live stream of one fragment that then ends, on an App under serve_on with one per-core worker. No request here reaches the table of servers or a server's stop; the future that hears the stream's end is larger and its code is run by no counted case (kinds 3 and 5). Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-live, as recorded | 53 of 53 | +0.10% | +0.58% | -0.22% | |
| aa-live, labels swapped | | -0.09% | +0.22% | -0.58% | A/A: **resolved** |
| change-live | 53 of 53 | +0.81% | +1.39% | +0.35% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.42% to +4.19% (standard deviation 1.71%); the change's: -3.78% to +3.81%.

- The margin, `live`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.186, p 0.126; Spearman's correlation with run order rho 0.191, p 0.168; zero inside -0.22% to +0.58%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.71%; Shapiro-Wilk p 0.623, Anderson-Darling p 0.475; models kept: normal and smoothed
- +2% of total cycles is +5.00% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 47 of 53 (resolution: 38; margin: 47) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 38 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 37 | yes | no |
| Change: margin | 33rd value `< 0.02` | 47 | yes | yes |

## aa-live: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.10% | +0.58% | -0.22% | -3.42% to +4.19% | -0.09% | +0.22% | -0.58% |
| cycles, user | +0.67% | +1.27% | -0.17% | -5.09% to +5.84% | -0.64% | +0.19% | -1.25% |
| cycles, kernel | +0.21% | +0.47% | -0.61% | -3.11% to +3.42% | -0.21% | +0.61% | -0.47% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.06% | +1.12% | -0.77% | -7.80% to +10.78% | +0.09% | +0.78% | -1.05% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 45 | base-p11840 | base-p12848 | 43846 | 43899 | -0.18% | -3.07% to +1.36% | +0.01% | -0.65% | -0.00% | -3.82% |
| 4 | 11 | base-p736 | base-p22496 | 43853 | 43439 | -1.74% | -1.98% to +1.23% | -4.12% | +0.63% | -0.00% | -3.59% |
| 5 | 35 | base-p11488 | base-p14400 | 43565 | 43172 | -0.18% | -4.78% to +1.79% | +0.34% | -0.57% | -0.00% | -0.42% |
| 8 | 44 | base-p38064 | base-p25440 | 43922 | 42418 | -3.42% | -6.19% to -0.68% | -5.09% | -2.22% | -0.00% | -3.18% |
| 9 | 41 | base-p1856 | base-p23072 | 43753 | 44799 | +2.33% | -2.13% to +6.47% | +4.41% | +0.94% | +0.00% | +3.75% |
| 12 | 27 | base-p36576 | base-p31712 | 42276 | 43168 | +2.11% | -2.29% to +4.15% | +2.59% | +1.79% | +0.00% | +1.52% |
| 13 | 52 | base-p12976 | base-p16256 | 43923 | 43682 | -0.22% | -2.09% to +2.26% | +1.56% | -1.39% | +0.00% | +4.25% |
| 16 | 53 | base-p27712 | base-p40592 | 44347 | 44198 | -0.34% | -2.76% to +2.12% | +0.17% | -0.68% | -0.00% | +3.08% |
| 17 | 17 | base-p36160 | base-p32064 | 44646 | 43673 | -1.85% | -3.10% to -0.86% | -1.25% | -1.73% | -0.00% | -1.78% |
| 20 | 22 | base-p15888 | base-p11408 | 44119 | 43298 | -1.40% | -2.57% to -1.09% | -2.61% | -0.75% | -0.00% | +1.18% |
| 21 | 18 | base-p5904 | base-p17280 | 43530 | 44169 | +1.47% | -2.59% to +5.92% | +1.27% | +1.60% | +0.00% | +3.56% |
| 24 | 31 | base-p1504 | base-p20528 | 44035 | 43561 | -0.73% | -3.17% to -0.11% | -0.63% | -0.80% | -0.00% | -3.01% |
| 25 | 30 | base-p31760 | base-p36528 | 43804 | 44079 | -0.26% | -1.55% to +1.74% | -1.69% | +0.64% | -0.00% | -5.06% |
| 28 | 37 | base-p32832 | base-p29200 | 44979 | 43803 | -2.61% | -3.98% to -1.12% | -3.32% | -2.14% | -0.00% | -4.85% |
| 29 | 33 | base-p26944 | base-p39424 | 43867 | 43120 | -1.78% | -2.96% to -0.68% | -2.77% | -1.24% | -0.00% | -1.92% |
| 32 | 26 | base-p21776 | base-p1440 | 43574 | 44413 | +1.96% | +0.62% to +2.39% | +2.18% | +1.25% | +0.00% | +1.79% |
| 33 | 14 | base-p36880 | base-p27312 | 43969 | 44127 | +0.75% | -1.77% to +1.18% | +2.59% | -0.39% | +0.00% | +1.25% |
| 36 | 1 | base-p320 | base-p22848 | 43613 | 44114 | +0.86% | -2.04% to +3.75% | +1.79% | +0.24% | +0.00% | +1.43% |
| 37 | 21 | base-p1088 | base-p22096 | 42601 | 43604 | +1.17% | -0.53% to +4.57% | +0.97% | +1.51% | +0.00% | -0.06% |
| 40 | 34 | base-p37648 | base-p27008 | 44119 | 43392 | -0.01% | -4.39% to +1.10% | +1.34% | -1.41% | -0.00% | +2.65% |
| 41 | 24 | base-p37296 | base-p26896 | 43423 | 43388 | -0.08% | -2.22% to +1.58% | +0.68% | -0.61% | -0.00% | -0.77% |
| 44 | 29 | base-p16960 | base-p6256 | 43473 | 44194 | +1.29% | -0.05% to +2.57% | +2.18% | +0.32% | +0.00% | +8.00% |
| 45 | 20 | base-p31408 | base-p32768 | 44510 | 43524 | -2.16% | -3.63% to -0.13% | -2.47% | -1.79% | -0.00% | +3.61% |
| 48 | 48 | base-p7088 | base-p19312 | 43939 | 43945 | -1.10% | -2.10% to +1.90% | -1.76% | -0.28% | +0.00% | +2.50% |
| 49 | 19 | base-p16608 | base-p6592 | 43449 | 44465 | +2.34% | -1.05% to +4.31% | +0.98% | +3.26% | +0.00% | +3.30% |
| 52 | 13 | base-p26176 | base-p38000 | 43774 | 43429 | -0.95% | -3.26% to +3.19% | -2.62% | +0.18% | -0.00% | -1.50% |
| 53 | 38 | base-p6672 | base-p16656 | 44403 | 43539 | -1.78% | -3.88% to +1.19% | -3.93% | -0.30% | +0.00% | -7.80% |
| 56 | 50 | base-p32528 | base-p34240 | 43511 | 43576 | +0.57% | -1.25% to +1.57% | -0.17% | +1.10% | +0.00% | -4.43% |
| 57 | 3 | base-p25824 | base-p38336 | 43998 | 44585 | +1.27% | -0.72% to +32.45% | -0.56% | +2.85% | +0.00% | -5.16% |
| 60 | 40 | base-p32176 | base-p35664 | 44008 | 42726 | -2.91% | -5.45% to +2.09% | -3.81% | -1.35% | -0.00% | -2.02% |
| 61 | 47 | base-p33248 | base-p31856 | 43225 | 43348 | +1.49% | -1.19% to +2.57% | +1.01% | +1.11% | +0.00% | -0.28% |
| 64 | 15 | base-p10720 | base-p12528 | 43204 | 44534 | +2.92% | +2.34% to +3.85% | +2.71% | +3.42% | +0.00% | +0.14% |
| 65 | 46 | base-p22544 | base-p3376 | 43211 | 43960 | +2.36% | -0.04% to +2.51% | +3.06% | +1.61% | +0.00% | +1.09% |
| 68 | 5 | base-p10304 | base-p12880 | 42875 | 43509 | +1.57% | -1.80% to +1.99% | +0.90% | +1.33% | +0.00% | +1.12% |
| 69 | 4 | base-p40624 | base-p27648 | 43210 | 43966 | +1.61% | -0.39% to +3.34% | +1.90% | +0.50% | +0.00% | -0.53% |
| 72 | 23 | base-p26592 | base-p37584 | 43857 | 43965 | +0.20% | -0.47% to +1.95% | +0.29% | +0.26% | +0.00% | -0.23% |
| 73 | 25 | base-p11072 | base-p16224 | 43050 | 43060 | +0.51% | -1.15% to +2.40% | +1.77% | -0.64% | +0.00% | +1.37% |
| 76 | 43 | base-p27360 | base-p37920 | 44437 | 43743 | -1.56% | -2.96% to -0.18% | -1.69% | -1.71% | -0.00% | -1.08% |
| 77 | 32 | base-p16304 | base-p12080 | 44077 | 43392 | -1.94% | -3.43% to +0.90% | -2.27% | -2.09% | -0.00% | +4.30% |
| 80 | 10 | base-p30992 | base-p33184 | 43605 | 44262 | +0.53% | -1.71% to +6.47% | +1.43% | +1.00% | +0.00% | -0.01% |
| 81 | 51 | base-p2272 | base-p21632 | 43183 | 43826 | +0.88% | -0.74% to +3.41% | +1.73% | +0.35% | +0.00% | +1.90% |
| 84 | 36 | base-p22192 | base-p832 | 43496 | 43852 | +0.10% | -1.51% to +3.11% | +2.05% | +0.21% | +0.00% | +1.07% |
| 85 | 12 | base-p15536 | base-p11808 | 43044 | 43228 | -0.38% | -13.53% to +5.61% | -0.01% | -0.62% | -0.00% | -4.40% |
| 88 | 16 | base-p21424 | base-p1840 | 43775 | 42722 | -1.73% | -3.82% to +0.63% | -2.76% | -1.07% | -0.00% | -1.31% |
| 89 | 2 | base-p15120 | base-p12160 | 42759 | 42945 | +0.58% | -2.15% to +4.70% | +2.91% | -0.91% | +0.00% | +0.89% |
| 92 | 28 | base-p6320 | base-p16928 | 43919 | 43551 | +0.02% | -2.43% to +1.28% | -0.50% | +0.47% | -0.00% | -4.71% |
| 93 | 49 | base-p17728 | base-p5696 | 43233 | 44623 | +2.56% | +1.22% to +5.37% | +4.48% | +1.03% | +0.00% | +10.78% |
| 96 | 42 | base-p12560 | base-p9504 | 41767 | 43747 | +4.19% | +1.14% to +7.28% | +5.84% | +3.10% | +0.00% | +5.16% |
| 97 | 6 | base-p21008 | base-p2192 | 42978 | 43768 | +1.77% | +0.51% to +3.35% | +2.60% | +1.28% | +0.00% | +4.04% |
| 100 | 39 | base-p17376 | base-p7248 | 43425 | 43658 | +0.40% | -1.47% to +2.11% | +0.67% | +0.43% | +0.00% | -3.22% |
| 101 | 9 | base-p20288 | base-p7008 | 43894 | 42793 | -2.60% | -4.08% to -0.44% | -3.01% | -3.11% | -0.00% | -4.62% |
| 104 | 8 | base-p5552 | base-p17680 | 44512 | 43440 | -1.84% | -3.13% to -0.61% | -1.61% | -2.16% | -0.00% | -1.23% |
| 105 | 7 | base-p35808 | base-p32464 | 42997 | 44062 | +2.32% | +1.65% to +3.75% | +5.42% | +0.77% | +0.00% | -0.41% |

## change-live: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.81% | +1.39% | +0.35% | -3.78% to +3.81% | -0.79% | -0.35% | -1.37% |
| cycles, user | +1.70% | +2.37% | +0.97% | -3.99% to +7.73% | -1.67% | -0.96% | -2.32% |
| cycles, kernel | +0.38% | +0.67% | -0.10% | -2.61% to +3.13% | -0.38% | +0.10% | -0.66% |
| instructions, user | +0.76% | +0.76% | +0.76% | +0.76% to +0.77% | -0.76% | -0.76% | -0.76% |
| L1 instruction-cache misses, user | +2.96% | +3.82% | +2.02% | -6.44% to +8.24% | -2.87% | -1.98% | -3.68% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 45 | base-p11840 | head-p11840 | 43570 | 43943 | +0.31% | -2.07% to +1.72% | -0.23% | +0.67% | +0.76% | -4.30% |
| 3 | 11 | base-p736 | head-p736 | 43398 | 44083 | +0.85% | -0.34% to +2.30% | +1.58% | +0.80% | +0.76% | +7.23% |
| 6 | 35 | base-p11488 | head-p11488 | 43972 | 43784 | -0.17% | -1.50% to +0.87% | +1.47% | -1.24% | +0.76% | +4.04% |
| 7 | 44 | base-p38064 | head-p38064 | 43734 | 45113 | +3.39% | +1.30% to +5.79% | +4.96% | +2.33% | +0.77% | +5.04% |
| 10 | 41 | base-p1856 | head-p1856 | 43640 | 44105 | +1.07% | -2.64% to +3.95% | +0.33% | +1.29% | +0.76% | +3.44% |
| 11 | 27 | base-p36576 | head-p36576 | 42671 | 43690 | +2.38% | +2.15% to +3.03% | +3.46% | +1.66% | +0.77% | +5.32% |
| 14 | 52 | base-p12976 | head-p12976 | 43168 | 44423 | +3.35% | +2.08% to +5.65% | +7.73% | +2.19% | +0.77% | +0.25% |
| 15 | 53 | base-p27712 | head-p27712 | 44531 | 44558 | +0.77% | -0.81% to +1.19% | +0.29% | +1.00% | +0.76% | +4.09% |
| 18 | 17 | base-p36160 | head-p36160 | 43065 | 44133 | +2.81% | -1.79% to +4.83% | +0.86% | +3.13% | +0.77% | -6.44% |
| 19 | 22 | base-p15888 | head-p15888 | 43884 | 43672 | -0.13% | -2.93% to +0.24% | +0.39% | -0.64% | +0.76% | -1.24% |
| 22 | 18 | base-p5904 | head-p5904 | 43592 | 43422 | -0.86% | -2.68% to +1.10% | +0.45% | -1.95% | +0.76% | +5.26% |
| 23 | 31 | base-p1504 | head-p1504 | 43732 | 44525 | +2.36% | -1.55% to +3.47% | +4.30% | +0.64% | +0.76% | +3.54% |
| 26 | 30 | base-p31760 | head-p31760 | 44577 | 43514 | -3.78% | -5.39% to +1.52% | -3.99% | -2.61% | +0.76% | -4.30% |
| 27 | 37 | base-p32832 | head-p32832 | 44721 | 43294 | -3.24% | -3.56% to -0.58% | -3.56% | -2.60% | +0.76% | -2.53% |
| 30 | 33 | base-p26944 | head-p26944 | 43613 | 44637 | +1.84% | -0.07% to +3.92% | +3.36% | +0.85% | +0.76% | +2.60% |
| 31 | 26 | base-p21776 | head-p21776 | 43572 | 43997 | +0.28% | -0.70% to +4.55% | +3.22% | -0.60% | +0.76% | +5.80% |
| 34 | 14 | base-p36880 | head-p36880 | 44080 | 44476 | +2.55% | +0.21% to +4.39% | +4.99% | +1.45% | +0.76% | -2.34% |
| 35 | 1 | base-p320 | head-p320 | 43434 | 44871 | +3.38% | +1.58% to +7.21% | +5.63% | +1.89% | +0.77% | +8.24% |
| 38 | 21 | base-p1088 | head-p1088 | 44234 | 43428 | -2.05% | -2.23% to +3.26% | -2.16% | -1.60% | +0.76% | +1.10% |
| 39 | 34 | base-p37648 | head-p37648 | 43128 | 43720 | +0.07% | -0.14% to +2.88% | +2.69% | -0.89% | +0.76% | +6.44% |
| 42 | 24 | base-p37296 | head-p37296 | 43900 | 44237 | +0.38% | -0.97% to +3.50% | +1.07% | +0.12% | +0.76% | +1.03% |
| 43 | 29 | base-p16960 | head-p16960 | 43634 | 43847 | +0.54% | -1.52% to +1.21% | +0.71% | +0.43% | +0.76% | +3.82% |
| 46 | 20 | base-p31408 | head-p31408 | 44782 | 44715 | -1.48% | -1.89% to +2.25% | -0.72% | -0.86% | +0.76% | +3.44% |
| 47 | 48 | base-p7088 | head-p7088 | 43838 | 44252 | +0.43% | -1.60% to +3.12% | +1.70% | -0.49% | +0.76% | +7.21% |
| 50 | 19 | base-p16608 | head-p16608 | 44388 | 43618 | -1.86% | -3.21% to -0.54% | -1.77% | -1.27% | +0.76% | +0.26% |
| 51 | 13 | base-p26176 | head-p26176 | 43156 | 43857 | +2.12% | -2.40% to +3.24% | +2.58% | +1.53% | +0.76% | +2.48% |
| 54 | 38 | base-p6672 | head-p6672 | 43811 | 43915 | +0.24% | -2.24% to +3.40% | -0.20% | +0.86% | +0.76% | -6.35% |
| 55 | 50 | base-p32528 | head-p32528 | 43700 | 44426 | +2.21% | +1.22% to +3.41% | +1.78% | +2.29% | +0.77% | +2.69% |
| 58 | 3 | base-p25824 | head-p25824 | 42996 | 44224 | +2.51% | -0.53% to +3.48% | +3.55% | +1.82% | +0.77% | -1.39% |
| 59 | 40 | base-p32176 | head-p32176 | 44058 | 43697 | -0.58% | -2.86% to +1.07% | -0.08% | -0.37% | +0.76% | +0.03% |
| 62 | 47 | base-p33248 | head-p33248 | 43220 | 44179 | +2.14% | +1.41% to +2.57% | +3.99% | +0.69% | +0.76% | +6.16% |
| 63 | 15 | base-p10720 | head-p10720 | 43420 | 43834 | +1.73% | -0.15% to +2.64% | +4.45% | +0.49% | +0.76% | +3.11% |
| 66 | 46 | base-p22544 | head-p22544 | 43681 | 44139 | +0.17% | -0.41% to +2.20% | +0.28% | +0.30% | +0.76% | +3.39% |
| 67 | 5 | base-p10304 | head-p10304 | 43506 | 43369 | -0.28% | -4.24% to +3.43% | +0.03% | -0.47% | +0.76% | +5.03% |
| 70 | 4 | base-p40624 | head-p40624 | 43266 | 43173 | +0.26% | -1.94% to +2.26% | +1.58% | -1.19% | +0.76% | +4.64% |
| 71 | 23 | base-p26592 | head-p26592 | 43443 | 44589 | +2.64% | +0.15% to +3.73% | +5.67% | +0.63% | +0.76% | +3.82% |
| 74 | 25 | base-p11072 | head-p11072 | 42498 | 42871 | +0.85% | -1.01% to +1.60% | +3.16% | -0.90% | +0.76% | -0.39% |
| 75 | 43 | base-p27360 | head-p27360 | 43660 | 44025 | +0.35% | -0.99% to +3.92% | -0.08% | +0.64% | +0.76% | -0.82% |
| 78 | 32 | base-p16304 | head-p16304 | 43435 | 43837 | +0.07% | -0.87% to +3.46% | -0.23% | +0.27% | +0.76% | +4.86% |
| 79 | 10 | base-p30992 | head-p30992 | 43333 | 43256 | +0.07% | -1.87% to +1.51% | +0.97% | -0.53% | +0.76% | +2.04% |
| 82 | 51 | base-p2272 | head-p2272 | 44112 | 43771 | +0.08% | -1.88% to +0.82% | +0.49% | -0.63% | +0.76% | +2.02% |
| 83 | 36 | base-p22192 | head-p22192 | 43486 | 43689 | +1.17% | -1.46% to +3.52% | +2.37% | +0.38% | +0.76% | -0.79% |
| 86 | 12 | base-p15536 | head-p15536 | 43530 | 44270 | +2.31% | -22.28% to +2.96% | +5.23% | +0.11% | +0.76% | -0.69% |
| 87 | 16 | base-p21424 | head-p21424 | 43547 | 43896 | +0.81% | -0.32% to +2.24% | +1.89% | -0.10% | +0.76% | -4.18% |
| 90 | 2 | base-p15120 | head-p15120 | 43271 | 44825 | +3.81% | +0.87% to +4.73% | +4.69% | +2.84% | +0.77% | +8.03% |
| 91 | 28 | base-p6320 | head-p6320 | 43117 | 43358 | +0.78% | -3.70% to +1.03% | +1.58% | -0.11% | +0.76% | +2.96% |
| 94 | 49 | base-p17728 | head-p17728 | 43207 | 43155 | +0.33% | -0.73% to +2.25% | +1.99% | -0.56% | +0.76% | +6.06% |
| 95 | 42 | base-p12560 | head-p12560 | 42724 | 43615 | +2.87% | +1.36% to +3.16% | +2.31% | +2.11% | +0.76% | -1.08% |
| 98 | 6 | base-p21008 | head-p21008 | 43337 | 43675 | +1.25% | -0.72% to +1.67% | +5.31% | -1.87% | +0.76% | +4.78% |
| 99 | 39 | base-p17376 | head-p17376 | 43064 | 43450 | +1.39% | -0.15% to +14.88% | +0.57% | +1.95% | +0.76% | +2.87% |
| 102 | 9 | base-p20288 | head-p20288 | 43626 | 44766 | +2.06% | -2.54% to +5.47% | +2.71% | +1.62% | +0.77% | +4.74% |
| 103 | 8 | base-p5552 | head-p5552 | 43450 | 44010 | +1.59% | -0.97% to +3.32% | +2.94% | -0.09% | +0.76% | +7.52% |
| 106 | 7 | base-p35808 | head-p35808 | 43326 | 44219 | +1.65% | -0.87% to +2.68% | +2.13% | +1.20% | +0.76% | +0.07% |

## Code aligned beyond 16 bytes

`base`: 4498 input sections in `.text` (by alignment: 1: 167, 4: 106, 8: 50, 16: 4175), 0 aligned beyond 16 bytes.

`head`: 4443 input sections in `.text` (by alignment: 1: 167, 4: 106, 8: 50, 16: 4120), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

