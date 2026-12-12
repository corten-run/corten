import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";

test("Watchlist startup reports progress across long, bounded probes", async (t) => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"] });
  let watchdog;
  t.mock.method(globalThis, "setInterval", (check) => {
    watchdog = check;
    return { unref() {} };
  });
  const exit = t.mock.method(process, "exit", () => {});
  const log = t.mock.method(console, "log", () => {});
  const { openWatchlist } = await import("./fixtures.mjs");
  const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const doneWithProbes = new Error("stop after both Chromium probes close");
  const closed = [];
  let opened = 0;
  const browser = {
    browserType: () => ({ name: () => "chromium" }),
    async newContext() {
      const n = ++opened;
      if (n === 3) throw doneWithProbes;
      await delay(25_000);
      return {
        async newPage() {
          await delay(25_000);
          let url = "about:blank";
          const frame = { url: () => url };
          let handler;
          return Object.assign(new EventEmitter(), {
            url: frame.url,
            mainFrame: () => frame,
            waitForEvent: () => new Promise((resolve) => {
              // The address-unreachable navigation dispatches the only error-page commit.
              frame.commit = resolve;
            }),
            waitForLoadState: async (_event, options) => delay(options ? 4_000 : 29_000),
            async route(_match, callback) { handler = callback; },
            async unroute(_match, callback) { assert.equal(callback, handler); },
            async reload() { assert.fail("unexpected reload"); },
            async goto(target) {
              await delay(n === 2 ? 70_000 : 29_000);
              let reason;
              await handler({ async abort(name) { reason = name; }, async continue() {} });
              if (target.endsWith("?e")) {
                assert.equal(reason, "addressunreachable");
                url = "chrome-error://chromewebdata/";
                frame.commit(frame);
                throw new Error("net::ERR_ADDRESS_UNREACHABLE");
              }
              if (reason) throw new Error("net::ERR_CONNECTION_REFUSED");
              return { status: () => 200 };
            },
          });
        },
        async close() { await delay(25_000); closed.push(n); },
      };
    },
  };

  const done = assert.rejects(openWatchlist(browser), (error) => error === doneWithProbes);
  void done.catch(() => {});
  await nextTurn();
  const durations = [25, 25, 29, 5, 4, 29, 25, 25, 25, 70, 29, 70, 5, 4, 70, 25];
  for (const seconds of durations) {
    // Run the actual watchdog at least as frequently as its ten-second interval.
    for (let elapsed = 0; elapsed < seconds; elapsed += 5) {
      t.mock.timers.tick(Math.min(seconds - elapsed, 5) * 1000);
      await nextTurn();
      watchdog();
    }
  }
  await done;
  assert.equal(exit.mock.callCount(), 0, "legal progress never looks stalled");
  assert.deepEqual(closed, [1, 2]);
  assert.equal(log.mock.calls.filter(({ arguments: [line] }) => /^ok .*a navigation Chromium aborted/.test(line)).length, 2);

  const webkitClosed = [];
  const noNavigation = new Error("stop at scoped document acquisition");
  const webkitMain = {
    on() {}, addInitScript: () => delay(4_000), route: () => delay(4_000), goto: () => delay(88_000),
  };
  const webkitProbe = {
    goto: () => delay(88_000), evaluate: async () => { await delay(4_000); return false; },
  };
  const webkitPages = [["main", webkitMain], ["probe", webkitProbe]];
  const webkit = {
    browserType: () => ({ name: () => "webkit" }),
    version: () => "not the CSP reporter version",
    async newContext() {
      await delay(28_000);
      const next = webkitPages.shift();
      if (!next) throw noNavigation;
      const [name, page] = next;
      return {
        async newPage() { await delay(28_000); return page; },
        async close() { await delay(28_000); webkitClosed.push(name); },
      };
    },
  };
  const webkitStarted = Date.now();
  let webkitSettled = false;
  const webkitDone = assert.rejects(openWatchlist(webkit), (error) => error === noNavigation)
    .finally(() => { webkitSettled = true; });
  void webkitDone.catch(() => {});
  await nextTurn();
  for (let i = 0; i < 500 && !webkitSettled; i++) {
    t.mock.timers.tick(1000);
    await nextTurn();
    if (i % 5 === 0) watchdog();
  }
  assert.equal(webkitSettled, true, "the startup without the Navigation API settles");
  await webkitDone;
  assert(Date.now() - webkitStarted > 300_000, "the WebKit startup actually exceeded five minutes");
  assert.equal(exit.mock.callCount(), 0, "no Navigation API verdict is needed to advance the watchdog");
  assert.deepEqual(webkitClosed, ["probe", "main"]);

  // Every slow step is individually legal. The very first Shared refs verdict comes after
  // more than five minutes, even though its driver commands have kept completing.
  const slow = (value) => delay(28_000).then(() => value);
  const ref = "shared-refs-page/part";
  let documentKeyPressed = false;
  const documentScope = {
    or(boundary) {
      assert.equal(boundary, loc);
      return { and: () => ({ async waitFor() { assert(documentKeyPressed); await delay(4_000); } }) };
    },
    getAttribute(name) {
      assert.equal(name, "title");
      return slow(documentKeyPressed ? "Shared handler ran" : null);
    },
  };
  const loc = {
    nth: () => loc, locator: (selector) => selector === "#document-scope-probe" ? documentScope : loc,
    and: () => loc, getByText: () => loc, getByRole: () => loc,
    getAttribute: (name) => slow(name === "data-ref" ? ref : null),
    elementHandle: () => slow({ evaluate: () => true }),
    evaluate: () => slow(), click: () => slow(), waitFor: () => slow(), dispatchEvent: () => slow(),
    count: () => 0,
  };
  const shared = {
    async goto() { await slow(); },
    keyboard: { async press(key) { assert.equal(key, "k"); await slow(); documentKeyPressed = true; } },
    locator: () => loc,
    waitForResponse: () => slow({ headers: () => ({ "corten-patch": "1" }), text: () => `<p data-ref="${ref}"></p>` }),
    waitForEvent: () => slow(),
  };
  const scopes = [
    true,
    { replaced: "smoke-patch-root", expired: true, drawn: true, removed: "removed", script: "none" },
    { ref: ["kept", "new"], connectRefs: ["kept", "new"], aborted: true, heard: 0, vars: "ready", current: "page" },
  ];
  const main = {
    on() {}, async addInitScript() {}, async route() {}, async goto() {},
    async evaluate() { return true; }, async waitForSelector() {}, async getAttribute() { return "live"; },
  };
  const scoped = {
    async goto() {}, async waitForFunction() {}, async evaluate() { return scopes.shift(); },
    async route() {}, async unroute() {},
  };
  const pages = [["main", main], ["scoped", scoped], ["shared", shared]];
  const sharedBrowser = {
    browserType: () => ({ name: () => "firefox" }),
    async newContext() {
      const [name, page] = pages.shift();
      return { async newPage() { return page; }, async close() { closed.push(name); } };
    },
  };
  let settled = false;
  const started = Date.now();
  const sharedProbe = openWatchlist(sharedBrowser).finally(() => { settled = true; });
  void sharedProbe.catch(() => {});
  await nextTurn();
  for (let i = 0; i < 1200 && !settled; i++) {
    t.mock.timers.tick(1000);
    await nextTurn();
    if (i % 5 === 0) watchdog();
  }
  assert.equal(settled, true, "the whole Shared refs probe settles");
  assert.equal((await sharedProbe).page, main);
  assert(Date.now() - started > 300_000, "the probe actually exceeded five minutes");
  assert.equal(exit.mock.callCount(), 0, "bounded Shared refs work never looks stalled");
  assert.deepEqual(closed.slice(2), ["scoped", "shared"]);
  assert.equal(log.mock.calls.filter(({ arguments: [line] }) => /^ok .*a document key handler receives its own root/.test(line)).length, 1);
  assert.equal(log.mock.calls.filter(({ arguments: [line] }) => /^ok .*a (shared handler|standalone patch)/.test(line)).length, 3);
});
