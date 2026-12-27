- Every handler that takes `RelayRequest` now gets `Origin` and the `Sec-Fetch-*` headers also where
  the request's `Connection` names them, so the server behind a relay can always tell where a write
  came from ([the guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#relays)).
