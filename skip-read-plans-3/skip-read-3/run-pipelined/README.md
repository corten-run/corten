# skip-read-3, `pipelined`: the gated run

The reading of the workload `pipelined` of the placement plan `skip-read-3` ([#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462)), at `0f1e80de64` against `5ff590ad49`, declared under `evidence/skip-read-plans-3` (commit `3bb26a2e8d`, this commit's parent; tag object dated 19:52:13Z) and in the pull request's description (19:52:25Z) before the host existed (created 19:52:42 on the lifecycle's clock).

One fresh c-16 host (Intel Xeon Platinum 8168, 16 vCPUs, Debian 13, kernel 6.12.121), created for this run alone and destroyed after it, capped at 2.5 hours; it ran 2.30 hours, of which the guest's run took 1.84 and the copy-off of its 35,344 files most of the rest. The guest was given the plan commit as its go (its log: `GO` at 19:54:49, first turn at 20:04:48, host clock), checked that its plan directory equals the staged one, and ran `plan.mjs gated pipelined`, `build.sh` and `run.sh` from it. No login was made between the go and the guest's end.

Result (`pipelined/report.md`), complete, all 62 placements read with all their pairs, no failed request in any recorded turn:

1. A/A: **resolved** (as recorded: median -0.07%, bound +0.37%, lower bound -0.62%; labels swapped: bound +0.62%; zero inside its own interval, `eligible: yes`).
2. The margin (+2%): **pass**. The change, user plus kernel cycles a request: median +0.05%, bound +0.46%, lower bound -0.24%.
3. Diagnostics the plan does not gate: user instructions +0.13%, user cycles +0.23% (bound +0.97%, lower bound -0.29%), kernel cycles -0.03% (bound +0.11%, lower bound -0.16%), user L1 instruction-cache misses -0.39% (bound +0.87%).

The kernel cycles' interval holds zero, where plan 1's `pipelined` (at `873593888b`, before the look before the yield) read +1.03% with an interval that excluded it.

The A/A resolved, so the predeclared retry (`retry.json`) does not run.

Files: `pipelined/` is the kit's results directory without the per-turn records; `guest/` is the guest's own record; `archive-SHA256SUMS` lists every file of the whole archive copied off the host, and `archive.sha256` the archive's own digest as verified on copy-off. `../../kit-record-head/` is the counted kit's record at the plan's head (`0f1e80de64` against `5ff590ad49`, read as measured).
