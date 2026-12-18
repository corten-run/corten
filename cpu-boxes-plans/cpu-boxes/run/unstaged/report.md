# cpu-boxes: `unstaged` across placements, the gated run

Run sealed-v2-42caa48a-ab02-4cfb-8b30-056631772a39, plan sha256 aaee089ff29ecafa18995456b51a49d4f5df0ac73b28eb5f78bf2ba1c6b1a5f5, inputs sha256 b657d3bf6762844a5a58b0bd06ce8b8c4aa2117bd6d3fe33bed8fbb612fe1a63 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base e43df9a240c4ff9c2e4c536ddcd11345d17c2529, head 19eae082080263946869fb5032c14a03a43950b1; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121842. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 ee7d31ede85de9ee06c86070672de083d3402237c4f385ff1ebcd3ceb8507366, and link-orders.txt).

The workload as the plan declares it: GET /unstaged, the kit's short text answer outside the stages, on one worker, as the multiworker probe serves it with 1 after the port: the plain GET, which takes no planned path but takes and gives back the thread's spare extension map, whose slot head makes a Cell<Option<Extensions>> (16 bytes, from 8) and whose give-back now keeps an empty map where the thread keeps none (kind 3). Ordinary class: no deliberate wait, pipelining or compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 53 of 53 | -0.02% | +0.15% | -0.55% | |
| aa-unstaged, labels swapped | | +0.02% | +0.56% | -0.15% | A/A: **resolved** |
| change-unstaged | 53 of 53 | +0.03% | +0.41% | -0.20% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.16% to +3.55% (standard deviation 1.34%); the change's: -2.97% to +3.51%.

