# links-control-spin90: `multiworker` across placements, the gated run

Run sealed-v1-c4d7a725-c48c-4bb8-9704-0eabf00c6a44, plan sha256 4fab4d040c1846dd8ca0448dd4bf5d242381fd1ff66f38c7047d80bcfd7876ba, inputs sha256 b657d3bf6762844a5a58b0bd06ce8b8c4aa2117bd6d3fe33bed8fbb612fe1a63 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5d34fe2454a75fec70c128c0aae851b39c25b1e9, head 64bb5a02216b3a03a213b431cf5379c85c2265da; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 51 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121606. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 32nd smallest of the 51 placement medians and the lower bound the 20th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 e3ed1a87432b6919e2e146637451726c79282d35a35a016c6fb8b04debb24676, and link-orders.txt).

The workload as the plan declares it: GET /api/json, one request at a time on each of 64 kept connections, to one app shared by two per-core workers: the multiworker workload of #3360's plan. A positive control of the placement kit, not a pull request's reading: head is base with 90 dependent multiply-rotate steps on every planned read, sized from the spin165 run's counts (about 3.3 cycles a step on 29,679 cycles a request) to cost about +1% of this GET's cycles (crates/corten/src/h1/head.rs, Written::planned). Ordinary class, link order shuffled. Reads the +2% margin only.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 51 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-multiworker, as recorded | 51 of 51 | -0.09% | +0.23% | -0.28% | |
| aa-multiworker, labels swapped | | +0.10% | +0.28% | -0.22% | A/A: **resolved** |
| change-multiworker | 51 of 51 | +0.67% | +0.91% | +0.35% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.62% to +2.57% (standard deviation 1.13%); the change's: -1.77% to +3.43%.

- The margin, `multiworker`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.094, p 0.394; Spearman's correlation with run order rho 0.016, p 0.912; zero inside -0.28% to +0.23%, the 20th to the 32nd sorted median: yes)
  - placement medians: standard deviation 1.13%; Shapiro-Wilk p 0.485, Anderson-Darling p 0.399; models kept: normal and smoothed
- +2% of total cycles is +8.60% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 36 of 51 (resolution: 35; margin: 36) if the remaining placements are valid. All 51 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 32nd value `< 0.02` | 35 | yes | no |
| A/A labels swapped: resolution | 32nd value `< 0.02` | 34 | yes | no |
| Change: margin | 32nd value `< 0.02` | 36 | yes | yes |

