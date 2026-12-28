- **Breaking:** a switch's or `CONNECT` tunnel's callback `Signal` now aborts (`Abort::Shutdown`)
  when the serving future that accepted its connection is dropped while the process goes on,
  not only at process shutdown. Work meant to go on waits on a stop of the app's own, such as
  a `watch` set after `corten::shutdown_signal()` ([#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
