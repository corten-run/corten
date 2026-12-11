import assert from "node:assert/strict";
import test from "node:test";
import { apps } from "./contract.mjs";
import { cohorts, groupApps, groupNames, scheduledGroup } from "./groups.mjs";
import { inventory, parseArgs } from "./run-contract.mjs";

test("popular and performance candidates form one deduplicated production run, without an axum anchor", () => {
  assert.deepEqual(groupApps("production"), [...new Set(["corten", ...Object.values(cohorts).flat()])]);
  assert.deepEqual(groupApps("production-qualify"), [...apps]);
  for (const group of groupNames) {
    const selected = groupApps(group);
    assert.equal(new Set(selected).size, selected.length);
    assert.ok(selected.includes("corten"));
    if (group !== "production-qualify") { assert.ok(selected.length < apps.length); assert.ok(!selected.includes("axum-maud")); }
  }
  assert.deepEqual(groupApps("localized-marketplace"), ["corten", "nextjs", "aspnet", "django", "topcoat", "leptos", "gin", "drogon"]);
  assert.ok([20, 21, 22, 23].every((n) => scheduledGroup(`r${n}`) === "production"));
  assert.throws(() => groupApps("best"));
});
test("official groups are exact, never arbitrary adapter filters", () => {
  for (const group of groupNames) {
    assert.deepEqual(parseArgs(["r20", "--group", group], inventory).apps, groupApps(group));
    assert.throws(() => parseArgs(["r20", "--group", group, "--apps", "corten"], inventory));
  }
  for (const flags of [["--group"], ["--group", "native", "--group", "full"], ["--group", "absent"]]) {
    assert.throws(() => parseArgs(["r20", ...flags], inventory));
  }
});
