# idle-buffers: `multiworker` across placements, the gated run

Run sealed-v2-6eaa7c00-b0a6-46e2-ab31-fd1abeef424c, plan sha256 61d1f2ee20ad42ccae598f7a2230b0765be4341be18b09c24d8bcc7ddd1143a6, inputs sha256 b657d3bf6762844a5a58b0bd06ce8b8c4aa2117bd6d3fe33bed8fbb612fe1a63 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base f357a37284313b0172a3bbf9cb13e8a58453e564, head 3c803650a653db048ce5c5018c8e2a6fc7b0805c; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121803. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 df0c11106b2056cc3ba45ccabd946acc022b2048d3eb4249ab48552610226f48, and link-orders.txt).

The workload as the plan declares it: GET /unstaged, the kit's short text answer with no wait, on two per-core workers of one App::per_core(): the multiworker probe unchanged. Each head read that waits loads its connection's watch word (since), which the clock thread writes, and each tick of the clock compares every watch against the lending mark as well as the header timeout (kind 1, a shared atomic). No connection waits the 6 seconds to the mark, so none is woken to lend and none lends: that path is kind 5, under the maintainer's decision. Ordinary class: no deliberate wait, pipelining or compression.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-multiworker, as recorded | 53 of 53 | -0.01% | +0.63% | -0.35% | |
| aa-multiworker, labels swapped | | +0.02% | +0.36% | -0.62% | A/A: **resolved** |
| change-multiworker | 53 of 53 | -0.22% | +0.47% | -0.60% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.56% to +4.61% (standard deviation 1.62%); the change's: -4.84% to +3.05%.

- The margin, `multiworker`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.027, p 0.746; Spearman's correlation with run order rho 0.264, p 0.057; zero inside -0.35% to +0.63%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.62%; Shapiro-Wilk p 0.363, Anderson-Darling p 0.073; models kept: normal and smoothed
- +2% of total cycles is +8.74% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 40 of 53 (resolution: 40; margin: 40) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 40 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 36 | yes | no |
| Change: margin | 33rd value `< 0.02` | 37 | yes | no |

