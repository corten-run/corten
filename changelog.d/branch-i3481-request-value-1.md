- A middleware gives the request a typed value with `signal.provide(value)`, and any `Req` for it,
  the error page's too, reads it with `req.provided::<T>()` (a color mode for `<html data-theme>`).
  Reading it makes the answer private, a `Public` one too.
  [#3481 A document component cannot draw the html element from a value read for the request (a color-mode cookie), so apps scope it through a tokio task-local](https://github.com/corten-run/corten/issues/3481)
