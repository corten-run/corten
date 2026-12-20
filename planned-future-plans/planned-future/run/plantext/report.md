# planned-future: `plantext` across placements, the gated run

Run sealed-v2-7855376e-a44c-4c70-bc3c-f4a35a1b820b, plan sha256 8b7cbc893ac7dd62b1f53f8e355ef7b6f0643823e8f75481eca5bff0f77c8119, inputs sha256 b657d3bf6762844a5a58b0bd06ce8b8c4aa2117bd6d3fe33bed8fbb612fe1a63 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 501a9c66b2df6f1eb78ff9f578dc39ac0e066895, head 37aa37beb0292488fd46531c5be1d88740248a44; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122011. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 76fd852546d2281659b42fa11b4de0ad65b4a7b6abff39cac1a4545fdfb376d2, and link-orders.txt).

The workload as the plan declares it: GET /api/text, an API's planned text read (a String through the API stages, no middleware, the default policy), the shape of Request Cost's text-planned case, on one worker, as the multiworker probe serves it with 1 after the port. Head makes the router's boxed future for a planned read or write hold the request once, in the slot beside the route matched, and has the plan's future borrow it until the handler's call takes it, where base moved the request into the plan's call and held it again there: the boxed future the router allocates for every planned answer is 1,176 bytes from 1,736 for a read and 1,784 from 2,344 for a write, and the plan's own future 864 from 1,424 (kind 3). No lock, atomic, wake, timer or system call changes. Ordinary class: no deliberate wait, pipelining or compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-plantext, as recorded | 53 of 53 | +0.14% | +0.35% | -0.19% | |
| aa-plantext, labels swapped | | -0.13% | +0.20% | -0.34% | A/A: **resolved** |
| change-plantext | 53 of 53 | -0.45% | -0.03% | -0.67% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.25% to +2.66% (standard deviation 1.12%); the change's: -3.73% to +1.42%.

- The margin, `plantext`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.1e-1, p 0.527; Spearman's correlation with run order rho 0.109, p 0.439; zero inside -0.19% to +0.35%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.12%; Shapiro-Wilk p 0.949, Anderson-Darling p 0.971; models kept: normal and smoothed
- +2% of total cycles is +10.72% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 35 of 53 (resolution: 35; margin: 35) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 35 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 35 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 33 | yes | no |

