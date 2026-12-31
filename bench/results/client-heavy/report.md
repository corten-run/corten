# client-heavy

Measured commit: `28736569ef7941a16c988f1ffb4d305e9f6eb458`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-31T05:02:35Z

Runner exit: 0

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 38.2 [30.9–48.2] | 66.2 [64.9–67.5] |
| react | passed | 3/3 | 45.8 [44.4–50.0] | 74.1 [73.4–74.2] |
| vue | passed | 3/3 | 73.2 [57.2–74.7] | 130.6 [127.4–140.2] |
| solid | passed | 3/3 | 63.1 [59.7–68.0] | 67.0 [65.1–70.9] |
| svelte | passed | 3/3 | 59.0 [41.0–62.5] | 70.5 [68.8–73.4] |
| remix | passed | 3/3 | 53.3 [52.2–78.3] | 175.4 [174.9–188.8] |
