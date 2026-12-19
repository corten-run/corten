- Corten's HTTP/1.1 connections reuse a closed connection's list of header places, so one that
  closes after a request allocates one less buffer. Short answer lengths skip a copy call.
  [#3465 Keep a closed connection's list of lines for the thread's next, and write a short length without a copy](https://github.com/corten-run/corten/pull/3465)
