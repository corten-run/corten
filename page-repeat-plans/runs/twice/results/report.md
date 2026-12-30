# page-repeat-twice: `twice` across placements, the gated run

Run sealed-v2-438bcc8f-dd19-4a25-8a66-83f80dd9a2d3, plan sha256 f64c04cc664465d380cc5f1b7dad403a87716426e98ba9ba7976d96b4b2ea23c, inputs sha256 a19a49b82029d42fd44ad7b4c27c6f962d7fac880179014a03348b22cd94050f (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base fed3278badde2d937edcc40121db2b298ed7909e, head 26bd4f91ebcf23887c4bba68662fea9559fa7737; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026123002. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 4312b680c517956087e510ec0384dc24ed0e5a6dc5f72d6b4fc4007730c44d73, and link-orders.txt).

The workload as the plan declares it: GET /twice with a browser's headers: the document of /same with a number in it, each number sent twice and never again. The head notes the first and compresses it, and compresses, copies and holds the second, so no request is served from what is held (kinds 3 and 5: no case of the counted kit has the copy). Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no Brotli.

Replay checked the original two-start GET mask proof.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-twice, as recorded | 53 of 53 | +0.10% | +0.51% | -0.16% | |
| aa-twice, labels swapped | | -0.09% | +0.16% | -0.51% | A/A: **resolved** |
| change-twice | 53 of 53 | +1.52% | +2.09% | +1.19% | **misses +2%** |

The A/A's lowest and highest placement median as recorded: -3.68% to +3.94% (standard deviation 1.53%); the change's: -2.82% to +4.66%.

