# Placement plan for an area's or API's first middleware in the stages' own future

The cycle reading of the pull request from `server/middleware-inline`, declared before its turns. Base `main` at
`99d2f7efd8`, the merge base; head `cf59f76293`.

One plan (`"plan": 2`), one workload, run alone on a fresh dedicated-CPU cloud host (16 vCPUs, Debian 13). Four
recorded pairs after one that is not, three-second turns of `wrk -t2 -c64`, with its own two-direction same-run A/A.
The margin alone is read: +2% in user plus kernel cycles a request. No reduction is claimed. No CPU model is asked
for; the one drawn is recorded and posted with the host's IDs on the pull request before the host's first turn.

| Plan | Request | Served by | Class | Seed | Why it is read |
| --- | --- | --- | --- | --- | --- |
| `middleware` | `GET /baseline11?a=1&b=2` | an app whose API has one middleware | `ordinary-shuffled`, K 53 | 2026122913 | its requests run another stage future (kind 3) |

**Retry.** `middleware.retry.json` is the same plan with `retry: true` (K 80). It runs only when the first run is
complete and its A/A reads `not resolved`, at once, on the same host and boot, admitted by `--retry-from` that run's
results. Both reports are kept.

**Probe.** `probe-routes/` is `bench/request-cost/probe` at the head, unchanged, built with its `native-http1`
feature for both commits, as the counted kit builds it.
