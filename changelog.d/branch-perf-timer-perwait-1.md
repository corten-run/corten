- On a per-core worker a `corten::time` wait made for a duration reads the clock once, not five times, and one due within 204.8 ms costs the same to queue and end however many wait; while waits keep being made there, a busy worker ends its due ones within about a millisecond.
  A wait already past its deadline when first polled may now end at the worker's next look, not at that poll.
  [#3460 File a per-core worker's waits by timer step](https://github.com/corten-run/corten/pull/3460)
