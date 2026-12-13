- **Breaking:** A component gets its root from the handlers its markup can render, not quoted tokens or nested definitions.
  Give a separately rendered part's script owner a ref if it has no `keep` root.
  [#3225 The on: root classifier attributes nested components and wrapped owner calls by token shape](https://github.com/corten-run/corten/issues/3225)
