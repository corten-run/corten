import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { openWatchlist } from "./fixtures.mjs";
import { withSmokeBrowser } from "./helpers.mjs";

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

test("A failed scoped document probe closes both contexts and keeps WebKit's CSP reporter", async () => {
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
  const contexts = [["main", main], ["scoped", scoped]];
  const browser = {
    browserType: () => ({ name: () => "webkit" }),
    version: () => "27.2",
    async newContext() {
      const [name, page] = contexts.shift();
      return {
        on() {},
        async addInitScript(script) { calls.push(`${name}: ${script.name === "reportOthers" ? "CSP reporter" : "Trusted Types"}`); },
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
    "main: Trusted Types", "main: CSP reporter", "main: open page", "stream init",
    "scoped: Trusted Types", "scoped: CSP reporter", "scoped: open page",
    "scoped: close", "main: close", "close browser",
  ]);
});
