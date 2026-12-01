- Unencoded `text/plain` error bodies held in memory use the API's error format or the browser's
  error page regardless of case or parameters. Streams, content-coded bodies and different subtypes
  such as `text/plain-example` are kept. Replacing a body also drops its old digests and validators.
  [App guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#error-pages).