- The margin, `unstaged`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.110, p 0.341; Spearman's correlation with run order rho -2.7e-2, p 0.851; zero inside -0.55% to +0.15%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.34%; Shapiro-Wilk p 0.939, Anderson-Darling p 0.811; models kept: normal and smoothed
- +2% of total cycles is +8.19% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 36 of 53 (resolution: 36; margin: 36) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 34 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 36 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 34 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.02% | +0.15% | -0.55% | -3.16% to +3.55% | +0.02% | +0.56% | -0.15% |
| cycles, user | -0.57% | +0.51% | -0.90% | -4.83% to +5.69% | +0.57% | +0.91% | -0.51% |
| cycles, kernel | -0.15% | +0.11% | -0.36% | -3.22% to +3.71% | +0.15% | +0.36% | -0.11% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.03% to +0.05% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.08% | +0.68% | -0.55% | -6.19% to +7.83% | +0.09% | +0.60% | -0.61% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 15 | base-p10720 | base-p12528 | 23434 | 23575 | +1.11% | -1.41% to +5.53% | +3.09% | +0.47% | +0.02% | -2.78% |
| 4 | 21 | base-p1088 | base-p22096 | 23626 | 23914 | +1.30% | -4.59% to +6.42% | +1.99% | +1.09% | +0.00% | +2.79% |
| 5 | 30 | base-p31760 | base-p36528 | 23491 | 23562 | -0.01% | -1.54% to +2.90% | -0.73% | +0.43% | +0.00% | -0.19% |
| 8 | 6 | base-p21008 | base-p2192 | 23330 | 23462 | -0.02% | -0.30% to +2.21% | +1.04% | +0.32% | -0.01% | -1.61% |
| 9 | 40 | base-p32176 | base-p35664 | 23740 | 23619 | -0.29% | -1.55% to +0.57% | -1.46% | -0.61% | -0.00% | +4.05% |
| 12 | 37 | base-p32832 | base-p29200 | 23518 | 23474 | +0.57% | -5.13% to +2.50% | +2.89% | -0.38% | +0.02% | +6.83% |
| 13 | 45 | base-p11840 | base-p12848 | 23481 | 23874 | +1.81% | -2.69% to +4.43% | -0.64% | +2.67% | +0.00% | +2.28% |
| 16 | 34 | base-p37648 | base-p27008 | 23512 | 23695 | +0.40% | -1.07% to +2.65% | +2.37% | -0.22% | +0.00% | +3.87% |
| 17 | 36 | base-p22192 | base-p832 | 23852 | 23690 | -0.61% | -1.76% to +1.94% | +0.22% | -0.07% | -0.00% | +0.71% |
| 20 | 11 | base-p736 | base-p22496 | 23292 | 23523 | +0.44% | -3.28% to +2.82% | -2.10% | +1.35% | -0.01% | +4.98% |
| 21 | 38 | base-p6672 | base-p16656 | 23506 | 23401 | -0.04% | -1.02% to +1.24% | +1.57% | -0.29% | -0.00% | +0.10% |
| 24 | 20 | base-p31408 | base-p32768 | 24296 | 23540 | -3.16% | -4.23% to -1.86% | -3.99% | -3.22% | -0.00% | -0.15% |
| 25 | 17 | base-p36160 | base-p32064 | 23785 | 23413 | -1.31% | -3.52% to -0.47% | -1.50% | -1.21% | -0.01% | -0.55% |
| 28 | 51 | base-p2272 | base-p21632 | 23843 | 23522 | -1.55% | -2.31% to +0.68% | +1.92% | -2.24% | +0.01% | -0.76% |
| 29 | 19 | base-p16608 | base-p6592 | 23343 | 23214 | -0.63% | -2.71% to +6.66% | +1.11% | -1.19% | -0.00% | -5.87% |
| 32 | 3 | base-p25824 | base-p38336 | 23463 | 23476 | +0.05% | -0.66% to +1.07% | -0.66% | +0.11% | +0.00% | -2.45% |
| 33 | 42 | base-p12560 | base-p9504 | 23256 | 23666 | +1.58% | -1.23% to +4.04% | +2.24% | +1.38% | -0.01% | +0.81% |
| 36 | 53 | base-p27712 | base-p40592 | 23629 | 23849 | +0.79% | -1.70% to +3.86% | -1.86% | +1.66% | +0.01% | -2.05% |
| 37 | 7 | base-p35808 | base-p32464 | 23916 | 23392 | -2.41% | -4.31% to -1.29% | -4.81% | -1.74% | -0.00% | -2.02% |
| 40 | 12 | base-p15536 | base-p11808 | 23443 | 23313 | -0.55% | -3.24% to -0.01% | -1.24% | -0.57% | +0.03% | +1.09% |
| 41 | 14 | base-p36880 | base-p27312 | 23655 | 23856 | +0.91% | -1.58% to +3.40% | -0.90% | +1.51% | -0.01% | +1.92% |
| 44 | 35 | base-p11488 | base-p14400 | 23892 | 23359 | -1.07% | -3.37% to +0.37% | -2.68% | -0.54% | +0.02% | -2.83% |
| 45 | 13 | base-p26176 | base-p38000 | 23854 | 23037 | -2.65% | -4.23% to -1.24% | -4.16% | -2.23% | -0.01% | -0.34% |
| 48 | 27 | base-p36576 | base-p31712 | 23694 | 23506 | -0.49% | -3.17% to +0.29% | -4.14% | +0.18% | -0.01% | -2.61% |
| 49 | 16 | base-p21424 | base-p1840 | 23798 | 23666 | -1.80% | -3.10% to +0.47% | -3.04% | -1.25% | -0.00% | -3.34% |
| 52 | 24 | base-p37296 | base-p26896 | 23476 | 23425 | -0.02% | -0.94% to +1.38% | -0.87% | -0.17% | -0.01% | +1.97% |
| 53 | 48 | base-p7088 | base-p19312 | 23590 | 23342 | -1.09% | -1.17% to -0.12% | -4.83% | +0.52% | +0.05% | -4.08% |
| 56 | 26 | base-p21776 | base-p1440 | 23222 | 23878 | +2.81% | +1.73% to +11.25% | +4.53% | +2.55% | -0.00% | +0.36% |
| 57 | 23 | base-p26592 | base-p37584 | 24214 | 24307 | +0.43% | -5.67% to +2.00% | +1.38% | -0.15% | +0.01% | -0.08% |
| 60 | 41 | base-p1856 | base-p23072 | 23380 | 23579 | +1.17% | -0.49% to +2.03% | +4.52% | -0.15% | +0.00% | +4.40% |
| 61 | 49 | base-p17728 | base-p5696 | 23657 | 23627 | -1.18% | -1.80% to +2.18% | -2.89% | -0.58% | +0.02% | -1.13% |
| 64 | 8 | base-p5552 | base-p17680 | 24054 | 23795 | -1.45% | -1.86% to +2.02% | -3.96% | -0.36% | +0.01% | -6.19% |
| 65 | 5 | base-p10304 | base-p12880 | 23537 | 23646 | -0.19% | -1.63% to +3.06% | +1.90% | -0.41% | -0.00% | -1.42% |
| 68 | 46 | base-p22544 | base-p3376 | 23847 | 23916 | +0.28% | -0.83% to +2.18% | +0.83% | +0.10% | -0.01% | +0.68% |
| 69 | 4 | base-p40624 | base-p27648 | 23213 | 24116 | +3.55% | +2.01% to +4.24% | +3.04% | +3.71% | +0.00% | +2.80% |
| 72 | 47 | base-p33248 | base-p31856 | 23555 | 23254 | -0.84% | -1.58% to -0.31% | -2.96% | -0.13% | -0.00% | -0.46% |
| 73 | 2 | base-p15120 | base-p12160 | 23767 | 23673 | +0.04% | -2.94% to +0.70% | -2.31% | +0.50% | +0.03% | -2.04% |
| 76 | 1 | base-p320 | base-p22848 | 23746 | 23554 | -0.56% | -1.50% to +1.07% | +0.51% | -0.93% | -0.01% | -1.13% |
| 77 | 39 | base-p17376 | base-p7248 | 23899 | 23710 | -0.80% | -3.53% to +4.71% | -1.99% | -0.16% | +0.02% | -2.30% |
| 80 | 9 | base-p20288 | base-p7008 | 23502 | 22953 | -1.64% | -4.63% to +0.62% | -4.60% | -0.66% | +0.00% | -5.39% |
| 81 | 29 | base-p16960 | base-p6256 | 23774 | 23790 | +0.22% | -2.34% to +1.50% | +3.79% | -0.84% | +0.01% | +3.07% |
| 84 | 50 | base-p32528 | base-p34240 | 23357 | 23233 | -0.11% | -1.98% to +2.43% | -0.14% | -0.09% | -0.03% | +2.21% |
| 85 | 31 | base-p1504 | base-p20528 | 23225 | 23096 | -0.73% | -0.83% to -0.41% | -0.57% | -0.85% | -0.00% | +2.15% |
| 88 | 22 | base-p15888 | base-p11408 | 23344 | 23326 | +0.00% | -3.92% to +0.64% | -2.74% | +0.76% | -0.01% | -2.32% |
| 89 | 18 | base-p5904 | base-p17280 | 23656 | 23934 | +0.60% | +0.47% to +1.88% | -0.07% | +0.87% | +0.01% | +0.49% |
| 92 | 25 | base-p11072 | base-p16224 | 23123 | 23244 | +0.15% | -3.71% to +3.72% | -4.25% | +1.65% | +0.00% | +0.22% |
| 93 | 28 | base-p6320 | base-p16928 | 23390 | 23831 | +1.72% | -0.73% to +3.97% | +2.99% | +0.90% | +0.01% | +2.50% |
| 96 | 32 | base-p16304 | base-p12080 | 23754 | 23455 | -0.64% | -2.51% to +1.63% | +0.42% | -1.15% | -0.02% | -0.08% |
| 97 | 44 | base-p38064 | base-p25440 | 23138 | 23501 | +1.57% | -1.51% to +9.67% | +4.92% | +0.51% | -0.00% | +1.97% |
| 100 | 10 | base-p30992 | base-p33184 | 23597 | 23092 | -2.15% | -3.76% to -1.21% | -0.45% | -2.67% | +0.03% | -1.79% |
| 101 | 33 | base-p26944 | base-p39424 | 23490 | 23148 | -1.46% | -2.62% to +1.81% | -0.70% | -1.58% | -0.00% | -0.40% |
| 104 | 43 | base-p27360 | base-p37920 | 23508 | 23667 | +0.46% | -1.18% to +2.82% | +2.21% | -0.10% | -0.00% | +7.83% |
| 105 | 52 | base-p12976 | base-p16256 | 23405 | 23970 | +2.32% | +0.81% to +3.92% | +5.69% | +0.77% | +0.01% | +7.21% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.03% | +0.41% | -0.20% | -2.97% to +3.51% | -0.03% | +0.20% | -0.41% |
| cycles, user | +0.17% | +0.86% | -0.17% | -5.57% to +6.28% | -0.14% | +0.19% | -0.85% |
| cycles, kernel | -0.25% | +0.21% | -0.41% | -2.88% to +4.67% | +0.26% | +0.41% | -0.21% |
| instructions, user | +0.12% | +0.12% | +0.12% | +0.09% to +0.16% | -0.12% | -0.12% | -0.12% |
| L1 instruction-cache misses, user | +0.64% | +1.14% | -0.05% | -6.46% to +7.56% | -0.64% | +0.09% | -1.13% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 15 | base-p10720 | head-p10720 | 23512 | 23640 | +0.78% | -0.51% to +1.95% | +2.22% | +0.22% | +0.11% | +1.93% |
| 3 | 21 | base-p1088 | head-p1088 | 23438 | 23117 | -0.82% | -3.38% to +1.84% | -4.11% | -0.45% | +0.12% | -1.40% |
| 6 | 30 | base-p31760 | head-p31760 | 23200 | 24064 | +3.51% | +0.84% to +21.01% | +1.04% | +4.67% | +0.12% | +6.54% |
| 7 | 6 | base-p21008 | head-p21008 | 23467 | 23425 | -0.20% | -0.27% to +1.64% | -0.01% | -0.25% | +0.13% | +6.57% |
| 10 | 40 | base-p32176 | head-p32176 | 23351 | 23409 | +0.25% | -2.05% to +0.96% | +1.89% | -0.52% | +0.12% | +4.78% |
| 11 | 37 | base-p32832 | head-p32832 | 23623 | 23533 | -0.09% | -1.34% to +0.74% | -1.33% | +0.21% | +0.12% | -3.26% |
| 14 | 45 | base-p11840 | head-p11840 | 23492 | 23825 | +0.93% | -0.20% to +4.59% | +1.07% | +1.64% | +0.12% | +0.67% |
| 15 | 34 | base-p37648 | head-p37648 | 23476 | 23252 | -0.93% | -2.15% to +0.50% | -0.09% | -1.02% | +0.14% | +0.64% |
| 18 | 36 | base-p22192 | head-p22192 | 23522 | 23727 | +0.87% | +0.08% to +1.44% | +0.09% | +0.91% | +0.12% | +0.76% |
| 19 | 11 | base-p736 | head-p736 | 23672 | 23780 | +1.23% | -2.20% to +3.37% | +0.97% | +1.22% | +0.12% | +3.85% |
| 22 | 38 | base-p6672 | head-p6672 | 23659 | 24011 | +0.99% | -0.27% to +3.28% | +6.28% | -0.66% | +0.12% | +3.18% |
| 23 | 20 | base-p31408 | head-p31408 | 23511 | 23838 | +1.09% | +0.02% to +4.25% | +4.66% | -0.47% | +0.11% | +5.49% |
| 26 | 17 | base-p36160 | head-p36160 | 23691 | 23853 | +0.77% | -0.27% to +1.29% | +2.95% | -0.41% | +0.12% | +1.77% |
| 27 | 51 | base-p2272 | head-p2272 | 23550 | 23661 | +0.05% | -1.09% to +3.23% | -0.17% | -0.07% | +0.13% | -0.05% |
| 30 | 19 | base-p16608 | head-p16608 | 23980 | 23553 | -1.96% | -8.49% to +0.95% | +0.86% | -2.88% | +0.11% | -1.00% |
| 31 | 3 | base-p25824 | head-p25824 | 23639 | 24049 | +1.04% | -0.53% to +5.94% | +3.28% | +0.77% | +0.12% | -1.41% |
| 34 | 42 | base-p12560 | head-p12560 | 23733 | 23624 | -0.49% | -0.64% to +0.01% | +0.02% | -0.52% | +0.12% | -0.79% |
| 35 | 53 | base-p27712 | head-p27712 | 23329 | 23574 | +0.57% | -1.58% to +2.75% | -0.62% | +1.23% | +0.12% | +0.90% |
| 38 | 7 | base-p35808 | head-p35808 | 23793 | 23643 | -0.87% | -2.37% to +1.59% | -2.30% | -0.28% | +0.12% | -0.31% |
| 39 | 12 | base-p15536 | head-p15536 | 23766 | 23495 | -0.19% | -2.99% to +1.78% | -0.29% | +0.45% | +0.14% | +1.93% |
| 42 | 14 | base-p36880 | head-p36880 | 23610 | 23648 | +0.52% | -5.25% to +3.27% | -0.67% | +0.49% | +0.12% | +1.16% |
| 43 | 35 | base-p11488 | head-p11488 | 23660 | 23580 | -0.57% | -1.60% to +2.55% | -0.68% | -1.05% | +0.16% | -2.31% |
| 46 | 13 | base-p26176 | head-p26176 | 23431 | 23156 | -2.05% | -2.13% to +1.56% | -2.39% | -1.40% | +0.12% | -0.58% |
| 47 | 27 | base-p36576 | head-p36576 | 23466 | 23568 | +0.41% | -2.27% to +1.64% | -0.97% | +0.86% | +0.14% | -1.56% |
| 50 | 16 | base-p21424 | head-p21424 | 23600 | 23084 | -2.10% | -3.36% to -0.33% | -3.73% | -1.66% | +0.14% | -2.39% |
| 51 | 24 | base-p37296 | head-p37296 | 23296 | 23296 | -0.65% | -2.07% to +1.31% | -0.02% | -0.60% | +0.13% | +1.36% |
| 54 | 48 | base-p7088 | head-p7088 | 23813 | 23456 | -1.09% | -2.70% to +0.08% | -5.57% | -0.62% | +0.11% | -6.46% |
| 55 | 26 | base-p21776 | head-p21776 | 23553 | 23290 | -0.41% | -3.11% to +0.63% | -0.72% | -0.30% | +0.10% | +2.00% |
| 58 | 23 | base-p26592 | head-p26592 | 23993 | 24016 | -0.17% | -1.26% to +0.63% | +0.17% | -0.28% | +0.12% | +0.53% |
| 59 | 41 | base-p1856 | head-p1856 | 23781 | 23685 | -0.56% | -2.32% to +2.45% | +0.58% | -0.93% | +0.09% | +0.65% |
| 62 | 49 | base-p17728 | head-p17728 | 23703 | 23713 | -1.10% | -13.35% to +0.48% | -2.11% | -1.04% | +0.12% | +0.53% |
| 63 | 8 | base-p5552 | head-p5552 | 23826 | 23827 | -0.73% | -3.40% to +2.99% | -4.44% | +1.25% | +0.13% | -6.03% |
| 66 | 5 | base-p10304 | head-p10304 | 23317 | 23591 | +0.40% | -1.77% to +2.60% | +1.83% | +0.07% | +0.12% | +3.22% |
| 67 | 46 | base-p22544 | head-p22544 | 23680 | 23538 | -0.39% | -2.34% to +1.17% | +0.21% | -0.58% | +0.12% | -0.65% |
| 70 | 4 | base-p40624 | head-p40624 | 23597 | 24103 | +2.34% | -2.75% to +4.32% | +3.34% | +1.72% | +0.12% | +2.77% |
| 71 | 47 | base-p33248 | head-p33248 | 23505 | 23802 | +0.59% | -11.44% to +2.35% | +3.18% | -0.30% | +0.12% | +0.35% |
| 74 | 2 | base-p15120 | head-p15120 | 23722 | 23874 | +0.03% | -1.01% to +1.80% | +0.24% | -0.16% | +0.12% | -0.45% |
| 75 | 1 | base-p320 | head-p320 | 23851 | 23418 | -1.61% | -2.92% to +0.54% | +1.86% | -2.37% | +0.12% | +1.10% |
| 78 | 39 | base-p17376 | head-p17376 | 23826 | 23560 | -0.89% | -2.73% to +1.18% | -3.63% | +0.38% | +0.14% | -2.36% |
| 79 | 9 | base-p20288 | head-p20288 | 23859 | 23150 | -2.97% | -5.89% to +3.33% | -3.02% | -2.44% | +0.12% | -6.11% |
| 82 | 29 | base-p16960 | head-p16960 | 23189 | 23615 | +1.94% | -1.13% to +2.87% | +2.61% | +2.11% | +0.12% | +2.47% |
| 83 | 50 | base-p32528 | head-p32528 | 23728 | 23566 | +0.11% | -2.40% to +2.50% | -1.40% | +0.77% | +0.11% | -0.31% |
| 86 | 31 | base-p1504 | head-p1504 | 23439 | 23429 | +0.08% | -0.96% to +0.37% | +3.46% | -1.02% | +0.12% | +1.52% |
| 87 | 22 | base-p15888 | head-p15888 | 23374 | 23463 | +0.42% | +0.20% to +1.51% | +1.73% | +0.17% | +0.12% | +0.10% |
| 90 | 18 | base-p5904 | head-p5904 | 23102 | 23620 | +2.21% | +0.29% to +3.36% | +2.90% | +2.00% | +0.12% | +1.14% |
| 91 | 25 | base-p11072 | head-p11072 | 23605 | 23265 | -2.20% | -3.22% to -0.89% | -3.48% | -1.85% | +0.12% | -3.66% |
| 94 | 28 | base-p6320 | head-p6320 | 23544 | 23878 | +1.30% | -1.25% to +6.45% | +3.43% | +0.68% | +0.13% | +0.01% |
| 95 | 32 | base-p16304 | head-p16304 | 23619 | 23582 | -0.40% | -18.46% to +0.26% | -1.37% | -0.19% | +0.12% | -0.16% |
| 98 | 44 | base-p38064 | head-p38064 | 23326 | 23440 | -0.11% | -1.22% to +2.92% | +0.80% | -0.30% | +0.12% | +1.60% |
| 99 | 10 | base-p30992 | head-p30992 | 23176 | 23354 | +0.88% | +0.30% to +1.14% | +0.71% | +0.71% | +0.12% | +2.43% |
| 102 | 33 | base-p26944 | head-p26944 | 23563 | 23697 | +1.21% | -0.85% to +2.40% | -0.44% | +1.63% | +0.12% | -3.77% |
| 103 | 43 | base-p27360 | head-p27360 | 23614 | 23508 | -0.00% | -2.29% to +1.26% | +1.06% | -0.57% | +0.12% | +7.56% |
| 106 | 52 | base-p12976 | head-p12976 | 23336 | 23737 | +1.72% | -0.01% to +2.14% | +3.12% | +0.80% | +0.12% | +2.71% |

## Code aligned beyond 16 bytes

`base`: 4121 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3817), 0 aligned beyond 16 bytes.

`head`: 4127 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3823), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

