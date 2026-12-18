# cpu-boxes-addendum: `plangzip` across placements, the gated run

Run sealed-v2-666b4e23-6d7d-4e95-b2a0-478a6ae3e50a, plan sha256 5ef7926ca09028e70906c457dca1064978c37a6d6030792056e03acc0eaa1212, inputs sha256 d9594f73da81558e7e7d7ee1dc15d6c1d936b9552b5aa3f09a46c0ba3cffded3 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base e43df9a240c4ff9c2e4c536ddcd11345d17c2529, head 5aa57c2f28fa528dabde088aa5c8b578f64e2fc3; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121844. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 e6e91f57f2caed8a7e15354d80ec624271f4394ac975b5f0f7d0fbd887fd5242, and link-orders.txt).

The workload as the plan declares it: GET /api/list with Accept-Encoding: gzip, an API's planned JSON read (Json<Vec<u32>> of 0 to 399, 1,491 bytes serialized, through the API stages, no middleware, the default policy) that the plan encodes with gzip because it is at least the 1,024 bytes a planned answer is encoded from, on one worker, as the addendum's probe serves it with 1 after the port. Head hands the matched route to the plan beside the request, reads the answer's length before taking its bytes to encode (the encoder then replaces them), and copies the encoded answer behind its head in the connection; the planned body box holds an enum where it held Bytes, and the thread's spare extension map slot is a Cell<Option<Extensions>> (kind 3). Ordinary class (Choice 72): a short nonwaiting GET, gzip being the only coding offered, so no Brotli generation, and no pipelining.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-plangzip, as recorded | 53 of 53 | -0.45% | -0.04% | -0.76% | |
| aa-plangzip, labels swapped | | +0.46% | +0.77% | +0.04% | A/A: **resolved** |
| change-plangzip | 53 of 53 | -0.66% | -0.47% | -0.81% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.31% to +3.42% (standard deviation 1.24%); the change's: -6.31% to +4.18%.

- The margin, `plangzip`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.026, p 0.740; Spearman's correlation with run order rho 0.175, p 0.207; zero inside -0.76% to -0.04%, the 21st to the 33rd sorted median: no)
  - placement medians: standard deviation 1.24%; Shapiro-Wilk p 0.667, Anderson-Darling p 0.626; models kept: normal and smoothed
- +2% of total cycles is +2.81% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 36 of 53 (resolution: 35; margin: 36) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 34 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 35 | yes | no |
| Change: margin | 33rd value `< 0.02` | 36 | yes | yes |

