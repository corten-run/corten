import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";

test("Chromium reports progress during a legal nested retry longer than the smoke watchdog", async (t) => {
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
});
