- On Linux, `corten::serve` asks for 1,024 queued connections for each worker that drains its
  shared listening socket (capped by `net.core.somaxconn`), so a burst on a host with 32 or
  more CPUs can wait in the queue instead of being dropped. A listener the app binds keeps its
  own depth.
  [#3455 From 32 CPUs on Linux, size the shared listening socket by the workers that drain it](https://github.com/corten-run/corten/issues/3455)
