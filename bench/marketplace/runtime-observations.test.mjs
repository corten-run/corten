import assert from "node:assert/strict";
import test from "node:test";
import { runtimeObservationsSchema, verifyRuntimeObservations } from "./runtime-observations.mjs";

const id = (digit) => `sha256:${digit.repeat(64)}`;
const at = (second) => `2026-12-04T00:00:0${second}.000Z`;
const commit = "a".repeat(40), runId = "marketplace-r84-bbbbbbbbbb";
const summary = { commit, runId, options: { apps: ["nextjs", "corten"] }, apps: {
  nextjs: { imageId: id("1") }, corten: { imageId: id("2") },
} };
const window = { lastRunEnd: at(1), cleanupStart: at(5) };
const fixture = { schema: runtimeObservationsSchema, commit, runId, startedAt: at(2), finishedAt: at(4), apps: {
  nextjs: { imageId: id("1"), observation: { status: "observed", imageId: id("1"), engine: "node", version: "26.13.1" } },
  corten: { imageId: id("2"), observation: { status: "unavailable", reason: "no-runtime-probe" } },
} };
const verify = (row, bounds = window) => verifyRuntimeObservations(row, summary, bounds);

test("binds normalized installed versions and unavailable rows to the round and exact images", () => {
  assert.deepEqual(verify(fixture), fixture.apps);
  const unavailable = structuredClone(fixture);
  unavailable.apps.nextjs.observation = { status: "unavailable", reason: "probe-deadline" };
  assert.deepEqual(verify(unavailable), unavailable.apps);
});

test("refuses an unbound receipt, image, or inventory without echoing stored values", () => {
  const canary = "RuntimePrivateCanary";
  for (const change of [
    row => { row.schema = canary; },
    row => { row.commit = canary; },
    row => { row.runId = canary; },
    row => { row.apps[canary] = {}; },
    row => { delete row.apps.corten; },
    row => { row.apps.nextjs.imageId = id("3"); },
    row => { row.apps.nextjs.observation.imageId = id("3"); },
    row => { row.apps.nextjs.observation.version = canary; },
    row => { row.apps.nextjs.observation.raw = canary; },
    row => { row.apps.corten.observation = { ...fixture.apps.nextjs.observation, imageId: id("2") }; },
  ]) {
    const row = structuredClone(fixture); change(row);
    assert.throws(() => verify(row), error => error.code === "ERR_ASSERTION" && !error.message.includes(canary));
  }
});

test("requires canonical observation times between the last load and final cleanup", () => {
  assert.deepEqual(verify({ ...fixture, startedAt: at(1), finishedAt: at(5) }), fixture.apps);
  for (const change of [
    { startedAt: at(0) }, { startedAt: at(5) }, { finishedAt: at(6) },
    { startedAt: [at(2)] }, { finishedAt: "2026-12-04T00:00:04Z" },
  ]) assert.throws(() => verify({ ...fixture, ...change }), /must follow load and precede final cleanup/);
  assert.throws(() => verify(fixture, { ...window, lastRunEnd: null }), /must follow load and precede final cleanup/);
});
