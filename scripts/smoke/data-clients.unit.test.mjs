import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { dataClients } from "./data-clients.mjs";

const never = () => new Promise(() => {});

for (const stalled of ["route", "unroute", "close", "reply", "post-open", null]) test(`other-origin data client: ${stalled ?? "successful cleanup"}`, async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const logs = [];
  t.mock.method(console, "log", (line) => logs.push(line));
  t.mock.method(globalThis, "fetch", async () => ({ json: async () => ({
    title: "Stocks | Watchlist", data: { stocks: [{ id: "a" }, { id: "b" }, { id: "c" }] },
  }) }));
  const calls = [];
  const { promise: response, reject: rejectResponse } = Promise.withResolvers();
  let handle;
  const remove = () => { calls.push("unroute"); return stalled === "unroute" ? never() : Promise.resolve(); };
  if (stalled === "post-open") {
    const original = Object.getOwnPropertyDescriptor(globalThis, "WebSocket");
    Object.defineProperty(globalThis, "WebSocket", { configurable: true, value: class {
      constructor() { queueMicrotask(() => { this.onopen(); this.onerror(); }); }
      send() {}
    } });
    t.after(() => Object.defineProperty(globalThis, "WebSocket", original));
  }
  const shared = { async evaluate() { return '{"id":"ACME"}'; }, async close() { calls.push("close shared"); } };
  const elsewhere = {
    route(match, handler) { assert.equal(match, "http://other.test/"); handle = handler; calls.push("route"); return stalled === "route" ? never() : Promise.resolve(); },
    async goto() {
      calls.push("goto");
      if (stalled === "reply") void handle({
        fulfill() { calls.push("fulfill"); return response; },
        async abort() { calls.push("abort"); },
      }).catch(() => {});
    },
    async evaluate(talk, url) { return stalled === "post-open" ? talk(url) : "refused"; },
    unroute(match, handler) { assert.equal(match, "http://other.test/"); assert.equal(handler, handle); return remove(); },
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
    route: ["install route", 5000],
    unroute: ["remove route", 5000],
    close: ["close context", 30_000],
  };
  if (expected[stalled]) {
    const [step, ms] = expected[stalled];
    assert.equal(logs.some((line) => line.includes("another site's page cannot open it")), false);
    assert.equal(calls.includes("closed owned"), false);
    t.mock.timers.tick(ms);
    assert.equal(await Promise.race([result, nextTurn("still pending")]),
      `other-origin data client: ${step} timed out after ${ms} ms`);
  } else if (stalled === "reply") {
    rejectResponse(new Error("fixture delivery rejected"));
    assert.ok(!logs.some((line) => line.startsWith("ok") && line.includes("another site's page")));
    assert.equal(await Promise.race([result, nextTurn("still pending")]), "other-origin data client: deliver the page failed");
  } else {
    assert.equal(await Promise.race([result, nextTurn("still pending")]), "resolved");
  }
  assert.deepEqual(calls, [
    "route", ...(stalled === "route" ? [] : ["goto"]), ...(stalled === "reply" ? ["fulfill"] : []),
    "unroute", ...(stalled === "reply" ? ["abort"] : []), "close owned",
    ...(stalled === "close" ? [] : ["closed owned"]),
  ]);
  const crossCheck = logs.find((line) => line.includes("another site's page cannot open it"));
  if (stalled === "route") assert.equal(crossCheck, undefined);
  else assert.match(crossCheck, stalled ? /^FAIL / : /^ok /);
});
