# recoverable-live

Measured commit: `57a2267bc72621e51dc2961a495634b5de2e269b`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8358 CPU @ 2.60GHz`, architecture: `x86_64`

Started (UTC): 2026-12-17T04:59:31Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. The recovery journeys are pass/fail within their 10-second bound; how long each app took is not compared, because the apps reconnect by different mechanisms.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 36.0 | 35.8 | 22.6 | 240/240 | 45.3 | 5.0 |
| phoenix | passed (6/6) | complete | 37.8 | 31.2 | 27.5 | 240/240 | 230.5 | 123.3 |
| rails | passed (6/6) | complete | 52.0 | 39.7 | 46.4 | 240/240 | 303.2 | 107.2 |
| laravel | passed (6/6) | complete | 47.9 | 543.8 | 728.6 | 240/240 | 2954.0 | 173.8 |
| aspnet | passed (6/6) | complete | 26.0 | 30.3 | 24.4 | 240/240 | 401.1 | 47.5 |
| leptos | passed (6/6) | complete | 26.3 | 27.2 | 31.6 | 240/240 | 46.2 | 8.2 |
| topcoat | passed (6/6) | complete | 29.8 | 34.6 | 29.0 | 240/240 | 106.5 | 10.8 |
