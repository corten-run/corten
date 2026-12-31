import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { gateInitialLoad, retrying } from "../lib/steady.mjs";
import { openWatchlist } from "./fixtures.mjs";
import { watchRoute, withSmokeBrowser } from "./helpers.mjs";

function fixture(page, close) {
  return {
    browserType: () => ({ name: () => "firefox" }),
    newContext: async () => ({ newPage: async () => page, close }),
    newPage: async () => page,
  };
}

test("Watchlist startup names a stalled init script and waits for context cleanup", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const close = Promise.withResolvers();
  let closing = false;
  const browser = fixture({ on() {}, addInitScript: () => new Promise(() => {}) }, () => {
    closing = true;
    return close.promise;
  });
  const setup = openWatchlist(browser);
  let settled = false;
  void setup.then(() => { settled = true; }, () => { settled = true; });
  await nextTurn();
  t.mock.timers.tick(5000);
  await nextTurn();
  assert.equal(closing, true);
  assert.equal(settled, false);
  close.resolve();
  await assert.rejects(setup, /Watchlist startup: install stream and timer init script timed out after 5000 ms/);
});

test("Watchlist startup keeps the route installation failure if close also fails", async (t) => {
  const setupError = new Error("route installation refused");
  const closeError = new Error("context close refused");
  const log = t.mock.method(console, "error", () => {});
  const browser = fixture({
    on() {},
    async addInitScript() {},
    async route() { throw setupError; },
  }, async () => { throw closeError; });
  await assert.rejects(openWatchlist(browser), (error) => error === setupError);
  assert.deepEqual(log.mock.calls.map((call) => call.arguments), [["smoke cleanup:", closeError]]);
});

test("Watchlist startup reports and retries a pending GET after context cleanup", async (t) => {
  const failure = new Error("startup navigation failed");
  const url = "http://watchlist.invalid/pending.js";
  const headers = { accept: "*/*" };
  const calls = [];
  const events = new Map();
  const page = {
    on() {},
    async addInitScript() {},
    async route() {},
    async goto() {
      events.get("request")({
        frame: () => ({ page: () => page }),
        method: () => "GET",
        resourceType: () => "script",
        url: () => url,
        headers: () => headers,
      });
      throw failure;
    },
  };
  const browser = {
    browserType: () => ({ name: () => "firefox" }),
    async newContext() {
      return {
        on: (event, handler) => events.set(event, handler),
        async addInitScript() {},
        async newPage() { return page; },
        async close() {
          calls.push("close context");
          events.get("close")();
        },
      };
    },
    async close() {},
  };
  const log = t.mock.method(console, "log", () => {});
  t.mock.method(globalThis, "fetch", async (address, options) => {
    calls.push([address, options.headers]);
    return new Response("");
  });
  await assert.rejects(withSmokeBrowser(browser, openWatchlist), (error) => error === failure);
  assert.deepEqual(calls, ["close context", [url, headers]]);
  assert.match(log.mock.calls[0].arguments[0],
    /Watchlist startup: still loading before context cleanup:\n  \d+ms page 1\.1 GET http:\/\/watchlist\.invalid\/pending\.js \(script\)/);
});

test("The WebKit navigation probe waits for gate cleanup after a slow first load", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const calls = [];
  const stop = new Error("stop at the shared page navigation");
  const main = {
    on() {},
    async addInitScript() {},
    async route() {},
    async goto() { throw stop; },
  };
  const probe = gateInitialLoad({
    url: () => "about:blank",
    isClosed: () => false,
    async route() { calls.push("install gate"); },
    async goto() { await delay(29_000); },
    async unroute() {
      await delay(2_000);
      calls.push("remove gate");
    },
    async evaluate() { calls.push("read Navigation API presence"); return false; },
  });
  const contexts = [["main", main], ["probe", probe]];
  const browser = {
    browserType: () => ({ name: () => "webkit" }),
    version: () => "27.2",
    async newContext() {
      const [name, page] = contexts.shift();
      return { async newPage() { return page; }, async close() { calls.push(`close ${name}`); } };
    },
  };
  const done = assert.rejects(openWatchlist(browser), (error) => error === stop);
  // Keep a failure observed while advancing the fake clock between each gate command.
  void done.catch(() => {});
  await nextTurn();
  assert.deepEqual(calls, ["install gate"]);
  t.mock.timers.tick(29_000);
  await nextTurn();
  t.mock.timers.tick(2_000);
  await done;
  assert.deepEqual(calls, ["install gate", "remove gate", "read Navigation API presence", "close probe", "close main"]);
});

