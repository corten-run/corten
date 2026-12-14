import assert from "node:assert/strict";
import { test } from "node:test";
import { spread } from "./passes.mjs";

test("the passes' median is one a pass measured, with their range", () => {
  assert.deepEqual(spread([30, 10, 20]), { median: 20, min: 10, max: 30 });
  assert.deepEqual(spread([40, 10, 20, 30]), { median: 20, min: 10, max: 40 }, "the lower middle of an even count");
  assert.deepEqual(spread([null, 5, undefined, NaN]), { median: 5, min: 5, max: 5 });
  assert.equal(spread([null]), null);
});
