- Unencoded error responses with `Content-Type: text/plain` use the API's error format or the
  browser's error page regardless of case or parameters. Content-coded errors and different
  subtypes such as `text/plain-example` keep their nonempty bodies.
  [App guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#error-pages).
