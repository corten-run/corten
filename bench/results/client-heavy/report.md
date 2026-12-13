# client-heavy

Measured commit: `d3053ab76bf9c493b4275f8283052487fa230dbf`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-12T05:00:19Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 55.7 [49.2–56.0] | 71.0 [68.8–72.9] |
| react | passed | 3/3 | 40.7 [40.2–54.2] | 79.3 [77.8–80.9] |
| vue | passed | 3/3 | 55.1 [54.1–60.5] | 138.8 [132.5–142.8] |
| solid | passed | 3/3 | 55.2 [45.8–70.8] | 74.0 [73.1–81.7] |
| svelte | passed | 3/3 | 68.1 [65.0–70.3] | 75.5 [75.4–83.3] |
| remix | passed | 3/3 | 78.1 [66.5–84.0] | 173.7 [171.7–189.5] |
