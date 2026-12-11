- Static-file and favicon requests now honor `If-Match`. A stale tag gets `412 Precondition Failed` instead of bytes of a different version.
  [#2748 A static file ignores If-Match, so a range request whose If-Match names an old tag gets 206 bytes of the new file instead of 412](https://github.com/corten-run/corten/issues/2748)
