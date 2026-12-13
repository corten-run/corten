- Under `Policy::hsts`, a route that says `unstaged` now sends `Strict-Transport-Security` on
  every answer the router makes at its path (its handler's, the host check's `421` and `400`,
  `404`, `405`, `501` and a panic's `500`), as staged answers did.
  [#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)
