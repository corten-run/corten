# json-size-per-thread: `rowsone` across placements, the gated run

Run sealed-v2-17eb9109-6f56-4717-95be-6eba76c73dfc, plan sha256 386e83ad33e1e593ca0827b37bcaa42e465fe69f16fdd9a0f767ce0400a1deec, inputs sha256 8ee78d098422d910bb60e73b561f567d2cd283d575a90c96d0ed0b1c6c0f3e8b (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 27d9fe5a400c08e4c307b83f569ae6062095c182, head 06c473435b0e12ed6289a3312b7d4f66af574ff4; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121713. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 a6d35a2f4e8f09d42ca9bec2ebc7e65d84d6d39b6c5afd465f6a673bc8d32b22, and link-orders.txt).

The workload as the plan declares it: GET /api/rows on one worker, the control for the two-worker workloads.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-rowsone, as recorded | 53 of 53 | -0.09% | +0.26% | -0.18% | |
| aa-rowsone, labels swapped | | +0.09% | +0.18% | -0.26% | A/A: **resolved** |
| change-rowsone | 53 of 53 | -0.12% | +0.26% | -0.29% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -2.31% to +2.12% (standard deviation 0.91%); the change's: -2.38% to +4.47%.

- The margin, `rowsone`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.115, p 0.321; Spearman's correlation with run order rho 0.101, p 0.468; zero inside -0.18% to +0.26%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 0.91%; Shapiro-Wilk p 0.430, Anderson-Darling p 0.296; models kept: normal and smoothed
- +2% of total cycles is +5.02% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 35 of 53 (resolution: 34; margin: 35) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 33 | yes | no |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 34 | yes | no |
| Change: margin | 33rd value `< 0.02` | 35 | yes | yes |

