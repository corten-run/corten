import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { EventEmitter } from "node:events";
import { nativeOriginId } from "./cancellations.mjs";
import { exactReplacementHome, hotwireTransientInventory, replacementDocumentResources, replayJSReplacement } from "./document-navigation.mjs";
import { reconciledRouteOrigins, reconcileNativeNetwork } from "./ledger.mjs";
import { encodedSha256 } from "./json-records.mjs";
import { classifyNoJSRequests, nativeNetworkRequests, PlatformLifecycle, replacedRealm, svelteKitDataDestination, validatePlatformRetirement } from "./lifecycle.mjs";
import { replayPeerApplicability, replayWorkerAbsence } from "./native-lifetimes.mjs";
import { astroClientRouterPath, astroClientRouterSha256, navigationDestination, replacementHomeURL } from "./navigation.mjs";

const hash = (s) => createHash("sha256").update(s).digest("hex");
const origin = "http://example.test";
const first = "/marketplace/en-US/item_1", second = "/marketplace/en-US/item_2";

test("exact replacement Home rederives the marked URL from the retiring document", () => {
  const loopback = "http://127.0.0.1:12345";
  const journal = { contextConfiguration: { replacementHome: true } };
  const retiring = { frame: "frame-1", loader: "loader-1" };
  const dispatch = { ...retiring, type: "Document", scheme: "http:", path: first,
    receivedAt: 1, marketplaceLoopbackPort: 12345, urlSha256: hash(loopback + first) };
  const terminal = { event: "Network.loadingFinished", receivedAt: 2 };
  const landing = { replacementHome: true, sameDocumentOrigin: true,
    urlSha256: hash(loopback + "/?marketplace-cleanup=1") };
  const proof = (d, t, landing) => exactReplacementHome(journal, [{ dispatch: d, terminal: t }], retiring, first, 3, landing);
  assert.equal(proof(dispatch, terminal, landing), true);
  const ordinary = { ...landing, urlSha256: hash(loopback + "/") };
  assert.equal(proof({ ...dispatch, replacementHomeSha256: ordinary.urlSha256 }, terminal, ordinary), false);
  assert.equal(proof({ ...dispatch, marketplaceLoopbackPort: 12346 }, terminal, landing), false);
  assert.equal(proof({ ...dispatch, loader: "another-loader" }, terminal, landing), false);
  assert.equal(proof(dispatch, { ...terminal, receivedAt: 4 }, landing), false);
  const other = "/marketplace-cleanup-home", otherLanding = { ...landing, urlSha256: hash(loopback + other) };
  assert.equal(replacementHomeURL(loopback + other, other), false);
  assert.equal(exactReplacementHome({ contextConfiguration: { nuxtHome: true, replacementHome: true } },
    [{ dispatch, terminal }], retiring, first, 3, otherLanding, other), false);
});

test("TanStack document resources require an exact live registration set until replacement", () => {
  const sample = (realm, path, at) => ({
    at, observer: `sample-${at}`, realm, scope: realm, document: { path }, scriptExecutionEnabled: true,
    scopes: [{ scope: realm, connected: true }], unsupported: [],
    unattributed: { listeners: 1, subscriptions: 0, timers: 0, pendingTasks: 0, connections: 0 },
    unattributedDetails: [{ kind: "listeners", source: ["app.js:1"], documentTarget: [1, 1, "document"] }],
  });
  const row = (kind, realm, path, at) => ({
    action: { id: kind, kind, path }, dom: { scope: realm }, dispatchStartedAt: at,
    resourcesAtDOM: sample(realm, path, at + 1), resources: sample(realm, path, at + 2),
  });
  const rows = [row("initial", "a", first, 1), row("navigate", "b", second, 4), row("accepted", "b", second, 7)];
  const emptySample = (at) => ({ ...sample("home", "/", at), unattributedDetails: [] });
  const cleanup = { before: sample("b", second, 10), after: emptySample(11), landingResources: emptySample(12), terminalResources: emptySample(13) };
  const replacements = ["navigate"];
  assert.deepEqual(replacementDocumentResources(rows, replacements, cleanup, "tanstack-start"), ["initial", "navigate", "accepted"]);
  assert.equal(replacementDocumentResources(rows, [], cleanup, "tanstack-start"), undefined, "missing native replacement");
  for (const [name, mutate] of [
    ["retired Marketplace scope between the two writes", (r) => { r[2].retired = { scope: "old" }; }],
    ["connected-element registration", (r) => { r[2].resourcesAtDOM.unattributedDetails[0].documentTarget[2] = "connected-element"; }],
    ["unresolved timer at DOM", (r) => { r[2].resourcesAtDOM.unattributed.timers = 1; }],
    ["changed registration at settled checkpoint", (r) => { r[2].resources.unattributedDetails[0].documentTarget[0] = 2; }],
    ["duplicate observer", (r) => { r[2].resources.observer = r[2].resourcesAtDOM.observer; }],
    ["observer repeated across documents", (r) => { r[1].resources.observer = r[0].resources.observer; }],
    ["earlier realm revived", (r) => { r[2].resources.realm = "a"; }],
    ["changed callback immediately before Home", (_, c) => { c.before.unattributedDetails[0].source = ["other.js:2"]; }],
    ["registration dropped before Home", (_, c) => { c.before.unattributedDetails = []; c.before.unattributed.listeners = 0; }],
    ["settled Home details disagree with counts", (_, c) => { c.landingResources.unattributedDetails = c.before.unattributedDetails; }],
    ["terminal Home details disagree with counts", (_, c) => { c.terminalResources.unattributedDetails = c.before.unattributedDetails; }],
    ["Home observers aliased", (_, c) => { c.terminalResources.observer = c.landingResources.observer; }],
  ]) {
    const [changed, end] = structuredClone([rows, cleanup]);
    mutate(changed, end);
    assert.equal(replacementDocumentResources(changed, replacements, end, "tanstack-start"), undefined, name);
  }
  for (const s of [rows[1].resourcesAtDOM, rows[1].resources, rows[2].resourcesAtDOM, rows[2].resources, cleanup.before])
    s.unattributedDetails[0].documentTarget[2] = "connected-element";
  assert.deepEqual(replacementDocumentResources(rows, replacements, cleanup, "react-router"), ["initial", "navigate", "accepted"]);
  assert.equal(replacementDocumentResources(rows, replacements, cleanup, "tanstack-start"), undefined);
  delete rows[2].resources.unattributedDetails[0].documentTarget;
  assert.equal(replacementDocumentResources(rows, replacements, cleanup, "react-router"), undefined, "element is no longer bound to the live document");
});

test("SvelteKit data URLs name only the measured item routes and the trailing-slash Home", () => {
  const base = "http://127.0.0.1:8080";
  assert.deepEqual(svelteKitDataDestination(base + second + "/__data.json?seller=Shop&sort=asc&x-sveltekit-invalidated=01"),
    { path: second, urlSha256: hash(base + second + "?seller=Shop&sort=asc") });
  assert.deepEqual(svelteKitDataDestination(base + "/__data.json?x-sveltekit-trailing-slash=1&x-sveltekit-invalidated=01"),
    { path: "/", urlSha256: hash(base + "/") });
  for (const suffix of [
    "/__data.json?x-sveltekit-invalidated=01",
    "/__data.json?x-sveltekit-trailing-slash=0&x-sveltekit-invalidated=01",
    "/__data.json?x-sveltekit-trailing-slash=1&x-sveltekit-trailing-slash=1",
    "/__data.json?x-sveltekit-trailing-slash=1&seller=Shop",
    "/other/__data.json?x-sveltekit-invalidated=01",
    second + "/__data.json?unrecognized=1",
    second + "/__data.json?x-sveltekit-trailing-slash=1",
    second + "/__data.json?x-sveltekit-invalidated=01&x-sveltekit-invalidated=10",
  ]) assert.equal(svelteKitDataDestination(base + suffix), null, suffix);
});

