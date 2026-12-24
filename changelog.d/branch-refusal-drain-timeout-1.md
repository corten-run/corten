- The header timeout no longer cuts short the brief wait in which a closing connection reads what its
  client is still sending. Before, a request refused just as that timeout ran out could end in a reset
  that lost the answers its client had yet to read
  ([#2681 Answer a client that has closed only its sending side](https://github.com/corten-run/corten/pull/2681)).
