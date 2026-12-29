# serve-surface-live: `live` across placements, the gated run

Run sealed-v2-6d1c4bdc-2717-4028-8e31-0488fa65b40f, plan sha256 5afddf501f06ee0b8ca8f6c90af5eeb1a3b685e801bec14e4988c2f7ea5b7d8e, inputs sha256 af819deeefba888232602b67b627a8e60447bf4da70c08c83fba38388a76f25d (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 1970c8c130ef58e9d9d9ad06315b0623c42bb47b, head 01d93d2f102a2d9b2df4fc82160fd9280ded6cc0; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122908. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 a364e8a3ed57dd15e06e67db91f7e871b7d27fed67519de1cc65638827ac786f, and link-orders.txt).

The workload as the plan declares it: GET /live, a live stream of one fragment that then ends, on an App under serve_on with one per-core worker. No request here reaches the table of servers or its lock; the future that hears the stream's end is larger and its code is run by no counted case (kinds 3 and 5). Counted beside the kit at +0.85% of instructions. Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-live, as recorded | 53 of 53 | +0.59% | +0.85% | -0.47% | |
| aa-live, labels swapped | | -0.59% | +0.47% | -0.84% | A/A: **resolved** |
| change-live | 53 of 53 | +0.02% | +0.98% | -0.11% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.74% to +3.72% (standard deviation 1.70%); the change's: -2.64% to +4.72%.

- The margin, `live`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.141, p 0.235; Spearman's correlation with run order rho -9.8e-3, p 0.948; zero inside -0.47% to +0.85%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.70%; Shapiro-Wilk p 0.153, Anderson-Darling p 0.051; models kept: normal and smoothed
- +2% of total cycles is +4.95% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 39 of 53 (resolution: 37; margin: 39) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 35 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 37 | yes | no |
| Change: margin | 33rd value `< 0.02` | 39 | yes | yes |

