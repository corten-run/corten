# What a page's tag costs to hash

The tag's own code (`src/tree.rs`, cut from `crates/corten/src/cache.rs` at `670931149a`) beside
what it replaced (`sip`) and the alternatives, one pinned thread of an AMD Ryzen 9 9955HX on a
shared Linux host, rustc 1.100.1 (`rust189`: 1.89.0), the repository's release profile (`dev`: none).

- `cargo run --release -- hot 1000 <bytes>...`: ns a body, in turn, each call waiting for the last.
- `cargo run --release -- cold 1500 <bytes>...`: one call after 4 MiB of other memory was read.
- `cargo run --release -- count <case> <bytes> <calls>` under `perf stat -e instructions:u`: counts.
- `serve.py <dir> 12 4000`: the Request Cost probe of the base and of this commit, in turn, the
  server's own instructions, user and kernel cycles, and CPU time in ns a request (median, quartiles).
- `vectors.py` prints every fold the unit test expects, from the definition in the UMAC paper alone.

The instruction counts are from one log, `logs/counts-670931149a.log`, two loads apart so that starting is
not in them; the times are from three (`hot1` to `hot3`). Every run was on x86-64: nothing here ran on aarch64.
