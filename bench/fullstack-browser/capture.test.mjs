// Hostile apparatus tests. No manufactured positive oracle capture is used.
import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { records } from "../marketplace/fixtures.mjs";
import { createBrowserPlan } from "../workloads/browser.mjs";
import { candidates, emptyCells, settings, sha256 } from "./contract.mjs";
import { exportBrowserCaptures, oracleSettings, projectRequest, projectCase, releasedLivewireForm } from "./capture.mjs";
import { createBindingArtifact } from "./binding-artifact.mjs";
import { fallbackProbeKinds, leptosActionPath, leptosActionProbeBody, leptosActionProbeKinds, mutationProbeInput, nuxtSubmitMissing } from "./navigation.mjs";
import { replayJSReplacement } from "./document-navigation.mjs";
import { reconcileRequests } from "./ledger.mjs";
import { openEvidence } from "./native-evidence.mjs";
import { cellReader } from "./cell-records.mjs";
import { replayCell, validateSaved } from "./verify.mjs";
import { validatePlatformRetirement } from "./lifecycle.mjs";
import { beginBindingWindow } from "./binding-window.mjs";
import { dispatch } from "./journey.mjs";
import { mutationProbes } from "./probes.mjs";
import { chromium } from "@playwright/test";
import { performance } from "node:perf_hooks";

const fixture = records(), plan = createBrowserPlan({ records: fixture });
const summary = () => ({ effectivePlan: plan, settings, cells: emptyCells(plan), images: {}, code: { diagnostic: true }, browser: null });

// Projection-only scaffolding, deliberately not a valid journey/oracle capture.
function projectionEvidence() {
  const zero = { subscriptions: 0, connections: 0, listeners: 0, timers: 0, pendingTasks: 0 };
  let at = 0;
  const sample = () => ({ startedAt: ++at, finishedAt: at, error: null, snapshot: { schema: "native-browser-upstream-counters/v1", ledger: "unit-only", events: [] } });
  const upstreamLedger = { schema: "native-browser-upstream-ledger/v1", baseline: sample(),
    phases: ["initial-store", ...plan.cases[0].steps.map((s) => s.id), "mutation-probes", "cleanup"].map((phase) => ({ phase, before: sample(), after: sample() })) };
  at += 1000; upstreamLedger.terminal = sample();
  return { functionalChecksPassed: true, failures: [], gaps: [], clock: { origin: "node.performance.now", startedAt: 1 },
    provenance: { stillSameProcess: true }, resourceBaseline: { unattributed: zero, scopes: [{ owned: zero }] }, steps: [], requestLedger: [], networkFailures: [], runtimeErrors: [], upstreamLedger,
    nativeCleanup: { outcome: "observed", requests: [], dom: {}, retired: { owned: zero }, released: {},
      probe: { beforeSha256: "same", immediateSha256: "same", afterSha256: "same", requests: [], errors: [], afterResources: zero } } };
}
test("final raw requests cannot disappear behind a positive projection", () => {
  const evidence = projectionEvidence(), project = () => projectCase({ evidence }, plan.cases[0], "corten", settings);
  project();
  evidence.requestLedger.push({ id: "unassigned-late-post", method: "POST", path: "/api/marketplace/item_1", status: null,
    completed: false, failure: "net::ERR_ABORTED", captureError: "body unavailable" });
  assert.throws(project, /request|ledger/i);
});
test("projection recomputes final upstream coverage rather than trusting an earlier pass", () => {
  const evidence = projectionEvidence();
  evidence.upstreamReconciliation = { outcome: "reconciled" };
  evidence.upstreamLedger.terminal.snapshot.events.push({ request: "late", id: "item_1", status: 200, started: 1, completed: null, cancelled: null });
  assert.throws(() => projectCase({ evidence }, plan.cases[0], "corten", settings), /upstream/i);
});

test("Hotwire projection refuses a claimed pass without native resource ownership", () => {
  const profile = plan.cases[0], evidence = { ...projectionEvidence(), architecture: "hotwire" };
  assert.equal(profile.js, true);
  assert.throws(() => projectCase({ evidence }, profile, "rails", settings), /Hotwire resource checkpoints unavailable/);
});

