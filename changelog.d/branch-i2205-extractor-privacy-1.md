- Staged routes with a custom extractor no longer share, keep or tag answers when request
  identity cannot be verified. After upgrading all origins, purge affected URLs from shared
  caches you operate; the change cannot recall fresh copies.
  [#2205 An extractor that replaces the request's submit-key signal after dispatch reads it lets a keyed text or Json answer stay shareable](https://github.com/corten-run/corten/issues/2205)
