# Held connections under glibc's allocator

A disclosure for [#3495 Box a connection's task before spawning it](https://github.com/corten-run/corten/pull/3495),
taken after the plan was declared: whether to box a connection's task is decided by jemalloc's
size classes (the allocator the image `corten new` writes preloads), and an app on the system
allocator gets glibc's chunks, which have no classes: 16-byte steps and a header for each chunk.
It read no rise.

`probe/` is `../tls-held/probe` with one addition: started with no jemalloc preloaded, it answers
SIGUSR1 with glibc's own account, `mallinfo2()`, where `live` is `uordblks` (the bytes of chunks
in use, headers included, in every arena) and `hblkhd` (chunks mapped one by one, 0 in every
sample here). Everything else is as `../tls-held/README.md` says: one serving thread, a warm-up
of 50 closed connections, 5,000 connections each held after one request, a second's wait, three
runs a side with the sides in turn, on one x86-64 Linux build host (glibc 2.43). Base is `main`
at `501a9c66b2`, head `1f64493df1`.

| Readings | Allocator | Base (median, spread of runs) | Head (median, spread of runs) | A connection |
| --- | --- | ---: | ---: | ---: |
| `plain-glibc.jsonl` | glibc | 28,566,208 (848) | 28,015,328 (784) | -110.2 |
| `tls-glibc.jsonl` | glibc | 67,110,080 (1,520) | 66,470,144 (8,688) | -128.0 |
| `plain.jsonl` | jemalloc | 27,938,272 (0) | 27,298,272 (0) | -128.0 |
| `tls.jsonl` | jemalloc | 66,600,544 (0) | 66,600,544 (0) | 0 |

Live bytes grown over 5,000 held connections, measured. The plain task is boxed at the head
(1,024 bytes in this build, which has Tokio's multi-thread runtime compiled in): under glibc a
128-byte cell and the task's own chunk take about 112 bytes less than the cell with the 1,160-byte
task in it. The TLS task is not boxed, and is 136 bytes smaller (2,208 from 2,344), which under
glibc's 128-byte rounding of the cell reads as 128 a connection; under jemalloc both sizes fall
in the 2,560 class and nothing moves.