## aa-rowsone: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.09% | +0.26% | -0.18% | -2.31% to +2.12% | +0.09% | +0.18% | -0.26% |
| cycles, user | +0.11% | +0.78% | -0.33% | -2.42% to +3.74% | -0.10% | +0.34% | -0.67% |
| cycles, kernel | -0.15% | +0.40% | -0.30% | -2.86% to +2.44% | +0.15% | +0.30% | -0.40% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.00% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.27% | +0.82% | -1.09% | -6.58% to +7.86% | +0.28% | +1.11% | -0.81% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 10 | base-p30992 | base-p33184 | 33111 | 32792 | -0.95% | -3.41% to -0.12% | +0.34% | -2.00% | -0.00% | -1.44% |
| 4 | 27 | base-p36576 | base-p31712 | 33180 | 32680 | -1.92% | -3.45% to +0.71% | -1.98% | -0.80% | -0.00% | +7.86% |
| 5 | 9 | base-p20288 | base-p7008 | 32814 | 32820 | -0.09% | -0.96% to +3.75% | +1.46% | -0.28% | -0.00% | +1.89% |
| 8 | 52 | base-p12976 | base-p16256 | 32703 | 32786 | -0.25% | -1.07% to +1.70% | -0.32% | -0.20% | -0.00% | -0.47% |
| 9 | 26 | base-p21776 | base-p1440 | 32284 | 32562 | +0.43% | -0.94% to +2.49% | -0.70% | +1.21% | +0.00% | +4.47% |
| 12 | 28 | base-p6320 | base-p16928 | 32536 | 32587 | -0.12% | -1.87% to +0.27% | -0.49% | -0.64% | +0.00% | +0.80% |
| 13 | 48 | base-p7088 | base-p19312 | 33265 | 33339 | +0.72% | -0.53% to +2.21% | +1.45% | +0.65% | +0.00% | +2.84% |
| 16 | 21 | base-p1088 | base-p22096 | 33028 | 32835 | -0.62% | -1.60% to +0.92% | -1.85% | +0.40% | -0.00% | -3.56% |
| 17 | 35 | base-p11488 | base-p14400 | 33459 | 32794 | -2.31% | -3.20% to -0.57% | -2.42% | -1.87% | -0.00% | -1.52% |
| 20 | 22 | base-p15888 | base-p11408 | 32583 | 32697 | +0.26% | -1.09% to +0.61% | +1.47% | -0.41% | -0.00% | +3.30% |
| 21 | 8 | base-p5552 | base-p17680 | 32954 | 33066 | +1.44% | -1.15% to +3.28% | +0.98% | +0.53% | -0.00% | +0.90% |
| 24 | 1 | base-p320 | base-p22848 | 32557 | 32883 | +0.41% | -0.54% to +3.47% | +1.54% | +0.68% | +0.00% | +5.58% |
| 25 | 50 | base-p32528 | base-p34240 | 32637 | 32462 | -0.37% | -1.38% to +1.09% | +0.12% | -0.94% | -0.00% | -2.17% |
| 28 | 25 | base-p11072 | base-p16224 | 33056 | 33027 | -0.09% | -2.03% to +2.56% | -0.38% | +0.70% | +0.00% | +5.79% |
| 29 | 40 | base-p32176 | base-p35664 | 33219 | 33946 | +0.43% | -4.33% to +5.34% | +0.78% | +0.27% | +0.00% | +3.36% |
| 32 | 14 | base-p36880 | base-p27312 | 32195 | 32404 | -0.14% | -0.39% to +4.50% | +0.20% | +0.40% | +0.00% | +4.06% |
| 33 | 24 | base-p37296 | base-p26896 | 32917 | 32963 | -0.52% | -1.96% to +1.22% | +0.55% | -0.86% | -0.00% | -3.35% |
| 36 | 20 | base-p31408 | base-p32768 | 31844 | 32602 | +1.97% | +0.41% to +2.56% | +1.30% | +2.17% | +0.00% | +4.50% |
| 37 | 16 | base-p21424 | base-p1840 | 33054 | 33092 | +0.12% | -4.31% to +2.72% | +1.94% | -1.07% | -0.00% | -0.27% |
| 40 | 2 | base-p15120 | base-p12160 | 32718 | 32593 | -0.18% | -1.10% to -0.15% | -1.07% | +0.06% | -0.00% | -4.68% |
| 41 | 29 | base-p16960 | base-p6256 | 31997 | 32159 | +0.10% | -2.30% to +1.15% | +1.22% | -0.65% | -0.00% | -0.30% |
| 44 | 5 | base-p10304 | base-p12880 | 32749 | 32646 | -0.57% | -1.00% to +0.51% | -1.08% | +0.04% | +0.00% | -5.81% |
| 45 | 34 | base-p37648 | base-p27008 | 32790 | 32831 | -0.58% | -1.28% to +1.45% | +0.98% | -1.22% | +0.00% | -1.81% |
| 48 | 3 | base-p25824 | base-p38336 | 32827 | 32427 | -0.12% | -2.72% to +6.32% | +1.25% | -0.57% | -0.00% | -2.13% |
| 49 | 44 | base-p38064 | base-p25440 | 32512 | 32556 | +0.34% | -1.07% to +1.61% | -2.03% | +1.47% | +0.00% | -6.49% |
| 52 | 46 | base-p22544 | base-p3376 | 32624 | 32913 | +0.73% | +0.47% to +1.39% | +0.08% | +0.99% | +0.00% | +4.33% |
| 53 | 36 | base-p22192 | base-p832 | 32358 | 33000 | +1.92% | +1.62% to +2.17% | +1.38% | +2.21% | +0.00% | +0.82% |
| 56 | 18 | base-p5904 | base-p17280 | 32618 | 32338 | -0.74% | -3.07% to +0.73% | -2.01% | -0.34% | -0.00% | -2.41% |
| 57 | 30 | base-p31760 | base-p36528 | 32487 | 32722 | +1.03% | -1.18% to +5.58% | +0.06% | +1.86% | +0.00% | -1.09% |
| 60 | 51 | base-p2272 | base-p21632 | 32289 | 32417 | +0.25% | -1.62% to +6.40% | -1.55% | +1.55% | +0.00% | -1.88% |
| 61 | 19 | base-p16608 | base-p6592 | 33177 | 33425 | +0.90% | -0.20% to +2.53% | +1.51% | +0.82% | -0.00% | +4.02% |
| 64 | 43 | base-p27360 | base-p37920 | 32465 | 32577 | +0.40% | -13.75% to +2.56% | -0.78% | +1.22% | +0.00% | -6.58% |
| 65 | 42 | base-p12560 | base-p9504 | 32965 | 32833 | +0.15% | -15.22% to +3.12% | +2.40% | -1.32% | -0.00% | +5.39% |
| 68 | 32 | base-p16304 | base-p12080 | 32569 | 33054 | +1.52% | -0.27% to +3.83% | +3.17% | +1.04% | +0.00% | -2.64% |
| 69 | 15 | base-p10720 | base-p12528 | 33122 | 32594 | -1.60% | -3.83% to +0.27% | -0.35% | -2.86% | -0.00% | +4.99% |
| 72 | 4 | base-p40624 | base-p27648 | 32874 | 32478 | -0.95% | -2.55% to -0.31% | -1.23% | -1.58% | -0.00% | -0.84% |
| 73 | 31 | base-p1504 | base-p20528 | 32341 | 32537 | +0.60% | -1.17% to +1.79% | +2.43% | -0.73% | +0.00% | -1.48% |
| 76 | 39 | base-p17376 | base-p7248 | 32839 | 33227 | +1.46% | +0.34% to +2.86% | +3.74% | +1.23% | +0.00% | +3.12% |
| 77 | 11 | base-p736 | base-p22496 | 32507 | 32739 | +0.51% | +0.03% to +3.14% | +0.11% | +1.60% | +0.00% | -4.76% |
| 80 | 49 | base-p17728 | base-p5696 | 33238 | 33191 | -0.20% | -5.27% to +0.74% | -0.68% | -0.87% | -0.00% | -0.71% |
| 81 | 38 | base-p6672 | base-p16656 | 32925 | 32600 | -0.98% | -1.68% to +0.47% | -1.94% | -0.72% | -0.00% | +0.58% |
| 84 | 45 | base-p11840 | base-p12848 | 32567 | 32471 | -0.61% | -1.52% to +2.18% | +1.10% | -0.27% | -0.00% | -1.76% |
| 85 | 41 | base-p1856 | base-p23072 | 32422 | 32415 | -0.43% | -1.07% to +2.05% | +0.30% | -0.02% | -0.00% | -0.81% |
| 88 | 7 | base-p35808 | base-p32464 | 32616 | 32578 | +0.78% | -1.73% to +1.92% | -0.40% | +1.57% | -0.00% | -4.53% |
| 89 | 23 | base-p26592 | base-p37584 | 32552 | 32702 | +0.92% | -2.55% to +2.58% | +2.10% | +0.02% | +0.00% | +2.54% |
| 92 | 17 | base-p36160 | base-p32064 | 32961 | 32924 | +0.02% | -2.11% to +0.83% | -1.24% | +0.48% | -0.00% | -3.62% |
| 93 | 33 | base-p26944 | base-p39424 | 32932 | 32791 | -0.42% | -10.25% to +2.45% | -0.81% | -0.16% | -0.00% | -0.19% |
| 96 | 6 | base-p21008 | base-p2192 | 32677 | 32493 | -0.31% | -11.29% to +1.40% | -0.33% | -0.30% | -0.00% | +0.38% |
| 97 | 47 | base-p33248 | base-p31856 | 32791 | 33054 | +0.82% | +0.29% to +1.36% | +2.07% | -0.15% | -0.00% | -1.39% |
| 100 | 53 | base-p27712 | base-p40592 | 32957 | 33459 | +2.12% | -1.77% to +2.41% | +0.79% | +2.44% | +0.00% | +1.46% |
| 101 | 12 | base-p15536 | base-p11808 | 32606 | 32515 | -0.46% | -3.62% to +1.51% | -0.30% | -0.64% | -0.00% | +0.83% |
| 104 | 37 | base-p32832 | base-p29200 | 32474 | 32472 | -0.18% | -1.57% to +0.35% | -0.23% | -0.17% | -0.00% | +0.76% |
| 105 | 13 | base-p26176 | base-p38000 | 32696 | 32508 | -0.57% | -2.43% to +0.90% | -1.52% | -0.58% | -0.00% | +3.15% |

