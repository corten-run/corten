- An HTTP/1.1 connection idle 6 to 7 seconds frees its two buffers, about 3.6 KB of heap. Its next
  request makes them again (three allocations, about 500 to 1,000 instructions); other requests pay
  about 9 instructions, a connection for each request nothing measurable.
  [App settings](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#connection-budget),
  [#3435 Free an idle connection's read and answer buffers after six seconds](https://github.com/corten-run/corten/pull/3435)
