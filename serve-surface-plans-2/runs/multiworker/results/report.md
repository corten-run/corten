# serve-surface-2-multiworker: `multiworker` across placements, the gated run

Run sealed-v2-7acac9b3-484c-4388-954c-848f83d15bbf, plan sha256 d92e88390265f2094dd72b7279e4db2552c570428c4df7a23c3b1c497ccea768, inputs sha256 af819deeefba888232602b67b627a8e60447bf4da70c08c83fba38388a76f25d (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 83e6b8d5f5cbc4631c71a79337b97c8e36e10a2d, head 81f47fdf8ddcf347e595f26220d3a5423c8d48ed; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122911. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 8d18db13b2dacac644729392893e24ed17548a14a6052d58c56e2989235a0dfb, and link-orders.txt).

The workload as the plan declares it: GET /live, a live stream of one fragment that then ends, on one app's router served alone on a Server with a stop of its own and two per-core workers. On the head each stream reads one shared count of the servers that returned, which nothing writes while a server serves, and registers with its thread's own copy of the server's stop; the base does neither (kind 1). The earlier head 01d93d2f10 took a read lock and registered with one signal all workers share, and missed the margin (+2.85%, upper bound +3.35%, evidence/serve-surface-runs). The head also serves a router on the app's connection, which is cheaper before the stream is made, so the reading shows the sum. Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-multiworker, as recorded | 53 of 53 | -0.22% | +0.00% | -0.75% | |
| aa-multiworker, labels swapped | | +0.37% | +0.76% | -0.00% | A/A: **resolved** |
| change-multiworker | 53 of 53 | +0.81% | +1.29% | +0.26% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -5.18% to +3.59% (standard deviation 1.79%); the change's: -7.39% to +5.76%.

- The margin, `multiworker`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -6.9e-2, p 0.695; Spearman's correlation with run order rho -1.6e-1, p 0.258; zero inside -0.75% to +0.00%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.79%; Shapiro-Wilk p 0.545, Anderson-Darling p 0.445; models kept: normal and smoothed
- +2% of total cycles is +4.61% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 40 of 53 (resolution: 36; margin: 40) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 35 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 36 | yes | no |
| Change: margin | 33rd value `< 0.02` | 40 | yes | yes |

