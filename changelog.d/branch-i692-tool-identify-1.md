- **Breaking:** An MCP tool takes `Caller<T>`, not `Tools::auth`
  ([App guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#json-only-routes)):
  a caller endpoint checks every message first; `ToolError::Invalid` (400) is a 401;
  without `Tools::authorization` a 403, 429 or 503 is that status, not `isError`
  ([Choice 93](https://github.com/corten-run/corten/blob/main/docs/design.md#choice-tool-caller)).
  [#692 An MCP tool is a second handler next to its route, with its own auth closure instead of Identify, so each action is written once per surface and drifts](https://github.com/corten-run/corten/issues/692)
