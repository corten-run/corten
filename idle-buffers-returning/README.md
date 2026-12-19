# Idle buffers: a request on a connection that comes back

The script behind the returning readings of corten-run/corten#3435, "Free an idle connection's
read and answer buffers after six seconds", kept here because it is not part of the kit. It runs
with the Request Cost kit in `bench/request-cost` at `67df237c33`, the base those readings were
taken against: copy `returning.mjs` there and run it as its first lines say.

It starts the probe under callgrind as `count.mjs` does (case `pipeline-own`, jemalloc preloaded),
warms it with 20 connections of one request each, opens `--connections` with one request each,
leaves them idle for `--wait` milliseconds, dumps, sends one more request on each, one at a time,
and dumps again. It prints one line of JSON: the serving thread's instructions between the dumps
over the requests, and its allocator calls a request.

Readings (counted, one x86-64 Linux host in the kit's image, `--cpu 3`), instructions a request
and allocations a request:

| Connections | Wait | `67df237c33` (base) | `bb6151f79b` (freed at the mark) | `598f3109b1` (lists, not chosen) |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 1,000 ms | 8,642, 4 | 8,651.1, 4 | 8,652.07, 4 |
| 100 | 9,000 ms | 8,642.06 and 8,642.12, 4 | 9,602.41 and 9,602.45, 7 | 9,347.18 and 9,347.1, 6.04 |
| 30 | 9,000 ms | 8,672.73, 4 | 9,202.4, 7 | 8,881.67, 4 |