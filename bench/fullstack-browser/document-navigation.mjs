import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { isDeepStrictEqual } from "node:util";
import { hotwireModulePaths, hotwireObserverSha256, hotwireHiddenClockRegistration, hotwireHomeTimers, hotwireProgressPending, hotwireRegistrationSet, hotwireRenderFramePending,
  leptosObserverSha256, livewireObserverSha256, nuxtObserverSha256, replacedRealm, validatePlatformRetirement } from "./lifecycle.mjs";
import { readbackEntries, reconcileNativeNetwork, reconcileRequests, semanticRequestKey } from "./ledger.mjs";
import { replayPeerApplicability, replayWorkerAbsence } from "./native-lifetimes.mjs";
import { reconcileUpstream } from "./upstream.mjs";
import { nativeOriginId } from "./cancellations.mjs";
import { astroClientRouterPath, astroClientRouterSha256, replacementHome } from "./navigation.mjs";

const keys = ["subscriptions", "connections", "listeners", "timers", "pendingTasks"];
const empty = (counts) => counts && Object.keys(counts).length === keys.length && keys.every((key) => counts[key] === 0);
const need = (ok, reason) => assert.ok(ok, reason);
const same = (a, b, reason) => need(isDeepStrictEqual(a, b), reason);
const ordered = (...times) => times.every((t, i) => Number.isFinite(t) && t >= 0 && (!i || t >= times[i - 1]));
const sameScope = (a, b) => a?.realm === b?.realm && a?.scope === b?.scope;

// The terminal return is to a bare item URL, but its native Leptos POST
// declaration includes both default controls. No other query is admitted here.
export function leptosCleanupAction(documentURL, { path, locale }) {
  const url = URL.parse(documentURL);
  const item = /^\/marketplace\/(en-US|fr-FR|de-DE)\/item_[1-9]\d*$/.exec(path);
  if (!item || item[1] !== locale || !url || url.pathname !== path || url.protocol !== "http:" || url.hostname !== "127.0.0.1"
    || url.username || url.password || url.href !== url.origin + path) return null;
  return url.href + "?seller=&sort=asc";
}

export const oldHomeCancellation = "Chromium canceled the retired Corten document's Home GET during cleanup";
export const accountsForActionResources = (proof, action) => proof?.initialDocumentResources?.includes(action)
  || proof?.cortenDocumentResources?.includes(action) || proof?.replacementDocumentResources?.includes(action)
  || proof?.astroDocumentResources?.includes(action) || proof?.nuxtDocumentResources?.includes(action);
export const usesReplacementDocumentResources = (app) => ["tanstack-start", "react-router", "next-pages"].includes(app);
export const usesMarkedReplacementHome = (app) => ["nuxt", "nextjs", "next-pages"].includes(app) || usesReplacementDocumentResources(app);
export function exactReplacementHome(journal, requests, retiring, path, at, landing) {
  if (journal.contextConfiguration?.replacementHome !== true || !retiring
    || !/^\/marketplace\/(en-US|fr-FR|de-DE)\/item_[1-9]\d*$/.test(path)
    || landing.replacementHome !== true || landing.sameDocumentOrigin !== true) return false;
  const matches = requests.filter(({ dispatch, terminal }) => dispatch.frame === retiring?.frame
    && dispatch.loader === retiring.loader && dispatch.type === "Document" && dispatch.path === path
    && dispatch.scheme === "http:" && terminal.event === "Network.loadingFinished"
    && ordered(dispatch.receivedAt, terminal.receivedAt, at));
  if (matches.length !== 1) return false;
  const { marketplaceLoopbackPort: port, urlSha256 } = matches[0].dispatch;
  if (!Number.isInteger(port) || port < 1 || port > 65535) return false;
  const { origin } = new URL(`http://127.0.0.1:${port}`);
  const hash = (value) => createHash("sha256").update(value).digest("hex");
  // The final return is to a bare item, so no query or private URL is needed.
  return urlSha256 === hash(origin + path) && landing.urlSha256 === hash(origin + replacementHome);
}

// Only these two hydration call paths in reviewed emitted bodies are known.
// CDP uses byte offsets for Wasm and zero-based line/column for JavaScript.
const leptosBootstrap = {
  glue: "6f5de0257901a4e571ebcb700ed2fde6cc302763a421b97bb31526446194766e",
  wasm: "7e76ae8145e8e2e8a085b77ef3d1721ef76bbdc1b1a5272344d9cac9ebe1683c",
  sites: [1497, 20694, 1475, 799028, 531543, 470406, 470755, 1071740, 1676],
};
export const unattributedCleanup = "Unattributed native resources prevent page-ownership qualification";

// Call sites from the pinned Marketplace build, not a framework-wide allowance.
// The CDP source hash must also match the exact response body in this loader.
const router = "a013bd32d197e2f76230fcf737ddfe497cdfeb5a0759aabffc8056ea511326a6";
const forms = "e639ea28cd815a4a289be806a19604c97aae505570ff30c2bd2a4f960891e4c9";
const paths = {
  [router]: "/_app/immutable/chunks/Cc7E-Fh2.js",
  [forms]: "/_app/immutable/chunks/BPuo5_N9.js",
};
const sites = new Map([
  ...[18407, 18637, 18731, 20568, 21486, 21751].map((column) => [`listeners:window:2:${column}:${router}`, "router"]),
  ...[15694, 16055, 16089, 18812, 20015].map((column) => [`listeners:document-element:2:${column}:${router}`, "router"]),
  [`listeners:document:0:30213:${forms}`, "forms"],
  [`timers:one-shot-clock:1:18304:${router}`, "version-check"],
  [`timers:one-shot-clock:2:19872:${router}`, "navigation"],
]);
const positive = (n) => Number.isSafeInteger(n) && n > 0;
const text = (v) => typeof v === "string" && v.length > 0;
const digest = (v) => typeof v === "string" && /^[a-f0-9]{64}$/.test(v);
const one = (rows) => rows.length === 1 ? rows[0] : null;

// The quiet resource checkpoint is separate from the sealed native inventory.
// Bind the independently proved Home dispatch to the document still live there.
export function requireMarkedHomeAtSeal(j, binding, landing, architecture = "nuxt") {
  const { events, boundaries: b, target } = j;
  const inventory = one(events.filter((r) => r.event === "Target.getTargets" && r.phase === "terminal"));
  const { frame, loader, context, uniqueId } = binding;
  const page = inventory && one(inventory.targets.filter((r) => r.target === frame));
  const current = inventory && one(inventory.observedContexts.filter((r) => r.frame === frame && r.default === true));
  const commit = one(events.filter((r) => r.event === "Page.frameNavigated" && r.frame === frame && r.loader === loader));
  const created = one(events.filter((r) => r.event === "Runtime.executionContextCreated" && r.default === true
    && r.frame === frame && r.context === context && r.uniqueId === uniqueId));
  need((architecture === "nuxt" ? j.contextConfiguration.nuxtDocumentResources : j.contextConfiguration.nextDocumentResources) === true
    && frame === target.target && text(target.context) && page?.type === "page" && page.context === target.context
    && page.path === landing.path && page.scheme === "http:" && page.urlSha256 === landing.urlSha256
    && current?.context === context && current.uniqueId === uniqueId
    && commit?.parent === null && ordered(landing.receivedAt, commit.receivedAt, created?.receivedAt, binding.observedAt,
      b.terminalStartedAt, inventory.startedAt, inventory.receivedAt, b.endedAt)
    && !events.slice(events.indexOf(commit) + 1).some((r) => r.receivedAt <= b.endedAt && (
      r.event === "Runtime.executionContextsCleared"
      || r.event === "Runtime.executionContextDestroyed" && (r.context === context || r.uniqueId === uniqueId)
      || r.event === "Runtime.executionContextCreated" && r !== created && (r.context === context || r.uniqueId === uniqueId || r.default && r.frame === frame)
      || r.event === "Target.targetDestroyed" && r.target === frame
      || ["Page.frameNavigated", "Page.frameDetached", "Page.navigatedWithinDocument"].includes(r.event) && r.frame === frame)),
  `${architecture === "nuxt" ? "Nuxt" : "Next"} marked Home did not remain the live document through the seal`);
}

function bodyMatches(events, ns, realm, commit, path, urlSha256, bodySha256, at, firstExecutionAt = at) {
  const d = one(events.filter((r) => r.event === "Network.requestWillBeSent"
    && r.frame === realm.frame && r.loader === realm.loader && r.path === path));
  if (!d || d.type !== "Script" || d.method !== "GET" || d.redirectStatus !== null || d.sameDocumentOrigin !== true
    || d.urlSha256 !== urlSha256 || !text(d.request)) return false;
  const rows = events.filter((r) => r.request === d.request);
  const find = (event) => one(rows.filter((r) => r.event === event));
  const r = find("Network.responseReceived"), f = find("Network.loadingFinished"), body = find("native-response-body");
  return d === find(d.event) && r?.status === 200 && r.type === "Script" && r.frame === realm.frame && r.loader === realm.loader
    && f && !rows.some((r) => r.event === "Network.loadingFailed") && body?.observerSession === ns.observerSession
    && body.targetId === ns.targetId && body.originId === nativeOriginId(ns, d, 0) && body.hop === 0
    && body.dispatchAt === d.at && body.frame === realm.frame && body.loader === realm.loader
    && body.method === "GET" && body.status === 200 && body.urlSha256 === urlSha256 && body.bodySha256 === bodySha256
    && positive(body.bytes) && body.bytes <= 1024 ** 2 && body.receivedAt - body.queuedAt <= 1000 && ordered(r.receivedAt, firstExecutionAt, at)
    && ordered(commit.receivedAt, d.receivedAt, r.receivedAt, f.receivedAt, body.queuedAt, body.startedAt, body.receivedAt, at);
}

function moduleDocumentBinding(j, sample, receipt, start, end, throughSeal) {
  const b = j?.boundaries, events = j?.events;
  if (j?.schema !== "native-browser-platform-lifetimes/v2" || j.contextConfiguration?.javaScriptEnabled !== true
    || j.coverage?.runtime !== true || j.coverage.pageFrames !== true || j.coverage.pageNetwork !== true
    || !Array.isArray(events) || events.length > 100000 || !Array.isArray(j.realms)
    || !sample || !receipt || !text(sample.observer) || !text(sample.scope)
    || !text(sample.realm) || sample.scriptExecutionEnabled !== true || sample.unsupported?.length !== 0
    || !ordered(b?.applicationStartedAt, start, sample.at, receipt.observedAt, end, b?.endedAt)
    || sample.observer !== receipt.observer || sample.scope !== receipt.scope || sample.realm !== receipt.realm) return null;
  const realm = one(j.realms.filter((r) => r.realm === sample.realm));
  const ns = one(events.filter((r) => r.event === "native-network-observer"));
  if (!realm || !ns || realm.frame !== j.target?.target || ns.targetId !== realm.frame || ns.namespaceKind !== "observer-assigned"
    || !text(ns.observerSession) || !ordered(ns.receivedAt, b.startedAt) || !text(realm.loader) || !text(realm.uniqueId) || !positive(realm.context)
    || ["context", "uniqueId", "frame", "loader"].some((key) => receipt[key] !== realm[key])) return null;
  if (throughSeal) {
    const terminal = one(events.filter((r) => r.event === "Target.getTargets" && r.phase === "terminal"));
    if (!terminal || !ordered(receipt.observedAt, terminal.startedAt, terminal.receivedAt, b.endedAt)
      || !Array.isArray(terminal.targets) || !Array.isArray(terminal.observedContexts)) return null;
    const page = one(terminal.targets.filter((r) => r?.target === realm.frame));
    const context = one(terminal.observedContexts.filter((r) => r?.frame === realm.frame && r.default === true));
    const home = j.documents?.at(-1);
    if (page?.type !== "page" || !text(j.target.context) || page.context !== j.target.context || page.path !== "/"
      || page.scheme !== "http:" || !digest(page.urlSha256) || page.urlSha256 !== home?.identityObservation?.documentSha256
      || home.path !== "/" || home.scope !== sample.scope || home.realm !== realm.realm
      || home.frame !== realm.frame || home.loader !== realm.loader || home.identityObservation.uniqueId !== realm.uniqueId
      || !ordered(home.observedAt, home.identityObservation.startedAt, home.identityObservation.finishedAt, sample.at)
      || context?.context !== realm.context || context.uniqueId !== realm.uniqueId) return null;
  }
  const commit = one(events.filter((r) => r.event === "Page.frameNavigated" && r.frame === realm.frame && r.loader === realm.loader));
  const created = one(events.filter((r) => r.event === "Runtime.executionContextCreated" && r.default === true
    && r.context === realm.context && r.uniqueId === realm.uniqueId && r.frame === realm.frame));
  const liveUntil = throughSeal ? b.endedAt : receipt.observedAt;
  if (commit?.parent !== null || !created || !ordered(b.applicationStartedAt, commit.receivedAt, created.receivedAt, realm.observedAt, sample.at)
    || events.some((r) => r !== created && created.receivedAt <= r.receivedAt && r.receivedAt <= liveUntil
      && (r.event === "Runtime.executionContextsCleared"
        || r.event === "Target.targetDestroyed" && r.target === realm.frame
        || r.event === "Runtime.executionContextDestroyed" && (r.context === realm.context || r.uniqueId === realm.uniqueId)
        || r.event === "Runtime.executionContextCreated" && (r.context === realm.context || r.default && r.frame === realm.frame)
        || ["Page.frameNavigated", "Page.frameDetached"].includes(r.event) && r.frame === realm.frame))) return null;
  return { events, ns, realm, commit, created };
}

