# serve-surface-router: `router` across placements, the gated run

Run sealed-v2-ffefa484-3bf3-4abc-b584-3b5fa97fb416, plan sha256 67d08dd16ddf39c2b90637907a69008526d31d6bf21c17ad714350c45c501171, inputs sha256 b526aefb3d7dc642013bacbd1bc683db10e132133aaceecb2b7df833280274c3 (the 15 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 1970c8c130ef58e9d9d9ad06315b0623c42bb47b, head 01d93d2f102a2d9b2df4fc82160fd9280ded6cc0; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.122+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026122901. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 25802462359378ecbf8d58711c39d1778480345555187fee0af7225466c53652, and link-orders.txt).

The workload as the plan declares it: GET /baseline11?a=1&b=2 to the counted kit's configuration server-router: the api configuration's routes taken out of their app (App::router) and served with Server::serve_on. The head serves a router on the app's own connection, the base on the standalone one, so the connection's task and the service in it are other types of other sizes (kind 3). Margin only: no reduction is claimed. Class ordinary-shuffled: one short request at a time on a kept connection, no deliberate wait, no pipelining, no compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-router, as recorded | 53 of 53 | -0.37% | -0.16% | -0.81% | |
| aa-router, labels swapped | | +0.41% | +0.82% | +0.16% | A/A: **resolved** |
| change-router | 53 of 53 | -1.68% | -1.06% | -2.24% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -5.93% to +6.02% (standard deviation 2.08%); the change's: -6.22% to +3.33%.

- The margin, `router`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -3.2e-1, p 0.022; Spearman's correlation with run order rho -2.0e-1, p 0.147; zero inside -0.81% to -0.16%, the 21st to the 33rd sorted median: no)
  - placement medians: standard deviation 2.08%; Shapiro-Wilk p 0.007, Anderson-Darling p 0.010; models kept: smoothed
- +2% of total cycles is +6.12% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 39 of 53 (resolution: 39; margin: 39) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 37 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 39 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 35 | yes | no |

