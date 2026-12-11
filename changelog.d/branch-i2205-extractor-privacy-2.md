- A `Public` page whose `State<T>` an extractor of the app's own fills, rather than Corten's
  through `FromRef`, is no longer kept by the app.
  [#2031](https://github.com/corten-run/corten/issues/2031): An app can fill `State<T>` with an extractor of its own and read a header under a kept page.