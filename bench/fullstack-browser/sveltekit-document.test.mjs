import assert from "node:assert/strict";
import test from "node:test";
import { nativeOriginId } from "./cancellations.mjs";
import { replayAstroActionResources, replayAstroDocumentSample, replayLivewireDocumentSample,
  replayNuxtDocumentSample, replaySvelteKitDocumentResources, replaySvelteKitDocumentSample } from "./document-navigation.mjs";
import { livewireObserverSha256, nuxtObserverSha256 } from "./lifecycle.mjs";
import { settleSvelteKitNavigationTimer } from "./journey.mjs";

const router = "a013bd32d197e2f76230fcf737ddfe497cdfeb5a0759aabffc8056ea511326a6", url = "a".repeat(64);

function fixture(clock = false) {
  const realm = { realm: "realm", context: 2, uniqueId: "unique", frame: "frame", loader: "loader", observedAt: 30 };
  const ns = { event: "native-network-observer", namespaceKind: "observer-assigned", observerSession: "ns", targetId: "frame", receivedAt: 1 };
  const d = { event: "Network.requestWillBeSent", frame: realm.frame, loader: realm.loader, request: "request", at: 3, receivedAt: 22,
    path: "/_app/immutable/chunks/Cc7E-Fh2.js", type: "Script", method: "GET", redirectStatus: null, sameDocumentOrigin: true, urlSha256: url };
  const body = { event: "native-response-body", observerSession: ns.observerSession, targetId: ns.targetId, originId: nativeOriginId(ns, d, 0),
    hop: 0, request: d.request, dispatchAt: d.at, frame: d.frame, loader: d.loader, method: d.method, status: 200,
    urlSha256: d.urlSha256, bodySha256: router, bytes: 26000, queuedAt: 26, startedAt: 27, receivedAt: 29 };
  const registrations = [
    ...[18407, 18637, 18731, 20568, 21486, 21751].map((col, i) => ["listeners", i + 1, 1, "window", 2, col, url, router]),
    ...[15694, 16055, 16089, 18812, 20015].map((col, i) => ["listeners", i + 7, 2, "document-element", 2, col, url, router]),
    ["timers", 12, 3, "one-shot-clock", 1, 18304, url, router],
    ...(clock ? [["timers", 13, 4, "one-shot-clock", 2, 19872, url, router]] : []),
  ];
  const sample = { realm: realm.realm, scope: "scope", observer: "sample", at: 40, scriptExecutionEnabled: true, unsupported: [],
    unattributed: { subscriptions: 0, connections: 0, listeners: 11, timers: clock ? 2 : 1, pendingTasks: 0 },
    unattributedDetails: registrations.map(([kind, ...rest]) => ({ kind, documentTarget: rest.slice(0, 3) })) };
  const receipt = { ...realm, observer: "sample", scope: "scope", observedAt: 41, registrations };
  const j = { schema: "native-browser-platform-lifetimes/v2", target: { target: realm.frame }, realms: [realm],
    coverage: { runtime: true, pageFrames: true, pageNetwork: true }, contextConfiguration: { javaScriptEnabled: true },
    boundaries: { startedAt: 2, applicationStartedAt: 10, endedAt: 60 }, events: [ns,
      { event: "Page.frameNavigated", frame: realm.frame, loader: realm.loader, parent: null, receivedAt: 20 },
      { event: "Runtime.executionContextCreated", frame: realm.frame, context: realm.context, uniqueId: realm.uniqueId, default: true, receivedAt: 21 },
      d, { event: "Network.responseReceived", request: d.request, frame: d.frame, loader: d.loader, type: "Script", status: 200, receivedAt: 23 },
      { event: "Network.loadingFinished", request: d.request, receivedAt: 25 }, body] };
  return { j, sample, receipt, body, dispatch: d, window: { start: 35, end: 50, settled: true } };
}

function check({ j, sample, receipt, window }) {
  return replaySvelteKitDocumentSample(j, sample, receipt, window);
}

