# cpu-boxes-addendum: `planwrite` across placements, the gated run

Run sealed-v2-d39be7d5-cceb-43fb-9435-09a4e94c1e8c, plan sha256 5ef7926ca09028e70906c457dca1064978c37a6d6030792056e03acc0eaa1212, inputs sha256 603f8802854c442743708fb4238002e6fab0ec9b50e02ead94028c05743d9f8a (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base e43df9a240c4ff9c2e4c536ddcd11345d17c2529, head 5aa57c2f28fa528dabde088aa5c8b578f64e2fc3; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121843. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 53f6b710be44d2ca9c49cce350d314e5cedcddc62cf84905d2ccaa313db60124, and link-orders.txt).

The workload as the plan declares it: POST /api/sum/7 with Content-Type: application/json and the body 20, an API's planned write (a Params reader for the id and a Json<u32> body in, Json<u32> out, through the API stages, no middleware, the default policy) on one worker, as the addendum's probe (the multiworker probe with this route and /api/list added) serves it with 1 after the port. Head hands the matched route to the write's URL readers beside the request instead of boxing it in the request's extension map and reading it back from the request's parts, keeps the serialized Vec<u8> in the answer's body instead of making it Bytes (which allocates a shared count for a vector with room to spare), and copies the answer behind its head in the connection; the planned body box holds an enum where it held Bytes, and the thread's spare extension map slot is a Cell<Option<Extensions>> (kind 3). Ordinary class (Choice 72): a short nonwaiting API POST, with no pipelining or Brotli generation.

Answer checks use the generated POST request: 1 reply in order per connection write (request.lua SHA-256 a9a00cc3c2de72857c2be25f7d6800ec612bd65b04b489f5acffbfca889bc509).

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-planwrite, as recorded | 53 of 53 | +0.15% | +0.33% | -0.22% | |
| aa-planwrite, labels swapped | | -0.15% | +0.22% | -0.32% | A/A: **resolved** |
| change-planwrite | 53 of 53 | -1.94% | -1.68% | -2.28% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.26% to +1.80% (standard deviation 0.94%); the change's: -6.25% to +1.05%.

- The margin, `planwrite`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -6.3e-2, p 0.742; Spearman's correlation with run order rho -1.1e-1, p 0.442; zero inside -0.22% to +0.33%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 0.94%; Shapiro-Wilk p 0.211, Anderson-Darling p 0.334; models kept: normal and smoothed
- +2% of total cycles is +6.87% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 35 of 53 (resolution: 35; margin: 35) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 33 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 35 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 33 | yes | no |

