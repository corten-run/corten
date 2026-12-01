import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { nativeOriginId } from "./cancellations.mjs";
import { replayJSReplacement } from "./document-navigation.mjs";
import { reconcileNativeNetwork } from "./ledger.mjs";
import { classifyNoJSRequests, replacedRealm, validatePlatformRetirement } from "./lifecycle.mjs";
import { replayPeerApplicability, replayWorkerAbsence } from "./native-lifetimes.mjs";

const hash = (s) => createHash("sha256").update(s).digest("hex");
const origin = "http://example.test";
const first = "/marketplace/en-US/item_1", second = "/marketplace/en-US/item_2";

function fixture({ sameDocument = true, js = true } = {}) {
  const target = { target: "page", context: "browser-context", type: "page", scheme: "about:", path: null };
  const namespace = { event: "native-network-observer", namespaceKind: "observer-assigned", observerSession: "network", targetId: "page", receivedAt: 7 };
  const journal = { schema: "native-browser-platform-lifetimes/v2", target, contextConfiguration: { javaScriptEnabled: js },
    boundaries: { startedAt: 10, applicationStartedAt: 11, terminalStartedAt: 500, endedAt: 800 }, observationFailures: [],
    coverage: { runtime: true, pageFrames: true, pageNetwork: true, browserTargetDiscovery: true }, realms: [], documents: [], events: [] };
  const { documents, events } = journal;
  const ledger = [], steps = [];
  const clock = (host) => 1 + (host - 6) / 1000;
  const add = (event, receivedAt, fields) => events.push({ event, receivedAt, ...fields });
  add("Target.setDiscoverTargets", 1, { startedAt: 0, params: { discover: true }, result: {} });
  for (const domain of ["Runtime", "Page", "Network"]) add("domain-enabled", 2, { domain });
  add("native-clock-sample", 4, { phase: "initial-native-clock", startedAt: 3, at: 1 });
  add("Target.getTargets", 6, { phase: "initial", startedAt: 5, targets: [target], observedContexts: [] });
  events.push(namespace);

  let binding, documentOrigin, previousURL, index = 0;
  function action(start, kind, route, query = {}, type = "Document") {
    const url = new URL(route, origin), num = ++index, request = `request-${num}`;
    const path = url.pathname, scheme = url.protocol, urlSha256 = hash(url.href);
    const commit = type === "Document";
    if (commit) binding = { realm: `realm-${num}`, uniqueId: `unique-${num}`, context: num, frame: "page", loader: `loader-${num}`, observedAt: start + 8 };
    const { frame, loader, realm, uniqueId, context } = binding;
    const docURL = commit ? url : previousURL;
    const at = clock(start + 2), requestTime = clock(start + 3);
    const dispatch = { request, frame, loader, type, method: "GET", scheme, path, urlSha256, at,
      document: { path: docURL.pathname, scheme, urlSha256: hash(docURL.href) }, sameDocumentOrigin: true,
      initiator: { type: type === "Fetch" ? "script" : "other", sameDocumentOrigin: false }, redirectStatus: null };
    add("Network.requestWillBeSent", start + 2, dispatch);
    add("Network.requestWillBeSentExtraInfo", start + 3, { request, at: requestTime });
    add("Network.responseReceived", start + 4, { request, frame, loader, type, status: 200, mime: "text/html",
      hasCsp: false, at: clock(start + 4), timing: { requestTime, receiveHeadersEnd: 0.5 } });
    if (commit) {
      add("Page.frameNavigated", start + 5, { frame, loader, scheme, path, parent: null, navigationType: "Navigation" });
      add("Runtime.executionContextCreated", start + 7, { frame, context, uniqueId, default: true });
      journal.realms.push(binding);
    }
    add("Network.loadingFinished", start + 9, { request, at: clock(start + 9) });
    const originId = nativeOriginId(namespace, dispatch, 0), bodySha256 = hash(`html-${num}`);
    add(commit ? "native-document-body" : "native-response-body", start + 12,
      { observerSession: namespace.observerSession, targetId: namespace.targetId, originId, hop: 0, request, dispatchAt: at, frame, loader, urlSha256,
        method: "GET", status: 200, dateSha256: null, bodySha256, bytes: 6, queuedAt: start + 9, startedAt: start + 10 });
    if (commit) documentOrigin = { requestId: originId, sha256: bodySha256 };
    const observer = `dom-${num}`, scope = `scope-${num}`, publicURL = { path, query: Object.fromEntries(url.searchParams) };
    const semantic = { id: `browser-${num}`, ...publicURL, urlSha256, scheme, method: "GET", transport: commit ? "document" : "fetch",
      resource: type.toLowerCase(), status: 200, completed: true, failure: null, type: "text/html; charset=utf-8", bodySha256, bytes: { decodedBody: 6 } };
    const resourcesAtDOM = { at: start + 15, realm, scope, scriptExecutionEnabled: js };
    ledger.push(semantic);
    steps.push({ action: { id: kind, kind, path, query }, dispatchStartedAt: start, requests: [structuredClone(semantic)], resourcesAtDOM,
      dom: { observer, scope, url: publicURL, action: kind, extractionComplete: true, originatingResponse: documentOrigin },
      resources: { ...resourcesAtDOM, at: start + 17 } });
    documents.push({ observer, scope, realm, frame, loader, path, observedAt: start + 18, hasMetaCsp: false, preloads: [], assets: [],
      identityObservation: { uniqueId, documentSha256: urlSha256, startedAt: start + 19, finishedAt: start + 20 } });
    previousURL = url;
  }
  action(20, "initial", first);
  if (sameDocument) {
    action(60, "navigate", second, {}, "Fetch");
    action(100, "filter", `${second}?seller=Shop&sort=asc`, { seller: "Shop" }, "Fetch");
    action(140, "sort", `${second}?seller=Shop&sort=desc`, { seller: "Shop", sort: "desc" }, "Fetch");
    action(180, "show-all", `${second}?seller=Shop&sort=desc&offers=all`, { seller: "Shop", sort: "desc", all: true }, "Fetch");
  }
  const retiredAt = 240, oldBinding = binding;
  add("Runtime.executionContextDestroyed", retiredAt + 1, { context: binding.context, uniqueId: binding.uniqueId });
  action(retiredAt, "reset", second);
  add("unique-context-read-probe", 510, { realm: oldBinding.realm, uniqueId: oldBinding.uniqueId, finishedAt: 511, timeoutMs: 1000,
    outcome: "context-not-found", error: "Protocol error (Runtime.evaluate): uniqueContextId not found" });
  add("native-clock-sample", 782, { phase: "terminal-native-clock", startedAt: 780, at: 1.77 });
  add("Target.getTargets", 785, { phase: "terminal", startedAt: 783, targets: [target],
    observedContexts: [{ context: binding.context, uniqueId: binding.uniqueId, frame: binding.frame, default: true }] });
  return { evidence: { architecture: "corten", platformLifecycle: journal, requestLedger: ledger, steps }, journal,
    retirement: { realm: oldBinding.realm, retiredAt } };
}

