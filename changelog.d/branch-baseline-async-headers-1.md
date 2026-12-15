- `Policy::without_security_headers()` sends none of the security headers, and
  `Policy::without_default_cache_control()` no `private, no-cache` on an answer that says nothing
  of caching and is no visitor's, for an app no browser loads as a page. The defaults are unchanged.
  [App settings](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#caching),
  [#3363](https://github.com/corten-run/corten/pull/3363)
