import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { busyEnded, watchBusy, withPage } from "./helpers.mjs";
import { handlerEncoding } from "./handler-arguments.mjs";
import { liveRegion } from "./live-region.mjs";
import { partReads } from "./parts.mjs";
import { pageWrites } from "./page-writes.mjs";

const stuck = () => new Promise(() => {});

for (const [label, run, operation] of [
  ["handlerEncoding", () => handlerEncoding({ request: { get: async () => ({ text: stuck }) } })],
  ["liveRegion", () => liveRegion({ evaluateHandle: stuck }, "message")],
  ["liveRegion", () => liveRegion({ evaluateHandle: async () => ({ evaluate: stuck }) }, "message"), "handle evaluation"],
  ["watchBusy", () => watchBusy({ evaluate: stuck }, "form")],
  ["busyEnded", () => busyEnded({ waitForFunction: async () => ({ jsonValue: stuck }) })],
  ["busyEnded", () => busyEnded({ waitForFunction: async () => { throw Error(); }, evaluate: stuck }), "fallback read"],
  ["partReads", () => partReads({ async waitForSelector() {}, $$: stuck })],
  ["pageWrites", () => pageWrites({ evaluate: stuck })],
]) {
  test(label + ": a stalled " + (operation ?? "driver read") + " fails by name", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const result = run().catch((e) => e);
    await nextTurn();
    t.mock.timers.tick(30_000);
    assert.match(String(await Promise.race([result, nextTurn("pending")])), new RegExp(label + ".*timed out"));
  });
}

test("a stuck busy wait cannot pass by reading a later snapshot", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let reads = 0;
  const result = busyEnded({
    waitForFunction: stuck,
    async evaluate() { reads++; return { with: true, then: {} }; },
  }).catch((e) => e);
  t.mock.timers.tick(6000);
  assert.match(String(await Promise.race([result, nextTurn("pending")])), /busyEnded: wait for busy to end timed out/);
  assert.equal(reads, 0);
});

test("missing picks stops before the dependent read", async () => {
  const failure = new Error("picks did not arrive");
  await assert.rejects(partReads({
    async waitForSelector() { throw failure; },
    async $$() { assert.fail("read before readiness"); },
  }), (e) => e === failure);
});

for (const method of ["fetch", "fulfill", "continue", "fallback", "abort"]) {
  test("a stalled route " + method + " stops its dependent read and closes the context", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    let respond;
    let closes = 0;
    const page = {
      async route(_, handler) { respond = handler; },
      async evaluate() {
        void respond({ [method]: stuck, ...(method === "abort" ? {} : { async abort() {} }) });
        return stuck();
      },
    };
    const browser = { newContext: async () => ({ newPage: async () => page, async close() { closes++; } }) };
    const result = withPage(browser, "case reply", async (p) => {
      await p.route("**/case", (route) => route[method]().catch(() => {}));
      await p.evaluate(() => {});
    }).catch((e) => e);
    await nextTurn();
    t.mock.timers.tick(5000);
    assert.match(String(await Promise.race([result, nextTurn("pending")])), new RegExp("case reply.*" + method + ".*timed out"));
    assert.equal(closes, 1);
  });
}

for (const method of ["route", "unroute", "evaluate", "click", "waitForSelector", "waitForEvent", "goto", "reload"]) {
  test("the owned page bounds " + method + " and closes on timeout", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    let closed = false;
    const browser = { newContext: async () => ({
      newPage: async () => ({ [method]: stuck }), async close() { closed = true; },
    }) };
    const result = withPage(browser, "read control", (page) => page[method]("fixture", () => {})).catch((e) => e);
    await nextTurn();
    const ms = method.endsWith("route") ? 5000 : ["goto", "reload"].includes(method) ? 95_000 : 30_000;
    t.mock.timers.tick(ms);
    assert.match(String(await Promise.race([result, nextTurn("pending")])), new RegExp("read control: " + method + " timed out"));
    assert.equal(closed, true);
  });
}
