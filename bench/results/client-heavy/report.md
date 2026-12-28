# client-heavy

Measured commit: `e07cb29764576749a0e23cf15d4a31f9ced1733d`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-27T05:02:01Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 33.0 [30.2–37.6] | 58.1 [57.5–58.6] |
| react | passed | 3/3 | 48.7 [40.3–49.4] | 67.6 [66.5–67.7] |
| vue | passed | 3/3 | 42.8 [40.0–58.0] | 117.0 [113.9–117.5] |
| solid | passed | 3/3 | 42.5 [41.1–55.7] | 60.4 [58.5–62.0] |
| svelte | passed | 3/3 | 43.9 [40.3–53.4] | 64.7 [63.9–64.9] |
| remix | passed | 3/3 | 61.1 [55.4–74.2] | 165.1 [160.5–172.3] |
