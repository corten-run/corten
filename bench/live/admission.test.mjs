import assert from "node:assert/strict";
import test from "node:test";
import { createHash } from "node:crypto";
import { browserJourney, verifyArtifact } from "./parity.mjs";
import { verifyFanout } from "./fanout.mjs";
import { settingsFor, workloadFor } from "./native.mjs";
import { validateLiveCapture } from "../workloads/live.mjs";
import { artifact, measured } from "./fixtures.mjs";

const verify = (a) => verifyArtifact(a, { app: a.app, group: a.group, scenario: a.scenario });

for (const scenario of ["normal", "disconnect", "missed-updates", "gap"]) test(`reject duplicated single negative control in Corten ${scenario}`, async () => {
  const a = artifact("corten", scenario, "recoverable-live");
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
  const a = artifact("aspnet", "disconnect", "recoverable-live");
  a.scenario = a.settings.scenario = "missed-updates";
  a.summary = validateLiveCapture(a.workload, a.capture, a.settings);
  assert.throws(() => verify(a), /scenario/);
});

test("expired native resume cannot be relabeled accepted", async () => {
  const a = artifact("aspnet", "expired-cursor", "recoverable-live");
  a.capture.records.find((r) => r.kind === "resume").status = "accepted";
  a.scenario = a.settings.scenario = "missed-updates";
  a.summary = validateLiveCapture(a.workload, a.capture, a.settings);
  assert.throws(() => verify(a), /scenario/);
});

test("newPage rejection closes the context rather than leaving its deadline alive", async () => {
  let closed = 0;
  const context = { newPage: async () => { throw new Error("newPage rejected"); }, close: async () => { closed++; } };
  await assert.rejects(browserJourney({ newContext: async () => context }, "http://local", workloadFor(), settingsFor("live-delivery", "normal")), /newPage rejected/);
  assert.equal(closed, 1);
});

test("four copies of one reader cannot qualify 240 effects", async () => {
  const { a, expected } = measured();
  a.browsers = Array.from({ length: 4 }, () => structuredClone(a.browsers[0]));
  delete a.summary;
  assert.throws(() => verifyFanout(a, expected), /reader|binding/);
});

test("an unrelated regular host schedule cannot qualify browser publication cadence", async () => {
  const { a, expected } = measured();
  a.schedule = a.schedule.map((r, i) => ({ seq: r.seq, scheduledAt: 50 + i * 50, startedAt: 50 + i * 50 }));
  assert.throws(() => verifyFanout(a, expected), /clock|binding|interval/);
});

test("cleanup is bounded from detach, not just observed eventually", async () => {
  const { a, expected } = measured();
  for (const b of a.browsers) {
    const detach = b.records.find((r) => r.kind === "detach");
    for (const r of b.records) if (r.at > detach.at) r.at += 30000;
  }
  assert.throws(() => verifyFanout(a, expected), /cleanup|binding/);
});

test("another application's kernel interval cannot qualify Express CPU", async () => {
  const { a, expected } = measured();
  const other = artifact("aspnet", "normal", "live-delivery", 4);
  a.kernel = other.kernel; delete a.summary;
  assert.throws(() => verifyFanout(a, expected), /kernel|binding/);
});

test("attached counters cannot substitute for a delivered raw HTTP resource receipt", async () => {
  const { a, expected } = measured();
  a.resources.delivered = structuredClone(a.resources.attached);
  assert.throws(() => verifyFanout(a, expected), /resource|binding/);
});

test("only the current fan-out schema can qualify", () => {
  const { a, expected } = measured();
  for (const schema of ["native-live-fanout/v2", "native-live-fanout/v3", "unknown"]) {
    a.schema = schema;
    assert.throws(() => verifyFanout(a, expected));
  }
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
  await assert.rejects(browserJourney({ newContext: async () => context }, "http://local", workloadFor(), settingsFor("live-delivery", "normal")), /CDP rejected/);
  assert.equal(closed, 1);
});