## aa-plantext: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.14% | +0.35% | -0.19% | -2.25% to +2.66% | -0.13% | +0.20% | -0.34% |
| cycles, user | -0.07% | +1.55% | -0.81% | -6.39% to +8.05% | +0.09% | +0.91% | -1.50% |
| cycles, kernel | +0.16% | +0.41% | -0.20% | -2.08% to +1.41% | -0.16% | +0.20% | -0.40% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.06% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +1.19% | +1.83% | -1.06% | -7.49% to +9.72% | -1.18% | +1.08% | -1.60% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 44 | base-p38064 | base-p25440 | 29488 | 29870 | +2.09% | -0.42% to +4.20% | +5.62% | +1.31% | +0.00% | -3.20% |
| 4 | 7 | base-p35808 | base-p32464 | 29375 | 29779 | +0.66% | -1.66% to +2.35% | -0.81% | +1.01% | +0.00% | +1.23% |
| 5 | 3 | base-p25824 | base-p38336 | 29810 | 29741 | -0.10% | -1.96% to +1.53% | -4.29% | +1.01% | +0.00% | -3.22% |
| 8 | 48 | base-p7088 | base-p19312 | 29721 | 29870 | +0.21% | -1.06% to +3.56% | -1.36% | +0.80% | -0.00% | -7.49% |
| 9 | 6 | base-p21008 | base-p2192 | 29894 | 29948 | +0.18% | -3.15% to +2.42% | -4.07% | +1.32% | -0.00% | +1.83% |
| 12 | 25 | base-p11072 | base-p16224 | 29579 | 29340 | -0.69% | -1.69% to -0.04% | -2.32% | -0.20% | -0.00% | +0.82% |
| 13 | 15 | base-p10720 | base-p12528 | 29318 | 29938 | +2.66% | -0.72% to +3.50% | +8.05% | +1.41% | +0.00% | +8.38% |
| 16 | 9 | base-p20288 | base-p7008 | 29679 | 29501 | -0.54% | -1.40% to +1.92% | -0.79% | -0.42% | -0.00% | +3.05% |
| 17 | 26 | base-p21776 | base-p1440 | 29476 | 29692 | -0.01% | -0.85% to +3.06% | +2.36% | -0.51% | +0.00% | +4.37% |
| 20 | 50 | base-p32528 | base-p34240 | 30254 | 29608 | -1.77% | -4.00% to +0.63% | -5.61% | -0.90% | -0.00% | +6.98% |
| 21 | 20 | base-p31408 | base-p32768 | 29863 | 29566 | -0.97% | -4.89% to +0.02% | -1.10% | -1.04% | -0.00% | -1.67% |
| 24 | 22 | base-p15888 | base-p11408 | 29441 | 29763 | +0.64% | -0.92% to +2.05% | +3.81% | -0.00% | +0.00% | +5.28% |
| 25 | 41 | base-p1856 | base-p23072 | 31130 | 30759 | -1.09% | -3.89% to +3.29% | -3.30% | -0.51% | -0.00% | -2.35% |
| 28 | 43 | base-p27360 | base-p37920 | 29752 | 29176 | -2.25% | -2.81% to +0.85% | -2.31% | -2.08% | -0.00% | -0.91% |
| 29 | 8 | base-p5552 | base-p17680 | 29860 | 29865 | +0.28% | -1.05% to +0.96% | +0.14% | +0.32% | +0.00% | +3.49% |
| 32 | 10 | base-p30992 | base-p33184 | 29521 | 29542 | -0.07% | -2.11% to +2.65% | +1.08% | -0.32% | -0.00% | +1.46% |
| 33 | 42 | base-p12560 | base-p9504 | 29972 | 29914 | -0.19% | -3.35% to +9.80% | +2.56% | -0.82% | +0.00% | +2.87% |
| 36 | 36 | base-p22192 | base-p832 | 29528 | 29351 | -0.60% | -2.76% to +0.82% | -1.24% | -0.79% | +0.00% | -1.06% |
| 37 | 16 | base-p21424 | base-p1840 | 29587 | 29509 | +0.35% | -3.09% to +2.57% | -0.43% | +0.52% | +0.00% | -2.17% |
| 40 | 24 | base-p37296 | base-p26896 | 28956 | 29126 | +0.77% | -0.34% to +3.92% | +2.23% | +0.68% | +0.00% | +1.57% |
| 41 | 28 | base-p6320 | base-p16928 | 30110 | 30218 | -0.35% | -1.41% to +2.09% | -2.70% | +0.53% | -0.00% | +2.31% |
| 44 | 21 | base-p1088 | base-p22096 | 30462 | 30076 | -1.98% | -2.62% to +1.02% | -6.39% | -0.56% | -0.00% | -4.50% |
| 45 | 38 | base-p6672 | base-p16656 | 29939 | 29646 | -0.45% | -1.90% to +0.33% | -0.07% | -0.53% | -0.00% | +2.99% |
| 48 | 47 | base-p33248 | base-p31856 | 29756 | 30165 | +1.20% | -0.87% to +3.11% | +3.92% | +0.75% | +0.00% | -1.10% |
| 49 | 51 | base-p2272 | base-p21632 | 29769 | 29650 | -0.85% | -3.17% to +3.04% | -0.40% | -0.95% | -0.00% | -2.93% |
| 52 | 12 | base-p15536 | base-p11808 | 29638 | 29655 | +0.76% | -0.13% to +2.11% | +1.55% | +0.76% | +0.00% | +2.28% |
| 53 | 35 | base-p11488 | base-p14400 | 29478 | 29935 | +1.00% | +0.56% to +4.23% | +4.54% | +0.98% | +0.00% | +3.78% |
| 56 | 17 | base-p36160 | base-p32064 | 30186 | 30435 | +1.70% | -1.91% to +2.68% | +5.07% | +0.59% | +0.00% | +1.64% |
| 57 | 40 | base-p32176 | base-p35664 | 29975 | 29817 | +0.27% | -2.32% to +0.96% | +0.01% | +0.27% | +0.06% | +2.10% |
| 60 | 27 | base-p36576 | base-p31712 | 29646 | 29608 | -0.21% | -2.63% to +3.87% | +0.48% | -0.35% | +0.00% | -2.51% |
| 61 | 37 | base-p32832 | base-p29200 | 29802 | 29537 | +0.10% | -2.16% to +1.08% | -0.55% | +0.25% | +0.00% | -3.10% |
| 64 | 53 | base-p27712 | base-p40592 | 29548 | 29924 | +1.43% | -0.19% to +2.11% | +5.12% | -0.02% | +0.00% | -1.85% |
| 65 | 52 | base-p12976 | base-p16256 | 29012 | 29254 | -0.34% | -2.08% to +1.99% | -0.56% | +0.16% | +0.00% | +2.11% |
| 68 | 34 | base-p37648 | base-p27008 | 29001 | 29442 | +1.23% | +0.36% to +4.41% | +7.49% | +0.10% | +0.00% | +5.25% |
| 69 | 46 | base-p22544 | base-p3376 | 29690 | 29937 | +1.21% | -0.36% to +3.46% | +2.96% | +0.91% | +0.00% | +1.19% |
| 72 | 1 | base-p320 | base-p22848 | 30169 | 29910 | -1.04% | -4.28% to +0.44% | -6.16% | +0.16% | -0.00% | -4.59% |
| 73 | 31 | base-p1504 | base-p20528 | 29908 | 29572 | -1.68% | -1.84% to -0.26% | -4.99% | -0.53% | -0.00% | -1.08% |
| 76 | 23 | base-p26592 | base-p37584 | 29451 | 29544 | +0.14% | -2.73% to +6.14% | +2.99% | -0.48% | +0.00% | +2.74% |
| 77 | 30 | base-p31760 | base-p36528 | 29578 | 29516 | -0.17% | -1.75% to +1.27% | -1.14% | +0.36% | -0.00% | +2.45% |
| 80 | 14 | base-p36880 | base-p27312 | 29988 | 29399 | -1.36% | -3.87% to -0.46% | -1.45% | -1.35% | -0.00% | -1.75% |
| 81 | 32 | base-p16304 | base-p12080 | 29810 | 29942 | +0.76% | -1.66% to +0.96% | +0.70% | +0.57% | +0.01% | +2.68% |
| 84 | 2 | base-p15120 | base-p12160 | 30435 | 30699 | +0.87% | -1.01% to +2.73% | +1.69% | +0.41% | +0.00% | -3.81% |
| 85 | 39 | base-p17376 | base-p7248 | 29390 | 29658 | +0.95% | -4.61% to +4.11% | -1.20% | +1.38% | -0.00% | +1.86% |
| 88 | 4 | base-p40624 | base-p27648 | 29898 | 29387 | -1.29% | -2.66% to -0.05% | -2.77% | -0.76% | -0.00% | -4.13% |
| 89 | 13 | base-p26176 | base-p38000 | 29601 | 30095 | +1.77% | -2.22% to +4.32% | +6.56% | +0.80% | +0.00% | +9.72% |
| 92 | 11 | base-p736 | base-p22496 | 29617 | 29185 | -1.81% | -1.90% to -1.02% | -5.08% | -0.86% | -0.00% | -5.35% |
| 93 | 5 | base-p10304 | base-p12880 | 29908 | 30320 | +1.23% | -0.22% to +1.84% | +2.12% | +0.92% | +0.00% | +5.95% |
| 96 | 49 | base-p17728 | base-p5696 | 30239 | 29988 | -1.15% | -2.87% to +1.79% | -3.43% | -0.57% | -0.00% | -0.82% |
| 97 | 18 | base-p5904 | base-p17280 | 29811 | 30211 | +1.60% | -5.35% to +2.21% | +5.38% | +0.67% | +0.00% | -1.15% |
| 100 | 45 | base-p11840 | base-p12848 | 29824 | 29905 | +0.27% | -2.23% to +7.53% | +2.09% | -0.14% | +0.06% | +1.35% |
| 101 | 19 | base-p16608 | base-p6592 | 29501 | 29986 | +1.65% | -0.06% to +3.13% | +5.05% | +0.87% | -0.00% | -1.13% |
| 104 | 29 | base-p16960 | base-p6256 | 29378 | 29526 | +0.72% | -0.76% to +2.60% | +4.96% | -0.20% | -0.00% | +0.33% |
| 105 | 33 | base-p26944 | base-p39424 | 29755 | 29702 | -0.47% | -2.55% to +11.91% | -2.90% | +0.18% | -0.00% | +0.16% |

