// Opt-in real Docker/PID/cgroup control, not a framework or benchmark qualification.
// Caller creates/owns/removes the fixture container and supplies its original full ID.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { setTimeout } from "node:timers/promises";
import { test } from "node:test";
import { liveRuntimeSources, runRuntimeProbe } from "../../live/parity.mjs";
import { verifyLiveRuntimeReceipt } from "../../live/runtime-observations.mjs";
import { nodeImage } from "../../json-api/contract.mjs";
import { captureBrowserParticipant, inspectBrowserParticipants, processIdentity, resolveParticipantExecutables } from "./host-lifetime.mjs";
import { participantExecutables } from "./participant-executables.mjs";

const enabled = process.platform === "linux" && process.env.BROWSER_PARTICIPANT_OS_TESTS === "1";
test("actual owned Docker participant has host-visible PID/start/cgroup and effective controls", {
  skip: !enabled && "requires explicit owned Linux Docker participant fixture", timeout: 15000,
}, async () => {
  const id = process.env.BROWSER_PARTICIPANT_ID;
  assert.match(id, /^[a-f0-9]{64}$/);
  if (process.env.BROWSER_PARTICIPANT_NAMESPACE === "mismatched") {
    assert.throws(() => captureBrowserParticipant(id), (error) =>
      error.code === "ENOENT" && /^\/proc\/[1-9]\d*\/(stat|cgroup|exe)$/.test(error.path ?? "")
      || error.code === "ERR_ASSERTION" && error.message.includes("Docker PID/cgroup namespace correspondence missing"));
    console.log("Actual private-PID namespace mismatch rejected; no OS qualification");
    return;
  }
  const records = [], executables = new Map(), pending = participantExecutables();
  let proof, hashMs, observedRuntime, beforeProbe;
  try {
    // Bracket the bounded version command with identity observations, but
    // keep it out of the separate one-second cadence proof.
    beforeProbe = captureBrowserParticipant(id, executables, pending);
    const identity = { imageId: beforeProbe.container.imageId, containerId: id };
    const sourceBytes = (path) => readFileSync(new URL("../../../" + path, import.meta.url));
    const sources = Object.fromEntries(liveRuntimeSources.map((path) => [path,
      createHash("sha256").update(sourceBytes(path)).digest("hex")]));
    const plan = { group: "live-delivery", round: "kernel-control", commit: "a".repeat(40), runtimeObservationSources: sources };
    const receipt = { schema: "native-live-runtime-observations/v1", group: plan.group, round: plan.round, commit: plan.commit, sources,
      apps: { express: runRuntimeProbe("express", identity, { entry: sourceBytes(liveRuntimeSources[0]), sources }) } };
    observedRuntime = verifyLiveRuntimeReceipt(receipt, plan, new Map([["express", identity]])).express;
    assert.deepEqual(observedRuntime.observation, { status: "observed", engine: "node",
      version: /^node:([\d.]+)-/.exec(nodeImage)[1], imageId: identity.imageId });
    for (let i = 0; i < 3; i++) {
      const row = captureBrowserParticipant(id, executables, pending);
      records.push(row);
      await setTimeout(100);
    }
    const before = Date.now(); proof = pending.finish(); hashMs = Date.now() - before;
  } finally { pending.close(); }
  for (const r of records) if (r.kernel)
    r.kernel.processes = r.kernel.processes.map((p) => resolveParticipantExecutables(p, proof));
  const first = records[0], last = records.at(-1);
  assert.ok(records.every((r) => r.kernel));
  assert.equal(first.container.imageId, beforeProbe.container.imageId);
  assert.equal(first.container.state.StartedAt, beforeProbe.container.state.StartedAt);
  assert.deepEqual(processIdentity(first.kernel.stat), processIdentity(beforeProbe.kernel.stat));
  assert.equal(last.container.imageId, observedRuntime.imageId);
  assert.equal(last.container.state.StartedAt, first.container.state.StartedAt);
  assert.deepEqual(processIdentity(last.kernel.stat), processIdentity(first.kernel.stat));
  const p = { id, imageId: first.container.imageId, role: "application", app: "fixture", case: "kernel-control",
    window: { startedAt: first.endedAt, endedAt: last.startedAt }, terminal: { id, imageId: first.container.imageId,
      restartCount: last.container.restartCount, state: structuredClone(last.container.state),
      limits: { NanoCpus: 1e9, Memory: 2 ** 30, CpusetCpus: "" } } };
  const subject = { schema: "native-browser-host-subject/v2", executionWindow: { startedAt: first.startedAt, endedAt: last.endedAt }, participants: [p] };
  const observation = { context: { bootId: first.kernel.bootId, dockerBaseline: [] },
    samples: records.map((r) => ({ at: r.kernel.at, docker: { inventory: [id], participants: [r], gaps: [] } })) };
  const verified = inspectBrowserParticipants(subject, observation);
  console.log(JSON.stringify({ observations: records.map((r) => ({ duration: r.endedAt - r.startedAt, at: r.kernel.at,
    ancestors: r.kernel.ancestors.map((g) => ({ path: g.path,
      controls: Object.fromEntries(["cpu.max", "cpuset.cpus.effective", "memory.max"].map((k) => [k, g.files[k]])) })) })),
    postSampleHashMs: hashMs, resourceReplay: verified ? "verified" : "blocked" }));
  assert.equal(verified, true);
  const crossedPid = structuredClone(subject); crossedPid.participants[0].terminal.state.Pid++;
  assert.throws(() => inspectBrowserParticipants(crossedPid, observation));
  assert.equal(inspectBrowserParticipants({ ...subject, participants: [] }, observation), false);
  const unknown = structuredClone(observation); unknown.samples[1].docker.inventory.push("0".repeat(64));
  assert.equal(inspectBrowserParticipants(subject, unknown), false);
  const root = last.kernel.groups.find((g) => g.path === last.kernel.cgroup.trim().slice(3));
  console.log(JSON.stringify({ participant: id, ...processIdentity(first.kernel.stat), cgroup: first.kernel.cgroup.trim(),
    bootId: first.kernel.bootId, samples: records.length,
    controls: Object.fromEntries(["cpu.max", "cpuset.cpus.effective", "memory.max"].map((k) => [k, root.files[k].trim()])),
    resourceReplay: "verified", scope: "actual fixture participant only; not native browser qualification" }));
});