for (const [name, mutate, pattern] of [
  ["duplicated context receipt", (a) => { a.browsers[1].identity = structuredClone(a.browsers[0].identity); }, /duplicate.*reader/],
  ["invented target identity", (a) => { a.browsers[1].identity.targetId = "invented"; }, undefined],
  ["borrowed native connection", (a) => {
    const id = a.browsers[0].network.find((r) => r.kind === "native-sse").requestId;
    for (const r of a.browsers[1].network) if (r.kind === "native-sse") r.requestId = id;
  }, /duplicate.*transport/],
  ["substituted raw resource response", (a) => {
    const r = a.host.requests[a.resourceObservations.released], body = JSON.parse(r.body);
    body.pendingTasks = 1; r.body = JSON.stringify(body);
  }, /raw host resource counters/],
  ["borrowed attachment receipt", (a) => { a.resourceObservations.delivered = a.resourceObservations.attached; }, undefined],
  ["invented native source image", (a) => {
    const r = a.kernel.after.receipt.instance, instance = JSON.parse(r.stdout); instance.image = "sha256:" + "0".repeat(64); r.stdout = JSON.stringify(instance);
  }, /source image/],
  ["kernel receipt outside publication interval", (a) => { a.kernel.after.receipt.startedAt = a.schedule.at(-1).startedAt - 1000; }, /clock|interval/],
  ["browser publication outside host RPC", (a) => { a.browsers[0].records.find((r) => r.kind === "publish").startedAt -= 1000; }, /clock binding/],
  ["negative host RPC duration", (a) => { a.schedule[0].finishedAt = a.schedule[0].startedAt - 1; }, /clock binding/],
  ["invented configure response", (a) => { a.configuration.version = "invented"; }, /configuration response/],
]) test(`fan-out measurement rejects ${name}`, async () => {
  const { a, expected } = measured(); mutate(a); delete a.summary;
  assert.throws(() => verifyFanout(a, expected), pattern);
});

test("same native instance's different fan-out interval cannot lend kernel counters", async () => {
  const { a, expected } = measured();
  const other = measured(1).a;
  a.kernel = other.kernel; delete a.summary;
  assert.throws(() => verifyFanout(a, expected), /kernel.*(binding|interval)/);
});

const thirdReviewMutations = [
  ["browser network belongs to another instance", (a) => {
    for (const b of a.browsers) for (const r of b.network) if (r.url) {
      const url = new URL(r.url); url.host = "127.0.0.1:1"; r.url = url.href;
    }
  }, /browser.*instance|native.*connection/],
  ["acknowledged resource counters exceed reader/queue bounds", (a) => {
    const b = a.browsers[0], resource = b.records[b.records.findIndex((r) => r.kind === "publish") + 1];
    const response = b.network.find((r) => r.kind === "response" && r.url.endsWith("/parity/publish"));
    const body = JSON.parse(response.body);
    for (const key of ["pendingTasks", "queueEvents", "queuePeak"]) resource[key] = body.resources[key] = 999;
    response.body = JSON.stringify(body);
  }, /resource|queue/],
  ["cleanup acknowledgement resurrects a task after zero", (a) => {
    const b = a.browsers[0], resource = b.records[b.records.findIndex((r) => r.kind === "cleanup-probe") + 1];
    const response = b.network.filter((r) => r.kind === "response" && r.url.endsWith("/parity/publish")).at(-1);
    const body = JSON.parse(response.body); resource.pendingTasks = body.resources.pendingTasks = 1;
    response.body = JSON.stringify(body);
  }, /resurrect|resource/],
  ["paint precedes actual native effect application", (a) => {
    const publisher = a.browsers[0], publications = publisher.records.filter((r) => r.kind === "publish");
    for (const b of a.browsers) for (const frame of b.frames) if (frame.through > 0) {
      frame.firstFrameAt = frame.secondFrameAt = publisher.timeOrigin + publications[frame.through - 1].startedAt - b.timeOrigin + .5;
    }
  }, /frame.*(appl|chronolog)|paint.*(appl|chronolog)/],
  ["duplicate processing follows detach at the same timestamp", (a) => {
    const b = a.browsers[3], index = b.records.findLastIndex((r) => r.kind === "event" && r.disposition === "duplicate");
    const [r] = b.records.splice(index, 1), detach = b.records.findIndex((r) => r.kind === "detach");
    r.at = b.records[detach].at; b.records.splice(detach + 1, 0, r);
  }, /event.*detach|post-detach/],
];

for (const [name, mutate, pattern] of thirdReviewMutations) test(`third review: ${name}`, async () => {
  const { a, expected } = measured(); mutate(a); delete a.summary;
  assert.throws(() => verifyFanout(a, expected), pattern);
});

for (const [field, value] of [["subscriptions", 5], ["connections", 5], ["pendingTasks", 5],
  ["pendingTasks", 0], ["queueEvents", 999], ["queuePeak", 999], ["historyEvents", 999], ["historyPeak", 999], ["pendingTasks", -1]]) {
  test(`every publication resource counter is checked: ${field}=${value}`, async () => {
    const { a, expected } = measured(), b = a.browsers[0];
    const resource = b.records[b.records.findIndex((r) => r.kind === "publish") + 1];
    const response = b.network.find((r) => r.kind === "response" && r.url.endsWith("/parity/publish"));
    const body = JSON.parse(response.body); resource[field] = body.resources[field] = value;
    response.body = JSON.stringify(body); delete a.summary;
    assert.throws(() => verifyFanout(a, expected), /resource|budget|peak/);
  });
}

