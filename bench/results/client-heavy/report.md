# client-heavy

Measured commit: `f357a37284313b0172a3bbf9cb13e8a58453e564`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-18T05:03:45Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 36.6 [35.1–50.6] | 57.1 [55.6–66.7] |
| react | passed | 3/3 | 36.4 [33.2–47.8] | 65.4 [63.9–69.1] |
| vue | passed | 3/3 | 52.3 [38.8–55.5] | 118.5 [117.6–120.5] |
| solid | passed | 3/3 | 52.1 [38.1–57.7] | 59.1 [57.8–62.2] |
| svelte | passed | 3/3 | 59.3 [55.7–65.9] | 62.2 [61.0–65.1] |
| remix | passed | 3/3 | 57.2 [55.6–86.3] | 148.5 [147.0–148.7] |
