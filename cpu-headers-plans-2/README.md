# cpu-headers placement plan 2

The second placement plan of corten-run/corten#3447, "Build a planned head's header map only
where something other than its plan reads it", declared before any of its turns. It runs with the
kit in `bench/placement` at this commit (the pull request's head, whose kit reads `request.next`),
from a checkout that has the plan's base and head.

The first plan (tag `evidence/cpu-headers-plans`) ran its four workloads on four hosts at once and
was stopped on budget after 2.93 droplet-hours, before any comparison ended. It gave no reading,
and its partial results are used for nothing here. This plan keeps the two workloads that carry
the change's risk of a regression and drops the two whose path it makes cheaper, `read` and
`write`, which the Request Cost count reads (instructions a request fall 763 to 3,817 on the
planned reads and 216 to 695 on the planned writes).

| File | What it is |
| --- | --- |
| `cpu-headers-2/plan.json` | The plan: base `main` at `5c80bf6485`, head `1dc8d812aa`. `mixed` is class `pipeline-shuffled` (K = 62): it writes two requests before reading their replies, so the pipeline class applies, the largest that does (docs/design.md, Choice 72). `unstaged` is class `ordinary-shuffled` (K = 53). The workloads, probe, seeds and requests are the first plan's for these two, unchanged. |
| `cpu-headers-2/retry.json` | The predeclared retries: the same plan with `retry: true` on each workload (K = 93 for `mixed`, 80 for `unstaged`), each run only if that workload's first run is complete and its A/A reads `not resolved`. |
| `cpu-headers-2/probe/` | The probe: one worker, an API with a planned JSON read (`GET /api/read/{id}`) and a planned JSON write (`POST /api/sum/{id}`), an app route through the stages (`GET /text`) and a route that says `unstaged`. |
| `pre-checks/<workload>/` | Each drawn host's record, and the kit's dry-run build and `verify.sh` of its workload on it (`DRYRUN=1`, no turn), taken before this commit on the host that runs it. |

Each workload runs on a fresh c-8 host of its own, its change and its A/A on that host: `mixed`
capped at 2.5 hours, `unstaged` at 2.0.

| Workload | Request | What it reads |
| --- | --- | --- |
| `mixed` | `GET /api/read/7` with `Host: localhost` and a Firefox 159 `fetch()` head with `Accept-Encoding: identity`, then `GET /text` with the same lines, written together | The held-then-filled path: `/text` is parsed behind the planned read, held, then filled into a map when no plan answers it. |
| `unstaged` | `GET /unstaged`, the kit's `Host` line only | A path that never holds, on a router that plans: the change's added fields and thread-local alone. |

`node bench/placement/plan.mjs cpu-headers-2/plan.json` prints the declaration.
