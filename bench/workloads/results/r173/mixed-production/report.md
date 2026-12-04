# Mixed Production r173

Measured commit: `c610af4f6090bad7ba3b38aa206f15ff0ef9bd57`.
Native runner: 2026-12-02T09:09:25.652Z to 2026-12-02T12:13:46.027Z.
Measured workload: Mixed Production, `mixed-production-asgi-webflux` recipe,
`matched` profile, with Django Granian ASGI (`django-granian-asgi`) and
Spring WebFlux (`spring-webflux`).

The native command exited `0`. Official native validation returned `verified`,
and the controller confirmed host retirement.

All nine adapters passed all 53 functional checks per adapter (477 total), including
the expected rejection, cancellation and deadline outcomes. All 18 adapter/source
cells passed production qualification and generator calibration. Each cell has one calibration
with a 30-second admission window and three steady passes (54 total), with at least 15 seconds
of warmup and 120 seconds of admission per pass. No cell or steady pass was excluded.
Warmup and calibration do not enter the tables.

The matched closed-loop workload measures achieved work, not saturation or maximum
capacity. Primary attempts/s counts all primary attempts, including expected rejections,
cancellations and deadlines, over the time through the final cycle drain. It is not
successful HTTP responses/s. Primary attempt p99 includes attempts that return no HTTP
response and excludes the rest of the client journey. App CPU is the app container's cgroup
counter delta per primary attempt. The counter readings bracket the timed window and can
include app CPU at the boundaries. Memory is the highest observed app-container sample in
a pass, not an absolute peak or a whole-stack measurement.
The tables compare within one source and show medians of three pass values, not one pooled p99.
Connection-flood resistance was not measured.

## In-memory fixture

| Adapter | Primary attempts/s | Primary attempt p99 (ms) | App CPU (µs/primary attempt) | App sampled peak memory (MiB) |
|---|---:|---:|---:|---:|
| `corten` | 9.90 | 10.81 | 1018 | 10.34 |
| `aspnet` | 9.88 | 12.93 | 6937 | 79.29 |
| `spring` | 9.40 | 21.68 | 22027 | 291.80 |
| `django` | 9.06 | 23.75 | 21693 | 108.30 |
| `express` | 9.85 | 14.99 | 6828 | 86.64 |
| `fastapi` | 9.45 | 16.51 | 15312 | 94.59 |
| `topcoat` | 9.97 | 10.54 | 2800 | 9.00 |
| `gin` | 9.85 | 11.50 | 9513 | 21.54 |
| `drogon` | 10.11 | 11.25 | 2145 | 53.42 |

## HTTP upstream

The HTTP-upstream mix includes deliberate server-deadline cases. Their per-pass,
per-kind p99 ranged from 10002.5 to 10021.2 ms;
the highest p99 among the other request kinds was 139.0 ms.
Do not read the roughly 10-second whole-mix tail as ordinary request latency.

| Adapter | Primary attempts/s | Primary attempt p99 (ms) | App CPU (µs/primary attempt) | App sampled peak memory (MiB) |
|---|---:|---:|---:|---:|
| `corten` | 1.39 | 10005.86 | 1172 | 2.90 |
| `aspnet` | 1.39 | 10007.97 | 28576 | 75.80 |
| `spring` | 1.37 | 10009.59 | 42064 | 225.40 |
| `django` | 1.38 | 10019.99 | 19154 | 98.54 |
| `express` | 1.39 | 10005.93 | 9490 | 47.77 |
| `fastapi` | 1.38 | 10007.92 | 15658 | 65.06 |
| `topcoat` | 1.39 | 10006.65 | 2516 | 2.75 |
| `gin` | 1.39 | 10009.38 | 7834 | 9.40 |
| `drogon` | 1.39 | 10004.79 | 3364 | 3.88 |

## Compact export

Start with the verified native Mixed summary for this measured commit. Select the
functional totals per adapter and the qualification and calibration outcomes from
`timing.cells` by adapter and source. For each steady pass, retain its pass number,
outcome, eligibility and failure count. Use `primaryAttempts / actualObservationSeconds`
for attempts/s and take attempt p99, CPU per primary attempt and sampled peak memory
from `primaryHttpLatency.p99Ms`, `resources.app.cpuUsecPerPrimaryOperation` and
`resources.app.memMaxMiB`. Keep failed and ineligible rows as outcomes, not zeroes.
Recompute the minimum, median and maximum from the unrounded pass values within each
adapter and source. Display the medians to two decimal places except CPU, which is
rounded to whole microseconds. For the upstream note, take the minimum and maximum
of the saved per-kind p99 values for keys ending in `/deadline` across the upstream
passes, and the maximum over other keys; round each to one decimal place.

The export records admission outcomes, not the native receipts that prove them.
