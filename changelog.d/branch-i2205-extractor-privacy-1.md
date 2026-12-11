- A submit key, caller or locale read on a staged route now reaches the answer's caching even
  through a `Req` whose signal an extractor or handler replaced or removed, including in a task
  the handler moves that `Req` to, and a keyed answer loses its `Last-Modified`. Purge affected
  URLs from shared caches after upgrading.
  [#2205 An extractor that replaces the request's submit-key signal after dispatch reads it lets a keyed text or Json answer stay shareable](https://github.com/corten-run/corten/issues/2205)
