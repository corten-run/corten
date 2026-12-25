- A `304`, a `206` or the answer to a `HEAD` without a tag of Corten's (a static file, the app's own `ETag`, an
  `unstaged` or API answer) no longer sets a cookie when a shared cache may hold it, and keeps the `Cache-Control`
  everyone's has, but for the app's own `206`, still `private`. The visitor's other answers still set the cookie. An
  app's own `304` has to repeat the `Cache-Control` of its `200`
  ([guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-pages-the-app-keeps)).
