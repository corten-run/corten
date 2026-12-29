# serve-surface-multiworker: `multiworker` across placements, the gated run

Run sealed-v2-9af624cf-bb58-4599-8432-3a7bc9ac787d, plan sha256 5ed60da27badf5ebd5589fa3513ab4b30b5518220d0181f9cb3166309c51039c, inputs sha256 af819deeefba888232602b67b627a8e60447bf4da70c08c83fba38388a76f25d (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 1970c8c130ef58e9d9d9ad06315b0623c42bb47b, head 01d93d2f102a2d9b2df4fc82160fd9280ded6cc0; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122907. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 8d757ab7c2c85fa57b531d5e1276b84deda69c1729381759bcca7fbf9da375f7, and link-orders.txt).

The workload as the plan declares it: GET /live, a live stream of one fragment that then ends, on one app's router served alone on a Server with a stop of its own and two per-core workers: each request makes a live stream, which on the head takes one read lock on the table of running servers as it is made and registers with that server's stop, and on the base does neither (kind 1). The two sides differ by more than the lock: the head serves a router on the app's connection, 725 instructions a request cheaper (/unstaged there), and /live as a whole is 355 dearer, so the reading shows the sum. Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-multiworker, as recorded | 53 of 53 | +0.58% | +1.32% | -0.37% | |
| aa-multiworker, labels swapped | | -0.58% | +0.37% | -1.28% | A/A: **resolved** |
| change-multiworker | 53 of 53 | +2.85% | +3.35% | +2.60% | **misses +2%** |

The A/A's lowest and highest placement median as recorded: -3.92% to +6.23% (standard deviation 2.31%); the change's: -2.56% to +12.48%.

