# json-size-per-thread-3: `rowsmix` across placements, the gated run

Run sealed-v2-54834643-f54e-4999-a87e-1a2ecaaa8d5a, plan sha256 3f760f71f141a38168a176d707a099e47b3eff697742f9109400dd7f799e0549, inputs sha256 f52b4451c11eb25032ef56f598c6a86d526ac0f5d78fd4007dd972044e5303b4 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 27d9fe5a400c08e4c307b83f569ae6062095c182, head 06c473435b0e12ed6289a3312b7d4f66af574ff4; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121715. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 8964d82dc35d0643a89bc04d32e2091deaf1ada3079b1d67f6132103178fb064, and link-orders.txt).

The workload as the plan declares it: GET /api/rows-mix, the derived ToJson rows of /api/rows by a fixed sequence of the worker's answers, the same in every binary: 50 rows for its first eight, then 10 to 100 rows, stepping by 37 rows an answer, on one per-core worker: the size rule on mixed sizes. Replaces json-size-per-thread-2's two-worker rowsmix, whose reading was incomplete because in three placements one worker served no request in a turn.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-rowsmix, as recorded | 53 of 53 | +0.26% | +0.78% | -0.31% | |
| aa-rowsmix, labels swapped | | -0.24% | +0.33% | -0.77% | A/A: **resolved** |
| change-rowsmix | 53 of 53 | -0.84% | -0.29% | -1.34% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.91% to +2.98% (standard deviation 1.65%); the change's: -4.22% to +2.67%.

- The margin, `rowsmix`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.6e-1, p 0.298; Spearman's correlation with run order rho -6.9e-2, p 0.626; zero inside -0.31% to +0.78%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.65%; Shapiro-Wilk p 0.295, Anderson-Darling p 0.603; models kept: normal and smoothed
- +2% of total cycles is +4.52% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 41 of 53 (resolution: 41; margin: 41) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 41 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 35 | yes | no |
| Change: margin | 33rd value `< 0.02` | 35 | yes | no |

