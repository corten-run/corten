# own-http1-bodies: `post` across placements, the gated run

**DRY RUN: a test of the scripts, read for nothing. No figure below is a measurement of anything.**

Run 31769b74-b166-4383-92c0-8e42cfb6ccb6, plan sha256 032ddf6b794440ebba6208aa165a8acfad1d7059f4a3b39d1c9bb524aaa2be4e, inputs sha256 d5d5cfa5eca08821123fffb0820914cc7cab9181fea63728021b19bbe9eed063 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base ace12e5c2efabbdc8033f9062724eb062ce9f025, head 659be93f1d2110c2a646877c865fab4029051025; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 6 placements, R = 2 recorded pairs in each after one that is not, 1 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112921. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 6th smallest of the 6 placement medians and the lower bound the 1st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Kinds 1 and 2: staged POST with a two-byte Content-Length body, one request outstanding per connection. The body's locking and wake/read path change from hyper to Corten. Read for the +1% margin, no floor, and a 3% smallest worthwhile reduction in cycles per request.

Answer checks use the generated POST request: 1 reply in order per connection write (request.lua SHA-256 b84cc0762241043ec50b60080ae14f8d867621cdd9eb277a81f361f645fd5ccf).

K = 6 is the dry run's, not one the plan declares or the sizing check passed.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-post, as recorded | 6 of 6 | -0.10% | +4.56% | -1.10% | |
| aa-post, labels swapped | | +0.55% | +1.15% | -4.37% | A/A: **not resolved** |
| change-post | 6 of 6 | -11.78% | -7.87% | -15.10% | **not resolved: does not pass; K not checked by the kit** |

The A/A's lowest and highest placement median as recorded: -1.10% to +4.56% (standard deviation 2.08%); the change's: -15.10% to -7.87%.

- The margin, `post`: **not resolved; K not checked by the kit** (not resolved: does not pass).
- A CPU-cost win, a smallest worthwhile reduction of 3.00%: the change's bound -7.87% against -3.00%, the A/A's lower bound -1.10% as recorded and -4.37% with the labels swapped: **not resolved: no win; K not checked by the kit**.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-post: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.10% | +4.56% | -1.10% | -1.10% to +4.56% | +0.55% | +1.15% | -4.37% |
| cycles, user | +0.84% | +6.33% | -1.71% | -1.71% to +6.33% | -0.61% | +1.75% | -5.95% |
| cycles, kernel | -0.13% | +3.26% | -2.54% | -2.54% to +3.26% | +0.35% | +2.62% | -3.16% |
| instructions, user | +0.00% | +0.01% | -0.15% | -0.15% to +0.01% | -0.00% | +0.15% | -0.01% |
| L1 instruction-cache misses, user | +0.88% | +4.73% | -5.31% | -5.31% to +4.73% | -0.86% | +6.14% | -4.51% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 4 | base-p40624 | base-p27648 | 40328 | 40108 | -0.52% | -2.96% to +1.91% | +0.88% | -1.58% | +0.01% | +4.15% |
| 4 | 2 | base-p15120 | base-p12160 | 39103 | 40889 | +4.56% | +4.43% to +4.70% | +6.33% | +3.26% | +0.00% | +4.73% |
| 5 | 1 | base-p320 | base-p22848 | 39767 | 39480 | -0.72% | -1.56% to +0.12% | -1.71% | +0.04% | +0.01% | -0.01% |
| 8 | 5 | base-p10304 | base-p12880 | 40319 | 39869 | -1.10% | -3.02% to +0.82% | +0.80% | -2.54% | -0.00% | -5.31% |
| 9 | 3 | base-p25824 | base-p38336 | 39626 | 39878 | +0.70% | -3.19% to +4.59% | +0.67% | +0.72% | +0.00% | -0.70% |
| 12 | 6 | base-p21008 | base-p2192 | 42772 | 42537 | +0.32% | -8.79% to +9.42% | +1.30% | -0.31% | -0.15% | +1.76% |

## change-post: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -11.78% | -7.87% | -15.10% | -15.10% to -7.87% | +13.41% | +17.81% | +8.68% |
| cycles, user | -14.62% | -11.17% | -17.70% | -17.70% to -11.17% | +17.15% | +21.51% | +12.81% |
| cycles, kernel | -9.91% | -5.32% | -13.12% | -13.12% to -5.32% | +11.08% | +15.17% | +5.72% |
| instructions, user | -5.43% | -5.29% | -5.68% | -5.68% to -5.29% | +5.74% | +6.02% | +5.59% |
| L1 instruction-cache misses, user | -18.05% | -13.15% | -20.42% | -20.42% to -13.15% | +22.07% | +25.67% | +15.18% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 4 | base-p40624 | head-p40624 | 39548 | 35445 | -10.35% | -13.39% to -7.31% | -12.17% | -8.96% | -5.43% | -17.97% |
| 3 | 2 | base-p15120 | head-p15120 | 38542 | 34443 | -10.57% | -12.56% to -8.59% | -13.44% | -8.40% | -5.43% | -13.15% |
| 6 | 1 | base-p320 | head-p320 | 39457 | 36357 | -7.87% | -11.26% to -4.47% | -11.17% | -5.32% | -5.68% | -18.14% |
| 7 | 5 | base-p10304 | head-p10304 | 39844 | 33822 | -15.10% | -16.37% to -13.83% | -17.70% | -13.12% | -5.29% | -18.73% |
| 10 | 3 | base-p25824 | head-p25824 | 39936 | 34310 | -14.08% | -14.57% to -13.58% | -16.40% | -12.33% | -5.29% | -14.35% |
| 11 | 6 | base-p21008 | head-p21008 | 39280 | 34174 | -12.99% | -13.90% to -12.09% | -15.80% | -10.87% | -5.47% | -20.42% |

## Code aligned beyond 16 bytes

`base`: 3577 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3329), 0 aligned beyond 16 bytes.

`head`: 3614 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3366), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