test("Livewire replay requires the exact served script, caller and Document observer", () => {
  const good = fixture(), { sample, receipt, body, dispatch } = good;
  dispatch.path = "/livewire-3aecfb46/livewire.min.js";
  body.bodySha256 = "7724a616d08bf1339f27f1fe9ce2517bbfa95cd9d0edcfb2b70e78bdb21d312a";
  receipt.observerSha256 = livewireObserverSha256;
  receipt.registrations = [
    ["subscriptions", 1, 2, "document", 0, 17700, url, body.bodySha256, "MutationObserver", 3, 30],
    ["listeners", 4, 2, "document", 12, 34849, url, body.bodySha256, "click", null, 31],
  ];
  Object.assign(sample, { unattributed: { subscriptions: 1, connections: 0, listeners: 1, timers: 0, pendingTasks: 0 },
    unattributedDetails: receipt.registrations.map(([kind, ...rest]) => ({ kind, documentTarget: rest.slice(0, 3) })) });
  const read = ({ j, sample, receipt, window }) => replayLivewireDocumentSample(j, sample, receipt, window.start, window.end);
  assert.deepEqual(read(good), { subscription: { id: 1, target: 2, instance: 3, observedAt: 30 } });
  for (const [name, edit] of [
    ["same event from another caller", x => { x.receipt.registrations[1][5]++; }],
    ["another observer type", x => { x.receipt.registrations[0][8] = "ResizeObserver"; }],
    ["missing observer identity", x => { x.receipt.registrations[0][9] = null; }],
    ["listener pretending its target was the document", x => { x.sample.unattributedDetails[1].documentTarget[2] = "window"; }],
    ["sample from a different context", x => { x.receipt.uniqueId = "foreign"; }],
    ["same URL with another body", x => { x.body.bodySha256 = "b".repeat(64); }],
    ["same script served to another loader", x => { x.body.loader = "foreign"; }],
    ["unaccounted timer", x => { x.sample.unattributed.timers = 1; }],
    ["birth outside the sample", x => { x.receipt.registrations[1][10] = x.sample.at + 1; }],
  ]) {
    const altered = structuredClone(good); edit(altered);
    assert.equal(read(altered), null, name);
  }
  sample.unattributed.timers = 1;
  sample.unattributedDetails.push({ kind: "timers", documentTarget: [5, 6, "one-shot-clock"] });
  receipt.registrations.push(["timers", 5, 6, "one-shot-clock", 12, 84719, url, body.bodySha256, "Timeout", 150, 36]);
  assert.equal(read(good), null, "A known timer cannot qualify an ordinary action or terminal sample");
  const home = (clickedAt) => replayLivewireDocumentSample(good.j, sample, receipt, good.window.start, good.window.end, false, clickedAt);
  assert.ok(home(35));
  assert.equal(home(37), null, "The timer must have started after Home was clicked");
  receipt.registrations.at(-1)[9] = 0;
  assert.equal(home(35), null, "The clock must use the reviewed delay");
  receipt.registrations.at(-1).splice(4, 2, 0, 1580);
  receipt.registrations.at(-1)[9] = 200;
  assert.ok(home(35), "A pinned progress transition clock is allowed during Home cleanup");
  assert.equal(read(good), null);
  receipt.registrations.at(-1)[5]++;
  assert.equal(home(35), null, "A different 200 ms callback is not a progress clock");
});

