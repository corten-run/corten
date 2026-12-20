# The counted kit's local records

Taken on one x86-64 Linux build host with the kit at each head, as each file's first lines say.
The hosted Request Cost job's record for the pull request is the one that decides; these are what
the plan was declared on.

- `table.md`: the pull request's code (`08921625c3`, `main` merged in; the head `1f64493df1`
  differs from it in comments, a test's message and docs) against `main` at `501a9c66b2`.
  Instructions: the 30 cases that open a connection for each request count 476 to 1,372 a
  connection fewer; of the other 94, 28 are lower, 7 the same and 59 higher, none by more than
  +0.05% (`json-value` +167, +0.04%; a request on an open connection +2 to +6). Allocations: those
  30 cases each make one allocation and one free more a connection; the other 94 are unchanged.
  Idle: 640,000 live bytes fewer over 5,000 held connections in each of the six rows, 128 a
  connection.
- `box-alone.md`: the first commit alone (`64a1bc6ae9` against `6249a56f60`), every task boxed at
  its first size, 1,144 bytes: the same instruction saving, and 128 bytes more for each held
  connection in every idle row, which is why the task was then brought under 1,024 bytes.
- `every-task-boxed.md`: `b63c5c995a` against `6249a56f60`, the task at 992 bytes and every task
  boxed: 128 bytes fewer a held connection. A TLS connection's task, 2,208 bytes, held 128 more
  boxed (`../tls-held/`), which is why the head boxes a task only where the box takes less room.

Sizes (measured, `-Zprint-type-sizes` of the kit's probe, release): the task of a connection with
no step 1,144 bytes at `6249a56f60` and 992 at `b63c5c995a` and at `1f64493df1`; through `serve_wrapped` with a step
that gives the TCP stream 1,168 and 1,016; the connection's future 672 and 616; the wait for
shutdown and the drain (`until_done`) 296 and 208. In the crate's optimized tests, which have
Tokio's multi-thread runtime compiled in, `main` at `501a9c66b2` against `08921625c3`: the task
through `serve_wrapped` with a step that gives the TCP stream 1,160 and 1,024, and with no step
1,024 at the head; the connection's future 680 and 624; the staged page's stage future 1,992,
handler future 664 and request 192 at both.