# System calls with the look before the yield

The second review of [#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462)
traced the extra `epoll_wait` calls under 16 pipelined requests a write to the connection's yield
after 16 answers in a row: the head yielded with no read waker on the socket, where the base still
held the one its last look left. `0f1e80de64` makes the look that leaves the waker just before that
yield.

`strace -f -c` of the kit's `example` probe (configuration `plain`, a current-thread runtime, glibc's
allocator), built from the base `5ff590ad49`, the old head `c94f8ee566` and the head `0f1e80de64`, on
one 32-thread AMD Ryzen 9 9955HX host with Linux 7.0: 64 kept connections, each writing 16
`GET /unstaged` requests at a time and reading their 16 answers before the next write, 500 writes
each (512,000 requests), four runs a side, interleaved (`yield.sh`, `pipe16n.py`; the records are
in `runs/`). Every run answered all 512,000 requests.

| Run | Side | `recvfrom` | `sendto` | `epoll_wait` | `accept4` | `epoll_ctl` | Total |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | base | 32,066 | 32,001 | 531 | 68 | 132 | 65,163 |
| 1 | old head | 32,066 | 32,001 | 851 | 69 | 132 | 65,484 |
| 1 | head | 32,066 | 32,001 | 534 | 71 | 132 | 65,167 |
| 2 | base | 32,066 | 32,001 | 533 | 70 | 132 | 65,165 |
| 2 | old head | 32,066 | 32,001 | 776 | 70 | 132 | 65,408 |
| 2 | head | 32,066 | 32,001 | 532 | 69 | 132 | 65,164 |
| 3 | base | 32,066 | 32,001 | 533 | 70 | 132 | 65,165 |
| 3 | old head | 32,067 | 32,001 | 853 | 69 | 132 | 65,486 |
| 3 | head | 32,066 | 32,001 | 534 | 71 | 132 | 65,169 |
| 4 | base | 32,066 | 32,001 | 531 | 68 | 132 | 65,162 |
| 4 | old head | 32,066 | 32,001 | 817 | 68 | 132 | 65,448 |
| 4 | head | 32,066 | 32,001 | 531 | 68 | 132 | 65,162 |

The head's `epoll_wait` count is the base's again: 531 to 534 against 531 to 533, where the old head
made 776 to 853. Reads and writes are the same on all three sides.
