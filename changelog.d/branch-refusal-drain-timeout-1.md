- The header timeout no longer cuts short a closing connection's brief wait for what its client is
  still sending. Before, a request refused just as the timeout ran out could end in a reset that lost
  answers its client had yet to read
  ([#3686 Keep the header timeout from cutting short a closing connection's last reads](https://github.com/corten-run/corten/pull/3686),
  after [#2681 Answer a client that has closed only its sending side](https://github.com/corten-run/corten/pull/2681)).
