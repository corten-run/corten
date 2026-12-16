- `corten build --profile-from` tries another port once if the app exits before it listens.
  Both starts show their output. The command runs at most once, and `--port` disables the retry.
  [#3373 corten build --profile-from frees the port it picked before the copy binds it, so a race fails the build (and the CLI tests)](https://github.com/corten-run/corten/issues/3373)
