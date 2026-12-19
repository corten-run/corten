# skip-read-1: `pipelined` across placements, the gated run

Run sealed-v2-362f7f9e-3533-4cf9-a31e-825fa8fb1356, plan sha256 a49b6b5bf21acd13abe493d1d99a90931b5aca051e5adeee517bdc5ac991f600, inputs sha256 926e8c63f931d0105b7f75f4be7fe1a7a56b81ed68cc804649c877a48f80b242 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 2f2f139a928f884c5ccef317f1e8bff87db9c4af, head 873593888b79b3ab207aee431eefd096fafc5439; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 62 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121923. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 38th smallest of the 62 placement medians and the lower bound the 25th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 14bbd0d329f5f2475d8065c8cbb6414b8aeb70139e7a4b9a33c1adca7cc3c069, and link-orders.txt).

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, 16 identical requests written together on a kept connection (batch 16). Every request but the last of a write has the next one unread behind it, so its look is the polling one on both sides, as before; the last request's look is the plain one on the head. The control for the change on a pipeline. On the head, the look for the client's end before each handler is polled leaves no waker with the plain TCP socket on Linux when nothing is unread (kind 2: it changes the connection's socket handling, and when the read side's waker is left); on the base it polls the socket and leaves the waker. Margin only: no reduction is claimed, since the counted saving, 164 instructions a request, is estimated at under 1% of a keep-alive request's user plus kernel cycles. Class pipeline-shuffled: requests are written before their answers are read.

Answer checks use the generated GET request: 16 replies in order per connection write (request.lua SHA-256 398a05e02c63c7d98bf31c739da863b3e69094742a4516881bb014be7376addd).

K = 62 is fixed by the declared PR class pipeline-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-pipelined, as recorded | 62 of 62 | +0.05% | +0.62% | -0.51% | |
| aa-pipelined, labels swapped | | -0.04% | +0.51% | -0.62% | A/A: **resolved** |
| change-pipelined | 62 of 62 | +0.82% | +1.43% | -0.02% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -6.35% to +7.76% (standard deviation 3.17%); the change's: -5.90% to +7.53%.

- The margin, `pipelined`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.138, p 0.216; Spearman's correlation with run order rho 0.073, p 0.571; zero inside -0.51% to +0.62%, the 25th to the 38th sorted median: yes)
  - placement medians: standard deviation 3.17%; Shapiro-Wilk p 0.422, Anderson-Darling p 0.243; models kept: normal and smoothed
- +2% of total cycles is +2.87% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 55 of 62 (resolution: 53; margin: 55) if the remaining placements are valid. All 62 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 38th value `< 0.02` | 46 | yes | no |
| A/A labels swapped: resolution | 38th value `< 0.02` | 53 | yes | no |
| Change: margin | 38th value `< 0.02` | 55 | yes | yes |

