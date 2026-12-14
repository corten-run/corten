- Corten's own tests now declare Tokio 1.50 as their minimum. Apps can still use Tokio 1.47.
  [#3291 The crate's tests do not build below tokio 1.51.1, and at 1.51.1 one paused-clock upload test reads 30.016 s for 30 s](https://github.com/corten-run/corten/issues/3291)
