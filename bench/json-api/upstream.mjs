// Use Catalog's fixed pair, frozen snapshots and per-process CPU recorder for both payloads.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { startWorkers } from "../catalog/upstream-workers.mjs";
import { validateCatalog } from "../catalog/contract.mjs";
import { validateMarketplace } from "../marketplace/records.mjs";

const payload = process.argv[2];
assert.ok(payload === "catalog" || payload === "marketplace");
process.env.CATALOG_FIXTURE_PATH ??= `/fixtures/${payload}.json`;
const marketplace = payload === "marketplace";
const route = marketplace ? /^\/marketplace\/records\/(item_[1-9]\d*)$/ : /^\/catalog\/records\/(record_[1-9]\d*)$/;

await startWorkers((records, admin) => {
  (marketplace ? validateMarketplace : validateCatalog)(records);
  const bodies = new Map(Object.entries(records).map(([id, value]) => [id, Buffer.from(JSON.stringify(value))]));
  let state, override;
  function apply({ record, pretty, status = 200 }) {
    override = record ? { id: record.id, body: JSON.stringify(record, null, pretty ? 2 : undefined) } : null;
    state = { requests: {}, completed: {}, aborted: 0, status,
      configuration: createHash("sha256").update(JSON.stringify({ status, override })).digest("hex") };
  }
  apply({});
  const handle = (req, res) => {
    const send = (code, body) => {
      res.writeHead(code, { "Content-Type": "application/json", "Cache-Control": "no-store" }); res.end(body);
    };
    if (!admin.ready()) return send(503, "{}");
    if (req.url === `/__${payload}/observe`) return void admin.control(req, send, true);
    if (req.url === `/__${payload}/control`) {
      // Catalog's own status field excludes redirects. Carry the JSON control as a
      // nested value so the same barrier can also install Marketplace's 302.
      if (req.method !== "POST") return void admin.control(req, send);
      return void admin.control({ method: "POST", async *[Symbol.asyncIterator]() {
        let body = "";
        for await (const part of req) { body += part; if (body.length > 1024 * 1024) throw new Error("control too large"); }
        const json = JSON.parse(body);
        if (![200, 503].includes(json.status ?? 200) && !(marketplace && json.status === 302)) throw new Error("invalid status");
        yield JSON.stringify({ json });
      } }, send);
    }
    if (req.method === "GET" && req.url === "/health") return send(200, "{}");
    const id = req.method === "GET" && route.exec(req.url.split("?", 1)[0])?.[1];
    if (!id) return send(404, "{}");
    const epoch = state;
    epoch.requests[id] = (epoch.requests[id] ?? 0) + 1;
    res.once("finish", () => { const code = res.statusCode; epoch.completed[code] = (epoch.completed[code] ?? 0) + 1; });
    res.once("close", () => { if (!res.writableFinished) epoch.aborted++; });
    if (epoch.status === 302) {
      res.writeHead(302, { Location: "/marketplace/records/item_2", "Cache-Control": "no-store" }); return res.end();
    }
    if (epoch.status !== 200) return send(epoch.status, '{"error":"upstream unavailable"}');
    const body = override?.id === id ? override.body : bodies.get(id);
    send(body ? 200 : 404, body ?? '{"error":"not found"}');
  };
  const server = createServer((req, res) => admin.dispatch(req, res, handle));
  server.catalogState = () => state;
  server.catalogApply = ({ json }) => apply(json);
  server.requestTimeout = server.headersTimeout = server.timeout = 5000;
  return server;
});