test("Livewire form retirement does not supply missing document registration proof", () => {
  const profile = plan.cases[0], e = projectionEvidence();
  assert.equal(profile.js, true);
  e.architecture = "livewire";
  const { unattributed: counts } = e.resourceBaseline, scope = "item", realm = "realm";
  const form = { method: "POST", action: "/marketplace/en-US/item_1", fields: ["email", "target_price"], enhancement: null };
  const dom = { observer: "connected", scope, url: { path: form.action }, page: {}, native: { components: ["alert", "other"],
    form: { ...form, binding: "wire:submit", component: "alert", updatePath: "/livewire-0123abcd/update" } } };
  e.steps = [{ at: 20, action: profile.steps.at(-1), dom, resourcesAtDOM: { scope },
    resources: { unattributed: counts, unsupported: [] }, requests: [], failures: [], lifecycleFailures: [], errors: [],
    upstream: { started: 0, completed: 0, cancelled: 0, pending: 0, events: [] } }];
  const sample = (at, connected) => ({ at, component: "alert", scope, connected, registered: connected });
  const hash = "a".repeat(64), landing = { realm, scope: "home" };
  e.nativeCleanup = { ...e.nativeCleanup, detachedAt: 31, before: { scope, realm, at: 28 }, after: landing, released: { ...landing, at: 32 },
    navigation: { at: 30, via: "native-header-link", path: "/" },
    livewireForm: { before: sample(29, true), released: sample(33, false), final: sample(40, false) },
    retired: { scope, owned: counts, connected: false },
    probe: { ...e.nativeCleanup.probe, scope, owned: counts, at: 35, afterAt: 41, livewireSubmit: true, livewireNativeHandlerAbsent: true,
      beforeSha256: hash, immediateSha256: hash, afterSha256: hash },
    dom: { observer: "detached", scope, path: form.action, page: {}, error: null, form, components: ["alert", "other"],
      livewireDeclaration: true, enhancementUnavailable: true } };
  const project = () => projectCase({ evidence: e }, profile, "laravel", { ...oracleSettings(settings), cleanupObservationMs: 5 });
  assert.equal(releasedLivewireForm(e.nativeCleanup, dom, 5), true);
  assert.throws(project, /Livewire document registration proof unavailable/);
});

test("Leptos projection requires the same exact server-action refusals as saved replay", () => {
  const profile = plan.cases.find((p) => p.js && p.source === "fixture"), evidence = projectionEvidence();
  const project = () => projectCase({ evidence }, profile, "leptos", settings);
  assert.throws(project, /Leptos server-action rejection probes/);
  const input = mutationProbeInput(profile), payloadSha256 = sha256(leptosActionProbeBody(profile, input));
  const accepted = profile.steps.find((step) => step.kind === "accepted-write");
  const before = { outcome: "read", startedAt: 98, finishedAt: 99,
    alerts: [{ item_id: accepted.itemId, email: accepted.input.email, target_minor: 125 }] };
  const attempts = [...fallbackProbeKinds.map((kind) => ({ kind })), ...leptosActionProbeKinds.map((kind, i) => ({
    kind, method: "POST", path: leptosActionPath, status: 403, failure: null, input, payloadSha256,
    response: { startedAt: 100 + i * 4, finishedAt: 101 + i * 4 },
    readback: { ...structuredClone(before), startedAt: 102 + i * 4, finishedAt: 103 + i * 4 },
  }))];
  evidence.mutationProbes = { failures: [], before, attempts };
  // The exact probes clear the write gate, but this fixture has no listener proof.
  assert.throws(project, /Leptos Window listener proof unavailable/);
  attempts.at(-1).readback.startedAt = before.startedAt;
  assert.throws(project, /Leptos server-action rejection probes/);
  attempts.at(-1).readback.startedAt = 106;
  attempts.at(-1).status = 200;
  assert.throws(project, /Leptos server-action rejection probes/);
  attempts.at(-1).status = 403;
  attempts.at(-1).readback.alerts = [];
  assert.throws(project, /Leptos server-action rejection probes/);
  for (const row of attempts.slice(-2)) row.readback.alerts = [];
  before.alerts = [];
  assert.throws(project, /Leptos server-action rejection probes/);
});

