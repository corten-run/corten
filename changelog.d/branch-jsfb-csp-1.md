- **Breaking:** Pages have no import map, so a strict `script-src 'self'` passes: Corten serves
  each script with `corten` and its modules named by URL (`corten::script::link` for files an app
  builds). An inline script under a nonce imports the runtime by `corten::runtime_path()`.
  ([#3364 Serve scripts linked to Corten's modules by URL, with no import map](https://github.com/corten-run/corten/pull/3364))
