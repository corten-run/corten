# recoverable-live

Measured commit: `7a048b8688dbedbceaffc1f7074088f6e89b8bb1`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-11T04:21:20Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. Disconnect recovery is a separate functional journey (median [min–max] of its recorded intervals).

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB | Disconnect recovery ms |
|---|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 25.7 | 33.7 | 35.9 | 240/240 | 50.9 | 9.4 | 1004.7 |
| phoenix | passed (6/6) | complete | 37.0 | 37.7 | 30.3 | 240/240 | 243.3 | 123.3 | 19.0 |
| rails | passed (6/6) | complete | 50.0 | 40.0 | 49.8 | 240/240 | 307.0 | 104.0 | 30.6 |
| laravel | passed (6/6) | complete | 57.2 | 810.4 | 1437.6 | 240/240 | 4238.3 | 175.0 | 81.6 |
| aspnet | passed (6/6) | complete | 24.8 | 30.7 | 30.4 | 240/240 | 214.7 | 44.3 | 24.9 |
| leptos | passed (6/6) | complete | 25.2 | 22.2 | 30.8 | 240/240 | 50.6 | 10.1 | 10.7 |
| topcoat | passed (6/6) | complete | 30.9 | 36.5 | 38.3 | 240/240 | 126.0 | 10.7 | 64.2 |