const nuxtRegistrationMissing = "Nuxt document registration and retirement proof unavailable";
function sealedCell(folder, app) {
  const reader = openEvidence(folder), saved = JSON.parse(readFileSync(join(folder, "summary.json"), "utf8"));
  assert.equal(saved.native.manifest.sha256, reader.manifest.sha256);
  const index = saved.effectivePlan.cases.findIndex((p) => p.key === "fixture-en-US-desktop-js");
  const profile = saved.effectivePlan.cases[index];
  return { index, profile, app, saved, cell: cellReader(saved, reader)(saved.cells[app][index], app) };
}
const sealedNuxtCell = (folder) => sealedCell(folder, "nuxt");

function livewireCaptureAgreement(folder) {
  const { index, profile, app, saved, cell } = sealedCell(folder, "laravel");
  assert.equal(cell.outcome, "captured");
  assert.ok(cell.evidence.steps.some((row) => row.resources.unattributed.listeners > 0));
  assert.equal(cell.evidence.nativeCleanup.probe.livewireNativeHandlerAbsent, true);
  const raw = { ...saved, cells: emptyCells(saved.effectivePlan) };
  const project = (value) => {
    raw.cells[app][index] = value;
    return exportBrowserCaptures(raw, fixture).captures[app].cases[index];
  };
  const replay = (value) => replayCell(value, profile, app, saved, fixture, () => {}, new Map());
  assert.equal(replay(cell).requestOutcome, "reconciled");
  const capture = project(cell);
  assert.equal(capture.outcome, "captured", capture.reason);
  assert.deepEqual(capture.cleanup.dom.form, capture.steps.at(-1).dom.form);
  assert.equal(capture.cleanup.dom.form.enhancement.transport, "livewire");
  assert.equal(cell.evidence.nativeCleanup.dom.form.enhancement, null);
  for (const corrupt of [
    (e) => { delete e.steps[0].livewireRuntimeResources; },
    (e) => { delete e.nativeCleanup.livewireRuntimeSettled; },
    (e) => { delete e.nativeCleanup.probe.livewireNativeHandlerAbsent; },
  ]) {
    const invalid = structuredClone(cell);
    corrupt(invalid.evidence);
    assert.throws(() => replay(invalid), /Livewire document registration proof unavailable/);
    const strict = project(invalid);
    assert.equal(strict.outcome, "unsupported");
    assert.equal(strict.reason, "Livewire document registration proof unavailable");
  }
}

test("a native Livewire cell captures proven release and a lost observer teardown replays only as failed", {
  skip: process.env.CORTEN_NATIVE_LIVEWIRE !== "1" && "requires opt-in production Laravel Docker build and Chromium",
  timeout: 20 * 60_000,
}, async (t) => {
  const { run } = await import("./run.mjs");
  const scratch = mkdtempSync(join(tmpdir(), "corten-livewire-submit-refusal-"));
  t.after(() => rmSync(scratch, { recursive: true, force: true }));
  const key = "fixture-en-US-desktop-js";
  const runCell = async (folder) => {
    const summary = await run(["w1", "--build", "--out", folder, "--apps", "laravel", "--cases", key]);
    assert.deepEqual(summary.failures, []);
    assert.equal(summary.builds.laravel?.passed, true, summary.builds.laravel?.error);
    return summary;
  };
  const positive = join(scratch, "livewire-cleanup");
  await runCell(positive);
  livewireCaptureAgreement(positive);
  const launch = chromium.launch.bind(chromium);
  let lost = 0;
  t.mock.method(chromium, "launch", async (...args) => {
    const browser = await launch(...args), create = browser.newContext.bind(browser);
    t.mock.method(browser, "newContext", async (...args) => {
      const context = await create(...args), attach = context.newCDPSession.bind(context);
      t.mock.method(context, "newCDPSession", async (...args) => {
        const session = await attach(...args), send = session.send.bind(session);
        let world, observer;
        t.mock.method(session, "send", async (method, params) => {
          if (method === "Runtime.callFunctionOn" && observer && params.objectId === observer) {
            lost++;
            throw new Error("Injected unconfirmed Livewire teardown");
          }
          const reply = await send(method, params);
          if (method === "Page.createIsolatedWorld" && params.worldName === "corten-livewire-submit") world = reply.executionContextId;
          if (method === "Runtime.evaluate" && world && params.contextId === world && params.objectGroup?.startsWith("livewire-submit-"))
            observer = reply.result?.objectId;
          return reply;
        });
        return session;
      });
      return context;
    });
    return browser;
  });
  const folder = join(scratch, "livewire-submit-refusal");
  const summary = await runCell(folder);
  const { cell } = sealedCell(folder, "laravel"), row = cell.evidence.steps.at(-1);
  assert.equal(lost, 1, "the real Laravel form observer was not armed and interrupted exactly once");
  assert.equal(cell.outcome, "failed");
  assert.equal(cell.qualificationPassed, false);
  assert.equal(cell.evidence.cleanup.contextClosed, true);
  assert.equal(cell.evidence.platformLifecycle.boundaries.terminalStartedAt, undefined);
  assert.deepEqual(row.failures, ["Could not confirm removal of the mounted Livewire submit observer"]);
  assert.equal(row.dom, null); assert.equal(row.readback, null);
  const saved = await validateSaved({ folder, round: "w1", commit: summary.code.commit });
  assert.deepEqual(saved.invalid, []);
  assert.equal(saved.intrinsic.valid, true);
  assert.equal(saved.qualificationPassed, false);
  assert.equal(saved.cells.find((c) => c.app === "laravel" && c.case === key).outcome, "failed");
});

