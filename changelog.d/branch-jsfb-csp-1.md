- **Breaking:** Pages have no import map, and the CSP's `script-src` loses its hash: each script
  Corten serves names `corten` and its modules by URL. A test or console probe that runs code in
  the page imports the runtime by its URL, the `src` of the page's `corten.js` module script
  ([Scripts](https://github.com/corten-run/corten/blob/main/docs/guide/scripts.md#testing-scripts)).
  ([#3364 Serve scripts linked to Corten's modules by URL, with no import map](https://github.com/corten-run/corten/pull/3364))
