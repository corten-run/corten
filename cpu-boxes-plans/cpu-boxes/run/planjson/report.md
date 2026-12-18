# cpu-boxes: `planjson` across placements, the gated run

Run sealed-v2-a0f6cc66-e17d-472e-a7dd-d707be9b112e, plan sha256 aaee089ff29ecafa18995456b51a49d4f5df0ac73b28eb5f78bf2ba1c6b1a5f5, inputs sha256 b657d3bf6762844a5a58b0bd06ce8b8c4aa2117bd6d3fe33bed8fbb612fe1a63 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base e43df9a240c4ff9c2e4c536ddcd11345d17c2529, head 19eae082080263946869fb5032c14a03a43950b1; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 53 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121841. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 33rd smallest of the 53 placement medians and the lower bound the 21st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 7504324a57ef7ee4b355250b2e70f02680c2e9d36254c61da86140b48563495f, and link-orders.txt).

The workload as the plan declares it: GET /api/json, an API's planned JSON read (Json(42) through the API stages, no middleware, the default policy) on one worker, as the multiworker probe serves it with 1 after the port. Head hands the matched route to the plan beside the request instead of boxing it in the request's extension map, keeps the serialized Vec<u8> in the answer's body instead of making it Bytes (which allocates a shared count for a vector with room to spare), and copies the answer behind its head in the connection; the planned body box holds an enum where it held Bytes, and the thread's spare extension map slot is a Cell<Option<Extensions>> (kind 3). Ordinary class: no deliberate wait, pipelining or compression.

K = 53 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-planjson, as recorded | 53 of 53 | +0.13% | +0.40% | -0.23% | |
| aa-planjson, labels swapped | | -0.13% | +0.23% | -0.40% | A/A: **resolved** |
| change-planjson | 53 of 53 | -1.36% | -0.64% | -1.56% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -3.82% to +2.07% (standard deviation 1.25%); the change's: -4.46% to +1.43%.

- The margin, `planjson`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -6.6e-2, p 0.731; Spearman's correlation with run order rho 0.012, p 0.931; zero inside -0.23% to +0.40%, the 21st to the 33rd sorted median: yes)
  - placement medians: standard deviation 1.25%; Shapiro-Wilk p 0.104, Anderson-Darling p 0.221; models kept: normal and smoothed
- +2% of total cycles is +8.33% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 34 of 53 (resolution: 34; margin: 34) if the remaining placements are valid. All 53 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 33rd value `< 0.02` | 34 | yes | yes |
| A/A labels swapped: resolution | 33rd value `< 0.02` | 34 | yes | yes |
| Change: margin | 33rd value `< 0.02` | 33 | yes | no |

