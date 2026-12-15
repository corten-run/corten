- **Breaking:** Pages have no import map, so a strict `script-src 'self'` passes: Corten serves
  each script with `corten` and its other modules named by URL. Code Corten does not serve, such
  as an inline script under a nonce or a console, imports the runtime by `corten::runtime_path()`,
  not by name. `corten::script::link` names them for files an app builds itself.
  ([#PR_A_NUMBER PR_A_TITLE](https://github.com/corten-run/corten/pull/PR_A_NUMBER))
