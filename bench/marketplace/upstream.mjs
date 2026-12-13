// Only this upstream pre-serializes. The measured apps must serialize each JSON request.
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { pathToFileURL } from "node:url";
import { validateMarketplace } from "./records.mjs";

export const validMarketplaceControl = (control) => [200, 302, 503].includes(control.status ?? 200)
  && (control.hang === undefined || typeof control.hang === "boolean");

// `admin` is the fixed worker pool's hook (bench/catalog/upstream-workers.mjs); without it
// this is the single-process upstream.
export function marketplaceServer(marketplace, admin = null) {
  validateMarketplace(marketplace);
  const bodies = new Map(Object.entries(marketplace).map(([id, record]) => [id, JSON.stringify(record)]));
  let requests = {};
  // Answers to record reads by status: a run reads them around each phase, and any but a 200
  // fails it (run-contract.mjs, upstreamErrors).
  let answers = {};
  let override = null;
  let status = 200;
  let hang = false;
  const held = new Set();
  const handle = async (req, res) => {
    const path = new URL(req.url, "http://marketplace").pathname;
    const send = (code, value) => { res.writeHead(code, { "Content-Type": "application/json", "Cache-Control": "no-store" }); res.end(value); };
    if (admin && !admin.ready()) return send(503, '{}');
    if (path === "/__marketplace/control") {
      if (admin) return void admin.control(req, send);
      if (req.method === "GET") return send(200, JSON.stringify({ requests, status, answers }));
      if (req.method !== "POST") return send(405, '{}');
      try {
        let body = "";
        for await (const part of req) {
          body += part;
          if (body.length > 1024 * 1024) throw new Error("control body too large");
        }
        const control = JSON.parse(body);
        if (!validMarketplaceControl(control)) throw new Error("invalid control");
        server.marketplaceApply(control);
        return send(200, '{}');
      } catch { return send(400, '{}'); }
    }
    if (admin && path === "/__marketplace/observe") return void admin.control(req, send, true);
    if (path === "/health" && req.method === "GET") return send(200, '{}');
    const match = /^\/marketplace\/records\/(item_[1-9]\d*)$/.exec(path);
    if (!match || req.method !== "GET") return send(404, '{}');
    const id = match[1];
    requests[id] = (requests[id] ?? 0) + 1;
    if (hang) {
      req.socket.setTimeout(0);
      held.add(res); res.on("close", () => held.delete(res));
      return;
    }
    const code = status === 200 ? (override?.id === id || bodies.has(id) ? 200 : 404) : status;
    answers[code] = (answers[code] ?? 0) + 1;
    if (status === 302) {
      res.writeHead(302, { Location: "/marketplace/records/item_2", "Cache-Control": "no-store" });
      return res.end();
    }
    if (status !== 200) return send(status, '{"error":"upstream unavailable"}');
    const body = override?.id === id ? override.body : bodies.get(id);
    return send(body ? 200 : 404, body ?? '{"error":"not found"}');
  };
  const server = createServer((req, res) => admin ? admin.dispatch(req, res, handle) : handle(req, res));
  server.marketplaceState = () => ({ requests: { ...requests }, answers: { ...answers }, status,
    configuration: createHash("sha256").update(JSON.stringify({ status, hang, override })).digest("hex") });
  server.marketplaceApply = (control) => {
    hang = control.hang ?? false;
    if (!hang) { for (const response of held) response.destroy(); held.clear(); }
    override = control.record ? { id: control.record.id, body: JSON.stringify(control.record, null, control.pretty ? 2 : undefined) } : null;
    status = control.status ?? 200;
    requests = {};
    answers = {};
  };
  server.requestTimeout = 5000;
  server.headersTimeout = 5000;
  server.timeout = 5000;
  return server;
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const server = marketplaceServer(JSON.parse(readFileSync(process.env.MARKETPLACE_FIXTURE_PATH ?? "/fixtures/marketplace.json", "utf8")));
  server.listen(Number(process.env.PORT ?? 8080), "0.0.0.0");
  const stop = () => { server.close(); server.closeAllConnections(); };
  process.on("SIGINT", stop);
  process.on("SIGTERM", stop);
}
