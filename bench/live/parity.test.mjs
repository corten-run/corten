import assert from "node:assert/strict";
import test from "node:test";
import { EventEmitter } from "node:events";
import "./native-http.test.mjs";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { selectedApps } from "../workloads/registry.mjs";
import { inventory, nativePorts, scenarios, settingsFor, workloadFor } from "./native.mjs";
import { wireEvents, wireSnapshots, wireResources, wireResumes } from "./wire.mjs";
import { fanoutJourney, fanoutProfile, verifyFanout } from "./fanout.mjs";
import { select, runPasses, runRound, runLiveAdapters, verifyArtifact, browserJourney } from "./parity.mjs";
import { artifact, measured } from "./fixtures.mjs";

const verify = (a) => verifyArtifact(a, { app: a.app, group: a.group, scenario: a.scenario });

test("fan-out capture uses the native port binding for every reader before any timed publication", async (t) => {
  const base = "http://127.0.0.1:8080", group = "live-delivery", url = () => base + "/livewire/update";
  const raw = JSON.stringify({ _token: "test-token", components: [{ snapshot: "test-snapshot", calls: [], updates: {} }] });
  t.mock.method(globalThis, "fetch", async (target) => {
    if (target === base + "/parity/configure") return Response.json({ configured: true });
    assert.equal(target, base + "/parity/resources");
    return Response.json({}, { status: 503 }); // Stop before kernel sampling or the publish schedule.
  });
  for (const app of ["corten", "aspnet", "laravel"]) for (const clients of fanoutProfile.clients) {
    const port = nativePorts[app], settings = settingsFor(group, "normal", "native-feed");
    let opened = 0, closed = 0;
    const browser = { async newContext() {
      const id = String(++opened), page = new EventEmitter();
      Object.assign(page, { setDefaultTimeout() {}, async waitForFunction() {}, async evaluate() { return []; },
        async content() { return "<html></html>"; },
        async goto() { page.emit("request", { url, method: () => "POST", postData: () => raw }); } });
      return {
        async newPage() { return page; },
        async newCDPSession() {
          return { on() {}, async send() { return { targetInfo: { targetId: id, browserContextId: id } }; } };
        },
        async close() { closed++; },
      };
    } };
    await assert.rejects(fanoutJourney(browser, base, settings, clients, port, () => assert.fail("no timing in this test")), error => {
      assert.equal(error.message, "native resources failed: 503", `${app}/fanout-${clients}`);
      assert.equal(error.evidence.browsers.length, clients);
      for (const reader of error.evidence.browsers) {
        const [request] = reader.network;
        assert.equal(request.url, url());
        if (port.wire === "laravel-livewire") {
          assert.doesNotMatch(request.body, /test-token|test-snapshot/);
          assert.match(JSON.parse(request.body).components[0].snapshotSha256, /^[a-f0-9]{64}$/);
        } else assert.equal(request.body, raw);
      }
      return true;
    });
    assert.equal(opened, clients);
    assert.equal(closed, clients);
  }
});

