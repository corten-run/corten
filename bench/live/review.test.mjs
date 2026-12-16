import assert from "node:assert/strict";
import test from "node:test";
import { verifyArtifact } from "./parity.mjs";
import { verifyFanout } from "./fanout.mjs";
import { artifact, measured } from "./fixtures.mjs";

const verify = (a) => verifyArtifact(a, { app: a.app, group: a.group, scenario: a.scenario });

for (const field of ["imageId", "sourceSha256", "containerId", "processTopology", "processInventory"]) {
  test(`qualification binds full ${field} provenance`, () => {
    const { a, expected } = measured();
    expected.provenance[field] = "another native instance";
    assert.throws(() => verifyFanout(a, expected));
  });
}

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

test("review: fan-out must observe quiescence after the cleanup acknowledgement, not detach", async () => {
  const { a, expected } = measured(), publisher = a.browsers[0];
  const probe = publisher.records.find((r) => r.kind === "cleanup-probe");
  const before = publisher.timeOrigin + probe.at;
  const end = Math.max(...a.browsers.map((b) => b.timeOrigin + b.records.at(-1).at));
  for (const b of a.browsers) for (const r of b.records) if (b.timeOrigin + r.at >= before) r.at = end - b.timeOrigin;
  assert.throws(() => verifyFanout(a, expected), /cleanup.*acknowledgement/);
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
  const a = artifact("express", "slow-reader"); change(a);
  assert.throws(() => verify(a), /resource/);
});

test("review: bind every native-feed batch saturation acknowledgement", async () => {
  const a = artifact("corten", "slow-reader");
  const r = a.network.find((r) => r.kind === "response" && r.body?.includes('"acks":'));
  const body = JSON.parse(r.body); body.acks.find((r) => r.resources.queuePeak > 0).resources.queuePeak = 0;
  r.body = JSON.stringify(body);
  assert.throws(() => verify(a), /resource/);
});

for (const reader of [0, 1, 2, 3]) test(`review: reader ${reader} needs its own post-acknowledgement observation`, async () => {
  const { a, expected } = measured(), b = a.browsers[reader];
  const publisher = a.browsers[0], probe = publisher.records.find((r) => r.kind === "cleanup-probe");
  const end = publisher.timeOrigin + probe.at + 149;
  for (const r of b.records) if (b.timeOrigin + r.at > end) r.at = end - b.timeOrigin;
  assert.throws(() => verifyFanout(a, expected), /cleanup.*acknowledgement/);
});

test("review: late final state cannot substitute for a late raw zero-resource observation", async () => {
  const { a, expected } = measured(), publisher = a.browsers[0];
  const probe = publisher.records.find((r) => r.kind === "cleanup-probe");
  const b = a.browsers[3], before = publisher.timeOrigin + probe.at;
  for (const r of b.records) if (b.timeOrigin + r.at > before && r.kind !== "state") r.at = before - b.timeOrigin;
  assert.throws(() => verifyFanout(a, expected), /cleanup.*acknowledgement/);
});

test("review: measured reader resources cannot borrow an application zero over a raw leak", async () => {
  const { a, expected } = measured();
  const r = a.browsers[3].network.filter((r) => r.kind === "response" && r.url.endsWith("/parity/resources")).at(-1);
  const body = JSON.parse(r.body); body.pendingTasks = 1; r.body = JSON.stringify(body);
  assert.throws(() => verifyFanout(a, expected), /resource/);
});
