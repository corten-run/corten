- A planned API read or write on Corten's HTTP/1.1 connection no longer looks up `Host` a second
  time, reads no `Accept-Encoding` offer when the head offered no coding, and skips the same-origin
  check's `Origin` and `Sec-Fetch-Site` lookups for a write that sent neither. Answers are unchanged.
  [#3411 Skip header lookups the head's note already answers on the planned path](https://github.com/corten-run/corten/pull/3411)