for (const { name, times, attempts, message, receipt } of [
  { name: "admits exactly 500 ms", times: [1000, 1050, 1050, 1550, 1600, 1600], attempts: [1, 2],
    message: "fixture stopped publication" },
  { name: "retains lag and preceding send just above 500 ms", times: [1000, 1050, 1050, 1550.25, 1600.25, 1600.25],
    attempts: [1], message: "native publisher behind offered rate",
    receipt: { sequence: 2, lagMs: 500.25, previousSendMs: 500.25 } },
  { name: "retains first-attempt lag with no preceding send", times: [1000, 1550.25, 1550.25], attempts: [],
    message: "native publisher behind offered rate", receipt: { sequence: 1, lagMs: 500.25, previousSendMs: null } },
  { name: "does not serialize an ambiguous lag", times: [1000, Infinity, Infinity], attempts: [],
    message: "native publisher behind offered rate" },
  { name: "does not serialize lag outside the numeric bound", times: [1000, 2 ** 54, 2 ** 54], attempts: [],
    message: "native publisher behind offered rate" },
  { name: "does not serialize a backwards preceding send", times: [1000, 1050, 1050, 1049, 1600.25, 1600.25],
    attempts: [1], message: "native publisher behind offered rate" },
]) test(`native Laravel fan-out ${name}`, async (t) => {
  const settings = settingsFor("recoverable-live", "normal", "native-feed"), clients = 4;
  const sent = [];
  let measuring = false, clockReads = 0;
  t.mock.method(performance, "now", () => measuring && clockReads < times.length ? times[clockReads++] : 1000);
  t.mock.method(globalThis, "fetch", async (target) => {
    if (target.endsWith("/parity/configure")) return Response.json({ configured: true });
    assert.ok(target.endsWith("/parity/resources"));
    return Response.json({ subscriptions: clients, connections: clients, pendingTasks: clients, queueEvents: 0,
      queuePeak: 0, historyEvents: 0, historyPeak: 0, queueLimit: settings.queueLimit, historyLimit: settings.historyLimit });
  });
  let contexts = 0;
  const browser = { async newContext() {
    const id = String(++contexts), page = new EventEmitter();
    Object.assign(page, {
      setDefaultTimeout() {}, async goto() {}, async waitForFunction() {},
      async evaluate(_fn, arg) {
        if (arg?.seq === undefined) return [];
        sent.push(arg.seq);
        if (arg.seq === 2) throw new Error("fixture stopped publication");
      },
    });
    return { async newPage() { return page; }, async close() {}, async newCDPSession() {
      return { on() {}, async send() { return { targetInfo: { targetId: id, browserContextId: id } }; } };
    } };
  } };
  await assert.rejects(fanoutJourney(browser, "http://127.0.0.1:8080", settings, clients, nativePorts.laravel, (_id, phase) => {
    assert.equal(phase, "before");
    measuring = true;
    return { receipt: { startedAt: 1000 } };
  }), (error) => {
    assert.equal(error.message, message);
    if (message === "native publisher behind offered rate") assert.equal(error.code, "ERR_ASSERTION");
    assert.equal(error.evidence.browsers.length, clients);
    if (receipt) assert.deepEqual(error.evidence.publisherLag, receipt);
    else assert.ok(!Object.hasOwn(error.evidence, "publisherLag"));
    return true;
  });
  assert.deepEqual(sent, attempts);
  assert.equal(clockReads, times.length);
});

test("failed native journeys retain observed configuration and negative HTTP controls", async () => {
  for (const rejectedStatus of [400, 200]) {
    const workload = workloadFor("native-feed"), settings = settingsFor("recoverable-live", "normal", "native-feed");
    let closed = false;
    const page = { on() {}, setDefaultTimeout() {},
      async goto() { throw new Error("diagnostic navigation failure"); },
      async evaluate() { return []; } };
    const context = { async newPage() { return page; },
      async newCDPSession() { return { async send() {}, on() {} }; },
      request: { async post(url) { return url.endsWith("/configure")
        ? { status: () => 200, json: async () => ({ framework: "laravel", configured: true }) }
        : { status: () => rejectedStatus, text: async () => "original native rejection body" }; } },
      async close() { closed = true; } };
    await assert.rejects(browserJourney({ newContext: async () => context }, "http://127.0.0.1:8080", workload, settings,
      nativePorts.laravel), error => {
      assert.deepEqual(error.evidence.configuration, { framework: "laravel", configured: true });
      assert.equal(error.evidence.controls.length, rejectedStatus === 400 ? 4 : 1);
      assert.ok(error.evidence.controls.every(control => control.status === rejectedStatus && control.body === "original native rejection body"));
      assert.match(error.message, rejectedStatus === 400 ? /navigation failure/ : /accepted malformed/);
      return true;
    });
    assert.equal(closed, true);
  }
});
test("native inventory preserves every registry member and never borrows historical transport parity", () => {
  for (const group of ["live-delivery", "recoverable-live"]) {
    assert.deepEqual(inventory(group).map((r) => r.app), selectedApps(group));
    assert.deepEqual(select(group), selectedApps(group));
    for (const missing of inventory(group).filter((r) => !nativePorts[r.app])) {
      assert.equal(missing.implementation, "not-implemented"); assert.match(missing.reason, /transport-only code is not parity/);
    }
  }
  assert.throws(() => select("recoverable-live", "express"), /unselected/);
  for (const apps of ["", "express,express", "none", "express,", "all"]) assert.throws(() => select("live-delivery", apps));
});

test("launchers refuse alternative experiments before starting any work", async () => {
  assert.equal(typeof (await import("./run.mjs")).run, "function");
  assert.equal(typeof (await import("../recoverable-live/run.mjs")).run, "function");
  for (const group of ["live-delivery", "recoverable-live"]) {
    const args = ["remote", ...(group === "live-delivery" ? ["--group", group] : []), "--build", "--profile", "native-feed", "--measure"];
    for (const extra of [["--isolated"], ["--runtime-observations"], ["--apps", "aspnet"], ["--measure"]]) {
      await assert.rejects(runRound(group, [...args, ...extra]));
    }
    for (const invalid of [[], ["../escape"], ["."], ["round", "--typo"], {}, args.slice(0, -1), args.with(-2, "bounded")]) {
      await assert.rejects(runRound(group, invalid));
    }
  }
});

