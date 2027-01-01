- A streamed answer with a `Content-Range` (an app's own `206` for `Media::stream` or
  `Media::stream_sized`, or an event stream's) is sent uncompressed, as one from held bytes already
  was. Before, its bytes were compressed and the header still gave their uncompressed positions, so
  a client that resumed a download could join a corrupt file
  ([#3874 A streamed Media answer that carries Content-Range is gzip- or zstd-coded and keeps its range, so a resumed download gets compressed bytes labelled as a slice of the file](https://github.com/corten-run/corten/issues/3874)).
