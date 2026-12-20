- Corten's HTTP/1.1 connection reads each request's head where it built it and moves only its
  parts into the request, instead of moving the whole head first, so a request costs a few
  instructions less. Every request is answered as before.
  [#3509 Read a request's head where it was built](https://github.com/corten-run/corten/pull/3509)
