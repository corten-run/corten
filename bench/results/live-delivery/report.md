# live-delivery

Measured commit: `3fcc18ca9f05d099a29765d46a103525d363bdcf`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8280 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-19T05:05:46Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 27.8 | 24.8 | 34.4 | 240/240 | 47.7 | 7.2 |
| aspnet | passed (2/2) | complete | 31.5 | 26.3 | 27.6 | 240/240 | 219.9 | 38.2 |
| express | passed (2/2) | complete | 36.2 | 35.6 | 33.0 | 240/240 | 83.1 | 32.0 |
| phoenix | passed (2/2) | complete | 38.4 | 23.3 | 39.7 | 240/240 | 210.7 | 130.4 |
| rails | passed (2/2) | complete | 52.2 | 48.1 | 51.2 | 240/240 | 333.1 | 97.5 |
| gin | passed (2/2) | complete | 35.9 | 31.9 | 26.8 | 240/240 | 62.1 | 6.9 |
| drogon | passed (2/2) | complete | 28.8 | 27.8 | 28.3 | 240/240 | 60.7 | 13.9 |
| leptos | passed (2/2) | complete | 26.4 | 23.4 | 32.9 | 240/240 | 49.5 | 10.1 |
