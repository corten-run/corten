- On a per-core worker, `corten::time` costs less a wait: a wait made for a duration reads the
  clock once where it read it five times, and queueing or ending it no longer depends on how many
  are waiting. A busy worker now ends its due waits within about a millisecond, not after every
  task already queued.
  [Waiting on a worker](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#waiting-on-a-worker)
