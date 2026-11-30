import assert from "node:assert/strict";
import { setImmediate as nextTurn } from "node:timers/promises";
import { test } from "node:test";
import { withSmokeBrowser } from "./helpers.mjs";
import { writeFailures } from "./write-failures.mjs";

// Reach either acquisition through the real suite. The prior cases take their normal no-Navigation
// API skip with no routes installed, leaving the final read-again case to acquire its own context.
function exercise(acquisition, open) {
  let opens = 0;
  const closed = [];
  const browser = {
    async newContext() {
      const id = ++opens;
      return id === acquisition ? open() : {
        on() {},
        async addInitScript() {},
        async newPage() {
          return { async goto() {}, async evaluate() { return false; }, async unrouteAll() {} };
        },
        async close() { closed.push(id); },
      };
    },
    async close() { closed.push("browser"); },
  };
  return { closed, run: withSmokeBrowser(browser, writeFailures) };
}

for (const [name, acquisition] of [["first write-failure case", 1], ["read-again case", 17]]) {
  test(`${name}: stalled close does not replace a rejected Trusted Types init`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    t.mock.method(console, "log", () => {});
    const logs = t.mock.method(console, "error", () => {});
    const initError = new Error("Trusted Types init rejected immediately");
    const releaseClose = Promise.withResolvers();
    let inits = 0, closes = 0, pages = 0;
    const { closed, run } = exercise(acquisition, () => ({
      on() {},
      async addInitScript() { inits++; throw initError; },
      async newPage() { pages++; },
      async close() { closes++; await releaseClose.promise; },
    }));
    const failure = run.catch((error) => error);
    try {
      await nextTurn();
      assert.equal(inits, 1);
      assert.equal(closes, 1);
      assert.deepEqual(closed, Array.from({ length: acquisition - 1 }, (_, i) => i + 1));
      t.mock.timers.tick(10_000);
      await nextTurn();
      assert.equal(await failure, initError);
      assert.equal(pages, 0);
      assert.equal(closes, 1);
      assert.equal(closed.at(-1), "browser");
      assert.match(String(logs.mock.calls[0]?.arguments[1]), /close context timed out after 10000 ms/);
    } finally {
      releaseClose.resolve();
      await nextTurn();
    }
  });

  test(`${name}: late acquisition closes without init or page setup`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    t.mock.method(console, "log", () => {});
    const opening = Promise.withResolvers();
    let inits = 0, closes = 0, pages = 0;
    const { closed, run } = exercise(acquisition, () => opening.promise);
    const failure = run.catch((error) => error);
    await nextTurn();
    t.mock.timers.tick(10_000);
    await nextTurn();
    assert.match(String(await failure), /browser context.*10 s/);
    assert.deepEqual(closed, [...Array.from({ length: acquisition - 1 }, (_, i) => i + 1), "browser"]);
    opening.resolve({
      on() {},
      async addInitScript() { inits++; },
      async newPage() { pages++; },
      async close() { closes++; },
    });
    await nextTurn();
    assert.deepEqual({ inits, closes, pages }, { inits: 0, closes: 1, pages: 0 });
  });

  test(`${name}: a stalled unroute keeps the case failure and still closes the context`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const logs = t.mock.method(console, "log", () => {});
    const stalled = new Promise(() => {});
    const cleanup = [];
    const { closed, run } = exercise(acquisition, () => ({
      on() {},
      async addInitScript() {},
      async newPage() {
        return {
          async goto() {},
          async evaluate() { return true; },
          async route() { throw new Error("route registration rejected"); },
          async unrouteAll(options) {
            cleanup.push(["unroute", options]);
            await stalled;
          },
        };
      },
      async close() { cleanup.push(["close"]); },
    }));
    const failure = run.catch((error) => error);
    const report = () => logs.mock.calls.map((call) => call.arguments[0]).filter((line) => line.startsWith("FAIL"));
    await nextTurn();
    assert.deepEqual(cleanup, [["unroute", { behavior: "ignoreErrors" }]]);
    assert.deepEqual(report(), []);
    t.mock.timers.tick(5000);
    await nextTurn();
    assert.match(String(await failure), /remove routes timed out after 5000 ms/);
    assert.deepEqual(cleanup, [["unroute", { behavior: "ignoreErrors" }], ["close"]]);
    assert.equal(closed.at(-1), "browser");
    assert.equal(report().length, 1);
    assert.match(report()[0], /route registration rejected.*install the .* route.*remove routes timed out/);
  });
}
