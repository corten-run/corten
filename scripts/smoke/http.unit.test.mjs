import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import http from "node:http";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { base } from "./helpers.mjs";
import { httpChecks, validateServer } from "./http.mjs";
import { screenRead } from "./screen-read.mjs";
import { componentLifecycle } from "./component-lifecycle.mjs";
import { uploads } from "./uploads.mjs";

for (const [step, body] of [
  ["screen read: revalidate", "text"],
  ["component lifecycle: read stock snapshot", "json"],
  ["uploads: read picture headers"],
  ["Watchlist: read Trusted Types policy"],
]) {
  test("driver HTTP deadline aborts " + step, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    t.mock.method(console, "log", () => {});
    const stuck = new Promise(() => {});
    let signal, reading, closes = 0;
    t.mock.method(globalThis, "fetch", async (_, options) => {
      signal = options?.signal;
      if (!body) return stuck;
      return { [body]() { reading = true; return stuck; } };
    });
    const browser = { newContext: async () => ({ newPage: async () => ({ ...page }), async close() { closes++; } }) };
    const page = {
      async goto() {}, async waitForTimeout() {}, async waitForSelector() {}, async click() {}, async setInputFiles() {},
      async waitForFunction() { return { async jsonValue() { return "Reading 40"; } }; },
      async evaluate() { return "keep() outside a handler"; },
      async isVisible() { return true; }, async textContent() { return "1 price update"; },
      async getAttribute() { return "true"; }, async $$eval() { return []; },
      context: () => ({ browser: () => browser }),
      getByRole: () => ({ async click() {} }),
      request: { get: async () => ({ text: async () => "" }) },
      on(event, handler) {
        if (event === "request") handler({
          url: () => new URL("/watch", base).href, method: () => "POST", isNavigationRequest: () => false,
          response: async () => ({ status: () => 415 }), headers: () => ({ corten: "action", "content-type": "multipart/form-data" }),
        });
      },
      off() {}, locator: () => ({ async evaluate() {} }),
    };
    const run = body === "text" ? screenRead(browser)
      : body === "json" ? componentLifecycle(page, "", async () => [])
      : step.startsWith("uploads") ? uploads(page, "", [], true) : validateServer(base);
    const result = run.catch((e) => e);
    await nextTurn();
    if (body) assert.ok(reading);
    t.mock.timers.tick(10_000);
    const error = await Promise.race([result, nextTurn("pending")]);
    assert.match(String(error), new RegExp(step + ".*timed out"));
    assert.equal(signal.aborted, true);
    assert.equal(closes, Number(!!body));
  });
}

for (const host of [false, true]) {
  test("driver HTTP deadline aborts a silent " + (host ? "Host probe body" : "live stream before headers"), async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    let signal;
    t.mock.method(http, "get", (url, options, callback) => {
      const request = new EventEmitter();
      request.destroy = () => {};
      if (host && url !== base) {
        const response = Object.assign(new EventEmitter(), { headers: {} });
        (callback ?? options)(response);
        queueMicrotask(() => response.emit("data", "event: patch"));
      } else {
        signal = options.signal;
        if (host) callback(new EventEmitter());
      }
      return request;
    });
    const result = httpChecks(base, () => {}).catch((e) => e);
    await nextTurn();
    t.mock.timers.tick(10_000);
    const error = await Promise.race([result, nextTurn("pending")]);
    assert.match(String(error), host ? /Host .*timed out/ : /live stream .*timed out/);
    assert.equal(signal.aborted, true);
  });
}
