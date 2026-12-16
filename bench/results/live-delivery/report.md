# live-delivery

Measured commit: `e3a8dd0ebe4c18326dcdb1b15537d0cec1dd46f6`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-16T05:02:55Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 29.1 | 28.7 | 25.3 | 240/240 | 52.2 | 9.1 |
| aspnet | passed (2/2) | complete | 23.6 | 26.0 | 36.5 | 240/240 | 496.2 | 40.7 |
| express | passed (2/2) | complete | 24.9 | 32.9 | 35.7 | 240/240 | 75.2 | 32.1 |
| phoenix | passed (2/2) | complete | 31.9 | 24.7 | 32.4 | 240/240 | 222.3 | 121.8 |
| rails | passed (2/2) | complete | 49.0 | 54.1 | 50.2 | 240/240 | 358.7 | 98.8 |
| gin | passed (2/2) | complete | 33.7 | 26.8 | 23.4 | 240/240 | 68.8 | 7.2 |
| drogon | passed (2/2) | complete | 35.3 | 23.0 | 28.5 | 240/240 | 78.7 | 13.8 |
| leptos | passed (2/2) | complete | 24.3 | 29.5 | 23.9 | 240/240 | 45.1 | 10.0 |
