# accept-loop-2-default: `close` across placements, the gated run

Run sealed-v2-afdf92f9-1257-456c-ae07-3d00c79fd21a, plan sha256 9305688520df5fc58fffe52d3204784e6d6a04d684faccf783cd957ebac07ee1, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 2f2f139a928f884c5ccef317f1e8bff87db9c4af, head da83629d951e5d774c1367929b99e4f43bebe72a; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121932. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 794bfd01e910d372d16e50c4e5f716c1177fcec1ecead77322f561ab46667ae8, and link-orders.txt).

The workload as the plan declares it: GET /unstaged with Connection: close, a new connection for each short text response, on the kit's example probe: the default runtime path, a current-thread Tokio runtime with the app served by corten::serve_on on the caller's task (serve_on_caller), one listener, the default App (no per_core). Each request wakes the caller's task, which runs the listener's accept loop (serve_listener, not on a worker) beside the app's own wait for shutdown (beside, a shutdown_signal wait): the changed code. On the base each wake makes a new wait for the shutdown channel in the accept loop and polls it, and polls the app's signal wait; on the head each is polled only when its own waker has fired (kinds 1 and 2). This is the kit's example probe and its configuration plain, unchanged; the workload adds only the Connection: close header to the probe's /unstaged route. Class ordinary-shuffled: one short request a connection, no deliberate wait, no pipelining, no compression. Margin only, no reduction is claimed: the counted kit (da83629d95 against 2f2f139a92) counts 29 of its 30 connection-turnover cases 1,177 to 1,286 instructions a connection lower, estimated at under 2.5% of a connection's user plus kernel cycles.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-close, as recorded | 53 of 53 | -0.29% | -0.17% | -0.45% | |
| aa-close, labels swapped | | +0.31% | +0.48% | +0.18% | A/A: **resolved** |
| change-close | 53 of 53 | -0.71% | -0.46% | -0.97% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.06% to +2.82% (standard deviation 0.91%); the change's: -3.26% to +2.97%.

- The margin, `close`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.2e-1, p 0.423; Spearman's correlation with run order rho 0.102, p 0.471; zero inside -0.45% to -0.17%, the 21st to the 33rd sorted median: no)
  - placement medians: standard deviation 0.91%; Shapiro-Wilk p 0.190, Anderson-Darling p 0.298; models kept: normal and smoothed
- +2% of total cycles is +12.31% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 34 of 53 (resolution: 34; margin: 34) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 34 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 34 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 34 | yes | yes |

