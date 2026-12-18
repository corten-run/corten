# Worker timer plan

The placement plan of corten-run/corten#3366, "Give per-core workers Corten's own time:
corten::time, ended in the park hooks", declared before any turn, with the probe it reads. It runs
with the kit in `bench/placement` at this commit, from a checkout that has the plan's base and head.

| File | What it is |
| --- | --- |
| `worker-timer/plan.json` | The plan: `delaytwo`, class `delay-shuffled` (K = 82), base `main` at `f357a37284`, head `e368f29f9e`. |
| `worker-timer/retry.json` | The predeclared retry: the same plan with `retry: true` (K = 123), run only if the first run is complete and its A/A reads `not resolved`. |
| `worker-timer/probe/` | The probe: the multiworker probe with its GET replaced by the arena's async request (a 10 ms wait), on two per-core workers. `build.rs` waits with `corten::time::sleep` on a side whose Corten has `src/time.rs` and with `tokio::time::sleep` on one without. |
| `pre-checks/` | The drawn host's record, and the kit's dry-run build and `verify.sh` of `delaytwo` on it (`DRYRUN=1`, no turn), taken before this commit on the host the run uses. |
| `wakes/` | The stand-alone program design Choice 88 cites for a timer thread against a `timerfd`, and its output. |

`node bench/placement/plan.mjs worker-timer/plan.json` prints the declaration.
