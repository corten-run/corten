import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { cellReader } from "./cell-records.mjs";
import { settings } from "./contract.mjs";
import { replayJSReplacement } from "./document-navigation.mjs";
import { openEvidence } from "./native-evidence.mjs";
import { OwnedDocker, run } from "./run.mjs";
import { validateSaved } from "./verify.mjs";

test("Next Pages proves document destruction without simulating retired events", {
  skip: process.env.CORTEN_NATIVE_NEXT !== "1" && "requires opt-in production Next Docker build and Chromium",
  timeout: 20 * 60_000,
}, async (t) => {
  const scratch = mkdtempSync(join(tmpdir(), "corten-next-native-"));
  t.after(() => rmSync(scratch, { recursive: true, force: true }));
  const keys = ["fixture-en-US-desktop-js", "api-fr-FR-mobile-no-js"];
  const folder = join(scratch, "next-proof");
  const wallTime = Date.now, record = OwnedDocker.prototype.record;
  let stepped = false;
  t.mock.method(Date, "now", () => wallTime() - (stepped ? 60_000 : 0));
  t.mock.method(OwnedDocker.prototype, "record", function (event) {
    const result = record.call(this, event);
    // Step after the participant opens, before either case opens its browser/DOM windows.
    if (event.event === "participant" && event.role === "application" && event.phase === "running") stepped = true;
    return result;
  });
  const summary = await run(["w1", "--build", "--out", folder, "--apps", "nextjs", "--cases", keys.join(",")]);
  assert.equal(stepped, true);
  assert.equal(summary.code.dirty, false);
  assert.equal(summary.builds.nextjs?.passed, true);
  assert.deepEqual(summary.cleanupFailures, []);
  const strict = JSON.parse(readFileSync(join(folder, "captures", "nextjs.json"), "utf8"));
  const read = cellReader(summary, openEvidence(folder));
  for (const key of keys) {
    const { outcome, evidence: e } = read(summary.cells.nextjs.find((cell) => cell.case === key), "nextjs");
    assert.equal(outcome, "captured", JSON.stringify({ key, failures: e.failures, gaps: e.gaps,
      resources: e.steps.map((row) => [row.action.kind, row.resources && Math.round(row.resources.at - row.dispatchStartedAt),
        row.resourcesAtDOM?.unattributed.timers, row.resources?.unattributed.timers]) }));
    assert.equal(e.architecture, "next-pages");
    const c = e.nativeCleanup;
    assert.equal(c.retired.owned, null);
    assert.equal(c.retired.probeAvailable, false);
    assert.equal(c.probe, null);
    assert.equal(c.dom ?? null, null);
    assert.equal(e.platformCleanupProof.terminalProbe.outcome, "context-not-found");
    const exported = strict.cases.find((cell) => cell.case === key);
    assert.equal(exported.outcome, "captured", exported.reason);
    assert.equal(exported.cleanup.kind, "platform-destruction");
    for (const name of ["dom", "detached", "afterProbe", "probe"]) assert.equal(exported.cleanup[name], null, name);
    if (key.endsWith("-no-js")) {
      assert.equal(e.documentNavigationProof.outcome, "proved");
      continue;
    }
    const profile = summary.effectivePlan.cases.find((p) => p.key === key);
    const proof = replayJSReplacement(e, profile, settings);
    assert.deepEqual(proof, e.jsDocumentNavigationProof);
    assert.equal(proof.cleanup, true);
    assert.deepEqual(proof.actions, profile.steps.slice(1).filter((row) => !row.input).map((row) => row.id));
    assert.deepEqual(proof.replacementDocumentResources, profile.steps.map((row) => row.id));
    const initial = e.steps[0];
    assert.ok(e.readiness.actionableObservedMs <= initial.resourcesAtDOM.at - initial.dispatchStartedAt,
      "Initial actionability must precede the cleanup-only resource checkpoint");
    const first = e.steps[0].resources;
    assert.ok(first.unattributedDetails.some((r) => r.documentTarget?.[2] === "connected-element"));
    for (const [name, change] of [
      ["altered identity", (raw) => { raw.steps[0].resources.unattributedDetails[0].documentTarget[0] += 10_000; }],
      ["unknown target", (raw) => { delete raw.steps[0].resources.unattributedDetails[0].documentTarget; }],
      ["ambiguous registration", (raw) => {
        const rows = raw.steps[0].resources.unattributedDetails;
        rows[1].documentTarget[0] = rows[0].documentTarget[0];
      }],
      ["active timer", (raw) => {
        raw.steps[0].resources.unattributed.timers++;
        raw.steps[0].resources.unattributedDetails.push({ kind: "timers", source: ["unknown clock"] });
      }],
      ["same-document retired root", (raw) => {
        raw.steps.find((row) => row.action.input).retired = { owned: { listeners: 1 } };
      }],
    ]) {
      const raw = structuredClone(e);
      change(raw);
      assert.equal(replayJSReplacement(raw, profile, settings).replacementDocumentResources, undefined, name);
    }
    for (const [name, change] of [
      ["missing destruction witness", (raw) => {
        raw.platformLifecycle.events = raw.platformLifecycle.events.filter((r) =>
          r.event !== "unique-context-read-probe" || r.realm !== c.before.realm);
      }],
      ["missing back-forward cache witness", (raw) => {
        raw.platformLifecycle.events = raw.platformLifecycle.events.filter((r) => r.event !== "browser-bfcache-policy");
      }],
      ["missing terminal Home digest", (raw) => {
        const j = raw.platformLifecycle;
        const boundary = j.events.find((r) => r.event === "Target.getTargets" && r.phase === "terminal");
        delete boundary.targets.find((r) => r.target === j.target.target).urlSha256;
      }],
      ["duplicate landing parser observation", (raw) => {
        const rows = raw.platformLifecycle.documents;
        rows.push(structuredClone(rows.find((r) => r.observer === c.landingResources.observer)));
      }],
    ]) {
      const raw = structuredClone(e);
      change(raw);
      assert.equal(replayJSReplacement(raw, profile, settings).outcome, "unknown", name);
    }
  }
  const saved = await validateSaved({ folder, round: "w1", commit: summary.code.commit });
  assert.deepEqual(saved.invalid, []);
  assert.equal(saved.selectedComplete, true, JSON.stringify(saved.cells.filter((cell) => cell.selected)));
  assert.equal(saved.qualificationPassed, false, "Two local cells cannot qualify the group");
  assert.deepEqual(saved.cells.filter((cell) => cell.selected).map((cell) => cell.disposition), ["qualified", "qualified"]);
});
