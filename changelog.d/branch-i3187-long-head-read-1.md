- When an HTTP/1.1 request head grows the read buffer past 8 KiB, Corten releases it while waiting with nothing unread and offers up to 8 KiB for the next read instead of 2,560 bytes.
  ([#3187 A new client waits 9 to 14% longer under CPU-bound header floods on Corten's own connection than on hyper's](https://github.com/corten-run/corten/issues/3187))