// Only the exact Nuxt 4.6.4 build with appManifest disabled. No clocks, pending
// work, or application-scope registrations are included in this document proof.
const nuxtScript = "0f84727c134a00a39162e327bc106ff24e620779b1b891d077b5fe983e46f37e";
const nuxtSites = new Set(["window:vite:preloadError:3:57169", "window:popstate:4:45396", "window:pagehide:4:45434",
  "network-information:change:4:31944", "document:visibilitychange:4:31979"]);

export function replayNuxtDocumentSample(j, sample, receipt, { start, end, path }) {
  const active = sample?.unattributedDetails, births = receipt?.births;
  if (sample?.document?.path !== path || receipt?.observerSha256 !== nuxtObserverSha256
    || !isDeepStrictEqual(sample.unattributed, { subscriptions: 0, connections: 0, listeners: nuxtSites.size, timers: 0, pendingTasks: 0 })
    || !Array.isArray(active) || active.length !== nuxtSites.size || !Array.isArray(births) || births.length !== active.length
    || !Array.isArray(sample.scopes) || sample.scopes.length !== 1
    || sample.scopes[0]?.scope !== sample.scope || sample.scopes[0].connected !== true) return false;
  const binding = moduleDocumentBinding(j, sample, receipt, start, end, false);
  if (!binding) return false;
  const seen = new Set(), targets = new Map(), url = births[0]?.[6];
  for (const [i, row] of births.entries()) {
    if (!Array.isArray(row) || row.length !== 9) return false;
    const [id, target, kind, event, line, column, source, body, at] = row;
    const site = `${kind}:${event}:${line}:${column}`;
    if (!positive(id) || !positive(target) || i && id <= births[i - 1][0]
      || active[i]?.kind !== "listeners" || !isDeepStrictEqual(active[i].documentTarget, [id, target, kind])
      || !Number.isSafeInteger(line) || !Number.isSafeInteger(column) || !nuxtSites.has(site) || seen.has(site)
      || targets.has(kind) && targets.get(kind) !== target || !digest(source) || source !== url || body !== nuxtScript
      || !ordered(binding.created.receivedAt, i ? births[i - 1][8] : binding.created.receivedAt, at, sample.at)) return false;
    seen.add(site); targets.set(kind, target);
  }
  return new Set(targets.values()).size === targets.size
    && bodyMatches(binding.events, binding.ns, binding.realm, binding.commit, "/_nuxt/B9-1X4L2.js", url, nuxtScript, sample.at, births[0][8]);
}

// Compiled from the Livewire source that disposes retired form and link handlers.
const livewireScript = "7724a616d08bf1339f27f1fe9ce2517bbfa95cd9d0edcfb2b70e78bdb21d312a";
const livewireSites = new Set(["document:click:12:34849", "document:touchmove:12:22979",
  "document:livewire:initialized:116:29261", "document:alpine:navigate:116:29360",
  "document:alpine:navigating:116:29434", "document:alpine:navigated:116:29512",
  "document:livewire:navigated:116:31109", "document:alpine:navigating:116:32686",
  "document:livewire:navigated:116:32808", "document:DOMContentLoaded:116:32867",
  "window:offline:117:248", "window:online:117:306", "window:offline:117:6834",
  "window:online:117:6879", "document:visibilitychange:117:6959", "document:DOMContentLoaded:117:8897",
  "window:focusin:12:15324", "window:popstate:12:78457", "header-link:click:12:79978",
  "header-link:mousedown:12:79978", "header-link:keydown:12:79978", "document:MutationObserver:0:17700"]);
const livewireClocks = new Set([
  "116:16393:0", "116:5837:0", "116:25163:0", "4:7161:0", "116:17764:0", "12:84719:150",
  // NProgress trickle and transition completion on the mobile Home navigation.
  "0:1509:200", "0:1580:200", "0:1626:200", "0:1762:200",
]);

export function replayLivewireDocumentSample(j, sample, receipt, start, end, throughSeal = false, clocksAfter) {
  const active = sample?.unattributedDetails, rows = receipt?.registrations;
  if (receipt?.observerSha256 !== livewireObserverSha256 || !Array.isArray(active) || !Array.isArray(rows)
    || !rows.length || rows.length !== active.length || rows.length > 64) return null;
  const binding = moduleDocumentBinding(j, sample, receipt, start, end, throughSeal);
  if (!binding) return null;
  const counts = Object.fromEntries(keys.map(k => [k, 0])), targets = new Map(), used = new Set();
  let subscription;
  const url = rows[0]?.[6];
  if (!digest(url)) return null;
  for (const [i, row] of rows.entries()) {
    if (!Array.isArray(row) || row.length !== 11) return null;
    const [kind, id, target, type, line, col, source, body, event, instance, observedAt] = row;
    const site = `${type}:${event}:${line}:${col}`;
    if (!positive(id) || !positive(target) || i && id <= rows[i - 1][1]
      || kind !== active[i]?.kind || !isDeepStrictEqual(active[i].documentTarget, [id, target, type])
      || source !== url || body !== livewireScript || !Number.isSafeInteger(line) || !Number.isSafeInteger(col)
      || !ordered(binding.created.receivedAt, observedAt, sample.at)) return null;
    if (kind === "timers") {
      if (type !== "one-shot-clock" || event !== "Timeout" || !ordered(clocksAfter, observedAt, sample.at)
        || !livewireClocks.has(`${line}:${col}:${instance}`)) return null;
      counts.timers++;
      continue;
    }
    if (!livewireSites.has(site)) return null;
    if (event === "MutationObserver") {
      if (kind !== "subscriptions" || !positive(instance) || subscription) return null;
      subscription = { id, target, instance, observedAt };
    } else if (kind !== "listeners" || instance !== null) return null;
    if (type !== "header-link" && targets.has(type) && targets.get(type) !== target) return null;
    if (type !== "header-link") targets.set(type, target);
    const role = type === "header-link" ? `${target}:${site}` : site;
    if (used.has(role)) return null;
    used.add(role); counts[kind]++;
  }
  if (!isDeepStrictEqual(counts, sample.unattributed) || new Set(targets.values()).size !== targets.size) return null;
  const { events, ns, realm, commit } = binding;
  const path = one(events.filter(r => r.event === "Network.requestWillBeSent" && r.frame === realm.frame && r.loader === realm.loader
    && r.urlSha256 === url && /^\/livewire-[a-f0-9]{8}\/livewire\.min\.js$/.test(r.path)))?.path;
  if (!path || !bodyMatches(events, ns, realm, commit, path, url, livewireScript, sample.at,
    Math.min(...rows.map(row => row[10])))) return null;
  return { subscription };
}

export function replayLivewireDocumentResources(e, profile, { actionTimeoutMs, observationMs, maxCleanupMs }, app) {
  const result = { actions: [], cleanup: false };
  const j = e?.platformLifecycle, b = j?.boundaries, c = e?.nativeCleanup, rows = e?.steps;
  if (app !== "laravel" || e?.architecture !== "livewire" || profile.js !== true || j?.contextConfiguration?.livewireHome !== true
    || j.observationFailures?.length !== 0 || !Array.isArray(rows) || !rows.length || rows.length !== profile.steps.length) return result;
  const observers = new Set(), registrations = new Map();
  function read(sample, receipt, path, from, end, terminal = false, clocksAfter) {
    if (sample?.document?.path !== path || !Array.isArray(sample.scopes) || observers.has(sample.observer)
      || new Set(sample.scopes.map(s => s.scope)).size !== sample.scopes.length
      || sample.scopes.filter(s => s.scope === sample.scope && s.connected === true).length !== 1
      || sample.scopes.some(s => s.scope !== sample.scope && (s.connected !== false || !empty(s.owned)))) return null;
    const proof = replayLivewireDocumentSample(j, sample, receipt, from, end, terminal, clocksAfter);
    if (!proof) return null;
    observers.add(sample.observer);
    const seen = registrations.get(sample.realm) ?? new Map();
    for (const row of receipt.registrations) {
      if (seen.has(row[1]) && !isDeepStrictEqual(seen.get(row[1]), row)) return null;
      seen.set(row[1], row);
    }
    registrations.set(sample.realm, seen);
    return proof;
  }
  for (const [i, row] of rows.entries()) {
    const start = row.dispatchStartedAt;
    const end = Math.min(start + actionTimeoutMs, rows[i + 1]?.dispatchStartedAt ?? c?.before?.at);
    if (!read(row.resources, row.livewireRuntimeResources, row.action?.path, start, end)) return result;
    result.actions.push(row.action.id);
  }
  const last = rows.at(-1), p = c?.probe, final = c?.livewireSettledResources, after = c?.after, released = c?.released;
  if (!(p?.resources && final && after && released && c.before && c.dom && c.navigation?.via === "native-header-link" && c.navigation.path === "/"
    && sameScope(c.before, last.resources) && c.before.realm === after.realm && c.before.scope !== after.scope
    && c.retired?.probeAvailable === true && c.retired.scope === c.before.scope && c.retired.connected === false
    && p.kind === "retired-page-event" && p.scope === c.before.scope && c.dom.scope === c.before.scope
    && empty(c.retired.owned) && empty(p.owned) && empty(p.afterResources)
    && p.livewireSubmit === true && p.livewireNativeHandlerAbsent === true
    && digest(p.beforeSha256) && p.beforeSha256 === p.immediateSha256 && p.beforeSha256 === p.afterSha256
    && p.dispatched?.length === 0 && p.requests?.length === 0 && p.errors?.length === 0
    && ordered(last.resources.at, c.before.at, c.navigation.at, after.at, released.at, p.at, p.afterAt, p.resources.at,
      b?.terminalStartedAt, final.at, b?.endedAt)
    && p.afterAt - p.at >= observationMs && released.at - c.navigation.at <= maxCleanupMs
    && [after, released, p.resources, final].every(sample => sameScope(sample, after)
      && sample.scopes?.some(s => s.scope === c.before.scope && s.connected === false && empty(s.owned))))) return result;
  const before = read(c.before, c.livewireRuntimeBefore, last.action.path, last.resources.at, c.navigation.at)?.subscription;
  const detached = read(after, c.livewireRuntimeAfter, "/", c.navigation.at, released.at, false, c.navigation.at);
  const renewed = read(released, c.livewireRuntimeReleased, "/", after.at, p.at, false, c.navigation.at)?.subscription;
  const afterProbe = read(p.resources, p.livewireRuntime, "/", p.afterAt, b.terminalStartedAt, false, c.navigation.at)?.subscription;
  const settled = read(final, c.livewireRuntimeSettled, "/", b.terminalStartedAt + observationMs, b.endedAt, true)?.subscription;
  result.cleanup = Boolean(before && detached && renewed && before.id !== renewed.id && before.instance === renewed.instance && before.target === renewed.target
    && ordered(c.navigation.at, renewed.observedAt, released.at)
    && (!detached.subscription || isDeepStrictEqual(renewed, detached.subscription))
    && isDeepStrictEqual(renewed, afterProbe) && isDeepStrictEqual(renewed, settled));
  return result;
}

function nuxtActionResources(j, rows, cleanup, replacements, actionTimeoutMs) {
  const live = new Map(), observers = new Set();
  function check(sample, receipt, { start, end, path }) {
    if (!sample || observers.has(sample.observer) || !replayNuxtDocumentSample(j, sample, receipt, { start, end, path })) return false;
    const prior = live.get(sample.realm);
    if (prior && (!isDeepStrictEqual(prior.births, receipt.births) || prior.scope !== receipt.scope)) return false;
    observers.add(sample.observer); live.set(sample.realm, receipt);
    return true;
  }
  for (const [i, row] of rows.entries()) {
    const { resourcesAtDOM: first, resources: last, action: { path, id } } = row;
    const start = row.dispatchStartedAt, end = Math.min(start + actionTimeoutMs, rows[i + 1]?.dispatchStartedAt ?? cleanup.before?.at);
    const doc = one(j.documents.filter((doc) => doc.observer === row.dom?.observer));
    const prior = rows[i - 1]?.resources;
    const receipt = row.nuxtRuntimeResources;
    if (!sameScope(first, last) || !doc || doc.path !== path || !sameScope(doc, last)
      || doc.frame !== receipt?.frame || doc.loader !== receipt?.loader || doc.identityObservation?.uniqueId !== receipt?.uniqueId
      || Boolean(prior && prior.realm !== last.realm) !== replacements.includes(id)
      || (prior && prior.realm !== last.realm && live.has(last.realm))
      || !check(first, row.nuxtRuntimeAtDOM, { start, end: last.at, path })
      || !check(last, receipt, { start: first.at, end, path })) return null;
  }
  const last = rows.at(-1), before = cleanup.before;
  return sameScope(last.resources, before) && check(before, cleanup.nuxtRuntimeBefore, {
    start: last.nuxtRuntimeResources.observedAt, end: cleanup.navigation.at, path: last.action.path,
  }) ? rows.map((row) => row.action.id) : null;
}

