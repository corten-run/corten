- Document, Corten, and dashed handlers that take `scope` get the component's root. The check respects conditional match arms and checks the owner of glob-imported handlers.
  [#2826 A component whose only scope handler is on:document:, on:corten: or a dashed event gets no root, so scope resolves to another component's root or throws](https://github.com/corten-run/corten/issues/2826)
