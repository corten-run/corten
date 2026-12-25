- A `Public` page's `ETag` now differs from the one it has as a signed-in visitor's answer, or as one that
  sets a cookie ([guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#the-pages-the-app-keeps)).
  A visitor's browser still gets a `304` for its own copy; the first `Public` page after signing in or out is
  sent whole. Tags change once with the release, which costs each browser one full answer.
