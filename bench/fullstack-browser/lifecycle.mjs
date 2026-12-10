import { performance } from "node:perf_hooks";
import { createHash } from "node:crypto";
import { isDeepStrictEqual } from "node:util";
import { intentionalDisabledPreload, isScriptPreload } from "../catalog/check.mjs";
import { nativeOriginId, responseDateHash } from "./cancellations.mjs";
import { astroClientRouterPath, leptosAssetScript, leptosWasmInitiator, replacementHomeURL, svelteKitDataType } from "./navigation.mjs";

function address(value) {
  try { const url = new URL(value); return { scheme: url.protocol, path: ["http:", "https:", "ws:", "wss:"].includes(url.protocol) ? url.pathname : null }; }
  catch { return { scheme: null, path: null }; }
}
const loopbackHTTP = (url) => url?.protocol === "http:" && url.hostname === "127.0.0.1" && !url.username && !url.password;
const targetInfo = (t) => ({ target: t.targetId, context: t.browserContextId ?? null, type: t.type,
  opener: t.openerId ?? null, openerFrame: t.openerFrameId ?? null, ...address(t.url),
  ...(t.type === "browser_ui" && t.url === "chrome://omnibox-popup.top-chrome/" && t.canAccessOpener === false
    && t.attached === false && t.openerId === undefined && t.openerFrameId === undefined ? { startupOmnibox: true } : {}) });

export function unfilteredTargetDiscovery(events, initial) {
  const rows = events.filter((e) => e.event === "Target.setDiscoverTargets"), [ack] = rows;
  if (rows.length !== 1 || !isDeepStrictEqual(ack.params, { discover: true }) || !isDeepStrictEqual(ack.result, {})
    || !Number.isFinite(ack.startedAt) || !Number.isFinite(ack.receivedAt) || !Number.isFinite(initial?.startedAt)
    || !(0 <= ack.startedAt && ack.startedAt <= ack.receivedAt && ack.receivedAt <= initial.startedAt)
    || events.indexOf(ack) >= events.indexOf(initial)) return null;
  return ack;
}

const browserPolicyTimeoutMs = 1000;
function backForwardCacheDisabled(argv) {
  const delimiter = argv.indexOf("--", 1);
  const switches = argv.slice(1, delimiter === -1 ? undefined : delimiter);
  return switches.includes("--disable-back-forward-cache") && !switches.some((arg) => {
    const [, name, value] = /^(?:--?|\/)([^=]+)(?:=(.*))?$/.exec(arg) ?? [];
    return name?.toLowerCase() === "enable-back-forward-cache" || name?.toLowerCase() === "enable-features"
      && value?.split(",").some((feature) => /^\*?BackForwardCache(?:$|[<:])/.test(feature.trim()));
  });
}

function observedBackForwardCacheDisabled(events, target, discovery) {
  const rows = events.filter((e) => e.event === "browser-bfcache-policy"), [row] = rows;
  if (rows.length !== 1 || !discovery || !target?.target || !target.context) return false;
  const { startedAt, receivedAt } = row;
  return isDeepStrictEqual(row, { event: "browser-bfcache-policy", startedAt, receivedAt,
    target: target.target, context: target.context, disabled: true })
    && Number.isFinite(startedAt) && Number.isFinite(receivedAt)
    && 0 <= startedAt && startedAt <= receivedAt && receivedAt <= discovery.startedAt
    && receivedAt - startedAt <= browserPolicyTimeoutMs
    && events.indexOf(row) < events.indexOf(discovery);
}

export function targetsContinuousThroughSeal(journal, discovery, initial, terminal) {
  const { events, target } = journal, endedAt = journal.boundaries?.endedAt;
  if (!discovery || !Number.isFinite(endedAt) || events.indexOf(initial) >= events.indexOf(terminal)) return false;
  const live = new Map();
  const sameIdentity = (a, b) => a && a.type === b.type && a.context === b.context;
  // Chromium emits the existing targets before acknowledging discovery.
  // Array order also distinguishes a transition tied with either census.
  for (const e of events) {
    if (e.receivedAt > endedAt) break;
    if (e === initial || e === terminal) {
      if (new Set(e.targets.map((t) => t?.target)).size !== live.size || e.targets.length !== live.size
        || e.targets.some((t) => !t || !sameIdentity(live.get(t.target), t))) return false;
      continue;
    }
    if (!["Target.targetCreated", "Target.targetInfoChanged", "Target.targetDestroyed"].includes(e.event)) continue;
    if (e.receivedAt < discovery.startedAt || typeof e.target !== "string" || !e.target) return false;
    if (e.event === "Target.targetDestroyed") {
      if (e.target === target?.target || !live.delete(e.target)) return false;
    } else if (e.event === "Target.targetCreated") {
      if (live.has(e.target)) return false;
      live.set(e.target, e);
    } else {
      if (!sameIdentity(live.get(e.target), e)) return false;
    }
  }
  return true;
}

// Keep Chromium's built-in UI in the ledger, but do not treat it as an app page.
export function startupOmniboxTarget(journal, initial, terminal, discovery) {
  const page = journal.target;
  if (!page?.context || !discovery) return null;
  const isOmnibox = (t) => t?.startupOmnibox === true && t.context === page.context && t.type === "browser_ui"
    && t.scheme === "chrome:" && t.path === null && t.opener === null && t.openerFrame === null;
  const matches = initial.targets.filter(isOmnibox);
  if (matches.length !== 1) return null;
  const { target } = matches[0];
  if (typeof target !== "string" || !target || target === page.target) return null;
  const final = terminal.targets.filter((t) => t?.target === target);
  if (final.length !== 1 || !isOmnibox(final[0])) return null;
  const changes = journal.events.filter((e) => e.target === target
    && ["Target.targetCreated", "Target.targetInfoChanged", "Target.targetDestroyed"].includes(e.event));
  if (changes.length !== 1 || changes[0].event !== "Target.targetCreated" || !isOmnibox(changes[0])
    || journal.events.indexOf(changes[0]) >= journal.events.indexOf(discovery)
    || !(discovery.startedAt <= changes[0].receivedAt && changes[0].receivedAt <= discovery.receivedAt)) return null;
  return target;
}
const notFound = (message) => /Protocol error \(Runtime\.evaluate\): (?:uniqueContextId not found|Cannot find context with specified (?:unique )?id)$/.test(message ?? "");
const sameOrigin = (a, b) => { try { return new URL(a).origin === new URL(b).origin; } catch { return false; } };
const urlHash = (value) => typeof value === "string" ? createHash("sha256").update(value).digest("hex") : null;
function turboPurpose(headers) {
  if (!headers || typeof headers !== "object" || Array.isArray(headers)) return "unavailable";
  const keys = Object.keys(headers).filter((name) => name.toLowerCase() === "x-sec-purpose");
  if (!keys.length) return "absent";
  return keys.length === 1 && headers[keys[0]] === "prefetch" ? "prefetch" : "unavailable";
}
export function svelteKitDataDestination(value) {
  const url = URL.parse(value);
  if (url?.protocol !== "http:" || url.hostname !== "127.0.0.1" || url.username || url.password || url.hash
    || !/^\/(?:marketplace\/(?:en-US|fr-FR|de-DE)\/item_[1-9]\d*\/)?__data\.json$/.test(url.pathname)) return null;
  // Retain a digest of the destination, never the URL or its query.
  const mask = /^x-sveltekit-invalidated=[01]{1,16}$/;
  const path = url.pathname.slice(0, -"/__data.json".length) || "/";
  const trailing = "x-sveltekit-trailing-slash=1", fields = url.search.slice(1).split("&").filter(Boolean);
  const query = fields.filter((field) => !mask.test(field) && field !== trailing);
  if (fields.filter((field) => mask.test(field)).length > 1
    || fields.filter((field) => field === trailing).length !== (path === "/" ? 1 : 0)
    || (path === "/" ? query.length > 0 : query.some((field) => !/^(?:seller|sort|offers)=[^&]+$/.test(field)))) return null;
  return { path, urlSha256: urlHash(url.origin + path + (query.length ? "?" + query.join("&") : "")) };
}
// The frozen replay source set excludes resources.mjs. Capture checks this
// pin against the exact source it sends, and replay checks the saved receipt.
export const leptosObserverSha256 = "83226f4b40bb843bae154d4c38518e90843bdc66a65c29952edb69f6cfd50437";
export const hotwireObserverSha256 = "f051843a2416e2065e5c4c02d88e1df5bcba23294519836ec521ed7d33ea9d5e";
export const nuxtObserverSha256 = "7799f86e49c450345c880b45199449d4ac1eb16ad011db8c89d6b74550ae1cfc";
export const livewireObserverSha256 = "cfb31ecb0049bdaae4e3ff8279b4becabc06ef44b5cc59f76ac799887cba707a";
const hotwireTurboSha256 = "a804016a11b9c74e12a034fd8db8f5b3672c34f886d08bb801c91688e21bea7f";
const hotwireStimulusSha256 = "65673dff8b9041eb1d415c9648f261b64e59031f8dab3fb9ed60b820a10058eb";
export const hotwireModulePaths = Object.freeze({
  [hotwireTurboSha256]: "/assets/turbo.min-9fd88cd5.js",
  [hotwireStimulusSha256]: "/assets/stimulus.min-4b1e420e.js",
});
// Target, event, and the exact callback field (or MutationObserver instance).
// "frame" is the connected alert frame of the snapshot, never a retained frame.
export const hotwireResourceOwners = Object.freeze([
  ["document", "readystatechange", "turbo.pageObserver.interpretReadyState"],
  ["window", "pagehide", "turbo.pageObserver.pageWillUnload"],
  ["window", "turbo:before-cache", "turbo.cacheObserver.removeTemporaryElements"],
  ["document-element", "click", "turbo.formLinkClickObserver.linkInterceptor.clickCaptured"],
  ["document-element", "click", "turbo.formLinkClickObserver.linkInterceptor.clickBubbled"],
  ["window", "click", "turbo.linkClickObserver.clickCaptured"],
  ["window", "click", "turbo.linkClickObserver.clickBubbled"],
  ["document", "submit", "turbo.formSubmitObserver.submitCaptured"],
  ["document", "submit", "turbo.formSubmitObserver.submitBubbled"],
  ["window", "scroll", "turbo.scrollObserver.onScroll"],
  ["window", "turbo:before-fetch-response", "turbo.streamObserver.inspectFetchResponse"],
  ["document-element", "click", "turbo.frameRedirector.linkInterceptor.clickBubbled"],
  ["document", "turbo:click", "turbo.frameRedirector.linkInterceptor.linkClicked"],
  ["document", "turbo:before-visit", "turbo.frameRedirector.linkInterceptor.willVisit"],
  ["document-element", "submit", "turbo.frameRedirector.formSubmitObserver.submitCaptured"],
  ["document-element", "submit", "turbo.frameRedirector.formSubmitObserver.submitBubbled"],
  ["window", "popstate", "turbo.history.onPopState"],
  ["document-element", null, "stimulus.router.scopeObserver.valueListObserver.tokenListObserver.attributeObserver.elementObserver.mutationObserver"],
  ["document", "turbo:click", "frame.linkInterceptor.linkClicked"],
  ["document", "turbo:before-visit", "frame.linkInterceptor.willVisit"],
].map(Object.freeze));
export function hotwireTurboStartupFrames(script, callers, target) {
  if (script?.hash !== hotwireTurboSha256 || script.isModule !== true || script.hasSourceURL !== false
    || !/^http:\/\/127\.0\.0\.1(?::[1-9]\d{0,4})?\/assets\/turbo\.min-9fd88cd5\.js$/.test(script.url)
    || !Array.isArray(callers) || !callers.every((f) => f.scriptId === script.scriptId)) return null;
  const sites = callers.map(({ lineNumber, columnNumber }) => [lineNumber, columnNumber]);
  return hotwireStartupSite(sites, target) ? sites : null;
}
function hotwireStartupSite(sites, target) {
  // Three private prefetch callbacks install through the module's automatic start.
  // Turbo.stop/start later uses the same first four call sites, but not its module entry.
  if (target === "document" && sites.length === 5 && Array.isArray(sites[0]) && sites[0].length === 2
    && sites[0][0] === 18 && [17429, 17509, 17589].includes(sites[0][1])
    && JSON.stringify(sites.slice(1)) === "[[18,17117],[18,33224],[18,40053],[27,82]]") return true;
  // This form listener is installed directly when the same module is evaluated.
  return target === "window" && JSON.stringify(sites) === "[[27,2347]]";
}

// Zero-based CDP sites of the callbacks in hotwireResourceOwners, in role order.
const hotwireOwnerSites = [
  [18, 21959], [18, 22024], [18, 13812], [4, 21485], [4, 21760], [4, 21485], [4, 21760], [4, 17614], [4, 17896],
  [18, 22756], [18, 24176], [4, 20410], [4, 20463], [4, 20521], [4, 17614], [4, 17896], [18, 15384],
  [3, 5707], [4, 20463], [4, 20521],
];
const hotwireGroups = [[0], [1], [2], [3, 4], [5, 6], [7, 8], [9], [10], [11], [12], [13], [14, 15], [16], [17]];

