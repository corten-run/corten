# accept-loop-1: `multiworker` across placements, the gated run

Run sealed-v2-66b8463e-14d3-4850-a170-254ce60ca3d4, plan sha256 c11d99e632f82914b3f7c72b1cce29593b014bf7a8ee2ec37a603a2a7a29aba2, inputs sha256 2a85cdab558757473171f733abcbcf256887273e0db00b41b7082086b86be7b7 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 2f2f139a928f884c5ccef317f1e8bff87db9c4af, head 81a525ab835664fcf37fa0b9b71e189409de7b2f; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121921. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 ebe95eed0255b41ab397a1d7aaeea6baada2218c9417417980c9e5cb34a0f56d, and link-orders.txt).

The workload as the plan declares it: GET /unstaged with Connection: close, a new connection for each short text response, on one shared app with two per-core workers, each accepting from a listening socket of its own (App::per_core_sockets, on both sides). Each request wakes a worker's accept loop, which is the changed code: on the base the loop makes a new wait for shutdown at each accept and polls it, taking the shutdown channel's notification lock and reading its shared state; on the head it polls one wait only when that wait's waker has fired (kinds 1 and 2). Class ordinary-shuffled: one short request a connection, no deliberate wait, no pipelining, no compression. Reduction 0.01, not 0.02: Request Cost counts the saving at -1,324 instructions per connection (text-planned-reset, 19,096 to 17,772; every turnover case of the kit drops 1,282 to 1,332), estimated under 2.5% of a connection's user plus kernel cycles, most of which are the kernel's work to open and close it, so a 2% claim would likely fail on a real saving. The load client does not count connections, so turnover is what the request asks for, not a measured count.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-multiworker, as recorded | 53 of 53 | +0.08% | +0.25% | -0.07% | |
| aa-multiworker, labels swapped | | -0.08% | +0.07% | -0.25% | A/A: **resolved** |
| change-multiworker | 53 of 53 | -0.66% | -0.45% | -0.72% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -1.38% to +2.32% (standard deviation 0.74%); the change's: -1.67% to +1.20%.

- The margin, `multiworker`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -2.5e-1, p 0.086; Spearman's correlation with run order rho -1.1e-1, p 0.436; zero inside -0.07% to +0.25%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 0.74%; Shapiro-Wilk p 0.583, Anderson-Darling p 0.714; models kept: normal and smoothed
- +2% of total cycles is +10.71% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win, a smallest worthwhile reduction of 1.00%: the change's bound -0.45% against -1.00%, the A/A's lower bound -0.07% as recorded and -0.25% with the labels swapped: **reduction not established**.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 36 of 53 (resolution: 34; margin: 34; reduction: 36) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 34 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 33 | yes | no |
| Change: margin | 33rd value `< 0.02` | 33 | yes | no |
| A/A as recorded: reduction | 21st value `> -0.01` | 35 | yes | no |
| A/A labels swapped: reduction | 21st value `> -0.01` | 36 | yes | yes |
| Change: reduction | 33rd value `<= -0.01` | 24 | no | no |

