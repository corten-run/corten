- Where the layout has a `<corten-live>`, or any `on:connect` of the app's own, stream or not, the
  page after a form that changed a cookie (a sign-out, a theme) loads in full, for a new stream. So
  does one after a write whose layout reads find someone else. Answer a sign-out with `req.redirect`.
  A new session value on each write always pays. Only corten-ui may prefix its scripts `ui`
  ([Views: The document](https://github.com/corten-run/corten/blob/main/docs/guide/views.md#the-document)).
