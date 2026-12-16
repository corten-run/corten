# links-demo-3360-pads: `pipelined` across placements, the gated run

Run sealed-v1-6122a503-3354-4f10-a672-391258bd00c5, plan sha256 1eaf40bb1e6e59abd96d613b483d8d6a25b6626e6bac6c8e7da33c62a4f9b79a, inputs sha256 f540839d8e46a4a3d3779350034901cab191e759b3b586289f13d84898ce6b41 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5d34fe2454a75fec70c128c0aae851b39c25b1e9, head cd869d77e328f179440ea92fd0ade6e454a9eba0; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 33 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121604. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 22nd smallest of the 33 placement medians and the lower bound the 12th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: GET /api/json in batches of 16 written together on each of 64 kept connections, to one per-core worker on one server CPU: #3360's pipelined workload and pair. A demonstration of the placement kit, not #3360's official reading. The current kit's pipeline class (pads alone), for its time and spread on the same host. Reads the +2% margin only.

Answer checks use the generated GET request: 16 replies in order per connection write (request.lua SHA-256 8fe23cff7b0006e3175bb31974f3f9b7a710ce1e38d5505da33fcc9030e56e0c).

K = 33 is fixed by the declared PR class pipeline; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-pipelined, as recorded | 33 of 33 | +0.26% | +0.71% | -0.93% | |
| aa-pipelined, labels swapped | | -0.26% | +0.95% | -0.68% | A/A: **resolved** |
| change-pipelined | 33 of 33 | +0.44% | +1.33% | -0.58% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -5.45% to +5.86% (standard deviation 2.32%); the change's: -5.06% to +3.31%.

- The margin, `pipelined`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 0.219, p 0.131; Spearman's correlation with run order rho 0.189, p 0.292; zero inside -0.93% to +0.71%, the 12th to the 22nd sorted median: yes)
  - placement medians: standard deviation 2.32%; Shapiro-Wilk p 0.839, Anderson-Darling p 0.561; models kept: normal and smoothed
- +2% of total cycles is +2.99% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 28 of 33 (resolution: 28; margin: 28) if the remaining placements are valid. All 33 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 22nd value `< 0.02` | 26 | yes | no |
| A/A labels swapped: resolution | 22nd value `< 0.02` | 28 | yes | yes |
| Change: margin | 22nd value `< 0.02` | 26 | yes | no |