## aa-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.08% | +0.25% | -0.07% | -1.38% to +2.32% | -0.08% | +0.07% | -0.25% |
| cycles, user | -0.24% | +0.30% | -0.48% | -5.06% to +6.17% | +0.24% | +0.52% | -0.29% |
| cycles, kernel | +0.12% | +0.26% | -0.05% | -1.34% to +1.46% | -0.12% | +0.06% | -0.26% |
| instructions, user | +0.15% | +0.29% | +0.08% | -1.00% to +1.58% | -0.15% | -0.08% | -0.29% |
| L1 instruction-cache misses, user | +0.31% | +0.81% | -0.18% | -5.61% to +5.02% | -0.30% | +0.18% | -0.77% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 10 | base-p30992 | base-p33184 | 112837 | 113435 | +0.05% | -1.87% to +3.39% | +2.66% | -0.30% | -1.00% | +2.44% |
| 4 | 51 | base-p2272 | base-p21632 | 113541 | 113468 | -0.26% | -2.82% to +2.06% | -0.48% | -0.21% | -0.23% | -4.55% |
| 5 | 33 | base-p26944 | base-p39424 | 113790 | 113396 | +0.10% | -2.87% to +0.90% | +0.60% | -0.03% | -0.39% | -2.39% |
| 8 | 39 | base-p17376 | base-p7248 | 112964 | 113505 | -0.06% | -0.96% to +2.84% | +0.73% | -0.05% | +0.25% | -0.86% |
| 9 | 32 | base-p16304 | base-p12080 | 114122 | 113228 | -0.78% | -2.00% to -0.17% | -1.23% | -0.62% | -0.47% | +3.16% |
| 12 | 49 | base-p17728 | base-p5696 | 113839 | 114522 | +0.61% | -1.60% to +1.21% | +1.19% | +0.48% | -0.50% | +0.68% |
| 13 | 3 | base-p25824 | base-p38336 | 112664 | 112535 | +0.41% | -0.89% to +0.98% | -0.24% | +0.41% | +0.15% | +0.78% |
| 16 | 53 | base-p27712 | base-p40592 | 113569 | 113660 | -0.27% | -0.45% to +0.62% | -0.85% | -0.11% | +0.09% | -3.86% |
| 17 | 29 | base-p16960 | base-p6256 | 112692 | 113700 | +1.06% | -0.46% to +1.79% | +1.53% | +0.68% | +0.27% | +3.88% |
| 20 | 18 | base-p5904 | base-p17280 | 113442 | 113623 | +0.25% | -1.73% to +0.64% | +0.13% | +0.25% | +0.12% | -0.14% |
| 21 | 21 | base-p1088 | base-p22096 | 113594 | 113752 | +0.05% | -0.33% to +1.78% | -0.72% | +0.30% | +0.37% | -1.16% |
| 24 | 27 | base-p36576 | base-p31712 | 112314 | 113139 | +2.32% | -1.93% to +4.25% | +6.17% | +1.46% | +0.51% | +4.35% |
| 25 | 5 | base-p10304 | base-p12880 | 113768 | 114128 | +0.98% | -1.66% to +1.76% | +0.30% | +1.14% | -0.21% | +3.49% |
| 28 | 7 | base-p35808 | base-p32464 | 114171 | 113610 | -0.99% | -2.60% to -0.29% | -2.40% | -0.71% | -0.83% | +0.75% |
| 29 | 36 | base-p22192 | base-p832 | 113954 | 114070 | +0.43% | -0.86% to +2.55% | +1.39% | +0.21% | +0.43% | +0.60% |
| 32 | 48 | base-p7088 | base-p19312 | 112768 | 113258 | +0.43% | -0.79% to +2.20% | +1.87% | +0.10% | +1.15% | +4.87% |
| 33 | 35 | base-p11488 | base-p14400 | 113616 | 114636 | +0.90% | -1.86% to +2.71% | +3.03% | +0.41% | -0.35% | +4.56% |
| 36 | 25 | base-p11072 | base-p16224 | 114329 | 113974 | -0.39% | -1.30% to +0.66% | -0.92% | -0.22% | +0.29% | +0.22% |
| 37 | 30 | base-p31760 | base-p36528 | 114042 | 113952 | -0.22% | -0.77% to +0.67% | -0.28% | -0.14% | -0.64% | -2.32% |
| 40 | 15 | base-p10720 | base-p12528 | 113899 | 113882 | +0.14% | -3.32% to +0.41% | -2.03% | +0.33% | -0.52% | -0.18% |
| 41 | 4 | base-p40624 | base-p27648 | 113581 | 114614 | +0.87% | -1.28% to +3.64% | +2.34% | +0.44% | +0.97% | +3.26% |
| 44 | 23 | base-p26592 | base-p37584 | 114083 | 112402 | -1.38% | -2.61% to -0.97% | -5.06% | -0.66% | -0.40% | -4.10% |
| 45 | 12 | base-p15536 | base-p11808 | 113558 | 114608 | +0.92% | -0.90% to +3.22% | +1.57% | +0.77% | +0.16% | +2.21% |
| 48 | 47 | base-p33248 | base-p31856 | 113634 | 113521 | +0.18% | -0.41% to +0.75% | +0.72% | +0.14% | +0.29% | +3.79% |
| 49 | 50 | base-p32528 | base-p34240 | 113605 | 113574 | +0.28% | -2.74% to +1.21% | +0.28% | +0.28% | +0.58% | +0.31% |
| 52 | 19 | base-p16608 | base-p6592 | 113648 | 114050 | -0.39% | -1.20% to +1.67% | -0.38% | -0.23% | +0.42% | -0.11% |
| 53 | 13 | base-p26176 | base-p38000 | 113837 | 113610 | -0.17% | -1.22% to +2.56% | -0.65% | +0.12% | +0.09% | -1.01% |
| 56 | 45 | base-p11840 | base-p12848 | 113109 | 114074 | +1.39% | -1.64% to +2.01% | +2.65% | +1.10% | +0.87% | -0.65% |
| 57 | 41 | base-p1856 | base-p23072 | 114189 | 113205 | -1.22% | -1.60% to +1.02% | -1.73% | -1.10% | -0.59% | +1.40% |
| 60 | 8 | base-p5552 | base-p17680 | 113469 | 113496 | +0.13% | -1.74% to +0.28% | +0.29% | -0.09% | +0.37% | -0.81% |
| 61 | 38 | base-p6672 | base-p16656 | 113876 | 113490 | +0.05% | -0.95% to +2.23% | -0.27% | +0.24% | +0.73% | +1.48% |
| 64 | 43 | base-p27360 | base-p37920 | 113912 | 113942 | +0.35% | -0.93% to +3.83% | +0.63% | +0.36% | -0.60% | -0.01% |
| 65 | 46 | base-p22544 | base-p3376 | 113389 | 113082 | -0.59% | -2.21% to +0.71% | -1.07% | -0.48% | +0.50% | -4.94% |
| 68 | 9 | base-p20288 | base-p7008 | 113163 | 113629 | +0.41% | -1.17% to +1.29% | -0.19% | +0.55% | +0.52% | -0.11% |
| 69 | 14 | base-p36880 | base-p27312 | 113150 | 113999 | +0.84% | +0.27% to +1.53% | +2.30% | +0.64% | +0.33% | -3.46% |
| 72 | 44 | base-p38064 | base-p25440 | 113676 | 113576 | -0.43% | -2.43% to +0.62% | -1.98% | -0.07% | +0.62% | -0.72% |
| 73 | 24 | base-p37296 | base-p26896 | 113767 | 113402 | -0.05% | -0.66% to +0.46% | -0.79% | +0.03% | +0.14% | -1.15% |
| 76 | 40 | base-p32176 | base-p35664 | 114147 | 112855 | -1.11% | -1.88% to +0.02% | -0.97% | -1.18% | -0.31% | -2.99% |
| 77 | 11 | base-p736 | base-p22496 | 113674 | 113700 | -0.17% | -1.19% to +0.56% | -0.78% | +0.03% | -0.19% | -5.61% |
| 80 | 17 | base-p36160 | base-p32064 | 114352 | 112913 | -1.28% | -2.72% to -0.84% | -1.64% | -1.34% | +0.08% | -0.53% |
| 81 | 42 | base-p12560 | base-p9504 | 112350 | 113589 | +1.31% | +0.87% to +2.08% | +3.38% | +1.12% | +1.27% | +5.02% |
| 84 | 22 | base-p15888 | base-p11408 | 113758 | 113069 | -0.98% | -1.27% to -0.20% | -3.81% | -0.23% | +0.16% | +0.93% |
| 85 | 16 | base-p21424 | base-p1840 | 113401 | 114064 | +0.50% | -2.20% to +1.84% | -0.24% | +0.67% | +0.81% | +2.65% |
| 88 | 34 | base-p37648 | base-p27008 | 113102 | 112858 | -0.50% | -1.03% to +0.86% | -0.20% | -0.41% | -0.47% | +2.36% |
| 89 | 28 | base-p6320 | base-p16928 | 112813 | 113441 | +0.77% | -0.86% to +0.96% | +0.56% | +0.51% | +1.13% | +3.00% |
| 92 | 20 | base-p31408 | base-p32768 | 116959 | 116287 | -0.40% | -3.18% to +0.23% | -0.61% | -0.43% | -0.32% | +1.26% |
| 93 | 2 | base-p15120 | base-p12160 | 113015 | 114887 | -0.74% | -5.65% to +2.89% | +0.74% | -1.08% | +1.58% | +3.75% |
| 96 | 26 | base-p21776 | base-p1440 | 114039 | 113622 | -0.07% | -0.67% to +0.00% | +1.33% | -0.35% | -0.86% | +0.55% |
| 97 | 6 | base-p21008 | base-p2192 | 112892 | 114224 | +0.95% | +0.27% to +2.70% | +1.76% | +0.79% | +0.45% | -0.60% |
| 100 | 31 | base-p1504 | base-p20528 | 113349 | 114112 | +0.84% | -0.19% to +1.24% | -0.33% | +0.63% | +0.09% | -0.57% |
| 101 | 1 | base-p320 | base-p22848 | 113635 | 113904 | +0.08% | -0.29% to +0.67% | -0.64% | +0.26% | +0.27% | +0.81% |
| 104 | 37 | base-p32832 | base-p29200 | 113795 | 113899 | +0.09% | -2.49% to +0.91% | -1.14% | +0.23% | -0.12% | +0.90% |
| 105 | 52 | base-p12976 | base-p16256 | 113664 | 113529 | -0.12% | -1.52% to +0.04% | -0.98% | +0.03% | -0.55% | -2.37% |

