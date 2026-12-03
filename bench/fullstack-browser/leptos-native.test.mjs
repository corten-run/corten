import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { cellReader } from "./cell-records.mjs";
import { openEvidence } from "./native-evidence.mjs";
import { leptosWriteEndpoint } from "./navigation.mjs";
import { run } from "./run.mjs";
import { validateSaved } from "./verify.mjs";

test("the real hydrated Leptos writes pass capture and saved replay", {
  skip: process.env.CORTEN_NATIVE_LEPTOS !== "1" && "requires opt-in production Leptos Docker build and Chromium",
  timeout: 20 * 60_000,
}, async (t) => {
  const scratch = mkdtempSync(join(tmpdir(), "corten-leptos-native-"));
  t.after(() => rmSync(scratch, { recursive: true, force: true }));
  const cases = ["fixture-en-US-desktop-js", "api-fr-FR-mobile-js"];
  const folder = join(scratch, "leptos-proof");
  const summary = await run(["w1", "--build", "--out", folder, "--apps", "leptos", "--cases", cases.join(",")]);
  assert.equal(summary.code.dirty, false);
  assert.equal(summary.builds.leptos?.passed, true, "Native Leptos image did not build");
  assert.deepEqual(summary.cleanupFailures, []);
  const saved = await validateSaved({ folder, round: "w1", commit: summary.code.commit });
  assert.deepEqual(saved.invalid, []);
  assert.equal(saved.intrinsic.valid, true);
  assert.equal(saved.selectedComplete, true);
  assert.equal(saved.cleanupComplete, true);
  assert.equal(saved.qualificationPassed, false);
  assert.deepEqual(saved.cells.filter((c) => c.selected).map((c) => [c.app, c.case, c.disposition]).sort(),
    cases.map((key) => ["leptos", key, "qualified"]).sort());
  const read = cellReader(summary, openEvidence(folder));
  for (const key of cases) {
    const cell = summary.cells.leptos.find((c) => c.case === key);
    const e = read(cell, "leptos").evidence;
    assert.equal(e.nativeCleanup?.outcome, "observed", `Native Leptos Home cleanup failed for ${key}`);
    assert.equal(e.functionalChecksPassed, true, `Native Leptos functional checks failed for ${key}: ${JSON.stringify(e.failures)}`);
    assert.deepEqual(e.mutationProbes.attempts.slice(3).map(({ kind, path, status }) => [kind, path, status]), [
      ["leptos-action-cross-site-origin", "/api/marketplace-alert", 403],
      ["leptos-action-cross-site-fetch-metadata", "/api/marketplace-alert", 403],
    ]);
    assert.deepEqual(e.mutationProbes.failures, []);
    const rows = e.steps.filter((r) => r.action.input);
    assert.deepEqual(rows.map((r) => r.action.kind), ["accepted-write", "invalid-email", "invalid-price"]);
    for (const row of rows) {
      const posts = row.requests.filter((r) => r.method === "POST");
      assert.equal(posts.length, 1);
      assert.equal(row.leptosSubmit?.formNode, row.formBefore.enhancement?.formNode);
      assert.equal(leptosWriteEndpoint(row, posts[0], row.action, e), "/api/marketplace-alert");
      // The following readback uses Playwright's request context, not the page.
      const [dom, after] = [row.resourcesAtDOM, row.resources];
      assert.equal(dom.scope, after.scope);
      const listeners = (sample) => sample.scopes.find((entry) => entry.scope === sample.scope).owned.listeners;
      assert.equal(listeners(dom), listeners(after), "The harness submit listener reached the app's DOM resource count");
      assert.equal(dom.unattributed.listeners, after.unattributed.listeners, "The harness submit listener reached the unattributed DOM resource count");
    }
    for (const kind of ["glue", "wasm"])
      assert.ok(e.platformLifecycle.events.some((r) => r.event === "leptos-asset-script" && r.kind === kind && r.code?.bytes > 0),
        `No parsed ${kind} bytes observed for ${key}`);
  }
});
