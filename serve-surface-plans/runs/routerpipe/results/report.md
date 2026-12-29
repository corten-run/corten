# serve-surface-routerpipe: `routerpipe` across placements, the gated run

Run sealed-v2-880ad847-8c98-4212-a1bc-d3e7b060f01f, plan sha256 51e8e73d74a3eef5d184dace2db6d65a9fa1e8671195051ce9a9907333543283, inputs sha256 015b71988bb8fe4844ce611dd5bb9e249b09304be3065f298046b92665ba0ae5 (the 15 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 1970c8c130ef58e9d9d9ad06315b0623c42bb47b, head 01d93d2f102a2d9b2df4fc82160fd9280ded6cc0; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.122+deb13-amd64. K = 62 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122902. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 38th smallest of the 62 placement medians and the lower bound the 25th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 b7b96aff19dd4dcb35ee201edbe905ff3f2c2543acdee9aed92ad923cf216ce0, and link-orders.txt).

The workload as the plan declares it: The request and configuration of the plan router, 16 identical requests written together (batch 16): where the two connections differ most, in how a batch's heads are admitted (kind 3). Margin only: no reduction is claimed. Class pipeline-shuffled: 16 requests written together before their answers are read, no deliberate wait, no compression.

Answer checks use the generated GET request: 16 replies in order per connection write (request.lua SHA-256 6d00b413065e53a383af07d2f76b711d365440e6403f65523267946eb1a8eb01).

K = 62 is fixed by the declared PR class pipeline-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-routerpipe, as recorded | 62 of 62 | -0.17% | +0.24% | -0.71% | |
| aa-routerpipe, labels swapped | | +0.17% | +0.71% | -0.24% | A/A: **resolved** |
| change-routerpipe | 62 of 62 | -4.06% | -3.89% | -4.78% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.49% to +4.03% (standard deviation 1.79%); the change's: -8.03% to -1.08%.

- The margin, `routerpipe`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -3.6e-2, p 0.893; Spearman's correlation with run order rho 0.151, p 0.239; zero inside -0.71% to +0.24%, the 25th to the 38th sorted median: yes)
  - placement medians: standard deviation 1.79%; Shapiro-Wilk p 0.880, Anderson-Darling p 0.819; models kept: normal and smoothed
- +2% of total cycles is +2.50% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 43 of 62 (resolution: 43; margin: 43) if the remaining placements are valid. All 62 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 38th value `< 0.02` | 43 | yes | yes |
| A/A labels swapped: resolution | 38th value `< 0.02` | 41 | yes | no |
| Change: margin | 38th value `< 0.02` | 38 | yes | no |

