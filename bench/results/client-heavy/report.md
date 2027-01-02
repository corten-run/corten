# client-heavy

Measured commit: `60ecb29397a446f84837365905506401400633c6`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2027-01-02T05:07:29Z

Runner exit: 0

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 30.4 [29.7–30.6] | 61.5 [60.3–66.0] |
| react | passed | 3/3 | 43.1 [42.0–49.2] | 69.7 [69.3–70.6] |
| vue | passed | 3/3 | 49.3 [44.3–77.2] | 122.6 [118.7–125.9] |
| solid | passed | 3/3 | 55.9 [49.2–62.3] | 63.2 [63.0–63.6] |
| svelte | passed | 3/3 | 47.6 [38.6–50.6] | 67.6 [67.5–68.0] |
| remix | passed | 3/3 | 51.6 [51.0–69.6] | 171.1 [170.0–171.4] |
