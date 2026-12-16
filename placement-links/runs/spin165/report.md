# links-control-spin165: `multiworker` across placements, the gated run

Run sealed-v1-889ce59a-d999-419c-92d0-26a2a6ecc9dc, plan sha256 c99af0d84a2b3286e5095db94488600f49d630a537c06538820571a0bc0a6868, inputs sha256 b657d3bf6762844a5a58b0bd06ce8b8c4aa2117bd6d3fe33bed8fbb612fe1a63 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5d34fe2454a75fec70c128c0aae851b39c25b1e9, head cae8d1b314207a64b5092fb0c606c3645838c90a; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 51 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121601. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 32nd smallest of the 51 placement medians and the lower bound the 20th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 b13191777ee0e0f981f7ee0ba832117eac8cf4f47d409fb92a49f55cc672649a, and link-orders.txt).

The workload as the plan declares it: GET /api/json, one request at a time on each of 64 kept connections, to one app shared by two per-core workers: the multiworker workload of #3360's plan. A positive control of the placement kit, not a pull request's reading: head is base with 165 dependent multiply-rotate steps on every planned read, sized to cost about +3% of this GET's cycles (crates/corten/src/h1/head.rs, Written::planned). Ordinary class, link order shuffled. Reads the +2% margin only.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 51 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-multiworker, as recorded | 51 of 51 | -0.28% | +0.10% | -0.56% | |
| aa-multiworker, labels swapped | | +0.29% | +0.56% | -0.10% | A/A: **resolved** |
| change-multiworker | 51 of 51 | +1.43% | +1.64% | +1.19% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.64% to +2.11% (standard deviation 1.01%); the change's: -1.04% to +5.67%.

- The margin, `multiworker`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.025, p 0.743; Spearman's correlation with run order rho 0.103, p 0.466; zero inside -0.56% to +0.10%, the 20th to the 32nd sorted median: yes)
  - placement medians: standard deviation 1.01%; Shapiro-Wilk p 0.932, Anderson-Darling p 0.887; models kept: normal and smoothed
- +2% of total cycles is +8.59% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 44 of 51 (resolution: 33; margin: 44) if the remaining placements are valid. All 51 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 32nd value `< 0.02` | 33 | yes | no |
| A/A labels swapped: resolution | 32nd value `< 0.02` | 33 | yes | no |
| Change: margin | 32nd value `< 0.02` | 44 | yes | yes |

