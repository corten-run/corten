- An API served with no `App` (`Router::of(policy)`) takes an MCP endpoint with `Api::tools`:
  `mcp::api(api).tools::<mcp::Mcp, _>(tools, state)`
  ([#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)).
