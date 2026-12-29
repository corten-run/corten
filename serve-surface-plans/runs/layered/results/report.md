# serve-surface-layered: `layered` across placements, the gated run

Run sealed-v2-b1ef65a9-1a74-44ed-96db-0e8bca766b7b, plan sha256 26136b63305d3fd307abf41686caefd7f5c257acc348a7e0caa5d96f3ddc3b42, inputs sha256 b526aefb3d7dc642013bacbd1bc683db10e132133aaceecb2b7df833280274c3 (the 15 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 1970c8c130ef58e9d9d9ad06315b0623c42bb47b, head 01d93d2f102a2d9b2df4fc82160fd9280ded6cc0; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122905. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 d3a2daf176f3d5010a00926d095b94180cae721b7b47101a5ce8b2b120ea7f12, and link-orders.txt).

The workload as the plan declares it: GET /baseline11?a=1&b=2 to the counted kit's configuration api-layer: the api configuration's app inside a tower layer that does nothing (App::layer). The allocation that holds the layer's service is one pointer larger on the head (kind 3). Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-layered, as recorded | 53 of 53 | +0.07% | +0.25% | -0.28% | |
| aa-layered, labels swapped | | -0.07% | +0.28% | -0.23% | A/A: **resolved** |
| change-layered | 53 of 53 | +0.02% | +0.49% | -0.27% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.39% to +2.33% (standard deviation 1.24%); the change's: -4.19% to +2.15%.

- The margin, `layered`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.118, p 0.301; Spearman's correlation with run order rho 0.274, p 0.048; zero inside -0.28% to +0.25%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.24%; Shapiro-Wilk p 0.149, Anderson-Darling p 0.622; models kept: normal and smoothed
- +2% of total cycles is +6.62% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 35 of 53 (resolution: 35; margin: 35) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 34 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 35 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 33 | yes | no |

