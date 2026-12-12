import assert from "node:assert/strict";
import { test } from "node:test";
import { browserDockerGateEnv } from "../fullstack-browser/docker-gate.mjs";
import { removeOwnedLiveContainer, runLiveAdapters } from "./parity.mjs";

test("cleanup checks the original full container ID and ownership before removing", () => {
  const id = "a".repeat(64), labels = { "agent.owner": "codex", "agent.task": "bench-parity-live" };
  for (const [info, remove] of [
    [{ Id: id, Config: { Labels: labels } }, true],
    [{ Id: "b".repeat(64), Config: { Labels: labels } }, false],
    [{ Id: id, Config: { Labels: { ...labels, "agent.owner": "other" } } }, false],
  ]) {
    const calls = [], docker = (args) => { calls.push(args); return JSON.stringify([info]); };
    if (remove) removeOwnedLiveContainer(docker, id);
    else assert.throws(() => removeOwnedLiveContainer(docker, id));
    assert.deepEqual(calls, [["inspect", id], ...(remove ? [["rm", "-f", "-v", id]] : [])]);
  }
  assert.throws(() => removeOwnedLiveContainer(() => assert.fail("names must not reach Docker"), "parity-live-label"));
});

test("only an isolated native-feed measurement can consume an inherited Docker gate", async (t) => {
  const old = process.env[browserDockerGateEnv];
  process.env[browserDockerGateEnv] = "";
  t.after(() => { if (old === undefined) delete process.env[browserDockerGateEnv]; else process.env[browserDockerGateEnv] = old; });
  for (const group of ["live-delivery", "recoverable-live"]) {
    for (const [isolated, measure, profile] of [[false, true, "native-feed"], [true, false, "native-feed"], [true, true, "bounded"]]) {
      await assert.rejects(runLiveAdapters({ group, isolated, measure, profile }), /Docker gate requires an isolated native-feed measurement/);
    }
    await assert.rejects(runLiveAdapters({ group, isolated: true, measure: true, profile: "native-feed" }), /Docker gate anchor unavailable/);
  }
});
