import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { performance } from "node:perf_hooks";
import { isDeepStrictEqual } from "node:util";
import { replayBindingProof } from "./bindings.mjs";
import { nuxtWriteEndpoint } from "./navigation.mjs";

export const bindingFormSelector = ".marketplace__alert form";

export function nuxtBindingReceiptSha256(form) {
  return createHash("sha256").update(JSON.stringify([form?.enhancement, form?.bindingObservation])).digest("hex");
}

const isNuxtCallSite = (site) => site && Object.keys(site).length === 3
  && typeof site.scriptId === "string" && /^\d{1,16}$/.test(site.scriptId)
  && [site.lineNumber, site.columnNumber].every((n) => Number.isSafeInteger(n) && n >= 0);

// The scoped inspector reads a particular mounted node in a native unique
// context. A matching endpoint on another visit is not proof of this submit.
export function nuxtActionWriteEndpoint(row, request, evidence, caseKey) {
  const path = nuxtWriteEndpoint(row.formBefore, request, row.action.path);
  const w = row.bindingWindow, j = evidence.platformLifecycle;
  if (!path || !w?.native || !w.resources || !j || row.formBefore.bindingObservation.window !== w.id
    || w.nuxtReceiptSha256 !== nuxtBindingReceiptSha256(row.formBefore)) return null;
  const { frame, loader, context, uniqueId } = w.native;
  const after = j.events.find((e) => e.event === "native-clock-sample" && e.phase === `binding-${w.id}-after-native-clock`);
  if (!after || !validateBindingClockPhase(after, evidence, caseKey)
    || !frame || frame !== j.target?.target || !loader || !Number.isFinite(w.native.observedAt) || w.native.observedAt > w.resources.at
    || row.resourcesAtDOM?.realm !== w.resources.realm || row.resourcesAtDOM?.scope !== w.resources.scope) return null;
  const submit = row.nuxtSubmit;
  if (submit?.window !== w.id || submit.form !== w.form.backendNodeId || !Number.isFinite(submit.at)
    || !Number.isFinite(evidence.clock.timeOrigin) || submit.at < evidence.clock.timeOrigin + row.dispatchStartedAt - 0.1) return null;
  const commit = j.events.findLast((e) => e.event === "Page.frameNavigated" && e.frame === frame && e.receivedAt <= w.startedAt);
  if (commit?.loader !== loader || commit.parent !== null || commit.receivedAt > w.native.observedAt) return null;
  const dispatches = j.events.filter((e) => e.event === "Network.requestWillBeSent" && e.method === "POST"
    && e.receivedAt >= row.dispatchStartedAt && e.receivedAt <= row.resourcesAtDOM.at);
  const d = dispatches[0];
  if (dispatches.length !== 1 || d.type !== "Fetch" || d.frame !== frame || d.loader !== loader
    || d.path !== path || d.urlSha256 !== request.urlSha256 || d.redirectStatus !== null || !(d.at > after.at)
    || d.initiator?.type !== "script" || d.initiator.urlSha256 !== null || d.initiator.path !== null || d.initiator.request !== null
    || d.nuxtInitiator?.context !== context || !Number.isFinite(d.wall) || !(submit.at < d.wall)
    || !Array.isArray(w.nuxtSites) || w.nuxtSites.length !== 5 || !w.nuxtSites.every(isNuxtCallSite)
    || !isDeepStrictEqual(d.nuxtInitiator.frames, w.nuxtSites)
    || d.document?.path !== row.action.path || d.sameDocumentOrigin !== true
    || j.events.some((e) => e.receivedAt >= w.native.observedAt && e.receivedAt <= d.receivedAt
      && (e.event === "Runtime.executionContextDestroyed" && (e.context === context || e.uniqueId === uniqueId)
        || e.event === "Runtime.executionContextsCleared" || e.frame === frame
          && (e.event === "Page.frameDetached" || e.event === "Page.frameNavigated" && e.loader !== loader
            || e.event === "Runtime.executionContextCreated" && e.default && e.uniqueId !== uniqueId)))) return null;
  return path;
}