for (const outcome of ["complete", "one refused", "stopped"]) test(`five rotated passes: ${outcome}`, async (t) => {
  const root = await mkdtemp(join(tmpdir(), "live-passes-")), out = join(root, "nested", "remote");
  t.after(() => rm(root, { recursive: true, force: true }));
  const group = "live-delivery", apps = selectedApps(group), calls = [];
  const run = runPasses(group, out, async (options) => {
    calls.push(options);
    if (calls.length === 3 && outcome === "stopped") throw new Error("stopped");
    return calls.length !== 3 || outcome === "complete";
  });
  if (outcome === "stopped") await assert.rejects(run, /stopped/);
  else assert.equal(await run, outcome === "complete");
  const passes = [1, 2, 3, 4, 5].map((n) => "pass-" + n);
  assert.deepEqual(JSON.parse(await readFile(join(out, "coverage.json"))), { group, readyForLoad: outcome === "complete", passes });
  assert.deepEqual(calls.map((c) => c.out), passes.slice(0, outcome === "stopped" ? 3 : 5).map((name) => join(out, name)));
  for (const [i, { requested }] of calls.entries()) {
    assert.equal(requested.split(",")[0], apps[i], "each pass starts with a different app");
    assert.deepEqual(select(group, requested).toSorted(), apps.toSorted());
  }
  await assert.rejects(runPasses(group, out, () => assert.fail("overwrote a round")), { code: "EEXIST" });
});

test("Leptos registration preserves native build and wire identity", async () => {
  for (const group of ["live-delivery", "recoverable-live"]) {
    const port = nativePorts.leptos;
    assert.equal(port.directory, "leptos");
    assert.equal(port.rootContext, undefined);
    assert.equal(port.wire, "leptos-axum-sse");
    assert.equal(port.wireModule, "./apps/leptos/wire.mjs");
    assert.equal(inventory(group).find((row) => row.app === "leptos").implementation, "implemented");
  }
  const manifest = await readFile(new URL("./apps/leptos/Cargo.toml", import.meta.url), "utf8");
  assert.doesNotMatch(manifest, /^opt-level\s*=\s*[01]\s*$/m, "Candidate must not retain reduced optimization used by earlier functional images");
  const resources = { subscriptions: 1, queueEvents: 0 };
  const network = [{ kind: "native-sse", eventName: "ready", data: JSON.stringify({ from: 0, status: "accepted", resources }) }];
  assert.deepEqual(wireResources(network, "leptos-axum-sse"), [resources]);
  assert.deepEqual(wireResumes(network, "leptos-axum-sse"), [{ from: 0, status: "accepted" }]);
});

test("Topcoat registration binds its native wire", async () => {
  const port = nativePorts.topcoat;
  assert.ok(port, "reviewed native Topcoat port must be registered");
  assert.equal(port.directory, "topcoat");
  assert.equal(port.rootContext, undefined);
  assert.equal(port.wire, "topcoat-live");
  assert.equal(port.wireModule, "./apps/topcoat/wire.mjs");
  assert.equal(inventory("recoverable-live").find((row) => row.app === "topcoat").implementation, "implemented");
  assert.ok(!selectedApps("live-delivery").includes("topcoat"), "registration must not change approved group membership");
  const manifest = await readFile(new URL("./apps/topcoat/Cargo.toml", import.meta.url), "utf8");
  assert.doesNotMatch(manifest, /^opt-level\s*=\s*[01]\s*$/m);
});

