- Request Cost now shows both the bytes an allocation asks for and the space jemalloc gives it
  across eight request cases, without changing the verdict.
  [#3123 Count syscalls and allocated bytes per request, and measure lock changes with more than one worker](https://github.com/corten-run/corten/issues/3123)
