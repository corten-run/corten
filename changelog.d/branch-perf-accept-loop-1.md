- Corten's accept loops now poll their wait for shutdown only when it wakes, not at each
  connection they accept, so each new connection takes fewer instructions. Shutdown behaves as
  before.
  [#3461 Wait for shutdown once in each accept loop, and poll it only when it wakes](https://github.com/corten-run/corten/pull/3461)