- Aborting a feed in its `"syncing"` status callback now stops `subscribe()` before it requests or delivers the snapshot.
  [#3248 A feed aborted from its syncing status callback still requests and delivers its snapshot](https://github.com/corten-run/corten/issues/3248)
