- A list the server draws empty, for a handler that takes `Holds<Row, El>`, is told to keep its loop of `<Row .. />`, at
  its `ref={..}` or at the handler call. Before, the error covered the whole `html!`
  ([#3702 Report every wrong class in one build, and point at the ref of a list drawn empty](https://github.com/corten-run/corten/pull/3702)).
