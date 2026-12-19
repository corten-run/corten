# cpu-headers Request Cost record, at the reworked code

The Request Cost kit's count of corten-run/corten#3447 at `aaa1d76b1a`, the code after the rework
in which a connection that fills a head it held holds no head again, against `main` at
`5c80bf6485`, the merge base. It was taken with `bench/request-cost/job.sh` as the hosted job takes
it: `build` on a local merge of the head into the base, `read --reuse-identical --part kept` and
`--part turnover` in copies of that build directory, each part sealed and the two joined by
`shards.mjs` (with a local run's identity in place of the hosted run's), then `compare.mjs`,
`bytes.mjs` and `syscalls.mjs`. x86-64 Linux, AMD Ryzen 9 9955HX, the probe held to CPU 26,
valgrind 3.24.0, rustc 1.100.1. The count of the code before the rework, `1dc8d812aa`, is the tag
`evidence/cpu-headers-count`.

| File | What it is |
| --- | --- |
| `table.md` | `compare.mjs`'s table: every instruction row (129), every allocation row (124), the six idle readings and each idle run's whole line. |
| `syscalls.md` | `syscalls.mjs`'s native syscall totals, report only. |
| `bytes.md` | `bytes.mjs`'s requested and usable allocator bytes, report only. |
