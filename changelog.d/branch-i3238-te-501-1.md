- The HTTP/1 server now answers `501` and closes before calling your handler for `Transfer-Encoding: gzip, chunked` or any other list ending in `chunked` instead of passing on a still-coded body.
  [#3238 Corten's own HTTP/1.1 connection passes a gzip transfer-coded body to the handler undecoded instead of answering 501](https://github.com/corten-run/corten/issues/3238)
