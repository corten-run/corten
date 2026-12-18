# json-size-per-thread-2: `rowsmix` across placements, the gated run

Run sealed-v2-851e3fd5-d589-468a-9091-f5b216df372c, plan sha256 3dbe8cd48067067f9caf6f6ee46a4be11d54c1ddcb4f6fde4b59743b2ca40eed, inputs sha256 f52b4451c11eb25032ef56f598c6a86d526ac0f5d78fd4007dd972044e5303b4 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 27d9fe5a400c08e4c307b83f569ae6062095c182, head 06c473435b0e12ed6289a3312b7d4f66af574ff4; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121714. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 3bd0148d0ee7c74e3a7dbdc674a9c6fc7143b039634fda4c21caf0185ef710fa, and link-orders.txt).

The workload as the plan declares it: GET /api/rows-mix, the derived ToJson rows of /api/rows by a fixed sequence of each worker's answers, the same in every binary: 50 rows for its first eight, then 10 to 100 rows, stepping by 37 rows an answer, on two per-core workers of one App::per_core(): the size rule on mixed sizes. Replaces rowsmixed, whose answers differed between two requests to one binary and so failed verification.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

**aa-rowsmix has no bound** (52 of 53 placements read; none is rerun, replaced or dropped): p047: placement.txt has no started and ended lines: its pairs were not all in.

**change-rowsmix has no bound** (51 of 53 placements read; none is rerun, replaced or dropped): p005: placement.txt has no started and ended lines: its pairs were not all in; p016: placement.txt has no started and ended lines: its pairs were not all in.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-rowsmix, as recorded | 52 of 53 | +0.09% | none | - | |
| aa-rowsmix, labels swapped | | -0.09% | none | - | A/A: **no bound** |
| change-rowsmix | 51 of 53 | -1.19% | none | - | **no bound: does not pass** |

The A/A's lowest and highest placement median as recorded: -2.85% to +2.58% (standard deviation 1.30%); the change's: -4.16% to +3.06%.

