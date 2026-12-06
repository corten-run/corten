- A dynamically compressed static file keeps the matching `200` response's weak ETag on an `If-None-Match` `304`.
  [#2753 An If-None-Match-only static 304 loses the weak validator of a dynamically encoded 200](https://github.com/corten-run/corten/issues/2753)
