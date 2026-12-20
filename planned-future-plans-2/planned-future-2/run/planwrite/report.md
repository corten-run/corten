# planned-future-2: `planwrite` across placements, the gated run

Run sealed-v2-c5d14bfb-2104-461f-a7db-c69cae72d611, plan sha256 991017812e0f2a69e1da11fdefb8a587c46619158798ecda68d6e473bbe5a7a3, inputs sha256 603f8802854c442743708fb4238002e6fab0ec9b50e02ead94028c05743d9f8a (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 501a9c66b2df6f1eb78ff9f578dc39ac0e066895, head 37aa37beb0292488fd46531c5be1d88740248a44; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122021. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 5362143853dfd7d49b48aab0d739ee5a65380b1575f25298c7b3f2c5eaf9df36, and link-orders.txt).

The workload as the plan declares it: POST /api/sum/7 with Content-Type: application/json and the body 20, an API's planned write (a Params reader for the id and a Json<u32> body in, Json<u32> out, through the API stages, no middleware, the default policy) on one worker, as the addendum probe of corten-run/corten#3444 (the multiworker probe with this route and /api/list added, unchanged from evidence/cpu-boxes-addendum-plans) serves it with 1 after the port. Head makes the router's boxed future for a planned write hold the request once, beside the route matched, and has the write plan's future borrow it until the handler's call takes it, where base moved the request into the plan's call and held it again there: the boxed future the router allocates for every planned write is 1,784 bytes from 2,344 (kind 3). No lock, atomic, wake, timer or system call changes. Ordinary class (Choice 72): a short nonwaiting API POST, with no pipelining or Brotli generation.

Answer checks use the generated POST request: 1 reply in order per connection write (request.lua SHA-256 a9a00cc3c2de72857c2be25f7d6800ec612bd65b04b489f5acffbfca889bc509).

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-planwrite, as recorded | 53 of 53 | +0.23% | +0.57% | -0.00% | |
| aa-planwrite, labels swapped | | -0.22% | +0.01% | -0.57% | A/A: **resolved** |
| change-planwrite | 53 of 53 | -0.70% | -0.43% | -0.93% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.99% to +2.80% (standard deviation 1.38%); the change's: -3.59% to +2.62%.

- The margin, `planwrite`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.070, p 0.507; Spearman's correlation with run order rho -2.0e-2, p 0.886; zero inside -0.00% to +0.57%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.38%; Shapiro-Wilk p 0.723, Anderson-Darling p 0.811; models kept: normal and smoothed
- +2% of total cycles is +6.79% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 37 of 53 (resolution: 37; margin: 37) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 36 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 37 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 33 | yes | no |