- The margin, `rowsmix`: **no bound** (no bound: does not pass).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: no; lag-1 autocorrelation r1 0.143, p 0.234; Spearman's correlation with run order rho 0.050, p 0.722; zero inside -0.36% to +0.77%, the 20th to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.30%; Shapiro-Wilk p 0.118, Anderson-Darling p 0.121; models kept: normal and smoothed
- User-cycle equivalent: unavailable without a complete change comparison.
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-rowsmix: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.09% | - | - | -2.85% to +2.58% | -0.09% | - | - |
| cycles, user | +0.03% | - | - | -4.48% to +4.57% | -0.03% | - | - |
| cycles, kernel | +0.08% | - | - | -3.01% to +2.71% | -0.08% | - | - |
| instructions, user | -0.00% | - | - | -0.07% to +0.08% | +0.00% | - | - |
| L1 instruction-cache misses, user | +0.43% | - | - | -4.16% to +5.65% | -0.42% | - | - |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 49 | base-p17728 | base-p5696 | 34666 | 34746 | +0.23% | -2.09% to +2.33% | -0.34% | +0.68% | +0.01% | +1.34% |
| 4 | 7 | base-p35808 | base-p32464 | 34376 | 34918 | +1.58% | -0.57% to +10.50% | +0.23% | +2.71% | +0.00% | -1.58% |
| 5 | 43 | base-p27360 | base-p37920 | 35579 | 35402 | -0.54% | -9.12% to -0.28% | -0.68% | -0.65% | +0.03% | -0.20% |
| 8 | 22 | base-p15888 | base-p11408 | 35213 | 35487 | +0.78% | -0.49% to +1.09% | +1.61% | +0.01% | -0.00% | -1.71% |
| 9 | 26 | base-p21776 | base-p1440 | 35725 | 34963 | -2.13% | -26.35% to +1.54% | -3.09% | -1.38% | +0.08% | -0.28% |
| 12 | 39 | base-p17376 | base-p7248 | 35499 | 34519 | -2.76% | -3.62% to -0.29% | -3.50% | -2.19% | -0.00% | +0.81% |
| 13 | 51 | base-p2272 | base-p21632 | 34793 | 34238 | -2.50% | -3.89% to -0.11% | -1.78% | -1.77% | +0.01% | -2.15% |
| 16 | 34 | base-p37648 | base-p27008 | 34970 | 34650 | -1.14% | -1.89% to +0.18% | -3.25% | +0.95% | -0.01% | +0.86% |
| 17 | 38 | base-p6672 | base-p16656 | 34614 | 35075 | +0.95% | +0.58% to +1.63% | +1.08% | +0.99% | -0.02% | +4.04% |
| 20 | 14 | base-p36880 | base-p27312 | 34976 | 34743 | -0.66% | -0.73% to +0.15% | -1.64% | +0.39% | -0.02% | +3.17% |
| 21 | 30 | base-p31760 | base-p36528 | 34998 | 35602 | +1.08% | +0.19% to +8.84% | +2.04% | +0.46% | +0.02% | +0.00% |
| 24 | 40 | base-p32176 | base-p35664 | 35152 | 34695 | -1.06% | -2.46% to +0.04% | -2.41% | -0.33% | -0.01% | -0.64% |
| 25 | 27 | base-p36576 | base-p31712 | 35070 | 34984 | +1.40% | -2.85% to +2.05% | +1.38% | +1.28% | -0.00% | -3.46% |
| 28 | 8 | base-p5552 | base-p17680 | 34906 | 35340 | -0.35% | -1.79% to +3.06% | -0.66% | -0.10% | -0.03% | -0.91% |
| 29 | 45 | base-p11840 | base-p12848 | 35039 | 35168 | +0.66% | -2.55% to +2.65% | +1.18% | -0.12% | +0.02% | -2.04% |
| 32 | 9 | base-p20288 | base-p7008 | 34645 | 35224 | +1.72% | -2.11% to +4.64% | +3.20% | +0.58% | +0.01% | +4.00% |
| 33 | 37 | base-p32832 | base-p29200 | 34610 | 35083 | +2.58% | -6.27% to +5.70% | +3.71% | +1.71% | -0.02% | -3.74% |
| 36 | 4 | base-p40624 | base-p27648 | 34912 | 34879 | +0.70% | -0.61% to +1.87% | +1.66% | -0.11% | -0.03% | +4.10% |
| 37 | 3 | base-p25824 | base-p38336 | 35136 | 34860 | -0.58% | -2.87% to +0.13% | -1.14% | -0.32% | +0.01% | +0.41% |
| 40 | 23 | base-p26592 | base-p37584 | 34380 | 34888 | +1.48% | +0.52% to +2.95% | +3.26% | +0.13% | -0.01% | +1.72% |
| 41 | 32 | base-p16304 | base-p12080 | 34850 | 34725 | -0.62% | -1.43% to +0.01% | -0.93% | -0.39% | +0.01% | -3.74% |
| 44 | 50 | base-p32528 | base-p34240 | 34188 | 34485 | +1.08% | -1.39% to +2.71% | -1.01% | +1.29% | -0.00% | +4.22% |
| 45 | 6 | base-p21008 | base-p2192 | 35042 | 35113 | +0.55% | -2.10% to +2.63% | -0.39% | +1.29% | +0.01% | +1.16% |
| 48 | 53 | base-p27712 | base-p40592 | 35560 | 34604 | -2.67% | -8.12% to +0.53% | -4.48% | -1.23% | -0.05% | -0.30% |
| 49 | 5 | base-p10304 | base-p12880 | 34807 | 34756 | -0.36% | -2.56% to +1.67% | +0.66% | -1.14% | +0.01% | +0.50% |
| 52 | 24 | base-p37296 | base-p26896 | 34464 | 34923 | +0.84% | -0.21% to +2.50% | +0.00% | +1.74% | -0.07% | +0.99% |
| 53 | 48 | base-p7088 | base-p19312 | 34096 | 34418 | +0.99% | -1.76% to +1.66% | +0.80% | +1.14% | -0.04% | +0.44% |
| 56 | 35 | base-p11488 | base-p14400 | 34894 | 34571 | -0.59% | -1.71% to +1.54% | -0.41% | -0.73% | +0.00% | +0.25% |
| 57 | 25 | base-p11072 | base-p16224 | 34958 | 35312 | +0.43% | +0.03% to +2.63% | +2.47% | -1.04% | -0.01% | +1.06% |
| 60 | 16 | base-p21424 | base-p1840 | 34880 | 34710 | -0.13% | -2.48% to +0.24% | +0.46% | -0.58% | -0.01% | +3.38% |
| 61 | 52 | base-p12976 | base-p16256 | 34724 | 34920 | +0.77% | -0.06% to +6.85% | +1.17% | +0.61% | -0.01% | +1.02% |
| 64 | 28 | base-p6320 | base-p16928 | 34838 | 34552 | -0.84% | -1.71% to +1.78% | -2.11% | +0.15% | -0.01% | +4.06% |
| 65 | 10 | base-p30992 | base-p33184 | 35082 | 34548 | -1.65% | -3.04% to +1.48% | -1.49% | -1.53% | -0.03% | -2.87% |
| 68 | 18 | base-p5904 | base-p17280 | 35459 | 35986 | +1.05% | -3.07% to +11.09% | +2.21% | +0.16% | +0.08% | -4.16% |
| 69 | 19 | base-p16608 | base-p6592 | 35169 | 35182 | +0.96% | -0.60% to +5.75% | +2.21% | +0.51% | -0.01% | +3.25% |
| 72 | 17 | base-p36160 | base-p32064 | 35225 | 35260 | +0.92% | -0.78% to +5.70% | +0.10% | +1.55% | -0.00% | -2.44% |
| 73 | 15 | base-p10720 | base-p12528 | 34386 | 35328 | +1.93% | -10.88% to +4.34% | +4.57% | -0.14% | -0.02% | +1.94% |
| 76 | 2 | base-p15120 | base-p12160 | 35029 | 34625 | -0.47% | -8.32% to +0.10% | -1.41% | +0.25% | -0.01% | +0.41% |
| 77 | 44 | base-p38064 | base-p25440 | 35342 | 35043 | -1.41% | -8.25% to +0.05% | -0.90% | -1.80% | -0.00% | +3.64% |
| 80 | 12 | base-p15536 | base-p11808 | 34953 | 35094 | -0.18% | -1.44% to +2.50% | +0.06% | -0.36% | +0.02% | -0.90% |
| 81 | 33 | base-p26944 | base-p39424 | 35038 | 35023 | -0.12% | -1.29% to +1.78% | +0.07% | -0.04% | -0.00% | -1.29% |
| 84 | 29 | base-p16960 | base-p6256 | 35286 | 35464 | +0.36% | -1.87% to +9.97% | -1.06% | +1.49% | +0.01% | -0.81% |
| 85 | 42 | base-p12560 | base-p9504 | 34937 | 34845 | -0.26% | -3.11% to +2.05% | -0.71% | +0.08% | +0.00% | +3.44% |
| 88 | 36 | base-p22192 | base-p832 | 35369 | 35127 | -0.71% | -10.45% to +1.82% | -2.28% | +0.54% | -0.02% | +5.65% |
| 92 | 13 | base-p26176 | base-p38000 | 34601 | 35223 | +1.97% | +0.81% to +3.23% | +3.39% | +0.78% | +0.01% | +5.16% |
| 93 | 46 | base-p22544 | base-p3376 | 34764 | 35112 | +1.20% | +0.49% to +1.77% | +2.55% | +0.08% | +0.01% | -2.81% |
| 96 | 21 | base-p1088 | base-p22096 | 34643 | 34668 | -0.05% | -2.61% to +62.63% | +0.84% | -0.29% | -0.04% | +0.56% |
| 97 | 41 | base-p1856 | base-p23072 | 34915 | 34698 | -1.13% | -1.71% to +2.12% | -0.53% | -1.30% | -0.00% | -2.79% |
| 100 | 1 | base-p320 | base-p22848 | 35096 | 35411 | +1.06% | -0.15% to +1.97% | +2.59% | +0.18% | +0.01% | +0.76% |
| 101 | 20 | base-p31408 | base-p32768 | 35075 | 35720 | +1.64% | -3.27% to +10.80% | +2.07% | +1.35% | +0.05% | +4.31% |
| 104 | 11 | base-p736 | base-p22496 | 36131 | 35065 | -2.85% | -10.10% to +4.51% | -2.61% | -3.01% | +0.01% | -0.04% |
| 105 | 31 | base-p1504 | base-p20528 | 34939 | 34736 | -0.51% | -1.30% to +3.27% | -1.15% | -0.25% | -0.02% | -1.13% |

