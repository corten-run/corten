# Skip-read placement plan 3

The placement plan for [#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462)
at its head `0f1e80de64`, declared before any of its turns. Plan 1 read `873593888b`, before the
look's conditions were read once and the filter became a debug assertion; plan 2 read `multiworker`
at `7242a556db`. Plan 3 reads both workloads of plan 1 again on the code as it now stands: the
conditions read once, and the look that leaves the waker made before the connection yields after 16
answers in a row (`0f1e80de64`, the second review's finding). Plans 1 and 2 stay as history.

- `plan.json`: plan 3, two workloads of the kit's `example` probe (configuration `plain`), each on
  its own fresh c-16 host, R = 4, three-second turns of `wrk -t2 -c64`, each with its own
  two-direction same-run A/A. Margin only (+2% in user plus kernel cycles a request); no reduction
  is claimed.
  - `unstaged`: `GET /unstaged`, one request a write, `ordinary-shuffled` (K = 53), seed
    2026121951, capped at 2.0 hours.
  - `pipelined`: the same request, 16 written together (batch 16), `pipeline-shuffled` (K = 62),
    seed 2026121952, capped at 2.5 hours.
- `retry.json`: the same plan with `retry: true` (K = 80 for `unstaged`, 93 for `pipelined`), run
  for a workload only when its first run is complete and its A/A reads `not resolved`.
- `probe/`: the kit's `example` probe at the base, unchanged.

Base: `main` at `5ff590ad49`, which the branch merged. With bytes unread, a body being read or the
client's end seen, the look makes no read and leaves no waker, before this change and after it;
`unstaged` makes the plain look before every handler on the head, and `pipelined` only before the
last request of each write, then the look that leaves the waker before the yield after its answer.