## aa-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.22% | +0.00% | -0.75% | -5.18% to +3.59% | +0.37% | +0.76% | -0.00% |
| cycles, user | -0.88% | -0.07% | -1.21% | -8.00% to +6.64% | +0.91% | +1.29% | +0.08% |
| cycles, kernel | -0.28% | +0.26% | -0.66% | -3.04% to +3.12% | +0.31% | +0.66% | -0.25% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.02% to +0.04% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.18% | +0.45% | -1.20% | -4.21% to +6.85% | +0.23% | +1.23% | -0.45% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 25 | base-p11072 | base-p16224 | 44725 | 45127 | +0.59% | -1.55% to +18.18% | +2.36% | -0.43% | +0.00% | +0.45% |
| 4 | 15 | base-p10720 | base-p12528 | 44162 | 45272 | +3.05% | +2.09% to +9.87% | +3.44% | +2.77% | +0.02% | +3.89% |
| 5 | 50 | base-p32528 | base-p34240 | 44069 | 44403 | +0.98% | -1.69% to +3.89% | +1.73% | +0.42% | -0.00% | -0.16% |
| 8 | 51 | base-p2272 | base-p21632 | 44839 | 45472 | +1.76% | -1.50% to +4.07% | +0.85% | +2.04% | +0.01% | +0.93% |
| 9 | 16 | base-p21424 | base-p1840 | 44985 | 45021 | -0.35% | -3.25% to +4.81% | -0.01% | -0.61% | -0.01% | +2.49% |
| 12 | 29 | base-p16960 | base-p6256 | 44993 | 45029 | -0.15% | -1.15% to +1.27% | -1.26% | +0.78% | +0.00% | -0.88% |
| 13 | 8 | base-p5552 | base-p17680 | 47024 | 45036 | -2.58% | -7.04% to +16.69% | -4.57% | -0.99% | +0.00% | +0.54% |
| 16 | 41 | base-p1856 | base-p23072 | 46724 | 46036 | -0.03% | -14.00% to +19.52% | -0.93% | +0.72% | -0.00% | +4.30% |
| 17 | 49 | base-p17728 | base-p5696 | 44956 | 44016 | -1.74% | -5.37% to +0.00% | -2.04% | -1.45% | -0.00% | +4.46% |
| 20 | 9 | base-p20288 | base-p7008 | 45009 | 44501 | -0.78% | -2.78% to -0.50% | -1.21% | -1.03% | +0.00% | -1.94% |
| 21 | 52 | base-p12976 | base-p16256 | 45156 | 44314 | -1.32% | -2.42% to +1.01% | -1.11% | -1.47% | +0.01% | -4.21% |
| 24 | 44 | base-p38064 | base-p25440 | 44371 | 44758 | +1.02% | -1.79% to +4.87% | +1.15% | +0.93% | +0.04% | +3.02% |
| 25 | 17 | base-p36160 | base-p32064 | 44946 | 44467 | -1.55% | -2.54% to +0.32% | -1.54% | -0.97% | -0.01% | +0.75% |
| 28 | 5 | base-p10304 | base-p12880 | 45594 | 45810 | +0.61% | -1.45% to +1.45% | +1.94% | -0.66% | +0.00% | -0.08% |
| 29 | 28 | base-p6320 | base-p16928 | 45759 | 45470 | -0.67% | -2.15% to +0.90% | -0.97% | -0.43% | +0.00% | -0.18% |
| 32 | 4 | base-p40624 | base-p27648 | 44587 | 44557 | +0.35% | -3.06% to +2.54% | -0.88% | +1.29% | -0.00% | +1.92% |
| 33 | 18 | base-p5904 | base-p17280 | 45123 | 46371 | +3.17% | +1.27% to +4.28% | +3.17% | +3.12% | +0.00% | +5.89% |
| 36 | 31 | base-p1504 | base-p20528 | 45509 | 44732 | -1.27% | -2.50% to -0.53% | -3.03% | +0.03% | +0.00% | +1.15% |
| 37 | 22 | base-p15888 | base-p11408 | 44562 | 44800 | +0.90% | +0.19% to +2.81% | +2.07% | +0.40% | -0.01% | +0.59% |
| 40 | 35 | base-p11488 | base-p14400 | 45065 | 44725 | -0.75% | -4.02% to +2.60% | -1.09% | -0.49% | -0.01% | +4.57% |
| 41 | 40 | base-p32176 | base-p35664 | 44504 | 44516 | -0.60% | -2.56% to +0.26% | -0.75% | -0.68% | +0.01% | -3.84% |
| 44 | 3 | base-p25824 | base-p38336 | 44777 | 44107 | -1.72% | -3.61% to +0.23% | -3.54% | -0.31% | +0.01% | -2.82% |
| 45 | 19 | base-p16608 | base-p6592 | 44391 | 43880 | -1.25% | -2.91% to +0.58% | -1.62% | -0.97% | -0.00% | +3.35% |
| 48 | 37 | base-p32832 | base-p29200 | 44571 | 43694 | -1.94% | -2.72% to +0.15% | -2.49% | -0.93% | +0.00% | +0.65% |
| 49 | 20 | base-p31408 | base-p32768 | 43387 | 44141 | +1.84% | -1.99% to +3.88% | +2.45% | +0.79% | +0.01% | +0.10% |
| 52 | 11 | base-p736 | base-p22496 | 44662 | 44792 | +0.25% | -2.44% to +3.35% | +0.31% | +0.22% | -0.01% | -0.64% |
| 53 | 46 | base-p22544 | base-p3376 | 44939 | 44933 | +0.23% | -0.27% to +1.41% | +0.62% | +1.05% | -0.00% | -2.30% |
| 56 | 43 | base-p27360 | base-p37920 | 46244 | 44891 | -2.92% | -4.23% to +3.98% | -3.83% | -2.07% | -0.00% | -1.20% |
| 57 | 47 | base-p33248 | base-p31856 | 44481 | 45202 | +0.15% | -0.28% to +3.45% | -0.43% | +0.60% | +0.00% | -3.28% |
| 60 | 36 | base-p22192 | base-p832 | 44628 | 44832 | +0.00% | -4.73% to +3.31% | +0.13% | -0.10% | +0.00% | -2.59% |
| 61 | 48 | base-p7088 | base-p19312 | 45791 | 45780 | -1.15% | -10.54% to +4.63% | -0.07% | -1.99% | -0.00% | +3.31% |
| 64 | 42 | base-p12560 | base-p9504 | 45382 | 45369 | -0.22% | -2.99% to +4.05% | +0.83% | -1.03% | +0.01% | -2.23% |
| 65 | 13 | base-p26176 | base-p38000 | 45353 | 46001 | -0.06% | -12.30% to +3.11% | -0.45% | +0.26% | +0.01% | -1.31% |
| 68 | 2 | base-p15120 | base-p12160 | 44546 | 44690 | -0.47% | -1.34% to +1.98% | -1.65% | +0.71% | -0.00% | -2.73% |
| 69 | 6 | base-p21008 | base-p2192 | 45176 | 44191 | -3.18% | -4.86% to -0.86% | -5.52% | -1.09% | +0.01% | -1.17% |
| 72 | 26 | base-p21776 | base-p1440 | 44633 | 44267 | -0.60% | -1.40% to +0.49% | -1.00% | +0.24% | -0.02% | -0.77% |
| 73 | 1 | base-p320 | base-p22848 | 44957 | 44916 | +0.28% | -2.55% to +1.07% | -0.08% | +0.46% | +0.00% | -1.76% |
| 76 | 21 | base-p1088 | base-p22096 | 45826 | 43581 | -5.18% | -14.88% to -2.07% | -8.00% | -3.04% | +0.01% | -3.78% |
| 77 | 32 | base-p16304 | base-p12080 | 45112 | 44309 | -1.78% | -3.92% to -0.53% | -2.14% | -1.80% | -0.00% | -3.78% |
| 80 | 30 | base-p31760 | base-p36528 | 44781 | 44724 | -0.08% | -4.99% to +3.47% | +0.16% | -0.28% | +0.00% | +0.32% |
| 81 | 45 | base-p11840 | base-p12848 | 44124 | 45064 | +2.41% | -0.10% to +3.27% | +2.44% | +1.54% | +0.02% | -1.64% |
| 84 | 34 | base-p37648 | base-p27008 | 44399 | 43615 | -2.02% | -3.72% to +0.91% | -2.87% | -1.35% | +0.01% | -1.24% |
| 85 | 7 | base-p35808 | base-p32464 | 45794 | 44385 | -3.32% | -4.44% to -2.20% | -4.27% | -2.63% | -0.01% | +0.07% |
| 88 | 39 | base-p17376 | base-p7248 | 43607 | 45105 | +3.59% | -2.20% to +5.67% | +3.41% | +3.11% | -0.02% | +0.98% |
| 89 | 23 | base-p26592 | base-p37584 | 45236 | 45446 | +0.99% | -2.97% to +1.41% | +1.18% | +0.59% | -0.00% | -2.88% |
| 92 | 27 | base-p36576 | base-p31712 | 44807 | 45649 | +3.45% | +0.32% to +15.77% | +6.64% | +1.91% | -0.01% | +6.85% |
| 93 | 38 | base-p6672 | base-p16656 | 44772 | 43633 | -2.89% | -3.58% to -1.29% | -4.69% | -1.48% | -0.01% | -3.56% |
| 96 | 12 | base-p15536 | base-p11808 | 44764 | 44241 | +0.00% | -4.90% to +0.11% | -1.47% | -0.03% | -0.00% | -1.68% |
| 97 | 24 | base-p37296 | base-p26896 | 45449 | 45051 | -1.26% | -7.12% to +1.91% | -1.92% | -0.75% | -0.01% | +0.82% |
| 100 | 10 | base-p30992 | base-p33184 | 44804 | 45397 | +0.86% | +0.30% to +4.67% | +0.37% | +1.75% | -0.00% | +0.67% |
| 101 | 14 | base-p36880 | base-p27312 | 45211 | 44002 | -2.33% | -3.06% to -0.71% | -3.74% | -1.14% | -0.00% | -3.66% |
| 104 | 33 | base-p26944 | base-p39424 | 44973 | 44861 | +0.27% | -0.78% to +0.53% | -0.57% | +0.62% | -0.01% | -0.87% |
| 105 | 53 | base-p27712 | base-p40592 | 45776 | 44948 | -1.96% | -2.99% to -1.18% | -2.81% | -1.32% | +0.00% | -3.48% |