for (const key of ["subscriptions", "connections", "pendingTasks", "queueEvents"]) test(`post-zero ${key} resurrection cannot be hidden by a later zero`, async () => {
  const { a, expected } = measured(), b = a.browsers[0];
  const resource = b.records[b.records.findIndex((r) => r.kind === "cleanup-probe") + 1];
  const response = b.network.filter((r) => r.kind === "response" && r.url.endsWith("/parity/publish")).at(-1);
  const body = JSON.parse(response.body); resource[key] = body.resources[key] = 1;
  response.body = JSON.stringify(body); delete a.summary;
  assert.throws(() => verifyFanout(a, expected), /resurrect|resource/);
});

for (const kind of ["request", "response", "native-request"]) test(`browser ${kind} origin must match the inspected instance`, async () => {
  const { a, expected } = measured();
  const r = a.browsers[3].network.find((r) => r.kind === kind);
  const url = new URL(r.url); url.port = "1"; r.url = url.href; delete a.summary;
  assert.throws(() => verifyFanout(a, expected), /browser.*instance/);
});

test("native SSE frames require the actual connection request receipt", async () => {
  const { a, expected } = measured(), b = a.browsers[3];
  b.network = b.network.filter((r) => r.kind !== "native-request"); delete a.summary;
  assert.throws(() => verifyFanout(a, expected), /native connection/);
});

test("the first paint callback cannot precede application even if the second is later", async () => {
  const { a, expected } = measured(), b = a.browsers[3], frame = b.frames.find((f) => f.through > 0);
  frame.firstFrameAt = b.records.find((r) => r.kind === "event" && r.event.seq === frame.through).at - .1; delete a.summary;
  assert.throws(() => verifyFanout(a, expected), /frame chronology/);
});

test("two paint callbacks cannot be collapsed to one timestamp after application", async () => {
  const { a, expected } = measured(), frame = a.browsers[3].frames.find((f) => f.through > 0);
  frame.secondFrameAt = frame.firstFrameAt; delete a.summary;
  assert.throws(() => verifyFanout(a, expected), /frame chronology/);
});

for (const [name, receivedAt] of [["missing", () => undefined], ["not finite", () => NaN], ["later than its application", (r) => r.at + .1]]) {
  test(`an arrival ${name} is refused`, () => {
    const { a, expected } = measured(), r = a.browsers[3].records.find((r) => r.kind === "event");
    r.receivedAt = receivedAt(r); delete a.summary;
    assert.throws(() => verifyFanout(a, expected), /native arrival/);
  });
}

test("an arrival before its publication started is refused", () => {
  const { a, expected } = measured();
  a.browsers[3].records.find((r) => r.kind === "event").receivedAt = 0; delete a.summary;
  assert.throws(() => verifyFanout(a, expected), /arrival clock alignment/);
});

test("arrival latency is each reader's own, and a later frame does not change it", () => {
  const { a, expected } = measured();
  delete a.summary;
  for (const frame of a.browsers.flatMap((b) => b.frames)) frame.secondFrameAt += 16;
  const { arrivalP50Ms, arrivalP95Ms, arrivalMaxMs } = verifyFanout(a, expected);
  assert.deepEqual([arrivalP50Ms, arrivalP95Ms, arrivalMaxMs], [1, 1, 1]);
  // One late reader is a quarter of the updates: it moves p95, not p50.
  for (const r of a.browsers[3].records) if (r.kind === "event") r.receivedAt = r.at;
  const late = verifyFanout(a, expected);
  assert.deepEqual([late.arrivalP50Ms, late.arrivalP95Ms, late.arrivalMaxMs], [1, 2, 2]);
});

for (const key of ["queuePeak", "historyPeak"]) test(`host resource ${key} cannot decrease at release`, async () => {
  const { a, expected } = measured();
  const receipt = a.host.requests[a.resourceObservations.released], body = JSON.parse(receipt.body);
  body[key] = a.resources.released[key] = 0;
  // Keep this mutation within the instantaneous bounds to isolate cumulative history.
  if (key === "historyPeak") body.historyEvents = a.resources.released.historyEvents = 0;
  receipt.body = JSON.stringify(body); delete a.summary;
  assert.throws(() => verifyFanout(a, expected), /resource peak regressed/);
});

for (const timestamp of [undefined, null, NaN, Infinity, -1]) test(`SSE source chronology requires a finite request timestamp: ${timestamp}`, async () => {
  const { a, expected } = measured(), b = a.browsers[3];
  for (const r of b.network) {
    if (r.kind === "native-request" && r.type === "EventSource") r.timestamp = timestamp;
    if (r.kind === "native-sse") r.timestamp = 0;
  }
  delete a.summary;
  assert.throws(() => verifyFanout(a, expected), /measurement clock binding|native connection event/);
});
