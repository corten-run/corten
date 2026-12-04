- Static files keep the matching `200` response's ETag on an `If-None-Match` `304`, including when the file is dynamically compressed.
  [#2753 An If-None-Match-only static 304 loses the weak validator of a dynamically encoded 200](https://github.com/corten-run/corten/issues/2753)
