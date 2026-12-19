# cpu-headers-2: `mixed` across placements, the gated run

Run sealed-v2-c18bfae4-1869-418e-bb90-23f7f262698d, plan sha256 1f62199d5d1e839d7c0d85b17a264e4391a116c405da915437bce596be844459, inputs sha256 db4fd500b9a9baaa0eb6fd7fc31cffa9b57d34d2f6e49f7ceef070c8bd71948c (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5c80bf64855180c49470558e4e1dbc3c523259d2, head 1dc8d812aaa0ffa045ed21e9f79e32b7421d321e; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 62 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121813. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 38th smallest of the 62 placement medians and the lower bound the 25th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 fc18e01ace2b4de3a15d4600dfd4b624a7fc7bd2108cde4583337dd1faf7fb14, and link-orders.txt).

The workload as the plan declares it: The read workload's request, then GET /text with the same browser lines, written together on each write of a kept connection: two replies a write, read in order. /text is an app route through the stages that no plan answers. On the head its head is parsed while the planned read before it is answered, held unbuilt, and then filled into a map when the router finds no plan for it (kind 5, the held-then-filled path); the planned read after it is decoded eagerly, since no planned answer precedes it. On the base both are decoded into maps. A turn's cycles a request are those of a pair halved. Pipeline class: two requests are written before their replies are read, so the largest applicable class (docs/design.md, Choice 72) is pipeline-shuffled, not ordinary-shuffled.

Answer checks use the generated GET request: 2 replies in order per connection write (request.lua SHA-256 77316f2443db1646562f0f3bd392a2e43ba6308d93a04c01885933e46a6ba169).

K = 62 is fixed by the declared PR class pipeline-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-mixed, as recorded | 62 of 62 | +0.29% | +0.59% | -0.12% | |
| aa-mixed, labels swapped | | -0.27% | +0.12% | -0.56% | A/A: **resolved** |
| change-mixed | 62 of 62 | +3.58% | +4.08% | +3.22% | **misses +2%** |

The A/A's lowest and highest placement median as recorded: -4.67% to +4.81% (standard deviation 1.70%); the change's: -1.27% to +8.16%.