function nuxtCapture(folder) {
  const { index, profile, app, saved, cell: good } = sealedNuxtCell(folder);
  assert.equal(good.outcome, "captured");
  assert.equal(good.evidence.jsDocumentNavigationProof.nuxtDocumentResources.length, profile.steps.length);
  const raw = { ...saved, cells: emptyCells(saved.effectivePlan) };
  const project = (cell) => {
    raw.cells[app][index] = cell;
    return exportBrowserCaptures(raw, fixture).manifest.reports[app].validation.cases[index];
  };
  const replay = (cell) => replayCell(cell, profile, app, saved, fixture, () => {}, new Map());
  return { profile, saved, good, project, replay };
}

function unrelatedNuxtInitiator(cell, saved, stackOnly = false) {
  const e = cell.evidence, write = e.steps.find((r) => r.action.kind === "accepted-write");
  for (const journal of [e.platformLifecycle, e.harnessClosedLifecycle]) {
    const post = journal.events.find((r) => r.event === "Network.requestWillBeSent" && r.method === "POST"
      && r.receivedAt >= write.dispatchStartedAt && r.receivedAt <= write.resourcesAtDOM.at);
    if (stackOnly) post.nuxtInitiator.frames[0].scriptId = "99999999";
    else Object.assign(post.initiator, { type: "script", path: "/unrelated-submit.js", scheme: "http:",
      urlSha256: "1".repeat(64), sameDocumentOrigin: true, line: 0 });
  }
  refreshRetirement(e, saved.settings.observationMs);
  return cell;
}

function refreshRetirement(e, observationMs) {
  const proof = (o) => validatePlatformRetirement(e.platformLifecycle, { ...o, observationMs });
  e.platformRetirementProofs = e.steps.filter((s) => s.platformRetirement).map((s) => ({ action: s.action.id, proof: proof(s.platformRetirement) }));
  e.platformCleanupProof = proof({ realm: e.nativeCleanup.before.realm, retiredAt: e.nativeCleanup.navigation.at });
}

test("Nuxt readers refuse the archived accepted write with an unrelated Chromium initiator",
  { skip: !process.env.BROWSER_NUXT_PRE_DISPATCH_EVIDENCE, timeout: 180000 }, () => {
    const { good, saved, project, replay } = nuxtCapture(process.env.BROWSER_NUXT_PRE_DISPATCH_EVIDENCE);
    const bad = unrelatedNuxtInitiator(structuredClone(good), saved);
    const projected = project(bad);
    let refused = false;
    try { replay(bad); } catch (error) { assert.match(error.message, new RegExp(nuxtSubmitMissing)); refused = true; }
    assert.deepEqual([projected.outcome, projected.functionalPassed, refused], ["unsupported", null, true]);
  });

