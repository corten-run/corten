- Back and forward now return keyboard focus to the link you followed in `<main>`, once,
  without moving the restored scroll position. If the link there leads elsewhere, or focus
  moved meanwhile, the runtime leaves focus alone.
  [#3408 Back restores scroll but loses keyboard focus on the link that opened an item](https://github.com/corten-run/corten/issues/3408)