## aa-pipelined: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.05% | +0.62% | -0.51% | -6.35% to +7.76% | -0.04% | +0.51% | -0.62% |
| cycles, user | +0.21% | +0.57% | -0.83% | -8.43% to +10.29% | -0.20% | +0.83% | -0.57% |
| cycles, kernel | +0.02% | +0.19% | -0.42% | -1.96% to +2.35% | -0.01% | +0.43% | -0.19% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.01% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.86% | +0.86% | -4.22% | -16.39% to +33.48% | +0.90% | +4.40% | -0.85% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 43 | base-p27360 | base-p37920 | 4245 | 4324 | +1.94% | -1.17% to +2.94% | +2.17% | +0.61% | +0.00% | +2.29% |
| 4 | 54 | base-p38416 | base-p27984 | 4295 | 4359 | +1.50% | -1.37% to +3.60% | +2.41% | -0.62% | +0.00% | -5.94% |
| 5 | 10 | base-p30992 | base-p33184 | 4172 | 4250 | +1.37% | -1.82% to +4.84% | +3.08% | -1.96% | -0.00% | -4.22% |
| 8 | 59 | base-p18144 | base-p4192 | 4289 | 4295 | +0.48% | -1.63% to +1.13% | +0.36% | +0.45% | -0.00% | -6.70% |
| 9 | 21 | base-p1088 | base-p22096 | 4231 | 4094 | -3.19% | -5.70% to +3.03% | -4.80% | +1.11% | -0.00% | -16.39% |
| 12 | 24 | base-p37296 | base-p26896 | 4143 | 4243 | +2.46% | -0.61% to +5.22% | +2.77% | +1.75% | +0.00% | -12.74% |
| 13 | 35 | base-p11488 | base-p14400 | 4374 | 4280 | -2.00% | -5.93% to -1.41% | -3.24% | +0.59% | -0.00% | -8.31% |
| 16 | 4 | base-p40624 | base-p27648 | 4361 | 4086 | -6.24% | -9.68% to -0.11% | -8.43% | -1.13% | -0.00% | -12.31% |
| 17 | 31 | base-p1504 | base-p20528 | 3997 | 4241 | +6.16% | +0.57% to +12.62% | +8.21% | +1.72% | +0.01% | -3.30% |
| 20 | 18 | base-p5904 | base-p17280 | 4108 | 4273 | +4.07% | -0.47% to +8.76% | +5.79% | +0.18% | +0.00% | +13.61% |
| 21 | 52 | base-p12976 | base-p16256 | 4238 | 4257 | +0.11% | -1.10% to +2.51% | +0.28% | -0.32% | +0.00% | +3.43% |
| 24 | 42 | base-p12560 | base-p9504 | 4298 | 4263 | -0.19% | -2.17% to +2.09% | -0.04% | -0.58% | +0.00% | -5.34% |
| 25 | 19 | base-p16608 | base-p6592 | 4340 | 4293 | -0.66% | -6.57% to -0.33% | -1.69% | +1.60% | -0.00% | -3.71% |
| 28 | 15 | base-p10720 | base-p12528 | 4197 | 4208 | -0.13% | -5.37% to +5.28% | +0.39% | -1.34% | -0.00% | -2.47% |
| 29 | 29 | base-p16960 | base-p6256 | 4281 | 4228 | -1.92% | -2.14% to -0.30% | -2.53% | +0.19% | -0.00% | +3.95% |
| 32 | 41 | base-p1856 | base-p23072 | 4095 | 4070 | -0.57% | -6.68% to +4.88% | -0.86% | +0.04% | -0.00% | -4.25% |
| 33 | 23 | base-p26592 | base-p37584 | 4260 | 4235 | -0.59% | -8.90% to +10.33% | -0.84% | +0.01% | -0.00% | -1.13% |
| 36 | 48 | base-p7088 | base-p19312 | 4325 | 4287 | -0.51% | -1.81% to +1.70% | -0.83% | -0.84% | -0.00% | +16.12% |
| 37 | 53 | base-p27712 | base-p40592 | 4264 | 4070 | -4.55% | -8.25% to +0.62% | -6.47% | -0.66% | -0.00% | +19.30% |
| 40 | 51 | base-p2272 | base-p21632 | 4213 | 4240 | +0.34% | +0.07% to +3.22% | +1.55% | -1.79% | +0.00% | +7.73% |
| 41 | 32 | base-p16304 | base-p12080 | 4290 | 4317 | -0.01% | -2.72% to +2.48% | +0.29% | -0.71% | +0.00% | +1.82% |
| 44 | 5 | base-p10304 | base-p12880 | 4117 | 4254 | +3.04% | +1.23% to +5.45% | +4.59% | +0.39% | +0.00% | +7.76% |
| 45 | 7 | base-p35808 | base-p32464 | 4323 | 4200 | -2.85% | -3.50% to -2.70% | -3.85% | -0.80% | -0.00% | -10.97% |
| 48 | 2 | base-p15120 | base-p12160 | 4108 | 4280 | +4.14% | +0.91% to +7.54% | +6.39% | +0.68% | +0.00% | -4.83% |
| 49 | 22 | base-p15888 | base-p11408 | 4167 | 4249 | +1.34% | -0.96% to +5.02% | +2.80% | -0.42% | +0.00% | +3.55% |
| 52 | 12 | base-p15536 | base-p11808 | 4280 | 4124 | -2.76% | -8.59% to -0.14% | -4.38% | +0.05% | -0.00% | -0.41% |
| 53 | 17 | base-p36160 | base-p32064 | 4205 | 4044 | -3.22% | -6.03% to -1.63% | -5.05% | +0.18% | -0.00% | +5.16% |
| 56 | 55 | base-p12256 | base-p14480 | 4243 | 4121 | -2.36% | -6.16% to +2.25% | -3.86% | +0.96% | -0.00% | -6.77% |
| 57 | 39 | base-p17376 | base-p7248 | 4349 | 4022 | -6.35% | -8.28% to -5.47% | -8.43% | -1.52% | -0.00% | -7.21% |
| 60 | 33 | base-p26944 | base-p39424 | 4261 | 4008 | -5.32% | -11.86% to -1.26% | -7.27% | -1.95% | -0.00% | -0.58% |
| 61 | 11 | base-p736 | base-p22496 | 4020 | 4179 | +3.80% | +2.84% to +6.09% | +6.69% | -1.00% | +0.00% | +7.48% |
| 64 | 47 | base-p33248 | base-p31856 | 4023 | 4260 | +5.37% | +4.68% to +5.96% | +7.66% | +0.36% | +0.00% | +11.02% |
| 65 | 28 | base-p6320 | base-p16928 | 3997 | 4216 | +5.34% | +3.48% to +7.45% | +8.16% | +0.36% | +0.00% | +1.51% |
| 68 | 26 | base-p21776 | base-p1440 | 4055 | 4059 | -0.41% | -1.99% to +0.38% | +0.08% | -0.21% | -0.00% | +4.65% |
| 69 | 8 | base-p5552 | base-p17680 | 4084 | 4067 | -0.16% | -1.34% to +0.62% | +0.14% | -1.16% | +0.00% | -4.50% |
| 72 | 1 | base-p320 | base-p22848 | 4227 | 4238 | +0.45% | -0.58% to +5.47% | +0.44% | +0.62% | +0.00% | +0.86% |
| 73 | 56 | base-p22960 | base-p1936 | 4090 | 4144 | +0.64% | -2.00% to +4.73% | +0.65% | +0.41% | +0.00% | -15.04% |
| 76 | 58 | base-p7440 | base-p16736 | 4241 | 4059 | -4.23% | -5.21% to +0.35% | -5.88% | -0.79% | -0.00% | +3.30% |
| 77 | 25 | base-p11072 | base-p16224 | 4269 | 4228 | -0.95% | -2.62% to +0.33% | -1.11% | -0.34% | -0.00% | +0.11% |
| 80 | 36 | base-p22192 | base-p832 | 4285 | 4265 | -0.81% | -2.88% to +0.51% | -1.25% | +0.08% | -0.00% | -0.60% |
| 81 | 44 | base-p38064 | base-p25440 | 4224 | 4274 | +0.98% | +0.23% to +4.29% | +1.69% | -0.35% | +0.00% | +5.96% |
| 84 | 37 | base-p32832 | base-p29200 | 4218 | 4256 | +1.54% | -1.48% to +5.97% | +2.11% | +0.53% | +0.00% | -7.53% |
| 85 | 34 | base-p37648 | base-p27008 | 4261 | 4243 | -0.47% | -4.60% to +0.13% | -0.41% | -0.95% | -0.00% | -10.94% |
| 88 | 60 | base-p28848 | base-p36768 | 4265 | 4055 | -4.63% | -7.77% to -0.35% | -6.37% | -0.62% | -0.00% | -7.16% |
| 89 | 27 | base-p36576 | base-p31712 | 4100 | 4051 | +0.62% | -4.93% to +1.35% | -0.11% | +1.05% | +0.00% | +0.01% |
| 92 | 9 | base-p20288 | base-p7008 | 4153 | 4043 | -2.71% | -6.06% to +2.19% | -3.47% | -1.03% | -0.00% | -1.52% |
| 93 | 6 | base-p21008 | base-p2192 | 4250 | 4246 | +0.17% | -1.55% to +1.45% | -0.13% | +0.03% | -0.00% | -11.77% |
| 96 | 40 | base-p32176 | base-p35664 | 4030 | 4399 | +7.76% | +5.97% to +11.38% | +10.29% | +1.26% | +0.00% | +4.41% |
| 97 | 20 | base-p31408 | base-p32768 | 4337 | 4230 | -2.85% | -5.40% to -0.96% | -3.63% | +0.88% | -0.00% | +1.52% |
| 100 | 61 | base-p2624 | base-p23152 | 4197 | 4017 | -4.41% | -6.32% to +3.21% | -6.46% | +0.39% | -0.00% | -8.11% |
| 101 | 49 | base-p17728 | base-p5696 | 4291 | 4248 | -1.60% | -5.69% to +2.08% | -1.64% | -1.52% | -0.00% | +4.79% |
| 104 | 13 | base-p26176 | base-p38000 | 4080 | 4280 | +4.91% | -1.03% to +7.93% | +7.65% | -0.94% | +0.00% | +3.15% |
| 105 | 14 | base-p36880 | base-p27312 | 4231 | 4194 | -0.75% | -2.32% to +1.18% | -1.40% | +0.76% | -0.00% | -5.75% |
| 108 | 57 | base-p33600 | base-p30304 | 4294 | 4021 | -5.92% | -6.43% to -0.32% | -7.72% | -0.59% | -0.00% | +10.83% |
| 109 | 45 | base-p11840 | base-p12848 | 4281 | 4337 | +1.31% | -2.68% to +5.99% | +1.97% | -0.18% | +0.00% | -0.31% |
| 112 | 30 | base-p31760 | base-p36528 | 4275 | 4240 | +1.04% | -5.30% to +9.74% | +0.43% | +2.35% | +0.00% | -8.12% |
| 113 | 38 | base-p6672 | base-p16656 | 4211 | 4288 | +2.21% | -2.02% to +5.93% | +3.00% | -0.49% | +0.00% | -3.14% |
| 116 | 46 | base-p22544 | base-p3376 | 4224 | 4266 | +1.00% | -1.57% to +3.34% | +1.34% | +0.21% | +0.00% | -11.07% |
| 117 | 62 | base-p13328 | base-p10608 | 4206 | 4221 | +0.37% | -1.03% to +5.80% | +0.57% | +0.29% | +0.00% | -6.71% |
| 120 | 16 | base-p21424 | base-p1840 | 4265 | 4286 | +0.66% | -4.96% to +1.08% | +1.10% | -1.01% | +0.00% | +33.48% |
| 121 | 3 | base-p25824 | base-p38336 | 4034 | 4231 | +4.20% | +0.05% to +6.86% | +7.32% | -1.44% | +0.00% | +1.53% |
| 124 | 50 | base-p32528 | base-p34240 | 4126 | 4330 | +5.85% | +0.32% to +7.94% | +8.12% | +0.89% | +0.00% | -8.53% |

