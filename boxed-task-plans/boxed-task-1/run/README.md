# boxed-task-1: the gated run

The reading of the placement plan `boxed-task-1` ([#3495 Box a connection's task before spawning it](https://github.com/corten-run/corten/pull/3495)), declared under `evidence/boxed-task-plans` (commit `41b4dd2ab7`, this commit's parent) before the host existed.

One fresh c-16 host (Intel Xeon Platinum 8280, 16 vCPUs, Debian 13, kernel 6.12.121), created for this run alone and destroyed after it, capped at 2.0 hours; it ran 1.69 hours. The guest was given the plan commit as its go (its log: `GO` at 00:52:16, first turn at 00:56:09, end at 02:28:43, host clock), checked that its plan directory equals the staged one, and ran `plan.mjs gated multiworker`, `build.sh` and `run.sh` from it. No login was made between the go and the guest's end.

Result (`multiworker/report.md`), complete, all 53 placements read with all their pairs, no failed request in any recorded turn; base `main` at `501a9c66b2`, head `1f64493df1`:

1. A/A: **resolved** (as recorded: median -0.03%, bound +0.13%, lower bound -0.19%; labels swapped: bound +0.20%).
2. The margin (+2%): **pass**. The change, user plus kernel cycles a request: median -0.75%, bound -0.61%, lower bound -1.07%.
3. Diagnostics the plan does not gate: user cycles median -3.11% (bound -2.76%), user instructions -5.83% (bound -5.58%), kernel cycles +0.01% (bound +0.09%).

The plan declared no reduction, so none is read. The A/A resolved, so the predeclared retry (`retry.json`) does not run. The reading does not decide the allocation and the free more a new connection (kind 6).

Files: `multiworker/` is the kit's results directory without the per-turn records (`report.md`, `report.json`, the plan as resolved, the link orders, the run log); `guest/` is the guest's own record (host, commits, the build, plan and run output); `archive-SHA256SUMS` lists every file of the whole archive copied off the host, per-turn records included, and `archive.sha256` the archive's own digest as verified on copy-off; `lifecycle.json` is the host's record from creation to its absence from the account's list.

`../../held-glibc/` is a later disclosure taken on a build host, not part of this run: held connections under glibc's allocator.