## aa-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.09% | +0.23% | -0.28% | -2.62% to +2.57% | +0.10% | +0.28% | -0.22% |
| cycles, user | -0.03% | +0.97% | -0.75% | -8.92% to +9.34% | +0.08% | +0.78% | -0.93% |
| cycles, kernel | -0.03% | +0.11% | -0.18% | -2.12% to +2.21% | +0.03% | +0.18% | -0.10% |
| instructions, user | -0.09% | +0.01% | -0.21% | -0.67% to +0.49% | +0.09% | +0.21% | -0.01% |
| L1 instruction-cache misses, user | +0.37% | +1.73% | -0.25% | -8.24% to +8.27% | -0.36% | +0.36% | -1.61% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 3 | base-p25824 | base-p38336 | 29708 | 29411 | +0.23% | -1.30% to +1.61% | +2.64% | -0.25% | -0.40% | +3.00% |
| 4 | 47 | base-p33248 | base-p31856 | 29983 | 30045 | -0.02% | -0.06% to +2.35% | +0.97% | +0.56% | -0.20% | +1.75% |
| 5 | 51 | base-p2272 | base-p21632 | 29454 | 30057 | +2.06% | -1.36% to +2.44% | +9.34% | -0.14% | -0.14% | -1.49% |
| 8 | 25 | base-p11072 | base-p16224 | 29547 | 29510 | -0.12% | -0.57% to +0.44% | +1.14% | -0.25% | -0.21% | +1.20% |
| 9 | 23 | base-p26592 | base-p37584 | 29634 | 29464 | -0.74% | -2.60% to +0.62% | -1.02% | -0.66% | -0.32% | -1.28% |
| 12 | 39 | base-p17376 | base-p7248 | 29594 | 29653 | +0.24% | -3.62% to +1.60% | -0.26% | -0.06% | -0.11% | -0.30% |
| 13 | 36 | base-p22192 | base-p832 | 30296 | 29506 | -2.56% | -3.05% to -1.25% | -8.92% | -0.19% | +0.40% | -2.34% |
| 16 | 18 | base-p5904 | base-p17280 | 29875 | 29713 | -0.54% | -2.89% to +3.19% | +0.81% | -0.96% | -0.30% | +1.73% |
| 17 | 26 | base-p21776 | base-p1440 | 29663 | 29430 | -1.40% | -2.94% to +0.96% | -4.03% | -0.59% | +0.13% | +0.65% |
| 20 | 4 | base-p40624 | base-p27648 | 29578 | 29475 | -0.39% | -0.98% to +1.72% | -0.75% | +0.11% | -0.39% | -0.24% |
| 21 | 12 | base-p15536 | base-p11808 | 29511 | 30194 | +2.54% | -2.29% to +2.92% | +5.55% | +0.96% | +0.22% | +6.00% |
| 24 | 35 | base-p11488 | base-p14400 | 29559 | 29573 | -0.09% | -3.05% to +4.24% | +0.01% | -0.12% | -0.27% | -2.91% |
| 25 | 50 | base-p32528 | base-p34240 | 30017 | 29320 | -2.62% | -4.07% to -1.04% | -5.94% | -2.06% | +0.24% | -6.01% |
| 28 | 45 | base-p11840 | base-p12848 | 29361 | 28907 | -1.20% | -3.39% to -0.62% | -6.51% | +0.05% | -0.24% | +0.36% |
| 29 | 42 | base-p12560 | base-p9504 | 29696 | 30013 | +0.85% | -0.24% to +4.22% | +0.98% | +0.82% | -0.60% | +0.37% |
| 32 | 49 | base-p17728 | base-p5696 | 29828 | 29642 | -0.24% | -1.10% to +0.26% | -0.39% | -0.20% | -0.21% | +0.17% |
| 33 | 16 | base-p21424 | base-p1840 | 29627 | 29648 | +0.22% | -2.56% to +2.91% | +4.26% | -0.88% | -0.59% | +2.75% |
| 36 | 30 | base-p31760 | base-p36528 | 29525 | 29807 | +1.12% | +0.53% to +1.32% | +2.62% | +0.32% | +0.02% | -4.08% |
| 37 | 17 | base-p36160 | base-p32064 | 29590 | 29720 | -0.35% | -1.02% to +1.18% | -0.03% | -0.03% | -0.24% | +8.27% |
| 40 | 40 | base-p32176 | base-p35664 | 30186 | 29970 | -0.16% | -2.83% to +0.14% | -1.08% | -0.18% | -0.44% | +2.25% |
| 41 | 29 | base-p16960 | base-p6256 | 30024 | 29748 | -0.02% | -1.68% to +0.13% | -2.06% | -0.11% | +0.12% | -1.07% |
| 44 | 24 | base-p37296 | base-p26896 | 30024 | 29933 | +0.32% | -1.16% to +1.08% | -0.93% | +0.13% | -0.67% | -5.99% |
| 45 | 41 | base-p1856 | base-p23072 | 29501 | 29837 | +1.14% | -4.36% to +2.76% | +0.98% | +0.98% | +0.00% | -4.70% |
| 48 | 8 | base-p5552 | base-p17680 | 29534 | 29894 | +1.22% | +1.08% to +1.80% | +2.03% | +0.88% | +0.40% | +2.22% |
| 49 | 37 | base-p32832 | base-p29200 | 29821 | 29676 | -0.28% | -2.30% to +1.43% | -0.86% | -0.02% | +0.12% | -1.42% |
| 52 | 38 | base-p6672 | base-p16656 | 29635 | 29309 | -1.21% | -2.01% to -0.87% | -3.43% | -0.25% | +0.03% | -5.83% |
| 53 | 21 | base-p1088 | base-p22096 | 29415 | 29613 | +0.98% | -0.92% to +1.59% | +2.96% | +0.39% | +0.03% | +5.43% |
| 56 | 33 | base-p26944 | base-p39424 | 29858 | 29731 | -0.36% | -2.86% to +1.33% | -2.70% | +0.35% | +0.33% | -2.19% |
| 57 | 14 | base-p36880 | base-p27312 | 29525 | 29522 | -0.26% | -3.57% to +1.33% | -0.47% | -0.19% | +0.20% | -0.20% |
| 60 | 27 | base-p36576 | base-p31712 | 29676 | 30071 | +0.06% | -2.03% to +2.19% | +0.47% | -0.31% | -0.33% | -2.43% |
| 61 | 11 | base-p736 | base-p22496 | 29022 | 29716 | +2.57% | +0.74% to +3.44% | +2.97% | +2.21% | +0.49% | +4.06% |
| 64 | 31 | base-p1504 | base-p20528 | 29325 | 29993 | +1.28% | +0.98% to +3.67% | +4.05% | +1.16% | -0.05% | +4.96% |
| 65 | 43 | base-p27360 | base-p37920 | 29805 | 29612 | -1.06% | -2.03% to +0.98% | -2.87% | +0.46% | +0.03% | -8.24% |
| 68 | 34 | base-p37648 | base-p27008 | 30014 | 29532 | -1.57% | -7.26% to +1.37% | -1.90% | -2.12% | -0.32% | +3.29% |
| 69 | 15 | base-p10720 | base-p12528 | 29767 | 29684 | +0.69% | -1.43% to +2.50% | +1.02% | +0.53% | +0.01% | +1.79% |
| 72 | 5 | base-p10304 | base-p12880 | 29634 | 29693 | +0.48% | -3.26% to +2.68% | +2.39% | -0.10% | -0.09% | +0.64% |
| 73 | 28 | base-p6320 | base-p16928 | 29357 | 29998 | +2.16% | -1.16% to +4.63% | +6.78% | +0.82% | +0.30% | +3.41% |
| 76 | 6 | base-p21008 | base-p2192 | 29616 | 29842 | +0.50% | -0.02% to +1.51% | -0.37% | +0.34% | -0.21% | +2.41% |
| 77 | 20 | base-p31408 | base-p32768 | 29854 | 29829 | -1.23% | -2.63% to -0.01% | -1.09% | -1.25% | +0.12% | +4.18% |
| 80 | 10 | base-p30992 | base-p33184 | 29254 | 29814 | +0.67% | -0.83% to +2.78% | +1.10% | +0.64% | +0.08% | -0.07% |
| 81 | 9 | base-p20288 | base-p7008 | 29753 | 29548 | -0.70% | -4.27% to -0.25% | -2.64% | -0.61% | -0.11% | -7.41% |
| 84 | 44 | base-p38064 | base-p25440 | 30041 | 29791 | -0.37% | -1.76% to +0.78% | -1.42% | -0.28% | -0.02% | +1.41% |
| 85 | 13 | base-p26176 | base-p38000 | 30075 | 29692 | -1.51% | -2.34% to +1.15% | -5.71% | -0.03% | -0.31% | -0.97% |
| 88 | 2 | base-p15120 | base-p12160 | 29816 | 29669 | -0.09% | -4.55% to +3.47% | -2.62% | +0.72% | +0.14% | -2.26% |
| 89 | 22 | base-p15888 | base-p11408 | 29478 | 30007 | +1.08% | +0.46% to +2.25% | +4.17% | +0.28% | -0.60% | +1.03% |
| 92 | 7 | base-p35808 | base-p32464 | 29725 | 29831 | +0.04% | -0.11% to +0.81% | +0.90% | +0.13% | -0.04% | +3.56% |
| 93 | 19 | base-p16608 | base-p6592 | 29685 | 29871 | +1.06% | -0.03% to +1.63% | +4.45% | +0.08% | -0.09% | +7.81% |
| 96 | 32 | base-p16304 | base-p12080 | 29765 | 29642 | -0.47% | -1.65% to +1.12% | +0.22% | -0.51% | -0.42% | +5.38% |
| 97 | 48 | base-p7088 | base-p19312 | 29580 | 29439 | -0.48% | -2.39% to +2.04% | -0.71% | -0.41% | -0.40% | +4.72% |
| 100 | 46 | base-p22544 | base-p3376 | 29721 | 29942 | +0.39% | -0.37% to +2.95% | +3.15% | +0.10% | +0.09% | -0.25% |
| 101 | 1 | base-p320 | base-p22848 | 30028 | 29643 | -1.33% | -2.29% to -0.41% | -1.52% | -1.16% | -0.11% | -0.96% |

