# handshake-turns: the second run's reading

The reading of the plan declared under `evidence/handshake-turns-plans-2` (this commit's parent),
of head `ae5f0c8fe9` against base `076bcf5b5a`. Everything here is measured. It is read as
declared: `summarize.py` of the plan, unchanged, over the receipts; nothing was run again.

A third run of the same plan was declared under `evidence/handshake-turns-plans-3` at 22:30:05Z,
while this run was in its sixth round and before its receipts were copied or read, because a fix
to the head (`a8ef5fa867`) changes the measured binary. This reading stands beside that one.

## Verdict

**Not decided.** 54 of the 56 gate cells pass and none misses. Gate 10 (the plain HTTP load's
requests a second in workload C, lower bound >= 0.90) is not decided in both of its cells: the
A/A of that metric lies outside a factor 1.15 of 1 (0.840 to 1.184 on the default runtime, 0.814
to 1.071 on `per_core`), so the base against itself did not read the load alike. The load
generator's own rate varied from trial to trial (the base's eight trials on the default runtime
ran from 104,890 to 157,490 requests a second). The head's lower bounds there were 0.927 and
0.809.

## The run

- VM: a DigitalOcean `c-8` (8 dedicated vCPUs), Intel Xeon Platinum 8168 at 2.70 GHz, Ubuntu
  26.04, Linux 7.0.0-48. Server on CPUs 0 to 3, the established clients on CPU 4, newcomers on 5
  to 7 (5 alone in C, with the load on 6 and 7).
- Created 21:57:56Z, after the plan's tag (21:56:57Z). Preflight done 22:06:55Z. The guest
  finished its last round at 22:49:01Z with exit 0: all 216 burst trials, 72 lone runs and 64
  busy-server trials finished, none unusable. The VM was deleted at 23:16:43Z and confirmed
  absent: 1.313 droplet-hours of the 2.9 hour cap, 0.46 hours of that after the guest finished,
  while the launcher checked the copied receipts file by file.
- Receipts: 3,552 files under a SHA-256 manifest, every one verified after the copy; the archive's
  SHA-256 is in `receipts.sha256`. The archive itself (93 MB) is not in this tag; the files that
  describe the run are under `receipts/`.
- Builds on the VM: rustc 1.100.1, `--locked`; the base's and the head's server binaries have the
  same SHA-256 as the first run's builds of those commits (`receipts/servers.sha256`). The base
  and the head answered the four probe requests identically.

## Gates