test("Nuxt binds five exact listener births to one live default context and delivered body", () => {
  const good = fixture(), { sample, receipt, body, dispatch } = good;
  const path = "/marketplace/en-US/item_1";
  dispatch.path = "/_nuxt/B9-1X4L2.js";
  body.bodySha256 = "0f84727c134a00a39162e327bc106ff24e620779b1b891d077b5fe983e46f37e";
  delete receipt.registrations;
  receipt.observerSha256 = nuxtObserverSha256;
  receipt.births = [
    [1, "window", "vite:preloadError", 3, 57169], [1, "window", "popstate", 4, 45396], [1, "window", "pagehide", 4, 45434],
    [2, "network-information", "change", 4, 31944], [3, "document", "visibilitychange", 4, 31979],
  ].map((site, i) => [i + 1, ...site, url, body.bodySha256, 30 + i]);
  Object.assign(sample, { document: { path }, scopes: [{ scope: sample.scope, connected: true }],
    unattributed: { subscriptions: 0, connections: 0, listeners: 5, timers: 0, pendingTasks: 0 },
    unattributedDetails: receipt.births.map((birth) => ({ kind: "listeners", documentTarget: birth.slice(0, 3) })) });
  const read = ({ j, sample, receipt, window }) => replayNuxtDocumentSample(j, sample, receipt, { ...window, path });
  assert.equal(read(good), true);
  for (const [name, edit] of [
    ["same count with a different caller", (x) => { x.receipt.births[0][5]++; }],
    ["same count with another event", (x) => { x.receipt.births[1][3] = "load"; }],
    ["wrong script hash", (x) => { x.receipt.births[0][7] = "b".repeat(64); }],
    ["different downloaded body", (x) => { x.body.bodySha256 = "b".repeat(64); }],
    ["same body in a different loader", (x) => { x.body.loader = "foreign"; }],
    ["different context", (x) => { x.receipt.uniqueId = "foreign"; }],
    ["detached app scope", (x) => { x.sample.scopes[0].connected = false; }],
    ["old observer", (x) => { x.receipt.observerSha256 = "b".repeat(64); }],
    ["destroyed context", (x) => { x.j.events.push({ event: "Runtime.executionContextDestroyed", context: 2, receivedAt: 35 }); }],
    ["timer", (x) => { x.sample.unattributed.timers = 1; }],
  ]) {
    const altered = structuredClone(good); edit(altered);
    assert.equal(read(altered), false, name);
  }
});

test("Astro admits only its seven exact live document registrations", () => {
  const bodySha256 = "66a6c95bd79142c05edb86db0c10b4306d2e7549985150be120c005b47e41865";
  function astro() {
    const input = fixture();
    input.dispatch.path = "/_astro/ClientRouter.astro_astro_type_script_index_0_lang.DEtyyQH2.js";
    input.body.bodySha256 = bodySha256;
    const sites = [
      ["window", 12034], ["window", 12065], ["window", 12092], ["window", 12164], ["window", 12276],
      ["document", 12976], ["document", 13581],
    ];
    input.receipt.registrations = sites.map(([target, column], i) => ["listeners", i + 1, target === "window" ? 1 : 2, target, 0, column]);
    input.receipt.scriptSha256 = bodySha256;
    input.receipt.urlSha256 = url;
    input.sample.unattributed.listeners = 7;
    input.sample.unattributed.timers = 0;
    input.sample.unattributedDetails = input.receipt.registrations.map(([kind, ...rest]) => ({ kind, documentTarget: rest.slice(0, 3) }));
    return input;
  }
  const read = ({ j, sample, receipt, window }) => replayAstroDocumentSample(j, sample, receipt, window);
  assert.equal(read(astro()), true);
  for (const change of [
    ({ body }) => { body.bodySha256 = "b".repeat(64); },
    ({ receipt }) => { receipt.registrations[0][5]++; },
    ({ receipt }) => { receipt.registrations[0][2] = 2; },
    ({ receipt }) => { receipt.registrations.pop(); },
    ({ sample }) => { sample.unattributed.timers = 1; },
    ({ sample }) => { sample.unattributedDetails.pop(); },
    ({ receipt }) => { receipt.loader = "other"; },
    ({ j }) => { j.events.push({ event: "Runtime.executionContextDestroyed", context: 2, uniqueId: "unique", receivedAt: 40 }); },
  ]) {
    const input = astro();
    change(input);
    assert.equal(read(input), false);
  }
  const { j, sample, receipt } = astro();
  const docPath = "/marketplace/en-US/item_1";
  const clean = { subscriptions: 0, connections: 0, listeners: 0, timers: 0, pendingTasks: 0 };
  const row = (id, t, inventory) => {
    const scope = inventory.at(-1);
    const scopes = inventory.map((name) => ({ scope: name, connected: name === scope, owned: clean }));
    const snapshot = (key, at) => ({ ...sample, scope, scopes, at, observer: id + key, document: { path: docPath } });
    const a = snapshot("-dom", t + 1), b = snapshot("-settled", t + 3);
    j.documents.push({ observer: id, path: docPath, scope, realm: receipt.realm, frame: receipt.frame, loader: receipt.loader,
      identityObservation: { uniqueId: receipt.uniqueId } });
    return { action: { id, path: docPath }, dom: { observer: id }, dispatchStartedAt: t, resourcesAtDOM: a, resources: b,
      astroRuntimeAtDOM: { ...receipt, scope, observer: a.observer, observedAt: t + 2 },
      astroRuntimeResources: { ...receipt, scope, observer: b.observer, observedAt: t + 4 } };
  };
  j.documents = [];
  const rows = [row("a", 35, ["first"]), row("b", 40, ["first", "second"]), row("c", 45, ["first", "second", "third"])];
  const before = structuredClone({ ...rows.at(-1).resources, at: 50, observer: "before-home" });
  const cleanup = { before, navigation: { at: 55 } };
  const replay = () => replayAstroActionResources(j, rows, cleanup, 7);
  assert.deepEqual(replay(), ["a", "b", "c"]);
  before.unattributed.timers = 1;
  assert.deepEqual(replay(), [], "Home may not discard an unknown timer from the old document");
  before.unattributed.timers = 0;
  rows[2].astroRuntimeAtDOM.observedAt = 49.5;
  assert.deepEqual(replay(), [], "the DOM receipt must precede the settled snapshot");
  rows[2].astroRuntimeAtDOM.observedAt = 47;
  for (const state of [rows[2].resourcesAtDOM, rows[2].resources]) state.scopes = state.scopes.slice(1);
  assert.deepEqual(replay(), [], "a retained scope cannot disappear from both reads");
});

