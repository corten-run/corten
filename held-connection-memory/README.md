# Held-connection memory: the fix round's readings

Evidence for `docs/design.md` Choice 60 (`choice-connection-info`), Last checked 2026-12-12, and
for pull request #3223 (Hold less memory for each idle connection). This commit's parent is the
pull request's branch at `ecd6e95b83`, the head every reading here was taken on; base is the
merge base `8ccb5e0ff6`, and prev is `8216da7071`, the branch before the fix round (its
`until_done` an `async fn`), merged with the same base. Every figure Choice 60 and the pull
request give for this round is read from these files.

## Files

- `scripts/`: the scripts as run. `prepare.sh` makes the three probes with
  `bench/request-cost/build.sh` and runs `sizes.sh` on each commit; `kit.sh` is the Request Cost
  kit of base against head; `profiles.sh` (with `profile.mjs`) keeps the `close` case's
  callgrind files; `selfcost.py` reads them by function; `mem.sh` and `mem-all.sh` are the
  memory runs. All but the memory runs ran in the kit's Debian 13 image (valgrind 3.24.0, Node
  26.13.1, rustc 1.100.1) on one x86-64 Linux host, the kit with no network and the probe held
  to one CPU. `kit.sh` also took the profiles in its first run, which failed (its
  `profile.mjs` did not select the native connection, so the probe refused); that part was
  moved to `profiles.sh`, which took them.
- `request-cost/`: the kit's readings. `answers-*` and `answers-diff.txt` (empty: the answers
  are the same); `count-<build>-s<session>.jsonl` one request at a time and `count16-*` at 16,
  two sessions of three windows a build with the builds' order alternating (session 1 base
  first, session 2 head first); `alloc-*.jsonl` allocations; `idle-*.jsonl` allocator live
  bytes over 5,000 idle connections, three runs a build alternating, four readings a run.
- `close-profiles/`: the `close` case (one request a connection, 1,000 counted) at base, prev
  and head, two windows each. `run-*/callgrind.2-*` is each window's counted dump by thread,
  `.annotate` its self cost by function; `selfcost-<build>.tsv` and
  `selfcost-diff-*.tsv` are `selfcost.py`'s per-connection tables and differences.
- `sizes/`: `-Zprint-type-sizes` of the probe at base, prev and head (gzip), with the build's
  stderr. The plain connection task is the type
  `{async block|closure@corten::app::OwnConnection::serve<...spawn<fn(tokio::net::TcpStream)...`:
  1,248, 1,288 and 1,168 bytes; `until_done` over the plain connection is 416 bytes at prev and
  296 at head.
- `staged/`: `router::tests::staged_page_future_sizes` (`cargo test --locked --release -p
  corten-run --all-features --lib`) at base and head.
- `size-test/`: `tests::h1::a_wrapped_connection_task_has_room_for_its_stream_once` (debug) on
  the head's tree (`green.log`) and on that tree with `Server::serve_wrapped`'s and
  `Server::serve_wrapped_with`'s adapters put back as `async` blocks (`red.diff`, `red.log`).
- `entry/`, `hold/`: the app (HttpArena's routes, `per_core()`, plain HTTP on 8080 and TLS 1.3
  on 8081 through `corten::serve_wrapped`, tokio-rustls 0.26.6, rustls 0.23 with ring, release
  with fat LTO; built with `corten-src` beside it pointing at a checkout of base or head) and
  the hold client.
- `memory/`: the memory runs on a second x86-64 Linux host with 32 hardware threads, the server
  in a cgroup v2 scope of its own on 16 of them with jemalloc 5.3.0 preloaded
  (`background_thread:true,tcache_max:524288`), the client on the other 16, a self-signed
  RSA-2048 certificate. `<build>-<tls|plain>-<round>/steps.jsonl` is each step's line (1,024,
  20,000, 50,000 and 100,000 connections, each sending one `GET /baseline11?a=1&b=2` every four
  seconds, held 10 seconds); a figure is (memory.current at 100,000 less at 1,024) over 98,976.
  `binaries.sha256` names the binaries run.
- `checks/`: the repository's checks at the head (`summary.txt` and each log).

Logs have local paths replaced: `<checkout-base>`, `<checkout-head>`, `<checkout-red>` and
`<checkout-green>` for the checkouts, `<target>` for the Cargo target directory,
`<cargo-registry>`, `<rustup>` and `<home>`; a local build queue's status lines are left out.
Nothing else is changed. `SHA256SUMS` lists every file in this directory but itself, this README
and `.gitattributes`, which keeps every file byte for byte.
