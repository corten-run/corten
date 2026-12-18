# recoverable-live

Measured commit: `f357a37284313b0172a3bbf9cb13e8a58453e564`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-18T05:04:06Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. The recovery journeys are pass/fail within their 10-second bound; how long each app took is not compared, because the apps reconnect by different mechanisms.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 29.1 | 31.1 | 28.7 | 240/240 | 50.7 | 5.4 |
| phoenix | passed (6/6) | complete | 26.3 | 36.6 | 34.1 | 240/240 | 247.0 | 126.2 |
| rails | passed (6/6) | complete | 46.7 | 40.4 | 52.5 | 240/240 | 346.3 | 106.1 |
| laravel | passed (6/6) | complete | 48.9 | 1612.8 | 1199.4 | 240/240 | 4246.9 | 175.1 |
| aspnet | passed (6/6) | complete | 33.5 | 33.4 | 32.7 | 240/240 | 161.8 | 43.9 |
| leptos | passed (6/6) | complete | 33.0 | 34.2 | 30.1 | 240/240 | 55.5 | 7.7 |
| topcoat | passed (6/6) | complete | 36.6 | 38.4 | 30.9 | 240/240 | 118.0 | 19.8 |