## aa-planwrite: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.23% | +0.57% | -0.00% | -2.99% to +2.80% | -0.22% | +0.01% | -0.57% |
| cycles, user | +0.11% | +1.57% | -0.25% | -6.96% to +7.26% | -0.11% | +0.26% | -1.53% |
| cycles, kernel | -0.04% | +0.24% | -0.27% | -2.18% to +1.59% | +0.04% | +0.28% | -0.24% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.62% | +1.31% | -0.05% | -7.28% to +10.69% | -0.58% | +0.10% | -1.28% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 8 | base-p5552 | base-p17680 | 26068 | 26390 | +1.37% | +0.99% to +1.71% | +3.26% | +0.53% | +0.00% | +2.25% |
| 4 | 53 | base-p27712 | base-p40592 | 26264 | 26409 | +0.57% | -0.08% to +1.51% | +1.55% | +0.24% | +0.00% | +2.02% |
| 5 | 45 | base-p11840 | base-p12848 | 26349 | 26554 | +0.92% | -1.19% to +1.22% | +0.04% | +0.93% | -0.00% | +0.14% |
| 8 | 11 | base-p736 | base-p22496 | 26012 | 26419 | +2.37% | -1.74% to +3.54% | +4.25% | +1.59% | -0.00% | +2.65% |
| 9 | 2 | base-p15120 | base-p12160 | 26516 | 26484 | -0.00% | -1.87% to +1.29% | -1.56% | +1.13% | +0.00% | -0.28% |
| 12 | 6 | base-p21008 | base-p2192 | 26338 | 25754 | -2.73% | -3.87% to +1.90% | -6.96% | -0.71% | -0.00% | -5.60% |
| 13 | 49 | base-p17728 | base-p5696 | 26516 | 25787 | -2.99% | -4.97% to -0.95% | -5.22% | -1.87% | -0.00% | -1.97% |
| 16 | 52 | base-p12976 | base-p16256 | 26246 | 26174 | +0.09% | -1.10% to +1.12% | +2.29% | -1.51% | -0.00% | -1.85% |
| 17 | 51 | base-p2272 | base-p21632 | 25610 | 26097 | +1.98% | +1.08% to +3.59% | +5.85% | +0.51% | +0.00% | -1.20% |
| 20 | 26 | base-p21776 | base-p1440 | 26564 | 26612 | +0.43% | -0.77% to +0.49% | -0.25% | +0.73% | -0.00% | +4.54% |
| 21 | 36 | base-p22192 | base-p832 | 25753 | 26316 | +1.79% | +0.86% to +3.62% | +2.49% | +1.49% | +0.00% | +0.93% |
| 24 | 37 | base-p32832 | base-p29200 | 26496 | 26592 | +0.08% | -0.50% to +0.87% | +3.01% | -0.36% | -0.00% | -3.30% |
| 25 | 38 | base-p6672 | base-p16656 | 26264 | 25948 | -1.55% | -1.96% to -0.68% | -0.59% | -1.73% | -0.00% | -0.46% |
| 28 | 33 | base-p26944 | base-p39424 | 26217 | 26061 | -0.79% | -3.07% to +0.61% | -1.11% | -0.50% | -0.00% | -3.06% |
| 29 | 47 | base-p33248 | base-p31856 | 26569 | 26366 | -0.71% | -0.87% to -0.44% | -1.91% | -0.13% | -0.00% | -0.92% |
| 32 | 4 | base-p40624 | base-p27648 | 26329 | 25938 | -2.25% | -2.75% to -0.52% | -2.96% | -1.79% | -0.00% | +2.04% |
| 33 | 31 | base-p1504 | base-p20528 | 26197 | 26588 | +0.65% | -1.22% to +1.66% | +0.11% | +0.67% | +0.00% | -7.28% |
| 36 | 34 | base-p37648 | base-p27008 | 26124 | 26326 | +0.23% | -0.36% to +4.32% | +1.57% | +0.29% | +0.00% | +2.63% |
| 37 | 32 | base-p16304 | base-p12080 | 26217 | 26306 | +0.01% | -0.68% to +1.87% | +0.10% | +0.07% | +0.00% | -2.55% |
| 40 | 13 | base-p26176 | base-p38000 | 25973 | 26380 | +2.39% | -0.66% to +3.06% | +7.26% | +0.39% | +0.00% | +2.87% |
| 41 | 42 | base-p12560 | base-p9504 | 26428 | 25856 | -2.05% | -4.05% to -0.15% | -4.06% | -0.41% | +0.00% | -0.05% |
| 44 | 14 | base-p36880 | base-p27312 | 26380 | 25779 | -1.87% | -2.94% to -1.74% | -3.74% | -1.30% | -0.00% | +0.54% |
| 45 | 22 | base-p15888 | base-p11408 | 26270 | 25889 | -1.22% | -1.84% to +1.18% | -1.89% | -0.94% | -0.00% | +0.57% |
| 48 | 3 | base-p25824 | base-p38336 | 25960 | 26567 | +1.92% | -0.15% to +2.53% | +5.67% | +0.21% | +0.00% | +1.01% |
| 49 | 27 | base-p36576 | base-p31712 | 26188 | 26565 | +0.71% | -2.02% to +1.50% | +3.27% | -0.51% | -0.00% | +10.22% |
| 52 | 7 | base-p35808 | base-p32464 | 26604 | 26801 | +2.80% | -0.58% to +5.53% | +6.50% | +0.84% | +0.00% | +10.69% |
| 53 | 17 | base-p36160 | base-p32064 | 26305 | 26042 | -0.46% | -2.33% to +0.19% | -3.56% | +0.40% | -0.00% | -2.72% |
| 56 | 39 | base-p17376 | base-p7248 | 25558 | 26117 | +1.91% | -0.18% to +2.45% | +4.49% | +0.71% | +0.00% | +6.62% |
| 57 | 44 | base-p38064 | base-p25440 | 26552 | 26366 | -0.36% | -3.53% to +1.29% | -2.24% | +0.13% | +0.00% | -1.80% |
| 60 | 35 | base-p11488 | base-p14400 | 26059 | 26034 | +0.87% | -1.90% to +2.94% | -0.97% | +1.01% | +0.00% | -1.59% |
| 61 | 18 | base-p5904 | base-p17280 | 26443 | 26001 | -1.64% | -4.32% to +0.05% | -1.79% | -1.58% | -0.00% | -2.04% |
| 64 | 5 | base-p10304 | base-p12880 | 26112 | 26024 | +0.26% | -3.21% to +1.52% | +1.22% | -0.79% | +0.00% | +4.29% |
| 65 | 29 | base-p16960 | base-p6256 | 25694 | 25913 | +1.04% | -0.25% to +3.56% | +2.27% | +0.55% | +0.00% | -0.68% |
| 68 | 21 | base-p1088 | base-p22096 | 26040 | 26228 | +1.05% | -1.01% to +3.33% | +2.17% | -0.06% | +0.00% | +1.03% |
| 69 | 24 | base-p37296 | base-p26896 | 25984 | 25939 | -0.82% | -1.21% to +0.34% | -0.32% | -1.20% | -0.00% | +0.08% |
| 72 | 28 | base-p6320 | base-p16928 | 26148 | 26521 | +1.09% | -0.29% to +2.82% | +4.99% | -0.17% | +0.00% | +2.91% |
| 73 | 9 | base-p20288 | base-p7008 | 26316 | 26070 | -0.71% | -3.23% to +0.66% | -0.89% | -0.63% | -0.00% | -2.77% |
| 76 | 15 | base-p10720 | base-p12528 | 25737 | 26286 | +1.18% | -0.66% to +2.86% | +4.24% | -0.04% | +0.00% | +6.18% |
| 77 | 41 | base-p1856 | base-p23072 | 25998 | 26350 | +1.44% | -0.43% to +2.70% | +3.88% | +0.44% | +0.00% | +4.60% |
| 80 | 1 | base-p320 | base-p22848 | 25947 | 26198 | +0.30% | -0.34% to +1.96% | +0.27% | +0.58% | -0.00% | +2.80% |
| 81 | 12 | base-p15536 | base-p11808 | 26117 | 26160 | +0.16% | -3.70% to +2.46% | +2.47% | -0.77% | +0.00% | +1.31% |
| 84 | 19 | base-p16608 | base-p6592 | 25954 | 26063 | +0.42% | +0.23% to +1.34% | +0.08% | +0.72% | +0.00% | +0.62% |
| 85 | 46 | base-p22544 | base-p3376 | 26122 | 25982 | -0.55% | -0.80% to +1.90% | +0.17% | -0.42% | -0.00% | +6.65% |
| 88 | 25 | base-p11072 | base-p16224 | 26049 | 26140 | +0.55% | -1.30% to +2.31% | +0.41% | +0.61% | -0.00% | +1.06% |
| 89 | 10 | base-p30992 | base-p33184 | 26683 | 26264 | -1.86% | -3.41% to -0.33% | -5.18% | -0.87% | -0.00% | -3.32% |
| 92 | 30 | base-p31760 | base-p36528 | 26497 | 26330 | -0.90% | -2.91% to +2.67% | -0.93% | -0.04% | -0.00% | +2.36% |
| 93 | 40 | base-p32176 | base-p35664 | 25942 | 25858 | +0.06% | -1.91% to +1.03% | +0.03% | +0.07% | -0.00% | +0.31% |
| 96 | 23 | base-p26592 | base-p37584 | 26013 | 26263 | +1.51% | +0.31% to +2.03% | +3.68% | -0.21% | +0.00% | +0.91% |
| 97 | 20 | base-p31408 | base-p32768 | 26375 | 26159 | -1.11% | -3.51% to +0.48% | -1.05% | -2.18% | -0.00% | -2.38% |
| 100 | 50 | base-p32528 | base-p34240 | 26202 | 26698 | +1.47% | +0.20% to +4.86% | +6.26% | +0.16% | -0.00% | +3.46% |
| 101 | 16 | base-p21424 | base-p1840 | 26213 | 25998 | -1.32% | -4.05% to +0.03% | -3.53% | -0.42% | -0.00% | -0.46% |
| 104 | 43 | base-p27360 | base-p37920 | 26242 | 26076 | -0.75% | -1.52% to +1.73% | -0.24% | -0.27% | -0.00% | +2.44% |
| 105 | 48 | base-p7088 | base-p19312 | 26065 | 26474 | +1.60% | -0.02% to +2.89% | +3.70% | +0.77% | +0.00% | +6.31% |

