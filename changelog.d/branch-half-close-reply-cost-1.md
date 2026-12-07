- The [request-cost kit](https://github.com/corten-run/corten/blob/main/bench/request-cost/README.md#the-cases) counts the successful reply after a client half-closes, and verifies that Corten's own HTTP/1.1 connection read EOF before writing it.
  ([#2724 Count the half-close paths of Corten's own HTTP/1.1 connection in the request-cost kit](https://github.com/corten-run/corten/issues/2724))
