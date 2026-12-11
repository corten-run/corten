import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { EventEmitter } from "node:events";
import { performance } from "node:perf_hooks";
import { nativeOriginId } from "./cancellations.mjs";
import { projectCase } from "./capture.mjs";
import { settings as nativeSettings } from "./contract.mjs";
import { replayLeptosDocumentResources } from "./document-navigation.mjs";
import { leptosObserverSha256, PlatformLifecycle } from "./lifecycle.mjs";
import { expectedMutationBaseline, fallbackProbeKinds, leptosActionPath, leptosActionProbeBody, leptosActionProbeKinds, mutationProbeInput } from "./navigation.mjs";
import { leptosResourceObserverSource } from "./resources.mjs";
import { replayCell } from "./verify.mjs";

const zero = { subscriptions: 0, connections: 0, listeners: 0, timers: 0, pendingTasks: 0 };
const observerHash = createHash("sha256").update(leptosResourceObserverSource).digest("hex");
const glueURL = "b".repeat(64), wasmURL = "c".repeat(64);
const glue = "6f5de0257901a4e571ebcb700ed2fde6cc302763a421b97bb31526446194766e";
const wasm = "7e76ae8145e8e2e8a085b77ef3d1721ef76bbdc1b1a5272344d9cac9ebe1683c";
const sites = [1497, 20694, 1475, 799028, 531543, 470406, 470755, 1071740, 1676];
const settings = { actionTimeoutMs: 1000, observationMs: 250, maxCleanupMs: nativeSettings.maxCleanupMs };
const actions = [
  { id: "initial", kind: "initial", path: "/marketplace/en-US/item_1" },
  { id: "return", kind: "return", path: "/marketplace/en-US/item_2" },
];
const profile = { js: true, locale: "en-US", steps: actions };

