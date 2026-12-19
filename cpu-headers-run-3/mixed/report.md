# cpu-headers-3: `mixed` across placements, the gated run

Run sealed-v2-bc734e77-8b67-4854-9fd6-90ae9bdbde72, plan sha256 72dfcfdec1da78bedb8e3813f51d657fcb617ac6d668706e92d35db2527e6649, inputs sha256 db4fd500b9a9baaa0eb6fd7fc31cffa9b57d34d2f6e49f7ceef070c8bd71948c (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5c80bf64855180c49470558e4e1dbc3c523259d2, head aaa1d76b1a86a0465f6c3968dc93a0e3252950a9; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 62 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121813. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 38th smallest of the 62 placement medians and the lower bound the 25th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 fc18e01ace2b4de3a15d4600dfd4b624a7fc7bd2108cde4583337dd1faf7fb14, and link-orders.txt).

The workload as the plan declares it: The read workload's request, then GET /text with the same browser lines, written together on each write of a kept connection: two replies a write, read in order. /text is an app route through the stages that no plan answers. On the head the connection's first /text is parsed while the planned read before it is answered, held unbuilt, and then filled into a map when the router finds no plan for it (kind 5, the held-then-filled path); the connection then mixes planned requests with others and holds no head again, so every later head on it, planned read or /text, is decoded into its map as it is read, as on the base, where both are decoded into maps. A turn's cycles a request are those of a pair halved. Pipeline class: two requests are written before their replies are read, so the largest applicable class (docs/design.md, Choice 72) is pipeline-shuffled, not ordinary-shuffled.

Answer checks use the generated GET request: 2 replies in order per connection write (request.lua SHA-256 77316f2443db1646562f0f3bd392a2e43ba6308d93a04c01885933e46a6ba169).

K = 62 is fixed by the declared PR class pipeline-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-mixed, as recorded | 62 of 62 | +0.42% | +0.66% | +0.13% | |
| aa-mixed, labels swapped | | -0.42% | -0.13% | -0.64% | A/A: **resolved** |
| change-mixed | 62 of 62 | +0.46% | +0.73% | +0.22% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.03% to +2.70% (standard deviation 1.35%); the change's: -3.46% to +3.43%.

- The margin, `mixed`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.010, p 0.825; Spearman's correlation with run order rho -1.4e-2, p 0.913; zero inside +0.13% to +0.66%, the 25th to the 38th sorted median: no)
  - placement medians: standard deviation 1.35%; Shapiro-Wilk p 0.043, Anderson-Darling p 0.042; models kept: smoothed
- +2% of total cycles is +4.23% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 45 of 62 (resolution: 41; margin: 45) if the remaining placements are valid. All 62 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 38th value `< 0.02` | 41 | yes | no |
| A/A labels swapped: resolution | 38th value `< 0.02` | 40 | yes | no |
| Change: margin | 38th value `< 0.02` | 45 | yes | yes |

