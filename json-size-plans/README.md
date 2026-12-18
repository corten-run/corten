# JSON size plans

The placement plans of two pull requests, declared before any turn of either, with the probe each
reads (a copy of `bench/placement/multiworker/probe` at this commit's parent, `evidence/json-size-probe`).
Each runs with the kit in `bench/placement` at this commit, from a checkout that has the plan's base
and head.

| Directory | Pull request | Plan SHA-256 | Workloads |
| --- | --- | --- | --- |
| `json-size-per-thread` | corten-run/corten#3428, "Keep each JSON type's size per worker thread, not in one shared atomic" | `386e83ad33e1e593ca0827b37bcaa42e465fe69f16fdd9a0f767ce0400a1deec` | `rowstwo`, `rowsmixed`, `rowsone` |
| `json-size-value` | corten-run/corten#3429, "Size a serde_json value's JSON buffer as a derived type's" | `a2dc962a82907a3666dd7bf322b9ac12eb877c2424dae7039c69c1e593f47205` | `valueone`, `valuemixed` |

`node bench/placement/plan.mjs <dir>/plan.json` prints each declaration. Both plans name the same
three input files, whose list has SHA-256 `8ee78d098422d910bb60e73b561f567d2cd283d575a90c96d0ed0b1c6c0f3e8b`.