test("The Chromium probe allows two slow navigations and the error-page wait", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const stop = new Error("stop before the second Chromium probe");
  let attempts = 0;
  let contexts = 0;
  let handler;
  let closed = false;
  const page = retrying({
    on() {},
    off() {},
    url: () => "about:blank",
    async route(_match, route) { handler = route; },
    async unroute(_match, route) { assert.equal(route, handler); },
    async waitForLoadState() { await delay(4_000); },
    async reload() { assert.fail("unexpected reload"); },
    async goto() {
      await delay(29_000);
      attempts += 1;
      let refusal;
      await handler({
        async abort() { refusal = new Error("net::ERR_CONNECTION_REFUSED"); },
        async continue() {},
      });
      if (refusal) throw refusal;
      return { status: () => 200 };
    },
  });
  const browser = {
    browserType: () => ({ name: () => "chromium" }),
    async newContext() {
      if (++contexts === 2) throw stop;
      return { async newPage() { return page; }, async close() { closed = true; } };
    },
  };
  const done = assert.rejects(openWatchlist(browser), (error) => error === stop);
  void done.catch(() => {});
  await nextTurn();
  for (const interval of [29_000, 5_000, 4_000, 29_000]) {
    t.mock.timers.tick(interval);
    await nextTurn();
  }
  await done;
  assert.equal(attempts, 2);
  assert.equal(closed, true);
});

for (const alsoFailRemoval of [false, true]) test(`A failed Chromium route callback belongs to the probe (removal ${alsoFailRemoval ? "fails" : "passes"})`, async (t) => {
  const refused = new Error("route abort rejected");
  const removeError = new Error("route removal rejected");
  const calls = [];
  const log = t.mock.method(console, "log", () => {});
  const diagnostics = t.mock.method(console, "error", () => {});
  let handler;
  const page = {
    on() {}, off() {}, url: () => "about:blank",
    async reload() { assert.fail("unexpected reload"); },
    async route(_match, callback) { handler = callback; },
    async unroute(_match, callback) {
      assert.equal(callback, handler);
      calls.push("remove route");
      if (alsoFailRemoval) throw removeError;
    },
    async goto() {
      await handler({
        async abort(reason) {
          if (reason === "connectionrefused") throw refused;
          calls.push("abort failed response");
        },
      }).then(() => calls.push("dispatcher settled"), () => calls.push("dispatcher leaked a rejection"));
      return { status: () => 200 };
    },
  };
  const browser = {
    browserType: () => ({ name: () => "chromium" }),
    async newContext() { return { async newPage() { return page; }, async close() { calls.push("close context"); } }; },
  };
  await assert.rejects(openWatchlist(browser), (error) => error === refused);
  assert.deepEqual(calls, ["abort failed response", "dispatcher settled", "remove route", "close context"]);
  assert.match(log.mock.calls[0].arguments[0], /FAIL .*a navigation Chromium aborted.*route abort rejected/);
  assert.deepEqual(diagnostics.mock.calls.map(({ arguments: args }) => args),
    alsoFailRemoval ? [["smoke cleanup:", removeError]] : []);
});

test("Route cleanup retains a response failure when removal and drain both fail", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const responseError = new Error("fixture response rejected");
  const removalError = new Error("fixture removal rejected");
  const diagnostics = t.mock.method(console, "error", () => {});
  const stalled = Promise.withResolvers();
  const blockedRoute = {};
  let handle;
  const fixture = watchRoute({
    async route(_match, callback) { handle = callback; },
    async unroute(_match, callback) { assert.equal(callback, handle); throw removalError; },
  }, "probe", "**/probe", async (route) => {
    if (route === blockedRoute) return stalled.promise;
    throw responseError;
  });
  await fixture.install();
  await handle({ async abort() {} });
  const blocked = handle(blockedRoute);
  let settled = false;
  const removed = assert.rejects(fixture.remove(), (error) => error === responseError)
    .finally(() => { settled = true; });
  void removed.catch(() => {});
  try {
    await nextTurn();
    t.mock.timers.tick(9_999);
    await nextTurn();
    assert.equal(settled, false, "drain still waits for the active callback");
    t.mock.timers.tick(1);
    await removed;
    const calls = diagnostics.mock.calls;
    assert.equal(calls.length, 2);
    assert.deepEqual(calls[0].arguments, ["smoke cleanup:", removalError]);
    assert.equal(calls[1].arguments[0], "smoke cleanup:");
    assert.match(calls[1].arguments[1].message, /^probe: drain route callbacks timed out after 10000 ms$/);
  } finally {
    stalled.resolve();
    await blocked;
  }
});

