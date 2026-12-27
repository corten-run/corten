- Form, query and route parameter names and values nest at most 32 levels, JSON values at most 128 types,
  and past 8 levels a read uses at most 1 MiB of stack; a deeper one is refused as input that does not
  fit, or a 400 for JSON. How deep a wide type that holds itself reads now depends on the build: a debug
  test of one may get a 400
  ([the bounds, and what is outside them](https://github.com/corten-run/corten/blob/main/docs/design.md#limit-form-nesting)).
