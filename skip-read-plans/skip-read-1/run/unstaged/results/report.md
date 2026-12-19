# skip-read-1: `unstaged` across placements, the gated run

Run sealed-v2-0440f79a-9355-48a1-9dd8-9e41db655224, plan sha256 a49b6b5bf21acd13abe493d1d99a90931b5aca051e5adeee517bdc5ac991f600, inputs sha256 48bed34b7444dd0836ace5f3eb43f3626b02d1cc8462fd61b5e8e12763df8878 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 2f2f139a928f884c5ccef317f1e8bff87db9c4af, head 873593888b79b3ab207aee431eefd096fafc5439; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121922. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 68331bad9f255bcf36f22c00656d5d0e5937067f228afee240d880037f878ee8, and link-orders.txt).

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, no request header of its own, one request a write on a kept connection: a route that says unstaged, a short str out, answered in the poll the look is made in, so the look before it is the plain one on every request. On the head, the look for the client's end before each handler is polled leaves no waker with the plain TCP socket on Linux when nothing is unread (kind 2: it changes the connection's socket handling, and when the read side's waker is left); on the base it polls the socket and leaves the waker. Margin only: no reduction is claimed, since the counted saving, 164 instructions a request, is estimated at under 1% of a keep-alive request's user plus kernel cycles. Class ordinary-shuffled: one short request a write, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-unstaged, as recorded | 53 of 53 | +0.00% | +0.35% | -0.51% | |
| aa-unstaged, labels swapped | | +0.00% | +0.52% | -0.34% | A/A: **resolved** |
| change-unstaged | 53 of 53 | -0.88% | -0.45% | -1.24% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.09% to +2.15% (standard deviation 1.09%); the change's: -3.05% to +1.85%.

- The margin, `unstaged`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.077, p 0.478; Spearman's correlation with run order rho 0.228, p 0.100; zero inside -0.51% to +0.35%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.09%; Shapiro-Wilk p 0.679, Anderson-Darling p 0.530; models kept: normal and smoothed
- +2% of total cycles is +8.10% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 35 of 53 (resolution: 35; margin: 35) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 34 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 35 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 33 | yes | no |

