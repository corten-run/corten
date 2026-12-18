# cpu-headers placement plan

The placement plan of corten-run/corten#3447, "Build a planned head's header map only where
something other than its plan reads it", declared before any turn. It runs with the kit in
`bench/placement` at this commit (the pull request's head, whose kit reads `request.next`), from
a checkout that has the plan's base and head.

| File | What it is |
| --- | --- |
| `cpu-headers/plan.json` | The plan: base `main` at `5c80bf6485`, head `1dc8d812aa`, four workloads. `read`, `write` and `unstaged` are class `ordinary-shuffled` (K = 53). `mixed` writes two requests before reading their replies, so it is class `pipeline-shuffled` (K = 62), the largest class that applies (docs/design.md, Choice 72). |
| `cpu-headers/retry.json` | The predeclared retries: the same plan with `retry: true` on every workload (K = 80, and 93 for `mixed`), each run only if that workload's first run is complete and its A/A reads `not resolved`. |
| `cpu-headers/probe/` | The probe: one worker, an API with a planned JSON read (`GET /api/read/{id}`) and a planned JSON write (`POST /api/sum/{id}`), an app route through the stages (`GET /text`) and a route that says `unstaged`. |
| `pre-checks/<workload>/` | Each drawn host's record, and the kit's dry-run build and `verify.sh` of its workload on it (`DRYRUN=1`, no turn), taken before this commit on the host that runs it. |

Each workload runs on a fresh c-8 host of its own, so that each fits the run's time cap; a
workload's change and its A/A are read on the same host.

| Workload | Request | What it reads |
| --- | --- | --- |
| `read` | `GET /api/read/7`, `Host: localhost` and a Firefox 159 `fetch()` head with `Accept-Encoding: identity`, one a write | A planned browser-shaped read: on the head each head after the first on a connection is held behind the planned answer before it and never built into a map. |
| `write` | `POST /api/sum/7`, `Host`, `Origin: http://localhost`, `Content-Type: application/json`, body `20`, one a write | A planned write whose same-origin check reads `Origin` from the parser's lines on the head. |
| `mixed` | The `read` request, then `GET /text` with the same lines, written together | The held-then-filled path: `/text` is parsed behind the planned read, held, then filled into a map when no plan answers it. |
| `unstaged` | `GET /unstaged`, the kit's `Host` line only | A path that never holds, on a router that plans: the change's added fields and thread-local alone. |

`node bench/placement/plan.mjs cpu-headers/plan.json` prints the declaration.