// Prove the row-to-registration bijection within one sample. The caller also
// has to bind the modules to the realm's response bodies and check its lifetime.
export function hotwireRegistrationSet(sample, receipt, framePresent) {
  const details = sample?.unattributedDetails, claims = sample?.hotwireOwnerClaims, counts = sample?.unattributed;
  const rows = receipt?.registrations, startup = receipt?.startup;
  if (typeof framePresent !== "boolean" || !Array.isArray(details) || !Array.isArray(rows) || rows.length !== details.length
    || !Array.isArray(claims) || !Array.isArray(startup) || startup.length !== 4 || rows.length !== claims.length + 4
    || claims.length > hotwireOwnerSites.length || rows.length < 18 || !counts || Object.keys(counts).length !== 5
    || sample.unsupported?.length !== 0 || counts.subscriptions !== 1 || counts.listeners !== rows.length - 1
    || counts.connections !== 0 || counts.timers !== 0 || counts.pendingTasks !== 0) return null;
  const owners = new Map(), early = new Map(), roles = new Set(), earlySites = new Set();
  const ids = new Map(), targets = new Map(), modules = new Map();
  for (const pair of claims) {
    if (!Array.isArray(pair) || pair.length !== 2) return null;
    const [id, role] = pair;
    if (!Number.isSafeInteger(role) || !hotwireOwnerSites[role] || roles.has(role) || owners.has(id)) return null;
    owners.set(id, role); roles.add(role);
  }
  if (!hotwireGroups.every((group) => group.some((role) => roles.has(role)))
    || roles.has(18) !== framePresent || roles.has(19) !== framePresent) return null;
  for (const pair of startup) {
    if (!Array.isArray(pair) || pair.length !== 2 || early.has(pair[0]) || owners.has(pair[0]) || !Array.isArray(pair[1])) return null;
    early.set(...pair);
  }
  for (const [i, row] of rows.entries()) {
    if (!Array.isArray(row) || row.length !== 8) return null;
    const [kind, id, target, type, line, column, url, body] = row;
    const detail = details[i], binding = detail?.documentTarget;
    if (kind !== detail?.kind || binding?.length !== 3 || id !== binding[0] || target !== binding[1] || type !== binding[2]
      || !Number.isSafeInteger(id) || id < 1 || !Number.isSafeInteger(target) || target < 1 || ids.has(id)
      || typeof url !== "string" || !/^[a-f0-9]{64}$/.test(url)) return null;
    const role = owners.get(id), stack = early.get(id);
    if (role === undefined) {
      if (!stack || kind !== "listeners" || body !== hotwireTurboSha256 || !hotwireStartupSite(stack, type)
        || stack[0][0] !== line || stack[0][1] !== column || earlySites.has(column)) return null;
      earlySites.add(column);
    } else {
      const [expectedLine, expectedColumn] = hotwireOwnerSites[role];
      if (type !== hotwireResourceOwners[role][0] || line !== expectedLine || column !== expectedColumn
        || kind !== (role === 17 ? "subscriptions" : "listeners")
        || body !== (role === 17 ? hotwireStimulusSha256 : hotwireTurboSha256)) return null;
    }
    if (targets.has(type) && targets.get(type) !== target || modules.has(body) && modules.get(body) !== url) return null;
    targets.set(type, target); modules.set(body, url);
    ids.set(id, [kind, target, type, line, column, body, role ?? null]);
  }
  return new Set(targets.values()).size === targets.size ? { ids, targets, modules } : null;
}
function hotwireTimers(sample) {
  const timers = Array.isArray(sample?.unattributedDetails) && sample.unattributedDetails.filter((row) => row?.kind === "timers");
  return timers && sample.unattributed?.timers === timers.length ? timers : null;
}
function hotwireTimerSite(timer, target) {
  const caller = timer?.source?.[1];
  return timer && timer.documentTarget?.[2] === target && typeof caller === "string"
    ? caller.match(/\/assets\/turbo\.min-9fd88cd5\.js:(\d+:\d+)\)?$/)?.[1] : null;
}
export function hotwireRenderFramePending(sample) {
  const timers = hotwireTimers(sample);
  return timers?.length === 1 && hotwireTimerSite(timers[0]) === "5:2670";
}
export function hotwireProgressPending(sample) {
  const timers = hotwireTimers(sample);
  if (!timers?.length) return false;
  const sites = new Set();
  for (const timer of timers) {
    const site = hotwireTimerSite(timer);
    if (!["19:1085", "19:859", "19:1288"].includes(site) || sites.has(site)) return false;
    sites.add(site);
  }
  return true;
}
export function hotwireHomeTimers(sample) {
  const timers = hotwireTimers(sample), sites = new Set();
  if (!timers || !Number.isFinite(sample.at)) return null;
  let hidden = null;
  for (const timer of timers) {
    const site = hotwireTimerSite(timer, "one-shot-clock") ?? hotwireTimerSite(timer);
    // Prefetch, hidden-document next frame, or progress refresh respectively.
    if (!(timer.documentTarget?.[2] === "one-shot-clock" ? ["5:12070", "5:2741"] : ["19:1288"]).includes(site)
      || sites.has(site)) return null;
    if (site === "5:2741") {
      const target = timer.documentTarget;
      if (!Array.isArray(target) || target.length !== 3 || !target.slice(0, 2).every((n) => Number.isSafeInteger(n) && n > 0)
        || !/^\s*at \/assets\/turbo\.min-9fd88cd5\.js:5:2741$/.test(timer.source[1])) return null;
      hidden = timer;
    }
    sites.add(site);
  }
  return { count: sites.size, hidden, prefetchReleaseAt: sites.has("5:12070") ? sample.at + 100 : null };
}
export function hotwireHiddenClockRegistration(hidden, receipt, verified, details) {
  // This exact Turbo module location calls setTimeout with a literal zero.
  const url = verified?.modules.get(hotwireTurboSha256);
  const [id, target] = hidden.documentTarget;
  return Boolean(url && receipt?.observerSha256 === hotwireObserverSha256 && receipt.startup === undefined
    && !verified.ids.has(id) && ![...verified.ids.values()].some((row) => row[1] === target)
    && !details.some((row) => row !== hidden && (row?.documentTarget?.[0] === id || row?.documentTarget?.[1] === target))
    && isDeepStrictEqual(receipt.registrations, [["timers", ...hidden.documentTarget, 4, 2740, url, hotwireTurboSha256]]));
}
const relationTokens = (rel) => rel.toLowerCase().split(/[\t\n\f\r ]+/);
const wasmDeclaration = (p) => p.as === "fetch" && p.unconditional === true
  && /\.wasm$/.test(p.path) && relationTokens(p.rel).includes("preload");
const responseTiming = (r) => r?.timing ? { requestTime: r.timing.requestTime, receiveHeadersEnd: r.timing.receiveHeadersEnd } : null;
function stylePreloadHashes(response) {
  const headers = Object.entries(response.headers ?? {}).filter(([key]) => key.toLowerCase() === "link");
  const value = headers.length === 1 ? headers[0][1] : null;
  if (typeof value !== "string" || value.length > 8192 || /["\r\n]/.test(value)) return [];
  const entries = value.split(",");
  if (entries.length > 64) return [];
  const hashes = [];
  for (const entry of entries) {
    // Retain only the unquoted Rails-style header form, never raw header text.
    const link = /^ *<([^<>,\s]+)>((?: *; *[a-z-]+(?:=[^;<>,\s]+)?)*) *$/i.exec(entry);
    if (!link) return [];
    const [, href, parameters] = link;
    const tokens = parameters.split(";").slice(1).map((token) => token.trim().toLowerCase());
    if (tokens.length !== new Set(tokens).size || !tokens.includes("rel=preload") || !tokens.includes("as=style")
      || tokens.some((token) => !["rel=preload", "as=style", "nopush"].includes(token))
      || !/^\/(?!\/)[a-z0-9_./%-]+$/i.test(href)) continue;
    try {
      const url = new URL(href, response.url);
      if (url.pathname === href) hashes.push(urlHash(url.href));
    } catch { return []; }
  }
  return hashes;
}
function parserURLs() {
  const audit = globalThis.__fullstackBrowserAudit?.checkpoint();
  const asset = (url) => ({ url, path: new URL(url).pathname, sameOrigin: new URL(url).origin === location.origin });
  return { realm: audit?.realm, scope: audit?.scope, path: location.pathname, url: location.href,
    preloads: [...document.querySelectorAll('link:is([rel~="preload" i],[rel~="modulepreload" i],[rel~="prefetch" i])[href]')].map((el) => ({ rel: el.rel, as: el.as,
      ...(el.as === "fetch" ? { unconditional: !el.hasAttribute("media") } : {}), ...asset(el.href) })),
    assets: [...document.querySelectorAll('link[rel~="stylesheet"][href],img[src]')].map((el) => ({
      type: el.localName === "link" ? "Stylesheet" : "Image", ...asset(el.localName === "link" ? el.href : el.currentSrc || el.src) })) };
}
export async function boundedSend(session, method, params, timeoutMs = 1000) {
  let timer;
  try { return await Promise.race([session.send(method, params), new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error(`${method} observation deadline exceeded`)), timeoutMs);
  })]); } finally { clearTimeout(timer); }
}

