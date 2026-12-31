- `corten::service(handler)` serves one handler on a `corten::Server` with no `App`, and
  `corten::stage::Floor` puts the host and same-origin checks, a panic's `500` and the floor's
  headers around it or any other tower service
  ([#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)).
