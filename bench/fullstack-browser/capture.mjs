import assert from "node:assert/strict";
import { isDeepStrictEqual } from "node:util";
import { browserCaptureSchema, validateBrowserCapture } from "../workloads/browser.mjs";
import { candidates, settings as nativeSettings, sha256 } from "./contract.mjs";
import { leptosActionProbesProved, leptosWriteEndpoint, leptosWriteMissing, navigationDestination, nuxtSubmitMissing, writeDestination } from "./navigation.mjs";
import { nuxtActionWriteEndpoint } from "./binding-window.mjs";
import { reconcileRequests } from "./ledger.mjs";
import { accountsForActionResources, replayDocumentNavigation, replayJSReplacement,
  replayHotwireDocumentResources, replayLeptosDocumentResources, replayLivewireDocumentResources,
  replaySvelteKitDocumentResources, usesReplacementDocumentResources } from "./document-navigation.mjs";
import { reconcileUpstream } from "./upstream.mjs";
import { replayActionBinding } from "./binding-window.mjs";
import { validateBindingArtifact } from "./binding-artifact.mjs";
import { createHash } from "node:crypto";
import { updateJSON } from "./json-records.mjs";

const keys = ["subscriptions", "connections", "listeners", "timers", "pendingTasks"];
const owned = (value) => {
  assert.ok(value && keys.every((key) => Number.isSafeInteger(value[key]) && value[key] >= 0), "Fresh complete resource counts required");
  return Object.fromEntries(keys.map((key) => [key, value[key]]));
};
const empty = (value) => { const counts = owned(value); assert.ok(Object.values(counts).every((n) => n === 0), "Native resources remain live"); return counts; };
const unavailable = (cell, outcome, reason) => ({ case: cell.case, outcome, reason, architecture: null, environment: null, baseline: null, steps: null, cleanup: null });
const livewireFormMode = ({ app, js, architecture }) => app === "laravel" && js === true && architecture === "livewire";
const componentID = /^[a-z0-9_-]{1,80}$/i;
const ownsLivewireForm = (native, component) => typeof component === "string" && componentID.test(component)
  && native?.form?.binding === "wire:submit" && native.form.component === component
  && Array.isArray(native.components) && native.components.includes(component);
