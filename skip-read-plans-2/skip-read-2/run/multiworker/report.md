# skip-read-2: `multiworker` across placements, the gated run

Run sealed-v2-74d28ab5-03fb-4817-97aa-09d0a2626f41, plan sha256 12ff6400bec177ba72ab2c4ceb1a81b2c385f470801a7f4021911f92211f8f7e, inputs sha256 b657d3bf6762844a5a58b0bd06ce8b8c4aa2117bd6d3fe33bed8fbb612fe1a63 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 46ac20be9de4c55c956a7384811cf3985e1a8b15, head 7242a556db504e085954ba9327b6f6f982e8b45a; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121941. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 0bec843049863a2ac59d68675099ab52a55fb24ead362ebbf19fa8062ae7c84d, and link-orders.txt).

The workload as the plan declares it: GET /unstaged, one request a write on 64 kept connections, a short text response answered in the poll its request is read in, on one shared app with two per-core workers (the kit's multiworker probe and workload, App::per_core on both sides). Each request makes the look before its handler, the changed code: on the base it polls the socket, which with the request read and readiness cleared takes the socket's ScheduledIo waiters lock to store the task's waker and loads its readiness; on the head, on a plain TCP socket, it reads the cached readiness once and leaves no waker (kind 1: one waiters lock and one load fewer a request answered in that poll, and one load more where a handler waits, whose look that leaves the waker follows; kind 2: the read side's waker is left only where the handler waits). The two workers share the app and its runtime parts, so a lock or atomic held differently shows here if anywhere. Class ordinary-shuffled: one short request a write, no deliberate wait, no pipelining, no compression. Margin only: no reduction is claimed; the counted saving is about 164 instructions a request, estimated under 1% of a kept request's user plus kernel cycles.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-multiworker, as recorded | 53 of 53 | -0.08% | +0.20% | -0.29% | |
| aa-multiworker, labels swapped | | +0.09% | +0.29% | -0.20% | A/A: **resolved** |
| change-multiworker | 53 of 53 | -0.24% | +0.14% | -0.63% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.03% to +1.68% (standard deviation 1.12%); the change's: -2.89% to +2.55%.

- The margin, `multiworker`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -6.3e-4, p 0.888; Spearman's correlation with run order rho -2.2e-2, p 0.876; zero inside -0.29% to +0.20%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.12%; Shapiro-Wilk p 0.203, Anderson-Darling p 0.406; models kept: normal and smoothed
- +2% of total cycles is +8.98% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 35 of 53 (resolution: 35; margin: 35) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 33 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 35 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 35 | yes | yes |

