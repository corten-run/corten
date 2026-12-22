# client-heavy

Measured commit: `bc3997308abcc15c3f71d0b6d03ec332fd167975`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-22T05:02:38Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 42.5 [29.9–43.6] | 66.0 [65.2–72.3] |
| react | passed | 3/3 | 46.6 [45.6–47.0] | 78.4 [75.6–84.2] |
| vue | passed | 3/3 | 62.9 [47.9–63.3] | 136.4 [132.5–136.7] |
| solid | passed | 3/3 | 64.4 [54.9–65.2] | 70.7 [67.9–74.7] |
| svelte | passed | 3/3 | 67.1 [62.1–67.7] | 77.5 [76.6–78.5] |
| remix | passed | 3/3 | 72.2 [71.4–87.7] | 165.1 [163.4–168.8] |
