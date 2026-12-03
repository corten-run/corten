- With `own_http1` on, a handler whose client closes mid-call runs to the app's deadline (30 s
  unless set), since a close looks like a half-close; its `Signal` reports that, not
  `Disconnected`.
  See [#2406 Corten's own HTTP/1.1 connection drops a finished request unanswered when its client has only closed its sending side, as hyper does: decide whether to answer it once hyper is no longer the reference](https://github.com/corten-run/corten/issues/2406).