## aa-planwrite: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.15% | +0.33% | -0.22% | -2.26% to +1.80% | -0.15% | +0.22% | -0.32% |
| cycles, user | +0.07% | +0.57% | -0.41% | -6.08% to +4.50% | -0.07% | +0.42% | -0.57% |
| cycles, kernel | -0.14% | +0.17% | -0.36% | -2.17% to +1.89% | +0.14% | +0.38% | -0.17% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.01% to +0.01% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.58% | -0.40% | -1.56% | -5.49% to +5.37% | +0.58% | +1.61% | +0.40% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 40 | base-p32176 | base-p35664 | 24841 | 24866 | +0.28% | -1.59% to +2.06% | +1.57% | -0.71% | -0.00% | -0.47% |
| 4 | 49 | base-p17728 | base-p5696 | 24176 | 24475 | +1.25% | -2.92% to +2.66% | +0.21% | +1.89% | -0.00% | +2.97% |
| 5 | 41 | base-p1856 | base-p23072 | 24521 | 24323 | +1.21% | -3.11% to +3.20% | +0.63% | +1.17% | +0.00% | -1.92% |
| 8 | 27 | base-p36576 | base-p31712 | 24342 | 24543 | -0.85% | -1.36% to +5.57% | -1.67% | -0.47% | -0.00% | -0.95% |
| 9 | 12 | base-p15536 | base-p11808 | 24738 | 24284 | -2.03% | -3.59% to -1.16% | -4.86% | -0.69% | +0.00% | +4.18% |
| 12 | 32 | base-p16304 | base-p12080 | 24217 | 24153 | +0.26% | -0.98% to +0.45% | +0.15% | -0.38% | +0.00% | -1.98% |
| 13 | 22 | base-p15888 | base-p11408 | 24495 | 24372 | +0.24% | -1.63% to +1.33% | +1.12% | -0.92% | +0.00% | -3.77% |
| 16 | 39 | base-p17376 | base-p7248 | 24743 | 24831 | -0.36% | -3.09% to +2.11% | -0.06% | -0.34% | +0.00% | -0.10% |
| 17 | 46 | base-p22544 | base-p3376 | 24286 | 24375 | +1.00% | -0.04% to +2.27% | -0.47% | +1.76% | +0.00% | -4.40% |
| 20 | 44 | base-p38064 | base-p25440 | 24681 | 24223 | -1.58% | -4.76% to -0.88% | -6.08% | -0.38% | -0.00% | -5.12% |
| 21 | 7 | base-p35808 | base-p32464 | 24406 | 24333 | -0.56% | -1.55% to +1.47% | -3.01% | +0.29% | -0.00% | -0.57% |
| 24 | 25 | base-p11072 | base-p16224 | 24224 | 24599 | +0.69% | -2.51% to +4.35% | +1.07% | +0.98% | -0.00% | -0.45% |
| 25 | 36 | base-p22192 | base-p832 | 24275 | 24488 | +1.33% | -0.56% to +2.74% | +2.61% | +0.79% | +0.00% | -1.85% |
| 28 | 35 | base-p11488 | base-p14400 | 24372 | 24670 | +1.12% | -0.65% to +9.64% | +0.89% | +1.22% | +0.00% | -3.14% |
| 29 | 5 | base-p10304 | base-p12880 | 24826 | 24464 | -2.26% | -2.63% to +2.00% | -2.50% | -1.67% | -0.00% | +2.78% |
| 32 | 20 | base-p31408 | base-p32768 | 24399 | 24437 | -0.15% | -1.93% to +1.52% | -0.28% | -0.23% | +0.00% | +0.40% |
| 33 | 37 | base-p32832 | base-p29200 | 23936 | 24183 | +1.08% | -2.20% to +1.93% | +3.28% | +0.26% | -0.01% | +4.88% |
| 36 | 26 | base-p21776 | base-p1440 | 24811 | 24737 | -0.30% | -3.18% to +1.90% | -0.82% | -0.08% | -0.00% | +1.13% |
| 37 | 2 | base-p15120 | base-p12160 | 24532 | 24446 | +0.16% | -4.07% to +1.74% | -1.18% | -0.34% | -0.00% | -1.42% |
| 40 | 13 | base-p26176 | base-p38000 | 25015 | 24816 | -0.51% | -5.30% to +2.19% | -0.80% | -0.39% | -0.00% | -1.79% |
| 41 | 31 | base-p1504 | base-p20528 | 25040 | 25121 | +0.32% | -29.21% to +2.07% | +1.37% | -0.14% | -0.00% | -3.16% |
| 44 | 1 | base-p320 | base-p22848 | 24679 | 24817 | +0.64% | -2.20% to +2.07% | -3.35% | +1.37% | -0.00% | -3.74% |
| 45 | 3 | base-p25824 | base-p38336 | 24279 | 24126 | -0.82% | -1.15% to +0.30% | -3.62% | +0.24% | -0.00% | -2.50% |
| 48 | 11 | base-p736 | base-p22496 | 24458 | 24272 | +0.52% | -3.73% to +2.41% | +2.73% | -0.36% | -0.00% | -1.42% |
| 49 | 52 | base-p12976 | base-p16256 | 24791 | 24777 | -0.22% | -0.34% to +0.20% | -0.25% | +0.01% | -0.00% | +2.10% |
| 52 | 30 | base-p31760 | base-p36528 | 24534 | 24645 | +0.47% | +0.22% to +0.77% | +0.57% | +0.32% | -0.00% | -2.53% |
| 53 | 16 | base-p21424 | base-p1840 | 24176 | 24655 | +1.19% | +0.36% to +4.04% | -0.09% | +1.85% | +0.00% | -1.59% |
| 56 | 47 | base-p33248 | base-p31856 | 24937 | 24666 | -0.88% | -3.52% to +0.44% | -1.38% | -0.56% | -0.00% | -1.56% |
| 57 | 34 | base-p37648 | base-p27008 | 24661 | 24772 | +0.53% | -3.54% to +1.30% | -0.85% | -0.39% | -0.00% | -0.58% |
| 60 | 24 | base-p37296 | base-p26896 | 24052 | 24329 | +1.02% | +0.59% to +1.71% | +0.29% | +1.35% | -0.00% | -1.44% |
| 61 | 33 | base-p26944 | base-p39424 | 24352 | 24285 | -0.34% | -1.59% to +3.08% | +1.15% | -1.09% | -0.00% | -0.50% |
| 64 | 4 | base-p40624 | base-p27648 | 24992 | 24894 | -0.40% | -3.11% to +0.04% | -2.08% | +0.23% | +0.00% | -0.40% |
| 65 | 28 | base-p6320 | base-p16928 | 24983 | 24897 | +0.61% | -1.23% to +2.23% | +1.49% | -1.12% | -0.00% | +4.09% |
| 68 | 29 | base-p16960 | base-p6256 | 24366 | 24498 | +0.61% | -2.24% to +5.07% | +2.45% | -0.12% | +0.00% | -2.93% |
| 69 | 19 | base-p16608 | base-p6592 | 24588 | 24389 | -0.81% | -2.10% to +1.44% | -3.42% | +0.52% | -0.00% | -5.49% |
| 72 | 8 | base-p5552 | base-p17680 | 24644 | 24735 | +0.09% | -0.06% to +0.79% | -3.54% | +1.61% | -0.00% | +2.30% |
| 73 | 53 | base-p27712 | base-p40592 | 24428 | 24459 | -0.22% | -1.35% to +2.11% | +0.56% | -0.48% | +0.00% | +1.08% |
| 76 | 23 | base-p26592 | base-p37584 | 24415 | 24780 | +1.80% | -0.56% to +3.13% | +2.25% | +1.58% | +0.00% | -0.55% |
| 77 | 45 | base-p11840 | base-p12848 | 24829 | 24839 | -0.17% | -0.90% to +0.23% | +0.60% | -0.32% | +0.00% | -3.53% |
| 80 | 21 | base-p1088 | base-p22096 | 24619 | 24627 | -0.04% | -4.03% to +2.58% | +0.07% | +0.17% | +0.00% | +2.26% |
| 81 | 15 | base-p10720 | base-p12528 | 24835 | 24273 | -1.95% | -4.04% to -0.95% | -2.14% | -2.17% | -0.00% | +0.58% |
| 84 | 17 | base-p36160 | base-p32064 | 24528 | 24575 | +0.76% | -2.23% to +1.20% | +4.50% | -1.35% | -0.00% | +1.30% |
| 85 | 14 | base-p36880 | base-p27312 | 24724 | 24770 | +0.15% | -0.27% to +0.82% | +0.99% | -0.02% | -0.00% | -2.51% |
| 88 | 48 | base-p7088 | base-p19312 | 24450 | 24133 | -1.57% | -3.27% to +2.63% | -0.50% | -1.50% | +0.01% | -2.01% |
| 89 | 6 | base-p21008 | base-p2192 | 24488 | 24666 | +1.25% | -3.71% to +18.24% | +0.86% | +1.40% | +0.00% | -2.87% |
| 92 | 10 | base-p30992 | base-p33184 | 24790 | 25032 | +0.91% | -0.93% to +2.59% | +3.31% | -0.02% | -0.00% | +4.69% |
| 93 | 50 | base-p32528 | base-p34240 | 24679 | 24786 | +0.33% | -1.59% to +10.17% | +2.33% | -0.46% | +0.01% | +5.37% |
| 96 | 51 | base-p2272 | base-p21632 | 24592 | 24403 | +0.69% | -1.76% to +2.90% | +0.28% | +0.35% | -0.00% | +1.28% |
| 97 | 9 | base-p20288 | base-p7008 | 24984 | 24836 | -0.59% | -3.62% to -0.01% | -0.13% | -1.08% | +0.00% | +2.84% |
| 100 | 38 | base-p6672 | base-p16656 | 24716 | 25047 | -0.09% | -2.96% to +4.88% | +4.42% | -1.64% | +0.00% | -2.03% |
| 101 | 42 | base-p12560 | base-p9504 | 24528 | 24456 | -0.82% | -1.89% to +2.67% | -4.16% | +0.94% | -0.00% | -1.16% |
| 104 | 43 | base-p27360 | base-p37920 | 24994 | 24618 | -1.28% | -3.03% to +1.48% | -1.24% | -0.20% | -0.00% | +0.52% |
| 105 | 18 | base-p5904 | base-p17280 | 24561 | 24381 | -0.74% | -1.80% to +1.58% | -0.41% | -0.50% | -0.00% | +0.63% |

