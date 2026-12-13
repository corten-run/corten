- A request that names an entity tag no longer makes Corten read more than 2 MiB of an
  exact-size body it does not hold: a larger one is sent untagged and unread, as without the condition
  ([#3120 Bound the memory a conditional request makes Corten read from an exact-size body it does not hold](https://github.com/corten-run/corten/issues/3120)).
