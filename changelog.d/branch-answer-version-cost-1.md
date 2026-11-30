- HTTP/1 answers retain version normalization and its debug log without lending response storage to the logger.
  See [#2472 The answer-version check costs hyper's default connection about 21 instructions a request where one comparison was expected](https://github.com/corten-run/corten/issues/2472).