// Harness observations only. No application callback or constructor is invoked.
export async function beginBindingWindow(cdp, lifecycle, resources, identity, stage = () => {}) {
  const window = { id: randomUUID(), ...identity, startedAt: performance.now() };
  stage("native realm");
  const { observer, realm, scope, at } = await resources.checkpoint();
  window.resources = { observer, realm, scope, at };
  window.native = structuredClone(lifecycle.realms.get(window.resources.realm));
  assert.ok(window.native?.uniqueId && window.resources.scope, "Pre-dispatch native realm/scope association unavailable");
  window.target = structuredClone(lifecycle.target);
  stage("CDP document read");
  const document = await cdp.send("DOM.getDocument", { depth: 0 });
  stage("CDP form selector");
  const found = await cdp.send("DOM.querySelector", { nodeId: document.root.nodeId, selector: bindingFormSelector });
  if (found?.nodeId === 0) stage("CDP form selector found no node");
  assert.ok(Number.isSafeInteger(found?.nodeId) && found.nodeId > 0, "Pre-dispatch mounted form selector matched no node");
  stage("CDP form description");
  const { node } = await cdp.send("DOM.describeNode", { nodeId: found.nodeId, depth: 0 });
  assert.ok(node.localName === "form" && Number.isSafeInteger(node.backendNodeId) && node.backendNodeId > 0,
    "Pre-dispatch mounted form unavailable");
  window.form = { backendNodeId: node.backendNodeId, observedAt: performance.now(), selector: bindingFormSelector };
  stage("native clock sample");
  await lifecycle.sampleNativeClock(`binding-${window.id}-before`);
  return window;
}

export async function finishBindingWindow(lifecycle, window, enhancement) {
  await lifecycle.sampleNativeClock(`binding-${window.id}-after`);
  window.finishedAt = performance.now();
  lifecycle.events.push({ event: "binding-observation", receivedAt: performance.now(),
    capture: enhancement?.bindingProof?.links?.observation?.id ?? null, window: structuredClone(window) });
}