## aa-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.08% | +0.20% | -0.29% | -3.03% to +1.68% | +0.09% | +0.29% | -0.20% |
| cycles, user | -0.76% | +0.45% | -1.76% | -8.15% to +7.31% | +0.83% | +1.81% | -0.44% |
| cycles, kernel | -0.05% | +0.05% | -0.26% | -1.87% to +1.40% | +0.05% | +0.26% | -0.05% |
| instructions, user | -0.03% | +0.07% | -0.10% | -1.04% to +1.14% | +0.03% | +0.10% | -0.07% |
| L1 instruction-cache misses, user | -0.68% | +0.83% | -2.35% | -8.05% to +6.24% | +1.04% | +2.42% | -0.82% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 50 | base-p32528 | base-p34240 | 28865 | 28972 | +0.37% | -3.19% to +3.49% | +1.08% | +0.17% | +1.14% | +3.00% |
| 4 | 39 | base-p17376 | base-p7248 | 29122 | 29463 | +1.39% | -0.52% to +2.32% | +3.25% | -0.01% | +0.07% | -2.02% |
| 5 | 6 | base-p21008 | base-p2192 | 28786 | 28860 | +0.02% | -0.39% to +2.26% | -0.72% | +0.46% | -0.03% | -3.99% |
| 8 | 24 | base-p37296 | base-p26896 | 29159 | 29159 | +0.32% | -6.53% to +0.57% | -2.77% | +0.60% | -0.08% | -3.19% |
| 9 | 23 | base-p26592 | base-p37584 | 29277 | 28844 | -1.49% | -3.20% to +1.48% | -2.90% | -1.08% | -0.81% | +0.04% |
| 12 | 13 | base-p26176 | base-p38000 | 29571 | 29487 | +0.04% | -1.21% to +1.25% | +0.20% | -0.05% | -0.17% | +5.65% |
| 13 | 4 | base-p40624 | base-p27648 | 29148 | 28949 | -0.52% | -3.08% to +0.88% | -2.12% | -0.15% | -0.55% | -2.52% |
| 16 | 22 | base-p15888 | base-p11408 | 29190 | 29607 | +1.47% | -2.74% to +3.42% | +5.99% | -0.38% | -0.08% | +1.55% |
| 17 | 28 | base-p6320 | base-p16928 | 29251 | 28963 | -1.41% | -3.40% to +1.27% | -4.44% | -0.54% | -0.09% | -3.70% |
| 20 | 44 | base-p38064 | base-p25440 | 28996 | 29282 | +1.11% | +0.65% to +2.12% | +2.84% | +1.18% | +0.08% | +1.20% |
| 21 | 17 | base-p36160 | base-p32064 | 28847 | 29088 | +0.21% | -0.54% to +3.63% | +1.40% | +0.05% | -1.04% | -1.80% |
| 24 | 25 | base-p11072 | base-p16224 | 29453 | 28749 | -2.39% | -2.90% to -1.30% | -6.65% | -1.34% | +0.79% | +1.90% |
| 25 | 20 | base-p31408 | base-p32768 | 28864 | 29265 | +1.53% | -0.34% to +5.24% | +5.88% | +0.31% | -0.19% | +1.38% |
| 28 | 5 | base-p10304 | base-p12880 | 29378 | 29220 | -0.67% | -1.66% to +1.38% | -0.98% | -0.04% | +0.50% | +2.57% |
| 29 | 41 | base-p1856 | base-p23072 | 29528 | 28799 | -3.03% | -4.05% to -1.46% | -8.15% | -1.87% | -0.81% | -1.53% |
| 32 | 19 | base-p16608 | base-p6592 | 28920 | 28726 | -1.05% | -2.39% to +0.18% | -4.65% | -0.53% | -0.54% | -3.05% |
| 33 | 10 | base-p30992 | base-p33184 | 29077 | 28854 | -1.15% | -1.86% to -0.46% | -4.82% | -0.18% | -0.97% | -3.43% |
| 36 | 42 | base-p12560 | base-p9504 | 29406 | 28851 | -1.72% | -4.51% to +0.89% | -5.86% | -0.46% | -0.03% | -1.51% |
| 37 | 11 | base-p736 | base-p22496 | 28854 | 28974 | +0.69% | -0.87% to +2.25% | +5.42% | -0.78% | -0.54% | +1.74% |
| 40 | 53 | base-p27712 | base-p40592 | 28789 | 28572 | -1.56% | -2.32% to +0.68% | -6.65% | -0.04% | +0.84% | -7.71% |
| 41 | 31 | base-p1504 | base-p20528 | 28963 | 29097 | +0.46% | -2.39% to +3.62% | -1.17% | +1.14% | +0.76% | +4.90% |
| 44 | 21 | base-p1088 | base-p22096 | 28887 | 29230 | +1.68% | -1.44% to +1.99% | +1.75% | +1.40% | +0.33% | +3.51% |
| 45 | 14 | base-p36880 | base-p27312 | 29166 | 28960 | -0.75% | -1.23% to -0.08% | -2.86% | -0.01% | +0.81% | +4.12% |
| 48 | 47 | base-p33248 | base-p31856 | 28696 | 28650 | -0.20% | -3.04% to +3.73% | -1.76% | +0.76% | +0.76% | -3.28% |
| 49 | 51 | base-p2272 | base-p21632 | 29423 | 29243 | -0.07% | -4.52% to +1.18% | +0.67% | -0.98% | -0.51% | -3.84% |
| 52 | 33 | base-p26944 | base-p39424 | 28971 | 28612 | -1.09% | -4.16% to +0.81% | -0.33% | -1.30% | +0.21% | -0.61% |
| 53 | 9 | base-p20288 | base-p7008 | 29183 | 29302 | +0.89% | -0.54% to +1.08% | +0.66% | +0.73% | +0.02% | +0.80% |
| 56 | 29 | base-p16960 | base-p6256 | 29310 | 29296 | -0.30% | -1.41% to +4.09% | -0.76% | +0.01% | -0.31% | -0.54% |
| 57 | 43 | base-p27360 | base-p37920 | 29049 | 29201 | +0.60% | -3.17% to +2.74% | +1.14% | +0.46% | -0.02% | -4.20% |
| 60 | 38 | base-p6672 | base-p16656 | 28876 | 29264 | +1.18% | +0.63% to +3.15% | +3.61% | +0.68% | +0.18% | +6.24% |
| 61 | 32 | base-p16304 | base-p12080 | 28830 | 28875 | +0.25% | -0.62% to +0.94% | +0.45% | +0.65% | -0.10% | -2.40% |
| 64 | 36 | base-p22192 | base-p832 | 28838 | 28950 | +0.60% | -1.94% to +1.72% | +2.00% | -0.23% | -0.03% | -4.44% |
| 65 | 3 | base-p25824 | base-p38336 | 28899 | 29326 | +0.80% | -0.24% to +3.59% | -2.53% | +1.40% | -0.35% | +0.83% |
| 68 | 49 | base-p17728 | base-p5696 | 29345 | 28911 | -1.17% | -4.03% to -0.09% | -6.89% | +0.47% | +0.41% | -4.49% |
| 69 | 48 | base-p7088 | base-p19312 | 28887 | 28511 | -1.43% | -2.72% to +2.80% | -1.78% | -0.65% | +0.41% | -3.68% |
| 72 | 27 | base-p36576 | base-p31712 | 29078 | 28734 | -1.18% | -5.18% to +2.72% | -3.49% | -0.51% | -0.71% | -0.68% |
| 73 | 18 | base-p5904 | base-p17280 | 29254 | 29213 | -0.19% | -0.79% to +0.51% | +4.86% | -1.43% | -0.81% | +5.08% |
| 76 | 34 | base-p37648 | base-p27008 | 28979 | 29007 | -0.61% | -1.93% to +2.19% | -1.46% | -0.31% | -0.32% | +1.00% |
| 77 | 1 | base-p320 | base-p22848 | 29060 | 29158 | +0.20% | -1.26% to +0.89% | +1.47% | -0.26% | +0.16% | -0.40% |
| 80 | 2 | base-p15120 | base-p12160 | 28554 | 28757 | -0.24% | -1.39% to +1.39% | -2.12% | +0.38% | +0.64% | +4.45% |
| 81 | 7 | base-p35808 | base-p32464 | 29046 | 29407 | +1.16% | -0.96% to +2.13% | +4.52% | -0.33% | -0.03% | -2.35% |
| 84 | 30 | base-p31760 | base-p36528 | 28910 | 28936 | +0.09% | -1.75% to +3.35% | +2.72% | -0.61% | -0.10% | +4.51% |
| 85 | 40 | base-p32176 | base-p35664 | 29181 | 29180 | -0.08% | -1.18% to +1.92% | -1.58% | +0.73% | +0.69% | -7.25% |
| 88 | 8 | base-p5552 | base-p17680 | 29006 | 29012 | +0.11% | -1.09% to +1.49% | -1.96% | +0.71% | +0.74% | -2.36% |
| 89 | 15 | base-p10720 | base-p12528 | 28558 | 28853 | +1.20% | -0.38% to +2.06% | +7.31% | -1.10% | -0.76% | +4.87% |
| 92 | 46 | base-p22544 | base-p3376 | 29107 | 28925 | -0.24% | -2.19% to +0.45% | -0.10% | -0.44% | -0.40% | -3.20% |
| 93 | 52 | base-p12976 | base-p16256 | 28974 | 28939 | -0.29% | -1.09% to +1.59% | -1.85% | -0.13% | +0.14% | -8.05% |
| 96 | 26 | base-p21776 | base-p1440 | 29147 | 29562 | +1.44% | -0.94% to +2.59% | +1.66% | +1.13% | +0.01% | -1.77% |
| 97 | 35 | base-p11488 | base-p14400 | 29095 | 29560 | +1.42% | +0.63% to +2.97% | +4.54% | +0.79% | +0.25% | +2.96% |
| 100 | 16 | base-p21424 | base-p1840 | 29438 | 28790 | -2.66% | -4.75% to +1.58% | -6.76% | -1.46% | -0.03% | -5.24% |
| 101 | 37 | base-p32832 | base-p29200 | 29556 | 28993 | -1.68% | -4.19% to +0.29% | -7.72% | +0.17% | -0.29% | -2.60% |
| 104 | 45 | base-p11840 | base-p12848 | 29045 | 29057 | -0.39% | -3.37% to +1.54% | +0.28% | -0.58% | -0.28% | +0.85% |
| 105 | 12 | base-p15536 | base-p11808 | 29023 | 29075 | -0.22% | -1.18% to +0.40% | -0.93% | -0.08% | +0.10% | +1.11% |