## aa-mixed: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.42% | +0.66% | +0.13% | -4.03% to +2.70% | -0.42% | -0.13% | -0.64% |
| cycles, user | +0.29% | +0.73% | -0.03% | -4.04% to +3.47% | -0.27% | +0.03% | -0.73% |
| cycles, kernel | +0.23% | +0.58% | +0.00% | -3.63% to +4.65% | -0.22% | -0.00% | -0.57% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.01% to +0.01% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.31% | +0.08% | -0.87% | -5.38% to +5.94% | +0.31% | +0.92% | -0.08% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 24 | base-p37296 | base-p26896 | 17908 | 18128 | +0.71% | -3.19% to +4.03% | -0.39% | +1.07% | +0.00% | -0.87% |
| 4 | 25 | base-p11072 | base-p16224 | 17905 | 18071 | +1.45% | -1.92% to +2.88% | +2.91% | +0.16% | +0.00% | +1.05% |
| 5 | 44 | base-p38064 | base-p25440 | 17720 | 18119 | +2.26% | -0.94% to +5.80% | +3.47% | +1.18% | +0.00% | +5.94% |
| 8 | 5 | base-p10304 | base-p12880 | 18019 | 18173 | +0.86% | -2.07% to +2.38% | +0.30% | +1.33% | -0.00% | -1.15% |
| 9 | 30 | base-p31760 | base-p36528 | 17811 | 17992 | +1.70% | +0.36% to +4.17% | +2.17% | +1.39% | +0.00% | -1.70% |
| 12 | 8 | base-p5552 | base-p17680 | 17767 | 17848 | +0.51% | -2.94% to +3.93% | -2.41% | +1.57% | +0.00% | -1.84% |
| 13 | 26 | base-p21776 | base-p1440 | 18193 | 18003 | -1.04% | -3.35% to +5.22% | -1.52% | -0.13% | -0.00% | -2.19% |
| 16 | 6 | base-p21008 | base-p2192 | 17835 | 18143 | +2.25% | -1.76% to +3.95% | -0.86% | +4.65% | +0.00% | -2.42% |
| 17 | 31 | base-p1504 | base-p20528 | 17918 | 17951 | +0.32% | -0.18% to +1.35% | -0.54% | +1.27% | -0.00% | +2.23% |
| 20 | 7 | base-p35808 | base-p32464 | 17878 | 17901 | -0.94% | -1.58% to +5.12% | +0.73% | -2.15% | -0.00% | +0.74% |
| 21 | 51 | base-p2272 | base-p21632 | 17872 | 17865 | +0.08% | -1.84% to +0.86% | +0.23% | -0.93% | +0.00% | -0.26% |
| 24 | 52 | base-p12976 | base-p16256 | 18034 | 17804 | -1.62% | -2.22% to +2.35% | -0.33% | -2.71% | -0.00% | -3.68% |
| 25 | 37 | base-p32832 | base-p29200 | 18142 | 18233 | +0.51% | -2.26% to +4.22% | +0.33% | +0.43% | -0.00% | -3.55% |
| 28 | 4 | base-p40624 | base-p27648 | 18067 | 18217 | +1.77% | -2.40% to +2.56% | +1.93% | +1.62% | +0.01% | -0.81% |
| 29 | 23 | base-p26592 | base-p37584 | 18229 | 18057 | -1.23% | -2.38% to +3.51% | -3.37% | +0.35% | -0.00% | -2.06% |
| 32 | 34 | base-p37648 | base-p27008 | 17852 | 17698 | -0.37% | -1.48% to +1.17% | +0.91% | -1.43% | -0.00% | -0.84% |
| 33 | 2 | base-p15120 | base-p12160 | 17955 | 17728 | -1.27% | -1.53% to -1.21% | -2.72% | +0.05% | -0.00% | -1.78% |
| 36 | 28 | base-p6320 | base-p16928 | 17729 | 17807 | +0.25% | +0.08% to +2.97% | +1.87% | -0.14% | +0.00% | -1.01% |
| 37 | 49 | base-p17728 | base-p5696 | 17681 | 17825 | +0.51% | -1.60% to +3.67% | -0.50% | +1.45% | +0.00% | +1.62% |
| 40 | 16 | base-p21424 | base-p1840 | 17856 | 17870 | +0.30% | -1.14% to +1.85% | +2.20% | -0.77% | -0.00% | -0.33% |
| 41 | 19 | base-p16608 | base-p6592 | 18242 | 17913 | -1.26% | -2.36% to +0.44% | -0.03% | -1.75% | -0.00% | -0.03% |
| 44 | 35 | base-p11488 | base-p14400 | 17839 | 17639 | -1.58% | -9.90% to +2.84% | -0.36% | -3.10% | -0.00% | -3.12% |
| 45 | 14 | base-p36880 | base-p27312 | 18061 | 17441 | -3.22% | -4.57% to -1.09% | -2.72% | -3.63% | -0.00% | -4.33% |
| 48 | 47 | base-p33248 | base-p31856 | 17890 | 18021 | +0.13% | -0.73% to +2.21% | +1.22% | -0.76% | +0.00% | -2.57% |
| 49 | 3 | base-p25824 | base-p38336 | 17701 | 17974 | +1.18% | +0.73% to +1.65% | +0.76% | +1.49% | +0.00% | -0.83% |
| 52 | 40 | base-p32176 | base-p35664 | 17874 | 17914 | +0.93% | -2.27% to +3.09% | -0.58% | +2.33% | +0.00% | +1.39% |
| 53 | 62 | base-p13328 | base-p10608 | 18411 | 18087 | -1.90% | -6.21% to +2.49% | -1.02% | -2.67% | -0.00% | -3.25% |
| 56 | 32 | base-p16304 | base-p12080 | 18009 | 18390 | +2.12% | +0.45% to +11.89% | +1.99% | +2.24% | +0.00% | +5.82% |
| 57 | 15 | base-p10720 | base-p12528 | 18036 | 17882 | +0.21% | -7.17% to +2.72% | +0.17% | +0.17% | -0.00% | -1.59% |
| 60 | 57 | base-p33600 | base-p30304 | 17954 | 18015 | +0.43% | -4.12% to +1.93% | -0.93% | +1.67% | +0.00% | +0.08% |
| 61 | 27 | base-p36576 | base-p31712 | 17978 | 18040 | +1.10% | -1.94% to +2.42% | +1.51% | +0.48% | +0.00% | +4.48% |
| 64 | 59 | base-p18144 | base-p4192 | 17761 | 17638 | -0.59% | -1.13% to -0.24% | -2.03% | +0.69% | -0.01% | -4.37% |
| 65 | 58 | base-p7440 | base-p16736 | 18151 | 18090 | +0.69% | -2.16% to +2.18% | +0.48% | -0.42% | -0.00% | -0.23% |
| 68 | 42 | base-p12560 | base-p9504 | 17992 | 18207 | +0.54% | -1.25% to +1.68% | -0.01% | +1.02% | -0.00% | -0.05% |
| 69 | 45 | base-p11840 | base-p12848 | 17988 | 17737 | -1.23% | -3.63% to -0.31% | -0.89% | -1.53% | -0.00% | -0.19% |
| 72 | 1 | base-p320 | base-p22848 | 17883 | 18249 | +1.19% | +0.44% to +6.33% | +2.55% | +0.14% | +0.00% | +3.73% |
| 73 | 17 | base-p36160 | base-p32064 | 17744 | 17793 | +0.66% | -1.89% to +1.92% | +0.12% | +0.22% | +0.00% | +3.93% |
| 76 | 20 | base-p31408 | base-p32768 | 18145 | 18368 | +1.23% | -4.32% to +5.18% | +1.56% | +0.95% | +0.00% | +0.64% |
| 77 | 55 | base-p12256 | base-p14480 | 18182 | 17906 | -4.03% | -10.79% to +0.14% | -3.77% | -3.54% | -0.00% | -1.18% |
| 80 | 11 | base-p736 | base-p22496 | 17777 | 17747 | -0.38% | -1.65% to +1.47% | +0.28% | -1.05% | +0.00% | -2.04% |
| 81 | 36 | base-p22192 | base-p832 | 17840 | 18009 | +1.74% | -2.72% to +2.64% | +1.54% | +0.04% | +0.00% | +2.47% |
| 84 | 54 | base-p38416 | base-p27984 | 18013 | 18210 | +0.07% | -2.11% to +3.12% | -2.22% | +2.45% | +0.00% | +1.05% |
| 85 | 48 | base-p7088 | base-p19312 | 18234 | 18275 | +0.22% | -1.66% to +6.53% | -0.72% | +1.85% | +0.00% | -1.93% |
| 88 | 21 | base-p1088 | base-p22096 | 17775 | 18188 | +1.01% | +0.64% to +4.33% | +1.44% | +1.67% | +0.00% | -0.74% |
| 89 | 43 | base-p27360 | base-p37920 | 17904 | 17898 | -0.03% | -1.56% to +4.49% | +0.71% | -0.56% | -0.00% | +1.35% |
| 92 | 38 | base-p6672 | base-p16656 | 18170 | 18235 | +0.12% | -0.37% to +0.51% | -0.00% | +0.23% | -0.00% | -2.25% |
| 93 | 46 | base-p22544 | base-p3376 | 18004 | 18098 | +0.46% | -3.68% to +0.78% | +0.92% | -0.02% | -0.00% | +3.19% |
| 96 | 61 | base-p2624 | base-p23152 | 17761 | 17871 | +0.67% | -0.85% to +1.96% | +2.71% | -1.09% | -0.00% | -1.71% |
| 97 | 22 | base-p15888 | base-p11408 | 18087 | 18278 | +1.06% | -2.09% to +4.79% | +0.70% | +1.46% | +0.00% | +3.32% |
| 100 | 60 | base-p28848 | base-p36768 | 18303 | 17851 | -2.36% | -3.78% to -0.90% | -4.04% | -0.62% | -0.00% | -5.38% |
| 101 | 29 | base-p16960 | base-p6256 | 18256 | 17849 | -2.23% | -8.37% to +14.72% | -3.33% | -1.24% | -0.00% | -5.26% |
| 104 | 39 | base-p17376 | base-p7248 | 17771 | 17990 | +1.43% | -1.06% to +2.16% | +0.80% | +0.58% | +0.00% | +2.79% |
| 105 | 12 | base-p15536 | base-p11808 | 18185 | 18300 | +1.13% | -2.32% to +2.46% | +0.93% | +2.15% | +0.00% | -0.91% |
| 108 | 33 | base-p26944 | base-p39424 | 18048 | 17886 | -0.25% | -1.70% to +0.99% | -0.91% | +0.35% | -0.00% | +3.06% |
| 109 | 9 | base-p20288 | base-p7008 | 18011 | 18147 | +0.78% | -2.02% to +4.40% | +2.30% | +0.00% | +0.00% | -0.45% |
| 112 | 41 | base-p1856 | base-p23072 | 17613 | 18010 | +2.70% | -0.09% to +4.73% | +2.89% | +2.35% | +0.00% | +3.52% |
| 113 | 50 | base-p32528 | base-p34240 | 17921 | 17897 | -0.45% | -3.26% to +1.91% | +0.96% | -1.69% | -0.00% | +2.87% |
| 116 | 10 | base-p30992 | base-p33184 | 18057 | 17820 | -1.22% | -2.72% to -0.37% | -2.32% | -0.88% | -0.00% | -0.29% |
| 117 | 56 | base-p22960 | base-p1936 | 17713 | 18136 | +1.56% | -2.10% to +4.98% | +2.62% | +0.62% | +0.00% | +1.33% |
| 120 | 53 | base-p27712 | base-p40592 | 18088 | 17944 | -0.91% | -5.37% to +2.14% | -0.49% | -1.29% | -0.00% | +0.57% |
| 121 | 18 | base-p5904 | base-p17280 | 18264 | 18256 | +0.41% | -2.12% to +2.80% | +0.52% | +0.32% | -0.00% | +2.96% |
| 124 | 13 | base-p26176 | base-p38000 | 17943 | 18096 | +1.55% | -2.57% to +2.49% | +1.01% | +1.32% | +0.00% | +3.11% |

