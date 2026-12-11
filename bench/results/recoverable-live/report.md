# recoverable-live

Measured commit: `ac299f4fc886d8e12647da8fa54fef367fa46f9d`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-11T13:28:28Z

Runner exit: 1

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group did not complete all parity and measurement gates. Disconnect recovery is a separate functional journey (median [min–max] of its recorded intervals).

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB | Disconnect recovery ms |
|---|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 25.5 | 26.3 | 36.1 | 240/240 | 53.6 | 4.1 | 1004.1 |
| phoenix | passed (6/6) | complete | 26.6 | 31.0 | 33.4 | 240/240 | 267.7 | 124.3 | 20.9 |
| rails | passed (6/6) | complete | 47.9 | 46.6 | 55.1 | 240/240 | 383.9 | 104.2 | 30.5 |
| laravel | passed (6/6) | failed | 57.8 | 1102.6 | failed | — | — | — | 86.3 |
| aspnet | passed (6/6) | complete | 36.5 | 21.7 | 32.4 | 240/240 | 250.9 | 44.3 | 13.1 |
| leptos | passed (6/6) | complete | 29.1 | 23.0 | 33.7 | 240/240 | 52.4 | 8.3 | 10.6 |
| topcoat | passed (6/6) | complete | 37.8 | 36.9 | 25.0 | 240/240 | 134.4 | 10.4 | 66.1 |
