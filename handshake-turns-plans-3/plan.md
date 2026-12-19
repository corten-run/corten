# handshake-turns: the measured plan, declared a third time

Third declaration: the second (`evidence/handshake-turns-plans-2`) with the head set to
`7e8e34301b` and the VM's name changed, and nothing else. It is declared while the second run
(of head `ae5f0c8fe9`) is still running, before that run's reading is copied off or read, so
taking this run does not depend on what that one shows. The reason is a fix to the head that
changes the measured binary: the counted kit read about 22 more instructions for each poll of a
connection's task on every listener, because a second `spawn` made the connection's code twice;
`a8ef5fa867` makes it once again (`7e8e34301b` adds only a test's layout). The second run is
read as declared and both readings are kept; this one is of the binary to be merged.

The second declaration said:

This is the plan declared under `evidence/handshake-turns-plans`, with two changes to the
harness and none to the workloads, seeds, K, statistic, gates, A/A, retry rule or cap. The first
run (`run-1/` here) stopped in its setup, 8 minutes after the VM was created and before any
trial: the three server images built, then the load generator's image did not, because
`guest.sh` passed `docker build` a flag (`--progress`) that the VM's Docker does not have. No
trial ran, so there is no reading of any kind from it; the VM was deleted after 0.146 hours. The
changes:

1. `guest.sh` builds the load generator's image without that flag.
2. Before round 1, `guest.sh` runs a preflight: one trial of each kind (a 1,024 burst on the
   head with `per_core`, a lone run on the base, a busy-server burst on arm `y`) into
   `out/preflight`, read on the VM by `summarize.py`. No reading uses it. If a trial did not give
   what the summary reads, the run stops there instead of after the last round.

Declared before the run. The change is kind 5 of CONTRIBUTING.md's measured kinds (no case of the
Request Cost kit runs a step that waits, as a TLS handshake does; the maintainer accepted that no
kit case fits), with kinds 1 and 2 on the step only and kind 7. So the plan has no kit case: it
reads the change on the workload it is for, with the harness Choice 34's burst reading and the
research run used (`burst.py`, `lone.py`, `guest.sh`, here), and `summarize.py` here holds the
statistic and the gates as code.

## Setup

