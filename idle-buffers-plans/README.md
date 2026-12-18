# Idle buffers: placement plan and memory script

The placement plan of corten-run/corten#3435, "Lend idle connections' read and answer buffers to
their thread", declared before any turn. It runs with the kit in `bench/placement` at `f357a37284`
(the plan's base), from a checkout that has the plan's base and head.

| File | What it is |
| --- | --- |
| `idle-buffers/plan.json` | The plan: `multiworker` (two per-core workers) and `unstaged` (one worker, its control), both class `ordinary-shuffled` (K = 53), base `main` at `f357a37284`, head `3c803650a6`. |
| `idle-buffers/retry.json` | The predeclared retry: the same plan with `retry: true` (K = 80) on both workloads, run for a workload only if the first run of it is complete and its A/A reads `not resolved`. |
| `idle-buffers/probe/` | The probe: `bench/placement/multiworker/probe` at `f357a37284`, unchanged (`GET /unstaged` on two per-core workers, or on one with `1` after the port). |
| `mixed.mjs` | The script for peak resident memory with 5,000 idle connections past the lending mark and then 5,000 active ones, base against head: copy it into `bench/request-cost` of a checkout and run it as its first lines say. |

`node bench/placement/plan.mjs idle-buffers/plan.json` prints the declaration (run from the
plan's directory, as `node <kit>/plan.mjs plan.json`).