test("Topcoat cold build has its own bounded deadline before any native scenario", async (t) => {
  const root = await mkdtemp(join(tmpdir(), "live-topcoat-build-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const group = "recoverable-live", profile = "native-feed";
  for (const { elapsedMs, timeoutStatus, expectTimeout } of [
    { elapsedMs: 360_000, timeoutStatus: 255, expectTimeout: false },
    { elapsedMs: 900_001, timeoutStatus: 255, expectTimeout: true },
    { elapsedMs: 900_001, timeoutStatus: 0, expectTimeout: true },
  ]) {
    const out = join(root, `${elapsedMs}-${timeoutStatus}`), calls = [];
    let launched = false;
    const ok = await runLiveAdapters({ group, out, requested: "topcoat" }, {
      chromium: { launch() { launched = true; throw new Error("unexpected browser"); } },
      spawn(program, args, { timeout }) {
        calls.push([program, args[0], timeout]);
        if (args[0] === "build" && elapsedMs > timeout) {
          return { status: timeoutStatus, signal: null, error: new Error("spawnSync docker ETIMEDOUT"), stdout: "", stderr: "" };
        }
        if (args[0] === "build") return { status: 0, signal: null, stdout: "", stderr: "" };
        // Stop at post-build inspection without launching a container.
        return { status: 1, signal: null, stdout: "", stderr: "" };
      },
    });
    assert.equal(ok, false);
    assert.equal(launched, false);
    assert.deepEqual(calls.map(([program, operation]) => [program, operation]),
      expectTimeout ? [["docker", "build"]]
        : [["docker", "build"], ["docker", "image"]]);
    assert.equal(calls[0][2], 900000);
    const ledger = JSON.parse(await readFile(join(out, "coverage.json")));
    const cell = ledger.cells.find(({ app }) => app === "topcoat");
    assert.equal(cell.parity, "failed");
    assert.equal(cell.measurement, "not-run");
    assert.equal(ledger.readyForLoad, false);
    assert.equal(Object.hasOwn(cell, "artifact"), false);
    const failure = JSON.parse(await readFile(join(out, "topcoat-failure.json")));
    assert.equal(failure.receipt.error, expectTimeout ? "spawnSync docker ETIMEDOUT" : undefined);
    if (expectTimeout) assert.equal(failure.receipt.status, timeoutStatus);
    const plan = JSON.parse(await readFile(join(out, "plan.json")));
    assert.deepEqual(plan.inventory, inventory(group));
    assert.equal(plan.profile, profile);
  }
});

test("Topcoat shared wire binding retains native resume and overflow resources", () => {
  const region = "0123456789abcdef0123456789abcdef";
  const resources = { subscriptions: 1, connections: 1, pendingTasks: 1, queueLimit: 2,
    queueEvents: 0, queuePeak: 0, historyLimit: 4, historyEvents: 0, historyPeak: 0 };
  const frame = (message, snapshot = false) => {
    const slot = Buffer.from(JSON.stringify(message)).toString("base64");
    let html = `<section id="native-screen" data-through="0" data-serial="${message.serial}"><output id="native-message" data-message="${slot}" hidden=""></output></section>`;
    if (snapshot) html = `<!--::topcoat::region::start(${region})-->${html}<!--::topcoat::region::end(${region})-->`;
    return { kind: "native-websocket-received", requestId: "socket-1", response: { opcode: 1,
      payloadData: JSON.stringify({ run: 1, frame: { t: snapshot ? "snapshot" : "swap", region, html } }) } };
  };
  const ready = { kind: "ready", serial: 1, from: 0, status: "accepted", resources };
  const saturated = { ...resources, queueEvents: 2, queuePeak: 2 };
  const overflow = { kind: "overflow", serial: 2, outcome: "resnapshot", resources: saturated };
  const observed = frames => [
    { kind: "request", method: "GET", url: "http://127.0.0.1:8080/" },
    { kind: "response", status: 200, url: "http://127.0.0.1:8080/" },
    { kind: "native-websocket-created", requestId: "socket-1", url: "ws://127.0.0.1:8080/" }, ...frames,
  ];
  const network = observed([frame(ready, true), frame(overflow)]);
  assert.deepEqual(wireResumes(network, "topcoat-live"), [{ from: 0, status: "accepted" }]);
  assert.deepEqual(wireResources(network, "topcoat-live"), [resources, saturated]);
  for (const invalid of [{ ...ready, from: -1 }, { ...ready, status: "invented" },
    { ...ready, resources: undefined }, { ...ready, resources: { ...resources, subscriptions: -1 } }]) {
    assert.throws(() => wireResumes(observed([frame(invalid, true)]), "topcoat-live"));
  }
  for (const invalid of [{ ...overflow, outcome: "drop" }, { ...overflow, resources: undefined },
    { ...overflow, resources: { ...saturated, queueEvents: 0 } }]) {
    assert.throws(() => wireResources(observed([frame(ready, true), frame(invalid)]), "topcoat-live"));
  }
  assert.deepEqual(wireResumes([{ kind: "request", body: JSON.stringify(ready) }], "topcoat-live"), []);
  assert.deepEqual(wireResources([{ kind: "request", body: JSON.stringify(overflow) }], "topcoat-live"), []);
});

test("native Feed uses the same workload and limits for both groups", () => {
  assert.equal(workloadFor("native-feed").eventCount, 1044);
  assert.equal(settingsFor("live-delivery", "slow-reader", "native-feed").queueLimit, 1024);
  assert.equal(settingsFor("recoverable-live", "expired-cursor", "native-feed").historyLimit, 1025);
  assert.equal(nativePorts.corten.wire, "corten-feed");
  assert.throws(() => workloadFor("typo"), /unknown live profile/);
});

test("Corten binding checks actual native keyed operations, not just event metadata", () => {
  const event = workloadFor().events[0];
  const data = { seq: event.seq, changes: [{ op: "upsert", id: event.key, value: event.row }], event };
  const raw = [{ kind: "native-sse", eventName: "patch", data: JSON.stringify(data) }];
  assert.deepEqual(wireEvents(raw, "corten-feed"), [event]);
  data.changes[0].value = { ...event.row, quantity: 999 };
  raw[0].data = JSON.stringify(data);
  assert.throws(() => wireEvents(raw, "corten-feed"), /native keyed patch/);
  assert.throws(() => wireEvents(raw, "unreviewed"), /unregistered/);
  assert.deepEqual(wireSnapshots([{ kind: "response", status: 200, url: "http://local/parity/snapshot",
    body: JSON.stringify({ epoch: "native", seq: 0, rows: [event.row] }) }], "corten-feed"),
  [{ through: 0, rows: [event.row], work: { reads: 1, rows: 1 } }]);
});

for (const [group, apps] of [["live-delivery", ["express", "aspnet", "gin", "corten"]], ["recoverable-live", ["aspnet", "corten"]]]) {
  for (const app of apps) test(`${app} ${group} checks each required native journey`, () => {
    for (const scenario of scenarios(group)) {
      const a = artifact(app, scenario, group);
      assert.equal(verify(a).through, a.workload.eventCount);
    }
  });
}

for (const clients of fanoutProfile.clients) test(`fan-out records CPU, memory and arrival latency for ${clients} readers`, () => {
  const { a, expected } = measured(clients);
  assert.equal(verifyFanout(a, expected).deliveredEffects, 60 * clients);
  assert.ok(a.summary.serverCpuUs > 0 && a.summary.serverMemoryCurrentBytes > 0 && a.summary.arrivalP95Ms > 0);
  assert.deepEqual(a.profile, fanoutProfile);
});

for (const scenario of ["expired-cursor", "slow-reader"]) test(`${scenario} refuses a late recovery`, () => {
  const a = artifact("corten", scenario, "recoverable-live");
  assert.equal(a.settings.maxRecoveryMs, 10000);
  assert.equal(a.settings.maxSlowMs, 10000);
  const records = a.capture.records;
  for (const r of records.slice(records.findLastIndex(r => r.kind === "snapshot"))) r.at += 10001;
  assert.throws(() => verify(a), /recovery exceeded bound/);
});

test("Corten metadata cannot conceal a different native keyed patch", async () => {
  const a = artifact("corten");
  const frame = a.network.find((r) => r.kind === "native-sse" && r.eventName === "patch");
  const patch = JSON.parse(frame.data); patch.changes = [{ op: "remove", id: "different-native-key" }]; frame.data = JSON.stringify(patch);
  assert.throws(() => verify(a), /native keyed patch/);
});

for (const [name, mutate] of [
  ["missing native batch write", (a) => { const r = a.network.find((r) => r.kind === "request" && r.body?.includes('"events":')); const body = JSON.parse(r.body); body.events.pop(); r.body = JSON.stringify(body); }],
  ["missing native batch acknowledgement", (a) => { const r = a.network.find((r) => r.kind === "response" && r.body?.includes('"acks":')); const body = JSON.parse(r.body); body.acks.pop(); r.body = JSON.stringify(body); }],
  ["missing negative batch control", (a) => { a.controls.pop(); }],
  ["native saturation concealed", (a) => { for (const r of a.capture.records) if (r.kind === "resources") r.queueEvents = 0; }],
]) test(`rejects native-feed capture with ${name}`, async () => {
  const a = artifact("express", "slow-reader");
  mutate(a); assert.throws(() => verify(a));
});

for (const [name, mutate] of [
  ["lost fan-out browser", (a) => a.browsers.pop()],
  ["wrong qualification", (a) => a.qualification.pop()],
  ["wrong native image", (a) => { a.provenance.imageId = "wrong"; }],
  ["forged CPU counter", (a) => { a.kernel.after.cpuUsageUs++; }],
  ["forged memory peak", (a) => { a.kernel.after.memoryPeakBytes++; }],
  ["missing visible frames", (a) => { a.browsers[0].frames = []; }],
  ["publisher missed offered rate", (a) => { a.schedule[0].startedAt += 1000; }],
  ["publisher offered cadence changed", (a) => { a.schedule[1].scheduledAt++; }],
  ["missing raw fan-out acknowledgement", (a) => { a.browsers[0].network = a.browsers[0].network.filter((r) => r.kind !== "response" || !r.url.endsWith("/parity/publish")); }],
  ["missing raw fan-out publication", (a) => { a.browsers[0].network = a.browsers[0].network.filter((r) => r.kind !== "request" || !r.url.endsWith("/parity/publish")); }],
  ["impossible visible version", (a) => { a.browsers[0].frames[0].through = 10000; }],
  ["duplicate effect", (a) => { a.browsers[0].records.find((r) => r.kind === "event").effectCount++; }],
  ["native wire removed", (a) => { a.browsers[0].network = []; }],
  ["lost reader cleanup", (a) => { a.resources.released.subscriptions = 1; }],
  ["fabricated aggregate", (a) => { a.summary.deliveredEffects++; }],
  ["larger unreviewed latency budget", (a) => { a.settings.cleanupObservationMs = 1; }],
]) test(`rejects native fan-out mutated with ${name}`, async () => {
  const { a, expected } = measured(); mutate(a); assert.throws(() => verifyFanout(a, expected));
});

const mutations = [
  ["altered DOM row", (a) => { a.capture.records.find((r) => r.kind === "event").state[0].priceCents++; }],
  ["duplicate application effect count", (a) => { a.capture.records.find((r) => r.kind === "event" && r.disposition === "duplicate").effectCount++; }],
  ["missing final delivery", (a) => { a.capture.records = a.capture.records.filter((r) => r.kind !== "event" || r.event.seq !== a.workload.eventCount); }],
  ["unbounded queue peak", (a) => { a.capture.records.find((r) => r.kind === "resources").queuePeak = a.settings.queueLimit + 1; }],
  ["leaked native writer task", (a) => { a.capture.records.filter((r) => r.kind === "resources").at(-1).pendingTasks = 1; }],
  ["short cleanup observation", (a) => { a.settings.cleanupObservationMs = 1; }],
  ["forged aggregate", (a) => { a.summary.appliedEffects--; }],
  ["missing native transport", (a) => { a.network = a.network.filter((r) => r.kind !== "native-sse"); }],
  ["wire differs from application event", (a) => { a.network.find((r) => r.kind === "native-sse" && r.eventName === "update").data = "{}"; }],
  ["missing publication HTTP acknowledgement", (a) => { a.network = a.network.filter((r) => r.kind !== "response" || !r.url.endsWith("/parity/publish")); }],
  ["wrong raw snapshot", (a) => { a.network.find((r) => r.kind === "response" && r.url.endsWith("/parity/snapshot")).body = "{}"; }],
  ["borrowed image", (a) => { a.provenance.imageId = "latest"; }],
  ["unreviewed CPU budget", (a) => { a.provenance.container.nanoCpus *= 2; }],
  ["unimplemented native app label", (a) => { a.app = "phoenix"; }],
  ["changed native source binding", (a) => { a.provenance.imageSourceSha256 = "0".repeat(64); }],
  ["changed fixture", (a) => { a.workload.seed++; }],
  ["cross-group capture", (a) => { a.capture.contract = "recoverable-live/v1"; }],
];
for (const [name, mutate] of mutations) test(`rejects capture mutated with ${name}`, async () => {
  const a = artifact(); mutate(a); assert.throws(() => verify(a));
});

test("slow-reader labels cannot replace observed native queue saturation", async () => {
  const a = artifact("express", "slow-reader");
  for (const r of a.capture.records) if (r.kind === "resources") r.queueEvents = 0;
  assert.throws(() => verify(a), /saturation/);
});

test("expired cursors must perform an actual authoritative snapshot and account its work", async () => {
  const a = artifact("aspnet", "expired-cursor", "recoverable-live");
  a.capture.records.filter((r) => r.kind === "snapshot").at(-1).work.reads = 0;
  assert.throws(() => verify(a), /snapshot work/);
});
