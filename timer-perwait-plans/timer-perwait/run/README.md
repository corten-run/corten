# The gated run of timer-perwait

The plan of the pull request "File a per-core worker's waits by timer step", `../plan.json`
(SHA-256 `fceb5925c60ed649d7754bed6622acfe8566e9df9422b19fcb2863b6fce6d411`), run once by the kit
in `bench/placement` at the plan's commit (`9cd81cc305`), on a fresh 8-vCPU cloud VM (`c-8`:
Intel Xeon Platinum 8168, one thread a core, 8 CPUs, Debian 13, kernel 6.12.121) with nothing else
on it and no login from the guest's start to its end. Base `2f2f139a92`, head `7e85717354`. The
turns took 2.44 hours and the VM lived 2.62, under its declared cap of 3.0.

| Workload | Outcome | Placements read | Change, median of medians | Change, bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `delaytwo` | complete | change 82 of 82, A/A 82 of 82 | -1.67% | +0.72% | +0.61%, +2.23% | not resolved: does not pass |

The figures are user plus kernel cycles a request. **The A/A did not resolve**: with its labels
swapped its bound is +2.23%, over the +2% margin (as recorded it is +0.61%, and zero is inside
its interval, -2.02% to +0.61%). So the run reads nothing for the change, whose own bound,
+0.72%, is under the margin. The plan's predeclared retry (`../retry.json`, K = 123) is the next
step this reading names; it is not in this directory because it had not been run when this was
kept.

Context, not a reading: the change's user cycles a request -4.56% (bound -0.93%), its kernel
cycles -0.09% (bound +0.91%), and its user instructions -6.92% (every placement -7.61% to
-5.81%). The A/A's placement medians ran from -11.57% to +19.58% (standard deviation 6.42%), the
change's from -13.80% to +13.77%.

## Files

1. `delaytwo/`: the part's `results/` files as the kit wrote them, with its `plan/` directory.
2. `guest/`: the run's own log, the host record taken before the first turn, `lscpu`, the sibling
   list, the counter check, the commits the checkout held, and the `plan.mjs`, `build.sh` and
   `run.sh` output.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left (9,743). The per-turn records are
   kept outside Git in one archive, `results.tgz`, SHA-256
   `b112bb088b7fc664747c1732216111589d581dd8f04441d3b279c4dd01a0fa9a`.