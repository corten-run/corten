import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { nightly } from "../marketplace/droplet-contract.mjs";
import { groupDescriptor } from "../catalog/group.mjs";
import { descriptor as jsonDescriptor } from "../json-api/contract.mjs";
import { groupNames } from "./registry.mjs";
import { selection } from "./cloud-contract.mjs";
import { documentedCoverage } from "./docs.mjs";
import { coverage } from "./evidence.mjs";
import { plan } from "./plan.mjs";
import { deploymentPlan } from "./deployments.mjs";
import { runnerFor } from "./run.mjs";

test("planning discovers current official options, but never fabricates ready evidence", () => {
  for (const name of groupNames) {
    const p = plan(name);
    assert.ok(p.coverage.cells.every((c) => c.parity === "not-run" && c.measurement === "not-run"));
    assert.deepEqual(p.deploymentIntent, deploymentPlan(name));
    assert.equal(p.deploymentIntent.execution, "plan-only; not execution authorization or certification");
    if (name === "localized-marketplace") assert.deepEqual(p.execution.options, nightly);
    else if (name === "catalog-page") {
      assert.equal(p.execution.runner, "bench/catalog/run.mjs");
      assert.deepEqual(p.execution.descriptor, groupDescriptor(name));
      assert.equal(p.execution.status, "requires-exact-image-page-and-json-browser-gates");
      assert.equal(p.execution.cloud.runner, "bench/catalog/droplet.mjs");
      assert.equal(p.execution.cloud.hostContract, "bench/catalog/droplet-contract.mjs");
      assert.equal(p.execution.groupedFleet.runner, "bench/workloads/fleet.mjs");
      assert.equal(p.execution.groupedFleet.hostContract, "bench/workloads/cloud-contract.mjs");
      assert.deepEqual(p.execution.groupedFleet.host, { size: "c-16", region: "sfo2", image: "ubuntu-24-04-x64" });
      assert.equal(p.execution.groupedFleet.loadLayout, "c16-generator-v1");
      assert.deepEqual(Object.fromEntries(Object.entries(p.execution.groupedFleet.cpus).map(([role, { quota, cpuset }]) => [role, [quota, cpuset]])),
        { app: [1, "1"], api: [2, "2-3"], load: [12, "4-15"] });
      assert.doesNotMatch(p.execution.cloud.settings, /grouped host/);
      assert.equal(p.execution.cloud.group, name);
      assert.equal(p.execution.cloud.status, "explicit-merged-commit-independent-state-root-native-gates-required");
    }
    else if (name === "json-api") {
      assert.equal(p.execution.runner, "bench/json-api/run.mjs");
      assert.deepEqual(p.execution.descriptor, jsonDescriptor());
      assert.equal(p.execution.status, "requires-exact-image-json-gates-and-independent-native-source-audits");
      assert.match(p.execution.cloud, /native runner does not launch or collect droplets/);
    } else {
      assert.equal(p.execution.status, "native-apparatus-requires-complete-qualification");
      assert.equal(p.execution.runner, runnerFor(name).entry);
      assert.ok(readFileSync(new URL(`../../${p.execution.runner}`, import.meta.url), "utf8").length > 0);
      assert.match(p.execution.cloud, /native runner does not launch or collect droplets/);
    }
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

test("each group supported by the fleet points to it without promising availability or qualification", () => {
  const plans = selection().groups.map(({ group, apps }) => ({ group, apps, p: JSON.parse(JSON.stringify(plan(group))) }));
  assert.deepEqual(plans.filter(({ p }) => !p.execution.groupedFleet).map(({ group }) => group), [],
    "fleet groups missing from the read-only plans");
  for (const { group, apps, p } of plans) {
    const { groupedFleet, cloud } = p.execution;
    assert.deepEqual(p.selected, apps, group);
    assert.equal(groupedFleet?.runner, "bench/workloads/fleet.mjs", group);
    assert.equal(groupedFleet.hostContract, "bench/workloads/cloud-contract.mjs");
    assert.equal(groupedFleet.runbook, "bench/workloads/CLOUD.md");
    assert.equal(groupedFleet.status, "plan-only; saved placement, approval and native qualification required");
    if (group !== "catalog-page") {
      for (const key of ["host", "loadLayout", "cpus"]) assert.ok(!Object.hasOwn(groupedFleet, key), `${group} ${key}`);
      assert.doesNotMatch(cloud ?? "", /not-integrated/);
    }
    assert.ok(p.coverage.cells.every(({ measurement }) => measurement === "not-run"));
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
