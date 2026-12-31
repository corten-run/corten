import assert from "node:assert/strict";
import test from "node:test";
import { mismatches } from "../package-versions.mjs";

const pkg = (name, dependencies, publish = null, version = "0.4.1") => ({ name, dependencies, publish, version });
const dep = (req) => ({ name: "corten-run", req, rename: "corten" });
const core = pkg("corten-run", [{ name: "serde", req: "^1.0" }]);

test("published workspace siblings use exact versions, including renamed dependencies", () => {
  const example = pkg("site", [dep("*")], []);
  assert.deepEqual(mismatches({ packages: [core, pkg("corten-ui", [dep("=0.4.1")]), example] }), []);
  assert.deepEqual(mismatches({ packages: [core, pkg("corten-ui", [dep("^0.4.1"), dep("=0.4.0")]), example] }), [
    "corten-ui requires corten-run ^0.4.1; expected =0.4.1",
    "corten-ui requires corten-run =0.4.0; expected =0.4.1",
  ]);
  assert.throws(() => mismatches({ packages: [example] }), /no publishable workspace packages/);
});
