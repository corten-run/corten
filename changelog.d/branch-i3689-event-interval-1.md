- The guide says what to do on a server with 24 or more CPUs that cannot use `App::per_core()`: build
  the Tokio runtime with a shorter event interval, so that requests do not wait while CPUs are idle
  ([many CPUs without per_core](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#many-cpus-without-per_core)).
