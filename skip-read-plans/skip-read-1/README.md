# skip-read-1

The placement plan of [#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462), declared before any of its turns.

Plan 2, base `main` at `2f2f139a92`, head `873593888b`, on the kit's `example` probe in its configuration `plain`. Two workloads, each on a fresh c-16 host of its own:

1. `unstaged`: `GET /unstaged`, one request a write on a kept connection. Class `ordinary-shuffled` (K = 53), seed 2026121922, cap 2.0 hours.
2. `pipelined`: the same request, 16 written together (batch 16). Class `pipeline-shuffled` (K = 62), seed 2026121923, cap 2.5 hours.

Both read the margin only (+2% in user plus kernel cycles a request). No reduction is claimed: the counted saving, about 164 instructions a request, is estimated at under 1% of a keep-alive request's user plus kernel cycles on a real socket, which this design cannot resolve.

`retry.json` is the predeclared retry (`retry: true`, K = 80 and 93), run for a workload only when its first run is complete and its A/A reads `not resolved`.

The counted kit's record of the head against the base is in `../kit-record/`.