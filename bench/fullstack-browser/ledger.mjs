import assert from "node:assert/strict";
import { isDeepStrictEqual } from "node:util";
import { classifyNoJSRequests, defaultIconForDocument, nativeNetworkEvent, nativeNetworkRequests, nativeRequestClock } from "./lifecycle.mjs";
import { astroClientRouterPath, astroClientRouterSha256, svelteKitDataProof, svelteKitDataType } from "./navigation.mjs";
import { nativeOriginId } from "./cancellations.mjs";
import { encodedSha256 } from "./json-records.mjs";
import { settings } from "./contract.mjs";

const hash = /^[a-f0-9]{64}$/;
const text = (v) => typeof v === "string" && v.length > 0;
const finite = (v) => Number.isFinite(v) && v >= 0;
const integer = (v) => Number.isSafeInteger(v) && v >= 0;
const need = (ok, message) => assert.ok(ok, message);
const same = (a, b, message) => need(isDeepStrictEqual(a, b), message);
const exactKeys = (v, names, message) => same(Object.keys(v).sort(), [...names].sort(), message);
const reconciledRoutes = new WeakMap();

export function readbackEntries(e) {
  const m = e.mutationProbes;
  return [[e.storeBefore, "initial-store", "application"], ...e.steps.filter((r) => r.action.input).map((r) => [r.readback, r.action.id, "application"]),
    [m?.before, "mutation-baseline", "application"], [m?.otherContext?.before, "other-initial", "mutation-other"],
    [m?.otherContext?.after, "other-final", "mutation-other"], ...(m?.attempts ?? []).map((r) => [r.readback, `rejection-${r.kind}`, "application"])];
}

// Only the exact in-process result of successful reconciliation can name an
// original Document for a changed parser URL. Do not serialize this binding.
export function reconciledRouteOrigins(network, journal, journalSha256) {
  const proof = reconciledRoutes.get(network);
  return proof && proof.journal === journal && proof.journalSha256 === journalSha256 ? new Map(proof.origins) : null;
}

export function semanticRequestKey(r) {
  return [r.scheme, r.path, r.urlSha256, r.method, r.resource, r.status, r.completed, r.failure ?? null, r.bodySha256 ?? null, r.bytes?.decodedBody ?? null];
}

function sameDocumentQuery(action) {
  const q = action?.query;
  if (!q || action.input) return null;
  if (action.kind === "navigate") return isDeepStrictEqual(q, {}) ? {} : null;
  if (!text(q.seller)) return null;
  if (action.kind === "filter" && isDeepStrictEqual(q, { seller: q.seller })) return { seller: q.seller, sort: "asc" };
  if (!["asc", "desc"].includes(q.sort)) return null;
  const filter = { seller: q.seller, sort: q.sort };
  if (action.kind === "sort" && isDeepStrictEqual(q, filter)) return filter;
  if (action.kind === "show-all" && isDeepStrictEqual(q, { ...filter, all: true })) return { ...filter, offers: "all" };
  return null;
}

// This exact compiled Home route module is the only additional request proved
// by the production control, not a general allowance for SvelteKit scripts.
function svelteKitHomeNetwork(c, before, history, data, requests, clock, events) {
  const click = c.navigation.at;
  if (!clock?.startedAfter(data, click) || events.some((row) => row.event.startsWith("Network.") && Object.hasOwn(row, "at")
    && !clock.observedAfterNativeStart(row))) return false;
  const { startedAfter, latestHost } = clock;
  const rows = requests.filter((r) => r !== data && (r.dispatch.receivedAt >= c.before.at || latestHost(r.terminal) >= click));
  if (rows.length > 1 || c.requests.length !== rows.length + 1) return false;
  return rows.every((row) => {
    const { dispatch: d, response, terminal, phaseKey } = row;
    return d.frame === before.frame && d.loader === before.loader && d.sameDocumentOrigin === true
      && d.document?.urlSha256 === before.identityObservation.documentSha256 && d.redirectStatus === null
      && d.method === "GET" && d.type === "Script" && d.path === "/_app/immutable/nodes/2.CMm892Zv.js"
      && response?.status === 200 && response.mime === "text/javascript" && terminal?.event === "Network.loadingFinished"
      && startedAfter(row, click) && terminal.receivedAt <= history.receivedAt
      && c.requests.filter((request) => request.bodySha256 === "94317f9fdfaec1a7c1297b41c4ac26b1287579343950991ac31cb3f3f0c3f4a9"
        && isDeepStrictEqual(semanticRequestKey(request), phaseKey)).length === 1;
  });
}

