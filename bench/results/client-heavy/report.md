# client-heavy

Measured commit: `c996d50ee7c0e63e1b0500f2c9967fac0bd16b9d`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2027-01-01T05:08:39Z

Runner exit: 0

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 33.9 [32.0–38.7] | 61.5 [61.2–61.8] |
| react | passed | 3/3 | 44.0 [35.1–45.1] | 71.5 [71.3–77.3] |
| vue | passed | 3/3 | 57.1 [56.7–79.7] | 131.8 [124.4–132.3] |
| solid | passed | 3/3 | 50.5 [44.7–62.6] | 64.3 [64.1–66.5] |
| svelte | passed | 3/3 | 45.7 [45.3–68.3] | 71.4 [68.0–80.7] |
| remix | passed | 3/3 | 56.2 [53.7–65.4] | 173.0 [172.7–177.4] |
