- **Breaking:** Script Corten does not serve (inline, or a handler's answer) imports the runtime
  by `corten::runtime_path()`, and `corten/keys` or `corten/read`, which have no public URL,
  through a served script. An app building its own files links them with `corten::script::link`
  and the now public `corten::script::served`.
  ([#3364 Serve scripts linked to Corten's modules by URL, with no import map](https://github.com/corten-run/corten/pull/3364))
