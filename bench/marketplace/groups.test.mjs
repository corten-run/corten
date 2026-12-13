import assert from "node:assert/strict";
import test from "node:test";
import { inventory, parseArgs } from "./run-contract.mjs";

test("load uses the complete localized group, while CI can check one adapter", () => {
  const args = ["w1", "--group", "localized-marketplace", "--build"];
  assert.deepEqual(parseArgs(args, inventory).apps, ["corten", "nextjs", "aspnet", "django", "topcoat", "leptos", "gin", "drogon"]);
  for (const flags of [["--group"], ["--group", "production"], ["--apps", "corten"], ["--passes", "1"], ["--passes", "5"],
    ["--part", "1/2"], ["--browser-rows"], ["--check-only", "--runtime-versions"]]) {
    assert.throws(() => parseArgs([...args, ...flags], inventory));
  }
  for (const flags of [[], ["--group"], ["--group", "production"], ["--apps", "corten"]]) {
    assert.throws(() => parseArgs(["w1", ...flags], inventory));
  }
  const check = parseArgs(["w1", "--apps", "gin", "--build", "--check-only"], inventory);
  assert.deepEqual(check.apps, ["gin"]);
  assert.ok(check.checkOnly && check.build);
});