// Structural effects replay is necessary but never sufficient for an action.
// Expectations come from the case row and independent native lifecycle journal,
// not from fields copied out of the candidate proof.
export function validateBindingWindow(enhancement, evidence, row, caseKey) {
  try {
    const w = row.bindingWindow, o = enhancement.bindingProof.links.observation, j = evidence.platformLifecycle;
    const text = (v) => typeof v === "string" && v.length > 0;
    const times = (...vs) => vs.every((v) => Number.isFinite(v) && v >= 0) && vs.every((v, i) => i === 0 || vs[i - 1] <= v);
    assert.ok(text(evidence.bindingInstance) && text(w.id) && text(o.id));
    assert.equal(w.instance, evidence.bindingInstance); assert.equal(w.case, caseKey); assert.equal(w.action, row.action.id);
    for (const [key, expected] of Object.entries({ window: w.id, instance: w.instance, case: caseKey, action: row.action.id,
      context: w.native.context, uniqueId: w.native.uniqueId, frame: w.native.frame,
      realm: w.resources.realm, scope: w.resources.scope, form: w.form.backendNodeId })) assert.equal(o[key], expected);
    assert.ok(text(w.native.uniqueId) && text(w.native.frame) && text(w.resources.realm) && text(w.resources.scope) && text(w.resources.observer));
    assert.ok(Number.isInteger(w.form.backendNodeId) && w.form.backendNodeId > 0);
    assert.equal(w.form.selector, bindingFormSelector);
    assert.equal(enhancement.bindingProof.links.executionContextId, w.native.context);
    assert.equal(enhancement.bindingProof.links.formConstruction.form, w.form.backendNodeId);
    assert.ok(times(evidence.clock.startedAt + row.at, w.startedAt, w.resources.at, w.form.observedAt,
      o.startedAt, o.finishedAt, w.finishedAt, row.dispatchStartedAt));
    const construction = enhancement.bindingProof.links.formConstruction;
    assert.ok(times(o.startedAt, construction.startedAt, construction.finishedAt, o.finishedAt));
    assert.ok(times(j.boundaries.applicationStartedAt, w.startedAt, row.dispatchStartedAt, row.resourcesAtDOM.at, j.boundaries.endedAt));
    assert.deepEqual(w.target, j.target);
    assert.ok(text(w.target.target) && text(w.target.context));
    assert.equal(j.realms.filter((r) => isDeepStrictEqual(r, w.native)).length, 1);
    assert.equal(w.native.realm, w.resources.realm);
    assert.ok(times(w.native.observedAt, w.resources.at));
    const created = j.events.filter((e) => e.event === "Runtime.executionContextCreated" && e.uniqueId === w.native.uniqueId);
    assert.equal(created.length, 1);
    assert.equal(created[0].context, w.native.context); assert.equal(created[0].frame, w.native.frame); assert.equal(created[0].default, true);
    assert.ok(times(created[0].receivedAt, w.startedAt));
    const dispatches = j.events.filter((e) => e.event === "Network.requestWillBeSent" && e.method === "POST" && e.path === enhancement.path
      && e.frame === w.native.frame && e.loader === w.native.loader && e.receivedAt >= row.dispatchStartedAt && e.receivedAt <= row.resourcesAtDOM.at);
    assert.equal(dispatches.length, 1);
    assert.ok(!j.events.some((e) => e.receivedAt >= created[0].receivedAt && e.receivedAt <= dispatches[0].receivedAt
      && (e.event === "Runtime.executionContextDestroyed" && (e.context === w.native.context || e.uniqueId === w.native.uniqueId)
        || e.event === "Runtime.executionContextsCleared" || e.event === "Page.frameDetached" && e.frame === w.native.frame)));
    const receipts = j.events.filter((e) => e.event === "binding-observation" && (e.capture === o.id || e.window?.id === w.id));
    assert.equal(receipts.length, 1); assert.equal(receipts[0].capture, o.id); assert.deepEqual(receipts[0].window, w);
    assert.ok(times(w.finishedAt, receipts[0].receivedAt, row.dispatchStartedAt));
    for (const [phase, native, host, before] of [["before", o.nativeStartedAt, o.startedAt, true], ["after", o.nativeFinishedAt, o.finishedAt, false]]) {
      const samples = j.events.filter((e) => e.event === "native-clock-sample" && e.phase === `binding-${w.id}-${phase}-native-clock`);
      assert.equal(samples.length, 1); const s = samples[0];
      assert.ok(times(w.startedAt, s.startedAt, s.receivedAt, w.finishedAt));
      assert.ok(before ? times(s.receivedAt, host) && times(s.at, native) : times(host, s.startedAt) && times(native, s.at));
    }
    assert.ok(times(o.nativeStartedAt, o.nativeFinishedAt));
    assert.equal(evidence.steps.filter((r) => r.bindingWindow?.id === w.id).length, 1);
    assert.equal(evidence.steps.filter((r) => r.formBefore?.enhancement?.bindingProof?.links?.observation?.id === o.id).length, 1);
    return true;
  } catch { return false; }
}

export function replayActionBinding(enhancement, artifact, evidence, row, caseKey) {
  return validateBindingWindow(enhancement, evidence, row, caseKey) && replayBindingProof(enhancement, artifact);
}

