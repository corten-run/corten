# live-delivery

Measured commit: `12de6b2574ff49873b0ce25ebfdee0931e84972d`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-13T05:03:54Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 26.5 | 28.8 | 27.5 | 240/240 | 53.9 | 9.2 |
| aspnet | passed (2/2) | complete | 32.1 | 25.9 | 36.8 | 240/240 | 279.3 | 45.1 |
| express | passed (2/2) | complete | 34.1 | 26.6 | 34.8 | 240/240 | 90.0 | 28.5 |
| phoenix | passed (2/2) | complete | 31.1 | 38.8 | 35.6 | 240/240 | 253.0 | 123.4 |
| rails | passed (2/2) | complete | 52.6 | 48.8 | 54.1 | 240/240 | 328.4 | 97.8 |
| gin | passed (2/2) | complete | 33.3 | 28.6 | 26.6 | 240/240 | 70.4 | 7.4 |
| drogon | passed (2/2) | complete | 29.3 | 31.3 | 33.6 | 240/240 | 76.4 | 13.7 |
| leptos | passed (2/2) | complete | 29.9 | 34.4 | 22.7 | 240/240 | 55.1 | 9.9 |
