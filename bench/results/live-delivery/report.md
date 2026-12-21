# live-delivery

Measured commit: `34825cb7196f4c886d426909c1ec77b7bf6dce64`

Host: `c-8` (sfo2), CPU: `Intel(R) Xeon(R) Platinum 8168 CPU @ 2.70GHz`, architecture: `x86_64`

Started (UTC): 2026-12-21T05:05:01Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates.

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB |
|---|---|---|---|---|---|---|---|---|
| corten | passed (2/2) | complete | 29.6 | 26.5 | 26.0 | 240/240 | 52.2 | 9.4 |
| aspnet | passed (2/2) | complete | 29.4 | 26.3 | 36.5 | 240/240 | 320.4 | 41.3 |
| express | passed (2/2) | complete | 27.4 | 36.7 | 27.2 | 240/240 | 88.9 | 32.9 |
| phoenix | passed (2/2) | complete | 30.2 | 30.6 | 31.0 | 240/240 | 248.2 | 124.3 |
| rails | passed (2/2) | complete | 51.1 | 49.8 | 44.3 | 240/240 | 316.4 | 99.1 |
| gin | passed (2/2) | complete | 29.6 | 22.0 | 31.3 | 240/240 | 66.6 | 6.9 |
| drogon | passed (2/2) | complete | 35.8 | 34.8 | 28.0 | 240/240 | 84.4 | 14.3 |
| leptos | passed (2/2) | complete | 30.4 | 25.6 | 32.8 | 240/240 | 53.8 | 10.1 |
