- `Media` downloads and `Json<T>` answers now build their response headers with less work, without changing the bytes sent.
  The [request-cost kit](https://github.com/corten-run/corten/tree/main/bench/request-cost) now checks all three answer paths.