## change-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.24% | +0.14% | -0.63% | -2.89% to +2.55% | +0.24% | +0.63% | -0.12% |
| cycles, user | -0.68% | +0.01% | -1.78% | -10.37% to +8.81% | +0.69% | +1.83% | -0.01% |
| cycles, kernel | +0.11% | +0.24% | -0.19% | -1.15% to +2.03% | -0.11% | +0.20% | -0.24% |
| instructions, user | -2.01% | -1.93% | -2.08% | -3.15% to -1.10% | +2.05% | +2.12% | +1.99% |
| L1 instruction-cache misses, user | -0.45% | +1.13% | -1.11% | -8.07% to +6.83% | +0.45% | +1.13% | -1.09% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 50 | base-p32528 | head-p32528 | 28960 | 29167 | +0.72% | -2.45% to +4.95% | +3.98% | -0.19% | -2.45% | -1.66% |
| 3 | 39 | base-p17376 | head-p17376 | 29153 | 29254 | +0.32% | -0.64% to +2.46% | +1.06% | +0.11% | -1.97% | +0.77% |
| 6 | 6 | base-p21008 | head-p21008 | 28743 | 29187 | +0.99% | +0.29% to +5.25% | +2.29% | +0.99% | -1.68% | -0.45% |
| 7 | 24 | base-p37296 | head-p37296 | 29103 | 28906 | -1.07% | -2.03% to +1.39% | -2.93% | +0.17% | -2.24% | -0.61% |
| 10 | 23 | base-p26592 | head-p26592 | 29130 | 29110 | -0.80% | -1.91% to +0.92% | -2.82% | -0.30% | -1.72% | +2.71% |
| 11 | 13 | base-p26176 | head-p26176 | 29055 | 29040 | -0.26% | -2.09% to +1.75% | -0.31% | -0.25% | -2.64% | +3.58% |
| 14 | 4 | base-p40624 | head-p40624 | 28991 | 28822 | -0.79% | -1.88% to +1.19% | -1.23% | -0.51% | -1.90% | -6.40% |
| 15 | 22 | base-p15888 | head-p15888 | 29005 | 29025 | +0.08% | -1.68% to +1.85% | +0.72% | +0.38% | -1.93% | -2.05% |
| 18 | 28 | base-p6320 | head-p6320 | 29176 | 28797 | -1.29% | -2.89% to +2.92% | -4.43% | -0.40% | -2.28% | -1.95% |
| 19 | 44 | base-p38064 | head-p38064 | 28860 | 29108 | +0.77% | -0.14% to +2.49% | -0.21% | +0.91% | -1.23% | +3.30% |
| 22 | 17 | base-p36160 | head-p36160 | 29116 | 28711 | -1.66% | -2.46% to +1.82% | -2.95% | -0.88% | -1.88% | -0.11% |
| 23 | 25 | base-p11072 | head-p11072 | 29295 | 28965 | -1.29% | -3.12% to -0.24% | -3.15% | -0.89% | -1.91% | -3.57% |
| 26 | 20 | base-p31408 | head-p31408 | 28935 | 29483 | +2.11% | -0.67% to +3.38% | +1.37% | +1.94% | -1.93% | +5.61% |
| 27 | 5 | base-p10304 | head-p10304 | 29403 | 28803 | -0.71% | -3.39% to +2.66% | -0.79% | -0.67% | -2.20% | +3.21% |
| 30 | 41 | base-p1856 | head-p1856 | 29095 | 29303 | +0.27% | -0.68% to +2.76% | +3.41% | -0.60% | -2.09% | +2.56% |
| 31 | 19 | base-p16608 | head-p16608 | 28940 | 29072 | +1.36% | -0.93% to +2.35% | +0.01% | +2.03% | -1.80% | -0.89% |
| 34 | 10 | base-p30992 | head-p30992 | 29051 | 28982 | -0.24% | -4.36% to +1.71% | -1.78% | +0.19% | -2.64% | -5.83% |
| 35 | 42 | base-p12560 | head-p12560 | 28938 | 28791 | -0.63% | -2.84% to +0.24% | -3.43% | -0.61% | -1.74% | -1.11% |
| 38 | 11 | base-p736 | head-p736 | 28853 | 28664 | -1.22% | -2.27% to +2.98% | -0.69% | -0.78% | -2.19% | +2.69% |
| 39 | 53 | base-p27712 | head-p27712 | 29122 | 28968 | -0.92% | -2.18% to -0.13% | -4.32% | +0.66% | -1.45% | -0.76% |
| 42 | 31 | base-p1504 | head-p1504 | 28985 | 28868 | -0.44% | -1.82% to +1.42% | +0.20% | -0.61% | -2.81% | +6.83% |
| 43 | 21 | base-p1088 | head-p1088 | 28996 | 28959 | -0.14% | -2.32% to +2.06% | -1.16% | +0.15% | -2.05% | +1.13% |
| 46 | 14 | base-p36880 | head-p36880 | 29110 | 28599 | -1.76% | -3.73% to -1.17% | -6.53% | -0.41% | -2.05% | +2.04% |
| 47 | 47 | base-p33248 | head-p33248 | 28923 | 29064 | +0.01% | -1.05% to +1.45% | +3.17% | -0.62% | -2.32% | +1.13% |
| 50 | 51 | base-p2272 | head-p2272 | 29161 | 29735 | +2.55% | +0.13% to +2.80% | +8.81% | +0.68% | -1.63% | -1.29% |
| 51 | 33 | base-p26944 | head-p26944 | 28674 | 28750 | +0.46% | -1.64% to +0.63% | +0.13% | -0.15% | -2.07% | +0.01% |
| 54 | 9 | base-p20288 | head-p20288 | 29044 | 28773 | -0.68% | -3.16% to +2.36% | -3.11% | -0.19% | -2.74% | -3.05% |
| 55 | 29 | base-p16960 | head-p16960 | 28674 | 28910 | +0.91% | -3.04% to +3.29% | +0.32% | +1.08% | -1.55% | +2.63% |
| 58 | 43 | base-p27360 | head-p27360 | 28806 | 28944 | +0.57% | -1.62% to +2.20% | -1.10% | +1.33% | -1.65% | -4.74% |
| 59 | 38 | base-p6672 | head-p6672 | 29057 | 28672 | -1.41% | -2.79% to +1.90% | -5.97% | +0.08% | -1.55% | +2.99% |
| 62 | 32 | base-p16304 | head-p16304 | 28968 | 29345 | +1.06% | -2.32% to +3.70% | +0.95% | +1.14% | -2.06% | +4.06% |
| 63 | 36 | base-p22192 | head-p22192 | 29008 | 28974 | -0.12% | -2.07% to +3.12% | -0.68% | +0.04% | -1.77% | -1.90% |
| 66 | 3 | base-p25824 | head-p25824 | 29227 | 29322 | +0.64% | -0.06% to +2.66% | +1.16% | +0.75% | -1.99% | -0.93% |
| 67 | 49 | base-p17728 | head-p17728 | 29583 | 28868 | -2.89% | -3.53% to +0.75% | -10.37% | +0.24% | -2.30% | -5.40% |
| 70 | 48 | base-p7088 | head-p7088 | 29076 | 29161 | +0.57% | -2.67% to +2.03% | +2.65% | -0.57% | -2.57% | -1.54% |
| 71 | 27 | base-p36576 | head-p36576 | 29160 | 29187 | +0.75% | -2.63% to +2.37% | +1.15% | +0.45% | -2.79% | -2.52% |
| 74 | 18 | base-p5904 | head-p5904 | 29072 | 29086 | -0.74% | -2.23% to +4.85% | -3.61% | +0.25% | -2.01% | -0.79% |
| 75 | 34 | base-p37648 | head-p37648 | 29119 | 29512 | +1.35% | -1.15% to +2.61% | +3.06% | +0.48% | -1.91% | +3.81% |
| 78 | 1 | base-p320 | head-p320 | 28871 | 28834 | -0.47% | -2.35% to +2.29% | +2.02% | -0.96% | -3.15% | +1.73% |
| 79 | 2 | base-p15120 | head-p15120 | 28992 | 28711 | -1.26% | -1.62% to +0.44% | -4.13% | -0.38% | -2.11% | +1.40% |
| 82 | 7 | base-p35808 | head-p35808 | 29068 | 28600 | -0.77% | -2.69% to -0.62% | -3.30% | -0.30% | -2.37% | -3.36% |
| 83 | 30 | base-p31760 | head-p31760 | 28442 | 28972 | +1.36% | +1.11% to +2.51% | +3.63% | +0.88% | -2.08% | +3.52% |
| 86 | 40 | base-p32176 | head-p32176 | 29074 | 28979 | -0.58% | -1.43% to +0.45% | -0.06% | -1.15% | -1.99% | +4.89% |
| 87 | 8 | base-p5552 | head-p5552 | 28982 | 28584 | -1.78% | -2.53% to +0.25% | -7.88% | +0.47% | -1.21% | -8.07% |
| 90 | 15 | base-p10720 | head-p10720 | 28703 | 29061 | +1.38% | -0.36% to +2.79% | +5.36% | +0.32% | -2.13% | +1.88% |
| 91 | 46 | base-p22544 | head-p22544 | 28758 | 28879 | +0.14% | -1.38% to +2.23% | +1.83% | +0.20% | -2.00% | -2.41% |
| 94 | 52 | base-p12976 | head-p12976 | 29221 | 28992 | -0.35% | -3.67% to +0.27% | -5.25% | +0.76% | -1.10% | -0.06% |
| 95 | 26 | base-p21776 | head-p21776 | 29394 | 29068 | -1.25% | -2.38% to +1.19% | -2.91% | -0.63% | -1.99% | +3.34% |
| 98 | 35 | base-p11488 | head-p11488 | 28984 | 29260 | +0.95% | -1.39% to +2.21% | -0.16% | +1.02% | -1.63% | -6.79% |
| 99 | 16 | base-p21424 | head-p21424 | 29230 | 28739 | -1.72% | -4.27% to -0.17% | -5.32% | -0.85% | -2.09% | -5.12% |
| 102 | 37 | base-p32832 | head-p32832 | 29276 | 29218 | -0.68% | -3.41% to +0.54% | -4.30% | +0.03% | -2.02% | -7.23% |
| 103 | 45 | base-p11840 | head-p11840 | 29223 | 29367 | +0.18% | -1.07% to +1.32% | -0.51% | +0.38% | -2.25% | -5.23% |
| 106 | 12 | base-p15536 | head-p15536 | 29218 | 29275 | -0.14% | -0.63% to +1.09% | -2.09% | +0.18% | -1.74% | +0.19% |

## Code aligned beyond 16 bytes

`base`: 4167 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 45, 16: 3859), 0 aligned beyond 16 bytes.

`head`: 4167 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 45, 16: 3859), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

