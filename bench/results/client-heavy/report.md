# client-heavy

Measured commit: `57a2267bc72621e51dc2961a495634b5de2e269b`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz`, architecture: `x86_64`

Started (UTC): 2026-12-17T04:59:30Z

Runner exit: 2

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Exit 2 is the normal diagnostic exit here. Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval. The saved result does not establish ranking eligibility. The saved result is not ready for load.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 29.0 [27.4–48.0] | 54.2 [51.6–55.6] |
| react | passed | 3/3 | 35.4 [33.8–38.9] | 62.0 [60.0–62.8] |
| vue | passed | 3/3 | 48.9 [37.4–52.9] | 103.1 [101.9–104.2] |
| solid | passed | 3/3 | 49.5 [37.7–51.6] | 53.6 [53.4–54.2] |
| svelte | passed | 3/3 | 37.9 [30.9–45.5] | 57.8 [57.4–59.6] |
| remix | passed | 3/3 | 40.6 [40.3–56.6] | 120.6 [119.8–121.8] |
