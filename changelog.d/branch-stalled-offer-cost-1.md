- The [request-cost kit](https://github.com/corten-run/corten/blob/main/bench/request-cost/README.md#the-cases) counts a queued batch of HTTP/1.1 replies offered after a read fails with the writer stalled, and checks that all replies arrive in order.
  ([#2724 Count the half-close paths of Corten's own HTTP/1.1 connection in the request-cost kit](https://github.com/corten-run/corten/issues/2724))
