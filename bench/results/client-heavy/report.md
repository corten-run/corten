# client-heavy

Measured commit: `ff4964e8ce990da456b160335dc1ded5d2704350`

Host: `c-8` (sfo2), CPU: `unknown`, architecture: `unknown`

Started (UTC): 2026-12-14T04:57:28Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 49.5 [32.1–55.7] | 64.9 [63.8–65.9] |
| react | passed | 3/3 | 42.7 [40.8–44.5] | 72.2 [69.6–76.4] |
| vue | passed | 3/3 | 52.9 [50.5–56.6] | 125.8 [122.8–126.5] |
| solid | passed | 3/3 | 56.1 [43.1–57.8] | 67.9 [67.8–68.6] |
| svelte | passed | 3/3 | 61.3 [58.6–61.8] | 69.3 [68.4–69.6] |
| remix | passed | 3/3 | 78.1 [76.6–80.0] | 155.3 [153.4–159.6] |