- The margin, `mixed`: **miss** (misses +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -2.3e-2, p 0.964; Spearman's correlation with run order rho -2.0e-2, p 0.875; zero inside -0.12% to +0.59%, the 25th to the 38th sorted median: yes)
  - placement medians: standard deviation 1.70%; Shapiro-Wilk p 0.414, Anderson-Darling p 0.315; models kept: normal and smoothed
- +2% of total cycles is +4.06% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 44 of 62 (resolution: 44; margin: 44) if the remaining placements are valid. All 62 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 38th value `< 0.02` | 44 | yes | yes |
| A/A labels swapped: resolution | 38th value `< 0.02` | 40 | yes | no |
| Change: margin | 38th value `< 0.02` | 31 | no | no |

## aa-mixed: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.29% | +0.59% | -0.12% | -4.67% to +4.81% | -0.27% | +0.12% | -0.56% |
| cycles, user | -0.07% | +0.79% | -0.33% | -4.71% to +6.38% | +0.08% | +0.38% | -0.77% |
| cycles, kernel | +0.30% | +0.58% | -0.02% | -4.64% to +3.28% | -0.29% | +0.03% | -0.58% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.01% to +0.01% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.41% | +1.61% | -1.18% | -7.39% to +8.60% | +0.42% | +1.19% | -1.57% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 24 | base-p37296 | base-p26896 | 21727 | 21429 | -1.42% | -4.43% to +3.52% | -1.87% | -0.98% | +0.00% | +1.71% |
| 4 | 25 | base-p11072 | base-p16224 | 20817 | 21292 | +2.28% | +0.74% to +3.83% | +2.90% | +1.39% | +0.00% | +6.27% |
| 5 | 44 | base-p38064 | base-p25440 | 21032 | 21168 | +0.73% | -2.96% to +12.78% | +1.69% | -0.19% | +0.00% | +8.60% |
| 8 | 5 | base-p10304 | base-p12880 | 21262 | 21669 | +1.67% | -0.57% to +5.75% | +0.93% | +2.40% | +0.00% | -2.49% |
| 9 | 30 | base-p31760 | base-p36528 | 21505 | 20683 | -3.58% | -5.57% to -1.21% | -4.71% | -2.47% | -0.00% | -1.86% |
| 12 | 8 | base-p5552 | base-p17680 | 20955 | 20918 | -0.47% | -2.98% to +2.04% | -0.44% | -0.48% | -0.00% | -0.59% |
| 13 | 26 | base-p21776 | base-p1440 | 20949 | 20955 | +0.18% | -1.79% to +1.81% | -0.80% | +1.13% | +0.00% | +0.29% |
| 16 | 6 | base-p21008 | base-p2192 | 21010 | 21164 | +1.01% | -0.68% to +2.98% | +0.79% | +1.26% | +0.00% | -4.44% |
| 17 | 31 | base-p1504 | base-p20528 | 21039 | 21092 | +0.80% | -0.39% to +3.76% | +1.65% | +0.13% | +0.00% | +1.89% |
| 20 | 7 | base-p35808 | base-p32464 | 20981 | 20834 | -0.70% | -1.88% to +4.50% | -1.13% | -0.28% | +0.00% | -0.83% |
| 21 | 51 | base-p2272 | base-p21632 | 21130 | 21181 | -0.13% | -1.86% to +10.66% | +0.87% | -1.08% | +0.00% | -2.83% |
| 24 | 52 | base-p12976 | base-p16256 | 20858 | 21448 | +2.47% | +0.23% to +4.65% | +3.20% | +1.77% | +0.00% | +2.31% |
| 25 | 37 | base-p32832 | base-p29200 | 21122 | 21155 | +0.46% | -3.27% to +1.63% | -0.17% | +1.05% | -0.00% | -2.22% |
| 28 | 4 | base-p40624 | base-p27648 | 21359 | 21055 | -1.22% | -2.94% to -0.10% | -3.20% | +0.28% | -0.00% | -2.87% |
| 29 | 23 | base-p26592 | base-p37584 | 21336 | 21072 | -1.23% | -4.12% to +1.98% | -4.04% | +1.56% | -0.00% | -6.94% |
| 32 | 34 | base-p37648 | base-p27008 | 21137 | 21903 | +4.81% | -7.25% to +8.57% | +5.36% | +3.28% | -0.00% | +2.82% |
| 33 | 2 | base-p15120 | base-p12160 | 21356 | 20960 | -1.84% | -3.52% to -1.81% | -3.96% | -0.31% | -0.00% | -1.78% |
| 36 | 28 | base-p6320 | base-p16928 | 21203 | 21275 | +0.19% | -3.48% to +1.16% | -0.01% | +0.12% | +0.00% | -2.70% |
| 37 | 49 | base-p17728 | base-p5696 | 21055 | 21309 | +0.69% | -0.02% to +3.30% | +0.94% | +0.96% | +0.00% | +2.96% |
| 40 | 16 | base-p21424 | base-p1840 | 21125 | 21016 | +1.24% | -2.01% to +3.01% | +1.39% | -0.17% | +0.00% | -0.71% |
| 41 | 19 | base-p16608 | base-p6592 | 20940 | 20917 | +0.30% | -2.04% to +1.81% | +0.43% | -0.06% | +0.00% | +2.13% |
| 44 | 35 | base-p11488 | base-p14400 | 20756 | 20900 | +0.70% | -0.36% to +3.91% | +0.60% | +0.90% | +0.00% | +3.23% |
| 45 | 14 | base-p36880 | base-p27312 | 21440 | 20750 | -1.77% | -6.31% to +4.58% | -4.23% | +0.65% | +0.01% | -4.34% |
| 48 | 47 | base-p33248 | base-p31856 | 20828 | 21284 | +1.57% | +0.65% to +4.07% | +3.59% | +0.31% | -0.00% | -4.34% |
| 49 | 3 | base-p25824 | base-p38336 | 20879 | 21446 | +2.32% | +1.01% to +4.43% | +3.25% | +1.05% | +0.00% | +1.44% |
| 52 | 40 | base-p32176 | base-p35664 | 21283 | 21203 | -0.06% | -3.25% to +0.29% | -1.26% | +0.20% | -0.00% | +3.68% |
| 53 | 62 | base-p13328 | base-p10608 | 21323 | 21219 | -0.48% | -2.03% to +4.08% | -1.23% | +0.24% | -0.00% | -5.94% |
| 56 | 32 | base-p16304 | base-p12080 | 21352 | 21271 | +0.74% | -2.73% to +9.77% | +1.94% | -0.42% | +0.00% | +6.55% |
| 57 | 15 | base-p10720 | base-p12528 | 21045 | 20815 | -1.77% | -2.13% to +1.14% | -1.60% | -1.51% | -0.00% | -3.06% |
| 60 | 57 | base-p33600 | base-p30304 | 20973 | 21243 | +1.84% | -0.96% to +2.74% | +1.87% | +1.39% | +0.00% | +2.27% |
| 61 | 27 | base-p36576 | base-p31712 | 20834 | 20847 | +0.46% | -1.19% to +2.79% | -0.11% | +1.24% | +0.00% | +6.62% |
| 64 | 59 | base-p18144 | base-p4192 | 20834 | 21005 | +0.48% | -0.81% to +1.43% | -0.31% | +0.80% | -0.00% | -2.84% |
| 65 | 58 | base-p7440 | base-p16736 | 21101 | 21181 | +0.12% | -1.14% to +2.13% | +0.61% | -0.63% | +0.00% | +1.61% |
| 68 | 42 | base-p12560 | base-p9504 | 21132 | 21096 | -0.75% | -2.95% to +2.37% | -2.07% | +0.58% | +0.00% | -1.62% |
| 69 | 45 | base-p11840 | base-p12848 | 21040 | 21209 | +0.51% | -1.10% to +2.75% | +0.78% | +0.58% | -0.00% | +5.43% |
| 72 | 1 | base-p320 | base-p22848 | 20759 | 21715 | +4.47% | +1.08% to +7.00% | +6.38% | +2.62% | +0.00% | +5.91% |
| 73 | 17 | base-p36160 | base-p32064 | 21261 | 21249 | +1.21% | -1.76% to +10.47% | +2.40% | +0.05% | +0.00% | +3.17% |
| 76 | 20 | base-p31408 | base-p32768 | 21325 | 21235 | -0.52% | -0.83% to +2.05% | -0.18% | -0.85% | +0.00% | +2.71% |
| 77 | 55 | base-p12256 | base-p14480 | 21328 | 20926 | -2.76% | -4.41% to +0.55% | -4.40% | -0.76% | -0.00% | -1.83% |
| 80 | 11 | base-p736 | base-p22496 | 20933 | 20886 | -0.50% | -2.39% to +3.39% | -0.03% | -0.05% | -0.00% | -1.75% |
| 81 | 36 | base-p22192 | base-p832 | 21208 | 21201 | -0.47% | -0.95% to +7.94% | -0.20% | -0.59% | -0.00% | -4.90% |
| 84 | 54 | base-p38416 | base-p27984 | 20743 | 21346 | +2.48% | +1.57% to +4.71% | +4.66% | +0.58% | +0.00% | +6.12% |
| 85 | 48 | base-p7088 | base-p19312 | 21232 | 21102 | -1.22% | -3.17% to +2.84% | -2.34% | -0.02% | -0.00% | -1.65% |
| 88 | 21 | base-p1088 | base-p22096 | 21134 | 21006 | -1.23% | -8.63% to +8.74% | -0.33% | -2.06% | +0.00% | +0.14% |
| 89 | 43 | base-p27360 | base-p37920 | 21942 | 21327 | -2.89% | -5.29% to +2.15% | -3.72% | -2.07% | -0.00% | +1.22% |
| 92 | 38 | base-p6672 | base-p16656 | 22233 | 21310 | -4.67% | -7.71% to +6.20% | -4.27% | -4.64% | -0.00% | -6.61% |
| 93 | 46 | base-p22544 | base-p3376 | 21071 | 21158 | +0.66% | -3.13% to +5.25% | -0.37% | +1.67% | -0.00% | +7.43% |
| 96 | 61 | base-p2624 | base-p23152 | 20969 | 21361 | +0.94% | -1.87% to +4.86% | +1.41% | +0.50% | +0.00% | +2.35% |
| 97 | 22 | base-p15888 | base-p11408 | 21209 | 21289 | -0.12% | -2.43% to +1.30% | +1.02% | -1.22% | -0.00% | -0.74% |
| 100 | 60 | base-p28848 | base-p36768 | 21379 | 21155 | -1.42% | -8.15% to +1.28% | -2.58% | -0.26% | -0.01% | -4.12% |
| 101 | 29 | base-p16960 | base-p6256 | 21188 | 21696 | +0.59% | -3.23% to +2.61% | -0.78% | +1.92% | -0.00% | -7.39% |
| 104 | 39 | base-p17376 | base-p7248 | 20879 | 21296 | +2.18% | +0.13% to +3.79% | +2.66% | +1.73% | +0.00% | +1.97% |
| 105 | 12 | base-p15536 | base-p11808 | 21025 | 21203 | +0.47% | -1.11% to +5.33% | +1.32% | -0.03% | -0.00% | -0.78% |
| 108 | 33 | base-p26944 | base-p39424 | 21178 | 21564 | +1.66% | -0.97% to +3.98% | +1.50% | +1.82% | +0.00% | -2.85% |
| 109 | 9 | base-p20288 | base-p7008 | 20650 | 20927 | +1.05% | -0.39% to +3.85% | +2.26% | +0.58% | +0.00% | -1.18% |
| 112 | 41 | base-p1856 | base-p23072 | 21247 | 21003 | -0.81% | -16.55% to +0.37% | -1.01% | -1.96% | -0.00% | -1.90% |
| 113 | 50 | base-p32528 | base-p34240 | 21088 | 21142 | +0.29% | -1.92% to +2.86% | -0.20% | +0.40% | +0.00% | +3.79% |
| 116 | 10 | base-p30992 | base-p33184 | 21626 | 21685 | -1.49% | -7.03% to +2.23% | -2.99% | -0.05% | +0.00% | -0.23% |
| 117 | 56 | base-p22960 | base-p1936 | 20665 | 21161 | +2.77% | +2.28% to +3.19% | +4.10% | +1.76% | +0.00% | +8.35% |
| 120 | 53 | base-p27712 | base-p40592 | 21205 | 21055 | -0.23% | -2.84% to +1.42% | -0.94% | +0.47% | +0.00% | +1.65% |
| 121 | 18 | base-p5904 | base-p17280 | 21056 | 21521 | +1.63% | -1.64% to +4.82% | +1.81% | +1.46% | +0.00% | +1.50% |
| 124 | 13 | base-p26176 | base-p38000 | 21019 | 21150 | +0.02% | -0.86% to +5.67% | -0.55% | +1.26% | -0.00% | -0.68% |

## change-mixed: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +3.58% | +4.08% | +3.22% | -1.27% to +8.16% | -3.43% | -3.12% | -3.92% |
| cycles, user | +5.61% | +6.29% | +5.14% | -0.80% to +11.70% | -5.31% | -4.85% | -5.91% |
| cycles, kernel | +1.79% | +2.34% | +1.55% | -1.73% to +5.88% | -1.75% | -1.53% | -2.26% |
| instructions, user | +3.22% | +3.22% | +3.22% | +3.22% to +3.22% | -3.12% | -3.12% | -3.12% |
| L1 instruction-cache misses, user | +6.92% | +8.15% | +5.47% | -0.92% to +21.76% | -6.45% | -5.18% | -7.52% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 24 | base-p37296 | head-p37296 | 21458 | 22201 | +3.03% | -2.33% to +4.93% | +3.72% | +2.31% | +3.22% | +8.84% |
| 3 | 25 | base-p11072 | head-p11072 | 21249 | 21829 | +2.73% | -0.42% to +4.84% | +5.41% | -0.16% | +3.22% | +8.95% |
| 6 | 44 | base-p38064 | head-p38064 | 20733 | 22309 | +5.57% | +1.64% to +9.25% | +8.30% | +3.00% | +3.22% | +11.78% |
| 7 | 5 | base-p10304 | head-p10304 | 21646 | 22918 | +6.37% | +3.37% to +8.72% | +7.90% | +4.20% | +3.22% | +3.47% |
| 10 | 30 | base-p31760 | head-p31760 | 21265 | 22722 | +3.68% | +1.72% to +19.91% | +6.16% | +1.79% | +3.22% | +8.22% |
| 11 | 8 | base-p5552 | head-p5552 | 21020 | 21992 | +4.10% | +2.15% to +8.33% | +7.80% | +0.53% | +3.22% | +11.66% |
| 14 | 26 | base-p21776 | head-p21776 | 21285 | 21951 | +3.16% | -1.29% to +6.75% | +5.08% | +1.87% | +3.22% | -0.92% |
| 15 | 6 | base-p21008 | head-p21008 | 21229 | 21679 | +1.03% | +0.45% to +5.05% | +2.76% | -0.36% | +3.22% | +6.22% |
| 18 | 31 | base-p1504 | head-p1504 | 21392 | 22059 | +3.37% | -3.67% to +8.19% | +5.25% | +1.57% | +3.22% | +9.34% |
| 19 | 7 | base-p35808 | head-p35808 | 20894 | 22157 | +4.80% | +4.50% to +7.12% | +7.67% | +2.98% | +3.22% | +11.34% |
| 22 | 51 | base-p2272 | head-p2272 | 21008 | 21597 | +3.31% | +1.63% to +5.95% | +6.29% | +0.47% | +3.22% | +5.41% |
| 23 | 52 | base-p12976 | head-p12976 | 21001 | 21832 | +3.96% | -1.27% to +11.27% | +6.23% | +1.80% | +3.22% | +7.17% |
| 26 | 37 | base-p32832 | head-p32832 | 21474 | 22139 | +1.45% | +0.14% to +11.51% | +1.54% | +1.37% | +3.22% | +6.93% |
| 27 | 4 | base-p40624 | head-p40624 | 21141 | 21731 | +1.51% | -13.99% to +3.71% | +2.93% | +0.14% | +3.22% | -0.81% |
| 30 | 23 | base-p26592 | head-p26592 | 21419 | 21978 | +2.87% | +0.10% to +8.91% | +5.25% | +0.59% | +3.22% | +5.45% |
| 31 | 34 | base-p37648 | head-p37648 | 21427 | 21820 | +2.86% | -21.27% to +12.61% | +4.61% | +1.17% | +3.22% | +6.12% |
| 34 | 2 | base-p15120 | head-p15120 | 21731 | 21757 | +1.05% | -2.88% to +2.94% | +2.35% | -0.23% | +3.22% | +9.69% |
| 35 | 28 | base-p6320 | head-p6320 | 21370 | 21637 | +1.60% | +0.62% to +8.53% | +1.57% | +2.35% | +3.22% | +2.30% |
| 38 | 49 | base-p17728 | head-p17728 | 20763 | 21752 | +4.76% | +2.01% to +5.98% | +7.12% | +2.52% | +3.22% | +9.85% |
| 39 | 16 | base-p21424 | head-p21424 | 20948 | 21611 | +3.25% | -5.33% to +6.16% | +5.14% | +1.43% | +3.22% | +1.99% |
| 42 | 19 | base-p16608 | head-p16608 | 21077 | 21744 | +2.99% | +1.01% to +7.32% | +4.97% | +1.04% | +3.22% | +8.52% |
| 43 | 35 | base-p11488 | head-p11488 | 20866 | 22244 | +6.43% | +4.89% to +8.95% | +9.33% | +3.62% | +3.22% | +21.76% |
| 46 | 14 | base-p36880 | head-p36880 | 21113 | 22063 | +4.40% | +3.60% to +4.76% | +6.58% | +1.75% | +3.22% | +15.42% |
| 47 | 47 | base-p33248 | head-p33248 | 20954 | 21853 | +6.01% | +1.69% to +7.40% | +9.71% | +2.51% | +3.22% | +4.02% |
| 50 | 3 | base-p25824 | head-p25824 | 21422 | 22294 | +5.04% | -1.42% to +10.26% | +8.41% | +1.78% | +3.22% | +8.80% |
| 51 | 40 | base-p32176 | head-p32176 | 21257 | 22679 | +7.31% | +2.40% to +9.41% | +10.19% | +4.52% | +3.22% | +4.56% |
| 54 | 62 | base-p13328 | head-p13328 | 21103 | 21819 | +3.22% | +0.26% to +6.23% | +4.67% | +1.83% | +3.22% | +7.90% |
| 55 | 32 | base-p16304 | head-p16304 | 20940 | 21797 | +4.08% | +2.47% to +11.81% | +4.96% | +3.64% | +3.22% | +9.96% |
| 58 | 15 | base-p10720 | head-p10720 | 21094 | 21887 | +6.18% | -5.78% to +7.80% | +9.55% | +2.95% | +3.22% | +9.27% |
| 59 | 57 | base-p33600 | head-p33600 | 21347 | 21501 | +1.03% | -6.53% to +3.34% | +2.53% | -0.45% | +3.22% | +3.65% |
| 62 | 27 | base-p36576 | head-p36576 | 21211 | 22131 | +5.24% | -8.21% to +7.10% | +6.14% | +3.88% | +3.22% | +4.25% |
| 63 | 59 | base-p18144 | head-p18144 | 20944 | 21573 | +2.72% | +2.26% to +8.02% | +6.55% | -0.63% | +3.22% | +4.24% |
| 66 | 58 | base-p7440 | head-p7440 | 20965 | 21805 | +3.75% | +2.75% to +5.14% | +6.08% | +1.55% | +3.22% | +3.12% |
| 67 | 42 | base-p12560 | head-p12560 | 21282 | 21995 | +3.72% | +1.29% to +4.73% | +4.48% | +2.70% | +3.22% | +3.00% |
| 70 | 45 | base-p11840 | head-p11840 | 21012 | 21539 | +3.48% | -0.70% to +6.53% | +5.12% | +1.89% | +3.22% | +5.28% |
| 71 | 1 | base-p320 | head-p320 | 20780 | 21891 | +5.68% | +3.93% to +7.29% | +8.82% | +2.35% | +3.22% | +9.72% |
| 74 | 17 | base-p36160 | head-p36160 | 21642 | 21693 | -0.24% | -3.18% to +3.87% | +0.52% | -0.97% | +3.22% | +2.94% |
| 75 | 20 | base-p31408 | head-p31408 | 21097 | 22199 | +5.98% | +2.69% to +13.42% | +8.21% | +3.86% | +3.22% | +6.91% |
| 78 | 55 | base-p12256 | head-p12256 | 21122 | 22031 | +4.34% | +3.95% to +6.55% | +5.81% | +3.19% | +3.22% | +8.51% |
| 79 | 11 | base-p736 | head-p736 | 21324 | 22788 | +8.16% | +2.69% to +16.01% | +11.70% | +4.76% | +3.22% | +9.87% |
| 82 | 36 | base-p22192 | head-p22192 | 21317 | 22382 | +5.31% | +1.07% to +9.95% | +7.36% | +3.18% | +3.22% | +5.38% |
| 83 | 54 | base-p38416 | head-p38416 | 20855 | 21571 | +2.80% | +1.06% to +3.98% | +6.33% | +0.08% | +3.22% | +4.91% |
| 86 | 48 | base-p7088 | head-p7088 | 21023 | 21771 | +4.05% | +2.11% to +4.33% | +6.53% | +1.55% | +3.22% | +2.67% |
| 87 | 21 | base-p1088 | head-p1088 | 20715 | 21666 | +4.42% | +1.67% to +13.61% | +8.07% | +1.01% | +3.22% | +6.94% |
| 90 | 43 | base-p27360 | head-p27360 | 21616 | 21954 | +2.91% | -0.44% to +5.88% | +2.23% | +3.26% | +3.22% | +5.57% |
| 91 | 38 | base-p6672 | head-p6672 | 20752 | 22423 | +7.92% | +4.29% to +10.20% | +9.64% | +5.88% | +3.22% | +9.36% |
| 94 | 46 | base-p22544 | head-p22544 | 21574 | 22165 | +3.03% | -2.74% to +9.43% | +4.64% | +1.45% | +3.22% | +15.23% |
| 95 | 61 | base-p2624 | head-p2624 | 21220 | 21724 | +3.30% | -1.39% to +5.92% | +5.35% | +0.02% | +3.22% | +8.15% |
| 98 | 22 | base-p15888 | head-p15888 | 21161 | 21828 | +2.62% | -5.30% to +5.50% | +3.48% | +1.79% | +3.22% | +7.49% |
| 99 | 60 | base-p28848 | head-p28848 | 21461 | 22387 | +1.32% | -0.66% to +15.95% | +2.50% | +0.29% | +3.22% | +5.47% |
| 102 | 29 | base-p16960 | head-p16960 | 21027 | 21818 | +3.77% | +0.86% to +9.48% | +5.15% | +2.43% | +3.22% | +4.28% |
| 103 | 39 | base-p17376 | head-p17376 | 21337 | 22377 | +6.31% | +2.85% to +9.54% | +9.05% | +3.38% | +3.22% | +4.73% |
| 106 | 12 | base-p15536 | head-p15536 | 21319 | 22155 | +3.37% | +0.28% to +6.52% | +4.41% | +2.36% | +3.22% | +4.16% |
| 107 | 33 | base-p26944 | head-p26944 | 21350 | 21750 | +1.32% | -7.67% to +4.52% | +1.15% | +1.49% | +3.22% | +1.61% |
| 110 | 9 | base-p20288 | head-p20288 | 20863 | 22082 | +3.17% | -0.94% to +12.40% | +6.11% | +0.97% | +3.22% | +11.54% |
| 111 | 41 | base-p1856 | head-p1856 | 20866 | 21757 | +4.42% | +1.67% to +7.66% | +6.59% | +2.34% | +3.22% | +8.52% |
| 114 | 50 | base-p32528 | head-p32528 | 21232 | 21954 | +6.17% | -13.19% to +7.98% | +8.57% | +3.88% | +3.22% | +8.19% |
| 115 | 10 | base-p30992 | head-p30992 | 21539 | 22124 | +2.57% | -2.32% to +5.92% | +3.38% | +1.77% | +3.22% | +5.28% |
| 118 | 56 | base-p22960 | head-p22960 | 20756 | 21653 | +4.23% | +2.34% to +7.16% | +7.09% | +1.52% | +3.22% | +13.92% |
| 119 | 53 | base-p27712 | head-p27712 | 21059 | 21972 | +4.67% | +1.98% to +7.21% | +5.37% | +4.00% | +3.22% | +6.42% |
| 122 | 18 | base-p5904 | head-p5904 | 21172 | 21605 | +2.71% | -0.98% to +4.05% | +5.11% | +0.08% | +3.22% | +5.68% |
| 123 | 13 | base-p26176 | head-p26176 | 21566 | 21451 | -1.27% | -9.37% to +4.72% | -0.80% | -1.73% | +3.22% | +8.11% |

## Code aligned beyond 16 bytes

`base`: 4261 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3957), 0 aligned beyond 16 bytes.

`head`: 4284 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3980), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

