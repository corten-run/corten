import assert from "node:assert/strict";
import { setImmediate as nextTurn } from "node:timers/promises";
import { test } from "node:test";
import { abandonedPrefetch } from "./prefetch.mjs";

for (const stage of ["install superseding navigation script", "install held prefetch route", "install held replacement route"]) {
  test(`abandoned prefetch names and cleans up after a stalled step: ${stage}`, async (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const stalled = Promise.withResolvers();
    let reached = false, closes = 0;
    const stall = () => { reached = true; return stalled.promise; };
    const refused = new Error("release the test's stalled driver operation");
    let held, continued = false, continuedAtClose = false;
    const context = {
      async newPage() { return page; },
      async close() { closes++; continuedAtClose = continued; },
    };
    const page = {
      context: () => context,
      async addInitScript() { if (stage === "install superseding navigation script") await stall(); },
      async goto() {},
      async evaluate() { return true; },
      async route(url, handler) {
        if (url.endsWith("?superseded-prefetch")) {
          if (stage === "install held prefetch route") await stall();
          held = handler({ async continue() { continued = true; } });
        } else {
          assert.equal(stage, "install held replacement route");
          await stall();
        }
      },
    };
    const browser = { async newContext() { return context; }, async newPage() { return page; } };
    let failure;
    const run = abandonedPrefetch(browser).catch((error) => { failure = error; });
    try {
      await nextTurn();
      assert.equal(reached, true);
      t.mock.timers.tick(5000);
      await nextTurn();
      assert.match(failure?.message ?? "", new RegExp(`: ${stage} timed out after 5000 ms$`));
      assert.equal(closes, 1);
      if (held) {
        assert.equal(continuedAtClose, true);
        await held;
      }
    } finally {
      stalled.reject(refused);
      await run;
    }
  });
}