## change-planwrite: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.70% | -0.43% | -0.93% | -3.59% to +2.62% | +0.71% | +0.94% | +0.44% |
| cycles, user | -1.95% | -1.02% | -2.75% | -9.32% to +6.13% | +2.01% | +2.84% | +1.03% |
| cycles, kernel | -0.16% | +0.28% | -0.43% | -2.17% to +2.05% | +0.16% | +0.44% | -0.28% |
| instructions, user | -1.58% | -1.58% | -1.58% | -1.59% to -1.58% | +1.61% | +1.61% | +1.61% |
| L1 instruction-cache misses, user | -0.14% | +1.05% | -0.97% | -7.40% to +6.56% | +0.26% | +0.98% | -1.01% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 8 | base-p5552 | head-p5552 | 26033 | 25408 | -2.63% | -4.34% to -0.78% | -7.26% | -0.68% | -1.59% | -6.33% |
| 3 | 53 | base-p27712 | head-p27712 | 26314 | 25947 | -1.71% | -2.80% to -0.01% | -5.07% | -0.47% | -1.58% | -6.37% |
| 6 | 45 | base-p11840 | head-p11840 | 26417 | 26122 | -1.12% | -3.13% to +3.42% | -2.59% | -0.50% | -1.58% | -1.18% |
| 7 | 11 | base-p736 | head-p736 | 25622 | 26083 | +1.64% | -1.49% to +3.20% | +1.70% | +1.06% | -1.58% | +4.41% |
| 10 | 2 | base-p15120 | head-p15120 | 26555 | 26348 | -0.94% | -2.97% to +1.47% | -0.99% | -0.92% | -1.58% | +1.47% |
| 11 | 6 | base-p21008 | head-p21008 | 25993 | 26177 | +0.84% | -1.18% to +1.27% | +1.35% | +0.33% | -1.58% | +5.46% |
| 14 | 49 | base-p17728 | head-p17728 | 26322 | 25930 | -1.42% | -2.15% to -0.45% | -2.01% | -0.76% | -1.58% | +0.82% |
| 15 | 52 | base-p12976 | head-p12976 | 26151 | 25730 | -1.50% | -2.63% to -0.26% | -3.90% | -0.55% | -1.58% | -0.67% |
| 18 | 51 | base-p2272 | head-p2272 | 25952 | 25840 | -0.43% | -3.29% to +1.60% | -3.45% | +0.60% | -1.58% | -2.57% |
| 19 | 26 | base-p21776 | head-p21776 | 26389 | 26260 | -0.49% | -2.47% to +3.05% | +2.12% | -1.37% | -1.58% | +4.98% |
| 22 | 36 | base-p22192 | head-p22192 | 25669 | 25913 | +0.91% | -1.80% to +1.60% | +1.24% | +0.54% | -1.58% | -0.76% |
| 23 | 37 | base-p32832 | head-p32832 | 26080 | 25929 | -0.60% | -0.76% to -0.42% | -1.02% | -0.53% | -1.58% | -5.98% |
| 26 | 38 | base-p6672 | head-p6672 | 26285 | 26144 | -0.31% | -2.10% to +0.81% | -2.73% | +0.72% | -1.58% | +1.05% |
| 27 | 33 | base-p26944 | head-p26944 | 25992 | 25879 | -1.14% | -2.09% to +0.39% | -4.64% | +0.32% | -1.58% | -0.78% |
| 30 | 47 | base-p33248 | head-p33248 | 26084 | 26205 | -0.72% | -2.11% to +2.87% | +0.05% | -0.52% | -1.58% | -2.29% |
| 31 | 4 | base-p40624 | head-p40624 | 26237 | 25346 | -3.59% | -5.11% to -2.16% | -5.54% | -2.15% | -1.59% | -1.64% |
| 34 | 31 | base-p1504 | head-p1504 | 26522 | 26464 | -0.09% | -3.33% to +1.83% | -1.68% | +0.57% | -1.58% | -2.06% |
| 35 | 34 | base-p37648 | head-p37648 | 26201 | 26174 | -0.86% | -2.09% to +1.93% | -1.83% | -0.43% | -1.58% | -0.97% |
| 38 | 32 | base-p16304 | head-p16304 | 26413 | 26047 | -0.76% | -1.68% to +0.73% | -3.66% | +0.56% | -1.58% | +3.85% |
| 39 | 13 | base-p26176 | head-p26176 | 26262 | 25890 | -1.57% | -1.90% to +0.16% | -4.65% | -0.16% | -1.58% | +3.81% |
| 42 | 42 | base-p12560 | head-p12560 | 26591 | 26325 | -1.18% | -3.44% to +2.50% | -4.57% | +0.24% | -1.58% | -4.71% |
| 43 | 14 | base-p36880 | head-p36880 | 26249 | 26337 | -0.34% | -1.66% to +1.26% | +0.56% | -0.59% | -1.58% | -3.60% |
| 46 | 22 | base-p15888 | head-p15888 | 26044 | 26318 | +1.15% | -0.09% to +3.95% | +1.16% | +1.15% | -1.58% | +6.56% |
| 47 | 3 | base-p25824 | head-p25824 | 25840 | 25710 | -0.70% | -2.53% to +1.48% | -3.35% | +0.28% | -1.59% | +2.50% |
| 50 | 27 | base-p36576 | head-p36576 | 26611 | 25830 | -2.98% | -4.12% to +0.47% | -5.62% | -1.85% | -1.58% | -1.11% |
| 51 | 7 | base-p35808 | head-p35808 | 26370 | 25983 | -1.35% | -2.80% to +0.49% | -1.78% | -1.00% | -1.58% | -2.72% |
| 54 | 17 | base-p36160 | head-p36160 | 26139 | 25531 | -2.00% | -4.81% to -1.02% | -7.50% | +0.29% | -1.58% | -5.10% |
| 55 | 39 | base-p17376 | head-p17376 | 25879 | 25079 | -3.08% | -4.70% to -1.66% | -5.31% | -2.17% | -1.59% | -4.30% |
| 58 | 44 | base-p38064 | head-p38064 | 26062 | 25977 | -0.73% | -2.44% to +0.68% | -2.24% | -0.11% | -1.58% | -2.20% |
| 59 | 35 | base-p11488 | head-p11488 | 26268 | 26559 | +1.26% | -0.59% to +4.69% | -1.64% | +2.05% | -1.58% | +1.89% |
| 62 | 18 | base-p5904 | head-p5904 | 26273 | 26329 | -0.70% | -1.72% to +2.19% | -2.93% | +0.33% | -1.58% | +1.27% |
| 63 | 5 | base-p10304 | head-p10304 | 25891 | 26017 | +0.07% | -1.33% to +1.23% | +1.78% | -0.61% | -1.58% | -0.26% |
| 66 | 29 | base-p16960 | head-p16960 | 25771 | 25806 | +0.72% | -1.98% to +1.54% | +0.02% | +0.70% | -1.58% | +2.30% |
| 67 | 21 | base-p1088 | head-p1088 | 26367 | 26153 | -0.54% | -3.53% to +0.34% | -4.38% | +0.79% | -1.58% | -0.14% |
| 70 | 24 | base-p37296 | head-p37296 | 26720 | 26153 | -2.78% | -4.40% to -1.28% | -9.32% | -0.28% | -1.59% | -7.40% |
| 71 | 28 | base-p6320 | head-p6320 | 26549 | 26425 | -0.02% | -1.67% to +2.06% | +1.15% | -0.74% | -1.58% | -0.06% |
| 74 | 9 | base-p20288 | head-p20288 | 26409 | 26248 | -0.53% | -2.86% to +1.71% | -1.29% | -0.33% | -1.58% | +0.86% |
| 75 | 15 | base-p10720 | head-p10720 | 26151 | 26557 | +1.96% | -1.13% to +2.72% | +2.87% | +1.47% | -1.58% | +4.27% |
| 78 | 41 | base-p1856 | head-p1856 | 25764 | 25869 | +0.17% | -0.95% to +0.57% | -0.29% | +0.33% | -1.58% | +0.44% |
| 79 | 1 | base-p320 | head-p320 | 26074 | 25765 | -0.37% | -3.14% to +0.05% | -2.75% | +0.45% | -1.58% | -2.89% |
| 82 | 12 | base-p15536 | head-p15536 | 25956 | 26572 | +1.96% | +0.62% to +3.18% | +4.41% | +0.54% | -1.58% | -2.47% |
| 83 | 19 | base-p16608 | head-p16608 | 26520 | 25968 | -2.05% | -3.32% to +1.78% | -6.53% | -0.10% | -1.58% | +3.41% |
| 86 | 46 | base-p22544 | head-p22544 | 26093 | 25597 | -1.61% | -4.16% to -0.54% | -3.95% | -0.63% | -1.58% | +2.49% |
| 87 | 25 | base-p11072 | head-p11072 | 25915 | 25813 | -0.46% | -1.70% to +0.18% | +0.00% | -0.81% | -1.58% | +4.38% |
| 90 | 10 | base-p30992 | head-p30992 | 26719 | 26374 | -0.38% | -3.25% to +0.85% | -0.78% | -0.50% | -1.58% | -3.67% |
| 91 | 30 | base-p31760 | head-p31760 | 26500 | 26127 | -1.51% | -2.77% to +4.27% | -4.53% | +0.17% | -1.58% | -3.49% |
| 94 | 40 | base-p32176 | head-p32176 | 25916 | 26723 | +2.62% | +0.89% to +3.86% | +6.13% | +0.96% | -1.58% | +5.38% |
| 95 | 23 | base-p26592 | head-p26592 | 25990 | 26203 | +0.82% | +0.37% to +1.71% | +0.82% | +0.39% | -1.58% | -0.36% |
| 98 | 20 | base-p31408 | head-p31408 | 26323 | 26066 | -1.57% | -1.59% to +0.96% | -2.64% | -0.84% | -1.58% | +1.96% |
| 99 | 50 | base-p32528 | head-p32528 | 26306 | 26465 | +1.02% | -1.04% to +1.73% | +4.50% | -0.40% | -1.58% | +6.26% |
| 102 | 16 | base-p21424 | head-p21424 | 26156 | 25962 | -0.93% | -2.90% to +0.15% | -1.95% | -0.33% | -1.58% | -0.07% |
| 103 | 43 | base-p27360 | head-p27360 | 26506 | 25941 | -1.05% | -2.92% to -0.04% | -3.66% | -0.39% | -1.58% | +3.14% |
| 106 | 48 | base-p7088 | head-p7088 | 26349 | 26428 | +0.64% | +0.21% to +1.09% | +1.38% | -0.15% | -1.58% | +4.56% |

## Code aligned beyond 16 bytes

`base`: 4332 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 47, 16: 4022), 0 aligned beyond 16 bytes.

`head`: 4332 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 47, 16: 4022), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

