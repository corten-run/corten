- A route's path value with no `%` is read as written instead of through the percent decoder, and
  a planned API read moves its URI into what a panic or deadline failure logs instead of copying
  it. Answers and logs are unchanged.
  [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path),
  [#3488](https://github.com/corten-run/corten/pull/3488)
