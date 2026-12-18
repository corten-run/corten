- Wait with `corten::time`: on an idle `per_core` worker on Linux a wait ends within 0.15 ms of its
  deadline, not about 1 ms late; on a saturated one it can end later than Tokio's. Needs Tokio 1.53.
  [#3366 Give per-core workers Corten's own time: corten::time, ended in the park hooks](https://github.com/corten-run/corten/pull/3366)
