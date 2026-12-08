import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { scroll } from "./scroll.mjs";

test("scroll readiness bounds a stalled animation frame and restores the shared viewport", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const original = { width: 1280, height: 720 };
  const calls = [];
  let evaluations = 0;
  const page = {
    viewportSize() { return original; },
    async setViewportSize(size) { calls.push(size); },
    async evaluate() {
      if (++evaluations === 1) return "news-entry";
      if (evaluations === 3) await new Promise(() => {});
    },
    async close() { calls.push("closed shared page"); },
  };
  const result = scroll(true, page, [], {}, "").then(() => "resolved", (error) => error.message);
  await nextTurn();
  assert.deepEqual(calls, [{ width: 360, height: 160 }]);
  assert.equal(evaluations, 3);
  t.mock.timers.tick(5000);
  assert.equal(await Promise.race([result, nextTurn("still pending")]), "scroll filter: read settled position timed out after 5000 ms");
  assert.deepEqual(calls, [{ width: 360, height: 160 }, original]);
});

function scrollFixture(stall) {
  const browserEvents = new EventEmitter();
  const original = { width: 1280, height: 720 };
  const viewport = [];
  const routes = new Map();
  const removed = [];
  const listeners = new Set();
  let armed = false;
  let stalled = false;
  let aborted = false;
  const newsBody = Promise.withResolvers();
  let readNews = false;
  const page = {
    url() { return "http://watch.test/news"; },
    viewportSize() { return original; },
    async setViewportSize(size) { viewport.push(size); },
    on(_, listener) { listeners.add(listener); },
    off(_, listener) { listeners.delete(listener); },
    async route(match, handler) {
      routes.set(match, handler);
      if (match(new URL("http://watch.test/theme.css?late=1"))) browserEvents.on("stylesheet", handler);
      if (stall === "news body" && match(new URL("http://watch.test/news"))) void handler({
        request: () => ({ method: () => "GET", headers: () => ({}) }),
        fetch: async () => ({ headers: () => ({}), text: () => { readNews = true; return newsBody.promise; } }),
        async abort() { aborted = true; },
      });
    },
    async unroute(match, handler) {
      assert.equal(routes.get(match), handler);
      routes.delete(match);
      removed.push(match(new URL("http://watch.test/news")) ? "news" : "stylesheet");
      browserEvents.off("stylesheet", handler);
    },
    async waitForFunction() { return true; },
    async waitForEvent() {},
    async waitForTimeout() {},
    async waitForLoadState() {},
    async $$eval() { return "true,true"; },
    async $eval() { return 10; },
    keyboard: { async press() {} },
    async evaluate(fn) {
      const source = fn.toString();
      if (source.includes('id: "extension"') && stall === "extension") {
        stalled = true;
        return new Promise(() => {});
      }
      if (source.includes('smoke-brand">Late') && stall === "stylesheet") {
        stalled = true;
        return new Promise(() => {});
      }
      if (source.includes(').id = "smoke-brand"')) armed = true;
      if (armed && source.includes("ada@example.com")) {
        armed = false;
        browserEvents.emit("stylesheet", {
          async abort() { aborted = true; },
          request: () => ({ url: () => "http://watch.test/theme.css?late=1" }),
          async fetch() { return {}; },
          async fulfill() {},
        });
      }
      if (source.includes("navigation.currentEntry.key")) return "news";
      if (source.includes("requestAnimationFrame")) return 10;
      if (source.includes("checked:")) return { y: 10, focused: "mine", checked: true, marker: 1 };
      if (source.includes('.patch(\'<span id="smoke-brand">From a string')) return ["refused", "Watchlist, again"];
      if (source.includes('document.querySelector("header span")?.textContent')) return "Watchlist, again";
      if (source.includes('document.querySelector(":target")')) return "briefing";
      return true;
    },
  };
  return { page, routes, removed, listeners, viewport, original, stalled: () => stalled, aborted: () => aborted,
    readNews: () => readNews, failNews: () => newsBody.reject(new Error("News response body failed in teardown")) };
}

test("a stalled News fixture call removes its installed route and listeners", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const f = scrollFixture("extension");
  const result = scroll(true, f.page, [], {}, "").then(() => "resolved", (error) => error.message);
  await nextTurn();
  assert.equal(f.stalled(), true);
  assert.equal(f.routes.size, 1);
  assert.equal(f.listeners.size, 2);
  t.mock.timers.tick(5000);
  assert.equal(await Promise.race([result, nextTurn("still pending")]), "scroll write: add the extension fixture timed out after 5000 ms");
  assert.deepEqual(f.removed, ["news"]);
  assert.equal(f.listeners.size, 0);
  assert.deepEqual(f.viewport, [{ width: 360, height: 160 }, f.original]);
});

test("a held stylesheet callback settles its request and reports its timeout to the scroll case", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  // This fake drives the timeout, not the preceding visible browser assertions.
  t.mock.method(console, "log", () => {});
  const f = scrollFixture("stylesheet");
  const result = scroll(true, f.page, [], {}, "").then(() => "resolved", (error) => error.message);
  await nextTurn();
  assert.equal(await Promise.race([result, nextTurn("still pending")]), "still pending");
  assert.equal(f.stalled(), true);
  assert.equal(f.routes.size, 2);
  t.mock.timers.tick(5000);
  assert.equal(await Promise.race([result, nextTurn("still pending")]), "scroll write: patch while the stylesheet is held timed out after 5000 ms");
  assert.equal(f.aborted(), true);
  assert.deepEqual(f.removed, ["stylesheet", "news"]);
  assert.equal(f.listeners.size, 0);
  assert.deepEqual(f.viewport, [{ width: 360, height: 160 }, f.original]);
});

test("the News callback's body failure is reported even after targeted unroute acknowledges", async (t) => {
  const reported = [];
  t.mock.method(console, "log", (line) => reported.push(line));
  const f = scrollFixture("news body");
  let nextContext = false;
  const browser = { async newContext() { nextContext = true; throw new Error("the next case already started"); } };
  const result = scroll(true, f.page, [], browser, "").then(() => "resolved", (error) => error.message);
  await nextTurn();
  assert.equal(f.readNews(), true);
  assert.deepEqual(f.removed, ["stylesheet", "news"]);
  assert.ok(!reported.some((line) => line.includes("both kept the document")));
  // unroute has acknowledged, but the response body is still outstanding.
  const before = await Promise.race([result, nextTurn("still pending")]);
  f.failNews();
  await nextTurn();
  assert.equal(before, "still pending");
  assert.equal(await Promise.race([result, nextTurn("still pending")]), "News response body failed in teardown");
  assert.ok(reported.some((line) => line.startsWith("FAIL ") && line.includes("both kept the document") && line.includes("News response body failed")));
  assert.equal(nextContext, false);
  assert.equal(f.aborted(), true);
  assert.equal(f.listeners.size, 0);
  assert.deepEqual(f.viewport, [{ width: 360, height: 160 }, f.original]);
});
