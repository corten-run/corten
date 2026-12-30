# client-heavy

Measured commit: `60b9ea013ff8eb736268950fcb4b6776ce5aeced`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz`, architecture: `x86_64`

Started (UTC): 2026-12-30T05:03:01Z

Runner exit: 0

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 36.9 [33.9–37.6] | 52.5 [52.2–54.0] |
| react | passed | 3/3 | 42.6 [35.1–46.2] | 61.2 [61.1–65.0] |
| vue | passed | 3/3 | 46.2 [44.9–49.8] | 100.4 [99.8–101.5] |
| solid | passed | 3/3 | 32.4 [31.4–47.6] | 54.8 [53.8–56.3] |
| svelte | passed | 3/3 | 36.7 [32.3–47.3] | 58.7 [58.1–63.9] |
| remix | passed | 3/3 | 66.8 [48.4–67.5] | 138.3 [132.9–142.0] |
