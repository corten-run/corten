# Amended JSON size plans

The gated run of `json-size-per-thread` (`json-size-per-thread/run`) read `rowstwo` and `rowsone`,
but `rowsmixed` stopped at verification before any turn: `/api/rows-mixed` answers a different count
each answer, so two answers of one binary differ in their bodies, which the kit refuses. That was a
flaw of the plan, not an effect of the change, and `json-size-value`'s `valuemixed` has the same
flaw. Neither plan is run again; these two plans replace the mixed workloads, declared before any
turn of either.

| Directory | Pull request | Workloads |
| --- | --- | --- |
| `json-size-per-thread-2` | corten-run/corten#3428, "Keep each JSON type's size per worker thread, not in one shared atomic" | `rowsmix`, which replaces `rowsmixed` |
| `json-size-value-2` | corten-run/corten#3429, "Size a serde_json value's JSON buffer as a derived type's" | `valueone`, as declared in `json-size-value`, and `valuemix`, which replaces `valuemixed` |

The kit takes one request a workload, so the mix cannot come from varied requests. The probe here is
the multiworker probe of `json-size-per-thread/probe` with two routes added, `/api/rows-mix` and
`/api/value-mix`: each answers by a fixed sequence of its worker's answers, the same in every
binary, 50 rows for the worker's first eight answers and then 10 to 100 rows, stepping by 37 rows
an answer (`mix_count` in `probe/src/main.rs`). Every turn starts its binaries fresh, and the kit's
answer checks take at most two answers of one server, so each check sees the first answers of the
sequence and the timed load the mixed sizes. Before these plans were published, the kit's
verification (`DRYRUN=1 plan.mjs`, `build.sh`, `verify.sh`, which starts servers and compares
answers but runs no turn) accepted `rowsmix`, `valuemix` and `valueone` from these files: on a
`c-8` (Intel Xeon Platinum 8168) used for nothing else and destroyed after, each workload's 18 dry-run
placements answered as their unpadded binaries, and two starts of the base repeated the answer
(`pre-checks/`: the host's log and record, and each workload's `plan.mjs` output, build summary,
`verify.log`, verdicts and the two starts' bodies).

`node bench/placement/plan.mjs <dir>/plan.json` prints each declaration.
