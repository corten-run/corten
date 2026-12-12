- The default logger formats short events, including warnings for refused HTTP/1.1 reply heads,
  without allocating a line buffer. Longer events are still written in full. [#2845 Recover the cost of the refused-head warning on Corten's own connection](https://github.com/corten-run/corten/issues/2845).
