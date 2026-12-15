# recoverable-live

Measured commit: `0406f3a290b09f719f75d88473f1574206e3f3ed`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-15T04:59:16Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. The recovery journeys are pass/fail within their 10-second bound; how long each app took is not compared, because the apps reconnect by different mechanisms.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 29.7 | 22.6 | 25.4 | 240/240 | 59.9 | 7.1 |
| phoenix | passed (6/6) | complete | 29.5 | 28.0 | 39.3 | 240/240 | 271.4 | 124.7 |
| rails | passed (6/6) | complete | 54.9 | 55.4 | 57.5 | 240/240 | 383.5 | 105.5 |
| laravel | passed (6/6) | complete | 53.4 | 879.7 | 2014.4 | 240/240 | 4815.7 | 175.5 |
| aspnet | passed (6/6) | complete | 25.6 | 36.6 | 31.1 | 240/240 | 228.9 | 44.5 |
| leptos | passed (6/6) | complete | 27.2 | 24.2 | 22.6 | 240/240 | 54.8 | 10.5 |
| topcoat | passed (6/6) | complete | 27.0 | 36.1 | 31.9 | 240/240 | 128.7 | 20.0 |
