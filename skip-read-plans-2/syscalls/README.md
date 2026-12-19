# System calls under 16 pipelined requests a write

`strace -f -c` of the kit's `example` probe (configuration `plain`, a current-thread runtime, glibc's
allocator), built from the base `46ac20be9d` and from the head `e9ac500be5` (whose code is the review
head's), on one 32-thread AMD Ryzen 9 9955HX host with Linux 7.0, three runs a side, alternating.
Each run starts the probe under strace, sends its requests, then stops the probe with `SIGTERM`.

- `one-connection/`: one kept connection writing 16 `GET /unstaged` requests at a time and reading
  their 16 answers before the next write, 2,000 writes (32,000 requests): `pipe16.py`.
- `64-connections/`: 64 such connections at once, 500 writes each (512,000 requests): `pipe16n.py`,
  the shape of the `pipelined` placement workload's 64 connections.

| Run | Side | `recvfrom` | `sendto` | `epoll_wait` | `accept4` | `epoll_ctl` | Total |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 connection, 1 | base | 2,003 | 2,001 | 2,007 | 2 | 6 | 6,187 |
| 1 connection, 1 | head | 2,003 | 2,001 | 2,007 | 2 | 6 | 6,187 |
| 1 connection, 2 | base | 2,003 | 2,001 | 2,083 | 2 | 6 | 6,263 |
| 1 connection, 2 | head | 2,003 | 2,001 | 2,070 | 2 | 6 | 6,250 |
| 1 connection, 3 | base | 2,003 | 2,001 | 2,010 | 2 | 6 | 6,190 |
| 1 connection, 3 | head | 2,003 | 2,001 | 2,027 | 2 | 6 | 6,207 |
| 64 connections, 1 | base | 32,066 | 32,001 | 534 | 71 | 132 | 65,169 |
| 64 connections, 1 | head | 32,067 | 32,001 | 782 | 75 | 132 | 65,419 |
| 64 connections, 2 | base | 32,066 | 32,001 | 531 | 68 | 132 | 65,163 |
| 64 connections, 2 | head | 32,067 | 32,001 | 882 | 75 | 132 | 65,522 |
| 64 connections, 3 | base | 32,067 | 32,001 | 533 | 70 | 132 | 65,167 |
| 64 connections, 3 | head | 32,066 | 32,001 | 761 | 71 | 132 | 65,394 |

The reads and writes are the same on both sides: one `recvfrom` and one `sendto` for each write of
16. With one connection `epoll_wait` moves by run, not by side. With 64 connections the head calls
`epoll_wait` more often in every run: 761 to 882 against 531 to 534, about 230 to 350 more in
512,000 requests (`accept4` counts the 64 accepts and the probe's tries past them).