# client-heavy

Measured commit: `628589f58692aac2adc852d936971096613b262e`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-11T04:00:53Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 50.6 [27.8–51.8] | 59.2 [58.8–60.9] |
| react | passed | 3/3 | 39.7 [36.5–42.4] | 67.0 [66.5–68.5] |
| vue | passed | 3/3 | 57.9 [54.0–59.7] | 112.4 [112.3–115.0] |
| solid | passed | 3/3 | 55.2 [53.2–56.9] | 63.3 [63.3–65.0] |
| svelte | passed | 3/3 | 59.4 [44.1–60.1] | 65.0 [64.7–65.4] |
| remix | passed | 3/3 | 60.6 [47.4–76.5] | 136.0 [131.8–136.3] |
