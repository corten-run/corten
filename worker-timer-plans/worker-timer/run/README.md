# The gated run of worker-timer

corten-run/corten#3366's plan, `../plan.json` (SHA-256
`acddb4e14999b500ac7548cb0eb6fd903be6ad4e690dabc0cba7b01ebb6ca3bb`), run once by the kit in
`bench/placement` at this tag's commit, on a fresh DigitalOcean `c-8` (Intel Xeon Platinum 8168, one
thread a core, 8 CPUs, Debian 13, kernel 6.12.121) with nothing else on it and no login from the
first build to the end. Base `f357a37284`, head `e368f29f9e`. The turns took 2.4 hours.

| Workload | Outcome | Placements read | Change, median of medians | Change, bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `delaytwo` | complete | change 82 of 82, A/A 82 of 82 | -1.43% | -0.69% | +1.99%, +0.06% | meets +2% |

The figures are user plus kernel cycles a request. The A/A resolved, but its as-recorded bound,
+1.99%, is just under the margin, and the kit's A/A pilot diagnostics (not a second gate) read
"eligible: no", because zero is not inside the A/A's interval as recorded (+0.05% to +1.99%).

Context, not a reading: the change's user cycles a request +5.23% (bound +6.65%) and user
instructions +8.55% (every placement +7.47% to +10.11%), and its kernel cycles -3.98% (bound
-3.43%). Each of the two workers served 12.9% or more of every recorded turn's requests (median
42.3% for the smaller), and head answered a median 18,077 requests a 3 s turn against base's 16,572.

## Files

1. `delaytwo/`: the part's `results/` files as the kit wrote them, with its `plan/` directory.
2. `guest/`: the run's own log, the host record taken before the first turn, `lscpu`, the sibling
   list, the counter check, the commits the checkout held, and the `plan.mjs`, `build.sh` and
   `run.sh` output.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left. The per-turn records are kept
   outside Git in one archive, `results.tgz`, SHA-256
   `d4ec1a8eb82076948d9d705845802736849a015262ac020ebe370625aca8f7f0`.
