# accept-loop-2-default: the gated run

The reading of the placement plan `accept-loop-2-default` ([#3461 Wait for shutdown once in each accept loop, and poll it only when it wakes](https://github.com/corten-run/corten/pull/3461)), declared under `evidence/accept-loop-plans-2` (commit `96a2bb6871`, this commit's parent) before the host existed.

One fresh c-16 host (Intel Xeon Platinum 8168, 16 vCPUs, Debian 13, kernel 6.12.121), created for this run alone and destroyed after it, capped at 2.0 hours; it ran 1.60 hours. The guest was given the plan commit as its go (its log: `GO` at 14:54:56, first turn at 15:03:17, host clock), checked that its plan directory equals the staged one, and ran `plan.mjs gated close`, `build.sh` and `run.sh` from it. No login was made between the go and the guest's end.

Result (`close/report.md`), complete, all 53 placements read with all their pairs, no failed request in any recorded turn:

1. A/A: **resolved** (as recorded: median -0.29%, bound -0.17%, lower bound -0.45%; labels swapped: bound +0.48%).
2. The margin (+2%): **pass**. The change, user plus kernel cycles a request: median -0.71%, bound -0.46%, lower bound -0.97%.
3. Diagnostics the plan does not gate: user cycles median -3.21% (bound -2.17%), user instructions -2.83%, kernel cycles -0.16% (bound -0.00%).

The A/A resolved, so the predeclared retry (`retry.json`) does not run.

Files: as in `../../accept-loop-2/run/`, with `close/` for the kit's results directory.