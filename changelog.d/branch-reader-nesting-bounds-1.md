- Form, query and route parameter names and values nest at most 32 levels, and a deeper one is refused
  as input that does not fit; a JSON value is read through at most 128 types, and past 8 levels
  into at most 128 KiB of them (45 levels of a type of 120 `Option<String>` fields), and a body past
  either is a 400
  ([the bounds, and the serde attributes outside them](https://github.com/corten-run/corten/blob/main/docs/design.md#limit-form-nesting)).