function fixture({ sameDocument = true, js = true, architecture = "corten", svelteKitHome = false, hotwireHome = false, livewireHome = false,
  sourceOrigin = origin } = {}) {
  const origin = sourceOrigin;
  const target = { target: "page", context: "browser-context", type: "page", scheme: "about:", path: null };
  const namespace = { event: "native-network-observer", namespaceKind: "observer-assigned", observerSession: "network", targetId: "page", receivedAt: 7 };
  const svelteKit = architecture === "sveltekit", astro = architecture === "astro";
  const astroURL = hash(origin + astroClientRouterPath);
  const journal = { schema: "native-browser-platform-lifetimes/v2", target, contextConfiguration: { javaScriptEnabled: js,
     ...(svelteKit ? { svelteKitData: true } : {}), ...(hotwireHome ? { hotwireHome: true } : {}),
     ...(livewireHome ? { livewireHome: true } : {}), ...(astro ? { astroHistory: true } : {}) },
    boundaries: { startedAt: 10, applicationStartedAt: 11, terminalStartedAt: 500, endedAt: 800 }, observationFailures: [],
    coverage: { runtime: true, pageFrames: true, pageNetwork: true, browserTargetDiscovery: true }, realms: [], documents: [], events: [] };
  const { documents, events } = journal;
  const ledger = [], steps = [];
  const clock = (host) => 1 + (host - 6) / 1000;
  const add = (event, receivedAt, fields) => events.push({ event, receivedAt, ...fields });
  add("browser-bfcache-policy", 0.25, { startedAt: 0, target: target.target, context: target.context, disabled: true });
  add("Target.targetCreated", 0.5, target);
  add("Target.setDiscoverTargets", 1, { startedAt: 0.4, params: { discover: true }, result: {} });
  for (const domain of ["Runtime", "Page", "Network"]) add("domain-enabled", 2, { domain });
  add("native-clock-sample", 4, { phase: "initial-native-clock", startedAt: 3, at: 1 });
  add("Target.getTargets", 6, { phase: "initial", startedAt: 5, targets: [target], observedContexts: [] });
  events.push(namespace);

  let binding, documentOrigin, previousURL, index = 0;
  const astroCaller = () => ({ scriptId: "21", context: binding.context, uniqueId: binding.uniqueId,
    urlSha256: astroURL, scriptSha256: astroClientRouterSha256 });
  const astroModule = (start, doc) => {
    const { frame, loader } = binding, request = "astro-router-module", at = clock(start + 1), requestTime = clock(start + 2);
    const dispatch = { request, frame, loader, at, type: "Script", method: "GET", scheme: "http:", path: astroClientRouterPath,
      urlSha256: astroURL, document: doc, initiator: { type: "parser", sameDocumentOrigin: false }, sameDocumentOrigin: true, redirectStatus: null };
    add("Network.requestWillBeSent", start + 1, dispatch);
    add("Network.requestWillBeSentExtraInfo", start + 2, { request, at: requestTime });
    add("Network.responseReceived", start + 3, { request, frame, loader, type: "Script", status: 200, mime: "text/javascript", hasCsp: false,
      at: clock(start + 3), timing: { requestTime, receiveHeadersEnd: 0.5 } });
    add("Network.loadingFinished", start + 4, { request, at: clock(start + 4) });
    add("native-response-body", start + 5, { observerSession: namespace.observerSession, targetId: namespace.targetId,
      originId: nativeOriginId(namespace, dispatch, 0), request, hop: 0, dispatchAt: at, frame, loader, urlSha256: astroURL,
      method: "GET", status: 200, dateSha256: null, bodySha256: astroClientRouterSha256, bytes: 14000, queuedAt: start + 4, startedAt: start + 4 });
    const semantic = { id: "astro-router-module", path: astroClientRouterPath, query: {}, urlSha256: astroURL, scheme: "http:", method: "GET",
      transport: "asset", resource: "script", status: 200, completed: true, failure: null, bodySha256: astroClientRouterSha256, bytes: { decodedBody: 14000 } };
    ledger.push(semantic); return semantic;
  };
  function action(start, kind, route, query = {}, type = "Document") {
    const url = new URL(route, origin), num = ++index, request = `request-${num}`;
    const path = url.pathname, scheme = url.protocol, pageHash = hash(url.href);
    const commit = type === "Document";
    const data = svelteKit && !commit, turbo = hotwireHome && path === "/";
    const requestPath = data ? (path === "/" ? "" : path) + "/__data.json" : path;
    const urlSha256 = data ? hash(new URL(requestPath + url.search, origin).href) : pageHash;
    const mime = data ? "application/json" : "text/html";
    if (commit) binding = { realm: `realm-${num}`, uniqueId: `unique-${num}`, context: num, frame: "page", loader: `loader-${num}`, observedAt: start + 8 };
    const { frame, loader, realm, uniqueId, context } = binding;
    const docURL = commit ? url : previousURL;
    const timedRoute = data || turbo || (astro || livewireHome) && !commit;
    const at = clock(start + (timedRoute ? 3.5 : 2)), requestTime = clock(start + (timedRoute ? 4 : 3));
    const dispatch = { request, frame, loader, type, method: "GET", scheme, path: requestPath, urlSha256, at,
      ...(data ? { svelteKitDestination: { path, urlSha256: pageHash } } : {}),
      ...(astro && !commit ? { astroInitiator: astroCaller() } : {}),
      document: { path: docURL.pathname, scheme, urlSha256: hash(docURL.href) }, sameDocumentOrigin: true,
      initiator: { type: type === "Fetch" ? "script" : "other", sameDocumentOrigin: false }, redirectStatus: null };
    add("Network.requestWillBeSent", start + 2, dispatch);
    add("Network.requestWillBeSentExtraInfo", start + 3, { request, at: requestTime, ...(turbo ? { turboPurpose: "absent" } : {}) });
    add("Network.responseReceived", start + 4, { request, frame, loader, type, status: 200, mime,
      hasCsp: false, at: clock(start + (timedRoute ? 5 : 4)), timing: { requestTime, receiveHeadersEnd: 0.5 } });
    if (commit) {
      add("Page.frameNavigated", start + 5, { frame, loader, scheme, path, parent: null, navigationType: "Navigation" });
      add("Runtime.executionContextCreated", start + 7, { frame, context, uniqueId, default: true });
      journal.realms.push(binding);
    }
    add("Network.loadingFinished", start + 9, { request, at: clock(start + 9) });
    if (astro && !commit) {
      for (const delta of [10, 11]) add("Page.navigatedWithinDocument", start + delta,
        { frame, loader, navigationType: "historyApi", path: docURL.pathname, scheme, urlSha256: hash(docURL.href) });
    }
    const originId = nativeOriginId(namespace, dispatch, 0), bodySha256 = hash(`html-${num}`);
    add(commit ? "native-document-body" : "native-response-body", start + 12,
      { observerSession: namespace.observerSession, targetId: namespace.targetId, originId, hop: 0, request, dispatchAt: at, frame, loader, urlSha256,
        method: "GET", status: 200, dateSha256: null, bodySha256, bytes: 6, queuedAt: start + 9, startedAt: start + 10 });
    if (data || turbo || astro && !commit) add("Page.navigatedWithinDocument", start + 13, { frame, loader, navigationType: "historyApi", path, scheme, urlSha256: pageHash });
    if (commit) documentOrigin = { requestId: originId, sha256: bodySha256 };
    const observer = `dom-${num}`, scope = `scope-${num}`, publicURL = { path, query: Object.fromEntries(url.searchParams) };
    const transport = commit ? "document" : architecture === "hotwire" ? "turbo" : data && path !== "/" ? "router" : "fetch";
    const semantic = { id: `browser-${num}`, ...publicURL, path: requestPath, urlSha256, scheme, method: "GET", transport,
      resource: type.toLowerCase(), status: 200, completed: true, failure: null, type: data ? mime : mime + "; charset=utf-8", bodySha256, bytes: { decodedBody: 6 },
      ...(data ? { nativeData: { framework: "sveltekit", type: "data", nodes: ["skip", "data"] } } : {}) };
    const resourcesAtDOM = { at: start + 15, realm, scope, scriptExecutionEnabled: js };
    const receipt = astro && !commit ? { ...astroCaller(), frame, loader, realm, scope } : null;
    ledger.push(semantic);
    steps.push({ action: { id: kind, kind, path, query }, dispatchStartedAt: start, requests: [structuredClone(semantic)], resourcesAtDOM,
      ...(receipt ? { astroRuntimeAtDOM: { ...receipt }, astroRuntimeResources: { ...receipt } } : {}),
      dom: { observer, scope, url: publicURL, action: kind, extractionComplete: true, originatingResponse: documentOrigin,
        ...(kind === "initial" && architecture === "hotwire" ? { native: { turbo: true, turboDisabled: false } } : {}),
        ...(kind === "initial" && astro ? { native: { markers: { astro: true }, scriptPaths: [astroClientRouterPath] } } : {}) },
      resources: { ...resourcesAtDOM, at: start + 17 } });
    documents.push({ observer, scope, realm, frame, loader, path, observedAt: start + 18, hasMetaCsp: false, preloads: [], assets: [],
      identityObservation: { uniqueId, documentSha256: pageHash, startedAt: start + 19, finishedAt: start + 20 } });
    if (astro && num === 1) steps[0].requests.push(structuredClone(astroModule(start + 12, dispatch.document)));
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
  let nativeCleanup;
  if (svelteKitHome || hotwireHome || livewireHome) {
    const { resources: last } = steps.at(-1);
    action(300, "navigate", "/", {}, "Fetch");
    const home = steps.pop(), { resourcesAtDOM, resources, dom } = home;
    nativeCleanup = { before: { ...last, at: 299, ...(hotwireHome || livewireHome ? { document: { path: second } } : {}) },
      navigation: { via: "native-header-link", path: "/", at: 300 },
      after: { ...resourcesAtDOM, document: { path: "/" } },
      ...(hotwireHome || livewireHome ? { [livewireHome ? "livewireHomeResources" : "hotwireHomeResources"]:
        { ...resources, observer: dom.observer, document: { path: "/" } } }
        : { svelteKitTerminalResources: { ...resources, observer: dom.observer, document: { path: "/" } } }), requests: home.requests };
  }
  add("unique-context-read-probe", 510, { realm: oldBinding.realm, uniqueId: oldBinding.uniqueId, finishedAt: 511, timeoutMs: 1000,
    outcome: "context-not-found", error: "Protocol error (Runtime.evaluate): uniqueContextId not found" });
  add("native-clock-sample", 782, { phase: "terminal-native-clock", startedAt: 780, at: svelteKit || hotwireHome || astro || livewireHome ? 1.777 : 1.77 });
  add("Target.getTargets", 785, { phase: "terminal", startedAt: 783, targets: [target],
    observedContexts: [{ context: binding.context, uniqueId: binding.uniqueId, frame: binding.frame, default: true }] });
  return { evidence: { architecture, ...(svelteKit || hotwireHome || astro || livewireHome ? { environment: { js } } : {}), platformLifecycle: journal, requestLedger: ledger, steps, nativeCleanup }, journal,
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

test("a pre-wire default icon can belong to an observed same-document route", () => {
  function withIcon() {
    const { evidence, journal } = fixture({ sourceOrigin: "http://127.0.0.1:8080" });
    const [initial, route] = journal.documents;
    const commit = journal.events.find((r) => r.event === "Page.frameNavigated" && r.loader === initial.loader);
    const fetchEnd = journal.events.find((r) => r.event === "Network.loadingFinished" && r.request === "request-2");
    journal.events.find((r) => r.phase === "terminal-native-clock").at = 1.777;
    const urlSha256 = hash("http://127.0.0.1:8080/favicon.ico");
    Object.assign(commit, { defaultIconSha256: urlSha256, iconDocumentSha256: initial.identityObservation.documentSha256 });
    route.identityObservation.loopbackPort = 8080;
    const dispatch = { event: "Network.requestWillBeSent", request: "icon", frame: route.frame, loader: route.loader,
      at: fetchEnd.at + 0.001, receivedAt: fetchEnd.receivedAt + 1, type: "Other", method: "GET", scheme: "http:",
      path: "/favicon.ico", urlSha256, sameDocumentOrigin: true, redirectStatus: null, redirectResponse: null,
      redirectHasExtraInfo: false, document: { path: route.path, scheme: "http:", urlSha256: route.identityObservation.documentSha256 },
      initiator: { type: "other", scheme: null, path: null, urlSha256: null, sameDocumentOrigin: false, line: null, request: null } };
    const terminal = { event: "Network.loadingFailed", request: "icon", at: dispatch.at + 0.001,
      receivedAt: dispatch.receivedAt + 1, canceled: true, errorText: "net::ERR_ABORTED", blockedReason: null };
    journal.events.push(dispatch, terminal);
    journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
    return { evidence, journal, route, dispatch, terminal, fetchEnd };
  }
  const { evidence } = withIcon(), result = reconcileNativeNetwork(evidence);
  assert.equal(result.outcome, "reconciled", result.reasons.join("; "));
  assert.deepEqual(result.browserAttempts.map(({ dispatch }) => dispatch.request), ["icon"]);
  assert.ok(result.requests.every(({ dispatch }) => dispatch.request !== "icon"));
  for (const [name, change] of [
    ["different page", ({ dispatch }) => { dispatch.document.urlSha256 = hash("different"); }],
    ["different loader", ({ dispatch }) => { dispatch.loader = "another-loader"; }],
    ["different icon", ({ dispatch }) => { dispatch.urlSha256 = hash("other.ico"); }],
    ["before Fetch completion on the native clock", ({ dispatch, fetchEnd }) => { dispatch.at = fetchEnd.at - 0.001; }],
    ["before Fetch completion on receipt", ({ dispatch, fetchEnd }) => { dispatch.receivedAt = fetchEnd.receivedAt - 1; }],
    ["a timestamp tie recorded before Fetch completion", ({ journal, dispatch, fetchEnd }) => {
      dispatch.at = fetchEnd.at;
      dispatch.receivedAt = fetchEnd.receivedAt;
      journal.events = [dispatch, ...journal.events.filter((r) => r !== dispatch)];
    }],
    ["after the route checkpoint", ({ terminal, route }) => { terminal.receivedAt = route.observedAt + 1; }],
    ["wire receipt", ({ journal, dispatch }) => { journal.events.push({ ...dispatch, event: "Network.requestWillBeSentExtraInfo" }); }],
    ["no bounded Fetch body", ({ journal }) => { journal.events = journal.events.filter((r) => r.event !== "native-response-body" || r.request !== "request-2"); }],
  ]) {
    const input = withIcon();
    change(input);
    input.journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
    assert.equal(nativeNetworkRequests(input.journal).browserAttempts.length, 0, name);
    assert.notEqual(reconcileNativeNetwork(input.evidence).outcome, "reconciled", name);
  }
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

test("no-JS classification retains an aborted icon without document provenance", () => {
  const { journal } = fixture({ sameDocument: false, js: false });
  const [doc] = journal.documents;
  const commit = journal.events.find((r) => r.event === "Page.frameNavigated" && r.loader === doc.loader);
  const end = journal.events.find((r) => r.event === "Network.loadingFinished" && r.request === "request-1");
  const urlSha256 = hash(`${origin}/favicon.ico`);
  Object.assign(commit, { defaultIconSha256: urlSha256, iconDocumentSha256: doc.identityObservation.documentSha256 });
  const dispatch = { event: "Network.requestWillBeSent", request: "unproved-icon", frame: doc.frame, loader: doc.loader,
    at: end.at + 0.001, receivedAt: end.receivedAt + 1, type: "Other", method: "GET", scheme: "http:",
    path: "/favicon.ico", urlSha256, sameDocumentOrigin: true, redirectStatus: null, redirectResponse: null,
    redirectHasExtraInfo: false, document: { path: doc.path, scheme: "http:", urlSha256: hash("different document") },
    initiator: { type: "other", scheme: null, path: null, urlSha256: null, sameDocumentOrigin: false, line: null, request: null } };
  journal.events.push(dispatch, { event: "Network.loadingFailed", request: dispatch.request, at: dispatch.at + 0.001,
    receivedAt: dispatch.receivedAt + 1, canceled: true, errorText: "net::ERR_ABORTED", blockedReason: null });
  journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
  const result = classifyNoJSRequests(journal);
  assert.equal(result.outcome, "unknown");
  const icon = result.requests.find((r) => r.dispatch.request === dispatch.request);
  assert.ok(icon);
  assert.notEqual(icon.classification, "browser-icon-aborted-before-wire");
  assert.ok(result.reasons.includes("Request unproved-icon lacks matching native document/parser ownership"));
});

function livewireFixture() {
  const loopback = "http://127.0.0.1:8080";
  const { evidence, journal } = fixture({ architecture: "livewire", livewireHome: true, sameDocument: false, sourceOrigin: loopback });
  const doc = journal.documents.at(-1), prior = journal.documents.at(-2), c = evidence.nativeCleanup;
  const urlSha256 = hash(loopback + "/favicon.ico");
  const commit = journal.events.find((row) => row.event === "Page.frameNavigated" && row.loader === prior.loader);
  Object.assign(commit, { iconDocumentSha256: prior.identityObservation.documentSha256, defaultIconSha256: urlSha256 });
  doc.identityObservation.loopbackPort = 8080;
  const inventory = journal.events.find((r) => r.event === "Target.getTargets" && r.phase === "terminal");
  inventory.targets = [{ ...journal.target, scheme: "http:", path: "/", urlSha256: doc.identityObservation.documentSha256 }];
  const dispatch = { event: "Network.requestWillBeSent", request: "home-icon", frame: doc.frame, loader: doc.loader,
    at: 1.308, receivedAt: 314, type: "Other", method: "GET", scheme: "http:",
    path: "/favicon.ico", urlSha256, sameDocumentOrigin: true, redirectStatus: null, redirectResponse: null,
    redirectHasExtraInfo: false, document: { path: "/", scheme: "http:", urlSha256: doc.identityObservation.documentSha256 },
    initiator: { type: "other", scheme: null, path: null, urlSha256: null, sameDocumentOrigin: false, line: null, request: null } };
  const terminal = { event: "Network.loadingFailed", request: dispatch.request, at: 1.3081, receivedAt: 314.1,
    canceled: true, errorText: "net::ERR_ABORTED", blockedReason: null };
  journal.events.push(dispatch, terminal);
  journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
  evidence.cleanup = { closeStartedAt: 801, closeCompletedAt: 803, contextClosed: true };
  evidence.harnessClosedLifecycle = { events: structuredClone(journal.events), observationFailures: [{ phase: "page-session-closed", at: 802 }] };
  evidence.harnessClosedRequestLedger = structuredClone(evidence.requestLedger);
  c.outcome = "failed"; c.failures = ["Retired native scope still owns browser resources"];
  return { evidence, journal, doc, prior, c, dispatch, inventory, loopback };
}

test("Livewire Home binds the final HTML Fetch and the pre-wire icon without a history event", () => {
  const { evidence, journal, doc, prior, c, dispatch } = livewireFixture();
  const result = reconcileNativeNetwork(evidence, false);
  assert.equal(result.outcome, "reconciled", result.reasons.join("; "));
  assert.deepEqual(result.browserAttempts.map((row) => [row.dispatch.request, row.retainedHome]), [["home-icon", doc]]);
  assert.equal(reconciledRouteOrigins(result, journal, encodedSha256(journal)).get(doc).loader, prior.loader);
  assert.equal(c.outcome, "failed");

  for (const [name, change] of [
    ["wrong architecture", (e) => { e.architecture = "blade"; }],
    ["no saved Livewire flag", (_, j) => { delete j.contextConfiguration.livewireHome; }],
    ["other navigation source", (e) => { e.nativeCleanup.navigation.via = "script"; }],
    ["same scope", (_, j) => { j.documents.at(-1).scope = j.documents.at(-2).scope; }],
    ["different default context", (_, j) => { j.documents.at(-1).identityObservation.uniqueId = "different"; }],
    ["wrong loopback Home", (_, j) => { j.documents.at(-1).identityObservation.loopbackPort++; }],
    ["wrong checkpoint observer", (e) => { e.nativeCleanup.livewireHomeResources.observer = "different"; }],
    ["checkpoint predates icon cancellation", (e) => { e.nativeCleanup.livewireHomeResources.at = 311; }],
    ["first checkpoint predates Fetch completion", (e) => { e.nativeCleanup.after.at = 308.5; }],
    ["body follows the parser read", (_, j) => { requestEvents(j, "request-3").find((r) => r.event === "native-response-body").receivedAt = 319; }],
    ["dispatch receipt is late but native request predates click", (e) => { e.nativeCleanup.navigation.at = 301; }],
    ["native cancellation after checkpoint", (_, j) => { j.events.find((r) => r.event === "Network.loadingFailed").receivedAt = 318; }],
    ["cleanup body differs from the final ledger", (e) => { e.nativeCleanup.requests[0].bodySha256 = hash("different"); }],
    ["Fetch is also assigned to the retired probe", (e) => { e.nativeCleanup.probe = { requests: e.nativeCleanup.requests }; }],
    ["stack receipt for the icon", (_, j) => {
      j.events.push({ event: "Network.requestWillBeSentExtraInfo", request: dispatch.request, at: dispatch.at, receivedAt: 314.05 });
    }],
  ]) {
    const e = structuredClone(evidence), j = e.platformLifecycle;
    change(e, j);
    j.events.sort((a, b) => a.receivedAt - b.receivedAt);
    e.harnessClosedLifecycle.events = structuredClone(j.events);
    const rejected = reconcileNativeNetwork(e, false);
    assert.equal(rejected.outcome, "unknown", name);
    assert.equal(reconciledRouteOrigins(rejected, j, encodedSha256(j)), null, name);
  }
  const contradicted = structuredClone(evidence);
  contradicted.harnessClosedLifecycle.events.push({ event: "Network.requestWillBeSentExtraInfo", request: dispatch.request, receivedAt: 802 });
  assert.deepEqual(reconcileNativeNetwork(contradicted, false).reasons, ["Post-seal network receipt contradicts a pre-wire icon attempt"]);
  contradicted.harnessClosedLifecycle.events.at(-1).request = requestEvents(journal, "request-3")[0].request;
  assert.deepEqual(reconcileNativeNetwork(contradicted, false).reasons, ["Post-seal network receipt contradicts the sealed Livewire Home Fetch"]);
  const noIcon = structuredClone(evidence);
  for (const j of [noIcon.platformLifecycle, noIcon.harnessClosedLifecycle])
    j.events = j.events.filter((r) => r.request !== dispatch.request);
  assert.equal(reconcileNativeNetwork(noIcon, false).outcome, "reconciled");
});

test("Livewire Home refuses fresh Fetch and WebSocket observations after the seal", async (t) => {
  for (const event of ["Network.requestWillBeSent", "Network.webSocketCreated"]) await t.test(event, () => {
    const { evidence, journal } = livewireFixture();
    const suffix = evidence.harnessClosedLifecycle.events;
    const record = event === "Network.requestWillBeSent"
      ? { ...requestEvents(journal, "request-3")[0], type: "Fetch", at: 1.797 }
      : { scheme: "ws:", path: "/late" };
    suffix.push({ ...record, event, request: "fresh-at-close", receivedAt: 800.5 });
    const result = reconcileNativeNetwork(evidence, false);
    assert.equal(result.outcome, "unknown");
    assert.deepEqual(result.reasons, ["Unassigned native network receipt after the Livewire Home seal"]);
    assert.equal(reconciledRouteOrigins(result, journal, encodedSha256(journal)), null);
    assert.equal(evidence.nativeCleanup.outcome, "failed");
  });
  await t.test("browser-only request", () => {
    const { evidence } = livewireFixture();
    evidence.harnessClosedRequestLedger.push({ ...evidence.requestLedger.at(-1), id: "late-browser-request" });
    assert.deepEqual(reconcileNativeNetwork(evidence, false).reasons, ["Browser request ledger changed after the Livewire Home seal"]);
  });
});

test("Livewire Home accepts a bounded body read after the first cleanup checkpoint", () => {
  const { evidence, journal, c } = livewireFixture();
  const rows = requestEvents(journal, "request-3");
  const body = rows.find((r) => r.event === "native-response-body");
  body.receivedAt = 316;
  const loaded = rows.find((r) => r.event === "Network.loadingFinished");
  assert.ok(loaded.receivedAt < c.after.at && c.after.at < body.receivedAt && body.receivedAt < c.livewireHomeResources.at);
  journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
  evidence.harnessClosedLifecycle.events = structuredClone(journal.events);
  const result = reconcileNativeNetwork(evidence, false);
  assert.equal(result.outcome, "reconciled", result.reasons.join("; "));
});

test("Livewire JS cannot omit its Home mode and closure check", () => {
  const { evidence, journal, c, doc, dispatch } = livewireFixture();
  delete journal.contextConfiguration.livewireHome;
  delete c.livewireHomeResources;
  journal.documents.pop();
  journal.events = journal.events.filter((r) => r.request !== dispatch.request);
  evidence.harnessClosedLifecycle.events = [...structuredClone(journal.events), { event: "Network.webSocketCreated", request: "late", receivedAt: 802 }];
  assert.equal(doc.path, "/");
  assert.deepEqual(reconcileNativeNetwork(evidence, false).reasons, ["Livewire JS context lacks Home observation"]);
});

test("Livewire Home refuses a network-free URL change after the parser checkpoint", async (t) => {
  for (const variant of ["different terminal URL", "target detour followed by a return", "history detour followed by a return",
    "missing terminal URL hash", "different default context", "destroyed context", "cleared contexts", "reused context ID"]) {
    await t.test(variant, () => {
      const { evidence, journal, inventory, loopback, doc } = livewireFixture();
      const home = inventory.targets[0], changed = { ...home, urlSha256: hash(loopback + "/?after-cleanup=1") };
      // A query-only change preserves the pathname, target, frame and realm.
      if (variant === "different terminal URL") inventory.targets[0] = changed;
      if (variant === "missing terminal URL hash") delete home.urlSha256;
      if (variant === "different default context") inventory.observedContexts[0].uniqueId = "different";
      if (variant === "target detour followed by a return")
        journal.events.push({ event: "Target.targetInfoChanged", ...changed, receivedAt: 600 },
          { event: "Target.targetInfoChanged", ...home, receivedAt: 650 });
      if (variant === "history detour followed by a return")
        journal.events.push({ event: "Page.navigatedWithinDocument", frame: doc.frame, loader: doc.loader,
          navigationType: "historyApi", path: null, urlSha256: null, receivedAt: 600 },
        { event: "Page.navigatedWithinDocument", frame: doc.frame, loader: doc.loader,
          navigationType: "historyApi", path: "/", urlSha256: home.urlSha256, receivedAt: 650 });
      const { context, uniqueId, frame } = inventory.observedContexts[0];
      if (variant === "destroyed context") journal.events.push({ event: "Runtime.executionContextDestroyed", context, uniqueId, receivedAt: 600 });
      if (variant === "cleared contexts") journal.events.push({ event: "Runtime.executionContextsCleared", contexts: [{ context, uniqueId }], receivedAt: 600 });
      if (variant === "reused context ID") journal.events.push({ event: "Runtime.executionContextCreated", context, uniqueId: "other", frame, default: true, receivedAt: 600 });
      journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
      evidence.harnessClosedLifecycle.events = structuredClone(journal.events);
      assert.equal(doc.path, inventory.targets[0].path);
      assert.deepEqual(reconcileNativeNetwork(evidence, false).reasons, ["Exact Livewire Home did not remain the live document through the seal"]);
    });
  }
});

test("Livewire terminal inventory hashes the raw URL of the owned page only", async () => {
  const rawURL = "http://127.0.0.1:8080/?query=1#fragment";
  const owned = { targetId: "owned", browserContextId: "context", type: "page", url: rawURL };
  const other = { ...owned, targetId: "other" };
  for (const config of [{ livewireHome: true }, {}]) {
    const targets = new EventEmitter();
    targets.send = async () => ({ targetInfos: [owned, other] });
    const cdp = new EventEmitter();
    const lifecycle = new PlatformLifecycle(cdp, targets, config);
    lifecycle.target = { target: owned.targetId };
    lifecycle.discovery = true;
    await lifecycle.inventory("initial");
    targets.emit("Target.targetInfoChanged", { targetInfo: owned });
    targets.emit("Target.targetInfoChanged", { targetInfo: other });
    await lifecycle.inventory("terminal");
    cdp.emit("Page.navigatedWithinDocument", { frameId: owned.targetId, navigationType: "historyApi", url: rawURL });
    cdp.emit("Page.navigatedWithinDocument", { frameId: owned.targetId, navigationType: "historyApi", url: "http://127.0.0.1:8080/" });
    cdp.emit("Page.navigatedWithinDocument", { frameId: other.targetId, navigationType: "historyApi", url: rawURL });
    const [initial, changed, otherChanged, terminal] = lifecycle.events;
    const expected = config.livewireHome ? hash(rawURL) : undefined;
    assert.equal(initial.targets[0].urlSha256, undefined);
    assert.equal(changed.urlSha256, expected);
    assert.equal(otherChanged.urlSha256, undefined);
    assert.equal(terminal.targets[0].urlSha256, expected);
    assert.equal(terminal.targets[1].urlSha256, undefined);
    assert.equal(terminal.targets[0].path, "/");
    const history = lifecycle.events.slice(4);
    assert.deepEqual(history.map((r) => r.urlSha256), config.livewireHome ? [null, hash("http://127.0.0.1:8080/")] : []);
    assert.ok(!JSON.stringify(lifecycle.events).includes(rawURL));
  }
});

test("a proved history route binds its item or Home icon without moving the window", () => {
  const loopback = "http://127.0.0.1:8080";
  function input(architecture, home) {
    const { evidence, journal } = fixture({ architecture, sourceOrigin: loopback,
      hotwireHome: architecture === "hotwire", svelteKitHome: architecture === "sveltekit" });
    const doc = home ? journal.documents.at(-1) : journal.documents[1];
    const history = journal.events.find((r) => r.event === "Page.navigatedWithinDocument"
      && r.urlSha256 === doc.identityObservation.documentSha256);
    const urlSha256 = hash(loopback + "/favicon.ico");
    for (const row of journal.events.filter((r) => r.event === "Page.frameNavigated"))
      Object.assign(row, { iconDocumentSha256: hash(loopback + row.path), defaultIconSha256: urlSha256 });
    doc.identityObservation.loopbackPort = 8080;
    const receivedAt = history.receivedAt + 3.25, request = "history-icon";
    const dispatch = { event: "Network.requestWillBeSent", request, frame: doc.frame, loader: doc.loader,
      at: 1 + (receivedAt - 6) / 1000, receivedAt, type: "Other", method: "GET", scheme: "http:",
      path: "/favicon.ico", urlSha256, sameDocumentOrigin: true, redirectStatus: null, redirectResponse: null,
      redirectHasExtraInfo: false, document: { path: doc.path, scheme: "http:", urlSha256: doc.identityObservation.documentSha256 },
      initiator: { type: "other", scheme: null, path: null, urlSha256: null, sameDocumentOrigin: false, line: null, request: null } };
    const terminal = { event: "Network.loadingFailed", request, at: dispatch.at + 0.0001, receivedAt: receivedAt + 0.1,
      canceled: true, errorText: "net::ERR_ABORTED", blockedReason: null };
    journal.events.push(dispatch, terminal);
    journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
    return { evidence, journal, history, dispatch, terminal, doc };
  }
  for (const [architecture, home] of [["hotwire", true], ["sveltekit", false], ["sveltekit", true]]) {
    const { evidence, doc } = input(architecture, home);
    const result = reconcileNativeNetwork(evidence);
    assert.equal(result.outcome, "reconciled", `${architecture} ${home ? "Home" : "item"}: ${result.reasons.join("; ")}`);
    assert.deepEqual(result.browserAttempts.map((r) => [r.dispatch.request, r.retainedHome]), [["history-icon", home ? doc : undefined]]);
    for (const change of [
      ({ dispatch }) => { dispatch.at -= 0.003; },
      ({ dispatch, history }) => { dispatch.receivedAt = history.receivedAt; },
      ({ terminal, doc }) => { terminal.receivedAt = doc.observedAt + 0.1; },
      ({ journal, dispatch }) => { journal.events.push({ ...dispatch, event: "Network.requestWillBeSentExtraInfo" }); },
    ]) {
      const probe = input(architecture, home);
      change(probe);
      probe.journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
      assert.notEqual(reconcileNativeNetwork(probe.evidence).outcome, "reconciled");
    }
    if (home) {
      const probe = input(architecture, home);
      const sample = architecture === "hotwire" ? probe.evidence.nativeCleanup.hotwireHomeResources
        : probe.evidence.nativeCleanup.svelteKitTerminalResources;
      sample.at = probe.terminal.receivedAt - 0.1;
      assert.notEqual(reconcileNativeNetwork(probe.evidence).outcome, "reconciled");
      const wrongPath = input(architecture, home);
      const cleanup = wrongPath.evidence.nativeCleanup;
      (architecture === "hotwire" ? cleanup.hotwireHomeResources : cleanup.svelteKitTerminalResources).document.path = second;
      assert.notEqual(reconcileNativeNetwork(wrongPath.evidence).outcome, "reconciled", `${architecture} terminal checkpoint names the outgoing document`);
    }
  }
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
    "unrecognized architecture": ({ evidence }) => { evidence.architecture = "other"; },
    "Turbo transport on Corten": ({ evidence }) => { evidence.steps[1].requests[0].transport = evidence.requestLedger[1].transport = "turbo"; },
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

function productionReplay(options) {
  const { evidence, journal, retirement } = fixture(options);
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

test("Rails Turbo HTML GETs keep their Fetch type, Turbo transport and original Document", () => {
  const { evidence, journal, profile, settings } = productionReplay({ architecture: "hotwire" });
  const network = reconcileNativeNetwork(evidence, false);
  assert.equal(network.outcome, "reconciled", network.reasons.join("; "));
  const original = network.requests[0];
  assert.equal(original.dispatch.type, "Document");
  assert.deepEqual(reconciledRouteOrigins(network, journal, encodedSha256(journal)),
    new Map(journal.documents.slice(1, 5).map((doc) => [doc, original.dispatch])));
  for (const [i, request] of network.requests.slice(1, 5).entries()) {
    const row = evidence.steps[i + 1];
    assert.equal(request.dispatch.type, "Fetch");
    assert.equal(request.body.event, "native-response-body");
    assert.equal(row.requests[0].transport, "turbo");
    assert.equal(evidence.requestLedger[i + 1].transport, "turbo");
    assert.deepEqual(row.dom.originatingResponse, { requestId: original.body.originId, sha256: original.body.bodySha256 });
  }
  const proof = replayJSReplacement(evidence, profile, settings);
  assert.equal(proof.outcome, "proved", proof.reason);
  assert.deepEqual(proof.actions, ["reset"]);
  assert.equal(proof.cleanup, false);
});

test("Astro binds ClientRouter HTML fetches to the action and original Document", async (t) => {
  const options = { architecture: "astro" };
  const { evidence, journal, profile, settings } = productionReplay(options);
  const result = reconcileNativeNetwork(evidence, false);
  assert.equal(result.outcome, "reconciled", result.reasons.join("; "));
  assert.deepEqual(reconciledRouteOrigins(result, journal, encodedSha256(journal)),
    new Map(journal.documents.slice(1, 5).map((doc) => [doc, result.requests[0].dispatch])));
  const proof = replayJSReplacement(evidence, profile, settings);
  assert.equal(proof.outcome, "proved", proof.reason);
  assert.deepEqual(proof.actions, ["reset"]);
  assert.equal(proof.cleanup, false);
  for (const [name, mutate, reason] of [
    ["missing ClientRouter", ({ evidence }) => { evidence.steps[0].dom.native.scriptPaths = []; }, /supported action ledger architecture/],
    ["URL-only historical initiator", ({ journal }) => {
      const [d] = requestEvents(journal); d.astroInitiator = d.astroInitiator.urlSha256;
    }, /lacks a ClientRouter initiator/],
    ["another script ID with the correct displayed URL and digest", ({ journal }) => { requestEvents(journal)[0].astroInitiator.scriptId = "999"; }, /lacks a ClientRouter initiator/],
    ["caller from another context", ({ journal }) => { requestEvents(journal)[0].astroInitiator.uniqueId = "other"; }, /lacks a ClientRouter initiator/],
    ["settled module ID differs", ({ evidence }) => { evidence.steps[1].astroRuntimeResources.scriptId = "999"; }, /lacks a ClientRouter initiator/],
    ["served body differs even when the semantic ledger agrees", ({ evidence, journal }) => {
      const digest = hash("different module");
      journal.events.find((e) => e.request === "astro-router-module" && e.event === "native-response-body").bodySha256 = digest;
      evidence.steps[0].requests[1].bodySha256 = evidence.requestLedger.find((r) => r.id === "astro-router-module").bodySha256 = digest;
    }, /lacks a ClientRouter initiator/],
    ["missing native history", ({ journal }) => {
      journal.events = journal.events.filter((e) => e.event !== "Page.navigatedWithinDocument");
    }, /lacks a ClientRouter initiator/],
    ["intermediate route", ({ journal }) => {
      journal.events.find((e) => e.event === "Page.navigatedWithinDocument").urlSha256 = hash(origin + "/other");
    }, /lacks a ClientRouter initiator/],
    ["other response", ({ evidence }) => { evidence.steps[1].requests[0].bodySha256 = hash("different"); }, /differs from its final ledger row/],
    ["request starts before the action", ({ journal }) => {
      const [dispatch] = requestEvents(journal);
      dispatch.at = 1.051;
      const body = journal.events.find((e) => e.event === "native-response-body" && e.request === dispatch.request);
      body.dispatchAt = dispatch.at;
      body.originId = nativeOriginId(body, dispatch, 0);
    }, /Astro item request did not start after the action/],
  ]) await t.test(name, () => {
    const run = fixture(options);
    mutate(run);
    const replay = reconcileNativeNetwork(run.evidence, false);
    assert.equal(replay.outcome, "unknown");
    assert.match(replay.reasons.join("; "), reason);
    assert.equal(reconciledRouteOrigins(replay, run.journal, encodedSha256(run.journal)), null);
  });
});

test("Astro does not credit a full-document fallback for an enhanced action", () => {
  const { evidence, profile, settings } = productionReplay({ architecture: "astro" });
  evidence.steps.at(-1).action.kind = profile.steps.at(-1).kind = "navigate";
  const proof = replayJSReplacement(evidence, profile, settings);
  assert.equal(proof.outcome, "unknown");
  assert.equal(proof.reason, "Astro enhanced action replaced its document");
});

test("Astro rejects a post-DOM detour even if the final address returns before settled identity", () => {
  const { evidence, journal } = fixture({ architecture: "astro" });
  const row = evidence.steps[1], doc = journal.documents[1];
  const final = journal.events.find((e) => e.event === "Page.navigatedWithinDocument" && e.urlSha256 === doc.identityObservation.documentSha256);
  journal.events = journal.events.filter((e) => e.event !== final.event || e.receivedAt < row.dispatchStartedAt
    || e.receivedAt > final.receivedAt || e === final);
  const intact = reconcileNativeNetwork(evidence, false);
  assert.equal(intact.outcome, "reconciled", intact.reasons.join("; "));
  for (const [at, detour] of [[row.resourcesAtDOM.at + 0.5, true], [doc.identityObservation.startedAt + 0.1, true],
    [row.resourcesAtDOM.at + 0.5, false]]) {
    const copy = structuredClone(evidence);
    const events = copy.platformLifecycle.events;
    if (detour) events.push({ ...final, receivedAt: at, urlSha256: hash(origin + second + "?detour=1") });
    events.push({ ...final, receivedAt: at + 0.1 });
    events.sort((a, b) => a.receivedAt - b.receivedAt);
    const replay = reconcileNativeNetwork(copy, false);
    assert.equal(replay.outcome, "unknown");
    assert.match(replay.reasons.join("; "), /lacks a ClientRouter initiator and bound address change/);
  }
});

test("SvelteKit changing the live URL needs both the data response and the native history event", async (t) => {
  const options = { architecture: "sveltekit" };
  const fresh = fixture(options);
  const network = reconcileNativeNetwork(fresh.evidence, false);
  assert.equal(network.outcome, "reconciled", network.reasons.join("; "));
  assert.deepEqual(reconciledRouteOrigins(network, fresh.journal, encodedSha256(fresh.journal)),
    new Map(fresh.journal.documents.slice(1, 5).map((doc) => [doc, network.requests[0].dispatch])));
  for (const [name, change] of [
    ["missing history event", ({ journal }) => { journal.events = journal.events.filter((e) => e.event !== "Page.navigatedWithinDocument"); }],
    ["history with different URL", ({ journal }) => { journal.events.find((e) => e.event === "Page.navigatedWithinDocument").urlSha256 = hash("other"); }],
    ["history with different loader", ({ journal }) => { journal.events.find((e) => e.event === "Page.navigatedWithinDocument").loader = "other"; }],
    ["different projected destination", ({ journal }) => { journal.events.find((e) => e.svelteKitDestination).svelteKitDestination.path = first; }],
    ["different data payload kind", ({ evidence }) => { evidence.steps[1].requests[0].nativeData.type = "redirect"; }],
    ["no assigned response", ({ evidence }) => { evidence.steps[1].requests = []; }],
  ]) await t.test(name, () => {
    const run = fixture(options);
    change(run);
    const replayed = reconcileNativeNetwork(run.evidence, false);
    assert.equal(replayed.outcome, "unknown");
    assert.equal(reconciledRouteOrigins(replayed, run.journal, encodedSha256(run.journal)), null);
  });
  for (const altered of ["dispatch", "stack", "envelope"]) await t.test("refuses item " + altered, () => {
    const { evidence, journal } = fixture(options);
    const dispatch = journal.events.find((r) => r.event === "Network.requestWillBeSent" && r.request === "request-2");
    if (altered === "dispatch") {
      dispatch.at = 1.051;
      const body = journal.events.find((r) => r.event === "native-response-body" && r.request === dispatch.request);
      body.dispatchAt = dispatch.at; body.originId = nativeOriginId(body, dispatch, 0);
    } else if (altered === "stack") {
      const stack = journal.events.find((r) => r.event === "Network.requestWillBeSentExtraInfo" && r.request === dispatch.request);
      const { timing } = journal.events.find((r) => r.event === "Network.responseReceived" && r.request === dispatch.request);
      timing.receiveHeadersEnd += (timing.requestTime - 1.053) * 1000;
      timing.requestTime = stack.at = 1.053;
    } else {
      for (const row of [evidence.steps[1].requests[0], evidence.requestLedger[1]]) row.nativeData.nodes = ["data", "not-sveltekit"];
    }
    for (const input of [evidence, JSON.parse(JSON.stringify(evidence))]) {
      const result = reconcileNativeNetwork(input, false);
      assert.deepEqual(result.reasons, [altered === "envelope" ? "Same-document parser URL lacks one matching action and final HTML response"
        : "SvelteKit item request did not start after the action"]);
      assert.equal(result.outcome, "unknown");
    }
  });
});

test("SvelteKit Home needs its own parser observation and history event in capture and replay", () => {
  const observeHome = (e) => e.platformLifecycle.documents.pop();
  const omitHistory = (e) => {
    const j = e.platformLifecycle;
    j.events = j.events.filter((r) => r.event !== "Page.navigatedWithinDocument" || r.path !== "/");
  };
  const changeHomeAfterObservation = (e) => {
    const j = e.platformLifecycle, doc = j.documents.at(-1);
    j.events.push({ event: "Page.navigatedWithinDocument", frame: doc.frame, loader: doc.loader,
      navigationType: "historyApi", path: "/", scheme: "http:", urlSha256: hash(origin + "/?wrong=1"), receivedAt: 350 });
    j.events.sort((a, b) => a.receivedAt - b.receivedAt);
  };
  const detour = (from) => (e) => {
    const j = e.platformLifecycle, doc = j.documents.at(-2);
    for (const [time, suffix] of [[0.25, "?detour=1"], [0.5, ""]])
      j.events.push({ event: "Page.navigatedWithinDocument", frame: doc.frame, loader: doc.loader,
        navigationType: "historyApi", path: doc.path, scheme: "http:", urlSha256: hash(origin + doc.path + suffix), receivedAt: from(e, doc) + time });
    j.events.sort((a, b) => a.receivedAt - b.receivedAt);
  };
  const homeData = (nativeData) => (e) => {
    e.nativeCleanup.requests[0].nativeData = e.requestLedger.at(-1).nativeData = nativeData;
  };
  const homeContentType = (type) => (e) => {
    e.nativeCleanup.requests[0].type = e.requestLedger.at(-1).type = type;
  };
  const parameters = fixture({ architecture: "sveltekit", svelteKitHome: true }).evidence;
  homeContentType("application/json; charset=utf-8")(parameters);
  assert.equal(reconcileNativeNetwork(JSON.parse(JSON.stringify(parameters)), false).outcome, "reconciled");
  const largeHome = (e) => {
    const j = e.platformLifecycle;
    const home = j.events.find((r) => r.svelteKitDestination?.path === "/");
    const body = j.events.find((r) => r.event === "native-response-body" && r.request === home.request);
    body.bytes = e.nativeCleanup.requests[0].bytes.decodedBody = e.requestLedger.at(-1).bytes.decodedBody = 512 * 1024 + 1;
  };
  const unrelatedRequest = (overlaps) => (e) => {
    const j = e.platformLifecycle, doc = j.documents.at(-1);
    const ns = j.events.find((row) => row.event === "native-network-observer");
    const request = "unrelated-home-post", { frame, loader } = doc, path = "/unrelated";
    const urlSha256 = hash("http://unrelated.test" + path), bodySha256 = hash("unrelated");
    const method = overlaps ? "GET" : "POST";
    const dispatch = { event: "Network.requestWillBeSent", receivedAt: overlaps ? 298 : 330, request, frame, loader, type: "Fetch",
      scheme: "http:", path, urlSha256, method, at: overlaps ? 1.292 : 1.324, redirectStatus: null, sameDocumentOrigin: false,
      document: { scheme: "http:", path: "/", urlSha256: doc.identityObservation.documentSha256 },
      initiator: { type: "other", sameDocumentOrigin: false } };
    j.events.push(dispatch,
      { event: "Network.requestWillBeSentExtraInfo", receivedAt: 331, request, at: 1.325 },
      { event: "Network.responseReceived", receivedAt: 332, request, frame, loader, type: "Fetch", status: 200,
        mime: "text/plain", hasCsp: false, at: 1.326, timing: { requestTime: 1.325, receiveHeadersEnd: 0.5 } },
      { event: "Network.loadingFinished", receivedAt: 333, request, at: 1.327 },
      { event: "native-response-body", receivedAt: 336, startedAt: 335, queuedAt: 334, observerSession: ns.observerSession,
        targetId: ns.targetId, originId: nativeOriginId(ns, dispatch, 0), hop: 0, request, dispatchAt: dispatch.at,
        frame, loader, urlSha256, method, status: 200, dateSha256: null, bodySha256, bytes: 9 });
    j.events.sort((a, b) => a.receivedAt - b.receivedAt);
    const row = { id: request, scheme: "http:", path, query: {}, urlSha256, method, transport: "fetch", resource: "fetch",
      status: 200, completed: true, failure: null, type: "text/plain", bodySha256, bytes: { decodedBody: 9 } };
    (overlaps ? e.steps.at(-1).requests : e.nativeCleanup.requests).push(row);
    e.requestLedger.push(structuredClone(row));
  };
  const unrelatedPost = unrelatedRequest(false), earlierGet = unrelatedRequest(true);
  const delayedHome = (e) => {
    const events = e.platformLifecycle.events;
    const dispatch = events.find((row) => row.svelteKitDestination?.path === "/");
    dispatch.at = 1.287;
    const body = events.find((row) => row.event === "native-response-body" && row.request === dispatch.request);
    body.dispatchAt = dispatch.at; body.originId = nativeOriginId(body, dispatch, 0);
  };
  const contradictoryClock = (e) => {
    e.platformLifecycle.events.find((row) => row.phase === "terminal-native-clock").at = 1.782;
  };
  const earlyDelivery = (e) => {
    const events = e.platformLifecycle.events;
    events.find((row) => row.phase === "initial-native-clock").startedAt = 2.55;
    events.find((row) => row.svelteKitDestination?.path === "/").receivedAt = 300.1;
  };
  const earlyStackDelivery = (e) => {
    const events = e.platformLifecycle.events;
    events.find((row) => row.phase === "initial-native-clock").startedAt = 2.55;
    const home = events.find((row) => row.svelteKitDestination?.path === "/");
    events.find((row) => row.event === "Network.requestWillBeSentExtraInfo" && row.request === home.request).receivedAt = 300.75;
    events.sort((a, b) => a.receivedAt - b.receivedAt);
  };
  const earlyStackStart = (delivery) => (e) => {
    const events = e.platformLifecycle.events;
    const home = events.find((row) => row.svelteKitDestination?.path === "/");
    const stack = events.find((row) => row.event === "Network.requestWillBeSentExtraInfo" && row.request === home.request);
    stack.at -= 0.008;
    stack.receivedAt = delivery;
    const { timing } = events.find((row) => row.event === "Network.responseReceived" && row.request === home.request);
    timing.requestTime = stack.at;
    timing.receiveHeadersEnd += 8;
    events.sort((a, b) => a.receivedAt - b.receivedAt);
  };
  const earlyStack = [earlyStackStart(295), earlyStackStart(303)];
  const tieClock = (receipt, script) => (e) => {
    const events = e.platformLifecycle.events;
    const home = events.find((row) => row.svelteKitDestination?.path === "/");
    // The earliest feasible offset is -997 ms, so 1.297 s reaches the click at 300 ms.
    const dispatch = script ? events.find((row) => row.event === "Network.requestWillBeSent" && row.type === "Script") : home;
    if (receipt === "stack") {
      const stack = events.find((row) => row.event === "Network.requestWillBeSentExtraInfo" && row.request === dispatch.request);
      const { timing } = events.find((row) => row.event === "Network.responseReceived" && row.request === dispatch.request);
      timing.receiveHeadersEnd += (stack.at - 1.297) * 1000;
      stack.at = timing.requestTime = 1.297;
    } else {
      dispatch.at = 1.297;
      const body = events.find((row) => row.event === "native-response-body" && row.request === dispatch.request);
      body.dispatchAt = dispatch.at; body.originId = nativeOriginId(body, dispatch, 0);
    }
  };
  const homeScript = (e) => {
    const events = e.platformLifecycle.events;
    const home = events.find((row) => row.svelteKitDestination?.path === "/");
    const request = "home-script", path = "/_app/immutable/nodes/2.CMm892Zv.js", urlSha256 = hash(origin + path);
    const { frame, loader, scheme } = home;
    const mime = "text/javascript", bodySha256 = "94317f9fdfaec1a7c1297b41c4ac26b1287579343950991ac31cb3f3f0c3f4a9";
    const dispatch = { ...home, request, path, urlSha256, type: "Script", receivedAt: 304, at: 1.3 };
    delete dispatch.svelteKitDestination;
    const { observerSession, targetId } = events.find((row) => row.event === "native-network-observer");
    events.push(dispatch,
      { event: "Network.requestWillBeSentExtraInfo", receivedAt: 305, request, at: 1.301 },
      { event: "Network.responseReceived", receivedAt: 306, request, frame, loader, type: "Script", status: 200,
        mime, hasCsp: false, at: 1.302, timing: { requestTime: 1.301, receiveHeadersEnd: 0.5 } },
      { event: "Network.loadingFinished", receivedAt: 307, request, at: 1.303 },
      { event: "native-response-body", receivedAt: 310, startedAt: 309, queuedAt: 308, observerSession, targetId,
        originId: nativeOriginId({ observerSession, targetId }, dispatch, 0), hop: 0, request, dispatchAt: dispatch.at,
        frame, loader, urlSha256, method: "GET", status: 200, dateSha256: null, bodySha256, bytes: 5440 });
    events.sort((a, b) => a.receivedAt - b.receivedAt);
    const row = { id: request, scheme, path, query: {}, urlSha256, method: "GET", transport: "fetch", resource: "script",
      status: 200, completed: true, failure: null, type: mime, bodySha256, bytes: { decodedBody: 5440 } };
    e.nativeCleanup.requests.push(row); e.requestLedger.push(structuredClone(row));
  };
  for (const script of [false, true]) {
    for (const clock of [null, "dispatch", "stack"]) {
      const { evidence } = fixture({ architecture: "sveltekit", svelteKitHome: true });
      if (script) homeScript(evidence);
      if (clock) tieClock(clock, script)(evidence);
      const result = reconcileNativeNetwork(JSON.parse(JSON.stringify(evidence)), false);
      assert.deepEqual(result.reasons, clock ? ["Unproved request in SvelteKit Home cleanup"] : []);
      assert.equal(result.outcome, clock ? "unknown" : "reconciled");
    }
  }
  const unprovedRequests = [unrelatedPost, earlierGet, delayedHome, contradictoryClock, earlyDelivery, earlyStackDelivery, ...earlyStack];
  for (const change of [null, observeHome, omitHistory, (e) => { observeHome(e); omitHistory(e); }, changeHomeAfterObservation,
    detour((e, doc) => doc.identityObservation.startedAt), detour((e) => e.steps.at(-1).resources.at), largeHome,
    ...unprovedRequests, homeContentType("application/json-other"),
    homeData(null), homeData({ framework: "sveltekit", type: "redirect", nodes: ["data"] }),
    homeData({ framework: "sveltekit", type: "data", nodes: "data" }),
    homeData({ framework: "sveltekit", type: "data", nodes: ["data"], extra: true })]) {
    const { evidence } = fixture({ architecture: "sveltekit", svelteKitHome: true });
    change?.(evidence);
    for (const input of [evidence, JSON.parse(JSON.stringify(evidence))]) {
      const result = reconcileNativeNetwork(input, false);
      assert.equal(result.outcome, change ? "unknown" : "reconciled", result.reasons.join("; "));
      if (unprovedRequests.includes(change))
        assert.deepEqual(result.reasons, [change === contradictoryClock ? "SvelteKit item request did not start after the action"
          : "Unproved request in SvelteKit Home cleanup"]);
      if (!change) assert.equal(reconciledRouteOrigins(result, input.platformLifecycle, encodedSha256(input.platformLifecycle)).size, 5);
    }
  }
});

test("SvelteKit navigation projects only the same JSON media type the replay accepts", () => {
  const { evidence } = fixture({ architecture: "sveltekit" });
  const row = evidence.steps[1].requests[0];
  const options = { app: "sveltekit", architecture: "sveltekit", js: true };
  assert.equal(navigationDestination({ ...row, type: "Application/JSON; charset=utf-8" }, options), second);
  assert.equal(navigationDestination({ ...row, type: "application/json-other" }, options), row.path);
});

test("Rails Turbo route attribution requires the same unique action, body and Document binding", async (t) => {
  const binding = /does not bind to the action, original Document or observation window/;
  const assignment = /lacks one matching action and final HTML response/;
  const architecture = /requires a supported action ledger architecture/;
  const changeTransport = (evidence, transport) => {
    evidence.steps[1].requests[0].transport = evidence.requestLedger[1].transport = transport;
  };
  for (const [name, reason, change] of [
    ["wrong original Document", binding, ({ evidence }) => { evidence.steps[1].dom.originatingResponse = evidence.steps.at(-1).dom.originatingResponse; }],
    ["wrong action realm", binding, ({ evidence }) => { evidence.steps[1].resourcesAtDOM.realm = evidence.steps.at(-1).resources.realm; }],
    ["duplicate action assignment", assignment, ({ evidence }) => { evidence.steps[2].requests.push(evidence.steps[1].requests[0]); }],
    ["missing native body", /Parser URL identity observation unavailable or unmatched/, ({ journal }) => {
      journal.events = journal.events.filter((e) => e.event !== "native-response-body" || e.request !== "request-2");
    }],
    ["unrecognized architecture with Turbo receipts", architecture, ({ evidence }) => { evidence.architecture = "other"; }],
    ["controller fallback with Turbo receipts", architecture, ({ evidence }) => { evidence.architecture = "rails-controller"; }],
    ["unobserved Turbo", architecture, ({ evidence }) => { delete evidence.steps[0].dom.native.turbo; }],
    ["disabled Turbo", architecture, ({ evidence }) => { evidence.steps[0].dom.native.turboDisabled = true; }],
    ["relabeled generic fetch", assignment, ({ evidence }) => changeTransport(evidence, "fetch")],
    ["unrecognized semantic transport", assignment, ({ evidence }) => changeTransport(evidence, "other")],
    ["phase transport differs from final", /action response differs from its final ledger row/, ({ evidence }) => {
      evidence.steps[1].requests[0].transport = "fetch";
    }],
  ]) await t.test(name, () => {
    const run = productionReplay({ architecture: "hotwire" });
    change(run);
    const network = reconcileNativeNetwork(run.evidence, false);
    assert.equal(network.outcome, "unknown");
    assert.match(network.reasons.join("; "), reason);
    assert.equal(reconciledRouteOrigins(network, run.journal, encodedSha256(run.journal)), null);
  });
});

test("Hotwire transient snapshots retain the complete scope and matching detail inventory", () => {
  const zero = { subscriptions: 0, connections: 0, listeners: 0, timers: 0, pendingTasks: 0 };
  const listener = { kind: "listeners" }, timer = { kind: "timers" }, task = { kind: "pendingTasks" };
  const settled = { scopes: [{ scope: "home", connected: true, owned: zero }, { scope: "item", connected: false, owned: zero }],
    unattributed: { ...zero, listeners: 1 }, unattributedDetails: [listener] };
  const early = { ...structuredClone(settled), unattributed: { ...settled.unattributed, timers: 1 }, unattributedDetails: [listener, timer] };
  assert.ok(hotwireTransientInventory(early, settled, 1));
  assert.ok(hotwireTransientInventory({ ...early, unattributed: { ...early.unattributed, pendingTasks: 1 },
    unattributedDetails: [listener, timer, task] }, settled, 1, 1));
  assert.equal(hotwireTransientInventory({ ...early, scopes: undefined }, settled, 1), false);
  assert.equal(hotwireTransientInventory({ ...early, scopes: [early.scopes[0]] }, settled, 1), false);
  assert.equal(hotwireTransientInventory({ ...early, scopes: [early.scopes[0], { scope: "item", connected: true,
    owned: { ...zero, listeners: 1 } }] }, settled, 1), false);
  assert.equal(hotwireTransientInventory({ ...early, unattributedDetails: [listener, timer, task] }, settled, 1), false);
});

test("Hotwire Home uses the non-prefetch GET and keeps the speculative GET in the ledger", async (t) => {
  function homeFixture(prefetch = true, identicalResponse = false) {
    const run = fixture({ architecture: "hotwire", hotwireHome: true });
    const { evidence, journal } = run;
    const nav = evidence.nativeCleanup.requests[0];
    if (prefetch) {
      const events = requestEvents(journal, "request-7");
      const request = "speculative", bodySha256 = identicalResponse ? nav.bodySha256 : hash("speculative response");
      const duplicate = events.map((row) => ({ ...row, request, receivedAt: row.receivedAt + 4,
        ...(row.at !== undefined ? { at: row.at + 0.004 } : {}),
        ...(row.timing ? { timing: { ...row.timing, requestTime: row.timing.requestTime + 0.004 } } : {}) }));
      const [dispatch, stack, , , body] = duplicate;
      stack.turboPurpose = "prefetch";
      Object.assign(body, { originId: nativeOriginId(body, dispatch, 0), dispatchAt: dispatch.at,
        bodySha256, queuedAt: body.queuedAt + 4, startedAt: body.startedAt + 4 });
      journal.events.push(...duplicate);
      journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
      const row = { ...nav, id: request, bodySha256 };
      evidence.requestLedger.push(row); evidence.nativeCleanup.requests.push(structuredClone(row));
    }
    return run;
  }
  for (const prefetch of [false, true]) {
    const { evidence, journal } = homeFixture(prefetch);
    const result = reconcileNativeNetwork(evidence, false);
    assert.equal(result.outcome, "reconciled", result.reasons.join("; "));
    const committed = result.requests.find(({ dispatch }) => dispatch.request === "request-6");
    assert.equal(reconciledRouteOrigins(result, journal, encodedSha256(journal)).get(journal.documents.at(-1)), committed.dispatch);
    assert.equal(result.requests.filter(({ dispatch }) => dispatch.path === "/").length, prefetch ? 2 : 1);
  }
  const history = (j) => j.events.find((r) => r.event === "Page.navigatedWithinDocument");
  const purpose = (j, id) => requestEvents(j, id).find((r) => r.event === "Network.requestWillBeSentExtraInfo");
  await t.test("byte-identical prefetch and navigation cannot be assigned to one ledger row", () => {
    const { evidence } = homeFixture(true, true);
    const result = reconcileNativeNetwork(evidence, false);
    assert.equal(result.outcome, "unknown");
    assert.deepEqual(result.reasons, ["Hotwire Home response does not bind to the observed cleanup"]);
  });
  await t.test("a byte-identical prefetch in another phase still makes Home assignment ambiguous", () => {
    const { evidence, journal } = homeFixture(true, true);
    const events = requestEvents(journal, "speculative"), [dispatch, , , , body] = events;
    for (const row of events) {
      row.receivedAt -= 36;
      if (row.at !== undefined) row.at -= 0.036;
      if (row.timing) row.timing.requestTime -= 0.036;
    }
    Object.assign(body, { originId: nativeOriginId(body, dispatch, 0), dispatchAt: dispatch.at,
      queuedAt: body.queuedAt - 36, startedAt: body.startedAt - 36 });
    journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
    evidence.steps.at(-1).requests.push(evidence.nativeCleanup.requests.pop());
    const result = reconcileNativeNetwork(evidence, false);
    assert.equal(result.outcome, "unknown");
    assert.deepEqual(result.reasons, ["Hotwire Home response does not bind to the observed cleanup"]);
  });
  for (const overlaps of [false, true]) await t.test(`earlier request ${overlaps ? "still in flight at" : "completed before"} cleanup`, () => {
    const { evidence, journal } = homeFixture();
    const [d, extra, response, terminal, body] = requestEvents(journal, "speculative");
    const delta = overlaps ? 10 : 36, path = "/unrelated", urlSha256 = hash(origin + path);
    for (const row of [d, extra, response, terminal, body]) {
      row.receivedAt -= delta;
      if (row.at !== undefined) row.at -= delta / 1000;
      if (row.timing) row.timing.requestTime -= delta / 1000;
    }
    Object.assign(d, { path, urlSha256 });
    Object.assign(body, { urlSha256, originId: nativeOriginId(body, d, 0), dispatchAt: d.at,
      queuedAt: body.queuedAt - delta, startedAt: body.startedAt - delta });
    const row = evidence.nativeCleanup.requests.pop();
    Object.assign(row, { path, urlSha256 });
    Object.assign(evidence.requestLedger.at(-1), { path, urlSha256 });
    evidence.steps.at(-1).requests.push(row);
    journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
    assert.ok(d.receivedAt < evidence.nativeCleanup.before.at);
    assert.equal(terminal.receivedAt >= evidence.nativeCleanup.navigation.at, overlaps);
    const result = reconcileNativeNetwork(evidence, false);
    assert.equal(result.outcome, overlaps ? "unknown" : "reconciled", result.reasons.join("; "));
    if (overlaps) assert.deepEqual(result.reasons, ["Hotwire cleanup retains an unassigned request"]);
  });
  await t.test("absent observation marker cannot waive a missing Home parser read", () => {
    const { evidence, journal } = homeFixture();
    journal.documents.pop();
    delete journal.contextConfiguration.hotwireHome;
    const result = reconcileNativeNetwork(evidence, false);
    assert.equal(result.outcome, "unknown");
    assert.deepEqual(result.reasons, ["Hotwire JS context lacks Home observation"]);
  });
  await t.test("a different navigation label cannot waive a missing Home parser read", () => {
    const { evidence, journal } = homeFixture();
    journal.documents.pop();
    evidence.nativeCleanup.navigation.path = "/not-home";
    const result = reconcileNativeNetwork(evidence, false);
    assert.equal(result.outcome, "unknown");
    assert.deepEqual(result.reasons, ["Hotwire same-document cleanup must land on Home"]);
  });
  await t.test("native completion cannot occur after its receipt and the Home history event", () => {
    const { evidence, journal } = homeFixture();
    const terminal = requestEvents(journal, "request-7").find((row) => row.event === "Network.loadingFinished");
    const lastClock = journal.events.find((row) => row.phase === "terminal-native-clock");
    lastClock.startedAt += 1;
    terminal.at = lastClock.at + (terminal.receivedAt - lastClock.startedAt + 0.5) / 1000;
    history(journal).receivedAt = terminal.receivedAt;
    journal.events.sort((a, b) => a.receivedAt - b.receivedAt);
    const result = reconcileNativeNetwork(evidence, false);
    assert.equal(result.outcome, "unknown");
    assert.deepEqual(result.reasons, ["Hotwire Home response does not bind to the observed cleanup"]);
  });
  for (const [method, path] of [["POST", "/"], ["GET", "/unrelated"]]) await t.test(`prefetch purpose cannot account for ${method} ${path}`, () => {
    const { evidence, journal } = homeFixture();
    const [d, , , , body] = requestEvents(journal, "speculative");
    const urlSha256 = hash(origin + path);
    Object.assign(d, { method, path, urlSha256 });
    Object.assign(body, { method, urlSha256, originId: nativeOriginId(body, d, 0) });
    for (const row of [evidence.requestLedger.at(-1), evidence.nativeCleanup.requests.at(-1)]) Object.assign(row, { method, path, urlSha256 });
    const result = reconcileNativeNetwork(evidence, false);
    assert.equal(result.outcome, "unknown");
    assert.deepEqual(result.reasons, ["Hotwire cleanup request is not a completed same-origin Home prefetch"]);
  });
  for (const [name, alter] of Object.entries({
    "unknown purpose": ({ journal }) => { purpose(journal, "speculative").turboPurpose = "unavailable"; },
    "two ordinary GETs": ({ journal }) => { purpose(journal, "speculative").turboPurpose = "absent"; },
    "only speculative GETs": ({ journal }) => { purpose(journal, "request-7").turboPurpose = "prefetch"; },
    "missing history event": ({ journal }) => { journal.events = journal.events.filter((r) => r !== history(journal)); },
    "history with different digest": ({ journal }) => { history(journal).urlSha256 = hash("other home"); },
    "unobserved target after Home": ({ journal }) => {
      journal.events.push({ ...history(journal), frame: "foreign", receivedAt: journal.boundaries.endedAt - 1 });
    },
    "navigation proof borrowed from probe": ({ evidence }) => {
      evidence.nativeCleanup.probe = { requests: [evidence.nativeCleanup.requests.shift()] };
    },
    "wrong landing scope": ({ evidence }) => { evidence.nativeCleanup.hotwireHomeResources.scope = "other scope"; },
    "unmatched prefetch response": ({ evidence }) => { evidence.requestLedger.pop(); },
    "prefetch removed from cleanup": ({ evidence }) => { evidence.nativeCleanup.requests.pop(); },
    "request already in progress at click": ({ evidence }) => { evidence.nativeCleanup.navigation.at += 2; },
  })) await t.test(name, () => {
    const { evidence, journal } = homeFixture(); alter({ evidence, journal });
    const refused = reconcileNativeNetwork(evidence, false);
    assert.equal(refused.outcome, "unknown");
    assert.equal(reconciledRouteOrigins(refused, journal, encodedSha256(journal)), null);
  });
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
