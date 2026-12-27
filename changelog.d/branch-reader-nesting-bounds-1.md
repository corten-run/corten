- Form, query and route parameter names and values nest at most 32 levels, JSON values at most 128 types, and a read more than
  8 levels deep is refused once it has used 1 MiB of stack: as input that does not fit, or a 400 for JSON. How deep a wide type
  reads depends on the build: a debug test may get a 400. Types with serde's `tag`, `untagged` or `flatten` are outside it
  ([the bounds and their limits](https://github.com/corten-run/corten/blob/main/docs/design.md#limit-form-nesting)).
