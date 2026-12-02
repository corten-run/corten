- The host check now answers `400` to a request-target with a byte outside ASCII and to `*` with a
  method other than `OPTIONS`, answers `OPTIONS *` with `204` and an `Allow` of the app's methods,
  and answers a `CONNECT` to a host and port whose `Host` is valid with `501` before routing (a
  `400` when its port is missing, empty or past 65535), on both connections.
  See [Host names](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#host-names).
