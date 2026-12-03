- With `own_http1` on, a chunk size line outside HTTP's grammar fails the body, more than 32 bytes
  of empty lines before a request are a `400`, and a method that fills over 17 bytes of
  `max_request_head` is a `501` (hyper's connection answers `431`).
  See [#2635 Refuse what HTTP/1.1 forbids in targets, CONNECT, chunk lines and empty lines](https://github.com/corten-run/corten/pull/2635).
