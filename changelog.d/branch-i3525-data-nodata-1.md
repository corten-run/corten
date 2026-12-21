- **Breaking:** A `GET` or `HEAD` that asks for `application/json` from a page without data now gets
  `406 Not Acceptable` as Problem Details instead of the HTML document, unless its `Accept` admits
  `text/html` too; use `req.screen` to give such clients data.
  [#3525 A data client on a route without data gets its success as HTML and every failure as JSON](https://github.com/corten-run/corten/issues/3525)