test("a disappearing binding form cannot open an orphan native clock", async () => {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    await page.setContent('<div class="marketplace__alert"><form method="post"><button>Submit</button></form></div>');
    const cdp = await page.context().newCDPSession(page), clocks = [];
    const protocol = { send: async (method, args) => {
      if (method === "DOM.querySelector") await page.locator("form").evaluate((node) => node.remove());
      return cdp.send(method, args);
    } };
    const lifecycle = { sampleNativeClock: (phase) => clocks.push(phase), realms: new Map([["realm", { uniqueId: "context" }]]) };
    const stages = [];
    await assert.rejects(beginBindingWindow(protocol, lifecycle,
      { checkpoint: () => ({ observer: "observed", realm: "realm", scope: "scope", at: 0 }) }, { action: "write" }, (stage) => stages.push(stage)),
    /Pre-dispatch mounted form selector matched no node/);
    assert.deepEqual(clocks, []);
    assert.deepEqual(stages, ["native realm", "CDP document read", "CDP form selector", "CDP form selector found no node"]);
  } finally { await browser.close(); }
});

test("Nuxt records a bounded failure when the full journey loses the native form",
  { skip: !process.env.BROWSER_NUXT_FORM_LOST_EVIDENCE, timeout: 180000 }, () => {
    const { cell } = sealedNuxtCell(process.env.BROWSER_NUXT_FORM_LOST_EVIDENCE);
    const row = cell.evidence.steps.find((r) => r.action.kind === "accepted-write");
    assert.equal(cell.outcome, "failed");
    assert.equal(cell.qualificationPassed, false);
    assert.equal(row.bindingWindow ?? null, null);
    assert.ok(row.failures.includes("Nuxt pre-dispatch form observation unavailable: CDP form selector found no node"));
    assert.ok(!row.requests.some((request) => request.method === "POST"));
    assert.equal(cell.evidence.cleanup.contextClosed, true);
  });

test("Nuxt closes the application context before terminal observation on unconfirmed submit teardown",
  { skip: !process.env.BROWSER_NUXT_TEARDOWN_EVIDENCE, timeout: 180000 }, () => {
    const { cell, profile, app, saved } = sealedNuxtCell(process.env.BROWSER_NUXT_TEARDOWN_EVIDENCE);
    const { evidence } = cell, row = evidence.steps.at(-1);
    assert.equal(cell.outcome, "failed");
    assert.equal(cell.qualificationPassed, false);
    assert.equal(row.action.kind, "accepted-write");
    assert.equal(row.dom, null);
    assert.equal(row.readback, null);
    assert.equal(evidence.cleanup.contextClosed, true);
    assert.equal(evidence.platformLifecycle.boundaries.terminalStartedAt ?? null, null);
    assert.ok(row.failures.includes("Nuxt submit observer teardown unconfirmed"));
    const blocked = [], replay = (value) => replayCell(value, profile, app, saved, fixture, (reason) => blocked.push(reason), new Map());
    replay(cell);
    assert.ok(blocked.includes("Lifecycle target inventory incomplete"));
    for (const corrupt of [
      (c) => { c.evidence.cleanup.contextClosed = false; },
      (c) => { c.outcome = "captured"; },
      (c) => { c.evidence.steps.at(-1).failures = ["Unrelated failure"]; },
      (c) => { c.evidence.platformLifecycle.events.findLast((e) =>
        e.event === "Target.targetDestroyed" && e.target === c.evidence.platformLifecycle.target.target).target = "unrelated"; },
    ]) {
      const invalid = structuredClone(cell); corrupt(invalid);
      assert.throws(() => replay(invalid), /Unbound or inconsistent native binding-clock phase/);
    }
  });

test("Nuxt JS rejection probes stop at the empty store after a refused submit", async () => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js");
  let newContexts = 0;
  const browser = { newContext() { newContexts++; throw new Error("Unexpected probe context"); } };
  const context = { request: { get: async () => ({ status: () => 200,
    headers: () => ({ "content-type": "application/json" }), json: async () => ({ alerts: [] }) }) } };
  const page = { locator: () => ({ evaluate: async () => ({ action: "/marketplace/en-US/item_1", method: "POST", fields: [] }) }) };
  const probes = await mutationProbes({ app: "nuxt", browser, context, page, base: "http://127.0.0.1", profile, readback: { path: "/state" } });
  assert.deepEqual(probes.before.alerts, []);
  assert.deepEqual(probes.failures, ["Mutation baseline differs from independently observed accepted store"]);
  assert.deepEqual(probes.attempts, []);
  assert.equal(newContexts, 0);
});

