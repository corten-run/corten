# live-delivery

Measured commit: `0406f3a290b09f719f75d88473f1574206e3f3ed`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-15T04:58:31Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 23.2 | 23.3 | 22.7 | 240/240 | 52.9 | 6.5 |
| aspnet | passed (2/2) | complete | 23.3 | 25.1 | 32.5 | 240/240 | 373.7 | 40.2 |
| express | passed (2/2) | complete | 32.3 | 36.1 | 22.6 | 240/240 | 85.0 | 31.9 |
| phoenix | passed (2/2) | complete | 38.6 | 32.7 | 35.1 | 240/240 | 245.5 | 128.5 |
| rails | passed (2/2) | complete | 54.5 | 49.4 | 46.0 | 240/240 | 306.6 | 98.6 |
| gin | passed (2/2) | complete | 26.2 | 29.9 | 21.5 | 240/240 | 70.1 | 7.3 |
| drogon | passed (2/2) | complete | 31.8 | 33.4 | 23.3 | 240/240 | 75.3 | 14.1 |
| leptos | passed (2/2) | complete | 32.8 | 28.1 | 22.7 | 240/240 | 52.7 | 9.9 |
