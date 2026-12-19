# accept-loop-1: the gated run

The reading of the placement plan `accept-loop-1` ([#3461 Wait for shutdown once in each accept loop, and poll it only when it wakes](https://github.com/corten-run/corten/pull/3461)), declared under `evidence/accept-loop-plans` (commit `8f185d7e4d`, this commit's parent) before the host existed.

One fresh c-16 host (Intel Xeon Platinum 8168, 16 vCPUs, Debian 13, kernel 6.12.121), created for this run alone and destroyed after it, capped at 2.0 hours; it ran 1.72 hours. The guest was given the plan commit as its go, checked that its plan directory equals the staged one, and ran `plan.mjs gated multiworker`, `build.sh` and `run.sh` from it. No login was made between the go and the guest's end.

Result (`multiworker/report.md`), complete, all 53 placements read with all their pairs:

1. A/A: **resolved** (as recorded: median +0.08%, bound +0.25%, lower bound -0.07%; labels swapped: bound +0.07%).
2. The margin (+2%): **pass**. The change, user plus kernel cycles a request: median -0.66%, bound -0.45%, lower bound -0.72%.
3. The reduction (1%): **not established** (the change's bound -0.45% against -1.00%).
4. The change in user cycles alone: median -2.71% (bound -2.43%); user instructions -3.08%; kernel cycles -0.10% (bound +0.10%).

The A/A resolved, so the predeclared retry (`retry.json`) does not run.

Files: `multiworker/` is the kit's results directory without the per-turn records (`report.md`, `report.json`, the plan as resolved, the link orders, the run log); `guest/` is the guest's own record (host, commits, the build, plan and run output); `archive-SHA256SUMS` lists every file of the whole archive copied off the host, per-turn records included, and `archive.sha256` the archive's own digest as verified on copy-off.