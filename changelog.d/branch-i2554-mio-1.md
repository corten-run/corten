- The workspace and TCP_NODELAY benchmark now lock Mio 1.2.6, which bounds the peer address length
  when accepting a Unix socket connection. Apps keep their own lockfiles.
  [#2554 Cargo.lock and ten benchmark locks still build hyper 1.12.0, zstd 1.5.7 and 13 other crates past the 3-day publish age: #2017 closed with only the pin-project refresh](https://github.com/corten-run/corten/issues/2554)
