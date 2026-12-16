- Linux apps start faster: Corten keys the retained layout on the executable's GNU build ID
  instead of reading the whole file. An app that fixes the ID (`--build-id=0x...`) or edits
  the binary after linking no longer reloads open pages on a Rust-only release.
  [#3370 Hashing the executable for the retained-layout key adds 1.2 ms to every process start (+13.7% on Marketplace's cold start)](https://github.com/corten-run/corten/issues/3370)
