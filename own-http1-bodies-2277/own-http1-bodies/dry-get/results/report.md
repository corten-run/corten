# own-http1-bodies: `get` across placements, the gated run

**DRY RUN: a test of the scripts, read for nothing. No figure below is a measurement of anything.**

Run a71da3ea-c4b7-4235-997e-7e482e8e14f0, plan sha256 032ddf6b794440ebba6208aa165a8acfad1d7059f4a3b39d1c9bb524aaa2be4e, inputs sha256 21d423c387fbdb7464c74847cf97beed98db36d44024f63d43bc6e1b9d591172 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base ace12e5c2efabbdc8033f9062724eb062ce9f025, head 659be93f1d2110c2a646877c865fab4029051025; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 6 placements, R = 2 recorded pairs in each after one that is not, 1 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112922. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 6th smallest of the 6 placement medians and the lower bound the 1st. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Kind 2 control: bodyless staged GET on the same route, one request outstanding per connection. Both sides serve it on Corten's connection and exercise the changed shared loop. Read only for the +1% margin, no floor.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 1936406e9a701cfc9b5960088db1ec62e279c5a0449b081a6aaef2a4f4693463).

K = 6 is the dry run's, not one the plan declares or the sizing check passed.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-get, as recorded | 6 of 6 | +0.55% | +22.12% | -8.39% | |
| aa-get, labels swapped | | -0.52% | +9.66% | -17.28% | A/A: **not resolved** |
| change-get | 6 of 6 | +0.70% | +4.01% | -2.30% | **not resolved: does not pass; K not checked by the kit** |

The A/A's lowest and highest placement median as recorded: -8.39% to +22.12% (standard deviation 10.34%); the change's: -2.30% to +4.01%.

- The margin, `get`: **not resolved; K not checked by the kit** (not resolved: does not pass).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.55% | +22.12% | -8.39% | -8.39% to +22.12% | -0.52% | +9.66% | -17.28% |
| cycles, user | +1.09% | +27.12% | -5.99% | -5.99% to +27.12% | -1.04% | +7.11% | -20.22% |
| cycles, kernel | +0.24% | +19.01% | -9.92% | -9.92% to +19.01% | -0.19% | +11.39% | -15.31% |
| instructions, user | +0.00% | +0.02% | -0.01% | -0.01% to +0.02% | -0.00% | +0.01% | -0.02% |
| L1 instruction-cache misses, user | -0.32% | +7.31% | -3.62% | -3.62% to +7.31% | +0.44% | +3.80% | -6.81% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 3 | base-p25824 | base-p38336 | 31695 | 38604 | +22.12% | +9.89% to +34.34% | +27.12% | +19.01% | +0.02% | +7.31% |
| 4 | 6 | base-p21008 | base-p2192 | 37552 | 34170 | -8.39% | -14.60% to -2.18% | -5.99% | -9.92% | -0.01% | +0.11% |
| 5 | 1 | base-p320 | base-p22848 | 30605 | 31252 | +2.11% | +1.10% to +3.13% | +2.38% | +1.96% | +0.00% | +6.64% |
| 8 | 4 | base-p40624 | base-p27648 | 30596 | 31539 | +3.15% | -2.20% to +8.50% | +2.99% | +3.27% | +0.01% | -3.62% |
| 9 | 2 | base-p15120 | base-p12160 | 30486 | 30176 | -1.01% | -1.70% to -0.31% | -0.21% | -1.49% | -0.00% | -0.75% |
| 12 | 5 | base-p10304 | base-p12880 | 31700 | 31127 | -1.81% | -2.80% to -0.82% | -2.20% | -1.56% | -0.00% | -3.01% |

## change-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.70% | +4.01% | -2.30% | -2.30% to +4.01% | -0.67% | +2.43% | -3.79% |
| cycles, user | +2.01% | +6.04% | -3.61% | -3.61% to +6.04% | -1.90% | +3.86% | -5.60% |
| cycles, kernel | +0.15% | +2.78% | -1.50% | -1.50% to +2.78% | -0.14% | +1.58% | -2.65% |
| instructions, user | +0.36% | +0.37% | +0.35% | +0.35% to +0.37% | -0.36% | -0.35% | -0.37% |
| L1 instruction-cache misses, user | +2.16% | +8.21% | -3.96% | -3.96% to +8.21% | -2.02% | +4.17% | -7.33% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 3 | base-p25824 | head-p25824 | 31387 | 31404 | +0.05% | -0.05% to +0.15% | -0.43% | +0.36% | +0.36% | +2.79% |
| 3 | 6 | base-p21008 | head-p21008 | 31429 | 31563 | +0.42% | +0.24% to +0.61% | +1.30% | -0.12% | +0.36% | -3.96% |
| 6 | 1 | base-p320 | head-p320 | 30651 | 30946 | +0.98% | -1.26% to +3.23% | +2.72% | -0.06% | +0.36% | +1.54% |
| 7 | 4 | base-p40624 | head-p40624 | 30889 | 31633 | +2.48% | +0.52% to +4.45% | +3.68% | +1.80% | +0.35% | +6.36% |
| 10 | 2 | base-p15120 | head-p15120 | 30625 | 31862 | +4.01% | +1.32% to +6.71% | +6.04% | +2.78% | +0.37% | +8.21% |
| 11 | 5 | base-p10304 | head-p10304 | 31747 | 31007 | -2.30% | -4.91% to +0.30% | -3.61% | -1.50% | +0.36% | -0.99% |

## Code aligned beyond 16 bytes

`base`: 3577 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3329), 0 aligned beyond 16 bytes.

`head`: 3614 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3366), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

