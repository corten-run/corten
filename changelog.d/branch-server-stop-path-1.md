- **Breaking:** a switch's or `CONNECT` tunnel's callback `Signal` now aborts with `Abort::Shutdown`
  when the server that accepted its connection stops or is dropped, not only at process shutdown.
  Before, such work ran on untold; work meant to outlive its server now takes a stop of its own:
  `tokio::spawn(work(stream, own_stop))` ([#3048 Hand off WebSockets and tunnels on a standalone Server](https://github.com/corten-run/corten/issues/3048)).