- The margin, `twice`: **miss** (misses +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.3e-1, p 0.393; Spearman's correlation with run order rho 0.083, p 0.557; zero inside -0.16% to +0.51%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.53%; Shapiro-Wilk p 0.377, Anderson-Darling p 0.182; models kept: normal and smoothed
- +2% of total cycles is +2.67% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 48 of 53 (resolution: 40; margin: 48) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 35 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 40 | yes | no |
| Change: margin | 33rd value `< 0.02` | 48 | no | yes |

## aa-twice: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.10% | +0.51% | -0.16% | -3.68% to +3.94% | -0.09% | +0.16% | -0.51% |
| cycles, user | +0.14% | +0.51% | -0.37% | -4.95% to +4.89% | -0.13% | +0.37% | -0.51% |
| cycles, kernel | +0.15% | +0.24% | -0.09% | -1.21% to +1.90% | -0.15% | +0.09% | -0.23% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.04% to +0.06% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.22% | +0.78% | -1.28% | -6.72% to +7.86% | +0.23% | +1.37% | -0.78% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 9 | base-p20288 | base-p7008 | 122337 | 121887 | -0.80% | -2.13% to +2.27% | -0.80% | -0.55% | -0.00% | -3.64% |
| 4 | 15 | base-p10720 | base-p12528 | 119024 | 118655 | -0.21% | -0.56% to +1.72% | -0.37% | +0.34% | -0.00% | -0.38% |
| 5 | 23 | base-p26592 | base-p37584 | 121766 | 118978 | -2.07% | -3.10% to -1.06% | -2.54% | -0.20% | -0.02% | -3.56% |
| 8 | 27 | base-p36576 | base-p31712 | 119222 | 120771 | +1.33% | +0.12% to +1.61% | +0.88% | +1.61% | -0.01% | -1.98% |
| 9 | 48 | base-p7088 | base-p19312 | 120214 | 120590 | +0.47% | -1.76% to +1.44% | +0.73% | +0.00% | +0.01% | -2.36% |
| 12 | 50 | base-p32528 | base-p34240 | 120884 | 119170 | -0.94% | -1.67% to +0.42% | -1.16% | +0.15% | +0.00% | +5.29% |
| 13 | 7 | base-p35808 | base-p32464 | 122392 | 118688 | -3.68% | -4.79% to -1.51% | -4.95% | +1.01% | -0.00% | +1.28% |
| 16 | 29 | base-p16960 | base-p6256 | 118412 | 118956 | +0.51% | -2.20% to +1.60% | +0.77% | -0.22% | +0.03% | -2.54% |
| 17 | 52 | base-p12976 | base-p16256 | 120461 | 119744 | -0.01% | -3.28% to +3.93% | -0.09% | -0.53% | +0.01% | +4.04% |
| 20 | 33 | base-p26944 | base-p39424 | 119142 | 121261 | +1.99% | -0.13% to +3.52% | +2.74% | -0.64% | +0.03% | +4.64% |
| 21 | 1 | base-p320 | base-p22848 | 118636 | 121212 | +2.06% | +1.50% to +5.82% | +2.63% | +0.15% | -0.01% | +1.47% |
| 24 | 20 | base-p31408 | base-p32768 | 121527 | 119669 | -1.55% | -2.30% to +1.60% | -1.91% | -0.05% | -0.02% | +1.16% |
| 25 | 8 | base-p5552 | base-p17680 | 118254 | 119655 | +1.18% | -0.08% to +2.23% | +1.38% | +0.67% | -0.00% | -1.26% |
| 28 | 10 | base-p30992 | base-p33184 | 124212 | 119517 | -3.16% | -5.76% to -2.08% | -4.28% | +0.16% | +0.01% | +3.55% |
| 29 | 37 | base-p32832 | base-p29200 | 120020 | 121010 | +0.31% | -0.17% to +1.89% | +0.50% | -0.09% | +0.02% | +0.75% |
| 32 | 11 | base-p736 | base-p22496 | 121212 | 117264 | -2.73% | -3.54% to -1.96% | -3.46% | -0.63% | +0.01% | +0.78% |
| 33 | 30 | base-p31760 | base-p36528 | 120518 | 122343 | +0.63% | +0.53% to +3.54% | +1.34% | -0.66% | +0.02% | +7.22% |
| 36 | 39 | base-p17376 | base-p7248 | 120742 | 121404 | +0.55% | -4.26% to +2.46% | +0.51% | +0.67% | -0.01% | +1.57% |
| 37 | 19 | base-p16608 | base-p6592 | 120089 | 120778 | +0.86% | -1.66% to +1.62% | +0.75% | +0.43% | +0.00% | -1.47% |
| 40 | 13 | base-p26176 | base-p38000 | 121239 | 123762 | +1.94% | -0.86% to +5.31% | +2.72% | +1.14% | -0.01% | -1.65% |
| 41 | 4 | base-p40624 | base-p27648 | 121897 | 119428 | -2.08% | -2.70% to -1.10% | -2.38% | -1.17% | -0.02% | +4.18% |
| 44 | 51 | base-p2272 | base-p21632 | 120426 | 120111 | -0.89% | -1.81% to +3.62% | -0.58% | -1.21% | -0.03% | +6.02% |
| 45 | 3 | base-p25824 | base-p38336 | 121022 | 119869 | -0.89% | -4.65% to -0.25% | -1.17% | -0.62% | +0.01% | -3.45% |
| 48 | 47 | base-p33248 | base-p31856 | 120421 | 121428 | +0.80% | +0.55% to +3.19% | +1.23% | -0.12% | -0.00% | -0.35% |
| 49 | 6 | base-p21008 | base-p2192 | 121597 | 117885 | -3.50% | -4.55% to -1.95% | -4.10% | -1.06% | +0.00% | +1.31% |
| 52 | 42 | base-p12560 | base-p9504 | 121258 | 120529 | -0.45% | -3.26% to +0.59% | -0.52% | +0.24% | -0.01% | -1.46% |
| 53 | 18 | base-p5904 | base-p17280 | 118978 | 120167 | +0.04% | -1.15% to +2.14% | +0.14% | -0.22% | +0.00% | +5.07% |
| 56 | 53 | base-p27712 | base-p40592 | 118969 | 121381 | +1.68% | +1.51% to +10.41% | +2.20% | +0.47% | +0.05% | -1.42% |
| 57 | 44 | base-p38064 | base-p25440 | 120788 | 122278 | +1.15% | -0.00% to +1.65% | +0.70% | +1.90% | -0.01% | +4.04% |
| 60 | 49 | base-p17728 | base-p5696 | 121074 | 118614 | -2.29% | -2.82% to -0.49% | -2.98% | -0.52% | -0.01% | +3.35% |
| 61 | 2 | base-p15120 | base-p12160 | 120101 | 121279 | +1.40% | -2.00% to +2.39% | +2.03% | -0.89% | +0.01% | -3.99% |
| 64 | 14 | base-p36880 | base-p27312 | 121761 | 122221 | +0.65% | -2.79% to +23.43% | +0.35% | +1.55% | -0.00% | -3.11% |
| 65 | 22 | base-p15888 | base-p11408 | 117732 | 121100 | +2.53% | +2.17% to +4.69% | +3.08% | +1.78% | +0.00% | -1.41% |
| 68 | 26 | base-p21776 | base-p1440 | 121351 | 123100 | +0.74% | +0.32% to +2.30% | +1.16% | -0.47% | +0.04% | -2.97% |
| 69 | 46 | base-p22544 | base-p3376 | 119584 | 118475 | -1.34% | -6.03% to -0.73% | -1.86% | +0.21% | -0.02% | -2.58% |
| 72 | 34 | base-p37648 | base-p27008 | 118953 | 119055 | +0.10% | -1.74% to +1.39% | -0.42% | +1.60% | -0.01% | +1.39% |
| 73 | 16 | base-p21424 | base-p1840 | 121182 | 121055 | -0.52% | -3.96% to +0.66% | -1.00% | +0.99% | +0.00% | +0.49% |
| 76 | 38 | base-p6672 | base-p16656 | 116645 | 121263 | +3.94% | +3.30% to +4.28% | +4.89% | +0.36% | -0.01% | +4.93% |
| 77 | 32 | base-p16304 | base-p12080 | 122369 | 121910 | -0.86% | -1.06% to +2.06% | -0.61% | -0.48% | +0.06% | +7.86% |
| 80 | 41 | base-p1856 | base-p23072 | 120448 | 120642 | -0.06% | -1.19% to +0.39% | -0.28% | +0.06% | +0.01% | -1.28% |
| 81 | 28 | base-p6320 | base-p16928 | 119893 | 120448 | +0.64% | -0.72% to +1.07% | +0.91% | -0.81% | -0.00% | -1.05% |
| 84 | 31 | base-p1504 | base-p20528 | 121937 | 122470 | +0.68% | -0.99% to +1.32% | +0.56% | +1.14% | +0.01% | -4.47% |
| 85 | 17 | base-p36160 | base-p32064 | 118515 | 120022 | +0.34% | -0.64% to +2.41% | +0.22% | +1.22% | +0.03% | -0.51% |
| 88 | 36 | base-p22192 | base-p832 | 122271 | 122181 | -0.07% | -1.14% to +2.74% | +0.25% | -0.56% | -0.00% | -0.22% |
| 89 | 24 | base-p37296 | base-p26896 | 121457 | 121814 | +0.21% | -1.42% to +5.25% | +0.03% | +1.61% | -0.00% | +2.84% |
| 92 | 35 | base-p11488 | base-p14400 | 121758 | 121663 | -0.16% | -1.35% to +1.37% | -0.31% | +0.15% | -0.02% | +2.22% |
| 93 | 45 | base-p11840 | base-p12848 | 119844 | 121488 | +1.92% | +0.46% to +2.76% | +2.65% | +0.11% | -0.01% | -2.91% |
| 96 | 12 | base-p15536 | base-p11808 | 119970 | 119787 | -0.19% | -0.40% to +0.92% | -0.06% | +0.19% | +0.01% | +0.58% |
| 97 | 21 | base-p1088 | base-p22096 | 121046 | 119310 | -1.73% | -1.84% to -0.11% | -2.44% | +0.42% | -0.00% | -4.91% |
| 100 | 5 | base-p10304 | base-p12880 | 121162 | 121055 | -0.10% | -1.39% to +9.60% | -0.46% | +1.00% | +0.00% | +0.24% |
| 101 | 43 | base-p27360 | base-p37920 | 120669 | 120774 | +0.25% | -1.01% to +1.45% | +0.33% | -0.02% | +0.01% | -6.72% |
| 104 | 40 | base-p32176 | base-p35664 | 119663 | 118770 | -1.00% | -1.70% to +0.94% | -0.91% | -1.10% | +0.00% | -4.00% |
| 105 | 25 | base-p11072 | base-p16224 | 119722 | 120760 | +0.87% | -0.44% to +1.75% | +0.96% | +0.58% | -0.04% | +0.54% |

## change-twice: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +1.52% | +2.09% | +1.19% | -2.82% to +4.66% | -1.50% | -1.18% | -2.05% |
| cycles, user | +1.85% | +2.54% | +1.50% | -3.54% to +5.81% | -1.81% | -1.47% | -2.47% |
| cycles, kernel | +0.67% | +0.93% | +0.44% | -0.77% to +2.50% | -0.66% | -0.43% | -0.92% |
| instructions, user | +0.33% | +0.33% | +0.33% | +0.30% to +0.36% | -0.33% | -0.33% | -0.33% |
| L1 instruction-cache misses, user | +2.21% | +3.08% | +1.34% | -4.02% to +9.28% | -2.16% | -1.32% | -2.93% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 9 | base-p20288 | head-p20288 | 123181 | 123446 | +0.65% | -0.74% to +1.17% | +0.57% | +0.66% | +0.30% | -2.54% |
| 3 | 15 | base-p10720 | head-p10720 | 118616 | 123257 | +4.04% | +3.90% to +4.60% | +5.08% | +1.41% | +0.34% | +3.55% |
| 6 | 23 | base-p26592 | head-p26592 | 121436 | 122103 | +0.90% | -0.65% to +1.13% | +1.01% | +0.42% | +0.33% | +0.92% |
| 7 | 27 | base-p36576 | head-p36576 | 119269 | 123362 | +3.74% | +1.79% to +4.01% | +4.51% | +1.26% | +0.33% | +3.76% |
| 10 | 48 | base-p7088 | head-p7088 | 122672 | 122977 | +1.23% | -10.85% to +1.79% | +1.00% | +0.59% | +0.32% | +3.24% |
| 11 | 50 | base-p32528 | head-p32528 | 120778 | 120501 | -0.24% | -0.95% to +1.15% | -0.21% | +0.82% | +0.34% | +3.83% |
| 14 | 7 | base-p35808 | head-p35808 | 123039 | 122205 | -0.68% | -5.85% to +3.08% | -1.26% | +1.14% | +0.35% | +4.87% |
| 15 | 29 | base-p16960 | head-p16960 | 118676 | 121274 | +2.72% | +1.81% to +3.64% | +4.38% | -0.77% | +0.36% | +2.37% |
| 18 | 52 | base-p12976 | head-p12976 | 119997 | 122659 | +2.24% | +1.80% to +2.65% | +2.64% | +1.70% | +0.33% | +4.84% |
| 19 | 33 | base-p26944 | head-p26944 | 120731 | 119594 | -0.31% | -3.63% to +0.28% | -0.66% | +0.49% | +0.33% | -0.62% |
| 22 | 1 | base-p320 | head-p320 | 118525 | 123334 | +3.84% | +3.19% to +5.62% | +5.48% | -0.71% | +0.31% | +3.08% |
| 23 | 20 | base-p31408 | head-p31408 | 121660 | 122898 | +0.73% | -0.66% to +2.72% | +0.54% | +1.36% | +0.31% | +2.73% |
| 26 | 8 | base-p5552 | head-p5552 | 117621 | 121349 | +2.75% | +1.96% to +5.03% | +3.24% | +1.31% | +0.33% | +5.46% |
| 27 | 10 | base-p30992 | head-p30992 | 123421 | 123765 | +0.28% | -0.69% to +1.60% | +0.19% | +0.19% | +0.33% | +1.77% |
| 30 | 37 | base-p32832 | head-p32832 | 120358 | 124042 | +3.10% | +2.27% to +4.56% | +3.99% | +0.44% | +0.34% | -1.55% |
| 31 | 11 | base-p736 | head-p736 | 121596 | 123409 | +1.10% | +0.11% to +5.24% | +1.53% | -0.16% | +0.33% | +1.58% |
| 34 | 30 | base-p31760 | head-p31760 | 121359 | 122045 | +0.24% | -10.15% to +1.84% | +0.19% | +0.39% | +0.33% | -2.23% |
| 35 | 39 | base-p17376 | head-p17376 | 119617 | 121809 | +1.68% | +1.27% to +3.35% | +1.86% | +1.38% | +0.32% | +1.34% |
| 38 | 19 | base-p16608 | head-p16608 | 119427 | 124410 | +4.33% | +2.02% to +6.21% | +5.65% | +0.41% | +0.32% | +5.35% |
| 39 | 13 | base-p26176 | head-p26176 | 122443 | 124998 | +2.09% | -0.29% to +6.00% | +2.54% | +0.73% | +0.35% | +1.48% |
| 42 | 4 | base-p40624 | head-p40624 | 121404 | 123050 | +1.36% | +0.57% to +1.92% | +1.50% | +0.33% | +0.32% | +3.26% |
| 43 | 51 | base-p2272 | head-p2272 | 119760 | 121786 | +1.69% | +0.51% to +3.08% | +2.19% | +0.22% | +0.33% | +1.91% |
| 46 | 3 | base-p25824 | head-p25824 | 119926 | 122022 | +1.72% | +1.11% to +2.64% | +2.04% | +1.19% | +0.34% | -1.15% |
| 47 | 47 | base-p33248 | head-p33248 | 120353 | 120384 | +0.21% | -1.53% to +1.81% | +0.07% | +0.12% | +0.35% | +4.92% |
| 50 | 6 | base-p21008 | head-p21008 | 121499 | 121888 | +0.37% | -1.05% to +0.71% | +0.02% | +1.38% | +0.33% | -0.10% |
| 51 | 42 | base-p12560 | head-p12560 | 120779 | 125039 | +2.83% | +2.32% to +6.31% | +3.38% | +1.29% | +0.33% | +0.02% |
| 54 | 18 | base-p5904 | head-p5904 | 119474 | 120942 | +1.22% | +0.76% to +2.34% | +1.85% | +0.09% | +0.32% | +2.70% |
| 55 | 53 | base-p27712 | head-p27712 | 119370 | 123543 | +3.71% | +2.10% to +11.29% | +4.52% | +2.29% | +0.31% | +0.84% |
| 58 | 44 | base-p38064 | head-p38064 | 124115 | 124598 | +0.85% | +0.22% to +2.42% | +0.55% | +1.71% | +0.34% | +3.39% |
| 59 | 49 | base-p17728 | head-p17728 | 121045 | 123699 | +2.36% | -4.28% to +3.61% | +2.84% | +0.93% | +0.35% | +4.98% |
| 62 | 2 | base-p15120 | head-p15120 | 118775 | 120812 | +1.46% | +0.02% to +2.08% | +1.67% | +0.37% | +0.33% | +1.58% |
| 63 | 14 | base-p36880 | head-p36880 | 120356 | 123889 | +3.38% | +2.26% to +6.54% | +4.32% | +0.79% | +0.34% | -0.21% |
| 66 | 22 | base-p15888 | head-p15888 | 117942 | 123705 | +4.66% | +4.23% to +5.61% | +5.69% | +1.64% | +0.34% | -0.03% |
| 67 | 26 | base-p21776 | head-p21776 | 122173 | 121524 | -0.53% | -2.64% to +0.09% | -1.00% | +0.04% | +0.33% | +3.17% |
| 70 | 46 | base-p22544 | head-p22544 | 119802 | 120356 | +1.02% | -2.23% to +1.77% | +1.03% | +0.40% | +0.33% | +4.18% |
| 71 | 34 | base-p37648 | head-p37648 | 119299 | 121130 | +1.52% | -0.10% to +3.56% | +1.71% | +1.55% | +0.32% | +6.37% |
| 74 | 16 | base-p21424 | head-p21424 | 122494 | 119721 | -2.46% | -4.07% to +0.77% | -3.24% | -0.04% | +0.33% | -1.14% |
| 75 | 38 | base-p6672 | head-p6672 | 117791 | 122972 | +4.48% | +3.74% to +6.48% | +5.81% | +0.56% | +0.32% | +2.87% |
| 78 | 32 | base-p16304 | head-p16304 | 123653 | 123094 | +0.06% | -0.94% to +3.47% | +0.22% | +0.67% | +0.33% | +9.28% |
| 79 | 41 | base-p1856 | head-p1856 | 120120 | 122771 | +2.11% | -0.43% to +2.33% | +2.28% | +0.98% | +0.31% | +2.70% |
| 82 | 28 | base-p6320 | head-p6320 | 121319 | 123781 | +2.42% | -4.42% to +3.95% | +2.76% | +0.68% | +0.34% | -4.02% |
| 83 | 31 | base-p1504 | head-p1504 | 122874 | 122544 | -0.38% | -1.08% to +2.22% | -0.81% | +1.51% | +0.33% | -0.84% |
| 86 | 17 | base-p36160 | head-p36160 | 119513 | 124537 | +4.57% | +3.49% to +9.32% | +5.27% | +2.50% | +0.31% | +3.34% |
| 87 | 36 | base-p22192 | head-p22192 | 120105 | 124125 | +3.53% | +1.71% to +4.78% | +3.92% | +2.01% | +0.34% | +5.17% |
| 90 | 24 | base-p37296 | head-p37296 | 123003 | 124866 | +2.08% | +0.04% to +3.81% | +3.09% | -0.21% | +0.33% | +0.78% |
| 91 | 35 | base-p11488 | head-p11488 | 121250 | 122664 | +1.19% | +1.07% to +1.87% | +1.50% | +0.66% | +0.33% | -0.52% |
| 94 | 45 | base-p11840 | head-p11840 | 119287 | 121409 | +1.88% | -0.90% to +2.52% | +2.29% | +0.42% | +0.33% | +0.18% |
| 95 | 12 | base-p15536 | head-p15536 | 118715 | 122018 | +3.08% | +0.76% to +8.45% | +3.81% | +1.80% | +0.33% | +0.78% |
| 98 | 21 | base-p1088 | head-p1088 | 122603 | 119531 | -2.82% | -3.17% to -2.02% | -3.54% | -0.44% | +0.33% | -2.98% |
| 99 | 5 | base-p10304 | head-p10304 | 121466 | 122364 | +0.81% | +0.05% to +1.83% | +1.01% | +0.67% | +0.34% | +2.21% |
| 102 | 43 | base-p27360 | head-p27360 | 121609 | 122873 | +1.41% | +0.47% to +2.27% | +1.68% | +0.09% | +0.32% | -0.72% |
| 103 | 40 | base-p32176 | head-p32176 | 119806 | 122939 | +2.62% | +1.23% to +9.30% | +2.70% | +2.37% | +0.35% | +4.57% |
| 106 | 25 | base-p11072 | head-p11072 | 120078 | 119346 | -0.54% | -9.60% to -0.38% | -1.00% | +0.20% | +0.32% | +5.12% |

## Code aligned beyond 16 bytes

`base`: 4458 input sections in `.text` (by alignment: 1: 168, 4: 103, 8: 48, 16: 4139), 0 aligned beyond 16 bytes.

`head`: 4465 input sections in `.text` (by alignment: 1: 168, 4: 103, 8: 48, 16: 4146), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

