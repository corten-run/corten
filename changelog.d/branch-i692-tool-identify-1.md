- **Breaking:** An MCP tool takes `Caller<T>`, found by the route's `Identify`, in place of
  `Tools::auth` and `ToolError::Unauthorized`
  ([App guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#json-only-routes)).
  [#692 An MCP tool is a second handler next to its route, with its own auth closure instead of Identify, so each action is written once per surface and drifts](https://github.com/corten-run/corten/issues/692)
