# Growing the descriptor table before serving: the confidence run (run 3)

Evidence for [Choice 34](../docs/design.md#choice-listen-backlog)'s 2026-12-19 revisit and its Not
chosen item on growing the descriptor table before serving
([#3458 Grow the descriptor table before serving, so a connect burst does not stall every worker in accept4](https://github.com/corten-run/corten/pull/3458),
closed). The plan and its decision rule were written into that pull request's description before
the first droplet was requested.

## Host and builds

One DigitalOcean c-8 (8 vCPUs), Ubuntu 26.04, Linux 7.0.0, CPU Intel Xeon Platinum 8168 (Skylake).
The plan asked for a Skylake-class CPU and allowed six tries; `run-3/lifecycle.json` logs each:
a Xeon Platinum 8358 (0.40 min, deleted), an 8280 (0.47 min, deleted), then the 8168, kept. The
guest showed 8 CPUs with no shared threads; the server ran on CPUs 0 to 3 and gcannon 0.16.1 on 4
to 7.

Release builds without PGO of the HttpArena entry in `run-3/entry/` (`run-3/build.sh`), whose
runtime is chosen by `PER_CORE`:

| Arm | What |
|---|---|
| a | `main` at `7d599f84ca`; its table grows from 64 as connections arrive |
| b | the head of #3458 (`24c2e6581f`): the table grown to 65,536 on a blocking thread before the first accept |
| c | b with the cap at 8,192, nothing else changed |
| d | a's image and binary, started by `bash -c 'exec 65535</dev/null; exec 65535<&-; exec /server'`, so the table is grown to 65,536 before the server starts |

Each run read the server's `FDSize` before the load: a 64, b 65,536, c 8,192, d 65,536 in all 336.
All four answered alike on both ports. `run-3/staged.sha256` names the images archive, the fixture
and `guest.sh` as staged; `guest.sh` here is that file.

## Steps

Twelve rounds, arms in an order that rotates each round, a fresh container each run, 10 s each:
`baseline` (256 connections), `async` 1x (2,000) and 2x (4,000), on `per_core` and on the default
runtime, all four arms; then `async` 2x with the connects staggered (gcannon `--ramp 4 --ramp-up 2s`:
one connection a client thread before the window, the other 3,996 evenly over its first 2 s), arms
a and b. After the rounds, two diagnostic trials each of a and b at `async` 2x `per_core`: gcannon
with one change, the timeline's interval set to 10 ms (`run-3/gcannon-diag/Dockerfile`), and
bpftrace counting each worker's accepts in 10 ms bins (`guest.sh`, `diag`).

## Reading

`run-3/summary.txt` is `summarize.py`'s output: medians [min-max] over the rounds per arm, then
each pair's ratio as the geometric mean of per-round ratios with a 95% t-interval (pairs b/a, c/a,
d/a, b/d, c/b, c/d). `run-3/below.py` counts the rounds an arm fell below a. `run-3/diag.json` is
`diag.py`'s reading of the diagnostic trials; `diag2.py` prints the first 40 bins.

The rule's outcome (measured): it held.

1. Rate at `baseline` and `async` 1x against a: not met. `per_core` b 0.954 [0.922-0.986] and
   0.942 [0.910-0.975]; c 0.989 [0.976-1.002] and 0.953 [0.926-0.982]; d 0.970 [0.960-0.979] and
   0.944 [0.905-0.985]; b against d at `baseline` 0.983 [0.955-1.013].
2. `async` 2x `per_core` p99 against a: not met. b 1.215 [1.085-1.361], c 1.304 [1.140-1.492].
   Staggered, b 0.989 [0.965-1.015].
3. `async` 2x `per_core` p99.9 against a: b 0.390 [0.337-0.451], c 0.420 [0.362-0.487]. Staggered,
   b 1.035 [0.971-1.103]; a's own p99.9 was 88.3 ms with the connects together and 28.9 ms
   staggered (medians).

`run-2/` is the earlier run on a Xeon Platinum 8358 (Ice Lake) with arms m (`main` `7d599f84ca`),
b (m's binary with the table grown by the same wrapper) and h (#3458's first commit): its
`summary.txt`, `summarize.py` and the receipts' sha256.

## Receipts

The full receipts (every run's gcannon output, `nstat`, `ss`, cgroup `cpu.stat` and memory, the
diagnostic timelines and bpftrace output, with a `SHA256SUMS` manifest) are not in this tag:

- run 3: `receipts.tgz`, sha256 `cae76e8a45b5b2e6799adb83b366b8a577f5b5185425e686834524abed39a279`
  (6,113 files, checked against the manifest after copy-off)
- run 2: `receipts.tgz`, sha256 `d547f69fce9eea7089c502c4280f4857b66432819064815b6442a17208f71a97`

## Changes from the files as run

`run-3/lifecycle.py` reads the SSH client's folder, the key file and the account's SSH key id from
`OPENSSH_DIR`, `SSH_KEY` and `DO_SSH_KEY_ID` instead of the values it was run with, and a comment in
`run-3/build.sh` names the build host generically. Nothing else differs.
