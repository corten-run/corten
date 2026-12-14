# recoverable-live

Measured commit: `ff4964e8ce990da456b160335dc1ded5d2704350`

Host: `c-8` (sfo2), CPU: `unknown`, architecture: `unknown`

Started (UTC): 2026-12-14T04:57:47Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. The recovery journeys are pass/fail within their 10-second bound; how long each app took is not compared, because the apps reconnect by different mechanisms.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 30.7 | 28.2 | 28.8 | 240/240 | 54.3 | 9.5 |
| phoenix | passed (6/6) | complete | 33.9 | 38.8 | 29.7 | 240/240 | 246.0 | 133.6 |
| rails | passed (6/6) | complete | 48.0 | 53.1 | 51.7 | 240/240 | 285.3 | 105.1 |
| laravel | passed (6/6) | complete | 53.9 | 449.3 | 1368.3 | 240/240 | 3846.6 | 176.0 |
| aspnet | passed (6/6) | complete | 26.2 | 22.1 | 25.0 | 240/240 | 200.3 | 43.9 |
| leptos | passed (6/6) | complete | 28.3 | 28.0 | 28.5 | 240/240 | 51.4 | 10.1 |
| topcoat | passed (6/6) | complete | 24.2 | 28.4 | 32.7 | 240/240 | 113.5 | 10.8 |
