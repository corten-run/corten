## 0.6.1 (2026-12-23)

0.6.1 is a security release: 0.6.0 with the fix for
[GHSA-h2xw-h585-w2gh An error page could let a shared cache keep one visitor's failure](https://github.com/corten-run/corten/security/advisories/GHSA-h2xw-h585-w2gh)
and no API change. Versions 0.2.0 to 0.6.0 are affected. To take it, run `cargo update -p corten-run`, naming
every other Corten crate your app depends on in the same command (`-p corten-ui`), then rebuild and
redeploy.

- The error page for a failure that is one visitor's stays private: when the failure's
  `Cache-Control` or CDN caching header names `private` or `no-store`, or it was one visitor's in
  another Corten app relayed inline, the page is sent `private` with no CDN caching header
  ([Error pages](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#error-pages)).
