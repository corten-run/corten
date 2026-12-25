- On the PWA's offline page (`Failure::Offline`) a `Caller` lookup finds no one, whoever a middleware found:
  `Identify::identify` gets a request without headers or extensions, the page's request has no `Cookie` or
  `Authorization`, and no layout read is drawn. A page that cannot be drawn there is no longer sent as a 200.
  What a middleware provides is drawn, so provide no visitor's name there.
