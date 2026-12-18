- An HTTP/1.1 connection that has waited 6 to 7 seconds for its next request lends its read
  buffer and buffer of answers to its thread, which keeps 32 of each and frees the rest to the
  allocator: about 3.6 KB less live heap a waiting connection, though resident memory did not
  fall in the readings.
  [App settings](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#connection-budget),
  [#3435](https://github.com/corten-run/corten/pull/3435)