function bindLivewireHome(evidence, network, route, maxCleanupMs) {
  const { nativeCleanup: c, platformLifecycle: j, requestLedger: ledger, steps } = evidence;
  const { before, doc, document, request } = route;
  const last = steps?.at(-1), checkpoint = c?.livewireHomeResources;
  const clock = nativeRequestClock(j.events), click = c?.navigation?.at;
  const matches = (r) => isDeepStrictEqual(semanticRequestKey(r), request.phaseKey);
  const assigned = c?.requests?.[0], final = ledger.filter(matches);
  const ordered = (...times) => times.every((at, i) => finite(at) && (!i || times[i - 1] <= at));
  const scope = (sample, doc) => sample?.realm === doc.realm && sample.scope === doc.scope && sample.scriptExecutionEnabled === true;
  const origin = document.body && { requestId: document.body.originId, sha256: document.body.bodySha256 };
  need(c?.navigation?.via === "native-header-link" && c.navigation.path === "/" && doc === j.documents.at(-1)
    && origin && isDeepStrictEqual(last?.dom?.originatingResponse, origin) && last.dom.observer === before.observer
    && last.action?.path === before.path && scope(last.resources, before) && scope(c.before, before)
    && c.before.document?.path === before.path && scope(c.after, doc) && c.after.document?.path === "/"
    && scope(checkpoint, doc) && checkpoint.observer === doc.observer && checkpoint.document?.path === "/"
    && ordered(last.resources.at, before.observedAt, before.identityObservation.finishedAt, c.before.at, click,
      request.dispatch.receivedAt, request.terminal.receivedAt, c.after.at, checkpoint.at,
      doc.observedAt, doc.identityObservation.finishedAt, j.boundaries.terminalStartedAt)
    && ordered(request.terminal.receivedAt, request.body?.receivedAt, doc.observedAt)
    && checkpoint.at - click <= maxCleanupMs && clock?.startedAfter(request, click)
    && clock.observedAfterNativeStart(request.terminal),
  "Livewire Home response does not bind to the header link and retained document checkpoint");
  need(Array.isArray(c.requests) && c.requests.length === 1 && final.length === 1 && assigned?.transport === "fetch"
    && typeof assigned.type === "string" && /^text\/html(?:\s*;|$)/i.test(assigned.type)
    && isDeepStrictEqual(assigned.query, {}) && isDeepStrictEqual(assigned, final[0])
    && !steps.some((s) => s.requests?.some(({ id }) => id === assigned.id))
    && !c.probe?.requests?.some(({ id }) => id === assigned.id),
  "Livewire Home does not bind to one cleanup HTML Fetch");
  need(network.requests.every((r) => r === request || r.dispatch.receivedAt < c.before.at
    && (r.body?.receivedAt ?? r.terminal.receivedAt) < c.before.at
    && clock.observedAfterNativeStart(r.terminal) && clock.latestHost(r.terminal) < c.before.at)
    && network.browserAttempts.filter(({ retainedHome }) => retainedHome === doc).length <= 1,
  "Livewire Home retains an unassigned native request or duplicate default icon");

  // The earlier parser read cannot establish where the page is at the seal.
  const { target, boundaries: b } = j, { documentSha256, uniqueId, finishedAt } = doc.identityObservation;
  const [inventory, ...duplicates] = j.events.filter((r) => r.event === "Target.getTargets" && r.phase === "terminal");
  const pages = inventory?.targets?.filter((r) => r.target === doc.frame) ?? [];
  const contexts = inventory?.observedContexts?.filter((r) => r.frame === doc.frame && r.default === true) ?? [];
  const binding = j.realms.find((r) => r.realm === doc.realm);
  need(inventory && !duplicates.length && ordered(finishedAt, b.terminalStartedAt, inventory.startedAt, inventory.receivedAt, b.endedAt)
    && doc.frame === target.target && text(target.context) && pages.length === 1
    && pages[0].context === target.context && pages[0].type === "page"
    && pages[0].scheme === "http:" && pages[0].path === "/" && pages[0].urlSha256 === documentSha256
    && contexts.length === 1 && contexts[0].uniqueId === uniqueId && contexts[0].context === binding?.context
    && !j.events.some((r) => r.receivedAt >= c.after.at && (
      r.event === "Target.targetInfoChanged" && r.target === doc.frame && r.urlSha256 !== documentSha256
      || r.event === "Page.navigatedWithinDocument" && r.frame === doc.frame && (r.loader !== doc.loader || r.urlSha256 !== documentSha256)
      || r.event === "Target.targetDestroyed" && r.target === doc.frame
      || ["Page.frameNavigated", "Page.frameDetached"].includes(r.event) && r.frame === doc.frame
      || r.event === "Runtime.executionContextsCleared"
      || r.event === "Runtime.executionContextDestroyed" && (r.context === binding.context || r.uniqueId === uniqueId)
      || r.event === "Runtime.executionContextCreated" && (r.context === binding.context || r.default === true && r.frame === doc.frame))),
  "Exact Livewire Home did not remain the live document through the seal");
}