## change-rowsone: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.12% | +0.26% | -0.29% | -2.38% to +4.47% | +0.12% | +0.32% | -0.26% |
| cycles, user | +0.28% | +0.70% | -0.27% | -2.59% to +7.26% | -0.28% | +0.27% | -0.69% |
| cycles, kernel | -0.06% | +0.23% | -0.33% | -2.43% to +2.54% | +0.08% | +0.33% | -0.23% |
| instructions, user | +0.06% | +0.06% | +0.06% | +0.06% to +0.07% | -0.06% | -0.06% | -0.06% |
| L1 instruction-cache misses, user | -0.16% | +0.82% | -0.75% | -6.44% to +7.35% | +0.16% | +0.83% | -0.75% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 10 | base-p30992 | head-p30992 | 32631 | 32575 | -0.26% | -0.48% to -0.10% | -0.06% | -0.21% | +0.06% | +0.26% |
| 3 | 27 | base-p36576 | head-p36576 | 33103 | 32487 | -0.45% | -6.36% to +0.23% | -0.32% | -2.02% | +0.06% | -0.34% |
| 6 | 9 | base-p20288 | head-p20288 | 32528 | 32666 | -0.17% | -1.17% to +1.77% | +2.01% | -1.35% | +0.06% | +1.92% |
| 7 | 52 | base-p12976 | head-p12976 | 33381 | 32882 | -1.48% | -5.78% to +1.44% | -2.38% | -0.87% | +0.06% | -2.17% |
| 10 | 26 | base-p21776 | head-p21776 | 32522 | 33111 | +0.79% | -0.52% to +5.26% | +1.59% | +0.90% | +0.07% | +5.19% |
| 11 | 28 | base-p6320 | head-p6320 | 32139 | 32191 | +0.51% | -1.17% to +3.06% | +0.50% | +0.75% | +0.06% | -0.97% |
| 14 | 48 | base-p7088 | head-p7088 | 32847 | 34004 | +4.47% | +0.10% to +6.62% | +7.26% | +2.54% | +0.07% | +3.22% |
| 15 | 21 | base-p1088 | head-p1088 | 32913 | 32980 | -0.29% | -1.97% to +5.97% | -0.99% | +0.19% | +0.06% | -0.64% |
| 18 | 35 | base-p11488 | head-p11488 | 33237 | 32974 | -0.00% | -2.22% to +0.45% | +0.98% | -0.84% | +0.06% | -2.93% |
| 19 | 22 | base-p15888 | head-p15888 | 32707 | 32785 | +0.16% | -0.63% to +1.11% | +1.33% | -0.60% | +0.06% | +2.62% |
| 22 | 8 | base-p5552 | head-p5552 | 32438 | 32293 | -0.44% | -3.28% to +2.80% | -0.88% | -0.15% | +0.06% | +0.83% |
| 23 | 1 | base-p320 | head-p320 | 32572 | 33016 | +0.81% | -3.94% to +12.41% | +1.91% | +0.11% | +0.06% | +3.97% |
| 26 | 50 | base-p32528 | head-p32528 | 33134 | 33045 | -0.27% | -0.74% to +2.73% | +1.26% | -1.19% | +0.06% | -0.35% |
| 27 | 25 | base-p11072 | head-p11072 | 33016 | 33582 | +1.73% | +0.15% to +3.38% | +2.19% | +1.66% | +0.07% | +7.35% |
| 30 | 40 | base-p32176 | head-p32176 | 32450 | 32852 | +1.13% | +0.20% to +10.40% | +2.34% | +0.62% | +0.07% | -1.05% |
| 31 | 14 | base-p36880 | head-p36880 | 32856 | 32312 | -1.59% | -5.55% to -0.56% | -0.73% | -2.17% | +0.06% | +0.60% |
| 34 | 24 | base-p37296 | head-p37296 | 32744 | 32621 | -0.45% | -2.98% to +0.76% | -0.76% | -0.25% | +0.06% | +0.71% |
| 35 | 20 | base-p31408 | head-p31408 | 32538 | 32814 | +0.26% | -7.42% to +2.37% | +0.31% | +0.23% | +0.07% | +0.82% |
| 38 | 16 | base-p21424 | head-p21424 | 33115 | 32844 | -0.12% | -2.24% to +1.02% | -0.59% | +0.07% | +0.06% | -1.07% |
| 39 | 2 | base-p15120 | head-p15120 | 32541 | 32807 | +0.82% | -3.23% to +12.03% | +1.53% | +0.34% | +0.06% | +0.93% |
| 42 | 29 | base-p16960 | head-p16960 | 32757 | 32899 | +0.66% | -0.60% to +2.38% | +0.32% | +0.66% | +0.07% | +0.97% |
| 43 | 5 | base-p10304 | head-p10304 | 33136 | 32680 | -1.63% | -2.11% to -0.73% | -2.59% | -0.79% | +0.06% | -3.76% |
| 46 | 34 | base-p37648 | head-p37648 | 32475 | 32791 | +0.86% | -3.73% to +2.09% | +1.60% | +0.37% | +0.06% | +0.67% |
| 47 | 3 | base-p25824 | head-p25824 | 32400 | 32841 | -0.10% | -3.41% to +3.18% | -1.25% | +0.67% | +0.07% | -0.10% |
| 50 | 44 | base-p38064 | head-p38064 | 33154 | 32800 | -0.76% | -2.79% to -0.23% | -0.31% | -1.15% | +0.06% | -3.88% |
| 51 | 46 | base-p22544 | head-p22544 | 32504 | 33185 | +2.06% | -0.72% to +4.78% | +3.66% | +1.02% | +0.07% | +2.60% |
| 54 | 36 | base-p22192 | head-p22192 | 32120 | 32739 | +1.86% | +1.43% to +2.11% | +2.75% | +0.95% | +0.07% | +0.90% |
| 55 | 18 | base-p5904 | head-p5904 | 32577 | 32887 | +1.18% | +0.43% to +1.51% | +1.95% | +0.26% | +0.07% | -1.44% |
| 58 | 30 | base-p31760 | head-p31760 | 32478 | 32578 | +0.31% | -1.95% to +2.60% | +0.89% | -0.06% | +0.06% | -0.55% |
| 59 | 51 | base-p2272 | head-p2272 | 32267 | 32561 | +1.11% | -0.45% to +6.17% | +0.70% | +2.15% | +0.07% | -3.21% |
| 62 | 19 | base-p16608 | head-p16608 | 32688 | 32331 | -1.16% | -1.67% to +0.53% | -0.38% | -0.71% | +0.06% | +0.88% |
| 63 | 43 | base-p27360 | head-p27360 | 32707 | 32948 | +0.74% | -1.44% to +5.02% | +1.41% | +0.36% | +0.06% | -6.22% |
| 66 | 42 | base-p12560 | head-p12560 | 32389 | 32476 | +0.26% | -0.45% to +1.82% | +0.62% | +0.03% | +0.06% | +0.96% |
| 67 | 32 | base-p16304 | head-p16304 | 32695 | 32542 | -0.78% | -1.10% to +1.16% | +0.61% | -1.39% | +0.06% | +1.71% |
| 70 | 15 | base-p10720 | head-p10720 | 32734 | 32587 | -0.65% | -1.50% to +0.46% | -1.34% | +0.51% | +0.06% | +3.74% |
| 71 | 4 | base-p40624 | head-p40624 | 32918 | 32944 | +0.08% | -0.27% to +1.12% | -0.22% | +0.20% | +0.06% | +1.41% |
| 74 | 31 | base-p1504 | head-p1504 | 32323 | 32866 | +1.49% | +1.27% to +2.04% | +1.23% | +1.92% | +0.07% | -1.12% |
| 75 | 39 | base-p17376 | head-p17376 | 32543 | 32450 | -0.36% | -0.67% to +0.33% | -0.83% | +0.40% | +0.06% | -3.34% |
| 78 | 11 | base-p736 | head-p736 | 32839 | 32294 | -1.86% | -8.30% to +0.70% | -2.45% | -1.45% | +0.06% | -1.27% |
| 79 | 49 | base-p17728 | head-p17728 | 32830 | 32392 | -0.57% | -1.74% to +1.08% | -0.27% | -0.56% | +0.06% | -1.76% |
| 82 | 38 | base-p6672 | head-p6672 | 32947 | 32286 | -1.24% | -2.45% to +3.18% | -1.84% | -0.36% | +0.06% | -0.31% |
| 83 | 45 | base-p11840 | head-p11840 | 32743 | 33186 | +1.08% | -2.32% to +1.69% | +1.58% | -0.26% | +0.06% | +2.15% |
| 86 | 41 | base-p1856 | head-p1856 | 32484 | 32940 | +2.53% | -0.14% to +7.41% | +3.36% | +2.04% | +0.07% | -1.30% |
| 87 | 7 | base-p35808 | head-p35808 | 33054 | 32477 | -1.75% | -4.70% to +2.50% | -0.20% | -2.43% | +0.06% | -6.44% |
| 90 | 23 | base-p26592 | head-p26592 | 32803 | 32237 | -1.29% | -2.01% to -0.88% | -0.16% | -2.01% | +0.06% | -0.16% |
| 91 | 17 | base-p36160 | head-p36160 | 32739 | 32318 | -1.46% | -2.07% to +0.12% | -0.78% | -1.90% | +0.06% | -2.85% |
| 94 | 33 | base-p26944 | head-p26944 | 33056 | 32872 | -0.46% | -0.81% to -0.30% | -1.21% | -0.29% | +0.06% | -1.45% |
| 95 | 6 | base-p21008 | head-p21008 | 32818 | 32826 | -0.19% | -1.15% to +0.27% | +0.06% | -0.65% | +0.06% | +2.43% |
| 98 | 47 | base-p33248 | head-p33248 | 33007 | 33060 | +0.54% | -0.51% to +1.11% | +1.04% | +0.26% | +0.07% | +3.48% |
| 99 | 53 | base-p27712 | head-p27712 | 33008 | 32895 | -0.25% | -1.68% to +1.41% | +0.28% | -0.33% | +0.06% | -0.75% |
| 102 | 12 | base-p15536 | head-p15536 | 33445 | 32728 | -2.38% | -3.49% to +1.31% | -2.11% | -2.38% | +0.06% | -2.24% |
| 103 | 37 | base-p32832 | head-p32832 | 32537 | 32369 | -0.82% | -2.51% to +3.02% | -1.03% | -1.10% | +0.06% | -4.97% |
| 106 | 13 | base-p26176 | head-p26176 | 32806 | 32960 | +0.82% | -3.17% to +2.01% | -1.40% | +2.32% | +0.07% | +1.50% |

## Code aligned beyond 16 bytes

`base`: 4223 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 45, 16: 3915), 0 aligned beyond 16 bytes.

`head`: 4223 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 45, 16: 3915), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