const mountedLivewirePath = (native) => {
  const form = native?.form, path = form?.updatePath;
  return form?.method === "POST" && ownsLivewireForm(native, form.component)
    && typeof path === "string" && /^\/(?!\/)/.test(path) && !/[\\?#\s\x00-\x1f\x7f]/.test(path) ? path : null;
};
export const missingLivewireWrite = "Livewire POST lacks its trusted mounted alert-form submit, save call, or exact endpoint";
export function lacksLivewireWrite(previous, row, post, mode, clock) {
  if (!livewireFormMode(mode)) return false;
  const { formBefore: form, livewireSubmit: submit } = row, request = post?.livewireRequest;
  const path = mountedLivewirePath(previous?.native), component = previous?.native?.form?.component;
  const start = clock?.timeOrigin + row.dispatchStartedAt, settled = start + row.timing?.settledObservedMs;
  return !path || form?.updatePath !== path || form.method !== "POST" || form.component !== component || form.binding !== "wire:submit"
    || !/^[a-f0-9]{64}$/.test(form.updateUrlSha256 ?? "") || post?.urlSha256 !== form.updateUrlSha256
    || post?.path !== path || post.method !== "POST" || post.transport !== "livewire"
    || post.livewireSaveComponent !== component || !Array.isArray(post.components) || !post.components.includes(component)
    || submit?.component !== component || !/^[a-f0-9]{64}$/.test(submit?.documentSha256 ?? "") || submit.documentSha256 !== request?.documentSha256
    || ![start, submit.at, request.at, settled].every(Number.isFinite) || !(start <= submit.at && submit.at <= request.at && request.at <= settled);
}
export function projectForm(native, mode) {
  const value = native.form;
  assert.ok(value, "Native form observation missing");
  let enhancement = value.enhancement ? { path: value.enhancement.path, transport: value.enhancement.transport } : null;
  if (livewireFormMode(mode)) {
    const path = mountedLivewirePath(native);
    enhancement = path ? { path, transport: "livewire" } : null;
  }
  return { method: value.method, action: value.action, fields: structuredClone(value.fields), enhancement };
}
function dom(value, status, mode) {
  assert.ok(value?.observer && value.scope, "DOM observation lacks actual root identity");
  const error = value.page === null ? { status, text: value.error } : null;
  return { id: value.observer, scope: value.scope, path: value.url.path, page: structuredClone(value.page), error,
    form: value.page === null ? null : projectForm(value.native, mode), components: structuredClone(value.native.components) };
}
export function projectRequest(value, environment) {
  assert.ok(value.completed && !value.failure && !value.captureError && Number.isInteger(value.status), "Failed/unfinished native request cannot enter a strict capture");
  let path = value.path;
  if (environment.app === "sveltekit" || environment.app === "react-router") path = value.method === "POST" ? writeDestination(value, environment) : navigationDestination(value, environment);
  return { id: value.id, method: value.method, path, status: value.status, transport: value.transport, input: structuredClone(value.input), components: structuredClone(value.components) };
}
export function oracleSettings(settings) {
  return { profiles: Object.fromEntries(Object.entries(settings.profiles).map(([name, value]) => [name, {
    viewport: structuredClone(value.viewport), network: JSON.stringify({ network: value.network, cpu: value.cpu }), cache: value.cache, serviceWorker: value.serviceWorker,
  }])), maxCleanupMs: settings.maxCleanupMs, cleanupObservationMs: settings.observationMs };
}
export function releasedLivewireForm(cleanup, last, observationMs) {
  const { before, after, released, navigation, retired, probe, dom, livewireForm: receipt } = cleanup;
  const component = receipt?.before?.component, scope = before?.scope;
  const connected = last?.native?.form, detached = dom?.form;
  if (!ownsLivewireForm(last?.native, component) || !scope || !before.realm || last.scope !== scope
    || after?.realm !== before.realm || released?.realm !== before.realm || !after.scope || after.scope === scope || released.scope !== after.scope
    || navigation?.via !== "native-header-link" || navigation.path !== "/" || dom?.livewireDeclaration !== true
    || dom.enhancementUnavailable !== true || dom.scope !== scope || detached?.enhancement !== null
    || connected.method !== "POST" || detached.method !== connected.method || detached.action !== connected.action
    || !Array.isArray(connected.fields) || !isDeepStrictEqual(detached.fields, connected.fields)
    || retired?.scope !== scope || retired.connected !== false || probe?.scope !== scope
    || probe.livewireSubmit !== true || probe.livewireNativeHandlerAbsent !== true) return false;
  const sameForm = (sample, live) => sample?.component === component && sample.scope === scope && sample.connected === live && sample.registered === live;
  const times = [before.at, receipt.before.at, navigation.at, released.at, receipt.released?.at, probe.at, receipt.final?.at, probe.afterAt];
  const empty = (owned) => ["subscriptions", "connections", "listeners", "timers", "pendingTasks"].every((key) => owned?.[key] === 0);
  return sameForm(receipt.before, true) && sameForm(receipt.released, false) && sameForm(receipt.final, false)
    && times.every((at, i) => Number.isFinite(at) && (i === 0 || at >= times[i - 1])) && receipt.before.at < navigation.at
    && Number.isFinite(observationMs) && observationMs > 0 && receipt.final.at - probe.at >= observationMs
    && [retired.owned, probe.owned, probe.afterResources].every(empty)
    && /^[a-f0-9]{64}$/.test(probe.beforeSha256) && probe.beforeSha256 === probe.immediateSha256 && probe.beforeSha256 === probe.afterSha256
    && [probe.requests, probe.errors].every((rows) => Array.isArray(rows) && rows.length === 0);
}

export const missingLivewireRetirement = "Retired Livewire form lacks exact release proof";
export const lacksLivewireRetirement = (cleanup, last, mode, observationMs) => livewireFormMode(mode)
  && !releasedLivewireForm(cleanup, last, observationMs);

export function projectCase(cell, profile, app, settings, bindingArtifact = null) {
  const e = cell.evidence;
  if (app === "nextjs" && profile.js) {
    validateBindingArtifact(bindingArtifact);
    assert.equal(e?.bindingArtifact?.sha256, bindingArtifact.sha256, "Case/code artifact correspondence missing");
    for (const row of e.steps.filter((r) => r.action.input))
      assert.ok(replayActionBinding(row.formBefore?.enhancement, bindingArtifact, e, row, profile.key), "Native Next binding effects do not replay from emitted bytes/action-bound native links");
  }
  if (app === "leptos" && profile.js) {
    for (const row of e.steps.filter((r) => r.action.input)) {
      const posts = row.requests.filter((request) => request.method === "POST");
      assert.ok(posts.length === 1 && leptosWriteEndpoint(row, posts[0], row.action, e), leptosWriteMissing);
    }
    assert.ok(leptosActionProbesProved(e.mutationProbes, profile), "Missing or invalid Leptos server-action rejection probes");
  }
  const navigation = e?.documentNavigationProof === undefined ? null : replayDocumentNavigation(e, profile, {
    observationMs: settings.cleanupObservationMs, maxCleanupMs: settings.maxCleanupMs,
  });
  if (navigation) {
    assert.deepEqual(navigation, e.documentNavigationProof, "Stored document navigation proof differs from native receipts");
    assert.equal(navigation.outcome, "proved", navigation.reason);
  }
  const jsNavigation = e?.jsDocumentNavigationProof === undefined ? null : replayJSReplacement(e, profile, {
    observationMs: settings.cleanupObservationMs, maxCleanupMs: settings.maxCleanupMs, actionTimeoutMs: nativeSettings.actionTimeoutMs,
  });
  if (jsNavigation) {
    assert.deepEqual(jsNavigation, e.jsDocumentNavigationProof, "Stored JS document replacement proof differs from native receipts");
    assert.equal(jsNavigation.outcome, "proved", jsNavigation.reason);
  }
  if ((usesReplacementDocumentResources(app) || usesReplacementDocumentResources(e.architecture)) && profile.js)
    assert.equal(jsNavigation?.replacementDocumentResources?.length, profile.steps.length, "Document resource proof unavailable");
  const leptos = app === "leptos" && profile.js
    ? replayLeptosDocumentResources(e, profile, { observationMs: settings.cleanupObservationMs, maxCleanupMs: settings.maxCleanupMs,
      actionTimeoutMs: nativeSettings.actionTimeoutMs }, app) : null;
  if (leptos) assert.equal(leptos.actions.length, profile.steps.length, "Leptos Window listener proof unavailable");
  const svelteKit = app === "sveltekit" && profile.js ? replaySvelteKitDocumentResources(e, profile, nativeSettings, app) : null;
  if (svelteKit) assert.equal(svelteKit.actions.length, profile.steps.length, "SvelteKit document registration proof unavailable");
  const hotwire = app === "rails" && profile.js ? replayHotwireDocumentResources(e, profile, {
    observationMs: settings.cleanupObservationMs, maxCleanupMs: settings.maxCleanupMs, actionTimeoutMs: nativeSettings.actionTimeoutMs,
  }, app) : null;
  if (hotwire) {
    assert.ok(hotwire.actions.length === profile.steps.length && hotwire.cleanup, hotwire.reason ?? "Hotwire resource proof unavailable");
    assert.equal(jsNavigation?.outcome, "proved", "Hotwire document replacement proof unavailable");
  }
  const livewire = app === "laravel" && profile.js ? replayLivewireDocumentResources(e, profile, {
    observationMs: settings.cleanupObservationMs, maxCleanupMs: settings.maxCleanupMs, actionTimeoutMs: nativeSettings.actionTimeoutMs,
  }, app) : null;
  if (livewire)
    assert.ok(livewire.actions.length === profile.steps.length && livewire.cleanup, "Livewire document registration proof unavailable");
  const classes = new Map(navigation?.requests.map((r) => [r.request, r.classification]));
  const request = (r, env) => {
    const classification = classes.get(r.id);
    if (!navigation || classification === "document") return projectRequest(r, env);
    assert.ok(classification === "parser-asset" || classification === "intentionally-disabled-preload", "Unclassified native request");
    return { id: r.id, method: r.method, path: r.path, status: r.status, transport: classification, input: r.input,
      components: structuredClone(r.components), failure: r.failure };
  };
  const requests = reconcileRequests(e ?? {}, navigation, jsNavigation);
  assert.equal(requests.outcome, "reconciled", requests.reasons.join("; "));
  const upstream = reconcileUpstream(e.upstreamLedger, { source: profile.source, actions: profile.steps.map((s) => s.id),
    steps: profile.steps.map((action) => ({ action, requests: e.steps.find((s) => s.action.id === action.id)?.requests ?? [] })), observationMs: settings.cleanupObservationMs });
  assert.equal(upstream.outcome, "reconciled", upstream.reasons.join("; "));
  for (const row of e.steps) {
    const { phase, ...delta } = upstream.phases.find((p) => p.phase === row.action.id);
    assert.deepEqual(row.upstream, delta, "Step upstream outcome differs from final raw ledger");
  }
  assert.ok(e && e.functionalChecksPassed && Array.isArray(e.failures) && !e.failures.length && Array.isArray(e.gaps) && !e.gaps.length, "Native failures or unresolved evidence gaps remain");
  assert.ok(e.clock?.origin === "node.performance.now" && Number.isFinite(e.clock.startedAt), "Native timestamp origin missing");
  if (app === "nuxt" && profile.js) {
    for (const row of e.steps.filter((r) => r.action.input)) {
      const posts = row.requests.filter((r) => r.method === "POST");
      assert.ok(posts.length === 1 && nuxtActionWriteEndpoint(row, posts[0], e, profile.key), nuxtSubmitMissing);
    }
    assert.ok(jsNavigation?.nuxtDocumentResources?.length === profile.steps.length && jsNavigation.cleanup === true,
      "Nuxt document registration and retirement proof unavailable");
  }
  if (app === "astro" && profile.js)
    assert.equal(jsNavigation?.astroDocumentResources?.length, profile.steps.length, "Astro document registration proof unavailable");
  assert.ok(e.provenance?.stillSameProcess, "Native process continuity not observed");
  assert.ok(navigation || jsNavigation?.cleanup || e.nativeCleanup?.outcome === "observed", "Retired native cleanup/probe not observed");
  const baseline = owned(e.resourceBaseline.unattributed);
  assert.ok(e.resourceBaseline.scopes.length, "Empty baseline ledger is not a resource observation");
  for (const scope of e.resourceBaseline.scopes) { const counts = owned(scope.owned); for (const key of keys) baseline[key] += counts[key]; }
  empty(baseline);
  const steps = e.steps.map((row, index) => {
    assert.deepEqual(row.failures, []); assert.deepEqual(row.lifecycleFailures, []);
    assert.equal(row.resourcesAtDOM?.scope, row.dom?.scope, "DOM and resource scope differ");
    if (!leptos && !svelteKit && !hotwire && !livewire && !accountsForActionResources(jsNavigation, row.action.id)) empty(row.resources.unattributed);
    assert.deepEqual(row.resources.unsupported, []);
    const env = { app, architecture: e.architecture, js: profile.js, form: row.formBefore };
    if (row.action.input) assert.ok(!lacksLivewireWrite(e.steps[index - 1]?.dom, row,
      row.requests.find((r) => r.method === "POST"), env, e.clock), missingLivewireWrite);
    let retired = [];
    if (row.retired) {
      if (navigation || jsNavigation?.actions.includes(row.action.id)) retired = [{ scope: row.retired.scope, owned: null, basis: "platform-destruction" }];
      else {
        assert.ok(row.retired.probeAvailable, row.retired.reason ?? "Retirement not observed in the same realm");
        retired = [{ scope: row.retired.scope, owned: empty(row.retired.owned) }];
      }
    }
    const status = row.requests.find((r) => r.path === row.action.path && r.method === "GET" && r.resource === "document")?.status ?? null;
    return { at: e.clock.startedAt + row.at, action: structuredClone(row.action), requests: row.requests.map((r) => request(r, env)), dom: dom(row.dom, status, env),
      document: row.document ? dom(row.document, row.document.status, { ...env, js: false }) : null,
      readback: row.readback ? { id: row.readback.observer, via: row.readback.via, alerts: structuredClone(row.readback.alerts) } : null,
      retired, upstream: Object.fromEntries(["started", "completed", "cancelled", "pending"].map((key) => [key, row.upstream[key]])), errors: structuredClone(row.errors) };
  });
  const cleanup = e.nativeCleanup, d = cleanup.dom;
  const capture = { case: cell.case, outcome: "captured", reason: null, architecture: e.architecture,
    environment: { ...structuredClone(settings.profiles[profile.device]), js: profile.js, device: profile.device }, baseline, steps };
  if (navigation || jsNavigation?.cleanup) return { ...capture, cleanup: { kind: "platform-destruction", scope: cleanup.before.scope, navigationAt: cleanup.navigation.at,
    replacementAt: cleanup.after.at, observationStartedAt: e.platformLifecycle.boundaries.terminalStartedAt, afterAt: e.platformLifecycle.boundaries.endedAt,
    detached: null, afterProbe: null, probe: null, dom: null, network: cleanup.requests.map((r) => request(r, { app, js: profile.js })), errors: [] } };
  if (leptos) assert.ok(leptos.cleanup, "Leptos Window cleanup proof unavailable");
  if (svelteKit) assert.ok(svelteKit.cleanup, "SvelteKit document cleanup proof unavailable");
  const mode = { app, js: profile.js, architecture: e.architecture };
  assert.ok(!lacksLivewireRetirement(cleanup, e.steps.at(-1)?.dom, mode, settings.cleanupObservationMs), missingLivewireRetirement);
  assert.ok(d && (!d.enhancementUnavailable || livewireFormMode(mode)), cleanup.domError ?? "Fresh retired DOM/native binding unavailable");
  if (leptos) {
    const last = e.steps.at(-1).dom.native.form;
    assert.equal(last?.leptosAction, "/api/marketplace-alert", "Live Leptos form declaration unavailable");
    assert.deepEqual(d.form?.enhancement, { path: last.leptosAction, transport: "fetch" }, "Retired Leptos form declaration unavailable");
  }
  const detached = empty(cleanup.retired.owned), afterProbe = empty(cleanup.probe.afterResources);
  assert.equal(cleanup.probe.beforeSha256, cleanup.probe.immediateSha256); assert.equal(cleanup.probe.beforeSha256, cleanup.probe.afterSha256);
  assert.deepEqual(cleanup.probe.requests, []); assert.deepEqual(cleanup.probe.errors, []);
  const retiredForm = structuredClone(d.form);
  // The oracle compares form declarations. The raw receipt above still requires an inactive handler.
  if (livewireFormMode(mode)) retiredForm.enhancement = steps.at(-1).dom.form.enhancement;
  return { ...capture,
    cleanup: { detachedAt: cleanup.detachedAt, releasedAt: cleanup.released.at, probeAt: cleanup.probe.at, afterAt: cleanup.probe.afterAt,
      detached, afterProbe, probe: { scope: cleanup.probe.scope, kind: "retired-page-event" },
      dom: { id: d.observer, scope: d.scope, path: d.path, page: structuredClone(d.page), error: d.error, form: retiredForm, components: structuredClone(d.components) },
      network: structuredClone(cleanup.probe.requests), errors: structuredClone(cleanup.probe.errors) } };
}

// Every candidate/profile survives export. Rejected projection keeps its raw
// evidence in summary.json; the strict schema prohibits partial invented cells.
export function exportBrowserCaptures(summary, records, readCell = (cell) => cell) {
  const plan = summary.effectivePlan, settings = oracleSettings(summary.settings), captures = {}, reports = {};
  for (const app of candidates) {
    const raw = summary.cells[app]; assert.ok(Array.isArray(raw) && raw.length === plan.cases.length, "Raw profile matrix incomplete");
    const capture = { schema: browserCaptureSchema, app, effectivePlan: structuredClone(plan), cases: plan.cases.map((profile) => unavailable({ case: profile.key }, "not-run", "Native profile not executed")) };
    const diagnostics = [], digest = createHash("sha256").update("["), seen = new Set(), verifiedDocuments = new Set(), verifiedJS = new Map();
    for (const [rawIndex, saved] of raw.entries()) {
      const cell = readCell(saved, app), profile = plan.cases.find((p) => p.key === cell.case);
      assert.ok(profile && !seen.has(cell.case), "Missing/duplicate raw case"); seen.add(cell.case);
      if (rawIndex) digest.update(","); updateJSON(digest, cell);
      const index = capture.cases.findIndex((c) => c.case === cell.case);
      if (cell.outcome !== "captured") {
        assert.ok(["failed", "unsupported", "not-run"].includes(cell.outcome), "Unknown raw outcome");
        capture.cases[index] = unavailable(cell, cell.outcome, cell.reason ?? cell.evidence?.failures?.[0] ?? "Native evidence unavailable"); continue;
      }
      try {
        assert.ok(summary.images[app]?.imageSourceVerified, "Exact clean native image source correspondence not verified");
        if (app === "nextjs" && profile.js) {
          assert.equal(summary.bindingArtifacts?.[app]?.imageId, summary.images[app].id, "Binding artifact is from another image");
          assert.equal(summary.bindingArtifacts[app].sourceCommit, summary.code.commit, "Binding artifact is from another source commit");
        }
        capture.cases[index] = projectCase(cell, profile, app, settings, summary.bindingArtifacts?.[app]);
        if (profile.js && cell.evidence.jsDocumentNavigationProof) verifiedJS.set(profile.key, cell.evidence.jsDocumentNavigationProof);
        if (!profile.js && capture.cases[index].cleanup.kind === "platform-destruction") verifiedDocuments.add(profile.key);
      } catch (error) {
        capture.cases[index] = unavailable(cell, "unsupported", error.message); diagnostics.push({ case: cell.case, stage: "projection", error: error.message }); continue;
      }
      try { validateBrowserCapture(plan, capture, records, settings, undefined, verifiedDocuments, verifiedJS); }
      catch (error) {
        capture.cases[index] = unavailable(cell, "failed", error.message); diagnostics.push({ case: cell.case, stage: "oracle", error: error.message });
      }
    }
    const validation = validateBrowserCapture(plan, capture, records, settings, undefined, verifiedDocuments, verifiedJS);
    captures[app] = capture; reports[app] = { validation, diagnostics, rawCasesSha256: digest.update("]").digest("hex"), captureSha256: sha256(JSON.stringify(capture)) };
  }
  return { captures, manifest: { schema: "native-browser-strict-export/v1", settings, reports, code: structuredClone(summary.code), images: structuredClone(summary.images), browser: structuredClone(summary.browser),
    scope: "Offline strict semantic captures, not native qualification, comparative measurements or load readiness. Partial evidence remains in summary.json." } };
}