function saved() {
  const events = [], realms = [];
  const event = (event, receivedAt, fields = {}) => events.push({ event, receivedAt, ...fields });
  const ns = { observerSession: "native-observer", targetId: "frame", namespaceKind: "observer-assigned" };
  event("native-network-observer", 0, ns);
  event("leptos-window-observer", 1, { sha256: observerHash });
  event("native-clock-sample", 3, { phase: "initial-native-clock", startedAt: 1, at: 10.002 });
  function action(action, i) {
    const start = 100 + i * 100, realm = i ? "b".repeat(32) : "a".repeat(32), scope = realm + ":1";
    const binding = { realm, context: i + 1, uniqueId: `context-${i}`, frame: "frame", loader: `loader-${i}`, observedAt: start + 70 };
    realms.push(binding);
    const { frame, loader, uniqueId, context } = binding;
    if (i) event("Runtime.executionContextDestroyed", start + 1, { context: 1, uniqueId: "context-0" });
    event("Page.frameNavigated", start + 2, { frame, loader, parent: null, path: action.path });
    event("Runtime.executionContextCreated", start + 3, { frame, uniqueId, context, default: true });
    function asset(path, type, urlSha256, bodySha256, mime, offset) {
      const request = `${loader}/${type}`, at = 10 + (start + offset) / 1000;
      const dispatch = { request, frame, loader, path, type, at, method: "GET", sameDocumentOrigin: true, urlSha256, redirectStatus: null };
      event("Network.requestWillBeSent", start + offset + 1, dispatch);
      event("Network.requestWillBeSentExtraInfo", start + offset + 2, { request, at: at + 0.001 });
      // Chromium can deliver a response record whose timestamp is after the
      // loadingFinished timestamp; the native headers timestamp still orders.
      event("Network.responseReceived", start + offset + 9, { frame, loader, request, at: at + 0.008, type, status: 200,
        mime, timing: { requestTime: at + 0.001, receiveHeadersEnd: 2 } });
      event("Network.loadingFinished", start + offset + 10, { request, at: at + 0.007 });
      event("native-response-body", start + offset + 12, { request, frame, loader, method: "GET", status: 200, urlSha256, bodySha256, dispatchAt: at,
        hop: 0, observerSession: ns.observerSession, targetId: ns.targetId, originId: nativeOriginId(ns, dispatch, 0), bytes: 30,
        queuedAt: start + offset + 10, startedAt: start + offset + 11 });
    }
    asset("/pkg/item_page.js", "Script", glueURL, glue, "text/javascript", 10);
    asset("/pkg/item_page.wasm", "Other", wasmURL, wasm, "application/wasm", 30);
    const [init, script, module] = [`${i}0`, `${i}1`, `${i}2`];
    const [a, h, w, x, y, click, popstate, z, enter] = sites;
    const active = ["click", "popstate"].map((eventType, k) => {
      const registration = i + k + 2, target = 1;
      event("leptos-window-registration", start + 57 + k, { realm, frame, uniqueId, context, registration, target, eventType, capture: false, once: false, signal: false,
        frames: [[init, 121, 6], [script, 1, a], [script, 1, h], [script, 1, w], [module, 0, x], [module, 0, y],
          [module, 0, k ? popstate : click], [module, 0, z], [script, 0, enter]] });
      return { kind: "listeners", documentTarget: [registration, target, "window"], leptosEvent: eventType };
    });
    function sample(observer, at, home = false) {
      const currentScope = home ? realm + ":2" : scope;
      return { observer, at, realm, scope: currentScope, scriptExecutionEnabled: true, document: { path: home ? "/" : action.path, locale: "en-US" },
        unattributed: { ...zero, listeners: 2 }, unattributedDetails: structuredClone(active), unsupported: [],
        scopes: [{ scope: currentScope, connected: true, owned: { ...zero } },
          ...(home ? [{ scope, connected: false, owned: { ...zero } }] : [])] };
    }
    event("leptos-window-bootstrap", start + 81, { ...binding, sample: `dom-${i}`, startedAt: start + 78, scripts: [
      { scriptId: init, scriptLanguage: "JavaScript", isModule: false, hasSourceURL: false, urlSha256: null, sha256: observerHash, parsedAt: start + 4 },
      { scriptId: script, scriptLanguage: "JavaScript", isModule: true, hasSourceURL: false, urlSha256: glueURL, sha256: glue, parsedAt: start + 25 },
      { scriptId: module, scriptLanguage: "WebAssembly", isModule: false, hasSourceURL: false, urlSha256: wasmURL, sha256: wasm, parsedAt: start + 55 },
    ] });
    return { row: { action, dispatchStartedAt: start, resourcesAtDOM: sample(`dom-${i}`, start + 77), resources: sample(`settled-${i}`, start + 85),
      dom: { scope, url: { path: action.path } } }, sample, scope };
  }
  const first = action(actions[0], 0), last = action(actions[1], 1);
  event("native-clock-sample", 924, { phase: "terminal-native-clock", startedAt: 922, at: 10.923 });
  const { scope, sample } = last;
  const path = last.row.action.path, document = `http://127.0.0.1:8000${path}`;
  const digest = (value) => createHash("sha256").update(value).digest("hex");
  const documentSha256 = digest(document), actionSha256 = digest(document + "?seller=&sort=asc");
  last.row.dom.observer = "last-dom";
  last.row.dom.native = { form: { action: path, method: "POST", leptosAction: "/api/marketplace-alert",
    enhancement: { port: 8000, documentSha256 } } };
  return { architecture: "leptos", steps: [first.row, last.row], requestLedgerEndedAt: 940,
    platformLifecycle: { schema: "native-browser-platform-lifetimes/v2", contextConfiguration: { javaScriptEnabled: true }, observationFailures: [],
      coverage: { runtime: true, pageFrames: true, pageNetwork: true }, target: { target: "frame" }, realms, events,
      documents: [{ observer: "last-dom", scope, realm: realms.at(-1).realm, observedAt: 279, path, identityObservation: { documentSha256 } }],
      boundaries: { startedAt: 5, applicationStartedAt: 6, terminalStartedAt: 670, endedAt: 925 } },
    nativeCleanup: {
      before: sample("before", 300), navigation: { path: "/", via: "native-header-link", at: 310 },
      after: sample("after", 320, true), detachedAt: 330, released: sample("released", 340, true),
      retired: { scope, connected: false, probeAvailable: true, owned: { ...zero } },
      leptosBeforeActionSha256: actionSha256, dom: { scope, leptosActionSha256: actionSha256 },
      probe: { kind: "retired-page-event", scope, at: 350, afterAt: 610, owned: { ...zero }, afterResources: { ...zero },
        beforeSha256: observerHash, immediateSha256: observerHash, afterSha256: observerHash, dispatched: [], requests: [], errors: [],
        windowEvents: ["click", "popstate"], resources: sample("after-probe", 620, true) },
      terminalResources: sample("terminal", 921, true),
    } };
}

const replay = (e) => replayLeptosDocumentResources(JSON.parse(JSON.stringify(e)), profile, settings, "leptos");
const event = (e, type) => e.platformLifecycle.events.find((r) => r.event === type);

