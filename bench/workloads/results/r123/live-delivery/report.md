# Live Delivery r123

Measured commit: `424ff420cdfdbbd0dc201f1b1da363a799c0c566`.
Native command: 2026-11-28 18:33:03 UTC to 2026-11-28 18:54:01 UTC.

The collector verified the original exit archive and retired the host. An independent
replay verified the collection manifest and native terminal, with no blockers or pending
native roots. Eight adapters passed both the normal and slow-reader scenarios. All 24
fan-out cells delivered every expected effect (3,360 total).

Each fan-out cell used one repeat at 60 events and 20 events/s. Values below are the
nearest-rank p95 from publication start to the second animation frame, a browser paint
opportunity. These are observations, not rankings, saturation measurements or proof
of pixel paint. The eligible app rows do not make this a repeated comparative run.

| App | 1 client p95 (ms) | 2 clients p95 (ms) | 4 clients p95 (ms) |
|---|---:|---:|---:|
| Corten | 36.3 | 26.0 | 36.8 |
| ASP.NET | 36.6 | 34.9 | 26.1 |
| Express | 30.2 | 37.7 | 34.4 |
| Phoenix | 27.3 | 26.4 | 32.4 |
| Rails | 41.0 | 53.2 | 43.9 |
| Gin | 23.9 | 29.4 | 27.0 |
| Drogon | 28.4 | 28.8 | 26.9 |
| Leptos | 26.7 | 33.7 | 23.7 |

The [evidence record](provenance.json) links compact inputs for all 16 qualification
scenarios and all 24 fan-out cells. Group the latter by adapter and client count,
round p95 to one decimal place, and sum the delivered effects to reproduce the
coverage and latency table. The export also retains p50 and max latency, interval
server CPU, and cgroup memory current and peak since container start.
