import assert from "node:assert/strict";
import test from "node:test";
import { createHash } from "node:crypto";
import { browserJourney, verifyArtifact } from "./parity.mjs";
import { settingsFor, workloadFor } from "./native.mjs";
import { validateLiveCapture } from "../workloads/live.mjs";
import { artifact } from "./fixtures.mjs";

const verify = (a) => verifyArtifact(a, { app: a.app, group: a.group, scenario: a.scenario });

for (const scenario of ["normal", "disconnect", "missed-updates", "gap"]) test(`reject duplicated single negative control in Corten ${scenario}`, async () => {
  const a = artifact("corten", scenario);
  a.controls = Array.from({ length: 4 }, () => structuredClone(a.controls[0]));
  assert.throws(() => verify(a), /negative native publication control/);
});

test("source identity cannot be the hash of an empty inventory", async () => {
  const a = artifact();
  a.provenance.sourceHashes = {};
  a.provenance.sourceSha256 = a.provenance.imageSourceSha256 = createHash("sha256").update("{}").digest("hex");
  for (const k of ["containerId", "processTopology", "processInventory"]) delete a.provenance[k];
  assert.throws(() => verify(a), /identity|provenance/);
});

test("disconnect cannot be relabeled as the three-write missed-updates scenario", async () => {
  const a = artifact("aspnet", "disconnect");
  a.scenario = a.settings.scenario = "missed-updates";
  a.summary = validateLiveCapture(a.workload, a.capture, a.settings);
  assert.throws(() => verify(a), /scenario/);
});

test("expired native resume cannot be relabeled accepted", async () => {
  const a = artifact("aspnet", "expired-cursor");
  a.capture.records.find((r) => r.kind === "resume").status = "accepted";
  a.scenario = a.settings.scenario = "missed-updates";
  a.summary = validateLiveCapture(a.workload, a.capture, a.settings);
  assert.throws(() => verify(a), /scenario/);
});

test("newPage rejection closes the context rather than leaving its deadline alive", async () => {
  let closed = 0;
  const context = { newPage: async () => { throw new Error("newPage rejected"); }, close: async () => { closed++; } };
  await assert.rejects(browserJourney({ newContext: async () => context }, "http://local", workloadFor(), settingsFor("recoverable-live", "normal")), /newPage rejected/);
  assert.equal(closed, 1);
});

for (const field of ["containerId", "processTopology", "processInventory"]) test(`native ${field} provenance is mandatory`, async () => {
  const a = artifact();
  delete a.provenance[field];
  assert.throws(() => verify(a), /identity|provenance/);
});

test("CDP initialization rejection closes its context", async () => {
  let closed = 0;
  const context = { newPage: async () => ({ setDefaultTimeout() {}, evaluate: async () => [], content: async () => "" }), close: async () => { closed++; },
    newCDPSession: async () => { throw new Error("CDP rejected"); } };
  await assert.rejects(browserJourney({ newContext: async () => context }, "http://local", workloadFor(), settingsFor("recoverable-live", "normal")), /CDP rejected/);
  assert.equal(closed, 1);
});
