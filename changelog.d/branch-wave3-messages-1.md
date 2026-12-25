- A component's build reports every class that is not in its stylesheet, each at its own place, and checks the rest of its
  `html!` in the same build. Before, it stopped at the first one
  ([#3702 Report every wrong class in one build, and point at the ref of a list drawn empty](https://github.com/corten-run/corten/pull/3702)).
