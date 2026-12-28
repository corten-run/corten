# client-heavy

Measured commit: `ae83e0cf9bac878fae940332af46a656dd40e5f3`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-28T04:57:59Z

Runner exit: 0

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 39.9 [36.3–42.0] | 57.1 [54.3–61.8] |
| react | passed | 3/3 | 46.4 [32.7–49.0] | 64.5 [63.4–68.4] |
| vue | passed | 3/3 | 50.3 [44.2–51.9] | 111.8 [109.8–123.2] |
| solid | passed | 3/3 | 58.1 [54.0–59.1] | 58.0 [56.9–61.9] |
| svelte | passed | 3/3 | 38.8 [36.9–49.8] | 66.2 [64.5–67.7] |
| remix | passed | 3/3 | 54.8 [54.7–55.6] | 163.2 [156.8–165.5] |