## aa-routerpipe: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.17% | +0.24% | -0.71% | -4.49% to +4.03% | +0.17% | +0.71% | -0.24% |
| cycles, user | -0.21% | +0.34% | -0.63% | -5.38% to +4.87% | +0.22% | +0.64% | -0.33% |
| cycles, kernel | -0.33% | +0.07% | -0.51% | -1.71% to +2.18% | +0.33% | +0.52% | -0.07% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.01% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.65% | -0.32% | -0.98% | -6.24% to +7.12% | +0.66% | +0.99% | +0.32% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 40 | base-p32176 | base-p35664 | 6984 | 7063 | +0.96% | -0.03% to +2.29% | +0.93% | +0.90% | +0.01% | +2.03% |
| 4 | 36 | base-p22192 | base-p832 | 7358 | 7078 | -4.49% | -5.67% to -2.75% | -5.38% | -0.77% | -0.00% | -2.54% |
| 5 | 34 | base-p37648 | base-p27008 | 7245 | 7190 | -0.89% | -1.15% to +0.60% | -0.76% | -0.88% | -0.00% | -0.60% |
| 8 | 11 | base-p736 | base-p22496 | 7267 | 7125 | -1.54% | -4.04% to +0.06% | -2.07% | +0.69% | -0.00% | -0.88% |
| 9 | 28 | base-p6320 | base-p16928 | 7092 | 7294 | +2.47% | +2.37% to +4.18% | +3.34% | -0.59% | +0.00% | -2.83% |
| 12 | 25 | base-p11072 | base-p16224 | 7214 | 7142 | -0.83% | -7.50% to +1.68% | -0.93% | -0.43% | +0.01% | +7.12% |
| 13 | 4 | base-p40624 | base-p27648 | 7315 | 7192 | -1.36% | -2.19% to -0.97% | -1.83% | -0.10% | -0.00% | -3.54% |
| 16 | 19 | base-p16608 | base-p6592 | 7236 | 7064 | -1.17% | -3.73% to +0.40% | -1.08% | -1.00% | -0.00% | -3.97% |
| 17 | 44 | base-p38064 | base-p25440 | 7171 | 7075 | -1.37% | -2.04% to -0.80% | -1.60% | -0.81% | +0.00% | -0.70% |
| 20 | 21 | base-p1088 | base-p22096 | 7219 | 7123 | -1.28% | -2.71% to -0.10% | -1.74% | -0.36% | -0.00% | -1.21% |
| 21 | 24 | base-p37296 | base-p26896 | 7310 | 7204 | -1.36% | -2.15% to -0.73% | -1.95% | +0.18% | -0.00% | -3.13% |
| 24 | 9 | base-p20288 | base-p7008 | 7288 | 7240 | -0.54% | -1.42% to +0.32% | -0.51% | -0.30% | -0.00% | +5.13% |
| 25 | 5 | base-p10304 | base-p12880 | 7178 | 7124 | -0.75% | -3.98% to +0.64% | -0.63% | -0.50% | -0.00% | -1.33% |
| 28 | 2 | base-p15120 | base-p12160 | 7060 | 7169 | +1.98% | +0.70% to +2.38% | +2.45% | -0.48% | +0.00% | -0.88% |
| 29 | 33 | base-p26944 | base-p39424 | 7249 | 7479 | +2.79% | +1.39% to +4.44% | +3.35% | -0.83% | +0.00% | +2.38% |
| 32 | 30 | base-p31760 | base-p36528 | 7179 | 7139 | -0.55% | -1.52% to +0.15% | -0.58% | -0.23% | +0.01% | +5.12% |
| 33 | 57 | base-p33600 | base-p30304 | 7220 | 7119 | -1.93% | -3.76% to -0.96% | -2.23% | -0.51% | -0.00% | +4.68% |
| 36 | 32 | base-p16304 | base-p12080 | 7124 | 7217 | +1.63% | +1.06% to +1.97% | +2.02% | +0.07% | +0.00% | +3.05% |
| 37 | 55 | base-p12256 | base-p14480 | 7201 | 7214 | +0.23% | -0.31% to +0.66% | +0.45% | -1.04% | +0.00% | -5.73% |
| 40 | 53 | base-p27712 | base-p40592 | 7227 | 7157 | -0.41% | -4.58% to +0.22% | -0.71% | +0.69% | -0.00% | -0.65% |
| 41 | 62 | base-p13328 | base-p10608 | 7375 | 7105 | -3.52% | -3.99% to -2.23% | -4.75% | +1.86% | -0.00% | -1.93% |
| 44 | 6 | base-p21008 | base-p2192 | 7368 | 7275 | -1.26% | -2.66% to +0.84% | -1.68% | +0.96% | -0.00% | +0.93% |
| 45 | 45 | base-p11840 | base-p12848 | 7159 | 7026 | -1.91% | -2.92% to -1.37% | -2.55% | +0.20% | -0.00% | -0.85% |
| 48 | 58 | base-p7440 | base-p16736 | 7105 | 7366 | +3.87% | +2.92% to +4.55% | +4.87% | -0.09% | +0.00% | -0.53% |
| 49 | 50 | base-p32528 | base-p34240 | 7106 | 7055 | -1.10% | -2.69% to +0.21% | -1.40% | -1.28% | -0.00% | -3.27% |
| 52 | 13 | base-p26176 | base-p38000 | 7099 | 7180 | +1.25% | +0.71% to +3.30% | +1.70% | +0.56% | +0.00% | -0.32% |
| 53 | 20 | base-p31408 | base-p32768 | 7173 | 7160 | -0.39% | -2.18% to +1.67% | -0.60% | +0.49% | -0.00% | -5.05% |
| 56 | 17 | base-p36160 | base-p32064 | 7215 | 7237 | +0.07% | -0.96% to +1.45% | +0.01% | +0.78% | +0.00% | +0.77% |
| 57 | 15 | base-p10720 | base-p12528 | 7187 | 7261 | +0.55% | -0.66% to +3.68% | +0.30% | +0.59% | +0.00% | +1.33% |
| 60 | 38 | base-p6672 | base-p16656 | 7036 | 7070 | +0.31% | -0.73% to +1.48% | +0.81% | -1.14% | +0.00% | +2.95% |
| 61 | 35 | base-p11488 | base-p14400 | 7154 | 7209 | +1.13% | -0.13% to +4.56% | +1.13% | +1.12% | +0.00% | +3.99% |
| 64 | 29 | base-p16960 | base-p6256 | 7166 | 7262 | +1.34% | -0.08% to +4.37% | +1.87% | -0.71% | -0.00% | -0.35% |
| 65 | 18 | base-p5904 | base-p17280 | 7096 | 7261 | +2.15% | +1.41% to +3.01% | +2.43% | +0.23% | +0.00% | +1.31% |
| 68 | 42 | base-p12560 | base-p9504 | 7105 | 7122 | +0.19% | -0.17% to +0.58% | +0.34% | -0.36% | +0.00% | -5.10% |
| 69 | 51 | base-p2272 | base-p21632 | 7100 | 7224 | +1.92% | +0.89% to +3.71% | +2.24% | +0.58% | +0.00% | +1.60% |
| 72 | 52 | base-p12976 | base-p16256 | 7279 | 7138 | -1.57% | -3.25% to +0.28% | -1.57% | -1.29% | -0.00% | +2.59% |
| 73 | 60 | base-p28848 | base-p36768 | 7054 | 7049 | +0.04% | -4.51% to +1.35% | +0.24% | -0.88% | -0.00% | -1.57% |
| 76 | 14 | base-p36880 | base-p27312 | 7261 | 7085 | -2.55% | -2.62% to -2.31% | -3.01% | -0.58% | -0.00% | -1.50% |
| 77 | 1 | base-p320 | base-p22848 | 7245 | 7242 | -0.05% | -1.15% to +0.96% | +0.14% | -1.48% | -0.00% | +3.38% |
| 80 | 16 | base-p21424 | base-p1840 | 7112 | 7247 | +2.04% | +1.79% to +3.09% | +2.53% | +0.84% | +0.00% | -3.23% |
| 81 | 31 | base-p1504 | base-p20528 | 7172 | 7154 | -0.26% | -2.92% to +1.65% | -0.43% | +0.47% | -0.00% | -3.68% |
| 84 | 46 | base-p22544 | base-p3376 | 7378 | 7212 | -2.78% | -3.92% to -1.44% | -3.40% | -1.50% | -0.00% | +4.76% |
| 85 | 22 | base-p15888 | base-p11408 | 7215 | 7224 | +0.30% | -1.07% to +1.29% | +0.85% | -1.57% | +0.00% | -2.12% |
| 88 | 47 | base-p33248 | base-p31856 | 7339 | 7060 | -4.18% | -4.35% to -3.29% | -5.08% | +0.85% | -0.00% | -3.33% |
| 89 | 37 | base-p32832 | base-p29200 | 7188 | 7138 | -0.77% | -2.34% to +2.15% | -0.62% | -1.36% | -0.00% | -1.64% |
| 92 | 26 | base-p21776 | base-p1440 | 7132 | 7275 | +2.00% | +0.99% to +3.54% | +2.30% | +0.01% | +0.00% | -0.71% |
| 93 | 56 | base-p22960 | base-p1936 | 7095 | 7163 | +0.93% | -0.07% to +3.21% | +1.58% | -0.67% | -0.00% | -6.24% |
| 96 | 61 | base-p2624 | base-p23152 | 7123 | 7007 | -1.63% | -2.72% to +0.21% | -1.83% | -0.76% | -0.00% | -0.59% |
| 97 | 3 | base-p25824 | base-p38336 | 7166 | 7244 | +0.93% | +0.25% to +2.19% | +1.72% | -0.61% | +0.00% | -2.47% |
| 100 | 54 | base-p38416 | base-p27984 | 7251 | 7248 | +0.24% | -1.03% to +0.76% | +0.23% | -0.49% | -0.00% | -5.60% |
| 101 | 7 | base-p35808 | base-p32464 | 7105 | 7130 | +0.36% | -0.18% to +2.89% | +0.36% | +0.36% | +0.00% | +1.12% |
| 104 | 49 | base-p17728 | base-p5696 | 7107 | 7190 | +0.53% | -0.75% to +3.36% | +1.32% | -1.66% | +0.00% | +0.69% |
| 105 | 59 | base-p18144 | base-p4192 | 7139 | 7418 | +4.03% | +1.98% to +5.67% | +4.39% | +1.14% | +0.00% | +2.92% |
| 108 | 12 | base-p15536 | base-p11808 | 7131 | 7191 | +0.93% | -1.75% to +2.47% | +1.06% | +0.41% | +0.00% | +1.60% |
| 109 | 43 | base-p27360 | base-p37920 | 7205 | 7168 | -0.56% | -1.61% to -0.08% | -0.92% | +0.92% | -0.00% | -0.58% |
| 112 | 39 | base-p17376 | base-p7248 | 7179 | 6992 | -2.33% | -3.40% to -0.85% | -2.95% | +0.18% | -0.00% | +3.26% |
| 113 | 41 | base-p1856 | base-p23072 | 7075 | 7242 | +2.56% | +0.12% to +4.31% | +3.05% | -0.25% | +0.00% | -2.78% |
| 116 | 10 | base-p30992 | base-p33184 | 7300 | 7121 | -1.89% | -3.12% to -1.55% | -2.47% | -0.55% | -0.00% | -1.85% |
| 117 | 23 | base-p26592 | base-p37584 | 7176 | 7170 | -0.08% | -0.11% to +0.45% | +0.33% | -1.71% | -0.00% | +2.53% |
| 120 | 48 | base-p7088 | base-p19312 | 7125 | 7089 | -0.71% | -1.13% to +1.07% | -0.58% | -1.20% | -0.00% | +0.60% |
| 121 | 8 | base-p5552 | base-p17680 | 7324 | 7227 | -1.66% | -5.51% to +0.39% | -2.40% | +2.18% | -0.00% | -0.65% |
| 124 | 27 | base-p36576 | base-p31712 | 7291 | 7431 | +2.58% | +0.41% to +3.12% | +2.74% | +1.52% | +0.00% | -0.98% |

