- The [request-cost kit](https://github.com/corten-run/corten/blob/main/bench/request-cost/README.md#the-cases) counts the empty `503`
  that Corten's own connection sends at the quiet timeout after an HTTP/1 client half-closes.
  ([#2724 Count the half-close paths of Corten's own HTTP/1.1 connection in the request-cost kit](https://github.com/corten-run/corten/issues/2724))
