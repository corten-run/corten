# Planned answer without boxes

The placement plan of corten-run/corten#3444, "Give a planned answer its route and bytes without
boxes", declared before any turn. It runs with the kit in `bench/placement` at this commit, which
is `main`'s kit at `e43df9a240`, from a checkout that has the plan's base and head.

| File | What it is |
| --- | --- |
| `cpu-boxes/plan.json` | The plan: workloads `planjson` (`GET /api/json`, a planned JSON read) and `unstaged` (`GET /unstaged`, the plain GET), each class `ordinary-shuffled` (K = 53), base `main` at `e43df9a240`, head `19eae08208`. |
| `cpu-boxes/retry.json` | The predeclared retry: the same plan with `retry: true` on each workload (K = 80), run for a workload only if its first run is complete and its A/A reads `not resolved`. |
| `cpu-boxes/probe/` | The probe: `bench/placement/multiworker/probe` at `e43df9a240`, unchanged, started with `1` after the port to serve one worker on one server CPU. |

`node bench/placement/plan.mjs cpu-boxes-plans/cpu-boxes/plan.json` prints the declaration.
