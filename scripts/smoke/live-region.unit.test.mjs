import assert from "node:assert/strict";
import { test } from "node:test";

test("importing the shared live-region check does not start Watchlist's watchdog", async (t) => {
  const intervals = t.mock.method(globalThis, "setInterval");
  await import("./live-region.mjs");
  assert.equal(intervals.mock.callCount(), 0);
});
