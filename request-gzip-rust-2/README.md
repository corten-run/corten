# Corten's own gzip 1 before Brotli: review fixes

Evidence added for `docs/design.md` Choice 82 (`choice-request-gzip-first`) after review, beside
the tag `evidence/request-gzip-rust`, which is unchanged. This commit's parent is the pull
request's branch at `827c459c2e`; the coder counted and pinned here is `ebbf6e5f98`, whose
`crates/` tree is the same.

## Files

- `pin/`: a program that makes the 600 bodies of `compress.rs`'s test
  `seeded_random_bodies_decode_to_themselves` from the same seed and gzips each with libdeflate
  1.27's level 1 (`libdeflater` 1.27.1), printing the CRC-32 and total length of all the outputs.
  `runs/pin.txt` is what it printed; the test pins the same pair, so the coder's answers on those
  bodies are libdeflate's byte for byte (the test passed on `ebbf6e5f98` and `827c459c2e`).
- `request-cost/`: the Request Cost kit of the merge, run as the hosted job runs it
  (`job.sh build`, then `job.sh read --reuse-identical` with both parts in one run, then
  `compare.mjs`), on one Linux x86-64 host, the probe held to one CPU, in the kit's Debian 13
  image with valgrind 3.24.0, Node 26.13.1 and rustc 1.100.1. Base is the merge base
  `f739eadf1d`, head `ebbf6e5f98`. `run.sh` is the script as run; `table-first.md` is
  `compare.mjs`'s table from that run, in which five instruction readings gave no figure (the
  kit's refusals are in `base/*.refused` and `head/*.refused`); `retake.sh` took those readings
  again once, as the kit allows for a refused run, and `table-after-retake.md` is the table
  from all readings. `base/` and `head/` hold every reading and answer, `collection` the
  collection mode and `readings` the plan. Both tables say the same: one row,
  `pipeline` 16 at a time, is 34 instructions a request over base's 6,507 (+0.52%, the budget
  32), so the change does not pass as counted; no allocation or idle-memory reading moved.
- `request-cost/future-sizes.txt`: `router::tests::staged_page_future_sizes`
  (`cargo test --release -p corten-run --all-features --lib`) on base and head.

`SHA256SUMS` lists every file in this directory but itself, this README and `.gitattributes`, which
keeps every file byte for byte (the answers have CRLF line ends).
