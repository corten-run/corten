# recoverable-live

Measured commit: `3fcc18ca9f05d099a29765d46a103525d363bdcf`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz`, architecture: `x86_64`

Started (UTC): 2026-12-19T05:05:49Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. The recovery journeys are pass/fail within their 10-second bound; how long each app took is not compared, because the apps reconnect by different mechanisms.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 23.8 | 32.2 | 24.4 | 240/240 | 43.0 | 4.6 |
| phoenix | passed (6/6) | complete | 30.0 | 32.6 | 30.2 | 240/240 | 214.3 | 137.1 |
| rails | passed (6/6) | complete | 42.4 | 40.0 | 52.7 | 240/240 | 289.2 | 106.3 |
| laravel | passed (6/6) | complete | 38.4 | 353.4 | 736.4 | 240/240 | 2768.6 | 171.7 |
| aspnet | passed (6/6) | complete | 30.8 | 34.1 | 35.8 | 240/240 | 143.8 | 46.7 |
| leptos | passed (6/6) | complete | 26.5 | 26.6 | 30.9 | 240/240 | 45.6 | 8.1 |
| topcoat | passed (6/6) | complete | 35.0 | 23.1 | 31.6 | 240/240 | 101.4 | 10.5 |