test("Leptos replay bounds the settled Home checkpoint from navigation", () => {
  const atLimit = (maxCleanupMs) => replayLeptosDocumentResources(saved(), profile, { ...settings, maxCleanupMs }, "leptos");
  assert.equal(atLimit(10).cleanup, true);
  assert.equal(atLimit(9).cleanup, false);
});

test("Leptos capture sends the exact pinned document-start observer", async () => {
  const cdp = new EventEmitter(), calls = [];
  cdp.send = async (...args) => { calls.push(args); };
  const lifecycle = new PlatformLifecycle(cdp);
  assert.equal(observerHash, leptosObserverSha256);
  await assert.rejects(lifecycle.observeLeptosRegistrations(leptosResourceObserverSource + " "), /differs from replay pin/);
  assert.deepEqual(calls, []);
  await lifecycle.observeLeptosRegistrations(leptosResourceObserverSource);
  assert.deepEqual(calls, [["Debugger.enable", undefined], ["Page.addScriptToEvaluateOnNewDocument", { source: leptosResourceObserverSource }]]);
  assert.equal(lifecycle.snapshot().events[0].sha256, observerHash);
});

test("Leptos listener and write observers keep separate script registries on one CDP session", async () => {
  const cdp = new EventEmitter(), calls = [];
  cdp.send = async (method) => {
    calls.push(method);
    if (method === "Target.getTargetInfo") return { targetInfo: { targetId: "page", type: "page" } };
    if (method === "Debugger.getScriptSource") return { scriptSource: "export {};" };
  };
  const lifecycle = new PlatformLifecycle(cdp, null, { leptosWrites: true });
  await lifecycle.enable();
  await lifecycle.enableDomains();
  const writes = lifecycle.leptosScripts;
  await lifecycle.observeLeptosRegistrations(leptosResourceObserverSource);
  cdp.emit("Runtime.executionContextCreated", { context: { id: 1, uniqueId: "live", auxData: { frameId: "page", isDefault: true } } });
  cdp.emit("Debugger.scriptParsed", { executionContextId: 1, scriptId: "42", url: "http://127.0.0.1/pkg/item_page.js",
    scriptLanguage: "JavaScript", isModule: true, hasSourceURL: false });
  await lifecycle.drainLeptosScripts();
  assert.equal(lifecycle.leptosScripts, writes);
  assert.equal(writes.get("42")?.kind, "glue");
  assert.equal(lifecycle.leptosListenerScripts.get(1)?.get("42").scriptId, "42");
  assert.ok(lifecycle.snapshot().events.find((r) => r.event === "leptos-asset-script")?.code.bytes > 0);
  assert.equal(calls.filter((method) => method === "Debugger.enable").length, 1);
});

test("Leptos terminal checkpoint runs after the observation starts and before the native journal seals", async () => {
  const cdp = new EventEmitter(), targets = new EventEmitter();
  cdp.send = async (method) => method === "Target.getTargetInfo" ? { targetInfo: { targetId: "page", type: "page" } }
    : { metrics: [{ name: "Timestamp", value: performance.now() / 1000 }] };
  targets.send = async () => ({ targetInfos: [] });
  const lifecycle = new PlatformLifecycle(cdp, targets);
  await lifecycle.enable();
  const observationMs = 5;
  const journal = await lifecycle.finishObservation({ observationMs }, async () => {
    assert.equal(lifecycle.boundaries.endedAt, undefined);
    await Promise.resolve();
    cdp.emit("Runtime.executionContextsCleared");
  });
  const checkpointEvent = journal.events.find((r) => r.event === "Runtime.executionContextsCleared");
  const clock = journal.events.find((r) => r.phase === "terminal-native-clock");
  assert.ok(journal.boundaries.terminalStartedAt + observationMs <= checkpointEvent.receivedAt
    && checkpointEvent.receivedAt <= clock.startedAt && clock.receivedAt <= journal.boundaries.endedAt);
});

test("Leptos listener proof replays two independent native documents and one same-document Home", () => {
  assert.deepEqual(replay(saved()), { actions: ["initial", "return"], cleanup: true });
});

