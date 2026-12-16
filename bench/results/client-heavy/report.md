# client-heavy

Measured commit: `0406f3a290b09f719f75d88473f1574206e3f3ed`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-15T04:58:37Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 45.6 [40.4–49.3] | 62.7 [62.6–63.7] |
| react | passed | 3/3 | 48.1 [41.0–51.8] | 75.5 [73.9–80.9] |
| vue | passed | 3/3 | 61.1 [53.3–67.7] | 129.7 [127.6–138.9] |
| solid | passed | 3/3 | 56.2 [47.7–58.5] | 66.6 [65.6–70.7] |
| svelte | passed | 3/3 | 65.9 [64.8–70.8] | 68.9 [68.5–71.0] |
| remix | passed | 3/3 | 68.9 [53.7–78.6] | 168.2 [159.9–169.8] |
