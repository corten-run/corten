# skip-read-3: `unstaged` across placements, the gated run

Run sealed-v2-eee5ae06-28da-4725-b46c-518fd3fe5de9, plan sha256 f38ba63a99d6ee935911bc22166d9d9ae12a4a3db28a3a528ca19611c4e8b3b2, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5ff590ad4963da5c784d5b8e584094ef7058e6cd, head 0f1e80de64c580ffed8569d08d63bee1f3470472; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121951. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 b18816f49b3e9f0a07fc72616bc0de540292fa234c46f12fe79825e7a080c338, and link-orders.txt).

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own, one request a write on a kept connection: a route that says unstaged, a short str out, answered in the poll the look is made in, so the look before it is the plain one on every request. On the head, on a plain TCP socket on Linux with nothing unread, the look for the client's end before each handler is polled reads Tokio's cached readiness and leaves no waker; the connection makes the look that leaves the waker before it waits on a handler and before it yields after 16 answers in a row. On the base the look before each handler polls the socket and leaves the waker (kind 2: socket handling and when the read side's waker is left; kind 1: the socket's ScheduledIo waiters lock and loads). With bytes unread, a body being read or the client's end seen, no look is made and no waker is left, on both sides. Plan 3 reads the merged code, with the conditions read once and the look before the yield; plans 1 and 2 read earlier heads. Margin only: no reduction is claimed, since the counted saving, about 180 instructions a request, is estimated at under 1% of a keep-alive request's user plus kernel cycles. Class ordinary-shuffled: one short request a write, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 53 of 53 | -0.04% | +0.30% | -0.27% | |
| aa-unstaged, labels swapped | | +0.04% | +0.27% | -0.30% | A/A: **resolved** |
| change-unstaged | 53 of 53 | -0.49% | +0.06% | -0.76% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -5.72% to +6.46% (standard deviation 1.84%); the change's: -4.04% to +8.22%.

