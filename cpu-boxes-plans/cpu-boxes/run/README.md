# The gated run of cpu-boxes

corten-run/corten#3444's placement run, `../plan.json` (SHA-256
`aaee089ff29ecafa18995456b51a49d4f5df0ac73b28eb5f78bf2ba1c6b1a5f5`), run once by the kit in
`bench/placement` at this tag's commit, on a fresh DigitalOcean `c-8` (Intel Xeon Platinum 8358, one
thread a core, 8 CPUs, Debian 13, kernel 6.12.121) with nothing else on it and no login from the
go to the end. Base `e43df9a240`, head `19eae08208`. Both workloads ran on that host, `planjson`
first; each part's turns took 1.4 hours.

| Workload | Outcome | Placements read | Change, median of medians | Change, bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `planjson` | complete | change 53 of 53, A/A 53 of 53 | -1.36% | -0.64% | +0.40%, +0.23% | meets +2% |
| `unstaged` | complete | change 53 of 53, A/A 53 of 53 | +0.03% | +0.41% | +0.15%, +0.56% | meets +2% |

The figures are user plus kernel cycles a request. Both A/As resolved, and the kit's A/A pilot
diagnostics (not a second gate) read "eligible: yes" for both. The retry plan was not needed.

Context, not a reading: `planjson`'s user instructions a request -4.63% (every placement -4.72% to
-4.52%), its user cycles -3.52% (bound -2.97%) and its kernel cycles -0.49% (bound -0.09%).
`unstaged`'s user instructions +0.12% (placements +0.09% to +0.16%), its user cycles +0.17% (bound
+0.86%) and its kernel cycles -0.25% (bound +0.21%).

## Files

1. `planjson/` and `unstaged/`: each part's `results/` files as the kit wrote them, with its `plan/`
   directory.
2. `guest/`: the run's own log, the host record taken before the first turn, `lscpu`, the counter
   check, the commits the checkout held, and the `plan.mjs`, `build.sh` and `run.sh` output of each
   part.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left (12,629 files). The per-turn records
   (each part's `aa-*`, `change-*`, `layout`, `maps`, `preflight` and `verify` directories) are kept
   outside Git in one archive, `results.tgz`, SHA-256
   `968d8ee35d2f03deafcfc951c86cfea953329ff9e666ed739ffa46bf89077fbe`.
4. Left out because a commit holds it: each part's `probe/`, the probe's source as built, which is
   `git archive` of the plan's `probe.tree` at base and at head.
