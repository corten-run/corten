- **Breaking:** Tests that run handlers without the app's stages now get a 500 when an extractor
  needs missing request context, instead of a silent default. Use `app.test()` to run with the
  app's context. [#3047 Design a typed router that is safe to serve without App](https://github.com/corten-run/corten/issues/3047)