## change-routerpipe: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -4.06% | -3.89% | -4.78% | -8.03% to -1.08% | +4.23% | +5.03% | +4.05% |
| cycles, user | -5.01% | -4.49% | -5.73% | -9.95% to -1.15% | +5.27% | +6.08% | +4.70% |
| cycles, kernel | -0.51% | -0.26% | -0.81% | -2.60% to +1.37% | +0.52% | +0.82% | +0.26% |
| instructions, user | -5.65% | -5.65% | -5.65% | -5.66% to -5.64% | +5.98% | +5.98% | +5.98% |
| L1 instruction-cache misses, user | -4.88% | -4.25% | -5.31% | -13.16% to +2.49% | +5.14% | +5.61% | +4.44% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 40 | base-p32176 | head-p32176 | 7029 | 6962 | -1.41% | -2.45% to -0.00% | -1.84% | +0.22% | -5.65% | -6.17% |
| 3 | 36 | base-p22192 | head-p22192 | 7457 | 6866 | -8.03% | -8.68% to -6.28% | -9.95% | +0.09% | -5.64% | -3.87% |
| 6 | 34 | base-p37648 | head-p37648 | 7179 | 6812 | -4.79% | -6.05% to -3.11% | -5.45% | -2.13% | -5.65% | -4.90% |
| 7 | 11 | base-p736 | head-p736 | 7193 | 6900 | -3.89% | -6.79% to -3.18% | -5.03% | +0.23% | -5.64% | -4.78% |
| 10 | 28 | base-p6320 | head-p6320 | 7025 | 6798 | -3.62% | -3.96% to -2.16% | -4.48% | -0.30% | -5.65% | -0.24% |
| 11 | 25 | base-p11072 | head-p11072 | 7085 | 6883 | -3.02% | -3.42% to -0.41% | -3.55% | -0.02% | -5.64% | -2.71% |
| 14 | 4 | base-p40624 | head-p40624 | 7311 | 6877 | -5.82% | -7.22% to -5.05% | -7.24% | -1.71% | -5.65% | -5.32% |
| 15 | 19 | base-p16608 | head-p16608 | 7147 | 6942 | -3.35% | -4.24% to -1.17% | -3.69% | -1.67% | -5.65% | -5.31% |
| 18 | 44 | base-p38064 | head-p38064 | 7141 | 6859 | -3.27% | -4.56% to -2.94% | -3.81% | -1.51% | -5.65% | -0.99% |
| 19 | 21 | base-p1088 | head-p1088 | 7127 | 6944 | -2.46% | -3.97% to -2.04% | -3.22% | +0.46% | -5.65% | -2.21% |
| 22 | 24 | base-p37296 | head-p37296 | 7288 | 6821 | -6.44% | -6.72% to -4.13% | -7.85% | -0.72% | -5.65% | -5.12% |
| 23 | 9 | base-p20288 | head-p20288 | 7282 | 7024 | -3.40% | -5.07% to -2.40% | -4.05% | -0.54% | -5.65% | -2.37% |
| 26 | 5 | base-p10304 | head-p10304 | 7094 | 6818 | -3.98% | -6.12% to -3.14% | -4.96% | -0.03% | -5.65% | -5.27% |
| 27 | 2 | base-p15120 | head-p15120 | 7118 | 6714 | -5.83% | -9.00% to -4.17% | -6.85% | -1.39% | -5.64% | -6.33% |
| 30 | 33 | base-p26944 | head-p26944 | 7243 | 6954 | -3.99% | -5.42% to -3.41% | -4.80% | -0.66% | -5.65% | -5.18% |
| 31 | 30 | base-p31760 | head-p31760 | 7243 | 6845 | -5.13% | -6.03% to -4.00% | -6.28% | -1.09% | -5.65% | +2.49% |
| 34 | 57 | base-p33600 | head-p33600 | 7206 | 6923 | -3.92% | -4.25% to -3.20% | -4.49% | -0.62% | -5.65% | +0.61% |
| 35 | 32 | base-p16304 | head-p16304 | 7125 | 6770 | -4.64% | -5.83% to -4.12% | -5.73% | -0.27% | -5.65% | -4.17% |
| 38 | 55 | base-p12256 | head-p12256 | 7201 | 7042 | -2.08% | -4.42% to -0.84% | -2.65% | +0.18% | -5.64% | -4.86% |
| 39 | 53 | base-p27712 | head-p27712 | 7240 | 6840 | -5.19% | -6.12% to -4.24% | -6.51% | +0.41% | -5.65% | -4.33% |
| 42 | 62 | base-p13328 | head-p13328 | 7453 | 6823 | -8.01% | -10.95% to -6.30% | -9.58% | -1.54% | -5.65% | -7.82% |
| 43 | 6 | base-p21008 | head-p21008 | 7352 | 6904 | -6.02% | -6.50% to -5.48% | -7.73% | +0.49% | -5.66% | -4.19% |
| 46 | 45 | base-p11840 | head-p11840 | 7187 | 6892 | -4.10% | -5.51% to -2.21% | -5.38% | -0.26% | -5.65% | -7.26% |
| 47 | 58 | base-p7440 | head-p7440 | 7123 | 6747 | -5.34% | -7.17% to -3.05% | -6.36% | -0.50% | -5.65% | -5.06% |
| 50 | 50 | base-p32528 | head-p32528 | 7117 | 6818 | -4.43% | -5.49% to -0.53% | -5.42% | +0.34% | -5.65% | -9.09% |
| 51 | 13 | base-p26176 | head-p26176 | 7183 | 6938 | -3.79% | -3.97% to -2.03% | -4.02% | -1.69% | -5.65% | -2.54% |
| 54 | 20 | base-p31408 | head-p31408 | 7193 | 6997 | -2.87% | -3.52% to -1.35% | -3.22% | -1.13% | -5.65% | -7.07% |
| 55 | 17 | base-p36160 | head-p36160 | 7096 | 6906 | -2.81% | -3.80% to -2.49% | -3.51% | -0.10% | -5.64% | -3.41% |
| 58 | 15 | base-p10720 | head-p10720 | 7198 | 6967 | -3.53% | -3.76% to -2.72% | -4.06% | -1.18% | -5.65% | -8.05% |
| 59 | 38 | base-p6672 | head-p6672 | 7150 | 6936 | -2.82% | -3.52% to -2.09% | -3.20% | -0.94% | -5.64% | -1.72% |
| 62 | 35 | base-p11488 | head-p11488 | 7203 | 6871 | -3.93% | -5.78% to -2.26% | -4.84% | -0.26% | -5.65% | -5.75% |
| 63 | 29 | base-p16960 | head-p16960 | 7110 | 7018 | -1.08% | -2.05% to +0.26% | -1.28% | -0.12% | -5.64% | -0.35% |
| 66 | 18 | base-p5904 | head-p5904 | 7050 | 6909 | -1.75% | -3.56% to +1.92% | -2.44% | +1.00% | -5.65% | -1.53% |
| 67 | 42 | base-p12560 | head-p12560 | 7079 | 6934 | -2.07% | -2.83% to -0.41% | -2.06% | -1.67% | -5.64% | -3.55% |
| 70 | 51 | base-p2272 | head-p2272 | 7169 | 6781 | -5.36% | -6.38% to -4.95% | -6.45% | -0.50% | -5.65% | -2.80% |
| 71 | 52 | base-p12976 | head-p12976 | 7152 | 6994 | -2.37% | -4.64% to +0.13% | -3.17% | +1.37% | -5.64% | -1.58% |
| 74 | 60 | base-p28848 | head-p28848 | 7135 | 6790 | -4.88% | -5.65% to -4.42% | -5.60% | -2.22% | -5.65% | -6.20% |
| 75 | 14 | base-p36880 | head-p36880 | 7315 | 6875 | -5.98% | -8.68% to -4.88% | -7.23% | -0.82% | -5.65% | -6.19% |
| 78 | 1 | base-p320 | head-p320 | 7168 | 6989 | -2.84% | -4.58% to -0.79% | -3.16% | -2.07% | -5.65% | -4.11% |
| 79 | 16 | base-p21424 | head-p21424 | 7149 | 6828 | -4.78% | -5.50% to -0.15% | -6.25% | -0.24% | -5.65% | -4.25% |
| 82 | 31 | base-p1504 | head-p1504 | 7127 | 6792 | -4.75% | -6.44% to -2.76% | -5.66% | -1.16% | -5.65% | -0.32% |
| 83 | 46 | base-p22544 | head-p22544 | 7309 | 6845 | -5.78% | -8.58% to -5.41% | -7.31% | -0.37% | -5.65% | -4.31% |
| 86 | 22 | base-p15888 | head-p15888 | 7211 | 6788 | -5.96% | -6.82% to -2.12% | -7.19% | -1.51% | -5.65% | -5.47% |
| 87 | 47 | base-p33248 | head-p33248 | 7274 | 6972 | -4.08% | -4.68% to -3.28% | -4.81% | -1.08% | -5.64% | -9.05% |
| 90 | 37 | base-p32832 | head-p32832 | 7117 | 6815 | -4.64% | -5.42% to -3.45% | -5.96% | +0.35% | -5.65% | -4.78% |
| 91 | 26 | base-p21776 | head-p21776 | 7142 | 6739 | -4.97% | -6.44% to -4.01% | -5.95% | -1.12% | -5.65% | -5.81% |
| 94 | 56 | base-p22960 | head-p22960 | 7155 | 7120 | -1.12% | -1.90% to +1.55% | -1.15% | +0.41% | -5.64% | -8.89% |
| 95 | 61 | base-p2624 | head-p2624 | 7150 | 6979 | -3.14% | -5.18% to -0.15% | -4.02% | +0.43% | -5.65% | -2.60% |
| 98 | 3 | base-p25824 | head-p25824 | 7245 | 6842 | -5.56% | -6.16% to -3.93% | -6.68% | -0.81% | -5.65% | -5.26% |
| 99 | 54 | base-p38416 | head-p38416 | 7282 | 6795 | -6.69% | -7.39% to -5.57% | -7.71% | -2.60% | -5.65% | -13.16% |
| 102 | 7 | base-p35808 | head-p35808 | 7092 | 6852 | -3.55% | -5.07% to -2.14% | -4.46% | -0.18% | -5.65% | -6.28% |
| 103 | 49 | base-p17728 | head-p17728 | 7091 | 6944 | -1.88% | -3.82% to -0.64% | -2.27% | -1.41% | -5.64% | -5.65% |
| 106 | 59 | base-p18144 | head-p18144 | 7134 | 6821 | -3.95% | -5.39% to -3.13% | -4.98% | +0.18% | -5.64% | -8.04% |
| 107 | 12 | base-p15536 | head-p15536 | 7232 | 6799 | -5.19% | -10.69% to -4.67% | -6.67% | +0.21% | -5.64% | -4.21% |
| 110 | 43 | base-p27360 | head-p27360 | 7165 | 6890 | -4.03% | -5.21% to -3.08% | -4.92% | -0.11% | -5.65% | -5.41% |
| 111 | 39 | base-p17376 | head-p17376 | 7164 | 6826 | -4.80% | -5.93% to -3.50% | -5.86% | -0.52% | -5.65% | -1.84% |
| 114 | 41 | base-p1856 | head-p1856 | 7079 | 6947 | -2.13% | -2.93% to -0.82% | -2.32% | -1.66% | -5.65% | -5.58% |
| 115 | 10 | base-p30992 | head-p30992 | 7269 | 6848 | -5.66% | -6.16% to -4.55% | -7.13% | +0.02% | -5.65% | -6.53% |
| 118 | 23 | base-p26592 | head-p26592 | 7199 | 6827 | -5.28% | -7.31% to -4.20% | -6.00% | -1.35% | -5.65% | -6.29% |
| 119 | 48 | base-p7088 | head-p7088 | 7071 | 6920 | -2.23% | -4.55% to -0.39% | -2.83% | -0.98% | -5.64% | -4.42% |
| 122 | 8 | base-p5552 | head-p5552 | 7338 | 6882 | -5.93% | -7.03% to -5.39% | -7.51% | +0.72% | -5.65% | -3.61% |
| 123 | 27 | base-p36576 | head-p36576 | 7279 | 6940 | -4.94% | -11.33% to -3.86% | -5.97% | -0.72% | -5.64% | -5.63% |

## Code aligned beyond 16 bytes

`base`: 6103 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5698), 0 aligned beyond 16 bytes.

`head`: 6064 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5659), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

