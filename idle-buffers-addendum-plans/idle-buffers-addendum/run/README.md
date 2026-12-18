# The gated run of idle-buffers-addendum

corten-run/corten#3435's addendum placement plan, `../plan.json` (SHA-256
`10fa419bf00af0fe641cfdf6cf8072d1bcdad2ea5c0a45a2286cb53d983a9ae0`), run once by the kit in
`bench/placement` at `5c80bf6485`, on a fresh DigitalOcean `c-8` (Intel Xeon Platinum 8168, 8
CPUs, Debian 13, kernel 6.12.121) with nothing else on it and no login from the first build to the
end. Base `5c80bf6485`, head `39d967d4cf`. The turns took 1.5 hours. No retry was declared.

| Workload | Outcome | Placements read | Change, median of medians | Change, bound | Change, lower bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | ---: | ---: | ---: | ---: | --- |
| `turnover` (`Connection: close`, one worker) | complete | change 53 of 53, A/A 53 of 53 | +0.53% | +0.64% | +0.07% | +0.75%, +0.27% | meets +2% |

The figures are user plus kernel cycles a request. The A/A resolved, and the kit's A/A pilot
diagnostics (not a second gate) read "eligible: yes".

Context, not a reading: the change's user instructions a request +0.33% (bound +0.46%, lower bound
+0.17%), user cycles +1.97% (bound +2.59%), kernel cycles +0.15% (bound +0.32%).

## Files

1. `turnover/`: the part's `results/` files as the kit wrote them, with its `plan/` directory.
2. `guest/`: the run's own log, the host record taken before the first turn, `lscpu`, the sibling
   list, the counter check, the commits the checkout held, and the `plan.mjs`, `build.sh` and
   `run.sh` output.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left. The per-turn records are kept
   outside Git in one archive, `results.tgz`, SHA-256
   `6f9eaf6c2bc2f2da4629cba9ac99705f66daea540ef14d8a60384a71623d6dca`.