## aa-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.01% | +0.63% | -0.35% | -3.56% to +4.61% | +0.02% | +0.36% | -0.62% |
| cycles, user | +0.46% | +1.45% | -0.66% | -7.95% to +12.20% | -0.45% | +0.67% | -1.37% |
| cycles, kernel | -0.03% | +0.32% | -0.27% | -3.09% to +2.83% | +0.04% | +0.27% | -0.32% |
| instructions, user | -0.10% | +0.02% | -0.17% | -0.77% to +0.99% | +0.10% | +0.18% | -0.02% |
| L1 instruction-cache misses, user | +0.80% | +2.05% | -0.78% | -7.67% to +9.43% | -0.79% | +0.79% | -2.00% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 38 | base-p6672 | base-p16656 | 30015 | 29833 | +0.76% | -5.95% to +10.06% | +1.00% | +0.73% | -0.42% | -1.39% |
| 4 | 28 | base-p6320 | base-p16928 | 29708 | 29382 | -0.58% | -3.85% to +1.32% | -1.62% | -0.23% | -0.03% | -4.92% |
| 5 | 52 | base-p12976 | base-p16256 | 29610 | 29857 | +0.63% | -0.83% to +2.83% | +1.03% | +0.69% | +0.45% | +6.40% |
| 8 | 39 | base-p17376 | base-p7248 | 29943 | 29530 | -0.35% | -4.41% to +0.85% | -3.41% | -0.03% | -0.17% | -5.91% |
| 9 | 3 | base-p25824 | base-p38336 | 29864 | 29719 | -0.01% | -4.80% to +3.43% | +1.13% | -0.34% | -0.12% | -2.18% |
| 12 | 35 | base-p11488 | base-p14400 | 29820 | 29609 | -1.67% | -2.97% to +2.13% | -2.73% | -0.47% | -0.19% | +2.11% |
| 13 | 15 | base-p10720 | base-p12528 | 30493 | 30115 | -1.44% | -18.64% to +4.54% | -7.38% | +0.16% | +0.45% | -1.32% |
| 16 | 19 | base-p16608 | base-p6592 | 29278 | 29642 | +1.27% | -1.79% to +5.29% | -0.72% | +0.46% | +0.93% | +2.85% |
| 17 | 18 | base-p5904 | base-p17280 | 29191 | 29719 | +1.73% | -1.63% to +2.98% | +5.45% | +0.55% | +0.07% | +5.55% |
| 20 | 25 | base-p11072 | base-p16224 | 29447 | 30095 | +2.27% | -19.47% to +4.67% | +9.32% | +0.32% | -0.53% | +2.53% |
| 21 | 46 | base-p22544 | base-p3376 | 29422 | 30615 | +2.80% | +1.45% to +4.66% | +7.26% | +2.47% | +0.35% | -3.05% |
| 24 | 31 | base-p1504 | base-p20528 | 29362 | 28999 | -0.57% | -2.50% to +0.58% | -1.86% | -0.47% | -0.24% | +5.14% |
| 25 | 53 | base-p27712 | base-p40592 | 29579 | 29129 | -2.47% | -9.01% to +2.27% | -7.95% | -0.84% | -0.16% | -7.67% |
| 28 | 45 | base-p11840 | base-p12848 | 29368 | 29482 | +0.07% | -14.65% to +4.84% | +1.39% | -0.30% | -0.10% | -1.12% |
| 29 | 51 | base-p2272 | base-p21632 | 29999 | 29362 | -2.64% | -7.50% to +0.81% | -4.38% | -2.13% | -0.42% | -2.43% |
| 32 | 44 | base-p38064 | base-p25440 | 29335 | 29950 | +2.00% | -0.74% to +13.08% | +7.40% | +0.75% | -0.23% | +5.89% |
| 33 | 13 | base-p26176 | base-p38000 | 29524 | 29454 | -0.35% | -1.96% to +0.93% | -0.66% | -0.60% | +0.18% | -0.92% |
| 36 | 14 | base-p36880 | base-p27312 | 29739 | 29396 | -1.11% | -3.32% to -0.44% | -1.66% | -1.38% | -0.75% | -1.30% |
| 37 | 2 | base-p15120 | base-p12160 | 29602 | 29622 | -0.30% | -1.15% to +2.38% | +2.18% | -0.89% | -0.01% | +0.62% |
| 40 | 11 | base-p736 | base-p22496 | 30811 | 30504 | -0.99% | -2.27% to +5.53% | -1.09% | -0.22% | +0.03% | +2.12% |
| 41 | 9 | base-p20288 | base-p7008 | 30116 | 30098 | -0.37% | -1.37% to +2.25% | +0.02% | +0.50% | -0.15% | +3.64% |
| 44 | 4 | base-p40624 | base-p27648 | 29726 | 29456 | -0.62% | -2.73% to +1.43% | -0.83% | -0.02% | -0.22% | -1.80% |
| 45 | 8 | base-p5552 | base-p17680 | 29855 | 29700 | -0.86% | -2.49% to +1.70% | -0.98% | -0.39% | -0.46% | +0.70% |
| 48 | 47 | base-p33248 | base-p31856 | 29629 | 29542 | -0.64% | -2.66% to +4.43% | -0.31% | -0.93% | -0.34% | -2.59% |
| 49 | 29 | base-p16960 | base-p6256 | 29968 | 29613 | -0.25% | -6.35% to +0.75% | -0.34% | -0.98% | -0.23% | +2.82% |
| 52 | 16 | base-p21424 | base-p1840 | 29639 | 29786 | +0.50% | -2.09% to +4.29% | -0.44% | +0.78% | +0.14% | +0.58% |
| 53 | 12 | base-p15536 | base-p11808 | 29521 | 29146 | -0.83% | -1.69% to -0.43% | -1.95% | -1.07% | -0.52% | -2.22% |
| 56 | 36 | base-p22192 | base-p832 | 29778 | 31076 | +2.30% | -5.41% to +7.79% | +2.30% | +2.30% | +0.15% | +1.13% |
| 57 | 48 | base-p7088 | base-p19312 | 30210 | 29280 | -3.56% | -10.40% to +1.91% | -6.09% | -3.09% | -0.14% | +5.09% |
| 60 | 34 | base-p37648 | base-p27008 | 30533 | 30571 | +1.56% | -5.73% to +2.15% | +1.45% | +0.98% | -0.77% | -3.88% |
| 61 | 23 | base-p26592 | base-p37584 | 29579 | 30401 | +1.50% | +0.68% to +6.54% | +2.95% | +1.68% | +0.10% | -1.16% |
| 64 | 42 | base-p12560 | base-p9504 | 29424 | 29571 | +0.85% | -0.65% to +0.98% | +2.29% | -0.27% | -0.09% | -3.11% |
| 65 | 33 | base-p26944 | base-p39424 | 29382 | 29481 | -0.53% | -1.61% to +0.99% | -0.79% | -0.51% | +0.02% | +1.63% |
| 68 | 32 | base-p16304 | base-p12080 | 29396 | 30119 | +2.16% | -1.63% to +5.52% | +7.74% | +0.13% | -0.07% | +4.53% |
| 69 | 26 | base-p21776 | base-p1440 | 29846 | 29351 | -0.63% | -2.57% to +1.79% | +1.49% | -1.47% | -0.39% | +1.03% |
| 72 | 30 | base-p31760 | base-p36528 | 29332 | 30683 | +4.61% | +0.06% to +4.97% | +12.20% | +1.04% | -0.01% | +0.77% |
| 73 | 24 | base-p37296 | base-p26896 | 29644 | 29620 | +0.21% | -1.53% to +1.38% | -1.53% | -0.10% | +0.25% | +0.21% |
| 76 | 50 | base-p32528 | base-p34240 | 29135 | 29837 | +2.45% | +0.30% to +4.17% | +8.99% | +1.15% | +0.04% | -0.78% |
| 77 | 40 | base-p32176 | base-p35664 | 29871 | 29942 | +0.31% | -0.56% to +1.97% | +0.69% | +1.10% | +0.32% | -1.06% |
| 80 | 5 | base-p10304 | base-p12880 | 29413 | 29388 | -0.13% | -3.05% to +1.25% | +1.64% | -0.63% | +0.43% | +2.05% |
| 81 | 21 | base-p1088 | base-p22096 | 29549 | 30182 | +2.20% | -0.89% to +5.19% | +3.42% | +1.84% | -0.23% | +3.59% |
| 84 | 37 | base-p32832 | base-p29200 | 29960 | 29359 | -1.34% | -3.34% to -0.63% | -3.87% | -0.68% | -0.25% | +1.07% |
| 85 | 7 | base-p35808 | base-p32464 | 29454 | 29521 | -0.17% | -1.20% to +1.31% | +0.46% | +0.70% | +0.20% | -3.71% |
| 88 | 10 | base-p30992 | base-p33184 | 29423 | 29509 | +0.32% | -1.78% to +4.16% | +3.52% | -0.11% | -0.12% | +9.43% |
| 89 | 49 | base-p17728 | base-p5696 | 29900 | 29688 | -0.86% | -2.42% to +1.90% | -1.36% | -0.71% | +0.15% | +1.08% |
| 92 | 43 | base-p27360 | base-p37920 | 29574 | 29644 | -0.62% | -5.80% to +2.51% | -3.52% | +0.25% | +0.57% | +3.07% |
| 93 | 17 | base-p36160 | base-p32064 | 29627 | 29432 | -0.38% | -2.16% to +1.77% | -0.79% | -0.18% | -0.25% | +0.80% |
| 96 | 22 | base-p15888 | base-p11408 | 29330 | 30299 | +3.48% | +1.81% to +5.05% | +4.44% | +2.83% | +0.99% | +6.95% |
| 97 | 6 | base-p21008 | base-p2192 | 29669 | 30099 | +1.59% | -1.79% to +4.63% | -0.46% | +2.23% | +0.44% | -1.46% |
| 100 | 41 | base-p1856 | base-p23072 | 29685 | 29931 | +1.54% | -0.87% to +8.12% | +6.47% | +0.14% | -0.27% | +4.28% |
| 101 | 27 | base-p36576 | base-p31712 | 29116 | 30207 | +2.80% | +1.54% to +5.73% | +9.16% | +2.00% | -0.39% | +2.23% |
| 104 | 1 | base-p320 | base-p22848 | 29476 | 30101 | +2.69% | -0.18% to +3.68% | +3.47% | +2.32% | +0.45% | +7.71% |
| 105 | 20 | base-p31408 | base-p32768 | 29881 | 30070 | +0.77% | -3.70% to +1.93% | +6.64% | -0.30% | -0.44% | +3.56% |