// This proves one resource snapshot only. It cannot settle navigation,
// retirement, the request ledger, or the cell verdict.
// Zero-based CDP columns for five Window and two Document registrations.
const astroSites = new Set(["window:12034", "window:12065", "window:12092", "window:12164", "window:12276", "document:12976", "document:13581"]);
const astroEnhancedActions = new Set(["navigate", "filter", "sort", "show-all", "accepted-write", "invalid-email", "invalid-price"]);
export const astroEnhancedAction = (kind) => astroEnhancedActions.has(kind);

export function replayAstroDocumentSample(j, sample, receipt, { start, end }) {
  const counts = sample?.unattributed, details = sample?.unattributedDetails, registrations = receipt?.registrations;
  if (!isDeepStrictEqual(counts, { subscriptions: 0, connections: 0, listeners: astroSites.size, timers: 0, pendingTasks: 0 })
    || !Array.isArray(details) || details.length !== astroSites.size
    || !Array.isArray(registrations) || registrations.length !== astroSites.size
    || receipt.scriptSha256 !== astroClientRouterSha256 || !digest(receipt.urlSha256)) return false;
  const binding = moduleDocumentBinding(j, sample, receipt, start, end, false);
  if (!binding || !bodyMatches(binding.events, binding.ns, binding.realm, binding.commit,
    astroClientRouterPath, receipt.urlSha256, astroClientRouterSha256, sample.at)) return false;
  const sites = new Set(), ids = new Set(), targets = new Map();
  for (const [i, entry] of registrations.entries()) {
    if (!Array.isArray(entry) || entry.length !== 6) return false;
    const [kind, id, target, type, line, column] = entry, site = `${type}:${column}`;
    if (kind !== "listeners" || line !== 0 || !Number.isSafeInteger(column) || !astroSites.has(site) || sites.has(site)
      || !positive(id) || !positive(target) || ids.has(id)
      || details[i]?.kind !== kind || !isDeepStrictEqual(details[i].documentTarget, [id, target, type])
      || targets.has(type) && targets.get(type) !== target) return false;
    sites.add(site); ids.add(id); targets.set(type, target);
  }
  return targets.get("window") !== targets.get("document");
}

export function replayAstroActionResources(j, rows, cleanup, actionTimeoutMs) {
  const observers = new Set(), live = new Map(), scopes = new Map(), actions = [];
  for (const [i, row] of rows.entries()) {
    const samples = [[row.resourcesAtDOM, row.astroRuntimeAtDOM], [row.resources, row.astroRuntimeResources]];
    if (!ordered(row.resourcesAtDOM?.at, row.astroRuntimeAtDOM?.observedAt,
      row.resources?.at, row.astroRuntimeResources?.observedAt)) return [];
    const start = row.dispatchStartedAt;
    const end = Math.min(start + actionTimeoutMs, rows[i + 1]?.dispatchStartedAt ?? cleanup.before?.at);
    const doc = one(j.documents.filter((doc) => doc.observer === row.dom?.observer));
    for (const [sample, receipt] of samples) {
      if (!sample || observers.has(sample.observer) || sample.document?.path !== row.action.path
        || !doc || doc.path !== row.action.path || doc.realm !== sample.realm || doc.scope !== sample.scope
        || doc.frame !== receipt?.frame || doc.loader !== receipt?.loader
        || doc.identityObservation?.uniqueId !== receipt?.uniqueId
        || !Array.isArray(sample.scopes) || new Set(sample.scopes.map((s) => s?.scope)).size !== sample.scopes.length
        || !sample.scopes.some((s) => s?.scope === sample.scope && s.connected === true)
        || sample.scopes.some((s) => !text(s?.scope) || s.scope !== sample.scope && (s.connected !== false || !empty(s.owned)))
        || !replayAstroDocumentSample(j, sample, receipt, { start, end })) return [];
      observers.add(sample.observer);
      const key = sample.realm, registrations = receipt.registrations;
      if (live.has(key) && !isDeepStrictEqual(live.get(key), registrations)) return [];
      const inventory = new Set(sample.scopes.map((s) => s.scope));
      if (scopes.has(key) && [...scopes.get(key)].some((scope) => !inventory.has(scope))) return [];
      live.set(key, registrations);
      scopes.set(key, inventory);
    }
    actions.push(row.action.id);
  }
  const last = rows.at(-1), before = cleanup.before;
  if (!last || !before || !text(before.observer) || observers.has(before.observer) || !sameScope(before, last.resources)
    || before.scriptExecutionEnabled !== true || !ordered(last.astroRuntimeResources.observedAt, before.at, cleanup.navigation?.at)
    || ["document", "scopes", "unattributed", "unattributedDetails", "unsupported"].some((key) =>
      !isDeepStrictEqual(before[key], last.resources[key]))) return [];
  return actions;
}

function svelteKitNavigationTimerIndex(receipt) {
  return Array.isArray(receipt?.registrations) ? receipt.registrations.findIndex((tuple) => Array.isArray(tuple)
    && sites.get(`${tuple[0]}:${tuple[3]}:${tuple[4]}:${tuple[5]}:${tuple[7]}`) === "navigation") : -1;
}

const svelteKitSampleState = ({ observer, at, ...state }) => state;
const svelteKitReceiptState = ({ observer, observedAt, ...state }) => state;

export function svelteKitTimerReleaseAt(row, observationMs) {
  const { resourcesAtDOM: first, svelteKitRuntimeAtDOM: firstReceipt, dispatchStartedAt: start,
    resources: before, svelteKitRuntimeResources: receipt } = row;
  if (!first || !firstReceipt || !before || !receipt
    || !Number.isFinite(observationMs) || observationMs <= 0 || svelteKitNavigationTimerIndex(receipt) < 0
    || !ordered(start, start + row.timing?.settledObservedMs, first.at, firstReceipt.observedAt, before.at, receipt.observedAt)
    || first.observer === before.observer
    || !isDeepStrictEqual(svelteKitSampleState(first), svelteKitSampleState(before))
    || !isDeepStrictEqual(svelteKitReceiptState(firstReceipt), svelteKitReceiptState(receipt))) return null;
  return before.at + observationMs;
}

// Capture and replay both require the same checkpoint delta, not merely clean endpoints.
export function svelteKitTimerReleased(j, row, reread, observationMs) {
  const releaseAt = svelteKitTimerReleaseAt(row, observationMs);
  const { sample: after, receipt: afterReceipt } = reread ?? {};
  if (releaseAt === null || !after || !afterReceipt || !Object.hasOwn(reread, "sample")
    || !Object.hasOwn(reread, "receipt") || Object.keys(reread).length !== 2 || !Array.isArray(j.events)) return false;
  const { resourcesAtDOM: first, resources: before, svelteKitRuntimeResources: receipt } = row;
  const timer = svelteKitNavigationTimerIndex(receipt), withoutTimer = (rows) => rows.filter((_, i) => i !== timer);
  return after.observer !== first.observer && after.observer !== before.observer
    && ordered(receipt.observedAt, after.at, afterReceipt.observedAt)
    && after.at >= releaseAt && Array.isArray(before.unattributedDetails) && before.unattributed
    && !j.events.some((e) => e?.event === "Page.navigatedWithinDocument" && e.frame === receipt.frame
      && first.at <= e.receivedAt && e.receivedAt <= afterReceipt.observedAt)
    && isDeepStrictEqual(svelteKitSampleState(after), { ...svelteKitSampleState(before),
      unattributed: { ...before.unattributed, timers: before.unattributed.timers - 1 },
      unattributedDetails: withoutTimer(before.unattributedDetails) })
    && isDeepStrictEqual(svelteKitReceiptState(afterReceipt), { ...svelteKitReceiptState(receipt),
      registrations: withoutTimer(receipt.registrations) });
}

export function replaySvelteKitDocumentSample(j, sample, receipt, { start, end, settled, throughSeal = false }) {
  const counts = sample?.unattributed, active = sample?.unattributedDetails;
  if (typeof settled !== "boolean" || !Array.isArray(active) || !Array.isArray(receipt?.registrations)
    || active.length !== receipt.registrations.length || active.length < 12 || active.length > 14
    || counts?.subscriptions !== 0 || counts?.connections !== 0 || counts?.pendingTasks !== 0 || Object.keys(counts).length !== 5
    || counts.listeners !== active.filter((row) => row?.kind === "listeners").length
    || counts.timers !== active.length - counts.listeners) return false;
  const binding = moduleDocumentBinding(j, sample, receipt, start, end, throughSeal);
  if (!binding) return false;
  const { events, ns, realm, commit } = binding;
  const seen = new Set(), ids = new Set(), targets = new Map(), bodies = new Map(), kinds = [];
  for (const [i, tuple] of receipt.registrations.entries()) {
    if (!Array.isArray(tuple) || tuple.length !== 8) return false;
    const [kind, id, target, type, line, column, url, body] = tuple;
    const detail = active[i], key = `${kind}:${type}:${line}:${column}:${body}`, site = sites.get(key);
    if (!site || seen.has(key) || ids.has(id) || !positive(id) || !positive(target) || !digest(url)
      || settled && site === "navigation" || !Number.isSafeInteger(line) || !Number.isSafeInteger(column)
      || detail?.kind !== kind || detail.documentTarget?.length !== 3
      || [id, target, type].some((v, k) => v !== detail.documentTarget[k])) return false;
    // The listeners on Window and the document element must really share
    // their respective target; the clocks each have their own identity.
    if (kind === "listeners") {
      if (targets.has(type) && targets.get(type) !== target) return false;
      targets.set(type, target);
    }
    if (!bodies.has(body)) {
      if (!bodyMatches(events, ns, realm, commit, paths[body], url, body, sample.at)) return false;
      bodies.set(body, url);
    } else if (bodies.get(body) !== url) return false;
    kinds.push(site); seen.add(key); ids.add(id);
  }
  return kinds.filter((kind) => kind === "router").length === 11 && kinds.includes("version-check")
    && new Set(targets.values()).size === targets.size;
}

// Existing action/retirement, request and DOM checks still run. These are
// only the SvelteKit document registrations, not page-owned resources.
export function replaySvelteKitDocumentResources(e, profile, { actionTimeoutMs, observationMs, maxCleanupMs }, app) {
  const refused = { actions: [], cleanup: false };
  if (app !== "sveltekit" || e?.architecture !== app || profile.js !== true) return refused;
  const j = e.platformLifecycle, b = j?.boundaries, c = e.nativeCleanup, rows = e.steps;
  const identities = new Map(), observers = new Set();
  function checkpoint(sample, receipt, path, start, end, settled, throughSeal = false) {
    if (!sample || observers.has(sample.observer) || sample.document?.path !== path
      || !Array.isArray(sample.scopes) || sample.scopes.some((s) => !text(s?.scope))
      || new Set(sample.scopes.map((s) => s.scope)).size !== sample.scopes.length
      || sample.scopes.filter((s) => s.scope === sample.scope && s.connected === true).length !== 1
      || sample.scopes.some((s) => s.scope !== sample.scope && (s.connected !== false || !empty(s.owned)))
      || !replaySvelteKitDocumentSample(j, sample, receipt, { start, end, settled, throughSeal })) return false;
    observers.add(sample.observer);
    for (const [kind, id, target, type, line, column, , body] of receipt.registrations) {
      // Each navigation can start its own copy of this short timer. The
      // settled checkpoint still requires it to have gone.
      if (sites.get(`${kind}:${type}:${line}:${column}:${body}`) === "navigation") continue;
      const key = JSON.stringify([sample.realm, kind, type, line, column, body]);
      const value = JSON.stringify([id, target]);
      if (identities.has(key) && value !== identities.get(key)) return false;
      identities.set(key, value);
    }
    return true;
  }
  if (j?.contextConfiguration?.svelteKitData !== true || j.observationFailures?.length !== 0
    || !Array.isArray(rows) || !rows.length || rows.length !== profile.steps.length) return refused;
  let lastSettled;
  for (const [i, row] of rows.entries()) {
    const { resourcesAtDOM: first, resources: before, svelteKitRuntimeResources: receipt, dispatchStartedAt: start } = row;
    const end = Math.min(start + actionTimeoutMs, rows[i + 1]?.dispatchStartedAt ?? c?.before?.at);
    const reread = row.svelteKitTimerReread, hasReread = Object.hasOwn(row, "svelteKitTimerReread");
    if (hasReread && (!svelteKitTimerReleased(j, row, reread, observationMs) || reread.receipt.observedAt >= end)) return refused;
    const last = hasReread ? reread.sample : before, lastReceipt = hasReread ? reread.receipt : receipt;
    if (!isDeepStrictEqual(row.action, profile.steps[i]) || !first || !last || !sameScope(first, last) || last.scope !== row.dom?.scope
      || !checkpoint(first, row.svelteKitRuntimeAtDOM, row.action.path, start, before.at, false)
      || hasReread && !checkpoint(before, receipt, row.action.path, first.at, last.at, false)
      || !checkpoint(last, lastReceipt, row.action.path, hasReread ? before.at : first.at, end, true)) return refused;
    lastSettled = last;
  }
  const actions = rows.map((row) => row.action.id), last = rows.at(-1), p = c?.probe, final = c?.svelteKitSettledResources;
  const cleanup = Boolean(p && c.dom && c.navigation?.via === "native-header-link" && c.navigation.path === "/"
    && final && c.after && c.released && c.before && sameScope(c.before, lastSettled)
    && c.before.realm === c.after.realm && c.before.scope !== c.after.scope && sameScope(c.after, c.released) && sameScope(c.after, final)
    && c.retired?.probeAvailable === true && c.retired.scope === c.before.scope && c.retired.connected === false
    && p.kind === "retired-page-event" && p.scope === c.before.scope && c.dom.scope === c.before.scope
    && empty(c.retired.owned) && empty(p.owned) && empty(p.afterResources)
    && digest(p.beforeSha256) && p.beforeSha256 === p.immediateSha256 && p.beforeSha256 === p.afterSha256
    && Array.isArray(p.dispatched) && p.dispatched.length === 0 && p.requests?.length === 0 && p.errors?.length === 0
    && ordered(lastSettled.at, c.before.at, c.navigation.at, c.after.at, c.released.at, p.at, p.afterAt, b.terminalStartedAt, final.at, b.endedAt)
    && p.afterAt - p.at >= observationMs && final.at - b.terminalStartedAt >= observationMs
    && c.released.at - c.navigation.at <= maxCleanupMs
    && checkpoint(c.before, c.svelteKitRuntimeBefore, last.action.path, lastSettled.at, c.navigation.at, true)
    && checkpoint(c.after, c.svelteKitRuntimeAfter, "/", c.navigation.at, c.released.at, false)
    && checkpoint(c.released, c.svelteKitRuntimeReleased, "/", c.after.at, p.at, false)
    && checkpoint(final, c.svelteKitRuntimeSettled, "/", b.terminalStartedAt + observationMs, b.endedAt, true, true)
    && [c.after, c.released, final].every((sample) => sample.scopes.some((s) => s.scope === c.before.scope && s.connected === false && empty(s.owned))));
  return { actions, cleanup };
}