test("accepts reviewed document registrations from their exact delivered module", () => {
  assert.equal(check(fixture()), true);
});

test("accepts a reviewed navigation timer while navigating, never at settle", () => {
  const input = fixture(true);
  assert.equal(check(input), false);
  input.window.settled = false;
  assert.equal(check(input), true);
});

function actionTimerFixture({ earlyWakeMs = 0 } = {}) {
  function pair(at, clock) {
    const { sample, receipt } = fixture(clock);
    sample.observer = receipt.observer = String(at);
    sample.at = at; receipt.observedAt = at + 1;
    sample.document = { path: "/marketplace/en-US/item_2" };
    sample.scopes = [{ scope: sample.scope, connected: true, owned: { listeners: 1 } }];
    return [sample, receipt];
  }
  const [first, firstReceipt] = pair(40, true), [before, receipt] = pair(50, true);
  const [after, afterReceipt] = pair(302, false);
  const { j } = fixture();
  j.observationFailures = [];
  j.contextConfiguration.svelteKitData = true;
  delete j.boundaries.endedAt;
  const row = { dispatchStartedAt: 35, resourcesAtDOM: first, svelteKitRuntimeAtDOM: firstReceipt,
    resources: before, svelteKitRuntimeResources: receipt, timing: { settledObservedMs: 4 } };
  const calls = [];
  let now = 52;
  const resources = { checkpoint: async () => { calls.push("checkpoint"); now = after.at; return after; } };
  const lifecycle = { snapshot: () => structuredClone({ ...j, events: j.events.filter((e) => e.receivedAt <= now) }),
    svelteKitResourceReceipt: async () => {
      calls.push("receipt"); now = Math.max(now, afterReceipt.observedAt); return afterReceipt;
    } };
  const clock = { now: () => now, pause: async (ms) => { calls.push(ms); now += ms - (calls.length === 1 ? earlyWakeMs : 0); } };
  return { row, j, before, receipt, after, afterReceipt, calls, resources,
    settle(deadline = 400) { return settleSvelteKitNavigationTimer(row, resources, lifecycle, deadline, clock); } };
}

test("one post-timing SvelteKit check observes the exact router timer disappear", async () => {
  const f = actionTimerFixture(), { row, j, before, receipt, after, afterReceipt, calls } = f;
  const transient = structuredClone([row.timing, row.resourcesAtDOM, row.svelteKitRuntimeAtDOM]);
  const journal = { ...j, boundaries: { ...j.boundaries, endedAt: 400 } };
  const window = { start: 40, end: 400, settled: true };
  assert.equal(replaySvelteKitDocumentSample(journal, before, receipt, window), false);
  await f.settle();
  assert.deepEqual(calls, [248, "checkpoint", "receipt"]);
  assert.deepEqual([row.timing, row.resourcesAtDOM, row.svelteKitRuntimeAtDOM], transient);
  assert.equal(row.resources, before);
  assert.equal(row.svelteKitRuntimeResources, receipt);
  assert.deepEqual(row.svelteKitTimerReread, { sample: after, receipt: afterReceipt });
  assert.equal(replaySvelteKitDocumentSample(journal, row.svelteKitTimerReread.sample, row.svelteKitTimerReread.receipt, window), true);
});

