- The error page Corten draws in place of another Corten app's failure, relayed inline, keeps that
  failure's caching marks: when the failure was one visitor's, the page is sent `private`, without the
  caching headers a CDN reads first
  ([Caching](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#caching)).