test("strict JS Leptos projection requires the proof even with no marker and reported zero counts", () => {
  const e = saved();
  // Satisfy the earlier rejection-probe check, without adding fabricated
  // write observations to this partial listener fixture.
  const exportProfile = { ...profile, key: "listener-proof", locale: "en-US", steps: [
    ...profile.steps, { kind: "accepted-write", itemId: "item_2", input: { email: "accepted@example.test", target_price: "1.25" } },
  ] };
  const input = mutationProbeInput(exportProfile);
  const payloadSha256 = createHash("sha256").update(leptosActionProbeBody(exportProfile, input)).digest("hex");
  const before = { outcome: "read", startedAt: 98, finishedAt: 99, alerts: expectedMutationBaseline(exportProfile) };
  e.mutationProbes = { failures: [], before, attempts: [
    ...fallbackProbeKinds.map((kind) => ({ kind })),
    ...leptosActionProbeKinds.map((kind, i) => ({
      kind, method: "POST", path: leptosActionPath, status: 403, failure: null,
      input, payloadSha256, response: { startedAt: 100 + i * 4, finishedAt: 101 + i * 4 },
      readback: { ...structuredClone(before), startedAt: 102 + i * 4, finishedAt: 103 + i * 4 },
    })),
  ] };
  delete e.platformLifecycle;
  delete e.nativeCleanup.probe.resources;
  delete e.nativeCleanup.probe.windowEvents;
  for (const row of e.steps) for (const sample of [row.resourcesAtDOM, row.resources]) {
    sample.unattributed = { ...zero };
    sample.unattributedDetails = [];
  }
  assert.throws(() => projectCase({ evidence: e }, exportProfile, "leptos", { cleanupObservationMs: 250 }),
    /Leptos Window listener proof unavailable/);
});

test("Leptos refuses an asset dispatched before the action even if delivered during it", () => {
  const e = saved();
  const dispatch = event(e, "Network.requestWillBeSent"), body = event(e, "native-response-body");
  dispatch.at = 10.090;
  body.dispatchAt = dispatch.at;
  body.originId = nativeOriginId(event(e, "native-network-observer"), dispatch, 0);
  assert.deepEqual(replay(e), { actions: [], cleanup: false });
});

test("Leptos refuses a terminal resource checkpoint after the journal seal", () => {
  const e = saved();
  e.nativeCleanup.terminalResources.at = e.platformLifecycle.boundaries.endedAt + 1;
  assert.deepEqual(replay(e), { actions: ["initial", "return"], cleanup: false });
});

test("saved verifier enforces different terminal boundaries for listeners and replacement landings", () => {
  const e = saved();
  const desktop = { ...profile, device: "desktop" };
  Object.assign(e, { environment: { ...nativeSettings.profiles.desktop, js: true }, steps: [], failures: [], gaps: [],
    domChecksPassed: false, clock: { origin: "node.performance.now", startedAt: 0 } });
  const verify = () => replayCell({ outcome: "failed", qualificationPassed: false, evidence: e }, desktop, "leptos", {}, {}, () => {}, new Map());
  const { terminalStartedAt, endedAt } = e.platformLifecycle.boundaries;
  for (const at of [terminalStartedAt - 1, endedAt + 1]) {
    e.nativeCleanup.terminalResources.at = at;
    assert.throws(verify, /Leptos terminal resource\/lifecycle seal observations out of order/);
  }
  e.nativeCleanup.terminalResources.at = endedAt - 1;
  e.nativeCleanup.landingResources = e.nativeCleanup.after;
  assert.throws(verify, /Terminal lifecycle\/landing resource observations out of order/);
});

test("Leptos refuses a terminal resource checkpoint before the settle interval elapsed", () => {
  const e = saved();
  e.nativeCleanup.terminalResources.at = e.platformLifecycle.boundaries.terminalStartedAt + settings.observationMs - 1;
  assert.deepEqual(replay(e), { actions: ["initial", "return"], cleanup: false });
});

test("Leptos refuses observations appended after the journal seal", () => {
  const e = saved();
  e.platformLifecycle.events.push({ event: "Runtime.executionContextsCleared", receivedAt: e.requestLedgerEndedAt - 1 });
  assert.deepEqual(replay(e), { actions: [], cleanup: false });
});

test("Leptos refuses cleanup if its Home realm disappears between the checkpoint and the seal", () => {
  const e = saved();
  e.platformLifecycle.events.push({ event: "Runtime.executionContextsCleared", receivedAt: e.platformLifecycle.boundaries.endedAt - 1 });
  assert.deepEqual(replay(e), { actions: ["initial", "return"], cleanup: false });
});

test("Leptos refuses mutually consistent but unrelated observer hashes", () => {
  const e = saved(), unrelated = "d".repeat(64);
  for (const row of e.platformLifecycle.events) {
    if (row.event === "leptos-window-observer") row.sha256 = unrelated;
    if (row.event === "leptos-window-bootstrap") row.scripts[0].sha256 = unrelated;
  }
  assert.deepEqual(replay(e), { actions: [], cleanup: false });
});