- The margin, `unstaged`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.9e-1, p 0.185; Spearman's correlation with run order rho 0.091, p 0.517; zero inside -0.27% to +0.30%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.84%; Shapiro-Wilk p 0.012, Anderson-Darling p 0.038; models kept: smoothed
- +2% of total cycles is +9.49% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 39 of 53 (resolution: 39; margin: 39) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 36 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 39 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 38 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.04% | +0.30% | -0.27% | -5.72% to +6.46% | +0.04% | +0.27% | -0.30% |
| cycles, user | +0.12% | +1.93% | -1.41% | -14.69% to +16.98% | -0.07% | +1.45% | -1.85% |
| cycles, kernel | +0.08% | +0.35% | -0.33% | -3.01% to +3.04% | -0.08% | +0.33% | -0.32% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.06% to +0.05% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +1.27% | +2.48% | -1.35% | -8.32% to +9.43% | -1.21% | +1.37% | -2.41% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 42 | base-p12560 | base-p9504 | 30721 | 30232 | -1.09% | -3.50% to -0.93% | -1.47% | -1.47% | -0.00% | -2.29% |
| 4 | 26 | base-p21776 | base-p1440 | 30326 | 30539 | +0.48% | -1.38% to +3.06% | +1.73% | +0.79% | -0.06% | +2.56% |
| 5 | 17 | base-p36160 | base-p32064 | 30133 | 30230 | +0.63% | -1.72% to +2.75% | +3.19% | -0.04% | -0.00% | +5.50% |
| 8 | 10 | base-p30992 | base-p33184 | 30867 | 30781 | +0.16% | -2.66% to +2.14% | +4.27% | -0.92% | -0.00% | -3.54% |
| 9 | 16 | base-p21424 | base-p1840 | 29806 | 28898 | -2.12% | -5.40% to -0.81% | -5.58% | -1.22% | +0.00% | +4.69% |
| 12 | 47 | base-p33248 | base-p31856 | 30975 | 30744 | -0.81% | -3.37% to +3.26% | -0.51% | -0.88% | +0.00% | +0.36% |
| 13 | 30 | base-p31760 | base-p36528 | 30105 | 30123 | -0.56% | -4.15% to +1.96% | -0.53% | -0.24% | -0.00% | +1.39% |
| 16 | 11 | base-p736 | base-p22496 | 30602 | 31427 | +2.40% | -0.16% to +13.71% | +10.00% | +0.50% | +0.00% | +9.43% |
| 17 | 46 | base-p22544 | base-p3376 | 32241 | 30395 | -5.72% | -14.80% to +4.32% | -14.69% | -3.01% | -0.00% | -7.09% |
| 20 | 53 | base-p27712 | base-p40592 | 30747 | 31026 | +1.08% | -0.81% to +3.02% | +3.12% | +1.02% | +0.00% | +6.29% |
| 21 | 6 | base-p21008 | base-p2192 | 30465 | 30593 | -0.21% | -0.97% to +0.84% | +0.54% | -0.58% | +0.00% | +2.67% |
| 24 | 35 | base-p11488 | base-p14400 | 31286 | 31223 | -0.60% | -9.51% to +3.51% | -2.05% | -0.99% | +0.00% | -2.37% |
| 25 | 49 | base-p17728 | base-p5696 | 30552 | 30831 | +0.30% | -1.30% to +3.61% | +0.12% | +1.04% | -0.00% | +3.95% |
| 28 | 9 | base-p20288 | base-p7008 | 32663 | 33190 | +1.67% | -3.32% to +5.01% | +3.05% | +1.34% | -0.03% | +2.48% |
| 29 | 25 | base-p11072 | base-p16224 | 31799 | 30826 | -4.28% | -5.97% to +0.65% | -10.54% | -0.51% | +0.01% | +2.83% |
| 32 | 45 | base-p11840 | base-p12848 | 30432 | 30612 | +1.76% | -2.89% to +3.56% | +4.17% | +0.36% | +0.00% | +4.38% |
| 33 | 4 | base-p40624 | base-p27648 | 30568 | 30486 | -1.82% | -3.62% to +1.89% | -4.57% | +0.51% | +0.00% | -1.62% |
| 36 | 44 | base-p38064 | base-p25440 | 30192 | 30910 | +2.57% | +2.04% to +3.96% | +6.52% | +1.51% | -0.00% | +2.31% |
| 37 | 5 | base-p10304 | base-p12880 | 30055 | 29902 | -0.26% | -4.12% to +4.31% | +2.59% | -0.98% | -0.00% | +2.66% |
| 40 | 31 | base-p1504 | base-p20528 | 30563 | 30282 | -0.27% | -1.67% to +0.75% | -1.41% | +0.08% | -0.00% | -2.13% |
| 41 | 27 | base-p36576 | base-p31712 | 32291 | 31654 | -1.21% | -10.18% to +4.61% | -5.73% | -0.83% | -0.01% | -1.47% |
| 44 | 7 | base-p35808 | base-p32464 | 29957 | 29819 | -0.12% | -1.97% to +0.56% | -1.57% | +0.28% | -0.00% | -2.81% |
| 45 | 19 | base-p16608 | base-p6592 | 30259 | 30050 | -0.69% | -3.57% to +1.84% | +3.29% | -1.70% | +0.00% | +7.44% |
| 48 | 18 | base-p5904 | base-p17280 | 29661 | 30057 | +0.90% | -8.60% to +7.55% | +4.41% | +0.11% | +0.00% | +8.09% |
| 49 | 22 | base-p15888 | base-p11408 | 30555 | 31085 | +1.20% | -1.99% to +2.01% | +1.93% | +1.01% | -0.04% | +2.11% |
| 52 | 23 | base-p26592 | base-p37584 | 30651 | 30592 | +0.11% | -4.54% to +3.01% | -0.38% | +0.20% | +0.00% | -5.98% |
| 53 | 32 | base-p16304 | base-p12080 | 29959 | 32369 | +1.48% | -1.02% to +14.81% | +6.05% | +0.86% | +0.00% | -2.86% |
| 56 | 43 | base-p27360 | base-p37920 | 30075 | 30145 | +0.13% | -0.79% to +0.48% | -1.31% | +0.21% | -0.00% | +3.51% |
| 57 | 38 | base-p6672 | base-p16656 | 30439 | 30449 | +0.03% | -1.18% to +4.22% | -2.25% | +0.74% | +0.00% | -1.82% |
| 60 | 34 | base-p37648 | base-p27008 | 29482 | 32237 | +6.46% | +0.05% to +15.93% | +16.98% | +3.04% | +0.02% | +3.33% |
| 61 | 51 | base-p2272 | base-p21632 | 30630 | 29652 | -2.34% | -3.46% to -1.20% | -7.09% | -0.84% | -0.00% | -0.48% |
| 64 | 40 | base-p32176 | base-p35664 | 30631 | 29916 | -2.66% | -14.73% to -0.60% | -4.22% | -2.25% | -0.00% | -1.47% |
| 65 | 33 | base-p26944 | base-p39424 | 30549 | 30048 | -1.64% | -3.05% to +4.96% | -4.81% | -0.72% | +0.04% | +1.27% |
| 68 | 39 | base-p17376 | base-p7248 | 30349 | 30103 | -1.92% | -4.48% to +2.13% | -4.03% | -0.48% | -0.00% | -3.37% |
| 69 | 50 | base-p32528 | base-p34240 | 30526 | 30690 | +0.54% | -4.50% to +3.20% | -1.48% | +0.68% | -0.00% | -2.45% |
| 72 | 24 | base-p37296 | base-p26896 | 30559 | 30576 | -0.12% | -2.66% to +0.72% | -1.82% | +0.79% | +0.00% | -1.22% |
| 73 | 29 | base-p16960 | base-p6256 | 31430 | 31520 | -1.84% | -3.65% to +10.47% | -7.39% | +0.35% | +0.02% | -3.37% |
| 76 | 52 | base-p12976 | base-p16256 | 30031 | 29895 | -0.27% | -1.94% to -0.07% | +1.33% | -0.88% | +0.01% | +4.78% |
| 77 | 36 | base-p22192 | base-p832 | 33081 | 33317 | +0.72% | -2.47% to +2.25% | +3.26% | -0.15% | +0.00% | +2.59% |
| 80 | 8 | base-p5552 | base-p17680 | 29967 | 30380 | +1.25% | +0.22% to +2.91% | +5.51% | +0.68% | +0.00% | -3.44% |
| 81 | 13 | base-p26176 | base-p38000 | 29985 | 30595 | +2.42% | -0.11% to +5.04% | +5.19% | +1.21% | +0.05% | +3.54% |
| 84 | 14 | base-p36880 | base-p27312 | 32193 | 32134 | +0.29% | -5.71% to +5.78% | +1.02% | -0.03% | -0.00% | -1.86% |
| 85 | 2 | base-p15120 | base-p12160 | 30331 | 31042 | +1.66% | -0.79% to +5.31% | +1.97% | +1.56% | +0.00% | +6.86% |
| 88 | 48 | base-p7088 | base-p19312 | 30023 | 30328 | +0.33% | -1.05% to +2.30% | +0.35% | +0.59% | -0.01% | +1.94% |
| 89 | 21 | base-p1088 | base-p22096 | 30677 | 30615 | -1.13% | -3.56% to +0.37% | -3.75% | -0.75% | -0.00% | -4.05% |
| 92 | 3 | base-p25824 | base-p38336 | 30050 | 29839 | -0.04% | -1.90% to +1.91% | +2.61% | -0.82% | +0.00% | -0.93% |
| 93 | 15 | base-p10720 | base-p12528 | 30143 | 29579 | -0.53% | -4.18% to +0.36% | +0.07% | -1.36% | -0.00% | +1.93% |
| 96 | 12 | base-p15536 | base-p11808 | 30202 | 29431 | -2.53% | -4.37% to -2.13% | -8.24% | -1.12% | -0.00% | -8.32% |
| 97 | 1 | base-p320 | base-p22848 | 30396 | 30348 | -0.19% | -2.02% to +0.42% | -1.44% | -0.33% | -0.00% | -5.49% |
| 100 | 28 | base-p6320 | base-p16928 | 30367 | 30041 | -0.71% | -4.10% to +0.67% | -3.59% | +0.05% | -0.00% | -1.35% |
| 101 | 20 | base-p31408 | base-p32768 | 30277 | 30378 | +0.49% | -2.33% to +2.24% | +2.03% | +0.17% | +0.00% | +3.91% |
| 104 | 41 | base-p1856 | base-p23072 | 30202 | 30562 | +1.20% | -0.61% to +3.03% | +3.93% | +0.63% | -0.02% | -0.81% |
| 105 | 37 | base-p32832 | base-p29200 | 30073 | 30393 | +1.77% | -1.71% to +2.53% | +3.22% | +1.16% | -0.04% | +5.27% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.49% | +0.06% | -0.76% | -4.04% to +8.22% | +0.50% | +0.78% | -0.06% |
| cycles, user | -1.80% | -0.53% | -2.42% | -14.10% to +33.55% | +2.07% | +2.58% | +0.53% |
| cycles, kernel | -0.09% | +0.13% | -0.41% | -2.14% to +2.23% | +0.13% | +0.41% | -0.12% |
| instructions, user | -2.23% | -2.23% | -2.23% | -2.32% to -2.19% | +2.28% | +2.28% | +2.28% |
| L1 instruction-cache misses, user | -0.53% | +1.61% | -1.22% | -11.33% to +7.99% | +0.53% | +1.28% | -1.58% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 42 | base-p12560 | head-p12560 | 30570 | 29901 | -2.19% | -4.21% to -0.43% | -5.82% | -1.17% | -2.23% | -2.20% |
| 3 | 26 | base-p21776 | head-p21776 | 31199 | 30476 | -2.48% | -4.24% to +5.49% | -4.94% | -1.80% | -2.23% | -0.87% |
| 6 | 17 | base-p36160 | head-p36160 | 30042 | 29956 | -0.36% | -3.84% to +3.22% | -2.30% | +0.15% | -2.23% | -0.53% |
| 7 | 10 | base-p30992 | head-p30992 | 31176 | 30489 | -0.87% | -4.90% to +0.43% | -3.88% | -1.07% | -2.20% | -2.93% |
| 10 | 16 | base-p21424 | head-p21424 | 31246 | 30952 | -2.76% | -9.14% to +4.89% | -11.70% | -1.88% | -2.24% | -2.49% |
| 11 | 47 | base-p33248 | head-p33248 | 31278 | 30617 | -3.26% | -3.59% to +3.46% | -8.43% | -0.92% | -2.24% | +0.86% |
| 14 | 30 | base-p31760 | head-p31760 | 30618 | 32435 | +0.25% | -2.68% to +15.18% | +0.66% | +0.61% | -2.24% | -5.24% |
| 15 | 11 | base-p736 | head-p736 | 33047 | 33051 | -3.94% | -6.85% to +9.60% | -10.10% | -2.03% | -2.24% | -4.36% |
| 18 | 46 | base-p22544 | head-p22544 | 30723 | 29616 | -3.81% | -5.01% to -2.16% | -14.10% | -0.62% | -2.22% | -9.48% |
| 19 | 53 | base-p27712 | head-p27712 | 30693 | 30935 | +1.15% | -2.76% to +2.85% | +2.25% | +0.61% | -2.23% | -0.72% |
| 22 | 6 | base-p21008 | head-p21008 | 30136 | 30781 | +2.55% | +1.42% to +8.47% | +10.81% | +0.47% | -2.23% | +7.99% |
| 23 | 35 | base-p11488 | head-p11488 | 30549 | 30203 | -0.76% | -2.47% to +2.34% | -3.12% | -0.09% | -2.23% | -3.55% |
| 26 | 49 | base-p17728 | head-p17728 | 30047 | 30770 | +2.41% | +0.38% to +4.25% | +3.05% | +2.23% | -2.23% | +1.13% |
| 27 | 9 | base-p20288 | head-p20288 | 30457 | 30580 | -0.69% | -2.63% to +13.57% | +0.24% | -0.68% | -2.23% | +1.61% |
| 30 | 25 | base-p11072 | head-p11072 | 31318 | 31409 | +0.10% | -6.73% to +4.67% | -1.87% | +0.75% | -2.23% | +1.14% |
| 31 | 45 | base-p11840 | head-p11840 | 30320 | 30549 | +1.39% | -1.71% to +5.78% | +8.43% | -0.77% | -2.23% | +2.16% |
| 34 | 4 | base-p40624 | head-p40624 | 33753 | 33805 | -0.64% | -1.80% to +1.15% | -3.03% | +0.13% | -2.28% | +4.21% |
| 35 | 44 | base-p38064 | head-p38064 | 30661 | 30411 | -0.13% | -1.75% to +0.54% | -2.17% | +0.36% | -2.23% | +2.49% |
| 38 | 5 | base-p10304 | head-p10304 | 30540 | 30233 | -1.15% | -1.92% to +5.59% | -1.47% | -0.72% | -2.23% | -2.56% |
| 39 | 31 | base-p1504 | head-p1504 | 30195 | 30563 | +1.22% | -2.42% to +3.84% | +1.47% | +1.15% | -2.23% | +3.66% |
| 42 | 27 | base-p36576 | head-p36576 | 32204 | 32160 | -1.12% | -2.08% to +1.92% | -2.31% | -0.38% | -2.22% | +3.48% |
| 43 | 7 | base-p35808 | head-p35808 | 33316 | 31897 | -4.04% | -13.42% to -0.92% | -11.99% | -1.45% | -2.23% | -6.07% |
| 46 | 19 | base-p16608 | head-p16608 | 29689 | 30035 | +1.18% | -0.21% to +1.83% | +1.93% | +0.60% | -2.23% | +7.49% |
| 47 | 18 | base-p5904 | head-p5904 | 30581 | 30344 | +0.01% | -3.47% to +2.13% | -1.34% | -0.06% | -2.23% | -3.33% |
| 50 | 22 | base-p15888 | head-p15888 | 30476 | 30156 | -1.55% | -4.60% to +4.59% | -7.45% | +0.15% | -2.23% | -1.22% |
| 51 | 23 | base-p26592 | head-p26592 | 30592 | 30255 | -0.54% | -4.42% to +0.29% | -0.53% | -0.69% | -2.23% | -6.23% |
| 54 | 32 | base-p16304 | head-p16304 | 30057 | 30418 | +0.71% | -8.17% to +1.87% | -2.44% | +1.53% | -2.23% | +2.73% |
| 55 | 43 | base-p27360 | head-p27360 | 31932 | 30908 | +0.41% | -11.13% to +4.79% | +0.01% | -0.04% | -2.23% | +3.17% |
| 58 | 38 | base-p6672 | head-p6672 | 32155 | 34921 | +6.94% | +0.48% to +13.21% | +24.77% | +1.29% | -2.23% | +6.13% |
| 59 | 34 | base-p37648 | head-p37648 | 33193 | 34155 | +4.31% | -2.89% to +11.89% | +11.64% | +0.79% | -2.26% | +6.17% |
| 62 | 51 | base-p2272 | head-p2272 | 31428 | 31086 | -1.73% | -2.63% to -0.53% | -6.55% | -1.15% | -2.24% | +3.68% |
| 63 | 40 | base-p32176 | head-p32176 | 30989 | 30210 | -2.46% | -3.27% to -0.42% | -8.27% | -0.73% | -2.23% | -5.75% |
| 66 | 33 | base-p26944 | head-p26944 | 30100 | 33965 | +8.22% | -2.03% to +15.64% | +33.55% | +1.79% | -2.22% | +3.06% |
| 67 | 39 | base-p17376 | head-p17376 | 31004 | 29998 | -3.57% | -4.04% to -3.20% | -9.87% | -2.13% | -2.23% | -2.87% |
| 70 | 50 | base-p32528 | head-p32528 | 30196 | 30437 | +1.60% | -1.18% to +3.92% | +2.08% | +0.54% | -2.23% | -3.60% |
| 71 | 24 | base-p37296 | head-p37296 | 30072 | 30073 | +0.06% | -2.27% to +3.10% | +1.67% | -0.34% | -2.23% | +4.61% |
| 74 | 29 | base-p16960 | head-p16960 | 30752 | 30433 | -0.72% | -2.02% to +0.95% | -2.23% | -0.16% | -2.22% | -3.99% |
| 75 | 52 | base-p12976 | head-p12976 | 30104 | 30219 | -1.55% | -2.19% to +4.25% | -3.52% | -0.45% | -2.24% | -3.65% |
| 78 | 36 | base-p22192 | head-p22192 | 30126 | 30021 | -1.09% | -8.48% to +2.35% | -4.17% | -0.28% | -2.23% | +0.24% |
| 79 | 8 | base-p5552 | head-p5552 | 30818 | 30799 | +1.03% | -12.29% to +3.90% | +4.68% | +0.07% | -2.23% | -2.61% |
| 82 | 13 | base-p26176 | head-p26176 | 30219 | 30636 | +2.54% | -0.59% to +5.79% | +6.08% | +1.66% | -2.23% | +4.00% |
| 83 | 14 | base-p36880 | head-p36880 | 32927 | 32704 | -0.90% | -7.82% to +0.90% | -1.71% | -0.76% | -2.23% | -11.33% |
| 86 | 2 | base-p15120 | head-p15120 | 33532 | 33682 | -0.49% | -2.83% to +0.61% | -3.12% | +0.29% | -2.23% | +4.89% |
| 87 | 48 | base-p7088 | head-p7088 | 33313 | 33292 | +0.53% | -0.75% to +1.49% | -0.88% | +0.66% | -2.23% | +1.81% |
| 90 | 21 | base-p1088 | head-p1088 | 30850 | 30641 | -0.67% | -6.75% to +9.51% | -2.42% | -0.21% | -2.23% | -1.15% |
| 91 | 3 | base-p25824 | head-p25824 | 30320 | 30900 | +1.27% | +0.48% to +2.41% | +4.53% | +0.97% | -2.32% | +4.13% |
| 94 | 15 | base-p10720 | head-p10720 | 30369 | 30295 | -0.05% | -1.75% to +1.30% | +0.57% | +0.04% | -2.23% | -2.36% |
| 95 | 12 | base-p15536 | head-p15536 | 29862 | 29797 | -0.49% | -1.05% to +0.42% | -1.22% | -0.07% | -2.22% | -1.17% |
| 98 | 1 | base-p320 | head-p320 | 30531 | 30221 | -0.80% | -11.72% to +2.03% | -2.42% | -0.62% | -2.19% | -10.24% |
| 99 | 28 | base-p6320 | head-p6320 | 34348 | 31657 | -2.41% | -14.61% to -0.94% | -3.68% | -2.14% | -2.24% | -0.69% |
| 102 | 20 | base-p31408 | head-p31408 | 30151 | 30551 | +1.30% | -0.16% to +4.17% | +3.49% | +0.41% | -2.23% | +5.94% |
| 103 | 41 | base-p1856 | head-p1856 | 30360 | 30410 | -1.33% | -2.91% to +2.69% | -1.80% | -1.21% | -2.23% | +1.65% |
| 106 | 37 | base-p32832 | head-p32832 | 29859 | 29988 | +0.09% | -1.04% to +1.44% | +1.99% | -0.41% | -2.24% | +0.80% |

## Code aligned beyond 16 bytes

`base`: 4085 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3781), 0 aligned beyond 16 bytes.

`head`: 4085 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3781), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

