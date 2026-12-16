# links-control-spin275: `multiworker` across placements, the gated run

Run sealed-v1-5db6aacd-fa7c-4120-8cc7-fe4671819ef5, plan sha256 4b00f94d65a3b109e95d62e12d6d0045416a0aebf7e91e38c04f630248931412, inputs sha256 b657d3bf6762844a5a58b0bd06ce8b8c4aa2117bd6d3fe33bed8fbb612fe1a63 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5d34fe2454a75fec70c128c0aae851b39c25b1e9, head c777ad8b14386b6f42119f98d6e872bdfd592d2b; CPU Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz, kernel 6.12.121+deb13-amd64. K = 51 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121605. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 32nd smallest of the 51 placement medians and the lower bound the 20th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 2f8d7468c49f195f950814beccc219f2c15f594fc6b444a78996299573771551, and link-orders.txt).

The workload as the plan declares it: GET /api/json, one request at a time on each of 64 kept connections, to one app shared by two per-core workers: the multiworker workload of #3360's plan. A positive control of the placement kit, not a pull request's reading: head is base with 275 dependent multiply-rotate steps on every planned read, sized from the spin165 run's counts (about 3.3 cycles a step on 29,679 cycles a request) to cost about +3% of this GET's cycles (crates/corten/src/h1/head.rs, Written::planned). Ordinary class, link order shuffled. Reads the +2% margin only.

Two per-core workers share CPUs 2, 3. Each must serve at least 10% of completed requests per turn. Counters cover the whole server process, not the average worker.

K = 51 is fixed by the declared PR class ordinary-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-multiworker, as recorded | 51 of 51 | -0.10% | -0.03% | -0.20% | |
| aa-multiworker, labels swapped | | +0.10% | +0.20% | +0.03% | A/A: **resolved** |
| change-multiworker | 51 of 51 | +4.69% | +4.92% | +4.42% | **misses +2%** |

The A/A's lowest and highest placement median as recorded: -1.77% to +1.52% (standard deviation 0.57%); the change's: +2.60% to +5.85%.

