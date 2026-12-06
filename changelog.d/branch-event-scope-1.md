- Document, Corten, and dashed event handlers that take `scope` now receive the component's own root, even when no ref or kept state would otherwise mark it.
  [#2826 A component whose only scope handler is on:document:, on:corten: or a dashed event gets no root, so scope resolves to another component's root or throws](https://github.com/corten-run/corten/issues/2826)
