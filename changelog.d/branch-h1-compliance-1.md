- The host check answers `400` to a byte outside ASCII in a target's path or query and to `*`
  with a method other than `OPTIONS`, `204` with the app's methods to `OPTIONS *`, and `501` to a
  `CONNECT` to a host and port (`400` without a valid port), on both connections.
  See [#2635 Refuse what HTTP/1.1 forbids in targets, CONNECT, chunk lines and empty lines](https://github.com/corten-run/corten/pull/2635).
