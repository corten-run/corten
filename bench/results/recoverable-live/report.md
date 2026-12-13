# recoverable-live

Measured commit: `12de6b2574ff49873b0ce25ebfdee0931e84972d`

Host: `c-8` (sfo2)

Started (UTC): 2026-12-13T05:03:35Z

Runner exit: 0

One repeat per fan-out level. p95 is the latency from publication start to the browser's paint opportunity. CPU is whole-container time during the highest fan-out level; current memory is the recorded container sample, not peak. These are not saturation measurements. The selected group completed its recorded parity and measurement gates. Disconnect recovery is a separate functional journey (median [min–max] of its recorded intervals).

| Adapter | Parity (journeys) | Measurements | p95 ms (1 client) | p95 ms (2 clients) | p95 ms (4 clients) | Effects (4 clients) | CPU ms | Current MiB | Disconnect recovery ms |
|---|---|---|---|---|---|---|---|---|---|
| corten | passed (6/6) | complete | 33.0 | 33.6 | 28.1 | 240/240 | 48.4 | 9.9 | 30.2 |
| phoenix | passed (6/6) | complete | 24.0 | 36.6 | 33.4 | 240/240 | 214.5 | 128.2 | 18.1 |
| rails | passed (6/6) | complete | 54.0 | 40.7 | 56.9 | 240/240 | 343.2 | 105.6 | 30.2 |
| laravel | passed (6/6) | complete | 46.7 | 756.7 | 873.3 | 240/240 | 3649.8 | 173.7 | 77.5 |
| aspnet | passed (6/6) | complete | 21.8 | 28.5 | 24.4 | 240/240 | 206.7 | 45.0 | 25.7 |
| leptos | passed (6/6) | complete | 32.2 | 30.9 | 25.1 | 240/240 | 50.2 | 8.2 | 9.9 |
| topcoat | passed (6/6) | complete | 30.7 | 35.2 | 35.3 | 240/240 | 125.3 | 19.7 | 61.3 |