export function hotwireTransientInventory(sample, settled, timers, pendingTasks = 0) {
  const details = sample?.unattributedDetails;
  return Array.isArray(sample?.scopes) && isDeepStrictEqual(sample.scopes, settled.scopes)
    && Array.isArray(details) && details.filter((r) => r?.kind === "timers").length === timers
    && details.filter((r) => r?.kind === "pendingTasks").length === pendingTasks
    && isDeepStrictEqual(sample.unattributed, { ...settled.unattributed, timers, pendingTasks })
    && isDeepStrictEqual(details.filter((r) => r?.kind !== "timers" && r?.kind !== "pendingTasks"), settled.unattributedDetails);
}

export function replayHotwireDocumentResources(e, profile, { actionTimeoutMs, observationMs, maxCleanupMs }, app) {
  const proof = { actions: [], cleanup: false, reason: "Hotwire resource checkpoints unavailable" };
  const j = e?.platformLifecycle, b = j?.boundaries, c = e?.nativeCleanup, rows = e?.steps;
  if (app !== "rails" || e?.architecture !== "hotwire" || profile.js !== true || j?.contextConfiguration?.hotwireHome !== true
    || j.observationFailures?.length !== 0 || !Array.isArray(rows) || !rows.length || rows.length !== profile.steps.length) return proof;
  const realms = new Map(), observers = new Set();
  function checkpoint(sample, receipt, path, framePresent, start, end, throughSeal = false) {
    if (sample?.document?.path !== path || receipt?.observerSha256 !== hotwireObserverSha256 || observers.has(sample.observer)
      || !Array.isArray(sample.scopes) || !sample.scopes.every((s) => text(s?.scope))
      || new Set(sample.scopes.map((s) => s.scope)).size !== sample.scopes.length
      || sample.scopes.filter((s) => s.scope === sample.scope && s.connected === true).length !== 1
      || sample.scopes.some((s) => s.scope !== sample.scope && (s.connected !== false || !empty(s.owned)))
      || path === "/" && !empty(sample.scopes.find((s) => s.scope === sample.scope)?.owned)) return false;
    const binding = moduleDocumentBinding(j, sample, receipt, start, end, throughSeal);
    const set = hotwireRegistrationSet(sample, receipt, framePresent);
    if (!binding || !set) return false;
    observers.add(sample.observer);
    const { events, ns, realm, commit } = binding;
    if (!realms.has(realm.realm)) {
      for (const [body, url] of set.modules) if (!bodyMatches(events, ns, realm, commit, hotwireModulePaths[body], url, body, sample.at)) return false;
      realms.set(realm.realm, { ...set, stable: new Map() });
    }
    const saved = realms.get(realm.realm);
    if (!isDeepStrictEqual(set.targets, saved.targets) || !isDeepStrictEqual(set.modules, saved.modules)) return false;
    for (const [id, identity] of set.ids) {
      if (saved.ids.has(id) && !isDeepStrictEqual(saved.ids.get(id), identity)) return false;
      saved.ids.set(id, identity);
      const [, , , line, column, , role] = identity;
      // Captured/bubbled pairs get new registrations during Turbo navigation.
      const key = role === null ? `startup:${line}:${column}` : [3, 4, 5, 6, 7, 8, 14, 15].includes(role) ? null
        : role >= 18 ? `${sample.scope}:${role}` : `owner:${role}`;
      if (key !== null) {
        if (saved.stable.has(key) && saved.stable.get(key) !== id) return false;
        saved.stable.set(key, id);
      }
    }
    return true;
  }
  const early = (sample, settled, path, start) => sample?.document?.path === path && sameScope(sample, settled)
    && sample.scriptExecutionEnabled === true && sample.unsupported?.length === 0 && text(sample.observer)
    && !observers.has(sample.observer) && ordered(start, sample.at, settled.at)
    && isDeepStrictEqual(sample.hotwireOwnerClaims, settled.hotwireOwnerClaims);
  for (const [i, row] of rows.entries()) {
    const first = row.resourcesAtDOM, last = row.resources, start = row.dispatchStartedAt, path = row.action?.path;
    const end = Math.min(start + actionTimeoutMs, rows[i + 1]?.dispatchStartedAt ?? c?.before?.at);
    const framePresent = row.action?.kind !== "missing", before = row.hotwireRenderBefore;
    if (!isDeepStrictEqual(row.action, profile.steps[i]) || !first || !last || !sameScope(first, last) || last.scope !== row.dom?.scope
      || !checkpoint(first, row.hotwireRuntimeAtDOM, path, framePresent, start, last.at)
      || !checkpoint(last, row.hotwireRuntimeResources, path, framePresent, first.at, end)
      || before !== undefined && !(early(before, first, path, start) && (hotwireRenderFramePending(before) || hotwireProgressPending(before))
        && hotwireTransientInventory(before, first, before.unattributed.timers)))
      return { ...proof, reason: `Hotwire cannot replay action ${i + 1} resource ownership` };
    if (before) observers.add(before.observer);
  }
  const last = rows.at(-1), p = c?.probe, final = c?.hotwireSettledResources, home = c?.hotwireHomeResources;
  const after = c?.after, detached = c?.hotwireDetachedResources;
  proof.actions = rows.map((row) => row.action.id);
  proof.reason = "Hotwire Home cleanup cannot replay its resource ownership";
  if (!(p && c.dom && c.navigation?.via === "native-header-link" && c.navigation.path === "/"
    && final && home && after && c.released && c.before && sameScope(c.before, last.resources)
    && c.before.realm === after.realm && c.before.scope !== after.scope
    && c.retired?.probeAvailable === true && c.retired.scope === c.before.scope && c.retired.connected === false
    && p.kind === "retired-page-event" && p.scope === c.before.scope && c.dom.scope === c.before.scope
    && empty(c.retired.owned) && empty(p.owned) && empty(p.afterResources)
    && digest(p.beforeSha256) && p.beforeSha256 === p.immediateSha256 && p.beforeSha256 === p.afterSha256
    && Array.isArray(p.dispatched) && p.dispatched.length === 0 && p.requests?.length === 0 && p.errors?.length === 0
    && ordered(last.resources.at, c.before.at, c.navigation.at, after.at, c.released.at, p.at, p.afterAt, p.resources?.at,
      home.at, b?.terminalStartedAt, final.at, b?.endedAt)
    && p.afterAt - p.at >= observationMs && final.at - b.terminalStartedAt >= observationMs
    && c.released.at - c.navigation.at <= maxCleanupMs
    && checkpoint(c.before, c.hotwireRuntimeBefore, last.action.path, true, last.resources.at, c.navigation.at)
    && checkpoint(after, c.hotwireRuntimeAfter, "/", false, c.navigation.at, c.released.at)
    && checkpoint(c.released, c.hotwireRuntimeReleased, "/", false, after.at, p.at)
    && checkpoint(p.resources, p.hotwireRuntime, "/", false, p.afterAt, home.at)
    && checkpoint(home, c.hotwireRuntimeHome, "/", false, p.resources.at, b.terminalStartedAt)
    && checkpoint(final, c.hotwireRuntimeSettled, "/", false, b.terminalStartedAt + observationMs, b.endedAt, true)
    && [after, c.released, p.resources, home, final].every((sample) => sameScope(sample, after)
      && sample.scopes.some((s) => s.scope === c.before.scope && s.connected === false && empty(s.owned))))) return proof;
  const possible = detached?.unattributed, knownTimers = hotwireHomeTimers(detached);
  const hidden = c.hotwireRuntimeHidden;
  const tasks = detached?.unattributedDetails?.filter((r) => r.kind === "pendingTasks");
  if (!(early(detached, after, "/", c.navigation.at) && [0, 1].includes(possible?.pendingTasks)
    && tasks?.length === possible.pendingTasks
    && knownTimers && (knownTimers.prefetchReleaseAt === null || knownTimers.prefetchReleaseAt <= after.at)
    && (knownTimers.hidden ? moduleDocumentBinding(j, detached, hidden, c.navigation.at, after.at, false)
      && hotwireHiddenClockRegistration(knownTimers.hidden, hidden, realms.get(detached.realm), detached.unattributedDetails) : hidden === undefined)
    && hotwireTransientInventory(detached, after, knownTimers.count, tasks.length)
    && tasks.every((task) => /\/assets\/turbo\.min-9fd88cd5\.js:5:7238\)?$/.test(task.source?.[1] ?? "")))) return proof;
  return { ...proof, cleanup: true, reason: null };
}