function bindSameDocumentReads(evidence, network, maxCleanupMs) {
  const svelteKit = evidence.architecture === "sveltekit" && evidence.environment?.js === true;
  const j = evidence.platformLifecycle;
  const hotwire = evidence.architecture === "hotwire" && evidence.environment?.js === true;
  need(!hotwire || j.contextConfiguration?.hotwireHome === true, "Hotwire JS context lacks Home observation");
  const livewire = evidence.architecture === "livewire" && evidence.environment?.js === true;
  need(!livewire || j.contextConfiguration?.livewireHome === true, "Livewire JS context lacks Home observation");
  const cleanup = evidence.nativeCleanup;
  if (j.contextConfiguration?.livewireHome === true) {
    need(livewire && j.contextConfiguration.javaScriptEnabled === true, "Livewire Home requires a Livewire JS context");
    if (cleanup?.livewireHomeResources !== undefined || cleanup?.before?.realm && cleanup.before.realm === cleanup.after?.realm) {
      const [route] = network.routeReads;
      need(network.routeReads.length === 1 && route.livewireHome === true, "Livewire cleanup lacks exactly one observed Home route");
      bindLivewireHome(evidence, network, route, maxCleanupMs);
      return;
    }
  }
  need(cleanup?.livewireHomeResources === undefined, "Livewire Home checkpoint has no matching JS context");
  if (svelteKit && cleanup?.navigation?.path === "/" && text(cleanup.before?.realm)
    && cleanup.before.realm === cleanup.after?.realm) {
    need(network.routeReads.filter(({ doc, svelteKitHistory }) => doc.path === "/" && svelteKitHistory).length === 1,
      "SvelteKit same-document cleanup lacks exactly one observed Home route");
  }
  if (hotwire && text(cleanup?.before?.realm) && cleanup.before.realm === cleanup.after?.realm) {
    need(cleanup.navigation?.path === "/" && cleanup.after.document?.path === "/", "Hotwire same-document cleanup must land on Home");
    need(network.routeReads.filter(({ hotwireHistory }) => hotwireHistory).length === 1,
      "Hotwire same-document cleanup lacks exactly one observed Home route");
  }
  if (!network.routeReads.length) return;
  const { steps, requestLedger: ledger } = evidence;
  need(Array.isArray(steps), "Same-document parser URL requires an action ledger");
  const initial = steps[0]?.dom?.native;
  const astro = evidence.architecture === "astro" && evidence.environment?.js === true && initial?.markers?.astro === true
    && Array.isArray(initial.scriptPaths) && initial.scriptPaths.includes(astroClientRouterPath);
  const clock = svelteKit || hotwire || astro ? nativeRequestClock(j.events) : null;
  // The native requests are Fetches; the semantic transports are not interchangeable.
  const transport = evidence.architecture === "corten" || astro ? "fetch"
    : evidence.architecture === "hotwire" && initial?.turbo === true && initial.turboDisabled === false ? "turbo" : svelteKit ? "router" : null;
  need(transport, "Same-document parser URL requires a supported action ledger architecture");
  const ordered = (...times) => times.every((t, i) => finite(t) && (!i || times[i - 1] <= t));
  const used = new Set();
  for (const { before, doc, document, request, svelteKitHistory, hotwireHistory } of network.routeReads) {
    need(Boolean(svelteKitHistory) === svelteKit, "Same-document route kind differs from the observed architecture");
    const data = (r) => r?.method === "GET" && r.resource === "fetch" && svelteKitDataType(r.type)
      && svelteKitDataProof(r.nativeData, r.bytes?.decodedBody)
      && (doc.path === "/" ? r.path === "/__data.json" && r.transport === "fetch"
        : r.transport === "router" && r.path === doc.path + "/__data.json");
    const origin = document.body && { requestId: document.body.originId, sha256: document.body.bodySha256 };
    if (hotwireHistory) {
      const c = cleanup, terminal = c?.hotwireHomeResources, last = steps.at(-1);
      const matches = (row) => isDeepStrictEqual(semanticRequestKey(row), request.phaseKey);
      const rows = c?.requests?.filter(matches) ?? [];
      const [assigned] = rows, exact = ledger.filter(matches), [final] = exact;
      need(hotwire && transport === "turbo" && doc === j.documents.at(-1)
        && c?.navigation?.via === "native-header-link" && c.navigation.path === "/" && c.before?.document?.path === before.path
        && origin && isDeepStrictEqual(last?.dom?.originatingResponse, origin) && last.dom.observer === before.observer
        && last.resources?.scope === before.scope && last.resources.realm === before.realm
        && c.before.scope === before.scope && c.before.realm === before.realm && c.after?.scope === doc.scope && c.after.realm === doc.realm
        && c.after.document?.path === "/" && before.scope !== doc.scope
        && terminal?.scope === doc.scope && terminal.realm === doc.realm && terminal.observer === doc.observer && terminal.document?.path === "/"
        && ordered(last.resources.at, before.observedAt, before.identityObservation.finishedAt, c.before.at, c.navigation.at,
          request.dispatch.receivedAt, request.terminal.receivedAt, hotwireHistory.receivedAt, c.after.at, terminal.at, doc.observedAt)
        && clock?.startedAfter(request, c.navigation.at)
        && clock.observedAfterNativeStart(request.terminal)
        && rows.length === 1 && exact.length === 1 && !used.has(assigned.id) && final.transport === "turbo"
        && isDeepStrictEqual(final.query, {}) && isDeepStrictEqual(final, assigned)
        && !steps.some((row) => row.requests?.some(({ id }) => id === final.id))
        && !c.probe?.requests?.some(({ id }) => id === final.id), "Hotwire Home response does not bind to the observed cleanup");
      used.add(assigned.id);
      // A request seen before the checkpoint still belongs to this check if
      // its native terminal does not prove it had already finished.
      const nativeCleanup = network.requests.filter(({ dispatch, terminal }) => dispatch.receivedAt >= c.before.at
        || !terminal || !clock.observedAfterNativeStart(terminal) || clock.latestHost(terminal) >= c.before.at);
      const prefetches = nativeCleanup.filter((r) => r !== request);
      need(nativeCleanup.includes(request) && prefetches.length <= 1 && c.requests.length === nativeCleanup.length,
        "Hotwire cleanup retains an unassigned request");
      for (const prefetch of prefetches) {
        const { dispatch: d, response: res, terminal: finished, body } = prefetch;
        const extra = j.events.filter((r) => r.event === "Network.requestWillBeSentExtraInfo" && r.request === d.request);
        need(extra.length === 1 && extra[0].turboPurpose === "prefetch" && extra[0].at === res?.timing?.requestTime
          && d.frame === doc.frame && d.loader === doc.loader && d.sameDocumentOrigin === true && d.type === "Fetch" && d.method === "GET"
          && d.redirectStatus === null && d.scheme === "http:" && d.path === "/" && d.urlSha256 === doc.identityObservation.documentSha256
          && [before.identityObservation.documentSha256, doc.identityObservation.documentSha256].includes(d.document?.urlSha256)
          && res?.status === 200 && /^text\/html(?:\s*;|$)/i.test(res.mime) && finished?.event === "Network.loadingFinished"
          && clock.startedAfter(prefetch, c.navigation.at) && clock.observedAfterNativeStart(finished)
          && ordered(d.receivedAt, finished.receivedAt, c.after.at) && ordered(finished.receivedAt, body?.receivedAt, doc.observedAt),
        "Hotwire cleanup request is not a completed same-origin Home prefetch");
        const samePrefetch = (row) => isDeepStrictEqual(semanticRequestKey(row), prefetch.phaseKey);
        const matches = c.requests.filter(samePrefetch), [row] = matches, linked = ledger.filter(samePrefetch);
        need(matches.length === 1 && linked.length === 1 && row.transport === "turbo" && isDeepStrictEqual(row.query, {})
          && !used.has(row.id) && isDeepStrictEqual(row, linked[0])
          && !steps.some((step) => step.requests?.some(({ id }) => id === row.id)) && !c.probe?.requests?.some(({ id }) => id === row.id),
        "Hotwire prefetch does not bind uniquely to the cleanup ledger");
        used.add(row.id);
      }
      continue;
    }
    if (svelteKit && doc.path === "/") {
      const c = evidence.nativeCleanup, terminal = c?.svelteKitTerminalResources, last = steps.at(-1);
      const rows = c?.requests?.filter(data) ?? [], [assigned] = rows;
      const final = assigned && ledger.find((r) => r.id === assigned.id);
      need(doc === j.documents.at(-1) && c?.navigation?.via === "native-header-link" && c.navigation.path === "/"
        && finite(last?.resources?.at) && last.resources.at <= before.observedAt
        && !j.events.some((r) => r !== svelteKitHistory && r.event === "Page.navigatedWithinDocument"
          && last.resources.at <= r.receivedAt && r.receivedAt <= j.boundaries.endedAt)
        && origin && isDeepStrictEqual(last?.dom?.originatingResponse, origin) && last.dom.observer === before.observer
        && last.resources?.scope === before.scope && c.before?.scope === before.scope && c.before.realm === before.realm
        && c.after?.scope === doc.scope && c.after.realm === doc.realm && c.after.document?.path === "/"
        && before.scope !== doc.scope && terminal?.scope === doc.scope && terminal.realm === doc.realm && terminal.observer === doc.observer
        && terminal.document?.path === "/"
        && ordered(before.identityObservation.finishedAt, c.before.at, c.navigation.at, request.dispatch.receivedAt,
          request.terminal.receivedAt, svelteKitHistory.receivedAt, c.after.at, terminal.at, doc.observedAt)
        && rows.length === 1 && final && !used.has(assigned.id) && data(final) && isDeepStrictEqual(final, assigned)
        && isDeepStrictEqual(final.query, {}) && isDeepStrictEqual(semanticRequestKey(final), request.phaseKey)
        && !steps.some((r) => r.requests?.some(({ id }) => id === final.id)),
      "SvelteKit Home data response does not bind to the observed cleanup");
      need(svelteKitHomeNetwork(c, before, svelteKitHistory, request, network.requests, clock, j.events), "Unproved request in SvelteKit Home cleanup");
      used.add(assigned.id);
      continue;
    }
    const matches = steps.filter((row) => row.dom?.observer === doc.observer);
    need(matches.length === 1, "Same-document parser URL lacks a unique action");
    const row = matches[0], prior = steps[steps.indexOf(row) - 1], query = sameDocumentQuery(row.action);
    need(query && row.action.path === doc.path && origin && prior?.dom?.observer === before.observer
      && prior.dom.scope === before.scope && prior.dom.url?.path === before.path
      && row.dom.action === row.action.id && row.dom.extractionComplete === true && row.dom.scope === doc.scope
      && row.dom.url?.path === doc.path && isDeepStrictEqual(row.dom.url.query, query)
      && isDeepStrictEqual(row.dom.originatingResponse, origin) && isDeepStrictEqual(prior.dom.originatingResponse, origin)
      && [row.resourcesAtDOM, row.resources].every((s) => s?.realm === doc.realm && s.scope === doc.scope && s.scriptExecutionEnabled === true)
      && prior.resources?.realm === before.realm && prior.resources.scope === before.scope
      && (!svelteKit || ordered(request.terminal.receivedAt, svelteKitHistory.receivedAt, row.resourcesAtDOM.at))
      && ordered(prior.resources.at, before.observedAt, before.identityObservation.finishedAt, row.dispatchStartedAt,
        request.dispatch.receivedAt, request.terminal.receivedAt, request.body?.receivedAt, row.resourcesAtDOM.at, row.resources.at, doc.observedAt),
    "Same-document parser URL does not bind to the action, original Document or observation window");
    need(!svelteKit || clock?.startedAfter(request, row.dispatchStartedAt), "SvelteKit item request did not start after the action");
    need(!astro || clock?.startedAfter(request, row.dispatchStartedAt), "Astro item request did not start after the action");
    if (astro) {
      const histories = j.events.filter((r) => r.event === "Page.navigatedWithinDocument" && r.frame === doc.frame
        && row.dispatchStartedAt <= r.receivedAt && r.receivedAt <= doc.identityObservation.finishedAt);
      const history = histories.at(-1), initiator = request.dispatch.astroInitiator;
      const scripts = network.requests.filter(({ dispatch: d }) => d.frame === doc.frame && d.loader === doc.loader && d.path === astroClientRouterPath);
      const [script] = scripts, realm = j.realms.find((r) => r.realm === doc.realm);
      const matchesCaller = (receipt) => receipt?.realm === doc.realm && receipt.scope === doc.scope
        && receipt.frame === doc.frame && receipt.loader === doc.loader && isDeepStrictEqual(initiator, {
          scriptId: receipt.scriptId, context: receipt.context, uniqueId: receipt.uniqueId,
          urlSha256: receipt.urlSha256, scriptSha256: receipt.scriptSha256,
        });
      // ClientRouter may update history state at the original address before
      // the one change to the new URL. An intermediate destination is not proved.
      need(j.contextConfiguration?.astroHistory === true && request.dispatch.initiator?.type === "script"
        && typeof initiator?.scriptId === "string" && /^\d{1,16}$/.test(initiator.scriptId)
        && initiator.context === realm?.context && initiator.uniqueId === doc.identityObservation.uniqueId
        && matchesCaller(row.astroRuntimeAtDOM) && matchesCaller(row.astroRuntimeResources)
        && scripts.length === 1 && script.dispatch.type === "Script" && script.dispatch.method === "GET"
        && script.dispatch.redirectStatus === null && script.dispatch.sameDocumentOrigin === true && script.response?.status === 200
        && script.dispatch.urlSha256 === initiator.urlSha256 && initiator.scriptSha256 === astroClientRouterSha256
        && script.body?.bodySha256 === initiator.scriptSha256 && ordered(script.body.receivedAt, request.dispatch.receivedAt)
        && history && histories.length <= 3
        && histories.every((r) => r.navigationType === "historyApi" && r.loader === doc.loader && r.scheme === request.dispatch.scheme)
        && before.identityObservation.documentSha256 !== doc.identityObservation.documentSha256
        && histories.slice(0, -1).every((r) => r.path === before.path && r.urlSha256 === before.identityObservation.documentSha256)
        && history.path === doc.path
        && history.urlSha256 === doc.identityObservation.documentSha256
        && ordered(request.terminal.receivedAt, history.receivedAt, row.resourcesAtDOM.at),
      "Astro item fetch lacks a ClientRouter initiator and bound address change");
    }
    const html = (r) => r?.method === "GET" && r.resource === "fetch" && typeof r.type === "string" && /^text\/html(?:\s*;|$)/i.test(r.type);
    const rows = Array.isArray(row.requests) ? row.requests.filter(svelteKit ? data : html) : [];
    const assigned = rows[0];
    const final = rows.length === 1 && ledger.find((r) => r.id === assigned.id);
    need(final && !used.has(assigned.id) && final.transport === transport && (!svelteKit || data(final))
      && !assigned.intentionallyDisabledPreload && !final.intentionallyDisabledPreload
      && isDeepStrictEqual(final.query, query) && isDeepStrictEqual(semanticRequestKey(final), request.phaseKey)
      && steps.filter((s) => Array.isArray(s.requests) && s.requests.some((r) => r.id === final.id)).length === 1,
    "Same-document parser URL lacks one matching action and final HTML response");
    // Like reconcileRequests, compare the receipt, not a phase-local diagnostic.
    const { intentionallyDisabledPreload: phaseClassification, ...phase } = assigned;
    const { intentionallyDisabledPreload: finalClassification, ...terminal } = final;
    same(phase, terminal, "Same-document action response differs from its final ledger row");
    used.add(assigned.id);
  }
}

