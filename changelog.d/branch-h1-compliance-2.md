- With `own_http1` on, a chunk size line outside HTTP's grammar fails the body, padding on a size
  line counts toward the 16 KiB extension limit, more than 32 bytes of empty lines before a request
  are a `400` (an HTTP/2 preface behind them included), and a method as long as a
  `max_request_head` of more than 17 bytes, with no empty lines before it, is a `501` (hyper's
  connection answers `431`).
  See [Corten's own connection](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#cortens-own-connection) and [#2635 Refuse what HTTP/1.1 forbids in targets, CONNECT, chunk lines and empty lines](https://github.com/corten-run/corten/pull/2635).
