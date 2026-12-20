# boxed-task-1: `multiworker` across placements, the gated run

Run sealed-v2-5ae4abe1-70fe-434b-a8a3-1cef2f611d68, plan sha256 a88688340ef6befecf8ba80327faa2428c18c279a834dab6c874dee23a4e4a5a, inputs sha256 2a85cdab558757473171f733abcbcf256887273e0db00b41b7082086b86be7b7 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 501a9c66b2df6f1eb78ff9f578dc39ac0e066895, head 1f64493df17fa38b24db3115b3b078a0bb6b972d; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121961. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 5c3c73ce23b7d32f3ce5e29c4f8202e63ec992df181093d45df081b6ae1fafe1, and link-orders.txt).

The workload as the plan declares it: GET /unstaged with Connection: close, a new connection for each short text response, on one shared app with two per-core workers, each accepting from a listening socket of its own (App::per_core_sockets, on both sides). Each request opens a connection, so each spawns and ends a connection task, which is the changed code: on the base the runtime is handed the task itself, moves it into the task's cell and writes a stage as large over it three times as the task ends; on the head it is handed a pointer to the boxed task where the box takes less room, which this probe's task does (992 bytes in the counted kit's probe, 1,144 on the base: a 128-byte cell and a 1,024-byte block where the cell took 1,280), at one allocation and one free more a connection (kind 3, and the allocation rise of kind 6, which this reading does not decide). Class ordinary-shuffled: one short request a connection, no deliberate wait, no pipelining, no compression. Margin only, no reduction is claimed: the counted kit (08921625c3, which this head differs from in comments, a test's message and docs, against 501a9c66b2) counts its connection-turnover cases 476 to 1,372 instructions a connection lower, which is estimated at well under 1% of a connection's user plus kernel cycles, most of which are the kernel's work to open and close it, and an earlier reading of a saving of about 1,300 instructions on this workload (evidence/accept-loop-run) did not establish 1%. The load client does not count connections, so turnover is what the request asks for, not a measured count.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-multiworker, as recorded | 53 of 53 | -0.03% | +0.13% | -0.19% | |
| aa-multiworker, labels swapped | | +0.03% | +0.20% | -0.13% | A/A: **resolved** |
| change-multiworker | 53 of 53 | -0.75% | -0.61% | -1.07% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.11% to +1.66% (standard deviation 0.77%); the change's: -2.53% to +0.72%.

- The margin, `multiworker`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.2e-1, p 0.460; Spearman's correlation with run order rho -8.4e-2, p 0.547; zero inside -0.19% to +0.13%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 0.77%; Shapiro-Wilk p 0.381, Anderson-Darling p 0.118; models kept: normal and smoothed
- +2% of total cycles is +7.83% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 33 of 53 (resolution: 33; margin: 33) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 33 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 33 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 33 | yes | yes |

