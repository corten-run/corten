# The worker timer's measurements (design Choice 88)

The results behind [Choice 88](../docs/design.md#choice-worker-timer), round by round, with the
scripts that took and read them. Each run used one 64-vCPU cloud VM (AMD EPYC 9555P, Linux 7.0),
made for the run and deleted after it: the HttpArena harness, the server on CPUs 0-31 and the load
generator on 32-63, every arm alternated with the others on that VM. The arena entry's sleep was
switched to `corten::time::sleep` for the candidates; every build is PGO and fat LTO.

| Folder | What it read | Commits |
| --- | --- | --- |
| `t1` | The first screen: the first form of the PR, an early hooks build, and the experiment build's arms | main `5c2139ad09`, `b51137a2f2`, `95ad7b4776`, `2ae036b42f` |
| `t2` | The screen on the timer fix, with the experiment build's arms (hooks alone, connection timers alone) | main `5c2139ad09`, `b51137a2f2`, `f5e05bd0df`, `f86e88d60c` |
| `t3` | The step grid (0.05, 0.1 and 0.25 ms) and a real app's heartbeat loops | main `5c2139ad09`, `f5e05bd0df`, `8fcd7f7292` |
| `t4` | The stepped timer against the first form and the hooks without a step, with the stock harness A/B | main `5c2139ad09`, `d2a63038d3`, `b51137a2f2`, `f5e05bd0df` |
| `t5` | This round: the head, the busy floor, the steps again, the previous head, light and idle wakes, system calls counted apart, and the stock harness A/B | main `5d34fe2454`, `2f4f327d33`, `1c05d535d0`, `d2a63038d3` |
| `counted` | The Request Cost kit as the hosted job runs it, on a separate 8-vCPU VM | `2f4f327d33` against `5d34fe2454` |

`summary.md` in each folder is what `scripts/analyze_t1.py` (`t1` to `t4`) or
`scripts/analyze_t5.py` (`t5`) printed from the run's receipts: each arm's mean and half range
across rounds, a 95% interval against main, and, in `t5`, a table of every round. `staged.sha256`
lists the inputs staged on the VM and `receipts.sha256` the SHA-256 of the receipt archive the run
left; the archives are not kept here, since they hold the VM's host name. The arms of each run are
named in its summary; in `t5`, `base` is main, `head` is `2f4f327d33`, `old` is `d2a63038d3`, and
`e-*` are `1c05d535d0` with `CORTEN_EXP_STEP_US` (`e-s100`, `e-s250`) or `CORTEN_EXP_BUSY_US`
(`e-b50`) set, `e-def` with neither.

The scripts: `guest-t1.sh` (runs `t1` to `t4`; it changed between runs, and each run's staged
copy is the `guest.sh` line of its `staged.sha256`), `guest-t5.sh`, `guest-rc.sh` (`counted`),
`observe.py` and `spread.py` (CPU and per-CPU busy sampling the guests run), and the two readers.

The experiment builds `278e54401b` and `63690bb507` are tagged `evidence/278e5440` and
`evidence/63690bb5`; their tag messages give Choice 88 the number 85 it had when they were made.
