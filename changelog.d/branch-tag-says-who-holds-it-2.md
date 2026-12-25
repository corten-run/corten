- A `304`, a `206` or the answer to a `HEAD` without a tag of Corten's (a static file, the app's own `ETag`, an
  `unstaged` or API answer) no longer sets a cookie when a shared cache may hold it
  ([guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-pages-the-app-keeps)). The visitor's
  other answers still set it.
