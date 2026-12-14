- Corten's HTTP/1 connection takes fewer reference counts on a request's head and does less header-map work per request, with the same bytes on the wire.
  [#2838 With 32,000 connections each waiting 10 ms, Corten serves 51% of ntex's rate at 1.9 times its CPU a request (HttpArena async)](https://github.com/corten-run/corten/issues/2838).
