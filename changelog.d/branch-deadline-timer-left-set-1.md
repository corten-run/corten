- A kept-alive connection's deadline timer stays set between requests whose handlers wait,
  instead of being reset for each: it is set again only when it would fire after a request's
  deadline, or fires before one.
  [#2838 With 32,000 connections each waiting 10 ms, Corten serves 51% of ntex's rate at 1.9 times its CPU a request (HttpArena async)](https://github.com/corten-run/corten/issues/2838)