## aa-rowsmix: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.26% | +0.78% | -0.31% | -4.91% to +2.98% | -0.24% | +0.33% | -0.77% |
| cycles, user | +0.58% | +1.38% | -0.96% | -6.21% to +6.56% | -0.57% | +0.98% | -1.36% |
| cycles, kernel | -0.06% | +0.17% | -0.41% | -3.03% to +1.91% | +0.07% | +0.42% | -0.17% |
| instructions, user | +0.00% | +0.00% | +0.00% | -0.00% to +0.00% | -0.00% | -0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.26% | +1.09% | -1.38% | -9.26% to +9.13% | +0.26% | +1.44% | -1.08% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 15 | base-p10720 | base-p12528 | 40529 | 41179 | +1.50% | +0.39% to +3.60% | +3.09% | +0.18% | +0.00% | -3.34% |
| 4 | 5 | base-p10304 | base-p12880 | 41537 | 41648 | -0.76% | -4.87% to +5.52% | -1.47% | -0.18% | -0.00% | +0.37% |
| 5 | 48 | base-p7088 | base-p19312 | 40291 | 40556 | +1.19% | -0.12% to +3.02% | +2.92% | -0.13% | +0.00% | +7.92% |
| 8 | 26 | base-p21776 | base-p1440 | 40977 | 39757 | -2.84% | -3.60% to -2.34% | -5.29% | -1.42% | -0.00% | -3.40% |
| 9 | 39 | base-p17376 | base-p7248 | 40293 | 39800 | -1.42% | -3.47% to +6.88% | -1.15% | -1.10% | -0.00% | -5.85% |
| 12 | 19 | base-p16608 | base-p6592 | 40106 | 40012 | +0.32% | -0.36% to +3.44% | +0.04% | +0.62% | -0.00% | -4.64% |
| 13 | 52 | base-p12976 | base-p16256 | 41223 | 40623 | -1.07% | -6.03% to +2.72% | -2.47% | -0.03% | -0.00% | -1.24% |
| 16 | 2 | base-p15120 | base-p12160 | 40042 | 40103 | +0.01% | -0.39% to +0.36% | +1.69% | -0.80% | +0.00% | -3.81% |
| 17 | 12 | base-p15536 | base-p11808 | 40087 | 40112 | +0.06% | -10.97% to +7.50% | -0.96% | +0.87% | -0.00% | -1.36% |
| 20 | 44 | base-p38064 | base-p25440 | 40106 | 41090 | +2.03% | +0.63% to +5.83% | +4.74% | +0.07% | +0.00% | +6.44% |
| 21 | 20 | base-p31408 | base-p32768 | 40251 | 39748 | -1.11% | -2.58% to +1.20% | -1.66% | -0.50% | +0.00% | -2.14% |
| 24 | 46 | base-p22544 | base-p3376 | 40194 | 40555 | +0.97% | -0.53% to +1.45% | +0.96% | +0.72% | -0.00% | -4.13% |
| 25 | 23 | base-p26592 | base-p37584 | 39923 | 40886 | +2.72% | -0.42% to +4.54% | +3.73% | +1.91% | -0.00% | +4.63% |
| 28 | 27 | base-p36576 | base-p31712 | 40715 | 40473 | -0.31% | -2.56% to +1.38% | -1.54% | +0.65% | -0.00% | +2.74% |
| 29 | 17 | base-p36160 | base-p32064 | 40051 | 41271 | +2.98% | +1.91% to +3.98% | +5.66% | +1.23% | +0.00% | +1.19% |
| 32 | 22 | base-p15888 | base-p11408 | 40519 | 40665 | +0.38% | -0.94% to +2.84% | +0.94% | -0.06% | +0.00% | +2.56% |
| 33 | 7 | base-p35808 | base-p32464 | 40474 | 40359 | +0.06% | -4.20% to +1.49% | +0.58% | -0.41% | +0.00% | -3.61% |
| 36 | 30 | base-p31760 | base-p36528 | 40849 | 40934 | +0.06% | -0.41% to +2.32% | +0.18% | +0.86% | +0.00% | -9.26% |
| 37 | 11 | base-p736 | base-p22496 | 40092 | 40832 | +2.40% | +0.55% to +8.00% | +3.27% | +1.73% | +0.00% | +1.80% |
| 40 | 28 | base-p6320 | base-p16928 | 41274 | 40509 | -1.02% | -2.83% to -0.88% | -4.64% | +0.64% | -0.00% | -5.61% |
| 41 | 33 | base-p26944 | base-p39424 | 39738 | 40139 | +0.78% | +0.06% to +2.44% | +3.03% | -0.86% | +0.00% | -3.84% |
| 44 | 1 | base-p320 | base-p22848 | 40397 | 41255 | +1.63% | +1.38% to +2.74% | +3.67% | -0.18% | +0.00% | +0.20% |
| 45 | 3 | base-p25824 | base-p38336 | 41909 | 41260 | -0.83% | -3.05% to -0.03% | -1.38% | -0.92% | +0.00% | -1.38% |
| 48 | 50 | base-p32528 | base-p34240 | 40770 | 39927 | -2.03% | -2.82% to -1.09% | -3.22% | -1.10% | -0.00% | -1.89% |
| 49 | 47 | base-p33248 | base-p31856 | 40254 | 41447 | +2.29% | -0.67% to +4.89% | +6.56% | -0.57% | +0.00% | +3.17% |
| 52 | 9 | base-p20288 | base-p7008 | 41012 | 40341 | -1.15% | -3.42% to +4.16% | -2.03% | -0.44% | -0.00% | -3.81% |
| 53 | 40 | base-p32176 | base-p35664 | 40407 | 40585 | +0.47% | -5.12% to +2.88% | +1.51% | -0.32% | -0.00% | +1.12% |
| 56 | 21 | base-p1088 | base-p22096 | 39990 | 40545 | +1.25% | -0.83% to +2.51% | +2.26% | +1.17% | +0.00% | -2.01% |
| 57 | 8 | base-p5552 | base-p17680 | 39876 | 40738 | +2.11% | -1.43% to +3.18% | +6.12% | -0.63% | +0.00% | +9.13% |
| 60 | 29 | base-p16960 | base-p6256 | 40647 | 41721 | +2.64% | +1.76% to +3.95% | +2.65% | +1.67% | +0.00% | +2.65% |
| 61 | 51 | base-p2272 | base-p21632 | 41000 | 39947 | -1.90% | -3.91% to +1.48% | -3.41% | -0.69% | +0.00% | +0.10% |
| 64 | 49 | base-p17728 | base-p5696 | 40371 | 40735 | +1.01% | -1.50% to +5.03% | +1.33% | +0.75% | +0.00% | -8.11% |
| 65 | 43 | base-p27360 | base-p37920 | 40817 | 40337 | -0.92% | -5.36% to +1.05% | -0.93% | -1.56% | +0.00% | +1.68% |
| 68 | 45 | base-p11840 | base-p12848 | 40278 | 40758 | +1.01% | +0.45% to +1.81% | +2.03% | +0.28% | +0.00% | +3.03% |
| 69 | 42 | base-p12560 | base-p9504 | 40150 | 40214 | +0.16% | -10.91% to +3.82% | +0.33% | +0.02% | +0.00% | -1.33% |
| 72 | 25 | base-p11072 | base-p16224 | 41418 | 40696 | -1.97% | -2.82% to -0.73% | -3.54% | -0.45% | -0.00% | +1.09% |
| 73 | 32 | base-p16304 | base-p12080 | 40354 | 41225 | +2.51% | +0.83% to +3.84% | +3.52% | +1.30% | -0.00% | +6.94% |
| 76 | 13 | base-p26176 | base-p38000 | 41296 | 40568 | -1.58% | -2.69% to +0.25% | -2.71% | -0.66% | -0.00% | -0.26% |
| 77 | 10 | base-p30992 | base-p33184 | 41248 | 40267 | -1.53% | -4.52% to -0.89% | -2.49% | -0.94% | -0.00% | -7.30% |
| 80 | 16 | base-p21424 | base-p1840 | 40373 | 41054 | +1.59% | +1.33% to +5.07% | +2.21% | +1.88% | +0.00% | +0.49% |
| 81 | 53 | base-p27712 | base-p40592 | 42658 | 40341 | -4.91% | -13.73% to -0.93% | -6.21% | -2.92% | -0.00% | -3.04% |
| 84 | 24 | base-p37296 | base-p26896 | 41620 | 40906 | -1.09% | -2.66% to -0.22% | -1.59% | -0.81% | +0.00% | +1.08% |
| 85 | 41 | base-p1856 | base-p23072 | 40512 | 40990 | +0.55% | -0.53% to +5.17% | +0.75% | +0.79% | +0.00% | +3.80% |
| 88 | 34 | base-p37648 | base-p27008 | 39810 | 40543 | +2.22% | +0.72% to +6.41% | +4.94% | +0.12% | +0.00% | +6.16% |
| 89 | 36 | base-p22192 | base-p832 | 40264 | 40584 | +0.26% | -5.69% to +3.09% | -0.60% | +0.42% | +0.00% | -3.97% |
| 92 | 18 | base-p5904 | base-p17280 | 41756 | 40405 | -2.65% | -7.28% to -0.53% | -2.47% | -3.03% | +0.00% | -3.31% |
| 93 | 35 | base-p11488 | base-p14400 | 40729 | 40313 | -0.44% | -3.48% to -0.06% | -1.46% | +0.17% | +0.00% | +1.22% |
| 96 | 37 | base-p32832 | base-p29200 | 40261 | 40733 | +1.17% | -0.51% to +1.56% | +1.73% | +0.49% | +0.00% | +4.26% |
| 97 | 4 | base-p40624 | base-p27648 | 40613 | 40805 | +1.02% | -0.83% to +2.57% | +1.06% | +0.83% | +0.00% | +2.60% |
| 100 | 38 | base-p6672 | base-p16656 | 40726 | 40868 | +0.35% | -0.32% to +3.07% | +1.38% | -0.46% | +0.00% | -1.05% |
| 101 | 6 | base-p21008 | base-p2192 | 40076 | 40504 | +1.07% | -0.68% to +1.83% | +1.41% | +0.13% | +0.00% | -1.61% |
| 104 | 14 | base-p36880 | base-p27312 | 41145 | 40365 | -1.90% | -3.72% to +2.54% | -3.49% | -0.62% | -0.00% | +1.28% |
| 105 | 31 | base-p1504 | base-p20528 | 40912 | 40191 | -0.76% | -4.62% to +10.49% | -1.50% | -0.18% | -0.00% | -0.54% |

