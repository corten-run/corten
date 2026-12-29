# Placement plan for a tower service's requests once its server can switch protocols

The cycle reading of the pull request from `server/switch-service`, declared before its turns. Base `main` at
`5b7e3008a8`, the merge base; head `278d15701a`.

Two plans (`"plan": 2`) of one workload each, each run alone on a fresh dedicated-CPU cloud host (16 vCPUs, Debian 13). Four
recorded pairs after one that is not, three-second turns of `wrk -t2 -c64`, with its own two-direction same-run A/A.
The margin alone is read: +2% in user plus kernel cycles a request. No reduction is claimed. No CPU model is asked
for; the one drawn is recorded and posted with the host's IDs on the pull request before the host's first turn.

| Plan | Request | Served by | Class | Seed | Why it is read |
| --- | --- | --- | --- | --- | --- |
| `tower` | `GET /pipeline` | a tower service on a `Server` | `ordinary-shuffled`, K 53 | 2026122914 | its connection's code changed, and no counted case is the switch the change is for (kind 5) |
| `offer` | the same with `Connection: upgrade` and `Upgrade: websocket` | the same | `ordinary-shuffled`, K 53 | 2026122915 | the head makes an offer of a switch that nothing takes, the base none (kinds 1 and 5) |

**Not read.** A switch on a `Server`. The base answers one with `400` and the head with `101`, where a workload has one
status that every compared answer must have, and the placement kit cannot verify a switch.

**Retry.** Each `.retry.json` is the same plan with `retry: true` (K 80). It runs only when the first run is
complete and its A/A reads `not resolved`, at once, on the same host and boot, admitted by `--retry-from` that run's
results. Both reports are kept.

**Probe.** `probe-routes/` is `bench/request-cost/probe` at the head, unchanged, built with its `native-http1`
feature for both commits, as the counted kit builds it.
