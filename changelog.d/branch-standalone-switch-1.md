- A WebSocket needs no `App`: a handler of an API's module that says `standalone` may take `Upgrade` and
  answer a `Switch` or a `SwitchOr`, served by `Router::of(policy)` as in an app
  ([#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
