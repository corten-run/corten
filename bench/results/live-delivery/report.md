# live-delivery

Measured commit: `bc3997308abcc15c3f71d0b6d03ec332fd167975`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-22T05:02:26Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 35.9 | 22.5 | 35.5 | 240/240 | 50.7 | 9.3 |
| aspnet | passed (2/2) | complete | 31.2 | 25.9 | 37.2 | 240/240 | 218.2 | 39.2 |
| express | passed (2/2) | complete | 23.7 | 23.6 | 36.2 | 240/240 | 87.9 | 32.0 |
| phoenix | passed (2/2) | complete | 26.5 | 39.0 | 35.3 | 240/240 | 221.1 | 123.4 |
| rails | passed (2/2) | complete | 43.0 | 49.6 | 51.2 | 240/240 | 346.4 | 98.7 |
| gin | passed (2/2) | complete | 21.9 | 23.7 | 35.8 | 240/240 | 63.0 | 7.4 |
| drogon | passed (2/2) | complete | 34.9 | 33.9 | 35.0 | 240/240 | 66.1 | 13.6 |
| leptos | passed (2/2) | complete | 24.7 | 33.9 | 22.2 | 240/240 | 49.8 | 10.2 |
