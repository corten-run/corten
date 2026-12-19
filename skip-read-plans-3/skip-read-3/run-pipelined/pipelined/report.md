# skip-read-3: `pipelined` across placements, the gated run

Run sealed-v2-c1ca3ba4-ade4-4456-a92b-c766d9b2964f, plan sha256 f38ba63a99d6ee935911bc22166d9d9ae12a4a3db28a3a528ca19611c4e8b3b2, inputs sha256 926e8c63f931d0105b7f75f4be7fe1a7a56b81ed68cc804649c877a48f80b242 (the 3 files the plan names by path: the probe's, the request script and any expected answer, kept with these results); base 5ff590ad4963da5c784d5b8e584094ef7058e6cd, head 0f1e80de64c580ffed8569d08d63bee1f3470472; CPU Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz, kernel 6.12.121+deb13-amd64. K = 62 placements, R = 4 recorded pairs in each after one that is not, 3 s turns of `wrk -t2 -c64`, every turn on a freshly started binary, the order drawn from seed 2026121952. Figures are per request, B / A - 1 per pair; a placement's statistic is the median of its pairs; the bound is the 38th smallest of the 62 placement medians and the lower bound the 25th. Every recorded turn is one in which wrk reported no failed request and every counter ran 100% of the turn.

Link order: shuffled. Each placement is its pad and a link order, LLD's order of the link's .text.* input sections for its pad's link seed, after the pad. Base and head with one pad share its seed; the A/A's two sides never do (plan/link-seeds.txt, SHA-256 4a720dfefb72d69311285c66f4b2f316a05a884d86de313b3e4fa79733881184, and link-orders.txt).

The workload as the plan declares it: GET /unstaged to the probe's configuration plain, 16 identical requests written together on a kept connection (batch 16). Every request but the last of a write has the next one unread behind it, so no look is made before its handler and no waker is left, on both sides; the last request's look is the plain one on the head, and after its answer, the sixteenth in a row, the head makes the look that leaves the waker before it yields. On the head, on a plain TCP socket on Linux with nothing unread, the look for the client's end before each handler is polled reads Tokio's cached readiness and leaves no waker; the connection makes the look that leaves the waker before it waits on a handler and before it yields after 16 answers in a row. On the base the look before each handler polls the socket and leaves the waker (kind 2: socket handling and when the read side's waker is left; kind 1: the socket's ScheduledIo waiters lock and loads). With bytes unread, a body being read or the client's end seen, no look is made and no waker is left, on both sides. Plan 3 reads the merged code, with the conditions read once and the look before the yield; plans 1 and 2 read earlier heads. Margin only: no reduction is claimed, since the counted saving, about 180 instructions a request, is estimated at under 1% of a keep-alive request's user plus kernel cycles. Class pipeline-shuffled: requests are written before their answers are read.

Answer checks use the generated GET request: 16 replies in order per connection write (request.lua SHA-256 398a05e02c63c7d98bf31c739da863b3e69094742a4516881bb014be7376addd).

K = 62 is fixed by the declared PR class pipeline-shuffled; there is no separate pilot. The same-run A/A still has to resolve.

## Reading

Each threshold the plan declares for the workload is stated on its own. The margin is +2% with no floor.

| comparison | placements | median of medians | bound | lower bound | reading |
| --- | ---: | ---: | ---: | ---: | --- |
| aa-pipelined, as recorded | 62 of 62 | -0.07% | +0.37% | -0.62% | |
| aa-pipelined, labels swapped | | +0.08% | +0.62% | -0.36% | A/A: **resolved** |
| change-pipelined | 62 of 62 | +0.05% | +0.46% | -0.24% | **meets +2%** |

The A/A's lowest and highest placement median as recorded: -4.65% to +6.96% (standard deviation 2.15%); the change's: -4.58% to +5.24%.

- The margin, `pipelined`: **pass** (meets +2%).
- Same-run A/A pilot diagnostics (not a second gate):
  - eligible: yes (every placement read with all its pairs: yes; lag-1 autocorrelation r1 -1.8e-1, p 0.176; Spearman's correlation with run order rho 0.097, p 0.452; zero inside -0.62% to +0.37%, the 25th to the 38th sorted median: yes)
  - placement medians: standard deviation 2.15%; Shapiro-Wilk p 0.214, Anderson-Darling p 0.210; models kept: normal and smoothed
- +2% of total cycles is +3.11% of base's user cycles if kernel cycles stay fixed (ratio of base placement medians, not a user-cycle threshold).
- A CPU-cost win: the plan declares no reduction for this workload, so none is read.
- The spread: the plan declares that this A/A records no placement spread, so it records none whatever it read.

## Fixed-K curtailment (shadow only)

The A/A resolution and declared gate outcomes were fixed after paired placement 47 of 62 (resolution: 47; margin: 47) if the remaining placements are valid. All 62 paired placements ran; the shadow does not pass, fail or stop a run, decide a trend row or size a run.

| Check | Fixed rank test (fraction) | First paired placement fixed | Holds | Gate outcomes fixed by then |
| --- | --- | ---: | --- | --- |
| A/A as recorded: resolution | 38th value `< 0.02` | 47 | yes | yes |
| A/A labels swapped: resolution | 38th value `< 0.02` | 44 | yes | no |
| Change: margin | 38th value `< 0.02` | 47 | yes | yes |

## aa-pipelined: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | -0.07% | +0.37% | -0.62% | -4.65% to +6.96% | +0.08% | +0.62% | -0.36% |
| cycles, user | -0.28% | +0.67% | -1.07% | -6.94% to +8.51% | +0.28% | +1.09% | -0.66% |
| cycles, kernel | -0.09% | +0.13% | -0.29% | -1.92% to +3.98% | +0.10% | +0.29% | -0.13% |
| instructions, user | +0.00% | +0.00% | -0.00% | -0.00% to +0.00% | -0.00% | +0.00% | -0.00% |
| L1 instruction-cache misses, user | +0.10% | +2.82% | -2.25% | -17.55% to +20.08% | -0.10% | +2.31% | -2.73% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 1 | 47 | base-p33248 | base-p31856 | 4892 | 4816 | -1.64% | -3.79% to +1.69% | -1.25% | -1.82% | -0.00% | +10.32% |
| 4 | 48 | base-p7088 | base-p19312 | 4863 | 5005 | +3.66% | +0.83% to +23.77% | +4.44% | +2.30% | +0.00% | +17.03% |
| 5 | 29 | base-p16960 | base-p6256 | 4836 | 4976 | +2.22% | +1.50% to +3.85% | +4.07% | +0.20% | +0.00% | +7.05% |
| 8 | 44 | base-p38064 | base-p25440 | 4877 | 4838 | -1.56% | -2.76% to +0.27% | -1.60% | -0.18% | -0.00% | -12.77% |
| 9 | 13 | base-p26176 | base-p38000 | 4872 | 4867 | -0.09% | -0.93% to +0.87% | +0.16% | +0.71% | -0.00% | -0.96% |
| 12 | 16 | base-p21424 | base-p1840 | 4895 | 4848 | -1.41% | -2.38% to +1.56% | -1.66% | -0.49% | +0.00% | +3.66% |
| 13 | 53 | base-p27712 | base-p40592 | 4842 | 4928 | +1.22% | +0.48% to +4.20% | +1.65% | +0.44% | +0.00% | +18.59% |
| 16 | 25 | base-p11072 | base-p16224 | 4912 | 4800 | -1.71% | -2.68% to -0.64% | -2.67% | +0.20% | -0.00% | +4.25% |
| 17 | 7 | base-p35808 | base-p32464 | 4811 | 4879 | +1.29% | -0.31% to +2.04% | +1.77% | -0.25% | +0.00% | -6.61% |
| 20 | 21 | base-p1088 | base-p22096 | 4993 | 4775 | -4.65% | -5.78% to -3.49% | -6.94% | -0.42% | -0.00% | -1.12% |
| 21 | 33 | base-p26944 | base-p39424 | 4875 | 4823 | -0.94% | -2.33% to +1.05% | -1.42% | +0.06% | +0.00% | -4.39% |
| 24 | 54 | base-p38416 | base-p27984 | 4914 | 4839 | -1.50% | -1.61% to +0.18% | -1.66% | -0.60% | +0.00% | -4.42% |
| 25 | 2 | base-p15120 | base-p12160 | 4906 | 4868 | -0.62% | -8.73% to +1.07% | -1.44% | +0.69% | -0.00% | +10.80% |
| 28 | 59 | base-p18144 | base-p4192 | 4932 | 4796 | -2.75% | -3.84% to -0.91% | -4.79% | +1.29% | -0.00% | -1.04% |
| 29 | 40 | base-p32176 | base-p35664 | 4820 | 4841 | +0.26% | -0.62% to +0.53% | +0.30% | +0.19% | +0.00% | -5.72% |
| 32 | 34 | base-p37648 | base-p27008 | 4936 | 4938 | -0.16% | -8.55% to +1.09% | +0.30% | -0.99% | +0.00% | -8.04% |
| 33 | 14 | base-p36880 | base-p27312 | 4926 | 4927 | +0.01% | -1.89% to +1.66% | -0.17% | -0.09% | -0.00% | +0.12% |
| 36 | 24 | base-p37296 | base-p26896 | 4922 | 4741 | -3.59% | -4.70% to -2.65% | -5.33% | -0.68% | -0.00% | -5.61% |
| 37 | 43 | base-p27360 | base-p37920 | 4852 | 4951 | +2.78% | +0.36% to +3.16% | +3.19% | +1.67% | +0.00% | +15.76% |
| 40 | 3 | base-p25824 | base-p38336 | 4795 | 4895 | +2.08% | -2.61% to +7.27% | +3.51% | -0.40% | +0.00% | +20.08% |
| 41 | 35 | base-p11488 | base-p14400 | 4888 | 4804 | -1.08% | -6.74% to +0.44% | -1.06% | -1.12% | -0.00% | +9.80% |
| 44 | 18 | base-p5904 | base-p17280 | 4995 | 4854 | -2.35% | -3.99% to -0.94% | -3.18% | -0.82% | -0.00% | +9.19% |
| 45 | 41 | base-p1856 | base-p23072 | 4811 | 4976 | +3.69% | +1.77% to +6.60% | +5.85% | -0.06% | +0.00% | +4.62% |
| 48 | 12 | base-p15536 | base-p11808 | 4817 | 4851 | +0.50% | -1.25% to +3.58% | +1.98% | -1.68% | +0.00% | -5.37% |
| 49 | 39 | base-p17376 | base-p7248 | 4745 | 4759 | +0.06% | -0.63% to +1.68% | +0.76% | +0.82% | +0.00% | -6.34% |
| 52 | 5 | base-p10304 | base-p12880 | 4960 | 4820 | -2.80% | -4.67% to +1.73% | -4.63% | -0.08% | -0.00% | +6.75% |
| 53 | 32 | base-p16304 | base-p12080 | 4898 | 4930 | +0.54% | -1.43% to +2.49% | +0.95% | +0.54% | -0.00% | +7.22% |
| 56 | 23 | base-p26592 | base-p37584 | 4903 | 4824 | -0.80% | -3.17% to +0.15% | -0.38% | -1.46% | -0.00% | +7.26% |
| 57 | 17 | base-p36160 | base-p32064 | 4879 | 4855 | -0.06% | -2.12% to +0.84% | -1.16% | +1.96% | -0.00% | -17.55% |
| 60 | 6 | base-p21008 | base-p2192 | 4830 | 4999 | +4.09% | +3.25% to +4.92% | +6.23% | +1.31% | +0.00% | -4.83% |
| 61 | 10 | base-p30992 | base-p33184 | 4945 | 4885 | -1.18% | -4.42% to +1.48% | -1.88% | +0.14% | -0.00% | +0.09% |
| 64 | 9 | base-p20288 | base-p7008 | 5006 | 4852 | -2.39% | -4.58% to -1.61% | -2.83% | -1.63% | -0.00% | -7.19% |
| 65 | 50 | base-p32528 | base-p34240 | 4738 | 4848 | +2.77% | +1.88% to +11.35% | +4.22% | +0.53% | +0.00% | -8.60% |
| 68 | 28 | base-p6320 | base-p16928 | 4806 | 4758 | -0.97% | -2.57% to +0.52% | -1.91% | +1.39% | -0.00% | -10.33% |
| 69 | 52 | base-p12976 | base-p16256 | 4891 | 4920 | +0.61% | -2.49% to +1.85% | +1.21% | -0.47% | +0.00% | -5.93% |
| 72 | 56 | base-p22960 | base-p1936 | 4885 | 4771 | -1.57% | -3.70% to +0.39% | -2.58% | +0.85% | -0.00% | +4.23% |
| 73 | 55 | base-p12256 | base-p14480 | 4915 | 5129 | +3.76% | +1.10% to +7.73% | +4.29% | +2.55% | +0.00% | +12.80% |
| 76 | 15 | base-p10720 | base-p12528 | 4811 | 4867 | +1.44% | -2.94% to +6.39% | +2.74% | -0.91% | +0.00% | +2.08% |
| 77 | 38 | base-p6672 | base-p16656 | 4938 | 4910 | -0.57% | -4.23% to +0.34% | -0.52% | -0.06% | +0.00% | -9.15% |
| 80 | 51 | base-p2272 | base-p21632 | 4829 | 4872 | +1.09% | -0.50% to +4.53% | +1.89% | -0.32% | +0.00% | +9.48% |
| 81 | 37 | base-p32832 | base-p29200 | 4895 | 4886 | -0.05% | -3.31% to +1.36% | -0.39% | +0.16% | +0.00% | +2.82% |
| 84 | 45 | base-p11840 | base-p12848 | 4858 | 4875 | +0.62% | -2.06% to +2.72% | +1.18% | -1.11% | -0.00% | -11.88% |
| 85 | 42 | base-p12560 | base-p9504 | 4865 | 4847 | -0.37% | -4.27% to +2.23% | -0.93% | +0.66% | +0.00% | +0.44% |
| 88 | 8 | base-p5552 | base-p17680 | 4804 | 4819 | +1.16% | -0.53% to +8.21% | +2.69% | -1.02% | -0.00% | -2.50% |
| 89 | 57 | base-p33600 | base-p30304 | 4998 | 4873 | -3.14% | -11.64% to +3.28% | -3.70% | -1.92% | -0.00% | -3.31% |
| 92 | 19 | base-p16608 | base-p6592 | 4860 | 5221 | +6.96% | +2.12% to +9.45% | +8.51% | +3.98% | +0.00% | +0.42% |
| 93 | 36 | base-p22192 | base-p832 | 4843 | 4823 | +0.07% | -4.33% to +1.03% | +0.05% | -0.32% | +0.00% | -11.89% |
| 96 | 30 | base-p31760 | base-p36528 | 4793 | 4992 | +4.70% | -1.35% to +8.27% | +7.54% | -0.17% | +0.00% | -9.30% |
| 97 | 31 | base-p1504 | base-p20528 | 4814 | 4932 | +1.46% | -1.60% to +4.00% | +2.06% | -0.14% | +0.00% | +10.05% |
| 100 | 58 | base-p7440 | base-p16736 | 4956 | 4935 | -0.38% | -1.82% to +0.88% | -0.77% | -0.29% | -0.00% | +19.15% |
| 101 | 62 | base-p13328 | base-p10608 | 5019 | 4874 | -2.87% | -6.51% to -1.47% | -3.86% | -1.25% | -0.00% | -7.82% |
| 104 | 11 | base-p736 | base-p22496 | 4895 | 4916 | +0.50% | -2.55% to +2.30% | +0.25% | +0.93% | +0.00% | +11.43% |
| 105 | 61 | base-p2624 | base-p23152 | 4799 | 4861 | +1.77% | +0.82% to +2.06% | +2.94% | -0.05% | +0.00% | -9.12% |
| 108 | 22 | base-p15888 | base-p11408 | 4854 | 4928 | +1.84% | -1.66% to +2.40% | +3.24% | -1.10% | +0.00% | +4.34% |
| 109 | 60 | base-p28848 | base-p36768 | 4793 | 4743 | -1.51% | -3.76% to +1.30% | -2.02% | -0.61% | -0.00% | -0.27% |
| 112 | 26 | base-p21776 | base-p1440 | 4986 | 4899 | -1.36% | -3.34% to +0.90% | -1.71% | -0.71% | -0.00% | +18.48% |
| 113 | 46 | base-p22544 | base-p3376 | 4912 | 4897 | -0.08% | -2.71% to +1.62% | -1.07% | +1.01% | +0.00% | -1.70% |
| 116 | 20 | base-p31408 | base-p32768 | 4949 | 4900 | -1.01% | -2.30% to +2.83% | -1.50% | +0.13% | +0.00% | +0.83% |
| 117 | 27 | base-p36576 | base-p31712 | 4927 | 4861 | -1.12% | -2.61% to +0.78% | -1.58% | -0.26% | -0.00% | -2.25% |
| 120 | 49 | base-p17728 | base-p5696 | 4864 | 4902 | +0.94% | -7.13% to +2.63% | +2.00% | -0.89% | +0.00% | +10.39% |
| 121 | 4 | base-p40624 | base-p27648 | 4864 | 4721 | -2.11% | -5.03% to +0.95% | -3.49% | +0.78% | -0.00% | +2.73% |
| 124 | 1 | base-p320 | base-p22848 | 4845 | 4867 | +0.37% | -0.37% to +2.41% | +0.67% | -0.07% | +0.00% | -2.82% |

## change-pipelined: every measure

| per request | median of medians | bound | lower bound | lowest and highest median | swapped: median | swapped: bound | swapped: lower bound |
| --- | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| cycles, user and kernel | +0.05% | +0.46% | -0.24% | -4.58% to +5.24% | -0.05% | +0.24% | -0.45% |
| cycles, user | +0.23% | +0.97% | -0.29% | -6.82% to +8.18% | -0.23% | +0.31% | -0.96% |
| cycles, kernel | -0.03% | +0.11% | -0.16% | -2.14% to +1.91% | +0.03% | +0.17% | -0.10% |
| instructions, user | +0.13% | +0.13% | +0.13% | +0.13% to +0.13% | -0.13% | -0.13% | -0.13% |
| L1 instruction-cache misses, user | -0.39% | +0.87% | -1.78% | -17.46% to +31.79% | +0.40% | +1.81% | -0.86% |

| seq | placement | A | B | A cycles a request | B cycles a request | median change | lowest and highest pair | user | kernel | instructions | L1 icache misses |
| ---: | ---: | --- | --- | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 2 | 47 | base-p33248 | head-p33248 | 4834 | 4886 | -0.63% | -6.00% to +2.75% | -0.86% | -0.23% | +0.13% | +2.32% |
| 3 | 48 | base-p7088 | head-p7088 | 4863 | 4975 | +2.08% | +1.91% to +2.72% | +3.02% | +0.68% | +0.13% | +2.95% |
| 6 | 29 | base-p16960 | head-p16960 | 4783 | 4853 | +1.50% | +0.78% to +1.97% | +2.65% | -1.28% | +0.13% | +1.91% |
| 7 | 44 | base-p38064 | head-p38064 | 4890 | 4821 | -1.12% | -2.07% to -0.72% | -1.74% | -0.12% | +0.13% | -17.46% |
| 10 | 13 | base-p26176 | head-p26176 | 4859 | 4905 | +1.32% | -0.01% to +1.40% | +1.00% | +0.89% | +0.13% | -7.33% |
| 11 | 16 | base-p21424 | head-p21424 | 4876 | 4905 | -0.19% | -7.95% to +3.92% | +0.25% | +0.12% | +0.13% | -0.08% |
| 14 | 53 | base-p27712 | head-p27712 | 4866 | 4838 | -1.28% | -1.92% to -0.23% | -1.38% | -1.14% | +0.13% | +0.87% |
| 15 | 25 | base-p11072 | head-p11072 | 4903 | 4901 | -0.70% | -3.26% to +0.74% | -1.64% | +0.93% | +0.13% | -9.47% |
| 18 | 7 | base-p35808 | head-p35808 | 4837 | 4889 | +0.81% | -2.48% to +3.01% | +1.33% | -0.10% | +0.13% | -14.98% |
| 19 | 21 | base-p1088 | head-p1088 | 4925 | 4913 | -0.72% | -2.28% to +0.48% | -1.27% | -0.62% | +0.13% | -7.10% |
| 22 | 33 | base-p26944 | head-p26944 | 4888 | 4847 | -1.26% | -2.89% to +0.47% | -2.05% | -0.35% | +0.13% | -6.50% |
| 23 | 54 | base-p38416 | head-p38416 | 4846 | 4933 | +2.03% | -0.37% to +4.40% | +2.56% | +1.13% | +0.13% | -7.40% |
| 26 | 2 | base-p15120 | head-p15120 | 4892 | 4867 | -0.67% | -1.42% to +2.71% | -1.30% | +0.48% | +0.13% | +23.35% |
| 27 | 59 | base-p18144 | head-p18144 | 4969 | 4980 | +1.12% | -0.88% to +1.73% | +1.19% | +0.63% | +0.13% | -0.92% |
| 30 | 40 | base-p32176 | head-p32176 | 4831 | 4907 | +1.28% | +0.62% to +7.01% | +2.42% | -0.76% | +0.13% | -4.51% |
| 31 | 34 | base-p37648 | head-p37648 | 5047 | 4867 | -3.21% | -3.85% to -2.20% | -4.38% | -1.03% | +0.13% | -7.62% |
| 34 | 14 | base-p36880 | head-p36880 | 5028 | 4813 | -4.58% | -5.84% to -4.01% | -6.82% | -0.16% | +0.13% | -7.16% |
| 35 | 24 | base-p37296 | head-p37296 | 4870 | 5009 | +3.38% | +0.47% to +3.92% | +3.60% | +1.91% | +0.13% | +3.68% |
| 38 | 43 | base-p27360 | head-p27360 | 4882 | 4883 | +0.02% | -2.63% to +1.95% | -0.29% | +0.24% | +0.13% | +9.25% |
| 39 | 3 | base-p25824 | head-p25824 | 4907 | 4934 | +1.13% | -0.40% to +2.81% | +1.68% | +0.08% | +0.13% | +24.06% |
| 42 | 35 | base-p11488 | head-p11488 | 4947 | 4902 | -2.27% | -6.11% to +0.97% | -2.84% | -1.21% | +0.13% | +12.07% |
| 43 | 18 | base-p5904 | head-p5904 | 4922 | 4973 | +0.57% | -1.74% to +2.69% | +1.18% | -0.26% | +0.13% | -6.30% |
| 46 | 41 | base-p1856 | head-p1856 | 4784 | 4783 | -0.24% | -1.53% to +0.53% | +0.16% | -0.30% | +0.13% | -0.71% |
| 47 | 12 | base-p15536 | head-p15536 | 4773 | 4783 | +0.34% | -3.50% to +1.40% | +0.95% | -0.05% | +0.13% | -8.26% |
| 50 | 39 | base-p17376 | head-p17376 | 4788 | 4967 | +3.72% | +0.41% to +14.08% | +5.80% | +0.87% | +0.13% | +2.79% |
| 51 | 5 | base-p10304 | head-p10304 | 4974 | 4881 | -1.32% | -2.78% to -0.55% | -2.08% | -0.48% | +0.13% | -9.98% |
| 54 | 32 | base-p16304 | head-p16304 | 4854 | 4865 | -0.17% | -1.33% to +2.33% | -0.02% | +0.35% | +0.13% | -1.36% |
| 55 | 23 | base-p26592 | head-p26592 | 4967 | 4821 | -2.68% | -4.11% to -0.96% | -3.72% | -1.07% | +0.13% | -1.08% |
| 58 | 17 | base-p36160 | head-p36160 | 4883 | 4825 | -1.85% | -2.82% to -0.56% | -2.31% | -0.71% | +0.13% | -8.09% |
| 59 | 6 | base-p21008 | head-p21008 | 4950 | 4914 | -0.73% | -3.95% to +1.78% | -0.85% | -0.27% | +0.13% | +7.17% |
| 62 | 10 | base-p30992 | head-p30992 | 4781 | 4872 | +1.28% | -0.42% to +11.65% | +2.06% | +0.09% | +0.13% | +6.30% |
| 63 | 9 | base-p20288 | head-p20288 | 4884 | 4917 | +0.20% | -1.61% to +1.16% | +0.32% | -0.03% | +0.13% | +2.41% |
| 66 | 50 | base-p32528 | head-p32528 | 4767 | 4933 | +3.42% | +2.15% to +5.49% | +5.72% | +0.11% | +0.13% | +9.03% |
| 67 | 28 | base-p6320 | head-p6320 | 4781 | 4885 | +2.40% | +2.05% to +2.67% | +3.86% | -0.17% | +0.13% | -0.80% |
| 70 | 52 | base-p12976 | head-p12976 | 4990 | 4906 | -2.50% | -4.12% to -0.16% | -2.10% | -2.10% | +0.13% | +0.46% |
| 71 | 56 | base-p22960 | head-p22960 | 4873 | 4834 | +0.07% | -1.70% to +0.90% | +0.21% | +0.74% | +0.13% | +31.79% |
| 74 | 55 | base-p12256 | head-p12256 | 4902 | 4894 | +0.81% | -1.05% to +2.74% | +0.94% | -0.04% | +0.13% | -13.39% |
| 75 | 15 | base-p10720 | head-p10720 | 4806 | 5019 | +5.24% | +2.39% to +8.09% | +8.18% | -0.03% | +0.13% | +4.60% |
| 78 | 38 | base-p6672 | head-p6672 | 4930 | 4852 | -1.94% | -4.08% to -1.27% | -2.27% | -1.33% | +0.13% | +9.30% |
| 79 | 51 | base-p2272 | head-p2272 | 4866 | 4945 | +2.02% | -0.06% to +4.48% | +3.22% | -0.21% | +0.13% | +12.02% |
| 82 | 37 | base-p32832 | head-p32832 | 4905 | 4874 | -0.73% | -1.31% to +1.26% | -0.65% | -0.37% | +0.13% | +7.23% |
| 83 | 45 | base-p11840 | head-p11840 | 4953 | 4947 | +0.46% | -1.78% to +2.40% | +0.97% | -1.94% | +0.13% | -0.06% |
| 86 | 42 | base-p12560 | head-p12560 | 4877 | 4729 | -1.48% | -5.75% to -0.03% | -2.96% | +1.16% | +0.13% | +0.82% |
| 87 | 8 | base-p5552 | head-p5552 | 4875 | 4980 | +1.82% | -3.98% to +6.59% | +2.36% | +0.67% | +0.13% | +16.63% |
| 90 | 57 | base-p33600 | head-p33600 | 4931 | 4940 | +0.01% | -1.28% to +1.30% | +0.05% | +0.39% | +0.13% | -8.25% |
| 91 | 19 | base-p16608 | head-p16608 | 4910 | 5022 | +2.06% | -4.09% to +4.79% | +3.36% | -0.25% | +0.13% | -5.18% |
| 94 | 36 | base-p22192 | head-p22192 | 4837 | 4817 | +0.24% | -2.32% to +0.78% | -0.15% | +1.01% | +0.13% | -11.86% |
| 95 | 30 | base-p31760 | head-p31760 | 4826 | 4846 | +0.11% | -2.62% to +1.63% | +0.87% | -1.95% | +0.13% | -2.05% |
| 98 | 31 | base-p1504 | head-p1504 | 4739 | 4895 | +2.76% | +2.53% to +4.33% | +5.64% | -2.14% | +0.13% | -1.03% |
| 99 | 58 | base-p7440 | head-p7440 | 4913 | 4810 | -2.20% | -4.05% to +7.06% | -3.40% | +0.00% | +0.13% | +8.60% |
| 102 | 62 | base-p13328 | head-p13328 | 4958 | 4890 | -1.07% | -3.57% to -0.13% | -1.59% | -0.14% | +0.13% | -1.83% |
| 103 | 11 | base-p736 | head-p736 | 4890 | 4860 | -0.97% | -2.80% to +1.27% | -1.30% | -0.16% | +0.13% | +8.05% |
| 106 | 61 | base-p2624 | head-p2624 | 4908 | 4812 | -1.25% | -4.89% to -0.51% | -2.58% | +0.39% | +0.13% | -8.22% |
| 107 | 22 | base-p15888 | head-p15888 | 4828 | 4869 | +0.01% | -0.96% to +3.97% | -0.01% | +0.67% | +0.13% | +8.78% |
| 110 | 60 | base-p28848 | head-p28848 | 4741 | 4861 | +2.62% | -2.70% to +4.48% | +3.74% | +0.65% | +0.13% | -4.63% |
| 111 | 26 | base-p21776 | head-p21776 | 4917 | 5057 | +3.21% | -0.31% to +5.88% | +3.81% | +1.23% | +0.13% | +6.63% |
| 114 | 46 | base-p22544 | head-p22544 | 4928 | 4887 | -0.84% | -4.90% to +2.90% | -1.38% | +0.13% | +0.13% | -8.56% |
| 115 | 20 | base-p31408 | head-p31408 | 4841 | 4735 | -2.22% | -2.59% to -2.07% | -4.04% | +0.73% | +0.13% | -12.42% |
| 118 | 27 | base-p36576 | head-p36576 | 4833 | 4906 | +1.52% | +1.16% to +3.98% | +2.38% | +0.33% | +0.13% | +11.36% |
| 119 | 49 | base-p17728 | head-p17728 | 4821 | 4878 | +1.94% | -1.09% to +11.80% | +2.63% | +0.75% | +0.13% | -0.05% |
| 122 | 4 | base-p40624 | head-p40624 | 4900 | 4904 | +0.41% | -1.60% to +1.63% | +1.35% | -1.34% | +0.13% | -1.78% |
| 123 | 1 | base-p320 | head-p320 | 4915 | 4894 | -0.22% | -2.55% to +2.21% | +0.29% | -0.02% | +0.13% | +0.35% |

## Code aligned beyond 16 bytes

`base`: 4085 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3781), 0 aligned beyond 16 bytes.

`head`: 4085 input sections in `.text` (by alignment: 1: 167, 4: 94, 8: 43, 16: 3781), 0 aligned beyond 16 bytes.

Neither side has such a section: no second pad, and every placement passed the shuffled order's check: its side's functions after its pad, each at its unpadded address modulo its step, in an order other than the unshuffled one.

