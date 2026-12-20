# Planned answer's request held once: the addendum

The addendum placement plan of the pull request "Hold a planned answer's request once in its
future" (branch `perf/planned-future`, corten-run/corten#3497), declared before any of its turns
and before its host exists. The first plan (`evidence/planned-future-plans`) read a planned text
read; review found that the change also shrinks the planned write's boxed future, which it did not
read. This plan reads that write. It runs with the kit in `bench/placement` at this commit, which is
`main`'s kit at `501a9c66b2`, from a checkout that has the plan's base and head.

| File | What it is |
| --- | --- |
| `planned-future-2/plan.json` | The plan: workload `planwrite` (`POST /api/sum/7` with `Content-Type: application/json` and the body `20`, a planned write on one worker), class `ordinary-shuffled` (K = 53), seed 2026122021, base `main` at `501a9c66b2`, head `37aa37beb0`. |
| `planned-future-2/retry.json` | The predeclared retry: the same plan with `retry: true` (K = 80), run only if the first run is complete and its A/A reads `not resolved`. |
| `planned-future-2/probe/` | The probe: the addendum probe of corten-run/corten#3444 (`evidence/cpu-boxes-addendum-plans`), byte for byte: `bench/placement/multiworker/probe` with `POST /api/sum/{id}` and `GET /api/list` added. It is the same at base and head, and is started with `1` after the port to serve one worker on one server CPU. |

The run: one fresh c-16 host, the change and its A/A on it, read for the +2% margin alone. It is
capped at 2.0 hours, with the last 15 minutes kept for copying the results off. Before the go, the
host runs the kit's own dry run of `planwrite` (`DRYRUN=1 plan.mjs`, `build.sh`, `verify.sh`) from
this staged plan.

`node bench/placement/plan.mjs planned-future-plans-2/planned-future-2/plan.json` prints the
declaration.