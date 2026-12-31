- An API served with no `App` (`Router::of(policy)`) takes an MCP endpoint as an app's API does:
  `mcp::api(api).route::<mcp::Mcp>(tools.route())`. `Tools::route` now gives a
  `Methods<S, agent::Endpoint>`, for a program that names the type
  ([#3030 Corten's defaults are not built from public primitives: no HTTP server without an App, stages all or nothing per route, fixed policy worked out per request](https://github.com/corten-run/corten/issues/3030)).