## aa-live: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.59% | +0.85% | -0.47% | -4.74% to +3.72% | -0.59% | +0.47% | -0.84% |
| cycles, user | +0.43% | +1.38% | -1.25% | -9.41% to +7.06% | -0.43% | +1.27% | -1.36% |
| cycles, kernel | -0.06% | +0.31% | -0.43% | -2.02% to +3.07% | +0.06% | +0.43% | -0.31% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.78% | +1.48% | -0.85% | -8.91% to +8.29% | -0.77% | +0.94% | -1.45% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 29 | base-p16960 | base-p6256 | 43763 | 43528 | -1.07% | -3.22% to +1.42% | -2.08% | -1.07% | -0.00% | -2.44% |
| 4 | 52 | base-p12976 | base-p16256 | 43804 | 43940 | +0.91% | -0.51% to +2.76% | +1.55% | -0.19% | +0.00% | -3.21% |
| 5 | 7 | base-p35808 | base-p32464 | 43957 | 43002 | -1.50% | -2.88% to -0.70% | -4.10% | +0.04% | -0.00% | +1.65% |
| 8 | 15 | base-p10720 | base-p12528 | 44050 | 43885 | -0.22% | -2.71% to +2.68% | -2.07% | +1.13% | +0.00% | -4.02% |
| 9 | 25 | base-p11072 | base-p16224 | 44027 | 44079 | +0.81% | -2.67% to +2.26% | +1.27% | +0.48% | +0.00% | +1.78% |
| 12 | 1 | base-p320 | base-p22848 | 43187 | 42700 | -1.27% | -2.83% to +0.27% | -3.03% | -0.07% | -0.00% | -3.52% |
| 13 | 28 | base-p6320 | base-p16928 | 43404 | 43945 | +1.11% | -0.03% to +1.80% | +0.02% | +1.29% | +0.00% | +5.21% |
| 16 | 8 | base-p5552 | base-p17680 | 42785 | 43860 | +2.10% | +1.10% to +5.58% | +4.58% | +0.70% | +0.00% | +3.49% |
| 17 | 44 | base-p38064 | base-p25440 | 43600 | 43792 | +0.98% | -1.80% to +1.29% | +2.33% | +0.06% | +0.00% | -0.23% |
| 20 | 26 | base-p21776 | base-p1440 | 43837 | 43443 | -0.90% | -2.78% to +0.95% | -0.46% | -1.20% | -0.00% | -1.29% |
| 21 | 3 | base-p25824 | base-p38336 | 43018 | 43662 | +1.86% | -1.24% to +6.27% | +2.86% | +1.21% | +0.00% | +1.89% |
| 24 | 24 | base-p37296 | base-p26896 | 43622 | 45236 | +3.72% | -1.38% to +6.66% | +4.66% | +3.07% | +0.00% | +8.29% |
| 25 | 16 | base-p21424 | base-p1840 | 43071 | 43712 | +1.51% | -2.12% to +2.93% | +2.02% | +1.17% | +0.00% | +1.94% |
| 28 | 17 | base-p36160 | base-p32064 | 43725 | 43458 | -0.66% | -2.60% to +2.09% | +0.58% | -0.45% | -0.00% | -1.24% |
| 29 | 4 | base-p40624 | base-p27648 | 43813 | 43662 | -1.37% | -2.77% to +3.30% | -0.24% | -1.04% | -0.00% | +3.03% |
| 32 | 14 | base-p36880 | base-p27312 | 42983 | 43566 | +0.85% | +0.38% to +2.19% | +1.72% | +1.03% | +0.00% | +1.78% |
| 33 | 2 | base-p15120 | base-p12160 | 44308 | 42894 | -3.50% | -5.18% to -1.09% | -6.63% | -1.07% | -0.00% | -6.44% |
| 36 | 40 | base-p32176 | base-p35664 | 43466 | 43626 | +0.75% | -1.83% to +1.03% | -1.29% | +0.78% | -0.00% | -1.57% |
| 37 | 6 | base-p21008 | base-p2192 | 42867 | 43545 | +1.26% | -2.58% to +2.47% | +1.38% | +0.74% | +0.00% | +2.76% |
| 40 | 46 | base-p22544 | base-p3376 | 42866 | 43302 | +1.54% | -1.42% to +2.53% | +1.63% | +1.11% | +0.00% | -0.93% |
| 41 | 42 | base-p12560 | base-p9504 | 44037 | 43929 | -0.47% | -1.67% to +1.32% | +0.43% | -1.06% | +0.00% | +1.36% |
| 44 | 5 | base-p10304 | base-p12880 | 42721 | 43081 | +1.56% | -1.51% to +2.10% | +2.68% | +0.15% | +0.00% | +4.83% |
| 45 | 43 | base-p27360 | base-p37920 | 43003 | 43549 | +0.81% | -1.79% to +1.87% | -1.59% | +1.38% | -0.00% | -2.40% |
| 48 | 39 | base-p17376 | base-p7248 | 44347 | 43556 | -1.84% | -2.80% to +1.40% | -2.67% | -1.27% | -0.00% | +2.45% |
| 49 | 10 | base-p30992 | base-p33184 | 43452 | 43732 | +1.31% | -1.69% to +2.69% | +1.44% | +0.96% | +0.00% | +0.78% |
| 52 | 23 | base-p26592 | base-p37584 | 43559 | 43426 | -0.65% | -1.15% to +0.53% | -1.25% | -0.06% | -0.00% | +0.99% |
| 53 | 48 | base-p7088 | base-p19312 | 43938 | 43227 | -1.35% | -1.75% to -1.08% | -3.35% | -0.12% | -0.00% | -3.81% |
| 56 | 47 | base-p33248 | base-p31856 | 45195 | 43275 | -4.74% | -6.20% to -2.33% | -9.41% | -1.25% | -0.00% | -2.88% |
| 57 | 31 | base-p1504 | base-p20528 | 43646 | 43221 | -0.74% | -2.03% to +0.49% | -2.08% | -0.43% | -0.00% | +0.23% |
| 60 | 37 | base-p32832 | base-p29200 | 43757 | 44044 | +1.09% | -1.93% to +2.00% | +1.44% | +0.41% | +0.00% | -3.88% |
| 61 | 34 | base-p37648 | base-p27008 | 43024 | 43767 | +1.42% | +0.60% to +2.56% | +3.02% | -0.47% | +0.00% | +2.99% |
| 64 | 51 | base-p2272 | base-p21632 | 43908 | 43224 | -2.25% | -3.27% to -0.10% | -4.00% | -1.07% | -0.00% | +1.16% |
| 65 | 9 | base-p20288 | base-p7008 | 43290 | 43120 | +0.81% | -3.10% to +1.79% | +1.98% | -0.21% | +0.00% | +1.96% |
| 68 | 45 | base-p11840 | base-p12848 | 43285 | 43177 | -0.46% | -1.99% to +0.56% | -0.93% | -0.47% | -0.00% | +2.62% |
| 69 | 36 | base-p22192 | base-p832 | 44402 | 43168 | -2.56% | -4.96% to +0.41% | -3.34% | -2.02% | -0.00% | -0.85% |
| 72 | 41 | base-p1856 | base-p23072 | 43818 | 43391 | -1.25% | -3.79% to +0.76% | -1.87% | -1.27% | -0.00% | -4.22% |
| 73 | 50 | base-p32528 | base-p34240 | 43727 | 42882 | -1.51% | -2.67% to -1.14% | -3.14% | -0.70% | -0.00% | +1.11% |
| 76 | 35 | base-p11488 | base-p14400 | 43321 | 43825 | +0.87% | -0.18% to +2.52% | +2.28% | -0.63% | +0.00% | +1.08% |
| 77 | 19 | base-p16608 | base-p6592 | 44003 | 44305 | +1.39% | -2.72% to +2.76% | +4.40% | -0.60% | +0.00% | +1.48% |
| 80 | 32 | base-p16304 | base-p12080 | 44531 | 43316 | -3.28% | -4.04% to -0.44% | -4.61% | -1.63% | -0.00% | -2.09% |
| 81 | 13 | base-p26176 | base-p38000 | 44775 | 43848 | -2.53% | -4.24% to -1.80% | -6.21% | -0.73% | -0.00% | -6.77% |
| 84 | 38 | base-p6672 | base-p16656 | 44612 | 44601 | +0.07% | -2.15% to +2.50% | +1.37% | -0.83% | -0.00% | +0.11% |
| 85 | 18 | base-p5904 | base-p17280 | 43949 | 45332 | +3.23% | -0.51% to +5.44% | +7.06% | +0.62% | +0.00% | +5.86% |
| 88 | 27 | base-p36576 | base-p31712 | 44012 | 43845 | -1.29% | -2.59% to +1.52% | -3.50% | +0.28% | -0.00% | -8.91% |
| 89 | 21 | base-p1088 | base-p22096 | 43793 | 43448 | -0.49% | -3.11% to +1.15% | -1.67% | -0.49% | -0.00% | -1.72% |
| 92 | 20 | base-p31408 | base-p32768 | 44167 | 44065 | -0.24% | -2.70% to +0.17% | -1.36% | +0.31% | -0.00% | -4.68% |
| 93 | 49 | base-p17728 | base-p5696 | 43217 | 44103 | +1.80% | +1.48% to +6.99% | +2.64% | +1.70% | +0.00% | +0.40% |
| 96 | 30 | base-p31760 | base-p36528 | 44077 | 44258 | +1.43% | -1.36% to +2.13% | +2.25% | +0.19% | +0.00% | +6.58% |
| 97 | 33 | base-p26944 | base-p39424 | 43233 | 44098 | +1.84% | -0.10% to +4.84% | +1.45% | +2.43% | -0.00% | +4.47% |
| 100 | 12 | base-p15536 | base-p11808 | 43562 | 43849 | +1.16% | -1.79% to +3.69% | +0.55% | +1.17% | +0.00% | +6.76% |
| 101 | 11 | base-p736 | base-p22496 | 43523 | 43523 | +0.21% | -2.15% to +2.08% | +0.35% | -0.25% | +0.00% | +0.25% |
| 104 | 53 | base-p27712 | base-p40592 | 43563 | 43500 | +0.61% | -0.44% to +1.95% | +1.62% | +0.46% | -0.00% | +2.58% |
| 105 | 22 | base-p15888 | base-p11408 | 43945 | 44601 | +0.59% | -0.51% to +2.60% | +0.64% | +0.83% | +0.00% | -2.95% |

