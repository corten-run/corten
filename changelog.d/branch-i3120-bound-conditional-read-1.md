- A request that names an entity tag no longer makes Corten read more than 2 MiB of an
  exact-size body it does not hold, and `If-None-Match: *` gets its `304` without that body being read
  ([#3120 Bound the memory a conditional request makes Corten read from an exact-size body it does not hold](https://github.com/corten-run/corten/issues/3120)).
