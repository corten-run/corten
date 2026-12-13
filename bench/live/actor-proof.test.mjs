import assert from "node:assert/strict";
import { test } from "node:test";
import { removeOwnedLiveContainer } from "./parity.mjs";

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
