import assert from "node:assert/strict";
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
