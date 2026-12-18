- An HTTP/1.1 connection that has waited about two seconds for its next request, after short
  requests, holds no read buffer and no buffer of answers: it lends them to its thread, which
  keeps at most 32 of each for its other connections, about 3.6 KB less a waiting connection.
  Requests that follow each other sooner keep them, at no cost.
  [App settings](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#connection-budget),
  [#3435](https://github.com/corten-run/corten/pull/3435)
