# Corten's own gzip 1 before Brotli for a per-request body up to 16 KiB

Evidence for `docs/design.md` Choice 82 (`choice-request-gzip-first`) and the note it adds to
Choice 23. This commit's parent is the coder's branch as it was measured: `c013c3c4f4` is the
coder the load run and the codec figures name, `f8e993fc45` the libdeflate prototype, and
`11975b819a` the final tree, whose `compress/deflate.rs` differs from `c013c3c4f4`'s by two Clippy
rewrites of loops that do not change its output. `codec/src/deflate.rs` here is that final
encoder with its CRC taken from `crc32fast` directly in place of flate2's, which wraps the same.

All runs were on one Linux x86-64 host that was running other work, so each figure is a reading
on a noisy host: medians and ranges are given, and the two gzip builds are not told apart.

## Files

- `codec/`: the probe. `MODE=bench <files..>` prints each codec's bytes, then one thread's CPU
  time a call (3,000 calls a codec a round, the codecs' order turned each round);
  `MODE=sweep <files..>` cuts each body at sizes from 1 KB up and prints bytes by coder;
  `MODE=verify <files..>` checks the encoder byte for byte against libdeflate's level 1 and
  decodes every output. `deflate16.rs` (16-bit positions, cleared each call) and `deflatep.rs`
  (the `prof` feature) are variants that were tried and not chosen.
- `med.py`: medians and ranges of a `MODE=bench` output.
- `runs/codec-arena.txt`, `runs/codec-item.txt`: `MODE=bench` on HttpArena's three JSON answers
  (nine rounds) and card-market's item page (five rounds).
- `runs/extra-arena.txt`, `runs/extra-item.txt`: a later run of the same probe with `yazi` and
  `deflate` added.
- `runs/sweep.txt`: the size sweep behind the 16 KiB limit, 161 cut bodies.
- `runs/verify.txt`: byte identity with libdeflate's level 1 on 22,601 inputs.
- `runs/mem.txt`: the coder's heap as glibc's `mallinfo2` counts it.
- `runs/done.txt`, `e2e/load-before.txt`, `e2e/load-after.txt`: the host's load averages at the
  end of the codec runs and around the load run.
- `e2e/`: HttpArena's `json-comp` load run. `entry-rust/` is HttpArena's Corten entry built
  against the checkout under test (its path dependency points at a Corten checkout); `srv.sh`
  starts one build in a container on four logical CPUs, `load.sh` runs `gcannon` with 512
  connections of 25 requests for 3 s of warm-up and 10 s counted and reads the server's CPU from
  its cgroup, `ab.sh` runs five rounds with the three builds' order turned each round, `ab.txt` is
  its output (round, build, responses, bandwidth, CPU) and `ab.py` reduces it. Build `base` is
  main `9a14402477`, `ld` the libdeflate prototype `f8e993fc45`, `rust` the coder `c013c3c4f4`.
  The scripts' local directories and container labels were replaced before this commit.

## Inputs not kept here

The bodies the probe read. The three `base.profile.*.rawjson` are HttpArena's `json-comp` answers
from the base build; the rest are #1971's sweep bodies (tag `evidence/request-gzip-1971`) with
card-market's pages made again and HttpArena's current dataset.

```
210c0a3cfc79337861239410dcc5fece53264f068e8dafa88e6b9029edd87559    12482  arena-dataset.json
748211fca6a808185476ca96fa7da96d281a0535d581ede570f83b89b358da1b     4190  base.profile.25.rawjson
7dfafa53c3336485801a02c3a6d4e9030ed2f27dd20a332657ae5516c55c012d     6707  base.profile.40.rawjson
13406e9c50e8bf1337112bc926a1ea2ac36cc1a235976bb26b62bb49c78dff9b     8397  base.profile.50.rawjson
626419e4656a82c82796ade28317c53e2b85c4156d51a080315db0e4cbc1ee4b    31344  demo.json
8e06c7e254f9ee0b18950bf6cf3a06d6cfa3e4bb3e47e680892c4041d99e0310   879728  design.html
88550b4ce88d72a8e6e1cdeaabc5fa9290569feef96072c8d2592676d48b7576   251684  guide-app.html
3e09c75e6395a0f953b712b693ac2e369da3a79204bdcd4833b3cee51ad8b6b7    82208  guide-views.html
eb5d0e22496bbbaa85b8942a6ca8811af80061dbef18316e92bdc649bfdf6f8c     1203  home.html
8551734c88f57519b8e4f2681df06717607f3e4da5a58544055912525c879f54    32512  item-long.html
dcb1834851c86d41a7bd640d40731439c3919014550663bbf154605b3f31be47     9804  item.html
e4ad556bf5f0136dd65d39ff3675ac7dfb817435e6c27e11adf9df1844c1828d   231153  plan.json
fcdeae78f9c3b93e12546f007d5f63a1e5ee9e98f18f9a1a994441aa737c7d56    28367  readme.html
52353817a19327d634ab3f4c691757cd96ee46ee16617b28cba8fa2af06b24f0    68465  smoke.json
8dc83b2d5bb1fc8bb2d897af4cdabd752b7ec945b89e9b35e9f2f02774b307e9    82923  workloads.json
```

`SHA256SUMS` lists every file in this directory but itself and this README.
