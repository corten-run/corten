- Use `corten::http::Body::wrap_feed` to wrap a live feed for metrics or presence while still releasing idle subscribers on HTTP/1 disconnect.
  [#3109 Only a doc-hidden Body::wrap_feed keeps a wrapped feed's idle-FIN teardown, so an app that wraps a feed body holds its reader and the Live benchmark's Corten adapter uses an API no app may](https://github.com/corten-run/corten/issues/3109).