// Read-only receipts, not a cleanup decision or a resource-count substitute.
export class PlatformLifecycle {
  constructor(cdp, targets = null, contextConfiguration = {}) {
    this.cdp = cdp; this.targets = targets; this.events = []; this.contexts = new Map(); this.frames = new Map(); this.realms = new Map();
    this.discovery = false; this.target = null; this.boundaries = {}; this.observationFailures = [];
    this.domains = new Set();
    this.contextConfiguration = structuredClone(contextConfiguration); this.documents = []; this.pendingDocuments = [];
    for (const [name, session] of [["page", cdp], ["targets", targets]]) session?.on("close", () => this.observationFailures.push({ phase: `${name}-session-closed`, at: performance.now() }));
    cdp.on("Inspector.detached", (e) => this.observationFailures.push({ phase: "inspector-detached", at: performance.now(), error: e.reason }));
    targets?.on("Target.targetCrashed", (e) => this.observationFailures.push({ phase: "target-crashed", at: performance.now(), target: e.targetId }));
    const record = (event, fields) => { const row = { event, receivedAt: performance.now(), ...fields }; this.events.push(row); return row; };
    if (this.contextConfiguration.leptosWrites) {
      this.leptosScripts = new Map();
      this.leptosScriptReads = new Set();
      let observedScripts = 0;
      cdp.on("Debugger.scriptParsed", (script) => {
        const parsed = leptosAssetScript(script, this.contexts.get(script.executionContextId));
        if (!parsed || parsed.frame !== this.target?.target || observedScripts >= 64) return;
        observedScripts++;
        const { url, ...binding } = parsed;
        const row = record("leptos-asset-script", { ...binding, urlSha256: urlHash(url) });
        this.leptosScripts.set(row.script, row);
        const read = this.readLeptosScript(row);
        this.leptosScriptReads.add(read);
        void read.finally(() => this.leptosScriptReads.delete(read));
      });
    }
    cdp.on("Runtime.executionContextCreated", ({ context: c }) => {
      const row = record("Runtime.executionContextCreated", { context: c.id, uniqueId: c.uniqueId, frame: c.auxData?.frameId ?? null, default: c.auxData?.isDefault === true });
      this.contexts.set(c.id, { ...row, live: true });
    });
    cdp.on("Runtime.executionContextDestroyed", (e) => {
      record("Runtime.executionContextDestroyed", { context: e.executionContextId, uniqueId: e.executionContextUniqueId ?? null });
      const context = this.contexts.get(e.executionContextId); if (context) context.live = false;
    });
    cdp.on("Runtime.executionContextsCleared", () => {
      record("Runtime.executionContextsCleared", { contexts: [...this.contexts.values()].filter((c) => c.live).map((c) => ({ context: c.context, uniqueId: c.uniqueId })) });
      for (const context of this.contexts.values()) context.live = false;
    });
    cdp.on("Page.frameNavigated", ({ frame: f, type }) => {
      const url = URL.parse(f.url);
      const iconOrigin = f.id === this.target?.target && !f.parentId && loopbackHTTP(url);
      const row = record("Page.frameNavigated", { frame: f.id, parent: f.parentId ?? null, loader: f.loaderId, navigationType: type ?? null, ...address(f.url),
        ...(iconOrigin ? { iconDocumentSha256: urlHash(f.url), defaultIconSha256: urlHash(url.origin + "/favicon.ico") } : {}) });
      this.frames.set(f.id, row);
    });
    const astroHistory = this.contextConfiguration.astroHistory === true;
    if (this.contextConfiguration.leptosHome || this.contextConfiguration.svelteKitData || this.contextConfiguration.hotwireHome === true || astroHistory
      || this.contextConfiguration.nuxtDocumentResources === true || this.contextConfiguration.nextDocumentResources === true
      || this.contextConfiguration.livewireHome === true)
      cdp.on("Page.navigatedWithinDocument", ({ frameId, navigationType, url }) => {
      const destination = URL.parse(url), loader = this.frames.get(frameId)?.loader;
      if (frameId !== this.target?.target) return;
      const home = destination?.protocol === "http:" && destination.hostname === "127.0.0.1" && destination.href === destination.origin + "/";
      const itemHistory = (this.contextConfiguration.svelteKitData === true || astroHistory) && destination?.protocol === "http:"
        && destination.hostname === "127.0.0.1" && !destination.username && !destination.password && !destination.hash
        && /^\/(?:marketplace\/(?:en-US|fr-FR|de-DE)\/item_[1-9]\d*)?$/.test(destination.pathname);
      record("Page.navigatedWithinDocument", { frame: frameId, loader: loader ?? null,
        navigationType: ["historyApi", "fragment", "other"].includes(navigationType) ? navigationType : null,
        path: home || itemHistory ? destination.pathname : null, scheme: home || itemHistory ? "http:" : null,
        urlSha256: home || itemHistory ? urlHash(destination.href) : null });
    });
    cdp.on("Page.frameDetached", (e) => record("Page.frameDetached", { frame: e.frameId, reason: e.reason }));
    cdp.on("Network.webSocketCreated", (e) => record("Network.webSocketCreated", { request: e.requestId, ...address(e.url) }));
    cdp.on("Network.webSocketHandshakeResponseReceived", (e) => record("Network.webSocketHandshakeResponseReceived", { request: e.requestId, at: e.timestamp, status: e.response.status }));
    cdp.on("Network.webSocketClosed", (e) => record("Network.webSocketClosed", { request: e.requestId, at: e.timestamp }));
    cdp.on("Network.requestWillBeSent", (e) => {
      const leptosInitiator = this.leptosScripts && e.request.method === "POST" ? leptosWasmInitiator(e, this.leptosScripts) : null;
      const nuxtInitiator = this.moduleRegistrationMode === "nuxt" ? this.nuxtFetchCaller(e) : null;
      const markedHome = this.contextConfiguration.replacementHome === true;
      const opening = (this.contextConfiguration.leptosHome || markedHome)
        && e.type === "Document" && e.frameId === this.target?.target
        ? URL.parse(e.request.url) : null;
      const loopback = opening?.protocol === "http:" && opening.hostname === "127.0.0.1"
        && !opening.username && !opening.password;
      const data = this.contextConfiguration.svelteKitData === true && e.frameId === this.target?.target && e.type === "Fetch" && e.request.method === "GET"
        && svelteKitDataDestination(e.request.url);
      const astroInitiator = astroHistory ? this.astroFetchCaller(e) : null;
      const destination = address(e.request.url), possibleIcon = e.type === "Other" && destination.path === "/favicon.ico";
      const prefetchPurpose = possibleIcon && Object.entries(e.request.headers ?? {}).some(([name, value]) =>
        name.toLowerCase() === "sec-purpose" && typeof value === "string" && /^\s*prefetch\s*(?:;|$)/i.test(value));
      record("Network.requestWillBeSent", { request: e.requestId, frame: e.frameId ?? null, loader: e.loaderId, type: e.type, method: e.request.method, at: e.timestamp, wall: e.wallTime * 1000, ...destination, urlSha256: urlHash(e.request.url),
        ...(prefetchPurpose ? { prefetchPurpose: true } : {}),
        ...(possibleIcon && e.request.isLinkPreload === true ? { linkPreload: true } : {}),
        ...(this.contextConfiguration.leptosHome && opening?.protocol === "http:" && opening.hostname === "127.0.0.1" && opening.pathname !== "/"
          ? { homeUrlSha256: urlHash(opening.origin + "/") } : {}),
        ...(markedHome && loopback && opening.href === opening.origin + opening.pathname
          && /^\/marketplace\/(en-US|fr-FR|de-DE)\/item_[1-9]\d*$/.test(opening.pathname)
          ? { marketplaceLoopbackPort: Number(opening.port || 80) } : {}),
        ...(markedHome && opening && replacementHomeURL(e.request.url)
          ? { replacementHome: true } : {}),
        document: { ...address(e.documentURL), urlSha256: urlHash(e.documentURL) }, sameDocumentOrigin: sameOrigin(e.request.url, e.documentURL), initiator: { type: e.initiator?.type ?? null, ...address(e.initiator?.url), urlSha256: urlHash(e.initiator?.url), sameDocumentOrigin: sameOrigin(e.initiator?.url, e.documentURL), line: e.initiator?.lineNumber ?? null,
          request: e.initiator?.requestId ?? null }, redirectStatus: e.redirectResponse?.status ?? null,
        redirectHasExtraInfo: e.redirectHasExtraInfo,
        ...(data ? { svelteKitDestination: data } : {}),
        ...(astroInitiator ? { astroInitiator } : {}),
        ...(leptosInitiator ? { leptosInitiator } : {}),
        ...(nuxtInitiator ? { nuxtInitiator } : {}),
        redirectResponse: e.redirectResponse ? { ...address(e.redirectResponse.url), urlSha256: urlHash(e.redirectResponse.url), status: e.redirectResponse.status, timing: responseTiming(e.redirectResponse) } : null });
    });
    cdp.on("Network.requestWillBeSentExtraInfo", (e) => record("Network.requestWillBeSentExtraInfo", { request: e.requestId, at: e.connectTiming?.requestTime ?? null,
      ...(this.contextConfiguration.hotwireHome === true ? { turboPurpose: turboPurpose(e.headers) } : {}),
      ...(this.contextConfiguration.javaScriptEnabled === false ? {
        noSpeculativePurpose: e.headers !== null && typeof e.headers === "object" && !Array.isArray(e.headers)
          && !Object.keys(e.headers).some((key) => /^(sec-purpose|purpose)$/i.test(key)),
      } : {}) }));
    cdp.on("Network.responseReceivedExtraInfo", (e) => record("Network.responseReceivedExtraInfo", { request: e.requestId }));
    cdp.on("Network.responseReceived", (e) => {
      const style = this.contextConfiguration.javaScriptEnabled === false && e.type === "Document" ? stylePreloadHashes(e.response) : [];
      record("Network.responseReceived", { request: e.requestId, frame: e.frameId ?? null, loader: e.loaderId, type: e.type, status: e.response.status, at: e.timestamp,
        mime: e.response.mimeType ?? null, timing: responseTiming(e.response), dateSha256: responseDateHash(e.response.headers), hasCsp: Object.keys(e.response.headers ?? {}).some((key) => key.toLowerCase() === "content-security-policy"),
        ...(style.length ? { stylePreloadDocumentSha256: urlHash(e.response.url), stylePreloadSha256: style } : {}) });
    });
    cdp.on("Network.loadingFinished", (e) => record("Network.loadingFinished", { request: e.requestId, at: e.timestamp }));
    cdp.on("Network.loadingFailed", (e) => record("Network.loadingFailed", { request: e.requestId, at: e.timestamp, canceled: e.canceled === true, errorText: e.errorText, blockedReason: e.blockedReason ?? null }));
    for (const event of ["Target.targetCreated", "Target.targetInfoChanged"]) targets?.on(event, ({ targetInfo: t }) => record(event, {
      ...targetInfo(t),
      ...(event === "Target.targetInfoChanged" && this.contextConfiguration.livewireHome === true && t.targetId === this.target?.target
        ? { urlSha256: urlHash(t.url) } : {}),
    }));
    targets?.on("Target.targetDestroyed", (e) => record("Target.targetDestroyed", { target: e.targetId }));
  }
  async readLeptosScript(row) {
    const startedAt = performance.now(), max = 16 * 1024 ** 2;
    try {
      const { scriptSource, bytecode } = await boundedSend(this.cdp, "Debugger.getScriptSource", { scriptId: row.script });
      const context = this.contexts.get(row.context);
      if (!context?.live || context.uniqueId !== row.uniqueId || this.leptosScripts.get(row.script) !== row) return;
      const raw = row.kind === "wasm" ? bytecode : scriptSource;
      if (typeof raw !== "string" || !raw.length || raw.length > max) return;
      const code = Buffer.from(raw, row.kind === "wasm" ? "base64" : "utf8");
      if (!code.length || code.length > max || row.kind === "wasm" && code.toString("base64") !== raw) return;
      const sha256 = createHash("sha256").update(code).digest("hex");
      row.code = { startedAt, finishedAt: performance.now(), sha256, bytes: code.length };
    } catch { /* Unsupported or expired source observation cannot prove this script. */ }
  }
  async drainLeptosScripts() {
    await Promise.all(this.leptosScriptReads);
  }
  async enable() {
    const { targetInfo: t } = await this.cdp.send("Target.getTargetInfo");
    this.target = { target: t.targetId, context: t.browserContextId ?? null, type: t.type };
    if (this.targets) {
      const observedFrom = performance.now();
      try {
        const { arguments: argv } = await boundedSend(this.targets, "Browser.getBrowserCommandLine", undefined, browserPolicyTimeoutMs);
        if (Array.isArray(argv) && argv.every((arg) => typeof arg === "string"))
          this.events.push({ event: "browser-bfcache-policy", startedAt: observedFrom, receivedAt: performance.now(),
            target: this.target.target, context: this.target.context, disabled: backForwardCacheDisabled(argv) });
      } catch { /* No attestation. Keep argv and browser errors out of the journal. */ }
      const startedAt = performance.now(), params = { discover: true };
      try {
        const result = await boundedSend(this.targets, "Target.setDiscoverTargets", params);
        this.events.push({ event: "Target.setDiscoverTargets", startedAt, receivedAt: performance.now(), params, result });
        this.discovery = true;
      } catch (error) {
        this.observationFailures.push({ phase: "target-discovery", at: performance.now(), error: error.message });
        throw error;
      }
    }
  }
  async inventory(phase, sink = this, timeoutMs = 1000) {
    const startedAt = performance.now();
    try {
      if (!this.discovery) throw new Error("Browser target discovery unavailable");
      const { targetInfos } = await boundedSend(this.targets, "Target.getTargets", undefined, timeoutMs);
      const targets = targetInfos.map((t) => ({ ...targetInfo(t),
        ...(phase === "terminal" && (this.contextConfiguration.svelteKitData || this.contextConfiguration.hotwireHome === true
          || this.contextConfiguration.nuxtDocumentResources === true || this.contextConfiguration.nextDocumentResources === true
          || this.contextConfiguration.livewireHome === true)
          && t.targetId === this.target?.target ? { urlSha256: urlHash(t.url) } : {}) }));
      sink.events.push({ event: "Target.getTargets", phase, startedAt, receivedAt: performance.now(), targets,
        observedContexts: [...this.contexts.values()].filter((c) => c.live).map(({ context, uniqueId, frame, default: isDefault }) => ({ context, uniqueId, frame, default: isDefault })),
        contextInventoryBasis: "Runtime.enable enumeration and continuous created/destroyed/cleared events" });
    } catch (error) { sink.observationFailures.push({ phase, at: performance.now(), error: error.message }); }
  }
  async enableDomains() {
    for (const domain of ["Runtime", "Page", "Network", ...(this.leptosScripts ? ["Debugger"] : [])]) {
      await boundedSend(this.cdp, `${domain}.enable`); this.domains.add(domain);
      this.events.push({ event: "domain-enabled", domain, receivedAt: performance.now() });
    }
  }
  async startObservation() {
    await boundedSend(this.cdp, "Performance.enable");
    await this.sampleNativeClock("initial");
    await this.inventory("initial"); this.boundaries.startedAt = performance.now();
  }
  async sampleNativeClock(phase, sink = this, timeoutMs = 1000, includeNavigationStart = false) {
    const startedAt = performance.now();
    try {
      const { metrics } = await boundedSend(this.cdp, "Performance.getMetrics", undefined, timeoutMs);
      const at = metrics.find((m) => m.name === "Timestamp")?.value ?? null;
      const navigation = includeNavigationStart ? { navigationStart: metrics.find((m) => m.name === "NavigationStart")?.value ?? null } : {};
      sink.events.push({ event: "native-clock-sample", phase: `${phase}-native-clock`, startedAt, receivedAt: performance.now(), at, ...navigation });
    } catch (error) { sink.observationFailures.push({ phase: `${phase}-native-clock`, at: performance.now(), error: error.message }); }
  }
  async captureLateHomeAnchor(deadline, binding) {
    // These samples are not part of either lifecycle journal or its cleanup window.
    if (!Number.isFinite(deadline) || !this.target?.context) return;
    const startedAt = performance.now(), eventCount = this.events.length, failureCount = this.observationFailures.length;
    const terminalClock = this.events.findLast((r) => r.event === "native-clock-sample" && r.phase === "terminal-native-clock");
    const sink = { events: [], observationFailures: [] };
    const remaining = () => Math.floor(Math.min(1000, deadline - performance.now()));
    const clockBudget = remaining();
    if (clockBudget < 1 || !Number.isFinite(terminalClock?.at)) return;
    await this.sampleNativeClock("tail", sink, clockBudget);
    const censusBudget = remaining(), [clock] = sink.events;
    if (censusBudget < 1 || !Number.isFinite(clock?.at) || clock.at < terminalClock.at) return;
    await this.inventory("tail", sink, censusBudget);
    const sealedAt = performance.now(), census = sink.events[1];
    if (sealedAt > deadline || sink.observationFailures.length || !census
      || this.events.length !== eventCount || this.observationFailures.length !== failureCount) return;
    const pages = census.targets.filter((t) => t.context === this.target.context && t.type === "page");
    const contexts = census.observedContexts.filter((c) => c.frame === binding.frame && c.default);
    if (pages.length !== 1 || pages[0].target !== this.target.target || pages[0].path !== "/"
      || contexts.length !== 1 || contexts[0].uniqueId !== binding.uniqueId || contexts[0].context !== binding.context
      || this.frames.get(binding.frame)?.loader !== binding.loader) return;
    return { startedAt, sealedAt, deadline, eventCount, clock, census };
  }
  markApplicationStart() { this.boundaries.applicationStartedAt = performance.now(); }
  async observeLeptosRegistrations(source) {
    const observerSha256 = urlHash(source);
    if (observerSha256 !== leptosObserverSha256) throw new Error("Leptos document-start observer source differs from replay pin");
    const registrations = this.leptosRegistrations = new Map(), scripts = new Map();
    this.leptosListenerScripts = scripts;
    this.leptosObservedRealms = new Set();
    this.leptosObserverHash = observerSha256;
    const clear = () => { registrations.clear(); scripts.clear(); };
    this.cdp.on("Runtime.executionContextsCleared", clear);
    this.cdp.on("Runtime.executionContextDestroyed", ({ executionContextId: id }) => { registrations.delete(id); scripts.delete(id); });
    this.cdp.on("Debugger.scriptParsed", (script) => {
      const id = script.executionContextId, context = this.contexts.get(id);
      if (!context?.live || !context.default || context.frame !== this.target.target) return;
      if (!scripts.has(id)) scripts.set(id, new Map());
      const rows = scripts.get(id);
      if (rows.size <= 128) rows.set(script.scriptId, { ...script, receivedAt: performance.now() });
    });
    this.cdp.on("Runtime.consoleAPICalled", ({ type, args, executionContextId: id, stackTrace }) => {
      const context = this.contexts.get(id);
      if (type !== "debug" || args.length !== 9 || args[0]?.value !== "leptos-window-registration"
        || !context?.live || !context.default || context.frame !== this.target.target) return;
      const [, realm, registration, target, kind, eventType, capture, once, signal] = args.map((arg) => arg.value);
      if (typeof realm !== "string" || !/^[a-f0-9]{32}$/.test(realm) || ![registration, target].every((n) => Number.isSafeInteger(n) && n > 0)
        || kind !== "window" || !["click", "popstate"].includes(eventType) || ![capture, once, signal].every((v) => typeof v === "boolean")) return;
      if (!registrations.has(id)) registrations.set(id, []);
      const rows = registrations.get(id);
      if (rows.length <= 2) {
        const row = { event: "leptos-window-registration", realm, context: id, uniqueId: context.uniqueId, frame: context.frame,
          registration, target, eventType, capture, once, signal, receivedAt: performance.now(),
          frames: stackTrace?.callFrames?.slice(0, 9).map(({ scriptId, lineNumber, columnNumber }) => [scriptId, lineNumber, columnNumber]) ?? [] };
        rows.push(row); this.events.push(row);
      }
    });
    if (!this.domains.has("Debugger")) await boundedSend(this.cdp, "Debugger.enable");
    await boundedSend(this.cdp, "Page.addScriptToEvaluateOnNewDocument", { source });
    this.events.push({ event: "leptos-window-observer", sha256: this.leptosObserverHash, receivedAt: performance.now() });
  }
  async captureLeptosBootstrap(sample) {
    if (this.leptosObservedRealms.has(sample.realm) || !sample.document?.path.startsWith("/marketplace/")) return;
    this.leptosObservedRealms.add(sample.realm);
    const binding = this.realms.get(sample.realm), rows = this.leptosRegistrations.get(binding?.context);
    const parsed = this.leptosListenerScripts.get(binding?.context);
    if (rows?.length !== 2 || !parsed || parsed.size > 128 || rows.some((row) => row.frames.length !== 9 || row.realm !== sample.realm)) return;
    const [observer, glue, wasm] = [0, 1, 4].map((index) => parsed.get(rows[0].frames[index][0]));
    if (observer?.hash !== this.leptosObserverHash || observer.scriptLanguage !== "JavaScript" || observer.url
      || glue?.scriptLanguage !== "JavaScript" || glue.isModule !== true || address(glue.url).path !== "/pkg/item_page.js"
      || wasm?.scriptLanguage !== "WebAssembly" || address(wasm.url).path !== "/pkg/item_page.wasm"
      || new Set([observer.scriptId, glue.scriptId, wasm.scriptId]).size !== 3
      || [observer, glue, wasm].some((script) => script.hasSourceURL !== false || script.executionContextId !== binding.context)) return;
    const startedAt = performance.now();
    try {
      // scriptParsed.hash for a Wasm script hashes its empty JS source, not its bytecode.
      const { scriptSource, bytecode } = await boundedSend(this.cdp, "Debugger.getScriptSource", { scriptId: wasm.scriptId });
      if (scriptSource !== "" || typeof bytecode !== "string" || bytecode.length > 4 * 1024 ** 2) return;
      const bytes = Buffer.from(bytecode, "base64");
      if (!bytes.subarray(0, 8).equals(Buffer.from([0, 97, 115, 109, 1, 0, 0, 0]))) return;
      const context = this.contexts.get(binding.context), receivedAt = performance.now();
      if (!context?.live || context.uniqueId !== binding.uniqueId || this.frames.get(binding.frame)?.loader !== binding.loader
        || receivedAt - startedAt > 1000 || this.leptosRegistrations.get(binding.context) !== rows || rows.length !== 2) return;
      const describe = ({ scriptId, scriptLanguage, isModule, hasSourceURL, url, receivedAt: parsedAt }, sha256) =>
        ({ scriptId, scriptLanguage, isModule, hasSourceURL, urlSha256: url ? urlHash(url) : null, parsedAt, sha256 });
      this.events.push({ event: "leptos-window-bootstrap", ...binding, sample: sample.observer, startedAt, receivedAt,
        scripts: [describe(observer, observer.hash), describe(glue, glue.hash), describe(wasm, createHash("sha256").update(bytes).digest("hex"))] });
    } catch { /* Incomplete native observations do not account for a registration. */ }
  }
  nuxtFetchCaller(e) {
    if (e.request.method !== "POST" || e.type !== "Fetch" || e.frameId !== this.target?.target
      || e.initiator?.type !== "script" || !sameOrigin(e.request.url, e.documentURL)) return null;
    const live = [...this.contexts.values()].filter((c) => c.live && c.default && c.frame === e.frameId);
    const stack = e.initiator.stack?.callFrames;
    if (live.length !== 1 || !Array.isArray(stack) || stack.length < 5 || stack.length > 64) return null;
    const context = live[0].context, scripts = this.cortenScripts?.get(context);
    const first = stack[0], wrapper = scripts?.get(first.scriptId);
    const skip = Number(first.url === "" && first.functionName === "globalThis.fetch" && wrapper?.hash === this.cortenObserverHash);
    const frames = stack.slice(skip, skip + 5);
    if (frames.length !== 5 || frames.some((f) => {
      const script = scripts?.get(f.scriptId);
      return !script?.isModule || script.hasSourceURL !== false || script.url !== f.url || !sameOrigin(f.url, e.documentURL)
        || ![f.lineNumber, f.columnNumber].every((n) => Number.isSafeInteger(n) && n >= 0);
    })) return null;
    return { context, frames: frames.map(({ scriptId, lineNumber, columnNumber }) => ({ scriptId, lineNumber, columnNumber })) };
  }
  astroFetchCaller(e) {
    if (e.frameId !== this.target?.target || this.frames.get(e.frameId)?.loader !== e.loaderId
      || e.type !== "Fetch" || e.request.method !== "GET" || e.initiator?.type !== "script") return null;
    const frames = e.initiator.stack?.callFrames;
    const first = frames?.[0];
    const document = URL.parse(e.documentURL);
    if (!first || !document || document.protocol !== "http:" || document.hostname !== "127.0.0.1") return null;
    const live = [...this.contexts.values()].filter((c) => c.live && c.default && c.frame === e.frameId);
    if (live.length !== 1) return null;
    const [{ context, uniqueId }] = live, scripts = this.cortenScripts?.get(context);
    // Skip the fetch wrapper only when its exact parsed script is our observer.
    const wrapper = scripts?.get(first.scriptId);
    const wrapped = wrapper && first.url === "" && first.functionName === "globalThis.fetch"
      && wrapper.hash === this.cortenObserverHash;
    const caller = frames[wrapped ? 1 : 0], script = scripts?.get(caller?.scriptId);
    const expected = document.origin + astroClientRouterPath;
    if (!script || typeof script.scriptId !== "string" || !/^\d{1,16}$/.test(script.scriptId)
      || script.executionContextId !== context || script.isModule !== true || script.hasSourceURL !== false
      || script.url !== expected || caller.url !== expected || typeof script.hash !== "string" || !/^[a-f0-9]{64}$/.test(script.hash)) return null;
    return { scriptId: script.scriptId, context, uniqueId, urlSha256: urlHash(script.url), scriptSha256: script.hash };
  }
  async observeCortenRegistrations(source, mode) {
    const nuxt = mode === "nuxt", livewire = mode === "livewire";
    this.moduleRegistrationMode = mode === "sveltekit" || mode === "hotwire" || nuxt || livewire ? mode : null;
    const registrationEvent = livewire ? "livewire-document-registration" : nuxt ? "nuxt-document-registration"
      : this.moduleRegistrationMode ? "sveltekit-document-registration" : "corten-resource-registration";
    this.cortenObserverHash = urlHash(source);
    if (this.moduleRegistrationMode === "hotwire" && this.cortenObserverHash !== hotwireObserverSha256)
      throw new Error("Hotwire document-start observer differs from its replay pin");
    if (nuxt && this.cortenObserverHash !== nuxtObserverSha256)
      throw new Error("Nuxt document-start observer differs from its replay pin");
    if (livewire && this.cortenObserverHash !== livewireObserverSha256)
      throw new Error("Livewire document-start observer differs from its replay pin");
    this.cortenRegistrations = new Map();
    this.cortenScripts = new Map();
    this.cdp.on("Runtime.executionContextsCleared", () => { this.cortenRegistrations.clear(); this.cortenScripts.clear(); });
    this.cdp.on("Runtime.executionContextDestroyed", ({ executionContextId }) => {
      this.cortenRegistrations.delete(executionContextId); this.cortenScripts.delete(executionContextId);
    });
    this.cdp.on("Debugger.scriptParsed", (script) => {
      const id = script.executionContextId, context = this.contexts.get(id);
      if (!context?.live || !context.default || context.frame !== this.target.target) return;
      // Transient harness evaluations cannot be the observer or a native module caller.
      if ((this.moduleRegistrationMode || mode === "astro") && (script.hasSourceURL
        || !((livewire ? !script.isModule : script.isModule) && script.url || script.hash === this.cortenObserverHash))) return;
      if (!this.cortenScripts.has(id)) this.cortenScripts.set(id, new Map());
      const scripts = this.cortenScripts.get(id);
      if (scripts.size <= 128) scripts.set(script.scriptId, script);
    });
    this.cdp.on("Runtime.consoleAPICalled", ({ type, args, executionContextId, stackTrace }) => {
      const context = this.contexts.get(executionContextId);
      if (type !== "debug" || args.length !== (livewire ? 6 : nuxt ? 5 : 4) || args[0]?.value !== registrationEvent
        || !context?.live || !context.default || context.frame !== this.target.target) return;
      const [, registration, target, kind, detail, observerIdentity] = args.map((arg) => arg.value);
      if (![registration, target].every((n) => Number.isSafeInteger(n) && n > 0)
        || !(["document", "window", "navigation", "document-element", "history-entry", "one-shot-clock"].includes(kind)
          || nuxt && kind === "network-information" || livewire && kind === "header-link")) return;
      if ((nuxt || livewire) && (typeof detail !== "string" || !/^[A-Za-z:-]{1,32}$/.test(detail))) return;
      if (nuxt && kind === "one-shot-clock") return;
      if (livewire && (kind === "one-shot-clock" ? detail !== "Timeout" || !Number.isSafeInteger(observerIdentity)
        || observerIdentity < 0 || observerIdentity > 1000
        : observerIdentity !== null && !(kind === "document" && Number.isSafeInteger(observerIdentity) && observerIdentity > 0))) return;
      if (!this.cortenRegistrations.has(executionContextId)) this.cortenRegistrations.set(executionContextId, []);
      const rows = this.cortenRegistrations.get(executionContextId);
      if (rows.length <= (livewire ? 128 : 64)) rows.push({ target: [registration, target, kind], ...(nuxt || livewire ? { detail, at: performance.now() } : {}),
        ...(livewire ? { observerIdentity } : {}), frames: stackTrace?.callFrames
        ?.slice(0, this.moduleRegistrationMode === "hotwire" ? 10 : 3)
        .map(({ scriptId, lineNumber, columnNumber }) => ({ scriptId, lineNumber, columnNumber })) ?? [] });
    });
    if (this.contextConfiguration.astroHistory === true && mode === "astro") {
      this.cortenDebugger ??= boundedSend(this.cdp, "Debugger.enable");
      await this.cortenDebugger;
    }
    await boundedSend(this.cdp, "Page.addScriptToEvaluateOnNewDocument", { source });
  }
  async cortenResourceReceipt(sample) {
    return this.moduleRegistrationMode ? null : this.documentResourceReceipt(sample);
  }
  async svelteKitResourceReceipt(sample) {
    return this.moduleRegistrationMode === "sveltekit" ? this.documentResourceReceipt(sample) : null;
  }
  async hotwireResourceReceipt(sample) {
    return this.moduleRegistrationMode === "hotwire" ? this.documentResourceReceipt(sample) : null;
  }
  async documentResourceReceipt(sample) {
    const binding = this.realms.get(sample.realm);
    const traces = this.cortenRegistrations?.get(binding?.context);
    const active = sample.unattributedDetails;
    if (!traces?.length || traces.length > (this.moduleRegistrationMode === "livewire" ? 128 : 64) || !Array.isArray(active) || !active.length || active.length > 64
      || active.some((row) => !Array.isArray(row.documentTarget))) return null;
    if (this.moduleRegistrationMode === "nuxt") return this.nuxtDocumentResourceReceipt(sample, binding, traces);
    const wanted = active.map(({ documentTarget }) => traces.filter(({ target }) => target.every((v, i) => v === documentTarget[i])));
    const hotwire = this.moduleRegistrationMode === "hotwire", livewire = this.moduleRegistrationMode === "livewire";
    // Hotwire wraps listener/observer registration once more, but not setTimeout.
    const depth = active.map(({ kind }) => hotwire ? (kind === "timers" ? 3 : 4) : 2);
    if (wanted.some((rows, i) => rows.length !== 1 || rows[0].frames.length <= depth[i])) return null;
    const frames = wanted.map(([row]) => row.frames);
    try {
      // Enumerates existing scripts, including the init script and the module
      // that called it, once. Later documents use the same native event stream.
      this.cortenDebugger ??= boundedSend(this.cdp, "Debugger.enable");
      await this.cortenDebugger;
      const scripts = this.cortenScripts.get(binding.context);
      if (!scripts || scripts.size > 128) return null;
      const runtimes = frames.map((calls, i) => scripts.get(calls[depth[i]].scriptId));
      const [runtime] = runtimes;
      if (runtimes.some((script) => !script || (livewire ? Boolean(script.isModule) : !script.isModule)
        || script.hasSourceURL || script.executionContextId !== binding.context || !script.url
        || !this.moduleRegistrationMode && script !== runtime)
        || frames.some((calls, i) => calls.slice(0, depth[i]).some((call) => call.scriptId !== calls[0].scriptId)
          || scripts.get(calls[0].scriptId)?.executionContextId !== binding.context
          || scripts.get(calls[0].scriptId)?.hash !== this.cortenObserverHash)) return null;
      const context = this.contexts.get(binding.context);
      if (!context?.live || context.uniqueId !== binding.uniqueId || this.frames.get(binding.frame)?.loader !== binding.loader) return null;
      if (this.moduleRegistrationMode) {
        const startup = hotwire ? active.flatMap(({ kind, documentTarget }, i) => {
          const sites = kind === "listeners" && hotwireTurboStartupFrames(runtimes[i], frames[i].slice(depth[i]), documentTarget[2]);
          return sites ? [[documentTarget[0], sites]] : [];
        }) : [];
        return { ...binding, observedAt: performance.now(), observer: sample.observer, scope: sample.scope,
          ...(hotwire || livewire ? { observerSha256: this.cortenObserverHash } : {}),
          registrations: active.map(({ kind, documentTarget }, i) => [kind, ...documentTarget, frames[i][depth[i]].lineNumber,
            frames[i][depth[i]].columnNumber, urlHash(runtimes[i].url), runtimes[i].hash,
            ...(livewire ? [wanted[i][0].detail, wanted[i][0].observerIdentity, wanted[i][0].at] : [])]), ...(startup.length ? { startup } : {}) };
      }
      return { ...binding, observedAt: performance.now(), observer: sample.observer, scope: sample.scope, scriptSha256: runtime.hash,
        ...(this.contextConfiguration.astroHistory === true ? { scriptId: runtime.scriptId } : {}),
        urlSha256: urlHash(runtime.url), registrations: active.map(({ kind, documentTarget }, i) => [kind, ...documentTarget, frames[i][2].lineNumber, frames[i][2].columnNumber]) };
    } catch { return null; }
  }
  async nuxtDocumentResourceReceipt(sample, binding, traces) {
    try {
      this.cortenDebugger ??= boundedSend(this.cdp, "Debugger.enable");
      await this.cortenDebugger;
      const scripts = this.cortenScripts.get(binding.context), context = this.contexts.get(binding.context);
      if (!scripts || scripts.size > 128 || !context?.live || !context.default || context.uniqueId !== binding.uniqueId
        || this.frames.get(binding.frame)?.loader !== binding.loader) return null;
      const births = [];
      for (const { target, frames, detail, at } of traces) {
        const [, , caller] = frames;
        const init = scripts.get(frames[0]?.scriptId), module = scripts.get(caller?.scriptId);
        if (at > sample.at || !init || frames[0].scriptId !== frames[1]?.scriptId || init.hash !== this.cortenObserverHash
          || init.executionContextId !== binding.context || !module?.isModule || module.hasSourceURL || !module.url
          || module.executionContextId !== binding.context) return null;
        births.push([...target, detail, caller.lineNumber, caller.columnNumber, urlHash(module.url), module.hash, at]);
      }
      return { ...binding, observer: sample.observer, scope: sample.scope, observedAt: performance.now(),
        observerSha256: this.cortenObserverHash, births };
    } catch { return null; }
  }
  recordDocument(dom, resources, historyHome = null) {
    const binding = this.realms.get(resources?.realm);
    if (!binding || !dom?.observer || dom.scope !== resources.scope) return;
    const doc = { observedAt: performance.now(), observer: dom.observer, realm: resources.realm, scope: resources.scope,
      frame: binding.frame, loader: binding.loader, path: dom.url.path, hasMetaCsp: dom.native?.hasMetaCsp ?? null,
      preloads: structuredClone(dom.native?.preloads ?? []), assets: structuredClone(dom.native?.assets ?? []),
      ...(historyHome ? { historyHome } : {}) };
    this.documents.push(doc);
    const startedAt = performance.now();
    const pending = boundedSend(this.cdp, "Runtime.evaluate", { expression: `(${parserURLs.toString()})()`, uniqueContextId: binding.uniqueId, returnByValue: true, silent: true }).then((result) => {
      const observed = result.result?.value;
      if (result.exceptionDetails || observed?.realm !== doc.realm || observed?.scope !== doc.scope || observed?.path !== doc.path) throw new Error("Unmatched parser identity observation");
      for (const key of ["preloads", "assets"]) {
        const publicRows = observed[key].map(({ url, ...row }) => row);
        if (JSON.stringify(publicRows) !== JSON.stringify(doc[key])) throw new Error("Parser declarations changed during URL identity observation");
      }
      for (const key of ["preloads", "assets"]) doc[key] = observed[key].map(({ url, ...row }) => ({ ...row, urlSha256: urlHash(url) }));
      const url = URL.parse(observed.url);
      doc.identityObservation = { startedAt, finishedAt: performance.now(), uniqueId: binding.uniqueId, documentSha256: urlHash(observed.url),
        ...(loopbackHTTP(url) ? { loopbackPort: Number(url.port || 80) } : {}) };
    }).catch(() => { this.observationFailures.push({ phase: "parser-url-identity", at: performance.now(), error: "Native parser URL identity observation unavailable or changed" }); });
    this.pendingDocuments.push(pending); return pending;
  }
  async finishObservation({ observationMs = 250, realms = [] } = {}, beforeSeal) {
    await Promise.all(this.pendingDocuments);
    this.boundaries.terminalStartedAt = performance.now();
    await new Promise((resolve) => setTimeout(resolve, observationMs));
    for (const realm of new Set(realms)) await this.probeRealm(realm);
    if (beforeSeal) {
      // A Node timer can wake before the entire observation interval elapsed.
      const deadline = this.boundaries.terminalStartedAt + observationMs;
      for (let remaining; (remaining = deadline - performance.now()) > 0;)
        await new Promise((resolve) => setTimeout(resolve, Math.ceil(remaining)));
      await beforeSeal();
    }
    await this.sampleNativeClock("terminal");
    await this.inventory("terminal"); this.boundaries.endedAt = performance.now();
    return this.snapshot();
  }
  async bindRealm(realm) {
    if (this.realms.has(realm)) return;
    for (const context of this.contexts.values()) {
      if (!context.live || !context.default) continue;
      try {
        if (!context.uniqueId) throw new Error("Default context lacks native unique identity");
        const result = await this.cdp.send("Runtime.evaluate", { expression: "globalThis.__fullstackBrowserAudit?.checkpoint()?.realm ?? null", uniqueContextId: context.uniqueId, returnByValue: true, silent: true });
        if (result.result?.value === realm) {
          this.realms.set(realm, { realm, context: context.context, uniqueId: context.uniqueId, frame: context.frame,
            loader: this.frames.get(context.frame)?.loader ?? null, observedAt: performance.now() }); return;
        }
      } catch (error) {
        // A real navigation can destroy the context during the read. Preserve
        // that failed association; never assign a replacement context by guess.
        this.events.push({ event: "realm-association-failed", receivedAt: performance.now(), context: context.context, error: error.message });
      }
    }
  }
  snapshot() {
    return structuredClone({ schema: "native-browser-platform-lifetimes/v2", target: this.target, boundaries: this.boundaries, observationFailures: this.observationFailures,
      contextConfiguration: this.contextConfiguration, documents: this.documents,
      coverage: { runtime: this.domains.has("Runtime"), pageFrames: this.domains.has("Page"), pageNetwork: this.domains.has("Network"), browserTargetDiscovery: this.discovery,
        workerNetwork: false, serverSocketPeerClosure: false, sharedWorkerOwnership: false },
      realms: [...this.realms.values()], events: this.events,
      limits: ["Target destruction is not server-side socket closure", "Missing close/destroy receipts remain unknown, not zero",
        "Shared/service worker lifetime is not owned by a document without additional proof", "No retired DOM or successful event probe follows from realm destruction"] });
  }
  async probeRealm(realm, timeoutMs = 1000) {
    const observed = this.realms.get(realm);
    if (!observed?.uniqueId) return { realm, outcome: "unavailable", reason: "Old realm has no observed unique context identity" };
    const receipt = { event: "unique-context-read-probe", receivedAt: performance.now(), realm, uniqueId: observed.uniqueId, outcome: null, error: null, timeoutMs };
    this.events.push(receipt);
    let timer;
    try {
      await Promise.race([this.cdp.send("Runtime.evaluate", { expression: "1", uniqueContextId: observed.uniqueId, returnByValue: true, silent: true }),
        new Promise((_, reject) => { timer = setTimeout(() => reject(Object.assign(new Error("Unique-context observer probe deadline exceeded"), { code: "observer-probe-timeout" })), timeoutMs); })]);
      receipt.outcome = "still-executable";
    } catch (error) {
      receipt.error = error.message;
      receipt.outcome = error.code === "observer-probe-timeout" ? "probe-timeout" : notFound(error.message) ? "context-not-found" : "probe-failed";
    } finally { clearTimeout(timer); receipt.finishedAt = performance.now(); }
    return structuredClone(receipt);
  }
  async close() { if (this.targets) await this.targets.detach(); }
}

