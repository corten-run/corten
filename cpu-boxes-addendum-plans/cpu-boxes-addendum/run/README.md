# The gated run of cpu-boxes-addendum

corten-run/corten#3444's addendum placement run, `../plan.json` (SHA-256
`5ef7926ca09028e70906c457dca1064978c37a6d6030792056e03acc0eaa1212`), run once by the kit in
`bench/placement` at this tag's commit, on a fresh DigitalOcean `c-8` (Intel Xeon Platinum 8358, one
thread a core, 8 CPUs, Debian 13, kernel 6.12.121) with nothing else on it and no login from the
go to the end. Base `e43df9a240`, head `5aa57c2f28`. Both workloads ran on that host, `planwrite`
first; each part's turns took 1.4 hours.

| Workload | Outcome | Placements read | Change, median of medians | Change, bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `planwrite` | complete | change 53 of 53, A/A 53 of 53 | -1.94% | -1.68% | +0.33%, +0.22% | meets +2% |
| `plangzip` | complete | change 53 of 53, A/A 53 of 53 | -0.66% | -0.47% | -0.04%, +0.77% | meets +2% |

The figures are user plus kernel cycles a request. Both A/As resolved. The kit's A/A pilot
diagnostics (not a second gate) read "eligible: yes" for `planwrite` and "eligible: no" for
`plangzip`, whose A/A's 21st to 33rd sorted placement medians, -0.76% to -0.04%, do not hold zero;
its other diagnostics pass. The retry plan was not needed.

Context, not a reading: `planwrite`'s user instructions a request -4.76% (every placement -4.76% to
-4.74%), its user cycles -5.78% (bound -4.99%) and its kernel cycles -0.55% (bound +0.01%).
`plangzip`'s user instructions -0.14% (placements -0.23% to -0.07%), its user cycles -0.82% (bound
-0.40%) and its kernel cycles -0.10% (bound +0.30%).

## Files

1. `planwrite/` and `plangzip/`: each part's `results/` files as the kit wrote them, with its `plan/`
   directory.
2. `guest/`: the run's own log, the host record taken before the first turn, `lscpu`, the counter
   check, the commits the checkout held, and the `plan.mjs`, `build.sh` and `run.sh` output of each
   part.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left (12,631 files). The per-turn records
   (each part's `aa-*`, `change-*`, `layout`, `maps`, `preflight` and `verify` directories) are kept
   outside Git in one archive, `results.tgz`, SHA-256
   `b7224f5124aedc2eb3dcee6589d9a52c0ed836f7ad562e780ac6facd7ff1e975`.
4. Left out because a commit holds it: each part's `probe/`, the probe's source as built, which is
   `git archive` of the plan's `probe.tree` at base and at head beside `../probe/`.
