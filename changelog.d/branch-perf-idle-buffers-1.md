- An idle HTTP/1.1 connection that read short requests holds no read buffer and no buffer of
  answers: it lends them to its thread, which keeps at most 32 of each for its other connections,
  about 3.6 KB less a waiting connection.
  [App settings](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#connection-budget),
  [#3435](https://github.com/corten-run/corten/pull/3435)