function redirectDispatchIdentities(events) {
  const chains = new Map(), identities = new Map();
  for (const e of events.filter((e) => e.event === "Network.requestWillBeSent")) {
    if (!chains.has(e.request)) chains.set(e.request, []);
    chains.get(e.request).push(e);
  }
  for (const [request, chain] of chains) {
    if (chain.length < 2) continue;
    const extra = events.filter((e) => e.event === "Network.requestWillBeSentExtraInfo" && e.request === request);
    // Independent network-stack receipts count dispatches even when a same-URL
    // requestWillBeSent hop is deleted. Missing/ambiguous pairings stay unknown.
    if (extra.length !== chain.length || extra.some((e, i) => !Number.isFinite(e.at) || e.at < 0 || i && e.at <= extra[i - 1].at)) continue;
    chain.forEach((dispatch, i) => identities.set(dispatch, extra[i].at));
  }
  return identities;
}
function redirectTerminal(prior, continuation, identities) {
  const d = prior?.dispatch, r = continuation.redirectResponse;
  // The request ID is deliberately reused by CDP. Only the actual redirect
  // response identifies which URL immediately preceded this continuation.
  if (!d || prior.response || prior.terminal || d.frame !== continuation.frame || d.loader !== continuation.loader || d.type !== continuation.type
    || !r || !/^[a-f0-9]{64}$/.test(d.urlSha256 ?? "") || r.urlSha256 !== d.urlSha256 || r.scheme !== d.scheme || r.path !== d.path
    || continuation.redirectHasExtraInfo !== true || !identities.has(d) || r.timing?.requestTime !== identities.get(d)
    || r.status !== continuation.redirectStatus || !Number.isInteger(r.status) || r.status < 300 || r.status >= 400
    || !Number.isFinite(d.at) || !Number.isFinite(continuation.at) || continuation.at < d.at) return null;
  return { event: "native-redirect", status: r.status, receivedAt: continuation.receivedAt, at: continuation.at, response: structuredClone(r) };
}

