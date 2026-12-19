- With a planned API read or write, Corten's HTTP/1.1 connection no longer builds the header map
  of a head the plan may answer, behind a request a plan answered, until the connection mixes in
  other requests: the plan reads the head's lines in place, and anything else gets the same map
  as before. Answers are unchanged.
  [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path),
  [#3447](https://github.com/corten-run/corten/pull/3447)
