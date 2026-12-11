# client-heavy

Measured commit: `ac299f4fc886d8e12647da8fa54fef367fa46f9d`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-11T13:28:22Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 29.2 [28.4–53.0] | 69.2 [68.7–70.0] |
| react | passed | 3/3 | 45.5 [39.0–48.9] | 80.9 [79.2–82.3] |
| vue | passed | 3/3 | 51.3 [50.1–52.2] | 139.2 [130.7–139.4] |
| solid | passed | 3/3 | 46.7 [45.6–57.2] | 72.9 [71.1–73.9] |
| svelte | passed | 3/3 | 67.0 [48.4–74.8] | 79.4 [75.4–79.8] |
| remix | passed | 3/3 | 79.4 [66.0–79.4] | 172.6 [164.6–175.1] |
