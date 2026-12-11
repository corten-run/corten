- Compression and the ETag step no longer wait for a custom body of known length: it goes out
  uncompressed with its trailers. No content coding goes under an app's own transfer coding.
  [#2560 Compression waits for an exact-sized streaming response before returning its headers](https://github.com/corten-run/corten/issues/2560),
  [#2561 Compression puts Brotli outside an app's gzip transfer coding](https://github.com/corten-run/corten/issues/2561).
