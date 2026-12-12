- On plain TCP on Linux, an HTTP/1.1 handler still waiting after its client's FIN gets a
  `100 Continue` sent ahead of its answer: a client that closed the connection resets it and the
  handler is dropped with `Disconnected`; a half-closed client reads its answer. [#3085 Corten keeps a cancelled request's upstream call running after the client's FIN, where ASP.NET and Express cancel it](https://github.com/corten-run/corten/issues/3085)
