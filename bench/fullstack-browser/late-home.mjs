import { isDeepStrictEqual } from "node:util";
import { reconcileNativeNetwork, semanticRequestKey } from "./ledger.mjs";
import { replayPeerApplicability, replayWorkerAbsence } from "./native-lifetimes.mjs";

export const lateHomeFailure = "Native Home GET dispatched after cleanup landing settled";
class TailRefusal extends Error {}
const need = (ok, message) => { if (!ok) throw new TailRefusal(message); };
const order = (...times) => times.every((at, i) => Number.isFinite(at) && at >= 0 && (!i || times[i - 1] <= at));
const exact = (row, fields) => need(row && isDeepStrictEqual(Object.keys(row).sort(), fields.split(" ").sort()), "Malformed late Home anchor");
const networkEvent = (r) => r.event.startsWith("Network.") || ["native-response-body", "native-document-body"].includes(r.event);

// For an already observed cancellation, closing the context must add no work.
// Older captures did not retain counts through close and cannot use this proof.
export function replayCanceledHomeClose(e, context, window) {
  const { platformLifecycle: j, harnessClosedLifecycle: h, harnessClosedErrors: errors, clock } = e;
  if (!j || !h || !context || !window || !errors || !clock || e.cleanup?.contextClosed !== true
    || !Number.isFinite(clock.timeOrigin) || e.networkFailures?.length !== 0 || e.runtimeErrors?.length !== 0
    || errors.runtime !== 0 || errors.network !== 0 || !isDeepStrictEqual(Object.keys(errors).sort(), ["at", "network", "runtime"])
    || !Array.isArray(e.requestLedger) || !isDeepStrictEqual(e.requestLedger, e.harnessClosedRequestLedger)
    || !Array.isArray(j.events) || !Array.isArray(h.events) || h.events.length > 100000
    || !isDeepStrictEqual(h.events.slice(0, j.events.length), j.events)
    || !["schema", "target", "boundaries", "coverage", "contextConfiguration", "documents", "realms", "limits"].every((k) => isDeepStrictEqual(j[k], h[k]))
    || j.observationFailures?.length !== 0 || h.observationFailures?.length !== 1
    || !j.target?.target || !j.target.context || context.id !== e.context) return false;
  const epoch = (at) => clock.timeOrigin + at;
  const { closeStartedAt: start, closeCompletedAt: finish } = context;
  if (!order(window.startedAt, context.createdAt, start, finish, window.endedAt)
    || !order(j.boundaries?.endedAt, e.requestLedgerEndedAt, errors.at)
    || epoch(e.requestLedgerEndedAt) > start + 1 || epoch(errors.at) + 1 < finish || epoch(errors.at) > window.endedAt + 1) return false;
  const inClose = (at) => order(e.requestLedgerEndedAt, at, errors.at) && start <= epoch(at) + 1;
  const [close] = h.observationFailures, suffix = h.events.slice(j.events.length);
  if (close?.phase !== "page-session-closed" || !inClose(close.at) || epoch(close.at) > finish + 1) return false;
  const destroyed = suffix.findIndex((r) => r?.event === "Target.targetDestroyed");
  return destroyed >= 0
    && suffix.every((r, i) => r && inClose(r.receivedAt) && order(suffix[i - 1]?.receivedAt ?? 0, r.receivedAt)
      && (r.event === "Target.targetDestroyed" && i === destroyed && r.target === j.target.target
        || r.event === "Target.targetInfoChanged" && i < destroyed && r.target === j.target.target && r.context === j.target.context && r.type === "page"
        || r.event === "Page.frameDetached" && r.frame === j.target.target && r.reason === "remove"));
}

