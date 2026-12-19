# client-heavy

Measured commit: `3fcc18ca9f05d099a29765d46a103525d363bdcf`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-19T05:05:57Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 40.7 [26.9–41.2] | 61.9 [59.3–66.3] |
| react | passed | 3/3 | 47.7 [45.5–51.3] | 71.4 [70.7–78.0] |
| vue | passed | 3/3 | 54.4 [47.0–55.6] | 124.3 [122.7–127.2] |
| solid | passed | 3/3 | 52.1 [50.9–57.7] | 65.8 [65.1–66.9] |
| svelte | passed | 3/3 | 59.0 [50.7–67.6] | 74.5 [65.6–74.8] |
| remix | passed | 3/3 | 57.5 [53.0–58.9] | 160.0 [157.2–163.0] |