// Recompute from raw rows, never from an earlier positive qualification flag.
export function reconcileRequests(evidence, navigation = null, jsNavigation = null, lateHome = [], failedCleanupRequest = null) {
  const result = { outcome: "unknown", reasons: [], assignments: [] };
  try {
    const alternate = navigation?.outcome === "proved";
    const disabled = new Set(alternate ? navigation.requests.filter((r) => r.classification === "intentionally-disabled-preload").map((r) => r.request) : []);
    assert.ok(Array.isArray(evidence.requestLedger), "Final native request ledger unavailable");
    const final = new Map();
    for (const row of evidence.requestLedger) {
      assert.ok(typeof row?.id === "string" && row.id && !final.has(row.id), "Missing/duplicate final request ID");
      assert.ok(!row.captureError && (disabled.has(row.id)
        ? row.completed === false && row.status === null && Boolean(row.failure)
        : row.id === failedCleanupRequest
          ? row.completed === false && row.status === 200 && row.failure === "net::ERR_ABORTED"
        : row.completed === true && !row.failure && Number.isInteger(row.status) && row.status >= 100 && row.status <= 599), `Failed/unfinished final request ${row.id}`);
      final.set(row.id, row);
    }
    const assigned = new Set();
    const include = (rows, phase) => {
      assert.ok(Array.isArray(rows), `Native request ledger unavailable for ${phase}`);
      for (const row of rows) {
        assert.ok(row?.id && final.has(row.id) && !assigned.has(row.id), `Unmatched/duplicate assigned request ${row?.id}`);
        if (row.id === failedCleanupRequest) need(phase === "cleanup-navigation", "Observed cancellation is outside cleanup");
        // This classification is local to the step snapshot, not an outcome waiver.
        const { intentionallyDisabledPreload, ...native } = row;
        const { intentionallyDisabledPreload: finalClassification, ...terminal } = final.get(row.id);
        if (disabled.has(row.id)) {
          // Later documents can preload the same URL and change these diagnostic
          // candidates. The independent native phase ledger supplies this match.
          delete native.cancellation; delete terminal.cancellation;
          same(native, terminal, `Stale request outcome/evidence ${row.id}`);
        } else assert.deepEqual(native, terminal, `Stale request outcome/evidence ${row.id}`);
        assigned.add(row.id); result.assignments.push({ request: row.id, phase });
      }
    };
    assert.ok(Array.isArray(evidence.steps), "Native step request assignments unavailable");
    for (const row of evidence.steps) include(row.requests, row.action.id);
    include(evidence.nativeCleanup?.requests, "cleanup-navigation");
    if (!alternate && !(jsNavigation?.outcome === "proved" && jsNavigation.cleanup))
      include(evidence.nativeCleanup?.probe?.requests, "retired-event-probe");
    include(lateHome, "late-home");
    if (failedCleanupRequest !== null) need(assigned.has(failedCleanupRequest), "Observed cleanup cancellation is missing");
    for (const id of final.keys()) assert.ok(assigned.has(id), `Unassigned final native request ${id}`);
    assert.deepEqual(evidence.networkFailures, [], "Final network observer errors remain or were not retained");
    assert.deepEqual(evidence.runtimeErrors, [], "Final browser errors remain or were not retained");
    result.outcome = "reconciled";
  } catch (error) { result.reasons.push(error.message); }
  return result;
}

