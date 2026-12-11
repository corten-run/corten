- Compression no longer waits for a custom body that declares its length or adds a content
  coding to app-transfer-coded bodies. A deferred static range leaves those bodies whole;
  an empty `412` drops the discarded body's transfer coding.
  [#2560 Compression waits for an exact-sized streaming response before returning its headers](https://github.com/corten-run/corten/issues/2560).
