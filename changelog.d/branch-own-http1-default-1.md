- **Breaking:** Apps that never set `App::own_http1` now use Corten's own connection instead of hyper.
  Set `App::own_http1(false)` to keep hyper, including for raw hyper upgrades and `CONNECT` tunnels.
  See [#2361 Retire hyper: serve HTTP/1.1 on Corten's own connection alone, in stages](https://github.com/corten-run/corten/issues/2361).