function leptosHomeReplacement(journal, requests, { before, after, navigation }) {
  const at = navigation.at, frame = journal.target.target;
  const opening = journal.documents.findLast((d) => d.realm === before.realm && d.scope === before.scope
    && d.path === before.document?.path && d.identityObservation?.finishedAt <= at);
  const landing = journal.documents.at(-1);
  if (!opening || landing?.realm !== after.realm || landing.scope !== after.scope || landing.path !== "/"
    || before.realm === after.realm || opening.frame !== frame || landing.frame !== frame || opening.loader === landing.loader
    || landing.observedAt < after.at) return false;
  const completed = (doc) => {
    const binding = journal.realms.find((r) => r.realm === doc.realm);
    if (!binding || !journal.events.some((e) => e.event === "Runtime.executionContextCreated" && e.default === true
      && e.frame === frame && e.context === binding.context && e.uniqueId === doc.identityObservation?.uniqueId
      && e.receivedAt <= binding.observedAt)) return null;
    return requests.find(({ dispatch: d, terminal }) => d.type === "Document" && d.frame === frame && d.loader === doc.loader
      && d.urlSha256 === doc.identityObservation.documentSha256 && terminal?.event === "Network.loadingFinished");
  };
  const origin = completed(opening), destination = completed(landing);
  const commits = journal.events.filter((e) => e.event === "Page.frameNavigated" && e.frame === frame);
  const from = commits.findLast((e) => e.receivedAt < at), to = commits.find((e) => e.receivedAt >= at);
  return Boolean(origin && destination && origin.terminal.receivedAt <= at && destination.dispatch.method === "GET"
    && at <= destination.dispatch.receivedAt && opening.identityObservation.uniqueId !== landing.identityObservation.uniqueId
    && from?.loader === opening.loader && to?.loader === landing.loader && to.path === "/" && to.navigationType === "Navigation"
    && destination.dispatch.receivedAt <= to.receivedAt && to.receivedAt <= after.at
    && commits.findLast((e) => e.receivedAt <= after.at) === to);
}