Ratios are head/base (and the A/A, the base's image again over the base): the median of the
rounds' ratios with its one-sided 95% bounds. Medians beside them are over the rounds.

| Gate | Workload, cell | Metric | Base median | Head median | Head/base: median [bounds] | A/A: median [bounds] | Gate | Reading |
|---:|---|---|---:|---:|---|---|---|---|
| 1 | A, default 1024 | established p99, first second (ms) | 161.9 | 1.856 | 0.011 [0.011-0.012] | 0.929 [0.733-1.164] | upper <= 0.25 | pass (n=12) |
| 1 | A, default 2048 | established p99, first second (ms) | 331.0 | 2.028 | 0.007 [0.006-0.007] | 0.994 [0.831-1.121] | upper <= 0.25 | pass (n=12) |
| 1 | A, default 4096 | established p99, first second (ms) | 511.8 | 1.929 | 0.004 [0.004-0.005] | 0.884 [0.631-1.326] | upper <= 0.25 | pass (n=12) |
| 1 | A, `per_core` 1024 | established p99, first second (ms) | 155.0 | 8.510 | 0.048 [0.036-0.078] | 1.038 [0.822-1.229] | upper <= 0.25 | pass (n=12) |
| 1 | A, `per_core` 2048 | established p99, first second (ms) | 318.6 | 10.9 | 0.032 [0.028-0.046] | 0.998 [0.780-1.412] | upper <= 0.25 | pass (n=12) |
| 1 | A, `per_core` 4096 | established p99, first second (ms) | 403.9 | 12.6 | 0.032 [0.026-0.043] | 1.039 [0.896-1.180] | upper <= 0.25 | pass (n=12) |
| 2 | A, default 1024 | established requests begun in that second | 4,853 | 6,181 | 1.275 [1.251-1.310] | 1.017 [0.986-1.060] | lower >= 1.05 | pass (n=12) |
| 2 | A, default 2048 | established requests begun in that second | 2,998 | 6,094 | 2.025 [1.888-2.292] | 1.016 [0.866-1.052] | lower >= 1.05 | pass (n=12) |
| 2 | A, default 4096 | established requests begun in that second | 4,073 | 6,121 | 1.492 [1.427-1.644] | 1.028 [0.900-1.221] | lower >= 1.05 | pass (n=12) |
| 2 | A, `per_core` 1024 | established requests begun in that second | 4,838 | 6,125 | 1.268 [1.246-1.338] | 0.992 [0.954-1.108] | lower >= 1.05 | pass (n=12) |
| 2 | A, `per_core` 2048 | established requests begun in that second | 3,360 | 6,020 | 1.801 [1.626-1.947] | 0.935 [0.829-1.051] | lower >= 1.05 | pass (n=12) |
| 2 | A, `per_core` 4096 | established requests begun in that second | 4,154 | 6,032 | 1.445 [1.406-1.479] | 1.006 [0.959-1.049] | lower >= 1.05 | pass (n=12) |
| 3 | A, default 1024 | slowest newcomer (ms) | 509.2 | 535.8 | 1.034 [0.959-1.097] | 0.996 [0.884-1.090] | upper <= 1.25 | pass (n=12) |
| 3 | A, default 1024 | newcomers' mean time to a finished handshake (ms) | 411.3 | 419.3 | 1.004 [0.906-1.111] | 1.027 [0.888-1.118] | upper <= 1.25 | pass (n=12) |
| 3 | A, default 2048 | slowest newcomer (ms) | 996.3 | 1,033 | 1.035 [0.966-1.075] | 1.027 [0.912-1.107] | upper <= 1.25 | pass (n=12) |
| 3 | A, default 2048 | newcomers' mean time to a finished handshake (ms) | 812.4 | 822.2 | 1.001 [0.935-1.034] | 1.000 [0.908-1.081] | upper <= 1.25 | pass (n=12) |
| 3 | A, default 4096 | slowest newcomer (ms) | 1,966 | 1,991 | 1.019 [0.969-1.107] | 1.012 [0.980-1.119] | upper <= 1.25 | pass (n=12) |
| 3 | A, default 4096 | newcomers' mean time to a finished handshake (ms) | 1,609 | 1,638 | 1.000 [0.956-1.067] | 1.030 [0.966-1.100] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 1024 | slowest newcomer (ms) | 518.6 | 545.5 | 1.064 [0.970-1.191] | 1.033 [0.987-1.157] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 1024 | newcomers' mean time to a finished handshake (ms) | 412.8 | 423.2 | 1.020 [0.923-1.063] | 1.009 [0.983-1.074] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 2048 | slowest newcomer (ms) | 1,024 | 1,078 | 1.038 [0.977-1.125] | 0.983 [0.930-1.027] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 2048 | newcomers' mean time to a finished handshake (ms) | 829.6 | 846.4 | 1.014 [0.978-1.093] | 1.005 [0.953-1.046] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 4096 | slowest newcomer (ms) | 2,037 | 2,141 | 1.044 [0.998-1.137] | 1.006 [0.956-1.030] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 4096 | newcomers' mean time to a finished handshake (ms) | 1,605 | 1,687 | 1.047 [0.979-1.082] | 1.002 [0.966-1.037] | upper <= 1.25 | pass (n=12) |
| 4 | A, default 1024 | server CPU seconds | 2.315 | 2.447 | 1.045 [1.013-1.105] | 0.979 [0.956-1.055] | upper <= 1.20 | pass (n=12) |
| 4 | A, default 2048 | server CPU seconds | 3.813 | 3.935 | 1.036 [0.998-1.067] | 0.994 [0.965-1.026] | upper <= 1.20 | pass (n=12) |
| 4 | A, default 4096 | server CPU seconds | 6.271 | 6.897 | 1.103 [1.010-1.119] | 1.003 [0.983-1.031] | upper <= 1.20 | pass (n=12) |
| 4 | A, `per_core` 1024 | server CPU seconds | 2.434 | 2.518 | 1.028 [1.003-1.066] | 0.983 [0.955-1.019] | upper <= 1.20 | pass (n=12) |
| 4 | A, `per_core` 2048 | server CPU seconds | 3.753 | 3.947 | 1.047 [1.020-1.102] | 1.013 [0.954-1.040] | upper <= 1.20 | pass (n=12) |
| 4 | A, `per_core` 4096 | server CPU seconds | 6.652 | 6.970 | 1.041 [1.012-1.095] | 0.984 [0.954-1.031] | upper <= 1.20 | pass (n=12) |
| 5 | A, default 1024 | peak memory (MiB) | 24.8 | 25.5 | 1.010 [1.000-1.057] | 0.986 [0.963-1.000] | upper <= 1.25 | pass (n=12) |
| 5 | A, default 2048 | peak memory (MiB) | 42.1 | 42.8 | 1.019 [0.995-1.052] | 0.997 [0.984-1.045] | upper <= 1.25 | pass (n=12) |
| 5 | A, default 4096 | peak memory (MiB) | 71.5 | 78.0 | 1.097 [1.056-1.115] | 1.010 [0.991-1.018] | upper <= 1.25 | pass (n=12) |
| 5 | A, `per_core` 1024 | peak memory (MiB) | 25.8 | 25.7 | 0.987 [0.955-1.005] | 1.004 [0.969-1.029] | upper <= 1.25 | pass (n=12) |
| 5 | A, `per_core` 2048 | peak memory (MiB) | 41.6 | 42.9 | 1.034 [0.983-1.052] | 1.018 [0.968-1.058] | upper <= 1.25 | pass (n=12) |
| 5 | A, `per_core` 4096 | peak memory (MiB) | 77.8 | 77.4 | 1.000 [0.967-1.034] | 0.981 [0.934-1.010] | upper <= 1.25 | pass (n=12) |
| 6 | lone, default | lone: server CPU a connection (us) | 933.9 | 928.8 | 0.992 [0.967-1.015] | 0.995 [0.954-1.011] | upper <= 1.10 | pass (n=12) |
| 6 | lone, default | lone handshake p50 (ms) | 1.427 | 1.408 | 0.993 [0.976-1.015] | 0.997 [0.965-1.013] | upper <= 1.05 | pass (n=12) |
| 6 | lone, `per_core` | lone: server CPU a connection (us) | 924.0 | 925.0 | 1.007 [0.978-1.022] | 1.006 [0.981-1.018] | upper <= 1.10 | pass (n=12) |
| 6 | lone, `per_core` | lone handshake p50 (ms) | 1.420 | 1.439 | 1.013 [0.992-1.034] | 1.014 [0.998-1.027] | upper <= 1.05 | pass (n=12) |
| 7 | C, default | established p99, first second (ms) | 54.1 | 27.6 | 0.510 [0.401-0.554] | 1.025 [0.956-1.216] | upper <= 1.00 | pass (n=8) |
| 7 | C, `per_core` | established p99, first second (ms) | 44.9 | 22.7 | 0.503 [0.415-0.567] | 0.919 [0.868-1.168] | upper <= 1.00 | pass (n=8) |
| 8 | C, `per_core` | slowest newcomer (ms) | 1,720 | 1,700 | 1.008 [0.968-1.045] | 1.003 [0.958-1.022] | upper <= 1.75 | pass (n=8) |
| 8 | C, `per_core` | newcomers' mean time to a finished handshake (ms) | 1,617 | 1,532 | 0.961 [0.920-1.009] | 1.004 [0.963-1.015] | upper <= 1.25 | pass (n=8) |
| 9 | C, default | slowest newcomer (ms) | 1,713 | 2,267 | 1.335 [1.328-1.352] | 1.000 [0.966-1.017] | upper <= 2.50 | pass (n=8) |
| 9 | C, default | newcomers' mean time to a finished handshake (ms) | 1,600 | 1,573 | 0.982 [0.950-0.996] | 1.001 [0.967-1.016] | upper <= 1.75 | pass (n=8) |
| 10 | C, default | plain HTTP load (2xx/s) | 132,447 | 142,676 | 1.006 [0.927-1.260] | 1.022 [0.840-1.184] | lower >= 0.90 | not decided (A/A outside a factor 1.15 of 1) (n=8) |
| 10 | C, `per_core` | plain HTTP load (2xx/s) | 140,844 | 138,521 | 0.968 [0.809-1.206] | 0.999 [0.814-1.071] | lower >= 0.90 | not decided (A/A outside a factor 1.15 of 1) (n=8) |
| 11 | A, default 1024 | newcomers that did not finish | 0 | 0 | | | head <= base | pass |
| 11 | A, default 2048 | newcomers that did not finish | 0 | 0 | | | head <= base | pass |
| 11 | A, default 4096 | newcomers that did not finish | 0 | 0 | | | head <= base | pass |
| 11 | A, `per_core` 1024 | newcomers that did not finish | 0 | 0 | | | head <= base | pass |
| 11 | A, `per_core` 2048 | newcomers that did not finish | 0 | 0 | | | head <= base | pass |
| 11 | A, `per_core` 4096 | newcomers that did not finish | 0 | 0 | | | head <= base | pass |
| 11 | C, default | newcomers that did not finish | 0 | 0 | | | head <= base | pass |
| 11 | C, `per_core` | newcomers that did not finish | 0 | 0 | | | head <= base | pass |

| C, cell | Metric | Base median | Rules 1 to 3 alone (`y`) median | Head median | `y`/base: median [bounds] | Head/`y`: median [bounds] |
|---|---|---:|---:|---:|---|---|
| default | established p99, first second (ms) | 54.1 | 22.3 | 27.6 | 0.415 [0.368-0.449] | 1.252 [1.152-1.290] |
| default | newcomers' mean time to a finished handshake (ms) | 1,600 | 1,811 | 1,573 | 1.123 [1.103-1.145] | 0.869 [0.828-0.884] |
| default | slowest newcomer (ms) | 1,713 | 2,772 | 2,267 | 1.600 [1.574-1.639] | 0.829 [0.780-0.855] |
| default | plain HTTP load (2xx/s) | 132,447 | 150,344 | 142,676 | 1.066 [0.990-1.202] | 0.999 [0.831-1.174] |
| `per_core` | established p99, first second (ms) | 44.9 | 14.4 | 22.7 | 0.315 [0.282-0.374] | 1.574 [1.470-1.682] |
| `per_core` | newcomers' mean time to a finished handshake (ms) | 1,617 | 1,824 | 1,532 | 1.118 [1.103-1.140] | 0.838 [0.821-0.890] |
| `per_core` | slowest newcomer (ms) | 1,720 | 2,960 | 1,700 | 1.700 [1.683-1.735] | 0.577 [0.564-0.607] |
| `per_core` | plain HTTP load (2xx/s) | 140,844 | 140,649 | 138,521 | 0.987 [0.877-1.169] | 1.003 [0.864-1.121] |

verdict: not decided {'pass': 54, 'not decided': 2} not usable: []

`summary.txt` has every arm's figures for every cell, and `summary.json` every trial's row.