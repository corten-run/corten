- On the PWA's offline page (`Failure::Offline`) a `Caller` lookup finds no one, whoever a middleware found
  before: `Identify::identify` gets a request without headers or extensions there, and the error page's own
  request has no `Cookie` or `Authorization`. What a middleware provides with `Signal::provide` is still
  drawn, so do not draw a visitor's name or address from it there.
