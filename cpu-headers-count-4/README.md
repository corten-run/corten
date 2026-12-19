# cpu-headers Request Cost record, at the guard's flag

The Request Cost kit's count of corten-run/corten#3447 at `5c931ffa3b`, where the guard notes a
held head's fill from a flag set once the service's call returned (in place of
`std::thread::panicking()`), with `main` at `2f2f139a92` merged in, against that merge base. It
was taken with `bench/request-cost/job.sh` as the hosted job takes it: `build` on a local merge of
the head into the base, `read --reuse-identical --part kept` and `--part turnover` in copies of
that build directory, each part sealed and the two joined by `shards.mjs` (with a local run's
identity in place of the hosted run's), then `compare.mjs`, `bytes.mjs` and `syscalls.mjs`. x86-64
Linux, the probe held to one CPU, valgrind 3.24.0, rustc 1.100.1. The earlier counts are the tags
`evidence/cpu-headers-count-3` (`6b3b19365c` against `3fcc18ca9f`), `evidence/cpu-headers-count-2`
(`aaa1d76b1a`) and `evidence/cpu-headers-count` (`1dc8d812aa`), the last two against `5c80bf6485`.

| File | What it is |
| --- | --- |
| `table.md` | `compare.mjs`'s table: every instruction row (129), every allocation row (124), the six idle readings and each idle run's whole line. |
| `syscalls.md` | `syscalls.mjs`'s native syscall totals, report only. |
| `bytes.md` | `bytes.mjs`'s requested and usable allocator bytes, report only. |