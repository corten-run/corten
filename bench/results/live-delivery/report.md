# live-delivery

Measured commit: `ac299f4fc886d8e12647da8fa54fef367fa46f9d`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-11T13:28:05Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 27.2 | 29.8 | 23.9 | 240/240 | 50.7 | 9.2 |
| aspnet | passed (2/2) | complete | 23.3 | 28.1 | 27.0 | 240/240 | 206.6 | 45.9 |
| express | passed (2/2) | complete | 31.5 | 36.0 | 28.2 | 240/240 | 84.8 | 26.4 |
| phoenix | passed (2/2) | complete | 29.4 | 38.8 | 26.4 | 240/240 | 215.0 | 130.6 |
| rails | passed (2/2) | complete | 46.2 | 48.1 | 42.5 | 240/240 | 281.8 | 98.4 |
| gin | passed (2/2) | complete | 36.0 | 35.5 | 22.6 | 240/240 | 63.8 | 7.1 |
| drogon | passed (2/2) | complete | 25.8 | 24.1 | 34.6 | 240/240 | 63.1 | 14.0 |
| leptos | passed (2/2) | complete | 28.2 | 25.5 | 33.3 | 240/240 | 52.2 | 9.7 |
