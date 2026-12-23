# client-heavy

Measured commit: `c301b6a4fc3d8f31e0a6b67a14cea1082c1939a4`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz`, architecture: `x86_64`

Started (UTC): 2026-12-23T05:03:02Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 32.1 [30.6–36.5] | 52.6 [52.3–53.4] |
| react | passed | 3/3 | 40.3 [34.5–45.4] | 62.6 [61.0–66.3] |
| vue | passed | 3/3 | 44.3 [41.2–50.2] | 101.0 [100.1–102.8] |
| solid | passed | 3/3 | 52.3 [50.4–59.3] | 54.2 [54.1–55.4] |
| svelte | passed | 3/3 | 45.0 [38.7–60.3] | 58.2 [58.0–59.5] |
| remix | passed | 3/3 | 50.9 [47.6–53.5] | 120.4 [119.4–125.4] |