test("an early wake still gives the SvelteKit timer its full observation interval", async () => {
  const f = actionTimerFixture({ earlyWakeMs: 0.25 });
  await f.settle();
  assert.deepEqual(f.calls, [248, 1, "checkpoint", "receipt"]);
  assert.equal(f.row.resources, f.before);
  assert.equal(f.row.svelteKitTimerReread.sample, f.after);
});

test("SvelteKit timer settlement never substitutes changed or late evidence", async () => {
  const checked = [248, "checkpoint", "receipt"];
  for (const [label, change, calls] of [
    ["unreviewed call site", (f) => {
      f.receipt.registrations.at(-1)[5]++;
      f.row.svelteKitRuntimeAtDOM.registrations.at(-1)[5]++;
    }, []],
    ["new timer identity before settlement", (f) => {
      f.receipt.registrations.at(-1)[1] = f.before.unattributedDetails.at(-1).documentTarget[0] = 99;
    }, []],
    ["already settled", (f) => {
      f.before.unattributed = f.after.unattributed;
      f.before.unattributedDetails = f.after.unattributedDetails;
      f.receipt.registrations = f.afterReceipt.registrations;
    }, []],
    ["missing delivered router proof", (f) => { f.j.events = f.j.events.filter((e) => e.event !== "native-response-body"); }, []],
    ["no time before deadline", () => 300, []],
    ["surviving timer", (f) => {
      f.after.unattributed = f.before.unattributed;
      f.after.unattributedDetails = f.before.unattributedDetails;
      f.afterReceipt.registrations = f.receipt.registrations;
    }, checked],
    ["new owned count", (f) => { f.after.scopes[0].owned.listeners++; }, checked],
    ["new registration", (f) => { f.afterReceipt.registrations[0][5]++; }, checked],
    ["changed scope", (f) => { f.after.scope = f.afterReceipt.scope = "other"; }, checked],
    ["changed realm", (f) => { f.after.realm = f.afterReceipt.realm = "replacement"; }, checked],
    ["same-loader history change", (f) => {
      f.j.events.push({ event: "Page.navigatedWithinDocument", frame: "frame", loader: "loader", receivedAt: 301 });
    }, checked],
    ["late receipt", (f) => { f.afterReceipt.observedAt = 400; }, checked],
  ]) {
    const f = actionTimerFixture();
    const deadline = change(f);
    await f.settle(deadline);
    assert.deepEqual(f.calls, calls, label);
    assert.equal(f.row.resources, f.before, label);
    assert.equal(f.row.svelteKitRuntimeResources, f.receipt, label);
    assert.equal(Object.hasOwn(f.row, "svelteKitTimerReread"), false, label);
  }
});

test("a stalled SvelteKit resource reread fails at the original action deadline", async () => {
  const f = actionTimerFixture();
  f.resources.checkpoint = () => new Promise(() => {});
  await assert.rejects(f.settle(301), /SvelteKit resource checkpoint exceeded the action deadline/);
  assert.equal(f.row.resources, f.before);
  assert.equal(f.row.svelteKitRuntimeResources, f.receipt);
});

test("removing a produced SvelteKit reread cannot qualify its original active timer", async () => {
  const f = actionTimerFixture(), { row, j, before } = f;
  row.action = { id: "show-all", path: before.document.path };
  row.dom = { scope: before.scope };
  await f.settle();
  j.boundaries.endedAt = 400;
  const e = { architecture: "sveltekit", platformLifecycle: j, steps: [row], nativeCleanup: { before: { at: 390 } } };
  const replay = () => replaySvelteKitDocumentResources(e, { js: true, steps: [row.action] },
    { actionTimeoutMs: 350, observationMs: 250 }, "sveltekit");
  assert.deepEqual(replay(), { actions: [row.action.id], cleanup: false });
  delete row.svelteKitTimerReread;
  assert.deepEqual(replay(), { actions: [], cleanup: false });
});

