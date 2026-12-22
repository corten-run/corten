import assert from "node:assert/strict";
import test from "node:test";
import { verifyArtifact } from "./parity.mjs";
import { artifact } from "./fixtures.mjs";

const verify = (a) => verifyArtifact(a, { app: a.app, group: a.group, scenario: a.scenario });

test("review: raw HTTP baseline and released resource leaks cannot borrow the trace's zero counters", async () => {
  const a = artifact();
  let changed = 0;
  for (const r of a.network.filter((r) => r.kind === "response" && new URL(r.url).pathname === "/parity/resources")) {
    const body = JSON.parse(r.body);
    if (body.subscriptions === 0) {
      body.subscriptions = body.connections = body.pendingTasks = 1; r.body = JSON.stringify(body); changed++;
    }
  }
  assert.equal(changed, 3);
  assert.throws(() => verify(a), /resource/);
});

for (const [name, change] of [
  ["raw publication resource counter", (a) => {
    const r = a.network.find((r) => r.kind === "response" && r.url.endsWith("/parity/publish"));
    const body = JSON.parse(r.body); body.resources.pendingTasks++; r.body = JSON.stringify(body);
  }],
  ["raw native ready counter", (a) => {
    const r = a.network.find((r) => r.kind === "native-sse" && r.eventName === "ready");
    const body = JSON.parse(r.data); body.resources.pendingTasks++; r.data = JSON.stringify(body);
  }],
  ["raw native saturation peak", (a) => {
    const r = a.network.find((r) => r.kind === "native-sse" && r.eventName === "overflow");
    const body = JSON.parse(r.data); body.resources.queuePeak--; r.data = JSON.stringify(body);
  }],
  ["extra unrecorded raw resource response", (a) => {
    a.network.push(structuredClone(a.network.find((r) => r.kind === "response" && r.url.endsWith("/parity/resources"))));
  }],
  ["raw resource buffer inventory", (a) => {
    const r = a.network.find((r) => r.kind === "response" && r.url.endsWith("/parity/resources"));
    const body = JSON.parse(r.body); body.hiddenBuffer = 1; r.body = JSON.stringify(body);
  }],
]) test(`review: bind ${name} to the resource trace`, async () => {
  const a = artifact("aspnet", "slow-reader"); change(a);
  assert.throws(() => verify(a), /resource/);
});

test("review: bind every native-feed batch saturation acknowledgement", async () => {
  const a = artifact("corten", "slow-reader");
  const r = a.network.find((r) => r.kind === "response" && r.body?.includes('"acks":'));
  const body = JSON.parse(r.body); body.acks.find((r) => r.resources.queuePeak > 0).resources.queuePeak = 0;
  r.body = JSON.stringify(body);
  assert.throws(() => verify(a), /resource/);
});