## aa-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.03% | +0.13% | -0.19% | -2.11% to +1.66% | +0.03% | +0.20% | -0.13% |
| cycles, user | -0.08% | +0.20% | -0.40% | -3.84% to +2.77% | +0.09% | +0.41% | -0.20% |
| cycles, kernel | +0.00% | +0.15% | -0.27% | -1.59% to +1.46% | +0.01% | +0.27% | -0.15% |
| instructions, user | +0.14% | +0.35% | -0.07% | -1.44% to +1.21% | -0.14% | +0.07% | -0.34% |
| L1 instruction-cache misses, user | -0.13% | +0.77% | -0.78% | -5.51% to +6.10% | +0.13% | +0.79% | -0.73% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 3 | base-p25824 | base-p38336 | 82331 | 82286 | -0.02% | -2.45% to +2.02% | -1.28% | +0.41% | -0.83% | +2.56% |
| 4 | 16 | base-p21424 | base-p1840 | 82985 | 82857 | -0.69% | -1.81% to +0.08% | -1.80% | -0.30% | -0.73% | +4.29% |
| 5 | 2 | base-p15120 | base-p12160 | 81604 | 81852 | +0.29% | -0.46% to +0.80% | -0.52% | +0.57% | +0.28% | +4.87% |
| 8 | 7 | base-p35808 | base-p32464 | 82089 | 82336 | +0.23% | -1.63% to +3.25% | +0.73% | +0.06% | +0.80% | -0.10% |
| 9 | 50 | base-p32528 | base-p34240 | 82329 | 82977 | +0.92% | -0.43% to +1.66% | +0.64% | +0.93% | -0.07% | -2.08% |
| 12 | 40 | base-p32176 | base-p35664 | 82271 | 82764 | +0.24% | -0.32% to +3.03% | +1.20% | +0.16% | -0.12% | +3.00% |
| 13 | 37 | base-p32832 | base-p29200 | 82587 | 82769 | +0.11% | -0.67% to +0.74% | +0.82% | +0.15% | +0.10% | -0.88% |
| 16 | 35 | base-p11488 | base-p14400 | 82627 | 81765 | -0.72% | -2.78% to -0.22% | -1.88% | -0.64% | +0.54% | -0.47% |
| 17 | 44 | base-p38064 | base-p25440 | 82743 | 83391 | +1.24% | -1.07% to +4.41% | +2.77% | +0.72% | +0.64% | +4.37% |
| 20 | 48 | base-p7088 | base-p19312 | 82722 | 81633 | -1.51% | -2.26% to +1.04% | -1.74% | -1.12% | -0.56% | -0.78% |
| 21 | 51 | base-p2272 | base-p21632 | 82064 | 83069 | +0.62% | +0.45% to +3.29% | +1.15% | +0.58% | +1.04% | +0.43% |
| 24 | 38 | base-p6672 | base-p16656 | 82634 | 83229 | +0.47% | -0.51% to +1.81% | +0.62% | +0.08% | -0.42% | -1.85% |
| 25 | 52 | base-p12976 | base-p16256 | 82858 | 82832 | -0.03% | -1.78% to +0.79% | +0.18% | -0.10% | -0.39% | +0.80% |
| 28 | 12 | base-p15536 | base-p11808 | 82490 | 82592 | -0.03% | -0.86% to +2.08% | +0.09% | +0.00% | +0.67% | -0.67% |
| 29 | 14 | base-p36880 | base-p27312 | 82639 | 82017 | -0.57% | -0.93% to +2.42% | -1.25% | -0.15% | +0.95% | -2.00% |
| 32 | 34 | base-p37648 | base-p27008 | 83629 | 82510 | -1.33% | -2.71% to -0.48% | -3.84% | -0.46% | -0.55% | -1.73% |
| 33 | 53 | base-p27712 | base-p40592 | 82503 | 81514 | -1.59% | -2.36% to -0.97% | -2.50% | -1.25% | +0.01% | +0.36% |
| 36 | 27 | base-p36576 | base-p31712 | 83220 | 84165 | +0.68% | +0.32% to +7.81% | +2.74% | +0.16% | +0.17% | +3.91% |
| 37 | 26 | base-p21776 | base-p1440 | 82461 | 82849 | +0.20% | -0.75% to +0.78% | -0.08% | +0.07% | -0.41% | +0.78% |
| 40 | 32 | base-p16304 | base-p12080 | 82342 | 82745 | +0.01% | -2.38% to +1.34% | -0.35% | +0.01% | +0.19% | -0.99% |
| 41 | 22 | base-p15888 | base-p11408 | 82700 | 81606 | -1.20% | -2.28% to -0.18% | -0.52% | -1.43% | -0.84% | +3.91% |
| 44 | 45 | base-p11840 | base-p12848 | 82292 | 81535 | -0.75% | -2.49% to -0.32% | -2.07% | -0.53% | -0.59% | -2.87% |
| 45 | 23 | base-p26592 | base-p37584 | 83203 | 83013 | -0.35% | -2.27% to +5.58% | -0.58% | -0.27% | +0.80% | -0.89% |
| 48 | 11 | base-p736 | base-p22496 | 83500 | 83387 | -0.24% | -1.14% to +1.89% | -1.86% | +0.33% | +0.39% | -3.34% |
| 49 | 25 | base-p11072 | base-p16224 | 82254 | 82287 | +0.35% | -1.33% to +2.55% | +0.20% | +0.41% | -0.07% | +0.66% |
| 52 | 39 | base-p17376 | base-p7248 | 83125 | 83098 | -0.70% | -1.70% to +1.19% | +0.19% | -0.84% | -0.82% | -0.85% |
| 53 | 43 | base-p27360 | base-p37920 | 83085 | 82718 | -0.19% | -2.44% to +2.41% | -0.18% | -0.15% | -0.65% | -1.44% |
| 56 | 21 | base-p1088 | base-p22096 | 82892 | 83706 | +0.82% | -1.14% to +4.29% | +1.72% | +0.51% | +0.01% | -1.60% |
| 57 | 9 | base-p20288 | base-p7008 | 82793 | 83146 | +0.26% | -0.48% to +3.66% | +0.21% | +0.51% | -0.27% | +3.17% |
| 60 | 24 | base-p37296 | base-p26896 | 82211 | 82555 | +0.32% | -1.78% to +1.16% | -0.03% | +0.44% | +0.35% | +1.46% |
| 61 | 8 | base-p5552 | base-p17680 | 82813 | 82650 | -0.20% | -1.30% to +0.76% | -0.17% | -0.13% | +0.56% | -0.41% |
| 64 | 13 | base-p26176 | base-p38000 | 82773 | 83093 | +0.29% | -0.58% to +2.42% | +0.70% | +0.15% | +0.35% | -1.97% |
| 65 | 6 | base-p21008 | base-p2192 | 82274 | 82187 | -0.13% | -2.35% to +0.41% | +0.60% | -0.65% | -0.81% | -3.42% |
| 68 | 41 | base-p1856 | base-p23072 | 82673 | 82729 | +0.07% | -1.28% to +0.75% | -0.32% | +0.15% | +0.32% | +2.34% |
| 69 | 18 | base-p5904 | base-p17280 | 82272 | 82144 | -0.15% | -1.09% to +1.16% | +0.10% | -0.32% | +0.14% | -0.13% |
| 72 | 10 | base-p30992 | base-p33184 | 84684 | 83978 | -0.29% | -1.63% to +2.69% | -0.89% | -0.08% | +0.40% | +0.75% |
| 73 | 19 | base-p16608 | base-p6592 | 82472 | 82072 | -0.76% | -2.06% to -0.26% | -2.06% | -0.90% | +0.02% | -3.62% |
| 76 | 20 | base-p31408 | base-p32768 | 82681 | 82561 | -0.17% | -0.56% to +1.30% | +1.14% | -0.43% | +0.42% | +2.66% |
| 77 | 47 | base-p33248 | base-p31856 | 83703 | 82516 | -1.47% | -1.54% to -0.40% | -2.68% | -1.00% | +0.75% | +0.77% |
| 80 | 46 | base-p22544 | base-p3376 | 81725 | 83094 | +1.66% | +0.48% to +2.22% | +2.47% | +1.46% | +1.13% | -0.58% |
| 81 | 29 | base-p16960 | base-p6256 | 82029 | 81411 | +0.03% | -3.20% to +0.77% | -0.58% | +0.24% | +0.67% | -0.15% |
| 84 | 1 | base-p320 | base-p22848 | 83550 | 83788 | +0.34% | -0.96% to +0.61% | -0.40% | +0.49% | +0.60% | +1.96% |
| 85 | 5 | base-p10304 | base-p12880 | 82050 | 82809 | +1.53% | +0.62% to +3.16% | +2.67% | +1.07% | +0.61% | +5.03% |
| 88 | 36 | base-p22192 | base-p832 | 81949 | 81391 | -0.75% | -1.70% to +1.34% | +0.26% | -0.81% | -0.50% | -2.14% |
| 89 | 15 | base-p10720 | base-p12528 | 82118 | 82183 | +0.13% | -1.59% to +2.41% | +2.07% | -0.53% | +0.15% | +2.32% |
| 92 | 42 | base-p12560 | base-p9504 | 83379 | 82646 | -1.22% | -2.27% to -0.04% | -1.72% | -1.04% | -0.20% | -3.21% |
| 93 | 17 | base-p36160 | base-p32064 | 82881 | 82713 | -0.43% | -1.37% to +0.21% | -0.68% | -0.51% | -0.18% | +4.55% |
| 96 | 30 | base-p31760 | base-p36528 | 83520 | 81705 | -2.11% | -2.80% to -1.06% | -2.82% | -1.59% | -1.44% | -5.51% |
| 97 | 31 | base-p1504 | base-p20528 | 82782 | 83060 | +0.61% | -1.52% to +0.94% | +0.84% | +0.52% | -0.52% | +2.38% |
| 100 | 33 | base-p26944 | base-p39424 | 82655 | 82822 | +0.20% | -1.23% to +1.25% | +0.72% | +0.03% | +0.73% | +6.10% |
| 101 | 28 | base-p6320 | base-p16928 | 83424 | 82583 | -1.11% | -2.06% to +1.92% | -2.33% | -0.68% | -0.30% | -2.13% |
| 104 | 4 | base-p40624 | base-p27648 | 82258 | 82304 | -0.13% | -1.18% to +3.31% | +2.24% | -0.93% | +1.21% | +1.18% |
| 105 | 49 | base-p17728 | base-p5696 | 82733 | 83257 | +0.32% | -2.77% to +1.80% | -0.28% | +0.53% | +0.35% | -5.20% |