- One fresh 8-vCPU cloud VM with dedicated CPUs (DigitalOcean `c-8`, Ubuntu 26.04), created for
  this run and deleted after it (the first and second runs' VMs are others). The CPU model
  drawn is recorded, not chosen.
- The server runs in a container on 4 CPUs (two cores' threads) with HttpArena's flags, host
  network and `net.core.somaxconn` raised to 65,535; the clients run on the other 4 CPUs.
- The server is the arena entry in `entry/` (plain HTTP on 8080, TLS with rustls 0.23.48 and
  HttpArena's RSA-2048 test certificate on `corten::listeners(8081)` through
  `corten::serve_wrapped`, the runtime chosen by an environment variable), release, fat LTO, one
  codegen unit, no PGO, jemalloc, built on the VM with `--locked` from `entry/Cargo.lock` against
  each side's Corten source.
- Base: `main` at `076bcf5b5a`, the head's merge base. Head: this pull request at `7e8e34301b`.
  Arms: `m` the base, `n` the base's image again (the A/A's second side), `s` the head, and in
  workload C only `y`, the head built with nothing owed (`OWED_AT_MOST` set to 0 in
  `crates/corten/src/turns.rs`, so rules 1 to 3 alone), which is reported and has no gate.

## Workloads

A. A synchronized TLS burst on an idle server. 192 established HTTPS clients on one client CPU
   each request `/json/10?m=2` in a loop with a pause of 20 to 40 ms; one process on each of the
   other three client CPUs opens its share of the newcomers at a common release, every connect
   issued in one loop. Newcomers: 1,024, 2,048 and 4,096. Runtimes: the default runtime and
   `per_core`. A fresh server container each trial. K = 12 rounds; round r uses seed r of
   425, 431, 433, 439, 443, 449, 457, 461, 463, 467, 479, 487 for every arm, runtime and burst
   (the seed orders the established clients' first requests and their pauses), and the arms'
   order rotates each round.
   Lone newcomer, in the same rounds: 400 TLS connections one at a time on an otherwise idle
   server, each timed to its finished handshake (the step alone, rule 1).
C. The 1,024 burst on a busy server: gcannon 0.16.1 keeps the server's CPUs busy with plain HTTP
   (256 connections, 4 requests a write, two client CPUs) while one process opens 1,024 newcomers
   and the 192 established clients run as in A. K = 8 rounds, the first eight seeds.

## Statistic

For a metric in a cell (a runtime and a burst), each round gives the ratio head/base (`s`/`m`) and
the A/A's ratio (`n`/`m`). The reading is the median of the rounds' ratios with its one-sided 95%
bounds: the j-th smallest ratio above and the (K+1-j)-th smallest below, j the smallest rank with
P(Binomial(K, 1/2) >= j) <= 5% (the 10th and 3rd of 12; the 7th and 2nd of 8). A round where an
arm's trial did not finish is left out of that cell for every arm; a cell with fewer than 10 of
12 rounds (7 of 8 in C) has no reading.

## Gates

Each holds in every cell of its workload (A: 2 runtimes by 3 bursts; lone and C: 2 runtimes).

| # | Workload | Metric | Gate on head/base |
|---|---|---|---|
| 1 | A | established clients' p99 over the requests begun in the burst's first second | upper bound <= 0.25, and below the A/A's lower bound |
| 2 | A | established clients' requests begun in that second (their throughput) | lower bound >= 1.05, and above the A/A's upper bound |
| 3 | A | newcomers' mean time to a finished handshake, and the slowest newcomer's | upper bound <= 1.25 each |
| 4 | A | the server's CPU seconds over the trial (cgroup `usage_usec`) | upper bound <= 1.20 |
| 5 | A | the server container's peak memory (`memory.peak`) | upper bound <= 1.25 |
| 6 | lone | handshake p50 / server CPU a connection | upper bound <= 1.05 / <= 1.10 |
| 7 | C | established clients' p99 in the burst's first second | upper bound <= 1.00, and below the A/A's lower bound |
| 8 | C, `per_core` | newcomers' mean time to a finished handshake / the slowest newcomer's | upper bound <= 1.25 / <= 1.75 |
| 9 | C, default runtime | newcomers' mean time to a finished handshake / the slowest newcomer's | upper bound <= 1.75 / <= 2.50 |
| 10 | C | the plain HTTP load's requests a second | lower bound >= 0.90 |
| 11 | A, C | newcomers that did not finish their handshake, summed over the rounds | head no more than base |

Gates 1 and 2 are the claim; 3 to 6 and 8 to 11 are limits on what it may cost; 7 says the claim
is not bought on a busy server. The limits of gates 3 to 5 were set with the research run's
reading of the prototype in hand (read with this statistic over its 8 rounds, the upper bounds
came to at most 1.15 for the newcomers' mean, 1.20 for the slowest, 1.15 for CPU and 1.13 for
peak memory), so each allows a cost of about that size and no more. Gates 8 and 9 were set from
functional runs of this head on a shared build host, which are not evidence. Gates 8 and 9 are
what rule 4 is for, and they differ by runtime on
purpose: rule 4 owes the steps the time their polls waited for a thread. On `per_core` every
worker has its own steps waiting, so they get about as much of it as its other tasks. On the
default runtime a step waits on the worker Tokio queued it on, and Tokio moves a task to another
worker only when that one runs out of work, so on a server whose workers are all busy the
workers with no step queued give the steps nothing: gate 9's bounds are that limit, which the
pull request states, not a target. Arm `y` shows what rule 4 adds over rules 1 to 3 in C.

## A/A

Arm `n` is the base's image run again under its own name in every round. Its ratio `n`/`m` is
read with the same statistic for every gated metric and cell. A gate is decided only where both
bounds of the A/A for that metric and cell lie within a factor T of 1. For a limit, T is the
larger of 1.15 and the gate's own distance from 1 (1.25 for gates 3 and 5, 1.2 for gate 4, 1.25
and 1.75 for gate 8, 1.75 and 2.5 for gate 9). For the three claims the base's own reading
varies with its tail (the A/A only has to show the harness reads two runs of one image alike to
within that tail), so T is 4 for gates 1 and 7 and 2 for gate 2, and what holds the claim to the
noise is that the head's bound must also clear the A/A's bound on its side, as the table says.
Gates 6 and 10 have T 1.15; gate 11 is a count and has no A/A. Otherwise the gate reads
`not decided`, which is not a pass.

## Verdict and retry rule

The run passes when every gate passes in every cell. A miss is a miss and `not decided` is not a
pass: either goes to the maintainer as read, and no trial, round or run is run again to change
it. No trial is run twice inside the run. A run that does not complete (the VM is lost, a build
or the setup fails, or the cap ends it before the last round) is published with what it has;
running the plan again on a new VM needs the coordinator's answer first, and the incomplete
run's receipts stay with the reading.

## Cap

One VM. An independent watchdog deletes it 2.9 hours after its creation whatever the run is
doing; the guest stops starting trials 2.4 hours after creation. The expected length is about
1.7 hours (builds about 20 minutes, A about 50, C about 21). Receipts are copied off with a
SHA-256 manifest and verified before the VM is deleted, and the deletion is confirmed.
