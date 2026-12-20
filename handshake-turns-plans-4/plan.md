# handshake-turns: the fourth plan, the busy server's plain load alone

Fourth declaration, made before its VM exists. The second and third runs (tags
`evidence/handshake-turns-run-2` and `evidence/handshake-turns-run-3`) read every gate of the
third plan. All passed in both but gate 10, the rate of the plain HTTP load that keeps the server
busy in workload C (head/base lower bound >= 0.90, decided only where the A/A's bounds lie within
a factor 1.15 of 1), which is not decided:

| Run, head | Runtime | Head/base [bounds], K = 8 | A/A [bounds] | Read |
|---|---|---|---|---|
| 2, `ae5f0c8fe9` | default | 1.006 [0.927-1.260] | 1.022 [0.840-1.184] | not decided (A/A outside 1.15) |
| 2, `ae5f0c8fe9` | `per_core` | 0.968 [0.809-1.206] | 0.999 [0.814-1.071] | not decided (A/A outside 1.15) |
| 3, `7e8e34301b` | default | 0.935 [0.920-0.999] | 1.007 [0.949-1.041] | pass |
| 3, `7e8e34301b` | `per_core` | 0.955 [0.916-1.052] | 0.966 [0.862-1.019] | not decided (A/A outside 1.15) |

A gate that was never decided has not passed, and reading it again is not running a decided
reading again. The coordinator decided (relayed to the author) that gate 10 gets one focused,
predeclared reading on the binary that will merge. That is this plan. Gates 1 to 9 and 11 stand
as the second and third runs read them and are not read again.

## What changed from the third plan

1. Scope: workload C only, both runtimes, and gate 10 only, with the same bound (lower bound
   >= 0.90) and the same A/A rule (both bounds within a factor 1.15 of 1).
2. Size: K = 16 rounds a cell, for the head and for the A/A. That is double the 8 rounds of the
   second and third plans, the size a retry of this class of reading takes. The seeds are the
   third plan's twelve and four more: 491, 499, 503, 509.
3. Binary: the head is this pull request's pushed head after `main` was merged into it,
   `1b32c17d6e`, and the base is that `main` commit, `501a9c66b2`. Under `crates/`, the head
   differs from the third plan's head `7e8e34301b` only by what `main` brought in, which the base
   has too (below).