## aa-planjson: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.13% | +0.40% | -0.23% | -3.82% to +2.07% | -0.13% | +0.23% | -0.40% |
| cycles, user | -0.10% | +0.26% | -0.77% | -5.53% to +6.01% | +0.18% | +0.78% | -0.26% |
| cycles, kernel | +0.16% | +0.46% | -0.32% | -3.11% to +2.80% | -0.14% | +0.33% | -0.45% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.10% to +0.07% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.34% | +1.09% | -0.44% | -7.24% to +5.43% | -0.34% | +0.46% | -1.06% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 19 | base-p16608 | base-p6592 | 23544 | 23787 | +0.86% | -0.26% to +2.64% | +2.13% | +0.38% | +0.00% | -4.15% |
| 4 | 32 | base-p16304 | base-p12080 | 23481 | 23579 | +0.41% | -1.08% to +4.66% | +0.26% | +0.46% | +0.03% | -0.44% |
| 5 | 11 | base-p736 | base-p22496 | 23591 | 23950 | +0.77% | -1.04% to +4.39% | +0.10% | +0.97% | -0.00% | +1.77% |
| 8 | 23 | base-p26592 | base-p37584 | 23686 | 23592 | -0.39% | -2.07% to +4.03% | -0.18% | +0.28% | +0.00% | +2.97% |
| 9 | 31 | base-p1504 | base-p20528 | 23589 | 23586 | -0.14% | -2.33% to +1.91% | +0.98% | -1.26% | +0.04% | +1.07% |
| 12 | 3 | base-p25824 | base-p38336 | 23560 | 23383 | +0.82% | -2.84% to +2.92% | +2.93% | +0.16% | +0.06% | +3.11% |
| 13 | 5 | base-p10304 | base-p12880 | 23217 | 23194 | -1.43% | -7.50% to +2.66% | -2.52% | -1.08% | -0.08% | +2.87% |
| 16 | 30 | base-p31760 | base-p36528 | 23561 | 23810 | +1.05% | -0.18% to +7.71% | +0.08% | +1.36% | -0.05% | +1.28% |
| 17 | 28 | base-p6320 | base-p16928 | 23522 | 23506 | +0.40% | -0.97% to +3.36% | -1.64% | +1.14% | +0.07% | +0.35% |
| 20 | 40 | base-p32176 | base-p35664 | 23088 | 23567 | +2.07% | +1.16% to +2.48% | +1.07% | +2.40% | -0.01% | -3.49% |
| 21 | 43 | base-p27360 | base-p37920 | 23568 | 23667 | +0.55% | -0.81% to +1.61% | -4.06% | +1.92% | -0.00% | +3.51% |
| 24 | 15 | base-p10720 | base-p12528 | 24111 | 24206 | -0.24% | -1.43% to +3.00% | -0.20% | +0.27% | +0.00% | -2.06% |
| 25 | 17 | base-p36160 | base-p32064 | 23440 | 23512 | +0.32% | -12.10% to +2.82% | +0.76% | +0.14% | +0.02% | -0.28% |
| 28 | 48 | base-p7088 | base-p19312 | 23540 | 23518 | +0.19% | -1.52% to +3.23% | +4.91% | -0.92% | +0.00% | +0.97% |
| 29 | 53 | base-p27712 | base-p40592 | 23622 | 23556 | +0.13% | -1.08% to +0.55% | -1.65% | +0.61% | +0.00% | +5.29% |
| 32 | 9 | base-p20288 | base-p7008 | 23949 | 23262 | -1.94% | -3.49% to +1.52% | -0.10% | -2.23% | -0.00% | -1.31% |
| 33 | 13 | base-p26176 | base-p38000 | 23538 | 23150 | -1.20% | -1.71% to +36.47% | -0.77% | -1.10% | -0.00% | +1.27% |
| 36 | 20 | base-p31408 | base-p32768 | 23560 | 23570 | -0.18% | -0.60% to +3.68% | +2.61% | -0.71% | -0.00% | -0.80% |
| 37 | 50 | base-p32528 | base-p34240 | 23700 | 23329 | -1.63% | -2.90% to -0.87% | -2.45% | -1.87% | +0.07% | -4.42% |
| 40 | 39 | base-p17376 | base-p7248 | 23355 | 23407 | +0.03% | -0.99% to +6.94% | +3.50% | -0.61% | -0.07% | +2.15% |
| 41 | 38 | base-p6672 | base-p16656 | 23694 | 23592 | +0.93% | -5.54% to +2.72% | -1.65% | +1.40% | -0.00% | -2.41% |
| 44 | 25 | base-p11072 | base-p16224 | 23627 | 23292 | -1.12% | -3.52% to -0.11% | -1.10% | -1.16% | -0.00% | -1.18% |
| 45 | 14 | base-p36880 | base-p27312 | 24083 | 23604 | -2.83% | -4.32% to +0.14% | -3.55% | -2.57% | +0.00% | +0.34% |
| 48 | 6 | base-p21008 | base-p2192 | 23417 | 23505 | +0.38% | -0.53% to +1.41% | -0.74% | +0.99% | +0.00% | +0.27% |
| 49 | 36 | base-p22192 | base-p832 | 23460 | 23677 | +0.25% | -0.64% to +2.08% | +0.70% | +0.52% | -0.00% | -1.78% |
| 52 | 8 | base-p5552 | base-p17680 | 23489 | 23482 | -0.54% | -0.96% to +3.91% | +1.80% | -0.96% | +0.01% | +2.37% |
| 53 | 45 | base-p11840 | base-p12848 | 23426 | 23477 | +0.62% | -8.64% to +1.22% | +3.81% | -0.40% | -0.04% | -0.43% |
| 56 | 47 | base-p33248 | base-p31856 | 23657 | 23676 | +0.13% | -2.94% to +9.28% | -1.36% | +0.63% | +0.00% | +0.53% |
| 57 | 35 | base-p11488 | base-p14400 | 23567 | 23346 | -1.31% | -1.60% to -0.34% | -3.45% | -0.49% | -0.00% | +1.40% |
| 60 | 41 | base-p1856 | base-p23072 | 23557 | 23952 | +1.07% | -0.65% to +2.57% | +2.40% | +0.90% | +0.00% | +0.30% |
| 61 | 29 | base-p16960 | base-p6256 | 23773 | 23774 | -0.50% | -2.56% to +2.52% | +1.49% | -1.04% | -0.03% | +1.09% |
| 64 | 12 | base-p15536 | base-p11808 | 23469 | 23745 | +0.96% | -0.57% to +1.53% | +4.32% | -0.10% | -0.04% | -2.44% |
| 65 | 37 | base-p32832 | base-p29200 | 24088 | 23814 | -1.54% | -3.46% to +0.32% | -3.36% | -0.46% | -0.00% | -4.36% |
| 68 | 34 | base-p37648 | base-p27008 | 23832 | 23895 | -0.89% | -4.91% to +1.40% | -5.31% | +0.53% | -0.00% | -2.93% |
| 69 | 2 | base-p15120 | base-p12160 | 22967 | 23375 | +1.77% | -2.10% to +3.82% | -1.46% | +2.80% | -0.01% | +5.43% |
| 72 | 52 | base-p12976 | base-p16256 | 23395 | 23757 | +2.02% | -0.86% to +3.85% | +2.52% | +1.89% | +0.01% | -1.99% |
| 73 | 22 | base-p15888 | base-p11408 | 23907 | 23318 | -2.68% | -5.38% to -1.61% | -2.97% | -2.91% | -0.00% | -4.94% |
| 76 | 21 | base-p1088 | base-p22096 | 23854 | 23722 | -0.60% | -1.68% to +1.20% | -1.73% | +0.03% | -0.00% | -1.27% |
| 77 | 26 | base-p21776 | base-p1440 | 23841 | 23304 | -0.84% | -5.16% to -0.43% | -3.78% | -0.62% | +0.05% | -7.24% |
| 80 | 42 | base-p12560 | base-p9504 | 23697 | 23336 | -1.55% | -2.14% to +0.27% | -1.06% | -1.27% | -0.00% | +1.83% |
| 81 | 27 | base-p36576 | base-p31712 | 23799 | 24212 | +1.64% | -2.26% to +2.73% | +0.27% | +1.61% | -0.01% | -2.23% |
| 84 | 1 | base-p320 | base-p22848 | 23641 | 23729 | -0.23% | -2.02% to +0.96% | -0.38% | -0.20% | -0.00% | +3.09% |
| 85 | 46 | base-p22544 | base-p3376 | 23216 | 23555 | +1.08% | +0.59% to +2.51% | +6.01% | +0.38% | +0.00% | +4.67% |
| 88 | 7 | base-p35808 | base-p32464 | 23617 | 23655 | +0.12% | -1.33% to +2.94% | +2.36% | -0.24% | +0.05% | +1.31% |
| 89 | 24 | base-p37296 | base-p26896 | 23252 | 23364 | +0.68% | -2.20% to +1.59% | +0.90% | +0.75% | -0.10% | +0.01% |
| 92 | 44 | base-p38064 | base-p25440 | 23535 | 23846 | +1.32% | -7.72% to +3.07% | +0.26% | +1.65% | -0.01% | -3.85% |
| 93 | 4 | base-p40624 | base-p27648 | 23377 | 23756 | +1.56% | +0.42% to +2.72% | -0.88% | +2.04% | +0.00% | -2.12% |
| 96 | 10 | base-p30992 | base-p33184 | 23531 | 23751 | -0.41% | -0.99% to +4.02% | -0.67% | -0.32% | -0.01% | +0.95% |
| 97 | 16 | base-p21424 | base-p1840 | 23700 | 23738 | +0.16% | -0.57% to +1.16% | +0.24% | +0.23% | -0.06% | +1.16% |
| 100 | 18 | base-p5904 | base-p17280 | 24566 | 23395 | -3.82% | -7.35% to +0.00% | -5.53% | -3.11% | +0.01% | +2.72% |
| 101 | 49 | base-p17728 | base-p5696 | 23467 | 24039 | +1.39% | -0.63% to +3.75% | -0.08% | +1.88% | -0.00% | +5.03% |
| 104 | 51 | base-p2272 | base-p21632 | 23600 | 23815 | +0.98% | -0.99% to +1.81% | +2.37% | +0.46% | -0.05% | -6.57% |
| 105 | 33 | base-p26944 | base-p39424 | 24061 | 23907 | -0.57% | -0.79% to -0.43% | -1.13% | -0.39% | +0.01% | +3.21% |

