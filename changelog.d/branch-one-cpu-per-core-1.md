- The guide now suggests `per_core()` on a server with one CPU too: with hundreds of requests waiting at once, the
  default runtime there answers some of them much later
  ([#1447 Benchmark: measure and report application scaling at 1, 2, 4 and 8 vCPUs](https://github.com/corten-run/corten/issues/1447)).