function networkCoverage(journal, requests, sockets = [], routeReads = [], historyHomes = []) {
  const reasons = [], events = journal.events, b = journal.boundaries ?? {};
  const text = (value) => typeof value === "string" && value.length > 0;
  const path = (value) => text(value) && value.startsWith("/");
  const finite = (value) => Number.isFinite(value) && value >= 0;
  const hash = (value) => typeof value === "string" && /^[a-f0-9]{64}$/.test(value);
  const clocks = events.filter((e) => e.event === "native-clock-sample"), initial = clocks.filter((e) => e.phase === "initial-native-clock"), terminal = clocks.filter((e) => e.phase === "terminal-native-clock");
  const clock = initial[0], end = terminal[0];
  const validClocks = initial.length === 1 && terminal.length === 1 && [clock, end].every((e) => finite(e.at) && finite(e.startedAt) && finite(e.receivedAt) && e.startedAt <= e.receivedAt)
    && clock.receivedAt <= b.startedAt && end.startedAt >= b.terminalStartedAt && end.receivedAt <= b.endedAt && clock.at <= end.at;
  if (!validClocks) reasons.push("Bounded native monotonic-clock observations unavailable");
  const withinNativeClock = (e) => validClocks && finite(e.at) && e.at >= clock.at && e.at <= end.at
    // A CDP timestamp cannot be later than delivery on the host. The initial
    // round trip supplies a conservative clock-offset envelope, not an epsilon.
    && e.at <= clock.at + (e.receivedAt - clock.startedAt) / 1000;
  const headersAt = (response) => {
    const timing = response?.timing;
    return finite(timing?.requestTime) && finite(timing?.receiveHeadersEnd) ? timing.requestTime + timing.receiveHeadersEnd / 1000 : null;
  };
  if (journal.coverage?.pageFrames !== true || journal.coverage?.pageNetwork !== true
    || !["Page", "Network"].every((domain) => events.some((e) => e.event === "domain-enabled" && e.domain === domain && e.receivedAt <= b.startedAt))) reasons.push("Native Page/Network domain coverage unavailable");
  if (!Number.isFinite(b.startedAt) || !Number.isFinite(b.endedAt) || b.endedAt < b.startedAt
    || events.some((e, i) => !Number.isFinite(e.receivedAt) || i && e.receivedAt < events[i - 1].receivedAt)) reasons.push("Native network observation bounds/order unavailable");
  for (const { dispatch: d, response: r, terminal: t } of requests) {
    if (![d.request, d.frame, d.loader, d.type].every(text) || !hash(d.urlSha256) || !hash(d.document?.urlSha256) || !text(d.method) || !/^[A-Z!#$%&'*+.^_`|~-]+$/.test(d.method)
      || !["http:", "https:"].includes(d.scheme) || !path(d.path) || !["http:", "https:"].includes(d.document?.scheme) || !path(d.document?.path)
      || typeof d.sameDocumentOrigin !== "boolean" || !text(d.initiator?.type) || typeof d.initiator?.sameDocumentOrigin !== "boolean"
      || !withinNativeClock(d) || !finite(d.receivedAt) || d.receivedAt < b.startedAt || d.receivedAt > b.endedAt
      || !(d.redirectStatus === null || Number.isInteger(d.redirectStatus) && d.redirectStatus >= 300 && d.redirectStatus < 400)) reasons.push(`Request ${d.request} lacks mandatory native dispatch fields`);
    if (!t || !finite(t.receivedAt) || t.receivedAt < d.receivedAt || t.receivedAt > b.endedAt
      || !withinNativeClock(t) || t.at < d.at) reasons.push(`Request ${d.request} lacks an ordered terminal receipt`);
    if (t?.event === "Network.loadingFailed" && (typeof t.canceled !== "boolean" || typeof t.errorText !== "string"
      || !(t.blockedReason === null || text(t.blockedReason)))) reasons.push(`Request ${d.request} lacks native failure fields`);
    if (t?.event === "native-redirect" && (!(t.status >= 300 && t.status < 400) || headersAt(t.response) === null
      || headersAt(t.response) < d.at || headersAt(t.response) > t.at)) reasons.push(`Request ${d.request} lacks a valid timed redirect receipt`);
    if (t?.event === "Network.loadingFinished" && !r) reasons.push(`Request ${d.request} lacks its native response receipt`);
    if (r && (r.frame !== d.frame || r.loader !== d.loader || r.type !== d.type || !Number.isInteger(r.status) || r.status < 100 || r.status > 599
      || !withinNativeClock(r) || r.at < d.at || !finite(r.receivedAt) || typeof r.hasCsp !== "boolean" || typeof r.mime !== "string"
      || r.receivedAt < d.receivedAt || r.receivedAt > (t?.receivedAt ?? b.endedAt))) reasons.push(`Request ${d.request} has unmatched response identity/status/order`);
    // responseReceived.timestamp is notification time and can follow the native
    // transfer finish. Actual response header timing must precede that finish.
    if (r && (headersAt(r) === null || headersAt(r) < d.at || headersAt(r) > r.at || headersAt(r) > t?.at)) reasons.push(`Request ${d.request} lacks consistent native response/terminal timing`);
  }
  for (const { created: c, handshake: h, closed: end } of sockets) {
    if (!text(c.request) || !["ws:", "wss:"].includes(c.scheme) || !path(c.path)
      || !finite(c.receivedAt) || c.receivedAt < b.startedAt || c.receivedAt > b.endedAt) reasons.push("Incomplete native WebSocket creation receipt");
    if (!h || h.request !== c.request || !Number.isInteger(h.status) || h.status < 100 || h.status > 599
      || !withinNativeClock(h) || h.receivedAt < c.receivedAt || h.receivedAt > b.endedAt) reasons.push(`Page socket ${c.request} lacks an ordered native handshake receipt`);
    if (!end || end.request !== c.request || !withinNativeClock(end) || end.receivedAt < c.receivedAt || end.receivedAt > b.endedAt
      || h && (end.receivedAt < h.receivedAt || end.at < h.at)) reasons.push(`Page socket ${c.request} lacks an ordered native close receipt`);
  }
  // Page commits are independent positive receipts: deleting the entire Network
  // stream cannot turn an observed HTTP navigation into empty-network success.
  if (events.some((e) => e.event === "Page.frameNavigated" && (![e.frame, e.loader, e.scheme, e.navigationType].every(text)
    || ["http:", "https:"].includes(e.scheme) && !path(e.path)))) reasons.push("Native committed document identity/scheme unavailable");
  const commits = events.filter((e) => e.event === "Page.frameNavigated" && ["http:", "https:"].includes(e.scheme)
    && e.receivedAt >= b.startedAt && e.receivedAt <= b.endedAt);
  if (!commits.length) reasons.push("No native HTTP document commits observed");
  for (const commit of commits) {
    const matches = requests.filter(({ dispatch: d, terminal: t }) => t?.event !== "native-redirect" && d.type === "Document" && d.frame === commit.frame && d.loader === commit.loader
      && d.scheme === commit.scheme && d.path === commit.path);
    if (matches.length !== 1 || !matches[0].response || matches[0].terminal?.event !== "Network.loadingFinished"
      || matches[0].response.receivedAt > commit.receivedAt) reasons.push(`Committed HTTP loader ${commit.loader} lacks matched document/request/response/terminal receipts`);
  }
  const finishedDocuments = requests.filter((r) => r.dispatch.type === "Document" && r.terminal?.event === "Network.loadingFinished");
  for (const { dispatch: d, terminal: t } of finishedDocuments) {
    const matches = commits.filter((c) => c.frame === d.frame && c.loader === d.loader && c.scheme === d.scheme && c.path === d.path
      && c.receivedAt >= d.receivedAt && c.receivedAt <= t.receivedAt);
    if (matches.length !== 1) reasons.push(`HTTP document ${d.request} lacks a unique matched native commit`);
    if (!Array.isArray(journal.documents) || !journal.documents.some((doc) => doc?.frame === d.frame && doc.loader === d.loader && finite(doc.observedAt)
      && doc.observedAt >= matches[0]?.receivedAt && doc.observedAt <= b.endedAt)) reasons.push(`HTTP document ${d.request} lacks an observed parser inventory`);
  }
  // A parser read can observe a new live URL in the existing Document. Keep
  // its committed origin and prove the change separately from any new loader.
  const previous = new Map(), inventories = new Set();
  const namespaces = events.filter((e) => e.event === "native-network-observer");
  const namespace = namespaces[0];
  function routeRead(prior, doc, binding) {
    const { doc: before, document } = prior;
    const { dispatch: origin } = document;
    if (journal.contextConfiguration?.javaScriptEnabled !== true || journal.coverage?.runtime !== true
      || !Array.isArray(journal.observationFailures) || journal.observationFailures.length
      || !events.some((e) => e.event === "domain-enabled" && e.domain === "Runtime" && e.receivedAt <= b.startedAt)
      || doc.frame !== journal.target?.target || doc.frame !== before.frame || doc.loader !== before.loader
      || doc.realm !== before.realm || doc.identityObservation.uniqueId !== before.identityObservation.uniqueId
      || namespaces.length !== 1 || namespace.targetId !== doc.frame || namespace.namespaceKind !== "observer-assigned"
      || !text(namespace.observerSession) || namespace.receivedAt > b.startedAt) return null;
    const created = events.filter((e) => e.event === "Runtime.executionContextCreated" && e.default === true
      && e.context === binding.context && e.uniqueId === binding.uniqueId && e.frame === doc.frame);
    if (created.length !== 1 || !Number.isInteger(binding.context) || !finite(binding.observedAt)
      || created[0].receivedAt > binding.observedAt || binding.observedAt > before.observedAt
      || events.some((e) => e.receivedAt >= created[0].receivedAt && e.receivedAt <= doc.identityObservation.finishedAt && e !== created[0]
        && (["Page.frameNavigated", "Page.frameDetached"].includes(e.event) && e.frame === doc.frame
          || e.event === "Runtime.executionContextCreated" && (e.context === binding.context || e.default === true && e.frame === doc.frame)
          || e.event === "Runtime.executionContextDestroyed" && (e.context === binding.context || e.uniqueId === binding.uniqueId)
          || e.event === "Runtime.executionContextsCleared"))) return null;
    const svelteKit = journal.contextConfiguration.svelteKitData === true;
    const hotwireHome = journal.contextConfiguration.hotwireHome === true && doc.path === "/";
    const livewireHome = journal.contextConfiguration.livewireHome === true && doc.path === "/";
    if (hotwireHome && svelteKit) return null;
    if (livewireHome) {
      const port = doc.identityObservation.loopbackPort;
      if (hotwireHome || svelteKit || !before.path.startsWith("/marketplace/") || before.scope === doc.scope
        || !Number.isInteger(port) || port < 1 || port > 65535
        || doc.identityObservation.documentSha256 !== urlHash(new URL(`http://127.0.0.1:${port}/`).href)) return null;
    }
    const candidates = requests.filter(({ dispatch: d }) => d.frame === doc.frame && d.loader === doc.loader
      && (svelteKit ? d.svelteKitDestination?.urlSha256 : d.urlSha256) === doc.identityObservation.documentSha256
      && d.receivedAt >= before.identityObservation.finishedAt
      && d.receivedAt <= doc.observedAt);
    // A speculative Turbo GET can have the same URL as the navigation. Its
    // request remains in the native ledger and never supplies the parser read.
    const purpose = ({ dispatch }) => {
      const rows = events.filter((e) => e.event === "Network.requestWillBeSentExtraInfo" && e.request === dispatch.request);
      return rows.length === 1 ? rows[0].turboPurpose : undefined;
    };
    if (hotwireHome && (candidates.length > 2 || candidates.some((candidate) => !["absent", "prefetch"].includes(purpose(candidate))))) return null;
    const navigations = hotwireHome ? candidates.filter((candidate) => purpose(candidate) === "absent") : candidates;
    if (navigations.length !== 1) return null;
    const request = navigations[0], { dispatch: d, response: r, terminal: t } = request;
    const dataPath = (doc.path === "/" ? "" : doc.path) + "/__data.json";
    const matchesType = svelteKit ? svelteKitDataType : (type) => typeof type === "string" && /^text\/html(?:\s*;|$)/i.test(type);
    if (d.type !== "Fetch" || d.method !== "GET" || d.redirectStatus !== null || d.path !== (svelteKit ? dataPath : doc.path)
      || d.scheme !== origin.scheme
      || d.sameDocumentOrigin !== true || d.document?.urlSha256 !== before.identityObservation.documentSha256
      || d.document?.scheme !== origin.scheme || d.document?.path !== before.path
      || r?.status !== 200 || !matchesType(r.mime) || t?.event !== "Network.loadingFinished"
      || requests.filter(({ dispatch }) => dispatch.request === d.request).length !== 1) return null;
    const stack = events.filter((e) => e.event === "Network.requestWillBeSentExtraInfo" && e.request === d.request);
    const bodies = events.filter((e) => ["native-response-body", "native-document-body"].includes(e.event) && e.request === d.request);
    const body = bodies[0];
    if (stack.length !== 1 || !withinNativeClock(stack[0]) || stack[0].at !== r.timing?.requestTime
      || bodies.length !== 1 || body.event !== "native-response-body" || body.originId !== nativeOriginId(namespace, d, 0)
      || body.observerSession !== namespace.observerSession || body.targetId !== namespace.targetId || body.hop !== 0
      || body.dispatchAt !== d.at || body.frame !== d.frame || body.loader !== d.loader || body.urlSha256 !== d.urlSha256
      || body.method !== d.method || body.status !== r.status || !hash(body.bodySha256)
      || !Number.isSafeInteger(body.bytes) || body.bytes <= 0 || body.bytes > 16 * 1024 ** 2
      || ![body.queuedAt, body.startedAt, body.receivedAt].every(finite)
      || !(t.receivedAt <= body.queuedAt && body.queuedAt <= body.startedAt && body.startedAt <= body.receivedAt
        && body.receivedAt <= doc.observedAt && body.receivedAt - body.queuedAt <= 1000)) return null;
    if (svelteKit || hotwireHome) {
      const histories = events.filter((e) => e.event === "Page.navigatedWithinDocument" && (hotwireHome
        ? e.receivedAt >= before.identityObservation.finishedAt && e.receivedAt <= b.endedAt
        : e.frame === doc.frame && e.receivedAt > before.identityObservation.finishedAt && e.receivedAt <= doc.observedAt));
      const [h] = histories;
      if (svelteKit && d.svelteKitDestination.path !== doc.path || histories.length !== 1 || h.frame !== doc.frame || h.navigationType !== "historyApi"
        || h.loader !== doc.loader || h.scheme !== d.scheme || h.path !== doc.path || h.urlSha256 !== doc.identityObservation.documentSha256
        || t.receivedAt > h.receivedAt || h.receivedAt > doc.observedAt) return null;
      return { before, doc, document, request, ...(hotwireHome ? { hotwireHistory: h } : { svelteKitHistory: h }) };
    }
    if (livewireHome && d.initiator?.type !== "script") return null;
    return { before, doc, document, request, ...(livewireHome ? { livewireHome } : {}) };
  }
  if (!Array.isArray(journal.documents)) reasons.push("Native parser inventory unavailable");
  else for (const doc of journal.documents) {
    if (![doc?.observer, doc?.realm, doc?.scope, doc?.frame, doc?.loader].every(text) || !path(doc?.path) || !finite(doc?.observedAt)
      || doc.observedAt < b.startedAt || doc.observedAt > b.endedAt || typeof doc.hasMetaCsp !== "boolean"
      || !Array.isArray(doc.assets) || !Array.isArray(doc.preloads)) { reasons.push("Incomplete native parser inventory fields"); continue; }
    const matched = commits.filter((c) => c.frame === doc.frame && c.loader === doc.loader && c.path === doc.path && c.receivedAt <= doc.observedAt);
    const identity = doc.identityObservation;
    const bindings = Array.isArray(journal.realms) ? journal.realms.filter((r) => r?.realm === doc.realm) : [];
    const binding = bindings[0];
    const bound = identity && text(identity.uniqueId) && hash(identity.documentSha256) && finite(identity.startedAt) && finite(identity.finishedAt)
      && doc.observedAt <= identity.startedAt && identity.startedAt <= identity.finishedAt && identity.finishedAt <= b.endedAt
      && bindings.length === 1 && binding.uniqueId === identity.uniqueId && binding.frame === doc.frame && binding.loader === doc.loader;
    const documents = bound ? finishedDocuments.filter(({ dispatch: d }) => d.frame === doc.frame && d.loader === doc.loader
      && d.path === doc.path && d.urlSha256 === identity.documentSha256) : [];
    const prior = previous.get(doc.frame), document = documents[0];
    if (doc.historyHome !== undefined) {
      const { clickedAt, seenAt } = doc.historyHome ?? {};
      const before = prior?.doc;
      // Capture records only main-target history. A wrong frame or a detour
      // after the last parser read cannot hide an extra event before the seal.
      const history = events.filter((e) => e.event === "Page.navigatedWithinDocument"
        && e.receivedAt >= before?.observedAt && e.receivedAt <= b.endedAt);
      const [landing] = history;
      const created = bound ? events.filter((e) => e.event === "Runtime.executionContextCreated" && e.default === true
        && e.context === binding.context && e.uniqueId === binding.uniqueId && e.frame === doc.frame) : [];
      if (!bound || journal.contextConfiguration?.leptosHome !== true || journal.contextConfiguration.javaScriptEnabled !== true
        || journal.coverage?.runtime !== true
        || !events.some((e) => e.event === "domain-enabled" && e.domain === "Runtime" && e.receivedAt <= b.startedAt)
        || doc !== journal.documents.at(-1) || doc.path !== "/" || doc.frame !== journal.target?.target
        || !before || before.path === "/" || before.loader !== doc.loader || before.realm !== doc.realm || before.scope === doc.scope
        || before.identityObservation?.uniqueId !== identity.uniqueId || !inventories.has(prior.document)
        || created.length !== 1 || !Number.isInteger(binding.context) || !finite(created[0].receivedAt) || !finite(binding.observedAt)
        || created[0].receivedAt > binding.observedAt || binding.observedAt > before.observedAt
        || ![clickedAt, seenAt].every(finite) || before.identityObservation.finishedAt > clickedAt
        || seenAt > doc.observedAt || !landing || history.length !== 1 || landing.receivedAt < clickedAt || landing.receivedAt > seenAt
        || landing.frame !== doc.frame || landing.navigationType !== "historyApi" || landing.loader !== doc.loader || landing.scheme !== "http:"
        || landing.path !== "/" || landing.urlSha256 !== identity.documentSha256 || matched.length || documents.length
        || landing.urlSha256 !== prior.document.dispatch.homeUrlSha256
        || events.some((e) => e !== created[0] && e.receivedAt >= created[0].receivedAt && e.receivedAt <= identity.finishedAt
          && (["Page.frameNavigated", "Page.frameDetached"].includes(e.event) && e.frame === doc.frame
            || e.event === "Runtime.executionContextsCleared"
            || e.event === "Runtime.executionContextCreated" && (e.context === binding.context || e.uniqueId === binding.uniqueId
              || e.frame === doc.frame && e.default === true)
            || e.event === "Runtime.executionContextDestroyed" && (e.context === binding.context || e.uniqueId === binding.uniqueId))))
        reasons.push("Leptos Home has no bound same-document history observation");
      else historyHomes.push({ before, doc, document: prior.document, landing });
    } else if (matched.length === 1 && documents.length === 1
      && (!prior || prior.document !== document || prior.doc.identityObservation.documentSha256 === identity.documentSha256)) {
      inventories.add(document);
      previous.set(doc.frame, { doc, document });
    } else if (bound && prior) {
      const route = routeRead(prior, doc, binding);
      if (route) {
        routeReads.push(route);
        previous.set(doc.frame, { doc, document: prior.document });
      } else reasons.push("Parser URL identity observation unavailable or unmatched");
    } else {
      if (matched.length !== 1) reasons.push("Parser inventory lacks a unique matched native HTTP commit");
      reasons.push("Parser URL identity observation unavailable or unmatched");
    }
    if (doc.preloads.some((p) => !p || typeof p.rel !== "string" || typeof p.as !== "string" || !path(p.path) || typeof p.sameOrigin !== "boolean")) reasons.push("Incomplete native preload declaration fields");
    const declarations = [
      ...doc.assets.map((a) => ({ ...a, valid: a && ["Stylesheet", "Image"].includes(a.type) })),
      ...doc.preloads.filter((p) => p && typeof p.rel === "string" && typeof p.as === "string" && isScriptPreload(p)).map((p) => ({ ...p, type: "Script", valid: true })),
    ];
    for (const a of declarations) {
      if (!a.valid || !path(a.path) || !hash(a.urlSha256) || a.sameOrigin !== true) { reasons.push("Parser asset has unknown native request coverage"); continue; }
      if (!requests.some(({ dispatch: d }) => d.frame === doc.frame && d.loader === doc.loader && d.path === a.path && d.type === a.type
        && d.urlSha256 === a.urlSha256 && d.receivedAt <= doc.observedAt)) reasons.push(`Observed parser asset ${a.path} lacks a matched native dispatch`);
    }
  }
  if (finishedDocuments.some((r) => !inventories.has(r))) reasons.push("Completed native Document lacks its own parser URL inventory");
  return reasons;
}

export function replacedRealm(before, after) {
  if (!before?.scope || !after || before.scope === after.scope || before.realm === after.realm) return null;
  return { scope: before.scope, owned: null, basis: "Native document realm replaced", probeAvailable: false,
    reason: "A destroyed realm cannot supply a fresh retired-DOM observation; no zero counts or successful event probe are invented" };
}

export function defaultIconForDocument(dispatch, doc) {
  const identity = doc.identityObservation, port = identity?.loopbackPort;
  return doc.frame === dispatch.frame && doc.loader === dispatch.loader && doc.path === dispatch.document?.path
    && identity?.documentSha256 === dispatch.document?.urlSha256
    && Number.isInteger(port) && port >= 1 && port <= 65535
    && dispatch.urlSha256 === urlHash(new URL(`http://127.0.0.1:${port}/favicon.ico`).href);
}

export function nativeRequestClock(events) {
  // Network coverage validates the clock samples. A late delivery does not
  // prove that the native event happened after a host-side boundary.
  const clocks = events.filter((r) => r.event === "native-clock-sample" && ["initial-native-clock", "terminal-native-clock"].includes(r.phase));
  const earliest = Math.max(...clocks.map((r) => r.startedAt - r.at * 1000));
  const latest = Math.min(...clocks.map((r) => r.receivedAt - r.at * 1000));
  if (clocks.length !== 2 || !(earliest <= latest)) return null;
  const earliestHost = (row) => earliest + row.at * 1000;
  const latestHost = (row) => Math.min(row.receivedAt, latest + row.at * 1000);
  const observedAfterNativeStart = (row) => Number.isFinite(row.at) && row.at >= 0 && earliestHost(row) <= row.receivedAt;
  const dispatchedAfter = (row, actionAt) => observedAfterNativeStart(row) && earliestHost(row) > actionAt;
  // The response clock was matched to its independent network-stack receipt.
  const startedAfter = ({ dispatch, response }, actionAt) => {
    const at = response?.timing?.requestTime;
    return Number.isFinite(at) && at >= 0 && earliestHost({ at }) > actionAt && dispatchedAfter(dispatch, actionAt);
  };
  return { dispatchedAfter, startedAfter, latestHost, observedAfterNativeStart };
}

// Playwright omits favicon URLs indiscriminately. Account separately for
// an icon at the default URL, without guessing whether HTML declared it.
const contradictsPreWireIcon = (event) => ["Network.requestWillBeSentExtraInfo", "Network.responseReceivedExtraInfo",
  "Network.responseReceived", "Network.loadingFinished", "native-document-body", "native-response-body"].includes(event);

export const nativeNetworkEvent = (row) => (typeof row?.event === "string" && row.event.startsWith("Network."))
  || row?.event === "native-response-body" || row?.event === "native-document-body";

function canceledBrowserIcons(journal, requests, home, routes = []) {
  const candidates = new Map(), contradicted = new Set(), bound = new Map();
  for (const { dispatch: d, response, terminal: t } of requests) {
    if (d.frame === journal.target?.target && d.scheme === "http:" && d.path === "/favicon.ico"
      && d.type === "Other" && d.method === "GET" && d.sameDocumentOrigin === true
      && d.prefetchPurpose === undefined && d.linkPreload === undefined
      && d.redirectStatus === null && d.redirectResponse === null && d.redirectHasExtraInfo === false
      && isDeepStrictEqual(d.initiator, { type: "other", scheme: null, path: null, urlSha256: null, sameDocumentOrigin: false, line: null, request: null })
      && !response && t?.event === "Network.loadingFailed" && t.canceled === true && t.errorText === "net::ERR_ABORTED"
      && t.blockedReason === null && t.receivedAt <= journal.boundaries?.endedAt) candidates.set(d, t);
  }
  if (!candidates.size) return bound;
  const documents = requests.filter(({ dispatch, response, terminal }) =>
    dispatch.type === "Document" && response && terminal?.event === "Network.loadingFinished");
  const seen = new Set(), clock = (home || routes.some(({ svelteKitHistory, hotwireHistory, livewireHome }) => svelteKitHistory || hotwireHistory || livewireHome))
    && nativeRequestClock(journal.events);
  let commit = null;
  for (const e of journal.events) {
    if (e.frame === journal.target?.target) {
      if (e.event === "Page.frameNavigated") commit = e;
      if (e.event === "Page.frameDetached") commit = null;
    }
    if (e.event === "Network.requestWillBeSent") {
      if (seen.has(e.request)) contradicted.add(e.request);
      seen.add(e.request);
      const canceled = candidates.get(e);
      if (!canceled || commit?.parent !== null || commit.scheme !== "http:" || commit.loader !== e.loader
        || e.document?.scheme !== "http:" || !/^[a-f0-9]{64}$/.test(commit.iconDocumentSha256 ?? "")
        || commit.defaultIconSha256 !== e.urlSha256) continue;
      const committed = documents.find(({ dispatch: d, response, terminal }) => d.frame === e.frame && d.loader === e.loader
        && d.urlSha256 === commit.iconDocumentSha256 && d.path === commit.path && d.scheme === "http:"
        && response.at <= e.at
        && d.receivedAt <= response.receivedAt && response.receivedAt <= commit.receivedAt && commit.receivedAt <= terminal.receivedAt);
      if (!committed) continue;
      if (e.document.path === commit.path && e.document.urlSha256 === commit.iconDocumentSha256
        && journal.documents?.some((doc) => defaultIconForDocument(e, doc)
          && doc.observedAt >= commit.receivedAt && doc.observedAt <= journal.boundaries.endedAt)) bound.set(e, null);
      // The proved history URL is live on this commit's original loader and
      // default context, not a second HTTP Document or an alias for the old URL.
      else if (home?.document === committed && defaultIconForDocument(e, home.doc)
        && clock?.dispatchedAfter(e, home.landing.receivedAt) && canceled.receivedAt <= home.doc.historyHome.seenAt)
        bound.set(e, home.doc);
      else {
        const matched = routes.filter(({ doc, document, request, svelteKitHistory, hotwireHistory, livewireHome }) => {
          const history = svelteKitHistory ?? hotwireHistory;
          return (doc.path !== "/" || history || livewireHome) && document === committed && defaultIconForDocument(e, doc)
            && request.terminal.at < e.at && request.terminal.receivedAt < e.receivedAt
            && (!history || history.receivedAt < e.receivedAt && clock?.dispatchedAfter(e, history.receivedAt))
            && (!livewireHome || clock?.dispatchedAfter(e, request.terminal.receivedAt)
              && clock.observedAfterNativeStart(canceled) && e.at <= canceled.at)
            && e.receivedAt <= canceled.receivedAt && canceled.receivedAt <= doc.observedAt;
        });
        if (matched.length === 1) bound.set(e, matched[0].doc.path === "/" ? matched[0].doc : null);
      }
    } else if (contradictsPreWireIcon(e.event)) contradicted.add(e.request);
  }
  for (const d of bound.keys()) if (contradicted.has(d.request)) bound.delete(d);
  return bound;
}

// Reuse the native redirect/clock/commit coverage rules without interpreting
// JavaScript or assigning a Playwright request to a native dispatch.
export function nativeNetworkRequests(journal, preNetworkBlocks = new Set()) {
  const requests = [], browserAttempts = [], reasons = [], routeReads = [], historyHomes = [], live = new Map(), events = journal?.events, b = journal?.boundaries;
  if (!Array.isArray(events) || !b || ![b.startedAt, b.applicationStartedAt, b.terminalStartedAt, b.endedAt].every((v, i, all) => Number.isFinite(v) && v >= 0 && (!i || all[i - 1] <= v)))
    return { requests, browserAttempts, routeReads, historyHomes, reasons: ["Native network journal/window unavailable"] };
  const identities = redirectDispatchIdentities(events);
  for (const e of events) {
    if (e.event === "Network.requestWillBeSent" && ["http:", "https:"].includes(e.scheme)) {
      if (e.receivedAt < b.applicationStartedAt || e.receivedAt > b.endedAt) reasons.push("Native request outside application observation");
      const prior = live.get(e.request), terminal = prior && redirectTerminal(prior, e, identities);
      if ((!prior && e.redirectStatus !== null) || prior && !terminal) reasons.push("Native request ID reuse lacks complete redirect binding");
      if (terminal) prior.terminal = terminal;
      const row = { dispatch: e, hop: (prior?.hop ?? -1) + 1, response: null, terminal: null };
      requests.push(row); live.set(e.request, row);
    } else if (["Network.responseReceived", "Network.loadingFinished", "Network.loadingFailed"].includes(e.event)) {
      const row = live.get(e.request);
      if (!row) { reasons.push("Orphan native network response/terminal"); continue; }
      if (e.event === "Network.responseReceived") {
        if (row.response || row.terminal) reasons.push("Duplicate/late native network response");
        row.response = e;
      } else {
        if (row.terminal) reasons.push("Duplicate native network terminal");
        row.terminal = e;
      }
    }
  }
  const chains = new Map(), extras = new Map();
  for (const r of requests) { if (!chains.has(r.dispatch.request)) chains.set(r.dispatch.request, []); chains.get(r.dispatch.request).push(r); }
  for (const e of events.filter((e) => e.event === "Network.requestWillBeSentExtraInfo")) {
    if (!extras.has(e.request)) extras.set(e.request, []); extras.get(e.request).push(e);
  }
  for (const request of extras.keys()) if (!chains.has(request)) reasons.push("Orphan native network-stack dispatch receipt");
  const coverage = networkCoverage(journal, requests, [], routeReads, historyHomes);
  const completeCoverage = !coverage.length && Array.isArray(journal.observationFailures) && !journal.observationFailures.length;
  const home = completeCoverage && historyHomes.length === 1 ? historyHomes[0] : null;
  const icons = canceledBrowserIcons(journal, requests, home, completeCoverage ? routeReads : []);
  const clock = events.find((e) => e.event === "native-clock-sample" && e.phase === "initial-native-clock"), endClock = events.find((e) => e.event === "native-clock-sample" && e.phase === "terminal-native-clock");
  for (const [request, chain] of chains) {
    const stack = extras.get(request) ?? [];
    if (chain.length === 1 && icons.has(chain[0].dispatch)) {
      const retainedHome = icons.get(chain[0].dispatch);
      browserAttempts.push(retainedHome ? { ...chain[0], retainedHome } : chain[0]);
      continue;
    }
    // A classified disabled preload can stop before it reaches the HTTP stack.
    // Only its independently observed browser-side dispatch/failure survives.
    if (preNetworkBlocks.has(request)) {
      if (chain.length !== 1 || stack.length !== 0) reasons.push("Blocked preload has conflicting native stack/redirect receipts");
      continue;
    }
    if (stack.length !== chain.length) { reasons.push("Native/network-stack dispatch multiplicity differs"); continue; }
    stack.forEach((e, i) => {
      const r = chain[i], requestTime = r.response?.timing?.requestTime ?? r.terminal?.response?.timing?.requestTime;
      if (!Number.isFinite(e.at) || e.at < 0 || i && e.at <= stack[i - 1].at || e.receivedAt < b.startedAt || e.receivedAt > b.endedAt
        || !clock || !endClock || e.at < clock.at || e.at > endClock.at || e.at > clock.at + (e.receivedAt - clock.startedAt) / 1000
        || requestTime !== undefined && requestTime !== e.at) reasons.push("Native/network-stack dispatch clock identity differs");
    });
  }
  reasons.push(...coverage);
  return { requests: requests.filter((r) => !icons.has(r.dispatch)), browserAttempts, routeReads, historyHomes, reasons: [...new Set(reasons)] };
}

// This proof is deliberately separate from the shared DOM/event-probe oracle.
// Native loading failures are terminal receipts, NOT successful functional work.
export function validatePlatformRetirement(journal, { realm, retiredAt, observationMs = 250, maxProbeMs = 1000 } = {}) {
  const result = { schema: "native-platform-retirement-proof/v1", outcome: "unknown", reasons: [], binding: null,
    destruction: null, replacement: null, terminalProbe: null, requests: [], sockets: [], nativeFailures: [],
    scope: "One observed default document realm; no retired DOM/count/event probe, worker-network or server-peer cleanup proof" };
  const unknown = (message) => result.reasons.push(message);
  let failed = false;
  const finish = () => { result.outcome = failed ? "failed" : result.reasons.length ? "unknown" : "proved"; return structuredClone(result); };
  const finite = (value) => Number.isFinite(value) && value >= 0;
  if (journal?.schema !== "native-browser-platform-lifetimes/v2" || !Array.isArray(journal.events) || !Array.isArray(journal.realms)) {
    unknown("Complete v2 platform journal unavailable"); return finish();
  }
  if (journal.events.some((e) => !e || typeof e.event !== "string" || e.event === "Runtime.executionContextsCleared" && (!Array.isArray(e.contexts) || e.contexts.some((c) => !c)))
    || journal.realms.some((r) => !r || typeof r.realm !== "string")) {
    unknown("Malformed native event/realm records"); return finish();
  }
  const events = journal.events, b = journal.boundaries ?? {}, target = journal.target, coverage = journal.coverage;
  if (!realm || !finite(retiredAt) || !finite(observationMs) || observationMs <= 0 || !finite(maxProbeMs) || maxProbeMs <= 0) {
    unknown("Invalid consumer identity or observation/probe bounds"); return finish();
  }
  if (!target?.context || target.type !== "page" || !target.target || coverage?.runtime !== true || coverage.pageFrames !== true
    || coverage.pageNetwork !== true || coverage.browserTargetDiscovery !== true
    || !Array.isArray(journal.observationFailures) || journal.observationFailures.length) unknown("Incomplete native domain/discovery coverage");
  if (![b.startedAt, b.applicationStartedAt, b.terminalStartedAt, b.endedAt].every(finite)
    || !(b.startedAt <= b.applicationStartedAt && b.applicationStartedAt <= retiredAt && retiredAt <= b.terminalStartedAt
      && b.endedAt - b.terminalStartedAt >= observationMs)) unknown("Observation does not span application start through bounded terminal interval");
  if (events.some((e, index) => !finite(e.receivedAt) || index && e.receivedAt < events[index - 1].receivedAt)) unknown("Journal event order/timestamps unavailable");
  const inventories = events.filter((e) => e.event === "Target.getTargets"), initial = inventories.filter((e) => e.phase === "initial"), terminal = inventories.filter((e) => e.phase === "terminal");
  if (initial.length !== 1 || terminal.length !== 1 || !Array.isArray(initial[0]?.targets) || !Array.isArray(terminal[0]?.targets)
    || !Array.isArray(initial[0].observedContexts) || !Array.isArray(terminal[0].observedContexts)
    || [...initial[0].observedContexts, ...terminal[0].observedContexts].some((c) => !c || !Number.isInteger(c.context) || typeof c.uniqueId !== "string" || !c.uniqueId || !c.frame)
    || [...initial[0].targets, ...terminal[0].targets].some((t) => !t || typeof t.target !== "string" || typeof t.type !== "string")
    || !finite(initial[0].startedAt) || !finite(terminal[0].startedAt) || initial[0].startedAt > initial[0].receivedAt
    || terminal[0].startedAt > terminal[0].receivedAt || initial[0].receivedAt > b.startedAt
    || terminal[0].startedAt < b.terminalStartedAt || terminal[0].receivedAt > b.endedAt) {
    unknown("Complete initial/terminal target inventories unavailable"); return finish();
  }
  for (const domain of ["Runtime", "Page", "Network"]) if (!events.some((e) => e.event === "domain-enabled" && e.domain === domain && e.receivedAt <= initial[0].startedAt)) unknown(`Initial ${domain} enable receipt absent`);
  const contextKey = (c) => JSON.stringify([c.context, c.uniqueId, c.frame, c.default]);
  const contexts = new Map();
  for (const c of initial[0].observedContexts) {
    if (!c?.uniqueId || !Number.isInteger(c.context) || !c.frame) unknown("Initial execution-context identity incomplete");
    else { if (contexts.has(c.context)) unknown("Duplicate initial execution context"); contexts.set(c.context, c); }
  }
  for (const e of events.filter((e) => e.receivedAt > initial[0].receivedAt && e.receivedAt <= terminal[0].receivedAt)) {
    if (e.event === "Runtime.executionContextCreated") {
      if (!e.uniqueId || contexts.has(e.context)) unknown("Unmatched/reused live execution-context identity");
      contexts.set(e.context, e);
      if (e.frame !== target?.target) unknown("Child/unknown-frame execution context requires additional ownership coverage");
    }
    if (e.event === "Runtime.executionContextDestroyed") {
      const old = contexts.get(e.context);
      if (!old || e.uniqueId && e.uniqueId !== old.uniqueId) unknown("Unmatched execution-context destruction");
      contexts.delete(e.context);
    }
    if (e.event === "Runtime.executionContextsCleared") {
      const cleared = e.contexts?.map((c) => c.uniqueId).sort(), liveIds = [...contexts.values()].map((c) => c.uniqueId).sort();
      if (JSON.stringify(cleared) !== JSON.stringify(liveIds)) unknown("Context-clear receipt does not match previously live identities");
      contexts.clear();
    }
  }
  if (JSON.stringify([...contexts.values()].map(contextKey).sort()) !== JSON.stringify(terminal[0].observedContexts.map(contextKey).sort())) unknown("Continuous execution-context ledger differs from terminal inventory");
  const live = new Map(initial[0].targets.map((t) => [t.target, t]));
  const discovery = unfilteredTargetDiscovery(events, initial[0]);
  if (!discovery) unknown("Unfiltered target discovery acknowledgement absent or out of order");
  if (!observedBackForwardCacheDisabled(events, target, discovery))
    unknown("Bounded startup observation that Chromium disabled back-forward cache absent");
  const omnibox = startupOmniboxTarget(journal, initial[0], terminal[0], discovery);
  if (live.size !== initial[0].targets.length || new Set(terminal[0].targets.map((t) => t.target)).size !== terminal[0].targets.length) unknown("Duplicate inventory target identities");
  const inspectTarget = (t) => {
    if (typeof t.target !== "string" || !t.target || typeof t.type !== "string" || !t.type) {
      unknown("Missing native target identity"); return;
    }
    if (!t.context && t.type !== "browser") unknown(`Target ${t.target} has unknown browser-context ownership`);
    if (t.context === target?.context && t.target !== omnibox && (t.target !== target.target || t.type !== "page")) unknown(`Application-context target ${t.target} (${t.type}) lacks complete owned page coverage`);
    if (t.target === target?.target && t.context !== target.context) unknown("Owned target changed browser-context identity");
  };
  initial[0].targets.forEach(inspectTarget); terminal[0].targets.forEach(inspectTarget);
  if (!initial[0].targets.some((t) => t.target === target?.target && t.context === target.context)
    || !terminal[0].targets.some((t) => t.target === target?.target && t.context === target.context)) unknown("Owned page target absent from boundary inventory");
  if (!targetsContinuousThroughSeal(journal, discovery, initial[0], terminal[0])) unknown("Native target discovery interrupted before journal seal");
  for (const e of events) {
    if (e.receivedAt > b.endedAt) break;
    if (["Target.targetCreated", "Target.targetInfoChanged"].includes(e.event)) inspectTarget(e);
    if (e.event === "Page.frameNavigated" && e.frame !== target?.target) unknown("Child-frame navigation requires additional ownership coverage");
    if (e.event === "Runtime.executionContextCreated" && e.frame && e.frame !== target?.target) unknown("Child execution context requires additional ownership coverage");
  }
  const bindings = journal.realms.filter((r) => r.realm === realm);
  if (bindings.length !== 1) { unknown("Retired realm has no unique observed native binding"); return finish(); }
  const old = bindings[0]; result.binding = old;
  const created = events.filter((e) => e.event === "Runtime.executionContextCreated" && e.uniqueId === old.uniqueId && e.context === old.context && e.frame === old.frame && e.default === true);
  if (!old.uniqueId || !old.loader || old.frame !== target?.target || created.length !== 1 || created[0]?.receivedAt > old.observedAt || !finite(old.observedAt)
    || old.observedAt < b.applicationStartedAt || old.observedAt > retiredAt
    || !events.some((e) => e.event === "Page.frameNavigated" && e.frame === old.frame && e.loader === old.loader && e.receivedAt <= old.observedAt)) unknown("Default-context/frame/loader/realm association incomplete");
  const destruction = events.find((e) => e.receivedAt >= retiredAt && (e.event === "Runtime.executionContextDestroyed" && e.context === old.context && e.uniqueId === old.uniqueId
    || e.event === "Runtime.executionContextsCleared" && e.contexts?.some((c) => c.context === old.context && c.uniqueId === old.uniqueId)));
  if (!destruction) unknown("Matched old unique-context destruction/clear receipt absent");
  else {
    result.destruction = destruction;
    const commit = events.find((e) => e.event === "Page.frameNavigated" && e.frame === old.frame && e.loader !== old.loader && e.receivedAt >= destruction.receivedAt && e.receivedAt <= b.terminalStartedAt);
    const next = journal.realms.find((r) => r.realm !== realm && r.frame === old.frame && r.loader === commit?.loader && r.uniqueId !== old.uniqueId && r.observedAt >= commit?.receivedAt && r.observedAt <= b.terminalStartedAt);
    if (!commit || commit.navigationType !== "Navigation" || !next || !events.some((e) => e.event === "Runtime.executionContextCreated"
      && e.uniqueId === next.uniqueId && e.context === next.context && e.frame === next.frame && e.default === true)) unknown("Committed replacement default context with a distinct loader/realm absent");
    else result.replacement = { commit, binding: next };
    if (events.some((e) => e.event === "Page.frameDetached" && e.frame === old.frame && e.receivedAt >= retiredAt && e.receivedAt <= b.endedAt)) unknown("Frame detach/swap requires additional coverage");
  }
  const probes = events.filter((e) => e.event === "unique-context-read-probe" && e.realm === realm && e.uniqueId === old.uniqueId && e.receivedAt >= b.terminalStartedAt && e.finishedAt <= b.endedAt);
  const probe = probes.at(-1); result.terminalProbe = probe ?? null;
  if (!probe || probe.outcome !== "context-not-found" || !notFound(probe.error) || !finite(probe.timeoutMs) || probe.timeoutMs > maxProbeMs
    || !finite(probe.finishedAt) || probe.finishedAt < probe.receivedAt || probe.finishedAt - probe.receivedAt > probe.timeoutMs) unknown("Bounded terminal unique-context-not-found receipt absent");
  if (probe?.outcome === "still-executable") { failed = true; unknown("Retired realm still executes at terminal probe"); }
  const requests = new Map(), sockets = new Map(), identities = redirectDispatchIdentities(events);
  if (events.some((e) => e.event.startsWith("Network.webSocket") && (!finite(e.receivedAt)
    || e.receivedAt < b.startedAt || e.receivedAt > b.endedAt))) unknown("WebSocket receipts outside the native observation interval");
  for (const e of events.filter((e) => e.receivedAt >= b.startedAt && e.receivedAt <= b.endedAt)) {
    if (e.event === "Network.requestWillBeSent") {
      if (!e.frame || !e.loader) unknown(`Request ${e.request} has unknown document ownership`);
      const prior = requests.get(e.request);
      if (!prior && e.redirectStatus !== null) unknown("Orphan native redirect continuation lacks its predecessor dispatch");
      if (prior && (!e.redirectStatus || prior.terminal)) unknown("Reused request ID lacks native redirect binding");
      const redirect = prior && redirectTerminal(prior, e, identities);
      if (prior && !redirect) unknown("Native redirect predecessor response identity/clock/state differs from continuation");
      const row = { dispatch: e, response: null, terminal: null }; requests.set(e.request, row); result.requests.push(row);
      if (redirect) prior.terminal = redirect;
      if (destruction && e.frame === old.frame && e.loader === old.loader && e.receivedAt > destruction.receivedAt) { failed = true; unknown("Old-loader request dispatched after realm destruction"); }
    }
    if (["Network.responseReceived", "Network.loadingFinished", "Network.loadingFailed"].includes(e.event)) {
      const row = requests.get(e.request);
      if (!row) unknown(`Unmatched page network receipt ${e.request}`);
      else if (e.event === "Network.responseReceived") {
        if (row.response || row.terminal) unknown(`Duplicate/late native response receipt ${e.request}`);
        row.response = e;
        if (e.frame !== row.dispatch.frame || e.loader !== row.dispatch.loader || !Number.isInteger(e.status)) unknown("Response document identity/status differs from native dispatch");
      }
      else { if (row.terminal) unknown("Duplicate native request terminal receipt"); row.terminal = e; if (e.event === "Network.loadingFailed") result.nativeFailures.push(e); }
    }
    if (e.event === "Network.webSocketCreated") {
      if (sockets.has(e.request)) unknown("Duplicate native WebSocket creation receipt");
      else { const row = { created: e, handshake: null, closed: null }; sockets.set(e.request, row); result.sockets.push(row); }
    }
    if (["Network.webSocketHandshakeResponseReceived", "Network.webSocketClosed"].includes(e.event)) {
      const row = sockets.get(e.request); if (!row) unknown("Unmatched WebSocket receipt");
      else if (e.event === "Network.webSocketClosed") {
        if (row.closed) unknown("Duplicate native WebSocket close receipt"); else row.closed = e;
      } else {
        if (row.handshake || row.closed) unknown("Duplicate/late native WebSocket handshake receipt");
        else row.handshake = e;
      }
    }
  }
  for (const row of result.requests) if (!row.terminal || row.terminal.event === "Network.loadingFinished" && !row.response) unknown(`Request ${row.dispatch.request} lacks terminal/response evidence`);
  result.reasons.push(...networkCoverage(journal, result.requests, result.sockets));
  // CDP socket creation lacks a reliable initiator execution-context ID. An open
  // socket on this page is unknown ownership, not an exemption or a forced close.
  for (const row of result.sockets) if (!row.closed) unknown(`Page socket ${row.created.request} has no native close receipt`);
  return finish();
}

// Classification receipts only. Nothing is removed, including intentionally
// disabled preloads; this function cannot authorize a shared-oracle exception.
export function classifyNoJSRequests(journal) {
  const result = { schema: "native-no-js-request-proof/v1", outcome: "unknown", reasons: [], requests: [],
    scope: "Parser provenance classification, not functional qualification or a failed-request waiver" };
  if (journal?.schema !== "native-browser-platform-lifetimes/v2" || journal.contextConfiguration?.javaScriptEnabled !== false
    || journal.coverage?.pageNetwork !== true || !Array.isArray(journal.events) || !journal.events.length || !Array.isArray(journal.documents)
    || journal.events.some((e) => !e || typeof e.event !== "string") || journal.documents.some((d) => !d || !Array.isArray(d.assets) || !Array.isArray(d.preloads)
      || d.assets.some((a) => !a || typeof a !== "object") || d.preloads.some((p) => !p || typeof p.rel !== "string" || typeof p.as !== "string"))) {
    result.reasons.push("Script-disabled context configuration and native page/parser journal required"); return result;
  }
  if (!Array.isArray(journal.observationFailures) || journal.observationFailures.length) result.reasons.push("Native observer coverage interrupted");
  const latest = new Map(), extras = new Map(), identities = redirectDispatchIdentities(journal.events);
  for (const event of journal.events) {
    if (event.event === "Network.requestWillBeSentExtraInfo") {
      if (!extras.has(event.request)) extras.set(event.request, []);
      extras.get(event.request).push(event);
    }
    if (event.event === "Network.requestWillBeSent") {
      if (typeof event.type !== "string") { result.reasons.push("Request resource type unavailable"); continue; }
      const previous = latest.get(event.request);
      if (!previous && event.redirectStatus !== null) result.reasons.push("Orphan native redirect continuation lacks its predecessor dispatch");
      if (previous && (!event.redirectStatus || previous.terminal)) result.reasons.push("Reused request ID lacks native redirect binding");
      const redirect = previous && redirectTerminal(previous, event, identities);
      if (previous && !redirect) result.reasons.push("Native redirect predecessor response identity/clock/state differs from continuation");
      if (redirect) previous.terminal = redirect;
      const row = { dispatch: event, response: null, terminal: null, classification: "unknown", proof: null };
      result.requests.push(row); latest.set(event.request, row);
    }
    if (["Network.responseReceived", "Network.loadingFinished", "Network.loadingFailed"].includes(event.event)) {
      const row = latest.get(event.request);
      if (!row) result.reasons.push(`Unmatched network receipt ${event.request}`);
      else if (event.event === "Network.responseReceived") {
        if (row.response || row.terminal) result.reasons.push(`Duplicate/late response receipt ${event.request}`);
        row.response = event;
      } else {
        if (row.terminal) result.reasons.push(`Duplicate terminal receipt ${event.request}`);
        row.terminal = event;
      }
    }
  }
  const icons = canceledBrowserIcons(journal, result.requests);
  for (const row of result.requests) {
    const r = row.dispatch;
    if (!row.terminal) { result.reasons.push(`Unfinished request ${r.request}`); continue; }
    if (row.terminal.event === "Network.loadingFinished" && (!row.response || row.response.frame !== r.frame || row.response.loader !== r.loader
      || row.response.type !== r.type || !Number.isInteger(row.response.status) || row.response.status < 100 || row.response.status > 599)) {
      result.reasons.push(`Request ${r.request} lacks a matched native response/status receipt`); continue;
    }
    if (icons.has(r)) { row.classification = "browser-icon-aborted-before-wire"; continue; }
    if (r.type === "Document") {
      if (!r.frame || !r.loader) result.reasons.push(`Document ${r.request} lacks native frame/loader ownership`);
      else if (row.terminal.event === "Network.loadingFailed") row.classification = "failed-document";
      else if (row.terminal.event === "native-redirect" && row.terminal.status >= 300 && row.terminal.status < 400
        || row.response?.frame === r.frame && row.response?.loader === r.loader && Number.isInteger(row.response?.status)
          && row.response.status >= 100 && row.response.status <= 599) row.classification = "document";
      else result.reasons.push(`Document ${r.request} lacks a matched native response/status receipt`);
      continue;
    }
    const documentRequest = result.requests.find((d) => d.dispatch.type === "Document" && d.dispatch.frame === r.frame && d.dispatch.loader === r.loader && d.terminal?.event === "Network.loadingFinished");
    const observed = journal.documents.find((d) => d.observer && d.scope && d.frame === r.frame && d.loader === r.loader
      && d.path === r.document?.path && typeof d.identityObservation?.documentSha256 === "string"
      && d.identityObservation.documentSha256 === r.document?.urlSha256 && d.observedAt >= r.receivedAt);
    if (documentRequest?.classification !== "document" || !documentRequest.response || !observed || r.sameDocumentOrigin !== true || !r.frame || !r.loader) {
      result.reasons.push(`Request ${r.request} lacks matching native document/parser ownership`); continue;
    }
    const directParser = r.initiator?.type === "parser" && r.initiator.sameDocumentOrigin === true && r.initiator.path === observed.path && r.initiator.urlSha256 === observed.identityObservation.documentSha256;
    const declaration = observed.assets.find((a) => a.type === r.type && a.path === r.path && a.urlSha256 === r.urlSha256 && a.sameOrigin === true);
    const preload = observed.preloads.find((p) => p.path === r.path && p.urlSha256 === r.urlSha256 && p.sameOrigin === true && isScriptPreload(p));
    const disabled = intentionalDisabledPreload({ javaScriptEnabled: false, resourceType: r.type.toLowerCase(),
      errorText: row.terminal.event === "Network.loadingFailed" && row.terminal.blockedReason === "csp" ? "csp" : row.terminal.errorText,
      scriptPreload: Boolean(preload), hasCsp: documentRequest.response.hasCsp !== false || observed.hasMetaCsp !== false });
    row.proof = { documentRequest: documentRequest.dispatch.request, observer: observed.observer, scope: observed.scope,
      frame: r.frame, loader: r.loader, initiator: r.initiator, declaration: declaration ?? null, preload: preload ?? null,
      hasHeaderCsp: documentRequest.response.hasCsp, hasMetaCsp: observed.hasMetaCsp };
    // Chromium can report a script/about:blank initiator for a disabled parser
    // preload. Preserve that native fact; the existing strict exception instead
    // requires the disabled context, exact DOM declaration and absent real CSP.
    if (disabled) { row.classification = "intentionally-disabled-preload"; continue; }
    if (row.terminal.event === "Network.loadingFailed") { row.classification = "failed-request"; continue; }
    if (["Fetch", "XHR", "Script", "EventSource", "WebSocket"].includes(r.type)) { row.classification = "application-transport"; continue; }
    const stylesheet = result.requests.find((s) => s.dispatch.type === "Stylesheet" && s.dispatch.frame === r.frame && s.dispatch.loader === r.loader
      && s.dispatch.path === r.initiator?.path && s.dispatch.urlSha256 === r.initiator?.urlSha256 && s.response?.mime === "text/css" && s.terminal?.event === "Network.loadingFinished"
      && observed.assets.some((a) => a.type === "Stylesheet" && a.path === s.dispatch.path && a.urlSha256 === s.dispatch.urlSha256 && a.sameOrigin === true));
    const headerStyles = documentRequest.response.stylePreloadSha256;
    const headerStyle = r.type === "Stylesheet" && r.initiator?.type === "other" && declaration
      && documentRequest.dispatch.urlSha256 === r.document.urlSha256
      && documentRequest.response.stylePreloadDocumentSha256 === documentRequest.dispatch.urlSha256
      && Number.isFinite(documentRequest.response.at) && Number.isFinite(r.at) && documentRequest.response.at <= r.at
      && row.response?.mime === "text/css" && row.response.status >= 200 && row.response.status < 300
      && Array.isArray(headerStyles) && headerStyles.length <= 64
      && headerStyles.every((value) => typeof value === "string" && /^[a-f0-9]{64}$/.test(value))
      && headerStyles.filter((value) => value === r.urlSha256).length === 1;
    // With JS disabled Chromium reports a parser-issued Wasm preload as Other, not Fetch.
    const wasmLinks = r.type === "Other" && directParser && r.redirectStatus === null && r.redirectResponse === null
      && r.redirectHasExtraInfo === false && row.terminal.event === "Network.loadingFinished"
      && row.response?.mime === "application/wasm" && row.response.status === 200
      && typeof r.urlSha256 === "string" && /^[a-f0-9]{64}$/.test(r.urlSha256)
      ? observed.preloads.filter((p) => p.sameOrigin === true && p.path === r.path && p.urlSha256 === r.urlSha256
        && relationTokens(p.rel).some((token) => token === "preload" || token === "prefetch")) : [];
    const [wasm] = wasmLinks, stack = extras.get(r.request);
    const wasmPreload = wasmLinks.length === 1 && wasmDeclaration(wasm) && !relationTokens(wasm.rel).includes("prefetch")
      && stack?.length === 1 && stack[0].noSpeculativePurpose === true && Number.isFinite(stack[0].at)
      && stack[0].at === row.response?.timing?.requestTime && stack[0].receivedAt <= row.terminal.receivedAt;
    if (r.method === "GET" && (directParser && declaration || headerStyle || wasmPreload || r.initiator?.type === "parser" && r.initiator.sameDocumentOrigin === true && stylesheet && ["Image", "Font", "Stylesheet"].includes(r.type))) {
      row.classification = "parser-asset"; row.proof.stylesheetRequest = stylesheet?.dispatch.request ?? null;
      if (headerStyle) row.proof.stylesheetHeaderPreload = true;
      if (wasmPreload) row.proof.wasmPreload = { path: wasm.path, urlSha256: wasm.urlSha256 };
    } else result.reasons.push(`Request ${r.request} has no independently observed parser asset provenance`);
  }
  for (const doc of journal.documents) for (const p of doc.preloads.filter(wasmDeclaration)) {
    if (!result.requests.some(({ dispatch: d, proof }) => proof?.wasmPreload?.urlSha256 === p.urlSha256
      && proof.wasmPreload.path === p.path && d.frame === doc.frame && d.loader === doc.loader && d.receivedAt <= doc.observedAt))
      result.reasons.push("Observed Wasm preload lacks a matched non-speculative native request");
  }
  result.reasons.push(...networkCoverage(journal, result.requests));
  if (!result.requests.length) result.reasons.push("No native document requests observed");
  result.outcome = result.reasons.length || result.requests.some((r) => ["unknown", "failed-document", "failed-request", "application-transport"].includes(r.classification)) ? "unknown" : "classified";
  return structuredClone(result);
}
