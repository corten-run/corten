# The gated run of json-size-per-thread-3

corten-run/corten#3428's plan 3, `../plan.json` (SHA-256
`3f760f71f141a38168a176d707a099e47b3eff697742f9109400dd7f799e0549`), run once by the kit in
`bench/placement` at this tag's commit, on a fresh DigitalOcean `c-8` (Intel Xeon Platinum 8280, one
thread a core, 8 CPUs, Debian 13, kernel 6.12.121) with nothing else on it and no login from go to
the end. It took 1.5 hours.

| Workload | Outcome | Change, median of medians | Bound | Lower bound | A/A (as recorded; swapped) | Margin (+2%) |
| --- | --- | ---: | ---: | ---: | --- | --- |
| `rowsmix` | complete | -0.84% | -0.29% | -1.34% | +0.26%, bound +0.78%; -0.24%, bound +0.33%: resolved | pass |

Cycles a request, user and kernel, head against base, K = 53. User instructions a request -0.55%.
The plan declares no reduction, so no CPU-cost win is read.

## Files

1. `rowsmix/`: the part's `results/` files as the kit wrote them and its `plan/` directory.
2. `guest/`: the run's own log, the host record taken before the first turn, `lscpu`, the counter
   check, the commits the checkout held, and the `plan.mjs` and `run.sh` output.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left. The per-turn records are kept
   outside Git in one archive, `results.tgz`, SHA-256
   `a56856b89d879a5301621b1f33a7af6ea646850214fb79b7923ad4427aad8dd5`.
