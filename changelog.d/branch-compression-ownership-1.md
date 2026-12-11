- Compression and the ETag step no longer wait for a custom body that declares its length:
  such a body (and a request body sent back as the answer) goes out uncompressed and untagged
  with its trailers, unless the request's `If-None-Match` names a tag. Neither compressor adds
  a content coding under an app's own transfer coding; a bare `chunked` still gets one inside
  it. A deferred static range leaves a transfer-coded body whole; an empty `412` drops the
  discarded body's transfer coding.
  [#2560 Compression waits for an exact-sized streaming response before returning its headers](https://github.com/corten-run/corten/issues/2560),
  [#2561 Compression puts Brotli outside an app's gzip transfer coding](https://github.com/corten-run/corten/issues/2561).