## aa-close: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.29% | -0.17% | -0.45% | -2.06% to +2.82% | +0.31% | +0.48% | +0.18% |
| cycles, user | -0.45% | +0.31% | -1.19% | -10.66% to +6.98% | +0.45% | +1.47% | -0.30% |
| cycles, kernel | -0.13% | +0.07% | -0.43% | -1.39% to +2.03% | +0.14% | +0.45% | -0.06% |
| instructions, user | +0.01% | +0.06% | -0.07% | -1.08% to +0.89% | -0.01% | +0.07% | -0.06% |
| L1 instruction-cache misses, user | -0.70% | +0.59% | -1.80% | -5.93% to +7.28% | +0.76% | +1.84% | -0.57% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 13 | base-p26176 | base-p38000 | 89971 | 88908 | -1.02% | -3.22% to +0.50% | -3.86% | -0.55% | +0.19% | -1.64% |
| 4 | 31 | base-p1504 | base-p20528 | 90211 | 91992 | +0.40% | -3.06% to +2.91% | +1.02% | +0.33% | +0.11% | +0.66% |
| 5 | 29 | base-p16960 | base-p6256 | 90548 | 90539 | -0.18% | -0.78% to +1.72% | -0.97% | -0.07% | +0.87% | -3.92% |
| 8 | 19 | base-p16608 | base-p6592 | 90315 | 89792 | -0.19% | -2.16% to +0.76% | +1.08% | -0.46% | +0.49% | +4.07% |
| 9 | 20 | base-p31408 | base-p32768 | 90300 | 90332 | -0.36% | -3.87% to +5.82% | +0.41% | -0.50% | -0.98% | +7.28% |
| 12 | 5 | base-p10304 | base-p12880 | 88901 | 89774 | +1.05% | -0.79% to +4.92% | +3.68% | +0.75% | +0.89% | -4.34% |
| 13 | 51 | base-p2272 | base-p21632 | 90277 | 89158 | -1.33% | -1.80% to +1.52% | -1.68% | -1.01% | +0.32% | -3.41% |
| 16 | 44 | base-p38064 | base-p25440 | 91087 | 89199 | -1.90% | -4.05% to +1.87% | -3.21% | -1.39% | +0.72% | -0.08% |
| 17 | 16 | base-p21424 | base-p1840 | 90062 | 89466 | -0.80% | -2.94% to +3.19% | -3.14% | -0.33% | -0.81% | -4.45% |
| 20 | 1 | base-p320 | base-p22848 | 89919 | 90047 | +0.16% | -2.75% to +3.32% | +0.02% | +0.19% | -0.71% | +5.14% |
| 21 | 40 | base-p32176 | base-p35664 | 89085 | 89494 | +0.37% | -1.15% to +1.11% | -0.77% | +0.62% | -0.44% | -4.10% |
| 24 | 38 | base-p6672 | base-p16656 | 90583 | 88948 | -2.02% | -3.46% to +0.86% | -10.66% | +0.19% | +0.01% | -1.80% |
| 25 | 45 | base-p11840 | base-p12848 | 88846 | 89160 | -0.29% | -2.22% to +1.67% | +1.03% | -0.16% | -1.08% | +5.78% |
| 28 | 27 | base-p36576 | base-p31712 | 90201 | 91911 | +2.82% | +0.03% to +5.20% | +6.98% | +2.03% | +0.17% | -2.63% |
| 29 | 7 | base-p35808 | base-p32464 | 89910 | 89003 | -1.48% | -2.90% to +0.22% | -0.45% | -1.22% | -0.10% | -2.75% |
| 32 | 4 | base-p40624 | base-p27648 | 89410 | 89457 | -0.75% | -1.16% to +1.05% | -2.16% | -0.48% | +0.13% | -5.84% |
| 33 | 41 | base-p1856 | base-p23072 | 91213 | 91248 | +1.25% | -4.21% to +3.92% | +4.39% | +0.63% | +0.08% | -3.31% |
| 36 | 26 | base-p21776 | base-p1440 | 89788 | 90116 | -0.80% | -1.37% to +1.18% | -1.84% | +0.16% | -0.43% | -2.82% |
| 37 | 43 | base-p27360 | base-p37920 | 88315 | 88967 | +1.30% | +0.64% to +1.97% | +4.34% | +0.96% | +0.16% | +0.31% |
| 40 | 11 | base-p736 | base-p22496 | 89997 | 90241 | -0.19% | -0.68% to +0.83% | -0.82% | -0.06% | -0.71% | -5.27% |
| 41 | 25 | base-p11072 | base-p16224 | 91299 | 90191 | -1.21% | -6.19% to +0.95% | -2.91% | -0.86% | +0.03% | +4.44% |
| 44 | 12 | base-p15536 | base-p11808 | 88338 | 88337 | -0.47% | -0.91% to +0.89% | -2.72% | -0.03% | +0.01% | +2.99% |
| 45 | 39 | base-p17376 | base-p7248 | 89588 | 88833 | -0.74% | -2.21% to +1.79% | -2.71% | -0.35% | -0.51% | -1.06% |
| 48 | 33 | base-p26944 | base-p39424 | 90073 | 88791 | -0.45% | -1.94% to +0.80% | -1.48% | -0.43% | -0.07% | +1.37% |
| 49 | 46 | base-p22544 | base-p3376 | 90808 | 90684 | -0.45% | -1.10% to +0.84% | +0.41% | -0.55% | +0.12% | -4.61% |
| 52 | 30 | base-p31760 | base-p36528 | 90118 | 89439 | -0.48% | -2.78% to +1.80% | +0.27% | -0.92% | +0.86% | +2.21% |
| 53 | 53 | base-p27712 | base-p40592 | 88648 | 89456 | +0.91% | +0.25% to +2.80% | +3.32% | +0.46% | +0.51% | +2.71% |
| 56 | 35 | base-p11488 | base-p14400 | 88463 | 89057 | +0.49% | -0.40% to +2.15% | +2.47% | +0.48% | +0.05% | +2.57% |
| 57 | 23 | base-p26592 | base-p37584 | 89906 | 90271 | -0.39% | -2.09% to +3.88% | +0.31% | -0.45% | +0.61% | -0.18% |
| 60 | 24 | base-p37296 | base-p26896 | 90531 | 89600 | -0.58% | -3.63% to +2.87% | +1.04% | -0.65% | +0.01% | +4.67% |
| 61 | 3 | base-p25824 | base-p38336 | 91578 | 91158 | -0.40% | -5.85% to +5.24% | -0.08% | -0.52% | +0.04% | +0.67% |
| 64 | 49 | base-p17728 | base-p5696 | 89502 | 89753 | +0.70% | -1.90% to +1.47% | +3.23% | +0.02% | -0.50% | +0.59% |
| 65 | 17 | base-p36160 | base-p32064 | 89881 | 89639 | -0.24% | -3.60% to +4.85% | +2.57% | -0.60% | -0.04% | +1.71% |
| 68 | 21 | base-p1088 | base-p22096 | 89793 | 90060 | +0.30% | -0.98% to +1.88% | +2.25% | +0.12% | +0.64% | +4.71% |
| 69 | 18 | base-p5904 | base-p17280 | 89485 | 88521 | -1.14% | -1.60% to +0.53% | -1.78% | -0.82% | -0.88% | +5.95% |
| 72 | 6 | base-p21008 | base-p2192 | 89802 | 91017 | +0.94% | -0.59% to +9.83% | +1.84% | +0.82% | +0.68% | +1.86% |
| 73 | 2 | base-p15120 | base-p12160 | 89532 | 89171 | -0.17% | -2.20% to +2.09% | -3.51% | +0.50% | -0.23% | +0.09% |
| 76 | 34 | base-p37648 | base-p27008 | 89460 | 88799 | +0.34% | -2.08% to +1.17% | +0.30% | +0.15% | -0.51% | -2.15% |
| 77 | 47 | base-p33248 | base-p31856 | 89650 | 90536 | +1.11% | -2.03% to +3.12% | -1.19% | +1.58% | +0.79% | +1.38% |
| 80 | 42 | base-p12560 | base-p9504 | 89735 | 88651 | -0.34% | -4.31% to +1.28% | -2.51% | +0.07% | -0.48% | -4.76% |
| 81 | 14 | base-p36880 | base-p27312 | 88366 | 88616 | -0.50% | -1.86% to +2.19% | -2.14% | -0.18% | +0.44% | -2.21% |
| 84 | 37 | base-p32832 | base-p29200 | 89204 | 89599 | +0.48% | -3.62% to +3.60% | +0.08% | +0.56% | +0.05% | -4.21% |
| 85 | 8 | base-p5552 | base-p17680 | 93427 | 93115 | -0.73% | -3.34% to +1.55% | -5.42% | -0.66% | -0.37% | -0.45% |
| 88 | 48 | base-p7088 | base-p19312 | 90320 | 89350 | -2.06% | -2.99% to +1.35% | -5.21% | -1.16% | -0.45% | +3.65% |
| 89 | 32 | base-p16304 | base-p12080 | 89347 | 90209 | -0.28% | -0.74% to +4.99% | -1.00% | +0.26% | -0.17% | +1.37% |
| 92 | 9 | base-p20288 | base-p7008 | 89675 | 89690 | +0.26% | -0.64% to +1.53% | +5.03% | -0.60% | -0.11% | -1.40% |
| 93 | 15 | base-p10720 | base-p12528 | 88543 | 88282 | -0.71% | -1.28% to +0.02% | -3.42% | -0.61% | -0.11% | -0.73% |
| 96 | 28 | base-p6320 | base-p16928 | 91660 | 91231 | -0.80% | -1.15% to -0.16% | -3.32% | -0.07% | +0.53% | -0.85% |
| 97 | 10 | base-p30992 | base-p33184 | 89920 | 89942 | +0.07% | -3.27% to +1.84% | -0.79% | +0.24% | +0.03% | -4.32% |
| 100 | 52 | base-p12976 | base-p16256 | 89045 | 88094 | -0.95% | -1.16% to -0.12% | -1.90% | -0.50% | -0.04% | -3.11% |
| 101 | 22 | base-p15888 | base-p11408 | 89049 | 88716 | +0.15% | -1.05% to +0.97% | +2.25% | -0.13% | +0.06% | -0.70% |
| 104 | 50 | base-p32528 | base-p34240 | 88914 | 89471 | +0.24% | -0.91% to +3.02% | +2.76% | -0.24% | -0.05% | -5.93% |
| 105 | 36 | base-p22192 | base-p832 | 90196 | 90756 | +0.99% | -0.14% to +2.27% | +2.16% | +1.49% | -0.41% | -2.90% |

