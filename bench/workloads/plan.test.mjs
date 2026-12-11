import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { groupDescriptor } from "../catalog/group.mjs";
import { descriptor as jsonDescriptor } from "../json-api/contract.mjs";
import { groupNames } from "./registry.mjs";
import { documentedCoverage } from "./docs.mjs";
import { coverage } from "./evidence.mjs";
import { plan } from "./plan.mjs";
import { deploymentPlan } from "./deployments.mjs";
import { runnerFor } from "./registry.mjs";

test("planning discovers current official options, but never fabricates ready evidence", () => {
  for (const name of groupNames) {
    const p = plan(name);
    assert.ok(p.coverage.cells.every((c) => c.parity === "not-run" && c.measurement === "not-run"));
    assert.deepEqual(p.deploymentIntent, deploymentPlan(name));
    assert.equal(p.deploymentIntent.execution, "plan-only; not execution authorization or certification");
    assert.equal(p.execution.runner, runnerFor(name).entry);
    assert.deepEqual(p.execution.args, runnerFor(name).selection);
    assert.ok(readFileSync(new URL(`../../${p.execution.runner}`, import.meta.url), "utf8").length > 0);
    assert.deepEqual(p.execution.remote, { runner: "bench/remote.mjs", guide: "bench/REMOTE.md" });
    if (name === "catalog-page") assert.deepEqual(p.execution.descriptor, groupDescriptor(name));
    if (name === "json-api") assert.deepEqual(p.execution.descriptor, jsonDescriptor());
  }
});
test("documented group and retained evidence matrices are generated from the registry", () => {
  const doc = readFileSync(new URL("README.md", import.meta.url), "utf8");
  assert.equal(doc, documentedCoverage(doc), "run node bench/workloads/docs.mjs");
});

test("planning does not give supplied evidence a new workload contract", () => {
  const name = "live-delivery";
  const [cell] = coverage(name).cells;
  const measured = { ...cell, implementation: "implemented", parity: "passed", measurement: "complete",
    reason: "Reported by the supplied ledger", artifact: "native.json", metrics: { rps: 1 } };
  const ledger = { ...coverage(name, [measured]), readyForLoad: true };
  assert.throws(() => plan(name, ledger.cells), /versioned coverage ledger/);
  assert.throws(() => plan(name, null), /versioned coverage ledger/);
  for (const mismatch of [
    { schema: "benchmark-group-coverage/v0" }, { registry: "old-registry" }, { group: "recoverable-live" },
    { contractSha256: "0".repeat(64) }, { apps: ledger.apps.slice(0, -1) }, { cases: [] },
  ]) {
    assert.throws(() => plan(name, { ...ledger, ...mismatch }), /does not match the current group contract/);
  }
  const failed = { ...cell, implementation: "implemented", parity: "failed", reason: "Retained failure" };
  const failedLedger = coverage(name, [failed]);
  assert.equal(plan(name, failedLedger).coverage.cells[0].parity, "failed");
  assert.throws(() => plan(name, { ...failedLedger, cells: failedLedger.cells.slice(1) }), /every adapter\/case/);
  assert.throws(() => plan(name, { ...ledger, cells: [] }), /every adapter\/case/);
  assert.throws(() => plan(name, { ...failedLedger, cells: [failedLedger.cells[1], ...failedLedger.cells.slice(1)] }), /duplicate coverage cell/);
  assert.throws(() => plan(name, { ...ledger, cells: [{ ...measured, parity: "failed" }, ...ledger.cells.slice(1)] }), /unequal work/);
  const supplied = plan(name, ledger);
  assert.equal(supplied.coverageSource, "supplied-ledger-not-replayed");
  assert.deepEqual(supplied.coverage, coverage(name, [measured]));
  assert.ok(!Object.hasOwn(supplied.coverage, "readyForLoad"));
  assert.ok(!Object.hasOwn(plan(name), "coverageSource"));
});

test("planning keeps coverage fields, not extra verdicts from supplied cells", () => {
  const name = "live-delivery";
  const [cell] = coverage(name).cells;
  const measured = { ...cell, implementation: "implemented", parity: "passed", measurement: "complete",
    artifact: "native.json", measurementArtifact: "measurements.json", metrics: { rps: 1 } };
  const extra = { readyForLoad: true, qualification: { verified: true }, provenance: { commit: "unknown" } };
  const ledger = coverage(name, [{ ...measured, ...extra }]);
  assert.deepEqual(plan(name, ledger).coverage.cells[0], measured);
  for (const field of ["artifact", "measurementArtifact"]) {
    const bad = { ...ledger, cells: [{ ...measured, measurement: "failed", metrics: undefined, [field]: extra }, ...ledger.cells.slice(1)] };
    assert.throws(() => plan(name, bad), /artifact references must be strings/);
  }
});

test("planning lists standalone reload and repeat-mount probes separately from group evidence", () => {
  for (const name of groupNames) {
    const p = JSON.parse(JSON.stringify(plan(name)));
    assert.deepEqual(p.standaloneDiagnostics, [
      { id: "paired-save-to-reload", entry: "bench/fullstack/paired-reload.mjs", apps: ["corten", "nextjs"] },
      { id: "client-heavy-repeat-mount", entry: "bench/client-heavy/retention.mjs", apps: ["corten", "react", "vue", "solid", "svelte", "remix"] },
    ]);
    for (const { entry } of p.standaloneDiagnostics) {
      assert.ok(readFileSync(new URL(`../../${entry}`, import.meta.url), "utf8").length > 0, entry);
    }
    assert.match(p.retainedFamiliesNote, /retainedFamilies and deploymentIntent\.retainedFamilies preserve historical wording/);
    assert.match(p.retainedFamiliesNote, /No grouped save-to-reload harness is implemented/);
    assert.match(p.retainedFamiliesNote, /Standalone diagnostics do not supply group evidence/);
    assert.deepEqual(p.retainedFamilies, p.deploymentIntent.retainedFamilies);
    assert.equal(p.retainedFamilies.find(({ id }) => id === "save-to-reload").status, "not-implemented");
    assert.ok(!p.retainedFamilies.some(({ id }) => p.standaloneDiagnostics.some((diagnostic) => diagnostic.id === id)));
  }
});
