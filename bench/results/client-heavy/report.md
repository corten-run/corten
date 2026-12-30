# client-heavy

Measured commit: `624716246774c24120480134d0a3080a0d399079`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-29T05:05:21Z

Runner exit: 0

Comparison profile: `client-heavy-comparison-v1` (100 initial rows; 1000-row create). Figures are median [min–max] of the recorded passing samples. Mount-ready and action elapsed time are browser-observed; the bracket is a spread, not a confidence interval.

| Adapter | Functional result | Passing samples | Mount-ready (ms) | Create 1000 rows (ms) |
|---|---|---|---|---|
| corten | passed | 3/3 | 43.1 [26.5–50.8] | 67.5 [66.9–67.8] |
| react | passed | 3/3 | 48.6 [48.2–51.2] | 75.3 [75.1–77.6] |
| vue | passed | 3/3 | 63.3 [56.1–74.0] | 128.0 [127.4–130.7] |
| solid | passed | 3/3 | 58.2 [37.2–70.8] | 70.2 [65.9–70.3] |
| svelte | passed | 3/3 | 50.9 [43.1–55.9] | 75.8 [74.4–79.0] |
| remix | passed | 3/3 | 59.4 [53.7–59.8] | 176.0 [175.9–178.6] |
