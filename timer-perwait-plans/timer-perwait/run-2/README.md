# The predeclared retry of timer-perwait

The retry the plan of the pull request "File a per-core worker's waits by timer step" declared
before its first turn, `../retry.json` (SHA-256
`8fd0680d8f04392d9f8548cebf5cf3670936340cec6941ca5a6149aae4b9d04e`): the same plan with
`retry: true`, so K = 123. It ran once, by the kit in `bench/placement` at the plan's commit
(`9cd81cc305`), after the first run (`../run/`) ended complete with its A/A `not resolved`. The kit
admitted it against the first run's results (`plan.mjs --retry-from`), which were staged as they
had been copied off and checked on the host against the list the first run's tag publishes
(`../run/archive-SHA256SUMS`, 9,743 files); the first report's SHA-256, recorded in this run's
resolved plan, is `ab6bb381556897128ef076ccef76bc1bc2dadffada2d9ce4b3488b40c036542c`.

It ran on a fresh 8-vCPU cloud VM (`c-8`: Intel Xeon Platinum 8168, one thread a core, 8 CPUs,
Debian 13, kernel 6.12.121) with nothing else on it and no login from the guest's start to its
end. Base `2f2f139a92`, head `7e85717354`. The turns took 3.73 hours and the VM lived 3.96, under
its declared cap of 4.5.

| Workload | Outcome | Placements read | Change, median of medians | Change, bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `delaytwo` | complete | change 123 of 123, A/A 123 of 123 | -1.58% | -1.11% | +0.92%, +1.49% | meets +2% |

The figures are user plus kernel cycles a request. The A/A resolved in both directions, and the
change's bound, -1.11%, is under the +2% margin and under zero. The plan declares no reduction,
so no CPU-cost win is read from it.

Context, not a reading: the change's user cycles a request -5.33% (bound -3.86%), its kernel
cycles -0.19% (bound +0.40%), and its user instructions -6.91% (every placement -7.77% to
-5.52%). The A/A's placement medians ran from -12.36% to +17.52% (standard deviation 5.33%), the
change's from -14.94% to +13.70%.

## Files

1. `delaytwo/`: the part's `results/` files as the kit wrote them, with its `plan/` directory
   (`plan/resolved.json` holds the retry's admission).
2. `guest/`: the run's own log, the host record taken before the first turn, `lscpu`, the sibling
   list, the counter check, the commits the checkout held, and the `plan.mjs`, `build.sh` and
   `run.sh` output.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left (14,581). The per-turn records are
   kept outside Git in one archive, `results.tgz`, SHA-256
   `7d364df929b43607fbdb1c73c3a7c017093c2efd42d3f41f0877b13ed9122bce`.