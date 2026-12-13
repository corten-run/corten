# recoverable-live

Measured commit: `d3053ab76bf9c493b4275f8283052487fa230dbf`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-12T05:00:16Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. Disconnect recovery is a separate functional journey (median [min–max] of its recorded intervals).

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB | Disconnect recovery ms |
|---|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 23.6 | 29.4 | 26.7 | 240/240 | 47.9 | 7.4 | 61.3 |
| phoenix | passed (6/6) | complete | 30.4 | 38.6 | 35.3 | 240/240 | 248.2 | 142.9 | 16.7 |
| rails | passed (6/6) | complete | 44.0 | 40.2 | 55.7 | 240/240 | 291.5 | 105.0 | 30.6 |
| laravel | passed (6/6) | complete | 41.1 | 635.8 | 523.3 | 240/240 | 3025.4 | 171.9 | 73.1 |
| aspnet | passed (6/6) | complete | 36.4 | 23.9 | 30.4 | 240/240 | 183.0 | 43.7 | 22.7 |
| leptos | passed (6/6) | complete | 33.2 | 36.0 | 31.9 | 240/240 | 46.8 | 10.4 | 8.5 |
| topcoat | passed (6/6) | complete | 31.2 | 35.4 | 38.3 | 240/240 | 107.5 | 8.9 | 59.3 |
