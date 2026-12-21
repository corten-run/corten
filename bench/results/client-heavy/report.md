# client-heavy

Measured commit: `34825cb7196f4c886d426909c1ec77b7bf6dce64`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz`, architecture: `x86_64`

Started (UTC): 2026-12-21T05:04:42Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 39.8 [39.5–42.8] | 54.2 [53.8–57.1] |
| react | passed | 3/3 | 44.5 [41.6–48.0] | 62.2 [61.9–67.2] |
| vue | passed | 3/3 | 46.3 [45.3–58.9] | 104.3 [104.0–109.3] |
| solid | passed | 3/3 | 49.5 [44.3–51.8] | 54.9 [54.4–55.1] |
| svelte | passed | 3/3 | 64.9 [59.2–65.9] | 60.6 [59.3–61.2] |
| remix | passed | 3/3 | 52.9 [49.6–59.3] | 125.9 [121.0–135.0] |
