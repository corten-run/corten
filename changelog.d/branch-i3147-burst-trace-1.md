- The design notes now say why `App::per_core()` answers open connections later than the
  default runtime while a TCP-only burst is accepted on a socket they share: 16 workers wait in
  `accept4` on one queue. With the listen depth Corten asks for, `per_core()` was not slower.
  [#3147 A burst of new connections stalls in-flight requests on per_core() workers for 44 to 88 ms](https://github.com/corten-run/corten/issues/3147)