test("Patch-order observations are reported even when removal of their route fails", async (t) => {
  const refused = new Error("could not remove patch-order route");
  const log = t.mock.method(console, "log", () => {});
  const closed = [];
  const main = { on() {}, async addInitScript() {}, async route() {}, async goto() {} };
  const scoped = {
    async goto() {}, async waitForFunction() { return true; },
    async evaluate() {
      return { replaced: "smoke-patch-root", expired: true, drawn: true, removed: "removed", script: "none", heard: 2 };
    },
    async route() {}, async unroute() { throw refused; },
  };
  const pages = [["main", main], ["scoped", scoped]];
  const browser = {
    browserType: () => ({ name: () => "firefox" }),
    async newContext() {
      const [name, page] = pages.shift();
      return { async newPage() { return page; }, async close() { closed.push(name); } };
    },
  };
  await assert.rejects(openWatchlist(browser), (error) => error === refused);
  const verdicts = log.mock.calls.map((call) => call.arguments[0]).filter((line) => line.startsWith("FAIL"));
  assert.equal(log.mock.calls.some((call) => call.arguments[0].startsWith("ok")), false);
  assert.equal(verdicts.length, 6);
  assert.match(verdicts[0], /scoped document.*could not remove patch-order route/);
  assert.match(verdicts[1], /abort sees.*could not remove patch-order route/);
  assert.match(verdicts[4], /component is aborted.*"heard":2.*could not remove patch-order route/);
  assert.deepEqual(closed, ["scoped", "main"]);
});

test("A scoped route whose installation fails is removed before its context closes", async (t) => {
  const refused = new Error("route acknowledgement failed");
  const secondary = new Error("route removal refused");
  const calls = [];
  const log = t.mock.method(console, "error", () => {});
  let handler;
  const main = { on() {}, async addInitScript() {}, async route() {}, async goto() {} };
  const scoped = {
    async goto() {},
    async waitForFunction() { return true; },
    async evaluate() { return { replaced: "smoke-patch-root", expired: true, drawn: true, removed: "removed", script: "none" }; },
    async route(match, callback) {
      assert.equal(match, "**/patch-order.js");
      handler = callback;
      calls.push("install route");
      throw refused;
    },
    async unroute(match, callback) {
      assert.equal(match, "**/patch-order.js");
      assert.equal(callback, handler);
      calls.push("remove route");
      throw secondary;
    },
  };
  const contexts = [["main", main], ["scoped", scoped]];
  const browser = {
    browserType: () => ({ name: () => "firefox" }),
    async newContext() {
      const [name, page] = contexts.shift();
      return { async newPage() { return page; }, async close() { calls.push(`close ${name}`); } };
    },
  };
  await assert.rejects(openWatchlist(browser), (error) => error === refused);
  assert.deepEqual(calls, ["install route", "remove route", "close scoped", "close main"]);
  assert.deepEqual(log.mock.calls.map((call) => call.arguments), [["smoke cleanup:", secondary]]);
});

test("A failed scoped document probe closes every owned context", async () => {
  const calls = [];
  const setupError = new Error("failed scoped navigation");
  const main = {
    on() {},
    async addInitScript() { calls.push("stream init"); },
    async route() {},
    async goto() {},
  };
  const scoped = {
    async goto() { throw setupError; },
  };
  const probe = { async goto() {}, async evaluate() { return false; } };
  const contexts = [["main", main], ["probe", probe], ["scoped", scoped]];
  const browser = {
    browserType: () => ({ name: () => "webkit" }),
    version: () => "27.2",
    async newContext() {
      const [name, page] = contexts.shift();
      return {
        on() {},
        async addInitScript() { calls.push(`${name}: Trusted Types`); },
        async newPage() { calls.push(`${name}: open page`); return page; },
        async close() { calls.push(`${name}: close`); },
      };
    },
    async close() { calls.push("close browser"); },
  };
  await withSmokeBrowser(browser, async (active) => {
    await assert.rejects(openWatchlist(active), (error) => error === setupError);
  });
  assert.deepEqual(calls, [
    "main: Trusted Types", "main: open page", "stream init",
    "probe: Trusted Types", "probe: open page", "probe: close", "stream init",
    "scoped: Trusted Types", "scoped: open page",
    "scoped: close", "main: close", "close browser",
  ]);
});
