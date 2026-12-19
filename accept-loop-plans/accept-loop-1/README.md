# Accept-loop placement plan 1

The placement plan for [#3461 Wait for shutdown once in each accept loop, and poll it only when it wakes](https://github.com/corten-run/corten/pull/3461),
which has each accept loop hold one wait for shutdown and poll it only when its own waker has fired, not at each accept. It was declared before any of its turns.

- `plan.json`: plan 2, the `turnover` workload (`multiworker`, `GET /unstaged` with
  `Connection: close` on two per-core workers), `ordinary-shuffled`, R = 4, three-second turns of
  `wrk -t2 -c64`, on one c-16 host. It reads the margin (+2% in user plus kernel cycles a request)
  and a reduction of 1% (`0.01`).
- `retry.json`: the same plan with `retry: true` (1.5 times the class K), run only when the first
  run is complete and its A/A reads `not resolved`.
- `probe/`: the kit's `turnover` probe, unchanged.

The counted kit's whole record for the change (`cf1e7957bc` against `2f2f139a92`; the plan's head adds only a
changelog entry and a design sentence) is in `../kit-record/`.

Why the reduction is 1% and not 2%: Request Cost counts the change's saving at -1,324 instructions
per connection (callgrind, `text-planned-reset`, 19,096 on the base and 17,772 on the head; every
turnover case of the kit drops 1,282 to 1,332), which is estimated at under 2.5% of a connection's
user plus kernel cycles, most of which are the kernel's work to open and close the connection. A 2%
claim would likely fail on a real saving, so the plan claims 1%.

Why `ordinary-shuffled`: one short request a connection, with no deliberate wait, no pipelining and
no compression. Why this workload: the change is of kinds 1 and 2 (CONTRIBUTING, Pull requests,
item 2). It stops taking the shutdown channel's lock and reading its shared state at each accept,
and changes when the accept task polls its wait for shutdown. So it is read on two workers with a
new connection for each request, where each accept wakes the loop.
