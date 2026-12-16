# recoverable-live

Measured commit: `e3a8dd0ebe4c18326dcdb1b15537d0cec1dd46f6`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-16T05:02:51Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. The recovery journeys are pass/fail within their 10-second bound; how long each app took is not compared, because the apps reconnect by different mechanisms.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 31.2 | 25.1 | 26.6 | 240/240 | 49.5 | 3.6 |
| phoenix | passed (6/6) | complete | 29.5 | 34.9 | 33.2 | 240/240 | 230.6 | 125.2 |
| rails | passed (6/6) | complete | 51.3 | 40.3 | 49.4 | 240/240 | 280.6 | 104.5 |
| laravel | passed (6/6) | complete | 43.8 | 293.8 | 1022.8 | 240/240 | 3881.6 | 177.2 |
| aspnet | passed (6/6) | complete | 36.4 | 23.0 | 35.8 | 240/240 | 147.0 | 44.6 |
| leptos | passed (6/6) | complete | 33.0 | 35.7 | 34.8 | 240/240 | 50.5 | 10.2 |
| topcoat | passed (6/6) | complete | 25.2 | 28.9 | 26.7 | 240/240 | 112.8 | 19.9 |
