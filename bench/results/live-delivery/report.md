# live-delivery

Measured commit: `2c95a9b3685aabba3949a72c9735b6ed451403a6`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-20T04:58:42Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 24.0 | 24.2 | 25.6 | 240/240 | 53.4 | 9.3 |
| aspnet | passed (2/2) | complete | 29.1 | 25.8 | 25.2 | 240/240 | 274.3 | 38.3 |
| express | passed (2/2) | complete | 35.8 | 30.8 | 32.9 | 240/240 | 90.4 | 33.2 |
| phoenix | passed (2/2) | complete | 26.0 | 35.0 | 28.1 | 240/240 | 248.7 | 122.2 |
| rails | passed (2/2) | complete | 42.4 | 44.6 | 49.1 | 240/240 | 323.4 | 98.3 |
| gin | passed (2/2) | complete | 35.8 | 33.5 | 35.8 | 240/240 | 69.8 | 7.0 |
| drogon | passed (2/2) | complete | 35.9 | 22.1 | 33.1 | 240/240 | 82.0 | 13.8 |
| leptos | passed (2/2) | complete | 35.5 | 29.3 | 32.2 | 240/240 | 56.5 | 10.2 |
