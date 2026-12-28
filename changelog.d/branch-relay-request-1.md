- `RelayRequest` is the request a relay passes on: headers without the connection's own and the
  `X-Forwarded-*` lines a visitor can write, the host, the visitor's address (the answer is not made
  private) and the body, held to the route's limit ([Relays](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#relays)).
