# handshake-turns: the third run's reading

The reading of the plan declared under `evidence/handshake-turns-plans-3` (this commit's parent),
of head `7e8e34301b` (the fixed head, before `main` was merged into the pull request) against
base `076bcf5b5a`. Everything here is measured. It is read as declared: `summarize.py` of the
plan, unchanged, over the receipts; nothing was run again.

## Verdict

**Not decided.** 55 of the 56 gate cells pass and none misses. Gate 10 (the plain HTTP load's
requests a second in workload C, lower bound >= 0.90) passes on the default runtime (0.935
[0.920-0.999], A/A 1.007 [0.949-1.041]) and is not decided on `per_core`: the head read 0.955
[0.916-1.052], and the A/A 0.966 [0.862-1.019], whose lower bound is outside a factor 1.15 of 1
(1/0.862 = 1.160).

## The run

- VM: a DigitalOcean `c-8` (8 dedicated vCPUs), Intel Xeon Platinum 8280 at 2.70 GHz, Ubuntu
  26.04, Linux 7.0.0-48. Server on CPUs 0 to 3, the established clients on CPU 4, newcomers on 5
  to 7 (5 alone in C, with the load on 6 and 7).
- Created 23:23:50Z on 2026-12-19, after the plan's tag (22:30:05Z). Preflight done 23:33:09Z.
  The guest finished its last round at 00:14:42Z with exit 0: all 216 burst trials, 72 lone runs
  and 64 busy-server trials finished, none unusable. The VM was deleted at 00:36:38Z and
  confirmed absent: 1.213 droplet-hours of the 2.9 hour cap, 0.37 hours of that after the guest
  finished, while the launcher checked the copied receipts file by file.
- Receipts: 3,552 files under a SHA-256 manifest, every one verified after the copy; the archive's
  SHA-256 is in `receipts.sha256`. The archive itself (93 MB) is not in this tag; the files that
  describe the run are under `receipts/`.
- Builds on the VM: rustc 1.100.1, `--locked`. The base's server binary has the same SHA-256 as
  in the first and second runs; the head's is new (`receipts/servers.sha256`). The base and the
  head answered the four probe requests identically.

## Gates

Ratios are head/base (and the A/A, the base's image again over the base): the median of the
rounds' ratios with its one-sided 95% bounds. Medians beside them are over the rounds.

| Gate | Workload, cell | Metric | Base median | Head median | Head/base: median [bounds] | A/A: median [bounds] | Gate | Reading |
|---:|---|---|---:|---:|---|---|---|---|
| 1 | A, default 1024 | established p99, first second (ms) | 176.6 | 1.908 | 0.011 [0.010-0.012] | 1.009 [0.876-1.189] | upper <= 0.25 | pass (n=12) |
| 1 | A, default 2048 | established p99, first second (ms) | 367.0 | 2.142 | 0.006 [0.006-0.007] | 0.985 [0.881-1.165] | upper <= 0.25 | pass (n=12) |
| 1 | A, default 4096 | established p99, first second (ms) | 483.1 | 2.051 | 0.004 [0.003-0.005] | 1.306 [0.924-1.833] | upper <= 0.25 | pass (n=12) |
| 1 | A, `per_core` 1024 | established p99, first second (ms) | 171.6 | 7.484 | 0.045 [0.032-0.053] | 0.877 [0.758-1.352] | upper <= 0.25 | pass (n=12) |
| 1 | A, `per_core` 2048 | established p99, first second (ms) | 381.5 | 11.0 | 0.028 [0.021-0.037] | 0.898 [0.726-1.155] | upper <= 0.25 | pass (n=12) |
| 1 | A, `per_core` 4096 | established p99, first second (ms) | 521.4 | 15.0 | 0.023 [0.019-0.042] | 1.090 [0.731-1.397] | upper <= 0.25 | pass (n=12) |
| 2 | A, default 1024 | established requests begun in that second | 4,778 | 6,162 | 1.287 [1.257-1.295] | 0.987 [0.950-1.040] | lower >= 1.05 | pass (n=12) |
| 2 | A, default 2048 | established requests begun in that second | 2,679 | 6,078 | 2.253 [1.945-2.443] | 0.951 [0.837-1.078] | lower >= 1.05 | pass (n=12) |
| 2 | A, default 4096 | established requests begun in that second | 3,732 | 6,110 | 1.645 [1.409-1.718] | 0.968 [0.830-1.009] | lower >= 1.05 | pass (n=12) |
| 2 | A, `per_core` 1024 | established requests begun in that second | 4,838 | 6,124 | 1.263 [1.195-1.292] | 0.983 [0.928-1.059] | lower >= 1.05 | pass (n=12) |
| 2 | A, `per_core` 2048 | established requests begun in that second | 2,808 | 6,027 | 2.128 [1.790-2.408] | 1.007 [0.855-1.174] | lower >= 1.05 | pass (n=12) |
| 2 | A, `per_core` 4096 | established requests begun in that second | 3,827 | 5,999 | 1.586 [1.470-1.699] | 0.971 [0.905-1.107] | lower >= 1.05 | pass (n=12) |
| 3 | A, default 1024 | slowest newcomer (ms) | 501.5 | 512.9 | 1.023 [0.947-1.113] | 1.014 [0.930-1.054] | upper <= 1.25 | pass (n=12) |
| 3 | A, default 1024 | newcomers' mean time to a finished handshake (ms) | 402.3 | 396.6 | 1.002 [0.915-1.078] | 1.013 [0.933-1.072] | upper <= 1.25 | pass (n=12) |
| 3 | A, default 2048 | slowest newcomer (ms) | 1,009 | 991.7 | 0.989 [0.957-1.036] | 0.999 [0.940-1.087] | upper <= 1.25 | pass (n=12) |
| 3 | A, default 2048 | newcomers' mean time to a finished handshake (ms) | 791.1 | 795.2 | 1.003 [0.950-1.035] | 0.973 [0.931-1.064] | upper <= 1.25 | pass (n=12) |
| 3 | A, default 4096 | slowest newcomer (ms) | 1,969 | 2,043 | 1.033 [0.985-1.064] | 0.985 [0.953-1.013] | upper <= 1.25 | pass (n=12) |
| 3 | A, default 4096 | newcomers' mean time to a finished handshake (ms) | 1,641 | 1,641 | 1.010 [0.949-1.074] | 0.925 [0.908-1.003] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 1024 | slowest newcomer (ms) | 575.1 | 544.7 | 0.935 [0.865-1.020] | 0.980 [0.891-1.050] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 1024 | newcomers' mean time to a finished handshake (ms) | 428.7 | 406.9 | 1.011 [0.904-1.032] | 1.005 [0.957-1.081] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 2048 | slowest newcomer (ms) | 1,039 | 1,074 | 1.077 [0.993-1.125] | 0.990 [0.930-1.075] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 2048 | newcomers' mean time to a finished handshake (ms) | 773.6 | 841.6 | 1.028 [0.989-1.113] | 0.983 [0.912-1.078] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 4096 | slowest newcomer (ms) | 2,002 | 2,110 | 1.052 [0.967-1.093] | 1.000 [0.948-1.021] | upper <= 1.25 | pass (n=12) |
| 3 | A, `per_core` 4096 | newcomers' mean time to a finished handshake (ms) | 1,575 | 1,652 | 1.059 [0.970-1.093] | 0.963 [0.917-1.091] | upper <= 1.25 | pass (n=12) |
| 4 | A, default 1024 | server CPU seconds | 2.363 | 2.561 | 1.080 [1.016-1.102] | 1.012 [0.954-1.076] | upper <= 1.20 | pass (n=12) |
| 4 | A, default 2048 | server CPU seconds | 3.920 | 4.052 | 1.051 [1.020-1.095] | 1.010 [1.003-1.019] | upper <= 1.20 | pass (n=12) |
| 4 | A, default 4096 | server CPU seconds | 6.669 | 7.096 | 1.073 [1.015-1.119] | 0.994 [0.981-1.102] | upper <= 1.20 | pass (n=12) |
| 4 | A, `per_core` 1024 | server CPU seconds | 2.536 | 2.668 | 1.058 [1.024-1.105] | 1.011 [0.971-1.051] | upper <= 1.20 | pass (n=12) |
| 4 | A, `per_core` 2048 | server CPU seconds | 4.022 | 4.137 | 1.024 [1.016-1.052] | 0.998 [0.974-1.020] | upper <= 1.20 | pass (n=12) |
| 4 | A, `per_core` 4096 | server CPU seconds | 6.697 | 7.195 | 1.076 [1.033-1.123] | 1.019 [0.981-1.071] | upper <= 1.20 | pass (n=12) |
| 5 | A, default 1024 | peak memory (MiB) | 24.6 | 25.5 | 1.031 [1.001-1.048] | 0.998 [0.978-1.034] | upper <= 1.25 | pass (n=12) |
| 5 | A, default 2048 | peak memory (MiB) | 42.3 | 43.3 | 1.024 [1.006-1.047] | 0.998 [0.988-1.007] | upper <= 1.25 | pass (n=12) |
| 5 | A, default 4096 | peak memory (MiB) | 72.3 | 78.0 | 1.074 [1.047-1.087] | 1.009 [0.984-1.034] | upper <= 1.25 | pass (n=12) |
| 5 | A, `per_core` 1024 | peak memory (MiB) | 25.7 | 25.7 | 1.007 [0.979-1.024] | 1.003 [0.987-1.033] | upper <= 1.25 | pass (n=12) |
| 5 | A, `per_core` 2048 | peak memory (MiB) | 43.6 | 42.7 | 0.999 [0.961-1.025] | 1.012 [0.972-1.022] | upper <= 1.25 | pass (n=12) |
| 5 | A, `per_core` 4096 | peak memory (MiB) | 75.8 | 77.8 | 1.015 [1.003-1.036] | 1.009 [0.963-1.055] | upper <= 1.25 | pass (n=12) |
| 6 | lone, default | lone: server CPU a connection (us) | 983.1 | 987.3 | 1.004 [0.990-1.019] | 1.010 [0.992-1.026] | upper <= 1.10 | pass (n=12) |
| 6 | lone, default | lone handshake p50 (ms) | 1.503 | 1.506 | 1.000 [0.992-1.014] | 1.004 [0.988-1.010] | upper <= 1.05 | pass (n=12) |
| 6 | lone, `per_core` | lone: server CPU a connection (us) | 989.2 | 979.2 | 0.993 [0.988-0.998] | 0.996 [0.980-1.005] | upper <= 1.10 | pass (n=12) |
| 6 | lone, `per_core` | lone handshake p50 (ms) | 1.519 | 1.513 | 0.996 [0.992-1.004] | 0.993 [0.991-1.008] | upper <= 1.05 | pass (n=12) |
| 7 | C, default | established p99, first second (ms) | 59.1 | 23.4 | 0.420 [0.334-0.474] | 1.108 [0.802-1.233] | upper <= 1.00 | pass (n=8) |
| 7 | C, `per_core` | established p99, first second (ms) | 41.5 | 22.5 | 0.539 [0.442-0.618] | 1.407 [0.947-2.039] | upper <= 1.00 | pass (n=8) |
| 8 | C, `per_core` | slowest newcomer (ms) | 1,582 | 1,509 | 0.971 [0.945-1.019] | 0.966 [0.917-1.015] | upper <= 1.75 | pass (n=8) |
| 8 | C, `per_core` | newcomers' mean time to a finished handshake (ms) | 1,489 | 1,311 | 0.913 [0.866-0.982] | 0.957 [0.884-1.019] | upper <= 1.25 | pass (n=8) |
| 9 | C, default | slowest newcomer (ms) | 1,565 | 2,222 | 1.442 [1.343-1.508] | 0.953 [0.925-1.036] | upper <= 2.50 | pass (n=8) |
| 9 | C, default | newcomers' mean time to a finished handshake (ms) | 1,468 | 1,471 | 1.013 [0.968-1.074] | 0.952 [0.907-1.035] | upper <= 1.75 | pass (n=8) |
| 10 | C, default | plain HTTP load (2xx/s) | 140,969 | 138,149 | 0.935 [0.920-0.999] | 1.007 [0.949-1.041] | lower >= 0.90 | pass (n=8) |
| 10 | C, `per_core` | plain HTTP load (2xx/s) | 137,019 | 132,336 | 0.955 [0.916-1.052] | 0.966 [0.862-1.019] | lower >= 0.90 | not decided (A/A outside a factor 1.15 of 1) (n=8) |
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
| default | established p99, first second (ms) | 59.1 | 20.3 | 23.4 | 0.356 [0.261-0.400] | 1.156 [1.121-1.243] |
| default | newcomers' mean time to a finished handshake (ms) | 1,468 | 1,680 | 1,471 | 1.125 [1.094-1.246] | 0.879 [0.846-0.942] |
| default | slowest newcomer (ms) | 1,565 | 2,593 | 2,222 | 1.635 [1.592-1.792] | 0.852 [0.834-0.931] |
| default | plain HTTP load (2xx/s) | 140,969 | 141,088 | 138,149 | 0.976 [0.953-1.039] | 0.968 [0.945-0.980] |
| `per_core` | established p99, first second (ms) | 41.5 | 13.1 | 22.5 | 0.325 [0.240-0.373] | 1.754 [1.600-1.844] |
| `per_core` | newcomers' mean time to a finished handshake (ms) | 1,489 | 1,695 | 1,311 | 1.132 [1.095-1.212] | 0.774 [0.754-0.854] |
| `per_core` | slowest newcomer (ms) | 1,582 | 2,762 | 1,509 | 1.738 [1.684-1.811] | 0.548 [0.529-0.583] |
| `per_core` | plain HTTP load (2xx/s) | 137,019 | 134,744 | 132,336 | 0.995 [0.933-1.060] | 0.984 [0.901-1.033] |

verdict: not decided {'pass': 55, 'not decided': 1} not usable: []

`summary.txt` has every arm's figures for every cell, and `summary.json` every trial's row.