## change-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.66% | -0.45% | -0.72% | -1.67% to +1.20% | +0.66% | +0.73% | +0.45% |
| cycles, user | -2.71% | -2.43% | -3.16% | -5.92% to +0.03% | +2.79% | +3.26% | +2.50% |
| cycles, kernel | -0.10% | +0.10% | -0.25% | -1.03% to +1.46% | +0.10% | +0.25% | -0.10% |
| instructions, user | -3.08% | -2.89% | -3.17% | -4.23% to -1.62% | +3.18% | +3.28% | +2.97% |
| L1 instruction-cache misses, user | -2.20% | -1.68% | -3.15% | -7.79% to +1.33% | +2.25% | +3.26% | +1.71% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 10 | base-p30992 | head-p30992 | 113371 | 112435 | -0.83% | -1.01% to -0.70% | -2.31% | -0.49% | -3.00% | +1.33% |
| 3 | 51 | base-p2272 | head-p2272 | 113244 | 111862 | -0.40% | -3.07% to +0.13% | -3.16% | +0.18% | -2.78% | -6.38% |
| 6 | 33 | base-p26944 | head-p26944 | 114355 | 113142 | -0.84% | -2.51% to -0.21% | -3.34% | -0.44% | -2.64% | -2.67% |
| 7 | 39 | base-p17376 | head-p17376 | 113296 | 112839 | -0.33% | -1.13% to -0.09% | -1.33% | -0.12% | -2.49% | -1.68% |
| 10 | 32 | base-p16304 | head-p16304 | 113943 | 113142 | -0.70% | -1.11% to +0.20% | -3.86% | +0.10% | -2.83% | -7.08% |
| 11 | 49 | base-p17728 | head-p17728 | 113734 | 112951 | -0.69% | -2.21% to +0.15% | -2.15% | -0.36% | -2.47% | -0.71% |
| 14 | 3 | base-p25824 | head-p25824 | 113617 | 112616 | -0.81% | -1.94% to +0.33% | -2.43% | -0.44% | -3.34% | -0.27% |
| 15 | 53 | base-p27712 | head-p27712 | 113687 | 112705 | -0.90% | -3.18% to +0.15% | -2.61% | -0.50% | -3.60% | -5.18% |
| 18 | 29 | base-p16960 | head-p16960 | 114109 | 112895 | -1.02% | -1.73% to -0.44% | -3.83% | -0.26% | -3.50% | -0.53% |
| 19 | 18 | base-p5904 | head-p5904 | 112961 | 112860 | -0.05% | -1.14% to +1.27% | -2.15% | +0.55% | -1.70% | -2.69% |
| 22 | 21 | base-p1088 | head-p1088 | 113432 | 112321 | -1.30% | -1.74% to -0.17% | -3.35% | -0.48% | -2.89% | -1.93% |
| 23 | 27 | base-p36576 | head-p36576 | 112091 | 112495 | +0.33% | -1.46% to +0.49% | -1.57% | +0.52% | -3.19% | -3.71% |
| 26 | 5 | base-p10304 | head-p10304 | 114231 | 113429 | -0.76% | -1.62% to +0.33% | -2.74% | -0.28% | -3.33% | -3.70% |
| 27 | 7 | base-p35808 | head-p35808 | 113799 | 113110 | -0.93% | -1.63% to -0.34% | -3.76% | -0.28% | -2.78% | -1.80% |
| 30 | 36 | base-p22192 | head-p22192 | 112460 | 112979 | -0.28% | -1.19% to +2.29% | -2.06% | +0.18% | -3.45% | -3.44% |
| 31 | 48 | base-p7088 | head-p7088 | 113767 | 113359 | -0.32% | -0.88% to +0.51% | -2.06% | -0.20% | -3.13% | -2.91% |
| 34 | 35 | base-p11488 | head-p11488 | 113162 | 113471 | +0.44% | -1.98% to +2.69% | -0.76% | +0.71% | -3.17% | -0.46% |
| 35 | 25 | base-p11072 | head-p11072 | 113558 | 112666 | -1.04% | -1.22% to -0.34% | -2.40% | -0.88% | -2.80% | -4.69% |
| 38 | 30 | base-p31760 | head-p31760 | 114314 | 113704 | +0.34% | -1.04% to +1.44% | -0.63% | +0.56% | -2.60% | -0.25% |
| 39 | 15 | base-p10720 | head-p10720 | 113412 | 112901 | -0.44% | -1.21% to +0.64% | -2.43% | -0.10% | -2.91% | -0.45% |
| 42 | 4 | base-p40624 | head-p40624 | 114566 | 114126 | -0.45% | -2.01% to +0.38% | -2.98% | +0.14% | -3.10% | -5.20% |
| 43 | 23 | base-p26592 | head-p26592 | 112983 | 113538 | +0.16% | -0.66% to +1.21% | -2.65% | +0.80% | -1.62% | -2.07% |
| 46 | 12 | base-p15536 | head-p15536 | 113113 | 113263 | +0.13% | -2.56% to +0.64% | -3.33% | +0.81% | -3.14% | +0.09% |
| 47 | 47 | base-p33248 | head-p33248 | 113397 | 112137 | -0.87% | -2.29% to +0.36% | -3.58% | -0.25% | -3.72% | -1.62% |
| 50 | 50 | base-p32528 | head-p32528 | 112531 | 113783 | +1.20% | -0.66% to +1.98% | -0.70% | +1.46% | -2.11% | +1.33% |
| 51 | 19 | base-p16608 | head-p16608 | 113678 | 113413 | -0.24% | -0.92% to +1.52% | -1.93% | +0.15% | -3.45% | +0.70% |
| 54 | 13 | base-p26176 | head-p26176 | 113939 | 112390 | -1.50% | -3.09% to -0.71% | -5.13% | -0.72% | -3.61% | -1.86% |
| 55 | 45 | base-p11840 | head-p11840 | 114145 | 112935 | -0.86% | -1.47% to -0.38% | -4.12% | -0.40% | -2.56% | +0.83% |
| 58 | 41 | base-p1856 | head-p1856 | 113756 | 112543 | -1.07% | -3.92% to +0.54% | -5.45% | -0.05% | -3.46% | -3.68% |
| 59 | 8 | base-p5552 | head-p5552 | 113263 | 112527 | -0.65% | -3.40% to +0.11% | -2.00% | -0.35% | -2.73% | -5.70% |
| 62 | 38 | base-p6672 | head-p6672 | 113485 | 112614 | -0.79% | -1.66% to +0.47% | -4.03% | -0.05% | -3.08% | -6.16% |
| 63 | 43 | base-p27360 | head-p27360 | 112957 | 113200 | +0.44% | -0.50% to +2.89% | -1.01% | +0.77% | -2.51% | -4.04% |
| 66 | 46 | base-p22544 | head-p22544 | 113757 | 112242 | -1.36% | -2.18% to -0.26% | -2.71% | -0.80% | -3.15% | -3.15% |
| 67 | 9 | base-p20288 | head-p20288 | 113712 | 112978 | -0.65% | -1.05% to -0.27% | -2.67% | -0.03% | -2.97% | -0.98% |
| 70 | 14 | base-p36880 | head-p36880 | 113645 | 112243 | -1.40% | -2.43% to -0.11% | -4.91% | -0.58% | -3.44% | -0.34% |
| 71 | 44 | base-p38064 | head-p38064 | 114530 | 113580 | -1.09% | -2.95% to +0.29% | -3.33% | -0.56% | -3.47% | -0.83% |
| 74 | 24 | base-p37296 | head-p37296 | 113413 | 112725 | -0.53% | -1.58% to +0.02% | -3.21% | +0.09% | -2.78% | -1.19% |
| 75 | 40 | base-p32176 | head-p32176 | 112982 | 112933 | +0.17% | -0.44% to +1.30% | -1.37% | +0.58% | -3.13% | -0.47% |
| 78 | 11 | base-p736 | head-p736 | 113551 | 112412 | -1.13% | -2.01% to -0.92% | -5.92% | -0.18% | -2.55% | -4.67% |
| 79 | 17 | base-p36160 | head-p36160 | 113971 | 113190 | -0.21% | -5.83% to +1.17% | -2.90% | +0.38% | -3.38% | -7.79% |
| 82 | 42 | base-p12560 | head-p12560 | 113179 | 112890 | -0.66% | -1.51% to +1.13% | -1.80% | -0.33% | -2.64% | -1.22% |
| 83 | 22 | base-p15888 | head-p15888 | 113357 | 111767 | -0.42% | -2.23% to +0.87% | -2.71% | +0.10% | -3.97% | -4.26% |
| 86 | 16 | base-p21424 | head-p21424 | 113506 | 112425 | -0.72% | -2.28% to +1.84% | -1.86% | -0.46% | -3.06% | -2.43% |
| 87 | 34 | base-p37648 | head-p37648 | 112957 | 112512 | -0.26% | -0.97% to +1.89% | -0.68% | -0.12% | -2.82% | -2.05% |
| 90 | 28 | base-p6320 | head-p6320 | 113743 | 111619 | -1.67% | -2.31% to -0.40% | -4.43% | -1.03% | -4.23% | -4.77% |
| 91 | 20 | base-p31408 | head-p31408 | 115851 | 116718 | +0.26% | -2.11% to +2.11% | +0.03% | +0.31% | -3.42% | -6.19% |
| 94 | 2 | base-p15120 | head-p15120 | 113384 | 113008 | -0.48% | -0.94% to +0.22% | -2.96% | -0.04% | -3.48% | -2.20% |
| 95 | 26 | base-p21776 | head-p21776 | 113296 | 112538 | -0.68% | -4.09% to +1.07% | -4.80% | +0.13% | -1.90% | -3.15% |
| 98 | 6 | base-p21008 | head-p21008 | 113471 | 113019 | -0.52% | -2.02% to +0.74% | -3.89% | +0.24% | -3.69% | -5.51% |
| 99 | 31 | base-p1504 | head-p1504 | 114225 | 113476 | -0.72% | -1.32% to -0.26% | -4.39% | +0.20% | -2.98% | -0.42% |
| 102 | 1 | base-p320 | head-p320 | 113185 | 113284 | -0.30% | -0.70% to +0.55% | -2.71% | +0.55% | -2.31% | -5.36% |
| 103 | 37 | base-p32832 | head-p32832 | 113576 | 112657 | -0.81% | -2.48% to +0.77% | -3.16% | -0.27% | -3.76% | -5.15% |
| 106 | 52 | base-p12976 | head-p12976 | 113511 | 113131 | -0.66% | -1.13% to -0.00% | -2.94% | -0.21% | -3.27% | -1.17% |

## Code aligned beyond 16 bytes

`base`: 4042 input sections in `.text` (by alignment: 1: 167, 4: 91, 8: 43, 16: 3741), 0 aligned beyond 16 bytes.

`head`: 4044 input sections in `.text` (by alignment: 1: 167, 4: 91, 8: 43, 16: 3743), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

