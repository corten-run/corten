- With `App::own_http1`, a client that closes its sending side (a TCP half-close) after a
  complete request now gets its answer, and every complete request it pipelined before that,
  in order; the connection then closes. A request it had not finished sending is still not
  answered. hyper's connection, the default, still answers none of them.
  See [#2406 Corten's own HTTP/1.1 connection drops a finished request unanswered when its client has only closed its sending side, as hyper does: decide whether to answer it once hyper is no longer the reference](https://github.com/corten-run/corten/issues/2406).
