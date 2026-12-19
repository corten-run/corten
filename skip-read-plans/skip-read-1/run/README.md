# skip-read-1: the gated runs

The readings of the placement plan `skip-read-1` ([#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462)), declared under `evidence/skip-read-plans` (commit `75a04161e9`, this commit's parent) before either host existed. Each workload ran on a fresh c-16 host of its own (Intel Xeon Platinum 8168, 16 vCPUs, Debian 13, kernel 6.12.121), created for it alone and destroyed after it. Each guest was given the plan commit as its go, checked that its plan directory equals the staged one, and ran `plan.mjs gated <workload>`, `build.sh` and `run.sh` from it. No login was made between the go and the guest's end.

Both read the margin only (+2% in user plus kernel cycles a request); no reduction is claimed.

1. `unstaged` (`ordinary-shuffled`, K = 53, cap 2.0 h, host 1.54 h): complete, all 53 placements read with all their pairs. A/A **resolved** (median +0.00%, bound +0.35%, swapped bound +0.52%). The change: median -0.88%, bound -0.45%, lower bound -1.24%: **meets +2%**. User instructions -2.01%.
2. `pipelined` (`pipeline-shuffled`, K = 62, cap 2.5 h, host 2.17 h): complete, all 62 placements read with all their pairs. A/A **resolved** (median +0.05%, bound +0.62%, swapped bound +0.51%). The change: median +0.82%, bound +1.43%, lower bound -0.02%: **meets +2%**. User instructions +0.07%; kernel cycles +1.03% (bound +1.30%, lower bound +0.64%), a diagnostic the plan does not gate.

Both A/As resolved, so the predeclared retry (`retry.json`) does not run.

Files, for each workload: `results/` is the kit's results directory without the per-turn records (`report.md`, `report.json`, the plan as resolved, the link orders, the run log); `guest/` is the guest's own record; `archive-SHA256SUMS` lists every file of the whole archive copied off the host, per-turn records included, and `archive.sha256` the archive's own digest as verified on copy-off.