## aa-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.28% | +0.10% | -0.56% | -2.64% to +2.11% | +0.29% | +0.56% | -0.10% |
| cycles, user | -0.24% | +0.74% | -1.63% | -6.41% to +6.91% | +0.24% | +1.65% | -0.74% |
| cycles, kernel | -0.07% | +0.09% | -0.14% | -1.90% to +1.81% | +0.07% | +0.14% | -0.09% |
| instructions, user | -0.10% | -0.01% | -0.16% | -1.01% to +1.07% | +0.10% | +0.16% | +0.01% |
| L1 instruction-cache misses, user | -0.00% | +2.30% | -1.67% | -7.09% to +9.71% | +0.01% | +1.70% | -2.21% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 26 | base-p21776 | base-p1440 | 29566 | 29686 | +0.10% | -0.40% to +1.63% | +2.60% | -0.11% | -0.13% | +9.71% |
| 4 | 15 | base-p10720 | base-p12528 | 29939 | 29229 | -2.64% | -3.76% to -2.02% | -6.41% | -1.54% | -0.16% | -6.77% |
| 5 | 22 | base-p15888 | base-p11408 | 29780 | 29475 | -1.21% | -3.56% to +1.85% | -3.17% | +0.08% | -0.15% | -4.25% |
| 8 | 12 | base-p15536 | base-p11808 | 29784 | 29644 | -0.80% | -1.31% to +0.51% | +2.06% | -1.49% | -0.11% | -1.19% |
| 9 | 29 | base-p16960 | base-p6256 | 29403 | 29743 | +1.23% | +0.32% to +1.71% | +3.56% | +0.54% | -0.06% | -1.15% |
| 12 | 41 | base-p1856 | base-p23072 | 29820 | 29682 | -0.46% | -1.42% to +0.93% | -1.63% | -0.09% | -0.28% | -5.62% |
| 13 | 6 | base-p21008 | base-p2192 | 29589 | 30084 | +2.11% | -0.26% to +2.87% | +2.99% | +1.81% | +1.07% | +5.94% |
| 16 | 45 | base-p11840 | base-p12848 | 29589 | 29825 | +0.80% | -2.12% to +2.13% | +2.32% | -0.27% | +0.07% | -5.70% |
| 17 | 36 | base-p22192 | base-p832 | 29640 | 29741 | +0.10% | -0.60% to +3.06% | -1.69% | +0.99% | +0.71% | +0.87% |
| 20 | 40 | base-p32176 | base-p35664 | 29521 | 29433 | -0.67% | -0.95% to +0.28% | +2.50% | -1.41% | -0.49% | -3.54% |
| 21 | 48 | base-p7088 | base-p19312 | 29458 | 29680 | +0.87% | -1.16% to +1.73% | +1.78% | +0.13% | -0.17% | +2.76% |
| 24 | 35 | base-p11488 | base-p14400 | 29797 | 29655 | -0.48% | -1.44% to +0.72% | -1.89% | -0.21% | +0.25% | +2.57% |
| 25 | 14 | base-p36880 | base-p27312 | 30042 | 29850 | -0.65% | -1.36% to +1.85% | +0.17% | -0.26% | -0.07% | +4.11% |
| 28 | 7 | base-p35808 | base-p32464 | 29983 | 29801 | -0.21% | -3.35% to +1.16% | +0.57% | -0.77% | -0.39% | +3.42% |
| 29 | 32 | base-p16304 | base-p12080 | 30008 | 29380 | -1.65% | -3.20% to -0.24% | -2.79% | -0.95% | -0.63% | +2.10% |
| 32 | 30 | base-p31760 | base-p36528 | 30189 | 29448 | -1.28% | -3.57% to -0.56% | +0.74% | -1.90% | -0.05% | -1.93% |
| 33 | 20 | base-p31408 | base-p32768 | 29623 | 29647 | +0.01% | -2.69% to +0.83% | -0.33% | -0.07% | -0.33% | +2.30% |
| 36 | 38 | base-p6672 | base-p16656 | 29568 | 29589 | +0.07% | -1.25% to +1.95% | +0.75% | -0.13% | -0.48% | +4.71% |
| 37 | 37 | base-p32832 | base-p29200 | 29770 | 29480 | -0.97% | -4.89% to +1.52% | +1.99% | -1.83% | -1.01% | -0.07% |
| 40 | 21 | base-p1088 | base-p22096 | 29428 | 29781 | +0.95% | -0.09% to +1.70% | +2.77% | +0.09% | +0.47% | -6.63% |
| 41 | 5 | base-p10304 | base-p12880 | 29897 | 29864 | -0.82% | -1.78% to +0.51% | -1.52% | -0.61% | -0.13% | +4.80% |
| 44 | 31 | base-p1504 | base-p20528 | 29872 | 29682 | -0.89% | -1.88% to +0.93% | -3.58% | +0.34% | +0.15% | -0.00% |
| 45 | 47 | base-p33248 | base-p31856 | 29846 | 29884 | +0.32% | -1.67% to +0.62% | -1.29% | +0.17% | +0.11% | -5.09% |
| 48 | 18 | base-p5904 | base-p17280 | 29565 | 29715 | +0.58% | -1.35% to +1.86% | +2.68% | +0.02% | -0.44% | -1.13% |
| 49 | 42 | base-p12560 | base-p9504 | 29892 | 29542 | -1.17% | -3.02% to +0.30% | -4.29% | -0.53% | -0.19% | -5.15% |
| 52 | 9 | base-p20288 | base-p7008 | 29773 | 29973 | +0.70% | -0.78% to +1.11% | +0.91% | +0.60% | -0.04% | +3.21% |
| 53 | 8 | base-p5552 | base-p17680 | 29533 | 29680 | +0.54% | -1.09% to +1.06% | +0.52% | +0.35% | -0.25% | -1.28% |
| 56 | 51 | base-p2272 | base-p21632 | 29461 | 29616 | +0.80% | +0.39% to +1.31% | +2.15% | +0.56% | +0.16% | +1.94% |
| 57 | 23 | base-p26592 | base-p37584 | 29768 | 29620 | -0.82% | -1.47% to +2.90% | +0.20% | -0.93% | -0.54% | +3.08% |
| 60 | 39 | base-p17376 | base-p7248 | 29479 | 29499 | -0.56% | -0.73% to +1.36% | -1.61% | -0.08% | +0.30% | +2.45% |
| 61 | 17 | base-p36160 | base-p32064 | 29890 | 29634 | -0.86% | -2.91% to -0.22% | -2.52% | -0.48% | +0.01% | -6.96% |
| 64 | 50 | base-p32528 | base-p34240 | 30064 | 29607 | -1.46% | -2.24% to +0.48% | -3.46% | -0.44% | +0.75% | +0.63% |
| 65 | 2 | base-p15120 | base-p12160 | 29747 | 29847 | +0.18% | -2.02% to +4.15% | -0.24% | +0.32% | +0.03% | -1.67% |
| 68 | 33 | base-p26944 | base-p39424 | 29943 | 29337 | -1.69% | -4.11% to +0.06% | -2.17% | -1.45% | +0.10% | +2.90% |
| 69 | 11 | base-p736 | base-p22496 | 29464 | 29965 | +1.92% | +1.24% to +2.22% | +5.96% | +0.58% | +0.16% | +7.38% |
| 72 | 25 | base-p11072 | base-p16224 | 29648 | 29463 | -0.56% | -1.33% to +1.10% | -2.27% | -0.04% | -0.33% | -5.08% |
| 73 | 49 | base-p17728 | base-p5696 | 29529 | 29742 | +0.18% | -0.22% to +2.43% | +1.21% | +0.16% | -0.15% | +6.73% |
| 76 | 28 | base-p6320 | base-p16928 | 29623 | 29485 | -0.59% | -3.43% to +0.89% | -3.18% | +0.21% | -0.68% | +2.40% |
| 77 | 4 | base-p40624 | base-p27648 | 29700 | 29190 | -1.77% | -2.52% to +0.90% | -3.27% | -1.25% | -0.93% | -6.22% |
| 80 | 44 | base-p38064 | base-p25440 | 29823 | 29713 | -0.05% | -3.17% to +1.57% | -2.07% | +0.57% | -0.10% | -2.05% |
| 81 | 46 | base-p22544 | base-p3376 | 29678 | 29760 | +0.37% | -3.36% to +2.17% | +0.38% | +0.38% | +0.23% | -7.09% |
| 84 | 19 | base-p16608 | base-p6592 | 29913 | 29721 | -0.46% | -2.15% to +0.71% | -3.31% | +0.63% | +0.31% | +0.26% |
| 85 | 13 | base-p26176 | base-p38000 | 29625 | 29732 | +0.39% | +0.16% to +0.43% | +2.21% | -0.14% | -0.01% | +2.93% |
| 88 | 27 | base-p36576 | base-p31712 | 30112 | 29769 | -1.37% | -1.59% to -0.94% | -4.51% | -0.14% | -0.04% | -5.95% |
| 89 | 43 | base-p27360 | base-p37920 | 29862 | 29603 | -0.84% | -1.87% to +0.64% | -3.23% | -0.13% | +0.52% | -4.01% |
| 92 | 16 | base-p21424 | base-p1840 | 29750 | 29556 | -0.30% | -3.81% to +0.14% | -3.00% | -0.15% | -0.35% | -2.26% |
| 93 | 1 | base-p320 | base-p22848 | 30033 | 29756 | +0.02% | -2.62% to +0.70% | -1.72% | +0.42% | +0.51% | -4.24% |
| 96 | 10 | base-p30992 | base-p33184 | 29240 | 29684 | +1.77% | -1.70% to +2.43% | +6.18% | +0.37% | -0.22% | +4.09% |
| 97 | 34 | base-p37648 | base-p27008 | 29274 | 29625 | +1.47% | +0.31% to +2.26% | +6.91% | -0.06% | -0.41% | +5.08% |
| 100 | 3 | base-p25824 | base-p38336 | 29834 | 29616 | -0.28% | -2.40% to +0.58% | -1.16% | -0.01% | +0.80% | -4.80% |
| 101 | 24 | base-p37296 | base-p26896 | 29632 | 29928 | +1.00% | -3.12% to +3.58% | +1.46% | +0.87% | -0.39% | +3.30% |

