- The JSON API benchmark now splits HTTP record reads across two fixed workers and checks CPU headroom for each process.
  [#3253 JSON API cannot verify its HTTP-upstream timing because its single Node upstream saturates for Corten, axum + Maud and ntex](https://github.com/corten-run/corten/issues/3253)