- The margin, `multiworker`: **miss** (misses +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -9.7e-2, p 0.561; Spearman's correlation with run order rho -1.6e-2, p 0.910; zero inside -0.20% to -0.03%, the 20th to the 32nd sorted median: no)
  - placement medians: standard deviation 0.57%; Shapiro-Wilk p 0.354, Anderson-Darling p 0.167; models kept: normal and smoothed
- +2% of total cycles is +6.69% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 32 of 51 (resolution: 32; margin: 32) if the remaining placements are valid. All 51 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 32nd value `< 0.02` | 32 | yes | yes |
| A/A labels swapped: resolution | 32nd value `< 0.02` | 32 | yes | yes |
| Change: margin | 32nd value `< 0.02` | 20 | no | no |

## aa-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.10% | -0.03% | -0.20% | -1.77% to +1.52% | +0.10% | +0.20% | +0.03% |
| cycles, user | +0.19% | +0.50% | -0.38% | -3.97% to +4.16% | -0.19% | +0.38% | -0.48% |
| cycles, kernel | -0.15% | -0.00% | -0.41% | -1.19% to +0.98% | +0.15% | +0.41% | +0.00% |
| instructions, user | -0.02% | +0.08% | -0.05% | -0.95% to +0.89% | +0.02% | +0.05% | -0.08% |
| L1 instruction-cache misses, user | +0.37% | +1.53% | -1.09% | -5.26% to +4.98% | -0.36% | +1.15% | -1.50% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 9 | base-p20288 | base-p7008 | 21399 | 21513 | +0.46% | +0.17% to +1.01% | +1.35% | +0.08% | -0.10% | +1.93% |
| 4 | 28 | base-p6320 | base-p16928 | 21476 | 21437 | -0.18% | -1.73% to +1.53% | -0.44% | -0.33% | -0.19% | -0.19% |
| 5 | 20 | base-p31408 | base-p32768 | 21575 | 21414 | -0.43% | -2.00% to -0.23% | -1.16% | -0.82% | +0.51% | -3.24% |
| 8 | 43 | base-p27360 | base-p37920 | 21426 | 21633 | +0.98% | +0.14% to +2.14% | +3.10% | +0.54% | -0.89% | +1.88% |
| 9 | 42 | base-p12560 | base-p9504 | 21523 | 21456 | +0.03% | -1.05% to +0.10% | +0.34% | -0.04% | -0.45% | +1.08% |
| 12 | 18 | base-p5904 | base-p17280 | 21573 | 21559 | -0.20% | -0.84% to +0.11% | -1.30% | -0.01% | +0.18% | -2.30% |
| 13 | 37 | base-p32832 | base-p29200 | 21520 | 21455 | -0.41% | -0.65% to -0.05% | -0.65% | -0.16% | -0.02% | -1.14% |
| 16 | 19 | base-p16608 | base-p6592 | 21630 | 21480 | -0.57% | -2.30% to +0.52% | -1.39% | -0.22% | +0.23% | -1.63% |
| 17 | 36 | base-p22192 | base-p832 | 21466 | 21265 | -0.94% | -1.67% to +0.69% | -2.10% | -0.37% | +0.89% | +1.60% |
| 20 | 47 | base-p33248 | base-p31856 | 21464 | 21523 | +0.40% | +0.03% to +0.52% | +0.66% | +0.11% | +0.16% | +2.97% |
| 21 | 34 | base-p37648 | base-p27008 | 21489 | 21541 | +0.44% | -0.89% to +1.41% | +1.19% | -0.09% | -0.38% | +2.01% |
| 24 | 23 | base-p26592 | base-p37584 | 21344 | 21305 | -0.26% | -0.79% to +0.49% | +0.39% | -0.43% | -0.14% | -4.83% |
| 25 | 45 | base-p11840 | base-p12848 | 21577 | 21612 | -0.08% | -0.43% to +0.63% | -1.72% | +0.84% | +0.00% | +3.22% |
| 28 | 15 | base-p10720 | base-p12528 | 21667 | 21551 | -0.50% | -0.93% to -0.05% | -2.03% | +0.18% | +0.83% | -3.81% |
| 29 | 13 | base-p26176 | base-p38000 | 21424 | 21464 | +0.22% | -0.77% to +1.42% | +3.10% | -1.03% | -0.86% | +4.98% |
| 32 | 29 | base-p16960 | base-p6256 | 21491 | 21550 | +0.24% | +0.04% to +4.09% | +1.42% | +0.14% | -0.05% | -1.09% |
| 33 | 5 | base-p10304 | base-p12880 | 21582 | 21443 | -0.64% | -0.93% to +0.37% | -1.11% | -0.15% | +0.30% | +0.96% |
| 36 | 31 | base-p1504 | base-p20528 | 21518 | 21479 | -0.28% | -1.11% to +0.60% | -0.33% | -0.33% | +0.13% | +1.53% |
| 37 | 16 | base-p21424 | base-p1840 | 21548 | 21429 | -0.31% | -0.74% to +1.11% | -1.15% | +0.26% | +0.10% | -3.24% |
| 40 | 44 | base-p38064 | base-p25440 | 21381 | 21445 | -0.04% | -0.44% to +0.85% | +0.20% | -0.07% | -0.24% | +0.37% |
| 41 | 6 | base-p21008 | base-p2192 | 21398 | 21432 | -0.03% | -0.27% to +0.28% | +1.35% | -0.61% | -0.05% | +4.04% |
| 44 | 10 | base-p30992 | base-p33184 | 21637 | 21633 | -0.03% | -0.73% to +0.91% | +1.27% | -0.84% | -0.31% | +2.50% |
| 45 | 40 | base-p32176 | base-p35664 | 21475 | 21459 | -0.01% | -1.11% to +0.62% | +0.37% | -0.59% | +0.52% | -1.85% |
| 48 | 3 | base-p25824 | base-p38336 | 21462 | 21552 | +0.16% | -0.31% to +1.35% | -1.40% | +0.68% | -0.02% | -3.49% |
| 49 | 14 | base-p36880 | base-p27312 | 21624 | 21541 | -0.35% | -0.80% to +0.48% | +1.32% | -1.05% | +0.72% | +2.53% |
| 52 | 12 | base-p15536 | base-p11808 | 21524 | 21593 | -0.02% | -0.28% to +2.59% | +0.74% | +0.70% | -0.42% | +0.07% |
| 53 | 11 | base-p736 | base-p22496 | 21505 | 21519 | +0.06% | -0.57% to +1.11% | -1.39% | +0.84% | +0.57% | +3.50% |
| 56 | 17 | base-p36160 | base-p32064 | 21723 | 21571 | -0.60% | -1.09% to +0.82% | -0.97% | -0.41% | +0.29% | +1.47% |
| 57 | 22 | base-p15888 | base-p11408 | 21478 | 21584 | +0.49% | -0.50% to +1.00% | +0.27% | +0.39% | +0.04% | +3.27% |
| 60 | 26 | base-p21776 | base-p1440 | 21463 | 21465 | -0.03% | -1.08% to +1.31% | +1.14% | -0.00% | +0.04% | -2.82% |
| 61 | 49 | base-p17728 | base-p5696 | 21520 | 21389 | -0.61% | -1.59% to +1.53% | +0.50% | -0.65% | -0.22% | +0.47% |
| 64 | 33 | base-p26944 | base-p39424 | 21446 | 21489 | -0.15% | -0.38% to +1.88% | -1.05% | +0.20% | -0.02% | -1.73% |
| 65 | 50 | base-p32528 | base-p34240 | 21414 | 21515 | +0.50% | -0.24% to +0.87% | -0.00% | +0.59% | +0.41% | +0.03% |
| 68 | 4 | base-p40624 | base-p27648 | 21474 | 21339 | -0.27% | -1.52% to +0.51% | -2.39% | +0.63% | -0.03% | -2.41% |
| 69 | 51 | base-p2272 | base-p21632 | 21481 | 21388 | -0.40% | -1.40% to +0.71% | -0.01% | -0.57% | +0.31% | -2.34% |
| 72 | 39 | base-p17376 | base-p7248 | 21929 | 21505 | -1.77% | -2.51% to -0.27% | -3.97% | -0.72% | +0.31% | -2.43% |
| 73 | 1 | base-p320 | base-p22848 | 21578 | 21620 | -0.15% | -0.38% to +0.90% | +0.95% | -0.52% | -0.04% | -3.00% |
| 76 | 24 | base-p37296 | base-p26896 | 21558 | 21701 | +0.71% | -1.03% to +1.25% | +2.53% | -0.04% | -0.42% | +4.36% |
| 77 | 35 | base-p11488 | base-p14400 | 22078 | 21823 | -1.25% | -1.65% to -0.52% | -1.49% | -0.95% | +0.16% | -5.26% |
| 80 | 8 | base-p5552 | base-p17680 | 21556 | 21486 | -0.10% | -1.13% to +0.40% | -0.35% | -0.00% | -0.01% | +0.09% |
| 81 | 7 | base-p35808 | base-p32464 | 21601 | 21394 | -0.96% | -1.23% to -0.34% | -0.38% | -1.19% | -0.20% | +4.47% |
| 84 | 27 | base-p36576 | base-p31712 | 21604 | 21617 | +0.11% | -0.21% to +1.00% | +0.72% | -0.51% | -0.02% | +2.03% |
| 85 | 48 | base-p7088 | base-p19312 | 21458 | 21695 | +0.91% | +0.38% to +1.57% | +1.97% | +0.98% | -0.21% | +1.56% |
| 88 | 2 | base-p15120 | base-p12160 | 21651 | 21555 | -0.64% | -1.22% to +2.01% | +0.19% | -0.44% | +0.03% | -3.49% |
| 89 | 32 | base-p16304 | base-p12080 | 21505 | 21575 | +0.41% | -1.26% to +0.65% | -0.24% | +0.50% | +0.08% | +1.86% |
| 92 | 38 | base-p6672 | base-p16656 | 21461 | 21548 | +0.22% | -0.27% to +0.62% | +4.16% | -1.09% | -0.90% | -0.14% |
| 93 | 30 | base-p31760 | base-p36528 | 21544 | 21502 | -0.19% | -1.31% to +1.13% | +1.13% | -0.74% | -0.12% | +3.90% |
| 96 | 21 | base-p1088 | base-p22096 | 21565 | 21989 | +1.52% | +0.00% to +5.92% | +4.05% | +0.35% | -0.41% | -1.39% |
| 97 | 25 | base-p11072 | base-p16224 | 21628 | 21572 | -0.05% | -2.01% to +0.29% | -1.10% | +0.37% | +0.16% | -2.46% |
| 100 | 41 | base-p1856 | base-p23072 | 21622 | 21430 | -1.03% | -1.23% to +0.01% | -2.53% | -0.48% | +0.46% | +1.48% |
| 101 | 46 | base-p22544 | base-p3376 | 21495 | 21508 | -0.18% | -0.87% to +1.85% | +1.54% | -0.79% | -0.95% | +4.23% |

## change-multiworker: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +4.69% | +4.92% | +4.42% | +2.60% to +5.85% | -4.48% | -4.23% | -4.68% |
| cycles, user | +15.26% | +16.16% | +14.81% | +12.47% to +18.68% | -13.24% | -12.90% | -13.91% |
| cycles, kernel | +0.14% | +0.33% | -0.08% | -2.36% to +1.14% | -0.13% | +0.09% | -0.33% |
| instructions, user | +7.50% | +7.59% | +7.43% | +6.61% to +8.00% | -6.98% | -6.91% | -7.05% |
| L1 instruction-cache misses, user | -0.58% | -0.29% | -1.35% | -5.13% to +3.84% | +0.59% | +1.37% | +0.30% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 9 | base-p20288 | head-p20288 | 21481 | 22508 | +5.06% | +3.26% to +5.60% | +17.34% | -0.34% | +7.59% | +1.37% |
| 3 | 28 | base-p6320 | head-p6320 | 21382 | 22357 | +5.13% | +3.80% to +6.29% | +17.16% | +0.12% | +6.83% | +1.21% |
| 6 | 20 | base-p31408 | head-p31408 | 21364 | 22329 | +4.52% | +3.89% to +5.18% | +15.24% | -0.43% | +7.24% | -1.98% |
| 7 | 43 | base-p27360 | head-p27360 | 21438 | 22350 | +4.52% | +4.04% to +5.79% | +16.37% | -0.19% | +6.84% | -2.91% |
| 10 | 42 | base-p12560 | head-p12560 | 21500 | 22402 | +4.39% | +3.90% to +5.31% | +14.85% | -0.00% | +7.19% | -1.51% |
| 11 | 18 | base-p5904 | head-p5904 | 21571 | 22384 | +3.80% | +1.40% to +4.30% | +13.36% | -0.33% | +7.23% | -4.98% |
| 14 | 37 | base-p32832 | head-p32832 | 21458 | 22502 | +4.69% | +3.78% to +7.87% | +13.76% | +0.75% | +7.59% | +0.29% |
| 15 | 19 | base-p16608 | head-p16608 | 21562 | 22878 | +5.85% | +5.32% to +6.59% | +16.58% | +1.03% | +7.67% | -1.12% |
| 18 | 36 | base-p22192 | head-p22192 | 21600 | 22615 | +4.70% | +2.63% to +5.27% | +15.78% | -0.22% | +7.43% | -1.53% |
| 19 | 47 | base-p33248 | head-p33248 | 21524 | 22653 | +5.56% | +4.24% to +6.04% | +16.18% | +0.92% | +7.67% | +3.84% |
| 22 | 34 | base-p37648 | head-p37648 | 21429 | 22623 | +5.64% | +3.75% to +6.80% | +17.93% | +0.31% | +7.33% | -4.00% |
| 23 | 23 | base-p26592 | head-p26592 | 21363 | 22496 | +5.52% | +5.01% to +5.99% | +15.65% | +1.13% | +7.45% | -3.72% |
| 26 | 45 | base-p11840 | head-p11840 | 21586 | 22649 | +4.74% | +4.30% to +6.81% | +16.85% | -0.01% | +7.65% | +3.17% |
| 27 | 15 | base-p10720 | head-p10720 | 21669 | 22644 | +4.35% | +2.30% to +7.52% | +14.07% | +0.23% | +7.96% | -1.98% |
| 30 | 13 | base-p26176 | head-p26176 | 21406 | 22518 | +5.05% | +3.39% to +6.21% | +16.52% | +0.21% | +7.13% | -5.13% |
| 31 | 29 | base-p16960 | head-p16960 | 21494 | 22604 | +4.92% | +3.02% to +6.70% | +14.90% | +0.75% | +7.73% | +2.63% |
| 34 | 5 | base-p10304 | head-p10304 | 21557 | 22580 | +4.74% | +3.61% to +5.80% | +12.97% | +0.39% | +7.81% | +0.64% |
| 35 | 31 | base-p1504 | head-p1504 | 21506 | 22801 | +5.74% | +3.52% to +6.09% | +15.95% | +1.08% | +7.50% | -1.06% |
| 38 | 16 | base-p21424 | head-p21424 | 21594 | 22805 | +5.51% | +4.74% to +6.58% | +16.20% | +0.71% | +7.82% | -1.35% |
| 39 | 44 | base-p38064 | head-p38064 | 21409 | 22617 | +5.42% | +5.21% to +7.15% | +17.88% | +0.57% | +7.68% | -4.23% |
| 42 | 6 | base-p21008 | head-p21008 | 21482 | 22744 | +5.68% | +4.68% to +6.10% | +17.13% | +1.01% | +6.86% | -0.93% |
| 43 | 10 | base-p30992 | head-p30992 | 21675 | 22507 | +3.73% | +3.07% to +6.15% | +13.56% | -0.02% | +8.00% | +0.89% |
| 46 | 40 | base-p32176 | head-p32176 | 21575 | 22356 | +3.59% | +3.08% to +6.01% | +13.69% | -0.57% | +7.44% | -2.29% |
| 47 | 3 | base-p25824 | head-p25824 | 21494 | 22636 | +5.36% | +2.94% to +5.80% | +16.38% | +0.65% | +7.83% | +2.27% |
| 50 | 14 | base-p36880 | head-p36880 | 21581 | 22432 | +3.95% | +2.75% to +6.53% | +14.44% | +0.05% | +7.57% | -0.25% |
| 51 | 12 | base-p15536 | head-p15536 | 21575 | 22143 | +2.60% | +1.43% to +3.96% | +15.84% | -2.36% | +6.75% | +2.76% |
| 54 | 11 | base-p736 | head-p736 | 21555 | 22536 | +4.22% | +2.48% to +7.60% | +14.07% | -0.08% | +7.74% | -1.13% |
| 55 | 17 | base-p36160 | head-p36160 | 21665 | 22489 | +4.02% | +3.28% to +4.85% | +14.29% | -0.32% | +7.51% | +0.37% |
| 58 | 22 | base-p15888 | head-p15888 | 21602 | 22640 | +4.83% | +3.37% to +5.31% | +15.26% | +0.27% | +7.53% | +2.74% |
| 59 | 26 | base-p21776 | head-p21776 | 21642 | 22733 | +5.26% | +4.77% to +6.01% | +17.99% | +0.20% | +7.84% | +1.91% |
| 62 | 49 | base-p17728 | head-p17728 | 21497 | 22390 | +4.15% | +3.25% to +4.97% | +15.05% | -0.61% | +7.72% | -0.32% |
| 63 | 33 | base-p26944 | head-p26944 | 21582 | 22310 | +3.03% | +2.84% to +3.63% | +13.43% | -1.55% | +7.15% | -0.07% |
| 66 | 50 | base-p32528 | head-p32528 | 21481 | 22537 | +4.42% | +4.06% to +5.58% | +16.16% | -0.30% | +7.28% | -4.59% |
| 67 | 4 | base-p40624 | head-p40624 | 21522 | 22467 | +4.11% | +3.59% to +5.56% | +15.38% | -1.06% | +7.00% | -0.31% |
| 70 | 51 | base-p2272 | head-p2272 | 21477 | 22346 | +4.05% | +3.47% to +4.93% | +12.47% | +0.59% | +7.50% | -1.68% |
| 71 | 39 | base-p17376 | head-p17376 | 21621 | 22445 | +4.07% | +3.24% to +5.31% | +13.78% | -0.46% | +7.35% | -0.54% |
| 74 | 1 | base-p320 | head-p320 | 21484 | 22613 | +5.64% | +3.22% to +6.70% | +16.25% | +1.14% | +7.45% | -2.45% |
| 75 | 24 | base-p37296 | head-p37296 | 21512 | 22592 | +5.18% | +2.12% to +5.72% | +18.68% | -0.81% | +7.31% | -1.62% |
| 78 | 35 | base-p11488 | head-p11488 | 21943 | 22934 | +4.46% | +1.04% to +6.08% | +13.55% | +0.41% | +7.82% | -0.49% |
| 79 | 8 | base-p5552 | head-p5552 | 21530 | 22471 | +4.55% | +2.47% to +5.55% | +13.81% | +0.56% | +7.82% | -2.52% |
| 82 | 7 | base-p35808 | head-p35808 | 21441 | 22571 | +5.19% | +4.21% to +5.86% | +16.73% | +0.33% | +6.89% | -1.31% |
| 83 | 27 | base-p36576 | head-p36576 | 21602 | 22335 | +3.54% | +3.19% to +4.14% | +13.51% | -0.84% | +7.08% | -0.29% |
| 86 | 48 | base-p7088 | head-p7088 | 21471 | 22468 | +4.60% | +2.88% to +6.25% | +13.82% | +0.14% | +7.46% | +1.34% |
| 87 | 2 | base-p15120 | head-p15120 | 21627 | 22465 | +4.18% | +3.76% to +4.89% | +15.06% | -0.32% | +7.22% | -3.08% |
| 90 | 32 | base-p16304 | head-p16304 | 21515 | 22796 | +5.52% | +4.83% to +6.24% | +16.28% | +0.90% | +7.55% | -2.69% |
| 91 | 38 | base-p6672 | head-p6672 | 21526 | 22357 | +3.77% | +3.45% to +5.30% | +16.28% | -0.98% | +6.95% | -1.48% |
| 94 | 30 | base-p31760 | head-p31760 | 21677 | 22464 | +3.47% | +2.88% to +4.60% | +14.80% | -1.22% | +6.61% | -0.58% |
| 95 | 21 | base-p1088 | head-p1088 | 21478 | 22534 | +4.92% | +4.54% to +5.36% | +13.80% | +0.91% | +7.59% | -0.45% |
| 98 | 25 | base-p11072 | head-p11072 | 21517 | 22766 | +5.34% | +4.32% to +6.05% | +17.39% | +0.87% | +7.87% | +0.71% |
| 99 | 41 | base-p1856 | head-p1856 | 21528 | 22651 | +5.02% | +3.77% to +8.84% | +14.81% | +0.97% | +7.84% | +1.62% |
| 102 | 46 | base-p22544 | head-p22544 | 21516 | 22263 | +3.43% | +2.41% to +4.90% | +12.69% | -0.73% | +7.48% | -0.21% |

## Code aligned beyond 16 bytes

`base`: 3951 input sections in `.text` (by alignment: 1: 166, 4: 79, 8: 35, 16: 3671), 0 aligned beyond 16 bytes.

`head`: 3951 input sections in `.text` (by alignment: 1: 166, 4: 79, 8: 35, 16: 3671), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

