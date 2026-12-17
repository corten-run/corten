import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { openOwnedContext, openPage } from "./helpers.mjs";
import { failedAlertsRead, pageRefresh } from "./page-refresh.mjs";

for (const fault of ["registration stalls", "navigation fails", "reply stalls", "unroute stalls", "late console error", "5021", "5021 and unroute stalls", "none"]) {
  test("the failed Alerts read releases its own fixture: " + fault, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const refused = new Error("Alerts navigation refused");
    const output = [];
    t.mock.method(console, "log", (line) => output.push(line));
    const other = () => {};
    const routes = new Set([other]);
    const reads = [];
    const errors = ["from another case"];
    const calls = [];
    const page = {
      async route(match, handler) {
        assert.equal(match, "**/alerts?saved=*");
        routes.add(handler);
        if (fault === "registration stalls") await new Promise(() => {});
      },
      async unroute(match, handler) {
        assert.equal(match, "**/alerts?saved=*");
        assert.notEqual(handler, other);
        assert.equal(routes.delete(handler), true);
        calls.push("unroute");
        if (fault === "late console error") errors.push("unrelated exception");
        if (fault.startsWith("5021")) errors.push("Unhandled error: invalid item 5021");
        if (fault.endsWith("unroute stalls")) await new Promise(() => {});
      },
      async goto() { if (fault === "navigation fails") throw refused; },
      async waitForTimeout() {},
    };
    const result = failedAlertsRead(page, errors, reads, async () => {
      reads.push("GET /alerts?saved=1");
      await [...routes].at(-1)({
        request: () => ({ headers: () => ({ corten: "action" }) }),
        async abort() { calls.push("abort"); },
        async fulfill({ status }) {
          assert.equal(status, 502);
          calls.push("502");
          if (fault === "reply stalls") await new Promise(() => {});
          errors.push("Failed to load resource: the server responded with a status of 502 (Bad Gateway)");
        },
      });
    }, async () => "Saving...").then(() => "resolved", (error) => error);
    if (fault.endsWith("stalls")) {
      await nextTurn();
      assert.equal(output.some((line) => line.startsWith("ok")), false);
      t.mock.timers.tick(5000);
      const step = fault === "registration stalls" ? "install route" : fault === "reply stalls" ? "fulfill the 502" : "remove route";
      const outcome = await Promise.race([result, nextTurn("pending")]);
      assert.ok(outcome?.message.startsWith(`failed alerts read: ${step}`));
      assert.ok(outcome.message.endsWith(" timed out after 5000 ms"));
    } else {
      assert.equal(await result, fault === "navigation fails" ? refused : "resolved");
    }
    assert.deepEqual([...routes], [other]);
    assert.deepEqual(calls, fault === "reply stalls" ? ["502", "abort", "unroute"]
      : fault.startsWith("5021") || fault === "none" || fault === "late console error" || fault === "unroute stalls" ? ["502", "unroute"] : ["unroute"]);
    if (fault === "late console error") assert.match(output[0], /^FAIL .*unrelated exception/);
    if (fault === "5021") assert.match(output[0], /^FAIL .*invalid item 5021/);
    assert.deepEqual(errors, fault === "5021 and unroute stalls"
      ? ["from another case", "Unhandled error: invalid item 5021"] : ["from another case"]);
    assert.equal(output.some((line) => line.startsWith("ok")), fault === "none");
  });
}

test("the initial alerts part cannot report success before its route is removed", async (t) => {
  const output = [];
  t.mock.method(console, "log", (line) => output.push(line));
  const failure = new Error("initial route removal failed");
  let listener, url;
  const page = {
    on(_, handler) { listener = handler; },
    off(_, handler) { assert.equal(listener, handler); listener = null; },
    async route() {},
    async unroute() { throw failure; },
    async goto(target, options) {
      url = target;
      const request = { url: () => url, method: () => "GET", headers: () => options, isNavigationRequest: () => true, frame: () => ({ parentFrame: () => null }) };
      listener(request);
      return { request: () => request };
    },
    url: () => url,
    async evaluate(fn) {
      if (!url) return "/alerts?saved=1";
      return String(fn).includes("return history.length") ? 1 : { marker: 8, entries: 1, above: "123.45" };
    },
    async evaluateHandle() { return { async evaluate() { return "Saving..."; }, async dispose() {} }; },
    async fill() {}, async textContent() { return "Saved."; },
    async waitForFunction() {
      listener({ url: () => url, method: () => "GET", headers: () => ({ corten: "action" }) });
      return {
        async jsonValue() { return { status: "Saving...", tags: [url], pageTagGone: true, sameSlot: true }; },
        async dispose() {},
      };
    },
  };
  await assert.rejects(pageRefresh(page, false, "", [], false), (e) => e === failure);
  assert.equal(listener, null);
  assert.equal(output.length, 4);
  for (const line of output) assert.match(line, /^FAIL .*initial route removal failed/);
});

// Real timers run the earlier guard callback and its microtasks before the
// next timer. Ticking both deadlines together hid the generic startup label.
test("guarded shared Alerts deadlines name the case with real timers", { timeout: 15_000 }, async () => {
  const never = new Promise(() => {});
  await Promise.all(["install route", "remove route", "fulfill the 502", "fall back for other requests"].map(async (step) => {
    let respond, removed = false, closed = false;
    const page = {
      async route(_, handler) {
        respond = handler;
        if (step === "install route") await never;
      },
      async unroute(_, handler) {
        assert.equal(handler, respond);
        removed = true;
        if (step === "remove route") await never;
      },
      async goto() {}, async waitForTimeout() {},
    };
    const owner = await openOwnedContext({ newContext: async () => ({
      newPage: async () => page, async close() { closed = true; },
    }) }, "Watchlist startup");
    const shared = await openPage(owner.context, "Watchlist startup");
    const reads = [];
    const result = await failedAlertsRead(shared, [], reads, async () => {
      reads.push("read");
      await respond({
        request: () => ({ headers: () => step === "fall back for other requests" ? {} : { corten: "action" } }),
        async abort() {}, fallback: () => never,
        async fulfill() { if (step === "fulfill the 502") await never; },
      });
    }, async () => "Saving...").catch((error) => error);
    const cleanup = await owner.close().catch((error) => error);
    const expected = `failed alerts read: ${step} timed out after 5000 ms`;
    assert.equal(result?.message, expected);
    assert.equal(cleanup?.message, expected);
    assert.ok(removed && closed);
  }));
});