test("Nuxt dispatch cannot click a replacement for the pinned form", async () => {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    await page.setContent('<div class="marketplace__alert"><form><input name="email"><input name="target_price"><button type="submit">Submit</button></form></div>');
    const form = await page.$("form");
    await form.evaluate((old) => {
      const replacement = old.cloneNode(true);
      window.replacementSubmits = 0;
      replacement.addEventListener("submit", (event) => { event.preventDefault(); window.replacementSubmits++; });
      old.replaceWith(replacement);
    });
    await assert.rejects(dispatch(page, { kind: "accepted-write", input: { email: "control@example.test", target_price: "1.25" } },
      performance.now() + 1000, form));
    assert.equal(await page.evaluate(() => window.replacementSubmits), 0);
  } finally { await browser.close(); }
});

test("Nuxt readers refuse a same-item mounted form borrowed from an earlier native document",
  { skip: !process.env.BROWSER_NUXT_LEGACY_EVIDENCE, timeout: 180000 }, () => {
    const { good, project, replay } = nuxtCapture(process.env.BROWSER_NUXT_LEGACY_EVIDENCE);
    const borrowed = structuredClone(good), rows = borrowed.evidence.steps;
    const write = rows.find((r) => r.action.kind === "accepted-write");
    const earlier = rows.find((r) => r.action.kind === "navigate");
    assert.equal(earlier.action.path, write.action.path);
    assert.notEqual(earlier.resourcesAtDOM.realm, write.resourcesAtDOM.realm);
    assert.equal(earlier.dom.native.form.bindingObservation.reason, null);
    write.formBefore = structuredClone(earlier.dom.native.form);
    const { outcome, functionalPassed, reason } = project(borrowed);
    let refused = false;
    try { replay(borrowed); } catch (error) { assert.match(error.message, new RegExp(nuxtSubmitMissing)); refused = true; }
    assert.deepEqual({ outcome, functionalPassed, reason, refused },
      { outcome: "unsupported", functionalPassed: null, reason: nuxtSubmitMissing, refused: true });
  });

test("Nuxt projection refuses document writes and requires native resource ownership", () => {
  const profile = plan.cases.find((p) => p.key === "fixture-en-US-desktop-js"), evidence = projectionEvidence();
  const project = () => projectCase({ evidence }, profile, "nuxt", oracleSettings(settings));
  evidence.steps = profile.steps.filter((s) => s.input).map((action) => ({
    action, formBefore: { method: "POST", action: action.path }, upstream: { started: 0, completed: 0, cancelled: 0, pending: 0, events: [] },
    requests: [{ id: action.id, method: "POST", input: action.input, path: action.path, transport: "document", completed: true, status: 200 }],
  }));
  evidence.requestLedger = evidence.steps.flatMap((row) => row.requests);
  assert.throws(project, new RegExp(nuxtSubmitMissing));
  evidence.steps = []; evidence.requestLedger = [];
  assert.throws(project, new RegExp(nuxtRegistrationMissing));
});

