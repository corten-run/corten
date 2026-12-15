- **Breaking:** Pages have no import map: Corten serves each script with `corten` and its modules
  named by URL (`corten::script::link` for files an app builds). Script Corten does not serve (an
  inline one under a nonce, one a handler answers) imports the runtime by
  `corten::runtime_path()`, and not `corten/keys` or `corten/read`.
  ([#3364 Serve scripts linked to Corten's modules by URL, with no import map](https://github.com/corten-run/corten/pull/3364))
