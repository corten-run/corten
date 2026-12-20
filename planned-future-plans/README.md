# Planned answer's request held once

The placement plan of the pull request "Hold a planned answer's request once in its future"
(branch `perf/planned-future`), declared before any turn and before its host exists. It runs with
the kit in `bench/placement` at this commit, which is `main`'s kit at `501a9c66b2`, from a
checkout that has the plan's base and head.

| File | What it is |
| --- | --- |
| `planned-future/plan.json` | The plan: workload `plantext` (`GET /api/text`, a planned text read on one worker), class `ordinary-shuffled` (K = 53), base `main` at `501a9c66b2`, head `37aa37beb0`. |
| `planned-future/retry.json` | The predeclared retry: the same plan with `retry: true` (K = 80), run only if the first run is complete and its A/A reads `not resolved`. |
| `planned-future/probe/` | The probe: `bench/placement/multiworker/probe` at `501a9c66b2`, unchanged, started with `1` after the port to serve one worker on one server CPU. |

The run: one fresh c-16 host, the change and its A/A on it, read for the +2% margin alone, capped
at 2.0 hours with the last 15 minutes kept for copying the results off.

`node bench/placement/plan.mjs planned-future-plans/planned-future/plan.json` prints the
declaration.
