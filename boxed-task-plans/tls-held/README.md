# Held TLS connections: live bytes a connection

What a server made with `corten::serve_wrapped` and a tokio-rustls acceptor keeps for each held
connection, read for [#3495 Box a connection's task before spawning it](https://github.com/corten-run/corten/pull/3495)
to see whether boxing the connection's task costs a TLS connection memory. It did, 128 bytes a
connection, when every task was boxed; at the head a task is boxed only where the box takes less
room, and a TLS connection holds what it held.

## The probe

`probe/` is a crate of its own, built from a copy of the measured commit's tree as the Request
Cost probe is (`../work`, the repository's release profile, Corten with the features that probe
takes, rustls 0.23.49 and tokio-rustls 0.26.6 with `ring`, Tokio 1.54.2 with its multi-thread
runtime compiled in for the client). The crates' lock is Corten's with the TLS crates added by the
first build, and every side was built with that one lock.

- `tls-held serve <port> <tls|plain> <certs>` serves `GET /pipeline` on one thread (a
  current-thread runtime), through `serve_wrapped` with the acceptor as its step, or through
  `serve_on` for `plain`. On SIGUSR1 it prints jemalloc's live bytes with the Request Cost probe's
  own reader (`bench/request-cost/probe/src/idle_memory.rs`, copied in at build time).
- `tls-held hold <port> <tls|plain> <connections> <keep|close>` opens the connections 64 at a
  time, completes a TLS 1.3 handshake on each (no resumption, an ECDSA P-256 certificate made for
  the run), sends one request and reads its answer, and holds them.

A run starts the server on one CPU with jemalloc 5.3.0 preloaded as the Request Cost kit preloads
it (`MALLOC_CONF=background_thread:false,tcache_max:524288`), warms it with 50 connections that
are closed, samples, has the client open 5,000 connections and hold them, waits a second with
nothing sent, and samples again. A run counts only when the client held all 5,000 and the server's
open files grew by 5,000. Three runs a side, the sides in turn each round, on one x86-64 Linux
build host. `readings/` has one JSON line a run.

## Readings (measured)

Live bytes grown over 5,000 held connections; every run of a side read the same.

| Readings | Side | TLS | Plain |
| --- | --- | ---: | ---: |
| `choice-*.jsonl` | base, `6249a56f60` | 66,600,544 | 27,938,272 |
| | every task boxed, `b63c5c995a` | 67,240,544 (+128.0 a connection) | 27,298,272 (-128.0) |
| | boxed where it takes less room, `0b9ba683c4` | 66,600,544 (0) | 27,298,272 (-128.0) |
| `merged-*.jsonl` | base, `main` at `501a9c66b2` | 66,600,544 | 27,938,272 |
| | `08921625c3` (`main` merged in) | 66,600,544 (0) | 27,298,272 (-128.0) |
| `head-*.jsonl` | base, `main` at `501a9c66b2` | 66,600,544 | 27,938,272 |
| | head, `1f64493df1` | 66,600,544 (0) | 27,298,272 (-128.0) |

13,320.1 bytes a held TLS connection at base and at the head; 5,587.7 a plain one at base and
5,459.7 at the head.

## Sizes (measured, `-Zprint-type-sizes` of this probe)

| Task | Base `6249a56f60` | Every task boxed `b63c5c995a` | `0b9ba683c4` and `08921625c3` |
| --- | ---: | ---: | ---: |
| TLS (`serve_wrapped`, tokio-rustls) | 2,344 | 2,208 | 2,208, not boxed |
| Plain (`serve_on`) | 1,160 | 1,024 | 1,024, boxed |

`TlsStream<TcpStream>` is 1,216 bytes and `TcpStream` 32 in this build. With jemalloc's classes a
task of 2,208 bytes takes a 2,560-byte block boxed, beside the runtime's 128-byte cell, where the
cell with the task in it takes 2,560: the 128 bytes read above. Under 2,048 bytes it would take
2,176 boxed, and would be boxed by the same rule. The plain task here is 32 bytes larger than in
the Request Cost probe (992) because this build has Tokio's multi-thread runtime compiled in, and
each handle to the runtime a socket and a timer keep is then 16 bytes, not 8.

`probe/` is the source the `head-*` readings were built from. The `choice-*` and `merged-*`
readings were built from the same source with the loopback address written as digits and the
request's `Host` naming it; nothing else differs.