- For an app without middleware, a matching static `If-Match` range is prepared directly when the request cannot select an encoding for the file.
  With middleware, a successful range reuses the in-memory response body instead of allocating a replacement.
  [#2754 Recover the extra instructions and allocations on a matching static If-Match range](https://github.com/corten-run/corten/issues/2754)
