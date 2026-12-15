- Mixed Production warms each app for 30 s before timing, the same as Catalog, Marketplace and JSON API, so JIT runtimes are compared once warm.
  [#1851 Load phases run 15 s after a 10 s warmup, and nothing shows the JIT runtimes had reached steady state or that any app's memory holds over time](https://github.com/corten-run/corten/issues/1851)