## aa-layered: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.07% | +0.25% | -0.28% | -4.39% to +2.33% | -0.07% | +0.28% | -0.23% |
| cycles, user | +0.33% | +1.01% | -1.20% | -9.38% to +5.46% | -0.33% | +1.21% | -0.98% |
| cycles, kernel | +0.08% | +0.27% | -0.17% | -2.24% to +1.38% | -0.08% | +0.17% | -0.27% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.01% to +0.01% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +1.70% | +2.05% | -0.22% | -6.54% to +9.92% | -1.60% | +0.22% | -2.00% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 41 | base-p1856 | base-p23072 | 36875 | 36292 | -1.58% | -5.50% to +2.03% | -3.67% | -0.63% | -0.00% | -5.82% |
| 4 | 25 | base-p11072 | base-p16224 | 35546 | 35850 | +0.86% | -0.94% to +2.40% | +2.54% | +0.10% | +0.00% | +2.29% |
| 5 | 42 | base-p12560 | base-p9504 | 36853 | 36059 | -1.86% | -3.22% to -0.07% | -3.40% | -1.53% | -0.00% | -1.89% |
| 8 | 51 | base-p2272 | base-p21632 | 36093 | 35423 | -2.16% | -2.58% to +2.14% | -3.91% | -1.12% | -0.01% | -0.06% |
| 9 | 49 | base-p17728 | base-p5696 | 36502 | 36277 | -0.62% | -1.25% to -0.21% | -1.20% | -0.29% | +0.00% | -0.26% |
| 12 | 39 | base-p17376 | base-p7248 | 36300 | 35649 | -1.52% | -2.24% to -0.56% | -5.85% | +0.53% | +0.01% | -4.77% |
| 13 | 13 | base-p26176 | base-p38000 | 35845 | 36252 | +0.90% | -0.15% to +2.43% | +0.62% | +0.33% | -0.00% | +1.40% |
| 16 | 48 | base-p7088 | base-p19312 | 36166 | 35958 | -1.24% | -2.59% to +3.66% | -0.67% | -1.49% | -0.00% | +4.98% |
| 17 | 4 | base-p40624 | base-p27648 | 36657 | 35027 | -4.39% | -5.85% to -0.84% | -9.38% | -2.15% | +0.00% | -5.77% |
| 20 | 37 | base-p32832 | base-p29200 | 35856 | 35590 | -0.82% | -1.39% to +0.56% | -1.53% | +0.22% | -0.00% | +3.43% |
| 21 | 19 | base-p16608 | base-p6592 | 36026 | 35923 | -0.48% | -0.98% to +2.09% | -2.13% | +0.35% | -0.00% | -2.80% |
| 24 | 34 | base-p37648 | base-p27008 | 36125 | 36084 | -0.22% | -1.65% to +0.72% | -2.69% | +0.90% | +0.00% | -2.23% |
| 25 | 20 | base-p31408 | base-p32768 | 35530 | 36023 | +1.72% | -2.03% to +1.84% | +4.70% | +0.10% | +0.00% | +2.11% |
| 28 | 24 | base-p37296 | base-p26896 | 35523 | 35844 | +0.87% | -0.55% to +2.01% | +1.99% | +0.08% | +0.00% | +7.00% |
| 29 | 50 | base-p32528 | base-p34240 | 35800 | 36263 | +1.08% | +0.43% to +2.53% | +4.54% | +0.65% | +0.00% | +3.19% |
| 32 | 26 | base-p21776 | base-p1440 | 35627 | 35644 | +0.07% | -0.79% to +0.64% | +0.33% | -0.23% | -0.00% | -1.88% |
| 33 | 22 | base-p15888 | base-p11408 | 35855 | 36595 | +2.33% | -2.71% to +4.43% | +5.46% | +0.61% | -0.00% | +7.05% |
| 36 | 11 | base-p736 | base-p22496 | 36161 | 36010 | +0.03% | -1.51% to +1.30% | +0.36% | -0.37% | -0.00% | +1.83% |
| 37 | 35 | base-p11488 | base-p14400 | 36469 | 36165 | -0.96% | -1.65% to +1.75% | -1.90% | -0.54% | -0.00% | -4.29% |
| 40 | 10 | base-p30992 | base-p33184 | 36497 | 36178 | -0.71% | -1.40% to +1.42% | +3.00% | -2.22% | -0.00% | +5.25% |
| 41 | 6 | base-p21008 | base-p2192 | 35722 | 35925 | +0.87% | -1.07% to +1.07% | +1.36% | +0.13% | +0.00% | +2.82% |
| 44 | 28 | base-p6320 | base-p16928 | 36100 | 35859 | -0.67% | -2.01% to +2.22% | -0.84% | -0.20% | -0.00% | -4.04% |
| 45 | 47 | base-p33248 | base-p31856 | 35793 | 36051 | +0.72% | +0.55% to +1.94% | +3.05% | -0.17% | -0.00% | +5.45% |
| 48 | 36 | base-p22192 | base-p832 | 35842 | 35910 | +0.56% | -0.85% to +0.97% | +3.15% | -0.55% | +0.00% | -0.45% |
| 49 | 27 | base-p36576 | base-p31712 | 35860 | 35744 | +0.25% | -1.57% to +2.42% | +1.47% | -0.56% | +0.00% | +1.88% |
| 52 | 8 | base-p5552 | base-p17680 | 36236 | 35788 | -1.48% | -2.41% to +0.87% | -1.69% | -0.88% | +0.00% | +8.43% |
| 53 | 23 | base-p26592 | base-p37584 | 36211 | 36403 | +0.24% | -3.51% to +2.19% | +0.52% | +0.41% | -0.00% | +2.39% |
| 56 | 53 | base-p27712 | base-p40592 | 36103 | 36094 | -0.28% | -2.67% to +2.81% | -0.98% | +0.04% | -0.00% | +1.86% |
| 57 | 15 | base-p10720 | base-p12528 | 36210 | 35850 | -0.99% | -1.46% to +1.21% | -2.62% | -0.28% | -0.00% | -0.33% |
| 60 | 29 | base-p16960 | base-p6256 | 35911 | 35961 | +0.09% | -0.95% to +1.01% | +1.57% | -0.42% | +0.01% | -1.38% |
| 61 | 32 | base-p16304 | base-p12080 | 36464 | 36298 | -0.83% | -2.07% to +1.72% | -2.27% | +0.52% | -0.00% | +0.26% |
| 64 | 40 | base-p32176 | base-p35664 | 36237 | 36535 | +0.60% | -0.18% to +1.14% | +3.78% | -0.76% | +0.00% | +5.90% |
| 65 | 46 | base-p22544 | base-p3376 | 36038 | 36213 | +0.42% | -0.59% to +1.88% | +1.01% | +0.30% | +0.00% | +2.05% |
| 68 | 3 | base-p25824 | base-p38336 | 35746 | 36023 | +0.10% | -1.79% to +1.81% | +0.93% | +0.41% | +0.00% | +5.55% |
| 69 | 7 | base-p35808 | base-p32464 | 35946 | 36147 | +0.65% | -2.87% to +1.99% | +1.48% | -0.02% | +0.00% | +5.63% |
| 72 | 45 | base-p11840 | base-p12848 | 35700 | 36183 | +1.16% | -0.40% to +3.01% | +1.72% | +0.70% | +0.00% | +7.36% |
| 73 | 44 | base-p38064 | base-p25440 | 36576 | 36513 | +0.13% | -3.43% to +2.38% | -2.60% | +0.36% | +0.00% | +1.80% |
| 76 | 12 | base-p15536 | base-p11808 | 35536 | 36201 | +1.90% | -0.37% to +2.37% | +5.24% | -0.14% | +0.00% | +1.70% |
| 77 | 17 | base-p36160 | base-p32064 | 36076 | 36064 | -0.21% | -0.47% to +3.51% | +0.61% | +0.54% | -0.00% | +1.90% |
| 80 | 1 | base-p320 | base-p22848 | 35760 | 36272 | +1.78% | -1.70% to +2.81% | +2.17% | +0.24% | +0.00% | +3.98% |
| 81 | 52 | base-p12976 | base-p16256 | 36026 | 35391 | -2.34% | -3.91% to -0.01% | -1.73% | -2.24% | -0.01% | -6.34% |
| 84 | 31 | base-p1504 | base-p20528 | 36239 | 36258 | -0.14% | -1.23% to +3.56% | -1.60% | +0.61% | -0.00% | -3.32% |
| 85 | 2 | base-p15120 | base-p12160 | 36263 | 36321 | +0.31% | -0.27% to +0.52% | -1.43% | +1.04% | +0.00% | +6.11% |
| 88 | 14 | base-p36880 | base-p27312 | 36086 | 35826 | -0.59% | -2.48% to +1.64% | -3.02% | +0.49% | -0.00% | -2.76% |
| 89 | 9 | base-p20288 | base-p7008 | 35998 | 36170 | -0.38% | -2.10% to +4.68% | -2.69% | +0.66% | +0.00% | +1.37% |
| 92 | 38 | base-p6672 | base-p16656 | 35861 | 35956 | +0.26% | -1.09% to +2.42% | +3.22% | -0.98% | +0.00% | -0.21% |
| 93 | 33 | base-p26944 | base-p39424 | 36576 | 36057 | -0.91% | -2.93% to +1.00% | -2.81% | -0.06% | -0.00% | -3.91% |
| 96 | 5 | base-p10304 | base-p12880 | 35762 | 35975 | -0.76% | -2.37% to +1.80% | -0.39% | -0.92% | +0.00% | -6.54% |
| 97 | 16 | base-p21424 | base-p1840 | 35509 | 36064 | +1.99% | +0.93% to +2.20% | +2.79% | +1.38% | +0.00% | +3.85% |
| 100 | 30 | base-p31760 | base-p36528 | 36270 | 36068 | +0.21% | -4.76% to +1.99% | -0.44% | -0.01% | +0.00% | -2.21% |
| 101 | 21 | base-p1088 | base-p22096 | 35913 | 36488 | +1.49% | +0.53% to +2.59% | +4.31% | +0.27% | -0.00% | -0.22% |
| 104 | 18 | base-p5904 | base-p17280 | 35580 | 36037 | +1.50% | -2.63% to +1.52% | +1.32% | +0.46% | +0.00% | +9.92% |
| 105 | 43 | base-p27360 | base-p37920 | 35612 | 35566 | -0.27% | -0.59% to +3.98% | -2.61% | +0.74% | -0.00% | -2.52% |

