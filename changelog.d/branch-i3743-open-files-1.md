- On Linux, `serve` and the other `serve_*` functions raise the process's soft limit on open files to its hard limit, so an
  app in a default container no longer stops at about 1,000 connections. Set `App::max_connections` if you relied on that
  ([#3743 serve keeps the soft open-file limit it was started with, so an app in a default container stops accepting at about 1,000 connections](https://github.com/corten-run/corten/issues/3743)).
