- **Breaking:** Handlers no longer add roots. Detached refs now name their owner. Add `root` to `#[component(...)]` on the script owner, or on the caller for shared scripts, and return one root element.
  Top-level `refs()` or importing `keep` still suffices. Mark custom root-free element or `unknown` arguments with `script::NonScope`.
  [#3225 The on: root classifier attributes nested components and wrapped owner calls by token shape](https://github.com/corten-run/corten/issues/3225).