test("saved SvelteKit rereads must prove the original checkpoint and full wait", async (t) => {
  for (const [label, change, passed] of [
    ["exact timer disappears after the full wait", () => {}, true],
    ["ordinary two-sample row settles without a reread", ({ row, after, afterReceipt }) => {
      after.at = 60; afterReceipt.observedAt = 61;
      row.resources = after;
      row.svelteKitRuntimeResources = afterReceipt;
      delete row.svelteKitTimerReread;
    }, true],
    ["original checkpoint has an unknown task", ({ before }) => {
      before.unattributed.pendingTasks++;
      before.unattributedDetails.push({ kind: "pendingTasks" });
    }, false],
    ["only 10 ms elapsed from the original checkpoint", ({ after, afterReceipt }) => { after.at = 60; afterReceipt.observedAt = 61; }, false],
    ["later sample absent", ({ row }) => { delete row.svelteKitTimerReread.sample; }, false],
    ["later receipt absent", ({ row }) => { delete row.svelteKitTimerReread.receipt; }, false],
    ["original receipt absent", ({ row }) => { delete row.svelteKitRuntimeResources; }, false],
    ["reread receipt reaches the action deadline", ({ afterReceipt }) => { afterReceipt.observedAt = 385; }, false],
    ["original sample not from this action", ({ before, receipt }) => { before.at = 34; receipt.observedAt = 35; }, false],
    ["original sample has a different timer identity", ({ before, receipt }) => {
      receipt.registrations.at(-1)[1] = before.unattributedDetails.at(-1).documentTarget[0] = 99;
    }, false],
    ["the live URL changed between samples", ({ j }) => {
      j.events.push({ event: "Page.navigatedWithinDocument", frame: "frame", loader: "loader", receivedAt: 100 });
    }, false],
    ["another resource changed", ({ after }) => { after.scopes[0].owned.listeners++; }, false],
  ]) await t.test(label, () => {
    const f = actionTimerFixture(), { row, j, before, after, afterReceipt } = f;
    j.boundaries.endedAt = 400;
    row.action = { id: "show-all", path: before.document.path };
    row.dom = { scope: before.scope };
    row.svelteKitTimerReread = { sample: after, receipt: afterReceipt };
    change(f);
    const e = { architecture: "sveltekit", platformLifecycle: j, steps: [row], nativeCleanup: { before: { at: 390 } } };
    const replay = replaySvelteKitDocumentResources(e, { js: true, steps: [row.action] },
      { actionTimeoutMs: 350, observationMs: 250 }, "sveltekit");
    assert.deepEqual(replay, { actions: passed ? [row.action.id] : [], cleanup: false });
  });
});

test("a later navigation gets a fresh short timer without changing the document listeners", () => {
  const { j } = fixture(true);
  j.contextConfiguration.svelteKitData = true;
  j.observationFailures = [];
  const path = "/marketplace/en-US/item_1";
  const zero = { subscriptions: 0, connections: 0, listeners: 0, timers: 0, pendingTasks: 0 };
  function pair(at, id) {
    const { sample, receipt } = fixture(id !== null);
    sample.observer = receipt.observer = String(at);
    sample.at = at; receipt.observedAt = at + 1;
    sample.document = { path }; sample.scopes = [{ scope: sample.scope, connected: true, owned: { ...zero } }];
    if (id !== null) receipt.registrations.at(-1)[1] = sample.unattributedDetails.at(-1).documentTarget[0] = id;
    return [sample, receipt];
  }
  function step(dispatchStartedAt, id) {
    const [resourcesAtDOM, svelteKitRuntimeAtDOM] = pair(dispatchStartedAt + 1, id);
    const [resources, svelteKitRuntimeResources] = pair(dispatchStartedAt + 3, null);
    return { action: { id: String(id), path }, dispatchStartedAt, dom: { scope: resources.scope },
      resourcesAtDOM, svelteKitRuntimeAtDOM, resources, svelteKitRuntimeResources };
  }
  const steps = [step(35, 13), step(45, 14)], nativeCleanup = { before: { at: 50 } };
  const profile = { js: true, steps: steps.map((r) => r.action) };
  const replay = () => replaySvelteKitDocumentResources({ architecture: "sveltekit", platformLifecycle: j, steps, nativeCleanup },
    profile, { actionTimeoutMs: 15 }, "sveltekit");
  assert.deepEqual(replay(), { actions: ["13", "14"], cleanup: false });
  steps[1].resourcesAtDOM.unattributedDetails[0].documentTarget[0] = steps[1].svelteKitRuntimeAtDOM.registrations[0][1] = 99;
  assert.deepEqual(replay(), { actions: [], cleanup: false });
});