## change-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.67% | +0.91% | +0.35% | -1.77% to +3.43% | -0.66% | -0.35% | -0.90% |
| cycles, user | +3.48% | +4.45% | +2.87% | -1.34% to +11.94% | -3.36% | -2.79% | -4.26% |
| cycles, kernel | -0.13% | +0.14% | -0.43% | -2.15% to +1.48% | +0.14% | +0.43% | -0.14% |
| instructions, user | +2.06% | +2.20% | +1.97% | +1.26% to +2.95% | -2.02% | -1.94% | -2.14% |
| L1 instruction-cache misses, user | +1.30% | +2.06% | +0.76% | -5.47% to +8.90% | -1.27% | -0.70% | -2.01% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 3 | base-p25824 | head-p25824 | 29405 | 29721 | +0.56% | -0.03% to +3.50% | +2.87% | +0.00% | +1.79% | +1.85% |
| 3 | 47 | base-p33248 | head-p33248 | 29317 | 29741 | +1.53% | +0.00% to +2.33% | +5.24% | +0.43% | +1.79% | +6.19% |
| 6 | 51 | base-p2272 | head-p2272 | 29336 | 30342 | +3.43% | -0.17% to +4.33% | +11.94% | +0.90% | +2.32% | +1.29% |
| 7 | 25 | base-p11072 | head-p11072 | 29491 | 29641 | +0.42% | -0.84% to +1.55% | +3.48% | +0.13% | +2.12% | +0.07% |
| 10 | 23 | base-p26592 | head-p26592 | 29571 | 29793 | +0.80% | +0.22% to +1.84% | +3.74% | +0.36% | +2.46% | +4.15% |
| 11 | 39 | base-p17376 | head-p17376 | 29547 | 30104 | +1.79% | +0.22% to +3.59% | +8.77% | +0.47% | +2.08% | +4.41% |
| 14 | 36 | base-p22192 | head-p22192 | 29775 | 30054 | +1.46% | -3.12% to +3.08% | +7.29% | -0.36% | +1.26% | +3.22% |
| 15 | 18 | base-p5904 | head-p5904 | 29247 | 29961 | +2.41% | +2.14% to +3.21% | +6.45% | +1.29% | +2.70% | -2.91% |
| 18 | 26 | base-p21776 | head-p21776 | 30084 | 29505 | -1.77% | -4.43% to +1.19% | -0.52% | -2.15% | +1.60% | -2.16% |
| 19 | 4 | base-p40624 | head-p40624 | 29857 | 29850 | -0.53% | -1.02% to +1.69% | -1.10% | -0.08% | +2.95% | -0.87% |
| 22 | 12 | base-p15536 | head-p15536 | 30043 | 30002 | -0.28% | -0.87% to +4.09% | +4.43% | -1.30% | +1.91% | +2.84% |
| 23 | 35 | base-p11488 | head-p11488 | 29484 | 29739 | +0.60% | -0.39% to +2.37% | +3.48% | -0.21% | +2.69% | +1.30% |
| 26 | 50 | base-p32528 | head-p32528 | 29980 | 29426 | -1.59% | -3.74% to -0.18% | -0.68% | -1.98% | +1.73% | -5.47% |
| 27 | 45 | base-p11840 | head-p11840 | 29921 | 29781 | -0.80% | -1.46% to +2.55% | +1.61% | -1.06% | +1.26% | -1.48% |
| 30 | 42 | base-p12560 | head-p12560 | 29374 | 30083 | +2.27% | +1.18% to +3.32% | +6.42% | +0.88% | +2.43% | -0.50% |
| 31 | 49 | base-p17728 | head-p17728 | 29416 | 29714 | +1.00% | -1.34% to +7.31% | +4.99% | -0.10% | +1.94% | +3.57% |
| 34 | 16 | base-p21424 | head-p21424 | 29835 | 29840 | -0.17% | -0.33% to +3.54% | +2.98% | -0.49% | +2.28% | +3.94% |
| 35 | 30 | base-p31760 | head-p31760 | 29769 | 29884 | +0.15% | -0.93% to +1.85% | +2.14% | +0.29% | +2.36% | +0.72% |
| 38 | 17 | base-p36160 | head-p36160 | 29322 | 29763 | +1.54% | -1.82% to +3.67% | +4.72% | +0.45% | +2.10% | +5.70% |
| 39 | 40 | base-p32176 | head-p32176 | 29956 | 30051 | +0.60% | -0.31% to +1.27% | +4.49% | -0.58% | +1.88% | +3.97% |
| 42 | 29 | base-p16960 | head-p16960 | 29517 | 29771 | +0.85% | -0.78% to +1.34% | +4.45% | -0.81% | +1.83% | +8.90% |
| 43 | 24 | base-p37296 | head-p37296 | 29776 | 30493 | +3.40% | +0.43% to +4.88% | +8.98% | +1.48% | +1.57% | +1.31% |
| 46 | 41 | base-p1856 | head-p1856 | 29220 | 29817 | +0.93% | +0.64% to +4.15% | +3.76% | +0.21% | +2.32% | -0.67% |
| 47 | 8 | base-p5552 | head-p5552 | 29666 | 29879 | +0.52% | -1.22% to +3.58% | +5.16% | -0.86% | +1.82% | +1.36% |
| 50 | 37 | base-p32832 | head-p32832 | 30003 | 29576 | -1.28% | -2.70% to +1.30% | -1.34% | -1.59% | +2.17% | +2.06% |
| 51 | 38 | base-p6672 | head-p6672 | 30220 | 30283 | -1.10% | -1.92% to +2.92% | -0.58% | -1.14% | +1.89% | +1.12% |
| 54 | 21 | base-p1088 | head-p1088 | 29810 | 29583 | -0.46% | -2.39% to -0.06% | +0.53% | -1.01% | +1.82% | +1.19% |
| 55 | 33 | base-p26944 | head-p26944 | 29702 | 29545 | +0.09% | -2.24% to +5.09% | +3.69% | -0.99% | +1.53% | +6.95% |
| 58 | 14 | base-p36880 | head-p36880 | 29888 | 30053 | +0.67% | +0.12% to +0.82% | +1.88% | +0.38% | +2.42% | -2.95% |
| 59 | 27 | base-p36576 | head-p36576 | 30008 | 30078 | +0.35% | -0.30% to +1.81% | +1.12% | +0.27% | +2.03% | +1.08% |
| 62 | 11 | base-p736 | head-p736 | 29398 | 29658 | +0.91% | -1.62% to +1.42% | +2.77% | -0.13% | +2.00% | -4.89% |
| 63 | 31 | base-p1504 | head-p1504 | 29243 | 29598 | +0.85% | -1.88% to +2.74% | +5.26% | -0.22% | +2.49% | -0.03% |
| 66 | 43 | base-p27360 | head-p27360 | 29838 | 29938 | +1.12% | -1.10% to +1.99% | +1.48% | +0.18% | +2.20% | +0.73% |
| 67 | 34 | base-p37648 | head-p37648 | 29891 | 29573 | -0.59% | -4.25% to +1.92% | +0.50% | -0.92% | +2.04% | +0.76% |
| 70 | 15 | base-p10720 | head-p10720 | 29522 | 29354 | -0.67% | -3.02% to +0.96% | +0.78% | -1.41% | +2.29% | +3.10% |
| 71 | 5 | base-p10304 | head-p10304 | 29674 | 29817 | +0.83% | -0.09% to +1.00% | +4.59% | -0.43% | +1.39% | +1.32% |
| 74 | 28 | base-p6320 | head-p6320 | 29164 | 29708 | +1.99% | -0.82% to +2.81% | +8.81% | +0.01% | +1.35% | +5.13% |
| 75 | 6 | base-p21008 | head-p21008 | 29476 | 29967 | +0.93% | -1.00% to +4.20% | +5.18% | -0.37% | +2.77% | +3.02% |
| 78 | 20 | base-p31408 | head-p31408 | 29534 | 30296 | +2.30% | +1.43% to +4.15% | +8.96% | +1.16% | +2.00% | +4.08% |
| 79 | 10 | base-p30992 | head-p30992 | 29972 | 29731 | -0.59% | -1.22% to +0.16% | +0.68% | -1.05% | +1.94% | -0.49% |
| 82 | 9 | base-p20288 | head-p20288 | 29584 | 29986 | +1.73% | -1.20% to +2.17% | +5.34% | +0.14% | +1.99% | +1.27% |
| 83 | 44 | base-p38064 | head-p38064 | 29835 | 29922 | +0.25% | -0.56% to +1.02% | +2.43% | -0.57% | +2.26% | -0.54% |
| 86 | 13 | base-p26176 | head-p26176 | 29368 | 30015 | +1.87% | +0.71% to +5.02% | +8.63% | +0.28% | +2.06% | -1.84% |
| 87 | 2 | base-p15120 | head-p15120 | 29998 | 29704 | -0.80% | -2.82% to +0.55% | +1.87% | -1.75% | +1.96% | -3.71% |
| 90 | 22 | base-p15888 | head-p15888 | 29712 | 29741 | -0.20% | -0.70% to +1.34% | +1.63% | -0.80% | +1.97% | +1.37% |
| 91 | 7 | base-p35808 | head-p35808 | 29655 | 30238 | +1.62% | +0.44% to +2.46% | +4.23% | +0.64% | +2.51% | +2.52% |
| 94 | 19 | base-p16608 | head-p16608 | 29334 | 30099 | +2.61% | -0.03% to +3.14% | +6.00% | +1.21% | +2.46% | +0.61% |
| 95 | 32 | base-p16304 | head-p16304 | 29836 | 30208 | +0.72% | +0.04% to +4.83% | +3.23% | +0.14% | +2.25% | -0.02% |
| 98 | 48 | base-p7088 | head-p7088 | 29888 | 29910 | +0.07% | -1.70% to +2.11% | +1.57% | -0.25% | +2.77% | +4.51% |
| 99 | 46 | base-p22544 | head-p22544 | 29754 | 30178 | +1.33% | -0.16% to +3.02% | +3.28% | +0.66% | +2.85% | +7.56% |
| 102 | 1 | base-p320 | head-p320 | 29991 | 30175 | -0.01% | -0.79% to +2.06% | +3.38% | -0.86% | +2.15% | +2.15% |

## Code aligned beyond 16 bytes

`base`: 3951 input sections in `.text` (by alignment: 1: 166, 4: 79, 8: 35, 16: 3671), 0 aligned beyond 16 bytes.

`head`: 3951 input sections in `.text` (by alignment: 1: 166, 4: 79, 8: 35, 16: 3671), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

