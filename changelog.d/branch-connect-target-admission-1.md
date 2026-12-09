- HTTP/1.1 `CONNECT` accepts only a host and port as its target. A path or absolute URL
  gets `400 Bad Request` before a route handler runs. Use [`App::connect`](../docs/guide/app.md#connect-tunnels)
  for tunnels. [#2637 Decide whether a CONNECT with a path target is refused before routing on hyper's connection](https://github.com/corten-run/corten/issues/2637)