## aa-plangzip: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.45% | -0.04% | -0.76% | -3.31% to +3.42% | +0.46% | +0.77% | +0.04% |
| cycles, user | -0.59% | -0.20% | -0.86% | -3.93% to +3.84% | +0.60% | +1.02% | +0.20% |
| cycles, kernel | -0.39% | -0.21% | -0.83% | -2.88% to +1.98% | +0.40% | +0.85% | +0.21% |
| instructions, user | -0.00% | +0.03% | -0.00% | -0.10% to +0.10% | +0.00% | +0.00% | -0.03% |
| L1 instruction-cache misses, user | -0.83% | +0.23% | -1.51% | -6.51% to +8.87% | +0.84% | +1.54% | -0.23% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 7 | base-p35808 | base-p32464 | 68359 | 67439 | -1.40% | -3.36% to -0.54% | -1.83% | -0.35% | -0.00% | -0.88% |
| 4 | 47 | base-p33248 | base-p31856 | 67948 | 67641 | -0.55% | -1.06% to +0.09% | -1.52% | +1.71% | +0.03% | +6.24% |
| 5 | 51 | base-p2272 | base-p21632 | 68754 | 67960 | -1.60% | -8.05% to +3.50% | -2.06% | -0.50% | +0.06% | -2.04% |
| 8 | 50 | base-p32528 | base-p34240 | 68701 | 68544 | -0.50% | -1.03% to +2.25% | -0.27% | -1.06% | +0.03% | +0.59% |
| 9 | 3 | base-p25824 | base-p38336 | 68684 | 68163 | -0.76% | -4.06% to +0.72% | -1.23% | +0.41% | -0.03% | -0.72% |
| 12 | 27 | base-p36576 | base-p31712 | 68034 | 68445 | +0.67% | -0.09% to +2.10% | +0.58% | +0.91% | -0.00% | +0.88% |
| 13 | 26 | base-p21776 | base-p1440 | 67816 | 69461 | +2.06% | -2.59% to +6.34% | +2.31% | +1.42% | +0.03% | +2.23% |
| 16 | 49 | base-p17728 | base-p5696 | 68784 | 68035 | -0.75% | -1.30% to +6.82% | -0.74% | -0.24% | -0.06% | -3.55% |
| 17 | 4 | base-p40624 | base-p27648 | 68800 | 68647 | +0.08% | -3.34% to +10.64% | +0.70% | -0.32% | -0.00% | -1.47% |
| 20 | 14 | base-p36880 | base-p27312 | 68665 | 68368 | -0.27% | -3.76% to +1.26% | -0.67% | -0.55% | -0.07% | +0.49% |
| 21 | 45 | base-p11840 | base-p12848 | 69139 | 68346 | -1.36% | -4.29% to +4.01% | -1.21% | -1.55% | +0.03% | -1.37% |
| 24 | 34 | base-p37648 | base-p27008 | 68644 | 68543 | -0.45% | -0.95% to +1.36% | -0.59% | -0.22% | -0.10% | -1.51% |
| 25 | 6 | base-p21008 | base-p2192 | 67897 | 67486 | -0.98% | -1.81% to +0.09% | -0.83% | -1.33% | -0.03% | -0.88% |
| 28 | 46 | base-p22544 | base-p3376 | 71037 | 68526 | -2.65% | -7.80% to +2.41% | -2.91% | -2.00% | -0.00% | -1.56% |
| 29 | 35 | base-p11488 | base-p14400 | 68198 | 67974 | -1.03% | -4.72% to +0.07% | -0.66% | -1.21% | -0.07% | +2.24% |
| 32 | 30 | base-p31760 | base-p36528 | 69129 | 68645 | -1.52% | -8.40% to +3.35% | -1.87% | -0.68% | -0.03% | -3.15% |
| 33 | 22 | base-p15888 | base-p11408 | 68723 | 68176 | -1.44% | -1.74% to +0.55% | -1.48% | -1.00% | -0.00% | +2.03% |
| 36 | 10 | base-p30992 | base-p33184 | 69388 | 69629 | -0.04% | -1.93% to +1.01% | +0.44% | -0.20% | -0.00% | -0.08% |
| 37 | 11 | base-p736 | base-p22496 | 68556 | 68212 | -0.37% | -0.86% to +0.05% | -0.51% | -0.21% | +0.03% | +8.87% |
| 40 | 44 | base-p38064 | base-p25440 | 68976 | 67803 | -1.37% | -5.21% to -1.04% | -1.68% | -0.80% | -0.00% | -1.78% |
| 41 | 2 | base-p15120 | base-p12160 | 68469 | 68493 | +0.20% | -0.30% to +0.49% | +0.07% | +0.25% | +0.10% | -2.17% |
| 44 | 39 | base-p17376 | base-p7248 | 67911 | 67237 | -0.78% | -2.64% to -0.67% | -1.27% | -1.39% | -0.00% | -6.51% |
| 45 | 28 | base-p6320 | base-p16928 | 68010 | 68519 | +0.82% | -0.75% to +1.32% | +0.23% | +1.80% | +0.10% | +1.07% |
| 48 | 38 | base-p6672 | base-p16656 | 67640 | 68443 | +0.74% | -0.25% to +6.14% | +1.08% | -0.08% | -0.06% | -3.73% |
| 49 | 31 | base-p1504 | base-p20528 | 67949 | 68369 | +0.68% | -0.54% to +4.69% | +1.31% | -0.83% | +0.03% | +4.35% |
| 52 | 25 | base-p11072 | base-p16224 | 68589 | 68312 | -0.41% | -0.93% to +0.01% | -0.20% | -1.22% | -0.00% | -0.01% |
| 53 | 16 | base-p21424 | base-p1840 | 67864 | 68606 | +1.16% | -0.61% to +6.50% | +1.55% | +0.54% | +0.03% | +1.20% |
| 56 | 18 | base-p5904 | base-p17280 | 69406 | 68438 | -0.69% | -3.28% to +8.09% | -0.50% | -1.16% | -0.00% | -1.73% |
| 57 | 8 | base-p5552 | base-p17680 | 67410 | 67791 | +0.52% | -6.85% to +2.11% | +0.41% | +0.80% | +0.03% | +0.06% |
| 60 | 13 | base-p26176 | base-p38000 | 67847 | 68819 | +1.16% | -5.72% to +9.87% | +2.17% | -1.27% | -0.00% | +0.23% |
| 61 | 41 | base-p1856 | base-p23072 | 69774 | 69531 | -0.33% | -14.21% to +5.14% | -0.43% | -0.04% | +0.03% | -1.65% |
| 64 | 12 | base-p15536 | base-p11808 | 69375 | 67860 | -0.81% | -3.95% to -0.35% | -1.79% | +0.94% | +0.06% | +1.27% |
| 65 | 33 | base-p26944 | base-p39424 | 69768 | 68151 | -2.16% | -7.75% to -0.34% | -2.88% | -1.11% | -0.07% | +1.04% |
| 68 | 20 | base-p31408 | base-p32768 | 68962 | 67846 | -1.61% | -3.79% to -0.31% | -1.74% | -1.28% | +0.03% | -2.36% |
| 69 | 9 | base-p20288 | base-p7008 | 67703 | 68000 | +0.24% | +0.17% to +0.70% | +0.60% | -0.36% | +0.03% | +0.64% |
| 72 | 24 | base-p37296 | base-p26896 | 67884 | 68630 | +1.13% | -3.04% to +1.37% | +0.77% | +1.17% | -0.03% | -0.83% |
| 73 | 42 | base-p12560 | base-p9504 | 68987 | 67371 | -2.29% | -12.45% to +5.16% | -2.60% | -1.51% | +0.00% | -3.32% |
| 76 | 43 | base-p27360 | base-p37920 | 70926 | 68860 | -3.31% | -8.06% to +8.44% | -3.93% | -1.73% | -0.03% | -3.21% |
| 77 | 23 | base-p26592 | base-p37584 | 68389 | 69206 | +1.45% | -2.45% to +2.97% | +1.76% | -0.47% | +0.10% | -1.34% |
| 80 | 52 | base-p12976 | base-p16256 | 70098 | 68585 | -1.35% | -5.75% to +1.61% | -1.34% | -1.55% | +0.03% | +3.11% |
| 81 | 21 | base-p1088 | base-p22096 | 68776 | 68925 | +0.19% | -12.49% to +1.96% | +0.72% | -1.41% | -0.03% | +2.03% |
| 84 | 37 | base-p32832 | base-p29200 | 69261 | 69090 | -1.52% | -8.38% to +12.39% | -0.96% | -2.88% | +0.04% | -4.07% |
| 85 | 40 | base-p32176 | base-p35664 | 69009 | 70027 | +0.24% | -1.18% to +3.72% | -0.48% | +0.99% | +0.03% | +2.83% |
| 88 | 29 | base-p16960 | base-p6256 | 68276 | 67535 | -0.49% | -5.53% to +1.86% | -1.09% | +1.00% | +0.00% | +0.47% |
| 89 | 48 | base-p7088 | base-p19312 | 67494 | 68569 | +0.95% | -0.10% to +2.72% | +1.92% | +0.23% | -0.03% | +1.35% |
| 92 | 5 | base-p10304 | base-p12880 | 69387 | 68390 | +0.22% | -2.74% to +10.57% | +1.21% | -0.39% | -0.00% | -0.03% |
| 93 | 53 | base-p27712 | base-p40592 | 69946 | 69123 | -0.91% | -6.86% to +2.31% | -0.86% | -1.11% | +0.03% | -1.73% |
| 96 | 36 | base-p22192 | base-p832 | 68904 | 68045 | -1.38% | -8.78% to +0.55% | -1.74% | -0.94% | -0.00% | -1.65% |
| 97 | 32 | base-p16304 | base-p12080 | 68184 | 68434 | -0.11% | -3.10% to +1.28% | -0.70% | +1.27% | -0.07% | -2.86% |
| 100 | 17 | base-p36160 | base-p32064 | 68281 | 70718 | +3.42% | -0.77% to +5.22% | +3.84% | +1.81% | +0.03% | -3.40% |
| 101 | 1 | base-p320 | base-p22848 | 69397 | 68345 | -1.61% | -4.70% to +0.24% | -1.82% | -1.08% | -0.03% | -4.07% |
| 104 | 15 | base-p10720 | base-p12528 | 67497 | 68040 | +0.73% | -1.13% to +1.96% | +0.92% | +0.25% | -0.03% | -3.01% |
| 105 | 19 | base-p16608 | base-p6592 | 67924 | 68738 | +1.17% | -0.88% to +2.59% | +0.84% | +1.98% | +0.00% | +4.98% |

