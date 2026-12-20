# client-heavy

Measured commit: `2c95a9b3685aabba3949a72c9735b6ed451403a6`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz`, architecture: `x86_64`

Started (UTC): 2026-12-20T04:58:30Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 34.4 [28.4–44.9] | 50.5 [50.2–51.3] |
| react | passed | 3/3 | 34.1 [33.2–45.8] | 59.3 [58.8–59.9] |
| vue | passed | 3/3 | 38.0 [35.6–49.0] | 101.2 [99.7–105.9] |
| solid | passed | 3/3 | 54.0 [31.5–54.3] | 53.7 [52.0–54.3] |
| svelte | passed | 3/3 | 38.6 [32.9–55.2] | 57.0 [56.7–58.1] |
| remix | passed | 3/3 | 55.8 [54.7–56.4] | 121.8 [117.9–129.3] |
