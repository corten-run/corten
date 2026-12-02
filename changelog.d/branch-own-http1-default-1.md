- **Breaking:** Apps that never set `App::own_http1` now use Corten's own connection instead of hyper.
  It drops response trailers, and a pipelined handler can run before earlier answers are flushed
  ([what differs](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#cortens-own-connection)).
  Set `App::own_http1(false)` to keep hyper, also for raw hyper upgrades and `CONNECT` tunnels.
  See [#2361 Retire hyper: serve HTTP/1.1 on Corten's own connection alone, in stages](https://github.com/corten-run/corten/issues/2361).
