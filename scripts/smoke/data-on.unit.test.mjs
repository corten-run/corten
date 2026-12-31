// What the runtime refuses in a `data-on` attribute (crates/corten/js/on.js). What it reads is in
// crates/corten/src/script/wire.json, which scripts/checks/wire.mjs checks.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseOn } from "../../crates/corten/js/on.js";

test("an attribute that is not type:module.handler(..) says so", () => {
  for (const attr of ["click", "save()", "form.save()", "click:save()", "click:form.save", "click:form.save() save()"])
    assert.throws(() => parseOn(attr), /is not type:module\.handler/, attr);
});
