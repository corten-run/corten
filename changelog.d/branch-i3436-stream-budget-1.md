- `App::compressed_streams(bytes)` sets how much memory the coders of compressed streams may hold
  at once, 256 MiB unless set.
  [#3436 The compressed-stream budget is a fixed 256 MiB with no App setting, so a 128 MiB app runs out of memory before the budget refuses a gzip stream, and the live examples strip Accept-Encoding from streams to stay inside it](https://github.com/corten-run/corten/issues/3436)
