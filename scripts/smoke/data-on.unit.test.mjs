// What the runtime reads from a `data-on` attribute (crates/corten/js/on.js) that no case in
// crates/corten/src/script/wire.json has: scripts/wire.mjs checks those.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseOn } from "../../crates/corten/js/on.js";

/** @param {string} attr */
const args = (attr) => parseOn(attr)[0].args;

test("a handler with no arguments has none", () => {
  assert.deepEqual(parseOn("click:dialog.close()"), [{ type: "click", module: "dialog", name: "close", args: [], home: null }]);
});

test("a parent's call ends at its own component, with another call after it", () => {
  const calls = parseOn("click:form.save(@row)/form change:item.touch()");
  assert.deepEqual(calls.map((c) => [c.type, c.module, c.name, c.home]), [
    ["click", "form", "save", "form"],
    ["change", "item", "touch", null],
  ]);
});

test("an empty JSON object is a value, not a group of arguments", () => {
  assert.deepEqual(args("click:shared.log({})"), [{ kind: "v", value: {} }]);
});

test("a group's value may hold a colon", () => {
  assert.deepEqual(args('click:shared.log({at:"12:30",row:*row})'), [
    { kind: "{", fields: [["at", { kind: "v", value: "12:30" }], ["row", { kind: "*", owner: null, name: "row" }]] },
  ]);
});

test("an attribute that is not type:module.handler(..) says so", () => {
  for (const attr of ["click", "save()", "form.save()", "click:save()", "click:form.save", "click:form.save() save()"])
    assert.throws(() => parseOn(attr), /is not type:module\.handler/, attr);
});
