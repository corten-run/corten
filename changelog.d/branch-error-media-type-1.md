- Unencoded `text/plain` error bodies held in memory use the API's error format or the browser's
  error page regardless of case or parameters. The error filter leaves streams, coded bodies and
  different subtypes such as `text/plain-example` alone. A replacement drops the old transfer
  coding, trailer declaration, digests and validators. A 416 error page keeps the resource's
  `Content-Range`.
  [App guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#error-pages).
