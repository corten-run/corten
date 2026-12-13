- The JSON API benchmark now refuses an upstream pinned to fewer CPUs than its two workers, keeps a k6 timeout from stopping the shared upstream, and checks each worker's receipt and epoch in functional and cold observations.
  [#3274 Split JSON API upstream reads across two workers](https://github.com/corten-run/corten/pull/3274)
