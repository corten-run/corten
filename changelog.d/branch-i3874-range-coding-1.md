- A streamed answer with a `Content-Range`, such as an app's own `206` from `Media::stream`, is sent
  uncompressed, as one from held bytes is. It was compressed and kept its range, so a client that
  resumed a download could join a corrupt file
  ([#3874 A streamed Media answer that carries Content-Range is gzip- or zstd-coded and keeps its range, so a resumed download gets compressed bytes labelled as a slice of the file](https://github.com/corten-run/corten/issues/3874)).
