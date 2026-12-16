# links-demo-3360: `pipelined` across placements, the gated run

Run sealed-v1-171ea28c-4b8c-4d0b-a83a-ee7776605f85, plan sha256 fb7a3785f8c6634067c47bb7820fb331b11141c9b3edd53ad026df34280f0955, inputs sha256 f540839d8e46a4a3d3779350034901cab191e759b3b586289f13d84898ce6b41 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5d34fe2454a75fec70c128c0aae851b39c25b1e9, head cd869d77e328f179440ea92fd0ade6e454a9eba0; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 60 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121603. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 37th smallest of the 60 placement medians and the lower bound the 24th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 806d4b77f0123a55d7234ee3f00b48e45da37be5978155baeb3313914d1420e9, and link-orders.txt).

The workload as the plan declares it: GET /api/json in batches of 16 written together on each of 64 kept connections, to one per-core worker on one server CPU: #3360's pipelined workload and pair. A demonstration of the placement kit, not #3360's official reading. The pipeline class with a shuffled link order. Reads the +2% margin only.

Answer checks use the generated GET request: 16 replies in order per connection write (request.lua SHA-256 8fe23cff7b0006e3175bb31974f3f9b7a710ce1e38d5505da33fcc9030e56e0c).

K = 60 is fixed by the declared PR class pipeline-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-pipelined, as recorded | 60 of 60 | +0.34% | +0.70% | -0.27% | |
| aa-pipelined, labels swapped | | -0.31% | +0.27% | -0.67% | A/A: **resolved** |
| change-pipelined | 60 of 60 | -0.68% | -0.19% | -1.46% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -10.94% to +5.74% (standard deviation 2.48%); the change's: -6.04% to +4.67%.

