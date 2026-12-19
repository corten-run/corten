# cpu-headers Request Cost record, at the merged head

The Request Cost kit's count of corten-run/corten#3447 at `6b3b19365c`, the change merged with
`main` at `3fcc18ca9f` and the review's fixes, against that merge base. It was taken with
`bench/request-cost/job.sh` as the hosted job takes it: `build` on a local merge of the head into
the base, `read --reuse-identical --part kept` and `--part turnover` in copies of that build
directory, each part sealed and the two joined by `shards.mjs` (with a local run's identity in
place of the hosted run's), then `compare.mjs`, `bytes.mjs` and `syscalls.mjs`. x86-64 Linux, the
probe held to one CPU, valgrind 3.24.0, rustc 1.100.1. The counts before the merge are the tags
`evidence/cpu-headers-count` (`1dc8d812aa`) and `evidence/cpu-headers-count-2` (`aaa1d76b1a`), both
against `5c80bf6485`.

| File | What it is |
| --- | --- |
| `table.md` | `compare.mjs`'s table: every instruction row (129), every allocation row (124), the six idle readings and each idle run's whole line. |
| `syscalls.md` | `syscalls.mjs`'s native syscall totals, report only. |
| `bytes.md` | `bytes.mjs`'s requested and usable allocator bytes, report only. |