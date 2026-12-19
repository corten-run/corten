# skip-read-2: the gated run

The reading of the placement plan `skip-read-2` ([#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462)), the kind 1 plan, declared under `evidence/skip-read-plans-2` (commit `1df31182f2`, this commit's parent) and in the pull request's description (16:39:09Z) before the host existed (created 16:39:23 on the lifecycle's clock).

One fresh c-16 host (Intel Xeon Platinum 8168, 16 vCPUs, Debian 13, kernel 6.12.121), created for this run alone and destroyed after it, capped at 2.0 hours; it ran 1.72 hours. The guest was given the plan commit as its go (its log: `GO` at 16:41:45, first turn at 16:50:54, host clock), checked that its plan directory equals the staged one, and ran `plan.mjs gated multiworker`, `build.sh` and `run.sh` from it. No login was made between the go and the guest's end.

Result (`multiworker/report.md`), complete, all 53 placements read with all their pairs, no failed request in any recorded turn:

1. A/A: **resolved** (as recorded: median -0.08%, bound +0.20%, lower bound -0.29%; labels swapped: bound +0.29%; zero inside its own interval).
2. The margin (+2%): **pass**. The change, user plus kernel cycles a request: median -0.24%, bound +0.14%, lower bound -0.63%.
3. Diagnostics the plan does not gate: user instructions -2.01% (bound -1.93%), user cycles -0.68% (bound +0.01%), kernel cycles +0.11% (bound +0.24%, lower bound -0.19%), user L1 instruction-cache misses -0.45% (bound +1.13%).

The A/A resolved, so the predeclared retry (`retry.json`) does not run.

Files: `multiworker/` is the kit's results directory without the per-turn records; `guest/` is the guest's own record; `archive-SHA256SUMS` lists every file of the whole archive copied off the host, and `archive.sha256` the archive's own digest as verified on copy-off. `../../kit-record-review-head/` is the counted kit's record at the plan's head (`7242a556db` against `46ac20be9d`, read as measured).