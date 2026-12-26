- Form, query and route parameter names and values nest at most 32 levels, and a JSON value is read
  through at most 128 types; a deeper one is refused as input that does not fit
  ([the bounds, and the serde attributes outside them](https://github.com/corten-run/corten/blob/main/docs/design.md#limit-form-nesting)).
