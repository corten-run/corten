# Planned answer without boxes: the addendum

The addendum placement plan of corten-run/corten#3444, "Give a planned answer its route and bytes
without boxes", declared before any of its turns. The first plan (`cpu-boxes-plans/`, beside this
directory) read a planned JSON read and the plain GET; review found that the change also touches
the planned write and the encoded planned read, which it did not read. This plan reads those two at
the head that includes the review's fix to `encode_planned`. It runs with the kit in
`bench/placement` at this commit, which is `main`'s kit at `e43df9a240`, from a checkout that has
the plan's base and head.

| File | What it is |
| --- | --- |
| `cpu-boxes-addendum/plan.json` | The plan: workloads `planwrite` (`POST /api/sum/7`, a planned write with a `Json<u32>` body) and `plangzip` (`GET /api/list` with `Accept-Encoding: gzip`, a planned JSON read of 1,491 bytes that the plan encodes), each class `ordinary-shuffled` (K = 53), base `main` at `e43df9a240`, head `5aa57c2f28`. |
| `cpu-boxes-addendum/retry.json` | The predeclared retry: the same plan with `retry: true` on each workload (K = 80), run for a workload only if its first run is complete and its A/A reads `not resolved`. |
| `cpu-boxes-addendum/probe/` | The probe: `bench/placement/multiworker/probe` at `e43df9a240` with two API routes added, `POST /api/sum/{id}` and `GET /api/list`, each counting what it serves as the multiworker probe's reads do; started with `1` after the port to serve one worker on one server CPU. |

`node bench/placement/plan.mjs cpu-boxes-addendum-plans/cpu-boxes-addendum/plan.json` prints the
declaration.

Why `ordinary-shuffled` for the encoded read: Choice 72 classes as `ordinary` short nonwaiting
requests served without pipelining or Brotli generation. The request offers gzip alone, so the
answer is gzip-encoded, never Brotli, and it is not pipelined and does not wait.