// Independent of whole-document request reconciliation: naming these two
// listeners cannot settle a parser read, another primitive, or a dead realm.
export function replayLeptosDocumentResources(e, profile, { actionTimeoutMs, observationMs, maxCleanupMs }, app) {
  const proof = { actions: [], cleanup: false };
  if (app !== "leptos" || e?.architecture !== "leptos" || profile.js !== true) return proof;
  const j = e.platformLifecycle, c = e.nativeCleanup, b = j?.boundaries, events = j?.events;
  const rows = e.steps, realms = new Map(), samples = new Set();
  const hash = (v) => typeof v === "string" && /^[a-f0-9]{64}$/.test(v);
  const id = (v) => typeof v === "string" && v.length > 0;
  const positive = (n) => Number.isSafeInteger(n) && n > 0;
  const exactly = (both) => both.length === 1 && both[0];
  try {
    need(j?.schema === "native-browser-platform-lifetimes/v2" && j.contextConfiguration?.javaScriptEnabled === true
      && j.coverage?.runtime === true && j.coverage.pageFrames === true && j.coverage.pageNetwork === true
      && j.observationFailures?.length === 0 && Array.isArray(events)
      && ordered(b.startedAt, b.applicationStartedAt, b.terminalStartedAt, b.endedAt, e.requestLedgerEndedAt)
      && b.endedAt - b.terminalStartedAt >= observationMs
      && events.every((r) => ordered(r.receivedAt, b.endedAt)
        && (r.finishedAt === undefined || ordered(r.receivedAt, r.finishedAt, b.endedAt))), "Incomplete Leptos listener observation");
    const observer = exactly(events.filter((v) => v.event === "leptos-window-observer"));
    need(observer?.sha256 === leptosObserverSha256 && ordered(observer.receivedAt, b.startedAt), "Missing Leptos document-start observer");
    const namespace = exactly(events.filter((v) => v.event === "native-network-observer"));
    need(namespace?.namespaceKind === "observer-assigned" && id(namespace.observerSession)
      && id(namespace.targetId) && namespace.targetId === j.target?.target
      && ordered(namespace.receivedAt, b.startedAt), "Missing Leptos body observer namespace");
    const clocks = ["initial", "terminal"].map((phase) => exactly(events.filter((r) =>
      r.event === "native-clock-sample" && r.phase === phase + "-native-clock")));
    const [firstClock, lastClock] = clocks;
    need(clocks.every((r) => r && ordered(r.at) && ordered(r.startedAt, r.receivedAt))
      && ordered(firstClock.at, lastClock.at)
      && ordered(firstClock.receivedAt, b.startedAt, b.terminalStartedAt, lastClock.startedAt, lastClock.receivedAt, b.endedAt)
      && Math.max(...clocks.map((r) => r.at - r.receivedAt / 1000)) <= Math.min(...clocks.map((r) => r.at - r.startedAt / 1000)),
    "Unresolved Leptos native clock");
    const latestOffset = Math.min(...clocks.map((r) => r.at - r.startedAt / 1000));
    function asset(path, type, script, realm, commit, firstSample, start) {
      const match = exactly(events.filter((r) => r.event === "Network.requestWillBeSent" && r.frame === realm.frame && r.loader === realm.loader && r.path === path));
      need(match && match.type === type && match.sameDocumentOrigin === true && match.method === "GET" && match.redirectStatus === null
        && match.urlSha256 === script.urlSha256 && hash(script.urlSha256) && id(match.request)
        && events.filter((r) => r.event === match.event && r.request === match.request).length === 1,
      "Unmatched Leptos bootstrap request");
      const observe = (event) => exactly(events.filter((r) => r.event === event && r.request === match.request));
      const response = observe("Network.responseReceived"), terminal = observe("Network.loadingFinished"), body = observe("native-response-body");
      const stack = observe("Network.requestWillBeSentExtraInfo");
      const headers = stack?.at + response?.timing?.receiveHeadersEnd / 1000;
      need(response?.status === 200 && response.type === type && response.frame === realm.frame && response.loader === realm.loader
        && events.every((r) => r.event !== "Network.loadingFailed" || r.request !== match.request)
        && terminal && stack && stack.at === response.timing?.requestTime
        && ordered(firstClock.at, match.at, stack.at, headers, terminal.at, lastClock.at) && ordered(match.at, response.at)
        // The highest feasible offset gives the earliest possible host dispatch.
        && match.at >= start / 1000 + latestOffset
        && [match, stack, response, terminal].every((r) => ordered(firstClock.at, r.at, Math.min(lastClock.at, r.receivedAt / 1000 + latestOffset)))
        && (type !== "Other" || response.mime === "application/wasm"), "Unproved Leptos bootstrap response");
      need(body && body.originId === nativeOriginId(namespace, match, 0) && body.observerSession === namespace.observerSession
        && body.targetId === namespace.targetId && body.hop === 0 && body.dispatchAt === match.at
        && [body.frame, body.loader, body.method, body.status, body.urlSha256, body.bodySha256].every((v, i) =>
          v === [realm.frame, realm.loader, "GET", 200, script.urlSha256, script.sha256][i])
        && positive(body.bytes) && body.bytes <= 3 * 1024 ** 2
        && ordered(commit.receivedAt, match.receivedAt, response.receivedAt, terminal.receivedAt, body.queuedAt, body.startedAt, body.receivedAt, firstSample.at)
        && body.receivedAt - body.queuedAt <= 1000 && response.receivedAt <= script.parsedAt, "Unmatched Leptos bootstrap body");
    }
    function observeRealm(sample, start, end) {
      const realm = exactly(j.realms.filter((r) => r.realm === sample.realm));
      const boot = exactly(events.filter((r) => r.event === "leptos-window-bootstrap" && r.realm === sample.realm));
      need(realm && boot && ["realm", "context", "uniqueId", "frame", "loader", "observedAt"].every((k) => boot[k] === realm[k])
        && id(realm.uniqueId) && positive(realm.context) && realm.frame === namespace.targetId && id(realm.loader)
        && boot.sample === sample.observer && ordered(start, realm.observedAt, sample.at, boot.startedAt, boot.receivedAt, end)
        && boot.receivedAt - boot.startedAt <= 1000, "Missing Leptos bootstrap in its native realm");
      const commit = exactly(events.filter((r) => r.event === "Page.frameNavigated" && r.frame === realm.frame && r.loader === realm.loader));
      const context = exactly(events.filter((r) => r.event === "Runtime.executionContextCreated" && r.context === realm.context
        && r.uniqueId === realm.uniqueId && r.default === true && r.frame === realm.frame));
      need(commit?.path === sample.document.path && commit.parent === null && context && ordered(start, commit.receivedAt, context.receivedAt, realm.observedAt),
        "Leptos bootstrap lacks a real document commit");
      const [init, glue, wasm] = boot.scripts ?? [];
      need(boot.scripts?.length === 3 && new Set(boot.scripts.map((s) => s.scriptId)).size === 3
        && boot.scripts.every((s) => id(s.scriptId) && s.hasSourceURL === false && ordered(context.receivedAt, s.parsedAt, realm.observedAt))
        && init.scriptLanguage === "JavaScript" && init.isModule === false && init.urlSha256 === null && init.sha256 === observer.sha256
        && glue.scriptLanguage === "JavaScript" && glue.isModule === true && glue.sha256 === leptosBootstrap.glue
        && wasm.scriptLanguage === "WebAssembly" && wasm.isModule === false && wasm.sha256 === leptosBootstrap.wasm, "Unexpected Leptos caller code");
      asset("/pkg/item_page.js", "Script", glue, realm, commit, sample, start);
      asset("/pkg/item_page.wasm", "Other", wasm, realm, commit, sample, start);
      const registrations = events.filter((r) => r.event === "leptos-window-registration" && (r.realm === sample.realm || r.uniqueId === realm.uniqueId));
      need(registrations.length === 2 && registrations[0].target === registrations[1].target
        && registrations[0].registration < registrations[1].registration, "Changed Leptos listener registrations");
      const [a, h, w, x, y, click, popstate, z, enter] = leptosBootstrap.sites;
      const details = registrations.map((r, i) => {
        const type = ["click", "popstate"][i], [top, ...callers] = r.frames ?? [];
        need(r.realm === sample.realm && r.context === realm.context && r.frame === realm.frame && r.uniqueId === realm.uniqueId
          && r.eventType === type && r.capture === false && r.once === false && r.signal === false && positive(r.registration) && positive(r.target)
          && top?.length === 3 && top[0] === init.scriptId && ordered(top[1]) && ordered(top[2])
          && ordered(Math.max(init.parsedAt, glue.parsedAt, wasm.parsedAt), r.receivedAt, realm.observedAt),
        "Unmatched Leptos Window registration");
        const g = glue.scriptId, m = wasm.scriptId;
        same(callers, [[g, 1, a], [g, 1, h], [g, 1, w], [m, 0, x], [m, 0, y], [m, 0, i ? popstate : click], [m, 0, z], [g, 0, enter]],
          "Unmatched Leptos bootstrap call sites");
        return [r.eventType, r.registration, r.target, "window"];
      });
      return { realm, context, details };
    }
    const liveAt = ({ realm, context }, at) => !events.some((r) => context.receivedAt < r.receivedAt && r.receivedAt <= at && (
      r.event === "Runtime.executionContextsCleared"
      || r.event === "Runtime.executionContextDestroyed" && (r.context === realm.context || r.uniqueId === realm.uniqueId)
      || r.event === "Runtime.executionContextCreated" && (r.context === realm.context || r.default && r.frame === realm.frame)
      || ["Page.frameNavigated", "Page.frameDetached"].includes(r.event) && r.frame === realm.frame));
    function checkpoint(sample, path, start, end) {
      need(sample?.scriptExecutionEnabled === true && id(sample.observer) && !samples.has(sample.observer)
        && sample.document?.path === path && ordered(start, sample.at, end) && sample.unsupported?.length === 0
        && sample.scopes?.filter((s) => s.scope === sample.scope && s.connected === true).length === 1
        && sample.scopes.every((s) => s.scope === sample.scope || s.connected === false && empty(s.owned)),
      "Missing or dirty Leptos resource checkpoint");
      samples.add(sample.observer);
      same(sample.unattributed, { subscriptions: 0, connections: 0, listeners: 2, timers: 0, pendingTasks: 0 },
        "Other Leptos resources remain unattributed");
      if (!realms.has(sample.realm)) realms.set(sample.realm, observeRealm(sample, start, end));
      const bound = realms.get(sample.realm);
      need(liveAt(bound, sample.at), "Leptos listener document was replaced");
      same(sample.unattributedDetails.map((r) => r.kind === "listeners" && [r.leptosEvent, ...r.documentTarget]),
        bound.details, "Leptos Window listener identities changed");
    }
    need(Array.isArray(rows) && rows.length === profile.steps.length && rows.length > 0, "Leptos journey incomplete");
    for (const [i, row] of rows.entries()) {
      const start = row.dispatchStartedAt, dom = row.resourcesAtDOM, settled = row.resources;
      const end = Math.min(start + actionTimeoutMs, rows[i + 1]?.dispatchStartedAt ?? c?.before?.at);
      same(row.action, profile.steps[i], "Wrong action in Leptos listener journey");
      need(dom?.scope && sameScope(dom, settled) && dom.scope === row.dom?.scope && row.dom?.url?.path === row.action.path
        && ordered(rows[i - 1]?.resources.at ?? b.applicationStartedAt, start)
        && (i === 0 || rows[i - 1].resources.realm === dom.realm || !realms.has(dom.realm)), "Leptos listener action changed documents without a fresh observation");
      checkpoint(dom, row.action.path, start, end);
      checkpoint(settled, row.action.path, dom.at, end);
    }
    proof.actions = rows.map((r) => r.action.id);
    // Full replacement must pass its existing retirement and landing checks.
    // This only accounts for Window registrations while Home is in the same document.
    const lastRow = rows.at(-1), last = lastRow.resources, probe = c?.probe;
    need(sameScope(last, c?.before) && c?.after?.realm === last.realm && c.after.scope !== last.scope
      && sameScope(c.after, c.released) && sameScope(c.after, probe?.resources) && sameScope(c.after, c.terminalResources)
      && c.navigation?.path === "/" && c.navigation.via === "native-header-link" && c.retired?.scope === last.scope
      && c.retired.connected === false && c.retired.probeAvailable === true && empty(c.retired.owned)
      && c.dom?.scope === last.scope && !c.domError && !c.dom.enhancementUnavailable
      && [c.after, c.released, probe.resources, c.terminalResources].every((s) =>
        s.scopes.some((row) => row.scope === last.scope && row.connected === false && empty(row.owned))
        && s.scopes.some((row) => row.scope === s.scope && empty(row.owned))), "Leptos Home cannot prove same-document retirement");
    const form = lastRow.dom.native?.form, port = form?.enhancement?.port;
    const document = Number.isInteger(port) && port >= 1 && port <= 65535
      ? new URL(lastRow.action.path, `http://127.0.0.1:${port}`).href : null;
    const action = document && leptosCleanupAction(document, c.before.document);
    const parser = exactly(j.documents?.filter((row) => row.observer === lastRow.dom.observer) ?? []);
    const digest = (value) => createHash("sha256").update(value).digest("hex");
    need(action && lastRow.action.kind === "return" && profile.locale === c.before.document.locale
      && form.action === lastRow.action.path && form.method === "POST" && form.leptosAction === "/api/marketplace-alert"
      && parser?.scope === last.scope && parser.realm === last.realm && parser.path === lastRow.action.path
      && ordered(parser.observedAt, c.before.at, c.navigation.at)
      && digest(document) === parser.identityObservation?.documentSha256 && digest(document) === form.enhancement.documentSha256
      && c.leptosBeforeActionSha256 === digest(action) && c.dom.leptosActionSha256 === c.leptosBeforeActionSha256,
    "Leptos retired form action differs from the connected native declaration");
    need(probe.kind === "retired-page-event" && probe.scope === last.scope && empty(probe.owned) && empty(probe.afterResources)
      && hash(probe.beforeSha256) && probe.beforeSha256 === probe.immediateSha256 && probe.beforeSha256 === probe.afterSha256
      && probe.dispatched?.length === 0 && probe.requests?.length === 0 && probe.errors?.length === 0
      && ordered(last.at, c.before.at, c.navigation.at, c.after.at, c.detachedAt, c.released.at, probe.at, probe.afterAt, probe.resources.at,
        b.terminalStartedAt, c.terminalResources.at, lastClock.startedAt, b.endedAt)
      && c.after.at - c.navigation.at <= maxCleanupMs
      && c.terminalResources.at - b.terminalStartedAt >= observationMs
      && probe.afterAt - probe.at >= observationMs, "Unclean Leptos cleanup probe");
    same(probe.windowEvents, ["click", "popstate"], "Leptos Window callbacks were not probed");
    checkpoint(c.before, last.document.path, last.at, c.navigation.at);
    for (const s of [c.after, c.released, probe.resources, c.terminalResources])
      checkpoint(s, "/", c.navigation.at, b.endedAt);
    need(liveAt(realms.get(last.realm), b.endedAt), "Leptos Home document was replaced before the terminal seal");
    proof.cleanup = true;
  } catch { /* Missing or contradictory evidence leaves the resources unattributed. */ }
  return proof;
}

function canceledHomeRequest({ dispatch: d, response: r, terminal: t, body, hop }, old, destroyedAt, start, offsetHigh, landing) {
  const nativeStart = start / 1000 + offsetHigh;
  return old && d.frame === old.frame && d.loader === old.loader && d.type === "Fetch" && d.method === "GET" && d.path === "/"
    && d.urlSha256 === landing.urlSha256 && d.at >= nativeStart && r?.timing?.requestTime >= nativeStart
    && d.sameDocumentOrigin === true && d.initiator?.type === "script" && d.redirectStatus === null && hop === 0 && body === null
    && r?.status === 200 && t?.event === "Network.loadingFailed" && t.errorText === "net::ERR_ABORTED"
    && t.canceled === true && t.blockedReason === null
    && [d, r, t].every((row) => row.at <= row.receivedAt / 1000 + offsetHigh)
    && ordered(start, d.receivedAt, r.receivedAt, t.receivedAt, destroyedAt);
}