test("SvelteKit Home cleanup needs a live realm and a unique empty retired scope through the seal", () => {
  const { j } = fixture();
  j.contextConfiguration.svelteKitData = true;
  j.observationFailures = [];
  Object.assign(j.boundaries, { terminalStartedAt: 59, endedAt: 78 });
  j.target.context = "browser-context";
  const inventory = { event: "Target.getTargets", phase: "terminal", startedAt: 69, receivedAt: 70,
    targets: [{ target: "frame", context: "browser-context", type: "page", path: "/", scheme: "http:", urlSha256: url }],
    observedContexts: [{ context: 2, uniqueId: "unique", frame: "frame", default: true }] };
  j.events.push(inventory);
  const path = "/marketplace/en-US/item_1";
  const zero = { subscriptions: 0, connections: 0, listeners: 0, timers: 0, pendingTasks: 0 };
  function pair(at, home = false, clock = false) {
    const { sample, receipt } = fixture(clock);
    sample.observer = receipt.observer = String(at);
    sample.at = at; receipt.observedAt = at + 1;
    sample.scope = receipt.scope = home ? "home" : "item";
    sample.document = { path: home ? "/" : path };
    sample.scopes = [{ scope: sample.scope, connected: true, owned: zero }];
    if (home) sample.scopes.push({ scope: "item", connected: false, owned: zero });
    return [sample, receipt];
  }
  const [resourcesAtDOM, svelteKitRuntimeAtDOM] = pair(37), [resources, svelteKitRuntimeResources] = pair(40);
  const action = { id: "initial", path };
  const steps = [{ action, dispatchStartedAt: 35, dom: { scope: "item" }, resourcesAtDOM, svelteKitRuntimeAtDOM, resources, svelteKitRuntimeResources }];
  const [before, svelteKitRuntimeBefore] = pair(43), [after, svelteKitRuntimeAfter] = pair(48, true);
  const [released, svelteKitRuntimeReleased] = pair(50, true), [svelteKitSettledResources, svelteKitRuntimeSettled] = pair(66, true);
  j.documents = [{ path: "/", observer: "earlier-parser-observer", scope: "home", realm: "realm", frame: "frame", loader: "loader", observedAt: 50,
    identityObservation: { documentSha256: url, uniqueId: "unique", startedAt: 51, finishedAt: 52 } }];
  const sha256 = "f".repeat(64);
  const nativeCleanup = { before, svelteKitRuntimeBefore, after, svelteKitRuntimeAfter, released, svelteKitRuntimeReleased,
    svelteKitSettledResources, svelteKitRuntimeSettled, navigation: { via: "native-header-link", path: "/", at: 46 },
    retired: { probeAvailable: true, scope: "item", connected: false, owned: zero }, dom: { scope: "item" },
    probe: { kind: "retired-page-event", scope: "item", owned: zero, afterResources: zero, beforeSha256: sha256,
      immediateSha256: sha256, afterSha256: sha256, dispatched: [], requests: [], errors: [], at: 53, afterAt: 58 } };
  const replay = () => replaySvelteKitDocumentResources({ architecture: "sveltekit", platformLifecycle: j, nativeCleanup, steps },
    { js: true, steps: [action] }, { actionTimeoutMs: 15, observationMs: 5, maxCleanupMs: 15 }, "sveltekit");
  assert.deepEqual(replay(), { actions: ["initial"], cleanup: true });
  const ordinary = steps[0];
  const [transient, transientReceipt] = pair(35.5, false, true), [settled, settledReceipt] = pair(36.5, false, true);
  const [sample, receipt] = pair(41.5);
  steps[0] = { ...ordinary, timing: { settledObservedMs: 0.5 }, resourcesAtDOM: transient, svelteKitRuntimeAtDOM: transientReceipt,
    resources: settled, svelteKitRuntimeResources: settledReceipt, svelteKitTimerReread: { sample, receipt } };
  assert.deepEqual(replay(), { actions: ["initial"], cleanup: true });
  delete steps[0].svelteKitTimerReread;
  assert.deepEqual(replay(), { actions: [], cleanup: false });
  steps[0] = ordinary;
  for (const dispatched of [["submit"], undefined, ""]) {
    nativeCleanup.probe.dispatched = dispatched;
    assert.deepEqual(replay(), { actions: ["initial"], cleanup: false });
  }
  nativeCleanup.probe.dispatched = [];
  inventory.targets[0].scheme = "https:";
  assert.deepEqual(replay(), { actions: ["initial"], cleanup: false });
  inventory.targets[0].scheme = "http:";
  inventory.targets[0].urlSha256 = "b".repeat(64);
  assert.deepEqual(replay(), { actions: ["initial"], cleanup: false });
  inventory.targets[0].urlSha256 = url;
  const scopes = svelteKitSettledResources.scopes;
  svelteKitSettledResources.scopes = scopes.slice(0, 1);
  assert.deepEqual(replay(), { actions: ["initial"], cleanup: false });
  svelteKitSettledResources.scopes = [...scopes, { scope: "home", connected: false, owned: { ...zero, listeners: 1 } }];
  assert.deepEqual(replay(), { actions: ["initial"], cleanup: false });
  svelteKitSettledResources.scopes = scopes;
  j.events.pop();
  assert.deepEqual(replay(), { actions: ["initial"], cleanup: false });
  j.events.push(inventory);
  inventory.observedContexts[0].uniqueId = "other";
  assert.deepEqual(replay(), { actions: ["initial"], cleanup: false });
  inventory.observedContexts[0].uniqueId = "unique";
  j.events.push({ event: "Target.targetDestroyed", target: "frame", receivedAt: 72 });
  assert.deepEqual(replay(), { actions: ["initial"], cleanup: false });
  j.events.pop();
  j.events.push({ event: "Runtime.executionContextDestroyed", context: 2, uniqueId: "unique", receivedAt: 74 });
  assert.deepEqual(replay(), { actions: ["initial"], cleanup: false });
});

