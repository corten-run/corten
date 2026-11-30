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

for (const { name, acquisition, caseName, routeStage } of [
  {
    name: "first write-failure case",
    acquisition: 1,
    caseName: "a write that fails after a navigation drew the same page over its form says so on the form in its place",
    routeStage: "install the held page read route",
  },
  {
    name: "read-again case",
    acquisition: 17,
    caseName: "a write that fails after the page's read of itself again, at the address a script put in, drew over its form says so on the form in its place",
    routeStage: "install the read-again route",
  },
]) {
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
      assert.equal(logs.mock.calls[0]?.arguments[1]?.message, `${caseName}: close context timed out after 10000 ms`);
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
    assert.equal((await failure).message, `${caseName}: open browser context did not finish within the 10 s setup budget`);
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
    assert.equal((await failure).message, `${caseName}: remove routes timed out after 5000 ms`);
    assert.deepEqual(cleanup, [["unroute", { behavior: "ignoreErrors" }], ["close"]]);
    assert.equal(closed.at(-1), "browser");
    assert.equal(report().length, 1);
    assert.ok(report()[0].startsWith(`FAIL [] ${caseName} (`));
    assert.ok(report()[0].includes(`"stopped":"route registration rejected","stage":"${routeStage}"`));
    assert.ok(report()[0].includes("remove routes timed out after 5000 ms"));
  });

  test(`${name}: an 8 s acquisition leaves only 2 s for Trusted Types init`, async (t) => {
    t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: 0 });
    t.mock.method(performance, "now", () => Date.now());
    t.mock.method(console, "log", () => {});
    const opening = Promise.withResolvers();
    const initializing = Promise.withResolvers();
    const calls = [];
    const { closed, run } = exercise(acquisition, () => opening.promise);
    let stopped;
    const handled = run.catch((error) => { stopped = error; });
    await nextTurn();
    t.mock.timers.tick(8000);
    opening.resolve({
      on() {},
      async addInitScript() { calls.push(["init", Date.now()]); await initializing.promise; },
      async newPage() { calls.push(["page", Date.now()]); },
      async close() { calls.push(["close", Date.now()]); },
    });
    await nextTurn();
    assert.deepEqual(calls, [["init", 8000]]);
    t.mock.timers.tick(1999);
    await nextTurn();
    assert.equal(stopped, undefined);
    assert.deepEqual(calls, [["init", 8000]]);
    t.mock.timers.tick(1);
    await nextTurn();
    assert.deepEqual(calls, [["init", 8000], ["close", 10_000]]);
    assert.equal(stopped?.message, `${caseName}: install Trusted Types init script did not finish within the 10 s setup budget`);
    await handled;
    assert.equal(closed.at(-1), "browser");
    initializing.reject(new Error("late init rejection"));
    await nextTurn();
  });
}