## change-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +1.43% | +1.64% | +1.19% | -1.04% to +5.67% | -1.41% | -1.17% | -1.62% |
| cycles, user | +7.63% | +8.50% | +7.35% | -1.80% to +14.90% | -7.08% | -6.75% | -7.81% |
| cycles, kernel | -0.61% | -0.14% | -0.80% | -2.02% to +2.57% | +0.63% | +0.81% | +0.15% |
| instructions, user | +4.57% | +4.72% | +4.51% | +3.71% to +5.46% | -4.37% | -4.32% | -4.50% |
| L1 instruction-cache misses, user | -0.17% | +0.42% | -1.48% | -8.92% to +8.53% | +0.17% | +1.53% | -0.41% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 26 | base-p21776 | head-p21776 | 29876 | 30170 | +1.06% | -1.03% to +3.16% | +6.97% | -0.09% | +4.72% | +0.31% |
| 3 | 15 | base-p10720 | head-p10720 | 30020 | 29873 | +0.07% | -3.25% to +2.62% | +4.37% | -1.25% | +4.68% | -8.05% |
| 6 | 22 | base-p15888 | head-p15888 | 30127 | 30285 | +0.81% | -0.30% to +2.43% | +6.48% | -0.61% | +5.39% | +1.81% |
| 7 | 12 | base-p15536 | head-p15536 | 29204 | 29829 | +1.85% | +0.96% to +2.30% | +9.77% | -0.35% | +4.24% | +0.97% |
| 10 | 29 | base-p16960 | head-p16960 | 29733 | 29576 | -0.28% | -2.45% to +0.57% | +1.13% | -0.71% | +4.60% | -8.92% |
| 11 | 41 | base-p1856 | head-p1856 | 29584 | 30056 | +1.64% | +0.45% to +4.41% | +7.35% | -0.11% | +4.73% | -5.11% |
| 14 | 6 | base-p21008 | head-p21008 | 29963 | 30377 | +1.40% | +0.16% to +2.66% | +8.50% | -0.65% | +4.55% | -1.27% |
| 15 | 45 | base-p11840 | head-p11840 | 29831 | 30334 | +1.93% | -0.20% to +4.28% | +7.38% | +0.80% | +4.88% | -2.30% |
| 18 | 36 | base-p22192 | head-p22192 | 29722 | 30242 | +1.83% | -0.80% to +2.86% | +10.14% | -0.80% | +4.57% | -4.51% |
| 19 | 40 | base-p32176 | head-p32176 | 29888 | 30236 | +1.21% | -2.76% to +4.15% | +7.04% | -0.77% | +4.47% | -7.72% |
| 22 | 48 | base-p7088 | head-p7088 | 29747 | 29764 | +0.31% | -0.61% to +0.50% | +5.58% | -2.02% | +4.58% | +0.69% |
| 23 | 35 | base-p11488 | head-p11488 | 29439 | 30395 | +2.58% | +1.75% to +4.45% | +10.43% | +0.58% | +5.18% | -0.83% |
| 26 | 14 | base-p36880 | head-p36880 | 29737 | 30032 | +1.17% | -0.25% to +2.48% | +7.54% | -0.78% | +4.45% | +3.23% |
| 27 | 7 | base-p35808 | head-p35808 | 29668 | 30665 | +3.58% | -2.04% to +6.59% | +9.25% | +1.81% | +4.82% | +0.42% |
| 30 | 32 | base-p16304 | head-p16304 | 29399 | 30147 | +2.56% | -0.47% to +5.08% | +9.62% | +0.20% | +4.11% | +1.67% |
| 31 | 30 | base-p31760 | head-p31760 | 29805 | 30050 | +0.75% | -1.42% to +5.30% | +8.29% | -1.47% | +4.56% | -2.31% |
| 34 | 20 | base-p31408 | head-p31408 | 29622 | 30789 | +3.53% | +1.13% to +6.50% | +13.59% | +0.45% | +5.46% | +4.96% |
| 35 | 38 | base-p6672 | head-p6672 | 29589 | 31121 | +5.67% | +0.88% to +6.29% | +13.38% | +2.57% | +4.81% | -0.17% |
| 38 | 37 | base-p32832 | head-p32832 | 29630 | 29640 | -0.24% | -0.80% to +1.22% | +2.16% | -0.93% | +4.90% | -0.61% |
| 39 | 21 | base-p1088 | head-p1088 | 29248 | 30123 | +2.79% | +0.45% to +4.61% | +10.97% | +0.38% | +5.31% | +0.56% |
| 42 | 5 | base-p10304 | head-p10304 | 30152 | 30425 | +1.53% | -0.80% to +3.54% | +6.88% | -0.14% | +4.90% | -4.69% |
| 43 | 31 | base-p1504 | head-p1504 | 29923 | 30287 | +1.16% | -0.38% to +3.63% | +7.89% | -0.92% | +4.76% | +4.85% |
| 46 | 47 | base-p33248 | head-p33248 | 30159 | 30022 | +0.10% | -1.60% to +1.54% | +5.60% | -1.60% | +3.76% | -7.11% |
| 47 | 18 | base-p5904 | head-p5904 | 28981 | 29704 | +2.72% | +1.32% to +2.88% | +9.24% | +0.20% | +4.72% | -5.52% |
| 50 | 42 | base-p12560 | head-p12560 | 30317 | 30236 | -0.26% | -1.13% to +2.32% | +4.65% | -1.21% | +4.74% | -1.48% |
| 51 | 9 | base-p20288 | head-p20288 | 29376 | 30437 | +3.65% | +0.69% to +4.93% | +13.18% | +0.80% | +4.36% | +0.57% |
| 54 | 8 | base-p5552 | head-p5552 | 29456 | 30096 | +1.42% | -0.45% to +6.08% | +7.61% | +0.17% | +4.37% | -2.60% |
| 55 | 51 | base-p2272 | head-p2272 | 29722 | 30092 | +1.54% | -1.13% to +2.54% | +8.64% | -0.88% | +5.06% | +4.32% |
| 58 | 23 | base-p26592 | head-p26592 | 29704 | 30299 | +2.34% | +1.20% to +3.95% | +8.04% | +0.05% | +4.49% | +1.46% |
| 59 | 39 | base-p17376 | head-p17376 | 29380 | 30020 | +2.07% | +0.49% to +2.72% | +9.36% | -0.31% | +4.53% | +0.41% |
| 62 | 17 | base-p36160 | head-p36160 | 29862 | 30405 | +2.02% | +0.34% to +3.66% | +8.47% | +0.37% | +5.11% | -5.44% |
| 63 | 50 | base-p32528 | head-p32528 | 29620 | 30038 | +1.04% | -0.40% to +1.75% | +7.48% | -1.43% | +3.71% | -3.29% |
| 66 | 2 | base-p15120 | head-p15120 | 29544 | 30066 | +1.99% | +0.11% to +2.22% | +9.69% | -0.63% | +4.06% | +0.47% |
| 67 | 33 | base-p26944 | head-p26944 | 30084 | 29970 | -0.69% | -1.38% to +2.90% | +3.85% | -1.76% | +4.19% | +3.39% |
| 70 | 11 | base-p736 | head-p736 | 29580 | 29866 | +1.19% | +0.13% to +3.84% | +8.99% | -1.17% | +4.94% | +0.25% |
| 71 | 25 | base-p11072 | head-p11072 | 29638 | 30053 | +1.54% | +0.30% to +2.55% | +11.91% | -1.27% | +4.16% | -1.72% |
| 74 | 49 | base-p17728 | head-p17728 | 29609 | 29997 | +1.11% | -0.39% to +3.79% | +8.31% | -0.43% | +4.51% | +8.53% |
| 75 | 28 | base-p6320 | head-p6320 | 29664 | 30033 | +1.12% | -0.12% to +3.89% | +5.19% | +0.15% | +4.66% | +0.85% |
| 78 | 4 | base-p40624 | head-p40624 | 29587 | 30213 | +1.43% | +0.81% to +3.93% | +6.85% | +0.15% | +4.56% | +1.25% |
| 79 | 44 | base-p38064 | head-p38064 | 29383 | 29941 | +0.87% | -0.11% to +3.82% | +9.69% | -1.37% | +4.51% | +0.39% |
| 82 | 46 | base-p22544 | head-p22544 | 29622 | 30209 | +1.96% | +0.45% to +3.74% | +11.20% | -0.80% | +3.83% | +3.13% |
| 83 | 19 | base-p16608 | head-p16608 | 29932 | 29965 | -0.17% | -0.88% to +0.75% | +2.81% | -1.07% | +4.51% | -3.60% |
| 86 | 13 | base-p26176 | head-p26176 | 29570 | 29940 | +2.49% | -0.72% to +3.64% | +6.64% | +0.45% | +5.16% | -1.60% |
| 87 | 27 | base-p36576 | head-p36576 | 29958 | 30441 | +1.53% | -1.23% to +3.84% | +7.42% | -0.14% | +4.52% | +0.98% |
| 90 | 43 | base-p27360 | head-p27360 | 29645 | 30041 | +1.34% | +0.08% to +2.20% | +6.87% | -0.52% | +4.89% | -1.68% |
| 91 | 16 | base-p21424 | head-p21424 | 29943 | 30181 | +0.72% | +0.35% to +1.76% | +7.63% | -1.39% | +3.95% | -5.71% |
| 94 | 1 | base-p320 | head-p320 | 30219 | 29614 | -1.04% | -3.15% to +0.83% | -1.80% | -1.11% | +4.45% | -4.42% |
| 95 | 10 | base-p30992 | head-p30992 | 29572 | 30299 | +2.74% | -2.11% to +4.59% | +14.90% | -0.82% | +4.16% | -1.01% |
| 98 | 34 | base-p37648 | head-p37648 | 29626 | 30039 | +1.20% | +0.12% to +1.96% | +5.92% | -0.54% | +4.63% | +1.44% |
| 99 | 3 | base-p25824 | head-p25824 | 30338 | 30895 | +1.80% | -0.55% to +4.81% | +6.21% | +0.62% | +4.99% | +0.02% |
| 102 | 24 | base-p37296 | head-p37296 | 29483 | 29859 | +1.54% | -0.94% to +1.88% | +9.60% | -1.11% | +4.09% | -1.07% |

## Code aligned beyond 16 bytes

`base`: 3951 input sections in `.text` (by alignment: 1: 166, 4: 79, 8: 35, 16: 3671), 0 aligned beyond 16 bytes.

`head`: 3951 input sections in `.text` (by alignment: 1: 166, 4: 79, 8: 35, 16: 3671), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

