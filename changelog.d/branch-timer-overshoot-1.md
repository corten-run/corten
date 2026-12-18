- An app waits with `corten::time` (`sleep`, `timeout`, `interval` and their `_until`/`_at`
  forms). On an idle `per_core` worker on Linux the worker's timer goes off at most 0.15 ms after
  a deadline, not about 1 ms late; on a saturated one a wait can end later than Tokio's would.
  Elsewhere they are Tokio's. Corten now needs Tokio 1.53, and `rustix` on Linux. See
  [Waiting on a worker](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#waiting-on-a-worker).
