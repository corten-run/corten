- Custom exact-size bodies go uncoded. A `GET` offering a coding or a `HEAD` no longer gets a generated
  `ETag` to revalidate. `If-None-Match` naming a tag or `*` still reads the body. App transfer coding
  blocks content coding, except bare `chunked`.
  [#2560 Compression waits for an exact-sized streaming response before returning its headers](https://github.com/corten-run/corten/issues/2560),
  [#2561 Compression puts Brotli outside an app's gzip transfer coding](https://github.com/corten-run/corten/issues/2561).