## change-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.81% | +1.29% | +0.26% | -7.39% to +5.76% | -0.74% | -0.25% | -1.28% |
| cycles, user | +1.16% | +1.86% | +0.57% | -10.64% to +8.40% | -1.14% | -0.55% | -1.82% |
| cycles, kernel | +0.53% | +0.86% | +0.17% | -5.02% to +3.78% | -0.53% | -0.17% | -0.84% |
| instructions, user | +1.06% | +1.06% | +1.06% | +1.04% to +1.09% | -1.05% | -1.04% | -1.05% |
| L1 instruction-cache misses, user | +0.17% | +1.75% | -0.66% | -10.32% to +11.04% | -0.13% | +0.68% | -1.69% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 25 | base-p11072 | head-p11072 | 44141 | 44263 | +0.28% | -1.75% to +2.30% | +1.16% | -0.72% | +1.07% | +0.17% |
| 3 | 15 | base-p10720 | head-p10720 | 44630 | 45149 | +1.08% | -6.04% to +2.72% | +1.33% | +0.89% | +1.05% | +3.99% |
| 6 | 50 | base-p32528 | head-p32528 | 43061 | 45563 | +5.76% | -0.80% to +9.06% | +8.40% | +3.78% | +1.05% | +2.79% |
| 7 | 51 | base-p2272 | head-p2272 | 47137 | 43641 | -7.39% | -19.12% to +3.41% | -10.64% | -4.80% | +1.06% | -10.32% |
| 10 | 16 | base-p21424 | head-p21424 | 44991 | 44584 | -0.30% | -2.53% to +2.85% | +0.83% | -1.33% | +1.05% | -0.55% |
| 11 | 29 | base-p16960 | head-p16960 | 45413 | 45209 | +0.01% | -2.48% to +1.63% | -0.45% | +0.27% | +1.06% | -5.86% |
| 14 | 8 | base-p5552 | head-p5552 | 45486 | 44720 | -1.90% | -4.22% to +5.53% | -2.23% | -1.64% | +1.06% | -2.23% |
| 15 | 41 | base-p1856 | head-p1856 | 45204 | 46558 | +3.36% | -40.05% to +6.08% | +5.09% | +1.83% | +1.06% | +1.75% |
| 18 | 49 | base-p17728 | head-p17728 | 44901 | 44543 | -0.37% | -3.38% to +0.94% | -0.80% | -0.16% | +1.07% | +2.36% |
| 19 | 9 | base-p20288 | head-p20288 | 44917 | 45557 | +0.77% | -2.43% to +6.35% | +1.10% | +0.53% | +1.06% | +6.51% |
| 22 | 52 | base-p12976 | head-p12976 | 45294 | 45887 | +1.78% | +0.08% to +3.61% | +2.89% | +0.73% | +1.06% | +11.04% |
| 23 | 44 | base-p38064 | head-p38064 | 44777 | 45784 | +3.11% | +0.15% to +5.52% | +4.30% | +2.05% | +1.05% | +5.41% |
| 26 | 17 | base-p36160 | head-p36160 | 44212 | 45643 | +3.62% | +1.82% to +3.99% | +7.06% | +0.92% | +1.06% | +5.51% |
| 27 | 5 | base-p10304 | head-p10304 | 45783 | 46527 | +2.47% | -1.34% to +4.39% | +4.52% | +0.87% | +1.05% | -2.54% |
| 30 | 28 | base-p6320 | head-p6320 | 45049 | 45578 | +1.02% | -1.08% to +3.69% | +0.59% | +1.02% | +1.06% | -4.62% |
| 31 | 4 | base-p40624 | head-p40624 | 44705 | 44894 | +0.26% | -6.82% to +1.55% | +0.19% | -0.19% | +1.05% | -1.05% |
| 34 | 18 | base-p5904 | head-p5904 | 45458 | 45380 | +0.50% | -1.38% to +1.75% | +0.90% | +0.20% | +1.06% | -2.57% |
| 35 | 31 | base-p1504 | head-p1504 | 45127 | 45903 | +0.98% | -6.22% to +6.17% | +1.38% | +0.66% | +1.05% | +2.05% |
| 38 | 22 | base-p15888 | head-p15888 | 45251 | 45556 | +1.01% | -1.78% to +3.08% | +1.24% | +0.55% | +1.09% | +3.11% |
| 39 | 35 | base-p11488 | head-p11488 | 44667 | 45144 | +0.93% | +0.75% to +2.17% | +2.16% | +0.53% | +1.06% | +3.87% |
| 42 | 40 | base-p32176 | head-p32176 | 44365 | 44332 | +0.02% | -0.65% to +0.71% | +0.88% | -0.52% | +1.06% | -1.12% |
| 43 | 3 | base-p25824 | head-p25824 | 45121 | 44777 | -0.05% | -3.98% to +0.89% | +0.47% | -0.46% | +1.05% | -2.07% |
| 46 | 19 | base-p16608 | head-p16608 | 45035 | 44427 | -1.35% | -3.10% to +4.23% | -1.32% | -1.37% | +1.05% | -0.47% |
| 47 | 37 | base-p32832 | head-p32832 | 44050 | 45109 | +0.81% | -2.34% to +3.62% | +1.60% | +0.31% | +1.09% | +5.52% |
| 50 | 20 | base-p31408 | head-p31408 | 44313 | 45594 | +2.89% | -0.40% to +4.97% | +5.90% | +0.58% | +1.06% | +3.61% |
| 51 | 11 | base-p736 | head-p736 | 43825 | 44016 | -0.57% | -2.50% to +3.06% | -0.76% | -0.42% | +1.05% | -4.00% |
| 54 | 46 | base-p22544 | head-p22544 | 44377 | 44518 | +1.44% | -1.30% to +4.34% | +0.57% | +1.56% | +1.05% | -3.75% |
| 55 | 43 | base-p27360 | head-p27360 | 45598 | 44584 | -2.18% | -4.77% to -1.06% | -4.16% | -0.93% | +1.06% | -5.03% |
| 58 | 47 | base-p33248 | head-p33248 | 45135 | 45136 | -0.09% | -2.95% to +3.08% | -0.53% | +0.25% | +1.06% | +2.25% |
| 59 | 36 | base-p22192 | head-p22192 | 46253 | 45360 | -1.43% | -7.35% to +0.81% | -2.23% | -0.91% | +1.06% | -0.48% |
| 62 | 48 | base-p7088 | head-p7088 | 45826 | 44815 | -2.36% | -2.96% to -0.34% | -3.18% | -1.21% | +1.06% | -0.90% |
| 63 | 42 | base-p12560 | head-p12560 | 44246 | 44760 | +1.41% | -3.56% to +7.05% | +2.13% | +0.86% | +1.06% | +1.34% |
| 66 | 13 | base-p26176 | head-p26176 | 45972 | 45315 | -2.81% | -3.47% to +0.80% | -4.46% | -1.48% | +1.06% | -0.96% |
| 67 | 2 | base-p15120 | head-p15120 | 44816 | 45560 | +1.71% | -7.39% to +3.62% | +2.74% | +0.91% | +1.09% | +2.08% |
| 70 | 6 | base-p21008 | head-p21008 | 45813 | 45438 | -1.31% | -25.84% to +1.31% | -1.18% | -1.40% | +1.04% | -4.83% |
| 71 | 26 | base-p21776 | head-p21776 | 44181 | 45146 | +2.19% | +0.10% to +4.47% | +2.98% | +1.59% | +1.06% | +0.72% |
| 74 | 1 | base-p320 | head-p320 | 45574 | 45437 | +0.24% | -1.10% to +0.98% | +0.28% | +0.17% | +1.06% | -0.33% |
| 75 | 21 | base-p1088 | head-p1088 | 44833 | 44789 | -0.57% | -2.08% to +2.42% | -0.42% | -0.51% | +1.06% | +2.21% |
| 78 | 32 | base-p16304 | head-p16304 | 44570 | 45050 | +1.29% | -6.55% to +2.76% | +1.86% | +0.87% | +1.06% | -4.43% |
| 79 | 30 | base-p31760 | head-p31760 | 47582 | 44428 | -6.46% | -13.25% to +0.70% | -8.27% | -5.02% | +1.06% | -4.51% |
| 82 | 45 | base-p11840 | head-p11840 | 44527 | 45519 | +2.04% | -0.30% to +8.38% | +2.68% | +1.55% | +1.05% | -6.00% |
| 83 | 34 | base-p37648 | head-p37648 | 44642 | 44827 | +0.42% | -1.87% to +2.15% | +2.32% | -0.80% | +1.04% | +3.35% |
| 86 | 7 | base-p35808 | head-p35808 | 45145 | 43850 | -3.78% | -4.58% to -0.49% | -5.14% | -2.40% | +1.06% | -2.42% |
| 87 | 39 | base-p17376 | head-p17376 | 43762 | 45229 | +3.10% | +2.10% to +6.01% | +5.27% | +2.19% | +1.06% | +0.22% |
| 90 | 23 | base-p26592 | head-p26592 | 44927 | 44877 | +0.48% | -3.22% to +1.06% | -0.08% | +0.91% | +1.07% | +0.17% |
| 91 | 27 | base-p36576 | head-p36576 | 44461 | 45524 | +2.39% | +0.31% to +4.05% | +2.13% | +2.40% | +1.06% | +6.40% |
| 94 | 38 | base-p6672 | head-p6672 | 44283 | 45299 | +1.83% | +0.58% to +2.61% | +1.23% | +2.26% | +1.04% | +3.24% |
| 95 | 12 | base-p15536 | head-p15536 | 43751 | 45182 | +3.27% | +1.51% to +4.14% | +3.32% | +2.79% | +1.05% | -0.66% |
| 98 | 24 | base-p37296 | head-p37296 | 44326 | 45615 | +2.49% | +1.10% to +5.74% | +3.91% | +1.41% | +1.06% | +7.95% |
| 99 | 10 | base-p30992 | head-p30992 | 45201 | 44230 | -2.13% | -3.56% to +0.36% | -2.29% | -1.85% | +1.06% | -2.64% |
| 102 | 14 | base-p36880 | head-p36880 | 44912 | 46018 | +4.10% | -1.11% to +4.54% | +5.07% | +3.19% | +1.05% | +1.43% |
| 103 | 33 | base-p26944 | head-p26944 | 44133 | 45638 | +3.41% | +1.78% to +3.77% | +4.91% | +2.08% | +1.05% | -0.01% |
| 106 | 53 | base-p27712 | head-p27712 | 44620 | 45472 | +2.17% | -1.07% to +2.77% | +3.76% | +0.85% | +1.05% | +2.15% |

## Code aligned beyond 16 bytes

`base`: 4498 input sections in `.text` (by alignment: 1: 167, 4: 106, 8: 50, 16: 4175), 0 aligned beyond 16 bytes.

`head`: 4443 input sections in `.text` (by alignment: 1: 167, 4: 106, 8: 50, 16: 4120), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

