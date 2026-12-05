- **Breaking:** [#2636 Use Corten's own HTTP/1.1 connection by default](https://github.com/corten-run/corten/pull/2636). Compared with hyper, the measured `get` used fewer instructions and allocations, and idle connections held less memory.
  It drops response trailers, and pipelined handlers can run before earlier answers flush ([what differs](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#cortens-own-connection)).
  Set `App::own_http1(false)` to keep hyper, also for raw hyper upgrades and `CONNECT` tunnels.
