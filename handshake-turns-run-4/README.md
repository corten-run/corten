# handshake-turns: the fourth run's reading, gate 10 alone

The reading of the plan declared under `evidence/handshake-turns-plans-4` (this commit's parent),
of head `1b32c17d6e` (the pull request's head with `main` merged) against base `501a9c66b2`
(that `main`). Everything here is measured. It is read as declared: `summarize.py` of the plan,
unchanged, over the receipts; nothing was run again.

## Verdict

**Pass.** Gate 10 (the rate of the plain HTTP load that keeps the server busy during a 1,024
TLS burst; head/base lower bound >= 0.90, decided only where both A/A bounds lie within a factor
1.15 of 1) passes on both runtimes, with 16 of 16 rounds in each ratio:

- default runtime: 1.013 [0.973-1.057], A/A 0.972 [0.927-1.024];
- `per_core`: 1.004 [0.993-1.028], A/A 1.007 [0.970-1.054].

The other figures below have no gate here and no verdict; gates 1 to 9 and 11 stand as the
second and third runs read them.

## The run

- VM: a DigitalOcean `c-8` (8 dedicated vCPUs), Intel Xeon Platinum 8280 at 2.70 GHz, Ubuntu
  26.04, Linux 7.0.0-48. Server on CPUs 0 to 3, the established clients on CPU 4, the newcomers
  on 5, the load on 6 and 7.
- Created 00:54:46Z on 2026-12-20, after the plan's tag (00:54:10Z) and after the pull request's
  description gave the plan (00:54:32Z). Preflight done 01:02:50Z. The guest finished its last
  round at 01:35:37Z with exit 0: all 128 trials finished, none unusable, the load outlasted the
  burst in every one. The VM was deleted at 01:36:26Z and confirmed absent: 0.694 droplet-hours
  of the 1.5 hour cap.
- Receipts: 1,705 files under a SHA-256 manifest, every one verified after the copy; the archive's
  SHA-256 is in `receipts.sha256`. The archive itself is not in this tag; the files that describe
  the run are under `receipts/`.
- Builds on the VM: rustc 1.100.1, `--locked` (`receipts/servers.sha256`). The base and the head
  answered the four probe requests identically.

## Figures

Ratios are head/base (and the A/A, the base's image again over the base): the median of the
rounds' ratios with its one-sided 95% bounds (the 12th and 5th of 16). Medians beside them are
over the rounds.

| Gate | Cell | Metric | Base median (lowest to highest) | Head median (lowest to highest) | Head/base: median [bounds] | A/A: median [bounds] | Gate | Reading |
|---:|---|---|---:|---:|---|---|---|---|
| 10 | C, default | plain HTTP load (2xx/s) | 169,259 (149,248 to 188,545) | 168,058 (138,160 to 187,746) | 1.013 [0.973-1.057] | 0.972 [0.927-1.024] | lower >= 0.90, A/A within 1.15 | pass (n=16) |
| 10 | C, `per_core` | plain HTTP load (2xx/s) | 166,913 (156,544 to 187,023) | 167,428 (161,180 to 183,905) | 1.004 [0.993-1.028] | 1.007 [0.970-1.054] | lower >= 0.90, A/A within 1.15 | pass (n=16) |

| Cell | Metric, no gate here | Base median | Head median | Head/base: median [bounds] | A/A: median [bounds] | The third plan's bound |
|---|---|---:|---:|---|---|---|
| C, default | newcomers that did not finish | 0 | 0 | | | gate 11: head <= base |
| C, `per_core` | newcomers that did not finish | 0 | 0 | | | gate 11: head <= base |
| C, default | established p99, first second (ms) | 50.7 | 20.4 | 0.420 [0.384-0.443] | 1.089 [0.927-1.204] | gate 7: upper <= 1.00 |
| C, default | newcomers' mean time to a finished handshake (ms) | 1,361 | 1,298 | 0.971 [0.954-0.999] | 0.983 [0.949-1.001] | gate 9: upper <= 1.75 |
| C, default | slowest newcomer (ms) | 1,444 | 1,886 | 1.337 [1.311-1.371] | 0.984 [0.957-1.002] | gate 9: upper <= 2.50 |
| C, `per_core` | established p99, first second (ms) | 35.8 | 20.2 | 0.548 [0.424-0.596] | 1.113 [0.830-1.390] | gate 7: upper <= 1.00 |
| C, `per_core` | newcomers' mean time to a finished handshake (ms) | 1,356 | 1,281 | 0.951 [0.938-0.990] | 1.003 [0.984-1.006] | gate 8: upper <= 1.25 |
| C, `per_core` | slowest newcomer (ms) | 1,440 | 1,426 | 0.996 [0.985-1.025] | 1.003 [0.985-1.006] | gate 8: upper <= 1.75 |

| Cell | Metric, no gate | Base median | Rules 1 to 3 alone (`y`) median | Head median | `y`/base: median [bounds] | Head/`y`: median [bounds] |
|---|---|---:|---:|---:|---|---|
| C, default | established p99, first second (ms) | 50.7 | 17.2 | 20.4 | 0.347 [0.304-0.364] | 1.184 [1.164-1.245] |
| C, default | newcomers' mean time to a finished handshake (ms) | 1,361 | 1,503 | 1,298 | 1.133 [1.094-1.194] | 0.866 [0.835-0.871] |
| C, default | slowest newcomer (ms) | 1,444 | 2,332 | 1,886 | 1.657 [1.564-1.699] | 0.814 [0.786-0.859] |
| C, default | plain HTTP load (2xx/s) | 169,259 | 166,861 | 168,058 | 0.997 [0.962-1.016] | 1.017 [0.946-1.062] |
| C, `per_core` | established p99, first second (ms) | 35.8 | 11.4 | 20.2 | 0.310 [0.249-0.349] | 1.783 [1.672-1.841] |
| C, `per_core` | newcomers' mean time to a finished handshake (ms) | 1,356 | 1,542 | 1,281 | 1.142 [1.111-1.167] | 0.833 [0.805-0.858] |
| C, `per_core` | slowest newcomer (ms) | 1,440 | 2,439 | 1,426 | 1.708 [1.658-1.755] | 0.584 [0.555-0.591] |
| C, `per_core` | plain HTTP load (2xx/s) | 166,913 | 164,084 | 167,428 | 0.981 [0.940-1.037] | 1.026 [0.986-1.052] |

`summary.txt` has every arm's figures, and `summary.json` every trial's row. `table4.py` (in the
plan's directory) made the tables.