- In an app with a planned API read or write, Corten's HTTP/1.1 connection no longer builds the
  request's header map for a head the plan may answer, on a connection whose last request a plan
  answered: the plan's checks read the head's lines where they are, and the map is built, the same
  as before, only when something other than the plan reads the request. Header limits and refusals
  are checked as the head is read, as before, and answers are unchanged.
  [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path)
