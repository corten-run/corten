# The gated run of planned-future-2

The addendum placement run of the pull request "Hold a planned answer's request once in its
future" (branch `perf/planned-future`), `../plan.json` (SHA-256
`991017812e0f2a69e1da11fdefb8a587c46619158798ecda68d6e473bbe5a7a3`). The kit in `bench/placement`
at this tag's commit ran it once, on a fresh DigitalOcean `c-16`: Intel Xeon Platinum 8280, 16 CPUs,
Debian 13, kernel 6.12.121. Nothing else ran on the host, and there was no login from the go to the
end. Base `501a9c66b2`, head `37aa37beb0`. `run.sh`, verification and turns, took 1.43 hours.

| Workload | Outcome | Placements read | Change, median of medians | Change, bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `planwrite` | complete | change 53 of 53, A/A 53 of 53 | -0.70% | -0.43% | +0.57%, +0.01% | meets +2% |

The figures are user plus kernel cycles a request. The A/A resolved, and the kit's A/A pilot
diagnostics (not a second gate) read "eligible: yes". The retry plan was not needed. The report
lists no problems, wrk reported no failed request in any turn, and `verify.log` reads "159
placements answer as their unpadded binary".

Context, not a reading:

1. User instructions a request: -1.58%, every placement -1.59% to -1.58%.
2. User cycles: -1.95%, bound -1.02%.
3. Kernel cycles: -0.16%, bound +0.28%.

An earlier host for this plan was destroyed before its go, when its staging check timed out; no
turn ran there.

## Files

1. `planwrite/`: the part's `results/` files as the kit wrote them, with its `plan/` directory.
2. `guest/`:
   - the run's own log;
   - the host record taken before the first turn;
   - `lscpu` and the counter check;
   - the commits the checkout held;
   - the `plan.mjs`, `build.sh` and `run.sh` output.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left (6,328 files).
   - The per-turn records are kept outside Git in one archive, `results.tgz`, SHA-256
     `042491ac8916f262698d4cdcfb9c71c56b503809fbfc11fe1aa3ce379f18e090`.
   - They are the part's `aa-*`, `change-*`, `layout`, `maps`, `preflight` and `verify` directories.
4. Left out because a commit holds it: the part's `probe/`, the probe's source as built. It is
   `git archive` of the plan's `probe.tree` at base and at head, with `../probe/`.