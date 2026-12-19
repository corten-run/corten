# cpu-headers placement plan 3

The third placement plan of corten-run/corten#3447, declared before any of its turns, for the
reworked change: a connection that fills a head it held behind a planned answer holds no head
again. It runs with the kit in `bench/placement` at this commit, from a checkout that has the
plan's base and head.

Plan 2 (tags `evidence/cpu-headers-plans-2` and `evidence/cpu-headers-run`) read `mixed` at
`1dc8d812aa` as a miss: +3.58% user and kernel cycles a request, bound +4.08% against +2%. The
miss was not waived; the change was reworked, and this plan reads the new code. It holds both of
plan 2's workloads, `mixed` and `unstaged`, with the probes, seeds and requests of plan 2, so no
reading of one head stands for another: the Request Cost count at the new code puts about 3 more
instructions a request on `unstaged`'s path than at `1dc8d812aa`.

| File | What it is |
| --- | --- |
| `cpu-headers-3/plan.json` | The plan: base `main` at `5c80bf6485`, head `aaa1d76b1a`. `mixed` is class `pipeline-shuffled` (K = 62): it writes two requests before reading their replies, so the pipeline class applies, the largest that does (docs/design.md, Choice 72). `unstaged` is class `ordinary-shuffled` (K = 53). |
| `cpu-headers-3/retry.json` | The predeclared retries: the same plan with `retry: true` on each workload (K = 93 for `mixed`, 80 for `unstaged`), each run only if that workload's first run is complete and its A/A reads `not resolved`. |
| `cpu-headers-3/probe/` | The probe of plan 2, unchanged. |
| `pre-checks/<workload>/` | Each drawn host's record, and the kit's dry-run build and `verify.sh` of its workload on it (`DRYRUN=1`, no turn), taken before this commit on the host that runs it. |

Each workload runs on a fresh c-8 host of its own, its change and its A/A on that host: `mixed`
capped at 2.5 hours, `unstaged` at 2.0.

| Workload | Request | What it reads |
| --- | --- | --- |
| `mixed` | `GET /api/read/7` with `Host: localhost` and a Firefox 159 `fetch()` head with `Accept-Encoding: identity`, then `GET /text` with the same lines, written together | The connection's first `/text` is held behind the planned read and filled; the connection then holds no head, so every later head is put in its map as it is read, as on the base. |
| `unstaged` | `GET /unstaged`, the kit's `Host` line only | A path that never holds, on a router that plans: the change's added work alone. |

`node bench/placement/plan.mjs cpu-headers-3/plan.json` prints the declaration.