4. Harness: `guest.sh` runs only the C rounds, with one busy-server trial as its preflight
   (the third plan's preflight also ran a burst and a lone run, which this plan does not have);
   `summarize.py` reads only C and holds only gate 10; the launcher checks the copied receipts in
   one pass of the archive; the cap is 1.5 hours.

Unchanged: the server entry and its build, the load (gcannon 0.16.1, 256 connections, 4 requests
a write, two client CPUs), the burst generator (`burst.py`, byte for byte), the CPUs each part
runs on, the four arms and the order they rotate in each round, the trial itself (`sat` in
`guest.sh`, byte for byte), the statistic, the gate's bound and the A/A rule.

## What `main` brought into `crates/` since the third plan's head

Both sides of this reading have all of it:

1. [#3493 Let a middleware provide a typed value that any Req for the request reads](https://github.com/corten-run/corten/pull/3493):
   `crates/corten/src/page.rs`, `signal.rs`, `answer.rs`, `tests/pages.rs`.
2. [#3491 Write down the layout a Corten app grows into, starting from the template](https://github.com/corten-run/corten/pull/3491):
   two lines of `crates/corten-cli/template/README.md`.
3. [#3488 Skip the percent decoder for a path value with no percent sign, and stop copying a planned read's URI](https://github.com/corten-run/corten/pull/3488):
   `crates/corten/src/app.rs` (one line in a planned read, not in the listener), `handler.rs`,
   `page.rs`, `router.rs`, `tests/h1.rs`, `crates/corten/tests/dispatch.rs`.
4. [#3460 File a per-core worker's waits by timer step](https://github.com/corten-run/corten/pull/3460):
   `crates/corten/src/time.rs`, `tests/time.rs`.
5. [#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462):
   `crates/corten/src/h1.rs`, `tests/h1.rs`.

That is 13 files, 2,009 lines added and 148 removed, the same from `076bcf5b5a` to `501a9c66b2`
as from `7e8e34301b` to `1b32c17d6e`. Items 4 and 5 change the request path and the timers of
the plain HTTP load this plan reads, on both sides alike. This pull request's own four files
under `crates/` are as they were at `7e8e34301b`, but for the lines `main` merged into `app.rs`
and `tests/h1.rs`.

## Setup

- One fresh 8-vCPU cloud VM with dedicated CPUs (DigitalOcean `c-8`, Ubuntu 26.04), created for
  this run and deleted after it. The CPU model drawn is recorded, not chosen.
- The server runs in a container on 4 CPUs (two cores' threads) with HttpArena's flags, host
  network and `net.core.somaxconn` raised to 65,535; the clients run on the other 4 CPUs.
- The server is the arena entry in `entry/` (plain HTTP on 8080, TLS with rustls 0.23.48 and
  HttpArena's RSA-2048 test certificate on `corten::listeners(8081)` through
  `corten::serve_wrapped`, the runtime chosen by an environment variable), release, fat LTO, one
  codegen unit, no PGO, jemalloc, built on the VM with `--locked` from `entry/Cargo.lock` against
  each side's Corten source.
- Arms: `m` the base, `n` the base's image again (the A/A's second side), `s` the head, and `y`,
  the head built with nothing owed (`OWED_AT_MOST` set to 0 in `crates/corten/src/turns.rs`, so
  rules 1 to 3 alone), which is reported and has no gate. `y` stays so that the four arms rotate
  through a round's places as they did in the third plan.

## Workload

C. The 1,024 burst on a busy server: gcannon 0.16.1 keeps the server's CPUs busy with plain HTTP
   (256 connections, 4 requests a write, two client CPUs) while one process on a third client
   CPU opens 1,024 newcomers over TLS at a common release and 192 established HTTPS clients on
   the fourth each request `/json/10?m=2` in a loop with a pause of 20 to 40 ms. Runtimes: the
   default runtime and `per_core`. A fresh server container each trial. K = 16 rounds; round r
   uses seed r of 425, 431, 433, 439, 443, 449, 457, 461, 463, 467, 479, 487, 491, 499, 503, 509
   for every arm and runtime, and the arms' order rotates each round.

## Statistic

For a runtime, each round gives the ratio head/base (`s`/`m`) of the load's rate (gcannon's 2xx
responses over its own duration) and the A/A's ratio (`n`/`m`). The reading is the median of the
rounds' ratios with its one-sided 95% bounds: the j-th smallest ratio above and the (K+1-j)-th
smallest below, j the smallest rank with P(Binomial(K, 1/2) >= j) <= 5% (the 12th and 5th of
16). A round where either trial of a ratio did not finish is left out of that ratio; a ratio
with fewer than 14 of 16 rounds has no reading.

## Gate

| # | Workload | Metric | Gate on head/base |
|---|---|---|---|
| 10 | C, each runtime | the plain HTTP load's requests a second | lower bound >= 0.90 |

It is decided only where both bounds of the A/A lie within a factor 1.15 of 1 (0.870 to 1.150).
Otherwise it reads `not decided`, which is not a pass. With the A/A inside, a lower bound of at
least 0.90 passes and one under it is a miss.

## Verdict and what follows

The run passes when gate 10 passes on both runtimes. It is a miss when either reads a miss.
Otherwise it is not decided.

Fixed now: if an A/A is still outside 1.15 at K = 16, gate 10 reads `not decided` and goes to
the coordinator as read. A miss goes to the coordinator as read. There is no fifth plan without
the coordinator's answer, and no trial, round or run is run again to change a reading. No trial
is run twice inside the run. If the preflight stops the run, or the run does not complete (the
VM is lost, a build or the setup fails, or the cap ends it before the last round), it is
published with what it has, and nothing further is created before the coordinator answers.
Nothing in this plan is changed after the VM exists.

## Reported, with no gate and no verdict

From the same trials, beside the bounds the third plan gated them by: the established clients'
p99 in the burst's first second (gate 7), the newcomers' mean time to a finished handshake and
the slowest newcomer's (gates 8 and 9), and the newcomers that did not finish (gate 11); and arm
`y` against the base and the head against it. They are a check on the trials, not a second
reading of those gates.

## What was known when this was declared

The second and third runs' readings, all of them, as the pull request gives them. Also: to test
this plan's `summarize.py`, it was run once over the 128 busy-server trials of those two runs
laid out as 16 rounds (the third run's eight, then the second's). That mixes two heads and two
hosts and is a test of the code, not a reading of anything; it printed `pass` for both runtimes
(0.996 [0.927-1.009] with an A/A of 1.018 [0.956-1.041], and 0.955 [0.916-1.052] with an A/A of
0.976 [0.911-1.019]). The scope, the size, the bound, the A/A rule and what follows a
`not decided` were the coordinator's, fixed before that test was run.

## Cap

One VM. An independent watchdog deletes it 1.5 hours after its creation was requested, whatever
the run is doing; the guest stops starting trials 1.1 hours after creation. The expected length
is about 0.8 hours (builds and setup about 10 minutes, 16 rounds of about 2 minutes). Receipts
are copied off with a SHA-256 manifest and verified before the VM is deleted, and the deletion
is confirmed.