- The margin, `pipelined`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: no (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.225, p 0.043; Spearman's correlation with run order rho 0.111, p 0.394; zero inside -0.27% to +0.70%, the 24th to the 37th sorted median: yes)
  - placement medians: standard deviation 2.48%; Shapiro-Wilk p 3.4e-4, Anderson-Darling p 0.040; models kept: smoothed
- +2% of total cycles is +2.99% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 45 of 60 (resolution: 45; margin: 45) if the remaining placements are valid. All 60 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 37th value `< 0.02` | 45 | yes | yes |
| A/A labels swapped: resolution | 37th value `< 0.02` | 42 | yes | no |
| Change: margin | 37th value `< 0.02` | 43 | yes | no |

## aa-pipelined: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.34% | +0.70% | -0.27% | -10.94% to +5.74% | -0.31% | +0.27% | -0.67% |
| cycles, user | +0.42% | +0.95% | +0.19% | -13.85% to +7.74% | -0.42% | -0.13% | -0.94% |
| cycles, kernel | +0.08% | +0.48% | -0.04% | -3.79% to +2.53% | -0.08% | +0.04% | -0.47% |
| instructions, user | +0.00% | +0.00% | +0.00% | -0.01% to +0.01% | -0.00% | -0.00% | -0.00% |
| L1 instruction-cache misses, user | -1.70% | +0.25% | -2.75% | -19.95% to +26.59% | +1.73% | +2.83% | -0.24% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 53 | base-p27712 | base-p40592 | 5369 | 5570 | +2.95% | +0.15% to +7.44% | +4.65% | +0.05% | +0.00% | -8.57% |
| 4 | 34 | base-p37648 | base-p27008 | 5478 | 5453 | +2.20% | -3.04% to +2.33% | +2.34% | +0.48% | -0.00% | -1.71% |
| 5 | 37 | base-p32832 | base-p29200 | 5559 | 5370 | -2.82% | -3.86% to -0.17% | -3.70% | -0.64% | -0.00% | -7.86% |
| 8 | 31 | base-p1504 | base-p20528 | 5409 | 5343 | +1.07% | -3.72% to +3.31% | +1.79% | -0.84% | -0.00% | +22.34% |
| 9 | 44 | base-p38064 | base-p25440 | 5399 | 5354 | -1.58% | -2.49% to -0.83% | -1.89% | -0.73% | +0.00% | -1.34% |
| 12 | 48 | base-p7088 | base-p19312 | 5542 | 5408 | -2.42% | -8.31% to +2.88% | -3.54% | -0.06% | +0.00% | -12.03% |
| 13 | 36 | base-p22192 | base-p832 | 5256 | 5352 | +0.27% | -4.42% to +4.62% | +0.19% | +1.27% | +0.00% | -2.88% |
| 16 | 46 | base-p22544 | base-p3376 | 5728 | 5659 | -1.57% | -5.78% to +0.55% | -1.80% | -0.04% | +0.00% | +0.33% |
| 17 | 30 | base-p31760 | base-p36528 | 5539 | 5540 | -0.31% | -1.69% to +1.75% | +0.24% | -1.48% | +0.00% | +26.59% |
| 20 | 3 | base-p25824 | base-p38336 | 5245 | 5425 | +5.01% | +1.98% to +6.42% | +6.26% | +2.53% | -0.00% | -4.13% |
| 21 | 11 | base-p736 | base-p22496 | 5336 | 5319 | -0.46% | -3.22% to +2.04% | +0.21% | -1.45% | +0.01% | -10.72% |
| 24 | 41 | base-p1856 | base-p23072 | 5289 | 5266 | -0.44% | -4.71% to +4.17% | +0.34% | -0.16% | -0.00% | -1.06% |
| 25 | 4 | base-p40624 | base-p27648 | 5321 | 5408 | +0.40% | +0.11% to +4.77% | +0.44% | +0.80% | +0.00% | +3.85% |
| 28 | 20 | base-p31408 | base-p32768 | 5524 | 5485 | -1.25% | -4.88% to +6.78% | -2.26% | +0.13% | -0.00% | +14.35% |
| 29 | 56 | base-p22960 | base-p1936 | 5448 | 5475 | -0.37% | -0.95% to +1.22% | -0.71% | +0.31% | +0.00% | +6.54% |
| 32 | 39 | base-p17376 | base-p7248 | 5353 | 5356 | -1.72% | -4.52% to +4.29% | -1.71% | -1.18% | -0.00% | -12.01% |
| 33 | 42 | base-p12560 | base-p9504 | 5539 | 5356 | -3.43% | -4.85% to -1.98% | -4.26% | -1.61% | +0.00% | -11.99% |
| 36 | 23 | base-p26592 | base-p37584 | 5272 | 5295 | +0.11% | -2.01% to +1.87% | +0.93% | -1.55% | +0.01% | -2.00% |
| 37 | 47 | base-p33248 | base-p31856 | 5434 | 5674 | +4.44% | +3.73% to +6.05% | +5.86% | +1.57% | +0.00% | -4.64% |
| 40 | 40 | base-p32176 | base-p35664 | 5424 | 5493 | +1.01% | -2.39% to +6.94% | +1.01% | +1.02% | +0.00% | +12.23% |
| 41 | 13 | base-p26176 | base-p38000 | 5531 | 5465 | +0.44% | -4.64% to +4.43% | +0.34% | -0.08% | +0.00% | -2.72% |
| 44 | 49 | base-p17728 | base-p5696 | 5551 | 5490 | +0.21% | -4.36% to +1.87% | +0.29% | +0.03% | +0.00% | -10.67% |
| 45 | 7 | base-p35808 | base-p32464 | 5435 | 5506 | +1.27% | -0.56% to +2.38% | +1.21% | +1.54% | +0.00% | -3.68% |
| 48 | 15 | base-p10720 | base-p12528 | 5500 | 5321 | -3.17% | -5.49% to -2.90% | -4.48% | -1.81% | +0.00% | -12.65% |
| 49 | 59 | base-p18144 | base-p4192 | 5452 | 5334 | -3.51% | -3.90% to -0.49% | -4.61% | -0.17% | -0.00% | -2.19% |
| 52 | 8 | base-p5552 | base-p17680 | 5466 | 5413 | -1.52% | -1.90% to +1.18% | -1.68% | -0.47% | -0.00% | +10.90% |
| 53 | 55 | base-p12256 | base-p14480 | 5385 | 5474 | +0.70% | -2.17% to +2.37% | +1.29% | +1.31% | -0.00% | -2.86% |
| 56 | 54 | base-p38416 | base-p27984 | 5730 | 5724 | +0.43% | -0.65% to +0.60% | +0.48% | +0.33% | +0.00% | -6.62% |
| 57 | 17 | base-p36160 | base-p32064 | 5369 | 5444 | +1.26% | -0.32% to +2.30% | +1.61% | +0.56% | -0.00% | +9.91% |
| 60 | 9 | base-p20288 | base-p7008 | 5492 | 5529 | +1.31% | -0.91% to +3.37% | +1.99% | -0.04% | +0.00% | -3.59% |
| 61 | 19 | base-p16608 | base-p6592 | 5353 | 5476 | +1.96% | -1.04% to +4.01% | +2.55% | +1.19% | +0.00% | +2.93% |
| 64 | 43 | base-p27360 | base-p37920 | 5292 | 5590 | +5.74% | -5.04% to +8.29% | +7.74% | +1.84% | +0.00% | +11.42% |
| 65 | 5 | base-p10304 | base-p12880 | 5426 | 5585 | +2.22% | -0.15% to +5.97% | +2.81% | +1.88% | +0.00% | -2.75% |
| 68 | 35 | base-p11488 | base-p14400 | 5353 | 5508 | +2.70% | +2.15% to +4.00% | +4.62% | +0.66% | -0.01% | +18.30% |
| 69 | 22 | base-p15888 | base-p11408 | 5330 | 5406 | +1.02% | -0.26% to +5.42% | +0.45% | +1.57% | -0.00% | +4.98% |
| 72 | 27 | base-p36576 | base-p31712 | 5397 | 5362 | -0.23% | -1.84% to +1.28% | -0.54% | -0.04% | +0.00% | +1.19% |
| 73 | 33 | base-p26944 | base-p39424 | 5509 | 5538 | +0.13% | -2.33% to +2.41% | -0.11% | +0.63% | +0.00% | -1.36% |
| 76 | 16 | base-p21424 | base-p1840 | 5397 | 5359 | -0.27% | -2.72% to +1.32% | -0.52% | +0.25% | +0.00% | -3.97% |
| 77 | 52 | base-p12976 | base-p16256 | 5231 | 5345 | +1.62% | -0.96% to +2.57% | +1.89% | +0.92% | +0.00% | +4.67% |
| 80 | 26 | base-p21776 | base-p1440 | 5444 | 5426 | +1.03% | -3.29% to +4.59% | +1.24% | +0.64% | +0.00% | +5.11% |
| 81 | 2 | base-p15120 | base-p12160 | 5347 | 5435 | +0.47% | -1.44% to +3.11% | +0.95% | -0.51% | +0.00% | -5.00% |
| 84 | 58 | base-p7440 | base-p16736 | 5589 | 5501 | -0.96% | -2.55% to -0.57% | -1.54% | -0.06% | +0.00% | -1.54% |
| 85 | 60 | base-p28848 | base-p36768 | 5548 | 5592 | +2.81% | -2.73% to +3.10% | +3.74% | -0.01% | -0.00% | +1.69% |
| 88 | 57 | base-p33600 | base-p30304 | 5435 | 5311 | -1.87% | -2.51% to -0.11% | -2.23% | -1.15% | -0.00% | -1.69% |
| 89 | 51 | base-p2272 | base-p21632 | 6105 | 5391 | -10.94% | -35.69% to +4.08% | -13.85% | -3.79% | -0.01% | -15.37% |
| 92 | 45 | base-p11840 | base-p12848 | 5378 | 5300 | -2.77% | -3.67% to +0.37% | -3.24% | -1.13% | +0.01% | -8.25% |
| 93 | 25 | base-p11072 | base-p16224 | 5580 | 5664 | +1.50% | -4.03% to +7.42% | +2.26% | +0.68% | -0.00% | -7.45% |
| 96 | 6 | base-p21008 | base-p2192 | 5415 | 5307 | -0.68% | -3.93% to -0.01% | -0.97% | -0.01% | -0.00% | +6.47% |
| 97 | 38 | base-p6672 | base-p16656 | 5220 | 5363 | +1.46% | +0.50% to +5.50% | +1.70% | +0.11% | -0.00% | +6.91% |
| 100 | 12 | base-p15536 | base-p11808 | 5347 | 5430 | +2.41% | -1.81% to +4.95% | +3.16% | +0.51% | +0.00% | -6.49% |
| 101 | 14 | base-p36880 | base-p27312 | 5541 | 5568 | +0.61% | +0.36% to +1.59% | +0.59% | +0.71% | +0.00% | +5.20% |
| 104 | 10 | base-p30992 | base-p33184 | 5431 | 5409 | -0.50% | -0.93% to +1.32% | +0.40% | -1.12% | +0.00% | -2.60% |
| 105 | 1 | base-p320 | base-p22848 | 5360 | 5417 | +0.42% | -3.18% to +1.33% | +0.95% | -0.79% | +0.00% | +6.62% |
| 108 | 24 | base-p37296 | base-p26896 | 5393 | 5606 | +3.25% | +0.08% to +4.92% | +4.23% | +1.50% | +0.00% | -19.95% |
| 109 | 28 | base-p6320 | base-p16928 | 5496 | 5278 | -2.17% | -4.91% to +2.18% | -3.47% | +0.31% | +0.00% | -1.44% |
| 112 | 29 | base-p16960 | base-p6256 | 5380 | 5603 | +2.54% | +1.88% to +8.57% | +3.30% | +1.38% | +0.00% | -2.73% |
| 113 | 21 | base-p1088 | base-p22096 | 5524 | 5475 | -0.60% | -2.75% to +0.88% | -0.17% | -1.09% | -0.00% | +0.25% |
| 116 | 50 | base-p32528 | base-p34240 | 5249 | 5405 | +2.96% | -2.57% to +6.50% | +3.35% | +2.18% | -0.01% | +12.98% |
| 117 | 32 | base-p16304 | base-p12080 | 5452 | 5443 | -0.16% | -3.25% to +3.21% | -0.22% | +0.87% | +0.00% | -5.13% |
| 120 | 18 | base-p5904 | base-p17280 | 5511 | 5476 | -1.15% | -2.59% to +3.34% | -1.38% | -0.39% | -0.00% | +8.54% |

## change-pipelined: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.68% | -0.19% | -1.46% | -6.04% to +4.67% | +0.73% | +1.48% | +0.19% |
| cycles, user | -0.93% | -0.08% | -1.83% | -8.06% to +6.02% | +0.97% | +1.90% | +0.08% |
| cycles, kernel | -0.31% | +0.20% | -0.65% | -2.55% to +2.10% | +0.32% | +0.66% | -0.20% |
| instructions, user | -0.30% | -0.30% | -0.30% | -0.31% to -0.29% | +0.30% | +0.30% | +0.30% |
| L1 instruction-cache misses, user | +0.21% | +1.77% | -4.99% | -19.17% to +17.81% | -0.21% | +5.27% | -1.74% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 53 | base-p27712 | head-p27712 | 5420 | 5355 | -0.19% | -2.63% to +1.13% | +0.30% | -1.26% | -0.30% | -6.05% |
| 3 | 34 | base-p37648 | head-p37648 | 5507 | 5532 | -0.51% | -3.58% to +3.53% | -0.67% | -0.19% | -0.30% | -0.05% |
| 6 | 37 | base-p32832 | head-p32832 | 5593 | 5475 | -2.81% | -5.14% to +1.21% | -4.06% | -0.20% | -0.30% | +9.85% |
| 7 | 31 | base-p1504 | head-p1504 | 5430 | 5256 | -3.14% | -4.06% to +0.38% | -4.01% | -1.39% | -0.29% | +13.67% |
| 10 | 44 | base-p38064 | head-p38064 | 5614 | 5423 | -3.47% | -4.65% to -2.42% | -4.05% | -2.55% | -0.30% | -11.42% |
| 11 | 48 | base-p7088 | head-p7088 | 5338 | 5356 | -0.68% | -2.39% to +1.19% | -0.89% | -0.50% | -0.29% | +1.61% |
| 14 | 36 | base-p22192 | head-p22192 | 5107 | 5281 | +2.31% | +1.65% to +4.02% | +2.96% | +1.46% | -0.31% | +3.02% |
| 15 | 46 | base-p22544 | head-p22544 | 5528 | 5174 | -6.04% | -13.39% to -4.73% | -8.06% | -1.83% | -0.30% | +9.00% |
| 18 | 30 | base-p31760 | head-p31760 | 5475 | 5467 | -0.79% | -2.98% to +2.95% | -1.20% | -0.23% | -0.30% | +17.81% |
| 19 | 3 | base-p25824 | head-p25824 | 5391 | 5356 | -0.98% | -3.21% to +0.98% | -0.97% | -1.07% | -0.30% | -5.47% |
| 22 | 11 | base-p736 | head-p736 | 5386 | 5602 | +4.67% | +2.13% to +6.33% | +6.02% | +2.10% | -0.30% | +6.95% |
| 23 | 41 | base-p1856 | head-p1856 | 5444 | 5461 | +0.35% | -2.35% to +7.01% | +0.37% | +0.35% | -0.30% | +2.18% |
| 26 | 4 | base-p40624 | head-p40624 | 5409 | 5288 | -1.78% | -4.37% to +0.68% | -1.62% | -0.58% | -0.29% | -0.33% |
| 27 | 20 | base-p31408 | head-p31408 | 5476 | 5159 | -5.62% | -7.95% to -1.48% | -7.62% | -1.35% | -0.30% | -0.39% |
| 30 | 56 | base-p22960 | head-p22960 | 5434 | 5495 | +0.17% | -3.69% to +6.68% | +0.83% | +0.35% | -0.30% | +2.67% |
| 31 | 39 | base-p17376 | head-p17376 | 5576 | 5432 | -2.82% | -5.05% to +0.59% | -4.11% | +0.28% | -0.29% | +1.51% |
| 34 | 42 | base-p12560 | head-p12560 | 5408 | 5406 | +0.21% | -6.46% to +1.31% | +1.02% | -1.43% | -0.30% | -7.91% |
| 35 | 23 | base-p26592 | head-p26592 | 5483 | 5453 | -0.53% | -4.11% to +0.55% | -1.25% | +0.58% | -0.30% | +5.67% |
| 38 | 47 | base-p33248 | head-p33248 | 5525 | 5580 | +1.61% | -2.60% to +4.73% | +1.87% | +1.08% | -0.30% | +0.71% |
| 39 | 40 | base-p32176 | head-p32176 | 5563 | 5371 | -3.12% | -4.46% to -1.81% | -4.76% | +0.28% | -0.30% | +5.63% |
| 42 | 13 | base-p26176 | head-p26176 | 5705 | 5514 | -3.24% | -4.72% to +0.29% | -3.41% | -1.63% | -0.30% | +9.37% |
| 43 | 49 | base-p17728 | head-p17728 | 5441 | 5259 | -3.49% | -5.76% to -0.40% | -4.58% | -1.28% | -0.30% | -5.89% |
| 46 | 7 | base-p35808 | head-p35808 | 5503 | 5400 | -2.34% | -4.66% to -0.38% | -2.73% | -1.35% | -0.30% | -8.10% |
| 47 | 15 | base-p10720 | head-p10720 | 5561 | 5321 | -4.01% | -5.42% to -2.72% | -4.88% | -2.25% | -0.30% | -8.87% |
| 50 | 59 | base-p18144 | head-p18144 | 5609 | 5474 | -3.01% | -4.03% to -0.14% | -3.49% | -2.00% | -0.30% | -19.17% |
| 51 | 8 | base-p5552 | head-p5552 | 5439 | 5608 | +2.60% | -2.53% to +5.04% | +3.47% | +0.94% | -0.30% | +9.52% |
| 54 | 55 | base-p12256 | head-p12256 | 5429 | 5482 | +2.94% | -3.77% to +5.88% | +4.60% | -0.46% | -0.30% | -5.67% |
| 55 | 54 | base-p38416 | head-p38416 | 5482 | 5564 | -0.28% | -3.13% to +6.35% | -0.13% | -0.46% | -0.30% | -1.73% |
| 58 | 17 | base-p36160 | head-p36160 | 5514 | 5377 | -3.61% | -5.76% to +1.18% | -4.96% | -1.53% | -0.30% | -8.63% |
| 59 | 9 | base-p20288 | head-p20288 | 5506 | 5388 | -2.56% | -5.62% to -1.14% | -3.71% | -1.32% | -0.30% | -17.00% |
| 62 | 19 | base-p16608 | head-p16608 | 5368 | 5414 | +1.52% | -0.93% to +3.06% | +2.44% | -0.86% | -0.30% | +10.78% |
| 63 | 43 | base-p27360 | head-p27360 | 5322 | 5562 | +2.36% | +0.36% to +9.44% | +3.51% | +1.17% | -0.30% | +5.33% |
| 66 | 5 | base-p10304 | head-p10304 | 5391 | 5479 | +1.09% | -0.88% to +5.77% | +2.05% | +0.53% | -0.30% | -14.18% |
| 67 | 35 | base-p11488 | head-p11488 | 5382 | 5469 | +2.40% | +0.29% to +3.17% | +3.46% | +0.29% | -0.30% | +17.58% |
| 70 | 22 | base-p15888 | head-p15888 | 5465 | 5336 | -2.33% | -5.20% to +1.55% | -3.78% | +0.54% | -0.30% | +11.07% |
| 71 | 27 | base-p36576 | head-p36576 | 5514 | 5286 | -4.43% | -8.39% to +0.34% | -5.64% | -2.14% | -0.30% | +11.94% |
| 74 | 33 | base-p26944 | head-p26944 | 5485 | 5443 | -1.26% | -6.83% to +2.74% | -0.72% | -2.30% | -0.30% | +0.23% |
| 75 | 16 | base-p21424 | head-p21424 | 5454 | 5482 | +0.72% | -1.61% to +1.97% | +1.21% | -0.21% | -0.30% | -6.31% |
| 78 | 52 | base-p12976 | head-p12976 | 5432 | 5401 | +0.25% | -2.20% to +1.06% | +0.16% | -0.73% | -0.30% | -7.50% |
| 79 | 26 | base-p21776 | head-p21776 | 5510 | 5425 | -0.56% | -5.67% to +1.50% | -0.66% | -0.36% | -0.30% | +3.90% |
| 82 | 2 | base-p15120 | head-p15120 | 5343 | 5162 | -2.62% | -9.24% to -1.64% | -3.41% | -1.04% | -0.30% | -2.47% |
| 83 | 58 | base-p7440 | head-p7440 | 5461 | 5330 | -3.18% | -4.23% to +0.54% | -3.38% | -2.25% | -0.30% | +0.23% |
| 86 | 60 | base-p28848 | head-p28848 | 5427 | 5460 | +0.88% | -1.05% to +2.18% | +1.22% | +0.20% | -0.30% | -7.63% |
| 87 | 57 | base-p33600 | head-p33600 | 5408 | 5372 | -0.95% | -3.03% to +0.99% | -1.83% | +0.75% | -0.30% | +4.53% |
| 90 | 51 | base-p2272 | head-p2272 | 5454 | 5485 | +0.54% | -1.37% to +3.32% | +0.64% | +0.70% | -0.30% | -13.59% |
| 91 | 45 | base-p11840 | head-p11840 | 5374 | 5360 | -0.91% | -1.48% to +0.20% | -1.49% | +1.11% | -0.30% | -6.23% |
| 94 | 25 | base-p11072 | head-p11072 | 5536 | 5520 | -0.32% | -8.82% to +11.63% | -0.08% | -0.79% | -0.30% | -9.22% |
| 95 | 6 | base-p21008 | head-p21008 | 5403 | 5292 | -2.80% | -2.95% to +0.07% | -3.36% | -1.49% | -0.30% | -11.41% |
| 98 | 38 | base-p6672 | head-p6672 | 5317 | 5377 | +0.99% | -0.39% to +8.73% | +1.08% | +0.82% | -0.30% | +1.77% |
| 99 | 12 | base-p15536 | head-p15536 | 5448 | 5511 | +0.80% | -0.67% to +3.06% | +0.87% | +1.00% | -0.30% | -9.99% |
| 102 | 14 | base-p36880 | head-p36880 | 5506 | 5328 | -3.93% | -6.10% to +0.30% | -5.20% | -0.43% | -0.30% | +5.31% |
| 103 | 10 | base-p30992 | head-p30992 | 5570 | 5444 | -2.59% | -2.88% to +3.20% | -3.39% | -0.65% | -0.30% | +1.73% |
| 106 | 1 | base-p320 | head-p320 | 5542 | 5502 | -1.46% | -3.62% to +2.14% | -2.05% | -0.22% | -0.30% | -8.38% |
| 107 | 24 | base-p37296 | head-p37296 | 5374 | 5299 | -0.69% | -7.30% to +4.32% | -0.98% | -0.73% | -0.30% | -6.75% |
| 110 | 28 | base-p6320 | head-p6320 | 5438 | 5479 | +0.85% | -3.17% to +7.96% | +1.04% | +0.66% | -0.30% | -4.99% |
| 111 | 29 | base-p16960 | head-p16960 | 5487 | 5550 | +0.27% | -1.63% to +3.22% | -0.24% | +0.77% | -0.30% | +0.19% |
| 114 | 21 | base-p1088 | head-p1088 | 5359 | 5347 | +0.20% | -2.04% to +1.70% | +0.38% | -0.27% | -0.30% | +2.41% |
| 115 | 50 | base-p32528 | head-p32528 | 5403 | 5565 | +3.20% | +2.29% to +4.15% | +4.03% | +1.10% | -0.30% | +3.68% |
| 118 | 32 | base-p16304 | head-p16304 | 5475 | 5510 | +0.63% | -0.84% to +0.91% | +0.63% | +0.41% | -0.29% | +2.01% |
| 119 | 18 | base-p5904 | head-p5904 | 5572 | 5419 | -2.37% | -6.75% to +1.22% | -3.63% | +0.27% | -0.30% | -5.28% |

## Code aligned beyond 16 bytes

`base`: 3951 input sections in `.text` (by alignment: 1: 166, 4: 79, 8: 35, 16: 3671), 0 aligned beyond 16 bytes.

`head`: 3993 input sections in `.text` (by alignment: 1: 166, 4: 87, 8: 41, 16: 3699), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

