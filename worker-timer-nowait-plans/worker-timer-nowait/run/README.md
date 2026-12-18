# The gated run of worker-timer-nowait

corten-run/corten#3366's no-wait control, `../plan.json` (SHA-256
`271b2c78a0227d32cc86ac444be66ba8d1593e2259be4be0459872b8909d5354`), run once by the kit in
`bench/placement` at this tag's commit, on a fresh DigitalOcean `c-8` (Intel Xeon Platinum 8168, one
thread a core, 8 CPUs, Debian 13, kernel 6.12.121) with nothing else on it and no login from the
first build to the end. Base `f357a37284`, head `4de78e63f0`. The turns took 1.5 hours.

| Workload | Outcome | Placements read | Change, median of medians | Change, bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `multiworker` | complete | change 53 of 53, A/A 53 of 53 | +0.18% | +0.72% | +0.49%, +0.35% | meets +2% |

The figures are user plus kernel cycles a request. The A/A resolved, and the kit's A/A pilot
diagnostics (not a second gate) read "eligible: yes".

Context, not a reading: the change's user instructions a request +0.37% (bound +0.53%, lower bound
+0.21%; placements -0.63% to +1.44%), its user cycles +0.04% (bound +2.01%) and its kernel cycles
+0.08% (bound +0.51%). In the change's recorded turns the smaller of the two workers served 33.0% or more of a
turn's requests on base (median 46.4%) and 32.3% or more on head (median 45.9%), above the kit's 10%
floor, and a turn answered a median 651,244 requests on base and 652,975 on head in 3 s.

## Files

1. `multiworker/`: the part's `results/` files as the kit wrote them, with its `plan/` directory.
2. `guest/`: the run's own log, the host record taken before the first turn, `lscpu`, the sibling
   list, the counter check, the commits the checkout held, and the `plan.mjs`, `build.sh` and
   `run.sh` output.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left. The per-turn records are kept
   outside Git in one archive, `results.tgz`, SHA-256
   `309d13509d7655c7d801b476c100b982db0a59d60dbcd845a5c3a6630e172ae5`.
