- A kept-alive connection's deadline timer stays set between requests that wait instead of being
  reset for each, and a request's extension map is reused on its thread once its extractors are
  done with it, saving allocations on routed requests.
  [#2838 With 32,000 connections each waiting 10 ms, Corten serves 51% of ntex's rate at 1.9 times its CPU a request (HttpArena async)](https://github.com/corten-run/corten/issues/2838)
