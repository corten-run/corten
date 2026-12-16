- A deploy that changes the runtime changes its URL, so a page left open that imports a script late
  loads the new runtime beside its own. That one adds no listener and hands its calls to the page's
  runtime; beside one from before this release, a call asks for a reload. A navigation loads the
  page whole ([App](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#static-files)).
  ([#3364 Serve scripts linked to Corten's modules by URL, with no import map](https://github.com/corten-run/corten/pull/3364))
