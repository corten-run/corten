# Skip-read placement plan 2, kind 1

The kind 1 placement plan for [#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462),
at its review head `7242a556db` (the look's conditions read once, and tested on a plain socket),
declared before any of its turns.

The review found the change is also of kind 1 (CONTRIBUTING, Pull requests, item 2): it changes the
lock and atomic operations on the socket's `ScheduledIo`. A kept request answered in the poll its
request is read in takes the waiters lock and one load fewer (no waker is stored); a request whose
handler waits takes one load more (the plain look reads the cached readiness, then the look that
leaves the waker follows). Two workers that share one app are where a lock or atomic held
differently shows.

- `plan.json`: plan 2, the kit's `multiworker` workload and probe: `GET /unstaged`, one request a
  write on 64 kept connections, on one app with two per-core workers (`App::per_core`).
  `ordinary-shuffled` (K = 53), seed 2026121941, R = 4, three-second turns of `wrk -t2 -c64`, its
  own two-direction same-run A/A, on one fresh c-16 host, capped at 2.0 hours. Margin only (+2% in
  user plus kernel cycles a request); no reduction is claimed.
- `retry.json`: the same plan with `retry: true` (K = 80), run only when the first run is complete
  and its A/A reads `not resolved`.
- `probe/`: the kit's `multiworker` probe at the base, unchanged.

Base: `main` at `46ac20be9d`, which the branch merged. With bytes unread, a body being read or the
client's end seen, the look makes no read and leaves no waker, before this change and after it; the
workload's requests take none of those paths, so every request makes the plain look on the head.