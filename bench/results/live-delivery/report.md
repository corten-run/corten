# live-delivery

Measured commit: `d3053ab76bf9c493b4275f8283052487fa230dbf`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-12T04:59:56Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 28.3 | 28.9 | 28.0 | 240/240 | 54.3 | 9.3 |
| aspnet | passed (2/2) | complete | 32.4 | 33.1 | 33.0 | 240/240 | 619.2 | 45.0 |
| express | passed (2/2) | complete | 34.5 | 30.5 | 27.9 | 240/240 | 87.8 | 25.5 |
| phoenix | passed (2/2) | complete | 27.1 | 30.1 | 32.8 | 240/240 | 258.8 | 121.2 |
| rails | passed (2/2) | complete | 52.6 | 42.8 | 41.5 | 240/240 | 308.8 | 101.6 |
| gin | passed (2/2) | complete | 26.6 | 29.1 | 35.0 | 240/240 | 72.4 | 6.9 |
| drogon | passed (2/2) | complete | 33.4 | 32.1 | 28.0 | 240/240 | 79.5 | 13.9 |
| leptos | passed (2/2) | complete | 36.0 | 36.4 | 29.1 | 240/240 | 54.6 | 7.9 |
