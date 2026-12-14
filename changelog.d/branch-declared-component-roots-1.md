- **Breaking:** Handlers no longer add roots. Use `#[component(root)]` on the script owner (caller for shared scripts) with one root element. Detached refs name their owner.
  Top-level `refs()` or `keep` still suffices. Mark custom root-free element or `unknown` arguments with `script::NonScope`.
  [#3225 The on: root classifier attributes nested components and wrapped owner calls by token shape](https://github.com/corten-run/corten/issues/3225).