## aa-pipelined: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.26% | +0.71% | -0.93% | -5.45% to +5.86% | -0.26% | +0.95% | -0.68% |
| cycles, user | +0.32% | +1.28% | -1.33% | -6.87% to +7.59% | -0.27% | +1.35% | -1.26% |
| cycles, kernel | -0.12% | +0.29% | -0.67% | -1.91% to +2.53% | +0.13% | +0.68% | -0.29% |
| instructions, user | -0.00% | +0.00% | -0.00% | -0.01% to +0.00% | +0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | -0.27% | +0.84% | -1.11% | -7.12% to +8.92% | +0.28% | +1.12% | -0.82% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 20 | base-p31408 | base-p32768 | 5623 | 5444 | -5.45% | -9.97% to +4.33% | -6.87% | -1.89% | +0.00% | -0.27% |
| 4 | 31 | base-p1504 | base-p20528 | 5282 | 5298 | +0.26% | -0.80% to +0.76% | -0.32% | +0.92% | -0.00% | -4.08% |
| 5 | 2 | base-p15120 | base-p12160 | 5400 | 5276 | -2.60% | -5.60% to +2.22% | -3.38% | -1.00% | -0.00% | +1.40% |
| 8 | 18 | base-p5904 | base-p17280 | 5366 | 5259 | -1.98% | -5.95% to +2.52% | -2.97% | -0.90% | +0.00% | +1.38% |
| 9 | 23 | base-p26592 | base-p37584 | 5378 | 5384 | +0.71% | -2.03% to +3.18% | +1.36% | +0.29% | +0.00% | -6.68% |
| 12 | 25 | base-p11072 | base-p16224 | 5425 | 5250 | -3.52% | -6.07% to -1.38% | -4.86% | -0.25% | -0.01% | +0.29% |
| 13 | 1 | base-p320 | base-p22848 | 5453 | 5473 | +0.35% | -1.70% to +3.72% | +1.03% | -0.95% | +0.00% | -7.06% |
| 16 | 11 | base-p736 | base-p22496 | 5490 | 5488 | +0.90% | -6.15% to +3.58% | +0.97% | +0.77% | -0.01% | +0.47% |
| 17 | 27 | base-p36576 | base-p31712 | 5344 | 5467 | +1.72% | +0.50% to +3.79% | +2.52% | +0.13% | -0.00% | -4.07% |
| 20 | 17 | base-p36160 | base-p32064 | 5476 | 5410 | -0.93% | -4.77% to +2.48% | -0.51% | -1.78% | -0.00% | -0.58% |
| 21 | 32 | base-p16304 | base-p12080 | 5370 | 5435 | +1.70% | -5.31% to +6.19% | +2.17% | +0.78% | -0.00% | +3.05% |
| 24 | 10 | base-p30992 | base-p33184 | 5478 | 5389 | -1.59% | -5.72% to +2.37% | -2.30% | -0.16% | +0.00% | +6.35% |
| 25 | 22 | base-p15888 | base-p11408 | 5381 | 5367 | +0.01% | -3.27% to +3.53% | +0.37% | -0.67% | +0.00% | -3.46% |
| 28 | 16 | base-p21424 | base-p1840 | 5370 | 5275 | -0.97% | -2.58% to -0.68% | -1.33% | -0.01% | -0.01% | -1.11% |
| 29 | 28 | base-p6320 | base-p16928 | 5395 | 5223 | -2.88% | -4.71% to +0.77% | -3.65% | -1.02% | -0.00% | +3.53% |
| 32 | 8 | base-p5552 | base-p17680 | 5323 | 5265 | -0.08% | -3.04% to +2.46% | -0.15% | -0.02% | -0.00% | -0.80% |
| 33 | 30 | base-p31760 | base-p36528 | 5794 | 5517 | -2.95% | -7.83% to -1.75% | -3.97% | -1.91% | -0.00% | +4.36% |
| 36 | 29 | base-p16960 | base-p6256 | 5272 | 5436 | +3.56% | +0.73% to +5.67% | +5.27% | +1.26% | +0.00% | +0.84% |
| 37 | 9 | base-p20288 | base-p7008 | 5244 | 5377 | +2.14% | -1.82% to +3.24% | +2.83% | +0.66% | -0.00% | +3.38% |
| 40 | 26 | base-p21776 | base-p1440 | 5309 | 5321 | +0.31% | -0.19% to +1.25% | -0.37% | +1.78% | -0.01% | +8.92% |
| 41 | 19 | base-p16608 | base-p6592 | 5365 | 5421 | +1.86% | +0.79% to +2.69% | +2.67% | -0.10% | +0.00% | -7.12% |
| 44 | 21 | base-p1088 | base-p22096 | 5304 | 5382 | +1.98% | -0.65% to +2.59% | +2.26% | +1.02% | +0.00% | +0.36% |
| 45 | 33 | base-p26944 | base-p39424 | 5472 | 5546 | +0.95% | -0.29% to +2.46% | +1.28% | +0.30% | +0.00% | -0.62% |
| 48 | 24 | base-p37296 | base-p26896 | 5343 | 5573 | +5.86% | +2.76% to +6.84% | +7.59% | +2.53% | +0.00% | -3.30% |
| 49 | 6 | base-p21008 | base-p2192 | 5268 | 5436 | +2.85% | +1.44% to +6.79% | +4.36% | +1.09% | +0.00% | +2.31% |
| 52 | 4 | base-p40624 | base-p27648 | 5349 | 5357 | +0.26% | -0.38% to +0.69% | +0.32% | -0.44% | +0.00% | -4.45% |
| 53 | 12 | base-p15536 | base-p11808 | 5360 | 5386 | +0.09% | -1.94% to +2.90% | +0.49% | -0.80% | -0.00% | +7.62% |
| 56 | 5 | base-p10304 | base-p12880 | 5412 | 5401 | +0.66% | -1.76% to +1.87% | +1.73% | -0.79% | -0.00% | -5.75% |
| 57 | 3 | base-p25824 | base-p38336 | 5538 | 5591 | +1.69% | -3.05% to +5.98% | +2.57% | -0.12% | -0.00% | +0.76% |
| 60 | 13 | base-p26176 | base-p38000 | 5400 | 5290 | -1.05% | -5.90% to +2.03% | -1.51% | -0.24% | -0.00% | +1.70% |
| 61 | 15 | base-p10720 | base-p12528 | 5423 | 5249 | -2.74% | -5.91% to -1.19% | -3.68% | -0.82% | +0.00% | -0.32% |
| 64 | 7 | base-p35808 | base-p32464 | 5487 | 5308 | -3.16% | -5.98% to +2.09% | -3.78% | -1.63% | +0.00% | -3.04% |
| 65 | 14 | base-p36880 | base-p27312 | 5332 | 5245 | -0.74% | -2.73% to +1.27% | -1.38% | +0.54% | +0.00% | -2.32% |

