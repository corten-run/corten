- Corten's own HTTP/1.1 connection gives a handler at most two pieces of a request's body before letting other connections run, so a flood of one-byte chunks no longer doubles a new client's wait.
  ([#2644 A new client waits longer under a flood of one-byte chunks on Corten's own connection](https://github.com/corten-run/corten/issues/2644))