## change-pipelined: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.82% | +1.43% | -0.02% | -5.90% to +7.53% | -0.80% | +0.02% | -1.41% |
| cycles, user | +0.28% | +1.61% | -0.64% | -8.83% to +11.11% | -0.27% | +0.64% | -1.58% |
| cycles, kernel | +1.03% | +1.30% | +0.64% | -2.03% to +2.59% | -1.02% | -0.63% | -1.28% |
| instructions, user | +0.07% | +0.07% | +0.06% | +0.06% to +0.07% | -0.07% | -0.06% | -0.07% |
| L1 instruction-cache misses, user | +2.09% | +3.75% | -0.60% | -18.90% to +25.35% | -2.04% | +0.61% | -3.61% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 43 | base-p27360 | head-p27360 | 4262 | 4322 | +2.05% | -1.73% to +4.09% | +2.69% | +0.62% | +0.07% | +11.22% |
| 3 | 54 | base-p38416 | head-p38416 | 4254 | 4203 | -0.81% | -6.50% to +5.62% | -1.00% | -0.33% | +0.06% | -8.31% |
| 6 | 10 | base-p30992 | head-p30992 | 4081 | 4288 | +4.25% | +1.57% to +6.24% | +5.76% | +2.02% | +0.07% | +2.37% |
| 7 | 59 | base-p18144 | head-p18144 | 4242 | 4282 | +1.43% | +0.59% to +2.21% | +0.92% | +2.02% | +0.07% | -2.12% |
| 10 | 21 | base-p1088 | head-p1088 | 4165 | 4212 | +0.24% | -3.21% to +6.69% | -0.29% | +2.59% | +0.06% | -5.31% |
| 11 | 24 | base-p37296 | head-p37296 | 4140 | 4236 | +0.77% | -0.72% to +5.52% | +0.12% | +2.41% | +0.07% | -11.82% |
| 14 | 35 | base-p11488 | head-p11488 | 4342 | 4272 | -1.52% | -4.40% to -1.01% | -2.42% | +0.64% | +0.06% | -10.79% |
| 15 | 4 | base-p40624 | head-p40624 | 4303 | 4155 | -5.23% | -6.36% to +2.01% | -6.91% | +1.78% | +0.06% | -7.77% |
| 18 | 31 | base-p1504 | head-p1504 | 4119 | 4215 | +2.32% | -0.41% to +4.76% | +2.66% | +0.62% | +0.06% | +3.75% |
| 19 | 18 | base-p5904 | head-p5904 | 4104 | 4004 | -2.72% | -6.59% to +0.22% | -4.12% | -0.04% | +0.06% | +16.83% |
| 22 | 52 | base-p12976 | head-p12976 | 4261 | 4355 | +1.64% | +0.72% to +9.30% | +1.61% | +1.73% | +0.07% | +2.76% |
| 23 | 42 | base-p12560 | head-p12560 | 4284 | 4199 | -2.52% | -5.41% to +2.19% | -3.18% | +0.49% | +0.06% | -6.65% |
| 26 | 19 | base-p16608 | head-p16608 | 4302 | 4053 | -5.44% | -6.64% to -1.65% | -8.83% | +1.82% | +0.06% | -18.90% |
| 27 | 15 | base-p10720 | head-p10720 | 4065 | 4289 | +5.54% | -2.52% to +8.49% | +8.26% | +0.32% | +0.07% | +6.23% |
| 30 | 29 | base-p16960 | head-p16960 | 4299 | 4309 | +0.17% | -1.10% to +3.17% | -0.38% | +1.56% | +0.06% | -3.78% |
| 31 | 41 | base-p1856 | head-p1856 | 4154 | 4259 | +2.85% | -0.53% to +5.76% | +3.98% | +0.42% | +0.07% | +9.01% |
| 34 | 23 | base-p26592 | head-p26592 | 4294 | 4188 | -3.83% | -4.76% to -0.91% | -5.39% | +1.28% | +0.06% | -16.55% |
| 35 | 48 | base-p7088 | head-p7088 | 4310 | 4075 | -5.90% | -7.42% to -2.48% | -8.36% | -0.16% | +0.06% | +11.88% |
| 38 | 53 | base-p27712 | head-p27712 | 4267 | 4253 | -0.65% | -1.35% to +6.17% | -1.15% | +0.94% | +0.06% | +13.71% |
| 39 | 51 | base-p2272 | head-p2272 | 4146 | 4235 | +2.20% | -0.43% to +6.38% | +3.03% | -0.16% | +0.07% | +16.92% |
| 42 | 32 | base-p16304 | head-p16304 | 4294 | 4221 | -1.26% | -2.01% to -0.84% | -1.95% | +0.36% | +0.06% | +8.23% |
| 43 | 5 | base-p10304 | head-p10304 | 4035 | 4166 | +3.59% | -0.01% to +8.97% | +4.82% | +0.94% | +0.07% | +4.53% |
| 46 | 7 | base-p35808 | head-p35808 | 4319 | 4251 | -1.49% | -1.93% to -0.12% | -2.17% | +1.05% | +0.06% | -6.58% |
| 47 | 2 | base-p15120 | head-p15120 | 4236 | 4287 | +2.41% | -1.27% to +6.01% | +2.56% | +1.51% | +0.07% | +4.62% |
| 50 | 22 | base-p15888 | head-p15888 | 4070 | 4369 | +7.38% | +6.59% to +8.15% | +9.88% | +1.49% | +0.07% | +6.92% |
| 51 | 12 | base-p15536 | head-p15536 | 4213 | 4040 | -2.40% | -5.33% to -0.96% | -3.98% | +1.11% | +0.06% | -11.54% |
| 54 | 17 | base-p36160 | head-p36160 | 4127 | 4220 | +2.83% | -2.16% to +5.31% | +2.85% | +1.82% | +0.07% | -5.45% |
| 55 | 55 | base-p12256 | head-p12256 | 4243 | 4306 | +1.17% | +0.58% to +2.05% | +2.04% | +0.10% | +0.07% | -4.83% |
| 58 | 39 | base-p17376 | head-p17376 | 4246 | 4036 | -4.80% | -5.49% to +0.19% | -7.50% | +1.22% | +0.06% | -2.67% |
| 59 | 33 | base-p26944 | head-p26944 | 4258 | 4077 | -5.79% | -12.67% to -0.28% | -7.99% | -0.71% | +0.06% | +6.62% |
| 62 | 11 | base-p736 | head-p736 | 4023 | 4213 | +4.31% | +0.17% to +6.14% | +6.09% | +2.31% | +0.07% | +14.35% |
| 63 | 47 | base-p33248 | head-p33248 | 4035 | 4035 | +0.01% | -1.14% to +7.35% | -0.19% | +1.04% | +0.07% | +3.03% |
| 66 | 28 | base-p6320 | head-p6320 | 4036 | 4340 | +7.53% | +0.94% to +16.55% | +11.11% | +0.33% | +0.07% | +20.54% |
| 67 | 26 | base-p21776 | head-p21776 | 4098 | 4076 | -1.07% | -5.91% to +3.29% | -2.22% | +2.52% | +0.06% | +5.27% |
| 70 | 8 | base-p5552 | head-p5552 | 4097 | 4285 | +4.84% | -0.38% to +5.12% | +7.03% | -0.30% | +0.07% | -6.43% |
| 71 | 1 | base-p320 | head-p320 | 4221 | 4190 | -0.02% | -4.38% to +0.57% | -0.73% | +1.48% | +0.06% | +2.05% |
| 74 | 56 | base-p22960 | head-p22960 | 4239 | 4275 | +0.87% | -2.47% to +4.20% | +0.44% | +0.41% | +0.07% | +6.78% |
| 75 | 58 | base-p7440 | head-p7440 | 4290 | 4312 | +0.26% | -0.68% to +1.74% | -0.23% | +1.42% | +0.06% | -3.68% |
| 78 | 25 | base-p11072 | head-p11072 | 4306 | 4061 | -5.52% | -6.29% to -1.41% | -8.22% | +0.49% | +0.06% | -10.22% |
| 79 | 36 | base-p22192 | head-p22192 | 4268 | 4030 | -5.09% | -7.34% to -4.57% | -7.29% | -0.16% | +0.06% | +2.13% |
| 82 | 44 | base-p38064 | head-p38064 | 4180 | 4225 | +1.23% | -4.52% to +1.66% | +0.82% | +2.18% | +0.07% | +4.13% |
| 83 | 37 | base-p32832 | head-p32832 | 4122 | 4064 | -1.39% | -1.60% to -0.22% | -1.26% | -2.03% | +0.06% | -14.00% |
| 86 | 34 | base-p37648 | head-p37648 | 4235 | 4134 | -2.99% | -5.40% to +1.31% | -4.67% | +0.99% | +0.06% | -11.18% |
| 87 | 60 | base-p28848 | head-p28848 | 4241 | 4215 | -0.65% | -0.99% to -0.19% | -0.64% | +0.04% | +0.06% | -15.50% |
| 90 | 27 | base-p36576 | head-p36576 | 4026 | 4290 | +6.78% | +1.50% to +10.96% | +9.17% | +1.60% | +0.07% | +19.79% |
| 91 | 9 | base-p20288 | head-p20288 | 4094 | 4219 | +3.31% | -2.54% to +4.37% | +4.87% | +0.36% | +0.07% | -4.96% |
| 94 | 6 | base-p21008 | head-p21008 | 4253 | 4262 | +0.24% | -0.27% to +1.17% | -0.25% | +1.30% | +0.06% | -0.60% |
| 95 | 40 | base-p32176 | head-p32176 | 4031 | 4061 | +1.19% | -3.13% to +5.36% | +1.20% | +1.57% | +0.07% | +10.02% |
| 98 | 20 | base-p31408 | head-p31408 | 4359 | 4264 | -2.05% | -3.87% to -0.77% | -2.45% | -1.24% | +0.06% | +4.88% |
| 99 | 61 | base-p2624 | head-p2624 | 4223 | 4148 | -1.61% | -4.25% to +0.74% | -2.90% | +1.45% | +0.06% | -4.10% |
| 102 | 49 | base-p17728 | head-p17728 | 4277 | 4313 | +0.87% | -1.65% to +4.62% | +0.95% | +1.81% | +0.07% | -0.10% |
| 103 | 13 | base-p26176 | head-p26176 | 4110 | 4235 | +3.40% | -0.78% to +6.01% | +4.63% | +0.71% | +0.07% | -2.72% |
| 106 | 14 | base-p36880 | head-p36880 | 4209 | 4328 | +2.63% | +1.79% to +5.53% | +3.00% | +2.09% | +0.07% | +0.62% |
| 107 | 57 | base-p33600 | head-p33600 | 4272 | 4072 | -4.42% | -4.94% to -2.74% | -7.59% | +2.27% | +0.06% | +0.59% |
| 110 | 45 | base-p11840 | head-p11840 | 4280 | 4260 | -0.68% | -1.47% to +1.24% | -1.41% | +1.52% | +0.06% | +3.07% |
| 111 | 30 | base-p31760 | head-p31760 | 4170 | 4292 | +2.92% | +0.73% to +6.79% | +3.98% | +1.11% | +0.07% | +3.76% |
| 114 | 38 | base-p6672 | head-p6672 | 4148 | 4343 | +4.74% | -1.20% to +12.02% | +7.16% | -0.50% | +0.07% | +13.03% |
| 115 | 46 | base-p22544 | head-p22544 | 4207 | 4326 | +2.83% | +2.28% to +3.70% | +2.95% | +2.15% | +0.07% | +5.43% |
| 118 | 62 | base-p13328 | head-p13328 | 4230 | 4283 | +1.26% | +1.09% to +1.30% | +1.21% | +1.02% | +0.07% | +2.74% |
| 119 | 16 | base-p21424 | head-p21424 | 4244 | 4308 | +1.47% | +1.16% to +2.79% | +1.80% | +0.56% | +0.07% | +25.35% |
| 122 | 3 | base-p25824 | head-p25824 | 4046 | 4239 | +4.96% | -1.04% to +6.09% | +6.74% | +0.85% | +0.07% | +1.44% |
| 123 | 50 | base-p32528 | head-p32528 | 4079 | 4218 | +3.41% | +3.28% to +4.30% | +4.59% | +0.62% | +0.07% | -0.05% |

## Code aligned beyond 16 bytes

`base`: 4061 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3757), 0 aligned beyond 16 bytes.

`head`: 4061 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3757), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

