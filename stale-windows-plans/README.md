# Stale windows: placement plan

The placement plan of [#3601 Give a kept answer past its lifetime within its stale windows](https://github.com/corten-run/corten/pull/3601), declared before any turn and before
the host existed. It runs with the kit in `bench/placement` at `0561029779` (the plan's base, and
this commit's parent), from a checkout that has the plan's base and head.

| File | What it is |
| --- | --- |
| `stale-windows/plan.json` | The plan: `kept` (a page given from the kept copy) and `plain` (a page for one visitor, not kept), both class `ordinary-shuffled` (K = 53), R = 4, read at the +2% margin. Base `main` at `0561029779`, head `37f617f4d4`. |
| `stale-windows/retry-kept.json`, `stale-windows/retry-plain.json` | The predeclared retries: the same plan with `retry: true` on that workload (K = 80), run only if its first run is complete and its A/A reads `not resolved`. |
| `stale-windows/probe/` | The probe, the same program for both sides. |
| `drive.sh` | What the host runs: setup, a dry run of both workloads, then both gated runs, one after the other. |

Neither workload reads an answer given past its lifetime: before the change those requests ran the
handler, so there is no pair to compare.
