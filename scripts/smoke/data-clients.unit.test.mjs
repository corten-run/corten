import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { dataClients } from "./data-clients.mjs";

const never = () => new Promise(() => {});

for (const stalled of ["route", "unrouteAll", "close", null]) test(`other-origin data client: ${stalled ?? "successful cleanup"}`, async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const logs = [];
  t.mock.method(console, "log", (line) => logs.push(line));
  t.mock.method(globalThis, "fetch", async () => ({ json: async () => ({
    title: "Stocks | Watchlist", data: { stocks: [{ id: "a" }, { id: "b" }, { id: "c" }] },
  }) }));
  const calls = [];
  const shared = { async evaluate() { return '{"id":"ACME"}'; }, async close() { calls.push("close shared"); } };
  const elsewhere = {
    route() { calls.push("route"); return stalled === "route" ? never() : Promise.resolve(); },
    async goto() { calls.push("goto"); },
    async evaluate() { return "refused"; },
    unrouteAll() { calls.push("unrouteAll"); return stalled === "unrouteAll" ? never() : Promise.resolve(); },
    context() { return context; },
  };
  const context = {
    async newPage() { return elsewhere; },
    async close() {
      calls.push("close owned");
      if (stalled === "close") await never();
      calls.push("closed owned");
    },
  };
  const browser = { async newPage() { return elsewhere; }, async newContext() { return context; } };
  const result = dataClients(shared, browser).then(() => "resolved", (error) => error.message);
  await nextTurn();
  const expected = {
    route: ["install its route", 5000],
    unrouteAll: ["remove its routes", 5000],
    close: ["close context", 30_000],
  };
  if (stalled) {
    const [step, ms] = expected[stalled];
    assert.equal(logs.some((line) => line.includes("another site's page cannot open it")), false);
    assert.equal(calls.includes("closed owned"), false);
    t.mock.timers.tick(ms);
    assert.equal(await Promise.race([result, nextTurn("still pending")]),
      `other-origin data client: ${step} timed out after ${ms} ms`);
  } else {
    assert.equal(await Promise.race([result, nextTurn("still pending")]), "resolved");
  }
  assert.deepEqual(calls, [
    "route", ...(stalled === "route" ? [] : ["goto"]), "unrouteAll", "close owned",
    ...(stalled === "close" ? [] : ["closed owned"]),
  ]);
  const crossCheck = logs.find((line) => line.includes("another site's page cannot open it"));
  if (stalled === "route") assert.equal(crossCheck, undefined);
  else assert.match(crossCheck, stalled ? /^FAIL / : /^ok /);
});
