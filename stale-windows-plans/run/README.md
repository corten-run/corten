# The gated runs of stale-windows

Both workloads of `../stale-windows/plan.json` (SHA-256
`f142210a3a9cdc9aedee59b90006a2450ac499136485043eadcffdd2d5d4f5e5`), the placement run of
[#3601 Give a kept answer past its lifetime within its stale windows](https://github.com/corten-run/corten/pull/3601).
`../drive.sh` ran each once, one after the other, on a fresh DigitalOcean `c-16`: Intel Xeon Platinum
8280, 16 CPUs, Debian 13, kernel 6.12.122. The kit is `bench/placement` at the plans' commit
(`93b4383a63`). Base `0561029779`, head `37f617f4d4`.

| Workload | Outcome | Placements read | Change, median of medians | Change, bound | Change, lower bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | ---: | ---: | ---: | --- | --- |
| `kept` | complete | change 53 of 53, A/A 53 of 53 | +0.17% | +0.52% | -0.20% | -0.01%, +0.56% | meets +2% |
| `plain` | complete | change 53 of 53, A/A 53 of 53 | -0.03% | +0.15% | -0.80% | +0.27%, +0.32% | meets +2% |

The figures are user plus kernel cycles a request. Both A/As resolved, so neither retry plan was
allowed or run. wrk reported no failed request in any recorded turn, and each `verify.log` reads
"159 placements answer as their unpadded binary".

The kit's A/A pilot diagnostics, which are not a second gate, read "eligible: yes" for `plain` and
"eligible: no" for `kept`: zero is outside the A/A's -0.55% to -0.01% as recorded.

Context, not a reading: user instructions a request rose 0.01% on both workloads.

Neither workload reads an answer given past its lifetime.

## Files

1. `kept/`, `plain/`: each part's `results/` files as the kit wrote them, with its `plan/` directory.
2. `guest/`: the host record taken before the first turn, the kit's commit, the times and exit codes,
   and the output of the dry runs, `plan.mjs`, `build.sh` and `run.sh`.
3. `archive-SHA256SUMS`: the SHA-256 of all 12,608 files in the archive of both runs, which also holds
   the per-turn records (`aa-*`, `change-*`, `layout`, `maps`, `preflight`, `probe` and `verify`). It is
   `stale-windows-run.tar.gz`, 2,848,387 bytes, SHA-256
   `3959bf82b9e7f9d07feed7bd9b98b4ac7b391a1b00ecf0099874f243f502d316`, in the
   [corten-evidence release](https://github.com/corten-run/corten-evidence/releases/tag/stale-windows-run).
4. Left out of both: the host's package-install and setup logs, the link captures and the built
   binaries, whose SHA-256 sums are in each part's `sha256.txt`.
