# Worker timer: the 8-vCPU screens

The two screens [Choice 88](../docs/design.md#choice-worker-timer) cites for its arena figures,
round by round, as each screen's guest wrote them. Both ran on one 8-vCPU cloud VM (Intel Xeon
Platinum 8280), the server on CPUs 0-3 and the arena's load generator (gcannon 0.16.1) on 4-7,
ten rounds with the arms alternated, at 256 connections for baseline, limited-conn and json and
2,000 for async, with async also at 4,000 (`async2x`) and 8,000 (`async4x`).

1. `p3/`: the screen of the form the pull request ships (arm `p3`, Corten's connection timers on
   Tokio's) beside the form with the connection's timers in the worker's queue (arm `psafe`), both
   with rustix's safe `timerfd`, against main `f357a37284` (arm `m`). Its `p3/m` rows are the
   figures in Choice 88: async at 2,000 connections answered 14.6% more requests a second at 6.4%
   more CPU a request, and p99 at 8,000 rose 18.3%.
2. `throughput/`: the earlier screen of the form with the connection's timers in the queue and
   libc's `timerfd` calls (arm `p`, the crate's `forbid(unsafe_code)` relaxed for it) and of the
   same with waits due within one step sharing one wake (arm `p2`), against the same main (arm
   `m`). Its `p/m` json row is Choice 88's -2.8%.

In each folder:

1. `summary.txt`: each arm's means and the paired ratios (geometric means of the rounds' ratios,
   95% intervals, minimum and maximum), as `summarize.py` wrote them from the rounds.
2. `summary.json`: the same, with every round's figures for every arm and profile.
3. `receipts/out/`: the guest's whole output. `runs/` holds each round's raw readings
   (`r<round>-<arm>-<profile>.*`: the load generator's report and the server's CPU, thread and
   timing readings); `validation-*.log` the arena's validation of each image; `server-*.lock`
   each server's `Cargo.lock`; `cpus.txt`, `lscpu.txt`, `siblings.txt`, `placement.env`,
   `sysctl.txt`, `kernel.txt` and `docker-version.txt` the machine.
4. `guest.sh` and `summarize.py`: the scripts that took and read the rounds; `estimate.py` and
   `estimate.txt`: the ratios applied to the arena's rows (estimated).
5. `patches/`: what each arm added to main's source for the screen; `entry/` (in
   `throughput/`, used by both): the arena entry the images were built from.
6. `receipts.sha256`: the hash of the receipts archive as fetched; `staged.sha256`: the hashes of
   what was sent to the VM.

Scrubbed: the VM's host name in `kernel.txt` reads `<host>`, and the package manager's log
(`apt.log`), which named the provider's mirrors, is left out. So `kernel.txt`'s line in
`receipts/out/SHA256SUMS` no longer matches, and `apt.log` is listed there but absent; every
other file is as the guest wrote it. Neither screen's receipts hold an address other than
loopback.
