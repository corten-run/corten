# Idle buffers: placement addendum plan

An addendum to the placement plan of corten-run/corten#3435, "Lend idle connections' read and
answer buffers to their thread", declared before any turn. The first plan (tag
`evidence/idle-buffers-plans`) read kinds 1 and 2 on kept connections. This one reads kind 3 on
the turnover path: every connection's first read, first answer and close reach the thread's
lists of spare buffers, whose type changed (the list of answers is a `RefCell<Vec<Vec<u8>>>`
where base kept one spare in a `Cell`, and the list of read buffers is new).

It runs with the kit in `bench/placement` at `5c80bf6485` (the plan's base, `main` when it was
declared), from a checkout that has the plan's base and head.

| File | What it is |
| --- | --- |
| `idle-buffers-addendum/plan.json` | The plan: one workload, `turnover`, `GET /unstaged` with `Connection: close` on one worker of the multiworker probe, class `ordinary-shuffled` (K = 53), base `main` at `5c80bf6485`, head `39d967d4cf` (the pull request's head with `main` at `5c80bf6485` merged in). |
| `idle-buffers-addendum/probe/` | The probe: `bench/placement/multiworker/probe` at `5c80bf6485`, unchanged, started with `1` after the port for one worker. |

No retry is declared: a run whose A/A reads `not resolved` is reported as such.

`node <kit>/plan.mjs plan.json`, run from `idle-buffers-addendum/`, prints the declaration.
