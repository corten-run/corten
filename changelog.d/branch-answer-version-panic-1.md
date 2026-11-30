- An answer marked HTTP/0.9 or HTTP/3 is now sent as HTTP/1.1 (HTTP/1.0 to an HTTP/1.0 request)
  on both connections, where hyper's connection panicked and Corten's own closed.
  See [#2391 A handler's answer marked with a version HTTP/1.1 cannot carry (HTTP/3, HTTP/0.9) panics hyper's connection task on the default connection, where Corten's own connection refuses it](https://github.com/corten-run/corten/issues/2391).
