- An API of several routes modules has one OpenAPI document: each other module names its route by
  path, `openapi = crate::api::ApiDoc`. A schema given to `Operation::response_body` can refer to
  its own `#/$defs`
  ([#3628 Remove traps app builders met in APIs, tools and error messages](https://github.com/corten-run/corten/pull/3628)).