## change-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.22% | +0.47% | -0.60% | -4.84% to +3.05% | +0.23% | +0.62% | -0.46% |
| cycles, user | -0.29% | +0.76% | -2.11% | -7.79% to +10.54% | +0.42% | +2.20% | -0.64% |
| cycles, kernel | -0.02% | +0.28% | -0.48% | -3.50% to +2.95% | +0.02% | +0.48% | -0.27% |
| instructions, user | +0.15% | +0.22% | +0.07% | -0.90% to +1.12% | -0.15% | -0.07% | -0.22% |
| L1 instruction-cache misses, user | -0.69% | +0.14% | -1.52% | -14.90% to +7.23% | +0.70% | +1.57% | -0.07% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 38 | base-p6672 | head-p6672 | 29669 | 29449 | -0.98% | -5.60% to +1.47% | +0.76% | -1.64% | +0.01% | +4.44% |
| 3 | 28 | base-p6320 | head-p6320 | 30657 | 29411 | -4.04% | -10.41% to -0.78% | -5.84% | -3.50% | -0.52% | -1.18% |
| 6 | 52 | base-p12976 | head-p12976 | 29914 | 29311 | -1.59% | -3.01% to -0.38% | -2.11% | -1.24% | -0.90% | -2.55% |
| 7 | 39 | base-p17376 | head-p17376 | 29910 | 29767 | -0.59% | -2.58% to +3.36% | -4.67% | +0.67% | -0.06% | -6.70% |
| 10 | 3 | base-p25824 | head-p25824 | 29691 | 29795 | -0.82% | -9.66% to +2.57% | -1.91% | -0.49% | +0.27% | -1.52% |
| 11 | 35 | base-p11488 | head-p11488 | 30332 | 29532 | -2.04% | -3.45% to -1.79% | -4.03% | -1.68% | +0.15% | -0.61% |
| 14 | 15 | base-p10720 | head-p10720 | 29518 | 30363 | +3.05% | -1.57% to +5.49% | +10.54% | +0.76% | +0.24% | +1.37% |
| 15 | 19 | base-p16608 | head-p16608 | 29334 | 29699 | +0.94% | +0.58% to +3.26% | +2.93% | +1.36% | -0.44% | -4.91% |
| 18 | 18 | base-p5904 | head-p5904 | 29174 | 29458 | +1.13% | +0.51% to +2.30% | +4.11% | +0.48% | +0.02% | +3.57% |
| 19 | 25 | base-p11072 | head-p11072 | 29250 | 29477 | +1.67% | -1.45% to +3.64% | +2.51% | +1.40% | +0.60% | -0.06% |
| 22 | 46 | base-p22544 | head-p22544 | 30139 | 29458 | -2.24% | -4.47% to -0.50% | -4.31% | -1.69% | +0.08% | -2.05% |
| 23 | 31 | base-p1504 | head-p1504 | 29452 | 29518 | -0.92% | -6.46% to +3.01% | -2.64% | -0.39% | +0.07% | -3.82% |
| 26 | 53 | base-p27712 | head-p27712 | 30064 | 29614 | -3.64% | -20.14% to +3.11% | -6.26% | -2.87% | -0.31% | -14.90% |
| 27 | 45 | base-p11840 | head-p11840 | 29025 | 30031 | +2.62% | -0.15% to +4.87% | +7.50% | +1.13% | +0.21% | +7.02% |
| 30 | 51 | base-p2272 | head-p2272 | 29146 | 29282 | +1.76% | -2.25% to +2.34% | -2.20% | +2.33% | +1.12% | -0.21% |
| 31 | 44 | base-p38064 | head-p38064 | 29313 | 29847 | +2.87% | -1.76% to +4.61% | +9.32% | +1.02% | +0.26% | +1.49% |
| 34 | 13 | base-p26176 | head-p26176 | 29849 | 29639 | -0.53% | -3.45% to +1.56% | -4.18% | +0.49% | +0.61% | -4.89% |
| 35 | 14 | base-p36880 | head-p36880 | 29753 | 29429 | -0.93% | -1.70% to +2.17% | -1.66% | -0.40% | +0.03% | -3.86% |
| 38 | 2 | base-p15120 | head-p15120 | 29245 | 29692 | +1.63% | -2.69% to +3.01% | +5.71% | +0.08% | -0.20% | +6.59% |
| 39 | 11 | base-p736 | head-p736 | 30468 | 29828 | -2.43% | -7.54% to +0.80% | -6.45% | -1.17% | +0.24% | -4.14% |
| 42 | 9 | base-p20288 | head-p20288 | 29330 | 30210 | +3.00% | -1.03% to +6.20% | +5.36% | +2.33% | +0.32% | +4.54% |
| 43 | 4 | base-p40624 | head-p40624 | 29645 | 29847 | +0.88% | -1.80% to +4.48% | +2.83% | +0.31% | -0.18% | +4.20% |
| 46 | 8 | base-p5552 | head-p5552 | 29687 | 29724 | +0.17% | -2.23% to +1.02% | +0.31% | +0.11% | +0.17% | -2.68% |
| 47 | 47 | base-p33248 | head-p33248 | 31019 | 29470 | -4.84% | -6.67% to -0.71% | -7.79% | -3.14% | +0.80% | -2.73% |
| 50 | 29 | base-p16960 | head-p16960 | 29817 | 29742 | -0.46% | -0.90% to +0.75% | -0.60% | -0.54% | +0.15% | -1.11% |
| 51 | 16 | base-p21424 | head-p21424 | 29627 | 29722 | +0.23% | +0.14% to +0.35% | +0.47% | +0.27% | -0.35% | -5.57% |
| 54 | 12 | base-p15536 | head-p15536 | 29723 | 29735 | +0.48% | -2.32% to +2.35% | +0.48% | +0.28% | -0.20% | +1.15% |
| 55 | 36 | base-p22192 | head-p22192 | 29677 | 29339 | -1.12% | -2.16% to +0.59% | -1.42% | -0.49% | -0.27% | +1.44% |
| 58 | 48 | base-p7088 | head-p7088 | 29785 | 29839 | -0.19% | -1.97% to +1.78% | -0.29% | -0.99% | +0.09% | +4.55% |
| 59 | 34 | base-p37648 | head-p37648 | 29963 | 29756 | -0.69% | -1.57% to +1.81% | +3.37% | -2.12% | -0.08% | +0.14% |
| 62 | 23 | base-p26592 | head-p26592 | 29879 | 29687 | -1.52% | -9.58% to +1.95% | -5.53% | -0.70% | -0.06% | -7.16% |
| 63 | 42 | base-p12560 | head-p12560 | 29113 | 29918 | +1.69% | +0.67% to +2.85% | +3.13% | +1.02% | +0.42% | +3.01% |
| 66 | 33 | base-p26944 | head-p26944 | 29237 | 29051 | -1.33% | -8.14% to +0.29% | -4.36% | -0.84% | -0.39% | -0.69% |
| 67 | 32 | base-p16304 | head-p16304 | 30096 | 29494 | -2.86% | -5.27% to +2.77% | -2.71% | -2.02% | +0.76% | -2.13% |
| 70 | 26 | base-p21776 | head-p21776 | 29986 | 29640 | -1.30% | -2.49% to +1.25% | -4.70% | -0.06% | +0.30% | -3.84% |
| 71 | 30 | base-p31760 | head-p31760 | 29458 | 29491 | +0.47% | -0.48% to +2.39% | +3.05% | +0.10% | +0.10% | -0.71% |
| 74 | 24 | base-p37296 | head-p37296 | 29801 | 29658 | -0.60% | -5.18% to +1.64% | -4.20% | +0.51% | +0.19% | -1.86% |
| 75 | 50 | base-p32528 | head-p32528 | 29791 | 29783 | -0.02% | -1.87% to +2.81% | +1.31% | -0.41% | +0.29% | -1.45% |
| 78 | 40 | base-p32176 | head-p32176 | 29832 | 29999 | -0.19% | -6.32% to +5.16% | +1.60% | -0.74% | +0.04% | -4.03% |
| 79 | 5 | base-p10304 | head-p10304 | 29455 | 30215 | +2.58% | -2.00% to +6.07% | +7.88% | +1.68% | +0.22% | -0.23% |
| 82 | 21 | base-p1088 | head-p1088 | 29453 | 29730 | +0.49% | -0.34% to +1.95% | +5.26% | -0.78% | -0.64% | +4.64% |
| 83 | 37 | base-p32832 | head-p32832 | 30733 | 30787 | +0.94% | -0.90% to +1.19% | +1.65% | -0.22% | +0.34% | -6.80% |
| 86 | 7 | base-p35808 | head-p35808 | 29847 | 30425 | +1.80% | -2.32% to +10.55% | -1.55% | +2.95% | +0.71% | -4.25% |
| 87 | 10 | base-p30992 | head-p30992 | 29203 | 29661 | +0.75% | -2.41% to +3.39% | +1.95% | +0.39% | +0.55% | +3.55% |
| 90 | 49 | base-p17728 | head-p17728 | 29492 | 30147 | +2.68% | -3.22% to +4.81% | +4.98% | +1.62% | +0.15% | +0.57% |
| 91 | 43 | base-p27360 | head-p27360 | 30258 | 29824 | -1.21% | -2.86% to +2.66% | -3.23% | -0.60% | +0.15% | +2.27% |
| 94 | 17 | base-p36160 | head-p36160 | 30694 | 30102 | -1.01% | -8.83% to +1.53% | -4.78% | -0.02% | +0.22% | -4.44% |
| 95 | 22 | base-p15888 | head-p15888 | 29731 | 29558 | -0.35% | -1.56% to +0.95% | -2.68% | +0.26% | +0.25% | +4.25% |
| 98 | 6 | base-p21008 | head-p21008 | 29510 | 29819 | +0.95% | -2.16% to +3.14% | -0.01% | +0.74% | +0.79% | -0.59% |
| 99 | 41 | base-p1856 | head-p1856 | 29662 | 29595 | -0.22% | -3.13% to +0.81% | +0.66% | -0.48% | -0.14% | +7.23% |
| 102 | 27 | base-p36576 | head-p36576 | 29896 | 29864 | -0.40% | -4.80% to +2.18% | -2.91% | +0.35% | -0.34% | +1.99% |
| 103 | 1 | base-p320 | head-p320 | 30011 | 29403 | -1.06% | -3.57% to +0.13% | -5.25% | -0.53% | +0.43% | -0.83% |
| 106 | 20 | base-p31408 | head-p31408 | 29424 | 29984 | +1.86% | -0.70% to +3.98% | +3.97% | +0.89% | +0.16% | +2.21% |

## Code aligned beyond 16 bytes

`base`: 4121 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3817), 0 aligned beyond 16 bytes.

`head`: 4127 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3823), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