// Optional exact native production evidence, never a synthetic positive. Point
// BROWSER_NUXT_CAPTURE_EVIDENCE at a sealed fixture desktop JS Nuxt run.
test("Nuxt strict export and saved replay agree on earned capture and both missing proofs",
  { skip: !process.env.BROWSER_NUXT_CAPTURE_EVIDENCE, timeout: 180000 }, () => {
    const { saved, profile, good, project, replay } = nuxtCapture(process.env.BROWSER_NUXT_CAPTURE_EVIDENCE);
    const check = (cell, outcome, diagnostic) => {
      const row = project(cell);
      assert.equal(row.outcome, outcome);
      assert.equal(row.functionalPassed, outcome === "captured" ? true : outcome === "failed" ? false : null);
      if (diagnostic) assert.match(row.reason, diagnostic);
    };
    check(good, "captured");
    const derived = replay(good);
    assert.equal(derived.requestOutcome, "reconciled");
    assert.equal(derived.upstreamOutcome, "reconciled");
    for (const stackOnly of [false, true]) {
      const foreign = unrelatedNuxtInitiator(structuredClone(good), saved, stackOnly);
      assert.throws(() => replay(foreign), new RegExp(nuxtSubmitMissing));
      check(foreign, "unsupported", new RegExp(nuxtSubmitMissing));
    }
    const malformed = structuredClone(good), m = malformed.evidence;
    const submit = m.steps.find((r) => r.action.kind === "accepted-write");
    submit.bindingWindow.nuxtSites = Array(5).fill(null);
    for (const journal of [m.platformLifecycle, m.harnessClosedLifecycle]) {
      journal.events.find((r) => r.event === "binding-observation" && r.window?.id === submit.bindingWindow.id)
        .window.nuxtSites = submit.bindingWindow.nuxtSites;
      journal.events.find((r) => r.event === "Network.requestWillBeSent" && r.method === "POST"
        && r.receivedAt >= submit.dispatchStartedAt && r.receivedAt <= submit.resourcesAtDOM.at)
        .nuxtInitiator.frames = submit.bindingWindow.nuxtSites;
    }
    refreshRetirement(m, saved.settings.observationMs);
    assert.throws(() => replay(malformed), new RegExp(nuxtSubmitMissing));
    check(malformed, "unsupported", new RegExp(nuxtSubmitMissing));
    const unattested = structuredClone(good);
    unattested.evidence.steps.find((r) => r.action.kind === "accepted-write").nuxtSubmit = null;
    assert.throws(() => replay(unattested), new RegExp(nuxtSubmitMissing));
    check(unattested, "unsupported", new RegExp(nuxtSubmitMissing));
    const copied = structuredClone(good), writes = copied.evidence.steps.filter((r) => r.action.input);
    assert.equal(writes[0].action.path, writes[1].action.path);
    assert.equal(writes[0].bindingWindow.native.loader, writes[1].bindingWindow.native.loader);
    assert.notEqual(writes[0].bindingWindow.id, writes[1].bindingWindow.id);
    writes[1].formBefore = structuredClone(writes[0].formBefore);
    assert.throws(() => replay(copied), new RegExp(nuxtSubmitMissing));
    check(copied, "unsupported", new RegExp(nuxtSubmitMissing));
    const unmounted = structuredClone(good);
    for (const row of unmounted.evidence.steps.filter((r) => r.action.input)) delete row.formBefore.bindingObservation;
    assert.throws(() => replay(unmounted), new RegExp(nuxtSubmitMissing));

    const missing = structuredClone(good), e = missing.evidence;
    // Reproduce a census that saw zero live listeners without the registration
    // proof, not a contradictory edit to the saved derived conclusion.
    for (const row of e.steps) {
      row.resources.unattributed.listeners = 0;
      row.resources.unattributedDetails = [];
    }
    e.jsDocumentNavigationProof = replayJSReplacement(e, profile, saved.settings);
    assert.equal(e.jsDocumentNavigationProof.outcome, "proved");
    assert.equal(e.jsDocumentNavigationProof.cleanup, true);
    assert.equal(e.jsDocumentNavigationProof.nuxtDocumentResources, undefined);
    e.requestReconciliation = reconcileRequests(e, null, e.jsDocumentNavigationProof);
    assert.throws(() => replay(missing), new RegExp(nuxtRegistrationMissing));
    const refusal = (cell) => {
      const { outcome, functionalPassed, reason } = project(cell);
      return [outcome, functionalPassed, reason];
    };
    assert.deepEqual([refusal(unmounted), refusal(missing)], [
      ["unsupported", null, nuxtSubmitMissing],
      ["unsupported", null, nuxtRegistrationMissing],
    ]);
    for (const outcome of ["failed", "unsupported"])
      check({ ...good, outcome, qualificationPassed: false, reason: "Retained outcome" }, outcome, /Retained outcome/);
  });

