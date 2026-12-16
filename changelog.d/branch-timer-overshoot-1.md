- `corten::time` (`sleep`, `timeout`, `interval` and their `_until`/`_at` forms) is how an app
  waits. On a `per_core` worker on Linux its waits, and Corten's connection timers, end within
  about 0.15 ms of the deadline while the worker is idle, not about 1 ms late; on a busy worker,
  and elsewhere, they end as Tokio's do. Corten now needs Tokio 1.53. See
  [One event loop per core](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#one-event-loop-per-core).