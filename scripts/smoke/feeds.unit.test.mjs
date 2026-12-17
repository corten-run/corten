import assert from "node:assert/strict";
import { EventEmitter, once } from "node:events";
import http from "node:http";
import net from "node:net";
import { test } from "node:test";
import { syncBuiltinESMExports } from "node:module";
import { withPage } from "./helpers.mjs";
import timers, { setImmediate as nextTurn } from "node:timers/promises";
import { errors as playwrightErrors } from "@playwright/test";
import { checkFeedOutcome, closeResetServer, feedRecovery, observe, recordRetryFetch, stopRetryFetch } from "./feeds.mjs";

const never = () => new Promise(() => {});
const snapshot = "**/feed/refused";
const live = `${snapshot}/live*`;

test("a completed feed verdict survives a missed poll without hiding a driver failure", async (t) => {
  const lines = [];
  t.mock.method(console, "log", (line) => lines.push(line));
  const seen = await observe("wait for feed", Promise.reject(new playwrightErrors.TimeoutError("missed poll")), 5000);
  assert.equal(seen, false);
  checkFeedOutcome("feed recovered", true, "final read proved recovery", !seen && "live state poll timed out");
  assert.deepEqual(lines, ["ok   [] feed recovered (live state poll timed out, final read proved recovery)"]);
  const cause = new Error("context closed");
  await assert.rejects(observe("wait for feed", Promise.reject(cause), 5000), { message: "wait for feed failed", cause });
});

test("closing the reset fixture closes a connection without an HTTP request", async (t) => {
  const server = http.createServer(() => assert.fail("unexpected request"));
  const listening = once(server, "listening");
  server.listen(0, "127.0.0.1");
  t.after(() => {
    server.close();
    server.closeAllConnections();
  });
  await listening;
  const accepted = once(server, "connection");
  const client = net.connect(server.address().port, "127.0.0.1");
  const closed = once(client, "close");
  t.after(() => client.destroy());
  const [socket] = await accepted;
  assert.equal(socket.destroyed, false);
  await closeResetServer(server);
  await closed;
  assert.equal(socket.destroyed, true);
  assert.equal(server.listening, false);
});

for (const stoppedFirst of [true, false]) test(`the retry probe leaves fetch alone when ${stoppedFirst ? "setup starts after cleanup" : "cleanup follows setup"}`, async (t) => {
  const calls = [];
  const original = async (...args) => { calls.push(args); return "answer"; };
  const pageWindow = { fetch: original, __timerRunning: () => 7 };
  const priorWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
  Object.defineProperty(globalThis, "window", { value: pageWindow, configurable: true });
  t.after(() => priorWindow ? Object.defineProperty(globalThis, "window", priorWindow) : delete globalThis.window);
  if (stoppedFirst) {
    stopRetryFetch();
    recordRetryFetch();
  } else {
    recordRetryFetch();
    assert.notEqual(pageWindow.fetch, original);
    const options = { cache: "no-store" };
    assert.equal(await pageWindow.fetch("/feed/retried", options), "answer");
    assert.deepEqual(calls, [["/feed/retried", options]]);
    assert.deepEqual(pageWindow.__retriedFetchProbe.fetches.map((entry) => entry.by), [7]);
    stopRetryFetch();
  }
  assert.equal(pageWindow.fetch, original);
  assert.deepEqual(pageWindow.__retriedFetchProbe, { closed: true });
});

test("feed recovery bounds a stalled live route installation and removes only its handlers", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const matches = new Map();
  const removed = [];
  const page = {
    route(match, handler) {
      matches.set(match, handler);
      return match === live ? never() : Promise.resolve();
    },
    async unroute(match, handler) {
      assert.equal(handler, matches.get(match));
      assert.equal(typeof handler, "function");
      removed.push(match);
    },
    async evaluate() { assert.fail("must not subscribe after setup times out"); },
    async close() { assert.fail("the case does not own the shared page"); },
  };
  const result = feedRecovery(page, [], { value: false }).then(() => "resolved", (error) => error.message);
  await nextTurn();
  assert.deepEqual([...matches.keys()], [snapshot, live]);
  t.mock.timers.tick(5000);
  assert.equal(await Promise.race([result, nextTurn("still pending")]), "feed refused live: install route timed out after 5000 ms");
  assert.deepEqual(removed.sort(), [snapshot, live].sort());
});

