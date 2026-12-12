- Corten's own HTTP/1.1 connection reads a head of a few KiB in one read and parses it once after the first such head, as hyper does; while heads stay that long, a waiting connection keeps an 8 KiB read buffer.
  ([#3187 A new client waits 9 to 14% longer under CPU-bound header floods on Corten's own connection than on hyper's](https://github.com/corten-run/corten/issues/3187))
