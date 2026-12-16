# client-heavy

Measured commit: `e3a8dd0ebe4c18326dcdb1b15537d0cec1dd46f6`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz`, architecture: `x86_64`

Started (UTC): 2026-12-16T05:02:39Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 33.6 [27.1–53.8] | 53.7 [53.7–54.4] |
| react | passed | 3/3 | 46.1 [45.1–46.6] | 63.0 [61.6–64.2] |
| vue | passed | 3/3 | 49.3 [48.6–50.1] | 104.2 [103.2–108.9] |
| solid | passed | 3/3 | 48.7 [46.2–49.8] | 58.7 [55.9–66.3] |
| svelte | passed | 3/3 | 52.3 [50.1–55.2] | 59.4 [58.2–61.0] |
| remix | passed | 3/3 | 53.8 [51.0–55.0] | 124.2 [122.7–124.3] |
