- Compression now honors `no-transform` in any letter case or on a later `Cache-Control` line, without mistaking another directive's text for it.
  [#2408 Compression misses a no-transform directive on a second Cache-Control line or in uppercase, and treats quoted text as the directive](https://github.com/corten-run/corten/issues/2408).