test("same-document HTML GETs reconcile without changing native transport or original Document ownership", () => {
  const { evidence, journal, retirement } = fixture();
  const result = reconcileNativeNetwork(evidence);
  assert.equal(result.outcome, "reconciled", result.reasons.join("; "));
  assert.deepEqual(result.requests.map((r) => r.dispatch.type), ["Document", "Fetch", "Fetch", "Fetch", "Fetch", "Document"]);
  assert.deepEqual(result.requests.slice(1, 5).map((r) => r.body.event), Array(4).fill("native-response-body"));
  const retired = validatePlatformRetirement(journal, retirement);
  assert.equal(retired.outcome, "proved", retired.reasons.join("; "));
  assert.equal(retired.replacement.commit.path, second);
});

test("full Document replay still proves an ordinary no-JS replacement", () => {
  const { evidence, journal, retirement } = fixture({ sameDocument: false, js: false });
  assert.equal(classifyNoJSRequests(journal).outcome, "classified");
  const network = reconcileNativeNetwork(evidence, true);
  assert.equal(network.outcome, "reconciled");
  const workers = replayWorkerAbsence(journal), peer = replayPeerApplicability(journal, workers);
  assert.equal(peer.applicability, "empty-set");
  assert.deepEqual(replayPeerApplicability(journal, workers, network), peer);
  assert.equal(validatePlatformRetirement(journal, retirement).outcome, "proved");
});

