# Request Cost, counted locally, for corten-run/corten#3366

The Request Cost kit (`bench/request-cost/` at `main` `0a7aac15e0`) run as the hosted job runs it,
on a local Linux machine (`host.txt`), in the kit's container image, on a merge of the pull
request's head `27bd3a6280` into `main` at `0a7aac15e0` (base the first parent, head the second):
`job.sh build`, `job.sh read` on one CPU, then `compare.mjs`, and the report-only `syscalls.mjs`
and `bytes.mjs` in a second container with `strace` added (`scripts/`). The hosted job does not
run on a draft. Paths under the run's scratch directory are written `$TF3`.

| File | What it is |
| --- | --- |
| `table.md` | `compare.mjs`'s whole output: the verdict, every case's instructions and allocations, and the idle readings with each run's line |
| `idle.jsonl` | Each idle run's whole line as `idle.mjs` printed it, with its `addresses` (one address, 5,000 connections) |
| `read.log` | Everything `job.sh read` printed, every reading's line in order |
| `build.log` | Everything `job.sh build` printed, with each probe's SHA-256 |
| `syscalls.md` | The native syscall totals, base and head (report only) |
| `bytes.md` | Requested and usable bytes a request (report only) |
| `answers/` | For each of the 8 cases whose answers differ, the base and head answers diffed; for `page-browser` and `page-browser-own`, also their zstd bodies decompressed and diffed |
| `status`, `host.txt` | Each step's exit status; the toolchain, CPU, kernel and the commits and probe hashes |

Read: passes as counted. The 8 cases differ only in the shell key (`corten-shell`, in a header and
the page's meta tag), which mixes in the `TypeId` of a type each `html!` document declares and so
need only agree within one build (`crates/corten/src/view.rs`, `with_expansion`); the two
`page-browser` bodies are zstd and decompress to 12,077 bytes each, differing only there.