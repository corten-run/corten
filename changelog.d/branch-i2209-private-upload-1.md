- Concurrent standalone benchmark launches from the same checkout now validate and send separate source archives.
  [#2209 droplet.mjs checks and sends one shared .upload.tgz per worktree, so another launch can replace the archive between its check and its upload](https://github.com/corten-run/corten/issues/2209).
