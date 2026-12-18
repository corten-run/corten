# The gated run of json-size-per-thread-2

corten-run/corten#3428's amended plan, `../plan.json` (SHA-256
`3dbe8cd48067067f9caf6f6ee46a4be11d54c1ddcb4f6fde4b59743b2ca40eed`), run once by the kit in
`bench/placement` at this tag's commit, on a fresh DigitalOcean `c-8` (Intel Xeon Platinum 8358, one
thread a core, 8 CPUs, Debian 13, kernel 6.12.121) with nothing else on it and no login from the
first build to the end. It took 1.6 hours.

| Workload | Outcome | Placements read | Change, median of medians | A/A, median of medians | Margin (+2%) |
| --- | --- | --- | ---: | ---: | --- |
| `rowsmix` | incomplete | change 51 of 53, A/A 52 of 53 | -1.19% | +0.09% | no bound: does not pass |

Three placements failed a turn and have no reading: `change-rowsmix` p005 and p016 and `aa-rowsmix`
p047. In each, one of the two per-core workers served no request in a turn (the kit's check that
each serves at least 10% of them), on a base binary each time; `rowsmix/failed/` keeps those turns'
worker counts. The kit runs nothing again, so neither comparison has a bound, and the margin reads
"no bound". The placements that were read are context, not a reading: user instructions a request
-0.26% (every placement -0.41% to -0.23%).

## Files

1. `rowsmix/`: the part's `results/` files as the kit wrote them, its `plan/` directory, and
   `failed/`, the tools logs of the three failed placements.
2. `guest/`: the run's own log, the host record taken before the first turn, `lscpu`, the counter
   check, the commits the checkout held, and the `plan.mjs` and `run.sh` output.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left. The per-turn records are kept
   outside Git in one archive, `results.tgz`, SHA-256
   `7dfe21fa23a43287844ea4fbf23354604ee88062c590bb21d619ca1d6f0d2a6d`.
