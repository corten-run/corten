- A streamed answer with a `Content-Range`, such as an app's own `206` from `Media::stream`, is no
  longer compressed. Compressing it could corrupt a resumed download. An app's own range of a type
  Corten compresses now sends `Vary: accept-encoding`
  ([#3874 A streamed Media answer that carries Content-Range is gzip- or zstd-coded and keeps its range, so a resumed download gets compressed bytes labelled as a slice of the file](https://github.com/corten-run/corten/issues/3874)).
