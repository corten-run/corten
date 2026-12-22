# recoverable-live

Measured commit: `bc3997308abcc15c3f71d0b6d03ec332fd167975`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-22T05:02:21Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. The recovery journeys are pass/fail within their 10-second bound; how long each app took is not compared, because the apps reconnect by different mechanisms.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 33.6 | 31.2 | 33.0 | 240/240 | 47.5 | 5.2 |
| phoenix | passed (6/6) | complete | 38.8 | 29.3 | 37.1 | 240/240 | 216.0 | 126.1 |
| rails | passed (6/6) | complete | 48.3 | 40.7 | 46.0 | 240/240 | 341.5 | 103.5 |
| laravel | passed (6/6) | complete | 46.9 | 1415.1 | 1263.3 | 240/240 | 3413.5 | 175.1 |
| aspnet | passed (6/6) | complete | 24.7 | 32.0 | 31.7 | 240/240 | 152.7 | 44.6 |
| leptos | passed (6/6) | complete | 36.1 | 22.0 | 22.4 | 240/240 | 50.6 | 9.9 |
| topcoat | passed (6/6) | complete | 30.0 | 31.5 | 37.9 | 240/240 | 123.8 | 10.8 |