## change-plantext: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.45% | -0.03% | -0.67% | -3.73% to +1.42% | +0.47% | +0.68% | +0.03% |
| cycles, user | -1.71% | -0.27% | -2.68% | -15.31% to +6.55% | +1.75% | +2.95% | +0.37% |
| cycles, kernel | +0.01% | +0.18% | -0.38% | -2.32% to +1.26% | +0.01% | +0.40% | -0.18% |
| instructions, user | -2.40% | -2.40% | -2.40% | -2.45% to -2.39% | +2.46% | +2.46% | +2.46% |
| L1 instruction-cache misses, user | -1.33% | +1.08% | -2.19% | -7.24% to +10.45% | +1.35% | +2.26% | -1.03% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 44 | base-p38064 | head-p38064 | 31138 | 29532 | -3.73% | -9.03% to -1.17% | -15.31% | -0.81% | -2.40% | -7.24% |
| 3 | 7 | base-p35808 | head-p35808 | 29642 | 29298 | -1.48% | -3.26% to -0.73% | -1.96% | -1.37% | -2.40% | +2.48% |
| 6 | 3 | base-p25824 | head-p25824 | 29947 | 30162 | +0.64% | -3.64% to +4.06% | -1.35% | +1.12% | -2.39% | +1.80% |
| 7 | 48 | base-p7088 | head-p7088 | 29790 | 29428 | +0.17% | -5.13% to +1.33% | +0.80% | -0.16% | -2.40% | -2.19% |
| 10 | 6 | base-p21008 | head-p21008 | 30191 | 29570 | -2.37% | -3.90% to -1.73% | -7.52% | -1.39% | -2.40% | -2.88% |
| 11 | 25 | base-p11072 | head-p11072 | 29761 | 29283 | -0.38% | -4.35% to +0.18% | -6.23% | +0.17% | -2.40% | -3.28% |
| 14 | 15 | base-p10720 | head-p10720 | 30018 | 29988 | -0.31% | -2.66% to +1.28% | -1.74% | +0.01% | -2.40% | -0.90% |
| 15 | 9 | base-p20288 | head-p20288 | 29591 | 29603 | +1.34% | -1.51% to +3.35% | +3.62% | +0.83% | -2.40% | +2.72% |
| 18 | 26 | base-p21776 | head-p21776 | 29544 | 29812 | +0.90% | -0.75% to +4.03% | +2.90% | +0.49% | -2.40% | -0.70% |
| 19 | 50 | base-p32528 | head-p32528 | 29892 | 29921 | +0.53% | -1.45% to +1.67% | +0.64% | +0.49% | -2.40% | -2.52% |
| 22 | 20 | base-p31408 | head-p31408 | 29710 | 29431 | -0.45% | -5.99% to +3.46% | -4.09% | +0.39% | -2.40% | +1.20% |
| 23 | 22 | base-p15888 | head-p15888 | 30232 | 29920 | -0.65% | -3.45% to +1.87% | -4.10% | +0.18% | -2.40% | -5.05% |
| 26 | 41 | base-p1856 | head-p1856 | 30160 | 29689 | -1.75% | -2.46% to +1.59% | -1.05% | -1.33% | -2.45% | +3.60% |
| 27 | 43 | base-p27360 | head-p27360 | 29799 | 29145 | -2.44% | -4.83% to +0.21% | -7.67% | -1.05% | -2.40% | -1.33% |
| 30 | 8 | base-p5552 | head-p5552 | 30003 | 29848 | -0.51% | -2.23% to +2.91% | +3.37% | -1.38% | -2.40% | -3.09% |
| 31 | 10 | base-p30992 | head-p30992 | 29480 | 29135 | -1.47% | -3.77% to +1.24% | -1.71% | -1.41% | -2.40% | +3.97% |
| 34 | 42 | base-p12560 | head-p12560 | 29562 | 29588 | +0.53% | -1.82% to +2.22% | -0.27% | +0.87% | -2.40% | -2.37% |
| 35 | 36 | base-p22192 | head-p22192 | 30091 | 30449 | +0.66% | -0.34% to +4.90% | +4.50% | -0.02% | -2.40% | -0.96% |
| 38 | 16 | base-p21424 | head-p21424 | 30342 | 29441 | -2.92% | -4.61% to +1.11% | -9.31% | -1.35% | -2.40% | -1.91% |
| 39 | 24 | base-p37296 | head-p37296 | 29640 | 30082 | +1.40% | +0.27% to +1.97% | +0.71% | +1.21% | -2.40% | +4.16% |
| 42 | 28 | base-p6320 | head-p6320 | 30112 | 29513 | -1.99% | -4.52% to +0.21% | -7.02% | -0.71% | -2.41% | -5.47% |
| 43 | 21 | base-p1088 | head-p1088 | 30052 | 29859 | -1.04% | -2.26% to +1.32% | -3.21% | -0.53% | -2.40% | -2.97% |
| 46 | 38 | base-p6672 | head-p6672 | 29515 | 29287 | -1.04% | -3.01% to +1.90% | +0.99% | -1.19% | -2.40% | +5.74% |
| 47 | 47 | base-p33248 | head-p33248 | 29455 | 29341 | -0.56% | -2.48% to +2.05% | -2.68% | -0.06% | -2.40% | -5.92% |
| 50 | 51 | base-p2272 | head-p2272 | 30213 | 29370 | -2.80% | -4.08% to +1.99% | -4.27% | -2.32% | -2.40% | -5.15% |
| 51 | 12 | base-p15536 | head-p15536 | 30086 | 29967 | -0.32% | -3.31% to +2.16% | +0.01% | -0.38% | -2.40% | +10.45% |
| 54 | 35 | base-p11488 | head-p11488 | 30684 | 29861 | -2.67% | -5.06% to +0.71% | -7.20% | -1.65% | -2.43% | +2.54% |
| 55 | 17 | base-p36160 | head-p36160 | 30032 | 29341 | -1.51% | -4.72% to +0.69% | -4.14% | -0.94% | -2.40% | -4.27% |
| 58 | 40 | base-p32176 | head-p32176 | 29050 | 29192 | -0.11% | -3.09% to +6.53% | +2.00% | -0.55% | -2.40% | +3.67% |
| 59 | 27 | base-p36576 | head-p36576 | 29730 | 29657 | -0.51% | -2.93% to +1.48% | -4.49% | +0.09% | -2.40% | -3.74% |
| 62 | 37 | base-p32832 | head-p32832 | 29747 | 29839 | -0.03% | -0.86% to +2.40% | -1.50% | +0.88% | -2.40% | -4.97% |
| 63 | 53 | base-p27712 | head-p27712 | 29978 | 29682 | -0.67% | -1.86% to +0.25% | -2.88% | -0.29% | -2.40% | +3.63% |
| 66 | 52 | base-p12976 | head-p12976 | 30090 | 30186 | +0.32% | -4.49% to +3.54% | +1.50% | +0.07% | -2.40% | +3.54% |
| 67 | 34 | base-p37648 | head-p37648 | 29240 | 29166 | -0.27% | -0.67% to +0.21% | -2.40% | +0.10% | -2.40% | +1.08% |
| 70 | 46 | base-p22544 | head-p22544 | 31052 | 30587 | -1.22% | -3.53% to +0.45% | -6.53% | +0.22% | -2.40% | +1.83% |
| 71 | 1 | base-p320 | head-p320 | 29785 | 30046 | +1.11% | -1.35% to +3.78% | +0.99% | +0.73% | -2.40% | +1.32% |
| 74 | 31 | base-p1504 | head-p1504 | 29891 | 29634 | -1.24% | -7.48% to -0.33% | -1.79% | -1.23% | -2.40% | -0.32% |
| 75 | 23 | base-p26592 | head-p26592 | 30284 | 30713 | +1.42% | -4.82% to +8.91% | +6.55% | +0.22% | -2.40% | +1.40% |
| 78 | 30 | base-p31760 | head-p31760 | 30136 | 29768 | -0.74% | -2.73% to +1.14% | -3.52% | -0.04% | -2.40% | -2.03% |
| 79 | 14 | base-p36880 | head-p36880 | 30096 | 30196 | +0.62% | -1.37% to +2.10% | -0.08% | +0.38% | -2.40% | -6.90% |
| 82 | 32 | base-p16304 | head-p16304 | 29465 | 29199 | -0.49% | -2.97% to +0.38% | -2.03% | -0.56% | -2.40% | -2.75% |
| 83 | 2 | base-p15120 | head-p15120 | 29929 | 29998 | +0.04% | -1.29% to +1.29% | +0.09% | +0.34% | -2.40% | +3.01% |
| 86 | 39 | base-p17376 | head-p17376 | 29719 | 29966 | +0.16% | -2.29% to +5.27% | -0.38% | +0.29% | -2.40% | -3.03% |
| 87 | 4 | base-p40624 | head-p40624 | 30050 | 29500 | +0.22% | -3.94% to +2.44% | -0.62% | +0.34% | -2.40% | +2.58% |
| 90 | 13 | base-p26176 | head-p26176 | 29886 | 29621 | -1.09% | -2.83% to -0.37% | -3.87% | -0.42% | -2.40% | +1.12% |
| 91 | 11 | base-p736 | head-p736 | 30270 | 29407 | -2.31% | -6.52% to -1.70% | -9.24% | -1.06% | -2.40% | -5.00% |
| 94 | 5 | base-p10304 | head-p10304 | 29702 | 29979 | +1.14% | -1.76% to +3.56% | +0.67% | +1.24% | -2.40% | -2.15% |
| 95 | 49 | base-p17728 | head-p17728 | 29917 | 30002 | +0.68% | -0.75% to +2.57% | +0.40% | +1.26% | -2.40% | -1.41% |
| 98 | 18 | base-p5904 | head-p5904 | 29856 | 29344 | -1.05% | -2.27% to +1.29% | -5.38% | +0.17% | -2.40% | -2.45% |
| 99 | 45 | base-p11840 | head-p11840 | 29696 | 29188 | -1.95% | -2.50% to -0.80% | -6.65% | -0.89% | -2.40% | -5.06% |
| 102 | 19 | base-p16608 | head-p16608 | 30611 | 30220 | +1.09% | -2.67% to +3.35% | -0.14% | +0.79% | -2.40% | -0.05% |
| 103 | 29 | base-p16960 | head-p16960 | 29069 | 29440 | +0.82% | +0.10% to +3.77% | +2.78% | +0.71% | -2.40% | -1.95% |
| 106 | 33 | base-p26944 | head-p26944 | 29808 | 30098 | +0.98% | -1.32% to +3.46% | +2.61% | +0.43% | -2.40% | +1.51% |

## Code aligned beyond 16 bytes

`base`: 4171 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 45, 16: 3863), 0 aligned beyond 16 bytes.

`head`: 4171 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 45, 16: 3863), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

