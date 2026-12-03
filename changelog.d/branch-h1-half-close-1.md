- With `own_http1` on, a client that half-closes after complete requests gets their answers,
  in order, and then the connection closes.
  See [#2406 Corten's own HTTP/1.1 connection drops a finished request unanswered when its client has only closed its sending side, as hyper does: decide whether to answer it once hyper is no longer the reference](https://github.com/corten-run/corten/issues/2406).
