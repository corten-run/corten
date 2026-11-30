# own-http1-bodies: `pipeline` across placements, the gated run

**DRY RUN: a test of the scripts, read for nothing. No figure below is a measurement of anything.**

Run c34fcc66-f200-4c55-8fee-b466c16a535f, plan sha256 032ddf6b794440ebba6208aa165a8acfad1d7059f4a3b39d1c9bb524aaa2be4e, inputs sha256 997e709b468f8913d79a9781f78768e5df7e6d640e170fbcb4e7794d213617bb (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base ace12e5c2efabbdc8033f9062724eb062ce9f025, head 659be93f1d2110c2a646877c865fab4029051025; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 6 placements, R = 2 recorded pairs in each after one that is not, 1 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112923. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 6th smallest of the 6 placement medians and the lower bound the 1st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Kind 2: sixteen bodyless GETs pipelined in one write to the shortest unstaged route, stressing the shared connection's read/write batching. Read only for the +1% margin, no floor.

Answer checks use the generated GET request: 16 replies in order per connection write (request.lua SHA-256 ae5e58afaef8c4ffa71a002e5e06910e71656ab84b1fc966d2f8f8564129d8f3).

K = 6 is the dry run's, not one the plan declares or the sizing check passed.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-pipeline, as recorded | 6 of 6 | +2.01% | +13.78% | -7.63% | |
| aa-pipeline, labels swapped | | -1.92% | +8.58% | -11.05% | A/A: **not resolved** |
| change-pipeline | 6 of 6 | +0.59% | +9.67% | -11.12% | **not resolved: does not pass; K not checked by the kit** |

The A/A's lowest and highest placement median as recorded: -7.63% to +13.78% (standard deviation 7.01%); the change's: -11.12% to +9.67%.

- The margin, `pipeline`: **not resolved; K not checked by the kit** (not resolved: does not pass).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-pipeline: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +2.01% | +13.78% | -7.63% | -7.63% to +13.78% | -1.92% | +8.58% | -11.05% |
| cycles, user | +2.72% | +15.88% | -8.82% | -8.82% to +15.88% | -2.60% | +10.12% | -12.23% |
| cycles, kernel | +0.34% | +8.88% | -4.63% | -4.63% to +8.88% | -0.27% | +4.97% | -7.84% |
| instructions, user | +0.00% | +0.03% | -0.01% | -0.01% to +0.03% | -0.00% | +0.01% | -0.03% |
| L1 instruction-cache misses, user | +1.72% | +6.57% | -12.52% | -12.52% to +6.57% | -1.58% | +14.42% | -5.78% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 5 | base-p10304 | base-p12880 | 4951 | 5653 | +13.78% | +1.37% to +26.18% | +15.88% | +8.88% | +0.03% | +6.57% |
| 4 | 4 | base-p40624 | base-p27648 | 4858 | 4909 | +1.06% | -1.82% to +3.93% | +1.92% | -0.97% | +0.01% | +5.94% |
| 5 | 1 | base-p320 | base-p22848 | 4854 | 5069 | +4.47% | -1.89% to +10.83% | +4.63% | +4.12% | +0.00% | +0.55% |
| 8 | 3 | base-p25824 | base-p38336 | 5208 | 4797 | -7.63% | -12.66% to -2.59% | -8.82% | -4.63% | -0.01% | -12.52% |
| 9 | 2 | base-p15120 | base-p12160 | 4778 | 4919 | +2.97% | +2.21% to +3.73% | +3.53% | +1.66% | +0.00% | -2.50% |
| 12 | 6 | base-p21008 | base-p2192 | 4940 | 4905 | -0.66% | -3.20% to +1.88% | +0.44% | -3.21% | +0.00% | +2.89% |

## change-pipeline: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.59% | +9.67% | -11.12% | -11.12% to +9.67% | -0.50% | +13.98% | -8.01% |
| cycles, user | +0.40% | +11.52% | -12.56% | -12.56% to +11.52% | -0.36% | +16.04% | -9.25% |
| cycles, kernel | -0.56% | +5.34% | -7.47% | -7.47% to +5.34% | +0.65% | +9.14% | -4.78% |
| instructions, user | +0.72% | +0.73% | +0.70% | +0.70% to +0.73% | -0.72% | -0.69% | -0.73% |
| L1 instruction-cache misses, user | -6.09% | +0.74% | -17.43% | -17.43% to +0.74% | +6.58% | +21.71% | +0.04% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 5 | base-p10304 | head-p10304 | 4853 | 5324 | +9.67% | -0.59% to +19.93% | +11.52% | +5.34% | +0.73% | +0.74% |
| 3 | 4 | base-p40624 | head-p40624 | 5150 | 4905 | -4.38% | -10.86% to +2.11% | -4.99% | -2.92% | +0.71% | -5.76% |
| 6 | 1 | base-p320 | head-p320 | 4862 | 4908 | +0.98% | -2.38% to +4.33% | +1.79% | -0.95% | +0.72% | -0.38% |
| 7 | 3 | base-p25824 | head-p25824 | 5541 | 4874 | -11.12% | -21.23% to -1.00% | -12.56% | -7.47% | +0.70% | -17.43% |
| 10 | 2 | base-p15120 | head-p15120 | 4862 | 4871 | +0.20% | -2.29% to +2.69% | +0.36% | -0.18% | +0.72% | -6.41% |
| 11 | 6 | base-p21008 | head-p21008 | 4819 | 4890 | +1.47% | +1.46% to +1.49% | +0.44% | +3.95% | +0.72% | -8.75% |

## Code aligned beyond 16 bytes

`base`: 3577 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3329), 0 aligned beyond 16 bytes.

`head`: 3614 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3366), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