// Native (zero-based) call sites of the stable registrations in this exact
// Corten runtime body. A new body is unknown until its own sites are reviewed.
const cortenRuntime = "e9080362053330c70f46e2d88fea3f042bca1b37877ed79efd414d4056d4aeab";
const cortenHoverClock = ([kind, , , target, line, column]) =>
  kind === "timers" && target === "one-shot-clock" && line === 1 && column === 33192;
export function cortenHoverReleaseAt(sample, receipt) {
  if (receipt?.scriptSha256 === cortenRuntime && sample.unattributed.timers === 1
    && receipt.registrations.filter(([kind]) => kind === "timers").length === 1
    && receipt.registrations.some(cortenHoverClock)) return sample.at + 65;
}
const cortenSites = Object.entries({
  document: [2162, 2796, 27106, 33137, 33235, 33296, 39022, 39022],
  window: [40471, 46067, 46097],
  navigation: [35105, 38857],
  "document-element": [13610],
}).flatMap(([target, columns]) => columns.map((column) => JSON.stringify([
  target === "document-element" ? "subscriptions" : "listeners", target, 1, column,
]))).sort();

function verifyCortenLanding(journal, cleanup, { binding, native }, firstAfter = null) {
  const r = cleanup.cortenRuntimeLanding, landing = cleanup.landingResources, terminal = cleanup.terminalResources;
  need(r && Object.keys(r).sort().join(",") === "context,frame,loader,observedAt,observer,realm,registrations,scope,scriptSha256,uniqueId,urlSha256"
    && typeof landing.observer === "string" && landing.observer && typeof terminal.observer === "string" && terminal.observer
    && r.observer === landing.observer && r.observer !== terminal.observer && typeof r.scope === "string" && r.scope && r.scope === landing.scope
    && r.realm === binding.realm && r.context === binding.context && r.uniqueId === binding.uniqueId
    && r.frame === binding.frame && r.loader === binding.loader
    && ordered(landing.at, r.observedAt, journal.boundaries.terminalStartedAt)
    && journal.events.some((row) => row.event === "Target.getTargets" && row.phase === "terminal"
      && row.observedContexts?.some((c) => c.default === true && c.context === r.context && c.uniqueId === r.uniqueId && c.frame === r.frame)),
  "Corten landing registration receipt lacks the live native document binding");
  const scripts = native.filter(({ dispatch }) => dispatch.type === "Script" && dispatch.urlSha256 === r.urlSha256);
  need(r.scriptSha256 === cortenRuntime && scripts.length === 1 && scripts[0].body?.bodySha256 === r.scriptSha256,
  "Corten landing registrations do not bind the measured runtime body");
  need(Array.isArray(r.registrations) && r.registrations.length === cortenSites.length,
    "Corten landing registration set is incomplete or changed");
  const ids = new Set(), targets = new Map();
  const sites = r.registrations.map((row) => {
    need(Array.isArray(row) && row.length === 6, "Malformed Corten landing registration");
    const [kind, registration, target, type, line, column] = row;
    need(Number.isSafeInteger(registration) && registration > 0 && !ids.has(registration)
      && Number.isSafeInteger(target) && target > 0 && (!targets.has(type) || targets.get(type) === target)
      && (targets.has(type) || ![...targets.values()].includes(target)), "Unconfirmed Corten landing registration target");
    ids.add(registration); targets.set(type, target);
    return JSON.stringify([kind, type, line, column]);
  });
  same(sites.sort(), cortenSites, "Corten landing registration sites changed");
  const counts = Object.fromEntries(keys.map((key) => [key, r.registrations.filter(([kind]) => kind === key).length]));
  for (const sample of [landing, terminal, ...(firstAfter && !empty(firstAfter.unattributed) ? [firstAfter] : [])]) {
    need(Array.isArray(sample.unattributedDetails), "Corten landing registration details unavailable");
    same(sample.unattributedDetails.map(({ kind, documentTarget }) => [kind, documentTarget]),
      r.registrations.map(([kind, registration, target, type]) => [kind, [registration, target, type]]),
      "Corten landing registrations changed or have unknown targets");
    same(sample.unattributed, counts, "Live JS landing retains resources or has unknown ownership");
  }
}

function quiet(sample) {
  need(sample?.scriptExecutionEnabled === false && sample.realm && sample.scope && empty(sample.unattributed)
    && Array.isArray(sample.unsupported) && !sample.unsupported.length && Array.isArray(sample.scopes)
    && sample.scopes.length === 1 && sample.scopes[0].scope === sample.scope && sample.scopes[0].connected === true
    && empty(sample.scopes[0].owned), "Missing or nonempty live no-JS resource checkpoint");
}

// Recompute from pre-teardown receipts. No probe or count is supplied for the dead realm.
// This variant is deliberately limited to whole ordinary document journeys with no
// workers or long-lived peers. It is not an alternate path for same-realm cleanup.
export function replayDocumentNavigation(e, profile, { observationMs, maxCleanupMs }) {
  const result = { outcome: "unknown", reason: null, requests: [] };
  try {
    const j = e.platformLifecycle, c = e.nativeCleanup, b = j?.boundaries, rows = e.steps;
    const nuxtLanding = e.architecture === "nuxt", home = "/";
    need(profile.js === false && j?.contextConfiguration?.javaScriptEnabled === false
      && rows?.length === profile.steps.length && rows.length > 0 && c?.outcome === "unsupported", "No complete script-disabled document journey");
    const retired = replacedRealm(c.before, c.after);
    need(retired && c.probe == null && c.dom == null && c.released == null, "Retired same-realm counts/probe cannot be replaced by platform proof");
    same(c.retired, retired, "Cleanup resource retirement differs from observed replacement");
    same(c.failures, [retired.reason], "Other native cleanup failures remain");
    need(c.navigation?.via === "native-header-link" && c.navigation.path === home && sameScope(c.before, rows.at(-1).resources)
      && sameScope(c.after, c.landingResources) && sameScope(c.after, c.terminalResources), "Cleanup not bound to current and replacement scopes");
    for (const sample of [c.before, c.after, c.landingResources, c.terminalResources]) quiet(sample);
    need(ordered(rows.at(-1).resources.at, c.before.at, c.navigation.at, c.after.at, c.landingSettledAt, c.landingResources.at, b?.terminalStartedAt, b?.endedAt,
      c.terminalResources.at, e.requestLedgerEndedAt)
      && c.after.at - c.navigation.at <= maxCleanupMs && b.endedAt - b.terminalStartedAt >= observationMs
      && c.landingResources.at - c.navigation.at <= maxCleanupMs && c.terminalResources.document?.path === home, "Unbounded or wrong native cleanup destination/interval");

    const network = reconcileNativeNetwork(e, true, maxCleanupMs);
    need(network.outcome === "reconciled", network.reasons.join("; "));
    const workers = replayWorkerAbsence(j), peer = replayPeerApplicability(j, workers);
    need(workers.status === "verified" && peer.status === "verified" && peer.applicability === "empty-set",
      `Worker/long-lived peer absence unproved: ${peer.blocked.join("; ")}`);
    const requestClasses = [];
    function phase({ before, after, at, end, path, method, requests, observer, retirement, settled = false }) {
      quiet(after);
      const bindings = j.realms.filter((r) => r.realm === after.realm);
      need(bindings.length === 1, "Replacement resource realm not uniquely bound");
      const binding = bindings[0];
      const documents = j.documents.filter((d) => d.observer === observer && d.realm === after.realm && d.scope === after.scope && d.path === path
        && d.frame === binding.frame && d.loader === binding.loader && d.identityObservation?.uniqueId === binding.uniqueId
        && ordered(at, binding.observedAt, after.at, d.observedAt, d.identityObservation.startedAt, d.identityObservation.finishedAt, b.terminalStartedAt));
      need(documents.length === 1, "Replacement parser observation not bound to its observed scope/document");
      let retiring;
      if (before) {
        const actual = replacedRealm(before, after);
        need(actual, "Same-realm work cannot use the document replacement alternative");
        same(retirement, actual, "Retention summary differs from resource replacement");
        const proof = validatePlatformRetirement(j, { realm: before.realm, retiredAt: at, observationMs });
        retiring = proof.binding;
        need(proof.outcome === "proved" && proof.replacement.binding.realm === after.realm && proof.replacement.commit.path === path
          && ordered(at, proof.replacement.commit.receivedAt, binding.observedAt, after.at), proof.reasons.join("; ") || "Replacement proof does not bind the next observed realm");
      }
      const native = network.requests.filter((r) => r.dispatch.receivedAt >= at && r.dispatch.receivedAt <= end);
      need(native.every((r) => r.dispatch.frame === binding.frame && r.dispatch.loader === binding.loader), "Action contains work from an unrelated loader");
      if (settled) need(native.every((r) => ordered(r.dispatch.receivedAt, r.terminal.receivedAt, r.body?.receivedAt ?? r.terminal.receivedAt, end)),
        "Landing request did not finish before cleanup settled");
      const docs = native.filter((r) => r.classification === "document"), final = docs.at(-1);
      need(final?.dispatch.path === path && docs[0]?.dispatch.method === method && final.terminal.event === "Network.loadingFinished"
        && final.dispatch.urlSha256 === documents[0].identityObservation.documentSha256
        && docs.every((r) => r.dispatch.request === final.dispatch.request)
        && docs.slice(0, -1).every((r) => r.terminal.event === "native-redirect"), "Expected one native document dispatch/redirect chain for this action");
      if (path === home) {
        need(docs.length === 1 && final.response?.status === 200, "Cleanup landing must be one successful HTML document");
        if (usesMarkedReplacementHome(e.architecture))
          need(exactReplacementHome(j, network.requests, retiring, before.document.path, at, final.dispatch),
            "Exact Marketplace cleanup landing not observed");
        if (nuxtLanding) {
          need(!native.some(({ dispatch }) => dispatch.type === "Script"), "Nuxt cleanup Home dispatched a script");
          requireMarkedHomeAtSeal(j, binding, final.dispatch);
        }
      }
      const proven = new Map();
      for (const nativeRequest of native) {
        const key = JSON.stringify(nativeRequest.phaseKey), { classification } = nativeRequest;
        const entry = proven.get(key) ?? { classification, count: 0 };
        need(entry.classification === classification && classification, "Ambiguous native request classification");
        entry.count++; proven.set(key, entry);
      }
      for (const request of requests) {
        const match = proven.get(JSON.stringify(semanticRequestKey(request)));
        need(match?.count > 0, "Action request has no matching native receipt in its phase");
        need(request.transport === (match.classification === "document" ? "document" : "fetch")
          && (match.classification === "document" || request.method === "GET" && request.input === null && request.components?.length === 0),
        "Native parser request carries application transport");
        if (match.classification === "parser-asset") need(request.status >= 200 && request.status < 300, "Parser asset failed");
        if (match.classification === "intentionally-disabled-preload")
          need(request.failure === "csp" && request.status === null && !request.completed, "Disabled preload lacks its native failure");
        match.count--; requestClasses.push({ request: request.id, classification: match.classification });
      }
      need([...proven.values()].every((entry) => entry.count === 0), "Action dropped a native request or error");
    }
    for (const [i, row] of rows.entries()) {
      same(row.action, profile.steps[i], "Wrong action in native document journey");
      const before = i ? rows[i - 1].resources : null;
      need(row.dom?.scope === row.resources?.scope && row.dom.url?.path === row.action.path && sameScope(row.resourcesAtDOM, row.resources)
        && ordered(before?.at ?? b.applicationStartedAt, row.dispatchStartedAt, row.resourcesAtDOM.at, row.resources.at, c.before.at), "Action DOM/realm/dispatch observations do not bind");
      quiet(row.resourcesAtDOM);
      phase({ before, after: row.resources, at: row.dispatchStartedAt, end: row.resources.at, path: row.action.path,
        method: row.action.input ? "POST" : "GET", requests: row.requests, observer: row.dom.observer, retirement: row.retired });
    }
    phase({ before: c.before, after: c.after, at: c.navigation.at, end: c.landingSettledAt, path: home, method: "GET",
      requests: c.requests, observer: c.landingResources.observer, retirement: c.retired, settled: true });
    need(requestClasses.length === network.requests.length, "Unassigned native requests outside actions/cleanup");
    const assigned = reconcileRequests(e, { outcome: "proved", requests: requestClasses });
    need(assigned.outcome === "reconciled", assigned.reasons.join("; "));
    const upstream = reconcileUpstream(e.upstreamLedger, { source: profile.source, actions: profile.steps.map((s) => s.id), steps: rows, observationMs });
    need(upstream.outcome === "reconciled", upstream.reasons.join("; "));
    need(ordered(b.endedAt, e.upstreamLedger.terminal.startedAt, e.upstreamLedger.terminal.finishedAt, e.requestLedgerEndedAt),
      "Final upstream observation does not cover native retirement");
    result.outcome = "proved"; result.requests = requestClasses;
  } catch (error) { result.reason = error.message; }
  return result;
}

