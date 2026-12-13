// The JSON runner's payload upstream on fixed request workers (json-api-producer/v4).
// Each worker serves record reads with its own counters and response observer; only
// administration crosses IPC. A control GET freezes every worker, sums their reads and
// finished responses and returns each worker's receipt; a control POST applies one
// epoch to every worker, resetting both. There is no respawn: a lost worker stops the
// container. Usage: node upstream-workers.mjs catalog|marketplace WORKERS
import assert from "node:assert/strict";
import { pathToFileURL } from "node:url";
import { startWorkers } from "../catalog/upstream-workers.mjs";
import { catalogServer } from "../catalog/upstream.mjs";
import { marketplaceServer, validMarketplaceControl } from "../marketplace/upstream.mjs";
import { observedResponses, resetObservedResponses } from "./upstream-observer.mjs";

// Summed exactly: a count above Number.MAX_SAFE_INTEGER fails rather than rounds.
export function sumCounts(maps) {
  const total = {};
  for (const map of maps) for (const [key, value] of Object.entries(map)) {
    assert.ok(Number.isSafeInteger(value) && value >= 0, "invalid worker count");
    total[key] = (total[key] ?? 0) + value;
    assert.ok(Number.isSafeInteger(total[key]), "worker count overflow");
  }
  return total;
}
export function sumResponses(snapshots) {
  return { completed: sumCounts(snapshots.map((s) => s.responses.completed)),
    aborted: sumCounts(snapshots.map((s) => ({ aborted: s.responses.aborted }))).aborted ?? 0 };
}

const payloadPools = {
  catalog: { factory: catalogServer, fixtureEnv: "CATALOG_FIXTURE_PATH", valid: (c) => [200, 503].includes(c.status ?? 200),
    state: (server) => server.catalogState(), apply: (server, control) => server.catalogApply(control) },
  marketplace: { factory: marketplaceServer, fixtureEnv: "MARKETPLACE_FIXTURE_PATH", valid: validMarketplaceControl,
    state: (server) => server.marketplaceState(), apply: (server, control) => server.marketplaceApply(control) },
};

export function poolOptions(path, workers) {
  const pool = payloadPools[path];
  assert.ok(pool, "unknown JSON upstream payload");
  return { name: path, workers, fixtureEnv: pool.fixtureEnv, fixture: `/fixtures/${path}.json`, valid: pool.valid,
    state: (server) => ({ ...pool.state(server), responses: observedResponses() }),
    apply: (server, control) => { pool.apply(server, control); resetObservedResponses(); },
    combine: (snapshots) => ({ responses: sumResponses(snapshots),
      ...(path === "marketplace" ? { answers: sumCounts(snapshots.map((s) => s.answers)) } : {}) }) };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const path = process.argv[2], workers = /^[1-9]\d?$/.test(process.argv[3] ?? "") ? Number(process.argv[3]) : NaN;
  await startWorkers(payloadPools[path]?.factory, poolOptions(path, workers));
}