## change-live: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.02% | +0.98% | -0.11% | -2.64% to +4.72% | -0.02% | +0.13% | -0.96% |
| cycles, user | +0.91% | +2.00% | +0.32% | -3.39% to +7.72% | -0.90% | -0.32% | -1.94% |
| cycles, kernel | -0.15% | +0.05% | -0.38% | -2.41% to +3.58% | +0.15% | +0.39% | -0.04% |
| instructions, user | +0.73% | +0.73% | +0.73% | +0.73% to +0.74% | -0.73% | -0.73% | -0.73% |
| L1 instruction-cache misses, user | +1.82% | +3.43% | +0.66% | -8.53% to +13.45% | -1.78% | -0.62% | -3.32% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 29 | base-p16960 | head-p16960 | 43436 | 44017 | +0.98% | -0.33% to +3.15% | +1.49% | +0.82% | +0.73% | -0.55% |
| 3 | 52 | base-p12976 | head-p12976 | 43388 | 44277 | +1.39% | -0.48% to +6.35% | +0.45% | +2.04% | +0.73% | +3.97% |
| 6 | 7 | base-p35808 | head-p35808 | 42826 | 43358 | +1.59% | -0.39% to +4.17% | +2.23% | +1.55% | +0.73% | +5.63% |
| 7 | 15 | base-p10720 | head-p10720 | 44969 | 44070 | -1.46% | -3.44% to -0.53% | -2.48% | -1.00% | +0.73% | +5.88% |
| 10 | 25 | base-p11072 | head-p11072 | 43056 | 44244 | +1.90% | +0.28% to +4.98% | +2.73% | +2.26% | +0.73% | +1.82% |
| 11 | 1 | base-p320 | head-p320 | 43785 | 43801 | +0.05% | -5.76% to +2.06% | +0.58% | -0.38% | +0.73% | +2.89% |
| 14 | 28 | base-p6320 | head-p6320 | 43523 | 43528 | +0.21% | -1.97% to +1.57% | -0.34% | -0.20% | +0.73% | -0.99% |
| 15 | 8 | base-p5552 | head-p5552 | 43443 | 43673 | -0.28% | -1.00% to +2.20% | +0.32% | -0.29% | +0.73% | +4.27% |
| 18 | 44 | base-p38064 | head-p38064 | 44023 | 44264 | +1.27% | -0.52% to +2.18% | +2.33% | -0.08% | +0.73% | +0.35% |
| 19 | 26 | base-p21776 | head-p21776 | 44392 | 44420 | +0.34% | -2.55% to +2.34% | +0.64% | +0.13% | +0.73% | +1.42% |
| 22 | 3 | base-p25824 | head-p25824 | 43389 | 44041 | +1.08% | -1.77% to +4.48% | +2.62% | +0.05% | +0.73% | +1.85% |
| 23 | 24 | base-p37296 | head-p37296 | 44286 | 43641 | -0.71% | -2.94% to +0.45% | -1.34% | -0.94% | +0.73% | +3.43% |
| 26 | 16 | base-p21424 | head-p21424 | 42784 | 44106 | +1.90% | +0.19% to +4.04% | +4.75% | -0.65% | +0.73% | +5.05% |
| 27 | 17 | base-p36160 | head-p36160 | 42538 | 44118 | +2.66% | +1.67% to +6.55% | +3.79% | +2.03% | +0.73% | +5.95% |
| 30 | 4 | base-p40624 | head-p40624 | 43784 | 44440 | +2.49% | -1.68% to +5.82% | +4.57% | +1.09% | +0.73% | +1.75% |
| 31 | 14 | base-p36880 | head-p36880 | 43175 | 44584 | +3.64% | +2.13% to +5.04% | +7.44% | +1.29% | +0.73% | +8.71% |
| 34 | 2 | base-p15120 | head-p15120 | 43947 | 43819 | -1.34% | -4.47% to +1.26% | -2.15% | -0.78% | +0.73% | +0.00% |
| 35 | 40 | base-p32176 | head-p32176 | 43626 | 43419 | -0.36% | -0.73% to -0.01% | -0.81% | -0.03% | +0.73% | -5.26% |
| 38 | 6 | base-p21008 | head-p21008 | 43220 | 43343 | +0.01% | -3.07% to +1.09% | +1.41% | -0.99% | +0.73% | +2.76% |
| 39 | 46 | base-p22544 | head-p22544 | 43378 | 43733 | +1.34% | -0.83% to +3.33% | +2.64% | +0.57% | +0.73% | +8.75% |
| 42 | 42 | base-p12560 | head-p12560 | 44250 | 44856 | +1.00% | -1.03% to +3.24% | +2.43% | +0.01% | +0.73% | +4.03% |
| 43 | 5 | base-p10304 | head-p10304 | 43659 | 43909 | -0.23% | -3.18% to +3.38% | -0.16% | -0.26% | +0.73% | +0.08% |
| 46 | 43 | base-p27360 | head-p27360 | 43745 | 43549 | -0.92% | -2.03% to +4.88% | -1.79% | -0.15% | +0.73% | -0.08% |
| 47 | 39 | base-p17376 | head-p17376 | 42671 | 44475 | +4.23% | +2.91% to +5.07% | +7.72% | +1.44% | +0.73% | +12.85% |
| 50 | 10 | base-p30992 | head-p30992 | 43338 | 43016 | -0.38% | -5.09% to +1.48% | -2.54% | +0.48% | +0.73% | -8.53% |
| 51 | 23 | base-p26592 | head-p26592 | 44484 | 43866 | -1.06% | -2.23% to -0.22% | -1.76% | -0.45% | +0.73% | +5.57% |
| 54 | 48 | base-p7088 | head-p7088 | 44943 | 44354 | -1.61% | -3.02% to +3.89% | -2.57% | -0.91% | +0.73% | -3.25% |
| 55 | 47 | base-p33248 | head-p33248 | 44276 | 43910 | -0.91% | -1.78% to +0.56% | +0.45% | -0.40% | +0.73% | +3.45% |
| 58 | 31 | base-p1504 | head-p1504 | 44080 | 43528 | -1.65% | -3.48% to -0.21% | -3.39% | -1.10% | +0.73% | +0.66% |
| 59 | 37 | base-p32832 | head-p32832 | 43615 | 43375 | +0.02% | -2.19% to +1.88% | +0.91% | -0.24% | +0.73% | +0.34% |
| 62 | 34 | base-p37648 | head-p37648 | 43039 | 44661 | +3.53% | +1.59% to +8.64% | +6.33% | +1.81% | +0.73% | +1.02% |
| 63 | 51 | base-p2272 | head-p2272 | 43850 | 44001 | -0.11% | -1.76% to +2.98% | +1.25% | -0.72% | +0.73% | +6.19% |
| 66 | 9 | base-p20288 | head-p20288 | 43550 | 44396 | +0.19% | -1.96% to +3.08% | +1.54% | -0.70% | +0.73% | +5.69% |
| 67 | 45 | base-p11840 | head-p11840 | 43709 | 42985 | -1.23% | -5.33% to +2.52% | -1.01% | -1.39% | +0.73% | +0.81% |
| 70 | 36 | base-p22192 | head-p22192 | 43655 | 44099 | +1.62% | -0.18% to +3.50% | +2.31% | +1.51% | +0.73% | -0.07% |
| 71 | 41 | base-p1856 | head-p1856 | 43936 | 44926 | +1.39% | -0.99% to +2.60% | +3.29% | +0.38% | +0.73% | +8.94% |
| 74 | 50 | base-p32528 | head-p32528 | 43411 | 45380 | +4.39% | +3.04% to +4.95% | +5.54% | +2.45% | +0.74% | +13.45% |
| 75 | 35 | base-p11488 | head-p11488 | 43419 | 43969 | +1.69% | +0.22% to +2.31% | +3.73% | -0.93% | +0.73% | +5.49% |
| 78 | 19 | base-p16608 | head-p16608 | 43814 | 43937 | -0.05% | -1.01% to +1.81% | +2.00% | -1.11% | +0.73% | -1.29% |
| 79 | 32 | base-p16304 | head-p16304 | 44517 | 43923 | -1.20% | -2.64% to -0.48% | -1.54% | -1.22% | +0.73% | +3.70% |
| 82 | 13 | base-p26176 | head-p26176 | 44178 | 44313 | -1.05% | -1.90% to +1.87% | -3.07% | +0.59% | +0.73% | -1.70% |
| 83 | 38 | base-p6672 | head-p6672 | 45116 | 44398 | -0.35% | -3.20% to -0.07% | -1.58% | -0.24% | +0.73% | +0.46% |
| 86 | 18 | base-p5904 | head-p5904 | 43597 | 44330 | +1.69% | -1.45% to +5.67% | +2.37% | +1.26% | +0.73% | +2.49% |
| 87 | 27 | base-p36576 | head-p36576 | 44068 | 44070 | +0.01% | -2.39% to +1.73% | -2.54% | +1.04% | +0.73% | -4.83% |
| 90 | 21 | base-p1088 | head-p1088 | 43852 | 43689 | -0.37% | -1.67% to +3.19% | +0.37% | -0.57% | +0.73% | -7.52% |
| 91 | 20 | base-p31408 | head-p31408 | 44494 | 43346 | -2.64% | -3.36% to +0.85% | -2.38% | -2.41% | +0.73% | -3.07% |
| 94 | 49 | base-p17728 | head-p17728 | 43998 | 43472 | -1.29% | -3.52% to +1.12% | -1.65% | -1.32% | +0.73% | -1.08% |
| 95 | 30 | base-p31760 | head-p31760 | 43993 | 44147 | +0.54% | +0.30% to +1.23% | +3.64% | -1.48% | +0.73% | +4.24% |
| 98 | 33 | base-p26944 | head-p26944 | 43606 | 43534 | -0.46% | -3.01% to +1.16% | -1.20% | +0.04% | +0.73% | +0.03% |
| 99 | 12 | base-p15536 | head-p15536 | 43574 | 43571 | -0.05% | -1.30% to +4.15% | +0.04% | -0.11% | +0.73% | +1.18% |
| 102 | 11 | base-p736 | head-p736 | 43966 | 44156 | -0.01% | -1.84% to +2.00% | +1.18% | -0.82% | +0.73% | +2.56% |
| 103 | 53 | base-p27712 | head-p27712 | 42772 | 44638 | +4.72% | -0.70% to +6.14% | +5.26% | +3.58% | +0.74% | +5.95% |
| 106 | 22 | base-p15888 | head-p15888 | 43908 | 44517 | +1.39% | +0.85% to +3.35% | +2.01% | +1.39% | +0.73% | -0.13% |

## Code aligned beyond 16 bytes

`base`: 4498 input sections in `.text` (by alignment: 1: 167, 4: 106, 8: 50, 16: 4175), 0 aligned beyond 16 bytes.

`head`: 4436 input sections in `.text` (by alignment: 1: 167, 4: 106, 8: 50, 16: 4113), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