// Only the registrations already observed on the initial document may follow
// its destruction proof. A Marketplace scope change is a different retirement.
function initialDocumentResources(rows, actions) {
  const initial = rows[0].resources, first = rows[0];
  if (!initial?.realm || !initial.scope || first.action.kind !== "initial" || first.dom?.scope !== initial.scope) return;
  const replaced = rows.findIndex((row) => row.resources?.realm !== initial.realm);
  if (replaced < 1 || !actions.includes(rows[replaced].action.id)
    || rows.slice(replaced).some((row) => [row.resources, row.resourcesAtDOM].some((sample) => sample?.realm === initial.realm))) return;
  const prefix = rows.slice(0, replaced);
  if (prefix.some((row) => row.retired)) return;
  return documentResources(prefix);
}

function documentResources(rows, architecture = null, finalSample, observers = new Set()) {
  const first = rows[0], initial = first.resources;
  const samples = rows.flatMap((row) => [row.resourcesAtDOM, row.resources]);
  if (finalSample) samples.push(finalSample);
  const exact = architecture !== null;
  const kinds = exact ? ["document", "window"] : ["document", "window", "navigation", "document-element", "connected-element"];
  if (architecture === "react-router" || architecture === "next-pages") kinds.push("connected-element");
  const positiveId = (n) => Number.isSafeInteger(n) && n > 0;
  const targets = new Map();
  let active, previousAt = first.dispatchStartedAt;
  for (const sample of samples) {
    const counts = sample?.unattributed, details = sample?.unattributedDetails;
    if (!sameScope(sample, initial) || sample.scriptExecutionEnabled !== true || !sample.observer || observers.has(sample.observer)
      || exact && typeof sample.observer !== "string"
      || !ordered(previousAt, sample.at) || sample.document?.path !== first.action.path || !isDeepStrictEqual(sample.document, initial.document)
      || sample.unsupported?.length !== 0 || sample.scopes?.length !== 1
      || sample.scopes[0].scope !== initial.scope || sample.scopes[0].connected !== true
      || !counts || Object.keys(counts).length !== keys.length || keys.some((k) => !Number.isSafeInteger(counts[k]) || counts[k] < 0)
      || counts.timers || counts.pendingTasks || counts.connections || !Array.isArray(details)
      || details.length !== counts.listeners + counts.subscriptions) return;
    previousAt = sample.at;
    observers.add(sample.observer);
    const registrations = new Map();
    let listeners = 0;
    for (const detail of details) {
      if (!Array.isArray(detail?.documentTarget) || detail.documentTarget.length !== 3) return;
      const [registration, target, type] = detail.documentTarget;
      if (!positiveId(registration) || !positiveId(target) || registrations.has(registration)
        || exact && (!Array.isArray(detail.source) || !detail.source.length
          || detail.source.some((source) => typeof source !== "string" || !source))
        || !kinds.includes(type) || (detail.kind !== "listeners" && !(detail.kind === "subscriptions" && type === "document-element"))
        || (targets.has(target) && targets.get(target) !== type)) return;
      if (type !== "connected-element" && !targets.has(target) && [...targets.values()].includes(type)) return;
      targets.set(target, type);
      const identity = exact ? [detail.kind, target, type, detail.source] : [detail.kind, target, type];
      if (active && !isDeepStrictEqual(active.get(registration), identity)) return;
      registrations.set(registration, identity);
      if (detail.kind === "listeners") listeners++;
    }
    if (listeners !== counts.listeners || exact && active && active.size !== registrations.size) return;
    active = registrations;
  }
  const accepted = rows.filter((row) => exact || !empty(row.resources.unattributed)).map((row) => row.action.id);
  if (accepted.length) return accepted;
}

// These adapters use independent Documents for item reads.
// A segment is bounded by proved replacement (or native entry) and by exact
// destruction, not by dropping a Marketplace scope or losing its references.
export function replacementDocumentResources(rows, actions, cleanup, architecture) {
  if (!usesReplacementDocumentResources(architecture) || rows[0]?.action.kind !== "initial" || !cleanup?.before) return;
  const seen = new Set(), observers = new Set(), covered = [];
  for (let start = 0; start < rows.length;) {
    const first = rows[start], realm = first.resources?.realm;
    if (!realm || seen.has(realm) || start && !actions.includes(first.action.id)) return;
    seen.add(realm);
    let end = start + 1;
    while (end < rows.length && rows[end].resources?.realm === realm) end++;
    const next = rows[end], segment = rows.slice(start, end);
    if (next && !actions.includes(next.action.id) || segment.slice(1).some((row) => row.retired)
      || segment.some((row) => row.dom?.scope !== first.resources.scope
        || !ordered(row.dispatchStartedAt, row.resourcesAtDOM?.at, row.resources?.at))) return;
    // Require identical registrations at both action samples and again just
    // before Home. For intermediate Documents the last action is the final sample.
    const checked = documentResources(segment, architecture, next ? undefined : cleanup.before, observers);
    if (!checked) return;
    covered.push(...checked);
    start = end;
  }
  for (const sample of [cleanup.after, cleanup.landingResources, cleanup.terminalResources]) {
    if (typeof sample?.observer !== "string" || !sample.observer || observers.has(sample.observer)
      || !Array.isArray(sample.unattributedDetails) || sample.unattributedDetails.length) return;
    observers.add(sample.observer);
  }
  return covered;
}

// Each snapshot must agree with a CDP runtime call site on its exact live
// document. A same-document Marketplace replacement is still checked for
// resources on the retired root; this accounts only for the global ledger.
export function replayCortenActionResources(journal, cleanup, rows, network, actions, actionTimeoutMs) {
  if (rows.every((row) => !row.cortenRuntimeAtDOM && !row.cortenRuntimeResources)) return;
  const observers = new Set(), seenRealms = new Set();
  const positive = (n) => Number.isSafeInteger(n) && n > 0;
  const details = (sample) => sample.unattributedDetails?.map(({ kind, documentTarget }) => [kind, documentTarget]);
  let realm, staticRows, live, past, timeouts, targetKinds, historyIds, observedScopes;
  const scopesAreClean = (sample) => {
    const current = new Set();
    if (!Array.isArray(sample.scopes)) return false;
    for (const { scope, connected, owned } of sample.scopes) {
      if (typeof scope !== "string" || !scope || current.has(scope)
        || (scope === sample.scope ? connected !== true : connected !== false || !empty(owned))) return false;
      current.add(scope);
    }
    if (!current.has(sample.scope) || [...observedScopes].some((scope) => !current.has(scope))) return false;
    observedScopes = current;
    return true;
  };
  try {
    for (const [i, row] of rows.entries()) {
      const dom = row.resourcesAtDOM, settled = row.resources, next = rows[i + 1]?.dispatchStartedAt ?? cleanup.before.at;
      const a = row.cortenRuntimeAtDOM, b = row.cortenRuntimeResources;
      const newRealm = realm !== settled.realm;
      if (newRealm) {
        need(!seenRealms.has(settled.realm) && (i === 0 || actions.includes(row.action.id)), "Unproved Corten document change");
        realm = settled.realm; seenRealms.add(realm); staticRows = null;
        live = new Map(); past = new Set(); timeouts = new Set(); targetKinds = new Map(); historyIds = new Map();
        observedScopes = new Set();
      }
      const bindings = journal.realms.filter((r) => r.realm === realm);
      const [binding] = bindings;
      const docs = journal.documents.filter((d) => d.observer === row.dom?.observer);
      const [doc] = docs;
      need(bindings.length === 1 && docs.length === 1 && doc.realm === realm && doc.scope === settled.scope
        && doc.frame === binding.frame && doc.loader === binding.loader && doc.identityObservation?.uniqueId === binding.uniqueId
        && doc.path === row.action.path && sameScope(dom, settled)
        && dom.document?.path === doc.path && isDeepStrictEqual(dom.document, settled.document)
        && settled.at - row.dispatchStartedAt <= actionTimeoutMs
        && ordered(row.dispatchStartedAt, dom.at, settled.at, doc.observedAt, doc.identityObservation.startedAt,
          doc.identityObservation.finishedAt, journal.boundaries.terminalStartedAt), "Unmatched Corten action document");
      const scripts = network.filter(({ dispatch: d }) => d.type === "Script" && d.frame === binding.frame
        && d.loader === binding.loader && d.urlSha256 === a?.urlSha256);
      need(scripts.length === 1 && scripts[0].dispatch.sameDocumentOrigin === true && scripts[0].terminal.event === "Network.loadingFinished"
        && scripts[0].response?.status === 200 && scripts[0].body?.bodySha256 === cortenRuntime
        && ordered(scripts[0].body.receivedAt, dom.at), "Unmatched Corten runtime response");
      let domHistory;
      for (const [sample, receipt, atDOM] of [[dom, a, true], [settled, b, false]]) {
        need(receipt && Object.keys(receipt).sort().join(",") === "context,frame,loader,observedAt,observer,realm,registrations,scope,scriptSha256,uniqueId,urlSha256"
          && receipt.scriptSha256 === cortenRuntime && receipt.urlSha256 === a.urlSha256
          && ["frame", "loader", "context", "uniqueId", "realm"].every((key) => receipt[key] === binding[key])
          && receipt.scope === sample.scope && receipt.observer === sample.observer && typeof sample.observer === "string"
          && sample.observer && !observers.has(sample.observer) && sample.scriptExecutionEnabled === true
          && ordered(binding.observedAt, sample.at, receipt.observedAt, next)
          && sample.unsupported?.length === 0 && scopesAreClean(sample), "Unmatched Corten resource sample");
        observers.add(sample.observer);
        need(Array.isArray(receipt.registrations) && receipt.registrations.length <= cortenSites.length + 12, "Invalid Corten registration list");
        const ids = new Set(), fixed = [], history = new Map(), historyTargets = new Set();
        let timer = 0;
        for (const entry of receipt.registrations) {
          need(Array.isArray(entry) && entry.length === 6, "Malformed Corten action registration");
          const [kind, id, target, type, line, column] = entry;
          need(positive(id) && positive(target) && !ids.has(id)
            && (!targetKinds.has(target) || targetKinds.get(target) === type), "Reused Corten registration identity");
          ids.add(id); targetKinds.set(target, type);
          if (type === "history-entry") {
            need(kind === "listeners" && line === 1 && column === 19889 && !historyTargets.has(target)
              && (!historyIds.has(target) || historyIds.get(target) === id), "Unmatched Corten history listener");
            historyTargets.add(target); history.set(id, target); historyIds.set(target, id);
          } else if (type === "one-shot-clock") {
            need(atDOM && !newRealm && cortenHoverClock(entry) && ++timer === 1
              && !past.has(id) && !timeouts.has(target), "Unmatched or retained Corten hover timer");
            past.add(id); timeouts.add(target);
          } else fixed.push(entry);
        }
        if (!staticRows) {
          const types = new Map();
          for (const [, , target, type] of fixed) {
            need(types.has(type) ? types.get(type) === target : ![...types.values()].includes(target), "Unmatched Corten document target");
            types.set(type, target);
          }
          same(fixed.map(([k, , , t, l, c]) => JSON.stringify([k, t, l, c])).sort(), cortenSites, "Corten action runtime sites changed");
          staticRows = fixed;
          for (const [, id] of fixed) past.add(id);
        } else same(fixed, staticRows, "Corten document registration changed inside a realm");
        if (atDOM) {
          for (const [id, target] of history) {
            need(past.has(id) ? live.get(id) === target : !newRealm, "Unmatched Corten live history identity");
            past.add(id);
          }
          domHistory = history;
        } else { same(history, domHistory, "Corten history changed between checkpoints"); live = history; }
        same(sample.unattributed, { subscriptions: 1, connections: 0, listeners: 13 + history.size, timers: timer, pendingTasks: 0 },
          "Other unattributed Corten resources remain");
        same(details(sample), receipt.registrations.map(([k, i, t, v]) => [k, [i, t, v]]), "Corten action registration details differ");
      }
    }
    const last = rows.at(-1).resources, before = cleanup.before;
    need(sameScope(last, before) && isDeepStrictEqual(last.document, before.document) && before.scriptExecutionEnabled === true
      && typeof before.observer === "string" && before.observer && !observers.has(before.observer)
      && ordered(last.at, before.at, cleanup.navigation.at) && before.unsupported?.length === 0 && scopesAreClean(before), "Unmatched Corten pre-cleanup resources");
    same(before.unattributed, last.unattributed, "Corten resources changed before cleanup");
    same(details(before), details(last), "Corten registrations changed before cleanup");
    return rows.map((row) => row.action.id);
  } catch { /* Missing or mismatched coverage is not a resource proof. */ }
}