## change-layered: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.02% | +0.49% | -0.27% | -4.19% to +2.15% | -0.02% | +0.28% | -0.49% |
| cycles, user | +0.63% | +1.19% | -0.14% | -9.09% to +6.02% | -0.62% | +0.18% | -1.17% |
| cycles, kernel | +0.03% | +0.15% | -0.23% | -1.58% to +0.97% | -0.03% | +0.23% | -0.15% |
| instructions, user | +0.11% | +0.11% | +0.11% | +0.10% to +0.13% | -0.11% | -0.11% | -0.11% |
| L1 instruction-cache misses, user | +0.52% | +1.32% | -0.12% | -6.74% to +8.10% | -0.50% | +0.16% | -1.30% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 41 | base-p1856 | head-p1856 | 35829 | 36515 | +1.62% | +1.15% to +2.56% | +2.32% | +0.78% | +0.11% | -2.08% |
| 3 | 25 | base-p11072 | head-p11072 | 36667 | 35751 | -2.97% | -4.34% to -0.59% | -7.21% | -1.03% | +0.11% | -2.46% |
| 6 | 42 | base-p12560 | head-p12560 | 36199 | 36050 | -0.41% | -6.16% to +3.08% | -0.14% | -0.52% | +0.11% | +1.11% |
| 7 | 51 | base-p2272 | head-p2272 | 36252 | 35823 | -1.08% | -1.90% to +0.28% | -3.27% | -0.59% | +0.11% | +5.21% |
| 10 | 49 | base-p17728 | head-p17728 | 36594 | 36471 | -0.48% | -0.79% to -0.16% | -0.24% | -0.50% | +0.12% | -1.50% |
| 11 | 39 | base-p17376 | head-p17376 | 36212 | 35778 | +0.16% | -4.10% to +3.17% | +1.19% | -0.28% | +0.11% | +0.18% |
| 14 | 13 | base-p26176 | head-p26176 | 35933 | 35874 | -0.18% | -1.48% to +0.33% | +0.73% | -0.91% | +0.11% | +5.56% |
| 15 | 48 | base-p7088 | head-p7088 | 36237 | 36068 | -0.59% | -2.05% to +1.54% | -1.35% | +0.08% | +0.11% | +0.52% |
| 18 | 4 | base-p40624 | head-p40624 | 36012 | 35702 | -0.86% | -2.32% to +0.34% | -2.27% | +0.46% | +0.11% | -1.77% |
| 19 | 37 | base-p32832 | head-p32832 | 35616 | 35972 | +1.05% | -1.21% to +1.65% | +1.50% | +0.87% | +0.11% | +8.10% |
| 22 | 19 | base-p16608 | head-p16608 | 36308 | 36066 | -0.69% | -1.45% to +1.34% | -2.41% | -0.15% | +0.11% | -3.37% |
| 23 | 34 | base-p37648 | head-p37648 | 35879 | 36432 | +0.90% | +0.29% to +1.77% | +0.50% | +0.51% | +0.11% | -1.21% |
| 26 | 20 | base-p31408 | head-p31408 | 35915 | 36341 | +0.49% | -2.18% to +4.38% | +1.13% | +0.21% | +0.11% | -2.39% |
| 27 | 24 | base-p37296 | head-p37296 | 35540 | 35876 | +1.29% | -0.33% to +2.77% | +5.94% | -0.65% | +0.11% | +4.18% |
| 30 | 50 | base-p32528 | head-p32528 | 36174 | 36259 | +0.02% | -0.33% to +0.95% | +0.84% | -0.03% | +0.11% | +3.11% |
| 31 | 26 | base-p21776 | head-p21776 | 35728 | 35893 | +0.46% | +0.45% to +2.45% | +3.70% | -0.07% | +0.11% | +2.23% |
| 34 | 22 | base-p15888 | head-p15888 | 36035 | 36417 | +0.84% | +0.01% to +4.88% | +2.80% | +0.08% | +0.11% | +0.95% |
| 35 | 11 | base-p736 | head-p736 | 36214 | 36630 | +0.96% | -0.98% to +2.39% | +6.02% | -0.94% | +0.11% | +6.91% |
| 38 | 35 | base-p11488 | head-p11488 | 36299 | 36134 | -0.36% | -1.60% to +0.31% | +1.22% | -1.43% | +0.11% | +0.35% |
| 39 | 10 | base-p30992 | head-p30992 | 36292 | 36579 | +0.93% | -0.69% to +2.05% | +3.51% | -0.23% | +0.13% | -2.34% |
| 42 | 6 | base-p21008 | head-p21008 | 36584 | 35902 | -2.14% | -2.61% to -1.19% | -3.58% | -1.25% | +0.11% | -1.50% |
| 43 | 28 | base-p6320 | head-p6320 | 36157 | 35903 | -0.53% | -3.32% to +0.58% | -3.47% | +0.66% | +0.11% | -6.23% |
| 46 | 47 | base-p33248 | head-p33248 | 36137 | 36051 | +0.76% | -2.29% to +1.83% | +0.03% | +0.97% | +0.11% | +3.07% |
| 47 | 36 | base-p22192 | head-p22192 | 35654 | 35853 | +0.57% | -0.43% to +1.57% | +1.60% | +0.03% | +0.11% | +6.00% |
| 50 | 27 | base-p36576 | head-p36576 | 36148 | 35729 | -1.00% | -1.74% to +0.05% | -0.98% | -0.78% | +0.11% | -0.40% |
| 51 | 8 | base-p5552 | head-p5552 | 36307 | 36769 | +1.50% | -0.95% to +1.85% | +2.79% | +0.15% | +0.11% | +3.33% |
| 54 | 23 | base-p26592 | head-p26592 | 36419 | 36190 | -0.27% | -3.71% to +1.18% | -0.63% | -0.11% | +0.11% | -2.97% |
| 55 | 53 | base-p27712 | head-p27712 | 36178 | 36172 | +0.53% | -1.19% to +2.30% | +1.61% | -0.17% | +0.11% | -2.01% |
| 58 | 15 | base-p10720 | head-p10720 | 36077 | 35986 | +0.58% | -3.28% to +2.88% | +1.66% | +0.11% | +0.11% | -0.48% |
| 59 | 29 | base-p16960 | head-p16960 | 35613 | 35698 | +0.60% | -0.79% to +1.63% | +0.72% | +0.41% | +0.11% | +0.77% |
| 62 | 32 | base-p16304 | head-p16304 | 36271 | 35991 | -0.19% | -3.13% to +0.74% | +0.20% | -0.72% | +0.11% | +3.66% |
| 63 | 40 | base-p32176 | head-p32176 | 35542 | 36193 | +1.99% | +1.61% to +3.10% | +5.62% | +0.91% | +0.11% | +0.53% |
| 66 | 46 | base-p22544 | head-p22544 | 35520 | 35540 | -0.08% | -1.98% to +2.01% | +1.41% | -0.68% | +0.10% | -0.57% |
| 67 | 3 | base-p25824 | head-p25824 | 36869 | 36496 | -0.31% | -1.67% to -0.23% | -1.31% | -0.35% | +0.11% | +1.32% |
| 70 | 7 | base-p35808 | head-p35808 | 35915 | 35717 | -0.64% | -1.59% to -0.25% | -1.54% | -0.24% | +0.11% | -3.98% |
| 71 | 45 | base-p11840 | head-p11840 | 36111 | 36182 | +0.28% | -2.38% to +1.31% | -2.08% | +0.32% | +0.12% | +1.41% |
| 74 | 44 | base-p38064 | head-p38064 | 36576 | 36082 | -1.75% | -4.79% to +0.78% | -6.61% | +0.08% | +0.11% | +0.11% |
| 75 | 12 | base-p15536 | head-p15536 | 35424 | 36298 | +2.03% | +0.12% to +3.24% | +5.79% | +0.43% | +0.11% | +2.43% |
| 78 | 17 | base-p36160 | head-p36160 | 36257 | 35668 | -1.62% | -2.83% to -0.66% | -3.59% | -0.40% | +0.11% | +0.32% |
| 79 | 1 | base-p320 | head-p320 | 36002 | 36177 | +0.49% | -1.42% to +2.82% | +0.98% | +0.19% | +0.11% | +2.25% |
| 82 | 52 | base-p12976 | head-p12976 | 36387 | 37104 | +1.38% | -0.41% to +5.35% | +3.48% | +0.39% | +0.12% | +2.60% |
| 83 | 31 | base-p1504 | head-p1504 | 36056 | 36308 | +0.83% | -1.48% to +2.65% | +3.71% | -0.34% | +0.11% | +4.35% |
| 86 | 2 | base-p15120 | head-p15120 | 36094 | 35564 | -1.60% | -3.40% to -0.41% | -6.30% | +0.32% | +0.11% | +2.79% |
| 87 | 14 | base-p36880 | head-p36880 | 36200 | 36328 | +0.02% | -1.66% to +2.33% | -0.83% | +0.40% | +0.11% | +3.35% |
| 90 | 9 | base-p20288 | head-p20288 | 36493 | 36109 | -1.05% | -2.21% to +0.24% | -3.74% | +0.38% | +0.11% | -0.12% |
| 91 | 38 | base-p6672 | head-p6672 | 36561 | 36368 | -0.69% | -2.42% to +1.61% | +0.42% | -0.46% | +0.11% | -6.62% |
| 94 | 33 | base-p26944 | head-p26944 | 36049 | 36071 | -0.10% | -1.56% to +3.68% | -1.83% | +0.65% | +0.11% | +2.75% |
| 95 | 5 | base-p10304 | head-p10304 | 35454 | 36043 | +1.74% | -2.54% to +3.70% | +4.45% | +0.61% | +0.11% | -3.65% |
| 98 | 16 | base-p21424 | head-p21424 | 35792 | 35456 | -0.93% | -3.01% to +0.76% | +0.63% | -1.58% | +0.11% | +0.72% |
| 99 | 30 | base-p31760 | head-p31760 | 36381 | 35098 | -4.19% | -5.20% to -1.57% | -9.09% | -1.09% | +0.11% | -6.74% |
| 102 | 21 | base-p1088 | head-p1088 | 35995 | 36468 | +0.91% | -0.64% to +1.74% | +1.63% | +0.91% | +0.11% | +1.50% |
| 103 | 18 | base-p5904 | head-p5904 | 35494 | 36014 | +2.15% | -0.37% to +4.80% | +5.19% | +0.91% | +0.12% | -0.23% |
| 106 | 43 | base-p27360 | head-p27360 | 35689 | 35896 | +0.47% | -0.68% to +1.41% | +0.24% | +0.04% | +0.11% | +0.38% |

## Code aligned beyond 16 bytes

`base`: 6103 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5698), 0 aligned beyond 16 bytes.

`head`: 6064 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5659), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