## aa-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.00% | +0.35% | -0.51% | -3.09% to +2.15% | +0.00% | +0.52% | -0.34% |
| cycles, user | -0.79% | -0.03% | -1.03% | -8.47% to +3.85% | +0.80% | +1.05% | +0.05% |
| cycles, kernel | +0.17% | +0.50% | +0.03% | -2.27% to +2.01% | -0.17% | -0.01% | -0.50% |
| instructions, user | +0.00% | +0.00% | +0.00% | -0.04% to +0.03% | -0.00% | -0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.67% | -0.10% | -1.82% | -12.00% to +4.16% | +0.67% | +1.91% | +0.11% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 18 | base-p5904 | base-p17280 | 23201 | 22767 | -2.32% | -2.94% to +1.75% | -5.66% | -0.67% | +0.00% | -4.43% |
| 4 | 9 | base-p20288 | base-p7008 | 23311 | 22941 | -1.59% | -2.31% to -0.89% | -6.83% | +0.01% | +0.01% | -2.75% |
| 5 | 29 | base-p16960 | base-p6256 | 23096 | 23270 | +0.35% | -0.27% to +1.80% | -2.39% | +1.73% | +0.00% | +0.39% |
| 8 | 8 | base-p5552 | base-p17680 | 23075 | 23248 | +0.52% | -0.97% to +1.33% | +0.50% | +0.68% | +0.00% | +2.13% |
| 9 | 17 | base-p36160 | base-p32064 | 23000 | 23245 | +0.80% | -0.95% to +3.12% | +1.44% | +0.57% | +0.00% | +4.16% |
| 12 | 6 | base-p21008 | base-p2192 | 23294 | 23104 | -1.00% | -2.28% to +1.17% | +2.22% | -2.27% | +0.01% | +1.38% |
| 13 | 42 | base-p12560 | base-p9504 | 23025 | 22829 | -0.82% | -4.01% to +0.41% | -0.28% | -1.42% | +0.03% | -1.97% |
| 16 | 27 | base-p36576 | base-p31712 | 23167 | 23483 | +1.45% | -1.75% to +3.22% | +1.56% | +1.41% | +0.00% | -0.68% |
| 17 | 28 | base-p6320 | base-p16928 | 23267 | 23550 | +1.23% | -2.76% to +4.96% | -1.03% | +2.01% | -0.01% | -2.37% |
| 20 | 13 | base-p26176 | base-p38000 | 23276 | 22992 | -1.04% | -2.71% to +1.51% | -2.14% | -1.21% | +0.00% | -0.10% |
| 21 | 52 | base-p12976 | base-p16256 | 23447 | 23359 | +0.26% | -2.60% to +1.81% | -0.88% | +0.50% | +0.01% | -5.09% |
| 24 | 41 | base-p1856 | base-p23072 | 23408 | 23221 | -0.64% | -2.20% to +2.01% | +0.20% | -0.28% | +0.01% | -2.45% |
| 25 | 19 | base-p16608 | base-p6592 | 23000 | 22960 | +0.00% | -0.95% to +0.84% | +1.23% | +0.12% | -0.00% | -2.52% |
| 28 | 37 | base-p32832 | base-p29200 | 23069 | 23331 | +0.99% | -0.10% to +1.91% | +2.62% | +0.55% | -0.02% | +0.43% |
| 29 | 22 | base-p15888 | base-p11408 | 23093 | 22845 | -0.94% | -1.31% to -0.54% | -1.34% | -0.62% | -0.00% | +3.32% |
| 32 | 45 | base-p11840 | base-p12848 | 23180 | 23158 | +0.09% | -1.42% to +3.20% | -0.89% | +0.81% | -0.00% | +2.37% |
| 33 | 7 | base-p35808 | base-p32464 | 23319 | 23397 | +0.44% | +0.09% to +1.67% | -0.19% | +0.65% | +0.02% | -1.82% |
| 36 | 24 | base-p37296 | base-p26896 | 23077 | 23000 | -0.91% | -1.58% to -0.10% | -0.63% | -0.86% | +0.01% | +0.18% |
| 37 | 2 | base-p15120 | base-p12160 | 23328 | 22949 | -1.63% | -4.25% to +1.53% | -0.49% | -2.00% | +0.01% | +1.70% |
| 40 | 47 | base-p33248 | base-p31856 | 23073 | 22955 | -0.51% | -2.86% to +1.78% | -0.79% | -0.67% | +0.03% | +0.85% |
| 41 | 12 | base-p15536 | base-p11808 | 22671 | 23178 | +2.15% | -1.88% to +4.45% | +1.38% | +1.95% | +0.00% | -2.85% |
| 44 | 50 | base-p32528 | base-p34240 | 23279 | 22963 | -0.81% | -3.29% to +0.34% | -2.99% | -0.87% | +0.02% | -5.55% |
| 45 | 32 | base-p16304 | base-p12080 | 23242 | 22771 | -1.85% | -4.05% to -0.66% | -4.46% | -0.86% | +0.01% | -3.47% |
| 48 | 16 | base-p21424 | base-p1840 | 23227 | 23118 | -0.50% | -2.53% to -0.05% | -4.07% | +0.50% | -0.01% | -2.96% |
| 49 | 40 | base-p32176 | base-p35664 | 23155 | 22956 | -1.06% | -4.08% to +1.87% | -1.62% | -0.87% | -0.00% | -1.73% |
| 52 | 38 | base-p6672 | base-p16656 | 23135 | 23038 | -0.64% | -3.76% to +2.26% | -3.02% | +0.17% | +0.00% | -2.33% |
| 53 | 1 | base-p320 | base-p22848 | 23307 | 23367 | +0.03% | -0.71% to +1.82% | -1.95% | +0.83% | +0.01% | +1.45% |
| 56 | 49 | base-p17728 | base-p5696 | 23434 | 23336 | -0.64% | -2.44% to +0.92% | -0.81% | -0.58% | +0.01% | -0.54% |
| 57 | 21 | base-p1088 | base-p22096 | 23014 | 22912 | -0.89% | -1.39% to +1.24% | -3.79% | +0.43% | -0.00% | -0.34% |
| 60 | 3 | base-p25824 | base-p38336 | 22943 | 23075 | +0.44% | -2.00% to +2.92% | +1.68% | +0.03% | -0.01% | -0.67% |
| 61 | 44 | base-p38064 | base-p25440 | 22931 | 23074 | +0.70% | -1.02% to +1.59% | +3.85% | +0.17% | -0.02% | -1.42% |
| 64 | 36 | base-p22192 | base-p832 | 23137 | 23097 | -0.41% | -2.43% to +3.37% | -1.95% | +0.36% | -0.01% | +0.88% |
| 65 | 5 | base-p10304 | base-p12880 | 22956 | 22981 | -0.21% | -0.67% to +1.65% | -2.10% | +0.61% | +0.00% | -2.01% |
| 68 | 15 | base-p10720 | base-p12528 | 23528 | 22727 | -3.09% | -6.23% to -1.82% | -8.47% | -0.81% | +0.02% | -12.00% |
| 69 | 48 | base-p7088 | base-p19312 | 23237 | 23158 | -0.34% | -3.04% to +2.73% | -0.88% | -0.16% | -0.02% | -0.15% |
| 72 | 43 | base-p27360 | base-p37920 | 23277 | 23035 | -0.99% | -3.85% to -0.88% | -3.26% | -0.80% | +0.01% | -2.31% |
| 73 | 4 | base-p40624 | base-p27648 | 23214 | 23025 | -0.84% | -1.15% to -0.09% | -3.57% | +0.06% | +0.03% | -0.69% |
| 76 | 31 | base-p1504 | base-p20528 | 23046 | 23512 | +2.14% | -0.64% to +4.88% | +2.96% | +1.87% | +0.00% | -0.50% |
| 77 | 23 | base-p26592 | base-p37584 | 23198 | 22999 | -1.65% | -2.72% to +0.54% | -3.42% | -0.68% | +0.00% | +2.52% |
| 80 | 51 | base-p2272 | base-p21632 | 23177 | 23034 | +0.03% | -1.52% to +2.18% | -1.50% | +0.54% | +0.01% | -5.57% |
| 81 | 10 | base-p30992 | base-p33184 | 23133 | 23116 | -0.07% | -3.31% to +1.98% | +1.22% | -0.49% | -0.01% | -4.14% |
| 84 | 35 | base-p11488 | base-p14400 | 22696 | 22924 | +0.70% | -0.49% to +1.72% | +0.62% | +0.63% | -0.02% | +3.00% |
| 85 | 14 | base-p36880 | base-p27312 | 22843 | 23128 | +1.12% | +0.66% to +3.35% | -1.17% | +1.56% | +0.00% | -3.21% |
| 88 | 20 | base-p31408 | base-p32768 | 22818 | 23134 | +0.67% | -1.57% to +2.19% | +1.75% | +0.37% | +0.00% | +1.93% |
| 89 | 53 | base-p27712 | base-p40592 | 23116 | 23255 | +0.71% | -0.71% to +1.96% | -0.76% | +1.40% | -0.00% | -4.62% |
| 92 | 33 | base-p26944 | base-p39424 | 23332 | 23296 | +0.67% | -1.50% to +2.62% | +1.21% | +0.88% | -0.02% | +1.05% |
| 93 | 26 | base-p21776 | base-p1440 | 23168 | 23271 | +0.36% | -1.03% to +2.48% | +0.11% | +0.12% | -0.01% | -2.81% |
| 96 | 46 | base-p22544 | base-p3376 | 22726 | 23182 | +2.00% | +1.01% to +3.28% | +2.81% | +1.93% | +0.02% | +2.08% |
| 97 | 11 | base-p736 | base-p22496 | 23305 | 23391 | +0.56% | -1.49% to +1.38% | +1.98% | +0.64% | +0.00% | +3.27% |
| 100 | 34 | base-p37648 | base-p27008 | 22932 | 22771 | -1.17% | -1.37% to +2.42% | -0.81% | -1.05% | -0.01% | -1.75% |
| 101 | 39 | base-p17376 | base-p7248 | 23042 | 23094 | +0.52% | -0.69% to +1.68% | +2.15% | +0.15% | -0.00% | +2.33% |
| 104 | 30 | base-p31760 | base-p36528 | 23320 | 23305 | +0.08% | -0.34% to +0.22% | -0.03% | +0.28% | +0.03% | +3.79% |
| 105 | 25 | base-p11072 | base-p16224 | 23305 | 23570 | +0.73% | +0.19% to +2.08% | +0.64% | +0.76% | -0.04% | -0.20% |

