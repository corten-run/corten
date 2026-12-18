# Worker timer: the tail at saturation

The two screens [Choice 88](../docs/design.md#choice-worker-timer) cites for the tail at 8,000 and
16,000 async connections, its cause, and the policies screened beside it (PA, PD and PDC). Each
ran on one 8-vCPU cloud VM, the server on 4 vCPUs (two cores and their siblings) and the arena's
load generator on the other 4, with the arms alternated each round, 10 s runs (15 s for json), at
256 connections for baseline and json and at 500, 2,000, 4,000, 8,000 and 16,000 for async (`a<n>`).
Main is `0a7aac15e0` (arm `m`, its wait `tokio::time::sleep`); every other arm waits with
`corten::time::sleep`.

1. `first/`: eight rounds on a Xeon Platinum 8280. Arms `p3` (the crate of `8f2ad7d65e`), `pa`
   and `pd` (that crate with `patches/pa` or `patches/pd`), and, besides the rounds, two runs an
   arm of `mx`, `p3x`, `pax` and `pdx`: the same builds with `patches/diag`, which count which
   path ended each wait and time how late each `/delay` wait resumed its handler. `diag.txt` is
   what `diag.py` read from those runs: at 8,000 connections the backstop task ended 93.5% of
   `p3x`'s waits, 8.4 ms late on average.
2. `second/`: nine rounds on a Xeon Platinum 8168. Arms `p3` (`8314ca1ee3`), `pd` (`patches/pd`
   on `8314ca1ee3`) and `pdc` (PD with a 1 ms timer step while the driver ends a worker's waits).
   `gate.py` reads the gate the PDC screen was run for. Its `p3/m` rows reproduce the tail: p99
   1.231 at 8,000 and 1.309 at 16,000.

The screen builds themselves are not kept, and their branches were never pushed: `patches/` holds
what PA, PD and the counters added to the crate, and PDC's change is not kept.

In each folder:

1. `summary.txt`: each arm's means and the paired ratios (geometric means of the rounds' ratios,
   95% intervals, minimum and maximum), as `summarize.py` wrote them; `summary.json`: the same,
   with every round's figures for every arm and profile.
2. `guest.sh`: the script that took the rounds on the VM; `make_ctx.py`: how each arm's build
   context was made from the arena entry (`entry/`, the load generator's image in `ctx/gcannon/`)
   and Corten's source at the arm's commit.
3. `receipts.sha256`: the SHA-256 of the receipts archive as fetched from the VM, which is not
   kept here: `first/` `33c3f81b0e21a52341798524a333a28ca1c9ed0ebb5354b1580a513ef8f04c25`,
   `second/` `8cd1de64e1c41c5eabb1a8f05d284f63e60690a3062905b8c5119b3f7bd3e8ea`.
   `staged.sha256`: the hashes of what was sent to the VM.

Every file is as written. Left out: the receipts archives, the scripts and logs that created,
watched and deleted the VMs and built the images, which name hosts, addresses and local paths.
No file here holds an address other than loopback.
