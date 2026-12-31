- A program that serves an API with `Router::of` and has no `App` no longer holds the code of pages, so its
  binary is smaller: SIZES
  ([#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)).
