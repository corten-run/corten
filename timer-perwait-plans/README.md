# timer-perwait plan

The placement plan of the pull request "File a per-core worker's waits by timer step" (branch
`perf/timer-perwait`), declared before any of its turns and before its host exists, with the
counts and the screen design Choice 88 cites for the queue by step. The plan runs with the kit in
`bench/placement` at this commit, from a checkout that has the plan's base and head.

| File | What it is |
| --- | --- |
| `timer-perwait/plan.json` | The plan: `delaytwo`, class `delay-shuffled` (K = 82), base `main` at `2f2f139a92`, head `7e85717354`. |
| `timer-perwait/retry.json` | The predeclared retry: the same plan with `retry: true` (K = 123), run only if the first run is complete and its A/A reads `not resolved`. |
| `timer-perwait/probe/` | The probe of the worker-timer plan (`evidence/worker-timer-plans`), unchanged: the multiworker probe with its GET replaced by the arena's async request (a 10 ms wait), on two per-core workers. Both sides have `corten::time`, so both wait with `corten::time::sleep`. |
| `pre-checks/` | The kit's dry-run build and `verify.sh` of `delaytwo` (`DRYRUN=1`, no turn), taken before this commit in a fresh Debian 13 container on a local Linux machine, not on the run's host: the host is created only after this commit is published. |
| `counts/` | Where a wait's instructions go, counted on a local Linux machine (AMD Ryzen 9 9955HX): `count.sh` (the server on two cores and their siblings, the load generator on two more, `/delay/10`, a 10 s run under `perf stat`), each run's counts (`*.stat`) and the load generator's output (`*.gc`), the first batch's lines (`count1.out`), and `prof.py`'s reading of the profiles by symbol, the shares scaled to the count. The profiles themselves are not kept. |
| `screen/` | The five-arm screen on one 8-vCPU cloud VM (Intel Xeon Platinum 8280), ten alternated rounds: `summary.json` and `summary.txt` (every run), `tables.md` and `gate.txt` (the paired ratios against both mains), `rounds.txt` (the saturated steps round by round), `hw.txt` (the hardware counters of two more passes an arm), the host's record, and the scripts that took and read it. `fx-on-head.diff` is the FX arm's change on top of `4e6528ff62`. The receipts archive is given by its SHA-256 (`receipts.sha256`) and not kept, nor are the arms' images. |

The screen's arms: `m`, the commit before `corten::time` (`67df237c33`); `main` (`3fcc18ca9f`);
`ha`, the ring alone (`4e0e021c53`); `head`, the ring with the busy worker's look (`4e6528ff62`,
whose code is the plan's head's but for comments); `hfx`, `head` with FX.

The run: one fresh c-8 host, the change and its A/A on it, capped at 3.0 hours with the last 15
minutes kept for copying the results off. The cap is 3.0 hours and not 2.5 because the same class
took 2.61 hours from setup to end for the worker-timer plan's `delaytwo` (145 minutes of turns;
`evidence/worker-timer-run`), and K is the class's, not the run's to lower.

`node bench/placement/plan.mjs timer-perwait/plan.json` prints the declaration.