## change-unstaged: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.88% | -0.45% | -1.24% | -3.05% to +1.85% | +0.89% | +1.25% | +0.45% |
| cycles, user | -2.17% | -1.02% | -2.89% | -7.55% to +2.74% | +2.25% | +3.02% | +1.10% |
| cycles, kernel | -0.52% | -0.04% | -0.64% | -3.38% to +1.89% | +0.53% | +0.64% | +0.05% |
| instructions, user | -2.01% | -2.01% | -2.01% | -2.04% to -1.98% | +2.05% | +2.05% | +2.05% |
| L1 instruction-cache misses, user | -1.42% | -0.76% | -2.47% | -7.53% to +6.35% | +1.44% | +2.53% | +0.77% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 18 | base-p5904 | head-p5904 | 22976 | 22808 | -0.59% | -2.13% to -0.11% | -3.32% | +0.14% | -1.99% | -1.60% |
| 3 | 9 | base-p20288 | head-p20288 | 23433 | 23215 | -0.46% | -1.10% to +0.73% | -0.97% | -0.52% | -2.01% | -2.94% |
| 6 | 29 | base-p16960 | head-p16960 | 23429 | 23191 | -2.33% | -3.38% to +3.66% | -1.59% | -1.97% | -2.02% | -4.10% |
| 7 | 8 | base-p5552 | head-p5552 | 23313 | 22627 | -2.94% | -4.47% to +2.05% | -1.37% | -3.38% | -2.00% | -0.09% |
| 10 | 17 | base-p36160 | head-p36160 | 22995 | 22752 | -1.10% | -2.57% to -0.59% | -4.61% | +0.28% | -2.01% | -5.56% |
| 11 | 6 | base-p21008 | head-p21008 | 23025 | 22821 | -1.31% | -2.40% to -0.01% | -2.72% | -0.53% | -2.01% | +2.29% |
| 14 | 42 | base-p12560 | head-p12560 | 23104 | 22760 | -1.61% | -1.95% to +0.63% | -4.06% | -0.61% | -2.00% | -3.22% |
| 15 | 27 | base-p36576 | head-p36576 | 22892 | 22922 | -0.18% | -0.99% to +2.95% | +0.80% | -0.50% | -2.02% | +1.16% |
| 18 | 28 | base-p6320 | head-p6320 | 22937 | 22999 | +0.27% | -1.64% to +1.23% | -2.87% | +1.64% | -2.00% | -0.26% |
| 19 | 13 | base-p26176 | head-p26176 | 23076 | 23084 | +0.13% | -2.26% to +1.48% | -0.97% | +0.57% | -1.99% | -2.72% |
| 22 | 52 | base-p12976 | head-p12976 | 23091 | 23038 | -0.23% | -1.01% to +2.58% | -1.02% | +1.11% | -2.02% | -2.72% |
| 23 | 41 | base-p1856 | head-p1856 | 23172 | 22953 | -1.68% | -2.94% to +0.73% | -3.29% | -1.56% | -2.00% | -3.01% |
| 26 | 19 | base-p16608 | head-p16608 | 23070 | 23123 | +0.25% | -2.83% to +2.24% | +1.16% | -0.04% | -2.01% | -2.53% |
| 27 | 37 | base-p32832 | head-p32832 | 22987 | 23329 | +1.72% | -1.37% to +2.60% | +0.95% | +1.84% | -2.03% | -2.60% |
| 30 | 22 | base-p15888 | head-p15888 | 23449 | 23641 | +1.04% | -0.57% to +2.64% | +2.74% | +0.51% | -2.00% | +2.25% |
| 31 | 45 | base-p11840 | head-p11840 | 23285 | 23100 | -0.79% | -1.94% to +3.35% | +0.45% | -0.63% | -2.01% | -1.23% |
| 34 | 7 | base-p35808 | head-p35808 | 23391 | 23217 | -0.88% | -2.61% to +1.73% | -0.91% | -1.22% | -2.02% | +3.52% |
| 35 | 24 | base-p37296 | head-p37296 | 23206 | 23166 | +0.16% | -1.50% to +0.55% | -0.59% | +0.41% | -2.00% | +2.92% |
| 38 | 2 | base-p15120 | head-p15120 | 23091 | 22649 | -2.05% | -2.69% to -0.52% | -3.86% | -1.16% | -2.01% | -4.00% |
| 39 | 47 | base-p33248 | head-p33248 | 23252 | 22680 | -2.58% | -3.73% to -1.07% | -4.93% | -1.79% | -2.01% | +3.02% |
| 42 | 12 | base-p15536 | head-p15536 | 22906 | 22817 | -0.45% | -1.13% to +1.28% | +1.84% | -0.99% | -2.03% | -2.47% |
| 43 | 50 | base-p32528 | head-p32528 | 23257 | 22850 | -1.71% | -2.00% to -0.42% | -4.23% | -0.53% | -2.00% | -7.53% |
| 46 | 32 | base-p16304 | head-p16304 | 23548 | 23057 | -2.06% | -4.65% to +2.84% | -5.89% | -0.79% | -2.01% | -2.01% |
| 47 | 16 | base-p21424 | head-p21424 | 23414 | 23126 | -1.61% | -2.51% to +0.71% | -2.67% | -1.36% | -2.01% | -1.24% |
| 50 | 40 | base-p32176 | head-p32176 | 22967 | 22842 | -0.45% | -1.33% to +0.10% | -3.20% | +0.26% | -1.99% | -2.17% |
| 51 | 38 | base-p6672 | head-p6672 | 23405 | 22957 | -1.54% | -3.26% to -0.20% | -7.17% | +0.21% | -1.99% | -6.77% |
| 54 | 1 | base-p320 | head-p320 | 23224 | 22917 | -1.66% | -1.92% to -0.80% | -3.08% | -1.23% | -2.00% | -1.15% |
| 55 | 49 | base-p17728 | head-p17728 | 23126 | 22815 | -1.69% | -2.02% to -0.17% | -4.60% | -0.64% | -2.00% | -0.63% |
| 58 | 21 | base-p1088 | head-p1088 | 23352 | 22733 | -2.91% | -3.93% to +0.04% | -6.16% | -1.38% | -2.02% | -3.34% |
| 59 | 3 | base-p25824 | head-p25824 | 22823 | 22767 | -0.19% | -1.27% to +2.14% | -1.62% | +0.20% | -2.01% | +2.80% |
| 62 | 44 | base-p38064 | head-p38064 | 23051 | 23234 | +0.99% | -0.50% to +1.99% | +1.91% | +0.17% | -2.04% | +1.71% |
| 63 | 36 | base-p22192 | head-p22192 | 23312 | 22808 | -2.17% | -3.69% to +0.23% | -5.87% | -0.96% | -2.02% | -2.79% |
| 66 | 5 | base-p10304 | head-p10304 | 23061 | 22832 | -0.43% | -2.65% to -0.11% | -4.54% | +0.85% | -2.01% | -4.30% |
| 67 | 15 | base-p10720 | head-p10720 | 23414 | 22703 | -3.05% | -4.20% to -1.22% | -7.55% | -0.15% | -1.99% | -4.05% |
| 70 | 48 | base-p7088 | head-p7088 | 23146 | 22801 | -1.21% | -2.71% to +0.02% | -2.17% | -1.07% | -1.98% | -1.64% |
| 71 | 43 | base-p27360 | head-p27360 | 23285 | 22933 | -1.23% | -3.14% to +0.00% | -0.88% | -1.24% | -2.01% | -0.76% |
| 74 | 4 | base-p40624 | head-p40624 | 22975 | 23078 | +0.19% | -2.52% to +2.19% | +1.70% | -0.53% | -2.01% | +4.32% |
| 75 | 31 | base-p1504 | head-p1504 | 22760 | 22691 | -1.43% | -2.77% to +0.89% | -1.94% | -0.65% | -2.01% | -1.42% |
| 78 | 23 | base-p26592 | head-p26592 | 23647 | 23332 | -1.27% | -3.15% to +0.86% | -4.38% | -0.17% | -2.01% | +3.12% |
| 79 | 51 | base-p2272 | head-p2272 | 23196 | 22994 | -1.17% | -2.28% to +0.78% | -0.01% | -0.52% | -2.01% | -0.86% |
| 82 | 10 | base-p30992 | head-p30992 | 23081 | 22867 | -1.24% | -1.99% to -0.27% | -4.03% | -0.98% | -1.99% | -4.50% |
| 83 | 35 | base-p11488 | head-p11488 | 22668 | 23229 | +1.85% | +0.32% to +2.87% | +1.39% | +1.89% | -2.00% | +2.95% |
| 86 | 14 | base-p36880 | head-p36880 | 23142 | 23126 | +0.54% | -2.02% to +3.19% | +0.04% | +0.70% | -2.02% | -4.66% |
| 87 | 20 | base-p31408 | head-p31408 | 23813 | 23490 | -1.48% | -1.69% to -0.48% | -2.69% | -1.11% | -2.01% | -0.76% |
| 90 | 53 | base-p27712 | head-p27712 | 23162 | 22999 | +0.08% | -4.06% to +2.12% | +0.14% | +0.06% | -2.01% | -2.70% |
| 91 | 33 | base-p26944 | head-p26944 | 22998 | 22626 | -1.06% | -3.24% to +0.35% | -2.37% | -0.83% | -2.01% | -2.34% |
| 94 | 26 | base-p21776 | head-p21776 | 22669 | 22860 | +0.29% | -3.02% to +1.24% | -3.57% | +0.91% | -2.03% | -4.27% |
| 95 | 46 | base-p22544 | head-p22544 | 22990 | 22980 | +1.15% | -1.60% to +3.39% | +0.71% | +1.82% | -2.03% | +4.08% |
| 98 | 11 | base-p736 | head-p736 | 23118 | 23130 | -0.29% | -1.95% to +4.00% | +1.71% | -0.93% | -2.02% | +5.16% |
| 99 | 34 | base-p37648 | head-p37648 | 23190 | 23081 | -0.23% | -1.15% to -0.01% | -3.63% | +0.52% | -2.01% | -0.30% |
| 102 | 39 | base-p17376 | head-p17376 | 23508 | 23307 | -0.22% | -1.58% to +0.74% | +0.08% | -0.05% | -2.01% | +2.68% |
| 103 | 30 | base-p31760 | head-p31760 | 23328 | 23171 | -0.46% | -1.95% to +0.31% | -1.75% | -0.03% | -1.98% | +6.35% |
| 106 | 25 | base-p11072 | head-p11072 | 23331 | 22945 | -1.54% | -2.60% to -0.50% | -2.89% | -0.93% | -2.01% | +1.43% |

## Code aligned beyond 16 bytes

`base`: 4061 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3757), 0 aligned beyond 16 bytes.

`head`: 4061 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3757), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