// The extended view is used only for transport and population checks. The app
// journal, parser observations and resource/cleanup checkpoints stay original.
export function replayLateHomeTail(e, maxCleanupMs) {
  try {
    const { lateHomeTail: tail, platformLifecycle: j, harnessClosedLifecycle: h, nativeCleanup: c } = e;
    exact(tail, "startedAt sealedAt deadline eventCount clock census");
    const { startedAt, sealedAt, deadline, eventCount, clock, census } = tail;
    exact(clock, "event phase startedAt receivedAt at");
    exact(census, "event phase startedAt receivedAt targets observedContexts contextInventoryBasis");
    need(clock.event === "native-clock-sample" && clock.phase === "tail-native-clock"
      && census.event === "Target.getTargets" && census.phase === "tail"
      && census.contextInventoryBasis === "Runtime.enable enumeration and continuous created/destroyed/cleared events",
    "Late Home clock/census unavailable");
    const original = j.events, final = h.events, ended = j.boundaries.endedAt, terminal = e.upstreamLedger.terminal;
    need(c.outcome === "unsupported" && c.navigation?.via === "native-header-link" && c.navigation.path === "/"
      && j.contextConfiguration?.javaScriptEnabled === true && e.cleanup?.contextClosed === true
      && order(c.landingSettledAt, ended, deadline - maxCleanupMs, terminal.startedAt, terminal.finishedAt, e.requestLedgerEndedAt,
        startedAt, clock.startedAt, clock.receivedAt, census.startedAt, census.receivedAt, sealedAt, deadline)
      && clock.receivedAt - clock.startedAt <= 1000 && census.receivedAt - census.startedAt <= 1000,
    "Late Home timing/cleanup boundary unavailable");
    need(Number.isSafeInteger(eventCount) && original.length < eventCount && eventCount <= final.length && final.length <= 100000
      && isDeepStrictEqual(final.slice(0, original.length), original)
      && ["schema", "target", "boundaries", "coverage", "contextConfiguration", "documents", "realms", "limits"].every((key) => isDeepStrictEqual(j[key], h[key]))
      && !j.observationFailures.length && h.observationFailures.length === 1
      && h.observationFailures[0].phase === "page-session-closed" && order(sealedAt, h.observationFailures[0].at)
      && isDeepStrictEqual(e.requestLedger, e.harnessClosedRequestLedger), "Late Home closure receipt differs");
    const prefix = final.slice(0, eventCount), suffix = final.slice(eventCount);
    need(prefix.every((r, i) => order(prefix[i - 1]?.receivedAt ?? 0, r.receivedAt, startedAt))
      && suffix.every((r) => order(sealedAt, r.receivedAt) && (
        r.event === "Target.targetDestroyed" && r.target === j.target.target
        || r.event === "Target.targetInfoChanged" && r.target === j.target.target && r.context === j.target.context && r.type === "page"
        || r.event === "Page.frameDetached" && r.frame === j.target.target && r.reason === "remove"
        || ["Runtime.executionContextDestroyed", "Runtime.executionContextsCleared"].includes(r.event))),
    "Late Home journal has work after its seal");
    const [oldClock, ...clocks] = original.filter((r) => r.event === "native-clock-sample" && r.phase === "terminal-native-clock");
    const [initialClock, ...initialClocks] = original.filter((r) => r.event === "native-clock-sample" && r.phase === "initial-native-clock");
    const [oldCensus, ...inventories] = original.filter((r) => r.event === "Target.getTargets" && r.phase === "terminal");
    const samples = [initialClock, oldClock, clock];
    need(initialClock && oldClock && oldCensus && !initialClocks.length && !clocks.length && !inventories.length
      && order(initialClock.at, oldClock.at, clock.at)
      && samples.every((sample) => order(sample.startedAt, sample.receivedAt)), "Late Home native clock drifted");
    // For one clock offset, each sample supplies an interval, not a point.
    const lowerOffset = Math.max(...samples.map((sample) => sample.at - sample.receivedAt / 1000));
    const upperOffset = Math.min(...samples.map((sample) => sample.at - sample.startedAt / 1000));
    need(lowerOffset <= upperOffset, "Late Home native clock samples have no common offset");
    need(original.every((r) => r.receivedAt <= ended) && prefix.slice(original.length).every((r) => r.receivedAt >= ended)
      && prefix.every((r) => !networkEvent(r) || !Number.isFinite(r.at) || r.at <= upperOffset + r.receivedAt / 1000),
    "Late Home network receipts contradict the original cutoff");
    // Retirement replay checks the terminal census against the original Runtime
    // journal. With no later Runtime context events, every live entry must be unchanged.
    need(Array.isArray(oldCensus.observedContexts) && isDeepStrictEqual(census.observedContexts, oldCensus.observedContexts)
      && !prefix.slice(original.indexOf(oldCensus) + 1).some((r) => r.event.startsWith("Runtime.executionContext")),
    "Late Home execution-context census differs from the continuous journal");
    const bindings = j.realms.filter((r) => r.realm === c.landingResources?.realm);
    const [binding] = bindings;
    const docs = j.documents.filter((r) => r.observer === c.landingResources?.observer);
    const [home] = docs;
    need(bindings.length === 1 && docs.length === 1 && home.path === "/" && home.realm === binding.realm
      && home.scope === c.landingResources.scope && home.frame === j.target.target && home.frame === binding.frame
      && home.loader === binding.loader && home.identityObservation?.uniqueId === binding.uniqueId
      && /^[a-f0-9]{64}$/.test(home.identityObservation.documentSha256)
      && census.observedContexts.every((r) => r.frame === home.frame)
      && [oldCensus, census].every((sample) => {
        const pages = sample.targets.filter((r) => r.context === j.target.context && r.type === "page");
        const contexts = sample.observedContexts.filter((r) => r.frame === home.frame && r.default);
        return pages.length === 1 && pages[0].target === j.target.target && pages[0].path === "/"
          && contexts.length === 1 && contexts[0].context === binding.context && contexts[0].uniqueId === binding.uniqueId;
      }), "Late Home target/loader/realm differs from terminal observation");
    need(prefix.slice(original.length).every(networkEvent), "Late Home native population changed after the original observation");
    const journal = { ...j, boundaries: { ...j.boundaries, endedAt: sealedAt },
      events: [...prefix.filter((r, i) => original[i] !== oldClock && original[i] !== oldCensus),
        { ...clock, phase: "terminal-native-clock" }, { ...census, phase: "terminal" }] };
    const network = reconcileNativeNetwork({ ...e, platformLifecycle: journal }, false, maxCleanupMs);
    const workers = replayWorkerAbsence(journal), peer = replayPeerApplicability(journal, workers, network);
    need(network.outcome === "reconciled" && workers.status === "verified" && peer.status === "verified" && peer.applicability === "empty-set",
      "Late Home network/worker/peer receipts do not reconcile");
    const late = network.requests.filter((r) => r.dispatch.receivedAt > c.landingSettledAt), ids = new Set(late.map((r) => r.dispatch.request));
    need(late.length && ids.size === late.length && prefix.slice(original.length).every((r) => ids.has(r.request)),
      "Late Home journal extension has unmatched work");
    const nativeKeys = new Map(), semantic = new Map();
    for (const { phaseKey } of network.requests) {
      const key = JSON.stringify(phaseKey);
      nativeKeys.set(key, (nativeKeys.get(key) ?? 0) + 1);
    }
    for (const row of e.requestLedger) {
      const key = JSON.stringify(semanticRequestKey(row));
      semantic.set(key, semantic.has(key) ? null : row);
    }
    const landingUpper = upperOffset + c.landingSettledAt / 1000;
    const rows = late.map(({ dispatch: d, response: r, terminal: finish, body, phaseKey }) => {
      need(d.method === "GET" && d.type === "Fetch" && d.sameDocumentOrigin === true && d.redirectStatus === null && d.redirectResponse == null
        && d.frame === home.frame && d.loader === home.loader && d.document?.urlSha256 === home.identityObservation.documentSha256
        && r?.status >= 200 && r.status < 300 && finish.event === "Network.loadingFinished",
      "Late Home request is not an exact successful GET from the bound document");
      need(d.at > landingUpper, "Late Home dispatch does not follow landing on the native clock");
      need(order(d.at, r.at, clock.at) && order(d.at, finish.at, clock.at), "Late Home response or terminal outside the native clock");
      need(order(d.receivedAt, r.receivedAt, finish.receivedAt, terminal.startedAt)
        && order(finish.receivedAt, body?.receivedAt, e.requestLedgerEndedAt), "Late Home request lacks terminal/upstream coverage");
      const key = JSON.stringify(phaseKey), match = semantic.get(key);
      need(match && nativeKeys.get(key) === 1, "Late Home request has no unique semantic match");
      return match;
    });
    const measured = { ...j, events: original.filter((r) => !networkEvent(r) || !ids.has(r.request)) };
    const semanticIds = new Set(rows.map((r) => r.id));
    const prior = reconcileNativeNetwork({ ...e, platformLifecycle: measured, requestLedger: e.requestLedger.filter((r) => !semanticIds.has(r.id)) },
      false, maxCleanupMs);
    const originalWorkers = replayWorkerAbsence(measured);
    need(prior.outcome === "reconciled" && originalWorkers.status === "verified"
      && replayPeerApplicability(measured, originalWorkers, prior).applicability === "empty-set",
    "Original observation lacks non-tail network/worker/peer proof");
    return { network, workers, peer, rows, retirementJournal: measured };
  } catch (error) {
    // This optional proof cannot turn a malformed or incomplete observation
    // into a target outcome. The original checks and diagnostics still run.
    return { reason: error instanceof TailRefusal ? error.message : "Malformed late Home observation" };
  }
}