## change-pipelined: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.44% | +1.33% | -0.58% | -5.06% to +3.31% | -0.43% | +0.58% | -1.30% |
| cycles, user | +0.71% | +1.74% | -0.18% | -6.21% to +5.31% | -0.68% | +0.18% | -1.70% |
| cycles, kernel | -0.04% | +0.48% | -0.69% | -2.71% to +2.03% | +0.04% | +0.70% | -0.48% |
| instructions, user | -0.30% | -0.30% | -0.30% | -0.31% to -0.29% | +0.30% | +0.30% | +0.30% |
| L1 instruction-cache misses, user | +8.13% | +9.78% | +6.53% | -1.02% to +15.62% | -7.51% | -6.13% | -8.90% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 20 | base-p31408 | head-p31408 | 5426 | 5441 | -1.38% | -7.49% to +3.60% | -1.05% | -2.01% | -0.30% | +8.23% |
| 3 | 31 | base-p1504 | head-p1504 | 5275 | 5313 | +0.70% | -2.20% to +3.08% | +0.71% | -0.04% | -0.30% | +1.80% |
| 6 | 2 | base-p15120 | head-p15120 | 5378 | 5401 | +0.44% | -2.67% to +1.39% | +0.76% | -0.60% | -0.30% | +9.99% |
| 7 | 18 | base-p5904 | head-p5904 | 5226 | 5288 | +1.19% | -1.46% to +2.74% | +1.98% | -0.35% | -0.30% | +11.84% |
| 10 | 23 | base-p26592 | head-p26592 | 5566 | 5437 | -1.61% | -4.10% to +3.37% | -2.37% | +0.99% | -0.30% | +2.40% |
| 11 | 25 | base-p11072 | head-p11072 | 5471 | 5376 | -1.79% | -4.08% to +0.72% | -2.44% | -0.99% | -0.30% | -0.40% |
| 14 | 1 | base-p320 | head-p320 | 5352 | 5448 | +1.30% | -0.70% to +4.22% | +1.63% | +0.70% | -0.31% | +6.13% |
| 15 | 11 | base-p736 | head-p736 | 5388 | 5380 | +0.11% | -1.87% to +0.60% | -0.18% | +0.66% | -0.30% | +3.57% |
| 18 | 27 | base-p36576 | head-p36576 | 5310 | 5445 | +2.54% | +2.16% to +2.93% | +3.86% | +0.47% | -0.30% | +1.23% |
| 19 | 17 | base-p36160 | head-p36160 | 5391 | 5463 | +1.77% | -0.04% to +5.32% | +1.74% | +0.74% | -0.30% | +8.32% |
| 22 | 32 | base-p16304 | head-p16304 | 5251 | 5376 | +2.56% | +0.77% to +3.67% | +3.36% | +0.84% | -0.30% | +9.78% |
| 23 | 10 | base-p30992 | head-p30992 | 5419 | 5434 | +0.70% | -4.16% to +4.10% | +0.84% | +0.40% | -0.30% | +15.62% |
| 26 | 22 | base-p15888 | head-p15888 | 5394 | 5383 | +0.36% | -0.79% to +2.28% | +0.53% | +0.28% | -0.30% | +13.92% |
| 27 | 16 | base-p21424 | head-p21424 | 5475 | 5245 | -4.38% | -5.69% to -3.40% | -4.61% | -2.71% | -0.29% | +9.54% |
| 30 | 28 | base-p6320 | head-p6320 | 5257 | 5361 | +1.88% | +0.42% to +2.76% | +2.43% | +1.90% | -0.31% | +10.29% |
| 31 | 8 | base-p5552 | head-p5552 | 5510 | 5451 | -0.96% | -1.38% to +1.07% | -0.81% | -1.11% | -0.30% | +11.31% |
| 34 | 30 | base-p31760 | head-p31760 | 5428 | 5336 | -2.82% | -3.85% to -1.18% | -2.92% | -1.68% | -0.30% | +15.18% |
| 35 | 29 | base-p16960 | head-p16960 | 5492 | 5583 | +1.84% | -0.64% to +3.35% | +2.12% | +1.49% | -0.30% | +7.56% |
| 38 | 9 | base-p20288 | head-p20288 | 5289 | 5418 | +2.66% | -0.76% to +7.15% | +3.11% | +1.76% | -0.30% | +5.21% |
| 39 | 26 | base-p21776 | head-p21776 | 5466 | 5296 | -2.88% | -10.24% to +0.58% | -3.65% | -1.19% | -0.31% | +7.84% |
| 42 | 19 | base-p16608 | head-p16608 | 5275 | 5494 | +2.80% | +0.68% to +5.24% | +4.06% | +0.48% | -0.30% | +8.89% |
| 43 | 21 | base-p1088 | head-p1088 | 5459 | 5191 | -5.06% | -7.98% to -2.31% | -6.21% | -1.74% | -0.30% | -0.18% |
| 46 | 33 | base-p26944 | head-p26944 | 5400 | 5418 | -0.58% | -1.06% to +1.12% | -0.68% | +0.02% | -0.30% | +7.24% |
| 47 | 24 | base-p37296 | head-p37296 | 5311 | 5493 | +1.85% | +0.13% to +4.48% | +2.41% | +0.57% | -0.30% | +11.85% |
| 50 | 6 | base-p21008 | head-p21008 | 5298 | 5353 | +0.39% | +0.04% to +3.10% | +0.53% | +0.87% | -0.30% | +14.72% |
| 51 | 4 | base-p40624 | head-p40624 | 5166 | 5255 | +1.92% | +0.21% to +2.63% | +2.98% | -0.48% | -0.30% | +6.53% |
| 54 | 12 | base-p15536 | head-p15536 | 5350 | 5455 | +1.72% | +0.68% to +2.59% | +2.47% | -0.29% | -0.30% | +14.10% |
| 55 | 5 | base-p10304 | head-p10304 | 5374 | 5444 | +1.33% | -6.46% to +11.72% | +0.94% | +2.03% | -0.30% | -1.02% |
| 58 | 3 | base-p25824 | head-p25824 | 5293 | 5331 | -0.69% | -2.82% to +1.31% | -0.17% | -1.51% | -0.30% | +4.96% |
| 59 | 13 | base-p26176 | head-p26176 | 5240 | 5250 | -1.01% | -2.70% to +2.66% | -1.46% | -0.69% | -0.29% | +5.10% |
| 62 | 15 | base-p10720 | head-p10720 | 5456 | 5438 | -0.44% | -1.02% to +2.71% | -0.03% | -0.94% | -0.30% | +8.13% |
| 63 | 7 | base-p35808 | head-p35808 | 5533 | 5421 | -1.51% | -2.21% to +0.03% | -1.62% | -0.87% | -0.30% | +7.96% |
| 66 | 14 | base-p36880 | head-p36880 | 5303 | 5490 | +3.31% | +0.69% to +6.37% | +5.31% | -0.80% | -0.30% | +10.98% |

## Code aligned beyond 16 bytes

`base`: 3951 input sections in `.text` (by alignment: 1: 166, 4: 79, 8: 35, 16: 3671), 0 aligned beyond 16 bytes.

`head`: 3993 input sections in `.text` (by alignment: 1: 166, 4: 87, 8: 41, 16: 3699), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

