- A `304`, a `206` or the answer to a `HEAD` without a tag of Corten's (a static file, the app's own `ETag`, an
  `unstaged` or API answer) no longer sets a cookie when a shared cache may hold it. A `304` or a `200` then keeps
  everyone's `Cache-Control`, unless Corten keeps it private for another reason. An app's own `304` has to repeat the
  `Cache-Control` of its `200`
  ([guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-pages-the-app-keeps)).
