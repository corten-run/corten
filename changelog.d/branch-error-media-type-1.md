- Held, unencoded `text/plain` failures use the API error format or browser error page regardless of case.
  Unreadable detail and detail from repeated `Content-Type` fields are omitted; other subtypes,
  streams and coded bodies pass through the error filter. Replacements drop stale representation
  headers and preserve `Content-Range` on 416 error pages. [App guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#error-pages).
