# recoverable-live

Measured commit: `34825cb7196f4c886d426909c1ec77b7bf6dce64`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-21T05:05:00Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. The recovery journeys are pass/fail within their 10-second bound; how long each app took is not compared, because the apps reconnect by different mechanisms.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 23.2 | 27.8 | 27.9 | 240/240 | 53.6 | 7.4 |
| phoenix | passed (6/6) | complete | 31.5 | 32.8 | 34.3 | 240/240 | 260.0 | 125.5 |
| rails | passed (6/6) | complete | 52.4 | 53.4 | 46.1 | 240/240 | 329.5 | 105.2 |
| laravel | passed (6/6) | complete | 43.8 | 989.5 | 1662.6 | 240/240 | 4531.8 | 174.3 |
| aspnet | passed (6/6) | complete | 36.6 | 28.0 | 36.7 | 240/240 | 230.6 | 44.8 |
| leptos | passed (6/6) | complete | 31.5 | 27.4 | 28.2 | 240/240 | 53.4 | 10.6 |
| topcoat | passed (6/6) | complete | 37.8 | 24.9 | 29.0 | 240/240 | 133.1 | 10.5 |