function requestEvents(journal, request = "request-2") {
  return journal.events.filter((e) => e.request === request);
}

test("native route evidence cannot substitute for a missing origin or broken continuity", async (t) => {
  const mutations = {
    "wrong origin": ({ journal }) => { requestEvents(journal)[0].sameDocumentOrigin = false; },
    "different previous URL": ({ journal }) => { requestEvents(journal)[0].document.urlSha256 = hash(`${origin}${first}?sort=desc`); },
    "same pathname, wrong query digest": ({ journal }) => { journal.documents[3].identityObservation.documentSha256 = hash(`${origin}${second}?seller=Other&sort=desc`); },
    "wrong response media type": ({ journal }) => { requestEvents(journal).find((e) => e.event === "Network.responseReceived").mime = "application/json"; },
    "no route dispatch": ({ journal }) => { journal.events = journal.events.filter((r) => !requestEvents(journal).includes(r)); },
    "no route body": ({ journal }) => { journal.events = journal.events.filter((e) => e.event !== "native-response-body" || e.request !== "request-2"); },
    "late route body": ({ journal }) => {
      requestEvents(journal).at(-1).receivedAt = journal.documents[1].observedAt + 1;
      journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
    },
    "duplicate complete native request": ({ journal }) => {
      const duplicate = requestEvents(journal).map((e) => ({ ...e, request: "duplicate" }));
      duplicate[4].originId = nativeOriginId(duplicate[4], duplicate[0], 0);
      journal.events.push(...duplicate);
      journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
    },
    "native body for different dispatch": ({ journal }) => { requestEvents(journal).at(-1).dispatchAt += 0.001; },
    "network-stack clock outside native window": ({ journal }) => { requestEvents(journal)[1].at = 100; },
    "different context in live URL read": ({ journal }) => { journal.documents[1].identityObservation.uniqueId = "elsewhere"; },
    "native default context redelivered": ({ journal }) => {
      const ctx = journal.events.find((e) => e.event === "Runtime.executionContextCreated");
      journal.events.push({ ...ctx, receivedAt: 61, context: 7, uniqueId: "different" });
      journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
    },
    "native frame/loader replacement": ({ journal }) => {
      const commit = journal.events.find((e) => e.event === "Page.frameNavigated");
      journal.events.push({ ...commit, receivedAt: 61, loader: "different" });
      journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
    },
    "no original Document dispatch": ({ journal }) => { journal.events = journal.events.filter((e) => e.event !== "Network.requestWillBeSent" || e.request !== "request-1"); },
    "no original native commit": ({ journal }) => { journal.events = journal.events.filter((e) => e.event !== "Page.frameNavigated" || e.loader !== "loader-1"); },
    "no original parser inventory": ({ journal }) => { journal.documents.shift(); },
    "no later actual replacement commit": ({ journal }) => { journal.events = journal.events.filter((e) => e.event !== "Page.frameNavigated" || e.loader !== "loader-6"); },
    "no later actual replacement parser inventory": ({ journal }) => { journal.documents.pop(); },
  };
  for (const [name, mutate] of Object.entries(mutations)) await t.test(name, () => {
    const run = fixture();
    mutate(run);
    assert.equal(reconcileNativeNetwork(run.evidence).outcome, "unknown");
    assert.notEqual(validatePlatformRetirement(run.journal, run.retirement).outcome, "proved");
  });
});

