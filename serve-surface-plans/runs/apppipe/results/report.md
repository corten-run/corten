# serve-surface-apppipe: `apppipe` across placements, the gated run

Run sealed-v2-47a9684d-1eb4-4dbe-9554-1be3b4f11791, plan sha256 a97ee0c4479eaf312cd4dbf345210f3c4f2bf3eb645a9c2659bbd688d3ff712f, inputs sha256 015b71988bb8fe4844ce611dd5bb9e249b09304be3065f298046b92665ba0ae5 (the 15 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 1970c8c130ef58e9d9d9ad06315b0623c42bb47b, head 01d93d2f102a2d9b2df4fc82160fd9280ded6cc0; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.122+deb13-amd64. K = 62 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122904. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 38th smallest of the 62 placement medians and the lower bound the 25th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 2341774e0237261af3463534d97def603644b534236e5a2600d0beab58c0dc3d, and link-orders.txt).

The workload as the plan declares it: The request and configuration of the plan app, 16 identical requests written together (batch 16) (kind 3). Margin only: no reduction is claimed. Class pipeline-shuffled: 16 requests written together before their answers are read, no deliberate wait, no compression.

Answer checks use the generated GET request: 16 replies in order per connection write (request.lua SHA-256 6d00b413065e53a383af07d2f76b711d365440e6403f65523267946eb1a8eb01).

K = 62 is fixed by the declared PR class pipeline-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-apppipe, as recorded | 62 of 62 | -0.30% | +0.07% | -0.84% | |
| aa-apppipe, labels swapped | | +0.30% | +0.85% | -0.07% | A/A: **resolved** |
| change-apppipe | 62 of 62 | -0.25% | +0.51% | -1.03% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.66% to +5.61% (standard deviation 2.19%); the change's: -3.73% to +5.53%.

- The margin, `apppipe`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -2.4e-1, p 0.069; Spearman's correlation with run order rho -1.1e-2, p 0.934; zero inside -0.84% to +0.07%, the 25th to the 38th sorted median: yes)
  - placement medians: standard deviation 2.19%; Shapiro-Wilk p 0.025, Anderson-Darling p 0.009; models kept: smoothed
- +2% of total cycles is +2.61% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 49 of 62 (resolution: 49; margin: 49) if the remaining placements are valid. All 62 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 38th value `< 0.02` | 47 | yes | no |
| A/A labels swapped: resolution | 38th value `< 0.02` | 49 | yes | yes |
| Change: margin | 38th value `< 0.02` | 45 | yes | no |

