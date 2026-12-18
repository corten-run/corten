# cpu-headers Request Cost record

The Request Cost kit's count of corten-run/corten#3447 at its head `1dc8d812aa` against `main` at
`5c80bf6485`, the merge base, taken with `bench/request-cost/job.sh` as the hosted job takes it:
`build` on a local merge of the head into the base, `read --reuse-identical --part kept` and
`--part turnover` in copies of that build directory, each part sealed and the two joined by
`shards.mjs` (with a local run's identity in place of the hosted run's), then `compare.mjs`,
`bytes.mjs` and `syscalls.mjs`. x86-64 Linux, AMD Ryzen 9 9955HX, the probe held to CPU 26,
valgrind 3.24.0, rustc 1.100.1, Node 26.13.1. Build seconds: base 74, head 76.

| File | What it is |
| --- | --- |
| `table.md` | `compare.mjs`'s table: every instruction row (129), every allocation row (124), the six idle readings and each idle run's whole line. |
| `syscalls.md` | `syscalls.mjs`'s native syscall totals, report only. |
| `bytes.md` | `bytes.mjs`'s requested and usable allocator bytes, report only. |
