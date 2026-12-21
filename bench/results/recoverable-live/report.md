# recoverable-live

Measured commit: `2c95a9b3685aabba3949a72c9735b6ed451403a6`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-20T04:58:59Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. The recovery journeys are pass/fail within their 10-second bound; how long each app took is not compared, because the apps reconnect by different mechanisms.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 35.6 | 29.0 | 36.3 | 240/240 | 49.0 | 4.3 |
| phoenix | passed (6/6) | complete | 31.6 | 35.3 | 33.2 | 240/240 | 254.9 | 125.9 |
| rails | passed (6/6) | complete | 51.2 | 45.0 | 49.0 | 240/240 | 310.8 | 104.7 |
| laravel | passed (6/6) | complete | 46.4 | 940.7 | 2078.7 | 240/240 | 4089.7 | 174.1 |
| aspnet | passed (6/6) | complete | 25.1 | 28.1 | 21.7 | 240/240 | 218.8 | 45.3 |
| leptos | passed (6/6) | complete | 31.0 | 36.3 | 36.6 | 240/240 | 53.1 | 10.2 |
| topcoat | passed (6/6) | complete | 38.0 | 24.6 | 30.5 | 240/240 | 127.4 | 10.0 |