// JS actions may replace only a root or may replace the whole document. Do not
// classify their requests with the no-JS rules or claim zeros for dead realms.
export function replayJSReplacement(e, profile, { observationMs, maxCleanupMs, actionTimeoutMs },
  { observedCleanupFailure = false, lateHome = null, observedLandingCancellation = false } = {}) {
  const unavailable = { outcome: "unknown", reason: null, actions: [], cleanup: false };
  try {
    const j = e.platformLifecycle, b = j?.boundaries, c = e.nativeCleanup, rows = e.steps;
    const nuxtLanding = e.architecture === "nuxt", nextLanding = e.architecture === "next-pages", home = "/";
    need(profile.js === true && j?.contextConfiguration?.javaScriptEnabled === true && rows?.length === profile.steps.length
      && rows.length > 0, "No complete JS journey with native context configuration");
    need(ordered(b.applicationStartedAt, b.terminalStartedAt, b.endedAt, e.requestLedgerEndedAt)
      && b.endedAt - b.terminalStartedAt >= observationMs, "JS replacement native observation is unbounded");
    const network = lateHome?.network ?? reconcileNativeNetwork(e, false, maxCleanupMs);
    need(network.outcome === "reconciled", network.reasons.join("; "));
    const workers = lateHome?.workers ?? replayWorkerAbsence(j), peer = lateHome?.peer ?? replayPeerApplicability(j, workers, network);
    need(workers.status === "verified" && peer.status === "verified" && peer.applicability === "empty-set",
      `JS replacement worker/long-lived peer absence unproved: ${peer.blocked.join("; ")}`);
    let landingCancellation;
    function replacement({ before, after, observer, retirement, at, end, path, method, requests, statuses, landing = false, cortenLanding = false }) {
      const actual = replacedRealm(before, after);
      need(actual && before.scriptExecutionEnabled === true && after.scriptExecutionEnabled === true, "JS replacement is not a new default realm");
      same(retirement, actual, "JS replacement reports unavailable old scope observations inconsistently");
      const proof = validatePlatformRetirement(lateHome?.retirementJournal ?? j, { realm: before.realm, retiredAt: at, observationMs });
      const binding = proof.replacement?.binding, commit = proof.replacement?.commit;
      need(proof.outcome === "proved" && binding?.realm === after.realm && after.document?.path === path && commit?.path === path
        && ordered(before.at, at, proof.destruction?.receivedAt, commit.receivedAt, binding.observedAt, after.at, end, b.terminalStartedAt),
      proof.reasons.join("; ") || "JS replacement realm and destination do not bind to the action");
      const documents = j.documents.filter((d) => d.observer === observer && d.realm === after.realm && d.scope === after.scope
        && d.frame === binding.frame && d.loader === binding.loader && d.path === path && d.identityObservation?.uniqueId === binding.uniqueId
        && ordered(after.at, d.observedAt, d.identityObservation.startedAt, d.identityObservation.finishedAt, b.terminalStartedAt));
      need(documents.length === 1, "JS replacement lacks the uniquely bound live document observation");
      const native = network.requests.filter((r) => r.dispatch.receivedAt >= at && r.dispatch.receivedAt <= end);
      const docs = native.filter((r) => r.dispatch.type === "Document"), final = docs.at(-1);
      need(final?.dispatch.path === path && final.dispatch.urlSha256 === documents[0].identityObservation.documentSha256
        && docs[0]?.dispatch.method === method && final.terminal.event === "Network.loadingFinished"
        && statuses.includes(final.response?.status) && docs.every((r) => r.dispatch.request === final.dispatch.request)
        && docs.slice(0, -1).every((r) => r.terminal.event === "native-redirect"), "JS replacement requires one observed document chain to the action destination");
      if (landing && usesMarkedReplacementHome(e.architecture))
        need(docs.length === 1 && exactReplacementHome(j, network.requests, proof.binding, before.document.path, at, final.dispatch),
          "Exact Marketplace cleanup landing not observed");
      let canceled;
      if (observedLandingCancellation && cortenLanding && !lateHome) {
        // The already reconciled network supplies exactly one sample at each
        // end; require one offset that also proves the dispatch followed the click.
        const clocks = j.events.filter((r) => r.event === "native-clock-sample"
          && ["initial-native-clock", "terminal-native-clock"].includes(r.phase));
        const offsetHigh = Math.min(...clocks.map((r) => r.at - r.startedAt / 1000));
        const offsetLow = Math.max(...clocks.map((r) => r.at - r.receivedAt / 1000));
        need(clocks.length === 2 && offsetLow <= offsetHigh, "Retired Corten Home cancellation lacks a common native clock");
        const candidates = native.filter((r) =>
          canceledHomeRequest(r, proof.binding, proof.destruction.receivedAt, at, offsetHigh, final.dispatch));
        need(candidates.length === 1, "One exact retired Corten Home cancellation is required");
        [canceled] = candidates;
        const semantic = requests.filter((r) => isDeepStrictEqual(semanticRequestKey(r), canceled.phaseKey));
        need(semantic.length === 1 && typeof semantic[0].id === "string" && semantic[0].id,
          "Retired Corten Home cancellation lacks a unique cleanup request");
        landingCancellation = semantic[0].id;
      }
      const current = native.filter((r) => r !== canceled);
      need(current.every((r) => r.dispatch.frame === binding.frame && r.dispatch.loader === binding.loader
        && ordered(r.dispatch.receivedAt, r.terminal.receivedAt, r.body?.receivedAt ?? r.terminal.receivedAt, end)),
      "JS replacement work has unrelated ownership or did not finish within the boundary");
      same(native.map((r) => JSON.stringify(r.phaseKey)).sort(), requests.map((r) => JSON.stringify(semanticRequestKey(r))).sort(),
        "JS replacement native and semantic request assignments differ");
      if (landing) need(docs.length === 1 && current.every((r) => r === final || ["Script", "Stylesheet", "Image"].includes(r.dispatch.type)
        && r.dispatch.method === "GET" && r.dispatch.sameDocumentOrigin === true && r.dispatch.initiator?.type === "parser"
        && r.dispatch.initiator.urlSha256 === final.dispatch.urlSha256 && r.response?.status >= 200 && r.response.status < 300),
      "JS landing has work other than the successful document and its ordinary parser assets");
      return { binding, native: current, document: final.dispatch };
    }
    const actions = [];
    for (const [i, row] of rows.entries()) {
      same(row.action, profile.steps[i], "Wrong action in JS replacement journey");
      const before = rows[i - 1]?.resources, after = row.resources;
      const mandatory = ["reset", "missing", "return"].includes(row.action.kind);
      if (e.architecture === "astro" && astroEnhancedAction(row.action.kind))
        need(before?.realm && before.realm === after?.realm, "Astro enhanced action replaced its document");
      if (!before?.realm || !after?.realm || before.realm === after.realm) {
        need(!mandatory && row.retired?.owned !== null, "Expected document replacement or same-document resource counts unavailable");
        continue;
      }
      const at = row.dispatchStartedAt;
      same(row.platformRetirement, { realm: before.realm, retiredAt: at }, "JS action retirement does not bind its dispatch and old realm");
      need(row.dom?.scope === after.scope && sameScope(row.resourcesAtDOM, after) && row.dom.url?.path === row.action.path
        && ordered(at, row.resourcesAtDOM.at, after.at) && after.at - at <= actionTimeoutMs, "JS replacement action DOM/resource window differs");
      replacement({ before, after, observer: row.dom.observer, retirement: row.retired, at, end: after.at, path: row.action.path,
        method: row.action.input ? "POST" : "GET", requests: row.requests,
        statuses: row.action.kind === "missing" ? [404] : ["invalid-email", "invalid-price"].includes(row.action.kind) ? [200, 400, 422] : [200] });
      actions.push(row.action.id);
    }
    const cleanup = c?.outcome === "unsupported" && Boolean(replacedRealm(c.before, c.after));
    if (cleanup) {
      need(c.navigation?.via === "native-header-link" && c.navigation.path === home && sameScope(c.before, rows.at(-1).resources)
        && sameScope(c.after, c.landingResources) && sameScope(c.after, c.terminalResources)
        && c.probe == null && c.dom == null && c.released == null, "JS cleanup not bound to live landing and unavailable old realm");
      same(c.failures, [c.retired?.reason], "Other JS native cleanup failures remain");
      need(ordered(rows.at(-1).resources.at, c.before.at, c.navigation.at, c.after.at, c.landingSettledAt, c.landingResources.at, b.terminalStartedAt,
        b.endedAt, c.terminalResources.at, e.requestLedgerEndedAt) && c.landingResources.at - c.navigation.at <= maxCleanupMs,
      "JS cleanup landing/terminal observation is unbounded");
      need(lateHome || network.requests.every((r) => r.dispatch.receivedAt <= c.landingSettledAt),
        "Native request dispatched after JS cleanup landing settled");
      const cortenLanding = e.architecture === "corten" && Object.hasOwn(c, "cortenRuntimeLanding");
      const astroLanding = e.architecture === "astro";
      const firstAfter = astroLanding || usesMarkedReplacementHome(e.architecture)
        || observedLandingCancellation || lateHome ? c.after : null;
      if (firstAfter) {
        const otherCheckpoints = [e.resourceBaseline, ...rows.flatMap((row) => [row.dom, row.document, row.resourcesAtDOM, row.resources]),
          ...readbackEntries(e).map(([sample]) => sample), c.before, c.landingResources, c.terminalResources, ...(j.documents ?? [])];
        need(typeof firstAfter.observer === "string" && firstAfter.observer
          && !otherCheckpoints.some((sample) => sample?.observer === firstAfter.observer),
        "JS cleanup lacks a distinct first live resource checkpoint");
        if (empty(firstAfter.unattributed))
          same(firstAfter.unattributedDetails, [], "First live JS landing has contradictory registration details");
      }
      for (const s of [c.landingResources, c.terminalResources, ...(firstAfter ? [firstAfter] : [])])
        need(s.scriptExecutionEnabled === true && s.document?.path === home && (cortenLanding || empty(s.unattributed)) && s.unsupported?.length === 0
          && (!(astroLanding || nuxtLanding) || isDeepStrictEqual(s.unattributedDetails, []))
          && s.scopes?.length === 1 && s.scopes[0].scope === s.scope && s.scopes[0].connected === true && empty(s.scopes[0].owned),
        "Live JS landing retains resources or has unknown ownership");
      const landing = replacement({ before: c.before, after: c.after, observer: c.landingResources.observer, retirement: c.retired,
        at: c.navigation.at, end: c.landingSettledAt, path: home, method: "GET", requests: c.requests, statuses: [200], landing: true, cortenLanding });
      if (astroLanding) need(!landing.native.some(({ dispatch: r }) => r.type === "Script" && /^\/_astro\/ClientRouter\.astro_/.test(r.path)),
        "Astro Home loaded ClientRouter");
      if (nuxtLanding || nextLanding) {
        const name = nuxtLanding ? "Nuxt" : "Next";
        need(!landing.native.some(({ dispatch }) => dispatch.type === "Script"), `${name} cleanup Home dispatched a script`);
        requireMarkedHomeAtSeal(j, landing.binding, landing.document, e.architecture);
      }
      if (cortenLanding) verifyCortenLanding(j, c, landing, firstAfter);
    } else need(!nuxtLanding && (c?.outcome === "observed" || observedCleanupFailure && c?.outcome === "failed"),
      "JS cleanup lacks a live same-document probe or a proved replacement");
    need(actions.length > 0 || cleanup, "No JS document replacement observed");
    const proof = { outcome: "proved", reason: null, actions, cleanup };
    need(!observedLandingCancellation || landingCancellation, "Retired Corten Home cancellation unproved");
    const assigned = reconcileRequests(e, null, proof, lateHome?.rows, landingCancellation);
    need(assigned.outcome === "reconciled", assigned.reasons.join("; "));
    const upstream = reconcileUpstream(e.upstreamLedger, { source: profile.source, actions: profile.steps.map((s) => s.id), steps: rows, observationMs });
    need(upstream.outcome === "reconciled", upstream.reasons.join("; "));
    need(ordered(b.endedAt, e.upstreamLedger.terminal.startedAt, e.upstreamLedger.terminal.finishedAt, e.requestLedgerEndedAt),
      "Final upstream observation does not cover JS replacement");
    const requiresDocumentResources = usesReplacementDocumentResources(e.architecture);
    const initial = requiresDocumentResources || e.architecture === "astro" || nuxtLanding ? null : initialDocumentResources(rows, actions);
    if (initial) proof.initialDocumentResources = initial;
    if (cleanup && requiresDocumentResources) {
      const covered = replacementDocumentResources(rows, actions, c, e.architecture);
      if (covered) proof.replacementDocumentResources = covered;
    }
    if (cleanup && e.architecture === "corten" && c.cortenRuntimeLanding) {
      const covered = replayCortenActionResources(j, c, rows, network.requests, actions, actionTimeoutMs);
      if (covered) proof.cortenDocumentResources = covered;
    }
    if (cleanup && e.architecture === "astro" && profile.js === true && rows.some((row) => row.astroRuntimeResources)) {
      const covered = replayAstroActionResources(j, rows, c, actionTimeoutMs);
      if (covered.length) proof.astroDocumentResources = covered;
    }
    if (cleanup && nuxtLanding && j.contextConfiguration.replacementHome === true) {
      const covered = nuxtActionResources(j, rows, c, actions, actionTimeoutMs);
      if (covered) proof.nuxtDocumentResources = covered;
    }
    if (landingCancellation) proof.landingCancellation = landingCancellation;
    return proof;
  } catch (error) { return { ...unavailable, reason: error.message }; }
}

export const cleanupObserved = (e) => e.nativeCleanup?.outcome === "observed" || e.documentNavigationProof?.outcome === "proved"
  || e.jsDocumentNavigationProof?.outcome === "proved" && e.jsDocumentNavigationProof.cleanup;