for (const [name, change] of [
  ["historical records", (e) => { e.platformLifecycle.events = e.platformLifecycle.events.filter((r) => !r.event.startsWith("leptos-")); }],
  ["previous emitted assets and their original call sites", (e) => {
    const previousGlue = "fa8ee094351a26a476ee1fd20e3bb8d1d11f421a41472d57396204c3c99cdced";
    const previousWasm = "1f27b3a52dc241690fe4efe035756325ede6cac7f7e5f38abeca9cca118b2e22";
    for (const row of e.platformLifecycle.events) {
      if (row.bodySha256 === glue) row.bodySha256 = previousGlue;
      if (row.bodySha256 === wasm) row.bodySha256 = previousWasm;
      if (row.event === "leptos-window-bootstrap") {
        row.scripts[1].sha256 = previousGlue;
        row.scripts[2].sha256 = previousWasm;
      }
      if (row.event === "leptos-window-registration") {
        for (const [i, site] of [1497, 20476, 1475, 797731, 530332, row.eventType === "click" ? 469205 : 469554, 1071530, 1676].entries())
          row.frames[i + 1][2] = site;
      }
    }
  }],
  ["renamed JavaScript claiming a Wasm frame", (e) => { event(e, "leptos-window-bootstrap").scripts[2].scriptLanguage = "JavaScript"; }],
  ["script with an assigned sourceURL", (e) => { event(e, "leptos-window-bootstrap").scripts[1].hasSourceURL = true; }],
  ...[[1, glue, "glue"], [2, wasm, "Wasm"]].map(([script, expected, label]) =>
    [`a different ${label} digest in both body and parsed script`, (e) => {
      for (const row of e.platformLifecycle.events) {
        if (row.bodySha256 === expected) row.bodySha256 = observerHash;
        if (row.event === "leptos-window-bootstrap") row.scripts[script].sha256 = observerHash;
      }
    }]),
  ["changed Wasm body", (e) => { e.platformLifecycle.events.find((r) => r.bodySha256 === wasm).bodySha256 = observerHash; }],
  ["wrong emitted Wasm", (e) => { event(e, "leptos-window-bootstrap").scripts[2].sha256 = observerHash; }],
  ["unproved script context", (e) => { event(e, "leptos-window-registration").uniqueId = "other"; }],
  ["different glue registration site", (e) => { event(e, "leptos-window-registration").frames[2][2]++; }],
  ["different Wasm registration site", (e) => { event(e, "leptos-window-registration").frames[6][2]++; }],
  ["clocks without a common offset", (e) => { e.platformLifecycle.events.at(-1).at += 1; }],
  ["listener in a changed snapshot", (e) => { e.steps[0].resources.unattributedDetails[0].documentTarget[0]++; }],
  ["later Window registration", (e) => { e.platformLifecycle.events.push({ ...event(e, "leptos-window-registration"), registration: 5, receivedAt: 299 }); }],
]) test(`Leptos listener proof refuses ${name}`, () => {
  const e = saved(); change(e);
  assert.deepEqual(replay(e), { actions: [], cleanup: false });
});

for (const [name, change] of [
  ["API pending task", (c) => { c.after.unattributed.pendingTasks = 1; }],
  ["a changed detached form action", (c) => { c.dom.leptosActionSha256 = wasm; }],
  ["matching unrelated action digests", (c) => { c.dom.leptosActionSha256 = c.leptosBeforeActionSha256 = wasm; }],
  ["a missing connected form action", (c) => { delete c.leptosBeforeActionSha256; }],
  ["unattributed extra Window listener", (c) => { c.terminalResources.unattributed.listeners = 3; }],
  ["post-probe resource observation missing", (c) => { delete c.probe.resources; }],
  ["detached root mutated", (c) => { c.probe.immediateSha256 = wasm; }],
  ["unobserved Window callback", (c) => { c.probe.windowEvents.pop(); }],
  ["replacement Home realm", (c) => { c.after.realm = "other"; }],
  ["detached root still owns work", (c) => { c.released.scopes[1].owned.listeners = 1; }],
]) test(`Leptos listeners do not clear Home cleanup with ${name}`, () => {
  const e = saved(); change(e.nativeCleanup);
  assert.deepEqual(replay(e), { actions: ["initial", "return"], cleanup: false });
});
