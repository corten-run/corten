# Recoverable Live r151

Measured commit: `c62fc7b4d52fe0e558af66f7786aad887e4120b7`.
Native command: 2026-11-30 09:56:38 UTC to 2026-11-30 10:34:11 UTC.

The native command exited `1` because one fan-out cell failed. Collection exited
`0`, verified the original exit archive, and confirmed the benchmark host was deleted.
Independent replay matched the archive to the retained evidence, including all native
files. It verified the attempt but did not qualify the round.

## Recovery journeys

All seven selected adapters passed all six journeys (42/42). Each journey reached
the expected keyed state through 1,044 publications. Each range covers one observation
per adapter. The normal journey does not trigger recovery.

| Journey | How state was restored | Observed restore time (ms) | Effects covered by snapshot per cell |
|---|---|---:|---:|
| Normal | Not exercised | Not exercised | 0 |
| Disconnect | Replay | 12.8 to 1005.2 | 0 |
| Missed updates | Replay | 17.0 to 1005.4 | 0 |
| Expired cursor | Fresh snapshot | 252.4 to 1011.1 | 1,027 |
| Gap | Fresh snapshot | 1.2 to 17.8 | 2 |
| Slow reader | Fresh snapshot | 223.8 to 440.9 | 1,025 |

## Fan-out

20 of 21 cells passed and delivered all 2,700 expected effects in those cells.
Each cell used one repeat, offering 60 publications at 20/s to 1, 2, or 4 clients.
The latency columns show p95 from publication start to the second animation frame,
a browser paint opportunity, not proof of pixel paint. Server CPU is CPU time over
the cell. Memory peak is the cgroup high-water mark since container start.

| App | Passing cells | 1 client p95 (ms) | 2 clients p95 (ms) | 4 clients p95 (ms) | 4 clients server CPU (ms) | 4 clients end / peak memory (MiB) |
|---|---:|---:|---:|---:|---:|---:|
| Corten | 3/3 | 23.5 | 28.9 | 31.6 | 75.1 | 9.3 / 14.5 |
| Phoenix | 3/3 | 35.2 | 40.2 | 28.6 | 250.9 | 123.0 / 147.9 |
| Rails | 3/3 | 50.6 | 41.1 | 49.1 | 364.1 | 104.4 / 108.1 |
| Laravel | 2/3 | 62.3 | 1144.5 | failed | Not measured | Not measured |
| ASP.NET Core | 3/3 | 34.6 | 23.5 | 29.1 | 250.1 | 44.6 / 47.2 |
| Leptos | 3/3 | 36.0 | 30.2 | 24.3 | 73.2 | 7.0 / 15.1 |
| Topcoat | 3/3 | 33.1 | 30.4 | 30.7 | 160.8 | 19.8 / 23.6 |

Laravel passed the one- and two-client cells. At four clients the publisher was
910.7 ms behind its schedule on publication 58, exceeding the 500 ms limit. The
four-client cell has no qualified delivery, latency, CPU or memory result. The
failure does not establish what caused the lag. It excludes Laravel from a complete
fan-out comparison, not from the functional results above.

These are bounded observations, not throughput limits or rankings. One repeat
cannot estimate run-to-run variation. The [evidence record](provenance.json) links
compact inputs for every journey and fan-out cell, including p50 and maximum
latencies for the passing cells. Group journey rows by scenario and take the
range of recorded recovery times. Group fan-out rows by adapter and client count
and round p95, CPU milliseconds, and memory MiB to one decimal place.
