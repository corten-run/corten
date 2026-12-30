- The guide says what to do on 24 or more CPUs without `App::per_core()`: shorten Tokio's event interval
  ([#3689 On 24 CPUs Corten's default runtime leaves more CPUs idle than a hyper server on the same shared runtime, and serves 22% less at 512 connections](https://github.com/corten-run/corten/issues/3689)).
