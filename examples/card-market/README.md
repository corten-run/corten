# card-market

A trading card store: popular cards, categories, and an item page with listings, offers and a
price alert. It has every production piece Corten offers switched on: a security policy, versioned
assets, error pages, health checks, a PWA with push, head tags, French and English, robots and a
sitemap, compression, pages a CDN may keep, a captioned video served by byte ranges (`/grading`),
and JSON routes for partners' services and AI agents.
Read it after [watchlist](../watchlist) when you are taking an app to production.

[Live card-market](https://card-market.corten.run/)

The live demo's writes are public and its in-memory state resets every night at 04:00 UTC.

## Run it

From this directory:

```sh
corten dev     # http://localhost:3000, the demo catalog built in
```

`corten` is the framework's command (`cargo install corten-cli`).

Or in Docker, from the repository root:

```sh
docker build -f examples/card-market/Dockerfile -t corten-card-market .
docker run --rm -p 3000:8080 -e API_KEYS=dev=dev-key -e AGENT_TOKENS=dev-token corten-card-market
```

| Variable | What it does | Without it |
|---|---|---|
| `API_BASE` | the item API the pages read; a pooled connection to it idle for 4 s is not reused (`UPSTREAM_IDLE` in [`src/source.rs`](src/source.rs)), chosen for the benchmark's item API, which closes one idle for 5 s: for another API, set it under the idle time that API keeps a connection open | the demo catalog built in (`fixtures/demo.json`) |
| `ITEM_SOURCE=fixture`, `FIXTURE_PATH` | items from a JSON file of API responses, loaded at startup (benchmarks): mount one, such as `fixtures/smoke.json` (`-e ITEM_SOURCE=fixture -e FIXTURE_PATH=/fixtures/smoke.json -v "$PWD/examples/card-market/fixtures:/fixtures:ro"`) | `fixtures/items.json` in the working directory |
| `API_KEYS` | partners that may set alerts through `/api/alerts`, sending the key as a bearer token (`Authorization: Bearer <key>`): `name=key,name=key` | no partner may |
| `AGENT_TOKENS` | tokens for the MCP endpoint `/mcp`, sent as `Authorization: Bearer <token>`, comma separated | no agent may |
| `AGENT_ORIGINS` | origins whose pages may call `/mcp` from the browser (CORS), comma separated | none |
| `EMBED_ORIGINS` | origins whose pages may frame an item's card (`/embed/items/{id}`), comma separated; no other page may be framed | none |
| `PUBLIC_ORIGIN` | the origin visitors reach the app at: a link in the item view an agent's host shows (`items.get`'s MCP App) opens there | `http://localhost:8080` |
| `WRITES_PER_MINUTE` | writes one client address may make a minute | 20 |
| `MAX_CONNECTIONS` | the most connections held open at once; past it, new ones wait until one closes | no limit |
| `PROXIES` | the load balancers whose `X-Forwarded-For` is trusted: addresses or CIDRs, comma separated | the connection's address |
| `HTTPS` | present (any value) when served over HTTPS: browsers are told to keep using it (HSTS) | not sent |
| `HOSTS` | the host names the app answers, comma separated (`*` for any); a request for any other gets a 421 | `localhost` and names under it, IP addresses, and HTTP/1.0 requests with no `Host` |
| `HOST`, `PORT` | the address it listens on | both loopback addresses, port 3000 (the image sets `0.0.0.0:8080`) |

## Where things are

| Piece | File |
|---|---|
| Every URL and which handler serves it (pages, the JSON API, the MCP endpoint) | [`src/main.rs`](src/main.rs) |
| The handlers, and the app: policy, PWA, deadline, readiness, error page, the write limit, the partner key, the MCP tools, robots and sitemap | [`src/app.rs`](src/app.rs) |
| Where items come from (an API, a fixture, the demo catalog) | [`src/source.rs`](src/source.rs) |
| The item and the alert's rules | [`src/model.rs`](src/model.rs) |
| Views, each with its stylesheet and script beside it | [`src/views/`](src/views) |
| Text in English and French | [`locales/`](locales), [`src/text.rs`](src/text.rs) |
| Design tokens (W3C format, dark and compact themes) | [`tokens/`](tokens/tokens.resolver.json), [`src/theme.rs`](src/theme.rs) |
| The stylesheet, the demo cards' art, icons, the push handler, the grading clip and its captions | [`static/`](static) |

The browser test of the production pieces: [`smoke.mjs`](smoke.mjs), against an image built with
`--build-arg CARD_MARKET_SMOKE=1`, which builds in the test's own routes under `/smoke` and its
count of the requests that reach the server there and at `/mcp` ([`src/smoke.rs`](src/smoke.rs));
a deploy's image is built without it and cannot serve them. The item page is the one the
[full-stack benchmark](../../bench/fullstack) measures.

The `items.get` MCP tool is derived from the same `GET /api/items/{id}` route that serves other
JSON clients. `alerts.create` is likewise derived from the item-page alert route, so the MCP app
and browser form use the same handler and validation.

For `items.get`, the route's `Json<T>` response carries Corten's internal well-formed-body mark,
so a release tool call does not parse the same JSON a second time; middleware that replaces or
wraps the body loses the mark and is still validated, and debug builds validate every output.
