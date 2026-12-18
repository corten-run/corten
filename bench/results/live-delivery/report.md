# live-delivery

Measured commit: `57a2267bc72621e51dc2961a495634b5de2e269b`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-17T04:59:50Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 32.3 | 21.1 | 34.9 | 240/240 | 53.6 | 8.9 |
| aspnet | passed (2/2) | complete | 30.2 | 27.6 | 23.9 | 240/240 | 741.3 | 42.5 |
| express | passed (2/2) | complete | 33.9 | 29.0 | 35.1 | 240/240 | 85.9 | 33.5 |
| phoenix | passed (2/2) | complete | 31.5 | 37.8 | 35.4 | 240/240 | 260.3 | 122.0 |
| rails | passed (2/2) | complete | 50.5 | 50.3 | 55.4 | 240/240 | 324.0 | 98.3 |
| gin | passed (2/2) | complete | 21.1 | 31.0 | 21.2 | 240/240 | 67.8 | 7.2 |
| drogon | passed (2/2) | complete | 23.0 | 35.8 | 33.6 | 240/240 | 76.0 | 13.9 |
| leptos | passed (2/2) | complete | 36.3 | 35.1 | 30.6 | 240/240 | 52.1 | 9.8 |