## change-rowsmix: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -1.19% | - | - | -4.16% to +3.06% | +1.20% | - | - |
| cycles, user | -1.94% | - | - | -6.09% to +2.09% | +1.98% | - | - |
| cycles, kernel | -0.60% | - | - | -3.61% to +6.25% | +0.61% | - | - |
| instructions, user | -0.26% | - | - | -0.41% to -0.23% | +0.26% | - | - |
| L1 instruction-cache misses, user | -0.73% | - | - | -5.29% to +3.31% | +0.74% | - | - |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 49 | base-p17728 | head-p17728 | 35164 | 35167 | +0.46% | -2.52% to +1.33% | +0.51% | +0.33% | -0.27% | -0.94% |
| 3 | 7 | base-p35808 | head-p35808 | 35139 | 34390 | -2.13% | -6.69% to +0.00% | -3.63% | -0.96% | -0.28% | -0.11% |
| 6 | 43 | base-p27360 | head-p27360 | 34949 | 34445 | -1.27% | -2.84% to -0.30% | -3.00% | -0.34% | -0.25% | -2.41% |
| 7 | 22 | base-p15888 | head-p15888 | 35107 | 34685 | -2.16% | -3.90% to +1.76% | -3.82% | -0.86% | -0.24% | +1.06% |
| 10 | 26 | base-p21776 | head-p21776 | 35096 | 34432 | -1.69% | -4.73% to -0.83% | -3.08% | -1.03% | -0.28% | -1.70% |
| 11 | 39 | base-p17376 | head-p17376 | 34486 | 34279 | -0.15% | -0.85% to +0.81% | -2.33% | +0.63% | -0.26% | -2.07% |
| 14 | 51 | base-p2272 | head-p2272 | 35310 | 34799 | -2.65% | -4.63% to +13.21% | -5.07% | -0.74% | -0.30% | -3.13% |
| 15 | 34 | base-p37648 | head-p37648 | 35465 | 34934 | -2.21% | -3.69% to -1.02% | -3.36% | -1.30% | -0.26% | -0.27% |
| 18 | 38 | base-p6672 | head-p6672 | 34684 | 34206 | -1.19% | -3.41% to +0.09% | -1.57% | -1.05% | -0.26% | -0.07% |
| 19 | 14 | base-p36880 | head-p36880 | 34946 | 34761 | -1.31% | -2.60% to +1.94% | -2.15% | -0.66% | -0.26% | +2.54% |
| 22 | 30 | base-p31760 | head-p31760 | 35452 | 34557 | -2.03% | -4.20% to +4.78% | -0.80% | -2.91% | -0.26% | -0.14% |
| 23 | 40 | base-p32176 | head-p32176 | 34731 | 35124 | +1.13% | -5.61% to +5.49% | +1.52% | +0.84% | -0.26% | +0.73% |
| 26 | 27 | base-p36576 | head-p36576 | 34857 | 34723 | -0.77% | -1.51% to +0.26% | -1.99% | -0.04% | -0.28% | -1.62% |
| 27 | 8 | base-p5552 | head-p5552 | 34421 | 34663 | +0.92% | -2.18% to +6.55% | +1.04% | +0.84% | -0.25% | -0.54% |
| 30 | 45 | base-p11840 | head-p11840 | 35005 | 34473 | -1.52% | -3.61% to -0.09% | -1.88% | -1.24% | -0.25% | +3.08% |
| 31 | 9 | base-p20288 | head-p20288 | 35068 | 34438 | -3.29% | -20.07% to +4.79% | -2.90% | -3.61% | -0.23% | -0.36% |
| 34 | 37 | base-p32832 | head-p32832 | 34684 | 34686 | +0.08% | -3.26% to +2.01% | -0.79% | +0.76% | -0.24% | -2.84% |
| 35 | 4 | base-p40624 | head-p40624 | 34314 | 34587 | +0.79% | -0.93% to +4.18% | -0.06% | +1.45% | -0.28% | -3.30% |
| 38 | 3 | base-p25824 | head-p25824 | 35489 | 34470 | -2.57% | -4.12% to -0.67% | -3.44% | -1.72% | -0.27% | -1.28% |
| 39 | 23 | base-p26592 | head-p26592 | 34295 | 33953 | -0.87% | -1.98% to +0.09% | -1.32% | -0.53% | -0.26% | -2.60% |
| 42 | 32 | base-p16304 | head-p16304 | 33703 | 34604 | +3.06% | -2.82% to +8.73% | -0.79% | +6.25% | -0.41% | -2.45% |
| 43 | 50 | base-p32528 | head-p32528 | 34664 | 34342 | -1.19% | -3.55% to +0.06% | -1.65% | -0.45% | -0.26% | +3.31% |
| 46 | 6 | base-p21008 | head-p21008 | 34685 | 34941 | +1.24% | -0.46% to +1.80% | +2.09% | -0.38% | -0.25% | +1.49% |
| 47 | 53 | base-p27712 | head-p27712 | 35054 | 34497 | -3.15% | -10.25% to +5.69% | -5.13% | -1.61% | -0.26% | -2.46% |
| 51 | 24 | base-p37296 | head-p37296 | 34491 | 34669 | +0.61% | -0.42% to +2.22% | -0.01% | +0.86% | -0.25% | +0.25% |
| 54 | 48 | base-p7088 | head-p7088 | 34579 | 33976 | -1.64% | -3.22% to -0.64% | -4.07% | +0.08% | -0.26% | -2.48% |
| 55 | 35 | base-p11488 | head-p11488 | 34793 | 34641 | -1.00% | -2.30% to +1.71% | -1.94% | -0.25% | -0.26% | +0.42% |
| 58 | 25 | base-p11072 | head-p11072 | 34458 | 33837 | -1.49% | -2.85% to -0.94% | -2.36% | -0.60% | -0.29% | -0.33% |
| 62 | 52 | base-p12976 | head-p12976 | 35031 | 34316 | -1.90% | -2.79% to -0.04% | -1.75% | -1.91% | -0.28% | -1.82% |
| 63 | 28 | base-p6320 | head-p6320 | 34948 | 34061 | -2.75% | -4.02% to +1.63% | -3.95% | -1.83% | -0.27% | -0.14% |
| 66 | 10 | base-p30992 | head-p30992 | 34966 | 34571 | -1.25% | -3.12% to +0.68% | -1.37% | -1.15% | -0.25% | -5.29% |
| 67 | 18 | base-p5904 | head-p5904 | 34682 | 34543 | -0.99% | -1.13% to +1.36% | -1.36% | -0.21% | -0.26% | +1.01% |
| 70 | 19 | base-p16608 | head-p16608 | 34307 | 34525 | +0.93% | -3.99% to +1.77% | +0.39% | +0.94% | -0.25% | -3.63% |
| 71 | 17 | base-p36160 | head-p36160 | 34860 | 34434 | -1.22% | -3.53% to +0.17% | -2.43% | -0.29% | -0.25% | -0.30% |
| 74 | 15 | base-p10720 | head-p10720 | 34733 | 34392 | -0.52% | -1.96% to +0.57% | -1.62% | +0.34% | -0.25% | -2.21% |
| 75 | 2 | base-p15120 | head-p15120 | 34924 | 34261 | -2.07% | -4.30% to +0.61% | -3.23% | -1.17% | -0.27% | +0.45% |
| 78 | 44 | base-p38064 | head-p38064 | 35864 | 34644 | -2.77% | -5.26% to -1.25% | -4.39% | -1.56% | -0.24% | -3.54% |
| 79 | 12 | base-p15536 | head-p15536 | 35031 | 34481 | -1.16% | -2.42% to +0.42% | -1.77% | -0.69% | -0.25% | -1.20% |
| 82 | 33 | base-p26944 | head-p26944 | 35066 | 34590 | -1.05% | -2.31% to -0.28% | -1.89% | -1.11% | -0.26% | +2.79% |
| 83 | 29 | base-p16960 | head-p16960 | 35785 | 35107 | -1.32% | -5.81% to +0.06% | -2.42% | -0.44% | -0.26% | -1.08% |
| 86 | 42 | base-p12560 | head-p12560 | 35728 | 34598 | -4.16% | -5.48% to -0.80% | -5.58% | -2.80% | -0.26% | +0.36% |
| 87 | 36 | base-p22192 | head-p22192 | 35286 | 33980 | -3.64% | -4.24% to -3.04% | -6.09% | -1.94% | -0.28% | -0.72% |
| 90 | 47 | base-p33248 | head-p33248 | 34928 | 34682 | -0.83% | -4.72% to +0.75% | -1.35% | -0.61% | -0.26% | -0.73% |
| 91 | 13 | base-p26176 | head-p26176 | 34668 | 34733 | +0.52% | -2.02% to +1.18% | -0.84% | +1.43% | -0.26% | +1.31% |
| 94 | 46 | base-p22544 | head-p22544 | 35076 | 34800 | -0.06% | -1.05% to +1.97% | +1.40% | -0.07% | -0.26% | -3.02% |
| 95 | 21 | base-p1088 | head-p1088 | 34855 | 34639 | -1.17% | -2.54% to +0.90% | -1.78% | -0.70% | -0.27% | +1.13% |
| 98 | 41 | base-p1856 | head-p1856 | 35139 | 34037 | -3.03% | -3.57% to -2.62% | -4.49% | -2.04% | -0.26% | -3.43% |
| 99 | 1 | base-p320 | head-p320 | 34767 | 34817 | -0.46% | -2.64% to +15.44% | -0.69% | +0.20% | -0.29% | +1.82% |
| 102 | 20 | base-p31408 | head-p31408 | 34722 | 34067 | -2.15% | -2.41% to -0.55% | -3.66% | -0.61% | -0.30% | -3.25% |
| 103 | 11 | base-p736 | head-p736 | 34810 | 34457 | -1.09% | -3.89% to -0.38% | -2.18% | -0.42% | -0.26% | -1.72% |
| 106 | 31 | base-p1504 | head-p1504 | 35420 | 35610 | -0.69% | -1.75% to +2.47% | -3.36% | +1.41% | -0.25% | -2.29% |

## Code aligned beyond 16 bytes

`base`: 4253 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 47, 16: 3943), 0 aligned beyond 16 bytes.

`head`: 4253 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 47, 16: 3943), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