for (const stalled of [false, true]) test(`feed recovery refuses a late subscription when live route removal ${stalled ? "also stalls" : "acknowledges"}`, async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const priorWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
  Object.defineProperty(globalThis, "window", { value: {}, configurable: true });
  t.after(() => priorWindow ? Object.defineProperty(globalThis, "window", priorWindow) : delete globalThis.window);
  const diagnostics = [];
  t.mock.method(console, "error", (...args) => diagnostics.push(args));
  const matches = new Map();
  const calls = [];
  let lateStart;
  const page = {
    async route(match, handler) { matches.set(match, handler); },
    unroute(match, handler) {
      assert.equal(handler, matches.get(match));
      calls.push(match);
      if (stalled && match === live) return never();
      matches.delete(match);
      return Promise.resolve();
    },
    evaluate(fn, input) {
      if (!calls.length) {
        assert.equal(input.name, "refused");
        calls.push("start");
        lateStart = () => fn(input);
        return never();
      }
      assert.equal(input, "refused");
      calls.push("stop");
      return Promise.resolve(fn(input));
    },
    async close() { assert.fail("the case does not own the shared page"); },
  };
  const result = feedRecovery(page, [], { value: false }).then(() => "resolved", (error) => error.message);
  await nextTurn();
  assert.deepEqual(calls, ["start"]);
  t.mock.timers.tick(5000);
  await nextTurn();
  if (stalled) {
    assert.deepEqual(calls, ["start", "stop", live]);
    t.mock.timers.tick(5000);
  }
  assert.equal(await Promise.race([result, nextTurn("still pending")]), "feed refused: start subscription timed out after 5000 ms");
  assert.deepEqual(calls, ["start", "stop", live, snapshot]);
  assert.deepEqual([...matches.keys()], stalled ? [live] : []); // A removal attempt is not an acknowledgement.
  assert.equal(diagnostics.length, Number(stalled));
  if (stalled) assert.equal(diagnostics[0][1].message, "feed refused live: remove route timed out after 5000 ms");
  // The driver can begin the original call only after the stop. It must not even import Corten.
  await lateStart();
  assert.ok(globalThis.window.__feeds.refused.stop.signal.aborted);
});

for (const timeout of [45_000, 60_000]) {
  test("a feed can become live near the end of its " + timeout + " ms window", async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const page = { waitForFunction: (_, __, options) => new Promise((resolve) => setTimeout(resolve, options.timeout - 1)) };
    const browser = { newContext: async () => ({ newPage: async () => page, async close() {} }) };
    const result = withPage(browser, "feed", (p) =>
      observe("feed live", p.waitForFunction(() => true, null, { timeout }), timeout)).catch((e) => e);
    await nextTurn();
    t.mock.timers.tick(31_000);
    assert.equal(await Promise.race([result, nextTurn("waiting")]), "waiting");
    t.mock.timers.tick(timeout - 31_000);
    assert.equal(await Promise.race([result, nextTurn("pending")]), true);
  });
}

for (const fault of ["unroute", "shutdown", "successful cleanup"]) {
  test("reset and steady verdicts wait for " + fault, async (t) => {
    const lines = [];
    t.mock.method(console, "log", (line) => lines.push(line));
    const failure = new Error(fault);
    const finished = new Error("next subscription");
    const server = new EventEmitter();
    server.listen = () => server.emit("listening");
    server.address = () => ({ port: 1 });
    server.close = (done) => done(fault === "shutdown" ? failure : undefined);
    server.closeAllConnections = () => {};
    let request;
    t.mock.method(http, "createServer", (handle) => { request = handle; return server; });
    // Drive the recovery sequence without sleeping through its intentional waits.
    const delay = t.mock.method(timers, "setTimeout", async () => {});
    syncBuiltinESMExports();
    t.after(() => { delay.mock.restore(); syncBuiltinESMExports(); });
    t.mock.timers.enable({ apis: ["setTimeout", "Date"], now: 1000 });
    const routes = new Map();
    const errors = [];
    const page = {
      async route(match, handler) { routes.set(match, handler); },
      async unroute(match) {
        routes.delete(match);
        if (fault === "unroute" && match === "**/feed/reset") throw failure;
      },
      async waitForFunction(_, [name, n]) {
        if (name === "steady" && n === 8) {
          // The fourth snapshot follows the bad patch at the sixth open.
          t.mock.timers.tick(1000);
          await routes.get("**/feed/steady")({ async fulfill() {} });
        }
      },
      async evaluate(fn, input) {
        if (!input) return [];
        if (typeof input === "string") {
          if (input !== "steady") return { sources: [], asked: [] };
          if (String(fn).includes(".patches")) return [];
          return { sources: Array(9).fill({ by: 1, next: 1 }), asked: Array(9).fill(0) };
        }
        const { name } = input;
        const snapshot = () => routes.get("**/feed/" + name)({ async fulfill() {} });
        const open = () => request({ url: "/" + name }, { writeHead() {}, write() {}, end() {} });
        if (name === "throwing") throw finished;
        if (name === "refused") for (let i = 0; i < 3; i++) await snapshot();
        if (name === "reset") {
          await snapshot();
          open();
          t.mock.timers.tick(1500);
          await snapshot();
        }
        if (name === "steady") {
          for (let i = 0; i < 9; i++) open();
          for (let i = 0; i < 3; i++) await snapshot();
          errors.push("feed /feed/steady sent a bad patch");
        }
      },
    };
    const expected = fault === "successful cleanup" ? finished : failure;
    await assert.rejects(feedRecovery(page, errors, { value: false }), (error) => error === expected);
    const verdicts = lines.filter((line) => /a sync on a stream|a quiet stream earns/.test(line));
    assert.equal(verdicts.length, 2);
    for (const line of verdicts) assert.match(line, expected === finished ? /^ok / : new RegExp("^FAIL .*" + fault));
    assert.equal(routes.size, 0);
  });
}
