- Ordinary responses on the default HTTP/1 connection take fewer instructions. Response-version handling and its debug log are unchanged.
  See [#2472 The answer-version check costs hyper's default connection about 21 instructions a request where one comparison was expected](https://github.com/corten-run/corten/issues/2472).
