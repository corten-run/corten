# Worker timer, no-wait control

The placement plan of corten-run/corten#3366, "Give per-core workers Corten's own time:
corten::time, ended in the park hooks", for the request that does not wait, declared before any
turn. It runs with the kit in `bench/placement` at this commit, from a checkout that has the
plan's base and head.

| File | What it is |
| --- | --- |
| `worker-timer-nowait/plan.json` | The plan: `multiworker`, class `ordinary-shuffled` (K = 53), base `main` at `f357a37284`, head `4de78e63f0`. |
| `worker-timer-nowait/retry.json` | The predeclared retry: the same plan with `retry: true` (K = 80), run only if the first run is complete and its A/A reads `not resolved`. |
| `worker-timer-nowait/probe/` | The probe: `bench/placement/multiworker/probe` at `f357a37284`, unchanged (`GET /unstaged` on two per-core workers). |
| `pre-checks/` | The drawn host's record, and the kit's dry-run build and `verify.sh` of `multiworker` on it (`DRYRUN=1`, no turn), taken before this commit on the host the run uses. |

`node bench/placement/plan.mjs worker-timer-nowait/plan.json` prints the declaration.
