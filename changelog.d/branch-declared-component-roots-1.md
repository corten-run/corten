- **Breaking:** Handlers no longer add a component root. Add `root` to `#[component(...)]` on the script owner, or on the caller for shared scripts, and return one root element.
  Top-level `refs()` or an import of `keep` still suffices.
  [#3225 The on: root classifier attributes nested components and wrapped owner calls by token shape](https://github.com/corten-run/corten/issues/3225).
