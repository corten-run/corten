- On Corten's own connection, a request that accepts no coding now gets the
  `Vary: accept-encoding` of a buffered answer which brings its type at most with the head, not
  through the header map. Browsers normally offer a coding, so most of their answers are written
  as before. The bytes sent and the headers middleware and layers see are the same.
  [The request path](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-request-path)