- The margin, `multiworker`: **miss** (misses +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -5.1e-2, p 0.832; Spearman's correlation with run order rho -2.7e-1, p 0.048; zero inside -0.37% to +1.32%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 2.31%; Shapiro-Wilk p 0.682, Anderson-Darling p 0.775; models kept: normal and smoothed
- +2% of total cycles is +4.49% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 46 of 53 (resolution: 46; margin: 46) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 46 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 35 | yes | no |
| Change: margin | 33rd value `< 0.02` | 27 | no | no |

## aa-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.58% | +1.32% | -0.37% | -3.92% to +6.23% | -0.58% | +0.37% | -1.28% |
| cycles, user | +1.06% | +2.52% | -0.18% | -5.82% to +10.72% | -1.03% | +0.19% | -2.45% |
| cycles, kernel | +0.28% | +0.53% | -0.15% | -2.39% to +3.23% | -0.27% | +0.16% | -0.52% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.08% to +0.03% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.63% | +1.26% | -0.08% | -5.86% to +8.59% | -0.62% | +0.08% | -1.24% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 24 | base-p37296 | base-p26896 | 45807 | 45911 | +1.04% | -6.35% to +3.59% | +2.29% | -0.53% | +0.02% | +3.53% |
| 4 | 13 | base-p26176 | base-p38000 | 44394 | 44783 | +0.58% | -0.77% to +3.08% | +0.84% | +0.38% | +0.01% | +6.00% |
| 5 | 10 | base-p30992 | base-p33184 | 44355 | 45696 | +0.79% | -6.04% to +5.74% | +1.72% | +0.06% | -0.02% | +0.11% |
| 8 | 25 | base-p11072 | base-p16224 | 46885 | 47452 | +2.05% | -5.53% to +3.44% | +3.65% | +0.50% | +0.01% | -0.08% |
| 9 | 52 | base-p12976 | base-p16256 | 48511 | 47630 | +1.32% | -6.30% to +4.64% | +1.40% | +0.89% | +0.00% | +1.31% |
| 12 | 42 | base-p12560 | base-p9504 | 46665 | 50284 | +3.91% | -3.99% to +20.82% | +7.24% | +1.11% | +0.01% | +0.80% |
| 13 | 15 | base-p10720 | base-p12528 | 46460 | 46214 | +2.13% | -5.08% to +2.51% | +3.72% | +0.28% | +0.02% | -0.31% |
| 16 | 39 | base-p17376 | base-p7248 | 44996 | 45269 | +0.16% | -1.18% to +1.31% | +2.01% | -1.34% | -0.00% | +0.63% |
| 17 | 11 | base-p736 | base-p22496 | 46512 | 45578 | -1.55% | -3.98% to +2.06% | -2.60% | -0.66% | +0.01% | -1.09% |
| 20 | 38 | base-p6672 | base-p16656 | 45492 | 45791 | +1.71% | -3.82% to +2.51% | +2.88% | +0.57% | -0.00% | -4.79% |
| 21 | 30 | base-p31760 | base-p36528 | 44068 | 44514 | +1.06% | -0.89% to +3.73% | +3.44% | -0.08% | +0.00% | -5.86% |
| 24 | 20 | base-p31408 | base-p32768 | 44050 | 44769 | +3.26% | -0.67% to +3.88% | +3.48% | +2.64% | -0.02% | +2.45% |
| 25 | 1 | base-p320 | base-p22848 | 44143 | 45542 | +2.72% | +0.94% to +3.67% | +4.32% | +1.01% | -0.01% | +4.88% |
| 28 | 48 | base-p7088 | base-p19312 | 44717 | 44692 | -0.75% | -2.56% to +0.86% | -0.18% | -1.05% | +0.00% | -1.32% |
| 29 | 43 | base-p27360 | base-p37920 | 44311 | 46951 | +6.23% | -1.07% to +9.58% | +10.06% | +3.23% | -0.00% | +8.10% |
| 32 | 14 | base-p36880 | base-p27312 | 45203 | 46160 | +2.28% | +0.23% to +3.46% | +3.93% | +1.42% | -0.01% | -0.43% |
| 33 | 26 | base-p21776 | base-p1440 | 43292 | 44004 | +1.78% | +0.08% to +3.09% | +2.52% | +0.61% | -0.02% | -0.71% |
| 36 | 9 | base-p20288 | base-p7008 | 44037 | 44219 | +0.33% | -2.42% to +4.28% | +0.56% | +0.53% | -0.00% | +1.35% |
| 37 | 33 | base-p26944 | base-p39424 | 45042 | 45517 | +1.07% | -4.70% to +3.03% | +2.71% | -0.22% | +0.00% | +2.02% |
| 40 | 6 | base-p21008 | base-p2192 | 48385 | 48272 | -0.44% | -3.87% to +3.34% | -1.84% | +0.33% | -0.02% | -3.14% |
| 41 | 19 | base-p16608 | base-p6592 | 49211 | 48446 | +1.77% | -4.71% to +2.99% | +1.78% | +0.94% | -0.01% | -0.67% |
| 44 | 7 | base-p35808 | base-p32464 | 44127 | 42909 | -3.92% | -5.20% to +0.19% | -5.80% | -2.39% | +0.01% | -3.79% |
| 45 | 29 | base-p16960 | base-p6256 | 45160 | 44692 | -1.40% | -2.69% to +4.96% | -1.47% | -0.74% | -0.04% | -1.59% |
| 48 | 17 | base-p36160 | base-p32064 | 48063 | 49258 | +3.04% | -0.32% to +12.23% | +3.83% | +2.30% | -0.02% | -0.04% |
| 49 | 12 | base-p15536 | base-p11808 | 44373 | 44460 | +0.71% | -11.76% to +1.88% | +0.20% | +0.73% | +0.00% | +1.04% |
| 52 | 3 | base-p25824 | base-p38336 | 44987 | 44561 | -0.78% | -1.81% to +0.11% | -0.61% | -0.49% | -0.00% | +0.79% |
| 53 | 16 | base-p21424 | base-p1840 | 44847 | 45734 | +1.94% | -5.36% to +4.58% | +2.88% | +1.31% | +0.00% | +4.62% |
| 56 | 27 | base-p36576 | base-p31712 | 45000 | 44596 | +0.45% | -2.03% to +2.49% | +1.06% | -0.02% | -0.00% | +0.53% |
| 57 | 18 | base-p5904 | base-p17280 | 44714 | 44423 | -0.65% | -2.80% to +1.16% | -1.27% | -0.16% | +0.01% | -2.60% |
| 60 | 36 | base-p22192 | base-p832 | 44235 | 45248 | +2.37% | +2.00% to +2.68% | +3.85% | +1.10% | +0.02% | +8.59% |
| 61 | 31 | base-p1504 | base-p20528 | 45606 | 45045 | -2.93% | -6.00% to -0.87% | -4.60% | -1.31% | +0.01% | +1.97% |
| 64 | 4 | base-p40624 | base-p27648 | 46060 | 44872 | -1.37% | -5.87% to -0.34% | -2.42% | -1.70% | -0.01% | -3.80% |
| 65 | 35 | base-p11488 | base-p14400 | 45371 | 45664 | +0.52% | -0.50% to +2.59% | +0.70% | +0.37% | -0.00% | +1.01% |
| 68 | 8 | base-p5552 | base-p17680 | 46059 | 46788 | +5.08% | -1.19% to +9.87% | +8.47% | +2.26% | -0.03% | +6.40% |
| 69 | 41 | base-p1856 | base-p23072 | 45244 | 45170 | -1.33% | -2.75% to +1.22% | -1.77% | -1.06% | +0.01% | +6.64% |
| 72 | 23 | base-p26592 | base-p37584 | 44028 | 45282 | +1.74% | -2.40% to +3.46% | +3.20% | +0.46% | -0.00% | +1.04% |
| 73 | 47 | base-p33248 | base-p31856 | 46810 | 45393 | -3.07% | -3.30% to -0.72% | -4.78% | -1.15% | +0.02% | -5.31% |
| 76 | 5 | base-p10304 | base-p12880 | 45637 | 45059 | -0.90% | -3.77% to +3.90% | -1.85% | -0.13% | -0.00% | +3.06% |
| 77 | 37 | base-p32832 | base-p29200 | 42727 | 44368 | +4.40% | +1.04% to +5.72% | +6.90% | +1.73% | -0.00% | -0.39% |
| 80 | 2 | base-p15120 | base-p12160 | 45533 | 44756 | -0.98% | -5.45% to +3.72% | -1.54% | -0.55% | -0.02% | +1.26% |
| 81 | 28 | base-p6320 | base-p16928 | 45500 | 45411 | -0.98% | -4.69% to +3.82% | -0.75% | -0.15% | -0.00% | +1.67% |
| 84 | 50 | base-p32528 | base-p34240 | 44630 | 47049 | +5.92% | -0.86% to +9.77% | +10.72% | +2.21% | -0.02% | +3.85% |
| 85 | 21 | base-p1088 | base-p22096 | 44679 | 43986 | -1.83% | -4.12% to +0.56% | -1.99% | -1.18% | -0.08% | +1.38% |
| 88 | 46 | base-p22544 | base-p3376 | 44517 | 44243 | -1.11% | -3.33% to -0.22% | -2.00% | -1.17% | +0.02% | -5.36% |
| 89 | 53 | base-p27712 | base-p40592 | 43676 | 44713 | +2.22% | -6.58% to +5.52% | +2.74% | +1.81% | -0.02% | +3.32% |
| 92 | 40 | base-p32176 | base-p35664 | 46981 | 45249 | -2.94% | -5.86% to -0.86% | -5.42% | -1.00% | +0.00% | -1.28% |
| 93 | 44 | base-p38064 | base-p25440 | 46881 | 45902 | -0.37% | -3.47% to +0.26% | -0.54% | +0.08% | +0.03% | -1.78% |
| 96 | 22 | base-p15888 | base-p11408 | 45280 | 44648 | -2.02% | -3.26% to -0.87% | -3.41% | -0.23% | +0.00% | +0.61% |
| 97 | 32 | base-p16304 | base-p12080 | 49080 | 45739 | -3.31% | -7.10% to +1.47% | -5.82% | -0.96% | +0.01% | -1.09% |
| 100 | 49 | base-p17728 | base-p5696 | 45153 | 44823 | -0.83% | -1.07% to +1.44% | -2.37% | +1.18% | -0.01% | -0.12% |
| 101 | 34 | base-p37648 | base-p27008 | 44491 | 46875 | +3.03% | -0.45% to +15.34% | +5.78% | +0.80% | +0.01% | +7.55% |
| 104 | 51 | base-p2272 | base-p21632 | 43054 | 43980 | +2.49% | -5.06% to +5.07% | +3.58% | +1.64% | +0.00% | +4.97% |
| 105 | 45 | base-p11840 | base-p12848 | 45588 | 44898 | +0.26% | -4.07% to +2.56% | +0.50% | -0.33% | +0.00% | +0.39% |

## change-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +2.85% | +3.35% | +2.60% | -2.56% to +12.48% | -2.76% | -2.52% | -3.24% |
| cycles, user | +5.72% | +5.98% | +4.54% | -6.74% to +21.30% | -5.39% | -4.32% | -5.63% |
| cycles, kernel | +0.96% | +1.42% | +0.47% | -1.80% to +5.03% | -0.95% | -0.47% | -1.40% |
| instructions, user | +1.08% | +1.08% | +1.07% | +1.04% to +1.14% | -1.07% | -1.06% | -1.07% |
| L1 instruction-cache misses, user | +1.48% | +2.43% | +0.12% | -9.10% to +11.55% | -1.46% | -0.12% | -2.34% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 24 | base-p37296 | head-p37296 | 47037 | 48191 | +5.52% | -4.90% to +8.80% | +9.30% | +2.30% | +1.08% | +5.26% |
| 3 | 13 | base-p26176 | head-p26176 | 44323 | 46020 | +4.16% | +2.14% to +5.82% | +6.49% | +2.03% | +1.08% | +4.16% |
| 6 | 10 | base-p30992 | head-p30992 | 44901 | 47551 | +6.56% | -0.47% to +9.88% | +11.67% | +2.53% | +1.07% | +5.40% |
| 7 | 25 | base-p11072 | head-p11072 | 45589 | 48843 | +5.14% | +3.21% to +9.92% | +8.78% | +2.09% | +1.08% | +1.32% |
| 10 | 52 | base-p12976 | head-p12976 | 47848 | 50100 | +5.70% | -5.11% to +9.94% | +9.11% | +1.77% | +1.07% | +2.71% |
| 11 | 42 | base-p12560 | head-p12560 | 47941 | 50229 | +2.97% | +0.31% to +8.08% | +5.90% | +0.34% | +1.09% | +4.66% |
| 14 | 15 | base-p10720 | head-p10720 | 45537 | 47068 | +3.82% | -1.88% to +7.79% | +6.91% | +0.69% | +1.08% | -5.30% |
| 15 | 39 | base-p17376 | head-p17376 | 46981 | 46620 | -0.47% | -1.17% to +0.61% | +0.04% | -1.02% | +1.07% | -0.49% |
| 18 | 11 | base-p736 | head-p736 | 45617 | 48512 | +5.27% | +3.16% to +7.08% | +9.53% | +2.77% | +1.07% | +0.76% |
| 19 | 38 | base-p6672 | head-p6672 | 46766 | 47763 | +1.40% | -0.63% to +10.93% | +3.60% | +0.05% | +1.09% | -1.81% |
| 22 | 30 | base-p31760 | head-p31760 | 44891 | 45056 | -0.31% | -1.13% to +1.65% | +0.14% | +0.09% | +1.08% | -7.02% |
| 23 | 20 | base-p31408 | head-p31408 | 46104 | 46055 | +0.68% | -0.53% to +3.99% | +3.43% | -1.20% | +1.07% | -3.06% |
| 26 | 1 | base-p320 | head-p320 | 45412 | 45959 | +2.43% | -2.05% to +3.23% | +4.30% | +0.28% | +1.08% | -4.99% |
| 27 | 48 | base-p7088 | head-p7088 | 45395 | 46251 | +2.88% | +0.77% to +4.69% | +5.83% | +0.24% | +1.14% | +0.10% |
| 30 | 43 | base-p27360 | head-p27360 | 44570 | 46057 | +3.87% | +2.23% to +8.16% | +9.26% | +0.73% | +1.07% | +3.05% |
| 31 | 14 | base-p36880 | head-p36880 | 44013 | 45672 | +4.33% | +2.64% to +6.26% | +7.59% | +1.82% | +1.07% | -1.93% |
| 34 | 26 | base-p21776 | head-p21776 | 44542 | 46185 | +2.93% | +2.32% to +5.83% | +5.92% | +1.13% | +1.11% | +2.08% |
| 35 | 9 | base-p20288 | head-p20288 | 44457 | 45675 | +2.75% | +0.01% to +4.49% | +6.51% | -0.72% | +1.06% | +2.61% |
| 38 | 33 | base-p26944 | head-p26944 | 44378 | 46204 | +4.72% | +2.72% to +6.22% | +8.70% | +1.89% | +1.09% | +0.44% |
| 39 | 6 | base-p21008 | head-p21008 | 46458 | 52221 | +12.48% | -1.14% to +19.11% | +21.30% | +5.03% | +1.06% | +11.55% |
| 42 | 19 | base-p16608 | head-p16608 | 44276 | 50980 | +9.98% | -1.42% to +16.61% | +17.83% | +3.77% | +1.06% | +1.48% |
| 43 | 7 | base-p35808 | head-p35808 | 47512 | 48084 | +1.08% | -3.51% to +6.23% | +1.51% | +0.47% | +1.05% | +1.59% |
| 46 | 29 | base-p16960 | head-p16960 | 43974 | 45531 | +3.94% | +0.82% to +5.91% | +5.89% | +2.63% | +1.08% | +0.43% |
| 47 | 17 | base-p36160 | head-p36160 | 46206 | 49895 | +7.51% | +4.82% to +11.81% | +12.28% | +4.24% | +1.07% | +6.73% |
| 50 | 12 | base-p15536 | head-p15536 | 43965 | 45870 | +2.79% | -0.76% to +7.78% | +5.94% | +0.39% | +1.09% | -0.11% |
| 51 | 3 | base-p25824 | head-p25824 | 46380 | 47614 | +1.78% | -1.86% to +7.47% | +2.25% | +1.40% | +1.09% | +2.43% |
| 54 | 16 | base-p21424 | head-p21424 | 44837 | 45956 | +3.35% | -0.87% to +4.65% | +4.84% | +2.16% | +1.11% | +1.47% |
| 55 | 27 | base-p36576 | head-p36576 | 44896 | 46679 | +2.85% | +1.56% to +5.57% | +4.54% | +1.91% | +1.05% | -1.17% |
| 58 | 18 | base-p5904 | head-p5904 | 44886 | 45296 | +1.24% | -2.04% to +3.16% | +2.07% | +0.10% | +1.06% | -4.76% |
| 59 | 36 | base-p22192 | head-p22192 | 44697 | 45912 | +2.72% | +1.10% to +4.96% | +6.14% | +0.18% | +1.08% | +1.93% |
| 62 | 31 | base-p1504 | head-p1504 | 44583 | 45225 | +1.54% | +0.21% to +2.45% | +1.68% | +1.42% | +1.09% | +3.75% |
| 63 | 4 | base-p40624 | head-p40624 | 44876 | 46880 | +3.63% | +0.83% to +5.72% | +5.34% | +1.40% | +1.05% | -0.83% |
| 66 | 35 | base-p11488 | head-p11488 | 46432 | 45697 | -2.35% | -8.60% to +2.17% | -2.91% | -1.80% | +1.06% | -1.82% |
| 67 | 8 | base-p5552 | head-p5552 | 44928 | 46264 | +2.31% | +0.12% to +3.35% | +2.84% | +1.88% | +1.04% | +4.52% |
| 70 | 41 | base-p1856 | head-p1856 | 44140 | 47207 | +6.83% | +2.14% to +14.65% | +9.61% | +4.61% | +1.09% | +5.08% |
| 71 | 23 | base-p26592 | head-p26592 | 44974 | 46401 | +3.07% | -3.35% to +6.89% | +5.36% | +1.25% | +1.07% | +2.40% |
| 74 | 47 | base-p33248 | head-p33248 | 46282 | 47443 | +0.81% | -0.82% to +4.99% | +2.07% | +0.82% | +1.09% | -9.10% |
| 75 | 5 | base-p10304 | head-p10304 | 45309 | 45810 | +1.27% | +1.03% to +2.07% | +2.96% | -0.03% | +1.08% | +2.65% |
| 78 | 37 | base-p32832 | head-p32832 | 43158 | 46748 | +8.78% | +4.26% to +13.79% | +13.93% | +4.39% | +1.09% | +5.89% |
| 79 | 2 | base-p15120 | head-p15120 | 44568 | 46496 | +4.90% | +2.14% to +5.20% | +8.21% | +2.24% | +1.10% | +0.12% |
| 82 | 28 | base-p6320 | head-p6320 | 45247 | 46221 | +2.26% | +1.12% to +3.51% | +3.55% | +0.87% | +1.09% | +3.44% |
| 83 | 50 | base-p32528 | head-p32528 | 44625 | 46129 | +2.62% | +0.62% to +7.34% | +5.52% | +0.73% | +1.08% | +4.77% |
| 86 | 21 | base-p1088 | head-p1088 | 44639 | 46356 | +3.02% | +2.35% to +4.57% | +5.98% | +0.99% | +1.07% | -5.08% |
| 87 | 46 | base-p22544 | head-p22544 | 47241 | 49306 | +2.60% | -2.55% to +12.69% | +5.72% | -0.03% | +1.05% | -6.15% |
| 90 | 53 | base-p27712 | head-p27712 | 44602 | 45921 | +2.37% | +1.05% to +4.00% | +4.83% | +0.43% | +1.08% | +3.98% |
| 91 | 40 | base-p32176 | head-p32176 | 46840 | 46088 | -1.77% | -4.36% to +4.08% | -2.78% | -0.91% | +1.07% | +2.17% |
| 94 | 44 | base-p38064 | head-p38064 | 45791 | 46640 | +2.22% | -1.53% to +4.66% | +3.36% | +0.96% | +1.09% | -2.46% |
| 95 | 22 | base-p15888 | head-p15888 | 44934 | 45653 | +0.95% | -0.41% to +2.81% | +3.02% | -0.60% | +1.09% | +2.48% |
| 98 | 32 | base-p16304 | head-p16304 | 44789 | 46089 | +2.64% | +0.34% to +5.10% | +4.27% | +0.08% | +1.06% | -0.45% |
| 99 | 49 | base-p17728 | head-p17728 | 44208 | 45249 | +1.41% | +0.01% to +3.14% | +4.09% | +0.29% | +1.10% | -1.91% |
| 102 | 34 | base-p37648 | head-p37648 | 44476 | 46405 | +3.69% | +2.40% to +11.80% | +7.12% | +2.01% | +1.08% | +7.31% |
| 103 | 51 | base-p2272 | head-p2272 | 43997 | 45899 | +5.06% | +2.29% to +7.78% | +7.84% | +2.37% | +1.08% | +3.96% |
| 106 | 45 | base-p11840 | head-p11840 | 49193 | 47044 | -2.56% | -6.31% to +3.26% | -6.74% | +0.13% | +1.07% | -3.26% |

## Code aligned beyond 16 bytes

`base`: 4498 input sections in `.text` (by alignment: 1: 167, 4: 106, 8: 50, 16: 4175), 0 aligned beyond 16 bytes.

`head`: 4436 input sections in `.text` (by alignment: 1: 167, 4: 106, 8: 50, 16: 4113), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