function landingIconSettlement(evidence, attempts, maxCleanupMs) {
  const c = evidence.nativeCleanup, j = evidence.platformLifecycle;
  const start = c?.navigation?.at, settled = c?.landingSettledAt;
  const end = Math.min(j?.boundaries?.terminalStartedAt, start + maxCleanupMs);
  if (c?.outcome !== "unsupported" || c.navigation?.via !== "native-header-link" || c.navigation.path !== "/"
    || !text(c.before?.realm) || !text(c.after?.realm) || !text(c.after.scope) || c.before.realm === c.after.realm
    || !finite(start) || !finite(settled) || !(start <= settled && settled < end)
    || !text(c.landingResources?.observer)) return;
  const docs = j.documents.filter((d) => d.observer === c.landingResources.observer && d.realm === c.after.realm
    && d.scope === c.after.scope && d.path === c.navigation.path);
  if (docs.length !== 1) return;
  const clock = nativeRequestClock(j.events);
  const matches = attempts.filter(({ dispatch, terminal, retainedHome }) => !retainedHome && settled < terminal.receivedAt && terminal.receivedAt <= end
    && clock?.dispatchedAfter(dispatch, start) && defaultIconForDocument(dispatch, docs[0]));
  if (matches.length !== 1) return;
  const [{ dispatch, terminal }] = matches;
  return { request: dispatch.request, dispatchReceivedAt: dispatch.receivedAt, terminalReceivedAt: terminal.receivedAt };
}

export function capturedLandingIconSettlement(evidence, maxCleanupMs) {
  const j = evidence.platformLifecycle, settled = evidence.nativeCleanup?.landingSettledAt;
  if (!finite(settled) || !j?.events.some((r) => r.event === "Network.loadingFailed" && r.canceled === true
    && r.receivedAt > settled && r.receivedAt <= j.boundaries.terminalStartedAt)) return;
  return landingIconSettlement(evidence, nativeNetworkRequests(j).browserAttempts, maxCleanupMs);
}