## change-planjson: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -1.36% | -0.64% | -1.56% | -4.46% to +1.43% | +1.38% | +1.59% | +0.64% |
| cycles, user | -3.52% | -2.97% | -4.07% | -10.01% to +1.61% | +3.65% | +4.24% | +3.06% |
| cycles, kernel | -0.49% | -0.09% | -0.70% | -4.08% to +2.27% | +0.50% | +0.71% | +0.09% |
| instructions, user | -4.63% | -4.63% | -4.63% | -4.72% to -4.52% | +4.86% | +4.86% | +4.86% |
| L1 instruction-cache misses, user | -5.66% | -4.38% | -6.29% | -13.15% to +3.93% | +6.04% | +6.72% | +4.58% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 19 | base-p16608 | head-p16608 | 23728 | 23233 | -2.30% | -3.51% to -0.84% | -6.11% | -1.11% | -4.61% | -9.34% |
| 3 | 32 | base-p16304 | head-p16304 | 23668 | 23155 | -2.29% | -2.99% to -1.40% | -2.96% | -1.53% | -4.64% | -6.20% |
| 6 | 11 | base-p736 | head-p736 | 23524 | 23149 | -1.44% | -3.72% to -0.92% | -5.48% | -0.05% | -4.60% | -13.15% |
| 7 | 23 | base-p26592 | head-p26592 | 23414 | 23457 | +0.35% | -0.38% to +0.84% | -2.08% | +1.11% | -4.65% | -4.00% |
| 10 | 31 | base-p1504 | head-p1504 | 23102 | 23125 | +0.19% | -1.70% to +1.07% | -4.04% | +0.82% | -4.63% | -0.19% |
| 11 | 3 | base-p25824 | head-p25824 | 23645 | 23239 | -1.71% | -4.02% to +0.43% | -3.17% | -1.32% | -4.56% | -9.14% |
| 14 | 5 | base-p10304 | head-p10304 | 23710 | 23572 | -0.58% | -2.45% to +1.00% | -3.97% | -0.17% | -4.63% | -5.38% |
| 15 | 30 | base-p31760 | head-p31760 | 23531 | 23173 | -1.41% | -1.87% to +0.86% | -3.19% | -0.49% | -4.63% | -6.29% |
| 18 | 28 | base-p6320 | head-p6320 | 23446 | 22862 | -2.49% | -4.83% to -0.56% | -6.10% | -1.57% | -4.68% | -4.10% |
| 19 | 40 | base-p32176 | head-p32176 | 23545 | 23598 | +0.46% | -0.86% to +1.30% | -1.36% | +1.28% | -4.69% | -2.50% |
| 22 | 43 | base-p27360 | head-p27360 | 23480 | 23616 | +0.67% | -1.42% to +1.23% | -3.37% | +1.69% | -4.60% | -2.59% |
| 23 | 15 | base-p10720 | head-p10720 | 23644 | 23254 | -1.81% | -2.90% to +0.19% | -4.07% | -1.10% | -4.65% | -7.81% |
| 26 | 17 | base-p36160 | head-p36160 | 23587 | 23031 | -2.19% | -5.58% to -0.12% | -10.01% | +0.41% | -4.64% | -6.62% |
| 27 | 48 | base-p7088 | head-p7088 | 23508 | 23275 | -1.36% | -1.62% to +0.39% | -2.06% | -0.59% | -4.72% | -8.00% |
| 30 | 53 | base-p27712 | head-p27712 | 23919 | 23310 | -2.73% | -11.93% to -0.24% | -8.71% | -0.80% | -4.63% | -5.81% |
| 31 | 9 | base-p20288 | head-p20288 | 23639 | 23443 | -0.64% | -5.30% to +0.39% | -2.33% | -0.09% | -4.63% | -5.66% |
| 34 | 13 | base-p26176 | head-p26176 | 23337 | 23532 | +0.44% | -0.71% to +1.74% | -0.75% | +1.19% | -4.63% | -4.15% |
| 35 | 20 | base-p31408 | head-p31408 | 23703 | 23294 | -1.38% | -3.40% to -1.11% | -4.12% | -0.71% | -4.53% | -7.44% |
| 38 | 50 | base-p32528 | head-p32528 | 23016 | 22747 | -0.90% | -4.82% to -0.47% | -5.05% | +0.10% | -4.63% | -8.31% |
| 39 | 39 | base-p17376 | head-p17376 | 23585 | 23537 | -0.24% | -1.96% to +0.25% | -0.50% | -0.08% | -4.63% | -0.95% |
| 42 | 38 | base-p6672 | head-p6672 | 23345 | 23204 | -0.61% | -1.63% to +1.05% | -1.46% | -0.81% | -4.63% | -6.46% |
| 43 | 25 | base-p11072 | head-p11072 | 23255 | 23439 | +0.73% | +0.58% to +2.31% | -1.37% | +1.59% | -4.62% | -3.52% |
| 46 | 14 | base-p36880 | head-p36880 | 23750 | 23092 | -2.79% | -3.37% to -0.46% | -7.65% | -0.59% | -4.65% | -8.95% |
| 47 | 6 | base-p21008 | head-p21008 | 23114 | 23230 | +0.83% | -2.12% to +2.69% | -4.38% | +2.27% | -4.63% | -8.65% |
| 50 | 36 | base-p22192 | head-p22192 | 23587 | 23043 | -1.82% | -3.45% to -1.24% | -3.28% | -1.36% | -4.63% | +0.69% |
| 51 | 8 | base-p5552 | head-p5552 | 23358 | 23301 | -0.20% | -3.37% to +4.85% | -2.97% | -0.30% | -4.63% | -3.71% |
| 54 | 45 | base-p11840 | head-p11840 | 23347 | 23342 | +0.61% | -1.48% to +2.51% | +1.61% | +0.59% | -4.67% | -2.67% |
| 55 | 47 | base-p33248 | head-p33248 | 23568 | 23137 | -1.48% | -1.91% to -0.40% | -3.52% | -0.59% | -4.65% | -7.04% |
| 58 | 35 | base-p11488 | head-p11488 | 23782 | 23583 | -1.75% | -2.52% to +0.48% | -4.75% | -0.70% | -4.65% | -1.31% |
| 59 | 41 | base-p1856 | head-p1856 | 23624 | 24003 | +1.43% | +0.09% to +2.23% | +1.25% | +1.89% | -4.63% | -1.87% |
| 62 | 29 | base-p16960 | head-p16960 | 23710 | 22955 | -3.59% | -5.99% to -0.94% | -5.16% | -2.51% | -4.63% | -7.60% |
| 63 | 12 | base-p15536 | head-p15536 | 23526 | 23787 | +1.04% | -0.69% to +3.78% | +0.29% | +1.34% | -4.59% | -4.87% |
| 66 | 37 | base-p32832 | head-p32832 | 23791 | 23208 | -2.68% | -3.52% to -1.45% | -6.21% | -1.75% | -4.63% | -6.06% |
| 67 | 34 | base-p37648 | head-p37648 | 23529 | 23395 | -0.14% | -2.42% to +0.73% | -5.00% | +0.76% | -4.62% | -6.54% |
| 70 | 2 | base-p15120 | head-p15120 | 23396 | 23313 | -0.20% | -1.79% to +0.82% | -2.15% | +0.31% | -4.63% | -4.38% |
| 71 | 52 | base-p12976 | head-p12976 | 23527 | 23276 | -1.12% | -1.41% to -1.03% | -2.85% | -0.53% | -4.63% | -3.88% |
| 74 | 22 | base-p15888 | head-p15888 | 23624 | 23315 | -1.64% | -2.10% to -0.53% | -3.63% | -1.05% | -4.58% | -2.70% |
| 75 | 21 | base-p1088 | head-p1088 | 23831 | 23461 | -1.07% | -10.08% to +2.04% | -7.68% | +1.07% | -4.59% | -5.72% |
| 78 | 26 | base-p21776 | head-p21776 | 23593 | 23650 | +0.29% | -2.43% to +1.46% | -1.58% | +0.64% | -4.57% | -7.18% |
| 79 | 42 | base-p12560 | head-p12560 | 23915 | 23137 | -4.46% | -7.96% to -2.95% | -6.51% | -4.08% | -4.64% | -3.39% |
| 82 | 27 | base-p36576 | head-p36576 | 23730 | 23338 | -2.75% | -9.21% to -1.02% | -7.89% | -1.40% | -4.63% | -6.59% |
| 83 | 1 | base-p320 | head-p320 | 23549 | 23214 | -1.56% | -2.88% to +1.58% | -2.58% | -1.54% | -4.63% | -4.38% |
| 86 | 46 | base-p22544 | head-p22544 | 23467 | 23260 | -1.05% | -12.90% to +0.40% | -1.70% | -0.84% | -4.64% | +3.93% |
| 87 | 7 | base-p35808 | head-p35808 | 23530 | 23148 | -1.51% | -3.31% to +2.97% | -3.96% | -0.72% | -4.63% | -8.02% |
| 90 | 24 | base-p37296 | head-p37296 | 23959 | 23490 | -2.11% | -2.61% to +3.83% | -4.34% | -1.14% | -4.66% | -2.24% |
| 91 | 44 | base-p38064 | head-p38064 | 23803 | 23438 | -0.86% | -4.93% to -0.52% | -2.69% | -0.63% | -4.64% | -5.70% |
| 94 | 4 | base-p40624 | head-p40624 | 23406 | 23273 | -0.57% | -1.16% to +0.74% | -2.48% | -0.30% | -4.64% | -8.36% |
| 95 | 10 | base-p30992 | head-p30992 | 23423 | 23108 | -1.82% | -2.35% to +2.46% | -3.27% | -0.40% | -4.60% | -8.26% |
| 98 | 16 | base-p21424 | head-p21424 | 23480 | 23080 | -1.75% | -4.09% to -0.25% | -3.78% | -1.38% | -4.65% | -4.49% |
| 99 | 18 | base-p5904 | head-p5904 | 23772 | 23380 | -1.96% | -3.68% to -0.49% | -7.00% | -0.36% | -4.66% | -5.57% |
| 102 | 49 | base-p17728 | head-p17728 | 23353 | 23454 | +0.72% | -0.82% to +1.85% | +0.68% | +1.11% | -4.52% | -3.43% |
| 103 | 51 | base-p2272 | head-p2272 | 23515 | 22991 | -2.33% | -3.58% to +5.20% | -6.29% | -0.75% | -4.63% | -10.09% |
| 106 | 33 | base-p26944 | head-p26944 | 24047 | 23818 | +0.40% | -2.84% to +0.95% | -4.60% | +0.72% | -4.53% | -2.17% |

## Code aligned beyond 16 bytes

`base`: 4121 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3817), 0 aligned beyond 16 bytes.

`head`: 4127 input sections in `.text` (by alignment: 1: 167, 4: 96, 8: 41, 16: 3823), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

