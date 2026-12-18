# The gated run of idle-buffers

corten-run/corten#3435's placement plan, `../plan.json` (SHA-256
`61d1f2ee20ad42ccae598f7a2230b0765be4341be18b09c24d8bcc7ddd1143a6`), run once by the kit in
`bench/placement` at `f357a37284`, on a fresh DigitalOcean `c-8` (Intel Xeon Platinum 8168, 8
CPUs, Debian 13, kernel 6.12.121) with nothing else on it and no login from the first build to the
end. Base `f357a37284`, head `3c803650a6`. The turns took 3.1 hours. The predeclared retry
(`../retry.json`) was not needed: both workloads ran complete and both A/As resolved.

| Workload | Outcome | Placements read | Change, median of medians | Change, bound | A/A, bound as recorded and swapped | Margin (+2%) |
| --- | --- | --- | ---: | ---: | ---: | --- |
| `multiworker` (two per-core workers) | complete | change 53 of 53, A/A 53 of 53 | -0.22% | +0.47% | +0.63%, +0.36% | meets +2% |
| `unstaged` (one worker, its control) | complete | change 53 of 53, A/A 53 of 53 | -0.34% | +0.14% | +0.49%, +0.38% | meets +2% |

The figures are user plus kernel cycles a request. Both A/As resolved, and the kit's A/A pilot
diagnostics (not a second gate) read "eligible: yes" for both.

Context, not a reading: the change's user instructions a request +0.15% on two workers (bound
+0.22%, lower bound +0.07%) and +0.08% on one (bound +0.09%, lower bound +0.08%). A change turn
answered a median 639,876 requests on base and 639,792 on head in 3 s on two workers, and 306,459
and 307,743 on one.

## Files

1. `multiworker/` and `unstaged/`: each part's `results/` files as the kit wrote them, with its
   `plan/` directory.
2. `guest/`: the run's own log, the host record taken before the first turn, `lscpu`, the sibling
   list, the counter check, the commits the checkout held, and the `plan.mjs`, `build.sh` and
   `run.sh` output of each part.
3. `archive-SHA256SUMS`: the SHA-256 of every file the run left. The per-turn records are kept
   outside Git in one archive, `results.tgz`, SHA-256
   `b7dc855fa8c35436cfb9c581f0e987494288739ae00e323504f05d7906a3e462`.
