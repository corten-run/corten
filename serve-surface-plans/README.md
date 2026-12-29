# Placement plans for a `Server` that takes an `App` or its `Router`

The cycle readings of [#3799 Let a Server take an App or its Router, with its switches, tunnels and stop](https://github.com/corten-run/corten/pull/3799),
declared before any of their turns. Base `main` at `1970c8c130`, the merge base; head `01d93d2f10`.

Eight plans (`"plan": 2`), one workload each, each run alone on a fresh dedicated-CPU cloud host of
its own (16 vCPUs, Debian 13). Four recorded pairs after one that is not, three-second turns of
`wrk -t2 -c64`, each with its own two-direction same-run A/A. The margin alone is read: +2% in user
plus kernel cycles a request. No reduction is claimed. No CPU model is asked for; the one drawn is
recorded and posted with the host's IDs on the pull request before the host's first turn.

| Plan | Request | Served by | Class | Seed | Why it is read |
| --- | --- | --- | --- | --- | --- |
| `router` | `GET /baseline11?a=1&b=2` | a router on a `Server` | `ordinary-shuffled`, K 53 | 2026122901 | its connection's types change (kind 3) |
| `routerpipe` | the same, 16 a write | the same | `pipeline-shuffled`, K 62 | 2026122902 | the same, where the two connections differ most |
| `app` | `GET /baseline11?a=1&b=2` | an app on `serve_on` | `ordinary-shuffled`, K 53 | 2026122903 | `router::Dispatch` is a pointer larger (kind 3) |
| `apppipe` | the same, 16 a write | the same | `pipeline-shuffled`, K 62 | 2026122904 | the same |
| `layered` | `GET /baseline11?a=1&b=2` | an app inside a tower layer that does nothing | `ordinary-shuffled`, K 53 | 2026122905 | what holds the layer is a pointer larger (kind 3) |
| `tower` | `GET /pipeline` | a tower service on a `Server` | `ordinary-shuffled`, K 53 | 2026122906 | counted at +0.58%, over the budget (kind 6) |
| `multiworker` | `GET /live` | a router on a `Server`, two per-core workers | `ordinary-shuffled`, K 53 | 2026122907 | a read lock as the stream is made (kind 1) |
| `live` | `GET /live` | an app on `serve_on`, one worker | `ordinary-shuffled`, K 53 | 2026122908 | the future that hears the stream's end is larger (kinds 3 and 5) |

**Retry.** `<plan>.retry.json` is the same plan with `retry: true` (K 80, and 93 for the two pipelined
ones). It runs only when its first run is complete and that run's A/A reads `not resolved`, at once,
on the same host and boot, admitted by `--retry-from` that run's results. Both reports are kept.

**Probes.** `probe-routes/` is `bench/request-cost/probe` at the head, unchanged, built with its
`native-http1` feature, as the counted kit's `build.sh` builds it for these commits. `probe-live/` is
`bench/placement/multiworker/probe` at the head, unchanged. `multiworker` compares more than the
lock: the head serves a router on the app's connection, which is cheaper, so it reads the sum.

**Before this declaration**, on a build host, both probes were built for base and head, with six
placements a comparison, which each answered as its unpadded binary; and the unpadded binaries of
base and head answered each plan's request, to see whether they are alike. No load was run and
nothing was counted.