// This is multiset conservation, not a guessed bijection between protocol IDs.
export function reconcileNativeNetwork(evidence, documentNavigation = evidence.documentNavigationProof !== undefined, maxCleanupMs = settings.maxCleanupMs) {
  const result = { outcome: "unknown", reasons: [], namespace: null, requests: [] };
  try {
    const j = evidence.platformLifecycle, events = j?.events;
    need(Array.isArray(events) && events.length <= 100000, "Native network journal unavailable");
    const observers = events.filter((e) => e.event === "native-network-observer");
    need(observers.length === 1, "Native network observer namespace missing/duplicated");
    const ns = observers[0];
    exactKeys(ns, ["event", "namespaceKind", "observerSession", "targetId", "receivedAt"], "Unknown native observer namespace field");
    need(ns.namespaceKind === "observer-assigned" && text(ns.observerSession) && text(ns.targetId) && ns.targetId === j.target?.target
      && finite(ns.receivedAt) && ns.receivedAt <= j.boundaries?.startedAt, "Native observer/target binding unavailable");
    const inventories = events.filter((e) => e.event === "Target.getTargets" && e.phase === "initial");
    need(inventories.length === 1 && inventories[0].targets?.filter((t) => t.target === ns.targetId && t.context === j.target.context && t.type === "page").length === 1,
      "Native observer target lacks actual discovery inventory");
    const classified = documentNavigation ? classifyNoJSRequests(j) : null;
    if (classified) need(classified.outcome === "classified", classified.reasons.join("; ") || "Native no-JS requests not completely classified");
    const classes = new Map((classified?.requests ?? []).map((r) => [JSON.stringify([r.dispatch.request, r.dispatch.at]), r.classification]));
    const disabled = new Set((classified?.requests ?? []).filter((r) => r.classification === "intentionally-disabled-preload"
      && r.dispatch.method === "GET" && !r.response && r.terminal?.blockedReason === "csp" && r.terminal.errorText === "" && r.terminal.canceled === false)
      .map((r) => r.dispatch.request));
    const network = nativeNetworkRequests(j, disabled); need(!network.reasons.length, network.reasons.join("; "));
    const c = evidence.nativeCleanup, lastAction = evidence.steps?.at(-1), last = lastAction?.resources, before = c?.before, target = c?.after;
    const lateIcon = c?.landingIconSettlement;
    if (lateIcon !== undefined) need(isDeepStrictEqual(lateIcon, landingIconSettlement(evidence, network.browserAttempts, maxCleanupMs)),
      "Native landing icon settlement does not match the bounded cancellation");
    const livewireHome = network.routeReads.find((route) => route.livewireHome);
    if (network.browserAttempts.length || livewireHome) {
      // The closure journal can contradict a sealed icon, but cannot supply
      // dispatch, cancellation, or document observations to its proof.
      const closedJournal = evidence.harnessClosedLifecycle, closed = closedJournal?.events;
      if (evidence.cleanup || closedJournal?.observationFailures?.length || livewireHome) {
        const { closeStartedAt, closeCompletedAt, contextClosed } = evidence.cleanup ?? {};
        need(contextClosed === true && finite(closeStartedAt) && finite(closeCompletedAt)
          && j.boundaries.endedAt <= closeStartedAt && closeStartedAt <= closeCompletedAt
          && Array.isArray(closed) && closed.length >= events.length
          && Array.isArray(closedJournal.observationFailures)
          && closedJournal.observationFailures.some((r) => r?.phase === "page-session-closed")
          && closedJournal.observationFailures.every((r) => ["page-session-closed", "inspector-detached"].includes(r?.phase)
            && finite(r.at) && closeStartedAt <= r.at && r.at <= closeCompletedAt),
        "Native icon observer coverage ended before verified context close");
      }
      if (livewireHome) need(events.every((row, i) => isDeepStrictEqual(row, closed[i])),
        "Post-seal journal differs from the sealed Livewire Home observations");
      if (closed !== undefined) {
        need(Array.isArray(closed) && closed.length <= 100000, "Invalid post-seal lifecycle journal");
        const icons = new Set(network.browserAttempts.map(({ dispatch }) => dispatch.request));
        for (let i = events.length; i < closed.length; i++) {
          const r = closed[i];
          if (!nativeNetworkEvent(r)) continue;
          need(!icons.has(r.request), "Post-seal network receipt contradicts a pre-wire icon attempt");
          need(!livewireHome || r.request !== livewireHome.request.dispatch.request,
            "Post-seal network receipt contradicts the sealed Livewire Home Fetch");
          need(!livewireHome, "Unassigned native network receipt after the Livewire Home seal");
        }
      }
      if (livewireHome) same(evidence.harnessClosedRequestLedger, evidence.requestLedger,
        "Browser request ledger changed after the Livewire Home seal");
      const phases = (evidence.steps ?? []).map((step) => ({
        start: step.dispatchStartedAt, end: step.resources?.at, sample: step.resources, observer: step.dom?.observer, path: step.dom?.url?.path,
      }));
      const iconClock = network.browserAttempts.length ? nativeRequestClock(events) : null;
      for (const { dispatch, terminal, retainedHome } of network.browserAttempts) {
        // The existing same-document cleanup proof below checks both
        // checkpoints and the history binding. There is no late cutoff here.
        const route = retainedHome && network.routeReads.find(({ doc }) => doc === retainedHome);
        const retainedSample = route?.livewireHome ? c?.livewireHomeResources : route?.hotwireHistory ? c?.hotwireHomeResources
          : route?.svelteKitHistory ? c?.svelteKitTerminalResources : target;
        const retainedWindow = retainedHome && {
          start: c?.navigation?.at, end: retainedSample?.at, sample: retainedSample, observer: retainedHome.observer, path: c?.navigation?.path,
        };
        // Only this exact cancellation can use the later native cutoff. The
        // action and ordinary Playwright landing windows do not move.
        const landingEnd = lateIcon?.request === dispatch.request ? lateIcon.terminalReceivedAt : c?.landingSettledAt;
        const landing = retainedWindow ?? (finite(landingEnd) ? {
          start: c.navigation?.at, end: landingEnd, sample: c.after, observer: c.landingResources?.observer, path: c.navigation?.path,
        } : null);
        const windows = landing ? [...phases, landing] : phases;
        const matches = windows.filter(({ start, end }) => finite(start) && finite(end) && iconClock?.dispatchedAfter(dispatch, start)
          && terminal.receivedAt <= end && end <= j.boundaries.terminalStartedAt);
        const { sample, observer, path } = matches[0] ?? {};
        // Home can begin before the old document leaves. The time window
        // alone does not make the outgoing loader's icon a landing request.
        const documents = text(observer) && text(sample?.realm) && text(sample.scope) && text(path)
          ? j.documents.filter((d) => d.observer === observer && d.realm === sample.realm && d.scope === sample.scope && d.path === path) : [];
        const [doc] = documents;
        need(matches.length === 1 && documents.length === 1 && defaultIconForDocument(dispatch, doc)
          && (retainedHome ? matches[0] === retainedWindow && doc === retainedHome
            && retainedWindow.end <= retainedWindow.start + maxCleanupMs : !finite(landingEnd) || terminal.receivedAt <= landingEnd)
          && finite(sample.at) && sample.at <= doc.observedAt && doc.identityObservation.finishedAt <= j.boundaries.terminalStartedAt
          && j.realms.some((r) => r.realm === doc.realm && r.frame === doc.frame && r.loader === doc.loader && r.uniqueId === doc.identityObservation.uniqueId),
        "Native-only icon attempt lacks an in-window action or landing document assignment");
      }
    }
    const leptosCleanup = evidence.architecture === "leptos" && evidence.environment?.js === true
      && (c?.navigation != null || target != null || c?.outcome === "observed");
    if (leptosCleanup || network.historyHomes.length) {
      const { before: opening, doc } = network.historyHomes[0] ?? {};
      const home = leptosCleanup && c.navigation?.via === "native-header-link" && c.navigation.path === "/"
        && target?.document?.path === "/" && text(before?.realm) && text(target.realm)
        && text(before.scope) && text(target.scope) && before.scope !== target.scope
        && before.scope === last?.scope && before.realm === last.realm
        && [before.at, c.navigation.at, target.at].every(finite) && before.at <= c.navigation.at && c.navigation.at <= target.at;
      const replacement = home && !network.historyHomes.length && leptosHomeReplacement(j, network.requests, c);
      const scopes = Array.isArray(target?.scopes) ? target.scopes.filter((s) => s?.scope === target.scope) : [];
      need(replacement || home && network.historyHomes.length === 1 && before.realm === target.realm
        && opening.observer === lastAction.dom?.observer && opening.scope === lastAction.dom?.scope
        && opening.scope === before.scope && opening.realm === before.realm
        && opening.path === before.document?.path && opening.observedAt <= before.at
        && j.documents.filter((d) => d.observer === opening.observer).length === 1
        && doc.realm === target.realm && doc.scope === target.scope
        && scopes.length === 1 && scopes[0].connected === true
        && (c.outcome !== "observed" || c.released?.realm === target.realm && c.released.scope === target.scope)
        && isDeepStrictEqual(doc.historyHome, { clickedAt: c.navigation.at, seenAt: target.at }),
      "Same-document Home parser observation does not match the Leptos cleanup");
    }
    const bodies = events.filter((e) => ["native-document-body", "native-response-body"].includes(e.event)), byDispatch = new Map(), used = new Set(), origins = new Set();
    for (const body of bodies) {
      const key = JSON.stringify([body.request, body.dispatchAt]);
      need(!byDispatch.has(key), "Duplicated native body receipt"); byDispatch.set(key, body);
    }
    const browser = new Map(), native = new Map();
    const add = (groups, tuple, date) => { const key = JSON.stringify(tuple); if (!groups.has(key)) groups.set(key, []); groups.get(key).push(date); };
    for (const r of network.requests) {
      const d = r.dispatch, redirected = r.terminal?.event === "native-redirect", failed = r.terminal?.event === "Network.loadingFailed";
      const status = redirected ? r.terminal.status : r.response?.status ?? null;
      let body = null;
      if (!redirected && !failed) {
        body = byDispatch.get(JSON.stringify([d.request, d.at])); need(body, "Completed native response lacks bounded body receipt"); used.add(body);
        exactKeys(body, ["event", "observerSession", "targetId", "originId", "hop", "request", "dispatchAt", "frame", "loader", "urlSha256", "method", "status", "dateSha256", "bodySha256", "bytes", "queuedAt", "startedAt", "receivedAt"], "Unknown native body receipt field");
        const originId = nativeOriginId(ns, d, r.hop);
        same([body.event, body.observerSession, body.targetId, body.originId, body.hop, body.frame, body.loader, body.urlSha256, body.method, body.status],
          [d.type === "Document" ? "native-document-body" : "native-response-body", ns.observerSession, ns.targetId, originId, r.hop, d.frame, d.loader, d.urlSha256, d.method, status], "Native response body/dispatch identity differs");
        need(!origins.has(originId), "Duplicated native origin identity"); origins.add(originId);
        need(hash.test(body.bodySha256 ?? "") && integer(body.bytes) && body.bytes <= 16 * 1024 ** 2
          && [body.queuedAt, body.startedAt, body.receivedAt].every(finite) && r.terminal.receivedAt <= body.queuedAt
          && body.queuedAt <= body.startedAt && body.startedAt <= body.receivedAt && body.receivedAt - body.queuedAt <= 1000
          && body.receivedAt <= j.boundaries.endedAt, "Native body observation is missing/beyond its bounded window");
        need(body.dateSha256 === null || hash.test(body.dateSha256 ?? ""), "Malformed optional native response date");
        need(r.response.dateSha256 === null || r.response.dateSha256 === undefined || hash.test(r.response.dateSha256 ?? ""), "Malformed optional native response-header date");
        if (body.dateSha256 && r.response.dateSha256) same(body.dateSha256, r.response.dateSha256, "Native response date consistency differs");
      }
      r.body = body;
      r.classification = classes.get(JSON.stringify([d.request, d.at])) ?? null;
      if (r.classification === "intentionally-disabled-preload") need(disabled.has(d.request), "Disabled preload lacks the pre-network blocked receipt");
      const failure = failed ? disabled.has(d.request) ? "csp" : r.terminal.errorText : null;
      r.phaseKey = [d.scheme, d.path, d.urlSha256, d.method, d.type.toLowerCase(), status, !failed, failure, body?.bodySha256 ?? null, body?.bytes ?? null];
      add(native, r.phaseKey, body?.dateSha256 ?? null);
    }
    need(used.size === bodies.length, "Orphan/late native response body receipt");
    need(Array.isArray(evidence.requestLedger), "Semantic browser request ledger missing");
    const ids = new Set();
    for (const r of evidence.requestLedger) {
      need(text(r.id) && !ids.has(r.id), "Duplicate/missing semantic request ID"); ids.add(r.id);
      need(hash.test(r.urlSha256 ?? "") && typeof r.completed === "boolean" && !r.captureError, "Incomplete semantic request identity/body capture");
      need(r.dateSha256 === null || r.dateSha256 === undefined || hash.test(r.dateSha256 ?? ""), "Malformed optional semantic response date");
      need(!r.failure || r.completed === false, "Semantic failed request claims completion");
      add(browser, semanticRequestKey(r), r.dateSha256 ?? null);
    }
    same([...native.keys()].sort(), [...browser.keys()].sort(), "Native/semantic request methods/paths/status/bodies/failures differ");
    for (const [key, dates] of native) {
      same(dates.length, browser.get(key).length, "Native/semantic request multiplicity differs");
      // Optional dates can contradict a group; they never distinguish its IDs.
      if (dates.every(text) && browser.get(key).every(text)) same([...dates].sort(), [...browser.get(key)].sort(), "Native/semantic response date consistency differs");
    }
    bindSameDocumentReads(evidence, network, maxCleanupMs);
    const parserOrigins = [...network.routeReads, ...network.historyHomes];
    if (parserOrigins.length) reconciledRoutes.set(result, {
      journal: j, journalSha256: encodedSha256(j),
      origins: parserOrigins.map(({ doc, document }) => [doc, document.dispatch]),
    });
    result.namespace = ns; result.requests = network.requests; result.browserAttempts = network.browserAttempts; result.outcome = "reconciled";
  } catch (error) { result.reasons.push(error.message); }
  return result;
}