// Failed/unsupported captures also retain their clock samples. Validate their
// action window without turning the absence of an enhancement into a proof.
export function validateBindingClockPhase(sample, evidence, caseKey, journal = evidence.platformLifecycle, interruptedAt = null) {
  try {
    assert.equal(sample.event, "native-clock-sample");
    const match = /^binding-(.+)-(before|after)-native-clock$/.exec(sample.phase);
    assert.ok(match);
    const rows = evidence.steps.filter((r) => r.bindingWindow?.id === match[1]); assert.equal(rows.length, 1);
    const row = rows[0], w = row.bindingWindow;
    assert.equal(w.instance, evidence.bindingInstance); assert.equal(w.case, caseKey); assert.equal(w.action, row.action.id);
    assert.ok(typeof w.instance === "string" && w.instance && typeof w.id === "string" && w.id);
    const records = journal.events.filter((r) => r.event === "binding-observation" && r.window?.id === w.id);
    assert.equal(records.length, 1); assert.deepEqual(records[0].window, w);
    assert.equal(records[0].capture, row.formBefore?.enhancement?.bindingProof?.links?.observation?.id ?? null);
    const pair = ["before", "after"].map((phase) => {
      const found = journal.events.filter((r) => r.event === "native-clock-sample" && r.phase === `binding-${w.id}-${phase}-native-clock`);
      assert.equal(found.length, 1); return found[0];
    });
    assert.equal(journal.events.filter((r) => r === sample).length, 1);
    const sequence = [evidence.clock.startedAt + row.at, w.startedAt, pair[0].startedAt, pair[0].receivedAt,
      pair[1].startedAt, pair[1].receivedAt, w.finishedAt, records[0].receivedAt, row.dispatchStartedAt];
    assert.ok(sequence.every((v) => Number.isFinite(v) && v >= 0) && sequence.every((v, i) => i === 0 || sequence[i - 1] <= v));
    assert.ok(pair.every((r) => Number.isFinite(r.at) && r.at >= 0) && pair[0].at <= pair[1].at);
    const initial = journal.events.find((r) => r.event === "native-clock-sample" && r.phase === "initial-native-clock");
    const terminal = journal.events.find((r) => r.event === "native-clock-sample" && r.phase === "terminal-native-clock" && r.startedAt >= w.finishedAt);
    assert.ok(Number.isFinite(initial?.at) && initial.at <= pair[0].at);
    if (interruptedAt === null) assert.ok(Number.isFinite(terminal?.at) && pair[1].at <= terminal.at);
    const clocks = journal.events.filter((r) => r.event === "native-clock-sample");
    assert.equal(clocks.filter((r) => r.phase === "initial-native-clock").length, 1);
    assert.equal(clocks.filter((r) => r.phase === "terminal-native-clock").length, interruptedAt === null ? 1 : 0);
    assert.ok(clocks.every((r) => [r.at, r.startedAt, r.receivedAt].every((v) => Number.isFinite(v) && v >= 0) && r.startedAt <= r.receivedAt));
    // Each CDP timestamp happened somewhere inside its own host round-trip.
    // All samples must admit one offset between those two monotonic clocks.
    const offsetLow = Math.max(...clocks.map((r) => r.at - r.receivedAt / 1000));
    const offsetHigh = Math.min(...clocks.map((r) => r.at - r.startedAt / 1000));
    assert.ok(offsetLow <= offsetHigh + 0.000001);
    assert.ok(journal.boundaries.applicationStartedAt <= w.startedAt && row.dispatchStartedAt <= (interruptedAt ?? journal.boundaries.endedAt));
    assert.deepEqual(w.target, journal.target);
    assert.equal(journal.realms.filter((r) => isDeepStrictEqual(r, w.native)).length, 1);
    assert.equal(w.native.realm, w.resources.realm);
    const created = journal.events.filter((r) => r.event === "Runtime.executionContextCreated" && r.uniqueId === w.native.uniqueId);
    assert.equal(created.length, 1); assert.equal(created[0].context, w.native.context); assert.equal(created[0].frame, w.native.frame); assert.equal(created[0].default, true);
    assert.ok(created[0].receivedAt <= w.startedAt);
    assert.ok(!journal.events.some((r) => r.receivedAt >= created[0].receivedAt && r.receivedAt <= pair[1].receivedAt
      && (r.event === "Runtime.executionContextsCleared" || r.event === "Runtime.executionContextDestroyed" && (r.context === w.native.context || r.uniqueId === w.native.uniqueId))));
    assert.ok(w.startedAt <= w.resources.at && w.resources.at <= w.form.observedAt && w.form.observedAt <= pair[1].startedAt);
    assert.equal(w.form.selector, bindingFormSelector); assert.ok(Number.isInteger(w.form.backendNodeId) && w.form.backendNodeId > 0);
    return true;
  } catch { return false; }
}
