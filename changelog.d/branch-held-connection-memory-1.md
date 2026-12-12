- A connection served through `serve_wrapped` or `serve_wrapped_with` holds less memory while it waits: its task keeps room for the wrapping step (a TLS handshake) or for the connection served after it, not both. A TLS 1.3 connection over tokio-rustls holds about 5 KiB less.
  ([#3223 Hold less memory for each idle connection](https://github.com/corten-run/corten/pull/3223))
