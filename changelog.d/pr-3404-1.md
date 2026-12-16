- A JSON API `POST` whose handler reads the body as `String` or `Bytes` (after `Params` or nothing) now takes the planned write on a native HTTP/1.1 connection, as `Json<T>` does, with the same limits, deadline, panic handling and origin checks.
  [#3404 Plan a POST that reads its body as String or Bytes](https://github.com/corten-run/corten/pull/3404)
