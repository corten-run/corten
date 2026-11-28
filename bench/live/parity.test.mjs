import assert from "node:assert/strict";
import test from "node:test";
import { EventEmitter } from "node:events";
import "./native-http.test.mjs";
import "./browser-lifetime.test.mjs";
import { cp, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve, sep } from "node:path";
import { gunzipSync } from "node:zlib";
import { selectedApps } from "../workloads/registry.mjs";
import { inventory, nativePorts, portFor, recordedInventory, scenarios, settingsFor, workloadFor } from "./native.mjs";
import { wireEvents, wireSnapshots, wireResources, wireResumes } from "./wire.mjs";
import { fanoutJourney, fanoutProfile, verifyFanout } from "./fanout.mjs";
import { select, runRound, runLiveAdapters, verifyArtifact, browserJourney } from "./parity.mjs";
import { verifyRound } from "./verify.mjs";

const delivery = new URL("./evidence/native-delivery/", import.meta.url);
const recovery = new URL("../recoverable-live/evidence/native-feed-aspnet/", import.meta.url);
const fanout = new URL("./evidence/native-fanout/", import.meta.url);
const artifact = async (name = "express-normal", base = fanout) => JSON.parse(gunzipSync(await readFile(new URL(`${name}.json.gz`, base))));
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
    const port = portFor(app, "native-feed"), settings = settingsFor(group, "normal", "native-feed");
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
  t.mock.method(performance, "now", () => measuring ? times[clockReads++] : 1000);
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
  }, (active) => { if (!active) measuring = false; }), (error) => {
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
async function measured() {
  const base = new URL("./evidence/review-v3-express/", import.meta.url);
  const a = await artifact("express-fanout-4", base), normal = await artifact("express-normal", base);
  const qualification = JSON.parse(await readFile(new URL("express-artifacts.json", base), "utf8")).files;
  return { a, expected: { app: "express", group: "live-delivery", provenance: normal.provenance,
    qualification, settings: normal.settings } };
}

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

test("entry imports have no historical load side effects; explicit round is mandatory", async () => {
  assert.equal(typeof (await import("./run.mjs")).run, "function");
  assert.equal(typeof (await import("../recoverable-live/run.mjs")).run, "function");
  for (const args of [[], ["../escape"], ["."], ["round", "--typo"], {}]) {
    await assert.rejects(runRound("live-delivery", args));
  }
});

test("Leptos registration preserves native build and wire identity without upgrading historical inventory", async () => {
  for (const group of ["live-delivery", "recoverable-live"]) {
    for (const profile of ["bounded", "native-feed"]) {
      const port = portFor("leptos", profile);
      assert.equal(port.directory, "leptos");
      assert.equal(port.rootContext, undefined);
      assert.equal(port.wire, "leptos-axum-sse");
      assert.equal(port.wireModule, "./apps/leptos/wire.mjs");
      assert.equal(inventory(group, profile).find((row) => row.app === "leptos").implementation, "implemented");
    }
    const old = inventory(group, "bounded", 1);
    assert.equal(old.find((row) => row.app === "leptos").implementation, "not-implemented");
    assert.deepEqual(recordedInventory(group, old, "bounded", 2), old);
  }
  const manifest = await readFile(new URL("./apps/leptos/Cargo.toml", import.meta.url), "utf8");
  assert.doesNotMatch(manifest, /^opt-level\s*=\s*[01]\s*$/m, "Candidate must not retain reduced optimization used by earlier functional images");
  const resources = { subscriptions: 1, queueEvents: 0 };
  const network = [{ kind: "native-sse", eventName: "ready", data: JSON.stringify({ from: 0, status: "accepted", resources }) }];
  assert.deepEqual(wireResources(network, "leptos-axum-sse"), [resources]);
  assert.deepEqual(wireResumes(network, "leptos-axum-sse"), [{ from: 0, status: "accepted" }]);
});

test("Topcoat registration binds its native wire without upgrading historical inventory", async () => {
  for (const profile of ["bounded", "native-feed"]) {
    const port = portFor("topcoat", profile);
    assert.ok(port, "reviewed native Topcoat port must be registered");
    assert.equal(port.directory, "topcoat");
    assert.equal(port.rootContext, undefined);
    assert.equal(port.wire, "topcoat-live");
    assert.equal(port.wireModule, "./apps/topcoat/wire.mjs");
    assert.equal(inventory("recoverable-live", profile).find((row) => row.app === "topcoat").implementation, "implemented");
  }
  const old = inventory("recoverable-live", "bounded", 1);
  assert.equal(old.find((row) => row.app === "topcoat").implementation, "not-implemented");
  assert.deepEqual(recordedInventory("recoverable-live", old, "bounded", 2), old);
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
    const ok = await runLiveAdapters({ group, out, requested: "topcoat", build: true, profile, measure: true }, {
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
      expectTimeout ? [["docker", "image"], ["docker", "build"]]
        : [["docker", "image"], ["docker", "build"], ["docker", "image"]]);
    assert.equal(calls[1][2], 900000);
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
    const oldInventory = plan.inventory.map((entry) => {
      if (entry.app !== "topcoat") return entry;
      const { buildTimeoutMs: _unrecorded, ...rest } = entry;
      return rest;
    });
    assert.deepEqual(recordedInventory(group, oldInventory, profile, 2), oldInventory);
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

test("native Feed limits require an explicit equal-work alternative, never a hidden default", () => {
  assert.equal(workloadFor().eventCount, 24);
  assert.equal(settingsFor("live-delivery", "slow-reader").queueLimit, 2);
  assert.equal(portFor("corten"), undefined);
  assert.match(inventory("live-delivery").find((r) => r.app === "corten").reason, /explicit --profile native-feed/);
  assert.equal(workloadFor("native-feed").eventCount, 1044);
  assert.equal(settingsFor("live-delivery", "slow-reader", "native-feed").queueLimit, 1024);
  assert.equal(settingsFor("recoverable-live", "expired-cursor", "native-feed").historyLimit, 1025);
  assert.equal(portFor("corten", "native-feed").wire, "corten-feed");
  assert.throws(() => workloadFor("typo"), /unknown live profile/);
});

test("recorded missing implementations remain missing after native ports are added", () => {
  const beforeCorten = inventory("live-delivery", "bounded", 1);
  assert.equal(beforeCorten.find((r) => r.app === "corten").implementation, "not-implemented");
  assert.equal(inventory("live-delivery").find((r) => r.app === "corten").implementation, "implemented");
  assert.deepEqual(recordedInventory("live-delivery", beforeCorten, "bounded", 2), beforeCorten);
  assert.throws(() => recordedInventory("live-delivery", beforeCorten.slice(1), "bounded", 2), /lost a candidate/);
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

test("actual native browser artifacts revalidate, including all recovery fault paths", async () => {
  for (const app of ["express", "aspnet"]) for (const scenario of scenarios("live-delivery")) verify(await artifact(`${app}-${scenario}`));
  for (const scenario of scenarios("recoverable-live")) verify(await artifact(`aspnet-${scenario}`, recovery));
  const a = await verifyRound(delivery), b = await verifyRound(recovery);
  assert.deepEqual(a.passed, []);
  assert.deepEqual(b.passed, ["aspnet"]);
  assert.equal(a.readyForLoad, false); assert.equal(b.readyForLoad, false);
});

test("actual qualified native fan-out retains CPU/memory, visible latency and honest failed candidates", async () => {
  const round = await verifyRound(fanout);
  assert.equal(round.readyForLoad, false);
  assert.deepEqual(round.measured, [], "historical receipts cannot qualify actual native cost");
  const current = await verifyRound(new URL("./evidence/review-v3-express/", import.meta.url));
  assert.deepEqual(current.measured, ["express"]);
  const ledger = JSON.parse(await readFile(new URL("coverage.json", fanout), "utf8"));
  assert.equal(ledger.cells.find((r) => r.app === "express").measurement, "complete");
  assert.equal(ledger.cells.find((r) => r.app === "aspnet").measurement, "failed");
  assert.equal(ledger.cells.find((r) => r.app === "gin").parity, "failed");
  const { a, expected } = await measured();
  assert.equal(verifyFanout(a, expected).deliveredEffects, 240);
  assert.ok(a.summary.serverCpuUs > 0 && a.summary.serverMemoryCurrentBytes > 0 && a.summary.visibleLatencyP95Ms > 0);
  assert.deepEqual(a.profile, fanoutProfile);
});

test("fresh Gin native delivery and all measured fan-out levels revalidate independently of its earlier build timeout", async () => {
  const directory = new URL("./evidence/native-fanout-gin/", import.meta.url);
  const round = await verifyRound(directory);
  assert.deepEqual(round.passed, ["gin"]);
  assert.equal(round.readyForLoad, false);
  const ledger = JSON.parse(await readFile(new URL("coverage.json", directory), "utf8"));
  assert.equal(ledger.cells.find((r) => r.app === "gin").measurement, "complete");
});

test("earlier real Corten fault-construction timing failures retain their original identity and cannot qualify", async () => {
  const directory = new URL("../recoverable-live/evidence/native-recovery-timing-limit/", import.meta.url);
  const round = await verifyRound(directory);
  assert.deepEqual(round.passed, []); assert.equal(round.readyForLoad, false);
  for (const scenario of ["expired-cursor", "slow-reader"]) {
    const a = await artifact(`corten-${scenario}`, directory);
    assert.equal(a.schema, "native-live-failure/v1");
    assert.equal(a.settings.maxRecoveryMs, 10000); assert.equal(a.settings.maxSlowMs, 10000);
    assert.match(a.error, /recovery exceeded bound|unbounded slow-reader wait/);
  }
});

test("real Express and ASP.NET native-feed profiles independently qualify before all measured levels", async () => {
  const directory = new URL("./evidence/native-feed-peers/", import.meta.url);
  const round = await verifyRound(directory);
  assert.deepEqual(round.passed, ["aspnet", "express"]); assert.equal(round.readyForLoad, false);
  const ledger = JSON.parse(await readFile(new URL("coverage.json", directory), "utf8"));
  for (const app of ["aspnet", "express"]) assert.equal(ledger.cells.find((r) => r.app === app).measurement, "complete");
});

test("new Gin native-feed source independently qualifies and measures after its source build timeout", async () => {
  const directory = new URL("./evidence/native-feed-gin/", import.meta.url);
  assert.deepEqual((await verifyRound(directory)).passed, ["gin"]);
  const ledger = JSON.parse(await readFile(new URL("coverage.json", directory), "utf8"));
  assert.equal(ledger.cells.find((r) => r.app === "gin").measurement, "complete");
});

test("actual Corten Feed/subscribe/keyed-view delivery and recovery qualify before every measured level", async () => {
  for (const base of [new URL("./evidence/native-feed-corten/", import.meta.url),
    new URL("../recoverable-live/evidence/native-feed-corten/", import.meta.url)]) {
    const round = await verifyRound(base);
    assert.deepEqual(round.passed, ["corten"]); assert.equal(round.readyForLoad, false);
    const ledger = JSON.parse(await readFile(new URL("coverage.json", base), "utf8"));
    assert.equal(ledger.cells.find((r) => r.app === "corten").measurement, "complete");
  }
});

test("actual Corten metadata cannot conceal a different native keyed patch", async () => {
  const a = await artifact("corten-normal", new URL("./evidence/native-feed-corten/", import.meta.url));
  const frame = a.network.find((r) => r.kind === "native-sse" && r.eventName === "patch");
  const patch = JSON.parse(frame.data); patch.changes = [{ op: "remove", id: "different-native-key" }]; frame.data = JSON.stringify(patch);
  assert.throws(() => verify(a), /native keyed patch/);
});

test("current ASP.NET native-feed recovery source independently qualifies all faults and measured levels", async () => {
  const directory = new URL("../recoverable-live/evidence/native-feed-aspnet/", import.meta.url);
  assert.deepEqual((await verifyRound(directory)).passed, ["aspnet"]);
  const ledger = JSON.parse(await readFile(new URL("coverage.json", directory), "utf8"));
  assert.equal(ledger.cells.find((r) => r.app === "aspnet").measurement, "complete");
});

for (const [name, mutate] of [
  ["missing native batch write", (a) => { const r = a.network.find((r) => r.kind === "request" && r.body?.includes('"events":')); const body = JSON.parse(r.body); body.events.pop(); r.body = JSON.stringify(body); }],
  ["missing native batch acknowledgement", (a) => { const r = a.network.find((r) => r.kind === "response" && r.body?.includes('"acks":')); const body = JSON.parse(r.body); body.acks.pop(); r.body = JSON.stringify(body); }],
  ["missing negative batch control", (a) => { a.controls.pop(); }],
  ["native saturation concealed", (a) => { for (const r of a.capture.records) if (r.kind === "resources") r.queueEvents = 0; }],
]) test(`rejects real native-feed capture with ${name}`, async () => {
  const a = await artifact("express-slow-reader", new URL("./evidence/native-feed-peers/", import.meta.url));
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
]) test(`rejects actual native fan-out mutated with ${name}`, async () => {
  const { a, expected } = await measured(); mutate(a); assert.throws(() => verifyFanout(a, expected));
});

const mutations = [
  ["altered DOM row", (a) => { a.capture.records.find((r) => r.kind === "event").state[0].priceCents++; }],
  ["duplicate application effect count", (a) => { a.capture.records.find((r) => r.kind === "event" && r.disposition === "duplicate").effectCount++; }],
  ["missing final delivery", (a) => { a.capture.records = a.capture.records.filter((r) => r.kind !== "event" || r.event.seq !== 24); }],
  ["unbounded queue peak", (a) => { a.capture.records.find((r) => r.kind === "resources").queuePeak = 3; }],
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
for (const [name, mutate] of mutations) test(`rejects real capture mutated with ${name}`, async () => {
  const a = await artifact(); mutate(a); assert.throws(() => verify(a));
});

test("slow-reader labels cannot replace observed native queue saturation", async () => {
  const a = await artifact("express-slow-reader");
  for (const r of a.capture.records) if (r.kind === "resources") r.queueEvents = 0;
  assert.throws(() => verify(a), /saturation/);
});

test("expired cursors must perform an actual authoritative snapshot and account its work", async () => {
  const a = await artifact("aspnet-expired-cursor", recovery);
  a.capture.records.filter((r) => r.kind === "snapshot").at(-1).work.reads = 0;
  assert.throws(() => verify(a), /snapshot work/);
});

for (const mutation of ["drop-candidate", "invent-native-port", "alter-artifact-hash", "claim-load-ready", "change-saved-plan", "change-source-diff"]) {
  test(`round ledger rejects ${mutation}`, async () => {
    const parent = resolve(tmpdir()), directory = await mkdtemp(join(parent, "live-evidence-test-"));
    try {
      await cp(delivery, directory, { recursive: true });
      const ledgerFile = join(directory, "coverage.json"), ledger = JSON.parse(await readFile(ledgerFile, "utf8"));
      if (mutation === "drop-candidate") ledger.cells = ledger.cells.filter((c) => c.app !== "phoenix");
      if (mutation === "invent-native-port") { const c = ledger.cells.find((c) => c.app === "phoenix"); c.implementation = "implemented"; c.parity = "passed"; }
      if (mutation === "claim-load-ready") ledger.readyForLoad = true;
      await writeFile(ledgerFile, JSON.stringify(ledger));
      if (mutation === "alter-artifact-hash") {
        const file = join(directory, "express-artifacts.json"), manifest = JSON.parse(await readFile(file, "utf8"));
        manifest.files[0].sha256 = "0".repeat(64); await writeFile(file, JSON.stringify(manifest));
      }
      if (mutation === "change-saved-plan") {
        const file = join(directory, "plan.json"), plan = JSON.parse(await readFile(file, "utf8"));
        plan.apps.pop(); await writeFile(file, JSON.stringify(plan));
      }
      if (mutation === "change-source-diff") await writeFile(join(directory, "source.diff.gz"), "corrupt");
      await assert.rejects(verifyRound(directory));
    } finally {
      assert.ok(resolve(directory).startsWith(parent + sep) && directory.includes("live-evidence-test-"));
      await rm(directory, { recursive: true, force: true });
    }
  });
}