## aa-router: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.37% | -0.16% | -0.81% | -5.93% to +6.02% | +0.41% | +0.82% | +0.16% |
| cycles, user | -0.60% | +0.17% | -2.38% | -15.22% to +17.63% | +0.70% | +2.44% | -0.14% |
| cycles, kernel | -0.17% | -0.02% | -0.37% | -1.55% to +1.93% | +0.17% | +0.37% | +0.02% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.01% to +0.01% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.05% | +0.60% | -1.35% | -7.93% to +6.60% | +0.17% | +1.42% | -0.59% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 14 | base-p36880 | base-p27312 | 39589 | 39672 | +3.31% | -6.12% to +6.00% | +10.50% | -0.19% | +0.00% | +0.22% |
| 4 | 36 | base-p22192 | base-p832 | 38734 | 37577 | -1.15% | -7.05% to -0.43% | -3.31% | +0.40% | +0.00% | -5.30% |
| 5 | 47 | base-p33248 | base-p31856 | 36782 | 37439 | +0.58% | -3.41% to +4.93% | -0.72% | +1.16% | +0.01% | -3.08% |
| 8 | 50 | base-p32528 | base-p34240 | 37708 | 37417 | -0.54% | -1.36% to +1.18% | +0.78% | -1.07% | +0.00% | -1.44% |
| 9 | 53 | base-p27712 | base-p40592 | 38560 | 37919 | -0.27% | -2.44% to +0.40% | -0.59% | -0.36% | +0.00% | -1.68% |
| 12 | 39 | base-p17376 | base-p7248 | 38163 | 38709 | +1.26% | +0.16% to +2.26% | +5.13% | -0.44% | +0.00% | +0.28% |
| 13 | 37 | base-p32832 | base-p29200 | 37486 | 37717 | -0.32% | -3.50% to +6.47% | -0.17% | -0.03% | -0.01% | +4.12% |
| 16 | 28 | base-p6320 | base-p16928 | 39241 | 39517 | -0.91% | -1.11% to +2.26% | -0.50% | -0.95% | +0.01% | +1.45% |
| 17 | 40 | base-p32176 | base-p35664 | 39116 | 38755 | -0.65% | -2.80% to +0.87% | -0.60% | -0.78% | -0.00% | +1.21% |
| 20 | 49 | base-p17728 | base-p5696 | 37810 | 37309 | -1.19% | -6.13% to +4.36% | -3.91% | +0.15% | +0.00% | -2.31% |
| 21 | 45 | base-p11840 | base-p12848 | 38197 | 40263 | +5.87% | -2.54% to +7.23% | +16.01% | +0.47% | +0.00% | +0.60% |
| 24 | 32 | base-p16304 | base-p12080 | 39206 | 37985 | -3.11% | -11.03% to +2.96% | -8.83% | -0.02% | -0.00% | -4.19% |
| 25 | 34 | base-p37648 | base-p27008 | 38282 | 38372 | +0.87% | -4.47% to +1.55% | +2.23% | -0.17% | +0.00% | +2.80% |
| 28 | 52 | base-p12976 | base-p16256 | 39618 | 38925 | -0.37% | -3.80% to +2.83% | -0.21% | -0.45% | -0.00% | -0.84% |
| 29 | 4 | base-p40624 | base-p27648 | 37126 | 37291 | +0.31% | -2.13% to +1.94% | +1.41% | -0.44% | -0.00% | +4.43% |
| 32 | 13 | base-p26176 | base-p38000 | 37377 | 36683 | -1.83% | -5.55% to +4.87% | -4.78% | -0.37% | +0.00% | +0.42% |
| 33 | 26 | base-p21776 | base-p1440 | 39274 | 40664 | +0.27% | -0.17% to +11.47% | +1.46% | -0.22% | +0.01% | -1.42% |
| 36 | 23 | base-p26592 | base-p37584 | 38020 | 38200 | -0.16% | -2.14% to +1.59% | -1.73% | -0.57% | -0.00% | -0.16% |
| 37 | 20 | base-p31408 | base-p32768 | 39463 | 39371 | -2.34% | -5.41% to +3.74% | -7.08% | +0.42% | -0.00% | +1.53% |
| 40 | 46 | base-p22544 | base-p3376 | 37685 | 38878 | +3.32% | +0.31% to +4.93% | +6.09% | +1.93% | +0.00% | +6.60% |
| 41 | 51 | base-p2272 | base-p21632 | 38484 | 37495 | -3.21% | -6.44% to -0.19% | -10.57% | -0.55% | -0.00% | -5.22% |
| 44 | 9 | base-p20288 | base-p7008 | 39118 | 38953 | -1.03% | -6.03% to +5.31% | -3.47% | +0.24% | +0.01% | -1.35% |
| 45 | 25 | base-p11072 | base-p16224 | 38310 | 39379 | +6.02% | -4.17% to +7.72% | +17.63% | -0.01% | +0.00% | +5.63% |
| 48 | 22 | base-p15888 | base-p11408 | 37754 | 37742 | -0.22% | -1.52% to +4.93% | +0.17% | -0.37% | -0.00% | -0.92% |
| 49 | 33 | base-p26944 | base-p39424 | 39292 | 39319 | +0.46% | -4.33% to +4.86% | +1.53% | -0.15% | -0.00% | +4.39% |
| 52 | 42 | base-p12560 | base-p9504 | 38243 | 37569 | -1.91% | -4.87% to +2.30% | -6.15% | +0.77% | -0.00% | -3.34% |
| 53 | 24 | base-p37296 | base-p26896 | 36772 | 36912 | +0.54% | -0.47% to +1.04% | -0.08% | +0.82% | +0.00% | +0.01% |
| 56 | 2 | base-p15120 | base-p12160 | 38703 | 39842 | +1.85% | +1.38% to +3.61% | +2.75% | +1.09% | +0.00% | +2.67% |
| 57 | 21 | base-p1088 | base-p22096 | 38085 | 37948 | +0.17% | -1.45% to +3.48% | +1.08% | -0.72% | -0.00% | +1.23% |
| 60 | 6 | base-p21008 | base-p2192 | 38196 | 37824 | -1.98% | -3.31% to +0.11% | -3.65% | -1.12% | -0.00% | -2.66% |
| 61 | 12 | base-p15536 | base-p11808 | 37501 | 37721 | -0.06% | -0.90% to +2.53% | +1.64% | -0.71% | +0.00% | -1.92% |
| 64 | 11 | base-p736 | base-p22496 | 37835 | 37528 | -0.81% | -1.51% to -0.12% | -2.73% | -0.23% | +0.00% | -3.24% |
| 65 | 48 | base-p7088 | base-p19312 | 37639 | 36797 | -2.24% | -5.28% to +0.85% | -7.82% | +0.46% | -0.00% | +3.70% |
| 68 | 29 | base-p16960 | base-p6256 | 37463 | 39071 | +1.67% | -1.17% to +11.58% | +5.43% | -0.14% | +0.00% | -4.55% |
| 69 | 30 | base-p31760 | base-p36528 | 38293 | 38619 | +0.30% | -4.42% to +8.46% | +0.32% | +0.64% | -0.00% | +2.46% |
| 72 | 17 | base-p36160 | base-p32064 | 37965 | 37922 | -0.32% | -1.39% to +2.45% | -2.38% | +1.06% | -0.00% | -0.78% |
| 73 | 19 | base-p16608 | base-p6592 | 38717 | 37551 | -1.82% | -3.58% to +1.70% | -4.56% | -0.14% | -0.00% | +1.93% |
| 76 | 8 | base-p5552 | base-p17680 | 37708 | 37801 | +0.16% | -2.77% to +2.24% | -0.66% | +0.05% | -0.00% | -0.01% |
| 77 | 38 | base-p6672 | base-p16656 | 38473 | 38210 | -1.54% | -2.63% to +3.66% | -4.84% | +0.30% | +0.00% | -3.24% |
| 80 | 27 | base-p36576 | base-p31712 | 38481 | 37767 | -0.16% | -4.10% to +2.73% | +1.82% | -0.42% | +0.01% | +3.17% |
| 81 | 7 | base-p35808 | base-p32464 | 37160 | 35424 | -3.57% | -5.78% to -1.88% | -9.56% | -1.30% | +0.00% | -5.40% |
| 84 | 5 | base-p10304 | base-p12880 | 39584 | 39124 | -2.28% | -4.86% to +2.20% | -5.41% | -0.04% | -0.00% | +1.55% |
| 85 | 41 | base-p1856 | base-p23072 | 39607 | 39362 | -0.54% | -2.98% to +1.27% | -1.17% | -0.19% | -0.00% | -1.08% |
| 88 | 1 | base-p320 | base-p22848 | 37529 | 37013 | -0.72% | -9.06% to +2.33% | +0.28% | -1.04% | +0.01% | -0.05% |
| 89 | 31 | base-p1504 | base-p20528 | 39281 | 38161 | -2.84% | -6.35% to +0.58% | -7.72% | -0.65% | -0.00% | -2.64% |
| 92 | 3 | base-p25824 | base-p38336 | 38260 | 38801 | +0.95% | -0.46% to +3.21% | +0.88% | +1.44% | +0.00% | +2.30% |
| 93 | 44 | base-p38064 | base-p25440 | 37620 | 37362 | -1.44% | -2.39% to +2.15% | -3.06% | -0.42% | -0.01% | +1.37% |
| 96 | 35 | base-p11488 | base-p14400 | 37899 | 37087 | -2.14% | -3.42% to -0.59% | -3.77% | -1.55% | +0.01% | -1.56% |
| 97 | 18 | base-p5904 | base-p17280 | 38807 | 39386 | +0.78% | -0.08% to +3.63% | +1.27% | +0.37% | +0.00% | +0.87% |
| 100 | 10 | base-p30992 | base-p33184 | 39278 | 37581 | -5.93% | -7.06% to +14.46% | -15.22% | -0.74% | +0.00% | -7.93% |
| 101 | 15 | base-p10720 | base-p12528 | 37645 | 38829 | +1.86% | -0.69% to +5.56% | +1.68% | +0.48% | +0.00% | +0.79% |
| 104 | 16 | base-p21424 | base-p1840 | 38229 | 38198 | -0.40% | -0.78% to +0.68% | -3.07% | +0.73% | +0.00% | -1.75% |
| 105 | 43 | base-p27360 | base-p37920 | 38668 | 38525 | -0.99% | -2.53% to +1.03% | -2.25% | -0.60% | -0.00% | -2.40% |