for (const [label, change] of [
  ["unknown call site", ({ receipt }) => { receipt.registrations[0][5]++; }],
  ["computed observer ID", ({ receipt }) => { receipt.observer = "another"; }],
  ["a different realm", ({ receipt }) => { receipt.uniqueId = "other"; }],
  ["a destroyed realm", ({ j }) => { j.events.push({ event: "Runtime.executionContextDestroyed", context: 2, receivedAt: 40.5 }); }],
  ["a target substituted in one observation", ({ sample }) => { sample.unattributedDetails[0].documentTarget[1] = 99; }],
  ["a split Window identity", ({ sample, receipt }) => { sample.unattributedDetails[0].documentTarget[1] = receipt.registrations[0][2] = 99; }],
  ["a repeated registration", ({ sample, receipt }) => {
    sample.unattributedDetails[1] = sample.unattributedDetails[0];
    receipt.registrations[1] = receipt.registrations[0];
  }],
  ["an unrelated pending task", ({ sample }) => { sample.unattributed.pendingTasks++; }],
  ["body from a different loader", ({ body }) => { body.loader = "other"; }],
  ["module delivered after the sample", ({ body }) => { body.receivedAt = 41; }],
  ["request for another URL", ({ dispatch }) => { dispatch.urlSha256 = "b".repeat(64); }],
  ["unreviewed module bytes", ({ body }) => { body.bodySha256 = "c".repeat(64); }],
  ["receipt outside its action", ({ receipt }) => { receipt.observedAt = 51; }],
]) {
  test(`refuses ${label}`, () => {
    const input = fixture();
    change(input);
    assert.equal(check(input), false);
  });
}