## aa-apppipe: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.30% | +0.07% | -0.84% | -4.66% to +5.61% | +0.30% | +0.85% | -0.07% |
| cycles, user | -0.28% | +0.28% | -1.03% | -5.47% to +7.23% | +0.28% | +1.05% | -0.28% |
| cycles, kernel | +0.11% | +0.49% | -0.15% | -2.89% to +2.84% | -0.10% | +0.15% | -0.48% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.01% to +0.01% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.55% | +1.13% | +0.25% | -7.70% to +6.50% | -0.55% | -0.25% | -1.12% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 13 | base-p26176 | base-p38000 | 6123 | 6151 | -0.09% | -0.90% to +1.56% | +0.28% | -0.76% | +0.00% | +0.61% |
| 4 | 19 | base-p16608 | base-p6592 | 6151 | 6044 | -2.28% | -3.17% to -0.85% | -2.26% | -1.60% | -0.00% | -3.48% |
| 5 | 1 | base-p320 | base-p22848 | 6094 | 6090 | +0.50% | -3.66% to +3.29% | +0.31% | +1.11% | +0.00% | +0.40% |
| 8 | 57 | base-p33600 | base-p30304 | 6235 | 6326 | +0.80% | -1.76% to +3.54% | +1.40% | +0.80% | +0.00% | +3.51% |
| 9 | 26 | base-p21776 | base-p1440 | 6167 | 5993 | -2.16% | -5.02% to -1.12% | -2.46% | -1.17% | -0.00% | +0.92% |
| 12 | 2 | base-p15120 | base-p12160 | 6160 | 6105 | -0.89% | -1.12% to +1.23% | -1.09% | -0.30% | -0.00% | +2.27% |
| 13 | 8 | base-p5552 | base-p17680 | 6097 | 6220 | +2.15% | -0.98% to +2.36% | +2.10% | +1.08% | +0.00% | -1.87% |
| 16 | 37 | base-p32832 | base-p29200 | 6002 | 6252 | +3.62% | +2.72% to +5.22% | +4.26% | +1.35% | +0.00% | +5.61% |
| 17 | 16 | base-p21424 | base-p1840 | 6051 | 6146 | +1.04% | +0.29% to +4.34% | +1.47% | -0.08% | -0.00% | +0.25% |
| 20 | 42 | base-p12560 | base-p9504 | 6181 | 6115 | -0.70% | -3.07% to -0.10% | -1.14% | +0.07% | -0.00% | -1.80% |
| 21 | 41 | base-p1856 | base-p23072 | 6238 | 6249 | +0.01% | -0.91% to +0.40% | +0.06% | +0.29% | -0.00% | -3.69% |
| 24 | 25 | base-p11072 | base-p16224 | 6110 | 6091 | -0.59% | -0.87% to +0.53% | -0.73% | +0.50% | -0.00% | +2.85% |
| 25 | 40 | base-p32176 | base-p35664 | 6186 | 6122 | -1.20% | -2.21% to -0.23% | -2.23% | +1.33% | -0.00% | -3.83% |
| 28 | 50 | base-p32528 | base-p34240 | 6203 | 6341 | +1.83% | +1.23% to +4.06% | +2.75% | -0.46% | +0.00% | +3.48% |
| 29 | 46 | base-p22544 | base-p3376 | 6118 | 6133 | +0.07% | -0.36% to +3.75% | -0.33% | +1.18% | +0.01% | +1.13% |
| 32 | 5 | base-p10304 | base-p12880 | 6101 | 6308 | +3.94% | +2.56% to +4.74% | +4.64% | +1.39% | +0.00% | +0.71% |
| 33 | 29 | base-p16960 | base-p6256 | 6197 | 6068 | -2.42% | -3.06% to -1.28% | -3.06% | +0.72% | +0.00% | +0.40% |
| 36 | 7 | base-p35808 | base-p32464 | 6127 | 5930 | -3.23% | -3.88% to -2.15% | -3.86% | -1.01% | -0.00% | -3.58% |
| 37 | 15 | base-p10720 | base-p12528 | 6097 | 6123 | +0.83% | -0.39% to +1.26% | +1.11% | -0.35% | +0.00% | -7.70% |
| 40 | 30 | base-p31760 | base-p36528 | 6120 | 6051 | -1.42% | -2.69% to +1.51% | -1.16% | -1.36% | -0.00% | +1.79% |
| 41 | 12 | base-p15536 | base-p11808 | 6092 | 6244 | +2.77% | -1.15% to +3.77% | +2.69% | +2.84% | +0.00% | +2.93% |
| 44 | 44 | base-p38064 | base-p25440 | 6235 | 6114 | -2.33% | -2.99% to -1.06% | -3.42% | +1.62% | -0.00% | +2.06% |
| 45 | 38 | base-p6672 | base-p16656 | 6179 | 6165 | -0.84% | -3.42% to +1.98% | -1.16% | +0.21% | -0.00% | -5.00% |
| 48 | 49 | base-p17728 | base-p5696 | 6156 | 6028 | -2.20% | -3.55% to -0.25% | -2.61% | +0.15% | -0.00% | +0.17% |
| 49 | 62 | base-p13328 | base-p10608 | 6050 | 6070 | +0.61% | -0.95% to +3.15% | +1.35% | -0.94% | +0.00% | +5.67% |
| 52 | 60 | base-p28848 | base-p36768 | 6153 | 6120 | -0.81% | -2.85% to +0.51% | -0.22% | -2.51% | -0.00% | +0.75% |
| 53 | 58 | base-p7440 | base-p16736 | 6029 | 6065 | +0.61% | +0.02% to +2.85% | +1.40% | -1.76% | +0.00% | +1.34% |
| 56 | 6 | base-p21008 | base-p2192 | 6151 | 6178 | +1.36% | -0.74% to +2.98% | +1.33% | +1.43% | +0.00% | -0.93% |
| 57 | 51 | base-p2272 | base-p21632 | 6164 | 6113 | -0.83% | -1.92% to +1.55% | -1.03% | -0.54% | -0.00% | +1.67% |
| 60 | 24 | base-p37296 | base-p26896 | 6133 | 6166 | -1.01% | -6.55% to +5.13% | -0.81% | -1.59% | -0.00% | +2.43% |
| 61 | 34 | base-p37648 | base-p27008 | 6162 | 6314 | +2.50% | +0.13% to +7.21% | +2.72% | +1.22% | +0.00% | +0.27% |
| 64 | 36 | base-p22192 | base-p832 | 6188 | 6121 | -1.25% | -1.61% to +1.86% | -1.89% | +1.17% | -0.00% | -0.29% |
| 65 | 35 | base-p11488 | base-p14400 | 6177 | 6017 | -2.16% | -4.22% to -1.56% | -2.94% | +0.34% | -0.00% | +2.88% |
| 68 | 39 | base-p17376 | base-p7248 | 6135 | 6368 | +3.47% | +2.57% to +10.72% | +4.64% | -0.05% | +0.00% | -0.09% |
| 69 | 61 | base-p2624 | base-p23152 | 6157 | 6054 | -1.77% | -4.94% to +1.24% | -2.26% | +0.31% | -0.01% | -0.21% |
| 72 | 21 | base-p1088 | base-p22096 | 6105 | 6253 | +3.58% | +1.60% to +8.22% | +4.50% | +1.26% | +0.01% | +6.50% |
| 73 | 10 | base-p30992 | base-p33184 | 6124 | 6059 | -1.12% | -2.73% to +2.08% | -0.86% | -1.30% | +0.00% | +1.77% |
| 76 | 28 | base-p6320 | base-p16928 | 6122 | 6337 | +4.73% | -0.55% to +4.96% | +5.36% | +1.67% | +0.00% | +1.20% |
| 77 | 17 | base-p36160 | base-p32064 | 6192 | 6066 | -2.09% | -2.64% to +1.07% | -1.89% | -1.59% | -0.00% | +2.98% |
| 80 | 47 | base-p33248 | base-p31856 | 6324 | 6183 | -2.22% | -3.89% to -1.37% | -2.45% | -1.44% | -0.00% | -1.78% |
| 81 | 33 | base-p26944 | base-p39424 | 6127 | 6079 | -0.80% | -1.78% to +2.67% | -1.89% | +2.71% | +0.00% | -0.91% |
| 84 | 48 | base-p7088 | base-p19312 | 6176 | 6174 | -0.35% | -2.25% to +2.18% | -0.01% | -1.19% | +0.01% | +2.31% |
| 85 | 11 | base-p736 | base-p22496 | 6205 | 6120 | -1.12% | -1.93% to -0.57% | -0.81% | -2.89% | -0.00% | +0.46% |
| 88 | 18 | base-p5904 | base-p17280 | 6203 | 6095 | -2.41% | -4.09% to -0.49% | -3.66% | +1.77% | -0.00% | +0.55% |
| 89 | 22 | base-p15888 | base-p11408 | 6092 | 6389 | +4.87% | +2.90% to +6.16% | +6.12% | +1.36% | +0.00% | -2.05% |
| 92 | 20 | base-p31408 | base-p32768 | 6214 | 6059 | -2.44% | -2.81% to +1.47% | -2.69% | -1.13% | -0.00% | +0.55% |
| 93 | 43 | base-p27360 | base-p37920 | 6111 | 6201 | +1.93% | +0.54% to +3.11% | +2.44% | +0.49% | +0.00% | -1.31% |
| 96 | 55 | base-p12256 | base-p14480 | 6076 | 6226 | +2.55% | +0.75% to +5.39% | +3.57% | -0.71% | +0.00% | -2.36% |
| 97 | 52 | base-p12976 | base-p16256 | 6086 | 6107 | +0.13% | -7.34% to +1.72% | +0.36% | -0.64% | +0.00% | +6.16% |
| 100 | 32 | base-p16304 | base-p12080 | 6171 | 6100 | -1.55% | -2.49% to +0.38% | -1.74% | -0.92% | -0.00% | -2.04% |
| 101 | 9 | base-p20288 | base-p7008 | 6073 | 6212 | +1.22% | -1.40% to +4.81% | +1.70% | -0.91% | +0.00% | +0.53% |
| 104 | 59 | base-p18144 | base-p4192 | 6239 | 6249 | -0.06% | -1.59% to +1.99% | -0.02% | +0.56% | +0.00% | +2.81% |
| 105 | 3 | base-p25824 | base-p38336 | 6105 | 6451 | +5.61% | +4.11% to +6.85% | +7.23% | -0.07% | +0.00% | -0.23% |
| 108 | 23 | base-p26592 | base-p37584 | 6263 | 6206 | -1.40% | -2.19% to -0.21% | -1.94% | +1.02% | -0.00% | -0.78% |
| 109 | 45 | base-p11840 | base-p12848 | 6128 | 6123 | -0.25% | -0.66% to +2.75% | -0.68% | +2.10% | +0.00% | -2.16% |
| 112 | 56 | base-p22960 | base-p1936 | 6024 | 6094 | +1.22% | -1.06% to +2.55% | +0.79% | +1.65% | +0.00% | +1.56% |
| 113 | 14 | base-p36880 | base-p27312 | 6265 | 6149 | -1.50% | -3.39% to -0.76% | -2.64% | +2.03% | -0.01% | +3.00% |
| 116 | 54 | base-p38416 | base-p27984 | 6044 | 6247 | +3.55% | +1.58% to +17.81% | +4.58% | +0.42% | +0.01% | +5.00% |
| 117 | 53 | base-p27712 | base-p40592 | 6188 | 6207 | +0.01% | -15.24% to +2.47% | -0.11% | -0.15% | -0.01% | -0.91% |
| 120 | 31 | base-p1504 | base-p20528 | 6134 | 6025 | -1.74% | -3.34% to -1.06% | -2.39% | +0.04% | -0.00% | +0.59% |
| 121 | 27 | base-p36576 | base-p31712 | 6274 | 5994 | -4.66% | -5.30% to -1.62% | -5.47% | -1.97% | +0.01% | -3.79% |
| 124 | 4 | base-p40624 | base-p27648 | 6193 | 6179 | +0.02% | -1.94% to +0.86% | +0.02% | -0.04% | -0.00% | +1.58% |

