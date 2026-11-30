# own-http1-bodies: `get` across placements, the gated run

Run 49c171f7-d87c-46b3-9193-3204aa38d6ab, plan sha256 032ddf6b794440ebba6208aa165a8acfad1d7059f4a3b39d1c9bb524aaa2be4e, inputs sha256 21d423c387fbdb7464c74847cf97beed98db36d44024f63d43bc6e1b9d591172 (the 4 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base ace12e5c2efabbdc8033f9062724eb062ce9f025, head 659be93f1d2110c2a646877c865fab4029051025; CPU Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz, kernel 6.12.117+deb13-amd64. K = 37 placements, R = 8 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026112922. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 24th smallest of the 37 placement medians and the lower bound the 14th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

The workload as the plan declares it: Kind 2 control: bodyless staged GET on the same route, one request outstanding per connection. Both sides serve it on Corten's connection and exercise the changed shared loop. Read only for the +1% margin, no floor.

Answer checks use the generated GET request: 1 reply in order per connection write (request.lua SHA-256 1936406e9a701cfc9b5960088db1ec62e279c5a0449b081a6aaef2a4f4693463).

K = 37 is the smallest at which the sizing check passes from run 40b8e8a2-4661-4f00-ad10-cb876b9c1e02: normal 6885 failing draws of 200000, smoothed 8515 failing draws of 200000, against at most 10000.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +1% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-get, as recorded | 37 of 37 | -0.04% | +0.10% | -0.34% | |
| aa-get, labels swapped | | +0.04% | +0.34% | -0.09% | A/A: **resolved** |
| change-get | 37 of 37 | +0.47% | +0.70% | -0.05% | **meets +1%** |

The A/A's lowest and highest placement median as recorded: -4.32% to +2.33% (standard deviation 1.53%); the change's: -3.60% to +2.49%.

- The margin, `get`: **pass** (meets +1%).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## aa-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.04% | +0.10% | -0.34% | -4.32% to +2.33% | +0.04% | +0.34% | -0.09% |
| cycles, user | -0.37% | +0.54% | -0.53% | -6.23% to +4.26% | +0.37% | +0.54% | -0.53% |
| cycles, kernel | -0.07% | +0.28% | -0.41% | -3.22% to +1.79% | +0.07% | +0.42% | -0.28% |
| instructions, user | +0.00% | +0.00% | +0.00% | -0.00% to +0.00% | -0.00% | -0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.05% | +1.31% | -0.87% | -4.81% to +5.46% | -0.05% | +0.88% | -1.28% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 22 | base-p15888 | base-p11408 | 30318 | 30492 | -0.01% | -3.41% to +1.75% | -1.42% | +1.33% | +0.00% | -0.87% |
| 4 | 29 | base-p16960 | base-p6256 | 31653 | 30485 | -4.13% | -18.85% to +10.36% | -6.23% | -2.44% | -0.00% | +0.94% |
| 5 | 35 | base-p11488 | base-p14400 | 31314 | 31888 | -0.59% | -12.56% to +33.00% | +0.55% | -0.22% | -0.00% | +2.86% |
| 8 | 16 | base-p21424 | base-p1840 | 31156 | 30726 | -0.80% | -2.56% to +4.27% | -1.09% | -0.12% | +0.00% | +4.37% |
| 9 | 2 | base-p15120 | base-p12160 | 30456 | 31004 | +1.83% | -4.53% to +7.63% | +2.93% | +0.68% | +0.00% | +2.42% |
| 12 | 7 | base-p35808 | base-p32464 | 30803 | 30691 | -0.77% | -1.72% to +2.29% | -0.52% | +0.28% | -0.00% | +2.90% |
| 13 | 1 | base-p320 | base-p22848 | 30855 | 30757 | -0.33% | -5.99% to +2.11% | -0.20% | -0.50% | +0.00% | -2.37% |
| 16 | 12 | base-p15536 | base-p11808 | 30975 | 30851 | +0.10% | -5.51% to +2.24% | -0.81% | -0.00% | +0.00% | -3.57% |
| 17 | 10 | base-p30992 | base-p33184 | 30954 | 31123 | -0.02% | -2.05% to +2.71% | +1.30% | -0.41% | +0.00% | -1.55% |
| 20 | 20 | base-p31408 | base-p32768 | 31277 | 31535 | +0.97% | -5.27% to +7.72% | +2.48% | -0.05% | +0.00% | -4.81% |
| 21 | 34 | base-p37648 | base-p27008 | 31343 | 30903 | -1.48% | -21.82% to +0.17% | -1.41% | -1.23% | -0.00% | -2.55% |
| 24 | 36 | base-p22192 | base-p832 | 30998 | 30936 | -0.31% | -3.86% to +8.39% | -0.27% | -0.50% | -0.00% | +0.05% |
| 25 | 18 | base-p5904 | base-p17280 | 30707 | 31323 | +1.69% | -8.39% to +15.08% | +2.61% | +1.02% | +0.00% | +1.31% |
| 28 | 30 | base-p31760 | base-p36528 | 31100 | 31149 | +1.05% | -6.79% to +10.33% | +0.82% | +1.18% | +0.00% | -1.11% |
| 29 | 26 | base-p21776 | base-p1440 | 31078 | 30569 | -1.43% | -5.00% to +5.87% | -2.12% | -1.22% | +0.00% | -4.24% |
| 32 | 14 | base-p36880 | base-p27312 | 31570 | 31082 | -2.58% | -11.87% to +1.75% | -1.87% | -1.93% | -0.00% | +1.67% |
| 33 | 33 | base-p26944 | base-p39424 | 31118 | 31037 | -0.56% | -3.67% to +2.88% | -0.42% | -0.60% | -0.00% | -2.51% |
| 36 | 27 | base-p36576 | base-p31712 | 30722 | 31385 | +1.02% | -0.66% to +5.94% | +1.32% | +0.63% | +0.00% | +0.05% |
| 37 | 3 | base-p25824 | base-p38336 | 31536 | 30365 | -2.70% | -19.32% to +46.75% | -4.53% | -1.81% | +0.00% | +1.66% |
| 40 | 31 | base-p1504 | base-p20528 | 31121 | 31029 | -0.13% | -2.96% to +10.59% | -0.37% | -0.79% | +0.00% | +4.02% |
| 41 | 13 | base-p26176 | base-p38000 | 30858 | 30919 | +0.61% | -3.50% to +3.47% | +0.86% | +1.79% | +0.00% | -0.15% |
| 44 | 25 | base-p11072 | base-p16224 | 31277 | 31092 | -1.05% | -4.77% to +9.86% | -0.53% | -1.08% | -0.00% | -2.49% |
| 45 | 8 | base-p5552 | base-p17680 | 31053 | 31167 | +0.73% | -2.59% to +5.06% | -0.53% | -0.02% | +0.00% | -1.91% |
| 48 | 11 | base-p736 | base-p22496 | 31209 | 31271 | -0.14% | -1.92% to +13.16% | -1.15% | +0.71% | +0.00% | +3.01% |
| 49 | 19 | base-p16608 | base-p6592 | 31253 | 30605 | -2.61% | -3.21% to +2.99% | -2.75% | -2.04% | +0.00% | -0.08% |
| 52 | 21 | base-p1088 | base-p22096 | 31022 | 31514 | +0.81% | -2.00% to +12.17% | +0.54% | +0.79% | +0.00% | +1.02% |
| 53 | 24 | base-p37296 | base-p26896 | 32468 | 30998 | -4.32% | -30.51% to +13.33% | -6.06% | -3.22% | -0.00% | -2.04% |
| 56 | 17 | base-p36160 | base-p32064 | 30551 | 30585 | -0.04% | -3.19% to +1.55% | -0.97% | -0.16% | -0.00% | +0.98% |
| 57 | 6 | base-p21008 | base-p2192 | 30758 | 30765 | +0.03% | -1.73% to +2.51% | -0.11% | -0.07% | -0.00% | -0.67% |
| 60 | 15 | base-p10720 | base-p12528 | 30852 | 31113 | +0.48% | -1.82% to +4.40% | -0.37% | +1.01% | -0.00% | +2.58% |
| 61 | 4 | base-p40624 | base-p27648 | 31436 | 31362 | -0.36% | -1.06% to +2.60% | -0.03% | -0.27% | -0.00% | +2.38% |
| 64 | 23 | base-p26592 | base-p37584 | 30637 | 31182 | +2.33% | -0.99% to +4.65% | +4.26% | +1.26% | +0.00% | +5.46% |
| 65 | 37 | base-p32832 | base-p29200 | 30692 | 31268 | +1.90% | -0.87% to +5.34% | +3.52% | +1.17% | +0.00% | +2.05% |
| 68 | 5 | base-p10304 | base-p12880 | 30850 | 31151 | +0.11% | -3.51% to +4.60% | +0.96% | +0.12% | +0.00% | -3.13% |
| 69 | 32 | base-p16304 | base-p12080 | 31248 | 31086 | +0.02% | -1.78% to +14.99% | +1.90% | -0.56% | +0.00% | +2.12% |
| 72 | 9 | base-p20288 | base-p7008 | 31410 | 31352 | -0.34% | -4.95% to +2.29% | -2.23% | +0.46% | +0.00% | +0.66% |
| 73 | 28 | base-p6320 | base-p16928 | 30821 | 31264 | +1.47% | -0.39% to +5.22% | +3.65% | +0.31% | +0.00% | -2.43% |

## change-get: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.47% | +0.70% | -0.05% | -3.60% to +2.49% | -0.46% | +0.05% | -0.69% |
| cycles, user | +1.04% | +1.40% | +0.63% | -4.65% to +3.99% | -1.03% | -0.62% | -1.38% |
| cycles, kernel | +0.05% | +0.25% | -0.16% | -3.60% to +2.22% | -0.05% | +0.18% | -0.25% |
| instructions, user | +0.36% | +0.36% | +0.36% | +0.35% to +0.36% | -0.36% | -0.36% | -0.36% |
| L1 instruction-cache misses, user | +1.24% | +2.08% | +0.34% | -3.33% to +8.17% | -1.22% | -0.32% | -2.04% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 22 | base-p15888 | head-p15888 | 30989 | 31253 | +1.30% | -3.01% to +2.45% | +0.63% | +2.22% | +0.36% | +0.32% |
| 3 | 29 | base-p16960 | head-p16960 | 31325 | 31373 | -0.05% | -1.67% to +10.35% | -0.08% | +0.48% | +0.36% | +4.22% |
| 6 | 35 | base-p11488 | head-p11488 | 31185 | 31602 | +0.68% | -2.26% to +15.36% | +2.71% | -0.10% | +0.36% | +3.02% |
| 7 | 16 | base-p21424 | head-p21424 | 31093 | 31009 | -0.70% | -3.47% to +5.10% | -1.51% | +0.36% | +0.36% | +2.55% |
| 10 | 2 | base-p15120 | head-p15120 | 30636 | 31353 | +2.49% | -2.22% to +3.99% | +3.99% | +1.57% | +0.36% | +1.24% |
| 11 | 7 | base-p35808 | head-p35808 | 30871 | 31172 | +0.48% | -16.14% to +3.26% | -0.18% | +0.16% | +0.36% | +6.15% |
| 14 | 1 | base-p320 | head-p320 | 31300 | 30677 | -2.45% | -13.78% to +1.53% | -4.65% | -1.05% | +0.36% | -3.33% |
| 15 | 12 | base-p15536 | head-p15536 | 30530 | 30908 | +0.60% | -11.68% to +3.00% | +0.89% | -0.44% | +0.36% | -0.60% |
| 18 | 10 | base-p30992 | head-p30992 | 30979 | 31027 | -0.54% | -3.48% to +4.46% | +0.81% | -1.24% | +0.36% | +1.27% |
| 19 | 20 | base-p31408 | head-p31408 | 30720 | 30911 | -0.19% | -8.55% to +11.50% | +1.09% | -0.62% | +0.36% | -0.04% |
| 22 | 34 | base-p37648 | head-p37648 | 30927 | 30951 | +0.46% | -1.40% to +2.12% | +1.12% | +0.05% | +0.36% | +0.35% |
| 23 | 36 | base-p22192 | head-p22192 | 31441 | 31289 | -1.55% | -9.59% to +7.76% | -2.67% | -1.12% | +0.36% | -1.03% |
| 26 | 18 | base-p5904 | head-p5904 | 30236 | 30474 | +0.28% | -2.53% to +3.96% | +1.54% | -0.13% | +0.36% | +8.17% |
| 27 | 30 | base-p31760 | head-p31760 | 31237 | 31429 | -0.30% | -2.82% to +26.32% | +0.74% | +0.25% | +0.36% | +1.77% |
| 30 | 26 | base-p21776 | head-p21776 | 33701 | 36729 | -1.68% | -19.95% to +50.01% | -2.00% | -1.48% | +0.36% | -2.69% |
| 31 | 14 | base-p36880 | head-p36880 | 31440 | 31222 | +0.70% | -8.31% to +13.09% | +1.40% | +0.26% | +0.36% | +2.75% |
| 34 | 33 | base-p26944 | head-p26944 | 31149 | 31482 | +1.06% | -1.87% to +4.92% | +1.20% | -0.10% | +0.36% | -1.37% |
| 35 | 27 | base-p36576 | head-p36576 | 30933 | 30807 | -0.30% | -1.81% to +1.17% | -0.73% | -0.06% | +0.36% | +4.84% |
| 38 | 3 | base-p25824 | head-p25824 | 31067 | 31564 | +1.19% | -0.23% to +9.42% | +2.89% | +0.52% | +0.36% | +5.63% |
| 39 | 31 | base-p1504 | head-p1504 | 31216 | 31410 | +0.73% | -2.40% to +2.43% | +1.46% | -0.49% | +0.36% | +5.57% |
| 42 | 13 | base-p26176 | head-p26176 | 31268 | 31043 | -1.01% | -20.47% to +2.90% | +0.44% | -1.88% | +0.36% | +0.59% |
| 43 | 25 | base-p11072 | head-p11072 | 31223 | 31477 | +0.47% | -7.54% to +13.37% | +1.69% | -0.16% | +0.36% | +0.34% |
| 46 | 8 | base-p5552 | head-p5552 | 30936 | 31024 | +0.22% | -34.24% to +3.22% | +1.04% | -0.32% | +0.36% | -2.79% |
| 47 | 11 | base-p736 | head-p736 | 32253 | 31271 | -3.60% | -31.06% to +0.06% | -2.99% | -3.60% | +0.36% | -2.11% |
| 50 | 19 | base-p16608 | head-p16608 | 31550 | 31054 | -1.52% | -4.22% to +3.61% | -0.97% | -1.80% | +0.36% | +3.51% |
| 51 | 21 | base-p1088 | head-p1088 | 31510 | 31160 | -1.10% | -3.04% to +5.60% | -2.90% | +0.59% | +0.36% | +0.95% |
| 54 | 24 | base-p37296 | head-p37296 | 30925 | 31301 | +1.48% | -2.06% to +2.54% | +2.69% | +0.15% | +0.36% | -0.09% |
| 55 | 17 | base-p36160 | head-p36160 | 30722 | 31187 | +1.26% | -0.59% to +4.77% | +2.24% | +0.63% | +0.36% | +3.38% |
| 58 | 6 | base-p21008 | head-p21008 | 31223 | 31542 | +0.90% | -1.64% to +5.14% | +1.20% | +0.78% | +0.36% | +0.03% |
| 59 | 15 | base-p10720 | head-p10720 | 30764 | 31246 | +2.15% | -1.04% to +5.88% | +2.77% | +1.50% | +0.36% | +3.23% |
| 62 | 4 | base-p40624 | head-p40624 | 31465 | 31833 | +0.57% | -2.43% to +3.13% | +0.91% | +0.91% | +0.36% | -2.92% |
| 63 | 23 | base-p26592 | head-p26592 | 31216 | 31536 | +1.68% | -0.60% to +12.44% | +2.96% | +1.11% | +0.36% | +8.02% |
| 66 | 37 | base-p32832 | head-p32832 | 30873 | 31111 | +0.77% | -11.29% to +39.75% | +1.93% | +0.06% | +0.36% | +0.26% |
| 67 | 5 | base-p10304 | head-p10304 | 30718 | 31109 | +0.27% | -19.11% to +4.57% | +2.84% | -1.25% | +0.35% | +1.46% |
| 70 | 32 | base-p16304 | head-p16304 | 31373 | 31205 | -0.63% | -3.97% to +2.43% | +0.45% | -1.22% | +0.36% | +1.52% |
| 71 | 9 | base-p20288 | head-p20288 | 31107 | 31093 | +0.91% | -3.89% to +2.45% | +0.49% | +0.06% | +0.36% | +2.08% |
| 74 | 28 | base-p6320 | head-p6320 | 30801 | 31120 | +1.65% | -0.60% to +27.13% | +3.59% | +0.70% | +0.36% | +0.48% |

## Code aligned beyond 16 bytes

`base`: 3577 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3329), 0 aligned beyond 16 bytes.

`head`: 3614 input sections in `.text` (by alignment: 1: 163, 4: 58, 8: 27, 16: 3366), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the first point's check that every function moved by exactly its pad.

