# Accept-loop placement plan 2, default runtime

The default-runtime companion of `../accept-loop-2/` for
[#3461 Wait for shutdown once in each accept loop, and poll it only when it wakes](https://github.com/corten-run/corten/pull/3461),
at the same fixed head `da83629d95`. It was declared before any of its turns.

The first plan read only the per-core accept loop. The default runtime's path is changed too: with
no `per_core`, `corten::serve_on` serves every listener on the caller's task (`serve_on_caller`),
which runs the listener's accept loop beside the app's own wait for shutdown (`beside`, here
`shutdown_signal`'s). Each new connection wakes that task.

- `plan.json`: plan 2, workload `close`: `GET /unstaged` with `Connection: close` on the kit's
  `example` probe in its configuration `plain` (a current-thread runtime, the default `App`, one
  listener, served by `corten::serve_on`). The probe is the kit's, unchanged; the workload adds only
  the `Connection: close` header to its `/unstaged` route. `ordinary-shuffled`, R = 4, three-second
  turns of `wrk -t2 -c64`, on one c-16 host of its own, capped at 2.0 hours. Margin only (+2% in user
  plus kernel cycles a request). No reduction is claimed.
- `retry.json`: the same plan with `retry: true` (K = 80), run only when the first run is complete
  and its A/A reads `not resolved`.
- `probe/`: the kit's `example` probe, unchanged.

The kit has no default-runtime turnover probe of its own (`turnover-default` runs `per_core` workers
on a shared socket, which is still a worker's accept loop), so this one is the `example` probe with
that one-header variant of its request.