## change-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.75% | -0.61% | -1.07% | -2.53% to +0.72% | +0.76% | +1.08% | +0.61% |
| cycles, user | -3.11% | -2.76% | -3.53% | -7.51% to +0.93% | +3.21% | +3.66% | +2.84% |
| cycles, kernel | +0.01% | +0.09% | -0.28% | -1.11% to +1.77% | -0.01% | +0.28% | -0.09% |
| instructions, user | -5.83% | -5.58% | -5.96% | -7.93% to -4.07% | +6.19% | +6.34% | +5.91% |
| L1 instruction-cache misses, user | -0.59% | +0.34% | -0.96% | -6.51% to +4.92% | +0.60% | +1.00% | -0.33% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 3 | base-p25824 | head-p25824 | 82521 | 81664 | -0.61% | -3.78% to +0.33% | -3.54% | +0.24% | -5.13% | -1.29% |
| 3 | 16 | base-p21424 | head-p21424 | 82135 | 81470 | -0.62% | -4.47% to +1.48% | -3.30% | +0.29% | -6.06% | -2.16% |
| 6 | 2 | base-p15120 | head-p15120 | 81929 | 81612 | -0.31% | -3.12% to +2.01% | -2.56% | +0.46% | -5.11% | +2.19% |
| 7 | 7 | base-p35808 | head-p35808 | 82574 | 81073 | -0.61% | -5.51% to +0.48% | -3.56% | +0.42% | -6.58% | -1.68% |
| 10 | 50 | base-p32528 | head-p32528 | 82067 | 81783 | -0.49% | -0.86% to +0.19% | -1.99% | +0.39% | -5.92% | +1.88% |
| 11 | 40 | base-p32176 | head-p32176 | 82652 | 82018 | -0.53% | -1.60% to +0.21% | -1.37% | +0.06% | -6.33% | +2.92% |
| 14 | 37 | base-p32832 | head-p32832 | 83152 | 81379 | -1.73% | -5.14% to -1.55% | -4.58% | -1.03% | -6.14% | -6.51% |
| 15 | 35 | base-p11488 | head-p11488 | 82711 | 82006 | -0.47% | -1.57% to +0.79% | -2.56% | +0.67% | -5.31% | -0.95% |
| 18 | 44 | base-p38064 | head-p38064 | 81057 | 81865 | +0.23% | -1.46% to +1.27% | -1.50% | +0.82% | -4.95% | +1.64% |
| 19 | 48 | base-p7088 | head-p7088 | 82695 | 83439 | +0.40% | +0.08% to +1.47% | -2.89% | +1.58% | -5.93% | +2.14% |
| 22 | 51 | base-p2272 | head-p2272 | 82196 | 81862 | -0.41% | -2.76% to +0.53% | -4.76% | +0.98% | -5.56% | -1.24% |
| 23 | 38 | base-p6672 | head-p6672 | 83154 | 81196 | -2.35% | -3.80% to -1.13% | -5.38% | -1.11% | -6.01% | +0.34% |
| 26 | 52 | base-p12976 | head-p12976 | 81616 | 81393 | -0.24% | -2.39% to +1.36% | -1.26% | +0.12% | -4.41% | +2.80% |
| 27 | 12 | base-p15536 | head-p15536 | 82217 | 81293 | -1.12% | -1.95% to -0.04% | -4.56% | +0.06% | -4.97% | +0.62% |
| 30 | 14 | base-p36880 | head-p36880 | 81009 | 81923 | +0.70% | -0.24% to +1.60% | -0.58% | +1.01% | -4.22% | +0.42% |
| 31 | 34 | base-p37648 | head-p37648 | 83067 | 81626 | -1.44% | -2.43% to -1.26% | -5.14% | -0.28% | -5.54% | -5.79% |
| 34 | 53 | base-p27712 | head-p27712 | 81884 | 81887 | +0.72% | -1.11% to +1.96% | -2.28% | +1.77% | -4.07% | -1.11% |
| 35 | 27 | base-p36576 | head-p36576 | 82396 | 82007 | -0.93% | -1.55% to +0.36% | -1.95% | -0.43% | -6.15% | +0.05% |
| 38 | 26 | base-p21776 | head-p21776 | 81949 | 81768 | -0.61% | -4.17% to +3.99% | -3.57% | +0.41% | -5.48% | -0.96% |
| 39 | 32 | base-p16304 | head-p16304 | 82419 | 81657 | -0.92% | -2.24% to +1.03% | -2.67% | -0.26% | -6.86% | -0.91% |
| 42 | 22 | base-p15888 | head-p15888 | 82895 | 83406 | +0.45% | -1.54% to +3.16% | -1.48% | +0.97% | -5.88% | +1.04% |
| 43 | 45 | base-p11840 | head-p11840 | 83763 | 82317 | -1.73% | -2.78% to -0.24% | -6.18% | +0.04% | -5.51% | -3.44% |
| 46 | 23 | base-p26592 | head-p26592 | 83325 | 82817 | -0.70% | -1.43% to +1.06% | -3.32% | +0.07% | -5.55% | -0.40% |
| 47 | 11 | base-p736 | head-p736 | 83449 | 81646 | -2.27% | -4.50% to -0.38% | -6.29% | -0.86% | -6.20% | -2.48% |
| 50 | 25 | base-p11072 | head-p11072 | 83087 | 82607 | -0.58% | -1.47% to -0.27% | -2.72% | +0.15% | -5.74% | +1.46% |
| 51 | 39 | base-p17376 | head-p17376 | 83354 | 82191 | -1.05% | -2.70% to -0.14% | -2.76% | -0.47% | -6.27% | -0.63% |
| 54 | 43 | base-p27360 | head-p27360 | 84044 | 82367 | -1.50% | -3.17% to -0.64% | -4.29% | -0.33% | -6.37% | -2.93% |
| 55 | 21 | base-p1088 | head-p1088 | 83630 | 82701 | -1.36% | -3.88% to -0.39% | -4.65% | -0.59% | -6.20% | -5.18% |
| 58 | 9 | base-p20288 | head-p20288 | 81450 | 81712 | -0.88% | -1.26% to +2.01% | -3.83% | +0.30% | -5.43% | +1.35% |
| 59 | 24 | base-p37296 | head-p37296 | 83048 | 81962 | -1.75% | -3.76% to +1.21% | -4.21% | -0.89% | -6.40% | +0.87% |
| 62 | 8 | base-p5552 | head-p5552 | 82940 | 81904 | -1.08% | -1.52% to +1.29% | -3.45% | -0.13% | -5.83% | -0.19% |
| 63 | 13 | base-p26176 | head-p26176 | 81929 | 81851 | +0.22% | -1.22% to +2.31% | -0.72% | +0.53% | -6.07% | -3.61% |
| 66 | 6 | base-p21008 | head-p21008 | 82561 | 82054 | -0.31% | -3.43% to +1.19% | -1.47% | +0.09% | -6.19% | +0.56% |
| 67 | 41 | base-p1856 | head-p1856 | 82690 | 82154 | -0.50% | -4.04% to +1.23% | -1.85% | -0.03% | -4.82% | -2.34% |
| 70 | 18 | base-p5904 | head-p5904 | 83031 | 80974 | -2.17% | -3.30% to -1.33% | -5.37% | -1.06% | -7.93% | -3.29% |
| 71 | 10 | base-p30992 | head-p30992 | 83107 | 81644 | -1.76% | -3.58% to +2.21% | -4.66% | -0.76% | -5.89% | -4.75% |
| 74 | 19 | base-p16608 | head-p16608 | 82045 | 81713 | -0.78% | -0.89% to +0.02% | -2.94% | -0.02% | -6.03% | +2.38% |
| 75 | 20 | base-p31408 | head-p31408 | 82809 | 81478 | -1.17% | -2.68% to -0.32% | -3.53% | -0.34% | -6.18% | +0.89% |
| 78 | 47 | base-p33248 | head-p33248 | 81727 | 82258 | +0.36% | -0.28% to +1.07% | -2.80% | +1.49% | -5.07% | +1.81% |
| 79 | 46 | base-p22544 | head-p22544 | 82458 | 81877 | -1.56% | -1.70% to +0.09% | -3.03% | -0.57% | -6.37% | -2.09% |
| 82 | 29 | base-p16960 | head-p16960 | 82913 | 82020 | -0.75% | -1.83% to -0.33% | -2.96% | +0.01% | -4.88% | +1.82% |
| 83 | 1 | base-p320 | head-p320 | 83615 | 81944 | -2.19% | -3.29% to -1.32% | -7.05% | -0.57% | -5.96% | -3.18% |
| 86 | 5 | base-p10304 | head-p10304 | 82124 | 82309 | -0.13% | -1.71% to +0.68% | +0.50% | -0.46% | -5.67% | +4.92% |
| 87 | 36 | base-p22192 | head-p22192 | 82146 | 81483 | -0.68% | -2.03% to +0.09% | -0.80% | -1.04% | -6.35% | -0.59% |
| 90 | 15 | base-p10720 | head-p10720 | 82178 | 82421 | +0.30% | -0.35% to +4.34% | +0.93% | +0.09% | -5.58% | +1.88% |
| 91 | 42 | base-p12560 | head-p12560 | 83323 | 80829 | -2.53% | -3.86% to -1.67% | -7.51% | -1.02% | -6.45% | -0.68% |
| 94 | 17 | base-p36160 | head-p36160 | 82457 | 81671 | -1.29% | -1.69% to +0.76% | -3.71% | -0.42% | -5.66% | -1.35% |
| 95 | 30 | base-p31760 | head-p31760 | 83139 | 81916 | -1.17% | -3.66% to -0.82% | -3.31% | -0.51% | -5.33% | -2.86% |
| 98 | 31 | base-p1504 | head-p1504 | 81881 | 81734 | -0.01% | -1.77% to +0.50% | -1.72% | +0.38% | -4.20% | +1.97% |
| 99 | 33 | base-p26944 | head-p26944 | 83078 | 82525 | -1.13% | -3.23% to -0.12% | -3.11% | -0.61% | -5.82% | -0.18% |
| 102 | 28 | base-p6320 | head-p6320 | 82864 | 81519 | -1.62% | -4.77% to +0.29% | -3.18% | -1.09% | -5.93% | -0.72% |
| 103 | 4 | base-p40624 | head-p40624 | 82741 | 81849 | -0.11% | -1.44% to +1.85% | -2.03% | +0.55% | -5.62% | -0.16% |
| 106 | 49 | base-p17728 | head-p17728 | 82495 | 81450 | -1.07% | -1.45% to -0.03% | -3.61% | -0.08% | -5.57% | -4.37% |

## Code aligned beyond 16 bytes

`base`: 4067 input sections in `.text` (by alignment: 1: 167, 4: 91, 8: 43, 16: 3766), 0 aligned beyond 16 bytes.

`head`: 4068 input sections in `.text` (by alignment: 1: 167, 4: 91, 8: 43, 16: 3767), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

