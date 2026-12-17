- A body gzipped per request is smaller (3 to 7% on JSON) and takes fewer instructions to write: Corten's own gzip coder no longer writes libdeflate's exact bytes. Every answer is still valid gzip, and the same body still gives the same bytes.
  [#3427 Write the gzip coder's own bytes: a table sized to the body, one lazy step, fewer inserts](https://github.com/corten-run/corten/pull/3427)
