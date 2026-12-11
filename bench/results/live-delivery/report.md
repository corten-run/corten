# live-delivery

Measured commit: `7a048b8688dbedbceaffc1f7074088f6e89b8bb1`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-11T04:21:28Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 33.4 | 26.6 | 27.0 | 240/240 | 44.6 | 5.2 |
| aspnet | passed (2/2) | complete | 33.2 | 28.8 | 36.4 | 240/240 | 280.7 | 39.6 |
| express | passed (2/2) | complete | 28.0 | 32.4 | 27.3 | 240/240 | 79.9 | 25.2 |
| phoenix | passed (2/2) | complete | 30.7 | 25.6 | 39.0 | 240/240 | 225.8 | 122.6 |
| rails | passed (2/2) | complete | 45.1 | 45.9 | 47.9 | 240/240 | 254.2 | 98.4 |
| gin | passed (2/2) | complete | 35.5 | 35.7 | 22.6 | 240/240 | 61.3 | 7.0 |
| drogon | passed (2/2) | complete | 28.6 | 28.4 | 20.5 | 240/240 | 60.2 | 16.1 |
| leptos | passed (2/2) | complete | 28.0 | 30.4 | 31.3 | 240/240 | 46.5 | 6.7 |
