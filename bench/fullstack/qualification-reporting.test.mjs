import assert from "node:assert/strict";
import test from "node:test";
import { produceBoundedQualification, validateActiveQualification } from "../marketplace/feature-contract.mjs";
import { boundedQualificationProbes } from "../marketplace/qualification-fixture.mjs";

test("bounded qualification refuses unmeasured cells and other profiles", () => {
  const current = validateActiveQualification(produceBoundedQualification(boundedQualificationProbes("api"), "api"));
  assert.equal(current.eligible, true);
  assert.throws(() => validateActiveQualification({ ...current, profile: "marketplace-production/v1" }));
  assert.ok(current.unmeasured.includes("connectionCap"));
  assert.ok(current.unmeasured.includes("unfinishedHead"));
  assert.equal(Object.hasOwn(current.cells, "connectionCap"), false);
  assert.equal(Object.hasOwn(current.cells, "unfinishedHead"), false);
  assert.throws(() => validateActiveQualification({ ...current, probes: { ...current.probes, cap: {} } }), /unexpected or missing/);
});
