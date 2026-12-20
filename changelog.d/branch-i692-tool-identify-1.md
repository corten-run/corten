- **Breaking:** An MCP tool takes `Caller<T>`, not `Tools::auth`
  ([App guide](https://github.com/corten-run/corten/blob/main/docs/guide/app.md#json-only-routes)):
  `initialize`, `tools/list` and `ping` need credentials, a refusal's `id` is `null`, a failed
  lookup is a 503 (was 500), no 400 is sent, and a toolless endpoint is `Tools::<()>::new`.
  [#692 An MCP tool is a second handler next to its route, with its own auth closure instead of Identify, so each action is written once per surface and drifts](https://github.com/corten-run/corten/issues/692)