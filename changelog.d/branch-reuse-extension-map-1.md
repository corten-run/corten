- A request's extension map is reused on its thread once its last extractor (one that reads only
  the request's parts) or a planned API read or write is done with it, if it holds at most seven
  entries, so the next request on that thread need not allocate one.
  [#2838 With 32,000 connections each waiting 10 ms, Corten serves 51% of ntex's rate at 1.9 times its CPU a request (HttpArena async)](https://github.com/corten-run/corten/issues/2838)
