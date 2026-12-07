import assert from "node:assert/strict";
import test from "node:test";
import { collectMixedRuntimeReceipt, verifyMixedRuntimeReceipt } from "./runtime-observations.mjs";

const commit = "a".repeat(40);
const imageId = "sha256:" + "b".repeat(64);
const otherImageId = "sha256:" + "c".repeat(64);

function round() {
  const built = { id: imageId, buildCommit: commit, buildDirty: "false" };
  return {
    schema: "mixed-native-run/v1", group: "mixed-production", round: "w7",
    inventory: ["django", "fastapi", "corten", "spring"],
    options: { build: true, apps: ["django", "fastapi", "corten"] },
    provenance: { commit, dirty: "", nativeSource: { kind: "git-archive", commit, dirty: false } },
    apps: {
      django: { selected: true, image: built },
      fastapi: { selected: true },
      corten: { selected: true, image: { ...built, id: otherImageId } },
      spring: { selected: false },
    },
  };
}

test("Mixed observations probe only the selected, bound runtime image", async () => {
  const summary = round(), calls = [];
  const receipt = await collectMixedRuntimeReceipt(summary, (app, probe) => {
    calls.push([app, probe]);
    return "Python 3.15.2";
  });
  assert.deepEqual(calls, [["django", { image: imageId, argv: ["python", "--version"], timeout: 10_000, maxStdoutBytes: 4096 }]]);
  assert.deepEqual(receipt, {
    schema: "mixed-native-runtime-observations/v1", group: "mixed-production", round: "w7", commit,
    apps: {
      django: { imageId, observation: { status: "observed", imageId, engine: "python", version: "3.15.2" } },
      fastapi: { imageId: null, observation: { status: "unavailable", reason: "unbound-image" } },
      corten: { imageId: otherImageId, observation: { status: "unavailable", reason: "no-runtime-probe" } },
    },
  });
  assert.deepEqual(verifyMixedRuntimeReceipt(receipt, summary), receipt.apps);
});

test("Mixed observations do not persist unrecognized command output", async () => {
  const receipt = await collectMixedRuntimeReceipt(round(), () => "Python 3.15.2\nprivate output");
  assert.deepEqual(receipt.apps.django.observation, { status: "unavailable", reason: "unrecognized-version" });
  assert.ok(!JSON.stringify(receipt).includes("private output"));
});

test("Mixed capture validates the full selection and build binding before the first probe", async () => {
  for (const mutate of [
    s => { s.provenance.dirty = " M runner"; },
    s => { s.provenance.nativeSource.commit = "d".repeat(40); },
    s => { s.options.build = false; },
    s => { s.options.apps.push("django"); },
    s => { s.apps.spring.selected = true; },
    s => { s.apps.corten.image.buildDirty = "true"; },
    s => { s.apps.corten.image.buildCommit = "d".repeat(40); },
    s => { s.apps.corten.image.id = "corten:mutable"; },
  ]) {
    const summary = round();
    mutate(summary);
    let calls = 0;
    await assert.rejects(collectMixedRuntimeReceipt(summary, () => { calls++; }), /Mixed runtime observation/);
    assert.equal(calls, 0);
  }
});

test("Mixed replay refuses transplanted, unbound or non-normalized observations", async () => {
  const summary = round();
  const receipt = await collectMixedRuntimeReceipt(summary, () => "Python 3.15.2");
  for (const mutate of [
    r => { r.round = "w8"; },
    r => { r.commit = "d".repeat(40); },
    r => { r.apps.spring = r.apps.django; },
    r => { delete r.apps.corten; },
    r => { r.apps.django.imageId = otherImageId; },
    r => { r.apps.django.observation.imageId = otherImageId; },
    r => { r.apps.django.observation.raw = "private output"; },
    r => { r.apps.django.observation.engine = "ruby"; },
    r => { r.apps.fastapi.observation = { status: "observed", imageId: null, engine: "python", version: "3.15.2" }; },
    r => { r.apps.fastapi.observation.reason = "probe-failed"; },
  ]) {
    const changed = structuredClone(receipt);
    mutate(changed);
    assert.throws(() => verifyMixedRuntimeReceipt(changed, summary), /Mixed runtime observation/);
  }
});
