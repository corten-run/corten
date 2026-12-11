import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { withoutJs } from "./without-js.mjs";

test("a stalled no-JavaScript page names its timeout and closes its context", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let opened = 0, closed = 0;
  const browser = {
    async newContext(options) {
      assert.deepEqual(options, { javaScriptEnabled: false });
      return {
        newPage() { opened++; return new Promise(() => {}); },
        async close() { closed++; },
      };
    },
  };
  const result = withoutJs(browser, true).then(() => "resolved", (error) => error.message);
  await nextTurn();
  assert.equal(opened, 1);
  assert.equal(closed, 0);
  t.mock.timers.tick(30_000);
  assert.equal(await Promise.race([result, nextTurn("still pending")]),
    "watchlist without JavaScript: open page timed out after 30000 ms");
  assert.equal(closed, 1);
});
