- A thread of Corten's HTTP/1.1 connections keeps one emptied list of a head's line places for its
  next connection, so a connection that closes after one request allocates one less buffer, and
  an answer's length of up to three digits is written without a copy call. Answers are unchanged.
  [#3465 Keep a closed connection's list of lines for the thread's next, and write a short length without a copy](https://github.com/corten-run/corten/pull/3465)