test("a native route read alone cannot authorize an action", async (t) => {
  const mutations = {
    "wrong public sort": ({ evidence }) => { evidence.steps[3].dom.url.query.sort = "asc"; },
    "wrong intended action query": ({ evidence }) => { evidence.steps[2].action.query.seller = "Other"; },
    "wrong current DOM location": ({ evidence }) => { evidence.steps[1].dom.url.path = first; },
    "wrong action for the parser observation": ({ evidence }) => { evidence.steps[1].dom.action = "reset"; },
    "mandatory Document action": ({ evidence }) => { evidence.steps[1].action.kind = "reset"; },
    "not the Corten architecture": ({ evidence }) => { evidence.architecture = "other"; },
    "new response substituted as Document origin": ({ evidence }) => { evidence.steps[1].dom.originatingResponse = { requestId: "fetch", sha256: hash("html-2") }; },
    "unassigned route response": ({ evidence }) => { evidence.steps[1].requests = []; },
    "one response assigned to multiple actions": ({ evidence }) => { evidence.steps[2].requests.push(evidence.steps[1].requests[0]); },
    "wrong assigned request digest": ({ evidence }) => { evidence.steps[3].requests[0].urlSha256 = hash(`${origin}${second}?seller=Shop&sort=asc`); },
    "stale phase response metadata": ({ evidence }) => { evidence.steps[1].requests[0].dateSha256 = hash("wrong-date"); },
    "different final body": ({ evidence }) => { evidence.requestLedger[1].bodySha256 = hash("different"); },
    "request began before action": ({ evidence }) => { evidence.steps[1].dispatchStartedAt += 3; },
    "body followed the DOM checkpoint": ({ evidence }) => { evidence.steps[1].resourcesAtDOM.at -= 4; },
  };
  for (const [name, mutate] of Object.entries(mutations)) await t.test(name, () => {
    const run = fixture();
    mutate(run);
    assert.equal(reconcileNativeNetwork(run.evidence).outcome, "unknown");
    assert.equal(validatePlatformRetirement(run.journal, run.retirement).outcome, "proved", "native retirement has no Browser action authority");
  });
});

test("script-disabled journals cannot borrow the same-document route proof", () => {
  const { evidence, journal, retirement } = fixture({ js: false });
  assert.equal(classifyNoJSRequests(journal).outcome, "unknown");
  assert.equal(reconcileNativeNetwork(evidence, true).outcome, "unknown");
  assert.equal(reconcileNativeNetwork(evidence, false).outcome, "unknown");
  assert.equal(validatePlatformRetirement(journal, retirement).outcome, "unknown");
});

function productionReplay() {
  const { evidence, journal, retirement } = fixture();
  const reset = evidence.steps.at(-1), before = evidence.steps.at(-2).resources;
  reset.resources.document = { path: reset.action.path };
  reset.retired = replacedRealm(before, reset.resources);
  reset.platformRetirement = retirement;
  evidence.nativeCleanup = { outcome: "observed", requests: [], probe: { requests: [] } };
  evidence.runtimeErrors = evidence.networkFailures = [];
  const end = journal.boundaries.endedAt;
  evidence.requestLedgerEndedAt = end + 3;
  const profile = { js: true, source: "fixture", steps: evidence.steps.map((step) => structuredClone(step.action)) };
  const snapshot = { schema: "native-browser-upstream-counters/v1", ledger: "source", events: [] };
  const sample = (at) => ({ startedAt: at, finishedAt: at, snapshot });
  evidence.upstreamLedger = { schema: "native-browser-upstream-ledger/v1", baseline: sample(11),
    phases: ["initial-store", ...profile.steps.map((step) => step.id), "mutation-probes", "cleanup"]
      .map((phase, i) => ({ phase, before: sample(12 + i), after: sample(12 + i) })),
    terminal: sample(end + 2) };
  return { evidence, journal, retirement, profile, settings: { observationMs: 250, maxCleanupMs: 1000, actionTimeoutMs: 1000 } };
}

