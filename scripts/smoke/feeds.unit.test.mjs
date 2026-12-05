import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { feedRecovery } from "./feeds.mjs";

const never = () => new Promise(() => {});
const snapshot = "**/feed/refused";
const live = `${snapshot}/live*`;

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

test("feed recovery stops a pending subscription and attempts both route removals even when one stalls", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const diagnostics = [];
  t.mock.method(console, "error", (...args) => diagnostics.push(args));
  const matches = new Map();
  const calls = [];
  const page = {
    async route(match, handler) { matches.set(match, handler); },
    unroute(match, handler) {
      assert.equal(handler, matches.get(match));
      calls.push(match);
      if (match === live) return never();
      matches.delete(match);
      return Promise.resolve();
    },
    evaluate(_, name) {
      assert.equal(name, "refused");
      if (!calls.length) { calls.push("start"); return never(); }
      calls.push("stop");
      return Promise.resolve("");
    },
    async close() { assert.fail("the case does not own the shared page"); },
  };
  const result = feedRecovery(page, [], { value: false }).then(() => "resolved", (error) => error.message);
  await nextTurn();
  assert.deepEqual(calls, ["start"]);
  t.mock.timers.tick(5000);
  await nextTurn();
  assert.deepEqual(calls, ["start", "stop", live]);
  t.mock.timers.tick(5000);
  assert.equal(await Promise.race([result, nextTurn("still pending")]), "feed refused: start subscription timed out after 5000 ms");
  assert.deepEqual(calls, ["start", "stop", live, snapshot]);
  assert.deepEqual([...matches.keys()], [live]); // The unacknowledged removal is not claimed as success.
  assert.equal(diagnostics.length, 1);
  assert.equal(diagnostics[0][1].message, "feed refused live: remove route timed out after 5000 ms");
});
