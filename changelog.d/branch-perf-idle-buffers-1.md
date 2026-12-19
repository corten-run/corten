- An HTTP/1.1 connection that has waited 6 to 7 seconds for its next request frees its read
  buffer and buffer of answers: about 3.6 KB less live heap for each such connection, which
  connections that come later reuse, though resident memory did not fall in the readings. The
  first request after that makes them again, three allocations and about 500 to 1,000
  instructions more; requests that follow each other sooner pay about 9 instructions to look at
  the clock's mark, and a connection for each request pays nothing measurable.
  [App settings](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#connection-budget),
  [#3435 Free an idle connection's read and answer buffers after six seconds](https://github.com/corten-run/corten/pull/3435)