## change-plangzip: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.66% | -0.47% | -0.81% | -6.31% to +4.18% | +0.67% | +0.82% | +0.47% |
| cycles, user | -0.82% | -0.40% | -1.20% | -7.04% to +5.15% | +0.83% | +1.21% | +0.40% |
| cycles, kernel | -0.10% | +0.30% | -0.58% | -4.48% to +4.46% | +0.11% | +0.58% | -0.29% |
| instructions, user | -0.14% | -0.14% | -0.14% | -0.23% to -0.07% | +0.14% | +0.14% | +0.14% |
| L1 instruction-cache misses, user | -2.86% | -2.23% | -3.44% | -10.59% to +1.79% | +2.95% | +3.56% | +2.29% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 7 | base-p35808 | head-p35808 | 69194 | 67351 | -1.94% | -4.42% to -0.61% | -2.83% | -0.10% | -0.14% | -3.72% |
| 3 | 47 | base-p33248 | head-p33248 | 67898 | 67841 | -0.30% | -0.51% to +0.40% | -0.95% | +1.55% | -0.20% | -2.81% |
| 6 | 51 | base-p2272 | head-p2272 | 67616 | 68095 | +0.71% | -0.97% to +1.11% | +0.49% | +1.07% | -0.17% | -4.33% |
| 7 | 50 | base-p32528 | head-p32528 | 68299 | 67704 | -0.43% | -1.33% to +5.68% | -0.43% | +0.30% | -0.14% | -2.17% |
| 10 | 3 | base-p25824 | head-p25824 | 68568 | 67816 | -0.63% | -1.28% to +0.27% | -0.80% | +0.22% | -0.17% | -1.04% |
| 11 | 27 | base-p36576 | head-p36576 | 68548 | 67990 | -0.81% | -3.94% to -0.02% | -1.32% | -0.10% | -0.17% | -4.34% |
| 14 | 26 | base-p21776 | head-p21776 | 67894 | 67595 | -0.74% | -2.69% to +2.12% | -0.43% | -0.39% | -0.20% | -3.10% |
| 15 | 49 | base-p17728 | head-p17728 | 68890 | 67451 | -2.17% | -14.22% to -0.26% | -2.17% | -2.27% | -0.14% | -3.18% |
| 18 | 4 | base-p40624 | head-p40624 | 68868 | 67902 | -1.48% | -4.83% to -0.54% | -1.44% | -0.83% | -0.14% | -0.11% |
| 19 | 14 | base-p36880 | head-p36880 | 67881 | 70481 | +3.94% | +0.87% to +4.99% | +5.15% | +0.49% | -0.14% | -2.83% |
| 22 | 45 | base-p11840 | head-p11840 | 68304 | 67914 | -0.37% | -1.08% to +0.38% | -0.82% | -0.07% | -0.10% | -1.16% |
| 23 | 34 | base-p37648 | head-p37648 | 69083 | 67796 | -1.74% | -3.01% to +4.94% | -1.37% | -1.69% | -0.14% | -8.21% |
| 26 | 6 | base-p21008 | head-p21008 | 67617 | 68559 | +1.39% | -9.78% to +5.58% | +1.78% | +0.45% | -0.17% | -7.15% |
| 27 | 46 | base-p22544 | head-p22544 | 67916 | 67910 | -0.57% | -1.37% to +2.42% | -0.40% | +0.93% | -0.14% | -5.64% |
| 30 | 35 | base-p11488 | head-p11488 | 68859 | 68072 | -1.23% | -2.90% to -0.07% | -1.18% | -0.83% | -0.17% | +0.34% |
| 31 | 30 | base-p31760 | head-p31760 | 68397 | 68157 | -0.65% | -4.42% to +1.28% | -0.85% | +0.69% | -0.17% | -4.53% |
| 34 | 22 | base-p15888 | head-p15888 | 67661 | 70414 | +4.18% | -4.52% to +23.41% | +4.06% | +4.46% | -0.13% | -0.12% |
| 35 | 10 | base-p30992 | head-p30992 | 69003 | 68513 | -0.66% | -2.56% to -0.24% | -0.35% | -1.18% | -0.20% | -2.69% |
| 38 | 11 | base-p736 | head-p736 | 69316 | 69119 | +0.29% | -7.55% to +3.12% | +0.22% | +0.35% | -0.14% | -2.32% |
| 39 | 44 | base-p38064 | head-p38064 | 68549 | 68455 | -0.14% | -4.82% to +2.86% | -0.37% | +0.44% | -0.10% | -0.60% |
| 42 | 2 | base-p15120 | head-p15120 | 68232 | 67722 | -0.80% | -4.23% to +1.27% | -0.10% | -2.51% | -0.07% | -10.59% |
| 43 | 39 | base-p17376 | head-p17376 | 68459 | 68010 | -0.91% | -1.82% to +7.40% | -1.48% | +0.49% | -0.17% | -7.64% |
| 46 | 28 | base-p6320 | head-p6320 | 67802 | 67329 | -0.55% | -1.22% to -0.44% | -1.20% | +1.06% | -0.14% | -2.11% |
| 47 | 38 | base-p6672 | head-p6672 | 67737 | 68818 | +1.63% | +1.11% to +2.41% | +1.81% | +0.85% | -0.13% | -5.20% |
| 50 | 31 | base-p1504 | head-p1504 | 68563 | 67214 | -1.58% | -5.21% to -0.69% | -1.56% | -2.02% | -0.11% | -1.33% |
| 51 | 25 | base-p11072 | head-p11072 | 68749 | 68637 | -0.70% | -5.82% to +0.25% | -1.14% | +0.36% | -0.14% | -6.17% |
| 54 | 16 | base-p21424 | head-p21424 | 70755 | 67253 | -4.87% | -9.34% to +9.08% | -5.12% | -4.00% | -0.14% | -5.68% |
| 55 | 18 | base-p5904 | head-p5904 | 68873 | 68717 | -0.48% | -0.56% to +0.68% | +0.59% | -2.79% | -0.10% | -1.14% |
| 58 | 8 | base-p5552 | head-p5552 | 72587 | 68059 | -6.31% | -7.17% to +3.56% | -7.04% | -4.48% | -0.14% | -1.44% |
| 59 | 13 | base-p26176 | head-p26176 | 67219 | 68858 | +2.53% | +1.86% to +3.32% | +3.21% | +1.46% | -0.10% | +1.79% |
| 62 | 41 | base-p1856 | head-p1856 | 68544 | 67221 | -2.25% | -5.59% to -1.65% | -2.95% | -0.48% | -0.14% | -5.00% |
| 63 | 12 | base-p15536 | head-p15536 | 68586 | 68253 | +0.06% | -2.39% to +6.96% | +0.38% | -0.27% | -0.07% | +0.82% |
| 66 | 33 | base-p26944 | head-p26944 | 68233 | 67356 | -1.44% | -1.58% to -1.20% | -1.91% | +0.03% | -0.08% | -1.15% |
| 67 | 20 | base-p31408 | head-p31408 | 70823 | 67851 | -3.69% | -7.92% to -0.36% | -3.85% | -3.30% | -0.14% | -4.44% |
| 70 | 9 | base-p20288 | head-p20288 | 69401 | 68041 | -2.14% | -8.26% to +13.80% | -1.63% | -2.19% | -0.14% | -6.81% |
| 71 | 24 | base-p37296 | head-p37296 | 68081 | 68194 | +0.42% | -0.63% to +1.42% | +0.66% | -0.44% | -0.17% | -3.51% |
| 74 | 42 | base-p12560 | head-p12560 | 67779 | 67795 | -0.17% | -2.39% to +1.00% | +0.17% | -0.98% | -0.11% | -4.30% |
| 75 | 43 | base-p27360 | head-p27360 | 68182 | 67604 | -0.78% | -1.14% to -0.13% | -0.45% | -1.39% | -0.10% | -3.06% |
| 78 | 23 | base-p26592 | head-p26592 | 69786 | 67575 | -3.04% | -8.02% to -0.99% | -4.48% | -0.64% | -0.14% | -0.89% |
| 79 | 52 | base-p12976 | head-p12976 | 68433 | 68499 | +0.20% | -1.37% to +8.18% | +0.31% | +0.64% | -0.20% | -2.23% |
| 82 | 21 | base-p1088 | head-p1088 | 68395 | 68029 | -0.76% | -3.73% to +10.17% | -1.57% | +2.98% | -0.14% | +1.34% |
| 83 | 37 | base-p32832 | head-p32832 | 68210 | 68310 | -0.34% | -2.18% to +0.77% | -0.37% | +0.07% | -0.13% | -5.20% |
| 86 | 40 | base-p32176 | head-p32176 | 68935 | 67678 | -1.64% | -6.18% to -0.52% | -2.20% | -0.81% | -0.20% | -6.62% |
| 87 | 29 | base-p16960 | head-p16960 | 69427 | 68531 | -0.47% | -2.84% to +0.31% | -0.87% | +0.81% | -0.10% | +1.59% |
| 90 | 48 | base-p7088 | head-p7088 | 67816 | 67993 | +0.30% | -2.52% to +1.87% | +0.78% | -0.68% | -0.17% | -2.97% |
| 91 | 5 | base-p10304 | head-p10304 | 68313 | 70417 | +3.29% | -5.29% to +7.32% | +4.00% | +1.42% | -0.13% | -1.57% |
| 94 | 53 | base-p27712 | head-p27712 | 68667 | 68537 | +0.14% | -2.10% to +10.38% | +0.44% | -0.58% | -0.13% | -1.06% |
| 95 | 36 | base-p22192 | head-p22192 | 69114 | 70665 | +2.24% | -3.96% to +7.16% | +2.08% | +2.66% | -0.17% | -3.44% |
| 98 | 32 | base-p16304 | head-p16304 | 68195 | 67536 | -0.89% | -4.90% to +4.85% | -0.72% | -1.31% | -0.23% | -4.96% |
| 99 | 17 | base-p36160 | head-p36160 | 70353 | 68604 | -2.47% | -5.06% to +0.15% | -3.07% | -1.75% | -0.14% | -2.86% |
| 102 | 1 | base-p320 | head-p320 | 68554 | 68121 | -1.08% | -4.16% to +2.10% | -1.55% | -0.27% | -0.14% | -2.85% |
| 103 | 15 | base-p10720 | head-p10720 | 68011 | 66976 | -1.56% | -4.80% to +1.47% | -2.37% | +0.48% | -0.20% | -3.28% |
| 106 | 19 | base-p16608 | head-p16608 | 68193 | 67545 | -1.18% | -3.03% to -0.76% | -1.49% | -1.09% | -0.11% | -0.39% |

## Code aligned beyond 16 bytes

`base`: 4279 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 43, 16: 3973), 0 aligned beyond 16 bytes.

`head`: 4285 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 43, 16: 3979), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