## change-mixed: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.46% | +0.73% | +0.22% | -3.46% to +3.43% | -0.44% | -0.19% | -0.72% |
| cycles, user | +0.62% | +1.47% | +0.12% | -3.62% to +5.13% | -0.62% | -0.12% | -1.45% |
| cycles, kernel | +0.24% | +0.52% | -0.16% | -3.47% to +3.47% | -0.24% | +0.17% | -0.49% |
| instructions, user | +0.33% | +0.33% | +0.33% | +0.32% to +0.33% | -0.32% | -0.32% | -0.32% |
| L1 instruction-cache misses, user | +0.63% | +1.15% | +0.01% | -4.16% to +7.28% | -0.62% | +0.01% | -1.13% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 24 | base-p37296 | head-p37296 | 17904 | 18048 | +0.49% | -1.33% to +4.12% | -0.07% | -0.56% | +0.33% | -2.58% |
| 3 | 25 | base-p11072 | head-p11072 | 17929 | 18036 | +1.89% | -1.34% to +2.10% | +3.70% | +0.46% | +0.33% | +3.35% |
| 6 | 44 | base-p38064 | head-p38064 | 17725 | 18167 | +2.15% | +0.29% to +3.79% | +2.90% | +1.84% | +0.33% | +7.11% |
| 7 | 5 | base-p10304 | head-p10304 | 18381 | 18290 | +1.25% | -4.62% to +3.97% | +3.56% | -1.03% | +0.33% | -4.16% |
| 10 | 30 | base-p31760 | head-p31760 | 18070 | 18316 | +1.30% | -0.25% to +3.95% | +1.25% | +1.72% | +0.33% | +0.01% |
| 11 | 8 | base-p5552 | head-p5552 | 17985 | 18040 | +0.47% | -1.98% to +3.20% | +1.16% | -0.16% | +0.33% | -1.52% |
| 14 | 26 | base-p21776 | head-p21776 | 17986 | 17853 | -1.26% | -2.08% to -0.09% | -0.98% | -1.51% | +0.32% | -0.38% |
| 15 | 6 | base-p21008 | head-p21008 | 18045 | 17815 | -1.27% | -4.43% to +2.51% | -1.50% | -1.42% | +0.32% | -2.84% |
| 18 | 31 | base-p1504 | head-p1504 | 17845 | 18295 | +2.34% | +1.82% to +4.07% | +2.93% | +2.46% | +0.33% | +5.71% |
| 19 | 7 | base-p35808 | head-p35808 | 17838 | 17957 | -0.50% | -1.86% to +1.63% | +0.22% | -1.18% | +0.32% | -0.37% |
| 22 | 51 | base-p2272 | head-p2272 | 17922 | 18138 | +1.01% | -1.14% to +8.78% | +1.98% | +0.15% | +0.33% | -0.17% |
| 23 | 52 | base-p12976 | head-p12976 | 17997 | 18140 | +0.38% | -1.44% to +2.47% | +1.56% | +0.90% | +0.32% | +3.68% |
| 26 | 37 | base-p32832 | head-p32832 | 18014 | 18023 | +0.34% | -1.22% to +1.32% | +0.57% | -0.33% | +0.33% | +1.08% |
| 27 | 4 | base-p40624 | head-p40624 | 18144 | 18011 | -0.29% | -1.84% to +0.60% | -0.49% | -0.20% | +0.33% | -1.66% |
| 30 | 23 | base-p26592 | head-p26592 | 18290 | 18042 | -1.57% | -3.95% to +1.39% | -3.62% | +0.07% | +0.32% | -0.91% |
| 31 | 34 | base-p37648 | head-p37648 | 17858 | 18049 | +0.90% | -0.64% to +1.63% | +0.57% | +0.27% | +0.33% | +0.30% |
| 34 | 2 | base-p15120 | head-p15120 | 17922 | 18393 | +2.10% | +1.68% to +5.31% | +2.27% | +2.63% | +0.33% | +6.51% |
| 35 | 28 | base-p6320 | head-p6320 | 18108 | 17913 | -0.96% | -2.67% to +0.90% | +0.24% | -1.41% | +0.32% | +1.95% |
| 38 | 49 | base-p17728 | head-p17728 | 17707 | 17699 | -0.38% | -0.96% to +2.78% | -1.17% | +1.19% | +0.33% | +2.36% |
| 39 | 16 | base-p21424 | head-p21424 | 17767 | 18115 | +2.59% | +1.30% to +4.22% | +2.79% | +1.31% | +0.33% | +4.95% |
| 42 | 19 | base-p16608 | head-p16608 | 18358 | 17794 | -3.46% | -4.42% to +0.10% | -2.52% | -3.47% | +0.32% | -0.91% |
| 43 | 35 | base-p11488 | head-p11488 | 17911 | 18049 | +0.71% | +0.10% to +2.60% | +1.26% | +0.21% | +0.33% | +0.54% |
| 46 | 14 | base-p36880 | head-p36880 | 18095 | 18193 | +0.73% | +0.16% to +1.15% | -0.17% | +0.82% | +0.33% | +0.56% |
| 47 | 47 | base-p33248 | head-p33248 | 17801 | 17825 | -0.02% | -1.01% to +2.25% | +1.63% | -0.58% | +0.33% | +0.70% |
| 50 | 3 | base-p25824 | head-p25824 | 17995 | 17888 | -0.21% | -1.21% to +0.36% | +0.86% | -1.21% | +0.32% | +1.15% |
| 51 | 40 | base-p32176 | head-p32176 | 18025 | 17965 | +0.83% | -1.64% to +1.80% | +1.61% | +0.14% | +0.33% | +0.25% |
| 54 | 62 | base-p13328 | head-p13328 | 18236 | 18047 | +0.74% | -3.75% to +1.73% | -1.40% | +1.66% | +0.33% | -3.22% |
| 55 | 32 | base-p16304 | head-p16304 | 18011 | 17897 | -0.63% | -3.88% to +2.55% | -0.64% | -0.82% | +0.33% | -1.37% |
| 58 | 15 | base-p10720 | head-p10720 | 17650 | 18290 | +2.38% | +0.86% to +5.26% | +3.25% | +1.60% | +0.33% | +2.62% |
| 59 | 57 | base-p33600 | head-p33600 | 18035 | 18025 | -0.54% | -3.14% to +2.89% | -1.64% | -0.16% | +0.33% | -0.59% |
| 62 | 27 | base-p36576 | head-p36576 | 17944 | 18002 | -0.28% | -1.71% to +6.04% | +0.29% | -0.79% | +0.32% | +2.90% |
| 63 | 59 | base-p18144 | head-p18144 | 17736 | 17774 | +0.67% | -0.55% to +2.22% | +1.72% | -0.26% | +0.33% | -0.41% |
| 66 | 58 | base-p7440 | head-p7440 | 17906 | 18137 | +0.98% | -1.59% to +4.26% | +2.25% | -0.14% | +0.32% | +1.29% |
| 67 | 42 | base-p12560 | head-p12560 | 18114 | 18235 | +0.47% | -1.33% to +6.96% | +1.81% | +1.01% | +0.33% | +3.47% |
| 70 | 45 | base-p11840 | head-p11840 | 18039 | 17853 | -0.65% | -1.90% to +2.22% | -1.20% | +0.37% | +0.32% | -0.01% |
| 71 | 1 | base-p320 | head-p320 | 17875 | 18044 | +1.01% | -0.69% to +2.88% | +2.66% | -0.15% | +0.33% | +4.43% |
| 74 | 17 | base-p36160 | head-p36160 | 17848 | 17813 | -0.44% | -2.22% to +1.54% | +0.09% | -0.58% | +0.32% | +0.80% |
| 75 | 20 | base-p31408 | head-p31408 | 17963 | 18155 | +0.22% | -1.58% to +3.13% | +0.67% | +0.55% | +0.33% | +2.34% |
| 78 | 55 | base-p12256 | head-p12256 | 17690 | 17576 | -1.40% | -2.16% to +4.22% | -2.65% | +0.66% | +0.33% | -3.35% |
| 79 | 11 | base-p736 | head-p736 | 17880 | 18168 | +2.04% | -4.51% to +3.32% | +2.83% | +0.29% | +0.33% | +4.76% |
| 82 | 36 | base-p22192 | head-p22192 | 18039 | 17739 | -1.69% | -3.46% to +0.24% | -1.92% | -1.91% | +0.32% | -0.01% |
| 83 | 54 | base-p38416 | head-p38416 | 17885 | 18088 | +0.98% | -0.32% to +5.64% | +2.45% | +0.27% | +0.33% | -0.18% |
| 86 | 48 | base-p7088 | head-p7088 | 18114 | 17734 | -1.67% | -2.62% to -1.46% | -2.07% | -1.84% | +0.32% | -0.57% |
| 87 | 21 | base-p1088 | head-p1088 | 17631 | 18151 | +2.95% | -2.71% to +3.73% | +1.70% | +3.37% | +0.33% | +1.16% |
| 90 | 43 | base-p27360 | head-p27360 | 18167 | 18085 | -0.45% | -5.41% to +3.38% | +1.77% | -2.38% | +0.32% | +1.14% |
| 91 | 38 | base-p6672 | head-p6672 | 18077 | 18581 | +1.62% | +0.22% to +6.10% | +0.07% | +3.29% | +0.33% | +1.97% |
| 94 | 46 | base-p22544 | head-p22544 | 18184 | 18287 | +0.45% | -0.29% to +0.91% | +0.12% | +0.82% | +0.33% | +7.28% |
| 95 | 61 | base-p2624 | head-p2624 | 17861 | 18379 | +1.78% | +0.39% to +4.96% | +4.05% | +0.35% | +0.32% | +1.00% |
| 98 | 22 | base-p15888 | head-p15888 | 17978 | 17910 | -0.92% | -4.86% to +1.64% | -0.96% | -0.89% | +0.32% | +1.76% |
| 99 | 60 | base-p28848 | head-p28848 | 18458 | 18457 | -0.01% | -0.71% to +0.35% | -0.71% | +0.52% | +0.33% | -1.56% |
| 102 | 29 | base-p16960 | head-p16960 | 18233 | 18460 | +0.57% | +0.41% to +2.07% | -0.04% | +2.09% | +0.33% | -1.90% |
| 103 | 39 | base-p17376 | head-p17376 | 17994 | 18334 | +1.93% | +0.34% to +3.18% | +1.90% | +1.24% | +0.33% | -0.29% |
| 106 | 12 | base-p15536 | head-p15536 | 17972 | 18216 | +1.17% | -0.13% to +2.26% | +1.47% | +0.90% | +0.33% | -0.38% |
| 107 | 33 | base-p26944 | head-p26944 | 18009 | 17788 | -1.23% | -6.08% to -0.58% | -0.83% | -2.17% | +0.32% | +0.30% |
| 110 | 9 | base-p20288 | head-p20288 | 18068 | 18002 | +0.37% | -0.93% to +2.63% | +1.34% | -0.90% | +0.33% | +1.93% |
| 111 | 41 | base-p1856 | head-p1856 | 17535 | 18017 | +3.43% | -6.59% to +4.66% | +5.13% | +1.70% | +0.33% | +0.21% |
| 114 | 50 | base-p32528 | head-p32528 | 17936 | 18007 | +0.28% | -1.70% to +2.46% | +1.73% | -0.74% | +0.33% | +1.96% |
| 115 | 10 | base-p30992 | head-p30992 | 18190 | 18148 | -0.06% | -1.37% to +0.52% | -1.33% | +0.74% | +0.32% | -0.49% |
| 118 | 56 | base-p22960 | head-p22960 | 18001 | 18056 | +0.34% | -2.95% to +4.92% | -0.26% | +1.35% | +0.33% | +2.37% |
| 119 | 53 | base-p27712 | head-p27712 | 18230 | 18263 | +0.14% | -3.86% to +5.13% | +2.53% | -1.30% | +0.32% | +3.09% |
| 122 | 18 | base-p5904 | head-p5904 | 18034 | 18358 | +1.66% | +0.82% to +5.36% | -0.33% | +3.47% | +0.33% | +0.75% |
| 123 | 13 | base-p26176 | head-p26176 | 17623 | 18040 | +1.66% | -5.03% to +2.62% | +0.29% | +2.45% | +0.33% | +2.43% |

## Code aligned beyond 16 bytes

`base`: 4261 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3957), 0 aligned beyond 16 bytes.

`head`: 4284 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3980), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

