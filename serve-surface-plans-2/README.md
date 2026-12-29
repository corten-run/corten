# Placement plans for the live streams of a `Server`, read again

The cycle readings of two workloads of [#3799 Let a Server take an App or its Router, with its switches, tunnels and stop](https://github.com/corten-run/corten/pull/3799),
declared before any of their turns. Base `main` at `83e6b8d5f5`, the merge base; head `81f47fdf8d`.

**Why again.** Of the eight workloads read at `01d93d2f10` (`evidence/serve-surface-runs`), `multiworker`
missed the margin: +2.85%, upper bound +3.35%. A diagnostic then showed the stream's cost growing
with the workers. The code was changed for it: each thread keeps its own copy of a server's stop
(`1f2130967a`, `850adf7b09`). That is another candidate, so its streams are read again, once, by new
plans with new seeds; the first readings stay where they are. The other six workloads make no
stream and the code they run did not change on the branch, so they are not read again.

Two plans (`"plan": 2`), one workload each, each run alone on a fresh dedicated-CPU cloud host of its
own (16 vCPUs, Debian 13). Four recorded pairs after one that is not, three-second turns of
`wrk -t2 -c64`, each with its own two-direction same-run A/A. The margin alone is read: +2% in user
plus kernel cycles a request. No reduction is claimed. No CPU model is asked for; the one drawn is
recorded and posted with the host's IDs on the pull request before the host's first turn.

| Plan | Request | Served by | Class | Seed | Why it is read |
| --- | --- | --- | --- | --- | --- |
| `multiworker` | `GET /live` | a router on a `Server`, two per-core workers | `ordinary-shuffled`, K 53 | 2026122911 | a shared count read as the stream is made (kind 1) |
| `live` | `GET /live` | an app on `serve_on`, one worker | `ordinary-shuffled`, K 53 | 2026122912 | the future that hears the stream's end is larger (kinds 3 and 5) |

**Retry.** `<plan>.retry.json` is the same plan with `retry: true` (K 80). It runs only when its first
run is complete and that run's A/A reads `not resolved`, at once, on the same host and boot, admitted
by `--retry-from` that run's results. Both reports are kept.

**Probe.** `probe-live/` is `bench/placement/multiworker/probe` at the head, unchanged.

**Before this declaration** the head's stream code was read by a diagnostic on another host, one
placement of each build, against `1970c8c130`: +1.07% with two workers (docs/router-layers.md). No
turn of these plans was run.