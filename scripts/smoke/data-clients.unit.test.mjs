import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import http from "node:http";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { dataClients } from "./data-clients.mjs";

const never = () => new Promise(() => {});

for (const mode of ["route", "unroute", "close", "reply", "missing-route", "wrong-document",
  "post-open", "refused-message", "quote-timeout", "server-timeout", "server-unavailable", "server-upgraded", "success"]) test(`data client: ${mode}`, async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const logs = [];
  t.mock.method(console, "log", (line) => logs.push(line));
  t.mock.method(globalThis, "fetch", async () => ({ json: async () => ({
    title: "Stocks | Watchlist", data: { stocks: [{ id: "a" }, { id: "b" }, { id: "c" }] },
  }) }));
  const calls = [];
  const abortError = new Error("The operation was aborted");
  t.mock.method(http, "request", (url, options, reply) => {
    assert.equal(url.pathname, "/quotes");
    assert.equal(options.headers.origin, "http://other.test");
    assert.equal(options.headers.upgrade, "websocket");
    calls.push("check status");
    const req = new EventEmitter();
    req.end = () => {
      if (mode === "server-timeout") {
        setTimeout(() => req.emit("error", abortError), 4000);
        return;
      }
      const destroy = () => calls.push("dispose handshake");
      if (mode === "server-upgraded") req.emit("upgrade", { statusCode: 101 }, { destroy });
      else reply({ statusCode: mode === "server-unavailable" ? 503 : 403, destroy });
    };
    return req;
  });
  const { promise: response, reject: rejectResponse } = Promise.withResolvers();
  const sockets = [];
  const original = Object.getOwnPropertyDescriptor(globalThis, "WebSocket");
  Object.defineProperty(globalThis, "WebSocket", { configurable: true, value: class {
    static CLOSING = 2;
    readyState = 0;
    writes = [];
    cleanupCount = 0;
    shared = sockets.length === 0;
    #onopen;
    set onopen(handler) {
      if (handler === null) this.cleanupCount++;
      this.#onopen = handler;
    }
    get onopen() { return this.#onopen; }
    constructor() {
      sockets.push(this);
      if (this.shared && mode === "quote-timeout") return;
      queueMicrotask(() => {
        if (!this.shared && !["post-open", "refused-message"].includes(mode)) {
          this.onerror();
          return;
        }
        this.readyState = 1;
        this.onopen();
      });
    }
    send(text) {
      this.writes.push(text);
      queueMicrotask(() => {
        if (!this.shared && mode === "post-open") this.onerror();
        else this.onmessage({ data: this.shared ? '{"id":"ACME"}' : "refused" });
      });
    }
    close() { this.readyState = 3; }
  } });
  t.after(() => Object.defineProperty(globalThis, "WebSocket", original));
  let handle;
  const shared = { async evaluate(talk, url) { return talk(url); }, async close() { calls.push("close shared"); } };
  const elsewhere = {
    route(match, handler) { assert.equal(match, "http://other.test/"); handle = handler; calls.push("route"); return mode === "route" ? never() : Promise.resolve(); },
    async goto() {
      calls.push("goto");
      if (mode !== "missing-route") void handle({
        fulfill(options) {
          assert.match(options.body, /<title>Other<\/title>/);
          calls.push("fulfill");
          return mode === "reply" ? response : Promise.resolve();
        },
        async abort() { calls.push("abort"); },
      }).catch(() => {});
    },
    async evaluate(fn, url) {
      if (url) { calls.push("probe"); return fn(url); }
      return { origin: mode === "wrong-document" ? "http://watch.test" : "http://other.test", title: "Other" };
    },
    unroute(match, handler) {
      assert.equal(match, "http://other.test/"); assert.equal(handler, handle);
      calls.push("unroute");
      return mode === "unroute" ? never() : Promise.resolve();
    },
    context() { return context; },
  };
  const context = {
    async newPage() { return elsewhere; },
    async close() {
      calls.push("close owned");
      if (mode === "close") await never();
      calls.push("closed owned");
    },
  };
  const browser = { async newPage() { return elsewhere; }, async newContext() { return context; } };
  let cause;
  const result = dataClients(shared, browser).then(() => "resolved", (error) => { cause = error.cause; return error.message; });
  await nextTurn();
  const expected = {
    route: ["install route", 5000],
    unroute: ["remove route", 5000],
    close: ["close context", 30_000],
  };
  if (expected[mode]) {
    const [step, ms] = expected[mode];
    assert.equal(logs.some((line) => line.includes("another site's WebSocket")), false);
    assert.equal(calls.includes("closed owned"), false);
    t.mock.timers.tick(ms);
    assert.equal(await Promise.race([result, nextTurn("still pending")]),
      `other-origin data client: ${step} timed out after ${ms} ms`);
  } else if (mode === "reply") {
    assert.ok(!logs.some((line) => line.includes("another site's WebSocket")));
    assert.ok(!calls.includes("probe"));
    rejectResponse(new Error("fixture delivery rejected"));
    assert.equal(await Promise.race([result, nextTurn("still pending")]), "other-origin data client: deliver the page failed");
  } else if (["missing-route", "wrong-document"].includes(mode)) {
    assert.equal(await result, mode === "missing-route" ? "other-origin data client: its route did not serve the page"
      : "other-origin data client: the fixture document was not loaded");
  } else if (mode === "server-timeout") {
    assert.ok(!calls.includes("close owned"));
    t.mock.timers.tick(4000);
    assert.equal(await Promise.race([result, nextTurn("still pending")]), "other-origin data client: read the server handshake status failed");
    assert.equal(cause, abortError);
  } else {
    if (mode === "quote-timeout") {
      assert.equal(sockets[0].readyState, 0);
      t.mock.timers.tick(4000);
    }
    assert.equal(await Promise.race([result, nextTurn("still pending")]), "resolved");
  }
  const probed = ["close", "post-open", "refused-message", "quote-timeout", "server-unavailable", "server-upgraded", "success"].includes(mode);
  assert.deepEqual(calls, [
    "route", ...(mode === "route" ? [] : ["goto"]), ...(["route", "missing-route"].includes(mode) ? [] : ["fulfill"]),
    "unroute", ...(mode === "reply" ? ["abort"] : []), ...(probed ? ["probe", "check status", "dispose handshake"] : []),
    ...(mode === "server-timeout" ? ["probe", "check status"] : []), "close owned",
    ...(mode === "close" ? [] : ["closed owned"]),
  ]);
  const crossCheck = logs.find((line) => line.includes("another site's WebSocket gets an error without opening"));
  const statusCheck = logs.find((line) => line.includes("the Watchlist server refuses an other-origin WebSocket handshake with HTTP 403"));
  if (!probed) assert.equal(crossCheck, undefined);
  else {
    assert.match(crossCheck, ["close", "post-open", "refused-message"].includes(mode) ? /^FAIL / : /^ok /);
    assert.match(statusCheck, ["close", "server-unavailable", "server-upgraded"].includes(mode) ? /^FAIL / : /^ok /);
    if (mode === "server-unavailable") assert.match(statusCheck, /\(503\)$/);
    if (mode === "server-upgraded") assert.match(statusCheck, /\(101\)$/);
  }
  const quoteCheck = logs.find((line) => line.includes("a WebSocket from the page's own origin is sent the stock"));
  assert.match(quoteCheck, mode === "quote-timeout" ? /^FAIL .*\(no answer\)$/ : /^ok /);
  t.mock.timers.tick(4001);
  assert.equal(sockets.length, probed || mode === "server-timeout" ? 2 : 1);
  for (const socket of sockets) {
    assert.equal(socket.readyState, 3);
    assert.equal(socket.onopen, null);
    assert.equal(socket.onmessage, null);
    assert.equal(socket.onerror, null);
    assert.equal(socket.onclose, null);
    assert.equal(socket.cleanupCount, 1);
  }
  assert.deepEqual(sockets[0].writes, mode === "quote-timeout" ? [] : ["ACME"]);
});