## change-close: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.71% | -0.46% | -0.97% | -3.26% to +2.97% | +0.72% | +0.99% | +0.47% |
| cycles, user | -3.21% | -2.17% | -3.89% | -9.50% to +3.59% | +3.32% | +4.05% | +2.25% |
| cycles, kernel | -0.16% | -0.00% | -0.33% | -2.34% to +2.70% | +0.16% | +0.33% | +0.01% |
| instructions, user | -2.83% | -2.53% | -2.94% | -3.79% to -1.78% | +2.91% | +3.03% | +2.59% |
| L1 instruction-cache misses, user | -3.32% | -2.33% | -4.87% | -10.82% to +4.27% | +3.45% | +5.24% | +2.39% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 13 | base-p26176 | head-p26176 | 89534 | 89595 | +0.07% | -2.96% to +2.17% | -1.67% | +0.41% | -3.38% | -0.91% |
| 3 | 31 | base-p1504 | head-p1504 | 91316 | 89652 | -1.84% | -2.67% to +6.17% | -6.48% | -0.33% | -2.83% | -2.70% |
| 6 | 29 | base-p16960 | head-p16960 | 90223 | 90991 | +0.91% | -2.52% to +3.81% | +0.09% | +0.82% | -3.06% | +1.44% |
| 7 | 19 | base-p16608 | head-p16608 | 90210 | 89471 | -0.49% | -3.21% to -0.34% | -5.81% | +0.35% | -2.98% | -6.07% |
| 10 | 20 | base-p31408 | head-p31408 | 89943 | 90425 | +0.57% | -4.63% to +2.30% | +1.12% | -0.09% | -2.79% | -6.11% |
| 11 | 5 | base-p10304 | head-p10304 | 91471 | 90234 | -1.35% | -1.89% to +0.33% | -3.50% | -0.71% | -2.53% | -8.97% |
| 14 | 51 | base-p2272 | head-p2272 | 90014 | 89140 | -0.46% | -3.22% to +1.90% | -2.12% | -0.14% | -3.67% | -10.82% |
| 15 | 44 | base-p38064 | head-p38064 | 90484 | 90577 | +0.10% | -3.53% to +3.58% | +2.02% | -0.04% | -2.92% | -4.87% |
| 18 | 16 | base-p21424 | head-p21424 | 90070 | 88893 | -1.10% | -1.41% to +0.69% | -2.13% | -0.65% | -1.78% | -5.15% |
| 19 | 1 | base-p320 | head-p320 | 92826 | 90393 | -2.38% | -4.63% to -0.35% | -3.97% | -2.34% | -2.46% | -4.00% |
| 22 | 40 | base-p32176 | head-p32176 | 90293 | 90489 | +0.22% | -6.08% to +2.29% | +1.49% | -0.04% | -2.46% | +0.07% |
| 23 | 38 | base-p6672 | head-p6672 | 90122 | 89635 | -1.01% | -1.10% to +1.47% | -2.17% | -0.01% | -2.17% | -1.97% |
| 26 | 45 | base-p11840 | head-p11840 | 88465 | 88091 | -0.63% | -1.40% to +1.21% | -3.18% | +0.02% | -2.82% | +0.56% |
| 27 | 27 | base-p36576 | head-p36576 | 89208 | 89780 | -0.38% | -0.91% to +1.49% | -3.60% | +0.46% | -2.42% | -5.18% |
| 30 | 7 | base-p35808 | head-p35808 | 89802 | 89857 | +0.02% | -0.95% to +0.64% | -1.53% | +0.06% | -2.72% | -5.46% |
| 31 | 4 | base-p40624 | head-p40624 | 90065 | 88641 | -1.67% | -2.45% to +1.07% | -3.21% | -1.14% | -2.16% | +0.49% |
| 34 | 41 | base-p1856 | head-p1856 | 89240 | 87657 | -1.07% | -2.76% to -0.02% | -5.01% | -0.50% | -2.89% | -9.14% |
| 35 | 26 | base-p21776 | head-p21776 | 90543 | 90426 | -0.71% | -4.82% to +0.48% | -4.21% | -0.29% | -3.44% | -2.06% |
| 38 | 43 | base-p27360 | head-p27360 | 90328 | 89677 | -0.72% | -4.35% to +2.13% | -6.60% | -0.21% | -3.26% | -4.99% |
| 39 | 11 | base-p736 | head-p736 | 91211 | 89973 | -1.30% | -3.91% to -0.16% | -5.00% | -1.07% | -2.93% | -4.37% |
| 42 | 25 | base-p11072 | head-p11072 | 89313 | 88981 | -0.36% | -3.45% to +2.47% | -0.97% | -0.34% | -2.00% | +3.16% |
| 43 | 12 | base-p15536 | head-p15536 | 87902 | 87807 | +0.20% | -0.80% to +0.60% | -3.30% | +0.39% | -2.16% | -4.40% |
| 46 | 39 | base-p17376 | head-p17376 | 88558 | 88883 | +0.37% | -2.90% to +1.91% | -1.52% | +0.74% | -2.99% | -4.92% |
| 47 | 33 | base-p26944 | head-p26944 | 89052 | 89088 | -0.50% | -1.68% to +0.49% | +0.41% | -0.95% | -3.33% | -2.92% |
| 50 | 46 | base-p22544 | head-p22544 | 88906 | 88511 | -1.05% | -2.66% to +0.91% | -4.99% | -0.45% | -3.79% | -8.59% |
| 51 | 30 | base-p31760 | head-p31760 | 90361 | 89099 | -1.89% | -4.09% to -0.83% | -8.23% | -0.27% | -2.20% | +0.52% |
| 54 | 53 | base-p27712 | head-p27712 | 89133 | 89857 | +0.68% | -0.35% to +3.48% | -0.30% | +0.87% | -3.78% | -5.14% |
| 55 | 35 | base-p11488 | head-p11488 | 90486 | 88123 | -3.26% | -6.04% to +4.74% | -7.24% | -2.27% | -1.97% | -7.24% |
| 58 | 23 | base-p26592 | head-p26592 | 89982 | 89587 | -0.18% | -1.32% to +1.11% | -1.54% | +0.08% | -3.09% | -2.31% |
| 59 | 24 | base-p37296 | head-p37296 | 88755 | 91576 | +2.97% | -1.49% to +3.69% | +3.59% | +2.70% | -2.51% | -2.87% |
| 62 | 3 | base-p25824 | head-p25824 | 90058 | 88158 | -2.40% | -2.65% to -1.57% | -8.17% | -1.27% | -2.40% | -6.17% |
| 63 | 49 | base-p17728 | head-p17728 | 89650 | 88374 | -1.89% | -5.17% to -1.06% | -7.89% | -0.90% | -3.30% | -3.32% |
| 66 | 17 | base-p36160 | head-p36160 | 88712 | 89756 | +0.89% | -0.09% to +1.45% | +2.64% | +0.32% | -2.64% | -3.71% |
| 67 | 21 | base-p1088 | head-p1088 | 89331 | 89208 | -0.23% | -0.84% to +1.56% | -1.24% | +0.07% | -2.49% | -2.85% |
| 70 | 18 | base-p5904 | head-p5904 | 89250 | 88514 | -0.74% | -1.86% to +0.22% | -2.95% | -0.31% | -3.34% | -1.96% |
| 71 | 6 | base-p21008 | head-p21008 | 89629 | 89582 | -0.10% | -3.27% to +0.68% | -3.72% | +0.12% | -3.13% | -2.18% |
| 74 | 2 | base-p15120 | head-p15120 | 88710 | 87628 | -0.99% | -4.12% to +1.36% | -2.56% | -0.69% | -2.86% | -5.60% |
| 75 | 34 | base-p37648 | head-p37648 | 90567 | 89385 | -1.61% | -2.01% to -0.45% | -7.80% | +0.04% | -3.22% | -6.97% |
| 78 | 47 | base-p33248 | head-p33248 | 90035 | 90084 | -1.10% | -2.39% to +3.79% | -3.34% | -0.65% | -2.44% | +2.03% |
| 79 | 42 | base-p12560 | head-p12560 | 90861 | 90060 | -1.01% | -2.86% to +3.00% | -6.21% | -0.00% | -2.76% | +0.94% |
| 82 | 14 | base-p36880 | head-p36880 | 88937 | 87594 | -1.57% | -2.51% to +2.90% | -5.73% | -0.76% | -3.19% | -7.90% |
| 83 | 37 | base-p32832 | head-p32832 | 89634 | 88803 | -1.17% | -2.88% to +1.32% | -4.26% | -0.53% | -2.97% | -3.48% |
| 86 | 8 | base-p5552 | head-p5552 | 90720 | 90363 | -0.76% | -1.22% to +0.95% | -0.40% | -0.53% | -2.95% | -3.12% |
| 87 | 48 | base-p7088 | head-p7088 | 89417 | 89108 | +0.33% | -1.19% to +3.60% | +1.19% | +0.16% | -2.06% | +2.12% |
| 90 | 32 | base-p16304 | head-p16304 | 89787 | 89157 | -0.40% | -3.26% to +0.93% | -3.89% | +0.29% | -2.49% | -1.51% |
| 91 | 9 | base-p20288 | head-p20288 | 90367 | 89210 | -0.52% | -2.19% to +1.06% | -1.00% | -0.34% | -2.43% | -1.28% |
| 94 | 15 | base-p10720 | head-p10720 | 89926 | 87835 | -2.16% | -3.19% to -1.42% | -9.50% | -0.62% | -2.94% | -9.20% |
| 95 | 28 | base-p6320 | head-p6320 | 89281 | 88849 | -0.61% | -1.61% to +0.43% | -2.16% | -0.31% | -3.29% | +4.27% |
| 98 | 10 | base-p30992 | head-p30992 | 88570 | 88795 | -0.42% | -1.08% to +1.00% | -2.67% | +0.10% | -2.33% | -1.89% |
| 99 | 52 | base-p12976 | head-p12976 | 89206 | 88808 | -0.93% | -2.96% to +2.42% | -7.47% | +0.52% | -2.91% | -6.38% |
| 102 | 22 | base-p15888 | head-p15888 | 89853 | 90322 | -0.10% | -1.64% to +1.85% | -4.31% | +0.56% | -2.49% | -2.33% |
| 103 | 50 | base-p32528 | head-p32528 | 89839 | 88866 | -0.83% | -2.54% to +4.14% | -3.13% | -0.38% | -3.26% | -1.84% |
| 106 | 36 | base-p22192 | head-p22192 | 89429 | 89196 | -0.97% | -3.16% to +1.68% | -4.83% | -0.16% | -2.38% | -8.42% |

## Code aligned beyond 16 bytes

`base`: 4061 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3757), 0 aligned beyond 16 bytes.

`head`: 4060 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3756), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

