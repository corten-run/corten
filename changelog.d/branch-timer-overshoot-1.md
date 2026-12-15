- `corten::time::sleep` and `sleep_until`: on a `per_core` worker a wait ends at its deadline
  on the worker's own Linux timer instead of Tokio's whole-millisecond one, at the cost of a
  wake per wait. Elsewhere they are Tokio's. See
  [One event loop per core](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#one-event-loop-per-core).
