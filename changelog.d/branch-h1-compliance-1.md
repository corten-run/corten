- The host check now answers `400` to a request-target with a byte outside ASCII and to `*` with a
  method other than `OPTIONS`, answers `OPTIONS *` with `204` and an `Allow` of the app's methods,
  and answers a `CONNECT` to a host and port with `501` before routing, on both connections.
  See [Host names](docs/guide/app.md#host-names).
