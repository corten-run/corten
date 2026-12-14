- The Request Cost record now includes native syscall totals and requested and usable allocator
  bytes alongside the verdict, so reviewers can read all three from the job logs.
  [#3123 Count syscalls and allocated bytes per request, and measure lock changes with more than one worker](https://github.com/corten-run/corten/issues/3123).
