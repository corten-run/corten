- Staged routes with a custom extractor no longer share, keep or tag answers when request
  identity cannot be verified. Extractor signatures are unchanged.
  [#2205 An extractor that replaces the request's submit-key signal after dispatch reads it lets a keyed text or Json answer stay shareable](https://github.com/corten-run/corten/issues/2205)
