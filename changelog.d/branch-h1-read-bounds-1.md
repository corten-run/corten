- Clarify [HTTP/1.1 connection sizing](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#connection-budget)
  and the [dropped-body connection reuse rule](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#cortens-own-connection):
  a read buffer can outlive the request that grew it, and the 24 KiB reuse threshold is not a socket-read cap.
  [#2974 A connection waiting with part of a head behind a large body keeps a 256 KiB read buffer, which the per-connection sizing does not count](https://github.com/corten-run/corten/issues/2974).
