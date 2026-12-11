- Native JSON API record reads (Corten, axum + Maud, ntex, Gin, Spring, ASP.NET, Drogon) now finish or close their upstream connection before answering, including on errors and timeouts. Pages and forms are unchanged.
  See [#2412 JSON API r135 cannot pass its native audit for upstream retries and response completion](https://github.com/corten-run/corten/issues/2412).
