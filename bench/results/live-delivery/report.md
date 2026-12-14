# live-delivery

Measured commit: `ff4964e8ce990da456b160335dc1ded5d2704350`

Host: `c-8` (sfo2), CPU: `unknown`, architecture: `unknown`

Started (UTC): 2026-12-14T04:57:53Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 26.2 | 27.4 | 32.8 | 240/240 | 54.7 | 5.2 |
| aspnet | passed (2/2) | complete | 23.7 | 28.2 | 28.3 | 240/240 | 294.7 | 44.9 |
| express | passed (2/2) | complete | 24.0 | 27.0 | 23.5 | 240/240 | 79.8 | 26.9 |
| phoenix | passed (2/2) | complete | 25.3 | 25.3 | 31.9 | 240/240 | 260.8 | 122.9 |
| rails | passed (2/2) | complete | 53.9 | 54.0 | 53.2 | 240/240 | 352.6 | 97.9 |
| gin | passed (2/2) | complete | 29.6 | 32.9 | 28.0 | 240/240 | 66.2 | 7.2 |
| drogon | passed (2/2) | complete | 32.4 | 33.6 | 35.3 | 240/240 | 79.9 | 13.5 |
| leptos | passed (2/2) | complete | 30.5 | 36.0 | 32.8 | 240/240 | 47.1 | 10.1 |