test("production JS replacement proves peer absence across four same-document route reads", () => {
  const { evidence, journal, retirement, profile, settings } = productionReplay();
  const network = reconcileNativeNetwork(evidence, false);
  assert.equal(network.outcome, "reconciled", network.reasons.join("; "));
  const retired = validatePlatformRetirement(journal, retirement);
  assert.equal(retired.outcome, "proved", retired.reasons.join("; "));
  const workers = replayWorkerAbsence(journal);
  assert.equal(workers.status, "verified", workers.blocked.join("; "));
  const proof = replayJSReplacement(evidence, profile, settings);
  assert.equal(proof.outcome, "proved", proof.reason);
  assert.deepEqual(proof.actions, ["reset"]);
  assert.equal(proof.cleanup, false);
  const peer = replayPeerApplicability(journal, workers, network);
  assert.equal(peer.applicability, "empty-set", peer.blocked.join("; "));
});

test("peer parser coverage refuses absent, forged, foreign or stale reconciliation", async (t) => {
  const { evidence, journal } = productionReplay();
  const network = reconcileNativeNetwork(evidence, false);
  assert.equal(network.outcome, "reconciled");
  function blocked(current, proof) {
    const peer = replayPeerApplicability(current, replayWorkerAbsence(current), proof);
    assert.equal(peer.status, "blocked");
    assert.ok(peer.blocked.includes("native-parser-document-network-unmatched"));
  }
  await t.test("no action reconciliation", () => blocked(journal, undefined));
  await t.test("copied result carrying a forged route match", () => blocked(journal, {
    ...network, routeReads: [{ doc: journal.documents[1], document: network.requests[0] }],
  }));
  await t.test("byte-identical other journal", () => blocked(structuredClone(journal), network));
  await t.test("same object changed after reconciliation", () => {
    journal.events.find((e) => e.request === "request-2" && e.event === "Network.requestWillBeSent").sameDocumentOrigin = false;
    blocked(journal, network);
  });
});

test("production gates reject wrong-origin or unbound native route evidence", async (t) => {
  for (const [name, change] of [
    ["wrong origin", ({ journal }) => { requestEvents(journal)[0].sameDocumentOrigin = false; }],
    ["native read without action assignment", ({ evidence }) => { evidence.steps[1].requests = []; }],
  ]) await t.test(name, () => {
    const run = productionReplay();
    change(run);
    const network = reconcileNativeNetwork(run.evidence, false);
    assert.equal(network.outcome, "unknown");
    const peer = replayPeerApplicability(run.journal, replayWorkerAbsence(run.journal), network);
    assert.ok(peer.blocked.includes("native-parser-document-network-unmatched"));
    const proof = replayJSReplacement(run.evidence, run.profile, run.settings);
    assert.equal(proof.outcome, "unknown");
    assert.equal(proof.reason, network.reasons.join("; "));
  });
});

test("proved parser routes do not cover workers, sockets or unfinished requests", async (t) => {
  for (const [name, reason, rows] of [
    ["worker", "worker-present-proof-missing", [{ event: "Target.targetCreated", target: "worker", type: "worker", context: "browser-context" }]],
    ["closed socket", "matched-pre-teardown-peer-observations-missing", [
      { event: "Network.webSocketCreated", request: "socket" }, { event: "Network.webSocketClosed", request: "socket" },
    ]],
    ["unfinished request", "request-or-stream-still-open", [{
      event: "Network.requestWillBeSent", request: "unfinished", frame: "page", loader: "loader-6", type: "Fetch", scheme: "http:", at: 1.295,
    }]],
  ]) await t.test(name, () => {
    const { journal, evidence } = productionReplay();
    journal.events.push(...rows.map((row, i) => ({ ...row, receivedAt: 300 + i })));
    journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
    const network = reconcileNativeNetwork(evidence, false);
    assert.equal(network.outcome, name === "unfinished request" ? "unknown" : "reconciled");
    const peer = replayPeerApplicability(journal, replayWorkerAbsence(journal), network);
    assert.equal(peer.applicability, "unknown");
    assert.ok(peer.blocked.includes(reason));
  });
});