## change-apppipe: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.25% | +0.51% | -1.03% | -3.73% to +5.53% | +0.26% | +1.06% | -0.50% |
| cycles, user | -0.14% | +0.45% | -1.05% | -4.97% to +7.02% | +0.14% | +1.07% | -0.41% |
| cycles, kernel | +0.04% | +0.36% | -0.17% | -2.72% to +2.76% | -0.04% | +0.17% | -0.36% |
| instructions, user | +0.10% | +0.10% | +0.10% | +0.08% to +0.11% | -0.10% | -0.10% | -0.10% |
| L1 instruction-cache misses, user | +0.55% | +1.49% | -0.46% | -5.45% to +6.79% | -0.55% | +0.47% | -1.47% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 13 | base-p26176 | head-p26176 | 6119 | 6132 | +0.04% | -1.32% to +3.07% | +0.02% | +0.18% | +0.10% | -0.13% |
| 3 | 19 | base-p16608 | head-p16608 | 6221 | 6036 | -3.20% | -4.64% to -0.62% | -3.68% | -0.88% | +0.09% | -0.53% |
| 6 | 1 | base-p320 | head-p320 | 6101 | 5983 | -1.76% | -3.72% to -0.96% | -1.82% | -2.72% | +0.09% | +5.64% |
| 7 | 57 | base-p33600 | head-p33600 | 6154 | 6327 | +2.91% | +1.05% to +4.16% | +3.31% | +1.59% | +0.10% | +4.77% |
| 10 | 26 | base-p21776 | head-p21776 | 6037 | 6199 | +3.65% | +0.97% to +5.79% | +4.39% | +1.83% | +0.10% | -0.46% |
| 11 | 2 | base-p15120 | head-p15120 | 6118 | 6104 | -0.62% | -1.16% to +1.61% | -0.60% | -0.54% | +0.10% | +3.22% |
| 14 | 8 | base-p5552 | head-p5552 | 6123 | 6163 | +0.51% | -6.13% to +1.60% | +0.28% | -0.05% | +0.10% | +0.64% |
| 15 | 37 | base-p32832 | head-p32832 | 6088 | 6095 | +1.13% | -0.70% to +1.52% | +1.19% | -0.28% | +0.10% | +5.50% |
| 18 | 16 | base-p21424 | head-p21424 | 6202 | 6166 | -0.18% | -1.33% to +0.39% | -0.44% | +0.68% | +0.10% | -0.02% |
| 19 | 42 | base-p12560 | head-p12560 | 6234 | 6022 | -3.24% | -3.57% to -2.28% | -4.07% | -0.56% | +0.09% | +2.03% |
| 22 | 41 | base-p1856 | head-p1856 | 6250 | 6051 | -3.23% | -4.71% to -2.61% | -4.59% | +1.04% | +0.09% | +2.03% |
| 23 | 25 | base-p11072 | head-p11072 | 6132 | 6044 | -2.06% | -4.18% to +1.05% | -2.46% | -0.08% | +0.09% | -0.36% |
| 26 | 40 | base-p32176 | head-p32176 | 6255 | 6105 | -1.68% | -4.55% to +0.27% | -1.93% | -0.85% | +0.10% | -2.15% |
| 27 | 50 | base-p32528 | head-p32528 | 6263 | 6050 | -3.58% | -4.56% to +0.17% | -4.61% | +0.34% | +0.09% | +0.10% |
| 30 | 46 | base-p22544 | head-p22544 | 6086 | 6096 | +0.41% | -0.11% to +2.03% | -0.20% | +2.76% | +0.10% | +0.38% |
| 31 | 5 | base-p10304 | head-p10304 | 6241 | 6135 | -1.26% | -4.45% to -0.54% | -1.56% | -0.25% | +0.10% | +1.58% |
| 34 | 29 | base-p16960 | head-p16960 | 6182 | 6148 | +0.60% | -2.40% to +3.67% | +0.20% | +1.94% | +0.08% | +4.79% |
| 35 | 7 | base-p35808 | head-p35808 | 6094 | 6170 | +1.13% | +1.05% to +1.38% | +1.77% | -0.40% | +0.10% | -3.89% |
| 38 | 15 | base-p10720 | head-p10720 | 6062 | 6151 | +1.16% | -1.02% to +1.71% | +1.72% | -0.71% | +0.10% | -2.60% |
| 39 | 30 | base-p31760 | head-p31760 | 6132 | 6069 | -1.01% | -6.11% to +1.83% | -1.14% | -0.51% | +0.08% | +1.49% |
| 42 | 12 | base-p15536 | head-p15536 | 6149 | 6225 | +1.17% | +0.82% to +7.31% | +1.34% | +1.99% | +0.10% | +0.60% |
| 43 | 44 | base-p38064 | head-p38064 | 6238 | 6196 | -1.44% | -4.32% to +0.78% | -2.05% | +0.61% | +0.09% | -3.23% |
| 46 | 38 | base-p6672 | head-p6672 | 6115 | 6347 | +3.95% | +2.69% to +4.98% | +5.10% | +0.07% | +0.10% | +3.57% |
| 47 | 49 | base-p17728 | head-p17728 | 6086 | 6227 | +1.81% | +0.81% to +4.86% | +2.09% | +0.97% | +0.10% | +3.24% |
| 50 | 62 | base-p13328 | head-p13328 | 6092 | 6010 | -1.29% | -6.02% to +4.34% | -0.61% | -1.25% | +0.10% | +3.18% |
| 51 | 60 | base-p28848 | head-p28848 | 6163 | 6144 | -0.33% | -2.55% to +1.90% | -0.02% | -1.16% | +0.09% | -0.97% |
| 54 | 58 | base-p7440 | head-p7440 | 6023 | 6282 | +4.43% | +1.86% to +5.89% | +5.30% | +0.01% | +0.10% | +2.95% |
| 55 | 6 | base-p21008 | head-p21008 | 6179 | 6170 | +0.08% | -2.41% to +3.40% | +0.45% | -0.29% | +0.09% | -1.02% |
| 58 | 51 | base-p2272 | head-p2272 | 6056 | 6330 | +4.62% | +2.61% to +10.49% | +5.69% | +2.39% | +0.10% | +5.72% |
| 59 | 24 | base-p37296 | head-p37296 | 6014 | 6199 | +3.24% | -0.30% to +4.42% | +4.43% | -1.45% | +0.10% | +1.90% |
| 62 | 34 | base-p37648 | head-p37648 | 6175 | 6119 | -0.98% | -2.68% to +3.41% | -0.83% | -0.56% | +0.10% | +2.50% |
| 63 | 36 | base-p22192 | head-p22192 | 6273 | 6203 | -0.20% | -1.37% to +0.79% | +0.33% | -1.11% | +0.10% | -0.84% |
| 66 | 35 | base-p11488 | head-p11488 | 6142 | 6184 | +0.41% | -0.22% to +3.60% | +0.59% | -0.11% | +0.09% | -1.61% |
| 67 | 39 | base-p17376 | head-p17376 | 6158 | 6214 | +0.96% | -1.41% to +1.97% | +0.88% | +1.04% | +0.10% | +2.66% |
| 70 | 61 | base-p2624 | head-p2624 | 6150 | 6130 | -0.31% | -6.37% to +0.18% | -0.33% | -2.25% | +0.10% | -1.35% |
| 71 | 21 | base-p1088 | head-p1088 | 6055 | 6141 | +1.25% | +0.15% to +3.78% | +1.84% | +1.68% | +0.10% | +1.13% |
| 74 | 10 | base-p30992 | head-p30992 | 6153 | 6131 | +0.74% | -1.15% to +1.87% | +0.74% | +0.77% | +0.10% | +0.78% |
| 75 | 28 | base-p6320 | head-p6320 | 6055 | 6234 | +2.82% | +2.21% to +3.72% | +3.43% | +0.53% | +0.10% | -2.36% |
| 78 | 17 | base-p36160 | head-p36160 | 6232 | 6086 | -2.72% | -4.15% to -0.47% | -2.54% | -1.14% | +0.08% | +3.85% |
| 79 | 47 | base-p33248 | head-p33248 | 6311 | 6092 | -3.58% | -4.08% to -3.26% | -4.21% | -1.24% | +0.09% | -1.74% |
| 82 | 33 | base-p26944 | head-p26944 | 6211 | 6070 | -1.42% | -4.57% to -0.14% | -2.01% | +1.24% | +0.10% | +0.76% |
| 83 | 48 | base-p7088 | head-p7088 | 6158 | 6062 | -1.67% | -2.17% to -0.32% | -2.09% | +0.13% | +0.09% | -2.78% |
| 86 | 11 | base-p736 | head-p736 | 6243 | 6215 | -1.03% | -3.32% to +4.71% | -1.05% | +0.09% | +0.10% | -2.57% |
| 87 | 18 | base-p5904 | head-p5904 | 6263 | 6121 | -2.49% | -3.62% to -2.11% | -3.30% | +0.76% | +0.08% | +1.79% |
| 90 | 22 | base-p15888 | head-p15888 | 6208 | 5987 | -2.69% | -4.26% to -0.46% | -3.30% | -0.17% | +0.09% | -3.79% |
| 91 | 20 | base-p31408 | head-p31408 | 6136 | 6198 | +0.85% | +0.40% to +1.63% | +1.04% | +0.36% | +0.10% | +0.51% |
| 94 | 43 | base-p27360 | head-p27360 | 6115 | 6349 | +3.83% | +2.59% to +6.22% | +4.69% | +1.48% | +0.11% | -1.70% |
| 95 | 55 | base-p12256 | head-p12256 | 5987 | 6346 | +5.38% | +3.69% to +6.44% | +6.76% | +0.81% | +0.10% | +4.81% |
| 98 | 52 | base-p12976 | head-p12976 | 6061 | 6223 | +2.76% | +1.57% to +4.08% | +2.70% | +2.44% | +0.10% | -0.79% |
| 99 | 32 | base-p16304 | head-p16304 | 6137 | 6072 | -1.61% | -2.62% to -0.42% | -2.23% | +0.56% | +0.09% | -5.45% |
| 102 | 9 | base-p20288 | head-p20288 | 6061 | 6379 | +5.53% | +4.63% to +5.75% | +7.02% | +0.29% | +0.10% | +2.22% |
| 103 | 59 | base-p18144 | head-p18144 | 6193 | 6172 | -1.24% | -1.84% to +0.29% | -1.54% | +0.75% | +0.10% | +1.08% |
| 106 | 3 | base-p25824 | head-p25824 | 6030 | 6121 | +1.03% | +0.84% to +2.22% | +1.19% | +1.24% | +0.10% | +5.32% |
| 107 | 23 | base-p26592 | head-p26592 | 6139 | 5998 | -2.57% | -3.39% to -1.20% | -3.25% | -0.76% | +0.10% | -4.47% |
| 110 | 45 | base-p11840 | head-p11840 | 6122 | 5992 | -2.64% | -3.21% to +0.16% | -3.08% | -0.75% | +0.09% | -2.91% |
| 111 | 56 | base-p22960 | head-p22960 | 6018 | 6207 | +3.08% | +1.72% to +6.48% | +3.79% | +0.79% | +0.10% | -1.31% |
| 114 | 14 | base-p36880 | head-p36880 | 6258 | 6149 | -1.62% | -2.92% to -1.28% | -2.10% | -0.16% | +0.10% | -1.84% |
| 115 | 54 | base-p38416 | head-p38416 | 6101 | 6207 | +2.23% | +0.63% to +2.39% | +2.59% | +0.98% | +0.10% | +6.79% |
| 118 | 53 | base-p27712 | head-p27712 | 6117 | 6027 | -2.16% | -3.26% to +0.59% | -2.31% | -1.14% | +0.10% | -3.44% |
| 119 | 31 | base-p1504 | head-p1504 | 6179 | 6171 | -0.50% | -1.09% to +1.02% | -0.07% | -2.04% | +0.10% | +4.13% |
| 122 | 27 | base-p36576 | head-p36576 | 6244 | 6072 | -2.53% | -3.52% to -1.18% | -3.20% | -1.17% | +0.09% | -2.98% |
| 123 | 4 | base-p40624 | head-p40624 | 6256 | 5994 | -3.73% | -6.89% to -2.40% | -4.97% | -0.12% | +0.08% | +4.25% |

## Code aligned beyond 16 bytes

`base`: 6103 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5698), 0 aligned beyond 16 bytes.

`head`: 6064 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5659), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

