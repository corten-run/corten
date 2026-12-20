# Boxed-task placement plan 1, per-core workers

The placement plan for [#3495 Box a connection's task before spawning it](https://github.com/corten-run/corten/pull/3495),
at its head `1f64493df1` against `main` at `501a9c66b2`, which the head has merged. It was declared
before any of its turns.

- `plan.json`: plan 2, the `turnover` workload (`multiworker`, `GET /unstaged` with
  `Connection: close` on two per-core workers, each accepting from a socket of its own),
  `ordinary-shuffled` (K = 53), R = 4, three-second turns of `wrk -t2 -c64`, on one c-16 host,
  capped at 2.0 hours. It reads the margin only (+2% in user plus kernel cycles a request). No
  reduction is claimed.
- `retry.json`: the same plan with `retry: true` (K = 80), run only when the first run is complete
  and its A/A reads `not resolved`, on a host of its own.
- `probe/`: the kit's `turnover` probe, unchanged.

Every request of the workload opens a connection, so each spawns and ends a connection's task: the
changed code. The probe's task is boxed at the head (it is under 1,024 bytes).

What the reading does not decide: each new connection makes one allocation and one free more
(kind 6 of CONTRIBUTING.md, Pull requests, item 2), which the counted way does not allow and a
placement pass does not settle. It is counted in `../kit-record/table.md` (30 of 124 cases, the
ones that open a connection for each request) beside what it buys: 476 to 1,372 instructions a
connection fewer in those cases, and 128 bytes fewer for each held connection in all six idle
rows.

Why no reduction: the kit's saving is estimated at well under 1% of a connection's user plus kernel
cycles, most of which are the kernel's work to open and close it, and an earlier reading of a
saving this size on this workload (`evidence/accept-loop-run`) did not establish 1%.

Beside this plan: `../kit-record/` (the counted kit's local records) and `../tls-held/` (what a
held TLS connection takes, with the probe that read it).