test("Next projection cannot borrow a positive endpoint without linked emitted effects", () => {
  const profile = plan.cases.find((p) => p.js), evidence = projectionEvidence();
  const artifact = createBindingArtifact({ imageId: `sha256:${"1".repeat(64)}`, sourceCommit: "2".repeat(40), scripts: [] });
  evidence.bindingArtifact = { sha256: artifact.sha256, imageId: artifact.imageId, sourceCommit: artifact.sourceCommit };
  evidence.steps = [{ action: profile.steps.find((s) => s.input), formBefore: { enhancement: { path: "/api/marketplace/item_2", transport: "fetch", bindingProof: { outcome: "proved" } } } }];
  assert.throws(() => projectCase({ evidence }, profile, "nextjs", settings, artifact), /binding effects/);
  const changed = structuredClone(artifact); changed.imageId = `sha256:${"3".repeat(64)}`;
  assert.throws(() => projectCase({ evidence }, profile, "nextjs", settings, changed), /artifact|differ/i);
});
test("strict export retains every candidate/profile and unavailable evidence stays outside strict cells", () => {
  const raw = summary(), cell = raw.cells.nuxt[0]; cell.outcome = "failed"; cell.reason = "observed native request failed";
  cell.evidence = { requests: [{ failure: "net::ERR_ABORTED", bytes: null }], functionalChecksPassed: true };
  const before = JSON.stringify(raw), result = exportBrowserCaptures(raw, fixture);
  assert.deepEqual(Object.keys(result.captures), candidates); assert.equal(JSON.stringify(raw), before);
  for (const app of candidates) {
    assert.equal(result.captures[app].cases.length, plan.cases.length); assert.equal(result.manifest.reports[app].validation.functionalPassed, false);
    assert.equal(result.manifest.reports[app].validation.readyForLoad, false);
  }
  const failed = result.captures.nuxt.cases[0]; assert.equal(failed.outcome, "failed"); assert.equal(failed.reason, cell.reason);
  assert.equal(failed.steps, null); assert.equal(failed.cleanup, null); assert.equal(failed.architecture, null);
  assert.equal(result.manifest.reports.nuxt.rawCasesSha256.length, 64);
});
test("self-reported captured/ready/zero resources cannot supply missing native proof", () => {
  const raw = summary(); raw.cells.nuxt[0] = { ...raw.cells.nuxt[0], outcome: "captured", qualificationPassed: true, evidence: { functionalChecksPassed: true, cleanup: { owned: 0 }, ready: true } };
  let result = exportBrowserCaptures(raw, fixture); assert.equal(result.captures.nuxt.cases[0].outcome, "unsupported");
  assert.match(result.captures.nuxt.cases[0].reason, /image source/);
  raw.images.nuxt = { imageSourceVerified: true };
  result = exportBrowserCaptures(raw, fixture); assert.equal(result.captures.nuxt.cases[0].outcome, "unsupported");
  assert.equal(result.captures.nuxt.cases[0].steps, null); assert.equal(result.manifest.reports.nuxt.validation.functionalPassed, false);
});
test("missing, duplicated and unknown raw cells cannot disappear in strict export", () => {
  const missing = summary(); missing.cells.nuxt.pop(); assert.throws(() => exportBrowserCaptures(missing, fixture), /matrix incomplete/);
  const duplicate = summary(); duplicate.cells.nuxt[1] = duplicate.cells.nuxt[0]; assert.throws(() => exportBrowserCaptures(duplicate, fixture), /Missing\/duplicate/);
  const unknown = summary(); unknown.cells.nuxt[0].outcome = "ready"; assert.throws(() => exportBrowserCaptures(unknown, fixture), /Unknown raw outcome/);
});
test("strict request projection preserves all native requests and rejects failed bytes/capture evidence", () => {
  const request = { id: "observed-request", method: "GET", path: "/asset.css", status: 200, transport: "fetch", input: null, components: [], completed: true, failure: null };
  const projected = projectRequest(request, { app: "nuxt", architecture: "nuxt", js: true });
  assert.equal(projected.path, "/asset.css"); assert.equal(projected.transport, "fetch");
  for (const change of [{ failure: "net::ERR_ABORTED" }, { completed: false }, { captureError: "body unavailable" }, { status: null }, { intentionallyDisabledPreload: true, failure: "blocked" }]) {
    assert.throws(() => projectRequest({ ...request, ...change }, { app: "nuxt", architecture: "nuxt", js: false }), /Failed\/unfinished/);
  }
});
