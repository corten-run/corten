# client-heavy

Measured commit: `12de6b2574ff49873b0ce25ebfdee0931e84972d`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-13T05:03:26Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 41.0 [27.0–48.2] | 57.8 [56.5–58.8] |
| react | passed | 3/3 | 42.1 [41.9–44.2] | 65.5 [65.0–65.7] |
| vue | passed | 3/3 | 44.4 [42.4–55.2] | 108.1 [108.0–108.6] |
| solid | passed | 3/3 | 56.6 [45.3–62.8] | 60.2 [59.8–61.8] |
| svelte | passed | 3/3 | 63.9 [61.0–64.3] | 62.4 [61.6–63.5] |
| remix | passed | 3/3 | 49.2 [46.5–53.8] | 129.7 [129.5–130.2] |
