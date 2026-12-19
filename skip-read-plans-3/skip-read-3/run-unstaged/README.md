# skip-read-3, `unstaged`: the gated run

The reading of the workload `unstaged` of the placement plan `skip-read-3` ([#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462)), at `0f1e80de64` against `5ff590ad49`, declared under `evidence/skip-read-plans-3` (commit `3bb26a2e8d`, this commit's parent; tag object dated 19:52:13Z) and in the pull request's description (19:52:25Z) before the host existed (created 19:52:40 on the lifecycle's clock).

One fresh c-16 host (Intel Xeon Platinum 8168, 16 vCPUs, Debian 13, kernel 6.12.121), created for this run alone and destroyed after it, capped at 2.0 hours; it ran 1.62 hours. The guest was given the plan commit as its go (its log: `GO` at 19:54:47, first turn at 20:04:22, host clock), checked that its plan directory equals the staged one, and ran `plan.mjs gated unstaged`, `build.sh` and `run.sh` from it. No login was made between the go and the guest's end.

Result (`unstaged/report.md`), complete, all 53 placements read with all their pairs, no failed request in any recorded turn:

1. A/A: **resolved** (as recorded: median -0.04%, bound +0.30%, lower bound -0.27%; labels swapped: bound +0.27%; zero inside its own interval, `eligible: yes`).
2. The margin (+2%): **pass**. The change, user plus kernel cycles a request: median -0.49%, bound +0.06%, lower bound -0.76%.
3. Diagnostics the plan does not gate: user instructions -2.23% (bound -2.23%), user cycles -1.80% (bound -0.53%), kernel cycles -0.09% (bound +0.13%, lower bound -0.41%), user L1 instruction-cache misses -0.53% (bound +1.61%).

The A/A resolved, so the predeclared retry (`retry.json`) does not run.

Files: `unstaged/` is the kit's results directory without the per-turn records; `guest/` is the guest's own record; `archive-SHA256SUMS` lists every file of the whole archive copied off the host, and `archive.sha256` the archive's own digest as verified on copy-off. `../../kit-record-head/` is the counted kit's record at the plan's head (`0f1e80de64` against `5ff590ad49`, read as measured).
