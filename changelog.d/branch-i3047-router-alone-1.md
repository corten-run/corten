- `Router::of(policy).api(prices::api)` serves an API with no `App`, on a `Server`: the host and same-origin
  checks, a deadline, a body limit and JSON failures as in an app, and no pages, health paths or access
  log. Its module says `standalone`: `#[corten::routes(api = Prices, standalone)]`
  ([#3047 Design a typed router that is safe to serve without App](https://github.com/corten-run/corten/issues/3047)).
