- On Linux, Corten's HTTP/1.1 connection looks for a client's end or reset before each
  handler without leaving a waker on a plain TCP socket, so a keep-alive request takes fewer
  instructions. A handler that waits is still woken by its client's end or reset as before.
  [#3462 Look before a handler on a plain socket without leaving the waker](https://github.com/corten-run/corten/pull/3462)