## change-router: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -1.68% | -1.06% | -2.24% | -6.22% to +3.33% | +1.71% | +2.34% | +1.08% |
| cycles, user | -4.59% | -3.32% | -5.62% | -14.99% to +12.97% | +4.82% | +6.11% | +3.49% |
| cycles, kernel | -0.48% | -0.15% | -0.60% | -2.24% to +0.99% | +0.49% | +0.60% | +0.15% |
| instructions, user | -5.45% | -5.45% | -5.45% | -5.46% to -5.43% | +5.76% | +5.76% | +5.76% |
| L1 instruction-cache misses, user | -2.60% | -1.85% | -3.54% | -8.56% to +3.30% | +2.67% | +3.67% | +1.91% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 14 | base-p36880 | head-p36880 | 38647 | 37989 | -0.41% | -5.82% to +5.52% | -2.92% | +0.09% | -5.45% | -2.05% |
| 3 | 36 | base-p22192 | head-p22192 | 38274 | 37057 | -2.24% | -6.33% to +5.75% | -5.49% | -0.71% | -5.45% | -2.93% |
| 6 | 47 | base-p33248 | head-p33248 | 37224 | 36932 | -1.00% | -3.70% to +8.98% | -1.18% | -0.87% | -5.44% | -2.82% |
| 7 | 50 | base-p32528 | head-p32528 | 38434 | 38268 | -1.50% | -3.21% to +0.21% | -5.47% | +0.03% | -5.45% | +0.34% |
| 10 | 53 | base-p27712 | head-p27712 | 38117 | 37260 | -2.93% | -4.06% to +0.96% | -5.17% | -1.75% | -5.44% | -1.74% |
| 11 | 39 | base-p17376 | head-p17376 | 38082 | 37471 | -1.16% | -3.00% to -0.17% | -3.13% | -0.51% | -5.44% | -1.65% |
| 14 | 37 | base-p32832 | head-p32832 | 38623 | 37416 | -3.16% | -3.80% to +1.42% | -6.51% | -0.82% | -5.44% | -5.06% |
| 15 | 28 | base-p6320 | head-p6320 | 39045 | 38808 | -1.68% | -2.39% to +1.26% | -5.62% | +0.42% | -5.45% | -1.45% |
| 18 | 40 | base-p32176 | head-p32176 | 37484 | 37226 | -1.06% | -4.04% to +2.57% | -2.33% | -0.49% | -5.45% | -7.67% |
| 19 | 49 | base-p17728 | head-p17728 | 37567 | 37207 | -0.96% | -2.04% to -0.05% | -4.01% | -0.41% | -5.43% | +0.10% |
| 22 | 45 | base-p11840 | head-p11840 | 37836 | 36819 | -2.59% | -6.78% to +1.02% | -5.73% | -1.09% | -5.45% | -2.12% |
| 23 | 32 | base-p16304 | head-p16304 | 39330 | 37803 | -4.53% | -5.36% to -1.91% | -12.00% | -0.39% | -5.45% | -4.10% |
| 26 | 34 | base-p37648 | head-p37648 | 38748 | 38864 | -0.10% | -2.43% to +4.66% | +0.64% | +0.99% | -5.45% | +3.22% |
| 27 | 52 | base-p12976 | head-p12976 | 38854 | 37132 | -4.43% | -6.76% to -1.32% | -12.21% | -0.55% | -5.45% | -2.28% |
| 30 | 4 | base-p40624 | head-p40624 | 39989 | 37270 | -6.22% | -9.91% to -2.90% | -14.99% | -1.36% | -5.45% | -6.53% |
| 31 | 13 | base-p26176 | head-p26176 | 37745 | 37151 | -0.87% | -4.93% to +0.31% | -3.33% | +0.60% | -5.44% | -1.24% |
| 34 | 26 | base-p21776 | head-p21776 | 36772 | 37345 | -0.46% | -2.69% to +4.35% | -2.20% | +0.53% | -5.44% | -0.01% |
| 35 | 23 | base-p26592 | head-p26592 | 37800 | 36667 | -3.31% | -4.43% to +7.05% | -5.97% | -2.24% | -5.44% | -3.26% |
| 38 | 20 | base-p31408 | head-p31408 | 39997 | 38496 | -2.62% | -12.02% to +5.70% | -7.03% | -0.09% | -5.45% | -4.34% |
| 39 | 46 | base-p22544 | head-p22544 | 38935 | 37290 | -2.41% | -7.48% to +0.23% | -7.08% | -0.37% | -5.45% | -3.59% |
| 42 | 51 | base-p2272 | head-p2272 | 38413 | 37059 | -2.04% | -4.39% to -0.44% | -5.33% | -0.60% | -5.45% | -2.60% |
| 43 | 9 | base-p20288 | head-p20288 | 38148 | 37348 | -1.06% | -10.62% to +2.08% | -2.23% | -0.48% | -5.45% | -5.54% |
| 46 | 25 | base-p11072 | head-p11072 | 37881 | 39325 | +2.70% | -2.40% to +5.84% | +8.46% | -0.02% | -5.45% | +1.85% |
| 47 | 22 | base-p15888 | head-p15888 | 37839 | 37102 | -1.95% | -3.51% to +1.23% | -6.49% | +0.55% | -5.44% | -3.61% |
| 50 | 33 | base-p26944 | head-p26944 | 37689 | 39202 | +3.33% | -0.14% to +7.28% | +12.97% | -1.19% | -5.45% | +3.30% |
| 51 | 42 | base-p12560 | head-p12560 | 38090 | 37661 | -0.98% | -4.14% to +8.10% | -2.35% | +0.42% | -5.44% | -7.07% |
| 54 | 24 | base-p37296 | head-p37296 | 37104 | 37403 | -0.54% | -3.42% to +3.08% | +0.36% | -0.91% | -5.45% | -3.66% |
| 55 | 2 | base-p15120 | head-p15120 | 39003 | 37636 | -2.95% | -6.30% to +1.47% | -6.71% | -0.50% | -5.45% | -1.17% |
| 58 | 21 | base-p1088 | head-p1088 | 38064 | 37269 | -2.58% | -6.09% to +4.38% | -6.58% | -0.60% | -5.44% | -5.17% |
| 59 | 6 | base-p21008 | head-p21008 | 38202 | 38639 | +1.26% | -3.79% to +7.86% | +4.32% | -0.13% | -5.44% | -1.40% |
| 62 | 12 | base-p15536 | head-p15536 | 37597 | 36230 | -3.22% | -4.42% to -1.92% | -4.49% | -1.73% | -5.44% | -7.31% |
| 63 | 11 | base-p736 | head-p736 | 37503 | 36996 | -1.27% | -5.53% to +3.15% | -3.56% | -0.19% | -5.44% | -2.20% |
| 66 | 48 | base-p7088 | head-p7088 | 37676 | 36422 | -2.66% | -6.67% to +3.21% | -9.56% | +0.18% | -5.45% | -6.06% |
| 67 | 29 | base-p16960 | head-p16960 | 37256 | 36707 | -2.19% | -5.74% to +2.09% | -5.29% | -0.63% | -5.44% | -6.77% |
| 70 | 30 | base-p31760 | head-p31760 | 37395 | 37382 | +0.00% | -1.13% to +2.89% | +3.05% | -0.72% | -5.45% | +2.20% |
| 71 | 17 | base-p36160 | head-p36160 | 38360 | 37440 | -2.35% | -3.73% to -0.79% | -7.05% | +0.13% | -5.45% | -3.65% |
| 74 | 19 | base-p16608 | head-p16608 | 37766 | 36857 | -3.83% | -10.05% to -0.51% | -10.35% | -0.91% | -5.45% | -4.44% |
| 75 | 8 | base-p5552 | head-p5552 | 38194 | 37852 | -0.95% | -2.18% to +2.00% | -0.84% | -0.11% | -5.45% | -0.31% |
| 78 | 38 | base-p6672 | head-p6672 | 37561 | 37666 | -1.37% | -2.30% to +4.88% | -3.85% | -0.15% | -5.45% | -3.88% |
| 79 | 27 | base-p36576 | head-p36576 | 37707 | 36924 | -3.54% | -4.94% to -1.59% | -8.26% | -0.52% | -5.45% | -0.58% |
| 82 | 7 | base-p35808 | head-p35808 | 37691 | 36766 | -2.52% | -4.80% to +0.89% | -6.00% | -0.65% | -5.45% | -5.20% |
| 83 | 5 | base-p10304 | head-p10304 | 37367 | 37464 | +0.66% | -3.38% to +3.47% | +2.01% | -0.16% | -5.45% | -1.25% |
| 86 | 41 | base-p1856 | head-p1856 | 38124 | 38139 | -0.49% | -2.76% to +3.64% | +0.19% | -0.84% | -5.45% | -2.99% |
| 87 | 1 | base-p320 | head-p320 | 38139 | 37651 | -1.68% | -5.71% to +3.72% | -3.32% | -0.81% | -5.44% | +0.20% |
| 90 | 31 | base-p1504 | head-p1504 | 37265 | 37721 | -0.66% | -5.22% to +4.29% | +1.53% | -0.72% | -5.45% | -2.35% |
| 91 | 3 | base-p25824 | head-p25824 | 38054 | 38600 | +1.36% | -3.96% to +4.94% | +2.17% | +0.98% | -5.45% | +3.23% |
| 94 | 44 | base-p38064 | head-p38064 | 38137 | 37662 | -2.59% | -4.08% to +4.52% | -7.05% | +0.42% | -5.46% | -4.51% |
| 95 | 35 | base-p11488 | head-p11488 | 38425 | 37135 | -1.47% | -5.89% to +2.00% | -4.59% | +0.06% | -5.45% | +2.65% |
| 98 | 18 | base-p5904 | head-p5904 | 38399 | 37450 | -2.92% | -5.20% to -1.13% | -6.81% | -1.46% | -5.45% | -8.56% |
| 99 | 10 | base-p30992 | head-p30992 | 38304 | 37197 | -2.26% | -8.38% to +0.98% | -7.91% | -0.90% | -5.44% | -3.54% |
| 102 | 15 | base-p10720 | head-p10720 | 38172 | 37417 | -1.98% | -7.43% to +3.72% | -6.02% | -0.01% | -5.45% | -1.85% |
| 103 | 16 | base-p21424 | head-p21424 | 37454 | 38372 | +2.63% | -0.01% to +3.79% | +6.79% | +0.19% | -5.45% | -3.42% |
| 106 | 43 | base-p27360 | head-p27360 | 37655 | 37584 | -0.27% | -0.48% to +0.10% | -0.72% | +0.22% | -5.45% | +1.57% |

## Code aligned beyond 16 bytes

`base`: 6103 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5698), 0 aligned beyond 16 bytes.

`head`: 6064 input sections in `.text` (by alignment: 1: 182, 4: 115, 8: 108, 16: 5659), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