## change-planwrite: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -1.94% | -1.68% | -2.28% | -6.25% to +1.05% | +1.98% | +2.33% | +1.71% |
| cycles, user | -5.78% | -4.99% | -6.25% | -12.70% to -0.06% | +6.14% | +6.67% | +5.27% |
| cycles, kernel | -0.55% | +0.01% | -0.75% | -4.57% to +2.81% | +0.59% | +0.76% | -0.01% |
| instructions, user | -4.76% | -4.76% | -4.76% | -4.76% to -4.74% | +4.99% | +5.00% | +4.99% |
| L1 instruction-cache misses, user | -5.10% | -4.71% | -5.88% | -12.16% to +0.24% | +5.38% | +6.26% | +4.94% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 40 | base-p32176 | head-p32176 | 24568 | 24407 | -1.07% | -2.22% to +1.23% | -5.81% | +0.89% | -4.76% | -7.57% |
| 3 | 49 | base-p17728 | head-p17728 | 24595 | 24256 | -1.54% | -2.68% to +0.08% | -4.99% | +0.50% | -4.76% | -3.35% |
| 6 | 41 | base-p1856 | head-p1856 | 25297 | 23720 | -6.25% | -7.15% to -4.08% | -10.12% | -4.57% | -4.75% | -5.09% |
| 7 | 27 | base-p36576 | head-p36576 | 25037 | 24023 | -4.08% | -6.83% to -2.85% | -12.70% | -0.59% | -4.76% | -6.90% |
| 10 | 12 | base-p15536 | head-p15536 | 24784 | 23875 | -3.75% | -5.12% to -0.96% | -6.25% | -2.54% | -4.75% | -2.07% |
| 11 | 32 | base-p16304 | head-p16304 | 24324 | 24153 | -0.86% | -1.19% to +0.57% | -3.05% | -0.08% | -4.76% | -6.74% |
| 14 | 22 | base-p15888 | head-p15888 | 24420 | 24097 | -2.44% | -4.33% to +1.20% | -6.60% | -0.55% | -4.76% | -8.09% |
| 15 | 39 | base-p17376 | head-p17376 | 24705 | 23501 | -4.24% | -5.90% to +0.01% | -9.27% | -1.87% | -4.76% | -3.62% |
| 18 | 46 | base-p22544 | head-p22544 | 24727 | 23817 | -3.52% | -4.26% to -1.59% | -8.50% | -1.47% | -4.76% | -12.16% |
| 19 | 44 | base-p38064 | head-p38064 | 24061 | 23750 | -0.89% | -3.53% to +0.90% | -4.16% | +0.50% | -4.76% | -3.31% |
| 22 | 7 | base-p35808 | head-p35808 | 24520 | 24043 | -1.89% | -2.90% to -0.91% | -6.82% | +0.05% | -4.76% | -4.60% |
| 23 | 25 | base-p11072 | head-p11072 | 24347 | 24549 | +1.05% | -0.88% to +4.22% | -2.26% | +2.81% | -4.74% | -4.88% |
| 26 | 36 | base-p22192 | head-p22192 | 24238 | 24320 | -0.00% | -2.22% to +0.94% | -1.12% | +0.11% | -4.75% | -3.49% |
| 27 | 35 | base-p11488 | head-p11488 | 24645 | 24099 | -1.95% | -4.62% to +1.36% | -6.94% | -0.80% | -4.76% | -5.92% |
| 30 | 5 | base-p10304 | head-p10304 | 24536 | 24207 | -1.82% | -3.45% to +2.22% | -4.16% | -0.47% | -4.76% | -5.88% |
| 31 | 20 | base-p31408 | head-p31408 | 24453 | 23842 | -2.57% | -3.54% to -0.67% | -7.48% | -0.75% | -4.75% | -6.67% |
| 34 | 37 | base-p32832 | head-p32832 | 24200 | 24197 | +0.25% | -7.89% to +1.42% | -1.58% | +0.99% | -4.75% | -1.26% |
| 35 | 26 | base-p21776 | head-p21776 | 24851 | 24319 | -2.23% | -3.31% to +2.27% | -5.89% | -0.58% | -4.76% | -4.65% |
| 38 | 2 | base-p15120 | head-p15120 | 24435 | 24176 | -1.05% | -6.19% to +1.91% | -6.77% | +1.32% | -4.76% | -5.30% |
| 39 | 13 | base-p26176 | head-p26176 | 24820 | 24300 | -2.29% | -5.02% to +0.59% | -10.11% | +1.35% | -4.75% | -9.18% |
| 42 | 31 | base-p1504 | head-p1504 | 24985 | 24279 | -2.93% | -3.69% to -1.09% | -5.80% | -1.43% | -4.76% | -9.01% |
| 43 | 1 | base-p320 | head-p320 | 24745 | 24235 | -2.38% | -3.79% to -0.16% | -8.58% | +0.24% | -4.76% | -4.46% |
| 46 | 3 | base-p25824 | head-p25824 | 24799 | 24106 | -2.80% | -8.91% to -1.58% | -8.44% | -0.76% | -4.76% | -3.29% |
| 47 | 11 | base-p736 | head-p736 | 24467 | 24546 | +0.62% | -2.05% to +2.29% | -3.52% | +2.06% | -4.76% | -4.69% |
| 50 | 52 | base-p12976 | head-p12976 | 24608 | 23833 | -2.41% | -3.90% to -2.27% | -7.61% | -0.65% | -4.75% | -7.96% |
| 51 | 30 | base-p31760 | head-p31760 | 24041 | 23619 | -1.97% | -3.01% to -0.25% | -5.67% | -0.04% | -4.75% | -5.15% |
| 54 | 16 | base-p21424 | head-p21424 | 24187 | 24181 | +0.16% | -0.30% to +0.25% | -2.55% | +1.02% | -4.76% | +0.24% |
| 55 | 47 | base-p33248 | head-p33248 | 24702 | 23855 | -3.80% | -5.18% to -1.70% | -9.08% | -1.12% | -4.75% | -6.60% |
| 58 | 34 | base-p37648 | head-p37648 | 24419 | 23926 | -1.08% | -5.41% to +0.22% | -4.05% | +0.13% | -4.76% | -2.31% |
| 59 | 24 | base-p37296 | head-p37296 | 24056 | 23781 | -2.06% | -2.39% to +2.86% | -3.13% | -1.82% | -4.75% | -5.39% |
| 62 | 33 | base-p26944 | head-p26944 | 23896 | 23956 | +0.26% | -2.71% to +3.17% | -0.42% | +0.53% | -4.76% | -7.30% |
| 63 | 4 | base-p40624 | head-p40624 | 24382 | 23800 | -2.29% | -3.25% to -0.92% | -4.32% | -0.62% | -4.76% | -2.01% |
| 66 | 28 | base-p6320 | head-p6320 | 24930 | 24494 | -1.75% | -8.53% to +0.83% | -2.57% | -1.43% | -4.76% | -7.38% |
| 67 | 29 | base-p16960 | head-p16960 | 25019 | 24606 | -2.52% | -4.19% to -1.54% | -7.07% | -0.46% | -4.75% | -5.05% |
| 70 | 19 | base-p16608 | head-p16608 | 25363 | 24779 | -1.94% | -3.40% to -1.53% | -7.79% | +0.44% | -4.76% | -4.97% |
| 71 | 8 | base-p5552 | head-p5552 | 24974 | 23901 | -4.40% | -5.73% to -2.27% | -8.72% | -2.45% | -4.76% | -4.71% |
| 74 | 53 | base-p27712 | head-p27712 | 24785 | 24293 | -2.28% | -3.21% to -1.61% | -6.41% | -0.78% | -4.75% | -6.08% |
| 75 | 23 | base-p26592 | head-p26592 | 24758 | 24407 | -2.30% | -3.20% to +2.84% | -0.96% | -2.53% | -4.76% | -5.10% |
| 78 | 45 | base-p11840 | head-p11840 | 24169 | 23902 | -0.53% | -2.69% to +1.42% | -6.49% | +1.37% | -4.76% | -5.57% |
| 79 | 21 | base-p1088 | head-p1088 | 24301 | 24028 | -1.68% | -2.56% to -0.53% | -5.78% | -0.84% | -4.76% | -5.76% |
| 82 | 15 | base-p10720 | head-p10720 | 24734 | 24053 | -2.35% | -3.96% to -0.83% | -5.78% | -1.30% | -4.76% | -9.12% |
| 83 | 17 | base-p36160 | head-p36160 | 24287 | 24099 | -0.51% | -2.35% to +0.12% | -0.06% | -0.68% | -4.76% | -4.02% |
| 86 | 14 | base-p36880 | head-p36880 | 24270 | 23851 | -1.65% | -3.00% to -0.49% | -6.11% | -1.21% | -4.76% | -9.23% |
| 87 | 48 | base-p7088 | head-p7088 | 24330 | 23871 | -1.79% | -2.06% to -0.31% | -6.04% | +0.48% | -4.76% | -8.41% |
| 90 | 6 | base-p21008 | head-p21008 | 24463 | 24287 | -0.55% | -3.04% to +1.25% | -5.14% | +0.51% | -4.76% | -6.70% |
| 91 | 10 | base-p30992 | head-p30992 | 24318 | 24488 | +0.70% | -0.26% to +0.91% | -1.66% | +1.45% | -4.75% | -1.08% |
| 94 | 50 | base-p32528 | head-p32528 | 24411 | 24445 | -0.39% | -0.69% to +2.00% | -1.18% | +0.93% | -4.76% | -6.27% |
| 95 | 51 | base-p2272 | head-p2272 | 24645 | 23609 | -4.56% | -7.04% to -2.87% | -8.01% | -3.46% | -4.76% | -5.00% |
| 98 | 9 | base-p20288 | head-p20288 | 25017 | 24487 | -1.95% | -3.10% to -0.17% | -2.61% | -1.18% | -4.76% | -4.01% |
| 99 | 38 | base-p6672 | head-p6672 | 24443 | 24179 | -1.24% | -2.82% to +0.01% | -5.24% | -0.19% | -4.76% | -7.16% |
| 102 | 42 | base-p12560 | head-p12560 | 25012 | 24497 | -1.79% | -2.76% to -1.11% | -5.36% | -0.85% | -4.75% | -0.99% |
| 103 | 43 | base-p27360 | head-p27360 | 24317 | 24128 | -1.47% | -2.36% to +8.02% | -4.46% | +0.01% | -4.76% | -2.37% |
| 106 | 18 | base-p5904 | head-p5904 | 25078 | 24314 | -4.06% | -6.51% to +2.68% | -4.46% | -3.91% | -4.76% | -3.56% |

## Code aligned beyond 16 bytes

`base`: 4279 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 43, 16: 3973), 0 aligned beyond 16 bytes.

`head`: 4285 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 43, 16: 3979), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

