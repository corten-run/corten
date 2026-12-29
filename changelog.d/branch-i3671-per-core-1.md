- The guide says when to choose `App::per_core()`: on a server with 16 or more CPUs whose handlers never block a
  thread. It gives what the setting gains on each size of server and where the default is as good
  ([one event loop per core](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#one-event-loop-per-core),
  [#3690 Say when to choose per_core(), and what the default runtime loses to it](https://github.com/corten-run/corten/pull/3690)).
