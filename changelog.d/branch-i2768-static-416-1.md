- An unsatisfiable static range needs less work to write its `Content-Range` header. An empty
  `416` still names the unencoded body's length.
  [#2768 Recover the extra instructions on a static 416 with a matching If-Match](https://github.com/corten-run/corten/issues/2768)
