# live-delivery

Measured commit: `f357a37284313b0172a3bbf9cb13e8a58453e564`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-18T05:04:03Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 30.8 | 29.5 | 34.0 | 240/240 | 51.4 | 5.8 |
| aspnet | passed (2/2) | complete | 26.1 | 32.2 | 27.9 | 240/240 | 582.4 | 42.0 |
| express | passed (2/2) | complete | 20.9 | 21.0 | 20.9 | 240/240 | 72.5 | 31.5 |
| phoenix | passed (2/2) | complete | 34.5 | 33.6 | 34.8 | 240/240 | 264.9 | 122.5 |
| rails | passed (2/2) | complete | 42.3 | 51.9 | 51.6 | 240/240 | 315.4 | 97.4 |
| gin | passed (2/2) | complete | 25.7 | 27.3 | 23.9 | 240/240 | 72.1 | 6.9 |
| drogon | passed (2/2) | complete | 25.8 | 33.2 | 28.1 | 240/240 | 74.7 | 14.1 |
| leptos | passed (2/2) | complete | 36.2 | 33.5 | 26.8 | 240/240 | 53.1 | 9.8 |
