- Matching static `If-Match` ranges are prepared directly when no middleware or encoding can change the file.
  With middleware, they reuse the body allocation and recognize an existing `Vary: accept-encoding` without parsing it.
  [#2754 Recover the extra instructions and allocations on a matching static If-Match range](https://github.com/corten-run/corten/issues/2754)
