- A deploy that changes the runtime changes its URL: a page left open that imports a script late
  loads the new runtime beside its own, which does nothing, or gets a `404` for it, until its next
  navigation loads the page whole ([App](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#static-files)).
  ([#3364 Serve scripts linked to Corten's modules by URL, with no import map](https://github.com/corten-run/corten/pull/3364))
