# client-heavy

Measured commit: `cf73f7e97ea5b6db7e1920d72078097a2766fd7f`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz`, architecture: `x86_64`

Started (UTC): 2026-12-24T05:02:33Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 39.8 [36.9–46.1] | 58.7 [56.8–61.4] |
| react | passed | 3/3 | 45.0 [42.4–45.8] | 65.3 [62.9–66.7] |
| vue | passed | 3/3 | 67.6 [39.6–68.7] | 106.8 [106.7–113.9] |
| solid | passed | 3/3 | 51.0 [47.1–65.7] | 59.3 [57.8–63.6] |
| svelte | passed | 3/3 | 55.4 [53.9–56.8] | 65.0 [60.3–68.1] |
| remix | passed | 3/3 | 69.2 [68.6–72.3] | 123.3 [122.5–123.8] |
