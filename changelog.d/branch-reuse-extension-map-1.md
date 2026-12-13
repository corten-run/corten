- A request's extension map is reused on its thread once its last extractor, one that reads only
  the request's parts, is done with it and it holds no more than seven entries, so the next
  request read on that thread need not allocate a map and its table.
  [#2838 With 32,000 connections each waiting 10 ms, Corten serves 51% of ntex's rate at 1.9 times its CPU a request (HttpArena async)](https://github.com/corten-run/corten/issues/2838)