## change-rowsmix: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.84% | -0.29% | -1.34% | -4.22% to +2.67% | +0.84% | +1.36% | +0.29% |
| cycles, user | -1.72% | -1.19% | -2.11% | -7.91% to +3.74% | +1.78% | +2.16% | +1.22% |
| cycles, kernel | -0.32% | -0.06% | -0.55% | -2.25% to +2.17% | +0.33% | +0.55% | +0.10% |
| instructions, user | -0.55% | -0.55% | -0.55% | -0.55% to -0.54% | +0.55% | +0.55% | +0.55% |
| L1 instruction-cache misses, user | -1.32% | -0.94% | -1.91% | -8.37% to +7.15% | +1.34% | +1.96% | +0.98% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 15 | base-p10720 | head-p10720 | 40863 | 40361 | -1.38% | -3.50% to -0.08% | -2.67% | -0.47% | -0.55% | -1.85% |
| 3 | 5 | base-p10304 | head-p10304 | 40577 | 40367 | -0.29% | -2.14% to +0.41% | -1.09% | +0.30% | -0.55% | -1.23% |
| 6 | 48 | base-p7088 | head-p7088 | 40133 | 40362 | -0.25% | -2.41% to +2.84% | -1.35% | +0.62% | -0.55% | -1.74% |
| 7 | 26 | base-p21776 | head-p21776 | 40994 | 39918 | -3.02% | -4.90% to +0.45% | -5.76% | -0.83% | -0.55% | -0.94% |
| 10 | 39 | base-p17376 | head-p17376 | 39841 | 40547 | +0.95% | -1.77% to +4.63% | +2.35% | -0.06% | -0.55% | -1.91% |
| 11 | 19 | base-p16608 | head-p16608 | 41040 | 40306 | -1.73% | -2.36% to +0.16% | -1.53% | -1.46% | -0.55% | -2.90% |
| 14 | 52 | base-p12976 | head-p12976 | 40584 | 40115 | -0.84% | -2.20% to +0.39% | -1.26% | -0.49% | -0.55% | +0.74% |
| 15 | 2 | base-p15120 | head-p15120 | 40105 | 40233 | +0.85% | +0.08% to +2.33% | +1.02% | +0.80% | -0.55% | +0.33% |
| 18 | 12 | base-p15536 | head-p15536 | 40354 | 39955 | -0.62% | -1.40% to +0.17% | -0.26% | -1.05% | -0.55% | +0.62% |
| 19 | 44 | base-p38064 | head-p38064 | 39510 | 40412 | +2.21% | +1.48% to +3.52% | +3.00% | +1.37% | -0.55% | -2.72% |
| 22 | 20 | base-p31408 | head-p31408 | 41081 | 39582 | -3.57% | -6.59% to +2.91% | -4.73% | -2.25% | -0.55% | -3.69% |
| 23 | 46 | base-p22544 | head-p22544 | 40046 | 39659 | -1.24% | -1.40% to -0.52% | -1.79% | -0.68% | -0.55% | -2.59% |
| 26 | 23 | base-p26592 | head-p26592 | 40846 | 40232 | -1.60% | -2.70% to +0.60% | -2.85% | -0.32% | -0.55% | +0.22% |
| 27 | 27 | base-p36576 | head-p36576 | 41096 | 40475 | -2.03% | -3.39% to -1.15% | -3.15% | -1.26% | -0.55% | -1.44% |
| 30 | 17 | base-p36160 | head-p36160 | 40720 | 39941 | -2.35% | -5.03% to +1.31% | -3.63% | -0.89% | -0.55% | -1.55% |
| 31 | 22 | base-p15888 | head-p15888 | 40356 | 39551 | -1.40% | -2.48% to -0.94% | -2.81% | -0.31% | -0.55% | -7.92% |
| 34 | 7 | base-p35808 | head-p35808 | 41063 | 41089 | +0.06% | -3.12% to +3.57% | -1.19% | +1.05% | -0.55% | +1.12% |
| 35 | 30 | base-p31760 | head-p31760 | 41038 | 40921 | -1.38% | -1.86% to +9.95% | -1.82% | -0.66% | -0.55% | -0.56% |
| 38 | 11 | base-p736 | head-p736 | 40383 | 39478 | -2.25% | -5.23% to -0.06% | -2.76% | -1.85% | -0.55% | +0.04% |
| 39 | 28 | base-p6320 | head-p6320 | 41212 | 40623 | -1.43% | -2.32% to -0.63% | -1.93% | -1.33% | -0.55% | -0.52% |
| 42 | 33 | base-p26944 | head-p26944 | 40155 | 40795 | +1.53% | +0.33% to +3.38% | +3.74% | +0.16% | -0.55% | +2.08% |
| 43 | 1 | base-p320 | head-p320 | 40090 | 40272 | +0.46% | -0.79% to +1.10% | +1.62% | -0.46% | -0.55% | -4.65% |
| 46 | 3 | base-p25824 | head-p25824 | 41318 | 40408 | -2.20% | -3.52% to +2.54% | -3.24% | -1.37% | -0.55% | -3.23% |
| 47 | 50 | base-p32528 | head-p32528 | 40838 | 40743 | -0.75% | -2.49% to +1.63% | -1.75% | +0.08% | -0.55% | -3.12% |
| 50 | 47 | base-p33248 | head-p33248 | 40498 | 39722 | -1.34% | -3.32% to +0.01% | -1.38% | -1.31% | -0.55% | -0.97% |
| 51 | 9 | base-p20288 | head-p20288 | 41527 | 40523 | -1.75% | -3.20% to +2.43% | -2.30% | -1.22% | -0.55% | -0.96% |
| 54 | 40 | base-p32176 | head-p32176 | 40082 | 40859 | +1.32% | +0.31% to +10.95% | +1.03% | +1.73% | -0.55% | -0.01% |
| 55 | 21 | base-p1088 | head-p1088 | 40211 | 40403 | +0.47% | -0.51% to +1.72% | -0.54% | +1.28% | -0.55% | -2.71% |
| 58 | 8 | base-p5552 | head-p5552 | 40071 | 39893 | -0.46% | -5.73% to +1.22% | -1.96% | +0.18% | -0.55% | -2.79% |
| 59 | 29 | base-p16960 | head-p16960 | 40588 | 40634 | +0.03% | -1.05% to +0.93% | -0.13% | -0.32% | -0.55% | +0.16% |
| 62 | 51 | base-p2272 | head-p2272 | 40805 | 41744 | +2.67% | -0.55% to +5.56% | +3.54% | +1.96% | -0.55% | +0.08% |
| 63 | 49 | base-p17728 | head-p17728 | 40841 | 40333 | -1.93% | -9.89% to +1.99% | -2.41% | -0.80% | -0.55% | -1.32% |
| 66 | 43 | base-p27360 | head-p27360 | 39907 | 40338 | +1.06% | -0.84% to +7.13% | +1.62% | +0.84% | -0.55% | +0.98% |
| 67 | 45 | base-p11840 | head-p11840 | 40956 | 40678 | -1.09% | -8.80% to +1.43% | -1.72% | -0.57% | -0.55% | -0.39% |
| 70 | 42 | base-p12560 | head-p12560 | 40262 | 39757 | -1.05% | -1.82% to -0.12% | -2.33% | -0.03% | -0.55% | -2.35% |
| 71 | 25 | base-p11072 | head-p11072 | 41575 | 40794 | -1.90% | -2.57% to -0.77% | -2.45% | -1.47% | -0.55% | -0.94% |
| 74 | 32 | base-p16304 | head-p16304 | 41045 | 40312 | -1.53% | -2.78% to -0.89% | -2.55% | -0.42% | -0.55% | -4.82% |
| 75 | 13 | base-p26176 | head-p26176 | 41057 | 41172 | -0.93% | -4.05% to +2.88% | -2.13% | -0.08% | -0.55% | -3.79% |
| 78 | 10 | base-p30992 | head-p30992 | 41234 | 40061 | -1.85% | -3.67% to -0.45% | -3.18% | -0.66% | -0.55% | -4.43% |
| 79 | 16 | base-p21424 | head-p21424 | 40350 | 39742 | -1.18% | -2.39% to +0.65% | -2.18% | -0.55% | -0.55% | -8.37% |
| 82 | 53 | base-p27712 | head-p27712 | 42013 | 40215 | -4.22% | -6.88% to -1.85% | -7.91% | -1.47% | -0.55% | -4.44% |
| 83 | 24 | base-p37296 | head-p37296 | 41142 | 39772 | -3.33% | -10.52% to +0.71% | -6.17% | -1.06% | -0.55% | -1.20% |
| 86 | 41 | base-p1856 | head-p1856 | 40408 | 41003 | +0.86% | -1.26% to +7.72% | +1.53% | +0.33% | -0.54% | +7.15% |
| 87 | 34 | base-p37648 | head-p37648 | 40126 | 40784 | +1.38% | +0.31% to +2.99% | +2.59% | +0.11% | -0.55% | -0.72% |
| 90 | 36 | base-p22192 | head-p22192 | 40500 | 39976 | -0.72% | -2.96% to +2.14% | -2.11% | -0.43% | -0.55% | -1.34% |
| 91 | 18 | base-p5904 | head-p5904 | 40504 | 41094 | +0.96% | +0.01% to +2.25% | +3.03% | -0.31% | -0.54% | -3.71% |
| 94 | 35 | base-p11488 | head-p11488 | 41212 | 41457 | +0.24% | -0.35% to +2.93% | -0.18% | +0.77% | -0.55% | -5.20% |
| 95 | 37 | base-p32832 | head-p32832 | 40719 | 40073 | -1.71% | -7.79% to -0.04% | -2.48% | -1.28% | -0.55% | -3.89% |
| 98 | 4 | base-p40624 | head-p40624 | 40316 | 40687 | +0.95% | -0.63% to +2.51% | -0.50% | +2.17% | -0.55% | -1.19% |
| 99 | 38 | base-p6672 | head-p6672 | 40641 | 40678 | +0.73% | -2.45% to +2.03% | +0.85% | +0.20% | -0.55% | -0.30% |
| 102 | 6 | base-p21008 | head-p21008 | 40388 | 40623 | +1.12% | -0.46% to +2.64% | +1.64% | +1.23% | -0.55% | -0.25% |
| 103 | 14 | base-p36880 | head-p36880 | 40781 | 40608 | -0.15% | -1.21% to +1.07% | -1.68% | +0.17% | -0.55% | -2.30% |
| 106 | 31 | base-p1504 | head-p1504 | 40667 | 40546 | -0.50% | -0.86% to +2.18% | -0.52% | -0.30% | -0.55% | -0.46% |

## Code aligned beyond 16 bytes

`base`: 4253 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 47, 16: 3943), 0 aligned beyond 16 bytes.

`head`: 4253 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 47, 16: 3943), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

