# The gated run of planned-future

The placement run of the pull request "Hold a planned answer's request once in its future"
(branch `perf/planned-future`), `../plan.json` (SHA-256
`8b7cbc893ac7dd62b1f53f8e355ef7b6f0643823e8f75481eca5bff0f77c8119`). The kit in `bench/placement`
at this tag's commit ran it once, on a fresh DigitalOcean `c-16`: Intel Xeon Platinum 8168, 16 CPUs,
Debian 13, kernel 6.12.121. Nothing else ran on the host, and there was no login from the go to the
end. Base `501a9c66b2`, head `37aa37beb0`. `run.sh`, verification and turns, took 1.48 hours.

| Workload | Outcome | Placements read | Change, median of medians | Change, bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `plantext` | complete | change 53 of 53, A/A 53 of 53 | -0.45% | -0.03% | +0.35%, +0.20% | meets +2% |

The figures are user plus kernel cycles a request. The A/A resolved, and the kit's A/A pilot
diagnostics (not a second gate) read "eligible: yes". The retry plan was not needed.

Context, not a reading:

1. User instructions a request: -2.40%, every placement -2.45% to -2.39%.
2. User cycles: -1.71%, bound -0.27%.
3. Kernel cycles: +0.01%, bound +0.18%.

## Files

1. `plantext/`: the part's `results/` files as the kit wrote them, with its `plan/` directory.
2. `guest/`:
   - the run's own log;
   - the host record taken before the first turn;
   - `lscpu` and the counter check;
   - the commits the checkout held;
   - the `plan.mjs`, `build.sh` and `run.sh` output.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left (6,320 files).
   - The per-turn records are kept outside Git in one archive, `results.tgz`, SHA-256
     `fe9523ef79fc63386c167c5769eaaa39b3fe2bed1109dd0edbca3b5c6481bfbd`.
   - They are the part's `aa-*`, `change-*`, `layout`, `maps`, `preflight` and `verify` directories.
4. Left out because a commit holds it: the part's `probe/`, the probe's source as built. It is
   `git archive` of the plan's `probe.tree` at base and at head.
