- Compression no longer waits for a custom body just because it declares its length, or
  adds a content coding to a response whose app supplies its own transfer coding. Static files
  with a deferred byte range are sent whole after matching preconditions when middleware has
  already transfer-coded the body.
  [#2560 Compression waits for an exact-sized streaming response before returning its headers](https://github.com/corten-run/corten/issues/2560).
